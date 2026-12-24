//! Layout of [`super::GroupHeaderControls`]: the fields of the group, then its switches and the
//! sockets of its item.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div, prelude::*, px,
};
use pob_build::{GroupWeaponSets, ItemSockets, OptimizeSockets, SkillGroupUpdate};
use pob_core::Game;
use pob_core::build_xml::SkillWeaponSets;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::display::{
    fixed_weapon_set_tooltip, group_source_note, socket_links,
};
use rubigo::{Button, Checkbox, Theme};

use super::GroupHeaderControls;
use super::slot_tooltip::SOCKETED_IN_HELP;
use crate::tabs::skills::sockets::socket_dots;
use crate::widgets::colors;
use rubigo::TextTooltip;

pub(super) fn labeled_field(label: &'static str, control: impl IntoElement, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(label),
        )
        .child(control)
}

impl GroupHeaderControls {
    fn render_weapon_sets(&self, ws: GroupWeaponSets, cx: &Context<Self>) -> Div {
        let count = usize::try_from(ws.count.clamp(2, 3)).unwrap_or(2);
        let flags = [ws.sets.set1, ws.sets.set2, ws.sets.set3];
        let enabled_count = flags.iter().take(count).filter(|&&on| on).count();
        let gi = self.group_index;

        let mut row = div().flex().flex_wrap().items_center().gap(px(14.));
        for idx in 0..count {
            let checked = flags[idx];
            let valid = ws.valid[idx];
            let disabled = ws.fixed.is_some() || !valid || (checked && enabled_count <= 1);
            let set_num = idx + 1;
            let tooltip_text: Option<String> = ws.fixed.map_or_else(
                || {
                    (!valid).then(|| {
                        format!(
                            "This skill cannot be used with the weapons equipped in Set {set_num}."
                        )
                    })
                },
                |fixed| Some(fixed_weapon_set_tooltip(fixed).to_owned()),
            );

            let check = Checkbox::new(
                SharedString::from(format!("skill-ws-{gi}-{set_num}")),
                format!("Set {set_num}"),
                checked,
            )
            .when(!valid, |check| check.text_color(colors::danger()))
            .disabled(disabled)
            .on_change(cx.listener(move |this, next_checked: &bool, _, cx| {
                let mut next = ws.sets;
                match idx {
                    0 => next.set1 = *next_checked,
                    1 => next.set2 = *next_checked,
                    _ => next.set3 = *next_checked,
                }
                this.session.update(cx, |session, cx| {
                    session.update_skill_group(
                        gi,
                        SkillGroupUpdate {
                            weapon_sets: Some(SkillWeaponSets {
                                set1: next.set1,
                                set2: next.set2,
                                set3: next.set3,
                            }),
                            ..SkillGroupUpdate::default()
                        },
                        cx,
                    );
                });
            }));

            row = row.child(
                div()
                    .id(SharedString::from(format!("skill-ws-wrap-{gi}-{set_num}")))
                    .when_some(tooltip_text, |el, tip| {
                        el.tooltip(move |_, cx| {
                            let text = tip.clone();
                            cx.new(|_| TextTooltip(SharedString::from(text))).into()
                        })
                    })
                    .child(check),
            );
        }
        row
    }

    fn render_enabled_toggle(
        &mut self,
        group: &SkillGroupView,
        game: Game,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let heading = if group.enabled {
            "Disabling this group will give you"
        } else {
            "Enabling this group will give you"
        };
        let tip = (game == Game::Poe2)
            .then(|| self.enabled_hover.render_tooltip(heading, window, cx))
            .flatten();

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
        self.enabled_trigger
            .track(cell, cx)
            .relative()
            .child(self.enabled_hover.bounds_probe())
            .when_some(tip, ParentElement::child)
            .into_any_element()
    }

