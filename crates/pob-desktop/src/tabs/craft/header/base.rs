//! The base of the item: its art and name, the item level, the rarity, and the influences.

use gpui::{
    AnyElement, AppContext, Context, Div, Hsla, ParentElement, Styled, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_craft::item::{Influence, Rarity};
use pob_session::crafting::bench::CraftingBench;
use pob_session::views::items::card::{ItemArtRarity, ItemRarity};
use rubigo::{Button, IconName, TextTooltip, Theme};

use super::ItemHeader;
use super::card::CardTooltip;
use super::pickers::open_base_picker;
use crate::widgets::form::muted;
use crate::widgets::form::view_switch::view_switch;
use crate::widgets::item_card::rarity_color;

/// Side of the art of the item.
const ART_SIDE: f32 = 56.;

/// The rarities, with the names of the buttons.
const RARITIES: [(Rarity, ItemRarity, &str); 3] = [
    (Rarity::Normal, ItemRarity::Normal, "Normal"),
    (Rarity::Magic, ItemRarity::Magic, "Magic"),
    (Rarity::Rare, ItemRarity::Rare, "Rare"),
];

fn color_of(rarity: Rarity) -> Hsla {
    let rarity = RARITIES.iter().find(|(own, ..)| *own == rarity);
    let rarity = rarity.map_or(ItemRarity::Normal, |(_, rarity, _)| *rarity);
    rarity_color(rarity, ItemArtRarity::Normal)
}

impl ItemHeader {
    pub(super) fn render_base(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let state = self.state.read(cx);
        let bench = state.bench()?;
        let locked = bench.choice().is_some();
        let item = bench.item().clone();
        let name = bench.game().base_name(&item).to_owned();
        let def = bench.game().engine().base(item.base).map(|base| &base.def);
        let class = def.map_or_default(|def| def.item_type.clone());
        let base_id = def.and_then(|def| def.base_id.clone());
        let influences = influence_rows(bench);
        let art = state.art();

        let color = color_of(item.rarity);
        let side = ART_SIDE - 6.;
        let art = art.draw(base_id.as_deref(), side, IconName::Shirt, window, cx);
        let title = self.render_title(art, (&name, &class), color, locked, cx);
        let base = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(title)
            .child(self.render_level_and_rarity(item.rarity, locked, cx))
            .children(Self::render_influences(&influences, locked, cx))
            .when(item.corrupted, |column| {
                let danger = Theme::get(cx).colors.danger;
                column.child(div().text_color(danger).child("Corrupted"))
            });
        Some(base)
    }

    /// The art with the item card as its tooltip, the name, and the class.
    fn render_title(
        &self,
        art: AnyElement,
        (name, class): (&str, &str),
        color: Hsla,
        locked: bool,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let state = self.state.clone();
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .id("craft-item-art")
                    .debug_selector(|| "craft-item-art".to_owned())
                    .flex_none()
                    .size(px(ART_SIDE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme.border.radius)
                    .bg(color.opacity(0.09))
                    .border_1()
                    .border_color(color.opacity(0.38))
                    .child(art)
                    .tooltip(move |_, cx| {
                        if let Some(card) = CardTooltip::of(&state, cx) {
                            return cx.new(|_| card).into();
                        }
                        let text = "Reveal the modifiers to see the item card";
                        cx.new(|_| TextTooltip(text.into())).into()
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .debug_selector(|| "craft-item-name".to_owned())
                            .text_size(theme.text.heading)
                            .font_weight(theme.text.section_weight)
                            .text_color(color)
                            .child(name.to_owned()),
                    )
                    .child(muted(class.to_owned(), cx).text_size(theme.text.small)),
            )
            .child(
                Button::new("craft-base", "Change base")
                    .icon_only(IconName::Pencil)
                    .compact()
                    .disabled(locked)
                    .on_click(cx.listener(|header, _, window, cx| {
                        open_base_picker(&header.state, window, cx);
                    })),
            )
    }

    fn render_level_and_rarity(&self, rarity: Rarity, locked: bool, cx: &Context<Self>) -> Div {
        let rarities = RARITIES.map(|(own, _, label)| {
            let button = Button::new(format!("craft-rarity-{}", label.to_lowercase()), label)
                .disabled(locked)
                .on_click(cx.listener(move |header, _, _, cx| {
                    header.state.update(cx, |state, cx| {
                        state.change(|bench| bench.set_rarity(own), cx);
                    });
                }));
            (button, own == rarity)
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(view_switch(rarities, cx).flex_none())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(muted("Item level", cx))
                    .child(
                        div()
                            .debug_selector(|| "craft-item-level".to_owned())
                            .w(px(52.))
                            .child(self.level.clone()),
                    ),
            )
    }

    /// The influences of a `PoE` 1 item. `None` when the base takes none.
    fn render_influences(
        rows: &[(Influence, bool, bool)],
        locked: bool,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if rows.is_empty() {
            return None;
        }
        let buttons = rows.iter().map(|&(influence, on, usable)| {
            Button::new(
                format!("craft-influence-{}", influence.key()),
                influence.name(),
            )
            .compact()
            .pressed(on)
            .disabled(locked || !usable)
            .on_click(cx.listener(move |header, _, _, cx| {
                header.state.update(cx, |state, cx| {
                    state.change(|bench| bench.toggle_influence(influence), cx);
                });
            }))
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(muted("Influences", cx))
                .child(div().flex().flex_wrap().gap(px(6.)).children(buttons)),
        )
    }
}

/// Each influence of the base, whether the item has it, and whether the user can change it. Empty
/// for a base without influences.
fn influence_rows(bench: &CraftingBench) -> Vec<(Influence, bool, bool)> {
    let engine = bench.game().engine();
    let base = bench.item().base;
    if engine.game() != Game::Poe1 {
        return Vec::new();
    }
    Influence::ALL
        .into_iter()
        .filter(|&influence| !engine.influence_tag_ids(base, influence).is_empty())
        .map(|influence| {
            let on = bench.item().influences.contains(&influence);
            (influence, on, bench.takes_influence(influence))
        })
        .collect()
}
