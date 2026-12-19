//! The affix pool of each item type (the `affixes` of upstream `ItemClass`) and the fossil source.

use pob_core::Game;
use serde_json::{Value, json};

use super::affix::load_affix_data;
use super::sources::{affix, base};
use super::{TestResult, craft_build};
use crate::{AffixQuery, AffixSource, BuildState};

fn weighted(tag: &str) -> Value {
    json!({"weight_keys": [tag, "default"], "weight_vals": [1000, 0]})
}

fn bases() -> Value {
    json!([
        base(
            "Prismatic Tincture",
            "Tincture",
            None,
            &["tincture", "default"]
        ),
        base(
            "Battering Uulgraft",
            "Graft",
            None,
            &["graft", "graft_uulnetol", "default"]
        ),
        base(
            "Ursine Charm",
            "Jewel",
            Some("Charm"),
            &["animal_charm", "str_animal_charm", "default"]
        ),
        base("Crimson Jewel", "Jewel", None, &["jewel", "default"]),
        base(
            "Large Cluster Jewel",
            "Jewel",
            Some("Cluster"),
            &["jewel", "default"]
        ),
        base("Iron Gauntlets", "Gloves", None, &["gloves", "default"]),
    ])
}

fn affixes() -> Value {
    json!([
        affix(
            "Everywhere",
            "explicit",
            "prefix",
            "+10 to maximum Life",
            &json!({})
        ),
        affix(
            "TinctureEffect1",
            "tincture",
            "prefix",
            "(11-13)% increased effect",
            &weighted("tincture")
        ),
        affix(
            "GraftPhysical1",
            "graft",
            "prefix",
            "Adds 1 to (3-5) Physical Damage",
            &weighted("graft_uulnetol")
        ),
        affix(
            "CharmArmour1",
            "charm",
            "suffix",
            "2% of Armour applies to Fire, Cold and Lightning Damage taken from Hits",
            &weighted("str_animal_charm")
        ),
        affix(
            "JewelDelve",
            "fossil",
            "suffix",
            "1% increased Damage per 15 Strength",
            &weighted("jewel")
        ),
        affix(
            "GlovesDelve",
            "fossil",
            "prefix",
            "+1 to Level of Socketed Gems",
            &weighted("gloves")
        ),
    ])
}

fn state(text: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(Game::Poe1, text)?;
    load_affix_data(&mut state, Game::Poe1, bases(), affixes())?;
    Ok(state)
}

fn pool_of(
    base: &str,
    source: Option<AffixSource>,
) -> Result<(Vec<AffixSource>, Vec<String>), Box<dyn std::error::Error>> {
    let state = state(&format!("Rarity: RARE\nDoom\n{base}\nImplicits: 0"))?;
    let pool = state.available_item_affixes(
        1,
        &AffixQuery {
            source,
            ..AffixQuery::default()
        },
    )?;
    let ids = pool
        .groups
        .iter()
        .flat_map(|group| &group.tiers)
        .map(|tier| tier.id.clone())
        .collect();
    Ok((pool.sources, ids))
}

#[test]
fn tinctures_grafts_and_charm_jewels_roll_their_own_pools() -> TestResult {
    use AffixSource::{Charm, Graft, Tincture};
    assert_eq!(
        pool_of("Prismatic Tincture", None)?,
        (vec![Tincture], vec!["TinctureEffect1".to_owned()])
    );
    assert_eq!(
        pool_of("Battering Uulgraft", None)?,
        (vec![Graft], vec!["GraftPhysical1".to_owned()])
    );
    assert_eq!(
        pool_of("Ursine Charm", None)?,
        (vec![Charm], vec!["CharmArmour1".to_owned()])
    );
    Ok(())
}

#[test]
fn fossils_add_the_delve_modifiers_of_jewels_and_gear_but_not_of_cluster_jewels() -> TestResult {
    use AffixSource::{Explicit, Fossil};
    let (sources, ids) = pool_of("Crimson Jewel", Some(Fossil))?;
    assert_eq!(
        (sources, ids),
        (vec![Fossil], vec!["JewelDelve".to_owned()])
    );
    let (sources, ids) = pool_of("Iron Gauntlets", Some(Fossil))?;
    assert_eq!(
        (sources, ids),
        (vec![Explicit, Fossil], vec!["GlovesDelve".to_owned()])
    );
    let (sources, _) = pool_of("Large Cluster Jewel", Some(Fossil))?;
    assert!(!sources.contains(&Fossil));
    Ok(())
}

#[test]
fn prosperos_coins_roll_coin_pool_and_stay_magic() -> TestResult {
    let mut state = craft_build(Game::Poe2, "Rarity: NORMAL\nProspero's Coin\nImplicits: 0")?;
    let coin_bases = json!([{
        "name": "Prospero's Coin",
        "base_id": "Metadata/Items/AssassinCoins/AssassinCoin1",
        "item_type": "Prospero's Coin",
        "sub_type": null,
        "socket_limit": null,
        "tags": ["default"],
        "implicit": null,
        "implicit_mod_types": [],
        "req_level": 0,
        "req_str": 0,
        "req_dex": 0,
        "req_int": 0,
        "hidden": false,
        "granted_skills_have_no_reservation": false,
        "weapon": null,
        "armour": null,
        "flask": null,
        "charm": null,
        "tincture": null
    }]);
    let coin_affixes = json!([
        affix(
            "CoinLife1",
            "prosperos_coin",
            "prefix",
            "(3-5)% increased maximum Life",
            &weighted("default")
        ),
        affix(
            "CoinRes1",
            "prosperos_coin",
            "suffix",
            "+(10-12)% to all Elemental Resistances",
            &weighted("default")
        ),
        affix(
            "ExplicitLife1",
            "explicit",
            "prefix",
            "+10 to maximum Life",
            &weighted("default")
        ),
    ]);
    load_affix_data(&mut state, Game::Poe2, coin_bases, coin_affixes)?;
    let pool = state.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.sources, [AffixSource::ProsperosCoin]);
    assert!(
        pool.groups
            .iter()
            .all(|g| g.source == AffixSource::ProsperosCoin)
    );
    state.apply_item_affix(
        1,
        &crate::ApplyAffixRequest {
            affix_id: "CoinLife1".to_owned(),
            tag: None,
        },
    )?;
    let text = &state.active_build().ok_or("no build")?.items[0].text;
    assert!(text.contains("Rarity: MAGIC"), "expected MAGIC: {text}");
    Ok(())
}
