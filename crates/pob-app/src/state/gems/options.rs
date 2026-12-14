//! The level, quality, and corruption of a new gem from the Gem Options of the build
//! (`SkillsTab:ProcessGemLevel` of each game).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, DefaultGemLevel, GemOptions, GemSpec};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};

use super::MAX_FORM_LEVEL;
use crate::{AppError, AppState};

impl AppState {
    /// Sets the Gem Options of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, or an option is not a choice of the game of
    /// the build.
    pub fn set_gem_options(&mut self, options: GemOptions) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            if !options.is_valid(doc.game) {
                return Err(AppError::InvalidInput(format!(
                    "{options:?} are not Gem Options of {:?}",
                    doc.game
                )));
            }
            doc.gem_options = options;
            Ok(())
        })
    }
}

/// The settings of a new gem that the Gem Options choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NewGemDefaults {
    /// Gem level.
    pub level: u32,
    /// Gem quality.
    pub quality: u32,
    /// `PoE` 2 corruption level: `1` for Corrupted Maximum, else `0`.
    pub corrupt_level: i32,
}

impl NewGemDefaults {
    /// Writes the defaults into a gem.
    pub(crate) fn apply(self, gem: &mut GemSpec) {
        gem.level = Some(self.level);
        gem.quality = Some(self.quality);
        gem.corrupt_level = self.corrupt_level;
        gem.corrupted = self.corrupt_level != 0;
    }
}

/// The level of `skill` that the character level allows: the highest level up to the natural
/// maximum whose level requirement the character meets, else 1.
fn character_level_gem_level(gem: &GemDef, skill: Option<&SkillDef>, character_level: u32) -> u32 {
    let Some(skill) = skill else {
        return gem.natural_max_level;
    };
    let level_of = |level: u32| skill.levels.iter().find(|each| each.level == level);
    let top = if level_of(gem.natural_max_level).is_some() {
        gem.natural_max_level
    } else {
        u32::try_from(skill.levels.len()).unwrap_or(u32::MAX)
    };
    (1..=top)
        .rev()
        .find(|&level| {
            level_of(level).is_some_and(|each| each.level_requirement <= character_level)
        })
        .unwrap_or(1)
}

/// The defaults of a new `gem` in `doc`.
pub(crate) fn new_gem_defaults(
    doc: &BuildDocument,
    data: &GameDataBundle,
    gem: &GemDef,
) -> NewGemDefaults {
    let options = &doc.gem_options;
    let skill = data.skill_by_id(&gem.granted_effect_id);
    let natural = gem.natural_max_level;
    let is_plus_version = skill.is_some_and(|skill| skill.plus_version_of.is_some());
    let (level, corrupt_level) = match (options.default_gem_level, doc.game) {
        (DefaultGemLevel::LevelOne, _) => (1, 0),
        (DefaultGemLevel::CorruptedMaximum, _) if is_plus_version => (natural, 0),
        (DefaultGemLevel::AwakenedMaximum, _) | (DefaultGemLevel::CorruptedMaximum, Game::Poe1) => {
            (natural + 1, 0)
        }
        // A `PoE` 2 gem gains its corrupted level from the corruption, not from its level.
        (DefaultGemLevel::CorruptedMaximum, Game::Poe2) => (natural, 1),
        (DefaultGemLevel::NormalMaximum, _) => (natural, 0),
        (DefaultGemLevel::CharacterLevel, _) => {
            (character_level_gem_level(gem, skill, doc.meta.level), 0)
        }
    };
    NewGemDefaults {
        level: level.clamp(1, MAX_FORM_LEVEL),
        quality: options.default_gem_quality,
        corrupt_level,
    }
}

