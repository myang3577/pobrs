//! Items that a minion of the player uses.

use pob_core::build_xml::{BuildDocument, ItemSet};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::{apply_item, finalize_bonded_items, read_item};
use crate::calc::setup::Env;

/// An actor that has only the items of `set` in the slots `slots`. A weapon slot stands for the
/// active weapon set (`CalcPerform.lua:1194-1212`).
pub(in crate::calc) fn worn_items(
    doc: &BuildDocument,
    set: &ItemSet,
    slots: &[String],
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Env<'static> {
    let mut actor = Env::new(constants);
    for name in slots {
        let swapped = set.use_second_weapon_set && name.starts_with("Weapon ");
        let name = if swapped {
            format!("{name} Swap")
        } else {
            name.clone()
        };
        let item = set
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .and_then(|slot| doc.items.iter().find(|item| item.id == slot.item_id));
        if let Some(item) = item {
            let deferred = apply_item(&mut actor, set, doc, &name, read_item(item, data), data);
            finalize_bonded_items(&mut actor, deferred.into_iter().collect(), data);
        }
    }
    actor
}
