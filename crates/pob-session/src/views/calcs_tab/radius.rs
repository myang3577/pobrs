//! Upstream's picture of an area on the game screen (`CalcBreakdownControl:DrawRadiusVisual`).

use std::f64::consts::PI;

/// Width of the picture: a 1920 by 1080 screen at a quarter of its size.
pub const RADIUS_PICTURE_WIDTH: f64 = 480.0;
/// Height of the picture.
pub const RADIUS_PICTURE_HEIGHT: f64 = 270.0;
/// Radii are in tenths of a meter.
pub const UNITS_PER_METER: f64 = 10.0;

/// The point on the picture of a point on the ground, in the game's camera
/// (`main:WorldToScreen`).
#[must_use]
pub fn world_to_screen(x: f64, y: f64) -> (f64, f64) {
    let cos_45 = (PI / 4.0).cos();
    let (sin_35, cos_35) = (PI * 0.195).sin_cos();
    let cx = (x - y) * cos_45;
    let cy = ((y + x) * cos_45).mul_add(-cos_35, -5.33);
    let cz = ((y + x) * cos_45).mul_add(sin_35, 122.0);
    (
        round_half_up((cx / cz) * 1.27 * RADIUS_PICTURE_HEIGHT + RADIUS_PICTURE_WIDTH * 0.5),
        round_half_up((cy / cz) * 1.27 * RADIUS_PICTURE_HEIGHT + RADIUS_PICTURE_HEIGHT * 0.5),
    )
}

/// Rounds a half up, as upstream's `m_floor(x + 0.5)`.
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// The outline on the picture of a circle of `radius` around the character, one point for each
/// degree (`main:RenderCircle`).
#[must_use]
pub fn circle_outline(radius: f64) -> Vec<(f64, f64)> {
    (0..360_u16)
        .map(|degrees| {
            let angle = f64::from(degrees) / 180.0 * PI;
            world_to_screen(angle.sin() * radius, angle.cos() * radius)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{circle_outline, world_to_screen};

    #[test]
    fn projects_the_ground_like_upstreams_camera() {
        // Values of upstream's `main:WorldToScreen(x, y, 0, 480, 270)`.
        assert_eq!(world_to_screen(0.0, 0.0), (240.0, 120.0));
        assert_eq!(world_to_screen(0.0, 30.0), (186.0, 77.0));
        assert_eq!(circle_outline(30.0).len(), 360);
    }
}
