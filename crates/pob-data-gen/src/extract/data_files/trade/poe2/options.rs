//! Trade stat options whose numeric values appear as names.

use std::collections::BTreeMap;

use super::super::find_number_token;
use crate::extract::descriptions::poe2_lookups::Poe2Names;

pub(super) fn named_options(
    line: &str,
    formats: &BTreeMap<&str, &str>,
    names: &Poe2Names,
) -> Option<Vec<(i32, String)>> {
    let token = find_number_token(line, 0)?;
    let (before, after) = (&line[..token.start], &line[token.end..]);
    let format = formats.get(format!("{before}#{after}").as_str())?;
    let options = names.get(*format)?;
    Some(
        options
            .iter()
            .filter(|(index, _)| (token.min..=token.max).contains(&f64::from(**index)))
            .map(|(index, name)| (*index, format!("{before}{name}{after}")))
            .collect(),
    )
}
