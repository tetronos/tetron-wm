//! The tetron-wm daemon: owns the [`SessionCore`] (windows + PTYs) and serves frames
//! to the attached client over a Unix socket, and to the guests who watch it
//! (`attach -r`). Apps keep running while detached, so reattaching restores the
//! live session.

use crate::clients::{Bytes, Client, Clients, Slot};
use crate::compositor::{CellChange, Compositor, Layer};
use crate::config::Config;
use crate::protocol::{daemon_ctl_path, socket_path, ClientRole, DaemonStatus, Flags, FrameMsg, ShareInfo, ViewAs, Taker};
use crate::session::{ClientMsg, Control, SessionCore};
use std::fs::Permissions;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Out-of-band control messages (`tetron-wm launch/tile/theme/msg`) queued by the
/// control-socket thread and drained into the session by the render loop.
type CtlQueue = Arc<std::sync::Mutex<Vec<ClientMsg>>>;

/// Shared out-of-band control state, set by the control-socket thread and polled
/// by the render loop: 0 = none, 1 = shutdown, 2 = reload.
const CTL_NONE: u8 = 0;
const CTL_SHUTDOWN: u8 = 1;
const CTL_RELOAD: u8 = 2;

/// Whether to start the daily catalog update: the config allows it, and (checked only then,
/// it reads a stamp file) it is due.
fn auto_update_wanted(enabled: bool, due: impl FnOnce() -> bool) -> bool {
    enabled && due()
}

/// Run the daemon event loop until `tetron-wm kill` (or a fatal socket error).
pub fn run() -> std::io::Result<()> {
    crate::dbg_init();
    // Confine the socket to a per-user 0700 directory so other local users
    // cannot connect to (and thus drive/observe) the session. Creating the
    // restrictive directory first avoids any window where the socket is exposed.
    crate::protocol::ensure_socket_dir()?;
    crate::dbg_log(&format!("daemon: session '{}'", crate::protocol::session_name()));
    // The catalog update (WMCAT-004): at most once a day, off the main
    // thread; the session picks a new copy up through reload_if_changed.
    if auto_update_wanted(crate::config::Config::load().catalog_auto_update, tetron_catalog::update::due) {
        std::thread::spawn(|| match tetron_catalog::update::update() {
            Ok(n) => crate::dbg_log(&format!("catalog: updated, {n} apps")),
            Err(e) => crate::dbg_log(&format!("catalog: update failed: {e}")),
        });
    }

    let path = socket_path();
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, Permissions::from_mode(0o600))?;

    // Out-of-band control socket so `tetron-wm kill` / `tetron-wm reload` are honored even
    // while a client is attached (the client socket is served serially, so a
    // control message there would queue behind the attached client forever). A
    // listener thread reads Shutdown/Reload and flips this shared flag, which the
    // render loop polls each tick.
    let ctl_path = daemon_ctl_path();
    let _ = std::fs::remove_file(&ctl_path);
    let ctl = Arc::new(AtomicU8::new(CTL_NONE));
    let ctl_queue: CtlQueue = Arc::new(std::sync::Mutex::new(Vec::new()));
    // The clipboard state is created with the session below; the control thread
    // reads it through this slot (`tetron-wm clip`, the xclip/xsel shims).
    let clip_slot: Arc<std::sync::OnceLock<crate::clipboard::SharedClip>> = Arc::new(std::sync::OnceLock::new());
    // Published by the render loop for `tetron-wm ls` (answered on the control thread).
    let status = Arc::new(DaemonStatus::default());
    // What the UI shows, published by the session so the poller skips unseen data.
    let interest = Arc::new(crate::system::Interest::default());
    let ctl_listener = UnixListener::bind(&ctl_path);
    if let Err(e) = &ctl_listener {
        crate::log_warn(&format!("daemon: no control socket, ls, kill and reload do not reach this session: {}: {e}", ctl_path.display()));
    }
    if let Ok(ctl_listener) = ctl_listener {
        let _ = std::fs::set_permissions(&ctl_path, Permissions::from_mode(0o600));
        let ctl_flag = Arc::clone(&ctl);
        let queue = Arc::clone(&ctl_queue);
        let slot = Arc::clone(&clip_slot);
        let status = Arc::clone(&status);
        std::thread::spawn(move || serve_control(ctl_listener, ctl_flag, queue, slot, status));
    }

    let cfg = Config::load();
    crate::theme::set(&cfg.theme);
    crate::iconset::set(cfg.icon_style);
    crate::openwith::set_extra(&cfg.open_with);
    let (w, h) = (100, 30); // provisional until the first client reports its size
    let apphost = ensure_apphost()?;
    let mut core = SessionCore::with_apphost(w, h, cfg.clone(), Box::new(apphost));
    // App-managed state (icon positions, recent dirs) lives in state.toml, not config.toml.
    if let Some(p) = crate::state::state_path() {
        core.attach_state(crate::state::State::load_migrating(&cfg), p);
    }
    let _ = clip_slot.set(core.clip_handle());
    if cfg.clipboard_history {
        if let Some(b) = crate::clipbridge::detect(&cfg.clipboard_gui_bridge) {
            crate::clipbridge::spawn(core.clip_handle(), b);
        }
    }
    if let Some(p) = crate::clipboard::history_path() {
        core.enable_clipboard_persistence(p);
    }
    // Start the background system poller and feed its shared snapshot to the
    // session so the menubar tray reflects live host state. Keep `_poller` bound
    // for the daemon's lifetime so its thread is not detached/dropped.
    let _poller = crate::poller::SystemPoller::start(Arc::clone(&status), Arc::clone(&interest));
    core.attach_tray_state(_poller.state());
    core.attach_interest(Arc::clone(&interest));
    if let Some(path) = cfg.serves_notifications().then(crate::dbus::session_bus).flatten() {
        core.attach_notify_bus(crate::dbus::Service::start(path));
    }
    // Rebuild windows for any apps the apphost already owns (reload / crash
    // recovery). Only auto-launch the configured apps on a truly fresh start.
    // Auto-launch the configured apps ONLY on a genuinely fresh apphost. If the
    // apphost already owns apps (reload / crash recovery), restore their windows
    // instead — never re-launch, or we'd spawn duplicates of apps that are still
    // alive (e.g. when a window's restore meta is missing).
    if core.host_app_count() == 0 {
        for app in &cfg.apps {
            core.apply(ClientMsg::Launch {
                name: app.name.clone(),
                command: app.command.clone(),
                args: app.args.clone(),
                cwd_prompt: false,
            });
        }
    } else {
        let restored = core.restore_windows_from_host();
        crate::dbg_log(&format!("frontend: restored {restored} app window(s) from apphost"));
        // Wait briefly for the apphost to stream each restored app's first frame
        // so the first paint shows real content instead of a blank window flash.
        for _ in 0..30 {
            if core.app_windows_ready() {
                break;
            }
            std::thread::sleep(Duration::from_millis(16));
        }
    }
    // Safety check: if the running apphost is older than this binary can
    // safely talk to AND owns live apps, raise the "restart app server"
    // dialog so the user can save work first (instead of silent breakage).
    core.check_apphost_compat();
    // Honour a one-shot UI reopen hint (e.g. reopen Settings → Updates after an
    // in-app update reloaded the frontend).
    core.reopen_ui_from_hint();
    status.publish(core.window_count(), || core.window_titles());
    let mut comp = Compositor::new(w, h);

    // Connections are accepted on a thread and handed over as events, so a new
    // `attach` is seen even while a client is being served (refused, or it takes
    // over with `attach -d` or `-c`). While unattached the loop blocks on the channel;
    // `tetron-wm kill`/`reload` also poke the main socket, which arrives here as
    // `Conn::Poke` so the control flag is re-checked either way.
    let conns = spawn_acceptor(listener);
    let mut reloading = false;
    // Guests who came back after a reload before the host did, with the time until which
    // they wait for it (WMSHARE-006).
    let mut waiting: Vec<(ClientConn, Instant)> = Vec::new();
    loop {
        let conn = match waiting.iter().map(|w| w.1).min() {
            None => conns.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            Some(until) => conns.recv_timeout(until.saturating_duration_since(Instant::now())),
        };
        let conn = match conn {
            Ok(c) => c,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                // The host stays away: one that had control before it is the host then.
                if let Some(i) = waiting.iter().position(|(c, until)| *until <= now && c.had_control()) {
                    Conn::Client(ClientConn { waited: true, ..waiting.remove(i).0 })
                } else {
                    waiting.retain_mut(|(guest, until)| {
                        let stays = *until > now;
                        if !stays {
                            guest.refuse("the host did not come back");
                        }
                        stays
                    });
                    continue;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        if apply_ctl(&ctl, &ctl_queue, &mut core) {
            // A control message arrived while unattached; this connection is the
            // wake poke. Don't serve it as a client.
        } else if let Conn::Client(mut client) = conn {
            let waited = client.waited;
            let mut serve = |host: ClientConn, waiting: &mut Vec<(ClientConn, Instant)>| {
                let viewers = std::mem::take(waiting).into_iter().map(|w| w.0).collect();
                serve_session(&mut core, &mut comp, host, viewers, &Shared { ctl: &ctl, ctl_queue: &ctl_queue, conns: &conns, status: &status });
            };
            match client.view() {
                // `had_control` counts after the wait, or when it does not follow a reload.
                None => serve(client, &mut waiting),
                Some(v) if v.had_control && (waited || !v.rejoin) => serve(client, &mut waiting),
                Some(v) if v.rejoin => waiting.push((client, Instant::now() + REJOIN_WAIT)),
                Some(_) => client.refuse("nobody uses this session at the moment, so there is nothing to watch"),
            }
        }
        core.clear_quit();
        if core.shutdown_requested() {
            break;
        }
        if core.reload_requested() {
            reloading = true;
            break;
        }
    }
    core.flush_clipboard();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&ctl_path);
    if !reloading {
        core.shutdown(); // full stop: kills apps + tells the apphost to exit
    } else {
        crate::dbg_log("daemon: reload — exiting to restart, apphost preserved");
    }
    // On reload we just drop `core` (its RemoteAppHost disconnects); the apphost
    // keeps running so the next frontend can restore the apps.
    Ok(())
}

