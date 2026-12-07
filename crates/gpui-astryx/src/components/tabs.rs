//! Astryx's `TabList` and `Tab`: a strip of tabs with an underline under the
//! selected one.

use std::{any::type_name, rc::Rc, time::Instant};

use astryx_tokens::{Color, TypeStyle};
use gpui::{
    AnyElement, App, Bounds, ElementId, FocusHandle, Font, FontFeatures, FontStyle, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Refineable as _,
    RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, TextRun, Window, canvas, div, fill, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px, size,
};

use super::{
    ElementSize, astryx_values,
    focus::{ControlFocus, hover_group, is_focus_visible},
    icon::{Glyph, current_color_icon},
};
use crate::{
    AstryxStyled as _, container,
    theme::{ActiveTheme as _, ColorExt as _, FontStack, shadows},
};

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// The selected indicator's thickness, hard-coded in Astryx's `Tab.tsx`.
const INDICATOR_HEIGHT: f32 = 2.0;
/// How far the indicator hangs below its tab without a divider, Astryx's
/// fallback for `--_tab-indicator-bottom` in `Tab.tsx`.
const INDICATOR_DROP: f32 = 1.0;

/// How a [`TabList`] sizes its tabs, as in Astryx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabListLayout {
    /// Each tab hugs its label.
    #[default]
    Hug,
    /// The tabs share the list's width equally.
    Fill,
}

astryx_values!(TabListLayout { Hug => "hug", Fill => "fill" });

/// What a [`TabList`] does with tabs wider than itself, as Astryx's
/// `overflow`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabListOverflow {
    /// The component chooses; today it scrolls, as in Astryx.
    #[default]
    Auto,
    /// The tabs scroll sideways, fading out under the edges they overflow,
    /// with a button over each such edge that scrolls a page toward it.
    Scroll,
    /// No overflow handling: the tabs keep their widths and spill out.
    Visible,
}

astryx_values!(TabListOverflow { Auto => "auto", Scroll => "scroll", Visible => "visible" });

/// How far a scroll button moves the strip: this much of its width, Astryx's
/// `SCROLL_PAGE_RATIO`.
const SCROLL_PAGE: f32 = 0.8;

/// One tab of a [`TabList`]: a value, its label, and optional icons and
/// trailing content.
pub struct Tab {
    value: SharedString,
    label: SharedString,
    label_hidden: bool,
    icon: Option<AnyElement>,
    selected_icon: Option<AnyElement>,
    end_content: Option<AnyElement>,
    disabled: bool,
}

impl Tab {
    /// A tab; `value` is what [`TabList::on_change`] reports, `label` is
    /// shown on the tab and is its accessible name.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            label_hidden: false,
            icon: None,
            selected_icon: None,
            end_content: None,
            disabled: false,
        }
    }

    /// Drawn before the label in a box of the list's icon size (14, 16 or
    /// 18 pixels for `sm`, `md`, `lg`), centered.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Drawn instead of [`Tab::icon`] while the tab is selected.
    #[must_use]
    pub fn selected_icon(mut self, icon: impl IntoElement) -> Self {
        self.selected_icon = Some(icon.into_any_element());
        self
    }

    /// Drawn after the label, such as a [`Badge`](crate::Badge) count.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Draw only the icon and end content; the label stays the accessible
    /// name.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// A disabled tab cannot be picked, takes no keyboard focus and shows
    /// no hover; it looks like an unselected tab, as in Astryx.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// An Astryx tab list: a row of tabs, one selected and underlined, for
/// switching between views. It is one Tab stop; the arrow keys, Home and End
/// move between its tabs, and Enter or Space picks the focused one.
///
/// Controlled: `on_change` reports the value of the tab picked; store it and
/// pass it back through [`TabList::value`] on the next render. The underline
/// and label color then fade to the new tab over the theme's fast duration.
///
/// ```no_run
/// # use gpui_astryx::*;
/// TabList::new("sections")
///     .value("home")
///     .tab(Tab::new("home", "Home"))
///     .tab(Tab::new("settings", "Settings"))
///     .on_change(|value, _, _| println!("{value}"));
/// ```
#[derive(IntoElement)]
pub struct TabList {
    id: ElementId,
    label: SharedString,
    value: Option<SharedString>,
    tabs: Vec<Tab>,
    size: ElementSize,
    layout: TabListLayout,
    divider: bool,
    overflow: TabListOverflow,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl TabList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: "Tabs".into(),
            value: None,
            tabs: Vec::new(),
            size: ElementSize::default(),
            layout: TabListLayout::default(),
            divider: false,
            overflow: TabListOverflow::default(),
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Names the list for assistive technology; "Tabs" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The selected tab's value. With none, or a value no tab has, nothing
    /// is selected.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn tab(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }

