//! Return freed memory to the OS.
//!
//! glibc raises its mmap threshold after the first large free, so later big
//! buffers (a decoded picture, a PNG encode, a JSON frame carrying an image)
//! are served from the heap and the freed pages stay resident after the peak.
//! Measured: a graphics-capable terminal left the daemon at 51.9 MB PSS idle,
//! most of it transient wallpaper buffers that were already freed.
//!
//! `init` pins both thresholds so large allocations are mmapped and unmapped on
//! free; `trim` hands back what is left after a known burst of work. Both are
//! no-ops where glibc is not the allocator (musl, macOS, Windows).

/// Allocations of this size or more use mmap and are unmapped on free.
const MMAP_THRESHOLD: i32 = 128 * 1024;
/// Top-of-heap free space above this is returned with `brk`.
const TRIM_THRESHOLD: i32 = 256 * 1024;

/// Call once at process start, before any large allocation.
pub fn init() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: mallopt only sets allocator parameters; calling it before other
    // threads allocate heavily is the documented use. A failure (returns 0) is
    // harmless: the defaults stay.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, MMAP_THRESHOLD);
        libc::mallopt(libc::M_TRIM_THRESHOLD, TRIM_THRESHOLD);
    }
}

/// Give freed heap back to the OS now. Call after a burst of large temporary
/// buffers (wallpaper rebuild, image load).
pub fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim is safe to call from any thread at any time.
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn init_and_trim_do_not_panic_and_keep_allocations_working() {
        super::init();
        let big: Vec<u8> = vec![7; 4 * 1024 * 1024];
        assert_eq!(big.iter().map(|&b| b as u64).sum::<u64>(), 7 * 4 * 1024 * 1024);
        drop(big);
        super::trim();
        let again: Vec<u8> = vec![1; 1024];
        assert_eq!(again.len(), 1024);
    }

    /// The measurement itself: it reads the whole process's VmRSS, so it must run alone. The
    /// test below runs it in a child process (this test binary with only this test selected);
    /// run directly under the parallel test harness other tests' allocations disturb VmRSS.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[test]
    fn rss_probe() {
        if std::env::var_os("TETRON_WM_RSS_PROBE").is_none() {
            return; // only meaningful in the child process
        }
        super::init();
        fn rss_kb() -> u64 {
            std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
                .unwrap()
        }
        let before = rss_kb();
        let mut big = vec![0u8; 64 * 1024 * 1024];
        for i in (0..big.len()).step_by(4096) {
            big[i] = 1; // touch every page
        }
        let during = rss_kb();
        assert!(during >= before + 60 * 1024, "buffer resident: before {before} kB, during {during} kB");
        drop(big);
        let after = rss_kb();
        assert!(after < before + 8 * 1024, "freed buffer still resident: before {before} kB, after {after} kB");
    }

    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[test]
    fn freed_big_buffer_leaves_the_resident_set() {
        let exe = std::env::current_exe().unwrap();
        let out = std::process::Command::new(exe)
            .args(["--exact", "memtrim::tests::rss_probe", "--test-threads=1", "--nocapture"])
            .env("TETRON_WM_RSS_PROBE", "1")
            .output()
            .unwrap();
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}
