//! Check that a save of `pobrs` writes the state of the app as a save of upstream writes it: the
//! calculated results of `<Build>`, `<TimelessData>`, the cluster hash format of each spec, the
//! stat difference toggle of the items, `<Calcs>`, and `<TreeView>`.
//!
//! The upstream save of a build is `<game>/saved/<build>.xml` in the corpus, which
//! `tools/parity/save.sh` writes. The values of the stats are not compared here: the golden
//! outputs check them.

use std::fs;
use std::path::Path;

use pob_build::{GameData, export_xml, settle_imported_build};
use pob_core::build_xml::BuildDocument;
use roxmltree::{Document, Node};

use crate::verify::{Failure, FailureStage};

/// Attributes of the calculated results that must be the same, by element of `<Build>`.
const RESULT_ATTRIBUTES: &[(&str, &[&str])] = &[
    ("PlayerStat", &["stat"]),
    ("FullDPSSkill", &["stat", "skillPart", "source"]),
    ("MinionStat", &["stat"]),
    ("Buffs", &["buffList", "combatList", "curseList"]),
];

/// Attributes of `<TimelessData>`.
const TIMELESS_ATTRIBUTES: &[&str] = &[
    "jewelTypeId",
    "conquerorTypeId",
    "devotionVariant1",
    "devotionVariant2",
    "jewelSocketId",
    "fallbackWeightModeIdx",
    "socketFilter",
    "socketAllocate",
    "searchList",
    "searchListFallback",
];

/// Loads a build as upstream does, saves it, and compares the save with the save of upstream.
///
/// Returns `Ok(None)` when the saves match and `Ok(Some(detail))` when they differ.
///
/// # Errors
///
/// Returns `(FailureStage::Parse, _)` if a file cannot be read or parsed as XML, and
/// `(FailureStage::Calc, _)` if settling or calculating the build fails.
pub(in crate::verify) fn check_upstream_save(
    build_path: &Path,
    saved_path: &Path,
    game_data: &GameData,
) -> Result<Option<String>, Failure> {
    let read = |path: &Path| {
        fs::read_to_string(path)
            .map_err(|e| (FailureStage::Parse, format!("{}: {e}", path.display())))
    };
    let mut doc = BuildDocument::parse(&read(build_path)?)
        .map_err(|e| (FailureStage::Parse, e.to_string()))?;
    let output = settle_imported_build(&mut doc, game_data)
        .map_err(|e| (FailureStage::Calc, e.to_string()))?;
    let ours = export_xml(&doc, Some(game_data), Ok(Some(output)));
    let theirs = read(saved_path)?;
    let differences = saved_differences(&ours, &theirs).map_err(|e| (FailureStage::Parse, e))?;
    if differences.is_empty() {
        return Ok(None);
    }
    let shown = &differences[..differences.len().min(super::SHOWN_DIFFERENCES)];
    Ok(Some(format!(
        "a save differs from the save of upstream in {} values: {}",
        differences.len(),
        shown.join("; ")
    )))
}

/// The differences between the save of `pobrs` and the save of upstream.
fn saved_differences(ours: &str, theirs: &str) -> Result<Vec<String>, String> {
    let ours = Document::parse(ours).map_err(|e| format!("pobrs saved XML is invalid: {e}"))?;
    let theirs =
        Document::parse(theirs).map_err(|e| format!("upstream saved XML is invalid: {e}"))?;
    let (ours, theirs) = (summary(ours.root_element()), summary(theirs.root_element()));
    let mut out = Vec::new();
    for (index, (name, value)) in theirs.iter().enumerate() {
        let found = ours.get(index);
        if found.map(|(n, v)| (n, v)) != Some((name, value)) {
            let found = found.map_or_else(|| "nothing".to_owned(), |(n, v)| format!("{n} {v}"));
            out.push(format!("upstream has {name} {value}, pobrs {found}"));
        }
    }
    for (name, value) in ours.iter().skip(theirs.len()) {
        out.push(format!("pobrs has {name} {value}, upstream nothing"));
    }
    Ok(out)
}

/// The compared data of a save as `(element, value)` lines in file order.
fn summary(root: Node<'_, '_>) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let elements = |name: &'static str| root.children().filter(move |n| n.has_tag_name(name));
    for build in elements("Build") {
        for &(name, attributes) in RESULT_ATTRIBUTES {
            for node in build.children().filter(|n| n.has_tag_name(name)) {
                lines.push((format!("Build/{name}"), attribute_values(node, attributes)));
            }
        }
        for node in build.children().filter(|n| n.has_tag_name("TimelessData")) {
            // Upstream reads an absent distance as 0 everywhere, and a new build has none.
            let distance = node.attribute("socketFilterDistance").unwrap_or("0");
            let values = attribute_values(node, TIMELESS_ATTRIBUTES);
            lines.push((
                "Build/TimelessData".to_owned(),
                format!("{values} socketFilterDistance={distance:?}"),
            ));
        }
    }
    for spec in elements("Tree").flat_map(|tree| tree.children().filter(|n| n.has_tag_name("Spec")))
    {
        let version = attribute_values(spec, &["clusterHashFormatVersion"]);
        lines.push(("Tree/Spec".to_owned(), version));
    }
    for items in elements("Items") {
        lines.push((
            "Items".to_owned(),
            attribute_values(items, &["showStatDifferences"]),
        ));
    }
    for calcs in elements("Calcs") {
        for node in calcs.children().filter(Node::is_element) {
            let name = node.tag_name().name();
            let attributes = attribute_values(
                node,
                &[
                    "name",
                    "number",
                    "string",
                    "boolean",
                    "id",
                    "subsection",
                    "collapsed",
                ],
            );
            lines.push((format!("Calcs/{name}"), attributes));
        }
    }
    for view in elements("TreeView") {
        let attributes = [
            "zoomLevel",
            "zoomX",
            "zoomY",
            "searchStr",
            "showStatDifferences",
        ];
        lines.push(("TreeView".to_owned(), attribute_values(view, &attributes)));
    }
    lines
}