    #[must_use]
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = Tab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    /// The tabs' height: the theme's element size.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn layout(mut self, layout: TabListLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Draw a border under the list, with the indicator sitting on it.
    #[must_use]
    pub fn divider(mut self, divider: bool) -> Self {
        self.divider = divider;
        self
    }

    /// What to do with tabs wider than the list; they scroll by default.
    /// A scrolling list keeps the selected tab, and a focused one, clear
    /// of the edge fades.
    #[must_use]
    pub fn overflow(mut self, overflow: TabListOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Called with the value of the tab picked, by reference so
    /// `cx.listener` fits. As in Astryx, picking the selected tab calls it
    /// too.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for TabList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a scrolling list keeps across frames.
#[derive(Default)]
struct Strip {
    handle: ScrollHandle,
    glide: Option<Glide>,
    /// The selection, strip width and selected tab's place the selected
    /// tab was last shown for: a new theme's font moves the tab, not the
    /// strip.
    revealed: Option<(Option<SharedString>, Pixels, Option<Bounds<Pixels>>)>,
    /// The tab that held focus last frame.
    focused: Option<usize>,
}

/// A scroll button's move, from one scroll position to another.
struct Glide {
    from: Pixels,
    to: Pixels,
    started: Instant,
}

impl Strip {
    /// Moves the strip for this frame: the glide in progress, then the tab
    /// to show after a focus move, a new selection, a new width or a
    /// selected tab that moved within the strip. Returns
    /// the edges the tabs overflow, and whether the strip has settled.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        now: Instant,
        (glide, ease): (f32, impl Fn(f32) -> f32),
        value: &Option<SharedString>,
        selected: Option<usize>,
        focused: Option<usize>,
        inset: Pixels,
        count: usize,
    ) -> ((bool, bool), bool) {
        let mut settled = true;
        if let Some(g) = &self.glide {
            let p = if glide > 0.0 {
                ((now - g.started).as_secs_f32() / glide).min(1.0)
            } else {
                1.0
            };
            let x = g.from + (g.to - g.from) * ease(p);
            self.handle.set_offset(point(-x, self.handle.offset().y));
            if p >= 1.0 {
                self.glide = None;
            } else {
                settled = false;
            }
        }
        // Measured from the last frame, which a new strip has not had.
        let width = self.handle.bounds().size.width;
        if self.handle.children_count() != count || (count > 0 && width <= px(0.0)) {
            return (overflow_edges(&self.handle), false);
        }
        if focused != self.focused {
            self.focused = focused;
            if let Some(ix) = focused {
                self.show(ix, inset);
            }
        }
        // Relative to the strip, so scrolling the page around it is no move.
        let origin = self.handle.bounds().origin;
        let shown = (
            value.clone(),
            width,
            selected
                .and_then(|ix| self.handle.bounds_for_item(ix))
                .map(|tab| Bounds::new(tab.origin - origin, tab.size)),
        );
        if self.revealed.as_ref() != Some(&shown) {
            self.revealed = Some(shown);
            if let Some(ix) = selected {
                self.show(ix, inset);
            }
        }
        (overflow_edges(&self.handle), settled)
    }

    /// Scrolls at once so the `ix`th tab shows `inset` clear of the strip's
    /// edges, as Astryx's `revealStop`; a tab too wide for that shows its
    /// start.
    fn show(&mut self, ix: usize, inset: Pixels) {
        let h = &self.handle;
        let (strip, offset) = (h.bounds(), h.offset());
        let Some(tab) = h.bounds_for_item(ix) else {
            return;
        };
        let past_end = tab.right() + offset.x - (strip.right() - inset);
        let past_start = tab.left() + offset.x - (strip.left() + inset);
        let delta = if tab.size.width > strip.size.width - inset * 2.0 {
            past_start
        } else if past_end > px(0.0) {
            past_end
        } else if past_start < px(0.0) {
            past_start
        } else {
            return;
        };
        let x = (offset.x - delta).clamp(-h.max_offset().x, px(0.0));
        h.set_offset(point(x, offset.y));
        self.glide = None;
    }

    /// Moves a page toward the end or the start: gliding over `Glide`'s
    /// duration, or at once under reduced motion, as CSS `scroll-behavior`.
    fn page(&mut self, toward_end: bool, now: Instant, at_once: bool) {
        let h = &self.handle;
        let at = -h.offset().x;
        // A press during a glide pages on from where the glide is going.
        let from = self.glide.as_ref().map_or(at, |g| g.to);
        let step = h.bounds().size.width * SCROLL_PAGE;
        let to =
            if toward_end { from + step } else { from - step }.clamp(px(0.0), h.max_offset().x);
        if at_once {
            h.set_offset(point(-to, h.offset().y));
            self.glide = None;
        } else {
            self.glide = Some(Glide {
                from: at,
                to,
                started: now,
            });
        }
    }
}

/// Whether tabs lie past the strip's start and past its end.
fn overflow_edges(h: &ScrollHandle) -> (bool, bool) {
    let at = -h.offset().x;
    (at > px(0.5), at < h.max_offset().x - px(0.5))
}

/// Astryx masks the strip's overflowing edges from transparent at its own
/// edge to opaque `fade` further in. GPUI cannot mask, but over one color
/// the same pixels come from painting that color on top, opaque at the
/// edge and clear `fade` in; the `bleed` past the edge is covered whole.
/// Each edge is one gradient quad: a gradient holds its first and last
/// colors outside its stops, which covers the bleed.
fn paint_fades(
    bounds: Bounds<Pixels>,
    (start, end): (bool, bool),
    (bleed, fade): (f32, f32),
    surface: Hsla,
    window: &mut Window,
) {
    let clear = Hsla { a: 0.0, ..surface };
    let width = bleed + fade;
    let solid = bleed / width;
    let band = |x: Pixels| Bounds::new(point(x, bounds.top()), size(px(width), bounds.size.height));
    if start {
        let ramp = linear_gradient(
            90.0,
            linear_color_stop(surface, solid),
            linear_color_stop(clear, 1.0),
        );
        window.paint_quad(fill(band(bounds.left()), ramp));
    }
    if end {
        let ramp = linear_gradient(
            90.0,
            linear_color_stop(clear, 0.0),
            linear_color_stop(surface, 1.0 - solid),
        );
        window.paint_quad(fill(band(bounds.right() - px(width)), ramp));
    }
}

/// What a list keeps across frames to fade its selection.
#[derive(Default)]
struct SelectionFade {
    /// The value it last drew selected, once it has drawn.
    shown: Option<Option<SharedString>>,
    fade: Option<Fade>,
}

struct Fade {
    /// The value selected before, whose underline fades out.
    previous: Option<SharedString>,
    started: Instant,
}

impl RenderOnce for TabList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let font = cx.theme().body_font().clone();
        let c = &t.color;
        let (element, icon_size) = match self.size {
            ElementSize::Sm => (t.size.element_sm, 14.0),
            ElementSize::Md => (t.size.element_md, 16.0),
            ElementSize::Lg => (t.size.element_lg, 18.0),
        };
        let radius = t.radius.element;
        let label_style = t.text.label;
        // A divider reserves a gap under the tabs; the indicator drops
        // through it onto the border, as Astryx's `--_tab-indicator-bottom`.
        let drop = if self.divider {
            t.space.s1 + t.size.border_width
        } else {
            INDICATOR_DROP
        };

