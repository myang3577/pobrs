//! A tier of a modifier, with the button that adds it to the item.

use gpui::{
    AppContext, Context, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};
use pob_craft::pool::AffixId;
use pob_session::crafting::bench::CraftingBench;
use pob_session::crafting::text::number;
use rubigo::{Button, Chip, IconName, TextTooltip, Theme};

use super::group::{blocked_text, group_blocked};
use super::pool::Pool;
use super::{CALCULATING, Modifiers};

impl Modifiers {
    fn add(&self, affix: AffixId, cx: &mut Context<Self>) {
        let _ = self.state.update(cx, |state, cx| {
            state.change(|bench| bench.set_mod(None, affix), cx)
        });
    }

    /// The tier `tier` of the modifier `group` of the pool.
    pub(super) fn render_tier(
        &self,
        (group, tier): (usize, usize),
        pool: &Pool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let slot = pool.groups[group].slot;
        let row = &pool.groups[group].tiers[tier];
        let blocked = row.blocked.map(|why| blocked_text(why, slot, row.level));
        let has_chance = blocked.is_none();
        let level = Some(format!("level {}", row.level));
        let weight = row.weight.filter(|_| pool.has_weights());
        let weight = weight.map(|weight| format!("weight {}", number(weight)));
        let name = (!row.name.is_empty()).then(|| row.name.clone());
        let facts: Vec<String> = [level, weight, name].into_iter().flatten().collect();
        let facts = SharedString::from(facts.join(" · "));
        let full = facts.clone();
        let small = || {
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
        };
        div()
            .debug_selector(move || format!("craft-pool-tier-{group}-{tier}"))
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(8.))
            .py(px(6.))
            .when(!has_chance, |row| row.text_color(theme.colors.text_muted))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().children(row.lines.iter().cloned()))
                    .children(slot.map(|_| self.render_add((group, tier), pool, cx))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children(row.tier.map(|(tier, _)| Chip::new(format!("T{tier}"))))
                    .child(
                        small()
                            .id(SharedString::from(format!(
                                "craft-pool-facts-{group}-{tier}"
                            )))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .tooltip(move |_, cx| cx.new(|_| TextTooltip(full.clone())).into())
                            .child(facts),
                    )
                    .child(div().flex_none().child(row.chance_text.clone())),
            )
            .children(
                blocked
                    .filter(|why| group_blocked(&pool.groups[group]).as_ref() != Some(why))
                    .map(|why| small().child(why)),
            )
    }

    /// The button that adds the tier, or that says why the item cannot have it.
    fn render_add(&self, (group, tier): (usize, usize), pool: &Pool, cx: &Context<Self>) -> Button {
        let slot = pool.groups[group].slot;
        let row = &pool.groups[group].tiers[tier];
        let affix = row.affix;
        let choosing = self.state.read(cx).bench().and_then(CraftingBench::choice);
        let reason = if choosing.is_some() {
            Some("Choose a modifier of the reveal first".to_owned())
        } else if self.is_stale() {
            Some(CALCULATING.to_owned())
        } else {
            let why = pool.add_blocked.get(&affix);
            why.map(|&why| blocked_text(why, slot, row.level))
        };
        Button::new(format!("craft-pool-add-{group}-{tier}"), "Add to the item")
            .icon_only(IconName::Plus)
            .compact()
            .disabled(reason.is_some())
            .when_some(reason, Button::tooltip)
            .on_click(cx.listener(move |part, _, _, cx| part.add(affix, cx)))
    }
}
