//! Live checks of the Files Network section against a real ssh host with key
//! auth: browsing over ssh in a tab, and an sshfs mount and unmount.
//! Ignored by default; run with a target:
//!   TETRON_TEST_SSH_TARGET=user@host cargo test --test files_network_live_tests -- --ignored

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tetron_wm::filemanager::{FileManager, NetSystem};

fn target() -> String {
    std::env::var("TETRON_TEST_SSH_TARGET").expect("set TETRON_TEST_SSH_TARGET=user@host")
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tetron-wm-live-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
#[ignore]
fn browse_over_ssh_in_a_tab() {
    let d = scratch("browse");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.set_systems(vec![NetSystem::ssh("live".into(), target(), None)]);
    let t = Instant::now();
    assert!(fm.open_system("live"));
    assert!(t.elapsed() < Duration::from_millis(100), "browse returned at once");
    while fm.net_busy() {
        assert!(t.elapsed() < Duration::from_secs(20), "listing did not finish");
        fm.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    eprintln!("remote home {} with {} entries, {:?}", fm.cwd().display(), fm.entries().len(), t.elapsed());
    assert!(fm.cwd().is_absolute() && fm.cwd() != std::path::Path::new("~"), "{}", fm.status());
    assert!(!fm.entries().is_empty(), "{}", fm.status());
    let _ = std::fs::remove_dir(&d);
}

#[test]
#[ignore]
fn sshfs_mount_read_unmount() {
    let dir = scratch("mnt");
    let got = tetron_wm::netmount::mount(&target(), None, &dir).expect("mount");
    assert_eq!(got, dir);
    assert!(tetron_wm::netmount::sshfs_mounts().contains(&dir), "listed in /proc/mounts");
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    eprintln!("mounted {} entries: {:?}", names.len(), names.iter().take(5).collect::<Vec<_>>());
    assert!(!names.is_empty());
    // Mounting again is a no-op.
    assert_eq!(tetron_wm::netmount::mount(&target(), None, &dir).unwrap(), dir);
    tetron_wm::netmount::unmount(&dir).expect("unmount");
    assert!(!tetron_wm::netmount::sshfs_mounts().contains(&dir), "gone after unmount");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "the mount folder is empty again");
    let _ = std::fs::remove_dir(&dir);
}

#[test]
#[ignore]
fn mount_of_an_unknown_host_fails_with_a_hint() {
    let dir = scratch("bad");
    let err = tetron_wm::netmount::mount("nobody@192.0.2.1", None, &dir).unwrap_err();
    eprintln!("error: {err}");
    assert!(err.contains("ssh key"), "{err}");
    assert!(!tetron_wm::netmount::sshfs_mounts().contains(&dir));
    let _ = std::fs::remove_dir(&dir);
}
