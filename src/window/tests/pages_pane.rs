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
    // As wide as the person last left it.
    let wide = view.read_with(cx, |v, _| v.inspector.width);
    assert_eq!(bounds_of(cx, "drawer").size.width, px(wide));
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

/// The page `pg-old` as the yard answers it: one version, whose page is
/// `page`.
fn old_page(page: &str) -> String {
    json!({"result": {"id": "pg-old", "title": "Release notes",
    "stage": "published", "status": "open", "notes": [
        {"seq": 2, "kind": "note", "author": "yardmaster", "text": "first cut",
         "at": "2026-11-20T09:30:00Z", "files": [
            {"hash": page, "type": "text/html; charset=utf-8", "bytes": 2048,
             "name": "index.html"}
         ]}
    ]}})
    .to_string()
}

/// What the note box under the page holds.
fn comment_typed(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| {
        let field = v.pages.comment.as_ref().expect("the note box stands");
        field.read(cx).value().to_string()
    })
}

/// What is typed under a page is that page's: another page's box does not
/// hold it, and it stands again as the page comes back.
#[gpui::test]
fn a_comment_typed_for_a_page_stays_with_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    yard.answer_for("Bead", "bead", "pg-old", &old_page(&"ef".repeat(32)));
    yard.answer("AddNote", "{}");
    let (view, cx, _) = at_pages(&yard, None, cx);
    click_on(cx, "page comment box");
    cx.simulate_input("For the summary");
    click_on(cx, "page row pg-old");
    wait(cx, "the older page read", |cx| drawn(cx, "page version 1"));
    assert_eq!(comment_typed(&view, cx), "");
    click_on(cx, "page comment box");
    cx.simulate_keystrokes("enter");
    assert!(yard.asked("AddNote").is_empty());
    cx.simulate_input("For the notes");
    click_on(cx, "page row pg-new");
    wait(cx, "the newer page read", |cx| drawn(cx, "page version 2"));
    assert_eq!(comment_typed(&view, cx), "For the summary");
    click_on(cx, "page comment send");
    wait(cx, "the comment taken", |cx| {
        comment_typed(&view, cx).is_empty()
    });
    let noted = yard.asked("AddNote");
    assert_eq!(noted.len(), 1);
    assert_eq!(noted[0]["bead"], "pg-new");
    assert_eq!(noted[0]["text"], "For the summary");
    click_on(cx, "page row pg-old");
    assert_eq!(comment_typed(&view, cx), "For the notes");
}

/// A comment's answer that comes once another page is shown, or once more
/// was typed, takes nothing typed since out of the box; the comment that
/// went is not offered again.
#[gpui::test]
fn a_comment_s_answer_takes_no_words_typed_since(cx: &mut TestAppContext) {
    let yard = Yard::start();
    yard.answer_for("Bead", "bead", "pg-old", &old_page(&"ef".repeat(32)));
    yard.answer("AddNote", "{}");
    let (view, cx, _) = at_pages(&yard, None, cx);
    let write = |words: &'static str| {
        move |v: &mut Footplate, window: &mut Window, cx: &mut Context<Footplate>| {
            let field = v.pages.comment.clone().unwrap();
            field.update(cx, |field, cx| {
                field.set_value(words.to_string(), window, cx)
            });
        }
    };
    // Sent on one page, and typed on the other before the answer.
    view.update_in(cx, |v, window, cx| {
        write("For the summary")(v, window, cx);
        v.send_comment(cx);
        v.open_page("pg-old".into(), cx);
        v.sync_page_draft(window, cx);
        write("For the notes")(v, window, cx);
    });
    wait(cx, "the comment taken", |cx| {
        view.read_with(cx, |v, _| !v.pages.sending)
    });
    assert_eq!(comment_typed(&view, cx), "For the notes");
    click_on(cx, "page row pg-new");
    assert_eq!(comment_typed(&view, cx), "");
    // Sent, and more typed on the same page before the answer.
    view.update_in(cx, |v, window, cx| {
        write("First")(v, window, cx);
        v.send_comment(cx);
        write("Second")(v, window, cx);
    });
    wait(cx, "the second comment taken", |cx| {
        view.read_with(cx, |v, _| !v.pages.sending)
    });
    assert_eq!(comment_typed(&view, cx), "Second");
    // One the yard refuses stays, with what the yard said of it, on its own
    // page and on no other.
    yard.answer(
        "AddNote",
        r#"{"error": {"code": "error", "message": "the page is retired"}}"#,
    );
    click_on(cx, "page comment send");
    wait(cx, "the refusal", |cx| drawn(cx, "page comment said"));
    assert_eq!(comment_typed(&view, cx), "Second");
    click_on(cx, "page row pg-old");
    assert!(!drawn(cx, "page comment said"));
    assert_eq!(comment_typed(&view, cx), "For the notes");
    click_on(cx, "page row pg-new");
    assert!(drawn(cx, "page comment said"));
    assert_eq!(comment_typed(&view, cx), "Second");
}

