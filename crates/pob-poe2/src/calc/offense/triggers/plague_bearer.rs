//! Plague Bearer accumulates poison damage from the strongest eligible skill.

use pob_core::breakdown::{CalcBreakdown, lua_format::f};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::sources::SourceRule;
use super::{SkillInstance, SkillKey, Trigger, TriggerContext, TriggerEffect};
use crate::calc::skill::SkillSetup;

pub(super) const NOVA: &str = "PlagueBearerNovaPlayer";

/// Stored damage and number of full charges per second.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlagueCharge {
    damage: f64,
    rate: f64,
}

impl PlagueCharge {
    pub(super) fn apply(self, setup: &mut SkillSetup) {
        for (key, value) in [
            ("unscalableDamage", 1.0),
            ("PhysicalMin", self.damage),
            ("PhysicalMax", self.damage),
            ("plagueBearerChargeRate", self.rate),
        ] {
            setup.data.insert(key.to_owned(), value);
        }
    }
}

impl TriggerContext<'_> {
    pub(super) fn plague_bearer(
        &self,
        nova: &SkillInstance<'_, '_>,
        waiting: &[SkillKey],
    ) -> Trigger {
        let db = &self.env.db;
        let cfg = EvalConfig::default();
        let capacity = db.sum(ModType::Base, &["PlagueBearerMaxDamage"], &cfg);
        let percent = db.sum(ModType::Base, &["PlagueBearerStorageRate"], &cfg);
        let mut effect = TriggerEffect {
            info: "No active poison source for Plague Bearer".to_owned(),
            plague_charge: Some(PlagueCharge {
                damage: 0.0,
                rate: 0.0,
            }),
            outputs: vec![("PlagueBearerStored", 0.0), ("PlagueBearerStorage", 0.0)],
            ..TriggerEffect::default()
        };
        if capacity <= 0.0 || percent <= 0.0 {
            return Trigger::Effect(effect);
        }
        let mut waiting = waiting.to_vec();
        waiting.extend(self.active_skills().filter_map(|(main, _)| {
            (main.skill.id == NOVA).then(|| SkillKey::new(main.skill, main.gem))
        }));
        let rule = SourceRule {
            needs_hit: true,
            allow_fake_hit: true,
            ..SourceRule::default()
        };
        let mut best = 0.0;
        let mut name = None;
        for source in self.sources(rule, &waiting) {
            let dps = source.out.number("PoisonDPSUnmitigated").unwrap_or(0.0);
            if dps > best {
                best = dps;
                name = Some(source.main.skill.name.clone());
            }
        }
        let Some(name) = name else {
            return Trigger::Effect(effect);
        };
        let storage = best * percent / 100.0;
        let charge_time = capacity / storage;
        effect.info = format!("Plague Bearer source: {name}");
        effect.plague_charge = Some(PlagueCharge {
            damage: capacity,
            rate: 1.0 / charge_time,
        });
        effect.outputs = vec![
            ("PlagueBearerStored", capacity),
            ("PlagueBearerStorage", storage),
            ("PlagueBearerChargeTime", charge_time),
        ];
        let skill = self.prepare(nova.main, nova.slot);
        let area = skill.data("areaPerStoredPercent");
        if area != 0.0 {
            effect.mods.push(
                Mod::number("AreaOfEffect", ModType::More, area * 100.0)
                    .with_source(&nova.main.skill.name),
            );
        }
        if self.defense.breakdowns.is_some() {
            effect.breakdowns = vec![
                (
                    "PlagueBearerStorage",
                    CalcBreakdown::lines(vec![
                        format!("Strongest poison source on one target: {name}"),
                        format!("{} ^8(poison DPS before mitigation)", f(best, 2)),
                        format!("x {percent}% ^8(stored per second)"),
                        format!("= {}", f(storage, 2)),
                    ]),
                ),
                (
                    "PlagueBearerChargeTime",
                    CalcBreakdown::lines(vec![
                        format!("{capacity} ^8(maximum stored damage)"),
                        format!("/ {} ^8(damage stored per second)", f(storage, 2)),
                        format!("= {}s ^8(time to fully charge)", f(charge_time, 2)),
                    ]),
                ),
            ];
        }
        Trigger::Effect(effect)
    }
}
