//! The gem field of a row of the gem table: a closed drop-down with the icon and the name of the
//! gem, and an open list with a search, the change of damage of each gem, and the preview of the
//! highlighted gem.

mod list;
mod previews;
mod ranking;
mod render;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    Pixels, ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window, prelude::*,
};
use pob_build::GemOption;
use pob_core::build_xml::GemOptions;
use pob_session::views::skill_views::GemView;
use pob_session::views::skill_views::gem_search::{
    GemListScope, GemSort, GemVisibility, offered_gems, order_gems,
};
use rubigo::{TextInput, TextInputEvent};

use self::render::gem_card;
use super::previews::{LoadedChoicePreview, LoadedGemTooltip, SharedGemCatalog};
use crate::session::{OwnedGemPick, SessionController};
use crate::widgets::keywords::{TooltipCard, TooltipLock};
use ranking::GemRankingState;

/// Rows that Page Up and Page Down move.
const PAGE_ROWS: isize = 8;

/// Whether the pointer or the open list is on a gem box, which highlights the gems that support its
/// gem or that its gem supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GemBoxActive(pub(crate) bool);

/// Frozen closed gem tooltip payload and anchor position while Alt locks it in place.
#[derive(Clone)]
pub(super) struct LockedGemTooltip {
    /// The group and the row of the gem.
    pub(super) socket: (usize, usize),
    /// The gem box, which places the tooltip.
    pub(super) bounds: Bounds<Pixels>,
    pub(super) name_spec: String,
    pub(super) loaded: Option<LoadedGemTooltip>,
}

impl TooltipCard for LockedGemTooltip {
    fn id(&self) -> String {
        let (group, gem) = self.socket;
        format!("gem-{group}-{gem}-{}", self.name_spec)
    }

    fn card(&self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        let loaded = self.loaded.as_ref()?;
        Some(gem_card(self.name_spec.clone(), Some(loaded)).into_any_element())
    }
}

/// The open list and its search field.
struct OpenList {
    input: Entity<TextInput>,
    query: String,
    _subscriptions: [Subscription; 2],
}

/// The gem field for one row of the gem table.
pub(crate) struct GemSelect {
    pub(super) session: Entity<SessionController>,
    pub(super) group_index: usize,
    pub(super) gem_index: usize,
    pub(super) current_gem: Option<GemView>,
    scope: GemListScope,
    pub(super) catalog: SharedGemCatalog,
    trigger_focus: FocusHandle,
    list_focus: FocusHandle,
    list: Option<OpenList>,
    pub(super) hovered_box: bool,
    /// The row that Enter picks and that shows its preview.
    highlighted: Option<usize>,
    /// The catalog indexes of the rows of the open list.
    filtered_indices: Vec<usize>,
    ranking: GemRankingState,
    scroll_handle: UniformListScrollHandle,
    box_bounds: Rc<Cell<Bounds<Pixels>>>,
    list_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) closed_tooltip: Option<LoadedGemTooltip>,
    pub(super) closed_tooltip_rev: u64,
    pub(super) closed_tooltip_task: Option<Task<()>>,
    pub(super) closed_lock: TooltipLock<LockedGemTooltip>,
    pub(super) choice_preview_id: Option<String>,
    pub(super) choice_preview: Option<LoadedChoicePreview>,
    pub(super) choice_preview_task: Option<Task<()>>,
}

impl EventEmitter<GemBoxActive> for GemSelect {}

