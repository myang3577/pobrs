//! Trigger supports that take their rate from another skill or from damage taken: Cast when
//! Damage Taken and Manaforged Arrows.

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, assert_global_trigger, eval_bundle,
    eval_groups, gem, set_skill_data, ticks,
};
use crate::{Gear, Node, Spec, TestResult, data, item};

pub(super) type CalcResult = Result<Poe1CalcOutput, Box<dyn std::error::Error>>;

fn skill_mut<'a>(
    bundle: &'a mut GameDataBundle,
    id: &str,
) -> Result<&'a mut pob_data_gen::game_data::SkillDef, Box<dyn std::error::Error>> {
    Ok(bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == id)
        .ok_or("missing skill")?)
}

/// Adds a trigger support with the given name, cooldown, and stored uses.
fn add_trigger_support(
    bundle: &mut GameDataBundle,
    id: &str,
    name: &str,
    cooldown: f64,
    stored_uses: Option<u32>,
) -> TestResult {
    let support = SkillSpec {
        add: &["Triggered"],
        ..SkillSpec::support(id, &[], "unused_stat", [0.0, 0.0], "Unused", "BASE")
    };
    add_skill(bundle, &support)?;
    let skill = skill_mut(bundle, id)?;
    name.clone_into(&mut skill.name);
    for level in &mut skill.levels {
        level.cooldown = Some(cooldown);
        level.stored_uses = stored_uses;
    }
    Ok(())
}

pub(super) fn group(slot: &str, gems: &[&str]) -> String {
    let gems: String = gems.iter().map(|name| gem(name)).collect();
    format!(r#"<Skill enabled="true" mainActiveSkill="1" slot="{slot}">{gems}</Skill>"#)
}

fn cwdt_output(threshold: f64) -> CalcResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("GuardSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    set_skill_data(
        &mut bundle,
        "GuardSpell",
        "triggeredByDamageTaken",
        &json!(threshold),
    )?;
    add_trigger_support(
        &mut bundle,
        "SupportDamageTakenTrigger",
        "Cast when Damage Taken",
        0.25,
        Some(1),
    )?;
    let groups = group("", &["GuardSpell", "SupportDamageTakenTrigger"]);
    eval_groups(&groups, &bundle)
}

#[test]
fn cast_when_damage_taken_triggers_at_the_support_cooldown() -> TestResult {
    let out = cwdt_output(1980.0)?;
    // 0.25 seconds rounds up to 8 server ticks.
    assert_global_trigger(&out, ticks(0.25));
    assert_close(out.stat("CWDTThreshold"), 1980.0);
    // The support's stored uses apply when the spell has none.
    assert_close(out.stat("StoredUses"), 1.0);
    Ok(())
}

/// Adds the base `Short Bow`, a bow copied from `Rusted Sword`, to the game data JSON `value`.
pub(super) fn add_short_bow(value: &mut Value) -> Result<(), &'static str> {
    let bases = value["bases"].as_array_mut().ok_or("missing bases")?;
    let mut bow = bases
        .iter()
        .find(|base| base["name"] == "Rusted Sword")
        .cloned()
        .ok_or("missing weapon base")?;
    bow["name"] = json!("Short Bow");
    bow["item_type"] = json!("Bow");
    bases.push(bow);
    Ok(())
}

/// Adds a bow attack copied from `TestStrike` with a mana cost and an attack speed bonus.
fn add_bow_attack(value: &mut Value, id: &str, extra_types: &[&str], cost: f64, speed: f64) {
    let Some(base) = value["skills"]
        .as_array()
        .and_then(|skills| skills.iter().find(|s| s["id"] == "TestStrike"))
        .cloned()
    else {
        return;
    };
    let mut skill = base;
    skill["id"] = json!(id);
    skill["name"] = json!(id);
    let mut types = vec!["Attack", "Projectile", "RangedAttack"];
    types.extend(extra_types);
    skill["skill_types"] = json!(types);
    skill["stat_sets"][0]["base_flags"] = json!(crate::skill_flags(&types));
    skill["levels"][0]["cost"] = json!({"Mana": cost});
    skill["levels"][0]["attack_speed_multiplier"] = json!(speed);
    let mut gem = json!({"additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed", "id": format!("Metadata/Items/Gems/{id}"), "name": id,
        "game_id": format!("Metadata/Items/Gems/{id}"),
        "granted_effect_id": id, "secondary_granted_effect_id": null, "tags": [],
        "req_str": 0, "req_dex": 0, "req_int": 0, "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": false});
    if let Some(gems) = value["gems"].as_array_mut() {
        gems.push(gem.take());
    }
    if let Some(skills) = value["skills"].as_array_mut() {
        skills.push(skill);
    }
}

