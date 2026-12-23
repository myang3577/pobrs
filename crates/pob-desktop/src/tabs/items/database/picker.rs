//! One item database (upstream `ItemDBControl`): the filter rows, the search, and the listed
//! items, sorted by name or by the change of a stat.

use gpui::{AppContext, Context, Entity, Point, ScrollHandle, SharedString, Subscription, Window};
use pob_core::Game;
use pob_session::views::items::database::{
    CatalogItem, CharacterLimits, DatabaseFilters, DatabaseKind, RequirementFilter, SearchMode,
    SourceFilter, filter_items, league_options, slot_filters_for_game, sort_by_change,
    sources_for_game, type_options,
};
use rubigo::{TextInput, TextInputEvent};
use std::collections::HashMap;

use super::super::hover::BoundsCell;
use super::super::select::choice::{self, Choice};
use super::DatabaseBrowser;
use crate::tabs::tree::toolbar::power_stats::item_sort_stats;

/// The filter drop-downs of a database.
pub(super) struct FilterControls {
    pub(super) slot: Choice<String>,
    pub(super) item_type: Choice<String>,
    pub(super) sort: Choice<String>,
    pub(super) league: Choice<String>,
    pub(super) requirement: Choice<RequirementFilter>,
    pub(super) source: Choice<SourceFilter>,
    pub(super) mode: Choice<SearchMode>,
    pub(super) search: Entity<TextInput>,
}

/// The state of one database.
pub(super) struct Picker {
    pub(super) kind: DatabaseKind,
    pub(super) filters: DatabaseFilters,
    /// The stat that sorts the items. Empty sorts them by name.
    pub(super) sort_stat: String,
    pub(super) controls: FilterControls,
    /// The indices of the filtered and sorted items in the list.
    pub(super) rows: Vec<usize>,
    /// The changes of the sort stat by item text, and the build revision and stat they are for.
    pub(super) changes: HashMap<String, Option<f64>>,
    pub(super) changes_key: (u64, String),
    pub(super) sort_error: Option<String>,
    pub(super) selected: Option<String>,
    pub(super) list_bounds: BoundsCell,
    pub(super) scroll: ScrollHandle,
}

fn named(first: &str, values: impl IntoIterator<Item = String>) -> Vec<(String, String)> {
    std::iter::once((first.to_owned(), String::new()))
        .chain(values.into_iter().map(|value| (value.clone(), value)))
        .collect()
}

/// A filter drop-down of database `kind`: `field` finds it in the picker, and `apply` sets the
/// chosen value.
fn filter_choice<T: Clone + PartialEq + 'static>(
    (kind, id, label): (DatabaseKind, String, String),
    field: fn(&Picker) -> &Choice<T>,
    apply: fn(&mut Picker, T),
    subs: &mut Vec<Subscription>,
    cx: &mut Context<DatabaseBrowser>,
) -> Choice<T> {
    let (choice, sub) = Choice::new(
        choice::select(SharedString::from(id), label, cx),
        move |browser: &DatabaseBrowser| browser.pickers.get(&kind).map(field),
        move |browser: &mut DatabaseBrowser, value, cx| {
            if let Some(picker) = browser.pickers.get_mut(&kind) {
                apply(picker, value);
                picker.scroll.set_offset(Point::default());
            }
            browser.refilter(kind, cx);
        },
        cx,
    );
    subs.push(sub);
    choice
}

