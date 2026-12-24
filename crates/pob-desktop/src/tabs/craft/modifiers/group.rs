//! The panel of a side with its modifiers. A click on a modifier shows its tiers.

use gpui::{Context, Div, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};
use pob_craft::method::NotUsable;
use pob_craft::pool::Slot;
use pob_session::crafting::pool::TierGroup;
use pob_session::crafting::text::number;
use rubigo::{Chip, Icon, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::Modifiers;
use super::pool::Pool;
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::shared::click_area::click_area;
use crate::tabs::craft::shared::mod_picker::{side_name, tier_count};
use crate::widgets::form::muted;

/// The names of the scroll areas, and the position of the scroll state of a side.
const fn side_scroll(slot: Option<Slot>) -> (usize, &'static str, &'static str) {
    match slot {
        Some(Slot::Prefix) => (0, "craft-pool-prefixes", "craft-pool-prefixes-y"),
        Some(Slot::Suffix) => (1, "craft-pool-suffixes", "craft-pool-suffixes-y"),
        None => (2, "craft-pool-implicits", "craft-pool-implicits-y"),
    }
}

/// Why a modifier of `slot` with the required `level` has no chance.
pub(super) fn blocked_text(reason: NotUsable, slot: Option<Slot>, level: u16) -> String {
    match (reason, slot) {
        (NotUsable::ItemLevel, _) => format!("Needs item level {level}"),
        (NotUsable::NoOpenSlot, Some(Slot::Prefix)) => "No open prefix".to_owned(),
        (NotUsable::NoOpenSlot, Some(Slot::Suffix)) => "No open suffix".to_owned(),
        (NotUsable::TakenFamily, _) => "A modifier of the item excludes it".to_owned(),
        _ => reason.to_string(),
    }
}

/// Why no tier of `group` has a chance. The tier with the lowest level says it.
pub(super) fn group_blocked(group: &TierGroup) -> Option<String> {
    let lowest = group.tiers.last()?;
    let blocked = group.tiers.iter().all(|tier| tier.blocked.is_some());
    let reason = lowest.blocked.filter(|_| blocked)?;
    Some(blocked_text(reason, group.slot, lowest.level))
}

impl Modifiers {
    /// The panel of the modifiers of one side that match the search.
    pub(super) fn render_side(&self, side: Option<Slot>, pool: &Pool, cx: &Context<Self>) -> Panel {
        let search = self.search.read(cx).text();
        let shown: Vec<(usize, &TierGroup)> = pool
            .groups
            .iter()
            .enumerate()
            .filter(|(_, group)| group.slot == side && group.matches(search))
            .collect();
        let (at, id, bar) = side_scroll(side);
        let empty = shown.is_empty().then(|| {
            let text = if search.trim().is_empty() {
                "No modifier of this side can be on the item."
            } else {
                "No modifier matches the search."
            };
            muted(text, cx)
        });
        let count = shown.len();
        let rows = shown
            .into_iter()
            .map(|(at, group)| self.render_group(at, group, pool, cx));
        Panel::new(side_name(side))
            .icon(IconName::ListTree, craft_hue())
            .action(Chip::new(count.to_string()))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .scroll_area(id, ScrollAxes::Vertical, &self.scrolls[at])
                            .size_full()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .children(empty)
                            .children(rows),
                    )
                    .child(
                        Scrollbar::vertical(bar, &self.scrolls[at])
                            .overlay()
                            .auto_hide(),
                    ),
            )
    }

    fn toggle(&mut self, key: super::GroupKey, cx: &mut Context<Self>) {
        if !self.open.remove(&key) {
            let _ = self.open.insert(key);
        }
        cx.notify();
    }

    /// The modifier at `at` of the pool, with its tiers when it is open.
    fn render_group(&self, at: usize, group: &TierGroup, pool: &Pool, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let key = (group.slot, group.text.clone());
        let open = self.open.contains(&key);
        let blocked = group_blocked(group);
        let has_chance = blocked.is_none();
        let label: SharedString = format!("{}: {}", group.text, group.chance_text).into();
        let head = click_area(
            ("craft-pool-group", at),
            label,
            theme.controls.button.bg.hover,
            cx,
        )
        .aria_expanded(open)
        .flex()
        .items_start()
        .gap(px(8.))
        .px(px(8.))
        .py(px(6.))
        .on_click(cx.listener(move |part, _, _, cx| part.toggle(key.clone(), cx)))
        .child(
            div().flex_none().pt(px(4.)).child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .size(px(15.))
                .color(theme.colors.text_muted),
            ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .when(!has_chance, |text| text.text_color(theme.colors.text_muted))
                .child(group.text.clone())
                .child(Self::render_facts(group, pool, blocked, cx)),
        )
        .child(
            div()
                .flex_none()
                .when(has_chance, |text| {
                    text.font_weight(theme.text.section_weight)
                })
                .when(!has_chance, |text| text.text_color(theme.colors.text_muted))
                .child(group.chance_text.clone()),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .rounded(theme.border.radius)
            .bg(theme.colors.background)
            .child(head)
            .when(open, |row| {
                let tiers = group.tiers.iter().enumerate();
                row.child(
                    div()
                        .flex()
                        .flex_col()
                        .border_t(theme.border.width)
                        .border_color(theme.colors.hairline)
                        .children(tiers.map(|(tier, _)| self.render_tier((at, tier), pool, cx))),
                )
            })
    }

    /// The number of tiers, the weight, the reason without a chance, and the tags.
    fn render_facts(
        group: &TierGroup,
        pool: &Pool,
        blocked: Option<String>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let tiers = tier_count(group.tiers.len());
        let weight = (pool.has_weights() && group.weight > 0.0)
            .then(|| format!("weight {}", number(group.weight)));
        let tags = shown_tags(&group.tags);
        let facts = [Some(tiers), weight, blocked, tags].into_iter().flatten();
        let facts: Vec<String> = facts.collect();
        let own = group
            .tiers
            .iter()
            .any(|tier| pool.own.contains(&tier.affix));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted)
            .child(facts.join(" · "))
            .children(own.then(|| Chip::new("On the item")))
    }
}

/// The tags without the ones that only join others, such as `cold_resistance` next to `cold` and
/// `resistance`.
fn shown_tags(tags: &[String]) -> Option<String> {
    let joins_others = |tag: &str| {
        tag.contains('_')
            && tag
                .split('_')
                .all(|word| tags.iter().any(|own| own == word))
    };
    let shown = tags.iter().filter(|tag| !joins_others(tag));
    let shown: Vec<String> = shown.map(|tag| tag.replace('_', " ")).collect();
    (!shown.is_empty()).then(|| shown.join(", "))
}

#[cfg(test)]
mod tests {
    use super::shown_tags;

    #[test]
    fn a_tag_that_joins_other_tags_does_not_show() {
        let tags = ["cold_resistance", "cold", "resistance", "energy_shield"];
        let shown = shown_tags(&tags.map(str::to_owned));
        assert_eq!(shown.as_deref(), Some("cold, resistance, energy shield"));
        assert_eq!(shown_tags(&[]), None);
    }
}
