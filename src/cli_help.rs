//! `tetron-wm --help` text. The config-key table is checked against the
//! `Config` struct by a test, so a new setting cannot ship undocumented.

/// (key, default, description) for every `config.toml` setting.
pub const CONFIG_KEYS: &[(&str, &str, &str)] = &[
    ("snapping_enabled", "false", "drag a window to a screen edge to snap it"),
    ("snap_threshold", "3", "cells from the edge that trigger snapping"),
    ("window_shadows", "false", "draw window drop shadows (file only)"),
    ("natural_scroll", "true", "invert wheel/touchpad scroll direction"),
    ("fullscreen", "true", "full screen video, images and PDFs; false hides the items and skips the framebuffer, DRM and waiter probes"),
    ("grid_rows", "2", "tiling grid rows (1-6)"),
    ("grid_cols", "2", "tiling grid columns (1-6)"),
    ("tile_gap", "0", "cells of gutter between tiled windows"),
    ("auto_tile", "false", "auto-arrange all windows into the grid"),
    ("launch_maximized", "false", "open new app windows maximized"),
    ("store_app", "tetron-appstore", "the Store program; a missing one is offered for install"),
    ("theme", "midnight", "built-in (midnight, gruvbox, pastoral, windows) or themes/<name>.toml stem (nord, dracula, dawn, newmoon, contrast, mocha, hotdog, dorfic: suite installer --themes)"),
    ("theme_dir", "<config>/themes", "directory of *.toml theme files"),
    ("terminal_bg", "theme", "terminal default background (#rrggbb or name)"),
    ("terminal_fg", "theme", "terminal default foreground (#rrggbb or name)"),
    ("scrollback", "10000", "scrollback in lines per app window (0 to 100000 lines); applies to new windows"),
    ("scrollback_total_mb", "0", "memory cap in megabytes (MB) for the scrollback of all windows together, e.g. 48 (0 = no cap); the least recently active windows lose their oldest lines first, down to 1000 lines each"),
    ("drag_fps", "0", "most frames a second drawn while a window is moved or resized, e.g. 20 on a slow machine (0 = no cap, about 60)"),
    ("truecolor", "auto", "force 24-bit color on/off"),
    ("wallpaper", "default", "desktop picture: default (the theme's own), black, #rrggbb, none (the theme desktop colour), a file in themes/, or a full path (pictures need chafa)"),
    ("wallpaper_enabled", "true", "master wallpaper toggle"),
    ("wallpaper_max_px", "1920", "width cap in pixels of the picture wallpaper on Kitty-graphics terminals (320 to 7680); smaller saves memory and SSH bandwidth"),
    ("catalog_auto_update", "true", "the daemon checks for a newer app catalog by itself, at most once a day; false = no network access of its own (the Store still updates on request)"),
    ("settings_hidden", "[]", "Settings pages to leave out of the sidebar, by name, e.g. [\"Cast\", \"Dictation\"]; Sound is left out by itself without a sound card or wpctl"),
    ("wallpaper_mode", "auto", "how a picture wallpaper draws: auto (a real picture on VTium, kitty, Ghostty; else cells) | graphics | cells (chafa cell art)"),
    ("colors", "auto", "color depth: auto | mono (no color) | 16 | 256 | truecolor (Settings > Appearance; TETRON_WM_COLORS wins)"),
    ("console_text_size", "default", "VTium console text size: default (vtium.conf, as kmscon) | small | medium | large | xlarge, following the display resolution (Settings > Display)"),
    ("cast_device", "", "Chromecast for right-click Cast to Chromecast: a name or IP for catt -d; empty = catt's default device"),
    ("cast_command", "", "program that serves and casts the desktop (needs --cells, see docs); empty = casttui"),
    ("cast_fps", "15", "desktop cast updates per second (1 to 60)"),
    ("dictation_enabled", "true", "dictation on or off; off hides MIC in the menubar and stops the provider"),
    ("dictation_command", "", "dictation provider program (JSON lines, see docs); empty = tetron-stt (optional addon)"),
    ("dictation_mode", "segment", "starting dictation mode: segment (live text, commits on pauses) | final"),
    ("dictation_pause", "1.2", "seconds of silence that end a dictated segment"),
    ("dictation_enter_word", "make it so", "trailing spoken phrase that presses Enter; empty disables"),
    ("dictation_threads", "0", "CPU threads for dictation; 0 lets the provider choose"),
    ("notify_popups", "true", "show notifications as cards at the top right; false = only in the list (leader b, or ! in the menubar)"),
    ("notify_secs", "5", "seconds a notification card shows; 0 = until clicked (critical ones always stay)"),
    ("notify_dbus", "auto", "receive other programs' notifications (notify-send, browsers) over D-Bus: auto (not inside a graphical desktop) | on | off; applies on reload"),
    ("image_viewer", "auto", "image viewer: auto (Kitty graphics if the terminal has them, cells on a bare VT) | graphics | cells"),
    ("icon_style", "auto", "icon glyphs: auto (ascii on a bare console, else unicode) | ascii | unicode | nerd | emoji"),
    ("default_project_dir", "~", "root of the working-directory picker"),
    ("recent_dirs", "[]", "legacy: now in ~/.local/share/tetron-wm/state.toml"),
    ("show_hidden_dirs", "false", "show dot directories in the picker"),
    ("apps", "[]", "[[apps]] auto-started at launch (and docked)"),
    ("launcher", "[]", "[[launcher]] apps in the launcher (falls back to apps)"),
    ("default_apps", "built-in", "[default_apps] file role -> handler"),
    ("open_with", "none", "[open_with] extra right-click Open with... programs per role, e.g. video = [\"casttui\"]"),
    ("filemanager_view", "-", "default file manager view: icon | list"),
    ("desktop_enabled", "true", "show the files and shortcuts on the desktop (Settings: Desktop show files)"),
    ("desktop_icons", "auto", "desktop icons: auto | graphics (picture icons where the terminal shows Kitty graphics) | cells (always icon_style glyphs)"),
    ("week_start", "auto", "first day of the week in the menubar calendar: auto (the system's) | sunday | monday (Settings > Display)"),
    ("desktop_scrim", "off", "icon label backdrop over wallpaper: on (#000000c8) or a color; unset/none/off is no backdrop"),
    ("desktop_pins", "[]", "[[desktop_pins]] pinned desktop shortcuts"),
    ("desktop_positions", "{}", "legacy: now in ~/.local/share/tetron-wm/state.toml"),
    ("assistant_command", "opencode", "assistant agent: an agent id (Settings > AI lists them) or a command line"),
    ("assistant_args", "[]", "extra arguments for the assistant CLI"),
    ("assistant_agent", "[]", "[[assistant_agent]] agents added by hand, or catalog agents overridden by id"),
    ("assistant_mcp", "false", "give the assistant the tetron-wm mcp desktop tools"),
    ("assistant_code_dir", "~/code", "folder the assistant clones and builds suite code in"),
    ("assistant_cwd", "", "where the AI agent starts: unset = assistant_code_dir, ask, ai (the AI folder), or a path"),
    ("assistant_mode", "panel", "assistant layout: panel | window"),
    ("update_branch", "main", "updater channel: main (release) | dev (source build)"),
    ("clipboard_history", "true", "record everything copied; browse from the menubar clipboard segment"),
    ("clipboard_persist", "true", "save the history to disk (~/.local/share/tetron-wm, mode 0600)"),
    ("clipboard_record_selection", "true", "record mouse selections, not just explicit copies"),
    ("clipboard_history_size", "100", "maximum unpinned history entries"),
    ("clipboard_item_max_kb", "256", "do not record entries larger than this"),
    ("clipboard_shims", "auto", "xclip/xsel/wl-copy/wl-paste shims for launched apps: auto (no display) | on | off"),
    ("clipboard_fake_display", "false", "dummy WAYLAND_DISPLAY (no display) so Neovim uses the clipboard shims"),
    ("clipboard_gui_bridge", "auto", "mirror the X11/Wayland clipboard into history: auto | on | off"),
    ("clipboard_osc52_read", "focused", "who may read the clipboard via OSC 52: focused | always | never"),
    ("clipboard_ignore_apps", "[]", "do not record while these apps are focused (e.g. password managers)"),
    ("clipboard_ttl_secs", "0", "expire unpinned entries after N seconds (0 = never)"),
    ("web_home", "https://lite.duckduckgo.com/lite/", "start page for w3m and other text browsers launched without a URL"),
    ("screensaver", "black", "effect for the on-demand screensaver: black | clock (tetron-wm screensaver list)"),
    ("power_commands", "{}", "[power_commands] suspend/reboot/poweroff -> command line or list tried in order (replaces the built-in chain)"),
    ("log_level", "info", "how much goes into the log: error | warn | info | debug (TETRON_WM_DEBUG=1 forces debug)"),
    ("power_menu", "true", "show launcher > Power (Suspend/Reboot/Power off); false disables them everywhere (remote servers)"),
    ("launcher_cli", "search", "command-line tools in the launcher: search (only when you type a name) | menu | hide (Settings > Launcher)"),
    ("launcher_label", "tetron", "menubar launcher button text: up to 6 characters (centred), or @session for the session name"),
    ("screenshot_dir", "", "where screenshots are saved (empty = ~/Pictures if present, else $HOME)"),
    ("leader", "ctrl+space", "leader chord, ctrl+<key> (needs reload)"),
    ("keys", "{}", "[keys] leader remaps: action = \"x\" or [\"x\", \"enter\"]"),
    ("tray_placement", "{}", "[tray_placement] segment -> bar | info | auto (defaults: cpu, mem, bluetooth info; rest auto)"),
    ("dock_badges", "built-in", "[dock_badges] app keyword -> badge color"),
    ("tray_tools", "built-in", "[tray_tools] cpu/mem/battery/bluetooth/network/volume/calendar -> Open-row commands"),
];

