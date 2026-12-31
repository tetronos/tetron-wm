# tetron-wm

**Website: [tetronos.github.io/tetron-wm](https://tetronos.github.io/tetron-wm/)**

**A TUI desktop. A graphical tmux.** Floating windows, a taskbar, a launcher, an app store and a mouse, all drawn as text inside the terminal you already have.

<p align="center">
  <img src="https://tetronos.github.io/tetron-wm/images/tetron-wm.png" alt="tetron-wm running in a terminal: floating windows, a top taskbar, a status tray and a mouse cursor" width="900">
</p>

Your apps run in the background, so you can close the terminal, drop an ssh connection or update tetron-wm, and everything is still there when you come back.

## Why use it

- **Windows in a terminal.** Run btop, a shell, vim and a file manager side by side. Drag titlebars, resize edges, click the taskbar. The mouse also reaches apps that use it.
- **Keeps running.** Detach and reattach from any terminal or over ssh, like tmux. Reloading or updating the UI does not close your apps.
- **Shared desktop.** Others watch your desktop from their own terminal, on this computer or over ssh, and control can move between terminals.
- **Works almost anywhere.** Any modern terminal, over ssh, or on a bare Linux console with no X11 or Wayland. From Windows, connect with PuTTY or a current [Win32-OpenSSH](https://github.com/PowerShell/Win32-OpenSSH/releases) release: the ssh built into older Windows 10 releases (OpenSSH 7.7) sends no mouse input, so clicks do nothing there, in Windows Terminal too.
- **Batteries included.** An app store with over a thousand terminal apps, a file manager, desktop icons, themes, wallpapers, a clipboard history and an optional AI assistant that runs the agent CLI you choose (opencode by default; Claude Code, Codex, pi, Antigravity CLI, Hermes or any other) with optional desktop tools over MCP (`tetron-wm mcp`).

## Install

Prebuilt binary for Linux (x86_64, aarch64) and macOS (Apple silicon, Intel). No Rust needed.

```sh
curl -fsSL https://tetronos.github.io/tetron-wm/install.sh | bash
```

It asks how much to install (minimal: tetron-wm only; desktop: plus the tools its features use, the default; extras: plus git) and what kind of machine this is, then installs. On Debian and Ubuntu it uses the `.deb` packages once a release carries them, so apt manages tetron-wm and the apps. Every way to install, what each collection brings, and how to update and remove: [INSTALL_tetron-wm_methods_and_sizes](https://tetronos.github.io/tetron-wm/INSTALL_tetron-wm_methods_and_sizes.html). How the Store, Settings > App Collections and the suite installer install apps, step by step: [APPS_tetron-wm_store_settings_apps_install_script_behaviour](https://tetronos.github.io/tetron-wm/APPS_tetron-wm_store_settings_apps_install_script_behaviour.html).

Only tetron-wm, nothing else (the suite installer, or Settings > App Collections, adds the apps later). It installs to `/usr/local/bin` with `sudo`; for your home instead:

```sh
curl -fsSL https://raw.githubusercontent.com/tetronos/tetron-wm/main/install.sh | TETRON_WM_BIN_DIR="$HOME/.local/bin" sh
```

On Debian and Ubuntu you choose the apt package (the installer adds the tetronos apt repository, so `apt upgrade` updates it) or a binary: [Deb or binary](https://tetronos.github.io/tetron-wm/INSTALL_tetron-wm_methods_and_sizes.html#deb-or-binary).

### Recommended extras

tetron-wm works on its own; the essentials collection adds the tools that make the most of it and one good app per need. By hand on Ubuntu or Debian (the same list as the `tetron-wm-desktop` package, [`packaging/desktop.toml`](packaging/desktop.toml)):

```sh
sudo apt install mpv chafa poppler-utils upower w3m gpm xclip wl-clipboard alsa-utils sshpass fonts-dejavu-core 7zip gnupg python3 curl openssh-client unzip console-setup-linux htop sshfs mc vim
```

The package also recommends tetron-browser, the web browser tetron-wm opens pages in; on amd64 it installs with `sudo apt install tetron-browser` once the [tetronos apt repo](https://tetronos.github.io/apt) is configured.

The suite installer above installs them for you with the essentials collection (only the missing ones; the system services PipeWire, NetworkManager and BlueZ are a separate question that defaults to no). They add the image wallpaper and images in the image viewer on any terminal (chafa), video in a window (mpv), PDFs in the viewer (poppler), a friendly terminal editor ([fresh](https://github.com/sinelaw/fresh), from its own installer on Linux, `brew install fresh-editor` on macOS), casting to a Chromecast ([catt](https://github.com/skorokithakis/catt) and [casttui](https://github.com/tetronos/casttui), installed with [uv](https://docs.astral.sh/uv/)), a **Web Browser** launcher entry that opens tetron-ladybird, else w3m, on your bookmarks (`tetron-wm-startpage`) and **AI Mode** for Gemini questions (`tetron-aimode`, needs a free [Gemini API key](https://aistudio.google.com/apikey) that it asks for on first run), volume and output switching (PipeWire `wpctl`), Wi-Fi, Bluetooth and battery details, desktop clipboard sync, password-based Add Remote, and better tray tools. On a bare console add `gpm` for the mouse, or kmscon for colors and mouse. What each one does, what happens without it, and the macOS equivalents: [DEPENDENCIES_tetron-wm_recommended_installs](https://tetronos.github.io/tetron-wm/DEPENDENCIES_tetron-wm_recommended_installs.html). It also downloads the extra themes (nord, dracula, dawn, newmoon and the high-contrast `contrast`, each with its wallpaper) into `~/.config/tetron-wm/themes/` without overwriting anything you have (`--no-themes` skips it).

Want a bare Linux machine that boots straight into the desktop? Use the suite installer, which can also set up the kmscon console, autologin and autostart, and can undo all of it. See [Bare console](#bare-console-no-x11-or-wayland).

## tetron mesh VPN companion network

###### TLDR: Install the entire suite.

Install suite.

[tetron](https://github.com/tetronos/tetron)

```shell
curl -fsSL https://tetronos.github.io/tetron/install.sh | bash
```

tetron-wm has first-class, optional support for [tetron](https://github.com/tetronos/tetron), the P2P mesh VPN it ships alongside in the tetron-os image (below), right in the menubar tray. The integration is self-effacing: the tray talks to the tetron daemon over its own Unix IPC socket using `tetron-proto` (the shared wire protocol, the same crate tetron-systray and tetron-webui speak), and if no daemon answers (tetron not installed, or not running) the segment simply hides. There is nothing to configure, and tetron-wm works identically with or without tetron present.

- **Status at a glance.** The tray shows `⇄<peers>` with a connection-quality dot: `●` when at least one network has a direct path, `○` when every connection is relay-only, and `off` when tetron is reachable but in standby. It is read-only, a background poll that bounds every call so a stuck daemon can never hang the tray.
- **On/off from the popover.** Click the segment for a popover with a global **Tetron [on/off]** toggle plus one row per network. Each network row toggles just that network's data plane (**Resume** / **Standby**) with its own `●`/`○` direct-or-relay indicator; the global toggle moves them all at once. These map to tetron's own `Resume`/`Standby` IPC messages, the same effect as `tetron resume` / `tetron standby` from the CLI.
- **Open terminal.** An action row at the bottom of the popover opens a terminal into tetron: it launches [`tetron-tui`](https://github.com/tetronos/tetron-tui) (the full-screen tetron dashboard) when that is installed, and otherwise prints `tetron status` and drops you into an interactive shell with the full `tetron` CLI. Invites and joining a network live in the cli or tetron-tui, not in the tray.

## First five minutes

```sh
tetron-wm
```

1. **Open the launcher.** Click the button at the top left, or press `Ctrl+Space` then `l`. The first entry is a **Shell**.
2. **Move windows.** Drag a titlebar to move, an edge to resize. The titlebar buttons minimize, maximize and close. From the keyboard, `Ctrl+Space` then `Tab` focuses the next window (keep pressing `Tab` to cycle), `Ctrl+Space` then `f` lists every window to pick one by number, and `Ctrl+Space` then `w` moves the focused window with the arrow keys (`r` to resize, Enter when done). The menubar button right of the assistant (`▼`) shows the desktop: it minimizes every window, and a second click (`▲`) brings back exactly those (`Ctrl+Space` then `H` does the same). Right-click it for Window list, Restore all, Minimize all, Tile all, Close all and New shell.
3. **Get apps.** Open the **Store** (`Ctrl+Space`, then `S`), search and install. The Store is its own program, [tetron-appstore](https://github.com/tetronos/tetron-appstore), installed with the desktop set and usable in any terminal; inside tetron-wm it opens installs and apps in windows and follows your theme. If it is missing, opening the Store installs it first. If an app needs a toolchain you do not have, the installer notices and offers to set it up first. Right-click an app (or press `Alt+O`) for its menu: Install or Launch, open or copy its project link, and open or copy its GitHub releases page when it has prebuilt binaries. Clicking either link in the details offers Open and Copy for that link.
4. **Find things fast.** `Ctrl+Space` then `space` opens a search over every app.
5. **Open files.** Double-click a desktop icon or a file in **Files**. Right-click it (or `Ctrl+Space` then `.`) for **Open with…** (for example fresh for text, or tetron-ladybird, tetron-browser, carbonyl, w3m or lynx for a web page), **Set as wallpaper**, **Extract here**, **Compress…** and **Encrypt…** (a password-protected `.7z` by default, opens on any OS; the password is asked in a window), **Cast to Chromecast** (media files, needs [catt](https://github.com/skorokithakis/catt)), **Copy path**, **Open terminal here**, **Get Info** and **Send to…** a saved system. Videos play right in the window with mpv; images open in the built-in viewer on any terminal; on a plain Linux console, **View full screen** and **Play full screen** use fbi and mpv, and under kmscon both work after the suite installer's optional full screen helper (`--fullscreen`: a service as you on a spare VT, no sudo to play). The helper is opt-in: **Settings → Windows → Full screen helper service** starts or stops it (with a sudo prompt), and `fullscreen = false` hides the full screen items and skips the hardware probes. A window's title bar has its own right-click menu.
6. **See all shortcuts.** `Ctrl+Space` then `?`.
7. **Leave without closing anything.** `Ctrl+Space` then `q` detaches. Run `tetron-wm` again to come back.

`Ctrl+Space` is the **leader**: press it, release it, then press the next key. It keeps tetron-wm shortcuts from colliding with your terminal or the apps inside it. Every key, and how to change it, is in [KEYS_tetron-wm_leader_key_table](https://tetronos.github.io/tetron-wm/KEYS_tetron-wm_leader_key_table.html).

## Sessions: detach, reattach, stay running

```sh
tetron-wm ls                    # list sessions: attached | detached | recoverable | stale
tetron-wm attach                # come back to a running session
tetron-wm attach -d             # take over a session another terminal or ssh login holds (detaches all others)
tetron-wm attach -c             # take control; the other terminal stays and watches
tetron-wm attach -r             # only watch, also over ssh
tetron-wm -s work               # a separate workspace called "work", side by side with the default
tetron-wm reload                # restart only the UI; apps keep running
tetron-wm kill                  # stop everything and close all apps
```

**Share the desktop.** `ssh -t -C user@host tetron-wm attach -r --as Anna` lets somebody watch, and `attach -c` moves control to another terminal and back. A key that can only watch, and the rest, is in [HOWTO_tetron-wm_share_the_desktop_with_another_user](https://tetronos.github.io/tetron-wm/HOWTO_tetron-wm_share_the_desktop_with_another_user.html).

**Limit who can log in.** Settings > **SSH Access** lets only the networks you tick log in over ssh (tetron, the LAN, Tailscale, an IP range). A change goes back by itself after 10 minutes unless a new login confirms it. See [HOWTO_tetron-wm_limit_ssh_logins_to_chosen_networks](https://tetronos.github.io/tetron-wm/HOWTO_tetron-wm_limit_ssh_logins_to_chosen_networks.html).

Any command can target a session with `-s NAME`. More examples are in the Recipes section of [CONFIG](https://tetronos.github.io/tetron-wm/CONFIG.html), and `tetron-wm --help` lists every command.

## Make it yours

Everything works with no config file. To change something, copy the example and edit it:

```sh
mkdir -p ~/.config/tetron-wm
cp config.example.toml ~/.config/tetron-wm/config.toml
tetron-wm reload
```

- [config.example.toml](config.example.toml) is a ready-to-copy file with every option at its default and a note on each.
- [CONFIG](https://tetronos.github.io/tetron-wm/CONFIG.html) is the full reference plus copy-paste recipes: tiling grids, themes, wallpaper, launcher entries, clipboard, servers that must stay up, and more.
- [The theming guide](https://tetronos.github.io/tetron-wm/tetron-wm_theming_guide.html) teaches you to make your own theme: every color key shown on a picture of the desktop, screenshots of the built-in themes, and a step-by-step walkthrough.
- Many options are also in the app under **Settings** (`Ctrl+Space`, then `,`). It opens on **Appearance**, where **Get more themes** downloads the themes new on GitHub. **Launcher** holds your own menu apps (Add app) and the Power menu switch, **Config Edit** the config file rows (open it in your editor, create it from the example, reset it to defaults, the old file is kept as `config.toml.bak`, reload it after a hand edit) and the log level. **App Collections** ticks the collections to have (Desktop, Essentials, Recommended, Extras; ticking one ticks the ones it advises) and applies the change with tetron-appstore.

Common first changes:

| I want                                   | Set                                                                                                                        |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| A different color theme                  | `theme = "gruvbox"` (also `midnight`, `pastoral`, `windows`; `nord`, `dracula`, `dawn`, `newmoon`, `contrast` from the installer)                                            |
| Your own color theme                     | `tetron-wm theme --dump midnight`, rename and edit it in `~/.config/tetron-wm/themes/` ([theming guide](https://tetronos.github.io/tetron-wm/tetron-wm_theming_guide.html), keys: docs/CONFIG.md)  |
| Windows to snap to screen edges          | `snapping_enabled = true`                                                                                                  |
| Windows arranged in a grid automatically | `auto_tile = true`, `grid_rows`, `grid_cols`                                                                               |
| Full screen video, images, PDFs          | `fullscreen = false` to turn them off                                                                                      |
| A wallpaper image                        | put it in `~/.config/tetron-wm/themes/` and set `wallpaper = "name.jpg"`, or a full path; `"default"` is the theme's own picture; `black`, `#rrggbb` or `none` for a flat desktop (pictures need [chafa](https://hpjansson.org/chafa/)) |
| A different leader key                   | `leader = "ctrl+b"`                                                                                                        |
| No Power menu on a server                | `power_menu = false`, or Settings > Launcher > Power menu                                                                                                       |
| Less memory per window                   | `scrollback = 2000` (lines kept per window; default 10000)                                                                 |
| Mono (no color), or fewer colors       | Settings → Appearance → Colors, or `colors = "mono"` (also `"16"`, `"256"`, `"truecolor"`)                                  |
| No notification popups                   | Settings → Notifications → Popups, or `notify_popups = false` (they stay in the list: leader `b`, or `!` in the menubar)                  |
| Images always drawn as characters        | `image_viewer = "cells"` (default `"auto"` uses Kitty graphics where the terminal has them)                                 |
| Desktop icons as text glyphs, not pictures | Settings → Appearance → Desktop icons → cells, or `desktop_icons = "cells"` (the glyphs follow `icon_style`)              |
| No files on the desktop                  | Settings → Appearance → Desktop show files, or `desktop_enabled = false`                                                   |

## Bare console (no X11 or Wayland)

tetron-wm draws everything as cells, so it also runs on a raw Linux console. For colors, mouse and real pictures there, use [VTium](https://github.com/vtium/vtium), or the maintained [kmscon](https://github.com/Aetf/kmscon) fork (colors and mouse) where VTium is not available. One script can set it all up, including starting tetron-wm after you log in, and optionally autologin (never the default):

```sh
curl -fsSL https://tetronos.github.io/tetron-wm/install.sh | bash
```

It asks before every step, is safe to re-run, and `--uninstall` puts your login console back (`--repair` fixes a machine that an earlier run left hanging at the boot splash screen). Choose `--profile terminal` (a window on a desktop, or over SSH; no console changes), `console` (a login prompt, you start tetron-wm) or `login` (a login prompt, tetron-wm starts after you log in); it then asks "Do you want to log in automatically?" (default no, `--autologin` to say yes), and use `--dry-run` to preview the plan. For scripts, `--appliance` sets up the console with tetron-wm starting after the login.

The console layout is the same as on TetronOS:

| Keys | What is there |
|---|---|
| Ctrl+Alt+F3 | the tetron console: VTium (or kmscon), a login prompt, then tetron-wm |
| Ctrl+Alt+F4, F5 | more users at the same time, each with their own login and tetron-wm (VTium) |
| Ctrl+Alt+F1 | a plain login: the rescue console when tetron-wm or the console will not start |

At boot the screen shows F3, unless a desktop login (lightdm, gdm, sddm) is enabled: then that shows, and F3 is one key away. `sudo tetron-wm console boot console` keeps the desktop installed but shows F3 at boot (`desktop` turns it back on). Automatic login is off unless you ask for it: `sudo tetron-wm console autologin on NAME` (`off`, `status`). A re-run of the script keeps a console on the VT it is on; to move one from tty1 or tty2 to tty3, run it with `--uninstall`, then again without it.

- Step-by-step: [SETUP_tetron-wm_bare_console_vtium_kmscon](https://tetronos.github.io/tetron-wm/SETUP_tetron-wm_bare_console_vtium_kmscon.html)
- Why each piece is needed, with diagrams: [the bare console guide](https://tetronos.github.io/tetron-wm/tetron-wm_bare_console_guide.html)
- Just VTium (truecolor, mouse and real pictures; Debian 13+, Ubuntu 24.04+ amd64, Arch): [install-vtium.sh](install-vtium.sh); `--check` verifies an install
- Just kmscon: [install-kmscon.sh](install-kmscon.sh)
- Mouse on a plain Linux VT comes from the `gpm` service (`sudo apt install gpm`). Without a mouse, every window can still be switched (leader `Tab`, leader `f`) and moved or resized (leader `w`) from the keyboard, and the right-click menu of a file opens with leader `.`.

## Updating

Inside the app: **Settings → Updates**. It installs the latest release, reloads, and keeps your apps running. Or re-run the install command above.

On Debian and Ubuntu, tetron-wm installed by apt (the `.deb`) is updated through apt: Settings → Updates and the install command download the release `.deb`, check it, and let apt install it, so the packaged file is never overwritten. A copy installed without the package keeps being updated in place; to switch it to the package, delete it and run the install command again.

## Troubleshooting

- **Colors look washed out.** Your terminal may do 24-bit color without saying so. Set `truecolor = true`, or run once with `TETRON_WM_TRUECOLOR=1 tetron-wm`.
- **Colors are wrong or unreadable on a basic terminal.** Pick the color depth in Settings → Appearance → Colors (Auto, Mono, 16, 256, Truecolor; config key `colors`), or force it per terminal: `TETRON_WM_COLORS=16 tetron-wm` (16 colors, the default on the bare Linux console), `TETRON_WM_COLORS=mono` (black and white, also set by `NO_COLOR`), or `256` / `truecolor`.
- **Nothing happens on `attach`.** Run `tetron-wm ls`. A `detached` session is waiting for you. `recoverable` means the daemon is gone but the apps are alive, so run `tetron-wm` to restore the windows.
- **Copying text out of an app that grabs the mouse** (vim, w3m): press `Ctrl+Space` then `x`, drag over the text, then `Ctrl+Space` then `C`.
- **No wallpaper.** Install `chafa`, or set `wallpaper_enabled = false` for a solid desktop.
- **Something else.** The in-app **Logs** viewer shows `~/.local/state/tetron-wm/debug.log`, which is what to paste into a bug report.

## Files

| Path                                         | What                                                                    |
| -------------------------------------------- | ----------------------------------------------------------------------- |
| `~/.config/tetron-wm/config.toml`            | your settings                                                           |
| `~/.config/tetron-wm/themes/`                | your themes and their pictures                                          |
| `~/.local/share/tetron-wm/`                  | app-managed data: clipboard history, icon positions, recent directories |
| `~/.local/state/tetron-wm/debug.log` (`.1` .. `.3`)    | log, rotated at 4 MiB, level from `log_level`                           |
| `$XDG_RUNTIME_DIR/tetron-wm-$USER/`          | sockets (macOS: in `$TMPDIR`)                                                                 |

## More

- [CONFIG](https://tetronos.github.io/tetron-wm/CONFIG.html): every config option, plus copy-paste recipes for common setups
- [config.example.toml](config.example.toml): a ready-to-copy config with every option at its default
- [FEATURES_tetron-wm_what_it_can_do](https://tetronos.github.io/tetron-wm/FEATURES_tetron-wm_what_it_can_do.html): everything tetron-wm can do, by task
- [KEYS_tetron-wm_leader_key_table](https://tetronos.github.io/tetron-wm/KEYS_tetron-wm_leader_key_table.html): the leader key table
- [HOWTO_tetron-wm_share_the_desktop_with_another_user](https://tetronos.github.io/tetron-wm/HOWTO_tetron-wm_share_the_desktop_with_another_user.html): share the desktop with another user
- [HOWTO_tetron-wm_limit_ssh_logins_to_chosen_networks](https://tetronos.github.io/tetron-wm/HOWTO_tetron-wm_limit_ssh_logins_to_chosen_networks.html): let only chosen networks log in over ssh.
- [HOWTO_tetron-wm_dictate_into_the_focused_window](https://tetronos.github.io/tetron-wm/HOWTO_tetron-wm_dictate_into_the_focused_window.html): dictation into the focused window (optional, needs tetron-stt)
- [HOWTO_tetron-wm_cast_the_desktop_to_a_chromecast](https://tetronos.github.io/tetron-wm/HOWTO_tetron-wm_cast_the_desktop_to_a_chromecast.html): casting the desktop to a Chromecast (optional, needs casttui), and sharing it in a video call with tetron-ladybird
- [DEPENDENCIES_tetron-wm_recommended_installs](https://tetronos.github.io/tetron-wm/DEPENDENCIES_tetron-wm_recommended_installs.html): optional programs per feature
- [SETUP_tetron-wm_bare_console_vtium_kmscon](https://tetronos.github.io/tetron-wm/SETUP_tetron-wm_bare_console_vtium_kmscon.html): the bare console setup
- [CHANGELOG.md](CHANGELOG.md): what changed in each release

## License

tetron-wm is free for noncommercial use: at home, and in schools, charities, public research and government. Its source is not published. Commercial use needs a separate license; write to erikallankincaid@gmail.com. The terms are in [LICENSE](LICENSE), [LICENSE-ADDITIONAL-PERMISSION.md](LICENSE-ADDITIONAL-PERMISSION.md) (you may pass on unmodified packages free of charge) and [NOTICE.md](NOTICE.md).

Versions up to 0.15.59 stay under the MIT license, and so do the installers, helper scripts and themes in this repository.
