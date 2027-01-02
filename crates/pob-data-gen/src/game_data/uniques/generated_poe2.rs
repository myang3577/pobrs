//! Programmatically generated `PoE` 2 unique items (`Data/Uniques/Special/Generated.lua`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::mods::{ModEntry, ModsFile};
use super::text::UniqueSource;
use crate::game_data::{GemDef, SkillDef, SkillOrigin};
use crate::tree::{NodeKind, PassiveTreeData};

const EXCLUDED_PRISM_GEMS: &[&str] = &["Detonate Minion", "Rhoa Mount"];

const LOREWEAVE_BASE_MODS: &[&str] = &[
    "UniqueAddedPhysicalDamage1BigRange",
    "UniqueIncreasedAccuracy1BigRange",
    "UniqueIncreasedMana2BigRange",
    "UniqueItemFoundRarityIncrease6BigRange",
    "UniqueAdditionalGemQuality1BigRange",
    "UniqueIncreasedCastSpeed2BigRange",
    "UniqueMaximumResistancesOverride1BigRange",
];

/// Modifiers with the prefix of Grip of Kulemak that the ring does not roll.
const EXCLUDED_KULEMAK_MODS: &[&str] = &[
    "PassageUniqueAmanamuReducedMovementPenalty",
    "PassageUniqueKurgalAbyssalWastingVolatility",
    "PassageUniqueAmanamuYouAndAllyCooldownPresence",
    "PassageUniqueAmanamuFasterCursedActivation",
    "PassageUniqueKurgalManaRegenWhileSurrounded",
    "PassageUniqueKurgalMetaSkillsGenerateIncreasedEnergy",
    "PassageUniqueKurgalTriggeredSkillsDealIncreasedDamage",
    "PassageUniqueKurgalAbyssalWastingAccuracyRatingPlusPercent",
    "PassageUniqueUlamanLifeRegenWhileSurrounded",
    "PassageUniqueUlamanYouAndAllyAccuracyRatingPercent",
    "PassageUniqueKurgalAbyssalWastingInstantManaLeechPercent",
    "PassageUniqueUlamanAbyssalWastingInstantLifeLeechPercent",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeystonesConfig {
    excluded_item_keystones: Vec<String>,
    keystones: Vec<String>,
}

/// Builds all 8 generated `PoE` 2 unique item texts in exact upstream order.
pub(super) fn build_poe2_generated(
    special_dir: &Path,
    gems: &[GemDef],
    skills: &[SkillDef],
    mods: &ModsFile,
    tree: &PassiveTreeData,
) -> Result<Vec<UniqueSource>, String> {
    let ks_path = special_dir.join("keystones.toml");
    let ks_text = fs::read_to_string(&ks_path)
        .map_err(|err| format!("failed to read {}: {err}", ks_path.display()))?;
    let ks_cfg: KeystonesConfig = toml::from_str(&ks_text)
        .map_err(|err| format!("invalid TOML in {}: {err}", ks_path.display()))?;
    let item_keystones: Vec<&str> = ks_cfg
        .keystones
        .iter()
        .filter(|ks| !ks_cfg.excluded_item_keystones.contains(ks))
        .map(String::as_str)
        .collect();

    let exclusive = mods.pool("ModItemExclusive")?;
    let veiled = mods.pool("ModVeiled")?;
    let skills_by_id: BTreeMap<&str, &SkillDef> = skills
        .iter()
        .map(|skill| (skill.id.as_str(), skill))
        .collect();

    Ok([
        build_against_the_darkness(exclusive),
        build_from_nothing(&item_keystones),
        build_prism_of_belief(gems, &skills_by_id)?,
        build_megalomaniac(tree),
        build_flesh_crucible(&item_keystones, exclusive),
        build_grip_of_kulemak(exclusive),
        build_heart_of_the_well(veiled),
        build_loreweave(exclusive),
    ]
    .into_iter()
    .map(|raw| UniqueSource::new(file!(), raw))
    .collect())
}

/// Inserts a space between `[a-z]` and `[A-Z]` (matching Lua `gsub("([a-z])([A-Z])", "%1 %2")`).
fn split_camel(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut prev: Option<char> = None;
    for ch in text.chars() {
        if prev.is_some_and(|p| p.is_ascii_lowercase()) && ch.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(ch);
        prev = Some(ch);
    }
    out
}

/// Ports Lua camelCase + digit/letter separation used by Grip of Kulemak, Heart of the Well, and
/// Loreweave.
fn split_camel_and_digits(text: &str) -> String {
    let step1 = split_camel(text);
    let step2 = space_digits_before_alpha(&step1);
    space_alpha_before_digits(&step2)
}

/// Ports Lua `gsub("(%d+)([A-Za-z])", " %1 %2")`.
fn space_digits_before_alpha(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 4);
    let mut rest = input;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            out.push_str(&rest[..digits]);
            rest = &rest[digits..];
            if let Some(first) = rest.chars().next().filter(char::is_ascii_alphabetic) {
                let start = out.len() - digits;
                out.insert(start, ' ');
                out.push(' ');
                out.push(first);
                rest = &rest[first.len_utf8()..];
            }
            continue;
        }
        let non_digits = rest.bytes().take_while(|b| !b.is_ascii_digit()).count();
        out.push_str(&rest[..non_digits]);
        rest = &rest[non_digits..];
    }
    out
}

