//! Astryx components. Each follows its Astryx web counterpart's variants,
//! sizes and token usage; behavior comes from GPUI Kit's `gpui-base`.

mod badge;
mod button;
mod card;
mod checkbox;
mod divider;
mod focus;
mod switch;
mod text;

pub use badge::{Badge, BadgeVariant};
pub use button::{Button, ButtonSize, ButtonVariant};
pub use card::{Card, CardVariant};
pub use checkbox::Checkbox;
pub use divider::{Divider, DividerVariant};
pub use switch::Switch;
pub use text::{Heading, Text, TextColor, TextRole};

use astryx_tokens::{ShadowLayer, Tokens};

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

/// The size of a compact control such as [`Switch`] or [`Checkbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlSize {
    Sm,
    #[default]
    Md,
}
