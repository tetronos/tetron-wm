use crate::apphost::AppHost;
use crate::buffer::CellBuffer;
use crate::kittygfx::Placement;
use crate::ptyhost::AppInstance;
use std::collections::HashMap;
use std::path::Path;

/// Opaque handle to a hosted application. Stable for the app's lifetime; the
/// frontend stores it in `WinContent::App` and uses it for every host call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppId(pub u64);

/// Owns the live [`AppInstance`] map plus an opaque per-app metadata blob.
///
/// The metadata is never interpreted here — it is window state the frontend
/// stashes so a future restarted frontend can rebuild its windows (Phase 3).
pub struct LocalAppHost {
    apps: HashMap<AppId, AppInstance>,
    meta: HashMap<AppId, Vec<u8>>,
    /// Original `cmd` + `args` for each hosted app, so the activity monitor
    /// (`tetron-wm ps`, the in-app panel) can display what was actually launched
    /// even after the `AppInstance`'s internal state changes.
    cmds: HashMap<AppId, (String, Vec<String>)>,
    next: u64,
}

impl LocalAppHost {
    pub fn new() -> Self {
        LocalAppHost { apps: HashMap::new(), meta: HashMap::new(), cmds: HashMap::new(), next: 1 }
    }

    /// The original `cmd` + `args` used to spawn the app, if known.
    pub fn launch_cmd(&self, id: AppId) -> Option<(&str, &[String])> {
        self.cmds.get(&id).map(|(c, a)| (c.as_str(), a.as_slice()))
    }

    /// The requested terminal size for the app, if it has a snapshot.
    pub fn dims(&self, id: AppId) -> Option<(i32, i32)> {
        self.apps.get(&id).map(|a| (a.snapshot().width(), a.snapshot().height()))
    }

    /// Whether the app may have changed since the last call (cleared); true for
    /// an unknown id so the caller notices it is gone.
    pub fn take_dirty(&self, id: AppId) -> bool {
        self.apps.get(&id).map(|a| a.take_dirty()).unwrap_or(true)
    }

    /// Scrollback lines held by an app now (0 for an unknown id).
    pub fn history_lines(&self, id: AppId) -> usize {
        self.apps.get(&id).map(|a| a.history_lines()).unwrap_or(0)
    }

    /// Apply the scrollback budget: when all windows together hold more than `budget_bytes` of
    /// history, trim the least recently active windows (oldest lines first, never below
    /// [`crate::scrollback::FLOOR_LINES`]). Returns the number of lines dropped.
    pub fn enforce_scrollback_budget(&self, budget_bytes: usize) -> usize {
        let wins: Vec<crate::scrollback::Win> = self
            .apps
            .iter()
            .map(|(id, a)| crate::scrollback::Win {
                id: id.0,
                hist: a.history_lines(),
                cols: a.columns(),
                last_active_ms: a.last_output_ms(),
            })
            .collect();
        let mut dropped = 0;
        for (id, keep) in crate::scrollback::plan(&wins, budget_bytes, crate::scrollback::FLOOR_LINES) {
            if let (Some(app), Some(w)) = (self.apps.get(&AppId(id)), wins.iter().find(|w| w.id == id)) {
                dropped += w.hist.saturating_sub(keep);
                app.set_history_limit(keep);
            }
        }
        if dropped > 0 {
            // The dropped rows are freed in the middle of the heap, where glibc keeps them mapped:
            // hand the pages back, or the budget would only shrink the count, not the memory.
            crate::memtrim::trim();
        }
        dropped
    }

    /// Mark every app changed (a theme change recolours all snapshots).
    pub fn mark_all_dirty(&self) {
        self.apps.values().for_each(|a| a.mark_dirty());
    }
}

impl Default for LocalAppHost {
    fn default() -> Self {
        Self::new()
    }
}

impl AppHost for LocalAppHost {
    fn set_cell_px(&mut self, w: u16, h: u16) {
        if crate::kittygfx::set_cell(w as u32, h as u32) {
            crate::dbg_log(&format!("apphost: cell size {w}x{h} px"));
            for app in self.apps.values_mut() {
                app.refresh_pixels();
            }
        }
    }

    fn spawn(
        &mut self,
        cmd: &str,
        args: &[String],
        cwd: Option<&Path>,
        cols: i32,
        rows: i32,
    ) -> std::io::Result<AppId> {
        // AppInstance::spawn signature: (cmd, args, cols, rows, cwd)
        let app = AppInstance::spawn(cmd, args, cols, rows, cwd)?;
        let id = AppId(self.next);
        self.next += 1;
        self.apps.insert(id, app);
        self.cmds.insert(id, (cmd.to_string(), args.to_vec()));
        Ok(id)
    }

    fn input(&mut self, id: AppId, bytes: &[u8]) {
        if let Some(app) = self.apps.get_mut(&id) {
            app.write_input(bytes);
        }
    }

    fn resize(&mut self, id: AppId, cols: i32, rows: i32) {
        if let Some(app) = self.apps.get_mut(&id) {
            app.resize(cols, rows);
        }
    }

    fn scroll(&mut self, id: AppId, lines: i32) {
        if let Some(app) = self.apps.get_mut(&id) {
            app.scroll(lines);
        }
    }

    fn kill(&mut self, id: AppId) {
        if let Some(app) = self.apps.get_mut(&id) {
            app.kill();
        }
    }

