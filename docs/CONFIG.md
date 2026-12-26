# tetron-wm configuration reference

Configuration lives at `~/.config/tetron-wm/config.toml`. A ready-to-copy file with every key at its default and a short note per key is `config.example.toml` in the repository root; this document is the full reference. Every option has a default, so the file is optional: with no config at all, the defaults below apply. You only add keys you want to change. A ready-to-edit, fully-commented template is `config.example.toml` in the repo root.

Out of the box, snapping and window shadows are off and the default theme is midnight.

## System-wide defaults

`/etc/tetron-wm/config.toml` (or the file named by `$TETRON_WM_SYSTEM_CONFIG`) holds defaults for every user of the machine, for example a cloud image that wants a small `scrollback`, `wallpaper_max_px` and `catalog_auto_update = false`. It is read under the user's `~/.config/tetron-wm/config.toml`: a key the user sets replaces the system key, tables merge key by key, and an array (such as `launcher`) in the user's file replaces the system array whole. A key in neither file keeps the built-in default. A system file that does not parse is logged and ignored; a user file that does not parse is left untouched and the system file applies. Saving from Settings writes only the keys you changed into your own file, never the values that came from the system file.

## Option reference

Each row is the TOML key, its type, the default, and what it does.

| Key                          | Type                              | Default                               | Meaning                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ---------------------------- | --------------------------------- | ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `snapping_enabled`           | bool                              | `false`                               | Drag a window to a screen edge to snap it there.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `snap_threshold`             | int                               | `3`                                   | Cells from the edge that trigger a snap (1–10); only applies when snapping is on.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `window_shadows`             | bool                              | `false`                               | Draw drop shadows behind windows (file only; not in Settings).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `natural_scroll`             | bool                              | `true`                                | "Natural" wheel/touchpad scroll: down goes back into history. Set `false` for traditional. Does not affect Shift+PageUp/PageDown.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `launch_maximized`           | bool                              | `false`                               | Open new app windows maximized (filling the work area).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `store_app`                  | string                            | `"tetron-appstore"`                   | The Store program, run in a window named "Store": installs, launches and the app menu open in tetron-wm windows. `""` means tetron-appstore; when it is missing, opening the Store installs it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `fullscreen` | bool | `true` | Full screen video, images and PDFs (right-click items, the viewer `f` key). `false` hides them and skips the framebuffer, DRM and waiter probes at attach (leaner on a machine that does not use them). Also in Settings > Windows, which has a second row, Full screen helper service, to start or stop the waiter (`sudo systemctl enable --now` / `disable --now tetron-wm-fullscreen@$USER.service`, the unit the optional tetron-wm-fullscreen package ships, on tty9; an older `tetron-wm-fullscreen.service` written by the suite installer is used where it exists). |
| `auto_tile`                  | bool                              | `false`                               | Auto-arrange all windows into the tiling grid as they open and close.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `grid_rows`                  | int                               | `2`                                   | Tiling grid rows (1–6).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `grid_cols`                  | int                               | `2`                                   | Tiling grid columns (1–6).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `tile_gap`                   | int                               | `0`                                   | Cells of gutter between tiled windows.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `theme`                      | string                            | `"midnight"`                          | Color theme: a built-in (`midnight`, `gruvbox`, `pastoral`, `windows`) or the stem of a theme file (see `theme_dir`; the suite installer downloads `nord`, `dracula`, `dawn`, `newmoon` and `contrast` there). An unknown name shows midnight and a note in Settings. A file with a built-in's name overrides it. (`light` is a deprecated alias for `pastoral`.)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `theme_dir`                  | string                            | `<config>/themes`                     | Your directory of `*.toml` theme files, the first place themes are read from. Relative paths resolve against the config dir. After it come `~/.local/share/tetron-wm/themes` (`$XDG_DATA_HOME`, where downloaded themes go) and `tetron-wm/themes` under each `$XDG_DATA_DIRS` entry (default `/usr/local/share` then `/usr/share`); a theme name found earlier wins, with its own picture. `$TETRON_WM_THEMES_DIR` replaces the whole list with one directory. A theme file is a flat table of palette fields (`desktop_bg`, `window_bg`, `title_focus`, `title_blur`, `title_fg`, `border`, `shadow`, `ctrl_fg`, `close_fg`, `menubar_bg`, `dock_bg`, `text`, `dim`, `accent`, `active_bg`, plus the optional `success`, `error`, `accent_fg`, `icon_fg`) → `#rrggbb` / `#rrggbbaa` / named color (see [Theme file keys](#theme-file-keys)); optional `name` and `base` (built-in to inherit unset fields from), and an optional `[vt16]` table pinning roles to 16-colour palette indices (`desktop_bg = 6`; 0-7 for backgrounds) for the bare Linux console, where the 16-colour version is otherwise derived from the theme's own hues, and an optional `[ansi]` table setting the 16 colours hosted apps see. Create one with `tetron-wm theme --dump <name>`; list all names with `tetron-wm theme --list`. Low-contrast themes are warned about in the debug log, never rejected.                                                                                  |
| `icon_style`                 | string                            | `"auto"`                              | Icon and symbol glyphs where graphical (Kitty) icons can't render (kmscon, bare VT, SSH): `auto` (ascii on a bare console, unicode elsewhere), `ascii` (kernel console fonts, renders everywhere), `unicode` (DejaVu Sans Mono symbols, kmscon and GUI terminals), `nerd` (Nerd Font glyphs, needs one installed — tetron-os ships it), or `emoji`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `launcher_cli`               | string                            | `"search"`                            | Where installed command-line tools (`jq`, `unzip`: programs that print and exit) are listed in the launcher. `"search"`: not in the menu; a typed search finds them, after the other apps. `"menu"`: in the menu too. `"hide"`: in neither. They work in a shell and from the Store either way, and your own `[[launcher]]` entries always show. Settings > Launcher > CLI tools. |
| `launcher_label`             | string                            | `"tetron"`                            | Text of the menubar launcher button: up to 6 single-width characters (shorter ones are centred, so the bar never shifts), or `@session` to show the session name in a named session.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `terminal_bg`                | string                            | unset (follow theme)                  | Default background inside hosted app windows, independent of the desktop theme: `#rrggbb` or a named color. Unset follows the theme's `window_bg`. Applies live to running apps (no app-server restart) when the app server supports it (protocol v4+). Settings → Terminal edits it with presets, hex entry and a Preview / Save / Revert flow.                                                                                                                                                                                                                                                                                                                                                                                  |
| `terminal_fg`                | string                            | unset (follow theme)                  | Default foreground inside hosted app windows: `#rrggbb` or a named color. Unset follows the theme's `text`. Same live apply and Settings section as `terminal_bg`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `scrollback`                 | int                               | `10000`                               | Scrollback kept per app window, in lines (0 to 100000 lines). The main memory cost of a busy window; lower it on small machines. Read when a window opens, so a change applies to new windows without restarting the app server. |
| `scrollback_total_mb`        | integer                           | `0`                                   | Memory cap in megabytes (MB) for the scrollback of all windows together, for example `48` (`0`, the default, = no cap; each window is still bounded by `scrollback`). A cell takes 24 bytes, so a 200-column window at 10000 lines is about 48 MB and 10 busy windows would take 480 MB. When the windows together hold more than the cap, the least recently active windows lose their oldest lines first, down to 1000 lines each, until it fits; below the cap nothing changes. Checked every 2 seconds, applies without a restart. On a small VM set it with `scrollback` (for example `scrollback = 2000` and `scrollback_total_mb = 48`). |
| `drag_fps`                   | integer                           | `0`                                   | Most frames a second drawn while a window is moved or resized (`0`, the default, = no cap, about 60). A drag changes much of the screen on every frame; on a slow console a value such as `20` saves CPU in tetron-wm and in the terminal that draws. Also in Settings > Windows ("Drag frame limit"), where it applies at once; after a hand edit run `tetron-wm reload`. |
| `truecolor`                  | bool                              | auto-detect                           | Force 24-bit color on/off. Unset = detect from known truecolor terminals + `COLORTERM`. Set `true` when the terminal supports truecolor but omits `COLORTERM` (common with `TERM=xterm-256color`), else subtle themes quantize to the 256-color cube (nord → teal/navy). `TETRON_WM_TRUECOLOR=1/0` env overrides this.                                                                                                                                                                                                                                                                                                                                                                                                            |
| `wallpaper`                  | string                            | `"default"`                           | Desktop wallpaper, a picture drawn as colored cells via `chafa` (so it works on any terminal incl. a kmscon console) and composited behind the windows. `"default"` (or empty) is the active theme's own picture: the theme file's `wallpaper` key, else the image next to it with the same name (`dawn.toml` + `dawn.jpg`), else the one built into the binary (midnight, gruvbox, pastoral and windows each have one; any other theme shows midnight's). `"black"` and a `"#rrggbb"` colour make a flat desktop with no `chafa`; `"none"` is the theme's own `desktop_bg`. Anything else is your own pick and stays when you change theme: an absolute path, a `~`-path, or a name looked up in the theme directories in order (`~/.config/tetron-wm/themes/`, `~/.local/share/tetron-wm/themes/`, the system ones), then the config root, then the old `wallpapers/` folder. Surrounding quotes, `file://` URLs and a leading `$HOME` are accepted, so a pasted path works. Below 256 colors `default` is the theme's `desktop_bg` (a picture turns to noise there), while a file you chose is still drawn. A missing file shows the theme's picture (logged, and noted under the row in Settings → Appearance); a missing `chafa` → solid desktop. For a plain desktop on purpose use `wallpaper = "none"` or `wallpaper_enabled = false`. In Settings, clearing the field writes `default` back. `TETRON_WM_WALLPAPER=<value>` env overrides this. |
| `wallpaper_enabled`          | bool                              | `true`                                | Master on/off for the wallpaper. When `false`, the desktop is solid even if `wallpaper` names an image. (Settings → Appearance toggles this.)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `wallpaper_max_px`           | integer                           | `1920`                                | Width cap in pixels of the picture wallpaper that a Kitty-graphics terminal draws (clamped to 320 to 7680; before 0.15.46 it was a fixed 3840). The wallpaper is a soft background, so a smaller picture looks the same and costs less memory in the daemon and less data over SSH. The finished picture is cached in `$XDG_CACHE_HOME/tetron-wm/wallpaper` (newest 6 kept), so an attach or a resize to a size seen before does no decoding. Has no effect on the cell (chafa) wallpaper. |
| `catalog_auto_update`        | bool                              | `true`                                | Whether the daemon checks for a newer app catalog by itself, at most once a day, from GitHub on its own thread (the packaged copy is used when the check fails or is off). Set `false` on a machine that should make no network access of its own, for example a cloud image where `apt upgrade` updates the catalog package; the Store still updates the catalog on request. |
| `settings_hidden`            | array of strings                  | `[]`                                  | Settings pages to leave out of the sidebar, by name (`"Display"`, `"Cast"`, `"Dictation"`, `"App Collections"`, any page except About; case does not matter). Up and Down, Page keys and clicks skip them. Sound is also left out by itself on a machine with no sound card and no `wpctl`. For an image or machine that has none of the hardware a page is for, usually set in the system-wide file. |
| `wallpaper_mode`             | string                            | `"auto"`                              | How a picture wallpaper draws. `"auto"`: a real picture where the terminal draws Kitty images below cell backgrounds (VTium, kitty, Ghostty, detected from `TERM_PROGRAM`/`TERM`; `TETRON_WM_IMAGE_LAYERS=1` or `0` overrides), placed once under the desktop cells, which then use the terminal's default background; elsewhere the `chafa` cell version. `"graphics"`: the picture whenever Kitty graphics work (a terminal without the below-background band would draw it over the windows). `"cells"`: always the `chafa` cell version. The picture is scaled once to the screen's pixel size and cropped to fill. |
| `colors`                     | string                            | `"auto"`                              | Color depth: `"auto"` uses what the terminal reports (16 on the bare Linux console, black and white with `NO_COLOR` or a vt100-class `TERM`), or force `"mono"` (black and white), `"16"`, `"256"` or `"truecolor"`. Settings → Appearance → Colors switches it live, no reattach. `TETRON_WM_COLORS` set for a client wins over this. |
| `console_text_size`          | string                            | `"default"`                           | Console text size on the VTium console. `"default"` keeps the size `/etc/vtium/vtium.conf` sets (TetronOS: DejaVu Sans Mono 14, the same as the kmscon fallback); `"small"`, `"medium"`, `"large"` and `"xlarge"` are cells about 12, 16, 20 and 24 pixels tall, larger on screens taller than 1080 lines (a 4K screen gets the same grid as 1080p). tetron-wm asks VTium with `CSI 8 ; rows ; 0 t`, which needs `allow-window-ops` in vtium.conf (tetronos-console 0.15.0-4 turns it on); the size lasts until the console session ends. Settings → Display → Console text size switches it live. No effect on kmscon or other terminals. VTium's own Ctrl+= and Ctrl+- zoom keys change the size for the moment, without changing this setting. |
| `cast_device`                | string                            | `""`                                  | The Chromecast for the right-click **Cast to Chromecast** on video, audio and image files and for `tetron-wm cast`: a device name or IP, as `catt -d` and `casttui -d` take it. Empty uses the tool's own default device. Needs [catt](https://github.com/skorokithakis/catt) installed; the item is hidden without it. The cast runs in a window (catt serves the file from this machine until playback ends), so the Chromecast must be on the same LAN, and closing the window stops it. |
| `cast_command`               | string                            | `""`                                  | The program that serves and casts the desktop (`tetron-wm cast`); it must speak `casttui --cells`. Empty uses `casttui`. Casting is an optional addon: without casttui installed the launcher item is hidden and the key shows a message. |
| `cast_fps`                   | integer                           | `15`                                  | Desktop cast updates per second (1 to 60). |
| `dictation_enabled`          | bool                              | `true`                                | Dictation on or off. Off hides `MIC` in the menubar, stops a running provider and makes the leader keys say it is off. It is only shown at all when the tetron-stt addon is installed. Also **Settings → Dictation**. |
| `dictation_command`          | string                            | `""`                                  | The dictation provider program; it must speak the JSON lines protocol (see `docs/HOWTO_tetron-wm_dictate_into_the_focused_window.md`). Empty uses `tetron-stt`. Started as `<command> serve ...` by the client on the first toggle. Optional addon: without it the leader keys show a message. |
| `dictation_mode`             | string                            | `"segment"`                            | Starting mode: `segment` (live text, committed on pauses) or `final`. |
| `dictation_pause`            | float (seconds)                   | `1.2`                                 | Silence that ends a dictated segment. |
| `dictation_enter_word`       | string                            | `"make it so"`                        | A trailing spoken phrase that presses Enter after the text. Empty disables it. |
| `dictation_threads`          | integer                           | `0`                                   | CPU threads for dictation. `0` lets the provider choose. |
| `notify_popups`              | bool                              | `true`                                | Show notifications as cards at the top right. `false`: only in the list (leader `b`, or `!` in the menubar). Settings > Notifications. |
| `notify_secs`                | integer                           | `5`                                   | Seconds a card shows: any whole number; Settings offers 3, 5, 8, 15, 30 and 0. `0` keeps it until it is clicked. Critical ones always stay, and a sender can ask for its own time. |
| `notify_dbus`                | string                            | `"auto"`                              | Receive other programs' notifications over D-Bus (`org.freedesktop.Notifications`, as `notify-send` and browsers use). `"auto"`: not when `DISPLAY` or `WAYLAND_DISPLAY` is set, because that desktop shows them itself. `"on"`, `"off"`. tetron-wm never takes the service from a program that already has it. Applies on reload. |
| `image_viewer`               | string                            | `"auto"`                              | How the built-in image viewer draws. `"auto"`: Kitty graphics when the terminal supports them (kitty, Ghostty, WezTerm), never on a bare Linux console; otherwise the image as colored cells via `chafa` (works everywhere, kmscon and the bare console included), or built-in half blocks when chafa is missing. `"graphics"` uses Kitty graphics whenever the terminal reports them; `"cells"` always draws cells. In the viewer `m` cycles the three for that window. |
| `default_project_dir`        | string                            | home (`~`)                            | Directory the working-directory picker opens at.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `show_hidden_dirs`           | bool                              | `false`                               | Show hidden (dot) directories in the picker by default.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `filemanager_view`           | string                            | `list`                                | File-manager view: `icon` or `list`. List is the default; this override key round-trips but is not yet applied at startup.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `recent_dirs`                | list of string                    | `[]`                                  | Legacy. Recently used working directories now live in `~/.local/share/tetron-wm/state.toml`. An old value here is migrated once and then removed from `config.toml`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `desktop_enabled`            | bool                              | `true`                                | Show the files and shortcuts on the desktop (`~/Desktop` plus `[[desktop_pins]]`). Settings > Appearance > Desktop show files.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `desktop_icons`              | string                            | `"auto"`                              | How desktop icons draw. `"auto"` and `"graphics"`: picture icons and photo thumbnails where the terminal shows Kitty graphics (VTium, kitty, Ghostty), the `icon_style` glyphs elsewhere. `"cells"`: always the `icon_style` glyphs, also on a terminal with graphics. Settings > Appearance > Desktop icons.                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `week_start`                 | string                            | `"auto"`                              | First day of the week in the menubar calendar: `"auto"` (the system's: the `LC_TIME` locale on Linux, the region settings on macOS; Sunday when it can not be read), `"sunday"` or `"monday"`. Settings > Display > Calendar week starts. |
| `desktop_scrim`              | string                            | unset (off)                           | Backing drawn behind desktop icon glyphs and labels **when a wallpaper is shown**, for legibility. Off by default (since 0.15.27): unset, `"none"` or `"off"` draws none, labels sit directly on the wallpaper (white ink). `"on"` = `#000000c8`; or a color (`#rrggbb` / `#rrggbbaa` / named). No effect on the solid desktop. (Settings → Appearance → "Icon label scrim" toggles it on/off.)                                                                                                                                                                                                                                                                                                                                                                            |
| `desktop_pins`               | list of table                     | none                                  | Pinned desktop shortcuts (see "App entries"); otherwise the desktop shows only real ~/Desktop contents.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `desktop_positions`          | map                               | `{}`                                  | Legacy. Saved desktop icon positions now live in `~/.local/share/tetron-wm/state.toml`. An old value here is migrated once and then removed from `config.toml`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `assistant_command` | string | `opencode` | Agent the ✦ assistant runs: an agent id (Settings > AI > Agent lists the agents from the app catalog and `assistant_agent`), else a command line split on spaces. |
| `assistant_args`             | list of string                    | `[]`                                  | Extra arguments passed to the assistant CLI.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `assistant_agent` | list of tables | `[]` | `[[assistant_agent]]`: `id`, and any of `label`, `command`, `args`, `context_files` (other instruction file names, linked to `AGENTS.md`), `env`, `briefing` and `mcp` (each: `file` + `template` `json` or `opencode` written in the AI folder, `args`, `env`; `{{BRIEFING}}`, `{{AI_DIR}}`, `{{MCP_JSON}}`, `{{MCP_BIN}}` are filled). The same `id` as a catalog agent overrides it field by field; a new `id` adds an agent. |
| `assistant_mcp` | bool | `false` | Give the agent the tetron-wm desktop tools over MCP: at launch the agent is told to start `tetron-wm mcp`, which runs only while the agent does. Off removes the files it wrote. |
| `assistant_cwd` | string | unset | Where the AI agent starts: unset = `assistant_code_dir`; `ask` = the folder picker at each launch; `ai` = the AI folder (`~/.local/share/tetron-wm/assistant`, where `AGENTS.md` is written); or a path. Outside the AI folder the agent gets the briefing through its catalog `briefing` entry (opencode: `OPENCODE_CONFIG`; Claude Code: `--append-system-prompt-file`; pi: `--append-system-prompt`), never a file in your folder. |
| `assistant_code_dir` | string | `~/code` | Folder the assistant clones and builds suite code in; also the Files sidebar Code entry. |
| `assistant_mode`             | string                            | `"panel"`                             | How the assistant opens: `panel` (right-docked) or `window` (floating).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `update_branch`              | string                            | `"main"`                              | In-app updater channel: `main` (stable prebuilt) or `dev`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `apps`                       | list of table                     | `[]`                                  | Apps auto-started at launch and shown in the taskbar (see "App entries").                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `launcher`                   | list of table                     | `[]`                                  | Apps offered in the launcher/spotlight; falls back to `apps` when empty.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `default_apps`               | map string→string                 | built-in                              | File-role → handler command map, for "open with".                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `open_with`                  | map string→list of strings        | none                                  | `[open_with]`: extra programs for the right-click **Open with…** menu, per file role (`image`, `video`, `audio`, `text`, `code`, `archive`, `pdf`, `other`). They are always listed, after the ones tetron-wm detects, whether or not the program is on `$PATH`, so put your own tools here, for example `video = ["casttui"]`. Each entry is a command line and the file path is added as the last argument. They also appear in Settings → Default Apps. |
| `dock_badges`                | map string→string                 | claude=orange, kilo=yellow            | Per-app badge colors (shown on the taskbar pill): a keyword (case-insensitive substring of the app name or command) mapped to a named color or `#rrggbb`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `screenshot_dir`             | string                            | `""`                                  | Directory for screenshots taken with the leader `s` key or launcher → tetron-wm → Screenshot. Empty uses `~/Pictures` if it exists, else `$HOME`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `web_home`                   | string                            | `"https://lite.duckduckgo.com/lite/"` | Start page for text web browsers launched with no URL (w3m exits at once without one). Empty launches them bare.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `screensaver`                | string                            | `"black"`                             | Effect used when the screensaver starts without one named: `black` or `clock` (`tetron-wm screensaver list`). On demand only (leader `z` or `tetron-wm screensaver`), there is no idle timer.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `log_level` | string | `"info"` | How much goes into the log, `~/.local/state/tetron-wm/debug.log` (`~/Library/Logs/tetron-wm/` on macOS), which is rotated at 4 MiB into `debug.log.1` .. `.3` with the oldest dropped (16 MiB at most). `error`, `warn`, `info` (events: session start, launches, closes, settings changes, updates) or `debug` (also every apphost message, wallpaper load and desktop reload). `TETRON_WM_DEBUG=1` forces `debug` for one run. Also in Settings > Config Edit, applied at once. Before 0.15.6 the log was `~/tetron-wm-debug.log`; the first start moves it to `debug.log.1` (after any rotated files already there), where it lasts three rotations. |
| `power_menu`                 | bool                              | `true`                                | Show launcher → Power (Suspend / Reboot / Power off). `false` removes it and refuses the actions everywhere, for machines that must stay up (remote servers).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `power_commands`             | table of action → command or list | built-in chain                        | `[power_commands]` with `suspend`, `reboot`, `poweroff`. A value is a command line or a list tried in order until one succeeds; it replaces the built-in chain (systemd, elogind, sudo/doas, busybox). An empty list hides the action.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `leader`                     | string                            | `"ctrl+space"`                        | Leader chord, `ctrl+<key>`. Needs `tetron-wm reload`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `keys`                       | table of action → key or list     | built-in                              | `[keys]` leader-key overrides per action, e.g. `launcher = "l"` or `launcher = ["l", "enter"]`. Setting an action replaces its default keys. Every action and its defaults are in the "Leader keys" table below. An entry with no valid key is ignored and logged.                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `clipboard_history`          | bool                              | `true`                                | Keep a history of everything copied (OSC 52 stores, `Ctrl+Shift+C`, mouse selections, the `clip` CLI). Browse it from the menubar clipboard segment.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `clipboard_persist`          | bool                              | `true`                                | Save the history to `~/.local/share/tetron-wm/clipboard-history.jsonl` (mode 0600). `false` keeps it in memory only.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `clipboard_record_selection` | bool                              | `true`                                | Record mouse text selections in the history, not just explicit copies.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `clipboard_history_size`     | int                               | `100`                                 | Maximum unpinned history entries.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `clipboard_item_max_kb`      | int                               | `256`                                 | Entries larger than this many KB are not recorded.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `clipboard_ttl_secs`         | int                               | `0`                                   | Expire unpinned entries after this many seconds; `0` never expires.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `clipboard_ignore_apps`      | list of string                    | `[]`                                  | Do not record copies made while an app whose name or command contains one of these (case-insensitive) is focused, e.g. password managers.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `clipboard_shims`            | string                            | `"auto"`                              | Put `xclip`/`xsel`/`wl-copy`/`wl-paste` shims on the `PATH` of launched apps so they use this clipboard: `auto` (only when there is no display), `on`, `off`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `clipboard_fake_display`     | bool                              | `false`                               | Give launched apps a dummy `WAYLAND_DISPLAY` when there is no display, so tools that only look for a clipboard helper when a display variable is set (Neovim) use the shims. Programs that test for a desktop session (`xdg-open`, GUI toolkits) then think one exists, so it is off by default.                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `clipboard_gui_bridge`       | string                            | `"auto"`                              | Mirror the real X11/Wayland clipboard into the history: `auto` (when a display exists), `on`, `off`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `clipboard_osc52_read`       | string                            | `"focused"`                           | Who may READ the clipboard with an OSC 52 query: `focused` (only the focused window), `always`, `never`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `tray_placement`             | table of segment → string         | see meaning                           | `[tray_placement]`: where each status segment lives, by key `cpu`, `mem`, `battery`, `bluetooth`, `wifi`, `tetron`, `bell`: `bar` (always on the bar), `info` (in the ⓘ menu) or `auto` (on the bar, overflowing into the ⓘ menu when space runs out). Defaults: `cpu`, `mem`, `bluetooth` = `info`, the rest `auto`. A CPU or memory reading of 90% or more shows on the bar anyway.                                                                                                                                                                                                                                                                                                                                             |
| `tray_tools`                 | map string→string or list         | built-in                              | Command for the tray popovers' `▸ Open …` row, per item: `cpu`, `mem`, `battery`, `bluetooth`, `network`, `volume`, `calendar`. A value is one command line or an ordered list; the first whose program is on `$PATH` wins. Prefix a command with `hold:` to run it through `sh -c` and keep the window open until Enter (for one-shot output). An empty list removes the row. Defaults: cpu `htop`, else `top` (even if not detected); mem `hold:free -h`, `hold:vm_stat`; battery `jolt`, `hold:upower -i $(upower -e \| grep -m1 -i bat)`, `hold:pmset -g batt`; bluetooth `bluetui`, `bluetoothctl`, `hold:blueutil --paired`; network `wlctl`, `nmtui`, `iwctl`, `hold:ip -br addr`, `hold:networksetup -listallhardwareports`, `hold:ifconfig`; volume `wiremix` (with `-s extracompat` on the ascii icon style), `pulsemixer`, `ncpamixer`, `alsamixer`. calendar `calcurse` (the clock popover). When no volume mixer is installed, Linux shows a `Get wiremix (Store)` row instead; without calcurse the clock popover shows `Get calcurse (Store)`. |

## App entries

`apps`, `launcher`, and `desktop_pins` are arrays of tables. Each entry's fields:

| Field          | Type           | Meaning                                                                   |
| -------------- | -------------- | ------------------------------------------------------------------------- |
| `name`         | string         | Label shown in the titlebar and taskbar.                                  |
| `command`      | string         | Executable to run (or a `@builtin` like `@files`, `@store`).              |
| `args`         | list of string | Arguments for the command.                                                |
| `category`     | string         | Grouping shown in the launcher menu.                                      |
| `requires_cwd` | bool           | Prompt for a working directory before launching.                          |
| `cwd`          | string         | Fixed working directory to start in.                                      |
| `cli`          | bool           | Wrap a CLI tool so its window does not exit instantly (gives it a shell). |
| `root`         | bool           | Run it with `sudo` (or `doas`), which asks for your password in the window. `false`: never, for example for `termshark` when you are in the `wireshark` group. Unset: apps the catalog knows to need root (`iftop`, `powertop`, `cfdisk`) do, when the entry has no `args`. Not read for `[[apps]]`. |
| `warn`         | string         | Confirmation text shown before launching (for destructive tools).         |

Example:

```toml
## Add to config.toml
[[apps]]
name = "Shell"
command = "bash"
args = []

[[launcher]]
name = "htop"
command = "htop"
cli = true
category = "System"
```

## Keyboard and mouse (not config, built in)

These behaviors are fixed in tetron-wm and do not need configuration:

- Select text in a terminal window by left-drag (highlighted).
- Paste the primary selection: middle-click, three-finger tap, or `Shift+Insert`.
- Clipboard: `Ctrl+Shift+C` copies the selection (and to the host via OSC 52), `Ctrl+Shift+V` pastes it.
- Scrollback: mouse wheel, or `Shift+PageUp` / `Shift+PageDown`.
- Hold `Shift` to force terminal selection/paste even over an app that is grabbing the mouse.
- Right-click a desktop icon or a file in Files (or leader `.`): Open (with no `[default_apps]` handler, video and audio play in the window with `mpv --vo=tct` / `--no-video`), Open with… (apps for the file type, fresh and other editors for text, casttui for video and audio when installed), Set as wallpaper, Extract here and List contents for archives (tar, zip, 7z, rar, gz/xz/bz2/zst; also decrypts `.gpg` and `.age`, and opens AES zips with 7-Zip when installed), Compress… (`.7z`, `.zip`, `.tar.gz`) and Encrypt… (`.7z` AES-256 with hidden file names, AES `.zip`, `.tar.gz.age`, `.tar.gz.gpg`; the tool asks for the password in a window, so it never reaches the command line, disk or log; local folders only; the original stays; `.7z` and `.zip` do not keep Unix owners and only partly keep permissions, the `.tar.gz` formats keep them), Cast to Chromecast (video, audio and images, with catt), Copy path, Open terminal here, Get Info, Send to… (scp to a saved Systems entry, in a window so prompts work), Rename, Move to Trash. On a plain Linux console, View full screen (images, fbi or fim) and Play full screen (video, `mpv --vo=drm` or `cvlc --vout fb`) hand the screen over and come back on quit. Under kmscon, Play full screen and View full screen (images and PDF pages with mpv over DRM, since many GPUs show nothing from fbi while kmscon holds the display; fbi, fim or fbgs only without mpv or DRM) work with the full screen helper (`install-tetron-wm-suite.sh --fullscreen`, `--fullscreen-vt N`, default tty9): a systemd service running `tetron-wm fullscreen-waiter` as your user in its own login session on a spare VT. The client sends it the file path over an owner-only socket in `$XDG_RUNTIME_DIR`; it switches there through logind (no root), runs `mpv --vo=drm` with hardened options (or fbi, fim or fbgs, chosen by the helper from the kind of file, never from the request; the route follows what the machine has: video uses mpv over DRM, else cvlc on the framebuffer; images use fbi, fim, then mpv over DRM with n / p, arrows, + - 0 and q; PDFs use fbgs with gs, else pdftoppm pages through mpv; a machine with no `/dev/fb0`, as with the NVIDIA driver, simply takes the DRM routes, and an item is offered only when a route exists. The same choice applies on a plain console), and switches back when the program exits. The viewer's `f` key uses it too. The empty desktop offers New Folder, Open terminal here and Clean Up. Right-click a window's title bar for Minimize, Maximize, Move, Rename and Close.
- PDFs open in the same viewer, one page at a time (needs poppler: `pdftoppm`); `n` / `p` turn pages. Open with… also offers the text in a pager (`pdftotext`), `tdf` and `timg` when installed, and View full screen uses `fbgs` on a plain console.
- Image viewer (open an image from the file manager or desktop): `+` / `-` or the mouse wheel zoom, `0` fits, arrows or a left-button drag pan when zoomed, `n` / `p` (and Left / Right at fit, Space, PageDown / PageUp) step through the images in the folder, `m` switches graphics / cells, `i` toggles the info line, `f` shows it full screen with fbi or fim (plain Linux console only, not kmscon or a GUI terminal; `q` in fbi returns), `Esc` or `q` closes.

## Leader keys

Press the leader (`ctrl+space`), release it, then the key. Rebind any action under `[keys]`; setting one replaces its default keys. A key is a single character or `space`, `enter`, `tab`, `backtab` (Shift+Tab), `esc`, `left`, `right`, `up`, `down`, `backspace`.

| Action        | Default keys | Does                                                                   |
| ------------- | ------------ | ---------------------------------------------------------------------- |
| `spotlight`   | `space`      | spotlight search                                                       |
| `launcher`    | `l`, `enter` | app menu (launcher)                                                    |
| `maximize`    | `m`, `M`     | maximize focused window                                                |
| `minimize`    | `n`, `N`     | minimize focused window                                                |
| `focus_next`  | `tab`        | focus the next window (Tab again keeps cycling)                        |
| `focus_prev`  | `backtab`    | focus the previous window (Shift+Tab)                                  |
| `windows`     | `f`          | window picker: numbered list of all windows                            |
| `move`        | `w`          | move the focused window with the arrows (r resizes, Enter done, Esc undo) |
| `volume`      | `=`          | volume popover: Left/Right level, m mute, Down + Enter opens the mixer |
| `close`       | `esc`        | close focused window (asks first for app windows)                      |
| `snap_left`   | `[`, `left`  | snap left half                                                         |
| `snap_right`  | `]`, `right` | snap right half                                                        |
| `store`       | `S`          | app store                                                              |
| `settings`    | `,`          | settings                                                               |
| `activity`    | `A`          | activity monitor                                                       |
| `assistant`   | `*`          | the ✦ AI Assistant: open, show or hide (as the menubar ✦ button)       |
| `clipboard`   | `C`          | clipboard history                                                      |
| `select`      | `x`, `y`     | select mode: drag selects text even in mouse-capturing apps (one-shot) |
| `copy`        | `c`          | copy the mouse selection to the clipboard (Ctrl+Shift+C)               |
| `paste`       | `v`, `p`     | paste the clipboard into the focused app (Ctrl+Shift+V)                |
| `help`        | `?`, `h`     | shortcut help                                                          |
| `rename`      | `r`, `R`     | rename focused window                                                  |
| `tile`        | `t`          | tile all windows into the grid                                         |
| `auto_tile`   | `T`          | toggle auto-tile                                                       |
| `screensaver` | `z`          | start the screensaver (any key or mouse wakes it)                      |
| `dictate`     | `d`          | dictation: start or stop listening (needs the tetron-stt addon)        |
| `dictate_mode`| `D`          | dictation: switch between live segments and one final pass             |
| `cast`        | `o`          | cast the desktop to the Chromecast (stops it while casting)            |
| `screenshot`  | `s`          | save a screenshot (PNG) of the whole screen                            |
| `detach`      | `q`          | detach (apps keep running)                                             |
| `shutdown`    | `Q`          | quit tetron-wm (closes every app)                                      |

## Recipes

Copy-paste scenarios. `##` lines explain, `#>` lines are commands to run in a shell, `#$` lines are settings for `config.toml`. Run `tetron-wm --help` for every command.

### Sessions

```
## Start (or attach to) the default session.
tetron-wm
## List sessions: attached | detached | recoverable | stale.
tetron-wm ls
## Attach to a detached session (never starts one).
tetron-wm attach example-session-name
## Take over a session another terminal or ssh login is attached to; everybody else is detached.
tetron-wm attach -d
## Take control, and the other terminal stays and watches (t there takes it back).
tetron-wm attach -c
## Only watch a session, from another computer (how-to: HOWTO_tetron-wm_share_the_desktop_with_another_user.md).
ssh -t user@host tetron-wm attach -r --as Anna
## A separate workspace side by side with the default one.
tetron-wm -s work
## Any command can target a session.
tetron-wm -s work launch htop
## Show the session name on the launcher button.
launcher_label = "@session"
## Leave with apps running: leader q, or launcher > Detach. Stop everything:
tetron-wm kill
```

### After editing config.toml

```
## Restart the UI only; apps keep running.
tetron-wm reload
## terminal_bg / terminal_fg and clipboard shims are read by the app host: stop everything and relaunch.
tetron-wm kill
tetron-wm
```

### Themes and colors

```
## List built-in and file themes.
tetron-wm theme --list
## Switch the theme.
tetron-wm theme nord
## Write a built-in theme to ~/.config/tetron-wm/themes/gruvbox.toml to edit, then keep theme = "gruvbox".
tetron-wm theme --dump gruvbox
## In the app, Settings > Appearance > Get more themes downloads every theme file on GitHub
## that is not yet in ~/.local/share/tetron-wm/themes (one GitHub API request per click).
## More themes: nord, dracula, dawn, newmoon and contrast (white on black, no picture)
## come with the suite installer (--themes, on by default) and land in themes/.
## A theme X.toml shows X.jpg (or png, webp) from the same folder while
## wallpaper = "default", or the file its own `wallpaper = "..."` key names.
## Light desktop, dark terminals.
theme = "pastoral"
terminal_bg = "#000000"
terminal_fg = "#e6e6e6"
## Washed-out nord/dracula over ssh or a terminal that hides truecolor support.
truecolor = true

## Same, for one run only.
TETRON_WM_TRUECOLOR=1 tetron-wm

## Fewer colors. Auto-detected: the kernel console (TERM=linux) gets 16 colors,
## NO_COLOR or a vt100-class TERM gets black and white. The theme adapts by role,
## so the desktop, windows and the selection stay distinct; mono draws the
## selection in reverse video.
## TETRON_WM_COLORS is always honoured. On the bare Linux console 256 and
## truecolor are accepted but the kernel reduces them to its own 16 colors.
TETRON_WM_COLORS=16 tetron-wm
TETRON_WM_COLORS=mono tetron-wm
```


#### Theme file keys

A picture of where each key is used, with a step-by-step walkthrough: [tetron-wm_theming_guide.html](tetron-wm_theming_guide.html).

A theme is `<name>.toml` in a theme directory (`<config dir>/themes/` for your own; see `theme_dir` for the full list): a flat table of colors (`#rrggbb`, `#rrggbbaa`, or a color name). Start from `tetron-wm theme --dump <built-in>`. Any key left out is inherited (see each row), so a theme can be three lines. An invalid value is logged and the inherited one is kept.

| Key | Colors | If unset |
|---|---|---|
| `desktop_bg` | the desktop behind the windows (and the plain desktop when `wallpaper = "none"`) | `base` theme |
| `window_bg` | window body and terminal background | `base` |
| `title_focus`, `title_blur` | title bar of the focused / other windows | `base` |
| `title_fg` | title bar text | `base` |
| `border` | window frame | `base` |
| `shadow` | window shadow (alpha sets its strength; `#00000000` is none) | `base` |
| `ctrl_fg` | the minimize / maximize glyphs | `base` |
| `close_fg` | the close glyph and destructive-button fill | `base` |
| `menubar_bg`, `dock_bg` | top bar, taskbar | `base` |
| `text` | body, menu and terminal text | `base` |
| `dim` | secondary text, hints | `base` |
| `accent` | highlighted labels, panel button text, fill of the Show Desktop button | `base` |
| `active_bg` | selection: menu highlight, panel buttons, focused taskbar item | `base` |
| `success` | status text that is good: installed, verified, switched on, update available | dark green, or a deeper green when `window_bg` is light |
| `error` | status text that is bad: errors, low-contrast warning, kill | `close_fg` |
| `accent_fg` | text drawn on a fill of `accent` (the Show Desktop button) | white, or black when white would be unreadable on `accent` |
| `icon_fg` | desktop icon labels over a wallpaper picture (on the `desktop_scrim`) | white |

Other keys: `name`, `base` (a built-in to inherit from, default `midnight`), `appearance` (`dark` or `light`, informational), `wallpaper` (the theme's picture, see Wallpaper below).

`success`, `error`, `accent_fg` and `icon_fg` follow the colors in the same file, not the `base` theme's, so a light file based on midnight does not keep midnight's dark-theme green.

**`[ansi]`** sets the 16 colors hosted apps see when they use the palette (`ls --color`, `htop`, `git`), named `black red green yellow blue magenta cyan white` and the same with a `bright_` prefix. Set any subset; the rest keep the default palette. An app that asks the terminal for its colors (OSC 4) gets the same answers. Apps already running are repainted when the theme is switched.

```toml
[ansi]
red = "#ff5555"
bright_black = "#6272a4"
```

**`[vt16]`** is for the bare Linux console, which has 16 colors and only 8 backgrounds. By default the 16-color look is derived from the theme. To pin a role, give it a palette index (0 black, 1 red, 2 green, 3 brown, 4 blue, 5 magenta, 6 cyan, 7 grey, 8-15 the bright forms). Backgrounds can only use 0-7 (8-15 fold to 0-7). The roles are the 18 color keys above (all but `shadow`): `desktop_bg window_bg title_focus title_blur title_fg border ctrl_fg close_fg menubar_bg dock_bg text dim accent active_bg success error accent_fg icon_fg`. Grey themes need this: derivation only keeps a color that has a clear hue, so a grey `active_bg` becomes teal unless pinned.

```toml
[vt16]
active_bg = 7     # light grey selection
success = 10
```

Run `tetron-wm theme <name>` to try a theme; the file is read again within a second of saving, then re-select the theme to apply it. Colors that are hard to read are warned about in `~/.local/state/tetron-wm/debug.log`, never rejected.

### Wallpaper and desktop

```
## Needs chafa. Drop an image in, then reference it by name.
mkdir -p ~/.config/tetron-wm/themes && cp photo.jpg ~/.config/tetron-wm/themes/
wallpaper = "photo.jpg"
## Follow the theme again (each theme brings its own picture).
wallpaper = "default"
## A flat desktop: black, any colour, or the theme's own desktop colour.
wallpaper = "black"
wallpaper = "#004040"
wallpaper = "none"
## No wallpaper at all.
wallpaper_enabled = false
## Icon labels straight on the image, no backdrop.
desktop_scrim = "none"
## Try a wallpaper without editing the config.
TETRON_WM_WALLPAPER=~/Pictures/other.png tetron-wm reload
```

### Windows and tiling

```
## Add to config.toml
## Three columns on an ultrawide, auto-arranged, with a one-cell gutter.
auto_tile = true
grid_rows = 1
grid_cols = 3
tile_gap = 1

## Tile everything now.
tetron-wm tile

## Snap windows to screen edges when dragged.
snapping_enabled = true
## Open every app maximized.
launch_maximized = true
```

### Apps, launcher and desktop

```
## Open an app in the running desktop.
tetron-wm launch htop
tetron-wm launch nvim ~/code/notes.md

## Add to config.toml

## Start a shell at every launch.
[[apps]]
name = "Shell"
command = "bash"

## A project editor that asks for its directory, and a one-shot CLI whose output stays visible.
[[launcher]]
name = "Neovim in project"
command = "nvim"
requires_cwd = true

[[launcher]]
name = "Disk usage"
command = "df"
args = ["-h"]
cli = true

## A destructive entry asks first.
[[launcher]]
name = "Wipe cache"
command = "rm"
args = ["-rf", "/home/you/.cache/thing"]
warn = "This deletes the cache. Continue?"

## Pin the file manager on the desktop.
[[desktop_pins]]
name = "Files"
command = "@files"

## Open files with these programs (this table replaces the built-in map: list every role you use).
[default_apps]
text = "hx"
image = "@image"
directory = "@navigate"
video = "mpv"

## Extra programs in the right-click "Open with…" menu (always listed, after the detected ones).
[open_with]
video = ["casttui", "vlc --fullscreen"]
audio = ["casttui"]
```

### Keys

```
## Change the leader chord (needs reload). Avoid keys terminals use (ctrl+c, ctrl+d, ctrl+z).
leader = "ctrl+b"
## Launcher on "a" only, screensaver on "Z".
[keys]
launcher = "a"
screensaver = "Z"
```

### Clipboard

```
## Keep history in memory only, never on disk.
clipboard_persist = false
## Do not record while a password manager is focused.
clipboard_ignore_apps = ["keepassxc", "bitwarden"]
## Expire unpinned entries after a day.
clipboard_ttl_secs = 86400
## Neovim over ssh with no display: use the shims.
clipboard_shims = "on"
clipboard_fake_display = true
```

```
## Browse and manage the history from the shell.
tetron-wm clip list
tetron-wm clip pin 3
tetron-wm clip copy "some text"
```

### Remote server that must stay up

```
## No Suspend / Reboot / Power off anywhere.
power_menu = false
## Or change how they run, trying each command in order.
[power_commands]
poweroff = ["doas poweroff", "sudo poweroff"]
Hide Suspend.
suspend = []
```

### Status bar

```
## Add to config.toml
## Put battery and wifi always on the bar, CPU in the (i) menu.
[tray_placement]
battery = "bar"
wifi = "bar"
cpu = "info"

## Prefer btop for the CPU popover, remove the memory row.
[tray_tools]
cpu = ["btop", "htop"]
mem = []
```

### Screenshots, screensaver, web

```
## Save a PNG of the whole screen (needs an attached client).
tetron-wm screenshot ~/Pictures/desk.png
#$ screenshot_dir = "/home/you/shots"
## Cover the screen now; any key wakes it.
tetron-wm screensaver on clock
tetron-wm screensaver list
#$ screensaver = "clock"
## Text browsers launched with no URL open this page.
#$ web_home = "https://wiki.archlinux.org"
```

### Updates and the assistant

```
## Add to config.toml
## Track the dev channel (built from source).
update_branch = "dev"
## Use hermes instead of opencode, floating instead of docked.
assistant_command = "hermes"
assistant_mode = "window"
## Give it the desktop tools (MCP).
assistant_mcp = true
## An agent the catalog does not know yet (put tables at the end of the file).
[[assistant_agent]]
id = "newthing"
label = "NewThing"
command = "newthing"
## Inspect what happened: the in-app Logs viewer, or
tail -n 50 ~/.local/state/tetron-wm/debug.log
```

## Notes

- Changes take effect on the next tetron-wm launch, or after `tetron-wm reload` (Settings can change a subset live).
- `config.toml` is yours. Saving from the app (a Settings change, a pin, the theme) rewrites only the keys that changed: your comments, key order, commented-out blocks and unknown keys stay, and a hand edit to any other key is not reverted even while tetron-wm is running (run `tetron-wm reload` to make it take effect). Nothing is written when nothing changed. Two limits: a comment written directly above a key goes with that key if the key is removed, and when a whole `[[launcher]]`, `[[apps]]` or `[[desktop_pins]]` list changes, comments inside that list are not kept.
- The first time the file is rewritten in a session the old copy is saved as `config.toml.bak`. A file with a syntax error is never overwritten: tetron-wm logs the error (see the Logs viewer), runs on defaults, and saves again once the file parses.
- App-managed data is not in `config.toml`: desktop icon positions and recent working directories live in `~/.local/share/tetron-wm/state.toml` (`$XDG_DATA_HOME` aware). Old `recent_dirs` and `desktop_positions` keys are moved there once and removed from `config.toml`.
- The live Settings UI exposes snapping, snap threshold, grid rows/cols, gap, auto-tile, launch-maximized, natural scroll, theme, wallpaper on/off, wallpaper file, icon-label scrim, icon style, desktop icons, clipboard (including entry expiry and max item size), terminal colors (presets, hex, preview), assistant (open as, agent picker, desktop tools over MCP), and updates; the remaining keys are file-only or app-managed.
