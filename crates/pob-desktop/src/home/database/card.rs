//! The card of the entry that shows, as the game draws it.

use gpui::{AnyElement, App, Context, FontWeight, Window, div, prelude::*, px};
use pob_session::database::{EntryCard, TextBlock};
use pob_session::views::tree::nodes::TreeNodeView;
use rubigo::{Button, IconName, Theme};

use super::details::EntryView;
use super::{DatabaseEvent, DatabasePage};
use crate::assets::item_art::render_item_art_box;
use crate::assets::row_icon::{RowIcon, render_icon};
use crate::widgets::item_card::ItemCardView;
use crate::widgets::keywords::{KeywordText, keyword_card};
use crate::widgets::passive_tooltip::{HeaderSlices, PassiveTooltip};
use crate::widgets::tooltip_box;

/// The width of a card of text.
const TEXT_CARD_PX: f32 = 360.;
/// The space between the border and the content of a card of text.
const TEXT_CARD_PADDING_PX: f32 = 12.;
/// The size of the picture of a card of text.
const ART_PX: f32 = 48.;

impl DatabasePage {
    /// The card of `view`.
    pub(super) fn render_card(
        view: &EntryView,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &view.card {
            EntryCard::Gem(_) => view
                .gem
                .as_ref()
                .map_or_else(|| div().into_any_element(), |gem| gem.render(cx)),
            EntryCard::Item(item) => {
                let card = ItemCardView::new(item.raw.clone(), item.card.clone())
                    .id("database-item")
                    .manifest(view.manifest.clone())
                    .item_art(view.item_art.clone())
                    .ranges(true)
                    .with_reminders()
                    .database(item.is_unique)
                    .base(item.base_name.clone(), item.base_lines.clone());
                let price = view.render_price(window, cx);
                view.with_variants(card, price, cx)
            }
            EntryCard::Passive(passive) => passive_card(view, &passive.node).into_any_element(),
            EntryCard::AtlasPassive(node) => {
                let id = node.id;
                let show = Button::new("database-show-on-atlas", "Show on the Atlas")
                    .icon(IconName::Map)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(DatabaseEvent::ShowOnAtlas(id));
                    }));
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(12.))
                    .child(passive_card(view, node))
                    .child(show)
                    .into_any_element()
            }
            EntryCard::Keyword(keyword) => {
                keyword_card(keyword, "database-keyword", cx).into_any_element()
            }
            EntryCard::Text(blocks) | EntryCard::Tattoo { blocks, .. } => {
                let height = view.category.illustration_height();
                let (illustration, art) = match (&view.row.icon, height) {
                    (RowIcon::Item(path), Some(height)) => {
                        // An illustration is as wide as the text.
                        let width = TEXT_CARD_PADDING_PX.mul_add(-2., TEXT_CARD_PX);
                        let size = (width, width * height);
                        (render_item_art_box(path, size, window, cx), None)
                    }
                    (icon, _) => (None, render_icon(icon, ART_PX, window, cx)),
                };
                render_text(view, blocks, illustration, art, cx)
            }
        }
    }
}

/// The tooltip of the passive `node`, as the tree shows it.
fn passive_card(view: &EntryView, node: &TreeNodeView) -> PassiveTooltip {
    let header = view
        .manifest
        .as_deref()
        .and_then(|manifest| HeaderSlices::of(manifest, node, false));
    PassiveTooltip::new(node.clone())
        .on_page()
        .header(header)
        .manifest(view.manifest.clone())
        .recipe(view.recipe.clone())
}

/// The card of an entry that has no tooltip in the game client data.
fn render_text(
    view: &EntryView,
    blocks: &[TextBlock],
    illustration: Option<AnyElement>,
    art: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    let entry = &view.row.entry;
    let title = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .children(art)
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .text_size(theme.text.heading)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(entry.name.clone()),
                )
                .child(
                    div()
                        .text_color(theme.colors.text_muted)
                        .children(entry.kind().map(str::to_owned)),
                ),
        );
    let blocks = blocks.iter().enumerate().map(|(index, block)| {
        let lines = block.lines.iter().enumerate();
        div()
            .id(("database-block", index))
            .pt(px(8.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .flex()
            .flex_col()
            .gap(px(3.))
            .children(block.heading.clone().map(|heading| {
                div()
                    .text_color(theme.colors.text_muted)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading)
            }))
            .children(lines.map(|(line, text)| KeywordText::new(line, text.clone())))
    });
    tooltip_box(cx)
        .debug_selector(|| "database-text-card".to_owned())
        .w(px(TEXT_CARD_PX))
        .p(px(TEXT_CARD_PADDING_PX))
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(illustration)
        .child(title)
        .children(blocks)
        .into_any_element()
}
