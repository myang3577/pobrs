//! Phrases that limit a modifier to some skills or hits (`modFlagList`).

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::part::{Wrap, part};
use crate::mod_parser::skill_type::{
    AURA, BANNER, BRAND, CHANNEL, GOLEM, HERALD, HEX, LINK, MARK, MELEE, MINION, RETALIATION,
    STANCE, TRAVEL, TRIGGERED, VAAL,
};
use crate::mod_parser::tag::{
    cond, global, mod_flag_or, not_skill_type, skill, skill_type, slot, slots, stat_at_least,
};
use crate::mod_parser::weapons::{WEAPON_1H, WEAPON_2H, WEAPON_MELEE, WEAPON_RANGED};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static MOD_FLAGS: &[PartEntry] = &[
    // Weapon types
    ("with axes", |_| part().flags(MF::AXE | MF::HIT)),
    ("to axe attacks", |_| part().flags(MF::AXE | MF::HIT)),
    ("with axe attacks", |_| part().flags(MF::AXE | MF::HIT)),
    ("with axes or swords", |_| {
        part().flags(MF::HIT).tag(mod_flag_or(MF::AXE | MF::SWORD))
    }),
    ("with bows", |_| part().flags(MF::BOW | MF::HIT)),
    ("to bow attacks", |_| part().flags(MF::BOW | MF::HIT)),
    ("with bow attacks", |_| part().flags(MF::BOW | MF::HIT)),
    ("with claws", |_| part().flags(MF::CLAW | MF::HIT)),
    ("with claws or daggers", |_| {
        part()
            .flags(MF::HIT)
            .tag(mod_flag_or(MF::CLAW | MF::DAGGER))
    }),
    ("to claw attacks", |_| part().flags(MF::CLAW | MF::HIT)),
    ("with claw attacks", |_| part().flags(MF::CLAW | MF::HIT)),
    ("claw attacks", |_| part().flags(MF::CLAW | MF::HIT)),
    ("dealt with claws", |_| part().flags(MF::CLAW | MF::HIT)),
    ("with daggers", |_| part().flags(MF::DAGGER | MF::HIT)),
    ("to dagger attacks", |_| part().flags(MF::DAGGER | MF::HIT)),
    ("with dagger attacks", |_| {
        part().flags(MF::DAGGER | MF::HIT)
    }),
    ("with maces", |_| part().flags(MF::MACE | MF::HIT)),
    ("to mace attacks", |_| part().flags(MF::MACE | MF::HIT)),
    ("with mace attacks", |_| part().flags(MF::MACE | MF::HIT)),
    ("with maces and sceptres", |_| {
        part().flags(MF::MACE | MF::HIT)
    }),
    ("with maces or sceptres", |_| {
        part().flags(MF::MACE | MF::HIT)
    }),
    ("with maces, sceptres or staves", |_| {
        part().flags(MF::HIT).tag(mod_flag_or(MF::MACE | MF::STAFF))
    }),
    ("to mace and sceptre attacks", |_| {
        part().flags(MF::MACE | MF::HIT)
    }),
    ("to mace or sceptre attacks", |_| {
        part().flags(MF::MACE | MF::HIT)
    }),
    ("with mace or sceptre attacks", |_| {
        part().flags(MF::MACE | MF::HIT)
    }),
    ("with staves", |_| part().flags(MF::STAFF | MF::HIT)),
    ("to staff attacks", |_| part().flags(MF::STAFF | MF::HIT)),
    ("with staff attacks", |_| part().flags(MF::STAFF | MF::HIT)),
    ("with swords", |_| part().flags(MF::SWORD | MF::HIT)),
    ("to sword attacks", |_| part().flags(MF::SWORD | MF::HIT)),
    ("with sword attacks", |_| part().flags(MF::SWORD | MF::HIT)),
    ("with wands", |_| part().flags(MF::WAND | MF::HIT)),
    ("to wand attacks", |_| part().flags(MF::WAND | MF::HIT)),
    ("with wand attacks", |_| part().flags(MF::WAND | MF::HIT)),
    ("unarmed", |_| part().flags(MF::UNARMED | MF::HIT)),
    ("unarmed melee", |_| {
        part().flags(MF::UNARMED | MF::MELEE | MF::HIT)
    }),
    ("with unarmed attacks", |_| {
        part().flags(MF::UNARMED | MF::HIT)
    }),
    ("with unarmed melee attacks", |_| {
        part().flags(MF::UNARMED | MF::MELEE)
    }),
    ("with unarmed melee attack", |_| {
        part().flags(MF::UNARMED | MF::MELEE)
    }),
    ("to unarmed attacks", |_| {
        part().flags(MF::UNARMED | MF::HIT)
    }),
    ("to unarmed melee hits", |_| {
        part().flags(MF::UNARMED | MF::MELEE | MF::HIT)
    }),
    ("with melee weapons", |_| part().flags(WEAPON_MELEE)),
    ("with melee weapon attacks", |_| part().flags(WEAPON_MELEE)),
    ("from melee weapons", |_| part().flags(WEAPON_MELEE)),
    ("from melee weapon attacks", |_| {
        part().flags(WEAPON_MELEE | MF::HIT)
    }),
    ("melee weapon", |_| part().flags(WEAPON_MELEE)),
    ("with one handed weapons", |_| {
        part().flags(WEAPON_1H | MF::HIT)
    }),
    ("with one handed melee weapons", |_| {
        part().flags(WEAPON_1H | WEAPON_MELEE | MF::HIT)
    }),
    ("with two handed weapons", |_| {
        part().flags(WEAPON_2H | MF::HIT)
    }),
    ("with two handed melee weapons", |_| {
        part().flags(WEAPON_2H | WEAPON_MELEE | MF::HIT)
    }),
    ("with ranged weapons", |_| {
        part().flags(WEAPON_RANGED | MF::HIT)
    }),
    // Skill types
    ("spell", |_| part().flags(MF::SPELL)),
    ("for spells", |_| part().flags(MF::SPELL)),
    ("for spell damage", |_| part().flags(MF::SPELL)),
    ("with spell damage", |_| part().flags(MF::SPELL)),
    ("with spells", |_| part().keywords(KF::SPELL)),
    ("with spell skills", |_| part().keywords(KF::SPELL)),
    ("with triggered spells", |_| {
        part().keywords(KF::SPELL).tag(skill_type(TRIGGERED))
    }),
    ("by spells", |_| part().keywords(KF::SPELL)),
    ("by your spells", |_| part().keywords(KF::SPELL)),
    ("with attacks", |_| part().keywords(KF::ATTACK)),
    ("by attacks", |_| part().keywords(KF::ATTACK)),
    ("by your attacks", |_| part().keywords(KF::ATTACK)),
    ("with attack skills", |_| part().keywords(KF::ATTACK)),
    ("for attacks", |_| part().flags(MF::ATTACK)),
    ("for attack damage", |_| part().flags(MF::ATTACK)),
    ("weapon", |_| part().flags(MF::WEAPON)),
    ("with weapons", |_| part().flags(MF::WEAPON)),
    ("melee", |_| part().flags(MF::MELEE)),
    ("with melee attacks", |_| part().flags(MF::MELEE)),
    ("with melee critical strikes", |_| {
        part().flags(MF::MELEE).tag(cond("CriticalStrike"))
    }),
    ("with melee skills", |_| part().tag(skill_type(MELEE))),
    ("with bow skills", |_| part().keywords(KF::BOW)),
    ("on melee hit", |_| part().flags(MF::MELEE | MF::HIT)),
    ("on hit", |_| part().flags(MF::HIT)),
    ("with hits", |_| part().keywords(KF::HIT)),
    ("with hits against nearby enemies", |_| {
        part().keywords(KF::HIT)
    }),
    ("with hits and ailments", |_| {
        part().keywords(KF::HIT | KF::AILMENT)
    }),
    ("with ailments", |_| part().flags(MF::AILMENT)),
    ("with ailments from attack skills", |_| {
        part().flags(MF::AILMENT).keywords(KF::ATTACK)
    }),
    ("with poison", |_| part().keywords(KF::POISON)),
    ("with bleeding", |_| part().keywords(KF::BLEED)),
    ("for ailments", |_| part().flags(MF::AILMENT)),
    ("for poison", |_| {
        part().keywords(KF::POISON | KF::MATCH_ALL)
    }),
    ("for bleeding", |_| part().keywords(KF::BLEED)),
    ("for ignite", |_| part().keywords(KF::IGNITE)),
    ("against damage over time", |_| part().flags(MF::DOT)),
    ("area", |_| part().flags(MF::AREA)),
    ("mine", |_| part().keywords(KF::MINE)),
    ("with mines", |_| part().keywords(KF::MINE)),
    ("trap", |_| part().keywords(KF::TRAP)),
    ("with traps", |_| part().keywords(KF::TRAP)),
    ("for traps", |_| part().keywords(KF::TRAP)),
    ("skills which throw traps have", |_| {
        part().keywords(KF::TRAP)
    }),
    ("that place mines or throw traps", |_| {
        part().keywords(KF::MINE | KF::TRAP)
    }),
    ("that throw mines", |_| part().keywords(KF::MINE)),
    ("that throw traps", |_| part().keywords(KF::TRAP)),
    ("brand", |_| part().keywords(KF::BRAND)),
    ("totem", |_| part().keywords(KF::TOTEM)),
    ("with totem skills", |_| part().keywords(KF::TOTEM)),
    ("for skills used by totems", |_| part().keywords(KF::TOTEM)),
    ("totem skills that cast an aura", |_| {
        part().keywords(KF::TOTEM).tag(skill_type(AURA))
    }),
    ("aura skills that summon totems", |_| {
        part().keywords(KF::TOTEM).tag(skill_type(AURA))
    }),
    ("of aura skills", |_| part().tag(skill_type(AURA))),
    ("curse skills", |_| part().keywords(KF::CURSE)),
    ("of curse skills", |_| part().keywords(KF::CURSE)),
    ("with curse skills", |_| part().keywords(KF::CURSE)),
    ("of curse aura skills", |_| {
        part().keywords(KF::CURSE).tag(skill_type(AURA))
    }),
    ("of curse auras", |_| {
        part().keywords(KF::CURSE | KF::AURA | KF::MATCH_ALL)
    }),
    ("of hex skills", |_| part().tag(skill_type(HEX))),
    ("with hex skills", |_| part().tag(skill_type(HEX))),
    ("by retaliation skills", |_| {
        part().tag(skill_type(RETALIATION))
    }),
    ("of retaliation skills", |_| {
        part().tag(skill_type(RETALIATION))
    }),
    ("of herald skills", |_| part().tag(skill_type(HERALD))),
    ("with herald skills", |_| part().tag(skill_type(HERALD))),
    ("with hits from herald skills", |_| {
        part().keywords(KF::HIT).tag(skill_type(HERALD))
    }),
    ("minion skills", |_| part().tag(skill_type(MINION))),
    ("with minion skills", |_| part().tag(skill_type(MINION))),
    ("of minion skills", |_| part().tag(skill_type(MINION))),
    ("link skills", |_| part().tag(skill_type(LINK))),
    ("of link skills", |_| part().tag(skill_type(LINK))),
    ("for curses", |_| part().keywords(KF::CURSE)),
    ("for hexes", |_| part().tag(skill_type(HEX))),
    ("warcry", |_| part().keywords(KF::WARCRY)),
    ("vaal", |_| part().keywords(KF::VAAL)),
    ("vaal skill", |_| part().keywords(KF::VAAL)),
    ("with vaal skills", |_| part().keywords(KF::VAAL)),
    ("with non-vaal skills", |_| part().tag(not_skill_type(VAAL))),
    ("with movement skills", |_| part().keywords(KF::MOVEMENT)),
    ("of movement skills", |_| part().keywords(KF::MOVEMENT)),
    ("of movement skills used", |_| part().keywords(KF::MOVEMENT)),
    ("of travel skills", |_| part().tag(skill_type(TRAVEL))),
    ("of banner skills", |_| part().tag(skill_type(BANNER))),
    ("lightning skills", |_| part().keywords(KF::LIGHTNING)),
    ("with lightning skills", |_| part().keywords(KF::LIGHTNING)),
    ("with cold skills", |_| part().keywords(KF::COLD)),
    ("with fire skills", |_| part().keywords(KF::FIRE)),
    ("with elemental skills", |_| {
        part().keywords(KF::LIGHTNING | KF::COLD | KF::FIRE)
    }),
    ("with chaos skills", |_| part().keywords(KF::CHAOS)),
    ("with physical skills", |_| part().keywords(KF::PHYSICAL)),
    ("with channelling skills", |_| {
        part().tag(skill_type(CHANNEL))
    }),
    ("channelling", |_| part().tag(skill_type(CHANNEL))),
    ("channelling skills", |_| part().tag(skill_type(CHANNEL))),
    ("non-channelling", |_| part().tag(not_skill_type(CHANNEL))),
    ("non-channelling skills", |_| {
        part().tag(not_skill_type(CHANNEL))
    }),
    ("with brand skills", |_| part().tag(skill_type(BRAND))),
    ("for stance skills", |_| part().tag(skill_type(STANCE))),
    ("of stance skills", |_| part().tag(skill_type(STANCE))),
    ("mark skills", |_| part().tag(skill_type(MARK))),
    ("of mark skills", |_| part().tag(skill_type(MARK))),
    ("with skills that cost life", |_| {
        part().tag(stat_at_least("LifeCost", 1.0))
    }),
    ("minion", |_| part().wrap(Wrap::Minion)),
    ("zombie", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Raise Zombie"))
    }),
    ("raised zombie", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Raise Zombie"))
    }),
    ("skeleton", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Skeletons"))
    }),
    ("spectre", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Raise Spectre"))
    }),
    ("raised spectre", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Raise Spectre"))
    }),
    ("golem", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill_type(GOLEM))
    }),
    ("chaos golem", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Chaos Golem"))
    }),
    ("flame golem", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Flame Golem"))
    }),
    ("increased flame golem", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Flame Golem"))
    }),
    ("ice golem", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Ice Golem"))
    }),
    ("lightning golem", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Lightning Golem"))
    }),
    ("stone golem", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Stone Golem"))
    }),
    ("animated guardian", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Animate Guardian"))
    }),
    // Damage types
    ("with physical damage", |_| {
        part().tag(cond("PhysicalHasDamage"))
    }),
    ("with lightning damage", |_| {
        part().tag(cond("LightningHasDamage"))
    }),
    ("with cold damage", |_| part().tag(cond("ColdHasDamage"))),
    ("with fire damage", |_| part().tag(cond("FireHasDamage"))),
    ("with chaos damage", |_| part().tag(cond("ChaosHasDamage"))),
    // Other
    ("global", |_| part().tag(global())),
    ("from equipped shield", |_| part().tag(slot("Weapon 2"))),
    ("from equipped armour items", |_| {
        part().tag(slots(&[
            "Helmet",
            "Body Armour",
            "Gloves",
            "Boots",
            "Weapon 2",
        ]))
    }),
    ("from equipped helmet", |_| part().tag(slot("Helmet"))),
    ("from equipped helmet, body armour gloves and boots", |_| {
        part().tag(slots(&["Helmet", "Body Armour", "Gloves", "Boots"]))
    }),
    (
        "from equipped helmet, body armour, gloves, and boots",
        |_| part().tag(slots(&["Helmet", "Body Armour", "Gloves", "Boots"])),
    ),
    ("from equipped gloves and boots", |_| {
        part().tag(slots(&["Gloves", "Boots"]))
    }),
    ("from equipped boots and gloves", |_| {
        part().tag(slots(&["Gloves", "Boots"]))
    }),
    ("from equipped helmet and gloves", |_| {
        part().tag(slots(&["Helmet", "Gloves"]))
    }),
    ("from equipped helmet and boots", |_| {
        part().tag(slots(&["Helmet", "Boots"]))
    }),
    ("from your equipped body armour", |_| {
        part().tag(slot("Body Armour"))
    }),
    ("from equipped body armour", |_| {
        part().tag(slot("Body Armour"))
    }),
    ("from body armour", |_| part().tag(slot("Body Armour"))),
    ("from your body armour", |_| part().tag(slot("Body Armour"))),
];
