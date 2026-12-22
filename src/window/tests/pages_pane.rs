//! Window tests of the Pages place.

use super::*;

/// The window at the Pages place with the page `page_bead` answers, no web
/// view drawing it and no web view set where `base` is none.
fn at_pages<'a>(
    yard: &Yard,
    base: Option<&str>,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext, String) {
    a_yard_of_jo(yard);
    let (page, file) = ("ab".repeat(32), "12".repeat(32));
    let image = fetch::sha256(&png());
    yard.blob(&image, &png());
    yard.answer("Pages", &page_rows());
    yard.answer_for(
        "Bead",
        "bead",
        "pg-new",
        &page_bead(&page, &image, &file, &[]),
    );
    let web: Rc<dyn Fn() -> pages::Engine> = Rc::new(|| pages::Engine::None);
    let (view, cx) = pages_drawn_by(yard, web, cx);
    if let Some(base) = base {
        set_view(&view, cx, base);
    }
    wait(cx, "the page read", |cx| drawn(cx, "page version 2"));
    (view, cx, page)
}

/// The list is as wide as the Yard place's, and each page is a row of two
/// lines.
#[gpui::test]
fn the_pages_stand_in_a_list_of_two_line_rows(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_view, cx, _) = at_pages(&yard, None, cx);
    let (new, old) = (
        bounds_of(cx, "page row pg-new"),
        bounds_of(cx, "page row pg-old"),
    );
    assert_eq!(new.size.height, px(metrics::ROW_TWO));
    assert_eq!(old.size.height, px(metrics::ROW_TWO));
    assert!(new.bottom() <= old.top());
    let head = bounds_of(cx, "page head");
    assert_eq!(head.left(), px(RAIL + metrics::AGENTS_LIST));
    assert!(new.left() >= px(RAIL) && new.right() <= head.left());
}

/// Where the yard has no web view the page says the way there, and one press
/// leads to Connection. The yard of this machine has its usual one, so the
/// row is gone.
#[gpui::test]
fn a_page_with_no_web_view_leads_to_connection(cx: &mut TestAppContext) {
    let mut other = cx.clone();
    let far = Yard::start_tcp();
    a_far_yard_of_jo(&far);
    let (page, file) = ("ab".repeat(32), "12".repeat(32));
    let image = fetch::sha256(&png());
    far.blob(&image, &png());
    far.answer("Pages", &page_rows());
    far.answer_for(
        "Bead",
        "bead",
        "pg-new",
        &page_bead(&page, &image, &file, &[]),
    );
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("footplate/settings.json");
    Settings {
        yards: vec![settings::Yard::far("far", far.address(), "yard-far.token")],
        open: "far".to_string(),
        ..Settings::default()
    }
    .write(&kept)
    .unwrap();
    yard::keep_token(
        &dir.path().join("footplate/yard-far.token"),
        crate::fake::TOKEN,
    )
    .unwrap();
    let env = Env {
        socket: dir.path().join("yard.sock"),
        ..Env::default()
    };
    let (view, cx) = opened_at(env, &kept, cx);
    wait(cx, "the yard's conversation", |cx| {
        texts(&view, cx) == ["From afar."]
    });
    click_on(cx, "pages tile");
    wait(cx, "the page read", |cx| drawn(cx, "page version 2"));
    let set = format!("page set address {page}");
    assert!(drawn(cx, &set));
    click_on(cx, &set);
    assert!(view.read_with(cx, |v, _| v.agents_shown() && !v.pages_shown()));
    assert_eq!(
        view.read_with(cx, |v, _| v.yard_entry()),
        YardEntry::Connection
    );

    let yard = Yard::start();
    let base = view_acting_as(Some("jo"));
    let (_view, cx, page) = at_pages(&yard, Some(&base), &mut other);
    assert!(!drawn(cx, &format!("page set address {page}")));
}

/// Of the versions one is open at a time, the newest at first, and a press
/// on another's row opens that one in its place.
#[gpui::test]
fn one_version_is_open_at_a_time(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_view, cx, _) = at_pages(&yard, None, cx);
    assert!(drawn(cx, "page version 2") && !drawn(cx, "page version 1"));
    let (newer, older) = (bounds_of(cx, "page pick 2"), bounds_of(cx, "page pick 1"));
    assert!(newer.bottom() <= older.top());
    click_on(cx, "page pick 1");
    assert!(drawn(cx, "page version 1") && !drawn(cx, "page version 2"));
}

/// Of the three places a context drawer stands in, the list goes first and
/// the pane last; nothing is drawn over either, and Esc gives both back with
/// what was typed.
#[gpui::test]
fn a_context_drawer_gives_way_by_the_list_first(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the conversation", |cx| {
        drawn(cx, "talk context yardmaster")
    });
    click_on(cx, "composer");
    cx.simulate_input("Not yet");
    for (wide, list, pane) in [
        (1280., true, true),
        (1100., false, true),
        (960., false, false),
    ] {
        cx.simulate_resize(gpui::size(px(wide), px(800.)));
        wait(cx, "the conversation's head", |cx| {
            drawn(cx, "talk context yardmaster")
        });
        click_on(cx, "talk context yardmaster");
        wait(cx, "the drawer", |cx| drawn(cx, "context drawer"));
        let drawer = bounds_of(cx, "context drawer");
        assert_eq!(drawer.right(), px(wide), "{wide}");
        assert_eq!(view.read_with(cx, |v, _| v.list_stands()), list, "{wide}");
        assert_eq!(drawn(cx, "composer"), pane, "{wide}");
        if pane {
            assert_eq!(drawer.size.width, px(metrics::CONTEXT_WIDTH), "{wide}");
            assert!(bounds_of(cx, "composer").right() <= drawer.left(), "{wide}");
        } else {
            assert_eq!(drawer.left(), px(RAIL), "{wide}");
        }
        cx.simulate_keystrokes("escape");
        wait(cx, "the drawer shut", |cx| !drawn(cx, "context drawer"));
        assert!(view.read_with(cx, |v, _| v.list_stands()), "{wide}");
        assert_eq!(typed(&view, cx), "Not yet", "{wide}");
        // The line has the keys again.
        assert!(line_focused(&view, cx), "{wide}");
    }
}

/// A window made narrow under the bead drawer keeps the drawer, and its way
/// out, inside it.
#[gpui::test]
fn the_bead_drawer_stays_in_a_window_made_narrow(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    view.update(cx, |v, cx| {
        v.drawer = Some("yd-1".to_string());
        cx.notify();
    });
    wait(cx, "the drawer", |cx| drawn(cx, "drawer"));
    assert_eq!(
        bounds_of(cx, "drawer").size.width,
        px(metrics::DRAWER_WIDTH)
    );
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    wait(cx, "the drawer's way out", |cx| drawn(cx, "drawer close"));
    assert!(bounds_of(cx, "drawer").right() <= px(WINDOW_MIN));
    assert!(bounds_of(cx, "drawer close").right() <= px(WINDOW_MIN));
    click_on(cx, "drawer close");
    assert!(!drawn(cx, "drawer"));
}
