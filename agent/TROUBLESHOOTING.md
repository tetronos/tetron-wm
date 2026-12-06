# Troubleshooting & fixing tetron-wm

## First stop: the log

`~/.local/state/tetron-wm/debug.log` — always on, timestamped (ms since epoch), rotated at 4 MiB into `debug.log.1` .. `.3` (16 MiB kept). `log_level` in config.toml (`error`, `warn`, `info`, `debug`) sets how much; `TETRON_WM_DEBUG=1` forces `debug` for one run.
Every subsystem traces here: app launches, installs, ssh/scp transfers,
system switches, notifications, theme changes. `tail -100` it before
theorising. The user can also open it in-app (launcher → tetron-wm → Logs) and
copy it to their clipboard with `c`.

## Common problems

- **App won't install from the Store**: the install runs in a visible shell
  window — read its output. Usually a missing toolchain (Go/Rust/Node/Python);
  the Store offers to install toolchains, or install via the package manager.
- **App needs models/providers configured** (AI agents like opencode, aider):
  they have their own config/onboarding — run their setup in a
  shell window and follow their docs. The Store's detail pane shows a setup
  tip for these apps.
- **Garbled rendering**: ask the user to resize the terminal once (forces a
  full re-baseline) or run `tetron-wm reload`. If it persists, collect the log.
- **Remote system unreachable**: check the Systems menu dot, then
  `ssh -o BatchMode=yes <target> true`; "Permission denied" means the key
  isn't installed — re-run Systems → Add Remote.
- **Mouse doesn't work on a bare Linux console**: gpm must be running
  (`sudo systemctl enable --now gpm`).
- **Where is the console? / tetron-wm does not start at boot**: on TetronOS and
  suite installs the tetron console is Ctrl+Alt+F3 (vtium, or kmscon when vtium
  fails), F4 and F5 are more users' logins, and Ctrl+Alt+F1 is a plain rescue
  login. With a desktop (lightdm, gdm, sddm) enabled, its login shows at boot
  instead; `tetron-wm console boot status` says which, and `sudo tetron-wm
  console boot console` (or `desktop`) changes it. Automatic login:
  `tetron-wm console autologin status`, `sudo tetron-wm console autologin on
  NAME` or `off`. Both apply at the next boot or login prompt.

## Fixing tetron-wm itself

See "Working on the suite's code" below: clone into the code folder, fix on a
branch with a regression test, run your own build, reload. Released fixes
reach the user through Settings → Updates.
