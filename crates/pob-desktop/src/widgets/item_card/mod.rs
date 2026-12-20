//! The in-game item tooltip: a rarity-colored card with the 3-slice header art, the rarity
//! separators, the stats, the modifier blocks, and the stat changes of the item.
//!
//! [`ItemCardView`] renders raw item text, with the values that the calculation computes when the
//! caller has an [`ItemCard`]. [`ItemPreview`] fetches the card and the stat changes of a hovered
//! item on the background executor.

mod diffs;
mod floating;
mod header;
mod lines;
mod preview;
mod sections;

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Styled, Window, div, prelude::FluentBuilder, px, rgb,
};
use pob_core::item::card::ItemCard;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::views::BuildView;
use pob_session::views::items::card::{ItemArtRarity, ItemDisplay, ItemRarity, ResolvedBase};
use rubigo::Theme;

pub use self::diffs::ItemDiffSection;
pub(crate) use self::floating::{Placement, floating_at, floating_card};
use self::header::CardArt;
pub use self::preview::{COMPARE_DELAY, ItemPreview, PreviewTarget, delayed_query};
use self::sections::CardExtras;
use crate::assets::item_art::render_item_art_card;
use crate::widgets::gem_tooltip::{GemTooltipState, granted_skills_panel};

/// Card text size (`13px`).
const CARD_TEXT: f32 = 13.;
/// Minimum and maximum card widths.
const MIN_WIDTH: f32 = 260.;
const MAX_WIDTH: f32 = 360.;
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
#[derive(IntoElement)]
#[must_use]
pub struct ItemCardView {
    id: ElementId,
    raw: String,
    card: Option<ItemCard>,
    base: Option<(String, Vec<String>)>,
    ranges: bool,
    diffs: Vec<ItemDiffSection>,
    manifest: Option<Arc<GameAssetManifest>>,
    item_art: Option<SharedString>,
    toggle: Option<LineToggle>,
    bordered: bool,
    extras: CardExtras,
    skills: Vec<(String, GemTooltipState)>,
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
            diffs: Vec::new(),
            manifest: None,
            item_art: None,
            toggle: None,
            bordered: true,
            extras: CardExtras::default(),
            skills: Vec::new(),
        }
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

    /// Canonical GPUI asset path of the item's 2D art, shown below the rarity header when loaded.
    pub fn item_art(mut self, path: Option<SharedString>) -> Self {
        self.item_art = path;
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
        let item_art = self
            .item_art
            .as_ref()
            .and_then(|path| render_item_art_card(path, window, cx));
        let theme = Theme::get(cx);
        let display = self.display();
        let color = rarity_color(display.rarity, display.art_rarity);
        let art = CardArt::of(self.manifest.as_deref(), &display);
        let has_art = art.header.is_some();
        let mut parts: Vec<AnyElement> = vec![header::render(&display, art.header.as_ref(), color)];
        if let Some(item_art) = item_art {
            parts.push(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .items_center()
                    .pt(px(6.))
                    .pb(px(4.))
                    .child(item_art)
                    .into_any_element(),
            );
        }
        let separator = || art.separator.clone().map(header::separator);
        let line_toggle = (&self.id, self.toggle.as_ref());
        let blocks = sections::blocks(&display, line_toggle, self.extras, theme);
        for content in blocks {
            parts.extend(separator());
            parts.push(block(has_art, color).child(content).into_any_element());
        }
        if let Some(diffs) = diffs::render(&self.id, &self.diffs, theme) {
            parts.extend(separator());
            parts.push(block(has_art, color).child(diffs).into_any_element());
        }
        let skills = granted_skills_panel(&self.skills, theme);
        let card = div()
            .id(self.id)
            .flex()
            .flex_col()
            .min_w(px(MIN_WIDTH))
            .max_w(px(MAX_WIDTH))
            .bg(rgb(CARD_BG))
            .text_size(px(CARD_TEXT))
            .line_height(gpui::relative(theme.text.line_height))
            .text_color(theme.colors.text)
            .text_center()
            .when(self.bordered, |el| el.border_1().border_color(color))
            .when(has_art, |el| el.pb(px(8.)).overflow_hidden())
            .when(!has_art, |el| el.px(px(12.)).py(px(8.)))
            .children(parts);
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