        // Astryx fades the underline (its opacity and color together) and
        // the label color over the fast duration, under reduced motion too.
        let fade_id = ElementId::Name(format!("{}-fade", self.id).into());
        let fade = window.use_keyed_state(fade_id, cx, |_, _| SelectionFade::default());
        let now = cx.background_executor().now();
        let duration = t.motion.duration.fast.as_secs_f32();
        let ease = t.motion.ease.standard;
        let value = self.value.clone();
        let fading = fade.update(cx, |f, _| {
            if f.shown.as_ref() != Some(&value) {
                let old = f.shown.replace(value.clone());
                f.fade = old.map(|previous| Fade {
                    previous,
                    started: now,
                });
            }
            let progress = f.fade.as_ref().map(|fade| {
                if duration > 0.0 {
                    ((now - fade.started).as_secs_f32() / duration).min(1.0)
                } else {
                    1.0
                }
            });
            if progress.is_some_and(|p| p >= 1.0) {
                f.fade = None;
            }
            f.fade
                .as_ref()
                .zip(progress)
                .map(|(fade, p)| (fade.previous.clone(), ease.ease(p)))
        });
        if fading.is_some() {
            window.request_animation_frame();
        }

        let count = self.tabs.len();
        let fill = self.layout == TabListLayout::Fill;
        let ids: Vec<ElementId> = self
            .tabs
            .iter()
            .map(|tab| ElementId::Name(format!("{}-{}", self.id, tab.value).into()))
            .collect();
        let handles: Vec<FocusHandle> = ids
            .iter()
            .map(|id| tab_focus(&self.id, id, window, cx))
            .collect();
        let rings: Vec<bool> = self
            .tabs
            .iter()
            .zip(&handles)
            .map(|(tab, handle)| !tab.disabled && is_focus_visible(handle, window))
            .collect();

