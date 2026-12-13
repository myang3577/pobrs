//! Modifiers of the config options (`ConfigTab:BuildModList`).

use std::collections::BTreeMap;

use pob_core::build_xml::{ConfigInput, ConfigSet};
use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModStore, ModTag, ModType, ModValue, SkillNameTag,
};
use pob_data_gen::constants::{StatModTemplate, StatTag};
use pob_data_gen::game_data::{ConfigMods, ConfigSection, config_mods};
use serde_json::Value;

use crate::calc::setup::Env;
use crate::calc::skill::skill_type_id;
use crate::calc::stat_map::tags::{self, TagOut};

/// Options that the engine calculates: the boss presets set their defaults.
const CALCULATED_OPTIONS: [&str; 6] = [
    "enemyArmour",
    "enemyChaosResist",
    "enemyColdResist",
    "enemyEvasion",
    "enemyFireResist",
    "enemyLightningResist",
];

/// Returns the modifiers of a config set that has the defaults.
pub(in crate::calc) fn mods(set: &ConfigSet, sections: &[ConfigSection]) -> ConfigMods {
    config_mods(
        set,
        sections,
        |option| CALCULATED_OPTIONS.contains(&option),
        convert,
    )
}

/// Adds the modifiers of the config options to the player and the enemy. The modifiers of the enemy
/// that depend on the player wait for the buffs.
pub(super) fn apply(env: &mut Env, mods: &ConfigMods) {
    env.db.add_list(&mods.player);
    for modifier in &mods.enemy {
        if modifier.tags.iter().any(depends_on_player) {
            env.deferred_enemy_mods.push(modifier.clone());
        } else {
            env.enemy_db.add_mod(modifier.clone());
        }
    }
}

/// Adds the quest rewards of older builds, whose text is not a choice of the list anymore.
pub(in crate::calc) fn apply_old_quest_rewards(
    env: &mut Env,
    set: Option<&ConfigSet>,
    sections: &[ConfigSection],
) {
    let inputs = set.map_or(&[][..], |set| &set.inputs);
    for option in sections
        .iter()
        .flat_map(|section| &section.options)
        .filter(|option| option.name.starts_with("quest"))
    {
        let input = inputs.iter().find(|input| input.name() == option.name);
        if let Some(input @ ConfigInput::Text { value, .. }) = input
            && option.choice(input).is_none()
        {
            for line in value
                .split("  ")
                .map(str::trim)
                .filter(|line| !line.is_empty())
            {
                env.add_line(line, "Quest");
            }
        }
    }
}

/// Whether the tag of an enemy modifier reads the player, who is the enemy of the enemy.
pub(in crate::calc) fn depends_on_player(tag: &ModTag) -> bool {
    matches!(tag, ModTag::ActorCondition { actor: Some(actor), .. } if actor == "enemy")
}

/// Converts the modifier of an option. `number` takes the place of a `null` value.
pub(in crate::calc) fn convert(template: &StatModTemplate, number: f64) -> Option<Mod> {
    let kind = ModType::from_pob_name(&template.mod_type)?;
    let mut tags = Vec::new();
    for tag in &template.tags {
        match convert_tag(tag) {
            TagOut::Keep(tag) => tags.push(tag),
            TagOut::Drop => {}
            TagOut::Reject => return None,
        }
    }
    let mut modifier = Mod::new(
        &template.name,
        kind,
        convert_value(&template.value, number)?,
    );
    modifier.flags = ModFlags::from_bits(u64::from(template.flags));
    modifier.keyword_flags = KeywordFlags::from_bits(u64::from(template.keyword_flags));
    modifier.tags = tags;
    Some(modifier)
}

fn convert_value(value: &Value, number: f64) -> Option<ModValue> {
    Some(match value {
        Value::Null => ModValue::Number(number),
        Value::Bool(value) => ModValue::Bool(*value),
        Value::Number(value) => ModValue::Number(value.as_f64()?),
        Value::String(text) => ModValue::Text(text.clone()),
        Value::Object(fields) => {
            let mut entry = BTreeMap::new();
            for (key, field) in fields {
                let field = if key == "mod" {
                    let template = serde_json::from_value(field.clone()).ok()?;
                    let inner = convert(&template, number)?.with_source("Config");
                    ModValue::Text(serde_json::to_string(&inner).ok()?)
                } else {
                    convert_value(field, number)?
                };
                entry.insert(key.clone(), field);
            }
            ModValue::ListEntry(entry)
        }
        Value::Array(_) => return None,
    })
}

/// Converts a tag. Upstream `ModStore:EvalMod` ignores the dropped tags.
fn convert_tag(tag: &StatTag) -> TagOut {
    let text = |key| tags::text(tag, key).map(str::to_owned);
    let neg = tags::flag_field(tag, "neg");
    let converted = match tag.tag_type.as_str() {
        "IgnoreCond" | "GlobalEffect" | "Global" => return TagOut::Drop,
        "SkillId" => text("skillId").map(|skill_id| ModTag::SkillId { skill_id }),
        "SkillName" => text("skillName").map(|name| {
            let (skill_names, name_parts) = if tags::flag_field(tag, "partialMatch") {
                (Vec::new(), vec![name])
            } else {
                (vec![name], Vec::new())
            };
            ModTag::SkillName(SkillNameTag {
                skill_names,
                neg,
                summon_skill: tags::flag_field(tag, "summonSkill"),
                include_transfigured: tags::flag_field(tag, "includeTransfigured"),
                name_parts,
            })
        }),
        "SkillType" => text("skillType").map(|name| ModTag::SkillType {
            skill_type: skill_type_id(&name),
            neg,
        }),
        _ => return tags::convert_static_tag(tag),
    };
    converted.map_or(TagOut::Reject, TagOut::Keep)
}
