//! The rows of the quick switcher, their search, and their order.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Action, AnyWindowHandle, App, Global, SharedString};
use pob_build::LoadoutSelection;
use pob_core::Game;
use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};
use pob_session::database::{DatabaseCategory, EntryArt, EntryId};

use super::objects::CalcStat;
use crate::rail::Page;
use crate::tabs::TabId;

/// The most rows that the recent list of the process keeps.
const RECENT_LIMIT: usize = 20;
/// The most rows of a category of the database, which has thousands of entries.
const DATABASE_LIMIT: usize = 5;

/// The fields and the flags of the switcher search. Each group has an `is:` flag.
const SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["title", "detail"],
    flags: &[
        "command", "page", "window", "build", "loadout", "skill", "item", "passive", "stat",
        "config", "database",
    ],
};

/// The kind of a row. Each group is an `is:` flag of the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitcherGroup {
    /// An action that has a handler where the focus was.
    Command,
    /// A page of the app.
    Page,
    /// Another window of the app.
    Window,
    /// A saved build of the user folder.
    Build,
    /// A loadout of the build.
    Loadout,
    /// A socket group of the active skill set.
    Skill,
    /// An equipped item.
    Item,
    /// An allocated keystone or notable.
    Passive,
    /// A labelled row of a section of the Calcs tab.
    Stat,
    /// A configuration option.
    Config,
    /// An entry of a category of the database.
    Database(DatabaseCategory),
}

impl SwitcherGroup {
    /// The header of the group in the list.
    #[must_use]
    pub fn label(self) -> SharedString {
        let label = match self {
            Self::Command => "Commands",
            Self::Page => "Pages",
            Self::Window => "Windows",
            Self::Build => "Saved Builds",
            Self::Loadout => "Loadouts",
            Self::Skill => "Socket Groups",
            Self::Item => "Items",
            Self::Passive => "Passives",
            Self::Stat => "Calcs Stats",
            Self::Config => "Configuration",
            Self::Database(category) => return format!("Database: {}", category.label()).into(),
        };
        label.into()
    }

    /// The `is:` flag of the group.
    #[must_use]
    pub const fn flag(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Page => "page",
            Self::Window => "window",
            Self::Build => "build",
            Self::Loadout => "loadout",
            Self::Skill => "skill",
            Self::Item => "item",
            Self::Passive => "passive",
            Self::Stat => "stat",
            Self::Config => "config",
            Self::Database(_) => "database",
        }
    }

    /// Whether `page` is about the rows of the group.
    fn is_of(self, page: Page) -> bool {
        matches!(
            (self, page),
            (Self::Build, Page::Builds)
                | (Self::Skill, Page::Tab(TabId::Skills))
                | (Self::Item, Page::Tab(TabId::Items))
                | (Self::Passive, Page::Tab(TabId::Tree))
                | (Self::Stat, Page::Tab(TabId::Calcs))
                | (Self::Config, Page::Tab(TabId::Configuration))
                | (Self::Database(_), Page::Database)
        )
    }
}

/// What a row does when the user runs it.
#[derive(Debug)]
pub enum SwitcherTarget {
    /// Dispatch the action where the focus was before the switcher opened.
    Action(Box<dyn Action>),
    /// Open the page.
    Page(Page),
    /// Bring the window to the front.
    Window(AnyWindowHandle),
    /// Open the saved build at the path, in this window or a new one.
    Build(String),
    /// Switch to the sets of the loadout.
    Loadout(LoadoutSelection),
    /// Select the socket group at the index in the Skills tab.
    SkillGroup(usize),
    /// Show the build item with the ID as the display item of the Items tab.
    Item(u32),
    /// Center the passive tree on the node with the ID.
    Node(u32),
    /// Scroll the Calcs tab to the stat and outline it for a moment.
    Stat(CalcStat),
    /// Switch to the game, as the game rail does.
    Game(Game),
    /// Show the configuration option in the Config tab.
    ConfigOption {
        /// The option ID.
        id: String,
        /// The option label, which the search of the tab gets.
        label: String,
    },
    /// Show the entry of the active game on the Database page.
    Database(EntryId),
}

