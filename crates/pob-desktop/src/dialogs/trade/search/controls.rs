//! The controls of the trade search that apply to every row: the sort of the results, the stat
//! weights, and the search options (`TradeQuery:PriceItem`, `SetStatWeights`, and the query
//! options of `TradeQueryGenerator:RequestQuery`).

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Subscription,
    Window, div, prelude::*, px,
};
use pob_build::trade::{
    EldritchMods, TradeJewelType, TradeModGroup, TradeModsMode, TradePriceFilter,
    TradeQueryOptions, TradeResultMods, TradeStatWeight, default_trade_stat_weights,
};
use pob_core::Game;
use pob_trade::TradeSortMode;
use rubigo::{
    Button, Checkbox, NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent, Theme,
};

use super::TradeSearchDialog;
use crate::dialogs::trade::tagged;
use crate::tabs::tree::toolbar::power_stats::item_sort_stats;

/// The widest a drop-down of the controls grows.
const SELECT_MAX_WIDTH: f32 = 220.;
/// Width of a number field.
const FIELD_WIDTH: f32 = 80.;

/// The eldritch choices of `PoE` 1: what happens to the implicits, and which ones the search
/// weighs when the listings keep them.
const ELDRITCH: [(&str, TradeModsMode, EldritchMods); 4] = [
    (
        "Copy current",
        TradeModsMode::CopyCurrent,
        EldritchMods::Regular,
    ),
    ("Keep regular", TradeModsMode::Keep, EldritchMods::Regular),
    (
        "Keep with presence",
        TradeModsMode::Keep,
        EldritchMods::WithPresence,
    ),
    ("Remove", TradeModsMode::Remove, EldritchMods::Regular),
];

/// The jewel types of each game.
const fn jewel_types(game: Game) -> [(&'static str, TradeJewelType); 2] {
    match game {
        Game::Poe1 => [
            ("Base", TradeJewelType::Base),
            ("Abyss", TradeJewelType::Abyss),
        ],
        Game::Poe2 => [
            ("Base", TradeJewelType::Base),
            ("Radius", TradeJewelType::Radius),
        ],
    }
}

/// The `price` options of the `PoE` 2 trade site, with their labels. The first one finds prices in
/// each currency.
const POE2_CURRENCIES: [(&str, Option<&str>); 13] = [
    ("Exalted Orb Equivalent", None),
    ("Exalted, Chaos, or Divine", Some("exalted_chaos_divine")),
    ("Exalted or Divine Orbs", Some("exalted_divine")),
    ("Exalted Orb", Some("exalted")),
    ("Chaos Orb", Some("chaos")),
    ("Divine Orb", Some("divine")),
    ("Orb of Augmentation", Some("aug")),
    ("Orb of Transmutation", Some("transmute")),
    ("Regal Orb", Some("regal")),
    ("Vaal Orb", Some("vaal")),
    ("Orb of Annulment", Some("annul")),
    ("Orb of Alchemy", Some("alch")),
    ("Mirror of Kalandra", Some("mirror")),
];

/// What the user chose in the controls. The next dialog for the same items starts with it. A
/// drop-down has the index of its chosen entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SearchSettings {
    sort: usize,
    weights: Vec<TradeStatWeight>,
    weight_stat: usize,
    max_price: Option<f64>,
    currency: usize,
    min_ward: Option<f64>,
    mirrored: bool,
    corrupted: bool,
    added: usize,
    anoints: usize,
    jewel_type: usize,
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            sort: 0,
            weights: default_trade_stat_weights(),
            weight_stat: 0,
            max_price: None,
            currency: 0,
            min_ward: None,
            mirrored: true,
            corrupted: true,
            added: 0,
            anoints: 0,
            jewel_type: 0,
        }
    }
}

fn select(
    (id, label): (&'static str, &'static str),
    labels: &[&str],
    selected: usize,
    cx: &mut App,
) -> Entity<Select> {
    let entries = labels
        .iter()
        .map(|label| SelectEntry::option(*label))
        .collect();
    cx.new(|cx| {
        Select::new(id, entries, cx)
            .aria_label(label)
            .fit_widest_option(px(SELECT_MAX_WIDTH))
            .selected(Some(selected))
    })
}

