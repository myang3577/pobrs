//! Drawing of one option: a check box as a tile, another option as a row with its control.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Role,
    SharedString, Styled, Toggled, div, prelude::*, px, relative,
};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use rubigo::{FocusableRow, Theme, outline};

use super::super::ConfigTab;
use super::super::effects::Effect;
use super::super::page::Entry;
use super::super::row::OptionModel;
use super::super::subject::Subject;
use crate::widgets::colors;
use crate::widgets::context_menu::object_menu;

/// Height of a tile. All tiles have it, so that a count that appears moves no tile.
const TILE_HEIGHT: f32 = 60.;
/// Padding of a tile, and the gap between its icon and its text.
const TILE_PADDING: f32 = 10.;
const TILE_GAP: f32 = 8.;
/// Size of the field of a count in its tile.
const COUNT_WIDTH: f32 = 64.;
const COUNT_INSET: f32 = 4.;
/// Gap between the maximum of a number and the edge of its field.
const NOTE_INSET: f32 = 6.;
/// Least height of the row of an option.
const ROW_HEIGHT: f32 = 34.;
/// Width of a number field, and largest width of a list, in a row.
const NUMBER_WIDTH: f32 = 96.;
const LIST_WIDTH: f32 = 260.;

/// The color of a name: green when a source grants the condition, red when invalid.
fn name_color(option: &OptionModel, normal: Hsla) -> Hsla {
    if option.invalid {
        colors::danger()
    } else if option.active_source {
        colors::ok()
    } else {
        normal
    }
}

/// The red frame of a control whose value the build cannot use. It takes no space.
fn invalid_frame(option: &OptionModel, theme: &Theme) -> Option<Div> {
    option.invalid.then(|| {
        div()
            .absolute()
            .inset_0()
            .rounded(theme.border.radius)
            .border_1()
            .border_color(colors::danger())
    })
}

/// The maximum of a number at the right side of its field.
fn maximum_note(maximum: &str, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(|| "config-maximum".to_owned())
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(NOTE_INSET))
        .flex()
        .items_center()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_dim)
        .child(format!("/{maximum}"))
}

