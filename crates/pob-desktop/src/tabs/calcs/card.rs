//! A section card of the Calcs tab: a heading with the main value for each sub-section, and its
//! rows. Collapsing the first heading hides the whole card below it.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    App, Bounds, ClickEvent, Context, Div, Entity, FontWeight, Hsla, Pixels, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};
use pob_build::{CalcSectionView, CalcSubSectionView, TextSpan};
use pob_format::search::SearchQuery;
use pob_session::views::calcs_tab::{label_matches_search, shown_rows};
use rubigo::{FocusableRow, Icon, IconName, TextTooltip, Theme};

use super::cells::{CellFocus, search_match_color};
use super::overlays::CalcsOverlays;
use super::switcher::{FlashTarget, occurrence};
use super::table::render_rows;
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::colors;

/// Width in pixels of the label column.
pub(crate) const LABEL_COLUMN_WIDTH: f32 = 134.0;
/// Text size of the tables.
pub(crate) const TABLE_TEXT_SIZE: f32 = 12.8;
const HEADING_TEXT_SIZE: f32 = 13.6;
/// Text size of the main value of a card.
const MAIN_VALUE_TEXT_SIZE: f32 = 20.0;
/// Space at the left and the right of the text of a card.
pub(super) const CARD_PADDING: f32 = 12.8;

/// Collapsed state of sub-sections that the user changed, by section and sub-section id.
pub(super) type CollapseOverrides = HashMap<(String, String), bool>;

/// Called with the window bounds of the card to pop it out.
pub(super) type PopOut = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;

/// Called with the window bounds of the outlined stat at each paint.
pub(super) type StatProbe = Rc<dyn Fn(Bounds<Pixels>, &mut App)>;

/// What a card needs besides its section.
pub(super) struct CardContext<'a> {
    /// Prefix of the element ids, unique for the page and each overlay.
    pub(super) id_prefix: &'a str,
    /// The search, which limits the rows. It is empty for overlays.
    pub(super) search: &'a SearchQuery,
    /// Owner of the collapse overrides.
    pub(super) overlays: &'a Entity<CalcsOverlays>,
    /// Collapse overrides.
    pub(super) collapse: &'a CollapseOverrides,
    /// Pops the card out, for a card of the page.
    pub(super) pop_out: Option<PopOut>,
    /// The stat that the tab went to, which has an outline.
    pub(super) flash: Option<&'a FlashTarget>,
    /// Gets the bounds of the outlined stat, while the page scrolls to it.
    pub(super) flash_probe: Option<StatProbe>,
}

impl CardContext<'_> {
    /// Whether `sub` is collapsed. A search shows its matches in collapsed parts too.
    fn collapsed(&self, section: &str, sub: &CalcSubSectionView) -> bool {
        self.search.is_empty() && is_collapsed(self.collapse, section, sub)
    }

    /// Whether row `index` of `sub` has the outlined stat.
    pub(super) fn is_flashed(&self, section: &str, sub: &CalcSubSectionView, index: usize) -> bool {
        self.flash.is_some_and(|FlashTarget { stat, .. }| {
            stat.section == section
                && stat.sub_section == sub.id
                && sub.rows.get(index).and_then(|row| row.label.as_ref()) == Some(&stat.label)
                && occurrence(&sub.rows, index) == stat.occurrence
        })
    }

    pub(super) fn label_color(&self, label: &str, fallback: Hsla) -> Hsla {
        if label_matches_search(label, self.search) {
            search_match_color()
        } else {
            fallback
        }
    }
}

/// Whether `sub` is collapsed: the change of the user, else the state of the build.
pub(super) fn is_collapsed(
    overrides: &CollapseOverrides,
    section: &str,
    sub: &CalcSubSectionView,
) -> bool {
    overrides
        .get(&(section.to_owned(), sub.id.clone()))
        .copied()
        .unwrap_or(sub.collapsed)
}

/// The icon button of a heading with its accessible `label`.
pub(super) fn header_button(
    id: impl Into<SharedString>,
    icon: IconName,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(|| selector)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(theme.border.radius)
        .focusable_row(theme)
        .cursor_pointer()
        .hover(|style| style.bg(theme.controls.button.bg.hover))
        .child(Icon::new(icon).size(px(15.)).color(theme.colors.text_muted))
}

/// The bold title of a card part, in `color`.
pub(crate) fn card_title(label: &str, color: Hsla) -> Div {
    div()
        .text_size(px(HEADING_TEXT_SIZE))
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .whitespace_nowrap()
        .child(format!("{label}:"))
}

/// The frame of a card.
pub(super) fn card_frame(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .overflow_hidden()
        .rounded(theme.border.panel_radius)
        .bg(theme.colors.surface)
        .border(theme.border.width)
        .border_color(theme.colors.hairline)
}

/// The open breakdown of a view `V` that shows cards, and how to reach it from `V`.
pub(super) struct CardCells<'a, V> {
    /// The open breakdown.
    pub(super) focus: &'a CellFocus,
    /// Reaches the open breakdown from the view.
    pub(super) get: fn(&mut V) -> &mut CellFocus,
}

impl<V> Clone for CardCells<'_, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for CardCells<'_, V> {}

/// A text of colored `spans` with the font of its parent.
pub(super) fn value_text(spans: &[TextSpan], color: Hsla) -> Div {
    div().flex().flex_wrap().min_w_0().children(
        spans
            .iter()
            .filter(|span| !span.text.is_empty())
            .map(|span| {
                div()
                    .min_w_0()
                    .text_color(colors::tone_color(span.color.as_deref(), color))
                    .child(span.text.clone())
            }),
    )
}

