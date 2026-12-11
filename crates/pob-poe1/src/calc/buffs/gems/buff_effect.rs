//! Effect multipliers of auras and skill buffs (`CalcPerform.lua:2415`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::SkillDef;

use super::{
    GemEffect, GlobalEffectMeta, add_extra_stats, add_mine_modifiers, add_stage_modifiers,
    add_support_level_mods, level_stats, skill_keywords, stat_map_entries, support_gem_bonus,
    type_ids_of,
};
use crate::calc::buffs::{merge_mods, same_mod_params};
use crate::calc::modlib::{self, modifier, scale_mod_in_place, skill_data_flag, skill_data_num};
use crate::calc::setup::Env;

/// Skill modifier store and collected global entries for one active skill in the buff pass.
pub(in crate::calc::buffs) struct SkillBuffSetup<'a> {
    pub(in crate::calc::buffs) active: GemEffect<'a>,
    pub(in crate::calc::buffs) skill_db: ModDB<'a>,
    pub(in crate::calc::buffs) stats: BTreeMap<String, f64>,
    pub(in crate::calc::buffs) active_globals: Vec<(Mod, GlobalEffectMeta)>,
    pub(in crate::calc::buffs) support_globals: Vec<(Mod, GlobalEffectMeta)>,
    pub(in crate::calc::buffs) active_mine_count: Option<f64>,
}

fn insert_skill_entries(
    skill_db: &mut ModDB<'_>,
    entries: Vec<(Mod, Option<GlobalEffectMeta>)>,
    globals: &mut Vec<(Mod, GlobalEffectMeta)>,
) {
    for (m, meta) in entries {
        if let Some(meta) = meta {
            globals.push((m, meta));
        } else {
            skill_db.add_mod(m);
        }
    }
}

/// Adds the `ExtraSkillMod` modifiers that the buff of the skill gives to `globals`. They raise
/// the equal modifiers of the buff.
fn add_extra_effects(
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    source: &str,
    globals: &mut Vec<(Mod, GlobalEffectMeta)>,
) {
    for mut m in modlib::extra_skill_mods(skill_db, cfg) {
        let Some((index, effect_type, effect_name)) = modlib::global_effect(&m) else {
            continue;
        };
        let meta = GlobalEffectMeta {
            effect_type: effect_type.to_owned(),
            effect_name: (!effect_name.is_empty()).then(|| effect_name.to_owned()),
            ..GlobalEffectMeta::default()
        };
        m.tags.remove(index);
        m.source.get_or_insert_with(|| source.to_owned());
        let equal = globals.iter_mut().find(|(own, own_meta)| {
            matches!(m.mod_type, ModType::Base | ModType::Inc)
                && own_meta.effect_type == meta.effect_type
                && own_meta.effect_name == meta.effect_name
                && same_mod_params(own, &m)
        });
        if let Some((own, _)) = equal
            && let (Some(a), Some(b)) = (own.value.as_number(), m.value.as_number())
        {
            own.value = ModValue::Number(a + b);
        } else {
            globals.push((m, meta));
        }
    }
}

/// Builds the skill modifier store for an active skill and its linked supports in the buff pass.
pub(in crate::calc::buffs) fn build_skill_buff_setup<'a>(
    env: &'a Env<'a>,
    active: &GemEffect<'a>,
    linked: &[GemEffect<'a>],
    effective_types: &BTreeSet<String>,
    cfg: &EvalConfig,
    constants: &Poe1Constants,
) -> SkillBuffSetup<'a> {
    let mut active = active.clone();
    let mut skill_db = ModDB::with_parent(&env.db);
    let mut support_globals = Vec::new();
    for support in linked {
        let stats = level_stats(support, constants);
        let source = format!("Skill:{}", support.skill.name);
        let entries = stat_map_entries(support.skill, &stats, constants, &source);
        insert_skill_entries(&mut skill_db, entries, &mut support_globals);
        add_support_level_mods(&mut skill_db, support);
    }
    active.add_support_bonus(
        support_gem_bonus(&skill_db, cfg, "level"),
        support_gem_bonus(&skill_db, cfg, "quality"),
    );
    let mut stats = level_stats(&active, constants);
    add_extra_stats(&mut stats, &skill_db, cfg);
    let active_source = format!("Skill:{}", active.skill.name);
    let active_entries = stat_map_entries(active.skill, &stats, constants, &active_source);
    let mut active_globals = Vec::new();
    insert_skill_entries(&mut skill_db, active_entries, &mut active_globals);
    add_extra_effects(&skill_db, cfg, &active_source, &mut active_globals);
    modlib::add_extra_skill_mods(&mut skill_db, cfg);
    let active_mine_count =
        add_mine_modifiers(&mut skill_db, effective_types, active.skill_mine_count);
    add_stage_modifiers(&mut skill_db, active.skill, cfg, active.skill_stage_count);
    SkillBuffSetup {
        active,
        skill_db,
        stats,
        active_globals,
        support_globals,
        active_mine_count,
    }
}

