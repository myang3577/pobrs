//! The item header of the Crafting page: the base, the item level, the rarity, the influences, and
//! the modifiers of the item, with the ways to and from the build. It stays while the parts of the
//! page change.

mod base;
mod card;
mod mods;
mod pickers;

use gpui::{
    AnyElement, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
use pob_session::crafting::bench::CraftingBench;
use rubigo::{Button, Icon, IconName, Menu, MenuItem, NumberField, NumberFieldEvent, Panel, Theme};

use self::mods::RollSliders;
pub(super) use self::pickers::{open_base_picker, open_build_items, open_mod_picker};
use super::craft_hue;
use super::prices::{open_prices, prices_button};
use super::shared::width::MeasuredWidth;
use super::state::CraftState;
use crate::widgets::colors;

/// Width of the header from which the modifiers are beside the base.
const WIDE_FROM: f32 = 600.;
/// Width of the header for the first frame.
const FIRST_WIDTH: f32 = 340.;

/// The view of the header.
pub(super) struct ItemHeader {
    state: Entity<CraftState>,
    level: Entity<NumberField>,
    sliders: RollSliders,
    width: MeasuredWidth,
    _subscriptions: [Subscription; 2],
}

impl ItemHeader {
    pub(super) fn new(
        state: Entity<CraftState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let level = cx.new(|cx| {
            NumberField::new(None, window, cx)
                .integer()
                .range(1., 100.)
                .compact(cx)
                .aria_label("Item level", cx)
        });
        let subscriptions = [
            cx.observe(&state, |header, _, cx| header.sync(cx)),
            cx.subscribe(&level, |header, _, event, cx| {
                let NumberFieldEvent::Commit(value) = *event;
                if let Some(value) = value {
                    header.set_level(value, cx);
                }
            }),
        ];
        let mut header = Self {
            state,
            level,
            sliders: RollSliders::default(),
            width: MeasuredWidth::default(),
            _subscriptions: subscriptions,
        };
        header.sync(cx);
        header
    }

    /// Shows the item level and the values of the item in their controls.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let bench = state.bench();
        let level = bench.map(|bench| f64::from(bench.item().item_level));
        let locked = bench.is_none_or(|bench| bench.choice().is_some());
        let mods = bench.map_or_default(CraftingBench::mods);
        self.level.update(cx, |field, cx| {
            field.set_value(level, cx);
            field.set_disabled(locked, cx);
        });
        self.sync_sliders(&mods, locked, cx);
        cx.notify();
    }

    fn set_level(&self, value: f64, cx: &mut Context<Self>) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "The field holds whole numbers from 1 to 100."
        )]
        let level = value as u16;
        self.state.update(cx, |state, cx| {
            state.change(|bench| bench.set_item_level(level), cx);
        });
    }

    /// "Take from build", "Send to build", and the button of the prices.
    fn render_transfer(&self, cx: &Context<Self>) -> [AnyElement; 3] {
        let can_replace = {
            let bench = self.state.read(cx).bench();
            bench.is_some_and(CraftingBench::can_replace)
        };
        let take = Button::new("craft-take", "Take from build")
            .icon(IconName::Import)
            .compact()
            .on_click(cx.listener(|header, _, window, cx| {
                open_build_items(&header.state, window, cx);
            }));
        let state = self.state.downgrade();
        let send = Menu::new("craft-send", "Send to build", move |_, _| {
            let entry = |label: &'static str, icon, replace| {
                let state = state.clone();
                MenuItem::action(label, move |_, cx| {
                    let _ = state.update(cx, |state, cx| state.send_to_build(replace, cx));
                })
                .icon(icon)
            };
            vec![
                entry("Add as a new item", IconName::Plus, false),
                entry("Replace the item in the build", IconName::Copy, true).disabled(!can_replace),
            ]
        })
        .compact();
        let prices = prices_button("craft-prices-open")
            .icon_only(IconName::Coins)
            .on_click(cx.listener(|header, _, window, cx| {
                open_prices(&header.state, window, cx);
            }));
        [
            take.into_any_element(),
            send.into_any_element(),
            prices.into_any_element(),
        ]
    }

    /// The modifier lines that the engine cannot read, a note when it read too many modifiers, and
    /// the reason why the last action did not work.
    fn render_warnings(&self, cx: &Context<Self>) -> Vec<Div> {
        let state = self.state.read(cx);
        let unknown = state.bench().map_or(&[][..], CraftingBench::unknown_lines);
        let mut warnings = Vec::new();
        if !unknown.is_empty() {
            let text = format!(
                "These lines stay on the item, but the crafting rules do not count them: {}",
                unknown.join("; ")
            );
            warnings.push(warning("craft-unknown-lines", text.into(), cx));
        }
        if state.bench().is_some_and(CraftingBench::is_over_limit) {
            let text = "The item has more modifiers than its limit, because its modifiers could \
                        not be read exactly.";
            warnings.push(warning("craft-over-limit", text.into(), cx));
        }
        if let Some(error) = state.error() {
            warnings.push(warning("craft-error", error.clone(), cx));
        }
        warnings
    }
}

/// A line with a warning sign.
pub(super) fn warning(id: &'static str, text: SharedString, cx: &gpui::App) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(move || id.to_owned())
        .flex()
        .gap(px(8.))
        .text_size(theme.text.compact)
        .child(
            div().flex_none().pt(px(2.)).child(
                Icon::new(IconName::TriangleAlert)
                    .size(px(15.))
                    .color(colors::warn()),
            ),
        )
        .child(div().flex_1().min_w_0().child(text))
}

impl Render for ItemHeader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = self.width.get(FIRST_WIDTH) >= WIDE_FROM;
        let base = self.render_base(window, cx);
        let mods = self.render_mods(cx);
        let warnings = self.render_warnings(cx);
        // The buttons fit beside the title only in a wide header.
        let transfer = Vec::from(self.render_transfer(cx));
        let (title_transfer, narrow_transfer) = if wide {
            (transfer, Vec::new())
        } else {
            (Vec::new(), transfer)
        };
        let column = || div().min_w_0().flex().flex_col().gap(px(12.));
        let content = if wide {
            div()
                .flex()
                .gap(px(24.))
                .child(
                    column()
                        .flex_none()
                        .w(px(320.))
                        .children(base)
                        .children(warnings),
                )
                .child(column().flex_1().children(mods))
        } else {
            let row = div().flex().flex_wrap().gap(px(8.));
            column()
                .child(row.children(narrow_transfer))
                .children(base)
                .children(warnings)
                .children(mods)
        };
        let panel = Panel::new("Item").icon(IconName::Shirt, craft_hue());
        let panel = title_transfer.into_iter().fold(panel, Panel::action);
        div()
            .relative()
            .child(self.width.probe(cx))
            .child(panel.child(content))
    }
}