/// A bow build: `ForgedShot` (cost 25) supported by Manaforged Arrows, a plain `SourceShot`
/// (cost 10), and two faster bow attacks that cannot trigger it: a totem and a triggered skill.
fn manaforged_output(main: &str, trigger_cooldown: f64) -> CalcResult {
    let mut value = serde_json::to_value(data()?)?;
    for (id, types, cost, speed) in [
        ("ForgedShot", &[][..], 25.0, 0.0),
        ("SourceShot", &[][..], 10.0, 0.0),
        ("TotemShot", &["SummonsTotem"][..], 10.0, 200.0),
        ("TriggeredShot", &[][..], 10.0, 200.0),
        ("InbuiltTriggeredShot", &["InbuiltTrigger"][..], 10.0, 200.0),
        ("UniqueTriggeredShot", &[][..], 10.0, 200.0),
    ] {
        add_bow_attack(&mut value, id, types, cost, speed);
    }
    add_short_bow(&mut value)?;
    let mut bundle: GameDataBundle = serde_json::from_value(value)?;
    set_skill_data(
        &mut bundle,
        "ForgedShot",
        "ManaForgedArrowsPercentThreshold",
        &json!(1.0),
    )?;
    set_skill_data(
        &mut bundle,
        "ForgedShot",
        "triggeredByManaforged",
        &json!(true),
    )?;
    set_skill_data(&mut bundle, "TriggeredShot", "triggered", &json!(true))?;
    set_skill_data(
        &mut bundle,
        "UniqueTriggeredShot",
        "triggeredByUnique",
        &json!(true),
    )?;
    add_trigger_support(
        &mut bundle,
        "SupportForgedTrigger",
        "Manaforged Arrows",
        trigger_cooldown,
        None,
    )?;
    let groups = [
        group("Weapon 1", &[main, "SupportForgedTrigger"]),
        group("", &["SourceShot"]),
        group("", &["TotemShot"]),
        group("", &["TriggeredShot"]),
        group("", &["InbuiltTriggeredShot"]),
        group("", &["UniqueTriggeredShot"]),
    ]
    .concat();
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Short Bow", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: &groups,
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], &bundle)
}

#[test]
fn manaforged_arrows_uses_the_fastest_plain_bow_attack_as_source() -> TestResult {
    let source_speed = manaforged_output("SourceShot", 0.0)?.stat("Speed");
    assert!(source_speed > 0.0);
    let out = manaforged_output("ForgedShot", 0.0)?;
    // Totem and triggered attacks are faster but cannot trigger it. The source spends 10 mana
    // per attack, so it needs ceil(25 / 10) = 3 attacks per trigger.
    let expected = source_speed / 3.0;
    assert!(
        (out.stat("EffectiveSourceRate") - expected).abs() < 1e-9,
        "{} != {expected}",
        out.stat("EffectiveSourceRate")
    );
    // The simulation fits one more trigger into its last interval.
    assert_close(out.stat("SkillTriggerRate"), expected * 1.001);
    Ok(())
}

#[test]
fn manaforged_arrows_trigger_rate_is_capped_by_the_support_cooldown() -> TestResult {
    let out = manaforged_output("ForgedShot", 10.0)?;
    let cap = 1.0 / ticks(10.0);
    assert!((out.stat("TriggerRateCap") - cap).abs() < 1e-9);
    assert!(out.stat("SkillTriggerRate") <= cap + 1e-9);
    assert!(out.stat("SkillTriggerRate") > 0.0);
    Ok(())
}

