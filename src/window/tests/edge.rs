//! Window tests of "Use It From Your Phone", what Pair a Phone is while it
//! connects the yard to its edge, and of the connect it waits on. It is
//! that of a yard of this machine, whose socket is unix's alone.

use super::decide_cards::let_go;
use super::*;

use crate::setup::standin;
/// The window with a stand-in for yardr that says the open yard is not
/// connected to its edge, in the Yard view, once that is read: the stand-in
/// and the pages the window opens.
fn with_no_edge(
    view: &Entity<Footplate>,
    dir: &std::path::Path,
    cx: &mut VisualTestContext,
) -> (PathBuf, Rc<RefCell<Vec<String>>>) {
    let (means, program, pages) = stand_in_means(dir, false);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(false, false));
    wait(cx, "no reading underway", |cx| settled(view, cx));
    view.update(cx, |v, _| {
        v.means = means;
        v.switch_program = None;
        v.switch_path = None;
    });
    edge_is(view, &program, 0, json!({"connected": false}), cx);
    to_people(view, cx);
    (program, pages)
}

/// The switch is read again, with `edge status` ending so.
fn edge_is(
    view: &Entity<Footplate>,
    program: &std::path::Path,
    status: i32,
    says: Value,
    cx: &mut VisualTestContext,
) {
    standin::answers(program, "edge-status", status, &says);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    wait(cx, "the edge read", |cx| settled(view, cx));
}

/// The pairing the yard answers with, for jo's iphone, and its answer
/// where none is open.
fn a_pairing() -> (String, &'static str) {
    let ends = (chrono::Utc::now() + chrono::TimeDelta::minutes(9)).to_rfc3339();
    let open = json!({"result": {"user": "jo", "device": "iphone", "state": "open",
        "expires": ends, "code": "K7QM-2XPD",
        "qr": "https://my.yardr.dev#K7QM-2XPD#jo/airy"}})
    .to_string();
    let none =
        r#"{"error": {"code": "not-found", "message": "an open device pairing: not found"}}"#;
    (open, none)
}

