//! Headless interaction tests: real GPUI windows, simulated input.

// GPUI's test macro expands to `gpui::` paths.
extern crate gpui_kit as gpui;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_astryx::{
    ActiveTheme as _, AnyElement, AppContext as _, AstryxStyled as _, Badge, BadgeVariant, Banner,
    BannerStatus, Button, ButtonVariant, Card, CardVariant, Checkbox, ColorExt as _, Context,
    ControlSize, Divider, DividerVariant, Elevation, Heading, InputStatus, InteractiveElement as _,
    IntoElement, ItemAlign, Kbd, KeyDownEvent, KeyUpEvent, Keystroke, List, ListItem, ListStyle,
    Modifiers, ParentElement as _, Popover, ProgressBar, ProgressBarMark, ProgressBarVariant,
    RadioList, RadioListItem, Render, SegmentedControl, SegmentedControlItem,
    SegmentedControlLayout, SharedString, Spinner, SpinnerSize, Styled as _, Switch, Tab, TabList,
    TabListOverflow, TestAppContext, Text, TextArea, TextInput, TextRole, Theme, Tooltip,
    VisualTestContext, Window,
    base::Root,
    div, point, px,
    tokens::{Color, Mode, Tokens, themes},
};
/// One control at the window's top-left corner.
struct Harness {
    build: Box<dyn Fn() -> AnyElement>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size(px(300.0))
            .astryx_page(cx)
            .tab_group()
            .child((self.build)())
    }
}

fn mount(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(gpui_astryx::init);
    let (_, cx) = cx.add_window_view(move |_, _| Harness {
        build: Box::new(build),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

/// [`mount`] under the window root `open_window` adds, which moves focus
/// with Tab and Shift-Tab.
fn mount_in_root(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(gpui_astryx::init);
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let harness = cx.new(|_| Harness {
            build: Box::new(build),
        });
        Root::new(harness, window, cx)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn button_clicks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);

    press(cx, "space");
    press(cx, "enter");
    assert_eq!(clicks.get(), 3);
}

#[gpui::test]
fn disabled_button_ignores_clicks(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
                .disabled(true)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    press(cx, "space");
    assert_eq!(clicks.get(), 0);
}

#[gpui::test]
fn banner_reports_toggle_and_dismiss(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let dismissed = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (open, dismissed) = (open.clone(), dismissed.clone());
        move || {
            let (on_open, on_dismiss) = (open.clone(), dismissed.clone());
            Banner::new("banner", BannerStatus::Error, "Failed")
                .dismissable(true)
                .open(open.get())
                .on_open_change(move |next, _, _| on_open.set(*next))
                .on_dismiss(move |_, _, _| on_dismiss.set(on_dismiss.get() + 1))
                .child(Text::new("Details"))
                .into_any_element()
        }
    });

    // The toggle comes before the dismiss button.
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    press(cx, "enter");
    assert!(!open.get());

    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(dismissed.get(), 1);
    assert!(!open.get());
}

#[gpui::test]
fn switch_reports_the_next_value(cx: &mut TestAppContext) {
    let checked = Rc::new(Cell::new(false));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (checked, changes) = (checked.clone(), changes.clone());
        move || {
            let (store, changes) = (checked.clone(), changes.clone());
            Switch::new("wifi", "Wi-Fi")
                .checked(checked.get())
                .on_change(move |value, _, _| {
                    store.set(*value);
                    changes.set(changes.get() + 1);
                })
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert!(checked.get());
    // The switch is controlled: the next render passes the stored value back.
    press(cx, "space");
    assert!(!checked.get());
    assert_eq!(changes.get(), 2);
}

#[gpui::test]
fn disabled_switch_does_not_change(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let changes = changes.clone();
        move || {
            let changes = changes.clone();
            Switch::new("wifi", "Wi-Fi")
                .disabled(true)
                .on_change(move |_, _, _| changes.set(changes.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(changes.get(), 0);
}

#[gpui::test]
fn checkbox_reports_the_next_value(cx: &mut TestAppContext) {
    let checked = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let checked = checked.clone();
        move || {
            let store = checked.clone();
            Checkbox::new("terms", "Accept")
                .checked(checked.get())
                .on_change(move |value, _, _| store.set(*value))
                .into_any_element()
        }
    });

    click(cx, 8.0, 8.0);
    assert!(checked.get());
    press(cx, "space");
    assert!(!checked.get());
}

#[gpui::test]
fn indeterminate_checkbox_reports_checked(cx: &mut TestAppContext) {
    let reported = Rc::new(Cell::new(None));
    let cx = mount(cx, {
        let reported = reported.clone();
        move || {
            let store = reported.clone();
            Checkbox::new("all", "Select all")
                .indeterminate(true)
                .on_change(move |value, _, _| store.set(Some(*value)))
                .into_any_element()
        }
    });

    click(cx, 8.0, 8.0);
    assert_eq!(reported.get(), Some(true));
}

#[gpui::test]
fn radio_list_reports_the_picked_value(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("email")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (value, changes) = (value.clone(), changes.clone());
        move || {
            let (store, changes) = (value.clone(), changes.clone());
            RadioList::new("contact", "Contact")
                .label_hidden(true)
                .value(value.borrow().clone())
                .item(RadioListItem::new("email", "Email"))
                .item(RadioListItem::new("sms", "SMS"))
                .item(RadioListItem::new("push", "Push").disabled(true))
                .on_change(move |picked, _, _| {
                    *store.borrow_mut() = picked.clone();
                    changes.set(changes.get() + 1);
                })
                .into_any_element()
        }
    });

    // Rows are 24px tall with an 8px gap.
    click(cx, 8.0, 44.0);
    assert_eq!(&*value.borrow(), "sms");
    // Picking the selected option, or a disabled one, reports nothing.
    click(cx, 8.0, 44.0);
    click(cx, 8.0, 76.0);
    assert_eq!(changes.get(), 1);

    // The group is one tab stop, entered on the selected radio. The arrow
    // keys move to the next enabled radio, wrapping past the disabled one,
    // and pick it.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "down");
    assert_eq!(&*value.borrow(), "email");
    press(cx, "up");
    assert_eq!(&*value.borrow(), "sms");
    press(cx, "right");
    assert_eq!(&*value.borrow(), "email");
    assert_eq!(changes.get(), 4);
}

#[gpui::test]
fn radio_list_is_one_tab_stop(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(None::<SharedString>));
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (picked, clicks) = (picked.clone(), clicks.clone());
        move || {
            let (picked, clicks) = (picked.clone(), clicks.clone());
            div()
                .child(
                    RadioList::new("contact", "Contact")
                        .label_hidden(true)
                        .value("sms")
                        .item(RadioListItem::new("email", "Email"))
                        .item(RadioListItem::new("sms", "SMS"))
                        .item(RadioListItem::new("push", "Push"))
                        .on_change(move |value, _, _| *picked.borrow_mut() = Some(value.clone())),
                )
                .child(
                    Button::new("after", "After")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                )
                .into_any_element()
        }
    });

    // Tab lands on the selected radio: Space there picks nothing new.
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "space");
    assert_eq!(*picked.borrow(), None);
    // The next Tab leaves the group for the button after it.
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "enter");
    assert_eq!(clicks.get(), 1);
    assert_eq!(*picked.borrow(), None);
}

