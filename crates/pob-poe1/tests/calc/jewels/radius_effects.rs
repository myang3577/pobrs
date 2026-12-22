//! Radius jewel effect scaling, "grant nothing", unallocated bonuses, limits, and conversions.

use pob_data_gen::constants::Poe1Constants;
use pob_poe1::calc::calculate_build;

use crate::{TestResult, constants, data};

use super::radius_jewels::{Scenario, tree};

const MEEK: &str = "50% increased Effect of non-Keystone Passive Skills in Radius\n\
                    Notable Passive Skills in Radius grant nothing";

const UNNATURAL: &str = "Allocated Small Passive Skills in Radius grant nothing\n\
                         Grants all bonuses of Unallocated Small Passive Skills in Radius";

fn attributes(scenario: &Scenario<'_>) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let out = scenario.run()?;
    Ok((out.stat("Str"), out.stat("Dex")))
}

fn delta(with: &Scenario<'_>, nodes: &[u32]) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let without = Scenario {
        nodes,
        ..Scenario::default()
    };
    let (base_str, base_dex) = attributes(&without)?;
    let (str_with, dex_with) = attributes(with)?;
    Ok((str_with - base_str, dex_with - base_dex))
}

#[test]
fn might_of_the_meek_scales_small_passives_and_removes_notables() -> TestResult {
    let nodes = [1, 10, 11, 12, 13, 14, 15];
    let meek = Scenario {
        lines: MEEK,
        nodes: &nodes,
        ..Scenario::default()
    };
    // Nodes 11 (+10), 12 (+20) and 15 (+7 notable) are in the large radius. Small passives grow
    // to 15 and 30 Strength, and the notable grants nothing: 45 - 37.
    let (strength, dexterity) = delta(&meek, &nodes)?;
    assert_eq!((strength, dexterity), (8.0, 5.0));
    Ok(())
}

#[test]
fn effect_line_scales_notables_when_they_still_grant() -> TestResult {
    let nodes = [1, 10, 11, 12, 13, 14, 15];
    let scaled = Scenario {
        lines: "100% increased Effect of non-Keystone Passive Skills in Radius",
        nodes: &nodes,
        ..Scenario::default()
    };
    let (strength, dexterity) = delta(&scaled, &nodes)?;
    assert_eq!((strength, dexterity), (37.0, 10.0));
    Ok(())
}

#[test]
fn grant_nothing_removes_the_listed_node_kind() -> TestResult {
    let nodes = [1, 10, 11, 12, 13, 14, 15];
    let notables = Scenario {
        lines: "Notable Passive Skills in Radius grant nothing",
        nodes: &nodes,
        ..Scenario::default()
    };
    assert_eq!(delta(&notables, &nodes)?, (-7.0, 0.0));
    let small = Scenario {
        radius: "Small",
        lines: "Allocated Small Passive Skills in Radius grant nothing",
        nodes: &nodes,
        ..Scenario::default()
    };
    assert_eq!(delta(&small, &nodes)?, (-10.0, -10.0));
    Ok(())
}

#[test]
fn unnatural_instinct_grants_unallocated_small_passives() -> TestResult {
    let nodes = [1, 10, 11, 13];
    let jewel = Scenario {
        radius: "Small",
        lines: UNNATURAL,
        nodes: &nodes,
        ..Scenario::default()
    };
    // Nodes 11 and 13 grant nothing. Unallocated node 16 gives +4 Dexterity.
    assert_eq!(delta(&jewel, &nodes)?, (-10.0, -6.0));
    Ok(())
}

#[test]
fn unnatural_instinct_uses_the_tattoo_of_an_unallocated_node() -> TestResult {
    let nodes = [1, 10, 11, 13];
    let jewel = Scenario {
        radius: "Small",
        lines: UNNATURAL,
        nodes: &nodes,
        spec_xml: r#"<Overrides><Override nodeId="16" dn="Tattoo">+30 to Strength</Override></Overrides>"#,
        ..Scenario::default()
    };
    assert_eq!(delta(&jewel, &nodes)?, (20.0, -10.0));
    Ok(())
}

