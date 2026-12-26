use tetron_wm::wm::WindowManager;
use tetron_wm::window::WindowState;
use tetron_wm::geometry::{Rect, Point, SnapZone};

fn wm() -> WindowManager { WindowManager::new(Rect::new(0, 1, 80, 22)) } // work area

#[test]
fn add_window_focuses_it_and_assigns_top_z() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(2, 2, 20, 8));
    let b = m.add_window("b".into(), Rect::new(5, 5, 20, 8));
    assert_eq!(m.focused(), Some(b));
    assert!(m.get(b).unwrap().z > m.get(a).unwrap().z);
}

#[test]
fn raise_brings_to_front_and_focuses() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(2, 2, 20, 8));
    let _b = m.add_window("b".into(), Rect::new(5, 5, 20, 8));
    m.raise(a);
    assert_eq!(m.focused(), Some(a));
    assert_eq!(m.topmost_at(Point::new(6, 6)), Some(a)); // a now covers overlap
}

#[test]
fn topmost_at_returns_highest_z_window_under_point() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(0, 1, 20, 8));
    assert_eq!(m.topmost_at(Point::new(1, 2)), Some(a));
    assert_eq!(m.topmost_at(Point::new(79, 20)), None);
}

#[test]
fn move_by_translates_rect() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(2, 2, 20, 8));
    m.move_by(a, 3, 1);
    assert_eq!(m.get(a).unwrap().rect, Rect::new(5, 3, 20, 8));
}

#[test]
fn move_to_sets_position_and_floats() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(2, 2, 20, 8));
    m.snap(a, SnapZone::Left); // put it in a snapped state first
    m.move_to(a, 5, 9);
    let w = m.get(a).unwrap();
    assert_eq!(w.rect.x, 5);
    assert_eq!(w.rect.y, 9);
    assert_eq!(w.state, WindowState::Floating);
}

#[test]
fn snap_left_sets_state_and_left_half_and_saves_restore() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(10, 5, 20, 8));
    m.snap(a, SnapZone::Left);
    let w = m.get(a).unwrap();
    assert_eq!(w.state, WindowState::SnappedLeft);
    assert_eq!(w.rect, Rect::new(0, 1, 40, 22));
    assert_eq!(w.restore_rect, Rect::new(10, 5, 20, 8));
}

#[test]
fn resize_to_enforces_minimum() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(2, 2, 20, 8));
    m.resize_to(a, 1, 1); // below min
    let w = m.get(a).unwrap();
    assert!(w.rect.w >= 8 && w.rect.h >= 3);
}

#[test]
fn close_removes_and_refocuses_next_top() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(2, 2, 20, 8));
    let b = m.add_window("b".into(), Rect::new(5, 5, 20, 8));
    m.close(b);
    assert!(m.get(b).is_none());
    assert_eq!(m.focused(), Some(a));
}

// ── Task 9: render_window ─────────────────────────────────────────────────────

use tetron_wm::wm::render_window;
use tetron_wm::buffer::CellBuffer;

#[test]
fn render_window_draws_title_and_content() {
    let mut m = wm();
    // 24 wide: enough room for the "btop" title plus the right-side controls.
    let id = m.add_window("btop".into(), Rect::new(0, 1, 24, 5));
    let mut content = CellBuffer::new(10, 3);
    content.write_str(0, 0, "hello", tetron_wm::cell::Rgba::rgb(255, 255, 255), tetron_wm::cell::Rgba::TRANSPARENT);
    let layers = render_window(m.get(id).unwrap(), &content, true, true);
    // shadow layer + window layer
    assert!(!layers.is_empty());
    let win_layer = layers.last().unwrap();
    let titlerow: String = (0..12).map(|x| win_layer.buf.get(x, 0).unwrap().ch).collect();
    assert!(titlerow.contains("btop"));
    // content 'h' should appear at inner (0,1): no left border
    assert_eq!(win_layer.buf.get(0, 1).unwrap().ch, 'h');
    // The right edge is the border; its bottom cell is the resize grip.
    let grip = tetron_wm::glyphs::ch(tetron_wm::glyphs::Glyph::ResizeGrip);
    assert_eq!(win_layer.buf.get(23, 2).unwrap().ch, '│');
    assert_eq!(win_layer.buf.get(23, 4).unwrap().ch, grip);
    assert!(grip == '┘' || grip == '◢', "{grip}");
}

#[test]
fn maximize_toggle_fills_work_area_and_restores() {
    let mut m = wm(); // work area Rect::new(0,1,80,22)
    let a = m.add_window("a".into(), Rect::new(10,5,20,8));
    m.maximize_toggle(a);
    assert_eq!(m.get(a).unwrap().rect, Rect::new(0,1,80,22));
    assert_eq!(m.get(a).unwrap().state, WindowState::Maximized);
    m.maximize_toggle(a);
    assert_eq!(m.get(a).unwrap().rect, Rect::new(10,5,20,8));
    assert_eq!(m.get(a).unwrap().state, WindowState::Floating);
}

