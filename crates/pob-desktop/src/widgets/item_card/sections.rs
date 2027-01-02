//! The blocks of an item card below the header: database lines, stats, runes, enchants,
//! implicits, explicits, cluster jewel nodes, flags, flavour text, and effective stats. Each block
//! shows only when it has lines.

use std::ops::Range;

use gpui::{
    AnyElement, AppContext, Div, ElementId, HighlightStyle, Hsla, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledText, div,
    prelude::FluentBuilder, px, rgb, rgba,
};
use pob_core::item::card::CardLineKind;
use pob_session::views::items::card::{DisplayMod, ItemDisplay};
use rubigo::Theme;

use super::LineToggle;
use super::lines::{
    class_line, cluster_block, database_block, effective_block, flavour_block, note_lines,
    note_shows, radius_line, requirements_line,
};
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::keywords::KeywordText;
use rubigo::TextTooltip;

/// Color of a modified value and of an explicit modifier.
pub(crate) const VALUE: u32 = 0x88_88_ff;

/// Color of a state flag, such as `Corrupted`.
pub(crate) const FLAG_COLOR: u32 = 0xd0_20_20;

pub(crate) fn kind_color(kind: CardLineKind) -> Hsla {
    match kind {
        CardLineKind::Explicit => rgb(VALUE),
        CardLineKind::Implicit => rgb(0xa0_a0_ff),
        CardLineKind::Enchant | CardLineKind::Crafted => rgb(0xb8_da_f2),
        CardLineKind::Fractured => rgb(0xa2_91_62),
        CardLineKind::Rune => rgb(0x93_c5_fd),
    }
    .into()
}

pub(crate) fn value_color(modified: bool, theme: &Theme) -> Hsla {
    if modified {
        rgb(VALUE).into()
    } else {
        theme.colors.text
    }
}

/// A centered line of `parts`, each in its own color.
pub(crate) fn line(parts: &[(&str, Hsla)], base: Hsla) -> AnyElement {
    div()
        .w_full()
        .text_color(base)
        .child(styled_parts(parts))
        .into_any_element()
}

/// The text of `parts`, each in its own color.
fn styled_parts(parts: &[(&str, Hsla)]) -> StyledText {
    let mut text = String::new();
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for (part, color) in parts {
        let start = text.len();
        text.push_str(part);
        runs.push((
            start..text.len(),
            HighlightStyle {
                color: Some(*color),
                ..HighlightStyle::default()
            },
        ));
    }
    StyledText::new(text).with_highlights(runs)
}

/// The icons before the lines of a card. A line whose art is not loaded has none.
pub(super) struct LineIcons {
    /// One entry per rune.
    pub(super) runes: Vec<Option<AnyElement>>,
    pub(super) catalyst: Option<AnyElement>,
}

/// A line of `text` after `icon`.
fn icon_line(icon: Option<AnyElement>, centered: bool, text: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .when(centered, Styled::justify_center)
        .items_center()
        .gap(px(4.))
        .children(icon)
        .child(div().min_w_0().child(text))
}

/// The characters of a modifier line that fit on one line of the card, to estimate its wraps.
const LINE_CHARS: usize = 48;

/// A block of the card, with its estimated count of text lines for the columns of a tall card.
pub(super) struct CardBlock {
    /// The estimated count of text lines.
    pub(super) lines: usize,
    /// The lines of the block.
    pub(super) content: AnyElement,
}

/// What a card shows besides its item text and its computed card.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct CardExtras {
    /// Whether the card shows the database lines.
    pub(super) database: bool,
    /// `[Str, Dex, Int]` that the jewel counts in the radius of its tree socket.
    pub(super) radius: Option<[Option<f64>; 3]>,
}

fn stats_block(
    display: &ItemDisplay,
    extras: CardExtras,
    (catalyst_icon, centered): (Option<AnyElement>, bool),
    theme: &Theme,
) -> Option<CardBlock> {
    let muted = theme.colors.text_muted;
    let mut lines = Vec::new();
    if let Some(type_line) = &display.type_line {
        lines.push(line(&[(type_line, muted)], theme.colors.text));
    }
    if let Some(catalyst) = &display.catalyst {
        let text = styled_parts(&[
            ("Catalyst: ", muted),
            (&catalyst.to_string(), rgb(VALUE).into()),
        ]);
        lines.push(icon_line(catalyst_icon, centered, text).into_any_element());
    }
    for property in &display.properties {
        let label = format!("{}: ", property.label);
        lines.push(line(
            &[
                (&label, muted),
                (&property.value, value_color(property.modified, theme)),
            ],
            theme.colors.text,
        ));
    }
    lines.extend(class_line(display, theme));
    lines.extend(extras.radius.and_then(|values| radius_line(values, theme)));
    for usage in &display.usage {
        lines.push(line(
            &[(&usage.text, value_color(usage.modified, theme))],
            theme.colors.text,
        ));
    }
    lines.extend(requirements_line(display, theme));
    column(lines)
}

/// A block of `lines`, each one text line high. `None` without lines.
pub(super) fn column(lines: Vec<AnyElement>) -> Option<CardBlock> {
    let count = lines.len();
    wrapped_column(count, lines)
}