impl Clone for SwitcherTarget {
    fn clone(&self) -> Self {
        match self {
            Self::Action(action) => Self::Action(action.boxed_clone()),
            Self::Page(page) => Self::Page(*page),
            Self::Window(window) => Self::Window(*window),
            Self::Build(path) => Self::Build(path.clone()),
            Self::Loadout(selection) => Self::Loadout(*selection),
            Self::SkillGroup(index) => Self::SkillGroup(*index),
            Self::Item(id) => Self::Item(*id),
            Self::Node(id) => Self::Node(*id),
            Self::Stat(stat) => Self::Stat(stat.clone()),
            Self::Game(game) => Self::Game(*game),
            Self::ConfigOption { id, label } => Self::ConfigOption {
                id: id.clone(),
                label: label.clone(),
            },
            Self::Database(id) => Self::Database(id.clone()),
        }
    }
}

/// One row of the switcher.
#[derive(Debug, Clone)]
pub struct SwitcherRow {
    /// The key of the row in the recent list, the same in every window.
    pub key: SharedString,
    /// The name of the row.
    pub title: SharedString,
    /// The description of the row.
    pub detail: Option<SharedString>,
    /// The keyboard shortcut of the row.
    pub keys: Option<SharedString>,
    /// The picture of the row.
    pub art: Option<Arc<EntryArt>>,
    /// The kind of the row.
    pub group: SwitcherGroup,
    /// What the row does.
    pub target: SwitcherTarget,
}

impl SwitcherRow {
    /// The row that opens `page`.
    #[must_use]
    pub fn page(page: Page) -> Self {
        Self {
            key: format!("page:{page:?}").into(),
            title: page.label().into(),
            detail: None,
            keys: page.shortcut(),
            art: None,
            group: SwitcherGroup::Page,
            target: SwitcherTarget::Page(page),
        }
    }
}

impl Subject for SwitcherRow {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        let title = || test.matches(&self.title);
        // The database is too large for matches in the details.
        let detail = || !is_database(self) && self.detail.as_ref().is_some_and(|d| test.matches(d));
        match field {
            Some("title") => title(),
            Some("detail") => detail(),
            _ => title() || detail(),
        }
    }

    /// Only the title can be close: a detail is a sentence, which is close to too many words.
    fn line_distance(&self, field: Option<&'static str>, test: &LineTest) -> Option<u32> {
        if self.any_line(field, test) {
            return Some(0);
        }
        (field != Some("detail"))
            .then(|| test.distance(&self.title))
            .flatten()
    }

    fn has_flag(&self, flag: &'static str) -> bool {
        self.group.flag() == flag
    }
}

/// The keys of the rows that the user ran in this process, the latest first. Every window shares
/// them; a restart forgets them.
#[derive(Default)]
pub struct RecentRows(Vec<SharedString>);

impl Global for RecentRows {}

impl RecentRows {
    /// Puts `key` first.
    pub fn record(key: SharedString, cx: &mut App) {
        let recent = &mut cx.default_global::<Self>().0;
        recent.retain(|k| *k != key);
        recent.insert(0, key);
        recent.truncate(RECENT_LIMIT);
    }

    /// The keys, the latest first.
    #[must_use]
    pub fn keys(cx: &App) -> Vec<SharedString> {
        cx.try_global::<Self>()
            .map_or_else(Vec::new, |recent| recent.0.clone())
    }
}

/// The indices of the rows that match `text`, the best first: a title that is the text, then a
/// title that starts with it, then a title word that starts with it, then other matches. The rows
/// whose title is only close to the text (skipped letters or typing errors) come after them, the
/// closest first. Within each rank, the rows of `page` come first, then the recent rows, then the
/// rows in their order.
///
/// The database has far more rows than the app and the build, so only the best rows of each
/// category match, and none without a search or, when only close, below an exact match. Away from
/// its page, an entry with another name than the text goes one rank down.
#[must_use]
pub(super) fn ranked(
    rows: &[SwitcherRow],
    text: &str,
    page: Option<Page>,
    recent: &[SharedString],
) -> Vec<usize> {
    let query = SearchQuery::parse_with(text, &SYNTAX);
    let needle = free_text(text);
    let mut matches: Vec<(u32, u8, bool, usize, usize)> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| !(query.is_empty() && is_database(row)))
        .filter_map(|(index, row)| {
            let distance = query.distance(row)?;
            let on_page = page.is_some_and(|page| row.group.is_of(page));
            let title_rank = title_rank(&row.title, &needle);
            let is_below = is_database(row) && !on_page && title_rank > 0;
            let recency = recent
                .iter()
                .position(|key| *key == row.key)
                .unwrap_or(usize::MAX);
            let rank = title_rank + u8::from(is_below);
            Some((distance, rank, !on_page, recency, index))
        })
        .collect();
    matches.sort_unstable();
    let has_exact = matches.first().is_some_and(|(distance, ..)| *distance == 0);
    let mut shown: HashMap<DatabaseCategory, usize> = HashMap::new();
    matches
        .into_iter()
        .filter(|&(distance, .., index)| match rows[index].group {
            SwitcherGroup::Database(category) => {
                let count = shown.entry(category).or_default();
                *count += 1;
                *count <= DATABASE_LIMIT && (distance == 0 || !has_exact)
            }
            _ => true,
        })
        .map(|(.., index)| index)
        .collect()
}

