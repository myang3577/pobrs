//! Gem combobox (`GemSelect`) with live search, `A`/`S` kind filter buttons, DPS ranking marks,
//! virtualized dropdown, keyboard navigation, and hover/choice tooltips.

mod previews;
mod render;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, Focusable, KeyDownEvent, Pixels, ScrollStrategy,
    Subscription, Task, UniformListScrollHandle, Window, prelude::*,
};
use pob_app::{GemOption, GemRankEntry};
use pob_core::build_xml::GemOptions;
use pob_workbench::views::skill_views::GemView;
use pob_workbench::views::skill_views::gem_search::{
    GemKindFilter, GemSort, GemVisibility, offered_gems, order_gems,
};
use pob_workbench::views::skill_views::options::sort_field_rank_stat;
use rubigo::{TextInput, TextInputEvent, Theme};

use super::previews::{LoadedChoicePreview, LoadedGemTooltip, SharedGemCatalog};
use crate::widgets::colors;
use crate::workbench::{OwnedGemPick, WorkbenchStore};

/// Events emitted by [`GemSelect`] to its owning row and detail pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GemSelectEvent {
    /// User picked a gem to add or replace in this slot.
    Pick(OwnedGemPick),
    /// User cleared an existing gem (Enter on `<No matches>`).
    Remove,
    /// User Shift+Right-clicked a filled `PoE` 2 gem to edit its `BuildPlanner` note.
    OpenPlannerNote,
    /// Hover or focus changed on this gem row (drives support highlighting).
    RowActive(bool),
}

#[derive(Default)]
pub(super) struct GemRankingState {
    pub(super) entries: Vec<GemRankEntry>,
    pub(super) loading: bool,
    pub(super) task: Option<Task<()>>,
}

/// Interactive gem combobox for one row of the gem table.
pub(crate) struct GemSelect {
    pub(super) store: Entity<WorkbenchStore>,
    pub(super) group_index: usize,
    pub(super) gem_index: usize,
    pub(super) current_gem: Option<GemView>,
    pub(super) catalog: SharedGemCatalog,
    pub(super) input: Entity<TextInput>,
    pub(super) open: bool,
    pub(super) hovered_box: bool,
    kind_filter: Option<GemKindFilter>,
    query: String,
    pub(super) selected_idx: Option<usize>,
    pub(super) hovered_option: Option<usize>,
    pub(super) filtered_indices: Vec<usize>,
    pub(super) ranking: GemRankingState,
    pub(super) scroll_handle: UniformListScrollHandle,
    pub(super) box_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) closed_tooltip: Option<LoadedGemTooltip>,
    pub(super) closed_tooltip_rev: u64,
    pub(super) closed_tooltip_task: Option<Task<()>>,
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
        store: Entity<WorkbenchStore>,
        group_index: usize,
        gem_index: usize,
        catalog: SharedGemCatalog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx).compact().context_menu(false));
        let focus_handle = input.read(cx).focus_handle(cx);
        let subscriptions = vec![
            cx.subscribe_in(&input, window, |this, input, event, window, cx| {
                this.on_input_event(input, *event, window, cx);
            }),
            cx.on_focus(&focus_handle, window, Self::on_input_focus),
            cx.on_blur(&focus_handle, window, Self::on_input_blur),
        ];

        Self {
            store,
            group_index,
            gem_index,
            current_gem: None,
            catalog,
            input,
            open: false,
            hovered_box: false,
            kind_filter: None,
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

    /// Synchronizes slot coordinates, current gem, and shared catalog from the parent row.
    pub(crate) fn sync(
        &mut self,
        group_index: usize,
        gem_index: usize,
        gem: Option<GemView>,
        catalog: SharedGemCatalog,
        cx: &mut Context<Self>,
    ) {
        let rev = self.store.read(cx).build_revision();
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
        }
        if slot_changed {
            self.open = false;
            self.ranking.entries.clear();
            self.ranking.task = None;
            self.choice_preview = None;
            self.choice_preview_id = None;
            self.choice_preview_task = None;
        }
        if gem_changed || slot_changed {
            self.current_gem = gem;
            if !self.open {
                self.restore_closed_input(cx);
            }
        }
        if self.open && (catalog_changed || slot_changed) {
            self.rebuild_filtered(cx);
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
        self.suppress_change = true;
        self.input.update(cx, |input, cx| {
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
        self.kind_filter = kind;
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

    fn close_dropdown(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.hovered_option = None;
        self.selected_idx = None;
        self.ranking.task = None;
        self.ranking.loading = false;
        self.choice_preview_task = None;
        self.choice_preview = None;
        self.choice_preview_id = None;
        self.restore_closed_input(cx);
        cx.emit(GemSelectEvent::RowActive(self.hovered_box));
        cx.notify();
    }

    fn select_current_gem(&mut self, cx: &mut Context<Self>) {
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
        let (options, level) = self.store.read(cx).build().map_or_else(
            || (GemOptions::default(), 1),
            |build| (build.gem_options, build.level),
        );
        GemVisibility {
            options,
            character_level: level,
        }
    }

    fn rebuild_filtered(&mut self, cx: &App) {
        let visibility = self.visibility(cx);
        let offered = offered_gems(&self.catalog, self.kind_filter, visibility);
        let sort =
            GemSort::from_entries(&self.ranking.entries, visibility.options.sort_gems_by_dps);
        let ordered = order_gems(&offered, &self.query, &sort);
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

    fn start_ranking(&mut self, cx: &mut Context<Self>) {
        let (revision, stat) = {
            let store = self.store.read(cx);
            let Some(build) = store.build() else {
                return;
            };
            (
                store.build_revision(),
                sort_field_rank_stat(build.gem_options.sort_gems_by_dps_field),
            )
        };
        let (group_index, gem_index) = (self.group_index, self.gem_index);
        self.ranking.loading = true;
        let query = self
            .store
            .read(cx)
            .query(move |wb| wb.rank_gems(group_index, gem_index, stat), cx);
        self.ranking.task = Some(cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |select, cx| {
                select.ranking.loading = false;
                if !select.open || select.store.read(cx).build_revision() != revision {
                    return;
                }
                if let Ok(ranking) = result {
                    select.ranking.entries = ranking.entries;
                    select.rebuild_filtered(cx);
                    if select.query.is_empty() && select.hovered_option.is_none() {
                        select.select_current_gem(cx);
                    }
                    select.refresh_choice_preview(cx);
                }
                cx.notify();
            });
        }));
    }

    fn on_input_focus(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.open && !self.is_disabled() {
            self.open_dropdown(self.kind_filter, cx);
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
