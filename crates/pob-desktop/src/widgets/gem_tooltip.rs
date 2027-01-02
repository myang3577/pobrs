//! Gem hover tooltip card rendering [`pob_build::GemTooltip`] lines, optional `PoE` 2 gem artwork,
//! quality preview lines, and stat change diffs.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Div, Entity, FontWeight, HighlightStyle, Hsla, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, RenderImage, RenderOnce, SharedString, Styled,
    StyledImage, Task, Window, div, img, prelude::FluentBuilder, px, rgb, rgba,
};
use pob_build::{
    GemLineStyle, GemPick, GemTextColor, GemTooltip, GemTooltipLine, PreviewStatDelta,
};
use pob_core::Game;
use pob_data_gen::assets::SpriteRect;
use pob_session::BuildSession;
use pob_session::assets::resolvers::{resolve_gem_background, resolve_gem_icon};
use rubigo::Theme;

use super::colors;
use super::keywords::KeywordText;
use super::stat_deltas::render_stat_diff_section;
use crate::assets::sprite_image;
use crate::session::SessionController;

const ART_BG_WIDTH_PX: f32 = 212.0;
const ART_BG_HEIGHT_PX: f32 = 112.0;
const ART_ICON_SIZE_PX: f32 = 32.0;
/// Muted reminder color matching passive tooltip reminders (`#A0A080`).
const REMINDER_COLOR: u32 = 0xa0_a0_80;

/// Decoded `PoE` 2 artwork banner (background + optional icon) for a gem hover tooltip.
#[derive(Clone)]
pub struct GemTooltipArt {
    /// Cropped `gem_backgrounds` sprite image.
    pub background: Arc<RenderImage>,
    /// Optional cropped `gem_icons` sprite image.
    pub icon: Option<Arc<RenderImage>>,
}

/// State of an asynchronously loaded gem tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GemTooltipState {
    /// Loading from the session.
    Loading,
    /// Loaded tooltip data.
    Ready(GemTooltip),
    /// Load failed with an error message.
    Error(String),
}

/// Renders one gem tooltip card for a skill granted by a passive node or gem slot.
#[derive(IntoElement)]
#[must_use]
pub struct GemTooltipCard {
    name_spec: String,
    state: GemTooltipState,
    framed: bool,
    art: Option<GemTooltipArt>,
    footer: Option<AnyElement>,
}

impl GemTooltipCard {
    /// Creates a gem tooltip card showing `state`, falling back to `name_spec` while loading.
    pub fn new(name_spec: impl Into<String>, state: GemTooltipState) -> Self {
        Self {
            name_spec: name_spec.into(),
            state,
            framed: false,
            art: None,
            footer: None,
        }
    }

    /// Wraps the card in the in-game dark tooltip frame (`#0d0f14` background, border, padding).
    pub const fn framed(mut self) -> Self {
        self.framed = true;
        self
    }

    /// Attaches an optional `PoE` 2 artwork banner above the tooltip lines.
    pub fn art(mut self, art: Option<GemTooltipArt>) -> Self {
        self.art = art;
        self
    }

    /// Appends an optional footer section below the tooltip lines (for example a stat diff block).
    pub fn footer(mut self, footer: Option<AnyElement>) -> Self {
        self.footer = footer;
        self
    }
}

/// Loads the gem tooltip of the skill `skill_id` of `game` at `level` on the background executor.
pub fn load_skill_tooltip(
    session: &Entity<SessionController>,
    game: Game,
    skill_id: String,
    level: u32,
    cx: &App,
) -> Task<GemTooltipState> {
    let task = session.read(cx).query(
        move |session| {
            let pick = GemPick {
                name: &skill_id,
                gem_id: None,
                skill_id: Some(&skill_id),
            };
            session.gem_tooltip(game, &pick, level, 0)
        },
        cx,
    );
    cx.background_executor().spawn(async move {
        match task.await {
            Ok(tooltip) => GemTooltipState::Ready(tooltip),
            Err(err) => GemTooltipState::Error(err.to_string()),
        }
    })
}

