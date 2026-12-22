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

/// The list follows the page the keys show, and a press on a row leaves it
/// where it stands.
#[gpui::test]
fn the_list_of_pages_follows_the_keys(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx, _) = at_pages(&yard, None, cx);
    let rows: Vec<_> = (1..=14)
        .map(|n| {
            json!({"id": format!("pg-{n:02}"), "title": format!("Page {n}"), "originator": "jo",
                   "version": 1, "published_at": format!("2026-11-{:02}T09:30:00Z", 28 - n),
                   "author": "assembly"})
        })
        .collect();
    yard.answer("Pages", &json!({ "result": rows }).to_string());
    view.update(cx, |v, cx| {
        v.pages.picked = Some("pg-01".into());
        v.read_pages(cx)
    });
    wait(cx, "the pages", |cx| drawn(cx, "page row pg-14"));
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    let in_list = |cx: &mut VisualTestContext, id: &str| {
        cx.run_until_parked();
        let (list, row) = (
            bounds_of(cx, "pages rows"),
            bounds_of(cx, &format!("page row {id}")),
        );
        list.top() <= row.top() && row.bottom() <= list.bottom()
    };
    for n in 2..=14 {
        cx.simulate_keystrokes("down");
        let id = format!("pg-{n:02}");
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |v, _| v.page_shown()), Some(id.clone()));
        assert!(in_list(cx, &id), "{id} is out of view");
    }
    let stands = view.read_with(cx, |v, _| v.pages.rows.offset().y);
    assert!(stands < px(0.));
    assert!(in_list(cx, "pg-13"));
    click_on(cx, "page row pg-13");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| (v.page_shown(), v.pages.rows.offset().y)),
        (Some("pg-13".to_string()), stands)
    );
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

/// The window at 960 wide on the yardmaster's conversation, whose context
/// drawer is a page there; a card waits in it and in Decide.
fn at_a_drawer_s_page<'a>(
    yard: &Yard,
    focus: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let open = json!({"bead": "bead-a", "bead_title": "Move the links",
        "ask": 4, "question": "Send them to build?", "asker": "yardmaster",
        "since": "2026-10-10T11:00:00Z"});
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [open], "decided": []}}).to_string(),
    );
    yard.answer("Bead", &bead_three());
    let mail = "after ask 2 comes ask 4";
    mails(yard, &[mail]);
    let (view, cx) = opened(yard, &[mail], cx);
    cx.simulate_resize(gpui::size(px(960.), px(800.)));
    wait(cx, "the card in the conversation", |cx| {
        drawn(cx, "inline card bead-a 4")
    });
    if !focus.is_empty() {
        cx.simulate_keystrokes(focus);
    }
    click_on(cx, "talk context yardmaster");
    wait(cx, "the drawer", |cx| drawn(cx, "context drawer"));
    assert!(!drawn(cx, "composer"));
    (view, cx)
}

/// The settings opened over a drawer that is a page have the window's keys:
/// the line, which they do not draw, has them back only with the
/// conversation.
#[gpui::test]
fn the_settings_over_a_drawer_s_page_keep_the_keys(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = at_a_drawer_s_page(&yard, "", cx);
    cx.simulate_keystrokes("secondary-,");
    assert!(settings_open(&view, cx));
    assert!(!line_focused(&view, cx));
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
    assert!(drawn(cx, "composer") && line_focused(&view, cx));
}

/// A card opened in Decide from a drawer that is a page has its keys, as one
/// opened from anywhere: the conversation's line does not take them.
#[gpui::test]
fn a_card_opened_from_a_drawer_s_page_has_its_keys(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = at_a_drawer_s_page(&yard, "", cx);
    to_decisions(&view, cx);
    wait(cx, "the card", |cx| {
        !drawn(cx, "context drawer") && open_row(&view, cx).is_some()
    });
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-a".into()))
    );
    assert!(!line_focused(&view, cx));
}

/// A card in the conversation that had the keys as the drawer became a page
/// leaves Esc to the drawer, and has them again after.
#[gpui::test]
fn a_card_with_the_keys_has_them_after_a_drawer_s_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = at_a_drawer_s_page(&yard, "f6", cx);
    cx.simulate_keystrokes("escape");
    wait(cx, "the drawer shut", |cx| !drawn(cx, "context drawer"));
    wait(cx, "the card again", |cx| drawn(cx, "inline card bead-a 4"));
    let at = cx.update(|window, cx| view.read(cx).inline_focused_at(window, cx));
    assert_eq!(at, Some(("bead-a".to_string(), 4)));
}

/// A drawer that is a page hides the conversation, so mail that arrives in it
/// is told of by the system, as under the settings; beside the drawer it is
/// read where it stands.
#[gpui::test]
fn mail_behind_a_drawer_s_page_is_told_of(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let mut set = Settings::default();
    set.notifications.on = true;
    set.write(&file).unwrap();
    cx.update(|cx| {
        bind_keys(cx);
    });
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let told = Told::new();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let view = Footplate::new(yard.client(), "jo".into(), window, cx)
            .kept_in(Some(file.clone()), window, cx)
            .notified_by(Box::new(told.clone()), cx);
        window.focus(&view.line.focus_handle(cx), cx);
        view
    });
    wait(cx, "the conversation", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    click_on(cx, "talk context yardmaster");
    wait(cx, "the drawer", |cx| drawn(cx, "context drawer"));
    yard.emit(&mail_event(22, "yardmaster", "And pushed."));
    wait(cx, "the mail", |cx| texts(&view, cx).len() == 2);
    assert_eq!(told.shown(cx), []);

    cx.simulate_resize(gpui::size(px(960.), px(800.)));
    assert!(drawn(cx, "context drawer") && !drawn(cx, "composer"));
    yard.emit(&mail_event(23, "yardmaster", "Shall I go on?"));
    wait(cx, "the mail", |cx| texts(&view, cx).len() == 3);
    assert_eq!(told.shown(cx).len(), 1);
}
