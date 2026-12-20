//! The app collections, as tetron-appstore answers them (WMINST-005,
//! WMINST-007, WMINST-011): Settings asks `tetron-appstore collection ...
//! --json` what is chosen and missing, and runs its install and remove in a
//! terminal window, so Settings, the Store and the command line give one
//! answer and share one installer.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The program that owns the collections.
pub const APPSTORE: &str = "tetron-appstore";

/// tetron-nixos-upgrade, the collection manager of a tetron-nixos machine
/// (tetron-nixos 0.16): `list` and `plan` answer in tetron-appstore's
/// documents, its systemd unit rebuilds the system.
pub const NIX_UPGRADE: &str = "tetron-nixos-upgrade";

/// What manages the collections on this machine. Chosen by what the machine
/// has, not by how tetron-wm was installed: a tetron-nixos machine has the
/// upgrade helper and an installed host config; any other has tetron-appstore.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Manager {
    /// tetron-appstore with the `collection` command (apt, dnf, pacman, brew).
    Appstore(PathBuf),
    /// tetron-nixos-upgrade on an installed tetron-nixos machine.
    NixUpgrade(PathBuf),
}

/// Why there is no manager (the Settings row says it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// No tetron-appstore with the collection command: Enter installs it.
    NoAppstore,
    /// tetron-nixos is here but not installed (a live session).
    NixNotInstalled,
    /// tetron-wm runs from the Nix store with no manager next to it.
    NoManager,
}

impl Unavailable {
    pub fn text(self) -> &'static str {
        match self {
            Unavailable::NoAppstore => "needs tetron-appstore: Enter installs it",
            Unavailable::NixNotInstalled => "needs tetron-nixos installed on this machine (not a live session)",
            Unavailable::NoManager => "needs tetron-appstore or tetron-nixos-upgrade",
        }
    }
}

/// The lines under the Settings row for tetron-appstore.
pub const APPSTORE_NOTE: [&str; 3] = ["Tick the collections to have, untick one to remove it;", "Apply is confirmed first. tetron-appstore runs it in a window.", ""];

/// The collections and how to present them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub colls: Vec<Coll>,
    /// The manager can estimate the download of what is ticked.
    pub sized: bool,
    /// Lines under the Settings row.
    pub note: [&'static str; 3],
}

/// The manager here, or why there is none. Runs a program (a version or a
/// status question), so call it on opening the section or the dialog, not
/// per frame.
pub fn manager() -> Result<Manager, Unavailable> {
    let mut nix_here = false;
    if let Some(h) = crate::paths::which(NIX_UPGRADE) {
        let st = run_bounded(&h, &["status"], 10).and_then(|o| serde_json::from_str::<Value>(&o).ok());
        if st.is_some_and(|v| v["installed"].as_bool() == Some(true)) {
            return Ok(Manager::NixUpgrade(h));
        }
        nix_here = true;
    }
    if let Some(b) = appstore_with_collections() {
        return Ok(Manager::Appstore(b));
    }
    Err(if nix_here {
        Unavailable::NixNotInstalled
    } else if crate::paths::running_from_nix() {
        Unavailable::NoManager
    } else {
        Unavailable::NoAppstore
    })
}

impl Manager {
    /// The collections, with their chosen and missing apps.
    pub fn list(&self) -> Option<Listing> {
        match self {
            Manager::Appstore(b) => Some(Listing {
                colls: parse_list(&run_json(b, &["list"])?)?,
                sized: crate::catalog::is_installed("apt-get"),
                note: APPSTORE_NOTE,
            }),
            Manager::NixUpgrade(h) => Some(Listing {
                colls: parse_list(&run_bounded(h, &["list"], 30)?)?,
                sized: true,
                note: [
                    "Tick the collections to have, untick one to remove it;",
                    "Apply is confirmed first, then the system is rebuilt in a",
                    "window (the old generation stays in the boot menu).",
                ],
            }),
        }
    }

