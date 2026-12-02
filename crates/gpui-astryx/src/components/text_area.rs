use astryx_tokens::{Component, Property, TypeStyle};
use gpui::{
    App, Edges, ElementId, Focusable as _, Font, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _,
    TextRun, Window,
    base::input::{IndentInline, OutdentInline, Paste, Textarea, TextareaState},
    div,
    prelude::FluentBuilder as _,
    px,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    ElementSize,
    focus::hover_group,
    icon::{Glyph, icon},
    text_field::{
        ChangeHandler, EditorSlot, FieldFrame, FieldProps, FocusChangeHandler, Handlers, Sync,
        editor_style, field_setters, shows_focus, status_icon,
    },
};
use crate::{
    AstryxStyled as _,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
};

/// An Astryx text area: a label and an optional description above a
/// multi-line text field, with an optional status under it and an optional
/// character counter in it.
///
/// Controlled: `on_change` reports the text after each edit; store it and
/// pass it back through [`TextArea::value`] on the next render. Editing,
/// selection, clipboard and IME come from `gpui-base`'s input engine.
#[derive(IntoElement)]
pub struct TextArea {
    field: FieldProps,
    rows: usize,
    max_length: Option<usize>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    on_paste: Option<ChangeHandler>,
}

impl TextArea {
    /// A text area; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            rows: 3,
            max_length: None,
            on_focus: None,
            on_blur: None,
            on_paste: None,
        }
    }

    /// The visible text rows, which set the field's height. Defaults to 3.
    #[must_use]
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Show a `count/limit` counter in the field, in user-perceived
    /// characters (an emoji counts as one). Past the limit the counter turns
    /// to the error color with a warning icon; the text is not cut, so
    /// validate in `on_change`.
    #[must_use]
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Called when the field gains focus.
    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(std::rc::Rc::new(handler));
        self
    }

    /// Called when the field loses focus.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(std::rc::Rc::new(handler));
        self
    }

    /// Called with the clipboard's text when the user pastes into the
    /// field, before it is inserted; not while the field is disabled. The
    /// paste still goes ahead, and [`on_change`](Self::on_change) reports
    /// the result.
    #[must_use]
    pub fn on_paste(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_paste = Some(std::rc::Rc::new(handler));
        self
    }
}

field_setters!(TextArea);
/// gpui-base's `RIGHT_MARGIN`: the room its multi-line layout leaves after
/// the longest wrapped line.
const ENGINE_WRAP_MARGIN: f32 = 10.0;

/// Move focus as Tab and Shift-Tab do: through gpui-base's window root,
/// which keeps focus inside an open dialog, or straight on without one.
fn tab_away(forward: bool, window: &mut Window, cx: &mut App) {
    let name = if forward {
        "root::Tab"
    } else {
        "root::TabPrev"
    };
    match cx.build_action(name, None) {
        Ok(action) if window.root::<gpui::base::Root>().flatten().is_some() => {
            window.dispatch_action(action, cx);
        }
        _ if forward => window.focus_next(cx),
        _ => window.focus_prev(cx),
    }
}

/// The width `text` paints at. A GPUI text box rounds its width up to whole
/// pixels, which moves end-aligned text off the place Chrome draws it.
fn line_width(
    text: &SharedString,
    stack: &FontStack,
    style: &TypeStyle,
    weight: f32,
    window: &Window,
) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: Font {
            fallbacks: Some(stack.fallbacks.clone()),
            weight: FontWeight(weight),
            ..gpui::font(stack.family.clone())
        },
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), px(style.size), &[run], None)
        .width
}

