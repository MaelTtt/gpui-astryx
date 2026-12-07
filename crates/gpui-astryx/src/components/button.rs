use std::rc::Rc;

use astryx_tokens::{Color, Component, Property, TypeStyle};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    Refineable as _, RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, prelude::FluentBuilder as _, px,
};

use super::{
    ElementSize, Elevation, ThemedBox, Tooltip, drop_shadows, focus::ControlFocus, padding_box,
    themed_padding_inline,
};
use crate::{
    AstryxStyled as _,
    components::{AstryxValue as _, astryx_values},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// Visual emphasis of a [`Button`], as in Astryx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// The one main action of a view: accent fill.
    Primary,
    /// Most actions: neutral fill.
    #[default]
    Secondary,
    /// Low emphasis: no fill until hovered.
    Ghost,
    /// Irreversible actions such as delete: error fill.
    Destructive,
}

astryx_values!(ButtonVariant { Primary => "primary", Secondary => "secondary", Ghost => "ghost", Destructive => "destructive" });

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// An Astryx button.
///
/// The label is also its accessible name. Pointer, Enter and Space activate
/// it; focus and disabled behavior come from `gpui-base`.
///
/// ```no_run
/// # use gpui_astryx::*;
/// Button::new("save", "Save")
///     .variant(ButtonVariant::Primary)
///     .on_click(|_, _, _| println!("saved"));
/// ```
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    size: ElementSize,
    elevation: Elevation,
    disabled: bool,
    selected: bool,
    icon_only: bool,
    height: Option<f32>,
    text_primary: Option<Color>,
    tooltip: Option<SharedString>,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::default(),
            size: ElementSize::default(),
            elevation: Elevation::None,
            disabled: false,
            selected: false,
            icon_only: false,
            height: None,
            text_primary: None,
            tooltip: None,
            on_click: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    /// A resting shadow, for floating buttons.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Persistent selected presentation, such as an open menu's trigger.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Draw only the children (an icon) in a square button; the label stays
    /// the accessible name.
    #[must_use]
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// A [`Tooltip`] with this text, shown on hover and keyboard focus;
    /// icon-only buttons should have one.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// A height other than the size's, which an icon-only button's width
    /// follows, as a caller's `height` does under Astryx's square aspect
    /// ratio (the inputs' 20 pixel clear button).
    #[must_use]
    pub(crate) fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub(crate) fn is_ghost(&self) -> bool {
        self.variant == ButtonVariant::Ghost
    }

    /// The primary text color this button alone sees, as a container that
    /// sets `--color-text-primary` on it (Banner's built-in controls).
    #[must_use]
    pub(crate) fn text_primary(mut self, color: Color) -> Self {
        self.text_primary = Some(color);
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Extra content after the label, such as a badge or an icon.
impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = ControlFocus::new(&self.id, self.disabled, window, cx);
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let text_primary = self.text_primary.unwrap_or(c.text_primary);
        let (fill, on_fill) = match self.variant {
            ButtonVariant::Primary => (c.accent, c.on_accent),
            ButtonVariant::Secondary => (c.neutral, text_primary),
            ButtonVariant::Ghost => (Color::rgba(0), text_primary),
            ButtonVariant::Destructive => (c.error, c.on_error),
        };
        let props = [
            ("variant", self.variant.astryx_name()),
            ("size", self.size.astryx_name()),
        ];
        let themed = t.component(Component::Button, &props);
        let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
        let fill_in = |states: &[&'static str]| {
            states
                .iter()
                .fold(themed, |style, s| style.state(s))
                .color(Property::BackgroundColor, on_fill)
                .unwrap_or(fill)
        };
        let fill = fill_in(&[]);
        // Astryx layers its hover and pressed overlays over the fill. A
        // pressed button is hovered too, so a theme's hover fill shows under
        // the pressed overlay; a selected one need not be hovered.
        let hover = c.overlay_hover.over(fill_in(&[":hover"])).hsla();
        let pressed = c
            .overlay_pressed
            .over(fill_in(&[":hover", ":active"]))
            .hsla();
        let selected = c.overlay_pressed.over(fill_in(&[":active"])).hsla();
        let frame = ThemedBox::new(&themed, t.radius.element, on_fill);
        let themed_padding = themed_padding_inline(&themed);
        let [pad_start, pad_end] = themed_padding.unwrap_or([t.space.s3; 2]);
        let height = self.height.unwrap_or_else(|| self.size.element(t));
        // Icon-only, Astryx zeroes the padding under a square aspect ratio,
        // but a theme's padding outranks that, and a box never gets
        // narrower than its padding; the icon stays centered.
        let icon_only_width = themed_padding.map_or(height, |[start, end]| height.max(start + end));
        let height = px(height);
        let label_style = TypeStyle {
            weight: t.font.weight.medium,
            ..t.text.label
        };
        let ring_color = if self.variant == ButtonVariant::Destructive {
            c.error
        } else {
            t.focus.outline_color
        };
        let disabled = self.disabled;
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(self.elevation.layers(t))
            .into_iter()
            .partition(|shadow| shadow.inset);
        let style = self.style;
        let tooltip = self
            .tooltip
            .map(|text| Tooltip::new(ElementId::Name(format!("{}-tooltip", self.id).into()), text));

        let button = gpui::base::Button::new(self.id)
            .flex_none()
            .h(height)
            .when(self.icon_only, |this| {
                this.w(px(icon_only_width)).justify_center()
            })
            .when(!self.icon_only, |this| {
                this.pl(px(pad_start)).pr(px(pad_end))
            })
            .gap(px(t.space.s2))
            .map(|this| frame.apply(this))
            .bg(fill.hsla())
            .text_color(on_fill.hsla())
            .font_stack(theme.body_font())
            .type_style(&label_style)
            .when(!disabled, |this| {
                this.hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            })
            .track_focus(&focus.handle)
            .disabled(disabled)
            .selected(self.selected)
            .styles(move |s| {
                s.selected(move |s| s.bg(selected))
                    .disabled(|s| s.opacity(0.5))
            })
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, frame.corners, frame.border.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(frame.border.0, frame.corners).shadow(inset))
            })
            .accessibility_label(self.label.clone())
            .when_some(self.on_click, |this, on_click| {
                this.on_click(move |event, window, cx| on_click(event, window, cx))
            })
            .when(!self.icon_only, |this| this.child(self.label))
            .children(self.children)
            .children(focus.ring(t, ring_color, frame.corners[0], frame.border.0))
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        match tooltip {
            Some(tooltip) => tooltip.flex_none().trigger(button).into_any_element(),
            None => button.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_builder() {
        let button = Button::new("save", "Save")
            .variant(ButtonVariant::Primary)
            .size(ElementSize::Lg)
            .elevation(Elevation::Med)
            .disabled(true)
            .selected(true)
            .icon_only(true)
            .tooltip("Saves a copy")
            .on_click(|_, _, _| {});
        assert_eq!(button.label.as_ref(), "Save");
        assert_eq!(button.variant, ButtonVariant::Primary);
        assert_eq!(button.size, ElementSize::Lg);
        assert_eq!(button.elevation, Elevation::Med);
        assert!(button.disabled && button.selected && button.icon_only);
        assert!(button.on_click.is_some());
        assert_eq!(button.tooltip.as_deref(), Some("Saves a copy"));
    }
}
