//! The weapon types of `weapon_types.toml`, with one or two hands from the tags of the bases.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use super::read_toml;
use crate::game_data::WeaponTypeDef;

/// A weapon type of `weapon_types.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SourceWeaponType {
    flag: String,
    melee: bool,
    #[serde(default)]
    label: Option<String>,
}

/// The fields of a base that give its weapon type.
#[derive(Deserialize)]
pub(super) struct Base {
    name: String,
    item_type: String,
    sub_type: Option<String>,
    tags: Vec<String>,
    weapon: Option<Value>,
}

/// Whether `base` takes one hand: `None` when it has neither the `onehand` nor the `twohand` tag,
/// as the gamble bases (`Random One Hand Sword`).
fn one_hand(base: &Base) -> Result<Option<bool>, String> {
    let has = |tag: &str| base.tags.iter().any(|own| own == tag);
    match (has("onehand"), has("twohand")) {
        (true, true) => Err(format!(
            "the base {} has the onehand and twohand tags",
            base.name
        )),
        (one, two) => Ok((one || two).then_some(one)),
    }
}

/// The weapon types of `source`. The bases of a type are the bases with it as item type or sub
/// type; their hand tags give its hands. Each base with weapon stats needs the type of its item
/// type.
pub(super) fn build(
    source: BTreeMap<String, SourceWeaponType>,
    bases: &[Base],
) -> Result<BTreeMap<String, WeaponTypeDef>, String> {
    if let Some(base) = bases
        .iter()
        .find(|base| base.weapon.is_some() && !source.contains_key(&base.item_type))
    {
        return Err(format!(
            "weapon_types.toml has no item type {} of the weapon {}",
            base.item_type, base.name
        ));
    }
    source
        .into_iter()
        .map(|(item_type, def)| {
            let mut hands = bases
                .iter()
                .filter(|base| {
                    base.item_type == item_type || base.sub_type.as_ref() == Some(&item_type)
                })
                .map(one_hand)
                .filter_map(Result::transpose);
            let one_hand = hands.next().ok_or_else(|| {
                format!("no base of the weapon type {item_type} has a onehand or twohand tag")
            })??;
            for other in hands {
                if other? != one_hand {
                    return Err(format!(
                        "the bases of the weapon type {item_type} differ in hands"
                    ));
                }
            }
            let weapon_type = WeaponTypeDef {
                flag: def.flag,
                one_hand,
                melee: def.melee,
                label: def.label,
            };
            Ok((item_type, weapon_type))
        })
        .collect()
}

/// The `weapon_types` key of the bundle with the bases `bases`.
pub(super) fn weapon_types(dir: &Path, bases: &Value) -> Result<Value, String> {
    let source = read_toml(&dir.join("weapon_types.toml"))?;
    let bases = Vec::<Base>::deserialize(bases)
        .map_err(|err| format!("invalid bases in the game data: {err}"))?;
    serde_json::to_value(build(source, &bases)?)
        .map_err(|err| format!("failed to encode weapon types: {err}"))
}
