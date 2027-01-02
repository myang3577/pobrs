//! The modifiers of a base item and of a type of item: the prefixes beside the suffixes, with their
//! tiers and their odds.

mod currency;
mod odds;
mod passives;
mod special;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use gpui::{
    AnyElement, Context, Div, FontWeight, Role, Stateful, div, prelude::*, px, relative, rgb,
    transparent_black,
};
use pob_build::{AffixGroupOption, AffixTierOption};
use pob_data_gen::assets::GameAssetManifest;
use pob_format::localize_number;
use pob_session::database::{
    AffixId, AffixList, DetailSection, EntryEffect, OddsChoices, PoolPart, SectionBody, chance,
    has_known_weights,
};
use rubigo::{Button, FocusableRow, IconName, Theme};

pub(super) use self::currency::CurrencyChoice;
pub(super) use self::odds::OddsView;
use self::odds::chance_text;
use self::passives::{passive_link, passive_stats};
pub(super) use self::special::{SectionSearches, render_modifiers};
use super::DatabasePage;
use super::details::EntryView;
use super::sections::chevron;
use crate::widgets::form::muted;
use crate::widgets::slot_icon::render_ui_icon;

/// The color of a modifier line, as on an item.
pub(super) const MODIFIER_COLOR: u32 = 0x0088_88ff;
/// The width of the weights, which fits a total.
const WEIGHT_PX: f32 = 52.;
/// The width of the weights when they are ranges.
const RANGE_PX: f32 = 84.;
/// The width of the chances, which fits `Elevated`.
const CHANCE_PX: f32 = 66.;
/// The least width of the prefixes and of the suffixes. On a narrow page, the suffixes go below.
const AFFIXES_MIN_PX: f32 = 320.;
const SYMBOL_PX: f32 = 22.;
/// The text in place of a weight that is not known.
const UNKNOWN_WEIGHT: &str = "?";

/// The weights that depend on the skill of a cluster jewel ([`SectionBody::Affixes`]).
type WeightRanges = BTreeMap<String, (u32, u32)>;

/// What the rows of a section need besides their affixes.
#[derive(Clone, Copy)]
struct Rows<'a> {
    view: &'a EntryView,
    section: usize,
    /// The weights that are ranges. `None` when no weight is known.
    weights: Option<&'a WeightRanges>,
    odds: Option<RowOdds<'a>>,
    /// The passives that the affixes add ([`SectionBody::Affixes`]).
    passives: &'a BTreeMap<String, EntryEffect>,
}

/// The odds of the rows of a section.
#[derive(Clone, Copy)]
struct RowOdds<'a> {
    choices: &'a OddsChoices,
    /// The weight of the pool that the modifiers of the section roll in.
    total: u32,
    /// The highest weight of a modifier, whose bar is full.
    highest: u32,
}

impl RowOdds<'_> {
    /// The chance of `weight`, or a dash for an affix that the item has no room for.
    fn chance(&self, group: &AffixGroupOption, weight: u32) -> String {
        if self.choices.slot.fits(group.affix_type) {
            chance_text(chance(weight, self.total))
        } else {
            "–".to_owned()
        }
    }
}

/// The part of the random pool that `section` is.
const fn pool_part(section: &DetailSection) -> Option<PoolPart> {
    match &section.body {
        SectionBody::Affixes { pool, .. } => *pool,
        _ => None,
    }
}

/// The symbol of the influence that `section` is about.
pub(super) fn symbol(
    manifest: Option<&GameAssetManifest>,
    section: &DetailSection,
) -> Option<AnyElement> {
    if pool_part(section) != Some(PoolPart::Influence) {
        return None;
    }
    let key = format!("{}icon", section.title.to_lowercase());
    render_ui_icon(manifest, &key, SYMBOL_PX)
}

/// The button that adds the influence of the section `index` to the odds.
pub(super) fn render_influence(
    view: &EntryView,
    index: usize,
    section: &DetailSection,
    cx: &Context<DatabasePage>,
) -> Option<Button> {
    let odds = view.odds.as_ref()?;
    if pool_part(section) != Some(PoolPart::Influence) {
        return None;
    }
    let is_added = odds.choices.has_influence(index);
    let label = if is_added {
        "In the pool"
    } else {
        "Add to pool"
    };
    let button = Button::new("database-influence", label)
        .compact()
        .pressed(is_added)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.change_odds(cx, |choices, _| choices.toggle_influence(index));
        }));
    Some(button)
}

