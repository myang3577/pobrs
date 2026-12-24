//! The source, the search, the sort, and the filters of the upgrades.

use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Window};
use pob_core::Game;
use pob_session::views::items::database::upgrades::{DAMAGE_STAT, HIT_POOL_STAT, UpgradeSource};
use pob_session::views::items::database::{
    DatabaseFilters, RequirementFilter, SearchMode, SourceFilter, slot_filters_for_game,
    sources_for_game,
};
use rubigo::{TextInput, TextInputEvent};

use super::super::select::choice::{self, Choice};
use super::UpgradeBrowser;
use crate::tabs::tree::toolbar::power_stats::item_sort_stats;

/// The slots whose items the list shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum SlotFilter {
    /// The selected slot of the page.
    #[default]
    Selected,
    /// Every slot.
    Any,
    /// The slots with this name of the database filters.
    Named(String),
}

/// What sorts the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpgradeSort {
    /// The names of the items.
    Name,
    /// The change of this stat, the largest gain first.
    Stat(String),
}

impl Default for UpgradeSort {
    fn default() -> Self {
        Self::Stat(DAMAGE_STAT.to_owned())
    }
}

/// The filters of the list.
#[derive(Default)]
pub(super) struct UpgradeFilters {
    /// The chosen source.
    pub(super) from: UpgradeSource,
    pub(super) slot: SlotFilter,
    pub(super) sort: UpgradeSort,
    pub(super) item: DatabaseFilters,
}

impl UpgradeFilters {
    /// How many filters of the filter panel are on.
    pub(super) fn active(&self) -> usize {
        let default = DatabaseFilters::default();
        [
            self.slot != SlotFilter::Selected,
            self.item.item_type != default.item_type,
            self.item.league != default.league,
            self.item.requirement != default.requirement,
            self.item.source != default.source,
            self.item.search_mode != default.search_mode,
        ]
        .into_iter()
        .filter(|on| *on)
        .count()
    }

    /// Turns the filters of the filter panel off.
    pub(super) fn clear(&mut self) {
        self.slot = SlotFilter::Selected;
        self.item = DatabaseFilters {
            query: std::mem::take(&mut self.item.query),
            ..DatabaseFilters::default()
        };
    }
}

/// The controls of the filters.
pub(super) struct FilterControls {
    /// Whether the filter panel shows.
    pub(super) open: bool,
    pub(super) from: Choice<UpgradeSource>,
    pub(super) slot: Choice<SlotFilter>,
    pub(super) item_type: Choice<String>,
    pub(super) league: Choice<String>,
    pub(super) requirement: Choice<RequirementFilter>,
    pub(super) source: Choice<SourceFilter>,
    pub(super) mode: Choice<SearchMode>,
    pub(super) sort: Choice<UpgradeSort>,
    pub(super) search: Entity<TextInput>,
}

fn named(first: &str, values: impl IntoIterator<Item = String>) -> Vec<(String, String)> {
    std::iter::once((first.to_owned(), String::new()))
        .chain(values.into_iter().map(|value| (value.clone(), value)))
        .collect()
}

/// A drop-down: `field` finds it in the controls, and `apply` sets the chosen value.
fn filter_choice<T: Clone + PartialEq + 'static>(
    (id, label): (&'static str, &'static str),
    field: fn(&FilterControls) -> &Choice<T>,
    apply: fn(&mut UpgradeFilters, T),
    subs: &mut Vec<Subscription>,
    cx: &mut Context<UpgradeBrowser>,
) -> Choice<T> {
    let (choice, sub) = Choice::new(
        choice::select(SharedString::from(id), label, cx),
        move |browser: &UpgradeBrowser| Some(field(&browser.controls)),
        move |browser: &mut UpgradeBrowser, value, cx| {
            apply(&mut browser.filters, value);
            browser.on_filter_change(cx);
        },
        cx,
    );
    subs.push(sub);
    choice
}

