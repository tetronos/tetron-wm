"""Packaging and install requirements for tetron-wm (WMDEB-*, WMINST-*).
Only packaging lives here; the rest of tetron-wm follows CLAUDE.md."""
from libspec import Requirement


class MissingToolAudit(Requirement):
    """REQUIREMENT-ID: WMDEB-001

    Every outside program tetron-wm runs is checked before use or fails
    visibly: no crash, no hang of the render loop, no menu item that fails
    silently. Every spawn goes through `run_capped`/`run_capped_status` or
    runs off the render loop.
    """


class ThemeSearchList(Requirement):
    """REQUIREMENT-ID: WMDEB-002

    Theme files are looked up in an ordered list of directories; a name in an
    earlier directory wins:
    1. `$TETRON_WM_THEMES_DIR` when set, and then only that directory;
    2. `theme_dir` from config.toml when set, else `<config dir>/themes`
       (`~/.config/tetron-wm/themes`);
    3. `$XDG_DATA_HOME/tetron-wm/themes` (default
       `~/.local/share/tetron-wm/themes`, where in-app downloads go);
    4. each `$XDG_DATA_DIRS` entry (default `/usr/local/share:/usr/share`)
       plus `tetron-wm/themes`, for a later themes package.
    Missing directories are skipped. A theme's relative wallpaper path
    resolves against the directory the theme came from. The 4 built-in
    presets need no file. The example config is compiled into the binary;
    `tetron-wm config init` writes it to the config path only when no file
    is there, and says so either way.
    """


class SettingsRework(Requirement):
    """REQUIREMENT-ID: WMDEB-003

    Settings opens on Appearance. Config Edit (open, create from
    the example, reset with a confirm and a .bak, reload). Appearance > Get
    more themes lists `themes/` on main through the GitHub contents API and
    downloads missing .toml/.jpg/.jpeg/.png/.webp into the data dir, off the
    render loop, with a clear message on a 403 rate limit.
    """


class PrefixedHelperNames(Requirement):
    """REQUIREMENT-ID: WMDEB-004

    The bundled helper scripts carry a tetron prefix so no generic name lands
    on PATH: `tetron-wm-startpage` (part of the desktop, its data lives in
    `~/.config/tetron-wm`) and `tetron-aimode` (an independent terminal app).
    They install on PATH like any app (`/usr/bin` from the deb, `~/.local/bin`
    from the suite installer) and the launcher finds them there. No
    compatibility for the old bare names `startpage` and `aimode`.
    """


class DpkgAwareUpdater(Requirement):
    """REQUIREMENT-ID: WMDEB-005

    One install method per host. On a host where dpkg owns tetron-wm
    (`/var/lib/dpkg/info/tetron-wm.list`), nothing writes over the packaged
    binary: Settings > Updates installs the new release .deb with apt in a
    terminal window, and the dev channel refuses. The update check runs off
    the render loop.

    install.sh on a dpkg host: package installed -> the release .deb upgrades
    it through apt, or, with no .deb in the release, nothing changes and it
    exits 3; a raw copy -> upgraded in place with a note; neither -> the
    .deb when the release has one, else the raw binary. The .deb is checked
    against its .sha256 first. Callers (Settings > Updates, Systems > Add
    Remote) never fall back to a source build after exit 3.
    """


class LeanDeb(Requirement):
    """REQUIREMENT-ID: WMDEB-006

    `packaging/deb.toml`: the binary, the helpers `tetron-wm-startpage` and
    `tetron-aimode` in usr/bin (WMDEB-004), and the docs in
    usr/share/doc/tetron-wm (with `packaging/parity.toml`, which the
    TetronOS build checks its Desktop ISO against); Depends computed from the ELF only; no declared
    Depends or Recommends (python3, curl and the feature tools are
    Suggests, by their Debian names); no maintainer scripts. `apt install`
    of the deb on a fresh Debian 13 adds exactly one package. Release CI
    builds it from the released Linux binaries with the build-deb action
    pinned by commit SHA, tests the install in a clean container, and
    attaches the .deb and its .sha256 to the release, named
    `tetron-wm_<version>-<rev>_<arch>.deb` as install.sh expects (WMDEB-005).
    """


