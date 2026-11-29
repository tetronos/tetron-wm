//! sshfs mounts of saved Systems under `~/Network/<name>`, for the Files left
//! pane's Network section. Mounted, a remote is a local folder, so local apps
//! open its files. Blocking calls: run them on a worker thread.

use std::path::{Path, PathBuf};

/// The mount folder of system `name`: `~/Network/<name>`, with `/` and leading
/// dots replaced so a name can never leave `~/Network`.
pub fn mount_dir(name: &str) -> PathBuf {
    let mut clean: String = name.chars().map(|c| if c == '/' || c == '\0' { '_' } else { c }).collect();
    while clean.starts_with('.') {
        clean.replace_range(0..1, "_");
    }
    if clean.is_empty() {
        clean.push('_');
    }
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).join("Network").join(clean)
}

/// Decode the octal escapes (`\040` = space) of a /proc/mounts field.
fn unescape(field: &str) -> String {
    let b = field.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
            out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The sshfs mount points in a /proc/mounts text.
pub fn parse_sshfs_mounts(mounts: &str) -> Vec<PathBuf> {
    mounts
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (_src, dir, fstype) = (f.next()?, f.next()?, f.next()?);
            (fstype == "fuse.sshfs").then(|| PathBuf::from(unescape(dir)))
        })
        .collect()
}

/// The sshfs mount points on this machine now.
pub fn sshfs_mounts() -> Vec<PathBuf> {
    std::fs::read_to_string("/proc/self/mounts").map(|s| parse_sshfs_mounts(&s)).unwrap_or_default()
}

/// The sshfs arguments that mount `target`'s home at `dir`. Key auth only
/// (BatchMode: no password prompt to hang on); reconnect after a dropped link,
/// and give up on a dead one after 3 missed keepalives so a call into the mount
/// returns an error instead of hanging.
pub fn sshfs_args(target: &str, port: Option<u16>, dir: &Path) -> Vec<String> {
    let mut a = vec![
        format!("{target}:"),
        dir.to_string_lossy().into_owned(),
        "-o".into(),
        "reconnect,ServerAliveInterval=15,ServerAliveCountMax=3,BatchMode=yes,ConnectTimeout=5".into(),
    ];
    if let Some(p) = port {
        a.extend(["-p".into(), p.to_string()]);
    }
    a
}

fn capped(program: &str, args: &[String], secs: u64) -> Result<(), String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match crate::system::run_capped_status(program, &args, secs) {
        crate::system::Capped::Done => Ok(()),
        crate::system::Capped::Failed(e) => Err(e),
        crate::system::Capped::StillRunning => Err(format!("{program} did not finish in {secs}s")),
        crate::system::Capped::Missing(e) => Err(format!("{program}: {e}")),
    }
}

/// Mount `target` (its home folder) at `dir` with sshfs; returns `dir`.
pub fn mount(target: &str, port: Option<u16>, dir: &Path) -> Result<PathBuf, String> {
    if sshfs_mounts().iter().any(|m| m == dir) {
        return Ok(dir.to_path_buf());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("can not create {}: {e}", dir.display()))?;
    match capped("sshfs", &sshfs_args(target, port, dir), 20) {
        Ok(()) => Ok(dir.to_path_buf()),
        Err(e) if e.starts_with("sshfs: ") && e.contains("No such file") => Err("sshfs is not installed (sudo apt install sshfs)".into()),
        // Key auth refused or host unknown: ssh (BatchMode) hangs up, and
        // sshfs only says "read: Connection reset by peer".
        Err(e) => Err(format!("{e} (is the system online and its ssh key installed? Systems > Add Remote sets it up)")),
    }
}

/// Unmount the sshfs mount at `dir` (fusermount3, else fusermount). A mount
/// whose host is gone is detached lazily so the unmount can not hang.
pub fn unmount(dir: &Path) -> Result<(), String> {
    let d = dir.to_string_lossy().into_owned();
    let mut last = String::new();
    for prog in ["fusermount3", "fusermount"] {
        match capped(prog, &["-u".into(), d.clone()], 10) {
            Ok(()) => return Ok(()),
            Err(e) if e.contains("No such file") && e.starts_with(prog) => continue,
            Err(e) if e.contains("busy") => return Err(format!("{} is busy (a program has a file open there)", dir.display())),
            Err(e) => {
                // Not connected / transport endpoint gone: detach lazily.
                if capped(prog, &["-uz".into(), d.clone()], 10).is_ok() {
                    return Ok(());
                }
                last = e;
                break;
            }
        }
    }
    Err(if last.is_empty() { "fusermount is not installed (sudo apt install fuse3)".into() } else { last })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_dir_stays_under_network() {
        let d = mount_dir("../etc");
        assert!(d.ends_with("Network/_._etc"), "{}", d.display());
        assert!(mount_dir("").ends_with("Network/_"));
        assert!(mount_dir("box 2").ends_with("Network/box 2"));
    }

    #[test]
    fn parses_only_sshfs_and_unescapes() {
        let m = "sysfs /sys sysfs rw 0 0\nu@box: /home/u/Network/my\\040box fuse.sshfs rw,user_id=1000 0 0\n/dev/sdb1 /media/u/STICK exfat rw 0 0\n";
        assert_eq!(parse_sshfs_mounts(m), vec![PathBuf::from("/home/u/Network/my box")]);
    }

    #[test]
    fn args_carry_port_and_keepalive() {
        let a = sshfs_args("u@box", Some(2222), Path::new("/n/box"));
        assert_eq!(a[0], "u@box:");
        assert_eq!(a[1], "/n/box");
        assert!(a[3].contains("reconnect") && a[3].contains("BatchMode=yes") && a[3].contains("ServerAliveInterval"));
        assert_eq!(&a[4..], ["-p", "2222"]);
        assert_eq!(sshfs_args("box", None, Path::new("/n")).len(), 4);
    }
}
