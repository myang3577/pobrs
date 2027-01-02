//! Tests for the listing preview window beside a price check card.

use gpui::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext, point, px};
use pob_trade::{
    ListedDamage, ListedItem, ListedLine, ListedMod, ListedModKind, ListedRarity, ListingNumbers,
    TradeListing, TradePrice,
};

use super::price::{RING, check_price, click, press};
use super::{GAME_LEFT, TestOverlay, wait};
use crate::windows::overlay::ActiveOverlay;
use crate::windows::overlay::card::{CURSOR_INTERVAL, ListingPreview, PreviewView, TestCardView};
use crate::windows::overlay::input::HeldModifier;
use crate::windows::overlay::price::PricePopup;

/// A listing of `seller` for `amount` chaos with `item`.
fn listing(seller: &str, amount: f64, item: ListedItem) -> TradeListing {
    TradeListing {
        id: String::new(),
        item_text: String::new(),
        item,
        numbers: ListingNumbers {
            item_level: Some(84),
            ..ListingNumbers::default()
        },
        price: Some(TradePrice {
            amount,
            currency: "chaos".to_owned(),
            kind: "~b/o".to_owned(),
        }),
        listed_at: Some("2026-12-08T22:31:05Z".to_owned()),
        whisper: None,
        seller: seller.to_owned(),
        weight: 0.0,
    }
}

fn ring_item(name: &str, life: &str) -> ListedItem {
    ListedItem {
        rarity: ListedRarity::Rare,
        name: Some(name.to_owned()),
        base: "Ruby Ring".to_owned(),
        properties: vec![ListedLine {
            label: "Quality (Life and Mana Modifiers)".to_owned(),
            value: "+20%".to_owned(),
            is_augmented: true,
        }],
        damage: None,
        requirements: vec![ListedLine {
            label: "Level".to_owned(),
            value: "60".to_owned(),
            is_augmented: false,
        }],
        sockets: Some("R-G".to_owned()),
        item_level: Some(84),
        mods: vec![
            ListedMod {
                kind: ListedModKind::Implicit,
                text: "+30% to Fire Resistance".to_owned(),
                tier: None,
                range: Some("20–30".to_owned()),
                stat: Some("implicit.stat_fire".to_owned()),
            },
            ListedMod {
                kind: ListedModKind::Explicit,
                text: life.to_owned(),
                tier: Some("P2".to_owned()),
                range: Some("70–79".to_owned()),
                stat: Some("explicit.stat_life".to_owned()),
            },
            ListedMod {
                kind: ListedModKind::Crafted,
                text: "+15% to all Elemental Resistances".to_owned(),
                tier: None,
                range: Some("12–15".to_owned()),
                stat: None,
            },
        ],
        states: vec!["Corrupted", "Shaper Item"],
    }
}

fn weapon_item(name: &str, mod_text: &str) -> ListedItem {
    ListedItem {
        rarity: ListedRarity::Unique,
        name: Some(name.to_owned()),
        base: "Vaal Axe".to_owned(),
        properties: vec![ListedLine {
            label: "Two Handed Axe".to_owned(),
            value: String::new(),
            is_augmented: false,
        }],
        damage: Some(ListedDamage {
            total: 612.5,
            physical: 500.0,
            elemental: 112.5,
        }),
        requirements: vec![
            ListedLine {
                label: "Level".to_owned(),
                value: "64".to_owned(),
                is_augmented: false,
            },
            ListedLine {
                label: "Str".to_owned(),
                value: "158".to_owned(),
                is_augmented: false,
            },
        ],
        sockets: Some("R-R-R-R-G-B".to_owned()),
        item_level: Some(85),
        mods: vec![
            ListedMod {
                kind: ListedModKind::Enchant,
                text: "8% increased Physical Damage".to_owned(),
                tier: None,
                range: None,
                stat: None,
            },
            ListedMod {
                kind: ListedModKind::Fractured,
                text: mod_text.to_owned(),
                tier: Some("P1".to_owned()),
                range: Some("50–60".to_owned()),
                stat: Some("fractured.stat_dex".to_owned()),
            },
            ListedMod {
                kind: ListedModKind::Desecrated,
                text: "+25% to Chaos Resistance".to_owned(),
                tier: Some("S2".to_owned()),
                range: Some("21–25".to_owned()),
                stat: None,
            },
        ],
        states: vec!["Mirrored"],
    }
}

fn set_listings(popup: &mut VisualTestContext, listings: Vec<TradeListing>) {
    let entity = popup.update(|window, cx| {
        window
            .root::<TestCardView>()
            .flatten()
            .and_then(|view| view.read(cx).price_popup())
    });
    let entity = entity.unwrap_or_else(|| unreachable!("the price popup"));
    entity.update(popup, |popup, cx| popup.set_listings(listings, cx));
    popup.run_until_parked();
}

