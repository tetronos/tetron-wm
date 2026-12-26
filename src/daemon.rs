//! The tetron-wm daemon: owns the [`SessionCore`] (windows + PTYs) and serves frames
//! to one attached client at a time over a Unix socket. Apps keep running while
//! detached, so reattaching restores the live session.

use crate::clients::{Client, Slot};
use crate::compositor::{CellChange, Compositor, Layer};
use crate::config::Config;
use crate::protocol::{daemon_ctl_path, socket_path, DaemonStatus, Flags, FrameMsg};
use crate::session::{ClientMsg, SessionCore};
use std::fs::Permissions;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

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
    // over with `attach -d`). While unattached the loop blocks on the channel;
    // `tetron-wm kill`/`reload` also poke the main socket, which arrives here as
    // `Conn::Poke` so the control flag is re-checked either way.
    let conns = spawn_acceptor(listener);
    let mut reloading = false;
    let mut pending: Option<Conn> = None;
    loop {
        let conn = match pending.take() {
            Some(c) => c,
            None => match conns.recv() {
                Ok(c) => c,
                Err(_) => break,
            },
        };
        if apply_ctl(&ctl, &ctl_queue, &mut core) {
            // A control message arrived while unattached; this connection is the
            // wake poke. Don't serve it as a client.
        } else if let Conn::Client(client) = conn {
            if let Some(next) = serve_client(&mut core, &mut comp, client, &ctl, &ctl_queue, &conns, &status) {
                pending = Some(Conn::Client(next));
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
}

impl ClientConn {
    /// `attach -d`: the client asked to evict whoever is attached.
    fn wants_takeover(&self) -> bool {
        matches!(self.first, ClientMsg::Resize { takeover: true, .. })
    }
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
                return Conn::Client(ClientConn { reader, writer, first });
            }
        }
    }
    Conn::Poke
}

