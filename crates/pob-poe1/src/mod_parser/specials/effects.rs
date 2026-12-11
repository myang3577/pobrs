//! Modifiers that several special lines share.

use pob_core::mod_db::{Mod, ModTag, ModValue, SocketSpec};

use crate::mod_parser::modifier::{
    ModFields, aura, base, enemy, flag, inc, list, max, minion, over, skill_data, skill_mod,
    text_list, wrapped,
};
use crate::mod_parser::skill_type::{BLESSING, REMOTE_MINED, SUMMONS_TOTEM, TRAPPED, TRIGGERED};
use crate::mod_parser::tables::words::DAMAGE_TYPES;
use crate::mod_parser::tag::{
    TagFields, cond, mult, not_cond, not_skill_type, skill_exact, socketed, socketed_in,
};
use crate::mod_parser::text::{pascal, title, title_words};

/// `ExplodeMod` with a chance in percent. `amount` is a percentage of life or a word. `kind` is
/// a damage type.
pub(in crate::mod_parser::specials) fn explode(
    chance: f64,
    amount: &str,
    kind: &str,
    tags: &[ModTag],
) -> Vec<Mod> {
    let amount = match amount {
        "tenth" => 10.0,
        "quarter" => 25.0,
        number => match number.parse() {
            Ok(amount) => amount,
            Err(_) => return Vec::new(),
        },
    };
    let fields = [
        ("type", ModValue::Text(title(kind))),
        ("chance", ModValue::Number(chance / 100.0)),
        ("amount", ModValue::Number(amount)),
        ("keyOfScaledMod", ModValue::from("chance")),
    ];
    let mut explosion = list("ExplodeMod", &fields);
    explosion.tags = tags.to_vec();
    vec![explosion, flag("CanExplode")]
}

/// Damage of one type that is converted to another type.
pub(in crate::mod_parser::specials) fn converted(from: &str, to: &str, percent: f64) -> Mod {
    let name = format!("{}DamageConvertTo{}", title(from), title(to));
    base(&name, percent)
}

/// Deals no damage of any type other than `kind`.
pub(in crate::mod_parser::specials) fn deal_only(kind: &str, for_minions: bool) -> Vec<Mod> {
    let kind = title(kind);
    if !DAMAGE_TYPES.contains(&kind.as_str()) {
        return Vec::new();
    }
    let others = DAMAGE_TYPES.iter().filter(|&&other| other != kind);
    let flags = others.map(|other| flag(&format!("DealNo{other}")));
    flags
        .map(|m| if for_minions { minion(m) } else { m })
        .collect()
}

/// Every non-damaging ailment.
pub(in crate::mod_parser::specials) fn non_damaging_ailments() -> impl Iterator<Item = &'static str>
{
    ["Chill", "Freeze", "Shock", "Scorch", "Brittle", "Sap"].into_iter()
}

pub(in crate::mod_parser::specials) fn ailment_duration(ailment: &str, seconds: f64) -> Vec<Mod> {
    let name = match ailment {
        "bleeding" | "bleed" => "Bleed",
        "ignite" => "Ignite",
        "poison" => "Poison",
        _ => return Vec::new(),
    };
    vec![over(&format!("{name}DurationBase"), seconds)]
}

/// Chance to defend with `percent` of armour: the most, the average, and the least effect.
pub(in crate::mod_parser::specials) fn defend(chance: f64, percent: f64) -> Vec<Mod> {
    let bonus = percent - 100.0;
    vec![
        max("ArmourDefense", bonus).tag(cond("ArmourMax")),
        max("ArmourDefense", (chance / 100.0).min(1.0) * bonus).tag(cond("ArmourAvg")),
        max("ArmourDefense", (chance / 100.0).floor().min(1.0) * bonus)
            .tag([not_cond("ArmourMax"), not_cond("ArmourAvg")]),
    ]
}

/// [`defend`] with a chance for each recent hit, up to `cap`.
pub(in crate::mod_parser::specials) fn defend_per_hit(
    chance: f64,
    percent: f64,
    cap: f64,
) -> Vec<Mod> {
    let per_hit = mult("BeenHitRecently").limit(cap / chance);
    let mut mods = defend(chance, percent);
    for m in mods.iter_mut().skip(1) {
        m.tags.push(per_hit.clone());
    }
    mods
}

pub(in crate::mod_parser::specials) fn gain_no(stat: &str, slot: &str) -> Vec<Mod> {
    let slot = match slot {
        "shield" => "Weapon 2".to_owned(),
        slot => title_words(slot),
    };
    vec![flag(&format!("GainNo{}From{slot}", pascal(stat)))]
}