pub(super) const fn is_database(row: &SwitcherRow) -> bool {
    matches!(row.group, SwitcherGroup::Database(_))
}

/// The words of `text` that a title can have: without quotes, other fields, flags, and exclusions.
fn free_text(text: &str) -> String {
    text.split_whitespace()
        .map(|word| word.strip_prefix("title:").unwrap_or(word))
        .filter(|word| !word.starts_with(['-', '!']))
        .map(|word| word.trim_matches('"'))
        .filter(|word| !word.is_empty() && !word.contains(':'))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn title_rank(title: &str, needle: &str) -> u8 {
    let title = title.to_lowercase();
    if title == needle {
        0
    } else if title.starts_with(needle) {
        1
    } else if title
        .split_whitespace()
        .any(|word| word.starts_with(needle))
    {
        2
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use gpui::SharedString;
    use pob_session::database::{DatabaseCategory, EntryId};

    use super::{DATABASE_LIMIT, SwitcherGroup, SwitcherRow, SwitcherTarget, ranked};
    use crate::actions::Save;
    use crate::rail::Page;
    use crate::tabs::TabId;

    fn command(title: &'static str, detail: &'static str) -> SwitcherRow {
        SwitcherRow {
            key: title.into(),
            title: title.into(),
            detail: Some(detail.into()),
            keys: None,
            art: None,
            group: SwitcherGroup::Command,
            target: SwitcherTarget::Action(Box::new(Save)),
        }
    }

    fn titles(rows: &[SwitcherRow], order: &[usize]) -> Vec<String> {
        order
            .iter()
            .filter_map(|&index| rows.get(index).map(|row| row.title.to_string()))
            .collect()
    }

    fn rows() -> Vec<SwitcherRow> {
        vec![
            command("Close Build", "Close the active build."),
            command("Save As", "Save the active document under a new name."),
            command("Save", "Save the active build."),
            SwitcherRow::page(Page::Tab(TabId::Tree)),
            SwitcherRow::page(Page::Tab(TabId::Calcs)),
        ]
    }

    #[test]
    fn an_equal_title_then_a_title_that_starts_with_the_text_comes_first() {
        let rows = rows();
        assert_eq!(
            titles(&rows, &ranked(&rows, "save", None, &[])),
            ["Save", "Save As"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "sa", None, &[])),
            ["Save As", "Save"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "is:command save", None, &[])),
            ["Save", "Save As"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "build", None, &[]))[0],
            "Close Build"
        );
    }

    #[test]
    fn recent_rows_come_first_within_a_rank() {
        let rows = rows();
        let recent: [SharedString; 1] = ["Save".into()];
        assert_eq!(
            titles(&rows, &ranked(&rows, "sa", None, &recent)),
            ["Save", "Save As"]
        );
        assert_eq!(titles(&rows, &ranked(&rows, "", None, &recent))[0], "Save");
    }

    #[test]
    fn a_group_flag_keeps_only_its_rows() {
        let rows = rows();
        assert_eq!(
            titles(&rows, &ranked(&rows, "is:page", None, &[])),
            ["Tree", "Calcs"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "-is:command c", None, &[])),
            ["Calcs"]
        );
    }

    #[test]
    fn a_close_title_comes_after_the_matches() {
        let rows = rows();
        let shown = |text: &str| titles(&rows, &ranked(&rows, text, None, &[]));
        assert_eq!(shown("clsbd"), ["Close Build"]);
        assert_eq!(shown("clacs"), ["Calcs"]);
        assert_eq!(shown("is:page clacs"), ["Calcs"]);
        assert_eq!(shown("sa"), ["Save As", "Save"]);
        // "active" is in the detail of the first two, and close to no title.
        assert_eq!(shown("sabe active"), ["Save As", "Save"]);
    }

    #[test]
    fn quotes_and_exclusions_need_the_exact_text() {
        let rows = rows();
        let shown = |text: &str| titles(&rows, &ranked(&rows, text, None, &[]));
        assert_eq!(shown("\"clacs\""), Vec::<String>::new());
        assert_eq!(shown("is:page -clacs"), ["Tree", "Calcs"]);
    }

    #[test]
    fn the_search_reads_the_detail() {
        let rows = rows();
        assert_eq!(
            titles(&rows, &ranked(&rows, "document", None, &[])),
            ["Save As"]
        );
        assert_eq!(
            ranked(&rows, "title:document", None, &[]),
            Vec::<usize>::new()
        );
    }

    fn entry(category: DatabaseCategory, title: &str) -> SwitcherRow {
        SwitcherRow {
            key: title.to_owned().into(),
            title: title.to_owned().into(),
            detail: Some("Tree, active".into()),
            keys: None,
            art: None,
            group: SwitcherGroup::Database(category),
            target: SwitcherTarget::Database(EntryId {
                category,
                key: title.to_owned(),
            }),
        }
    }

    fn rows_with_database() -> Vec<SwitcherRow> {
        let mut rows = rows();
        rows.extend([
            entry(DatabaseCategory::Gems, "Saving Grace"),
            entry(DatabaseCategory::Gems, "Calcs"),
            entry(DatabaseCategory::Uniques, "Tremor Rod"),
        ]);
        rows
    }

    #[test]
    fn the_database_matches_by_name_after_the_rows_of_the_app() {
        let rows = rows_with_database();
        let shown = |text: &str| titles(&rows, &ranked(&rows, text, None, &[]));
        assert_eq!(shown("sa"), ["Save As", "Save", "Saving Grace"]);
        // The detail of each entry has "tree".
        assert_eq!(shown("tr"), ["Tree", "Tremor Rod"]);
        assert_eq!(shown("tremor"), ["Tremor Rod"]);
        assert_eq!(shown(""), titles(&rows, &[0, 1, 2, 3, 4]));
        assert_eq!(
            shown("is:database"),
            ["Saving Grace", "Calcs", "Tremor Rod"]
        );
    }

    #[test]
    fn a_close_entry_shows_only_without_an_exact_match() {
        let rows = rows_with_database();
        let shown = |text: &str| titles(&rows, &ranked(&rows, text, None, &[]));
        assert_eq!(shown("termor"), ["Tremor Rod"]);
        // "Saving Grace" is close to "save".
        assert_eq!(shown("save"), ["Save", "Save As"]);
    }

    #[test]
    fn a_category_shows_its_best_entries() {
        let mut rows: Vec<SwitcherRow> = (0..10)
            .map(|index| entry(DatabaseCategory::Gems, &format!("Trap {index}")))
            .collect();
        rows.push(entry(DatabaseCategory::Gems, "Trap"));
        rows.push(entry(DatabaseCategory::Uniques, "Trap Belt"));
        for text in [
            "trap",
            "\"trap\"",
            "title:trap",
            "title:\"trap\"",
            "is:database trap",
        ] {
            let shown = titles(&rows, &ranked(&rows, text, None, &[]));
            assert_eq!(shown.len(), DATABASE_LIMIT + 1, "{text}");
            assert_eq!(shown[0], "Trap", "{text}");
            assert_eq!(shown[DATABASE_LIMIT], "Trap Belt", "{text}");
        }
    }

    #[test]
    fn the_rows_of_the_page_come_first_within_a_rank() {
        let rows = rows_with_database();
        let shown = |text: &str, page| titles(&rows, &ranked(&rows, text, Some(page), &[]));
        assert_eq!(shown("sa", Page::Database)[0], "Saving Grace");
        assert_eq!(shown("sa", Page::Tab(TabId::Items))[0], "Save As");
        // The page does not hide a better match.
        assert_eq!(shown("save", Page::Database)[0], "Save");
        let recent = [SharedString::from("Save")];
        assert_eq!(
            titles(&rows, &ranked(&rows, "sa", Some(Page::Database), &recent)),
            ["Saving Grace", "Save", "Save As"]
        );
    }
}