/// The prefixes with the suffixes beside them, then the modifiers that are neither.
pub(super) fn render_affixes(
    view: &EntryView,
    index: usize,
    section: &DetailSection,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let SectionBody::Affixes {
        lists,
        has_weights,
        weight_ranges,
        pool,
        passives,
        note,
    } = &section.body
    else {
        return div().into_any_element();
    };
    let odds = view.odds.as_ref().filter(|_| pool.is_some());
    let rows = Rows {
        view,
        section: index,
        weights: has_weights.then_some(weight_ranges),
        odds: odds.and_then(|odds| {
            Some(RowOdds {
                choices: &odds.choices,
                total: odds.choices.total_for(&view.sections, index),
                highest: odds.highest?,
            })
        }),
        passives,
    };
    let note = note.clone().map(|note| {
        muted(note, cx)
            .debug_selector(move || format!("database-weights-note-{index}"))
            .px(px(8.))
            .pb(px(4.))
    });
    let mut first = 0;
    let lists = lists.iter().map(|list| {
        let start = first;
        first += list.groups.len();
        let groups = list.groups.iter().enumerate();
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w(px(AFFIXES_MIN_PX))
            .children(rows.list_title(list, start, cx))
            .children(groups.map(|(offset, group)| rows.affix(start + offset, group, cx)))
    });
    let lists = div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap_x(px(16.))
        .px(px(8.))
        .pb(px(8.))
        .children(lists);
    div().children(note).child(lists).into_any_element()
}

/// The row of the modifier `id` with the name `label`. A click shows or hides its tiers.
fn disclosure(
    (section, position): AffixId,
    label: String,
    is_open: bool,
    cx: &Context<DatabasePage>,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(("database-affix-title", position))
        .debug_selector(move || format!("database-affix-{section}-{position}"))
        .role(Role::Button)
        .aria_label(label)
        .aria_expanded(is_open)
        .focusable_row(theme)
        .flex()
        .flex_1()
        .items_center()
        .gap(px(8.))
        .min_w_0()
        .px(px(8.))
        .py(px(5.))
        .rounded(theme.border.radius)
        .cursor_pointer()
        .hover(|style| style.bg(theme.colors.raised))
        .child(chevron(is_open, theme))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_affix(section, position, cx)))
}

/// Whether a tier of `group` has a weight. A modifier that is always elevated has none.
fn can_roll(group: &AffixGroupOption) -> bool {
    group.tiers.iter().any(|tier| tier.weight > 0)
}

