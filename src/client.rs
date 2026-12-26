//! The thin client: sets up the terminal, renders frames received from the
//! daemon, and forwards input. Holds no session state — it routes keyboard input
//! using the [`Flags`] the daemon sends each frame.

/// How a client session ended.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientExit {
    /// The user detached / shut down — stop.
    Detached,
    /// The daemon asked the client to reconnect (frontend reload).
    /// `watching`: somebody else had control.
    Reload { watching: bool },
    /// The user picked a system in the power menu: `main` should run the ssh
    /// switch (and optional first-time setup) in the real terminal, then
    /// re-attach locally when the remote session ends.
    Switch(crate::systems::SwitchSpec),
    /// "View full screen": `main` runs this program (fbi and the images) on
    /// the real console, then re-attaches when it exits.
    Fullscreen(Vec<String>),
}

use crate::geometry::{Point, SnapZone};
use crate::protocol::{ClientRole, Flags, FrameMsg, Taker, ViewAs};
use crate::session::{ClientMsg, Control};
use crate::view::ViewAct;
use crate::terminal::{frame_to_ansi, Terminal};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The longest the client waits for input before it looks at what the daemon asked for.
const CLIENT_IDLE_POLL: Duration = Duration::from_millis(250);

/// How long a client whose daemon has left waits for its reader thread to get the last message.
const LAST_MESSAGE_WAIT: Duration = Duration::from_secs(2);

/// The sequence that asks VTium for the console text size `want`, when it
/// differs from what this client asked for last (`applied`). VTium meets
/// `CSI 8 ; rows ; 0 t` with the largest font size whose grid has that many
/// rows, and fills the width. Nothing on other terminals (no `console`), from
/// an older daemon (`want` is `None`), or for Default on a fresh client whose
/// grid already has the base rows (`cur_rows`): VTium draws the vtium.conf
/// size, unless an earlier client (before a reload) zoomed it.
pub fn console_size_seq(
    console: Option<crate::terminal::ConsoleGeom>,
    applied: Option<crate::display::ConsoleTextSize>,
    want: Option<crate::display::ConsoleTextSize>,
    cur_rows: u32,
) -> Option<String> {
    use crate::display::ConsoleTextSize;
    let (g, want) = (console?, want?);
    let rows = want.rows(g.display_px.1, g.base_cell_px.1);
    if applied == Some(want) || (applied.is_none() && want == ConsoleTextSize::Default && cur_rows == rows) {
        return None;
    }
    Some(format!("\x1b[8;{rows};0t"))
}

/// How to attach.
#[derive(Clone, Debug, Default)]
pub struct Attach {
    /// `attach -d`: take the session over and detach everybody else.
    pub takeover: bool,
    /// `attach -c`: take control, and the other terminal stays and watches.
    pub control: bool,
    /// `attach -r`: watch as a guest. Also a client that had control and comes back.
    pub view: Option<ViewAs>,
    /// `--as NAME`, for the others on this session.
    pub name: String,
    /// The address this ssh login comes from, or empty.
    pub from: String,
}

impl Attach {
    /// With the address of this ssh login: the first word of SSH_CONNECTION.
    pub fn new() -> Attach {
        let ssh = std::env::var("SSH_CONNECTION").unwrap_or_default();
        Attach { from: ssh.split_whitespace().next().unwrap_or_default().to_string(), ..Default::default() }
    }

    /// Whether this client only ever watches.
    pub fn is_guest(&self) -> bool {
        self.view.as_ref().is_some_and(|v| !v.had_control)
    }

    /// Come back after this client had control: watch if somebody else has it now.
    pub fn come_back(&mut self, rejoin: bool) {
        (self.takeover, self.control) = (false, false);
        self.view = Some(ViewAs { name: self.name.clone(), from: self.from.clone(), rejoin, had_control: true });
    }
}

/// After losing control, keys do nothing until none came for this long. The user may be in
/// the middle of a word, and the rest of it must not take control back or leave.
const TYPING_PAUSE: std::time::Duration = std::time::Duration::from_secs(2);

/// The terminal's side of a client: what it can draw and what it shows. The reader thread
/// draws the frames of the daemon, and for a guest the keys and the mouse draw too.
struct Screen {
    caps: crate::terminal::Caps,
    /// The depth this terminal was detected with; the user's choice
    /// (Settings / `colors`) arrives in the flags and replaces it.
    detected: crate::display::ColorDepth,
    shows: crate::view::Shows,
    console: Option<crate::terminal::ConsoleGeom>,
    /// The console text size this client last asked VTium for.
    text_size: Option<crate::display::ConsoleTextSize>,
    /// Image ids already transmitted, and the placement geometry currently
    /// displayed for each (so we only re-place on move/resize).
    transmitted: std::collections::HashSet<u64>,
    active: std::collections::HashMap<u32, Placed>,
    /// Between the daemon's frame and this terminal: always for a guest, and with control
    /// only while pictures must be drawn as blocks.
    view: Option<crate::view::View>,
    guest: bool,
}

impl Screen {
    /// Draw one frame of the daemon.
    fn show(&mut self, mut msg: FrameMsg) {
        self.caps.depth = msg.flags.colors.unwrap_or(self.detected);
        // The whole frame goes out in one write.
        let mut out = String::new();
        let want = msg.flags.console_text_size;
        let cur_rows = if self.text_size.is_none() { Terminal::size().map_or(0, |(_, h)| h as u32) } else { 0 };
        if let Some(seq) = console_size_seq(self.console, self.text_size, want, cur_rows) {
            crate::dbg_log(&format!("client: console text size {want:?}: {seq:?}"));
            out.push_str(&seq);
        }
        if want.is_some() {
            self.text_size = want;
        }
        if let Some(text) = msg.clipboard.take() {
            // OSC 52: set the host terminal's clipboard
            // (Ghostty/Kitty/WezTerm; forwarded over ssh).
            let b64 = crate::kitty::b64(text.as_bytes());
            out.push_str(&format!("\x1b]52;c;{b64}\x07"));
        }
        // Whether this client in control needs blocks can change only with a full frame,
        // because it has to know the whole desktop: the daemon sends one then.
        // The same is true for losing control, so that the bar and the view start then.
        if msg.clear && msg.flags.role == Some(ClientRole::HostViewing) {
            if !self.watching() {
                let size = Terminal::size().unwrap_or((80, 24));
                self.view = Some(crate::view::View::new(self.shows, true, size));
            }
        } else if msg.clear && !self.guest {
            let blocks = msg.share.is_some() && self.shows.colour && !(self.shows.kitty && self.shows.layers);
            self.view = blocks.then(|| crate::view::View::new(self.shows, false, (0, 0)));
        }
        if let Some(view) = &mut self.view {
            msg = view.frame(msg);
        }
        self.write(out, msg);
    }

    fn write(&mut self, mut out: String, mut msg: FrameMsg) {
        if msg.clear {
            // Re-baseline (attach / resize): erase every cell and
            // delete all image placements *and* their data. A cell
            // repaint alone can never remove an image — terminals
            // composite graphics over text — and after a resize the
            // emulator's screen/image state can diverge from our
            // incremental model, leaving orphaned icons on screen.
            out.push_str("\x1b[0m\x1b[2J\x1b_Ga=d,d=A\x1b\\");
            self.transmitted.clear();
            self.active.clear();
        }
        crate::protocol::unpack_spans(&msg.spans, &mut msg.changes);
        out.push_str(&frame_to_ansi(&msg.changes, &self.caps));
        if self.caps.kitty_graphics {
            out.push_str(&reconcile_images(&msg, &mut self.transmitted, &mut self.active));
        }
        let mut term = std::io::stdout();
        let _ = term.write_all(out.as_bytes());
        let _ = term.flush();
    }

    fn watching(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.watching())
    }

    /// Let the view handle a key or the mouse, and draw it when it moved. The rest is for
    /// the caller: leaving and taking control.
    fn act(&mut self, f: impl FnOnce(&mut crate::view::View) -> ViewAct) -> ViewAct {
        if !self.watching() {
            return ViewAct::Nothing;
        }
        let Some(view) = &mut self.view else { return ViewAct::Nothing };
        let act = f(view);
        if act == ViewAct::Redraw {
            let msg = view.redraw();
            self.write(String::new(), msg);
        }
        act
    }
}

/// Do what the view asked for. Returns true when this client leaves.
///
/// Leaving is always said, also by a viewer: control may just have come back to it, and
/// then a closed connection alone would count as lost.
fn follow_up(out: &mut UnixStream, act: ViewAct) -> std::io::Result<bool> {
    match act {
        ViewAct::Leave => send(out, &ClientMsg::Control(Control::Leave))?,
        ViewAct::Take => send(out, &ClientMsg::Control(Control::Take))?,
        _ => {}
    }
    Ok(act == ViewAct::Leave)
}