/// (name, description) for every environment variable.
pub const ENV_VARS: &[(&str, &str)] = &[
    ("TETRON_WM_THEME", "theme override (wins over config theme)"),
    ("TETRON_WM_THEMES_DIR", "directory of theme files (wins over theme_dir)"),
    ("TETRON_WM_EXE", "tetron-wm path written to service units, mc.ini, shims and agent configs"),
    ("TETRON_WM_WALLPAPER", "wallpaper path (wins over config wallpaper)"),
    ("TETRON_WM_TRUECOLOR", "1/0 force truecolor on/off (wins over config truecolor)"),
    ("TETRON_WM_COLORS", "mono|16|256|truecolor force the color depth, over the colors setting (default auto: TERM=linux is 16)"),
    ("NO_COLOR", "set (non-empty) to draw in black and white (no-color.org); TETRON_WM_COLORS wins"),
    ("TETRON_WM_GRAPHICS", "1 force Kitty graphics on, 0 off"),
    ("TETRON_WM_GPM", "1 force the gpm mouse reader on, 0 off (Linux console)"),
    ("TETRON_WM_DEBUG", "set to print the exact system-switch script that will run"),
    ("TETRON_WM_SESSION", "session name (same as -s); set inside app windows so tetron-wm commands there reach their own session"),
    ("TETRON_WM_BIN_DIR", "install.sh/updater install dir (default /usr/local/bin)"),
    ("TETRON_WM_METHOD", "install.sh: deb (apt package and the tetronos apt repo) | binary (diverts the package's binary)"),
    ("TETRON_WM_FROM_CLONE", "install.sh: cargo build --release in this clone and install it as the binary (own build)"),
    ("TETRON_WM_NO_APT_REPO", "install.sh: 1 installs the deb without adding the tetronos apt repo"),
    ("XDG_CONFIG_HOME", "config root (default ~/.config)"),
    ("XDG_DATA_HOME", "data root (default ~/.local/share)"),
    ("XDG_RUNTIME_DIR", "socket directory"),
    ("COLORTERM / TERM / TERM_PROGRAM", "terminal capability detection"),
    ("EDITOR / SHELL", "default editor / shell for launched apps"),
    ("PATH / HOME / SHELL / LANG", "captured into the apphost service by `service install`"),
];

