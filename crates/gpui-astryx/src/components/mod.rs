//! Astryx components. Each follows its Astryx web counterpart's variants,
//! sizes and token usage; behavior comes from GPUI Kit's `gpui-base`.

mod badge;
mod button;
mod card;
mod checkbox;
mod divider;
mod field;
mod focus;
mod icon;
mod indicator;
mod progress_bar;
mod radio;
mod switch;
mod text;
mod text_area;
mod text_field;
mod text_input;

pub use badge::{Badge, BadgeVariant};
pub use button::{Button, ButtonSize, ButtonVariant};
pub use card::{Card, CardVariant};
pub use checkbox::Checkbox;
pub use divider::{Divider, DividerVariant};
pub use progress_bar::{ProgressBar, ProgressBarVariant};
pub use radio::{RadioList, RadioListItem};
pub use switch::Switch;
pub use text::{Heading, Text, TextColor, TextRole};
pub use text_area::{TextArea, TextAreaSize};
pub use text_input::{InputStatus, InputStatusType, TextInput, TextInputSize};

use astryx_tokens::{Color, ComponentStyle, ShadowLayer, Tokens};
use gpui::{Styled, px};

use crate::theme::ColorExt as _;

/// A component option Astryx names in props and theme keys, such as
/// [`ButtonVariant::Primary`] for `variant="primary"`. Useful to read
/// options from configuration with Astryx's own names.
pub trait AstryxValue: Copy + Sized + 'static {
    /// Every value, in Astryx's documented order.
    const ALL: &'static [Self];

    /// The name Astryx gives this value.
    fn astryx_name(self) -> &'static str;

    /// The value Astryx calls `name`.
    #[must_use]
    fn from_astryx_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.astryx_name() == name)
    }
}

/// Implements [`AstryxValue`]; the `match` keeps the list exhaustive.
macro_rules! astryx_values {
    ($ty:ty { $($variant:ident => $name:literal),+ $(,)? }) => {
        impl $crate::components::AstryxValue for $ty {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            fn astryx_name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }
        }
    };
}
use astryx_values;

astryx_values!(Elevation { None => "none", Low => "low", Med => "med", High => "high" });
astryx_values!(ControlSize { Sm => "sm", Md => "md" });
astryx_values!(gpui::Axis { Vertical => "vertical", Horizontal => "horizontal" });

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

/// A box filling the padding box of the element it is a child of: that
/// element's `corners` (top-left, top-right, bottom-right, bottom-left) less
/// its `border_width`, as CSS rounds the padding box. CSS casts inset shadows
/// inside the border; GPUI casts them from the border box, under the border,
/// so they go on this box instead.
pub(crate) fn padding_box(border_width: f32, corners: [f32; 4]) -> gpui::Div {
    let [tl, tr, br, bl] = corners.map(|r| px((r - border_width).max(0.0)));
    gpui::div()
        .absolute()
        .inset_0()
        .rounded_tl(tl)
        .rounded_tr(tr)
        .rounded_br(br)
        .rounded_bl(bl)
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