/// Attach to the daemon over `stream` and run until the user detaches.
pub fn run(stream: UnixStream, how: &Attach) -> std::io::Result<ClientExit> {
    let term = Terminal::enter()?;
    let caps = term.caps;
    let console = term.console;
    let (w, h) = Terminal::size()?;

    let mut out_stream = stream.try_clone()?;
    let taker = (how.takeover || how.control).then(|| Taker { keep: how.control, name: how.name.clone(), from: how.from.clone() });
    send(&mut out_stream, &ClientMsg::Resize { w, h, takeover: taker.is_some(), taker, view: how.view.clone() })?;
    // Tell the daemon what this display can show, so it adapts the theme and
    // wallpaper (an older daemon ignores the message), and that this client
    // reads packed cells (an older daemon ignores the field and sends `changes`).
    let mut sent_caps = crate::display::ClientCaps { packed_cells: true, console_zoom: console.is_some(), ..caps.client_caps() };
    send(&mut out_stream, &ClientMsg::Caps(sent_caps))?;

    let guest = how.is_guest();
    if !guest {
        // Also says that this client can watch, so that `attach -c` elsewhere does not end it.
        send(&mut out_stream, &ClientMsg::Control(Control::Here { name: how.name.clone(), from: how.from.clone() }))?;
    }
    let shows = crate::view::Shows {
        kitty: caps.kitty_graphics,
        layers: sent_caps.image_layers,
        vt: caps.vt,
        colour: caps.depth != crate::display::ColorDepth::Mono,
    };
    let screen = Arc::new(Mutex::new(Screen {
        caps,
        detected: caps.depth,
        shows,
        console,
        text_size: None,
        transmitted: Default::default(),
        active: Default::default(),
        view: guest.then(|| crate::view::View::new(shows, true, (w, h))),
        guest,
    }));

    // A per-system theme rides over ssh as TETRON_WM_THEME: apply it to this
    // daemon's config as soon as we attach.
    if let Ok(theme) = std::env::var("TETRON_WM_THEME") {
        if !theme.is_empty() && !guest {
            send(&mut out_stream, &ClientMsg::SetTheme(theme))?;
        }
    }

    let cfg = crate::config::Config::load();
    let (keymap, warns) = crate::keymap::Keymap::new(&cfg.keys, cfg.leader.as_deref());
    for w in warns {
        crate::dbg_log(&format!("keymap: {w}"));
    }

    // Dictation: this client owns the microphone, so it starts the provider (an
    // optional addon, tetron-stt) and forwards what it says to the daemon.
    let dictate_cmd: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let mut provider: Option<crate::dictation::Provider> = None;
    let forward = {
        let to_daemon = Arc::new(Mutex::new(stream.try_clone()?));
        move |ev: crate::dictation::DictationEvent| {
            let mut s = to_daemon.lock().unwrap_or_else(|e| e.into_inner());
            let _ = send(&mut s, &ClientMsg::Dictation(ev));
        }
    };

    let flags = Arc::new(Mutex::new(Flags::default()));
    let detached = Arc::new(AtomicBool::new(false));
    let reload = Arc::new(AtomicBool::new(false));
    let switch: Arc<Mutex<Option<crate::systems::SwitchSpec>>> = Arc::new(Mutex::new(None));
    let fullscreen: Arc<Mutex<Option<Vec<String>>>> = Arc::new(Mutex::new(None));
    // A message from the daemon to print once the terminal is restored.
    let notice: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    // Reader thread: socket frames → ANSI → stdout.
    {
        let flags = flags.clone();
        let detached = detached.clone();
        let reload = reload.clone();
        let switch = switch.clone();
        let fullscreen = fullscreen.clone();
        let notice = notice.clone();
        let dictate_cmd = dictate_cmd.clone();
        let screen = screen.clone();
        let reader_stream = stream.try_clone()?;
        std::thread::spawn(move || {
            let mut r = BufReader::new(reader_stream);
            let mut line = String::new();
            loop {
                line.clear();
                match r.read_line(&mut line) {
                    Ok(0) | Err(_) => {
                        if guest {
                            notice.lock().unwrap().get_or_insert_with(|| "the connection to the session is closed".into());
                        }
                        break;
                    }
                    Ok(_) => {
                        if let Ok(mut msg) = serde_json::from_str::<FrameMsg>(line.trim()) {
                            let f = msg.flags;
                            *flags.lock().unwrap() = f;
                            // An older daemon does not know guests and would hand this one the
                            // whole session.
                            if guest && !f.detach && f.role != Some(ClientRole::GuestViewing) {
                                *notice.lock().unwrap() = Some("the running session is older than this program; its user has to run `tetron-wm reload` first".into());
                                break;
                            }
                            if let Some(text) = msg.notice.take() {
                                *notice.lock().unwrap() = Some(text);
                            }
                            // What the daemon asks a client to do is for the host. The client of
                            // a guest may run as the host user (a forced ssh command), so it
                            // ignores this even if it arrives (WMSHARE-002).
                            if guest || f.role == Some(ClientRole::HostViewing) {
                                msg.dictate = None;
                                msg.clipboard = None;
                                msg.switch_to = None;
                                msg.fullscreen = None;
                            }
                            if let Some(cmd) = msg.dictate.take() {
                                *dictate_cmd.lock().unwrap() = Some(cmd);
                            }
                            if let Some(spec) = msg.switch_to.take() {
                                crate::dbg_log(&format!("client: switch requested → {} ({})", spec.name, spec.host));
                                *switch.lock().unwrap() = Some(spec);
                            }
                            if let Some(argv) = msg.fullscreen.take() {
                                crate::dbg_log(&format!("client: full screen requested: {argv:?}"));
                                *fullscreen.lock().unwrap() = Some(argv);
                            }
                            screen.lock().unwrap_or_else(|e| e.into_inner()).show(msg);
                            if f.reload {
                                reload.store(true, Ordering::SeqCst);
                                break;
                            }
                            if f.detach {
                                break;
                            }
                        }
                    }
                }
            }
            detached.store(true, Ordering::SeqCst);
        });
    }

    // On a bare Linux console, gpm provides the mouse (the VT emits no xterm
    // mouse sequences). No-op on GUI terminals / non-Linux.
    {
        let mut out = out_stream.try_clone()?;
        let (flags, screen, detached) = (flags.clone(), screen.clone(), detached.clone());
        let mut last_click: Option<(Point, std::time::Instant)> = None;
        let mut grab: Option<Grab> = None;
        crate::gpm::start(move |ev| {
            let f = *flags.lock().unwrap();
            if guest || f.role == Some(ClientRole::HostViewing) {
                // A button held while control moved is no longer ours.
                grab = None;
                let act = screen.lock().unwrap_or_else(|e| e.into_inner()).act(|v| v.mouse(ev));
                if follow_up(&mut out, act)? {
                    detached.store(true, Ordering::SeqCst);
                }
                return Ok(());
            }
            route_mouse(&mut out, &f, ev, &mut last_click, &mut grab)
        });
    }

    let mut leader = false;
    // Set after leader Tab / Shift+Tab: further bare Tab / Shift+Tab keep
    // stepping focus without the leader, Enter / Esc end the cycle (consumed),
    // and any other key ends it and is handled normally.
    let mut cycling = false;
    let mut last_click: Option<(Point, std::time::Instant)> = None;
    let mut grab: Option<Grab> = None;
    // Whether this client watched at the last look, and the last key while keys are held back:
    // after it lost control (see TYPING_PAUSE), and after it asked for it.
    let mut watching = true;
    let mut typing: Option<std::time::Instant> = None;
    let mut route_input = || -> std::io::Result<()> { loop {
        if detached.load(Ordering::SeqCst) {
            break;
        }
        // A click on the tray mic asked for a provider command.
        let asked = dictate_cmd.lock().unwrap().take();
        if let Some(what) = asked {
            crate::dictation::dispatch(&mut provider, &crate::config::Config::load(), &what, &forward);
        }
        // Keys, the mouse and resizes end this wait at once; the timeout only bounds how late
        // a detach or a dictation request from the daemon is seen.
        let ready = event::poll(CLIENT_IDLE_POLL)?;
        let f = *flags.lock().unwrap();
        let watched = std::mem::replace(&mut watching, guest || f.role == Some(ClientRole::HostViewing));
        if watching && !watched {
            (leader, cycling, grab) = (false, false, None);
            typing = Some(std::time::Instant::now());
            // Ends the program and frees the microphone.
            provider = None;
        }
        if ready {
            match event::read()? {
                // A viewer: keys and the mouse move the view, nothing goes to the session.
                Event::Key(k) if watching => {
                    if k.kind == KeyEventKind::Release {
                        continue;
                    }
                    if typing.take().is_some_and(|last| last.elapsed() < TYPING_PAUSE) {
                        typing = Some(std::time::Instant::now());
                        continue;
                    }
                    if std::mem::take(&mut leader) {
                        if keymap.action(k.code) == Some("detach") {
                            follow_up(&mut out_stream, ViewAct::Leave)?;
                            break;
                        }
                        continue;
                    }
                    if keymap.is_leader(k.code, k.modifiers) {
                        leader = true;
                        continue;
                    }
                    let ctrl_alt = k.modifiers.contains(KeyModifiers::CONTROL | KeyModifiers::ALT);
                    // Before the screen is locked: a slow connection may hold it for long, and
                    // leaving must always work.
                    if k.code == KeyCode::Char('q') && (k.modifiers.is_empty() || ctrl_alt) {
                        follow_up(&mut out_stream, ViewAct::Leave)?;
                        break;
                    }
                    if (k.modifiers - KeyModifiers::SHIFT).is_empty() {
                        let act = screen.lock().unwrap_or_else(|e| e.into_inner()).act(|v| v.key(k.code));
                        if follow_up(&mut out_stream, act)? {
                            break;
                        }
                        // What the user types next is for the desktop, but control arrives
                        // only after the answer of the daemon: a "q" must not leave.
                        if act == ViewAct::Take {
                            typing = Some(std::time::Instant::now());
                        }
                    }
                }
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                    let ctrl_alt = ctrl && k.modifiers.contains(KeyModifiers::ALT);
                    let is_leader = keymap.is_leader(k.code, k.modifiers);
                    // Every key ends a focus cycle unless its branch re-arms it.
                    let was_cycling = std::mem::take(&mut cycling);
                    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
                    // kmscon and the Linux VT send the Backspace key as Ctrl-H
                    // (0x08), not DEL (0x7f)/KeyCode::Backspace, so none of
                    // tetron-wm's text fields would erase (they match Backspace).
                    // Normalize it to Backspace for all of tetron-wm's own key
                    // routing below; the app-passthrough path keeps the raw key
                    // (raw_code/raw_mods) so Ctrl-H still reaches apps (readline,
                    // emacs). Terminals that send DEL already arrive as Backspace.
                    let raw_code = k.code;
                    let raw_mods = k.modifiers;
                    let mut k = k;
                    if matches!(k.code, KeyCode::Char('h')) && k.modifiers == KeyModifiers::CONTROL {
                        k.code = KeyCode::Backspace;
                        k.modifiers = KeyModifiers::NONE;
                    }

                    // Global clipboard shortcuts (classic terminal bindings),
                    // handled before any mode routing so they work everywhere:
                    //   Shift+Insert  -> paste the primary (mouse) selection
                    //   Ctrl+Shift+C  -> copy the selection (clipboard + host OSC 52)
                    //   Ctrl+Shift+V  -> paste the clipboard
                    if shift && k.code == KeyCode::Insert {
                        send(&mut out_stream, &ClientMsg::PastePrimary)?;
                    } else if ctrl && shift && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('C')) {
                        send(&mut out_stream, &ClientMsg::CopySelection)?;
                    } else if ctrl && shift && matches!(k.code, KeyCode::Char('v') | KeyCode::Char('V')) {
                        send(&mut out_stream, &ClientMsg::PasteClipboard)?;
                    } else if shift && k.code == KeyCode::PageUp {
                        send(&mut out_stream, &ClientMsg::ScrollFocused(1))?;
                    } else if shift && k.code == KeyCode::PageDown {
                        send(&mut out_stream, &ClientMsg::ScrollFocused(-1))?;
                    } else if f.confirm_close {
                        // The confirm-close dialog is modal: Enter/y confirm, Esc/n cancel.
                        leader = false;
                        match k.code {
                            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                                send(&mut out_stream, &ClientMsg::ConfirmCloseYes)?
                            }
                            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                                send(&mut out_stream, &ClientMsg::ConfirmCloseNo)?
                            }
                            _ => {}
                        }
                    } else if f.launch_warn {
                        // The launch-warning dialog is modal: Enter/y launches, Esc/n cancels.
                        leader = false;
                        match k.code {
                            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                                send(&mut out_stream, &ClientMsg::LaunchWarnYes)?
                            }
                            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                                send(&mut out_stream, &ClientMsg::LaunchWarnNo)?
                            }
                            _ => {}
                        }
                    } else if f.power_editing {
                        // The Add Remote form is modal: forward typing + field nav.
                        leader = false;
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::PowerFormCancel)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::PowerFormCommit)?,
                            KeyCode::Tab | KeyCode::Down => send(&mut out_stream, &ClientMsg::PowerFormNext)?,
                            KeyCode::BackTab | KeyCode::Up => send(&mut out_stream, &ClientMsg::PowerFormPrev)?,
                            KeyCode::Left => send(&mut out_stream, &ClientMsg::PowerFormLeft)?,
                            KeyCode::Right => send(&mut out_stream, &ClientMsg::PowerFormRight)?,
                            KeyCode::Backspace => send(&mut out_stream, &ClientMsg::PowerFormBackspace)?,
                            KeyCode::Char(c) if !ctrl => send(&mut out_stream, &ClientMsg::PowerFormChar(c))?,
                            _ => {}
                        }
                    } else if f.clipmenu_open {
                        // Clipboard history popover: typing filters; Alt+c/p/d, Insert, Delete act.
                        use crate::clipmenu::ClipKey as K;
                        let alt = k.modifiers.contains(KeyModifiers::ALT) && !ctrl;
                        // Action letters: Shift+Alt+letter (GUI shortcuts rarely take
                        // it; plain Alt+letter works too), or the leader then the
                        // letter, which no GUI ever sees.
                        let action_letter = |c: char| match c.to_ascii_lowercase() {
                            'c' => Some(K::Copy),
                            'p' => Some(K::Pin),
                            'd' => Some(K::Delete),
                            _ => None,
                        };
                        let key = if leader {
                            // Leader pending inside the popover: next key is an action.
                            leader = false;
                            match k.code {
                                KeyCode::Char(c) => action_letter(c),
                                _ => None,
                            }
                        } else if is_leader {
                            leader = true;
                            None
                        } else {
                            // Ctrl+C, Ctrl+D, Ctrl+P and the other terminal control
                            // keys, and F-keys, are never reused here.
                            match (k.code, ctrl) {
                                (KeyCode::Up, _) => Some(K::Up),
                                (KeyCode::Down, _) => Some(K::Down),
                                (KeyCode::PageUp, _) => Some(K::PageUp),
                                (KeyCode::PageDown, _) => Some(K::PageDown),
                                (KeyCode::Home, _) => Some(K::Home),
                                (KeyCode::End, _) => Some(K::End),
                                (KeyCode::Enter, _) => Some(K::Enter),
                                (KeyCode::Esc, _) => Some(K::Esc),
                                (KeyCode::Backspace, _) => Some(K::Backspace),
                                (KeyCode::Tab, _) => Some(K::Pause),
                                (KeyCode::Insert, _) => Some(K::Pin),
                                (KeyCode::Delete, _) => Some(K::Delete),
                                (KeyCode::Char(c), false) if alt => action_letter(c),
                                (KeyCode::Char(c), false) => Some(K::Char(c)),
                                _ => None,
                            }
                        };
                        if let Some(key) = key {
                            send(&mut out_stream, &ClientMsg::ClipMenuKey(key))?;
                        }
                    } else if f.window_picker {
                        // Window picker is modal: arrows / Tab / j k move, Enter or
                        // a digit picks, Esc / q closes, other keys are ignored.
                        leader = false;
                        let msg = match k.code {
                            KeyCode::Up | KeyCode::BackTab | KeyCode::Char('k') => Some(ClientMsg::WindowPickerStep(-1)),
                            KeyCode::Down | KeyCode::Tab | KeyCode::Char('j') => Some(ClientMsg::WindowPickerStep(1)),
                            KeyCode::Enter => Some(ClientMsg::WindowPickerEnter),
                            KeyCode::Esc | KeyCode::Char('q') => Some(ClientMsg::WindowPickerEsc),
                            KeyCode::Char(c @ '1'..='9') => Some(ClientMsg::WindowPickerNumber(c as u8 - b'0')),
                            _ => None,
                        };
                        if let Some(msg) = msg {
                            send(&mut out_stream, &msg)?;
                        }
                    } else if f.tray_info {
                        // Info menu (leader i) or notifications (leader b): arrows / Tab move, Enter
                        // opens the row, Esc or the leader closes.
                        leader = false;
                        use crate::tray::TrayKey as T;
                        let key = match k.code {
                            KeyCode::Up | KeyCode::BackTab => Some(T::Up),
                            KeyCode::Down | KeyCode::Tab => Some(T::Down),
                            KeyCode::Enter => Some(T::Enter),
                            KeyCode::Esc => Some(T::Esc),
                            _ if is_leader => Some(T::Esc),
                            _ => None,
                        };
                        if let Some(key) = key {
                            send(&mut out_stream, &ClientMsg::TrayKey(key))?;
                        }
                    } else if f.tray_volume {
                        // Volume popover (opened by click or leader =): Left / Right
                        // level, Up / Down rows, Enter, m / Space mute, Esc. The
                        // leader closes it; other keys are ignored while it is open.
                        leader = false;
                        use crate::tray::TrayKey as T;
                        let key = match k.code {
                            KeyCode::Left | KeyCode::Char('-') => Some(T::Left),
                            KeyCode::Right | KeyCode::Char('=') | KeyCode::Char('+') => Some(T::Right),
                            KeyCode::Up => Some(T::Up),
                            KeyCode::Down => Some(T::Down),
                            KeyCode::Enter => Some(T::Enter),
                            KeyCode::Char('m') | KeyCode::Char('M') | KeyCode::Char(' ') => Some(T::Mute),
                            KeyCode::Esc => Some(T::Esc),
                            _ if is_leader => Some(T::Esc),
                            _ => None,
                        };
                        if let Some(key) = key {
                            send(&mut out_stream, &ClientMsg::TrayKey(key))?;
                        }
                    } else if f.tray_brightness {
                        // Brightness popover (click or leader -): Left / Right
                        // level, Enter or Esc closes; the leader closes it too.
                        leader = false;
                        use crate::tray::TrayKey as T;
                        let key = match k.code {
                            KeyCode::Left | KeyCode::Char('-') => Some(T::Left),
                            KeyCode::Right | KeyCode::Char('=') | KeyCode::Char('+') => Some(T::Right),
                            KeyCode::Enter => Some(T::Enter),
                            KeyCode::Esc => Some(T::Esc),
                            _ if is_leader => Some(T::Esc),
                            _ => None,
                        };
                        if let Some(key) = key {
                            send(&mut out_stream, &ClientMsg::TrayKey(key))?;
                        }
                    } else if f.move_mode {
                        // Keyboard move mode is modal: arrows step 1 cell (Shift: 5),
                        // r toggles resize, Enter keeps, Esc undoes. Other keys
                        // are swallowed so a stray key never reaches the app.
                        leader = false;
                        let n = if shift { 5 } else { 1 };
                        let msg = match k.code {
                            KeyCode::Left => Some(ClientMsg::MoveModeStep { dx: -n, dy: 0 }),
                            KeyCode::Right => Some(ClientMsg::MoveModeStep { dx: n, dy: 0 }),
                            KeyCode::Up => Some(ClientMsg::MoveModeStep { dx: 0, dy: -n }),
                            KeyCode::Down => Some(ClientMsg::MoveModeStep { dx: 0, dy: n }),
                            KeyCode::Char('r') | KeyCode::Char('R') => Some(ClientMsg::MoveModeToggleResize),
                            KeyCode::Enter => Some(ClientMsg::MoveModeEnd { cancel: false }),
                            KeyCode::Esc => Some(ClientMsg::MoveModeEnd { cancel: true }),
                            _ => None,
                        };
                        if let Some(msg) = msg {
                            send(&mut out_stream, &msg)?;
                        }
                    } else if was_cycling && !is_leader && matches!(k.code, KeyCode::Tab | KeyCode::BackTab | KeyCode::Enter | KeyCode::Esc) {
                        // Sticky focus cycle (see `cycling`).
                        match k.code {
                            KeyCode::Tab => { send(&mut out_stream, &ClientMsg::FocusNext)?; cycling = true; }
                            KeyCode::BackTab => { send(&mut out_stream, &ClientMsg::FocusPrev)?; cycling = true; }
                            _ => {}
                        }
                    } else if f.power_dialog {
                        // Power confirm / forget dialog: Enter/y confirms, Esc/n cancels.
                        leader = false;
                        match k.code {
                            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                                send(&mut out_stream, &ClientMsg::PowerKeyConfirm)?
                            }
                            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                                send(&mut out_stream, &ClientMsg::PowerKeyCancel)?
                            }
                            _ => {}
                        }
                    } else if leader {
                        leader = false;
                        match (keymap.action(k.code), k.code) {
                            (Some("spotlight"), _) => send(&mut out_stream, &ClientMsg::ToggleSpotlight)?,
                            (Some("launcher"), _) => send(&mut out_stream, &ClientMsg::ToggleMenu)?,
                            (Some("maximize"), _) => send(&mut out_stream, &ClientMsg::MaximizeFocused)?,
                            (Some("minimize"), _) => send(&mut out_stream, &ClientMsg::MinimizeFocused)?,
                            (Some("focus_next"), _) => { send(&mut out_stream, &ClientMsg::FocusNext)?; cycling = true; }
                            (Some("focus_prev"), _) => { send(&mut out_stream, &ClientMsg::FocusPrev)?; cycling = true; }
                            (Some("windows"), _) => send(&mut out_stream, &ClientMsg::WindowPickerOpen)?,
                            (Some("move"), _) => send(&mut out_stream, &ClientMsg::MoveModeStart)?,
                            (Some("volume"), _) => send(&mut out_stream, &ClientMsg::VolumeOpen)?,
                            (Some("brightness"), _) => send(&mut out_stream, &ClientMsg::BrightnessOpen)?,
                            (Some("info"), _) => send(&mut out_stream, &ClientMsg::InfoOpen)?,
                            (Some("notifications"), _) => send(&mut out_stream, &ClientMsg::NotifsOpen)?,
                            (Some("guests"), _) => send(&mut out_stream, &ClientMsg::GuestMenuOpen)?,
                            (Some("close"), _) => send(&mut out_stream, &ClientMsg::CloseFocused)?,
                            (Some("snap_left"), _) => send(&mut out_stream, &ClientMsg::SnapFocused(SnapZone::Left))?,
                            (Some("snap_right"), _) => send(&mut out_stream, &ClientMsg::SnapFocused(SnapZone::Right))?,
                            (Some("store"), _) => send(&mut out_stream, &ClientMsg::OpenStore)?,
                            (Some("settings"), _) => send(&mut out_stream, &ClientMsg::OpenSettings)?,
                            (Some("activity"), _) => send(&mut out_stream, &ClientMsg::OpenActivity)?,
                            (Some("assistant"), _) => send(&mut out_stream, &ClientMsg::ToggleAssistant)?,
                            (Some("clipboard"), _) => send(&mut out_stream, &ClientMsg::ClipMenuToggle)?,
                            (Some("select"), _) => send(&mut out_stream, &ClientMsg::ToggleSelectMode)?,
                            (Some("copy"), _) => send(&mut out_stream, &ClientMsg::CopySelection)?,
                            (Some("paste"), _) => send(&mut out_stream, &ClientMsg::PasteClipboard)?,
                            (Some("help"), _) => send(&mut out_stream, &ClientMsg::ToggleHelp)?,
                            (Some("rename"), _) => send(&mut out_stream, &ClientMsg::RenameFocused)?,
                            (Some("tile"), _) => send(&mut out_stream, &ClientMsg::TileAll)?,
                            (Some("show_desktop"), _) => send(&mut out_stream, &ClientMsg::ShowDesktopToggle)?,
                            (Some("context_menu"), _) => send(&mut out_stream, &ClientMsg::ContextMenuOpen)?,
                            (Some("screensaver"), _) => send(&mut out_stream, &ClientMsg::Screensaver { mode: crate::screensaver::SaverMode::Toggle, effect: None })?,
                            (Some("cast"), _) => send(&mut out_stream, &ClientMsg::CastToggle)?,
                            // The session decides: the tetron-stt TUI, or the provider via the frame.
                            (Some("dictate"), _) => send(&mut out_stream, &ClientMsg::Dictate("toggle".into()))?,
                            (Some("dictate_mode"), _) => send(&mut out_stream, &ClientMsg::Dictate("mode".into()))?,
                            (Some("screenshot"), _) => send(&mut out_stream, &ClientMsg::Screenshot(String::new()))?,
                            (Some("auto_tile"), _) => send(&mut out_stream, &ClientMsg::ToggleAutoTile)?,
                            (Some("detach"), _) => { send(&mut out_stream, &ClientMsg::Control(Control::Leave))?; break; } // detach (apps persist)
                            (Some("shutdown"), _) => { send(&mut out_stream, &ClientMsg::Shutdown)?; break; }
                            (_, KeyCode::Char(c @ '1'..='9')) => send(&mut out_stream, &ClientMsg::SendToCell(c as u8 - b'0'))?,
                            _ => {}
                        }
                    } else if is_leader {
                        // Before the Logs / Help / launcher / dir-picker branches:
                        // those used to swallow the leader, so no leader shortcut
                        // worked while one of them had focus.
                        leader = true;
                    } else if f.desktop_menu {
                        // The desktop right-click menu: arrows move, Enter acts,
                        // Esc closes; other keys are ignored while it is open.
                        use crate::session::MenuKey as M;
                        let key = match k.code {
                            KeyCode::Up => Some(M::Up),
                            KeyCode::Down | KeyCode::Tab => Some(M::Down),
                            KeyCode::BackTab => Some(M::Up),
                            KeyCode::Enter => Some(M::Enter),
                            KeyCode::Esc => Some(M::Esc),
                            _ => None,
                        };
                        if let Some(key) = key {
                            send(&mut out_stream, &ClientMsg::DesktopMenuKey(key))?;
                        }
                    } else if f.logs_focused {
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::LogsClose)?,
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::LogsUp)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::LogsDown)?,
                            KeyCode::PageUp => send(&mut out_stream, &ClientMsg::LogsPageUp)?,
                            KeyCode::PageDown => send(&mut out_stream, &ClientMsg::LogsPageDown)?,
                            KeyCode::Char('c') | KeyCode::Char('C') => send(&mut out_stream, &ClientMsg::LogsCopy)?,
                            KeyCode::Char('r') | KeyCode::Char('R') => send(&mut out_stream, &ClientMsg::LogsRefresh)?,
                            _ => {}
                        }
                    } else if f.help_focused {
                        // The help window is focused: navigation keys scroll it,
                        // Esc / q / Enter / ? close it, every other key is ignored
                        // (it is a reference, a stray key must not dismiss it).
                        if let Some(msg) = help_key(k.code) {
                            send(&mut out_stream, &msg)?;
                        }
                    } else if f.launcher_open {
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::LauncherEsc)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::LauncherEnter)?,
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::LauncherUp)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::LauncherDown)?,
                            KeyCode::Left => send(&mut out_stream, &ClientMsg::LauncherLeft)?,
                            KeyCode::Right => send(&mut out_stream, &ClientMsg::LauncherRight)?,
                            KeyCode::Backspace => send(&mut out_stream, &ClientMsg::LauncherBackspace)?,
                            KeyCode::Char(c) if f.spotlight_open && !ctrl => send(&mut out_stream, &ClientMsg::LauncherChar(c))?,
                            _ => {}
                        }
                    } else if f.dirpicker_open && f.dirpicker_creating {
                        // Typing a new folder name.
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::DirPickerCancel)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::DirPickerConfirm)?,
                            KeyCode::Backspace => send(&mut out_stream, &ClientMsg::DirPickerBackspace)?,
                            KeyCode::Char(c) if !ctrl => send(&mut out_stream, &ClientMsg::DirPickerChar(c))?,
                            _ => {}
                        }
                    } else if f.dirpicker_open {
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::DirPickerCancel)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::DirPickerConfirm)?,
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::DirPickerUp)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::DirPickerDown)?,
                            KeyCode::Right => send(&mut out_stream, &ClientMsg::DirPickerExpand)?,
                            KeyCode::Left => send(&mut out_stream, &ClientMsg::DirPickerCollapse)?,
                            KeyCode::Char('.') => send(&mut out_stream, &ClientMsg::DirPickerToggleHidden)?,
                            KeyCode::Char('n') | KeyCode::Char('N') => send(&mut out_stream, &ClientMsg::DirPickerNewFolder)?,
                            _ => {}
                        }
                    } else if f.settings_focused && f.settings_editing {
                        // A text field, the Apps add form or the Apps dialog: forward
                        // typed characters; Left / Right switch the dialog's
                        // buttons (the text fields ignore them).
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::SettingsCancelEdit)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::SettingsToggle)?,
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::SettingsUp)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::SettingsDown)?,
                            KeyCode::Left => send(&mut out_stream, &ClientMsg::SettingsLeft)?,
                            KeyCode::Right => send(&mut out_stream, &ClientMsg::SettingsRight)?,
                            // The Apps dialog's list of apps: PageUp / PageDown page it.
                            KeyCode::PageDown => send(&mut out_stream, &ClientMsg::SettingsNextSection)?,
                            KeyCode::PageUp => send(&mut out_stream, &ClientMsg::SettingsPrevSection)?,
                            KeyCode::Backspace => send(&mut out_stream, &ClientMsg::SettingsBackspace)?,
                            KeyCode::Char(c) if !ctrl => send(&mut out_stream, &ClientMsg::SettingsChar(c))?,
                            _ => {}
                        }
                    } else if f.settings_focused {
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::SettingsClose)?,
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::SettingsUp)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::SettingsDown)?,
                            KeyCode::Left => send(&mut out_stream, &ClientMsg::SettingsLeft)?,
                            KeyCode::Right => send(&mut out_stream, &ClientMsg::SettingsRight)?,
                            // Tab / Shift+Tab move focus between the section list and
                            // the rows (like mc's panels); Up / Down then move inside
                            // the focused pane. PageDown / PageUp switch section
                            // directly from either pane.
                            KeyCode::Tab | KeyCode::BackTab => send(&mut out_stream, &ClientMsg::SettingsTogglePane)?,
                            KeyCode::PageDown => send(&mut out_stream, &ClientMsg::SettingsNextSection)?,
                            KeyCode::PageUp => send(&mut out_stream, &ClientMsg::SettingsPrevSection)?,
                            KeyCode::Enter | KeyCode::Char(' ') => send(&mut out_stream, &ClientMsg::SettingsToggle)?,
                            _ => {}
                        }
                    } else if f.activity_focused && f.activity_confirming {
                        // Kill-confirm overlay: Enter / y confirm, Esc / n cancel.
                        match k.code {
                            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => send(&mut out_stream, &ClientMsg::ActivityCancelKill)?,
                            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => send(&mut out_stream, &ClientMsg::ActivityConfirmKill)?,
                            _ => {}
                        }
                    } else if f.activity_focused {
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::ActivityClose)?,
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::ActivityUp)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::ActivityDown)?,
                            KeyCode::Enter | KeyCode::Char('k') => send(&mut out_stream, &ClientMsg::ActivityKill)?,
                            KeyCode::Char('K') => send(&mut out_stream, &ClientMsg::ActivityKillDead)?,
                            KeyCode::Char('r') | KeyCode::Char('R') => send(&mut out_stream, &ClientMsg::ActivityRefresh)?,
                            _ => {}
                        }
                    } else if f.filemanager_focused && f.filemanager_editing {
                        // New-folder / rename overlay: forward typed characters.
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::FileManagerCancel)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::FileManagerCommit)?,
                            KeyCode::Backspace => send(&mut out_stream, &ClientMsg::FileManagerBackspace)?,
                            KeyCode::Char(c) if !ctrl => send(&mut out_stream, &ClientMsg::FileManagerChar(c))?,
                            _ => {}
                        }
                    } else if f.filemanager_focused && f.filemanager_context {
                        // Context menu open: Up/Down move its highlight, Enter
                        // performs the highlighted action, Esc dismisses it —
                        // none of these should reach normal file navigation.
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::FileManagerCancel)?,
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::FileManagerUp)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::FileManagerDown)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::FileManagerCommit)?,
                            _ => {}
                        }
                    } else if f.filemanager_focused {
                        match (k.code, ctrl) {
                            (KeyCode::Esc, _) => send(&mut out_stream, &ClientMsg::FileManagerClose)?,
                            (KeyCode::Up, _) => send(&mut out_stream, &ClientMsg::FileManagerUp)?,
                            (KeyCode::Down, _) => send(&mut out_stream, &ClientMsg::FileManagerDown)?,
                            (KeyCode::Left, _) => send(&mut out_stream, &ClientMsg::FileManagerLeft)?,
                            (KeyCode::Right, _) => send(&mut out_stream, &ClientMsg::FileManagerRight)?,
                            (KeyCode::Enter, _) => send(&mut out_stream, &ClientMsg::FileManagerActivate)?,
                            (KeyCode::Backspace, _) => send(&mut out_stream, &ClientMsg::FileManagerParent)?,
                            (KeyCode::Char('c'), true) => send(&mut out_stream, &ClientMsg::FileManagerCopy)?,
                            (KeyCode::Char('x'), true) => send(&mut out_stream, &ClientMsg::FileManagerCut)?,
                            (KeyCode::Char('v'), true) => send(&mut out_stream, &ClientMsg::FileManagerPaste)?,
                            (KeyCode::Char('n'), true) => send(&mut out_stream, &ClientMsg::FileManagerNewFolder)?,
                            (KeyCode::Delete, _) => send(&mut out_stream, &ClientMsg::FileManagerDelete)?,
                            (KeyCode::F(2), _) => send(&mut out_stream, &ClientMsg::FileManagerRename)?,
                            (KeyCode::Char('1'), false) => send(&mut out_stream, &ClientMsg::FileManagerViewIcon)?,
                            (KeyCode::Char('2'), false) => send(&mut out_stream, &ClientMsg::FileManagerViewList)?,
                            (KeyCode::Char('3'), false) => send(&mut out_stream, &ClientMsg::FileManagerViewColumns)?,
                            (KeyCode::Char(' '), false) => send(&mut out_stream, &ClientMsg::FileManagerTogglePreview)?,
                            (KeyCode::Char('.'), false) => send(&mut out_stream, &ClientMsg::FileManagerToggleHidden)?,
                            (KeyCode::Char('t'), true) => send(&mut out_stream, &ClientMsg::FileManagerNewTab)?,
                            (KeyCode::Char('w'), true) => send(&mut out_stream, &ClientMsg::FileManagerCloseTab)?,
                            // Tab: keyboard focus between the left pane (places, drives) and the listing.
                            (KeyCode::Tab, false) => send(&mut out_stream, &ClientMsg::FileManagerFocusPane)?,
                            (KeyCode::PageDown, true) => send(&mut out_stream, &ClientMsg::FileManagerNextTab)?,
                            _ => {}
                        }
                    } else if f.desktop_editing {
                        // Desktop rename / new-folder overlay: forward typed chars.
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::DesktopCancel)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::DesktopCommit)?,
                            KeyCode::Backspace => send(&mut out_stream, &ClientMsg::DesktopBackspace)?,
                            KeyCode::Char(c) if !ctrl => send(&mut out_stream, &ClientMsg::DesktopChar(c))?,
                            _ => {}
                        }
                    } else if f.renaming {
                        // Window rename overlay: forward typed chars to the rename buffer.
                        match k.code {
                            KeyCode::Esc => send(&mut out_stream, &ClientMsg::RenameCancel)?,
                            KeyCode::Enter => send(&mut out_stream, &ClientMsg::RenameCommit)?,
                            KeyCode::Backspace => send(&mut out_stream, &ClientMsg::RenameBackspace)?,
                            KeyCode::Char(c) if !ctrl => send(&mut out_stream, &ClientMsg::RenameChar(c))?,
                            _ => {}
                        }
                    } else if let Some(key) = image_key(k.code).filter(|_| f.image_focused && !ctrl && !ctrl_alt) {
                        // The focused image viewer: after every overlay and
                        // text field, so those keep their keys.
                        send(&mut out_stream, &ClientMsg::ImageKey(key))?;
                    } else if ctrl_alt {
                        match k.code {
                            KeyCode::Char('q') => { send(&mut out_stream, &ClientMsg::Control(Control::Leave))?; break; }
                            KeyCode::Up => send(&mut out_stream, &ClientMsg::MaximizeFocused)?,
                            KeyCode::Down => send(&mut out_stream, &ClientMsg::MinimizeFocused)?,
                            KeyCode::Left => send(&mut out_stream, &ClientMsg::SnapFocused(SnapZone::Left))?,
                            KeyCode::Right => send(&mut out_stream, &ClientMsg::SnapFocused(SnapZone::Right))?,
                            _ => send(&mut out_stream, &ClientMsg::Key(encode_key(raw_code, raw_mods, f.app_cursor)))?,
                        }
                    } else if f.no_window && !ctrl && matches!(k.code, KeyCode::Enter | KeyCode::Char(' ')) {
                        // Empty desktop (nothing to receive input): Enter / Space open
                        // the launcher. Esc never opens anything.
                        send(&mut out_stream, &ClientMsg::ToggleMenu)?;
                    } else {
                        send(&mut out_stream, &ClientMsg::Key(encode_key(raw_code, raw_mods, f.app_cursor)))?;
                    }
                }
                Event::Mouse(me) => {
                    // A click ends a keyboard focus cycle (Tab goes to the app again).
                    if matches!(me.kind, crossterm::event::MouseEventKind::Down(_)) {
                        cycling = false;
                    }
                    let p = Point::new(me.column as i32, me.row as i32);
                    let mods = crate::mouse::MouseMods {
                        shift: me.modifiers.contains(KeyModifiers::SHIFT),
                        ctrl: me.modifiers.contains(KeyModifiers::CONTROL),
                        alt: me.modifiers.contains(KeyModifiers::ALT),
                    };
                    if let Some(ev) = to_mouse_input(&me, p, mods) {
                        if watching {
                            let act = screen.lock().unwrap_or_else(|e| e.into_inner()).act(|v| v.mouse(ev));
                            if follow_up(&mut out_stream, act)? {
                                break;
                            }
                            continue;
                        }
                        route_mouse(&mut out_stream, &f, ev, &mut last_click, &mut grab)?;
                    }
                }
                Event::Resize(nc, nr) => {
                    // A VTium zoom (console text size) changes the cell, not
                    // only the grid: report it, so the picture wallpaper and
                    // images are sized for the new cell.
                    let px = crate::terminal::cell_px();
                    if px != sent_caps.cell_px {
                        crate::dbg_log(&format!("client: cell size {:?} -> {px:?}", sent_caps.cell_px));
                        sent_caps.cell_px = px;
                        send(&mut out_stream, &ClientMsg::Caps(sent_caps))?;
                    }
                    if let Some(v) = screen.lock().unwrap_or_else(|e| e.into_inner()).view.as_mut().filter(|v| v.watching()) {
                        v.resize(nc as i32, nr as i32);
                    }
                    send(&mut out_stream, &ClientMsg::Resize { w: nc as i32, h: nr as i32, takeover: false, taker: None, view: None })?
                }
                _ => {}
            }
        }
    }
    Ok(()) };
    match route_input() {
        // The daemon left (reload, detach, takeover) while input was on its way to it. The
        // reader thread has its last message, which says why, and is about to finish.
        Err(e) if matches!(e.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset) => {
            let t = std::time::Instant::now();
            while !detached.load(Ordering::SeqCst) && t.elapsed() < LAST_MESSAGE_WAIT {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        other => other?,
    }

    // Detach: dropping `term` restores the screen; dropping the socket signals
    // the daemon, which keeps the session alive.
    drop(term);
    if let Some(text) = notice.lock().unwrap().take() {
        eprintln!("tetron-wm: {text}");
    }
    if let Some(argv) = fullscreen.lock().unwrap().take() {
        return Ok(ClientExit::Fullscreen(argv));
    }
    if let Some(spec) = switch.lock().unwrap().take() {
        return Ok(ClientExit::Switch(spec));
    }
    if reload.load(Ordering::SeqCst) {
        Ok(ClientExit::Reload { watching })
    } else {
        Ok(ClientExit::Detached)
    }
}

/// What a key does while the help overlay is open: scroll it, close it
/// explicitly, or nothing (`None`): a stray key must not dismiss the reference.
fn help_key(code: KeyCode) -> Option<ClientMsg> {
    Some(match code {
        KeyCode::Up | KeyCode::Char('k') => ClientMsg::HelpScroll(-1),
        KeyCode::Down | KeyCode::Char('j') => ClientMsg::HelpScroll(1),
        KeyCode::PageUp => ClientMsg::HelpScroll(-10),
        KeyCode::PageDown | KeyCode::Char(' ') => ClientMsg::HelpScroll(10),
        KeyCode::Home => ClientMsg::HelpScroll(i32::MIN),
        KeyCode::End => ClientMsg::HelpScroll(i32::MAX),
        KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'Q' | '?') => ClientMsg::ToggleHelp,
        _ => return None,
    })
}

