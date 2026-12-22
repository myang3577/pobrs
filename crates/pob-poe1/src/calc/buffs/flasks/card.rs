//! The flask and tincture values of an item card (`Item.lua:2452-2499`).

use pob_core::item::consumable::{ConsumableData, FlaskData, FlaskResource, TinctureData};
use pob_core::item::usage::{CardUsageLine, ConsumableCard, Recovery, Stat, TinctureCard};
use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::game_data::{BaseItemDef, FlaskStats, TinctureStats};

use super::recovery::{flask_recovery, local_value};
use super::{IRON_FLASK_BASE_ID, mod_source};
use crate::calc::gear;
use crate::item::{ItemRarity, ParsedItem};
use crate::mod_parser::ModParser;

/// What the flask or tincture `parsed` does when it is used. Empty for other items.
pub(in crate::calc) fn usage_lines(
    parsed: &ParsedItem,
    base: &BaseItemDef,
    parser: &ModParser,
) -> Vec<CardUsageLine> {
    if let Some(flask) = &base.flask {
        let quality = f64::from(parsed.quality.unwrap_or(0));
        let mods = gear::item_mods_for(parsed, &mod_source(parsed, false), parser);
        return flask_card(flask, quality, &mods).lines();
    }
    if let Some(tincture) = &base.tincture {
        let mods = gear::item_mods_for(parsed, &mod_source(parsed, true), parser);
        return tincture_card(tincture, &mods).lines();
    }
    Vec::new()
}

/// The values of the flask or tincture `parsed` that its effective stats read
/// (`Item.lua:2452-2499`). `None` for other items.
pub(in crate::calc) fn consumable_data(
    parsed: &ParsedItem,
    base: &BaseItemDef,
    parser: &ModParser,
) -> Option<ConsumableData> {
    let quality = f64::from(parsed.quality.unwrap_or(0));
    let is_magic = parsed.rarity == ItemRarity::Magic;
    if let Some(flask) = &base.flask {
        let mods = gear::item_mods_for(parsed, &mod_source(parsed, false), parser);
        let recovery = flask_recovery(flask, quality, &mods);
        let card = flask_card(flask, quality, &mods);
        let resource = |base: Option<f64>, effect_not_removed| {
            base.map(|base| FlaskResource {
                base,
                effect_not_removed,
            })
        };
        return Some(ConsumableData::Flask(FlaskData {
            life: resource(recovery.life_base, recovery.life_not_removed),
            mana: resource(recovery.mana_base, recovery.mana_not_removed),
            instant_perc: recovery.instant_perc,
            duration: card.duration.value,
            charges_max: card.charges_max.value,
            charges_used: card.charges_used.value,
            gain_mod: 1.0 + local_value(&mods, "FlaskChargeRecovery", ModType::Inc) / 100.0,
            gain_base: 0.0,
            gain_inc: 0.0,
            effect_inc: local_value(&mods, "FlaskEffect", ModType::Inc)
                + local_value(&mods, "LocalEffect", ModType::Inc),
            life_additional: local_value(&mods, "FlaskAdditionalLifeRecovery", ModType::Base),
            is_magic,
            is_iron: base.base_id.as_deref() == Some(IRON_FLASK_BASE_ID),
        }));
    }
    let tincture = base.tincture.as_ref()?;
    let mods = gear::item_mods_for(parsed, &mod_source(parsed, true), parser);
    Some(ConsumableData::Tincture(TinctureData {
        mana_burn: tincture_card(tincture, &mods).mana_burn.value,
        base_cooldown: tincture.cooldown,
        cooldown_inc: local_value(&mods, "TinctureCooldownRecovery", ModType::Inc)
            + local_value(&mods, "CooldownRecovery", ModType::Inc),
        effect_inc: local_value(&mods, "TinctureEffect", ModType::Inc)
            + local_value(&mods, "LocalEffect", ModType::Inc),
        quality,
        is_magic,
    }))
}

fn flask_card(flask: &FlaskStats, quality: f64, mods: &[Mod]) -> ConsumableCard {
    let recovery = flask_recovery(flask, quality, mods);
    let resource = |amount: Option<f64>, base: f64| {
        amount.map(|amount| Recovery {
            gradual: amount * (1.0 - recovery.instant_perc / 100.0),
            instant: amount * recovery.instant_perc / 100.0,
            total: Stat {
                value: amount,
                base,
            },
        })
    };
    let duration = if flask.life > 0.0 || flask.mana > 0.0 {
        recovery.duration
    } else {
        // A utility flask: quality raises its duration.
        let inc = local_value(mods, "Duration", ModType::Inc);
        let more = local_value(mods, "Duration", ModType::More);
        (flask.duration * (1.0 + inc / 100.0) * (1.0 + quality / 100.0) * more * 10.0).round()
            / 10.0
    };
    let used_inc = local_value(mods, "FlaskChargesUsed", ModType::Inc);
    ConsumableCard {
        life: resource(recovery.life_base, flask.life),
        mana: resource(recovery.mana_base, flask.mana),
        duration: Stat {
            value: duration,
            base: flask.duration,
        },
        charges_used: Stat {
            value: (flask.charges_used * (1.0 + used_inc / 100.0)).floor(),
            base: flask.charges_used,
        },
        charges_max: Stat {
            value: flask.charges_max + local_value(mods, "FlaskCharges", ModType::Base),
            base: flask.charges_max,
        },
        buff: flask.buff.clone(),
    }
}

fn tincture_card(tincture: &TinctureStats, mods: &[Mod]) -> TinctureCard {
    let burn_inc = local_value(mods, "TinctureManaBurnRate", ModType::Inc);
    // The product of the `MORE` modifiers, which upstream divides by as `1 + more / 100`.
    let burn_more = local_value(mods, "TinctureManaBurnRate", ModType::More);
    let cooldown_inc = local_value(mods, "TinctureCooldownRecovery", ModType::Inc)
        + local_value(mods, "CooldownRecovery", ModType::Inc);
    TinctureCard {
        mana_burn: Stat {
            value: (tincture.mana_burn + 0.01)
                / (1.0 + burn_inc / 100.0)
                / (1.0 + burn_more / 100.0),
            base: tincture.mana_burn,
        },
        cooldown: Stat {
            value: tincture.cooldown / (1.0 + cooldown_inc / 100.0),
            base: tincture.cooldown,
        },
    }
}