fn preview_window(cx: &TestAppContext) -> Option<AnyWindowHandle> {
    cx.windows()
        .into_iter()
        .find(|window| window.downcast::<PreviewView>().is_some())
}

fn open_preview(cx: &TestAppContext) -> VisualTestContext {
    let window = preview_window(cx).unwrap_or_else(|| unreachable!("the preview window"));
    VisualTestContext::from_window(window, cx)
}

fn hover(id: &'static str, popup: &mut VisualTestContext) {
    let bounds = popup.debug_bounds(id);
    let bounds = bounds.unwrap_or_else(|| unreachable!("{id}"));
    popup.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    popup.run_until_parked();
}

#[gpui::test]
fn hovering_a_listing_opens_preview_changes_with_row_and_closes_on_leave(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("preview_hover", Vec::new(), cx);
    let card_place = overlay
        .input
        .window_place
        .get()
        .unwrap_or_else(|| unreachable!("the card place"));
    set_listings(
        &mut popup,
        vec![
            listing("a", 12.0, ring_item("Gale Loop", "+70 to maximum Life")),
            listing(
                "b",
                15.0,
                weapon_item("Atziri's Disfavour", "+55 to Dexterity"),
            ),
        ],
    );

    hover("price-listing-0", &mut popup);
    let first_handle = preview_window(cx).unwrap_or_else(|| unreachable!("preview opens"));
    let mut preview = VisualTestContext::from_window(first_handle, cx);
    assert!(
        preview
            .debug_bounds("listing-preview-mod: +70 to maximum Life")
            .is_some()
    );
    assert!(
        preview
            .debug_bounds("listing-preview-mod: +55 to Dexterity")
            .is_none()
    );
    assert!(
        overlay
            .input
            .mouse_passes
            .borrow()
            .iter()
            .any(|title| title.starts_with("pobrs overlay preview ")),
        "the preview lets the mouse through"
    );
    let first_place = overlay
        .input
        .window_place
        .get()
        .unwrap_or_else(|| unreachable!("the preview place"));
    assert!(first_place.left() >= card_place.right());
    assert!(first_place.size.width <= 340.0);

    hover("price-listing-1", &mut popup);
    let second_handle = preview_window(cx).unwrap_or_else(|| unreachable!("preview stays open"));
    assert_eq!(first_handle, second_handle, "keeps one preview window");
    assert!(
        preview
            .debug_bounds("listing-preview-mod: +55 to Dexterity")
            .is_some()
    );
    assert!(
        preview
            .debug_bounds("listing-preview-mod: +70 to maximum Life")
            .is_none()
    );
    let second_place = overlay
        .input
        .window_place
        .get()
        .unwrap_or_else(|| unreachable!("the moved preview place"));
    assert!(second_place.top() > first_place.top());

    hover("price-header", &mut popup);
    assert!(
        preview_window(cx).is_none(),
        "closes when mouse leaves rows"
    );
    assert_eq!(cx.windows().len(), 1, "the price card stays open");
}

#[gpui::test]
fn preview_marks_the_searched_mod(cx: &mut TestAppContext) {
    let (_overlay, _site, _popup) = check_price("preview_searched", Vec::new(), cx);
    let preview_data = ListingPreview {
        item: ring_item("Gale Loop", "+70 to maximum Life"),
        searched: vec![false, true, false],
        more: 0,
        row_y: px(320.),
    };
    cx.update(|cx| {
        let overlay = cx.global::<ActiveOverlay>().overlay.clone();
        overlay.update(cx, |overlay, cx| overlay.show_preview(1, preview_data, cx));
    });
    cx.run_until_parked();

    let mut preview = open_preview(cx);
    assert!(preview.debug_bounds("listing-preview-searched-0").is_none());
    assert!(preview.debug_bounds("listing-preview-searched-1").is_some());
    assert!(preview.debug_bounds("listing-preview-searched-2").is_none());
    assert!(
        preview
            .debug_bounds("listing-preview-mod: +70 to maximum Life")
            .is_some()
    );
}

#[gpui::test]
fn preview_shows_more_listings_text_for_grouped_row(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price("preview_more", Vec::new(), cx);
    set_listings(
        &mut popup,
        vec![
            listing("a", 12.0, ring_item("First Ring", "+90 to maximum Life")),
            listing("a", 12.0, ring_item("Second Ring", "+10 to Strength")),
            listing("a", 12.0, ring_item("Third Ring", "+10 to Strength")),
            listing("a", 12.0, ring_item("Fourth Ring", "+10 to Strength")),
        ],
    );
    hover("price-listing-0", &mut popup);
    let mut preview = open_preview(cx);
    assert!(
        preview
            .debug_bounds("listing-preview-mod: +90 to maximum Life")
            .is_some()
    );
    assert!(
        preview
            .debug_bounds("listing-preview-mod: +10 to Strength")
            .is_none()
    );
    assert!(
        preview
            .debug_bounds("3 more from this seller at this price")
            .is_some()
    );
}

