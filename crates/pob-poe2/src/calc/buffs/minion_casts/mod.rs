//! The buffs, auras, curses, and debuffs that the skills of minions give to the player, the main
//! minion, and the enemy (`CalcPerform.lua:2675-2885`). The main skill's minion is initialized
//! before the buff loop (`CalcPerform.lua:1295-1301`), while other minions use an empty store
//! (`CalcPerform.lua:1276-1283`).

mod effects;

pub(super) use self::effects::extra_aura_mods;

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::{Poe2Constants, StatTag};
use pob_data_gen::game_data::GameDataBundle;

use self::effects::{apply_buff, aura, curse, debuff};
use super::{BuffCollector, SkillPos, skill_cfg};
use crate::calc::setup::Env;
use crate::calc::skill::minions::{
    Minion, MinionKind, Origin, minion_level, minion_skills, stat_set_index,
};
use crate::calc::skill::{self, BuildOptions, GlobalMod, MainSkill, MinionUse, SkillSetup};

/// The main skill's minion initialized before the buff loop (`CalcPerform.lua:1295-1301`), paired
/// with the position of the main skill.
pub(super) struct MainMinion<'a> {
    pub(super) target: SkillPos,
    pub(super) minion: Minion<'a>,
}

/// Initializes the main skill's minion so minion casts can read its modifiers and apply buffs.
pub(super) fn main_minion<'a>(
    env: &'a Env<'a>,
    doc: &'a BuildDocument,
    data: &'a GameDataBundle,
    constants: &Poe2Constants,
) -> Option<MainMinion<'a>> {
    let group_index = skill::main_group_index(doc)?;
    let group = skill::active_skill_set(doc)?.groups.get(group_index)?;
    let entries: Vec<_> = skill::group_active_skills(group, data).collect();
    let last = entries.len().checked_sub(1)?;
    let selected = usize::try_from(group.main_active_skill).map_or(0, |n| n.saturating_sub(1));
    let skill_index = selected.min(last);
    let entry = &entries[skill_index];
    let minion = Minion::new(
        (env, env),
        entry,
        entry.gem,
        group.slot.as_deref(),
        doc,
        data,
        constants,
    )?;
    Some(MainMinion {
        target: SkillPos {
            group: group_index,
            skill: skill_index,
        },
        minion,
    })
}

/// The skill that summons a minion: its skill, setup, level, and position in the skill set.
pub(super) struct Summon<'a> {
    pub(super) main: &'a MainSkill<'a>,
    pub(super) setup: &'a SkillSetup,
    pub(super) level: u32,
    pub(super) pos: SkillPos,
}

/// A buff of a skill: its global modifiers of one type and name (`activeSkill.buffList`).
struct Buff {
    name: String,
    effect_type: String,
    mods: Vec<GlobalMod>,
}

impl Buff {
    /// The buffs of the global modifiers, in the order of their first modifier.
    fn group(globals: Vec<GlobalMod>) -> Vec<Self> {
        let mut buffs: Vec<Self> = Vec::new();
        for gm in globals {
            let same = |buff: &&mut Self| {
                buff.effect_type == gm.effect_type && buff.name == gm.effect_name
            };
            if let Some(buff) = buffs.iter_mut().find(same) {
                buff.mods.push(gm);
            } else {
                buffs.push(Self {
                    name: gm.effect_name.clone(),
                    effect_type: gm.effect_type.clone(),
                    mods: vec![gm],
                });
            }
        }
        buffs
    }

    /// The `GlobalEffect` tag of the first modifier.
    fn global_tag(&self) -> Option<&StatTag> {
        let first = self.mods.first()?;
        first
            .raw_tags
            .iter()
            .find(|tag| tag.tag_type == "GlobalEffect")
    }

    fn is_active_skill_buff(&self) -> bool {
        self.mods.first().is_some_and(|gm| gm.from_active_skill)
    }

    fn apply_minions(&self) -> bool {
        self.mods.first().is_some_and(|gm| gm.scope.minions)
    }

    fn modifiers(&self) -> impl Iterator<Item = Mod> + '_ {
        self.mods.iter().map(|gm| gm.modifier.clone())
    }
}

/// `(1 + inc / 100) * more` of `names` in `db`.
fn mod_effect(db: &ModDB<'_>, names: &[&str], cfg: &EvalConfig) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

/// A skill that a minion uses (`activeMinionSkill`).
struct Cast<'a> {
    player: &'a Env<'a>,
    casting_db: &'a ModDB<'a>,
    env_minion: Option<&'a ModDB<'a>>,
    is_main_minion: bool,
    summon_aura_cannot_affect_self: bool,
    skill_id: &'a str,
    skill_db: &'a ModDB<'a>,
    cfg: &'a EvalConfig,
    setup: &'a SkillSetup,
    /// The name of a specter, which is the source of its auras (`setSpectreSource`).
    specter: Option<&'a str>,
}