#[test]
fn minimize_hides_and_moves_focus_then_unminimize_restores() {
    let mut m = wm();
    let a = m.add_window("a".into(), Rect::new(2,2,20,8));
    let b = m.add_window("b".into(), Rect::new(5,5,20,8));
    m.minimize(b);
    assert!(m.get(b).unwrap().minimized);
    assert_eq!(m.focused(), Some(a)); // focus moved off the minimized window
    m.unminimize(b);
    assert!(!m.get(b).unwrap().minimized);
    assert_eq!(m.focused(), Some(b)); // restored + raised
}

use tetron_wm::geometry::Grid;

#[test]
fn send_to_cell_places_window_in_grid() {
    let work = Rect::new(0, 1, 12, 6);
    let mut m = WindowManager::new(work);
    let a = m.add_window("a".into(), Rect::new(0, 1, 3, 3));
    m.send_to_cell(a, Grid { rows: 2, cols: 3 }, 1, 2, 0);
    let w = m.get(a).unwrap();
    assert_eq!(w.rect, Rect::new(8, 4, 4, 3));
    assert_eq!(w.state, WindowState::Tiled { row: 1, col: 2 });
}

#[test]
fn tile_all_assigns_cells_in_z_order() {
    let work = Rect::new(0, 1, 12, 6);
    let mut m = WindowManager::new(work);
    let a = m.add_window("a".into(), Rect::new(0, 1, 3, 3));
    let b = m.add_window("b".into(), Rect::new(0, 1, 3, 3));
    m.tile_all(Grid { rows: 1, cols: 2 }, 0);
    assert_eq!(m.get(a).unwrap().rect, Rect::new(0, 1, 6, 6));
    assert_eq!(m.get(b).unwrap().rect, Rect::new(6, 1, 6, 6));
}

#[test]
fn swap_cells_exchanges_two_windows() {
    let work = Rect::new(0, 1, 12, 6);
    let mut m = WindowManager::new(work);
    let a = m.add_window("a".into(), Rect::new(0, 1, 3, 3));
    let b = m.add_window("b".into(), Rect::new(0, 1, 3, 3));
    m.tile_all(Grid { rows: 1, cols: 2 }, 0);
    let (ra, rb) = (m.get(a).unwrap().rect, m.get(b).unwrap().rect);
    m.swap_cells(a, b);
    assert_eq!(m.get(a).unwrap().rect, rb);
    assert_eq!(m.get(b).unwrap().rect, ra);
}

/// WMSHARE-007: a smaller terminal and back. Placed windows are laid out again, floating ones
/// return unless the user moved them.
#[test]
fn refit_lays_windows_out_and_puts_them_back() {
    use tetron_wm::geometry::Grid;
    use tetron_wm::wm::Parked;
    let (big, small) = (Rect::new(0, 1, 120, 39), Rect::new(0, 1, 60, 19));
    let grid = Grid { rows: 2, cols: 2 };
    let mut wm = WindowManager::new(big);
    let mut parked = Parked::new();
    let far = wm.add_window("far".into(), Rect::new(80, 25, 30, 10));
    let huge = wm.add_window("huge".into(), Rect::new(5, 3, 100, 35));
    let fits = wm.add_window("fits".into(), Rect::new(2, 2, 20, 8));
    let edge = wm.add_window("edge".into(), Rect::new(-10, 5, 30, 10)); // hangs over on purpose
    let moved = wm.add_window("moved".into(), Rect::new(90, 5, 20, 10));
    let max = wm.add_window("max".into(), Rect::new(10, 5, 30, 10));
    wm.maximize_toggle(max);
    let left = wm.add_window("left".into(), Rect::new(10, 5, 30, 10));
    wm.snap(left, SnapZone::Left);
    let tiled = wm.add_window("tiled".into(), Rect::new(10, 5, 30, 10));
    wm.send_to_cell(tiled, grid, 1, 1, 0);
    let before: Vec<Rect> = wm.z_ordered().iter().map(|w| w.rect).collect();
    let rect = |wm: &WindowManager, id| wm.get(id).unwrap().rect;

    wm.set_work_area(small);
    wm.refit(big, grid, 0, &mut parked);
    assert_eq!(rect(&wm, far), Rect::new(30, 10, 30, 10));
    assert_eq!(rect(&wm, huge), small);
    assert_eq!(rect(&wm, fits), Rect::new(2, 2, 20, 8));
    assert_eq!(rect(&wm, edge), Rect::new(0, 5, 30, 10));
    assert_eq!(rect(&wm, max), small);
    assert_eq!(rect(&wm, left), tetron_wm::geometry::snapped_rect(SnapZone::Left, small));
    assert_eq!(rect(&wm, tiled), grid.cell_rect(small, 1, 1, 0));

    // A size between the two still does not put them back, and forgets nothing.
    let middle = Rect::new(0, 1, 100, 39);
    wm.set_work_area(middle);
    wm.refit(small, grid, 0, &mut parked);
    assert_eq!(rect(&wm, far), Rect::new(70, 25, 30, 10));

    wm.move_to(moved, 3, 3);
    wm.set_work_area(big);
    wm.refit(middle, grid, 0, &mut parked);
    assert_eq!(rect(&wm, moved), Rect::new(3, 3, 20, 10), "the user moved it");
    for (w, old) in wm.z_ordered().iter().zip(before).filter(|(w, _)| w.id != moved) {
        assert_eq!(w.rect, old, "{}", w.title);
    }
    assert!(parked.is_empty());
}
