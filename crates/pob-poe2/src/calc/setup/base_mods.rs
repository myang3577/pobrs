//! Constants of a new character (`calcs.initModDB` and `calcs.buildOutput` upstream).

use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModStore, ModTag, ModType, MultiplierTag, PerStatTag,
    PercentStatTag,
};
use pob_data_gen::constants::{CharacterClass, Poe2Constants, Poe2GameConstants};
use pob_data_gen::tree::TreeClass;

use super::Env;
use crate::calc::config::condition_effects::implied_conditions;
use crate::calc::offense;

/// Highest critical hit chance in percent.
const CRIT_CHANCE_CAP: f64 = 100.0;
/// Highest spell dodge chance in percent. Upstream types it in `CalcSetup.lua:37`; it is not the
/// attack `DodgeChanceCap` of `data.misc`.
pub(in crate::calc) const SPELL_DODGE_CHANCE_MAX: f64 = 75.0;
/// Resistance penalty of the final act, used when the config sets none.
const DEFAULT_RESIST_PENALTY: f64 = -60.0;

/// Creates a `Base` mod with the `Base` source.
fn base(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Base, value).with_source("Base")
}

/// Creates a `Base` mod that scales with the character level: `value * level + offset`.
fn per_level(name: &str, value: f64, offset: f64) -> Mod {
    base(name, value).with_tag(ModTag::Multiplier(MultiplierTag {
        var: "Level".to_owned(),
        base: offset,
        ..MultiplierTag::default()
    }))
}

/// Trap and mine limits of a new character.
fn trap_and_mine_limit_mods(constants: &Poe2Constants) -> Vec<Mod> {
    // Client `GameConstants.TrapBaseLimit` holds the base trap limit (upstream `CalcSetup.lua:1000`
    // looks it up in `characterConstants`, which is nil, so upstream uses 0). There is no mine
    // limit constant in 1.0.
    vec![
        base("ActiveTrapLimit", constants.game_constants.trap_base_limit),
        base("ActiveMineLimit", 0.0),
    ]
}

/// Constants of totems, dodge, and stun buildup of a new character.
fn combat_constant_mods(constants: &Poe2Constants) -> Vec<Mod> {
    let character = &constants.character;
    vec![
        base("TotemPlacementTime", 0.6),
        base("TotemFireResist", 40.0),
        base("TotemColdResist", 40.0),
        base("TotemLightningResist", 40.0),
        base("TotemChaosResist", 20.0),
        base("SpellDodgeChanceMax", SPELL_DODGE_CHANCE_MAX),
        base("Devotion", 0.0),
        base("Tribute", 0.0),
        base("ProjectileCount", 1.0),
        Mod::number(
            "PhysicalHeavyStunBuildup",
            ModType::More,
            character.physical_hit_damage_stun_multiplier,
        )
        .with_source("Physical Damage"),
        Mod::number(
            "EnemyHeavyStunBuildup",
            ModType::More,
            character.melee_hit_damage_stun_multiplier,
        )
        .with_source("Melee Damage")
        .with_flags(ModFlags::MELEE),
    ]
}

/// Mods that scale with the `Tailwind` multiplier, which is limited to 10.
fn tailwind_mods() -> Vec<Mod> {
    let tag = ModTag::Multiplier(MultiplierTag {
        var: "Tailwind".to_owned(),
        limit: Some(10.0),
        ..MultiplierTag::default()
    });
    vec![
        Mod::number("Speed", ModType::Inc, 2.0)
            .with_source("Base")
            .with_flags(ModFlags::ATTACK)
            .with_tag(tag.clone()),
        Mod::number("Speed", ModType::Inc, 2.0)
            .with_source("Base")
            .with_flags(ModFlags::CAST)
            .with_tag(tag.clone()),
        Mod::number("MovementSpeed", ModType::Inc, 1.0)
            .with_source("Base")
            .with_tag(tag.clone()),
        Mod::number("DeflectEffect", ModType::Base, 1.0)
            .with_source("Base")
            .with_tag(tag.clone()),
        Mod::number("Evasion", ModType::Inc, 10.0)
            .with_source("Base")
            .with_tag(tag),
    ]
}

