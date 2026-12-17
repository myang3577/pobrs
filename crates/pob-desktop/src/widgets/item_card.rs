//! PoE-style item card widget used by socket tooltips and item previews.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ObjectFit, ParentElement, RenderOnce,
    SharedString, Styled, StyledImage, Window, div, img, prelude::FluentBuilder, px, rgb,
};
use pob_core::item::card::{CardLine, CardLineKind, CardSection, ItemCard};
use pob_data_gen::assets::GameAssetManifest;
use rubigo::Theme;

use super::colors;
use crate::assets::asset_path;

/// Header metadata parsed from raw item text for display.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedHeader {
    rarity: String,
    name: String,
    base_type: Option<String>,
    influences: Vec<String>,
    flags: Vec<String>,
    fallback_mods: Vec<String>,
    is_foil: bool,
}

fn parse_header_section_line(
    line: &str,
    is_foil: &mut bool,
    influences: &mut Vec<String>,
    title_lines: &mut Vec<String>,
    fallback_mods: &mut Vec<String>,
) {
    if let Some(val) = line.strip_prefix("Foil:")
        && !val.trim().is_empty()
    {
        *is_foil = true;
        return;
    }
    if is_metadata_line(line) {
        if let Some(inf) = parse_influence(line) {
            influences.push(inf);
        }
        return;
    }
    if title_lines.len() < 2 {
        title_lines.push(line.to_owned());
    } else {
        fallback_mods.push(line.to_owned());
    }
}

fn parse_body_section_line(
    line: &str,
    flags: &mut Vec<String>,
    influences: &mut Vec<String>,
    fallback_mods: &mut Vec<String>,
) {
    if matches!(
        line,
        "Corrupted" | "Mirrored" | "Split" | "Synthesised Item" | "Fractured Item"
    ) {
        flags.push(line.to_owned());
    } else if let Some(inf) = parse_influence(line) {
        influences.push(inf);
    } else if !is_metadata_line(line) {
        fallback_mods.push(line.to_owned());
    }
}

fn parse_header(raw: &str) -> ParsedHeader {
    let mut rarity = "NORMAL".to_owned();
    let mut title_lines: Vec<String> = Vec::new();
    let mut influences: Vec<String> = Vec::new();
    let mut flags: Vec<String> = Vec::new();
    let mut fallback_mods: Vec<String> = Vec::new();
    let mut is_foil = false;
    let mut past_header = false;

    for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line == "--------" {
            past_header = true;
        } else if let Some(rest) = line.strip_prefix("Rarity:") {
            rarity = rest.trim().to_ascii_uppercase();
        } else if !past_header {
            parse_header_section_line(
                line,
                &mut is_foil,
                &mut influences,
                &mut title_lines,
                &mut fallback_mods,
            );
        } else {
            parse_body_section_line(line, &mut flags, &mut influences, &mut fallback_mods);
        }
    }

    let name = title_lines.first().cloned().unwrap_or_default();
    let base_type = title_lines.get(1).cloned();
    ParsedHeader {
        rarity,
        name,
        base_type,
        influences,
        flags,
        fallback_mods,
        is_foil,
    }
}

fn is_metadata_line(line: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "Item Class:",
        "Unique ID:",
        "Item Level:",
        "Quality:",
        "Sockets:",
        "LevelReq:",
        "Implicits:",
        "Radius:",
        "Limited to:",
        "Selected Variant:",
        "Variant:",
        "Crafted:",
        "Prefix:",
        "Suffix:",
        "League:",
        "Catalyst:",
        "CatalystQuality:",
        "Cluster Jewel",
        "Armour:",
        "Evasion:",
        "Energy Shield:",
    ];
    PREFIXES.iter().any(|prefix| line.starts_with(prefix))
}

fn parse_influence(line: &str) -> Option<String> {
    const INFLUENCES: &[&str] = &[
        "Shaper Item",
        "Elder Item",
        "Crusader Item",
        "Redeemer Item",
        "Hunter Item",
        "Warlord Item",
        "Searing Exarch Item",
        "Eater of Worlds Item",
    ];
    INFLUENCES
        .iter()
        .find(|&&inf| line.eq_ignore_ascii_case(inf))
        .map(|&inf| inf.trim_end_matches(" Item").to_owned())
}

fn rarity_color(rarity: &str, is_foil: bool) -> Hsla {
    if is_foil {
        return rgb(0x82_ad_6a).into();
    }
    match rarity {
        "MAGIC" => rgb(0x88_88_ff).into(),
        "RARE" => rgb(0xf0_e6_8c).into(),
        "UNIQUE" => rgb(0xaf_60_25).into(),
        "RELIC" => rgb(0x60_c0_60).into(),
        _ => rgb(0xc8_c8_c8).into(),
    }
}

fn header_prefix(rarity: &str, is_foil: bool) -> &'static str {
    if is_foil {
        return "itemsheaderfoil";
    }
    match rarity {
        "MAGIC" => "itemsheadermagic",
        "RARE" => "itemsheaderrare",
        "UNIQUE" => "itemsheaderunique",
        "RELIC" => "itemsheaderrelic",
        _ => "itemsheadernormal",
    }
}

fn mod_color(line: &CardLine, theme: &Theme) -> Hsla {
    if !line.supported {
        return colors::stat_negative();
    }
    if line.disabled {
        return theme.colors.text_muted;
    }
    match line.kind {
        CardLineKind::Crafted | CardLineKind::Enchant => rgb(0xb4_b4_ff).into(),
        CardLineKind::Fractured => rgb(0xa2_91_62).into(),
        CardLineKind::Rune => rgb(0x7f_e0_b8).into(),
        CardLineKind::Implicit | CardLineKind::Explicit => rgb(0x88_88_ff).into(),
    }
}