/// Relative error of the trigger simulation, which counts 1000 attempts.
const SIMULATION_ERROR: f64 = 2e-3;

fn assert_simulated(actual: f64, expected: f64) {
    let error = (actual / expected - 1.0).abs();
    assert!(error < SIMULATION_ERROR, "{actual} != {expected}");
}

/// `TestStrike` and a spell that `support` triggers. `data` is the `SkillData` of the spell.
pub(super) fn linked_spell_bundle(
    support: &str,
    data_keys: &[&str],
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let spell = SkillSpec::spell("LinkedSpell", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spell)?;
    for key in data_keys {
        set_skill_data(&mut bundle, "LinkedSpell", key, &json!(true))?;
    }
    add_trigger_support(&mut bundle, "SupportLinkedTrigger", support, 0.15, None)?;
    // The support does not trigger attacks.
    skill_mut(&mut bundle, "SupportLinkedTrigger")?.require_skill_types = vec!["Spell".to_owned()];
    Ok(bundle)
}

pub(super) fn with_sword(bundle: &GameDataBundle, groups: &[String]) -> CalcResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: &groups.concat(),
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], bundle)
}

#[test]
fn cast_on_critical_strike_triggers_at_the_crit_rate_of_the_attack() -> TestResult {
    let bundle = linked_spell_bundle(
        "Cast On Critical Strike",
        &["triggeredByCoc", "triggerOnCrit"],
    )?;
    let attack = with_sword(&bundle, &[group("", &["TestStrike"])])?;
    let links = ["LinkedSpell", "SupportLinkedTrigger", "TestStrike"];
    let out = with_sword(&bundle, &[group("", &links)])?;
    // `CalcTriggers.lua:902`
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("Cast On Critical Strike's Trigger: TestStrike")
    );
    assert_eq!(out.skill.info_message2, None);
    assert_close(out.stat("EffectiveSourceRate"), attack.stat("Speed"));
    // 0.15 seconds rounds up to 5 server ticks.
    assert_close(out.stat("TriggerRateCap"), 1.0 / ticks(0.15));
    let chance = attack.stat("HitChance") / 100.0 * attack.stat("CritChance") / 100.0;
    assert!(chance > 0.0 && chance < 0.1);
    assert_simulated(out.stat("SkillTriggerRate"), attack.stat("Speed") * chance);
    assert_close(out.stat("Speed"), out.stat("SkillTriggerRate"));
    assert_close(
        out.stat("TotalDPS"),
        out.stat("AverageDamage") * out.stat("Speed"),
    );
    Ok(())
}

#[test]
fn a_linked_trigger_needs_a_skill_in_the_same_group() -> TestResult {
    let bundle = linked_spell_bundle(
        "Cast On Critical Strike",
        &["triggeredByCoc", "triggerOnCrit"],
    )?;
    let links = group("", &["LinkedSpell", "SupportLinkedTrigger"]);
    let out = with_sword(&bundle, &[links, group("", &["TestStrike"])])?;
    // Without a source, the player casts the spell (`CalcTriggers.lua:436`).
    assert!(!out.stats.contains_key("SkillTriggerRate"));
    assert_close(out.stat("Speed"), 1.0);
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("No Cast On Critical Strike Triggering Skill Found")
    );
    assert_eq!(
        out.skill.info_message2.as_deref(),
        Some("DPS reported assuming Self-Cast")
    );
    Ok(())
}