    /// What removing `names` takes.
    pub fn remove_plan(&self, names: &[String]) -> Option<RemovePlan> {
        if names.is_empty() {
            return Some(RemovePlan::default());
        }
        let mut a = vec!["plan"];
        a.extend(names.iter().map(String::as_str));
        a.push("--remove");
        match self {
            Manager::Appstore(b) => parse_remove_plan(&run_json(b, &a)?),
            Manager::NixUpgrade(h) => {
                let mut a = vec!["plan", "--remove"];
                a.extend(names.iter().map(String::as_str));
                parse_remove_plan(&run_bounded(h, &a, 30)?)
            }
        }
    }

    /// What adding `names` (whose missing apps need `pkgs`) costs: apt's
    /// estimate, or a dry build of the system. Slow: call off the UI thread.
    pub fn estimate(&self, names: &[String], pkgs: &[String]) -> Option<crate::packaging::InstallEstimate> {
        match self {
            Manager::Appstore(_) => crate::packaging::apt_estimate(pkgs),
            Manager::NixUpgrade(h) => {
                let mut a = vec!["size"];
                a.extend(names.iter().map(String::as_str));
                let v: Value = serde_json::from_str(&run_bounded(h, &a, 600)?).ok()?;
                let mib = |k: &str| v[k].as_u64().map(|m| m * 1024 * 1024);
                Some(crate::packaging::InstallEstimate { download: mib("download_mib")?, grow: mib("unpacked_mib")? })
            }
        }
    }

    /// The terminal command that applies the change (already confirmed).
    pub fn apply_command(&self, install: &[String], remove: &[String], scripts: bool) -> String {
        match self {
            Manager::Appstore(b) => apply_command(b, install, remove, scripts),
            Manager::NixUpgrade(_) => nix_apply_command(install, remove),
        }
    }
}

/// The Nix apply command: one `tetron-nixos-upgrade@add-A:B` unit for the
/// install, one for the remove (the helper runs the rebuild; the unit logs to
/// the file tailed here).
fn nix_apply_command(install: &[String], remove: &[String]) -> String {
    let mut steps = String::new();
    for (act, v) in [("add", install), ("remove", remove)] {
        if !v.is_empty() {
            steps.push_str(&format!("echo 'Rebuilding the system: {act} {}'; echo; step {act}-{}; ", v.join(" "), v.join(":")));
        }
    }
    format!(
        "log=/var/log/tetron-nixos-upgrade.log; step() {{ tail -n0 -F \"$log\" 2>/dev/null & t=$!; \
systemctl start --wait \"tetron-nixos-upgrade@$1\"; s=$?; sleep 1; kill $t 2>/dev/null; echo; \
if [ $s = 0 ]; then echo \"done: $1\"; else echo \"FAILED ($s): $1; the system is unchanged. Log: $log\"; fi; \
echo \"apps: tetron-nixos-upgrade $1 exited with status $s\" >> {wmlog}; return $s; }}; {steps}echo; echo 'Press Enter to close.'; read _",
        wmlog = crate::logfile::shell_path(),
    )
}

/// A missing app of a collection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: String,
    /// "package", "release" or "script" (its own installer).
    pub kind: String,
    /// The package to install with this host's manager ("" for none).
    pub package: String,
}

impl App {
    /// An app with its own installer: left out by `--no-scripts`.
    pub fn is_script(&self) -> bool {
        self.kind == "script"
    }
}

