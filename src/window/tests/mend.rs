//! Window tests of what is put right without a terminal: on the yard's own
//! machine by its yardr, elsewhere by asking its yardmaster.
// The stand-in yardr is a shell script.
#![cfg(unix)]

use super::*;
use crate::setup::standin;

/// A yardr of this machine for the window, which does what it is told.
fn with_yardr(
    dir: &std::path::Path,
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> std::path::PathBuf {
    let program = standin::make(dir);
    for command in [
        "crew-start",
        "source-revoke",
        "peer-allow",
        "web-start",
        "web-open",
    ] {
        standin::answers(&program, command, 0, &json!({}));
    }
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    cx.run_until_parked();
    program
}

fn told(program: &std::path::Path) -> Vec<String> {
    let mut calls = standin::calls(program);
    calls.retain(|call| {
        ["[crew] [start]", "[source]", "[peer]", "[web]"]
            .iter()
            .any(|of| call.starts_with(of))
    });
    calls
}

fn stopped(yard: &Yard) {
    a_yard_of_jo(yard);
    yard.answer(
        "Crew",
        r#"{"result": [{"name": "yardmaster", "enabled": true, "state": "stopped"}]}"#,
    );
    yard.answer(
        "Conversation",
        &json!({"result": [
            {"seq": 14, "at": "2026-10-13T09:33:00Z", "from": "jo", "to": "yardmaster", "text": "Land it.", "read": false},
        ]})
        .to_string(),
    );
}

/// A crew member that does not run has Start under the mail that waits for it,
/// in the command's place, and a refusal is said with yardr's words.
#[gpui::test]
fn a_crew_member_is_started_from_the_mail_that_waits(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    stopped(&yard);
    let (view, cx) = opened(&yard, &["Land it."], cx);
    let program = with_yardr(dir.path(), &view, cx);
    assert!(drawn(cx, "standing 14 mend") && !drawn(cx, "standing 14 command"));
    standin::answers(&program, "crew-start.1", 1, &json!({"error": "locked"}));
    click_on(cx, "standing 14 mend");
    wait(cx, "the refusal", |cx| {
        notice(&view, cx) == "yardmaster was not started: locked."
    });
    click_on(cx, "standing 14 mend");
    wait(cx, "started", |cx| {
        notice(&view, cx) == "yardmaster is starting"
    });
    let calls = told(&program);
    assert_eq!(calls.len(), 2);
    assert!(
        calls[1].ends_with("[--actor=jo] [--] [yardmaster]"),
        "{calls:?}"
    );
}

/// A grant is taken back in its row, once it was asked there.
#[gpui::test]
fn a_grant_is_taken_back_in_its_row(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    a_yard_of_jo(&yard);
    let grants = json!({"result": [{"source": "crm", "crew": "yardmaster", "as": "ada",
        "calls": ["send"], "at": "2026-10-17T19:04:00Z", "by": "jo"}]});
    yard.answer("SourceGrants", &grants.to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let program = with_yardr(dir.path(), &view, cx);
    to_people(&view, cx);
    click_on(cx, "row grants");
    let at = "grants crm send yardmaster";
    wait(cx, "the grant", |cx| drawn(cx, &format!("{at} take")));
    click_on(cx, &format!("{at} take"));
    click_on(cx, &format!("{at} keep"));
    assert!(!drawn(cx, &format!("{at} take now")));
    assert!(told(&program).is_empty());
    click_on(cx, &format!("{at} take"));
    yard.answer("SourceGrants", r#"{"result": []}"#);
    click_on(cx, &format!("{at} take now"));
    wait(cx, "it gone", |cx| drawn(cx, "grants empty"));
    let calls = told(&program);
    assert_eq!(calls.len(), 1);
    assert!(calls[0].starts_with("[source] [revoke] [--crew=yardmaster] [--as=ada]"));
    assert!(calls[0].ends_with("[--] [crm] [send]"));
}

/// Mail to a linked yard is allowed from the conversation it is kept from.
#[gpui::test]
fn mail_to_a_linked_yard_is_allowed_where_it_is_held(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    a_yard_of_jo(&yard);
    let peers = |send: Value| {
        json!({"result": [{"name": "north", "send": send, "receive": ["mail"],
            "said": {"roster": [{"name": "clerk", "kind": "crew", "role": "Keeps the books",
                "mail": true}], "at": "2026-10-08T09:30:00Z"}}]})
        .to_string()
    };
    yard.answer("Peers", &peers(json!([])));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let program = with_yardr(dir.path(), &view, cx);
    click_on(cx, "row clerk@north");
    wait(cx, "what holds the mail", |cx| drawn(cx, "talk held mend"));
    yard.answer("Peers", &peers(json!(["mail"])));
    click_on(cx, "talk held mend");
    wait(cx, "it let through", |cx| !drawn(cx, "talk held"));
    assert!(told(&program)[0].starts_with("[peer] [allow] [--send=mail]"));
}

/// The web view is started from where a page waits for it, as the person.
#[gpui::test]
fn the_web_view_is_started_where_a_page_waits(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let page = "ab".repeat(32);
    let (view, cx) = note_page_view(&yard, &page, cx);
    let program = with_yardr(dir.path(), &view, cx);
    set_view(&view, cx, &view_down());
    wait(cx, "the view not answering", |cx| {
        view_answered(&view, cx) == Some(Reach::Down)
    });
    cx.simulate_keystrokes("e");
    let start = format!("page start {page} now");
    wait(cx, "Start", |cx| drawn(cx, &start));
    click_on(cx, &start);
    wait(cx, "started", |cx| {
        notice(&view, cx) == "The web view is started"
    });
    assert!(told(&program)[0].starts_with("[web] [start] [--as=jo]"));
}

/// A yard at an address takes none of it from here: its yardmaster is asked
/// to take a grant back, in words that wait in the line.
#[gpui::test]
fn a_far_yard_s_yardmaster_is_asked_to_take_a_grant_back(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    let dir = tempfile::tempdir().unwrap();
    a_yard_of_jo(&yard);
    let grants = json!({"result": [{"source": "crm", "group": "builders",
        "calls": ["read"], "at": "2026-10-17T19:04:00Z", "by": "jo"}]});
    yard.answer("SourceGrants", &grants.to_string());
    let file = dir.path().join("footplate/settings.json");
    Settings {
        yards: vec![listed("far", &yard, &file)],
        open: "far".to_string(),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let (view, cx) = opened_at(Env::default(), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.is_operator() && !m.grant_records().is_empty())
        })
    });
    to_people(&view, cx);
    click_on(cx, "row grants");
    let take = "grants crm read builders take";
    wait(cx, "the grant", |cx| drawn(cx, take));
    click_on(cx, take);
    wait(cx, "the words", |cx| !typed(&view, cx).is_empty());
    assert_eq!(
        typed(&view, cx),
        "Please take the call read of the source crm back from builders."
    );
    assert!(yard.asked("Mail").is_empty());
}

