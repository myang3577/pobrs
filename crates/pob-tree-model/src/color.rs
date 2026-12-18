//! Colors of the draw list.

/// A color with straight alpha. Each channel is in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    /// Red.
    pub r: f32,
    /// Green.
    pub g: f32,
    /// Blue.
    pub b: f32,
    /// Opacity.
    pub a: f32,
}

impl Rgba {
    /// The opaque color of 8-bit channels, as CSS `#rrggbb`.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::from_rgba8(r, g, b, 1.0)
    }

    /// The color of 8-bit channels and an opacity, as CSS `rgba()`.
    #[must_use]
    pub const fn from_rgba8(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }

    /// The color with opacity `a`.
    #[must_use]
    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::Rgba;

    #[test]
    fn reads_8_bit_channels() {
        let color = Rgba::rgb(0xff, 0x80, 0x00);
        assert!((color.r - 1.0).abs() < f32::EPSILON);
        assert!((color.g - 128.0 / 255.0).abs() < f32::EPSILON);
        assert!(color.b.abs() < f32::EPSILON);
        assert!((color.a - 1.0).abs() < f32::EPSILON);
    }
}
