//! Tests for the gem level numbers table on real `PoE` 1 and `PoE` 2 data, plus rare varying
//! level fields.

use pob_build::GemPick;
use pob_core::Game;
use pob_fixtures::complete_game_data;
use serde_json::json;

use super::{Database, TestResult, newest, section};
use crate::database::{ColumnGroup, DatabaseCategory, EntryCard, EntryId, LevelTable, SectionBody};
use crate::tests::{test_data_internal, test_state};

fn gem_tables(
    database: &Database,
    name: &str,
) -> Result<Vec<LevelTable>, Box<dyn std::error::Error>> {
    let details = database.details(DatabaseCategory::Gems, name)?;
    match section(&details, "Levels") {
        Some(SectionBody::GemLevels(tables)) => Ok(tables.clone()),
        _ => Ok(Vec::new()),
    }
}

fn cell<'a>(table: &'a LevelTable, level: &str, column: &str) -> Option<&'a str> {
    let col = table.columns.iter().position(|name| name == column)?;
    let row = table
        .rows
        .iter()
        .find(|row| row.first().map(String::as_str) == Some(level))?;
    row.get(col).map(String::as_str)
}

fn tooltip_lines(
    database: &Database,
    name: &str,
    level: u32,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let details = database.details(DatabaseCategory::Gems, name)?;
    let EntryCard::Gem(card) = details.card else {
        return Err(format!("{name} has no gem card").into());
    };
    let pick = GemPick {
        name: &card.name,
        gem_id: Some(&card.gem_id),
        skill_id: Some(&card.skill_id),
    };
    let tooltip = database
        .session
        .database_gem_preview(database.game, &pick, level, 0)?
        .tooltip;
    Ok(tooltip
        .lines
        .into_iter()
        .map(|line| {
            line.spans
                .into_iter()
                .map(|span| span.text)
                .collect::<String>()
        })
        .collect())
}

#[test]
fn poe1_gem_levels_match_tooltips_and_omit_constants() -> TestResult {
    let db = Database::open(Game::Poe1)?;
    check_poe1_active_gems(&db)?;
    check_poe1_auras_vaal_and_supports(&db)?;
    Ok(())
}

fn check_poe1_active_gems(db: &Database) -> TestResult {
    // Fireball: interpolation type 3 damage and radius match the tooltip; constant crit omitted.
    let [fb] = gem_tables(db, "Fireball")?
        .try_into()
        .map_err(|_| "Fireball tables")?;
    assert_eq!(
        fb.columns,
        [
            "Level",
            "Required level",
            "Cost",
            "Added damage",
            "Deals # Fire Damage",
            "Base radius is # metres",
        ]
    );
    assert_eq!(cell(&fb, "1", "Deals # Fire Damage"), Some("9\u{2013}14"));
    assert_eq!(
        cell(&fb, "20", "Deals # Fire Damage"),
        Some("1,883\u{2013}2,825")
    );
    assert_eq!(cell(&fb, "1", "Base radius is # metres"), Some("1"));
    assert_eq!(cell(&fb, "20", "Base radius is # metres"), Some("1.8"));
    let fb_l1 = tooltip_lines(db, "Fireball", 1)?;
    let fb_l20 = tooltip_lines(db, "Fireball", 20)?;
    assert!(fb_l1.iter().any(|line| line == "Deals 9 to 14 Fire Damage"));
    assert!(
        fb_l20
            .iter()
            .any(|line| line == "Deals 1,883 to 2,825 Fire Damage")
    );

    // Arc: lightning damage and chains.
    let [arc] = gem_tables(db, "Arc")?
        .try_into()
        .map_err(|_| "Arc tables")?;
    assert_eq!(
        cell(&arc, "1", "Deals # Lightning Damage"),
        Some("6\u{2013}32")
    );
    assert_eq!(
        cell(&arc, "20", "Deals # Lightning Damage"),
        Some("198\u{2013}1,122")
    );
    assert_eq!(cell(&arc, "1", "Chains +# Times"), Some("+4"));
    assert_eq!(cell(&arc, "20", "Chains +# Times"), Some("+7"));

    // Cleave: base/added damage and radius bonus (absent at level 1); constant speed omitted.
    let [cleave] = gem_tables(db, "Cleave")?
        .try_into()
        .map_err(|_| "Cleave tables")?;
    assert!(!cleave.columns.iter().any(|c| c == "Attack speed"));
    assert_eq!(cell(&cleave, "1", "Base damage"), Some("179.4%"));
    assert_eq!(cell(&cleave, "20", "Base damage"), Some("511.2%"));
    assert_eq!(cell(&cleave, "1", "+# metres to radius"), Some(""));
    assert_eq!(cell(&cleave, "20", "+# metres to radius"), Some("+1"));

    // Summon Raging Spirit: only required level and cost vary in described stats.
    let [srs] = gem_tables(db, "Summon Raging Spirit")?
        .try_into()
        .map_err(|_| "SRS tables")?;
    assert_eq!(srs.columns, ["Level", "Required level", "Cost"]);
    Ok(())
}