/// Evaluation config for a skill during the buff and reservation pass.
pub(in crate::calc::buffs) fn skill_cfg(
    gem: &GemEffect<'_>,
    types: &BTreeSet<String>,
    slot: Option<&str>,
) -> EvalConfig {
    EvalConfig {
        gem_keywords: gem.tags.iter().cloned().collect(),
        ..skill_type_cfg(gem.skill, gem.skill_part, types, slot)
    }
}

/// Evaluation config for `skill` with its effective `SkillType` set `types`.
pub(in crate::calc::buffs) fn skill_type_cfg(
    skill: &SkillDef,
    skill_part: Option<u32>,
    types: &BTreeSet<String>,
    slot: Option<&str>,
) -> EvalConfig {
    let base_kw = if types.contains("Attack") {
        KeywordFlags::ATTACK | KeywordFlags::HIT
    } else if types.contains("Spell") {
        KeywordFlags::SPELL
    } else {
        KeywordFlags::NONE
    };
    EvalConfig {
        keyword_flags: skill_keywords(types, base_kw),
        skill_name: Some(
            skill
                .name
                .strip_prefix("Vaal ")
                .unwrap_or(&skill.name)
                .to_owned(),
        ),
        skill_id: Some(skill.id.clone()),
        skill_part,
        skill_types: type_ids_of(types),
        slot_name: slot.map(str::to_owned),
        ..EvalConfig::default()
    }
}

const AURA_EFFECT: [&str; 6] = [
    "AuraEffect",
    "BuffEffect",
    "BuffEffectOnSelf",
    "AuraEffectOnSelf",
    "AuraBuffEffect",
    "SkillAuraEffectOnSelf",
];

const BUFF_EFFECT: [&str; 3] = ["BuffEffect", "BuffEffectOnSelf", "BuffEffectOnPlayer"];

/// Effect multiplier of an aura (`inc` and `more` of aura effect modifiers).
pub(in crate::calc::buffs) fn aura_scale(skill_db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let inc = skill_db.sum(ModType::Inc, &AURA_EFFECT, cfg);
    ((1.0 + inc / 100.0) * skill_db.more(&AURA_EFFECT, cfg)).max(0.0)
}

/// Effect multiplier of a non-aura skill buff (`CalcPerform.lua:2415`). Buffs that a support
/// created first (`activeSkillBuff` unset) scale with the player's modifiers only; the effect
/// of the buff by name always reads the skill.
pub(in crate::calc::buffs) fn buff_scale(
    player_db: &ModDB<'_>,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    buff_name: &str,
    active_skill_buff: bool,
) -> f64 {
    let (store, store_cfg): (&dyn ModStore, EvalConfig) = if active_skill_buff {
        (skill_db, cfg.clone())
    } else {
        (player_db, EvalConfig::default())
    };
    let specific = format!("{}Effect", buff_name.replace(' ', ""));
    let inc = store.sum(ModType::Inc, &BUFF_EFFECT, &store_cfg)
        + skill_db.sum(ModType::Inc, &[specific.as_str()], &store_cfg);
    ((1.0 + inc / 100.0) * store.more(&BUFF_EFFECT[..2], &store_cfg)).max(0.0)
}

/// Power that the warcries of the player have.
pub(in crate::calc::buffs) fn warcry_power(player_db: &ModDB<'_>) -> f64 {
    let global = EvalConfig::default();
    player_db
        .override_val(&["WarcryPower"], &global)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| {
            let base = player_db.sum(ModType::Base, &["WarcryPower"], &global);
            let inc = player_db.sum(ModType::Inc, &["WarcryPower"], &global);
            let min_power = player_db.sum(ModType::Base, &["MinimumWarcryPower"], &global);
            (base * (1.0 + inc / 100.0)).max(min_power)
        })
}

