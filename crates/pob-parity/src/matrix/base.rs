//! Base builds. A base is a build file with regions that a case replaces:
//! `<!--region Helmet-->default text<!--end-->`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::snapshot::StatValue;

const REGION_START: &str = "<!--region ";
const NAME_END: &str = "-->";
const REGION_END: &str = "<!--end-->";

/// Upstream output of a base build.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BaseGolden {
    /// Upstream commit of the capture.
    #[serde(rename = "upstream_commit")]
    _upstream_commit: String,
    /// Output values. A key with a dot is a value of a nested table.
    pub(super) output: BTreeMap<String, StatValue>,
}

/// Returns the build XML of a base with the regions of `set` replaced.
///
/// # Errors
///
/// Returns a message for a region without an end and for a region that the base does not have.
pub(super) fn render(text: &str, set: &BTreeMap<String, String>) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut used = 0;
    while let Some((before, region)) = rest.split_once(REGION_START) {
        let (name, body) = region
            .split_once(NAME_END)
            .ok_or("a region has no name end")?;
        let (default, after) = body
            .split_once(REGION_END)
            .ok_or_else(|| format!("region {name} has no end"))?;
        out.push_str(before);
        if let Some(replacement) = set.get(name) {
            used += 1;
            out.push_str(replacement);
        } else {
            out.push_str(default);
        }
        rest = after;
    }
    out.push_str(rest);
    if used == set.len() {
        Ok(out)
    } else {
        Err(format!(
            "the base does not have every region of {:?}",
            set.keys().collect::<Vec<_>>()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "<a><!--region One-->1<!--end--><!--region Two--><!--end--></a>";

    fn set(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
        entries
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn replaces_regions_and_removes_markers() {
        assert_eq!(render(BASE, &set(&[])).as_deref(), Ok("<a>1</a>"));
        assert_eq!(
            render(BASE, &set(&[("Two", "2")])).as_deref(),
            Ok("<a>12</a>")
        );
        assert_eq!(render(BASE, &set(&[("One", "")])).as_deref(), Ok("<a></a>"));
    }

    #[test]
    fn rejects_unknown_and_open_regions() {
        assert!(render(BASE, &set(&[("Three", "3")])).is_err());
        assert!(render("<!--region One-->", &set(&[])).is_err());
    }
}
