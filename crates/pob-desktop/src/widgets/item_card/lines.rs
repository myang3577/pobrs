//! The card lines that come from the database or from the calculated build: database lines,
//! colored requirements, the class and radius attribute lines of a jewel, cluster jewel nodes,
//! flavour text, the effective stats of flasks, charms, and tinctures, and the notes below
//! modifier lines: the bonuses of affinity and Wildwood Empowerment lines, and reminder texts.

use std::iter;
use std::sync::Arc;

use gpui::{
    AnyElement, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Styled, div,
    prelude::FluentBuilder, px, rgb,
};
use pob_core::item::card::CardNode;
use pob_core::item::card_note::{NoteLine, NoteTone};
use pob_core::item::consumable::EffectiveStats;
use pob_core::item::requirements::StatState;
use pob_session::views::items::card::{CardColor, CardText, ItemDisplay};
use rubigo::Theme;

use super::sections::{CardBlock, VALUE, column, line};
use crate::widgets::colors;
use crate::widgets::keywords::KeywordText;

/// Text size of the effective stats, smaller than the card text as upstream.
pub(crate) const EFFECTIVE_TEXT: f32 = 12.;

/// Color of a reminder text, as in passive tooltips.
const REMINDER: u32 = 0xa0_a0_80;

/// The color of a database text part (`colorCodes` of `Data/Global.lua`).
fn card_color(color: CardColor) -> Hsla {
    match color {
        CardColor::Variant => rgb(0xff_ff_30),
        CardColor::League => rgb(0xff_55_55),
        CardColor::Negative => rgb(0xdd_00_22),
        CardColor::Source => rgb(0x88_ff_ff),
        CardColor::Unique => rgb(0xaf_60_25),
        CardColor::Normal => rgb(0xc8_c8_c8),
        CardColor::Currency => rgb(0xaa_9e_82),
        CardColor::Prophecy => rgb(0xb5_4b_ff),
    }
    .into()
}

/// The color of a value that a requirement or the build checks (`main:StatColor`).
pub(super) fn state_color(state: StatState, theme: &Theme) -> Hsla {
    match state {
        StatState::Plain => theme.colors.text,
        StatState::Modified => rgb(VALUE).into(),
        StatState::Unmet => colors::stat_negative(),
        StatState::Met => colors::ok(),
    }
}

/// The database lines of a card: variant, league, availability, source, and upgrades.
pub(super) fn database_block(display: &ItemDisplay, theme: &Theme) -> Option<CardBlock> {
    let text_line = |text: &CardText| {
        let parts: Vec<(&str, Hsla)> = text
            .iter()
            .map(|part| (part.text.as_str(), card_color(part.color)))
            .collect();
        line(&parts, theme.colors.text)
    };
    column(display.database.iter().map(text_line).collect())
}

/// Formats a `Requires ...` line from `(label, value, color, label_first)` entries.
pub(crate) fn requirements_line_from<'a>(
    entries: impl IntoIterator<Item = (&'a str, &'a str, Hsla, bool)>,
    theme: &Theme,
) -> Option<AnyElement> {
    let muted = theme.colors.text_muted;
    let mut parts: Vec<(String, Hsla)> = Vec::new();
    for (index, (label, value, color, label_first)) in entries.into_iter().enumerate() {
        parts.push((
            if index == 0 {
                "Requires ".to_owned()
            } else {
                ", ".to_owned()
            },
            muted,
        ));
        if label.is_empty() {
            parts.push((value.to_owned(), color));
        } else if value.is_empty() {
            parts.push((label.to_owned(), color));
        } else if label_first {
            parts.push((format!("{label} "), muted));
            parts.push((value.to_owned(), color));
        } else {
            parts.push((value.to_owned(), color));
            parts.push((format!(" {label}"), muted));
        }
    }
    if parts.is_empty() {
        return None;
    }
    let parts: Vec<(&str, Hsla)> = parts.iter().map(|(text, c)| (text.as_str(), *c)).collect();
    Some(line(&parts, theme.colors.text))
}

/// `Requires Level 60, 120 Str`, with the values that the build does not meet in red.
pub(super) fn requirements_line(display: &ItemDisplay, theme: &Theme) -> Option<AnyElement> {
    let entries = display.requirements.iter().map(|part| {
        (
            part.label.as_str(),
            part.value.as_str(),
            state_color(part.state, theme),
            part.label_first,
        )
    });
    requirements_line_from(entries, theme)
}

/// `Requires Class Witch`, green when the build has the class and red when it does not.
pub(super) fn class_line(display: &ItemDisplay, theme: &Theme) -> Option<AnyElement> {
    let (class, state) = display.class_restriction.as_ref()?;
    Some(line(
        &[
            ("Requires Class ", theme.colors.text_muted),
            (class, state_color(*state, theme)),
        ],
        theme.colors.text,
    ))
}

