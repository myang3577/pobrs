//! Modifier name table, following `modNameList` in `ModParser.lua`.

use pob_core::mod_db::{KeywordFlags, ModFlags};

use super::spec::{NameEntry as N, TagSpec, skill_type};

const ATTACK: u64 = ModFlags::ATTACK.bits();
const SPELL: u64 = ModFlags::SPELL.bits();
const CAST: u64 = ModFlags::CAST.bits();
const DOT: u64 = ModFlags::DOT.bits();
const MELEE: u64 = ModFlags::MELEE.bits();
const AREA: u64 = ModFlags::AREA.bits();
const PROJECTILE: u64 = ModFlags::PROJECTILE.bits();
const HIT: u64 = ModFlags::HIT.bits();
const BLEED: u64 = KeywordFlags::BLEED.bits();
const IGNITE: u64 = KeywordFlags::IGNITE.bits();
const POISON: u64 = KeywordFlags::POISON.bits();
const FIRE_DOT: u64 = KeywordFlags::FIRE_DOT.bits();
const TRAP: u64 = KeywordFlags::TRAP.bits();
const MINE: u64 = KeywordFlags::MINE.bits();
const TOTEM: u64 = KeywordFlags::TOTEM.bits();
const BRAND: u64 = KeywordFlags::BRAND.bits();

const AURA_NON_CURSE: &[TagSpec] = &[
    TagSpec::Skill(skill_type::AURA),
    TagSpec::NotSkill(skill_type::APPLIES_CURSE),
];
const NON_CURSE: &[TagSpec] = &[TagSpec::NotSkill(skill_type::APPLIES_CURSE)];
const AURA: &[TagSpec] = &[TagSpec::Skill(skill_type::AURA)];
const GOLEM: &[TagSpec] = &[TagSpec::Skill(skill_type::GOLEM)];
const HERALD: &[TagSpec] = &[TagSpec::Skill(skill_type::HERALD)];

/// Names for attributes, life, mana, and reservation.
pub(super) static RESOURCE_NAMES: &[N] = &[
    N::new("strength", &["Str"]),
    N::new("dexterity", &["Dex"]),
    N::new("devotion", &["Devotion"]),
    N::new("intelligence", &["Int"]),
    N::new("strength and dexterity", &["Str", "Dex", "StrDex"]),
    N::new("strength and intelligence", &["Str", "Int", "StrInt"]),
    N::new("dexterity and intelligence", &["Dex", "Int", "DexInt"]),
    N::new("attributes", &["Str", "Dex", "Int", "All"]),
    N::new("all attributes", &["Str", "Dex", "Int", "All"]),
    N::new("strength requirement", &["StrRequirement"]),
    N::new("dexterity requirement", &["DexRequirement"]),
    N::new("intelligence requirement", &["IntRequirement"]),
    N::new("omni requirement", &["OmniRequirement"]),
    N::new(
        "strength and intelligence requirement",
        &["StrRequirement", "IntRequirement"],
    ),
    N::new(
        "attribute requirements",
        &["StrRequirement", "DexRequirement", "IntRequirement"],
    ),
    N::new("life", &["Life"]),
    N::new("maximum life", &["Life"]),
    N::new("life regeneration rate", &["LifeRegen"]),
    N::new("life and mana", &["Life", "Mana"]),
    N::new("maximum life and mana", &["Life", "Mana"]),
    N::new("mana", &["Mana"]),
    N::new("maximum mana", &["Mana"]),
    N::new("mana regeneration", &["ManaRegen"]),
    N::new("mana regeneration rate", &["ManaRegen"]),
    N::new("life per enemy killed", &["LifeOnKill"]),
    N::new("life per enemy hit", &["LifeOnHit"]).flags(HIT),
    N::new("mana per enemy killed", &["ManaOnKill"]),
    N::new("mana per enemy hit", &["ManaOnHit"]).flags(HIT),
    N::new("energy shield per enemy killed", &["EnergyShieldOnKill"]),
    N::new("energy shield per enemy hit", &["EnergyShieldOnHit"]).flags(HIT),
    N::new("mana cost", &["ManaCost"]),
    N::new("mana cost of skills", &["ManaCost"]),
    N::new("total mana cost of skills", &["ManaCost"]),
    N::new("life cost of skills", &["LifeCost"]),
    N::new("mana reserved", &["ManaReserved"]),
    N::new("mana reservation", &["ManaReserved"]),
    N::new("mana reservation of skills", &["ManaReserved"]).tags(AURA),
    N::new("life reservation", &["LifeReserved"]),
    N::new("life reservation of skills", &["LifeReserved"]).tags(AURA),
    N::new("reservation efficiency", &["ReservationEfficiency"]),
    N::new(
        "reservation efficiency of skills",
        &["ReservationEfficiency"],
    ),
    N::new(
        "mana reservation efficiency",
        &["ManaReservationEfficiency"],
    ),
    N::new(
        "mana reservation efficiency of skills",
        &["ManaReservationEfficiency"],
    ),
    N::new(
        "life reservation efficiency",
        &["LifeReservationEfficiency"],
    ),
    N::new(
        "life reservation efficiency of skills",
        &["LifeReservationEfficiency"],
    ),
    N::new("life recovery rate", &["LifeRecoveryRate"]),
    N::new("mana recovery rate", &["ManaRecoveryRate"]),
    N::new("energy shield", &["EnergyShield"]),
    N::new("maximum energy shield", &["EnergyShield"]),
    N::new("energy shield recharge rate", &["EnergyShieldRecharge"]),
    N::new("energy shield recovery rate", &["EnergyShieldRecoveryRate"]),
    N::new("maximum number of summoned totems", &["ActiveTotemLimit"]),
    N::new("maximum number of summoned totems.", &["ActiveTotemLimit"]),
    N::new("duration of ailments on you", &["SelfAilmentDuration"]),
    N::new(
        "damage is taken from mana before life",
        &["DamageTakenFromManaBeforeLife"],
    ),
    N::new(
        "damage taken from mana before life",
        &["DamageTakenFromManaBeforeLife"],
    ),
];

