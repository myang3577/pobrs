//! The minions or granted skills beside the card.

use gpui::{App, Div, FontWeight, div, prelude::*, px};
use pob_build::GemTextColor;
use pob_session::database::EntryCard;
use rubigo::Theme;

use super::details::EntryView;
use super::quality::render_effects;
use crate::widgets::gem_tooltip::{GemTooltipState, granted_skills_panel};

/// The least width of the skills. A narrow page puts them below the card.
const SKILLS_MIN_PX: f32 = 300.;

/// The minions of a gem go above its other sections.
pub(super) fn render_minions(view: &EntryView, cx: &App) -> Option<Div> {
    let minions = &view.gem.as_ref()?.minions;
    let theme = Theme::get(cx);
    (!minions.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .debug_selector(|| "database-minions".to_owned())
            .child(
                div()
                    .text_size(theme.text.section)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Minions"),
            )
            .child(render_effects(minions, GemTextColor::Normal, cx))
    })
}

/// The cards of the skills that an entry grants.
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
