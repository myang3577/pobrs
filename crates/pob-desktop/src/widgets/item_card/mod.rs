//! The in-game item tooltip: a rarity-colored card with the 3-slice header art, the rarity
//! separators, the stats, the modifier blocks, and the stat changes of the item. A card that is
//! taller than the window shows its blocks in columns, as upstream tooltips do.
//!
//! [`ItemCardView`] renders raw item text, with the values that the calculation computes when the
//! caller has an [`ItemCard`]. [`ItemPreview`] fetches the card and the stat changes of a hovered
//! item on the background executor.

#[cfg(test)]
mod columns_tests;
mod diffs;
mod floating;
mod header;
mod header_art;
#[cfg(test)]
mod keywords_tests;
mod lines;
mod preview;
#[cfg(test)]
mod reminders_tests;
mod sections;
mod wide;

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Styled, Window, div, prelude::FluentBuilder, px, rgb,
};
use pob_core::item::card::ItemCard;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::views::BuildView;
use pob_session::views::items::card::{ItemArtRarity, ItemDisplay, ItemRarity, ResolvedBase};
use rubigo::Theme;

pub use self::diffs::ItemDiffSection;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) use self::diffs::diff_badges;
pub(crate) use self::floating::{Placement, floating_at, floating_card};
use self::header::CardArt;
pub(crate) use self::header_art::HeaderArt;
pub use self::preview::{COMPARE_DELAY, ItemPreview, PreviewTarget, delayed_query};
use self::sections::{CardExtras, LineIcons, ModLineControls};
pub(crate) use self::wide::WideItemCard;
use crate::assets::item_art::{ItemArtAsset, render_item_art_card, render_item_art_thumb};
use crate::dialogs::trade::ninja::Ninja;
use crate::widgets::gem_tooltip::{GemTooltipState, granted_skills_panel};
use crate::widgets::keywords::{self, TooltipCard};
use crate::widgets::passive_tooltip::columns::{
    estimate_block_height, split_into_columns, tooltip_max_height,
};

/// Card text size (`13px`).
const CARD_TEXT: f32 = 13.;
/// Minimum and maximum card widths.
const MIN_WIDTH: f32 = 260.;
/// The widest a column of the card grows.
pub(crate) const MAX_WIDTH: f32 = 360.;
/// Size of a rune or catalyst icon, which fits in a text line of the card.
const LINE_ICON_PX: f32 = 16.;
/// Card background.
const CARD_BG: u32 = 0x0e_0e_10;

/// Turns the modifier line at an index of the item text off, or on when it is off.
pub type LineToggle = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The color of a rarity, the border and header color of the card.
#[must_use]
pub fn rarity_color(rarity: ItemRarity, art: ItemArtRarity) -> Hsla {
    if art == ItemArtRarity::Foil {
        return rgb(0x82_ad_6a).into();
    }
    match rarity {
        ItemRarity::Unique => rgb(0xaf_60_25).into(),
        ItemRarity::Rare => rgb(0xff_ff_77).into(),
        ItemRarity::Magic => rgb(0x88_88_ff).into(),
        ItemRarity::Normal => rgb(0xc8_c8_c8).into(),
    }
}

/// The `[Str, Dex, Int]` that the jewel in the tree socket `socket` of `build` counts in its
/// radius, for the `Attributes in Radius:` line of its card.
#[must_use]
pub fn socket_radius_attributes(build: &BuildView, socket: u32) -> Option<[Option<f64>; 3]> {
    build
        .tree_annotations
        .radius_attributes
        .iter()
        .find(|attributes| attributes.socket_id == socket)
        .map(|attributes| attributes.values)
}

/// The color of an item name in an item list: the color of its rarity.
#[must_use]
pub fn item_name_color(raw: &str) -> Hsla {
    let display = ItemDisplay::parse(raw, None);
    rarity_color(display.rarity, display.art_rarity)
}

/// Renders an item card from raw item text.
#[derive(Clone, IntoElement)]
#[must_use]
pub struct ItemCardView {
    id: ElementId,
    raw: String,
    card: Option<ItemCard>,
    base: Option<(String, Vec<String>)>,
    ranges: bool,
    reminders: bool,
    diffs: Vec<ItemDiffSection>,
    manifest: Option<Arc<GameAssetManifest>>,
    item_art: Option<ItemArtAsset>,
    toggle: Option<LineToggle>,
    bordered: bool,
    extras: CardExtras,
    skills: Vec<(String, GemTooltipState)>,
    price: Option<Ninja>,
}

