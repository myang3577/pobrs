//! The open list of [`super::GemSelect`]: the search field, the heading, and the gems with the
//! change of damage of each one.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    Action, Anchor, AnyElement, App, Context, Div, Hsla, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Role, SharedString, Styled, Window, anchored, deferred, div, prelude::*, px,
    uniform_list,
};
use pob_build::{GemOption, GemRankEntry};
use pob_core::build_xml::GemSortField;
use pob_format::localize_number;
use pob_session::views::skill_views::gem_search::{GemListScope, GemSort};
use rubigo::{FocusNext, FocusPrevious, Scrollbar, Theme};

use super::super::gem_icon::{FIELD_ICON_PX, gem_art_manifest, gem_icon};
use super::super::gem_option::{GemOptionRow, OPTION_HEIGHT_PX};
use super::super::percent::{percent_color, percent_text};
use super::super::previews::bounds_probe;
use super::{GemSelect, OpenList};

const LIST_WIDTH_PX: f32 = 360.0;
const LIST_MAX_HEIGHT_PX: f32 = 306.0;

/// The change of the stat that a row shows. A gem that adds a stat which the build does not have
/// shows the number, because it has no percent.
fn change(entry: &GemRankEntry, theme: &Theme) -> Option<(String, Hsla)> {
    let delta = entry.delta?;
    if let Some(percent) = entry.percent {
        return Some((percent_text(percent), percent_color(percent, theme)));
    }
    let color = percent_color(delta, theme);
    let text = if delta == 0.0 {
        percent_text(0.0)
    } else {
        localize_number(&format!("{delta:+.0}"))
    };
    Some((text, color))
}

impl GemSelect {
    /// The open list under the gem field.
    pub(super) fn render_list(&self, list: &OpenList, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let bounds = self.box_bounds.get();
        let trigger_bounds = Rc::clone(&self.box_bounds);
        let panel = div()
            .id(SharedString::from(format!(
                "gem-list-{}-{}",
                self.group_index, self.gem_index
            )))
            .debug_selector(|| "gem-list".to_owned())
            .track_focus(&self.list_focus)
            .occlude()
            .w(px(LIST_WIDTH_PX))
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border_strong)
            .rounded(theme.border.panel_radius)
            .shadow_lg()
            .text_size(theme.text.size)
            .on_key_down(cx.listener(Self::on_list_key_down))
            // Capture runs before the search field moves the focus itself.
            .capture_action(cx.listener(Self::leave::<FocusNext>))
            .capture_action(cx.listener(Self::leave::<FocusPrevious>))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // A click on the closed field closes the list itself.
                    if !trigger_bounds.get().contains(&event.position) {
                        this.close(window, cx);
                    }
                }),
            )
            .child(bounds_probe(Rc::clone(&self.list_bounds)))
            .child(list.input.clone())
            .child(self.render_heading(cx))
            .child(self.render_rows(cx));
        deferred(
            anchored()
                .attach(bounds, Anchor::BottomLeft)
                .anchor(Anchor::TopLeft)
                .snap_to_window_with_margin(px(4.))
                .child(div().pt(px(4.)).child(panel)),
        )
        .with_priority(rubigo::layers::POPOVER)
        .into_any_element()
    }

    /// Closes the list and moves the focus from the closed field.
    fn leave<A: Action + Clone>(
        &mut self,
        action: &A,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        self.close(window, cx);
        window.dispatch_action(Box::new(action.clone()), cx);
    }

    /// What the list has, and the stat that the numbers at the right show.
    fn render_heading(&self, cx: &App) -> Div {
        let theme = Theme::get(cx);
        let options = self.visibility(cx).options;
        let searches = self.searches();
        let ranked = searches || self.scope == GemListScope::Supports;
        let stat = if self.ranking.loading {
            "Calculating..."
        } else if options.sort_gems_by_dps_field == GemSortField::TotalEhp {
            "Effective hit pool"
        } else {
            "Damage"
        };
        div()
            .flex()
            .justify_between()
            .px(px(8.))
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted)
            .child(self.scope.heading(searches, options.sort_gems_by_dps))
            .when(ranked, |row| {
                row.child(
                    div()
                        .debug_selector(move || format!("gem-list-stat-{stat}"))
                        .child(stat),
                )
            })
    }

    fn render_rows(&self, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let count = self.filtered_indices.len();
        if count == 0 {
            return div()
                .px(px(8.))
                .py(px(6.))
                .text_color(theme.colors.text_muted)
                .child("No gem matches")
                .into_any_element();
        }
        let (group, gem) = (self.group_index, self.gem_index);
        let total = px(OPTION_HEIGHT_PX) * count;
        let max = px(LIST_MAX_HEIGHT_PX);
        let rows = uniform_list(
            SharedString::from(format!("gem-list-rows-{group}-{gem}")),
            count,
            cx.processor(|this, range: Range<usize>, window, cx| {
                let manifest = gem_art_manifest(&this.session, cx);
                let sort = this.sort(cx);
                range
                    .filter_map(|row| {
                        let gem = this.option_at(row)?;
                        let base_id = Some(gem.base_id.as_str());
                        let icon =
                            gem_icon(manifest.as_deref(), base_id, FIELD_ICON_PX, window, cx);
                        Some(this.render_row(row, gem, icon, &sort, cx))
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll_handle)
        .h(total.min(max))
        .flex_1()
        .min_w_0();
        div()
            .id("gem-list")
            .flex()
            .w_full()
            .role(Role::ListBox)
            .child(rows)
            .when(total > max, |el| {
                el.child(Scrollbar::vertical(
                    SharedString::from(format!("gem-list-scrollbar-{group}-{gem}")),
                    &self.scroll_handle,
                ))
            })
            .into_any_element()
    }

    fn render_row(
        &self,
        row: usize,
        gem: &GemOption,
        icon: Div,
        sort: &GemSort<'_>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let option = GemOptionRow {
            list: "gem-option",
            row,
            highlighted: self.highlighted == Some(row),
            chosen: self.is_current(gem),
        };
        let change = sort.entry(gem).and_then(|entry| change(entry, theme));
        option
            .render(gem, icon, theme)
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.highlight(row, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.pick_at(row, window, cx);
                }),
            )
            .when_some(change, |el, (text, color)| {
                el.child(
                    div()
                        .debug_selector({
                            let text = text.clone();
                            move || format!("gem-option-change-{row}-{text}")
                        })
                        .flex_none()
                        .text_color(color)
                        .child(text),
                )
            })
    }
}
