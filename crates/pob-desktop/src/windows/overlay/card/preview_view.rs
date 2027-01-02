//! The view of a listed item in the preview window, styled like [`crate::widgets::item_card`].

use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Pixels, Render, Styled,
    WeakEntity, Window, div, prelude::*, px, relative, rgb,
};
use pob_core::item::card::CardLineKind;
use pob_session::views::items::card::{ItemArtRarity, ItemRarity};
use pob_trade::{ListedDamage, ListedItem, ListedLine, ListedMod, ListedModKind, ListedRarity};
use rubigo::Theme;

use super::Overlay;
use super::preview::ListingPreview;
use crate::widgets::{colors, item_card};

/// The largest width of a listing preview card.
pub(super) const PREVIEW_MAX_WIDTH: Pixels = px(400.);

/// Color of a desecrated modifier (`PoE` 2).
const DESECRATED_COLOR: u32 = 0x78_d6_6b;
/// Color of a Scourge modifier (`PoE` 1).
const SCOURGE_COLOR: u32 = 0xff_6e_25;
/// Color of a mutated modifier, such as on a Foulborn unique item.
const MUTATED_COLOR: u32 = 0xca_8a_ff;

/// Which separator-delimited group a mod belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ModGroup {
    Enchant,
    Rune,
    Scourge,
    Implicit,
    Explicit,
}

const fn mod_group(kind: ListedModKind) -> ModGroup {
    match kind {
        ListedModKind::Enchant => ModGroup::Enchant,
        ListedModKind::Rune => ModGroup::Rune,
        ListedModKind::Scourge => ModGroup::Scourge,
        ListedModKind::Implicit => ModGroup::Implicit,
        ListedModKind::Explicit
        | ListedModKind::Fractured
        | ListedModKind::Crafted
        | ListedModKind::Desecrated
        | ListedModKind::Mutated => ModGroup::Explicit,
    }
}

fn rarity_color(rarity: ListedRarity, theme: &Theme) -> Hsla {
    match rarity {
        ListedRarity::Normal => item_card::rarity_color(ItemRarity::Normal, ItemArtRarity::Normal),
        ListedRarity::Magic => item_card::rarity_color(ItemRarity::Magic, ItemArtRarity::Normal),
        ListedRarity::Rare => item_card::rarity_color(ItemRarity::Rare, ItemArtRarity::Normal),
        ListedRarity::Unique => item_card::rarity_color(ItemRarity::Unique, ItemArtRarity::Normal),
        ListedRarity::Gem => colors::tone_color(Some("gem"), theme.colors.text),
        ListedRarity::Currency | ListedRarity::Other => {
            colors::tone_color(Some("currency"), theme.colors.text)
        }
    }
}

fn mod_color(kind: ListedModKind) -> Hsla {
    match kind {
        ListedModKind::Explicit => item_card::kind_color(CardLineKind::Explicit),
        ListedModKind::Implicit => item_card::kind_color(CardLineKind::Implicit),
        ListedModKind::Enchant => item_card::kind_color(CardLineKind::Enchant),
        ListedModKind::Crafted => item_card::kind_color(CardLineKind::Crafted),
        ListedModKind::Fractured => item_card::kind_color(CardLineKind::Fractured),
        ListedModKind::Rune => item_card::kind_color(CardLineKind::Rune),
        ListedModKind::Desecrated => rgb(DESECRATED_COLOR).into(),
        ListedModKind::Scourge => rgb(SCOURGE_COLOR).into(),
        ListedModKind::Mutated => rgb(MUTATED_COLOR).into(),
    }
}

fn state_color(state: &str, theme: &Theme) -> Hsla {
    match state {
        "Corrupted" | "Twice Corrupted" | "Unidentified" => rgb(item_card::FLAG_COLOR).into(),
        "Mirrored" | "Split" => rgb(item_card::VALUE).into(),
        _ => theme.colors.text_muted,
    }
}

