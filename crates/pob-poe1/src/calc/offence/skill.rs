//! Main skill resolution.

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::game_data::{GemDef, SkillDef, SkillLevelDef};

use super::super::buffs::gems::{self, GemEffect};
use super::super::setup::Env;
use super::super::weapon::{self, WeaponData};

/// Unarmed weapon data by class id (`data.unarmedWeaponData`): maximum physical damage.
const UNARMED_MAX: [f64; 7] = [6.0, 8.0, 5.0, 5.0, 6.0, 6.0, 5.0];
const UNARMED_MIN: f64 = 2.0;
const UNARMED_RATE: f64 = 1.2;

/// The skill that the build calculates.
pub(in super::super) struct MainSkill<'a> {
    pub(super) skill: &'a SkillDef,
    pub(super) level: Option<&'a SkillLevelDef>,
    pub(super) weapon: Option<WeaponData>,
    /// The active gem at its effective level.
    effect: GemEffect<'a>,
    /// Support gems of the socket group that can link to the skill.
    supports: Vec<GemEffect<'a>>,
}

fn gem_for<'a>(env: &Env<'a>, spec: &GemSpec) -> Option<&'a GemDef> {
    spec.gem_id
        .as_deref()
        .and_then(|id| env.data.gem_by_id(id))
        .or_else(|| env.data.gem_by_name(&spec.name_spec))
}

impl<'a> MainSkill<'a> {
    /// Finds the active skill of the main socket group.
    pub(in super::super) fn resolve(env: &Env<'a>) -> Option<Self> {
        let doc = env.doc;
        let set = doc
            .skill_sets
            .iter()
            .find(|set| set.id == doc.active_skill_set)
            .or_else(|| doc.skill_sets.first())?;
        let index = usize::try_from(doc.meta.main_socket_group)
            .ok()?
            .checked_sub(1)?;
        let group = set.groups.get(index)?;
        Self::resolve_group(env, group)
    }

    /// Resolves the active skill of any enabled socket group.
    pub(super) fn resolve_group(
        env: &Env<'a>,
        group: &pob_core::build_xml::SkillGroup,
    ) -> Option<Self> {
        if !group.enabled {
            return None;
        }
        let actives: Vec<(&GemSpec, &GemDef)> = group
            .gems
            .iter()
            .filter(|spec| spec.enabled)
            .filter_map(|spec| Some((spec, gem_for(env, spec)?)))
            .filter(|(_, gem)| !gem.is_support)
            .collect();
        let pick = usize::try_from(group.main_active_skill)
            .ok()?
            .saturating_sub(1);
        let (spec, gem) = actives.get(pick).or_else(|| actives.first())?;
        let skill = env.data.skill_for_gem(gem)?;
        let slot = group.slot.as_deref();
        let mut gem_level = spec.level.unwrap_or(1) + gems::level_bonus(&env.db, skill, slot);
        let mut gem_quality = spec.quality.unwrap_or(0) + gems::quality_bonus(&env.db, skill, slot);
        let mut supports: Vec<GemEffect<'a>> = group
            .gems
            .iter()
            .filter(|spec| spec.enabled)
            .filter_map(|spec| {
                let support = env.data.skill_for_gem(gem_for(env, spec)?)?;
                (support.is_support && gems::supports(support, skill)).then(|| GemEffect {
                    skill: support,
                    level: spec.level.unwrap_or(1) + gems::level_bonus(&env.db, support, slot),
                    quality: spec.quality.unwrap_or(0)
                        + gems::quality_bonus(&env.db, support, slot),
                    enable_global: spec.enable_global1,
                })
            })
            .collect();
        for extra in gems::extra_supports(&env.db, env.data, slot) {
            if gems::supports(extra.skill, skill) {
                supports.push(extra);
            }
        }
        let (support_lvl, support_qual) = support_gem_bonuses(env, &supports);
        gem_level += support_lvl;
        gem_quality += support_qual;
        let effect = GemEffect {
            skill,
            level: gem_level,
            quality: gem_quality,
            enable_global: spec.enable_global1,
        };
        let level = skill
            .levels
            .iter()
            .find(|l| l.level == gem_level)
            .or_else(|| {
                skill
                    .levels
                    .iter()
                    .filter(|l| l.level <= gem_level)
                    .max_by_key(|l| l.level)
            })
            .or_else(|| skill.levels.first());
        Some(Self {
            skill,
            level,
            weapon: main_hand(env),
            effect,
            supports,
        })
    }

