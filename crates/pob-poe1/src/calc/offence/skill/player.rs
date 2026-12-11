//! The player that uses the skills, and the results that several skills read.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use pob_core::mod_db::ModStore;

use super::super::skill_misc::enabled_skills;
use super::super::timing::triggers::sources::Candidate;
use super::super::{SkillDetails, SkillUse, calculate_skill_with, seed_offence_pools};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// The modifiers of the player, with the skills that can trigger other skills.
pub(in super::super) struct Player<'p> {
    env: &'p Env<'p>,
    pub(in super::super) db: &'p dyn ModStore,
    /// Outputs of the player that every skill reads.
    pools: Poe1CalcOutput,
    candidates: OnceCell<Vec<Candidate<'p>>>,
    /// Outputs of the candidates, by the index of the candidate and `SkillUse::waiting`.
    outputs: RefCell<HashMap<(usize, u32), Rc<Poe1CalcOutput>>>,
}

impl<'p> Player<'p> {
    /// `out` has the outputs of the player.
    pub(in super::super) fn new(
        env: &'p Env<'p>,
        db: &'p dyn ModStore,
        out: &Poe1CalcOutput,
    ) -> Self {
        let mut pools = Poe1CalcOutput::default();
        seed_offence_pools(&mut pools, out);
        Self {
            env,
            db,
            pools,
            candidates: OnceCell::new(),
            outputs: RefCell::default(),
        }
    }

    pub(in super::super) const fn env(&self) -> &'p Env<'p> {
        self.env
    }

    /// The enabled skills of the player, in the order of the socket groups.
    pub(in super::super) fn candidates(&self) -> &[Candidate<'p>] {
        self.candidates.get_or_init(|| {
            enabled_skills(self.env)
                .map(|(skill, _)| {
                    let db = skill.mod_db_with_parent(self.env, self.db);
                    let cfg = skill.config();
                    Candidate { skill, db, cfg }
                })
                .collect()
        })
    }

    /// Outputs of a candidate, with its index, when `waiting` skills wait for it.
    pub(in super::super) fn outputs(
        &self,
        (index, candidate): (usize, &Candidate<'_>),
        waiting: u32,
    ) -> Rc<Poe1CalcOutput> {
        let key = (index, waiting);
        if let Some(out) = self.outputs.borrow().get(&key) {
            return Rc::clone(out);
        }
        let mut out = self.pools.clone();
        let usage = SkillUse {
            waiting,
            ..SkillUse::default()
        };
        calculate_skill_with(
            self.env,
            self,
            &candidate.skill,
            usage,
            &mut out,
            SkillDetails::default(),
        );
        let out = Rc::new(out);
        self.outputs.borrow_mut().insert(key, Rc::clone(&out));
        out
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use pob_core::build_xml::BuildDocument;
    use serde_json::json;

    use super::Player;
    use crate::calc::output::Poe1CalcOutput;
    use crate::calc::setup::test_env::empty_inputs;

    #[test]
    fn a_candidate_is_calculated_once_for_each_waiting_count()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut inputs = empty_inputs()?;
        let skill = json!({
            "id": "Source", "name": "Source", "is_support": false, "cast_time": 1.0,
            "skill_types": ["Spell"], "require_skill_types": [], "add_skill_types": [],
            "exclude_skill_types": [], "quality_stats": [], "alt_quality_stats": [],
            "levels": [{"level": 1, "level_requirement": 1, "stat_interpolation": [],
                        "cost": {}, "reservation": {}}],
            "stat_sets": [{"base_flags": ["spell"], "stat_keys": [], "constant_stats": [],
                           "stat_map": {}, "levels": []}],
        });
        inputs.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe1", "upstream_commit": "", "skills": [skill],
        })))?;
        inputs.doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build className="Marauder"/>
            <Skills><Skill enabled="true"><Gem skillId="Source" level="1" enabled="true"/></Skill></Skills>
            <Tree><Spec nodes="1"/></Tree></PathOfBuilding>"#,
        )?;
        let env = inputs.env()?;
        let player = Player::new(&env, &env.db, &Poe1CalcOutput::default());
        let candidate = player.candidates().first().ok_or("no candidate")?;
        let once = player.outputs((0, candidate), 1);
        assert!(Rc::ptr_eq(&once, &player.outputs((0, candidate), 1)));
        assert!(!Rc::ptr_eq(&once, &player.outputs((0, candidate), 2)));
        Ok(())
    }
}