/// Names for defences, resistances, blocking, and suppression.
pub(super) static DEFENCE_NAMES: &[N] = &[
    N::new(
        "to avoid all damage from hits",
        &["AvoidAllDamageFromHitsChance"],
    ),
    N::new(
        "to avoid physical damage from hits",
        &["AvoidPhysicalDamageChance"],
    ),
    N::new("to avoid fire damage when hit", &["AvoidFireDamageChance"]),
    N::new("to avoid fire damage from hits", &["AvoidFireDamageChance"]),
    N::new("to avoid cold damage when hit", &["AvoidColdDamageChance"]),
    N::new("to avoid cold damage from hits", &["AvoidColdDamageChance"]),
    N::new(
        "to avoid lightning damage when hit",
        &["AvoidLightningDamageChance"],
    ),
    N::new(
        "to avoid lightning damage from hits",
        &["AvoidLightningDamageChance"],
    ),
    N::new("to avoid projectiles", &["AvoidProjectilesChance"]),
    N::new("to avoid being stunned", &["AvoidStun"]),
    N::new(
        "to avoid interruption from stuns while casting",
        &["AvoidInterruptStun"],
    ),
    N::new("to ignore stuns while casting", &["AvoidInterruptStun"]),
    N::new("to avoid being shocked", &["AvoidShock"]),
    N::new("to avoid being frozen", &["AvoidFreeze"]),
    N::new("to avoid being chilled", &["AvoidChill"]),
    N::new("to avoid being ignited", &["AvoidIgnite"]),
    N::new("to avoid blind", &["AvoidBlind"]),
    N::new("to avoid elemental ailments", &["AvoidElementalAilments"]),
    N::new(
        "to avoid elemental status ailments",
        &["AvoidElementalAilments"],
    ),
    N::new("to avoid ailments", &["AvoidAilments"]),
    N::new("to avoid status ailments", &["AvoidAilments"]),
    N::new("to avoid bleeding", &["AvoidBleed"]),
    N::new("to avoid being poisoned", &["AvoidPoison"]),
    N::new("to avoid being impaled", &["AvoidImpale"]),
    N::new(
        "to avoid elemental damage when hit",
        &[
            "AvoidFireDamageChance",
            "AvoidColdDamageChance",
            "AvoidLightningDamageChance",
        ],
    ),
    N::new(
        "to avoid elemental damage from hits",
        &[
            "AvoidFireDamageChance",
            "AvoidColdDamageChance",
            "AvoidLightningDamageChance",
        ],
    ),
    N::new(
        "to avoid damage of each element from hits",
        &[
            "AvoidFireDamageChance",
            "AvoidColdDamageChance",
            "AvoidLightningDamageChance",
        ],
    ),
    N::new(
        "to avoid being chilled or frozen",
        &["AvoidChill", "AvoidFreeze"],
    ),
    N::new(
        "to avoid non-damaging ailments on you",
        &[
            "AvoidShock",
            "AvoidFreeze",
            "AvoidChill",
            "AvoidSap",
            "AvoidBrittle",
            "AvoidScorch",
        ],
    ),
    N::new("armour", &["Armour"]),
    N::new("evasion", &["Evasion"]),
    N::new("evasion rating", &["Evasion"]),
    N::new("ward", &["Ward"]),
    N::new("armour and evasion", &["ArmourAndEvasion"]),
    N::new("armour and evasion rating", &["ArmourAndEvasion"]),
    N::new("evasion rating and armour", &["ArmourAndEvasion"]),
    N::new(
        "evasion rating and energy shield",
        &["EvasionAndEnergyShield"],
    ),
    N::new("evasion and energy shield", &["EvasionAndEnergyShield"]),
    N::new("armour, evasion and energy shield", &["Defences"]),
    N::new("defences", &["Defences"]),
    N::new("physical damage reduction", &["PhysicalDamageReduction"]),
    N::new("fire resistance", &["FireResist"]),
    N::new("maximum fire resistance", &["FireResistMax"]),
    N::new("cold resistance", &["ColdResist"]),
    N::new("maximum cold resistance", &["ColdResistMax"]),
    N::new("lightning resistance", &["LightningResist"]),
    N::new("maximum lightning resistance", &["LightningResistMax"]),
    N::new("chaos resistance", &["ChaosResist"]),
    N::new("maximum chaos resistance", &["ChaosResistMax"]),
    N::new("fire and cold resistances", &["FireResist", "ColdResist"]),
    N::new(
        "fire and lightning resistances",
        &["FireResist", "LightningResist"],
    ),
    N::new(
        "cold and lightning resistances",
        &["ColdResist", "LightningResist"],
    ),
    N::new("elemental resistance", &["ElementalResist"]),
    N::new("elemental resistances", &["ElementalResist"]),
    N::new("all elemental resistances", &["ElementalResist"]),
    N::new(
        "elemental and chaos resistances",
        &["ElementalResist", "ChaosResist"],
    ),
    N::new("all resistances", &["ElementalResist", "ChaosResist"]),
    N::new("all maximum elemental resistances", &["ElementalResistMax"]),
    N::new(
        "all maximum resistances",
        &["ElementalResistMax", "ChaosResistMax"],
    ),
    N::new("fire and chaos resistances", &["FireResist", "ChaosResist"]),
    N::new("cold and chaos resistances", &["ColdResist", "ChaosResist"]),
    N::new(
        "lightning and chaos resistances",
        &["LightningResist", "ChaosResist"],
    ),
    N::new("to block", &["BlockChance"]),
    N::new("block chance", &["BlockChance"]),
    N::new("chance to block", &["BlockChance"]),
    N::new("to block attack damage", &["BlockChance"]),
    N::new("to block spell damage", &["SpellBlockChance"]),
    N::new("chance to block attack damage", &["BlockChance"]),
    N::new("chance to block spell damage", &["SpellBlockChance"]),
    N::new(
        "chance to block attacks and spells",
        &["BlockChance", "SpellBlockChance"],
    ),
    N::new(
        "chance to block attack and spell damage",
        &["BlockChance", "SpellBlockChance"],
    ),
    N::new(
        "block chance against projectiles",
        &["ProjectileBlockChance"],
    ),
    N::new("maximum chance to block attack damage", &["BlockChanceMax"]),
    N::new(
        "maximum chance to block spell damage",
        &["SpellBlockChanceMax"],
    ),
    N::new("to suppress spell damage", &["SpellSuppressionChance"]),
    N::new(
        "chance to suppress spell damage",
        &["SpellSuppressionChance"],
    ),
    N::new(
        "amount of suppressed spell damage prevented",
        &["SpellSuppressionEffect"],
    ),
    N::new(
        "to amount of suppressed spell damage prevented",
        &["SpellSuppressionEffect"],
    ),
    N::new("damage taken", &["DamageTaken"]),
    N::new("physical damage taken", &["PhysicalDamageTaken"]),
    N::new("fire damage taken", &["FireDamageTaken"]),
    N::new("cold damage taken", &["ColdDamageTaken"]),
    N::new("lightning damage taken", &["LightningDamageTaken"]),
    N::new("chaos damage taken", &["ChaosDamageTaken"]),
    N::new("elemental damage taken", &["ElementalDamageTaken"]),
    N::new("damage taken from hits", &["DamageTakenWhenHit"]),
    N::new(
        "physical damage taken from hits",
        &["PhysicalDamageTakenWhenHit"],
    ),
    N::new("fire damage taken from hits", &["FireDamageTakenWhenHit"]),
    N::new("cold damage taken from hits", &["ColdDamageTakenWhenHit"]),
    N::new(
        "lightning damage taken from hits",
        &["LightningDamageTakenWhenHit"],
    ),
    N::new("chaos damage taken from hits", &["ChaosDamageTakenWhenHit"]),
    N::new(
        "elemental damage taken from hits",
        &["ElementalDamageTakenWhenHit"],
    ),
    N::new("damage taken from attacks", &["AttackDamageTaken"]),
    N::new("damage taken from spells", &["SpellDamageTaken"]),
];

