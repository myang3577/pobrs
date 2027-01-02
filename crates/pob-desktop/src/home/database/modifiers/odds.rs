//! The panel with the odds of the modifiers that the player looks for.

use gpui::{Context, Div, Entity, FontWeight, Subscription, Window, div, prelude::*, px};
use pob_format::localize_number;
use pob_session::database::{
    DEFAULT_ITEM_LEVEL, DatabaseCategory, DetailSection, OddsChoices, OpenSlot, SectionBody,
};
use rubigo::{Button, NumberField, NumberFieldEvent, Theme};

use super::super::DatabasePage;
use super::super::gem::whole;
use super::currency::{CurrencyChoice, CurrencyRow};
use crate::widgets::form::view_switch::view_switch;
use crate::widgets::form::{labeled, muted};

/// The highest level of an item.
const MAX_ITEM_LEVEL: f64 = 100.;

/// The odds of the modifiers of a type of item.
pub(in crate::home::database) struct OddsView {
    pub(in crate::home::database) choices: OddsChoices,
    /// The highest weight of a modifier. `None` while the weights depend on the enchantment.
    pub(super) highest: Option<u32>,
    level: Entity<NumberField>,
    currency: Option<CurrencyRow>,
    _subscription: Subscription,
}

/// The highest weight of a modifier in the random pool of `sections`.
fn highest_weight(sections: &[DetailSection]) -> Option<u32> {
    let lists = sections.iter().filter_map(|section| match &section.body {
        SectionBody::Affixes {
            lists,
            pool: Some(_),
            ..
        } => Some(lists),
        _ => None,
    });
    let groups = lists.flatten().flat_map(|list| &list.groups);
    let weights = groups.map(|group| group.tiers.iter().map(|tier| tier.weight).sum());
    weights.max()
}

impl OddsView {
    /// The odds of `sections` with a choice of `currency`, when the entry of `category` shows them
    /// and has weights.
    pub(in crate::home::database) fn new(
        category: DatabaseCategory,
        sections: &[DetailSection],
        currency: Vec<CurrencyChoice>,
        window: &mut Window,
        cx: &mut Context<DatabasePage>,
    ) -> Option<Self> {
        let has_weights = |section: &DetailSection| {
            matches!(
                section.body,
                SectionBody::Affixes {
                    has_weights: true,
                    ..
                }
            )
        };
        if category != DatabaseCategory::Modifiers || !sections.iter().any(has_weights) {
            return None;
        }
        let level = cx.new(|cx| {
            NumberField::new(Some(f64::from(DEFAULT_ITEM_LEVEL)), window, cx)
                .integer()
                .range(1., MAX_ITEM_LEVEL)
                .step_buttons()
                .aria_label("Item level", cx)
        });
        let follow = |page: &mut DatabasePage,
                      level: Entity<NumberField>,
                      _: &NumberFieldEvent,
                      cx: &mut Context<DatabasePage>| {
            let level = whole(&level, cx);
            page.change_odds(cx, |choices, _| choices.item_level = level);
        };
        Some(Self {
            choices: OddsChoices::default(),
            highest: highest_weight(sections),
            _subscription: cx.subscribe(&level, follow),
            level,
            currency: CurrencyRow::new(currency, cx),
        })
    }

    /// Starts again with the modifiers of `sections`. The item level, the currency, and the open
    /// slot stay.
    pub(in crate::home::database) fn restart(&mut self, sections: &[DetailSection]) {
        self.choices.clear();
        self.highest = highest_weight(sections);
    }