/// The full `--help` text.
pub fn text() -> String {
    let mut s = format!(
        "tetron-wm {} - a window manager and desktop for the terminal\n\n\
USAGE:\n  tetron-wm [-s NAME] [COMMAND]\n\n\
OPTIONS:\n\
\x20 -s, --session NAME    use the named session: its own daemon, apps and sockets.\n\
\x20                       Works with every command. Default: $TETRON_WM_SESSION, else \"default\"\n\
\x20 -V, --version         print version\n\
\x20 -h, --help            print this help (also works after any command)\n\n\
COMMANDS:\n\
\x20 (none)                start the session's daemon if needed, then attach\n\
\x20 attach [-d|-c|-r] [--as NAME] [-s NAME]   attach to a RUNNING session (never starts\n\
\x20                       one). One terminal has control: attach is refused while another has it\n\
\x20    -d, --detach       take the session over; the other terminal is detached (as in tmux)\n\
\x20    -c, --control      take control; the other terminal stays and watches (t takes it back)\n\
\x20    -r, --view         only watch. For -c and -r see SHARING\n\
\x20    --as NAME          the name the others see\n\
\x20 ls                    list sessions and windows: attached | detached | recoverable | stale\n\
\x20 reload                restart the frontend only; apps keep running\n\
\x20 fullscreen-waiter [--vt N]   the helper that plays video full screen from kmscon (runs\n\
\x20                       as you on a spare VT, default 9; set up by the suite installer)\n\
\x20 kill                  stop the session's daemon and app host (closes all windows)\n\
\x20 kill-app <id|all>     close app <id> (see ps); all reaps only exited apps\n\
\x20 ps                    list running apps\n\
\x20 launch <cmd> [args]   open an app window in the running desktop; a built-in by name:\n\
\x20                       @files [dir], @settings, @store, @activity, @logs, @image <file>\n\
\x20 tile                  tile all windows into the grid\n\
\x20 show-desktop          minimize every window; run again to bring them back (the\n\
\x20                       menubar button right of the assistant; right-click it for\n\
\x20                       Window list, Restore all, Minimize all, Tile all, Close all, New shell)\n\
\x20 screenshot [file.png] save a PNG of the whole screen (needs an attached client)\n\
\x20 type [--enter] [text]  paste text (or stdin) into the focused app, clipboard untouched;\n\
\x20                       from the focused window itself it goes to the clipboard (dictation)\n\
\x20 notify [-u low|normal|critical] [-t SECONDS] [-a APP] TITLE [BODY]   show a desktop\n\
\x20                       notification; a click on it goes to the window this ran in. -t 0 stays\n\
\x20                       until clicked. notify-send works too (D-Bus, see notify_dbus), and apps\n\
\x20                       in windows can print OSC 9, 777 or 99. Settings > Notifications\n\
\x20 dictation-state STATE [MODE]  the tetron-stt TUI reports its state for the tray mic\n\
\x20 drives [mount|unmount|eject|unlock DEV]  the drives the Files left pane lists; mount\n\
\x20                       (under /media/<login>), unmount, eject (unmount, power off), unlock (LUKS,\n\
\x20                       passphrase on stdin). Needs udisks2 (tetronos-storage on TetronOS)\n\
\x20 cast [--device NAME]  cast the desktop to a Chromecast (optional: needs casttui); `cast off`\n\
\x20                       stops it, `cast status` reports, `cast --url` prints a URL (a secret) to\n\
\x20                       watch in a browser on the LAN. Leader o toggles; the red CAST marker stops it\n\
\x20 share                 print the desktop as JSON lines, cells and pictures, for a program on\n\
\x20                       this computer (tetron-ladybird shares it in video calls). Needs no\n\
\x20                       casttui; the red SHARE marker stops it\n\
\x20 screensaver [on|off|toggle|list] [effect]   cover the screen (default on); any key or mouse\n\
\x20                       in the attached client wakes it. Effects: black, clock (see list)\n\
\x20 config init           write the example config to ~/.config/tetron-wm/config.toml if no\n\
\x20                       file is there (never overwrites); config example prints it.\n\
\x20                       In the app: Settings > Config Edit (open in editor, create, reset\n\
\x20                       keeping config.toml.bak, reload)\n\
\x20 mcp                   MCP server over stdio (desktop tools for an AI agent: windows,\n\
\x20                       launch, tile, show desktop, theme, notify, screenshot). The agent starts it; with\n\
\x20                       assistant_mcp = true the AI agent is told to start it\n\
\x20                       (Settings > AI > Desktop tools)\n\
\x20 theme <name>          switch theme\n\
\x20 theme --list          list built-in and file themes. Theme files are read from\n\
\x20                       <config dir>/themes, ~/.local/share/tetron-wm/themes, then\n\
\x20                       /usr/local/share and /usr/share (tetron-wm/themes); first wins.\n\
\x20                       Settings > Appearance > Get more themes downloads the ones new on\n\
\x20                       GitHub into ~/.local/share/tetron-wm/themes\n\
\x20 theme --dump <name>   write a built-in theme to <config dir>/themes/<name>.toml\n\
\x20                       to edit (e.g. theme --dump gruvbox, then set theme = \"gruvbox\")\n\
\x20                       A theme file X.toml shows the picture X.jpg (or png, webp) next to it,\n\
\x20                       or the one its wallpaper key names, while wallpaper = \"default\".\n\
\x20                       Theme file keys: desktop_bg window_bg title_focus title_blur title_fg\n\
\x20                       border shadow ctrl_fg close_fg menubar_bg dock_bg text dim accent\n\
\x20                       active_bg, optional success error accent_fg icon_fg (derived when\n\
\x20                       unset), [ansi] (the 16 colours apps see: black red ... bright_white)\n\
\x20                       and [vt16] (palette index 0-15 per role for the 16-colour console).\n\
\x20                       See docs/CONFIG.md (Theme file keys) and docs/tetron-wm_theming_guide.html.\n\
\x20 msg '<json>'          send a raw ClientMsg\n\
\x20 clip copy|paste|list|clear|pin N|delete N   the clipboard history (see `clip` alone)\n\
\x20 service [install|uninstall|status]  per-user apphost service (default session only)\n\
\x20 console autologin on NAME|off|status  automatic login on the tetron console (sudo)\n\
\x20 console boot desktop|console|status  with a desktop installed: what shows at boot (sudo)\n\
\x20 suite-apps            print the suite installer's app list of the catalog in use\n\
\x20 --daemon, --apphost   run the daemon / app host directly\n\n\
SESSIONS:\n\
\x20 Apps run in a background daemon, so you can detach and come back to the same windows:\n\
\x20   detach     leader q, or launcher > Detach (apps keep running, nothing closes)\n\
\x20   come back  run tetron-wm (or tetron-wm attach); see what is waiting with tetron-wm ls\n\
\x20   take over  tetron-wm attach -d, from another terminal or over ssh (detaches the old one)\n\
\x20   stop       launcher > Quit, leader Q, or tetron-wm kill (closes every app)\n\
\x20 Name a session to keep separate workspaces side by side:\n\
\x20   tetron-wm -s work              start or attach the session \"work\"\n\
\x20   tetron-wm -s work launch htop  any command can target a session\n\
\x20   tetron-wm ls                   SESSION  STATE  WINDOWS  GUESTS for every session\n\
\x20 ls states: attached = a client is connected; detached = running with no client (your\n\
\x20 work is waiting); recoverable = daemon gone but apps alive, start it to restore the\n\
\x20 windows; stale = leftover sockets, nothing answers. A cleanly stopped session is not listed.\n\
\x20 Windows opened inside a session inherit it (TETRON_WM_SESSION), so tetron-wm commands run\n\
\x20 in a window reach that window's session. Names: 1-32 chars of A-Z a-z 0-9 _ -.\n\
\x20 The launcher button shows the session name with launcher_label = \"@session\".\n\n\
SHARING (several terminals on one desktop):\n\
\x20 Watch it from another terminal, also over ssh; at most 8 guests:\n\
\x20   ssh -t user@host tetron-wm attach -r --as Anna\n\
\x20 While watching: arrows, PageUp/Down, wheel or drag move the view, f follows the pointer and\n\
\x20 the typing again, q leaves. The red WATCHING marker or leader u shows and removes viewers.\n\
\x20 tetron-wm attach -c takes control. The terminal that had it watches and shows who has it;\n\
\x20 t there takes it back. When the one in control detaches, control returns to the last one\n\
\x20 that had it. If its connection drops, the others keep the desktop for 60 seconds.\n\
\x20 attach -d detaches the terminals that have or had control instead; guests stay.\n\
\x20 A guest with attach -r never gets control. Anyone with a normal ssh key can use -c and -d;\n\
\x20 for a key that can only watch, put this before it in ~/.ssh/authorized_keys:\n\
\x20   restrict,pty,command=\"/usr/local/bin/tetron-wm attach -r --as Anna\"\n\
\x20 See docs/HOWTO_tetron-wm_share_the_desktop_with_another_user.md.\n\n\
CONSOLE (Linux, TetronOS or install-tetron-wm-suite.sh --console):\n\
\x20 Ctrl+Alt+F3 is the tetron console: vtium (kmscon when vtium fails) with a login prompt,\n\
\x20 then tetron-wm. Ctrl+Alt+F4 and F5 give more users their own login and tetron-wm.\n\
\x20 Ctrl+Alt+F1 is a plain login, the rescue console when tetron-wm or vtium will not start.\n\
\x20 At boot the screen shows F3, unless a desktop (lightdm, gdm, sddm) is enabled: then its\n\
\x20 login shows and F3 is one key away. sudo tetron-wm console boot console keeps the desktop\n\
\x20 installed but shows F3 at boot; console boot desktop turns it back on. Automatic login\n\
\x20 is off unless you turn it on: sudo tetron-wm console autologin on NAME (anyone at the\n\
\x20 keyboard then gets that account), off to ask for a password again. Both take effect at\n\
\x20 the next boot or login prompt and never end a running session.\n\n\
DICTATION (optional addon, needs tetron-stt; models are downloaded only on request):\n\
\x20 Leader d starts and stops listening, leader D switches between live segments and one\n\
\x20 final pass, and a click on MIC in the menubar toggles. The live text shows on the bottom\n\
\x20 line and the finished text is typed into the focused window; ending with the enter word\n\
\x20 (default \"make it so\") presses Enter. Settings > Dictation sets the options and downloads\n\
\x20 the models (about 0.9 GB); the dictation_* config keys are the same. The microphone is the\n\
\x20 one on the computer where the client runs.\n\n\
RIGHT-CLICK MENU (desktop icons and Files; leader . from the keyboard):\n\
\x20 Open (video and audio play in the window with mpv), Open with... (apps for the file\n\
\x20 type, fresh and other editors for text), Set as wallpaper, Extract here / List\n\
\x20 contents (archives), Cast to Chromecast (video, audio and images; needs catt, picks\n\
\x20 `cast_device`, runs in a window and closing it stops the cast), Copy path, Open\n\
\x20 terminal here, Get Info, Send to... (scp to a saved system), Rename, Compress...\n\
\x20 (.7z, .zip, .tar.gz), Encrypt... (.7z AES-256 with hidden names, AES .zip,\n\
\x20 .tar.gz.age, .tar.gz.gpg; the tool asks for the password in a window; needs 7z,\n\
\x20 age or gpg), Move to Trash. Extract here also decrypts .gpg and .age. On a plain Linux console (not kmscon, ssh or a\n\
\x20 GUI terminal) View full screen shows images with fbi and Play full screen plays\n\
\x20 video with mpv; q returns, apps keep running. Under kmscon both work once the\n\
\x20 full screen helper is installed (install-tetron-wm-suite.sh --fullscreen): it switches\n\
\x20 to the spare VT, shows the video, images or PDF pages with mpv (fbi, fim or fbgs only\n\
\x20 without mpv or a DRM display) and switches\n\
\x20 back, no sudo. Settings > Windows > Full screen helper service starts or stops it (sudo\n\
\x20 systemctl, prompted in the terminal); the helper is off unless you install it. A window's title bar has Minimize,\n\
\x20 Maximize, Move, Rename and Close.\n\n\
IMAGE VIEWER (images and PDFs; image_viewer = auto | graphics | cells):\n\
\x20 Kitty graphics where the terminal has them, else chafa cells (any terminal).\n\
\x20 + - or the wheel zoom, 0 fits, arrows or a drag pan, n p next/previous in the folder,\n\
\x20 m graphics/cells, i info line, f full screen (plain console), Esc or q closes.\n\
\x20 A PDF shows one page at a time (pdftoppm); n p turn pages. Open with... also offers\n\
\x20 its text in a pager (pdftotext), tdf and timg; full screen on a console uses fbgs.\n\n\
STORE (leader S, or the launcher):\n\
\x20 The Store is tetron-appstore (store_app), its own program in a window named Store; it\n\
\x20 works in any terminal too. Type to search (from:trove, from:awesome, from:tetron show one\n\
\x20 list), Enter installs or launches, Alt+O or a right click opens the app menu (open or\n\
\x20 copy the project and prebuilt-binaries links), F5 updates the list. When it is not\n\
\x20 installed, opening the Store opens a window that installs it.\n\n\
LAUNCHER SYSTEM SECTION (click the top-left button):\n\
\x20 Systems  switch to a saved remote machine over ssh\n\
\x20 Detach   leave; apps keep running        Reload  restart the UI, apps keep running\n\
\x20 Quit     stop tetron-wm, closing all apps\n\
\x20 Power    Suspend / Reboot / Power off the COMPUTER (each asks first; a refused action\n\
\x20          opens a window saying what was tried; set [power_commands] to change how;\n\
\x20          power_menu = false removes it, for servers that must stay up)\n\n\
FILES:\n  config:  $XDG_CONFIG_HOME/tetron-wm/config.toml (default ~/.config/tetron-wm/)\n\
\x20 themes:  <config dir>/themes/*.toml\n  log:     ~/.local/state/tetron-wm/debug.log (rotated .1 .. .3)\n\
\x20 sockets: $XDG_RUNTIME_DIR/tetron-wm-$USER/ (named sessions in sessions/NAME/)\n\n\
CONFIG KEYS (config.toml):\n",
        env!("CARGO_PKG_VERSION")
    );
    let w = CONFIG_KEYS.iter().map(|k| k.0.len()).max().unwrap_or(0);
    let dw = CONFIG_KEYS.iter().map(|k| k.1.len()).max().unwrap_or(0);
    for (k, d, desc) in CONFIG_KEYS {
        s += &format!("  {k:<w$}  {d:<dw$}  {desc}\n");
    }
    s += "\nKEYS - press the leader (Ctrl+Space), release it, then the key:\n\
\x20 Rebind the leader with leader = \"ctrl+b\" and any action with [keys] action = \"x\" (see CONFIG KEYS).\n\
\x20 ACTION      KEY(S)           DOES\n";
    for (action, keys, desc) in crate::keymap::DEFAULTS {
        s += &format!("  {action:<11} {:<16} {desc}\n", keys.join(" "));
    }
    s += "\x20 (fixed)     1-9              send the focused window to grid cell N\n\
\x20 Copying out of w3m, tetron-browser or vim (they grab the mouse): leader x, drag over the text,\n\
\x20 then leader C to pick it, or leader v to paste it into another window.\n";
    s += "\nENVIRONMENT:\n";
    let w = ENV_VARS.iter().map(|e| e.0.len()).max().unwrap_or(0);
    for (n, desc) in ENV_VARS {
        s += &format!("  {n:<w$}  {desc}\n");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `pub` field of `struct Config` must have a CONFIG_KEYS row, and vice versa.
    #[test]
    fn config_keys_match_config_struct() {
        let src = include_str!("config.rs");
        let body = src.split("pub struct Config {").nth(1).unwrap().split("\n}\n").next().unwrap();
        let mut fields: Vec<&str> = body
            .lines()
            .filter_map(|l| l.trim().strip_prefix("pub "))
            .filter_map(|l| l.split(':').next())
            .collect();
        let mut keys: Vec<&str> = CONFIG_KEYS.iter().map(|k| k.0).collect();
        fields.sort();
        keys.sort();
        assert_eq!(fields, keys);
    }

    /// `--help` must keep explaining the detach / attach / named-session workflow.
    #[test]
    fn text_documents_detach_attach_and_named_sessions() {
        let t = text();
        for needle in [
            "-s, --session NAME",
            "attach [-d|-c|-r] [--as NAME] [-s NAME]",
            "-d, --detach",
            "-c, --control",
            "-r, --view",
            "SHARING",
            "attach -r --as",
            "t there takes it back",
            "leader u",
            "tetron-wm ls",
            "attached | detached | recoverable | stale",
            "launcher > Detach",
            "TETRON_WM_SESSION",
            "@session",
            "SESSIONS:",
            "RIGHT-CLICK MENU",
            "IMAGE VIEWER",
            "View full screen",
            "Power ",
            "[power_commands]",
            "screensaver [on|off|toggle|list]",
            "screensaver  ",
            "launcher_label",
            "power_menu",
            "tray_placement",
            "sessions/NAME/",
        ] {
            assert!(t.contains(needle), "--help is missing {needle:?}");
        }
        // The old wording must not come back.
        assert!(!t.contains("launcher > Exit") && !t.contains("Shutdown"), "stale labels in --help");
    }

    #[test]
    fn text_lists_every_env_var() {
        let t = text();
        for (n, _) in ENV_VARS {
            assert!(t.contains(n));
        }
    }
}