/// A fill-layout segmented control across the 300px harness: Day, Week,
/// Month (disabled), each about 97px wide, whose value lives in `value`.
fn segmented(
    value: &Rc<RefCell<SharedString>>,
    changes: &Rc<Cell<usize>>,
    disabled: bool,
) -> impl Fn() -> AnyElement + 'static {
    let (value, changes) = (value.clone(), changes.clone());
    move || {
        let (store, changes) = (value.clone(), changes.clone());
        SegmentedControl::new("view", "View")
            .layout(SegmentedControlLayout::Fill)
            .disabled(disabled)
            .value(value.borrow().clone())
            .item(SegmentedControlItem::new("day", "Day"))
            .item(SegmentedControlItem::new("week", "Week"))
            .item(SegmentedControlItem::new("month", "Month").disabled(true))
            .on_change(move |picked, _, _| {
                *store.borrow_mut() = picked.clone();
                changes.set(changes.get() + 1);
            })
            .into_any_element()
    }
}

#[gpui::test]
fn segmented_control_reports_the_picked_value(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));

    click(cx, 50.0, 16.0);
    assert_eq!(&*value.borrow(), "day");
    // Picking the selected segment, or a disabled one, reports nothing.
    click(cx, 50.0, 16.0);
    click(cx, 250.0, 16.0);
    assert_eq!(changes.get(), 1);

    // The control is one tab stop, entered on the selected segment. The
    // arrow keys move to the next enabled segment, skipping the disabled
    // one and wrapping, and pick it.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "right");
    assert_eq!(&*value.borrow(), "week");
    press(cx, "right");
    assert_eq!(&*value.borrow(), "day");
    press(cx, "left");
    assert_eq!(&*value.borrow(), "week");
    assert_eq!(changes.get(), 4);
}

#[gpui::test]
fn disabled_segmented_control_does_not_change(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, true));

    click(cx, 50.0, 16.0);
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "space");
    assert_eq!(changes.get(), 0);
    assert_eq!(&*value.borrow(), "week");
}

#[gpui::test]
fn segmented_selection_slides_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));
    // The left edges of the selected surface: quads in the surface color as
    // tall as a segment. The scene splits a rounded quad into clipped tiles
    // that share its bounds.
    let surface_x = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let t = cx.tokens();
            let surface = gpui::Background::from(t.color.background_surface.hsla());
            let height = (t.size.element_md - 4.0) * window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| {
                    q.background == surface && (q.bounds.size.height.0 - height).abs() < 0.5
                })
                .map(|q| q.bounds.origin.x.0 / window.scale_factor())
                .fold(Vec::<f32>::new(), |mut xs, x| {
                    if !xs.contains(&x) {
                        xs.push(x);
                    }
                    xs
                })
        })
    };
    let at_rest = surface_x(cx);
    assert_eq!(at_rest.len(), 1, "{at_rest:?}");
    let week = at_rest[0];

    click(cx, 50.0, 16.0);
    let start = surface_x(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let moving = surface_x(cx);
    assert_eq!(moving.len(), 1, "one lens while sliding: {moving:?}");
    assert!(
        moving[0] < start[0] + 0.01 && moving[0] < week && moving[0] > 2.5,
        "the lens should be between Week and Day: {start:?} {moving:?}"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let day = surface_x(cx);
    assert!((day[0] - 2.0).abs() < 0.01, "at rest on Day: {day:?}");

    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, 150.0, 16.0);
    let jumped = surface_x(cx);
    assert!((jumped[0] - week).abs() < 0.01, "moved at once: {jumped:?}");
}

/// A tab list whose value lives in `value`: Home, Activity, and Team
/// (disabled). Reports every pick to `picks`.
fn tab_list(
    value: &Rc<RefCell<SharedString>>,
    picks: &Rc<RefCell<Vec<SharedString>>>,
) -> impl Fn() -> AnyElement + 'static {
    let (value, picks) = (value.clone(), picks.clone());
    move || {
        let (store, picks) = (value.clone(), picks.clone());
        TabList::new("sections")
            .value(value.borrow().clone())
            .tab(Tab::new("home", "Home"))
            .tab(Tab::new("activity", "Activity"))
            .tab(Tab::new("team", "Team").disabled(true))
            .on_change(move |picked, _, _| {
                *store.borrow_mut() = picked.clone();
                picks.borrow_mut().push(picked.clone());
            })
            .into_any_element()
    }
}

/// The quads with a border in the focus outline color: the focus ring's.
fn focus_ring_quads(cx: &mut VisualTestContext) -> Vec<gpui::Bounds<gpui::ScaledPixels>> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let ring = cx.tokens().focus.outline_color.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_color == ring && q.border_widths != Default::default())
            .map(|q| q.bounds)
            .collect()
    })
}

#[gpui::test]
fn tab_list_picks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("activity")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_list(&value, &picks));

    click(cx, 20.0, 16.0);
    assert_eq!(&*value.borrow(), "home");
    // The disabled tab, at the right, reports nothing.
    click(cx, 180.0, 16.0);
    assert_eq!(*picks.borrow(), ["home"]);
    assert!(focus_ring_quads(cx).is_empty(), "no ring after a click");

    // The list is one tab stop, on the selected tab; the arrows move focus
    // and skip the disabled tab, and Space picks the focused tab.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "right");
    assert!(
        !focus_ring_quads(cx).is_empty(),
        "the focused tab shows its ring"
    );
    press(cx, "space");
    assert_eq!(&*value.borrow(), "activity");
    press(cx, "right");
    press(cx, "enter");
    assert_eq!(
        &*value.borrow(),
        "home",
        "Right wraps past the disabled tab"
    );
    assert_eq!(*picks.borrow(), ["home", "activity", "home"]);
}

#[gpui::test]
fn tab_indicator_fades_to_the_picked_tab(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_list(&value, &picks));
    // The indicators: quads in the accent's hue, 2px tall, with their alpha.
    let indicators = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let accent = cx.tokens().color.accent.hsla();
            let height = 2.0 * window.scale_factor();
            let mut found: Vec<(f32, f32)> = window
                .rendered_scene()
                .quads
                .iter()
                .filter_map(|q| {
                    let c = q.background.as_solid()?;
                    ((q.bounds.size.height.0 - height).abs() < 0.01
                        && (c.h - accent.h).abs() < 0.01
                        && c.a > 0.0)
                        .then(|| (q.bounds.origin.x.0 / window.scale_factor(), c.a))
                })
                .collect();
            found.dedup_by(|a, b| a.0 == b.0);
            found
        })
    };
    let rest = indicators(cx);
    assert_eq!(rest.len(), 1, "{rest:?}");
    assert!((rest[0].1 - 1.0).abs() < 0.01);

    click(cx, 100.0, 16.0);
    assert_eq!(&*value.borrow(), "activity");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let fading = indicators(cx);
    assert_eq!(fading.len(), 2, "both underlines while fading: {fading:?}");
    assert!(fading.iter().all(|(_, a)| *a < 1.0), "{fading:?}");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let after = indicators(cx);
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(after[0].0 > rest[0].0, "under Activity: {after:?}");
}

/// The selected tab's underline, where it shows: its left and right edge,
/// in window pixels.
fn indicator_span(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let accent = cx.tokens().color.accent.hsla();
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| {
                q.background.as_solid().is_some_and(|c| {
                    (q.bounds.size.height.0 - 2.0 * scale).abs() < 0.01
                        && (c.h - accent.h).abs() < 0.01
                        && c.a > 0.99
                })
            })
            .map(|q| {
                let q = q.bounds.intersect(&q.content_mask.bounds);
                (
                    q.origin.x.0 / scale,
                    (q.origin.x.0 + q.size.width.0) / scale,
                )
            })
    })
}