impl RenderOnce for TextArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let f = &self.field;
        let props = f.theme_props();
        let scoped = scoped_tokens(base, Component::TextArea, &props, cx);
        let t = scoped.unwrap_or(base);
        let s = &t.space;
        let icons = &cx.theme().astryx().icons;
        let themed = base.component(Component::TextArea, &props);
        let status = f.status_type();

        // The <textarea> carries its own padding, with room for the status
        // icon at its end and the counter under its text. A theme's inline
        // padding replaces the textarea's (Astryx's `derivedVarRegistry`:
        // `--_textarea-inline-padding`), which the overlays line up with.
        let pad_block = match f.size {
            ElementSize::Sm | ElementSize::Md => s.s1,
            ElementSize::Lg => s.s2,
        };
        let [pad_start, pad_inline] = themed.pair(Property::PaddingInline).unwrap_or([s.s2; 2]);
        let pad_end = pad_inline + if status.is_some() { s.s6 } else { 0.0 };
        let pad_bottom = if self.max_length.is_some() {
            s.s7
        } else {
            pad_block
        };
        let text_height = self.rows as f32 * t.text.body.line_height() + pad_block + pad_bottom;
        // The engine keeps a margin clear at the end of every wrapped line,
        // which a <textarea> does not: it comes out of the end padding, and
        // the engine's box reaches past a narrower padding.
        let engine_pad_end = (pad_end - ENGINE_WRAP_MARGIN).max(0.0);
        let overhang = (ENGINE_WRAP_MARGIN - pad_end).max(0.0);

        let traits = f.traits;
        let slot = window.use_keyed_state(f.id.clone(), cx, move |window, cx| {
            EditorSlot::<TextareaState>::new(traits, window, cx)
        });
        let sync = Sync {
            config: f.engine_config(false, self.rows),
            style: editor_style(t),
            paddings: Edges {
                top: px(pad_block),
                right: px(engine_pad_end),
                bottom: px(pad_bottom),
                left: px(pad_start),
            },
            value: f.value.clone(),
            handlers: Handlers {
                change: f.on_change.clone(),
                enter: None,
                focus: self.on_focus.clone(),
                blur: self.on_blur.clone(),
            },
            traits,
            autofocus: f.autofocus,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let editor = slot.read(cx).editor.clone();

        let focus = editor.read(cx).focus_handle(cx);
        let disabled = f.disabled;
        let frame = FieldFrame::new(
            t,
            &themed,
            status,
            shows_focus(&focus, disabled, window),
            disabled,
        );
        let border_width = frame.border_width;
        // Astryx zeroes the wrapper's own padding; a theme's other padding
        // on `text-area` still lands on it, around the <textarea>.
        let [wrap_top, wrap_end, wrap_bottom, wrap_start] =
            themed.edges(Property::Padding).unwrap_or_default();
        let [wrap_top, wrap_bottom] = themed
            .pair(Property::PaddingBlock)
            .unwrap_or([wrap_top, wrap_bottom]);
        let weight = t.font.weight.normal;
        let counter = self.max_length.map(|limit| {
            let count = f.value.graphemes(true).count();
            let label = translate(
                cx,
                "@astryx.textArea.counter",
                &[("count", count.into()), ("limit", limit.into())],
            );
            let width = line_width(
                &label,
                cx.theme().body_font(),
                &t.text.supporting,
                weight,
                window,
            );
            (label, width, count > limit)
        });
        let group = hover_group("text-area", &f.id);

        let control = div()
            .id(f.id.clone())
            .group(group.clone())
            .relative()
            .pt(px(border_width + wrap_top))
            .pb(px(border_width + wrap_bottom))
            .pl(px(border_width + wrap_start))
            .pr(px(border_width + wrap_end))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_primary.hsla())
            .child(frame.render(t, group))
            .child(
                div()
                    .h(px(text_height))
                    .mr(px(-overhang))
                    .child(Textarea::new(&editor)),
            )
            // Overlays sit in the wrapper's padding box, at the text's
            // inline inset; the status icon is size `md`, 1.25rem.
            .when_some(status, |this, status| {
                this.child(
                    div()
                        .absolute()
                        .top(px(border_width + s.s2))
                        .right(px(border_width + pad_inline))
                        .flex()
                        .items_center()
                        .child(status_icon(status, t, icons, 20.0, disabled)),
                )
            })
            .when_some(counter, |this, (label, width, over)| {
                let color = if over {
                    t.color.text_error
                } else {
                    t.color.text_secondary
                };
                this.child(
                    div()
                        .absolute()
                        .bottom(px(border_width + s.s1))
                        .right(px(border_width + pad_inline))
                        .flex()
                        .items_center()
                        .gap(px(s.s1))
                        .type_style(&t.text.supporting)
                        .font_weight(FontWeight(weight))
                        .text_color(color.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        // Icon size `sm`, 1rem, in the counter's color: a
                        // cue past the limit that is not color alone.
                        .when(over, |this| {
                            this.child(icon(Glyph::Warning.of(icons), 16.0, color.hsla()))
                        })
                        .child(div().w(width).whitespace_nowrap().child(label)),
                )
            })
            // A <textarea> leaves Tab to focus navigation, where the engine
            // would indent; the capture phase reaches it first.
            .capture_action(|_: &IndentInline, window, cx| {
                cx.stop_propagation();
                tab_away(true, window, cx);
            })
            .capture_action(|_: &OutdentInline, window, cx| {
                cx.stop_propagation();
                tab_away(false, window, cx);
            })
            .when_some(
                self.on_paste.clone().filter(|_| !disabled),
                |this, handler| {
                    this.capture_action(move |_: &Paste, window, cx| {
                        let text = cx.read_from_clipboard().and_then(|item| item.text());
                        if let Some(text) = text {
                            handler(&text.into(), window, cx);
                        }
                    })
                },
            )
            .when(!disabled, |this| {
                // A press anywhere on the frame (padding, icons) focuses the
                // field, as Astryx's `useInputContainer`.
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                })
            });
        self.field.wrap(scope(scoped, control), t, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InputStatus;

    #[test]
    fn text_area_builder() {
        let area = TextArea::new("bio", "Bio")
            .value("Ada")
            .placeholder("About you")
            .description("Shown on your profile")
            .rows(5)
            .max_length(200)
            .size(ElementSize::Lg)
            .disabled(true)
            .read_only(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Too long"))
            .label_hidden(true)
            .width(px(320.0))
            .on_change(|_, _, _| {})
            .on_focus(|_, _| {})
            .on_blur(|_, _| {})
            .on_paste(|_, _, _| {})
            .enter_key_hint(crate::EnterKeyHint::Send)
            .autofocus(true);
        let f = &area.field;
        assert_eq!(f.value.as_ref(), "Ada");
        assert_eq!(f.placeholder.as_ref(), "About you");
        assert_eq!(f.description.as_deref(), Some("Shown on your profile"));
        assert_eq!((area.rows, area.max_length), (5, Some(200)));
        assert_eq!(f.size, ElementSize::Lg);
        assert!(f.disabled && f.read_only);
        assert!(f.optional && f.required && f.label_hidden);
        assert_eq!(f.status, Some(InputStatus::error("Too long")));
        assert_eq!(f.width, Some(px(320.0)));
        assert!(f.on_change.is_some());
        assert!(area.on_focus.is_some() && area.on_blur.is_some() && area.on_paste.is_some());
        assert_eq!(f.traits.enter_key_hint, Some(crate::EnterKeyHint::Send));
        assert!(f.autofocus);
        assert_eq!(TextArea::new("a", "A").rows(0).rows, 1);
    }
}