class DesktopMetapackage(Requirement):
    """REQUIREMENT-ID: WMDEB-007

    `tetron-wm-desktop` (`packaging/desktop.toml`, a metapackage: no
    binary, Architecture all) Depends `tetron-wm (>= {minor})`, so any
    later tetron-wm satisfies it and it never blocks an upgrade, and
    `tetron-appstore`, which Settings > App Collections and the Store run
    (from the tetronos apt repo, amd64 and arm64), and Recommends the apps
    tetron-wm calls (the tetron-wm-tools set of WMINST-001, less tetron-appstore), by
    names present in Debian 12 and 13 and Ubuntu 22.04 and 24.04 (apt installs Recommends by default, so
    `apt install tetron-wm-desktop` brings the full set). One Recommends
    is the exception to those names, from the tetronos apt repo
    (https://tetronos.github.io/apt): tetron-browser (amd64), the web
    browser tetron-wm opens pages in; apt skips it where that repo is not
    configured or has no build for the architecture, and the suite
    script's one-by-one apt path skips every name apt has no candidate
    for, so a missing one never fails the batch. Services
    (pipewire, wireplumber, network-manager, bluez) and kmscon are
    Suggests, as are age and openssh-server (an SSH server must never
    start just because the desktop set was installed). Tools Debian does not package (carbonyl, fresh,
    casttui, catt, uv, opencode, a symbols Nerd Font) stay with the
    installer scripts; catt and casttui join the suite script's desktop
    tier (WMDEB-008). Release CI builds it once, on the amd64 job, and tests it by
    installing it together with that job's tetron-wm .deb in a clean
    container with the tetronos apt repo configured, Recommends included.

    It ships no systemd unit. The full screen waiter template
    /usr/lib/systemd/system/tetron-wm-fullscreen@.service (instance = user
    name, `User=%i`, VT 9, `/usr/bin/tetron-wm fullscreen-waiter --vt 9`) is
    the separate package `tetron-wm-fullscreen` (Architecture all, Depends
    `tetron-wm (>= {minor})`, only a Suggests of this one, no maintainer
    scripts, nothing enabled). Settings > Windows switches the waiter instance
    of the running user (the unit an older suite installer wrote,
    `tetron-wm-fullscreen.service`, wins where it exists). The suite script
    enables the template instance when the unit is installed and the VT is 9,
    replacing a unit it wrote earlier.

    The app server user unit /usr/lib/systemd/user/tetron-wm-apphost.service
    (through a login shell, for the PATH and locale of a login) is shipped by
    the `tetron-wm` package (WMDEB-006), not enabled (mkdeb forbids a package
    enabling a service). Settings > Windows > Keep apps alive and
    `tetron-wm service install` install the per-user service (launchd on
    macOS, systemd --user, or a ~/.profile block); the TetronOS Desktop
    enables the packaged unit for every user. The daemon starts the unit when
    it is enabled for the user and otherwise spawns the apphost itself, as
    tmux starts its server on first use.
    """


class UpgradeFromPublished(Requirement):
    """REQUIREMENT-ID: WMDEB-012

    A file that moves from one package to another is declared in the
    receiving package with Breaks and Replaces of the giving package below
    the version that gave it up, so apt upgrades without dpkg's "trying to
    overwrite": the systemd units left tetron-wm-desktop in 0.15.44 for
    tetron-wm (tetron-wm-apphost.service) and tetron-wm-fullscreen
    (tetron-wm-fullscreen@.service). packaging/test-upgrade.sh installs the
    published packages from the tetronos apt repo, upgrades them to the new
    debs and checks every file of each new deb is owned by it; release CI
    runs it before anything is attached, and the packaging workflow runs it
    on every pull request that touches packaging. A release is a draft
    until every build job passed, then published in one step, so a failed
    job publishes nothing.
    """


class EssentialsMetapackage(Requirement):
    """REQUIREMENT-ID: WMDEB-010

    `tetron-wm-essentials` (a metapackage, Architecture all, built and
    published by tetron-appstore's catalog release from its
    `packaging/essentials.toml`, not by tetron-wm) depends on no other
    collection package and Recommends the essentials set of WMINST-001: one good pick per need
    (files and disks, system, an editor, web, network, images,
    programming, sound). tetron-wm-desktop keeps the tools tetron-wm's own
    features call (WMDEB-007). A Recommends missing on a release is skipped
    by apt.
    """


class RecommendedMetapackage(Requirement):
    """REQUIREMENT-ID: WMDEB-011

    `tetron-wm-recommended` (a metapackage, Architecture all, built by
    tetron-appstore like tetron-wm-essentials) depends on no other
    collection package and Recommends the recommended set of WMINST-001: a curated pick in every
    category. A package it brings that has a service or a firewall is
    installed, never enabled, by this package.
    """


class ExtrasMetapackage(Requirement):
    """REQUIREMENT-ID: WMDEB-009

    `tetron-wm-extras` (a metapackage, Architecture all, built by
    tetron-appstore like tetron-wm-essentials) depends on no other
    collection package and Recommends the extras set of WMINST-001, further
    apps for special needs (empty while none is chosen). The collection
    packages stand alone, so each installs only its own set; the suite
    installer's sizes install them together: minimal (tetron-wm), essentials
    (tetron-wm-desktop and tetron-wm-essentials), recommended (and
    tetron-wm-recommended), extras (and tetron-wm-extras). A system with
    the older chained packages keeps them through tetron-appstore's
    `collection migrate`, which marks one apt installed as a dependency as
    manually installed. tetron-wm's release CI builds tetron-wm-desktop
    once, on the amd64 job, and checks its Recommends install together
    with the tetron-wm deb; tetron-appstore's catalog release builds and
    checks the other three, versioned 0.15.N on their own (its
    `packaging/VERSION`, above the last ones tetron-wm built, so apt
    upgrades to them).
    """


