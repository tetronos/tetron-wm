//! Whether apt (dpkg) owns the running tetron-wm, so nothing in the app ever
//! writes over a packaged binary (WMDEB-005): Settings > Updates upgrades it
//! through the release `.deb` and apt, and the dev channel refuses.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The Debian package name.
pub const PKG: &str = "tetron-wm";

/// dpkg's record of the files each package installed.
const DPKG_INFO: &str = "/var/lib/dpkg/info";

/// Whether a dpkg `.list` file (one installed path per line) names `path`.
pub fn list_owns(list: &str, path: &Path) -> bool {
    let want = path.to_string_lossy();
    list.lines().any(|l| l == want)
}

/// The `.list` files of the tetron-wm package in `info_dir`: `tetron-wm.list`,
/// or `tetron-wm:<arch>.list` for a multi-arch install.
fn package_lists(info_dir: &Path) -> Vec<PathBuf> {
    let plain = info_dir.join(format!("{PKG}.list"));
    if plain.is_file() {
        return vec![plain];
    }
    let prefix = format!("{PKG}:");
    std::fs::read_dir(info_dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".list"))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the tetron-wm package (per the dpkg records in `info_dir`) owns
/// `path`, compared after resolving symlinks.
pub fn owned_in(info_dir: &Path, path: &Path) -> bool {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    package_lists(info_dir)
        .iter()
        .filter_map(|l| std::fs::read_to_string(l).ok())
        .any(|text| list_owns(&text, &real) || list_owns(&text, path))
}

/// dpkg's diversions: three lines each, the diverted path, where the
/// package's file went, and the diverting package (`:` for a local one).
const DPKG_DIVERSIONS: &str = "/var/lib/dpkg/diversions";

/// Whether `diversions` (the text of dpkg's diversions file) diverts `path`
/// (WMINST-013: an own build in place of the package's binary).
pub fn diverted_in(diversions: &str, path: &Path) -> bool {
    let want = path.to_string_lossy();
    let lines: Vec<&str> = diversions.lines().collect();
    lines.chunks(3).any(|c| c.len() == 3 && c[0] == want)
}

/// Whether the running binary sits where dpkg diverted the package's binary
/// away: an own build (or a release binary) replaces the package's file,
/// which apt then writes to `/usr/bin/tetron-wm.packaged`. Checked once.
pub fn running_is_diverted() -> bool {
    static DIVERTED: OnceLock<bool> = OnceLock::new();
    *DIVERTED.get_or_init(|| {
        if crate::paths::running_from_nix() {
            return false;
        }
        let text = std::fs::read_to_string(DPKG_DIVERSIONS).unwrap_or_default();
        let d = std::env::current_exe().is_ok_and(|exe| {
            let real = std::fs::canonicalize(&exe).unwrap_or_else(|_| exe.clone());
            diverted_in(&text, &real) || diverted_in(&text, &exe)
        });
        if d {
            crate::dbg_log("packaging: the running tetron-wm is an own build in place of the diverted package binary");
        }
        d
    })
}

/// Whether apt installed the running binary (not an own build in its place).
/// Checked once per process.
pub fn running_is_packaged() -> bool {
    static PACKAGED: OnceLock<bool> = OnceLock::new();
    *PACKAGED.get_or_init(|| {
        let owned = !crate::paths::running_from_nix() && !running_is_diverted() && std::env::current_exe().is_ok_and(|exe| owned_in(Path::new(DPKG_INFO), &exe));
        if owned {
            crate::dbg_log("packaging: the running tetron-wm is owned by the tetron-wm package (apt)");
        }
        owned
    })
}

/// What Settings > Updates says instead of updating a tetron-wm installed by
/// Nix: the store is read-only and Nix owns upgrades (WMNIX-002).
pub const NIX_UPDATE_MSG: &str = "Managed by Nix: nixos-rebuild switch, or nix profile upgrade.";

/// How tetron-wm was installed, for Settings > About.
pub fn method_name(nix: bool, packaged: bool, diverted: bool, exe: &Path) -> &'static str {
    if nix {
        "nix"
    } else if diverted {
        "own build (package diverted)"
    } else if packaged {
        "apt package"
    } else if exe.parent().and_then(|d| d.parent()).and_then(|r| r.file_name()).is_some_and(|n| n == ".cargo") {
        "cargo"
    } else {
        "binary"
    }
}

