//! Build XML data that the typed model does not read.

use pob_core::build_xml::{
    BuildDocument, BuildXmlError, Unmodelled, XmlContent, XmlElement, part_key,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Parses a `PoB` 2 build with `sections` after the `<Build>` element.
fn parse(sections: &str) -> Result<BuildDocument, BuildXmlError> {
    BuildDocument::parse(&format!(
        "<PathOfBuilding2><Build level=\"1\"/>{sections}</PathOfBuilding2>"
    ))
}

fn attributes(data: &Unmodelled) -> Vec<(&str, &str)> {
    data.attributes
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

fn names(elements: &[XmlElement]) -> Vec<&str> {
    elements
        .iter()
        .map(|element| element.name.as_str())
        .collect()
}

#[test]
fn keeps_unread_attributes_and_elements_on_their_element() -> TestResult {
    let doc = parse(
        r#"<Skills activeSkillSet="1" sortGemsByDPS="true"><SkillSet id="1"><Skill enabled="true" mainActiveSkillCalcs="2">
            <Gem nameSpec="Spark" skillMinion="Zombie"><StatSetIndex grantedEffect="A" index="1" note="x"/>
              <StatSetCalcsIndex grantedEffect="A" index="2"/></Gem>
            <Gem nameSpec="Arc"/></Skill></SkillSet></Skills>
        <Calcs><Input name="skill_number" number="2"/></Calcs>
        <Party destination="All"/>"#,
    )?;
    let group = &doc.skill_sets[0].groups[0];
    assert_eq!(
        attributes(&group.unmodelled),
        [("mainActiveSkillCalcs", "2")]
    );
    let gem = &group.gems[0].unmodelled;
    assert_eq!(attributes(gem), [("skillMinion", "Zombie")]);
    assert_eq!(names(&gem.children), ["StatSetCalcsIndex"]);
    assert_eq!(
        attributes(&gem.parts[&part_key("StatSetIndex", "A")]),
        [("note", "x")]
    );
    assert!(group.gems[1].unmodelled.is_empty());
    assert_eq!(
        attributes(&doc.unmodelled.parts["Skills"]),
        [("sortGemsByDPS", "true")]
    );
    assert_eq!(names(&doc.unmodelled.children), ["Calcs", "Party"]);
    Ok(())
}

#[test]
fn an_attribute_is_modelled_or_unmodelled_but_not_both() -> TestResult {
    // Both the current and the legacy name of an attribute are modelled.
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding><Build mainSkillIndex="2" mainSocketGroup="1"/><Skills><SkillSet id="1">
            <Skill enabled="true" active="true" skillPart="3"><Gem nameSpec="Arc"/></Skill></SkillSet></Skills>
        <Items useSecondWeaponSet="true"><ItemSet id="1"/></Items>
        <Config><ConfigSet id="1"><Input name="a" number="1" string="b" boolean="true"/></ConfigSet></Config>
        </PathOfBuilding>"#,
    )?;
    assert_eq!(doc.meta.main_socket_group, 2);
    assert!(doc.meta.unmodelled.is_empty());
    let group = &doc.skill_sets[0].groups[0];
    assert!(group.unmodelled.is_empty());
    assert_eq!(group.gems[0].skill_part, Some(3));
    assert!(doc.config_sets[0].unmodelled.is_empty());
    assert!(doc.unmodelled.is_empty());
    Ok(())
}

#[test]
fn keeps_text_cdata_and_attribute_line_breaks() -> TestResult {
    let doc = parse(
        "<Party note=\"a\nb &amp; c\">\n  <ImportedBuffs name=\"Aura\"><![CDATA[x < y]]> &amp; z</ImportedBuffs>\n</Party>\
         <Mixed>one<B/>two</Mixed>",
    )?;
    let [party, mixed] = doc.unmodelled.children.as_slice() else {
        return Err("expected two elements".into());
    };
    assert_eq!(
        party.attributes,
        [("note".to_owned(), "a\nb & c".to_owned())]
    );
    let [XmlContent::Element(buffs)] = party.content.as_slice() else {
        return Err("blank text between elements is not content".into());
    };
    let text: String = buffs
        .content
        .iter()
        .filter_map(|content| match content {
            XmlContent::Text(text) => Some(text.as_str()),
            XmlContent::Element(_) => None,
        })
        .collect();
    assert_eq!(text, "x < y & z");
    assert!(matches!(
        mixed.content.as_slice(),
        [XmlContent::Text(one), XmlContent::Element(_), XmlContent::Text(two)]
            if one == "one" && two == "two"
    ));
    Ok(())
}

#[test]
fn text_of_unread_child_elements_is_not_text_of_the_element() -> TestResult {
    let doc = parse(
        "<Items><Item id=\"1\">Rarity: NORMAL<Extra>secret</Extra></Item></Items>\
         <Notes>Text<!-- comment --></Notes>",
    )?;
    assert_eq!(doc.items[0].text, "Rarity: NORMAL");
    assert_eq!(names(&doc.items[0].unmodelled.children), ["Extra"]);
    assert_eq!(doc.notes.as_deref(), Some("Text"));
    Ok(())
}

#[test]
fn drops_calculated_results() -> TestResult {
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding2><Build level="1"><PlayerStat stat="Life" value="1"/>
            <MinionStat stat="Life" value="1"/><FullDPSSkill stat="Arc" value="1"/><Buffs buffList=""/>
            <Spectre id="a"/></Build>
        <Party><ExportedBuffs name="Aura">x</ExportedBuffs><ImportedBuffs name="Aura">y</ImportedBuffs></Party>
        </PathOfBuilding2>"#,
    )?;
    assert_eq!(names(&doc.meta.unmodelled.children), ["Spectre"]);
    let party = &doc.unmodelled.children[0];
    assert!(matches!(
        party.content.as_slice(),
        [XmlContent::Element(buffs)] if buffs.name == "ImportedBuffs"
    ));
    Ok(())
}