class SuiteScriptOnDpkgHost(Requirement):
    """REQUIREMENT-ID: WMDEB-008

    The suite script installs the deb on a dpkg host, converts a raw install,
    downloads themes through the same directory listing, and ends with one
    tetron-wm on the host. Carried out by WMINST-002 (install matrix plan).
    """


class AppListSingleSource(Requirement):
    """REQUIREMENT-ID: WMINST-001

    The app sets are tetron-appstore's collections, defined once there
    (`collections/<name>.toml`, one app id per line): tetron-wm-tools (the
    tools tetron-wm's features call; desktop in older catalogs),
    essentials, recommended and extras. Each stands alone; a larger one
    advises the smaller ones, which a picker ticks with it. tetron-appstore's build writes the suite
    installer's list, `assets/suite-apps.txt` (one
    `collection:group:check:apt:dnf:pacman:brew` line per member with a check,
    `collection:script:name` per app installed by its own method,
    `collection:release:check:repo:amd64-asset:arm64-asset` per member with a
    release to fall back on; tetron-wm-tools lines keep the name desktop,
    which a reader that knows only sizes reads as essentials), carried in the catalog as `suite_apps`, and the
    Recommends of each collection's metapackage. tetron-wm has no app list:
    it reads the suite list from the catalog (`tetron_catalog::suite_apps`),
    and `packaging/desktop.toml` Recommends exactly what the catalog's
    tetron-wm-tools collection recommends, less its Depends (CON-WD05), so
    a change to that collection reaches tetron-wm-desktop at the next tetron-wm release that
    updates the crate.
    """


class SuiteScriptSizes(Requirement):
    """REQUIREMENT-ID: WMINST-002

    Depends on WMINST-001 and WMDEB-005; carries out WMDEB-008 and the plan's
    WMINST-003 (other systems), since both replace the same hand-written
    lists. `install-tetron-wm-suite.sh`:

    - When a tetron-appstore with the `collection` command is installed (on
      PATH or in ~/.local/bin), the apps step is `tetron-appstore collection
      install <the size's collections> --yes` (essentials: desktop and
      essentials; each larger size adds its own; `--no-scripts` passed on),
      and the steps below that install apps are skipped.
    - Asks every user the size: minimal (tetron-wm only), essentials (the
      default, preselected), recommended or extras; `--size` answers it,
      `-y` takes essentials, `--no-extras` means minimal, `--extras` keeps
      the default. The older size name desktop is read as essentials.
    - Reads the apps from `assets/suite-apps.txt` (the checkout's copy when
      run from one, else fetched from the branch), never from lists of its
      own. A size installs its lines and the smaller sizes' lines; gui
      lines only with a desktop session; services lines only after their
      own question (default no).
    - On a Debian or Ubuntu host where tetron-wm is the apt package and the
      release has the size's metapackages (essentials: tetron-wm-desktop and
      tetron-wm-essentials; each larger size adds its own), installs them from the
      release (checked against its .sha256) with apt, so apt tracks the set,
      with Recommends forced on (a system may turn them off; TetronOS images
      do). It then installs by name, marked automatic, any Recommends group
      of the installed size debs that is still missing with a candidate (a
      rerun over a size installed without its Recommends), and ends with
      exit status 1, naming them, when any stays missing.
      Otherwise (tetron-wm not from the package, or no metapackage in the
      release) it installs the same apps one by one with the package
      manager. A metapackage is never installed next to a raw tetron-wm,
      since it would add a second copy.
    - On a dpkg host where tetron-wm is a raw copy and the release has the
      tetron-wm .deb, offers to convert it (default no; `--convert` answers
      yes): removes the raw copy, then installs the package.
    - Installs the script-only apps of the size (fresh, uv where not
      packaged, catt, casttui, the symbols Nerd Font, and the helper scripts
      when tetron-wm is not the deb), unless `--no-scripts` is given, and
      calls install.sh with its own dependency step skipped.
    - Downloads the themes listed in `themes/` on the branch (GitHub
      contents API) into `~/.local/share/tetron-wm/themes`, falling back to
      the built-in list when the listing fails; never overwrites a file.
    - Skips gpm on a Linux machine without a mouse device
      (/dev/input/mice): Debian's gpm fails to configure there and leaves a
      broken package (gpm stays a desktop Recommends; the suite installer
      guards it). One by one it is left out; through the
      metapackage it is excluded with `gpm-` in the same apt command. Systems > Add Remote
      installs gpm on a remote only when it has a mouse device too (over
      ssh the mouse comes from the local terminal, not gpm).
    - Records `size` and `method` (deb or raw) in `suite-state`.
    - `--dry-run` prints the size, method and every package it would
      install. Release URL and tag can be overridden (tests).
    """