/// Whether this is TetronOS: tetronos-core is installed (dpkg).
pub fn is_tetronos() -> bool {
    Path::new(DPKG_INFO).join("tetronos-core.list").exists()
}

/// The install method of the running binary.
pub fn install_method() -> &'static str {
    let exe = std::env::current_exe().unwrap_or_default();
    method_name(crate::paths::running_from_nix(), running_is_packaged(), running_is_diverted(), &exe)
}

/// An optional addon the Settings tabs can install (Cast, Dictation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Addon {
    Casttui,
    TetronStt,
}

impl Addon {
    pub fn package(self) -> &'static str {
        match self {
            Addon::Casttui => "casttui",
            Addon::TetronStt => "tetron-stt",
        }
    }

    /// Settings row label.
    pub fn label(self) -> &'static str {
        match self {
            Addon::Casttui => "Install casttui",
            Addon::TetronStt => "Install tetron-stt",
        }
    }
}

/// The terminal command that installs an addon from a Settings tab, like the
/// Apps tab installs apps: from the tetronos (or distribution) apt repository
/// when apt has a candidate for the package, else from the addon's own
/// release (casttui with uv, tetron-stt as the release binary in
/// `~/.local/bin`). Meant for `run_in_window`, which reports the exit status and waits for Enter.
pub fn addon_install_command(addon: Addon) -> String {
    let pkg = addon.package();
    let fallback = match addon {
        Addon::Casttui => "if command -v uv >/dev/null; then uv tool install --upgrade git+https://github.com/tetronos/casttui; \
else echo 'No apt package for casttui here and uv is not installed. Install uv (https://docs.astral.sh/uv/), then try again.'; false; fi",
        Addon::TetronStt => "case $(uname -m) in x86_64) t=x86_64-unknown-linux-gnu;; aarch64) t=aarch64-unknown-linux-gnu;; *) echo \"No tetron-stt build for $(uname -m).\"; t=;; esac; \
if [ -n \"$t\" ]; then mkdir -p ~/.local/bin && curl -fsSL https://github.com/tetronos/tetron-stt/releases/latest/download/tetron-stt-$t.tar.gz | tar xz -C ~/.local/bin tetron-stt; else false; fi",
    };
    format!(
        "clear; echo 'Installing {pkg}…'; echo; \
if command -v apt-get >/dev/null && apt-cache policy {pkg} 2>/dev/null | grep -q 'Candidate: [0-9]'; then sudo apt-get install -y {pkg}; \
else {fallback}; fi",
    )
}

/// The terminal command that installs the distribution package `pkg` (chafa
/// for the image wallpaper): apt runs it (sudo asks for the password in the
/// window); on Nix, Fedora, Arch or openSUSE it prints the line to run, since
/// those are untested here. Meant for `run_in_window`.
pub fn package_install_command(pkg: &str) -> String {
    let q = crate::systems::sh_quote(pkg);
    if crate::paths::running_from_nix() {
        return format!(
            "clear; echo 'tetron-wm runs from Nix: add {pkg} to your configuration (environment.systemPackages = [ pkgs.{pkg} ];),'; \
echo 'or for this user: nix profile install nixpkgs#{pkg}'; false"
        );
    }
    format!(
        "clear; echo 'Installing {pkg}…'; echo; \
if command -v apt-get >/dev/null; then sudo apt-get install -y {q}; \
elif command -v dnf >/dev/null; then echo 'Run: sudo dnf install {pkg}'; false; \
elif command -v pacman >/dev/null; then echo 'Run: sudo pacman -S {pkg}'; false; \
elif command -v zypper >/dev/null; then echo 'Run: sudo zypper install {pkg}'; false; \
else echo 'No known package manager here: install {pkg} with your system tools.'; false; fi"
    )
}

