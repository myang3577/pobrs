//! The class and ascendancy art: the `PoE` 1 class illustration and ascendancy art, and the
//! `PoE` 2 class art, tree wheel, and ascendancy art.

use std::f64::consts::FRAC_PI_2;

use rustc_hash::FxHashSet;

use super::art_at;
use crate::art::TreeArt;
use crate::draw::frame::Frame;
use crate::draw::items::{DrawItem, SpriteDraw};
use crate::geometry::{Point, Size, is_box_offscreen};
use crate::layout::{ClassBackground, GraphNode, NodeStyle};

/// The opacity of the art of an ascendancy that the build does not have.
const INACTIVE_ALPHA: f32 = 0.5;
/// Upstream draws the `PoE` 2 tree wheel 2000 tree units around the class art.
const POE2_TREE_WHEEL_RADIUS: f64 = 2000.0;
/// Ascendancy names that mean no ascendancy.
const UNASCENDED_NAMES: [&str; 3] = ["", "none", "unascended"];

/// The ascendancy that the build selects, unless it selects none.
fn explicit_ascendancy<'a>(frame: &Frame<'a>) -> Option<&'a str> {
    let name = frame.build.ascendancy_name.as_deref()?.trim();
    let unascended = UNASCENDED_NAMES
        .iter()
        .any(|none| name.eq_ignore_ascii_case(none));
    (!unascended).then_some(name)
}

/// The ascendancies with an allocated node, and the ascendancy that the build selects.
fn active_of<'a>(frame: &Frame<'a>) -> FxHashSet<&'a str> {
    let mut active = frame.active_ascendancies();
    active.extend(explicit_ascendancy(frame));
    active
}

fn alpha(active: bool) -> f32 {
    if active { 1.0 } else { INACTIVE_ALPHA }
}

/// The allocated class start node.
fn class_start<'a>(frame: &Frame<'a>) -> Option<&'a GraphNode> {
    let graph = frame.graph;
    frame
        .build
        .allocated
        .iter()
        .filter_map(|&id| graph.node(id))
        .find(|node| node.is_class_start())
}

/// The class illustration and the `Classes<Name>` art of each `PoE` 1 ascendancy.
pub(super) fn push_poe1_class_art(out: &mut Vec<DrawItem>, frame: &Frame<'_>, art: &TreeArt) {
    let illustration = class_start(frame).and_then(|start| art.class_illustration(&start.name));
    if let Some((sprite, at)) = illustration {
        let size = sprite.tree_size(art.game(), None);
        out.extend(art_at(frame, &sprite, at, size).map(DrawItem::Sprite));
    }
    let active = active_of(frame);
    for node in frame.graph.nodes() {
        let Some(name) = node.ascendancy_name.as_deref() else {
            continue;
        };
        if node.kind != NodeStyle::Start {
            continue;
        }
        let Some(sprite) = art
            .poe1_ascendancy_art(name)
            .filter(|sprite| art.loaded_size(sprite.image).is_some())
        else {
            continue;
        };
        let size = sprite.tree_size(art.game(), None);
        if let Some(draw) = art_at(frame, sprite, node.position, size) {
            let alpha = alpha(active.contains(name));
            out.push(DrawItem::Sprite(SpriteDraw { alpha, ..draw }));
        }
    }
}

/// The ascendancy background of the build: the selected ascendancy, else an active one.
fn find_ascendancy_background<'a>(
    backgrounds: &'a [ClassBackground],
    frame: &Frame<'_>,
    active: &FxHashSet<&str>,
) -> Option<&'a ClassBackground> {
    let ascendancy_of = |bg: &'a ClassBackground| bg.ascendancy_name.as_deref();
    let by_build = explicit_ascendancy(frame).and_then(|selected| {
        backgrounds
            .iter()
            .find(|bg| ascendancy_of(bg).is_some_and(|name| name.eq_ignore_ascii_case(selected)))
    });
    by_build.or_else(|| {
        backgrounds
            .iter()
            .find(|bg| ascendancy_of(bg).is_some_and(|name| active.contains(name)))
    })
}

/// The class of the build: the selected class, else the class of the ascendancy background,
/// else the class of the allocated class start.
fn poe2_active_class<'a>(
    backgrounds: &'a [ClassBackground],
    frame: &Frame<'_>,
    ascendancy: Option<&'a ClassBackground>,
) -> Option<&'a str> {
    let class_of = |name: &str| {
        backgrounds
            .iter()
            .find(|bg| bg.class_name.eq_ignore_ascii_case(name))
            .map(|bg| bg.class_name.as_str())
    };
    let selected = frame.build.class_name.as_deref().map(str::trim);
    if let Some(class) = selected.filter(|name| !name.is_empty()).and_then(class_of) {
        return Some(class);
    }
    if let Some(ascendancy) = ascendancy {
        return Some(&ascendancy.class_name);
    }
    class_of(&class_start(frame)?.name)
}

