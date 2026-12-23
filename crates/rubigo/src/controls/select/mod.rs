mod entries;
mod keys;
mod popover;
mod trigger;
mod width;

use std::{cell::Cell, rc::Rc, time::Instant};

use gpui::{
    AnyElement, AnyImageCache, App, AppContext, Bounds, Context, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable, KeyDownEvent, Pixels, ScrollStrategy, SharedString, Subscription,
    UniformListScrollHandle, Window,
};

use pob_format::search::SearchQuery;

use super::list::{TypeAhead, next_enabled_row};
use super::{ControlSize, TextInput, TextInputEvent};
use crate::Theme;

pub use entries::{OptionIcon, SelectEntry, SelectEvent, SelectOption, SelectPlacement};
pub(super) use keys::bind_keys;

/// The most options of a select without a filter box. A longer select shows a filter box at
/// the top of its list; a shorter one keeps type-to-find.
const MAX_UNFILTERED_OPTIONS: usize = 15;

type TooltipBuilder = Box<dyn Fn(usize, &mut Window, &mut App) -> Option<AnyElement>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClosedTooltip {
    Off,
    Idle,
    Hovered,
}

/// A drop-down select control with a bottom-lined trigger field and an anchored popover list.
///
/// Create it with `cx.new(|cx| Select::new(id, entries, cx))` and render the entity.
/// Supports disabled options, headings, separators, per-option tooltips, and type-to-find. A
/// select with more than 15 options or options with search text has a search field at the top of
/// its list. The field uses the search syntax of `pob_format::search`.
pub struct Select {
    id: ElementId,
    trigger_focus: FocusHandle,
    popup_focus: FocusHandle,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    scroll_handle: UniformListScrollHandle,
    entries: Vec<SelectEntry>,
    visible: Vec<usize>,
    selected: Option<usize>,
    highlighted: Option<usize>,
    open: bool,
    disabled: bool,
    dim_when_disabled: bool,
    size: ControlSize,
    fit_width: Option<width::FitWidth>,
    closed_tooltip: ClosedTooltip,
    filter_input: Option<(Entity<TextInput>, Subscription)>,
    popup_focus_out: Option<Subscription>,
    placeholder: SharedString,
    aria_label: SharedString,
    placement: SelectPlacement,
    max_height: Pixels,
    option_tooltip: Option<TooltipBuilder>,
    image_cache: Option<AnyImageCache>,
    type_ahead: TypeAhead,
}

impl EventEmitter<SelectEvent> for Select {}

impl Select {
    /// Create a closed select populated with `entries`.
    pub fn new(
        id: impl Into<ElementId>,
        entries: Vec<SelectEntry>,
        cx: &mut Context<Self>,
    ) -> Self {
        let visible = (0..entries.len()).collect();
        let max_height = Theme::get(cx).space.popover_max_height;
        Self {
            id: id.into(),
            trigger_focus: cx.focus_handle().tab_stop(true),
            popup_focus: cx.focus_handle(),
            trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            scroll_handle: UniformListScrollHandle::new(),
            entries,
            visible,
            selected: None,
            highlighted: None,
            open: false,
            disabled: false,
            dim_when_disabled: true,
            size: ControlSize::Regular,
            fit_width: None,
            closed_tooltip: ClosedTooltip::Off,
            filter_input: None,
            popup_focus_out: None,
            placeholder: SharedString::default(),
            aria_label: SharedString::default(),
            placement: SelectPlacement::Below,
            max_height,
            option_tooltip: None,
            image_cache: None,
            type_ahead: TypeAhead::default(),
        }
    }

    /// Use `cache` to lazily load and cache option icons without reserving space when missing.
    #[must_use]
    pub fn image_cache(mut self, cache: impl Into<AnyImageCache>) -> Self {
        self.image_cache = Some(cache.into());
        self
    }

