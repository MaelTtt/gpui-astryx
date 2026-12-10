//! Headless navigation through the gallery's pages.

// GPUI's test macro expands to `gpui::` paths.
extern crate gpui_kit as gpui;

use gallery::{Gallery, Page, Template};
use gpui_astryx::{
    Entity, Modifiers, TestAppContext, VisualTestContext, px, size, test::TestQueryExt as _,
};

fn mount(cx: &mut TestAppContext) -> (Entity<Gallery>, &mut VisualTestContext) {
    cx.update(gpui_astryx::init);
    let (gallery, cx) = cx.add_window_view(|_, _| Gallery::new());
    cx.simulate_resize(size(px(1280.0), px(860.0)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (gallery, cx)
}

/// Clicks the one element named `label` whose center passes `filter`.
fn click_label(cx: &mut VisualTestContext, label: &str, filter: impl Fn(f32) -> bool) {
    let center = cx.update(|window, _| {
        let matches: Vec<_> = window
            .find_all_by_label(label)
            .into_iter()
            .map(|element| element.bounds().center())
            .filter(|center| filter(f32::from(center.x)))
            .collect();
        assert_eq!(matches.len(), 1, "one element named {label:?}: {matches:?}");
        matches[0]
    });
    cx.simulate_click(center, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn page(gallery: &Entity<Gallery>, cx: &mut VisualTestContext) -> Page {
    gallery.read_with(cx, |gallery, _| gallery.page().clone())
}

#[gpui::test]
fn the_gallery_navigates_between_its_pages(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    assert_eq!(
        page(&gallery, cx),
        Page::Components(None),
        "opens on the library"
    );

    click_label(cx, "Open Button", |_| true);
    assert_eq!(
        page(&gallery, cx),
        Page::Components(Some("Button".into())),
        "a tile opens its component's page"
    );

    // The sidebar is the 220px column on the left.
    click_label(cx, "Avatar", |x| x < 220.0);
    assert_eq!(page(&gallery, cx), Page::Components(Some("Avatar".into())));
    click_label(cx, "Overview", |x| x < 220.0);
    assert_eq!(page(&gallery, cx), Page::Components(None));

    click_label(cx, "Templates", |_| true);
    assert_eq!(page(&gallery, cx), Page::Templates(None));
    click_label(cx, "Login", |_| true);
    let dashboard = cx.update(|window, _| {
        window
            .try_find_by_label("Open the Dashboard template")
            .is_some()
    });
    assert!(!dashboard, "the Login filter hides the Dashboard card");
    click_label(cx, "Open the Login template", |_| true);
    assert_eq!(page(&gallery, cx), Page::Templates(Some(Template::Login)));

    click_label(cx, "← Templates", |_| true);
    assert_eq!(page(&gallery, cx), Page::Templates(None));
    click_label(cx, "Components", |_| true);
    assert_eq!(page(&gallery, cx), Page::Components(None));
}

#[test]
fn pages_parse_from_their_names() {
    assert_eq!(Page::parse("components"), Some(Page::Components(None)));
    assert_eq!(
        Page::parse("components/Button"),
        Some(Page::Components(Some("Button".into())))
    );
    assert_eq!(Page::parse("templates"), Some(Page::Templates(None)));
    assert_eq!(
        Page::parse("templates/dashboard"),
        Some(Page::Templates(Some(Template::Dashboard)))
    );
    assert_eq!(Page::parse("templates/unknown"), None);
    assert_eq!(Page::parse("home"), None);
}
