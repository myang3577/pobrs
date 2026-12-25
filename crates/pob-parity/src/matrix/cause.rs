//! Why a case fails.

use std::collections::{BTreeMap, BTreeSet};

use pob_build::GameData;
use pob_data_gen::tree::PassiveTreeData;

use super::case::{Change, Matrix, MatrixCase};
use super::evaluate::Outcome;

/// Cause of a failing case.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Cause {
    /// The engine does not parse these wordings.
    NotParsed(Vec<String>),
    /// The engine rejects the build.
    Error(String),
    /// The engine calculates these keys with a different result.
    Differ(Vec<String>),
}

/// Replaces each number of a line with `#`, and a range such as `(10-20)` with one `#`.
fn wording(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_ascii_digit() {
            out.push(c);
            continue;
        }
        out.push('#');
        let mut has_dot = false;
        while let Some(&next) = chars.peek() {
            if !next.is_ascii_digit() && (next != '.' || has_dot) {
                break;
            }
            has_dot |= next == '.';
            chars.next();
        }
    }
    out.replace("(#-#)", "#")
        .replace("(-#--#)", "-#")
        .replace("(-#-#)", "#")
}

/// Text after the `{...}` tags of an item line, or `None` for a line of another variant.
pub(crate) fn item_line<'a>(line: &'a str, variant: Option<&str>) -> Option<&'a str> {
    let mut rest = line;
    while let Some((tag, after)) = rest.strip_prefix('{').and_then(|r| r.split_once('}')) {
        if let (Some(list), Some(variant)) = (tag.strip_prefix("variant:"), variant)
            && !list.split(',').any(|entry| entry == variant)
        {
            return None;
        }
        rest = after;
    }
    Some(rest)
}

fn item_lines(text: &str) -> Vec<String> {
    let variant = text
        .lines()
        .find_map(|line| line.strip_prefix("Selected Variant: "));
    text.lines()
        .filter_map(|line| item_line(line.trim(), variant))
        .map(|line| {
            line.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&")
        })
        .collect()
}

/// Stat lines of the nodes, the chosen variants, and the mastery effects of a `<Spec>` element.
fn tree_lines(text: &str, tree: &PassiveTreeData) -> Vec<String> {
    let Ok(doc) = roxmltree::Document::parse(text.trim()) else {
        return Vec::new();
    };
    let spec = doc.root_element();
    let variants: Vec<(u32, u32)> = spec
        .descendants()
        .filter(|element| element.has_tag_name("VariantOverride"))
        .filter_map(|element| {
            let number = |name| element.attribute(name)?.parse().ok();
            Some((number("nodeId")?, number("effectId")?))
        })
        .collect();
    let node_lines = spec
        .attribute("nodes")
        .unwrap_or_default()
        .split(',')
        .filter_map(|id| tree.node(id.parse().ok()?))
        .flat_map(|node| {
            let variant = variants
                .iter()
                .find(|(id, _)| *id == node.id)
                .and_then(|&(_, effect)| node.variant(effect));
            variant.map_or(&node.stats, |variant| &variant.stats).iter()
        });
    let effect = spec
        .attribute("masteryEffects")
        .unwrap_or_default()
        .trim_end_matches('}')
        .rsplit(',')
        .next()
        .and_then(|id| tree.mastery_effect_stats(id.parse().ok()?))
        .unwrap_or_default();
    node_lines
        .chain(effect)
        .flat_map(|stat| stat.lines())
        .map(str::to_owned)
        .collect()
}

/// Whether the engine reads a rolled modifier line in full.
pub(crate) fn is_parsed(parser: &pob_build::GameModParser, line: &str) -> bool {
    match parser {
        pob_build::GameModParser::Poe1(parser) => {
            let parsed = parser.parse_cached(line);
            parsed.is_complete() && !parsed.mods.is_empty()
        }
        // The engine reads these lines outside the modifier parser.
        pob_build::GameModParser::Poe2(_) if line.starts_with("Grants Skill: ") => true,
        pob_build::GameModParser::Poe2(parser) => parser.parse_shared(line).is_complete(),
    }
}

/// Finds the causes of failing cases.
pub(super) struct Causes<'a> {
    game_data: &'a GameData,
    /// Wordings that upstream parses and the engine does not.
    unparsed: BTreeSet<String>,
}

impl<'a> Causes<'a> {
    /// Checks every line of the `mods` cases.
    pub(super) fn new(matrix: &Matrix, game_data: &'a GameData) -> Self {
        let unparsed = matrix
            .cases
            .iter()
            .filter(|case| {
                case.line
                    .as_ref()
                    .is_some_and(|line| !is_parsed(&game_data.mod_parser, line))
            })
            .map(|case| case.name().to_owned())
            .collect();
        Self {
            game_data,
            unparsed,
        }
    }

