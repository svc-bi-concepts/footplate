//! Window tests of a depot's line that is taken away and brought back, with a
//! yardr of this machine: the ways in, what holds it, and its one undo.
// The stand-in yardr is a shell script.
#![cfg(unix)]

use super::*;

use crate::setup::standin;
use crate::window::commands::Id;

/// The end of every command's words before the names it is given.
const TAIL: &str = "[--json] [--actor=jo] [--]";

/// yardr's own line, the repository's, and one of the store's for its chores,
/// which has `beads` in `stage`: none where the line is gone.
fn flows(chores: Option<(&str, usize)>) -> String {
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let own = flows["result"]["depots"][0]["flows"]
        .as_array_mut()
        .unwrap();
    own.truncate(1);
    own.push(
        json!({"name": "repo", "type": "pr", "source": "repo@abcdef0", "stages": [
        {"stage": "new", "group": "", "human": false, "lamp": "none", "beads": []}]}),
    );
    if let Some((stage, beads)) = chores {
        let beads: Vec<Value> = (0..beads)
            .map(|at| {
                json!({"bead": format!("yd-c{at}"), "title": "A chore", "expected": "1h",
                    "remark": "", "tone": "none", "working": false})
            })
            .collect();
        let stages: Vec<Value> = ["backlog", "new", "sort", "merged"]
            .iter()
            .map(|name| {
                json!({"stage": name, "group": "", "human": false, "lamp": "none",
                    "beads": if *name == stage { beads.clone() } else { Vec::new() }})
            })
            .collect();
        own.push(
            json!({"name": "chores", "type": "chore", "source": "store, type chore",
            "stages": stages}),
        );
    }
    flows.to_string()
}

/// A yardr of this machine for the window, whose depot follows the line until
/// it is taken away.
fn with_yardr(
    dir: &std::path::Path,
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> std::path::PathBuf {
    let program = standin::make(dir);
    let follows = json!([{"flow": {"name": "default"}, "source": {"kind": "store"}},
        {"type": "chore", "flow": {"name": "chores"}, "source": {"kind": "store"}}]);
    let text = json!({"flow": {"name": "chores", "stages": ["backlog", "new", "merged"]},
        "stage_files": {"new": "/tmp/new.md"}});
    for (command, answer) in [
        ("flow-list", json!([{"name": "default", "source": "store"}])),
        ("flow-show", follows),
        ("flow-show.2", text),
        ("flow-show.3", json!([])),
        ("flow-set", json!({"name": "chores"})),
        ("flow-rm", json!({})),
        ("depot-flow", json!({})),
    ] {
        standin::answers(&program, command, 0, &answer);
    }
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    cx.run_until_parked();
    program
}

fn chores() -> Selected {
    Selected::Flow("yardr".into(), "chores".into(), "chore".into())
}

/// The window on `row` of Lines, with the chores' line as `on` has it.
fn on_row<'a>(
    yard: &Yard,
    on: (&str, usize),
    row: Selected,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("Flows", &flows(Some(on)));
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| v.select(row, window, cx));
    cx.run_until_parked();
    (view, cx)
}

fn said(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (String, bool) {
    view.read_with(cx, |v, _| {
        let notice = &v.model.as_ref().unwrap().notice;
        (notice.text.clone(), notice.fault)
    })
}

/// The ⋯ of a line's card on the depot's page takes the line away at once, and
/// ⌘Z brings it back as it was once the toast has gone: the flow is made again
/// from the text yardr had of it, and the depot follows it. The page stays.
#[gpui::test]
fn a_line_goes_at_once_from_its_card_and_comes_back(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let page = Selected::Line("yardr".into());
    let (view, cx) = on_row(&yard, ("new", 0), page.clone(), cx);
    let dots = "line yardr chores chore dots";
    assert!(!drawn(cx, dots), "no yardr of the yard's machine");
    let dir = tempfile::tempdir().unwrap();
    let program = with_yardr(dir.path(), &view, cx);
    click_on(cx, dots);
    let entry = "line yardr chores chore menu delete";
    assert!(drawn(cx, entry));
    // Its answer comes after the yard's own word of it.
    let yard_says = flows(Some(("new", 0)));
    assert!(yard_says.contains("chores"));
    click_on(cx, entry);
    wait(cx, "the toast", |cx| drawn(cx, "toast undo delete line"));
    assert_eq!(said(&view, cx), ("chores deleted".to_string(), false));
    let calls = standin::calls(&program);
    assert_eq!(
        calls[calls.len() - 2..],
        [
            format!("[depot] [flow] [--type=chore] [--clear] {TAIL} [yardr]"),
            format!("[flow] [rm] {TAIL} [chores]"),
        ]
    );
    let row = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned())
    };
    assert_eq!(row(cx), Some(page.clone()));

    view.update(cx, |v, cx| v.notice(String::new(), cx));
    cx.run_until_parked();
    let named = cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
    assert_eq!(named, Some("Delete Line"));
    let before = standin::calls(&program).len();
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "the line again", |cx| {
        said(&view, cx).0 == "yardr’s chore beads follow chores again"
    });
    let back = standin::calls(&program);
    let back = &back[before..];
    assert!(back[2].starts_with("[flow] [set] [-f] "), "{back:?}");
    assert_eq!(
        back[3],
        format!("[depot] [flow] [--type=chore] {TAIL} [yardr] [chores]")
    );
    let text = std::fs::read_to_string(dir.path().join("flow")).unwrap();
    let text: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(text["stages"], json!(["backlog", "new", "merged"]));
    assert_eq!(row(cx), Some(page));
    let named = cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
    assert_eq!(named, None, "it is brought back once");
}

