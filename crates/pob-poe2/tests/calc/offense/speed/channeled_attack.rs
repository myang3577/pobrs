use crate::common::builders::{num, weapon_base};
use crate::common::{eval_build, gem_slot, skill_def};
use serde_json::json;

#[test]
fn flame_breath_speed_and_dps_scale_through_the_channel_cooldown() -> Result<(), String> {
    let id = "WyvernFlameBreathPlayer";
    let mut skill = skill_def(
        id,
        None,
        &["Attack", "Cooldown"],
        &["attack", "hit"],
        &json!([]),
    );
    skill["levels"][0]["cooldown"] = json!(3.0);
    skill["stat_sets"][0]["base_mods"] = json!([{
        "name": "CooldownDoesNotLimitSkillSpeed", "mod_type": "FLAG", "value": true,
        "flags": 0, "keyword_flags": 0, "tags": []
    }]);
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nRoaring Talisman</Item>\
        <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    let bases = json!([weapon_base(
        "Roaring Talisman",
        "Talisman",
        20.0,
        5.0,
        1.5,
        None
    )]);
    let skills = json!([skill]);
    let group = gem_slot(id, false);
    let plain = eval_build(&skills, &bases, items, &group, "")?;
    let faster = eval_build(
        &skills,
        &bases,
        items,
        &group,
        r#"<Input name="customMods" string="100% increased attack speed"/>"#,
    )?;
    assert!(num(&plain, "Speed")? > 1.0);
    assert!(num(&plain, "TotalDPS")? > 0.0);
    assert!(num(&faster, "Speed")? > num(&plain, "Speed")? * 1.9);
    assert!(num(&faster, "TotalDPS")? > num(&plain, "TotalDPS")? * 1.9);
    Ok(())
}
