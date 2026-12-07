use std::{any::Any, rc::Rc};

use astryx_tokens::{Component, Property, TypeStyle};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px, rems,
};

use super::{
    Button, ButtonVariant, ElementSize, Elevation, drop_shadows,
    icon::{Glyph, current_color_icon, icon},
    padding_box,
    tween::tween,
};
use crate::{
    AstryxStyled as _,
    components::{AstryxValue as _, astryx_values},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The status icon, Astryx Icon's `md` size (1.25rem in `Icon.tsx`).
const STATUS_ICON_SIZE: f32 = 20.0;
/// The dismiss and expand icons, Astryx Icon's `sm` size (1rem).
const CONTROL_ICON_SIZE: f32 = 16.0;
/// The message's flex basis when the header has end content, so the end
/// area wraps to its own row before the title shrinks to a word per line
/// (8rem in Astryx's `Banner.tsx`).
const MESSAGE_BASIS_REM: f32 = 8.0;

/// The meaning of a [`Banner`], which sets its colors and icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BannerStatus {
    #[default]
    Info,
    Warning,
    Error,
    Success,
}

astryx_values!(BannerStatus { Info => "info", Warning => "warning", Error => "error", Success => "success" });

/// How a [`Banner`] sits on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BannerContainer {
    /// A standalone card with rounded corners.
    #[default]
    Card,
    /// A full-width section banner with square corners.
    Section,
}

astryx_values!(BannerContainer { Card => "card", Section => "section" });

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A persistent status message, as Astryx's `Banner`: a header in the
/// status color with an icon, a title, an optional description and end
/// content, and an optional content area below it.
///
/// Children go in the content area, which is collapsible by default: a
/// chevron button in the header shows and hides it. The banner is
/// controlled: [`open`](Self::open) says whether the content shows and
/// [`on_open_change`](Self::on_open_change) reports the next state.
/// Likewise a dismissable banner reports the dismiss button's click through
/// [`on_dismiss`](Self::on_dismiss), and the caller stops rendering it.
///
/// ```no_run
/// # use gpui_astryx::*;
/// Banner::new("saved", BannerStatus::Success, "Changes saved")
///     .description("Your profile is up to date.")
///     .dismissable(true)
///     .on_dismiss(|_, _, _| println!("dismissed"));
/// ```
#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    status: BannerStatus,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    dismissable: bool,
    dismiss_label: Option<SharedString>,
    on_dismiss: Option<ClickHandler>,
    end_content: Option<AnyElement>,
    /// Whether the end content is a ghost [`Button`], which Astryx pulls
    /// into the header's padding at the end area's edges.
    end_content_ghost: bool,
    container: BannerContainer,
    elevation: Elevation,
    collapsible: bool,
    open: bool,
    on_open_change: Option<OpenHandler>,
    alert: bool,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Banner {
    pub fn new(
        id: impl Into<ElementId>,
        status: BannerStatus,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            status,
            title: title.into(),
            description: None,
            icon: None,
            dismissable: false,
            dismiss_label: None,
            on_dismiss: None,
            end_content: None,
            end_content_ghost: false,
            container: BannerContainer::default(),
            elevation: Elevation::None,
            collapsible: true,
            open: false,
            on_open_change: None,
            alert: false,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Supporting text below the title.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Replaces the status icon.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Shows a dismiss button at the end of the header.
    #[must_use]
    pub fn dismissable(mut self, dismissable: bool) -> Self {
        self.dismissable = dismissable;
        self
    }

    /// The dismiss button's accessible name, already translated. Defaults to
    /// "Dismiss" followed by the title.
    #[must_use]
    pub fn dismiss_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dismiss_label = Some(label.into());
        self
    }

    /// Called when the dismiss button is clicked; stop rendering the banner
    /// there.
    #[must_use]
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Actions at the end of the header, such as a [`Button`]. They wrap to
    /// a row of their own when the header is too narrow for them and the
    /// text.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement + 'static) -> Self {
        self.end_content_ghost = (&content as &dyn Any)
            .downcast_ref::<Button>()
            .is_some_and(Button::is_ghost);
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn container(mut self, container: BannerContainer) -> Self {
        self.container = container;
        self
    }

    /// A resting shadow, for a banner floating over content.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Whether the children sit behind an expand and collapse toggle (the
    /// default). When not, they always show.
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Whether a collapsible banner shows its children. Closed by default.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with the next open state when the toggle is clicked, by
    /// reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Marks an urgent message for assistive technology, as Astryx's
    /// `role="alert"`: the title and description are announced when the
    /// banner appears, and the buttons, end content and content area are
    /// not. Leave it off for messages that are not urgent.
    #[must_use]
    pub fn alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }
}

