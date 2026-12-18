//! Pure calendar date helpers (Monday-first month grid).

use chrono::{Datelike, NaiveDate};

pub fn date_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

pub fn parse_date_key(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

pub fn today_local() -> NaiveDate {
    chrono::Local::now().date_naive()
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month, 1)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, 1, 1).unwrap());
    let (ny, nm) = next_month(year, month);
    let next_first = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap_or(first);
    (next_first - first).num_days().max(0) as u32
}

pub fn prev_month(year: i32, month: u32) -> (i32, u32) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

pub fn next_month(year: i32, month: u32) -> (i32, u32) {
    if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

/// Monday = 0 ... Sunday = 6.
pub fn weekday_monday_index(date: NaiveDate) -> u32 {
    date.weekday().num_days_from_monday()
}

/// Returns leading empty cells (Monday-first) followed by the days of the month,
/// padded to six full weeks (42 cells) for a stable layout.
pub fn month_grid(year: i32, month: u32) -> Vec<Option<NaiveDate>> {
    let first = match NaiveDate::from_ymd_opt(year, month, 1) {
        Some(d) => d,
        None => return vec![None; 42],
    };
    let lead = weekday_monday_index(first) as usize;
    let count = days_in_month(year, month) as usize;
    let mut cells = Vec::with_capacity(42);
    for _ in 0..lead {
        cells.push(None);
    }
    for day in 1..=count {
        cells.push(NaiveDate::from_ymd_opt(year, month, day as u32));
    }
    while cells.len() < 42 {
        cells.push(None);
    }
    cells.truncate(42);
    cells
}

pub fn month_label(year: i32, month: u32) -> String {
    let names = [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ];
    let name = names
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("");
    format!("{name} {year}")
}

pub fn long_date_label(date: NaiveDate) -> String {
    let days = [
        "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
    ];
    let day_name = days
        .get(weekday_monday_index(date) as usize)
        .copied()
        .unwrap_or("");
    format!(
        "{day_name}, {} {}",
        date.day(),
        month_label(date.year(), date.month())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_lengths_and_leap_years() {
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2026, 4), 30);
    }

    #[test]
    fn month_navigation_boundaries() {
        assert_eq!(prev_month(2026, 1), (2025, 12));
        assert_eq!(next_month(2026, 12), (2027, 1));
        assert_eq!(prev_month(2026, 6), (2026, 5));
        assert_eq!(next_month(2026, 6), (2026, 7));
    }

    #[test]
    fn monday_first_grid_for_december_2026() {
        // 2026-12-01 is a Tuesday.
        let grid = month_grid(2026, 12);
        assert_eq!(grid.len(), 42);
        assert!(grid[0].is_none());
        assert_eq!(grid[1], NaiveDate::from_ymd_opt(2026, 12, 1));
        assert_eq!(grid[31], NaiveDate::from_ymd_opt(2026, 12, 31));
        assert!(grid[32].is_none());
        assert_eq!(
            weekday_monday_index(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap()),
            3
        );
    }

    #[test]
    fn grid_starts_on_monday_when_first_is_monday() {
        // 2026-06-01 is a Monday.
        let grid = month_grid(2026, 6);
        assert_eq!(grid[0], NaiveDate::from_ymd_opt(2026, 6, 1));
    }

    #[test]
    fn date_key_roundtrip() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(date_key(d), "2026-12-17");
        assert_eq!(parse_date_key("2026-12-17"), Some(d));
        assert_eq!(parse_date_key("nope"), None);
    }
}
