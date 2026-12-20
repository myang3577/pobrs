//! The Lua text rules of the skill export: how upstream writes numbers and strings, and the Lua
//! patterns that read the directive arguments.

use crate::extract::descriptions::csd_line::escape_ggg_string;

/// The upstream JSON codec's 17-significant-digit number format.
pub(super) fn format_number(value: f64) -> String {
    let scientific = format!("{value:.16e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent = exponent.parse::<i32>().unwrap_or(0);
    let trim = |text: String| {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text
        }
    };
    if !(-4..17).contains(&exponent) {
        return format!("{}e{exponent:+03}", trim(mantissa.to_owned()));
    }
    let decimals = usize::try_from(16 - exponent).unwrap_or(0);
    trim(format!("{value:.decimals$}"))
}

/// Lua `a ~= b` for the numbers of the game tables, which are never `NaN`.
pub(super) fn differs(a: f64, b: f64) -> bool {
    (a - b).abs() > 0.0
}

/// Strip the game's markup and keep the description's line breaks.
pub(super) fn description(text: &str) -> String {
    escape_ggg_string(&text.replace('\r', ""))
}

/// Trim and discard empty flavour text lines.
pub(super) fn clean_and_split(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split('\n')
        .map(|line| line.trim_matches(is_lua_space))
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `%s` in the C locale.
const fn is_lua_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// A template line as a directive: `line:match("#(%a+) ?(.*)")`, which finds the first `#`
/// that letters follow anywhere in the line.
pub(super) fn directive(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    (0..bytes.len()).find_map(|at| {
        if bytes[at] != b'#' {
            return None;
        }
        let name_end = run_end(bytes, at + 1, u8::is_ascii_alphabetic);
        if name_end == at + 1 {
            return None;
        }
        let args = name_end + usize::from(bytes.get(name_end) == Some(&b' '));
        Some((&line[at + 1..name_end], &line[args..]))
    })
}

/// The arguments of `#skill <GrantedEffectId> [<Display name>]`: `args:match("(%w+) (.+)")`, or
/// `args` for both without a match.
pub(super) fn skill_args(args: &str) -> (&str, &str) {
    let bytes = args.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        let end = run_end(bytes, start, u8::is_ascii_alphanumeric);
        if end > start && bytes.get(end) == Some(&b' ') && end + 1 < bytes.len() {
            return (&args[start..end], &args[end + 1..]);
        }
        start = end.max(start + 1);
    }
    (args, args)
}

/// The letter runs of `args`: `args:gmatch("%a+")`.
pub(super) fn letter_runs(args: &str) -> Vec<&str> {
    args.split(|ch: char| !ch.is_ascii_alphabetic())
        .filter(|run| !run.is_empty())
        .collect()
}

/// Whether `word` is in `text` between non-alphanumeric characters: `%f[%w]word%f[%W]`.
pub(super) fn has_word(text: &str, word: &str) -> bool {
    text.split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|run| run == word)
}

fn run_end(bytes: &[u8], from: usize, keep: impl Fn(&u8) -> bool) -> usize {
    from + bytes
        .get(from..)
        .unwrap_or_default()
        .iter()
        .take_while(|b| keep(b))
        .count()
}

/// The text after `^%l` capitalisation: `text:gsub("^%l", string.upper)`.
pub(super) fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {
            first.to_ascii_uppercase().to_string() + chars.as_str()
        }
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{clean_and_split, directive, has_word, skill_args};

    #[test]
    fn a_directive_is_the_first_hash_that_letters_follow() {
        assert_eq!(directive("#skill Fireball"), Some(("skill", "Fireball")));
        assert_eq!(
            directive("\t#baseMod skill(\"radius\", 10)"),
            Some(("baseMod", "skill(\"radius\", 10)"))
        );
        assert_eq!(directive("#mods"), Some(("mods", "")));
        assert_eq!(directive("name = \"Average # traps\","), None);
        assert_eq!(directive("x = #list"), Some(("list", "")));
    }

    #[test]
    fn skill_arguments_split_at_the_first_word_that_a_space_follows() {
        assert_eq!(skill_args("Fireball"), ("Fireball", "Fireball"));
        assert_eq!(
            skill_args("Melee Default Attack"),
            ("Melee", "Default Attack")
        );
        assert_eq!(skill_args("Foo_Bar Name"), ("Bar", "Name"));
        assert_eq!(skill_args("Foo "), ("Foo ", "Foo "));
    }

    #[test]
    fn flags_find_auto_as_a_word() {
        assert!(has_word("auto duration -melee", "auto"));
        assert!(!has_word("autoattack", "auto"));
    }

    #[test]
    fn flavour_lines_are_trimmed() {
        assert_eq!(
            clean_and_split(" a \"b\"\r\n\r\n c "),
            vec!["a \"b\"".to_owned(), "c".to_owned()]
        );
    }
}