impl Styled for Banner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The content area's children.
impl ParentElement for Banner {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Banner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Astryx turns the chevron with a transform transition over the fast
        // duration, and at once under reduced motion.
        let chevron_turn = {
            let t = cx.tokens();
            let (duration, ease) = (t.motion.duration.fast, t.motion.ease.standard);
            let animate = !cx.reduce_motion();
            tween(
                ElementId::Name(format!("{}-chevron", self.id).into()),
                if self.open { 1.0 } else { 0.0 },
                duration,
                ease,
                animate,
                window,
                cx,
            )
        };
        let theme = cx.theme();
        let icons = &theme.astryx().icons;
        let t = cx.tokens();
        let status = self.status.astryx_name();
        let container = self.container.astryx_name();
        let frame_props = [
            ("container", container),
            ("elevation", self.elevation.astryx_name()),
        ];
        let header_props = [("container", container), ("status", status)];
        let status_props = [("status", status)];

        // The header scopes the status colors a theme sets on it, and the
        // content area the text colors.
        let header_tokens = scoped_tokens(t, Component::Banner, &header_props, cx);
        let content_tokens = scoped_tokens(t, Component::BannerContent, &header_props, cx);
        let h = header_tokens.unwrap_or(t);
        let (fill, on_fill, glyph) = match self.status {
            BannerStatus::Info => (h.color.info_muted, h.color.on_info_muted, Glyph::Info),
            BannerStatus::Warning => (
                h.color.warning_muted,
                h.color.on_warning_muted,
                Glyph::Warning,
            ),
            BannerStatus::Error => (h.color.error_muted, h.color.on_error_muted, Glyph::Error),
            BannerStatus::Success => (
                h.color.success_muted,
                h.color.on_success_muted,
                Glyph::Success,
            ),
        };
        let themed = h.component(Component::Banner, &header_props);
        let fill = themed
            .color(Property::BackgroundColor, on_fill)
            .unwrap_or(fill);
        let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
        let icon_color = h
            .component(Component::BannerIcon, &status_props)
            .color(Property::Color, on_fill)
            .unwrap_or(on_fill);
        let title_color = h
            .component(Component::BannerTitle, &[])
            .color(Property::Color, on_fill)
            .unwrap_or(on_fill);
        let description_color = h
            .component(Component::BannerDescription, &[])
            .color(Property::Color, on_fill)
            .unwrap_or(on_fill);

        // Astryx rounds each part with `--_banner-radius`, falling back to
        // the container radius. A theme's `border-radius` on the banner
        // target lands on the header element alone, every corner, whatever
        // the container and content.
        let radius = t.radius.container;
        let themed_header_corners = themed.edges(Property::BorderRadius);
        let card = self.container == BannerContainer::Card;

        let has_children = !self.children.is_empty();
        let has_toggle = self.collapsible && has_children;
        let open = !self.collapsible || self.open;
        let show_content = has_children && open;
        let has_end_content = self.end_content.is_some();
        let has_end_area = has_end_content || self.dismissable || has_toggle;
        let single_line = self.description.is_none() && (has_end_content || self.dismissable);

        let (inset, outset): (Vec<_>, Vec<_>) = shadows(self.elevation.layers(t))
            .into_iter()
            .partition(|shadow| shadow.inset);
        let frame_corners = if card && self.elevation != Elevation::None {
            [radius; 4]
        } else {
            [0.0; 4]
        };
        let header_corners = themed_header_corners.unwrap_or(match (card, show_content) {
            (false, _) => [0.0; 4],
            (true, false) => [radius; 4],
            (true, true) => [radius, radius, 0.0, 0.0],
        });

        let title_style = TypeStyle {
            weight: t.font.weight.semibold,
            ..t.text.label
        };
        let description_style = TypeStyle {
            weight: t.font.weight.normal,
            ..t.text.supporting
        };

        let status_icon = match self.icon {
            Some(custom) => div()
                .flex()
                .flex_none()
                .items_center()
                .text_color(icon_color.hsla())
                .child(custom)
                .into_any_element(),
            None => icon(glyph.of(icons), STATUS_ICON_SIZE, icon_color.hsla()).into_any_element(),
        };

        let message = div()
            .id(ElementId::Name(format!("{}-message", self.id).into()))
            .when(self.alert, |this| this.role(Role::Alert))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .when(has_end_content, |this| {
                this.flex_basis(rems(MESSAGE_BASIS_REM))
            })
            .child(
                div()
                    .text_color(title_color.hsla())
                    .type_style(&title_style)
                    .child(self.title.clone()),
            )
            .when_some(self.description, |this, description| {
                this.child(
                    div()
                        .text_color(description_color.hsla())
                        .type_style(&description_style)
                        .child(description),
                )
            });