/// A block of `lines`, `count` text lines high. `None` without lines.
fn wrapped_column(count: usize, lines: Vec<AnyElement>) -> Option<CardBlock> {
    (!lines.is_empty()).then(|| CardBlock {
        lines: count,
        content: div()
            .w_full()
            .flex()
            .flex_col()
            .children(lines)
            .into_any_element(),
    })
}

/// What the pointer does on the modifier lines of a card.
#[derive(Clone, Copy)]
pub(super) struct ModLineControls<'a> {
    /// The id of the card.
    pub(super) card: &'a ElementId,
    /// Turns a line on or off on a click.
    pub(super) toggle: Option<&'a LineToggle>,
    /// Whether the keyword popups and the reminder texts show. The tooltip of the toggle would
    /// cover the popups.
    pub(super) inspecting: bool,
    pub(super) reminders: bool,
    /// Whether the lines are centered, as in the game, else they start at the left.
    pub(super) centered: bool,
}

fn mod_line(
    item: &DisplayMod,
    id: ElementId,
    controls: ModLineControls<'_>,
    theme: &Theme,
) -> AnyElement {
    let color = if item.disabled {
        theme.colors.text_muted
    } else if !item.supported {
        colors::stat_negative()
    } else {
        kind_color(item.kind)
    };
    let text = div()
        .debug_selector(|| format!("{id}-text"))
        .min_w_0()
        .when(item.disabled, Styled::line_through)
        .when(
            item.kind == CardLineKind::Enchant && item.supported && !item.disabled,
            Styled::italic,
        )
        .child(KeywordText::new("text", item.text.clone()));
    let note = (!item.supported).then(|| div().text_size(px(12.5)).child("\u{a0}(not supported)"));
    let row = div()
        .id(id)
        .w_full()
        .flex()
        .flex_wrap()
        .when(controls.centered, Styled::justify_center)
        .items_baseline()
        .text_color(color)
        .child(text)
        .children(note);
    match (controls.toggle, item.source) {
        (Some(toggle), Some(source)) => {
            let toggle = toggle.clone();
            let tip: SharedString = if item.disabled {
                "Click to turn this line on".into()
            } else {
                "Click to turn this line off".into()
            };
            // Pressed turns the line off, as upstream's toggle does.
            row.toggle_button(item.disabled)
                .aria_label(item.text.clone())
                .cursor_pointer()
                .hover(|style| style.bg(rgba(0xff_ff_ff_26)))
                .when(!controls.inspecting, |row| {
                    row.tooltip(move |_, cx| cx.new(|_| TextTooltip(tip.clone())).into())
                })
                .on_click(move |_, window, cx| toggle(source, window, cx))
                .into_any_element()
        }
        _ => row.into_any_element(),
    }
}

fn mod_block(
    mods: &[DisplayMod],
    prefix: &str,
    controls: ModLineControls<'_>,
    theme: &Theme,
) -> Option<CardBlock> {
    let reminders = controls.reminders || controls.inspecting;
    let text_lines = |text: &str| text.chars().count().div_ceil(LINE_CHARS).max(1);
    let count = mods
        .iter()
        .map(|item| {
            let notes = item
                .notes
                .iter()
                .filter(|note| note_shows(note, reminders))
                .map(|note| text_lines(&note.text));
            text_lines(&item.text) + notes.sum::<usize>()
        })
        .sum();
    wrapped_column(
        count,
        mods.iter()
            .enumerate()
            .flat_map(|(index, item)| {
                let line_id = ElementId::NamedChild(
                    std::sync::Arc::new(controls.card.clone()),
                    format!("{prefix}-{index}").into(),
                );
                std::iter::once(mod_line(item, line_id.clone(), controls, theme)).chain(note_lines(
                    &item.notes,
                    line_id,
                    reminders,
                    theme,
                ))
            })
            .collect(),
    )
}

/// The contents of the blocks of `display`, in card order.
pub(super) fn blocks(
    display: &ItemDisplay,
    controls: ModLineControls<'_>,
    extras: CardExtras,
    icons: LineIcons,
    theme: &Theme,
) -> Vec<CardBlock> {
    let runes = column(
        display
            .runes
            .iter()
            .zip(icons.runes)
            .map(|(rune, icon)| {
                icon_line(icon, controls.centered, format!("Rune: {rune}"))
                    .text_color(kind_color(CardLineKind::Rune))
                    .into_any_element()
            })
            .collect(),
    );
    let flags = column(
        display
            .flags
            .iter()
            .map(|flag| {
                div()
                    .w_full()
                    .text_color(rgb(FLAG_COLOR))
                    .child(flag.clone())
                    .into_any_element()
            })
            .collect(),
    );
    [
        extras
            .database
            .then(|| database_block(display, theme))
            .flatten(),
        stats_block(display, extras, (icons.catalyst, controls.centered), theme),
        runes,
        mod_block(&display.enchants, "enchant", controls, theme),
        mod_block(&display.implicits, "implicit", controls, theme),
        mod_block(&display.explicits, "explicit", controls, theme),
        cluster_block(&display.cluster_nodes, theme),
        flags,
        flavour_block(&display.flavour),
        display
            .effective
            .as_ref()
            .map(|stats| effective_block(stats, theme)),
    ]
    .into_iter()
    .flatten()
    .collect()
}