    fn unparsed_wordings(&self, case: &MatrixCase) -> Vec<String> {
        if case.line.is_some() {
            return self
                .unparsed
                .get(case.name())
                .cloned()
                .into_iter()
                .collect();
        }
        // The text that an edit puts in is item text, or XML that has no wording of a line.
        let edited = match &case.change {
            Change::Edits(edits) => edits.iter().map(|edit| edit.replace.as_str()).collect(),
            Change::Regions(_) => Vec::new(),
        };
        let wordings: BTreeSet<String> = case
            .regions()
            .flat_map(|(region, text)| match region {
                "Tree" => tree_lines(text, &self.game_data.tree),
                _ if text.contains("<Item ") => item_lines(text),
                _ => Vec::new(),
            })
            .chain(edited.into_iter().flat_map(item_lines))
            .map(|line| wording(&line))
            .filter(|wording| self.unparsed.contains(wording))
            .collect();
        wordings.into_iter().collect()
    }

    /// Returns the cause of a case, or `None` for a case that does not fail.
    pub(super) fn of(&self, case: &MatrixCase, outcome: &Outcome) -> Option<Cause> {
        if !outcome.failed() {
            return None;
        }
        let wordings = self.unparsed_wordings(case);
        if !wordings.is_empty() {
            return Some(Cause::NotParsed(wordings));
        }
        match outcome {
            Outcome::Differ(mismatches) => Some(Cause::Differ(
                mismatches.iter().map(|m| m.key.clone()).collect(),
            )),
            Outcome::Error(message) => Some(Cause::Error(message.clone())),
            Outcome::Pass | Outcome::Uncompared => None,
        }
    }
}

/// Returns the IDs of the failing cases of each cause.
pub(super) fn group(
    causes: &Causes<'_>,
    matrix: &Matrix,
    outcomes: &[Outcome],
) -> BTreeMap<Cause, Vec<String>> {
    let mut groups: BTreeMap<Cause, Vec<String>> = BTreeMap::new();
    for (case, outcome) in matrix.cases.iter().zip(outcomes) {
        if let Some(cause) = causes.of(case, outcome) {
            groups.entry(cause).or_default().push(case.id.clone());
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_numbers_and_ranges() {
        assert_eq!(
            wording("+(10-20)% to Fire Resistance"),
            "+#% to Fire Resistance"
        );
        assert_eq!(wording("Adds 1.5 to (2-3) Damage."), "Adds # to # Damage.");
        assert_eq!(wording("(-10--5)% to X"), "-#% to X");
    }

    #[test]
    fn finds_lines_that_the_engine_does_not_parse() {
        for game in [pob_core::Game::Poe1, pob_core::Game::Poe2] {
            let parser = pob_build::GameModParser::empty(game);
            assert!(is_parsed(&parser, "+10 to Strength"));
            assert!(!is_parsed(&parser, "Unknown text"));
        }
        let poe2 = pob_build::GameModParser::empty(pob_core::Game::Poe2);
        assert!(is_parsed(&poe2, "Grants Skill: Level 5 Blink"));
    }

    #[test]
    fn reads_the_lines_of_the_chosen_variant() -> Result<(), serde_json::Error> {
        let node = |id: u32, variants: serde_json::Value| {
            serde_json::json!({
                "id": id, "name": format!("Node {id}"), "kind": "notable", "stats": [format!("Node {id}")],
                "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                "out_edges": [], "in_edges": [], "grant_passive_points": 0, "variants": variants
            })
        };
        let tree: PassiveTreeData = serde_json::from_value(serde_json::json!({
            "game": "poe2", "tree_version": "1_0", "upstream_commit": "t", "groups": [],
            "classes": [], "mastery_effects": {},
            "nodes": [
                node(1, serde_json::json!([])),
                node(2, serde_json::json!([{"effect_id": 7, "name": "Seven", "stats": ["Seven"]}])),
            ]
        }))?;
        let spec = |overrides: &str| format!(r#"<Spec nodes="1,2">{overrides}</Spec>"#);
        assert_eq!(tree_lines(&spec(""), &tree), ["Node 1", "Node 2"]);
        let chosen = spec(r#"<Overrides><VariantOverride nodeId="2" effectId="7"/></Overrides>"#);
        assert_eq!(tree_lines(&chosen, &tree), ["Node 1", "Seven"]);
        Ok(())
    }

    #[test]
    fn keeps_item_lines_of_the_selected_variant() {
        let text = "<Item id=\"1\">\nSelected Variant: 2\n{variant:1}Old\n\
                    {variant:2,3}{range:0.5}New &lt;1&gt;\nCommon\n</Item>";
        let lines = item_lines(text);
        assert!(lines.contains(&"New <1>".to_owned()));
        assert!(lines.contains(&"Common".to_owned()));
        assert!(!lines.contains(&"Old".to_owned()));
    }
}