        let toggle = has_toggle.then(|| {
            let label = if self.open { "Collapse" } else { "Expand" };
            let next = !self.open;
            Button::new(ElementId::Name(format!("{}-toggle", self.id).into()), label)
                .tooltip(label)
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .icon_only(true)
                .text_primary(on_fill)
                .child(current_color_icon(
                    Glyph::ChevronDown.of(icons),
                    CONTROL_ICON_SIZE,
                    chevron_turn,
                ))
                .when_some(self.on_open_change, |this, handler| {
                    this.on_click(move |_, window, cx| handler(&next, window, cx))
                })
        });
        let dismiss = self.dismissable.then(|| {
            // A concise tooltip; the accessible name also names the banner.
            let tooltip = self.dismiss_label.clone().unwrap_or("Dismiss".into());
            let label = self
                .dismiss_label
                .unwrap_or_else(|| format!("Dismiss {}", self.title).into());
            Button::new(
                ElementId::Name(format!("{}-dismiss", self.id).into()),
                label,
            )
            .tooltip(tooltip)
            .variant(ButtonVariant::Ghost)
            .size(ElementSize::Sm)
            .icon_only(true)
            .text_primary(on_fill)
            .child(current_color_icon(
                Glyph::Close.of(icons),
                CONTROL_ICON_SIZE,
                0.0,
            ))
            .when_some(self.on_dismiss, |this, handler| {
                this.on_click(move |event, window, cx| handler(event, window, cx))
            })
        });
        // Astryx pulls the end area into the header's padding by a spacing
        // step on a side where a ghost button is the first or last element
        // (edge compensation). The built-in controls are ghost buttons, but
        // each is followed by its tooltip's element, so never last.
        let ghost_first = if has_end_content {
            self.end_content_ghost
        } else {
            has_toggle || self.dismissable
        };
        let ghost_last = self.end_content_ghost && !has_toggle && !self.dismissable;
        let end_area = has_end_area.then(|| {
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .justify_end()
                .gap(px(t.space.s2))
                .max_w_full()
                .text_color(t.color.text_primary.hsla())
                // No `margin-inline-start: auto`: Astryx sets it, but the
                // edge compensation's null default, applied after it, unsets it.
                .when(ghost_first, |this| this.ml(px(-t.space.s2)))
                .when(ghost_last, |this| this.mr(px(-t.space.s2)))
                .my(px(t.space.s2 - t.space.s3))
                .children(self.end_content)
                .children(toggle)
                .children(dismiss)
        });

        let [tl, tr, br, bl] = header_corners;
        let header = div()
            .flex()
            .flex_wrap()
            .map(|this| {
                if single_line {
                    this.items_center()
                } else {
                    this.items_start()
                }
            })
            .gap_x(px(t.space.s2))
            .gap_y(px(t.space.s3))
            .py(px(t.space.s3))
            .px(px(t.space.s4))
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .bg(fill.hsla())
            .text_color(on_fill.hsla())
            .child(status_icon)
            .child(message)
            .children(end_area);

        let content = show_content.then(|| {
            let ct = content_tokens.unwrap_or(t);
            let content_radius = if card { radius } else { 0.0 };
            let area = div()
                .py(px(t.space.s3))
                .px(px(t.space.s4))
                .bg(ct.color.background_card.hsla())
                .border_l(px(t.size.border_width))
                .border_r(px(t.size.border_width))
                .border_b(px(t.size.border_width))
                .border_color(ct.color.border.hsla())
                .rounded_bl(px(content_radius))
                .rounded_br(px(content_radius))
                .children(self.children);
            scope(content_tokens, area)
        });

        let frame_themed = t.component(Component::BannerFrame, &frame_props);
        let frame_corners = frame_themed
            .edges(Property::BorderRadius)
            .unwrap_or(frame_corners);
        let style = self.style;
        div()
            .relative()
            .flex()
            .flex_col()
            // GPUI measures text's min-content width unwrapped, where CSS
            // takes its longest word, so the automatic minimum would keep a
            // banner in a row from shrinking and wrapping its text.
            .min_w_0()
            .font_stack(theme.body_font())
            .rounded_tl(px(frame_corners[0]))
            .rounded_tr(px(frame_corners[1]))
            .rounded_br(px(frame_corners[2]))
            .rounded_bl(px(frame_corners[3]))
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, frame_corners, 0.0))
            })
            .child(scope(header_tokens, header))
            .children(content)
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, frame_corners).shadow(inset))
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_builder() {
        let banner = Banner::new("b", BannerStatus::Error, "Upload failed")
            .description("Too large")
            .icon(div())
            .dismissable(true)
            .dismiss_label("Close")
            .on_dismiss(|_, _, _| {})
            .end_content(div())
            .container(BannerContainer::Section)
            .elevation(Elevation::Med)
            .collapsible(false)
            .open(true)
            .on_open_change(|_, _, _| {})
            .alert(true)
            .child("details");
        assert_eq!(banner.status, BannerStatus::Error);
        assert_eq!(banner.title.as_ref(), "Upload failed");
        assert_eq!(banner.description.as_deref(), Some("Too large"));
        assert!(banner.icon.is_some() && banner.end_content.is_some());
        assert!(banner.dismissable && banner.on_dismiss.is_some());
        assert_eq!(banner.dismiss_label.as_deref(), Some("Close"));
        assert_eq!(banner.container, BannerContainer::Section);
        assert_eq!(banner.elevation, Elevation::Med);
        assert!(!banner.collapsible && banner.open);
        assert!(banner.on_open_change.is_some() && banner.alert);
        assert_eq!(banner.children.len(), 1);
    }
}
