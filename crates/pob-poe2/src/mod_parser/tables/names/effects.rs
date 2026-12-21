//! Auras, curses, buffs, charges, and effects of hits and kills.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::scope::names;
use crate::mod_parser::tags::{TagFields, condition, skill_type, socketed_in};

phrases! {
    pub(in crate::mod_parser) static EFFECTS |c| {
        "aura effect" => names(&["AuraEffect"]),
        "effect of auras from your aura skills" => names(&["AuraEffect"]).tag(skill_type("Aura")),
        "effect of non-curse auras you cast" => names(&["AuraEffect"])
            .tag(skill_type("Aura"))
            .tag(skill_type("AppliesCurse").negated()),
        "effect of non-curse auras from your skills" => names(&["AuraEffect"])
            .tag(skill_type("Aura"))
            .tag(skill_type("AppliesCurse").negated()),
        "effect of non-curse auras from your skills on your minions" => names(&["AuraEffectOnSelf"])
            .tag(skill_type("Aura"))
            .tag(skill_type("AppliesCurse").negated())
            .for_minions(),
        "effect of non-curse auras" =>
            names(&["AuraEffect"]).tag(skill_type("AppliesCurse").negated()),
        "effect of your curses" => names(&["CurseEffect"]),
        "effect of auras on you" => names(&["AuraEffectOnSelf"]),
        "effect of auras on your minions" => names(&["AuraEffectOnSelf"]).for_minions(),
        "effect of auras from mines" => names(&["AuraEffect"]).keywords(KeywordFlags::MINE),
        "effect of consecrated ground you create" => names(&["ConsecratedGroundEffect"]),
        "curse effect" => names(&["CurseEffect"]),
        "effect of curses applied by bane" =>
            names(&["CurseEffect"]).tag(condition("AppliedByBane")),
        "effect of your marks" => names(&["MarkEffect"]).tag(skill_type("Mark")),
        "effect of arcane surge on you" => names(&["ArcaneSurgeEffect"]),
        "curse duration" => names(&["Duration"]).keywords(KeywordFlags::CURSE),
        "hex duration" => names(&["Duration"]).tag(skill_type("Hex")),
        "radius of auras" => names(&["AreaOfEffect"]).keywords(KeywordFlags::AURA),
        "radius of curses" => names(&["AreaOfEffect"]).keywords(KeywordFlags::CURSE),
        "area of effect of curses" => names(&["AreaOfEffect"]).keywords(KeywordFlags::CURSE),
        "buff effect" => names(&["BuffEffect"]),
        "effect of buffs on you" => names(&["BuffEffectOnSelf"]),
        "effect of buffs granted by your golems" => names(&["BuffEffect"]).tag(skill_type("Golem")),
        "effect of buffs granted by socketed golem skills" =>
            names(&["BuffEffect"]).for_skill(socketed_in("{SlotName}").keyword("golem")),
        "effect of the buff granted by your stone golems" =>
            names(&["BuffEffect"]).tag(ModTag::skill_name(&["Summon Stone Golem"])),
        "effect of the buff granted by your lightning golems" =>
            names(&["BuffEffect"]).tag(ModTag::skill_name(&["Summon Lightning Golem"])),
        "effect of the buff granted by your ice golems" =>
            names(&["BuffEffect"]).tag(ModTag::skill_name(&["Summon Ice Golem"])),
        "effect of the buff granted by your flame golems" =>
            names(&["BuffEffect"]).tag(ModTag::skill_name(&["Summon Flame Golem"])),
        "effect of the buff granted by your chaos golems" =>
            names(&["BuffEffect"]).tag(ModTag::skill_name(&["Summon Chaos Golem"])),
        "effect of the buff granted by your carrion golems" =>
            names(&["BuffEffect"]).tag(ModTag::skill_name(&["Summon Carrion Golem"])),
        "effect of offering spells" => names(&["BuffEffect"])
            .tag(ModTag::skill_name(&["Bone Offering", "Flesh Offering", "Spirit Offering", "Blood Offering"])),
        "effect of offerings" => names(&["BuffEffect"])
            .tag(ModTag::skill_name(&["Bone Offering", "Flesh Offering", "Spirit Offering", "Blood Offering"])),
        "effect of heralds on you" => names(&["BuffEffect"]).tag(skill_type("Herald")),
        "effect of herald buffs on you" => names(&["BuffEffect"]).tag(skill_type("Herald")),
        "effect of buffs granted by your active ancestor totems" => names(&["BuffEffect"])
            .tag(ModTag::skill_name(&["Ancestral Warchief", "Ancestral Protector", "Earthbreaker"])),
        "effect of buffs your ancestor totems grant " => names(&["BuffEffect"])
            .tag(ModTag::skill_name(&["Ancestral Warchief", "Ancestral Protector", "Earthbreaker"])),
        "effect of shrine buffs on you" => names(&["ShrineBuffEffect"]),
        "effect of withered" => names(&["WitherEffect"]),
        "withered magnitude" => names(&["WitherEffect"]),
        "decay inflicted" => names(&["DecayInflicted"]),
        "amount of decay inflicted" => names(&["DecayInflicted"]),
        "effect of fully broken armour" => names(&["FullyBrokenArmourEffect"]),
        "warcry effect" => names(&["BuffEffect"]).keywords(KeywordFlags::WARCRY),
        "aspect of the avian buff effect" =>
            names(&["BuffEffect"]).tag(ModTag::skill_name(&["Aspect of the Avian"])),
        "maximum rage" => names(&["MaximumRage"]),
        "minimum rage" => names(&["MinimumRage"]),
        "rage effect" => names(&["RageEffect"]),
        "maximum fortification" => names(&["MaximumFortification"]),
        "fortification" => names(&["MinimumFortification"]),
        "maximum valour" => names(&["MaximumValour"]),
        "parried debuff magnitude" => names(&["ParryDebuffMagnitude"]),
        "parried debuff duration" => names(&["ParryDebuffDuration"]),
        "parry range" => names(&["ParryRangeNonProj", "ParryRangeProj"]),
        "maximum power charge" => names(&["PowerChargesMax"]),
        "maximum power charges" => names(&["PowerChargesMax"]),
        "minimum power charge" => names(&["PowerChargesMin"]),
        "minimum power charges" => names(&["PowerChargesMin"]),
        "power charge duration" => names(&["PowerChargesDuration"]),
        "maximum frenzy charge" => names(&["FrenzyChargesMax"]),
        "maximum frenzy charges" => names(&["FrenzyChargesMax"]),
        "minimum frenzy charge" => names(&["FrenzyChargesMin"]),
        "minimum frenzy charges" => names(&["FrenzyChargesMin"]),
        "frenzy charge duration" => names(&["FrenzyChargesDuration"]),
        "maximum endurance charge" => names(&["EnduranceChargesMax"]),
        "maximum endurance charges" => names(&["EnduranceChargesMax"]),
        "minimum endurance charge" => names(&["EnduranceChargesMin"]),
        "minimum endurance charges" => names(&["EnduranceChargesMin"]),
        "minimum endurance, frenzy and power charges" =>
            names(&["PowerChargesMin", "FrenzyChargesMin", "EnduranceChargesMin"]),
        "endurance charge duration" => names(&["EnduranceChargesDuration"]),
        "maximum frenzy charges and maximum power charges" =>
            names(&["FrenzyChargesMax", "PowerChargesMax"]),
        "maximum power charges and maximum endurance charges" =>
            names(&["PowerChargesMax", "EnduranceChargesMax"]),
        "maximum endurance, frenzy and power charges" =>
            names(&["EnduranceChargesMax", "PowerChargesMax", "FrenzyChargesMax"]),
        "endurance, frenzy and power charge duration" =>
            names(&["PowerChargesDuration", "FrenzyChargesDuration", "EnduranceChargesDuration"]),
        "maximum siphoning charge" => names(&["SiphoningChargesMax"]),
        "maximum siphoning charges" => names(&["SiphoningChargesMax"]),
        "maximum challenger charges" => names(&["ChallengerChargesMax"]),
        "maximum blitz charges" => names(&["BlitzChargesMax"]),
        "maximum number of crab barriers" => names(&["CrabBarriersMax"]),
        "maximum blood charges" => names(&["BloodChargesMax"]),
        "maximum spirit charges" => names(&["SpiritChargesMax"]),
        "charge duration" => names(&["ChargeDuration"]),
        "life gained on kill" => names(&["LifeOnKill"]),
        "life per enemy killed" => names(&["LifeOnKill"]),
        "life gained per enemy killed" => names(&["LifeOnKill"]),
        "life on kill" => names(&["LifeOnKill"]),
        "life per enemy hit" => names(&["LifeOnHit"]).flags(ModFlags::HIT),
        "life gained for each enemy hit" => names(&["LifeOnHit"]).flags(ModFlags::HIT),
        "life for each enemy hit" => names(&["LifeOnHit"]).flags(ModFlags::HIT),
        "mana gained on kill" => names(&["ManaOnKill"]),
        "mana per enemy killed" => names(&["ManaOnKill"]),
        "mana on kill" => names(&["ManaOnKill"]),
        "mana per enemy hit" => names(&["ManaOnHit"]).flags(ModFlags::HIT),
        "mana gained for each enemy hit" => names(&["ManaOnHit"]).flags(ModFlags::HIT),
        "mana for each enemy hit" => names(&["ManaOnHit"]).flags(ModFlags::HIT),
        "energy shield gained on kill" => names(&["EnergyShieldOnKill"]),
        "energy shield per enemy killed" => names(&["EnergyShieldOnKill"]),
        "energy shield on kill" => names(&["EnergyShieldOnKill"]),
        "energy shield per enemy hit" => names(&["EnergyShieldOnHit"]).flags(ModFlags::HIT),
        "energy shield gained for each enemy hit" =>
            names(&["EnergyShieldOnHit"]).flags(ModFlags::HIT),
        "energy shield for each enemy hit" => names(&["EnergyShieldOnHit"]).flags(ModFlags::HIT),
        "life and mana gained for each enemy hit" =>
            names(&["LifeOnHit", "ManaOnHit"]).flags(ModFlags::HIT),
        "life and mana for each enemy hit" =>
            names(&["LifeOnHit", "ManaOnHit"]).flags(ModFlags::HIT),
        "damage as life" => names(&["DamageLifeLeech"]),
        "life and mana leech is instant" => names(&["InstantManaLeech", "InstantLifeLeech"]),
        "life leech is instant" => names(&["InstantLifeLeech"]),
        "mana leech is instant" => names(&["InstantManaLeech"]),
        "amount of mana leeched" => names(&["ManaLeechAmount"]),
        "amount of life leeched" => names(&["LifeLeechAmount"]),
        "amount of energy shield leeched" => names(&["EnergyShieldLeechAmount"]),
        "amount leeched" =>
            names(&["LifeLeechAmount", "ManaLeechAmount", "EnergyShieldLeechAmount"]),
        "energy shield leech is instant" => names(&["InstantEnergyShieldLeech"]),
        "leech is instant" =>
            names(&["InstantEnergyShieldLeech", "InstantManaLeech", "InstantLifeLeech"]),
        "to impale enemies on hit" => names(&["ImpaleChance"]),
        "to impale on spell hit" => names(&["ImpaleChance"]).flags(ModFlags::SPELL),
        "impale effect" => names(&["ImpaleEffect"]),
        "effect of impales you inflict" => names(&["ImpaleEffect"]),
        "effects of impale inflicted" => names(&["ImpaleEffect"]),
        "effect of impales inflicted" => names(&["ImpaleEffect"]),
        "magnitude of impales inflicted" => names(&["ImpaleEffect"]),
    }
}