#[test]
fn limited_radius_jewel_applies_once() -> TestResult {
    let line = "Passive Skills in Radius also grant +2 to all Attributes";
    let nodes = [1, 10, 11, 12, 13, 14, 20];
    let one = Scenario {
        lines: line,
        header: "Limited to: 1",
        nodes: &nodes,
        ..Scenario::default()
    };
    let two = Scenario {
        copies: &[20],
        ..one_copy(line, &nodes)
    };
    let (single, _) = delta(&one, &nodes)?;
    assert_eq!(single, 6.0);
    assert_eq!(delta(&two, &nodes)?.0, 6.0);
    let unlimited = Scenario {
        header: "",
        ..one_copy(line, &nodes)
    };
    let unlimited = Scenario {
        copies: &[20],
        ..unlimited
    };
    assert_eq!(delta(&unlimited, &nodes)?.0, 12.0);
    let ignored = Scenario {
        copies: &[20],
        config: &[r#"<Input name="ignoreJewelLimits" boolean="true"/>"#],
        ..one_copy(line, &nodes)
    };
    assert_eq!(delta(&ignored, &nodes)?.0, 12.0);
    // The sidebar names the key of the jewel that is over its limit (`CalcSetup.lua:877-883`).
    assert_eq!(two.run()?.calc_warnings.jewel_limit, ["Test Jewel"]);
    assert_eq!(one.run()?.calc_warnings.jewel_limit, [] as [String; 0]);
    assert_eq!(ignored.run()?.calc_warnings.jewel_limit, [] as [String; 0]);
    Ok(())
}

fn one_copy<'a>(line: &'a str, nodes: &'a [u32]) -> Scenario<'a> {
    Scenario {
        lines: line,
        header: "Limited to: 1",
        nodes,
        ..Scenario::default()
    }
}

#[test]
fn increase_conversion_floors_the_scaled_value() -> TestResult {
    let nodes = [1, 10, 17];
    let line = "Increases and Reductions to Life in Radius are Transformed to apply to Mana at 50% of their value";
    let plain = Scenario {
        nodes: &nodes,
        ..Scenario::default()
    }
    .run()?;
    let converted = Scenario {
        lines: line,
        nodes: &nodes,
        ..Scenario::default()
    }
    .run()?;
    // The 15% increased maximum Life moves to Mana as floor(15 * 0.5) = 7%.
    let mana_ratio = converted.stat("Mana") / plain.stat("Mana");
    let life_ratio = converted.stat("Life") / plain.stat("Life");
    assert!((mana_ratio - 1.07).abs() < 0.01, "{mana_ratio}");
    assert!((life_ratio - 1.0 / 1.15).abs() < 0.01, "{life_ratio}");
    Ok(())
}

#[test]
fn unarmed_speed_jewel_grants_to_sockets() -> TestResult {
    let line =
        "Passive Skills in Radius also grant: 10% increased Unarmed Attack Speed with Melee Skills";
    let nodes = [1, 10, 19];
    // Only socket 19 is in range and allocated, so the grant needs `sockets: true`.
    let with = Scenario {
        lines: line,
        nodes: &nodes,
        skill: true,
        ..Scenario::default()
    }
    .run()?;
    let without = Scenario {
        nodes: &nodes,
        skill: true,
        ..Scenario::default()
    }
    .run()?;
    assert!((with.stat("Speed") / without.stat("Speed") - 1.1).abs() < 1e-6);
    Ok(())
}

#[test]
fn foulborn_resistance_line_grants_life_from_a_wrapped_line() -> TestResult {
    let nodes = [1, 10, 18];
    let plain = Scenario {
        nodes: &nodes,
        ..Scenario::default()
    }
    .run()?;
    let jewel = Scenario {
        lines: "Passives granting Fire Resistance or all Elemental Resistances in Radius\n\
                also grant increased Maximum Life at 50% of its value",
        nodes: &nodes,
        ..Scenario::default()
    }
    .run()?;
    // 20% Fire Resistance becomes 10% increased maximum Life and the resistance stays.
    let ratio = jewel.stat("Life") / plain.stat("Life");
    assert!((ratio - 1.1).abs() < 0.01, "{ratio}");
    assert_eq!(jewel.stat("FireResist"), plain.stat("FireResist"));
    Ok(())
}

#[test]
fn high_precision_base_mods_keep_two_places_when_a_jewel_scales_them() -> TestResult {
    let mut constants = constants()?;
    let cold = |lines, constants: &Poe1Constants| -> Result<f64, Box<dyn std::error::Error>> {
        let scenario = Scenario {
            radius: "Small",
            lines,
            nodes: &[1, 10, 24],
            ..Scenario::default()
        };
        let out = calculate_build(
            &scenario.doc()?,
            &tree()?,
            &data()?,
            constants,
            crate::parser(),
        )?;
        Ok(out.stat("ColdResist"))
    };
    let scaling = "50% increased Effect of non-Keystone Passive Skills in Radius";
    // The enemy resistance penalty of -60 and the node of +1 give -59. A scaled `ColdResist` BASE
    // of 1.5 (two places, `ModStore.lua:77`) gives -58.5, which the output rounds to -58.
    assert_eq!(cold("", &constants)?, -59.0);
    assert_eq!(cold(scaling, &constants)?, -58.0);
    // A modifier that is not in the table keeps a whole value.
    constants.high_precision_mods.clear();
    assert_eq!(cold(scaling, &constants)?, -59.0);
    Ok(())
}

const FORBIDDEN_PAIR: &str = "Allocates Ngamahu, Flame's Advance if you have the matching modifier on Forbidden Flesh\n\
                              Allocates Ngamahu, Flame's Advance if you have the matching modifier on Forbidden Flame";

fn ngamahu_delta(header: &str, nodes: &[u32]) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let base = [1, 10, 11, 12, 13, 14];
    let with = Scenario {
        lines: FORBIDDEN_PAIR,
        header,
        nodes,
        ..Scenario::default()
    };
    delta(&with, &base)
}

