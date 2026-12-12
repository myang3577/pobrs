//! The modifiers of the buffs and the debuffs that the Calcs tab lists (`Calcs.lua:781-879`).

use serde_json::json;

use crate::common::{fire_spell, gem_slot, stat_mods_skill};

#[test]
fn a_debuff_reads_the_multipliers_of_the_player() -> Result<(), String> {
    // Predator's Mark: 3% increased damage taken for each minion in the presence of the player
    // (`act_str.lua`, `actor = "player"`). Upstream evaluates it on the enemy, whose `player`
    // actor is the player (`CalcSetup.lua:905`), and shows 24 with 8 minions.
    let tags = json!([
        { "type": "Multiplier", "var": "MinionPresenceCount", "actor": "player" },
        { "type": "GlobalEffect", "effectType": "Curse", "effectName": "Mark" }
    ]);
    let mark = stat_mods_skill(
        "MarkA",
        &["Spell", "AppliesCurse", "Mark"],
        ("mark_taken", 1.0),
        &json!([{ "name": "DamageTaken", "mod_type": "INC", "value": 3.0,
            "flags": 0, "keyword_flags": 0, "tags": tags }]),
    );
    let data = json!({ "skills": [fire_spell("Bolt", 1.0, 1.0), mark] });
    let groups = ["Bolt", "MarkA"].map(|id| gem_slot(id, true)).concat();
    let config = r#"<Input name="multiplierMinionsInPresence" number="8"/>
        <Input name="enemyIsBoss" string="None"/>"#;
    let [_, debuffs] = super::effect_rows(&data, &groups, config)?;
    assert_eq!(debuffs, ["DamageTaken Inc 24 Skill:MarkA"]);
    Ok(())
}