/// A collection of the catalog, as `collection list --json` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coll {
    pub name: String,
    pub description: String,
    /// The collections it advises (ticked with it, may be unticked).
    pub advises: Vec<String>,
    pub chosen: bool,
    /// How many of its apps apply on this host.
    pub apps: usize,
    pub missing: Vec<App>,
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// The collections in `collection list --json` output; None when it is not
/// that document (an older tetron-appstore without the command).
pub fn parse_list(json: &str) -> Option<Vec<Coll>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let list = v.get("collections")?.as_array()?;
    Some(
        list.iter()
            .map(|c| Coll {
                name: c["name"].as_str().unwrap_or_default().to_string(),
                description: c["description"].as_str().unwrap_or_default().trim().to_string(),
                advises: strs(&c["advises"]),
                chosen: c["chosen"].as_bool().unwrap_or(false),
                apps: c["apps"].as_u64().unwrap_or(0) as usize,
                missing: c["missing"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|m| {
                                Some(App {
                                    id: m["id"].as_str()?.to_string(),
                                    kind: m["kind"].as_str().unwrap_or("package").to_string(),
                                    package: m["package"].as_str().unwrap_or_default().to_string(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .filter(|c| !c.name.is_empty())
            .collect(),
    )
}

/// What removing collections would remove, from `collection plan NAME...
/// --remove --json`: their debs and the apps tetron-appstore installed for
/// them that no other chosen collection lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemovePlan {
    pub debs: Vec<String>,
    pub apps: Vec<String>,
}

pub fn parse_remove_plan(json: &str) -> Option<RemovePlan> {
    let v: Value = serde_json::from_str(json).ok()?;
    (v["action"] == "remove").then(|| RemovePlan {
        debs: strs(&v["metapackages"]),
        apps: v["apps"].as_array().map(|a| a.iter().filter_map(|x| x["id"].as_str().map(String::from)).collect()).unwrap_or_default(),
    })
}

/// tetron-appstore's path: on PATH, else in ~/.local/bin (where its
/// install.sh puts it, which a login PATH may lack).
pub fn appstore_bin() -> Option<PathBuf> {
    crate::paths::which(APPSTORE).or_else(|| {
        let p = PathBuf::from(std::env::var_os("HOME")?).join(".local/bin").join(APPSTORE);
        p.is_file().then_some(p)
    })
}

/// The first tetron-appstore with the `collection` command (WMINST-007).
pub const MIN_VERSION: (u32, u32, u32) = (0, 15, 5);

/// Whether `tetron-appstore --version` output names [`MIN_VERSION`] or later.
pub fn version_has_collections(out: &str) -> bool {
    let Some(v) = out.split_whitespace().find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit())) else { return false };
    let n: Vec<u32> = v.split(|c: char| !c.is_ascii_digit()).take(3).map(|x| x.parse().unwrap_or(0)).collect();
    n.len() == 3 && (n[0], n[1], n[2]) >= MIN_VERSION
}

/// Run `bin args` with no input; its stdout when it exits 0 within `secs`,
/// else None (killed when it overruns: an old tetron-appstore given other
/// arguments opens the full-screen Store and never exits).
fn run_bounded(bin: &Path, args: &[&str], secs: u64) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut child = Command::new(bin).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = stdout.read_to_end(&mut s);
        s
    });
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                crate::log_warn(&format!("apps: {} {} did not finish in {secs} s; stopped", bin.display(), args.join(" ")));
                return None;
            }
        }
    };
    let out = reader.join().ok()?;
    status.success().then(|| String::from_utf8_lossy(&out).into_owned())
}

/// tetron-appstore's path when it has the `collection` command, else None:
/// asked only `--version`, which every release answers and exits.
/// Every copy on PATH in order, then ~/.local/bin (install.sh's), so an old
/// copy early on PATH does not hide a newer packaged one.
pub fn appstore_with_collections() -> Option<PathBuf> {
    let mut seen: Vec<PathBuf> = Vec::new();
    let on_path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).map(|d| d.join(APPSTORE)).collect()).unwrap_or_default();
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin").join(APPSTORE));
    for bin in on_path.into_iter().chain(home) {
        if !bin.is_file() || seen.contains(&bin) {
            continue;
        }
        seen.push(bin.clone());
        let v = run_bounded(&bin, &["--version"], 5).unwrap_or_default();
        if version_has_collections(&v) {
            return Some(bin);
        }
        crate::dbg_log(&format!("apps: {} is '{}'; the collection command needs {}.{}.{}", bin.display(), v.trim(), MIN_VERSION.0, MIN_VERSION.1, MIN_VERSION.2));
    }
    None
}

