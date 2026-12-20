//! The `AppHost` trait — the stable seam between the frontend (`SessionCore`)
//! and whatever owns the running apps. `LocalAppHost` implements it in-process;
//! Phase 2b adds a `RemoteAppHost` that implements the identical API over a
//! socket. Every method returns owned/copyable data (no lock guards) so it can
//! cross a process boundary unchanged.

use super::AppId;
use crate::buffer::CellBuffer;
use crate::kittygfx::Placement;
use std::path::Path;

pub trait AppHost: Send {
    /// Spawn a child in a PTY and return its handle. Propagates spawn failure.
    fn spawn(
        &mut self,
        cmd: &str,
        args: &[String],
        cwd: Option<&Path>,
        cols: i32,
        rows: i32,
    ) -> std::io::Result<AppId>;

    /// Forward bytes to the app's PTY (no-op if unknown).
    fn input(&mut self, id: AppId, bytes: &[u8]);

    /// Resize the app's PTY/terminal (no-op if unknown).
    fn resize(&mut self, id: AppId, cols: i32, rows: i32);

    /// Scroll the app's scrollback view by `lines` (+ = back into history).
    /// Default no-op for hosts/fakes without scrollback.
    fn scroll(&mut self, id: AppId, lines: i32) { let _ = (id, lines); }

    /// The wire-protocol version of the host actually serving the apps.
    /// In-process hosts (and fakes) are always current; `RemoteAppHost`
    /// reports what the running apphost declared (0 = predates the field).
    fn proto_version(&self) -> u32 { crate::apphost::proto::PROTO_VERSION }

    /// Terminate the child (no-op if unknown).
    fn kill(&mut self, id: AppId);

    /// Whether the child is still running. Unknown ids report `false`.
    fn is_alive(&mut self, id: AppId) -> bool;

    /// Current terminal grid for the app, or `None` if unknown.
    fn snapshot(&self, id: AppId) -> Option<CellBuffer>;

    /// Image placements the app currently declares (cell coords on its grid).
    fn placements(&self, id: AppId) -> Vec<Placement>;

    /// PNG bytes for one of the app's transmitted images, if present.
    fn image_png(&self, id: AppId, image_id: u32) -> Option<Vec<u8>>;

    /// All currently-hosted app handles (order unspecified).
    fn list(&self) -> Vec<AppId>;

    /// Store opaque frontend metadata (window geometry/title/z) for restore.
    fn set_meta(&mut self, id: AppId, meta: Vec<u8>);

    /// The last metadata stored for the app, if any (owned copy).
    fn meta(&self, id: AppId) -> Option<Vec<u8>>;

    /// Drop the host's tracking of the app (does not kill).
    fn remove(&mut self, id: AppId);

    /// Bell rings since the last call (drained; default none for test fakes).
    fn take_bells(&mut self, _id: AppId) -> u32 { 0 }

    /// Notifications the app sent since the last call (drained; default none).
    fn take_notes(&mut self, _id: AppId) -> Vec<crate::notify::Note> { Vec::new() }

    /// The app's latest OSC-52 clipboard store, if any (drained; default none).
    fn take_clipboard(&mut self, _id: AppId) -> Option<String> { None }

    /// OSC 52 clipboard READ queries the app made since the last call (drained;
    /// default none). The frontend answers by writing a reply via `input`.
    fn take_clip_requests(&mut self, _id: AppId) -> Vec<crate::apphost::proto::ClipReq> { Vec::new() }

    /// The child process's OS pid, if known. Default returns `None` (the remote
    /// host doesn't surface this to its in-process callers).
    fn pid(&self, _id: AppId) -> Option<u32> { None }

    /// The wall-clock instant the app was spawned, if known. Default returns
    /// `None` (the remote host doesn't surface this to its in-process callers).
    fn spawn_time(&self, _id: AppId) -> Option<std::time::Instant> { None }

    /// The original `cmd` + `args` used to launch the app, if the host tracks
    /// them. Default returns `None`. `LocalAppHost` returns them for apps it
    /// spawned; `RemoteAppHost` returns them for apps this frontend spawned
    /// (but `None` for apps it learned about via the on-connect Roster).
    fn launch_cmd(&self, _id: AppId) -> Option<(String, Vec<String>)> { None }

    /// The app's current terminal mouse mode (default = no mouse).
    fn mouse_mode(&self, id: AppId) -> crate::mouse::AppMouse { let _ = id; crate::mouse::AppMouse::default() }

    /// The app's text cursor as a visible `(col, row)` in snapshot coordinates,
    /// or `None` when hidden/scrolled away. Default `None` (e.g. remote hosts
    /// that do not yet relay it); the local host overrides it.
    fn cursor(&self, id: AppId) -> Option<(u16, u16)> { let _ = id; None }

    /// Re-apply the desktop theme and terminal color overrides in the host that
    /// renders the apps (running apps repaint on the next frame). Default no-op:
    /// the in-process host shares the daemon's own theme, and a remote host older
    /// than protocol v4 does not understand the request.
    fn set_colors(&mut self, theme: &str, terminal_bg: Option<&str>, terminal_fg: Option<&str>, ansi: Option<&[String]>) {
        let _ = (theme, terminal_bg, terminal_fg, ansi);
    }

    /// The real terminal's cell size in pixels: hosted PTYs report it (and
    /// apps get `SIGWINCH`), image footprints use it. Default no-op.
    fn set_cell_px(&mut self, w: u16, h: u16) {
        let _ = (w, h);
    }

    /// Stop the underlying app host process, if any (default no-op for the
    /// in-process host). The frontend calls this on full shutdown.
    fn shutdown_host(&mut self) {}

    /// Test hook: inject a placement + image into the app's graphics state.
    /// Default no-op; `LocalAppHost` overrides it. Used only by integration tests.
    #[doc(hidden)]
    fn inject_test_image(&self, _id: AppId, _png: &[u8]) {}
}
