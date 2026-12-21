//! Items that a minion of the player uses.

use pob_core::build_xml::{BuildDocument, ItemSet};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::{apply_item, finalize_bonded_items, weapon_set_slot_name};
use crate::calc::setup::Env;
use crate::mod_parser::ModParser;

/// An actor that has only the items of `set` in the slots `slots`. A weapon slot stands for the
/// active weapon set (`CalcPerform.lua:1194-1212`).
pub(in crate::calc) fn worn_items(
    doc: &BuildDocument,
    set: &ItemSet,
    weapon_set: u32,
    slots: &[String],
    data: &GameDataBundle,
    constants: &Poe2Constants,
    parser: &ModParser,
) -> Env<'static> {
    let mut actor = Env::new(constants, parser);
    for name in slots {
        let name = if name.starts_with("Weapon ") {
            weapon_set_slot_name(name, weapon_set)
        } else {
            name.clone()
        };
        let item = set
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .and_then(|slot| doc.items.iter().find(|item| item.id == slot.item_id));
        if let Some(item) = item {
            let deferred = apply_item(&mut actor, set, doc, &name, item, data);
            finalize_bonded_items(&mut actor, deferred.into_iter().collect(), data);
        }
    }
    actor
}