/// A connection to the main socket, after its handshake.
enum Conn {
    /// No client: a wake-up poke from `tetron-wm kill`/`reload` (they write a
    /// control message and close), a stalled or garbage connection.
    Poke,
    Client(ClientConn),
}

/// An attaching client: its first message (always `Resize`) already read.
struct ClientConn {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    first: ClientMsg,
    /// It has waited [`REJOIN_WAIT`] for the host.
    waited: bool,
}

impl ClientConn {
    /// The client had control before a reload or a system switch, and comes back.
    fn had_control(&self) -> bool {
        self.view().is_some_and(|v| v.had_control)
    }

    /// `attach -d` or `-c`: the client asks for control, whoever has it. A client that does
    /// not say more is an older one, which means `-d`.
    fn takes_over(&self) -> Option<Taker> {
        match &self.first {
            ClientMsg::Resize { takeover: true, taker, .. } => Some(taker.clone().unwrap_or_default()),
            _ => None,
        }
    }

    /// `attach -r`, or [`Self::had_control`]: the client wants to watch.
    fn view(&self) -> Option<&ViewAs> {
        match &self.first {
            ClientMsg::Resize { view, .. } => view.as_ref(),
            _ => None,
        }
    }

    /// Tell the client why it can not attach. The connection is new, so this small message
    /// fits into the socket and does not block.
    fn refuse(&mut self, why: &str) {
        crate::log_warn(&format!("daemon: attach refused: {why}"));
        let _ = self.writer.write_all(&notice_frame(why));
    }
}

/// How long a guest who is back after a reload waits for the host.
const REJOIN_WAIT: Duration = Duration::from_secs(10);

/// What the render loop shares with the other threads of the daemon.
struct Shared<'a> {
    ctl: &'a Arc<AtomicU8>,
    ctl_queue: &'a CtlQueue,
    conns: &'a mpsc::Receiver<Conn>,
    status: &'a DaemonStatus,
}

/// Accept connections for the daemon's lifetime; each gets a short handshake
/// thread so a slow or silent peer never blocks the next `attach`.
fn spawn_acceptor(listener: UnixListener) -> mpsc::Receiver<Conn> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let tx = tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(handshake(stream));
            });
        }
    });
    rx
}

/// Read the first line. A `Resize` makes it a client; anything else (control
/// message poke, EOF, timeout, garbage) is a [`Conn::Poke`].
fn handshake(stream: UnixStream) -> Conn {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(writer) = stream.try_clone() else { return Conn::Poke };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if let Ok(n) = reader.read_line(&mut line) {
        if n > 0 {
            if let Ok(first @ ClientMsg::Resize { .. }) = serde_json::from_str::<ClientMsg>(line.trim()) {
                let _ = reader.get_ref().set_read_timeout(None);
                return Conn::Client(ClientConn { reader, writer, first, waited: false });
            }
        }
    }
    Conn::Poke
}

/// A final frame that tells a client to exit and print `notice`.
fn notice_frame(notice: &str) -> Vec<u8> {
    let mut buf = serde_json::to_vec(&FrameMsg {
        flags: Flags { detach: true, ..Default::default() },
        notice: Some(notice.to_string()),
        frees_images: true,
        ..Default::default()
    })
    .unwrap_or_default();
    buf.push(b'\n');
    buf
}

