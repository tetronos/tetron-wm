//! Files left pane: the Network section (saved systems), browsing a system
//! over its backend in a tab without blocking, and the sshfs menu. The remote
//! is a fake backend; sshfs itself is not run here.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tetron_wm::contextmenu::MenuAction as A;
use tetron_wm::fileops::{Entry, FsOps};
use tetron_wm::filemanager::{FileManager, NetFs, NetSystem, Overlay, Target, SIDEBAR_W, SIDEBAR_W_DRIVES};
use tetron_wm::geometry::Point;
use tetron_wm::openwith::Role;

/// A remote with a home folder holding `docs/` and `notes.txt`; records ops.
struct FakeRemote {
    online: bool,
    delay: Duration,
    ops: Mutex<Vec<String>>,
}

impl FakeRemote {
    fn new(online: bool, delay: Duration) -> Arc<FakeRemote> {
        Arc::new(FakeRemote { online, delay, ops: Mutex::new(Vec::new()) })
    }
    fn ops(&self) -> Vec<String> {
        self.ops.lock().unwrap().clone()
    }
}

fn entry(dir: &Path, name: &str, is_dir: bool) -> Entry {
    Entry { name: name.into(), path: dir.join(name), is_dir, size: 5, modified: None, role: if is_dir { Role::Directory } else { Role::Text } }
}

