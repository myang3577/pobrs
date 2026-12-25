//! Full DPS eligibility of skills granted by Living Lightning I and II (`CalcTriggers.lua`).

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_data_gen::game_data::GameDataBundle;

use super::sources::{SkillKey, is_disabled};
use super::{SkillInstance, TriggerContext};
use crate::calc::output::CalcOutput;
use crate::calc::skill::{self, MainSkill};

/// Whether `main` is one of the skills granted by Living Lightning I or II.
pub(in crate::calc::offense) fn is_living_lightning_skill(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
) -> bool {
    main.gem
        .and_then(|gem| skill::gem_def(data, gem))
        .is_some_and(|def| {
            matches!(
                def.granted_effect_id.as_str(),
                "SupportLivingLightningPlayer" | "SupportLivingLightningPlayerTwo"
            )
        })
}

fn deals_lightning_hit(out: &CalcOutput, prefix: &str) -> bool {
    let num = |name: &str| out.number(&format!("{prefix}{name}")).unwrap_or(0.0);
    if num("HitChance") <= 0.0 {
        return false;
    }
    let crit_chance = num("CritChance");
    (crit_chance < 100.0 && num("LightningHitAverage") > 0.0)
        || (crit_chance > 0.0 && num("LightningCritAverage") > 0.0)
}

fn is_supported_by(source: &MainSkill<'_>, support_gem: &GemSpec, data: &GameDataBundle) -> bool {
    if source.gem.is_some_and(|gem| std::ptr::eq(gem, support_gem)) {
        return false;
    }
    let mut types = source.skill.skill_types.iter().cloned().collect();
    skill::link_supports(source.group_gems, data, source.skill, &mut types)
        .iter()
        .any(|(_, gem)| std::ptr::eq(*gem, support_gem))
}

impl TriggerContext<'_> {
    /// Whether `source` can trigger the Living Bolt `main`.
    fn source_triggers_bolt(
        &self,
        main: &MainSkill<'_>,
        source: &MainSkill<'_>,
        slot: Option<&str>,
        waiting: &[SkillKey],
        martial: bool,
    ) -> bool {
        let prepared = self.prepare(source, slot);
        if !prepared.has_flag("hit")
            || prepared.has_flag("fakeHit")
            || is_disabled(self, source, &prepared)
        {
            return false;
        }
        let instance = SkillInstance { main: source, slot };
        let (_, out) = self.evaluate_source(&instance, waiting);
        // Matching falls back to the weapon only for skills that are neither attacks nor
        // spells.
        let is_attack = prepared.has_type("Attack") || (!prepared.has_type("Spell") && martial);
        let wanted = if is_attack { "Attack" } else { "Spell" };
        let bolt_matches = main.skill.skill_types.iter().any(|t| t == wanted);
        // A triggered source can have damage per hit even when it never fires.
        out.number("SkillTriggerRate") != Some(0.0)
            && bolt_matches
            && ["", "MainHand.", "OffHand."]
                .iter()
                .any(|prefix| deals_lightning_hit(&out, prefix))
    }

    /// Whether a Living Lightning granted skill can trigger its bolt in Full DPS. Of the four
    /// skills granted by Living Lightning, only the two bolts are used by a proxy.
    pub(in crate::calc::offense) fn can_trigger_living_bolt(
        &self,
        main: &MainSkill<'_>,
        group_index: usize,
        slot: Option<&str>,
    ) -> bool {
        if !main.skill.skill_types.iter().any(|t| t == "UsedByProxy") {
            return false;
        }
        let Some(support_gem) = main.gem else {
            return false;
        };
        let Some(group) = skill::active_skill_set(self.doc).and_then(|s| s.groups.get(group_index))
        else {
            return false;
        };
        let waiting = [SkillKey::new(main.skill, main.gem)];
        let martial = self
            .env
            .db
            .get_condition("UsingMartialWeapon", &EvalConfig::default());
        skill::group_active_skills(group, self.data).any(|source| {
            !is_living_lightning_skill(&source, self.data)
                && is_supported_by(&source, support_gem, self.data)
                && self.source_triggers_bolt(main, &source, slot, &waiting, martial)
        })
    }
}