#[test]
fn ngamahu_grants_strength_to_nodes_in_range_of_non_unique_jewels() -> TestResult {
    // Nodes 11, 12 and 13 are inside the large radius and each grants +4 Strength. Node 14 is
    // outside it.
    let (strength, dexterity) = ngamahu_delta("Requires Class Marauder", &[1, 10, 11, 12, 13, 14])?;
    assert_eq!((strength, dexterity), (12.0, 0.0));
    Ok(())
}

#[test]
fn forbidden_pair_of_another_class_does_not_grant_ngamahu() -> TestResult {
    let (strength, dexterity) = ngamahu_delta("Requires Class Witch", &[1, 10, 11, 12, 13, 14])?;
    assert_eq!((strength, dexterity), (0.0, 0.0));
    // Without a class requirement the condition never matches either (`CalcSetup.lua:1450`).
    let (strength, _) = ngamahu_delta("", &[1, 10, 11, 12, 13, 14])?;
    assert_eq!(strength, 0.0);
    Ok(())
}

#[test]
fn ngamahu_allocated_on_the_tree_grants_strength_without_forbidden_jewels() -> TestResult {
    let nodes = [1, 10, 11, 12, 13, 14, 25];
    let with = Scenario {
        // Any non-unique jewel works. The node itself grants the radius function.
        lines: "+5 to maximum Life",
        nodes: &nodes,
        ..Scenario::default()
    };
    let (strength, dexterity) = delta(&with, &nodes)?;
    assert_eq!((strength, dexterity), (12.0, 0.0));
    Ok(())
}

#[test]
fn jewels_in_cluster_expansion_sockets_have_no_radius() -> TestResult {
    // Socket 19 is a basic socket, so it adds a second set of +4 Strength grants. Socket 6910 is
    // an expansion socket inside a cluster jewel and adds none.
    let nodes = [1, 10, 11, 12, 13, 14, 19, 25, 6910];
    let strength = |copies: &[u32]| -> Result<f64, Box<dyn std::error::Error>> {
        let scenario = Scenario {
            lines: "+5 to maximum Life",
            copies,
            nodes: &nodes,
            ..Scenario::default()
        };
        Ok(attributes(&scenario)?.0)
    };
    let single = strength(&[])?;
    assert_eq!(strength(&[19])? - single, 12.0);
    assert_eq!(strength(&[6910])?, single);
    Ok(())
}
