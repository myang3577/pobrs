//! Auras, curses, buffs, and charges.

use pob_core::mod_db::KeywordFlags as KF;

use crate::mod_parser::part::{Wrap, part};
use crate::mod_parser::skill_type::{APPLIES_CURSE, AURA, GOLEM, HERALD, HEX, MARK};
use crate::mod_parser::tag::{
    TagFields, cond, not_skill_type, skill, skill_exact, skill_type, skills_exact, socketed,
};

use super::{NameEntry, name, name_with};

pub(super) static EFFECTS_NAMES: &[NameEntry] = &[
    // Auras/curses/buffs
    name("aura effect", &["AuraEffect"]),
    name_with(
        "effect of non-curse auras you cast",
        &["AuraEffect"],
        || {
            part()
                .tag(skill_type(AURA))
                .tag(not_skill_type(APPLIES_CURSE))
        },
    ),
    name_with(
        "effect of non-curse auras from your skills",
        &["AuraEffect"],
        || {
            part()
                .tag(skill_type(AURA))
                .tag(not_skill_type(APPLIES_CURSE))
        },
    ),
    name_with(
        "effect of non-curse auras from your skills on your minions",
        &["AuraEffectOnSelf"],
        || {
            part()
                .tag(skill_type(AURA))
                .tag(not_skill_type(APPLIES_CURSE))
                .wrap(Wrap::Minion)
        },
    ),
    name_with("effect of non-curse auras", &["AuraEffect"], || {
        part().tag(not_skill_type(APPLIES_CURSE))
    }),
    name("effect of your curses", &["CurseEffect"]),
    name("effect of auras on you", &["AuraEffectOnSelf"]),
    name_with(
        "effect of auras on your minions",
        &["AuraEffectOnSelf"],
        || part().wrap(Wrap::Minion),
    ),
    name_with("effect of auras from mines", &["AuraEffect"], || {
        part().keywords(KF::MINE)
    }),
    name_with(
        "effect of auras from your vaal skills",
        &["AuraEffect"],
        || part().keywords(KF::VAAL),
    ),
    name(
        "effect of consecrated ground you create",
        &["ConsecratedGroundEffect"],
    ),
    name("curse effect", &["CurseEffect"]),
    name_with("effect of curses applied by bane", &["CurseEffect"], || {
        part().tag(cond("AppliedByBane"))
    }),
    name_with("effect of your marks", &["CurseEffect"], || {
        part().tag(skill_type(MARK))
    }),
    name_with("effect of marks", &["CurseEffect"], || {
        part().tag(skill_type(MARK))
    }),
    name("effect of arcane surge on you", &["ArcaneSurgeEffect"]),
    name_with("curse duration", &["Duration"], || {
        part().keywords(KF::CURSE)
    }),
    name_with("hex duration", &["Duration"], || {
        part().tag(skill_type(HEX))
    }),
    name_with("radius of auras", &["AreaOfEffect"], || {
        part().keywords(KF::AURA)
    }),
    name_with("radius of curses", &["AreaOfEffect"], || {
        part().keywords(KF::CURSE)
    }),
    name("buff effect", &["BuffEffect"]),
    name("effect of buffs on you", &["BuffEffectOnSelf"]),
    name_with(
        "effect of buffs granted by your golems",
        &["BuffEffect"],
        || part().tag(skill_type(GOLEM)),
    ),
    name_with(
        "effect of buffs granted by socketed golem skills",
        &["BuffEffect"],
        || part().for_skills(socketed().keyword("golem")),
    ),
    name_with(
        "effect of the buff granted by your stone golems",
        &["BuffEffect"],
        || part().tag(skill("Summon Stone Golem")),
    ),
    name_with(
        "effect of the buff granted by your lightning golems",
        &["BuffEffect"],
        || part().tag(skill("Summon Lightning Golem")),
    ),
    name_with(
        "effect of the buff granted by your ice golems",
        &["BuffEffect"],
        || part().tag(skill("Summon Ice Golem")),
    ),
    name_with(
        "effect of the buff granted by your flame golems",
        &["BuffEffect"],
        || part().tag(skill("Summon Flame Golem")),
    ),
    name_with(
        "effect of the buff granted by your chaos golems",
        &["BuffEffect"],
        || part().tag(skill("Summon Chaos Golem")),
    ),
    name_with(
        "effect of the buff granted by your carrion golems",
        &["BuffEffect"],
        || part().tag(skill("Summon Carrion Golem")),
    ),
    name_with("effect of offering spells", &["BuffEffect"], || {
        part().tag(skills_exact(&[
            "Bone Offering",
            "Flesh Offering",
            "Spirit Offering",
            "Blood Offering",
        ]))
    }),
    name_with("effect of offerings", &["BuffEffect"], || {
        part().tag(skills_exact(&[
            "Bone Offering",
            "Flesh Offering",
            "Spirit Offering",
            "Blood Offering",
        ]))
    }),
    name_with("effect of heralds on you", &["BuffEffect"], || {
        part().tag(skill_type(HERALD))
    }),
    name_with("effect of herald buffs on you", &["BuffEffect"], || {
        part().tag(skill_type(HERALD))
    }),
    name_with(
        "effect of buffs granted by your active ancestor totems",
        &["BuffEffect"],
        || {
            part().tag(skills_exact(&[
                "Ancestral Warchief",
                "Ancestral Protector",
                "Earthbreaker",
            ]))
        },
    ),
    name_with(
        "effect of buffs your ancestor totems grant ",
        &["BuffEffect"],
        || {
            part().tag(skills_exact(&[
                "Ancestral Warchief",
                "Ancestral Protector",
                "Earthbreaker",
            ]))
        },
    ),
    name("effect of shrine buffs on you", &["ShrineBuffEffect"]),
    name("effect of withered", &["WitherEffect"]),
    name_with("warcry effect", &["BuffEffect"], || {
        part().keywords(KF::WARCRY)
    }),
    name_with("aspect of the avian buff effect", &["BuffEffect"], || {
        part().tag(skill_exact("Aspect of the Avian"))
    }),
    name("maximum rage", &["MaximumRage"]),
    name("minimum rage", &["MinimumRage"]),
    name("rage effect", &["RageEffect"]),
    name("maximum fortification", &["MaximumFortification"]),
    name("fortification", &["MinimumFortification"]),
    name("fortification duration", &["FortifyDuration"]),
    name("maximum valour", &["MaximumValour"]),
    // Charges
    name("maximum power charge", &["PowerChargesMax"]),
    name("maximum power charges", &["PowerChargesMax"]),
    name("minimum power charge", &["PowerChargesMin"]),
    name("minimum power charges", &["PowerChargesMin"]),
    name("power charge duration", &["PowerChargesDuration"]),
    name("maximum frenzy charge", &["FrenzyChargesMax"]),
    name("maximum frenzy charges", &["FrenzyChargesMax"]),
    name("minimum frenzy charge", &["FrenzyChargesMin"]),
    name("minimum frenzy charges", &["FrenzyChargesMin"]),
    name("frenzy charge duration", &["FrenzyChargesDuration"]),
    name("maximum endurance charge", &["EnduranceChargesMax"]),
    name("maximum endurance charges", &["EnduranceChargesMax"]),
    name("minimum endurance charge", &["EnduranceChargesMin"]),
    name("minimum endurance charges", &["EnduranceChargesMin"]),
    name(
        "minimum endurance, frenzy and power charges",
        &["PowerChargesMin", "FrenzyChargesMin", "EnduranceChargesMin"],
    ),
    name("endurance charge duration", &["EnduranceChargesDuration"]),
    name(
        "maximum frenzy charges and maximum power charges",
        &["FrenzyChargesMax", "PowerChargesMax"],
    ),
    name(
        "maximum power charges and maximum endurance charges",
        &["PowerChargesMax", "EnduranceChargesMax"],
    ),
    name(
        "maximum endurance, frenzy and power charges",
        &["EnduranceChargesMax", "PowerChargesMax", "FrenzyChargesMax"],
    ),
    name(
        "endurance, frenzy and power charge duration",
        &[
            "PowerChargesDuration",
            "FrenzyChargesDuration",
            "EnduranceChargesDuration",
        ],
    ),
    name("maximum siphoning charge", &["SiphoningChargesMax"]),
    name("maximum siphoning charges", &["SiphoningChargesMax"]),
    name("maximum challenger charges", &["ChallengerChargesMax"]),
    name("maximum blitz charges", &["BlitzChargesMax"]),
    name("maximum number of crab barriers", &["CrabBarriersMax"]),
    name("maximum blood charges", &["BloodChargesMax"]),
    name("maximum spirit charges", &["SpiritChargesMax"]),
    name("charge duration", &["ChargeDuration"]),
];