/// The image viewer's keys. Plain keys only (no terminal control keys); others
/// fall through to the normal routing.
fn image_key(code: KeyCode) -> Option<crate::imageview::ImageKey> {
    use crate::imageview::ImageKey as K;
    Some(match code {
        KeyCode::Char('+') | KeyCode::Char('=') => K::ZoomIn,
        KeyCode::Char('-') | KeyCode::Char('_') => K::ZoomOut,
        KeyCode::Char('0') => K::Fit,
        KeyCode::Left => K::Left,
        KeyCode::Right => K::Right,
        KeyCode::Up => K::Up,
        KeyCode::Down => K::Down,
        KeyCode::Char('n') | KeyCode::Char(' ') | KeyCode::PageDown => K::Next,
        KeyCode::Char('p') | KeyCode::Backspace | KeyCode::PageUp => K::Prev,
        KeyCode::Char('m') => K::Mode,
        KeyCode::Char('i') => K::Info,
        KeyCode::Char('f') => K::Fullscreen,
        KeyCode::Esc | KeyCode::Char('q') => K::Close,
        _ => return None,
    })
}

/// A placement the terminal holds: image id, cell origin, size and source crop.
type Placed = (u64, i32, i32, u16, u16, Option<[u32; 4]>, Option<i32>);