/// A number field from 0 to `highest` that can be empty.
fn limit_field(
    label: &'static str,
    value: Option<f64>,
    highest: f64,
    window: &mut Window,
    cx: &mut App,
) -> Entity<NumberField> {
    cx.new(|cx| {
        NumberField::new(value, window, cx)
            .clearable()
            .range(0.0, highest)
            .aria_label(label, cx)
    })
}

fn chosen(select: &Entity<Select>, cx: &App) -> usize {
    select.read(cx).selected_index().unwrap_or(0)
}

/// The controls of every row.
pub(super) struct SearchControls {
    game: Game,
    sort: Entity<Select>,
    weights: Vec<TradeStatWeight>,
    weight_stat: Entity<Select>,
    weight: Entity<NumberField>,
    max_price: Entity<NumberField>,
    /// The currency of the price (`PoE` 2).
    currency: Entity<Select>,
    min_ward: Entity<NumberField>,
    mirrored: bool,
    corrupted: bool,
    added: Entity<Select>,
    anoints: Entity<Select>,
    jewel_type: Entity<Select>,
    _subscriptions: Vec<Subscription>,
}

impl SearchControls {
    pub(super) fn new(
        game: Game,
        settings: SearchSettings,
        window: &mut Window,
        cx: &mut Context<TradeSearchDialog>,
    ) -> Self {
        let sort_labels: Vec<&str> = TradeSortMode::ALL.iter().map(|mode| mode.label()).collect();
        let sort = select(("trade-sort", "Sort by"), &sort_labels, settings.sort, cx);
        let stats = item_sort_stats(game);
        let stat_labels: Vec<&str> = stats.iter().map(|(label, _)| *label).collect();
        let weight_stat = select(
            ("trade-weight-stat", "Weighted stat"),
            &stat_labels,
            settings.weight_stat,
            cx,
        );
        let weights = settings.weights;
        let shown_weight = weight_of(
            &weights,
            stats.get(settings.weight_stat).map_or("", |(_, stat)| stat),
        );
        let weight = cx.new(|cx| {
            NumberField::new(Some(shown_weight), window, cx)
                .range(0.0, 1.0)
                .step(0.05)
                .aria_label("Weight", cx)
        });
        let max_price = limit_field(
            max_price_label(game),
            settings.max_price,
            1_000_000.0,
            window,
            cx,
        );
        let currency_labels = POE2_CURRENCIES.map(|(label, _)| label);
        let currency = select(
            ("trade-currency", "Currency"),
            &currency_labels,
            settings.currency,
            cx,
        );
        let min_ward = limit_field("Min Runic Ward", settings.min_ward, 100_000.0, window, cx);
        let added_labels: Vec<&str> = match game {
            Game::Poe1 => ELDRITCH.iter().map(|(label, _, _)| *label).collect(),
            Game::Poe2 => TradeModsMode::ALL.iter().map(|mode| mode.label()).collect(),
        };
        let added = select(
            ("trade-added-mods", added_label(game)),
            &added_labels,
            settings.added,
            cx,
        );
        let mode_labels: Vec<&str> = TradeModsMode::ALL.iter().map(|mode| mode.label()).collect();
        let anoints = select(
            ("trade-anoints", anoint_label(game)),
            &mode_labels,
            settings.anoints,
            cx,
        );
        let jewel_labels: Vec<&str> = jewel_types(game).iter().map(|(label, _)| *label).collect();
        let jewel_type = select(
            ("trade-jewel-type", "Jewel type"),
            &jewel_labels,
            settings.jewel_type,
            cx,
        );
        let subscriptions = vec![
            cx.subscribe(&sort, |this, _, event: &SelectEvent, cx| {
                if matches!(event, SelectEvent::Change(_)) {
                    this.resort(cx);
                }
            }),
            cx.subscribe(&weight_stat, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(index) = event {
                    this.controls.show_weight(*index, cx);
                }
            }),
            cx.subscribe(&weight, |this, _, event: &NumberFieldEvent, cx| {
                let NumberFieldEvent::Commit(value) = event;
                this.controls.set_weight(value.unwrap_or(0.0), cx);
                cx.notify();
            }),
        ];
        Self {
            game,
            sort,
            weights,
            weight_stat,
            weight,
            max_price,
            currency,
            min_ward,
            mirrored: settings.mirrored,
            corrupted: settings.corrupted,
            added,
            anoints,
            jewel_type,
            _subscriptions: subscriptions,
        }
    }

    /// The choices for the next dialog.
    pub(super) fn settings(&self, cx: &App) -> SearchSettings {
        SearchSettings {
            sort: chosen(&self.sort, cx),
            weights: self.weights(),
            weight_stat: chosen(&self.weight_stat, cx),
            max_price: self.max_price.read(cx).value(),
            currency: chosen(&self.currency, cx),
            min_ward: self.min_ward.read(cx).value(),
            mirrored: self.mirrored,
            corrupted: self.corrupted,
            added: chosen(&self.added, cx),
            anoints: chosen(&self.anoints, cx),
            jewel_type: chosen(&self.jewel_type, cx),
        }
    }

    /// The prices that the next searches find. `PoE` 1 searches take a highest price in Divine
    /// Orbs.
    fn price(&self, cx: &App) -> Option<TradePriceFilter> {
        let max = self.max_price.read(cx).value().filter(|&max| max > 0.0);
        let currency = match self.game {
            Game::Poe1 => max.and(Some("divine")),
            Game::Poe2 => POE2_CURRENCIES
                .get(chosen(&self.currency, cx))
                .and_then(|(_, id)| *id),
        };
        (max.is_some() || currency.is_some()).then(|| TradePriceFilter {
            max,
            currency: currency.map(str::to_owned),
        })
    }

    /// The sort of the results.
    pub(super) fn sort(&self, cx: &App) -> TradeSortMode {
        TradeSortMode::ALL[chosen(&self.sort, cx).min(TradeSortMode::ALL.len() - 1)]
    }

    /// The stat weights of the next searches.
    pub(super) fn weights(&self) -> Vec<TradeStatWeight> {
        self.weights.clone()
    }

    fn stat_at(&self, index: usize) -> Option<&'static str> {
        item_sort_stats(self.game).get(index).map(|(_, stat)| *stat)
    }

    fn show_weight(&self, index: usize, cx: &mut App) {
        let value = self
            .stat_at(index)
            .map_or(0.0, |stat| weight_of(&self.weights, stat));
        self.weight
            .update(cx, |field, cx| field.set_value(Some(value), cx));
    }

    fn set_weight(&mut self, value: f64, cx: &App) {
        let Some(stat) = self.stat_at(chosen(&self.weight_stat, cx)) else {
            return;
        };
        self.weights.retain(|weight| weight.stat != stat);
        if value > 0.0 {
            self.weights.push(TradeStatWeight {
                stat: stat.to_owned(),
                weight: value.min(1.0),
            });
        }
    }

    fn reset_weights(&mut self, cx: &mut App) {
        self.weights = default_trade_stat_weights();
        self.show_weight(chosen(&self.weight_stat, cx), cx);
    }

    /// The options of the next searches.
    pub(super) fn options(&self, cx: &App) -> TradeQueryOptions {
        let added = chosen(&self.added, cx);
        let (added, eldritch) = match self.game {
            Game::Poe1 => ELDRITCH.get(added).map_or(
                (TradeModsMode::CopyCurrent, EldritchMods::Regular),
                |(_, mode, eldritch)| (*mode, *eldritch),
            ),
            Game::Poe2 => (
                TradeModsMode::ALL.get(added).copied().unwrap_or_default(),
                EldritchMods::Regular,
            ),
        };
        let anoints = TradeModsMode::ALL
            .get(chosen(&self.anoints, cx))
            .copied()
            .unwrap_or_default();
        let jewel_type = jewel_types(self.game)
            .get(chosen(&self.jewel_type, cx))
            .map_or(TradeJewelType::Base, |(_, kind)| *kind);
        TradeQueryOptions {
            stat_weights: self.weights(),
            jewel_type,
            extra_mods: if self.corrupted {
                vec![TradeModGroup::Corrupted]
            } else {
                Vec::new()
            },
            eldritch,
            include_mirrored: self.mirrored,
            price: self.price(cx),
            min_ward: self
                .min_ward
                .read(cx)
                .value()
                .and_then(|ward| format!("{ward:.0}").parse().ok()),
            result_mods: TradeResultMods { anoints, added },
            ..TradeQueryOptions::default()
        }
    }

    fn weights_text(&self) -> String {
        let stats = item_sort_stats(self.game);
        let names: Vec<String> = self
            .weights
            .iter()
            .map(|weight| {
                let label = stats
                    .iter()
                    .find(|(_, stat)| *stat == weight.stat)
                    .map_or(weight.stat.as_str(), |(label, _)| label);
                format!("{label} {:.2}", weight.weight)
            })
            .collect();
        if names.is_empty() {
            "No stat weights set.".to_owned()
        } else {
            format!("Weights: {}", names.join(", "))
        }
    }
}

