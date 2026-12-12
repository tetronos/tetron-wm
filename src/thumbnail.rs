//! Background thumbnail loader.
//!
//! Reading + decoding image files is done on a dedicated worker thread, never on
//! the desktop loop. A large photo merely takes a moment; an iCloud-offloaded
//! ("dataless") file or one on a stalled mount blocks the *worker* indefinitely
//! instead of freezing the whole desktop (that one thumbnail simply never
//! appears). The session queues paths and drains finished PNGs each frame.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// A finished thumbnail: the source path plus the downscaled PNG and its size.
pub struct ThumbResult {
    pub path: PathBuf,
    pub png: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

/// Thumbnails kept at once (the least recently used are dropped beyond this). A thumbnail is
/// about 24 KB, so this is about 6 MB; the Files view only asks for the rows it shows.
pub const THUMB_CACHE_MAX: usize = 256;

/// Path to loaded-thumbnail id, bounded: `get` marks an entry as used, `evict` drops the least
/// recently used entries beyond `cap`. Entries asked for every frame (what is on screen, desktop
/// pins) stay.
pub struct ThumbCache {
    map: std::collections::HashMap<PathBuf, (u64, u64)>,
    tick: u64,
    cap: usize,
}

impl ThumbCache {
    pub fn new(cap: usize) -> Self {
        Self { map: Default::default(), tick: 0, cap: cap.max(1) }
    }

    /// The id for `path`, marking it as just used.
    pub fn get(&mut self, path: &std::path::Path) -> Option<u64> {
        self.tick += 1;
        let tick = self.tick;
        self.map.get_mut(path).map(|e| {
            e.1 = tick;
            e.0
        })
    }

    pub fn insert(&mut self, path: PathBuf, id: u64) {
        self.tick += 1;
        self.map.insert(path, (id, self.tick));
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Drop the least recently used entries beyond the cap. Returns the paths dropped (so they can
    /// be requested again later) and the image ids no remaining entry uses (to remove from the image
    /// store: two files with the same pixels share an id).
    pub fn evict(&mut self) -> (Vec<PathBuf>, Vec<u64>) {
        if self.map.len() <= self.cap {
            return (Vec::new(), Vec::new());
        }
        let mut by_age: Vec<(u64, PathBuf)> = self.map.iter().map(|(p, e)| (e.1, p.clone())).collect();
        by_age.sort();
        let drop_n = self.map.len() - self.cap;
        let mut paths = Vec::with_capacity(drop_n);
        let mut ids = Vec::new();
        for (_, p) in by_age.into_iter().take(drop_n) {
            if let Some((id, _)) = self.map.remove(&p) {
                ids.push(id);
            }
            paths.push(p);
        }
        ids.sort_unstable();
        ids.dedup();
        let live: std::collections::HashSet<u64> = self.map.values().map(|e| e.0).collect();
        ids.retain(|id| !live.contains(id));
        (paths, ids)
    }
}

/// Queues image paths and yields decoded thumbnails off-thread.
pub struct ThumbLoader {
    req: mpsc::Sender<(PathBuf, u32, u32)>,
    res: mpsc::Receiver<ThumbResult>,
    requested: HashSet<PathBuf>,
}

impl Default for ThumbLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ThumbLoader {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<(PathBuf, u32, u32)>();
        let (res_tx, res_rx) = mpsc::channel::<ThumbResult>();
        std::thread::spawn(move || {
            // A blocking read here stalls only this worker, never the desktop loop.
            while let Ok((path, w, h)) = req_rx.recv() {
                if let Some(r) = load_thumb(&path, w, h) {
                    let _ = res_tx.send(r);
                }
            }
        });
        Self { req: req_tx, res: res_rx, requested: HashSet::new() }
    }

    /// Queue `path` for thumbnailing at most once. Non-blocking.
    pub fn request(&mut self, path: PathBuf, w: u32, h: u32) {
        if self.requested.insert(path.clone()) {
            let _ = self.req.send((path, w, h));
        }
    }

    /// Allow `path` to be requested again (its thumbnail was evicted from the cache).
    pub fn forget(&mut self, path: &std::path::Path) {
        self.requested.remove(path);
    }

    /// Collect any thumbnails finished since the last call. Non-blocking.
    pub fn drain(&self) -> Vec<ThumbResult> {
        let mut out = Vec::new();
        while let Ok(r) = self.res.try_recv() {
            out.push(r);
        }
        out
    }
}

fn load_thumb(path: &Path, w: u32, h: u32) -> Option<ThumbResult> {
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let thumb = img.thumbnail(w.max(1), h.max(1));
    let (tw, th) = (thumb.width(), thumb.height());
    let mut buf = std::io::Cursor::new(Vec::new());
    thumb.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(ThumbResult { path: path.to_path_buf(), png: buf.into_inner(), w: tw, h: th })
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    fn p(n: u32) -> PathBuf {
        PathBuf::from(format!("/photos/{n}.png"))
    }

    #[test]
    fn over_the_cap_the_least_recently_used_go_first() {
        let mut c = ThumbCache::new(3);
        for n in 0..5 {
            c.insert(p(n), 100 + n as u64);
        }
        c.get(&p(0)); // used again: now the newest
        let (paths, ids) = c.evict();
        assert_eq!(c.len(), 3);
        assert_eq!(paths, vec![p(1), p(2)], "oldest unused entries dropped, 0 was refreshed");
        assert_eq!(ids, vec![101, 102]);
        assert!(c.get(&p(0)).is_some() && c.get(&p(3)).is_some() && c.get(&p(4)).is_some());
        assert!(c.get(&p(1)).is_none());
    }

    #[test]
    fn within_the_cap_nothing_is_evicted() {
        let mut c = ThumbCache::new(10);
        c.insert(p(1), 1);
        assert_eq!(c.evict(), (Vec::new(), Vec::new()));
    }

    #[test]
    fn an_image_id_shared_by_a_kept_file_is_not_removed() {
        let mut c = ThumbCache::new(1);
        c.insert(p(1), 7); // same pixels as p(2)
        c.insert(p(2), 7);
        let (paths, ids) = c.evict();
        assert_eq!(paths, vec![p(1)]);
        assert!(ids.is_empty(), "id 7 is still used by {:?}", p(2));
    }

    #[test]
    fn entries_asked_for_every_frame_survive_a_long_browse() {
        let mut c = ThumbCache::new(4);
        c.insert(p(0), 1000); // a desktop pin, looked up every frame
        for n in 1..50 {
            c.insert(p(n), n as u64);
            c.get(&p(0));
            c.evict();
        }
        assert!(c.get(&p(0)).is_some());
        assert_eq!(c.len(), 4);
    }

    #[test]
    fn an_evicted_path_can_be_requested_again() {
        let mut l = ThumbLoader::new();
        l.request(p(9), 8, 8);
        assert!(l.requested.contains(&p(9)));
        l.forget(&p(9));
        assert!(!l.requested.contains(&p(9)));
    }
}
