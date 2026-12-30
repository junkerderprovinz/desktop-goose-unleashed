use goose_core::Moment;
use jiff::ZonedDateTime;

use crate::desk::pointer;

pub fn moment() -> Moment {
    Moment { idle: pointer::idle(), ..of(&ZonedDateTime::now()) }
}

fn of(now: &ZonedDateTime) -> Moment {
    let midnight = now.start_of_day().unwrap_or_else(|_| now.clone());
    Moment {
        unix: now.timestamp().as_millisecond() as f64,
        midnight: midnight.timestamp().as_millisecond() as f64,
        minute: now.hour() as u32 * 60 + now.minute() as u32,
        weekday: now.weekday().to_sunday_zero_offset() as u32,
        month: now.month() as u32,
        day: now.day() as u32,
        idle: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_counts_from_the_last_midnight() {
        let moment = of(&"2026-10-25T17:30:00+01:00[Europe/Berlin]".parse().unwrap());
        assert_eq!((moment.month, moment.day, moment.weekday, moment.minute), (10, 25, 0, 1050));
        // The clocks went back that night, so the day is an hour longer.
        assert_eq!(moment.unix - moment.midnight, 18.5 * 3_600_000.);
    }
}
