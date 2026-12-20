//! Programmatically generated `PoE` 1 unique items (`Data/Uniques/Special/Generated.lua`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use pob_core::Game;

use super::mods::{ModEntry, ModsFile};
use super::text::{UniqueSource, read_item_blocks};
use super::watchers_eye::{build_bound_by_destiny, build_watchers_eye_group};
use crate::assets::game_files::GameInstall;
use crate::extract::tables::{col_bool, col_key, col_str, open_game_install, read_table};
use crate::game_data::{GemDef, SkillDef};
use crate::tree::{NodeKind, PassiveTreeData};

const EXCLUDED_SHAKO_GEMS: &[&str] = &[
    "Block Chance Reduction",
    "Empower",
    "Enhance",
    "Enlighten",
    "Item Quantity",
];

const EXCLUDED_SKIN_KEYSTONES: &[&str] = &["Chaos Inoculation", "Necromantic Aegis"];

/// Inputs read from the `PoE` 1 game install for generated uniques.
pub(super) struct Poe1InstallUniquesData {
    pub(super) cluster_notables: Vec<String>,
    pub(super) pearl_supports: Vec<String>,
}

/// Reads the `PoE` 1 game-install inputs needed by Megalomaniac and Pearl of Tsoatha.
pub(super) fn load_poe1_install_data(
    install: &GameInstall,
) -> Result<Poe1InstallUniquesData, String> {
    let (files, schema) = open_game_install(Game::Poe1, install)?;

    let special_skills = read_table(
        &files,
        &schema,
        Game::Poe1,
        "PassiveTreeExpansionSpecialSkills",
    )?;
    let passives = read_table(&files, &schema, Game::Poe1, "PassiveSkills")?;
    let mut notables = BTreeSet::new();
    for row in special_skills.rows() {
        let Some(node_key) = col_key(row, "Node")? else {
            continue;
        };
        let node = passives.row(node_key).ok_or_else(|| {
            format!("PassiveTreeExpansionSpecialSkills missing PassiveSkills {node_key}")
        })?;
        if col_bool(node, "Notable")? {
            notables.insert(col_str(node, "Name")?);
        }
    }

    let supports_table = read_table(&files, &schema, Game::Poe1, "IndexableNonActiveSupportGems")?;
    let skill_gems = read_table(&files, &schema, Game::Poe1, "SkillGems")?;
    let base_items = read_table(&files, &schema, Game::Poe1, "BaseItemTypes")?;
    let mut pearl_supports = Vec::with_capacity(supports_table.row_count());
    for row in supports_table.rows() {
        let gem = col_key(row, "SupportGem")?
            .and_then(|key| skill_gems.row(key))
            .ok_or_else(|| {
                format!(
                    "IndexableNonActiveSupportGems row {} missing gem",
                    row.index()
                )
            })?;
        let base = col_key(gem, "BaseItemType")?
            .and_then(|key| base_items.row(key))
            .ok_or_else(|| format!("SkillGems row {} missing base item", gem.index()))?;
        pearl_supports.push(col_str(base, "Name")?.replace(" Support", ""));
    }

    Ok(Poe1InstallUniquesData {
        cluster_notables: notables.into_iter().collect(),
        pearl_supports,
    })
}