class InstallShBinaryOnly(Requirement):
    """REQUIREMENT-ID: WMINST-004

    `install.sh` installs only tetron-wm: the deb or the raw binary per
    WMDEB-005. Its optional-dependency step is removed (the apps belong to
    the suite script's sizes); at the end it prints the suite script
    command for the apps, unless the suite script called it
    (TETRON_WM_SKIP_DEPS=1). TETRON_WM_INSTALL_DEPS is no longer read.
    When it installs or upgrades the tetron-wm deb and any of the
    metapackages tetron-wm-desktop, -essentials, -recommended or -extras is
    installed, the release's matching metapackage debs
    are checked against their .sha256 and installed in the same apt
    command, so a release's new Recommends reach existing machines. Systems > Add Remote no longer sets
    TETRON_WM_INSTALL_DEPS.
    """


class InstallMethodAndSize(Requirement):
    """REQUIREMENT-ID: WMINST-005

    tetron-wm knows how it was installed and which app collections are
    chosen, without a shell-out: the method is "apt package" when dpkg owns
    the running binary, "cargo" when it runs from a cargo bin directory,
    else "binary"; the chosen collections are the names in tetron-appstore's
    state file (`$XDG_STATE_HOME/tetron-appstore/collections.json`, default
    `~/.local/state`), and before that file exists what tetron-appstore
    imports on its first run: the installed collection debs
    (tetron-wm-desktop, -essentials, -recommended, -extras) and the ladder
    of the `size` in the suite script's `~/.config/tetron-wm/suite-state`
    (desktop read as essentials). None chosen reads "none". Settings > About
    shows both. `packaging/desktop.toml` suggests `kmscon (>= 9.1)`, since
    Debian 12 ships kmscon 9.0.0 without truecolor and mouse passthrough.
    """


class SettingsAppsRow(Requirement):
    """REQUIREMENT-ID: WMINST-007

    Depends on WMINST-002 and WMINST-005. Settings > App Collections has a
    row showing the chosen collections and how many of their apps are
    missing ("desktop, essentials, 3 missing"). tetron-appstore answers
    which apps are missing (`tetron-appstore collection list --json`, its
    presence checks: the collection's rows, package rows only where this
    OS has a name for them, gui rows only with a desktop session, gpm only
    with a mouse device, never the services, the helper scripts only when
    tetron-wm is not the deb), so Settings, the Store and the command line
    give one answer. The row re-reads it when General is entered. Enter
    opens the Apps dialog (WMINST-011). A tetron-appstore has the
    `collection` command when `tetron-appstore --version` (which every
    release answers and exits) gives 0.15.5 or later; an older one reads any
    other arguments as a Store search and would open the full-screen Store,
    so it is never given them. Every call gets no input and is stopped after
    20 seconds, so a call that hangs cannot freeze tetron-wm. Without a
    tetron-appstore that has the command, the row reads "needs
    tetron-appstore" and Enter opens a terminal window that installs it:
    with apt and the tetronos apt source (or a tetron-appstore candidate),
    `sudo apt-get update` then `sudo apt-get install tetron-appstore` (the
    version of the configured repositories; a live image has no package
    lists until an update), else its install.sh, the same as the Store row. The suite installer applies the
    same version check before it hands apps to tetron-appstore.
    """


class SettingsAppsDialog(Requirement):
    """REQUIREMENT-ID: WMINST-011

    Depends on WMINST-007. The Apps dialog, inside Settings, lists every
    collection of the catalog (tetron-appstore's `collection list --json`,
    read when the dialog opens) as a box, ticked when the collection is
    chosen, each with how many of its apps are missing here (or "to add"
    when not chosen); a box "also the apps with their own installers",
    ticked by default; and an Apply row. Ticking a collection also ticks the
    collections it advises (recommended advises essentials and desktop),
    which the user may untick again; the selected collection's description
    and the advised ones it does not have ticked are shown below the list.
    Up and Down move, Space or Enter flip a box, Left / Right flip a box
    too, Enter on Apply goes on, Esc closes; section changes wait until it is
    closed.

    Apply opens a confirmation, with focus on Cancel (Left / Right switch
    the buttons, Esc goes back). It lists the missing apps of the ticked
    collections (each once; an app with its own installer marked "its own
    installer", left out when the box is not ticked), and the apps the
    unticked chosen collections would remove (`tetron-appstore collection
    plan NAME... --remove --json`: only what tetron-appstore installed for
    them and no other chosen collection lists, plus their collection debs;
    apt is asked first and a package another one needs stays). It gives
    the counts, on an apt host the download size of the packages to install
    (`apt-cache policy` keeps the names this release has and that are not
    installed, `apt-get install --print-uris` sums the sizes, run as the
    user off the main loop; "unknown" with no package lists), that it needs
    the network and the sudo password, and, in a live session (a live
    medium and an overlay or tmpfs root, so changes are kept in RAM), the
    free room on / and what the change needs (download plus apt's disk
    growth plus 150 MB per app with its own installer), with a NOT ENOUGH
    ROOM warning when it does not fit; Install stays possible. Until the
    last line of the list has been on screen, Enter on the OK button pages
    down instead. OK runs, in a terminal window, `tetron-appstore collection
    install NAME... --yes` (with `--no-scripts` when the box is not ticked)
    for the ticked collections that are new or have missing apps, then
    `tetron-appstore collection remove NAME... --yes` for the unticked
    chosen ones. Nothing to change: Apply says so and opens nothing. All
    text wraps at the panel width. On a Nix install the dialog does not
    open: Nix owns the apps.
    """