/// A list, a page and a page's file that could not be read each say so with
/// what the yard said, and the one press that reads them again.
#[gpui::test]
fn a_read_that_failed_in_pages_is_made_again_on_a_press(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Conversation", r#"{"result": []}"#);
    let refused = |why: &str| json!({"error": {"code": "error", "message": why}}).to_string();
    yard.answer("Pages", &refused("the store is locked"));
    let page = fetch::sha256(PAGE_HTML);
    yard.answer_for("Bead", "bead", "pg-new", &refused("the store is locked"));
    let (view, cx) = opened(&yard, &[], cx);
    let (web, seen) = proved_web();
    view.update(cx, |v, _| v.means.web = web);
    wait(cx, "the yard read", |cx| {
        view.read_with(cx, |v, _| v.model.is_some() && v.down.is_none())
    });
    click_on(cx, "pages tile");
    wait(cx, "the list refused", |cx| drawn(cx, "pages failed"));
    assert!(drawn(cx, "pages failed words"));
    yard.answer("Pages", &page_rows());
    click_on(cx, "pages again");
    wait(cx, "the page refused", |cx| drawn(cx, "page failed"));
    assert!(drawn(cx, "page row pg-new") && !drawn(cx, "pages failed"));
    let read = page_bead(&page, &fetch::sha256(&png()), &"12".repeat(32), &[]);
    yard.answer_for("Bead", "bead", "pg-new", &read);
    click_on(cx, "page again");
    // The yard has no such file yet: the page says so, and Reload and `r`
    // each ask once more.
    wait(cx, "the file refused", |cx| drawn(cx, "page bytes failed"));
    assert!(view.read_with(cx, |v, _| v.page_broken()));
    let asked = yard.blobs_asked().iter().filter(|h| **h == page).count();
    view.update_in(cx, |v, window, cx| window.focus(&v.focus, cx));
    cx.simulate_keystrokes("r");
    wait(cx, "the file asked for again", |cx| {
        drawn(cx, "page bytes failed")
            && yard.blobs_asked().iter().filter(|h| **h == page).count() == asked + 1
    });
    yard.blob(&page, PAGE_HTML);
    click_on(cx, "page reload");
    wait(cx, "the page drawn", |cx| drawn(cx, "page web"));
    assert_eq!(seen.made.borrow().as_slice(), [PAGE_HTML.to_vec()]);
    assert!(!view.read_with(cx, |v, _| v.page_broken()));
}

/// While the place stands it follows the yard: an answer to a comment and a
/// new page show by themselves, and a new version is offered without taking
/// away the one being read.
#[gpui::test]
fn an_open_pages_follows_the_yard(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx, page) = at_pages(&yard, None, cx);
    let (image, file) = (fetch::sha256(&png()), "12".repeat(32));
    let noted = |seq: u64, bead: &str, kind: &str| {
        json!({"seq": seq, "kind": kind, "actor": "yardmaster", "bead": bead, "data": {}})
            .to_string()
    };
    let more: serde_json::Value =
        serde_json::from_str(&page_bead(&page, &image, &file, &[(9, "It can now.")])).unwrap();
    yard.answer_for("Bead", "bead", "pg-new", &more.to_string());
    yard.emit(&noted(31, "pg-new", "noted"));
    wait_reread(cx, "the answer", |cx| drawn(cx, "page comment 9"));
    // A third version: its row stands over the one being read, which stays.
    let mut third = more.clone();
    let notes = third["result"]["notes"].as_array_mut().unwrap();
    let mut version = notes[1].clone();
    version["seq"] = json!(10);
    notes.push(version);
    yard.answer_for("Bead", "bead", "pg-new", &third.to_string());
    yard.emit(&noted(32, "pg-new", "noted"));
    wait_reread(cx, "the third version", |cx| drawn(cx, "page pick 3"));
    assert!(drawn(cx, "page version 2") && !drawn(cx, "page version 3"));
    click_on(cx, "page pick 3");
    assert!(drawn(cx, "page version 3"));
    // A page just published heads the list, and the one shown stays.
    let mut rows: serde_json::Value = serde_json::from_str(&page_rows()).unwrap();
    rows["result"].as_array_mut().unwrap().push(json!(
        {"id": "pg-next", "title": "Landing times", "originator": "jo", "version": 1,
         "published_at": "2026-12-04T09:30:00Z", "author": "yardmaster"}));
    yard.answer("Pages", &rows.to_string());
    yard.emit(&noted(33, "pg-next", "created"));
    wait_reread(cx, "the new page", |cx| drawn(cx, "page row pg-next"));
    assert!(bounds_of(cx, "page row pg-next").bottom() <= bounds_of(cx, "page row pg-new").top());
    assert_eq!(
        view.read_with(cx, |v, _| v.page_shown()).as_deref(),
        Some("pg-new")
    );
    // What an event asks for and does not get leaves the page that stands.
    let refused = r#"{"error": {"code": "error", "message": "the store is locked"}}"#;
    yard.answer("Pages", refused);
    yard.answer_for("Bead", "bead", "pg-new", refused);
    let asked = yard.asked("Pages").len();
    yard.emit(&noted(34, "pg-new", "noted"));
    wait_reread(cx, "the refused reads", |_| {
        yard.asked("Pages").len() > asked
    });
    cx.run_until_parked();
    assert!(drawn(cx, "page version 3") && drawn(cx, "page row pg-next"));
}