/// The packages of `apt-cache policy` output that are not installed and have
/// a candidate. An installed one is left out: it downloads nothing, and apt
/// run as the user fails (exit 100, it can not write extended_states) when it
/// would only mark automatic packages as manual.
fn with_candidate(policy: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<&str> = None;
    let mut installed = false;
    for l in policy.lines() {
        if !l.starts_with(' ') && l.ends_with(':') {
            cur = Some(l.trim_end_matches(':'));
            installed = false;
        } else if let Some(i) = l.trim().strip_prefix("Installed:") {
            installed = i.trim() != "(none)";
        } else if let (Some(n), Some(c)) = (cur, l.trim().strip_prefix("Candidate:")) {
            if c.trim() != "(none)" && !installed {
                out.push(n.to_string());
            }
            cur = None;
        }
    }
    out
}

/// True when no package in `apt-cache policy` output has a candidate.
fn no_candidates(policy: &str) -> bool {
    !policy.lines().filter_map(|l| l.trim().strip_prefix("Candidate:")).any(|c| c.trim() != "(none)")
}

/// The sum of the sizes in `apt-get --print-uris` output ('url' file size hash).
fn sum_uri_sizes(out: &str) -> u64 {
    out.lines().filter(|l| l.starts_with('\'')).filter_map(|l| l.split_whitespace().nth(2)?.parse::<u64>().ok()).sum()
}

/// What installing a set of packages or collections costs: apt's estimate or a Nix dry build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstallEstimate {
    /// Bytes to download.
    pub download: u64,
    /// Bytes the installed system grows by ("After this operation, ...").
    pub grow: u64,
}

/// Room an app with its own installer takes, for the live-session check: a
/// rough mean (opencode 205 MB, freebuff 138 MB, a uv tool 20 to 120 MB).
pub const SCRIPT_APP_BYTES: u64 = 150_000_000;

/// The bytes in apt's "After this operation, 137 MB of additional disk space
/// will be used." line; 0 without one or when space is freed.
fn parse_grow(out: &str) -> u64 {
    let Some(l) = out.lines().find(|l| l.starts_with("After this operation,") && l.contains("additional disk space")) else { return 0 };
    let mut w = l.trim_start_matches("After this operation,").split_whitespace();
    let (Some(n), Some(unit)) = (w.next(), w.next()) else { return 0 };
    let Ok(n) = n.replace(',', "").parse::<f64>() else { return 0 };
    let mult = match unit {
        "B" => 1.0,
        "kB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => return 0,
    };
    (n * mult) as u64
}