impl FilterControls {
    pub(super) fn new(
        window: &mut Window,
        subs: &mut Vec<Subscription>,
        cx: &mut Context<UpgradeBrowser>,
    ) -> Self {
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Search items")
                .aria_label("Search the names and the modifiers of the items")
        });
        subs.push(
            cx.subscribe(&search, |browser, input, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Change) {
                    browser.filters.item.query = input.read(cx).text().to_string();
                    browser.on_filter_change(cx);
                }
            }),
        );
        Self {
            open: false,
            from: filter_choice(
                ("upgrade-from", "Show items from"),
                |c| &c.from,
                |f, v| f.from = v,
                subs,
                cx,
            ),
            slot: filter_choice(
                ("upgrade-slot", "Slot"),
                |c| &c.slot,
                |f, v| f.slot = v,
                subs,
                cx,
            ),
            item_type: filter_choice(
                ("upgrade-type", "Item type"),
                |c| &c.item_type,
                |f, v| f.item.item_type = v,
                subs,
                cx,
            ),
            league: filter_choice(
                ("upgrade-league", "League"),
                |c| &c.league,
                |f, v| f.item.league = v,
                subs,
                cx,
            ),
            requirement: filter_choice(
                ("upgrade-requirement", "Requirements"),
                |c| &c.requirement,
                |f, v| f.item.requirement = v,
                subs,
                cx,
            ),
            source: filter_choice(
                ("upgrade-source", "Source"),
                |c| &c.source,
                |f, v| f.item.source = v,
                subs,
                cx,
            ),
            mode: filter_choice(
                ("upgrade-mode", "Search in"),
                |c| &c.mode,
                |f, v| f.item.search_mode = v,
                subs,
                cx,
            ),
            sort: filter_choice(
                ("upgrade-sort", "Sort"),
                |c| &c.sort,
                |f, v| f.sort = v,
                subs,
                cx,
            ),
            search,
        }
    }

    /// Shows the options for a build of `game` with the item types `types` and the leagues
    /// `leagues`, and the choices of `filters`. `selected` is the name of the selected slot.
    pub(super) fn refresh(
        &mut self,
        game: Game,
        filters: &UpgradeFilters,
        selected: Option<&str>,
        (types, leagues): (Vec<String>, Vec<String>),
        cx: &mut App,
    ) {
        let from = UpgradeSource::CHOICES.map(|source| (source.label().to_owned(), source));
        self.from.set(from.to_vec(), Some(&filters.from), false, cx);
        let own = selected.map_or_else(
            || "Selected slot".to_owned(),
            |name| format!("Selected slot: {name}"),
        );
        let charms = (game == Game::Poe2).then_some("Charm");
        let slots = slot_filters_for_game(game).iter().copied().chain(charms);
        let slots = [
            (own, SlotFilter::Selected),
            ("Any slot".to_owned(), SlotFilter::Any),
        ]
        .into_iter()
        .chain(slots.map(|slot| (slot.to_owned(), SlotFilter::Named(slot.to_owned()))));
        self.slot
            .set(slots.collect(), Some(&filters.slot), false, cx);
        let item = &filters.item;
        self.item_type
            .set(named("Any type", types), Some(&item.item_type), false, cx);
        self.league
            .set(named("Any league", leagues), Some(&item.league), false, cx);
        let requirements = RequirementFilter::ALL.map(|r| (r.label().to_owned(), r));
        self.requirement
            .set(requirements.to_vec(), Some(&item.requirement), false, cx);
        let sources = sources_for_game(game)
            .iter()
            .map(|source| (source.label().to_owned(), *source))
            .collect();
        self.source.set(sources, Some(&item.source), false, cx);
        let modes = SearchMode::ALL.map(|m| (m.label().to_owned(), m));
        self.mode
            .set(modes.to_vec(), Some(&item.search_mode), false, cx);
        self.sort
            .set(sort_options(game), Some(&filters.sort), false, cx);
    }
}

/// The name of `stat` in the list, for example `Damage`.
pub(super) fn stat_label(game: Game, stat: &str) -> &'static str {
    match stat {
        DAMAGE_STAT => "Damage",
        HIT_POOL_STAT => "Hit pool",
        _ => item_sort_stats(game)
            .into_iter()
            .find(|(_, known)| *known == stat)
            .map_or("Stat", |(label, _)| label),
    }
}

fn sort_options(game: Game) -> Vec<(String, UpgradeSort)> {
    let stat = |stat: &str| {
        (
            stat_label(game, stat).to_owned(),
            UpgradeSort::Stat(stat.to_owned()),
        )
    };
    let others = item_sort_stats(game)
        .into_iter()
        .map(|(_, name)| name)
        .filter(|name| !matches!(*name, DAMAGE_STAT | HIT_POOL_STAT));
    [stat(DAMAGE_STAT), stat(HIT_POOL_STAT)]
        .into_iter()
        .chain([("Name".to_owned(), UpgradeSort::Name)])
        .chain(others.map(stat))
        .collect()
}