/// Build the Kitty graphics escapes for a frame: transmit not-yet-seen image
/// blobs, (re)place images whose geometry changed, and delete placements that are
/// now hidden or gone. The cursor is saved/restored so cell rendering is intact.
fn reconcile_images(
    msg: &FrameMsg,
    transmitted: &mut std::collections::HashSet<u64>,
    active: &mut std::collections::HashMap<u32, Placed>,
) -> String {
    use std::fmt::Write;
    let mut g = String::new();
    for blob in &msg.image_data {
        if transmitted.insert(blob.id) {
            crate::imgstats::add("client transmit", blob.png_base64.len(), std::time::Duration::ZERO);
            g.push_str(&crate::kitty::transmit_b64(blob.id, &blob.png_base64));
        }
    }
    // Key placements by screen position, not image id, so one image (e.g. a shared
    // file-type icon) can appear at many spots. `active` maps placement-key →
    // (image_id, x, y, cols, rows).
    let mut now: std::collections::HashMap<u32, Placed> = std::collections::HashMap::new();
    for p in &msg.images {
        // A negative origin can't be addressed: CUP parameters are 1-based, and
        // a 0/negative parameter aborts the escape, dropping the image at the
        // current cursor position — i.e. painted at an arbitrary screen spot.
        if p.visible && p.rect.x >= 0 && p.rect.y >= 0 {
            // A layered placement (the wallpaper) gets its own key, so an icon at
            // the same cell does not replace it.
            let key = if p.z.is_some() { LAYER_KEY } else { place_key(p.rect.x, p.rect.y) };
            now.insert(key, (p.id, p.rect.x, p.rect.y, p.cols, p.rows, p.src, p.z));
        }
    }
    let mut ops = String::new();
    // (Re)place new or moved/changed placements first, so a picture replaced
    // at the same spot (a video frame) never leaves the cells showing between.
    for (&pk, &(img, x, y, c, r, src, z)) in now.iter() {
        if active.get(&pk) != Some(&(img, x, y, c, r, src, z)) {
            crate::imgstats::add("client place", 0, std::time::Duration::ZERO);
            let _ = write!(ops, "\x1b[{};{}H", y + 1, x + 1);
            ops.push_str(&crate::kitty::place_z(img, pk, c, r, src, z));
        }
    }
    // Then remove placements that are gone, or whose image changed at the slot.
    for (&pk, &(img, ..)) in active.iter() {
        let keep = matches!(now.get(&pk), Some(&(new_img, ..)) if new_img == img);
        if !keep {
            crate::imgstats::add("client delete", 0, std::time::Duration::ZERO);
            ops.push_str(&crate::kitty::delete(img, pk));
        }
    }
    // Free the data of images no visible placement shows; the daemon forgot
    // them too and sends their data again if they come back.
    if msg.frees_images {
        let mut gone: Vec<u64> = transmitted.iter().filter(|id| !msg.images.iter().any(|p| p.visible && p.id == **id)).copied().collect();
        gone.sort_unstable();
        for id in gone {
            crate::imgstats::add("client free", 0, std::time::Duration::ZERO);
            transmitted.remove(&id);
            ops.push_str(&crate::kitty::delete_image(id));
        }
    }
    if !ops.is_empty() {
        g.push_str("\x1b[s"); // save cursor
        g.push_str(&ops);
        g.push_str("\x1b[u"); // restore cursor
    }
    *active = now;
    g
}