impl TooltipCard for ItemCardView {
    fn id(&self) -> String {
        self.tooltip_id()
    }

    fn card(&self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(self.clone().into_any_element())
    }
}

impl ItemCardView {
    /// The card of `raw`, with the computed values of `card` when the caller has them.
    pub fn new(raw: impl Into<String>, card: Option<ItemCard>) -> Self {
        Self {
            id: ElementId::Name("item-card".into()),
            raw: raw.into(),
            card,
            base: None,
            ranges: false,
            reminders: false,
            diffs: Vec::new(),
            manifest: None,
            item_art: None,
            toggle: None,
            bordered: true,
            extras: CardExtras::default(),
            skills: Vec::new(),
            price: None,
        }
    }

    /// Names the item, for a pinned tooltip of the card.
    pub(crate) fn tooltip_id(&self) -> String {
        format!("item-{}", self.raw)
    }

    /// Shows reminder texts without Alt on the Database page.
    pub(crate) const fn with_reminders(mut self) -> Self {
        self.reminders = true;
        self
    }

    /// Shows the database lines of the item: its variant, league, source, and upgrades.
    pub const fn database(mut self, database: bool) -> Self {
        self.extras.database = database;
        self
    }

    /// The `[Str, Dex, Int]` that the jewel counts in the radius of its tree socket.
    pub const fn radius_attributes(mut self, values: Option<[Option<f64>; 3]>) -> Self {
        self.extras.radius = values;
        self
    }

    /// The gem tooltips of the skills that the item grants, which show beside the card.
    pub fn skills(mut self, skills: Vec<(String, GemTooltipState)>) -> Self {
        self.skills = skills;
        self
    }

    /// The price of the item on poe.ninja, below its name. An item without a price has no row.
    pub(crate) fn price(mut self, price: Option<Ninja>) -> Self {
        self.price = price.filter(|price| !matches!(price, Ninja::Absent));
        self
    }

    /// The element ID of the card. Cards with line toggles need a unique one.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// The game asset manifest, for the header art, the separators, and the badges.
    pub fn manifest(mut self, manifest: Option<Arc<GameAssetManifest>>) -> Self {
        self.manifest = manifest;
        self
    }

    /// The item's 2D art, shown below the rarity header when loaded.
    pub fn item_art(mut self, art: Option<ItemArtAsset>) -> Self {
        self.item_art = art;
        self
    }

    /// The resolved base of the item, for items whose variants have other bases.
    pub fn base(mut self, base_name: impl Into<String>, base_lines: Vec<String>) -> Self {
        self.base = Some((base_name.into(), base_lines));
        self
    }

    /// Shows the ranges of the modifier values in place of the rolled values.
    pub const fn ranges(mut self, ranges: bool) -> Self {
        self.ranges = ranges;
        self
    }

    /// The stat changes of the item, one section for each change. Empty sections do not show.
    pub fn diffs(mut self, diffs: Vec<ItemDiffSection>) -> Self {
        self.diffs = diffs;
        self
    }

    /// Lets a click on a modifier line turn the line off or on.
    pub fn on_toggle_line(mut self, toggle: LineToggle) -> Self {
        self.toggle = Some(toggle);
        self
    }

    /// Draws the card without its rarity border, as inside a passive tree tooltip.
    pub const fn borderless(mut self) -> Self {
        self.bordered = false;
        self
    }

    /// The item art below the header, with its height.
    fn art_banner(&self, window: &Window, cx: &mut App) -> (f32, Option<Div>) {
        let art = self.item_art.as_ref();
        let Some((height, element)) = art.and_then(|art| render_item_art_card(art, window, cx))
        else {
            return (0.0, None);
        };
        let banner = div()
            .w_full()
            .flex()
            .justify_center()
            .items_center()
            .pt(px(6.))
            .pb(px(4.))
            .child(element);
        (height + 10.0, Some(banner))
    }

    /// The icons of the runes and the catalyst of `display` with loaded art.
    fn line_icons(&self, display: &ItemDisplay, window: &Window, cx: &mut App) -> LineIcons {
        let art = self.item_art.as_ref();
        let mut icon = |path| render_item_art_thumb(path, LINE_ICON_PX, window, cx);
        LineIcons {
            runes: display
                .runes
                .iter()
                .map(|rune| icon(art?.runes.get(rune)?))
                .collect(),
            catalyst: art.and_then(|art| icon(art.catalyst.as_ref()?)),
        }
    }