/// Pair a Phone on a yard that is not connected to its edge is "Use It
/// From Your Phone", from the free account to the phone that paired.
/// Enter is its filled button: the account's page, and then Connect,
/// which starts by itself never. The connect shows the edge's key and a
/// code, and opens the page the yard is approved on once, and again by
/// its button. Approved, it folds to a line, and the pairing has its QR,
/// the one code that stands to scan.
#[gpui::test]
fn a_yard_is_connected_on_the_way_to_the_phone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (open, none) = a_pairing();
    yard.answer("DevicePairState", none);
    yard.answer("DevicePairOpen", &open);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let (program, pages) = with_no_edge(&view, dir.path(), cx);
    click_on(cx, "row pairing");
    assert_eq!(people(&view, cx), Some(Selected::Pairing));
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Phone);
    for shown in [
        "phone head",
        "phone later",
        "phone account",
        "edge does",
        "edge connect",
        "phone app qr App Store",
        "phone app qr Google Play",
        "phone pairing waits",
    ] {
        assert!(drawn(cx, shown), "{shown}");
    }
    assert!(!drawn(cx, "pairing name") && !drawn(cx, "pairing edge"));
    assert!(pages.borrow().is_empty());

    let connects = || {
        let calls = standin::calls(&program);
        let connect = "[edge] [connect] [https://my.yardr.dev] [--json]";
        calls.into_iter().filter(move |c| c.starts_with(connect))
    };

    // The account's page is Enter's first, and connects nothing.
    cx.simulate_keystrokes("enter");
    let sign_up = "https://my.yardr.dev/signup";
    assert_eq!(*pages.borrow(), [sign_up]);
    // It is down still, and connects nothing by itself.
    cx.simulate_keystrokes("enter enter");
    assert_eq!(*pages.borrow(), [sign_up]);
    let_go(cx, "enter");
    assert_eq!(connects().count(), 0);
    assert!(view.read_with(cx, |v, _| v.edge_connect.is_none()));
    assert!(drawn(cx, "phone account") && drawn(cx, "edge connect"));
    click_on(cx, "phone account have");
    assert!(drawn(cx, "phone done account") && !drawn(cx, "phone account"));
    assert_eq!(connects().count(), 0);
    // The stores' pages are links too.
    click_on(cx, "phone app App Store");
    click_on(cx, "phone app Google Play");
    assert_eq!(
        pages.borrow()[1..],
        [
            "https://apps.apple.com/app/id6827048068",
            "https://play.google.com/store/apps/details?id=dev.yardr.footplate"
        ]
    );
    pages.borrow_mut().clear();
    cx.simulate_keystrokes("h");
    assert!(drawn(cx, "phone done app"));

    // Not Now and Esc both go to the yardmaster. Reopening the row starts
    // the pane over, even after the account and app parts were marked.
    for way in ["button", "esc"] {
        match way {
            "button" => click_on(cx, "phone later"),
            _ => cx.simulate_keystrokes("escape"),
        }
        assert_eq!(
            open_row(&view, cx),
            Some(Selected::Conversation("yardmaster".into())),
            "{way}"
        );
        cx.simulate_input("hi");
        assert_eq!(typed(&view, cx), "hi", "{way}");
        cx.simulate_keystrokes("backspace backspace");
        to_people(&view, cx);
        click_on(cx, "row pairing");
        assert!(drawn(cx, "phone account") && drawn(cx, "phone app qr App Store"));
        assert!(!drawn(cx, "phone done account") && !drawn(cx, "phone done app"));
    }
    assert_eq!(connects().count(), 0);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    assert_eq!(*pages.borrow(), [sign_up]);
    pages.borrow_mut().clear();
    click_on(cx, "phone account have");

    // Enter connects now, as the button does.
    standin::edge_connect(
        &program,
        Some(&standin::edge_code()),
        &standin::edge_connected(),
    );
    cx.simulate_keystrokes("enter");
    assert!(drawn(cx, "edge asking") || drawn(cx, "edge code"));
    wait(cx, "the code", |cx| drawn(cx, "edge code"));
    for shown in ["edge key", "edge yard key", "edge left", "edge stop"] {
        assert!(drawn(cx, shown), "{shown}");
    }
    view.read_with(cx, |v, _| {
        let code = v.edge_connect.as_ref().unwrap().code.as_ref().unwrap();
        assert_eq!(code.code, "WQ4F-7K2M");
        assert_eq!(code.edge_key, "ZWRnZQ==");
    });
    let page = "https://my.yardr.dev/connect";
    assert_eq!(*pages.borrow(), [page]);
    // The Enter that connected is down still, and opens it no second time.
    cx.simulate_keystrokes("enter enter");
    assert_eq!(*pages.borrow(), [page]);
    let_go(cx, "enter");
    click_on(cx, "edge open");
    assert_eq!(*pages.borrow(), [page, page]);
    // The yard takes a connect from its operator alone, whatever the
    // login is called.
    assert!(connects().all(|call| call.ends_with("[--actor=jo]")));
    assert_eq!(connects().count(), 1);

    let reads = yard.asked("DevicePairState").len();
    standin::answers(&program, "edge-status", 0, &standin::edge_connected());
    standin::edge_go(&program);
    wait(cx, "the connect folded", |cx| drawn(cx, "phone done edge"));
    wait(cx, "the switch read again", |cx| settled(&view, cx));
    assert_eq!(people(&view, cx), Some(Selected::Pairing));
    assert!(view.read_with(cx, |v, _| v.edge_connect.is_none()));
    wait(cx, "the pairing read again", |_| {
        yard.asked("DevicePairState").len() > reads
    });
    assert_eq!(pages.borrow().len(), 2);

    // Start at login is offered only until the yard is set to start
    // with the computer.
    standin::answers(&program, "up", 0, &json!({"up": true, "parts": []}));
    standin::answers(&program, "status", 0, &standin::status(false, true));
    cx.simulate_keystrokes("s");
    wait(cx, "the yard starting with the computer", |cx| {
        settled(&view, cx) && drawn(cx, "phone done login")
    });
    assert!(!drawn(cx, "phone login"));

    // The pairing's own form, and its QR alone while it is open.
    assert!(drawn(cx, "phone app qr App Store"));
    yard.answer("DevicePairState", &open);
    cx.simulate_keystrokes("i");
    cx.simulate_input("iphone");
    cx.simulate_keystrokes("enter");
    wait(cx, "the pairing's QR", |cx| drawn(cx, "pairing qr"));
    assert!(drawn(cx, "pairing code") && drawn(cx, "phone app App Store"));
    assert!(!drawn(cx, "phone app qr App Store") && !drawn(cx, "phone app qr Google Play"));

    // The phone paired: its part folds, and Done goes to the yardmaster.
    yard.answer("DevicePairState", none);
    yard.emit(r#"{"seq": 21, "kind": "device_added", "actor": "jo", "data": {"user": "jo", "device": "iphone"}}"#);
    wait(cx, "the phone paired", |cx| drawn(cx, "phone done pairing"));
    assert!(drawn(cx, "phone done app") && !drawn(cx, "phone later"));
    click_on(cx, "phone done");
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Conversation("yardmaster".into()))
    );
    // Opened again, the connected yard has the pairing alone.
    to_people(&view, cx);
    click_on(cx, "row pairing");
    assert!(drawn(cx, "pairing head") && !drawn(cx, "phone head"));
    assert!(drawn(cx, "pairing edge"));
    assert_eq!(notice(&view, cx), "");
}