class ScriptAppsFromAptFirst(Requirement):
    """REQUIREMENT-ID: WMINST-008

    On an apt host, the suite script installs a script-only app with apt
    when apt has a candidate for its package (the tetronos apt repo is
    configured): fresh as fresh-editor (upstream's own .deb, mirrored
    unchanged), the Nerd Font as tetronos-nerd-font-symbols, casttui as
    casttui. Only where apt has none does it use the app's own method
    (fresh's installer, the Nerd Font download into ~/.local/share/fonts,
    `uv tool install`). uv and catt keep their own methods everywhere:
    each has its own updater (WMINST-009).
    """


class ToolSelfUpdates(Requirement):
    """REQUIREMENT-ID: WMINST-009

    Settings > Updates (every update command that installs something) first
    updates the apps that keep their own updater: when uv is on PATH or in
    ~/.local/bin it runs `uv self update` (only for a uv no package owns;
    errors ignored) and `uv tool upgrade --all` (catt, and casttui where it
    came from uv), logs the step to the tetron-wm log, and goes on to
    the tetron-wm update whatever their result.
    """


class OpencodeForTheAssistant(Requirement):
    """REQUIREMENT-ID: WMINST-010

    opencode, the agent the ✦ Assistant runs by default, comes with the
    essentials size: an `essentials:script:opencode` row in the app list. On Linux
    the suite script takes upstream's GitHub "latest" release, its stable
    channel (the one its own installer and npm `latest` follow), downloads
    the tarball for this CPU (opencode-linux-x64, x64-baseline without
    AVX2, arm64, with -musl on musl systems), installs it into ~/.local/bin
    only when it matches the sha256 digest GitHub records for the asset
    (1.x releases carry no SHA256SUMS); on macOS Homebrew. Settings >
    Updates, after the uv step, replaces ~/.local/bin/opencode the same way
    when that release differs from `opencode --version` (not `opencode
    upgrade`, which installs a second copy in ~/.opencode/bin). Settings >
    App Collections counts it when missing.
    """


class RecommendedScriptApps(Requirement):
    """REQUIREMENT-ID: WMINST-012

    Depends on WMINST-002 and WMINST-009. The recommended size brings five
    apps no distribution packages, as `recommended:script:<name>` rows in
    the app list (left out with --no-scripts, counted by Settings >
    App Collections when missing): pyradio (`uv tool install` from its git
    repository with its Python dependencies), llm (`uv tool install llm
    --with llm-ollama`) and yt-dlp (`uv tool install
    yt-dlp[default,deno]`, deno being the JS runtime it needs for YouTube,
    kept inside the tool's venv),
    which Settings > Updates upgrades with the other uv tools (yt-dlp
    counts as present only in ~/.local/bin: a distribution's copy, such as
    the one mpv's Recommends brings on Debian, falls behind the sites); croft, its
    musl release for this CPU, installed into ~/.local/bin only when it
    matches the release's SHA256SUMS (croft updates itself); freebuff, the
    native binary its npm launcher would fetch from codebuff.com
    (linux-x64, x64-baseline without AVX2, arm64), installed only when it
    matches the sha256 the npm package lists for that target
    (binaryChecksums), into ~/.local/share/freebuff with tree-sitter.wasm
    and a version file, linked from ~/.local/bin/freebuff, so no node is
    needed. Settings > Updates, after the opencode step, replaces it the
    same way when npm lists another version. croft and freebuff are Linux
    only here.
    """


class InstallGuide(Requirement):
    """REQUIREMENT-ID: WMINST-006

    `docs/INSTALL_tetron-wm_methods_and_sizes.md` is the user-facing guide:
    the ways to install (suite script, install.sh, debs, source), the three
    sizes and what each brings, the setups (console levels), the matrix of
    method by size, how each is updated and removed, and how to grow the
    size later (suite script `--size`, Settings > App Collections). The
    README's Install section links to it.
    """