/// The scroll arrows' chevrons' centers, left to right: paths in the
/// arrow's color, or its hover color under the pointer.
fn scroll_arrows(cx: &mut VisualTestContext) -> Vec<(f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let c = &cx.tokens().color;
        let inks = [c.text_secondary, c.text_primary].map(|c| gpui::Background::from(c.hsla()));
        let scale = window.scale_factor();
        let mut found: Vec<(f32, f32)> = window
            .rendered_scene()
            .paths
            .iter()
            .filter_map(|path| {
                let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
                path.append_to(&mut paints, &mut curves, &mut tiles);
                paints.first().filter(|p| inks.contains(&p.color)).map(|p| {
                    let b = p.bounds;
                    (
                        (b.origin.x.0 + b.size.width.0 / 2.0) / scale,
                        (b.origin.y.0 + b.size.height.0 / 2.0) / scale,
                    )
                })
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.dedup_by(|a, b| (a.0 - b.0).abs() < 1.0);
        found
    })
}

#[gpui::test]
fn scrolling_tab_list_reveals_the_selection_and_pages_with_its_arrows(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let reported = picks.clone();
    let cx = mount(cx, move || {
        let picks = reported.clone();
        let labels = [
            "Overview", "Activity", "Members", "Settings", "Billing", "Reports", "Archive",
        ];
        // In a row, as on a page, so the list shrinks to the window.
        let list = labels
            .iter()
            .fold(TabList::new("wide").value("archive"), |list, label| {
                list.tab(Tab::new(label.to_lowercase(), *label))
            })
            .overflow(TabListOverflow::Scroll)
            .on_change(move |picked, _, _| picks.borrow_mut().push(picked.clone()));
        div().flex().w(px(300.0)).child(list).into_any_element()
    });
    cx.run_until_parked();

    // The last tab is selected: the strip arrives scrolled to show it, with
    // an arrow over the start edge only.
    let shown = indicator_span(cx).expect("the selected tab shows");
    assert!(shown.0 > 0.0 && shown.1 <= 300.0, "{shown:?}");
    let arrows = scroll_arrows(cx);
    assert_eq!(arrows.len(), 1, "{arrows:?}");
    assert!(arrows[0].0 < 50.0, "{arrows:?}");
    let (start, end) = (arrows[0], (300.0 - arrows[0].0, arrows[0].1));

    // Under reduced motion a press scrolls a page at once, and picks
    // nothing: a page toward the start leaves an arrow over each edge, and
    // one back toward the end shows the tab where it was.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, start.0, start.1);
    assert_ne!(indicator_span(cx), Some(shown));
    let arrows = scroll_arrows(cx);
    assert_eq!(arrows.len(), 2, "{arrows:?}");
    assert!((arrows[1].0 - end.0).abs() < 1.0, "{arrows:?}");
    click(cx, end.0, end.1);
    assert_eq!(indicator_span(cx), Some(shown));
    assert_eq!(scroll_arrows(cx).len(), 1);

    // Otherwise it glides a page, there and back.
    cx.update(|_, cx| cx.set_reduce_motion(false));
    click(cx, start.0, start.1);
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert_eq!(scroll_arrows(cx).len(), 2);
    click(cx, end.0, end.1);
    cx.executor().advance_clock(Duration::from_millis(60));
    assert_ne!(indicator_span(cx), Some(shown), "still on its way");
    assert_eq!(scroll_arrows(cx).len(), 2);
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    assert_eq!(indicator_span(cx), Some(shown));
    assert_eq!(scroll_arrows(cx).len(), 1);
    assert!(picks.borrow().is_empty());

    // A theme whose font moves the selected tab shows it again.
    cx.update(|window, cx| {
        Theme::set_theme(&themes::GOTHIC, cx);
        window.refresh();
    });
    cx.run_until_parked();
    // Gothic's wider labels push the last tab past the end it was scrolled
    // to; the strip follows it there.
    let (_, right) = indicator_span(cx).expect("the selected tab shows");
    assert!(right <= 300.0, "{right}");
    assert_eq!(scroll_arrows(cx).len(), 1, "scrolled to the end");
}

#[gpui::test]
fn scrolling_tab_list_keeps_its_scroll_when_the_page_moves(cx: &mut TestAppContext) {
    let top = Rc::new(Cell::new(0.0f32));
    let at = top.clone();
    let cx = mount(cx, move || {
        let list = [
            "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight",
        ]
        .iter()
        .fold(TabList::new("moving").value("eight"), |list, label| {
            list.tab(Tab::new(label.to_lowercase(), *label))
        })
        .overflow(TabListOverflow::Scroll);
        div()
            .flex()
            .w(px(300.0))
            .mt(px(at.get()))
            .child(list)
            .into_any_element()
    });
    cx.run_until_parked();
    // Paged away from the selection, then the page moves under it.
    let start = scroll_arrows(cx)[0];
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, start.0, start.1);
    let paged = scroll_arrows(cx);
    assert!(
        paged.iter().any(|a| a.0 > 150.0),
        "an arrow toward the selection: {paged:?}"
    );
    top.set(40.0);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let moved = scroll_arrows(cx);
    assert_eq!(moved.len(), paged.len(), "still paged away: {moved:?}");
    for (m, p) in moved.iter().zip(&paged) {
        assert!(
            (m.0 - p.0).abs() < 0.5 && (m.1 - p.1 - 40.0).abs() < 0.5,
            "{moved:?}"
        );
    }
}
/// A text input whose value lives in `value`; `accept` decides whether an
/// edit is stored. Reports every edit to `reported`.
fn text_input(
    value: &Rc<RefCell<SharedString>>,
    reported: &Rc<RefCell<Vec<SharedString>>>,
    accept: bool,
    configure: impl Fn(TextInput) -> TextInput + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (value, reported) = (value.clone(), reported.clone());
    move || {
        let (store, reported) = (value.clone(), reported.clone());
        configure(
            TextInput::new("name", "Name")
                .value(value.borrow().clone())
                .on_change(move |next, _, _| {
                    reported.borrow_mut().push(next.clone());
                    if accept {
                        *store.borrow_mut() = next.clone();
                    }
                }),
        )
        .into_any_element()
    }
}

// The label is one 20px line above the field.
const FIELD: (f32, f32) = (40.0, 44.0);

#[gpui::test]
fn text_input_reports_typed_text(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_input(&value, &reported, true, |input| input));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada");
    press(cx, "backspace");
    assert_eq!(&*value.borrow(), "Ad");
    assert_eq!(*reported.borrow(), ["Ada", "Ad"]);
}

#[gpui::test]
fn text_input_is_controlled(cx: &mut TestAppContext) {
    // The owner keeps "Ad": each edit is reported, then undone on the next
    // render, so the second edit starts from "Ad" again.
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_input(&value, &reported, false, |input| input));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("m");
    assert_eq!(*reported.borrow(), ["Ada", "Adm"]);

    // A new value from the owner replaces the text without a report.
    *value.borrow_mut() = "Grace".into();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("s");
    assert_eq!(*reported.borrow(), ["Ada", "Adm", "Graces"]);
}

#[gpui::test]
fn disabled_and_read_only_text_inputs_do_not_change(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            text_input(&value, &reported, true, move |input| {
                input.disabled(!read_only).read_only(read_only)
            }),
        );

        click(cx, FIELD.0, FIELD.1);
        press(cx, "end");
        cx.simulate_input("x");
        press(cx, "backspace");
        assert_eq!(&*value.borrow(), "Ada", "read only: {read_only}");
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}
#[gpui::test]
fn text_input_reports_enter_unless_disabled(cx: &mut TestAppContext) {
    for (disabled, read_only, expected) in [(false, false, 1), (false, true, 1), (true, false, 0)] {
        let enters = Rc::new(Cell::new(0));
        let cx = mount(cx, {
            let enters = enters.clone();
            move || {
                let enters = enters.clone();
                TextInput::new("name", "Name")
                    .value("Ada")
                    .disabled(disabled)
                    .read_only(read_only)
                    .on_enter(move |_, _| enters.set(enters.get() + 1))
                    .into_any_element()
            }
        });

        click(cx, FIELD.0, FIELD.1);
        // A disabled field keeps its tab stop, so reach it by keyboard too.
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
        });
        press(cx, "enter");
        assert_eq!(
            enters.get(),
            expected,
            "disabled: {disabled}, read only: {read_only}"
        );
    }
}

