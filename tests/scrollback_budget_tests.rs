use tetron_wm::apphost::{AppHost, LocalAppHost};
use tetron_wm::scrollback::{CELL_BYTES, FLOOR_LINES};
use std::time::{Duration, Instant};

fn print_lines(host: &mut LocalAppHost, n: usize) -> tetron_wm::apphost::AppId {
    host.spawn("sh", &["-c".into(), format!("seq 1 {n}; sleep 20")], None, 20, 5).unwrap()
}

/// Wait until all lines are there (nearly: the last few are on the screen). A test that
/// measures while the app still prints sees the history grow in between.
fn wait_history(host: &LocalAppHost, ids: &[tetron_wm::apphost::AppId], at_least: usize) {
    let t0 = Instant::now();
    while ids.iter().any(|&id| host.history_lines(id) < at_least) {
        assert!(t0.elapsed() < Duration::from_secs(15), "history did not fill");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn over_budget_the_idlest_window_is_trimmed_first_and_the_others_keep_their_history() {
    let mut host = LocalAppHost::new();
    let a = print_lines(&mut host, 3500);
    wait_history(&host, &[a], 3490);
    std::thread::sleep(Duration::from_millis(300)); // a is idle from here on
    let b = print_lines(&mut host, 3500);
    wait_history(&host, &[b], 3490);
    let (ha, hb) = (host.history_lines(a), host.history_lines(b));
    // A budget that is 1000 lines (20 columns each) short.
    let line = 20 * CELL_BYTES;
    let budget = (ha + hb) * line - 1000 * line;
    let dropped = host.enforce_scrollback_budget(budget);
    assert!((990..=1010).contains(&dropped), "dropped about 1000 lines, got {dropped}");
    assert_eq!(host.history_lines(b), hb, "the more recently active window is untouched");
    assert!(host.history_lines(a) <= ha - 990 && host.history_lines(a) >= FLOOR_LINES);
    // Within the budget now: a second pass changes nothing.
    assert_eq!(host.enforce_scrollback_budget(budget), 0);
    for id in [a, b] {
        host.kill(id);
    }
}

#[test]
fn a_budget_of_zero_bytes_trims_every_window_to_the_floor_and_no_lower() {
    let mut host = LocalAppHost::new();
    let a = print_lines(&mut host, 3000);
    wait_history(&host, &[a], 2990);
    host.enforce_scrollback_budget(0);
    assert_eq!(host.history_lines(a), FLOOR_LINES);
    host.kill(a);
}
