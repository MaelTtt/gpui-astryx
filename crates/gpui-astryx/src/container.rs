//! The padding and corners a container shares with its children.
//!
//! Astryx's padded containers (Card, Section, Dialog) publish their padding
//! as `--container-padding-*` custom properties, and their corners to a
//! first or last child that reads them as `--container-corner-*`, so a List
//! or Table can reach into the padding (`edge="outset"`, `"bleed"`). GPUI
//! has no custom properties: a container wraps each child in [`publish`],
//! and a component reads [`current`] while it renders.

use std::cell::RefCell;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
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
}

impl gpui::Global for ContainerScope {}

/// The innermost container around the component rendering now.
pub(crate) fn current(cx: &App) -> Option<Container> {
    cx.try_global::<ContainerScope>()
        .and_then(|scope| scope.stack.borrow().last().copied())
}

/// Wraps `child` so the components in it read `container` while they
/// render. It adds no layout node.
pub(crate) fn publish(container: Container, child: impl IntoElement) -> AnyElement {
    Published {
        container,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct Published {
    container: Container,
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
        cx.default_global::<ContainerScope>()
            .stack
            .borrow_mut()
            .push(self.container);
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<ContainerScope>().stack.borrow_mut().pop();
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
