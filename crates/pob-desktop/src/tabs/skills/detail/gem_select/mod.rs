//! Gem combobox (`GemSelect`) with live search, `A`/`S` kind filter buttons, DPS ranking marks,
//! virtualized dropdown, keyboard navigation, and hover/choice tooltips.

mod previews;
mod ranking;
mod render;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, Focusable, KeyDownEvent, Pixels,
    ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window, prelude::*,
};
use pob_build::GemOption;
use pob_core::build_xml::GemOptions;
use pob_session::views::skill_views::GemView;
use pob_session::views::skill_views::gem_search::{
    GemKindFilter, GemSort, GemVisibility, offered_gems, order_gems,
};
use rubigo::{TextInput, TextInputEvent, Theme};

use self::render::closed_card;
use super::previews::{LoadedChoicePreview, LoadedGemTooltip, SharedGemCatalog};
use crate::session::{OwnedGemPick, SessionController};
use crate::widgets::colors;
use crate::widgets::keywords::{TooltipCard, TooltipLock};
use ranking::GemRankingState;

/// Events emitted by [`GemSelect`] to its owning row and detail pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GemSelectEvent {
    /// User picked a gem to add or replace in this slot.
    Pick(OwnedGemPick),
    /// User cleared an existing gem (Enter on `<No matches>`).
    Remove,
    /// Hover or focus changed on this gem row (drives support highlighting).
    RowActive(bool),
}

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
        Some(closed_card(self.name_spec.clone(), Some(loaded)).into_any_element())
    }
}

/// What the open list offers.
#[derive(Default)]
struct ListScope {
    /// Only the gems of this kind.
    kind: Option<GemKindFilter>,
    /// Whether the largest gain is first, for any gem option.
    best_first: bool,
}

/// Interactive gem combobox for one row of the gem table.
pub(crate) struct GemSelect {
    pub(super) session: Entity<SessionController>,
    pub(super) group_index: usize,
    pub(super) gem_index: usize,
    pub(super) current_gem: Option<GemView>,
    pub(super) catalog: SharedGemCatalog,
    pub(super) input: Entity<TextInput>,
    pub(super) open: bool,
    pub(super) hovered_box: bool,
    scope: ListScope,
    query: String,
    pub(super) selected_idx: Option<usize>,
    pub(super) hovered_option: Option<usize>,
    pub(super) filtered_indices: Vec<usize>,
    ranking: GemRankingState,
    pub(super) scroll_handle: UniformListScrollHandle,
    pub(super) box_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) closed_tooltip: Option<LoadedGemTooltip>,
    pub(super) closed_tooltip_rev: u64,
    pub(super) closed_tooltip_task: Option<Task<()>>,
    pub(super) closed_lock: TooltipLock<LockedGemTooltip>,
    pub(super) choice_preview_id: Option<String>,
    pub(super) choice_preview: Option<LoadedChoicePreview>,
    pub(super) choice_preview_task: Option<Task<()>>,
    suppress_change: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<GemSelectEvent> for GemSelect {}