#[test]
fn skills_that_share_a_trigger_take_turns() -> TestResult {
    let mut bundle = linked_spell_bundle("Cast on Melee Kill", &["triggeredByMeleeKill"])?;
    let second = SkillSpec::spell("SecondSpell", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &second)?;
    set_skill_data(
        &mut bundle,
        "SecondSpell",
        "triggeredByMeleeKill",
        &json!(true),
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let rate = |gems: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let groups = group("", gems);
        let spec = Spec {
            gear: &gear,
            groups: &groups,
            config: &[r#"<Input name="conditionKilledRecently" boolean="true"/>"#],
            ..Spec::default()
        };
        let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
        Ok(out.stat("SkillTriggerRate"))
    };
    let alone = rate(&["LinkedSpell", "SupportLinkedTrigger", "TestStrike"])?;
    let shared = rate(&[
        "LinkedSpell",
        "SupportLinkedTrigger",
        "SecondSpell",
        "TestStrike",
    ])?;
    assert!(alone > 0.0);
    assert_simulated(shared, alone / 2.0);
    Ok(())
}

#[test]
fn cast_while_channeling_triggers_at_its_interval() -> TestResult {
    let mut bundle = linked_spell_bundle("Cast while Channelling", &["triggeredWhileChannelling"])?;
    let mut channel = SkillSpec::spell("ChannelSpell", "spell_min_cold", [1.0, 1.0], "ColdMin");
    channel.types = &["Spell", "Damage", "Channel"];
    add_skill(&mut bundle, &channel)?;
    set_skill_data(&mut bundle, "ChannelSpell", "triggerTime", &json!(0.5))?;
    let support = SkillSpec::support(
        "SupportChannel",
        &["Channel"],
        "unused_stat",
        [0.0, 0.0],
        "Unused",
        "BASE",
    );
    add_skill(&mut bundle, &support)?;
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.name == "SupportChannel")
        .ok_or("missing gem")?;
    gem.secondary_granted_effect_id = Some("SupportLinkedTrigger".to_owned());
    skill_mut(&mut bundle, "SupportLinkedTrigger")?.exclude_skill_types =
        vec!["Channel".to_owned()];
    let links = ["LinkedSpell", "SupportChannel", "ChannelSpell"];
    let out = with_sword(&bundle, &[group("", &links)])?;
    assert_close(out.stat("ChannelTimeToTrigger"), 0.5);
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("Cast While Channeling's Trigger: ChannelSpell")
    );
    assert_close(out.stat("TriggerRateCap"), 2.0);
    assert_simulated(out.stat("SkillTriggerRate"), 2.0);
    Ok(())
}

#[test]
fn two_trigger_supports_disable_a_skill() -> TestResult {
    let mut bundle = linked_spell_bundle("Cast when Stunned", &[])?;
    let links = ["LinkedSpell", "SupportLinkedTrigger", "SupportOtherTrigger"];
    let groups = [group("", &links)];
    assert!(with_sword(&bundle, &groups)?.stat("CombinedDPS") > 0.0);
    add_trigger_support(
        &mut bundle,
        "SupportOtherTrigger",
        "Cast on Death",
        1.0,
        None,
    )?;
    let out = with_sword(&bundle, &groups)?;
    assert_close(out.stat("CombinedDPS"), 0.0);
    assert_eq!(
        out.skill.disable_reason.as_deref(),
        Some("This skill is supported by more than one trigger")
    );
    Ok(())
}

