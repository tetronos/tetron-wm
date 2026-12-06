//! Settings > Appearance without chafa: the Install chafa row. Its own test
//! binary because it empties $PATH for the whole process (one test only).

use tetron_wm::config::Config;
use tetron_wm::geometry::Point;
use tetron_wm::settings::{Settings, SettingsAction};

fn line(s: &Settings, y: i32) -> String {
    let buf = s.render(100, 30);
    (0..100).map(|x| buf.get(x, y).map_or(' ', |c| c.ch)).collect::<String>()
}

#[test]
fn install_chafa_row_by_click_and_by_keyboard() {
    let empty = std::env::temp_dir().join(format!("tetron-wm-nochafa-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    std::env::set_var("PATH", &empty);
    assert!(!tetron_wm::paths::on_path("chafa"));

    let mut s = Settings::new(Config::default()); // opens on Appearance
    let row = line(&s, 12);
    assert!(row.contains("Install chafa") && row.contains("Enter or click"), "{row}");
    assert!(!row.contains("chafa is not installed"), "the row replaces the note");

    // Click on the row.
    let x = row.find("Install chafa").unwrap() as i32 + 2;
    s.handle_click(Point::new(x, 12), 100, 30);
    assert!(matches!(s.take_action(), Some(SettingsAction::InstallChafa)), "click installs");

    // Keyboard: the last row of the section.
    for _ in 0..12 {
        s.move_down();
    }
    s.toggle();
    assert!(matches!(s.take_action(), Some(SettingsAction::InstallChafa)), "Enter installs");
    let _ = std::fs::remove_dir(&empty);
}