/// On the yard's machine a page that cannot open yet has the button that
/// starts the view, and one that opens the button that lets the browser in.
#[gpui::test]
fn a_page_opens_in_the_browser_with_no_command_typed(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let page = "ab".repeat(32);
    yard.answer("Pages", &page_rows());
    yard.answer_for(
        "Bead",
        "bead",
        "pg-new",
        &page_bead(&page, &"cd".repeat(32), &"ef".repeat(32), &[]),
    );
    let (view, cx) = pages_open(&yard, &view_down(), cx);
    let (start, let_in) = (
        format!("page start view {page}"),
        format!("page let in {page}"),
    );
    wait(cx, "the page held", |cx| {
        drawn(cx, &format!("page held {page}"))
    });
    assert!(!drawn(cx, &start) && !drawn(cx, &let_in));
    let program = with_yardr(dir.path(), &view, cx);
    wait(cx, "Start", |cx| drawn(cx, &start));
    click_on(cx, &start);
    wait(cx, "the view started", |cx| {
        notice(&view, cx) == "The web view is started"
    });
    // The one that runs now, at an address of its own, asked as it is at once
    // where the address stays.
    set_view(&view, cx, &view_acting_as(Some("jo")));
    view.update(cx, |v, cx| v.ask_view_as(cx));
    wait(cx, "the view up", |cx| {
        drawn(cx, &let_in) && !drawn(cx, &start)
    });
    click_on(cx, &let_in);
    wait(cx, "the browser let in", |cx| {
        notice(&view, cx) == "This browser may open the yard’s pages now"
    });
    let calls = told(&program);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[0].starts_with("[web] [start] [--as=jo]"), "{calls:?}");
    assert!(calls[1].starts_with("[web] [open]"), "{calls:?}");
}
