//! Effects of the modifiers of the player on minions, and of those of minions on the player.

use serde_json::{Value, json};

use super::fixtures::{SUMMON_GROUP, World, ZERO_ENEMY_MITIGATION, group};
use crate::calc::fixtures::{START_NODE, assert_close, rusted_sword};
use crate::{Gear, Node, Spec, TestResult, base_json, item};

#[test]
fn increases_of_minion_damage_can_apply_to_the_player() -> TestResult {
    let world = World::new()?;
    let nodes = [
        START_NODE,
        Node(
            2,
            "Minions",
            "notable",
            &["Minions deal 40% increased Damage"],
        ),
        Node(
            3,
            "Shared",
            "notable",
            &["Increases and Reductions to Minion Damage also affect you"],
        ),
        Node(4, "Own", "notable", &["40% increased Damage"]),
    ];
    let dps = |allocated: &[u32]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: allocated,
            gear: &rusted_sword(),
            skill: true,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        };
        let out = world.run_edited(&spec, &nodes, |_| {})?;
        Ok(out.stat("AverageDamage"))
    };
    let plain = dps(&[])?;
    assert_close(dps(&[2])?, plain);
    assert_close(dps(&[2, 3])?, dps(&[4])?);
    Ok(())
}

#[test]
fn the_auras_of_the_guardian_reach_the_other_minions() -> TestResult {
    let mut world = World::new()?;
    world.minion("AnimatedArmour", json!({}));
    world.skill(
        "AnimateGuardian",
        json!({"skill_types": ["Spell", "Minion", "CreatesMinion"],
            "minion_list": ["AnimatedArmour"], "minion_uses": ["Body Armour"],
            "minion_item_source": "item_set"}),
    );
    let gear = [Gear {
        slot: "Body Armour",
        text: item(
            "Plate Vest",
            &["You and Nearby Allies have +25 to Maximum Life"],
        ),
    }];
    let guardian = group("AnimateGuardian", "skillMinionItemSet=\"1\"", "");
    let life = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &gear,
            groups,
            ..Spec::default()
        };
        // Only the Guardian uses the item set with the body armor.
        let out = world.run_edited(&spec, &[START_NODE], |doc| {
            let mut empty = doc.item_sets.clone();
            for set in &mut empty {
                set.id = 2;
                set.slots.clear();
            }
            doc.item_sets.extend(empty);
            doc.active_item_set = 2;
        })?;
        Ok(out.stat("Minion.Life"))
    };
    // The test minion has 200 life.
    assert_close(life(SUMMON_GROUP)?, 200.0);
    assert_close(life(&format!("{SUMMON_GROUP}{guardian}"))?, 225.0);
    // The Guardian gets its own aura once.
    assert_close(life(&guardian)?, 225.0);
    Ok(())
}

#[test]
fn the_effect_of_a_jewel_scales_its_minion_modifiers() -> TestResult {
    let world = World::new()?;
    let adorned = "Rarity: UNIQUE\nThe Adorned\nCrimson Jewel\n\
        100% increased Effect of Jewel Socket Passive Skills containing Corrupted Magic Jewels";
    let magic = "Rarity: MAGIC\nCrimson Jewel\nImplicits: 0\n\
        Minions deal 20% increased Damage\nCorrupted";
    let gear = [("Jewel 20", adorned), ("Jewel 21", magic)].map(|(slot, text)| Gear {
        slot,
        text: text.to_owned(),
    });
    let nodes = [
        START_NODE,
        Node(20, "S1", "jewel_socket", &[]),
        Node(21, "S2", "jewel_socket", &[]),
    ];
    let spec = Spec {
        nodes: &[20, 21],
        gear: &gear,
        groups: SUMMON_GROUP,
        config: &ZERO_ENEMY_MITIGATION,
        tree_xml: r#"<Sockets><Socket nodeId="20" itemId="1"/><Socket nodeId="21" itemId="2"/></Sockets>"#,
        ..Spec::default()
    };
    let out = world.run_edited(&spec, &nodes, |_| {})?;
    assert_close(out.stat("Minion.TotalDPS"), 142.1);
    Ok(())
}