    /// The label, the item slot, the count of a granted group, and the imbued support.
    fn render_fields(
        &self,
        group: &SkillGroupView,
        game: Game,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let imbued = (game == Game::Poe1 && group.source.is_none())
            .then(|| self.render_imbued_support(window, cx));
        let theme = Theme::get(cx);
        let gi = self.group_index;
        let slot_open = self.slot_select.read(cx).is_open();
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(12.))
            .child(
                labeled_field(
                    "Label",
                    div()
                        .debug_selector(|| "skills-group-label".to_owned())
                        .child(self.label_input.clone()),
                    theme,
                )
                .flex_grow(1.)
                .flex_basis(px(150.))
                .max_w(px(300.)),
            )
            .when(game == Game::Poe1, |row| {
                row.child(
                    div()
                        .id(SharedString::from(format!("group-slot-wrap-{gi}")))
                        .when(!slot_open, |el| {
                            el.tooltip(|_, cx| {
                                cx.new(|_| TextTooltip(SharedString::from(SOCKETED_IN_HELP)))
                                    .into()
                            })
                        })
                        .child(labeled_field(
                            "Socketed in",
                            div()
                                .w(px(150.))
                                .debug_selector(|| "skills-group-slot".to_owned())
                                .child(self.slot_select.clone()),
                            theme,
                        )),
                )
            })
            .when(group.source.is_some(), |row| {
                row.child(labeled_field(
                    "Count",
                    div().w(px(64.)).child(self.group_count_field.clone()),
                    theme,
                ))
            })
            .children(imbued)
    }

    /// The switches of the group, and the sockets of its item.
    fn render_switches(
        &mut self,
        group: &SkillGroupView,
        game: Game,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let gi = self.group_index;
        let full_dps_checked = group.include_in_full_dps && group.enabled;
        let enabled = self.render_enabled_toggle(group, game, window, cx);
        let weapon_sets = group.weapon_sets.filter(|_| game == Game::Poe2);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(18.))
            .gap_y(px(8.))
            .child(enabled)
            .child(
                div()
                    .debug_selector(|| "skills-group-fulldps".to_owned())
                    .child(
                        Checkbox::new(
                            SharedString::from(format!("skill-group-fulldps-{gi}")),
                            "Include in Full DPS",
                            full_dps_checked,
                        )
                        .on_change(cx.listener(
                            move |this, checked: &bool, _, cx| {
                                this.session.update(cx, |session, cx| {
                                    session.set_skill_group_full_dps(gi, *checked, cx);
                                });
                            },
                        )),
                    ),
            )
            .children(weapon_sets.map(|sets| self.render_weapon_sets(sets, cx)))
            .when(game == Game::Poe1, |row| {
                row.children(self.render_item_sockets(group, cx))
            })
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
                let tooltip = SharedString::from(format!("Item sockets: {line}"));
                let links = socket_links(line);
                row.child("Item sockets").child(
                    div()
                        .id(SharedString::from(format!("item-sockets-{gi}")))
                        .debug_selector(|| "skills-item-sockets".to_owned())
                        .flex()
                        .gap(px(8.))
                        .tooltip(move |_, cx| cx.new(|_| TextTooltip(tooltip.clone())).into())
                        .children(links.into_iter().map(|link| socket_dots(link, cx))),
                )
            }
        };
        Some(
            row.when(group.optimize_sockets != OptimizeSockets::Hidden, |row| {
                row.child(
                    Button::new(
                        SharedString::from(format!("optimize-sockets-{gi}")),
                        "Optimize sockets",
                    )
                    .compact()
                    .tooltip("Rebuild the item's sockets to match the groups assigned to it.")
                    .disabled(group.optimize_sockets == OptimizeSockets::Disabled)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session
                            .update(cx, |session, cx| session.optimize_sockets(gi, cx));
                    })),
                )
            }),
        )
    }
}

impl Render for GroupHeaderControls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(group) = self.group.clone() else {
            return div().into_any_element();
        };
        let game = self.session.read(cx).active_game();
        let fields = self.render_fields(&group, game, window, cx);
        let switches = self.render_switches(&group, game, window, cx);
        let note = group_source_note(game, &group, self.states.as_ref());
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(fields)
            .child(switches)
            .children(note.map(|note| {
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(note)
            }))
            .into_any_element()
    }
}
