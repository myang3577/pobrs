//! A build that is loaded, edited, and saved keeps the XML data that the model does not read.

use std::collections::BTreeSet;

use pob_app::{AppState, SetKind, SkillGroupUpdate};
use pob_core::build_xml::{BuildDocument, SkillWeaponSets};
use pob_core::tree_url::decode_tree_url;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// An element with an unknown attribute and an unknown child that name the element.
fn element(name: &str, attributes: &str, content: &str) -> String {
    format!(
        "<{name} {attributes} future=\"{name}\"><Future of=\"{name}\"><Deep>a &lt; b</Deep></Future>\
         {content}</{name}>"
    )
}

/// The same with the content first, for elements with text.
fn text_element(name: &str, attributes: &str, text: &str) -> String {
    format!(
        "<{name} {attributes} future=\"{name}\">{text}<Future of=\"{name}\"><Deep>a &lt; b</Deep></Future></{name}>"
    )
}

/// A build with one element of each kind that the model reads.
fn build_with_every_element() -> String {
    let spec = [
        text_element("URL", "", "https://example.com/tree"),
        element(
            "Sockets",
            "",
            &element("Socket", r#"nodeId="9" itemId="1""#, ""),
        ),
        element(
            "Overrides",
            "",
            &[
                text_element("Override", r#"nodeId="2" dn="Tattoo""#, "+1 to Strength"),
                element("AttributeOverride", r#"strNodes="5""#, ""),
            ]
            .concat(),
        ),
        element("WeaponSet1", r#"nodes="8""#, ""),
    ]
    .concat();
    let tree = element(
        "Tree",
        r#"activeSpec="1""#,
        &element("Spec", r#"classId="1" nodes="1,2""#, &spec),
    );
    let gem = element(
        "Gem",
        r#"nameSpec="Spark" skillMinion="M" skillMinionSkill="2" skillMinionCalcs="N" skillMinionSkillCalcs="3""#,
        &[
            element("StatSetIndex", r#"grantedEffect="A" index="1""#, ""),
            element(
                "MinionSkillIndexLookup",
                r#"grantedEffect="A""#,
                r#"<MinionSkillIndexMap skillIndex="2" statSetIndex="1"/>"#,
            ),
            element(
                "MinionSkillIndexLookupCalcs",
                r#"grantedEffect="A""#,
                r#"<MinionSkillIndexMap skillIndex="3" statSetIndex="2"/>"#,
            ),
        ]
        .concat(),
    );
    let skills = element(
        "Skills",
        "",
        &element(
            "SkillSet",
            r#"id="1""#,
            &element("Skill", r#"enabled="true""#, &gem),
        ),
    );
    let item = text_element("Item", r#"id="1""#, "Rarity: NORMAL\nShort Bow").replace(
        "</Item>",
        &format!(
            "{}</Item>",
            element("ModRange", r#"id="1" range="0.5""#, "")
        ),
    );
    let slot = element("Slot", r#"name="Weapon 1" itemId="1""#, "");
    let items = element(
        "Items",
        "",
        &[item, element("ItemSet", r#"id="1""#, &slot)].concat(),
    );
    let values = [
        element("Input", r#"name="a" boolean="true""#, ""),
        element("Placeholder", r#"name="a" number="1""#, ""),
        text_element("CustomModifierBlock", r#"title="Mods""#, "+1 to Dexterity"),
    ]
    .concat();
    let config = element("Config", "", &element("ConfigSet", r#"id="1""#, &values));
    element(
        "PathOfBuilding2",
        "",
        &[
            element("Build", r#"level="1""#, ""),
            tree,
            skills,
            items,
            config,
            text_element("Notes", "", "My notes"),
        ]
        .concat(),
    )
}

fn state_with(xml: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let mut state = AppState::new();
    state.import_build(xml)?;
    Ok(state)
}

/// The names in the unknown attributes and the unknown elements of `xml`, after a check that
/// each is on the element that it names.
fn unknown_data(xml: &str) -> Result<(Vec<String>, Vec<String>), Box<dyn std::error::Error>> {
    let doc = roxmltree::Document::parse(xml)?;
    let (mut attributes, mut elements) = (Vec::new(), Vec::new());
    for node in doc.descendants().filter(roxmltree::Node::is_element) {
        if let Some(name) = node.attribute("future") {
            assert_eq!(node.tag_name().name(), name, "{xml}");
            attributes.push(name.to_owned());
        }
        if let Some(name) = node.attribute("of") {
            let parent = node.parent_element().ok_or("no parent")?;
            assert_eq!(parent.tag_name().name(), name, "{xml}");
            let deep = node.first_element_child().and_then(|child| child.text());
            assert_eq!(deep, Some("a < b"));
            elements.push(name.to_owned());
        }
    }
    attributes.sort_unstable();
    elements.sort_unstable();
    Ok((attributes, elements))
}

#[test]
fn every_element_keeps_its_unknown_data_once() -> TestResult {
    let xml = build_with_every_element();
    let (attributes, elements) = unknown_data(&xml)?;
    assert_eq!(attributes, elements);
    assert_eq!(attributes.iter().collect::<BTreeSet<_>>().len(), 29);
    assert_eq!(attributes.len(), 29);

    let state = state_with(&xml)?;
    let saved = state.export_build_xml()?;
    assert_eq!(unknown_data(&saved)?, (attributes, elements));

    // A second load and save changes nothing.
    let reloaded = state_with(&saved)?;
    assert_eq!(reloaded.export_build_xml()?, saved);
    assert!(!reloaded.is_dirty());
    Ok(())
}

#[test]
fn keeps_unknown_sections_text_and_attribute_line_breaks() -> TestResult {
    let state = state_with(
        "<PathOfBuilding><Build level=\"1\"/><Party note=\"a\nb\tc\"><ImportedBuffs name=\"Aura\">\
         <![CDATA[x < y\n]]>&amp; z</ImportedBuffs></Party><Mixed>one<B/>two</Mixed><Empty/>\
         </PathOfBuilding>",
    )?;
    let saved = state.export_build_xml()?;
    for part in [
        // `Party` writes the attributes of the tab first, as upstream.
        "<Party destination=\"All\" append=\"false\" ShowAdvanceTools=\"false\" note=\"a\nb\tc\">",
        "<ImportedBuffs name=\"Aura\">x &lt; y\n&amp; z</ImportedBuffs>",
        "<Mixed>one<B/>two</Mixed>",
        "<Empty/>",
    ] {
        assert!(saved.contains(part), "{part} is not in {saved}");
    }
    Ok(())
}

const TWO_GROUPS: &str = r#"<PathOfBuilding><Build level="1"/><Skills><SkillSet id="1" x="set">
    <Skill enabled="true" x="first"><Gem nameSpec="Arc" pvpOnly="Zombie"/><Gem nameSpec="Spark" x="spark"/></Skill>
    <Skill enabled="true" x="second"/></SkillSet></Skills>
    <Items><Item id="1" x="item">Rarity: NORMAL
Short Bow</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1" note="my bow"/></ItemSet></Items>
    <Config><ConfigSet id="1"><Input name="a" boolean="true" x="input"/></ConfigSet></Config>
    </PathOfBuilding>"#;

/// How many times a save contains `text`.
fn saved_count(state: &AppState, text: &str) -> Result<usize, Box<dyn std::error::Error>> {
    Ok(state.export_build_xml()?.matches(text).count())
}

#[test]
fn a_deleted_element_loses_its_data_and_an_undo_restores_it() -> TestResult {
    let mut state = state_with(TWO_GROUPS)?;
    let original = state.export_build_xml()?;
    state.remove_gem(0, 0)?;
    assert_eq!(saved_count(&state, "pvpOnly=")?, 0);
    assert_eq!(saved_count(&state, "x=\"spark\"")?, 1);
    state.remove_skill_group(0)?;
    assert_eq!(saved_count(&state, "x=\"spark\"")?, 0);
    assert_eq!(saved_count(&state, "x=\"second\"")?, 1);
    state.delete_item(1)?;
    assert_eq!(saved_count(&state, "x=\"item\"")?, 0);

    // A new value with the name of a removed one does not get its data.
    state.remove_config_input("a")?;
    state.set_config_bool("a".to_owned(), true)?;
    assert_eq!(saved_count(&state, "x=\"input\"")?, 0);

    while state.can_undo() {
        state.undo()?;
    }
    assert_eq!(state.export_build_xml()?, original);
    while state.can_redo() {
        state.redo()?;
    }
    assert_eq!(saved_count(&state, "x=\"second\"")?, 1);
    assert_eq!(saved_count(&state, "x=\"first\"")?, 0);
    Ok(())
}

#[test]
fn a_copy_has_the_data_of_the_original() -> TestResult {
    let mut state = state_with(TWO_GROUPS)?;
    state.duplicate_skill_group(0)?;
    assert_eq!(saved_count(&state, "x=\"first\"")?, 2);
    assert_eq!(saved_count(&state, "pvpOnly=\"Zombie\"")?, 2);
    let original_item = state.active_build().ok_or("no active build")?.items[0].clone();
    state.add_item_copy(&original_item)?;
    assert_eq!(saved_count(&state, "x=\"item\"")?, 2);
    state.duplicate_set(SetKind::SkillSet, 1, None, true)?;
    assert_eq!(saved_count(&state, "x=\"set\"")?, 2);
    assert_eq!(saved_count(&state, "x=\"first\"")?, 4);
    state.create_set(SetKind::SkillSet, None, true)?;
    assert_eq!(saved_count(&state, "x=\"set\"")?, 2);
    Ok(())
}

#[test]
fn an_edited_element_keeps_its_data() -> TestResult {
    let mut state = state_with(TWO_GROUPS)?;
    state.move_skill_group(0, 1)?;
    state.toggle_gem(1, 0)?;
    state.unequip_slot("Weapon 1")?;
    state.set_config_bool("a".to_owned(), false)?;
    let saved = BuildDocument::parse(&state.export_build_xml()?)?;
    let group = &saved.skill_sets[0].groups[1];
    assert_eq!(group.unmodelled.attributes[0].1, "first");
    assert!(!group.gems[0].enabled);
    assert_eq!(group.gems[0].unmodelled.attributes[0].1, "Zombie");
    for (text, count) in [("note=\"my bow\"", 1), ("x=\"input\"", 1)] {
        assert_eq!(saved_count(&state, text)?, count, "{text}");
    }
    Ok(())
}

#[test]
fn the_weapon_set_of_the_items_section_follows_the_active_item_set() -> TestResult {
    let mut state = state_with(
        r#"<PathOfBuilding><Build/><Items useSecondWeaponSet="false"><ItemSet id="1" useSecondWeaponSet="false"/></Items></PathOfBuilding>"#,
    )?;
    state.set_weapon_set(2)?;
    assert_eq!(saved_count(&state, "useSecondWeaponSet=\"true\"")?, 2);
    assert_eq!(saved_count(&state, "useSecondWeaponSet=\"false\"")?, 0);

    let mut poe2 = state_with(
        r#"<PathOfBuilding2><Build/><Items useSecondWeaponSet="true"><ItemSet id="1" useSecondWeaponSet="true"/></Items></PathOfBuilding2>"#,
    )?;
    assert_eq!(saved_count(&poe2, "weaponSet=\"2\"")?, 2);
    poe2.set_weapon_set(3)?;
    assert_eq!(saved_count(&poe2, "weaponSet=\"3\"")?, 2);
    Ok(())
}

#[test]
fn a_poe2_skill_group_saves_its_weapon_sets() -> TestResult {
    let all = SkillWeaponSets::ALL;
    let set1 = SkillWeaponSets::only(1);
    let set2 = SkillWeaponSets::only(2);
    let set3 = SkillWeaponSets::only(3);
    let groups = r#"<Skill set1="false" set2="true"/><Skill set1="true" set2="false"/><Skill/>
        <Skill set1="false" set2="false"/><Skill set1="false" set2="false" set3="true"/>"#;
    let xml = |root: &str| {
        format!("<{root}><Build/><Skills><SkillSet id=\"1\">{groups}</SkillSet></Skills></{root}>")
    };
    let mut state = state_with(&xml("PathOfBuilding2"))?;
    let saved_sets = |state: &AppState| -> Result<Vec<_>, Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(&state.export_build_xml()?)?;
        let groups = &doc.skill_sets[0].groups;
        Ok(groups.iter().map(|group| group.weapon_sets).collect())
    };
    // A group without a set uses all sets; legacy single-set groups keep set3 false.
    assert_eq!(saved_sets(&state)?, [set2, set1, all, all, set3]);
    assert_eq!(
        saved_count(&state, "set1=\"false\" set2=\"true\" set3=\"false\"")?,
        1
    );
    assert_eq!(
        saved_count(&state, "set1=\"false\" set2=\"false\" set3=\"true\"")?,
        1
    );
    state.update_skill_group(
        0,
        SkillGroupUpdate {
            weapon_sets: Some(all),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert_eq!(saved_sets(&state)?, [all, set1, all, all, set3]);
    assert_eq!(
        saved_count(&state, "set1=\"true\" set2=\"true\" set3=\"true\"")?,
        3
    );
    state.undo()?;
    assert_eq!(saved_sets(&state)?, [set2, set1, all, all, set3]);
    assert_eq!(
        saved_count(&state_with(&xml("PathOfBuilding"))?, "set1=")?,
        0
    );
    Ok(())
}

#[test]
fn a_legacy_spec_with_only_a_url_keeps_it() -> TestResult {
    let url = "https://www.pathofexile.com/passive-skill-tree/AAAABgEBAQABAAA=";
    let state = state_with(&format!(
        "<PathOfBuilding><Build/><Tree><Spec><URL>{url}</URL></Spec></Tree></PathOfBuilding>"
    ))?;
    let saved = state.export_build_xml()?;
    assert!(saved.contains(url), "{saved}");
    // Upstream reads the URL only when there is no `nodes` attribute.
    assert!(!saved.contains("nodes="), "{saved}");
    Ok(())
}

#[test]
fn the_url_of_a_spec_follows_its_nodes() -> TestResult {
    let mut state = state_with(
        r#"<PathOfBuilding><Build/><Tree><Spec classId="1" ascendClassId="1" nodes="10,300,65540" masteryEffects="{300,7}"/></Tree></PathOfBuilding>"#,
    )?;
    let decoded = |state: &AppState| -> Result<_, Box<dyn std::error::Error>> {
        let saved = BuildDocument::parse(&state.export_build_xml()?)?;
        let url = saved.specs[0].url.as_deref().ok_or("no URL")?;
        Ok(decode_tree_url(saved.game, url)?)
    };
    let before = decoded(&state)?;
    assert_eq!(before.nodes, [10, 300]);
    assert_eq!(before.cluster_nodes, [65_540]);
    assert_eq!(before.mastery_effects, [(300, 7)]);
    state.toggle_passive_node(20, 0)?;
    assert_eq!(decoded(&state)?.nodes, [10, 20, 300]);
    Ok(())
}

#[test]
fn saves_and_loads_weapon_set3_and_legacy_use_second_weapon_set() -> TestResult {
    let xml = r#"<PathOfBuilding2>
        <Build level="1"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1,2,3"><WeaponSet3 nodes="2,3"/></Spec></Tree>
        <Items activeItemSet="1">
            <Item id="1">Rarity: NORMAL
Razor Quarterstaff</Item>
            <ItemSet id="1" weaponSet="3">
                <Slot name="Weapon 1 Set 3" itemId="1"/>
            </ItemSet>
        </Items>
    </PathOfBuilding2>"#;
    let state = state_with(xml)?;
    let saved = state.export_build_xml()?;
    assert!(saved.contains(r#"weaponSet="3""#), "{saved}");
    assert!(saved.contains(r#"<WeaponSet3 nodes="2,3"/>"#), "{saved}");
    assert!(saved.contains(r#"name="Weapon 1 Set 3""#), "{saved}");
    let reloaded = BuildDocument::parse(&saved)?;
    assert_eq!(reloaded.item_sets[0].weapon_set, 3);
    assert_eq!(reloaded.specs[0].weapon_sets.get(&3), Some(&vec![2, 3]));

    let legacy = saved.replace(r#"weaponSet="3""#, r#"useSecondWeaponSet="true""#);
    let legacy_doc = BuildDocument::parse(&legacy)?;
    assert_eq!(legacy_doc.item_sets[0].weapon_set, 2);
    Ok(())
}