/// A comment the yard refuses once the person has gone on is told of where
/// they are: in the toast, naming its page. Under its own page it is said as
/// before, and in no toast.
#[gpui::test]
fn a_comment_refused_out_of_view_is_told_of(cx: &mut TestAppContext) {
    let yard = Yard::start();
    yard.answer_for("Bead", "bead", "pg-old", &old_page(&"ef".repeat(32)));
    let (view, cx, _) = at_pages(&yard, None, cx);
    yard.answer(
        "AddNote",
        r#"{"error": {"code": "error", "message": "the page is retired"}}"#,
    );
    let told = "Your comment on Weekly summary was not sent: the page is retired";
    let notice = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
    };
    click_on(cx, "page comment box");
    cx.simulate_input("For the summary");
    click_on(cx, "page comment send");
    wait(cx, "the refusal", |cx| drawn(cx, "page comment said"));
    assert_eq!(notice(&view, cx), "");
    // Gone on to another page, and then out of the place, before the answer.
    for shut in [false, true] {
        view.update_in(cx, |v, window, cx| {
            v.send_comment(cx);
            assert!(v.pages.sending);
            match shut {
                true => v.toggle_pages(window, cx),
                false => v.open_page("pg-old".into(), cx),
            }
        });
        wait(cx, "the refusal told of", |cx| notice(&view, cx) == told);
        assert!(drawn(cx, "notice"));
        assert!(!drawn(cx, "page comment said"));
        view.update(cx, |v, cx| {
            v.change(cx, |m| {
                m.notice = model::Notice::default();
                Vec::new()
            })
        });
        click_on(
            cx,
            if shut {
                "pages tile"
            } else {
                "page row pg-new"
            },
        );
        wait(cx, "said on its page", |cx| drawn(cx, "page comment said"));
        assert_eq!(comment_typed(&view, cx), "For the summary");
    }
}

/// Leaves the Pages place and comes back to it.
fn reopened(cx: &mut VisualTestContext) {
    click_on(cx, "pages tile");
    assert!(!drawn(cx, "page head"));
    click_on(cx, "pages tile");
}