/// `Attributes in Radius: 40 Str, 12 Int` of a jewel in a tree socket.
pub(super) fn radius_line(values: [Option<f64>; 3], theme: &Theme) -> Option<AnyElement> {
    let names = [("Str", "str"), ("Dex", "dex"), ("Int", "int")];
    let shown: Vec<(String, Hsla)> = names
        .into_iter()
        .zip(values)
        .filter_map(|((name, color), value)| {
            let value = value.filter(|value| *value != 0.0)?;
            let text = format!("{} {name}", pob_core::item::consumable::whole(value));
            Some((text, colors::gem_color(Some(color), theme.colors.text)))
        })
        .collect();
    if shown.is_empty() {
        return None;
    }
    let muted = theme.colors.text_muted;
    let mut parts: Vec<(&str, Hsla)> = vec![("Attributes in Radius: ", muted)];
    for (index, (text, color)) in shown.iter().enumerate() {
        if index > 0 {
            parts.push((", ", muted));
        }
        parts.push((text, *color));
    }
    Some(line(&parts, theme.colors.text))
}

/// The notables or the keystone of a cluster jewel, each with its stats.
pub(super) fn cluster_block(nodes: &[CardNode], theme: &Theme) -> Option<CardBlock> {
    let lines = nodes.iter().flat_map(|node| {
        let name = div()
            .w_full()
            .text_color(rgb(VALUE))
            .child(node.name.clone())
            .into_any_element();
        let stats = node.stats.iter().map(|stat| {
            div()
                .w_full()
                .text_color(theme.colors.text_muted)
                .child(stat.clone())
                .into_any_element()
        });
        iter::once(name).chain(stats)
    });
    column(lines.collect())
}

/// The Database page shows reminders by default. Other cards show them while Alt is held.
pub(super) fn note_shows(note: &NoteLine, reminders: bool) -> bool {
    reminders || note.tone != NoteTone::Reminder
}

/// The lines below the modifier line `line_id` that show, in the small text of upstream
/// (`fontSizeSmall`).
pub(super) fn note_lines<'a>(
    notes: &'a [NoteLine],
    line_id: ElementId,
    reminders: bool,
    theme: &'a Theme,
) -> impl Iterator<Item = AnyElement> + 'a {
    let line_id = Arc::new(line_id);
    notes
        .iter()
        .enumerate()
        .filter(move |(_, note)| note_shows(note, reminders))
        .map(move |(index, note)| {
            let color = match note.tone {
                NoteTone::Muted => theme.colors.text_muted,
                NoteTone::Magic => colors::tone_color(Some("magic"), theme.colors.text),
                NoteTone::Unsupported => colors::stat_negative(),
                NoteTone::Reminder => rgb(REMINDER).into(),
            };
            div()
                .debug_selector(|| format!("{line_id}-note-{index}"))
                .w_full()
                .text_size(px(EFFECTIVE_TEXT))
                .text_color(color)
                .when(note.tone == NoteTone::Reminder, Styled::italic)
                .child(
                    KeywordText::new(
                        ElementId::NamedChild(Arc::clone(&line_id), format!("note-{index}").into()),
                        note.text.clone(),
                    )
                    .with_client_texts(iter::once(note.stat_start..note.text.len())),
                )
                .into_any_element()
        })
}

/// The flavour text of a unique item or of its base, in italics in the unique color.
pub(super) fn flavour_block(flavour: &[String]) -> Option<CardBlock> {
    let lines = flavour.iter().map(|text| {
        div()
            .w_full()
            .italic()
            .text_color(card_color(CardColor::Unique))
            .child(text.clone())
            .into_any_element()
    });
    column(lines.collect())
}

/// What the build makes of a flask, charm, or tincture.
pub(super) fn effective_block(stats: &EffectiveStats, theme: &Theme) -> CardBlock {
    let heading = div()
        .w_full()
        .text_color(theme.colors.text)
        .child(stats.heading.clone())
        .into_any_element();
    let lines = stats.lines.iter().map(|stat| {
        let parts: Vec<(&str, Hsla)> = stat
            .spans
            .iter()
            .map(|span| {
                let color = if span.value {
                    theme.colors.text
                } else {
                    theme.colors.text_muted
                };
                (span.text.as_str(), color)
            })
            .collect();
        line(&parts, theme.colors.text)
    });
    CardBlock {
        lines: 1 + stats.lines.len(),
        content: div()
            .w_full()
            .flex()
            .flex_col()
            .text_size(px(EFFECTIVE_TEXT))
            .child(heading)
            .children(lines)
            .into_any_element(),
    }
}
