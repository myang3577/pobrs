//! Conditions of the weapon type table (upstream `data.weaponTypeInfo`).

use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Gear, Node, Spec, TestResult, item, run};

#[test]
fn a_fishing_rod_is_a_two_handed_fishing_weapon() -> TestResult {
    let lines = &[
        "+100 to maximum Life while holding a Fishing Rod",
        "+1000 to maximum Life while wielding a Two Handed Weapon",
    ];
    let nodes = [START_NODE, Node(2, "Rod", "notable", lines)];
    let life = |gear: &[Gear]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear,
            nodes: &[2],
            ..Spec::default()
        };
        Ok(run(&spec, &nodes)?.stat("Life"))
    };
    let rod = Gear {
        slot: "Weapon 1",
        text: item("Test Rod", &[]),
    };
    let sword = Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &[]),
    };
    let unarmed = life(&[])?;
    assert_close(life(&[sword])?, unarmed);
    assert_close(life(&[rod])? - unarmed, 1100.0);
    Ok(())
}