#[test]
fn friendly_minions_share_the_players_consecrated_ground() -> TestResult {
    let world = World::new()?;
    let dry = world.run(SUMMON_GROUP)?;
    assert_close(dry.stat("Minion.LifeRegen"), 0.0);
    assert_close(dry.stat("Minion.CurseEffectOnSelf"), 100.0);

    let spec = Spec {
        groups: SUMMON_GROUP,
        config: &[r#"<Input name="conditionOnConsecratedGround" boolean="true"/>"#],
        ..Spec::default()
    };
    let ground = world.run_edited(&spec, &[START_NODE], |_| {})?;
    assert_close(
        ground.stat("Minion.LifeRegen"),
        ground.stat("Minion.Life") * 0.05,
    );
    assert_close(ground.stat("Minion.CurseEffectOnSelf"), 50.0);
    Ok(())
}

#[test]
fn flasks_that_do_not_apply_to_the_player_can_apply_to_minions() -> TestResult {
    let world = World::new()?;
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Granite Flask", &[]),
    }];
    let lines = &[
        "Flasks do not apply to you",
        "Your Minions use your Flasks when summoned",
    ];
    let spec = Spec {
        gear: &gear,
        nodes: &[2],
        groups: SUMMON_GROUP,
        ..Spec::default()
    };
    let nodes = [START_NODE, Node(2, "Belt", "normal", lines)];
    let out = world.run_edited(&spec, &nodes, |_| {})?;
    assert_close(out.stat("Armour"), 0.0);
    assert_close(out.stat("Minion.Armour"), 1600.0);
    Ok(())
}

#[test]
fn hallowing_flame_adds_damage_to_the_hits_of_minions() -> TestResult {
    let world = World::new()?;
    let nodes = [
        START_NODE,
        Node(
            2,
            "Lines",
            "normal",
            &["Attacks with this weapon inflict Hallowing Flame on Hit"],
        ),
    ];
    let config = [
        ZERO_ENEMY_MITIGATION.as_slice(),
        &[
            r#"<Input name="conditionEnemyHallowingFlame" boolean="true"/>"#,
            r#"<Input name="multiplierEnemyHallowingFlame" number="1"/>"#,
        ],
    ]
    .concat();
    let dps = |allocated: &[u32]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: allocated,
            groups: SUMMON_GROUP,
            config: &config,
            ..Spec::default()
        };
        let out = world.run_edited(&spec, &nodes, |_| {})?;
        Ok(out.stat("Minion.TotalDPS"))
    };
    // Physical hits gain 25% of their damage as fire damage.
    assert_close(dps(&[2])?, dps(&[])? * 1.25);
    Ok(())
}

#[test]
fn a_minion_has_the_life_flask_stats_of_the_player() -> TestResult {
    // Upstream reads `env.itemModDB` for every actor (`CalcOffence.lua:569-570`): a Raised Zombie
    // of a player with a life flask of 3600 recovery and 45 charges has the same values.
    let mut world = World::new()?;
    let mut flask = base_json("Life Flask", "Flask", &Value::Null, &Value::Null);
    flask["flask"] = json!({"life": 1000, "mana": 0, "duration": 5, "charges_used": 20,
                            "charges_max": 40, "buff": []});
    world.base(flask);
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Life Flask", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: SUMMON_GROUP,
        config: &ZERO_ENEMY_MITIGATION,
        ..Spec::default()
    };
    let out = world.run_edited(&spec, &[START_NODE], |_| {})?;
    for (stat, value) in [("LifeFlaskRecovery", 1000.0), ("LifeFlaskCharges", 40.0)] {
        assert_eq!(out.stat(stat), value, "{stat}");
        assert_eq!(out.stat(&format!("Minion.{stat}")), value, "{stat}");
    }
    Ok(())
}

#[test]
fn a_minion_attack_reads_the_keystones_of_the_player() -> TestResult {
    // Upstream has one `env.keystonesAdded` for every actor (`CalcOffence.lua:2029`): the attack
    // of a Chaos Golem of a player with Precise Technique has `PreciseTechnique`.
    let world = World::new()?;
    let nodes = [
        START_NODE,
        Node(
            63_620,
            "Renamed Keystone",
            "keystone",
            &["40% more Attack Damage if Accuracy Rating is higher than Maximum Life"],
        ),
        Node(
            999,
            "Precise Technique",
            "keystone",
            &["40% more Attack Damage if Accuracy Rating is higher than Maximum Life"],
        ),
    ];
    let flag = |allocated: &[u32]| -> Result<Option<bool>, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: allocated,
            groups: SUMMON_GROUP,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        };
        let out = world.run_edited(&spec, &nodes, |_| {})?;
        Ok(out.flags.get("Minion.PreciseTechnique").copied())
    };
    assert_eq!(flag(&[])?, None);
    // Matching keys by passive node ID (63620), not display name.
    assert_eq!(flag(&[999])?, None);
    assert_eq!(flag(&[63_620])?, Some(true));
    Ok(())
}
