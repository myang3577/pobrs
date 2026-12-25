//! Bases built from exported `BaseItemDef` values, and `ModRange` ids across base buff lines.

use std::collections::BTreeMap;

use pob_core::build_xml::{ModRange, RawItem, Unmodeled};
use pob_data_gen::game_data::{ArmorStats, BaseItemDef, FlaskStats};
use pob_poe1::item::{ItemBase, ItemBases, ParsedItem};

fn def(name: &str, item_type: &str) -> BaseItemDef {
    BaseItemDef {
        name: name.to_owned(),
        base_id: None,
        item_type: item_type.to_owned(),
        sub_type: None,
        socket_limit: Some(6),
        jewel_socket_limit: None,
        tags: Vec::new(),
        influence_tags: BTreeMap::new(),
        implicit: None,
        implicit_mod_types: Vec::new(),
        spirit: None,
        charm_limit: None,
        quality: None,
        req_level: 0,
        req_str: 0,
        req_dex: 0,
        req_int: 0,
        hidden: false,
        granted_skills_have_no_reservation: false,
        weapon: None,
        armor: None,
        flask: None,
        charm: None,
        tincture: None,
        flavour_text: Vec::new(),
    }
}

fn options(defs: &[BaseItemDef]) -> ItemBases {
    let mut bases = ItemBases::new();
    for base in defs {
        bases.insert(ItemBase::from_base_def(base));
    }
    bases
}

fn plate_vest() -> BaseItemDef {
    BaseItemDef {
        req_str: 12,
        armor: Some(ArmorStats {
            armor_min: 19.0,
            armor_max: 27.0,
            evasion_min: 0.0,
            evasion_max: 0.0,
            energy_shield_min: 0.0,
            energy_shield_max: 0.0,
            ward_min: 0.0,
            ward_max: 0.0,
            block_chance: 0.0,
            movement_penalty: 3.0,
        }),
        ..def("Plate Vest", "Body Armour")
    }
}

#[test]
fn base_def_converts_requirements_and_stats() {
    let base = ItemBase::from_base_def(&plate_vest());
    assert_eq!((base.req_str, base.socket_limit), (12, Some(6)));
    assert!(base.has_quality);
    assert_eq!(base.armor.map(|a| a.armor_max), Some(27.0));
    assert!(!ItemBase::from_base_def(&def("Cobalt Jewel", "Jewel")).has_quality);
}

#[test]
fn magic_item_matches_base_from_def() {
    let item = crate::parse_raw_with(
        "Rarity: Magic\nSturdy Plate Vest of the Whale\n--------\nItem Level: 50\n--------\n\
         +30 to maximum Life\n",
        &options(&[plate_vest()]),
    );
    assert_eq!(item.base_name.as_deref(), Some("Plate Vest"));
    assert_eq!(item.name_prefix, "Sturdy ");
    assert_eq!(item.name_suffix, " of the Whale");
    assert_eq!(item.str_req, 12);
}

#[test]
fn rare_item_matches_base_from_def() {
    let item = crate::parse_raw_with(
        "Rarity: Rare\nDoom Shell\nPlate Vest\n--------\nItem Level: 50\n--------\n\
         +30 to maximum Life\n",
        &options(&[plate_vest()]),
    );
    assert_eq!(item.base_name.as_deref(), Some("Plate Vest"));
    assert_eq!(item.str_req, 12);
    assert_eq!(item.explicit_mods.len(), 1);
}

fn flask_item(ranges: Vec<ModRange>) -> ParsedItem {
    let flask = BaseItemDef {
        flask: Some(FlaskStats {
            life: 60.0,
            mana: 0.0,
            duration: 6.0,
            charges_used: 10.0,
            charges_max: 25.0,
            buff: vec!["Grants Immunity to Bleeding".to_owned()],
        }),
        ..def("Divine Life Flask", "Flask")
    };
    let raw = RawItem {
        id: 1,
        variant: None,
        variant_alt: None,
        variant_alt2: None,
        variant_alt3: None,
        variant_alt4: None,
        variant_alt5: None,
        text: "Rarity: Rare\nName\nDivine Life Flask\nImplicits: 0\n\
               Grants Immunity to Bleeding\n+20 to Strength\n+30 to maximum Life"
            .to_owned(),
        mod_ranges: ranges,
        unmodeled: Unmodeled::default(),
    };
    crate::parse_from_raw_item(&raw, &options(&[flask]))
}

#[test]
fn flask_buff_lines_come_from_the_base() {
    let item = flask_item(Vec::new());
    assert_eq!(item.buff_mods.len(), 1);
    assert_eq!(item.explicit_mods.len(), 2);
}

#[test]
fn mod_range_ids_count_buff_lines_first() {
    let item = flask_item(vec![
        ModRange { id: 2, range: 0.25 },
        ModRange { id: 3, range: 0.75 },
    ]);
    assert_eq!(item.explicit_mods[0].tags.range, Some(0.25));
    assert_eq!(item.explicit_mods[1].tags.range, Some(0.75));
}

#[test]
fn variant_selects_the_base() {
    let text = "Rarity: UNIQUE\nPrecursor's Emblem\nPrismatic Ring\n{variant:1}Topaz Ring\n\
                {variant:2}Prismatic Ring\nVariant: Topaz Ring\nVariant: Prismatic Ring";
    let options = options(&[def("Topaz Ring", "Ring"), def("Prismatic Ring", "Ring")]);
    let base = |text: &str| crate::parse_raw_with(text, &options).base_name;
    assert_eq!(base(text).as_deref(), Some("Prismatic Ring"));
    let selected = format!("{text}\nSelected Variant: 1");
    assert_eq!(base(&selected).as_deref(), Some("Topaz Ring"));
}