/// The level requirement of the first level of `skill`, 1 when unknown. Match Character Level hides
/// the gems whose first level needs a higher character level (`GemSelectControl:PopulateGemList`).
pub(crate) fn first_level_requirement(skill: Option<&SkillDef>) -> u32 {
    skill
        .and_then(|skill| skill.levels.first())
        .map_or(1, |level| level.level_requirement)
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_core::build_xml::{DefaultGemLevel, GemOptions, GemSpec, SupportGemTypes};
    use serde_json::json;

    use super::super::GemPick;
    use super::super::edits_tests::{active_gem, spell_skill, support_skill};
    use crate::AppState;
    use crate::state::edit::active_skill_set_ref;
    use crate::tests::bundle;

    type Failure = Box<dyn std::error::Error>;

    /// A level 30 build of `game` with one empty group. Its gems have a natural maximum of 20,
    /// and their level `n` needs character level `2 * n`. `Awakened` is a plus version.
    fn state(game: Game) -> Result<AppState, Failure> {
        let mut active = spell_skill("Spark", 10.0, &[], &json!([]));
        let level = active["levels"][0].clone();
        active["levels"] = (1..=21)
            .map(|number| {
                let mut level = level.clone();
                level["level"] = json!(number);
                level["level_requirement"] = json!(number * 2);
                level
            })
            .collect();
        let mut awakened = support_skill("Awakened", "Spell");
        awakened["plus_version_of"] = json!("Spark");
        let mut support_gem = active_gem("Awakened", "Awakened");
        support_gem["is_support"] = json!(true);
        let mut game_bundle = bundle(game)?;
        game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": game, "upstream_commit": "test",
            "gems": [active_gem("Spark", "Spark"), support_gem],
            "skills": [active, awakened],
        })))?;
        let (root, class) = match game {
            Game::Poe1 => ("PathOfBuilding", "Marauder"),
            Game::Poe2 => ("PathOfBuilding2", "Sorceress"),
        };
        let mut state = AppState::new();
        state.load_bundle(game_bundle);
        state.import_build(&format!(
            "<{root}><Build level=\"30\" className=\"{class}\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
             <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">\
             <Skill enabled=\"true\"/></SkillSet></Skills></{root}>"
        ))?;
        Ok(state)
    }

    /// The gem that `add_gem` adds without a level or quality under `level`.
    fn added(game: Game, name: &str, level: DefaultGemLevel) -> Result<GemSpec, Failure> {
        let mut state = state(game)?;
        state.set_gem_options(GemOptions {
            default_gem_level: level,
            default_gem_quality: 20,
            ..GemOptions::default()
        })?;
        state.add_gem(0, &GemPick::named(name), None, None)?;
        let doc = state.active_build_ref()?;
        let gem = active_skill_set_ref(doc).and_then(|set| set.groups[0].gems.last());
        Ok(gem.ok_or("no gem")?.clone())
    }

    #[test]
    fn a_new_gem_takes_the_default_level_and_quality_of_poe1() -> Result<(), Failure> {
        let level = |name, choice| Ok::<_, Failure>(added(Game::Poe1, name, choice)?.level);
        assert_eq!(level("Spark", DefaultGemLevel::NormalMaximum)?, Some(20));
        assert_eq!(level("Spark", DefaultGemLevel::CorruptedMaximum)?, Some(21));
        assert_eq!(
            level("Awakened", DefaultGemLevel::CorruptedMaximum)?,
            Some(20)
        );
        assert_eq!(
            level("Awakened", DefaultGemLevel::AwakenedMaximum)?,
            Some(21)
        );
        assert_eq!(level("Spark", DefaultGemLevel::LevelOne)?, Some(1));
        // Level 15 needs character level 30.
        assert_eq!(level("Spark", DefaultGemLevel::CharacterLevel)?, Some(15));
        let gem = added(Game::Poe1, "Spark", DefaultGemLevel::NormalMaximum)?;
        assert_eq!((gem.quality, gem.corrupted), (Some(20), false));
        Ok(())
    }

    #[test]
    fn poe2_corrupted_maximum_corrupts_the_gem() -> Result<(), Failure> {
        let gem = added(Game::Poe2, "Spark", DefaultGemLevel::CorruptedMaximum)?;
        assert_eq!(
            (gem.level, gem.corrupt_level, gem.corrupted),
            (Some(20), 1, true)
        );
        let gem = added(Game::Poe2, "Spark", DefaultGemLevel::NormalMaximum)?;
        assert_eq!(
            (gem.level, gem.corrupt_level, gem.corrupted),
            (Some(20), 0, false)
        );
        Ok(())
    }

    #[test]
    fn a_given_level_and_quality_win_over_the_defaults() -> Result<(), Failure> {
        let mut state = state(Game::Poe1)?;
        state.add_gem(0, &GemPick::named("Spark"), Some(7), Some(3))?;
        let doc = state.active_build_ref()?;
        let gem = &active_skill_set_ref(doc).ok_or("no set")?.groups[0].gems[0];
        assert_eq!((gem.level, gem.quality), (Some(7), Some(3)));
        Ok(())
    }

    #[test]
    fn rejects_options_of_the_other_game_and_undoes_a_change() -> Result<(), Failure> {
        let mut state = state(Game::Poe2)?;
        let lineage = GemOptions {
            show_support_gem_types: SupportGemTypes::Lineage,
            ..GemOptions::default()
        };
        for wrong in [
            GemOptions {
                default_gem_level: DefaultGemLevel::LevelOne,
                ..GemOptions::default()
            },
            GemOptions {
                show_support_gem_types: SupportGemTypes::Exceptional,
                ..GemOptions::default()
            },
            GemOptions {
                default_gem_quality: 24,
                ..GemOptions::default()
            },
        ] {
            assert!(state.set_gem_options(wrong).is_err());
        }
        state.set_gem_options(lineage)?;
        assert_eq!(state.active_build_ref()?.gem_options, lineage);
        state.undo()?;
        assert_eq!(state.active_build_ref()?.gem_options, GemOptions::default());
        Ok(())
    }
}
