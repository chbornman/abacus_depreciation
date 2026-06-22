use chrono::{Datelike, NaiveDate};

/// Parse a date string in YYYY-MM-DD format.
pub fn parse_date(date_str: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d").ok()
}

/// Extract the year from a YYYY-MM-DD date string. Returns `None` if the
/// date is invalid — callers must decide whether to error or fall back.
pub fn year_of(date_str: &str) -> Option<i32> {
    parse_date(date_str).map(|d| d.year())
}

/// Whether the given YYYY-MM-DD string is strictly after today (local).
pub fn is_future_date(date_str: &str) -> bool {
    match parse_date(date_str) {
        Some(date) => date > chrono::Local::now().date_naive(),
        None => false,
    }
}