class InstallMethodChoice(Requirement):
    """REQUIREMENT-ID: WMINST-013

    Depends on WMDEB-005, WMINST-002 and WMINST-005. One install method per
    host, chosen by the user: `deb` (the tetron-wm package, managed by apt)
    or `binary` (a release binary, or an own build from a clone). Both
    installers take it: `install.sh` reads `TETRON_WM_METHOD` (deb |
    binary) and `TETRON_WM_FROM_CLONE` (a tetron-wm checkout, implies
    binary); the suite script takes `--method deb|binary` and
    `--from-clone DIR` and passes them on, and the tetronos installer
    (`tetronos.github.io/install.sh`) hands its arguments to the suite
    script. Without a method install.sh keeps WMDEB-005, except on a host
    with an own build, where it changes nothing and exits 4 so a rerun or
    an update never writes over the own build.

    deb: on a Debian or Ubuntu host the release .deb is installed as in
    WMDEB-005, and the tetronos apt repository is added so `apt upgrade`
    updates tetron-wm from then on. The repository files belong to the
    `tetronos-apt-source` package (its sources file is a conffile), so
    the installer never writes them: it downloads the archive key, checks
    it against the SHA256 pinned in install.sh, lets apt check the
    repository with that key from a temporary source list, and installs
    `tetronos-apt-source` from it, keeping a sources file the user made
    (`--force-confold`). Skipped when the package is installed (TetronOS),
    when another sources file already names the repository, with
    `TETRON_WM_NO_APT_REPO=1`, or with a local release
    (`TETRON_WM_RELEASES_URL`); a failure is a warning and the release
    .deb still installs. An own build is undone first (below); a raw copy
    is removed and user units that name it are pointed at
    `/usr/bin/tetron-wm`. deb on a host without dpkg and apt-get exits 2.

    binary on a host where the tetron-wm package is installed keeps the
    package and diverts its binary (`dpkg-divert --local --rename
    --divert /usr/bin/tetron-wm.packaged`), then puts the binary at
    `/usr/bin/tetron-wm`: metapackages (tetron-wm-desktop and the sizes,
    tetronos-desktop on TetronOS), system units and autostart keep working
    and run it, and an apt upgrade of the package writes only the
    diverted file. Without the package the binary replaces a raw copy
    where it is (keeping user units), else goes to TETRON_WM_BIN_DIR.
    Going back to deb removes the own binary and the diversion
    (`--rename`, so the packaged binary returns; reinstalled when it is
    missing). Repository files stay when switching to binary.

    Own build: `cargo build --release` in the clone, then
    `target/release/tetron-wm --version` must run; a failed build or check
    changes nothing. Without cargo it exits 1 and names rustup.

    Every new binary is copied beside its target and renamed over it, so a
    running tetron-wm is never written into. A live session (overlay or
    tmpfs root) gets a warning that the change is lost at reboot.

    tetron-wm reads the diversion from `/var/lib/dpkg/diversions`: a
    running `/usr/bin/tetron-wm` diverted there is not the package, so
    Settings > About shows "own build (package diverted)", and Settings >
    Updates does not run apt or install.sh; it shows the commands to
    rebuild from the clone or to go back to deb. The suite script records
    `method deb | binary | own` in `suite-state`, offers the choice when
    asked (`--method`, else a question on a Debian or Ubuntu host that
    has a tty, default the current method), `--convert` is read as
    `--method deb`, and `--dry-run` prints the method and the clone.
    `--uninstall --purge` on a diverted host removes the own binary and
    the diversion before removing the packages.
    """


class TetronBrowserFromRelease(Requirement):
    """REQUIREMENT-ID: WMINST-014

    Depends on WMINST-002 and WMINST-013. tetron-browser, in the desktop
    set, is a package of the tetronos apt repository only, which is added
    by the deb method alone. When the suite script installs a size with
    it and it is still missing afterwards on Linux x86_64 (apt had no
    candidate, or another distribution), the script installs the latest
    tetron-browser release: the .deb with apt on Debian and Ubuntu, else
    the zip unpacked into `~/.local/share/tetron-browser` with
    `~/.local/bin/tetron-browser` linked to it; each checked against its
    .sha256 first. A failure names tetron-browser in the final problems
    (exit 1) instead of passing silently. `--dry-run` lists it.
    """


class SuiteAppsFallBackAndReportByState(Requirement):
    """REQUIREMENT-ID: WMINST-015

    Depends on WMINST-002 and WMINST-014. A member of the chosen app
    collection that is still missing after the package manager ran (the
    distribution has no package of that name, for example Ubuntu 24.04
    lacks fastfetch, glow, xh and lazygit) is installed from the GitHub
    release named for it in the app list's release lines (from the
    app file's `[install.release]` in tetron-appstore): a .deb
    with apt on Debian and Ubuntu, or a .tar.gz whose command goes to
    `~/.local/bin`. The asset must match the SHA256 digest GitHub lists for
    it, or it is not installed. Then brew, when installed, for what is
    still missing. Members missing after that are named in one line.
    Presence counts `~/.local/bin`, `/usr/sbin` and `/sbin` as well as
    PATH. A failed package batch is judged by what the package manager
    lists as installed, not by its exit status: the packages not installed
    are retried one by one and only those still missing are named. With
    `--yes`, or without a terminal on stdin, apt runs with
    `DEBIAN_FRONTEND=noninteractive`, so no debconf question (console-setup
    asks one) blocks or fails the batch. A second run installs nothing.
    """