fn format_dps(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    let text = format!("{rounded:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_owned()
}

fn header(item: &ListedItem, color: Hsla) -> Div {
    let title = item.name.as_deref().filter(|name| !name.is_empty());
    let (primary, secondary) = match title {
        Some(name) => (name, (!item.base.is_empty()).then_some(item.base.as_str())),
        None => (item.base.as_str(), None),
    };
    div().pb(px(5.6)).text_color(color).child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .min_w_0()
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().text_size(px(16.)).child(primary.to_owned()))
            .when_some(secondary, |el, base| el.child(base.to_owned())),
    )
}

fn property_line(prop: &ListedLine, theme: &Theme) -> AnyElement {
    let muted = theme.colors.text_muted;
    if prop.value.is_empty() {
        return item_card::line(&[(&prop.label, muted)], theme.colors.text);
    }
    let label = format!("{}: ", prop.label);
    item_card::line(
        &[
            (&label, muted),
            (
                &prop.value,
                item_card::value_color(prop.is_augmented, theme),
            ),
        ],
        theme.colors.text,
    )
}

fn damage_line(damage: ListedDamage, theme: &Theme) -> Option<AnyElement> {
    if damage.total <= 0.0 {
        return None;
    }
    let muted = theme.colors.text_muted;
    let text = theme.colors.text;
    let total = format_dps(damage.total);
    let physical = (damage.physical > 0.0).then(|| format_dps(damage.physical));
    let elemental = (damage.elemental > 0.0).then(|| format_dps(damage.elemental));
    let mut parts: Vec<(&str, Hsla)> = vec![("DPS: ", muted), (&total, text)];
    if let Some(physical) = &physical {
        parts.push((", Physical: ", muted));
        parts.push((physical, text));
    }
    if let Some(elemental) = &elemental {
        parts.push((", Elemental: ", muted));
        parts.push((elemental, text));
    }
    Some(item_card::line(&parts, text))
}

fn requirements_line(requirements: &[ListedLine], theme: &Theme) -> Option<AnyElement> {
    let entries = requirements.iter().map(|req| {
        (
            req.label.as_str(),
            req.value.as_str(),
            item_card::value_color(req.is_augmented, theme),
            true,
        )
    });
    item_card::requirements_line_from(entries, theme)
}

fn sockets_and_level_block(item: &ListedItem, color: Hsla, theme: &Theme) -> Option<Div> {
    let muted = theme.colors.text_muted;
    let mut lines = Vec::new();
    if let Some(sockets) = item
        .sockets
        .as_deref()
        .filter(|sockets| !sockets.is_empty())
    {
        lines.push(item_card::line(
            &[("Sockets: ", muted), (sockets, theme.colors.text)],
            theme.colors.text,
        ));
    }
    if let Some(level) = item.item_level {
        let value = level.to_string();
        lines.push(item_card::line(
            &[("Item Level: ", muted), (&value, theme.colors.text)],
            theme.colors.text,
        ));
    }
    (!lines.is_empty()).then(|| item_card::block(false, color).children(lines))
}

fn mod_row(index: usize, mod_line: &ListedMod, is_searched: bool, theme: &Theme) -> Div {
    let color = mod_color(mod_line.kind);
    let mod_text = mod_line.text.clone();
    let lines: Vec<Div> = mod_line
        .text
        .lines()
        .map(|line| div().child(line.to_owned()))
        .collect();
    let small_muted = |text: &String| {
        div()
            .flex_none()
            .text_size(px(item_card::EFFECTIVE_TEXT))
            .text_color(theme.colors.text_muted)
            .child(text.clone())
    };
    div()
        .flex()
        .items_baseline()
        .gap(px(6.))
        .w_full()
        .px(px(4.))
        .py(px(1.))
        .rounded(theme.border.radius)
        .when(is_searched, |row| {
            row.debug_selector(move || format!("listing-preview-searched-{index}"))
                .bg(theme.colors.selection_fill)
        })
        .children(mod_line.tier.as_ref().map(small_muted))
        .child(
            div()
                .debug_selector(move || format!("listing-preview-mod: {mod_text}"))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .text_center()
                .text_color(color)
                .when(mod_line.kind == ListedModKind::Enchant, Styled::italic)
                .children(lines),
        )
        .children(mod_line.range.as_ref().map(small_muted))
}