/// Ensure the apphost process is running and return a connected handle. Spawns
/// `tetron-wm --apphost` (detached) if its socket is absent, then connects.
fn ensure_apphost() -> std::io::Result<crate::apphost::RemoteAppHost> {
    use crate::protocol::apphost_socket_path;
    let path = apphost_socket_path();
    if UnixStream::connect(&path).is_err() {
        // Prefer the installed per-user service so the *supervised* apphost owns
        // the apps. On macOS that one runs in the GUI login session, which is why
        // Keychain-backed logins (e.g. the Claude Code CLI) work inside it — a
        // detached on-demand apphost we spawn here would not. Only spawn our own
        // when no service is installed, or as a fallback if the service didn't
        // bring its socket up in time.
        // The per-user service supervises the default session's apphost only; a
        // named session always gets its own detached one.
        let used_service = crate::protocol::session_name() == crate::protocol::DEFAULT_SESSION && crate::service::ensure_started();
        if !used_service {
            spawn_detached_apphost()?;
        }
        if !wait_for_socket(&path) && used_service {
            // The service was installed but didn't start in time; fall back so the
            // daemon still gets a working apphost rather than failing to connect.
            spawn_detached_apphost()?;
            wait_for_socket(&path);
        }
    }
    crate::apphost::RemoteAppHost::connect(&path)
}

/// Spawn `tetron-wm --apphost` detached into its own process group.
fn spawn_detached_apphost() -> std::io::Result<()> {
    let exe = crate::self_exe()?;
    std::process::Command::new(exe)
        .arg("--apphost")
        .env("TETRON_WM_SESSION", crate::protocol::session_name())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok(())
}