/// Renders a `PoE` item card from raw item text and an optional computed [`ItemCard`].
#[derive(IntoElement)]
#[must_use]
pub struct ItemCardView {
    raw: String,
    card: Option<ItemCard>,
    manifest: Option<Arc<GameAssetManifest>>,
}

impl ItemCardView {
    /// Creates an item card for `raw` text and optional precomputed `card`.
    pub fn new(raw: impl Into<String>, card: Option<ItemCard>) -> Self {
        Self {
            raw: raw.into(),
            card,
            manifest: None,
        }
    }

    /// Attaches the game asset manifest for 3-slice rarity header art.
    pub fn manifest(mut self, manifest: Option<Arc<GameAssetManifest>>) -> Self {
        self.manifest = manifest;
        self
    }

    fn header_slices(&self, rarity: &str, is_foil: bool) -> Option<[SharedString; 3]> {
        let manifest = self.manifest.as_ref()?;
        let prefix = header_prefix(rarity, is_foil);
        let slice = |part: &str| {
            manifest
                .ui_icons
                .get(&format!("{prefix}{part}"))
                .map(|path| SharedString::from(asset_path(manifest.game, path)))
        };
        Some([slice("left")?, slice("middle")?, slice("right")?])
    }

    fn render_header(&self, parsed: &ParsedHeader, theme: &Theme) -> Div {
        let color = rarity_color(&parsed.rarity, parsed.is_foil);
        let title = div()
            .flex()
            .flex_col()
            .items_center()
            .relative()
            .text_color(color)
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(theme.text.size)
                    .child(parsed.name.clone()),
            )
            .when_some(parsed.base_type.as_ref(), |el, base| {
                el.child(div().text_size(theme.text.compact).child(base.clone()))
            })
            .when(!parsed.influences.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.colors.text_muted)
                        .child(parsed.influences.join(" · ")),
                )
            });

        let Some([left, middle, right]) = self.header_slices(&parsed.rarity, parsed.is_foil) else {
            return div()
                .flex()
                .justify_center()
                .px(px(10.))
                .py(px(5.))
                .border_b_1()
                .border_color(colors::border())
                .child(title);
        };
        div()
            .relative()
            .flex()
            .justify_center()
            .items_center()
            .min_h(px(36.))
            .px(px(32.))
            .py(px(4.))
            .overflow_hidden()
            .child(
                img(middle)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            )
            .child(img(left).absolute().top_0().left_0().h_full())
            .child(img(right).absolute().top_0().right_0().h_full())
            .child(title)
    }
}

fn section_block(lines: Vec<AnyElement>, theme: &Theme) -> Option<Div> {
    if lines.is_empty() {
        return None;
    }
    Some(
        div()
            .px(px(10.))
            .py(px(4.))
            .border_t_1()
            .border_color(colors::border())
            .flex()
            .flex_col()
            .items_center()
            .text_size(theme.text.small)
            .line_height(gpui::relative(1.25))
            .children(lines),
    )
}

fn render_card_section(lines: &[CardLine], section: CardSection, theme: &Theme) -> Option<Div> {
    let elements: Vec<AnyElement> = lines
        .iter()
        .filter(|line| line.section == section)
        .map(|line| {
            div()
                .text_color(mod_color(line, theme))
                .child(line.text.clone())
                .into_any_element()
        })
        .collect();
    section_block(elements, theme)
}

impl RenderOnce for ItemCardView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let parsed = parse_header(&self.raw);
        let border_color = rarity_color(&parsed.rarity, parsed.is_foil);
        let mut root = div()
            .flex()
            .flex_col()
            .bg(rgb(0x0014_1416))
            .border_1()
            .border_color(border_color)
            .child(self.render_header(&parsed, theme));

        if let Some(card) = &self.card {
            let mut stat_lines: Vec<AnyElement> = Vec::new();
            for prop in &card.properties {
                let value_color = if prop.modified {
                    rgb(0x88_88_ff).into()
                } else {
                    theme.colors.text
                };
                stat_lines.push(
                    div()
                        .flex()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_color(theme.colors.text_muted)
                                .child(format!("{}:", prop.label)),
                        )
                        .child(div().text_color(value_color).child(prop.value.clone()))
                        .into_any_element(),
                );
            }
            if !card.requirements.is_empty() {
                stat_lines.push(
                    div()
                        .flex()
                        .gap(px(3.))
                        .child(div().text_color(theme.colors.text_muted).child("Requires"))
                        .child(
                            div()
                                .text_color(theme.colors.text)
                                .child(card.requirements.join(", ")),
                        )
                        .into_any_element(),
                );
            }
            root = root
                .children(section_block(stat_lines, theme))
                .children(render_card_section(
                    &card.lines,
                    CardSection::Enchant,
                    theme,
                ))
                .children(render_card_section(
                    &card.lines,
                    CardSection::Implicit,
                    theme,
                ))
                .children(render_card_section(
                    &card.lines,
                    CardSection::Explicit,
                    theme,
                ));
        } else if !parsed.fallback_mods.is_empty() {
            let lines = parsed
                .fallback_mods
                .iter()
                .map(|line| {
                    div()
                        .text_color(rgb(0x88_88_ff))
                        .child(line.clone())
                        .into_any_element()
                })
                .collect();
            root = root.children(section_block(lines, theme));
        }

        if !parsed.flags.is_empty() {
            let flag_lines = parsed
                .flags
                .iter()
                .map(|flag| {
                    let color = if flag == "Corrupted" {
                        colors::danger()
                    } else {
                        theme.colors.text_muted
                    };
                    div()
                        .text_color(color)
                        .child(flag.clone())
                        .into_any_element()
                })
                .collect();
            root = root.children(section_block(flag_lines, theme));
        }
        root
    }
}
