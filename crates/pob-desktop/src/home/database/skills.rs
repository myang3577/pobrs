//! The skills that the item or the passive grants, beside its card.

use gpui::{Div, prelude::*, px};
use pob_session::database::EntryCard;
use rubigo::Theme;

use crate::widgets::gem_tooltip::{GemTooltipState, granted_skills_panel};

/// The least width of the skills. A narrow page puts them below the card.
const SKILLS_MIN_PX: f32 = 300.;

/// Whether the skills of `card` come after its sections. The skills of the options of a passive are
/// long, and the sections would be far below them.
pub(super) fn are_skills_last(card: &EntryCard) -> bool {
    matches!(card, EntryCard::Passive(passive) if passive.skills.len() > 1)
}

/// The gem cards of the skills that `card` grants. `None` without skills.
pub(super) fn render_skills(card: &EntryCard, theme: &Theme) -> Option<Div> {
    let skills = match card {
        EntryCard::Item(item) => &item.skills,
        EntryCard::Passive(passive) => &passive.skills,
        EntryCard::AtlasPassive(_)
        | EntryCard::Gem(_)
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
