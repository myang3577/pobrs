//! A one-time import of the user data of upstream Path of Building: its builds with their
//! folders, and the shared items and item sets in its `Settings.xml`. The upstream folders do not
//! change.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pob_build::{BuildsImport, SharedItemSet};
use pob_core::Game;
use pob_core::build_xml::{RawItem, SlotAssignment, Unmodeled};

use crate::Library;

/// Name of the builds folder in an upstream user folder.
const BUILDS: &str = "Builds";
/// Name of the settings file in an upstream user folder.
const SETTINGS: &str = "Settings.xml";

/// The builds folder and the settings file of an upstream user folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamFolder {
    /// The builds folder.
    pub builds: PathBuf,
    /// The settings file with the shared items. It does not have to exist.
    pub settings: PathBuf,
}

impl UpstreamFolder {
    /// The upstream user folders of `PoE` 1 and `PoE` 2 in `<home>/Documents` that have a builds
    /// folder.
    #[must_use]
    pub fn detect(home: &Path) -> Vec<Self> {
        ["Path of Building", "Path of Building (PoE2)"]
            .into_iter()
            .map(|name| Self::in_user_folder(&home.join("Documents").join(name)))
            .filter(|folder| folder.builds.is_dir())
            .collect()
    }

    fn in_user_folder(dir: &Path) -> Self {
        Self {
            builds: dir.join(BUILDS),
            settings: dir.join(SETTINGS),
        }
    }

    /// The upstream folder of a folder that the user picked: an upstream user folder with a
    /// `Builds` folder, or the builds folder itself, with the settings file next to it.
    #[must_use]
    pub fn picked(dir: &Path) -> Self {
        if dir.join(BUILDS).is_dir() {
            return Self::in_user_folder(dir);
        }
        Self {
            builds: dir.to_path_buf(),
            settings: dir.with_file_name(SETTINGS),
        }
    }
}

/// What an upstream import copied.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UpstreamImport {
    /// The copied builds and the builds that the user folder has already.
    pub builds: BuildsImport,
    /// Count of the copied shared items.
    pub shared_items: usize,
    /// Count of the copied shared item sets.
    pub shared_item_sets: usize,
    /// What could not be copied.
    pub errors: Vec<String>,
}

impl UpstreamImport {
    /// A short report for the user.
    #[must_use]
    pub fn summary(&self) -> String {
        let mut text = format!(
            "Copied {} builds, {} shared items, and {} shared item sets.",
            self.builds.copied.len(),
            self.shared_items,
            self.shared_item_sets
        );
        if !self.builds.clashes.is_empty() {
            let _ = write!(
                text,
                " These builds exist already and were not copied: {}.",
                self.builds.clashes.join(", ")
            );
        }
        for error in &self.errors {
            text.push(' ');
            text.push_str(error);
        }
        text
    }
}

/// The shared items and item sets of an upstream settings file.
#[derive(Debug, PartialEq)]
pub(super) struct UpstreamShared {
    pub(super) game: Game,
    pub(super) items: Vec<RawItem>,
    pub(super) item_sets: Vec<SharedItemSet>,
}

/// The trimmed text of an upstream `<Item>` element.
fn item_text(node: roxmltree::Node<'_, '_>) -> String {
    node.children()
        .filter(roxmltree::Node::is_text)
        .filter_map(|text| text.text())
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The child elements of `node` with the tag `name`.
fn elements<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    name: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> {
    node.children()
        .filter(move |child| child.has_tag_name(name))
}

fn raw_item(id: u32, text: String) -> RawItem {
    RawItem {
        id,
        text,
        ..RawItem::default()
    }
}

/// Reads `<SharedItems>` of an upstream settings file, like upstream `main:LoadSharedItems`. The
/// root element gives the game.
pub(super) fn read_shared(xml: &str) -> Result<UpstreamShared, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|err| err.to_string())?;
    let root = doc.root_element();
    let game = match root.tag_name().name() {
        "PathOfBuilding" => Game::Poe1,
        "PathOfBuilding2" => Game::Poe2,
        other => return Err(format!("unknown root element '{other}'")),
    };
    let mut shared = UpstreamShared {
        game,
        items: Vec::new(),
        item_sets: Vec::new(),
    };
    for list in elements(root, "SharedItems") {
        for child in list.children().filter(roxmltree::Node::is_element) {
            match child.tag_name().name() {
                "Item" => shared.items.push(raw_item(0, item_text(child))),
                "ItemSet" => {
                    let slots = elements(child, "Item")
                        .zip(1..)
                        .filter_map(|(item, id)| {
                            let slot = SlotAssignment {
                                name: item.attribute("slotName")?.to_owned(),
                                item_id: id,
                                active: false,
                                unmodeled: Unmodeled::default(),
                            };
                            Some((slot, raw_item(id, item_text(item))))
                        })
                        .collect();
                    shared.item_sets.push(SharedItemSet {
                        title: child.attribute("title").unwrap_or("Default").to_owned(),
                        slots,
                    });
                }
                _ => {}
            }
        }
    }
    Ok(shared)
}

impl Library {
    /// Copies the builds and the shared items of the upstream folders `sources` into the user
    /// folder. It never replaces a build. A shared item or item set that the user folder has
    /// already is not copied again.
    #[must_use]
    pub fn import_upstream(&self, sources: &[UpstreamFolder]) -> UpstreamImport {
        let mut report = UpstreamImport::default();
        for source in sources {
            if let Some(error) = self.overlap_error(&source.builds) {
                report.errors.push(error);
                continue;
            }
            match self.with_saved_builds(|builds| builds.import_builds(&source.builds)) {
                Ok(builds) => {
                    report.builds.copied.extend(builds.copied);
                    report.builds.clashes.extend(builds.clashes);
                }
                Err(err) => report.errors.push(format!("{err}.")),
            }
            if let Err(err) = self.import_shared(&source.settings, &mut report) {
                report.errors.push(format!(
                    "The shared items of {} were not copied: {err}.",
                    source.settings.display()
                ));
            }
        }
        report.builds.copied.sort_unstable();
        report.builds.clashes.sort_unstable();
        report
    }

    /// Why the upstream builds folder `builds` cannot be copied: it contains the user folder, so
    /// the copy would go into itself, or it is inside the user folder.
    fn overlap_error(&self, builds: &Path) -> Option<String> {
        let canonical = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let user = canonical(self.user_folder().root());
        let source = canonical(builds);
        let reason = if user.starts_with(&source) {
            "contains"
        } else if source.starts_with(&user) {
            "is inside"
        } else {
            return None;
        };
        Some(format!(
            "The folder {} was not copied, because it {reason} the pobrs folder {}.",
            builds.display(),
            user.display()
        ))
    }

    fn import_shared(&self, settings: &Path, report: &mut UpstreamImport) -> Result<(), String> {
        let xml = match std::fs::read_to_string(settings) {
            Ok(xml) => xml,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err.to_string()),
        };
        let shared = read_shared(&xml)?;
        let game = shared.game;
        let mut files = self.lock_shared_files();
        let files = &mut *files;
        report.shared_items += files
            .items
            .add(
                game,
                &shared.items,
                true,
                files.item_ids.entry(game).or_default(),
            )
            .map_err(|err| err.to_string())?;
        report.shared_item_sets += files
            .import_item_sets(game, shared.item_sets)
            .map_err(|err| err.to_string())?;
        Ok(())
    }
}
