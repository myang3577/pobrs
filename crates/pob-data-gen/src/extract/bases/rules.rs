//! Base item selection rules ported from upstream `src/Export/Bases/*.txt` and Lua pattern
//! matching for `#baseMatch`.

use pob_core::Game;

const POE1_RULES: &str = include_str!("rules_poe1.txt");
const POE2_RULES: &str = include_str!("rules_poe2.txt");

/// One section (category file) of base item rules. Each section starts with a fresh state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RuleSection {
    pub(super) directives: Vec<Directive>,
}

/// One directive from a base item rule section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Directive {
    Type(String),
    SubType(Option<String>),
    InfluenceBaseTag(String),
    SocketLimit(u32),
    ForceShow(bool),
    ForceHide(bool),
    Base {
        id: String,
        display_name: Option<String>,
    },
    BaseMatch {
        column: String,
        pattern: String,
    },
}

/// Parses the embedded rule set of `game`.
pub(super) fn rules_for_game(game: Game) -> Result<Vec<RuleSection>, String> {
    let text = match game {
        Game::Poe1 => POE1_RULES,
        Game::Poe2 => POE2_RULES,
    };
    parse_rules(text)
}

fn parse_rules(text: &str) -> Result<Vec<RuleSection>, String> {
    let mut sections: Vec<RuleSection> = Vec::new();
    for (index, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("# ") {
            continue;
        }
        let Some(rest) = line.strip_prefix('#') else {
            return Err(format!("line {}: unexpected line '{line}'", index + 1));
        };
        let (name, args) = rest
            .split_once(' ')
            .map_or((rest, ""), |(cmd, arg)| (cmd, arg.trim()));
        if name == "section" {
            sections.push(RuleSection {
                directives: Vec::new(),
            });
            continue;
        }
        let directive =
            parse_directive(name, args).map_err(|err| format!("line {}: {err}", index + 1))?;
        let Some(section) = sections.last_mut() else {
            return Err(format!(
                "line {}: directive '#{name}' before any #section",
                index + 1
            ));
        };
        section.directives.push(directive);
    }
    Ok(sections)
}

fn parse_directive(name: &str, args: &str) -> Result<Directive, String> {
    match name {
        "type" => Ok(Directive::Type(args.to_owned())),
        "subType" => Ok(Directive::SubType(
            (!args.is_empty()).then(|| args.to_owned()),
        )),
        "influenceBaseTag" => Ok(Directive::InfluenceBaseTag(args.to_owned())),
        "socketLimit" => args
            .parse()
            .map(Directive::SocketLimit)
            .map_err(|err| format!("invalid #socketLimit '{args}': {err}")),
        "forceShow" => Ok(Directive::ForceShow(args == "true")),
        "forceHide" => Ok(Directive::ForceHide(args == "true")),
        "base" => {
            let (id, display_name) = match args.split_once(' ') {
                Some((id, rest)) if !rest.trim().is_empty() => {
                    (id.to_owned(), Some(rest.trim().to_owned()))
                }
                _ => (args.to_owned(), None),
            };
            Ok(Directive::Base { id, display_name })
        }
        "baseMatch" => {
            let mut parts = args.split_whitespace();
            let first = parts
                .next()
                .ok_or_else(|| "missing pattern for #baseMatch".to_owned())?;
            let (column, pattern) = match parts.next() {
                Some(second) => (first.to_owned(), second.to_owned()),
                None => ("Id".to_owned(), first.to_owned()),
            };
            Ok(Directive::BaseMatch { column, pattern })
        }
        other => Err(format!("unknown directive '#{other}'")),
    }
}

#[derive(Debug, Clone)]
enum Atom {
    Digit,
    Word,
    Any,
    Literal(u8),
    Class { negated: bool, bytes: Vec<u8> },
}

