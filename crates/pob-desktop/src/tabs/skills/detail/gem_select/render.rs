//! Rendering of [`super::GemSelect`]: input box, hover `A`/`S` kind buttons, virtualized dropdown
//! list, and open/closed tooltips.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Focusable, IntoElement, MouseButton, ParentElement, Render,
    Role, SharedString, Styled, Window, anchored, deferred, div, point, prelude::*, px,
    uniform_list,
};
use pob_build::GemOption;
use pob_session::views::skill_views::gem_search::{
    GemKindFilter, GemMarkDirection, GemMarkKind, GemSort, gem_mark,
};
use rubigo::{Icon, IconName, Scrollbar, TextTooltip, Theme};

use super::super::gem_icon::{LIST_ICON_PX, ROW_ICON_PX, gem_art_manifest, gem_icon};
use super::super::previews::{LoadedChoicePreview, LoadedGemTooltip, bounds_probe};
use super::{GemSelect, GemSelectEvent, LockedGemTooltip};
use crate::widgets::colors;
use crate::widgets::gem_tooltip::{GemTooltipCard, GemTooltipState};
use crate::widgets::keywords::LockStep;
use crate::widgets::stat_deltas::render_stat_diff_section;

const DROPDOWN_MIN_WIDTH_PX: f32 = 300.0;
const DROPDOWN_MAX_WIDTH_PX: f32 = 460.0;
const ROW_HEIGHT_PX: f32 = 26.0;
const MAX_VISIBLE_ROWS: usize = 12;
const DROPDOWN_MAX_HEIGHT_PX: f32 = ROW_HEIGHT_PX * 12.0;

