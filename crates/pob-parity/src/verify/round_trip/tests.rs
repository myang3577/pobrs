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
    Ok(())
}
