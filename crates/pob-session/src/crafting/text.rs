//! Numbers as the crafting pages show them.

/// The text of a chance from 0 to 1 in percent, with three digits: `12.5%`, `0.0123%`.
#[must_use]
pub fn percent(chance: f64) -> String {
    let value = chance * 100.0;
    if value > 0.0 && value < 1e-6 {
        return "<0.000001%".to_owned();
    }
    format!("{}%", three_digits(value))
}

/// The text of an average or an amount: `1,234`, `56.7`, `0.0123`.
#[must_use]
pub fn number(value: f64) -> String {
    if value > 0.0 && value < 1e-6 {
        return "<0.000001".to_owned();
    }
    three_digits(value)
}

/// The text of a number of things: `1,234`.
#[expect(
    clippy::cast_precision_loss,
    reason = "Item counts are far below 2^53."
)]
pub(super) fn count(value: u64) -> String {
    number(value as f64)
}

/// Whether `text` has each word of `search`, without regard to case.
pub(super) fn has_words(text: &str, search: &str) -> bool {
    let text = text.to_lowercase();
    search
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

/// Rounds to three digits, but never the whole part, and groups thousands.
fn three_digits(value: f64) -> String {
    if !value.is_finite() {
        return "∞".to_owned();
    }
    let decimals = match value.abs() {
        size if size >= 99.95 || size == 0.0 => 0,
        size if size >= 9.995 => 1,
        size if size >= 0.9995 => 2,
        size => first_digit(size) + 2,
    };
    let text = format!("{value:.decimals$}");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let fraction = fraction.trim_end_matches('0');
    let point = if fraction.is_empty() { "" } else { "." };
    format!("{}{point}{fraction}", grouped(whole))
}

/// The decimal place of the first digit of a number below 1.
fn first_digit(size: f64) -> usize {
    (1..12)
        .find(|&place| {
            format!("{size:.place$}")
                .bytes()
                .any(|digit| (b'1'..=b'9').contains(&digit))
        })
        .unwrap_or(12)
}

fn grouped(whole: &str) -> String {
    let mut text = String::new();
    for (at, digit) in whole.char_indices() {
        let left = whole.len() - at;
        if left.is_multiple_of(3) && text.ends_with(|last: char| last.is_ascii_digit()) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{number, percent};

    #[test]
    fn shows_three_digits() {
        let texts = [
            0.0,
            1.0,
            0.125,
            0.5,
            0.012_345,
            0.000_123_4,
            0.000_096,
            1e-12,
        ]
        .map(percent);
        assert_eq!(
            texts,
            [
                "0%",
                "100%",
                "12.5%",
                "50%",
                "1.23%",
                "0.0123%",
                "0.0096%",
                "<0.000001%"
            ]
        );
        let texts = [
            0.0,
            1.0,
            56.78,
            999.6,
            1_234.4,
            1_234_567.0,
            0.05,
            f64::INFINITY,
        ]
        .map(number);
        assert_eq!(
            texts,
            ["0", "1", "56.8", "1,000", "1,234", "1,234,567", "0.05", "∞"]
        );
    }
}
