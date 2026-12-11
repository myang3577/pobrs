//! Gems that share a gem id with the transfigured version of the gem.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::TestResult;
use crate::calc::fixtures::{START_NODE, eval_bundle, make_spell_skill};
use crate::{Spec, aura_gem, data};

#[test]
fn a_transfigured_vaal_gem_grants_the_transfigured_base_skill() -> TestResult {
    let mut value = serde_json::to_value(data()?)?;
    for (id, fire) in [("VaalSpell", 1.0), ("Spell", 2.0), ("SpellAltX", 3.0)] {
        let mut skill = make_spell_skill(id, "Fire");
        skill["stat_sets"][0]["levels"][0]["values"] = json!([fire, fire]);
        value["skills"].as_array_mut().ok_or("skills")?.push(skill);
    }
    for (id, base) in [("VaalGem", "Spell"), ("VaalGemAltX", "SpellAltX")] {
        let mut gem = aura_gem(id, false);
        gem["id"] = json!(id);
        gem["granted_effect_id"] = json!("VaalSpell");
        gem["secondary_granted_effect_id"] = json!(base);
        value["gems"].as_array_mut().ok_or("gems")?.push(gem);
    }
    let bundle: GameDataBundle = serde_json::from_value(value)?;
    let fire = |variant: &str| {
        let groups = format!(
            r#"<Skill enabled="true" mainActiveSkill="2" slot=""><Gem gemId="VaalGem" variantId="{variant}" skillId="VaalSpell" nameSpec="Vaal" level="1" quality="0" enabled="true" count="1"/></Skill>"#
        );
        let spec = Spec {
            groups: &groups,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        };
        eval_bundle(&spec, &[START_NODE], &bundle).map(|out| out.stat("FireHitAverage"))
    };
    assert_eq!(fire("VaalSpell")?, 2.0);
    assert_eq!(fire("VaalSpellAltX")?, 3.0);
    Ok(())
}