        // A scrolling strip clips at its own box, on both axes, which would
        // cut the focus ring and the indicator under the tabs: the strip
        // pads out by their reach and takes it straight back with a
        // negative margin (Astryx's `--_tab-strip-bleed`). The ring's
        // share is taken only while a ring shows; the indicator's always.
        let scrolls = self.overflow != TabListOverflow::Visible;
        let bleed = if scrolls && rings.contains(&true) {
            t.focus.outline_width + t.focus.outline_offset
        } else {
            0.0
        };
        let bleed_bottom = bleed.max(drop);
        let fade_width = t.space.s8;
        let strip = scrolls.then(|| {
            let id = ElementId::Name(format!("{}-strip", self.id).into());
            window.use_keyed_state(id, cx, |_, _| Strip::default())
        });
        let edges = match &strip {
            Some(strip) => {
                let selected = self
                    .tabs
                    .iter()
                    .position(|tab| self.value.as_ref() == Some(&tab.value));
                let focused = handles.iter().position(|handle| handle.is_focused(window));
                // CSS leaves a smooth scroll's length to the browser; the
                // theme's medium duration stands in for it.
                let glide = (t.motion.duration.medium.as_secs_f32(), |p| ease.ease(p));
                let inset = px(bleed + fade_width);
                let (edges, settled) = strip.update(cx, |strip, _| {
                    strip.step(now, glide, &value, selected, focused, inset, count)
                });
                if !settled {
                    window.request_animation_frame();
                }
                edges
            }
            None => (false, false),
        };
        let handle = strip.as_ref().map(|strip| strip.read(cx).handle.clone());
        let surface = container::surface(cx).unwrap_or(c.background_body.hsla());
        let icons = &cx.theme().astryx().icons;