/// Pair a Phone is "Use It From Your Phone" only where yardr said the
/// yard is not connected, and no phone reaches it otherwise. After a
/// reading that failed, on a connected yard and on one with an address
/// of its own it is the pairing, with yardr's words at its foot where it
/// has some.
#[gpui::test]
fn pair_a_phone_connects_only_a_yard_known_not_to_be_connected(cx: &mut TestAppContext) {
    let own_dir = tempfile::tempdir().unwrap();
    let own = Yard::start();
    a_yard_of_jo(&own);
    own.answer(
        "Settings",
        r#"{"result": {"operator": "jo", "hook_addr": "100.64.0.7:8790"}}"#,
    );
    let (own_view, cx) = opened(&own, &["Shall I land it?"], cx);
    let _ = with_no_edge(&own_view, own_dir.path(), cx);
    click_on(cx, "row pairing");
    assert!(drawn(cx, "pairing head") && !drawn(cx, "phone head"));
    assert!(drawn(cx, "pairing name"));

    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_people(&view, cx);
    let steps = |cx: &mut VisualTestContext| (drawn(cx, "phone head"), drawn(cx, "pairing head"));
    click_on(cx, "row pairing");
    assert_eq!(steps(cx), (false, true));
    let (program, _) = with_no_edge(&view, dir.path(), cx);
    assert_eq!(steps(cx), (true, false), "known while the row is open");
    edge_is(
        &view,
        &program,
        1,
        json!({"error": "the yard has no server"}),
        cx,
    );
    assert_eq!(steps(cx), (false, true));
    assert!(drawn(cx, "pairing edge"));
    view.read_with(cx, |v, _| {
        let line = v.model.as_ref().unwrap().edge_line();
        assert_eq!(line, Some(Err("the yard has no server")));
    });
    edge_is(&view, &program, 0, json!({"connected": false}), cx);
    assert_eq!(steps(cx), (true, false));

    // A reading that began before a connect ended says the yard is not
    // connected still, and does not take the connect back.
    let connected = serde_json::from_value(standin::edge_connected()).unwrap();
    view.update(cx, |v, cx| {
        v.refresh_switch(cx);
        v.edge_said(crate::setup::EdgeSaid::Done(connected), cx);
    });
    wait(cx, "the older reading in", |cx| settled(&view, cx));
    assert!(drawn(cx, "phone done edge"));
    edge_is(&view, &program, 0, standin::edge_connected(), cx);
    click_on(cx, "row teammates");
    click_on(cx, "row pairing");
    assert_eq!(steps(cx), (false, true));
    assert!(drawn(cx, "pairing edge"));
}