impl GemSelect {
    /// Creates a new [`GemSelect`] for `(group_index, gem_index)`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        group_index: usize,
        gem_index: usize,
        cx: &Context<Self>,
    ) -> Self {
        Self {
            session,
            group_index,
            gem_index,
            current_gem: None,
            scope: GemListScope::SkillsFirst,
            catalog: SharedGemCatalog::default(),
            trigger_focus: cx.focus_handle().tab_stop(true),
            list_focus: cx.focus_handle(),
            list: None,
            hovered_box: false,
            highlighted: None,
            filtered_indices: Vec::new(),
            ranking: GemRankingState::default(),
            scroll_handle: UniformListScrollHandle::new(),
            box_bounds: Rc::default(),
            list_bounds: Rc::default(),
            closed_tooltip: None,
            closed_tooltip_rev: 0,
            closed_tooltip_task: None,
            closed_lock: TooltipLock::default(),
            choice_preview_id: None,
            choice_preview: None,
            choice_preview_task: None,
        }
    }

    /// Synchronizes the group, the gem, and the shared catalog from the parent row.
    pub(crate) fn sync(
        &mut self,
        group_index: usize,
        (gem, scope): (Option<GemView>, GemListScope),
        catalog: SharedGemCatalog,
        cx: &mut Context<Self>,
    ) {
        let rev = self.session.read(cx).build_revision();
        let group_changed = self.group_index != group_index;
        let gem_changed = self.current_gem != gem;
        let list_changed = !Arc::ptr_eq(&self.catalog, &catalog) || self.scope != scope;

        self.group_index = group_index;
        self.catalog = catalog;
        self.scope = scope;
        if self.closed_tooltip_rev != rev || group_changed || gem_changed {
            self.closed_tooltip = None;
            self.closed_tooltip_task = None;
            self.closed_tooltip_rev = rev;
            self.closed_lock.clear();
        }
        if gem_changed {
            self.current_gem = gem;
            let enabled = !self.is_disabled();
            self.trigger_focus = self.trigger_focus.clone().tab_stop(enabled);
        }
        if group_changed {
            self.hide_list(cx);
        }
        let ranking_key = self.current_ranking_key(cx);
        let ranking_stale =
            (self.is_open() || self.ranking.key.is_some()) && self.ranking.key != ranking_key;
        if ranking_stale {
            self.ranking.clear();
        }
        if self.is_open() && (list_changed || ranking_stale) {
            self.rebuild_filtered(cx);
            if ranking_stale {
                self.clear_choice_preview();
                self.start_ranking(cx);
                self.refresh_choice_preview(cx);
            }
            cx.notify();
        }
    }

    pub(super) fn is_disabled(&self) -> bool {
        self.current_gem.as_ref().is_some_and(|g| g.is_granted)
    }

    /// Whether the list shows.
    pub(crate) const fn is_open(&self) -> bool {
        self.list.is_some()
    }

    /// Opens the list and moves the focus to its search field.
    pub(crate) fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_disabled() || self.is_open() {
            return;
        }
        let hint = self.scope.search_hint();
        // Tab closes the list, so the field is not a tab stop itself.
        let input = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder(hint)
                .tab_stop(false)
        });
        let focus = input.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&input, window, |this, _, event, window, cx| {
                this.on_search_event(*event, window, cx);
            }),
            cx.on_focus_out(&self.list_focus, window, |this, _, window, cx| {
                this.on_list_focus_out(window, cx);
            }),
        ];
        self.list = Some(OpenList {
            input,
            query: String::new(),
            _subscriptions: subscriptions,
        });
        window.focus(&focus, cx);
        self.rebuild_filtered(cx);
        self.highlight_default(cx);
        self.start_ranking(cx);
        self.refresh_choice_preview(cx);
        cx.emit(GemBoxActive(true));
        cx.notify();
    }

    /// Closes the list and gives the focus back to the closed field.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open() {
            window.focus(&self.trigger_focus, cx);
            self.hide_list(cx);
        }
    }

    fn hide_list(&mut self, cx: &mut Context<Self>) {
        if self.list.take().is_none() {
            return;
        }
        self.highlighted = None;
        self.ranking.clear();
        self.clear_choice_preview();
        cx.emit(GemBoxActive(self.hovered_box));
        cx.notify();
    }

    fn on_list_focus_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(list) = &self.list else {
            return;
        };
        if window.focused(cx).is_some() {
            self.hide_list(cx);
        } else {
            // The search field drops the focus on a click in the list outside the field, such as
            // on the scrollbar.
            window.focus(&list.input.focus_handle(cx), cx);
        }
    }

    /// The typed search. Empty while the list is closed.
    fn query(&self) -> &str {
        self.list.as_ref().map_or("", |list| list.query.as_str())
    }

    fn searches(&self) -> bool {
        !self.query().trim().is_empty()
    }

    /// Highlights the default row when no search is typed: the chosen gem of a filled slot, or the
    /// first row of an empty support slot once its ranking has arrived.
    pub(super) fn highlight_default(&mut self, cx: &mut Context<Self>) {
        if self.current_gem.is_some() {
            self.highlighted = self
                .filtered_indices
                .iter()
                .position(|&index| self.is_current(&self.catalog[index]));
            let row = self.highlighted.unwrap_or(0);
            self.scroll_handle
                .scroll_to_item(row, ScrollStrategy::Center);
        } else if self.scope == GemListScope::Supports
            && self.ranking.is_ready(self.current_ranking_key(cx))
        {
            self.highlighted = (!self.filtered_indices.is_empty()).then_some(0);
            self.scroll_handle.scroll_to_item(0, ScrollStrategy::Top);
        } else {
            self.highlighted = None;
            self.scroll_handle.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    /// Whether `gem` is the gem of the slot.
    fn is_current(&self, gem: &GemOption) -> bool {
        self.current_gem.as_ref().is_some_and(|current| {
            let skill = current.skill_id.as_deref();
            // The variants of a Vaal gem share a skill, so the name must also match.
            current.name_spec == gem.name && skill.is_none_or(|skill| skill == gem.skill_id)
        })
    }

    fn visibility(&self, cx: &App) -> GemVisibility {
        let (options, level) = self.session.read(cx).build().map_or_else(
            || (GemOptions::default(), 1),
            |build| (build.gem_options, build.level),
        );
        GemVisibility {
            options,
            character_level: level,
        }
    }

    /// The order of the list, from the ranking of the slot.
    fn sort(&self, cx: &App) -> GemSort<'_> {
        let entries = self.ranking.entries_for(self.current_ranking_key(cx));
        GemSort::from_entries(entries, self.visibility(cx).options.sort_gems_by_dps)
    }

    /// Makes the rows of the list. The highlight stays on its gem.
    fn rebuild_filtered(&mut self, cx: &App) {
        let kept = self
            .highlighted
            .and_then(|row| self.filtered_indices.get(row).copied());
        let searches = self.searches();
        let offered = offered_gems(&self.catalog, self.scope, searches, self.visibility(cx));
        let ordered = order_gems(&offered, self.query(), &self.sort(cx));
        self.filtered_indices = ordered
            .into_iter()
            .filter_map(|gem| self.catalog.element_offset(gem))
            .collect();
        self.highlighted = kept.and_then(|kept| {
            self.filtered_indices
                .iter()
                .position(|&index| index == kept)
        });
    }

    fn on_search_event(
        &mut self,
        event: TextInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TextInputEvent::Change => {
                let Some(list) = &mut self.list else {
                    return;
                };
                list.query = list.input.read(cx).text().to_string();
                self.rebuild_filtered(cx);
                if self.searches() {
                    self.highlighted = (!self.filtered_indices.is_empty()).then_some(0);
                    self.scroll_handle.scroll_to_item(0, ScrollStrategy::Top);
                } else {
                    self.highlight_default(cx);
                }
                self.refresh_choice_preview(cx);
                cx.notify();
            }
            TextInputEvent::Submit => {
                if let Some(row) = self.highlighted {
                    self.pick_at(row, window, cx);
                }
            }
            TextInputEvent::Cancel => self.close(window, cx),
        }
    }

    /// The arrow keys and the page keys move the highlight of the open list.
    fn on_list_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let step = match event.keystroke.key.as_str() {
            "down" => 1,
            "up" => -1,
            "pagedown" => PAGE_ROWS,
            "pageup" => -PAGE_ROWS,
            _ => return,
        };
        cx.stop_propagation();
        let Some(last) = self.filtered_indices.len().checked_sub(1) else {
            return;
        };
        let row = self
            .highlighted
            .map_or(0, |row| row.saturating_add_signed(step).min(last));
        self.scroll_handle
            .scroll_to_item(row, ScrollStrategy::Nearest);
        self.highlight(row, cx);
    }

    fn highlight(&mut self, row: usize, cx: &mut Context<Self>) {
        if self.highlighted != Some(row) {
            self.highlighted = Some(row);
            self.refresh_choice_preview(cx);
            cx.notify();
        }
    }

    /// The gem of row `row` of the open list.
    fn option_at(&self, row: usize) -> Option<&GemOption> {
        self.catalog.get(*self.filtered_indices.get(row)?)
    }

    /// Closes the list and puts the gem of row `row` in the slot. Without a row, the list stays.
    fn pick_at(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(gem) = self.option_at(row) else {
            return;
        };
        let same_gem = self.is_current(gem);
        let pick = OwnedGemPick {
            name: gem.name.clone(),
            gem_id: Some(gem.gem_id.clone()),
            skill_id: Some(gem.skill_id.clone()),
        };
        self.close(window, cx);
        if same_gem {
            return;
        }
        let (gi, idx) = (self.group_index, self.gem_index);
        let replaces = self.current_gem.is_some();
        self.session.update(cx, |session, cx| {
            if replaces {
                session.replace_gem(gi, idx, pick, cx);
            } else {
                session.add_gem(gi, pick, cx);
            }
        });
    }
}
