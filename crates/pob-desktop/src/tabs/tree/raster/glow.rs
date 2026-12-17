//! The glow of a stroke: a blurred copy of it under the stroke, as a canvas shadow without
//! offset.

use super::path::side;
use tiny_skia::{Paint, Path, Pixmap, PixmapMut, PixmapPaint, Stroke, Transform};

/// Box blurs of this many passes approximate a Gaussian blur.
const PASSES: usize = 3;
const PASSES_F32: f32 = 3.0;

/// Draws the shadow of `path` stroked with `stroke` onto `target`: the stroke in `paint`,
/// blurred by a Gaussian of `sigma` device pixels. Canvas shadows do not scale with the
/// transform, so `sigma` is in device pixels.
pub(super) fn draw_shadow(
    target: &mut PixmapMut<'_>,
    (path, stroke, paint): (&Path, &Stroke, &Paint<'_>),
    transform: Transform,
    sigma: f32,
) {
    let Some(device) = path.clone().transform(transform) else {
        return;
    };
    let bounds = device.bounds();
    let reach = transform.get_scale().0.max(transform.get_scale().1) * stroke.width / 2.0;
    let margin = (sigma * 3.0 + reach).ceil() + 1.0;
    // The layer reaches past the target by the blur, so that the blur at the edge of a tile
    // reads the stroke beyond it, as the blur of one large target would.
    let blur_reach = (sigma * 3.0).ceil() + 1.0;
    let left = (bounds.left() - margin).floor().max(-blur_reach);
    let top = (bounds.top() - margin).floor().max(-blur_reach);
    let right = (bounds.right() + margin)
        .ceil()
        .min(side(target.width()) + blur_reach);
    let bottom = (bounds.bottom() + margin)
        .ceil()
        .min(side(target.height()) + blur_reach);
    if right <= left || bottom <= top {
        return;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the box is a few pixels larger than the target pixmap at most"
    )]
    let (x, y, width, height) = (
        left as i32,
        top as i32,
        (right - left) as u32,
        (bottom - top) as u32,
    );
    let Some(mut layer) = Pixmap::new(width, height) else {
        return;
    };
    let shifted = transform.post_translate(-left, -top);
    layer.stroke_path(path, paint, stroke, shifted, None);
    blur(&mut layer, sigma);
    target.draw_pixmap(
        x,
        y,
        layer.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// Blurs `pixmap` in place with box blurs whose widths approximate a Gaussian of `sigma`.
fn blur(pixmap: &mut Pixmap, sigma: f32) {
    if sigma < 0.5 {
        return;
    }
    let (width, height) = (pixmap.width() as usize, pixmap.height() as usize);
    let radius = box_radius(sigma);
    let mut scratch = vec![0_u8; pixmap.data().len()];
    for _ in 0..PASSES {
        box_pass(
            pixmap.data(),
            &mut scratch,
            (width, height),
            (4, width * 4),
            radius,
        );
        box_pass(
            &scratch,
            pixmap.data_mut(),
            (height, width),
            (width * 4, 4),
            radius,
        );
    }
}

/// The radius of each box blur pass for a Gaussian of `sigma`: three passes of width
/// `2r + 1` have the variance of the Gaussian.
fn box_radius(sigma: f32) -> usize {
    let ideal = (12.0 * sigma * sigma / PASSES_F32 + 1.0).sqrt();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small positive radius"
    )]
    let radius = ((ideal - 1.0) / 2.0).round().max(1.0) as usize;
    radius
}

/// One box blur pass along lines of `len` pixels: `steps.0` bytes between pixels of a line,
/// `steps.1` bytes between lines. Pixels past the ends count as transparent.
fn box_pass(
    source: &[u8],
    target: &mut [u8],
    (len, lines): (usize, usize),
    (step, line_step): (usize, usize),
    radius: usize,
) {
    let window = u32::try_from(radius * 2 + 1).unwrap_or(u32::MAX);
    for line in 0..lines {
        let base = line * line_step;
        for channel in 0..4 {
            let at = |index: usize| u32::from(source[base + index * step + channel]);
            let mut sum: u32 = (0..=radius.min(len - 1)).map(at).sum();
            for index in 0..len {
                target[base + index * step + channel] =
                    u8::try_from((sum + window / 2) / window).unwrap_or(u8::MAX);
                if index + radius + 1 < len {
                    sum += at(index + radius + 1);
                }
                if index >= radius {
                    sum -= at(index - radius);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tiny_skia::{Color, Pixmap};

    use super::{blur, box_radius};

    #[test]
    fn spreads_a_pixel_and_keeps_its_weight() -> Result<(), &'static str> {
        let mut pixmap = Pixmap::new(21, 21).ok_or("no pixmap")?;
        pixmap.fill(Color::TRANSPARENT);
        let center = (10 * 21 + 10) * 4;
        pixmap.data_mut()[center..center + 4].copy_from_slice(&[255, 255, 255, 255]);
        blur(&mut pixmap, 2.0);
        let total: u32 = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from(p[3]))
            .sum();
        assert!((200..=310).contains(&total), "total alpha {total}");
        assert!(pixmap.data()[center + 3] < 255);
        assert!(pixmap.data()[center + 4 * 3 + 3] > 0);
        Ok(())
    }

    #[test]
    fn sizes_the_boxes_from_the_blur() {
        assert_eq!(box_radius(0.6), 1);
        assert_eq!(box_radius(5.0), 5);
    }
}