    fn display(&self) -> ItemDisplay {
        let base = self
            .base
            .as_ref()
            .map(|(base_name, base_lines)| ResolvedBase {
                base_name,
                base_lines,
            });
        ItemDisplay::parse(&self.raw, base).with_card(self.card.as_ref(), self.ranges)
    }
}

/// A block of the card: padded, centered lines.
fn block(art: bool, color: Hsla) -> Div {
    let el = div().flex().flex_col().py(px(5.6)).gap(px(0.));
    if art {
        el.px(px(12.))
    } else {
        el.border_t_1().border_color(color.opacity(0.45))
    }
}

impl RenderOnce for ItemCardView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (art_height, art_banner) = self.art_banner(window, cx);
        let display = self.display();
        let icons = self.line_icons(&display, window, cx);
        let price_height = self.price.as_ref().map_or(0.0, |_| Ninja::HEIGHT);
        let price = self.price.as_ref().map(|price| {
            let row = div()
                .id("item-card-price")
                .debug_selector(|| "item-card-price".to_owned())
                .gap(px(12.))
                .px(px(12.));
            price.render(row, window, cx)
        });
        let theme = Theme::get(cx);
        let color = rarity_color(display.rarity, display.art_rarity);
        let art = CardArt::of(self.manifest.as_deref(), &display);
        let has_art = art.header.is_some();
        let header = header::render(&display, art.header.as_ref(), color);
        let controls = ModLineControls {
            card: &self.id,
            toggle: self.toggle.as_ref(),
            inspecting: keywords::is_inspecting(window, cx),
            reminders: self.reminders,
            centered: true,
        };
        let mut blocks: Vec<(f32, AnyElement)> =
            sections::blocks(&display, controls, self.extras, icons, theme)
                .into_iter()
                .map(|block| (estimate_block_height(block.lines), block.content))
                .collect();
        if let Some(diffs) = diffs::render(&self.id, &self.diffs, theme) {
            let lines = diffs::line_estimate(&self.diffs);
            blocks.push((estimate_block_height(lines), diffs));
        }
        let view_height = f32::from(window.viewport_size().height);
        let max_height = (tooltip_max_height(view_height) - art_height - price_height).max(160.0);
        let columns = split_into_columns(blocks, Some(max_height));
        let column_count = columns.len();
        let column = |contents: Vec<AnyElement>| {
            contents.into_iter().flat_map(|content| {
                let separator = art.separator.clone().map(header::separator);
                separator
                    .into_iter()
                    .chain([block(has_art, color).child(content).into_any_element()])
            })
        };
        let body = if column_count > 1 {
            let id = self.id.clone();
            vec![
                div()
                    .flex()
                    .items_start()
                    .children(columns.into_iter().enumerate().map(|(index, contents)| {
                        let id = id.clone();
                        div()
                            .debug_selector(move || format!("{id}-column-{index}"))
                            .w(px(MAX_WIDTH))
                            .flex()
                            .flex_col()
                            .when(index > 0, |el| {
                                el.border_l_1().border_color(color.opacity(0.45))
                            })
                            .children(column(contents))
                    }))
                    .into_any_element(),
            ]
        } else {
            columns.into_iter().flat_map(column).collect()
        };
        let skills = granted_skills_panel(&self.skills, theme);
        let card = div()
            .id(self.id)
            .flex()
            .flex_col()
            .min_w(px(MIN_WIDTH))
            .when(column_count == 1, |el| el.max_w(px(MAX_WIDTH)))
            .bg(rgb(CARD_BG))
            .text_size(px(CARD_TEXT))
            .line_height(gpui::relative(theme.text.line_height))
            .text_color(theme.colors.text)
            .text_center()
            .when(self.bordered, |el| el.border_1().border_color(color))
            .when(has_art, |el| el.pb(px(8.)).overflow_hidden())
            .when(!has_art, |el| el.px(px(12.)).py(px(8.)))
            .child(header)
            .children(price)
            .children(art_banner)
            .children(body);
        match skills {
            Some(skills) => div()
                .flex()
                .items_start()
                .gap(px(5.))
                .child(card)
                .child(skills)
                .into_any_element(),
            None => card.into_any_element(),
        }
    }
}