/// The gem tooltips of the skills that a passive node or an item grants, in one panel that shows
/// beside its tooltip. `None` without skills.
#[must_use]
pub fn granted_skills_panel(skills: &[(String, GemTooltipState)], theme: &Theme) -> Option<Div> {
    if skills.is_empty() {
        return None;
    }
    let panel = div()
        .max_w(px(420.))
        .px(px(7.7))
        .py(px(4.9))
        .bg(rgb(0x0014_1416))
        .border_1()
        .border_color(theme.colors.accent)
        .text_size(theme.text.small)
        .line_height(gpui::relative(1.25))
        .text_color(theme.colors.text)
        .flex()
        .flex_col()
        .gap(px(6.));
    Some(
        panel.children(skills.iter().enumerate().map(|(idx, (name, state))| {
            div()
                .id(("granted-skill", idx))
                .when(idx > 0, |el| {
                    el.pt(px(6.)).border_t_1().border_color(colors::border())
                })
                .child(GemTooltipCard::new(name.clone(), state.clone()))
        })),
    )
}

/// Loads and crops the `PoE` 2 gem background and icon sprites for `(name_spec, skill_id)` on a
/// background thread, returning `None` when no background art exists for the gem.
#[must_use]
pub fn load_gem_art(
    session: &BuildSession,
    game: Game,
    name_spec: &str,
    skill_id: Option<&str>,
) -> Option<GemTooltipArt> {
    let manifest = session.assets().game_asset_manifest(game).ok()??;
    let bg_rect = resolve_gem_background(&manifest, name_spec, skill_id)?;
    let background = crop_sprite(session, game, bg_rect)?;
    let icon = resolve_gem_icon(&manifest, name_spec, skill_id)
        .and_then(|rect| crop_sprite(session, game, rect));
    Some(GemTooltipArt { background, icon })
}

fn crop_sprite(session: &BuildSession, game: Game, rect: &SpriteRect) -> Option<Arc<RenderImage>> {
    if rect.w == 0 || rect.h == 0 {
        return None;
    }
    let sheet = session
        .assets()
        .decode_sprite_sheet(game, &rect.sheet)
        .ok()?;
    sprite_image(&sheet, rect)
}

/// The color of the text `color` in a line of the color `line_color`.
pub(crate) fn span_color(color: GemTextColor, line_color: Hsla, theme: &Theme) -> Hsla {
    match color {
        GemTextColor::Normal | GemTextColor::Gem => line_color,
        GemTextColor::Label => theme.colors.text_muted,
        GemTextColor::Magic => colors::tone_color(Some("magic"), theme.colors.text),
        GemTextColor::Enchanted => rgb(0xb8_da_f1).into(),
        GemTextColor::Warning => rgb(0xff_99_22).into(),
        GemTextColor::Unsupported => colors::stat_negative(),
        GemTextColor::Unique => colors::tone_color(Some("unique"), theme.colors.text),
        GemTextColor::Description => rgb(0xba_ad_85).into(),
        GemTextColor::Negative => rgb(0xdd_00_22).into(),
        GemTextColor::Tip => rgb(0x80_a0_80).into(),
    }
}

/// Builds the [`KeywordText`] and base line color for one non-separator [`GemTooltipLine`].
pub(crate) fn gem_line_keyword_text(
    line: &GemTooltipLine,
    index: usize,
    gem_color: &str,
    theme: &Theme,
) -> (KeywordText, Hsla) {
    let is_name = line.style == GemLineStyle::Title && index == 0;
    let is_effect_title = line.style == GemLineStyle::Title && index > 0;
    let line_color = if is_name {
        colors::gem_color(Some(gem_color), theme.colors.text)
    } else if is_effect_title {
        theme.colors.accent
    } else {
        theme.colors.text
    };
    let mut full_text = String::new();
    let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    let mut client_texts = Vec::new();
    for span in &line.spans {
        let start = full_text.len();
        full_text.push_str(&span.text);
        let end = full_text.len();
        let color = if is_name {
            line_color
        } else {
            span_color(span.color, line_color, theme)
        };
        if start < end {
            // A name is not a client line, but it can equal the text of a tag.
            if line.style != GemLineStyle::Title {
                client_texts.push(start..end);
            }
            highlights.push((
                start..end,
                HighlightStyle {
                    color: Some(color),
                    ..HighlightStyle::default()
                },
            ));
        }
    }
    (
        KeywordText::new(("gem-tooltip-line", index), full_text)
            .with_client_texts(client_texts)
            .with_highlights(highlights),
        line_color,
    )
}

