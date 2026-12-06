//! Names for costs, reservation, auras, buffs, charges, leech, projectiles, area, duration,
//! cooldown, range, and condition flags.

use crate::mod_parser::spec::{NameEntry as N, TagSpec, skill_type};
use pob_core::mod_db::{KeywordFlags, ModFlags};

pub(in crate::mod_parser) static EFFECTS_NAMES: &[N] = &[
    N::new("omniscience", &["Omni"]),
    N::new(
        "life regeneration also applies to energy shield",
        &["LifeRegenAppliesToEnergyShield"],
    ),
    N::new("mana cost of", &["ManaCost"]),
    N::new("mana cost of attacks", &["ManaCost"]).tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("total mana cost", &["ManaCost"]),
    N::new("souls per use", &["SoulCost"]),
    N::new("cost of retaliation skills", &["Cost"])
        .tags(&[TagSpec::Skill(skill_type::RETALIATION)]),
    N::new("life cost efficiency of attacks", &["LifeCostEfficiency"])
        .tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("life cost efficiency of spells", &["LifeCostEfficiency"])
        .tags(&[TagSpec::Skill(skill_type::SPELL)]),
    N::new("soul cost efficiency", &["SoulCostEfficiency"]),
    N::new("soul cost efficiency of skills", &["SoulCostEfficiency"]),
    N::new("rage cost efficiency", &["RageCostEfficiency"]),
    N::new("rage cost efficiency of skills", &["RageCostEfficiency"]),
    N::new("life reserved", &["LifeReserved"]),
    N::new("reservation of skills", &["Reserved"]),
    N::new("mana reservation if cast as an aura", &["ManaReserved"])
        .tags(&[TagSpec::Skill(skill_type::AURA)]),
    N::new("reservation if cast as an aura", &["Reserved"])
        .tags(&[TagSpec::Skill(skill_type::AURA)]),
    N::new("reservation", &["Reserved"]),
    N::new(
        "to double stun duration",
        &["DoubleEnemyStunDurationChance"],
    ),
    N::new("aura effect", &["AuraEffect"]),
    N::new("effect of your curses", &["CurseEffect"]),
    N::new("effect of auras from mines", &["AuraEffect"]).keywords(KeywordFlags::MINE.bits()),
    N::new("effect of auras from your vaal skills", &["AuraEffect"])
        .keywords(KeywordFlags::VAAL.bits()),
    N::new("curse effect", &["CurseEffect"]),
    N::new("effect of curses applied by bane", &["CurseEffect"])
        .tags(&[TagSpec::Cond("AppliedByBane")]),
    N::new("effect of your marks", &["CurseEffect"]).tags(&[TagSpec::Skill(skill_type::MARK)]),
    N::new("effect of marks", &["CurseEffect"]).tags(&[TagSpec::Skill(skill_type::MARK)]),
    N::new("effect of arcane surge on you", &["ArcaneSurgeEffect"]),
    N::new("curse duration", &["Duration"]).keywords(KeywordFlags::CURSE.bits()),
    N::new("hex duration", &["Duration"]).tags(&[TagSpec::Skill(skill_type::HEX)]),
    N::new("radius of auras", &["AreaOfEffect"]).keywords(KeywordFlags::AURA.bits()),
    N::new("radius of curses", &["AreaOfEffect"]).keywords(KeywordFlags::CURSE.bits()),
    N::new("buff effect", &["BuffEffect"]),
    N::new("effect of buffs on you", &["BuffEffectOnSelf"]),
    N::new(
        "effect of the buff granted by your stone golems",
        &["BuffEffect"],
    )
    .tags(&[TagSpec::SkillName(&["Summon Stone Golem"], true)]),
    N::new(
        "effect of the buff granted by your lightning golems",
        &["BuffEffect"],
    )
    .tags(&[TagSpec::SkillName(&["Summon Lightning Golem"], true)]),
    N::new(
        "effect of the buff granted by your ice golems",
        &["BuffEffect"],
    )
    .tags(&[TagSpec::SkillName(&["Summon Ice Golem"], true)]),
    N::new(
        "effect of the buff granted by your flame golems",
        &["BuffEffect"],
    )
    .tags(&[TagSpec::SkillName(&["Summon Flame Golem"], true)]),
    N::new(
        "effect of the buff granted by your chaos golems",
        &["BuffEffect"],
    )
    .tags(&[TagSpec::SkillName(&["Summon Chaos Golem"], true)]),
    N::new(
        "effect of the buff granted by your carrion golems",
        &["BuffEffect"],
    )
    .tags(&[TagSpec::SkillName(&["Summon Carrion Golem"], true)]),
    N::new("effect of offering spells", &["BuffEffect"]).tags(&[TagSpec::SkillName(
        &[
            "Bone Offering",
            "Flesh Offering",
            "Spirit Offering",
            "Blood Offering",
        ],
        false,
    )]),
    N::new("effect of offerings", &["BuffEffect"]).tags(&[TagSpec::SkillName(
        &[
            "Bone Offering",
            "Flesh Offering",
            "Spirit Offering",
            "Blood Offering",
        ],
        false,
    )]),
    N::new("effect of heralds on you", &["BuffEffect"]).tags(&[TagSpec::Skill(skill_type::HERALD)]),
    N::new("effect of withered", &["WitherEffect"]),
    N::new("warcry effect", &["BuffEffect"]).keywords(KeywordFlags::WARCRY.bits()),
    N::new("aspect of the avian buff effect", &["BuffEffect"])
        .tags(&[TagSpec::SkillName(&["Aspect of the Avian"], false)]),
    N::new("maximum rage", &["MaximumRage"]),
    N::new("minimum rage", &["MinimumRage"]),
    N::new("rage effect", &["RageEffect"]),
    N::new("maximum valour", &["MaximumValour"]),
    N::new("maximum power charge", &["PowerChargesMax"]),
    N::new("minimum power charge", &["PowerChargesMin"]),
    N::new("maximum frenzy charge", &["FrenzyChargesMax"]),
    N::new("minimum frenzy charge", &["FrenzyChargesMin"]),
    N::new("maximum endurance charge", &["EnduranceChargesMax"]),
    N::new("minimum endurance charge", &["EnduranceChargesMin"]),
    N::new(
        "minimum endurance, frenzy and power charges",
        &["PowerChargesMin", "FrenzyChargesMin", "EnduranceChargesMin"],
    ),
    N::new("maximum siphoning charge", &["SiphoningChargesMax"]),
    N::new("maximum siphoning charges", &["SiphoningChargesMax"]),
    N::new("life gained on kill", &["LifeOnKill"]),
    N::new("life on kill", &["LifeOnKill"]),
    N::new("life gained for each enemy hit", &["LifeOnHit"]).flags(ModFlags::HIT.bits()),
    N::new("life for each enemy hit", &["LifeOnHit"]).flags(ModFlags::HIT.bits()),
    N::new("mana gained on kill", &["ManaOnKill"]),
    N::new("mana on kill", &["ManaOnKill"]),
    N::new("mana gained for each enemy hit", &["ManaOnHit"]).flags(ModFlags::HIT.bits()),
    N::new("mana for each enemy hit", &["ManaOnHit"]).flags(ModFlags::HIT.bits()),
    N::new("energy shield gained on kill", &["EnergyShieldOnKill"]),
    N::new("energy shield on kill", &["EnergyShieldOnKill"]),
    N::new(
        "energy shield gained for each enemy hit",
        &["EnergyShieldOnHit"],
    )
    .flags(ModFlags::HIT.bits()),
    N::new("energy shield for each enemy hit", &["EnergyShieldOnHit"]).flags(ModFlags::HIT.bits()),
    N::new(
        "life and mana gained for each enemy hit",
        &["LifeOnHit", "ManaOnHit"],
    )
    .flags(ModFlags::HIT.bits()),
    N::new(
        "life and mana for each enemy hit",
        &["LifeOnHit", "ManaOnHit"],
    )
    .flags(ModFlags::HIT.bits()),
    N::new("damage as life", &["DamageLifeLeech"]),
    N::new(
        "elemental damage as energy shield",
        &["ElementalDamageEnergyShieldLeech"],
    ),
    N::new("effects of impale inflicted", &["ImpaleEffect"]),
    N::new("impale duration", &["ImpaleDuration"]),
    N::new("projectiles", &["ProjectileCount"]),
    N::new("arrow", &["ProjectileCount"]).keywords(KeywordFlags::ARROW.bits()),
    N::new("arrows", &["ProjectileCount"]).keywords(KeywordFlags::ARROW.bits()),
    N::new("arrow speed", &["ProjectileSpeed"]).keywords(KeywordFlags::ARROW.bits()),
    N::new("chain ", &["ChainCountMax"]),
    N::new(
        "maximum number of summoned ballista totems",
        &["ActiveBallistaLimit"],
    )
    .tags(&[TagSpec::Skill(skill_type::TOTEMS_ARE_BALLISTAE)]),
    N::new(
        "cooldown recovery speed for throwing traps",
        &["CooldownRecovery"],
    )
    .keywords(KeywordFlags::TRAP.bits()),
    N::new(
        "cooldown recovery rate for throwing traps",
        &["CooldownRecovery"],
    )
    .keywords(KeywordFlags::TRAP.bits()),
    N::new("skeleton duration", &["Duration"])
        .tags(&[TagSpec::SkillName(&["Summon Skeletons"], true)]),
    N::new("sentinel of dominance duration", &["Duration"])
        .tags(&[TagSpec::SkillName(&["Dominating Blow"], true)]),
    N::new("radius", &["AreaOfEffect"]),
    N::new("radius of area skills", &["AreaOfEffect"]),
    N::new("area of effect radius", &["AreaOfEffect"]),
    N::new("area of effect of skills", &["AreaOfEffect"]),
    N::new("area of effect of area skills", &["AreaOfEffect"]),
    N::new("aspect of the spider area of effect", &["AreaOfEffect"])
        .tags(&[TagSpec::SkillName(&["Aspect of the Spider"], false)]),
    N::new(
        "firestorm explosion area of effect",
        &["AreaOfEffectSecondary"],
    )
    .tags(&[TagSpec::SkillName(&["Firestorm"], true)]),
    N::new("duration", &["Duration"]),
    N::new("chaos skill effect duration", &["Duration"]).keywords(KeywordFlags::CHAOS.bits()),
    N::new(
        "soul gain prevention duration",
        &["SoulGainPreventionDuration"],
    ),
    N::new("aspect of the spider debuff duration", &["Duration"])
        .tags(&[TagSpec::SkillName(&["Aspect of the Spider"], false)]),
    N::new("fire trap burning ground duration", &["Duration"])
        .tags(&[TagSpec::SkillName(&["Fire Trap"], false)]),
    N::new("sentinel of absolution duration", &["SecondaryDuration"])
        .tags(&[TagSpec::SkillName(&["Absolution"], true)]),
    N::new("cooldown recovery", &["CooldownRecovery"]),
    N::new("cooldown recovery speed", &["CooldownRecovery"]),
    N::new("cooldown recovery rate", &["CooldownRecovery"]),
    N::new("weapon range", &["WeaponRange"]),
    N::new("metres to weapon range", &["WeaponRangeMetre"]),
    N::new("metre to weapon range", &["WeaponRangeMetre"]),
    N::new("melee range", &["MeleeWeaponRange"]),
    N::new("melee weapon range", &["MeleeWeaponRange"]),
    N::new(
        "melee weapon and unarmed range",
        &["MeleeWeaponRange", "UnarmedRange"],
    ),
    N::new(
        "melee weapon and unarmed attack range",
        &["MeleeWeaponRange", "UnarmedRange"],
    ),
    N::new("melee strike range", &["MeleeWeaponRange", "UnarmedRange"]),
    N::new(
        "metres to melee strike range",
        &["MeleeWeaponRangeMetre", "UnarmedRangeMetre"],
    ),
    N::new(
        "metre to melee strike range",
        &["MeleeWeaponRangeMetre", "UnarmedRangeMetre"],
    ),
    N::new("effect of onslaught on you", &["OnslaughtEffect"]),
    N::new("adrenaline duration", &["AdrenalineDuration"]),
    N::new("effect of infusion", &["InfusionEffect"]),
    N::new("minimum physical attack damage", &["MinPhysicalDamage"])
        .tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("maximum physical attack damage", &["MaxPhysicalDamage"])
        .tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("minimum attack damage", &["MinDamage"]).tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("maximum attack damage", &["MaxDamage"]).tags(&[TagSpec::Skill(skill_type::ATTACK)]),
    N::new("physical weapon damage", &["PhysicalDamage"]).flags(ModFlags::WEAPON.bits()),
    N::new("physical damage with weapons", &["PhysicalDamage"]).flags(ModFlags::WEAPON.bits()),
    N::new("physical melee damage", &["PhysicalDamage"]).flags(ModFlags::MELEE.bits()),
    N::new("projectile attack damage", &["Damage"])
        .flags(ModFlags::PROJECTILE.bits() | ModFlags::ATTACK.bits()),
    N::new("bow damage", &["Damage"]).flags(ModFlags::BOW.bits() | ModFlags::HIT.bits()),
    N::new("wand damage", &["Damage"]).flags(ModFlags::WAND.bits() | ModFlags::HIT.bits()),
    N::new("wand physical damage", &["PhysicalDamage"])
        .flags(ModFlags::WAND.bits() | ModFlags::HIT.bits()),
    N::new("claw physical damage", &["PhysicalDamage"])
        .flags(ModFlags::CLAW.bits() | ModFlags::HIT.bits()),
    N::new("sword physical damage", &["PhysicalDamage"])
        .flags(ModFlags::SWORD.bits() | ModFlags::HIT.bits()),
    N::new("damage with bleed", &["Damage"]).keywords(KeywordFlags::BLEED.bits()),
    N::new("critical hit chance", &["CritChance"]),
    N::new("attack critical strike chance", &["CritChance"]).flags(ModFlags::ATTACK.bits()),
    N::new("attack critical strike multiplier", &["CritMultiplier"]).flags(ModFlags::ATTACK.bits()),
    N::new("warcry speed", &["WarcrySpeed"]).keywords(KeywordFlags::WARCRY.bits()),
    N::new("dps", &["DPS"]),
    N::new("effect of socketed jewels", &["SocketedJewelEffect"]),
    N::new("effect of socketed abyss jewels", &["SocketedJewelEffect"]),
    N::new("impales you inflict last", &["ImpaleStacksMax"]),
    N::new("adrenaline", &["Condition:Adrenaline"]),
    N::new("elusive", &["Condition:CanBeElusive"]),
    N::new("onslaught", &["Condition:Onslaught"]),
    N::new("rampage", &["Condition:Rampage"]),
    N::new("soul eater", &["Condition:CanHaveSoulEater"]),
    N::new("phasing", &["Condition:Phasing"]),
    N::new("arcane surge", &["Condition:ArcaneSurge"]),
    N::new(
        "unholy might",
        &["Condition:UnholyMight", "Condition:CanWither"],
    ),
    N::new("chaotic might", &["Condition:ChaoticMight"]),
    N::new(
        "lesser brutal shrine buff",
        &["Condition:LesserBrutalShrine"],
    ),
    N::new(
        "lesser massive shrine buff",
        &["Condition:LesserMassiveShrine"],
    ),
    N::new(
        "acceleration shrine buff",
        &["Condition:AccelerationShrine"],
    ),
    N::new("brutal shrine buff", &["Condition:BrutalShrine"]),
    N::new("diamond shrine buff", &["Condition:DiamondShrine"]),
    N::new("echoing shrine buff", &["Condition:EchoingShrine"]),
    N::new("gloom shrine buff", &["Condition:GloomShrine"]),
    N::new(
        "greater freezing shrine buff",
        &["Condition:GreaterFreezingShrine"],
    ),
    N::new(
        "greater shocking shrine buff",
        &["Condition:GreaterShockingShrine"],
    ),
    N::new(
        "greater skeletal shrine buff",
        &["Condition:GreaterSkeletalShrine"],
    ),
    N::new(
        "impenetrable shrine buff",
        &["Condition:ImpenetrableShrine"],
    ),
    N::new("massive shrine buff", &["Condition:MassiveShrine"]),
    N::new(
        "replenishing shrine buff",
        &["Condition:ReplenishingShrine"],
    ),
    N::new("resonating shrine buff", &["Condition:ResonatingShrine"]),
    N::new(
        "maximum number of summoned searing bond totems",
        &["ActiveTotemLimit"],
    )
    .tags(&[TagSpec::SkillName(&["Searing Bond"], true)]),
    N::new("damage with arrow hits", &["Damage"])
        .flags(ModFlags::HIT.bits())
        .keywords(KeywordFlags::ARROW.bits()),
];