#[gpui::test]
fn text_fields_report_focus_and_blur(cx: &mut TestAppContext) {
    for area in [false, true] {
        let events = Rc::new(RefCell::new(Vec::<&str>::new()));
        let cx = mount(cx, {
            let events = events.clone();
            move || {
                let (focus, blur) = (events.clone(), events.clone());
                let on_focus = move |_: &mut Window, _: &mut gpui_astryx::App| {
                    focus.borrow_mut().push("focus");
                };
                let on_blur = move |_: &mut Window, _: &mut gpui_astryx::App| {
                    blur.borrow_mut().push("blur");
                };
                if area {
                    TextArea::new("bio", "Bio")
                        .on_focus(on_focus)
                        .on_blur(on_blur)
                        .into_any_element()
                } else {
                    TextInput::new("name", "Name")
                        .on_focus(on_focus)
                        .on_blur(on_blur)
                        .into_any_element()
                }
            }
        });

        // Focus events reach an active window only.
        cx.update(|window, _| window.activate_window());
        click(cx, FIELD.0, FIELD.1);
        assert_eq!(*events.borrow(), ["focus"], "area: {area}");
        cx.update(|window, cx| window.blur(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(*events.borrow(), ["focus", "blur"], "area: {area}");
    }
}

#[gpui::test]
fn text_fields_auto_focus_on_mount_only(cx: &mut TestAppContext) {
    for area in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::default()));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = if area {
            mount(
                cx,
                text_area(&value, &reported, true, |a| a.auto_focus(true)),
            )
        } else {
            mount(
                cx,
                text_input(&value, &reported, true, |i| i.auto_focus(true)),
            )
        };
        cx.update(|window, cx| window.draw(cx).clear(cx));

        cx.simulate_input("a");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(&*value.borrow(), "a", "area: {area}");

        // Later renders leave focus where the user put it.
        cx.update(|window, cx| window.blur(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_input("b");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(&*value.borrow(), "a", "area: {area}");
    }
}

/// Moves the caret to the end of a multi-line field.
const TO_END: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

/// A text area whose value lives in `value`; `accept` decides whether an
/// edit is stored. Reports every edit to `reported`.
fn text_area(
    value: &Rc<RefCell<SharedString>>,
    reported: &Rc<RefCell<Vec<SharedString>>>,
    accept: bool,
    configure: impl Fn(TextArea) -> TextArea + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (value, reported) = (value.clone(), reported.clone());
    move || {
        let (store, reported) = (value.clone(), reported.clone());
        configure(
            TextArea::new("bio", "Bio")
                .value(value.borrow().clone())
                .on_change(move |next, _, _| {
                    reported.borrow_mut().push(next.clone());
                    if accept {
                        *store.borrow_mut() = next.clone();
                    }
                }),
        )
        .into_any_element()
    }
}

#[gpui::test]
fn text_area_reports_typed_lines(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_area(&value, &reported, true, |area| area));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Enter starts a new line rather than submitting.
    press(cx, "enter");
    cx.simulate_input("b");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada\nb");
    press(cx, "backspace");
    assert_eq!(*reported.borrow(), ["Ada", "Ada\n", "Ada\nb", "Ada\n"]);
}

#[gpui::test]
fn text_area_is_controlled(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_area(&value, &reported, false, |area| area));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("m");
    assert_eq!(*reported.borrow(), ["Ada", "Adm"]);

    *value.borrow_mut() = "Grace\nHopper".into();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, TO_END);
    cx.simulate_input("s");
    assert_eq!(*reported.borrow(), ["Ada", "Adm", "Grace\nHoppers"]);
}

#[gpui::test]
fn disabled_and_read_only_text_areas_do_not_change(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            text_area(&value, &reported, true, move |area| {
                area.disabled(!read_only).read_only(read_only)
            }),
        );

        click(cx, FIELD.0, FIELD.1);
        press(cx, "end");
        cx.simulate_input("x");
        press(cx, "enter");
        press(cx, "backspace");
        assert_eq!(&*value.borrow(), "Ada", "read only: {read_only}");
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}

#[gpui::test]
fn tab_moves_focus_out_of_a_text_area(cx: &mut TestAppContext) {
    // As a <textarea>: Tab moves focus on instead of indenting, through the
    // window root that `open_window` adds, or on its own without one.
    for in_root in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let clicks = Rc::new(Cell::new(0));
        let area = text_area(&value, &reported, true, |area| area);
        let build = {
            let clicks = clicks.clone();
            move || {
                let clicks = clicks.clone();
                div()
                    .flex()
                    .flex_col()
                    .child(area())
                    .child(
                        Button::new("save", "Save")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element()
            }
        };
        let cx = if in_root {
            mount_in_root(cx, build)
        } else {
            mount(cx, build)
        };

        click(cx, FIELD.0, FIELD.1);
        press(cx, "tab");
        press(cx, "space");
        assert_eq!(clicks.get(), 1, "in root: {in_root}");
        // Without a root nothing in the window handles Shift-Tab on the
        // button, so only the root brings focus back.
        if in_root {
            press(cx, "shift-tab");
            press(cx, TO_END);
            cx.simulate_input("!");
            assert_eq!(*reported.borrow(), ["Ada!"]);
        }
    }
}

#[gpui::test]
fn indeterminate_progress_bar_animates_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        ProgressBar::new("loading", "Loading")
            .indeterminate(true)
            .into_any_element()
    });
    // A frame later the slide has moved; under reduced motion the fill spans
    // the track and only pulses.
    let fill_bounds = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.bounds.size.height.0 <= 8.0 * window.scale_factor() + 0.01)
                .map(|q| q.bounds)
                .collect::<Vec<_>>()
        })
    };
    let first = fill_bounds(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let later = fill_bounds(cx);
    assert_ne!(first, later, "the indeterminate fill should slide");

    cx.update(|_, cx| cx.set_reduce_motion(true));
    let reduced = fill_bounds(cx);
    assert!(
        reduced
            .windows(2)
            .all(|w| w[0].size.width == w[1].size.width),
        "under reduced motion the fill spans the track: {reduced:?}"
    );
}

/// The narrowest painted box as tall as a progress track: the fill, or the
/// track when nothing is filled.
fn progress_fill_width(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| (q.bounds.size.height.0 - 8.0 * scale).abs() < 0.01)
            .map(|q| q.bounds.size.width.0 / scale)
            .fold(f32::INFINITY, f32::min)
    })
}

#[gpui::test]
fn progress_bar_eases_to_a_new_value_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(20.0));
    let cx = mount(cx, {
        let value = value.clone();
        move || {
            ProgressBar::new("upload", "Upload")
                .value(value.get())
                .label_hidden(true)
                .into_any_element()
        }
    });
    // The first value lands at once.
    assert!((progress_fill_width(cx) - 60.0).abs() < 0.01);

    value.set(80.0);
    assert!(
        (progress_fill_width(cx) - 60.0).abs() < 0.01,
        "it starts where it was"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(120));
    let moving = progress_fill_width(cx);
    assert!(moving > 61.0 && moving < 239.0, "between values: {moving}");
    // A change mid-way turns back from where the fill is.
    value.set(20.0);
    assert!((progress_fill_width(cx) - moving).abs() < 0.5);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1000));
    assert!((progress_fill_width(cx) - 60.0).abs() < 0.01, "at rest");

    cx.update(|_, cx| cx.set_reduce_motion(true));
    value.set(80.0);
    assert!(
        (progress_fill_width(cx) - 240.0).abs() < 0.01,
        "moved at once"
    );
}