impl GemSelect {
    fn render_dropdown(&self, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let bounds = self.box_bounds.get();
        let drop_pos = point(bounds.left(), bounds.bottom());
        let count = self.filtered_indices.len();
        #[expect(
            clippy::cast_precision_loss,
            reason = "Row count is clamped to MAX_VISIBLE_ROWS (12)."
        )]
        let list_height = if count == 0 {
            px(28.)
        } else {
            px((count.min(MAX_VISIBLE_ROWS) as f32 * ROW_HEIGHT_PX + 2.0)
                .min(DROPDOWN_MAX_HEIGHT_PX + 2.0))
        };

        let content: AnyElement = if count == 0 {
            div()
                .px(px(6.))
                .py(px(4.))
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child("<No matches>")
                .into_any_element()
        } else {
            let list = uniform_list(
                SharedString::from(format!(
                    "gem-select-list-{}-{}",
                    self.group_index, self.gem_index
                )),
                count,
                cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                    let manifest = gem_art_manifest(&this.session, cx);
                    let sort = this.sort(cx);
                    range
                        .map(|list_idx| {
                            let icon = this.option_at(list_idx).map(|opt| {
                                let base_id = Some(opt.base_id.as_str());
                                gem_icon(manifest.as_deref(), base_id, LIST_ICON_PX, window, cx)
                            });
                            this.render_option_row(list_idx, icon, &sort, cx)
                        })
                        .collect()
                }),
            )
            .track_scroll(&self.scroll_handle)
            .h(list_height)
            .flex_1()
            .min_w_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
            div()
                .flex()
                .w_full()
                .child(list)
                .when(count > MAX_VISIBLE_ROWS, |el| {
                    el.child(Scrollbar::vertical(
                        SharedString::from(format!(
                            "gem-select-scrollbar-{}-{}",
                            self.group_index, self.gem_index
                        )),
                        &self.scroll_handle,
                    ))
                })
                .into_any_element()
        };

        deferred(
            anchored()
                .position(drop_pos)
                .snap_to_window_with_margin(px(4.))
                .child(
                    div()
                        .w(bounds
                            .size
                            .width
                            .clamp(px(DROPDOWN_MIN_WIDTH_PX), px(DROPDOWN_MAX_WIDTH_PX)))
                        .bg(theme.colors.background)
                        .border_1()
                        .border_color(theme.colors.border_strong)
                        .child(content),
                ),
        )
        .with_priority(rubigo::layers::POPOVER)
        .into_any_element()
    }

    /// The buttons that open the list with the active gems or the support gems only.
    fn render_kind_buttons(&self, cx: &Context<Self>) -> Div {
        let kinds = [("A", GemKindFilter::Active), ("S", GemKindFilter::Support)];
        div()
            .absolute()
            .top(px(2.))
            .right(px(2.))
            .bottom(px(2.))
            .flex()
            .items_center()
            .gap(px(2.))
            .children(kinds.map(|(label, kind)| {
                kind_button(label, kind, self.group_index, self.gem_index, cx)
            }))
    }

    fn option_at(&self, list_idx: usize) -> Option<&GemOption> {
        self.catalog.get(*self.filtered_indices.get(list_idx)?)
    }

    fn render_option_row(
        &self,
        list_idx: usize,
        icon: Option<Div>,
        sort: &GemSort<'_>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(opt) = self.option_at(list_idx) else {
            return div().into_any_element();
        };
        let theme = Theme::get(cx);
        let is_selected =
            self.hovered_option == Some(list_idx) || self.selected_idx == Some(list_idx);
        let name_color = colors::gem_color(Some(opt.color.as_str()), theme.colors.text);
        let mark = gem_mark(opt, sort);

        div()
            .id(SharedString::from(format!(
                "gem-opt-{}-{}-{list_idx}",
                self.group_index, self.gem_index
            )))
            .debug_selector(move || format!("gem-option-row-{list_idx}"))
            .role(Role::ListBoxOption)
            .aria_selected(self.selected_idx == Some(list_idx))
            .h(px(ROW_HEIGHT_PX))
            .w_full()
            .px(px(6.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .text_size(theme.text.compact)
            .cursor_pointer()
            .when(is_selected, |el| el.bg(theme.colors.selection_fill))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.hovered_option = Some(list_idx);
                    this.refresh_choice_preview(cx);
                    cx.notify();
                } else if this.hovered_option == Some(list_idx) {
                    this.hovered_option = None;
                    this.refresh_choice_preview(cx);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.pick_at(list_idx, window, cx);
                }),
            )
            .children(icon)
            .child(
                div()
                    .debug_selector({
                        let name = opt.name.clone();
                        move || format!("gem-option-name-{list_idx}-{name}")
                    })
                    .min_w_0()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_color(name_color)
                    .child(opt.name.clone()),
            )
            .when_some(mark, |row, mark| {
                let glyph = match mark.kind {
                    GemMarkKind::Check => "✓",
                    GemMarkKind::Plus => "+",
                };
                let color = match mark.direction {
                    GemMarkDirection::Positive => colors::ok(),
                    GemMarkDirection::Negative => colors::danger(),
                    GemMarkDirection::Neutral => colors::warn(),
                };
                let name = opt.name.clone();
                row.child(
                    div()
                        .debug_selector(move || format!("gem-option-mark-{list_idx}-{name}"))
                        .flex_none()
                        .text_color(color)
                        .child(glyph),
                )
            })
            .into_any_element()
    }

    fn sync_closed_lock(&mut self, window: &Window, cx: &App) -> bool {
        match self.closed_lock.step(window, cx) {
            LockStep::Capture => {
                let captured = (!self.open && self.hovered_box)
                    .then(|| {
                        let gem = self.current_gem.as_ref()?;
                        let bounds = self.box_bounds.get();
                        Some(LockedGemTooltip {
                            socket: (self.group_index, self.gem_index),
                            pos: point(bounds.right() + px(8.), bounds.top()),
                            name_spec: gem.name_spec.clone(),
                            loaded: self.closed_tooltip.clone(),
                        })
                    })
                    .flatten();
                self.closed_lock.capture(captured, cx)
            }
            LockStep::Locked => true,
            LockStep::Unlocked | LockStep::Idle => false,
        }
    }

    fn render_choice_tooltip(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.open {
            return None;
        }
        let opt = self.active_choice_gem()?;
        let bounds = self.box_bounds.get();
        let tip_pos = point(bounds.right() + px(8.), bounds.top());
        let theme = Theme::get(cx);
        let (state, art, footer) = choice_card_parts(self.choice_preview.as_ref(), theme);
        let card = GemTooltipCard::new(opt.name.clone(), state)
            .framed()
            .art(art)
            .footer(footer);

        Some(
            deferred(
                anchored()
                    .position(tip_pos)
                    .snap_to_window_with_margin(px(8.))
                    .child(card),
            )
            .with_priority(rubigo::layers::TOOLTIP)
            .into_any_element(),
        )
    }

    fn render_closed_tooltip(&mut self, window: &Window, cx: &App) -> Option<AnyElement> {
        let locked = self.sync_closed_lock(window, cx);
        let (tip_pos, name_spec, loaded) = if locked && let Some(frozen) = self.closed_lock.locked()
        {
            (frozen.pos, frozen.name_spec.clone(), frozen.loaded.as_ref())
        } else {
            if self.open || !self.hovered_box || self.closed_lock.blocked_by_other(window, cx) {
                return None;
            }
            let gem = self.current_gem.as_ref()?;
            let bounds = self.box_bounds.get();
            (
                point(bounds.right() + px(8.), bounds.top()),
                gem.name_spec.clone(),
                self.closed_tooltip.as_ref(),
            )
        };
        let card = closed_card(name_spec, loaded);
        let card = if locked {
            self.closed_lock.frame(card)
        } else {
            div().child(card)
        }
        .debug_selector(|| "gem-closed-tooltip".to_owned());

        Some(
            deferred(
                anchored()
                    .position(tip_pos)
                    .snap_to_window_with_margin(px(8.))
                    .child(card),
            )
            .with_priority(rubigo::layers::TOOLTIP)
            .into_any_element(),
        )
    }
}