/// Placement id of the layered placement (the picture wallpaper): outside the
/// range `place_key` gives (its low half is a row, under 0xffff).
const LAYER_KEY: u32 = 0xffff_ffff;

/// A stable per-position placement id (Kitty `p=`), unique per cell coordinate.
fn place_key(x: i32, y: i32) -> u32 {
    (((x.max(0) as u32) & 0xffff) << 16) | ((y.max(0) as u32) & 0xffff)
}

/// Which target captured the left button at press time. The whole drag is routed
/// there until release — a standard pointer grab. Without it, dragging a
/// mouse-reporting app's titlebar downward "falls into" the app: the cursor crosses
/// the (one-frame-stale) `app_area` before the window follows, so a per-event
/// positional router would start sending the drag to the app instead of the WM.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grab {
    App,
    Chrome,
}

/// Route one mouse event: into the focused app (passthrough) when the pointer is
/// in `f.app_area`, otherwise via the existing chrome/WM variants. A left-button
/// press grabs its target (`grab`) so the rest of the drag follows it regardless of
/// position. Shared by the crossterm path and the gpm reader so both behave
/// identically.
pub(crate) fn route_mouse(
    out: &mut UnixStream,
    f: &Flags,
    ev: crate::mouse::MouseInput,
    last_click: &mut Option<(Point, std::time::Instant)>,
    grab: &mut Option<Grab>,
) -> std::io::Result<()> {
    use crate::mouse::{MouseAction as A, MouseButton as B};
    let p = Point::new(ev.col, ev.row);
    // Whether this position would passthrough to the app (Shift forces tetron-wm's
    // own text-selection/paste over the app — the classic xterm override, so you
    // can still copy from vim/htop).
    let in_app = f.app_area.map(|r| r.contains(p)).unwrap_or(false) && !ev.mods.shift;

    // A left press establishes a pointer grab on whatever is under it; the matching
    // release clears it. A left drag/release in between follows that grab, ignoring
    // the current position — so a titlebar drag never falls into a mouse-reporting
    // app, and an app-content drag that wanders onto chrome still reaches the app.
    if ev.button == B::Left && ev.action == A::Down {
        *grab = Some(if in_app { Grab::App } else { Grab::Chrome });
    }
    // While a grab is held, a button-less Move is a drag continuation. Some
    // terminals (kmscon's experimental mouse) report motion during a drag as a
    // bare `Moved` with no button bit, so crossterm never yields a Drag event —
    // we track the held button ourselves via `grab` and treat the move as a drag
    // so titlebar move / edge resize (and in-app drags) work there too.
    if let Some(g) = *grab {
        let is_left_up = ev.button == B::Left && ev.action == A::Up;
        let is_left_drag = ev.button == B::Left && ev.action == A::Drag;
        let is_bare_move = ev.action == A::Move;
        if is_left_up || is_left_drag || is_bare_move {
            let r = match g {
                // Give the app a real Left drag, not a bare move, so mouse apps
                // (btop, vim, lazygit) see button-held motion.
                Grab::App if is_bare_move => send(
                    out,
                    &ClientMsg::MouseInput(crate::mouse::MouseInput {
                        button: B::Left,
                        action: A::Drag,
                        ..ev
                    }),
                ),
                Grab::App => send(out, &ClientMsg::MouseInput(ev)),
                Grab::Chrome if is_left_up => send(out, &ClientMsg::MouseUp(p)),
                Grab::Chrome => send(out, &ClientMsg::MouseDrag(p)),
            };
            if is_left_up {
                *grab = None;
            }
            return r;
        }
    }

    // When the focused app is grabbing the mouse, pass events straight through.
    if in_app {
        return send(out, &ClientMsg::MouseInput(ev));
    }
    match (ev.button, ev.action) {
        (B::Left, A::Down) => {
            let now = std::time::Instant::now();
            let dbl = last_click
                .map(|(lp, lt)| lp == p && now.duration_since(lt) < std::time::Duration::from_millis(400))
                .unwrap_or(false);
            if dbl {
                send(out, &ClientMsg::MouseDouble(p))?;
                *last_click = None;
            } else {
                send(out, &ClientMsg::MouseDown(p))?;
                *last_click = Some((p, now));
            }
        }
        (B::Right, A::Down) => send(out, &ClientMsg::MouseRightDown(p))?,
        (B::Left, A::Drag) => send(out, &ClientMsg::MouseDrag(p))?,
        (B::Left, A::Up) => send(out, &ClientMsg::MouseUp(p))?,
        // Middle-button press: primary-selection paste into the app under `p`.
        (B::Middle, A::Down) => send(out, &ClientMsg::MousePaste(p))?,
        (_, A::Move) => send(out, &ClientMsg::MouseMove(p))?,
        // Menubar row is chrome: always a positional scroll so the daemon can
        // route it (e.g. volume over the tray), never the focused widget's scroll.
        (_, A::ScrollUp) if p.y == 0 => send(out, &ClientMsg::ScrollAt { p, lines: 3 })?,
        (_, A::ScrollDown) if p.y == 0 => send(out, &ClientMsg::ScrollAt { p, lines: -3 })?,
        (_, A::ScrollUp) if f.filemanager_focused => send(out, &ClientMsg::FileManagerUp)?,
        (_, A::ScrollDown) if f.filemanager_focused => send(out, &ClientMsg::FileManagerDown)?,
        (_, A::ScrollUp) if f.help_focused => send(out, &ClientMsg::HelpScroll(-3))?,
        (_, A::ScrollDown) if f.help_focused => send(out, &ClientMsg::HelpScroll(3))?,
        (_, A::ScrollUp) if f.image_focused => send(out, &ClientMsg::ImageKey(crate::imageview::ImageKey::ZoomIn))?,
        (_, A::ScrollDown) if f.image_focused => send(out, &ClientMsg::ImageKey(crate::imageview::ImageKey::ZoomOut))?,
        (_, A::ScrollUp) if f.logs_focused => send(out, &ClientMsg::LogsUp)?,
        (_, A::ScrollDown) if f.logs_focused => send(out, &ClientMsg::LogsDown)?,
        // Anywhere else, the wheel scrolls the scrollback of the PTY window
        // under the pointer (a no-op if that's not a non-mouse app window).
        (_, A::ScrollUp) => send(out, &ClientMsg::ScrollAt { p, lines: 3 })?,
        (_, A::ScrollDown) => send(out, &ClientMsg::ScrollAt { p, lines: -3 })?,
        _ => {}
    }
    Ok(())
}

