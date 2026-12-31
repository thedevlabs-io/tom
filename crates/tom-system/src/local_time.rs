//! Dates and times as the user's clock shows them.

use tom_core::moment::{DAY, Moment};

use crate::system::desktop::uses_24_hours;

/// A day in the user's time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    pub year: i32,
    /// From 1.
    pub month: u8,
    pub day: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub day: Day,
    pub hour: u8,
    pub minute: u8,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

impl Day {
    pub fn of(moment: Moment) -> Self {
        local_time(moment).day
    }

    /// "Today", "Yesterday", or a date such as "31 December 2026".
    pub fn name(self) -> String {
        self.name_on(Moment::now())
    }

    fn name_on(self, now: Moment) -> String {
        if self == Self::of(now) {
            "Today".to_owned()
        } else if self == Self::before(now) {
            "Yesterday".to_owned()
        } else {
            self.date()
        }
    }

    /// The day before the one that `now` is on. When the clocks change, a day has 23 or 25 hours.
    fn before(now: Moment) -> Self {
        let time = local_time(now);
        let hours_today = f64::from(time.hour) + f64::from(time.minute) / 60.0;
        Self::of(now.before(hours_today * DAY / 24.0 + DAY / 2.0))
    }

    pub fn date(self) -> String {
        let month = MONTHS.get(usize::from(self.month) - 1).copied().unwrap_or_default();
        format!("{} {month} {}", self.day, self.year)
    }
}

/// Such as "16:05" or "4:05 pm", whichever the user has chosen for the system.
pub fn time(moment: Moment) -> String {
    written(local_time(moment), uses_24_hours())
}

fn written(time: LocalTime, has_24_hours: bool) -> String {
    let LocalTime { hour, minute, .. } = time;
    if has_24_hours {
        return format!("{hour:02}:{minute:02}");
    }
    let half = if hour < 12 { "am" } else { "pm" };
    format!("{}:{minute:02} {half}", if hour % 12 == 0 { 12 } else { hour % 12 })
}

#[cfg(unix)]
fn local_time(moment: Moment) -> LocalTime {
    let seconds = moment.unix().floor() as libc::time_t;
    // SAFETY: the structure only holds numbers and a pointer to a name, which stays unused.
    let mut time: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid.
    unsafe { libc::localtime_r(&raw const seconds, &raw mut time) };
    let day = Day { year: time.tm_year + 1900, month: time.tm_mon as u8 + 1, day: time.tm_mday as u8 };
    LocalTime { day, hour: time.tm_hour as u8, minute: time.tm_min as u8 }
}

#[cfg(windows)]
use crate::system::desktop::local_time;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_time_in_both_ways() {
        let day = Day { year: 2027, month: 1, day: 5 };
        let time = |hour, minute| LocalTime { day, hour, minute };
        let cases = [(0, 5, "12:05 am", "00:05"), (9, 30, "9:30 am", "09:30"), (12, 0, "12:00 pm", "12:00")];
        for (hour, minute, half, whole) in [cases[0], cases[1], cases[2], (23, 59, "11:59 pm", "23:59")] {
            assert_eq!(written(time(hour, minute), false), half);
            assert_eq!(written(time(hour, minute), true), whole);
        }
        assert_eq!(day.date(), "5 January 2027");
    }

    #[test]
    fn names_the_last_two_days() {
        let now = Moment::now();
        assert_eq!(Day::of(now).name_on(now), "Today");
        assert_eq!(Day::before(now).name_on(now), "Yesterday");
        assert!(Day::before(now) < Day::of(now));
        assert_eq!(Day::of(now.before(3.0 * DAY)).name_on(now), Day::of(now.before(3.0 * DAY)).date());
    }
}