/// Poll the apphost socket for up to ~5s. Returns whether it came up.
fn wait_for_socket(path: &std::path::Path) -> bool {
    for _ in 0..100 {
        if UnixStream::connect(path).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Serve the session to `host` and its guests until the host leaves, publishing the state
/// for `tetron-wm ls`. `guests`: those who waited for the host after a reload.
fn serve_session(core: &mut SessionCore, comp: &mut Compositor, host: ClientConn, guests: Vec<ClientConn>, sh: &Shared) {
    use std::sync::atomic::Ordering::Relaxed;
    sh.status.attached.store(true, Relaxed);
    crate::cast::set_detached(false);
    serve_clients(core, comp, host, guests, sh);
    core.set_guests(Vec::new());
    sh.status.guests.store(0, Relaxed);
    sh.status.attached.store(false, Relaxed);
    crate::cast::set_detached(true);
    sh.status.publish(core.window_count(), || core.window_titles());
}

/// The render loop: take input, draw the desktop, send everyone what changed.
fn serve_clients(core: &mut SessionCore, comp: &mut Compositor, host: ClientConn, guests: Vec<ClientConn>, sh: &Shared) {
    let mut clients = Clients::default();
    // Client messages are read on a thread per client; the loop below drains them and ticks.
    let (tx, rx) = mpsc::channel();
    add_host(core, &mut clients, host, &tx, sh.status);
    for guest in guests {
        add_viewer(core, &mut clients, guest, &tx);
    }

    // The last composited frame's inputs, so an unchanged frame skips
    // composite/diff/commit. None forces a composite.
    let mut prev: Option<Composited> = None;
    let mut idle_ticks = 0u32;

    loop {
        admit(core, &mut clients, &tx, sh);
        let mut input = take_input(core, comp, &mut clients, &rx);
        for control in core.take_controls().into_iter().chain(input.controls) {
            match control {
                Control::Remove(id) => dismiss(&mut clients, |v| v == id, "the host ended your visit"),
                Control::End => dismiss(&mut clients, |_| true, "the host stopped sharing the desktop"),
                // Only as a message of a client, see `take_input`.
                Control::Leave | Control::Here { .. } | Control::Take => {}
            }
        }
        let gone: Vec<u32> = clients.list.iter().filter(|c| c.slot.closed()).map(|c| c.id).chain(input.gone).collect();
        for id in gone {
            if let Some(c) = clients.remove(id, Instant::now()) {
                crate::dbg_log(&match &c.who {
                    Some(w) => format!("share: {} left", w.name),
                    None => "daemon: the client is gone".to_string(),
                });
            }
        }
        if input.host_left {
            // It is out of the list already or goes now; control returns to the last one
            // that had it.
            if let Some(id) = clients.host {
                clients.remove(id, Instant::now());
            }
            let Some(next) = clients.next_host() else {
                dismiss(&mut clients, |_| true, "the host left the session");
                return;
            };
            input.resized |= move_control(core, comp, &mut clients, next);
        }
        if let Some(id) = input.take {
            input.resized |= move_control(core, comp, &mut clients, id);
        }
        // The host's connection is gone. Guests keep the desktop for a while.
        let left = clients.grace_left(Instant::now());
        if left.is_some() && clients.list.is_empty() {
            return;
        }
        if left.is_some_and(|l| l.is_zero()) {
            crate::dbg_log("share: the host did not come back");
            let Some(next) = clients.next_host() else {
                dismiss(&mut clients, |_| true, "the host did not come back");
                return;
            };
            input.resized |= move_control(core, comp, &mut clients, next);
        }
        let left = clients.grace_left(Instant::now());
        guests_changed(core, &clients, sh.status);
        apply_caps(core, &mut clients);
        if input.active {
            // Input usually changes the screen a moment later (the app's echo), so
            // leave the idle backoff at once.
            idle_ticks = 0;
        }
        // Out-of-band `tetron-wm kill` / `tetron-wm reload` (control socket) — honored even
        // though a client is attached.
        apply_ctl(sh.ctl, sh.ctl_queue, core);
        if core.shutdown_requested() {
            // This process exits now, which would cut the message off.
            let mut guests = std::mem::take(&mut clients.list);
            guests.retain(|c| Some(c.id) != clients.host);
            for c in &guests {
                c.slot.finish(Arc::new(notice_frame("the session was shut down")), Duration::ZERO);
            }
            wait_closed(&guests, SHUTDOWN_LIMIT);
            return;
        }

        core.reap_dead();
        sh.status.publish(core.window_count(), || core.window_titles());
        core.pump_app_events();
        core.refresh_app_graphics();
        core.sync_app_meta();
        core.pump_thumbnails();
        core.pump_images();
        core.poll_power();
        core.poll_themes();
        core.poll_apps_download();
        core.poll_catalog_file();
        core.poll_cast_errors();
        crate::theme::export_store_colors();
        core.poll_update_check();
        core.tick_screensaver();
        core.refresh_activity();
        core.poll_desktop_dir();
        core.poll_drives();
        core.poll_chafa_install();
        let mut redraw = input.resized || prev.is_none();
        // A colour-depth change re-quantizes every cell, not just the ones the
        // diff sees: start over like an attach.
        if core.take_repaint() {
            clients.list.iter_mut().for_each(Client::restart);
            redraw = true;
        }
        let frame = core.build_frame();
        let shot = core.take_screenshot();
        // The compositor's output depends only on the layers, the cursor and the
        // theme's desktop fill, so when all three match the last composite the
        // screen is unchanged: skip composite, diff and commit.
        let bg = crate::theme::current().desktop_bg;
        let cast_full = crate::cast::take_want_full() | crate::share::take_want_full();
        let unchanged = !redraw
            && !cast_full
            && shot.is_none()
            && prev.as_ref().is_some_and(|(l, c, b)| *c == frame.cursor && *b == bg && same_layers(l, &frame.layers));
        let changes = if unchanged {
            Vec::new()
        } else {
            let composed = comp.composite(&frame.layers, frame.cursor);
            if let Some(path) = shot {
                match crate::screenshot::save_png(composed, std::path::Path::new(&path)) {
                    Ok(()) => crate::dbg_log(&format!("screenshot: wrote {path}")),
                    Err(e) => {
                        crate::dbg_log(&format!("screenshot: {path}: {e}"));
                        core.report_screenshot_failure(&path, &e);
                    }
                }
            }
            if crate::cast::active() { crate::cast::publish_frame(composed); }
            crate::share::publish_cells(composed);
            comp.diff()
        };
        crate::share::publish_images(&frame.images, |id| core.image_png(id));
        // The flags of a detach or reload have to arrive, also when the client is behind.
        let reloading = core.reload_requested();
        let quitting = core.quit_requested();
        let host = clients.host;
        let leaves = |c: &Client| reloading || (quitting && Some(c.id) == host);
        let mut ready = Vec::new();
        for c in &mut clients.list {
            if c.slot.free() || leaves(c) {
                ready.push(c.id);
            } else if !changes.is_empty() {
                c.miss(comp.front());
            }
        }
        let cursor = frame.cursor;
        if unchanged {
            idle_ticks = idle_ticks.saturating_add(1);
        } else {
            comp.commit();
            prev = Some((frame.layers, cursor, bg));
            idle_ticks = 0;
        }
        let guests = clients.viewers().count();
        let share = (guests > 0).then(|| ShareInfo {
            w: comp.width(),
            h: comp.height(),
            guests,
            caret: core.caret(),
            host_away: left.map(|l| l.as_secs()),
            controller: clients.controller(),
        });
        let news = News { changes: &changes, cursor, images: &frame.images, share };
        // Guests in step all get the same bytes, made once.
        let mut same: Option<Bytes> = None;
        let roles: Vec<ClientRole> = clients.list.iter().map(|c| clients.role(c)).collect();
        for (c, role) in clients.list.iter_mut().zip(roles).filter(|(c, _)| ready.contains(&c.id)) {
            let flags = match role {
                ClientRole::Controller => flags_for(core),
                _ => Flags { role: Some(role), reload: reloading, ..Default::default() },
            };
            let msg = frame_message(core, comp, c, &news, flags, &mut same);
            match msg {
                Some(bytes) if leaves(c) => c.slot.finish(bytes, Duration::ZERO),
                Some(bytes) => c.slot.send(bytes),
                None => {}
            }
        }

        if reloading {
            // This process exits now, which would cut the messages off.
            wait_closed(&clients.list, FINISH_LIMIT);
            return; // the daemon will restart, apphost untouched
        }
        if quitting {
            // Its flags are on their way; the writer thread finishes them alone.
            let away = core.switch_spec().is_some() || core.fullscreen_spec().is_some();
            if let Some(spec) = core.switch_spec() {
                crate::dbg_log(&format!("daemon: switch frame handed over (→ {} {})", spec.name, spec.host));
            }
            if let Some(id) = host {
                clients.remove(id, Instant::now());
            }
            match clients.next_host() {
                Some(next) if !away => {
                    move_control(core, comp, &mut clients, next);
                    prev = None;
                }
                _ if !away || clients.list.is_empty() => {
                    dismiss(&mut clients, |_| true, "the host left the session");
                    return;
                }
                _ => {}
            }
            // For a system switch or a full screen program the host's terminal is busy
            // elsewhere, and it attaches again after that: the same as a lost connection.
            core.clear_quit();
        }
        // After IDLE_AFTER unchanged frames, tick slower but wake at once on
        // client input, a control message or app server output (see [`wake`]).
        // While active, plain sleep so a burst of input (mouse motion) is
        // batched per frame rather than rendered per message.
        if idle_ticks >= IDLE_AFTER {
            // The screensaver animates on its own clock with no wake event.
            let tick = if core.screensaver_active() { SAVER_TICK_MS } else { idle_tick_ms(idle_ticks) };
            wait_wake(Duration::from_millis(tick));
        } else {
            std::thread::sleep(Duration::from_millis(core.frame_ms()));
        }
    }
}

/// How long a reload waits for its flag to reach the clients before this process exits.
/// Long enough for a slow ssh connection; one that is dead can not hold up the reload.
const FINISH_LIMIT: Duration = Duration::from_secs(5);

/// The same for `tetron-wm kill`, where the message is only a courtesy to the guests.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(1);

/// Wait until the last message of every client is out, all together at most `limit`.
fn wait_closed(clients: &[Client], limit: Duration) {
    let until = Instant::now() + limit;
    for c in clients {
        c.slot.wait_closed(until.saturating_duration_since(Instant::now()));
    }
}

/// What the last composite was made from: layers, pointer and the theme's desktop fill.
type Composited = (Vec<Layer>, Option<crate::geometry::Point>, crate::cell::Rgba);

/// What a client's reader thread reports.
enum Event {
    Msg(ClientMsg),
    /// The connection closed.
    Gone,
}

/// Read one client's messages into the channel of the render loop. The id says whose they
/// are, so that several clients can share one channel.
fn spawn_reader(id: u32, mut r: BufReader<UnixStream>, tx: mpsc::Sender<(u32, Event)>) {
    std::thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            let event = match r.read_line(&mut line) {
                Ok(0) | Err(_) => Event::Gone,
                Ok(_) => match serde_json::from_str::<ClientMsg>(line.trim()) {
                    Ok(msg) => Event::Msg(msg),
                    // A message of a newer client: ignored.
                    Err(_) => continue,
                },
            };
            let gone = matches!(event, Event::Gone);
            // A closed channel means that the daemon no longer serves this client.
            if tx.send((id, event)).is_err() {
                break;
            }
            wake();
            if gone {
                break;
            }
        }
    });
}

