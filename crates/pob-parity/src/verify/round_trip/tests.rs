use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use super::differences;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const NONE: [&str; 0] = [];

/// The differences between builds with these sections.
fn diff(loaded: &str, saved: &str) -> Result<Vec<String>, String> {
    let build = |sections: &str| format!("<PathOfBuilding>{sections}</PathOfBuilding>");
    differences(Game::Poe1, None, &build(loaded), &build(saved))
}

#[test]
fn reports_lost_changed_and_added_data() -> TestResult {
    let loaded = r#"<Skills a="1"><SkillSet id="2"><Skill/><Skill><Gem nameSpec="Arc" level="20"/></Skill></SkillSet></Skills>"#;
    for (saved, expected) in [
        (
            loaded.replace(" a=\"1\"", ""),
            "Skills[1]@a is Some(\"1\"), saved None",
        ),
        (
            loaded.replace("20", "19"),
            "Skills[1]/SkillSet[1]/Skill[2]/Gem[1]@level is Some(\"20\"), saved Some(\"19\")",
        ),
        (
            loaded.replace("<Gem ", "<Gem count=\"2\" "),
            "Skills[1]/SkillSet[1]/Skill[2]/Gem[1]@count is None, saved Some(\"2\")",
        ),
        (
            loaded.replace("<Skill/>", ""),
            "Skills[1]/SkillSet[1]/Skill has 2 elements, saved 1",
        ),
        (
            format!("{loaded}<Notes>x</Notes>"),
            "Notes has 0 elements, saved 1",
        ),
        (String::new(), "Skills has 1 elements, saved 0"),
    ] {
        assert_eq!(
            diff(loaded, &saved)?.first().map(String::as_str),
            Some(expected)
        );
    }
    assert_eq!(
        diff("<Notes>a</Notes>", "<Notes>b</Notes>")?,
        ["Notes[1] text is \"a\", saved \"b\""]
    );
    Ok(())
}

