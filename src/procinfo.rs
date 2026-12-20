//! The parent and the name of a process: `/proc` on Linux, libproc on macOS.

/// Parent pid and command name (at most 15 characters) of `pid`, if it runs.
#[cfg(target_os = "linux")]
pub fn parent_and_name(pid: u32) -> Option<(u32, String)> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let field = |k: &str| status.lines().find_map(|l| l.strip_prefix(k)).map(str::trim);
    Some((field("PPid:")?.parse().ok()?, field("Name:")?.to_string()))
}

/// Parent pid and command name (at most 15 characters) of `pid`, if it runs. The short form
/// of the process info is readable for every user's processes, as `ps` shows them.
#[cfg(target_os = "macos")]
pub fn parent_and_name(pid: u32) -> Option<(u32, String)> {
    // sys/proc_info.h: PROC_PIDT_SHORTBSDINFO and struct proc_bsdshortinfo.
    const PROC_PIDT_SHORTBSDINFO: libc::c_int = 13;
    #[repr(C)]
    struct ShortInfo {
        pid: u32,
        ppid: u32,
        pgid: u32,
        status: u32,
        comm: [u8; 16],
        flags_and_ids: [u32; 8],
    }
    let size = std::mem::size_of::<ShortInfo>() as libc::c_int;
    // SAFETY: an all-zero ShortInfo is valid, and the kernel writes at most `size` bytes to it.
    let info = unsafe {
        let mut info: ShortInfo = std::mem::zeroed();
        let n = libc::proc_pidinfo(pid as libc::c_int, PROC_PIDT_SHORTBSDINFO, 0, (&mut info as *mut ShortInfo).cast(), size);
        (n == size).then_some(info)?
    };
    let len = info.comm.iter().position(|b| *b == 0).unwrap_or(info.comm.len());
    Some((info.ppid, String::from_utf8_lossy(&info.comm[..len]).into_owned()))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn parent_and_name(_pid: u32) -> Option<(u32, String)> {
    None
}

/// `pid` and its parents, nearest first. Empty when `pid` does not run.
pub fn lineage(pid: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut p = pid;
    while out.len() < 64 {
        let Some((parent, _)) = parent_and_name(p) else { break };
        out.push(p);
        p = parent;
    }
    out
}

/// Whether process `pid` is `ancestor` or runs below it.
pub fn descends_from(pid: u32, ancestor: u32) -> bool {
    pid == ancestor || lineage(pid).contains(&ancestor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_and_a_grandchild() {
        let me = std::process::id();
        assert_eq!(parent_and_name(me).map(|(p, _)| p), Some(std::os::unix::process::parent_id()));
        // sh stays the parent of sleep: the command after it keeps sh from replacing itself.
        let mut sh = std::process::Command::new("sh")
            .args(["-c", "sleep 30 & echo $!; wait; :"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(sh.stdout.take().unwrap()), &mut line).unwrap();
        let sleep: u32 = line.trim().parse().unwrap();
        let t = std::time::Instant::now();
        while parent_and_name(sleep).is_none_or(|(_, n)| n != "sleep") && t.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(parent_and_name(sleep), Some((sh.id(), "sleep".to_string())));
        assert!(descends_from(sleep, sh.id()) && descends_from(sleep, me) && descends_from(me, me));
        assert!(!descends_from(me, sleep) && !descends_from(me, sh.id()));
        unsafe { libc::kill(sleep as i32, libc::SIGTERM) };
        let _ = sh.wait();
        assert!(parent_and_name(sleep).is_none_or(|(p, _)| p != sh.id()), "gone");
    }
}