/// A final frame that tells a client to exit and print `notice`.
fn notice_frame(notice: &str) -> Vec<u8> {
    let mut buf = serde_json::to_vec(&FrameMsg {
        changes: Vec::new(),
        spans: Vec::new(),
        cursor: None,
        flags: Flags { detach: true, ..Default::default() },
        images: Vec::new(),
        image_data: Vec::new(),
        clear: false,
        switch_to: None,
        clipboard: None,
        notice: Some(notice.to_string()),
        fullscreen: None,
        dictate: None,
        frees_images: true,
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

/// Serve one attached client, publishing attached/window-count for `tetron-wm ls`.
/// Returns the next client when this one was evicted by `attach -d`.
fn serve_client(
    core: &mut SessionCore,
    comp: &mut Compositor,
    client: ClientConn,
    ctl: &Arc<AtomicU8>,
    ctl_queue: &CtlQueue,
    conns: &mpsc::Receiver<Conn>,
    status: &DaemonStatus,
) -> Option<ClientConn> {
    use std::sync::atomic::Ordering::Relaxed;
    // A client attaching always ends the screensaver, so a reattach never shows
    // a black screen with no way to tell why.
    core.screensaver_off();
    // Forget the previous client's display: a client that reports none (an
    // older build) gets the full-colour default, not a stale mono/16 palette.
    core.apply(ClientMsg::Caps(crate::display::ClientCaps::default()));
    status.attach_gen.fetch_add(1, Relaxed);
    status.attached.store(true, Relaxed);
    crate::poller::wake();
    crate::cast::set_detached(false);
    let next = serve_client_inner(core, comp, client, ctl, ctl_queue, conns, status);
    // On takeover the next client re-sets this at once.
    status.attached.store(false, Relaxed);
    crate::cast::set_detached(true);
    status.publish(core.window_count(), || core.window_titles());
    next
}

/// Serve one attached client until it detaches (socket closes) or asks to detach.
fn serve_client_inner(
    core: &mut SessionCore,
    comp: &mut Compositor,
    client: ClientConn,
    ctl: &Arc<AtomicU8>,
    ctl_queue: &CtlQueue,
    conns: &mpsc::Receiver<Conn>,
    status: &DaemonStatus,
) -> Option<ClientConn> {
    let ClientConn { reader, writer, first } = client;
    let slot = match Slot::new(writer, wake) {
        Ok(slot) => slot,
        Err(e) => {
            crate::log_error(&format!("daemon: can not serve a client: {e}"));
            return None;
        }
    };
    let mut client = Client::new(0, slot);

    // Client messages are read on a thread; the loop below drains them and ticks.
    // The handshake already consumed the first one (a `Resize`): replay it so it
    // takes the normal path.
    let (tx, rx) = mpsc::channel();
    let _ = tx.send((client.id, Event::Msg(first)));
    spawn_reader(client.id, reader, tx);

    // The last composited frame's inputs, so an unchanged frame skips
    // composite/diff/commit. None forces a composite.
    let mut prev: Option<Composited> = None;
    let mut idle_ticks = 0u32;

    loop {
        if let Some(next) = admit(&client, conns) {
            return Some(next);
        }
        let input = take_input(core, comp, &mut client, &rx);
        if input.gone || client.slot.closed() {
            return None;
        }
        if input.active {
            // Input usually changes the screen a moment later (the app's echo), so
            // leave the idle backoff at once.
            idle_ticks = 0;
        }
        // Out-of-band `tetron-wm kill` / `tetron-wm reload` (control socket) — honored even
        // though this client is attached.
        apply_ctl(ctl, ctl_queue, core);
        if core.shutdown_requested() {
            return None;
        }

        core.reap_dead();
        status.publish(core.window_count(), || core.window_titles());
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
            client.restart();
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
        let flags = flags_for(core);
        // The flags of a detach or reload have to arrive, also when the client is behind.
        let leaving = core.quit_requested() || core.reload_requested();
        let ready = client.slot.free() || leaving;
        if !ready && !changes.is_empty() {
            client.miss(comp.front());
        }
        let cursor = frame.cursor;
        if unchanged {
            idle_ticks = idle_ticks.saturating_add(1);
        } else {
            comp.commit();
            prev = Some((frame.layers, cursor, bg));
            idle_ticks = 0;
        }
        if ready {
            let msg = frame_message(core, comp, &mut client, &changes, cursor, &frame.images, flags);
            if leaving {
                // After a reload this process exits, which would cut the message off. In
                // all other cases the writer thread can finish it alone.
                let limit = if core.reload_requested() { FINISH_LIMIT } else { Duration::ZERO };
                if let Some(bytes) = msg {
                    client.slot.finish(bytes, limit);
                }
            } else if let Some(bytes) = msg {
                client.slot.send(bytes);
            }
        }

        if core.quit_requested() {
            if let Some(spec) = core.switch_spec() {
                crate::dbg_log(&format!("daemon: switch frame handed over (→ {} {})", spec.name, spec.host));
            }
            return None; // detach (flag already on its way)
        }
        if core.reload_requested() {
            return None; // reload flag delivered; daemon will restart, apphost untouched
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

/// How long a reload waits for its flag to reach the client before this process exits.
/// Long enough for a slow ssh connection; one that is dead can not hold up the reload.
const FINISH_LIMIT: Duration = Duration::from_secs(5);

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

/// Handle connections made while `client` is attached. `attach -d` evicts it: returns the
/// connection to serve next. A plain attach is refused with a message.
fn admit(client: &Client, conns: &mpsc::Receiver<Conn>) -> Option<ClientConn> {
    while let Ok(conn) = conns.try_recv() {
        let Conn::Client(mut other) = conn else { continue };
        if other.wants_takeover() {
            crate::dbg_log("daemon: attach -d — evicting the attached client");
            client.slot.finish(Arc::new(notice_frame("detached by another client (attach -d)")), Duration::ZERO);
            return Some(other);
        }
        crate::log_warn("daemon: attach refused — a client is already attached");
        let _ = other.writer.write_all(&notice_frame(
            "session already attached from another terminal; use `tetron-wm attach -d` to take it over",
        ));
    }
    None
}

/// What [`take_input`] found.
#[derive(Default)]
struct Input {
    /// The client closed its connection.
    gone: bool,
    /// The desktop has another size and must be composited again.
    resized: bool,
    /// There was input other than a resize.
    active: bool,
}

/// Apply everything the client sent since the last tick.
fn take_input(core: &mut SessionCore, comp: &mut Compositor, client: &mut Client, rx: &mpsc::Receiver<(u32, Event)>) -> Input {
    let mut input = Input::default();
    while let Ok((_, event)) = rx.try_recv() {
        match event {
            Event::Gone => {
                input.gone = true;
                break;
            }
            Event::Msg(ClientMsg::Resize { w, h, .. }) => {
                comp.resize(w, h);
                core.apply(ClientMsg::Resize { w, h, takeover: false });
                client.restart();
                input.resized = true;
            }
            Event::Msg(mut msg) => {
                input.active = true;
                // A wire fact for this connection; the session never sees it.
                if let ClientMsg::Caps(c) = &mut msg {
                    client.packed = std::mem::take(&mut c.packed_cells);
                }
                if let Some(msg) = wake_or_pass(core, msg) {
                    core.apply(msg);
                }
            }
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
    }
}

/// The message that brings `client` to the committed screen, or None when it would repeat
/// the last one. Call only when the message will be sent: it takes the data that is sent
/// once and marks the client as up to date.
fn frame_message(
    core: &mut SessionCore,
    comp: &Compositor,
    client: &mut Client,
    changes: &[CellChange],
    cursor: Option<crate::geometry::Point>,
    images: &[crate::protocol::ImagePlacement],
    flags: Flags,
) -> Option<crate::clients::Bytes> {
    let clear = client.clear;
    let cells = client.cells_to_send(comp, changes);
    // Send PNG bytes once per image id (base64); later frames carry only the
    // small placement list.
    let mut image_data = Vec::new();
    for p in images {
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
    client.sent_images.retain(|id| images.iter().any(|p| p.visible && p.id == *id));
    let clipboard = core.take_clipboard();
    // A message carrying nothing one-shot (cells, wipe, image bytes, clipboard)
    // is fully described by its bytes; one identical to the last such is not
    // re-sent, so an idle desktop sends nothing.
    let idle_msg = cells.is_empty() && !clear && image_data.is_empty() && clipboard.is_none();
    let (changes, spans) = if client.packed {
        (Vec::new(), crate::protocol::pack_changes(&cells))
    } else {
        (cells.into_owned(), Vec::new())
    };
    let mut buf = serde_json::to_vec(&FrameMsg {
        changes,
        spans,
        cursor,
        flags,
        images: images.to_vec(),
        image_data,
        clear,
        switch_to: core.switch_spec(),
        clipboard,
        notice: None,
        fullscreen: core.fullscreen_spec(),
        dictate: core.take_dictate_request(),
        frees_images: true,
    })
    .unwrap_or_default();
    buf.push(b'\n');
    if idle_msg && client.last_idle.as_deref() == Some(&buf) {
        return None;
    }
    let bytes = Arc::new(buf);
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
        let passed = wake_or_pass(&mut c, ClientMsg::Resize { w: 100, h: 30, takeover: false });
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
