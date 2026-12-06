//! `tetron-wm console`: the login console of the machine (spec WMCON-001, WMCON-002).
//!
//! The tetron console is vtium (or kmscon, its fallback) on tty3, with a plain getty on
//! tty1 as the rescue login (WMINST-017). Two commands change it, for every caller (the
//! suite script, the TetronOS installer, later the tetron-users app):
//!
//! - `console autologin on NAME | off | status`: a drop-in per console unit that runs
//!   agetty with `--autologin NAME`. Written for the next login prompt; no unit is
//!   restarted, so a running session is never touched.
//! - `console boot desktop | console | status`: whether an installed display manager
//!   starts at boot. With none enabled, tetron-console-switch-to-tty3.service shows tty3.
//!
//! What can be decided from text is in pure functions (tested below); the rest shells
//! out through `run_capped` and logs each step.

use crate::system::{run_capped, run_capped_status, Capped};
use std::path::{Path, PathBuf};

/// The VT of the tetron console.
pub const CONSOLE_VT: &str = "tty3";
const UNIT_DIR: &str = "/etc/systemd/system";
const DROPIN: &str = "autologin.conf";
const HEADER: &str = "# written by tetron-wm console autologin";
const DM_ALIAS: &str = "display-manager.service";
/// Display managers looked for when /etc/X11/default-display-manager names none.
const DISPLAY_MANAGERS: [&str; 4] = ["gdm3", "gdm", "lightdm", "sddm"];

/// A console program that runs the login on a VT, and the TERM its agetty sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Console {
    Vtium,
    Kmscon,
}

impl Console {
    pub const ALL: [Console; 2] = [Console::Vtium, Console::Kmscon];
    fn unit_prefix(self) -> &'static str {
        match self {
            Console::Vtium => "vtium",
            Console::Kmscon => "kmsconvt",
        }
    }
    fn term(self) -> &'static str {
        match self {
            Console::Vtium => "xterm-vtium",
            Console::Kmscon => "xterm-256color",
        }
    }
    /// The unit on `vt`, e.g. vtium@tty3.service.
    pub fn unit(self, vt: &str) -> String {
        format!("{}@{vt}.service", self.unit_prefix())
    }
}

/// The ExecStart= that systemd runs, from `systemctl cat UNIT` output: the last value
/// after the last empty `ExecStart=` (which resets the list), leaving out the file
/// `skip` (our own drop-in, so a rewrite starts from the unit's own line).
pub fn effective_execstart(cat: &str, skip: &str) -> Option<String> {
    let mut cur: Option<String> = None;
    let mut skipping = false;
    for line in cat.lines() {
        let t = line.trim();
        // systemctl cat prints "# /path/to/file" before each file.
        if let Some(path) = t.strip_prefix("# /") {
            skipping = format!("/{path}") == skip;
            continue;
        }
        if skipping {
            continue;
        }
        if let Some(v) = t.strip_prefix("ExecStart=") {
            cur = (!v.trim().is_empty()).then(|| v.trim().to_string());
        }
    }
    cur
}

/// The ExecStart line with agetty logging `user` in: the unit's own line up to any
/// `--login`, then `--login -- /sbin/agetty --autologin USER --noclear - TERM`.
pub fn autologin_line(execstart: &str, user: &str, console: Console) -> String {
    let base = match execstart.find(" --login ").or_else(|| execstart.ends_with(" --login").then(|| execstart.len() - 8)) {
        Some(i) => &execstart[..i],
        None => execstart,
    };
    format!("{} --login -- /sbin/agetty --autologin {user} --noclear - {}", base.trim_end(), console.term())
}

/// The drop-in text for `autologin_line`.
pub fn autologin_dropin(execstart: &str, user: &str, console: Console) -> String {
    format!("{HEADER}\n[Service]\nExecStart=\nExecStart={}\n", autologin_line(execstart, user, console))
}

/// The user an ExecStart logs in automatically (`--autologin NAME`), if any.
pub fn autologin_user(execstart: &str) -> Option<String> {
    let mut it = execstart.split_whitespace();
    while let Some(w) = it.next() {
        if w == "--autologin" {
            return it.next().map(str::to_string);
        }
        if let Some(u) = w.strip_prefix("--autologin=") {
            return Some(u.to_string());
        }
    }
    None
}

