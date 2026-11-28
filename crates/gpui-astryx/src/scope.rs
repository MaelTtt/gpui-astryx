//! Tokens a theme scopes to one component's subtree.
//!
//! Astryx themes restyle descendants by setting CSS custom properties on a
//! component (a card variant's `--color-text-primary`). GPUI has no custom
//! properties, so a component wraps its element in [`ScopedTokens`], which
//! makes [`ActiveTheme::tokens`](crate::ActiveTheme::tokens) return the
//! overridden tokens while its subtree lays out and paints.

use std::{cell::RefCell, collections::HashMap};

use astryx_tokens::{Component, Tokens};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

#[derive(Default)]
pub(crate) struct TokenScope {
    stack: RefCell<Vec<&'static Tokens>>,
    /// Scoped token sets by base tokens, component and the component rules
    /// that apply. Themes and their rules are static, so the set of distinct
    /// scopes is small and bounded; each is leaked once and reused.
    cache: RefCell<HashMap<(usize, Component, u64), Option<&'static Tokens>>>,
}

impl gpui::Global for TokenScope {}

pub(crate) fn init(cx: &mut App) {
    cx.set_global(TokenScope::default());
}

/// The innermost scoped tokens, if a component scoped any.
pub(crate) fn current(cx: &App) -> Option<&'static Tokens> {
    cx.try_global::<TokenScope>()
        .and_then(|scope| scope.stack.borrow().last().copied())
}

/// The tokens inside `component` with `props`: `base` with the token
/// overrides the theme scopes to it, or `None` when it scopes none.
pub(crate) fn scoped_tokens(
    base: &'static Tokens,
    component: Component,
    props: &[(&str, &str)],
    cx: &App,
) -> Option<&'static Tokens> {
    let style = base.component(component, props);
    let key = (
        core::ptr::from_ref(base) as usize,
        component,
        style.applying(),
    );
    *cx.global::<TokenScope>()
        .cache
        .borrow_mut()
        .entry(key)
        .or_insert_with(|| {
            style
                .scoped_tokens(base)
                .map(|tokens| &*Box::leak(Box::new(tokens)))
        })
}

/// Wraps `element` so its subtree reads `tokens`, or returns it as is.
pub(crate) fn scope(tokens: Option<&'static Tokens>, element: impl IntoElement) -> AnyElement {
    match tokens {
        Some(tokens) => ScopedTokens {
            tokens,
            child: element.into_any_element(),
        }
        .into_any_element(),
        None => element.into_any_element(),
    }
}

/// An element whose subtree reads scoped tokens. It adds no layout node.
pub(crate) struct ScopedTokens {
    tokens: &'static Tokens,
    child: AnyElement,
}

impl Element for ScopedTokens {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let tokens = self.tokens;
        let child = &mut self.child;
        cx.global::<TokenScope>().stack.borrow_mut().push(tokens);
        let layout_id = child.request_layout(window, cx);
        cx.global::<TokenScope>().stack.borrow_mut().pop();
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
        let tokens = self.tokens;
        let child = &mut self.child;
        cx.global::<TokenScope>().stack.borrow_mut().push(tokens);
        child.prepaint(window, cx);
        cx.global::<TokenScope>().stack.borrow_mut().pop();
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
        let tokens = self.tokens;
        let child = &mut self.child;
        cx.global::<TokenScope>().stack.borrow_mut().push(tokens);
        child.paint(window, cx);
        cx.global::<TokenScope>().stack.borrow_mut().pop();
    }
}