/// Builds all 15 generated `PoE` 1 unique item texts in exact upstream order.
pub(super) fn build_poe1_generated(
    special_dir: &Path,
    gems: &[GemDef],
    skills: &[SkillDef],
    mods: &ModsFile,
    tree: &PassiveTreeData,
    install_data: &Poe1InstallUniquesData,
) -> Result<Vec<UniqueSource>, String> {
    let skills_by_id: BTreeMap<&str, &SkillDef> = skills
        .iter()
        .map(|skill| (skill.id.as_str(), skill))
        .collect();

    let generated = |raw| UniqueSource::new(file!(), raw);
    let mut out = Vec::with_capacity(15);
    out.push(generated(build_megalomaniac(
        &install_data.cluster_notables,
    )));
    let (shako, replica_shako) = build_shakos(gems, &skills_by_id)?;
    out.push(generated(shako));
    out.push(generated(replica_shako));
    out.push(read_single_item(
        &special_dir.join("precursors_emblem.txt"),
    )?);
    out.push(read_single_item(
        &special_dir.join("balance_of_terror.txt"),
    )?);

    let (watchers_eye, sublime_vision, voranas_march) = build_watchers_eye_group(
        &special_dir.join("watchers_eye_legacy.toml"),
        mods.pool("Uniques/Special/WatchersEye")?,
    )?;
    for raw in [watchers_eye, sublime_vision, voranas_march] {
        out.push(UniqueSource::new("watchers_eye.rs", raw));
    }
    out.push(UniqueSource::new(
        "watchers_eye.rs",
        build_bound_by_destiny(mods.pool("Uniques/Special/BoundByDestiny")?)?,
    ));
    out.push(generated(build_replica_dragonfang(gems)));
    out.push(generated(build_pearl_of_tsoatha(
        &install_data.pearl_supports,
        mods.pool("ModItemExclusive")?,
    )?));

    let (flame, flesh) = build_forbidden_jewels(tree);
    out.push(generated(flame));
    out.push(generated(flesh));
    let (skin, escape) = build_keystone_items(tree);
    out.push(generated(skin));
    out.push(generated(escape));

    Ok(out)
}

fn read_single_item(path: &Path) -> Result<UniqueSource, String> {
    let mut blocks = read_item_blocks(path)?;
    if blocks.len() != 1 {
        return Err(format!(
            "expected 1 item in {}, found {}",
            path.display(),
            blocks.len()
        ));
    }
    Ok(UniqueSource::new(path, blocks.remove(0)))
}

fn mod_tag_prefix(entry: &ModEntry) -> String {
    if entry.mod_tags.is_empty() {
        String::new()
    } else {
        format!("{{tags:{}}}", entry.mod_tags.join(","))
    }
}

fn build_megalomaniac(notables: &[String]) -> String {
    let mut lines = vec![
        "Megalomaniac".to_owned(),
        "Medium Cluster Jewel".to_owned(),
        "League: Delirium".to_owned(),
        "Source: Drops from the Simulacrum Encounter".to_owned(),
        "Has Alt Variant: true".to_owned(),
        "Has Alt Variant Two: true".to_owned(),
    ];
    for name in notables {
        lines.push(format!("Variant: {name}"));
    }
    lines.push("Adds 4 Passive Skills".to_owned());
    lines.push("Added Small Passive Skills grant Nothing".to_owned());
    for (idx, name) in notables.iter().enumerate() {
        lines.push(format!(
            "{{variant:{}}}1 Added Passive Skill is {name}",
            idx + 1
        ));
    }
    lines.join("\n")
}