/// A connect ends as yardr says: at once where the edge knows the yard
/// and asks for no approval, and in yardr's words where it fails,
/// before a code or after one, with Try Again. Stop, Esc, another row and
/// another view each end the yardr that waits.
#[gpui::test]
fn a_connect_to_the_edge_ends_as_yardr_says_or_as_it_is_left(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let (program, pages) = with_no_edge(&view, dir.path(), cx);
    let code = standin::edge_code();
    let failed = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.edge_failed.clone())
    };
    click_on(cx, "row pairing");
    click_on(cx, "phone account have");

    // Refused before a code, and Try Again refused after one.
    let refused = json!({"error": "the edge does not answer: nothing was written"});
    standin::edge_connect(&program, None, &refused);
    standin::edge_go(&program);
    click_on(cx, "edge connect");
    wait(cx, "the refusal", |cx| drawn(cx, "edge failed"));
    assert_eq!(
        failed(&view, cx).as_deref(),
        Some("the edge does not answer: nothing was written")
    );
    assert!(pages.borrow().is_empty());
    let nobody = json!({"error": "nobody approved this yard within 15m"});
    standin::edge_connect(&program, Some(&code), &nobody);
    click_on(cx, "edge again");
    wait(cx, "the code", |cx| drawn(cx, "edge code"));
    assert!(!drawn(cx, "edge failed"));
    standin::edge_go(&program);
    wait(cx, "nobody approved it", |cx| drawn(cx, "edge failed"));
    assert_eq!(
        failed(&view, cx).as_deref(),
        Some("nobody approved this yard within 15m")
    );
    assert!(!drawn(cx, "edge code"));

    // Left while it waits, each way: the yardr that waited is gone, and
    // the pane is as it was before Connect.
    for way in ["stop", "esc", "row", "view"] {
        standin::edge_connect(&program, Some(&code), &standin::edge_connected());
        cx.simulate_keystrokes("enter");
        let_go(cx, "enter");
        wait(cx, "the code", |cx| drawn(cx, "edge code"));
        assert!(standin::edge_waits(&program), "{way}");
        match way {
            "stop" => click_on(cx, "edge stop"),
            // The page stays: the next Esc is the view's.
            "esc" => {
                cx.simulate_keystrokes("escape");
                assert_eq!(people(&view, cx), Some(Selected::Pairing));
            }
            "row" => click_on(cx, "row teammates"),
            _ => cx.simulate_keystrokes("secondary-,"),
        }
        wait(cx, "the yardr that waited gone", |_| {
            !standin::edge_waits(&program)
        });
        if way == "view" {
            cx.simulate_keystrokes("escape");
            to_people(&view, cx);
        }
        if matches!(way, "row" | "view") {
            click_on(cx, "row pairing");
            click_on(cx, "phone account have");
        }
        assert!(drawn(cx, "edge connect"), "{way}");
        assert!(!drawn(cx, "edge code"), "{way}");
        assert_eq!(failed(&view, cx), None, "{way}");
    }

    // An edge that knows the yard asks for no approval: no code, no
    // page, and the yard is connected.
    let opened = pages.borrow().len();
    let mut keys = code.clone();
    for asked in ["code", "connect_url", "expires"] {
        keys.as_object_mut().unwrap().remove(asked);
    }
    standin::edge_connect(&program, Some(&keys), &standin::edge_connected());
    standin::answers(&program, "edge-status", 0, &standin::edge_connected());
    standin::edge_go(&program);
    click_on(cx, "edge connect");
    wait(cx, "the connect folded", |cx| drawn(cx, "phone done edge"));
    assert!(drawn(cx, "pairing name"));
    assert_eq!(pages.borrow().len(), opened);
}

/// Opening another yard ends a connect that waits, and the yard left
/// is offered it again when it is back.
#[gpui::test]
fn another_yard_opened_ends_a_connect_to_the_edge(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let near = Yard::start();
    a_yard_of_jo(&near);
    let second = Yard::start();
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), true, cx);
    let (program, _) = with_no_edge(&view, dir.path(), cx);
    click_on(cx, "row pairing");
    let code = standin::edge_code();
    standin::edge_connect(&program, Some(&code), &standin::edge_connected());
    click_on(cx, "edge connect");
    wait(cx, "the code", |cx| drawn(cx, "edge code"));
    assert!(standin::edge_waits(&program));
    view.update_in(cx, |v, window, cx| v.switch_to("second home", window, cx));
    assert!(view.read_with(cx, |v, _| v.edge_connect.is_none()));
    wait(cx, "the yardr that waited gone", |_| {
        !standin::edge_waits(&program)
    });
    view.update_in(cx, |v, window, cx| v.switch_to("this machine", window, cx));
    to_people(&view, cx);
    wait(cx, "the yard back", |cx| drawn(cx, "row pairing"));
    click_on(cx, "row pairing");
    wait(cx, "the connect offered again", |cx| {
        drawn(cx, "edge connect")
    });
    assert!(!drawn(cx, "edge code"));
}