/// `bin collection ARGS --json`, for tetron-appstore.
fn run_json(bin: &Path, args: &[&str]) -> Option<String> {
    let mut a = vec!["collection"];
    a.extend_from_slice(args);
    a.push("--json");
    run_bounded(bin, &a, 20)
}

/// The collections here, or why there is no manager.
pub fn list() -> Result<Listing, Unavailable> {
    manager()?.list().ok_or(Unavailable::NoAppstore)
}

/// [`RemovePlan`] for `names` here (no apt call: cheap enough on Apply).
pub fn remove_plan(names: &[String]) -> Option<RemovePlan> {
    manager().ok()?.remove_plan(names)
}

/// The chosen collections, without a shell-out (WMINST-005): the names in
/// tetron-appstore's state file, else what it imports on its first run (the
/// collection debs dpkg has and the suite installer's size).
pub fn chosen_from(state: Option<&str>, suite_state: &str, has_deb: &dyn Fn(&str) -> bool) -> Vec<String> {
    const ALL: [&str; 4] = ["tetron-wm-tools", "essentials", "recommended", "extras"];
    // The deb that brings each collection (tetron-wm-tools: tetron-wm-desktop).
    const DEBS: [&str; 4] = ["tetron-wm-desktop", "tetron-wm-essentials", "tetron-wm-recommended", "tetron-wm-extras"];
    if let Some(m) = state.and_then(|s| serde_json::from_str::<Value>(s).ok()).and_then(|v| v.get("collections")?.as_object().cloned()) {
        // A state file from before the rename calls tetron-wm-tools desktop.
        let mut names: Vec<String> = m.keys().map(|k| if k == "desktop" { ALL[0].to_string() } else { k.clone() }).collect();
        // Catalog order first, then any other name.
        names.sort_by_key(|n| (ALL.iter().position(|a| a == n).unwrap_or(ALL.len()), n.clone()));
        names.dedup();
        return names;
    }
    let size = suite_state.lines().filter_map(|l| l.strip_prefix("size=")).next_back().unwrap_or("");
    let upto = match size.trim() {
        "essentials" | "desktop" => 2,
        "recommended" => 3,
        "extras" => 4,
        _ => 0,
    };
    ALL.iter().zip(DEBS).enumerate().filter(|&(i, (_, d))| i < upto || has_deb(d)).map(|(_, (n, _))| n.to_string()).collect()
}

/// tetron-appstore's state file.
fn state_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(dir.join("tetron-appstore/collections.json"))
}

/// [`chosen_from`] on this machine.
pub fn chosen_here() -> Vec<String> {
    let state = state_path().and_then(|p| std::fs::read_to_string(p).ok());
    let suite = crate::config::config_dir().and_then(|d| std::fs::read_to_string(d.join("suite-state")).ok()).unwrap_or_default();
    let info = Path::new("/var/lib/dpkg/info");
    chosen_from(state.as_deref(), &suite, &|p| info.join(format!("{p}.list")).is_file())
}

/// "tetron-wm-tools, essentials" (or "none") for Settings and About.
pub fn names_text(names: &[String]) -> String {
    if names.is_empty() { "none".into() } else { names.join(", ") }
}

