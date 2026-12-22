//! Alias table construction, disambiguation, and generic-word filtering.
//!
//! Candidate aliases come from each player-facing keyword's canonical `Name` and from `[Id]` /
//! `[Id|Label]` links in English client text. Non-player keywords (`Monster*`, `Conquerors*`)
//! receive aliases only when player-facing text links to them with that label. A canonical `Name`
//! match gets precedence before link counts when that keyword has player links for the label,
//! when no candidate has player links, or when the label is multi-word; otherwise link counts in
//! player-facing text decide. Labels pointing to a narrower or unrelated definition and
//! format-placeholder labels are dropped.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::KeywordEntry;

// Bare single words that link to a narrower or unrelated definition (for example `[Hit|Damage]`,
// `[SkillSpeed|Skill]`, `[DetonationTime|detonate]`). Multi-word phrases (such as `"armour break"`,
// `"life leech"`, `"detonation time"`) stay in `aliases`.
const GENERIC_LABELS: &[&str] = &[
    // Core PoE / prose words linked in context to narrow or unrelated mechanics.
    "activate",
    "activated",
    "activates",
    "avoided",
    "basic",
    "break",
    "breaking",
    "breaks",
    "broken",
    "cast",
    "category",
    "condition",
    "conditional",
    "connected",
    "content",
    "damage",
    "detonate",
    "duration",
    "effect",
    "effectiveness",
    "extra",
    "faster",
    "fully",
    "gain",
    "gained",
    "gaining",
    "gains",
    "ground",
    "ignore",
    "inflicted",
    "inflicts",
    "item",
    "killed",
    "killing",
    "leeched",
    "leeches",
    "life",
    "load",
    "lose",
    "loss",
    "lost",
    "mana",
    "matching",
    "max",
    "maximum",
    "mirage",
    "modifier",
    "modifiers",
    "monster",
    "natural",
    "normal",
    "raised",
    "release",
    "remote",
    "reveal",
    "revealed",
    "skill",
    "slower",
    "small",
    "soul",
    "spread",
    "spreading",
    "spreads",
    "stage",
    "staged",
    "stages",
    "support",
    "temporary",
    "total",
    "travel",
    "twice",
    "type",
    "types",
    "upfront",
    "weapon",
    "weapon's",
    "weapons",
    // Generic colours, materials, gems, and terrain words linked to specific endgame/item rows.
    "blue",
    "bone",
    "cities",
    "city",
    "copper",
    "desert",
    "diamond",
    "emerald",
    "forest",
    "grass",
    "ice",
    "iron",
    "key",
    "keys",
    "mountain",
    "ocean",
    "purple",
    "red",
    "ruby",
    "sapphire",
    "stone",
    "swamp",
    "water",
    // Generic adjectives/nouns from endgame, map, Conqueror, or single-unique links.
    "abandoned",
    "adjacent",
    "aligned",
    "blunt",
    "compound",
    "deadly",
    "difficulty",
    "exceptional",
    "extract",
    "extracted",
    "extracting",
    "extracts",
    "historic",
    "inspired",
    "invaded",
    "invigorated",
    "missions",
    "powerful",
    "reversing",
    "shards",
    "splinter",
    "standards",
    "supplies",
    "surprise",
    "surprised",
    "sustain",
    "sustained",
    "upgraded",
    "upgrades",
];

/// Accumulates canonical names and client link frequencies for alias resolution.
#[derive(Default)]
pub(super) struct AliasCollector {
    /// Candidate keyword IDs per lowercase label, with `(player_links, monster_links)`.
    candidates: BTreeMap<String, BTreeMap<String, (usize, usize)>>,
    /// Canonical lowercase `Name` -> keyword IDs.
    canonical_names: BTreeMap<String, BTreeSet<String>>,
}

/// Resolved alias table plus the sorted list of candidate labels that were dropped.
pub(super) struct BuiltAliases {
    /// Final lowercase surface text -> `KeywordPopups.Id` map.
    pub(super) aliases: BTreeMap<String, String>,
    /// Candidate labels dropped by the placeholder or generic-word rules.
    pub(super) dropped_labels: Vec<String>,
}

