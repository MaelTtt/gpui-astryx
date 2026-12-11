//! Tokens a theme scopes to one component's subtree.
//!
//! Astryx themes restyle descendants by setting CSS custom properties on a
//! component (a card variant's `--color-text-primary`). GPUI has no custom
//! properties, so a component wraps its element in [`ScopedTokens`], which
//! makes [`ActiveTheme::tokens`](crate::ActiveTheme::tokens) return the
//! overridden tokens while its subtree lays out and paints.

use std::{cell::RefCell, collections::HashMap};

use astryx_tokens::{Color, Component, Tokens};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, Pixels, TextStyleRefinement, Window,
};

#[derive(Default)]
pub(crate) struct TokenScope {
    stack: RefCell<Vec<&'static Tokens>>,
    /// Scoped token sets by base tokens, component and the component rules
    /// that apply. Themes and their rules are static, so the set of distinct
    /// scopes is small and bounded; each is leaked once and reused.
    cache: RefCell<HashMap<(usize, Component, u64), Option<&'static Tokens>>>,
    /// Token sets with their `--color-text-primary` restated, by base tokens
    /// and color, leaked once each like `cache`.
    restated: RefCell<HashMap<(usize, Color), &'static Tokens>>,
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

/// `base` with `--color-text-primary` restated as `color`, as a component
/// that sets the property on its subtree, so text there follows it.
pub(crate) fn with_text_primary(base: &'static Tokens, color: Color, cx: &App) -> &'static Tokens {
    if base.color.text_primary == color {
        return base;
    }
    cx.global::<TokenScope>()
        .restated
        .borrow_mut()
        .entry((core::ptr::from_ref(base) as usize, color))
        .or_insert_with(|| {
            let mut tokens = *base;
            tokens.color.text_primary = color;
            Box::leak(Box::new(tokens))
        })
}

/// Wraps `element` so its subtree reads `tokens`, or returns it as is.
pub(crate) fn scope(tokens: Option<&'static Tokens>, element: impl IntoElement) -> AnyElement {
    match tokens {
        Some(tokens) => ScopedTokens {
            tokens,
            color: None,
            child: element.into_any_element(),
        }
        .into_any_element(),
        None => element.into_any_element(),
    }
}

/// Wraps `element` so its subtree reads `tokens` and inherits `color` as
/// its text color.
pub(crate) fn scope_with_color(
    tokens: &'static Tokens,
    color: Hsla,
    element: impl IntoElement,
) -> AnyElement {
    ScopedTokens {
        tokens,
        color: Some(color),
        child: element.into_any_element(),
    }
    .into_any_element()
}

/// An element whose subtree reads scoped tokens. It adds no layout node.
pub(crate) struct ScopedTokens {
    tokens: &'static Tokens,
    /// The text color the subtree inherits, if the scope sets one.
    color: Option<Hsla>,
    child: AnyElement,
}

impl ScopedTokens {
    /// Runs `f` with the scope's tokens current and its text color set.
    fn within<R>(
        &self,
        window: &mut Window,
        cx: &mut App,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        cx.global::<TokenScope>()
            .stack
            .borrow_mut()
            .push(self.tokens);
        let style = self.color.map(|color| TextStyleRefinement {
            color: Some(color),
            ..TextStyleRefinement::default()
        });
        let out = window.with_text_style(style, |window| f(window, cx));
        cx.global::<TokenScope>().stack.borrow_mut().pop();
        out
    }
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
        let mut child = std::mem::replace(&mut self.child, gpui::Empty.into_any_element());
        let layout_id = self.within(window, cx, |window, cx| child.request_layout(window, cx));
        self.child = child;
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
        let mut child = std::mem::replace(&mut self.child, gpui::Empty.into_any_element());
        self.within(window, cx, |window, cx| child.prepaint(window, cx));
        self.child = child;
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
        let mut child = std::mem::replace(&mut self.child, gpui::Empty.into_any_element());
        self.within(window, cx, |window, cx| child.paint(window, cx));
        self.child = child;
    }
}
