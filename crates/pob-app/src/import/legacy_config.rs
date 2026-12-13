//! Conversion of the renamed config options of a loaded build (`ConfigTab:Load`).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigSet};

/// Config options of `PoE` 2 that upstream renamed: the old name and the new name.
const RENAMED_POE2_INPUTS: &[(&str, &str)] = &[("reservedDarkness", "reservedNightguard")];

/// Gives the inputs of the config sets of `doc` their current names, as a load of upstream does.
/// A set that already has the new name keeps its value and loses the old one.
pub(super) fn convert_legacy_config(doc: &mut BuildDocument) {
    if doc.game != Game::Poe2 {
        return;
    }
    for set in &mut doc.config_sets {
        for &(old, new) in RENAMED_POE2_INPUTS {
            rename_input(set, old, new);
        }
    }
}

fn rename_input(set: &mut ConfigSet, old: &str, new: &str) {
    let has_new = set.inputs.iter().any(|input| input.name() == new);
    if has_new {
        set.inputs.retain(|input| input.name() != old);
    } else if let Some(input) = set.inputs.iter_mut().find(|input| input.name() == old) {
        input.set_name(new.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;

    use super::convert_legacy_config;

    fn inputs(xml_inputs: &str) -> Result<Vec<(String, String)>, String> {
        let xml = format!(
            "<PathOfBuilding2><Build level=\"1\" className=\"Monk\"/>\
             <Config><ConfigSet id=\"1\">{xml_inputs}</ConfigSet></Config></PathOfBuilding2>"
        );
        let mut doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        convert_legacy_config(&mut doc);
        let set = doc.config_sets.first().ok_or("no config set")?;
        Ok(set
            .inputs
            .iter()
            .map(|input| (input.name().to_owned(), input.value_text()))
            .collect())
    }

    #[test]
    fn reserved_darkness_becomes_reserved_nightguard() -> Result<(), String> {
        let converted = inputs("<Input name=\"reservedDarkness\" number=\"12\"/>")?;
        assert_eq!(
            converted,
            [("reservedNightguard".to_owned(), "12".to_owned())]
        );
        Ok(())
    }

    #[test]
    fn reserved_nightguard_wins_over_reserved_darkness() -> Result<(), String> {
        let converted = inputs(
            "<Input name=\"reservedDarkness\" number=\"12\"/>\
             <Input name=\"reservedNightguard\" number=\"7\"/>",
        )?;
        assert_eq!(
            converted,
            [("reservedNightguard".to_owned(), "7".to_owned())]
        );
        Ok(())
    }
}
