//! Astryx components. Each follows its Astryx web counterpart's variants,
//! sizes and token usage; behavior comes from GPUI Kit's `gpui-base`.

mod badge;
mod button;
mod card;
mod checkbox;
mod divider;
mod field;
mod focus;
mod progress_bar;
mod radio;
mod switch;
mod text;

pub use badge::{Badge, BadgeVariant};
pub use button::{Button, ButtonSize, ButtonVariant};
pub use card::{Card, CardVariant};
pub use checkbox::Checkbox;
pub use divider::{Divider, DividerVariant};
pub use progress_bar::{ProgressBar, ProgressBarVariant};
pub use radio::{RadioList, RadioListItem};
pub use switch::Switch;
pub use text::{Heading, Text, TextColor, TextRole};

use astryx_tokens::{Color, ComponentStyle, ShadowLayer, Tokens};
use gpui::{Styled, px};

use crate::theme::ColorExt as _;

/// Resting shadow depth, from Astryx's shadow scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Elevation {
    #[default]
    None,
    Low,
    Med,
    High,
}

impl Elevation {
    /// The Astryx `elevation` prop value.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::Med => "med",
            Self::High => "high",
        }
    }

    pub(crate) fn layers(self, t: &Tokens) -> &'static [ShadowLayer] {
        match self {
            Self::None => &[],
            Self::Low => t.shadow.low,
            Self::Med => t.shadow.med,
            Self::High => t.shadow.high,
        }
    }
}

/// The box a theme gives a component (Astryx `theme.components`), on top of
/// the component's own defaults.
pub(crate) struct ThemedBox {
    /// Corner radii: top-left, top-right, bottom-right, bottom-left.
    pub corners: [f32; 4],
    /// Border width and color; zero width when the theme draws none.
    pub border: (f32, Color),
}

impl ThemedBox {
    /// `radius` is the component's own corner radius. `current` is its text
    /// color, the CSS default for a border color.
    pub(crate) fn new(style: &ComponentStyle<'_>, radius: f32, current: Color) -> Self {
        // As in CSS, a border needs a style; Astryx components set the width
        // to zero and the style to none.
        let drawn = !matches!(
            style.keyword("border-style"),
            None | Some("none" | "hidden")
        );
        let width = if drawn {
            snap_border_width(style.length("border-width").unwrap_or(0.0))
        } else {
            0.0
        };
        Self {
            corners: style.edges("border-radius").unwrap_or([radius; 4]),
            border: (
                width,
                style.color("border-color", current).unwrap_or(current),
            ),
        }
    }

    pub(crate) fn apply<E: Styled>(&self, element: E) -> E {
        let [tl, tr, br, bl] = self.corners;
        let (width, color) = self.border;
        let element = element
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl));
        if width > 0.0 {
            element.border(px(width)).border_color(color.hsla())
        } else {
            element
        }
    }
}

/// Chrome draws a border of a pixel or more in whole CSS pixels, rounded
/// down (a theme's `1.5px` draws 1px), so Astryx's web look does too.
pub(crate) fn snap_border_width(width: f32) -> f32 {
    if width >= 1.0 { width.floor() } else { width }
}

/// A theme's inline padding (start, end), from `padding-inline` or the
/// `padding` shorthand.
pub(crate) fn themed_padding_inline(style: &ComponentStyle<'_>) -> Option<[f32; 2]> {
    style.pair("padding-inline").or_else(|| {
        style
            .edges("padding")
            .map(|[_, right, _, left]| [left, right])
    })
}
/// The size of a compact control such as [`Switch`] or [`Checkbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlSize {
    Sm,
    #[default]
    Md,
}