/// Attack, cast, warcry, and totem placement speed from Soul Eater.
fn soul_eater_mods() -> Vec<Mod> {
    let speed = |flags| {
        Mod::number("Speed", ModType::Inc, 1.0)
            .with_source("Base")
            .with_flags(flags)
            .with_tag(ModTag::multiplier("SoulEater"))
    };
    vec![
        base("SoulEaterMax", 50.0),
        speed(ModFlags::ATTACK),
        speed(ModFlags::CAST),
        Mod::number("WarcrySpeed", ModType::Inc, 1.0)
            .with_source("Base")
            .with_keyword_flags(KeywordFlags::WARCRY)
            .with_tag(ModTag::multiplier("SoulEater")),
        Mod::number("TotemPlacementSpeed", ModType::Inc, 1.0)
            .with_source("Base")
            .with_tag(ModTag::multiplier("SoulEater")),
    ]
}

/// Effects of Lunaris Boost. The boost is a condition, so two sources of it do not stack.
fn lunaris_boost_mods(game: &Poe2GameConstants) -> Vec<Mod> {
    [
        Mod::number(
            "PhysicalDamageConvertToCold",
            ModType::Base,
            game.lunaris_boost_physical_to_cold,
        ),
        Mod::number(
            "EnemyFreezeBuildup",
            ModType::Inc,
            game.lunaris_boost_freeze_buildup,
        ),
        Mod::flag("Condition:Empowered"),
        Mod::flag("MaxEmpoweredUptimeRatio"),
    ]
    .map(|modifier| {
        modifier
            .with_source("Lunaris Boost")
            .with_tag(ModTag::condition("LunarisBoosted"))
    })
    .to_vec()
}

/// Bleeding deals more damage to a moving enemy, and when it is aggravated.
fn aggravated_bleed_mod() -> Mod {
    Mod::number("AilmentMagnitude", ModType::More, 100.0)
        .with_source("Base")
        .with_keyword_flags(KeywordFlags::BLEED)
        .with_tag(ModTag::ActorConditionList {
            actor: "enemy".to_owned(),
            var_list: vec!["Moving".to_owned(), "BleedAggravated".to_owned()],
            neg: false,
        })
        .with_tag(ModTag::not_condition("NoExtraBleedDamageToMovingEnemy"))
}

/// Constants that the player and the minions have (`calcs.initModDB` upstream).
pub(in crate::calc) fn actor_base_mods(env: &Env, constants: &Poe2Constants) -> Vec<Mod> {
    let character = &constants.character;
    let mut mods = vec![
        base("CritChanceCap", CRIT_CHANCE_CAP),
        base("BaseBlockChanceMax", character.base_maximum_block),
        base("BaseSpellBlockChanceMax", character.base_maximum_block),
        base("ShockStacksMax", 1.0),
        base("ChillStacksMax", 1.0),
        base("ChargeDuration", 15.0),
        base("InspirationChargesMax", character.maximum_righteous_charges),
        base("BloodChargesMax", character.maximum_blood_scythe_charges),
        base(
            "AilmentThreshold",
            env.game_constants.player_ailment_threshold_life_factor * 100.0,
        )
        .with_tag(ModTag::PercentStat(PercentStatTag {
            stat: "LifeBeforeChaosInoculation".to_owned(),
            percent: Some(1.0),
            ..PercentStatTag::default()
        })),
        base("PowerChargesMax", character.max_power_charges),
        base("FrenzyChargesMax", character.max_frenzy_charges),
        base("EnduranceChargesMax", character.max_endurance_charges),
        base("MaximumRage", env.game_constants.base_maximum_rage),
        base(
            "MaximumSatiated",
            env.game_constants.satiation_base_maximum_stacks,
        ),
        base("WarcryCastTime", 0.8),
        // The Power of a Unique enemy.
        base("MonsterPower", 20.0),
        Mod::flag("ColdCannotHeavyStun").with_source("Base"),
        Mod::flag("Condition:CanSprint")
            .with_source("Base")
            .with_tag(ModTag::not_condition("CannotSprint")),
        Mod::flag("Onslaught")
            .with_source("Base")
            .with_tag(ModTag::condition("Onslaught")),
        Mod::flag("UnholyMight")
            .with_source("Base")
            .with_tag(ModTag::condition("UnholyMight")),
        base("PresenceRadius", character.base_presence_radius),
        base("SurroundedRadius", env.misc.surrounded_radius_base),
        base(
            "SurroundedMinimum",
            env.game_constants
                .base_required_enemies_to_be_considered_surrounded,
        ),
    ];
    mods.extend(implied_conditions());
    for kind in ["Fire", "Cold", "Lightning", "Chaos"] {
        mods.push(base(
            &format!("{kind}ResistMax"),
            character.base_maximum_all_resistances,
        ));
        mods.push(base(
            &format!("Totem{kind}ResistMax"),
            character.base_maximum_all_resistances,
        ));
    }
    mods
}

