//! The dialog that chooses the weapon sets which a `PoE` 2 skill uses.

use gpui::{
    AnyElement, Context, Div, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, div, prelude::*, px,
};
use pob_build::{GroupWeaponSets, SkillGroupUpdate};
use pob_session::views::skill_views::display::fixed_weapon_set_tooltip;
use rubigo::{Checkbox, Theme};

use super::{DialogClosed, live_dialog};
use crate::session::SessionController;
use crate::tabs::skills::detail::GroupIdentity;
use crate::widgets::colors;

pub(super) struct WeaponSetsDialog {
    session: Entity<SessionController>,
    group: GroupIdentity,
    _subscription: Subscription,
}

impl EventEmitter<DialogClosed> for WeaponSetsDialog {}

impl WeaponSetsDialog {
    pub(super) fn new(
        session: Entity<SessionController>,
        group: GroupIdentity,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.observe(&session, |_, _, cx| cx.notify());
        Self {
            session,
            group,
            _subscription: subscription,
        }
    }

    fn render_sets(&self, sets: GroupWeaponSets, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let count = usize::try_from(sets.count.clamp(2, 3)).unwrap_or(2);
        let flags = [sets.sets.set1, sets.sets.set2, sets.sets.set3];
        let enabled_count = flags.iter().take(count).filter(|&&on| on).count();
        let index = self.group.group_index;
        let note = |text: String, color| {
            div()
                .text_size(theme.text.small)
                .text_color(color)
                .child(text)
        };
        let rows = (0..count).map(|set| {
            let number = set + 1;
            let checked = flags[set];
            let valid = sets.valid[set];
            let check = Checkbox::new(("skill-weapon-set", set), format!("Set {number}"), checked)
                .disabled(sets.fixed.is_some() || !valid || (checked && enabled_count <= 1))
                .on_change(cx.listener(move |this, next_checked: &bool, _, cx| {
                    let mut next = sets.sets;
                    match set {
                        0 => next.set1 = *next_checked,
                        1 => next.set2 = *next_checked,
                        _ => next.set3 = *next_checked,
                    }
                    let patch = SkillGroupUpdate {
                        weapon_sets: Some(next),
                        ..SkillGroupUpdate::default()
                    };
                    this.session.update(cx, |session, cx| {
                        session.update_skill_group(index, patch, cx);
                    });
                }));
            div()
                .debug_selector(move || format!("skills-weapon-set-{number}"))
                .child(check)
                .when(!valid && sets.fixed.is_none(), |row| {
                    let text = format!(
                        "This skill cannot be used with the weapons equipped in Set {number}."
                    );
                    row.child(note(text, colors::danger()))
                })
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(rows)
            .children(sets.fixed.map(|fixed| {
                note(
                    fixed_weapon_set_tooltip(fixed).to_owned(),
                    theme.colors.text_muted,
                )
            }))
    }
}

impl Render for WeaponSetsDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sets = self
            .group
            .read(self.session.read(cx))
            .and_then(|group| group.weapon_sets);
        let content: AnyElement = match sets {
            Some(sets) => self.render_sets(sets, cx).into_any_element(),
            None => div()
                .child("The game data of this build is not loaded.")
                .into_any_element(),
        };
        live_dialog("skills-weapon-sets-dialog", "Weapon sets", 380., cx)
            .child(div().child("Use this skill with:"))
            .child(content)
    }
}