/// Renders the parts of the card of `section`. The caller gives the frame and the width.
pub(super) fn render_section_card<V: 'static>(
    section: &CalcSectionView,
    context: &CardContext<'_>,
    cells: CardCells<'_, V>,
    cx: &Context<V>,
) -> Div {
    let theme = Theme::get(cx);
    let first_collapsed = section
        .sub_sections
        .first()
        .is_some_and(|sub| context.collapsed(&section.id, sub));
    let count = if first_collapsed {
        1
    } else {
        section.sub_sections.len()
    };
    // The section color is the default color of the values of the card.
    let text = colors::tone_color(Some(&section.color), theme.colors.text);
    let searching = !context.search.is_empty();
    let shown = section
        .sub_sections
        .iter()
        .take(count)
        .enumerate()
        .map(|(index, sub)| (index, sub, shown_rows(sub, context.search)))
        .filter(|(index, sub, rows)| {
            !rows.is_empty() || (!searching && (*index == 0 || !sub.extra.is_empty()))
        });
    let parts = shown.enumerate().map(|(position, (index, sub, rows))| {
        let collapsed = context.collapsed(&section.id, sub);
        let heading = render_heading(section, sub, index, collapsed, text, context, theme);
        let part = div()
            .flex()
            .flex_col()
            .px(px(CARD_PADDING))
            .when(position > 0, |part| {
                part.border_t_1().border_color(theme.colors.hairline)
            })
            .child(heading);
        if collapsed {
            part.pb(px(4.))
        } else {
            let rows = render_rows(section, sub, &rows, text, context, cells, cx);
            part.pb(px(10.)).children(rows)
        }
    });
    div()
        .flex()
        .flex_col()
        .text_size(theme.text.compact)
        .line_height(gpui::relative(theme.text.line_height))
        .text_color(text)
        .children(parts)
}

fn render_heading(
    section: &CalcSectionView,
    sub: &CalcSubSectionView,
    index: usize,
    collapsed: bool,
    text: Hsla,
    context: &CardContext<'_>,
    theme: &Theme,
) -> Div {
    let first = index == 0;
    let title = div()
        .flex_1()
        .min_w_0()
        .font_family(theme.text.heading_family.clone())
        .font_weight(theme.text.section_weight)
        .text_size(if first {
            theme.text.heading
        } else {
            theme.text.compact
        })
        .text_color(context.label_color(&sub.label, theme.colors.text))
        .child(sub.label.clone());
    let main_value = (!sub.extra.is_empty()).then(|| value_text(&sub.extra, text));
    let row = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .pt(px(if first { 8. } else { 6. }))
        .pb(px(4.))
        .child(title);
    if first {
        let row = row.children(render_actions(
            section, sub, first, collapsed, context, theme,
        ));
        return div()
            .flex()
            .flex_col()
            .child(row)
            .children(main_value.map(|value| {
                value
                    .pb(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(MAIN_VALUE_TEXT_SIZE))
            }));
    }
    row.children(main_value.map(|value| value.font_weight(FontWeight::SEMIBOLD)))
        .children(render_actions(
            section, sub, first, collapsed, context, theme,
        ))
}

/// The buttons of a heading. A search shows every part expanded, so it has no collapse button.
fn render_actions(
    section: &CalcSectionView,
    sub: &CalcSubSectionView,
    first: bool,
    collapsed: bool,
    context: &CardContext<'_>,
    theme: &Theme,
) -> Vec<Stateful<Div>> {
    let prefix = format!("{}-{}-{}", context.id_prefix, section.id, sub.id);
    let tooltip = |button: Stateful<Div>, tip: SharedString| {
        button.tooltip(move |_, cx| cx.new(|_| TextTooltip(tip.clone())).into())
    };
    let mut actions = Vec::new();
    if let Some(pop_out) = context.pop_out.clone().filter(|_| first) {
        let probe = Rc::new(Cell::new(Bounds::default()));
        let read = Rc::clone(&probe);
        let label = SharedString::from(format!("Pop out {}", sub.label));
        let id = format!("{prefix}-pop-out");
        let button = header_button(id, IconName::PictureInPicture2, label, theme)
            .on_click(move |_: &ClickEvent, window, cx| pop_out(read.get(), window, cx))
            .child(bounds_probe(move |area, _| probe.set(area)));
        actions.push(tooltip(
            button,
            "Pop out: keep this card open over every page.".into(),
        ));
    }
    if context.search.is_empty() {
        let (icon, verb) = if collapsed {
            (IconName::ChevronRight, "Expand")
        } else {
            (IconName::ChevronDown, "Collapse")
        };
        let label = SharedString::from(format!("{verb} {}", sub.label));
        let overlays = context.overlays.clone();
        let (section_id, sub_id) = (section.id.clone(), sub.id.clone());
        let id = format!("{prefix}-toggle");
        let button = header_button(id, icon, label.clone(), theme).on_click(move |_, _, cx| {
            overlays.update(cx, |overlays, cx| {
                overlays.set_collapsed(&section_id, &sub_id, !collapsed, cx);
            });
        });
        actions.push(tooltip(button, label));
    }
    actions
}

/// A table cell: 1 px by 4 px padding and a bottom line.
pub(crate) fn table_cell(width: f32) -> Div {
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .px(px(4.))
        .py(px(1.))
        .overflow_hidden()
        .border_b_1()
        .border_color(colors::border())
}

/// The label cell of a row, right-aligned in `color`.
pub(crate) fn row_label(label: &str, color: Hsla, width: f32) -> Div {
    row_heading(format!("{label}:"), color, width)
}

/// The right-aligned heading cell of a row with the text `text` as it is.
pub(crate) fn row_heading(text: impl Into<SharedString>, color: Hsla, width: f32) -> Div {
    table_cell(width)
        .flex()
        .justify_end()
        .text_color(color)
        .child(text.into())
}
