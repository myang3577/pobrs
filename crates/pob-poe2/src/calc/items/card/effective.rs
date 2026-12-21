//! What a calculated build gives the cards of items: what the requirements compare with, what
//! the build makes of a flask or a charm (`ItemsTabClass:AddItemStatDifferences`), and the item
//! counts of affinities and the empowerments of the equipped charms.

use std::collections::BTreeMap;

use pob_core::build_xml::BuildDocument;
use pob_core::item::card::ItemCard;
use pob_core::item::card_note::NoteStat;
use pob_core::item::consumable::{
    CharmData, ConsumableData, EffectiveStats, FlaskData, StatLine, fixed, signed_whole,
};
use pob_core::item::flask_stats::{
    ChargeTicks, FlaskSums, RecoverySums, recovery_rates, set_flags,
};
use pob_core::item::requirements::CardBuild;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

use super::notes;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// The `(type, names)` sums of the player that the effective stats read. A sum of more than one
/// name adds them.
const SUMS: &[(ModType, &[&str])] = &[
    (ModType::Inc, &["FlaskDuration"]),
    (ModType::Inc, &["FlaskRecoveryRate"]),
    (ModType::Inc, &["FlaskLifeRecovery"]),
    (ModType::Inc, &["FlaskLifeRecoveryRate"]),
    (
        ModType::Base,
        &["FlaskInstantRecovery", "LifeFlaskInstantRecovery"],
    ),
    (ModType::Inc, &["FlaskManaRecovery"]),
    (ModType::Inc, &["FlaskManaRecoveryRate"]),
    (
        ModType::Base,
        &["FlaskInstantRecovery", "ManaFlaskInstantRecovery"],
    ),
    (ModType::Inc, &["FlaskChargesUsed"]),
    (ModType::Inc, &["LifeFlaskChargesUsed"]),
    (ModType::Inc, &["ManaFlaskChargesUsed"]),
    (ModType::Inc, &["FlaskChargesGained"]),
    (ModType::Inc, &["LifeFlaskChargesGained"]),
    (ModType::Inc, &["ManaFlaskChargesGained"]),
    (ModType::Base, &["FlaskChargesGenerated"]),
    (ModType::Base, &["LifeFlaskChargesGenerated"]),
    (ModType::Base, &["ManaFlaskChargesGenerated"]),
    (ModType::Base, &["FlaskChanceNotConsumeCharges"]),
    (ModType::Inc, &["CharmDuration"]),
];
/// `INC` sums of the player as the actor (`{ actor = "player" }`).
const PLAYER_INC: [&str; 3] = ["FlaskEffect", "CharmEffect", "MagicCharmEffect"];
/// `MORE` factors of the player.
const MORE: [&str; 3] = [
    "FlaskLifeRecovery",
    "FlaskManaRecovery",
    "FlaskLifeRecoveryLowLife",
];
const FLAGS: [&str; 5] = [
    "LifeFlaskDoesNotApply",
    "LifeFlaskAppliesToEnergyShield",
    "ManaFlaskAppliesToLife",
    "LifeFlaskEffectNotRemoved",
    "ManaFlaskEffectNotRemoved",
];

/// The key of a sum in [`ItemCardContext`].
fn key(mod_type: ModType, names: &[&str]) -> String {
    format!("{} {}", mod_type.pob_name(), names.join("+"))
}

/// The `AffinityItem<tag>` multipliers of the build, by tag.
fn affinity_items(env: &Env<'_>) -> BTreeMap<String, u32> {
    env.db
        .state
        .multipliers
        .iter()
        .filter_map(|(name, &count)| {
            let tag = name.strip_prefix("AffinityItem")?;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "an item count is a small whole number"
            )]
            Some((tag.to_owned(), count.max(0.0) as u32))
        })
        .collect()
}

/// What a calculated build gives the cards of items.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemCardContext {
    build: CardBuild,
    sums: BTreeMap<String, f64>,
    flags: Vec<&'static str>,
    rates: [f64; 3],
    full_life: bool,
    /// The number of equipped items with a modifier of each tag (`AffinityItem<tag>`).
    affinity_items: BTreeMap<String, u32>,
    /// The empowerments of the equipped charms, by charm name.
    charm_empowerments: Vec<(String, Vec<NoteStat>)>,
}

impl ItemCardContext {
    /// The context of the build `doc` of `env` after the calculation of `output`.
    pub(in crate::calc) fn of(
        env: &Env<'_>,
        doc: &BuildDocument,
        output: &CalcOutput,
        data: &GameDataBundle,
    ) -> Self {
        let cfg = EvalConfig::default();
        let player = EvalConfig {
            actor: Some("player".to_owned()),
            ..EvalConfig::default()
        };
        let mut sums: BTreeMap<String, f64> = SUMS
            .iter()
            .map(|(kind, names)| (key(*kind, names), env.db.sum(*kind, names, &cfg)))
            .collect();
        for name in PLAYER_INC {
            let value = env.db.sum(ModType::Inc, &[name], &player);
            sums.insert(key(ModType::Inc, &[name]), value);
        }
        for name in MORE {
            sums.insert(key(ModType::More, &[name]), env.db.more(&[name], &cfg));
        }
        let stat = |name: &str| output.number(name).unwrap_or(0.0);
        let character = (env.level, doc.meta.class_name.clone());
        Self {
            build: CardBuild::of(character, &env.db, stat),
            sums,
            flags: set_flags(&env.db, &FLAGS),
            rates: recovery_rates(|name| output.number(name)),
            full_life: env.config.flag("conditionFullLife").unwrap_or(false),
            affinity_items: affinity_items(env),
            charm_empowerments: notes::charm_empowerments(
                &env.gear.charm_empowerments,
                data,
                &env.parser,
            ),
        }
    }