/// The terminal command that installs the collections `install` and then
/// removes `remove`, with tetron-appstore (already confirmed in Settings, so
/// `--yes`); `scripts` false adds `--no-scripts`. Waits for Enter at the end.
pub fn apply_command(bin: &Path, install: &[String], remove: &[String], scripts: bool) -> String {
    let q = |s: &str| crate::systems::sh_quote(s);
    let bin = q(&bin.to_string_lossy());
    let names = |v: &[String]| v.iter().map(|n| q(n)).collect::<Vec<_>>().join(" ");
    let mut steps = Vec::new();
    if !install.is_empty() {
        let no = if scripts { "" } else { " --no-scripts" };
        steps.push(format!(
            "echo 'Installing the collections: {list}'; echo; {bin} collection install {n} --yes{no}; s=$?; \
echo \"apps: tetron-appstore collection install {list} exited with status $s\" >> {log}; echo",
            list = install.join(" "),
            n = names(install),
            log = crate::logfile::shell_path(),
        ));
    }
    if !remove.is_empty() {
        steps.push(format!(
            "echo 'Removing the collections: {list}'; echo; {bin} collection remove {n} --yes; s=$?; \
echo \"apps: tetron-appstore collection remove {list} exited with status $s\" >> {log}; echo",
            list = remove.join(" "),
            n = names(remove),
            log = crate::logfile::shell_path(),
        ));
    }
    format!("clear; {}; printf 'Press Enter to close. '; read _", steps.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"collections":[
        {"name":"tetron-wm-tools","description":"The tools tetron-wm uses.","advises":[],"chosen":true,"apps":24,"missing":[]},
        {"name":"essentials","description":"One good app per need.","advises":["tetron-wm-tools"],"chosen":true,"apps":34,
         "missing":[{"id":"nerd-font","key":"nerd-font","kind":"script","package":"","present":false}]},
        {"name":"recommended","description":"A curated pick.","advises":["essentials","tetron-wm-tools"],"chosen":false,"apps":77,
         "missing":[{"id":"newsboat","key":"newsboat","kind":"package","package":"newsboat","present":false}]}]}"#;

    #[test]
    fn collection_command_needs_0_15_5_by_version_output() {
        assert!(version_has_collections("tetron-appstore 0.15.5\n"));
        assert!(version_has_collections("tetron-appstore 0.16.0"));
        assert!(version_has_collections("tetron-appstore 1.0.0"));
        assert!(!version_has_collections("tetron-appstore 0.15.4\n"));
        assert!(!version_has_collections("tetron-appstore 0.14.9"));
        assert!(!version_has_collections(""));
    }

    /// A program that never exits is stopped; one that answers is read.
    #[test]
    fn bounded_run_stops_a_hanging_program() {
        let t = std::time::Instant::now();
        assert_eq!(run_bounded(Path::new("/bin/sleep"), &["30"], 1), None);
        assert!(t.elapsed() < std::time::Duration::from_secs(5));
        assert_eq!(run_bounded(Path::new("/bin/echo"), &["hi"], 5).as_deref(), Some("hi\n"));
    }

    #[test]
    fn list_json_parses_into_collections() {
        let c = parse_list(LIST).unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!(c[2].advises, ["essentials", "tetron-wm-tools"]);
        assert!(c[1].chosen && !c[2].chosen && c[2].apps == 77);
        assert!(c[1].missing[0].is_script() && !c[2].missing[0].is_script());
        assert_eq!(c[2].missing[0].package, "newsboat");
        assert!(parse_list("{\"error\":\"unknown\"}").is_none(), "not a list: an older tetron-appstore");
        assert!(parse_list("Usage: ...").is_none());
    }

    #[test]
    fn remove_plan_json_parses() {
        let p = parse_remove_plan(r#"{"action":"remove","metapackages":["tetron-wm-extras"],"apps":[{"id":"glow"}],"kept_for_other_collections":[]}"#).unwrap();
        assert_eq!(p, RemovePlan { debs: vec!["tetron-wm-extras".into()], apps: vec!["glow".into()] });
        assert!(parse_remove_plan(r#"{"action":"install"}"#).is_none());
    }

    #[test]
    fn chosen_reads_the_state_file_else_the_import_rule() {
        let none = |_: &str| false;
        let st = r#"{"collections":{"recommended":{"installed":[]},"tetron-wm-tools":{"installed":["x"]}}}"#;
        assert_eq!(chosen_from(Some(st), "size=extras\n", &none), ["tetron-wm-tools", "recommended"], "the file wins, catalog order");
        let old = r#"{"collections":{"desktop":{"installed":[]},"extras":{"installed":[]}}}"#;
        assert_eq!(chosen_from(Some(old), "", &none), ["tetron-wm-tools", "extras"], "the old name of tetron-wm-tools");
        assert!(chosen_from(Some(r#"{"collections":{}}"#), "size=extras\n", &none).is_empty(), "an empty file: none chosen");
        assert_eq!(chosen_from(None, "size=desktop\n", &none), ["tetron-wm-tools", "essentials"]);
        let debs = |p: &str| matches!(p, "tetron-wm-desktop" | "tetron-wm-essentials" | "tetron-wm-recommended");
        assert_eq!(chosen_from(None, "", &debs), ["tetron-wm-tools", "essentials", "recommended"]);
        assert!(chosen_from(None, "", &none).is_empty());
        assert_eq!(names_text(&[]), "none");
    }

    #[test]
    fn apply_command_is_valid_sh_and_runs_install_then_remove() {
        let bin = Path::new("/home/a b/.local/bin/tetron-appstore");
        let c = apply_command(bin, &["recommended".into(), "essentials".into()], &["extras".into()], false);
        assert!(std::process::Command::new("sh").args(["-n", "-c", &c]).status().unwrap().success(), "{c}");
        assert!(c.contains("'/home/a b/.local/bin/tetron-appstore' collection install 'recommended' 'essentials' --yes --no-scripts"), "{c}");
        assert!(c.find("collection install").unwrap() < c.find("collection remove 'extras' --yes").unwrap(), "{c}");
        assert!(c.ends_with("read _"), "{c}");
        let only = apply_command(bin, &["tetron-wm-tools".into()], &[], true);
        assert!(!only.contains("--no-scripts") && !only.contains("remove"), "{only}");
    }

    #[test]
    fn nix_apply_command_is_valid_sh_with_one_unit_per_change() {
        let c = nix_apply_command(&["essentials".into(), "tetron-wm-tools".into()], &["extras".into()]);
        assert!(std::process::Command::new("sh").args(["-n", "-c", &c]).status().unwrap().success(), "{c}");
        assert!(c.contains("step add-essentials:tetron-wm-tools;"), "{c}");
        assert!(c.find("step add-").unwrap() < c.find("step remove-extras;").unwrap(), "install first: {c}");
        assert!(c.ends_with("read _"), "{c}");
        let only = nix_apply_command(&[], &["extras".into()]);
        assert!(!only.contains("step add-"), "{only}");
    }

    #[test]
    fn nix_list_document_parses_like_the_appstore_one() {
        let j = r#"{"collections":[{"name":"essentials","description":"d","advises":[],"chosen":true,"apps":39,"missing":[]},
            {"name":"extras","description":"e","advises":["recommended"],"chosen":false,"apps":2,"missing":[{"id":"ncdu","kind":"package","package":"ncdu"}]}]}"#;
        let c = parse_list(j).unwrap();
        assert!(c[0].chosen && c[0].missing.is_empty());
        assert_eq!(c[1].missing[0].package, "ncdu");
        let p = parse_remove_plan(r#"{"action":"remove","metapackages":[],"apps":[{"id":"ncdu"}]}"#).unwrap();
        assert_eq!(p.apps, ["ncdu"]);
    }

    #[test]
    fn the_manager_decides_the_apply_command_and_the_row_text() {
        let nix = Manager::NixUpgrade(PathBuf::from("/x/tetron-nixos-upgrade"));
        let c = nix.apply_command(&["extras".into()], &[], true);
        assert!(c.contains("systemctl start --wait") && c.contains("step add-extras;"), "{c}");
        let app = Manager::Appstore(PathBuf::from("/x/tetron-appstore"));
        let c = app.apply_command(&["extras".into()], &[], true);
        assert!(c.contains("'/x/tetron-appstore' collection install 'extras' --yes") && !c.contains("systemctl"), "{c}");
        for u in [Unavailable::NoAppstore, Unavailable::NixNotInstalled, Unavailable::NoManager] {
            assert!(u.text().starts_with("needs "), "{}", u.text());
        }
        assert_ne!(Unavailable::NoAppstore.text(), Unavailable::NixNotInstalled.text());
        assert!(app.remove_plan(&[]).unwrap().apps.is_empty(), "nothing to remove: no program is run");
    }
}
