//! Prefix type-ahead matching shared by [`super::List`] and [`crate::Select`].

use std::time::{Duration, Instant};

const RESET_WINDOW: Duration = Duration::from_millis(750);

/// Incremental prefix buffer that resets after a short pause.
#[derive(Default)]
pub(in crate::controls) struct TypeAhead {
    query: String,
    last_typed: Option<Instant>,
}

impl TypeAhead {
    /// Reset any buffered characters.
    pub(in crate::controls) fn clear(&mut self) {
        self.query.clear();
        self.last_typed = None;
    }

    /// Record a printable key and return the next matching item index, if any.
    pub(in crate::controls) fn push(
        &mut self,
        text: &str,
        now: Instant,
        count: usize,
        current: Option<usize>,
        mut skip: impl FnMut(usize) -> bool,
        mut label_at: impl FnMut(usize) -> String,
    ) -> Option<usize> {
        let ch = text.chars().next()?;
        if count == 0 || ch.is_control() || (ch.is_whitespace() && self.query.is_empty()) {
            return None;
        }
        if self
            .last_typed
            .is_some_and(|last| now.saturating_duration_since(last) > RESET_WINDOW)
        {
            self.query.clear();
        }
        self.last_typed = Some(now);
        let lower: String = ch.to_lowercase().collect();
        self.query.push_str(&lower);

        let repeated = self.query.len() > lower.len()
            && self
                .query
                .chars()
                .all(|existing| existing.to_lowercase().to_string() == lower);
        let (prefix, cycle) = if repeated {
            (lower.as_str(), true)
        } else {
            (self.query.as_str(), self.query.chars().count() == 1)
        };

        let start = if cycle {
            current.map_or(0, |ix| (ix + 1) % count)
        } else {
            current.unwrap_or(0)
        };
        (0..count)
            .map(|offset| (start + offset) % count)
            .find(|&ix| !skip(ix) && label_at(ix).to_lowercase().starts_with(prefix))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::TypeAhead;

    #[test]
    fn matches_prefix_and_cycles_on_repeated_character() {
        let items = ["Alpha", "Bravo", "Beta", "Charlie"];
        let mut ahead = TypeAhead::default();
        let start = Instant::now();

        let first = ahead.push(
            "b",
            start,
            items.len(),
            Some(0),
            |_| false,
            |ix| items[ix].to_owned(),
        );
        assert_eq!(first, Some(1));

        let second = ahead.push(
            "b",
            start + Duration::from_millis(100),
            items.len(),
            first,
            |_| false,
            |ix| items[ix].to_owned(),
        );
        assert_eq!(second, Some(2));

        let reset = ahead.push(
            "c",
            start + Duration::from_secs(2),
            items.len(),
            second,
            |_| false,
            |ix| items[ix].to_owned(),
        );
        assert_eq!(reset, Some(3));
    }

    #[test]
    fn narrows_on_multi_character_prefix_and_skips_disabled() {
        let items = ["Alpha", "Beta", "Bravo"];
        let mut ahead = TypeAhead::default();
        let start = Instant::now();

        let first = ahead.push(
            "b",
            start,
            items.len(),
            None,
            |ix| ix == 1,
            |ix| items[ix].to_owned(),
        );
        assert_eq!(first, Some(2));

        let narrowed = ahead.push(
            "r",
            start + Duration::from_millis(50),
            items.len(),
            first,
            |ix| ix == 1,
            |ix| items[ix].to_owned(),
        );
        assert_eq!(narrowed, Some(2));
    }
}
