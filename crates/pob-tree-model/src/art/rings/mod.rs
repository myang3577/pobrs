//! The art of the jewel radius rings, as upstream `PassiveTreeView.lua` `drawJewelRadius` picks
//! it: the two rings of a conqueror, the shaded rings, or the colored rings of the radius
//! preview.

mod conqueror;
#[cfg(test)]
mod tests;

use pob_core::Game;

use self::conqueror::conqueror_type;
use super::{ImageId, PixelRect, Tint, TreeArt};
use crate::color::Rgba;
use crate::draw::{DrawItem, SpriteDraw};
use crate::geometry::{Point, Rect, Size};

/// Upstream turns the first ring art at `-RING_TURN` and the second at `RING_TURN` speed.
const RING_TURN: f64 = 0.7;
/// Upstream `DrawImageRotated`: the angle is the speed times `GetTime() * 0.00003` radians.
const RING_SPEED: f64 = 0.000_03;
/// Upstream draws the inner ring a little outside the inner radius.
const INNER_RING_GROWTH: f64 = 1.06;
/// Upstream draws the art of a socketed jewel with the tint `{ 1, 1, 1, 0.7 }`.
const SOCKETED_RING_ALPHA: f32 = 0.7;

/// The `PoE` 1 ring art of each timeless jewel, by the start of its title.
const POE1_RING_NAMES: [(&str, &str); 6] = [
    ("Brutal Restraint", "Maraketh"),
    ("Elegant Hubris", "EternalEmpire"),
    ("Glorious Vanity", "Vaal"),
    ("Lethal Pride", "Karui"),
    ("Militant Faith", "Templar"),
    ("Heroic Tragedy", "Kalguuran"),
];

/// The path of the `legion` sprites of the `PoE` 2 rings.
const POE2_RING_PATH: &str = "art/textures/interface/2d/2dart/uiimages/ingame/";

/// An image, or a part of a sheet, that a ring draws.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RingImage {
    image: ImageId,
    source: PixelRect,
}

/// A ring image that the art has.
#[derive(Debug, Clone, Copy, PartialEq)]
enum KnownRing {
    /// The image has loaded.
    Ready(RingImage),
    /// The image still loads.
    Loading,
}

impl KnownRing {
    fn of(image: Option<RingImage>) -> Self {
        image.map_or(Self::Loading, Self::Ready)
    }
}

/// The art around a socketed jewel.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SocketRingArt {
    /// The two rings of a conqueror.
    Conqueror(RingImage, RingImage),
    /// No art: a `PoE` 1 Abyss conqueror, or conqueror rings that still load.
    Nothing,
    /// The shaded rings.
    Shaded,
}

/// The angle of ring art that turns at `speed`, at the time `clock` in milliseconds.
fn ring_angle(speed: f64, clock: f64) -> f64 {
    speed * clock * RING_SPEED
}

/// The title of the jewel in `text`: its first line.
fn title_of(text: &str) -> &str {
    text.trim_start().lines().next().unwrap_or_default().trim()
}

/// The conqueror rings. `None` without them in the art. While they load, no art, so that the
/// shaded rings never show in their place.
fn conqueror_art(first: Option<KnownRing>, second: Option<KnownRing>) -> Option<SocketRingArt> {
    Some(match (first?, second?) {
        (KnownRing::Ready(first), KnownRing::Ready(second)) => {
            SocketRingArt::Conqueror(first, second)
        }
        _ => SocketRingArt::Nothing,
    })
}

/// `ring` drawn as a disc of `radius` around `center`, turned by `angle`.
fn turned(ring: RingImage, center: Point, radius: f64, angle: f64) -> SpriteDraw {
    let side = radius * 2.0;
    SpriteDraw {
        rotation: angle,
        alpha: SOCKETED_RING_ALPHA,
        ..SpriteDraw::new(
            ring.image,
            ring.source,
            Rect::centered(center, Size::new(side, side)),
        )
    }
}

impl TreeArt {
    /// The whole standalone image `name`, once it has loaded.
    fn whole_image(&self, name: &str) -> Option<RingImage> {
        let (image, size) = self.ready_image(name)?;
        let source = PixelRect {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        };
        Some(RingImage { image, source })
    }

    /// The standalone ring image `name`. `None` when the art has no such image.
    fn ui_ring(&self, name: &str) -> Option<KnownRing> {
        self.named_image(name)?;
        Some(KnownRing::of(self.whole_image(name)))
    }

    /// The `legion` ring sprite `key`. `None` when the art has no such sprite.
    fn legion_ring(&self, key: &str) -> Option<KnownRing> {
        let sprite = self.sprite("legion", key)?;
        let loaded = self.loaded_size(sprite.image).is_some();
        Some(KnownRing::of(loaded.then_some(RingImage {
            image: sprite.image,
            source: sprite.rect,
        })))
    }

    fn poe1_ring_art(&self, text: &str) -> Option<SocketRingArt> {
        // Upstream draws no radius art for a jewel of an Abyss conqueror.
        if conqueror_type(Game::Poe1, text).is_some_and(|kind| kind.starts_with("abyss_")) {
            return Some(SocketRingArt::Nothing);
        }
        let title = title_of(text);
        let (_, name) = POE1_RING_NAMES
            .iter()
            .find(|(start, _)| title.starts_with(start))?;
        let ring = |index: u8| self.ui_ring(&format!("PassiveSkillScreen{name}JewelCircle{index}"));
        conqueror_art(ring(1), ring(2))
    }

