//! Augment limits across weapon sets.

use serde_json::json;

use crate::common::{eval_build_with_data, skill_def};
use crate::items::augments::charms_and_runes::plain_base;

const SKILLS: &str = r#"
<Skill enabled="true" set1="true" set2="false">
    <Gem nameSpec="Comet" skillId="CometPlayer" level="20" enabled="true"/>
</Skill>
"#;

fn augment_warnings(helmet_rune: &str, first_weapon_rune: &str) -> Result<Vec<String>, String> {
    let comet = skill_def("CometPlayer", Some(1.0), &["Spell"], &["spell"], &json!([]));
    let mut sigil = skill_def(
        "SigilOfPowerPlayer",
        Some(1.0),
        &["Spell"],
        &["spell"],
        &json!([]),
    );
    sigil["name"] = json!("Sigil of Power");
    let slots = ["helmet", "staff"].map(|slot| {
        json!({"slot": slot, "kind": "Rune", "lines": [], "bonded": [],
            "can_socket_in_unique_items": true, "can_socket_in_jewellery": true,
            "can_socket_in_chakra_slots": true, "req_level": 15, "limit": 1, "limit_id": null})
    });
    let data = json!({
        "bases": [plain_base("Kamasan Tiara", "Helmet", &[]),
                  plain_base("Permafrost Staff", "Staff", &[]),
                  plain_base("Chiming Staff", "Staff", &[])],
        "skills": [comet, sigil],
        "gems": [{"id": "G/SigilOfPowerPlayer", "name": "Sigil of Power",
            "granted_effect_id": "SigilOfPowerPlayer", "is_support": false,
            "natural_max_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0,
            "additional_granted_effect_ids": [], "secondary_granted_effect_id": null,
            "tags": []}],
        "runes": [{"name": "Rune of Reach", "base_id": "", "slots": slots}]
    });
    let items = format!(
        r#"<Items activeItemSet="1">
<Item id="1">Rarity: RARE
Onslaught Visage
Kamasan Tiara
Sockets: S{helmet_rune}</Item>
<Item id="2">Rarity: RARE
First Staff
Permafrost Staff
Sockets: S{first_weapon_rune}</Item>
<Item id="3">Rarity: RARE
Blood Mast
Chiming Staff
Sockets: S
Rune: Rune of Reach
Implicits: 1
Grants Skill: Level 19 Sigil of Power</Item>
<ItemSet id="1" useSecondWeaponSet="false">
<Slot name="Helmet" itemId="1"/>
<Slot name="Weapon 1" itemId="2"/>
<Slot name="Weapon 1 Swap" itemId="3"/>
</ItemSet></Items>"#
    );
    Ok(eval_build_with_data(&data, &items, SKILLS, "")?
        .calc_warnings
        .augment_limit)
}

#[test]
fn augments_on_the_swap_staff_warn_with_the_first_set_selected() -> Result<(), String> {
    // Reduced from pobbin_1oMAVH1Zttgz: Sigil of Power uses the swap staff while Comet is selected.
    let reach = "\nRune: Rune of Reach";
    assert_eq!(augment_warnings(reach, "")?, ["Rune of Reach"]);
    assert_eq!(augment_warnings(reach, reach)?, ["Rune of Reach"]);
    assert_eq!(augment_warnings("", reach)?, [] as [String; 0]);
    Ok(())
}
