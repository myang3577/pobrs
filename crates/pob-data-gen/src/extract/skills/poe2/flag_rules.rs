//! The rules of upstream `inferBaseFlags`, in upstream's order: types and contexts are
//! skill-wide, and stats distinguish the stat sets of a skill.

use super::flags::{Facts, Inference, letters_between};

/// The duration stats that mark a summon's minions as temporary.
const TIMER_STATS: [&str; 8] = [
    "base_skill_effect_duration",
    "base_secondary_skill_effect_duration",
    "base_tertiary_skill_effect_duration",
    "base_totem_duration",
    "entangle_vine_duration_ms",
    "charged_staff_buff_duration_per_stack_ms",
    "active_skill_withered_base_duration_ms",
    "elemental_power_buff_base_duration_ms",
];

/// The damage over time stats: `^base_%a+_damage_to_deal_per_minute$`.
const DOT_HEAD: &str = "base_";
const DOT_SUFFIX: &str = "_damage_to_deal_per_minute";

/// Sets the inferred base flags of a stat set.
pub(super) fn infer(f: &Facts, x: &mut Inference<'_>) {
    attack_rules(f, x);
    weapon_rules(f, x);
    spell_rules(f, x);
    let spell = x.flag("spell");
    projectile_rules(f, x);
    melee_rules(f, x);
    let dot = f.any_stat(DOT_HEAD, DOT_SUFFIX, true);
    area_rules(f, x, dot);
    fake_hit_rules(f, x, spell);
    hit_rules(f, x);
    summon_rules(f, x);
    channel_rules(f, x);
    duration_rules(f, x, dot);
}

fn attack_rules(f: &Facts, x: &mut Inference<'_>) {
    // Shield attacks can also have NonWeaponAttack, but need the offhand damage path.
    let shield_stats = f.s("replace_off_hand_unarmed_attack_stats_with_shield_wieldable_type")
        || f.any_stat("off_hand_weapon_minimum_", "_damage", true);
    let shield = f.t("Attack") && f.t("ShieldSkill") && shield_stats;
    x.add(
        "attack",
        shield,
        "Attack + ShieldSkill with shield/offhand damage stats",
    );
    // Attack totems that use socketed skills lack Attack. Some monster beam spells have both.
    let socketed = f.t("Melee") || f.t("TotemsAreBallistae");
    x.add(
        "attack",
        f.t("SummonsTotem") && f.t("Meta") && socketed,
        "meta totem that uses socketed melee or ballista attacks",
    );
    x.add(
        "attack",
        f.t("Attack") && !f.t("Spell") && !f.t("NonWeaponAttack"),
        "Attack type without Spell or NonWeaponAttack",
    );
    x.add(
        "nonWeaponAttack",
        f.t("Attack") && f.t("NonWeaponAttack") && !shield,
        "Attack + NonWeaponAttack types",
    );
    x.add(
        "shieldAttack",
        shield,
        "Attack + ShieldSkill with shield/offhand damage stats",
    );
}

fn weapon_rules(f: &Facts, x: &mut Inference<'_>) {
    // Concoctions require an empty hand but replace its damage with their own.
    let unarmed_only = f
        .weapons
        .as_deref()
        .is_some_and(|weapons| weapons == ["Unarmed"]);
    let deals_damage = !f.s("base_deal_no_damage")
        && !f.s("replace_main_hand_unarmed_attack_stats_with_nothing_type");
    x.add(
        "unarmed",
        f.t("Attack") && unarmed_only && deals_damage,
        "attack restricted to Unarmed weapon class",
    );
    x.add(
        "thorns",
        f.s("display_skill_deals_thorns_damage"),
        "display_skill_deals_thorns_damage stat",
    );
}

fn spell_rules(f: &Facts, x: &mut Inference<'_>) {
    x.add("spell", f.t("Spell"), "Spell type");
    // Some support-granted effects omit Spell despite having a spell hit context.
    x.add(
        "spell",
        f.t("SkillGrantedBySupport") && !f.t("Attack") && f.c("SpellHit"),
        "support-granted non-attack with SpellHit context",
    );
}