    /// Set the initially selected entry index.
    #[must_use]
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected =
            index.filter(|&ix| self.entries.get(ix).is_some_and(SelectEntry::is_selectable));
        self
    }

    /// Text shown when no option is selected.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Set the accessible label announced for the select and its listbox.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Set the preferred popover placement (below or above the trigger).
    #[must_use]
    pub fn placement(mut self, placement: SelectPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Override the maximum height of the open option list.
    #[must_use]
    pub fn max_height(mut self, max_height: Pixels) -> Self {
        self.max_height = max_height;
        self
    }

    /// Set whether the select accepts input.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.trigger_focus = self.trigger_focus.tab_stop(!disabled);
        self
    }

    /// Set whether a disabled select dims and shows the unavailable cursor. With `false`, it
    /// keeps the normal colors and arrow cursor. The default is `true`.
    #[must_use]
    pub const fn dim_when_disabled(mut self, dim: bool) -> Self {
        self.dim_when_disabled = dim;
        self
    }

    /// Use compact typography and padding for toolbars and headers.
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.size = ControlSize::Compact;
        self
    }

    /// Show the selected option's tooltip when hovering the closed trigger field.
    #[must_use]
    pub fn closed_tooltip(mut self, enabled: bool) -> Self {
        self.closed_tooltip = if enabled {
            ClosedTooltip::Idle
        } else {
            ClosedTooltip::Off
        };
        self
    }

    /// Render a custom tooltip element for the option at `entry_index` while pointed at.
    #[must_use]
    pub fn option_tooltip(
        mut self,
        builder: impl Fn(usize, &mut Window, &mut App) -> Option<AnyElement> + 'static,
    ) -> Self {
        self.option_tooltip = Some(Box::new(builder));
        self
    }

    /// The element ID of the trigger.
    #[must_use]
    pub const fn id(&self) -> &ElementId {
        &self.id
    }

    /// Index of the currently selected entry, if any.
    #[must_use]
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// Label of the currently selected entry, if any.
    #[must_use]
    pub fn selected_label(&self) -> Option<&str> {
        self.selected
            .and_then(|ix| self.entries.get(ix))
            .and_then(SelectEntry::option_label)
    }

    /// Whether the popover list is currently open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Replace the selected index without emitting [`SelectEvent::Change`].
    pub fn set_selected(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let next = index.filter(|&ix| self.entries.get(ix).is_some_and(SelectEntry::is_selectable));
        if next != self.selected {
            self.selected = next;
            cx.notify();
        }
    }

    /// Replace the entries list. Clears selection if it no longer points to a selectable option.
    pub fn set_entries(&mut self, entries: Vec<SelectEntry>, cx: &mut Context<Self>) {
        self.entries = entries;
        self.reset_fit_width();
        if let Some(ix) = self.selected
            && !self.entries.get(ix).is_some_and(SelectEntry::is_selectable)
        {
            self.selected = None;
        }
        self.rebuild_visible("");
        cx.notify();
    }

    /// Set whether the select uses compact typography and padding after creation.
    pub fn set_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        if self.size.set_compact(compact) {
            self.reset_fit_width();
            cx.notify();
        }
    }

    /// Set whether the select accepts input after creation.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.trigger_focus = self.trigger_focus.clone().tab_stop(!disabled);
            if disabled {
                self.open = false;
                self.highlighted = None;
                self.popup_focus_out = None;
                if self.closed_tooltip == ClosedTooltip::Hovered {
                    self.closed_tooltip = ClosedTooltip::Idle;
                }
            }
            cx.notify();
        }
    }

    /// Open the popover list and focus it, or its filter field when the list is long.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.open {
            return;
        }
        self.open = true;
        if self.closed_tooltip == ClosedTooltip::Hovered {
            self.closed_tooltip = ClosedTooltip::Idle;
        }
        self.type_ahead.clear();
        self.rebuild_visible("");
        self.highlighted = self
            .selected
            .and_then(|ix| self.visible.iter().position(|&v| v == ix))
            .or_else(|| {
                self.visible
                    .iter()
                    .position(|&ix| self.entries[ix].is_selectable())
            });
        if let Some(vis_ix) = self.highlighted {
            self.scroll_handle
                .scroll_to_item(vis_ix, ScrollStrategy::Nearest);
        }
        if self.is_long() {
            // Tab from the field closes the popover, so the field is not a Tab stop itself.
            let input = cx.new(|cx| TextInput::search(window, cx).tab_stop(false));
            let focus = input.focus_handle(cx);
            let sub = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
                this.on_filter_event(input, *event, window, cx);
            });
            self.filter_input = Some((input, sub));
            window.focus(&focus, cx);
        } else {
            self.filter_input = None;
            window.focus(&self.popup_focus, cx);
        }
        self.popup_focus_out = Some(cx.on_focus_out(
            &self.popup_focus,
            window,
            |this, _, window, cx| this.on_popup_focus_out(window, cx),
        ));
        self.emit_pointed(cx);
        cx.notify();
    }

    /// Close the popover list and return keyboard focus to the trigger field.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        window.focus(&self.trigger_focus, cx);
        self.hide_popover(cx);
    }

    fn hide_popover(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        self.highlighted = None;
        self.filter_input = None;
        self.popup_focus_out = None;
        self.type_ahead.clear();
        cx.emit(SelectEvent::Point(None));
        cx.notify();
    }

    /// Close the popover, and leave the focus where it is, when the focus moves to another control.
    fn on_popup_focus_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        if window.focused(cx).is_some() {
            self.hide_popover(cx);
            return;
        }
        // The filter field blurs on a click in the popover outside the field, such as on the
        // scrollbar; a click outside the popover closes it before this runs.
        let focus = match &self.filter_input {
            Some((input, _)) => input.focus_handle(cx),
            None => self.popup_focus.clone(),
        };
        window.focus(&focus, cx);
    }

    fn on_filter_event(
        &mut self,
        input: &Entity<TextInput>,
        event: TextInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TextInputEvent::Change => {
                let query = input.read(cx).text().to_string();
                self.rebuild_visible(&query);
                self.highlighted = self
                    .visible
                    .iter()
                    .position(|&ix| self.entries[ix].is_selectable());
                if let Some(vis_ix) = self.highlighted {
                    self.scroll_handle
                        .scroll_to_item(vis_ix, ScrollStrategy::Top);
                }
                self.emit_pointed(cx);
                cx.notify();
            }
            TextInputEvent::Submit => self.confirm(window, cx),
            TextInputEvent::Cancel => {
                cx.stop_propagation();
                self.close(window, cx);
            }
        }
    }

    /// Whether the select has more options than [`MAX_UNFILTERED_OPTIONS`].
    fn is_long(&self) -> bool {
        self.entries
            .iter()
            .filter(|entry| entry.is_selectable())
            .nth(MAX_UNFILTERED_OPTIONS)
            .is_some()
            || self.entries.iter().any(|entry| {
                matches!(entry, SelectEntry::Option(option) if option.search_text.is_some())
            })
    }

    fn rebuild_visible(&mut self, query: &str) {
        let query = SearchQuery::parse(query);
        if query.is_empty() {
            self.visible = (0..self.entries.len()).collect();
        } else {
            self.visible = self
                .entries
                .iter()
                .enumerate()
                .filter_map(|(ix, entry)| {
                    let SelectEntry::Option(option) = entry else {
                        return None;
                    };
                    let extra = option.search_text.as_deref().unwrap_or_default();
                    query
                        .matches_text(&[option.label.as_ref(), extra])
                        .then_some(ix)
                })
                .collect();
        }
    }

    fn emit_pointed(&self, cx: &mut Context<Self>) {
        let entry_ix = self
            .highlighted
            .and_then(|vis_ix| self.visible.get(vis_ix).copied());
        cx.emit(SelectEvent::Point(entry_ix));
    }

    pub(super) fn set_highlighted(
        &mut self,
        vis_ix: Option<usize>,
        scroll: bool,
        cx: &mut Context<Self>,
    ) {
        if self.highlighted != vis_ix {
            self.highlighted = vis_ix;
            if scroll && let Some(ix) = vis_ix {
                self.scroll_handle
                    .scroll_to_item(ix, ScrollStrategy::Nearest);
            }
            self.emit_pointed(cx);
            cx.notify();
        }
    }

    pub(super) fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let next = next_enabled_row(self.visible.len(), self.highlighted, delta, |vis_ix| {
            !self.entries[self.visible[vis_ix]].is_selectable()
        });
        if let Some(vis_ix) = next {
            self.set_highlighted(Some(vis_ix), true, cx);
        }
    }

    pub(super) fn jump_first(&mut self, cx: &mut Context<Self>) {
        if let Some(first) = self
            .visible
            .iter()
            .position(|&ix| self.entries[ix].is_selectable())
        {
            self.set_highlighted(Some(first), true, cx);
        }
    }

    pub(super) fn jump_last(&mut self, cx: &mut Context<Self>) {
        if let Some(last) = self
            .visible
            .iter()
            .rposition(|&ix| self.entries[ix].is_selectable())
        {
            self.set_highlighted(Some(last), true, cx);
        }
    }

    pub(super) fn page(&mut self, direction: isize, cx: &mut Context<Self>) {
        let row_height = Theme::get(cx).space.row_height;
        let rows = (self.max_height / row_height).floor().max(1.);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Popover height divided by row height fits in isize."
        )]
        let step = (rows as isize) * direction;
        self.step(step, cx);
    }

    pub(super) fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(vis_ix) = self.highlighted
            && let Some(&entry_ix) = self.visible.get(vis_ix)
        {
            self.pick_entry(entry_ix, window, cx);
        } else {
            self.close(window, cx);
        }
    }

    pub(super) fn pick_entry(
        &mut self,
        entry_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self
            .entries
            .get(entry_ix)
            .is_some_and(SelectEntry::is_selectable)
        {
            return;
        }
        let changed = self.selected != Some(entry_ix);
        self.selected = Some(entry_ix);
        self.close(window, cx);
        if changed {
            cx.emit(SelectEvent::Change(entry_ix));
        }
    }

    pub(super) fn on_popup_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.filter_input.is_some() {
            return;
        }
        let matched = self.typed_match(event, true, self.highlighted);
        if let Some(vis_ix) = matched {
            cx.stop_propagation();
            self.set_highlighted(Some(vis_ix), true, cx);
        }
    }
}

impl Select {
    /// Feeds a typed character to the type-ahead and returns the next matching position: a
    /// visible row of the open popover when `in_popup`, else an entry index.
    fn typed_match(
        &mut self,
        event: &KeyDownEvent,
        in_popup: bool,
        current: Option<usize>,
    ) -> Option<usize> {
        let mods = event.keystroke.modifiers;
        if mods.control || mods.platform || mods.alt {
            return None;
        }
        let text = event.keystroke.key_char.as_deref()?;
        let (entries, visible) = (&self.entries, &self.visible);
        let entry_of = |pos: usize| if in_popup { visible[pos] } else { pos };
        let len = if in_popup {
            visible.len()
        } else {
            entries.len()
        };
        self.type_ahead.push(
            text,
            Instant::now(),
            len,
            current,
            |pos| !entries[entry_of(pos)].is_selectable(),
            |pos| {
                entries[entry_of(pos)]
                    .option_label()
                    .unwrap_or_default()
                    .to_owned()
            },
        )
    }
}

impl Focusable for Select {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.trigger_focus.clone()
    }
}
