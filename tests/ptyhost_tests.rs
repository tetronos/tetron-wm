use tetron_wm::ptyhost::AppInstance;
use std::time::Duration;

#[test]
fn spawns_and_captures_output() {
    // child prints "READY" then sleeps; we read the parsed grid
    let mut app = AppInstance::spawn("sh", &["-c".into(), "printf READY; sleep 1".into()], 20, 5, None).unwrap();
    // give the reader thread a moment
    std::thread::sleep(Duration::from_millis(300));
    let grid = app.snapshot();
    let row0: String = (0..20).map(|x| grid.get(x, 0).map(|c| c.ch).unwrap_or(' ')).collect();
    assert!(row0.starts_with("READY"), "got: {:?}", row0);
    app.kill();
}

#[test]
fn resize_changes_grid_dims() {
    let mut app = AppInstance::spawn("sh", &["-c".into(), "sleep 1".into()], 20, 5, None).unwrap();
    app.resize(30, 8);
    let grid = app.snapshot();
    assert_eq!(grid.width(), 30);
    assert_eq!(grid.height(), 8);
    app.kill();
}

/// Text after an app's displayed image starts past it, as in a graphics
/// terminal: the emulator never sees the image, so the host moves its cursor
/// to the cell after the image's last column on its last row.
#[test]
fn text_after_displayed_image_lands_past_it() {
    use base64::Engine;
    let raw = vec![255u8; 3 * 3 * 4];
    let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
    let stream = format!("hi\r\n\x1b_Ga=T,f=32,s=3,v=3,c=4,r=3;{b64}\x1b\\AFTER");
    let dir = std::env::temp_dir().join(format!("tetron-wm-img-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("stream");
    std::fs::write(&f, stream).unwrap();
    let mut app = AppInstance::spawn("sh", &["-c".into(), format!("cat {}; sleep 1", f.display())], 20, 8, None).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    let grid = app.snapshot();
    let row = |y: i32| -> String { (0..20).map(|x| grid.get(x, y).map(|c| c.ch).unwrap_or(' ')).collect() };
    assert!(row(3).starts_with("    AFTER"), "row 3: {:?}", row(3));
    assert!(row(1).trim().is_empty(), "image rows stay clear: {:?}", row(1));
    app.kill();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_long_line_is_soft_wrapped_and_a_selection_pastes_it_whole() {
    // 30 characters in a 20-column pane: one line over two rows, then a real
    // second line. Selecting all of it must give the first line back without
    // a line break at the wrap, and keep the real one.
    let line = "abcdefghijklmnopqrst uvwxyzABC";
    let script = format!("printf '%s\\nnext\\n' '{line}'; sleep 1");
    let mut app = AppInstance::spawn("sh", &["-c".into(), script], 20, 5, None).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let grid = app.snapshot();
    assert!(grid.get(19, 0).unwrap().attrs.wrap, "row 0 wraps");
    assert!(!grid.get(19, 1).unwrap().attrs.wrap, "row 1 ends the line");
    let text = tetron_wm::session::extract_text(&grid, (0, 0), (19, 2));
    assert_eq!(text, format!("{line}\nnext"));
    app.kill();
}