fn build_shakos(
    gems: &[GemDef],
    skills_by_id: &BTreeMap<&str, &SkillDef>,
) -> Result<(String, String), String> {
    let mut names: Vec<String> = Vec::new();
    for gem in gems {
        let Some(skill) = skills_by_id.get(gem.granted_effect_id.as_str()) else {
            return Err(format!(
                "Forbidden Shako gem {} missing skill {}",
                gem.id, gem.granted_effect_id
            ));
        };
        if skill.is_support
            && skill.plus_version_of.is_none()
            && !EXCLUDED_SHAKO_GEMS.contains(&skill.name.as_str())
        {
            names.push(skill.name.clone());
        }
    }
    names.sort();

    let build = |header: &[&str]| -> String {
        let mut lines: Vec<String> = header.iter().map(|s| (*s).to_owned()).collect();
        for name in &names {
            lines.push(format!("Variant: {name} (Low Level)"));
            lines.push(format!("Variant: {name} (High Level)"));
        }
        for (idx, name) in names.iter().enumerate() {
            let low = idx * 2 + 1;
            let high = idx * 2 + 2;
            lines.push(format!(
                "{{variant:{low}}}Socketed Gems are Supported by Level (1-10) {name}"
            ));
            lines.push(format!(
                "{{variant:{high}}}Socketed Gems are Supported by Level (25-35) {name}"
            ));
        }
        lines.push("+(25-30) to all Attributes".to_owned());
        lines.join("\n")
    };

    let shako = build(&[
        "Forbidden Shako",
        "Great Crown",
        "League: Harvest",
        "Source: Drops from unique{Oshabi, Avatar of the Grove}",
        "Requires Level 68, 59 Str, 59 Int",
        "Has Alt Variant: true",
    ]);
    let replica = build(&[
        "Replica Forbidden Shako",
        "Great Crown",
        "League: Heist",
        "Source: Steal from a unique{Curio Display} during a Grand Heist",
        "Requires Level 68, 59 Str, 59 Int",
        "Has Alt Variant: true",
    ]);
    Ok((shako, replica))
}

fn build_replica_dragonfang(gems: &[GemDef]) -> String {
    let mut by_name: BTreeMap<String, String> = BTreeMap::new();
    for gem in gems {
        if gem.granted_effect_id.ends_with("AltX") || gem.granted_effect_id.ends_with("AltY") {
            continue;
        }
        let is_support = gem.tags.iter().any(|t| t == "support");
        let is_vaal = gem.tags.iter().any(|t| t == "vaal");
        if !is_support && !is_vaal {
            by_name.insert(
                gem.name.clone(),
                format!("+3 to Level of all {} Gems", gem.name),
            );
        }
    }
    let mut sorted: Vec<(String, String)> = by_name
        .into_iter()
        .map(|(name, line)| (line, name))
        .collect();
    sorted.sort_by(|(la, na), (lb, nb)| la.cmp(lb).then_with(|| na.cmp(nb)));

    let mut lines = vec![
        "Replica Dragonfang's Flight\nOnyx Amulet\nLevelReq: 56".to_owned(),
        "Version: Pre 3.23.0\nVersion: Current".to_owned(),
    ];
    for (_, name) in &sorted {
        lines.push(format!("Variant: {name}"));
    }
    lines.push(
        "Implicits: 1\n{tags:jewellery_attribute}+(10-16) to all Attributes\n{tags:jewellery_resistance}{version:1}+(10-15)% to all Elemental Resistances\n{tags:jewellery_resistance}{version:2}+(5-10)% to all Elemental Resistances"
            .to_owned(),
    );
    for (idx, (line, _)) in sorted.iter().enumerate() {
        lines.push(format!("{{variant:{}}}{{group:1}}{line}", idx + 1));
    }
    lines.push(
        "{version:1}(10-15)% increased Reservation Efficiency of Skills\n{version:2}(5-10)% increased Reservation Efficiency of Skills\n{version:1}Items and Gems have (10-15)% reduced Attribute Requirements\n{version:2}Items and Gems have (5-10)% reduced Attribute Requirements"
            .to_owned(),
    );
    lines.join("\n")
}

