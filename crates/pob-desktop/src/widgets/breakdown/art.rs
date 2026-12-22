//! Pictures of breakdowns: the area of a radius on the game screen, the passive tree around a
//! node, and the tooltips of breakdown table cells (`CalcBreakdownControl.lua:621-653`).

use gpui::{
    Anchor, App, Bounds, Div, FontWeight, Hsla, PathBuilder, Pixels, SharedString, Window,
    anchored, canvas, deferred, div, img, point, prelude::*, px, quad, rgb, rgba, size,
    transparent_black,
};
use pob_build::BreakdownCellTooltip;
use pob_core::Game;
use pob_session::BuildSession;
use pob_session::views::calcs_tab::{
    NODE_PREVIEW_RING_RADIUS, NODE_PREVIEW_SIZE, NodePreview, RADIUS_PICTURE_HEIGHT,
    RADIUS_PICTURE_WIDTH, circle_outline,
};
use rubigo::{Theme, layers};

use crate::assets::asset_path;
use crate::widgets::keywords::KeywordText;

const TOOLTIP_GAP: f32 = 5.0;
const TOOLTIP_EDGE_MARGIN: f32 = 4.0;

/// Asset paths of the images of the area picture (`range_guide` and `game_ui_small`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BreakdownArt {
    range_guide: Option<SharedString>,
    game_ui: Option<SharedString>,
}

impl BreakdownArt {
    /// The images of `game` in its asset manifest. Missing images leave the picture without them.
    #[must_use]
    pub fn of_game(session: &BuildSession, game: Game) -> Self {
        let manifest = session.assets().game_asset_manifest(game).ok().flatten();
        let icon = |key: &str| {
            manifest
                .as_ref()
                .and_then(|manifest| manifest.ui_icons.get(key))
                .map(|path| SharedString::from(asset_path(game, path)))
        };
        Self {
            range_guide: icon("range_guide"),
            game_ui: icon("game_ui_small"),
        }
    }
}

fn picture_size(width: f64, height: f64) -> gpui::Size<Pixels> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Picture sizes are a few hundred pixels."
    )]
    size(px(width as f32), px(height as f32))
}

fn picture_point(origin: gpui::Point<Pixels>, (x, y): (f64, f64)) -> gpui::Point<Pixels> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Picture coordinates are a few hundred pixels."
    )]
    point(origin.x + px(x as f32), origin.y + px(y as f32))
}

/// Upstream's picture of an area of `radius` tenths of a meter on the game screen
/// (`CalcBreakdownControl:DrawRadiusVisual`).
#[must_use]
pub fn render_radius(radius: f64, art: &BreakdownArt) -> Div {
    let picture = picture_size(RADIUS_PICTURE_WIDTH, RADIUS_PICTURE_HEIGHT);
    let image = |path: &Option<SharedString>| {
        path.clone().map(|path| {
            img(path)
                .absolute()
                .top_0()
                .left_0()
                .w(picture.width)
                .h(picture.height)
        })
    };
    let outline = circle_outline(radius);
    div()
        .relative()
        .flex_none()
        .w(picture.width)
        .h(picture.height)
        .children(image(&art.range_guide))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let mut path = PathBuilder::fill();
                    for (index, &corner) in outline.iter().enumerate() {
                        let at = picture_point(bounds.origin, corner);
                        if index == 0 {
                            path.move_to(at);
                        } else {
                            path.line_to(at);
                        }
                    }
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, rgba(0x80_ff_80_54));
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .w(picture.width)
            .h(picture.height),
        )
        .children(image(&art.game_ui))
}