impl ConfigTab {
    /// The second line of a tile: what the option gives to the build.
    fn render_effect(&self, option: &OptionModel, cx: &App) -> Div {
        let muted = Theme::get(cx).colors.text_muted;
        let line = div().flex().gap(px(4.)).text_color(muted);
        if option.invalid {
            return line.text_color(colors::danger()).child("Not used");
        }
        match self.effects.read(cx).get(&option.option.id) {
            Effect::Pending => line,
            Effect::NoChange => line.child("No change now"),
            Effect::Change(effect) => {
                let color = if effect.improved {
                    colors::ok()
                } else {
                    colors::stat_negative()
                };
                line.child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color)
                        .child(effect.change.clone()),
                )
                .child(div().min_w_0().truncate().child(effect.stat))
            }
        }
    }

    fn render_check(&self, entry: &Entry, subject: Subject, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let option = &entry.option;
        let (id, on, color) = (option.option.id.clone(), option.is_on(), subject.color());
        let selector = id.clone();
        let color = if option.invalid {
            colors::danger()
        } else {
            color
        };
        let (fill, line, icon) = if on {
            (color.opacity(0.26), color.opacity(0.75), color)
        } else {
            (
                theme.colors.background,
                theme.colors.hairline,
                theme.colors.text_muted,
            )
        };
        let text = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .text_color(name_color(option, theme.colors.text))
                    .when(on, |name| name.font_weight(FontWeight::SEMIBOLD))
                    .child(option.name.clone()),
            )
            .child(
                self.render_effect(option, cx)
                    .text_size(theme.text.small)
                    .h(theme.text.small * theme.text.line_height)
                    .overflow_hidden()
                    // Beside a count, a stat that does not fit goes away in place of a cut word.
                    .when(entry.count.is_some(), |line| {
                        line.flex_wrap().mr(px(COUNT_WIDTH))
                    }),
            );
        div()
            .id(SharedString::from(format!("config-check-{id}")))
            .debug_selector(move || format!("config-check-{selector}"))
            .role(Role::CheckBox)
            .aria_label(option.option.label.clone())
            .aria_toggled(Toggled::from(on))
            .focusable_row(theme)
            .cursor_pointer()
            .size_full()
            .flex()
            .items_center()
            .gap(px(TILE_GAP))
            .px(px(TILE_PADDING))
            .rounded(theme.border.radius)
            .border_1()
            .border_color(line)
            .bg(fill)
            .hover(|tile| {
                tile.border_color(if on {
                    color
                } else {
                    theme.colors.border_strong
                })
            })
            .on_click(cx.listener(move |tab, _, _, cx| {
                tab.apply(&id, Some(&ConfigOptionValue::Bool(!on)), cx);
            }))
            .child(self.render_icon(entry, icon, on))
            .child(text)
            .into_any_element()
    }

    /// The field of the count of a tile, at its bottom right corner.
    fn render_count(&self, count: &OptionModel, cx: &Context<Self>) -> AnyElement {
        let field = self.render_control(count, cx).into_any_element();
        div()
            .absolute()
            .right(px(COUNT_INSET))
            .bottom(px(COUNT_INSET))
            .w(px(COUNT_WIDTH))
            .occlude()
            .child(Self::with_menu(
                &count.option.id,
                self.option_frame(count, field, cx),
                cx,
            ))
            .into_any_element()
    }

    fn render_control(&self, option: &OptionModel, cx: &Context<Self>) -> Div {
        let id = option.option.id.clone();
        div()
            .debug_selector(move || format!("config-control-{id}"))
            .relative()
            .children(
                self.controls
                    .get(&option.option.id)
                    .map(|(_, control)| control.element()),
            )
            .children(
                option
                    .maximum_note()
                    .map(|maximum| maximum_note(maximum, cx)),
            )
            .children(invalid_frame(option, Theme::get(cx)))
    }

    /// The element of an option: its hover, its focus, and its tooltip.
    fn option_frame(
        &self,
        option: &OptionModel,
        child: AnyElement,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id = option.option.id.clone();
        let selector = id.clone();
        let (reveals, marked) = (self.reveal.waits_for(&id), self.reveal.marks(&id));
        let theme = Theme::get(cx);
        div()
            .id(SharedString::from(format!("config-option-{id}")))
            .debug_selector(move || format!("config-option-{selector}"))
            .relative()
            .rounded(theme.border.radius)
            .when_some(self.row_focus.get(&id), |row, focus| {
                row.track_focus(&focus.handle)
            })
            .on_hover(cx.listener(move |tab, hovered: &bool, _, cx| {
                tab.set_hovered(&id, *hovered, cx);
            }))
            .child(child)
            .when(marked, |row| {
                row.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(theme.border.radius)
                        .shadow(outline(theme.colors.accent, theme.border.focus_width)),
                )
            })
            .child(self.place_probe(option, reveals, cx))
            .children(self.render_tooltip(option, cx))
    }

    /// `frame` of the option with `id` with its menu.
    fn with_menu(id: &str, frame: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        let tab = cx.weak_entity();
        let key = SharedString::from(format!("config-menu-{id}"));
        let id = id.to_owned();
        object_menu(key, frame, move |_, cx| {
            tab.update(cx, |tab, cx| tab.option_menu(&id, cx))
                .unwrap_or_default()
        })
        .into_any_element()
    }

    /// A check box as a tile, with the count of its stacks.
    pub(super) fn render_tile(
        &self,
        entry: &Entry,
        subject: Subject,
        cx: &Context<Self>,
    ) -> AnyElement {
        let id = entry.option.option.id.as_str();
        let tile = self.render_check(entry, subject, cx);
        let frame = self
            .option_frame(&entry.option, tile, cx)
            .h(px(TILE_HEIGHT));
        div()
            .relative()
            .min_w_0()
            .child(Self::with_menu(id, frame, cx))
            .children(
                entry
                    .count
                    .as_ref()
                    .map(|count| self.render_count(count, cx)),
            )
            .into_any_element()
    }

    /// A number or list option as a row: its icon, its name, and its control.
    pub(super) fn render_row(
        &self,
        entry: &Entry,
        subject: Subject,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let option = &entry.option;
        let (icon, name) = if option.value.changed {
            (subject.color(), theme.colors.text)
        } else {
            (theme.colors.text_dim, theme.colors.text_muted)
        };
        let control = self.render_control(option, cx).flex_none();
        let control = if option.option.kind == ConfigOptionKind::List {
            control.w(relative(0.5)).max_w(px(LIST_WIDTH))
        } else {
            control.w(px(NUMBER_WIDTH))
        };
        let row = div()
            .flex()
            .items_center()
            .gap(px(TILE_GAP))
            .min_h(px(ROW_HEIGHT))
            .child(self.render_icon(entry, icon, option.value.changed))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(name_color(option, name))
                    .child(option.name.clone()),
            )
            .child(control)
            .into_any_element();
        Self::with_menu(&option.option.id, self.option_frame(option, row, cx), cx)
    }
}