/// Give a connection its writer and reader thread. The first message, already read by the
/// handshake, is replayed so that it takes the normal path.
fn start(conn: ClientConn, tx: &mpsc::Sender<(u32, Event)>, add: impl FnOnce(Slot) -> u32) {
    let ClientConn { reader, writer, first, .. } = conn;
    match Slot::new(writer, wake) {
        Ok(slot) => {
            let id = add(slot);
            let _ = tx.send((id, Event::Msg(first)));
            spawn_reader(id, reader, tx.clone());
        }
        Err(e) => crate::log_error(&format!("daemon: can not serve a client: {e}")),
    }
}

/// Move control to a client that is already here. Returns whether it did, after which
/// everything has to be drawn again.
fn move_control(core: &mut SessionCore, comp: &mut Compositor, clients: &mut Clients, to: u32) -> bool {
    if clients.host == Some(to) || !clients.give_control(to) {
        return false;
    }
    let Some((w, h)) = clients.get_mut(to).map(|c| c.size) else { return false };
    crate::dbg_log(&format!("share: {} has control now", clients.controller().unwrap_or_default()));
    core.control_moves();
    apply_caps(core, clients);
    set_size(core, comp, clients, w, h);
    true
}

/// Give the desktop the size of the terminal in control. Everyone starts over.
fn set_size(core: &mut SessionCore, comp: &mut Compositor, clients: &mut Clients, w: i32, h: i32) {
    comp.resize(w, h);
    core.apply(ClientMsg::Resize { w, h, takeover: false, taker: None, view: None });
    clients.list.iter_mut().for_each(Client::restart);
}

/// A client attached: its input and its size count from now on.
fn add_host(core: &mut SessionCore, clients: &mut Clients, conn: ClientConn, tx: &mpsc::Sender<(u32, Event)>, status: &DaemonStatus) {
    // A client attaching always ends the screensaver, so a reattach never shows
    // a black screen with no way to tell why.
    core.screensaver_off();
    // Set before anything else can fail: without a host the loop ends the session.
    clients.host_gone.get_or_insert_with(Instant::now);
    // With others here this is a handover. Its size follows with its first message.
    if !clients.list.is_empty() {
        core.control_moves();
    }
    start(conn, tx, |slot| clients.add_host(slot));
    if let Some(old) = clients.too_many() {
        dismiss(clients, |v| v == old, "too many terminals had control of this session");
    }
    core.apply(ClientMsg::Caps(clients.caps()));
    status.attach_gen.fetch_add(1, Ordering::Relaxed);
    crate::poller::wake();
}

/// A guest joins (`attach -r`) or is told why not; or one that had control is back.
fn add_viewer(core: &mut SessionCore, clients: &mut Clients, mut conn: ClientConn, tx: &mpsc::Sender<(u32, Event)>) {
    if !conn.had_control() {
        if let Err(why) = clients.may_join() {
            return conn.refuse(why);
        }
    }
    // A guest who sees a black screen would think that it does not work.
    core.screensaver_off();
    let view = conn.view().cloned().unwrap_or_default();
    start(conn, tx, |slot| {
        let guest = clients.add_viewer(slot, &view);
        crate::dbg_log(&format!("share: {} joined{}", guest.name, if guest.from.is_empty() { String::new() } else { format!(" from {}", guest.from) }));
        guest.id
    });
}

/// Send the viewers that `which` picks by id away, with a message. Never the host.
fn dismiss(clients: &mut Clients, which: impl Fn(u32) -> bool, why: &str) {
    let ids: Vec<u32> = clients.list.iter().map(|c| c.id).filter(|id| Some(*id) != clients.host && which(*id)).collect();
    for c in ids.into_iter().filter_map(|id| clients.remove(id, Instant::now())) {
        crate::dbg_log(&format!("share: {} dismissed: {why}", c.who.as_ref().map_or("a client", |w| &w.name)));
        c.slot.finish(Arc::new(notice_frame(why)), Duration::ZERO);
    }
}

/// How a client that takes over is named to the others. It chose the name itself.
fn taker_name(by: &Taker) -> String {
    let clean = |s: &str| crate::notify::clean(s, 40, false);
    match (clean(&by.name), clean(&by.from)) {
        (n, f) if n.is_empty() && f.is_empty() => "another terminal".into(),
        (n, f) if n.is_empty() => format!("a terminal at {f}"),
        (n, f) if f.is_empty() => n,
        (n, f) => format!("{n} ({f})"),
    }
}

/// What a client that is detached by a takeover prints.
fn taken_over(by: &Taker, may_control: bool) -> String {
    if !may_control {
        return format!("{} took this session over, which ended your visit", taker_name(by));
    }
    let session = crate::protocol::session_name();
    let named = if session == crate::protocol::DEFAULT_SESSION { String::new() } else { format!(" -s {session}") };
    format!("detached: {} took this session over. Your apps keep running. To take control back and let the other terminal watch: tetron-wm attach -c{named}", taker_name(by))
}

/// Handle connections made while the session is served: guests join, `attach -d` and
/// `-c` take control from the host, and a plain attach is refused with a message unless the
/// host is away.
fn admit(core: &mut SessionCore, clients: &mut Clients, tx: &mpsc::Sender<(u32, Event)>, sh: &Shared) {
    while let Ok(conn) = sh.conns.try_recv() {
        let Conn::Client(mut other) = conn else { continue };
        if other.view().is_some() && !(other.had_control() && clients.host.is_none()) {
            add_viewer(core, clients, other, tx);
            continue;
        }
        match (other.takes_over(), clients.host) {
            (None, Some(_)) => {
                other.refuse("session already attached from another terminal; `tetron-wm attach -d` takes it over, `attach -c` takes control and lets the other one watch");
                continue;
            }
            (None, None) => {}
            (Some(by), host) => {
                crate::dbg_log(&format!("daemon: {} takes control (attach {})", taker_name(&by), if by.keep { "-c" } else { "-d" }));
                // Before anybody goes, so that the windows are laid out also when nobody stays.
                core.control_moves();
                // With -d everybody goes, guests too. With -c only a client that can not watch:
                // an older one would draw the frames of a desktop of another size.
                let goes = |c: &Client| !by.keep || (Some(c.id) == host && c.who.is_none());
                let ids: Vec<u32> = clients.list.iter().filter(|c| goes(c)).map(|c| c.id).collect();
                for old in ids.into_iter().filter_map(|id| clients.remove(id, Instant::now())) {
                    old.slot.finish(Arc::new(notice_frame(&taken_over(&by, old.may_control))), Duration::ZERO);
                }
            }
        }
        add_host(core, clients, other, tx, sh.status);
    }
}

/// Tell the session and `tetron-wm ls` who watches, when that changed.
fn guests_changed(core: &mut SessionCore, clients: &Clients, status: &DaemonStatus) {
    if !core.guests().iter().eq(clients.viewers()) {
        status.guests.store(clients.viewers().count(), Ordering::Relaxed);
        core.set_guests(clients.viewers().cloned().collect());
    }
}