    /// Puts what the build gives into `card`.
    pub fn apply(&self, card: &mut ItemCard) {
        notes::apply(
            card.lines.iter_mut().filter_map(|line| line.note.as_mut()),
            &self.affinity_items,
            &self.charm_empowerments,
        );
        card.set_build(&self.build, |data| match data {
            ConsumableData::Flask(flask) => Some(self.flask_sums(flask).stats(flask)),
            ConsumableData::Charm(charm) => Some(self.charm_stats(charm)),
            ConsumableData::Tincture(_) => None,
        });
    }

    fn sum(&self, mod_type: ModType, names: &[&str]) -> f64 {
        let default = if mod_type == ModType::More { 1.0 } else { 0.0 };
        self.sums
            .get(&key(mod_type, names))
            .copied()
            .unwrap_or(default)
    }

    fn inc(&self, name: &str) -> f64 {
        self.sum(ModType::Inc, &[name])
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.contains(&name)
    }

    /// The `INC` of a flask: the sum of `names[0]`, with the life and the mana ones of a life or
    /// mana flask.
    fn by_resource(&self, flask: &FlaskData, [all, life, mana]: [&str; 3]) -> f64 {
        let mut total = self.inc(all);
        if flask.life.is_some() {
            total += self.inc(life);
        }
        if flask.mana.is_some() {
            total += self.inc(mana);
        }
        total
    }

    fn flask_sums(&self, flask: &FlaskData) -> FlaskSums {
        let [life_rate, mana_rate, es_rate] = self.rates;
        let mut generated = self.sum(ModType::Base, &["FlaskChargesGenerated"]);
        if flask.life.is_some() {
            generated += self.sum(ModType::Base, &["LifeFlaskChargesGenerated"]);
        }
        if flask.mana.is_some() {
            generated += self.sum(ModType::Base, &["ManaFlaskChargesGenerated"]);
        }
        FlaskSums {
            duration_inc: self.inc("FlaskDuration"),
            effect_inc: self.inc("FlaskEffect"),
            rate_inc: self.inc("FlaskRecoveryRate"),
            life: RecoverySums {
                inc: self.inc("FlaskLifeRecovery"),
                more: self.sum(ModType::More, &["FlaskLifeRecovery"]),
                rate_inc: self.inc("FlaskLifeRecoveryRate"),
                instant: self.sum(
                    ModType::Base,
                    &["FlaskInstantRecovery", "LifeFlaskInstantRecovery"],
                ),
                rate_mod: life_rate,
                applies_to_other: self.flag("LifeFlaskAppliesToEnergyShield"),
                effect_not_removed: self.flag("LifeFlaskEffectNotRemoved"),
                ..RecoverySums::default()
            },
            mana: RecoverySums {
                inc: self.inc("FlaskManaRecovery"),
                more: self.sum(ModType::More, &["FlaskManaRecovery"]),
                rate_inc: self.inc("FlaskManaRecoveryRate"),
                instant: self.sum(
                    ModType::Base,
                    &["FlaskInstantRecovery", "ManaFlaskInstantRecovery"],
                ),
                rate_mod: mana_rate,
                applies_to_other: self.flag("ManaFlaskAppliesToLife"),
                effect_not_removed: self.flag("ManaFlaskEffectNotRemoved"),
                ..RecoverySums::default()
            },
            life_more_low_life: self.sum(ModType::More, &["FlaskLifeRecoveryLowLife"]),
            life_does_not_apply: self.flag("LifeFlaskDoesNotApply"),
            energy_shield_rate_mod: es_rate,
            full_life: self.full_life,
            charges_used_inc: self.by_resource(
                flask,
                [
                    "FlaskChargesUsed",
                    "LifeFlaskChargesUsed",
                    "ManaFlaskChargesUsed",
                ],
            ),
            charges_gained_inc: self.by_resource(
                flask,
                [
                    "FlaskChargesGained",
                    "LifeFlaskChargesGained",
                    "ManaFlaskChargesGained",
                ],
            ),
            charges_generated: generated,
            charges_per_empty_flask: 0.0,
            charges_on_ward_break: 0.0,
            chance_not_to_consume: self.sum(ModType::Base, &["FlaskChanceNotConsumeCharges"]),
            ticks: ChargeTicks::Continuous,
        }
    }

    fn charm_stats(&self, charm: &CharmData) -> EffectiveStats {
        let mut effect_inc = self.inc("CharmEffect");
        if charm.is_magic {
            effect_inc += self.inc("MagicCharmEffect");
        }
        let effect =
            (1.0 + (charm.effect_inc + effect_inc) / 100.0) * (1.0 + charm.quality / 100.0);
        let mut lines = Vec::new();
        if (effect - 1.0).abs() > f64::EPSILON {
            let line = format!(
                "^8Charm effect modifier: ^7{}%",
                signed_whole(effect * 100.0 - 100.0)
            );
            lines.push(StatLine::markup(&line));
        }
        let duration_inc = self.inc("CharmDuration");
        if duration_inc != 0.0 {
            let duration = charm.duration * (1.0 + duration_inc / 100.0);
            let line = format!("^8Charm effect duration: ^7{}0s", fixed(duration, 1));
            lines.push(StatLine::markup(&line));
        }
        EffectiveStats {
            heading: "Effective charm stats:".to_owned(),
            lines,
        }
    }
}