impl<'a> Rows<'a> {
    /// The passive that `group` adds.
    fn passive(&self, group: &AffixGroupOption) -> Option<&'a EntryEffect> {
        self.passives.get(&group.tiers.first()?.id)
    }

    /// The weight of `group`, without the tiers that the choices of the player exclude.
    fn weight(&self, position: usize, group: &AffixGroupOption) -> u32 {
        self.odds.map_or_else(
            || group.tiers.iter().map(|tier| tier.weight).sum(),
            |odds| odds.choices.weight((self.section, position), group),
        )
    }

    /// The kind of the affixes of `list`, whose first position is `start`, with their number and
    /// the sum of their weights.
    fn list_title(
        &self,
        list: &AffixList,
        start: usize,
        cx: &Context<DatabasePage>,
    ) -> Option<Div> {
        let title = list.title?;
        let theme = Theme::get(cx);
        let section = self.section;
        let count = localize_number(&list.groups.len().to_string());
        // The sum of ranges says nothing, because an item has one skill.
        // Neither does a sum without the weights that are not known.
        let is_known = list.groups.iter().all(has_known_weights);
        let weights = self.weights.filter(|ranges| ranges.is_empty() && is_known);
        let total = weights.map(|_| {
            let groups = (start..).zip(&list.groups);
            let total: u32 = groups.map(|(index, group)| self.weight(index, group)).sum();
            let total = localize_number(&total.to_string());
            muted(format!("Total weight {total}"), cx)
        });
        let line = div()
            .debug_selector(move || format!("database-{title}-{section}"))
            .flex()
            .flex_wrap()
            .gap_x(px(8.))
            .px(px(8.))
            .py(px(6.))
            .border_b_1()
            .border_color(theme.colors.hairline)
            .font_weight(FontWeight::SEMIBOLD)
            .child(title)
            .child(muted(count, cx).flex_1())
            .children(total);
        Some(line)
    }

    /// An affix with its best tier, and all its tiers while it is open.
    fn affix(
        &self,
        position: usize,
        group: &AffixGroupOption,
        cx: &Context<DatabasePage>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let id = (self.section, position);
        let is_open = self.view.open_affixes.contains(&id);
        let title = self.affix_title(id, group, is_open, cx);
        let line = match self.odds {
            Some(odds) => {
                let (want, block) = odds_buttons(odds.choices, id, group, cx);
                // The space stays, so the columns align.
                let button = |button| {
                    div()
                        .flex_none()
                        .when(!can_roll(group), Styled::invisible)
                        .child(button)
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(button(want))
                    .child(title)
                    .child(button(block))
            }
            None => div().flex().child(title),
        };
        let bar = self.odds.map(|odds| {
            let fits = odds.choices.slot.fits(group.affix_type);
            let weight = if fits {
                self.weight(position, group)
            } else {
                0
            };
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the width of a bar needs no precision"
            )]
            let share = chance(weight, odds.highest) as f32;
            div()
                .h(px(3.))
                .mb(px(3.))
                .rounded(px(2.))
                .bg(theme.colors.surface)
                .child(
                    div()
                        .h_full()
                        .w(relative(share))
                        .rounded(px(2.))
                        .bg(theme.colors.accent_line),
                )
        });
        div()
            .id(("database-affix", position))
            .border_b_1()
            .border_color(theme.colors.hairline)
            .child(line)
            .children(bar)
            .when(is_open, |affix| affix.child(self.tiers(id, group, cx)))
            .into_any_element()
    }

    /// The text of an affix with its weight and its chance. A click shows its tiers.
    fn affix_title(
        &self,
        id: AffixId,
        group: &AffixGroupOption,
        is_open: bool,
        cx: &Context<DatabasePage>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let count = group.tiers.len();
        let tiers = if count == 1 {
            "1 tier".to_owned()
        } else {
            format!("{count} tiers")
        };
        // The best tier that can roll says more than the best one of all.
        let best = self.odds.and_then(|odds| {
            let mut tiers = group.tiers.iter();
            tiers.find(|tier| odds.choices.allows(group, tier))
        });
        let label = best.map_or_else(
            || group.display_label.clone(),
            |tier| tier.lines.join(" / "),
        );
        let is_blocked = self.odds.is_some_and(|odds| odds.choices.is_blocked(id));
        let is_wanted = self
            .odds
            .is_some_and(|odds| odds.choices.wanted_tier(id).is_some());
        let weight = self.weight(id.1, group);
        let weights = self.weights.filter(|ranges| ranges.is_empty());
        let number = weights.map(|_| {
            let number = if has_known_weights(group) {
                localize_number(&weight.to_string())
            } else {
                UNKNOWN_WEIGHT.to_owned()
            };
            muted(number, cx)
        });
        let chance = self.odds.map(|odds| {
            if !can_roll(group) {
                "Elevated".to_owned()
            } else if is_blocked {
                "Blocked".to_owned()
            } else {
                odds.chance(group, weight)
            }
        });
        disclosure(id, label.clone(), is_open, cx)
            .when(is_wanted, |row| row.bg(theme.colors.selection_fill))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(rgb(MODIFIER_COLOR))
                    .when(is_blocked, |label| {
                        label.line_through().text_color(theme.colors.text_muted)
                    })
                    .child(label)
                    .children(
                        self.passive(group)
                            .map(|passive| passive_stats(passive, theme)),
                    ),
            )
            .child(muted(tiers, cx).flex_none().text_size(theme.text.small))
            .children(number.map(|number| number_cell(WEIGHT_PX).child(number)))
            .children(chance.map(|chance| number_cell(CHANCE_PX).child(chance)))
    }

    /// The tiers of an affix, the best first. With odds, a click on a tier wants it and the better
    /// ones.
    fn tiers(&self, id: AffixId, group: &AffixGroupOption, cx: &Context<DatabasePage>) -> Div {
        let theme = Theme::get(cx);
        let weight_width = match self.weights {
            Some(ranges) if !ranges.is_empty() => RANGE_PX,
            _ => WEIGHT_PX,
        };
        let row = |level: String, text: Div, weight: String, chance: Option<String>| {
            div()
                .flex()
                .gap(px(8.))
                .px(px(6.))
                .py(px(3.))
                .rounded(theme.border.radius)
                .child(div().flex_none().w(px(42.)).child(level))
                .child(text.flex_1().min_w_0())
                .when(self.weights.is_some(), |row| {
                    row.child(number_cell(weight_width).child(weight))
                })
                .children(chance.map(|chance| number_cell(CHANCE_PX).child(chance)))
        };
        let header = row(
            "Level".to_owned(),
            div().child("Modifier"),
            "Weight".to_owned(),
            self.odds.map(|_| "Chance".to_owned()),
        )
        .text_color(theme.colors.text_muted);
        let tiers = group.tiers.iter().enumerate().map(|(position, tier)| {
            let name = (!tier.affix_name.is_empty()).then(|| muted(tier.affix_name.clone(), cx));
            let text = div().children(tier.lines.clone()).children(name);
            let can_roll = self
                .odds
                .filter(|odds| odds.choices.allows(group, tier) && !odds.choices.is_blocked(id));
            let chance = self.odds.map(|odds| match can_roll {
                Some(_) => odds.chance(group, tier.weight),
                None => "–".to_owned(),
            });
            let row = row(tier.level.to_string(), text, self.tier_weight(tier), chance)
                .id(("database-tier", position))
                .when(self.odds.is_some() && can_roll.is_none(), |row| {
                    row.text_color(theme.colors.text_muted)
                });
            let Some(odds) = can_roll else {
                return row;
            };
            let worst = odds.choices.wanted_tier(id);
            row.debug_selector(move || format!("database-tier-{}-{}-{position}", id.0, id.1))
                .role(Role::Button)
                .aria_label(tier.lines.join(", "))
                .focusable_row(theme)
                .cursor_pointer()
                .when(worst.is_some_and(|worst| position <= worst), |row| {
                    row.bg(theme.colors.selection_fill)
                })
                .hover(|style| style.bg(theme.colors.raised))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change_odds(cx, |choices, sections| {
                        choices.toggle_wanted(sections, id, position);
                    });
                }))
        });
        div()
            .pl(px(24.))
            .pb(px(8.))
            .text_size(theme.text.small)
            .child(header)
            .children(tiers)
            .children(
                self.passive(group)
                    .map(|passive| passive_link(passive, &self.view.linked, cx)),
            )
    }

    /// The weight of `tier`, or its lowest and highest one.
    fn tier_weight(&self, tier: &AffixTierOption) -> String {
        let number = |weight: u32| localize_number(&weight.to_string());
        match self.weights.and_then(|ranges| ranges.get(&tier.id)) {
            Some(&(low, high)) => format!("{}-{}", number(low), number(high)),
            None if tier.weight == 1 => UNKNOWN_WEIGHT.to_owned(),
            None => number(tier.weight),
        }
    }
}