#[test]
fn order_of_elements_with_the_same_name_is_data() -> TestResult {
    let skills =
        |gems: &str| format!("<Skills><SkillSet><Skill>{gems}</Skill></SkillSet></Skills>");
    let loaded = skills(r#"<Gem nameSpec="A"/><Gem nameSpec="B"/>"#);
    let saved = skills(r#"<Gem nameSpec="B"/><Gem nameSpec="A"/>"#);
    assert_eq!(diff(&loaded, &saved)?.len(), 2);

    let sockets = |list: &str| format!("<Tree><Spec><Sockets>{list}</Sockets></Spec></Tree>");
    let loaded = sockets(r#"<Socket nodeId="9"/><Socket nodeId="10"/>"#);
    let saved = sockets(r#"<Socket nodeId="10"/><Socket nodeId="9"/>"#);
    assert_eq!(diff(&loaded, &saved)?, NONE);
    Ok(())
}

#[test]
fn accepts_defaults_only_where_the_model_has_them() -> TestResult {
    let gem = |attributes: &str| {
        format!("<Skills><SkillSet><Skill><Gem {attributes}/></Skill></SkillSet></Skills>")
    };
    let defaults = r#"enabled="true" enableGlobal1="true" enableGlobal2="false" count="1""#;
    assert_eq!(
        diff(&gem(r#"skillPart="nil" quality="""#), &gem(defaults))?,
        NONE
    );
    assert_eq!(
        diff("", r#"<Tree activeSpec="1"/><Config activeConfigSet="1"/>"#)?,
        NONE
    );
    // Upstream reads the Calcs choice `nil` as 1, and any other choice is data.
    let group = |choice: &str| {
        format!(r#"<Skills><SkillSet><Skill mainActiveSkillCalcs="{choice}"/></SkillSet></Skills>"#)
    };
    assert_eq!(diff(&group("nil"), &group("1"))?, NONE);
    assert_eq!(diff(&group("2"), &group("1"))?.len(), 1);
    for (loaded, saved) in [
        (r#"enabled="false""#, ""),
        (r#"enabled="nil""#, ""),
        (r#"count="0""#, ""),
        (r#"unknown="""#, ""),
        (r#"unknown="nil""#, r#"unknown="1""#),
    ] {
        assert_eq!(diff(&gem(loaded), &gem(saved))?.len(), 1, "{loaded}");
    }
    // An unknown empty element is data. An empty `<Party>` has only the defaults of the model.
    assert_eq!(diff("<Future/>", "")?.len(), 1);
    assert_eq!(diff("<Party/>", "")?, NONE);
    Ok(())
}

#[test]
fn an_attribute_override_without_choices_is_no_data() -> TestResult {
    let spec = |overrides: &str| format!("<Tree><Spec>{overrides}</Spec></Tree>");
    let attribute = |nodes: &str| {
        spec(&format!(
            r#"<Overrides><AttributeOverride strNodes="{nodes}" dexNodes="" intNodes=""/></Overrides>"#
        ))
    };
    assert_eq!(diff(&attribute(""), &spec(""))?, NONE);
    assert_eq!(diff(&spec(""), &attribute(""))?, NONE);
    assert_eq!(diff(&attribute("5"), &spec(""))?.len(), 1);
    Ok(())
}

#[test]
fn ignores_calculated_results_and_the_order_of_url_nodes() -> TestResult {
    assert_eq!(
        diff(
            r#"<Build><PlayerStat stat="Life" value="1"/><Buffs buffList="x"/></Build>"#,
            r#"<Build><PlayerStat stat="Life" value="2"/></Build>"#
        )?,
        NONE
    );
    assert_eq!(
        diff("<Build><Spectre id=\"a\"/></Build>", "<Build/>")?.len(),
        1
    );

    let spec = |url: &str| format!("<Tree><Spec>{url}</Spec></Tree>");
    // Nodes 1 and 2, in both orders, and node 1 only.
    let (a, b) = ("AAAABgEAAgABAAIAAA==", "AAAABgEAAgACAAEAAA==");
    let url = |code: &str| spec(&format!("<URL>https://x/{code}</URL>"));
    assert_eq!(diff(&url(a), &url(b))?, NONE);
    assert_eq!(diff(&url(a), &url("AAAABgEAAQABAAA="))?.len(), 1);
    assert_eq!(diff(&spec(""), &url(a))?, NONE);
    assert_eq!(diff(&url(a), &spec(""))?.len(), 1);
    Ok(())
}

#[test]
fn a_save_writes_the_default_gem_options() -> TestResult {
    let saved = r#"<Skills defaultGemLevel="normalMaximum" defaultGemQuality="0" sortGemsByDPS="true"
        sortGemsByDPSField="CombinedDPS" showSupportGemTypes="ALL" showLegacyGems="false"/>"#;
    assert_eq!(diff("<Skills/>", saved)?, NONE);
    let quality = r#"<Skills defaultGemQuality="20"/>"#;
    assert_eq!(diff(quality, "<Skills/>")?.len(), 1);
    Ok(())
}

/// pobrs always shows stat differences, so a save writes them shown for a build that hid them.
#[test]
fn a_save_shows_hidden_stat_differences() -> TestResult {
    let hidden = r#"<Items showStatDifferences="false"/><TreeView showStatDifferences="false"/>"#;
    let shown = r#"<Items showStatDifferences="true"/><TreeView showStatDifferences="true"/>"#;
    assert_eq!(diff(hidden, shown)?, NONE);
    Ok(())
}

#[test]
fn accepts_renamed_pre_1_0_poe2_item_bases() -> TestResult {
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": [{
            "id": "Metadata/Items/Armours/Helmets/FourHelmetDex5",
            "name": "Plumed Cap",
            "item_type": "Helmet",
            "tags": ["helmet"],
            "implicit_lines": [],
            "implicit_mod_types": [],
            "req_level": 65,
            "req_str": 0,
            "req_dex": 0,
            "req_int": 0,
            "hidden": false,
            "granted_skills_have_no_reservation": false
        }],
        "renamed_bases": { "Armoured Cap": "Plumed Cap" },
        "gems": [],
        "skills": [],
    })))?;
    let build = |base: &str, mod_line: &str| {
        format!(
            "<PathOfBuilding2><Items><Item id=\"1\">\nRarity: UNIQUE\nAlpha's Howl\n{base}\n\
             Implicits: 0\n{mod_line}\n</Item></Items></PathOfBuilding2>"
        )
    };
    let loaded = build("Armoured Cap", "+100 to Spirit");
    let renamed = build("Plumed Cap", "+100 to Spirit");
    let changed = build("Plumed Cap", "+90 to Spirit");
    assert_eq!(
        differences(Game::Poe2, Some(&data), &loaded, &renamed)?,
        NONE
    );
    assert_eq!(
        differences(Game::Poe2, Some(&data), &loaded, &changed)?.len(),
        1
    );
    // A save that keeps the old name or reverts a 1.0 base back to the old name is a difference.
    assert_eq!(
        differences(Game::Poe2, Some(&data), &loaded, &loaded)?.len(),
        1
    );
    assert_eq!(
        differences(Game::Poe2, Some(&data), &renamed, &loaded)?.len(),
        1
    );
    Ok(())
}

/// The differences between `PoE` 2 builds with these sections.
fn diff_poe2(loaded: &str, saved: &str) -> Result<Vec<String>, String> {
    let build = |sections: &str| format!("<PathOfBuilding2>{sections}</PathOfBuilding2>");
    differences(Game::Poe2, None, &build(loaded), &build(saved))
}

#[test]
fn normalizes_poe2_weapon_set_and_legacy_use_second_weapon_set() -> TestResult {
    let items = |attrs: &str, set_attrs: &str| {
        format!(r#"<Items activeItemSet="1" {attrs}><ItemSet id="1" {set_attrs}/></Items>"#)
    };
    // Default set 1 matches absent, legacy `useSecondWeaponSet="false"`, and `weaponSet="1"`.
    assert_eq!(
        diff_poe2(
            &items(
                r#"useSecondWeaponSet="false""#,
                r#"useSecondWeaponSet="false""#
            ),
            &items(r#"weaponSet="1""#, r#"weaponSet="1""#),
        )?,
        NONE
    );
    assert_eq!(
        diff_poe2(
            &items("", ""),
            &items(r#"weaponSet="1""#, r#"weaponSet="1""#)
        )?,
        NONE
    );
    // Legacy `useSecondWeaponSet="true"` canonicalizes to `weaponSet="2"`.
    assert_eq!(
        diff_poe2(
            &items(
                r#"useSecondWeaponSet="true""#,
                r#"useSecondWeaponSet="true""#
            ),
            &items(r#"weaponSet="2""#, r#"weaponSet="2""#),
        )?,
        NONE
    );
    // Explicit `weaponSet` takes precedence over legacy `useSecondWeaponSet`.
    assert_eq!(
        diff_poe2(
            &items(
                r#"weaponSet="3" useSecondWeaponSet="false""#,
                r#"weaponSet="3""#
            ),
            &items(r#"weaponSet="3""#, r#"weaponSet="3""#),
        )?,
        NONE
    );
    // Different weapon sets still report a difference.
    assert_eq!(
        diff_poe2(
            &items(
                r#"useSecondWeaponSet="true""#,
                r#"useSecondWeaponSet="true""#
            ),
            &items(r#"weaponSet="1""#, r#"weaponSet="1""#),
        )?
        .len(),
        2
    );
    assert_eq!(
        diff_poe2(
            &items(r#"weaponSet="3""#, r#"weaponSet="3""#),
            &items(r#"weaponSet="2""#, r#"weaponSet="2""#),
        )?
        .len(),
        2
    );
    // PoE 1 does not normalize `weaponSet`.
    assert_eq!(
        diff(
            &items(
                r#"useSecondWeaponSet="false""#,
                r#"useSecondWeaponSet="false""#
            ),
            &items(r#"weaponSet="1""#, r#"weaponSet="1""#),
        )?
        .len(),
        2
    );
    Ok(())
}

#[test]
fn normalizes_poe2_skill_set3_with_pre_set3_default() -> TestResult {
    let skill =
        |attrs: &str| format!("<Skills><SkillSet id=\"1\"><Skill {attrs}/></SkillSet></Skills>");
    // Both sets enabled: absent `set3` defaults to `true`.
    assert_eq!(
        diff_poe2(&skill(""), &skill(r#"set1="true" set2="true" set3="true""#))?,
        NONE
    );
    // Single-set pre-set-3 skill: absent `set3` defaults to `set1 && set2` (`false`).
    assert_eq!(
        diff_poe2(
            &skill(r#"set1="true" set2="false""#),
            &skill(r#"set1="true" set2="false" set3="false""#),
        )?,
        NONE
    );
    assert_eq!(
        diff_poe2(
            &skill(r#"set1="false" set2="true""#),
            &skill(r#"set1="false" set2="true" set3="false""#),
        )?,
        NONE
    );
    // Explicit `set3` values that disagree are reported.
    assert_eq!(
        diff_poe2(
            &skill(r#"set1="true" set2="false""#),
            &skill(r#"set1="true" set2="false" set3="true""#),
        )?
        .len(),
        1
    );
    assert_eq!(
        diff_poe2(
            &skill(r#"set1="true" set2="true" set3="false""#),
            &skill(r#"set1="true" set2="true" set3="true""#),
        )?
        .len(),
        1
    );
    // Set 3 only round-trips cleanly.
    assert_eq!(
        diff_poe2(
            &skill(r#"set1="false" set2="false" set3="true""#),
            &skill(r#"set1="false" set2="false" set3="true""#),
        )?,
        NONE
    );
    // PoE 1 does not normalize `set3`.
    assert_eq!(diff(&skill(""), &skill(r#"set3="true""#))?.len(), 1);
    Ok(())
}