/// What the place stays on because a newer one came while it was read is let
/// go of with it: opened again it shows the newest, and a press of the page's
/// row its newest version. A page shared with the person heads the list by
/// itself.
#[gpui::test]
fn pages_opened_again_show_the_newest(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx, page) = at_pages(&yard, None, cx);
    let event = |seq: u64, bead: &str, kind: &str| {
        json!({"seq": seq, "kind": kind, "actor": "yardmaster", "bead": bead, "data": {}})
            .to_string()
    };
    let (image, file) = (fetch::sha256(&png()), "12".repeat(32));
    let mut read: serde_json::Value =
        serde_json::from_str(&page_bead(&page, &image, &file, &[])).unwrap();
    let mut versions = |n: usize| {
        let notes = read["result"]["notes"].as_array_mut().unwrap();
        let mut version = notes[1].clone();
        version["seq"] = json!(10 + n);
        notes.push(version);
        read.to_string()
    };
    yard.answer_for("Bead", "bead", "pg-new", &versions(3));
    yard.emit(&event(31, "pg-new", "noted"));
    wait_reread(cx, "the third version", |cx| drawn(cx, "page pick 3"));
    assert!(drawn(cx, "page version 2"));
    click_on(cx, "page row pg-new");
    assert!(drawn(cx, "page version 3"));

    yard.answer_for("Bead", "bead", "pg-new", &versions(4));
    yard.emit(&event(32, "pg-new", "noted"));
    wait_reread(cx, "the fourth version", |cx| drawn(cx, "page pick 4"));
    assert!(drawn(cx, "page version 3"));
    reopened(cx);
    assert!(drawn(cx, "page version 4"));

    // Nobody picked a page, and one shared with them comes to head the list.
    view.update(cx, |v, _| v.pages.picked = None);
    let mut rows: serde_json::Value = serde_json::from_str(&page_rows()).unwrap();
    rows["result"].as_array_mut().unwrap().push(json!(
        {"id": "pg-old-shared", "title": "Landing times", "originator": "ada", "version": 1,
         "published_at": "2026-12-04T09:30:00Z", "author": "ada", "shared": true}));
    yard.answer("Pages", &rows.to_string());
    yard.answer_for("Bead", "bead", "pg-old-shared", &old_page(&page));
    yard.emit(&event(33, "pg-old-shared", "page_shared"));
    wait_reread(cx, "the shared page", |cx| {
        drawn(cx, "page row pg-old-shared")
    });
    let shown = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.page_shown());
    assert_eq!(shown(cx).as_deref(), Some("pg-new"));
    reopened(cx);
    assert_eq!(shown(cx).as_deref(), Some("pg-old-shared"));
    // One the person picked stands as they left it.
    click_on(cx, "page row pg-new");
    click_on(cx, "page pick 1");
    reopened(cx);
    assert_eq!(shown(cx).as_deref(), Some("pg-new"));
    assert!(drawn(cx, "page version 1"));
}

/// A page's file the yard could not give as it went away is asked for again
/// as it is back, with nothing pressed.
#[gpui::test]
fn a_page_s_file_is_read_as_the_yard_is_back(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Conversation", r#"{"result": []}"#);
    yard.answer("Pages", &page_rows());
    let page = fetch::sha256(PAGE_HTML);
    let read = page_bead(&page, &fetch::sha256(&png()), &"12".repeat(32), &[]);
    yard.answer_for("Bead", "bead", "pg-new", &read);
    let (view, cx) = opened(&yard, &[], cx);
    let (web, _seen) = proved_web();
    view.update(cx, |v, _| v.means.web = web);
    wait(cx, "the yard read", |cx| {
        view.read_with(cx, |v, _| v.model.is_some() && v.down.is_none())
    });
    click_on(cx, "pages tile");
    wait(cx, "the file refused", |cx| drawn(cx, "page bytes failed"));
    yard.blob(&page, PAGE_HTML);
    let state = session::load(&yard.client(), "jo").unwrap();
    view.update(cx, |v, cx| v.told(Update::Up(Box::new(state)), cx));
    wait(cx, "the page drawn", |cx| drawn(cx, "page web"));
}

/// Which events the place reads again for, and what.
#[test]
fn an_event_reads_again_only_what_it_is_of() {
    use pages::page_news;
    let shown = Some("pg-new");
    assert_eq!(page_news("noted", "pg-new", shown, true), (true, true));
    assert_eq!(page_news("noted", "pg-old", shown, true), (false, true));
    assert_eq!(page_news("created", "yd-1", shown, false), (false, true));
    assert_eq!(page_news("noted", "yd-1", shown, false), (false, false));
    assert_eq!(page_news("crew_status", "", None, false), (false, false));
    assert_eq!(page_news("created", "", shown, false), (false, false));
    // One not listed yet, or no longer to be.
    assert_eq!(
        page_news("page_shared", "pg-3", shown, false),
        (false, true)
    );
    assert_eq!(
        page_news("page_unshared", "pg-new", shown, true),
        (true, true)
    );
}

/// A page followed at its newest stays where the person reads as a newer
/// version comes, and nowhere else.
#[test]
fn a_new_version_moves_nobody() {
    use pages::stay_on;
    assert_eq!(stay_on(None, 2, 3), Some(2));
    assert_eq!(stay_on(None, 2, 2), None);
    assert_eq!(stay_on(None, 0, 1), None);
    assert_eq!(stay_on(Some(1), 2, 3), None);
}