/// A login name safe to put in a unit file: what useradd accepts by default.
pub fn valid_user(name: &str) -> bool {
    let mut c = name.chars();
    matches!(c.next(), Some(ch) if ch.is_ascii_lowercase() || ch == '_')
        && name.len() <= 32
        && name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
}

/// The display manager unit: the program /etc/X11/default-display-manager names (Debian
/// writes it), else the first of `DISPLAY_MANAGERS` that `has_unit` knows.
pub fn pick_display_manager(default_dm: Option<&str>, has_unit: impl Fn(&str) -> bool) -> Option<String> {
    let named = default_dm.and_then(|p| Path::new(p.trim()).file_name()).and_then(|n| n.to_str()).map(|n| format!("{n}.service"));
    named.into_iter().chain(DISPLAY_MANAGERS.iter().map(|d| format!("{d}.service"))).find(|u| has_unit(u))
}

fn dropin_path(console: Console, vt: &str) -> PathBuf {
    Path::new(UNIT_DIR).join(format!("{}.d", console.unit(vt))).join(DROPIN)
}

fn systemctl_cat(unit: &str) -> Option<String> {
    run_capped("systemctl", &["cat", unit], 10)
}

fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions and can not fail.
    unsafe { libc::geteuid() == 0 }
}

fn daemon_reload() -> bool {
    let ok = matches!(run_capped_status("systemctl", &["daemon-reload"], 60), Capped::Done);
    crate::dbg_log(&format!("console: systemctl daemon-reload {}", if ok { "ok" } else { "failed" }));
    ok
}

/// Write `text` to `path` through a temporary file in the same folder.
fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("conf.new");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// The user the console on `vt` logs in automatically (vtium, else kmscon), read from the
/// units systemd sees.
fn autologin_status(vt: &str) -> Option<String> {
    Console::ALL.iter().find_map(|&c| {
        let cat = systemctl_cat(&c.unit(vt)).or_else(|| std::fs::read_to_string(dropin_path(c, vt)).ok())?;
        effective_execstart(&cat, "").and_then(|e| autologin_user(&e))
    })
}

fn autologin_on(user: &str, vt: &str) -> i32 {
    if !valid_user(user) {
        eprintln!("tetron-wm console autologin: '{user}' is not a valid login name");
        return 2;
    }
    if run_capped("getent", &["passwd", user], 10).is_none_or(|o| o.trim().is_empty()) {
        eprintln!("tetron-wm console autologin: no local user '{user}'");
        return 1;
    }
    let mut wrote = 0;
    for console in Console::ALL {
        let unit = console.unit(vt);
        let own = dropin_path(console, vt);
        let Some(exec) = systemctl_cat(&unit).and_then(|c| effective_execstart(&c, &own.to_string_lossy())) else {
            crate::dbg_log(&format!("console: autologin: {unit} not installed, skipped"));
            continue;
        };
        match write_file(&own, &autologin_dropin(&exec, user, console)) {
            Ok(()) => {
                crate::dbg_log(&format!("console: autologin {user} written to {}", own.display()));
                println!("{unit}: logs in {user} automatically from the next login prompt");
                wrote += 1;
            }
            Err(e) => {
                crate::log_error(&format!("console: autologin: writing {}: {e}", own.display()));
                eprintln!("tetron-wm console autologin: can not write {}: {e}", own.display());
                return 1;
            }
        }
    }
    if wrote == 0 {
        eprintln!("tetron-wm console autologin: neither vtium nor kmscon is installed for {vt}");
        return 1;
    }
    daemon_reload();
    println!("Anyone at this keyboard gets the account {user} on {vt} without a password.");
    0
}

