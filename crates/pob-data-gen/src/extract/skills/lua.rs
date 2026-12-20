//! The Lua text rules of the skill export: how upstream writes numbers and strings, and the Lua
//! patterns that read the directive arguments.

use pob_core::build_xml::lua_tostring;

use crate::extract::descriptions::csd_line::escape_ggg_string;

/// A number as `file:write` and `tostring` write it (`%.14g`).
pub(super) fn num(value: f64) -> String {
    lua_tostring(value)
}

/// Lua `a ~= b` for the numbers of the game tables, which are never `NaN`.
pub(super) fn differs(a: f64, b: f64) -> bool {
    (a - b).abs() > 0.0
}

/// A description as the export writes it:
/// `escapeGGGString(text:gsub('"','\\"'):gsub('\r',''):gsub('\n','\\n'))`.
pub(super) fn description(text: &str) -> String {
    escape_ggg_string(
        &text
            .replace('"', "\\\"")
            .replace('\r', "")
            .replace('\n', "\\n"),
    )
}

/// `cleanAndSplit` of the export (also in upstream's flavour text exporter): the trimmed
/// non-empty lines, with quotes escaped.
pub(super) fn clean_and_split(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split('\n')
        .map(|line| line.trim_matches(is_lua_space))
        .filter(|line| !line.is_empty())
        .map(|line| line.replace('"', "\\\""))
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
    fn flavour_lines_are_trimmed_and_quoted() {
        assert_eq!(
            clean_and_split(" a \"b\"\r\n\r\n c "),
            vec!["a \\\"b\\\"".to_owned(), "c".to_owned()]
        );
    }
}