impl AliasCollector {
    /// Registers each exported player-facing keyword's canonical `Name`.
    ///
    /// Non-player keywords (`Monster*`, `Conquerors*`) do not register their canonical `Name`;
    /// they receive aliases only when player-facing text links to them with that label.
    pub(super) fn record_canonical_names(&mut self, keywords: &BTreeMap<String, KeywordEntry>) {
        for (id, entry) in keywords {
            if is_non_player_id(id) {
                continue;
            }
            let label = normalize_label(&entry.name);
            if label.is_empty() {
                continue;
            }
            self.canonical_names
                .entry(label.clone())
                .or_default()
                .insert(id.clone());
            self.candidates
                .entry(label)
                .or_default()
                .entry(id.clone())
                .or_insert((0, 0));
        }
    }

    /// Records one `[Id]` / `[Id|Label]` link occurrence.
    pub(super) fn record_link(&mut self, id: &str, raw_label: &str, player_facing: bool) {
        let label = normalize_label(raw_label);
        if label.is_empty() {
            return;
        }
        let counts = self
            .candidates
            .entry(label)
            .or_default()
            .entry(id.to_owned())
            .or_insert((0, 0));
        if player_facing {
            counts.0 += 1;
        } else {
            counts.1 += 1;
        }
    }

    /// Resolves all collected candidates into the final alias map and dropped label list.
    pub(super) fn build(self) -> BuiltAliases {
        let mut aliases = BTreeMap::new();
        let mut dropped_labels = Vec::new();
        for (label, candidates) in self.candidates {
            let canonical_for_label = self.canonical_names.get(&label);
            let Some(winner) = resolve_winner(&label, &candidates, canonical_for_label) else {
                continue;
            };
            if should_drop_label(&label) {
                dropped_labels.push(label);
                continue;
            }
            aliases.insert(label, winner);
        }
        BuiltAliases {
            aliases,
            dropped_labels,
        }
    }
}

/// Normalizes a surface label to trimmed lowercase.
fn normalize_label(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

/// Drops empty labels, `.csd` format-placeholder labels (`{0}`), and [`GENERIC_LABELS`].
pub(super) fn should_drop_label(label: &str) -> bool {
    label.is_empty()
        || label.contains('{')
        || label.contains('}')
        || GENERIC_LABELS.contains(&label)
}

/// Returns whether `id` belongs to a monster-modifier or Conqueror-troop definition rather than a
/// core player mechanic.
pub(super) fn is_non_player_id(id: &str) -> bool {
    id.starts_with("Monster") || id.starts_with("Conquerors")
}

/// Picks the winning keyword ID for `label` according to the disambiguation rules.
///
/// Non-player IDs are eligible only when player-facing text links to them with `label`.
/// Precedence: qualifying canonical `Name` match (exported player keywords only), player-facing
/// links, monster-only links, non-monster/non-Conqueror IDs, exact `Id` match, alphabetical `Id`.
fn resolve_winner(
    label: &str,
    candidates: &BTreeMap<String, (usize, usize)>,
    canonical_for_label: Option<&BTreeSet<String>>,
) -> Option<String> {
    let any_player_links = candidates.values().any(|(player, _)| *player > 0);
    let is_multi_word = label.contains(' ');
    candidates
        .iter()
        .filter(|(id, (player_links, _))| !is_non_player_id(id) || *player_links > 0)
        .max_by_key(|&(id, &(player_links, monster_links))| {
            let is_canonical = canonical_for_label.is_some_and(|ids| ids.contains(id.as_str()));
            // Unlinked single-word homonyms (like Incursion `Power` or map-boss `Empowerment`)
            // must not override player-linked definitions; multi-word canonical names stay exact.
            let canonical_priority =
                is_canonical && (player_links > 0 || !any_player_links || is_multi_word);
            (
                canonical_priority,
                player_links,
                monster_links,
                !is_non_player_id(id),
                id.eq_ignore_ascii_case(label),
                Reverse(id.as_str()),
            )
        })
        .map(|(id, _)| id.clone())
}