    /// Upstream reads the conqueror type, and only the trees before 1.0 have the ring sprites.
    fn poe2_ring_art(&self, text: &str) -> Option<SocketRingArt> {
        let kind = conqueror_type(Game::Poe2, text)?;
        if kind == "abyss" {
            // Abyss has one ring, which draws twice.
            let ring = self.legion_ring(&format!(
                "{POE2_RING_PATH}abyss/abysspassiveskillscreenjewelcircle1.dds"
            ));
            return conqueror_art(ring, ring);
        }
        let name = if kind == "kalguur" { "kalguuran" } else { kind };
        let ring = |index: u8| {
            self.legion_ring(&format!(
                "{POE2_RING_PATH}passiveskillscreen{name}jewelcircle{index}.dds"
            ))
        };
        conqueror_art(ring(1), ring(2))
    }

    /// The art around the socketed jewel of item text `text`. A jewel without conqueror art, or
    /// whose art the tree version does not have (`PoE` 2 1.0), gets the shaded rings.
    fn socket_ring_art(&self, text: Option<&str>) -> SocketRingArt {
        let art = text.and_then(|text| match self.game() {
            Game::Poe1 => self.poe1_ring_art(text),
            Game::Poe2 => self.poe2_ring_art(text),
        });
        art.unwrap_or(SocketRingArt::Shaded)
    }

    /// Whether the jewel of item text `text` draws ring art that turns: conqueror rings, or
    /// the shaded rings once they have loaded.
    pub(crate) fn has_turning_ring(&self, text: Option<&str>) -> bool {
        match self.socket_ring_art(text) {
            SocketRingArt::Conqueror(..) => true,
            SocketRingArt::Nothing => false,
            SocketRingArt::Shaded => self.ready_image("ShadedOuterRing").is_some(),
        }
    }

    /// Pushes a shaded ring of `radius` pixels and its flipped copy, which turns the other way.
    fn push_shaded_ring(
        &self,
        out: &mut Vec<DrawItem>,
        name: &str,
        center: Point,
        (radius, clock): (f64, f64),
    ) -> bool {
        let Some(ring) = self.whole_image(&format!("Shaded{name}Ring")) else {
            return false;
        };
        out.push(DrawItem::Sprite(turned(
            ring,
            center,
            radius,
            ring_angle(-RING_TURN, clock),
        )));
        if let Some(flipped) = self.whole_image(&format!("Shaded{name}RingFlipped")) {
            let angle = ring_angle(RING_TURN, clock);
            out.push(DrawItem::Sprite(turned(flipped, center, radius, angle)));
        }
        true
    }

    /// Pushes the shaded outer ring and, for a ring with a hole, the shaded inner ring. Art
    /// without the shaded images draws the `PoE` 1 `JewelCircle1` sprite.
    fn push_shaded_rings(
        &self,
        out: &mut Vec<DrawItem>,
        center: Point,
        (inner, outer): (f64, f64),
        clock: f64,
    ) -> bool {
        if !self.push_shaded_ring(out, "Outer", center, (outer, clock)) {
            let Some(circle) = self.ready_sprite("jewelRadius", "JewelCircle1") else {
                return false;
            };
            let ring = RingImage {
                image: circle.image,
                source: circle.rect,
            };
            out.push(DrawItem::Sprite(turned(ring, center, outer, 0.0)));
            return true;
        }
        let inner = inner * INNER_RING_GROWTH;
        if inner > 0.0 {
            self.push_shaded_ring(out, "Inner", center, (inner, clock));
        }
        true
    }

    /// Pushes the art around the socketed jewel of item text `text`, with the `inner` and
    /// `outer` radii in pixels around `center`, turned to the time `clock`. False when no art
    /// is ready, so the caller draws a plain ring.
    pub(crate) fn push_socket_ring_art(
        &self,
        out: &mut Vec<DrawItem>,
        text: Option<&str>,
        center: Point,
        (inner, outer): (f64, f64),
        clock: f64,
    ) -> bool {
        match self.socket_ring_art(text) {
            SocketRingArt::Nothing => true,
            SocketRingArt::Conqueror(first, second) => {
                let angle = ring_angle(RING_TURN, clock);
                out.push(DrawItem::Sprite(turned(first, center, outer, -angle)));
                out.push(DrawItem::Sprite(turned(second, center, outer, angle)));
                true
            }
            SocketRingArt::Shaded => self.push_shaded_rings(out, center, (inner, outer), clock),
        }
    }

    /// Pushes a ring of the radius preview of a hovered socket as upstream draws it:
    /// `Assets/ring.png` in the color of the radius, `radius` pixels around `center`. False when
    /// the image or the color is missing.
    pub(crate) fn push_preview_ring_art(
        &self,
        out: &mut Vec<DrawItem>,
        center: Point,
        radius: f64,
        color: Option<Rgba>,
    ) -> bool {
        let (Some(ring), Some(color)) = (self.whole_image("ring"), color) else {
            return false;
        };
        let side = radius * 2.0;
        let dest = Rect::centered(center, Size::new(side, side));
        out.push(DrawItem::Sprite(SpriteDraw {
            tint: Some(Tint::Color(color)),
            ..SpriteDraw::new(ring.image, ring.source, dest)
        }));
        true
    }
}