fn mod_blocks(mods: &[ListedMod], searched: &[bool], color: Hsla, theme: &Theme) -> Vec<Div> {
    let mut groups: Vec<(ModGroup, Vec<Div>)> = Vec::new();
    for (index, mod_line) in mods.iter().enumerate() {
        let group = mod_group(mod_line.kind);
        let is_searched = searched.get(index).copied().unwrap_or(false);
        let row = mod_row(index, mod_line, is_searched, theme);
        if let Some((last, rows)) = groups.last_mut()
            && *last == group
        {
            rows.push(row);
        } else {
            groups.push((group, vec![row]));
        }
    }
    groups
        .into_iter()
        .map(|(_, rows)| item_card::block(false, color).children(rows))
        .collect()
}

/// The view of a listed item in its own preview window.
pub(in crate::windows::overlay) struct PreviewView {
    card_number: u64,
    preview_number: u64,
    max_height: Pixels,
    preview: ListingPreview,
    overlay: WeakEntity<Overlay>,
}

impl PreviewView {
    pub(super) const fn new(
        card_number: u64,
        preview_number: u64,
        max_height: Pixels,
        preview: ListingPreview,
        overlay: WeakEntity<Overlay>,
    ) -> Self {
        Self {
            card_number,
            preview_number,
            max_height,
            preview,
            overlay,
        }
    }

    pub(super) fn set_preview(&mut self, preview: ListingPreview, cx: &mut Context<Self>) {
        self.preview = preview;
        cx.notify();
    }
}

impl Render for PreviewView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let item = &self.preview.item;
        let color = rarity_color(item.rarity, theme);
        let properties = (!item.properties.is_empty()).then(|| {
            item_card::block(false, color).children(
                item.properties
                    .iter()
                    .map(|prop| property_line(prop, theme)),
            )
        });
        let damage = item
            .damage
            .and_then(|damage| damage_line(damage, theme))
            .map(|line| item_card::block(false, color).child(line));
        let requirements = requirements_line(&item.requirements, theme)
            .map(|line| item_card::block(false, color).child(line));
        let sockets_level = sockets_and_level_block(item, color, theme);
        let mods = mod_blocks(&item.mods, &self.preview.searched, color, theme);
        let states = (!item.states.is_empty()).then(|| {
            item_card::block(false, color).children(item.states.iter().map(|&state| {
                div()
                    .w_full()
                    .text_color(state_color(state, theme))
                    .child(state)
            }))
        });
        let more = (self.preview.more > 0).then(|| {
            let text = format!("{} more from this seller at this price", self.preview.more);
            let selector = text.clone();
            item_card::block(false, color).child(
                div()
                    .debug_selector(move || selector.clone())
                    .w_full()
                    .text_size(px(item_card::EFFECTIVE_TEXT))
                    .text_color(theme.colors.text_muted)
                    .child(text),
            )
        });
        let card = div()
            .id("listing-preview-card")
            .debug_selector(|| "listing-preview".to_owned())
            .flex()
            .flex_none()
            .flex_col()
            .min_w(px(item_card::MIN_WIDTH))
            .max_w(PREVIEW_MAX_WIDTH)
            .max_h(self.max_height)
            .overflow_hidden()
            .bg(rgb(item_card::CARD_BG))
            .border_1()
            .border_color(color)
            .px(px(12.))
            .py(px(8.))
            .text_size(px(item_card::CARD_TEXT))
            .line_height(relative(theme.text.line_height))
            .text_color(theme.colors.text)
            .text_center()
            .child(header(item, color))
            .children(properties)
            .children(damage)
            .children(requirements)
            .children(sockets_level)
            .children(mods)
            .children(states)
            .children(more);
        let view = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .items_start()
            .on_children_prepainted(move |children, _, cx| {
                if let Some(card) = children.first() {
                    let size = card.size;
                    let _ = view.update(cx, |view, cx| {
                        let overlay = view.overlay.clone();
                        let card_number = view.card_number;
                        let preview_number = view.preview_number;
                        cx.defer(move |cx| {
                            let _ = overlay.update(cx, |overlay, cx| {
                                overlay.fit_preview(card_number, preview_number, size, cx);
                            });
                        });
                    });
                }
            })
            .font_family(theme.text.game_family.clone())
            .font_features(theme.text.features.clone())
            .child(card)
    }
}
