use tetron_wm::config::Config;

#[test]
fn desktop_scrim_color_resolves() {
    use tetron_wm::cell::Rgba;
    // Unset → no scrim (off by default); "on" → the semi-transparent black.
    let c = Config::default();
    assert_eq!(c.desktop_scrim_color(), Rgba::TRANSPARENT);
    let c = Config { desktop_scrim: Some("on".into()), ..Config::default() };
    assert_eq!(c.desktop_scrim_color(), Rgba { r: 0, g: 0, b: 0, a: 200 });
    // "none"/"off" → fully transparent (no scrim).
    let c = Config { desktop_scrim: Some("none".into()), ..Config::default() };
    assert_eq!(c.desktop_scrim_color(), Rgba::TRANSPARENT);
    let c = Config { desktop_scrim: Some("OFF".into()), ..Config::default() };
    assert_eq!(c.desktop_scrim_color(), Rgba::TRANSPARENT);
    // A color string → that color (alpha honored).
    let c = Config { desktop_scrim: Some("#112233aa".into()), ..Config::default() };
    assert_eq!(c.desktop_scrim_color(), Rgba { r: 0x11, g: 0x22, b: 0x33, a: 0xaa });
    // Garbage → falls back to the semi-transparent black.
    let c = Config { desktop_scrim: Some("not-a-color".into()), ..Config::default() };
    assert_eq!(c.desktop_scrim_color(), Rgba { r: 0, g: 0, b: 0, a: 200 });
}

#[test]
fn defaults_are_sane() {
    let c = Config::default();
    // tetron-wm defaults snapping OFF (docs/CONFIG.md: snapping + window shadows
    // off, theme nord).
    assert!(!c.snapping_enabled);
    assert_eq!(c.snap_threshold, 3);
    // Nothing auto-starts and nothing is pinned by default; the desktop shows
    // only the real contents of ~/Desktop.
    assert!(c.apps.is_empty());
    assert!(c.desktop_pins.is_empty());
}

#[test]
fn parses_toml_overrides() {
    let toml = r#"
snapping_enabled = false
snap_threshold = 5
[[apps]]
name = "shell"
command = "bash"
"#;
    let c = Config::from_toml_str(toml).unwrap();
    assert!(!c.snapping_enabled);
    assert_eq!(c.snap_threshold, 5);
    assert_eq!(c.apps.len(), 1);
    assert_eq!(c.apps[0].command, "bash");
}

#[test]
fn scrollback_defaults_to_10000_and_parses() {
    assert_eq!(Config::default().scrollback, 10_000);
    let c = Config::from_toml_str("scrollback = 2000\n").unwrap();
    assert_eq!(c.scrollback, 2000);
}

