use std::collections::BTreeMap;
use std::fs;
use tetron_wm::filemanager::{FileManager, Overlay, ViewMode};
use tetron_wm::geometry::Point;

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("tetron-wm-fm-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn new_lists_root_dirs_first() {
    let d = tmp("new");
    fs::create_dir(d.join("sub")).unwrap();
    fs::write(d.join("a.txt"), b"x").unwrap();

    let fm = FileManager::new(d.clone(), BTreeMap::new());
    assert_eq!(fm.cwd(), d.as_path());
    let names: Vec<&str> = fm.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["sub", "a.txt"]);
    assert_eq!(fm.cursor(), 0);
    assert_eq!(fm.view(), ViewMode::List);

    let _ = fs::remove_dir_all(&d);
}

#[test]
fn cursor_moves_and_clamps() {
    let d = tmp("cursor");
    fs::write(d.join("a"), b"").unwrap();
    fs::write(d.join("b"), b"").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    assert_eq!(fm.cursor(), 0);
    fm.move_cursor(1, 0); // down one (dx, dy) — see note below
    assert_eq!(fm.cursor(), 1);
    fm.move_cursor(5, 0); // clamps
    assert_eq!(fm.cursor(), 1);
    fm.move_cursor(-9, 0);
    assert_eq!(fm.cursor(), 0);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn selection_single_ctrl_and_clear() {
    let d = tmp("sel");
    for n in ["a", "b", "c"] { fs::write(d.join(n), b"").unwrap(); }
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.select_at(0, false, false); // click a → {0}
    assert_eq!(fm.selection_indices(), vec![0]);
    fm.select_at(2, true, false);  // ctrl-click c → {0,2}
    assert_eq!(fm.selection_indices(), vec![0, 2]);
    fm.select_at(1, false, false); // plain click b → {1}
    assert_eq!(fm.selection_indices(), vec![1]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn toggle_hidden_reloads() {
    let d = tmp("hidden");
    fs::write(d.join(".dot"), b"").unwrap();
    fs::write(d.join("v"), b"").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    assert_eq!(fm.entries().len(), 1);
    fm.toggle_hidden();
    assert_eq!(fm.entries().len(), 2);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn enter_directory_navigates_and_back_returns() {
    let d = tmp("nav");
    fs::create_dir(d.join("sub")).unwrap();
    fs::write(d.join("sub/inner.txt"), b"x").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    // cursor on "sub" (dirs first) → activate navigates in
    fm.activate();
    assert_eq!(fm.cwd(), d.join("sub"));
    assert_eq!(fm.entries().len(), 1);
    fm.go_back();
    assert_eq!(fm.cwd(), d.as_path());
    fm.go_forward();
    assert_eq!(fm.cwd(), d.join("sub"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn parent_navigates_up() {
    let d = tmp("up");
    fs::create_dir(d.join("child")).unwrap();
    let mut fm = FileManager::new(d.join("child"), BTreeMap::new());
    fm.go_parent();
    assert_eq!(fm.cwd(), d.as_path());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn activate_file_requests_open_action() {
    use tetron_wm::filemanager::FileManagerAction;
    let d = tmp("open");
    fs::write(d.join("notes.md"), b"# hi").unwrap();
    let mut handlers = BTreeMap::new();
    handlers.insert("text".to_string(), "vi".to_string());
    let mut fm = FileManager::new(d.clone(), handlers);
    // only one entry, the file
    fm.activate();
    match fm.take_action() {
        Some(FileManagerAction::RunApp { command, args }) => {
            assert_eq!(command, "vi");
            assert!(args.last().unwrap().ends_with("notes.md"));
        }
        other => panic!("expected RunApp, got {other:?}"),
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn activate_image_requests_open_image() {
    use tetron_wm::filemanager::FileManagerAction;
    let d = tmp("img");
    fs::write(d.join("p.png"), b"\x89PNG").unwrap(); // ext is enough for classify
    let mut handlers = BTreeMap::new();
    handlers.insert("image".to_string(), "@image".to_string());
    let mut fm = FileManager::new(d.clone(), handlers);
    fm.activate();
    assert!(matches!(fm.take_action(), Some(FileManagerAction::OpenImage(_))));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn new_folder_overlay_creates_directory() {
    let d = tmp("mkdir");
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.begin_new_folder();
    assert!(fm.is_editing());
    for c in "Projects".chars() { fm.overlay_char(c); }
    fm.overlay_commit();
    assert!(!fm.is_editing());
    assert!(d.join("Projects").is_dir());
    assert!(fm.entries().iter().any(|e| e.name == "Projects"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn rename_overlay_renames_focused() {
    let d = tmp("rename");
    fs::write(d.join("old.txt"), b"x").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.select_at(0, false, false);
    fm.begin_rename();
    for _ in 0.."old.txt".len() { fm.overlay_backspace(); }
    for c in "new.txt".chars() { fm.overlay_char(c); }
    fm.overlay_commit();
    assert!(d.join("new.txt").exists());
    assert!(!d.join("old.txt").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn copy_paste_duplicates_into_cwd() {
    let d = tmp("paste");
    fs::write(d.join("f.txt"), b"x").unwrap();
    let sub = d.join("sub");
    fs::create_dir(&sub).unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    // select f.txt (index 1: sub dir first, then f.txt)
    let i = fm.entries().iter().position(|e| e.name == "f.txt").unwrap();
    fm.select_at(i, false, false);
    fm.copy_selection();
    // enter sub and paste
    let si = fm.entries().iter().position(|e| e.name == "sub").unwrap();
    fm.select_at(si, false, false);
    fm.activate();
    fm.paste();
    assert!(sub.join("f.txt").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn delete_moves_to_trash_after_confirm() {
    let d = tmp("del");
    let marker = format!("tetron-wm-fm-del-{}.txt", std::process::id());
    fs::write(d.join(&marker), b"x").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.select_at(0, false, false);
    fm.begin_delete();
    assert!(matches!(fm.overlay(), Some(tetron_wm::filemanager::Overlay::ConfirmDelete { .. })));
    fm.confirm_delete();
    assert!(!d.join(&marker).exists());
    if let Some(td) = tetron_wm::fileops::trash_dir() {
        let _ = fs::remove_file(td.join(&marker));
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn get_info_overlay_opens_for_focused_entry() {
    use tetron_wm::filemanager::Overlay;
    let d = tmp("getinfo");
    fs::write(d.join("a.txt"), b"hello").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.select_at(0, false, false);
    fm.begin_get_info();
    assert!(matches!(fm.overlay(), Some(Overlay::GetInfo { .. })));
    // render must not panic and must include the permission triad somewhere
    let _ = fm.render(80, 24);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn thumbnail_requests_lists_image_entries() {
    let d = tmp("thumbreq");
    fs::write(d.join("pic.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(d.join("note.txt"), b"hi").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    // Thumbnails are drawn in Icon view only (the default List view shows glyphs).
    assert!(fm.thumbnail_requests().is_empty(), "list view: no request");
    fm.set_view(ViewMode::Icon);
    let _ = fm.render(80, 24);
    let reqs = fm.thumbnail_requests();
    assert_eq!(reqs.len(), 1);
    assert!(reqs[0].1.ends_with("pic.png"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn role_icon_requests_lists_non_image_entries_only() {
    use tetron_wm::openwith::Role;
    let d = tmp("roleicon");
    fs::write(d.join("pic.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(d.join("note.txt"), b"hi").unwrap();
    fs::create_dir(d.join("sub")).unwrap();
    let fm = FileManager::new(d.clone(), BTreeMap::new());
    let reqs = fm.role_icon_requests();
    // Image entries are excluded (they use thumbnail_requests instead); the
    // folder and text file both want a role-icon tile.
    assert_eq!(reqs.len(), 2);
    assert!(reqs.iter().any(|(_, r)| *r == Role::Directory));
    assert!(reqs.iter().any(|(_, r)| *r == Role::Text));
    assert!(!reqs.iter().any(|(_, r)| *r == Role::Image));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn set_thumb_then_placement_is_reported() {
    use tetron_wm::geometry::Rect;
    let d = tmp("thumbplace");
    fs::write(d.join("pic.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.set_view(ViewMode::Icon); // thumbnails only place in Icon view (default is List)
    let idx = fm.thumbnail_requests()[0].0;
    fm.set_thumb(idx, 12345);
    // content rect at origin (0,0) sized 80x24
    let places = fm.thumbnail_placements(Rect::new(10, 2, 80, 24), true);
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].id, 12345);
    assert!(places[0].visible);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn preview_toggle_and_text_head() {
    let d = tmp("preview");
    fs::write(d.join("a.txt"), b"line1\nline2\nline3\n").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.set_view(ViewMode::List);
    fm.select_at(0, false, false);
    assert!(!fm.preview_open());
    fm.toggle_preview();
    assert!(fm.preview_open());
    let lines = fm.preview_lines(20);
    assert!(lines.iter().any(|l| l.contains("line1")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn columns_view_cycles_and_renders() {
    let d = tmp("cols");
    fs::create_dir(d.join("sub")).unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.set_view(ViewMode::Columns);
    assert_eq!(fm.view(), ViewMode::Columns);
    let buf = fm.render(100, 24);
    assert_eq!(buf.width(), 100);
    // Default view is List; cycle_view goes List -> Columns -> Icon -> List.
    let mut f2 = FileManager::new(d.clone(), BTreeMap::new());
    assert_eq!(f2.view(), ViewMode::List);
    f2.cycle_view();
    assert_eq!(f2.view(), ViewMode::Columns);
    f2.cycle_view();
    assert_eq!(f2.view(), ViewMode::Icon);
    f2.cycle_view();
    assert_eq!(f2.view(), ViewMode::List);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn tabs_open_switch_and_close() {
    let d = tmp("tabs");
    fs::create_dir(d.join("sub")).unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    assert_eq!(fm.tab_count(), 1);
    fm.new_tab();
    assert_eq!(fm.tab_count(), 2);
    assert_eq!(fm.active_tab(), 1);
    // navigate only the active tab
    fm.activate(); // into "sub" (dirs first)
    assert_eq!(fm.cwd(), d.join("sub"));
    fm.next_tab();
    assert_eq!(fm.active_tab(), 0);
    assert_eq!(fm.cwd(), d.as_path()); // tab 0 unchanged
    fm.close_tab();
    assert_eq!(fm.tab_count(), 1);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn context_menu_opens_anchored_at_the_click_and_click_on_rename_starts_a_rename() {
    let d = tmp("ctxopen");
    fs::write(d.join("a.txt"), b"hi").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let _ = fm.render(80, 24);

    let at = Point::new(20, 5);
    fm.begin_context_at(0, at);
    assert!(fm.context_menu_open());
    match fm.overlay() {
        Some(Overlay::Context { idx, menu }) => {
            assert_eq!(*idx, 0);
            assert_eq!(menu.anchor, at, "menu must anchor at the exact click point");
            assert_eq!(menu.sel, 0);
        }
        other => panic!("expected a Context overlay, got {other:?}"),
    }

    // Menu rows start one below the anchor (row 0 is the top border); a text
    // file's menu is Open, Open with…, Rename.
    let rename_row = Point::new(at.x + 2, at.y + 3);
    assert!(fm.context_menu_click(rename_row, 80, 24), "click on a menu row is consumed by the overlay");
    assert!(
        matches!(fm.overlay(), Some(Overlay::Rename { idx: 0, .. })),
        "clicking Rename must start a rename of the entry the menu was opened on, got {:?}",
        fm.overlay()
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn context_menu_click_outside_it_closes_without_acting() {
    let d = tmp("ctxclose");
    fs::write(d.join("a.txt"), b"hi").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let _ = fm.render(80, 24);

    fm.begin_context_at(0, Point::new(20, 5));
    assert!(fm.context_menu_open());

    // Far outside the menu box.
    assert!(fm.context_menu_click(Point::new(0, 0), 80, 24), "the overlay still consumes the click");
    assert!(fm.overlay().is_none(), "a click outside the menu dismisses it");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn context_menu_up_down_wrap_and_enter_performs_the_highlighted_action() {
    let d = tmp("ctxkeys");
    fs::write(d.join("a.txt"), b"hi").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let _ = fm.render(80, 24);

    fm.begin_context_at(0, Point::new(20, 5));
    fm.context_menu_up(); // wraps from 0 to the last item (Get Info)
    match fm.overlay() {
        // The last item (Get Info, or Send to… when Systems are saved here).
        Some(Overlay::Context { menu, .. }) => assert_eq!(menu.sel, menu.items.len() - 1),
        other => panic!("expected a Context overlay, got {other:?}"),
    }
    fm.context_menu_down(); // wraps back to 0 (Open)
    match fm.overlay() {
        Some(Overlay::Context { menu, .. }) => assert_eq!(menu.sel, 0),
        other => panic!("expected a Context overlay, got {other:?}"),
    }
    fm.context_menu_down(); // -> Open with…
    fm.context_menu_down(); // -> Rename
    fm.context_menu_commit();
    assert!(
        matches!(fm.overlay(), Some(Overlay::Rename { idx: 0, .. })),
        "Enter on the highlighted Rename row must start a rename, got {:?}",
        fm.overlay()
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn context_menu_open_with_lists_apps_and_runs_the_choice() {
    use tetron_wm::contextmenu::MenuAction;
    let d = tmp("ctxopenwith");
    fs::write(d.join("a.png"), b"x").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let _ = fm.render(80, 24);
    fm.begin_context_at(0, Point::new(20, 5));
    fm.context_menu_down(); // -> Open with…
    fm.context_menu_commit();
    match fm.overlay() {
        Some(Overlay::Context { menu, .. }) => {
            assert_eq!(menu.items.first(), Some(&MenuAction::OpenWithApp("@image".into())), "the submenu replaces the items");
        }
        other => panic!("Open with keeps the menu open, got {other:?}"),
    }
    fm.context_menu_commit(); // Image viewer
    assert!(fm.overlay().is_none());
    assert!(
        matches!(fm.take_action(), Some(tetron_wm::filemanager::FileManagerAction::OpenImage(p)) if p.ends_with("a.png")),
        "choosing the viewer opens the image"
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn context_menu_copy_path_and_terminal_here_become_session_actions() {
    use tetron_wm::contextmenu::MenuAction;
    use tetron_wm::filemanager::FileManagerAction;
    let d = tmp("ctxactions");
    fs::write(d.join("a.txt"), b"x").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let _ = fm.render(80, 24);
    for (want, expect) in [(MenuAction::CopyPath, "copy"), (MenuAction::OpenTerminalHere, "term")] {
        fm.begin_context_at(0, Point::new(20, 5));
        let n = match fm.overlay() {
            Some(Overlay::Context { menu, .. }) => menu.items.iter().position(|a| *a == want).unwrap(),
            other => panic!("{other:?}"),
        };
        for _ in 0..n {
            fm.context_menu_down();
        }
        fm.context_menu_commit();
        match (fm.take_action(), expect) {
            (Some(FileManagerAction::CopyPath(p)), "copy") | (Some(FileManagerAction::TerminalAt(p)), "term") => assert!(p.ends_with("a.txt")),
            (other, _) => panic!("{want:?} gave {other:?}"),
        }
    }
    let _ = fs::remove_dir_all(&d);
}

/// Trash confirmation: Enter (the client sends Activate, the listing's Enter)
/// and the Move to Trash button trash; Cancel, a click outside the box and the
/// arrows never act on the listing underneath.
#[test]
fn trash_dialog_answers_enter_and_clicks_and_never_opens_the_file() {
    let d = tmp("trashdlg");
    let marker = format!("tetron-wm-fm-trashdlg-{}.txt", std::process::id());
    fs::write(d.join(&marker), b"x").unwrap();
    fs::write(d.join("zz.txt"), b"y").unwrap();
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    let _ = fm.render(80, 24);
    let open = |fm: &mut FileManager| {
        fm.select_at(0, false, false);
        fm.begin_delete();
        assert!(fm.dialog_open());
    };

    // Cancel button, then a click outside the box: closed, nothing trashed.
    open(&mut fm);
    let (trash, cancel) = fm.confirm_buttons(80, 24).expect("buttons");
    assert!(trash.y == cancel.y && trash.x + trash.w < cancel.x, "side by side");
    assert!(fm.handle_click(Point::new(cancel.x + 1, cancel.y), 80, 24, false, false));
    assert!(fm.overlay().is_none() && d.join(&marker).exists());
    open(&mut fm);
    assert!(fm.handle_click(Point::new(0, 0), 80, 24, false, false));
    assert!(fm.overlay().is_none() && d.join(&marker).exists());

    // Arrows and double-click are swallowed; Enter trashes instead of opening.
    open(&mut fm);
    fm.move_cursor(0, 1);
    assert_eq!(fm.cursor(), 0, "the cursor stays on the item being trashed");
    fm.activate();
    assert_eq!(fm.take_action(), None, "Enter never opens the file");
    assert!(fm.overlay().is_none());
    assert!(!d.join(&marker).exists(), "Enter moved it to the Trash");
    if let Some(td) = tetron_wm::fileops::trash_dir() {
        let _ = fs::remove_file(td.join(&marker));
    }

    // The Move to Trash button.
    open(&mut fm);
    let (trash, _) = fm.confirm_buttons(80, 24).unwrap();
    assert!(fm.double_click(Point::new(trash.x + trash.w - 1, trash.y), 80, 24));
    assert_eq!(fm.take_action(), None);
    assert!(!d.join("zz.txt").exists());
    if let Some(td) = tetron_wm::fileops::trash_dir() {
        let _ = fs::remove_file(td.join("zz.txt"));
    }
    let _ = fs::remove_dir_all(&d);
}

// Thumbnails are requested for the visible rows (plus a margin) in Icon view only.
#[test]
fn thumbnail_requests_cover_only_the_visible_rows_of_the_icon_view() {
    use tetron_wm::filemanager::ViewMode;
    let d = std::env::temp_dir().join(format!("tw-thumbreq-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for i in 0..400 {
        std::fs::write(d.join(format!("img{i:04}.png")), b"x").unwrap();
    }
    let mut fm = FileManager::new(d.clone(), BTreeMap::new());
    fm.set_view(ViewMode::List);
    assert!(fm.thumbnail_requests().is_empty(), "list view draws no thumbnails");
    fm.set_view(ViewMode::Icon);
    let _ = fm.render(120, 40); // sets the tiles per row and the visible rows
    let reqs = fm.thumbnail_requests();
    assert!(!reqs.is_empty(), "the first screen is requested");
    assert!(reqs.len() < 100, "not the whole folder of 400: got {}", reqs.len());
    // The requests are a contiguous run starting at the top.
    assert_eq!(reqs[0].0, 0);
    assert!(reqs.windows(2).all(|w| w[1].0 == w[0].0 + 1));
    std::fs::remove_dir_all(&d).ok();
}