    fn is_alive(&mut self, id: AppId) -> bool {
        self.apps.get_mut(&id).map(|a| a.is_alive()).unwrap_or(false)
    }

    fn take_bells(&mut self, id: AppId) -> u32 {
        self.apps.get(&id).map(|a| a.take_bells()).unwrap_or(0)
    }

    fn take_notes(&mut self, id: AppId) -> Vec<crate::notify::Note> {
        self.apps.get(&id).map(|a| a.take_notes()).unwrap_or_default()
    }

    fn take_clipboard(&mut self, id: AppId) -> Option<String> {
        self.apps.get(&id).and_then(|a| a.take_clipboard())
    }

    fn take_clip_requests(&mut self, id: AppId) -> Vec<crate::apphost::proto::ClipReq> {
        self.apps.get(&id).map(|a| a.take_clip_requests()).unwrap_or_default()
    }

    fn snapshot(&self, id: AppId) -> Option<CellBuffer> {
        self.apps.get(&id).map(|a| a.snapshot())
    }

    fn placements(&self, id: AppId) -> Vec<Placement> {
        self.apps
            .get(&id)
            .map(|a| a.placements())
            .unwrap_or_default()
    }

    fn image_png(&self, id: AppId, image_id: u32) -> Option<Vec<u8>> {
        self.apps.get(&id).and_then(|a| a.graphics().png(image_id).map(|b| b.to_vec()))
    }

    fn list(&self) -> Vec<AppId> {
        self.apps.keys().copied().collect()
    }

    fn set_meta(&mut self, id: AppId, meta: Vec<u8>) {
        self.meta.insert(id, meta);
    }

    fn meta(&self, id: AppId) -> Option<Vec<u8>> {
        self.meta.get(&id).cloned()
    }

    fn remove(&mut self, id: AppId) {
        self.apps.remove(&id);
        self.meta.remove(&id);
        self.cmds.remove(&id);
    }

    fn pid(&self, id: AppId) -> Option<u32> {
        self.apps.get(&id).and_then(|a| a.process_id())
    }

    fn spawn_time(&self, id: AppId) -> Option<std::time::Instant> {
        self.apps.get(&id).map(|a| a.spawned_at())
    }

    fn launch_cmd(&self, id: AppId) -> Option<(String, Vec<String>)> {
        self.launch_cmd(id).map(|(c, a)| (c.to_string(), a.to_vec()))
    }

    fn mouse_mode(&self, id: AppId) -> crate::mouse::AppMouse {
        self.apps.get(&id).map(|a| a.mouse_mode()).unwrap_or_default()
    }

    fn cursor(&self, id: AppId) -> Option<(u16, u16)> {
        self.apps.get(&id).and_then(|a| a.cursor())
    }

    fn inject_test_image(&self, id: AppId, png: &[u8]) {
        if let Some(app) = self.apps.get(&id) {
            let mut g = app.graphics();
            g.insert_image_for_test(1, png.to_vec());
            g.push_placement_for_test(Placement {
                image_id: 1,
                col: 0,
                row: 0,
                cols: 2,
                rows: 1,
                ..Default::default()
            });
            drop(g);
            app.mark_dirty();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apphost::AppHost;

    #[test]
    fn spawn_then_list_then_remove() {
        let mut host = LocalAppHost::new();
        let id = host
            .spawn("true", &[], None, 80, 24)
            .expect("spawn true");
        assert_eq!(host.list(), vec![id]);
        host.remove(id);
        assert!(host.list().is_empty());
    }

    #[test]
    fn ids_are_unique_and_increasing() {
        let mut host = LocalAppHost::new();
        let a = host.spawn("true", &[], None, 80, 24).unwrap();
        let b = host.spawn("true", &[], None, 80, 24).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn snapshot_unknown_is_none() {
        let host = LocalAppHost::new();
        assert!(host.snapshot(AppId(999)).is_none());
    }

    #[test]
    fn is_alive_tracks_child_exit() {
        let mut host = LocalAppHost::new();
        let id = host.spawn("true", &[], None, 80, 24).unwrap();
        let mut alive_after = true;
        for _ in 0..50 {
            if !host.is_alive(id) {
                alive_after = false;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!alive_after, "child `true` should be reaped as not-alive");
    }

    #[test]
    fn snapshot_after_spawn_has_requested_dimensions() {
        let mut host = LocalAppHost::new();
        let id = host.spawn("cat", &[], None, 80, 24).unwrap();
        let snap = host.snapshot(id).expect("snapshot");
        assert_eq!(snap.width(), 80);
        assert_eq!(snap.height(), 24);
        host.kill(id);
    }

    #[test]
    fn meta_round_trips() {
        let mut host = LocalAppHost::new();
        let id = host.spawn("true", &[], None, 80, 24).unwrap();
        assert!(host.meta(id).is_none());
        host.set_meta(id, vec![1, 2, 3]);
        assert_eq!(host.meta(id), Some(vec![1, 2, 3]));
        host.set_meta(id, vec![9]);
        assert_eq!(host.meta(id), Some(vec![9]));
    }

    #[test]
    fn remove_clears_meta() {
        let mut host = LocalAppHost::new();
        let id = host.spawn("true", &[], None, 80, 24).unwrap();
        host.set_meta(id, vec![1]);
        host.remove(id);
        assert!(host.meta(id).is_none());
    }
}
