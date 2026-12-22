//! Kinds of skills at the start of a line.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{cond, keyword_flag_and, not_skill_type, skill_type};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static SKILLS: &[PartEntry] = &[
    // Totem/trap/mine
    ("^attacks used by totems have ", |_| {
        part().flags(MF::ATTACK).keywords(KF::TOTEM)
    }),
    ("^totems have ", |_| part().keywords(KF::TOTEM)),
    ("^skills used by totems [hd][ae][va][el] ", |_| {
        part().keywords(KF::TOTEM)
    }),
    ("^spells cast by totems [hd][ae][va][el] ", |_| {
        part().flags(MF::SPELL).keywords(KF::TOTEM)
    }),
    ("^trap and mine damage ", |_| {
        part().keywords(KF::TRAP | KF::MINE)
    }),
    ("^skills used by traps [hgd][ae][via][enl] ", |_| {
        part().keywords(KF::TRAP)
    }),
    ("^skills which throw traps [hgd][ae][via][enl] ", |_| {
        part().keywords(KF::TRAP)
    }),
    ("^skills used by mines [hgd][ae][via][enl] ", |_| {
        part().keywords(KF::MINE)
    }),
    (
        "^skills which throw mines ([hgd]?[ae]?[via]?[enl]?[ ]?)",
        |_| part().keywords(KF::MINE),
    ),
    (
        "^skills used by your traps and mines ([hgd]?[ae]?[via]?[enl]?[ ]?)",
        |_| part().keywords(KF::TRAP | KF::MINE),
    ),
    // Local damage
    ("^attacks with this weapon ", |_| {
        part().tag(cond("{Hand}Attack")).tag(skill_type("Attack"))
    }),
    ("^attacks with this weapon [hd][ae][va][el] ", |_| {
        part().tag(cond("{Hand}Attack")).tag(skill_type("Attack"))
    }),
    ("^hits with this weapon [hd][ae][va][el] ", |_| {
        part()
            .flags(MF::HIT)
            .tag(cond("{Hand}Attack"))
            .tag(skill_type("Attack"))
    }),
    // Skill types
    ("^attacks [hd][ae][va][el] ", |_| part().flags(MF::ATTACK)),
    ("^attack skills [hd][ae][va][el] ", |_| {
        part().keywords(KF::ATTACK)
    }),
    ("^spells [hd][ae][va][el] a? ?", |_| part().flags(MF::SPELL)),
    ("^spell skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Spell"))
    }),
    ("^projectile attack skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("RangedAttack"))
    }),
    ("^projectiles from attacks [hd][ae][va][el] ", |_| {
        part().tag(skill_type("RangedAttack"))
    }),
    ("^arrows [hd][ae][va][el] ", |_| {
        part().tag(keyword_flag_and(KF::ARROW))
    }),
    ("^bow skills [hdf][aei][var][el] ", |_| {
        part().keywords(KF::BOW)
    }),
    ("^projectiles [hdf][aei][var][el] ", |_| {
        part().flags(MF::PROJECTILE)
    }),
    ("^projectiles ", |_| part().flags(MF::PROJECTILE)),
    ("^melee attacks have ", |_| part().flags(MF::MELEE)),
    ("^movement attack skills have ", |_| {
        part().flags(MF::ATTACK).keywords(KF::MOVEMENT)
    }),
    ("^travel skills have ", |_| part().tag(skill_type("Travel"))),
    ("^link skills have ", |_| part().tag(skill_type("Link"))),
    ("^lightning skills [hd][ae][va][el] a? ?", |_| {
        part().keywords(KF::LIGHTNING)
    }),
    ("^lightning spells [hd][ae][va][el] a? ?", |_| {
        part().flags(MF::SPELL).keywords(KF::LIGHTNING)
    }),
    ("^cold skills [hd][ae][va][el] a? ?", |_| {
        part().keywords(KF::COLD)
    }),
    ("^cold spells [hd][ae][va][el] a? ?", |_| {
        part().flags(MF::SPELL).keywords(KF::COLD)
    }),
    ("^fire skills [hd][ae][va][el] a? ?", |_| {
        part().keywords(KF::FIRE)
    }),
    ("^fire spells [hd][ae][va][el] a? ?", |_| {
        part().flags(MF::SPELL).keywords(KF::FIRE)
    }),
    ("^chaos skills [hd][ae][va][el] a? ?", |_| {
        part().keywords(KF::CHAOS)
    }),
    ("^vaal skills [hd][ae][va][el] ", |_| {
        part().keywords(KF::VAAL)
    }),
    ("^vaal skills require ", |_| part().keywords(KF::VAAL)),
    ("^non%-aura vaal skills require ", |_| {
        part().keywords(KF::VAAL).tag(not_skill_type("Aura"))
    }),
    ("^brand skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Brand"))
    }),
    ("^channelling skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Channel"))
    }),
    ("^curse skills [hd][ae][va][el] ", |_| {
        part().keywords(KF::CURSE)
    }),
    ("^hex skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Hex"))
    }),
    ("^mark skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Mark"))
    }),
    ("^melee skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Melee"))
    }),
    ("^guard skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Guard"))
    }),
    ("^banner skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Banner"))
    }),
    ("^nova spells [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Nova"))
    }),
    ("^area skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Area"))
    }),
    ("^aura skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Aura"))
    }),
    ("^prismatic skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("RandomElement"))
    }),
    ("^retaliation skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Retaliation"))
    }),
    ("^pact skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type("Pact"))
    }),
    ("^warcry skills have ", |_| part().tag(skill_type("Warcry"))),
    ("^non%-curse aura skills have ", |_| {
        part()
            .tag(skill_type("Aura"))
            .tag(not_skill_type("AppliesCurse"))
    }),
    ("^non%-channelling skills have ", |_| {
        part().tag(not_skill_type("Channel"))
    }),
    ("^non%-vaal skills deal ", |_| {
        part().tag(not_skill_type("Vaal"))
    }),
    ("^skills [hgdf][aei][vari][eln] ", |_| part()),
];
