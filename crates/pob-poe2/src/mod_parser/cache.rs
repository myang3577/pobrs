//! Process-wide cache of parse results (`parseModCache` upstream).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use super::{ParseResult, parse_uncached};

/// Results by the raw line text. `parse_uncached` reads nothing but the line, so the line is the
/// complete key. A recalculation parses the same tree and item lines again, and this cache lets
/// it reuse the earlier results.
static CACHE: LazyLock<RwLock<HashMap<Box<str>, Arc<ParseResult>>>> =
    LazyLock::new(RwLock::default);

/// Returns the parse result of `line`. A line that an earlier call parsed is not parsed again.
#[must_use]
pub fn parse_shared(line: &str) -> Arc<ParseResult> {
    let cached = CACHE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(line)
        .cloned();
    if let Some(result) = cached {
        return result;
    }
    // Two threads can parse the same new line. Both results are equal, so the last write wins.
    let result = Arc::new(parse_uncached(line));
    CACHE
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(line.into(), Arc::clone(&result));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_lines_share_one_result() {
        let first = parse_shared("+17% to Fire Resistance");
        let second = parse_shared("+17% to Fire Resistance");
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(*first, parse_uncached("+17% to Fire Resistance"));
    }

    #[test]
    fn different_lines_keep_their_own_results() {
        let fire = parse_shared("+11% to Fire Resistance");
        let cold = parse_shared("+11% to Cold Resistance");
        assert_ne!(fire.mods, cold.mods);
    }

    #[test]
    fn case_and_spacing_are_part_of_the_key() {
        // The parser lower-cases and squashes the line itself, so equal results stay correct.
        let plain = parse_shared("+13% to Fire Resistance");
        let spaced = parse_shared("+13%  to  fire resistance");
        assert_eq!(plain.mods, spaced.mods);
    }
}