    /// The odds of `sections`, and the controls of the item. `None` while the weights are not
    /// known.
    pub(in crate::home::database) fn render(
        &self,
        sections: &[DetailSection],
        cx: &Context<DatabasePage>,
    ) -> Option<Div> {
        self.highest?;
        let theme = Theme::get(cx);
        let odds = self.choices.odds(sections);
        let number = |weight: u32| localize_number(&weight.to_string());
        let (wanted, blocked) = self.choices.counts();
        let blocked = match blocked {
            0 => String::new(),
            count => format!(", {} blocked", localize_number(&count.to_string())),
        };
        let too_low = self
            .currency
            .as_ref()
            .and_then(CurrencyRow::selected)
            .filter(|_| !self.choices.can_use_currency());
        let (first, second) = if let Some(currency) = too_low {
            let (name, level) = (&currency.name, currency.min_modifier_level);
            (
                format!("{name} needs an item level of {level} or higher"),
                "No modifier can roll".to_owned(),
            )
        } else if wanted == 0 {
            (
                "Click + on the modifiers that you want".to_owned(),
                format!("Total weight {}{blocked}", number(odds.total)),
            )
        } else {
            let tries = odds.tries().map_or_else(
                || "None of them can roll".to_owned(),
                |tries| {
                    let one_in = localize_number(&format!("{:.0}", 1. / odds.chance()));
                    let tries = localize_number(&format!("{tries:.0}"));
                    format!("About 1 in {one_in}, or {tries} tries to be 90% sure")
                },
            );
            let weights = format!("{} of {} weight", number(odds.wanted), number(odds.total));
            let wanted = localize_number(&wanted.to_string());
            (tries, format!("{weights}, {wanted} wanted{blocked}"))
        };
        let result = (wanted > 0).then(|| {
            div()
                .debug_selector(|| "database-odds-chance".to_owned())
                .text_size(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(chance_text(odds.chance()))
        });
        let currency = self.currency.as_ref().map(|currency| currency.render(cx));
        let level = div().w(px(96.)).child(self.level.clone());
        let panel = div()
            .debug_selector(|| "database-odds".to_owned())
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap_x(px(16.))
            .gap_y(px(8.))
            .px(px(14.))
            .py(px(10.))
            .rounded(theme.border.panel_radius)
            .border(theme.border.width)
            .border_color(theme.colors.hairline)
            .bg(theme.colors.surface)
            .children(result)
            .child(
                div()
                    .flex_1()
                    .min_w(px(240.))
                    .child(first)
                    .child(muted(second, cx)),
            )
            .children(currency)
            .child(labeled("Item level", level, cx))
            .child(self.render_slots(cx))
            .child(
                Button::new("database-odds-clear", "Clear")
                    .compact()
                    .disabled(self.choices.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.change_odds(cx, |choices, _| choices.clear());
                    })),
            );
        Some(panel)
    }

    /// Which affixes the item has room for.
    fn render_slots(&self, cx: &Context<DatabasePage>) -> Div {
        let slots = [
            (OpenSlot::Any, "Prefix or suffix"),
            (OpenSlot::Prefix, "Only a prefix"),
            (OpenSlot::Suffix, "Only a suffix"),
        ];
        view_switch(
            slots.map(|(slot, label)| {
                let button = Button::new(format!("database-slot-{slot:?}"), label).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.change_odds(cx, |choices, _| choices.slot = slot);
                    }),
                );
                (button, self.choices.slot == slot)
            }),
            cx,
        )
    }
}

impl DatabasePage {
    /// Selects the orb `index` of the currency row, or no orb when it is the selected one.
    pub(super) fn toggle_currency(&mut self, index: usize, cx: &mut Context<Self>) {
        let odds = self.entry_mut().and_then(|view| view.odds.as_mut());
        let Some(currency) = odds.and_then(|odds| odds.currency.as_mut()) else {
            return;
        };
        currency.toggle(index);
        let level = currency.selected().map_or(0, |orb| orb.min_modifier_level);
        self.change_odds(cx, |choices, _| choices.min_modifier_level = level);
    }

    /// Changes what the player chooses for the odds.
    pub(super) fn change_odds(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut OddsChoices, &[DetailSection]),
    ) {
        if let Some(view) = self.entry_mut()
            && let Some(odds) = &mut view.odds
        {
            change(&mut odds.choices, &view.sections);
            cx.notify();
        }
    }
}

/// The text of `chance`, from 0 to 1, in percent.
pub(super) fn chance_text(chance: f64) -> String {
    let percent = chance * 100.;
    let number = if percent >= 10. {
        format!("{percent:.1}")
    } else if percent >= 0.1 {
        format!("{percent:.2}")
    } else if percent > 0. {
        return format!("<{}%", localize_number("0.1"));
    } else {
        "0".to_owned()
    };
    format!("{}%", localize_number(&number))
}
