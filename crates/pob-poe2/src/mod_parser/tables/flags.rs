//! Phrases that limit a modifier to a weapon or a kind of skill.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{TagFields, any_slot, condition, skill_type, slot_name};

phrases! {
    pub(in crate::mod_parser) static FLAGS |c| {
        "with axes" => Scope::default().flags(ModFlags::AXE | ModFlags::HIT),
        "to axe attacks" => Scope::default().flags(ModFlags::AXE | ModFlags::HIT),
        "with axe attacks" => Scope::default().flags(ModFlags::AXE | ModFlags::HIT),
        "with axes or swords" => Scope::default()
            .flags(ModFlags::HIT)
            .tag(ModTag::ModFlagOr { mod_flags: ModFlags::AXE | ModFlags::SWORD }),
        "with bows" => Scope::default().flags(ModFlags::BOW | ModFlags::HIT),
        "to bow attacks" => Scope::default().flags(ModFlags::BOW | ModFlags::HIT),
        "with bow attacks" => Scope::default().flags(ModFlags::BOW | ModFlags::HIT),
        "with crossbows" => Scope::default().flags(ModFlags::CROSSBOW | ModFlags::HIT),
        "with claws" => Scope::default().flags(ModFlags::CLAW | ModFlags::HIT),
        "with claws or daggers" => Scope::default()
            .flags(ModFlags::HIT)
            .tag(ModTag::ModFlagOr { mod_flags: ModFlags::CLAW | ModFlags::DAGGER }),
        "to claw attacks" => Scope::default().flags(ModFlags::CLAW | ModFlags::HIT),
        "with claw attacks" => Scope::default().flags(ModFlags::CLAW | ModFlags::HIT),
        "claw attacks" => Scope::default().flags(ModFlags::CLAW | ModFlags::HIT),
        "dealt with claws" => Scope::default().flags(ModFlags::CLAW | ModFlags::HIT),
        "with daggers" => Scope::default().flags(ModFlags::DAGGER | ModFlags::HIT),
        "to dagger attacks" => Scope::default().flags(ModFlags::DAGGER | ModFlags::HIT),
        "with dagger attacks" => Scope::default().flags(ModFlags::DAGGER | ModFlags::HIT),
        "with maces" => Scope::default().flags(ModFlags::MACE | ModFlags::HIT),
        "to mace attacks" => Scope::default().flags(ModFlags::MACE | ModFlags::HIT),
        "with mace attacks" => Scope::default().flags(ModFlags::MACE | ModFlags::HIT),
        "with staves" => Scope::default().flags(ModFlags::STAFF | ModFlags::HIT),
        "to staff attacks" => Scope::default().flags(ModFlags::STAFF | ModFlags::HIT),
        "with staff attacks" => Scope::default().flags(ModFlags::STAFF | ModFlags::HIT),
        "with quarterstaves" => Scope::default().flags(ModFlags::STAFF | ModFlags::HIT),
        "to quarterstaff attacks" => Scope::default().flags(ModFlags::STAFF | ModFlags::HIT),
        "with quarterstaff attacks" => Scope::default().flags(ModFlags::STAFF | ModFlags::HIT),
        "with swords" => Scope::default().flags(ModFlags::SWORD | ModFlags::HIT),
        "to sword attacks" => Scope::default().flags(ModFlags::SWORD | ModFlags::HIT),
        "with sword attacks" => Scope::default().flags(ModFlags::SWORD | ModFlags::HIT),
        "with flails" => Scope::default().flags(ModFlags::FLAIL | ModFlags::HIT),
        "to flail attacks" => Scope::default().flags(ModFlags::FLAIL | ModFlags::HIT),
        "with flail attacks" => Scope::default().flags(ModFlags::FLAIL | ModFlags::HIT),
        "with spears" => Scope::default().flags(ModFlags::SPEAR | ModFlags::HIT),
        "to spear attacks" => Scope::default().flags(ModFlags::SPEAR | ModFlags::HIT),
        "with spear attacks" => Scope::default().flags(ModFlags::SPEAR | ModFlags::HIT),
        "with wands" => Scope::default().flags(ModFlags::WAND | ModFlags::HIT),
        "to wand attacks" => Scope::default().flags(ModFlags::WAND | ModFlags::HIT),
        "with wand attacks" => Scope::default().flags(ModFlags::WAND | ModFlags::HIT),
        "unarmed" => Scope::default().flags(ModFlags::UNARMED | ModFlags::HIT),
        "unarmed melee" =>
            Scope::default().flags(ModFlags::UNARMED | ModFlags::MELEE | ModFlags::HIT),
        "with unarmed attacks" => Scope::default().flags(ModFlags::UNARMED | ModFlags::HIT),
        "with unarmed melee attacks" => Scope::default().flags(ModFlags::UNARMED | ModFlags::MELEE),
        "to unarmed attacks" => Scope::default().flags(ModFlags::UNARMED | ModFlags::HIT),
        "to unarmed melee hits" =>
            Scope::default().flags(ModFlags::UNARMED | ModFlags::MELEE | ModFlags::HIT),
        "with melee weapons" => Scope::default().flags(ModFlags::POE2_WEAPON_MELEE),
        "with melee weapon attacks" => Scope::default().flags(ModFlags::POE2_WEAPON_MELEE),
        "from melee weapons" => Scope::default().flags(ModFlags::POE2_WEAPON_MELEE),
        "from melee weapon attacks" =>
            Scope::default().flags(ModFlags::POE2_WEAPON_MELEE | ModFlags::HIT),
        "melee weapon" => Scope::default().flags(ModFlags::POE2_WEAPON_MELEE),
        "with one-handed attacks" =>
            Scope::default().flags(ModFlags::POE2_WEAPON_1H | ModFlags::HIT),
        "with one handed weapons" =>
            Scope::default().flags(ModFlags::POE2_WEAPON_1H | ModFlags::HIT),
        "with one handed melee weapons" => Scope::default()
            .flags(ModFlags::POE2_WEAPON_1H | ModFlags::POE2_WEAPON_MELEE | ModFlags::HIT),
        "with two handed weapons" =>
            Scope::default().flags(ModFlags::POE2_WEAPON_2H | ModFlags::HIT),
        "with two handed melee weapons" => Scope::default()
            .flags(ModFlags::POE2_WEAPON_2H | ModFlags::POE2_WEAPON_MELEE | ModFlags::HIT),
        "with ranged weapons" =>
            Scope::default().flags(ModFlags::POE2_WEAPON_RANGED | ModFlags::HIT),
        "spell" => Scope::default().flags(ModFlags::SPELL),
        "fire spell" => Scope::default().flags(ModFlags::SPELL).keywords(KeywordFlags::FIRE),
        "cold spell" => Scope::default().flags(ModFlags::SPELL).keywords(KeywordFlags::COLD),
        "lightning spell" =>
            Scope::default().flags(ModFlags::SPELL).keywords(KeywordFlags::LIGHTNING),
        "chaos spell" => Scope::default().flags(ModFlags::SPELL).keywords(KeywordFlags::CHAOS),
        "for spells" => Scope::default().flags(ModFlags::SPELL),
        "for spell skills" => Scope::default().flags(ModFlags::SPELL),
        "for spell damage" => Scope::default().flags(ModFlags::SPELL),
        "with spell damage" => Scope::default().flags(ModFlags::SPELL),
        "with spells" => Scope::default().keywords(KeywordFlags::SPELL),
        "with spell skills" => Scope::default().keywords(KeywordFlags::SPELL),
        "with triggered spells" =>
            Scope::default().keywords(KeywordFlags::SPELL).tag(skill_type("Triggered")),
        "by spells" => Scope::default().keywords(KeywordFlags::SPELL),
        "by your spells" => Scope::default().keywords(KeywordFlags::SPELL),
        "with attacks" => Scope::default().keywords(KeywordFlags::ATTACK),
        "by attacks" => Scope::default().keywords(KeywordFlags::ATTACK),
        "by your attacks" => Scope::default().keywords(KeywordFlags::ATTACK),
        "with attack skills" => Scope::default().keywords(KeywordFlags::ATTACK),
        "for attacks" => Scope::default().flags(ModFlags::ATTACK),
        "for attack damage" => Scope::default().flags(ModFlags::ATTACK),
        "weapon" => Scope::default().flags(ModFlags::WEAPON),
        "with weapons" => Scope::default().flags(ModFlags::WEAPON),
        "melee" => Scope::default().flags(ModFlags::MELEE),
        "crossbow" => Scope::default().flags(ModFlags::CROSSBOW),
        "for crossbow attacks" =>
            Scope::default().flags(ModFlags::CROSSBOW).tag(skill_type("CrossbowSkill")),
        "with melee attacks" => Scope::default().flags(ModFlags::MELEE),
        "to melee attacks" => Scope::default().flags(ModFlags::MELEE),
        "with melee damage" => Scope::default().flags(ModFlags::MELEE),
        "with melee critical hits" =>
            Scope::default().flags(ModFlags::MELEE).tag(condition("CriticalStrike")),
        "with melee skills" => Scope::default().tag(skill_type("Melee")),
        "which use melee attacks" =>
            Scope::default().tag(skill_type("Melee")).tag(skill_type("Attack")),
        "with bow skills" => Scope::default().keywords(KeywordFlags::BOW),
        "on melee hit" => Scope::default().flags(ModFlags::MELEE | ModFlags::HIT),
        "on hit" => Scope::default().flags(ModFlags::HIT),
        "with hits" => Scope::default().keywords(KeywordFlags::HIT),
        "with hits against nearby enemies" => Scope::default().keywords(KeywordFlags::HIT),
        "with hits and ailments" =>
            Scope::default().keywords(KeywordFlags::HIT | KeywordFlags::AILMENT),
        "with ailments" => Scope::default().flags(ModFlags::AILMENT),
        "with ailments from attack skills" =>
            Scope::default().flags(ModFlags::AILMENT).keywords(KeywordFlags::ATTACK),
        "with poison" => Scope::default().keywords(KeywordFlags::POISON),
        "with bleeding" => Scope::default().keywords(KeywordFlags::BLEED),
        "for ailments" => Scope::default().flags(ModFlags::AILMENT),
        "for poison" => Scope::default().keywords(KeywordFlags::POISON | KeywordFlags::MATCH_ALL),
        "for bleeding" => Scope::default().keywords(KeywordFlags::BLEED),
        "for ignite" => Scope::default().keywords(KeywordFlags::IGNITE),
        "against damage over time" => Scope::default().flags(ModFlags::DOT),
        "area" => Scope::default().flags(ModFlags::AREA),
        "with projectiles" => Scope::default().flags(ModFlags::PROJECTILE),
        "mine" => Scope::default().keywords(KeywordFlags::MINE),
        "with mines" => Scope::default().keywords(KeywordFlags::MINE),
        "trap" => Scope::default().keywords(KeywordFlags::TRAP),
        "with traps" => Scope::default().keywords(KeywordFlags::TRAP),
        "for traps" => Scope::default().keywords(KeywordFlags::TRAP),
        "that place mines or throw traps" =>
            Scope::default().keywords(KeywordFlags::MINE | KeywordFlags::TRAP),
        "that throw mines" => Scope::default().keywords(KeywordFlags::MINE),
        "that throw traps" => Scope::default().keywords(KeywordFlags::TRAP),
        "grenade" => Scope::default().tag(skill_type("Grenade")),
        "for grenade skills" => Scope::default().tag(skill_type("Grenade")),
        "hazard" => Scope::default().tag(skill_type("Hazard")),
        "brand" => Scope::default().tag(skill_type("Brand")),
        "totem" => Scope::default().keywords(KeywordFlags::TOTEM),
        "ballista" =>
            Scope::default().keywords(KeywordFlags::TOTEM).tag(condition("BallistaSkill")),
        "with totem skills" => Scope::default().keywords(KeywordFlags::TOTEM),
        "of totem skills" => Scope::default().keywords(KeywordFlags::TOTEM),
        "for skills used by totems" => Scope::default().keywords(KeywordFlags::TOTEM),
        "used by totems" => Scope::default().keywords(KeywordFlags::TOTEM),
        "totem skills that cast an aura" =>
            Scope::default().tag(skill_type("Aura")).keywords(KeywordFlags::TOTEM),
        "aura skills that summon totems" =>
            Scope::default().tag(skill_type("Aura")).keywords(KeywordFlags::TOTEM),
        "of aura skills" => Scope::default().tag(skill_type("Aura")),
        "of buff skills" => Scope::default().tag(skill_type("Buff")),
        "curse skills" => Scope::default().keywords(KeywordFlags::CURSE),
        "of curse skills" => Scope::default().keywords(KeywordFlags::CURSE),
        "of curses" => Scope::default().keywords(KeywordFlags::CURSE),
        "with curse skills" => Scope::default().keywords(KeywordFlags::CURSE),
        "of curse aura skills" =>
            Scope::default().tag(skill_type("Aura")).keywords(KeywordFlags::CURSE),
        "of curse auras" => Scope::default()
            .keywords(KeywordFlags::CURSE | KeywordFlags::AURA | KeywordFlags::MATCH_ALL),
        "of hex skills" => Scope::default().tag(skill_type("Hex")),
        "with hex skills" => Scope::default().tag(skill_type("Hex")),
        "of herald skills" => Scope::default().tag(skill_type("Herald")),
        "with herald skills" => Scope::default().tag(skill_type("Herald")),
        "with hits from herald skills" =>
            Scope::default().tag(skill_type("Herald")).keywords(KeywordFlags::HIT),
        "minion skills" => Scope::default().tag(skill_type("Minion")),
        "of minion skills" => Scope::default().tag(skill_type("Minion")),
        "of non-minion skills" => Scope::default().tag(skill_type("Minion").negated()),
        "of command skills" => Scope::default().tag(condition("CommandableSkill")),
        "of companion skills" => Scope::default().tag(skill_type("CreatesCompanion")),
        "of non-companion skills" => Scope::default().tag(skill_type("CreatesCompanion").negated()),
        "link skills" => Scope::default().tag(skill_type("Link")),
        "of link skills" => Scope::default().tag(skill_type("Link")),
        "for curses" => Scope::default().keywords(KeywordFlags::CURSE),
        "for hexes" => Scope::default().tag(skill_type("Hex")),
        "with warcries" => Scope::default().keywords(KeywordFlags::WARCRY),
        "warcry" => Scope::default().keywords(KeywordFlags::WARCRY),
        "vaal" => Scope::default().keywords(KeywordFlags::VAAL),
        "vaal skill" => Scope::default().keywords(KeywordFlags::VAAL),
        "with vaal skills" => Scope::default().keywords(KeywordFlags::VAAL),
        "with non-vaal skills" => Scope::default().tag(skill_type("Vaal").negated()),
        "with movement skills" => Scope::default().keywords(KeywordFlags::MOVEMENT),
        "of movement skills" => Scope::default().keywords(KeywordFlags::MOVEMENT),
        "of movement skills used" => Scope::default().keywords(KeywordFlags::MOVEMENT),
        "of travel skills" => Scope::default().tag(skill_type("Travel")),
        "of banner skills" => Scope::default().tag(skill_type("Banner")),
        "with lightning skills" => Scope::default().keywords(KeywordFlags::LIGHTNING),
        "for lightning skills" => Scope::default().keywords(KeywordFlags::LIGHTNING),
        "with cold skills" => Scope::default().keywords(KeywordFlags::COLD),
        "with fire skills" => Scope::default().keywords(KeywordFlags::FIRE),
        "with elemental skills" => Scope::default()
            .keywords(KeywordFlags::LIGHTNING | KeywordFlags::COLD | KeywordFlags::FIRE),
        "with chaos skills" => Scope::default().keywords(KeywordFlags::CHAOS),
        "with physical skills" => Scope::default().keywords(KeywordFlags::PHYSICAL),
        "with channelling skills" => Scope::default().tag(skill_type("Channel")),
        "with non-channelling skills" => Scope::default().tag(skill_type("Channel").negated()),
        "channelling" => Scope::default().tag(skill_type("Channel")),
        "channelling skills" => Scope::default().tag(skill_type("Channel")),
        "of channelling skills" => Scope::default().tag(skill_type("Channel")),
        "non-channelling" => Scope::default().tag(skill_type("Channel").negated()),
        "non-channelling skills" => Scope::default().tag(skill_type("Channel").negated()),
        "with brand skills" => Scope::default().tag(skill_type("Brand")),
        "for stance skills" => Scope::default().tag(skill_type("Stance")),
        "of stance skills" => Scope::default().tag(skill_type("Stance")),
        "mark skills" => Scope::default().tag(skill_type("Mark")),
        "of marks" => Scope::default().tag(skill_type("Mark")),
        "of mark skills" => Scope::default().tag(skill_type("Mark")),
        "of your mark skills" => Scope::default().tag(skill_type("Mark")),
        "with command skills" => Scope::default().tag(condition("CommandableSkill")),
        "for command skills" => Scope::default().tag(condition("CommandableSkill")),
        "while shapeshifted" => Scope::default().tag(condition("Shapeshifted")),
        "with plant skills" => Scope::default().tag(skill_type("Plant")),
        "with shield skills" => Scope::default().tag(skill_type("ShieldSkill")),
        "with storm skills" => Scope::default().tag(skill_type("Storm")),
        "minion" => Scope::default().for_minions(),
        "zombie" => Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Raise Zombie"])),
        "raised zombie" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Raise Zombie"])),
        "skeleton" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Skeletons"])),
        "spectre" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Raise Spectre"])),
        "raised spectre" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Raise Spectre"])),
        "golem" => Scope::default().for_minions().outer_tag(skill_type("Golem")),
        "chaos golem" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Chaos Golem"])),
        "flame golem" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Flame Golem"])),
        "increased flame golem" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Flame Golem"])),
        "ice golem" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Ice Golem"])),
        "lightning golem" => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Summon Lightning Golem"])),
        "stone golem" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Stone Golem"])),
        "animated guardian" =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Animate Guardian"])),
        "with physical damage" => Scope::default().tag(condition("PhysicalHasDamage")),
        "with lightning damage" => Scope::default().tag(condition("LightningHasDamage")),
        "with cold damage" => Scope::default().tag(condition("ColdHasDamage")),
        "with fire damage" => Scope::default().tag(condition("FireHasDamage")),
        "with chaos damage" => Scope::default().tag(condition("ChaosHasDamage")),
        "global" => Scope::default(),
        "from equipped shield" =>
            Scope::default().tag(slot_name("Weapon 2")).tag(condition("UsingShield")),
        "from equipped focus" =>
            Scope::default().tag(slot_name("Weapon 2")).tag(condition("UsingFocus")),
        "from equipped helmet" => Scope::default().tag(slot_name("Helmet")),
        "from equipped gloves and boots" => Scope::default().tag(any_slot(&["Gloves", "Boots"])),
        "from equipped boots and gloves" => Scope::default().tag(any_slot(&["Gloves", "Boots"])),
        "from equipped helmet and gloves" => Scope::default().tag(any_slot(&["Helmet", "Gloves"])),
        "from equipped helmet and boots" => Scope::default().tag(any_slot(&["Helmet", "Boots"])),
        "from your equipped body armour" => Scope::default().tag(slot_name("Body Armour")),
        "from equipped body armour" => Scope::default().tag(slot_name("Body Armour")),
        "from body armour" => Scope::default().tag(slot_name("Body Armour")),
        "from your body armour" => Scope::default().tag(slot_name("Body Armour")),
    }
}