impl Picker {
    pub(super) fn new(
        kind: DatabaseKind,
        window: &mut Window,
        cx: &mut Context<DatabaseBrowser>,
    ) -> (Self, Vec<Subscription>) {
        let noun = kind.noun();
        let mut subs = Vec::new();
        let make = |id: &str, label: String| (kind, format!("db-{noun}-{id}"), label);
        let slot = filter_choice(
            make("slot", format!("{noun} slot")),
            |p| &p.controls.slot,
            |p, v| p.filters.slot = v,
            &mut subs,
            cx,
        );
        let item_type = filter_choice(
            make("type", format!("{noun} item type")),
            |p| &p.controls.item_type,
            |p, v| p.filters.item_type = v,
            &mut subs,
            cx,
        );
        let sort = filter_choice(
            make("sort", "Unique sort stat".to_owned()),
            |p| &p.controls.sort,
            |p, v| p.sort_stat = v,
            &mut subs,
            cx,
        );
        let league = filter_choice(
            make("league", "Unique league".to_owned()),
            |p| &p.controls.league,
            |p, v| p.filters.league = v,
            &mut subs,
            cx,
        );
        let requirement = filter_choice(
            make("requirement", "Unique requirements".to_owned()),
            |p| &p.controls.requirement,
            |p, v| p.filters.requirement = v,
            &mut subs,
            cx,
        );
        let source = filter_choice(
            make("source", "Unique source".to_owned()),
            |p| &p.controls.source,
            |p, v| p.filters.source = v,
            &mut subs,
            cx,
        );
        let mode = filter_choice(
            make("mode", format!("{noun} search mode")),
            |p| &p.controls.mode,
            |p, v| p.filters.search_mode = v,
            &mut subs,
            cx,
        );
        let search =
            cx.new(|cx| TextInput::search(window, cx).aria_label(format!("{noun} search")));
        subs.push(cx.subscribe(
            &search,
            move |browser, input, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Change) {
                    let text = input.read(cx).text().to_string();
                    if let Some(p) = browser.pickers.get_mut(&kind) {
                        p.filters.query = text;
                        p.scroll.set_offset(Point::default());
                    }
                    browser.refilter(kind, cx);
                }
            },
        ));
        (
            Self {
                kind,
                filters: DatabaseFilters::default(),
                sort_stat: String::new(),
                controls: FilterControls {
                    slot,
                    item_type,
                    sort,
                    league,
                    requirement,
                    source,
                    mode,
                    search,
                },
                rows: Vec::new(),
                changes: HashMap::new(),
                changes_key: (0, String::new()),
                sort_error: None,
                selected: None,
                list_bounds: BoundsCell::default(),
                scroll: ScrollHandle::new(),
            },
            subs,
        )
    }

    /// The stat that sorts the items: only the uniques sort by a stat.
    pub(super) fn effective_sort(&self) -> &str {
        if self.kind == DatabaseKind::Unique {
            &self.sort_stat
        } else {
            ""
        }
    }

    /// Whether the ranking still calculates changes of the shown items.
    pub(super) fn sorting(&self, items: &[CatalogItem]) -> bool {
        !self.effective_sort().is_empty()
            && self.sort_error.is_none()
            && self
                .rows
                .iter()
                .any(|&row| !self.changes.contains_key(&items[row].raw))
    }

    /// Filters and sorts `items`, and shows the options of the filters.
    pub(super) fn refresh(
        &mut self,
        game: Game,
        items: &[CatalogItem],
        limits: &CharacterLimits,
        cx: &mut gpui::App,
    ) {
        let owned = items;
        let index: HashMap<&str, usize> = items
            .iter()
            .enumerate()
            .map(|(at, item)| (item.raw.as_str(), at))
            .collect();
        let mut sorted = filter_items(items, &self.filters, limits, game);
        sort_by_change(&mut sorted, &self.changes);
        self.rows = sorted
            .into_iter()
            .filter_map(|row| index.get(row.raw.as_str()).copied())
            .collect();
        let c = &mut self.controls;
        let charms = (game == Game::Poe2 && self.kind == DatabaseKind::Unique).then_some("Charm");
        let slots = slot_filters_for_game(game)
            .iter()
            .copied()
            .chain(charms)
            .map(str::to_owned);
        c.slot.set(
            named("Any slot", slots),
            Some(&self.filters.slot),
            false,
            cx,
        );
        c.item_type.set(
            named("Any type", type_options(owned)),
            Some(&self.filters.item_type),
            false,
            cx,
        );
        let sorts = std::iter::once(("Sort by Name".to_owned(), String::new())).chain(
            item_sort_stats(game)
                .into_iter()
                .map(|(label, stat)| (format!("Sort by {label}"), stat.to_owned())),
        );
        c.sort
            .set(sorts.collect(), Some(&self.sort_stat), false, cx);
        c.league.set(
            named("Any league", league_options(owned)),
            Some(&self.filters.league),
            false,
            cx,
        );
        let requirements = RequirementFilter::ALL.map(|r| (r.label().to_owned(), r));
        c.requirement.set(
            requirements.to_vec(),
            Some(&self.filters.requirement),
            false,
            cx,
        );
        let sources = sources_for_game(game)
            .iter()
            .map(|source| (source.label().to_owned(), *source))
            .collect();
        c.source.set(sources, Some(&self.filters.source), false, cx);
        let modes = SearchMode::ALL.map(|m| (m.label().to_owned(), m));
        c.mode
            .set(modes.to_vec(), Some(&self.filters.search_mode), false, cx);
    }
}