/// Sets a single hand-made ring listing and hovers row 0 so the preview opens.
fn set_single_ring_and_hover(popup: &mut VisualTestContext, cx: &TestAppContext) {
    set_listings(
        popup,
        vec![listing(
            "a",
            12.0,
            ring_item("Gale Loop", "+70 to maximum Life"),
        )],
    );
    hover("price-listing-0", popup);
    assert!(preview_window(cx).is_some());
}

/// Opens a price check with one hand-made listing and hovers row 0 so the preview is open.
fn open_hovered(label: &str, cx: &mut TestAppContext) -> (TestOverlay, VisualTestContext) {
    let (overlay, _site, mut popup) = check_price(label, Vec::new(), cx);
    set_single_ring_and_hover(&mut popup, cx);
    (overlay, popup)
}

#[gpui::test]
fn preview_closes_with_the_card_in_every_case(cx: &mut TestAppContext) {
    // Esc closes card and preview.
    let (_overlay, mut popup) = open_hovered("preview_close_esc", cx);
    popup.simulate_keystrokes("escape");
    assert_eq!(cx.windows().len(), 0);

    // Click outside closes card and preview.
    let (overlay, _popup) = open_hovered("preview_close_click", cx);
    overlay.click(1500.0, 450.0, cx);
    assert_eq!(cx.windows().len(), 0);

    // Cursor leaving the card closes card and preview.
    let (overlay, _site, mut popup) = check_price("preview_close_cursor", Vec::new(), cx);
    set_listings(
        &mut popup,
        vec![listing(
            "a",
            12.0,
            ring_item("Gale Loop", "+70 to maximum Life"),
        )],
    );
    overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
    overlay.input.cursor.set(point(GAME_LEFT + 700.0, 450.0));
    popup.simulate_mouse_move(point(px(20.), px(20.)), None, Modifiers::default());
    popup.run_until_parked();
    hover("price-listing-0", &mut popup);
    assert!(preview_window(cx).is_some());
    overlay.input.cursor.set(point(GAME_LEFT + 1300.0, 450.0));
    wait(CURSOR_INTERVAL, cx);
    assert_eq!(cx.windows().len(), 0);

    // A new price check closes the old preview.
    let (overlay, _popup) = open_hovered("preview_close_new_check", cx);
    press(RING, &overlay, cx);
    assert!(preview_window(cx).is_none());
    assert_eq!(cx.windows().len(), 1);
    overlay.event_escape(cx);
    assert_eq!(cx.windows().len(), 0);

    // Opening the app closes card and preview.
    let (overlay, _popup) = open_hovered("preview_close_app", cx);
    overlay.press("Shift+Space", cx);
    assert!(preview_window(cx).is_none());
}

#[gpui::test]
fn a_click_in_the_card_keeps_the_preview_above_it(cx: &mut TestAppContext) {
    let (overlay, mut popup) = open_hovered("preview_raise", cx);
    let shown = overlay.input.shown_at.borrow().len();
    click("price-listing-0", &mut popup);
    popup.run_until_parked();
    assert!(overlay.input.shown_at.borrow().len() > shown);
    assert!(preview_window(cx).is_some());
}

#[gpui::test]
fn preview_closes_on_tab_switch_and_new_search(cx: &mut TestAppContext) {
    let (_overlay, mut popup) = open_hovered("preview_close_tabs", cx);
    let entity = popup
        .update(|window, cx| {
            window
                .root::<TestCardView>()
                .flatten()
                .and_then(|view| view.read(cx).price_popup())
        })
        .unwrap_or_else(|| unreachable!("the price popup"));

    // The row of the next answer can be under the mouse. Then a new window shows its item.
    let old = preview_window(cx);
    popup.update(|window, cx| {
        entity.update(cx, |popup, cx| popup.show_base(true, window, cx));
    });
    popup.run_until_parked();
    assert_ne!(
        preview_window(cx),
        old,
        "the other search closes the preview"
    );

    set_single_ring_and_hover(&mut popup, cx);
    let old = preview_window(cx);

    entity.update(&mut popup, PricePopup::search_again);
    popup.run_until_parked();
    assert_ne!(preview_window(cx), old, "a new search closes the preview");
}