/// Names for auras, charges, speed, and area.
pub(super) static UTILITY_NAMES: &[N] = &[
    N::new("onslaught effect", &["OnslaughtEffect"]),
    N::new("effect of shrine buffs on you", &["ShrineBuffEffect"]),
    N::new("arcane surge effect", &["ArcaneSurgeEffect"]),
    N::new("elusive effect", &["ElusiveEffect"]),
    N::new("effect of elusive on you", &["ElusiveEffect"]),
    N::new("effect of tailwind on you", &["TailwindEffectOnSelf"]),
    N::new("effect of flasks", &["FlaskEffect"]),
    N::new("effect of non-curse auras you cast", &["AuraEffect"]).tags(AURA_NON_CURSE),
    N::new(
        "effect of non-curse auras from your skills",
        &["AuraEffect"],
    )
    .tags(AURA_NON_CURSE),
    N::new("effect of non-curse auras", &["AuraEffect"]).tags(NON_CURSE),
    N::new("effect of buffs granted by your golems", &["BuffEffect"]).tags(GOLEM),
    N::new("effect of herald buffs on you", &["BuffEffect"]).tags(HERALD),
    N::new("effect of auras on you", &["AuraEffectOnSelf"]),
    N::new("maximum power charges", &["PowerChargesMax"]),
    N::new("minimum power charges", &["PowerChargesMin"]),
    N::new("maximum frenzy charges", &["FrenzyChargesMax"]),
    N::new("minimum frenzy charges", &["FrenzyChargesMin"]),
    N::new("maximum endurance charges", &["EnduranceChargesMax"]),
    N::new("minimum endurance charges", &["EnduranceChargesMin"]),
    N::new(
        "maximum endurance, frenzy and power charges",
        &["EnduranceChargesMax", "PowerChargesMax", "FrenzyChargesMax"],
    ),
    N::new(
        "maximum frenzy charges and maximum power charges",
        &["FrenzyChargesMax", "PowerChargesMax"],
    ),
    N::new(
        "maximum power charges and maximum endurance charges",
        &["PowerChargesMax", "EnduranceChargesMax"],
    ),
    N::new("projectile speed", &["ProjectileSpeed"]),
    N::new("area of effect", &["AreaOfEffect"]),
    N::new("skill effect duration", &["Duration"]),
    N::new("life gained when you block", &["LifeOnBlock"]),
    N::new("mana gained when you block", &["ManaOnBlock"]),
    N::new("energy shield when you block", &["EnergyShieldOnBlock"]),
    N::new(
        "effect of consecrated ground you create",
        &["ConsecratedGroundEffect"],
    ),
    N::new("effect of curses on you", &["CurseEffectOnSelf"]),
    N::new("effect of curses on them", &["CurseEffectOnSelf"]),
    N::new("effect of exposure on you", &["ExposureEffectOnSelf"]),
    N::new("effect of withered on you", &["WitherEffectOnSelf"]),
    N::new("maximum challenger charges", &["ChallengerChargesMax"]),
    N::new("maximum blitz charges", &["BlitzChargesMax"]),
    N::new("maximum number of crab barriers", &["CrabBarriersMax"]),
    N::new("maximum blood charges", &["BloodChargesMax"]),
    N::new("maximum spirit charges", &["SpiritChargesMax"]),
    N::new("charge duration", &["ChargeDuration"]),
    N::new("effect of shock on you", &["SelfShockEffect"]),
    N::new(
        "effect of chill and shock on you",
        &["SelfChillEffect", "SelfShockEffect"],
    ),
    N::new("effect of chill on you", &["SelfChillEffect"]),
    N::new("effect of freeze on you", &["SelfFreezeEffect"]),
    N::new(
        "effect of non-damaging ailments on you",
        &[
            "SelfShockEffect",
            "SelfChillEffect",
            "SelfFreezeEffect",
            "SelfScorchEffect",
            "SelfBrittleEffect",
            "SelfSapEffect",
        ],
    ),
    N::new("shock duration on you", &["SelfShockDuration"]),
    N::new("freeze duration on you", &["SelfFreezeDuration"]),
    N::new("chill duration on you", &["SelfChillDuration"]),
    N::new("ignite duration on you", &["SelfIgniteDuration"]),
    N::new("duration of ignite on you", &["SelfIgniteDuration"]),
    N::new(
        "duration of elemental ailments on you",
        &["SelfElementalAilmentDuration"],
    ),
    N::new(
        "elemental ailment duration on you",
        &["SelfElementalAilmentDuration"],
    ),
    N::new(
        "duration of ailments inflicted on you",
        &["SelfAilmentDuration"],
    ),
    N::new(
        "duration of damaging ailments on you",
        &[
            "SelfIgniteDuration",
            "SelfBleedDuration",
            "SelfPoisonDuration",
        ],
    ),
    N::new("poison duration on you", &["SelfPoisonDuration"]),
    N::new("duration of poisons on you", &["SelfPoisonDuration"]),
    N::new("bleed duration on you", &["SelfBleedDuration"]),
    N::new("light radius", &["LightRadius"]),
    N::new("movement speed", &["MovementSpeed"]),
    N::new("attack speed", &["Speed"]).flags(ATTACK),
    N::new("cast speed", &["Speed"]).flags(CAST),
    N::new("attack and cast speed", &["Speed"]),
    N::new(
        "attack, cast and movement speed",
        &["Speed", "MovementSpeed"],
    ),
    N::new("accuracy", &["Accuracy"]),
    N::new("accuracy rating", &["Accuracy"]),
    N::new("critical strike chance", &["CritChance"]),
    N::new("global critical strike chance", &["CritChance"]),
    N::new("armour and energy shield", &["ArmourAndEnergyShield"]),
    N::new("critical strike multiplier", &["CritMultiplier"]),
    N::new("spell critical strike chance", &["CritChance"]).flags(SPELL),
    N::new("to deal double damage", &["DoubleDamageChance"]),
    N::new("to deal triple damage", &["TripleDamageChance"]),
    N::new("to impale enemies on hit", &["ImpaleChance"]),
    N::new("to impale on attack hit", &["ImpaleChance"]).flags(ATTACK),
    N::new("to impale on spell hit", &["ImpaleChance"]).flags(SPELL),
    N::new("impale effect", &["ImpaleEffect"]),
    N::new("effect of impales you inflict", &["ImpaleEffect"]),
    N::new("effect of impales inflicted", &["ImpaleEffect"]),
    N::new("to ignite", &["EnemyIgniteChance"]),
    N::new("ignite chance", &["EnemyIgniteChance"]),
    N::new(
        "to freeze, shock and ignite",
        &["EnemyFreezeChance", "EnemyShockChance", "EnemyIgniteChance"],
    ),
    N::new("ignite duration", &["EnemyIgniteDuration"]),
    N::new("duration of ignites you inflict", &["EnemyIgniteDuration"]),
    N::new("to poison", &["PoisonChance"]),
    N::new("to cause poison", &["PoisonChance"]),
    N::new("to poison on hit", &["PoisonChance"]),
    N::new("poison duration", &["EnemyPoisonDuration"]),
    N::new("duration of poisons you inflict", &["EnemyPoisonDuration"]),
    N::new("to bleed", &["BleedChance"]),
    N::new("to cause bleeding", &["BleedChance"]),
    N::new("to cause bleeding on hit", &["BleedChance"]),
    N::new("to inflict bleeding", &["BleedChance"]),
    N::new("to inflict bleeding on hit", &["BleedChance"]),
    N::new("bleed duration", &["EnemyBleedDuration"]),
    N::new("bleeding duration", &["EnemyBleedDuration"]),
];

