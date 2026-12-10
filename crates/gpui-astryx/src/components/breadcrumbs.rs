//! Astryx's `Breadcrumbs` and `BreadcrumbItem`: the trail of pages leading
//! to the current one.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, Hitbox, HitboxBehavior,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, base, canvas, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    Text, TextColor, TextRole, TextWeight, astryx_values,
    focus::ControlFocus,
    link::{Decoration, paint_chrome_decoration},
};
use crate::{
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The type of a [`Breadcrumbs`] trail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BreadcrumbsVariant {
    /// Body text.
    #[default]
    Default,
    /// Smaller supporting text, the current page in the secondary color.
    Supporting,
}

astryx_values!(BreadcrumbsVariant { Default => "default", Supporting => "supporting" });

/// One page in a [`Breadcrumbs`] trail: a link with a URL, a button with
/// only a click handler, or plain text for the current page.
pub struct BreadcrumbItem {
    id: ElementId,
    label: SharedString,
    href: Option<SharedString>,
    on_click: Option<OnClick>,
    current: Option<bool>,
    start_icon: Option<AnyElement>,
}

// For `when` and `when_some` in a builder chain.
impl gpui::prelude::FluentBuilder for BreadcrumbItem {}

impl BreadcrumbItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            href: None,
            on_click: None,
            current: None,
            start_icon: None,
        }
    }

    /// The page's address, opened with the platform on a click.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Runs on a click, with or without a URL.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Marks the current page, drawn as plain text whatever its URL. Unset,
    /// the last item is the current page unless another is marked; `false`
    /// opts this one out.
    #[must_use]
    pub fn current(mut self, current: bool) -> Self {
        self.current = Some(current);
        self
    }

    /// An icon before the label.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self
    }
}

/// A breadcrumb trail, as Astryx's `Breadcrumbs`: its items in a wrapping
/// row, each after a separator (`/` by default). Items with a URL or click
/// handler are secondary-colored links, underlined on hover; the current
/// page is semibold. The trail is a navigation landmark named "Breadcrumb".
///
/// ```no_run
/// # use gpui_astryx::*;
/// Breadcrumbs::new("path")
///     .child(BreadcrumbItem::new("home", "Home").href("https://example.com"))
///     .child(BreadcrumbItem::new("projects", "Projects").href("https://example.com/projects"))
///     .child(BreadcrumbItem::new("project", "My project"));
/// ```
#[derive(IntoElement)]
pub struct Breadcrumbs {
    id: ElementId,
    items: Vec<BreadcrumbItem>,
    separator: Option<SharedString>,
    variant: BreadcrumbsVariant,
    label: Option<SharedString>,
}

impl Breadcrumbs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            separator: None,
            variant: BreadcrumbsVariant::default(),
            label: None,
        }
    }

    #[must_use]
    pub fn child(mut self, item: BreadcrumbItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn children(mut self, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// The text between items (`/` by default).
    #[must_use]
    pub fn separator(mut self, separator: impl Into<SharedString>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: BreadcrumbsVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The landmark's accessible name (Astryx's `@astryx.breadcrumbs.label`,
    /// "Breadcrumb", by default).
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for Breadcrumbs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let supporting = self.variant == BreadcrumbsVariant::Supporting;
        let role = if supporting {
            TextRole::Supporting
        } else {
            TextRole::Body
        };
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.breadcrumbs.label", &[]));
        let separator = self.separator.unwrap_or_else(|| "/".into());
        let link_color = c.text_secondary.hsla();
        let current_color = if supporting {
            c.text_secondary
        } else {
            c.text_primary
        }
        .hsla();
        let items = self.items.into_iter().enumerate().map(|(i, item)| {
            let current = item.current == Some(true);
            let action = !current && (item.href.is_some() || item.on_click.is_some());
            let label = item.label.clone();
            let content = |label_text: AnyElement, icon: Option<AnyElement>| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .when_some(icon, |this, icon| {
                        this.child(div().flex().flex_none().items_center().child(icon))
                    })
                    .child(label_text)
            };
            let body: AnyElement = if action {
                let focus = ControlFocus::new(&item.id, false, window, cx);
                let hitbox: Rc<RefCell<Option<Hitbox>>> = Rc::default();
                let label_hitbox = hitbox.clone();
                let text = Text::new(label.clone())
                    .role(role)
                    .color(TextColor::Inherit)
                    .overlay(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                let hovered = label_hitbox
                                    .borrow()
                                    .as_ref()
                                    .is_some_and(|hitbox| hitbox.is_hovered(window));
                                if hovered {
                                    paint_chrome_decoration(
                                        &label,
                                        bounds,
                                        Decoration::Underline,
                                        true,
                                        window,
                                    );
                                }
                            },
                        )
                        .absolute()
                        .inset_0()
                        .into_any_element(),
                    )
                    .into_any_element();
                let href = item.href.clone();
                let on_click = item.on_click.clone();
                base::Button::new(item.id.clone())
                    .track_focus(&focus.handle)
                    .relative()
                    .flex()
                    .items_center()
                    .py(px(t.space.s1))
                    .text_color(link_color)
                    .cursor(CursorStyle::PointingHand)
                    .when(href.is_some(), |this| this.role(Role::Link))
                    .accessibility_label(item.label.clone())
                    .on_click(move |event, window, cx| {
                        if let Some(on_click) = &on_click {
                            on_click(event, window, cx);
                        }
                        if let Some(href) = &href {
                            cx.open_url(href);
                        }
                    })
                    .child(content(text, item.start_icon))
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                *hitbox.borrow_mut() =
                                    Some(window.insert_hitbox(bounds, HitboxBehavior::Normal));
                            },
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .children(focus.ring(t, t.focus.outline_color, 0.0, 0.0))
                    .into_any_element()
            } else {
                let text = Text::new(label)
                    .role(role)
                    .weight(TextWeight::Semibold)
                    .color(TextColor::Inherit)
                    .into_any_element();
                content(text, item.start_icon)
                    .text_color(current_color)
                    .into_any_element()
            };
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .when(i > 0, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .py(px(t.space.s1))
                            .text_color(link_color)
                            .child(
                                Text::new(separator.clone())
                                    .role(role)
                                    .color(TextColor::Inherit),
                            ),
                    )
                })
                .child(body)
        });
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(label)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(t.space.s1))
                    .children(items),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_items_and_options() {
        let trail = Breadcrumbs::new("path")
            .separator(">")
            .variant(BreadcrumbsVariant::Supporting)
            .label("Path")
            .child(BreadcrumbItem::new("home", "Home").href("/"))
            .children([BreadcrumbItem::new("here", "Here").current(true)]);
        assert_eq!(trail.items.len(), 2);
        assert_eq!(trail.separator.as_deref(), Some(">"));
        assert_eq!(trail.variant, BreadcrumbsVariant::Supporting);
        assert_eq!(trail.items[1].current, Some(true));
        assert_eq!(trail.items[0].href.as_deref(), Some("/"));
    }
}