/// Tell the session what the terminals can show together, when that changed. A client that
/// has to draw pictures as blocks starts over then: it needs the whole desktop for that.
fn apply_caps(core: &mut SessionCore, clients: &mut Clients) {
    let (old, new) = (core.client_caps(), clients.caps());
    if old == new {
        return;
    }
    core.apply(ClientMsg::Caps(new));
    let graphics = |c: &crate::display::ClientCaps| (c.kitty_graphics, c.image_layers);
    if graphics(&old) != graphics(&new) {
        for c in clients.list.iter_mut().filter(|c| c.caps.is_some_and(|own| graphics(&own) != (true, true))) {
            c.restart();
        }
    }
}

/// What [`take_input`] found.
#[derive(Default)]
struct Input {
    /// Clients whose connection closed.
    gone: Vec<u32>,
    /// The host detached on purpose, which ends the visit of the guests.
    host_left: bool,
    /// This client wants control back.
    take: Option<u32>,
    /// The desktop has another size and must be composited again.
    resized: bool,
    /// The host did something other than a resize.
    active: bool,
    controls: Vec<Control>,
}

/// Apply everything the clients sent since the last tick.
///
/// This is where WMSHARE-002 is kept: of a guest only the messages named here are used. An
/// allow list, so that a message added later is dropped until somebody decides otherwise.
fn take_input(core: &mut SessionCore, comp: &mut Compositor, clients: &mut Clients, rx: &mpsc::Receiver<(u32, Event)>) -> Input {
    let mut input = Input::default();
    while let Ok((id, event)) = rx.try_recv() {
        let host = clients.host == Some(id);
        // A client that was sent away; the rest of its messages means nothing.
        let Some(client) = clients.get_mut(id) else { continue };
        let msg = match event {
            Event::Gone => {
                input.gone.push(id);
                continue;
            }
            Event::Msg(msg) => msg,
        };
        match msg {
            ClientMsg::Resize { w, h, .. } if host => {
                client.size = (w, h);
                set_size(core, comp, clients, w, h);
                input.resized = true;
            }
            // The size of a viewer counts only when it gets control. Its terminal may have
            // dropped cells and pictures when it changed, so it starts over.
            ClientMsg::Resize { w, h, .. } => {
                client.size = (w, h);
                client.restart();
            }
            ClientMsg::Caps(mut caps) => {
                // A wire fact for this connection; the session never sees it.
                client.packed = std::mem::take(&mut caps.packed_cells);
                clients.set_caps(id, caps);
                if host {
                    // At once, because the next message may depend on it (a theme).
                    apply_caps(core, clients);
                    input.active = true;
                }
            }
            ClientMsg::Control(Control::Leave) if host => input.host_left = true,
            ClientMsg::Control(Control::Leave) => input.gone.push(id),
            ClientMsg::Control(Control::Here { name, from }) => {
                // A guest said who it is when it joined.
                if client.may_control {
                    clients.introduce(id, &name, &from);
                }
            }
            ClientMsg::Control(Control::Take) => {
                if !host && client.may_control {
                    input.take = Some(id);
                }
            }
            ClientMsg::Control(control) if host => input.controls.push(control),
            msg if host => {
                input.active = true;
                if let Some(msg) = wake_or_pass(core, msg) {
                    core.apply(msg);
                }
            }
            _ => {}
        }
    }
    input
}

/// The session state a client needs to route its keys and mouse.
fn flags_for(core: &SessionCore) -> Flags {
    Flags {
        launcher_open: core.launcher_open(),
        spotlight_open: core.spotlight_open(),
        settings_focused: core.focused_is_settings(),
        settings_editing: core.settings_editing(),
        dirpicker_open: core.dirpicker_open(),
        dirpicker_creating: core.dirpicker_creating(),
        help_open: false, // legacy overlay flag; help is a window now
        help_focused: core.focused_is_help(),
        power_dialog: core.power_dialog_open(),
        no_window: core.focused().is_none(),
        window_picker: core.window_picker_open(),
        move_mode: core.move_mode_open(),
        tray_volume: core.volume_popover_open(),
        tray_brightness: core.brightness_popover_open(),
        tray_info: core.info_popover_open() || core.notifs_popover_open(),
        clipmenu_open: core.clipmenu_open(),
        filemanager_focused: core.focused_is_filemanager(),
        filemanager_editing: core.filemanager_editing(),
        filemanager_context: core.filemanager_context(),
        desktop_editing: core.desktop_editing(),
        desktop_menu: core.desktop_menu_open(),
        renaming: core.renaming(),
        confirm_close: core.confirm_close_open(),
        launch_warn: core.launch_warn_open(),
        power_editing: core.power_form_editing(),
        logs_focused: core.focused_is_logs(),
        image_focused: core.focused_is_image(),
        colors: core.colors_override(),
        console_text_size: Some(core.console_text_size()),
        activity_focused: core.focused_is_activity(),
        activity_confirming: core.activity_confirming(),
        detach: core.quit_requested(),
        reload: core.reload_requested(),
        app_area: core.app_mouse_area(),
        app_cursor: core.app_cursor_keys(),
        role: Some(ClientRole::Controller),
    }
}

/// What one frame brings, the same for every client.
struct News<'a> {
    changes: &'a [CellChange],
    cursor: Option<crate::geometry::Point>,
    images: &'a [crate::protocol::ImagePlacement],
    /// With guests only.
    share: Option<ShareInfo>,
}

