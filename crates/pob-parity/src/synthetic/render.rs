//! XML text of a [`SyntheticBuild`].

use pob_core::Game;
use pob_data_gen::default_tree_version;

use super::{
    SyntheticBuild, SyntheticConfigValue, SyntheticGem, SyntheticItem, SyntheticSkillGroup,
};

/// Escapes text for XML attributes (`attribute = true`) or element bodies (`attribute = false`).
fn escape_xml(text: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\'' if attribute => out.push_str("&apos;"),
            '\n' if attribute => out.push_str("&#10;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape(text: &str) -> String {
    escape_xml(text, true)
}

fn escape_text(text: &str) -> String {
    escape_xml(text, false)
}

/// Returns the class id of the passive tree, or `None` for a class the game does not have.
fn class_id(game: Game, class_name: &str) -> Option<usize> {
    match game {
        Game::Poe1 => [
            "Scion", "Marauder", "Ranger", "Witch", "Duelist", "Templar", "Shadow",
        ]
        .iter()
        .position(|name| *name == class_name),
        Game::Poe2 => match class_name {
            "Witch" => Some(1),
            "Ranger" => Some(2),
            "Duelist" => Some(3),
            "Shadow" => Some(4),
            "Warrior" => Some(6),
            "Sorceress" => Some(7),
            "Huntress" => Some(8),
            "Mercenary" => Some(9),
            "Monk" => Some(10),
            "Druid" => Some(11),
            _ => None,
        },
    }
}

fn gem_xml(gem: &SyntheticGem) -> String {
    format!(
        "\t\t\t\t<Gem level=\"{}\" quality=\"0\" enabled=\"true\" count=\"1\" gemId=\"{}\" \
         variantId=\"{}\" nameSpec=\"{}\" skillId=\"{}\" enableGlobal1=\"true\" \
         enableGlobal2=\"true\"/>",
        gem.level,
        escape(gem.gem_id),
        escape(gem.variant_id),
        escape(gem.name),
        escape(gem.skill_id)
    )
}

fn skill_xml(game: Game, group: &SyntheticSkillGroup) -> String {
    let gems: Vec<String> = group.gems.iter().map(gem_xml).collect();
    let weapon_sets = match game {
        Game::Poe1 => "",
        Game::Poe2 => " set1=\"true\" set2=\"true\"",
    };
    format!(
        "\t\t\t<Skill slot=\"{}\" enabled=\"true\" mainActiveSkill=\"1\"{weapon_sets}>\n{}\n\t\t\t</Skill>",
        escape(group.slot),
        gems.join("\n")
    )
}

fn item_xml(id: usize, item: &SyntheticItem) -> String {
    let mut lines = vec![
        "Rarity: RARE".to_owned(),
        escape(item.name),
        escape(item.base),
        "Implicits: 0".to_owned(),
    ];
    lines.extend(item.lines.iter().map(|line| escape(line)));
    format!("\t\t<Item id=\"{id}\">\n{}\n\t\t</Item>", lines.join("\n"))
}

fn config_xml(build: &SyntheticBuild) -> String {
    let mut inputs: Vec<String> = build
        .config
        .iter()
        .map(|(name, value)| match value {
            SyntheticConfigValue::Bool(v) => format!("<Input boolean=\"{v}\" name=\"{name}\"/>"),
            SyntheticConfigValue::Num(v) => format!("<Input number=\"{v}\" name=\"{name}\"/>"),
            SyntheticConfigValue::Text(v) => {
                format!("<Input string=\"{}\" name=\"{name}\"/>", escape(v))
            }
        })
        .collect();
    if !build.custom_mods.is_empty() {
        let joined = build.custom_mods.join("\n");
        let text = escape(&joined);
        // Emit CustomModifierBlock for upstream Lua (whose xml.lua drops `&#10;` in attributes),
        // alongside the legacy `customMods` Input for `pob-core` round-trips.
        inputs.push(format!(
            "<CustomModifierBlock title=\"Default\" enabled=\"true\">{}</CustomModifierBlock>",
            escape_text(&joined)
        ));
        inputs.push(format!("<Input string=\"{text}\" name=\"customMods\"/>"));
    }
    inputs.join("\n\t\t\t")
}

/// Renders a complete build file.
pub(super) fn build_xml(game: Game, build: &SyntheticBuild) -> Result<String, String> {
    let (root, target_version) = match game {
        Game::Poe1 => ("PathOfBuilding", "3_0"),
        Game::Poe2 => ("PathOfBuilding2", "0_1"),
    };
    let tree_version = default_tree_version(game);
    let bandit = build
        .bandit
        .map_or_else(String::new, |b| format!(" bandit=\"{b}\""));
    let class_id = class_id(game, build.class_name)
        .ok_or_else(|| format!("unknown {game} class: {}", build.class_name))?;
    let skills: Vec<String> = build
        .skills
        .iter()
        .map(|group| skill_xml(game, group))
        .collect();
    let items: Vec<String> = build
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| item_xml(index + 1, item))
        .collect();
    let slots: Vec<String> = build
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            format!(
                "\t\t\t<Slot name=\"{}\" itemId=\"{}\"/>",
                escape(item.slot),
                index + 1
            )
        })
        .collect();
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{root}>\n\
         \t<Build level=\"{level}\" className=\"{class}\" ascendClassName=\"None\" \
         targetVersion=\"{target_version}\" viewMode=\"TREE\" mainSocketGroup=\"1\" \
         characterLevelAutoMode=\"false\"{bandit}/>\n\
         \t<Tree activeSpec=\"1\">\n\
         \t\t<Spec title=\"{id}\" treeVersion=\"{tree_version}\" classId=\"{class_id}\" \
         ascendClassId=\"0\" nodes=\"\">\n{spec_extra}\t\t</Spec>\n\t</Tree>\n\
         \t<Skills activeSkillSet=\"1\">\n\t\t<SkillSet id=\"1\" title=\"Default\">\n{skills}\n\t\t</SkillSet>\n\
         \t</Skills>\n\
         \t<Items activeItemSet=\"1\">\n{items}\n\
         \t\t<ItemSet id=\"1\" title=\"Default\" useSecondWeaponSet=\"false\">\n{slots}\n\t\t</ItemSet>\n\t</Items>\n\
         \t<Config activeConfigSet=\"1\">\n\t\t<ConfigSet id=\"1\" title=\"Default\">\n\
         \t\t\t{config}\n\t\t</ConfigSet>\n\t</Config>\n</{root}>\n",
        level = build.level,
        class = escape(build.class_name),
        id = build.id,
        spec_extra = build.spec_extra,
        skills = skills.join("\n"),
        items = items.join("\n"),
        slots = slots.join("\n"),
        config = config_xml(build),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_class_is_an_error() {
        let build = SyntheticBuild {
            class_name: "unknown",
            ..SyntheticBuild::BARE
        };
        assert!(build_xml(Game::Poe1, &build).is_err());
        assert!(build_xml(Game::Poe2, &build).is_err());
    }
}