/// The open flow goes by the File menu's Delete Line too, and the depot's page
/// takes its place. Its beads follow the depot's own line, which the toast
/// says.
#[gpui::test]
fn the_open_line_goes_by_the_menu_and_its_beads_follow_the_depot_s(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_row(&yard, ("new", 2), chores(), cx);
    let can = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(Id::DeleteLine, window, cx))
    };
    assert!(!can(cx), "no yardr");
    let dir = tempfile::tempdir().unwrap();
    with_yardr(dir.path(), &view, cx);
    assert!(can(cx) && drawn(cx, "line yardr chores chore dots"));
    cx.dispatch_action(DeleteLine);
    // The yard tells of it before the write has answered.
    wait(cx, "the toast", |cx| drawn(cx, "toast undo delete line"));
    assert_eq!(
        said(&view, cx).0,
        "chores deleted. Its 2 beads follow default now"
    );
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.model.as_ref().unwrap().selected(),
            Some(&Selected::Line("yardr".into()))
        );
    });
    assert!(!can(cx), "a depot's page has no one line");
}

/// A line whose beads would be left where no line has them stays, and so does
/// one of the repository's: the toast says why, and yardr is not asked.
#[gpui::test]
fn a_line_that_can_t_go_says_why(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_row(&yard, ("sort", 1), Selected::Line("yardr".into()), cx);
    let dir = tempfile::tempdir().unwrap();
    let program = with_yardr(dir.path(), &view, cx);
    let before = standin::calls(&program);
    for (line, why) in [
        (
            "chores chore",
            "1 bead is still in sort, a stage that yardr’s own line doesn’t have. Move it on first",
        ),
        (
            "default ",
            "1 bead is still on default. Finish or close it first",
        ),
        (
            "repo pr",
            "repo is kept in yardr’s repository, not in the yard",
        ),
    ] {
        click_on(cx, &format!("line yardr {line} dots"));
        click_on(cx, &format!("line yardr {line} menu delete"));
        cx.run_until_parked();
        assert_eq!(said(&view, cx), (format!("Not deleted: {why}."), true));
        view.update(cx, |v, cx| v.notice(String::new(), cx));
        cx.run_until_parked();
    }
    assert_eq!(standin::calls(&program), before);
}

/// A bead that came onto the line since it was drawn holds it as well, and
/// where yardr keeps the flow, for a bead pinned to it, the toast says that it
/// stays; Undo then points the depot back and makes no flow.
#[gpui::test]
fn a_line_is_weighed_by_what_the_yard_says_of_it_now(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_row(&yard, ("new", 0), chores(), cx);
    let dir = tempfile::tempdir().unwrap();
    let program = with_yardr(dir.path(), &view, cx);
    yard.answer("Flows", &flows(Some(("sort", 3))));
    cx.dispatch_action(DeleteLine);
    wait(cx, "why it stays", |cx| said(&view, cx).1);
    assert!(
        said(&view, cx)
            .0
            .starts_with("Not deleted: 3 beads are still in sort")
    );
    let calls = standin::calls(&program);
    assert!(
        !calls.iter().any(|call| call.contains("[--clear]")),
        "{calls:?}"
    );

    // Asked again, with the beads moved on and one pinned to the flow.
    yard.answer("Flows", &flows(Some(("new", 0))));
    let follows = json!([{"type": "chore", "flow": {"name": "chores"},
        "source": {"kind": "store"}}]);
    let text = json!({"flow": {"name": "chores", "stages": ["new"]}});
    let why = json!({"error": "flow chores is in use by bead yd-p"});
    for (command, status, answer) in [
        ("flow-show.2", 0, follows),
        ("flow-show.3", 0, text.clone()),
        ("flow-show.4", 0, json!([])),
        ("flow-show.5", 0, text),
        (
            "flow-list",
            0,
            json!([{"name": "chores", "source": "store"}]),
        ),
        ("flow-rm", 1, why),
    ] {
        standin::answers(&program, command, status, &answer);
    }
    cx.dispatch_action(DeleteLine);
    wait(cx, "the toast", |cx| drawn(cx, "toast undo delete line"));
    assert_eq!(
        said(&view, cx).0,
        "yardr’s chore beads don’t follow chores any more, but the flow stays: \
         flow chores is in use by bead yd-p"
    );
    click_on(cx, "toast undo delete line");
    wait(cx, "the line again", |cx| {
        said(&view, cx).0.ends_with("again")
    });
    let calls = standin::calls(&program);
    assert!(
        !calls.iter().any(|call| call.starts_with("[flow] [set]")),
        "{calls:?}"
    );
}

/// A right press on a line's card opens the same menu at the pointer.
#[gpui::test]
fn a_right_press_on_a_line_s_card_has_its_menu(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_row(&yard, ("new", 1), Selected::Line("yardr".into()), cx);
    let dir = tempfile::tempdir().unwrap();
    with_yardr(dir.path(), &view, cx);
    let at = (cx.debug_bounds("panel head yardr chores"))
        .expect("the card's head")
        .center();
    let none = gpui::Modifiers::default();
    cx.simulate_mouse_down(at, MouseButton::Right, none);
    cx.simulate_mouse_up(at, MouseButton::Right, none);
    cx.run_until_parked();
    assert!(drawn(cx, "menu at line yardr chores chore"));
    click_on(cx, "line yardr chores chore menu build");
    view.read_with(cx, |v, _| {
        let model = v.model.as_ref().unwrap();
        assert_eq!(model.selected(), Some(&chores()));
        assert!(model.building());
    });
}