/// Auras that a raised beast gives to the player.
pub(in crate::mod_parser::specials) fn beast_presence<const N: usize>(mods: [Mod; N]) -> Vec<Mod> {
    let from_ally = |inner| {
        let mut m = aura(inner);
        if let ModValue::ListEntry(fields) = &mut m.value {
            fields.insert("fromAllies".to_owned(), ModValue::Bool(true));
        }
        m.tag(cond("HaveBeastSpectre"))
    };
    mods.into_iter().map(from_ally).collect()
}

/// The item in `slot` gives nothing.
pub(in crate::mod_parser::specials) fn disabled_slot(slot: &str) -> Mod {
    list("CanNotUseItem", &[("slotName", ModValue::from(slot))])
}

/// Level or quality of the gems that match every word of `keyword`.
pub(in crate::mod_parser::specials) fn gem_property(keyword: &str, key: &str, value: f64) -> Mod {
    let fields = [
        ("keyword", ModValue::from(keyword)),
        ("key", ModValue::from(key)),
        ("value", ModValue::Number(value)),
    ];
    list("GemProperty", &fields)
}

/// [`gem_property`] whose value scales with the effect of the item.
pub(in crate::mod_parser::specials) fn scaled_gem_property(
    keyword: &str,
    key: &str,
    value: f64,
) -> Mod {
    let mut m = gem_property(keyword, key, value);
    if let ModValue::ListEntry(fields) = &mut m.value {
        fields.insert("keyOfScaledMod".to_owned(), ModValue::from("value"));
    }
    m
}

/// `inner` for each gem with `keyword` in one of the sockets.
pub(in crate::mod_parser::specials) fn socket_property(
    inner: Mod,
    keyword: &str,
    sockets: &[u32],
) -> Mod {
    let numbers = SocketSpec::Numbers(sockets.to_vec());
    wrapped("SocketProperty", inner).tag(socketed().keyword(keyword).sockets(numbers))
}

/// Grants a keystone while every socketed gem is red.
pub(in crate::mod_parser::specials) fn red_group_keystone(name: &str) -> Mod {
    let all_red = socketed().color("R").sockets(SocketSpec::All);
    wrapped("GroupProperty", text_list("Keystone", name)).tag(all_red)
}

/// The skill reserves nothing, unless it is a blessing.
pub(in crate::mod_parser::specials) fn no_reservation(skill: &str, tags: &[ModTag]) -> Vec<Mod> {
    let keys = [
        "manaReservationFlat",
        "lifeReservationFlat",
        "manaReservationPercent",
        "lifeReservationPercent",
    ];
    keys.into_iter()
        .map(|key| {
            let mut m = skill_data(key, ModValue::Number(0.0)).tag(skill_exact(skill));
            m.tags.extend_from_slice(tags);
            m.tag(not_skill_type(BLESSING))
        })
        .collect()
}

/// Exposure on hit after the player cast `curse`.
pub(in crate::mod_parser::specials) fn curse_exposure(element: &str, curse: &str) -> Mod {
    let exposure = base(&format!("{}Exposure", title(element)), -10.0);
    let cast = cond(&format!("SelfCast{}", pascal(curse)));
    enemy(exposure).tag([cast, cond("Effective")])
}

pub(in crate::mod_parser::specials) fn curse_on_self(skill: &str, level: f64) -> Mod {
    let fields = [
        ("skillName", ModValue::from(skill)),
        ("level", ModValue::Number(level)),
        ("applyToPlayer", ModValue::Bool(true)),
    ];
    list("ExtraCurse", &fields)
}

/// Skill name of a line, without the word `skill`.
fn skill_name(text: &str) -> String {
    text.replace(" skill", "").trim().to_owned()
}

/// A skill that the item grants.
pub(in crate::mod_parser::specials) fn granted_skill(
    skill: &str,
    level: f64,
    no_supports: bool,
) -> Vec<Mod> {
    let mut fields = vec![
        ("skillName", ModValue::Text(skill_name(skill))),
        ("level", ModValue::Number(level)),
    ];
    if no_supports {
        fields.push(("noSupports", ModValue::Bool(true)));
    }
    vec![list("ExtraSkill", &fields)]
}

