//! What a flask or a charm does when it is used, and the values that its effective stats read.

use pob_core::item::consumable::{CharmData, ConsumableData, FlaskData, FlaskResource};
use pob_core::item::usage::{CardUsageLine, ConsumableCard, Recovery, Stat};
use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::game_data::{BaseItemDef, FlaskStats};

use crate::item::{Item, LineFlag, Rarity};
use crate::mod_parser::{ModParser, ParseResult};

/// The local modifiers of a flask or a charm (`calcLocal`).
struct Local(Vec<Mod>);

impl Local {
    /// The plain modifiers of `name` and `mod_type`. `MORE` modifiers multiply.
    fn value(&self, name: &str, mod_type: ModType) -> f64 {
        let values = self
            .0
            .iter()
            .filter(|m| m.name == name && m.mod_type == mod_type)
            .filter(|m| m.flags.is_empty() && m.keyword_flags.is_empty() && m.tags.is_empty())
            .filter_map(|m| m.value.as_number());
        if mod_type == ModType::More {
            values.map(|value| 1.0 + value / 100.0).product()
        } else {
            values.sum::<f64>()
        }
    }

    fn flag(&self, name: &str) -> bool {
        self.0
            .iter()
            .any(|m| m.name == name && m.mod_type == ModType::Flag && m.tags.is_empty())
    }
}

/// The values of a flask or a charm with its modifiers (`flaskData`, `charmData`).
struct Values {
    is_charm: bool,
    /// Factor of the quality.
    quality: f64,
    /// Factor of the recovery.
    recovery: f64,
    /// Part of the recovery that is instant.
    instant: f64,
    duration: f64,
    charges_max: f64,
    charges_used: f64,
}

impl Values {
    fn of(item: &Item, stats: &FlaskStats, is_charm: bool, local: &Local) -> Self {
        let quality = 1.0 + item.quality.unwrap_or(0.0) / 100.0;
        let duration_inc = 1.0 + local.value("Duration", ModType::Inc) / 100.0;
        let duration_more = local.value("Duration", ModType::More);
        let round = |value: f64| (value * 10.0).round() / 10.0;
        let duration = if is_charm {
            round(stats.duration * duration_inc * quality * duration_more)
        } else {
            let rate = 1.0 + local.value("FlaskRecoveryRate", ModType::Inc) / 100.0;
            round(stats.duration * duration_inc / rate * duration_more)
        };
        let charges_inc = 1.0 + local.value("FlaskCharges", ModType::Inc) / 100.0;
        let used_inc = 1.0 + local.value("FlaskChargesUsed", ModType::Inc) / 100.0;
        Self {
            is_charm,
            quality,
            recovery: (1.0 + local.value("FlaskRecovery", ModType::Inc) / 100.0)
                * local.value("FlaskRecovery", ModType::More),
            instant: local.value("FlaskInstantRecovery", ModType::Base) / 100.0,
            duration,
            charges_max: (stats.charges_max + local.value("FlaskCharges", ModType::Base))
                * charges_inc,
            charges_used: (stats.charges_used * used_inc).floor(),
        }
    }

    fn lines(&self, stats: &FlaskStats) -> Vec<CardUsageLine> {
        let resource = |base: f64| {
            let amount = base * self.quality * self.recovery;
            (!self.is_charm && base > 0.0).then_some(Recovery {
                gradual: amount * (1.0 - self.instant),
                instant: amount * self.instant,
                total: Stat {
                    value: amount,
                    base,
                },
            })
        };
        let stat = |value, base| Stat { value, base };
        ConsumableCard {
            life: resource(stats.life),
            mana: resource(stats.mana),
            duration: stat(self.duration, stats.duration),
            charges_used: stat(self.charges_used, stats.charges_used),
            charges_max: stat(self.charges_max, stats.charges_max),
            buff: stats.buff.clone(),
        }
        .lines()
    }

    fn data(&self, item: &Item, stats: &FlaskStats, local: &Local) -> ConsumableData {
        let is_magic = item.rarity == Rarity::Magic;
        let effect_inc =
            |name: &str| local.value(name, ModType::Inc) + local.value("LocalEffect", ModType::Inc);
        if self.is_charm {
            return ConsumableData::Charm(CharmData {
                duration: self.duration,
                effect_inc: effect_inc("CharmEffect"),
                quality: item.quality.unwrap_or(0.0),
                is_magic,
            });
        }
        let resource = |base: f64, flag: &str| {
            (base > 0.0).then(|| FlaskResource {
                base: base * self.quality * self.recovery,
                effect_not_removed: local.flag(flag),
            })
        };
        ConsumableData::Flask(FlaskData {
            life: resource(stats.life, "LifeFlaskEffectNotRemoved"),
            mana: resource(stats.mana, "ManaFlaskEffectNotRemoved"),
            instant_perc: self.instant * 100.0,
            duration: self.duration,
            charges_max: self.charges_max,
            charges_used: self.charges_used,
            gain_mod: 1.0 + local.value("FlaskChargeRecovery", ModType::Inc) / 100.0,
            gain_base: local.value("FlaskChargesGenerated", ModType::Base),
            gain_inc: local.value("FlaskChargesGained", ModType::Inc),
            effect_inc: effect_inc("FlaskEffect"),
            life_additional: local.value("FlaskAdditionalLifeRecovery", ModType::Base),
            is_magic,
            is_iron: false,
        })
    }
}

/// What the flask or charm `item` does when it is used, and the values that its effective stats
/// read (`Item.lua:2746-2795`). Empty for other items.
pub(super) fn usage(
    item: &Item,
    base: &BaseItemDef,
    parser: &ModParser,
) -> (Vec<CardUsageLine>, Option<ConsumableData>) {
    let (stats, is_charm) = match (&base.flask, &base.charm) {
        (Some(flask), _) => (flask, false),
        (None, Some(charm)) => (charm, true),
        (None, None) => return (Vec::new(), None),
    };
    let local = Local(
        item.active_lines()
            .into_iter()
            .filter(|line| !line.has(LineFlag::Disabled))
            .map(|line| parser.parse_mod(&line.text()))
            // A line with unread text gives no modifiers (`Item.lua:3015`).
            .filter(ParseResult::is_complete)
            .flat_map(|parsed| parsed.mods)
            .collect(),
    );
    let values = Values::of(item, stats, is_charm, &local);
    (values.lines(stats), Some(values.data(item, stats, &local)))
}