/// Free bytes on `/` when this is a live session (a live medium with its
/// changes in RAM: Debian live-boot, casper, dracut), else None.
pub fn live_free_bytes() -> Option<u64> {
    let exists = |d: &str| Path::new(d).exists();
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    let at = live_mount(&mounts, exists)?;
    let c = std::ffi::CString::new(at).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: the path is a valid NUL-terminated string and `st` a valid out-pointer.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    (rc == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

/// The mount whose free space limits installs in a live session, from the
/// text of /proc/mounts and a check for marker paths: `/` on a Debian,
/// Ubuntu or dracut live medium; on a NixOS live ISO (`/iso` and
/// `/nix/.ro-store`) `/nix/store` when it is the overlay, else `/`
/// (WMNIX-007). None when this is not a live session.
pub fn live_mount(mounts: &str, exists: impl Fn(&str) -> bool) -> Option<&'static str> {
    let in_ram = |at: &str| {
        mounts.lines().any(|l| matches!(l.split_whitespace().collect::<Vec<_>>()[..], [_, m, "overlay" | "tmpfs", ..] if m == at))
    };
    if exists("/iso") && exists("/nix/.ro-store") {
        return if in_ram("/nix/store") { Some("/nix/store") } else { in_ram("/").then_some("/") };
    }
    let live = ["/run/live/medium", "/run/initramfs/live", "/cdrom/casper", "/rofs"].iter().any(|d| exists(d));
    (live && in_ram("/")).then_some("/")
}

/// The download size and disk growth of installing `pkgs` with apt (with
/// their Recommends, as the size debs bring them), or None without apt or
/// when apt can not say. Names this release lacks are left out, as apt skips
/// them. Needs no root; runs apt-cache and apt-get, so call it off the main
/// loop.
pub fn apt_estimate(pkgs: &[String]) -> Option<InstallEstimate> {
    if pkgs.is_empty() {
        return Some(InstallEstimate::default());
    }
    let run = |cmd: &str, args: &[&str]| {
        std::process::Command::new(cmd).args(args).env("LC_ALL", "C").output().ok().filter(|o| o.status.success())
    };
    let mut args = vec!["policy"];
    args.extend(pkgs.iter().map(String::as_str));
    let policy = String::from_utf8_lossy(&run("apt-cache", &args)?.stdout).into_owned();
    let have = with_candidate(&policy);
    if have.is_empty() {
        // No name with a candidate at all: apt has no package lists yet (a
        // live image built without them), so the size is unknown, not zero.
        return if no_candidates(&policy) { None } else { Some(InstallEstimate::default()) };
    }
    let mut args = vec!["install", "--print-uris", "-q", "-y"];
    args.extend(have.iter().map(String::as_str));
    let out = String::from_utf8_lossy(&run("apt-get", &args)?.stdout).into_owned();
    Some(InstallEstimate { download: sum_uri_sizes(&out), grow: parse_grow(&out) })
}

/// "about 120 MB" for a byte count (at least 1 MB).
pub fn fmt_download(bytes: u64) -> String {
    format!("about {} MB", (bytes / 1_000_000).max(1))
}

/// The step of every update command that updates the apps with their own
/// updater (WMINST-009): uv itself when no package owns it, then the uv tools;
/// then opencode in ~/.local/bin when upstream's latest (stable) release
/// differs, its tarball checked against GitHub's sha256 digest (WMINST-010;
/// `opencode upgrade` would install a second copy in ~/.opencode/bin); then
/// freebuff in ~/.local/share/freebuff when npm lists a newer version, its
/// archive checked against the sha256 the npm package lists (WMINST-012).
/// Errors never stop the tetron-wm update that follows.
pub fn tool_updates_snippet() -> String {
    "u=\"$(command -v uv 2>/dev/null || { [ -x \"$HOME/.local/bin/uv\" ] && echo \"$HOME/.local/bin/uv\"; } || true)\"; \
if [ -n \"$u\" ]; then echo 'Updating uv and the apps it installed (catt, casttui, pyradio, llm, yt-dlp)…'; \
if ! dpkg -S \"$(readlink -f \"$u\")\" >/dev/null 2>&1; then \"$u\" self update 2>/dev/null || true; fi; \
\"$u\" tool upgrade --all || true; echo \"update: uv self update and uv tool upgrade --all\" >> @LOG@; echo; fi; \
o=\"$HOME/.local/bin/opencode\"; if [ -x \"$o\" ] && [ \"$(uname -s)\" = Linux ] && command -v python3 >/dev/null; then \
case \"$(uname -m)\" in x86_64|amd64) a=x64; grep avx2 /proc/cpuinfo >/dev/null 2>&1 || a=x64-baseline;; aarch64|arm64) a=arm64;; *) a=;; esac; \
[ -n \"$a\" ] && ldd --version 2>&1 | grep -i musl >/dev/null && a=\"$a-musl\"; f=\"opencode-linux-$a.tar.gz\"; \
rel=\"$(curl -fsSL https://api.github.com/repos/anomalyco/opencode/releases/latest 2>/dev/null | python3 -c 'import json,sys; r=json.load(sys.stdin); a=[x for x in r[\"assets\"] if x[\"name\"]==sys.argv[1]][0]; print(r[\"tag_name\"], a[\"browser_download_url\"], a[\"digest\"].split(\":\")[1])' \"$f\" 2>/dev/null)\"; \
t=\"${rel%% *}\"; t=\"${t#v}\"; v=\"$(\"$o\" --version 2>/dev/null | sed 's/.*v//')\"; \
if [ -n \"$a\" ] && [ -n \"$t\" ] && [ \"$t\" != \"$v\" ]; then echo \"Updating opencode $v to $t (checked against GitHub's sha256 digest)…\"; \
url=\"$(echo \"$rel\" | cut -d' ' -f2)\"; sum=\"$(echo \"$rel\" | cut -d' ' -f3)\"; d=\"$(mktemp -d)\"; \
if curl -fsSL -o \"$d/$f\" \"$url\" && echo \"$sum  $d/$f\" | sha256sum -c - >/dev/null && tar xzf \"$d/$f\" -C \"$d\" opencode && install -m 755 \"$d/opencode\" \"$o\"; \
then echo \"update: opencode $t\" >> @LOG@; else echo 'opencode was not updated (download or checksum failed)'; fi; \
rm -rf \"$d\"; echo; fi; fi; \
f=\"$HOME/.local/share/freebuff\"; if [ -x \"$f/freebuff\" ] && [ -f \"$f/version\" ] && command -v python3 >/dev/null; then \
case \"$(uname -m)\" in x86_64|amd64) t=linux-x64; grep avx2 /proc/cpuinfo >/dev/null 2>&1 || t=linux-x64-baseline;; aarch64|arm64) t=linux-arm64;; *) t=;; esac; \
rel=\"$(curl -fsSL https://registry.npmjs.org/freebuff/latest 2>/dev/null | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d[\"version\"], d[\"binaryChecksums\"][sys.argv[1]])' \"$t\" 2>/dev/null)\"; \
n=\"${rel%% *}\"; sum=\"${rel#* }\"; v=\"$(cat \"$f/version\")\"; case \"$n\" in ''|*[!0-9A-Za-z.+-]*) n=;; esac; \
if [ -n \"$t\" ] && [ -n \"$n\" ] && [ \"$n\" != \"$v\" ]; then echo \"Updating freebuff $v to $n (checked against the sha256 its npm package lists)…\"; d=\"$(mktemp -d)\"; \
if curl -fsSL -o \"$d/fb.tar.gz\" \"https://codebuff.com/api/releases/download/$n/freebuff-$t.tar.gz\" && echo \"$sum  $d/fb.tar.gz\" | sha256sum -c - >/dev/null \
&& tar xzf \"$d/fb.tar.gz\" -C \"$d\" freebuff && install -m 755 \"$d/freebuff\" \"$f/freebuff\"; \
then tar xzf \"$d/fb.tar.gz\" -C \"$d\" tree-sitter.wasm 2>/dev/null && install -m 644 \"$d/tree-sitter.wasm\" \"$f/\"; \
echo \"$n\" > \"$f/version\"; echo \"update: freebuff $n\" >> @LOG@; else echo 'freebuff was not updated (download or checksum failed)'; fi; \
rm -rf \"$d\"; echo; fi; fi; "
        .replace("@LOG@", &crate::logfile::shell_path())
}

#[cfg(test)]
mod tests {
    #[test]
    fn package_install_command_runs_apt_or_says_what_to_run() {
        let c = package_install_command("chafa");
        if crate::paths::running_from_nix() {
            assert!(c.contains("pkgs.chafa") && c.contains("nixpkgs#chafa") && !c.contains("apt-get"));
        } else {
            assert!(c.contains("sudo apt-get install -y 'chafa'"), "{c}");
            assert!(c.contains("sudo dnf install chafa") && c.contains("sudo pacman -S chafa"), "{c}");
        }
    }

    #[test]
    fn addon_install_uses_apt_when_it_has_the_package_else_the_release() {
        let c = addon_install_command(Addon::Casttui);
        assert!(c.contains("apt-cache policy casttui") && c.contains("sudo apt-get install -y casttui"));
        assert!(c.contains("uv tool install --upgrade git+https://github.com/tetronos/casttui"), "{c}");
        let t = addon_install_command(Addon::TetronStt);
        assert!(t.contains("sudo apt-get install -y tetron-stt"));
        assert!(t.contains("releases/latest/download/tetron-stt-$t.tar.gz") && t.contains("~/.local/bin"), "{t}");
        assert!(!c.contains("read _") && !t.contains("read _"), "run_in_window adds the Enter prompt and reports the exit status");
        assert_eq!(Addon::Casttui.label(), "Install casttui");
        assert_eq!(Addon::TetronStt.label(), "Install tetron-stt");
    }

    use super::*;










    #[test]
    fn apt_growth_line_is_parsed() {
        assert_eq!(parse_grow("Need to get 32.7 MB of archives.\nAfter this operation, 137 MB of additional disk space will be used.\n"), 137_000_000);
        assert_eq!(parse_grow("After this operation, 1,234 kB of additional disk space will be used.\n"), 1_234_000);
        assert_eq!(parse_grow("After this operation, 1.2 GB of additional disk space will be used.\n"), 1_200_000_000);
        assert_eq!(parse_grow("After this operation, 5 MB disk space will be freed.\n"), 0);
        assert_eq!(parse_grow(""), 0);
    }

    #[test]
    fn no_package_lists_means_unknown_size() {
        let none = "tmux:\n  Installed: (none)\n  Candidate: (none)\n  Version table:\ngit:\n  Installed: (none)\n  Candidate: (none)\n";
        assert!(no_candidates(none) && with_candidate(none).is_empty());
        let inst = "tmux:\n  Installed: 3.5a-3\n  Candidate: 3.5a-3\n";
        assert!(!no_candidates(inst) && with_candidate(inst).is_empty(), "all installed: zero, not unknown");
    }

    #[test]
    fn download_size_parsers() {
        let policy = "glow:\n  Installed: (none)\n  Candidate: (none)\n  Version table:\ntmux:\n  Installed: (none)\n  Candidate: 3.5a-3\n  Version table:\n     3.5a-3 500\n";
        assert_eq!(with_candidate(policy), ["tmux"]);
        let auto = "gpm:\n  Installed: 1.20.7-11+b2\n  Candidate: 1.20.7-11+b2\n  Version table:\nmtr:\n  Installed: (none)\n  Candidate: 0.95-1\n";
        assert_eq!(with_candidate(auto), ["mtr"], "an installed package is not asked about");
        let uris = "'http://deb.debian.org/debian/pool/main/t/tmux/tmux_3.5a-3_amd64.deb' tmux_3.5a-3_amd64.deb 476020 SHA256:ab\n'http://x/y.deb' y.deb 1000 SHA256:cd\n";
        assert_eq!(sum_uri_sizes(uris), 477_020);
        assert_eq!(fmt_download(477_020), "about 1 MB");
        assert_eq!(fmt_download(123_400_000), "about 123 MB");
    }



    #[test]
    fn tool_updates_snippet_is_valid_sh() {
        let ok = std::process::Command::new("sh").args(["-n", "-c", &tool_updates_snippet()]).status().unwrap().success();
        assert!(ok, "{}", tool_updates_snippet());
    }

    #[test]
    fn opencode_update_is_checked_and_in_place() {
        let s = tool_updates_snippet();
        assert!(s.contains("$HOME/.local/bin/opencode") && s.contains("sha256sum -c") && s.contains("releases/latest"), "{s}");
        assert!(!s.contains("opencode upgrade"), "its own upgrade installs a second copy elsewhere");
        assert!(s.find("tool upgrade --all").unwrap() < s.find(".local/bin/opencode").unwrap(), "after the uv step");
    }

    #[test]
    fn freebuff_update_is_checked_and_in_place() {
        let s = tool_updates_snippet();
        assert!(s.contains("$HOME/.local/share/freebuff") && s.contains("binaryChecksums") && s.contains("registry.npmjs.org/freebuff/latest"), "{s}");
        assert!(s.find(".local/bin/opencode").unwrap() < s.find("share/freebuff").unwrap(), "after the opencode step");
    }

    #[test]
    fn opencode_update_does_nothing_without_our_copy() {
        let home = tmp("noopencode");
        let out = std::process::Command::new("sh").arg("-c").arg(tool_updates_snippet()).env("HOME", &home)
            .env("PATH", "/usr/bin:/bin").output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(!text.contains("opencode") && !text.contains("freebuff"), "{text}");
        let _ = std::fs::remove_dir_all(&home);
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tetron-wm-packaging-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn list_matches_whole_lines_only() {
        let list = "/.\n/usr\n/usr/bin\n/usr/bin/tetron-wm\n/usr/share/doc/tetron-wm\n";
        assert!(list_owns(list, Path::new("/usr/bin/tetron-wm")));
        assert!(!list_owns(list, Path::new("/usr/local/bin/tetron-wm")));
        assert!(!list_owns(list, Path::new("/usr/bin/tetron")), "no prefix match");
    }

    #[test]
    fn owned_through_the_package_list_and_symlinks() {
        let d = tmp("owned");
        let (info, bin) = (d.join("info"), d.join("usr/bin"));
        std::fs::create_dir_all(&info).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("tetron-wm");
        std::fs::write(&exe, "x").unwrap();
        let raw = d.join("raw-tetron-wm");
        std::fs::write(&raw, "x").unwrap();
        assert!(!owned_in(&info, &exe), "no package installed");
        std::fs::write(info.join("tetron-wm.list"), format!("/.\n{}\n", std::fs::canonicalize(&exe).unwrap().display())).unwrap();
        assert!(owned_in(&info, &exe));
        assert!(!owned_in(&info, &raw), "a copy elsewhere is not the package's");
        #[cfg(unix)]
        {
            let link = d.join("link");
            std::os::unix::fs::symlink(&exe, &link).unwrap();
            assert!(owned_in(&info, &link), "resolved through a symlink");
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_local_diversion_of_the_binary_is_an_own_build() {
        let text = "/usr/share/doc/x\n/usr/share/doc/x.distrib\nother-pkg\n/usr/bin/tetron-wm\n/usr/bin/tetron-wm.packaged\n:\n";
        assert!(diverted_in(text, Path::new("/usr/bin/tetron-wm")));
        assert!(!diverted_in(text, Path::new("/usr/local/bin/tetron-wm")), "a raw copy elsewhere is not diverted");
        assert!(!diverted_in(text, Path::new("/usr/bin/tetron-wm.packaged")), "the moved package file is not the diverted path");
        assert!(!diverted_in("", Path::new("/usr/bin/tetron-wm")));
    }

    #[test]
    fn multiarch_list_name_is_found() {
        let d = tmp("multiarch");
        std::fs::write(d.join("tetron-wm-desktop.list"), "/usr/bin/tetron-wm\n").unwrap();
        assert!(!owned_in(&d, Path::new("/usr/bin/tetron-wm")), "another package's list is not ours");
        std::fs::write(d.join("tetron-wm:amd64.list"), "/usr/bin/tetron-wm\n").unwrap();
        assert!(owned_in(&d, Path::new("/usr/bin/tetron-wm")));
        std::fs::remove_dir_all(&d).ok();
    }


    #[test]
    fn method_from_ownership_and_path() {
        assert_eq!(method_name(false, true, false, Path::new("/usr/bin/tetron-wm")), "apt package");
        assert_eq!(method_name(false, false, true, Path::new("/usr/bin/tetron-wm")), "own build (package diverted)");
        assert_eq!(method_name(false, false, false, Path::new("/home/u/.cargo/bin/tetron-wm")), "cargo");
        assert_eq!(method_name(false, false, false, Path::new("/usr/local/bin/tetron-wm")), "binary");
        assert_eq!(method_name(false, false, false, Path::new("tetron-wm")), "binary");
        assert_eq!(method_name(true, false, false, Path::new("/nix/store/x-tetron-wm/bin/.tetron-wm-wrapped")), "nix");
    }

    #[test]
    fn live_mount_debian_and_nixos() {
        let debian = "/dev/sr0 /run/live/medium iso9660 ro 0 0\noverlay / overlay rw 0 0\n";
        let has = |set: &'static [&'static str]| move |d: &str| set.contains(&d);
        assert_eq!(live_mount(debian, has(&["/run/live/medium"])), Some("/"));
        assert_eq!(live_mount(debian, has(&[])), None, "an overlay root alone is not live");
        let nixos = "tmpfs / tmpfs rw 0 0\n/dev/sr0 /iso iso9660 ro 0 0\noverlay /nix/store overlay rw 0 0\n";
        assert_eq!(live_mount(nixos, has(&["/iso", "/nix/.ro-store"])), Some("/nix/store"));
        let installed = "/dev/vda2 / ext4 rw 0 0\n";
        assert_eq!(live_mount(installed, has(&[])), None);
    }

    /// The suite script fetches the list published for its core minor; that
    /// minor follows this build's version (WMCAT-004).
    #[test]
    fn suite_script_lists_minor_follows_the_core_version() {
        let script = include_str!("../install-tetron-wm-suite.sh");
        let minor: Vec<&str> = env!("CARGO_PKG_VERSION").split('.').take(2).collect();
        let want = format!("LISTS_MINOR=\"{}\"", minor.join("."));
        assert!(script.lines().any(|l| l == want), "install-tetron-wm-suite.sh needs {want}");
    }

}