/// The class start of `class_name`: the allocated one, else the one of that name.
fn poe2_class_start<'a>(frame: &Frame<'a>, class_name: &str) -> Option<&'a GraphNode> {
    if let Some(start) = class_start(frame) {
        return Some(start);
    }
    let target = class_name.trim();
    if target.is_empty() {
        return None;
    }
    frame
        .graph
        .nodes()
        .iter()
        .find(|node| node.is_class_start() && node.name.eq_ignore_ascii_case(target))
}

/// The tree wheel around `center`: `BGTreeActive` turned toward the class start, then `BGTree`.
fn push_tree_wheel(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    (center, class_name): (Point, Option<&str>),
) {
    let diameter = POE2_TREE_WHEEL_RADIUS * 2.0;
    let wheel = Size::new(diameter, diameter);
    let active = art.ready_sprite("groupBackground", "BGTreeActive");
    let start = class_name.and_then(|name| poe2_class_start(frame, name));
    if let (Some(sprite), Some(start)) = (active, start) {
        let to = start.position;
        let rotation = (to.y - center.y).atan2(to.x - center.x) + FRAC_PI_2;
        let view_center = frame.project(center);
        let size = wheel.scaled(frame.camera.scale);
        let bound = size.width.hypot(size.height);
        if !is_box_offscreen(view_center, Size::new(bound, bound), frame.size) {
            let draw = SpriteDraw::centered(sprite, view_center, size);
            out.push(DrawItem::Sprite(SpriteDraw { rotation, ..draw }));
        }
    }
    if let Some(sprite) = art.ready_sprite("groupBackground", "BGTree") {
        out.extend(art_at(frame, sprite, center, wheel).map(DrawItem::Sprite));
    }
}

/// The class art or the ascendancy art of the build in the middle, and the tree wheel.
fn push_poe2_class(
    out: &mut Vec<DrawItem>,
    frame: &Frame<'_>,
    art: &TreeArt,
    active: &FxHashSet<&str>,
) {
    let backgrounds = frame.graph.class_backgrounds();
    let ascendancy = find_ascendancy_background(backgrounds, frame, active);
    let class_name = poe2_active_class(backgrounds, frame, ascendancy);
    let mut bases = backgrounds.iter().filter(|bg| bg.ascendancy_name.is_none());
    let base = bases
        .clone()
        .find(|bg| Some(bg.class_name.as_str()) == class_name);
    let center_art = ascendancy
        .or(base)
        .and_then(|bg| art.ready_sprite("ascendancyBackground", &bg.image));
    let anchor = base.or_else(|| bases.next());
    if let (Some(anchor), Some(sprite)) = (anchor, center_art) {
        let size = anchor.size.scaled(2.0);
        out.extend(art_at(frame, sprite, anchor.center, size).map(DrawItem::Sprite));
    }
    if let Some(anchor) = anchor {
        push_tree_wheel(out, frame, art, (anchor.center, class_name));
    }
}

/// One ascendancy background of each place: the active one, else the first.
fn shown_ascendancies<'a>(
    backgrounds: &'a [ClassBackground],
    active: &FxHashSet<&str>,
) -> Vec<&'a ClassBackground> {
    let mut by_place: Vec<&ClassBackground> = Vec::new();
    for bg in backgrounds {
        let Some(name) = bg.ascendancy_name.as_deref() else {
            continue;
        };
        match by_place.iter_mut().find(|shown| shown.center == bg.center) {
            Some(shown) if active.contains(name) => *shown = bg,
            Some(_) => {}
            None => by_place.push(bg),
        }
    }
    by_place
}

/// The class art, the tree wheel, and the ascendancy art of `PoE` 2. Upstream draws the tree
/// data size of the art twice as large.
pub(super) fn push_poe2_class_art(out: &mut Vec<DrawItem>, frame: &Frame<'_>, art: &TreeArt) {
    let active = active_of(frame);
    push_poe2_class(out, frame, art, &active);
    for bg in shown_ascendancies(frame.graph.class_backgrounds(), &active) {
        let Some(sprite) = art.ready_sprite("ascendancyBackground", &bg.image) else {
            continue;
        };
        if let Some(draw) = art_at(frame, sprite, bg.center, bg.size.scaled(2.0)) {
            let name = bg.ascendancy_name.as_deref().unwrap_or_default();
            let alpha = alpha(active.contains(name));
            out.push(DrawItem::Sprite(SpriteDraw { alpha, ..draw }));
        }
    }
}
