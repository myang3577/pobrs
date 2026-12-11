//! Line normalization before scanning.

/// Formats an average so whole numbers have no decimal part.
fn format_number(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round())
    } else {
        format!("{value}")
    }
}

/// Parses `A-B` into its average when both sides are numbers.
fn range_average(range: &str) -> Option<f64> {
    let after_digit = |at: usize| range.as_bytes()[at - 1].is_ascii_digit();
    let split = range
        .match_indices('-')
        .find(|&(at, _)| at > 0 && after_digit(at))?
        .0;
    let number = |text: &str| {
        let numeric = text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'+' | b'-'));
        text.parse::<f64>().ok().filter(|_| numeric)
    };
    Some(f64::midpoint(
        number(&range[..split])?,
        number(&range[split + 1..])?,
    ))
}

/// Lowercases `line`, replaces numeric ranges with their average, and removes reminder text.
///
/// `PoB` receives item lines with ranges already resolved. A range that remains averages to its
/// midpoint. Any other text in parentheses is reminder text.
pub(super) fn normalize(line: &str) -> String {
    let lower = line.trim().to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        };
        if let Some(avg) = range_average(&after[..close]) {
            out.push_str(&format_number(avg));
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