/// Map a crossterm [`event::MouseEvent`] to a [`crate::mouse::MouseInput`] for
/// passthrough to the focused PTY app. Returns `None` only if the event kind is
/// somehow unrecognised (should not happen in practice).
fn to_mouse_input(
    me: &event::MouseEvent,
    p: Point,
    mods: crate::mouse::MouseMods,
) -> Option<crate::mouse::MouseInput> {
    use crate::mouse::{MouseAction, MouseButton, MouseInput};
    use crossterm::event::{MouseButton as XB, MouseEventKind as K};
    let (button, action) = match me.kind {
        K::Down(XB::Left) => (MouseButton::Left, MouseAction::Down),
        K::Down(XB::Middle) => (MouseButton::Middle, MouseAction::Down),
        K::Down(XB::Right) => (MouseButton::Right, MouseAction::Down),
        K::Up(XB::Left) => (MouseButton::Left, MouseAction::Up),
        K::Up(XB::Middle) => (MouseButton::Middle, MouseAction::Up),
        K::Up(XB::Right) => (MouseButton::Right, MouseAction::Up),
        K::Drag(XB::Left) => (MouseButton::Left, MouseAction::Drag),
        K::Drag(XB::Middle) => (MouseButton::Middle, MouseAction::Drag),
        K::Drag(XB::Right) => (MouseButton::Right, MouseAction::Drag),
        K::Moved => (MouseButton::None, MouseAction::Move),
        K::ScrollUp => (MouseButton::None, MouseAction::ScrollUp),
        K::ScrollDown => (MouseButton::None, MouseAction::ScrollDown),
        K::ScrollLeft => (MouseButton::None, MouseAction::ScrollLeft),
        K::ScrollRight => (MouseButton::None, MouseAction::ScrollRight),
    };
    Some(MouseInput { col: p.x, row: p.y, button, action, mods })
}

