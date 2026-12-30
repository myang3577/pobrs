//! The rows of the quick switcher, their search, and their order.

use gpui::{Action, AnyWindowHandle, App, Global, SharedString};
use pob_build::LoadoutSelection;
use pob_core::Game;
use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};

use super::objects::CalcStat;
use crate::rail::Page;

/// The most rows that the recent list of the process keeps.
const RECENT_LIMIT: usize = 20;

/// The fields and the flags of the switcher search. Each group has an `is:` flag.
const SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["title", "detail"],
    flags: &[
        "command", "page", "window", "build", "loadout", "skill", "item", "passive", "stat",
        "config",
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
}

impl SwitcherGroup {
    /// The header of the group in the list.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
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
        }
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
        }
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
            group: SwitcherGroup::Page,
            target: SwitcherTarget::Page(page),
        }
    }
}

impl Subject for SwitcherRow {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        let title = || test.matches(&self.title);
        let detail = || self.detail.as_ref().is_some_and(|d| test.matches(d));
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
/// closest first. Recent rows come first within each rank, then the rows in their order.
#[must_use]
pub(super) fn ranked(rows: &[SwitcherRow], text: &str, recent: &[SharedString]) -> Vec<usize> {
    let query = SearchQuery::parse_with(text, &SYNTAX);
    let needle = free_text(text);
    let mut matches: Vec<(u32, u8, usize, usize)> = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let distance = query.distance(row)?;
            let recency = recent
                .iter()
                .position(|key| *key == row.key)
                .unwrap_or(usize::MAX);
            Some((distance, title_rank(&row.title, &needle), recency, index))
        })
        .collect();
    matches.sort_unstable();
    matches.into_iter().map(|(.., index)| index).collect()
}

/// The words of `text` without fields, flags, and exclusions, which only filter.
fn free_text(text: &str) -> String {
    text.split_whitespace()
        .filter(|word| !word.contains(':') && !word.starts_with(['-', '!']))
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

    use super::{SwitcherGroup, SwitcherRow, SwitcherTarget, ranked};
    use crate::actions::Save;
    use crate::rail::Page;
    use crate::tabs::TabId;

    fn command(title: &'static str, detail: &'static str) -> SwitcherRow {
        SwitcherRow {
            key: title.into(),
            title: title.into(),
            detail: Some(detail.into()),
            keys: None,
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
            titles(&rows, &ranked(&rows, "save", &[])),
            ["Save", "Save As"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "sa", &[])),
            ["Save As", "Save"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "is:command save", &[])),
            ["Save", "Save As"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "build", &[]))[0],
            "Close Build"
        );
    }

    #[test]
    fn recent_rows_come_first_within_a_rank() {
        let rows = rows();
        let recent: [SharedString; 1] = ["Save".into()];
        assert_eq!(
            titles(&rows, &ranked(&rows, "sa", &recent)),
            ["Save", "Save As"]
        );
        assert_eq!(titles(&rows, &ranked(&rows, "", &recent))[0], "Save");
    }

    #[test]
    fn a_group_flag_keeps_only_its_rows() {
        let rows = rows();
        assert_eq!(
            titles(&rows, &ranked(&rows, "is:page", &[])),
            ["Tree", "Calcs"]
        );
        assert_eq!(
            titles(&rows, &ranked(&rows, "-is:command c", &[])),
            ["Calcs"]
        );
    }

    #[test]
    fn a_close_title_comes_after_the_matches() {
        let rows = rows();
        let shown = |text: &str| titles(&rows, &ranked(&rows, text, &[]));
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
        let shown = |text: &str| titles(&rows, &ranked(&rows, text, &[]));
        assert_eq!(shown("\"clacs\""), Vec::<String>::new());
        assert_eq!(shown("is:page -clacs"), ["Tree", "Calcs"]);
    }

    #[test]
    fn the_search_reads_the_detail() {
        let rows = rows();
        assert_eq!(titles(&rows, &ranked(&rows, "document", &[])), ["Save As"]);
        assert_eq!(ranked(&rows, "title:document", &[]), Vec::<usize>::new());
    }
}
