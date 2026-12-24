//! The time since the last change of a saved document.

use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

fn changed_at(modified: u64, zone: &TimeZone) -> Option<ZonedDateTime> {
    let time = Timestamp::from_millisecond(i64::try_from(modified).ok()?).ok()?;
    Some(time.to_zoned_datetime(zone.clone()))
}

/// The date and time of a change in `zone`, such as `2026-12-20 14:05`.
pub(super) fn date_label(modified: u64, zone: &TimeZone) -> Option<String> {
    let time = changed_at(modified, zone)?;
    Some(time.strftime("%Y-%m-%d %H:%M").to_string())
}

fn count_label(count: i64, unit: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

/// The time from a change until `now`, such as `3 days ago`. The days are calendar days in the
/// time zone of `now`.
pub(super) fn age_label(modified: u64, now: &ZonedDateTime) -> Option<String> {
    let time = changed_at(modified, now.time_zone())?;
    let days = i64::from(time.date().until(now.date()).ok()?.get_days());
    let minutes = (now.timestamp().as_second() - time.timestamp().as_second()) / 60;
    Some(match days {
        ..=0 if minutes < 1 => "Just now".to_owned(),
        ..=0 if minutes < 60 => count_label(minutes, "minute"),
        ..=0 => count_label(minutes / 60, "hour"),
        1 => "Yesterday".to_owned(),
        2..=6 => count_label(days, "day"),
        7..=13 => "Last week".to_owned(),
        14..=29 => count_label(days / 7, "week"),
        30..=59 => "Last month".to_owned(),
        60..=364 => count_label(days / 30, "month"),
        _ => count_label(days / 365, "year"),
    })
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;
    use jiff::ZonedDateTime;
    use jiff::tz::TimeZone;

    use super::{age_label, date_label};

    fn age(now: &ZonedDateTime, before: jiff::Span) -> Option<String> {
        let time = now.checked_sub(before).ok()?;
        let modified = u64::try_from(time.timestamp().as_millisecond()).ok()?;
        age_label(modified, now)
    }

    #[test]
    fn the_age_uses_calendar_days() {
        let now: Result<ZonedDateTime, _> = "2026-03-10T09:30:00[UTC]".parse();
        let Ok(now) = now else {
            unreachable!("the time is valid");
        };
        for (before, expected) in [
            (20.seconds(), "Just now"),
            ((-5).minutes(), "Just now"),
            (1.minute(), "1 minute ago"),
            (59.minutes(), "59 minutes ago"),
            (9.hours(), "9 hours ago"),
            // Ten hours before 09:30 is the day before.
            (10.hours(), "Yesterday"),
            (2.days(), "2 days ago"),
            (6.days(), "6 days ago"),
            (7.days(), "Last week"),
            (20.days(), "2 weeks ago"),
            (40.days(), "Last month"),
            (90.days(), "3 months ago"),
            (365.days(), "1 year ago"),
            (800.days(), "2 years ago"),
        ] {
            assert_eq!(age(&now, before).as_deref(), Some(expected), "{before}");
        }
    }

    #[test]
    fn the_date_of_a_change_has_its_time() {
        assert_eq!(
            date_label(1_766_239_500_000, &TimeZone::UTC).as_deref(),
            Some("2025-12-20 14:05")
        );
    }
}