#[test]
fn save_and_load_roundtrip() {
    let dir = std::env::temp_dir().join(format!("tetron-wm-cfg-{}", std::process::id()));
    std::env::set_var("XDG_CONFIG_HOME", &dir);
    let c = Config {
        snapping_enabled: false,
        window_shadows: false,
        snap_threshold: 7,
        ..Config::default()
    };
    c.save().unwrap();
    let loaded = Config::load();
    assert!(!loaded.snapping_enabled);
    assert!(!loaded.window_shadows);
    assert_eq!(loaded.snap_threshold, 7);
    std::env::remove_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_defaults_grid_2x2() {
    let c = Config::default();
    assert_eq!(c.grid_rows, 2);
    assert_eq!(c.grid_cols, 2);
    assert_eq!(c.tile_gap, 0);
    assert!(!c.auto_tile);
}

#[test]
fn default_apps_has_builtin_image_handler() {
    let c = Config::default();
    assert_eq!(c.default_apps.get("image").map(String::as_str), Some("@image"));
    assert_eq!(c.default_apps.get("directory").map(String::as_str), Some("@navigate"));
}

#[test]
fn desktop_has_no_default_pins() {
    // The desktop shows only the real contents of ~/Desktop; pins are opt-in.
    let c = Config::default();
    assert!(c.desktop_enabled);
    assert!(c.desktop_pins.is_empty());
    assert!(c.desktop_positions.is_empty());
}

#[test]
fn open_with_table_parses_and_survives_a_save() {
    let c = Config::from_toml_str("[open_with]\nvideo = [\"casttui\", \"vlc --fullscreen\"]\naudio = [\"casttui\"]\n").unwrap();
    assert_eq!(c.open_with["video"], vec!["casttui".to_string(), "vlc --fullscreen".into()]);
    assert_eq!(c.open_with["audio"], vec!["casttui".to_string()]);
    let again = Config::from_toml_str(&toml::to_string(&c).unwrap()).unwrap();
    assert_eq!(again.open_with, c.open_with, "written out and read back unchanged");
    assert!(Config::default().open_with.is_empty());
    assert!(!toml::to_string(&Config::default()).unwrap().contains("open_with"), "nothing is written when unused");
}

// The system-wide layer: /etc/tetron-wm/config.toml under the user's file.
use tetron_wm::config::LayerStatus;

const SYSTEM: &str = "scrollback = 2000\nwallpaper_max_px = 1280\ncatalog_auto_update = false\nfullscreen = false\n";

#[test]
fn system_file_alone_sets_the_defaults() {
    let (c, st) = Config::load_layered(Some(SYSTEM), None);
    assert_eq!(st, LayerStatus::Ok);
    assert_eq!((c.scrollback, c.wallpaper_max_px, c.catalog_auto_update), (2000, 1280, false));
    assert!(!c.fullscreen);
    assert_eq!(c.theme, Config::default().theme, "keys in neither file keep the built-in default");
}

#[test]
fn user_keys_win_and_the_other_system_keys_stay() {
    let (c, st) = Config::load_layered(Some(SYSTEM), Some("scrollback = 10000\ntheme = \"gruvbox\"\n"));
    assert_eq!(st, LayerStatus::Ok);
    assert_eq!(c.scrollback, 10_000, "the user's value replaces the system's");
    assert_eq!(c.theme, "gruvbox");
    assert_eq!(c.wallpaper_max_px, 1280, "a system key the user did not set stays");
    assert!(!c.catalog_auto_update);
}

#[test]
fn no_system_file_is_the_old_behaviour() {
    let (c, st) = Config::load_layered(None, Some("scrollback = 3000\n"));
    assert_eq!(st, LayerStatus::Ok);
    assert_eq!(c.scrollback, 3000);
    assert_eq!(c.wallpaper_max_px, Config::default().wallpaper_max_px);
    let (d, _) = Config::load_layered(None, None);
    // (Not `== Config::default()`: an empty file also fills `default_apps` from the environment.)
    assert_eq!((d.scrollback, d.wallpaper_max_px, d.catalog_auto_update), (Config::default().scrollback, Config::default().wallpaper_max_px, true));
}

#[test]
fn a_broken_system_file_is_ignored_and_a_broken_user_file_falls_back_to_the_system_file() {
    let (c, st) = Config::load_layered(Some("scrollback = [oops"), Some("scrollback = 3000\n"));
    assert!(matches!(st, LayerStatus::SystemInvalid(_)));
    assert_eq!(c.scrollback, 3000, "the user file still applies");
    let (c, st) = Config::load_layered(Some(SYSTEM), Some("scrollback = [oops"));
    assert!(matches!(st, LayerStatus::UserInvalid(_)));
    assert_eq!(c.scrollback, 2000, "the system file applies when the user's does not parse");
    let (c, st) = Config::load_layered(Some("scrollback = \"many\""), None);
    assert!(matches!(st, LayerStatus::SystemInvalid(_)), "a wrong type is a parse failure too");
    assert_eq!(c.scrollback, Config::default().scrollback, "built-in defaults apply");
}
