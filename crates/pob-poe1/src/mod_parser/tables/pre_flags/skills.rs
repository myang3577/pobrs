//! Kinds of skills at the start of a line.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::part::part;
use crate::mod_parser::skill_type::{
    APPLIES_CURSE, AREA, ATTACK, AURA, BANNER, BRAND, CHANNEL, GUARD, HEX, LINK, MARK, MELEE, NOVA,
    PACT, RANDOM_ELEMENT, RANGED_ATTACK, RETALIATION, SPELL, TRAVEL, VAAL, WARCRY,
};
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
        part().tag(cond("{Hand}Attack")).tag(skill_type(ATTACK))
    }),
    ("^attacks with this weapon [hd][ae][va][el] ", |_| {
        part().tag(cond("{Hand}Attack")).tag(skill_type(ATTACK))
    }),
    ("^hits with this weapon [hd][ae][va][el] ", |_| {
        part()
            .flags(MF::HIT)
            .tag(cond("{Hand}Attack"))
            .tag(skill_type(ATTACK))
    }),
    // Skill types
    ("^attacks [hd][ae][va][el] ", |_| part().flags(MF::ATTACK)),
    ("^attack skills [hd][ae][va][el] ", |_| {
        part().keywords(KF::ATTACK)
    }),
    ("^spells [hd][ae][va][el] a? ?", |_| part().flags(MF::SPELL)),
    ("^spell skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(SPELL))
    }),
    ("^projectile attack skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(RANGED_ATTACK))
    }),
    ("^projectiles from attacks [hd][ae][va][el] ", |_| {
        part().tag(skill_type(RANGED_ATTACK))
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
    ("^travel skills have ", |_| part().tag(skill_type(TRAVEL))),
    ("^link skills have ", |_| part().tag(skill_type(LINK))),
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
        part().keywords(KF::VAAL).tag(not_skill_type(AURA))
    }),
    ("^brand skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(BRAND))
    }),
    ("^channelling skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(CHANNEL))
    }),
    ("^curse skills [hd][ae][va][el] ", |_| {
        part().keywords(KF::CURSE)
    }),
    ("^hex skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(HEX))
    }),
    ("^mark skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(MARK))
    }),
    ("^melee skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(MELEE))
    }),
    ("^guard skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(GUARD))
    }),
    ("^banner skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(BANNER))
    }),
    ("^nova spells [hd][ae][va][el] ", |_| {
        part().tag(skill_type(NOVA))
    }),
    ("^area skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(AREA))
    }),
    ("^aura skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(AURA))
    }),
    ("^prismatic skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(RANDOM_ELEMENT))
    }),
    ("^retaliation skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(RETALIATION))
    }),
    ("^pact skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(PACT))
    }),
    ("^warcry skills have ", |_| part().tag(skill_type(WARCRY))),
    ("^non%-curse aura skills have ", |_| {
        part()
            .tag(skill_type(AURA))
            .tag(not_skill_type(APPLIES_CURSE))
    }),
    ("^non%-channelling skills have ", |_| {
        part().tag(not_skill_type(CHANNEL))
    }),
    ("^non%-vaal skills deal ", |_| {
        part().tag(not_skill_type(VAAL))
    }),
    ("^skills [hgdf][aei][vari][eln] ", |_| part()),
];
