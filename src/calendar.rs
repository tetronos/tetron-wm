//! Pure calendar math for the menubar clock popover: month grids, weekday of a
//! date, and month stepping. No chrono dependency — civil-date arithmetic only
//! (days-from-civil per Howard Hinnant's algorithms), so it is fully testable.

/// Days in `month` (1-12) of `year`, honouring leap years.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Whether `year` is a Gregorian leap year.
pub fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Days since the civil epoch 1970-01-01 for a (year, month 1-12, day 1-31).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = ((m as i64) + 9) % 12; // [0, 11], Mar = 0
    let doy = (153 * mp + 2) / 5 + (d as i64) - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// Weekday of a date, Monday = 0 … Sunday = 6.
pub fn weekday(year: i32, month: u32, day: u32) -> u32 {
    // 1970-01-01 was a Thursday (Mon=0 → 3).
    (days_from_civil(year, month, day).rem_euclid(7) as u32 + 3) % 7
}

/// Step (year, month) by `delta` months (delta may be negative).
pub fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year as i64 * 12 + (month as i64 - 1) + delta as i64;
    (total.div_euclid(12) as i32, (total.rem_euclid(12) + 1) as u32)
}

/// English month name for `month` (1-12).
pub fn month_name(month: u32) -> &'static str {
    const NAMES: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ];
    NAMES[((month.clamp(1, 12)) - 1) as usize]
}

/// The choices of the `week_start` setting.
pub const WEEK_STARTS: [&str; 3] = ["auto", "sunday", "monday"];

const MONDAY: u32 = 0;
const SUNDAY: u32 = 6;

/// The first day of the week (Monday = 0 … Sunday = 6) for a `week_start` setting.
/// "auto", and any other word, is the system's.
pub fn week_start(setting: &str) -> u32 {
    match setting.trim().to_ascii_lowercase().as_str() {
        "sunday" => SUNDAY,
        "monday" => MONDAY,
        _ => system_week_start(),
    }
}

/// The system's first day of the week, read once; Sunday when it can not tell.
fn system_week_start() -> u32 {
    static DAY: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *DAY.get_or_init(|| read_system_week_start().unwrap_or(SUNDAY))
}

/// glibc: the LC_TIME locale of the environment. `None` when that locale is not installed.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn read_system_week_start() -> Option<u32> {
    // langinfo.h: _NL_TIME_WEEK_1STDAY (a date such as 19971130) and
    // _NL_TIME_FIRST_WEEKDAY (1 = the weekday of that date).
    const WEEK_1STDAY: libc::nl_item = 0x20066;
    const FIRST_WEEKDAY: libc::nl_item = 0x20068;
    // SAFETY: the locale is checked for null and freed after the last use. glibc returns
    // FIRST_WEEKDAY as a pointer to one byte and WEEK_1STDAY as a 32-bit value in the pointer.
    unsafe {
        let loc = libc::newlocale(libc::LC_TIME_MASK, c"".as_ptr(), std::ptr::null_mut());
        if loc.is_null() {
            return None;
        }
        let first = libc::nl_langinfo_l(FIRST_WEEKDAY, loc);
        let first = if first.is_null() { 0 } else { *first as u8 };
        let origin = libc::nl_langinfo_l(WEEK_1STDAY, loc) as usize as u32;
        libc::freelocale(loc);
        locale_week_start(origin, first)
    }
}

/// CoreFoundation's calendar of the user: System Settings' first day of week, else the region's.
#[cfg(target_os = "macos")]
fn read_system_week_start() -> Option<u32> {
    use std::ffi::c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFCalendarCopyCurrent() -> *mut c_void;
        fn CFCalendarGetFirstWeekday(calendar: *mut c_void) -> isize;
        fn CFRelease(object: *const c_void);
    }
    // SAFETY: the calendar is checked for null and released once, after its only use.
    let first = unsafe {
        let cal = CFCalendarCopyCurrent();
        if cal.is_null() {
            return None;
        }
        let first = CFCalendarGetFirstWeekday(cal);
        CFRelease(cal);
        first
    };
    // 1 = Sunday … 7 = Saturday.
    (1..=7).contains(&first).then(|| (first as u32 + 5) % 7)
}

#[cfg(not(any(all(target_os = "linux", target_env = "gnu"), target_os = "macos")))]
fn read_system_week_start() -> Option<u32> {
    None
}

/// A glibc locale's first day of the week: `first` counts from 1 at the weekday of the
/// date `origin` (yyyymmdd).
#[cfg_attr(not(all(target_os = "linux", target_env = "gnu")), allow(dead_code))]
fn locale_week_start(origin: u32, first: u8) -> Option<u32> {
    let (y, m, d) = (origin / 10_000, origin / 100 % 100, origin % 100);
    let valid = (1..=7).contains(&first) && (1900..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d);
    valid.then(|| (weekday(y as i32, m, d) + first as u32 - 1) % 7)
}