        let tabs: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .zip(ids)
            .zip(handles.into_iter().zip(rings))
            .enumerate()
            .map(|(i, ((tab, id), (handle, ring)))| {
                let is_selected = self.value.as_ref() == Some(&tab.value);
                // How selected the tab looks, 0 to 1, while the fade runs.
                let shown = match &fading {
                    Some((_, p)) if is_selected => *p,
                    Some((Some(previous), p)) if *previous == tab.value => 1.0 - p,
                    _ => f32::from(u8::from(is_selected)),
                };
                let focus = ControlFocus {
                    visible: ring,
                    handle,
                };
                let weight = if is_selected {
                    t.font.weight.semibold
                } else {
                    t.font.weight.normal
                };
                let on_change = self.on_change.clone();
                let group = hover_group("tab", &id);
                let icon = if is_selected {
                    tab.selected_icon.or(tab.icon)
                } else {
                    tab.icon
                };
                let label = (!tab.label_hidden && !tab.label.is_empty()).then(|| {
                    // Astryx sizes the label by a hidden semibold copy, so
                    // selecting a tab does not change its width, and centers
                    // the text in it. The cell takes the wider weight's exact
                    // advance; the text is offset by exact advances too, as
                    // GPUI rounds a text element's width up to a pixel.
                    let width_at = |w| advance(&tab.label, &font, label_style, w, window);
                    let shown = width_at(weight);
                    let cell = width_at(t.font.weight.normal).max(width_at(t.font.weight.semibold));
                    div()
                        .w(px(cell))
                        .pl(px((cell - shown) / 2.0))
                        .child(tab.label.clone())
                });
                let value = tab.value;
                gpui::base::Tab::new(id.clone())
                    .selected(is_selected)
                    .disabled(tab.disabled)
                    .accessibility_label(tab.label)
                    .set_position(i + 1, count)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(t.space.s1))
                    .px(px(t.space.s3))
                    .min_h(px(element))
                    .rounded(px(radius))
                    .whitespace_nowrap()
                    .type_style(&TypeStyle {
                        weight,
                        ..label_style
                    })
                    .text_color(c.text_secondary.mix(c.text_primary, shown).hsla())
                    .map(|this| {
                        if fill {
                            this.flex_1()
                        } else {
                            this.flex_shrink_0()
                        }
                    })
                    .when(!tab.disabled, |this| {
                        this.group(group.clone()).cursor_pointer()
                    })
                    .when_some(on_change, |this, on_change| {
                        this.on_click(move |_, window, cx| on_change(&value, window, cx))
                    })
                    .when_some(icon, |this, icon| {
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(icon_size))
                                .child(icon),
                        )
                    })
                    .children(label)
                    .when_some(tab.end_content, |this, end| {
                        this.child(div().flex().flex_none().items_center().child(end))
                    })
                    // The hover and pressed overlays sit over the label, as
                    // Astryx's positioned layer paints over it.
                    .when(!tab.disabled, |this| {
                        let (hover, pressed) = (c.overlay_hover, c.overlay_pressed);
                        this.child(
                            div()
                                .id(ElementId::Name(format!("{id}-overlay").into()))
                                .absolute()
                                .inset_0()
                                .rounded(px(radius))
                                .group_hover(group.clone(), move |s| s.bg(hover.hsla()))
                                .group_active(group, move |s| s.bg(pressed.hsla())),
                        )
                    })
                    .when(shown > 0.0, |this| {
                        this.child(indicator(c.accent, shown, drop, t.space.s3, t.radius.full))
                    })
                    .children(focus.ring(t, t.focus.outline_color, radius, 0.0))
                    .into_any_element()
            })
            .collect();

        let style = self.style;
        div()
            .relative()
            .flex()
            .items_stretch()
            .max_w_full()
            .min_w_0()
            .font_stack(&font)
            .when(fill, |this| this.w_full())
            // CSS paints a box's border under its content and GPUI over it,
            // so the divider is a layer of its own under the tabs, where the
            // selected tab's indicator covers it. The padding makes room for
            // the gap above the border and the border itself.
            .when(self.divider, |this| {
                this.pb(px(drop)).child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_b(px(t.size.border_width))
                        .border_color(c.border.hsla()),
                )
            })
            .child(
                gpui::base::Tabs::new(self.id)
                    .aria_label(self.label)
                    .flex()
                    .items_stretch()
                    .self_start()
                    .gap(px(t.space.s0_5))
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .min_w_0()
                    .when_some(handle.clone(), |this, handle| {
                        this.overflow_x_scroll()
                            .track_scroll(&handle)
                            .px(px(bleed))
                            .mx(px(-bleed))
                            .pt(px(bleed))
                            .mt(px(-bleed))
                            .pb(px(bleed_bottom))
                            .mb(px(-bleed_bottom))
                    })
                    .children(tabs),
            )
            .when_some(handle.zip(strip), |this, (handle, strip)| {
                // Over the tabs and their indicator; with a divider, not
                // over the border, which Astryx draws outside the strip.
                let bottom = if self.divider {
                    t.size.border_width
                } else {
                    -INDICATOR_DROP
                };
                let button = |toward_end: bool| {
                    let glyph = if toward_end {
                        Glyph::ChevronRight
                    } else {
                        Glyph::ChevronLeft
                    };
                    let strip = strip.clone();
                    let (rest, hover) = (c.text_secondary.hsla(), c.text_primary.hsla());
                    div()
                        .id(if toward_end {
                            "scroll-end"
                        } else {
                            "scroll-start"
                        })
                        .occlude()
                        .absolute()
                        .top_0()
                        .map(|this| {
                            if toward_end {
                                this.right_0()
                            } else {
                                this.left_0()
                            }
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(element))
                        .rounded(px(t.radius.full))
                        // Opaque, over the tabs it scrolls.
                        .bg(c.background_popover.hsla())
                        .shadow(shadows(t.shadow.low))
                        .text_color(rest)
                        .hover(move |s| s.text_color(hover))
                        .cursor_pointer()
                        .child(current_color_icon(glyph.of(icons), 16.0, 0.0))
                        .on_click(move |_, _, cx| {
                            let now = cx.background_executor().now();
                            let at_once = cx.reduce_motion();
                            strip.update(cx, |strip, cx| {
                                strip.page(toward_end, now, at_once);
                                cx.notify();
                            });
                        })
                };
                this.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            // The edges are measured again now that the strip is
                            // laid out; buttons drawn for other edges are redrawn.
                            let now = overflow_edges(&handle);
                            if now != edges {
                                window.refresh();
                            }
                            paint_fades(bounds, now, (bleed, fade_width), surface, window);
                        },
                    )
                    .absolute()
                    .top_0()
                    .bottom(px(bottom))
                    .left(px(-bleed))
                    .right(px(-bleed)),
                )
                .when(edges.0, |this| this.child(button(false)))
                .when(edges.1, |this| this.child(button(true)))
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

