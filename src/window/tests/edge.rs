//! Window tests of Reach This Yard From Anywhere, the Yard view's page that
//! connects the yard to its edge, and of the connect it waits on. The page is
//! that of a yard of this machine, whose socket is unix's alone.

use super::decide_cards::let_go;
use super::*;

use crate::setup::standin;
use crate::window::commands::Id;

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

/// A yard of this machine that is not connected to its edge has the row
/// that connects it. Its page shows the edge's key and a code, opens
/// the page the yard is approved on once, and again by its button; the
/// approval takes the row away and leaves Pair a Phone open, its
/// pairing read again, saying where the yard is reached.
#[gpui::test]
fn a_yard_is_connected_to_its_edge_from_its_row(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let (program, pages) = with_no_edge(&view, dir.path(), cx);
    assert!(drawn(cx, "row edge"));
    click_on(cx, "row pairing");
    assert!(!drawn(cx, "pairing edge"));
    click_on(cx, "row edge");
    assert_eq!(people(&view, cx), Some(Selected::Edge));
    assert!(cx.update(|window, cx| view.read(cx).can(Id::OpenEdge, window, cx)));
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Edge);
    assert!(drawn(cx, "edge does") && drawn(cx, "edge connect"));
    assert!(pages.borrow().is_empty());

    // Enter connects, as the button does.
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
    assert!(standin::calls(&program).iter().any(|call| {
        call.starts_with("[edge] [connect] [https://my.yardr.dev] [--json]")
            && call.ends_with("[--actor=jo]")
    }));

    let reads = yard.asked("DevicePairState").len();
    standin::answers(&program, "edge-status", 0, &standin::edge_connected());
    standin::edge_go(&program);
    wait(cx, "the pairing's page", |cx| {
        people(&view, cx) == Some(Selected::Pairing)
    });
    wait(cx, "the switch read again", |cx| settled(&view, cx));
    assert!(!drawn(cx, "row edge"));
    assert!(!cx.update(|window, cx| view.read(cx).can(Id::OpenEdge, window, cx)));
    assert!(drawn(cx, "pairing edge"));
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.model.as_ref().unwrap().edge_line(),
            Some(Ok("Connected to my.yardr.dev as jo/airy".to_string()))
        );
        assert!(v.edge_connect.is_none());
    });
    wait(cx, "the pairing read again", |_| {
        yard.asked("DevicePairState").len() > reads
    });
    assert_eq!(pages.borrow().len(), 2);
    assert_eq!(notice(&view, cx), "");
}

/// The row stands only where yardr said the yard is not connected: a
/// reading that failed offers none, with yardr's words at the foot of
/// Pair a Phone, and a connected yard has none. One that is open goes
/// with the reading that says so.
#[gpui::test]
fn the_edge_s_row_stands_for_a_yard_known_not_to_be_connected(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_people(&view, cx);
    assert!(drawn(cx, "row pairing") && !drawn(cx, "row edge"));
    let (program, _) = with_no_edge(&view, dir.path(), cx);
    click_on(cx, "row edge");
    edge_is(
        &view,
        &program,
        1,
        json!({"error": "the yard has no server"}),
        cx,
    );
    assert!(!drawn(cx, "row edge") && !drawn(cx, "edge head"));
    click_on(cx, "row pairing");
    assert!(drawn(cx, "pairing edge"));
    view.read_with(cx, |v, _| {
        let line = v.model.as_ref().unwrap().edge_line();
        assert_eq!(line, Some(Err("the yard has no server")));
    });
    edge_is(&view, &program, 0, json!({"connected": false}), cx);
    assert!(drawn(cx, "row edge") && !drawn(cx, "pairing edge"));
    edge_is(&view, &program, 0, standin::edge_connected(), cx);
    assert!(!drawn(cx, "row edge") && drawn(cx, "pairing edge"));

    // A reading that began before a connect ended says the yard is not
    // connected still, and does not bring the row back.
    edge_is(&view, &program, 0, json!({"connected": false}), cx);
    assert!(drawn(cx, "row edge"));
    let connected = serde_json::from_value(standin::edge_connected()).unwrap();
    view.update(cx, |v, cx| {
        v.refresh_switch(cx);
        v.edge_said(crate::setup::EdgeSaid::Done(connected), cx);
    });
    wait(cx, "the older reading in", |cx| settled(&view, cx));
    assert!(!drawn(cx, "row edge") && drawn(cx, "pairing edge"));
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
    click_on(cx, "row edge");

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
                assert_eq!(people(&view, cx), Some(Selected::Edge));
            }
            "row" => click_on(cx, "row pairing"),
            _ => cx.simulate_keystrokes("secondary-,"),
        }
        wait(cx, "the yardr that waited gone", |_| {
            !standin::edge_waits(&program)
        });
        match way {
            "row" => click_on(cx, "row edge"),
            "view" => {
                cx.simulate_keystrokes("escape");
                if !agents_open(&view, cx) {
                    to_people(&view, cx);
                    click_on(cx, "row edge");
                }
            }
            _ => {}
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
    wait(cx, "the pairing's page", |cx| {
        people(&view, cx) == Some(Selected::Pairing)
    });
    assert!(!drawn(cx, "row edge") && drawn(cx, "pairing edge"));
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
    click_on(cx, "row edge");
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
    wait(cx, "the row offered again", |cx| drawn(cx, "row edge"));
    assert!(!drawn(cx, "edge code"));
}
