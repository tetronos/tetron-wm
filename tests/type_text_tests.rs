//! `tetron-wm type`: text from a program (the tetron-stt TUI) is pasted into the
//! focused app; from the focused app itself it goes to the clipboard instead.

use std::time::Duration;
use tetron_wm::config::Config;
use tetron_wm::session::{ClientMsg, SessionCore};

fn launch(core: &mut SessionCore, script: &str) {
    core.apply(ClientMsg::Launch { name: "t".into(), command: "sh".into(), args: vec!["-c".into(), script.into()], cwd_prompt: false });
    std::thread::sleep(Duration::from_millis(400));
}

#[test]
fn text_is_pasted_into_the_focused_app_and_enter_follows() {
    let out = std::env::temp_dir().join(format!("twm-type-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut core = SessionCore::new(100, 30, Config::default());
    launch(&mut core, &format!("cat > '{}'", out.display()));
    core.apply(ClientMsg::TypeText { text: "hello ".into(), enter: false, pid: None });
    core.apply(ClientMsg::TypeText { text: "world".into(), enter: true, pid: Some(std::process::id()) });
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(std::fs::read_to_string(&out).unwrap_or_default(), "hello world\n");
    assert!(core.clip_history().entries().is_empty(), "clipboard untouched");
    let _ = std::fs::remove_file(&out);
    core.shutdown();
}

#[test]
fn from_the_focused_app_itself_the_text_goes_to_the_clipboard() {
    let out = std::env::temp_dir().join(format!("twm-type-self-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let pid_file = out.with_extension("pid");
    let mut core = SessionCore::new(100, 30, Config::default());
    launch(&mut core, &format!("sh -c 'echo $$ > \"$0\"; sleep 30' '{}' & cat > '{}'", pid_file.display(), out.display()));
    // A program below the focused app, as one started from its shell.
    let app: u32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    core.apply(ClientMsg::TypeText { text: "not for me".into(), enter: true, pid: Some(app) });
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(std::fs::read_to_string(&out).unwrap_or_default(), "", "nothing typed into the caller");
    assert_eq!(core.clip_history().get(0).map(|e| e.text.as_str()), Some("not for me"));
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&pid_file);
    core.shutdown();
}

#[test]
fn type_text_json_defaults() {
    let m: ClientMsg = serde_json::from_str(r#"{"TypeText":{"text":"hi"}}"#).unwrap();
    assert!(matches!(m, ClientMsg::TypeText { ref text, enter: false, pid: None } if text == "hi"));
}