/// The message that brings `client` to the committed screen, or None when it would repeat
/// the last one. Call only when the message will be sent: it takes the data that is sent
/// once and marks the client as up to date. `same` keeps the message that fits every guest
/// in step.
fn frame_message(core: &mut SessionCore, comp: &Compositor, client: &mut Client, news: &News, flags: Flags, same: &mut Option<Bytes>) -> Option<Bytes> {
    let clear = client.clear;
    let host = flags.role == Some(ClientRole::Controller);
    let guest = flags.role == Some(ClientRole::GuestViewing);
    let in_step = client.in_step();
    let cells = client.cells_to_send(comp, news.changes);
    // Send PNG bytes once per image id (base64); later frames carry only the
    // small placement list.
    let mut image_data = Vec::new();
    for p in news.images {
        if p.visible && client.sent_images.insert(p.id) {
            if let Some(png) = core.image_png(p.id) {
                image_data.push(crate::protocol::ImageBlob {
                    id: p.id,
                    png_base64: crate::kitty::b64(&png),
                });
            }
        }
    }
    // An image no visible placement shows is forgotten (the client frees
    // it, see FrameMsg::frees_images); its data goes again if it returns.
    client.sent_images.retain(|id| news.images.iter().any(|p| p.visible && p.id == *id));
    // The clipboard, a switch, a full screen program and dictation are the host's alone.
    let clipboard = if host { core.take_clipboard() } else { None };
    // A message carrying nothing one-shot (cells, wipe, image bytes, clipboard)
    // is fully described by its bytes; one identical to the last such is not
    // re-sent, so an idle desktop sends nothing.
    let idle_msg = cells.is_empty() && !clear && image_data.is_empty() && clipboard.is_none();
    let common = guest && in_step && client.packed && image_data.is_empty();
    let bytes = match same {
        Some(bytes) if common => Arc::clone(bytes),
        _ => {
            let (changes, spans) = if client.packed {
                (Vec::new(), crate::protocol::pack_changes(&cells))
            } else {
                (cells.into_owned(), Vec::new())
            };
            // Only viewers follow the caret, and only one that had control learns who has it.
            let share = news.share.clone().map(|s| ShareInfo {
                caret: s.caret.filter(|_| !host),
                controller: s.controller.filter(|_| !host && !guest),
                ..s
            });
            let mut buf = serde_json::to_vec(&FrameMsg {
                changes,
                spans,
                cursor: news.cursor,
                flags,
                images: news.images.to_vec(),
                image_data,
                clear,
                switch_to: core.switch_spec().filter(|_| host),
                clipboard,
                notice: None,
                fullscreen: core.fullscreen_spec().filter(|_| host),
                dictate: if host { core.take_dictate_request() } else { None },
                frees_images: true,
                share,
            })
            .unwrap_or_default();
            buf.push(b'\n');
            let bytes = Arc::new(buf);
            if common {
                *same = Some(Arc::clone(&bytes));
            }
            bytes
        }
    };
    if idle_msg && client.last_idle.as_ref() == Some(&bytes) {
        return None;
    }
    client.last_idle = idle_msg.then(|| Arc::clone(&bytes));
    Some(bytes)
}

/// Unchanged frames (16 ms each) before the render loop backs off to
/// [`IDLE_TICK_MS`]: half a second of nothing happening.
const IDLE_AFTER: u32 = 30;
/// Render-loop tick while idle. Input, control messages and app output wake
/// the loop at once, so this only bounds how late a time-driven change (the
/// clock, the tray, a notice expiring) is drawn.
const IDLE_TICK_MS: u64 = 250;
/// After this many idle ticks (about ten seconds with nothing changing) the tick is
/// [`DEEP_TICK_MS`]. Until then slow work started by the user (thumbnails, a folder or theme
/// download) is drawn as soon as before; a wake event ends either wait at once.
const DEEP_AFTER: u32 = IDLE_AFTER + 40;
const DEEP_TICK_MS: u64 = 1000;

fn idle_tick_ms(idle_ticks: u32) -> u64 {
    if idle_ticks >= DEEP_AFTER { DEEP_TICK_MS } else { IDLE_TICK_MS }
}
/// Idle tick while the screensaver is up, so its frames stay on time.
const SAVER_TICK_MS: u64 = 50;

/// A level-triggered wake-up: [`Wake::set`] marks it, [`Wake::wait`] blocks
/// until marked (or a timeout) and clears it.
struct Wake(std::sync::Mutex<bool>, std::sync::Condvar);

impl Wake {
    const fn new() -> Self {
        Wake(std::sync::Mutex::new(false), std::sync::Condvar::new())
    }

    fn set(&self) {
        let mut w = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !*w {
            *w = true;
            self.1.notify_all();
        }
    }

    /// A mark set while nobody waited returns at once.
    fn wait(&self, timeout: Duration) {
        let w = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let (mut w, _) = self.1.wait_timeout_while(w, timeout, |w| !*w).unwrap_or_else(|e| e.into_inner());
        *w = false;
    }
}

static WAKE: Wake = Wake::new();

/// Cut the render loop's idle wait short: something it reads changed (client
/// input, a queued control message, an app server event).
pub fn wake() {
    WAKE.set();
}

/// Block until [`wake`] fires or `timeout` passes, then clear the signal.
fn wait_wake(timeout: Duration) {
    WAKE.wait(timeout);
}

/// Whether two layer stacks would composite identically (same order, origin,
/// cells, opacity and scissor).
fn same_layers(a: &[crate::compositor::Layer], b: &[crate::compositor::Layer]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.z == y.z && x.origin == y.origin && x.opacity == y.opacity && x.scissor == y.scissor && x.buf == y.buf
        })
}

/// While the screensaver is up, any input from the attached client ends it and is
/// swallowed (so the wake key is not also typed into the focused app). Returns the
/// message to apply, or `None` if it was consumed. `Resize` is not input. Control
/// socket messages (`tetron-wm screensaver ...`, `launch`, ...) take another path
/// and never wake it.
fn wake_or_pass(core: &mut SessionCore, msg: ClientMsg) -> Option<ClientMsg> {
    if core.screensaver_active() && !matches!(msg, ClientMsg::Resize { .. } | ClientMsg::Caps(_)) {
        core.screensaver_off();
        return None;
    }
    Some(msg)
}

/// If a control message has arrived, apply it to `core` (setting its
/// shutdown/reload flag, which the loops already act on) and return `true`.
fn apply_ctl(ctl: &Arc<AtomicU8>, queue: &CtlQueue, core: &mut SessionCore) -> bool {
    // Drain under the lock into a local batch, then release it before applying:
    // `core.apply` can be slow (spawns, theme reload), and holding the lock
    // across it would block the control thread's push. `into_inner` recovers a
    // poisoned lock so one panic can't wedge the control path forever.
    let batch: Vec<ClientMsg> = {
        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
        q.drain(..).collect()
    };
    for msg in batch {
        core.apply(msg);
    }
    match ctl.swap(CTL_NONE, Ordering::SeqCst) {
        CTL_SHUTDOWN => {
            core.apply(ClientMsg::Shutdown);
            true
        }
        CTL_RELOAD => {
            core.apply(ClientMsg::Reload);
            true
        }
        _ => false,
    }
}