/// Effect multiplier of a warcry buff on the player, without its power: `BuffEffect` and the
/// uptime (`CalcPerform.lua:2476-2500`).
pub(in crate::calc::buffs) fn warcry_scale(
    player_db: &ModDB<'_>,
    skill_db: &ModDB<'_>,
    active: &GemEffect<'_>,
    cfg: &EvalConfig,
) -> f64 {
    let uptime = warcry_uptime(player_db, skill_db, active, cfg);
    let inc = skill_db.sum(ModType::Inc, &BUFF_EFFECT, cfg);
    let more = skill_db.more(&BUFF_EFFECT[..2], cfg);
    ((1.0 + inc / 100.0) * more).max(0.0) * uptime
}

/// Share of the time that a warcry buff is active.
pub(in crate::calc::buffs) fn warcry_uptime(
    player_db: &ModDB<'_>,
    skill_db: &ModDB<'_>,
    active: &GemEffect<'_>,
    cfg: &EvalConfig,
) -> f64 {
    if player_db.flag(&["Condition:WarcryMaxHit"], &EvalConfig::default()) {
        return 1.0;
    }
    let duration_mod = modifier(skill_db, cfg, &["Duration", "PrimaryDuration"]).max(0.0);
    let duration_base = skill_data_num(skill_db, cfg, "duration").unwrap_or(0.0)
        + skill_db.sum(ModType::Base, &["Duration", "PrimaryDuration"], cfg);
    let full_duration = duration_base * duration_mod;
    let base_cooldown = skill_data_num(skill_db, cfg, "cooldown")
        .or_else(|| active.level_def().and_then(|l| l.cooldown))
        .unwrap_or(0.0);
    let actual_cooldown = skill_db
        .override_val(&["CooldownRecovery"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| {
            let added = skill_db.sum(ModType::Base, &["CooldownRecovery"], cfg);
            let recovery = modifier(skill_db, cfg, &["CooldownRecovery"]);
            if recovery <= 0.0 {
                f64::INFINITY
            } else {
                (base_cooldown + added) / recovery
            }
        });
    if actual_cooldown <= 0.0 {
        1.0
    } else {
        (full_duration / actual_cooldown).clamp(0.0, 1.0)
    }
}

/// Active-skill metadata collected during the buff pass (`HexDoomLimit`, minion limits, Bonechill).
#[derive(Default)]
pub(in crate::calc::buffs) struct ActiveSkillMeta {
    pub(in crate::calc::buffs) hex_doom_limit: Option<f64>,
    pub(in crate::calc::buffs) minion_limits: BTreeMap<&'static str, f64>,
    pub(in crate::calc::buffs) has_bonechill: bool,
}

impl ActiveSkillMeta {
    pub(in crate::calc::buffs) fn record(
        &mut self,
        player_db: &ModDB<'_>,
        types: &BTreeSet<String>,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
    ) {
        if types.contains("Hex")
            && types.contains("AppliesCurse")
            && !types.contains("TotemCastsWhenNotDetached")
        {
            let max_doom = skill_db.sum(ModType::Base, &["MaxDoom"], cfg);
            self.hex_doom_limit = Some(self.hex_doom_limit.map_or(max_doom, |v| v.max(max_doom)));
        }
        for (applies, key) in [
            (types.contains("Golem"), "ActiveGolemLimit"),
            (
                types.contains("CreatesSentinelMinion") && types.contains("Herald"),
                "ActiveSentinelOfPurityLimit",
            ),
        ] {
            if applies {
                let count = player_db
                    .override_val(&[key], cfg)
                    .and_then(|v| v.as_number())
                    .unwrap_or_else(|| {
                        modlib::value(skill_db, cfg, key)
                            * skill_db.more(&["ActiveMinionLimit"], cfg)
                    })
                    .floor()
                    .max(0.0);
                self.minion_limits
                    .entry(key)
                    .and_modify(|v| *v = v.max(count))
                    .or_insert(count);
            }
        }
        let can_chill = types.contains("ChillingArea")
            || types.contains("NonHitChill")
            || !skill_db.flag(&["CannotChill"], cfg);
        if skill_data_flag(skill_db, cfg, "supportBonechill") && can_chill {
            self.has_bonechill = true;
        }
    }
}

/// Defence and resistance bonuses that active auras grant to the main skill's totem.
pub(in crate::calc::buffs) struct TotemAuras {
    enabled: bool,
    mods: BTreeMap<String, Vec<Mod>>,
}

impl TotemAuras {
    pub(in crate::calc::buffs) fn new(env: &Env<'_>) -> Self {
        let enabled = !env.db.flag(
            &[
                "SelfAurasCannotAffectAllies",
                "SelfAuraSkillsCannotAffectAllies",
            ],
            &EvalConfig::default(),
        ) && crate::calc::offence::main_skill_is_totem(env);
        Self {
            enabled,
            mods: BTreeMap::new(),
        }
    }

    /// Copies an aura modifier to the totem when it grants armour, evasion, energy shield, or a
    /// resistance (`CalcPerform.lua:2629`).
    pub(in crate::calc::buffs) fn add(
        &mut self,
        name: &str,
        m: &Mod,
        unscalable: bool,
        db: &dyn ModStore,
        cfg: &EvalConfig,
    ) {
        let copied = matches!(m.name.as_str(), "Armour" | "Evasion" | "EnergyShield")
            || m.name.ends_with("Resist")
            || m.name.ends_with("ResistMax");
        if !self.enabled || !copied {
            return;
        }
        let mut totem_mod = m.clone();
        totem_mod.name = format!("Totem{}", m.name);
        if !unscalable {
            let scale = modifier(db, cfg, &["AuraEffect", "BuffEffect", "AuraBuffEffect"]);
            scale_mod_in_place(&mut totem_mod, scale.max(0.0));
        }
        merge_mods(&mut self.mods, name.to_owned(), vec![totem_mod]);
    }

    pub(in crate::calc::buffs) fn apply(self, db: &mut ModDB<'_>) {
        for m in self.mods.into_values().flatten() {
            db.add_mod(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};

    use super::{TotemAuras, buff_scale};

    #[test]
    fn totems_receive_defence_and_resistance_auras_with_aura_effect() {
        let mut totem = TotemAuras {
            enabled: true,
            mods: BTreeMap::new(),
        };
        let skill = db(&[("AuraEffect", ModType::Inc, 50.0)]);
        let cfg = EvalConfig::default();
        for (aura, name) in [
            ("Determination", "Armour"),
            ("Grace", "Evasion"),
            ("Discipline", "EnergyShield"),
            ("Purity of Fire", "FireResist"),
            ("Purity of Fire", "FireResistMax"),
            ("Haste", "Speed"),
        ] {
            let m = Mod::number(name, ModType::Base, 100.0);
            totem.add(aura, &m, false, &skill, &cfg);
        }
        let mut player = ModDB::new();
        totem.apply(&mut player);
        for name in [
            "Armour",
            "Evasion",
            "EnergyShield",
            "FireResist",
            "FireResistMax",
        ] {
            let totem_name = format!("Totem{name}");
            assert_eq!(
                player.sum(ModType::Base, &[totem_name.as_str()], &cfg),
                150.0
            );
        }
        assert_eq!(player.sum(ModType::Base, &["TotemSpeed"], &cfg), 0.0);
    }

    fn db(mods: &[(&str, ModType, f64)]) -> ModDB<'static> {
        let mut db = ModDB::new();
        for (name, mod_type, value) in mods {
            db.add_mod(Mod::number(name, *mod_type, *value));
        }
        db
    }

    #[test]
    fn buff_that_a_support_created_first_scales_with_the_player_only() {
        let player = db(&[("BuffEffect", ModType::Inc, 20.0)]);
        let skill = db(&[
            ("BuffEffect", ModType::Inc, 50.0),
            ("ExampleBuffEffect", ModType::Inc, 10.0),
        ]);
        let cfg = EvalConfig::default();
        // The active skill buff reads the skill: 50 + the named effect 10.
        let own = buff_scale(&player, &skill, &cfg, "Example Buff", true);
        assert!((own - 1.6).abs() < 1e-9);
        // A support-first buff reads the player: 20 + the named effect 10.
        let support_first = buff_scale(&player, &skill, &cfg, "Example Buff", false);
        assert!((support_first - 1.3).abs() < 1e-9);
    }
    #[test]
    fn support_first_named_effect_uses_default_config() {
        let player = ModDB::new();
        let mut skill = ModDB::new();
        skill.add_mod(
            Mod::number("ExampleBuffEffect", ModType::Inc, 50.0)
                .with_tag(ModTag::skill_name(&["Example Skill"])),
        );
        let cfg = EvalConfig {
            skill_name: Some("Example Skill".to_owned()),
            ..EvalConfig::default()
        };
        assert_eq!(buff_scale(&player, &skill, &cfg, "Example Buff", true), 1.5);
        assert_eq!(
            buff_scale(&player, &skill, &cfg, "Example Buff", false),
            1.0
        );
    }
}