    /// Stat values of the active gem at its level and quality.
    pub(super) fn stats(&self, env: &Env<'_>) -> std::collections::BTreeMap<String, f64> {
        gems::level_stats(&self.effect, env.constants)
    }

    /// Modifier store of the skill: the player modifiers, the stats of the active gem and the
    /// linked supports, and the enemy penetration of the config (`skillModList`).
    pub(super) fn mod_db<'e>(&self, env: &'e Env<'_>) -> ModDB<'e> {
        let mut db = ModDB::with_parent(&env.db);
        for gem in std::iter::once(&self.effect).chain(&self.supports) {
            let stats = gems::level_stats(gem, env.constants);
            let source = format!("Skill:{}", gem.skill.name);
            for m in gems::stat_map_mods(gem.skill, &stats, env.constants, &source) {
                db.add_mod(m);
            }
        }
        for kind in ["Fire", "Cold", "Lightning"] {
            let pen = env.enemy.penetration(kind);
            if pen != 0.0 {
                let m = pob_core::mod_db::Mod::number(
                    &format!("{kind}Penetration"),
                    ModType::Base,
                    pen,
                );
                db.add_mod(m.with_source("Config"));
            }
        }
        db
    }

    fn has_type(&self, name: &str) -> bool {
        self.skill.skill_types.iter().any(|t| t == name)
    }

    /// True for attack skills.
    pub(in super::super) fn is_attack(&self) -> bool {
        self.has_type("Attack")
    }

    fn skill_keywords(&self, mut keywords: KeywordFlags) -> KeywordFlags {
        const TYPE_KEYWORDS: [(&str, KeywordFlags); 17] = [
            ("Physical", KeywordFlags::PHYSICAL),
            ("Fire", KeywordFlags::FIRE),
            ("Cold", KeywordFlags::COLD),
            ("Lightning", KeywordFlags::LIGHTNING),
            ("Chaos", KeywordFlags::CHAOS),
            ("Aura", KeywordFlags::AURA),
            ("AppliesCurse", KeywordFlags::CURSE),
            ("Warcry", KeywordFlags::WARCRY),
            ("Movement", KeywordFlags::MOVEMENT),
            ("Vaal", KeywordFlags::VAAL),
            ("Minion", KeywordFlags::MINION),
            ("Brand", KeywordFlags::BRAND),
            ("Totem", KeywordFlags::TOTEM),
            ("SummonsTotem", KeywordFlags::TOTEM),
            ("Trap", KeywordFlags::TRAP),
            ("Mine", KeywordFlags::MINE),
            ("Damage", KeywordFlags::HIT),
        ];
        for (name, kw) in TYPE_KEYWORDS {
            if (name != "Damage" || !self.is_attack()) && self.has_type(name) {
                keywords |= kw;
            }
        }
        keywords
    }

    fn apply_weapon_flags(&self, flags: &mut ModFlags, keywords: &mut KeywordFlags) {
        let Some((flag, _, _)) = self
            .weapon
            .as_ref()
            .and_then(|w| weapon::type_info(&w.item_type))
        else {
            return;
        };
        *flags |= flag;
        if self.is_attack() && !flag.contains(ModFlags::UNARMED) {
            *flags |= ModFlags::WEAPON;
        }
        if self.is_attack() && flag.contains(ModFlags::BOW) {
            *keywords |= KeywordFlags::BOW;
            if self.has_type("Projectile") {
                *keywords |= KeywordFlags::ARROW;
            }
        }
    }