impl FsOps for FakeRemote {
    fn list(&self, dir: &Path, _show_hidden: bool) -> io::Result<Vec<Entry>> {
        std::thread::sleep(self.delay);
        if !self.online {
            return Err(io::Error::other("offline"));
        }
        self.ops.lock().unwrap().push(format!("list {}", dir.display()));
        Ok(if dir == Path::new("/home/u") { vec![entry(dir, "docs", true), entry(dir, "notes.txt", false)] } else { vec![] })
    }
    fn mkdir(&self, parent: &Path, name: &str) -> io::Result<PathBuf> {
        self.ops.lock().unwrap().push(format!("mkdir {}/{name}", parent.display()));
        Ok(parent.join(name))
    }
    fn rename(&self, path: &Path, new_name: &str) -> io::Result<PathBuf> {
        Ok(path.with_file_name(new_name))
    }
    fn copy(&self, src: &Path, dst_dir: &Path) -> io::Result<PathBuf> {
        Ok(dst_dir.join(src.file_name().unwrap()))
    }
    fn move_to(&self, src: &Path, dst_dir: &Path) -> io::Result<PathBuf> {
        Ok(dst_dir.join(src.file_name().unwrap()))
    }
    fn trash(&self, path: &Path) -> io::Result<()> {
        self.ops.lock().unwrap().push(format!("trash {}", path.display()));
        Ok(())
    }
    fn set_mode(&self, _path: &Path, _mode: u32) -> io::Result<()> {
        Ok(())
    }
    fn is_local(&self) -> bool {
        false
    }
    fn home(&self) -> Option<PathBuf> {
        std::thread::sleep(self.delay);
        self.online.then(|| PathBuf::from("/home/u"))
    }
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tetron-wm-fmn-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn system(name: &str, fs: &Arc<FakeRemote>) -> NetSystem {
    let fs: NetFs = fs.clone();
    NetSystem { name: name.into(), target: format!("u@{name}"), port: Some(2222), fs }
}

fn row(buf: &tetron_wm::buffer::CellBuffer, y: i32, w: i32) -> String {
    (0..w).map(|x| buf.get(x, y).map_or(' ', |c| c.ch)).collect::<String>().trim_end().to_string()
}

/// Poll until the background work is done (fails after 3 s).
fn settle(fm: &mut FileManager) {
    let t = Instant::now();
    while fm.net_busy() {
        assert!(t.elapsed() < Duration::from_secs(3), "background work did not finish");
        fm.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Places (6 rows), a blank, "Network", then the systems: system k at top + 8 + k.
const NET0: i32 = 8;

#[test]
fn network_section_lists_systems_and_widens_the_pane() {
    let d = tmp("render");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    assert_eq!(fm.sidebar_w(), SIDEBAR_W);
    let r = FakeRemote::new(true, Duration::ZERO);
    fm.set_systems(vec![system("box", &r), system("server2", &r)]);
    assert_eq!(fm.sidebar_w(), SIDEBAR_W_DRIVES);
    let top = fm.listing_top();
    let buf = fm.render(80, 24);
    assert_eq!(row(&buf, top + NET0 - 1, SIDEBAR_W_DRIVES), "Network");
    assert!(row(&buf, top + NET0, SIDEBAR_W_DRIVES - 1).starts_with(" box"));
    assert!(row(&buf, top + NET0 + 1, SIDEBAR_W_DRIVES - 1).starts_with(" server2"));
    assert_eq!(fm.hit_test(Point::new(3, top + NET0 + 1), 80, 24), Some(Target::Net(1)));
    assert_eq!(fm.hit_test(Point::new(3, top + NET0 - 1), 80, 24), None, "the header is not a target");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn click_browses_the_system_in_the_tab_and_a_place_comes_back() {
    let d = tmp("browse");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let r = FakeRemote::new(true, Duration::ZERO);
    fm.set_systems(vec![system("box", &r)]);
    let top = fm.listing_top();
    assert!(fm.handle_click(Point::new(3, top + NET0), 80, 24, false, false));
    assert_eq!(fm.remote_name(), Some("box"));
    assert_eq!(fm.remote_target(), Some(("u@box".to_string(), Some(2222))));
    settle(&mut fm);
    assert_eq!(fm.cwd(), Path::new("/home/u"));
    assert_eq!(fm.entries().iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["docs", "notes.txt"]);
    assert!(row(&fm.render(80, 24), 0, 80).contains("box:/home/u"), "the path names the system");
    // Into a folder and back up stays on the system.
    fm.activate();
    settle(&mut fm);
    assert_eq!(fm.cwd(), Path::new("/home/u/docs"));
    fm.go_parent();
    settle(&mut fm);
    assert_eq!(fm.cwd(), Path::new("/home/u"));
    // A file is not opened with local apps (it is not on this disk).
    fm.select_at(1, false, false);
    fm.activate();
    assert_eq!(fm.take_action(), None);
    assert!(fm.status().contains("Mount and open"), "{}", fm.status());
    assert!(fm.thumbnail_requests().is_empty());
    // Home (a place) returns the tab to this machine.
    fm.handle_click(Point::new(3, top), 80, 24, false, false);
    assert_eq!(fm.remote_name(), None);
    assert!(!fm.net_busy());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_slow_or_offline_system_never_blocks_the_caller() {
    let d = tmp("slow");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let slow = FakeRemote::new(false, Duration::from_millis(400));
    fm.set_systems(vec![system("gone", &slow)]);
    let t = Instant::now();
    assert!(fm.open_system("gone"));
    fm.render(80, 24);
    assert!(t.elapsed() < Duration::from_millis(150), "browsing must return at once: {:?}", t.elapsed());
    assert!(fm.loading());
    assert!(fm.status().starts_with("Loading gone:"), "{}", fm.status());
    settle(&mut fm);
    assert!(fm.status().contains("can not connect"), "{}", fm.status());
    assert!(fm.entries().is_empty());
    assert!(!fm.open_system("nope"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn new_folder_and_trash_run_on_the_system() {
    let d = tmp("ops");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let r = FakeRemote::new(true, Duration::ZERO);
    fm.set_systems(vec![system("box", &r)]);
    fm.open_system("box");
    settle(&mut fm);
    fm.begin_new_folder();
    for c in "new".chars() {
        fm.overlay_char(c);
    }
    fm.overlay_commit();
    settle(&mut fm);
    fm.select_at(1, false, false);
    fm.begin_delete();
    fm.confirm_delete();
    settle(&mut fm);
    let ops = r.ops();
    assert!(ops.contains(&"mkdir /home/u/new".to_string()), "{ops:?}");
    assert!(ops.contains(&"trash /home/u/notes.txt".to_string()), "{ops:?}");
    assert!(!d.join("new").exists(), "nothing happened on this disk");
    assert!(ops.iter().filter(|o| o.starts_with("list /home/u")).count() >= 3, "reloaded after each op: {ops:?}");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn open_system_tab_reuses_the_tab_on_that_system() {
    let d = tmp("tabs");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let r = FakeRemote::new(true, Duration::ZERO);
    fm.set_systems(vec![system("box", &r)]);
    assert!(fm.open_system_tab("box"));
    settle(&mut fm);
    assert_eq!((fm.tab_count(), fm.active_tab()), (2, 1));
    assert_eq!(fm.remote_name(), Some("box"));
    fm.next_tab();
    assert_eq!(fm.remote_name(), None, "the first tab stays local");
    assert!(fm.open_system_tab("box"));
    assert_eq!((fm.tab_count(), fm.active_tab()), (2, 1));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn net_menu_offers_mount_or_unmount() {
    let d = tmp("menu");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let r = FakeRemote::new(true, Duration::ZERO);
    let sys = system("tetron-fmn-test-box", &r);
    let mount = sys.mount_dir();
    fm.set_systems(vec![sys]);
    let items = |fm: &FileManager| match fm.overlay() {
        Some(Overlay::NetMenu { menu, .. }) => menu.items.clone(),
        other => panic!("no network menu: {other:?}"),
    };
    fm.begin_net_menu(0, Point::new(1, 10));
    assert_eq!(items(&fm), [A::NetBrowse, A::NetMountOpen]);
    fm.cancel_overlay();
    fm.set_net_mounts(vec![mount.clone()]);
    fm.begin_net_menu(0, Point::new(1, 10));
    assert_eq!(items(&fm), [A::Open, A::NetBrowse, A::DriveUnmount, A::CopyPath]);
    fm.cancel_overlay();
    // Mounted: a click opens the mount folder on this machine.
    fm.activate_net(0);
    assert_eq!(fm.remote_name(), None);
    assert_eq!(fm.cwd(), mount.as_path());
    let _ = fs::remove_dir_all(&d);
}
