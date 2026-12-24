//! Layout of [`super::GroupHeaderControls`]: the item slot, the switches, and the sockets of the
//! item in one line, then the notes about the group.

use gpui::{
    Context, Div, IntoElement, ParentElement, Render, SharedString, Stateful, Styled, Window, div,
    prelude::*, px,
};
use pob_build::ItemSockets;
use pob_core::Game;
use pob_core::build_xml::SkillCount;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::display::{GEM_COUNT_HELP, group_source_note, socket_links};
use rubigo::{Checkbox, Theme};

use super::GroupHeaderControls;
use super::slot_tooltip::SOCKETED_IN_HELP;
use crate::tabs::skills::sockets::socket_dots;
use crate::tabs::skills::text_tooltip;

impl GroupHeaderControls {
    fn render_enabled_toggle(
        &mut self,
        group: &SkillGroupView,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let heading = if group.enabled {
            "Disabling this group will give you"
        } else {
            "Enabling this group will give you"
        };
        let gi = self.group_index;
        let check = div()
            .debug_selector(|| "skills-group-enabled".to_owned())
            .child(
                Checkbox::new(
                    SharedString::from(format!("skill-group-enabled-chk-{gi}")),
                    "Enabled",
                    group.enabled,
                )
                .on_change(cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.toggle_skill_group(gi, cx));
                })),
            );
        let cell = div()
            .id(SharedString::from(format!("skill-group-enabled-{gi}")))
            .child(check);
        self.enabled_preview.wrap(cell, heading, window, cx)
    }

    /// The slot of the item that has the gems.
    fn render_slot(&self, cx: &Context<Self>) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let slot_open = self.slot_select.read(cx).is_open();
        div()
            .id(("group-slot-wrap", self.group_index))
            .when(!slot_open, |el| el.tooltip(text_tooltip(SOCKETED_IN_HELP)))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_color(theme.colors.text_muted)
                    .child("Socketed in"),
            )
            .child(
                div()
                    .w(px(136.))
                    .debug_selector(|| "skills-group-slot".to_owned())
                    .child(self.slot_select.clone()),
            )
    }

    fn render_full_dps_toggle(&self, group: &SkillGroupView, cx: &Context<Self>) -> Stateful<Div> {
        let gi = self.group_index;
        div()
            .id(("skill-group-fulldps-wrap", gi))
            .debug_selector(|| "skills-group-fulldps".to_owned())
            .tooltip(text_tooltip(
                "Add the damage of this skill to the Full DPS of the build.",
            ))
            .child(
                Checkbox::new(
                    ("skill-group-fulldps", gi),
                    "In Full DPS",
                    group.include_in_full_dps && group.enabled,
                )
                .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                    this.session.update(cx, |session, cx| {
                        session.set_skill_group_full_dps(gi, *checked, cx);
                    });
                })),
            )
    }

    /// The count of a group that an item grants.
    fn render_count(&self, cx: &Context<Self>) -> Stateful<Div> {
        div()
            .id(("skill-group-count", self.group_index))
            .debug_selector(|| "skills-group-count".to_owned())
            .tooltip(text_tooltip(GEM_COUNT_HELP))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_color(Theme::get(cx).colors.text_muted)
            .child("Count")
            .child(div().w(px(54.)).child(self.group_count_field.clone()))
    }

    fn render_item_sockets(&self, group: &SkillGroupView, cx: &Context<Self>) -> Option<Div> {
        let theme = Theme::get(cx);
        let gi = self.group_index;
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .text_color(theme.colors.text_muted);
        let row = match group.item_sockets.as_ref()? {
            ItemSockets::CannotHaveSockets => row.child("This item cannot have sockets"),
            ItemSockets::Sockets { line } => {
                let links = socket_links(line);
                row.child(
                    div()
                        .id(SharedString::from(format!("item-sockets-{gi}")))
                        .debug_selector(|| "skills-item-sockets".to_owned())
                        .flex()
                        .gap(px(8.))
                        .tooltip(text_tooltip(format!("Item sockets: {line}")))
                        .children(links.into_iter().map(|link| socket_dots(link, cx))),
                )
            }
        };
        Some(row)
    }
}

impl Render for GroupHeaderControls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(group) = self.group.clone() else {
            return div().into_any_element();
        };
        let game = self.session.read(cx).active_game();
        let enabled = self.render_enabled_toggle(&group, window, cx);
        let shows_count = group.source.is_some()
            && group
                .group_count
                .is_some_and(|count| count != SkillCount::ONE);
        let sockets = (game == Game::Poe1)
            .then(|| self.render_item_sockets(&group, cx))
            .flatten();
        let notes = group_source_note(game, &group, self.states.as_ref())
            .into_iter()
            .chain(settings_note(&group));
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(18.))
                    .gap_y(px(8.))
                    .when(game == Game::Poe1, |row| row.child(self.render_slot(cx)))
                    .child(enabled)
                    .child(self.render_full_dps_toggle(&group, cx))
                    .when(shows_count, |row| row.child(self.render_count(cx)))
                    .children(sockets),
            )
            .children(notes.map(|note| {
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(note)
            }))
            .into_any_element()
    }
}

/// The settings of the "..." menu that change the damage of the group.
fn settings_note(group: &SkillGroupView) -> Option<String> {
    if let Some(name) = &group.imbued_support {
        return Some(format!("Imbued support: {name}"));
    }
    let sets = group.weapon_sets.filter(|sets| sets.fixed.is_none())?;
    let count = usize::try_from(sets.count.clamp(2, 3)).unwrap_or(2);
    let on: Vec<String> = [sets.sets.set1, sets.sets.set2, sets.sets.set3]
        .into_iter()
        .take(count)
        .zip(1..)
        .filter(|&(on, _)| on)
        .map(|(_, number)| number.to_string())
        .collect();
    (on.len() < count).then(|| format!("Only in weapon set {}", on.join(" and ")))
}
