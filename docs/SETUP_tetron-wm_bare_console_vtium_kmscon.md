# Setup: tetron-wm on a bare VC tty with VTium (or kmscon)

Practical reference for running tetron-wm on a raw Linux virtual console (no X11 / Wayland), through **VTium** (truecolor, mouse and real pictures) or, where VTium is not available, the maintained **kmscon** (truecolor and mouse). It ends with a wallpaper and a persistent console on **tty3** (Ctrl+Alt+F3), more users on **tty4** and **tty5** (VTium), and tty1 (Ctrl+Alt+F1) kept as the plain rescue login. This is the same layout as TetronOS.

For the *why* behind each piece (the console stack, how the wallpaper renders, the autologin chain) read the illustrated walkthrough **[`tetron-wm_bare_console_guide.html`](tetron-wm_bare_console_guide.html)**. This file is the copy-paste companion.

Two routes to the same result:

- **[Path A, easy (scripted)](#path-a-easy-scripted)**: the repo's install scripts do the work.
- **[Path B, by hand](#path-b-by-hand)**: every package, build and font done manually, for when you want control or the scripts do not fit your distro.

Then both paths share **[Configure](#configure-both-paths)**, **[Persist on tty3](#persist-on-tty3-both-paths)** and **[Troubleshooting](#troubleshooting)**.

Target: Debian 13+, Ubuntu 24.04+ (amd64) or Arch for VTium; Debian trixie (apt) or Ubuntu/Mint (source build) for kmscon. Replace user `erik` with your own throughout. Legend: `$` = your user, `#` = root/sudo. Switch VTs with Ctrl+Alt+F1 … F6.

---

## What you need

**Required:** tetron-wm and a console program:

| | VTium (default) | kmscon (fallback) |
|---|---|---|
| Truecolor, mouse | yes | yes (the maintained Aetf fork) |
| Real pictures (Kitty graphics, sixel) | yes: wallpaper, image viewer and app pictures as images | no: pictures drawn as cells by chafa |
| More users on F4, F5 | yes | no |
| Login `TERM` | `xterm-vtium` | `xterm-256color` |
| Where | Debian 13+, Ubuntu 24.04+ amd64, Arch (AUR) | Debian trixie-backports, else built from source |

VTium (https://github.com/vtium/vtium) is the console of TetronOS since v0.15.9. kmscon stays the fallback: on a VT where VTium fails, VTium starts kmscon if it is installed.

**Optional:** **chafa** (the image wallpaper on kmscon or a raw VT; VTium shows the picture without it) · a **Symbols Nerd Font** (only for `icon_style = "nerd"`; the default needs no font) · **gpm** (mouse on a raw VT *without* VTium or kmscon) · **tetron** + **tetron-tui** (https://github.com/tetronos/tetron-tui, the mesh-VPN tray segment only; the desktop runs fine without them).

The console program only matters at the physical console. Over SSH your client is the terminal and tetron-wm just runs in it.

---

## Path A, easy (scripted)

Shortcut: `install-tetron-wm-suite.sh` does all of Path A and the login console and autostart from "Persist on tty3" in one prompted run (`--profile login`: a normal login prompt, tetron-wm starts after you log in; it then asks "Do you want to log in automatically?", default no, and `--autologin` answers yes; `--dry-run` to preview, `--uninstall` to undo, `--repair` to fix what an earlier run set up wrong). It picks VTium where `install-vtium.sh` supports the system, else kmscon; `--console-program vtium|kmscon|auto` chooses. The steps below are what it automates.

### A1. Install tetron-wm

```sh
curl -fsSL https://raw.githubusercontent.com/tetronos/tetron-wm/main/install.sh | sh
```

Installs tetron-wm only: the apt package on Debian and Ubuntu once releases carry a `.deb`, otherwise the prebuilt binary in `/usr/local/bin` (using `sudo`). The tools its features use (chafa, gpm, sshpass, the Nerd Font and the rest) come with the suite script's desktop size; `install.sh` prints that command when it finishes:

```sh
curl -fsSL https://tetronos.github.io/tetron-wm/install.sh | bash
```

For a no-sudo install set `TETRON_WM_BIN_DIR="$HOME/.local/bin"`, and put `~/.local/bin` on PATH if it is not already:

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zprofile   # bash: ~/.bash_profile
```

### A2. Install VTium

From a checkout of this repo:

```sh
./install-vtium.sh
./install-vtium.sh --check    # verify: config, font, terminfo, units, boot hang
```

On Debian and Ubuntu it installs the `vtium` package from the tetronos apt repository when apt has it, else the `vtium` `.deb` of the latest TetronOS release (checked against its `SHA256SUMS`); on Arch the AUR package through paru or yay. It writes `/etc/vtium/vtium.conf` and `/etc/vtium/batch.conf` (see [B3](#b3-install-vtium)) and a fallback that starts kmscon on a VT where VTium fails. It changes **no** getty/VT/login settings. Flags: `-y` (no prompt), `--supported` (only say whether this system can get VTium; exit 2 if not), `--no-config` (package only).

Not supported here (exit 2): use A2-kmscon instead.

### A2-kmscon. Install kmscon (fallback)

```sh
./install-kmscon.sh
```

It apt-installs the maintained pair from **trixie-backports** on Debian, or **builds the Aetf fork from source** on Ubuntu/Mint (behind a confirmation prompt). It also installs console fonts with box/block glyphs. It changes **no** getty/VT/login settings. Useful flags: `-y` (no prompt), `--source` (force build), `--apt` (never build), `--no-fonts`.

Then continue at **[Configure](#configure-both-paths)**.

---

## Path B, by hand

### B1. Install tetron-wm

Prebuilt binary (resolve the tag via the redirect, not the rate-limited API):

```sh
mkdir -p ~/.local/bin
tag=$(curl -fsSI https://github.com/tetronos/tetron-wm/releases/latest \
      | awk 'tolower($1)=="location:"{print $2}' | tr -d '\r' | sed 's#.*/tag/##')
target=x86_64-unknown-linux-gnu          # ARM64: aarch64-unknown-linux-gnu
curl -fsSL "https://github.com/tetronos/tetron-wm/releases/download/$tag/tetron-wm-$target.tar.gz" \
  | tar -xz -C ~/.local/bin
chmod +x ~/.local/bin/tetron-wm
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zprofile   # bash: ~/.bash_profile
. ~/.zprofile && which tetron-wm
```

No binary for your CPU: `cargo install --git https://github.com/tetronos/tetron-wm` (Rust 1.95+).

### B2. Install chafa (kmscon or raw VT)

```sh
sudo apt-get update && sudo apt-get install -y chafa
```

Under VTium the wallpaper shows as a real picture without chafa. On kmscon or a raw VT, without chafa the desktop falls back to a solid color; everything else works.

### B3. Install VTium

Do **B3**, **B4 (kmscon)**, or both: with both installed, VTium starts kmscon on a VT where it fails (the fallback that `install-vtium.sh` writes).

Debian 13+ / Ubuntu 24.04+ (amd64): the `.deb` of the latest TetronOS release, checked against its `SHA256SUMS` (or `sudo apt-get install vtium` when the tetronos apt repository is set up):

```sh
cd /tmp
u=https://github.com/tetronos/tetron-os/releases/latest/download
curl -fsSLO "$u/SHA256SUMS"
deb=$(awk '$2 ~ /^vtium_.*_amd64\.deb$/ {print $2; exit}' SHA256SUMS)
curl -fsSLO "$u/$deb" && grep " $deb\$" SHA256SUMS | sha256sum -c -
sudo apt-get install -y "./$deb" fonts-dejavu-core
```

Arch: `paru -S vtium` (or `yay -S vtium`). Other systems: build it, see https://github.com/vtium/vtium/blob/main/docs/install.md .

Configure it the TetronOS way. `/etc/vtium/vtium.conf` (set `xkb-layout` to your layout; `vtium.conf(5)` lists every key):

```ini
login=/sbin/agetty --noclear - xterm-vtium
xkb-layout=us
font-name=/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf
font-size=14
display-dpi=72
allow-window-ops
touchpad-tap
```

`allow-window-ops` lets tetron-wm set the console text size (Settings → Display → Console text size). Drop `touchpad-tap` if your vtium build does not know the key (`vtium check-config /etc/vtium/vtium.conf` says so).

VTium renders only fonts listed in `/etc/vtium/batch.conf`. Create it with VTium's own list plus DejaVu:

```sh
{ ls -d /usr/share/vtium/fonts/* /usr/share/vtium/palettes/* /usr/share/vtium/pointers.svg 2>/dev/null
  echo /usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf
  echo /usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf
} | sudo install -D -m 0644 /dev/stdin /etc/vtium/batch.conf
```

Check: `infocmp xterm-vtium` finds the terminfo entry the package ships.

### B4. Install kmscon (maintained Aetf fork, fallback)

tetron-wm needs the maintained kmscon (truecolor + mouse passthrough), not the stock kmscon older distros ship. kmscon has **no `--version` flag**; that is normal. Do **B4-Debian** *or* **B4-Ubuntu**, not both.

#### B4-Debian (trixie): apt from backports

```sh
sudo tee /etc/apt/sources.list.d/trixie-backports.sources >/dev/null <<'EOF'
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie-backports
Components: main
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
EOF
sudo apt-get update
sudo apt-get install -y -t trixie-backports kmscon libtsm4
sudo apt-get install -y --no-install-recommends fonts-dejavu-core fonts-terminus
```

The `-t trixie-backports` pin pulls libtsm4 4.7.1 to satisfy kmscon 10. kmscon lands at `/usr/bin/kmscon`.

#### B4-Ubuntu / Mint: build from source

Build deps + console fonts (refresh the index first; a stale one 404s on point-release deps):

```sh
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential meson ninja-build pkg-config git ca-certificates \
  libdrm-dev libegl-dev libgles-dev libgbm-dev libglib2.0-dev \
  libpango1.0-dev libpixman-1-dev libsystemd-dev libudev-dev libxkbcommon-dev \
  fonts-dejavu-core fonts-terminus
```

Build libtsm first (kmscon links it), then kmscon:

```sh
cd /tmp && git clone --depth 1 https://github.com/Aetf/libtsm && cd libtsm
meson setup build --prefix=/usr/local --buildtype=release -Dc_args=-Wno-error -Dtests=false
ninja -C build && sudo ninja -C build install && sudo ldconfig

cd /tmp && git clone --depth 1 https://github.com/Aetf/kmscon && cd kmscon
m=$(uname -m)
export PKG_CONFIG_PATH="/usr/local/lib/pkgconfig:/usr/local/lib/$m-linux-gnu/pkgconfig"
export LD_LIBRARY_PATH="/usr/local/lib:/usr/local/lib/$m-linux-gnu"
meson setup build --prefix=/usr/local --buildtype=release -Dc_args=-Wno-error -Dtests=false
ninja -C build && sudo ninja -C build install && sudo ldconfig
```

`-Dc_args=-Wno-error` (tagged release builds `-Werror` and newer GCC trips a format-truncation warning) and `-Dtests=false` (test subdir needs libcheck). A source build lands kmscon at `/usr/local/bin/kmscon`; note that path for the autologin drop-in below.

### B5. (Optional) Nerd Font, only for icon_style = "nerd"

```sh
sudo apt-get install -y unzip
mkdir -p ~/.local/share/fonts
curl -fsSL https://github.com/ryanoasis/nerd-fonts/releases/latest/download/NerdFontsSymbolsOnly.zip -o /tmp/nf.zip
unzip -o /tmp/nf.zip '*.ttf' -d ~/.local/share/fonts
fc-cache -f ~/.local/share/fonts
```

---

## Configure (both paths)

### Smoke-test the console on a spare VT first

VTium, then switch with Ctrl+Alt+F3:

```sh
sudo systemctl start vtium@tty3
```

kmscon instead, from a root shell:

```sh
sudo kmscon --vt 3 --xkb-layout us -- /bin/login
```

Log in there, run `tetron-wm`, confirm windows, mouse and (VTium) the wallpaper picture. Ctrl+Alt+F1 returns. `sudo systemctl stop vtium@tty3` ends the VTium test.

### First run

```sh
tetron-wm
```

With no config file it starts an empty desktop with the defaults: click the top-left button (or press `Ctrl+Space` then `l`) and pick **Shell**. Add apps to start automatically with `[[apps]]` in `config.toml` (see [CONFIG.md](CONFIG.md#app-entries)).

### Wallpaper

The default config shows a built-in wallpaper (`wallpaper = "default"`). To use your own, drop a file in the wallpapers folder and put its name in Settings → Appearance → Wallpaper file (or in `config.toml`); a full path works too:

```sh
mkdir -p ~/.config/tetron-wm/themes
cp /path/to/your-image.jpg ~/.config/tetron-wm/themes/
```

Quick test without editing config: `TETRON_WM_WALLPAPER=~/pics/foo.png tetron-wm`.

### config.toml knobs that matter on a console

In `~/.config/tetron-wm/config.toml` (or live in Settings → Appearance):

```toml
wallpaper = "your-image.jpg"   # or "default" for the theme's own picture
wallpaper_enabled = true
# truecolor = true          # if colors look 256-ish
# icon_style = "ascii"      # "nerd" needs the font from B5; "emoji" also works
# desktop_scrim = "on"      # backing behind icon labels over a wallpaper (off by default); or "#rrggbb[aa]"
```

---

## Persist on tty3 (both paths)

Goal: boot, land on tty3 running tetron-wm, with tty1 left alone as the plain login. The chain is:

```
systemd → vtium@tty3 (or kmsconvt@tty3) → agetty (--autologin erik, optional) → login shell → exec tetron-wm
```

Why tty3: tty1 is the kernel console, where boot messages and emergency shells appear and where gdm and sddm put their login screen; gdm's first desktop session takes tty2; lightdm uses tty7 and logind keeps tty6. Nothing else uses tty3, and tty1 stays a plain login you can always fall back to (Ctrl+Alt+F1), so a mistake never locks you out. TetronOS and `install-tetron-wm-suite.sh --console` set up the same layout.

### 1. Run the console on tty3

VTium:

```sh
sudo systemctl disable getty@tty3 kmsconvt@tty3 2>/dev/null
sudo systemctl enable --now vtium@tty3
```

kmscon instead:

```sh
sudo systemctl enable --now kmsconvt@tty3
```

> With a display manager (lightdm, gdm, sddm) enabled, first check that the VTium unit does not wait on it: `systemctl cat vtium@.service | grep '^Before=.*display-manager'`. If that prints a line, this VTium build hangs the boot at the splash screen when enabled at boot. Update vtium (the tetronos apt package is fixed), or run `install-tetron-wm-suite.sh --repair`.

### 1b. More users on tty4 and tty5 (VTium only)

Each user gets their own login and tetron-wm at the same time. Link the per-VT instances only; a link for the template `autovt@.service` would put VTium on tty1 as well and take the rescue login:

```sh
f=$(systemctl show -P FragmentPath vtium@tty3)
for t in 4 5; do sudo ln -s "$f" /etc/systemd/system/autovt@tty$t.service; done
sudo systemctl daemon-reload
```

### 2. Autologin (optional)

A login prompt is the safe default. To log in without a password (anyone at the keyboard then gets the account), with tetron-wm 0.15.38 or later:

```sh
sudo tetron-wm console autologin on erik     # off to ask for the password again; status shows it
```

It writes `/etc/systemd/system/vtium@tty3.service.d/autologin.conf` and the same for `kmsconvt@tty3`, takes effect at the next login prompt and never ends a running session. By hand, the drop-in is as follows (the blank `ExecStart=` clears the default first).

VTium:

```ini
[Service]
ExecStart=
ExecStart=/usr/bin/vtium --vt=%I --no-switchvt --login -- /sbin/agetty --autologin erik --noclear - xterm-vtium
```

kmscon (use `/usr/local/bin/kmscon` for a source build):

```ini
[Service]
ExecStart=
ExecStart=/usr/bin/kmscon "--vt=%I" --seats=seat0 --no-switchvt --login -- /sbin/agetty --autologin erik --noclear - xterm-256color
```

> The last argument is the login `TERM`. Set it to the literal `xterm-vtium` (VTium) or `xterm-256color` (kmscon), **not** `$TERM`: inside a systemd unit `$TERM` expands to the console value `linux`, which makes tetron-wm think it is on a kernel VT: no truecolor, no pictures, mouse falls back to gpm, and the rendering looks coarse. (With VTium or kmscon driving the mouse, a running `gpm` is redundant: `sudo systemctl disable --now gpm`.)

### 3. Launch tetron-wm from the login shell (on the console only)

Append to `~/.zprofile` (bash: `~/.bash_profile`):

```sh
# Launch tetron-wm on the tetron console (kmscon or vtium on any VT, or raw tty3).
if [ -z "$TETRON_WM_ACTIVE" ] && [ -z "$SSH_CONNECTION" ]; then
  _tw=0
  [ "$(tty)" = "/dev/tty3" ] && _tw=1
  _p=$PPID
  while [ "$_tw" = 0 ] && [ "${_p:-0}" -gt 1 ]; do
    case "$(cat /proc/$_p/comm 2>/dev/null)" in kmscon|vtium*) _tw=1 ;; esac
    _p=$(awk '/^PPid:/{print $2}' /proc/$_p/status 2>/dev/null)
  done
  if [ "$_tw" = 1 ]; then
    export TETRON_WM_ACTIVE=1
    export PATH="/usr/local/bin:$PATH"
    exec /usr/local/bin/tetron-wm
  fi
  unset _tw _p
fi
```

> Do **not** gate only on `[ "$(tty)" = "/dev/tty3" ]`: VTium and kmscon run the login shell on a pseudo-terminal (`/dev/pts/N`), so that test is false under them and the desktop never starts (you land at a shell prompt). The block above instead detects the console by walking the process tree up to `vtium` or `kmscon` (on any VT, so F4 and F5 too), still accepts a raw tty3, and excludes SSH logins. The plain login on tty1 never starts tetron-wm.

`exec` hands the session to tetron-wm; quitting ends the session and the console shows the login again. Drop `exec` to land on a shell when you quit.

### 4. Show tty3 at boot

The screen shows tty1 at boot. Without a desktop login (display manager), this unit switches to tty3 once the console is up; with one enabled it does nothing, and the desktop login shows (`sudo tetron-wm console boot console` shows tty3 anyway, `desktop` turns that back). `/etc/systemd/system/tetron-console-switch-to-tty3.service`:

```ini
[Unit]
Description=Show the tetron console (tty3) at boot
After=vtium@tty3.service kmsconvt@tty3.service systemd-logind.service
Wants=systemd-logind.service
ConditionPathExists=!/etc/systemd/system/display-manager.service

[Service]
Type=oneshot
ExecStart=/usr/bin/busctl call org.freedesktop.login1 /org/freedesktop/login1/seat/seat0 org.freedesktop.login1.Seat SwitchTo u 3

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl daemon-reload && sudo systemctl enable tetron-console-switch-to-tty3.service
```

Reboot, and tty3 comes up with the login (or the desktop, with autologin) and your wallpaper.

---

## Troubleshooting

| Symptom | Fix |
|---|---|
| Check a VTium install | `./install-vtium.sh --check`: config, DejaVu in `batch.conf`, terminfo `xterm-vtium`, running units, boot hang. |
| Boot hangs at the splash screen (VTium next to a display manager) | The VTium unit orders `Before=display-manager.service`. From tty1 or SSH: `install-tetron-wm-suite.sh --repair`, or update vtium from the tetronos apt repo. |
| VTium refuses the font | DejaVu is not in `/etc/vtium/batch.conf` (see B3). |
| tty3 shows kmscon, not VTium | VTium failed there and the fallback started kmscon. `journalctl -u vtium@tty3 -b`. |
| Solid-color desktop, no wallpaper (kmscon or raw VT) | chafa missing (B2). Under VTium the picture needs no chafa. |
| On tty3: no truecolor + no/laggy mouse, debug log shows `term=linux` | The autologin `TERM` is wrong. Set the drop-in's last agetty arg to `xterm-vtium` (VTium) or `xterm-256color` (kmscon), not `$TERM` (see step 2). Confirm with `grep 'caps:' ~/.local/state/tetron-wm/debug.log` → want `truecolor=true`. |
| Colors look 256-ish | `truecolor = true` in config.toml (and check `TERM` per the row above). |
| No mouse on a raw VT (no VTium or kmscon) | `sudo apt-get install -y gpm && sudo systemctl enable --now gpm`. Not needed under VTium or kmscon (disable it there: `sudo systemctl disable --now gpm`). |
| Boxes/tofu with `icon_style = "nerd"` | redo B5 / `fc-cache -f`, or use `ascii`. |
| Wallpaper glyph tofu on kmscon | console font lacks the sextant glyphs chafa uses: font coverage, not a bug; the DejaVu/Terminus fonts help. |
| tty3 login broken | Ctrl+Alt+F1 (the plain login) or SSH: `sudo systemctl disable --now vtium@tty3` (or `kmsconvt@tty3`); logind gives tty3 a plain getty again. Or `install-tetron-wm-suite.sh --uninstall`. |
| Desktop appears on tty3 but with no truecolor/mouse (debug log `term=linux`) | The console crashed and systemd fell back to a plain getty. Check `journalctl -u vtium@tty3 -b` or `journalctl -u kmsconvt@tty3 -b`. For kmscon, a `mod-*.so: undefined symbol` + `SEGV` means a **stale kmscon module** from an older build: `sudo rm -f /usr/local/lib/*/kmscon/mod-*.so` then re-run `install-kmscon.sh --source` (it now wipes old modules before reinstalling). |
| Debug the desktop | `~/.local/state/tetron-wm/debug.log`, or the in-app Logs viewer. |

---

## References

- Illustrated walkthrough (the "why"): [`tetron-wm_bare_console_guide.html`](tetron-wm_bare_console_guide.html)
- Installers: `install.sh`, `install-vtium.sh`, `install-kmscon.sh`, `install-tetron-wm-suite.sh` (this repo)
- Config: [`CONFIG.md`](CONFIG.md) (reference and recipes), [`config.example.toml`](../config.example.toml)
- VTium: https://github.com/vtium/vtium , build from source: https://github.com/vtium/vtium/blob/main/docs/install.md
- Maintained kmscon fork: https://github.com/Aetf/kmscon , https://github.com/Aetf/libtsm
- Nerd Fonts: https://github.com/ryanoasis/nerd-fonts · chafa: https://hpjansson.org/chafa/