/// Ports Lua `gsub("([A-Za-z])(%d+)", "%1 %2")`.
fn space_alpha_before_digits(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 4);
    let mut prev: Option<char> = None;
    for ch in input.chars() {
        if prev.is_some_and(|p| p.is_ascii_alphabetic()) && ch.is_ascii_digit() {
            out.push(' ');
        }
        out.push(ch);
        prev = Some(ch);
    }
    out
}

fn collect_prefixed_mods<'a>(
    pool: &'a BTreeMap<String, ModEntry>,
    prefix: &str,
    format_name: impl Fn(&str) -> String,
) -> Vec<(String, &'a ModEntry)> {
    let mut entries: Vec<(String, &'a ModEntry)> = pool
        .iter()
        .filter_map(|(mod_id, entry)| {
            let suffix = mod_id.strip_prefix(prefix)?;
            (!suffix.is_empty()).then(|| (format_name(suffix), entry))
        })
        .collect();
    entries.sort_by(|(a, _), (b, _)| a.cmp(b));
    entries
}

fn append_variant_names(lines: &mut Vec<String>, entries: &[(String, &ModEntry)]) {
    for (name, _) in entries {
        lines.push(format!("Variant: {name}"));
    }
}

fn build_against_the_darkness(exclusive: &BTreeMap<String, ModEntry>) -> String {
    let mut entries: Vec<(String, &ModEntry)> = exclusive
        .iter()
        .filter_map(|(mod_id, entry)| {
            let suffix = mod_id.strip_prefix("UniqueJewelRadius")?;
            (!suffix.is_empty() && entry.node_type.is_some())
                .then(|| (split_camel(suffix).replace("Strenth", "Strength"), entry))
        })
        .collect();
    entries.sort_by(|(a, _), (b, _)| a.cmp(b));

    let mut lines = vec![
        "Against the Darkness".to_owned(),
        "Time-Lost Diamond".to_owned(),
        "Source: Drops from unique{Zarokh, the Temporal}".to_owned(),
        "Limited to: 1".to_owned(),
        "Has Alt Variant: true".to_owned(),
    ];
    append_variant_names(&mut lines, &entries);
    // Upstream takes `#against` here (5 header lines + variant count).
    let variant_count = lines.len();
    lines.push("Selected Variant: 1".to_owned());
    lines.push("Selected Alt Variant: 2".to_owned());
    lines.push("Radius: Small".to_owned());
    lines.push("Implicits: 0".to_owned());
    for (idx, (_, entry)) in entries.iter().enumerate() {
        let prefix = if entry.node_type == Some(1) {
            "Small Passive Skills in Radius also grant "
        } else {
            "Notable Passive Skills in Radius also grant "
        };
        if let Some(first) = entry.lines.first() {
            lines.push(format!(
                "{{variant:{},{variant_count}}}{prefix}{first}",
                idx + 1
            ));
        }
    }
    lines.join("\n")
}

fn build_from_nothing(keystones: &[&str]) -> String {
    let mut lines = vec![
        "From Nothing".to_owned(),
        "Diamond".to_owned(),
        "Source: Drops from unique{The King in the Mists} in normal{Crux of Nothingness}"
            .to_owned(),
        "Limited to: 1".to_owned(),
        "Radius: Small".to_owned(),
    ];
    for &name in keystones {
        lines.push(format!("Variant: {name}"));
    }
    lines.push("Variant: Everything (QoL Test Variant)".to_owned());
    let all_idx = keystones.len() + 1;
    for (idx, &name) in keystones.iter().enumerate() {
        lines.push(format!(
            "{{variant:{},{all_idx}}}Passives in radius of {name} can be Allocated without being connected to your tree",
            idx + 1
        ));
    }
    lines.push("Corrupted".to_owned());
    lines.join("\n")
}

fn build_prism_of_belief(
    gems: &[GemDef],
    skills_by_id: &BTreeMap<&str, &SkillDef>,
) -> Result<String, String> {
    let mut names: Vec<String> = Vec::new();
    for gem in gems {
        let skill = skills_by_id
            .get(gem.granted_effect_id.as_str())
            .ok_or_else(|| {
                format!(
                    "Prism of Belief gem {} missing skill {}",
                    gem.id, gem.granted_effect_id
                )
            })?;
        let is_support = gem.tags.iter().any(|t| t == "support");
        if !is_support
            && !EXCLUDED_PRISM_GEMS.contains(&gem.name.as_str())
            && !skill.hidden
            && skill.origin == SkillOrigin::Gem
        {
            let display = gem
                .name
                .replace("Spectre: {0}", "Summon Spectre")
                .replace("Companion: {0}", "Tamed Companion");
            names.push(display);
        }
    }
    names.sort();

    let mut lines = vec![
        "Prism of Belief".to_owned(),
        "Diamond".to_owned(),
        "Source: Drops from unique{Arbiter of Ash} in normal{The Burning Monolith}".to_owned(),
        "Limited to: 1".to_owned(),
    ];
    for name in &names {
        lines.push(format!("Variant: {name}"));
    }
    for (idx, name) in names.iter().enumerate() {
        lines.push(format!(
            "{{variant:{}}}+(1-3) to Level of all {name} Skills",
            idx + 1
        ));
    }
    lines.push("Corrupted".to_owned());
    Ok(lines.join("\n"))
}

fn build_megalomaniac(tree: &PassiveTreeData) -> String {
    let mut notables: Vec<&str> = tree
        .nodes
        .iter()
        .filter(|node| node.kind == NodeKind::Notable && !node.recipe.is_empty())
        .map(|node| node.name.as_str())
        .collect();
    notables.sort_unstable();

    let mut lines = vec![
        "Megalomaniac".to_owned(),
        "Diamond".to_owned(),
        "Source: Drops from unique{Kosis, The Revelation}".to_owned(),
        "Limited to: 1".to_owned(),
        "Has Alt Variant: true".to_owned(),
        "Has Alt Variant Two: true".to_owned(),
    ];
    for &name in &notables {
        lines.push(format!("Variant: {name}"));
    }
    lines.push("Selected Variant: 1".to_owned());
    lines.push("Selected Alt Variant: 2".to_owned());
    lines.push("Selected Alt Variant: 3".to_owned());
    lines.push(format!("Implicits: {}", notables.len()));
    for (idx, &name) in notables.iter().enumerate() {
        lines.push(format!(
            "{{variant:{}}}{{enchant}}Allocates {name}",
            idx + 1
        ));
    }
    lines.push("Corrupted".to_owned());
    lines.join("\n")
}

fn build_flesh_crucible(keystones: &[&str], exclusive: &BTreeMap<String, ModEntry>) -> String {
    let mut mods: Vec<String> = keystones.iter().map(|ks| (*ks).to_owned()).collect();
    for (mod_id, entry) in exclusive {
        if mod_id.starts_with("UniqueVivisectionPrice")
            && let Some(first) = entry.lines.first()
        {
            mods.push(first.clone());
        }
    }
    mods.sort();

    let mut lines = vec![
        "Flesh Crucible".to_owned(),
        "Diamond".to_owned(),
        "Source: Drops from unique{Atziri's Vault} in normal{Vaal Temple}".to_owned(),
        "Limited to: 1".to_owned(),
        "Has Alt Variant: true".to_owned(),
    ];
    for name in &mods {
        lines.push(format!("Variant: {name}"));
    }
    lines.push("Selected Variant: 1".to_owned());
    lines.push("Selected Alt Variant: 25".to_owned());
    for (idx, text) in mods.iter().enumerate() {
        lines.push(format!("{{variant:{}}}{text}", idx + 1));
    }
    lines.push("Corrupted".to_owned());
    lines.join("\n")
}

fn append_selected_variants(lines: &mut Vec<String>, selected: &[usize]) {
    const LABELS: [&str; 4] = [
        "Selected Variant",
        "Selected Alt Variant",
        "Selected Alt Variant Two",
        "Selected Alt Variant Three",
    ];
    for (label, value) in LABELS.iter().zip(selected) {
        lines.push(format!("{label}: {value}"));
    }
}

fn build_grip_of_kulemak(exclusive: &BTreeMap<String, ModEntry>) -> String {
    let rolled: BTreeMap<String, ModEntry> = exclusive
        .iter()
        .filter(|(mod_id, _)| !EXCLUDED_KULEMAK_MODS.contains(&mod_id.as_str()))
        .map(|(mod_id, entry)| (mod_id.clone(), entry.clone()))
        .collect();
    let entries = collect_prefixed_mods(&rolled, "PassageUnique", split_camel_and_digits);
    let mut lines = vec![
        "Grip of Kulemak".to_owned(),
        "Abyssal Signet".to_owned(),
        "League: Rise of the Abyssal".to_owned(),
        "Has Alt Variant: true".to_owned(),
        "Has Alt Variant Two: true".to_owned(),
        "Has Alt Variant Three: true".to_owned(),
    ];
    append_variant_names(&mut lines, &entries);
    append_selected_variants(&mut lines, &[1, 2, 3, 4]);
    lines.push("Implicits: 1".to_owned());
    lines.push("Inflict Abyssal Wasting on Hit".to_owned());
    for (idx, (_, entry)) in entries.iter().enumerate() {
        for line in &entry.lines {
            lines.push(format!("{{variant:{}}}{line}", idx + 1));
        }
    }
    lines.join("\n")
}

fn build_heart_of_the_well(veiled: &BTreeMap<String, ModEntry>) -> String {
    let entries = collect_prefixed_mods(veiled, "UniqueHeart", |suffix| {
        split_camel_and_digits(suffix)
            .replace("Gained As Lightning", "__TEMP_LIGHTNING__")
            .replace("Gained As Chaos", "Gained As Lightning")
            .replace("Gained As Cold", "Gained As Chaos")
            .replace("__TEMP_LIGHTNING__", "Gained As Cold")
    });
    let mut lines = vec![
        "Heart of the Well".to_owned(),
        "Diamond".to_owned(),
        "League: Rise of the Abyssal".to_owned(),
        "Limited to: 1".to_owned(),
        "Has Alt Variant: true".to_owned(),
        "Has Alt Variant Two: true".to_owned(),
        "Has Alt Variant Three: true".to_owned(),
    ];
    append_variant_names(&mut lines, &entries);
    append_selected_variants(&mut lines, &[1, 2, 40, 41]);
    for (idx, (_, entry)) in entries.iter().enumerate() {
        if let Some(first) = entry.lines.first() {
            lines.push(format!("{{variant:{}}}{{desecrated}}{first}", idx + 1));
        }
    }
    lines.join("\n")
}

fn build_loreweave(exclusive: &BTreeMap<String, ModEntry>) -> String {
    let entries = collect_prefixed_mods(exclusive, "UniqueLoreweave", split_camel_and_digits);
    let mut lines = vec![
        "Loreweave".to_owned(),
        "Ornate Ringmail".to_owned(),
        "League: Runes of Aldur".to_owned(),
        "Has Alt Variant: true".to_owned(),
        "Has Alt Variant Two: true".to_owned(),
    ];
    append_variant_names(&mut lines, &entries);
    append_selected_variants(&mut lines, &[22, 44, 66]);
    for &mod_id in LOREWEAVE_BASE_MODS {
        if let Some(entry) = exclusive.get(mod_id)
            && let Some(first) = entry.lines.first()
        {
            lines.push(first.clone());
        }
    }
    for (idx, (_, entry)) in entries.iter().enumerate() {
        if let Some(first) = entry.lines.first() {
            lines.push(format!("{{variant:{}}}{first}", idx + 1));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grip_of_kulemak_does_not_list_the_modifiers_it_cannot_roll() {
        let entry = |line: &str| ModEntry {
            lines: vec![line.to_owned()],
            stat_order: vec![1.0],
            ..ModEntry::default()
        };
        let text = build_grip_of_kulemak(&BTreeMap::from([
            (
                "PassageUniqueKurgalMetaSkillsGenerateIncreasedEnergy".to_owned(),
                entry("Meta Skills gain 20% increased Energy"),
            ),
            (
                "PassageUniqueKurgalSpellDamage".to_owned(),
                entry("20% increased Spell Damage"),
            ),
        ]));
        assert!(
            text.contains("{variant:1}20% increased Spell Damage"),
            "{text}"
        );
        assert!(!text.contains("Meta Skills"), "{text}");
    }
}
