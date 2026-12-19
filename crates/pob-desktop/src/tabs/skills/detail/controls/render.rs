//! Rendering of Rows 1..=4 for [`super::GroupHeaderControls`].

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div, prelude::*, px,
};
use pob_build::{GroupWeaponSets, ItemSockets, OptimizeSockets, SkillGroupUpdate};
use pob_core::Game;
use pob_core::build_xml::SkillWeaponSets;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::display::{fixed_weapon_set_tooltip, group_source_note};
use rubigo::{Button, Checkbox, Theme};

use super::super::previews::show_skill_diffs;
use super::GroupHeaderControls;
use crate::widgets::colors;
use rubigo::TextTooltip;

const LABEL_WIDTH_PX: f32 = 380.0;

pub(super) fn stacked_label_field(
    label: &'static str,
    control: impl IntoElement,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.))
        .child(
            div()
                .text_size(theme.text.compact)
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
        let theme = Theme::get(cx);

        let mut row = div().flex().items_end().gap(px(10.));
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
                "",
                checked,
            )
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
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.))
                    .when_some(tooltip_text, |el, tip| {
                        el.tooltip(move |_, cx| {
                            let text = tip.clone();
                            cx.new(|_| TextTooltip(SharedString::from(text))).into()
                        })
                    })
                    .child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(if valid {
                                theme.colors.text_muted
                            } else {
                                colors::danger()
                            })
                            .child(format!("Set {set_num}:")),
                    )
                    .child(check),
            );
        }
        row
    }

    fn render_enabled_toggle(
        &self,
        group: &SkillGroupView,
        game: Game,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let show_diffs = game == Game::Poe2 && show_skill_diffs(self.session.read(cx));
        let heading = if group.enabled {
            "Disabling this group will give you"
        } else {
            "Enabling this group will give you"
        };
        let tip = self.enabled_hover.render_tooltip(show_diffs, heading, cx);

        let gi = self.group_index;
        let check = div()
            .debug_selector(|| "skills-group-enabled".to_owned())
            .child(
                Checkbox::new(
                    SharedString::from(format!("skill-group-enabled-chk-{gi}")),
                    "",
                    group.enabled,
                )
                .on_change(cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.toggle_skill_group(gi, cx));
                })),
            );
        stacked_label_field("Enabled:", check, theme)
            .id(SharedString::from(format!("skill-group-enabled-{gi}")))
            .relative()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.on_hover_enabled(*hovered, cx);
            }))
            .child(self.enabled_hover.bounds_probe())
            .when_some(tip, ParentElement::child)
            .into_any_element()
    }

    fn render_settings_row(&self, group: &SkillGroupView, game: Game, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let gi = self.group_index;
        let full_dps_checked = group.include_in_full_dps && group.enabled;

        let mut row = div().flex().flex_wrap().items_end().gap(px(12.));
        if game == Game::Poe1 {
            row = row.child(
                div()
                    .id(SharedString::from(format!("group-slot-wrap-{gi}")))
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            TextTooltip(SharedString::from(
                                "Select the item in which this skill is socketed.\n\
                                 This will allow the skill to benefit from modifiers on the item \
                                 that affect socketed gems.",
                            ))
                        })
                        .into()
                    })
                    .child(stacked_label_field(
                        "Socketed in:",
                        div().w(px(150.)).child(self.slot_select.clone()),
                        theme,
                    )),
            );
        } else if let Some(ws) = group.weapon_sets {
            row = row.child(self.render_weapon_sets(ws, cx));
        }

        row = row
            .child(self.render_enabled_toggle(group, game, cx))
            .child(stacked_label_field(
                "Include in Full DPS:",
                div()
                    .debug_selector(|| "skills-group-fulldps".to_owned())
                    .child(
                        Checkbox::new(
                            SharedString::from(format!("skill-group-fulldps-{gi}")),
                            "",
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
                theme,
            ));

        if group.source.is_some() {
            row = row.child(stacked_label_field(
                "Count:",
                div().w(px(64.)).child(self.group_count_field.clone()),
                theme,
            ));
        }
        row
    }

    fn render_item_sockets(&self, group: &SkillGroupView, cx: &Context<Self>) -> Option<Div> {
        let sockets = group.item_sockets.as_ref()?;
        let theme = Theme::get(cx);
        let gi = self.group_index;
        let text = match sockets {
            ItemSockets::CannotHaveSockets => {
                "Item sockets: This item cannot have sockets".to_owned()
            }
            ItemSockets::Sockets { line } => format!("Item sockets: {line}"),
        };
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .text_size(theme.text.compact)
            .child(div().text_color(theme.colors.text).child(text));
        if group.optimize_sockets != OptimizeSockets::Hidden {
            row = row.child(
                div()
                    .id(SharedString::from(format!("optimize-sockets-wrap-{gi}")))
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            TextTooltip(SharedString::from(
                                "Rebuild the item's sockets to match the groups assigned to it.",
                            ))
                        })
                        .into()
                    })
                    .child(
                        Button::new(
                            SharedString::from(format!("optimize-sockets-{gi}")),
                            "Optimize Sockets",
                        )
                        .compact()
                        .disabled(group.optimize_sockets == OptimizeSockets::Disabled)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.session
                                .update(cx, |session, cx| session.optimize_sockets(gi, cx));
                        })),
                    ),
            );
        }
        Some(row)
    }
}

impl Render for GroupHeaderControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(group) = self.group.clone() else {
            return div().into_any_element();
        };
        let theme = Theme::get(cx);
        let game = self.session.read(cx).active_game();

        let mut container = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .debug_selector(|| "skills-group-label".to_owned())
                    .w(px(LABEL_WIDTH_PX))
                    .max_w_full()
                    .child(self.label_input.clone()),
            )
            .child(self.render_settings_row(&group, game, cx));

        if game == Game::Poe1
            && let Some(sockets_row) = self.render_item_sockets(&group, cx)
        {
            container = container.child(sockets_row);
        }

        if let Some(note) = group_source_note(game, &group, self.states.as_ref()) {
            container = container.child(
                div()
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text)
                    .child(note),
            );
        }

        if game == Game::Poe1 && group.source.is_none() {
            container = container.child(self.render_imbued_row(cx));
        }

        container.into_any_element()
    }
}