#[gpui::test]
fn progress_bar_marks_take_color_from_what_they_sit_on_and_take_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        ProgressBar::new("upload", "Upload")
            .value(50.0)
            .label_hidden(true)
            .mark(ProgressBarMark::new(25.0, "Goal"))
            .mark(ProgressBarMark::new(75.0, "Stretch"))
            .into_any_element()
    });
    let marks = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| {
                (q.bounds.size.width.0 - 2.0 * scale).abs() < 0.01
                    && (q.bounds.size.height.0 - 8.0 * scale).abs() < 0.01
            })
            .map(|q| (q.bounds.center().x.0 / scale, q.background))
            .collect::<Vec<_>>()
    });
    let (on_fill, on_track) = cx.update(|_, cx| {
        let t = cx.tokens();
        (
            gpui::Background::from(t.color.on_accent.hsla()),
            gpui::Background::from(t.color.text_primary.hsla()),
        )
    });
    assert_eq!(marks, [(75.0, on_fill), (225.0, on_track)]);

    // Each mark is a tab stop, centered on its value. The scene draws a
    // square ring as tiles in the ring color, which share its bounds; the
    // accent fill shares the color but not the size.
    let ring_center = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let ring = cx.tokens().focus.outline_color.hsla();
            let mut rings = window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| {
                    q.background == gpui::Background::from(ring)
                        && q.bounds.size.width.0 < 20.0 * window.scale_factor()
                })
                .map(|q| q.bounds.center().x.0 / window.scale_factor())
                .collect::<Vec<_>>();
            rings.dedup();
            assert_eq!(rings.len(), 1, "{rings:?}");
            rings[0]
        })
    };
    press(cx, "tab");
    assert!((ring_center(cx) - 75.0).abs() < 0.01);
    press(cx, "tab");
    assert!((ring_center(cx) - 225.0).abs() < 0.01);
}
/// A popover whose content records each frame it paints in.
fn popover(
    painted: &Rc<Cell<bool>>,
    configure: impl Fn(Popover) -> Popover + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let painted = painted.clone();
    move || {
        let painted = painted.clone();
        configure(
            Popover::new("details", Button::new("trigger", "Details")).content(
                div().size(px(40.0)).child(
                    gpui_astryx::canvas(move |_, _, _| painted.set(true), |_, _, _, _| {})
                        .size_full(),
                ),
            ),
        )
        .into_any_element()
    }
}

/// Whether the popover's content shows. A popup shows its content from the
/// frame after it opens, so this draws twice.
fn popover_shown(cx: &mut VisualTestContext, painted: &Cell<bool>) -> bool {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    painted.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    painted.get()
}

#[gpui::test]
fn popover_opens_from_its_trigger_and_dismisses(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(cx, popover(&painted, |popover| popover));
    assert!(!popover_shown(cx, &painted));

    click(cx, 10.0, 10.0);
    assert!(
        popover_shown(cx, &painted),
        "a click on the trigger opens it"
    );
    press(cx, "escape");
    assert!(!popover_shown(cx, &painted), "Escape closes it");

    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
    click(cx, 290.0, 290.0);
    assert!(!popover_shown(cx, &painted), "a click outside closes it");
}

#[gpui::test]
fn popover_without_light_dismiss_stays_open_on_outside_clicks(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, |popover| popover.light_dismiss(false)),
    );

    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
    click(cx, 290.0, 290.0);
    assert!(popover_shown(cx, &painted));
    press(cx, "escape");
    assert!(!popover_shown(cx, &painted));
}

#[gpui::test]
fn controlled_popover_reports_requests(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, {
            let (open, requests) = (open.clone(), requests.clone());
            move |popover| {
                let requests = requests.clone();
                popover
                    .open(open.get())
                    .on_open_change(move |next, _, _| requests.borrow_mut().push(*next))
            }
        }),
    );

    click(cx, 10.0, 10.0);
    assert_eq!(*requests.borrow(), [true]);
    assert!(!popover_shown(cx, &painted), "it shows what `open` says");

    open.set(true);
    assert!(popover_shown(cx, &painted));
    press(cx, "escape");
    assert_eq!(*requests.borrow(), [true, false]);
    assert!(popover_shown(cx, &painted));
}

/// The popover surface's top and its alpha, while it paints.
fn popover_surface(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let popover = cx.tokens().color.background_popover.hsla();
        window.rendered_scene().quads.iter().find_map(|q| {
            let c = q.background.as_solid()?;
            (q.bounds.size.width.0 / scale > 100.0
                && (c.h, c.s, c.l) == (popover.h, popover.s, popover.l)
                && c.a > 0.0)
                .then(|| (q.bounds.origin.y.0 / scale, c.a / popover.a))
        })
    })
}

#[gpui::test]
fn popover_fades_and_slides_in_from_its_trigger(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let shown = open.clone();
    let cx = mount(cx, move || {
        Popover::new("entering", Button::new("trigger", "Details"))
            .open(shown.get())
            .content(div().w(px(200.0)).h(px(40.0)))
            .into_any_element()
    });
    let entering = |cx: &mut VisualTestContext| {
        // The popup shows its content from its second frame; the first one
        // the surface paints in is transparent.
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.executor().advance_clock(Duration::from_millis(40));
        popover_surface(cx)
    };

    open.set(true);
    let (top, alpha) = entering(cx).expect("the surface paints");
    assert!(alpha < 0.9, "fading in: {alpha}");
    cx.executor().advance_clock(Duration::from_secs(1));
    let (rest, alpha) = popover_surface(cx).expect("the surface paints");
    assert!((alpha - 1.0).abs() < 1e-3, "{alpha}");
    // Below its trigger, so it starts a little up, toward it.
    assert!(top < rest && rest - top <= 4.0 + 0.01, "{top} -> {rest}");

    // Each opening plays it again; under reduced motion it appears at once.
    open.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    open.set(true);
    assert!(entering(cx).expect("the surface paints").1 < 0.9);
    open.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    open.set(true);
    assert_eq!(entering(cx), Some((rest, 1.0)));
}

