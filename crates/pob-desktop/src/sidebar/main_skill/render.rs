//! Minion choice row rendering (with optional `Manage Spectres...` / `Manage Beasts...` button)
//! for [`super::MainSkillControls`].

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_build::{MinionSource, MonsterLibrary, SkillChoices};
use rubigo::{Button, Theme};

use super::MainSkillControls;

/// Renders the minion selector row (plus optional library button), minion skill selector, and
/// minion stat set selector.
pub(super) fn render_minion_section<V: 'static>(
    controls: &MainSkillControls,
    choices: &SkillChoices,
    cx: &Context<V>,
    on_open_library: fn(MonsterLibrary, &mut Context<V>),
) -> Option<AnyElement> {
    let minion = choices.minion.as_ref()?;
    let theme = Theme::get(cx);
    let library_btn = match minion.source {
        MinionSource::Specters => Some((MonsterLibrary::Specters, "Manage Spectres...")),
        MinionSource::Beasts => Some((MonsterLibrary::Beasts, "Manage Beasts...")),
        MinionSource::Skill | MinionSource::ItemSets => None,
    };
    let minion_row = if let Some((library, btn_label)) = library_btn {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(controls.minion_select.clone()),
            )
            .child(
                Button::new("sidebar-manage-monsters", btn_label)
                    .compact()
                    .text_size(theme.text.small)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        on_open_library(library, cx);
                    })),
            )
            .into_any_element()
    } else {
        controls.minion_select.clone().into_any_element()
    };

    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(minion_row)
            .when(controls.minion_skill_count > 0, |el| {
                el.child(controls.minion_skill_select.clone())
            })
            .when(
                controls.minion_skill_count > 0 && controls.minion_stat_set_count > 0,
                |el| el.child(controls.minion_stat_set_select.clone()),
            )
            .into_any_element(),
    )
}