/// The weight of `stat` in `weights`, 0 when it has none.
fn weight_of(weights: &[TradeStatWeight], stat: &str) -> f64 {
    weights
        .iter()
        .find(|weight| weight.stat == stat)
        .map_or(0.0, |weight| weight.weight)
}

const fn added_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Eldritch implicits",
        Game::Poe2 => "Augments",
    }
}

const fn max_price_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Max price (divine)",
        Game::Poe2 => "Max price",
    }
}

const fn anoint_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Anoints and enchantments",
        Game::Poe2 => "Anoints",
    }
}

const CURRENCY_TIP: &str = "Finds only items priced in the chosen currency, even without a max \
                            price. Exalted Orb Equivalent finds prices in any currency.";

const ADDED_TIP: &str = "Copy current: copies these mods from your equipped item onto each \
                         listing without weighting them in the search.\nKeep: includes these mods \
                         in the search weights and keeps them on listings.\nRemove: ignores and \
                         removes these mods from listings.";

impl TradeSearchDialog {
    /// The sort, the weights, and the options.
    pub(super) fn render_controls(&self, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let controls = &self.controls;
        let label = |text: &'static str| {
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(text)
        };
        let field = |entity: &Entity<NumberField>| div().w(px(FIELD_WIDTH)).child(entity.clone());
        let dialog = cx.weak_entity();
        let reset = Button::new("trade-weights-reset", "Reset")
            .compact()
            .on_click(move |_, _, cx| {
                let _ = dialog.update(cx, |dialog, cx| {
                    dialog.controls.reset_weights(cx);
                    cx.notify();
                });
            });
        let check = |id: &'static str,
                     text: &'static str,
                     checked: bool,
                     set: fn(&mut SearchControls, bool)| {
            let dialog = cx.weak_entity();
            Checkbox::new(id, text, checked).on_change(move |checked, _, cx| {
                let checked = *checked;
                let _ = dialog.update(cx, |dialog, cx| {
                    set(&mut dialog.controls, checked);
                    cx.notify();
                });
            })
        };
        let row = || div().flex().flex_wrap().items_center().gap(px(8.));
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                row()
                    .child(label("Sort by:"))
                    .child(controls.sort.clone())
                    .child(label("Stat weight:"))
                    .child(tagged(
                        "trade-weight-stat".to_owned(),
                        controls.weight_stat.clone(),
                    ))
                    .child(tagged("trade-weight".to_owned(), field(&controls.weight)))
                    .child(reset),
            )
            .child(label_text(controls.weights_text(), cx))
            .child(
                row()
                    .child(label(max_price_label(controls.game)))
                    .child(field(&controls.max_price))
                    .when(controls.game == Game::Poe2, |row| {
                        row.child(tip("trade-currency-tip", &controls.currency, CURRENCY_TIP))
                            .child(label("Min Runic Ward:"))
                            .child(field(&controls.min_ward))
                    })
                    .child(check(
                        "trade-mirrored",
                        "Mirrored items",
                        controls.mirrored,
                        |c, v| c.mirrored = v,
                    ))
                    .child(check(
                        "trade-corrupted",
                        "Corrupted implicits",
                        controls.corrupted,
                        |c, v| c.corrupted = v,
                    )),
            )
            .child(
                row()
                    .child(label(added_label(controls.game)))
                    .child(tip("trade-added-tip", &controls.added, ADDED_TIP))
                    .child(label(anoint_label(controls.game)))
                    .child(controls.anoints.clone())
                    .child(label("Jewel type:"))
                    .child(controls.jewel_type.clone()),
            )
            .into_any_element()
    }
}

/// `select` with a tooltip.
fn tip(id: &'static str, select: &Entity<Select>, text: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .child(select.clone())
        .tooltip(move |_, cx| cx.new(|_| rubigo::TextTooltip(text.into())).into())
}

fn label_text(text: String, cx: &App) -> impl IntoElement {
    let theme = Theme::get(cx);
    div()
        .text_size(theme.text.compact)
        .text_color(theme.colors.text_muted)
        .child(text)
}