/// Seeds the database with the constants of a new character (`calcs.initModDB` and
/// `calcs.buildOutput` upstream). The base life and mana come from the class row of the client
/// `Characters` table.
pub(super) fn seed_base(
    env: &mut Env,
    class: &TreeClass,
    character_class: &CharacterClass,
    constants: &Poe2Constants,
) {
    let character = &constants.character;
    let level = f64::from(env.level);
    env.db.state.set_multiplier("Level", level);
    let penalty = env
        .config
        .number("resistancePenalty")
        .unwrap_or(DEFAULT_RESIST_PENALTY);
    let mut mods = vec![
        base("Str", f64::from(class.base_str)),
        base("Dex", f64::from(class.base_dex)),
        base("Int", f64::from(class.base_int)),
        per_level(
            "Life",
            character.life_per_level,
            f64::from(character_class.base_max_life),
        ),
        per_level(
            "Mana",
            character.mana_per_level,
            f64::from(character_class.base_max_mana),
        ),
        base("Spirit", 0.0),
        base("Evasion", character.base_evasion_rating),
        per_level(
            "Accuracy",
            character.accuracy_rating_per_level,
            -character.accuracy_rating_per_level,
        ),
        base("CritMultiplier", character.base_critical_hit_damage_bonus),
        base("ChaosResist", 0.0),
        // Only the player has it, minions do not (`CalcSetup.lua:995`).
        base(
            "MaximumFortification",
            constants.character.base_max_fortification,
        ),
        base("Multiplier:DemonFlameMaximum", 10.0),
        base("EnemyCurseLimit", 1.0),
        base("EnemyMarkLimit", 1.0),
        base("CharmLimit", 0.0),
        base(
            "WardRegenPercent",
            env.game_constants.base_ward_regeneration_percent_per_minute / 60.0,
        ),
        Mod::number(
            "MovementSpeed",
            ModType::Inc,
            character.sprint_movement_speed,
        )
        .with_source("Base")
        .with_tag(ModTag::condition("Sprinting")),
        base("ManaRegen", constants.misc.mana_regen_base)
            .with_tag(ModTag::PerStat(PerStatTag {
                stat: "Mana".to_owned(),
                div: Some(1.0),
                ..PerStatTag::default()
            }))
            .with_tag(ModTag::not_condition("NoInherentManaRegen")),
    ];
    mods.extend(actor_base_mods(env, constants));
    mods.extend(trap_and_mine_limit_mods(constants));
    mods.extend(tailwind_mods());
    // Skill slots and lineage support copies (`CalcSetup.lua:1033-1034`).
    mods.extend([base("SkillSlots", 9.0), base("MaxLineageCount", 1.0)]);
    mods.extend(soul_eater_mods());
    mods.push(aggravated_bleed_mod());
    mods.extend(offense::ancestral_boost_mods(&constants.game_constants));
    mods.extend(lunaris_boost_mods(&constants.game_constants));
    mods.extend(combat_constant_mods(constants));
    for element in ["Fire", "Cold", "Lightning"] {
        mods.push(base(&format!("{element}Resist"), penalty));
    }
    env.db.add_list(&mods);
}
