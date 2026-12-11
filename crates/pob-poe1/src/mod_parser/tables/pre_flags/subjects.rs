//! Slots, enemies, allies, and states at the start of a line.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::part::{Wrap, part};
use crate::mod_parser::skill_type::{PROJECTILE, SPELL};
use crate::mod_parser::tag::{
    TagFields, any_cond, cond, enemy_cond, mult, mult_at_least, skill_type, skills, slot_number,
    socketed,
};
use crate::mod_parser::text::title;

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static SUBJECTS: &[PartEntry] = &[
    // Slot specific
    ("^left ring slot: ", |_| part().tag(slot_number(1))),
    ("^right ring slot: ", |_| part().tag(slot_number(2))),
    ("^socketed gems ([hgd]?[ae]?[via]?[enl]?%s?)", |_| {
        part().for_skills(socketed())
    }),
    ("^socketed skills [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed())
    }),
    ("^socketed travel skills [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("travel"))
    }),
    ("^socketed warcry skills [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("warcry"))
    }),
    ("^socketed attacks [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("attack"))
    }),
    ("^socketed spells [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("spell"))
    }),
    ("^socketed curse gems [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("curse"))
    }),
    ("^socketed melee gems [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("melee"))
    }),
    ("^socketed golem gems [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("golem"))
    }),
    ("^socketed golem skills [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("golem"))
    }),
    ("^socketed golem skills have minions ", |_| {
        part().for_skills(socketed().keyword("golem"))
    }),
    ("^socketed vaal skills [hgd][ae][via][enl] ", |_| {
        part().for_skills(socketed().keyword("vaal"))
    }),
    (
        "^socketed projectile spells [hgdf][aei][viar][enl] ",
        |_| {
            part()
                .tag(skill_type(PROJECTILE))
                .tag(skill_type(SPELL))
                .for_skills(socketed())
        },
    ),
    // Enemy modifiers
    ("^enemies withered by you [th]a[vk]e ", |_| {
        part()
            .tag(mult_at_least("WitheredStack", 1.0))
            .wrap(Wrap::Enemy)
    }),
    ("^enemies (%a+) by you take ", |c| {
        part()
            .tag(cond(&title(c.text(1))))
            .suffix("Taken")
            .wrap(Wrap::Enemy)
    }),
    ("^enemies (%a+) by ", |c| {
        part().tag(cond(&title(c.text(1)))).wrap(Wrap::Enemy)
    }),
    ("^enemies (%a+) by you have ", |c| {
        part().tag(cond(&title(c.text(1)))).wrap(Wrap::Enemy)
    }),
    (
        "^while a pinnacle atlas boss is in your presence, enemies you've hit recently have ",
        |_| {
            part()
                .wrap(Wrap::Enemy)
                .outer_tag(cond("HitRecently"))
                .outer_tag(enemy_cond("PinnacleBoss"))
        },
    ),
    (
        "^while a unique enemy is in your presence, enemies you've hit recently have ",
        |_| {
            part()
                .wrap(Wrap::Enemy)
                .outer_tag(cond("HitRecently"))
                .outer_tag(enemy_cond("RareOrUnique"))
        },
    ),
    ("^enemies you've hit recently have ", |_| {
        part().wrap(Wrap::Enemy).outer_tag(cond("HitRecently"))
    }),
    ("^hits against enemies (%a+) by you have ", |c| {
        part().tag(enemy_cond(&title(c.text(1))))
    }),
    ("^enemies shocked or frozen by you take ", |_| {
        part()
            .tag(any_cond(&["Shocked", "Frozen"]))
            .suffix("Taken")
            .wrap(Wrap::Enemy)
    }),
    (
        "^enemies affected by your spider's webs [thd][ae][avk][el] ",
        |_| {
            part()
                .tag(mult_at_least("Spider's WebStack", 1.0))
                .wrap(Wrap::Enemy)
        },
    ),
    ("^enemies you curse take ", |_| {
        part().tag(cond("Cursed")).suffix("Taken").wrap(Wrap::Enemy)
    }),
    ("^enemies you curse ", |_| {
        part().tag(cond("Cursed")).wrap(Wrap::Enemy)
    }),
    ("^nearby enemies take ", |_| {
        part().suffix("Taken").wrap(Wrap::Enemy)
    }),
    ("^nearby enemies have ", |_| part().wrap(Wrap::Enemy)),
    ("^nearby enemies deal ", |_| part().wrap(Wrap::Enemy)),
    ("^nearby enemies'? ", |_| part().wrap(Wrap::Enemy)),
    ("^nearby enemy monsters' ", |_| part().wrap(Wrap::Enemy)),
    ("against you", |_| part().wrap(Wrap::EnemyOfActor)),
    ("^hits against you ", |_| {
        part().flags(MF::HIT).wrap(Wrap::Enemy)
    }),
    ("^enemies near your totems deal ", |_| {
        part().wrap(Wrap::Enemy)
    }),
    // Other
    ("^players ", |_| part()),
    ("^your flasks grant ", |_| part()),
    ("^when hit, ", |_| part()),
    ("^you and allies [hgd][ae][via][enl] ", |_| part()),
    ("^auras from your skills grant ", |_| {
        part().wrap(Wrap::AuraEffect)
    }),
    ("^auras grant ", |_| part().wrap(Wrap::AuraEffect)),
    ("^banners also grant ", |_| part().wrap(Wrap::BannerEffect)),
    ("^you and nearby allies ", |_| part().wrap(Wrap::Aura)),
    ("^you and nearby allies [hgd][ae][via][enl] ", |_| {
        part().wrap(Wrap::Aura)
    }),
    ("^nearby allies [hgd][ae][via][enl] ", |_| {
        part().wrap(Wrap::AllyAura)
    }),
    ("^every rage also grants ", |_| {
        part().tag(mult("RageEffect"))
    }),
    ("^each rage also grants ", |_| {
        part().tag(mult("RageEffect"))
    }),
    (
        "^you and allies affected by auras from your skills [hgd][ae][via][enl] ",
        |_| part().tag(cond("AffectedByAura")),
    ),
    ("^take ", |_| part().suffix("Taken")),
    ("^marauder: ", |_| {
        part().tag(cond("ConnectedToMarauderStart"))
    }),
    ("^duelist: ", |_| {
        part().tag(cond("ConnectedToDuelistStart"))
    }),
    ("^ranger: ", |_| part().tag(cond("ConnectedToRangerStart"))),
    ("^shadow: ", |_| part().tag(cond("ConnectedToShadowStart"))),
    ("^witch: ", |_| part().tag(cond("ConnectedToWitchStart"))),
    ("^templar: ", |_| {
        part().tag(cond("ConnectedToTemplarStart"))
    }),
    ("^scion: ", |_| part().tag(cond("ConnectedToScionStart"))),
    ("^skills supported by spellslinger have ", |_| {
        part().tag(cond("SupportedBySpellslinger"))
    }),
    (
        "^skills that have dealt a critical strike in the past 8 seconds deal ",
        |_| part().tag(cond("CritInPast8Sec")),
    ),
    ("^blink arrow and mirror arrow have ", |_| {
        part().tag(skills(&["Blink Arrow", "Mirror Arrow"]))
    }),
    ("attacks with energy blades ", |_| {
        part().flags(MF::ATTACK).tag(cond("AffectedByEnergyBlade"))
    }),
    ("^for each nearby corpse, ", |_| {
        part().tag(mult("NearbyCorpse"))
    }),
    ("^enemies in your link beams have ", |_| {
        part()
            .tag(cond("BetweenYouAndLinkedTarget"))
            .wrap(Wrap::Enemy)
    }),
    ("^consecrated ground you create a?l?s?o? ?grants ", |_| {
        part().tag(cond("OnConsecratedGround"))
    }),
    // While in the presence of...
    ("^while a unique enemy is in your presence, ", |_| {
        part().tag(enemy_cond("RareOrUnique"))
    }),
    ("^while a pinnacle atlas boss is in your presence, ", |_| {
        part().tag(enemy_cond("PinnacleBoss"))
    }),
];