/// Serialize a [`ClientMsg`] as a newline-delimited JSON frame.
fn send(stream: &mut UnixStream, msg: &ClientMsg) -> std::io::Result<()> {
    let mut buf = serde_json::to_vec(msg).map_err(std::io::Error::other)?;
    buf.push(b'\n');
    stream.write_all(&buf)
}

/// Encode a key into the bytes forwarded to the focused PTY app.
fn encode_key(code: KeyCode, mods: KeyModifiers, app_cursor: bool) -> Vec<u8> {
    // xterm's encoding, which apps' terminfo (xterm-256color) expects. Cursor
    // keys (arrows + Home/End) have two encodings: the CSI form `ESC [ x` in
    // normal mode, and the SS3 form `ESC O x` when the focused app enabled
    // application cursor-key mode (DECCKM). Apps that read xterm terminfo bind
    // only the application form (mc's kcuu1 = `\EOA`), so sending the CSI form
    // leaves their arrow keys dead. `app_cursor` is the focused app's DECCKM
    // state, relayed from the emulator via `Flags::app_cursor`.
    //
    // With Shift, Alt or Ctrl, cursor keys, F1-F4 and the `~` keys carry the
    // modifier parameter (`ESC [ 1 ; m A`, `ESC [ 5 ; m ~`, m = 1 + shift
    // + 2 alt + 4 ctrl). Alt on a character or Enter/Backspace/Tab/Esc sends
    // ESC first (xterm's metaSendsEscape), so Alt+letter shortcuts reach apps.
    let alt = mods.contains(KeyModifiers::ALT);
    let m = 1 + u8::from(mods.contains(KeyModifiers::SHIFT)) + 2 * u8::from(alt) + 4 * u8::from(mods.contains(KeyModifiers::CONTROL));
    let csi = |rest: String| -> Vec<u8> { format!("\x1b[{rest}").into_bytes() };
    // A cursor key or F1-F4: SS3/CSI letter, or `CSI 1;m letter` with modifiers.
    let letter = |c: char, ss3: bool| -> Vec<u8> {
        if m > 1 {
            csi(format!("1;{m}{c}"))
        } else if ss3 {
            format!("\x1bO{c}").into_bytes()
        } else {
            csi(c.to_string())
        }
    };
    // A `CSI n ~` key, `CSI n;m ~` with modifiers.
    let tilde = |n: u8| -> Vec<u8> { if m > 1 { csi(format!("{n};{m}~")) } else { csi(format!("{n}~")) } };
    let meta = |b: Vec<u8>| -> Vec<u8> { if alt { [vec![0x1b], b].concat() } else { b } };
    match code {
        KeyCode::Char(c) => {
            if mods.contains(KeyModifiers::CONTROL) {
                meta(vec![(c.to_ascii_uppercase() as u8).wrapping_sub(0x40)])
            } else {
                meta(c.to_string().into_bytes())
            }
        }
        KeyCode::Enter => meta(vec![b'\r']),
        KeyCode::Backspace => meta(vec![0x7f]),
        KeyCode::Tab => meta(vec![b'\t']),
        KeyCode::BackTab => csi("Z".into()),
        KeyCode::Esc => meta(vec![0x1b]),
        KeyCode::Up => letter('A', app_cursor),
        KeyCode::Down => letter('B', app_cursor),
        KeyCode::Right => letter('C', app_cursor),
        KeyCode::Left => letter('D', app_cursor),
        KeyCode::Home => letter('H', app_cursor),
        KeyCode::End => letter('F', app_cursor),
        KeyCode::Insert => tilde(2),
        KeyCode::Delete => tilde(3),
        KeyCode::PageUp => tilde(5),
        KeyCode::PageDown => tilde(6),
        KeyCode::F(n @ 1..=4) => letter((b'P' + n - 1) as char, true),
        KeyCode::F(n @ 5..=12) => tilde([15, 17, 18, 19, 20, 21, 23, 24][(n - 5) as usize]),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_size_seq_asks_vtium_only_on_a_change() {
        use crate::display::ConsoleTextSize::*;
        use crate::terminal::ConsoleGeom;
        let p1 = Some(ConsoleGeom { display_px: (1920, 1080), base_cell_px: (7, 14) });
        assert_eq!(console_size_seq(p1, None, Some(Large), 77).as_deref(), Some("\x1b[8;54;0t"));
        assert_eq!(console_size_seq(p1, Some(Large), Some(Large), 54), None, "unchanged");
        assert_eq!(console_size_seq(p1, None, Some(Default), 77), None, "fresh client on the base grid: nothing to undo");
        assert_eq!(console_size_seq(p1, None, Some(Default), 54).as_deref(), Some("\x1b[8;77;0t"), "a reload after a zoom: back to the base grid");
        assert_eq!(console_size_seq(p1, Some(Large), Some(Default), 54).as_deref(), Some("\x1b[8;77;0t"), "back to the base grid");
        assert_eq!(console_size_seq(None, None, Some(Large), 77), None, "not VTium (kmscon, a GUI terminal)");
        assert_eq!(console_size_seq(p1, None, None, 77), None, "an older daemon");
    }

    /// xterm key encoding to apps: Alt sends ESC first, modified cursor/F/~
    /// keys carry the modifier parameter, and the keys that sent nothing
    /// (PageUp/Down, Insert, Delete, Shift+Tab, F1-F12) send their sequences.
    #[test]
    fn encode_key_follows_xterm() {
        let k = |c, m| encode_key(c, m, false);
        let (n, a, s, c) = (KeyModifiers::NONE, KeyModifiers::ALT, KeyModifiers::SHIFT, KeyModifiers::CONTROL);
        assert_eq!(k(KeyCode::Char('o'), n), b"o");
        assert_eq!(k(KeyCode::Char('o'), a), b"\x1bo");
        assert_eq!(k(KeyCode::Char('c'), c), [3]);
        assert_eq!(k(KeyCode::Char('c'), c | a), [0x1b, 3]);
        assert_eq!(k(KeyCode::Enter, a), b"\x1b\r");
        assert_eq!(k(KeyCode::Up, n), b"\x1b[A");
        assert_eq!(encode_key(KeyCode::Up, n, true), b"\x1bOA");
        assert_eq!(k(KeyCode::Up, a), b"\x1b[1;3A");
        assert_eq!(k(KeyCode::Right, c | s), b"\x1b[1;6C");
        assert_eq!(k(KeyCode::PageUp, n), b"\x1b[5~");
        assert_eq!(k(KeyCode::PageDown, c), b"\x1b[6;5~");
        assert_eq!(k(KeyCode::Delete, n), b"\x1b[3~");
        assert_eq!(k(KeyCode::Insert, n), b"\x1b[2~");
        assert_eq!(k(KeyCode::BackTab, s), b"\x1b[Z");
        assert_eq!(k(KeyCode::F(1), n), b"\x1bOP");
        assert_eq!(k(KeyCode::F(5), n), b"\x1b[15~");
        assert_eq!(k(KeyCode::F(10), n), b"\x1b[21~");
        assert_eq!(k(KeyCode::F(12), s), b"\x1b[24;2~");
    }
    use crate::geometry::Rect;
    use crate::protocol::ImagePlacement;

    #[test]
    fn help_closes_only_on_explicit_keys() {
        for code in [KeyCode::Esc, KeyCode::Enter, KeyCode::Char('q'), KeyCode::Char('Q'), KeyCode::Char('?')] {
            assert!(matches!(help_key(code), Some(ClientMsg::ToggleHelp)), "{code:?} closes");
        }
        for code in [KeyCode::Char('x'), KeyCode::Char('a'), KeyCode::Tab, KeyCode::Backspace, KeyCode::F(1), KeyCode::Left] {
            assert!(help_key(code).is_none(), "{code:?} must not dismiss the reference");
        }
        assert!(matches!(help_key(KeyCode::Down), Some(ClientMsg::HelpScroll(1))));
        assert!(matches!(help_key(KeyCode::PageUp), Some(ClientMsg::HelpScroll(-10))));
    }

    fn frame_with(images: Vec<ImagePlacement>) -> FrameMsg {
        FrameMsg { images, ..Default::default() }
    }

    #[test]
    fn places_visible_placement_with_cup_and_place_ops() {
        let msg = frame_with(vec![ImagePlacement {
            cells: false,
            z: None,
            id: 7,
            rect: Rect::new(2, 3, 4, 2),
            cols: 4,
            rows: 2,
            visible: true,
            src: None,
        }]);
        let mut transmitted = std::collections::HashSet::new();
        let mut active = std::collections::HashMap::new();
        let g = reconcile_images(&msg, &mut transmitted, &mut active);
        assert!(g.contains("\x1b[4;3H"), "CUP to 1-based (row 4, col 3): {g:?}");
        assert!(g.contains("a=p"), "place op emitted: {g:?}");
        assert_eq!(active.len(), 1);
    }

    #[test]
    fn layered_placement_has_its_own_key_and_z() {
        // The picture wallpaper and a desktop icon at the same cell both stay.
        let wall = ImagePlacement { cells: false, z: Some(crate::kitty::Z_BELOW_BG), id: 9, rect: Rect::new(0, 0, 80, 24), cols: 80, rows: 24, visible: true, src: None };
        let icon = ImagePlacement { cells: false, z: None, id: 7, rect: Rect::new(0, 0, 4, 2), cols: 4, rows: 2, visible: true, src: None };
        let msg = frame_with(vec![wall, icon]);
        let mut transmitted = std::collections::HashSet::new();
        let mut active = std::collections::HashMap::new();
        let g = reconcile_images(&msg, &mut transmitted, &mut active);
        assert_eq!(active.len(), 2);
        assert!(g.contains(&format!("p={LAYER_KEY},c=80,r=24,z=-1073741825,C=1")), "{g:?}");
        // An unchanged frame re-places nothing.
        assert!(reconcile_images(&msg, &mut transmitted, &mut active).is_empty());
    }

    fn blob(id: u64) -> crate::protocol::ImageBlob {
        crate::protocol::ImageBlob { id, png_base64: "AAAA".into() }
    }

    fn at(id: u64, x: i32) -> ImagePlacement {
        ImagePlacement { cells: false, z: None, id, rect: Rect::new(x, 1, 4, 2), cols: 4, rows: 2, visible: true, src: None }
    }

    #[test]
    fn a_replaced_picture_is_placed_before_the_old_is_removed_and_its_data_freed() {
        // A video frame: image 2 replaces image 1 at the same spot.
        let mut transmitted = std::collections::HashSet::new();
        let mut active = std::collections::HashMap::new();
        let mut first = frame_with(vec![at(1, 2)]);
        first.image_data = vec![blob(1)];
        first.frees_images = true;
        reconcile_images(&first, &mut transmitted, &mut active);
        let mut next = frame_with(vec![at(2, 2)]);
        next.image_data = vec![blob(2)];
        next.frees_images = true;
        let g = reconcile_images(&next, &mut transmitted, &mut active);
        let place = g.find("a=p,i=2").expect("new picture placed");
        let delete = g.find("a=d,d=i,i=1").expect("old placement removed");
        assert!(place < delete, "place first: {g:?}");
        assert!(g.contains("a=d,d=I,i=1,"), "old data freed: {g:?}");
        assert_eq!(transmitted.iter().copied().collect::<Vec<_>>(), vec![2]);
    }

    #[test]
    fn an_older_daemon_frees_nothing_and_a_hidden_picture_keeps_its_data() {
        let mut transmitted = std::collections::HashSet::new();
        let mut active = std::collections::HashMap::new();
        let mut first = frame_with(vec![at(1, 2)]);
        first.image_data = vec![blob(1)];
        reconcile_images(&first, &mut transmitted, &mut active);
        let g = reconcile_images(&frame_with(Vec::new()), &mut transmitted, &mut active);
        assert!(!g.contains("d=I"), "{g:?}");
        assert!(transmitted.contains(&1));
        // From a daemon that frees, a placement at an unaddressable spot still
        // counts as shown: the daemon keeps it too, so its data stays.
        let mut off = frame_with(vec![at(1, -3)]);
        off.frees_images = true;
        let g = reconcile_images(&off, &mut transmitted, &mut active);
        assert!(!g.contains("d=I"), "{g:?}");
    }

    #[test]
    fn skips_placement_with_negative_origin() {
        // A CUP with a 0/negative parameter aborts the escape and the image
        // would land at the current cursor position — never emit one.
        let msg = frame_with(vec![ImagePlacement {
            cells: false,
            z: None,
            id: 7,
            rect: Rect::new(-3, 5, 4, 2),
            cols: 4,
            rows: 2,
            visible: true,
            src: None,
        }]);
        let mut transmitted = std::collections::HashSet::new();
        let mut active = std::collections::HashMap::new();
        let g = reconcile_images(&msg, &mut transmitted, &mut active);
        assert!(!g.contains("a=p"), "no place op for an unaddressable rect: {g:?}");
        assert!(active.is_empty());
    }

    #[test]
    fn deletes_placement_that_disappeared() {
        let mut transmitted = std::collections::HashSet::new();
        let mut active = std::collections::HashMap::new();
        active.insert(place_key(2, 3), (7u64, 2, 3, 4u16, 2u16, None, None));
        let g = reconcile_images(&frame_with(Vec::new()), &mut transmitted, &mut active);
        assert!(g.contains("a=d,d=i,i=7"), "stale placement deleted: {g:?}");
        assert!(active.is_empty());
    }
}