fn projectile_rules(f: &Facts, x: &mut Inference<'_>) {
    // A reservation buff can carry projectile stats for the skill it triggers.
    let can_project = (f.t("Hit") || f.t("Projectile")) && !f.s("is_not_projectile_override");
    x.add(
        "projectile",
        can_project && f.s("base_is_projectile"),
        "base_is_projectile stat on a hit/projectile skill",
    );
    // Basic attacks can support both melee and ranged weapons without base_is_projectile.
    let arrow_stats = f.s("arrow_projectile_variation")
        || f.s("maintain_projectile_direction_when_using_contact_position");
    x.add(
        "projectile",
        can_project && f.t("RangedAttack") && f.t("Projectile") && arrow_stats,
        "RangedAttack + Projectile with arrow/contact projectile stats",
    );
}

fn melee_rules(f: &Facts, x: &mut Inference<'_>) {
    let melee = f.t("Melee") || f.s("attack_is_melee_override") || f.s("melee_range_+");
    let melee_attack = f.t("Attack") && melee && !f.s("attack_is_not_melee_override");
    let projectile = x.flag("projectile");
    x.add(
        "melee",
        melee_attack && !projectile,
        "melee attack type or stat, and not a projectile",
    );
    // A generic monster attack can switch between melee and projectile with its weapon.
    let fires_arrows = f.s("skill_can_fire_arrows") && f.s("base_is_projectile");
    x.add(
        "melee",
        melee_attack && f.t("Melee") && f.t("RangedAttack") && fires_arrows,
        "melee monster attack that can also fire arrows",
    );
}

fn area_rules(f: &Facts, x: &mut Inference<'_>, dot: bool) {
    let warcry = f.t("Warcry") && f.t("Nova");
    x.add("warcry", warcry, "Warcry + Nova types");
    // Ground damage and non-hitting area spells need not carry the hit's area stat.
    x.add("area", f.s("is_area_damage"), "is_area_damage stat");
    x.add("area", f.t("Area") && warcry, "Area type on a warcry");
    let spell_like = f.t("Spell") || f.t("AreaSpell") || f.t("AppliesCurse") || f.t("Offering");
    x.add(
        "area",
        f.t("Area") && !f.t("Hit") && spell_like,
        "Area type on a non-Hit spell, curse or offering",
    );
    x.add(
        "area",
        f.t("Area") && f.t("AreaSpell") && dot,
        "AreaSpell type with a damage over time stat",
    );
}

fn fake_hit_rules(f: &Facts, x: &mut Inference<'_>, spell: bool) {
    // Ailment-only parts use hit damage without dealing a direct hit. Use the stat set's
    // internal label ID so a neighbouring explosion still hits.
    let label = f.label_id.as_deref();
    x.add(
        "fakeHit",
        matches!(label, Some("Ignite" | "IgnitedGround")),
        "Ignite or IgnitedGround stat set label",
    );
    let burning =
        f.s("base_fire_damage_to_deal_per_minute") && f.s("spell_minimum_base_fire_damage");
    x.add(
        "fakeHit",
        spell && f.t("DamageOverTime") && burning,
        "DamageOverTime spell with fire hit and burning damage stats",
    );
    x.add(
        "fakeHit",
        f.s("display_skill_poisons_without_hit"),
        "display_skill_poisons_without_hit stat",
    );
}

