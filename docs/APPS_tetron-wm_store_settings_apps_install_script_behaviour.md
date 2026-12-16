# How tetron-wm installs apps: the Store, Settings > App Collections and the suite installer

This describes the behaviour as of tetron-wm 0.15.6 plus commit b420150 (main, 2026-11-12). Three places install apps, and today each has its own engine with its own fallbacks. A rework into one engine (`tetron-wm collection install`) is planned; until it lands, this document is the reference for what happens.

Words used here: a **collection** is a named group of apps (`tetron-wm-tools`, `essentials`, `recommended`, `extras`); each stands alone, and a larger one advises the smaller ones, which a picker ticks with it. tetron-wm-tools was called `desktop`, the name its suite list lines keep. The current code and screens still call a collection a "size" (`--size`, `Installed:`) or a "set" (`Remove set`, "In the recommended set"); those words are quoted where they appear and are to be replaced by "collection". The **collection packages** are the Debian metapackages `tetron-wm-desktop`, `tetron-wm-essentials`, `tetron-wm-recommended` and `tetron-wm-extras`.

## 1. Where the app lists come from

All catalog files and the collections are in tetron-appstore (https://github.com/tetronos/tetron-appstore); tetron-wm has no app list of its own.

| File (tetron-appstore) | Written by | Read by |
|---|---|---|
| `apps/<id>.toml` | hand edits, one file per app, plus the import and match scripts (`scripts/match_brew.py`, `scripts/match_lang_recipes.py`) | `scripts/build_catalog.py` |
| `collections/<name>.toml` (`desktop`, `essentials`, `recommended`, `extras`) | hand edits, one app id per line | `scripts/build_catalog.py` |
| `sources/awesome-tuis.json`, `sources/terminaltrove.json` | `scripts/import_awesome_tuis.py`, `scripts/import_terminaltrove.py` | `scripts/new_apps_report.py` |
| `sources/repology.json`, `sources/releases.json` | `scripts/match_repology.py`, `scripts/match_releases.py` | `scripts/build_catalog.py` |
| `assets/catalog.json` | `scripts/build_catalog.py` | compiled into tetron-appstore and tetron-wm (the `tetron-catalog` library); published by each `catalog-*` release |
| `assets/suite-apps.txt` | `scripts/build_catalog.py` | the suite installer (published with the catalog); carried in the catalog as `suite_apps` |
| `packaging/<collection>.toml` Recommends | `scripts/build_catalog.py` | `tetron-wm-essentials`, `-recommended`, `-extras`, built by tetron-appstore's catalog release |

tetron-wm's `packaging/desktop.toml` Recommends what the catalog's `desktop` collection recommends (reconcile CON-WD05 and a test check it), and is built by tetron-wm's release.

A `catalog-YYYY.MM.DD.N` tag in tetron-appstore publishes `catalog.json` and `suite-apps.txt` on its GitHub release and at https://tetronos.github.io/tetron-appstore/, so a running tetron-wm, the Store and the suite installer use a newer list without a tetron-wm release. The older per-minor copies at https://tetronos.github.io/apt/lists/0.15/ stay a fallback.

### The suite list format (`assets/suite-apps.txt`)

One line per entry, `:` separated:

- `collection:group:check:apt:dnf:pacman:brew`: a package. `group` is `apps`, `gui` (only with a desktop session, `DISPLAY` or `WAYLAND_DISPLAY`) or `services` (PipeWire, NetworkManager, BlueZ; a separate question, default no). `check` is how presence is tested (section 5). An empty name means that manager has no package.
- `collection:script:name`: an app no distribution packages, installed by its own method in the suite installer (opencode, fresh, uv, catt, casttui, the Nerd Font, the helper scripts; in recommended also croft, pyradio, llm, yt-dlp, freebuff).
- `collection:release:check:repo:amd64-asset:arm64-asset`: where a member comes from when the package manager has none (WMINST-015). Today: fastfetch, glow, xh, lazygit.

`desktop` in older lists counts as `essentials`.

## 2. The Store

The Store is the program in `store_app` (default `tetron-appstore`, https://github.com/tetronos/tetron-appstore, in the desktop set), run in a window named "Store" (WMCAT-011): opening it again focuses that window; opening it for one app (Settings, the tray) starts it for that app; when it is not installed, opening it opens a window titled `install: tetron-appstore` that runs its install.sh. It shares the catalog below, follows the tetron-wm theme, and opens installs, apps and links in tetron-wm windows (through `tetron-wm msg`). Source: tetron-appstore, on `crates/tetron-catalog/` (catalog, install command, toolchains; WMCAT-008); tetron-wm's side is `src/session.rs` (`open_store_app`) and `src/catalog.rs` (launcher entries).

- **List shown:** every app in the catalog in use, filtered by category and by the search text (name or description; `from:NAME` keeps one source list). An app whose recipe names operating systems other than this one, and that has no package for this one, is hidden.
- **Catalog in use:** the last good **Update list** download (`~/.local/share/tetron-wm/catalog.json`) while it passes the checks (schema 1, has apps, has a suite list), else the compiled-in one; tetron-wm re-reads it when it changes. **Prebuilt:** an app whose GitHub repository publishes release downloads shows its releases page, and every install window for it ends by naming the page. **App menu:** right-click an app or press `Alt+O`: Install or Launch, Open or Copy the project link, Open or Copy the releases link; a click on either link in the details offers Open and Copy for it. Open uses the first installed terminal web browser (tetron-browser, w3m, lynx, links, elinks) and is left out when none is.
- **Installed or not:** the app's command (`bin`, or its name in lower case) is on PATH. `~/.local/bin` is added to PATH at start.
- **Detail pane:** description, homepage, the CLI badge, the set it belongs to, the lists it came from ("Listed by"), and the recipe's setup tip.
- **Enter (or click) on an installed app:** launches it in a tetron-wm window; coding agents and the AI category first ask for a working directory; CLI tools run with `--help` and stay in a shell.
- **Enter on a missing app:** opens a terminal window titled `install: NAME` that runs one shell command and stays open afterwards (closing it rescans PATH and rebuilds the launcher). The command tries, in order:
  1. on macOS, Homebrew when the app has a brew name;
  2. apt, dnf or pacman, each only when that manager exists and lists the package name (`apt-cache show`, `dnf info`, `pacman -Si`), with sudo unless already root;
  3. else the verified upstream recipe (its install command; a missing toolchain such as cargo, go or uv is offered first), or `brew install` by name on Linux;
  4. else, for an app with no package names and no verified recipe, a best-effort chain: the package manager by command name, `cargo install`, `go install <repo>@latest`, then brew if present;
  5. it always ends by printing the homepage, so the user can finish by hand.
- **Safety:** package names from a downloaded catalog are used only when they contain letters, digits and `. _ + - / @`; anything else is ignored.
- **Not done by the Store:** it installs one app at a time, never a collection; it does not use the release fallback of section 4; it asks no confirmation (the terminal window shows everything and sudo asks for the password).

## 3. Settings > App Collections

Source: `src/appsdlg.rs`, `src/collections.rs`, `src/settings.rs`. tetron-appstore owns the collections: Settings asks `tetron-appstore collection list --json` what is chosen and missing, and runs `tetron-appstore collection install` and `remove` in a terminal window. The Store and the command line use the same command, so all three give one answer.

### What it shows

- `Chosen: <collections>, N missing`: the collections tetron-appstore records as chosen (`~/.local/state/tetron-appstore/collections.json`; on its first run it imports the collection debs dpkg has and the `size` in `~/.config/tetron-wm/suite-state`), and how many of their apps are missing here.
- One box per collection of the catalog (desktop, essentials, recommended, extras), ticked when chosen. Each row says `all installed`, `N missing`, `N to add` (ticked, not chosen yet), `remove` (chosen, unticked) or `N apps`.
- Ticking a collection also ticks the collections it advises (recommended advises essentials and desktop); they can be unticked again. The help line names the advised collections left unticked.
- `[x] also the apps with their own installers`: ticked by default; unticked passes `--no-scripts`.
- `[ Apply ]`.
- Without a tetron-appstore that has the `collection` command, the row reads `needs tetron-appstore` and Enter opens a window that installs it.

**How "missing" is counted:** by tetron-appstore's presence checks (section 5) over the collection's suite list rows: `gui` rows only with a desktop session, `gpm` only with a mouse device, `services` never, the helper scripts only when tetron-wm is not the apt package, `release` rows once.

### Apply

Apply opens a confirmation with focus on Cancel. It lists the apps to install (each once; "(its own installer)" and "(release download)" marked) and, for each chosen collection that was unticked, what `tetron-appstore collection plan NAME --remove --json` says removing it takes: only the apps tetron-appstore installed for it that no other chosen collection lists, and its collection deb. On apt hosts it shows the download size and disk growth from apt (computed in the background); in a live session the RAM-backed free space, with a warning when the change does not fit. OK stays off until the end of the list has been on screen.

OK opens a terminal window that runs `tetron-appstore collection install NAME... --yes` (plus `--no-scripts`) for the ticked collections that are new or have missing apps, then `tetron-appstore collection remove NAME... --yes` for the unticked ones, writes each exit status to the tetron-wm log and waits for Enter.

**Remove** never touches an app tetron-appstore did not install, nor a package another installed package needs: apt is asked first (`apt-get -s remove`) and such a package stays.

### On a tetron-nixos machine

The dialog is the same; the manager is [tetron-nixos-upgrade](https://github.com/tetronos/tetron-nixos) (tetron-nixos 0.16), chosen when it is on PATH and reports an installed machine (WMNIX-009). `list` and `plan --remove` answer in tetron-appstore's documents. The confirmation shows the download and unpacked size from a dry build of the system (it takes a while, so it arrives after the dialog opens). OK opens a window that starts `tetron-nixos-upgrade@add-NAME:NAME` and then `tetron-nixos-upgrade@remove-NAME:NAME` with `systemctl start --wait` and tails `/var/log/tetron-nixos-upgrade.log`. A failed rebuild leaves the system and its collection list unchanged; the previous generation stays in the boot menu. On a live session the row says tetron-nixos must be installed first.

## 4. The suite installer (`install-tetron-wm-suite.sh`)

Run by `curl -fsSL https://tetronos.github.io/tetron-wm/install.sh | bash`, by the tetronos installer (`curl -fsSL https://tetronos.github.io/install.sh | bash`), by the in-app updater, and by Settings (section 3). Piped from the web it uses `main`; a push to main is live at once. Full option list: `install-tetron-wm-suite.sh --help`.

Order of the app steps:

1. **Collection:** `--size` if given (`--no-extras` means minimal), else asked ("minimal / essentials / recommended / extras", default essentials); `-y` takes essentials.
2. **List:** `--apps-list FILE` when given and valid; else tetron-appstore's published `https://tetronos.github.io/tetron-appstore/suite-apps.txt`; else `https://tetronos.github.io/apt/lists/<minor>/suite-apps.txt`; else `tetron-wm suite-apps` of an installed tetron-wm; else tetron-appstore's raw file on main. With none, no apps are installed and it says so.
3. **Services:** PipeWire, NetworkManager, BlueZ, asked separately (default no) when missing; installed after step 8.
4. **Collection packages or one by one:**
   - on Debian and Ubuntu when tetron-wm is (or becomes) the apt package and the release has collection packages: the packages for the collection are downloaded from the release, checked against their `.sha256`, installed with apt, then any Recommends apt left out are installed and marked automatic;
   - otherwise the missing packages of the collection are installed with the host's package manager (apt, dnf, pacman, or brew on macOS). On apt hosts, names apt has no candidate for are skipped first, each with a line "skipping NAME: apt has no package of that name here", since one unknown name makes apt refuse the whole batch.
5. **A failed batch** (WMINST-015) is judged by what the package manager lists as installed, not by its exit status: the packages not installed are retried one by one, and only those still missing are named. With `--yes`, or without a terminal on stdin, apt runs with `DEBIAN_FRONTEND=noninteractive`, so no configuration question (console-setup asks one) blocks or fails the batch.
6. **tetron-browser** (WMINST-014), when still missing on Linux x86_64: the latest release, the `.deb` with apt on Debian and Ubuntu, else the zip under `~/.local/share/tetron-browser` with `~/.local/bin/tetron-browser`; checked against its `.sha256`.
7. **Release fallbacks** (WMINST-015): each `release` member still missing comes from the latest GitHub release of its repository: a `.deb` with apt (Debian and Ubuntu only) or a `.tar.gz` whose command goes to `~/.local/bin`. The file must match the SHA256 digest GitHub lists for it, or it is not installed. Then brew, when installed, for any member still missing. What is still missing is named in one line: "not installed (no package here, no release to fall back on): ...".
8. **Apps with their own installers** (unless `--no-scripts`): fresh (apt from the tetronos repo first, else its installer; brew on macOS), uv, catt and casttui, the Nerd Font (apt `tetronos-nerd-font-symbols` first, else the font files), opencode, then croft, freebuff and the uv tools of recommended, and the helper scripts when tetron-wm is not the apt package.
9. **State:** `~/.config/tetron-wm/suite-state` records `size` and `method`.
10. **Result:** exit 0, or "finished with problems: ..." and exit 1.

`--dry-run` prints the plan (collection, method, the apps that would be added) and changes nothing. Every step is idempotent: a second run installs nothing new.

## 5. How "installed" is decided

| Check | Suite installer and Settings | Store |
|---|---|---|
| a command | on PATH, or in `~/.local/bin`, `/usr/sbin`, `/sbin` | on PATH (`~/.local/bin` is added to PATH at start) |
| `a\|b` | any of them | n/a |
| `consolefonts` | a file in `/usr/share/consolefonts` or `/usr/lib/kbd/consolefonts` | n/a |
| `font=NAME` | `fc-list` has it (else DejaVu Sans Mono files) | n/a |
| `nerd-font` | `fc-list` has a Nerd Font (else the symbols font files) | n/a |
| `yt-dlp` | `~/.local/bin/yt-dlp` only (the uv copy; a distribution's falls behind the sites) | on PATH |
| helpers | `tetron-wm-startpage` present | n/a |

## 6. Known differences and gaps (to be removed by the planned engine)

- Three install engines: the Store (shell command per app), Settings (the suite installer from the release tag) and the suite installer (from main when piped). The same app can install on one path and fail on another.
- The release fallback of section 4, step 7 exists only in the suite installer; the Store does not use it.
- Settings uses the installer of its own release tag, so suite installer fixes reach it one release later.
- Settings counts a package row as installable when any distribution has a name for it, not only this machine's package manager; the installer then reports it as missing.
- Apps with no package and no release on a distribution stay missing there. Known: newsboat on Ubuntu 24.04 (Debian 13 and LMDE 7 have it; it publishes no release binaries).
- No way yet to add one's own apps to a collection or to leave an app out.

## Reference

- Specs: WMINST-001 (collections in tetron-appstore), WMINST-002, WMINST-007, WMINST-011 (the Apps dialog), WMINST-013 (install method), WMINST-014 (tetron-browser from its release), WMINST-015 (release fallbacks, failed batches), WMCAT-001 to WMCAT-005 (catalog, Update list, Store install order), in `spec/`.
- Related docs: `docs/INSTALL_tetron-wm_methods_and_sizes.md` (install methods and setups), `docs/DEPENDENCIES_tetron-wm_recommended_installs.md` (what each app is for).