fn build_pearl_of_tsoatha(
    supports: &[String],
    exclusive: &BTreeMap<String, ModEntry>,
) -> Result<String, String> {
    const SLOTS: [(&str, &str); 4] = [
        (
            "Helmet",
            "Skills Socketed in your Helmet are Supported by level 20 ",
        ),
        (
            "Gloves",
            "Skills Socketed in your Gloves are Supported by level 20 ",
        ),
        (
            "Boots",
            "Skills Socketed in your Boots are Supported by level 20 ",
        ),
        (
            "Passive Tree",
            "Skills granted by your Passive Tree are Supported by level 20 ",
        ),
    ];

    let mut entries: Vec<(&str, &str, String)> = Vec::with_capacity(supports.len() * 4);
    for gem in supports {
        for &(slot, prefix) in &SLOTS {
            entries.push((slot, gem.as_str(), format!("{prefix}{gem}")));
        }
    }
    entries.sort_by(|(sa, ga, da), (sb, gb, db)| {
        sa.cmp(sb).then_with(|| ga.cmp(gb)).then_with(|| da.cmp(db))
    });

    let mut lines = vec![
        "Pearl of Tsoatha".to_owned(),
        "Prismatic Ring".to_owned(),
        "LevelReq: 30".to_owned(),
        "Item Level: 85".to_owned(),
        "League: Allflame".to_owned(),
        "Source: Velka, the Tide Witch".to_owned(),
        "Has Alt Variant: true".to_owned(),
        "Selected Variant: 1".to_owned(),
        "Selected Alt Variant: 313".to_owned(),
        "Implicits: 1".to_owned(),
    ];
    for &(slot, gem, _) in &entries {
        lines.push(format!("Variant: {slot} / {gem}"));
    }

    for mod_id in [
        "AllResistancesImplicitRing1",
        "AllResistancesUniqueRing98",
        "ElementalDamageUnique__5",
    ] {
        let entry = exclusive.get(mod_id).ok_or_else(|| {
            format!("Pearl of Tsoatha mod '{mod_id}' not found in ModItemExclusive")
        })?;
        lines.push(format!(
            "{}{}",
            mod_tag_prefix(entry),
            entry.lines.join(" ")
        ));
    }

    for (idx, (_, _, desc)) in entries.iter().enumerate() {
        lines.push(format!("{{variant:{}}}{desc}", idx + 1));
    }
    Ok(lines.join("\n"))
}

fn build_forbidden_jewels(tree: &PassiveTreeData) -> (String, String) {
    let class_notables = collect_class_notables(tree);
    let flame = format_forbidden_jewel(
        &class_notables,
        "Flame",
        "Crimson Jewel",
        "Drops from unique{The Searing Exarch}",
        "Flesh",
    );
    let flesh = format_forbidden_jewel(
        &class_notables,
        "Flesh",
        "Cobalt Jewel",
        "Drops from unique{The Eater of Worlds}",
        "Flame",
    );
    (flame, flesh)
}

fn collect_class_notables(tree: &PassiveTreeData) -> BTreeMap<&str, Vec<&str>> {
    let mut alt_asc: BTreeSet<&str> = BTreeSet::new();
    for alt in &tree.alternate_ascendancies {
        alt_asc.insert(alt.upstream_id.as_str());
        alt_asc.insert(alt.name.as_str());
    }
    let mut asc_to_class: BTreeMap<&str, &str> = BTreeMap::new();
    for class in &tree.classes {
        for asc in &class.ascendancies {
            asc_to_class.insert(asc.id.as_str(), class.name.as_str());
            asc_to_class.insert(asc.name.as_str(), class.name.as_str());
        }
    }

    let mut class_notables: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for node in &tree.nodes {
        if let Some((class_name, name)) = classify_forbidden_node(node, &alt_asc, &asc_to_class) {
            class_notables.entry(class_name).or_default().push(name);
        }
    }
    for notables in class_notables.values_mut() {
        notables.sort_unstable();
    }
    class_notables
}

fn classify_forbidden_node<'a>(
    node: &'a crate::tree::TreeNode,
    alt_asc: &BTreeSet<&str>,
    asc_to_class: &BTreeMap<&str, &'a str>,
) -> Option<(&'a str, &'a str)> {
    let asc = node.ascendancy_name.as_deref()?;
    if alt_asc.contains(asc) {
        return None;
    }
    let &class_name = asc_to_class.get(asc)?;
    match node.kind {
        NodeKind::Notable if class_name != "Scion" => Some((class_name, node.name.as_str())),
        NodeKind::Normal if is_ascendant_or_choice_notable(node, asc) => {
            Some((class_name, node.name.as_str()))
        }
        _ => None,
    }
}