/// The values of the attributes, with numbers in one spelling.
fn attribute_values(node: Node<'_, '_>, names: &[&str]) -> String {
    let values: Vec<String> = names
        .iter()
        .filter_map(|&name| {
            let value = node.attribute(name)?;
            let value = value
                .parse::<f64>()
                .map_or_else(|_| value.to_owned(), |number| number.to_string());
            Some(format!("{name}={value:?}"))
        })
        .collect();
    values.join(" ")
}

#[cfg(test)]
mod tests {
    use super::saved_differences;

    const UPSTREAM: &str = r#"<PathOfBuilding><Build level="1">
        <PlayerStat stat="Life" value="10"/><PlayerStat stat="Mana" value="5"/>
        <FullDPSSkill stat="2x Arc" value="40" skillPart="" source=""/>
        </Build><Tree><Spec clusterHashFormatVersion="2"/></Tree>
        <Calcs><Input name="skill_number" number="1"/>
        <Section id="SkillSelect" subsection="ViewSkillDetails" collapsed="false"/></Calcs>
        <TreeView zoomLevel="3" zoomX="0" zoomY="0" searchStr="" showStatDifferences="true"/>
        </PathOfBuilding>"#;

    #[test]
    fn the_same_data_has_no_difference() -> Result<(), String> {
        // Values of the stats and the spelling of numbers are not compared.
        let ours = UPSTREAM
            .replace(r#"value="10""#, r#"value="11""#)
            .replace(r#"zoomLevel="3""#, r#"zoomLevel="3.0""#);
        assert_eq!(saved_differences(&ours, UPSTREAM)?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn each_field_of_the_timeless_finder_is_compared() -> Result<(), String> {
        let timeless = r#"<TimelessData jewelTypeId="4" conquerorTypeId="1" devotionVariant1="15"
            devotionVariant2="1" jewelSocketId="-1" fallbackWeightModeIdx="2" socketFilter="true"
            socketAllocate="true" socketFilterDistance="3" searchList="total_devotion, 1, 0, required"
            searchListFallback="templar_notable_zeal, 2.5, 0, 0"/></Build>"#;
        let theirs = UPSTREAM.replace("</Build>", timeless);
        assert_eq!(saved_differences(&theirs, &theirs)?, Vec::<String>::new());
        let changes = [
            ("devotionVariant1=\"15\"", "devotionVariant1=\"14\""),
            ("fallbackWeightModeIdx=\"2\"", "fallbackWeightModeIdx=\"1\""),
            ("socketAllocate=\"true\"", ""),
            ("socketFilterDistance=\"3\"", ""),
            ("1, 0, required", "1, 0, 0"),
            ("2.5, 0, 0", "2.5, 0, 1"),
        ];
        for (from, to) in changes {
            let ours = theirs.replace(from, to);
            let differences = saved_differences(&ours, &theirs)?;
            assert_eq!(differences.len(), 1, "{from}: {differences:?}");
        }
        Ok(())
    }

    #[test]
    fn a_missing_stat_or_section_is_a_difference() -> Result<(), String> {
        let ours = UPSTREAM
            .replace(r#"<PlayerStat stat="Mana" value="5"/>"#, "")
            .replace(r#"collapsed="false""#, r#"collapsed="true""#);
        let differences = saved_differences(&ours, UPSTREAM)?;
        assert!(
            differences[0].contains("Build/PlayerStat stat=\"Mana\""),
            "{differences:?}"
        );
        assert!(
            differences
                .iter()
                .any(|d| d.contains("collapsed=\"false\"")),
            "{differences:?}"
        );
        Ok(())
    }

    #[test]
    fn invalid_xml_on_either_side_is_an_error() {
        let ours_err = saved_differences("<PathOfBuilding>", UPSTREAM).err();
        assert!(
            ours_err.is_some_and(|e| e.contains("pobrs saved XML is invalid")),
            "expected error for invalid pobrs XML"
        );
        let theirs_err = saved_differences(UPSTREAM, "<PathOfBuilding>").err();
        assert!(
            theirs_err.is_some_and(|e| e.contains("upstream saved XML is invalid")),
            "expected error for invalid upstream XML"
        );
    }
}