#[test]
fn a_skill_that_never_triggers_does_not_ignite() -> TestResult {
    let mut bundle = linked_spell_bundle("Intuitive Link", &[])?;
    let link = SkillSpec::spell("LinkSkill", "unused_stat", [0.0, 0.0], "Unused");
    add_skill(&mut bundle, &link)?;
    "Intuitive Link".clone_into(&mut skill_mut(&mut bundle, "LinkSkill")?.name);
    for level in &mut skill_mut(&mut bundle, "LinkedSpell")?.levels {
        level.cooldown = Some(3.0);
    }
    let groups = [
        group("", &["LinkedSpell", "SupportLinkedTrigger"]),
        group("", &["LinkSkill"]),
    ]
    .concat();
    let ignite = Node(2, "Ignite", "notable", &["Your Hits always Ignite"]);
    let nodes = [START_NODE, ignite];
    let evaluate = |rate: &str| {
        let input = format!(r#"<Input name="linkedSourceRate" number="{rate}"/>"#);
        let spec = Spec {
            groups: &groups,
            nodes: &[2],
            config: &[&input],
            ..Spec::default()
        };
        eval_bundle(&spec, &nodes, &bundle)
    };
    assert!(evaluate("1")?.stat("IgniteDPS") > 0.0);
    let never = evaluate("0")?;
    assert_close(never.stat("Speed"), 0.0);
    assert_close(never.stat("IgniteDPS"), 0.0);
    assert_close(never.stat("CombinedDPS"), 0.0);
    Ok(())
}

#[test]
fn a_skill_that_triggers_on_death_adds_one_poison_to_full_dps() -> TestResult {
    let keys = ["triggered", "triggeredOnDeath", "showAverage"];
    let bundle = linked_spell_bundle("Cast on Death", &keys)?;
    let links = ["LinkedSpell", "SupportLinkedTrigger"];
    let in_full_dps =
        |gems: &[&str]| group("", gems).replace("<Skill ", r#"<Skill includeInFullDPS="true" "#);
    let (spell, attack) = (in_full_dps(&links), in_full_dps(&["TestStrike"]));
    let stats: &[&str] = &["100% chance to Poison on Hit", "All Damage can Poison"];
    let nodes = [START_NODE, Node(2, "Poison", "notable", stats)];
    let evaluate = |groups: &str| {
        let spec = Spec {
            groups,
            nodes: &[2],
            ..Spec::default()
        };
        eval_bundle(&spec, &nodes, &bundle)
    };
    let alone = evaluate(&spell)?;
    assert_eq!(
        alone.skill.info_message.as_deref(),
        Some("LinkedSpell Triggered on Death")
    );
    let poison = alone.stat("PoisonDPS");
    assert!(poison > 1.0);
    assert!(alone.stat("PoisonStacks") < 0.01);
    assert_close(alone.stat("TotalPoisonDPS"), poison);
    assert!(alone.stat("FullDPS") > poison);
    assert_close(
        alone.stat("WithPoisonDPS"),
        alone.stat("AverageDamage") + alone.stat("PoisonDamage"),
    );
    let both = evaluate(&format!("{spell}{attack}"))?;
    let attack = evaluate(&attack)?;
    // Poisons of several skills add up.
    assert_close(
        both.stat("FullDPS"),
        attack.stat("FullDPS") + alone.stat("FullDPS"),
    );
    Ok(())
}

#[test]
fn maloneys_full_dps_uses_the_unique_title() -> TestResult {
    let mut value = serde_json::to_value(data()?)?;
    for id in ["IceShot", "SourceShot"] {
        add_bow_attack(&mut value, id, &[], 0.0, 0.0);
    }
    add_short_bow(&mut value)?;
    let quiver = crate::base_json("Ornate Quiver", "Quiver", &Value::Null, &Value::Null);
    let bases = value["bases"].as_array_mut().ok_or("missing bases")?;
    bases.push(quiver);
    let mut bundle: GameDataBundle = serde_json::from_value(value)?;
    let support = "SupportTriggerBowSkillOnBowAttack";
    add_trigger_support(&mut bundle, support, "Maloney's Mechanism", 1.0, Some(1))?;
    set_skill_data(&mut bundle, "IceShot", "triggeredByUnique", &json!(true))?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("SourceSpell", "min_fire", [10.0; 2], "FireMin"),
    )?;

    for (title, source) in [
        ("Maloney's Mechanism", "SourceShot"),
        ("Replica Maloney's Mechanism", "SourceSpell"),
    ] {
        let gear = [
            Gear {
                slot: "Weapon 1",
                text: item("Short Bow", &[]),
            },
            Gear {
                slot: "Weapon 2",
                text: format!("Rarity: UNIQUE\n{title}\nOrnate Quiver\nSockets: G-G"),
            },
        ];
        let triggered = group("Weapon 2", &["IceShot", support])
            .replace("<Skill ", r#"<Skill includeInFullDPS="true" "#);
        let groups = format!("{}{triggered}", group("", &[source]));
        let spec = Spec {
            gear: &gear,
            groups: &groups,
            ..Spec::default()
        };
        let output = eval_bundle(&spec, &[START_NODE], &bundle)?;
        let part = output
            .full_dps_parts
            .iter()
            .find(|part| part.name == "IceShot")
            .ok_or("Ice Shot missing from Full DPS")?;
        assert_eq!(part.trigger.as_deref(), Some(title));
    }
    Ok(())
}