fn check_poe1_auras_vaal_and_supports(db: &Database) -> TestResult {
    // Anger: added attack and spell fire damage; constant 50% Mana reservation omitted.
    let [anger] = gem_tables(db, "Anger")?
        .try_into()
        .map_err(|_| "Anger tables")?;
    assert!(!anger.columns.iter().any(|c| c == "Reservation"));
    let atk = "You and nearby allies deal # additional Fire Damage with Attacks";
    let spell = "You and nearby allies deal # additional Fire Damage with Spells";
    assert_eq!(cell(&anger, "1", atk), Some("16\u{2013}23"));
    assert_eq!(cell(&anger, "20", atk), Some("109\u{2013}155"));
    assert_eq!(cell(&anger, "20", spell), Some("109\u{2013}155"));

    // Clarity: varying flat Mana reservation.
    let [clarity] = gem_tables(db, "Clarity")?
        .try_into()
        .map_err(|_| "Clarity tables")?;
    assert_eq!(cell(&clarity, "1", "Reservation"), Some("34 Mana"));
    assert_eq!(cell(&clarity, "20", "Reservation"), Some("279 Mana"));

    // Frostblink: varying cooldown and split multi-line cooldown recovery columns.
    let [fb_blink] = gem_tables(db, "Frostblink")?
        .try_into()
        .map_err(|_| "Frostblink tables")?;
    assert_eq!(cell(&fb_blink, "1", "Cooldown"), Some("3 s"));
    assert_eq!(cell(&fb_blink, "20", "Cooldown"), Some("2.6 s"));
    assert!(
        fb_blink
            .columns
            .iter()
            .any(|c| c.contains("Normal or Magic"))
    );
    assert!(
        fb_blink
            .columns
            .iter()
            .any(|c| c.contains("Rare or Unique"))
    );

    // Vaal Fireball: two sub-tables for Vaal Fireball and Fireball.
    let vaal = gem_tables(db, "Vaal Fireball")?;
    assert_eq!(vaal.len(), 2);
    assert_eq!(vaal[0].title.as_deref(), Some("Vaal Fireball"));
    assert_eq!(vaal[1].title.as_deref(), Some("Fireball"));
    assert_eq!(
        cell(&vaal[0], "20", "Deals # Fire Damage"),
        Some("1,276\u{2013}1,913")
    );
    assert_eq!(
        cell(&vaal[1], "20", "Deals # Fire Damage"),
        Some("1,883\u{2013}2,825")
    );

    // Support gems: Added Fire Damage, Arcane Surge, Enlighten, Multiple Projectiles.
    let [added] = gem_tables(db, "Added Fire Damage")?
        .try_into()
        .map_err(|_| "Added Fire tables")?;
    assert_eq!(
        cell(
            &added,
            "20",
            "Supported Skills gain #% of Physical Damage as Extra Fire Damage"
        ),
        Some("39%")
    );
    let [enlighten] = gem_tables(db, "Enlighten")?
        .try_into()
        .map_err(|_| "Enlighten tables")?;
    assert_eq!(cell(&enlighten, "1", "Cost multiplier"), Some("100%"));
    assert_eq!(cell(&enlighten, "10", "Cost multiplier"), Some("64%"));
    let [mp] = gem_tables(db, "Multiple Projectiles")?
        .try_into()
        .map_err(|_| "Multiple Projectiles tables")?;
    let col = "Supported Skills deal #% more Projectile Damage";
    assert_eq!(cell(&mp, "1", col), Some("-15%"));
    assert_eq!(cell(&mp, "40", col), Some("+4%"));
    Ok(())
}

