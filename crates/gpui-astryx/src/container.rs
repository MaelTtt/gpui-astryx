//! The padding and corners a container shares with its children.
//!
//! Astryx's padded containers (Card, Section, Dialog) publish their padding
//! as `--container-padding-*` custom properties, and their corners to a
//! first or last child that reads them as `--container-corner-*`, so a List
//! or Table can reach into the padding (`edge="outset"`, `"bleed"`). GPUI
//! has no custom properties: a container wraps each child in [`publish`],
//! and a component reads [`current`] while it renders.
//!
//! A component that paints a surface publishes its color the same way
//! ([`publish_surface`], read with [`surface`]), for what has to paint the
//! color under it, such as a scrolling strip's edge fade.

use std::cell::RefCell;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, Pixels, Window,
};

/// What a container shares with one child, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Container {
    /// The container's padding: top, right, bottom, left.
    pub padding: [f32; 4],
    /// The container's corners as a full-bleed child takes them: top-left,
    /// top-right, bottom-right, bottom-left. The top corners go only to the
    /// container's first child and the bottom ones to its last.
    pub corners: [f32; 4],
}

#[derive(Default)]
struct ContainerScope {
    stack: RefCell<Vec<Container>>,
    surfaces: RefCell<Vec<Hsla>>,
}

impl gpui::Global for ContainerScope {}

/// The innermost container around the component rendering now.
pub(crate) fn current(cx: &App) -> Option<Container> {
    cx.try_global::<ContainerScope>()
        .and_then(|scope| scope.stack.borrow().last().copied())
}

/// The opaque color of the innermost surface around the component
/// rendering now, or `None` on the page itself.
pub(crate) fn surface(cx: &App) -> Option<Hsla> {
    cx.try_global::<ContainerScope>()
        .and_then(|scope| scope.surfaces.borrow().last().copied())
}

/// Wraps `child` so the components in it read `container` while they
/// render. It adds no layout node.
pub(crate) fn publish(container: Container, child: impl IntoElement) -> AnyElement {
    Published {
        shared: Shared::Container(container),
        child: child.into_any_element(),
    }
    .into_any_element()
}

/// Wraps `child` so the components in it read `color` as the [`surface`]
/// they sit on. It adds no layout node.
pub(crate) fn publish_surface(color: Hsla, child: impl IntoElement) -> AnyElement {
    Published {
        shared: Shared::Surface(color),
        child: child.into_any_element(),
    }
    .into_any_element()
}

enum Shared {
    Container(Container),
    Surface(Hsla),
}

struct Published {
    shared: Shared,
    child: AnyElement,
}

impl Element for Published {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    // GPUI renders a component while laying out its element, so the
    // container needs to be current only then.
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let scope = cx.default_global::<ContainerScope>();
        match self.shared {
            Shared::Container(container) => scope.stack.borrow_mut().push(container),
            Shared::Surface(color) => scope.surfaces.borrow_mut().push(color),
        }
        let layout_id = self.child.request_layout(window, cx);
        let scope = cx.global::<ContainerScope>();
        match self.shared {
            Shared::Container(_) => scope.stack.borrow_mut().pop(),
            Shared::Surface(_) => scope
                .surfaces
                .borrow_mut()
                .pop()
                .map(|_| Container::default()),
        };
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