/// A skill that an item or a passive triggers. [`Self::mods`] builds the modifiers.
pub(in crate::mod_parser::specials) struct Trigger {
    skill: String,
    fields: Vec<(&'static str, ModValue)>,
    ignore_hexproof: bool,
    on_crit: bool,
}

pub(in crate::mod_parser::specials) fn trigger_skill(skill: &str, level: f64) -> Trigger {
    let skill = skill_name(skill);
    Trigger {
        fields: vec![
            ("skillName", ModValue::Text(skill.clone())),
            ("level", ModValue::Number(level)),
            ("triggered", ModValue::Bool(true)),
        ],
        skill,
        ignore_hexproof: false,
        on_crit: false,
    }
}

impl Trigger {
    pub(in crate::mod_parser::specials) fn no_supports(mut self) -> Self {
        self.fields.push(("noSupports", ModValue::Bool(true)));
        self
    }

    pub(in crate::mod_parser::specials) fn chance(mut self, percent: f64) -> Self {
        self.fields
            .push(("triggerChance", ModValue::Number(percent)));
        self
    }

    /// Only the skill `source` triggers it.
    pub(in crate::mod_parser::specials) fn source(mut self, source: &str) -> Self {
        let source = ModValue::Text(skill_name(source));
        self.fields.push(("source", source));
        self
    }

    /// Needs `count` items with the influence.
    pub(in crate::mod_parser::specials) fn if_items(mut self, influence: &str, count: f64) -> Self {
        let multiplier = format!("{}Item", title(influence));
        self.fields
            .push(("itemRequirement", ModValue::Text(multiplier)));
        self.fields.push(("itemCount", ModValue::Number(count)));
        self
    }

    pub(in crate::mod_parser::specials) const fn ignore_hexproof(mut self) -> Self {
        self.ignore_hexproof = true;
        self
    }

    pub(in crate::mod_parser::specials) const fn on_crit(mut self) -> Self {
        self.on_crit = true;
        self
    }

    pub(in crate::mod_parser::specials) fn mods(self) -> Vec<Mod> {
        let this_skill = || skill_exact(&self.skill);
        let mut mods = vec![list("ExtraSkill", &self.fields)];
        if self.ignore_hexproof {
            mods.push(skill_data("ignoreHexproof", ModValue::Bool(true)).tag(this_skill()));
        }
        if self.on_crit {
            let trigger = skill_data("triggerOnCrit", ModValue::Bool(true));
            mods.push(skill_mod(trigger).tag(this_skill()));
        }
        mods
    }
}

/// A curse that hits trigger, with more or less effect.
pub(in crate::mod_parser::specials) fn trigger_curse(skill: &str, effect: f64) -> Vec<Mod> {
    let mut mods = trigger_skill(skill, 1.0).no_supports().mods();
    mods.push(inc("CurseEffect", effect).tag(skill_exact(&title_words(skill))));
    mods
}

/// A support that only an item has, for the skills in the item.
pub(in crate::mod_parser::specials) fn unique_support(skill_id: &str, level: f64) -> Mod {
    let fields = [
        ("skillId", ModValue::from(skill_id)),
        ("level", ModValue::Number(level)),
    ];
    list("ExtraSupport", &fields).tag(socketed())
}

/// A stat that the skill data of the tagged skill gets.
pub(in crate::mod_parser::specials) fn skill_stat(key: &str, value: f64) -> Mod {
    let fields = [
        ("key", ModValue::from(key)),
        ("value", ModValue::Number(value)),
    ];
    list("ExtraSkillStat", &fields)
}

/// The player uses the skill, not a totem, a trap, a mine, a trigger, or a mirage.
pub(in crate::mod_parser::specials) fn used_by_player() -> [ModTag; 5] {
    [
        not_skill_type(SUMMONS_TOTEM),
        not_skill_type(REMOTE_MINED),
        not_skill_type(TRAPPED),
        not_skill_type(TRIGGERED),
        not_cond("usedByMirage"),
    ]
}

/// A support for the skills in `slot`, or in the item that has the line.
pub(in crate::mod_parser::specials) fn extra_support(
    support: &str,
    level: f64,
    slot: Option<&str>,
    granted_skills_too: bool,
) -> Vec<Mod> {
    let fields = [
        ("name", ModValue::from(support.trim())),
        ("level", ModValue::Number(level)),
        (
            "applies_to_granted_skills",
            ModValue::Bool(granted_skills_too),
        ),
    ];
    let slot = match slot {
        None => socketed(),
        Some("main hand" | "main hand weapon") => socketed_in("Weapon 1"),
        Some("off hand" | "off hand weapon") => socketed_in("Weapon 2"),
        Some(slot) => socketed_in(&title_words(slot)),
    };
    vec![list("ExtraSupport", &fields).tag(slot)]
}
