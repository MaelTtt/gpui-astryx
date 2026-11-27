//! [Astryx](https://astryx.atmeta.com) design tokens as typed, `const` Rust
//! values.
//!
//! Every bundled theme is a `static` [`Theme`] holding a light and a dark
//! [`Tokens`]. Values are resolved at build time by Astryx core's own
//! resolver, so they match the web exactly (lengths are CSS pixels at a 16px
//! root, colors are 8-bit sRGB). This crate has no dependencies and no GPUI
//! dependency, so tools, tests and other renderers can use it too.
//!
//! ```
//! use astryx_tokens::{Mode, themes};
//!
//! let tokens = themes::NEUTRAL.tokens(Mode::Dark);
//! assert_eq!(tokens.space.s4, 16.0);
//! assert!(tokens.color.background_body.a > 0);
//! ```
//!
//! The generated part lives in `generated.rs`; regenerate it with
//! `cargo xtask export-tokens`.
//!
//! Astryx is © Meta Platforms, Inc. and licensed under MIT. This crate is an
//! unofficial port and is not affiliated with or endorsed by Meta.

#![no_std]
#![forbid(unsafe_code)]

mod generated;

pub use generated::*;

/// The bundled themes, by name.
pub mod themes {
    pub use crate::generated::{
        ALL, BUTTER, CHOCOLATE, DEFAULT, GOTHIC, MATCHA, NEUTRAL, STONE, Y2K,
    };

    /// A bundled theme by its Astryx name, such as `"neutral"`.
    /// Core's default theme is `"astryx"`.
    pub fn by_name(name: &str) -> Option<&'static crate::Theme> {
        ALL.iter().copied().find(|theme| theme.name == name)
    }
}

/// A light or dark color mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

impl Mode {
    /// The other mode.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

/// An Astryx theme: a name and one [`Tokens`] per [`Mode`].
#[derive(Debug, PartialEq)]
pub struct Theme {
    /// The Astryx theme name, such as `"neutral"`.
    pub name: &'static str,
    /// The npm package the theme was resolved from.
    pub package: &'static str,
    /// The npm package version the theme was resolved from.
    pub version: &'static str,
    pub light: Tokens,
    pub dark: Tokens,
}

impl Theme {
    /// The tokens for one mode.
    #[must_use]
    pub const fn tokens(&self, mode: Mode) -> &Tokens {
        match mode {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

/// An 8-bit sRGB color with straight (not premultiplied) alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// A color from `0xRRGGBBAA`.
    #[must_use]
    pub const fn rgba(hex: u32) -> Self {
        let [r, g, b, a] = hex.to_be_bytes();
        Self { r, g, b, a }
    }

    /// The color as `0xRRGGBBAA`.
    #[must_use]
    pub const fn to_rgba(self) -> u32 {
        u32::from_be_bytes([self.r, self.g, self.b, self.a])
    }

    /// The same color with its alpha multiplied by `factor` (clamped to 0..=1).
    #[must_use]
    pub fn with_alpha_factor(self, factor: f32) -> Self {
        // `f32::round` needs std; the value is non-negative, so +0.5 rounds.
        let a = (f32::from(self.a) * factor.clamp(0.0, 1.0) + 0.5) as u8;
        Self { a, ..self }
    }
}

/// One layer of a CSS `box-shadow`, in CSS pixels.
///
/// An `inset` layer is a ring `spread` pixels wide drawn inside the border box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLayer {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub inset: bool,
    pub color: Color,
}

/// A CSS `cubic-bezier()` easing curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl CubicBezier {
    /// The eased progress at linear progress `t` in `0..=1`.
    ///
    /// Solves the curve's x for `t` with Newton's method, falling back to
    /// bisection, as browsers do.
    #[must_use]
    pub fn ease(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let (cx, bx, ax) = coefficients(self.x1, self.x2);
        let (cy, by, ay) = coefficients(self.y1, self.y2);
        let sample = |a: f32, b: f32, c: f32, s: f32| ((a * s + b) * s + c) * s;
        let slope = |a: f32, b: f32, c: f32, s: f32| (3.0 * a * s + 2.0 * b) * s + c;

        let mut s = t;
        for _ in 0..8 {
            let error = sample(ax, bx, cx, s) - t;
            if error.abs() < 1e-6 {
                return sample(ay, by, cy, s);
            }
            let d = slope(ax, bx, cx, s);
            if d.abs() < 1e-6 {
                break;
            }
            s -= error / d;
        }
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        s = t;
        for _ in 0..32 {
            let x = sample(ax, bx, cx, s);
            if (x - t).abs() < 1e-6 {
                break;
            }
            if x < t {
                lo = s;
            } else {
                hi = s;
            }
            s = (lo + hi) / 2.0;
        }
        sample(ay, by, cy, s)
    }
}

const fn coefficients(p1: f32, p2: f32) -> (f32, f32, f32) {
    let c = 3.0 * p1;
    let b = 3.0 * (p2 - p1) - c;
    let a = 1.0 - c - b;
    (c, b, a)
}

/// A type style: font size in pixels, numeric weight, and line height as a
/// multiple of the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: f32,
    pub weight: f32,
    pub leading: f32,
}

impl TypeStyle {
    /// The line height in pixels.
    #[must_use]
    pub fn line_height(&self) -> f32 {
        self.size * self.leading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_resolves_both_modes() {
        assert_eq!(themes::ALL.len(), 8);
        for theme in themes::ALL {
            assert_ne!(
                theme.light, theme.dark,
                "{} has identical modes",
                theme.name
            );
            for mode in [Mode::Light, Mode::Dark] {
                let t = theme.tokens(mode);
                assert_eq!(
                    t.color.background_body.a, 0xFF,
                    "{} body is opaque",
                    theme.name
                );
                assert!(t.text.body.size > 0.0 && t.text.body.leading > 0.0);
                assert!(t.size.element_sm < t.size.element_md);
                assert!(t.size.element_md < t.size.element_lg);
                assert!(!t.font.family.body.is_empty());
            }
        }
    }

    #[test]
    fn values_match_astryx_core_defaults() {
        let t = themes::DEFAULT.tokens(Mode::Light);
        assert_eq!(t.color.accent, Color::rgba(0x0064_E0FF));
        assert_eq!(t.space.s4, 16.0);
        assert_eq!(t.size.border_width, 1.0);
    }

    #[test]
    fn themes_are_found_by_name() {
        assert_eq!(themes::by_name("astryx"), Some(&themes::DEFAULT));
        assert_eq!(themes::by_name("y2k").map(|t| t.name), Some("y2k"));
        assert_eq!(themes::by_name("missing"), None);
    }

    #[test]
    fn color_round_trips() {
        let c = Color::rgba(0x1234_5678);
        assert_eq!((c.r, c.g, c.b, c.a), (0x12, 0x34, 0x56, 0x78));
        assert_eq!(c.to_rgba(), 0x1234_5678);
        assert_eq!(c.with_alpha_factor(0.5).a, 0x3C);
    }

    #[test]
    fn cubic_bezier_matches_endpoints_and_linear() {
        let linear = CubicBezier {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        };
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert!((linear.ease(t) - t).abs() < 1e-4);
        }
        let standard = themes::DEFAULT.light.motion.ease.standard;
        assert!(standard.ease(0.0).abs() < 1e-4);
        assert!((standard.ease(1.0) - 1.0).abs() < 1e-4);
        assert!(standard.ease(0.5) > 0.5, "standard easing decelerates");
    }
}