fn is_ascendant_or_choice_notable(node: &crate::tree::TreeNode, asc: &str) -> bool {
    if asc == "Reliquarian" || asc == "Luminary" {
        return false;
    }
    if node.multiple_choice_option {
        return true;
    }
    asc == "Ascendant"
        && !node.name.contains("Dexterity")
        && !node.name.contains("Intelligence")
        && !node.name.contains("Strength")
        && !node.name.contains("Passive")
}

fn format_forbidden_jewel(
    class_notables: &BTreeMap<&str, Vec<&str>>,
    name: &str,
    base: &str,
    source: &str,
    other: &str,
) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "Rarity: UNIQUE");
    let _ = writeln!(text, "Forbidden {name}");
    let _ = writeln!(text, "{base}");
    for (&class_name, notables) in class_notables {
        for &notable in notables {
            let _ = writeln!(text, "Variant: ({class_name}) {notable}");
        }
    }
    let _ = writeln!(text, "Source: {source}");
    let _ = writeln!(text, "Limited to: 1");
    let _ = writeln!(text, "Item Level: 83");
    let mut index = 1_usize;
    for (&class_name, notables) in class_notables {
        for &notable in notables {
            let _ = writeln!(text, "{{variant:{index}}}Requires Class {class_name}");
            let _ = writeln!(
                text,
                "{{variant:{index}}}Allocates {notable} if you have the matching modifier on Forbidden {other}"
            );
            index += 1;
        }
    }
    text.push_str("Corrupted");
    text
}

fn build_keystone_items(tree: &PassiveTreeData) -> (String, String) {
    let mut native_keystones: BTreeSet<&str> = BTreeSet::new();
    for node in &tree.nodes {
        if node.kind == NodeKind::Keystone && node.recipe.is_empty() && node.group_id.is_some() {
            native_keystones.insert(node.name.as_str());
        }
    }

    let skin_keystones: Vec<&str> = native_keystones
        .iter()
        .copied()
        .filter(|name| !EXCLUDED_SKIN_KEYSTONES.contains(name))
        .collect();
    let mut skin = vec![
        "Skin of the Lords".to_owned(),
        "Simple Robe".to_owned(),
        "League: Breach".to_owned(),
        "Source: Upgraded from unique{Skin of the Loyal} using currency{Blessing of Chayula}"
            .to_owned(),
    ];
    for &name in &skin_keystones {
        skin.push(format!("Variant: {name}"));
    }
    skin.push("Implicits: 0".to_owned());
    skin.push("Sockets cannot be modified".to_owned());
    skin.push("+2 to Level of Socketed Gems".to_owned());
    skin.push("100% increased Global Defences".to_owned());
    skin.push("You can only Socket Corrupted Gems in this item".to_owned());
    for (idx, &name) in skin_keystones.iter().enumerate() {
        skin.push(format!("{{variant:{}}}{name}", idx + 1));
    }
    skin.push("Corrupted".to_owned());

    let escape_keystones: Vec<&str> = native_keystones.into_iter().collect();
    let mut escape = vec![
        "Impossible Escape".to_owned(),
        "Viridian Jewel".to_owned(),
        "League: Sentinel".to_owned(),
        "Source: Drops from unique{The Maven} (Uber)".to_owned(),
        "Limited to: 1".to_owned(),
        "Radius: Small".to_owned(),
    ];
    for &name in &escape_keystones {
        escape.push(format!("Variant: {name}"));
    }
    escape.push("Variant: Everything (QoL Test Variant)".to_owned());
    let all_idx = escape_keystones.len() + 1;
    for (idx, &name) in escape_keystones.iter().enumerate() {
        escape.push(format!(
            "{{variant:{},{all_idx}}}Passive Skills in radius of {name} can be allocated without being connected to your tree",
            idx + 1
        ));
    }
    escape.push("Corrupted".to_owned());

    (skin.join("\n"), escape.join("\n"))
}