#[test]
fn removed_skill_groups_are_not_groups() -> TestResult {
    let doc = parse(
        r#"<Skills><SkillSet id="1"><Skill enabled="true"/>
            <Skill enabled="true" removed="true" removedSource="Item:1"/></SkillSet></Skills>"#,
    )?;
    let set = &doc.skill_sets[0];
    assert_eq!(set.groups.len(), 1);
    assert_eq!(names(&set.unmodelled.children), ["Skill"]);
    Ok(())
}

#[test]
fn unreadable_config_values_are_dropped_and_unknown_ones_are_kept() -> TestResult {
    let doc = parse(
        r#"<Config><ConfigSet id="1"><Input name="a" number="nil"/><Input name="b" table="1,2"/></ConfigSet></Config>"#,
    )?;
    let set = &doc.config_sets[0];
    assert_eq!(set.inputs, []);
    let [unknown] = set.unmodelled.children.as_slice() else {
        return Err("expected one element".into());
    };
    assert_eq!(unknown.attributes[0].1, "b");
    Ok(())
}

#[test]
fn rejects_deeply_nested_elements() {
    let nested = |depth: usize| format!("{}{}", "<A>".repeat(depth), "</A>".repeat(depth));
    assert!(parse(&nested(64)).is_ok());
    assert!(matches!(parse(&nested(65)), Err(BuildXmlError::TooDeep)));
}

#[test]
fn discards_the_data_of_elements_that_the_build_no_longer_has() -> TestResult {
    let mut doc = parse(
        r#"<Tree><Spec><Sockets a="1"><Socket nodeId="1" itemId="1" b="2"/><Socket nodeId="2" itemId="2" b="3"/></Sockets>
            <WeaponSet1 nodes="1" c="4"/></Spec></Tree>
        <Items><Item id="1">Text<ModRange id="1" range="0.5" d="5"/></Item></Items>
        <Skills><Skill><Gem><StatSetIndex grantedEffect="A" index="1" e="6"/></Gem></Skill></Skills>
        <Config><ConfigSet id="1"><Input name="same" number="1" f="7"/><Placeholder name="same" number="1" g="8"/></ConfigSet></Config>"#,
    )?;
    let before = doc.clone();
    doc.discard_orphaned_unmodelled();
    assert_eq!(doc, before);

    doc.specs[0].sockets.remove(&1);
    doc.specs[0].weapon_sets.clear();
    doc.items[0].mod_ranges.clear();
    doc.skill_sets[0].groups[0].gems[0].stat_set_indexes.clear();
    doc.config_sets[0].inputs.clear();
    doc.discard_orphaned_unmodelled();
    let spec = &doc.specs[0].unmodelled;
    assert_eq!(spec.parts.keys().collect::<Vec<_>>(), ["Sockets"]);
    assert_eq!(attributes(&spec.parts["Sockets"]), [("a", "1")]);
    assert_eq!(
        spec.parts["Sockets"].parts.keys().collect::<Vec<_>>(),
        ["Socket 2"]
    );
    assert!(doc.items[0].unmodelled.is_empty());
    assert!(doc.skill_sets[0].groups[0].gems[0].unmodelled.is_empty());
    assert_eq!(
        doc.config_sets[0]
            .unmodelled
            .parts
            .keys()
            .collect::<Vec<_>>(),
        ["Placeholder same"]
    );
    Ok(())
}