/// Renders one formatted [`GemTooltipLine`] in upstream colors and typography.
#[must_use]
pub fn render_gem_tooltip_line(
    line: &GemTooltipLine,
    index: usize,
    gem_color: &str,
    theme: &Theme,
) -> AnyElement {
    if line.style == GemLineStyle::Separator {
        return div()
            .my(px(3.))
            .h(px(1.))
            .w_full()
            .bg(colors::border())
            .into_any_element();
    }
    let is_name = line.style == GemLineStyle::Title && index == 0;
    let is_effect_title = line.style == GemLineStyle::Title && index > 0;
    let (keyword_text, line_color) = gem_line_keyword_text(line, index, gem_color, theme);
    let text_line = div()
        .debug_selector(move || format!("gem-tooltip-line-{index}"))
        .w_full()
        .min_w_0()
        .when(is_name, |el| {
            el.font_weight(FontWeight::SEMIBOLD)
                .text_size(px(14.5))
                .text_color(line_color)
        })
        .when(is_effect_title, |el| {
            el.mt(px(2.))
                .mb(px(1.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(theme.text.small)
                .text_color(line_color)
        })
        .when(!is_name && !is_effect_title, |el| {
            el.text_size(theme.text.small).text_color(line_color)
        })
        .when(line.style == GemLineStyle::Italic, Styled::italic)
        .child(keyword_text);
    if line.reminders.is_empty() {
        return text_line.into_any_element();
    }
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.5))
        .child(text_line)
        .children(
            line.reminders
                .iter()
                .enumerate()
                .map(|(reminder_idx, reminder)| {
                    render_reminder(reminder, index, reminder_idx, theme)
                }),
        )
        .into_any_element()
}

/// Renders one reminder text below its stat line in muted `#A0A080` italic style, preserving `\n`
/// as explicit line breaks.
fn render_reminder(reminder: &str, line_idx: usize, reminder_idx: usize, theme: &Theme) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .text_size(theme.text.small)
        .text_color(rgb(REMINDER_COLOR))
        .italic()
        .children(reminder.split('\n').enumerate().map(|(part_idx, part)| {
            div().w_full().min_w_0().child(KeywordText::new(
                SharedString::from(format!("gem-reminder-{line_idx}-{reminder_idx}-{part_idx}")),
                part.to_owned(),
            ))
        }))
}

/// Renders the gem quality hover tooltip (`+20% Quality` lines above optional stat diff section).
/// Returns `None` when both `quality_lines` and `deltas` are empty.
#[must_use]
pub fn render_gem_quality_tooltip(
    tooltip: Option<&GemTooltip>,
    deltas: &[PreviewStatDelta],
    cx: &App,
) -> Option<Div> {
    let theme = Theme::get(cx);
    let quality_lines = tooltip.map_or(&[][..], |t| t.quality_lines.as_slice());
    let gem_color = tooltip.map_or("none", |t| t.color.as_str());
    let diff = render_stat_diff_section("Setting to 20 quality will give you", deltas, theme);
    if quality_lines.is_empty() && diff.is_none() {
        return None;
    }
    let mut card = div()
        .min_w(px(210.))
        .max_w(px(320.))
        .px(px(9.))
        .py(px(6.))
        .bg(rgb(0x0d_0f_14))
        .border_1()
        .border_color(colors::border())
        .flex()
        .flex_col()
        .gap(px(1.5))
        .text_size(theme.text.small)
        .line_height(gpui::relative(1.3));
    if !quality_lines.is_empty() {
        card = card.children(
            quality_lines
                .iter()
                .enumerate()
                .map(|(ix, line)| render_gem_tooltip_line(line, ix + 1, gem_color, theme)),
        );
    }
    if let Some(diff_el) = diff {
        card = card.child(diff_el);
    }
    Some(card)
}

