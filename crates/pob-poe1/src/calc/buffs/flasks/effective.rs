//! What the build makes of a flask or a tincture (`ItemsTabClass:AddItemStatDifferences`).

use pob_core::build_xml::BuildDocument;
use pob_core::item::consumable::{
    ConsumableData, EffectiveStats, FlaskData, StatLine, TinctureData, fixed, signed_whole, whole,
};
use pob_core::item::flask_stats::{
    ChargeTicks, FlaskSums, RecoverySums, recovery_rates, set_flags,
};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::Poe1CalcOutput;
use crate::calc::buffs::gems::guardian::active_item_set;
use crate::calc::setup::Env;

/// Flask slots of the items tab.
const FLASK_SLOTS: [&str; 5] = ["Flask 1", "Flask 2", "Flask 3", "Flask 4", "Flask 5"];

/// The player sums that the effective stats of flasks and tinctures read.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::calc) struct ConsumableEffects {
    inc: Vec<(&'static str, f64)>,
    base: Vec<(&'static str, f64)>,
    more: Vec<(&'static str, f64)>,
    sum_more: Vec<(&'static str, f64)>,
    flags: Vec<&'static str>,
    rates: [f64; 3],
    full_life: bool,
    empty_flask_slots: f64,
}

/// `INC` sums of the player without a context.
const INC: [&str; 8] = [
    "FlaskDuration",
    "FlaskRecoveryRate",
    "FlaskLifeRecovery",
    "FlaskLifeRecoveryRate",
    "FlaskManaRecovery",
    "FlaskManaRecoveryRate",
    "FlaskChargesUsed",
    "FlaskChargesGained",
];
/// `INC` sums of the player as the actor (`{ actor = "player" }`).
const PLAYER_INC: [&str; 7] = [
    "FlaskEffect",
    "IronFlaskEffect",
    "MagicUtilityFlaskEffect",
    "TinctureEffect",
    "MagicTinctureEffect",
    "TinctureManaBurnRate",
    "TinctureCooldownRecovery",
];
const BASE: [&str; 10] = [
    "LifeFlaskInstantRecovery",
    "ManaFlaskInstantRecovery",
    "FlaskChargesGenerated",
    "LifeFlaskChargesGenerated",
    "ManaFlaskChargesGenerated",
    "UtilityFlaskChargesGenerated",
    "IronFlaskChargesGeneratedOnWardBreak",
    "FlaskChargesGeneratedPerEmptyFlask",
    "FlaskChanceNotConsumeCharges",
    "TincturesNotInflictManaBurn",
];
const MORE: [&str; 3] = [
    "FlaskLifeRecovery",
    "FlaskLifeRecoveryRate",
    "FlaskLifeRecoveryLowLife",
];
const FLAGS: [&str; 4] = [
    "LifeFlaskAppliesToEnergyShield",
    "ManaFlaskAppliesToLife",
    "LifeFlaskEffectNotRemoved",
    "ManaFlaskEffectNotRemoved",
];

fn value(list: &[(&str, f64)], name: &str) -> f64 {
    list.iter()
        .find(|(known, _)| *known == name)
        .map_or(0.0, |(_, value)| *value)
}

impl ConsumableEffects {
    /// The sums of the player of `env` after the calculation of `output`.
    pub(in crate::calc) fn of(env: &Env<'_>, output: &Poe1CalcOutput) -> Self {
        let cfg = EvalConfig::default();
        let player = EvalConfig {
            actor: Some("player".to_owned()),
            ..EvalConfig::default()
        };
        let sum =
            |kind, name: &'static str, cfg: &EvalConfig| (name, env.db.sum(kind, &[name], cfg));
        let inc = INC.iter().map(|name| sum(ModType::Inc, name, &cfg));
        let player_inc = PLAYER_INC
            .iter()
            .map(|name| sum(ModType::Inc, name, &player));
        Self {
            inc: inc.chain(player_inc).collect(),
            base: BASE
                .iter()
                .map(|name| sum(ModType::Base, name, &cfg))
                .collect(),
            more: MORE
                .iter()
                .map(|name| (*name, env.db.more(&[name], &cfg)))
                .collect(),
            sum_more: vec![sum(ModType::More, "TinctureManaBurnRate", &player)],
            flags: set_flags(&env.db, &FLAGS),
            rates: recovery_rates(|name| output.stats.get(name).copied()),
            full_life: env.config.flag("conditionFullLife"),
            empty_flask_slots: empty_flask_slots(env.doc),
        }
    }

    fn inc(&self, name: &str) -> f64 {
        value(&self.inc, name)
    }

    fn base(&self, name: &str) -> f64 {
        value(&self.base, name)
    }

    fn more(&self, name: &str) -> f64 {
        self.more
            .iter()
            .find(|(known, _)| *known == name)
            .map_or(1.0, |(_, value)| *value)
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.contains(&name)
    }

    /// The effective stats of a flask or a tincture. `None` for a charm.
    #[must_use]
    pub(in crate::calc) fn stats(&self, data: &ConsumableData) -> Option<EffectiveStats> {
        match data {
            ConsumableData::Flask(flask) => Some(self.flask_sums(flask).stats(flask)),
            ConsumableData::Tincture(tincture) => Some(self.tincture_stats(tincture)),
            ConsumableData::Charm(_) => None,
        }
    }

    fn flask_sums(&self, flask: &FlaskData) -> FlaskSums {
        let utility = flask.life.is_none() && flask.mana.is_none();
        let mut effect_inc = self.inc("FlaskEffect");
        if flask.is_iron {
            effect_inc += self.inc("IronFlaskEffect");
        }
        if flask.is_magic && utility {
            effect_inc += self.inc("MagicUtilityFlaskEffect");
        }
        let mut generated = self.base("FlaskChargesGenerated");
        if flask.life.is_some() {
            generated += self.base("LifeFlaskChargesGenerated");
        }
        if flask.mana.is_some() {
            generated += self.base("ManaFlaskChargesGenerated");
        }
        if utility {
            generated += self.base("UtilityFlaskChargesGenerated");
        }
        let [life_rate, mana_rate, es_rate] = self.rates;
        FlaskSums {
            duration_inc: self.inc("FlaskDuration"),
            effect_inc,
            rate_inc: self.inc("FlaskRecoveryRate"),
            life: RecoverySums {
                inc: self.inc("FlaskLifeRecovery"),
                more: self.more("FlaskLifeRecovery"),
                rate_inc: self.inc("FlaskLifeRecoveryRate"),
                rate_more: self.more("FlaskLifeRecoveryRate"),
                instant: self.base("LifeFlaskInstantRecovery"),
                rate_mod: life_rate,
                applies_to_other: self.flag("LifeFlaskAppliesToEnergyShield"),
                effect_not_removed: self.flag("LifeFlaskEffectNotRemoved"),
            },
            mana: RecoverySums {
                inc: self.inc("FlaskManaRecovery"),
                rate_inc: self.inc("FlaskManaRecoveryRate"),
                instant: self.base("ManaFlaskInstantRecovery"),
                rate_mod: mana_rate,
                applies_to_other: self.flag("ManaFlaskAppliesToLife"),
                effect_not_removed: self.flag("ManaFlaskEffectNotRemoved"),
                ..RecoverySums::default()
            },
            life_more_low_life: self.more("FlaskLifeRecoveryLowLife"),
            life_does_not_apply: false,
            energy_shield_rate_mod: es_rate,
            full_life: self.full_life,
            charges_used_inc: self.inc("FlaskChargesUsed"),
            charges_gained_inc: self.inc("FlaskChargesGained"),
            charges_generated: generated,
            charges_per_empty_flask: self.base("FlaskChargesGeneratedPerEmptyFlask")
                * self.empty_flask_slots,
            charges_on_ward_break: if flask.is_iron {
                self.base("IronFlaskChargesGeneratedOnWardBreak")
            } else {
                0.0
            },
            chance_not_to_consume: self.base("FlaskChanceNotConsumeCharges"),
            ticks: ChargeTicks::Ticked,
        }
    }

    fn tincture_stats(&self, tincture: &TinctureData) -> EffectiveStats {
        let mut effect_inc = self.inc("TinctureEffect");
        if tincture.is_magic {
            effect_inc += self.inc("MagicTinctureEffect");
        }
        let effect =
            (1.0 + (tincture.effect_inc + effect_inc) / 100.0) * (1.0 + tincture.quality / 100.0);
        let mut lines = Vec::new();
        if (effect - 1.0).abs() > f64::EPSILON {
            lines.push(format!(
                "^8Tincture effect modifier: ^7{}%",
                signed_whole(effect * 100.0 - 100.0)
            ));
        }
        let burn = tincture.mana_burn
            / (1.0 + self.inc("TinctureManaBurnRate") / 100.0)
            / (1.0 + value(&self.sum_more, "TinctureManaBurnRate") / 100.0);
        lines.push(format!(
            "^8Mana Burn Inflicted Every Second: ^7{}",
            fixed(1.0 / burn, 2)
        ));
        let no_burn = self.base("TincturesNotInflictManaBurn").min(100.0);
        if no_burn != 0.0 {
            lines.push(format!(
                "^8Chance to not inflict Mana Burn: ^7{}%",
                whole(no_burn)
            ));
        }
        let cooldown_inc = self.inc("TinctureCooldownRecovery") + tincture.cooldown_inc;
        lines.push(format!(
            "^8Tincture Cooldown when deactivated: ^7{}^8 seconds",
            fixed(tincture.base_cooldown / (1.0 + cooldown_inc / 100.0), 2)
        ));
        EffectiveStats {
            heading: "Effective tincture stats:".to_owned(),
            lines: lines.iter().map(|line| StatLine::markup(line)).collect(),
        }
    }
}

/// The flask slots of the active item set without an item.
fn empty_flask_slots(doc: &BuildDocument) -> f64 {
    let filled = active_item_set(doc).map_or(0, |set| {
        set.slots
            .iter()
            .filter(|slot| FLASK_SLOTS.contains(&slot.name.as_str()) && slot.item_id != 0)
            .count()
    });
    let empty = FLASK_SLOTS.len().saturating_sub(filled);
    f64::from(u32::try_from(empty).unwrap_or(0))
}