/// English name of a weekday (Monday = 0 … Sunday = 6).
pub fn weekday_name(day: u32) -> &'static str {
    const NAMES: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    NAMES[(day % 7) as usize]
}

/// The two-letter day names of a week that starts on `start`, as the grid's heading.
pub fn week_heading(start: u32) -> String {
    (0..7).map(|i| &weekday_name(start + i)[..2]).collect::<Vec<_>>().join(" ")
}

/// The weeks of a month as rows of `Option<day>`, the first column being the weekday
/// `start` (Monday = 0 … Sunday = 6). Leading/trailing `None`s pad the first/last week so
/// every row has exactly 7 entries.
pub fn month_grid(year: i32, month: u32, start: u32) -> Vec<[Option<u32>; 7]> {
    let first_wd = ((weekday(year, month, 1) + 7 - start % 7) % 7) as usize;
    let n = days_in_month(year, month);
    let mut weeks = Vec::new();
    let mut row = [None; 7];
    let mut col = first_wd;
    for d in 1..=n {
        row[col] = Some(d);
        col += 1;
        if col == 7 {
            weeks.push(row);
            row = [None; 7];
            col = 0;
        }
    }
    if col != 0 {
        weeks.push(row);
    }
    weeks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_years() {
        assert!(is_leap(2024));
        assert!(!is_leap(2026));
        assert!(!is_leap(1900));
        assert!(is_leap(2000));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2026, 6), 30);
    }

    #[test]
    fn known_weekdays() {
        assert_eq!(weekday(1970, 1, 1), 3); // Thursday
        assert_eq!(weekday(2026, 6, 10), 2); // Wednesday
        assert_eq!(weekday(2000, 1, 1), 5); // Saturday
        assert_eq!(weekday(2026, 6, 1), 0); // Monday
    }

    #[test]
    fn month_stepping_wraps_years() {
        assert_eq!(add_months(2026, 6, 1), (2026, 7));
        assert_eq!(add_months(2026, 12, 1), (2027, 1));
        assert_eq!(add_months(2026, 1, -1), (2025, 12));
        assert_eq!(add_months(2026, 6, -18), (2024, 12));
    }

    #[test]
    fn june_2026_grid_shape() {
        let g = month_grid(2026, 6, MONDAY);
        // June 2026 starts on a Monday and has 30 days → 5 rows, no leading pad.
        assert_eq!(g.len(), 5);
        assert_eq!(g[0][0], Some(1));
        assert_eq!(g[4][1], Some(30));
        assert_eq!(g[4][2], None);
        for row in &g {
            assert_eq!(row.len(), 7);
        }
    }

    #[test]
    fn padded_first_week() {
        // Feb 2026 starts on a Sunday → six leading Nones.
        let g = month_grid(2026, 2, MONDAY);
        assert_eq!(&g[0][..6], &[None; 6]);
        assert_eq!(g[0][6], Some(1));
        assert_eq!(days_in_month(2026, 2), 28);
    }

    /// Whatever day the week starts on, every date stands under its own weekday's name.
    #[test]
    fn every_date_is_under_its_weekday_for_every_start() {
        for start in 0..7 {
            let heading = week_heading(start);
            let names: Vec<&str> = heading.split(' ').collect();
            for month in 1..=12 {
                let grid = month_grid(2026, month, start);
                let days: Vec<u32> = grid.iter().flatten().flatten().copied().collect();
                assert_eq!(days, (1..=days_in_month(2026, month)).collect::<Vec<_>>());
                for row in &grid {
                    assert!(row.iter().any(Option::is_some), "no empty week");
                    for (col, day) in row.iter().enumerate() {
                        if let Some(d) = day {
                            assert!(weekday_name(weekday(2026, month, *d)).starts_with(names[col]));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn headings() {
        assert_eq!(week_heading(SUNDAY), "Su Mo Tu We Th Fr Sa");
        assert_eq!(week_heading(MONDAY), "Mo Tu We Th Fr Sa Su");
        assert_eq!(week_heading(5), "Sa Su Mo Tu We Th Fr");
    }

    #[test]
    fn locale_values() {
        assert_eq!(locale_week_start(19971130, 1), Some(SUNDAY), "en_US, C");
        assert_eq!(locale_week_start(19971130, 2), Some(MONDAY), "en_GB, de_DE");
        assert_eq!(locale_week_start(19971130, 7), Some(5), "ar_EG: Saturday");
        assert_eq!(locale_week_start(19971201, 1), Some(MONDAY), "weeks counted from a Monday");
        assert_eq!(locale_week_start(19971130, 0), None);
        assert_eq!(locale_week_start(0, 1), None);
    }

    #[test]
    fn setting_wins_over_the_system() {
        assert_eq!(week_start("sunday"), SUNDAY);
        assert_eq!(week_start(" Monday "), MONDAY);
        assert_eq!(week_start("auto"), system_week_start());
        assert_eq!(week_start("nonsense"), system_week_start());
        assert!(system_week_start() < 7);
    }
}
