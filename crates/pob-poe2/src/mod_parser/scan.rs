//! Leftmost-longest phrase scan over a lower-case line (`scan` in upstream `ModParser.lua`).

/// Finds the phrase in `table` that starts first in `line`. Ties go to the longest end, then
/// to the longest phrase. Returns the entry value and the line with the phrase removed.
pub(super) fn scan<'t, T>(line: &str, table: &'t [(&str, T)]) -> Option<(&'t T, String)> {
    scan_tables(line, &[table])
}

/// Like `scan`, but picks the earliest and longest match across several tables. On a full tie
/// the first table wins.
pub(super) fn scan_tables<'t, T>(
    line: &str,
    tables: &[&'t [(&str, T)]],
) -> Option<(&'t T, String)> {
    let mut best: Option<(usize, usize, usize, &'t T)> = None;
    for (phrase, value) in tables.iter().flat_map(|table| table.iter()) {
        let Some(start) = line.find(phrase) else {
            continue;
        };
        let end = start + phrase.len();
        let better = best.is_none_or(|(b_start, b_end, b_len, _)| {
            start < b_start
                || (start == b_start && (end > b_end || (end == b_end && phrase.len() > b_len)))
        });
        if better {
            best = Some((start, end, phrase.len(), value));
        }
    }
    let (start, end, _, value) = best?;
    let mut rest = String::with_capacity(line.len());
    rest.push_str(line.get(..start)?);
    rest.push(' ');
    rest.push_str(line.get(end..)?);
    Some((value, rest))
}

/// Collapses runs of whitespace and trims the line.
pub(super) fn squash(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}
