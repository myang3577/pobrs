//! Lines whose captured words select the modifiers.

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    base, capitalize, entry, flag, inc, list, nested, pascal_case, skill_data,
};
use crate::mod_parser::parse::damage_type;
use crate::mod_parser::scan::Captures;
use crate::mod_parser::tags::{TagFields, multiplier, percent_stat, skill_id, skill_type};

/// `convert #% of <type> damage of <flag> skills to <type> damage`.
pub(super) fn convert_damage_of_skills(c: &Captures) -> Option<Vec<Mod>> {
    let flags = match c.text(3) {
        "attack" => ModFlags::ATTACK,
        "spell" => ModFlags::SPELL,
        "melee" => ModFlags::MELEE,
        "area" => ModFlags::AREA,
        "projectile" => ModFlags::PROJECTILE,
        _ => return None,
    };
    let (from, to) = (capitalize(c.text(2)), capitalize(c.text(4)));
    let name = format!("{from}DamageConvertTo{to}");
    Some(vec![base(&name, c.num(1)).with_flags(flags)])
}

/// `#% increased magnitude of elemental ailments you inflict`, with the keyword of the skills.
pub(super) fn elemental_ailment_magnitude(c: &Captures, keyword: KeywordFlags) -> Option<Vec<Mod>> {
    let value = match c.text(2) {
        "reduced" => -c.num(1),
        _ => c.num(1),
    };
    let ignite = if keyword.is_empty() {
        KeywordFlags::IGNITE
    } else {
        KeywordFlags::IGNITE | keyword | KeywordFlags::MATCH_ALL
    };
    Some(vec![
        inc("AilmentMagnitude", value).with_keyword_flags(ignite),
        inc("EnemyShockMagnitude", value).with_keyword_flags(keyword),
        inc("EnemyChillMagnitude", value).with_keyword_flags(keyword),
    ])
}

/// `<type> damage with hits is lucky`.
pub(super) fn lucky_hits(kind: &str) -> Option<Vec<Mod>> {
    let kind = damage_type(kind)?;
    Some(vec![base(&format!("{kind}LuckyHitsChance"), 100.0)])
}

/// `targets affected by abyssal wasting you inflict are <condition>`.
pub(super) fn abyssal_wasting_condition(name: &str) -> Option<Vec<Mod>> {
    if !matches!(name, "debilitated" | "hindered" | "blinded") {
        return None;
    }
    let fields = [
        ("condition", capitalize(name).as_str().into()),
        ("applyToEnemy", true.into()),
    ];
    Some(vec![list("AbyssalWastingImpliesCondition", entry(&fields))])
}

/// `abyssal wasting also applies -#% to <type> resistance`.
pub(super) fn abyssal_wasting_resistance(value: f64, kind: &str) -> Option<Vec<Mod>> {
    let resist = base(&format!("{}Resist", damage_type(kind)?), -value);
    let fields = [("mod", nested(&resist)), ("applyToEnemy", true.into())];
    Some(vec![list("AbyssalWastingAlsoGrants", entry(&fields))])
}

/// `has # to # <type> damage, +# to +# per boss's face broken`.
pub(super) fn facebreaker_damage(c: &Captures) -> Option<Vec<Mod>> {
    let kind = damage_type(c.text(3))?;
    let damage = |bound: &str, value| base(&format!("Facebreaker{kind}{bound}"), value);
    let per_face = || multiplier("BossFaceBroken");
    Some(vec![
        damage("Min", c.num(1)),
        damage("Max", c.num(2)),
        damage("Min", c.num(4)).with_tag(per_face()),
        damage("Max", c.num(5)).with_tag(per_face()),
    ])
}

/// `<kind> skills have +# to limit`.
pub(super) fn skill_limit(kind: &str, value: f64) -> Option<Vec<Mod>> {
    let name = match kind {
        "storm" => "Storm",
        "fissure" => "CreatesFissure",
        "orb" => "Orb",
        _ => return None,
    };
    Some(vec![
        base("AdditionalCooldownUses", value).with_tag(skill_type(name)),
    ])
}

/// `<skill> has no reservation`.
pub(super) fn no_reservation(skill: &str) -> Option<Vec<Mod>> {
    let keys = [
        "manaReservationFlat",
        "lifeReservationFlat",
        "manaReservationPercent",
        "lifeReservationPercent",
    ];
    let free = |key| {
        skill_data(key, 0.0.into())
            .with_tag(ModTag::skill_name(&[skill]))
            .with_tag(skill_type("Blessing").negated())
    };
    Some(keys.map(free).to_vec())
}

/// The resource and the damage type of a line that changes the damage that leech reads.
fn leech_resource(c: &Captures) -> Option<(String, String)> {
    let resource = c.text(1);
    matches!(resource, "life" | "mana" | "energy shield").then(|| {
        let kind = capitalize(c.text(2));
        (pascal_case(resource), kind)
    })
}

/// `<resource> leech recovers based on your <type> damage as well as physical damage`.
pub(super) fn leech_based_on(c: &Captures) -> Option<Vec<Mod>> {
    let mods = leech_resource(c).map(|(resource, kind)| {
        let name = format!("{resource}LeechBasedOn{kind}Damage");
        vec![flag(&name)]
    });
    Some(mods.unwrap_or_default())
}

/// `<resource> leech recovers based on your <type> damage instead of physical damage`.
pub(super) fn leech_based_only_on(c: &Captures) -> Option<Vec<Mod>> {
    let mut mods = leech_based_on(c)?;
    if let Some((resource, _)) = leech_resource(c) {
        let name = format!("Condition:No{resource}LeechFromPhysicalDamage");
        mods.push(flag(&name));
    }
    Some(mods)
}

/// `trigger <skill> on critical hit`. Another line of the same source grants the skill.
pub(super) fn trigger_on_crit(skill: &str) -> Option<Vec<Mod>> {
    let data = |key| skill_data(key, 1.0.into()).with_tag(ModTag::skill_name(&[skill]));
    Some(vec![data("triggered"), data("triggerOnCrit")])
}

/// `inflict corrupted blood for # seconds on block, dealing #% of your maximum life ...`. Upstream
/// sets skill stats, and the calculation reads the skill data that they set.
pub(super) fn bloodbarrier(c: &Captures) -> Option<Vec<Mod>> {
    let grant = entry(&[
        ("skillId", "BloodbarrierPlayer".into()),
        ("level", 1.0.into()),
        ("noSupports", true.into()),
        ("name", "Bloodbarrier".into()),
    ]);
    let skill = || skill_id("BloodbarrierPlayer");
    Some(vec![
        list("ExtraSkill", grant),
        base("PrimaryDuration", c.num(1)).with_tag(skill()),
        base("PhysicalDot", c.num(2))
            .with_tag(skill())
            .with_tag(percent_stat("Life", 1.0)),
    ])
}
