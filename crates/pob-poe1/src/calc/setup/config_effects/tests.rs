//! Tests for config inputs that set calculation flags.

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore};

use super::super::test_env::empty_inputs;

/// Whether `flag` is set on the player after setup of a build with config `inputs`.
fn player_flag(inputs: &str, flag: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let mut empty = empty_inputs()?;
    empty.doc = BuildDocument::parse(&format!(
        "<PathOfBuilding><Build className=\"Marauder\"/><Tree><Spec nodes=\"1\"/></Tree>\
         <Config>{inputs}</Config></PathOfBuilding>"
    ))?;
    let env = empty.env()?;
    Ok(env.db.flag(&[flag], &EvalConfig::default()))
}

#[test]
fn pride_effect_max_selects_the_maximum_pride_aura_effect() -> Result<(), Box<dyn std::error::Error>>
{
    let max = r#"<Input name="prideEffect" string="MAX"/>"#;
    let min = r#"<Input name="prideEffect" string="MIN"/>"#;
    assert!(player_flag(max, "Condition:PrideMaxEffect")?);
    assert!(!player_flag(max, "Condition:PrideMinEffect")?);
    for inputs in ["", min] {
        assert!(!player_flag(inputs, "Condition:PrideMaxEffect")?);
        assert!(player_flag(inputs, "Condition:PrideMinEffect")?);
    }
    Ok(())
}