impl Atom {
    fn matches(&self, byte: u8) -> bool {
        match self {
            Self::Digit => byte.is_ascii_digit(),
            Self::Word => byte.is_ascii_alphanumeric(),
            Self::Any => true,
            Self::Literal(expected) => byte == *expected,
            Self::Class { negated, bytes } => bytes.contains(&byte) != *negated,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Quantifier {
    One,
    ZeroOrOne,
    ZeroOrMore,
    OneOrMore,
}

#[derive(Debug, Clone)]
struct Token {
    atom: Atom,
    quantifier: Quantifier,
}

struct CompiledPattern {
    anchor_start: bool,
    anchor_end: bool,
    tokens: Vec<Token>,
}

/// Matches a `#baseMatch` Lua pattern against `haystack`.
pub(super) fn matches_lua_pattern(haystack: &str, pattern: &str) -> Result<bool, String> {
    let compiled = compile_pattern(pattern)?;
    let bytes = haystack.as_bytes();
    if compiled.anchor_start {
        return Ok(match_at(bytes, 0, &compiled.tokens, compiled.anchor_end));
    }
    for start in 0..=bytes.len() {
        if match_at(bytes, start, &compiled.tokens, compiled.anchor_end) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn compile_pattern(pattern: &str) -> Result<CompiledPattern, String> {
    let mut bytes = pattern.as_bytes();
    let anchor_start = bytes.first() == Some(&b'^');
    if anchor_start {
        bytes = &bytes[1..];
    }
    let anchor_end = bytes.last() == Some(&b'$');
    if anchor_end {
        bytes = &bytes[..bytes.len() - 1];
    }
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let (atom, next) = parse_atom(bytes, i)?;
        i = next;
        let quantifier = match bytes.get(i) {
            Some(b'+') => {
                i += 1;
                Quantifier::OneOrMore
            }
            Some(b'*') => {
                i += 1;
                Quantifier::ZeroOrMore
            }
            Some(b'?') => {
                i += 1;
                Quantifier::ZeroOrOne
            }
            _ => Quantifier::One,
        };
        tokens.push(Token { atom, quantifier });
    }
    Ok(CompiledPattern {
        anchor_start,
        anchor_end,
        tokens,
    })
}

fn parse_atom(bytes: &[u8], start: usize) -> Result<(Atom, usize), String> {
    match bytes[start] {
        b'%' => {
            let escaped = *bytes
                .get(start + 1)
                .ok_or_else(|| "trailing '%' in Lua pattern".to_owned())?;
            let atom = match escaped {
                b'd' => Atom::Digit,
                b'w' => Atom::Word,
                other => Atom::Literal(other),
            };
            Ok((atom, start + 2))
        }
        b'.' => Ok((Atom::Any, start + 1)),
        b'[' => parse_class(bytes, start + 1),
        other => Ok((Atom::Literal(other), start + 1)),
    }
}

fn parse_class(bytes: &[u8], mut i: usize) -> Result<(Atom, usize), String> {
    let negated = bytes.get(i) == Some(&b'^');
    if negated {
        i += 1;
    }
    let mut set = Vec::new();
    while i < bytes.len() && bytes[i] != b']' {
        if bytes[i] == b'%' {
            let next = *bytes
                .get(i + 1)
                .ok_or_else(|| "unterminated '%' in character class".to_owned())?;
            push_escaped_class(&mut set, next);
            i += 2;
        } else if bytes.get(i + 1) == Some(&b'-') && bytes.get(i + 2).is_some_and(|&b| b != b']') {
            set.extend(bytes[i]..=bytes[i + 2]);
            i += 3;
        } else {
            set.push(bytes[i]);
            i += 1;
        }
    }
    if bytes.get(i) != Some(&b']') {
        return Err("unterminated '[' in Lua pattern".to_owned());
    }
    Ok((
        Atom::Class {
            negated,
            bytes: set,
        },
        i + 1,
    ))
}

fn push_escaped_class(set: &mut Vec<u8>, code: u8) {
    match code {
        b'd' => set.extend(b'0'..=b'9'),
        b'w' => {
            set.extend(b'0'..=b'9');
            set.extend(b'A'..=b'Z');
            set.extend(b'a'..=b'z');
        }
        other => set.push(other),
    }
}

fn match_at(bytes: &[u8], pos: usize, tokens: &[Token], anchor_end: bool) -> bool {
    let Some((first, rest)) = tokens.split_first() else {
        return !anchor_end || pos == bytes.len();
    };
    match first.quantifier {
        Quantifier::One => {
            bytes.get(pos).is_some_and(|&b| first.atom.matches(b))
                && match_at(bytes, pos + 1, rest, anchor_end)
        }
        Quantifier::ZeroOrOne => {
            (bytes.get(pos).is_some_and(|&b| first.atom.matches(b))
                && match_at(bytes, pos + 1, rest, anchor_end))
                || match_at(bytes, pos, rest, anchor_end)
        }
        Quantifier::ZeroOrMore => match_greedy(bytes, pos, 0, &first.atom, rest, anchor_end),
        Quantifier::OneOrMore => match_greedy(bytes, pos, 1, &first.atom, rest, anchor_end),
    }
}

fn match_greedy(
    bytes: &[u8],
    pos: usize,
    min: usize,
    atom: &Atom,
    rest: &[Token],
    anchor_end: bool,
) -> bool {
    let mut end = pos;
    while end < bytes.len() && atom.matches(bytes[end]) {
        end += 1;
    }
    for try_pos in (pos + min..=end).rev() {
        if match_at(bytes, try_pos, rest, anchor_end) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_rules_parse_for_both_games() -> Result<(), String> {
        let poe1 = rules_for_game(Game::Poe1)?;
        let poe2 = rules_for_game(Game::Poe2)?;
        assert_eq!(poe1.len(), 23);
        assert_eq!(poe2.len(), 33);
        Ok(())
    }

    #[test]
    fn matches_upstream_base_patterns() -> Result<(), String> {
        assert!(matches_lua_pattern(
            "Metadata/Items/Quivers/Quiver13",
            "Metadata/Items/Quivers/Quiver%d[0123]?$"
        )?);
        assert!(!matches_lua_pattern(
            "Metadata/Items/Quivers/Quiver14",
            "Metadata/Items/Quivers/Quiver%d[0123]?$"
        )?);
        assert!(matches_lua_pattern(
            "Metadata/Items/Weapons/OneHandWeapons/Wands/WandM3",
            "Metadata/Items/Weapons/OneHandWeapons/Wands/Wand[EKM]?%d+"
        )?);
        assert!(matches_lua_pattern(
            "Metadata/Items/Weapons/OneHandWeapons/Wands/Wand12",
            "Metadata/Items/Weapons/OneHandWeapons/Wands/Wand[EKM]?%d+"
        )?);
        assert!(!matches_lua_pattern(
            "Metadata/Items/Weapons/OneHandWeapons/Wands/WandAtlas1",
            "Metadata/Items/Weapons/OneHandWeapons/Wands/Wand[EKM]?%d+"
        )?);
        Ok(())
    }
}