impl GemSelect {
    /// Creates a new [`GemSelect`] for `(group_index, gem_index)`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        group_index: usize,
        gem_index: usize,
        catalog: SharedGemCatalog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Add a gem")
                .compact()
                .context_menu(false)
        });
        let focus_handle = input.read(cx).focus_handle(cx);
        let subscriptions = vec![
            cx.subscribe_in(&input, window, |this, input, event, window, cx| {
                this.on_input_event(input, *event, window, cx);
            }),
            cx.on_focus(&focus_handle, window, Self::on_input_focus),
            cx.on_blur(&focus_handle, window, Self::on_input_blur),
        ];

        Self {
            session,
            group_index,
            gem_index,
            current_gem: None,
            catalog,
            input,
            open: false,
            hovered_box: false,
            scope: ListScope::default(),
            query: String::new(),
            selected_idx: None,
            hovered_option: None,
            filtered_indices: Vec::new(),
            ranking: GemRankingState::default(),
            scroll_handle: UniformListScrollHandle::new(),
            box_bounds: Rc::new(Cell::new(Bounds::default())),
            closed_tooltip: None,
            closed_tooltip_rev: 0,
            closed_tooltip_task: None,
            closed_lock: TooltipLock::default(),
            choice_preview_id: None,
            choice_preview: None,
            choice_preview_task: None,
            suppress_change: false,
            _subscriptions: subscriptions,
        }
    }

    /// Focuses the gem combobox text input and opens its dropdown.
    pub(crate) fn focus_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_disabled() {
            return;
        }
        let handle = self.input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.open_dropdown(None, cx);
    }

    /// Focuses the box and lists the support gems, the largest gain first.
    pub(crate) fn open_best_supports(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.open_dropdown(Some(GemKindFilter::Support), cx);
        self.scope.best_first = true;
    }

    /// Synchronizes slot coordinates, current gem, and shared catalog from the parent row.
    pub(crate) fn sync(
        &mut self,
        group_index: usize,
        gem_index: usize,
        gem: Option<GemView>,
        catalog: SharedGemCatalog,
        cx: &mut Context<Self>,
    ) {
        let rev = self.session.read(cx).build_revision();
        let slot_changed = self.group_index != group_index || self.gem_index != gem_index;
        let gem_changed = self.current_gem != gem;
        let catalog_changed = !Arc::ptr_eq(&self.catalog, &catalog);

        self.group_index = group_index;
        self.gem_index = gem_index;
        self.catalog = catalog;
        if self.closed_tooltip_rev != rev || slot_changed || gem_changed {
            self.closed_tooltip = None;
            self.closed_tooltip_task = None;
            self.closed_tooltip_rev = rev;
            self.closed_lock.clear();
        }
        if slot_changed {
            self.open = false;
            self.ranking.clear();
            self.choice_preview = None;
            self.choice_preview_id = None;
            self.choice_preview_task = None;
        }
        let ranking_key = self.current_ranking_key(cx);
        let ranking_stale = self.ranking.key.is_some() && self.ranking.key != ranking_key;
        if ranking_stale {
            self.ranking.clear();
        }
        if gem_changed || slot_changed {
            self.current_gem = gem;
            if !self.open {
                self.restore_closed_input(cx);
            }
        }
        if self.open && (catalog_changed || slot_changed || ranking_stale) {
            self.rebuild_filtered(cx);
            if ranking_stale {
                self.start_ranking(cx);
            }
        }
    }

    pub(super) fn is_disabled(&self) -> bool {
        self.current_gem.as_ref().is_some_and(|g| g.is_granted)
    }

    fn restore_closed_input(&mut self, cx: &mut Context<Self>) {
        let theme = Theme::get(cx);
        let text = self
            .current_gem
            .as_ref()
            .map_or_else(String::new, |g| g.name_spec.clone());
        let color = self
            .current_gem
            .as_ref()
            .and_then(|g| g.color.as_deref())
            .map(|c| colors::gem_color(Some(c), theme.colors.text));
        let disabled = self.is_disabled();
        let placeholder = if self.current_gem.is_some() {
            "Choose a gem"
        } else {
            "Add a gem"
        };
        self.suppress_change = true;
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, cx);
            input.set_text(text, cx);
            input.set_text_color(color, cx);
            input.set_disabled(disabled, cx);
        });
        self.suppress_change = false;
    }

    pub(super) fn open_dropdown(&mut self, kind: Option<GemKindFilter>, cx: &mut Context<Self>) {
        if self.is_disabled() {
            return;
        }
        self.open = true;
        self.scope = ListScope {
            kind,
            best_first: false,
        };
        self.query.clear();
        self.hovered_option = None;
        self.input.update(cx, |input, cx| {
            input.set_text_color(None, cx);
            input.select_all_text(cx);
        });
        self.rebuild_filtered(cx);
        self.select_current_gem(cx);
        self.start_ranking(cx);
        self.refresh_choice_preview(cx);
        cx.emit(GemSelectEvent::RowActive(true));
        cx.notify();
    }

    /// Ends the `A` or `S` filter of the open list and keeps the search, as a click on the open
    /// box did.
    pub(super) fn show_all_kinds(&mut self, cx: &mut Context<Self>) {
        if self.scope.kind.take().is_some() {
            self.rebuild_filtered(cx);
            cx.notify();
        }
    }

    fn close_dropdown(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.hovered_option = None;
        self.selected_idx = None;
        self.ranking.clear();
        self.choice_preview_task = None;
        self.choice_preview = None;
        self.choice_preview_id = None;
        self.restore_closed_input(cx);
        cx.emit(GemSelectEvent::RowActive(self.hovered_box));
        cx.notify();
    }

    pub(super) fn select_current_gem(&mut self, cx: &mut Context<Self>) {
        let Some(current) = &self.current_gem else {
            self.selected_idx = None;
            return;
        };
        let found = self.filtered_indices.iter().position(|&cat_idx| {
            let opt = &self.catalog[cat_idx];
            current
                .skill_id
                .as_deref()
                .is_some_and(|sid| opt.skill_id == sid)
                || opt.name == current.name_spec
        });
        self.selected_idx = found;
        if let Some(pos) = found {
            self.scroll_handle
                .scroll_to_item(pos, ScrollStrategy::Center);
        }
        cx.notify();
    }

    pub(super) fn visibility(&self, cx: &App) -> GemVisibility {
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
    pub(super) fn sort(&self, cx: &App) -> GemSort<'_> {
        let entries = self.ranking.entries_for(self.current_ranking_key(cx));
        let by_dps = self.visibility(cx).options.sort_gems_by_dps;
        GemSort::from_entries(entries, by_dps || self.scope.best_first)
    }

    pub(super) fn rebuild_filtered(&mut self, cx: &App) {
        let visibility = self.visibility(cx);
        let offered = offered_gems(&self.catalog, self.scope.kind, visibility);
        let ordered = order_gems(&offered, &self.query, &self.sort(cx));
        let base_ptr = self.catalog.as_ptr() as usize;
        let stride = size_of::<GemOption>();
        self.filtered_indices = ordered
            .into_iter()
            .filter_map(|opt| {
                let offset = (std::ptr::from_ref(opt) as usize).checked_sub(base_ptr)?;
                (stride > 0).then_some(offset / stride)
            })
            .collect();
    }

    fn on_input_focus(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.open && !self.is_disabled() {
            self.open_dropdown(self.scope.kind, cx);
        }
    }

    fn on_input_blur(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.close_dropdown(cx);
    }

    fn on_input_event(
        &mut self,
        input: &Entity<TextInput>,
        event: TextInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.suppress_change {
            return;
        }
        match event {
            TextInputEvent::Change => {
                if !self.open {
                    self.open_dropdown(None, cx);
                }
                self.query = input.read(cx).text().to_string();
                self.selected_idx = None;
                self.hovered_option = None;
                self.rebuild_filtered(cx);
                self.scroll_handle.scroll_to_item(0, ScrollStrategy::Top);
                self.refresh_choice_preview(cx);
                cx.notify();
            }
            TextInputEvent::Submit => {
                if !self.open {
                    self.open_dropdown(None, cx);
                    return;
                }
                if self.filtered_indices.is_empty() {
                    let had_gem = self.current_gem.is_some();
                    self.close_dropdown(cx);
                    if had_gem {
                        cx.emit(GemSelectEvent::Remove);
                    }
                    return;
                }
                self.pick_at(self.selected_idx.unwrap_or(0), window, cx);
            }
            TextInputEvent::Cancel => self.close_dropdown(cx),
        }
    }

    pub(super) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open || self.filtered_indices.is_empty() {
            return;
        }
        let mods = event.keystroke.modifiers;
        if mods.control || mods.platform || mods.alt || mods.shift {
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => {
                let next = match self.selected_idx {
                    None => 0,
                    Some(i) => (i + 1).min(self.filtered_indices.len() - 1),
                };
                self.set_selected_option(Some(next), cx);
                cx.stop_propagation();
            }
            "up" => {
                let next = match self.selected_idx {
                    None | Some(0) => None,
                    Some(i) => Some(i - 1),
                };
                self.set_selected_option(next, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn set_selected_option(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.selected_idx = index;
        self.hovered_option = None;
        let preview_text = match index.and_then(|i| self.filtered_indices.get(i)) {
            Some(&cat_idx) => {
                self.scroll_handle
                    .scroll_to_item(index.unwrap_or(0), ScrollStrategy::Nearest);
                self.catalog[cat_idx].name.clone()
            }
            None => self.query.clone(),
        };
        self.suppress_change = true;
        self.input
            .update(cx, |input, cx| input.set_text(preview_text, cx));
        self.suppress_change = false;
        self.refresh_choice_preview(cx);
        cx.notify();
    }

    pub(super) fn pick_at(
        &mut self,
        list_index: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(&cat_idx) = self.filtered_indices.get(list_index) else {
            return;
        };
        let opt = &self.catalog[cat_idx];
        let same_gem = self.current_gem.as_ref().is_some_and(|cur| {
            cur.name_spec == opt.name && cur.skill_id.as_deref() == Some(opt.skill_id.as_str())
        });
        let pick = OwnedGemPick {
            name: opt.name.clone(),
            gem_id: Some(opt.gem_id.clone()),
            skill_id: Some(opt.skill_id.clone()),
        };
        self.close_dropdown(cx);
        if !same_gem {
            cx.emit(GemSelectEvent::Pick(pick));
        }
    }
}
