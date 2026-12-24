//! The loadouts of the open build during an import of parts. A new set must not take the place of a
//! set in a loadout, and must not unlink the only set of a kind, which belongs to each loadout.

use std::collections::BTreeSet;

use pob_core::build_xml::BuildDocument;

use super::super::named_loadouts::{
    DEFAULT_TITLE, NamedLoadout, named_loadouts, spec_title, with_tags, without_tags,
};
use super::super::{NamedSet, SetKind};

/// The title of a set from a build whose set has none.
const UNTITLED: &str = "Imported";

/// The loadouts and the titles of the open build before an import.
pub(super) struct LoadoutLinks {
    loadouts: Vec<NamedLoadout>,
    /// The names of the trees, and the titles of the sets of each imported kind.
    taken: BTreeSet<String>,
}

fn titles<T: NamedSet>(sets: &[T]) -> impl Iterator<Item = String> {
    sets.iter()
        .map(|set| set.title().unwrap_or(DEFAULT_TITLE).to_owned())
}

/// The title that keeps the only set of a kind in the most `loadouts` when the kind gets a second
/// set. Tags link one set to many loadouts, but a title links it to one.
fn linked_title(title: &str, loadouts: &[NamedLoadout]) -> Option<String> {
    let tags: Vec<_> = loadouts.iter().filter_map(NamedLoadout::tag).collect();
    match loadouts {
        _ if !tags.is_empty() => Some(with_tags(title, &tags)),
        [only] => Some(only.name.clone()),
        _ => None,
    }
}

impl LoadoutLinks {
    /// Reads the open build before an import of `parts`.
    pub(super) fn new(doc: &BuildDocument, parts: &[SetKind]) -> Self {
        let mut taken: BTreeSet<_> = (0..doc.specs.len())
            .map(|index| spec_title(doc, index))
            .collect();
        for part in parts {
            match part {
                SetKind::TreeSpec => taken.extend(
                    (doc.specs.iter())
                        .map(|spec| spec.title.as_deref().unwrap_or(DEFAULT_TITLE).to_owned()),
                ),
                SetKind::ItemSet => taken.extend(titles(&doc.item_sets)),
                SetKind::SkillSet => taken.extend(titles(&doc.skill_sets)),
                SetKind::ConfigSet => taken.extend(titles(&doc.config_sets)),
            }
        }
        Self {
            loadouts: named_loadouts(doc),
            taken,
        }
    }

    /// The title of the copy of a set with `title`. It has no tags and is not a title of the open
    /// build, so the copy is in no loadout of it. Parts with one title keep one title.
    pub(super) fn imported_title(&self, title: Option<&str>) -> String {
        let plain = without_tags(title.unwrap_or(DEFAULT_TITLE));
        // Path of Building calls a set without a name "Default", which would be the name of two
        // sets.
        let base = match plain.as_str() {
            DEFAULT_TITLE => UNTITLED,
            title => title,
        };
        let mut unique = base.to_owned();
        let mut number = 2_u32;
        while self.taken.contains(&unique) {
            unique = format!("{base} ({number})");
            number += 1;
        }
        unique
    }

    /// Prepares `sets` for a second set: an only set gets a title that keeps it in the loadouts.
    pub(super) fn keep<T: NamedSet>(&self, sets: &mut [T]) {
        let [only] = sets else {
            return;
        };
        let title = only
            .title()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or(DEFAULT_TITLE);
        if let Some(linked) = linked_title(title, &self.loadouts).filter(|linked| linked != title) {
            only.set_title(Some(linked));
        }
    }

    /// Names the loadouts that the import could not keep in `doc`.
    pub(super) fn lost(&self, doc: &BuildDocument) -> Option<String> {
        let kept = named_loadouts(doc);
        let lost: Vec<_> = (self.loadouts.iter())
            .filter(|loadout| !kept.contains(loadout))
            .map(|loadout| loadout.name.as_str())
            .collect();
        (!lost.is_empty()).then(|| {
            format!(
                "Lost loadouts: {}. Loadouts with different names can share a set only while it is \
                 the only one. Undo brings them back.",
                lost.join(", ")
            )
        })
    }
}
