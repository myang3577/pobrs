//! XML text of a [`SyntheticBuild`].

use pob_core::Game;

use super::{ConfigValue, Gem, SkillGroup, SyntheticBuild, SyntheticItem};

/// Escapes text for XML attributes and text nodes. Newlines become character references so that
/// attribute values keep them.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' => out.push_str("&#10;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Returns the class id of the passive tree, or `None` for a class the game does not have.
fn class_id(game: Game, class_name: &str) -> Option<usize> {
    let classes: &[&str] = match game {
        Game::Poe1 => &[
            "Scion", "Marauder", "Ranger", "Witch", "Duelist", "Templar", "Shadow",
        ],
        Game::Poe2 => &[
            "Ranger",
            "Huntress",
            "Warrior",
            "Mercenary",
            "Druid",
            "Witch",
            "Sorceress",
            "Monk",
        ],
    };
    classes.iter().position(|name| *name == class_name)
}

fn gem_xml(gem: &Gem) -> String {
    format!(
        "\t\t\t\t<Gem level=\"{}\" quality=\"0\" enabled=\"true\" count=\"1\" gemId=\"{}\" \
         nameSpec=\"{}\" skillId=\"{}\" enableGlobal1=\"true\" enableGlobal2=\"true\"/>",
        gem.level,
        escape(gem.gem_id),
        escape(gem.name),
        escape(gem.skill_id)
    )
}

fn skill_xml(group: &SkillGroup) -> String {
    let gems: Vec<String> = group.gems.iter().map(gem_xml).collect();
    format!(
        "\t\t\t<Skill slot=\"{}\" enabled=\"true\" mainActiveSkill=\"1\">\n{}\n\t\t\t</Skill>",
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
            ConfigValue::Bool(v) => format!("<Input boolean=\"{v}\" name=\"{name}\"/>"),
            ConfigValue::Num(v) => format!("<Input number=\"{v}\" name=\"{name}\"/>"),
            ConfigValue::Text(v) => format!("<Input string=\"{}\" name=\"{name}\"/>", escape(v)),
        })
        .collect();
    if !build.custom_mods.is_empty() {
        let text = escape(&build.custom_mods.join("\n"));
        inputs.push(format!("<Input string=\"{text}\" name=\"customMods\"/>"));
    }
    inputs.join("\n\t\t\t")
}

/// Renders a complete build file.
pub(super) fn build_xml(game: Game, build: &SyntheticBuild) -> String {
    let (root, tree_version) = match game {
        Game::Poe1 => ("PathOfBuilding", "3_30"),
        Game::Poe2 => ("PathOfBuilding2", "0_5"),
    };
    let bandit = build
        .bandit
        .map_or_else(String::new, |b| format!(" bandit=\"{b}\""));
    let class_id = class_id(game, build.class_name).unwrap_or(0);
    let skills: Vec<String> = build.skills.iter().map(skill_xml).collect();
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
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{root}>\n\
         \t<Build level=\"{level}\" className=\"{class}\" ascendClassName=\"None\" \
         targetVersion=\"{tree_version}\" mainSocketGroup=\"1\" \
         characterLevelAutoMode=\"false\"{bandit}/>\n\
         \t<Tree activeSpec=\"1\">\n\
         \t\t<Spec title=\"{id}\" treeVersion=\"{tree_version}\" classId=\"{class_id}\" \
         ascendClassId=\"0\" nodes=\"\">\n{spec_extra}\t\t</Spec>\n\t</Tree>\n\
         \t<Skills activeSkillSet=\"1\">\n\t\t<SkillSet id=\"1\">\n{skills}\n\t\t</SkillSet>\n\
         \t</Skills>\n\
         \t<Items activeItemSet=\"1\">\n{items}\n\
         \t\t<ItemSet id=\"1\">\n{slots}\n\t\t</ItemSet>\n\t</Items>\n\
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
    )
}
