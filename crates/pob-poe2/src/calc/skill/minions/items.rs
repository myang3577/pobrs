//! Items that a minion uses (`CalcActiveSkill.lua:995-1060` and `CalcPerform.lua:1194-1212`).

use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, MinionItemSource, SkillDef};

use crate::calc::items::worn_items;
use crate::calc::setup::{Env, active_item_set};
use crate::mod_parser::ModParser;

/// The items of the minions that `summon` summons, as an actor that has nothing else. `gem`
/// selects the item set. `None` when the minions use no items.
pub(super) fn minion_items(
    summon: &SkillDef,
    gem: Option<&GemSpec>,
    doc: &BuildDocument,
    weapon_set: u32,
    (data, constants, parser): (&GameDataBundle, &Poe2Constants, &ModParser),
) -> Option<Env<'static>> {
    if summon.minion_uses.is_empty() {
        return None;
    }
    let (set, active_set) = match summon.minion_item_source {
        MinionItemSource::Player => (active_item_set(doc)?, weapon_set),
        MinionItemSource::ItemSet => {
            let id = gem.and_then(|gem| gem.skill_minion_item_set);
            let set = doc
                .item_sets
                .iter()
                .find(|set| Some(set.id) == id)
                .or_else(|| doc.item_sets.first())?;
            (set, set.weapon_set)
        }
    };
    Some(worn_items(
        doc,
        set,
        active_set,
        &summon.minion_uses,
        data,
        constants,
        parser,
    ))
}
