//! A memory budget for scrollback across all windows.
//!
//! Each window keeps up to `scrollback` lines (default 10000) of `columns` cells. A cell is 24
//! bytes, so a busy 200-column window at the default holds about 48 MB, and the cost grows with
//! every window. `scrollback_total_mb` caps the total: when the windows together hold more, the
//! least recently active windows lose their oldest lines first, down to a floor, until the total
//! fits. Below the budget nothing changes.

/// Bytes one cell of the terminal grid takes.
pub const CELL_BYTES: usize = std::mem::size_of::<alacritty_terminal::term::cell::Cell>();
/// A window is never trimmed below this many history lines by the budget.
pub const FLOOR_LINES: usize = 1000;
/// How often the apphost applies the budget.
pub const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// One window's scrollback state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Win {
    pub id: u64,
    /// History lines held now.
    pub hist: usize,
    /// Columns of the grid.
    pub cols: usize,
    /// Milliseconds since an arbitrary epoch of the last output; smaller = longer idle.
    pub last_active_ms: u64,
}

impl Win {
    fn bytes_per_line(&self) -> usize {
        self.cols.max(1) * CELL_BYTES
    }
}

/// The bytes the windows' history holds.
pub fn total_bytes(wins: &[Win]) -> usize {
    wins.iter().map(|w| w.hist * w.bytes_per_line()).sum()
}

/// What to trim to fit `budget_bytes`: `(window id, new history limit)` for each window that
/// loses lines, least recently active first, never below `floor` lines (a window already below
/// the floor is left alone). Empty when the total fits.
pub fn plan(wins: &[Win], budget_bytes: usize, floor: usize) -> Vec<(u64, usize)> {
    let total = total_bytes(wins);
    if total <= budget_bytes {
        return Vec::new();
    }
    let mut excess = total - budget_bytes;
    let mut order: Vec<&Win> = wins.iter().collect();
    order.sort_by_key(|w| (w.last_active_ms, w.id));
    let mut out = Vec::new();
    for w in order {
        if excess == 0 {
            break;
        }
        let bpl = w.bytes_per_line();
        let can_free = w.hist.saturating_sub(floor);
        let want = excess.div_ceil(bpl);
        let take = can_free.min(want);
        if take > 0 {
            out.push((w.id, w.hist - take));
            excess = excess.saturating_sub(take * bpl);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: u64, hist: usize, cols: usize, last: u64) -> Win {
        Win { id, hist, cols, last_active_ms: last }
    }

    #[test]
    fn under_the_budget_nothing_is_trimmed() {
        let wins = [w(1, 5000, 80, 10), w(2, 5000, 80, 20)];
        let total = total_bytes(&wins);
        assert!(plan(&wins, total, FLOOR_LINES).is_empty());
        assert!(plan(&wins, total + 1, FLOOR_LINES).is_empty());
        assert!(plan(&[], 0, FLOOR_LINES).is_empty());
    }

    #[test]
    fn the_least_recently_active_window_loses_lines_first_and_only_as_many_as_needed() {
        let wins = [w(1, 5000, 100, 300), w(2, 5000, 100, 100), w(3, 5000, 100, 200)];
        let line = 100 * CELL_BYTES;
        let budget = total_bytes(&wins) - 1500 * line; // 1500 lines too many
        assert_eq!(plan(&wins, budget, FLOOR_LINES), vec![(2, 3500)], "only the idlest window, by exactly the excess");
    }

    #[test]
    fn a_window_stops_at_the_floor_and_the_next_idlest_continues() {
        let wins = [w(1, 3000, 100, 100), w(2, 3000, 100, 200)];
        let line = 100 * CELL_BYTES;
        let budget = total_bytes(&wins) - 3000 * line; // 3000 lines too many; idlest can give 2000
        let p = plan(&wins, budget, 1000);
        assert_eq!(p, vec![(1, 1000), (2, 2000)]);
        let after: usize = [(1usize, 1000usize), (2, 2000)].iter().map(|(_, h)| h * line).sum();
        assert!(after <= budget);
    }

    #[test]
    fn when_even_the_floors_exceed_the_budget_everything_goes_to_the_floor() {
        let wins = [w(1, 4000, 100, 1), w(2, 4000, 100, 2)];
        let p = plan(&wins, 0, 1000);
        assert_eq!(p, vec![(1, 1000), (2, 1000)]);
    }

    #[test]
    fn a_window_below_the_floor_is_left_alone_and_wide_windows_weigh_more() {
        let wins = [w(1, 500, 100, 1), w(2, 3000, 200, 2)];
        let budget = total_bytes(&wins) - 10 * 200 * CELL_BYTES;
        assert_eq!(plan(&wins, budget, 1000), vec![(2, 2990)], "window 1 is under the floor; window 2 pays 10 wide lines");
    }

    #[test]
    fn cell_size_is_what_the_memory_measurement_implied() {
        // 83 columns x 10000 lines x CELL_BYTES was measured at about 19.7 MB per busy window.
        let mb = (83 * 10_000 * CELL_BYTES) as f64 / 1_000_000.0;
        assert!((15.0..=22.0).contains(&mb), "{mb} MB, cell {CELL_BYTES} bytes");
    }
}