impl Cast<'_> {
    fn sum(&self, names: &[&str]) -> f64 {
        self.skill_db.sum(ModType::Inc, names, self.cfg)
    }

    fn more(&self, names: &[&str]) -> f64 {
        self.skill_db.more(names, self.cfg)
    }

    /// `(1 + inc / 100) * more` of `names`.
    fn effect(&self, names: &[&str]) -> f64 {
        mod_effect(self.skill_db, names, self.cfg)
    }

    /// `calcLib.mod(skillModList, skillCfg, "Magnitude")`.
    fn magnitude(&self) -> f64 {
        self.effect(&["Magnitude"])
    }

    fn data(&self, key: &str) -> bool {
        self.setup.data.get(key).is_some_and(|value| *value != 0.0)
    }

    fn env_minion_visible(&self) -> bool {
        self.env_minion
            .is_some_and(|db| !db.flag(&["HiddenMonster"], &EvalConfig::default()))
    }

    /// The source of the auras of a specter.
    fn aura_source(&self, name: &str) -> Option<String> {
        self.specter
            .map(|minion| format!("Spectre:{name} - {minion}"))
    }
}

/// Adds the effects of the skills of the minion `kind` of `summon`.
pub(super) fn collect(
    env: &Env,
    summon: &Summon<'_>,
    kind: &MinionKind<'_>,
    main_minion: Option<&MainMinion<'_>>,
    (data, constants): (&GameDataBundle, &Poe2Constants),
    collector: &mut BuffCollector,
) {
    let level = minion_level(env, summon.setup, summon.level, constants);
    let choice = summon.main.gem.map(|gem| &gem.minion);
    let specter = (kind.origin == Origin::Specter).then_some(kind.def.name.as_str());
    let is_main_minion = main_minion.is_some_and(|m| m.target == summon.pos);
    let env_minion = main_minion.map(|m| &m.minion.env.db);
    let empty = ModDB::new();
    let casting_db = if is_main_minion {
        env_minion.unwrap_or(&empty)
    } else {
        &empty
    };
    let summon_aura_cannot_affect_self = summon
        .setup
        .data
        .get("auraCannotAffectSelf")
        .is_some_and(|value| *value != 0.0);
    let skills = minion_skills(kind, summon.setup, data);
    for (index, minion_skill) in skills.into_iter().enumerate() {
        let minion = MinionUse {
            summon: summon.main.skill,
            summon_types: &summon.setup.types,
            level,
            stat_set_index: stat_set_index(summon.main.skill, (index, minion_skill), choice),
        };
        let options = BuildOptions {
            collect_globals: true,
            include_alt_quality: false,
            minion: Some(minion),
            granted_by_support: false,
            use_default_curse_stats: false,
            level_db: &env.db,
        };
        let group_gems = summon.main.group_gems;
        let mut setup = skill::build_skill(
            minion_skill,
            None,
            group_gems,
            data,
            constants,
            0.0,
            options,
        );
        let buffs = Buff::group(std::mem::take(&mut setup.global_mods));
        if buffs.is_empty() {
            continue;
        }
        let cfg = EvalConfig {
            summon_skill_name: setup.summon_name.clone(),
            ..skill_cfg(minion_skill, &setup.types)
        };
        let mut db = ModDB::with_parent(casting_db);
        db.add_list(&setup.mods);
        // The skill data of the player comes first (`CalcActiveSkill.lua:921-926`).
        setup.apply_skill_data(&env.db, &cfg);
        setup.apply_skill_data(&db, &cfg);
        let cast = Cast {
            player: env,
            casting_db,
            env_minion,
            is_main_minion,
            summon_aura_cannot_affect_self,
            skill_id: &minion_skill.id,
            skill_db: &db,
            cfg: &cfg,
            setup: &setup,
            specter,
        };
        let enabled = cast.data("enable");
        for buff in &buffs {
            match buff.effect_type.as_str() {
                "Buff" if enabled => apply_buff(&cast, buff, collector),
                "Aura" if enabled => aura(&cast, buff, collector),
                "Curse" if enabled => curse(&cast, buff, collector),
                "Debuff" | "AuraDebuff" => debuff(&cast, buff, collector),
                _ => {}
            }
        }
    }
}