fn hit_rules(f: &Facts, x: &mut Inference<'_>) {
    let fake_hit = x.flag("fakeHit");
    // CalcActiveSkill already derives hit from Attack, Hit and Projectile. Contexts are
    // skill-wide, so require area damage on this part as well.
    let hit_type = f.t("Attack") || f.t("Hit") || f.t("Projectile");
    let hit_context = f.c("SpellHit") || f.c("SecondaryHit");
    let area_damage = f.t("Area") && f.s("is_area_damage") && !f.t("DamageOverTime");
    x.add(
        "hit",
        !hit_type && area_damage && hit_context,
        "area damage with a spell/secondary hit context but no hit type",
    );
    // Ground and other DoT-only parts would otherwise get hit from the skill's types. Another
    // part's DoT stat is not evidence, and a main attack part hits with its weapon without damage
    // stats.
    let own_dot = f
        .stats()
        .iter()
        .any(|id| !f.base_stats.contains(id) && letters_between(id, DOT_HEAD, DOT_SUFFIX, true));
    let hit_damage = f.any_stat("m[ia][nx]imum_base_", "_damage", false)
        || f.any_stat("weapon_m[ia][nx]imum_", "_damage", false);
    let weapon_hit = f.t("Attack") && f.is_base;
    let damage_type = hit_type || f.t("Damage");
    x.add_value(
        "hit",
        damage_type && f.t("CrossbowAmmoSkill"),
        "crossbow ammo skills do not hit themselves",
        false,
    );
    let no_hit = !hit_damage && !weapon_hit && !fake_hit && !f.s("display_statset_no_hit_damage");
    x.add_value(
        "hit",
        damage_type && own_dot && no_hit,
        "stat set adds damage over time without hit damage",
        false,
    );
}

fn summon_rules(f: &Facts, x: &mut Inference<'_>) {
    x.add(
        "aura",
        f.t("Aura") && f.t("Persistent") && !f.t("Meta"),
        "persistent non-meta Aura",
    );
    x.add("totem", f.t("SummonsTotem"), "SummonsTotem type");
    x.add("totem", f.t("UsedByTotem"), "UsedByTotem type");
    x.add("minion", f.minion_list.is_some(), "has a #minionList");
    x.add(
        "minion",
        f.t("Minion") && f.t("CreatesMinion") && !f.t("Offering") && !f.t("Hit"),
        "Minion + CreatesMinion types without hit or offering",
    );
    // An empty #minionList selects a monster from the build instead of a fixed summon.
    if f.minion_list == Some(0) {
        x.add(
            "summonBeast",
            f.t("CreatesCompanion"),
            "empty #minionList on a companion summon",
        );
        x.add(
            "spectre",
            f.t("CreatesUndeadMinion"),
            "empty #minionList on an undead summon",
        );
    }
}

fn channel_rules(f: &Facts, x: &mut Inference<'_>) {
    // A sustained channel can hit repeatedly without a release.
    if f.t("Channel") && !f.t("Sustained") {
        let release = f.t("GainsStages")
            || f.t("Travel")
            || f.s("base_minimum_channel_time_ms")
            || f.s("channel_end_duration_as_%_of_use_time");
        x.add(
            "channelRelease",
            f.t("Hit") && release,
            "non-sustained channel with a release hit",
        );
        x.add(
            "channelRelease",
            f.t("EmpowersOtherSkill") && f.s("channel_skill_end_animation_duration_override_ms"),
            "non-sustained channel that empowers on release",
        );
    }
    let chain_stats =
        f.s("number_of_chains") || f.s("active_skill_damage_+%_final_per_time_chained");
    x.add(
        "chaining",
        f.t("Chains") && chain_stats,
        "Chains type with a chain count or per-chain damage stat",
    );
}

fn duration_rules(f: &Facts, x: &mut Inference<'_>, dot: bool) {
    let minion = x.flag("minion");
    // On a summon, a timer marks the minions as temporary.
    let timed = TIMER_STATS.iter().any(|stat| f.s(stat));
    x.add(
        "duration",
        f.t("Buff") && f.t("EmpowersOtherSkill") && f.s("base_osm_duration"),
        "empowering buff with base_osm_duration",
    );
    x.add(
        "duration",
        timed && minion,
        "duration stat on a minion summon",
    );
    x.add(
        "duration",
        timed && f.t("Duration"),
        "duration stat with Duration type",
    );
    let dot_skill = dot || f.s("spell_damage_modifiers_apply_to_skill_dot");
    x.add(
        "duration",
        timed && dot_skill,
        "duration stat on a damage over time skill",
    );
}