/// A cell of `width` for a number.
fn number_cell(width: f32) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .text_align(gpui::TextAlign::Right)
}

/// The buttons that want and that block the affix `id`.
fn odds_buttons(
    choices: &OddsChoices,
    id: AffixId,
    group: &AffixGroupOption,
    cx: &Context<DatabasePage>,
) -> (Div, Div) {
    let theme = Theme::get(cx);
    let (section, position) = id;
    let wanted = choices.wanted_tier(id);
    let is_blocked = choices.is_blocked(id);
    // A click on a wanted modifier stops wanting it, whatever its tier is.
    let tier = wanted.unwrap_or(group.tiers.len().saturating_sub(1));
    let (want_icon, want_label) = match wanted {
        Some(_) => (IconName::Check, "Stop looking for this modifier"),
        None => (IconName::Plus, "Look for this modifier"),
    };
    let want = Button::new("want", want_label)
        .icon_only(want_icon)
        .compact()
        .pressed(wanted.is_some())
        .when(wanted.is_none(), |button| button.bg(transparent_black()))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.change_odds(cx, |choices, sections| {
                choices.toggle_wanted(sections, id, tier);
            });
        }));
    let block_label = if is_blocked {
        "Allow this modifier"
    } else {
        "Block this modifier"
    };
    let block = Button::new("block", block_label)
        .icon_only(IconName::Ban)
        .compact()
        .pressed(is_blocked)
        .when(!is_blocked, |button| {
            button
                .bg(transparent_black())
                .text_color(theme.colors.text_muted)
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.change_odds(cx, |choices, _| choices.toggle_blocked(id));
        }));
    let cell = |name: &'static str, button: Button| {
        div()
            .flex_none()
            .debug_selector(move || format!("database-{name}-{section}-{position}"))
            .child(button)
    };
    (cell("want", want), cell("block", block))
}