fn paint_preview(preview: &NodePreview, bounds: Bounds<Pixels>, window: &mut Window) {
    let origin = bounds.origin;
    window.paint_quad(gpui::fill(bounds, rgb(0x0b_0d_12)));
    for edge in &preview.edges {
        let (width, color): (f32, Hsla) = if edge.allocated {
            (2.0, rgb(0xd4_af_37).into())
        } else {
            (1.0, rgb(0x44_50_66).into())
        };
        let mut path = PathBuilder::stroke(px(width));
        path.move_to(picture_point(origin, edge.from));
        path.line_to(picture_point(origin, edge.to));
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
    for node in &preview.nodes {
        let color: Hsla = if node.allocated {
            rgb(0xd4_af_37).into()
        } else {
            rgb(0x6c_7a_96).into()
        };
        let (x, y) = node.center;
        let corner = picture_point(origin, (x - node.radius, y - node.radius));
        let side = picture_size(node.radius * 2.0, node.radius * 2.0);
        window.paint_quad(quad(
            Bounds::new(corner, side),
            side.width / 2.0,
            color,
            px(0.),
            transparent_black(),
            gpui::BorderStyle::default(),
        ));
    }
    let half = NODE_PREVIEW_SIZE / 2.0;
    let ring = NODE_PREVIEW_RING_RADIUS;
    let side = picture_size(ring * 2.0, ring * 2.0);
    window.paint_quad(quad(
        Bounds::new(picture_point(origin, (half - ring, half - ring)), side),
        side.width / 2.0,
        transparent_black(),
        px(2.5),
        rgb(0xff_20_20),
        gpui::BorderStyle::default(),
    ));
}

/// The 300 by 300 passive tree preview centered on a node, with a red ring around it.
#[must_use]
pub fn render_node_preview(preview: &NodePreview, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let painted = preview.clone();
    let side = picture_size(NODE_PREVIEW_SIZE, NODE_PREVIEW_SIZE);
    div()
        .w(side.width + px(4.))
        .bg(theme.colors.surface)
        .border_2()
        .border_color(theme.colors.text)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| paint_preview(&painted, bounds, window),
            )
            .w(side.width)
            .h(side.height),
        )
        .child(
            div()
                .px(px(4.))
                .py(px(2.))
                .text_size(px(12.48))
                .flex()
                .justify_center()
                .child(preview.name.clone()),
        )
}

fn render_lines_tooltip(lines: &[String], cx: &App) -> Div {
    let theme = Theme::get(cx);
    let mut lines = lines.iter();
    div()
        .bg(theme.colors.surface)
        .border_1()
        .border_color(theme.colors.border_strong)
        .px(px(6.))
        .py(px(4.))
        .text_size(px(12.8))
        .whitespace_nowrap()
        .children(lines.next().map(|title| {
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .mb(px(2.))
                .child(title.clone())
        }))
        .children(lines.enumerate().map(|(index, line)| {
            div().child(KeywordText::new(
                ("breakdown-cell-tip-line", index),
                line.clone(),
            ))
        }))
}

/// The text or passive node tooltip of a breakdown table cell, anchored beside the cell. When
/// `locked`, it occludes elements behind it so the pointer can enter it.
#[must_use]
pub fn render_cell_tooltip(
    tooltip: &BreakdownCellTooltip,
    cell: Bounds<Pixels>,
    preview: Option<&NodePreview>,
    locked: bool,
    cx: &App,
) -> Option<impl IntoElement> {
    let body = match tooltip {
        BreakdownCellTooltip::Lines { lines } => render_lines_tooltip(lines, cx),
        BreakdownCellTooltip::PassiveNode { .. } => render_node_preview(preview?, cx),
        BreakdownCellTooltip::Item { .. } => return None,
    };
    Some(
        deferred(
            anchored()
                .attach(cell, Anchor::TopRight)
                .anchor(Anchor::TopLeft)
                .offset(point(px(TOOLTIP_GAP), px(0.)))
                .snap_to_window_with_margin(px(TOOLTIP_EDGE_MARGIN))
                .child(body.when(locked, InteractiveElement::occlude)),
        )
        .with_priority(layers::TOOLTIP),
    )
}
