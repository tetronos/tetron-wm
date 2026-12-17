# Installing tetron-wm: methods, collections and setups

Three separate choices make up an install. **How** tetron-wm arrives (the suite installer, `install.sh`, the `.deb` packages, or a source build). **How much** comes with it (the collection: minimal, desktop or extras). And, on Linux, **how the console is set up** (nothing, kmscon, or tetron-wm at login or at boot). This page covers each, then shows them together in one table.

## The short version

For most people, one command, then answer two questions (the collection, then what kind of machine this is):

```sh
curl -fsSL https://tetronos.github.io/tetron-wm/install.sh | bash
```

Press Enter at each question to take the default: the essentials collection, and the setup that suits the machine. Running it again later is safe; it only adds what is missing.

## Collections

| Collection | What you get |
|---|---|
| minimal | tetron-wm only. Everything works that needs no other program; features that need one (image wallpaper, video, PDF pages, sound controls, ...) stay off until that program is installed. |
| essentials (default) | tetron-wm plus the tools its features use: tetron-ladybird (Debian and Ubuntu amd64, from the [tetronos apt repo](https://tetronos.github.io/apt)), chafa, mpv, fbi, poppler-utils, w3m, htop, upower, gpm, xclip and wl-clipboard (with a desktop session), alsa-utils, openssh-client, sshpass, sshfs, 7zip, unzip, gnupg, python3, curl, console fonts, the DejaVu font, mc and vim; also fresh, uv, catt, casttui, the Symbols Nerd Font and opencode (the agent of ✦ AI), which no distribution packages. And one good app per need: tree, gdu, gdisk, parted, rsync, pstree, fastfetch, qalc, bc, earlyoom, systemd-timesyncd, nano, wget, lynx, tmux, mosh, dig, traceroute, whois, netcat, timg, git, jq, ripgrep, fd, fzf, man, tldr and pulsemixer. |
| recommended | essentials plus a curated pick in every category: disks and backup (ncdu, duf, smartmontools, nvme-cli, testdisk, ddrescue, unar, rclone, restic), system (btop, nvtop, lnav, lm-sensors, s-tui, powertop, needrestart, ufw, installed but not enabled), containers (podman, podman-compose, distrobox), office (micro, sc-im, visidata, glow, pandoc, hunspell, qpdf, catdoc, docx2txt), web and mail (aria2, aerc, newsboat, weechat), productivity (calcurse, taskwarrior, pass, kpcli), network (nethogs, mtr, nmap, iperf3, iftop, wavemon, xh, termshark, tcpdump, arp-scan), images (imagemagick, exiftool, durdraw, catimg), programming (lazygit, tig, delta, yq, bat, neovim, build-essential, python3-venv, shellcheck, gh, direnv, entr, just, hyperfine, gdb, strace) and media (cmus, ffmpeg, cava, mediainfo, sox); also croft, pyradio, llm (with its Ollama plugin), yt-dlp (with deno, the JS runtime it needs for YouTube, inside its own environment) and freebuff, which no distribution packages (croft and freebuff on Linux only). |
| extras | recommended plus the extra apps added over time (none yet). |

A name a system does not package is skipped there (for example lazygit on Fedora, timg on Arch).

System services (PipeWire for sound, NetworkManager for Wi-Fi, BlueZ for Bluetooth) are never part of a collection: the suite installer asks about them separately, defaulting to no, because they change how the machine manages sound, network and Bluetooth. No size installs an SSH server.

The collections are the same everywhere: the suite installer's list, the `tetron-wm-desktop`, `tetron-wm-essentials`, `tetron-wm-recommended` and `tetron-wm-extras` packages and the Store all come from the collections in tetron-appstore (https://github.com/tetronos/tetron-appstore, `collections/`). Each catalog release there publishes the catalog and the suite list (https://tetronos.github.io/tetron-appstore/) and builds the essentials, recommended and extras packages, so the collections grow without a tetron-wm release; tetron-wm, the Store and the suite installer read the published copy, and tetron-wm and the Store check for a new one once a day.

## Ways to install

**The suite installer** (`install-tetron-wm-suite.sh`) is the front door. It installs tetron-wm, the apps of the collection you choose and, if you ask, the console setup. On Debian and Ubuntu it uses the `.deb` packages when the release has them, so apt manages tetron-wm and the whole app set; elsewhere it uses the system's package manager (dnf, pacman, Homebrew). Options: `--size minimal|essentials|recommended|extras` (`desktop` is read as essentials), `--profile terminal|console|login|appliance`, `-y` (take every default), `--dry-run` (print the plan, change nothing), `--help`.

**`install.sh`** installs tetron-wm only: the `.deb` on Debian and Ubuntu when the release has one, otherwise the prebuilt binary in `/usr/local/bin` (or `TETRON_WM_BIN_DIR`). When it finishes it prints the suite installer command for the apps.

```sh
curl -fsSL https://raw.githubusercontent.com/tetronos/tetron-wm/main/install.sh | sh
```

**The `.deb` packages**, from the [releases page](https://github.com/tetronos/tetron-wm/releases), for Debian 12 and later and Ubuntu 22.04 and later:

| Package | What it installs |
|---|---|
| `tetron-wm_<version>_amd64.deb` (or `_arm64`) | tetron-wm, `tetron-wm-startpage`, `tetron-aimode` and the docs. Adds no other package. |
| `tetron-wm-desktop_<version>_all.deb` | tetron-appstore (a Depends, from the tetronos apt repo) and the tools tetron-wm's features use (the tetron-wm-tools collection) as Recommends (apt installs Recommends by default; each can be removed later), and the two systemd units (not enabled). |
| `tetron-wm-essentials_<version>_all.deb` | the essentials collection: recommends the essential apps. |
| `tetron-wm-recommended_<version>_all.deb` | the recommended collection. |
| `tetron-wm-extras_<version>_all.deb` | the extras collection. |

Each collection package stands alone and brings only its own apps; install the ones you want together.

```sh
sudo apt install ./tetron-wm_<version>_amd64.deb ./tetron-wm-desktop_<version>_all.deb ./tetron-wm-essentials_<version>_all.deb
```

This gives the same packages as the suite installer, without the apps no distribution packages (fresh, uv, catt, casttui, the Nerd Font, opencode; with recommended also croft, pyradio, llm, yt-dlp, freebuff) and without the console setup. On a machine with no mouse device (`/dev/input/mice` missing: headless servers, many VMs), add `gpm-` to that command: Debian's gpm, the console mouse, fails to install there. The suite installer does this for you, and Systems > Add Remote installs gpm on a remote only when it has a mouse device. Over ssh the mouse comes from your own terminal, so a remote never needs gpm for that.

**From source**, with a [Rust toolchain](https://rustup.rs) 1.95 or newer: `cargo install --git https://github.com/tetronos/tetron-wm`. tetron-wm only. To run your own build in place of an installed tetron-wm, see the next section.

## Deb or binary, and your own build

tetron-wm is installed one way per machine, and you choose it:

- **deb**: the apt package. The installer also adds the tetronos apt repository (https://tetronos.github.io/apt) by installing its package, `tetronos-apt-source`, which owns `/etc/apt/sources.list.d/tetronos.sources` and the signing key. From then on `apt upgrade` updates tetron-wm and the collection packages. The key is checked against the SHA256 pinned in `install.sh` before apt uses it. `TETRON_WM_NO_APT_REPO=1` installs the package without the repository. On TetronOS the repository is already there.
- **binary**: a prebuilt release binary, or your own build. Where the tetron-wm package is installed, it stays installed: its binary is set aside with `dpkg-divert` (to `/usr/bin/tetron-wm.packaged`) and yours goes to `/usr/bin/tetron-wm`. The collection packages, `tetronos-desktop` on TetronOS, the systemd units and the autostart keep working and run your binary, and an `apt upgrade` of the package only updates the set-aside file. Without the package the binary replaces a copy that is already there, else goes to `/usr/local/bin` (or `TETRON_WM_BIN_DIR`).

Choose with the suite installer (`--method deb|binary`, `--from-clone DIR`; it asks on Debian and Ubuntu, default the current method) or with `install.sh` (`TETRON_WM_METHOD=deb|binary`, `TETRON_WM_FROM_CLONE=DIR`). Your own build: clone, change, then install it, which runs `cargo build --release` in the clone first (a failed build changes nothing):

```sh
git clone https://github.com/tetronos/tetron-wm ~/code/tetron-wm
cd ~/code/tetron-wm            # change what you like, then:
TETRON_WM_FROM_CLONE=$PWD sh install.sh && tetron-wm reload
```

Back to the package (removes your binary and the diversion, the packaged binary returns, apt updates it again):

```sh
curl -fsSL https://raw.githubusercontent.com/tetronos/tetron-wm/main/install.sh | TETRON_WM_METHOD=deb sh
```

The same through the tetronos installer or the suite installer:

```sh
curl -fsSL https://tetronos.github.io/install.sh | bash -s -- tetron-wm --from-clone ~/code/tetron-wm
curl -fsSL https://tetronos.github.io/install.sh | bash -s -- tetron-wm --method deb
```

Two cases:

| | Installed with the install script on your computer | TetronOS |
|---|---|---|
| apt repository | added by the deb method | already there |
| own build with the package installed | package kept, binary diverted | the same; removing the package would remove `tetronos-desktop` |
| own build without the package | replaces the binary where it is | does not occur |
| back | `--method deb` (a copy not from the package is removed, and user units that named it run `/usr/bin/tetron-wm`); elsewhere the release binary | `TETRON_WM_METHOD=deb` |
| Rust | your own, or https://rustup.rs | not in the image: install with https://rustup.rs (Debian 13's rustc is older than 1.95) |
| how to run it | either installer | `install.sh` alone: TetronOS already set up the console and autostart |

The repository stays when you switch to binary. With an own build, Settings > About shows "own build (package diverted)", and Settings > Updates installs nothing (it would replace your build); it shows the two commands above. Running `install.sh` with no method on such a machine changes nothing and exits 4. A live session (running from the USB stick) warns that the change is lost at reboot.

## Console setups (Debian and Ubuntu)

Asked by the suite installer as "How will you use tetron-wm on this machine?", or given with `--profile`. The default is terminal on a desktop and over SSH, and login at the text console of a machine without a desktop:

| Setup | What it does |
|---|---|
| terminal | tetron-wm runs in a terminal: a window on a desktop, or over SSH to a machine with no display. No console changes. `--profile gui` is the older name and still works. |
| console | Installs kmscon (a console with truecolor and mouse) on a text console with a normal login prompt; you start `tetron-wm` yourself. |
| login | The same, and tetron-wm starts after you log in on that console. |
| appliance | The console and tetron-wm after the login on tty3. Only with `--appliance` (or `--profile appliance`); add `--autologin` to skip the password, and anyone at the keyboard gets your account. |

The console goes on tty3 (Ctrl+Alt+F3), the same layout as TetronOS: tty1 (Ctrl+Alt+F1) keeps the plain login as the rescue console, and with vtium, F4 and F5 give more users their own login. At boot the screen shows tty3, unless a desktop login (lightdm, gdm, sddm) is enabled: then that shows and tty3 is one key away (`sudo tetron-wm console boot console` keeps the desktop installed but shows tty3 at boot). Automatic login is off unless you ask for it (`--autologin`, or later `sudo tetron-wm console autologin on NAME`). A re-run of the script keeps a console on the VT it is on. To move one that an earlier version set up on tty1 or tty2 to tty3, run the script with `--uninstall`, then again without it. `--uninstall` reverses the console changes. The `.deb` packages never change the console. vtium is enabled at boot next to a display manager only when its unit does not wait on it (vtium 0.1.0~alpha.12-1tetronos2 or later): an older vtium there hangs a boot with a splash screen. `--repair` fixes a machine an earlier run left that way; run it from recovery mode or over SSH.

## Everything together

| Method | minimal | essentials | recommended, extras | Console setups | Updated by |
|---|---|---|---|---|---|
| suite installer, Debian and Ubuntu | yes | yes (`tetron-wm-desktop` and `tetron-wm-essentials`) | yes (`tetron-wm-recommended`, `tetron-wm-extras`) | all | Settings > Updates (through apt) |
| suite installer, Fedora, Arch | yes | yes (dnf, pacman) | yes | none yet (the kmscon installer supports Debian and Ubuntu only) | Settings > Updates |
| suite installer, macOS | yes | yes (Homebrew) | yes | none (no text console) | Settings > Updates |
| `install.sh` alone | yes | add later with the suite installer or Settings | add later | none | Settings > Updates |
| `.deb` by hand | `tetron-wm` | add `tetron-wm-desktop` and `tetron-wm-essentials` | add `tetron-wm-recommended`, `tetron-wm-extras` | none | Settings > Updates (through apt) |
| source build | yes | add later with the suite installer | add later | none | `cargo install` again |

## Growing the collection later

- Inside tetron-wm: **Settings > App Collections** shows the chosen collections and how many of their apps are missing, as tetron-appstore answers it (`tetron-appstore collection list`). Enter opens a box per collection (ticking one ticks the collections it advises, which can be unticked), a box for the apps with their own installers (ticked by default) and Apply. Apply shows a confirmation first: the apps it adds, what removing an unticked collection takes, the download size on Debian and Ubuntu. Then tetron-appstore installs and removes in a terminal window, where sudo can ask for your password; ticking an installed collection again adds what a newer release added. Remove takes only the apps tetron-appstore installed for that collection and no other chosen collection lists, and never a package another installed package needs. The same works from a shell: `tetron-appstore collection list`, `plan`, `install`, `remove` (each with `--json`).
- From a shell: run the suite installer again with `--size essentials`, `--size recommended` or `--size extras` (`--no-scripts` leaves out the apps no distribution packages).

Leaving a collection on Debian and Ubuntu: `sudo apt remove tetron-wm-extras` (or `tetron-wm-recommended`, `tetron-wm-essentials`); the apps it brought stay until `sudo apt autoremove`. The others stay: no collection package depends on another. Older collection packages did (recommended depended on essentials), so apt may have marked a smaller one as installed only as a dependency; `tetron-appstore collection migrate` marks it as manually installed, and `collection install` and `remove` do this first.

## Updating

Settings > Updates, or `install.sh` again. Settings > Updates first runs `uv self update` and `uv tool upgrade --all` when uv is installed, so uv and the apps it installed (catt, casttui, pyradio, llm, yt-dlp) stay current; opencode and freebuff are replaced with their checked release when a newer one exists, and croft updates itself. On Debian and Ubuntu with the package installed, the update installs the new release `.deb` with apt, and also moves the collection packages to the release, up to the largest one installed, so apps added to a collection arrive with the update. A tetron-wm installed without the package is updated in place; `--method deb` makes it the package. An own build is not updated (see "Deb or binary, and your own build").

## Removing

| Installed with | Remove with |
|---|---|
| the `.deb` packages | `sudo apt remove tetron-wm-extras tetron-wm-desktop tetron-wm`, then `sudo apt autoremove` for the apps |
| the suite installer or `install.sh` | `install-tetron-wm-suite.sh --uninstall --purge`: console changes, then tetron-wm (through apt when it is the package, with its desktop and extras packages, after removing an own build and its diversion) and `~/.config/tetron-wm`, each confirmed; apps stay installed as ordinary packages; the apt repository stays (`sudo apt remove tetronos-apt-source` removes it) |
| source | `cargo uninstall tetron-wm` |

`install.sh` (run as a user) and the suite installer create `~/code` when it is missing: the folder ✦ AI clones and builds suite code in, listed as Code in the Files sidebar. An existing `~/code` is never touched.

The suite installer records its choices (collection, method, console setup) in `~/.config/tetron-wm/suite-state`; Settings > About shows the method and collection.
