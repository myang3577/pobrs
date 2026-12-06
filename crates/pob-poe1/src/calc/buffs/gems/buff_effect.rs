//! Effect multipliers of auras and skill buffs (`CalcPerform.lua:2415`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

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

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};

    use super::buff_scale;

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
