//! Patterns for the names of options.

/// Whether `name` is `pattern`. A `*` at the start or at the end of a pattern stands for any
/// text.
pub(super) fn matches(pattern: &str, name: &str) -> bool {
    let (open_start, pattern) = strip(pattern, str::strip_prefix);
    let (open_end, pattern) = strip(pattern, str::strip_suffix);
    match (open_start, open_end) {
        (true, true) => name.contains(pattern),
        (true, false) => name.ends_with(pattern),
        (false, true) => name.starts_with(pattern),
        (false, false) => name == pattern,
    }
}

fn strip(pattern: &str, side: for<'a> fn(&'a str, char) -> Option<&'a str>) -> (bool, &str) {
    side(pattern, '*').map_or((false, pattern), |rest| (true, rest))
}

/// The value of the first of `rules` with a pattern that `name` matches.
pub(super) fn first_match<T: Copy>(rules: &[(T, &[&str])], name: &str) -> Option<T> {
    rules
        .iter()
        .find(|(_, patterns)| patterns.iter().any(|pattern| matches(pattern, name)))
        .map(|(value, _)| *value)
}