/// Accept control connections for the daemon's lifetime, flipping the shared flag
/// on `Shutdown` / `Reload`. Each connection is one short-lived message from the
/// `tetron-wm kill` / `tetron-wm reload` CLI.
fn serve_control(
    listener: UnixListener,
    ctl: Arc<AtomicU8>,
    queue: CtlQueue,
    clip: Arc<std::sync::OnceLock<crate::clipboard::SharedClip>>,
    status: Arc<DaemonStatus>,
) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let mut r = BufReader::new(stream);
        let mut line = String::new();
        if r.read_line(&mut line).is_ok() {
            match serde_json::from_str::<ClientMsg>(line.trim()) {
                Ok(ClientMsg::Shutdown) => {
                    ctl.store(CTL_SHUTDOWN, Ordering::SeqCst);
                    wake();
                }
                Ok(ClientMsg::Reload) => {
                    ctl.store(CTL_RELOAD, Ordering::SeqCst);
                    wake();
                }
                // `tetron-wm ls`: one JSON line back; an older daemon never replies.
                Ok(ClientMsg::Status) => {
                    if let Ok(mut buf) = serde_json::to_vec(&status.snapshot()) {
                        buf.push(b'\n');
                        let _ = std::io::Write::write_all(r.get_mut(), &buf);
                    }
                }
                // `tetron-wm share`: lines until the other side closes, on a thread of its own.
                Ok(ClientMsg::Share) => {
                    std::thread::spawn(move || crate::share::serve(r.into_inner(), wake));
                }
                // Cast control: one text line back (the URL holds a secret token). The
                // TV cast can take 20 s, so it runs on its own thread.
                Ok(m @ (ClientMsg::CastTv { .. } | ClientMsg::CastStop | ClientMsg::CastStatus)) => {
                    let Ok(mut out) = r.get_ref().try_clone() else { continue };
                    std::thread::spawn(move || {
                        let cfg = crate::config::Config::load();
                        let line = match m {
                            ClientMsg::CastTv { device, browser } => match crate::cast::start(&cfg, device.as_deref(), browser) {
                                Ok(first) => format!("ok {first}"),
                                Err(e) => format!("error {e}"),
                            },
                            ClientMsg::CastStop => if crate::cast::stop() { "ok stopped".into() } else { "ok off".into() },
                            _ => format!("ok {}", crate::cast::status()),
                        };
                        let _ = std::io::Write::write_all(&mut out, format!("{line}\n").as_bytes());
                        wake();
                    });
                }
                // Clipboard requests are answered right here (one JSON line back),
                // so they work with no client attached and never wait on a frame.
                Ok(ClientMsg::Clip(cmd)) => {
                    let reply = match clip.get() {
                        Some(shared) => crate::clipboard::handle_cmd(shared, cmd),
                        None => crate::clipboard::ClipReply { error: "daemon is still starting".into(), ..Default::default() },
                    };
                    if let Ok(mut buf) = serde_json::to_vec(&reply) {
                        buf.push(b'\n');
                        let _ = std::io::Write::write_all(r.get_mut(), &buf);
                    }
                }
                // Who controls a shared desktop is up to the host's own connection.
                Ok(ClientMsg::Control(c)) => crate::log_warn(&format!("ctl: ignored {c:?}")),
                // Any other message (e.g. `tetron-wm launch/tile/theme/msg` from the
                // CLI or the desktop assistant) queues for the render loop.
                Ok(msg) => {
                    crate::dbg_log(&format!("ctl: queued {msg:?}"));
                    queue.lock().unwrap_or_else(|e| e.into_inner()).push(msg);
                    wake();
                }
                Err(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn core() -> SessionCore {
        SessionCore::new(80, 24, Config::default())
    }

    #[test]
    fn wake_cuts_the_idle_wait_short_and_is_cleared() {
        use std::time::Instant;
        // A local instance: other tests' app server readers set the global one.
        static W: Wake = Wake::new();
        // A wake before the wait (the loop was busy) returns at once.
        W.set();
        let t = Instant::now();
        W.wait(Duration::from_secs(5));
        assert!(t.elapsed() < Duration::from_secs(1), "pending wake returns at once");
        // A wake from another thread ends a wait in progress.
        let h = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            W.set();
        });
        let t = Instant::now();
        W.wait(Duration::from_secs(5));
        assert!(t.elapsed() < Duration::from_secs(2), "woken by another thread");
        h.join().unwrap();
        // Cleared: with no new wake, the wait runs to its timeout.
        let t = Instant::now();
        W.wait(Duration::from_millis(60));
        assert!(t.elapsed() >= Duration::from_millis(50), "signal was cleared");
    }

    #[test]
    fn input_wakes_the_screensaver_and_is_swallowed() {
        let mut c = core();
        c.screensaver_on(None);
        assert!(c.screensaver_active());
        // A key press (and every other input) ends it and never reaches the app.
        assert!(wake_or_pass(&mut c, ClientMsg::Key(vec![b'q'])).is_none());
        assert!(!c.screensaver_active());
        // With the saver off, input passes straight through.
        assert!(matches!(wake_or_pass(&mut c, ClientMsg::Key(vec![b'q'])), Some(ClientMsg::Key(_))));
        c.shutdown();
    }

    #[test]
    fn mouse_wakes_it_too() {
        for msg in [
            ClientMsg::MouseDown(crate::geometry::Point::new(1, 1)),
            ClientMsg::MouseMove(crate::geometry::Point::new(2, 2)),
            ClientMsg::ScrollAt { p: crate::geometry::Point::new(2, 2), lines: 3 },
        ] {
            let mut c = core();
            c.screensaver_on(Some("clock"));
            assert!(wake_or_pass(&mut c, msg).is_none());
            assert!(!c.screensaver_active());
            c.shutdown();
        }
    }

    #[test]
    fn a_resize_is_not_input_and_keeps_it_running() {
        let mut c = core();
        c.screensaver_on(None);
        let passed = wake_or_pass(&mut c, ClientMsg::Resize { w: 100, h: 30, takeover: false, taker: None, view: None });
        assert!(matches!(passed, Some(ClientMsg::Resize { .. })));
        assert!(c.screensaver_active(), "resizing the terminal must not end it");
        c.shutdown();
    }

    #[test]
    fn idle_frames_compare_equal_and_any_change_does_not() {
        let mut c = core();
        // Two builds of an idle desktop match (retry once in case the bar clock
        // ticked between them).
        let same = (0..2).any(|_| same_layers(&c.build_frame().layers, &c.build_frame().layers));
        assert!(same, "an idle desktop must build identical frames");
        let a = c.build_frame().layers;
        let mut b = c.build_frame().layers;
        let top = b.last_mut().unwrap();
        let mut cell = *top.buf.get(0, 0).unwrap();
        cell.ch = if cell.ch == 'x' { 'y' } else { 'x' };
        top.buf.set(0, 0, cell);
        assert!(!same_layers(&a, &b), "one changed cell must force a composite");
        let mut b = c.build_frame().layers;
        b[0].opacity *= 0.5;
        assert!(!same_layers(&a, &b), "opacity must force a composite");
        let mut b = c.build_frame().layers;
        b.pop();
        assert!(!same_layers(&a, &b), "a removed layer must force a composite");
        c.shutdown();
    }
}

#[cfg(test)]
mod catalog_update_tests {
    use super::auto_update_wanted;

    #[test]
    fn config_off_never_checks_due_or_updates() {
        let called = std::cell::Cell::new(false);
        assert!(!auto_update_wanted(false, || {
            called.set(true);
            true
        }));
        assert!(!called.get(), "the stamp file is not even read");
    }

    #[test]
    fn config_on_follows_the_daily_stamp() {
        assert!(auto_update_wanted(true, || true));
        assert!(!auto_update_wanted(true, || false));
    }
}
