//! Supports of the other groups in the slot of an item-granted skill, and the totem limit.

use serde_json::Value;

use crate::{Spec, TestResult, data, run_with_constants};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_groups, spell_group};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn group(attrs: &str, name: &str) -> String {
    format!(
        "<Skill enabled=\"true\" {attrs}><Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"1\" \
         quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>"
    )
}

fn armour(groups: &str) -> Res<f64> {
    let spec = Spec {
        groups,
        ..Spec::default()
    };
    Ok(run_with_constants(&spec, &[START_NODE])?.stat("Armour"))
}

#[test]
fn item_granted_skill_takes_supports_of_other_groups_in_its_slot() -> TestResult {
    let slot = "slot=\"Weapon 1\"";
    let granted = group(
        &format!("{slot} source=\"Item:1:Test Staff\""),
        "Determination",
    );
    let support = group(slot, "TestAuraSupport");
    assert_eq!(armour(&granted)?, 100.0);
    assert_eq!(armour(&format!("{granted}{support}"))?, 150.0);
    // A support in another slot does not link.
    let other = group("slot=\"Helmet\"", "TestAuraSupport");
    assert_eq!(armour(&format!("{granted}{other}"))?, 100.0);
    // A skill gem group, not granted by an item, only uses its own supports.
    let own = group(slot, "Determination");
    assert_eq!(armour(&format!("{own}{support}"))?, 100.0);
    Ok(())
}

#[test]
fn totem_skill_outputs_the_totem_limit_of_the_main_skill() -> TestResult {
    let mut bundle = data()?;
    let totem = SkillSpec {
        id: "TestTotem",
        is_support: false,
        types: &["Spell", "SummonsTotem"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "test_totem_limit",
        vals: [2.0, 2.0],
        mod_name: "ActiveTotemLimit",
        mod_type: "BASE",
        mod_val: Value::Null,
        kw_flags: 0,
        tags: serde_json::json!([]),
    };
    add_skill(&mut bundle, &totem)?;
    let out = eval_groups(&spell_group("TestTotem", 1), &bundle, true)?;
    assert_eq!(out.stat("ActiveTotemLimit"), 3.0);
    assert_eq!(out.stat("TotemsSummoned"), 3.0);
    Ok(())
}