#[test]
fn poe2_gem_levels_match_tooltips_and_group_stat_sets() -> TestResult {
    let db = Database::open(Game::Poe2)?;
    check_poe2_spark_and_lightning_arrow(&db)?;
    check_poe2_grenades_minions_and_supports(&db)?;
    Ok(())
}

fn check_poe2_spark_and_lightning_arrow(db: &Database) -> TestResult {
    // Spark: Base and Cold-Infused stat sets under their labels, matching the tooltip.
    let [spark] = gem_tables(db, "Spark")?
        .try_into()
        .map_err(|_| "Spark tables")?;
    assert_eq!(
        spark.groups,
        [
            ColumnGroup {
                label: None,
                columns: 3,
            },
            ColumnGroup {
                label: Some("Base".to_owned()),
                columns: 2,
            },
            ColumnGroup {
                label: Some("Cold-Infused".to_owned()),
                columns: 3,
            },
        ]
    );
    assert_eq!(
        spark.rows[0],
        [
            "1",
            "",
            "5 Mana",
            "1\u{2013}10",
            "4",
            "7\u{2013}11",
            "1\u{2013}10",
            "12"
        ]
    );
    assert_eq!(
        spark.rows[19],
        [
            "20",
            "90",
            "56 Mana",
            "11\u{2013}216",
            "9",
            "207\u{2013}310",
            "13\u{2013}245",
            "16"
        ]
    );
    let sp_l20 = tooltip_lines(db, "Spark", 20)?;
    assert!(
        sp_l20
            .iter()
            .any(|line| line == "Deals 11 to 216 Lightning Damage")
    );
    assert!(
        sp_l20
            .iter()
            .any(|line| line == "Deals 207 to 310 Cold Damage")
    );
    assert!(
        sp_l20
            .iter()
            .any(|line| line == "Deals 13 to 245 Lightning Damage")
    );

    // Lightning Arrow: Base damage shared + Projectile stat set.
    let [la] = gem_tables(db, "Lightning Arrow")?
        .try_into()
        .map_err(|_| "LA tables")?;
    assert_eq!(cell(&la, "1", "Base damage"), Some("80%"));
    assert_eq!(cell(&la, "20", "Base damage"), Some("250%"));
    assert_eq!(
        la.groups.last().and_then(|g| g.label.as_deref()),
        Some("Projectile")
    );
    Ok(())
}

fn check_poe2_grenades_minions_and_supports(db: &Database) -> TestResult {
    // Gas Grenade: stored uses + 3 stat sets (Primary Grenade, Gas Cloud, Explosion).
    let [gas] = gem_tables(db, "Gas Grenade")?
        .try_into()
        .map_err(|_| "Gas Grenade tables")?;
    assert_eq!(cell(&gas, "1", "Stored uses"), Some("3"));
    assert_eq!(cell(&gas, "20", "Stored uses"), Some("6"));
    let labels: Vec<Option<&str>> = gas.groups.iter().map(|g| g.label.as_deref()).collect();
    assert_eq!(
        labels,
        [
            None,
            Some("Primary Grenade"),
            Some("Gas Cloud"),
            Some("Explosion")
        ]
    );
    assert_eq!(
        cell(
            &gas,
            "20",
            "Gains #% more Radius per second, up to a maximum of #%"
        ),
        Some("35% / 140%")
    );
    // Level 13 omits base_multiplier (default 100%) in game data; table fills in 100%.
    assert_eq!(cell(&gas, "13", "Base damage"), Some("100%"));

    // Companion / minion gems: Tame Beast, Wolf Pack, Skeletal Sniper (Spirit reservation).
    let [tame] = gem_tables(db, "Tame Beast")?
        .try_into()
        .map_err(|_| "Tame Beast tables")?;
    assert_eq!(cell(&tame, "1", "Wisp duration is # seconds"), Some("8"));
    assert_eq!(
        cell(&tame, "20", "Wisp duration is # seconds"),
        Some("11.8")
    );
    let [wolf] = gem_tables(db, "Wolf Pack")?
        .try_into()
        .map_err(|_| "Wolf Pack tables")?;
    assert_eq!(cell(&wolf, "1", "Summons # Wolves"), Some("3"));
    assert_eq!(cell(&wolf, "20", "Summons # Wolves"), Some("6"));
    let [sniper] = gem_tables(db, "Skeletal Sniper")?
        .try_into()
        .map_err(|_| "Skeletal Sniper tables")?;
    assert_eq!(cell(&sniper, "1", "Reservation"), Some("90 Spirit"));
    assert_eq!(cell(&sniper, "20", "Reservation"), Some("30 Spirit"));

    // PoE 2 support gem with 1 level has no Levels section.
    assert_eq!(gem_tables(db, "Brutality I")?, [] as [LevelTable; 0]);
    Ok(())
}