class SuiteConsoleNeverHangsBoot(Requirement):
    """REQUIREMENT-ID: WMINST-016

    Depends on WMINST-002. The suite script's console step must never leave a
    machine that hangs at boot. vtium@.service up to 0.1.0~alpha.12-1tetronos1
    (and upstream's through alpha.14) orders Before=display-manager.service and
    After=plymouth-quit-wait.service; enabled at boot next to an enabled display
    manager, a boot with a splash screen hangs (the display manager waits for
    vtium, vtium for plymouth, plymouth for the display manager). systemd sees no
    cycle, so systemd-analyze verify does not catch it. kmsconvt@ and getty@ lack
    the Before= line.

    The display manager is the unit display-manager.service resolves to; the
    unit text (systemctl cat vtium@.service) decides whether vtium waits on it,
    because a drop-in can not remove an ordering and systemctl show resolves the
    alias to the display manager's own name. With both, the console step does not
    enable vtium, says why and how to fix it (update vtium, run --console again),
    and reports the step as failed. The console VT is 3 with or without a display
    manager (WMINST-017). install-vtium.sh updates such a vtium from apt
    when vtium is already installed and its --check fails on a vtium boot link next
    to a display manager. `--repair` updates vtium from apt and, if the unit still
    waits, removes the getty.target.wants/vtium@ttyN and autovt@ttyN links (works
    over SSH and from recovery mode), and points a full screen helper unit this
    script wrote at the current tetron-wm when the binary it names is gone; that
    refresh also runs after the tetron-wm step. Checked by
    tests/install-sh/suite_vtium_display_manager.test.sh.
    """


class SuiteConsoleLayout(Requirement):
    """REQUIREMENT-ID: WMINST-017

    Depends on WMINST-016. The suite script's console step uses the layout of
    TetronOS (tetron-os TetronosConsoleLayout), so a machine looks the same
    whichever way the console was set up. F1 stays getty@tty1, the rescue login;
    the script never disables it. The console runs on tty3 (Ctrl+Alt+F3): no
    display manager uses it (lightdm F7, gdm and sddm greeters F1, gdm's first
    session F2) and logind keeps F6. `--vt N` still chooses another VT. With
    vtium, F4 and F5 get vtium login prompts for more users: per-instance links
    /etc/systemd/system/autovt@tty4.service and autovt@tty5.service to vtium@.service,
    never the template autovt@.service (logind would then put vtium on tty1 too).
    The console program runs with --no-switchvt; the script writes
    /etc/systemd/system/tetron-console-switch-to-tty3.service (marked as its own) and
    enables it, unless the system ships that unit in /usr/lib/systemd/system: a
    oneshot, After= the console unit on tty3, that runs chvt 3 at boot when no display
    manager is enabled (ConditionPathExists=!/etc/systemd/system/display-manager.service).
    With the console on another VT (`--vt N`) the unit is not written.

    Autologin is never the default: `--autologin` asks for it, and the drop-in is the
    one `tetron-wm console autologin` writes (WMCON-001). `--appliance` (and
    `--no-appliance`) is the console, autostart on tty3 and nothing else; there is no
    `--tty1`. The full screen video helper (tty9) is no longer installed unless
    `--fullscreen` is given, and the menu does not offer it; a helper installed
    earlier is left running. The profile autostart block starts tetron-wm in a login
    shell whose ancestor is vtium or kmscon, or on the raw console VT, so it works on
    F3, F4 and F5.

    A re-run keeps a console on the VT it is on (the suite state) unless `--vt` is
    given, and never sets up a second one beside it. A console on another VT gets
    to tty3 by `--uninstall` and a new install. getty@ and kmsconvt@ are disabled in
    separate systemctl calls: a call that names a missing unit disables nothing.
    `--uninstall` removes the switch unit it wrote and the autovt links of tty3 to
    tty5 that point to vtium@.service, and gives the VTs back to getty. `--repair` knows these links. Checked by
    tests/install-sh/suite_vtium_display_manager.test.sh and
    tests/install-sh/suite_console_layout.test.sh.
    """


class SuiteSetupQuestion(Requirement):
    """REQUIREMENT-ID: WMINST-018

    Depends on WMINST-017. The suite script first asks how tetron-wm will be used on
    the machine: in a terminal (a window on a desktop, or over SSH to a machine with no
    display; nothing but tetron-wm and its apps is set up), on the machine's own screen
    with a login prompt, the same with tetron-wm started after the login, or custom.
    The wording names both uses of the first choice, so a remote machine with no
    display is not taken for a console setup. The default is the terminal over SSH
    (SSH_CONNECTION) and on a desktop, else the console with tetron-wm started after
    the login. The profiles are terminal, console, login and appliance; gui is the
    older name of terminal and is still accepted. Checked by
    tests/install-sh/suite_setup_question.test.sh.
    """


