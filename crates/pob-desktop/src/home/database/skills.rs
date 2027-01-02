//! The minions or granted skills beside the card.

use gpui::{Context, Div, FontWeight, div, prelude::*, px};
use pob_session::database::{EntryCard, MinionStats};
use rubigo::Theme;

use super::DatabasePage;
use super::details::EntryView;
use super::sections::section_title;
use crate::widgets::gem_tooltip::{GemTooltipState, granted_skills_panel};

/// The least width of the skills. A narrow page puts them below the card.
const SKILLS_MIN_PX: f32 = 260.;

/// The width of the names of the stats of a minion.
const STAT_NAME_PX: f32 = 160.;

/// The minions of a gem go above its other sections.
pub(super) fn render_minions(view: &EntryView, cx: &Context<DatabasePage>) -> Option<Div> {
    let gem = view.gem.as_ref()?;
    let theme = Theme::get(cx);
    let title = section_title(
        "Minions",
        gem.shows_minions,
        None,
        Some(gem.minions.len()),
        cx,
    )
    .debug_selector(|| "database-minions-title".to_owned())
    .on_click(cx.listener(|this, _, _, cx| {
        if let Some(gem) = this.entry_mut().and_then(|view| view.gem.as_mut()) {
            gem.shows_minions = !gem.shows_minions;
            cx.notify();
        }
    }));
    let minions = gem.shows_minions.then(|| {
        let minions = gem.minions.iter();
        minions.map(|minion| render_minion(minion, theme))
    });
    (!gem.minions.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .debug_selector(|| "database-minions".to_owned())
            .child(title)
            .children(minions.into_iter().flatten())
    })
}

fn render_minion(minion: &MinionStats, theme: &Theme) -> Div {
    let muted = theme.colors.text_muted;
    let rows = minion.rows.iter().enumerate();
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .gap(px(8.))
                .px(px(8.))
                .py(px(4.))
                .border_b_1()
                .border_color(theme.colors.hairline)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(minion.name.clone()),
                )
                .child(
                    div()
                        .text_color(muted)
                        .child(format!("Level {}", minion.level)),
                ),
        )
        .children(rows.map(|(index, (name, value))| {
            div()
                .flex()
                .gap(px(8.))
                .px(px(8.))
                .py(px(3.))
                .when(index % 2 == 1, |row| row.bg(theme.colors.surface))
                .child(
                    div()
                        .flex_none()
                        .w(px(STAT_NAME_PX))
                        .text_color(muted)
                        .child(*name),
                )
                .child(div().flex_1().min_w_0().child(value.clone()))
        }))
}

/// Whether the skills of `card` come after its sections. The skills of the options of a passive are
/// long, and the sections would be far below them.
pub(super) fn are_skills_last(card: &EntryCard) -> bool {
    matches!(card, EntryCard::Passive(passive) if passive.skills.len() > 1)
}

/// The gem cards of the skills that `card` grants. `None` without skills.
pub(super) fn render_skills(card: &EntryCard, theme: &Theme) -> Option<Div> {
    let skills = match card {
        EntryCard::Tattoo { skills, .. } => skills,
        EntryCard::Item(item) => &item.skills,
        EntryCard::Passive(passive) => &passive.skills,
        EntryCard::Gem(_)
        | EntryCard::AtlasPassive(_)
        | EntryCard::Keyword(_)
        | EntryCard::Text(_) => return None,
    };
    let skills = skills.iter();
    let skills: Vec<_> = skills
        .map(|(id, tooltip)| (id.clone(), GemTooltipState::Ready(tooltip.clone())))
        .collect();
    let panel = granted_skills_panel(&skills, theme)?;
    Some(
        panel
            .flex_1()
            .min_w(px(SKILLS_MIN_PX))
            .debug_selector(|| "database-skills".to_owned()),
    )
}