#[gpui::test]
fn disabled_switch_thumb_shows_as_the_whole_switch_faded_over_its_surface(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .flex()
            .flex_col()
            .child(
                Switch::new("page", "On the page")
                    .checked(true)
                    .disabled(true),
            )
            .child(
                Card::new().variant(CardVariant::Muted).child(
                    Switch::new("card", "On a card")
                        .checked(true)
                        .disabled(true),
                ),
            )
            .into_any_element()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let (thumbs, track, page, card, surface) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let c = &cx.tokens().color;
        // A checked medium switch's thumb is 20px square.
        let mut thumbs = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| (q.bounds.size.width.0 / scale - 20.0).abs() < 0.01)
            .filter_map(|q| Some((q.bounds.origin.y.0, q.background.as_solid()?)))
            .collect::<Vec<_>>();
        thumbs.sort_by(|a, b| a.0.total_cmp(&b.0));
        thumbs.dedup_by(|a, b| a.0 == b.0);
        (
            thumbs.into_iter().map(|(_, c)| c).collect::<Vec<_>>(),
            c.accent,
            c.background_body,
            c.background_muted.over(c.background_body),
            c.background_surface,
        )
    });
    // Astryx fades the whole switch by half: the thumb over the track, then
    // that over what is under the switch.
    let faded = |under: Color| surface.over(track.over(under)).mix(under, 0.5).hsla();
    assert_eq!(thumbs.len(), 2, "{thumbs:?}");
    for (thumb, under) in thumbs.iter().zip([page, card]) {
        let (got, want) = (gpui::Rgba::from(*thumb), gpui::Rgba::from(faded(under)));
        assert_eq!(got.a, 1.0, "the thumb is opaque: {got:?}");
        for (g, w) in [(got.r, want.r), (got.g, want.g), (got.b, want.b)] {
            assert!((g - w).abs() <= 1.5 / 255.0, "{got:?} vs {want:?}");
        }
    }
    assert_ne!(thumbs[0], thumbs[1], "each follows the surface under it");
}
#[gpui::test]
fn popover_keeps_a_gutter_from_the_window_edges(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Popover::new("wide", Button::new("trigger", "Details"))
            .open(true)
            .content(div().w(px(260.0)).h(px(20.0)))
            .into_any_element()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // At rest, past its entrance.
    cx.executor().advance_clock(Duration::from_secs(1));
    let (surface, gutter, viewport) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let popover = gpui::Background::from(cx.tokens().color.background_popover.hsla());
        let surface = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.background == popover)
            .map(|q| {
                (
                    q.bounds.origin.x.0 / scale,
                    (q.bounds.origin.x.0 + q.bounds.size.width.0) / scale,
                )
            })
            .collect::<Vec<_>>();
        (
            surface,
            cx.tokens().space.s4,
            f32::from(window.viewport_size().width),
        )
    });
    assert!(!surface.is_empty());
    for (left, right) in surface {
        // Centered under the trigger it would start left of the window.
        assert!(left >= gutter - 0.01, "{left} inside {gutter}");
        assert!(
            right <= viewport - gutter + 0.01,
            "{right} inside {viewport}"
        );
    }
}

#[gpui::test]
fn tall_popover_fits_the_window_and_scrolls(cx: &mut TestAppContext) {
    let marker = gpui_astryx::red();
    let cx = mount(cx, move || {
        Popover::new("tall", Button::new("trigger", "Details"))
            .open(true)
            .content(
                div()
                    .flex()
                    .flex_col()
                    .child(div().h(px(20.0)).bg(marker))
                    .child(div().h(px(5000.0))),
            )
            .into_any_element()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.executor().advance_clock(Duration::from_secs(1));
    let find = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            let popover = gpui::Background::from(cx.tokens().color.background_popover.hsla());
            let surface = scene
                .quads
                .iter()
                .find(|q| q.background == popover)
                .map(|q| {
                    (
                        q.bounds.origin.y.0 / scale,
                        (q.bounds.origin.y.0 + q.bounds.size.height.0) / scale,
                    )
                })
                .expect("the surface paints");
            let marker = scene
                .quads
                .iter()
                .find(|q| q.background == gpui::Background::from(marker))
                .map(|q| q.bounds.origin.y.0 / scale);
            (
                surface,
                marker,
                cx.tokens().space.s4,
                f32::from(window.viewport_size().height),
            )
        })
    };
    let ((top, bottom), before, gutter, viewport) = find(cx);
    assert!(top >= gutter - 0.01, "{top} inside {gutter}");
    assert!(
        bottom <= viewport - gutter + 0.01,
        "{bottom} below {viewport} less {gutter}"
    );
    let before = before.expect("the top of the content shows");

    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(40.0), px(top + 40.0)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-200.0))),
        ..Default::default()
    });
    let (_, after, _, _) = find(cx);
    // Scrolled 200 pixels, the marker is above the surface and clipped.
    assert!(
        after.is_none_or(|after| after < before - 100.0),
        "{after:?} did not scroll from {before}"
    );
}

/// Whether the window paints a tooltip surface.
fn tooltip_shown(cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
        let surface = gpui::Background::from(cx.tokens().color.background_inverted.hsla());
        let scale = window.scale_factor();
        // Focus rings can share the color; they paint as thin tiles.
        window.rendered_scene().quads.iter().any(|q| {
            q.background == surface
                && q.bounds.size.width.0 / scale > 10.0
                && q.bounds.size.height.0 / scale > 10.0
        })
    })
}

fn hover(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn tooltip_shows_on_hover_after_its_delay(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .pt(px(60.0))
            .child(Tooltip::new("hint", "Saves a copy").trigger(Button::new("save", "Save")))
            .into_any_element()
    });
    hover(cx, 10.0, 70.0);
    cx.executor().advance_clock(Duration::from_millis(150));
    assert!(!tooltip_shown(cx), "not before the 200 ms delay");
    cx.executor().advance_clock(Duration::from_millis(60));
    assert!(tooltip_shown(cx));

    hover(cx, 280.0, 280.0);
    cx.executor().advance_clock(Duration::from_millis(150));
    assert!(!tooltip_shown(cx), "gone after the grace period");
}

#[gpui::test]
fn tooltip_shows_on_keyboard_focus_and_escape_hides_it(cx: &mut TestAppContext) {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let requests = requests.clone();
        move || {
            let requests = requests.clone();
            div()
                .pt(px(60.0))
                .child(
                    Tooltip::new("hint", "Saves a copy")
                        .delay(Duration::ZERO)
                        .on_open_change(move |open, _, _| requests.borrow_mut().push(*open))
                        .trigger(Button::new("save", "Save")),
                )
                .into_any_element()
        }
    });
    cx.update(|window, _| window.activate_window());
    press(cx, "tab");
    assert!(tooltip_shown(cx));
    press(cx, "escape");
    assert!(!tooltip_shown(cx));
    assert_eq!(*requests.borrow(), [true, false]);

    // A press closes it until the pointer leaves, and the focus it gives
    // the button does not show it again.
    cx.update(|window, cx| window.blur(cx));
    hover(cx, 10.0, 70.0);
    assert!(tooltip_shown(cx));
    click(cx, 10.0, 70.0);
    assert!(!tooltip_shown(cx));
    hover(cx, 12.0, 72.0);
    assert!(!tooltip_shown(cx));
    hover(cx, 280.0, 280.0);
    hover(cx, 10.0, 70.0);
    assert!(tooltip_shown(cx));
}

#[gpui::test]
fn controlled_tooltip_shows_what_open_says(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let open = open.clone();
        move || {
            div()
                .pt(px(60.0))
                .child(
                    Tooltip::new("hint", "Explained")
                        .open(open.get())
                        .text("Term"),
                )
                .into_any_element()
        }
    });
    assert!(tooltip_shown(cx), "at once, without the delay");
    open.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.executor().advance_clock(Duration::from_millis(150));
    assert!(!tooltip_shown(cx));
}

#[gpui::test]
fn button_tooltip_shows_on_hover(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .pt(px(60.0))
            .child(Button::new("save", "Save").tooltip("Saves a copy"))
            .into_any_element()
    });
    assert!(!tooltip_shown(cx));
    hover(cx, 10.0, 70.0);
    cx.executor().advance_clock(Duration::from_millis(250));
    assert!(tooltip_shown(cx));
}

#[gpui::test]
fn progress_bar_mark_shows_its_label_on_keyboard_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .pt(px(60.0))
            .w(px(300.0))
            .child(
                ProgressBar::new("upload", "Upload")
                    .value(30.0)
                    .mark(ProgressBarMark::new(80.0, "Goal")),
            )
            .into_any_element()
    });
    cx.update(|window, _| window.activate_window());
    assert!(!tooltip_shown(cx));
    press(cx, "tab");
    cx.executor().advance_clock(Duration::from_millis(250));
    assert!(tooltip_shown(cx));
}

