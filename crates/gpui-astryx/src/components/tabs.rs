//! Astryx's `TabList` and `Tab`: a strip of tabs with an underline under the
//! selected one.

use std::{any::type_name, rc::Rc, time::Instant};

use astryx_tokens::{Color, TypeStyle};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, Font, FontFeatures, FontStyle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Refineable as _, RenderOnce,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, TextRun, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    ElementSize, astryx_values,
    focus::{ControlFocus, hover_group, is_focus_visible},
};
use crate::{
    AstryxStyled as _,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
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
    label: Option<SharedString>,
    value: Option<SharedString>,
    tabs: Vec<Tab>,
    size: ElementSize,
    layout: TabListLayout,
    divider: bool,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl TabList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            value: None,
            tabs: Vec::new(),
            size: ElementSize::default(),
            layout: TabListLayout::default(),
            divider: false,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Names the list for assistive technology; Astryx's
    /// `@astryx.tabList.label`, "Tabs", by default (see [`crate::i18n`]).
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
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
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.tabList.label", &[]));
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
        let tabs: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(i, tab)| {
                let is_selected = self.value.as_ref() == Some(&tab.value);
                // How selected the tab looks, 0 to 1, while the fade runs.
                let shown = match &fading {
                    Some((_, p)) if is_selected => *p,
                    Some((Some(previous), p)) if *previous == tab.value => 1.0 - p,
                    _ => f32::from(u8::from(is_selected)),
                };
                let id = ElementId::Name(format!("{}-{}", self.id, tab.value).into());
                let handle = tab_focus(&self.id, &id, window, cx);
                let focus = ControlFocus {
                    visible: !tab.disabled && is_focus_visible(&handle, window),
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
                    .aria_label(label)
                    .flex()
                    .items_stretch()
                    .self_start()
                    .gap(px(t.space.s0_5))
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .min_w_0()
                    .children(tabs),
            )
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
            .on_change(|_, _, _| {});
        assert_eq!(list.label.as_deref(), Some("Sections"));
        assert_eq!(list.value.as_deref(), Some("b"));
        assert_eq!(list.tabs.len(), 2);
        assert!(list.tabs[0].icon.is_some() && list.tabs[0].selected_icon.is_some());
        assert!(list.tabs[1].label_hidden && list.tabs[1].disabled);
        assert!(list.tabs[1].end_content.is_some());
        assert_eq!(list.size, ElementSize::Lg);
        assert_eq!(list.layout, TabListLayout::Fill);
        assert!(list.divider);
        assert!(list.on_change.is_some());
    }
}
