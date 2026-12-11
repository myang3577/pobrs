//! Projectiles, traps, mines, totems, minions, and skill properties.

use pob_core::mod_db::KeywordFlags as KF;

use crate::mod_parser::part::part;
use crate::mod_parser::skill_type::{CREATES_MINION, MINION, TOTEMS_ARE_BALLISTAE};
use crate::mod_parser::tag::{skill, skill_exact, skill_type};

use super::{NameEntry, name, name_with};

pub(super) static SKILLS_NAMES: &[NameEntry] = &[
    // Projectile modifiers
    name("projectile", &["ProjectileCount"]),
    name("projectiles", &["ProjectileCount"]),
    name_with("arrow", &["ProjectileCount"], || part().keywords(KF::ARROW)),
    name_with("arrows", &["ProjectileCount"], || {
        part().keywords(KF::ARROW)
    }),
    name("projectile speed", &["ProjectileSpeed"]),
    name_with("arrow speed", &["ProjectileSpeed"], || {
        part().keywords(KF::ARROW)
    }),
    name("chain ", &["ChainCountMax"]),
    // Totem/trap/mine/brand modifiers
    name("totem placement speed", &["TotemPlacementSpeed"]),
    name("totem life", &["TotemLife"]),
    name("totem duration", &["TotemDuration"]),
    name("maximum number of summoned totems", &["ActiveTotemLimit"]),
    name("maximum number of summoned totems.", &["ActiveTotemLimit"]),
    // Mark plz
    name_with(
        "maximum number of summoned ballista totems",
        &["ActiveBallistaLimit"],
        || part().tag(skill_type(TOTEMS_ARE_BALLISTAE)),
    ),
    name_with(
        "maximum number of summoned searing bond totems",
        &["ActiveTotemLimit"],
        || part().tag(skill("Searing Bond")),
    ),
    name("trap throwing speed", &["TrapThrowingSpeed"]),
    name(
        "trap and mine throwing speed",
        &["TrapThrowingSpeed", "MineLayingSpeed"],
    ),
    name("trap trigger area of effect", &["TrapTriggerAreaOfEffect"]),
    name("trap duration", &["TrapDuration"]),
    name_with(
        "cooldown recovery speed for throwing traps",
        &["CooldownRecovery"],
        || part().keywords(KF::TRAP),
    ),
    name_with(
        "cooldown recovery rate for throwing traps",
        &["CooldownRecovery"],
        || part().keywords(KF::TRAP),
    ),
    name("additional trap", &["TrapThrowCount"]),
    name("additional traps", &["TrapThrowCount"]),
    name("mine laying speed", &["MineLayingSpeed"]),
    name("mine throwing speed", &["MineLayingSpeed"]),
    name(
        "mine detonation area of effect",
        &["MineDetonationAreaOfEffect"],
    ),
    name("mine duration", &["MineDuration"]),
    name("additional mine", &["MineThrowCount"]),
    name("additional mines", &["MineThrowCount"]),
    name("activation frequency", &["BrandActivationFrequency"]),
    name("brand activation frequency", &["BrandActivationFrequency"]),
    name("brand attachment range", &["BrandAttachmentRange"]),
    // Minion modifiers
    name("maximum number of skeletons", &["ActiveSkeletonLimit"]),
    name(
        "maximum number of summoned skeletons",
        &["ActiveSkeletonLimit"],
    ),
    name("maximum number of zombies", &["ActiveZombieLimit"]),
    name("maximum number of raised zombies", &["ActiveZombieLimit"]),
    name("number of zombies allowed", &["ActiveZombieLimit"]),
    name("maximum number of spectres", &["ActiveSpectreLimit"]),
    name("maximum number of raised spectres", &["ActiveSpectreLimit"]),
    name("maximum number of golems", &["ActiveGolemLimit"]),
    name("maximum number of summoned golems", &["ActiveGolemLimit"]),
    name(
        "maximum number of animated weapons",
        &["ActiveAnimatedWeaponLimit"],
    ),
    name(
        "maximum number of summoned raging spirits",
        &["ActiveRagingSpiritLimit"],
    ),
    name(
        "maximum number of raging spirits",
        &["ActiveRagingSpiritLimit"],
    ),
    name("maximum number of raised spiders", &["ActiveSpiderLimit"]),
    name("maximum number of summoned reapers", &["ActiveReaperLimit"]),
    name(
        "maximum number of summoned phantasms",
        &["ActivePhantasmLimit"],
    ),
    name(
        "maximum number of summoned holy relics",
        &["ActiveHolyRelicLimit"],
    ),
    name(
        "maximum number of sentinels of absolution",
        &["ActiveSentinelOfAbsolutionLimit"],
    ),
    name(
        "maximum number of sentinels of dominance",
        &["ActiveSentinelOfDominanceLimit"],
    ),
    name(
        "maximum number of sentinels of purity",
        &["ActiveSentinelOfPurityLimit"],
    ),
    name(
        "maximum number of summoned spectral wolves",
        &["ActiveWolfLimit"],
    ),
    name(
        "maximum number of living lightning",
        &["ActiveLivingLightningLimit"],
    ),
    name(
        "maximum number of holy armaments",
        &["ActiveHolyStrikeMinionLimit"],
    ),
    name("number of summoned arbalists", &["ActiveArbalistLimit"]),
    name_with("minion duration", &["Duration"], || {
        part()
            .tag(skill_type(CREATES_MINION))
            .tag(skill_type(MINION))
    }),
    name_with("skeleton duration", &["Duration"], || {
        part().tag(skill("Summon Skeletons"))
    }),
    name_with("sentinel of dominance duration", &["Duration"], || {
        part().tag(skill("Dominating Blow"))
    }),
    // Other skill modifiers
    name("radius", &["AreaOfEffect"]),
    name("radius of area skills", &["AreaOfEffect"]),
    name("area of effect radius", &["AreaOfEffect"]),
    name("area of effect", &["AreaOfEffect"]),
    name("area of effect of skills", &["AreaOfEffect"]),
    name("area of effect of area skills", &["AreaOfEffect"]),
    name_with(
        "aspect of the spider area of effect",
        &["AreaOfEffect"],
        || part().tag(skill_exact("Aspect of the Spider")),
    ),
    name_with(
        "firestorm explosion area of effect",
        &["AreaOfEffectSecondary"],
        || part().tag(skill("Firestorm")),
    ),
    name("duration", &["Duration"]),
    name("skill effect duration", &["Duration"]),
    name_with("chaos skill effect duration", &["Duration"], || {
        part().keywords(KF::CHAOS)
    }),
    name(
        "soul gain prevention duration",
        &["SoulGainPreventionDuration"],
    ),
    name_with(
        "aspect of the spider debuff duration",
        &["Duration"],
        || part().tag(skill_exact("Aspect of the Spider")),
    ),
    name_with("fire trap burning ground duration", &["Duration"], || {
        part().tag(skill_exact("Fire Trap"))
    }),
    name_with(
        "sentinel of absolution duration",
        &["SecondaryDuration"],
        || part().tag(skill("Absolution")),
    ),
    name("cooldown recovery", &["CooldownRecovery"]),
    name("cooldown recovery speed", &["CooldownRecovery"]),
    name("cooldown recovery rate", &["CooldownRecovery"]),
    name("cooldown use", &["AdditionalCooldownUses"]),
    name("cooldown uses", &["AdditionalCooldownUses"]),
    name("weapon range", &["WeaponRange"]),
    name("metres to weapon range", &["WeaponRangeMetre"]),
    name("metre to weapon range", &["WeaponRangeMetre"]),
    name("melee range", &["MeleeWeaponRange"]),
    name("melee weapon range", &["MeleeWeaponRange"]),
    name(
        "melee weapon and unarmed range",
        &["MeleeWeaponRange", "UnarmedRange"],
    ),
    name(
        "melee weapon and unarmed attack range",
        &["MeleeWeaponRange", "UnarmedRange"],
    ),
    name("melee strike range", &["MeleeWeaponRange", "UnarmedRange"]),
    name(
        "metres to melee strike range",
        &["MeleeWeaponRangeMetre", "UnarmedRangeMetre"],
    ),
    name(
        "metre to melee strike range",
        &["MeleeWeaponRangeMetre", "UnarmedRangeMetre"],
    ),
    name("to deal double damage", &["DoubleDamageChance"]),
    name("to deal triple damage", &["TripleDamageChance"]),
    // Buffs
    name("onslaught effect", &["OnslaughtEffect"]),
    name("effect of onslaught on you", &["OnslaughtEffect"]),
    name("adrenaline duration", &["AdrenalineDuration"]),
    name("effect of tailwind on you", &["TailwindEffectOnSelf"]),
    name("elusive effect", &["ElusiveEffect"]),
    name("effect of elusive on you", &["ElusiveEffect"]),
    name("effect of infusion", &["InfusionEffect"]),
];
