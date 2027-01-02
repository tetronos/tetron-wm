# Changelog

All notable changes to tetron-wm are recorded here. The project uses
[semantic versioning](https://semver.org); while pre-1.0, minor versions may
carry user-visible feature work and the occasional breaking config change.

## [Unreleased]

## [0.17.1] — 2027-01-01

### Added
- tetron-wm-desktop brings the tetron suite's terminal apps: tetron-tui, tetron-bmctui, tetron-amttui, tetron-netboot and tetron-stt.

### Changed
- The built-in app list is the one of tetron-appstore 0.17.0: dfdu in essentials, tui-firewall and Caligula in recommended, syncthingtui and EtchTUI new.

### Fixed
- Apps installed with Go, cargo or Homebrew are found and start, also when the login profile does not have their folders.
- The suite installer, when it runs without tetron-appstore, also installs apps whose release is a `.tar.xz` or a plain program, such as dfdu and Caligula.

## [0.17.0] — 2027-01-01

### Changed
- Follows tetron 0.17: the mesh client speaks its protocol version.

### Security
- Updated libraries, which clears 5 published advisories, among them a stack overflow when reading deeply nested JSON.

## [0.16.3] — 2026-12-31

### Added
- **SSH Access** in Settings: choose which networks may log in to this machine over ssh. tetron, the LAN, Tailscale, ZeroTier and the networks of virtual machines and containers are found and offered to tick, and you can type an IP range. Everybody else is refused by the ssh server before the login, and by tetron-wm. The default is anyone, as before.
- A mistake does not lock you out: a list without your own address is refused, and a change goes back by itself after 10 minutes, or at a reboot, unless you log in again and press Keep. It needs Linux with systemd and OpenSSH, and `sudo`. NixOS is not supported yet. How to use it: `docs/HOWTO_tetron-wm_limit_ssh_logins_to_chosen_networks.md`.
- `tetron-wm ssh-access status`, `keep`, `revert`, `off` and `script`: the same from a shell. `script` prints everything that runs as root.
- `apt remove tetron-wm` keeps the ssh rule, so that ssh does not open by surprise; `apt purge` removes it.

### Fixed
- `tetron-wm kill` and `tetron-wm reload` now also work at the moment the last terminals leave a shared desktop. Before, the session could keep running.

## [0.16.2] — 2026-12-30

### Changed
- Resizing the terminal no longer sends the picture wallpaper again at every step (kitty, Ghostty, VTium). It stays in the terminal, cropped to the new shape, and is sent once more, sharper, only after the terminal has grown a lot. Over SSH this was megabytes per step.
- The same for shared desktops: a terminal that watches (`attach -r`, `attach -c`) keeps the picture when the host or the watcher resizes, and all terminals keep it when control moves. Before, each got about 2 MB again every time.
- Systems in the launcher connects with `ssh -C`: compressed, text and colours need much less data. The how-to and `--help` show it for your own ssh commands.

### Fixed
- `tetron-wm attach -c` right after another terminal attached lets that terminal watch, as it should. Before, it could be detached when both came at almost the same moment.
- In black and white (Colors: mono) the desktop and the file type icons in Files are glyphs, no longer pictures in colour. `desktop_icons = "graphics"` brings the pictures back.

## [0.16.1] — 2026-12-27

### Fixed
- A `[[desktop_pins]]` icon now starts with everything its entry says (`args`, `root`, `cwd`, `requires_cwd`, `cli`, `warn`), as a `[[launcher]]` entry does. Before, a double click used only `command`: "Install TetronOS" on the TetronOS live desktop started without root and closed at once.
- Desktop icon names longer than 14 characters show on two lines instead of being cut off ("Install TetronOS" was shown as "Install Tetron"). Names too long for two lines end in "…".

## [0.16.0] — 2026-12-27

### Added
- The launcher and the Store list tetron-amttui (Intel AMT machines) and tetron-netboot (small boot ISOs).

### Changed
- The version follows tetron core 0.16.
- **License: tetron-wm is now free for noncommercial use only, and its source is no longer published.** The license is PolyForm Strict 1.0.0, with the added permission to pass on unmodified packages free of charge. Companies need a separate license: write to erikallankincaid@gmail.com. Versions up to 0.15.59 stay under the MIT license. See `NOTICE.md`.
- `THIRD-PARTY-LICENSES.md` lists every crate in the binary with its own license text.

### Removed
- The `dev` update channel (`update_branch`) and the fallback that built from source. Settings > Updates installs the latest release. An `update_branch` line left in `config.toml` does nothing.

## [0.15.59] — 2026-12-26

### Fixed
- A reload (also after an update) no longer ends the terminal with `Broken pipe` when a key or the mouse is used at that moment. The apps were never affected.

## [0.15.58] — 2026-12-26

### Added
- `tetron-wm attach -c` (`--control`) takes control while the other terminal stays, watches, and can take it back with `t`. This is what `attach -d` did in 0.15.57.

### Changed
- `tetron-wm attach -d` (`--detach`) detaches the other terminal again, as in tmux and before 0.15.57, and everybody who watches too, so that no terminal left open elsewhere keeps showing the desktop. Each one prints who took over.
- `--help` lists the long names of the `attach` options.

## [0.15.57] — 2026-12-25

### Added
- Watch the desktop of a running session from another terminal, also over ssh: `tetron-wm attach -r [--as NAME]`. A guest sees everything and can change nothing. On a terminal of another size the view follows the pointer and the typing, and moves with the arrow keys, the wheel or by dragging; `q` leaves. Every terminal shows the best pictures it can: real ones with Kitty graphics, else colour blocks. The host sees a red `WATCHING` marker in the menubar; a click on it, or leader `u`, removes guests. At most 8 guests. When the connection of the host drops, they keep the desktop for 60 seconds.
- `tetron-wm ls` shows how many guests watch a session, in a new last column.
- `docs/HOWTO_tetron-wm_share_the_desktop_with_another_user.md`: how to share, and an ssh key that can only watch.

### Changed
- `tetron-wm attach -d` no longer ends the other terminal: it stays connected, watches, shows who has control, and takes it back with `t` or a click. When the terminal in control detaches, control returns to the one that had it last. Windows are laid out for the new terminal, and floating ones return to their place when the old size is back. `--as NAME` also works here. A terminal opened before this update is still detached.

### Fixed
- A terminal opened with `tetron-wm attach` comes back after a reload (also after an update) instead of ending with "no daemon running".
- A click on an open title bar or menubar menu no longer goes to the app below when that app uses the mouse.
- A terminal that reads slowly or not at all (a bad ssh connection) no longer stops the whole session. Apps, input from the control socket and the menubar go on, and the terminal skips to the newest screen when it catches up.

## [0.15.56] — 2026-12-25

### Added
- Desktop notifications. Messages show as cards at the top right for a few seconds and stay in a list, which opens with leader `b`, from the Info menu or with a click on the `!` in the menubar. A click goes to the window the message came from, the `x` dismisses it. They come from `tetron-wm notify [-u LEVEL] [-t SECONDS] TITLE [BODY]`, from `notify-send` and other programs over D-Bus (`org.freedesktop.Notifications`), from apps in background windows that print OSC 9, OSC 777 or OSC 99, and from the AI agent's desktop tools. A terminal bell still only adds a dot and a row in the list.
- `notify_popups`, `notify_secs` and `notify_dbus` (Settings > Notifications). Inside a graphical desktop tetron-wm leaves D-Bus notifications to that desktop unless `notify_dbus = "on"`.

### Changed
- The app server protocol is now 8. Apps started before the update keep running, but their own OSC notifications show only after the app server restarts (Settings > Updates).

## [0.15.55] — 2026-12-20

### Added
- `tetron-wm share` prints the desktop as JSON lines, cells and pictures (wallpaper, desktop icons, images in windows), for a program on this computer. tetron-ladybird uses it to share the tetron-wm desktop in a video call ("Present now" in Google Meet), also on a console without X11. It needs neither casttui nor the network, and runs beside a Chromecast cast. A red `SHARE` in the menubar shows it; a click stops it (and a cast, if one runs).

## [0.15.54] — 2026-12-19

### Fixed
- Linux: on machines with Wi-Fi the kernel no longer warns at the start that tetron-wm "uses wireless extensions which will stop working for Wi-Fi 7 hardware", which VTium showed over the desktop. The signal bars follow NetworkManager, up to a minute late when only the signal changes.

## [0.15.53] — 2026-12-17

### Fixed
- macOS: named sessions work with names up to the allowed 32 characters. With more than about 13, depending on the user name, `tetron-wm ps` did not answer, and a longer name could not start or be attached. A session of 14 to 17 characters started by an older version has to be stopped with that version.
- macOS: `tetron-wm type` run in the focused window, or by a program started there, puts its text on the clipboard as on Linux; it was typed into the window itself.
- macOS: the dictation key reaches a running tetron-stt window.

## [0.15.52] — 2026-12-17

### Added
- `week_start` (`auto`, `sunday`, `monday`; Settings > Display > Calendar week starts) sets the first day of the week in the menubar calendar.
- Apps that only work as root (iftop, nethogs, powertop, cfdisk, termshark and 15 more) start with sudo, or doas, which asks for the password in the window; before, the window closed at once. An error stays on the screen until Enter. `root = true` or `false` on a `[[launcher]]` or `[[desktop_pins]]` entry sets it for your own.
- `launcher_cli` (`search`, `menu`, `hide`; Settings > Launcher > CLI tools) sets where installed command-line tools are listed.

### Changed
- Installed command-line tools (`jq`, `unzip`) are no longer in the launcher menu, only the apps that open a screen. Type a name in the search to find them. Your own `[[launcher]]` entries always show.
- The menubar calendar starts the week on the system's first day (Sunday in the US, Monday in most of Europe) instead of always Monday. It is read from `LC_TIME` on Linux and the region settings on macOS.
- The suite installer's first question is now "How will you use tetron-wm on this machine?". Its first choice says that it covers a desktop window and SSH to a machine with no display, and it is the default over SSH. The profile is called `terminal`; `--profile gui` still works.
- A re-run of the suite installer keeps a console on the VT it is on; it no longer moves one from tty1 or tty2 to tty3. To move it, run the script with `--uninstall`, then again without it.

### Fixed
- The launcher lists an app only when its own command is installed, not when some program has the app's name.
- Catalog from tetron-appstore 0.15.9: a same-named system program (mailcap's `edit`, mtools' `mcat`, SoX's `play`, nmap's `nping`) is no longer listed as the app, moc starts `mocp`, mosh, catt and fbi count as command-line tools, tig asks for a folder, and helm (a timer, taken for Kubernetes Helm) is removed.
- Setting up vtium with `--vt 1` now turns off the plain login there on a machine without kmscon.

## [0.15.51] — 2026-12-15

### Added
- Settings > App Collections has a collection manager chosen by what the machine has: tetron-appstore (apt, dnf, pacman, brew) as before, or `tetron-nixos-upgrade` on an installed tetron-nixos machine, where Apply rebuilds the system in a window and the confirmation shows a download estimate from a dry build (WMNIX-009). A failed rebuild leaves the system unchanged. The row says why when no manager is found.

## [0.15.50] — 2026-12-12

### Added
- `drag_fps` (default `0` = no cap): the most frames a second drawn while a window is moved or resized, to save CPU on slow machines. Also in Settings > Windows ("Drag frame limit").

## [0.15.49] — 2026-12-12

### Fixed
- Idle cost, measured on an Atom N450 netbook (one run each, 120 s, /proc counters). The daemon went from about 22 to about 7 wakeups a second, the client from 62 to 4, the app server from 17 to 2; detached, the daemon wakes 3 times a second.
- `nmcli` ran twice every 10 s. The WiFi state is now read when the kernel's link state changes, after a WiFi action, or once a minute; the saved networks only while the Network popover is open (on first opening, the list appears a moment after the popover).
- Waiting for a helper program no longer asks every 20 ms whether it has exited.
- The battery is read every 10 s and the backlight every 5 s instead of every second (a change made with hardware keys shows within that time).
- The render loop ticks every second once nothing has changed for ten seconds; input, window output and new readings end the wait at once.
- The client waits 250 ms for input instead of 16 ms; input ends the wait at once.
- The app server waits 1 s for output instead of 100 ms, and 250 ms for a client instead of 50 ms.
- The CPU figure is no longer computed over a few milliseconds when an event starts a poll early (since 0.15.48 it could show a wrong value for a second).

## [0.15.48] — 2026-12-12

### Fixed
- The daemon no longer wakes 10 times a second in each of three poller threads while nothing happens. The poller threads slept in 100 ms steps to notice an attach or a kick; they now wait on a condition that an attach, a kick and a volume action signal, with a 1 s cap. On an Atom N450 netbook the daemon went from about 58 to about 22 wakeups a second and from 2.2% to 1.7% of a core at idle (thread wakeups from /proc, 60 s, one run; the rest are the once-a-second clock and CPU read).
- The volume (`wpctl get-volume`, which loads the whole PipeWire client library and takes about a quarter of a second of CPU on that netbook) was read every 3 s. It is now read every 15 s, and every 3 s for 30 s after a volume or mute action, an attach or a part becoming visible. A volume changed outside tetron-wm shows within 15 s.

## [0.15.47] — 2026-12-12

### Fixed
- The startup warning `catalog: could not stamp the update check (No such file or directory)` is gone: the tetron-catalog library (tetron-appstore v0.15.7) creates its data directory before writing the check stamp.

### Changed
- The daemon uses about 4 MB less memory: the catalog library checks the catalog without building a JSON tree of it twice (Kitty-graphics terminal with 400 photos: 15.0 to 11.5 MB idle and 22.2 to 18.7 MB with a picture open; 896 MB VM, 21.9 to 17.9 MB idle; one run each).

## [0.15.46] — 2026-12-12

Memory and idle-work reductions found by measuring the daemon on small machines (1 GB virtual machines, an Atom netbook), plus a few startup and capability fixes. Peak memory of the daemon with a 400-photo folder in a Kitty-graphics terminal: 52 MB idle, 61 MB in Files and 81 MB with a picture open before, 15 MB, 15 MB and 22 MB after.

### Added
- `/etc/tetron-wm/config.toml` (or `$TETRON_WM_SYSTEM_CONFIG`): system-wide defaults under the user's own file. A key the user sets replaces the system key, tables merge, arrays are replaced whole, a broken system file is ignored, and saving from Settings never copies system values into the user's file.
- `scrollback_total_mb` (megabytes, default `0` = no cap): a memory cap for the scrollback of all windows together. When it is over, the least recently active windows lose their oldest lines first, down to 1000 lines each. `scrollback` stays the per-window bound, in lines.
- `wallpaper_max_px` (pixels, default 1920, 320 to 7680): width cap of the picture wallpaper on Kitty-graphics terminals; the finished picture is cached under `$XDG_CACHE_HOME/tetron-wm/wallpaper`.
- `catalog_auto_update` (default `true`): `false` stops the daemon's own once-a-day catalog check, for machines that should make no network access of their own.
- `settings_hidden` (array of page names, default empty): Settings pages to leave out of the sidebar. Sound is also left out by itself on a machine with no sound card and no `wpctl`.
- CI runs `cargo test` on every pull request and on main.

### Changed
- Freed memory is returned to the system (malloc thresholds and a trim after bursts); the image viewer, Files thumbnails (Icon view, visible rows only, 256 kept) and file-type role icons (only for a graphics client) free what they stored.
- The default route and its address are read in process, not by forking `ip`; the calendar (`khal`) is read only while the calendar popover is open and `khal` is installed; only CPU and memory are read from the system at start. An idle daemon makes 2 process starts a minute instead of 27.
- `nmcli` and `bluetoothctl` are looked up again while missing, so installing NetworkManager or BlueZ later is noticed without a restart.
- The launcher list is built when the launcher opens, not at session start.
- A missing `chafa` is one INFO line, not a WARN.
- Config documentation gives the unit of the scrollback keys (lines, megabytes).

## [0.15.45] — 2026-12-10

### Fixed
- `apt upgrade` from 0.15.43: `tetron-wm` and `tetron-wm-fullscreen` declare Breaks and Replaces of the older `tetron-wm-desktop`, from which they took the systemd units, so dpkg no longer stops with "trying to overwrite".
- `tetron-wm-desktop` and `tetron-wm-fullscreen` are built again (0.15.44's release built neither: a metapackage with no files needs `files = []`).

### Changed
- Releases are drafts until every build job passed, then published in one step; each job uploads only after its builds and tests passed. A version with no tag releases whichever commit changed it.
- Pull requests that touch packaging build the release debs and test the upgrade from the published packages (WMDEB-012).

## [0.15.44] — 2026-12-10 (pre-release only, replaced by 0.15.45)

### Added
- Settings > Windows > Keep apps alive (apphost service): installs or removes the per-user apphost service, the same as `tetron-wm service install` / `uninstall` (launchd, systemd --user or a ~/.profile block). Shows "on for every user" and does nothing where a package or the system enabled the unit.

### Changed
- Settings > Appearance: the Install chafa row says chafa draws the picture wallpaper on kmscon and a VT; VTium, kitty and Ghostty show it without chafa.
- The `tetron-wm` deb ships `tetron-wm-apphost.service` (user unit, not enabled); `tetron-wm-desktop` no longer ships units.
- The full screen helper unit `tetron-wm-fullscreen@.service` is the new optional package `tetron-wm-fullscreen`, only a Suggests of `tetron-wm-desktop`.
- Settings > App Collections asks tetron-appstore (`tetron-appstore collection ... --json`) which collections are chosen and what they lack, and applies a change with it in a terminal window, so Settings, the Store and the command line give one answer. The dialog has a box per collection (tetron-wm tools, Essentials, Recommended, Extras); ticking one ticks the collections it advises, which can be unticked. Apply confirms first, listing what is installed and what removing an unticked collection takes: only what tetron-appstore installed for it, never a package another one needs. Without a tetron-appstore that has the command, the row offers to install it.
- Settings > About names the chosen collections.
- The desktop collection is now tetron-wm-tools, shown as "tetron-wm tools"; a state file or suite list with the old name is read as before.
- tetron-wm-desktop Depends tetron-appstore (it was a Recommends), so Settings > App Collections and the Store always have it. Its Recommends are the tetron-wm-tools collection's, less tetron-appstore.
- Collections stand alone: tetron-wm-essentials, -recommended and -extras no longer depend on each other or on tetron-wm-desktop. The installer moves the installed ones to a new release and no longer adds a smaller one.
- Bluetooth popover `Open` row: `bluetui` first (was `bluetuith`), then `bluetoothctl`, then `blueutil --paired` (macOS). bluetui comes with the tetron-wm-tools collection.

### Fixed
- Settings > App Collections no longer freezes tetron-wm with an older tetron-appstore: it asks only `--version` first and uses the collection command from 0.15.5 on; every call runs with no input and stops after 20 seconds; an old copy in ~/.local/bin no longer hides a packaged one. The install row installs tetron-appstore with apt (after an update) where the tetronos apt source is set up. tetron-wm-desktop Recommends pulsemixer (tetron-wm-tools).

### Removed
- tetron-wm's own app presence checks and the "Remove set" row (apt remove plus autoremove of the size debs); tetron-appstore does both now.

## [0.15.43] — 2026-12-07

### Fixed
- Opening the launcher from the menubar button rescans installed apps, as the keyboard does, so an app installed during the session shows up.

## [0.15.42] — 2026-12-07

### Fixed
- Without `chafa` installed, the wallpaper warning is logged once, not on every resize.

### Changed
- `tetron-proto` follows tetron v0.15.12.

## [0.15.41] — 2026-12-07

### Fixed
- A titlebar lying over another window now takes the click: click then click-drag moves the window, and a double-click renames the window on top, not one hidden beneath. A focused mouse app no longer takes clicks meant for a window covering it.

## [0.15.40] — 2026-12-06

### Changed
- The launcher entry Web > Start Page is now **Web Browser**: it opens the best browser installed, tetron-ladybird else w3m. tetron-browser (deprecated, old Chromium) is no longer in its order. Catalog from tetron-appstore v0.15.4.

## [0.15.39] — 2026-12-05

### Changed
- The console moves to tty3, the same layout as TetronOS v0.15.15. Ctrl+Alt+F3 is the tetron console: vtium (or kmscon), a login prompt, then tetron-wm. Ctrl+Alt+F4 and F5 give more users their own login and tetron-wm at the same time (vtium). Ctrl+Alt+F1 stays a plain login, the rescue console when tetron-wm or the console will not start. tty3 collides with no display manager: lightdm uses tty7, gdm and sddm put their login on tty1 and gdm's first session on tty2. At boot the screen shows tty3 unless a desktop login is enabled; then that shows, and tty3 is one key away. This replaces the 0.15.37 rule that moved the console to tty2 next to any display manager.
- **Moving an existing install**: run the suite installer again (`curl -fsSL https://tetronos.github.io/tetron-wm/install.sh | bash`). A console that an earlier version set up on tty1 or tty2 moves to tty3, with its console program, autologin and autostart, and the script says so. The old console is disabled, not stopped: your running session goes on until the next boot. `--vt N` keeps a console where it is.
- Automatic login is never a default any more: `--appliance`, `--profile appliance` and `--all` set up the console and tetron-wm after the login, and only `--autologin` skips the password.
- The suite installer no longer offers the full screen video helper (tty9): vtium plays video at full resolution itself. `--fullscreen` still installs it, and a helper installed earlier keeps running.
- The autostart block in your shell profile starts tetron-wm under vtium or kmscon on any VT (F3, F4, F5), not only on one VT.
- A re-run never restarts the console unit: a running console keeps its sessions.
- The menubar "+" button is now a Show Desktop button. A click minimizes every window; a second click brings back exactly the windows it minimized, so windows you minimized yourself stay minimized. Opening, restoring or focusing any window in between starts over: the next click minimizes everything again. The glyph shows what a click does: `▼` hides the windows, `▲` brings them back. Leader `H` (`show_desktop` in `[keys]`), `tetron-wm show-desktop` and the assistant's `show_desktop` desktop tool do the same.

### Added
- Settings > Appearance > **Desktop icons** (`desktop_icons = auto | graphics | cells`): `cells` draws the desktop icons as text glyphs in your icon style also on a terminal that shows pictures (VTium, kitty, Ghostty). The row that turned the desktop files on and off is now **Desktop show files** (`desktop_enabled`).
- `tetron-wm console autologin on NAME | off | status` turns automatic login on the tetron console on or off (sudo). It writes `autologin.conf` drop-ins for vtium@tty3 and kmsconvt@tty3 from the units' own command lines, takes effect at the next login prompt and never ends a running session. The suite installer, the TetronOS installer and the later tetron-users app use it.
- `tetron-wm console boot desktop | console | status`: with a desktop installed, choose what shows at boot. `console` keeps the desktop installed but shows the tetron console; `desktop` turns the desktop login back on (and makes graphical.target the default when it was multi-user.target).
- `--help` has a CONSOLE section; the README, the install and bare console guides and the in-app assistant describe the layout.
- Right-click the Show Desktop button for a menu of actions on all windows: Window list (the leader `f` picker), Restore all, Minimize all, Tile all, Close all (one confirmation for all app windows) and New shell, which keeps the old "+" action one click away.

### Removed
- `install-tetron-wm-suite.sh --tty1` and `--no-tty1`. Use `--appliance` (the console and tetron-wm after the login on tty3; add `--autologin` for no password) and `--no-appliance`.

### Fixed
- The suite installer stopped at once under `set -e` when it read a value from a suite state file that did not exist yet, which `--uninstall` on a machine without one could hit.

## [0.15.37] — 2026-12-05

### Fixed
- The suite installer could hang a computer at the boot splash screen. From 0.15.29 its console step enabled vtium at boot without checking for a display manager; with lightdm, gdm or sddm enabled and a splash screen (the default on Debian, Ubuntu and Mint desktops), every normal boot hung and only recovery mode got in. vtium's unit waits for the splash screen to quit and makes the display manager wait for vtium, while the splash screen quits only when the display manager starts. The suite now refuses to enable vtium at boot next to a display manager while the installed vtium has that unit (the TetronOS vtium build 0.1.0~alpha.12-1tetronos2 no longer does), and install-vtium.sh updates such a vtium from apt and reports the hang in `--check`. Next to a display manager the console VT defaults to 2, because the display manager keeps VT 1. kmscon is not affected.
- Recovery for a machine that hangs this way: boot recovery mode (or use SSH) and run `install-tetron-wm-suite.sh --repair`, or remove the two links by hand: `sudo rm /etc/systemd/system/getty.target.wants/vtium@tty1.service /etc/systemd/system/autovt@tty1.service`.
- The full screen video helper the suite installed kept the tetron-wm path of its install, and failed (203/EXEC, restarting until systemd gave up) once a later install moved tetron-wm, for example from `/usr/bin` (the .deb) to `/usr/local/bin`. The suite now points it at the current binary after installing tetron-wm.

### Added
- `install-tetron-wm-suite.sh --repair`: fixes what earlier runs set up wrong and keeps your choices: vtium enabled at boot next to a display manager, and a full screen helper whose tetron-wm moved. It works over SSH and from recovery mode.

## [0.15.36] — 2026-12-02

### Changed
- tetron-proto, the client side of the tetron daemon protocol, follows tetron v0.15.10.
- README: from Windows, connect with PuTTY or a current Win32-OpenSSH; the ssh built into older Windows 10 (OpenSSH 7.7) sends no mouse input.

## [0.15.35] — 2026-12-02

### Changed
- Opening a video plays it in the window with mpv in Kitty graphics, real pixels, when the terminal has them (VTium, kitty, Ghostty); it was always drawn as characters (`mpv --vo=tct`), which looked pixelated. Other terminals still get characters. Open with lists both.
- New desktop and Files icons: pages with a folded corner and a type emblem, a folder for directories, a terminal window for programs, anti-aliased with a soft shadow. They are drawn at the terminal's real cell size, as a square that is no longer stretched across the icon box. Pictures still show their own thumbnail.

## [0.15.34] — 2026-12-01

### Changed
- tetron-ladybird is the first web browser: Start Page opens tetron-ladybird on its own start page (its bookmarks; it imports tetron-browser's once), and a web page's "Open with…" lists tetron-ladybird before tetron-browser. Without tetron-ladybird, Start Page opens tetron-browser's bookmarks page as before.
- tetron-wm-desktop recommends tetron-ladybird instead of tetron-browser (the desktop collection of tetron-appstore 0.15.3). tetron-browser stays in the Store.

## [0.15.33] — 2026-11-30

### Fixed
- Selecting text in a terminal window (Shell) and pasting it with the middle button no longer adds line breaks where a long line was wrapped on screen: wrapped rows are joined as the one line they are. The app host marks wrapped rows in the grid (a bit an older frontend ignores).

## [0.15.32] — 2026-11-30

### Added
- `TETRON_WM_IMAGE_STATS=1` logs per-second counts, sizes and times of the image steps (app decode, daemon store or load, client transmit, place, delete, free) to the debug log.

### Changed
- Windows report the terminal's real cell size in pixels to their apps (app host protocol v7), so apps such as tetron-ladybird draw pictures at the size they are shown and VTium no longer scales them. At VTium's Large text size pictures were scaled up and looked broken. An app host from an older version keeps 8 x 16 until it restarts.
- A picture replaced at the same spot (a video frame) is placed before the old one is removed, so the text cells under it no longer flash between frames.
- A picture's data is freed in the terminal as soon as no window shows it, so video no longer fills VTium's image memory with old frames (VTium then dropped pictures still on screen).
- An app's picture that fits the screen is kept as it is instead of being decoded and encoded again for every video frame; the size bound uses the real cell size.

### Fixed
- mpv with `--vo=kitty` in a window (tetron-ladybird's Play in video player) shows its picture: mpv ends each picture's data with a NUL byte, and every frame was dropped.

## [0.15.31] — 2026-11-30

### Fixed
- Pictures an app sends again under the same image id (tetron-ladybird: a page that finished loading, video, animation) now update in the window; only the first version was ever shown, often a blank placeholder.
- Small images from apps and the desktop are no longer scaled up to the screen size before they go to the terminal. A 24 px icon took megabytes of the terminal's image memory, and VTium then dropped other pictures, such as a page's logo.

## [0.15.30] — 2026-11-30

### Fixed
- Kitty images from apps sent in several chunks with the image id only on the first chunk (as kitty's spec allows, and as tetron-ladybird sends them) now show: the chunks joined image 0, so photos and video in tetron-ladybird never appeared.
- An image of the wrong size no longer stops a window's output (the PNG encoder panicked and the pane stopped reading); the image is dropped.
- Images an app places inside a synchronized update (`?2026h`) show at their cells instead of where the previous update left the cursor.

## [0.15.29] — 2026-11-30

### Added
- `install-vtium.sh`: installs the VTium console (Debian 13+ and Ubuntu 24.04+ amd64 from the tetronos apt repo or the TetronOS release .deb, SHA256 checked; Arch from the AUR) and configures it as TetronOS does: DejaVu Sans Mono 14 at 72 DPI (the kmscon grid), agetty login, `allow-window-ops` for Console text size, DejaVu in batch.conf, kmscon as the fallback when vtium fails. A vtium.conf you wrote is kept. `--supported` and `--check` change nothing. Like install-kmscon.sh it changes no login or VT.
- `install-tetron-wm-suite.sh`: `--console-program vtium|kmscon|auto` and `--vtium`; by default the console is vtium where install-vtium.sh supports the system, else kmscon (`--kmscon` keeps kmscon). The console step sets up `vtium@ttyN` (with autologin), autostart recognises vtium, `--uninstall` gives the VT back to getty.

### Changed
- Settings > Display > Console text size has a list icon like Theme: click it or press Enter to pick a size from the list; the arrows and the name still cycle.
- Settings: "Launcher label" moved from Appearance to Launcher, after Power menu (the config key `launcher_label` is unchanged).

### Fixed
- `tetron-wm reload` no longer leaves the old daemon behind as a `<defunct>` process: the client waits on each daemon it starts.

## [0.15.28] — 2026-11-30

### Added
- Settings > Display > Console text size (config `console_text_size`): Default (the size in /etc/vtium/vtium.conf, as kmscon on TetronOS), Small, Medium, Large, Extra large, following the screen's resolution. Applies live on the VTium console (tetron-wm asks VTium for the grid; needs `allow-window-ops`, on in tetronos-console 0.15.0-4); elsewhere the row notes it is VTium only.

## [0.15.27] — 2026-11-29

### Added
- Volume popover without sound (no `wpctl`, as on a TetronOS Server): it reads "No sound installed" and offers "Install sound support", which opens the Store on tetronos-sound (PipeWire and the sound card firmware). The volume control turns on by itself once sound is installed; tetron-wm looks for `wpctl` again while it is missing.

### Changed
- Settings > Appearance > Icon label scrim is off by default: desktop icon labels sit directly on the wallpaper picture. Turn it on there, or set `desktop_scrim = "on"` (or a color) in the config.

### Fixed
- Touchpad tap then tap-and-hold now drags a window. The second press came within the double-click time and was handled only as a double click, so no move started. A double click on the title text still renames the window, on release, and only when the window did not move.

## [0.15.26] — 2026-11-29

### Added
- Picture wallpaper on VTium, kitty and Ghostty: the image is scaled once to the screen and placed under the cell backgrounds with Kitty graphics, so windows, bars and menus cover it. `wallpaper_mode = auto | graphics | cells` in the config (`TETRON_WM_IMAGE_LAYERS` overrides); chafa cells stay the fallback on other terminals.
- VTium (`TERM_PROGRAM=vtium`, `TERM=xterm-vtium`) is detected as a terminal with Kitty graphics, pixel mouse and truecolor.
- Pictures in app windows: Kitty graphics and sixel output of apps (chafa, img2sixel and others) shows inside the window, cropped to it, and on the normal screen scrolls with the text. DA1 reports sixel; the PTY reports 8x16 pixel cells; at most 64 pictures per app.
- "Open with…" for a web page lists tetron-ladybird (the terminal browser on the Ladybird engine) when it is installed, after tetron-browser and before the text browsers. The Assistant's briefing counts it among the suite commands on the machine.
- Settings > Appearance: when chafa (the image wallpaper renderer) is missing, an **Install chafa** row (Enter or click) opens a window that installs it with apt; on Nix, Fedora, Arch or openSUSE it shows the line to run. Once chafa is there the desktop draws its image wallpaper and the row and the "chafa is not installed" note go away, without a reload.
- Files: a **Network** section in the left pane, below Drives, lists the saved systems. A click browses the system over ssh in the current tab (the path shows `name:/path`); a place (Home, a drive) brings the tab back to this machine. Remote access > Remote files > Files on name now opens the Files window on that system (the tab already on it, else a new tab) instead of a separate window.
- Files: right-click a system for **Mount (sshfs) and open**: it is mounted under `~/Network/<name>` (key auth, reconnect, keepalive), becomes a local folder, and local apps open its files. A mounted system opens its mount folder on click; its menu has Open, Browse over ssh, Unmount (a stale mount is detached lazily) and Copy path. Needs sshfs (a tetron-wm Suggests, a tetron-wm-desktop Recommends).

### Fixed
- Dragging a window with a picture past the bottom of the screen no longer scrolls the whole screen and leaves stale frames: every picture keeps the terminal cursor in place (Kitty `C=1`) and pictures are cropped at the screen edge.
- Pictures from chafa 1.14.0 decode (its padded base64 chunks), and text after a sixel lands below it.
- Files: remote file operations (listing, new folder, rename, Trash, paste) run on a worker thread; an offline or slow system no longer freezes the desktop (up to 8 s per click before). The Columns view no longer runs ssh on every frame for a remote folder.
- Files: a remote folder no longer previews or thumbnails a local file of the same path, and Get Info shows the remote entry instead of a local lookup; opening a remote file says to mount the system rather than handing a path that does not exist here to a local app.
- Files: a remote backend now reports itself as remote through the boxed backend (`is_local` was not forwarded), so menus offer the remote set of actions.

## [0.15.25] — 2026-11-24

### Added
- Files: a **Drives** section in the left pane lists USB sticks, SD cards and internal drives (not mounted ones dimmed, the system's own partitions hidden), updated within a second when a drive is plugged in or removed. Nothing mounts by itself: a click (or Enter) on a drive that is not mounted offers Mount and open, Mount, Eject, Properties; a mounted drive opens. Right-click: Open, Unmount, Eject (unmount, then power off: safe to unplug), Copy path, Properties. An encrypted (LUKS) drive asks for its passphrase. A drive in use names the programs holding it. Uses udisks2 (`udisksctl`), no sudo on TetronOS (tetronos-storage).
- **`tetron-wm drives [mount|unmount|eject|unlock DEV]`**: the same list and actions from the shell.
- The drive code is its own library crate, `crates/tetron-drives` (lsblk and udisksctl, no new dependencies), so it moves with Files when Files becomes its own app.

### Changed
- Launcher: **Files** is a top-level entry right under Shell (one click opens the file manager).
- Files: **Tab** moves keyboard focus between the left pane (places, drives) and the listing; the next Files tab is now **Ctrl+PageDown** (was Tab).

## [0.15.24] — 2026-11-24

### Added
- **`tetron-wm type [--enter] [text]`** (text or stdin): pastes into the focused app the way dictation commits are, clipboard untouched. When the focused app is the caller itself (a dictation TUI with focus), the text goes to the clipboard instead. tetron-stt's TUI uses it to type into other windows with no X11.
- **The tetron-stt TUI is the dictation engine** (when no `dictation_command` is set). A click on the tray mic or the dictation key toggles the running TUI, or opens it listening in the background so the focus stays in the window the text goes to. Right-click on the tray mic: Show tetron-stt, Start / stop listening, Switch mode, Dictation settings. The TUI reports its state with `tetron-wm dictation-state`; a closed or crashed TUI no longer leaves the mic showing. A custom `dictation_command` provider runs in the client as before.

## [0.15.23] — 2026-11-23

### Added
- **Runs from a Nix store (NixOS, a Nix profile, home-manager).** Settings > About says "nix"; Update never writes the read-only store and says the system or profile upgrades tetron-wm instead; the Apps dialog stays closed, as Nix owns the apps (WMNIX-001, WMNIX-002, WMNIX-004).
- **`TETRON_WM_EXE`**: the tetron-wm path written into files used later. Without it, a Nix install writes its profile link (`/run/current-system/sw/bin/tetron-wm` and the like), never the versioned store path, which an upgrade and garbage collection remove (WMNIX-003).

### Fixed
- **Launcher > Remote Access** finds `tetronos-ssh-temp` on PATH instead of only at `/usr/bin` (WMNIX-004).
- **Console fonts and font fallbacks** come from the XDG data directories (plus kbd's `.psfu` fonts); the apphost unit installed for every user is also found in `/etc/systemd/user` and the XDG data dirs; the low-space warning knows the NixOS live ISO (WMNIX-005 to WMNIX-007).
- **No new fixed /usr paths**: reconcile fails on one outside an allowlist (CON-WD10, WMNIX-008); PATH searches share one module (`src/paths.rs`).

## [0.15.22] — 2026-11-23

### Fixed
- **tetron-proto pinned to the tetron core release.** The mesh status client was built against an unpinned git dependency that the lock had frozen at tetron-proto 0.14.0; it now names the tag `v0.15.5`, and `tetron-catalog` names tetron-appstore `v0.15.2` (WMDEP-001). The wire types the tray reads did not change between the two, so 0.15.21 kept working; the pin stops the drift.

### Added
- **`mesh` cargo feature**, on by default. `cargo build --no-default-features` builds tetron-wm with no tetron core dependency: the tray hides the tetron segment as when the daemon is not running (WMDEP-004).
- `contrib/bump-proto.sh` and the `Bump tetron-proto` workflow: a tetron core release opens a pull request here that moves the tag, with the build and test result; on the same minor with every check passed it merges itself (WMDEP-002, WMDEP-003). Reconcile CON-WD09 fails on an untagged tetronos git dependency or a tetron-proto tag of another minor.

## [0.15.21] — 2026-11-22

### Added
- **Files: dot files button.** The Files toolbar has a `[.:on]` / `[.:off]` button left of the view toggle that shows or hides dot files (the `.` key did this already, with nothing on screen to say so). Each tab remembers its own setting.

## [0.15.20] — 2026-11-18

### Changed
- tetron-catalog 0.15.10 (tetron-appstore 0.15.2): apps marked for TetronOS only (the tetronos-firmware and tetronos-desktop metapackages of the Store's new TetronOS category) are not offered on other systems, and the catalog's new optional fields (`also_in`, `only_on`, `check = "deb:NAME"`) are read.

## [0.15.19] — 2026-11-17

### Changed
- **The app collections are tetron-appstore's.** Desktop, essentials, recommended and extras, the suite installer's app list and the tetron-wm-essentials, -recommended and -extras packages now come from tetron-appstore's catalog releases, so a change to an app or a collection needs no tetron-wm release. tetron-wm builds only tetron-wm and tetron-wm-desktop, whose Recommends must equal the catalog's desktop collection (reconcile CON-WD05 and a test). Removed: `lists/tetron.toml`, `scripts/gen_suite_lists.py`, `scripts/rebuild-app-sets.sh`, `assets/suite-apps.txt`, `packaging/{essentials,recommended,extras}.toml` and CON-WD07.
- **The catalog updates once a day.** The daemon runs the crate's update at start when the last check is a day old (the same sources, checks and last good copy as the Store). Settings > App Collections shows the catalog release in use, and a note to update when a newer catalog format was found. Each collection's line in the Apps dialog is its description from the catalog.
- **Suite installer: the app list comes from tetron-appstore** (its published catalog, then the list for this core minor, then `tetron-wm suite-apps` of an installed tetron-wm, then tetron-appstore's main branch). On Debian and Ubuntu, the size packages the tetron-wm release does not carry come from the tetronos apt repo by name.

### Added
- **`tetron-wm suite-apps`** prints the suite installer's app list of the catalog in use.

## [0.15.18] — 2026-11-17

### Fixed
- **`power_menu = false` no longer blocks Quit.** Settings > Launcher > Power menu off refused Detach, Reload and Quit as well as Suspend, Reboot and Power off. It now refuses only the three computer power actions.

## [0.15.17] — 2026-11-16

### Changed
- **Settings sections regrouped; General is gone.** `Apps` is now **Launcher** (custom apps, Add app, and a new **Power menu** switch for `power_menu`: off removes Launcher > Power and refuses suspend, reboot and power off, for servers; applies at once). The config file rows from General (Open in editor, Create from example or Reset to defaults, Reload) and Log level are the new **Config Edit** section. The Apps collections dialog (Essentials, Recommended, Extras) is its own section, **App Collections**. Settings reopens on Config Edit after a config reload, create or reset.
- **Launcher: one Remote access submenu replaces the two Systems entries.** It holds **sshd allow remote access** (moved from Settings > General > Remote access; shows on or off; says "not installed" where `tetronos-ssh-temp` is missing), **Remote files** (the Files on <system> entries, the old Systems category) and **Configure Remote Systems** (the old Systems action that opens the systems popover).
- **Settings > About > Installed says "collection", not "size"** ("apt package, collection recommended").
- **Launcher: All.** A submenu after Shell and tetron-wm lists every app in one scrollable list (the mouse wheel scrolls it, and hovering a row does not shift the list), sorted by name.

## [0.15.16] — 2026-11-16

### Added
- **Settings > General > Remote access (ssh).** Where `tetronos-ssh-temp` is installed (tetronos-base-config), a row turns the temporary ssh password login on or off. A window runs `sudo tetronos-ssh-temp on` (it asks for a username and password) or `off`; the row shows whether it is on. The login lasts until reboot. Hidden when the helper is missing.

### Fixed
- **Settings: clicking away.** An open theme list or Apps dialog no longer swallows every click. A click on another section in the left list closes it (nothing is chosen, nothing is installed) and switches the section; a click on the panel outside the list only closes the list. A text box or the Apps add form closes on a click on the section list and switches in the same click.
- **Settings > General > Apps: you can see what will be installed.** The list of apps in the confirmation scrolls with the arrow keys, PageUp / PageDown and the mouse wheel, shows its position ("1-9 of 87"), and gets more room on a short window (the explanation shrinks to one line). **Install and Remove stay off until the last line of the list has been on screen** (Enter on Install pages down instead), so nothing is installed or removed that was never shown.
- The mouse wheel over the theme list moved it the wrong way; it follows the wheel now.

### Changed
- **Settings > Appearance > Theme:** the row reads `◂ name ▸ [≡]`. A click on the name or the right arrow goes to the next theme, the left arrow to the previous one, and the list icon opens the list.

## [0.15.15] — 2026-11-15

- AI Mode (`tetron-aimode`) is its own package, [tetronos/tetron-aimode](https://github.com/tetronos/tetron-aimode), not built into the tetron-wm deb: it needs a Gemini API key. It is a member of the recommended size (`tetron-wm-recommended` Recommends it, the suite installer fetches it from its own repository for the recommended size and up), and the Store recipe points to it. The launcher entry is unchanged: it appears once `tetron-aimode` is on PATH. Installing the new deb with the old tetron-wm is refused by a Conflicts, so apt upgrades tetron-wm first.

## [0.15.14] — 2026-11-15

- Launcher menu: names are no longer cut. A panel is as wide as its longest row including the `CLI` tag and the submenu marker (it left no room for them before, so the longest names, and every name next to a `CLI` tag, ended in an ellipsis), up to 48 cells (was 30).

- Settings > Cast and Settings > Dictation have an Install row (Enter or click) when casttui or tetron-stt is not installed. It runs the install in a window like the other Settings actions: apt when the package is available, else casttui with uv and the tetron-stt release binary in `~/.local/bin`.

## [0.15.13] — 2026-11-15

### Added
- **Settings → Dictation → Dictation** (and `dictation_enabled`) switches dictation off: the `MIC` tray segment disappears, a running provider is stopped so the microphone is released, text is no longer pasted, and the leader keys `d` and `D` say dictation is off.

## [0.15.12] — 2026-11-15

### Added
- Dictation, an optional addon that needs [tetron-stt](https://github.com/tetronos/tetron-stt). Leader `d` (or a click on `MIC` in the menubar) starts and stops listening, leader `D` switches between live segments and one final pass. The client starts `tetron-stt serve` (it owns the microphone), the live text shows on the bottom line, and the finished text is pasted into the focused window, with Enter when the sentence ends with the enter word (default "make it so"). **Settings → Dictation** and the new `dictation_command`, `dictation_mode`, `dictation_pause`, `dictation_enter_word`, `dictation_threads` keys set the options; **Download models** fetches about 0.9 GB only when asked. tetron-wm has no speech code. New leader keys `d` (`dictate`) and `D` (`dictate_mode`); the planned screen dump no longer holds `d`. Remote tetron-wm over a system switch is not supported yet. Provider protocol in docs/HOWTO_tetron-wm_dictate_into_the_focused_window.md.

## [0.15.11] — 2026-11-15

### Added
- Cast the desktop to a Chromecast, as an optional addon that needs [casttui](https://github.com/tetronos/casttui) 0.15.0 or newer. Leader `o`, the launcher item **Cast desktop** or `tetron-wm cast [--device NAME]` start it; `tetron-wm cast off`, leader `o` again or a click on the red `CAST` menubar marker stop it; `tetron-wm cast status` reports; `tetron-wm cast --url` prints a URL (a secret) to watch in a browser on the LAN. tetron-wm streams its composited cells as JSON lines (protocol v1, in docs/HOWTO_tetron-wm_cast_the_desktop_to_a_chromecast.md) to `casttui --cells`, which serves the page and controls the TV, so tetron-wm opens no port. Settings `cast_command` and `cast_fps` (and a **Settings → Cast** section for the device and rate); `cast_device` is shared with the right-click file cast. Without casttui the launcher item is hidden and the key shows a message. New leader key `o` (`cast`).

## [0.15.10] — 2026-11-14

### Changed
- The app catalog moved to tetron-appstore (https://github.com/tetronos/tetron-appstore): the `tetron-catalog` library (now a git dependency), the built-in catalog, the imported lists, our app corrections and the import, merge and recipe scripts. tetron-wm keeps its app sets (`lists/tetron.toml` holds only those, `scripts/gen_suite_lists.py` takes app details from the catalog it is built with). The published lists keep their format.

### Removed (breaking)
- tetron-wm's built-in Store. The Store is tetron-appstore only (https://github.com/tetronos/tetron-appstore, in the desktop set); when it is not installed, opening the Store opens a window that installs it with its install.sh. `store_app = ""` now means tetron-appstore. tetron-wm no longer downloads the catalog itself: the Store's Update list writes the shared copy, which tetron-wm re-reads when it changes. About 1,000 lines go (the Store window, its keys and menu, its control messages, the Update list fetch).

## [0.15.9] — 2026-11-14

### Changed (breaking)
- The Store is now tetron-appstore, the Store as its own program (https://github.com/tetronos/tetron-appstore): leader `S`, the launcher's Store, Settings and the tray open it in a window named "Store", focus it when it is open, and start it for one app when asked. The new config key `store_app` (default `tetron-appstore`) names the program; `store_app = ""`, or the program not being installed, opens tetron-wm's built-in Store as before.

### Fixed
- Apps in windows now get Alt+letter (ESC first, as xterm sends it), so their Alt shortcuts work; before, Alt was dropped and the plain letter arrived. PageUp, PageDown, Insert, Delete, Shift+Tab and F1 to F12 now reach apps (they sent nothing), and arrows or F-keys with Shift, Alt or Ctrl carry the modifier as xterm does.

### Changed
- The desktop set brings tetron-appstore, the Store as its own program: `tetron-wm-desktop` recommends it (from the tetronos apt repo), and the suite installer installs it, from its GitHub release into `~/.local/bin` where no package has it.
- The shared catalog crate reads each app's `sources` and names the lists it came from (`listed_by`: awesome-tuis, Terminal Trove, or tetron for our own additions), for tetron-appstore's "Listed by" line and `from:` search.
- For the standalone Store (tetron-appstore): tetron-wm writes the active theme's colours to `~/.local/state/tetron-wm/theme-colors.json` when they change, reloads the shared catalog within a second when another program's Update list replaced it (launcher and Store follow), and `Launch` messages take an optional `cwd_prompt` to ask for a working folder first, as the launcher does for coding agents.
- The catalog code (catalog, lookups, installed-app scan, install commands, toolchains) is a library crate of its own, `crates/tetron-catalog`, in a Cargo workspace, so tetron-wm and the coming standalone Store share one copy. No change for users. Tests now always use the built-in catalog, never one you downloaded with Update list.
- `scripts/match_brew.py` uses a Homebrew formula only when it points at the app's own GitHub repository, so a different program with the same name is never installed.

### Added
- The Store lists the terminaltrove.com tools too: 694 apps new to the catalog (463 TUIs, 231 command line tools marked CLI; 275 with distro package names from Repology), about 1,390 in all. They are unreviewed, like every Store entry without a checked recipe, and are `optional`. `scripts/import_terminaltrove.py` writes `lists/terminaltrove.json` from the terminaltrove-stars data.json (terminaltrove.com refuses scripted fetches); it keeps every tool that runs on Linux or macOS and is not archived, whatever its age.
- Install recipes for the new apps: 50 more from Homebrew's formula index and 256 by language (`scripts/match_lang_recipes.py`: `cargo install` for a crates.io crate, `pipx install` for a PyPI project, `go install` for a Go module, each only when it names the app's own repository). The Store offers Rust, Go or Python first when it is missing. 113 new apps still have no package and no recipe and get the best-effort install (76 of them link prebuilt binaries).
- An app with prebuilt binaries on GitHub (972 apps: its latest release has downloads, `scripts/match_releases.py` writes `lists/releases.json`) shows "Prebuilt: …/releases/latest" in the Store's details, and its install window names that page at the end, so a failed install can be finished by hand.
- Store app menu: right-click an app (its row or its details) or press `Alt+O`: Install or Launch, Open project page, Copy project link, Open releases page, Copy releases link. A click on the project link or the "Prebuilt" line offers Open and Copy for that link. Copy reaches your terminal's clipboard too (OSC 52); Open uses tetron-browser, w3m, lynx, links or elinks, the first one installed, and is left out when none is.
- The catalog merge matches apps between imported lists by their GitHub repository too, so one app listed under two names is one entry; the earlier list (awesome-tuis) wins, and our `lists/tetron.toml` entries are still matched only by name or command.

## [0.15.8] — 2026-11-13

### Added
- The ✦ Assistant runs any agent CLI. Agents are data: an app catalog entry with an `agent` table (the Store's Update list brings new ones without a release), or `[[assistant_agent]]` tables in `config.toml`, which also override a catalog agent field by field. The catalog knows opencode (default), Hermes, pi, Codex, Claude Code and Antigravity CLI (`agy`); pi and Antigravity CLI are new Store entries (recipes not yet checked in a VM).
- Settings > AI > Agent opens a pick list (installed agents, then the others, which open the Store, then Custom command…) with type-to-filter and scrolling, instead of cycling between opencode and hermes.
- The AI briefing (`AGENTS.md`) gains the tetron suite (shipped parts, what is installed here) and how to work on its code: clone into `assistant_code_dir` (default `~/code`), read the repository's own `AGENTS.md`, spec first, branch, test, install an own build with `install.sh` and reload. An agent that reads another file name gets it as a link to `AGENTS.md` (`context_files`).
- `tetron-wm mcp`: an MCP server over stdio with desktop tools (status, list windows, launch, tile, focus next, maximize, minimize, close, list and set themes, screenshot), forwarded to the running desktop through the control socket. It runs only while an agent runs it. Settings > AI > Desktop tools (MCP), `assistant_mcp`, default off: when on, the AI agent is told about it in the assistant folder only (opencode: `opencode.json`; Claude Code: `--mcp-config`; Codex: `-c mcp_servers...`), and turning it off removes those files. `tetron-wm ls` status now carries the window titles.
- Settings > AI > Working folder: where the agent starts. The code folder `~/code` (default, created when missing), ask each launch (the folder picker), the AI folder, or another folder (`assistant_cwd`). Outside the AI folder the agent gets the briefing through its own flags, from the catalog's `briefing` entry (opencode `OPENCODE_CONFIG`, Claude Code `--append-system-prompt-file`, pi `--append-system-prompt`), and nothing is written into the working folder. The Settings section and the window are named AI.
- Settings > Appearance > Theme: Enter opens the pick list of every theme (built-in, then theme files), with type-to-filter and scrolling; Left and Right still step.
- Files lists Code (`~/code`, or `assistant_code_dir`) in its sidebar after Home; `install.sh` and the suite installer create `~/code` when it is missing.

### Changed
- `assistant_command` holds an agent id; a value that is no id runs as a command line split on spaces. Saved values (`opencode`, `hermes`, a wrapper path) keep working.

### Fixed
- Launcher > Editors lists vim, Neovim and nano when installed. The launcher shows only catalogued apps and these three were not in the catalog (the suite installs them, and Files already used vim), so they never appeared; they are Store entries now too.

## [0.15.7] — 2026-11-13

### Added
- The bottom right corner of every window shows a resize grip, `◢` (`┘` with the ascii icon style, since the console fonts lack `◢`). Dragging the right edge, the grip included, resizes the window.
- Paste in the right-click menu: on the empty part of a file manager window or the desktop (Paste), and on a folder (Paste into folder). Copy and Cut are on the desktop's file menu too, and one clipboard serves the desktop and every file manager window on this machine. A name already there gets " copy", " copy 2"; a cut pasted into its own folder stays as it is; a folder is never pasted into itself. The file manager status line says what was copied or pasted.
- Empty Trash: right-click on empty space in the file manager or on the desktop, shown when the Trash holds something. A confirmation names how many items go and that it can not be undone; it deletes the Trash's files and their records.
- Right-click on the empty part of a file manager window opens a menu (Paste, New Folder, Open terminal here, Empty Trash); before, nothing happened.
- The clock popover (the calendar) has an `Open calcurse` row, or `Get calcurse (Store)` when calcurse is missing. `[tray_tools] calendar` picks another app; an empty list removes the row.
- Choose how tetron-wm is installed: the apt package or a binary, including your own build. `install.sh` takes `TETRON_WM_METHOD=deb|binary` and `TETRON_WM_FROM_CLONE=DIR`; the suite installer takes `--method` and `--from-clone` and asks on Debian and Ubuntu (`--convert` now means `--method deb`). The tetronos installer passes them on: `curl -fsSL https://tetronos.github.io/install.sh | bash -s -- tetron-wm --from-clone ~/code/tetron-wm`.
- The deb method adds the tetronos apt repository by installing `tetronos-apt-source`, after checking the archive key against the SHA256 pinned in `install.sh`, so `apt upgrade` updates tetron-wm from then on. Existing package installs get it with their next update. `TETRON_WM_NO_APT_REPO=1` skips it.
- An own build or a release binary on a machine with the package keeps the package installed and sets its binary aside with `dpkg-divert` (`/usr/bin/tetron-wm.packaged`), so the size packages, `tetronos-desktop` on TetronOS, the systemd units and the autostart keep working and run it. `TETRON_WM_METHOD=deb` puts the packaged binary back. Settings > About shows "own build (package diverted)", Settings > Updates installs nothing there and shows how to rebuild or go back, and `install.sh` without a method leaves the own build alone (exit 4). `--uninstall --purge` removes the own build and the diversion before the packages.

### Changed
- `scripts/rebuild-app-sets.sh` regenerates everything made from the app sets in `lists/tetron.toml` (the suite installer's list, the size debs' Recommends, the catalog) and checks it, in one command; its header shows how to add an app to a set.
- Settings > Appearance starts with Theme. Window shadows left the Settings page (they stay off by default; `window_shadows = true` in the config file still turns them on).
- A binary now replaces an existing copy where it is (before, a copy outside `/usr/local/bin` was left and a second one written there), and every new binary is copied beside the old one and renamed over it, so a running tetron-wm is never written into.
- The suite installer records `method` as `deb`, `binary` or `own` in `suite-state` (`raw` before).

### Fixed
- The suite installer and Settings > General > Apps install fastfetch, glow, xh and lazygit where the distribution has no package for them (Ubuntu 24.04): from their GitHub release, checked against the SHA256 digest GitHub lists, as a .deb on Debian and Ubuntu or into `~/.local/bin`. Then brew, when installed. Apps still missing are named in one line instead of a "skipping" line each.
- One package that failed to configure (console-setup asked a question no one could answer) made the installer report the whole app list as not installed although most of it was. apt now runs without questions with `--yes` or without a terminal, and a failed batch is checked package by package; only packages really missing are named.
- Apps in `~/.local/bin`, `/usr/sbin` or `/sbin` count as installed, and the console fonts are found on Ubuntu (only `/usr/share/consolefonts` exists there), so a second run no longer installs `console-setup-linux` again.
- Settings > General > Apps and the suite installer now install tetron-browser where apt has no package for it (a tetron-wm installed as a binary, so no tetronos apt repo, or another Linux): its release .deb with apt on Debian and Ubuntu, else the release zip into `~/.local/share/tetron-browser` with `~/.local/bin/tetron-browser`, each checked against its .sha256. Before, it was skipped with a log line and the install still reported success.
- Colours an app redefines with OSC 4 now show: pyradio themes (and other curses apps that call init_color) changed nothing in a tetron-wm window, because the window kept the standard palette; OSC 104 resets them.
- The no-sudo install command in the README and `install.sh` set `TETRON_WM_BIN_DIR` for curl instead of the script; it now reads `curl … | TETRON_WM_BIN_DIR="$HOME/.local/bin" sh`.

## [0.15.6] — 2026-11-08

### Changed
- The log moved to `~/.local/state/tetron-wm/debug.log` (`$XDG_STATE_HOME`; `~/Library/Logs/tetron-wm/` on macOS). At 4 MiB it is rotated into `debug.log.1` .. `.3` and the oldest is dropped, so at most 16 MiB is kept; before, the file was emptied at 4 MiB and its history lost. The first start moves the old `~/tetron-wm-debug.log` there as `debug.log.1` (after any rotated files already there), so it lasts three rotations, never deleting it. The Logs viewer reaches into `debug.log.1` right after a rotation.
- The log records events, not repeats: every message from the client, and each wallpaper load, desktop reload and systems load that changed nothing, are now `debug` lines. Failures are marked `WARN`.
- Test runs (`cargo test`) no longer write into the user's log.
- tetron-wm-desktop ships the full screen helper as a template unit, `tetron-wm-fullscreen@.service` (one instance per user, tty9), and the app server as a user unit, `tetron-wm-apphost.service`; it enables neither. Settings > Windows > Full screen helper service switches the instance of the running user, so the helper can be turned on in-app wherever tetron-wm-desktop is installed (it said "not installed" unless the suite installer had written its own unit, which is still used where it exists). The daemon starts the packaged apphost unit when it is enabled for the user. The suite installer uses the packaged template when tetron-wm-desktop is installed and the VT is 9, and replaces the unit it wrote before.
- fbi (full screen images on the framebuffer, View full screen) moved from tetron-wm-extras to tetron-wm-desktop, so the desktop size and the TetronOS Desktop ISO have it; extras now adds git.
- The sizes are now minimal, essentials, recommended and extras (`--size desktop` still works and means essentials). Essentials is tetron-wm-desktop's tools plus one good app per need (tree, gdu, git, tmux, ripgrep, fzf, jq, nano, ...); recommended adds a curated pick in every category (lazygit, neovim, btop, podman, pandoc, nmap, ffmpeg, ...); extras holds the apps added beyond that later. git moved from extras to essentials. All sets come from one table, the "App sets" section of `lists/tetron.toml`, with the apt, dnf, pacman and Homebrew name of each app, checked on Debian 12 and 13, Ubuntu 24.04, Fedora, Arch and Homebrew; the per-OS names of `packaging/os-names.toml` and the apps of `packaging/script-only.toml` moved there. A Store app in a set gets the catalog tier of its size (essentials default, recommended recommended).
- tetron-wm-extras now depends on tetron-wm-recommended, so installing or updating it brings the recommended apps too. `install.sh` updates the size packages up to the largest one installed.

### Added
- Settings > General > Apps in a live session says how much room is left (changes are kept in RAM there, half the RAM on Debian live) and warns NOT ENOUGH ROOM when the set's download, disk growth and own-installer apps would not fit.
- Leader + `*` opens, shows or hides the ✦ AI Assistant, as the menubar ✦ button does.
- The mouse wheel over the brightness tray segment steps the screen brightness, as it does the volume.
- Settings > General > Apps opens a dialog: Essentials, Recommended (Extras once it has apps), a box for the apps no distribution packages (ticked by default; the suite installer's new `--no-scripts` leaves them out) and, on Debian and Ubuntu, Remove set. Every choice is confirmed first, focus on Cancel: the apps it adds, the download size on apt hosts, and how to undo it. Remove set removes the size package and lets apt list and ask before removing the apps it brought.
- The recommended size brings five apps no distribution packages: croft (its release checked against SHA256SUMS), pyradio, llm with llm-ollama and yt-dlp (`uv tool install`), and freebuff (the native binary its npm launcher fetches, checked against the sha256 its npm package lists, so no node is needed). Settings > Updates upgrades the uv ones and replaces freebuff when npm lists a newer version; croft updates itself.
- tetron-wm-essentials and tetron-wm-recommended, metapackages for the essentials and recommended sizes (each app a Recommends, so it can be removed alone and a name a release lacks is skipped). The suite installer installs them on Debian and Ubuntu when tetron-wm is the apt package; elsewhere it installs the same apps with dnf, pacman or Homebrew.
- Screen brightness, on a machine with a backlight (a laptop panel): a menubar segment left of the Info menu, leader `-` opens its popover (Left / Right in 5% steps, Esc closes), and Settings > Display has the same control. It is set through logind on the user's session (no root, no extra package), else with brightnessctl, else by writing to sysfs. Desktops with external monitors and virtual machines have no backlight: no segment, and Settings > Display says so.
- `log_level` in config.toml and Settings > General > Log level: `error`, `warn`, `info` (default) or `debug`, applied at once. `TETRON_WM_DEBUG=1` forces `debug` for one run.

### Fixed
- Show full screen under kmscon (the full screen helper on the spare VT) shows images and PDF pages with mpv over DRM: on many GPUs fbi drew into a framebuffer nobody saw while kmscon held the display, so the screen stayed blank and the picture only flashed as fbi quit. fbi, fim and fbgs stay for a plain Linux console and machines without mpv or DRM.
- Settings > General > Apps runs the suite installer of its own release tag (main only for a local build without a tag), so a newer tetron-wm never meets an older installer on main ("--size must be minimal, desktop or extras").
- The suite installer installs the set packages with their Recommends where the system turns Recommends off (TetronOS images), adds the apps a set installed earlier without its Recommends is missing (marked automatic, so Remove set takes them), and exits 1 naming any app that stays missing instead of saying "done.".
- The Apps confirmation says "download size unknown" when apt has no package lists yet, instead of leaving the size out.
- Apps in `~/.local/bin` (opencode for the ✦ Assistant, the uv tools) count as installed and start when the login that started tetron-wm has no `~/.local/bin` on `PATH` (a console session that starts tetron-wm before `~/.profile` runs, or a folder made after login): tetron-wm appends it to its own `PATH` at start.
- Settings > General > Apps no longer counts programs in /usr/sbin and /sbin as missing (gpm, gdisk, parted, smartmontools, nvme-cli, powertop, needrestart, ufw, iftop, arp-scan, nethogs): a normal user's PATH lacks those directories on Debian and Ubuntu. The suite installer checks the same way.
- The Apps dialog's download size no longer reads "unknown" when an offered package is already installed: only packages that are not installed are given to apt (apt run as the user failed when it would only mark them manual).
- The Apps dialog counts the missing apps again each time it opens, so apps installed from a shell meanwhile no longer show as missing until a reload.
- The Apps dialog's text wraps at the panel width instead of being cut mid-word, and the Remove set confirmation names the apps with their own installers that stay installed.
- The Store installs llm with uv (`uv tool install llm --with llm-ollama`, was pipx), the same way as the recommended size, so Settings > Updates upgrades it.
- The Apps dialog's confirmation says "1 app to add" (was "1 apps").
- yt-dlp is installed with deno (`yt-dlp[default,deno]`), the JS runtime it needs for YouTube, inside its own uv environment; without one, YouTube gives fewer formats and a deprecation warning.
- Play full screen on a machine with no working sound device played the whole video and then reported an error (mpv exits 2 when it can not open audio); mpv now falls back to no sound (`--audio-fallback-to-null=yes`).
- A missing folder (no `~/Desktop` on a fresh user) is no longer logged on every desktop reload; it is a `debug` line, and other listing failures are `WARN`.

## [0.15.5] — 2026-11-08

### Added
- The desktop size brings opencode, the agent the ✦ Assistant runs, so the Assistant works after a fresh install: the suite installer downloads upstream's stable release for this CPU (baseline build without AVX2), checks it against the sha256 digest GitHub records for it and puts it in `~/.local/bin`; Settings > Updates replaces it the same way when a newer release is out; Settings > General > Apps counts it when missing. The Store installs it the same way instead of with npm.
- Store: AI Mode is marked as a default app (the tetron-wm deb and the suite installer bring it).
- Store: kptui, a password manager for KeePass vaults (https://github.com/pepa65/kptui), its release binary into `~/.local/bin` (x86_64; elsewhere `cargo install kptui`).
- Store: torrentTUI, a BitTorrent client with built-in search (https://github.com/thijsvos/torrentTUI), its release binary into `~/.local/bin`.
- Store: croft, a VS Code style IDE in the terminal (https://github.com/vitali87/croft), installed from its signed-checksum release into `~/.local/bin`, where its own updater keeps it current. Its icons need a Nerd Font (`tetronos-nerd-font-symbols`); kmscon picks up a newly installed font after it restarts.

### Changed
- Store: installs with your system's own package manager when it has the app (apt on Debian and Ubuntu, dnf on Fedora, pacman on Arch, Homebrew on macOS), else with the app's own upstream way (release binary, cargo, go, uv, …), and only then with Homebrew on Linux. Package names per manager come from Repology (https://repology.org) and are kept only when the package's homepage is the app's, so a different program with the same name is never installed; 247 apps now have one (apt 96, dnf 74, pacman 132, brew 212). A name your release lacks falls through to the next way. Before, 290 apps installed only with Homebrew, also on Linux (now 157).
- Store: a Homebrew it installs is put on PATH in the same window, so the app install that follows works; a Homebrew already installed but not on PATH is used instead of installed again.
- Store: Go, Node and Python, when an install needs them, come from the distribution's package manager first, Homebrew last.
- Store: oryx, tilde, scli and nmtui no longer run another distribution's package manager (pacman on Debian, apt on Fedora); each uses the manager that has it.
- Store: pyradio (internet radio) installs with `uv tool install` from its repository with its dependencies, instead of its own installer, which needs pipx; Settings > Updates keeps it current.

### Removed
- Store: carbonyl (Chromium in the terminal); tetron-browser covers the web.

## [0.15.4] — 2026-11-08

### Added
- Store: **Update list** button (top right, or F5) fetches the newest app catalog for this tetron-wm version from https://tetronos.github.io/apt/lists/0.15/catalog.json, only when pressed. A list that does not check out (wrong format, no apps, download failed) changes nothing; a good one is kept in `~/.local/share/tetron-wm/catalog.json` and used by the Store, the launcher and Settings > General > Apps. The suite installer run on its own reads its app list from the same place (then from the repository), and Settings > General > Apps hands it the list it counted from (`--apps-list FILE`).
- Store: an app that comes with a suite size says so ("In the desktop set").
- The Store lists 49 apps newly added to awesome-tuis (no install recipe yet).
- Settings > General > **Apps** says how many apps of the installed size are missing ("desktop, 3 missing"), by the same checks the suite installer uses. A size installed with apt alone, which brings none of the apps no distribution packages, now shows what the installer would still add.
- Settings > **Updates** also updates uv (`uv self update`, only when no package owns it) and the apps it installed (`uv tool upgrade --all`: catt, casttui) before updating tetron-wm. Their result never stops the tetron-wm update.

### Changed
- The app catalog is built from source lists: `lists/awesome-tuis.json` (imported by `scripts/import_awesome_tuis.py`, never edited) and our `lists/tetron.toml` (added apps, corrections, recipes, tiers), merged by `scripts/merge_catalog.py` into one `assets/catalog.json` that also carries each app's recipe, tier, set and the suite installer's app list. An import no longer overwrites our changes; `assets/recipes.json` is gone.
- The suite installer installs fresh (`fresh-editor`), the Symbols Nerd Font (`tetronos-nerd-font-symbols`) and casttui with apt when the tetronos apt repo has them, so apt keeps them up to date; elsewhere it uses their own installers as before.
- `tetron-wm-desktop` recommends tetron-browser, so the desktop size brings the web browser tetron-wm opens pages in. It comes from the tetronos apt repo (https://tetronos.github.io/apt, amd64); where that repo is not configured apt skips it and the rest installs as before. The suite installer's one-by-one apt path now leaves out any package apt has no candidate for, so one missing name no longer fails the whole batch.

## [0.15.3] — 2026-11-07

### Fixed
- macOS binaries build again: GitHub retired the macos-14 runner image (jobs were cancelled with "configuration not supported"), so 0.15.1 and 0.15.2 shipped Linux only. The release workflow uses macos-latest, like the other suite repos, so a retired image can not stop it again.

## [0.15.2] — 2026-11-07

### Changed
- The Start Page is now tetron-browser's bookmarks file `~/.config/tetron-browser/bookmarks.html` (one list for both; it works without tetron-browser): a Netscape bookmarks file (the format every major browser imports and exports) with the search box on top, instead of `bookmarks.txt` rendered to `start.html`. `tetron-wm-startpage` converts an existing `bookmarks.txt` once and keeps it; `add TITLE URL [FOLDER]` adds at the top of the folder, `list` prints "Folder | Title | URL". tetron-browser's home and bookmark buttons use the same file.

## [0.15.1] — 2026-11-06

### Added
- tetron-browser, the maintained continuation of carbonyl (the TetronOS web browser), comes first in a web page's **Open with…** list, is what the Start Page opens (else w3m), and has its own catalog entry.

### Changed
- The project moved to the tetronos GitHub organization: repository, release, install, catalog and docs links point to `github.com/tetronos/tetron-wm` and `tetronos.github.io/tetron-wm`. Old `github.com/ErikAllanKincaid/...` links keep redirecting; old `erikallankincaid.github.io` links do not (the Start Page's seeded tetron-wm bookmark in an existing `bookmarks.txt` is not rewritten yet).
- Short install command: `curl -fsSL https://tetronos.github.io/tetron-wm/install.sh | bash`. The docs site is published by a workflow that serves `install-tetron-wm-suite.sh` from the same commit as `/install.sh`; the long raw URL keeps working.
- The Start Page no longer opens carbonyl, even when it is installed: carbonyl crashes too often for a built-in item. It uses tetron-browser, else w3m.

### Fixed
- The Store installs carbonyl as `carbonyl@0.0.3-next.ab80a27`. The npm `latest` tag still points to an older build (0.0.2-next.bacf3db) that keeps one CPU core at 100% even when idle; upstream fixed this in 0.0.3.

## [0.15.0] — 2026-10-31

### Added
- `docs/INSTALL_tetron-wm_methods_and_sizes.md`: every way to install tetron-wm, what each size brings, the console setups, and how each is updated and removed; linked from the README.
- Settings > General > **Apps** shows the installed size and installs a larger one: from minimal, desktop or extras (Left and Right choose); at extras it checks for apps a release added. It runs the suite installer for apps only in a terminal window, so the sudo prompt is visible. When that window closes, the row shows the new size and the launcher lists the new apps.
- Settings > About shows how tetron-wm was installed (apt package, binary or cargo) and the installed size (minimal, desktop or extras).
- Releases include a `.deb` for Debian and Ubuntu (amd64 and arm64; Debian 12+, Ubuntu 22.04+), with `tetron-wm`, `tetron-wm-startpage`, `tetron-aimode` and the docs. It depends only on the C libraries the binary links, so installing it adds no other package; the tools that light up features (chafa, mpv, poppler-utils, python3, curl, ...) are listed as Suggests. Each `.deb` is tested by installing it in a clean Debian 13 container before it is attached to the release.
- `tetron-wm-desktop` and `tetron-wm-extras`, two more `.deb` files on each release (Architecture all). `tetron-wm-desktop` installs tetron-wm and recommends the tools its features use: mpv, chafa, poppler-utils, w3m, htop, upower, gpm, xclip, wl-clipboard, alsa-utils, openssh-client, sshpass, sshfs, 7zip, unzip, gnupg, python3, curl, console-setup-linux, fonts-dejavu-core, mc and vim. `tetron-wm-extras` adds fbi and git. Services (an SSH server, PipeWire, NetworkManager, BlueZ), kmscon, btop and age are only suggested, so installing either never starts a network service. Every name exists in Debian 12 and 13 and Ubuntu 22.04 and 24.04, and each release checks that the recommended tools install and that nothing suggested is pulled in.
- `tetron-wm config init` writes the example config to `~/.config/tetron-wm/config.toml` when there is none, and never overwrites one; `tetron-wm config example` prints it. The example is built into the binary, so it no longer needs to be downloaded or shipped as a file.
- Settings > Appearance > **Get more themes** downloads the theme files (`.toml` and their pictures) in the `themes/` directory on GitHub that are not yet in `~/.local/share/tetron-wm/themes/`, so a new theme can be picked without reinstalling. It runs in the background with progress in the row. GitHub allows 60 unauthenticated requests per hour and each click uses one; when they run out the row says "GitHub rate limit, try again later".
- Settings > **General** > Config file: **Open in editor** (the Editor from Default Apps), **Create from example** when there is no file, **Reset to defaults** (press Enter twice; the old file is kept as `config.toml.bak`) and **Reload**.
- Themes are also read from `~/.local/share/tetron-wm/themes/` and from `tetron-wm/themes/` under `/usr/local/share` and `/usr/share` (the XDG data directories), after your own `~/.config/tetron-wm/themes/`. A theme name found earlier wins and keeps its own picture. A relative `wallpaper` path is looked up in the same directories.
- Right-click **Compress…** and **Encrypt…** on files and folders, in Files and on the desktop. Compress writes `.7z`, `.zip` or `.tar.gz` beside the entry. Encrypt writes a password-protected `.7z` (AES-256, file names hidden, opens on any OS; the default, first in the list), an AES `.zip`, `.tar.gz.age` or `.tar.gz.gpg` (Linux, keeps permissions), whichever tools are installed. The tool asks for the password in a window, so it never passes through the command line, disk or the debug log; gpg asks twice and checks the archive. A failed or cancelled run removes the partial file; the original is kept. Hidden for folders on a remote system.
- **Extract here** decrypts `.gpg` and `.age` files (`.tar.gz.gpg` and `.tar.gz.age` straight into the folder) and opens AES zips with 7-Zip when installed. **List contents** of a `.7z`, `.zip` or encrypted archive runs in a window so the password prompt works.
- Right-click **Open with…** on a web page (`.html`, `.htm`, `.xhtml`) lists the installed text browsers (carbonyl, w3m, lynx, links, elinks, browsh) first, then the editors. Before, it offered editors only.
- Start Page and AI Mode ship with tetron-wm as `tetron-wm-startpage` and `tetron-aimode` (in `scripts/`; the prefix keeps generic names off `PATH`) and the suite installer installs them with the recommended tools, into `~/.local/bin`, with w3m. Both are in the catalog, so the launcher lists them (Web, AI) once they are on `PATH`, and the Store can install them. `tetron-wm-startpage` with no arguments now opens the page in carbonyl, else w3m (`tetron-wm-startpage build` only regenerates). AI Mode needs a free Gemini API key (https://aistudio.google.com/apikey): its first run asks for it, checks it with Google and saves it to `~/.config/aimode/key` with mode 600; `tetron-aimode --key` replaces it, and `tetron-aimode --help` prints usage instead of sending it as a question. Its default model is gemini-3.6-flash: gemini-3.8-flash often sent nothing for over 100 seconds, so every question waited out the 45 second limit and fell back to gemini-3.1-flash-lite (`AIMODE_MODEL` still picks any model). `tetron-aimode --strong` asks gemini-3.8-flash instead, waits up to 180 seconds for it, and falls back to gemini-3.6-flash. In the full screen app a **Strong ^T** button switches between the two for the next questions.

### Fixed
- The suite installer and Systems > Add Remote no longer install gpm on a machine without a mouse device (headless servers, many VMs), where Debian's gpm fails to configure and leaves a broken package and an apt error. gpm is the mouse for the machine's own text console; over ssh the mouse comes from your terminal.
- `install-tetron-wm-suite.sh --uninstall --purge` removes a packaged tetron-wm with apt (with its desktop and extras packages) instead of deleting `/usr/bin/tetron-wm`, which left a broken package.
- The suite installer no longer fails to install tetron-wm when run without a terminal (a container, a CI job, an ssh command): it took a readable `/dev/tty` to mean a usable one. casttui now installs on a host without git.
- Files: Enter on the **Move to Trash** confirmation opened the file instead of trashing it, Esc closed the whole Files window, and the dialog could not be answered with the mouse. The dialog now has **Move to Trash** and **Cancel** buttons; Enter trashes, Esc or a click outside cancels, and the arrows and clicks no longer reach the listing underneath. Error and Get Info boxes close on Enter, Esc or a click.
- Files: the preview pane no longer freezes the desktop on a PDF. It ran `pdftotext` on the whole document, with no time limit, on every redraw; it now reads the first page with a 3 second limit, once per file. A text preview reads only the first 64 KB, so a multi-gigabyte log previews instantly.
- Status readers that print more than 64 KB (a long `khal` agenda, many Bluetooth devices or Wi-Fi networks, a dense PDF page) no longer stall until their time limit and come back empty: tetron-wm now reads their output while they run.
- A screenshot that can not be saved now opens a window saying why, instead of failing silently (the reason only reached the debug log). Without console fonts the hint now names the right package: `console-setup-linux` on Debian and Ubuntu (it said `fonts-terminus`, which has no console fonts there).
- `tetron-wm launch @files [dir]`, `@settings`, `@store` and the other built-ins now open the built-in window, as the launcher does. Before, the name was run as a program and the window closed at once.

### Changed
- `install.sh` installs only tetron-wm and then prints the suite installer command for the apps; it no longer installs gpm, sshpass, chafa, unzip or a Nerd Font itself, and `TETRON_WM_INSTALL_DEPS` is gone. Updating a packaged tetron-wm (Settings > Updates or `install.sh`) also updates an installed `tetron-wm-desktop` or `tetron-wm-extras` from the same release, in one apt command, so tools added to a size reach existing machines.
- The suite installer asks how much to install: minimal (tetron-wm only), desktop (the tools its features use; the default) or extras (plus fbi and git); `--size` answers it. The apps are the same sets as the `tetron-wm-desktop` and `tetron-wm-extras` debs, read from one generated list, with the right package names on Debian, Ubuntu, Fedora, Arch and macOS. On Debian and Ubuntu, when tetron-wm is the apt package, the installer installs those debs so apt tracks the whole set; a tetron-wm installed without the package can be converted to it (asked, default no; `--convert`). fresh, uv, catt, casttui and the Symbols Nerd Font come with the desktop size. Themes now go to `~/.local/share/tetron-wm/themes/` and include every theme in the repository. A rerun only adds what is missing.
- Updating on Debian and Ubuntu follows how tetron-wm was installed. When apt installed it (the `.deb`), Settings → Updates and `install.sh` download the release `.deb`, check its SHA-256, and install it with apt; when a release has no `.deb`, nothing is changed. The `dev` channel and the source-build fallback are not used on a packaged install, so a second copy can not appear beside it. A copy installed without the package is still upgraded in place, and a fresh Debian or Ubuntu host gets the `.deb` once releases carry one. Systems → Add Remote follows the same rules on the remote.
- Settings → Updates → Check for updates runs in the background, so the desktop no longer freezes while it waits for GitHub (up to about 12 seconds offline). The row shows "Checking…" meanwhile.
- Settings opens on **Appearance**, now the first section; Windows is second.
- Installer: the kmscon console prompt now says what it does in plain terms ("Make kmscon the login screen on tty1 (Ctrl+Alt+F1)? It replaces the plain kernel text console, adding truecolor and mouse") instead of "Run kmscon on tty1 in place of the kernel login prompt?".

## [0.14.18] — 2026-10-26

### Fixed
- The macOS release builds failed to compile (`libc::ucred` and `SO_PEERCRED` exist only on Linux), so 0.14.17 shipped without its two macOS binaries. The full screen helper now reads the other end of its socket with `getpeereid` on macOS. Linux is unchanged.

## [0.14.17] — 2026-10-25

### Changed
- The wallpaper follows the theme. `wallpaper = "default"` now shows the active theme's own picture: the one built into the binary for midnight, gruvbox, pastoral and windows (all four are in the binary, about 134 KB), or, for a theme file, the image next to it with the same name (`dawn.toml` + `dawn.jpg`, also png and webp) or the file its `wallpaper` key names. Any other `wallpaper` value is your own pick and stays when you change theme. New values need no `chafa`: `black`, a `#rrggbb` colour, and `none` (the theme's `desktop_bg`). Below 256 colors (the 16-color console) `default` is the theme's `desktop_bg`, because a picture turns to noise there; a file you chose is still drawn. Bare file names are looked up in `~/.config/tetron-wm/themes/` first, then the config root, then the old `wallpapers/` folder (still works, no longer documented).
- Built-in themes are now midnight, gruvbox, pastoral and windows (new, the Windows 3.1 look), and midnight is the default theme. newmoon, nord and dracula are no longer built in: they come with the extra themes the suite installer downloads into `~/.config/tetron-wm/themes/` (nord, dracula, dawn, newmoon and the new high-contrast `contrast`, with their pictures; `--themes` / `--no-themes`, on by default, never overwrites a file you have). The themes folder is read again when something in it changes (checked once a second), so a theme or picture dropped in while tetron-wm runs is found without a restart; the theme in use keeps its colours and picture until it is chosen again. A config that names a removed theme shows midnight and a note in Settings → Appearance until the theme file is there; `theme --dump` only writes built-ins. The 16-color look of every theme is unchanged.
- The default wallpaper picture is now midnight's (`themes/midnight.jpg`) instead of the old `assets/wallpaper.jpg`.
- Suite installer: the default setup on a console-only machine is no longer the autologin appliance. The menu gains a `login` profile (kmscon, a normal login prompt, tetron-wm starts after you log in) and makes it the default. Autologin is a separate question, "Do you want to log in automatically?", default no, asked after the console choice; `--autologin` / `--no-autologin` answer it, and the `appliance` profile (autologin plus autostart) is only for scripts and is not in the menu. A warning is printed before autologin is set. To remove an autologin that an earlier run set up, rerun with `--profile login` and answer no.
- The contrast theme sets its own 16-color selection (`[vt16] active_bg = 7`, light grey), so the selection and panel buttons are grey on the console instead of teal, and it now uses a white accent. Themes in the downloadable pack may carry a `[vt16]` table like any other theme file.
- Settings → Appearance → Colors calls the no-color choice "Mono", matching the `mono` config value and `TETRON_WM_COLORS=mono` (it was "Black and white").

### Fixed
- A command that ran past its time cap was killed but never reaped, so it stayed behind as a defunct (zombie) process of the daemon until it restarted. On a machine where `nmcli` hangs (a wedged NetworkManager), every poll leaked one, about 150 in five hours, filling the process table. Timed-out commands, and a clipboard helper that failed or timed out, are now reaped on a background thread.
- `tetron-wm theme NAME` (and a client attaching with `TETRON_WM_THEME`) now redraws the wallpaper when it follows the theme (`wallpaper = "default"`). It kept the old theme's picture until the next Settings change or restart.

### Added
- More theme file keys, so a theme can restyle what was fixed before. `success` (installed, verified, on, update available), `error` (errors, kill, low-contrast warning), `accent_fg` (text on an `accent` fill, the "+" button) and `icon_fg` (desktop icon labels over a wallpaper) are optional colors; unset, they are derived from the rest of the file (a deeper green on a light `window_bg`, `close_fg` for errors, white on the accent unless that would be unreadable, white labels), so existing theme files look as before except where the old fixed green or white was unreadable. A new `[ansi]` table sets the 16 colors hosted apps see (`black red green yellow blue magenta cyan white` and `bright_` forms; any subset, also answered to apps that query the palette) and running apps repaint on a theme switch. `[vt16]` accepts the four new roles too, `theme --dump` writes them (the ANSI palette commented out), and the keys are listed in `--help` and `docs/CONFIG.md` (Theme file keys). App server protocol v6 (the new `ansi` field is ignored by an older app server, no restart needed).
- A theming guide, `docs/tetron-wm_theming_guide.html`: a picture of the desktop with every theme key numbered (switchable between five themes), real screenshots of the four built-in themes (`docs/images/`, made by `scripts/theme-screenshots.py`), the key reference, building a theme step by step, `[ansi]`, `[vt16]`, the readability checks and troubleshooting.
- New config key `fullscreen` (default true) and Settings → Windows → Full screen video/images: off hides the full screen menu items and the viewer `f` key, and the client skips the `/dev/fb0`, DRM and waiter probes. Takes effect for the probes on the next attach. A second row, Full screen helper service, shows whether the waiter service is installed, running or stopped; Enter runs `sudo systemctl enable --now` or `disable --now` on the real terminal (the sudo prompt works there), so the helper can be switched off to save the process and tty9, and back on without rerunning the installer.
- Play full screen (video) and View full screen (images, PDFs, and the viewer's `f` key) work under kmscon, with no sudo. The suite installer can set up a full screen helper (`--fullscreen`, `--fullscreen-vt N`, default tty9; default no, removed by `--uninstall`): a systemd service running `tetron-wm fullscreen-waiter` as your user in its own login session on a spare VT. Play full screen asks it to play the file; it switches the seat there through logind, runs `mpv --vo=drm` with hardened options (no user config or scripts, no youtube-dl, no playlist references) or fbi, fim or fbgs for images and PDFs, and switches back when the program exits. The request names only a kind and absolute files; the helper picks the program. The route follows the hardware and the installed programs, on a plain console too: video mpv over DRM else cvlc on the framebuffer; images fbi, fim, then mpv over DRM (the viewer's keys); PDFs fbgs with gs, else pdftoppm pages through mpv. A machine with no `/dev/fb0` (the NVIDIA driver) takes the DRM routes, and the right-click item appears only when a route exists. The request socket is owner-only and the peer uid is checked.
- Right-click Cast to Chromecast on video, audio and image files (desktop and Files), shown when catt is installed. It runs `catt cast` in a window: catt serves the file from this machine until playback ends, and closing the window stops the cast. New config key `cast_device` (a device name or IP for `catt -d`; empty uses catt's default device).
- Right-click Open with… casttui for video and audio files when casttui is installed: a window with play/pause, seek, volume and stop for the cast (casttui also converts codecs a Chromecast cannot play, which Cast to Chromecast does not). casttui now takes the file as an argument and casts it as soon as a device is connected.
- The suite installer offers uv, catt and casttui with the recommended tools: uv from the package manager (its official installer on Debian and Ubuntu), then `uv tool install` for catt and casttui.
- New `[open_with]` config table: extra programs for the right-click Open with… menu per file role (`video = ["casttui"]`), always listed after the detected ones and also offered in Settings → Default Apps.
- The Info menu opens from the keyboard with leader `i` (new `[keys]` action `info`): arrows or Tab move through its rows, Enter opens one (CPU, Memory, Bluetooth, Sessions, Screensaver, Logs, Shortcuts, Settings), Esc closes. Settings → About now shows the version and git commit, the session, the app server protocol, and where the config, log and clipboard history live.

## [0.14.16] — 2026-10-23

### Added
- PDFs open in the built-in viewer, one page at a time, on every terminal (rendered with poppler's `pdftoppm`; characters by chafa, or the real page with Kitty graphics). `n` / `p` turn pages, zoom and pan read small print, and the title shows the page. Open with… also offers the text in a pager (`pdftotext -layout`, searchable with `/`), and `tdf` and `timg` when installed; on a plain Linux console, View full screen (and `f` in the viewer) uses `fbgs`. The suite installer's recommended tools include poppler.
- Right-click menu, more actions: Extract here and List contents for archives (tar, zip, 7z, rar and single gz/xz/bz2/zst files, in a window that shows the result), Get Info on the desktop (opens Files with the item's info), Send to… a saved Systems entry (scp in a window, so password and host-key prompts work), and Play full screen for video on a plain Linux console (`mpv --vo=drm`, or `cvlc --vout fb`; the same handoff as View full screen). With no `[default_apps]` handler set, Open plays video and audio in the window with mpv instead of asking.
- A window's title bar has a right-click menu: Minimize, Maximize, Move (keyboard move mode), Rename and Close, with the same keys and hover as the file menu.
- Color depth in the app: Settings → Appearance → Colors (Auto, Black and white, 16 colors, 256 colors, Truecolor), new config key `colors`. It applies at once, with no detach or reattach: the theme adapts, the wallpaper is redrawn for the new palette, and the screen repaints. Auto keeps the detection from before; `TETRON_WM_COLORS` set for a client still wins. The Settings window is wider (up to 84 columns) so values and the hints under the rows are no longer cut off.
- Right-click menu: "View full screen" on images hands the screen to fbi (or fim) with the folder's images, the chosen one first, and comes back to the desktop when you quit it (`q`); the apps keep running. It is offered only on a plain Linux console with a writable framebuffer and fbi or fim installed, since under kmscon, a GUI terminal, ssh or tmux fbi draws nowhere visible. `f` in the image viewer does the same. Also new in the menu: "Set as wallpaper" (images), "Copy path" (into the clipboard and its history), and "Open terminal here" (the file's folder, the folder itself, or the desktop folder from the empty desktop).
- One right-click menu for the desktop and Files: the same look, keys and actions in both. Arrows (or the mouse, which now highlights the row under it) and Enter pick, Esc closes, and it stays on screen near the edges. Leader `.` opens it from the keyboard for the selected file in Files, or on the desktop when no window is focused (new `[keys]` action `context_menu`). "Open with…" now works and fits the file type: the image viewer for images, `mpv --vo=tct` (video drawn in the window on any terminal) and `cvlc` for video, `mpv --no-video` for audio, editors and pagers for text (fresh, nvim, vim, vi, hx, micro, nano, `emacs -nw`, less, bat), plus a GUI player window when a display exists; it runs the choice; before, it did nothing on the desktop and showed an empty box in Files. Files' "Delete" is named "Move to Trash", which is what it does. Settings → Default Apps offers the same per-type choices.
- The suite installer's recommended tools include the fresh editor: Homebrew `fresh-editor` on macOS, and on Linux (where no distro packages it) fresh's own official installer, run only when fresh is missing and you accept the recommended tools.
- The suite installer's recommended tools include mpv (apt, pacman, Homebrew; on Fedora it comes from RPM Fusion), which plays video inside a tetron-wm window on any terminal with `mpv --vo=tct`.
- The built-in image viewer works on every terminal. It uses Kitty graphics where the terminal supports them (kitty, Ghostty, WezTerm) and otherwise draws the image as colored cells with chafa, dithered on 8 and 16 colors, so images show on a bare Linux console, kmscon, tmux and over ssh; without chafa it falls back to half blocks. The image keeps its aspect ratio (Kitty graphics used to stretch it over the whole window). Zoom with `+` / `-` or the wheel, `0` fits, the arrows or a left-button drag pan, `n` / `p` step through the images in the folder, `m` switches graphics / cells, `i` toggles an info line, `Esc` closes. Decoding and drawing run in the background, so a large image no longer stalls the desktop while it opens. New config key `image_viewer` (`auto`, `graphics`, `cells`).

### Fixed
- `tetron-wm reload` after the binary was replaced on disk (a manual install or package upgrade while running) no longer leaves you without a desktop. tetron-wm restarted itself from the path Linux reports for a replaced binary, "PATH (deleted)", which does not exist; it now uses the newly installed binary at the same path.
- Opening a file with fresh (Open with…, or `[default_apps]` set to `fresh`) adds it as a new tab in the fresh window that is already open and focuses that window, instead of starting a second fresh (needs fresh 0.5 or later, which lists its running windows; older fresh still gets a new window). A new fresh window starts with `--restore`, so the folder's saved tab list comes back with the file added instead of being replaced by it; an explicit `--restore` or `--no-restore` in the handler is kept.
- The right-click menu on the desktop is opaque. Its background was slightly translucent, so the wallpaper's characters showed through and made the items hard to read.
- Images drawn by chafa (the wallpaper and the new image viewer) no longer show black cells at the start of some rows. chafa draws a solid cell as inverse video plus a space, and the inverse was ignored.
- Kitty graphics images sent by an app in a window are placed where the app drew them even when it writes more text in the same output burst; before, the image landed where the cursor ended up after that text.

## [0.14.15] — 2026-10-22

### Added
- New config key `scrollback`: lines of scrollback kept per app window, default 10000 as before, 0 to 100000. It is the main memory cost of a busy window (two full 10000-line windows took about 40 MB; 1000 lines, about 4 MB). Read when a window opens, so a change applies to new windows without restarting the app server.
- The suite installer offers the recommended tools (chafa, sshpass, htop, btop, upower, alsa-utils, and xclip or wl-clipboard on a desktop; default yes) and, as a separate question that defaults to no, the system services PipeWire, NetworkManager and BlueZ. Only missing packages are installed, with apt, dnf, pacman or Homebrew. Flags `--extras` / `--no-extras`, `--services` / `--no-services`; `--dry-run` lists what would be installed.
- The suite installer's recommended tools include the DejaVu Sans Mono font when it is missing (checked with `fc-list`), so the default icon set has every symbol it draws on Linux terminals as well as kmscon.
- README lists recommended extra packages, and `docs/DEPENDENCIES_tetron-wm_recommended_installs.md` explains per feature which outside program tetron-wm uses, what happens without it, and the macOS equivalent.
- Settings has a Sound section: output volume (Left / Right, the mouse wheel, or a click on the bar), mute (Space), the output device (Left / Right cycles the machine's outputs, for example HDMI to a monitor, headphones or speakers; PipeWire `wpctl set-default`), and the mixer link from the volume popover. These act on the machine at once and are not saved to the config.
- Volume from the keyboard. Leader `=` opens the menubar volume popover; Left / Right (or `-` / `=` / `+`) change the volume, `m` or Space mutes, Esc closes. The keys also work when the popover was opened with a click. The popover gains a row that opens a mixer program: the first installed of wiremix (in ASCII mode on a bare console), pulsemixer, ncpamixer and alsamixer, configurable as `[tray_tools] volume`; with none installed, Linux offers `Get wiremix (Store)`. New `[keys]` action `volume`.
- Keyboard move and resize. Leader then `w` puts the focused window in move mode, with a key hint in its title: arrows move it one cell (`Shift`+arrow five), `r` switches to resizing the right and bottom edges, Enter keeps the result and Esc puts the window back exactly as it was, maximized or snapped state included. New `[keys]` action `move`.
- Keyboard window switching. Leader then `Tab` focuses and raises the next window in taskbar order (leader then `Shift+Tab` the previous one); further bare `Tab` / `Shift+Tab` keep cycling without the leader until Enter, Esc, a click or any other key. Minimized windows are skipped unless all are minimized. Leader then `f` opens a window picker: a numbered list of every window, minimized ones included, where arrows or `Tab` move, Enter or `1` to `9` focuses and restores the window, and Esc closes. New `[keys]` actions `focus_next`, `focus_prev` and `windows`, and `backtab` is accepted as a key name.
- Color depth is one setting with four levels: black and white (`mono`), 16, 256 and truecolor. It is detected (the kernel console `TERM=linux` gets 16; `NO_COLOR` or a vt100-class `TERM` gets black and white) and can be forced with `TETRON_WM_COLORS=mono|16|256|truecolor`. The client tells the daemon its depth on attach, and the theme adapts by role instead of being quantized: in 16 colors the desktop, windows, menubar and the selection stay distinct (previously they all collapsed to black and the selection was invisible), using only the 8 backgrounds a VT can show; in black and white no color is sent at all, and the selection and focused title are drawn in reverse video, secondary text dim and the accent bold. Every 16-color fg/bg pair is checked and unreadable pairs switch to black or white text. The wallpaper asks chafa for the matching palette (8 colors on a VT, 16, 240) and is skipped in black and white. Detaching and attaching from a different terminal re-adapts.
- Each theme's 16-color version keeps the theme's own hues where it has them (a teal desktop stays cyan, navy title bars stay blue, pastoral stays green), while windows follow the rule dark theme black, light theme grey and the close button stays red. A theme file can pin any role with a `[vt16]` table (`desktop_bg = 6`), and `tetron-wm theme --dump` writes a commented example.
- `icon_style` gains `unicode` (richer symbols, all present in DejaVu Sans Mono, the kmscon font and the usual GUI fallback) and `auto`, the new default: `ascii` on a bare Linux console, `unicode` everywhere else, decided from the attached terminal and re-decided when a different terminal attaches. GUI and kmscon users get the richer window buttons, markers, file-type and status icons back without configuration; the console stays tofu-free. An explicit `icon_style = "ascii"` (as in the old example config) is kept as is.

### Fixed
- `tetron-wm -s NAME launch CMD` launched a program called NAME instead of CMD; `screenshot`, `theme` and `msg` also read their arguments from the wrong position after `-s NAME`. All now use the arguments after the command.
- `tetron-wm ps` and `kill-app` no longer hang while a desktop is attached. The app server serves one frontend connection at a time, so these now use its new control socket `apphost-ctl.sock`; against an older app server they time out with a message instead of waiting forever.
- Pasting (Ctrl+Shift+V, leader `v`, middle click, Shift+Insert) now works in Settings text fields such as the wallpaper path and terminal colours; it used to go nowhere.
- Leader shortcuts work while the Shortcuts help, the Logs viewer, the launcher or the folder picker has focus. The leader key was swallowed there, so for example leader `,` did nothing with the help window open. The help window now lists the store (`S`) and settings (`,`) on separate rows.
- Settings sections can be reached from the keyboard. Like mc's panels, `Tab` moves focus between the section list and the settings rows, and Up / Down move inside the focused pane (in the list, Right or Enter also opens the section). PageDown / PageUp switch section from either pane. Before, the list could only be clicked. The sidebar shows the keys.
- The mouse pointer drawn by tetron-wm (the only pointer on a bare console with gpm) now follows the mouse inside a focused app that uses the mouse (mc, fresh, htop); it used to stay behind at the window edge.
- The pointer is a solid white cell on dark backgrounds and black on light ones, so it no longer vanishes over wallpaper, image art, same-colour cells or, on the bare console, inverted bright text. Reverse video is now applied by swapping colours before they are reduced to the terminal's palette, so a bare console never gets a bright background it can not show.
- Apps that ask the terminal for its colours (OSC 10/11/12, OSC 4) now get the theme's foreground, background and palette, so editors and prompts that choose a light or dark scheme from the terminal background match the desktop theme. Needs an app server restart (`tetron-wm kill`, then start again) to take effect.
- Forcing `TETRON_WM_COLORS=256` or `truecolor` on the bare Linux console is honoured, and text stays readable: tetron-wm predicts how the kernel reduces those colours to its 16 and switches unreadable text to black or white (the `windows` theme's grey Settings labels on white were invisible). Colours the kernel would lose (it decodes 256-colour cube indices at about half brightness, so the `windows` theme's teal desktop showed black) are sent as the basic index it reads correctly.
- The Info menu is drawn as `≡` instead of a plain `?`, which read as a missing glyph.
- The default `ascii` icon style now draws only characters present in the Linux kernel console fonts and DejaVu Sans Mono (kmscon). Window buttons (close, maximize, restore), the menubar toggles and assistant button, the Info menu, clipboard/store/launcher markers, on/off dots, file-type and status icons no longer show missing-glyph boxes on a bare tty. The `nerd` and `emoji` styles keep the richer symbols. A test fails if an unsafe glyph is added to the UI code.
- Wallpaper (chafa) on the `ascii` style uses space, full block and shades on the kernel VT (`TERM=linux`, whose fonts have no half blocks) and half blocks plus quadrants elsewhere. Previously `all-wide` emitted about 230 different glyphs, over 60% of cells in glyphs DejaVu lacks, so kmscon showed tofu or clipped cells. Dropped the `--dither` flag, which chafa ignores in truecolor.
- Window-count badges above 3 use the `·N` form (superscripts above ³ are missing from console fonts).
- The launcher warning label on variant entries (Claude Code skip-permissions) now follows `icon_style`: `[!]` for ascii (default), a Nerd Font glyph for nerd, the emoji only for emoji.

### Changed
- Far fewer bytes written to the terminal: the client no longer repositions the cursor before every cell (consecutive cells on a row need no move; other moves use the shortest form) and no longer repeats colour codes that are already in force. A full-screen redraw of plain text went from about 440 KB to 10 KB, a typical busy frame to about a fifth, so the hosting terminal (or tmux, or ssh) has much less to parse. The screen drawn is the same; after emoji and other glyphs whose width terminals disagree on, the next cell is still positioned absolutely. Each frame is now one write.
- Lower CPU under heavy terminal output: the app server sends each changed window grid to the desktop as compact run-length rows, only the rows that changed, instead of a JSON object per cell (a full 200x50 grid went from about 1.5 MB and 20 ms to encode and decode to about 120 KB and 0.7 ms). App server protocol v5. Either side older than v5 keeps the previous format, so an app server left running from an older version keeps working.
- Wallpaper: `wallpaper = "default"` is the built-in image and the new default. An empty value, or a configured file that is missing, also shows the built-in image instead of a blank desktop (the log says why, and Settings → Appearance shows "Not found" under the rows, or that chafa is missing). A solid desktop is `wallpaper_enabled = false`. Clearing the Wallpaper file field in Settings writes `default` back, and when the field shows `default` the first key typed replaces it. Configs that still say `wallpaper.jpg` keep working.
- Wallpaper paths are cleaned before use: surrounding quotes, `file://` URLs (with `%20` decoded) and a leading `$HOME` are accepted, so a path pasted from a shell or file manager works.
- The built-in wallpaper copy is now `~/.local/share/tetron-wm/wallpaper.jpg` (the old `default-wallpaper.jpg` is removed) and is rewritten whenever the shipped image changes, not only when its size changes.
- The suite installer and the kmscon installer moved to the repo root next to `install.sh`: `install-tetron-wm-suite.sh` and `install-kmscon.sh`. The old paths (`contrib/install-tetron-wm-suite.sh`, `scripts/install-kmscon.sh`) remain as small redirects, so existing links and one-liners keep working.
- Much less idle CPU (6 idle shells at 200x50: about 18 % of a core down to about 2 %, measured). The daemon no longer re-composites or re-sends an unchanged screen and slows its tick to 50 ms after half a second without changes, waking at once on input; the app server only snapshots windows that produced output and sleeps until output arrives instead of polling every 16 ms. Compositing is about 2.5 times faster (same output), and plain app output skips the image-escape scan.
- Idle CPU cut further (6 idle shells: daemon about 2.2 % down to 0.7 %, the tray's helper programs about 3.8 % down to 1.3 %, measured). App output, control commands such as `tetron-wm launch` and client input now wake the daemon directly, so its idle tick is 250 ms instead of 50 ms with no added latency (output and `launch` show up sooner than before). The menubar clock runs `date` once a minute instead of three times a second, and WiFi, network and Bluetooth status refresh every 10 s instead of every 3 s (at once when shown, on attach or after a tray action); volume still refreshes every 3 s.
- Less CPU drawing busy screens. The daemon now sends changed cells to the client as runs of same-styled text instead of one JSON object per cell (about a tenth of the bytes, and about 6 times faster to encode and decode on a noisy 200x50 frame), and the client builds the terminal output without per-cell allocations (about 3 times faster, the same bytes). A new client announces that it reads runs; an older client or an older daemon keeps the previous format, so mixing versions across a reload still works.

## [0.14.14] — 2026-10-19

### Added
- **Screensaver**, on demand: leader `z`, launcher → tetron-wm → Screensaver, a Screensaver link in the ⓘ menu, or `tetron-wm screensaver [on|off|toggle|list] [effect]` (works from another shell or over ssh). Any key or mouse event in the attached client wakes it, and that event is not passed to the focused app; attaching also wakes it. Effects: `black` (plain, free) and `clock` (a big animated `HH:MM:SS` with a blinking colon and the date, drifting around the screen to spare burn-in). Pick the default with `screensaver = "..."` in the config. It covers the cells only: the monitor stays on, there is no idle timer, and it is not a lock. New effects are one `Effect` implementation plus a registry line (`src/screensaver.rs`).

- `power_menu = false` in the config removes launcher → Power and refuses Suspend, Reboot and Power off everywhere, for servers that must never be shut down from here (default `true`).

### Fixed
- The mouse wheel now scrolls the Working directory picker (it only worked from the keyboard).

### Changed
- `tetron-wm --help` now explains the session workflow: an OPTIONS block for `-s/--session`, a SESSIONS section (detach, come back, `attach -d`, stop, named sessions, what each `ls` state means, `launcher_label = "@session"`), a launcher system section summary (Systems, Detach, Reload, Quit, Power), the socket directory, and the `shutdown` key now reads "quit tetron-wm" instead of "shut down the daemon". A test keeps these topics in the text.

## [0.14.13] — 2026-10-18

### Added
- **Power** submenu at the bottom of the launcher with **Suspend**, **Reboot** and **Power off** for the computer. Each asks first, naming the host and how many running apps would be lost. They work across systemd, elogind and Alpine/busybox setups by trying `systemctl`, `loginctl`, `sudo -n` / `doas -n` and the bare command in turn (the first that succeeds wins); a refused action opens a window listing what was tried. `[power_commands]` in the config replaces a chain, and an empty list hides the action; actions the computer cannot do are not shown.
- `launcher_label` config (and Settings → Appearance → Launcher label): the text of the menubar launcher button. Up to 6 characters, centred in a fixed width so nothing else on the bar moves; empty falls back to `tetron`. `@session` shows the session name in a named session, so the bar tells you which session you are in. Use single-width characters (CJK and emoji are two cells wide and will overflow).
- The `ⓘ` Info menu in the tray: session name, window count, version, links to a live Sessions window (`tetron-wm ls`), Logs, Shortcuts and Settings, plus the tray segments that are not on the bar.
- `[tray_placement]` config: put each tray segment on the `bar`, in the `info` menu, or `auto` (on the bar, overflowing into the menu when space runs out). **Behaviour change:** CPU, memory and Bluetooth now live in the Info menu by default; pin them back with `cpu = "bar"` (and `mem`, `bluetooth`). A CPU or memory reading of 90% or more still shows on the bar. Tray segments that do not fit a narrow terminal now move into the Info menu instead of silently disappearing; the clipboard, volume and clock are never moved.
- `tetron-wm attach -d` takes over the session from a client already attached (that client exits with "detached by another client"). A plain `attach` while another client is attached is now refused with a message instead of hanging on a blank screen.
- Named sessions: `tetron-wm -s NAME` (or `attach -s NAME`, or `$TETRON_WM_SESSION`) runs a separate daemon, apphost, and set of apps. `tetron-wm ls` lists them with a state (`attached`, `detached` = running with no client, `recoverable` = daemon gone but apps alive, `stale`) and window count; cleanly stopped sessions are not listed. App windows inherit the session, so `tetron-wm launch`/`clip` run inside a window reach that window's session. The unnamed session is `default` and keeps its existing socket paths.

### Changed
- Launcher system section renamed and regrouped: **Exit** is now **Detach**, **Restart** is **Reload**, **Shutdown** is **Quit** (it only ever stopped tetron-wm, never the computer), with a divider between Systems and them. All keep their confirm dialogs, and the internal ids (`@exit`, keymap `detach` / `shutdown`) are unchanged so existing key remaps keep working.
- The keyboard shortcuts (leader `?`, launcher, Info menu) now open in a real window instead of a modal overlay: it stays open as a reference, you can move and resize it, and the launcher, other windows and the menubar keep working while it is up. `?` or the launcher entry refocuses it; `Esc`, `q`, `Enter` or `?` close it when it is focused (other keys are ignored), and the arrow, page and wheel scroll it.
- The background pollers (CPU, battery, Wi-Fi, volume, Bluetooth, calendar, remote reachability, tetron) now pause while no client is attached, so a detached session costs almost nothing, and refresh at once when you attach. Wi-Fi/network and Bluetooth are only read while something that shows them is on screen (on the bar, or its popover open); opening one refreshes it immediately.

### Fixed
- The taskbar `…+N` marker (shown when too many windows to list) is now clickable: it opens a dropdown of the hidden windows, and picking one focuses it. Before, the hidden windows could not be reached from the taskbar. The same fix repairs the grouped-window dropdown: clicking one of its rows over a terminal window used to start a text selection instead of picking the row.
- On a narrow terminal the status tray no longer draws over the launcher, view-mode, assistant, and "+" buttons. Tray items are now shed (lowest priority first) as soon as their first cell would reach the left buttons, instead of the tray overwriting them.
- The Wi-Fi/network tray segment could disappear: with the new demand-based reads it was only read once it was already on the bar, so it never appeared. Wi-Fi and Bluetooth are now read until their segment exists.
- The Info menu popover was one row too short, so its bottom border cut through the "Settings" link.

## [0.14.12] — 2026-10-14

### Added
- Leader `Esc` closes the focused window (keyboard-only close; app windows still ask for confirmation first). Rebind with `close = "..."` in `[keys]`.

### Fixed
- The clipboard history popover scrolls with the mouse wheel (the highlight moves, the list follows).

### Changed
- Leader keys follow common conventions. Moved: paste `p` → `v` (`p` still pastes), clipboard history `v` → `C`, screenshot `P` → `s`, store `s` → `S` only. Dropped: launcher `a` (use `l` or `Enter`), screenshot `P`. New: `y` also starts select mode. Beware: a leader `v` that used to open the clipboard history now pastes. Overrides in `[keys]` are by action name and keep working.

## [0.14.11] — 2026-10-13

### Added
- `tetron-wm screenshot [path.png]` saves a PNG of the whole composited screen, for kmscon and bare-VT use where no host screenshot tool exists. Needs an attached client. Glyphs come from an installed Terminus PSF console font (`fonts-terminus`); block, quadrant, braille and sextant cells are drawn exactly, icon glyphs the font lacks show as `?`. Also on the leader key `P` and launcher → tetron-wm → Screenshot (saved to `screenshot_dir`, default `~/Pictures` or `$HOME`).

### Fixed
- Cancelling a Shutdown/Restart/Exit confirmation no longer pops the retired Exit/Restart/Shutdown dropdown in the top-right corner; cancelling the forget-system dialog or the Add Remote form no longer shows it either.

## [0.14.10] — 2026-10-13

### Fixed

- Saving the config no longer wipes your comments or reverts hand edits. The app now writes only the keys it changed into the existing `config.toml`, keeping comments, key order, commented-out blocks and unknown keys, and a hand edit to another key survives even while the daemon is running. Nothing is written when nothing changed (the theme message sent on every client attach and idle Settings clicks used to rewrite the file), the write is atomic, and the previous file is kept once per session as `config.toml.bak`.
- A `config.toml` with a syntax error is no longer overwritten with defaults at the next save; the error is logged and the file left alone until it parses again.

### Changed

- Desktop icon positions and recent working directories moved from `config.toml` to `~/.local/share/tetron-wm/state.toml`. Old values are migrated once and removed from the config, which is now only what you set. The Settings panel can no longer revert them.
- `tetron-wm --help` lists the `theme` default as `newmoon`.

### Added

- Clipboard popover has a **[Select]** button that starts select mode with the mouse (same as `Ctrl+Space x`), and clicking the `SELECT` marker in the menubar cancels it.

## [0.14.9] — 2026-10-13

### Fixed

- Live terminal colors now work with theme files: the daemon sends the resolved background and foreground to the app server instead of a theme name the app server could not look up (it scans the themes dir only once, at start, so a theme file added later silently fell back to midnight). No protocol change; 0.14.8 app servers keep working.

## [0.14.8] — 2026-10-13

### Added

- Live terminal colors: `terminal_bg`, `terminal_fg` and the desktop theme now apply to running apps without an app-server restart (new `SetColors` request, apphost protocol v4; older app servers keep their start-up colors, and Settings says so). Switching the theme now recolors terminal contents immediately too.
- Settings → Terminal: color presets (follow theme, dark, light, black, solarized dark/light, gruvbox dark, nord, dracula, green/amber phosphor), hex or named-color entry for background and foreground, and a Preview / Save / Revert flow (a preview is never written to disk; closing Settings mid-preview reverts it).
- Settings panel surfaces more keys: Natural scroll (Windows), Icon style and Desktop icons (Appearance), Expire entries after and Max item size (Clipboard). The Settings window is taller to fit.
- Default theme is now `newmoon` (built into the binary; a `newmoon.toml` in the themes dir still overrides it). Configs that set `theme` are unchanged.
- Built-in default wallpaper (70 KB, embedded): used when the default `wallpaper.jpg` is not on disk, so a fresh install has a wallpaper with no setup (still needs `chafa`).
- Network tray item: the label is `wifi` (with signal bars) on a WiFi link or `net` on any other link, never the SSID. The popover shows the SSID, the IP and interface of the default route (click copies the IP), `Offline` when there is no link, and an `Open` row (`wlctl`, `nmtui`, `iwctl`, else `ip -br addr`; macOS `networksetup`/`ifconfig`). The item now also appears on wired-only hosts.
- Battery popover shows time left / to full, and its `Open` row falls back from `jolt` to `upower` (first battery device) then `pmset`.
- Bluetooth popover `Open` row: `bluetuith`, else `bluetoothctl`, else `blueutil --paired` (macOS).
- `[tray_tools]` config table: override or disable the `Open` command per tray item (`cpu`, `mem`, `battery`, `bluetooth`, `network`); first installed candidate wins, `hold:` keeps one-shot output open.
- `web_home` config key (default `https://lite.duckduckgo.com/lite/`): the start page for text browsers launched with no URL.

### Changed

- Menubar tray popovers gain an action row that opens a real tool in a window: CPU offers `htop` (or `top` when htop is absent), Memory offers `free -h` (or `vm_stat` on macOS, held open until Enter), Battery offers `jolt` when installed. With no tool available the popover is unchanged. The WiFi label is truncated to 6 characters.
- Bluetooth tray glyph in the ascii and emoji icon styles is now ≋ (U+224B) instead of ⏻, which read as the power symbol and is missing from most monospace fonts; DejaVu Sans Mono covers ≋.
- Windows no longer draw a left or bottom border: content now reaches the left edge and the bottom row, reclaiming a column and a row. Resize is by the right edge (including the bottom-right corner) only.

### Fixed

- Launching w3m with no URL (launcher > Web > w3m, or `tetron-wm launch w3m`) opened and closed a window instantly because w3m prints its usage and exits; it now opens `web_home`. Catalog entries can opt in with `"needs_url": true`.

## [0.14.7] — 2026-10-11

### Added

- **Clipboard manager.** A history of everything copied (app OSC 52 stores, Ctrl+Shift+C, mouse selections, the CLI, the desktop clipboard), saved to `~/.local/share/tetron-wm/clipboard-history.jsonl` (0600; switch off with `clipboard_persist = false`). Menubar clipboard segment with a popover (filter, paste, copy, pin, delete, pause; mouse and keyboard), leader `v`, launcher entry, Settings → Clipboard.
- OSC 52 clipboard **reads** are answered (`clipboard_osc52_read`), so apps such as vim's osc52 package can paste. Apphost protocol v3 (additive, no forced restart).
- `tetron-wm clip copy|paste|list|clear|pin|delete|copy-file|setup-mc`, and `xclip` / `xsel` / `wl-copy` / `wl-paste` shims on the PATH of launched apps when there is no display (`clipboard_shims`).
- `clipboard_fake_display` (opt-in): a dummy `WAYLAND_DISPLAY` for launched apps on a console so Neovim picks the clipboard shims.
- **Select mode** (leader `x`): a one-shot mode where the mouse is not passed into apps, so text can be selected out of w3m, carbonyl or vim without relying on Shift (which most desktop terminals intercept). A `SELECT` marker shows in the menubar. The Help overlay (and `--help`) has a Clipboard section explaining how to copy text out of w3m, carbonyl or vim.
- GUI clipboard bridge for X11 (`xclip`) and Wayland (`wl-clipboard`): `clipboard_gui_bridge`.
- Pastes are bracketed when the app enables bracketed paste (multi-line text no longer runs line by line in a shell). Leader `c` / `p` copy and paste on terminals that cannot send Ctrl+Shift+C/V.

## [0.14.6] — 2026-10-11

### Added

- Suite installer (`contrib/install-tetron-wm-suite.sh`): setup menu and `--profile gui|console|appliance`; the console step is split into `--console`, `--vt N` (default 1), `--autologin` and `--autostart`, each also asked interactively; kmscon defaults off on a desktop machine; idempotent re-runs; `--uninstall` (and `--purge`) and `--dry-run`.
- Launcher keyboard triggers: leader then `l` or Enter (alongside `a`), and bare Enter or Space on an empty desktop (no window focused). Esc never opens anything.
- `leader` and a `[keys]` table in `config.toml` remap the leader chord and every leader action (`launcher = ["l", "enter"]`). Listed in `tetron-wm --help`.
- `tetron-wm --help` lists commands, every `config.toml` key with its default, and all environment variables. A test keeps the key list in sync with the `Config` struct.
- Launcher > tetron-wm > Help opens the keyboard-shortcut overlay.

### Fixed

- The shortcut overlay (Ctrl+Space, `?`) is scrollable (arrows, PgUp/PgDn, Home/End, j/k); lower rows were unreachable on short terminals.
- The Exit / Restart / Shut Down confirm dialog and the forget-system dialog are keyboard-operable: Enter or `y` confirms, Esc or `n` cancels (a hint is shown in the dialog).
- Spotlight (Ctrl+Space, Space) and tall launcher menu panels now scroll to keep the highlighted row visible; previously rows past the 8th (Spotlight) or past the screen edge (menu) could be selected but never seen.

## [0.14.5] — 2026-10-08

### Changed
- **Truecolor is auto-detected under kmscon.** kmscon renders truecolor but sets
  `TERM=xterm-256color` with no `COLORTERM`, so env detection alone downsampled
  subtle themes. tetron-wm now also detects kmscon by walking `/proc` up the
  parent chain (the client runs under the kmscon process) and enables truecolor
  automatically — no config needed. The explicit `truecolor` config key / env
  override still wins.
- **Default install dir is now `/usr/local/bin`** (was `~/.local/bin`), so the
  binary is system-wide and already on `PATH`. `install.sh` escalates with
  `sudo` when the target needs root; set `TETRON_WM_BIN_DIR` for a no-sudo
  install into your home. The in-app updater installs to wherever the running
  binary lives, so a `/usr/local/bin` install updates in place (prompting for
  `sudo` in the update window).

### Added
- **One-shot suite installer** (`contrib/install-tetron-wm-suite.sh`, with a
  TLDR in the README). A single prompted `curl | bash` that optionally installs
  tetron-wm, seeds `~/.config/tetron-wm/` (config.toml + themes/ + wallpapers/),
  installs kmscon, and sets up tty1 autologin into the desktop. Every step is
  opt-in; the tty1 step is off by default, confirmed, and prints how to undo it.
  `-y` takes the defaults; `--all -y` builds the full console appliance.

### Fixed
- **Backspace erases in tetron-wm's own text fields under kmscon / the Linux
  console.** Those consoles send the Backspace key as `Ctrl-H` (0x08), not DEL
  (0x7f)/`KeyCode::Backspace`, so the Settings wallpaper box, window rename,
  launcher search, Add-Remote form, etc. never erased (the keystroke fell
  through unhandled). The client now normalizes `Ctrl-H` to Backspace for its
  own key routing, while the app-passthrough path keeps the raw key so `Ctrl-H`
  still reaches shells/apps (which already treated it as erase — hence shells
  were unaffected). Terminals that send DEL were always fine.
- **Window move/resize work under kmscon (and any terminal that reports
  button-less drag motion).** tetron-wm keyed titlebar-move / edge-resize on
  crossterm's `Drag` event, which only fires when a motion carries the held
  button. kmscon's mouse reports motion during a drag as a plain `Moved` with
  no button, so drags never started. The client now tracks the left button
  itself (via the existing pointer grab) and treats button-less motion while
  held as a drag — for chrome and for in-app drags. Also types the `ioctl`
  request constants per libc so the crate builds for the musl (static) target.
- **Suite installer no longer aborts the kmscon step on an Enter-through run.**
  A "yes" to the suite's "Install kmscon?" prompt now carries through to the
  kmscon installer (passes `-y`) instead of hitting a second, No-default
  "Proceed with the source build?" prompt that an Enter would decline. The
  kmscon script now also logs that it is building from source under `-y`
  instead of proceeding silently.
- **kmscon source build no longer dies on Debian bookworm / LMDE 6's old
  meson.** The maintained fork needs meson >= 1.1 but those ship 1.0.1;
  `install-kmscon.sh` now detects a too-old meson and bootstraps a newer one
  into a throwaway venv for the build (ninja from apt is new enough).
- **tty1 launch snippet now uses the binary's absolute path and prepends
  `~/.local/bin` to PATH.** The login profile runs before the interactive rc,
  so a bare `tetron-wm` could be missing from PATH at login and drop you to a
  shell instead of the desktop.
- **tty1 autologin now sets `TERM=xterm-256color`, not `$TERM`.** In a systemd
  unit `$TERM` expands to the console's `linux`, so the desktop came up with no
  truecolor and the mouse fell back to gpm (coarse, laggy). The suite's tty1
  step now hardcodes `xterm-256color` and disables the now-redundant `gpm`
  under kmscon; the bare-console setup doc is corrected to match.
- **Console launch snippet detects kmscon instead of testing `tty = /dev/tty1`.**
  kmscon runs the login shell on a pseudo-terminal, so the old `tty1` test was
  always false under kmscon and the desktop never started (the login shell just
  sat at a prompt). The snippet now walks the process tree up to `kmscon` (and
  still accepts a raw VT1), excluding SSH logins.
- **Appliance forces `truecolor = true` in config.toml.** kmscon supports
  truecolor but does not set `COLORTERM`, so auto-detection downsampled subtle
  themes. The suite's tty1 step now sets the `truecolor` config key.
- **kmscon source build now builds `main`, not the latest release tag, and
  enables mouse.** The newest tagged releases (kmscon v9.1.0 / libtsm v4.3.0)
  predate the mouse-report passthrough, so a tag build gave truecolor but no
  mouse — under kmscon the login shell is on a PTS where gpm cannot help, so
  there was no mouse at all. `install-kmscon.sh` now builds the maintained line
  from `main` (what Debian ships as kmscon 10 / libtsm 4.7.1) and enables the
  (default-off) `mouse` option in `kmscon.conf`. It also **wipes kmscon's module
  dir before reinstalling**: the module set differs between versions (9.1.0 had
  `mod-bbulk.so`/`mod-pixman.so`, `main` does not), and a stale leftover made the
  new kmscon fail with `undefined symbol: uterm_display_blit` and SEGV on
  startup — which silently fell back to the kernel getty (no truecolor/mouse).

## [0.14.4] — 2026-10-08

### Fixed
- **Settings → Appearance no longer freezes when editing the wallpaper
  filename.** With the Wallpaper-file text box open, mouse clicks were swallowed
  and every row went dead, so a mouse-driven user had no way to close it and the
  panel looked frozen. A click now dismisses the box (committing the typed
  filename, or cancelling the Apps add-form), just like clicking away.
- **A wedged `chafa` can no longer hang the whole UI.** The image-wallpaper
  render shelled out to `chafa` with inherited stdin and no timeout, on the
  daemon's input/render loop; now it runs with stdin closed, its output drained
  on a thread, and an 8-second hard timeout (then killed, with a log line).

### Added
- **Desktop icon-label scrim is configurable.** The dark backing drawn behind
  desktop icon glyphs and labels over a wallpaper is now set by `desktop_scrim`
  in `config.toml` (a color, or `"none"`/`"off"` to turn it off so labels sit
  directly on the wallpaper); unset keeps the default semi-transparent black.
  **Settings → Appearance** gains an **Icon label scrim** on/off toggle. Only
  applies over a wallpaper; the solid desktop is unchanged.

## [0.14.3] — 2026-10-07

### Added
- **Image wallpaper, configurable (v1).** Set `wallpaper = "<path>"` in
  `config.toml` to put an image behind your windows. The path may be absolute,
  `~`-relative, or relative to the config dir (a `wallpapers/` subdir is checked
  first, then the config root), so a bare filename means "next to your config".
  The image is rendered to colored cells via `chafa`, so it works on any
  terminal including a bare kmscon console. **Settings → Appearance** gains a
  **Wallpaper** on/off toggle (`wallpaper_enabled`) and a **Wallpaper file** text
  box: drop an image in `~/.config/tetron-wm/wallpapers/` and type its filename
  (the panel shows that path as a reminder). If `chafa` is missing or the image
  can not be read, the desktop stays solid and the reason is logged. The
  `TETRON_WM_WALLPAPER` env var still overrides the config for quick testing.
  `install.sh` now installs `chafa` as an optional dependency.
- **`install.sh` installs a Symbols Nerd Font** (the glyphs `icon_style = "nerd"`
  draws) as an optional dependency: a brew cask on macOS, and on Linux the
  "Symbols Only" release dropped into `~/.local/share/fonts` (no sudo) so
  fontconfig uses it as a glyph fallback in kmscon and most terminals.

## [0.14.2] — 2026-10-06

### Changed
- **Open windows now live in a top-panel taskbar; the bottom dock is gone.** The
  menubar row carries the taskbar of open windows (same-app grouping, a
  drop-down group chooser, and a colored letter badge per app), with a `+`
  new-shell button just right of the ✦ assistant. Pills show full labels, then
  shrink to badge-only, then collapse to a trailing `…+N` overflow marker under
  width pressure so they never collide with the tray (taskbar scroll is a
  planned follow-up). Retiring the bottom row gives every window one more line
  of screen. Right-click a pill for its context menu (minimise / maximise /
  close / reset size), which now drops down from the bar.
- **Power actions moved into the launcher.** The top-right host-name button is
  gone; the launcher's bottom section now holds **Systems**, **Exit**, **Restart**,
  **Shutdown** (Systems opens a top-left popover; the others open their confirm
  dialog). Reuses the existing power/systems flows.
- **Volume sits in the far-right corner** of the menubar (past the clock), flush
  to the screen edge — a fixed, eyes-free spot to scroll to change volume. Its
  level is zero-shift padded so changing digits (5 → 100) never nudges the other
  segments.
- **The menubar clock shows the time only** (`HH:MM`); the date/day live in the
  calendar popover (one click on the clock).
- **Tray drop-priority** sheds CPU → Mem → Battery → Bell → Tetron → Wi-Fi →
  Bluetooth under width pressure; the clock and volume are always kept.
- **Renamed from `tuiui` to `tetron-wm` (breaking).** This is a fork of upstream
  `jaylfc/tuiui`; sharing the name let installs and the in-app updater collide
  with upstream. The binary, crate, config dir (`~/.config/tetron-wm`), state dir,
  log, socket, service unit (`tetron-wm-apphost`), `TETRON_WM_*` env vars, and
  release assets (`tetron-wm-<target>.tar.gz`) are all renamed. Existing installs
  must be reinstalled; config/service paths do not migrate automatically.
- **Menubar launcher button now reads `tetron`**, not the full binary name.
- **The theme now applies to every surface.** Terminals, the launcher, the file
  manager, desktop icon labels, the Store, Settings, and the Activity Monitor all
  read the active theme instead of a hardcoded midnight palette, so theme switches
  (and the pastoral theme) are no longer skin-deep.
- **Finer window borders** — a thin green line instead of a wide white band.
- **No default desktop pins** — the desktop shows only the real contents of
  `~/Desktop`; add pins via `[[desktop_pins]]`.
- **The file manager opens in list view by default** (was the icon grid). The
  grid view's fallback glyph now sits just above the label instead of floating
  high in the tile.

### Added
- **Scroll the wheel over the Volume tray segment to change the system volume**
  (up = louder, ±5 per notch), instead of it falling through to window scrollback.
  Works regardless of which window is focused (the menubar row is treated as
  chrome, so a focused Store/Files/Logs no longer swallows the wheel there).
- **Choose truecolor vs 256-color** — a `truecolor` config key (and
  `TETRON_WM_TRUECOLOR=1/0` env override) forces 24-bit color on or off. Auto-
  detection only enabled truecolor for known terminals or when `COLORTERM`
  advertised it, so terminals that do truecolor but set `TERM=xterm-256color`
  without `COLORTERM` fell back to the 256-color palette — which quantized the
  subtle themes (nord → teal/navy, dracula) into the wrong colors. Env wins over
  the config key, both win over auto-detection and the graphics probe.
- **File-based themes.** Drop a `*.toml` in `~/.config/tetron-wm/themes/` (or set
  `theme_dir`) and it appears everywhere a built-in does — Settings → Appearance,
  the power-menu remote form, `tetron-wm theme <name>`. A file is a flat table of
  the palette fields → `#rrggbb` / `#rrggbbaa` (alpha) / named color, with optional
  `name` and `base` (a built-in to inherit unset fields from); a file named after a
  built-in overrides it. `tetron-wm theme --dump <name>` writes a built-in out as an
  editable starter; `--list` prints every theme name. Malformed files are skipped
  and logged; low-contrast themes are warned about (never rejected) so a user theme
  cannot silently reproduce the red-on-green button bug.
- **Pastoral theme** — a fifth, and first light-appearance, palette
  (`theme = "pastoral"`, or cycle it in Settings → Appearance): paper wallpaper,
  black-on-white terminals, light panels, tetron-green highlights. (Named for the
  palette, not its brightness, so the name does not clash with a theme's
  light/dark `appearance`; `theme = "light"` still works as a deprecated alias.)
- **`terminal_bg` / `terminal_fg` config keys** — decouple terminal colors from the
  desktop theme (hex or named color); unset = follow the theme.
- **`icon_style` config key** — picks the file-type icon glyphs used where the
  graphical (Kitty) icons can't render (kmscon, a bare VT, plain SSH): `ascii`
  (default; BMP geometric shapes that render in every font and take the theme
  color), `nerd` (Nerd Font glyphs — needs a Nerd Font installed), or `emoji`.
  Previously the file manager and desktop always used emoji, which showed as
  tofu on a console.

### Fixed
- **The menubar tray glyphs now follow `icon_style`.** Volume, battery, and the
  bell used hardcoded color emoji (🔇/🔉/🔊, ⚡/🔋, 🔔) regardless of the icon
  style, so they clashed with the ascii/nerd file icons (and showed as tofu on a
  console). All tray indicators (CPU, memory, battery, volume, bluetooth, network,
  bell) now resolve through the same `icon_style` set — BMP shapes under `ascii`,
  Nerd Font glyphs under `nerd`, emoji under `emoji`.
- **Desktop icon glyph sits just above its label** — the no-graphics fallback
  glyph was stranded high in the tile (centered in the image area); it now sits at
  the bottom of the icon rect like the file manager's grid view.
- **Dragging a mouse-reporting app's window (e.g. tetron-tui) works now.** The
  client routed each mouse event by the pointer's position in the *last frame's*
  app content rect, so dragging the titlebar downward "fell into" the app as the
  cursor crossed that stale rect before the window caught up — the window stuck,
  stalled, or only dragged upward (a plain shell window, which reports no mouse
  area, was unaffected). The client now takes a pointer grab on the button press:
  the whole drag goes to whatever the press landed on (chrome or app) until
  release, regardless of where the pointer wanders.
- **Window dragging is smoother in general.** Two more drag glitches fixed:
  (1) a window could stay "stuck" to the pointer after release — a lost release
  event left the drag active, and a no-button move now ends it (self-heal, as text
  selection already did); (2) fast vertical drags froze or dragged only one
  direction — the spurious-teleport guard dropped *any* half-screen step, now it
  only drops a big jump that lands on a screen edge (the real off-screen-fling
  signature), so fast mid-screen drags pass through.
- **Confirm-dialog buttons are readable now.** The destructive confirms (Close,
  Shut Down, Remove, the dangerous-launch Launch, Restart) drew red text on the
  green accent -- an unreadable red-on-green, especially on the pastoral (light) theme. They
  now use light text on a red fill (a proper destructive button); the benign
  Connect button and the calendar's "today" cell use light text on the accent.
- **Window rename triggers only on the title text now**, not anywhere on the
  titlebar, and clears any in-progress move/drag when it starts — so a
  double-click on empty titlebar space no longer accidentally starts a rename or
  leaves a stray, mispositioned titlebar behind.
- **Install/update now pull from the fork, not upstream.** `install.sh`, the in-app
  updater, and the Systems remote-installer pointed at `jaylfc/tuiui`, so a prebuilt
  install or a Settings → Updates run fetched upstream and dropped the tetron
  integration. All now target `tetronos/tetron-wm`.

## [0.14.1] — 2026-10-05

### Fixed
- **Tray "Open terminal" now works when a window sits under the popover.** The
  popover opened the native `tetron-tui` only when nothing was behind it; over
  an app window the click was swallowed as a text-selection on the window
  beneath and nothing launched. `mouse_select` runs before the tray router on
  `MouseDown` but did not treat an open tray popover as an overlay, so it
  claimed the click. The tray popover now counts as an overlay like every other
  modal menu.

## [0.14.0] — 2026-10-05

### Added
- `tetron-wm --version` (and `-V`) prints the version.

### Changed
- **Version scheme now tracks tetron core's minor.** Addons version as
  `0.<tetron-core-minor>.<patch>`; this release follows `tetron-proto 0.14.x`,
  so the jump from `0.2.14` to `0.14.0` is a scheme change, not 12 minors of
  feature work. Patch resets to 0.

## [0.2.14] — 2026-07-20

### Fixed
- **File-manager icons are now real desktop-style tiles.** 0.2.13's FM icons
  rendered as a squashed one-row smear: the Icon view's tiles were still the
  old 3-row (glyph + label) cells, so images were crushed into a single row.
  Tiles are now the desktop's proportions (icon area + centered label), role
  icons and thumbnails fill the tile without stretching, and render /
  hit-test / image placement all share the same geometry helpers so they
  can't drift. Glyph fallback matches the new layout.
- **The FM context menu is now a real right-click menu.** It used to open as
  a centered "Actions" dialog with one horizontal text line. It's now a
  compact vertical menu (Open / Rename / Copy / Cut / Delete / Get Info)
  anchored at the click (or the focused tile via keyboard), with clickable
  rows, hover/arrow-key highlight, click-outside-to-dismiss — and Esc now
  closes the menu instead of the whole Files window.

## [0.2.13] — 2026-07-20

### Added
- **File-manager icons now match the desktop.** The FM's Icon view renders
  the same role-icon image tiles as desktop icons (folders, text, code,
  archives, …) on Kitty-graphics terminals, instead of text glyphs; image
  files keep their real thumbnails. Glyph fallback elsewhere is unchanged.
- **Right-click in the file manager.** Right-clicking an entry raises the
  window, selects the entry, and opens the context menu (open / rename /
  delete / copy / …) — previously the menu was keyboard-only.
- **App variants in the catalog.** A catalog entry can declare launcher
  variants (extra entries emitted when the app is installed). First user:
  Claude Code ships a **⚠️ variant** running `--dangerously-skip-permissions`.
- **Launch-warning dialog.** Launcher entries can carry a `warn` message
  (the Claude ⚠️ variant does; your own `[[launcher]]` config entries can
  too): launching one opens a confirm dialog before anything spawns —
  Enter/`y` launches, Esc/`n` cancels.

### Fixed
- **The desktop now notices external changes to `~/Desktop`.** A folder or
  file created in a terminal or the file manager appears on the desktop
  within ~2 seconds (throttled mtime poll), instead of only after a reload.

## [0.2.12] — 2026-07-19

### Fixed
- **`tetron-wm launch <cli-tool>` no longer opens a window that instantly dies.**
  The v0.2.11 help-then-shell wrapper for catalog-tagged CLI tools only
  applied to the launcher menu / Spotlight / Store paths; the `tetron-wm launch`
  escape hatch (used by the AI assistant and scripts) still spawned the bare
  binary, which printed usage and exited. A bare `tetron-wm launch gum` now gets
  the same wrapper; passing args (`tetron-wm launch gum choose a b`) runs the
  command exactly as given.

## [0.2.11] — 2026-07-04

### Added
- **CLI tools get a proper launch path.** Some catalog apps are CLI tools, not
  persistent TUIs (himalaya, gum, freeze, khal, dust, …) — launching one used
  to open a window that printed an error or usage text and immediately died.
  A one-time audit flagged **52** such entries with a new `"cli": true` catalog
  field; they now show a **`CLI` tag** in the launcher (menu + Spotlight) and
  the Store, and launching one opens a shell that prints the tool's `--help`
  first, then drops to your interactive shell with the tool on `$PATH` — see
  the commands, then use them. `requires_cwd` still applies (the shell starts
  in the picked directory), and user config can set `cli = true` on custom
  entries too.

### Fixed
- **Activity monitor now shows the command/args of local app sessions.** An
  `Any`-downcast through `Box<dyn AppHost>` could never match the concrete
  host type, so the cmd column was always blank; it now uses the `AppHost`
  trait's own `launch_cmd`.

## [0.2.10] — 2026-07-04

### Fixed
- **Installing and self-updating no longer break when GitHub rate-limits the
  API.** `install.sh` resolved the latest release through the unauthenticated
  `api.github.com` REST endpoint, which is capped at 60 requests/hour per IP.
  Once that budget is spent GitHub answers **403**, and the script reported it
  as `no published release yet` before falling back to a slow `cargo install`
  source build — so `curl | sh` appeared to say the project had no releases,
  and the in-app **Update & Reload** silently dropped into a multi-minute build
  that looked hung (the long-standing "update from Settings gets stuck"
  report). Both now resolve the tag from the web redirect
  `github.com/OWNER/REPO/releases/latest` → `.../releases/tag/vX.Y.Z`, which
  isn't subject to the API rate limit, and only fall back to the REST API if
  that redirect can't be parsed. Settings' "check for updates" uses the same
  path, so a spent API budget no longer shows a false "Couldn't check
  (offline?)".

## [0.2.9] — 2026-06-13

### Changed
- **The debug log now survives a reload, and records the version + binary** of
  every daemon start. `dbg_init` previously *truncated* `~/tetron-wm-debug.log` on
  each daemon startup — so an in-app update that reloaded the daemon wiped its
  own trace, leaving the log useless for diagnosing update failures. It now
  appends a richer banner (`v<version>, git <sha>, exe <path>`) and the reload
  → respawn seam is logged on both sides (`daemon: reload — exiting…`,
  `client: daemon reload — …respawning`, `daemon: spawning <exe> --daemon`).
  An update attempt now leaves a complete, persistent trace: the install
  steps, the reload, and the **post-update version** in the next banner — so a
  "version never changed" failure is finally visible in one log.

## [0.2.8] — 2026-06-13

### Added
- **Switchable assistant agent**: Settings → Assistant now has an **Agent** row
  that flips the ✦ panel between the two supported CLIs — **opencode** (default)
  and **hermes**. The choice is stored in `assistant_command`, so an existing
  config that points at one of them is reflected in the switch (and a
  hand-edited `assistant_command` can still name any binary).

## [0.2.7] — 2026-06-13

### Fixed
- **In-app update could "succeed" without changing the running version**: the
  updater reloads by running a bare `tetron-wm reload`, but it runs in a
  non-interactive `sh -lc` whose PATH may not include the install dir
  (`~/.local/bin` is added by interactive shell config, not a login `sh`). When
  `tetron-wm` wasn't found, `install.sh` still wrote the new binary but the daemon
  never restarted onto it — so the version never moved and the update appeared
  to fail every time. The updater now reloads via the **absolute path** of the
  freshly-installed binary (`{install_dir}/tetron-wm reload`), removing the PATH
  dependency.

### Changed
- **The updater now logs to `~/tetron-wm-debug.log`**: the in-app update runs in a
  window whose output was otherwise lost. Update checks, the install request,
  and each install step (install.sh / cargo fallback / reload / failure) now
  leave breadcrumbs in the debug log, so a failed update is visible in the log
  users paste.

## [0.2.6] — 2026-06-13

### Added
- **Dock right-click context menu**: right-click a dock pill for Minimise /
  Maximise / Close / Reset size. Grouped pills target the group's focused
  window (else the first); Close routes through the usual confirm dialog;
  Reset re-centres the window at half the work area — the rescue hatch for a
  stranded or mis-sized window. Render and hit-testing share the same geometry
  fns, and the menu y-clamps so it stays on-screen (and clickable) on very
  short terminals. Ported from the `dev` branch (#11, hardened in #20).

### Changed
- **Activity-monitor / apphost follow-ups**: `tetron-wm ps` and `tetron-wm kill-app`
  now drain the on-connect roster (and any queued events) before matching the
  `AppList` reply, via a shared `fetch_app_list()` helper; `kill-app all` is
  safe-by-default (only reaps already-dead apps — live apps need an explicit
  id). The apphost protocol gains an optional `pid` field on
  `HostEvt::Spawned` (PROTO_VERSION → 2, additive, `MIN_COMPAT` unchanged) so
  the daemon's `RemoteAppHost` can fill the activity panel's `pid` column, and
  it now stashes each spawn's command + args so the panel shows real data in
  normal daemon mode. Re-landed from the stale `#16` branch onto current
  `main` (keeping main's newer visibility-gated `refresh_activity`).

## [0.2.5] — 2026-06-13

### Fixed
- **Update loop on the `main` channel**: the v0.2.4 release binaries were built
  from the pre-bump commit and reported their version as `0.2.3`, so the in-app
  updater saw a perpetual "update available" (`0.2.3 → 0.2.4`) that installing
  could never settle. Re-released as 0.2.5 (identical code) built from the
  correct commit. The release workflow now fails if the release tag and the
  `Cargo.toml` version disagree, so a version-skewed release can't ship again.

### Changed
- **Releases cut themselves on a version bump**: merging a `Cargo.toml` version
  change to `main` now auto-tags and publishes the release (no tag push
  required), alongside the existing tag-push and manual `workflow_dispatch`
  paths.

## [0.2.4] — 2026-06-13

### Fixed
Robustness fixes from a code review of the networked seams — these had landed
on the `dev` branch but never reached `main`, so they were absent from the
0.2.x releases. Ported to `main`:
- **Log-copy could crash the daemon**: copying a large (>200 KB) log whose
  non-ASCII bytes straddled the tail cut sliced a string mid-UTF-8 and panicked.
  The cut now advances to a char boundary first.
- **Apphost reader resilience**: a single corrupted/blank protocol line used to
  tear down the whole apphost connection (dropping every window's frame stream);
  `recv` now logs-and-skips a bad line while still propagating genuine IO errors.
- **Updater branch validation**: a hand-edited/typo'd `update_branch` flowed
  into a shell command and a URL; it's now sanitized to a git-safe charset and
  falls back to `main`.
- **Control-socket lock resilience**: `apply_ctl` no longer holds the queue lock
  across `core.apply` (which could block the control thread), and both lock
  sites recover a poisoned lock so one panic can't wedge `tetron-wm launch/tile/
  theme/msg`.
- **Remote file-manager freeze bounded**: tightened SSH `ConnectTimeout` (4→3s)
  and the frequent navigation ops (list/home → 5s) so an unreachable saved
  system is a brief hitch, not a multi-second freeze.

## [0.2.3] — 2026-06-13

### Fixed
- **In-app update could land in a shadowed binary**: when the fast path
  (`install.sh`) failed — e.g. a brief network blip or racing a release's
  asset upload — the updater fell back to `cargo install --git`, which writes to
  cargo's default `~/.cargo/bin`. If that differs from the dir of the running
  binary (e.g. a release install in `~/.local/bin`), the rebuilt binary landed
  in a `$PATH`-shadowed location and the update silently appeared to do nothing.
  The cargo fallback now targets the running binary's own `bin/` dir via
  `--root`, so both update paths replace the binary the user actually runs.

## [0.2.2] — 2026-06-13

### Changed
- **Assistant standardised on opencode**: the ✦ assistant now runs a single
  agent CLI — **opencode** (model-agnostic, MCP-extensible) — instead of a
  six-framework menu. The per-framework machinery is gone (Claude Code / Kilo /
  Hermes / OpenClaw / smallcode plumbing, the `CLAUDE.md` / `HERMES.md` /
  `knowledge/*.md` stamping, the smallcode `.env` and OpenClaw workspace pointer,
  and the Settings framework picker); the briefing is stamped once as `AGENTS.md`.
  `assistant_command` in config.toml still overrides the binary, and broader
  OS/computer-use control is added via MCP servers in opencode's own config.
  Migration: if you had `assistant_command` pinned to `hermes` or `openclaw`,
  add their TUI launch arg to `assistant_args` (`["--tui"]` / `["tui"]`) — the
  per-framework default arguments are no longer applied.

### Added
- **Revoke SSH key when forgetting a system**: the ✕ in the Systems menu now
  opens a confirm with an opt-in *"Also revoke this PC's key on &lt;host&gt;"*
  toggle. When checked, removing the system also strips this machine's public
  key from that remote's `~/.ssh/authorized_keys` (the inverse of the key copy
  that adding it performed). Exact full-line match only (never touches other
  keys), across all your local identities; it rewrites the file in place inside
  `~/.ssh` (preserving its `0600` perms and SELinux context) and keeps a
  `.tetron-wm.bak`. Best-effort on a background thread — an offline host never blocks
  the removal or the UI, the local forget always succeeds, and any remote-side
  failure is logged rather than silently assumed done.

### Fixed
- **Activity Monitor refresh while hidden**: the per-frame app snapshot was
  still running when the Activity panel was open but **minimized** (or hidden in
  simple mode), so the window-drag stutter could persist in those states. The
  refresh now also requires the panel to be visible.
- **Update check no longer offers downgrades**: the main-channel version
  comparison was a plain string compare, so a local build *newer* than the
  latest release (mid-release-cut, or a dev/source build) showed a bogus
  "update available → older version". It now compares release version numbers
  (`major.minor.patch`) and only offers a strictly-newer release; an
  unparseable release tag reports "couldn't check" instead of guessing.

## [0.2.1] — 2026-06-13

### Added
- **Activity Monitor** (Ctrl+Space → A, or `@activity` in the launcher): a
  live, auto-refreshing table of every app the apphost is hosting (id, pid,
  command, age, dimensions, state) with kill-app controls and an Enter/y vs
  Esc/n confirm for live apps. Also `tetron-wm ps` and `tetron-wm kill-app <id|all>`
  CLI subcommands that work from any terminal or SSH session.

### Fixed
- **Window dragging stutter**: moving (or resizing) a floating window felt
  sticky and jerky once a few apps were open. The activity monitor's row
  refresh was running every frame even while its panel was closed, and each
  pass cloned every hosted app's full terminal grid just to read its size —
  stalling the render loop mid-drag. The refresh now does nothing unless the
  Activity Monitor window is actually open.
- **Update loop on the main channel**: "Check for updates" compared the
  installed build against the tip of the `main` branch, but the main channel
  installs the latest prebuilt *release*. Any commit landed on `main` after the
  last release showed a permanent "update available" that re-installing the
  same release could never clear. The check now compares the installed version
  against the latest release tag — matching what `install.sh` installs — and
  reports it as versions (`v0.2.0 → v0.2.1`) instead of commit hashes. The dev
  channel still tracks the branch tip and shows short commit hashes.

## [0.2.0] — 2026-06-10

The "desktop, networked" release: switch between machines, an AI copilot, and
a lot of polish.

### Added
- **Systems switcher** (power menu → Systems): saved machines with live ●/○
  reachability dots; **Add Remote** transfers an SSH key, installs tetron-wm + gpm
  + your terminal's terminfo on the remote, syncs your systems list, and
  connects; per-system themes; drop back to the local desktop when the remote
  session ends.
- **AI assistant** (✦ menubar button): a persistent chat panel — or a floating
  window (**Settings → Assistant**) — running any of six agent frameworks
  (Claude Code, opencode, smallcode, Kilo, Hermes, OpenClaw). Instructions live
  in the repo `agent/` pack, stamped into the agent's forced working directory
  in every convention the CLIs read. The agent can drive the desktop
  (`tetron-wm launch/tile/theme/msg`), read the logs, fix tetron-wm and open PRs, and
  operate across your saved machines over ssh/scp.
- **Menubar clock + calendar**: date+time, click for a month calendar with
  month navigation and `khal` events.
- **Notifications**: a background app's bell rings a dock attention dot + a 🔔
  tray popover (click to focus); apps' OSC-52 copies are forwarded to the host
  clipboard.
- **Remote files**: browse saved systems over ssh in the file manager; copy
  between machines with Ctrl+C/Ctrl+V (background `scp`, `-3` for remote↔remote).
- **Logs viewer** (launcher → tetron-wm → Logs): tails `~/tetron-wm-debug.log`; `c`
  copies it to the host clipboard via OSC 52.
- **Scrollback in app windows**: the mouse wheel scrolls a PTY window's history;
  any keystroke snaps back to the live bottom.
- **Battery** tray segment (Linux sysfs / macOS `pmset`).
- **Control CLI**: `tetron-wm launch`, `tile`, `theme`, `msg` drive a running
  desktop from any shell (also the assistant's control surface).
- **Updates channel switcher** (Settings → Updates): track `main` (fast
  prebuilt releases) or a `dev` branch (built from source).
- **Update safety net**: updates never kill running apps today (the app server
  is a separate process the reload doesn't touch, and the wire protocol is
  skew-tolerant by construction) — but if a future update ever *must* break
  that protocol, a safety dialog now appears after the reload: it warns that
  restarting the app server will close the user's N apps, and offers
  **Keep apps** (save your work first; restart later from a row in
  Settings → Updates) or **Restart app server**. Armed by bumping
  `MIN_COMPAT` in `apphost/proto.rs`; dormant otherwise.

### Changed
- The in-app updater now installs the **prebuilt latest release** by default
  (a download, not a source compile), falling back to `cargo install`; it
  reopens Settings on the Updates screen after the reload instead of vanishing.
- Add Remote / reconnect copies the local terminal's terminfo to the remote and
  always falls back to `xterm-256color`, fixing "cannot find terminfo entry for
  'xterm-ghostty'" (and the same for Kitty and other modern terminals).
- Dependencies refreshed to current: crossterm 0.29, portable-pty 0.9,
  sysinfo 0.39, toml 1.1, infer 0.19. Minimum supported Rust is now **1.95**
  (declared via `rust-version` in Cargo.toml).

### Fixed
- Settings' "Check for updates" / "Update & Reload" now respond to **mouse**
  clicks, not only the keyboard.
- The updater window auto-closes after a successful reload.
- Clippy is clean across all targets.

## [0.1.0]

Initial development series: floating windows, persistent daemon/thin client,
app store, settings, theming, menubar tray, grid tiling, native image layer,
file manager, desktop icons, cascading launcher, apphost/frontend split with
live reloads, mouse passthrough, simple view mode, dock grouping, bare-console
(gpm) mouse, apphost service, terminal office suite.