fn choice_card_parts(
    loaded: Option<&LoadedChoicePreview>,
    theme: &Theme,
) -> (
    GemTooltipState,
    Option<crate::widgets::gem_tooltip::GemTooltipArt>,
    Option<AnyElement>,
) {
    match loaded {
        Some(loaded) => {
            let state = match &loaded.tooltip {
                Ok(tip) => GemTooltipState::Ready(tip.clone()),
                Err(err) => GemTooltipState::Error(err.clone()),
            };
            let diff =
                render_stat_diff_section("Selecting this gem will give you", &loaded.deltas, theme)
                    .map(IntoElement::into_any_element);
            (state, loaded.art.clone(), diff)
        }
        None => (GemTooltipState::Loading, None, None),
    }
}

/// The tooltip card of the closed gem box of `name_spec`.
pub(super) fn closed_card(name_spec: String, loaded: Option<&LoadedGemTooltip>) -> GemTooltipCard {
    let (state, art) = match loaded {
        Some(loaded) => (
            match &loaded.tooltip {
                Ok(tip) => GemTooltipState::Ready(tip.clone()),
                Err(err) => GemTooltipState::Error(err.clone()),
            },
            loaded.art.clone(),
        ),
        None => (GemTooltipState::Loading, None),
    };
    GemTooltipCard::new(name_spec, state).framed().art(art)
}

impl Render for GemSelect {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let manifest = gem_art_manifest(&self.session, cx);
        let base_id = self
            .current_gem
            .as_ref()
            .and_then(|gem| gem.base_id.as_deref());
        let icon = gem_icon(manifest.as_deref(), base_id, ROW_ICON_PX, window, cx);
        let theme = Theme::get(cx);
        let disabled = self.is_disabled();
        let show_kind_buttons = self.hovered_box && !self.open && !disabled;
        let show_sorting = self.open && self.ranking.loading;
        let choice_tooltip = self.render_choice_tooltip(cx);
        let closed_tooltip = self.render_closed_tooltip(window, cx);

        div()
            .id(SharedString::from(format!(
                "gem-select-{}-{}",
                self.group_index, self.gem_index
            )))
            .debug_selector({
                let idx = self.gem_index;
                move || format!("gem-select-slot-{idx}")
            })
            .relative()
            .w_full()
            .on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                let locked = this.sync_closed_lock(window, cx);
                this.hovered_box = *hovered;
                if *hovered && !this.open && !locked {
                    this.ensure_closed_tooltip(cx);
                }
                cx.emit(GemSelectEvent::RowActive(*hovered || this.open));
                cx.notify();
            }))
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if !this.is_disabled() {
                        // The icon is outside the input, and the shell takes the focus of a click.
                        let handle = this.input.read(cx).focus_handle(cx);
                        window.focus(&handle, cx);
                        window.prevent_default();
                    }
                    if this.open {
                        this.show_all_kinds(cx);
                    } else {
                        this.open_dropdown(None, cx);
                    }
                }),
            )
            .child(bounds_probe(Rc::clone(&self.box_bounds)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon.when(self.current_gem.is_none(), |icon| {
                        icon.flex().items_center().justify_center().child(
                            Icon::new(IconName::Plus)
                                .size(px(18.))
                                .color(theme.colors.text_muted),
                        )
                    }))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(self.input.clone())
                            .when(show_kind_buttons, |el| {
                                el.child(self.render_kind_buttons(cx))
                            })
                            .when(show_sorting, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top(px(3.))
                                        .right(px(4.))
                                        .text_size(theme.text.small)
                                        .text_color(theme.colors.text_muted)
                                        .child("Sorting"),
                                )
                            }),
                    ),
            )
            .when(self.open, |el| el.child(self.render_dropdown(cx)))
            .when_some(choice_tooltip, ParentElement::child)
            .when_some(closed_tooltip, ParentElement::child)
    }
}

fn kind_button(
    label: &'static str,
    kind: GemKindFilter,
    group_index: usize,
    gem_index: usize,
    cx: &Context<GemSelect>,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let title = match kind {
        GemKindFilter::Active => "Only show Active gems",
        GemKindFilter::Support => "Only show Support gems",
    };
    div()
        .id(SharedString::from(format!(
            "gem-kind-{label}-{group_index}-{gem_index}"
        )))
        .debug_selector(move || format!("gem-kind-{label}-slot-{gem_index}"))
        .role(Role::Button)
        .aria_label(title)
        .tooltip(move |_, cx| cx.new(|_| TextTooltip(title.into())).into())
        .w(px(16.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.5))
        .text_color(theme.colors.text_muted)
        .cursor_pointer()
        .hover(|s| {
            s.text_color(theme.colors.text)
                .bg(theme.controls.button.bg.hover)
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                let handle = this.input.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
                this.open_dropdown(Some(kind), cx);
            }),
        )
        .child(label)
}