/// The focus handle `gpui-base` gives the tab `tab` of the list `list`, read
/// here to draw the focus outline. The tab keys it by its id where it
/// renders: GPUI renders each component under its type name, so that is
/// inside `Tabs`, then the list's element, then `Tab`.
fn tab_focus(list: &ElementId, tab: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    let scope = |name: &'static str| ElementId::from(SharedString::new_static(name));
    window
        .with_id(scope(type_name::<gpui::base::Tabs>()), |window| {
            window.with_id(list.clone(), |window| {
                window.with_id(scope(type_name::<gpui::base::Tab>()), |window| {
                    window
                        .use_keyed_state(tab.clone(), cx, |_, cx| cx.focus_handle().tab_stop(false))
                })
            })
        })
        .read(cx)
        .clone()
}

/// The underline of a selected tab, `shown` of the way faded in: Astryx
/// fades its opacity and its color from transparent together.
fn indicator(accent: Color, shown: f32, drop: f32, inset: f32, radius: f32) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(-drop))
        .left(px(inset))
        .right(px(inset))
        .h(px(INDICATOR_HEIGHT))
        .rounded(px(radius))
        .bg(accent.with_alpha_factor(shown * shown).hsla())
}

/// `text`'s advance in the body font at `style`'s size and `weight`, before
/// GPUI rounds a text element's width up to a whole pixel.
fn advance(
    text: &SharedString,
    font: &FontStack,
    style: TypeStyle,
    weight: f32,
    window: &Window,
) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: Font {
            family: font.family.clone(),
            features: FontFeatures::default(),
            fallbacks: Some(font.fallbacks.clone()),
            weight: FontWeight(weight),
            style: FontStyle::Normal,
        },
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .layout_line(text.as_ref(), px(style.size), &[run], None)
            .width,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_list_builder() {
        let list = TabList::new("sections")
            .label("Sections")
            .value("b")
            .tab(Tab::new("a", "A").icon(div()).selected_icon(div()))
            .tabs([Tab::new("b", "B")
                .label_hidden(true)
                .end_content(div())
                .disabled(true)])
            .size(ElementSize::Lg)
            .layout(TabListLayout::Fill)
            .divider(true)
            .overflow(TabListOverflow::Scroll)
            .on_change(|_, _, _| {});
        assert_eq!(list.label.as_ref(), "Sections");
        assert_eq!(list.value.as_deref(), Some("b"));
        assert_eq!(list.tabs.len(), 2);
        assert!(list.tabs[0].icon.is_some() && list.tabs[0].selected_icon.is_some());
        assert!(list.tabs[1].label_hidden && list.tabs[1].disabled);
        assert!(list.tabs[1].end_content.is_some());
        assert_eq!(list.size, ElementSize::Lg);
        assert_eq!(list.layout, TabListLayout::Fill);
        assert!(list.divider);
        assert_eq!(list.overflow, TabListOverflow::Scroll);
        assert_eq!(TabList::new("x").overflow, TabListOverflow::Auto);
        assert!(list.on_change.is_some());
    }
}