/// Names for damage.
pub(super) static DAMAGE_NAMES: &[N] = &[
    N::new("damage", &["Damage"]),
    N::new("physical damage", &["PhysicalDamage"]),
    N::new("lightning damage", &["LightningDamage"]),
    N::new("cold damage", &["ColdDamage"]),
    N::new("fire damage", &["FireDamage"]),
    N::new("chaos damage", &["ChaosDamage"]),
    N::new("elemental damage", &["ElementalDamage"]),
    N::new("attack damage", &["Damage"]).flags(ATTACK),
    N::new("spell damage", &["Damage"]).flags(SPELL),
    N::new("melee damage", &["Damage"]).flags(MELEE),
    N::new("projectile damage", &["Damage"]).flags(PROJECTILE),
    N::new("area damage", &["Damage"]).flags(AREA),
    N::new("physical attack damage", &["PhysicalDamage"]).flags(ATTACK),
    N::new("attack physical damage", &["PhysicalDamage"]).flags(ATTACK),
    N::new("melee physical damage", &["PhysicalDamage"]).flags(MELEE),
    N::new("damage over time", &["Damage"]).flags(DOT),
    N::new("physical damage over time", &["PhysicalDamage"]).flags(DOT),
    N::new("fire damage over time", &["FireDamage"]).flags(DOT),
    N::new("cold damage over time", &["ColdDamage"]).flags(DOT),
    N::new("chaos damage over time", &["ChaosDamage"]).flags(DOT),
    N::new("trap damage", &["Damage"]).keywords(TRAP),
    N::new("mine damage", &["Damage"]).keywords(MINE),
    N::new("totem damage", &["Damage"]).keywords(TOTEM),
    N::new("brand damage", &["Damage"]).keywords(BRAND),
    N::new("damage with bleeding", &["Damage"]).keywords(BLEED),
    N::new("burning damage", &["FireDamage"]).keywords(FIRE_DOT),
    N::new("damage with ignite", &["Damage"]).keywords(IGNITE),
    N::new("damage with ignites", &["Damage"]).keywords(IGNITE),
    N::new("damage with ignites inflicted", &["Damage"]).keywords(IGNITE),
    N::new("damage with poison", &["Damage"]).keywords(POISON),
    N::new("damage over time multiplier", &["DotMultiplier"]),
    N::new(
        "physical damage over time multiplier",
        &["PhysicalDotMultiplier"],
    ),
    N::new("fire damage over time multiplier", &["FireDotMultiplier"]),
    N::new("cold damage over time multiplier", &["ColdDotMultiplier"]),
    N::new("chaos damage over time multiplier", &["ChaosDotMultiplier"]),
];
