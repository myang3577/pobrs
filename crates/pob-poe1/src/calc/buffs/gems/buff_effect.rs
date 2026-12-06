//! Effect multipliers of auras and skill buffs (`CalcPerform.lua:2415`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

use super::{
    GemEffect, GlobalEffectMeta, add_mine_modifiers, add_stage_modifiers, level_stats,
    skill_keywords, stat_map_entries, support_gem_bonus, type_ids_of,
};
use crate::calc::buffs::merge_mods;
use crate::calc::modlib::{self, modifier, scale_mod_in_place};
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

/// Builds the skill modifier store for an active skill and its linked supports in the buff pass.
pub(in crate::calc::buffs) fn build_skill_buff_setup<'a>(
    env: &'a Env<'a>,
    active: &GemEffect<'a>,
    linked: &[GemEffect<'a>],
    effective_types: &BTreeSet<String>,
    cfg: &EvalConfig,
    constants: Option<&GameConstantsBundle>,
) -> SkillBuffSetup<'a> {
    let mut active = active.clone();
    let mut skill_db = ModDB::with_parent(&env.db);
    let mut support_globals = Vec::new();
    for support in linked {
        let stats = level_stats(support, constants);
        let source = format!("Skill:{}", support.skill.name);
        let entries = stat_map_entries(support.skill, &stats, constants, &source);
        insert_skill_entries(&mut skill_db, entries, &mut support_globals);
    }
    active.level += support_gem_bonus(&skill_db, cfg, "level");
    active.quality += support_gem_bonus(&skill_db, cfg, "quality");
    let stats = level_stats(&active, constants);
    let active_source = format!("Skill:{}", active.skill.name);
    let active_entries = stat_map_entries(active.skill, &stats, constants, &active_source);
    let mut active_globals = Vec::new();
    insert_skill_entries(&mut skill_db, active_entries, &mut active_globals);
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

/// True when a skill emits an implicit self-buff entry in the aura pass.
pub(in crate::calc::buffs) fn is_synthetic_buff(
    gem: &GemEffect<'_>,
    types: &BTreeSet<String>,
) -> bool {
    let id = &gem.skill.id;
    !id.starts_with("Vaal")
        && !id.starts_with("Azmeri")
        && (types.contains("Aura")
            || types.contains("Herald")
            || gem.skill.name == "Tempest Shield")
}

/// Evaluation config for a skill during the buff and reservation pass.
pub(in crate::calc::buffs) fn skill_cfg(
    gem: &GemEffect<'_>,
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
        skill_name: Some(gem.skill.name.clone()),
        skill_id: Some(gem.skill.id.clone()),
        skill_part: gem.skill_part,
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