fn autologin_off(vt: &str) -> i32 {
    for console in Console::ALL {
        let own = dropin_path(console, vt);
        if own.exists() {
            if let Err(e) = std::fs::remove_file(&own) {
                eprintln!("tetron-wm console autologin: can not remove {}: {e}", own.display());
                return 1;
            }
            crate::dbg_log(&format!("console: autologin removed: {}", own.display()));
            if let Some(dir) = own.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }
    daemon_reload();
    match autologin_status(vt) {
        Some(u) => {
            eprintln!("tetron-wm console autologin: {vt} still logs in {u}: another drop-in sets it (systemctl cat {})", Console::Vtium.unit(vt));
            1
        }
        None => {
            println!("{vt}: login prompt from the next login (autologin off)");
            0
        }
    }
}

fn dm_unit() -> Option<String> {
    let default_dm = std::fs::read_to_string("/etc/X11/default-display-manager").ok();
    pick_display_manager(default_dm.as_deref(), |u| systemctl_cat(u).is_some())
}

fn dm_enabled() -> bool {
    Path::new(UNIT_DIR).join(DM_ALIAS).exists()
}

fn boot_status() -> i32 {
    match (dm_enabled(), dm_unit()) {
        (true, dm) => println!("desktop ({}): its login at boot; the tetron console is on Ctrl+Alt+F3", dm.unwrap_or_else(|| DM_ALIAS.into())),
        (false, Some(dm)) => println!("console: the tetron console at boot; the desktop ({dm}) is installed but does not start (console boot desktop)"),
        (false, None) => println!("console: the tetron console at boot; no desktop is installed"),
    }
    0
}

fn boot_desktop() -> i32 {
    let Some(dm) = dm_unit() else {
        eprintln!("tetron-wm console boot: no display manager is installed (for example: apt install lightdm)");
        return 1;
    };
    if let Capped::Failed(e) | Capped::Missing(e) = run_capped_status("systemctl", &["enable", &dm], 60) {
        eprintln!("tetron-wm console boot: systemctl enable {dm}: {e}");
        return 1;
    }
    crate::dbg_log(&format!("console: boot desktop: enabled {dm}"));
    if run_capped("systemctl", &["get-default"], 10).is_some_and(|t| t.trim() == "multi-user.target") {
        if let Capped::Failed(e) | Capped::Missing(e) = run_capped_status("systemctl", &["set-default", "graphical.target"], 30) {
            eprintln!("tetron-wm console boot: systemctl set-default graphical.target: {e}");
            return 1;
        }
        crate::dbg_log("console: boot desktop: default target graphical.target");
    }
    println!("At the next boot: the desktop login ({dm}). The tetron console stays on Ctrl+Alt+F3.");
    0
}

fn boot_console() -> i32 {
    let Some(dm) = dm_unit() else {
        println!("No display manager is installed: the tetron console already shows at boot.");
        return 0;
    };
    if let Capped::Failed(e) | Capped::Missing(e) = run_capped_status("systemctl", &["disable", &dm], 60) {
        eprintln!("tetron-wm console boot: systemctl disable {dm}: {e}");
        return 1;
    }
    crate::dbg_log(&format!("console: boot console: disabled {dm}"));
    println!("At the next boot: the tetron console. The desktop ({dm}) stays installed; `tetron-wm console boot desktop` brings it back.");
    0
}

const USAGE: &str = "usage: tetron-wm console autologin on NAME | off | status [--vt ttyN]\n       tetron-wm console boot desktop | console | status\n";

/// `tetron-wm console ...`; returns the exit code.
pub fn run(args: &[String]) -> i32 {
    let mut words: Vec<&str> = Vec::new();
    let mut vt = CONSOLE_VT.to_string();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--vt" {
            match it.next().map(|v| if v.starts_with("tty") { v.clone() } else { format!("tty{v}") }) {
                Some(v) if v[3..].parse::<u8>().is_ok_and(|n| (1..=63).contains(&n)) => vt = v,
                _ => {
                    eprint!("tetron-wm console: --vt needs a VT number\n{USAGE}");
                    return 2;
                }
            }
        } else {
            words.push(a);
        }
    }
    let changes = matches!(words.as_slice(), ["autologin", "on", _] | ["autologin", "off"] | ["boot", "desktop" | "console"]);
    if changes && !is_root() {
        eprintln!("tetron-wm console: this changes the system's login: run it with sudo");
        return 1;
    }
    match words.as_slice() {
        ["autologin", "on", user] => autologin_on(user, &vt),
        ["autologin", "off"] => autologin_off(&vt),
        ["autologin", "status"] => {
            match autologin_status(&vt) {
                Some(u) => println!("on {u}"),
                None => println!("off"),
            }
            0
        }
        ["boot", "desktop"] => boot_desktop(),
        ["boot", "console"] => boot_console(),
        ["boot", "status"] => boot_status(),
        _ => {
            eprint!("{USAGE}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VTIUM_CAT: &str = "# /usr/lib/systemd/system/vtium@.service\n[Unit]\nDescription=vtium on %I\n[Service]\nType=notify\nExecStart=/usr/bin/vtium --vt=%I --no-switchvt\n";
    const KMSCON_CAT: &str = "# /usr/lib/systemd/system/kmsconvt@.service\n[Service]\nExecStart=/usr/bin/kmscon \"--vt=%I\" --seats=seat0 --no-switchvt\n\n# /usr/lib/systemd/system/kmsconvt@.service.d/10-tetronos-console.conf\n[Service]\nExecStart=\nExecStart=/usr/bin/kmscon \"--vt=%I\" --no-switchvt --mouse --xkb-layout=us \"--font-name=DejaVu Sans Mono\" --font-size=14 --login -- /sbin/agetty --noclear - xterm-256color\n";

    #[test]
    fn vtium_autologin_matches_the_installer() {
        // tetronos-install writes this exact line (its spec: the same text as this command).
        let e = effective_execstart(VTIUM_CAT, "").unwrap();
        assert_eq!(autologin_line(&e, "ann", Console::Vtium), "/usr/bin/vtium --vt=%I --no-switchvt --login -- /sbin/agetty --autologin ann --noclear - xterm-vtium");
    }

    #[test]
    fn kmscon_autologin_keeps_the_tetronos_options() {
        let e = effective_execstart(KMSCON_CAT, "").unwrap();
        assert_eq!(
            autologin_line(&e, "ann", Console::Kmscon),
            "/usr/bin/kmscon \"--vt=%I\" --no-switchvt --mouse --xkb-layout=us \"--font-name=DejaVu Sans Mono\" --font-size=14 --login -- /sbin/agetty --autologin ann --noclear - xterm-256color"
        );
    }

    #[test]
    fn own_dropin_is_skipped_so_a_rewrite_starts_from_the_unit() {
        let own = "/etc/systemd/system/vtium@tty3.service.d/autologin.conf";
        let cat = format!("{VTIUM_CAT}\n# {own}\n{}", autologin_dropin("/usr/bin/vtium --vt=%I --no-switchvt", "old", Console::Vtium));
        let e = effective_execstart(&cat, own).unwrap();
        assert_eq!(e, "/usr/bin/vtium --vt=%I --no-switchvt");
        assert_eq!(autologin_user(&effective_execstart(&cat, "").unwrap()).as_deref(), Some("old"));
        assert_eq!(autologin_line(&effective_execstart(&cat, "").unwrap(), "new", Console::Vtium).matches("--login").count(), 1);
    }

    #[test]
    fn empty_execstart_resets() {
        assert_eq!(effective_execstart("[Service]\nExecStart=/a\nExecStart=\n", ""), None);
    }

    #[test]
    fn dropin_text() {
        let d = autologin_dropin("/usr/bin/vtium --vt=%I --no-switchvt", "ann", Console::Vtium);
        assert!(d.starts_with(HEADER));
        assert!(d.contains("\n[Service]\nExecStart=\nExecStart=/usr/bin/vtium"));
    }

    #[test]
    fn autologin_user_forms() {
        assert_eq!(autologin_user("agetty --autologin bob --noclear").as_deref(), Some("bob"));
        assert_eq!(autologin_user("agetty --autologin=bob").as_deref(), Some("bob"));
        assert_eq!(autologin_user("agetty --noclear - xterm"), None);
    }

    #[test]
    fn user_names() {
        assert!(valid_user("ann") && valid_user("_svc") && valid_user("a-b_1"));
        assert!(!valid_user("") && !valid_user("Ann") && !valid_user("1a") && !valid_user("a b") && !valid_user("a;rm") && !valid_user("a\nExecStart=x"));
    }

    #[test]
    fn display_manager_choice() {
        let has = |u: &str| u == "lightdm.service" || u == "gdm3.service";
        assert_eq!(pick_display_manager(Some("/usr/sbin/lightdm\n"), has).as_deref(), Some("lightdm.service"));
        assert_eq!(pick_display_manager(None, has).as_deref(), Some("gdm3.service"));
        assert_eq!(pick_display_manager(Some("/usr/sbin/xdm"), has).as_deref(), Some("gdm3.service"));
        assert_eq!(pick_display_manager(None, |_| false), None);
    }

    #[test]
    fn root_check_comes_before_any_change() {
        if is_root() {
            return;
        }
        assert_eq!(run(&["autologin".into(), "on".into(), "ann".into()]), 1);
        assert_eq!(run(&["boot".into(), "desktop".into()]), 1);
        assert_eq!(run(&["bogus".into()]), 2);
        assert_eq!(run(&[]), 2);
        assert_eq!(run(&["autologin".into(), "on".into(), "ann".into(), "--vt".into(), "x".into()]), 2);
    }
}