    /// Query context for the skill (`skillCfg`).
    pub(in super::super) fn config(&self) -> EvalConfig {
        let (mut flags, mut keywords) = if self.is_attack() {
            (
                ModFlags::ATTACK | ModFlags::HIT,
                KeywordFlags::ATTACK | KeywordFlags::HIT,
            )
        } else {
            (ModFlags::SPELL | ModFlags::CAST, KeywordFlags::SPELL)
        };
        for (name, flag) in [
            ("Melee", ModFlags::MELEE),
            ("Projectile", ModFlags::PROJECTILE),
            ("Area", ModFlags::AREA),
        ] {
            if self.has_type(name) {
                flags |= flag;
            }
        }
        if !self.is_attack() && self.has_type("Damage") {
            flags |= ModFlags::HIT;
        }
        if self.has_type("Melee") && flags.contains(ModFlags::HIT) {
            flags |= ModFlags::MELEE_HIT;
        }
        keywords = self.skill_keywords(keywords);
        self.apply_weapon_flags(&mut flags, &mut keywords);
        let mut conditions = std::collections::HashMap::new();
        if self.is_attack() {
            conditions.insert("MainHandAttack".to_owned(), true);
        }
        EvalConfig {
            flags,
            keyword_flags: keywords,
            skill_types: self.effect.type_ids(),
            conditions,
            skill_name: Some(self.skill.name.clone()),
            skill_id: Some(self.skill.id.clone()),
            ..EvalConfig::default()
        }
    }

    /// Extra attack speed from the gem level, as a `MORE` multiplier.
    pub(super) fn speed_more(&self) -> f64 {
        let percent = self
            .level
            .and_then(|l| l.attack_speed_multiplier)
            .unwrap_or(0.0);
        if self.is_attack() {
            1.0 + percent / 100.0
        } else {
            1.0
        }
    }

    /// Time of one use at the base rate, in seconds.
    pub(super) fn base_time(&self, _env: &Env<'_>) -> f64 {
        if self.is_attack() {
            self.weapon.as_ref().map_or(0.0, |w| 1.0 / w.attack_rate)
        } else {
            self.skill.cast_time.unwrap_or(0.0)
        }
    }

    /// Base critical strike chance in percent.
    pub(super) fn base_crit(&self, _env: &Env<'_>) -> f64 {
        if self.is_attack() {
            self.weapon.as_ref().map_or(0.0, |w| w.crit_chance)
        } else {
            self.level.and_then(|l| l.crit_chance).unwrap_or(0.0)
        }
    }
}

/// Main hand weapon, or the class unarmed attack.
fn support_gem_bonuses(env: &Env<'_>, supports: &[GemEffect<'_>]) -> (u32, u32) {
    let mut db = ModDB::with_parent(&env.db);
    for support in supports {
        let stats = gems::level_stats(support, env.constants);
        let source = format!("Support:{}", support.skill.name);
        for m in gems::stat_map_mods(support.skill, &stats, env.constants, &source) {
            db.add_mod(m);
        }
    }
    let cfg = EvalConfig::default();
    (
        gems::support_gem_bonus(&db, &cfg, "level"),
        gems::support_gem_bonus(&db, &cfg, "quality"),
    )
}

fn main_hand(env: &Env<'_>) -> Option<WeaponData> {
    if let Some(weapon) = env.item("Weapon 1").and_then(|item| item.weapon.clone()) {
        return Some(weapon);
    }
    let max = usize::try_from(env.class_id)
        .ok()
        .and_then(|i| UNARMED_MAX.get(i))
        .copied()?;
    let mut damage = [(0.0, 0.0); 5];
    damage[0] = (UNARMED_MIN, max);
    Some(WeaponData {
        item_type: "None".to_owned(),
        damage,
        attack_rate: UNARMED_RATE,
        crit_chance: 0.0,
    })
}
