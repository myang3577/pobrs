//! The trade dialogs: the trade search of the Items tab ("Trade for these items"), and Buy
//! Similar of an item. The Timeless Jewel finder uses their realm and league controls.
//!
//! The dialogs send no login and no data about the user to the trade site.

mod buy_similar;
pub(crate) mod ninja;
mod search;
pub(crate) mod site;
pub(crate) mod site_controls;

use gpui::{
    App, ClipboardItem, Context, Div, Entity, EventEmitter, Hsla, IntoElement, ParentElement,
    SharedString, Styled, div, prelude::*, px,
};
use pob_session::views::items::card::{ItemArtRarity, ItemRarity};

use rubigo::Modal;

use self::site_controls::SiteControls;
use crate::widgets::colors;
use crate::widgets::item_card::rarity_color;

pub(crate) use self::buy_similar::BuySimilarDialog;
pub(crate) use self::search::{
    SearchSettings, TradeResult, TradeResults, TradeSearchDialog, TradeSearchRow,
};

/// A trade dialog closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TradeDialogClosed;

/// Opens the trade site page `url` in the browser, and copies it, as upstream does.
pub(crate) fn open_trade_page(url: String, cx: &mut App) {
    cx.open_url(&url);
    cx.write_to_clipboard(ClipboardItem::new_string(url));
}

/// The modal of the trade dialog `D` of `width`: the realm, league, and status of `site` at its
/// top, and why the league list did not load. Escape and Close close it.
fn trade_modal<D: EventEmitter<TradeDialogClosed>>(
    (id, title): (&'static str, impl Into<SharedString>),
    width: f32,
    site: &Entity<SiteControls>,
    cx: &Context<D>,
) -> Modal {
    let dialog = cx.weak_entity();
    let error = site
        .read(cx)
        .error()
        .map(|error| format!("Couldn't load leagues: {error}"));
    Modal::new(id, title)
        .w(px(width))
        .on_close(move |_, cx| {
            let _ = dialog.update(cx, |_, cx| cx.emit(TradeDialogClosed));
        })
        .child(site.clone())
        .children(error.map(|error| div().text_color(colors::warn()).child(error)))
}

/// `element` with the debug selector `id`, which the tests find it by.
pub(crate) fn tagged(id: String, element: impl IntoElement) -> Div {
    div().debug_selector(move || id.clone()).child(element)
}

/// The color of the name of a unique item.
fn unique_color() -> Hsla {
    rarity_color(ItemRarity::Unique, ItemArtRarity::Unique)
}
