//! Default stats for unlevelled item curses (`CalcTools.lua:160-168, 240-247`).

use std::collections::BTreeMap;

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use super::item_skills::skill_named;
use crate::calc::skill::MainSkill;
use crate::item::{Item, LineFlag};
use crate::mod_parser::ModParser;

/// Unlevelled item curses use the defaults from `KeywordPopups.Description` (matched by
/// `CurseTypes.Id`), keeping level 1 stats where the keyword does not specify a value.
const DEFAULT_CURSE_STATS: &[(&str, &[(&str, f64)])] = &[
    (
        "DespairPlayer",
        &[("base_skill_buff_chaos_damage_resistance_%_to_apply", -30.0)],
    ),
    (
        "ElementalWeaknessPlayer",
        &[
            ("base_skill_buff_all_elements_resistance_%_to_apply", -30.0),
            ("base_skill_effect_duration", 20_000.0),
        ],
    ),
    (
        "EnfeeblePlayer",
        &[("base_skill_buff_damage_+%_final_to_apply", -20.0)],
    ),
    (
        "TemporalChainsPlayer",
        &[("base_skill_debuff_action_speed_+%_final_to_inflict", -26.0)],
    ),
    (
        "VulnerabilityPlayer",
        &[("base_skill_buff_total_armour_-_to_grant", 191.0)],
    ),
];

/// Replaces existing stats of `skill_id` with the unlevelled item curse defaults.
pub(in crate::calc) fn apply_default_curse_stats(
    skill_id: &str,
    stats: &mut BTreeMap<String, f64>,
) {
    let Some((_, defaults)) = DEFAULT_CURSE_STATS.iter().find(|(id, _)| *id == skill_id) else {
        return;
    };
    for &(key, value) in *defaults {
        if let Some(slot) = stats.get_mut(key) {
            *slot = value;
        }
    }
}

/// Item ID of an item-granted socket group (`Item:<id>:<name>`).
pub(in crate::calc) fn group_source_item_id(group: &SkillGroup) -> Option<u32> {
    group
        .source
        .as_deref()
        .and_then(|source| source.strip_prefix("Item:"))
        .and_then(|rest| rest.split(':').next())
        .and_then(|id| id.parse::<u32>().ok())
}

/// Whether `main` is an unlevelled curse granted by an item modifier such as
/// `Curse Enemies with Enfeeble on Block` (`ModParser.lua:3798`, `CalcSetup.lua:2137`).
pub(in crate::calc) fn is_default_item_curse(
    doc: &BuildDocument,
    group: &SkillGroup,
    main: &MainSkill<'_>,
    data: &GameDataBundle,
) -> bool {
    if !DEFAULT_CURSE_STATS
        .iter()
        .any(|(id, _)| *id == main.skill.id)
    {
        return false;
    }
    let granted = main
        .gem
        .zip(group.gems.first())
        .is_some_and(|(gem, first)| std::ptr::eq(gem, first));
    if !granted {
        return false;
    }
    let Some(item_id) = group_source_item_id(group) else {
        return false;
    };
    let Some(raw) = doc.items.iter().find(|item| item.id == item_id) else {
        return false;
    };
    let item = Item::from_raw_item(raw, Some(data), &ModParser::empty());
    item.active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
        .any(|line| {
            let text = line.text().trim().to_lowercase();
            let Some((name, event)) = text
                .strip_prefix("curse enemies with ")
                .and_then(|rest| rest.split_once(" on "))
            else {
                return false;
            };
            let name = name.replace(" skill", "");
            !event.contains(' ')
                && skill_named(data, &name).is_some_and(|skill| skill.id == main.skill.id)
        })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::apply_default_curse_stats;

    #[test]
    fn default_curse_stats_override_only_present_keys() {
        let mut stats = BTreeMap::from([
            (
                "base_skill_buff_all_elements_resistance_%_to_apply".to_owned(),
                -15.0,
            ),
            ("active_skill_base_area_of_effect_radius".to_owned(), 20.0),
        ]);
        apply_default_curse_stats("ElementalWeaknessPlayer", &mut stats);
        assert_eq!(
            stats.get("base_skill_buff_all_elements_resistance_%_to_apply"),
            Some(&-30.0)
        );
        // Absent keys are not inserted, matching upstream `if stats[stat] then`.
        assert_eq!(stats.get("base_skill_effect_duration"), None);
        assert_eq!(
            stats.get("active_skill_base_area_of_effect_radius"),
            Some(&20.0)
        );

        stats.insert("base_skill_effect_duration".to_owned(), 8_000.0);
        apply_default_curse_stats("ElementalWeaknessPlayer", &mut stats);
        assert_eq!(stats.get("base_skill_effect_duration"), Some(&20_000.0));
    }
}