class ConsoleAutologinCommand(Requirement):
    """REQUIREMENT-ID: WMCON-001

    `tetron-wm console autologin on NAME | off | status` is the one way to turn
    automatic login on the tetron console on or off, used by the suite script, the
    TetronOS installer and later the tetron-users app. `on` and `off` need root
    (run through sudo) and refuse otherwise; `status` does not. `on` checks that NAME
    is a local account and writes
    /etc/systemd/system/vtium@tty3.service.d/autologin.conf and
    /etc/systemd/system/kmsconvt@tty3.service.d/autologin.conf (the fallback console),
    each the unit's own ExecStart with agetty's --autologin NAME added; `off` removes
    them; both run systemctl daemon-reload and never restart a unit, so a running
    session is untouched and the change shows at the next login prompt. `status` prints
    the user or `off`. The drop-in text is built by a pure function from the unit's
    ExecStart and tested without systemd. Every step is logged.
    """


class ConsoleBootCommand(Requirement):
    """REQUIREMENT-ID: WMCON-002

    `tetron-wm console boot desktop | console | status` chooses what a machine with
    a desktop installed shows at boot. `desktop` enables the installed display
    manager (the one /etc/X11/default-display-manager names, else the first of gdm3,
    gdm, lightdm, sddm with a unit) and makes graphical.target the default target
    when it is multi-user.target; the desktop login comes up at boot and the tetron
    console stays on F3. `console` disables the display manager, so
    tetron-console-switch-to-tty3.service shows F3 at boot; the desktop stays
    installed and `console boot desktop` brings it back. Neither stops or starts a
    running display manager. `desktop` and `console` need root; `status` prints
    desktop or console and the display manager found, or that none is installed.
    """


class SuiteGitDepsPinnedToReleaseTags(Requirement):
    """REQUIREMENT-ID: WMDEP-001

    The git dependencies on other suite repos name a release tag, never a
    bare repository: `tetron-proto` a tetron core tag whose minor equals
    tetron-wm's minor (`v0.15.5` for 0.15.x), `tetron-catalog` (dependency
    and dev-dependency) a tetron-appstore tag. A bare git dependency lets
    `Cargo.lock` freeze whatever commit was current when the lock was last
    touched, so two suite clients could speak different protocol revisions
    to the same daemon. Moving a tag is a reviewed change to `Cargo.toml` and
    `Cargo.lock`, made by `contrib/bump-proto.sh` (WMDEP-002) or the bump
    workflow (WMDEP-003).

    Order: first; WMDEP-002, WMDEP-003 and CON-WD09 build on it.
    """


class BumpProtoScript(Requirement):
    """REQUIREMENT-ID: WMDEP-002

    `contrib/bump-proto.sh [TAG]` moves the `tetron-proto` tag to TAG or, with
    no argument, to the newest `vX.Y.Z` tag of tetron core, then runs `cargo
    update -p tetron-proto`. It is the same script as in every other suite
    client (kept identical by convention so each repo builds and bumps on its
    own, with no shared action). It fails when the dependency line was not
    updated.

    Depends on: WMDEP-001.
    """


class BumpProtoWorkflow(Requirement):
    """REQUIREMENT-ID: WMDEP-003

    `.github/workflows/bump-proto.yml` runs on the `repository_dispatch`
    event `tetron-release` (sent by tetron core's release workflow with the
    tag) and on manual dispatch with a tag. It runs `contrib/bump-proto.sh`
    with the tag, then `cargo test` and `cargo clippy --all-targets`, and
    opens a pull request with the change and the test result. When the tag
    has tetron-wm's minor and every check passed, the pull request merges
    itself (rebase and merge); a tag of another minor, or any failure, leaves
    it open and marked for review. It never pushes to main directly. A merge
    made with the workflow token starts no other workflow, so a dependency
    bump does not cut a release. With nothing to change it exits without a
    PR.

    Depends on: WMDEP-001, WMDEP-002.
    """


class MeshFeature(Requirement):
    """REQUIREMENT-ID: WMDEP-004

    The tetron mesh status and its menubar actions are behind the cargo
    feature `mesh`, on by default: the release binaries, the deb and the
    TetronOS images build with it. `cargo build --no-default-features`
    gives a tetron-wm without the `tetron-proto` and `rmp-serde`
    dependencies, for people who want only the window manager:
    `system::tetron::poll` then returns the not-reachable default (the
    tray hides the tetron segment, exactly as when the daemon is not
    running) and `set_active` does nothing. CI and `reconcile.py` build
    both ways.

    Independent of WMDEP-001 to WMDEP-003.
    """
