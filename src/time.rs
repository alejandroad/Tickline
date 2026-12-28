//! Local calendar time, without a time-zone database.

use std::fmt;

pub(crate) const SECOND: i64 = 1000;
pub(crate) const MINUTE: i64 = 60 * SECOND;
/// Milliseconds in a day.
pub(crate) const DAY: i64 = 86_400_000;

pub(crate) const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
pub(crate) const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// A local date and time, to the millisecond.
///
/// A `Time` is what the wall clock showed where something happened, so a run
/// logged at 23:30 in New York stays on its day there. It holds no time zone,
/// and Tickline consults no time-zone database.
///
/// Make one from a date with [`ymd`](Time::ymd) and [`at`](Time::at), or from
/// a timestamp and its UTC offset with [`from_unix_ms`](Time::from_unix_ms). A
/// date library's local date and time converts with the milliseconds it would
/// have in UTC, and an offset of 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(i64);

impl Time {
    /// The local time of a Unix timestamp recorded at a UTC offset.
    ///
    /// ```
    /// use tickline::Time;
    ///
    /// // 04:30 UTC on 5 January 2026, logged in New York (UTC−5): the 4th there.
    /// let t = Time::from_unix_ms(1_767_587_400_000, -300);
    /// assert_eq!(t.date(), (2026, 1, 4));
    /// ```
    #[must_use]
    pub const fn from_unix_ms(unix_ms: i64, offset_minutes: i32) -> Self {
        Self(unix_ms.saturating_add(offset_minutes as i64 * 60_000))
    }

    /// Midnight at the start of a date. Months and days past their end roll
    /// over, as on a calendar.
    ///
    /// ```
    /// use tickline::Time;
    ///
    /// assert_eq!(Time::ymd(2026, 13, 1), Time::ymd(2027, 1, 1));
    /// assert_eq!(Time::ymd(2026, 3, 0), Time::ymd(2026, 2, 28));
    /// ```
    #[must_use]
    pub const fn ymd(year: i32, month: u32, day: u32) -> Self {
        let m0 = month as i64 - 1;
        let first = days_from_civil(year as i64 + m0.div_euclid(12), m0.rem_euclid(12) + 1);
        Self((first + day as i64 - 1).saturating_mul(DAY))
    }

    /// The same date at a time of day. Hours and minutes past their end roll
    /// over.
    ///
    /// ```
    /// use tickline::Time;
    ///
    /// let run = Time::ymd(2026, 1, 5).at(18, 30);
    /// assert_eq!(run.clock(), (18, 30, 0));
    /// assert_eq!(run.to_string(), "5 Jan 2026 18:30");
    /// ```
    #[must_use]
    pub const fn at(self, hour: u32, minute: u32) -> Self {
        let minutes = hour as i64 * 60 + minute as i64;
        Self((self.day().saturating_mul(DAY)).saturating_add(minutes * MINUTE))
    }

    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn from_f64(value: f64) -> Self {
        Self(value.round() as i64)
    }

    /// The date as `(year, month, day)`, with months and days from 1.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub const fn date(self) -> (i32, u32, u32) {
        let (y, m, d) = civil_from_days(self.day());
        (y as i32, m as u32, d as u32)
    }

    /// The day of the week, from 0 for Monday to 6 for Sunday.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub const fn weekday(self) -> u32 {
        weekday(self.day()) as u32
    }

    /// Days since 1970-01-01, local.
    pub(crate) const fn day(self) -> i64 {
        self.0.div_euclid(DAY)
    }

    pub(crate) const fn from_day(day: i64) -> Self {
        Self(day.saturating_mul(DAY))
    }

    pub(crate) const fn ms(self) -> i64 {
        self.0
    }

    #[allow(clippy::cast_precision_loss)]
    pub(crate) const fn as_f64(self) -> f64 {
        self.0 as f64
    }

    /// The time of day as `(hour, minute, second)`, on a 24-hour clock.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub const fn clock(self) -> (u32, u32, u32) {
        let seconds = self.0.rem_euclid(DAY) / SECOND;
        (
            (seconds / 3600) as u32,
            (seconds / 60 % 60) as u32,
            (seconds % 60) as u32,
        )
    }

    /// "14:05", or "14:05:30" when the seconds are not zero.
    pub(crate) fn clock_label(self) -> String {
        match self.clock() {
            (hour, minute, 0) => format!("{hour:02}:{minute:02}"),
            (hour, minute, second) => format!("{hour:02}:{minute:02}:{second:02}"),
        }
    }

    /// "5 Jan 2026".
    pub(crate) fn day_label(self) -> String {
        let (y, m, d) = self.date();
        format!("{d} {} {y}", month_name(m))
    }
}

/// "5 Jan 2026", or "5 Jan 2026 14:05" when it is not midnight.
impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.day_label())?;
        if self.clock() == (0, 0, 0) {
            return Ok(());
        }
        write!(f, " {}", self.clock_label())
    }
}

pub(crate) fn month_name(month: u32) -> &'static str {
    MONTHS[(month.clamp(1, 12) - 1) as usize]
}

/// The weekday of a day number, from 0 for Monday. 1970-01-01 was a Thursday.
pub(crate) const fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// Days from 1970-01-01 to the first of a month (Howard Hinnant's algorithm).
const fn days_from_civil(year: i64, month: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The `(year, month, day)` of a day number (Howard Hinnant's algorithm).
const fn civil_from_days(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_across_four_centuries() {
        for day in -146_097..146_097 {
            let (y, m, d) = civil_from_days(day);
            assert_eq!(days_from_civil(y, m) + d - 1, day, "day {day}");
        }
    }

    #[test]
    fn known_dates() {
        assert_eq!(Time::ymd(1970, 1, 1), Time(0));
        assert_eq!(Time::ymd(2026, 1, 5).day(), 20_458);
        assert_eq!(Time::ymd(2024, 2, 29).date(), (2024, 2, 29));
        assert_eq!(Time::ymd(2023, 2, 29).date(), (2023, 3, 1));
        assert_eq!(Time::ymd(1969, 12, 31).day(), -1);
        assert_eq!(Time::ymd(2026, 0, 1), Time::ymd(2025, 12, 1));
    }

    #[test]
    fn weekdays_start_on_monday() {
        assert_eq!(Time::ymd(2026, 1, 5).weekday(), 0);
        assert_eq!(Time::ymd(2026, 1, 4).weekday(), 6);
        assert_eq!(Time::ymd(1970, 1, 1).weekday(), 3);
        assert_eq!(Time::ymd(1969, 12, 29).weekday(), 0);
    }

    #[test]
    fn offsets_move_the_local_day() {
        let utc = Time::ymd(2026, 1, 5).ms() + 120 * MINUTE;
        assert_eq!(Time::from_unix_ms(utc, -180).date(), (2026, 1, 4));
        assert_eq!(Time::from_unix_ms(utc, 0).date(), (2026, 1, 5));
        assert_eq!(Time::from_unix_ms(utc, 600).date(), (2026, 1, 5));
        assert_eq!(Time::from_unix_ms(utc, 600).clock(), (12, 0, 0));
    }

    #[test]
    fn extremes_do_not_overflow() {
        let _ = Time::from_unix_ms(i64::MAX, i32::MAX).date();
        let _ = Time::from_unix_ms(i64::MIN, i32::MIN).date();
        let _ = Time::ymd(i32::MAX, u32::MAX, u32::MAX).weekday();
        let _ = Time::from_f64(f64::NAN).date();
        let _ = Time::from_f64(1e300).date();
    }
}