#[test]
fn varying_optional_level_fields_appear_as_columns() -> TestResult {
    let session = test_state();
    let bundle = serde_json::from_value(complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "costs": [{"resource": "Soul", "text": "{0} Souls Per Use", "divisor": 1.0}],
        "skills": [{
            "id": "TestSkill",
            "name": "Test Skill",
            "is_support": false,
            "color": "red",
            "skill_types": ["Attack"],
            "levels": [
                {
                    "level": 1,
                    "level_requirement": 1,
                    "cost": {"Soul": 20.0},
                    "reservation": {"reservationMultiplier": 10.0},
                    "attack_speed_multiplier": -20.0,
                    "attack_time": 1000.0,
                    "additional_attack_time": 0.2,
                    "vaal_stored_uses": 1,
                    "soul_prevention_duration": 4.0,
                    "stat_interpolation": []
                },
                {
                    "level": 2,
                    "level_requirement": 5,
                    "cost": {"Soul": 25.0},
                    "reservation": {"reservationMultiplier": 20.0},
                    "attack_speed_multiplier": -10.0,
                    "attack_time": 800.0,
                    "additional_attack_time": 0.1,
                    "vaal_stored_uses": 2,
                    "soul_prevention_duration": 6.0,
                    "stat_interpolation": []
                }
            ],
            "stat_sets": [{
                "label": "Test Skill",
                "stat_description_scope": "skill",
                "base_flags": [],
                "stat_keys": [],
                "constant_stats": [],
                "levels": [{"level": 1, "values": [], "stat_interpolation": []}, {"level": 2, "values": [], "stat_interpolation": []}],
                "stat_map": {}
            }]
        }],
        "gems": [{
            "id": "Gems/TestSkill",
            "name": "Test Skill",
            "game_id": "Gems/TestSkill",
            "granted_effect_id": "TestSkill",
            "additional_granted_effect_ids": [],
            "tags": ["attack"],
            "tag_string": "Attack",
            "req_str": 100,
            "req_dex": 0,
            "req_int": 0,
            "natural_max_level": 2,
            "is_support": false
        }]
    })))?;
    let mut data = test_data_internal(Game::Poe2)?;
    data.data = bundle;
    session.lock()?.load_game_data(data);
    let details = session
        .database_details(
            Game::Poe2,
            &EntryId {
                category: DatabaseCategory::Gems,
                key: "Gems/TestSkill".to_owned(),
            },
            &newest(),
        )?
        .ok_or("no details")?;
    let Some(SectionBody::GemLevels(tables)) = section(&details, "Levels") else {
        return Err("no Levels section".into());
    };
    let [table] = tables.as_slice() else {
        return Err("expected one table".into());
    };
    assert_eq!(cell(table, "1", "Reservation multiplier"), Some("110%"));
    assert_eq!(cell(table, "2", "Reservation multiplier"), Some("120%"));
    assert_eq!(cell(table, "1", "Attack speed"), Some("80% of base"));
    assert_eq!(cell(table, "2", "Attack speed"), Some("90% of base"));
    assert_eq!(cell(table, "1", "Attack time"), Some("1 s"));
    assert_eq!(cell(table, "2", "Attack time"), Some("0.8 s"));
    assert_eq!(cell(table, "1", "Additional attack time"), Some("+0.2 s"));
    assert_eq!(cell(table, "2", "Additional attack time"), Some("+0.1 s"));
    assert_eq!(cell(table, "1", "Vaal stored uses"), Some("1 (20 Souls)"));
    assert_eq!(cell(table, "2", "Vaal stored uses"), Some("2 (50 Souls)"));
    assert_eq!(cell(table, "1", "Soul gain prevention"), Some("4 s"));
    assert_eq!(cell(table, "2", "Soul gain prevention"), Some("6 s"));
    Ok(())
}
