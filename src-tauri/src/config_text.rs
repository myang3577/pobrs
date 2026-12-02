//! Text config inputs, such as `enemyIsBoss` and `customMods`.
//!
//! `pob-app` has setters for boolean and number inputs only. This module edits the exported build
//! XML and imports it again, so the text value reaches the calculation unchanged.

use pob_app::{AppError, AppState};
use roxmltree::{Document, Node};

fn invalid(message: impl Into<String>) -> AppError {
    AppError::InvalidInput(message.into())
}

fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            other => out.push(other),
        }
    }
    out
}

fn active_config_set<'a>(doc: &'a Document<'_>) -> Result<Node<'a, 'a>, AppError> {
    let config = doc
        .root_element()
        .children()
        .find(|node| node.has_tag_name("Config"))
        .ok_or_else(|| invalid("build has no config"))?;
    let active = config.attribute("activeConfigSet");
    let mut sets = config
        .children()
        .filter(|node| node.has_tag_name("ConfigSet"));
    let first = sets.next();
    first
        .into_iter()
        .chain(sets)
        .find(|set| set.attribute("id") == active)
        .or(first)
        .ok_or_else(|| invalid("build has no config set"))
}

/// The XML with the text input set in the active config set.
fn with_text_input(xml: &str, name: &str, value: &str) -> Result<String, AppError> {
    let doc = Document::parse(xml).map_err(|err| invalid(err.to_string()))?;
    let set = active_config_set(&doc)?;
    let element = format!(
        "<Input name=\"{}\" string=\"{}\"/>",
        escape_attr(name),
        escape_attr(value)
    );
    let existing = set
        .children()
        .find(|node| node.has_tag_name("Input") && node.attribute("name") == Some(name));
    if let Some(old) = existing {
        let range = old.range();
        return Ok(format!(
            "{}{element}{}",
            &xml[..range.start],
            &xml[range.end..]
        ));
    }
    let range = set.range();
    let source = &xml[range.clone()];
    let rebuilt = if let Some(open) = source.strip_suffix("/>") {
        format!("{}>{element}</ConfigSet>", open.trim_end())
    } else {
        let close = source
            .rfind("</")
            .ok_or_else(|| invalid("config set has no closing tag"))?;
        format!("{}{element}{}", &source[..close], &source[close..])
    };
    Ok(format!(
        "{}{rebuilt}{}",
        &xml[..range.start],
        &xml[range.end..]
    ))
}

/// Sets a text config input of the active config set. It adds the input when it is new.
///
/// # Errors
///
/// Returns an error if no build is imported, the name is empty, or the edited build is invalid.
pub(crate) fn set_config_text(
    state: &mut AppState,
    name: &str,
    value: &str,
) -> Result<(), AppError> {
    if name.trim().is_empty() {
        return Err(invalid("config name is empty"));
    }
    let xml = with_text_input(&state.export_build_xml()?, name, value)?;
    state.import_build(&xml)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const XML: &str = "<PathOfBuilding><Build level=\"90\"/><Config activeConfigSet=\"2\">\
        <ConfigSet id=\"1\"><Input name=\"a\" string=\"x\"/></ConfigSet>\
        <ConfigSet id=\"2\" title=\"Boss\"><Input name=\"enemyIsBoss\" string=\"None\"/>\
        <Input name=\"usePowerCharges\" boolean=\"true\"/></ConfigSet></Config></PathOfBuilding>";

    #[test]
    fn replaces_an_existing_input_of_the_active_set() -> TestResult {
        let out = with_text_input(XML, "enemyIsBoss", "Uber")?;
        assert!(out.contains("<Input name=\"enemyIsBoss\" string=\"Uber\"/>"));
        assert!(out.contains("<Input name=\"a\" string=\"x\"/>"));
        assert!(out.contains("usePowerCharges"));
        Ok(())
    }

    #[test]
    fn adds_a_new_input_with_escaped_lines() -> TestResult {
        let out = with_text_input(XML, "customMods", "+1 \"a\" & <b>\n+2")?;
        let doc = Document::parse(&out)?;
        let set = active_config_set(&doc)?;
        let added = set
            .children()
            .find(|node| node.attribute("name") == Some("customMods"))
            .ok_or("missing input")?;
        assert_eq!(added.attribute("string"), Some("+1 \"a\" & <b>\n+2"));
        Ok(())
    }

    #[test]
    fn opens_a_self_closing_set() -> TestResult {
        let xml = "<PathOfBuilding><Config activeConfigSet=\"1\"><ConfigSet id=\"1\" /></Config>\
            </PathOfBuilding>";
        let out = with_text_input(xml, "n", "v")?;
        assert!(out.contains("<ConfigSet id=\"1\"><Input name=\"n\" string=\"v\"/></ConfigSet>"));
        Ok(())
    }
}