#[gpui::test]
fn disabled_segmented_control_explains_itself_on_hover(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let disabled = disabled.clone();
        move || {
            div()
                .pt(px(60.0))
                .child(
                    SegmentedControl::new("view", "View")
                        .value("day")
                        .item(SegmentedControlItem::new("day", "Day"))
                        .item(SegmentedControlItem::new("week", "Week"))
                        .disabled(disabled.get())
                        .disabled_message("Locked while saving"),
                )
                .into_any_element()
        }
    });
    hover(cx, 20.0, 75.0);
    cx.executor().advance_clock(Duration::from_millis(250));
    assert!(!tooltip_shown(cx), "only while disabled");

    disabled.set(true);
    hover(cx, 280.0, 280.0);
    hover(cx, 20.0, 75.0);
    cx.executor().advance_clock(Duration::from_millis(250));
    assert!(tooltip_shown(cx));
}

/// The center of the first icon painted in `color`.
fn icon_center(cx: &mut VisualTestContext, color: impl Fn(&Tokens) -> Color) -> (f32, f32) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let paint = gpui::Background::from(color(cx.tokens()).hsla());
        let scale = window.scale_factor();
        let b = window
            .rendered_scene()
            .paths
            .iter()
            .find_map(|path| {
                let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
                path.append_to(&mut paints, &mut curves, &mut tiles);
                paints
                    .first()
                    .filter(|p| p.color == paint)
                    .map(|p| p.bounds)
            })
            .expect("the icon paints");
        (
            (b.origin.x.0 + b.size.width.0 / 2.0) / scale,
            (b.origin.y.0 + b.size.height.0 / 2.0) / scale,
        )
    })
}

#[gpui::test]
fn label_tooltip_previews_on_hover_and_pins_on_press(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .p(px(60.0))
            .child(
                TextInput::new("name", "Name")
                    .label_tooltip("Shown on your profile")
                    .width(px(240.0)),
            )
            .into_any_element()
    });
    let (x, y) = icon_center(cx, |t| t.color.icon_secondary);
    assert!(!tooltip_shown(cx));
    hover(cx, x, y);
    cx.executor().advance_clock(Duration::from_millis(250));
    assert!(tooltip_shown(cx), "a hover previews it");
    hover(cx, 290.0, 290.0);
    cx.executor().advance_clock(Duration::from_millis(150));
    assert!(!tooltip_shown(cx), "a preview ends with the hover");

    // A press pins it past the hover; a second press closes it.
    hover(cx, x, y);
    click(cx, x, y);
    hover(cx, 290.0, 290.0);
    cx.executor().advance_clock(Duration::from_millis(150));
    assert!(tooltip_shown(cx), "pinned");
    hover(cx, x, y);
    click(cx, x, y);
    assert!(!tooltip_shown(cx), "a second press closes it");

    // Escape and a press outside end the pin too.
    hover(cx, 290.0, 290.0);
    hover(cx, x, y);
    click(cx, x, y);
    assert!(tooltip_shown(cx));
    press(cx, "escape");
    assert!(!tooltip_shown(cx), "Escape closes it");
    click(cx, x, y);
    assert!(tooltip_shown(cx));
    hover(cx, 290.0, 290.0);
    click(cx, 290.0, 290.0);
    cx.executor().advance_clock(Duration::from_millis(150));
    assert!(!tooltip_shown(cx), "a press outside closes it");

    // So does focus leaving.
    hover(cx, x, y);
    click(cx, x, y);
    hover(cx, 290.0, 290.0);
    assert!(tooltip_shown(cx));
    press(cx, "tab");
    cx.executor().advance_clock(Duration::from_millis(150));
    assert!(!tooltip_shown(cx), "focus leaving closes it");
}

#[gpui::test]
fn list_rows_click_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount(cx, {
        let picks = picks.clone();
        move || {
            let row = |id: &'static str| {
                let picks = picks.clone();
                ListItem::new(id, id).on_click(move |_, _, _| picks.borrow_mut().push(id))
            };
            List::new("rows")
                .item(row("a"))
                .item(row("b").disabled(true))
                .item(ListItem::new("static", "Not interactive"))
                .into_any_element()
        }
    });

    click(cx, 20.0, 10.0);
    assert_eq!(*picks.borrow(), ["a"]);
    // The disabled row, second, reports nothing.
    click(cx, 20.0, 50.0);
    assert_eq!(*picks.borrow(), ["a"]);

    // The clickable row is a tab stop that Enter and Space press.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(*picks.borrow(), ["a", "a", "a"]);
}

#[gpui::test]
fn theme_and_mode_switch_at_runtime(cx: &mut TestAppContext) {
    let cx = mount(cx, || Text::new("Hello").into_any_element());

    cx.update(|_, cx| {
        assert_eq!(cx.theme().astryx().name, "astryx");
        assert!(cx.theme().follows_system());

        Theme::set_theme(&themes::MATCHA, cx);
        Theme::set_mode(Mode::Dark, cx);
        assert_eq!(cx.theme().astryx().name, "matcha");
        assert_eq!(cx.theme().mode(), Mode::Dark);
        assert!(!cx.theme().follows_system());
        assert_eq!(cx.tokens(), themes::MATCHA.tokens(Mode::Dark));

        // GPUI Kit's base theme follows, so foundation pieces match.
        let accent = themes::MATCHA.dark.color.accent.hsla();
        assert_eq!(gpui::base::Theme::global(cx).tokens.colors.primary, accent);

        Theme::follow_system(cx);
        assert!(cx.theme().follows_system());
        assert_eq!(cx.theme().astryx().name, "matcha");
    });
}

