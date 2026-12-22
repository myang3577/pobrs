//! Ledger entries with a client data reason. Such an entry excuses only the output keys that its
//! reason lists, so a case still fails for a difference in another key. The entry of an output key
//! names the key in its ID, and its reason lists no keys.

use std::collections::BTreeSet;

use pob_data_gen::extract::pins::CLIENT_DATA_REASON;

use super::{EntryKind, entry_kind};
use crate::matrix::is_case_id;

/// Start of the list of output keys at the end of a client data reason.
const KEYS: &str = " Keys: ";

/// Separator of the output keys.
const SEPARATOR: &str = ", ";

/// Returns the output keys of an entry with a client data reason, and `None` for another entry.
///
/// # Errors
///
/// Returns a message for a client data reason without a valid list of keys, for a list of keys in
/// the reason of an output key, and for a client data entry whose comparison names no output keys.
pub(super) fn client_keys(
    id: &str,
    reason: Option<&str>,
) -> Result<Option<BTreeSet<String>>, String> {
    let Some(text) = reason.and_then(|reason| reason.strip_prefix(CLIENT_DATA_REASON)) else {
        return Ok(None);
    };
    let has_keys = match entry_kind(id) {
        EntryKind::RealBuild | EntryKind::SyntheticBuild => true,
        EntryKind::OutputKey => return output_key(id, text).map(Some),
        EntryKind::Matrix => is_case_id(id),
        EntryKind::RealSaved | EntryKind::SyntheticSaved | EntryKind::BuildExport => false,
    };
    if !has_keys {
        return Err(format!(
            "{id} has a `{CLIENT_DATA_REASON}` reason, but its comparison has no output keys. Only \
             a corpus build, a matrix case, a variation, or an output key can have one"
        ));
    }
    let Some((_, list)) = text.rsplit_once(KEYS) else {
        return Err(format!(
            "the `{CLIENT_DATA_REASON}` reason of {id} does not end with the output keys that \
             differ:{KEYS}<key>{SEPARATOR}<key>"
        ));
    };
    let mut keys = BTreeSet::new();
    for key in list.split(SEPARATOR) {
        if key.is_empty() || key.trim() != key || !keys.insert(key.to_owned()) {
            return Err(format!(
                "the output keys of {id} have an invalid key \"{key}\""
            ));
        }
    }
    Ok(Some(keys))
}

/// Returns the key that the ID of an output key entry names.
fn output_key(id: &str, reason: &str) -> Result<BTreeSet<String>, String> {
    let key = id.splitn(3, '/').nth(2).unwrap_or_default();
    if key.is_empty() || key.trim() != key {
        return Err(format!("{id} has an invalid output key \"{key}\""));
    }
    if reason.contains(KEYS) {
        return Err(format!(
            "{id} names its output key, so its reason must not have a list of keys"
        ));
    }
    Ok(BTreeSet::from([key.to_owned()]))
}

/// Joins output keys for a message.
pub(crate) fn key_list<'a>(keys: impl IntoIterator<Item = &'a String>) -> String {
    keys.into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}
