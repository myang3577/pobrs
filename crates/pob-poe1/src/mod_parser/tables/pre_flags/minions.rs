//! Minions at the start of a line.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::part::{Wrap, part};
use crate::mod_parser::skill_type::{GOLEM, HERALD, MINION};
use crate::mod_parser::tag::{
    cond, enemy_cond, not_skill_type, skill, skill_exact, skill_id, skill_type, skills,
};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static MINIONS: &[PartEntry] = &[
    // Add to minion
    ("^minions ", |_| part().wrap(Wrap::Minion)),
    ("^minions [hd][ae][va][el] ", |_| part().wrap(Wrap::Minion)),
    (
        "^while a unique enemy is in your presence, minions [hd][ae][va][el] ",
        |_| {
            part()
                .wrap(Wrap::Minion)
                .outer_tag(enemy_cond("RareOrUnique"))
        },
    ),
    (
        "^while a pinnacle atlas boss is in your presence, minions [hd][ae][va][el] ",
        |_| {
            part()
                .wrap(Wrap::Minion)
                .outer_tag(enemy_cond("PinnacleBoss"))
        },
    ),
    ("^minions leech ", |_| part().wrap(Wrap::Minion)),
    ("^minions' attacks deal ", |_| {
        part().flags(MF::ATTACK).wrap(Wrap::Minion)
    }),
    ("^minions created recently have ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(cond("MinionsCreatedRecently"))
    }),
    ("^golems [hd][ae][va][el] ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill_type(GOLEM))
    }),
    ("^summoned golems [hd][ae][va][el] ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill_type(GOLEM))
    }),
    ("^golem skills have ", |_| part().tag(skill_type(GOLEM))),
    ("^non%-minion skills have ", |_| {
        part().tag(not_skill_type(MINION))
    }),
    ("^zombies [hd][ae][va][el] ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Raise Zombie"))
    }),
    ("^raised zombies [hd][ae][va][el] ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Raise Zombie"))
    }),
    ("^skeletons [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Skeletons"))
    }),
    ("^raging spirits [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Raging Spirit"))
    }),
    ("^summoned raging spirits [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Raging Spirit"))
    }),
    ("^r?a?i?s?e?d? ?spectres [hd][ae][va][el] ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Raise Spectre"))
    }),
    ("^chaos golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Chaos Golem"))
    }),
    ("^summoned chaos golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Chaos Golem"))
    }),
    ("^flame golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Flame Golem"))
    }),
    ("^summoned flame golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Flame Golem"))
    }),
    ("^ice golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Ice Golem"))
    }),
    ("^summoned ice golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Ice Golem"))
    }),
    ("^lightning golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Lightning Golem"))
    }),
    ("^summoned lightning golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Lightning Golem"))
    }),
    ("^stone golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Stone Golem"))
    }),
    ("^summoned stone golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Stone Golem"))
    }),
    ("^summoned carrion golems [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Carrion Golem"))
    }),
    ("^summoned skitterbots [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Carrion Golem"))
    }),
    (
        "^blink arrow and blink arrow clones [hd][ae][va][el] ",
        |_| part().wrap(Wrap::Minion).outer_tag(skill("Blink Arrow")),
    ),
    (
        "^mirror arrow and mirror arrow clones [hd][ae][va][el] ",
        |_| part().wrap(Wrap::Minion).outer_tag(skill("Mirror Arrow")),
    ),
    ("^animated weapons [hd][ae][va][el] ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Animate Weapon"))
    }),
    ("^animated guardians? deals? ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Animate Guardian"))
    }),
    ("^summoned holy relics [hd][ae][va][el] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill("Summon Holy Relic"))
    }),
    ("^summoned reaper [dh][ea][as]l?s? ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Summon Reaper"))
    }),
    ("^summoned arbalists [hgdf][aei][vair][eln] ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill_exact("Summon Arbalists"))
    }),
    ("^summoned arbalists' attacks have ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill_exact("Summon Arbalists"))
    }),
    ("^herald skills [hd][ae][va][el] ", |_| {
        part().tag(skill_type(HERALD))
    }),
    ("^agony crawler deals ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill_exact("Herald of Agony"))
    }),
    ("^summoned agony crawler fires ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill_exact("Herald of Agony"))
    }),
    ("^sentinels of purity deal ", |_| {
        part()
            .wrap(Wrap::Minion)
            .outer_tag(skill_exact("Herald of Purity"))
    }),
    ("^summoned sentinels of absolution have ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skill("Absolution"))
    }),
    ("^summoned sentinels have ", |_| {
        part().wrap(Wrap::Minion).outer_tag(skills(&[
            "Herald of Purity",
            "Dominating Blow",
            "Absolution",
        ]))
    }),
    ("^raised zombies' slam attack has ", |_| {
        part().tag(skill_id("ZombieSlam")).wrap(Wrap::Minion)
    }),
    (
        "^raised spectres, raised zombies, and summoned skeletons have ",
        |_| {
            part().wrap(Wrap::Minion).outer_tag(skills(&[
                "Raise Spectre",
                "Raise Zombie",
                "Summon Skeletons",
            ]))
        },
    ),
];