#[gpui::test]
fn every_component_renders_in_every_theme(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .flex()
            .flex_col()
            .child(Heading::new(1, "Title"))
            .child(Text::new("Code").role(TextRole::Code))
            .child(
                Button::new("b", "Go")
                    .variant(ButtonVariant::Primary)
                    .elevation(Elevation::High),
            )
            .child(Badge::new("New").variant(BadgeVariant::Success))
            .child(
                Banner::new("n", BannerStatus::Warning, "Heads up")
                    .description("Details below")
                    .dismissable(true)
                    .open(true)
                    .elevation(Elevation::Low)
                    .end_content(Button::new("e", "Act"))
                    .child(Text::new("More")),
            )
            .child(Kbd::new("mod+shift+k"))
            .child(
                Card::new()
                    .variant(CardVariant::Muted)
                    .child(Divider::horizontal().label("or")),
            )
            .child(Divider::vertical().variant(DividerVariant::Strong))
            .child(Switch::new("s", "On").checked(true).size(ControlSize::Sm))
            .child(Checkbox::new("c", "On").checked(true))
            .child(Checkbox::new("m", "Some").indeterminate(true))
            .child(
                RadioList::new("r", "Pick")
                    .value("a")
                    .description("One of these")
                    .item(RadioListItem::new("a", "A").description("First"))
                    .item(RadioListItem::new("b", "B").disabled(true)),
            )
            .child(
                ProgressBar::new("p", "Upload")
                    .value(40.0)
                    .value_label(true)
                    .variant(ProgressBarVariant::Warning),
            )
            .child(
                ProgressBar::new("q", "Canceled")
                    .value(30.0)
                    .disabled(true)
                    .mark(ProgressBarMark::new(20.0, "Goal"))
                    .mark(ProgressBarMark::new(60.0, "Stretch")),
            )
            .child(
                SegmentedControl::new("v", "View")
                    .value("a")
                    .item(SegmentedControlItem::new("a", "A"))
                    .item(SegmentedControlItem::new("b", "B").disabled(true))
                    .item(SegmentedControlItem::new("c", "C").label_hidden(true)),
            )
            .child(
                TabList::new("tabs")
                    .value("a")
                    .divider(true)
                    .tab(Tab::new("a", "A").end_content(Badge::new("3")))
                    .tab(Tab::new("b", "B").disabled(true))
                    .tab(
                        Tab::new("c", "C")
                            .icon(div().size_full())
                            .label_hidden(true),
                    ),
            )
            .child(
                TextInput::new("t", "Name")
                    .value("Ada")
                    .optional(true)
                    .status(InputStatus::success("Looks good")),
            )
            .child(
                TextInput::new("u", "Email")
                    .placeholder("you@example.com")
                    .status(InputStatus::warning("Check this")),
            )
            .child(
                TextInput::new("v", "Code")
                    .masked(true)
                    .disabled(true)
                    .status(InputStatus::error("Wrong")),
            )
            .child(
                TextArea::new("w", "Bio")
                    .value("Ada")
                    .max_length(2)
                    .status(InputStatus::warning("Too long")),
            )
            .child(TextArea::new("x", "Notes").disabled(true).rows(1))
            .child(
                Popover::new("o", Button::new("o-trigger", "Open"))
                    .open(true)
                    .content(Text::new("Inside")),
            )
            .child(
                List::new("l")
                    .dividers(true)
                    .list_style(ListStyle::Decimal)
                    .item(
                        ListItem::new("l-a", "A")
                            .description("First")
                            .align(ItemAlign::FirstLine)
                            .selected(true)
                            .on_click(|_, _, _| {}),
                    )
                    .item(
                        ListItem::new("l-b", "B")
                            .disabled(true)
                            .end_content(Badge::new("2")),
                    ),
            )
            .into_any_element()
    });

    for theme in themes::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            cx.update(|window, cx| {
                Theme::set_theme(theme, cx);
                Theme::set_mode(mode, cx);
                window.draw(cx).clear(cx);
            });
        }
    }
}

/// The bounds of the first path painted in `color`, if any, in pixels.
fn path_bounds(
    cx: &mut VisualTestContext,
    color: impl Fn(&Tokens) -> Color,
) -> Option<(f32, f32, f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let paint = gpui::Background::from(color(cx.tokens()).hsla());
        let scale = window.scale_factor();
        window.rendered_scene().paths.iter().find_map(|path| {
            let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
            path.append_to(&mut paints, &mut curves, &mut tiles);
            paints.first().filter(|p| p.color == paint).map(|p| {
                let b = p.bounds;
                (
                    b.origin.x.0 / scale,
                    b.origin.y.0 / scale,
                    b.size.width.0 / scale,
                    b.size.height.0 / scale,
                )
            })
        })
    })
}

fn same_place(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
        .iter()
        .all(|(x, y)| (x - y).abs() < 0.05)
}

#[gpui::test]
fn spinner_turns_and_slows_under_reduced_motion(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Spinner::new("busy")
            .size(SpinnerSize::Xl)
            .into_any_element()
    });
    let arc =
        |cx: &mut VisualTestContext| path_bounds(cx, |t| t.color.accent).expect("the arc paints");
    let turn = cx.update(|_, cx| cx.tokens().motion.duration.slow_min);

    let start = arc(cx);
    cx.executor().advance_clock(turn / 4);
    let quarter = arc(cx);
    assert!(!same_place(start, quarter), "{start:?} {quarter:?}");
    cx.executor().advance_clock(turn * 3 / 4);
    assert!(same_place(start, arc(cx)), "a whole turn comes back");

    // Under reduced motion a turn takes three seconds.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let start = arc(cx);
    cx.executor().advance_clock(turn);
    assert!(!same_place(start, arc(cx)), "it still turns");
    cx.executor().advance_clock(Duration::from_secs(3) - turn);
    assert!(same_place(start, arc(cx)), "one turn in three seconds");
}

#[gpui::test]
fn clear_button_empties_the_field_and_keeps_focus(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ada")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        text_input(&value, &reported, true, |input| {
            input.clear_button(true).loading(true)
        }),
    );
    let cross = |cx: &mut VisualTestContext| path_bounds(cx, |t| t.color.icon_secondary);
    // The spinner shows while loading.
    assert!(path_bounds(cx, |t| t.color.accent).is_some());

    let (x, y, w, h) = cross(cx).expect("the clear button shows with text");
    click(cx, x + w / 2.0, y + h / 2.0);
    assert_eq!(*reported.borrow(), [""]);
    assert_eq!(&*value.borrow(), "");
    assert!(cross(cx).is_none(), "no clear button on an empty field");

    // Focus is back in the field.
    cx.simulate_input("G");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "G");
}

#[gpui::test]
fn disabled_and_read_only_fields_have_no_clear_button(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount_in_root(
            cx,
            text_input(&value, &reported, true, move |input| {
                input
                    .clear_button(true)
                    .disabled(!read_only)
                    .read_only(read_only)
            }),
        );
        assert!(
            path_bounds(cx, |t| t.color.icon_secondary).is_none(),
            "read only: {read_only}"
        );
    }
}

/// The bordered boxes, top to bottom, as (x, y, width, height) in logical
/// pixels: the fields' frames.
fn field_frames(cx: &mut VisualTestContext) -> Vec<(f32, f32, f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut frames: Vec<_> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_widths.top.0 > 0.0)
            .map(|q| {
                let b = q.bounds;
                (
                    b.origin.x.0 / scale,
                    b.origin.y.0 / scale,
                    b.size.width.0 / scale,
                    b.size.height.0 / scale,
                )
            })
            .collect();
        frames.sort_by(|a, b| a.1.total_cmp(&b.1));
        // A border paints as several tiles over the same box.
        frames.dedup();
        frames
    })
}

/// Drag a text area's grip, inside its frame's bottom-right corner, by `dy`.
fn drag_grip(cx: &mut VisualTestContext, (x, y, w, h): (f32, f32, f32, f32), dy: f32) {
    let left = gpui::MouseButton::Left;
    let start = point(px(x + w - 6.0), px(y + h - 6.0));
    cx.simulate_mouse_down(start, left, Modifiers::default());
    cx.simulate_mouse_move(
        start + point(px(0.0), px(dy / 2.0)),
        left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(start + point(px(0.0), px(dy)), left, Modifiers::default());
    cx.simulate_mouse_up(start + point(px(0.0), px(dy)), left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn text_area_grip_drags_only_its_own_height_down_to_one_row(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .flex()
            .flex_col()
            .child(TextArea::new("notes", "Notes").rows(2))
            .child(TextArea::new("bio", "Bio").rows(2))
            .into_any_element()
    });
    let before = field_frames(cx);
    assert_eq!(before.len(), 2, "{before:?}");
    let line = cx.update(|_, cx| cx.tokens().text.body.line_height());

    drag_grip(cx, before[1], 30.0);
    let taller = field_frames(cx);
    assert!(
        (taller[1].3 - (before[1].3 + 30.0)).abs() < 0.5,
        "{taller:?} from {before:?}"
    );
    assert_eq!(taller[0], before[0], "the other field keeps its height");

    // Dragged far up, the field keeps a single row.
    drag_grip(cx, taller[1], -200.0);
    let shortest = field_frames(cx);
    assert!(
        (shortest[1].3 - (before[1].3 - line)).abs() < 0.5,
        "{shortest:?}: one row less than two rows ({before:?})"
    );
    // The height survives a re-render.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(field_frames(cx), shortest);
}