fn render_art_banner(art: GemTooltipArt) -> Div {
    div()
        .relative()
        .w(px(ART_BG_WIDTH_PX))
        .h(px(ART_BG_HEIGHT_PX))
        .overflow_hidden()
        .child(
            img(art.background)
                .w(px(ART_BG_WIDTH_PX))
                .h(px(ART_BG_HEIGHT_PX))
                .object_fit(ObjectFit::Cover),
        )
        .when_some(art.icon, |banner, icon| {
            banner.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .px(px(7.))
                    .py(px(4.))
                    .bg(rgba(0x08_0a_0e_c0))
                    .flex()
                    .items_center()
                    .child(
                        img(icon)
                            .w(px(ART_ICON_SIZE_PX))
                            .h(px(ART_ICON_SIZE_PX))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
        })
}

impl RenderOnce for GemTooltipCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .font_family(theme.text.game_family.clone())
            .text_size(theme.text.small)
            .line_height(gpui::relative(1.35))
            .when(self.framed, |el| {
                el.min_w(px(228.)).max_w(px(340.)).px(px(11.)).py(px(8.))
            });
        match self.state {
            GemTooltipState::Ready(tooltip) => {
                body =
                    body.children(tooltip.lines.iter().enumerate().map(|(ix, line)| {
                        render_gem_tooltip_line(line, ix, &tooltip.color, theme)
                    }));
            }
            GemTooltipState::Loading => {
                body = append_status_message(body, self.name_spec, "Loading gem details…", theme);
            }
            GemTooltipState::Error(message) => {
                body = append_status_message(body, self.name_spec, message, theme);
            }
        }
        if let Some(footer) = self.footer {
            body = body.child(footer);
        }

        if !self.framed && self.art.is_none() {
            return body;
        }

        div()
            .flex()
            .flex_col()
            .bg(rgb(0x0d_0f_14))
            .border_1()
            .border_color(colors::border())
            .overflow_hidden()
            .when_some(self.art, |card, art| card.child(render_art_banner(art)))
            .child(body)
    }
}

fn append_status_message(
    body: Div,
    name_spec: String,
    detail: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    body.child(
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text)
            .child(name_spec),
    )
    .child(
        div()
            .text_color(theme.colors.text_muted)
            .child(detail.into()),
    )
}

#[cfg(test)]
mod tests {
    use pob_build::{GemLineStyle, GemTextColor, GemTextSpan, GemTooltipLine};
    use rubigo::Theme;

    use super::{REMINDER_COLOR, render_gem_tooltip_line, render_reminder};

    #[test]
    fn renders_gem_tooltip_line_with_single_and_multiline_reminders() {
        let theme = Theme::splits();
        assert_eq!(REMINDER_COLOR, 0xa0_a0_80);
        let plain = GemTooltipLine {
            style: GemLineStyle::Body,
            spans: vec![GemTextSpan {
                color: GemTextColor::Magic,
                text: "40% chance to Impale".to_owned(),
            }],
            reminders: Vec::new(),
        };
        let _ = render_gem_tooltip_line(&plain, 1, "dex", &theme);

        let with_reminders = GemTooltipLine {
            reminders: vec![
                "(Single line reminder)".to_owned(),
                "(First line\nSecond line)".to_owned(),
            ],
            ..plain
        };
        let _ = render_gem_tooltip_line(&with_reminders, 1, "dex", &theme);
        let _ = render_reminder("(First line\nSecond line)", 1, 0, &theme);
    }
}
