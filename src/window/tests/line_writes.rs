//! Window tests of Build's new line and script's command where something else
//! moved meanwhile: the yard's own event, another person, or this one, before
//! the answer; and of the form over what stands beside it.
// The stand-in yardr is a shell script.
#![cfg(unix)]

use super::*;

use crate::setup::standin;
use crate::window::build::{NEW_LINE_KEY, StationForm};
use crate::window::commands::Id;

/// A depot whose name is longer than the depot picker's list is wide.
const LONG: &str = "customer-portal-web-and-api-gateway";

/// The own flow `name` of a depot, as the board has it.
fn own(name: &str) -> Value {
    json!([{"name": name, "type": "", "source": "store", "stages": [
        {"stage": "backlog", "group": "", "human": false, "lamp": "none", "beads": []}]}])
}

/// The yard's flows: yardr's as they are or `yardr`, and the ones of two
/// depots that have none, but for notes' own flow where given.
fn flows(yardr: Option<Value>, notes: Option<&str>) -> Value {
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let depots = flows["result"]["depots"].as_array_mut().unwrap();
    if let Some(yardr) = yardr {
        depots[0]["flows"] = yardr;
    }
    for (name, own) in [("notes", notes.map_or(json!([]), own)), (LONG, json!([]))] {
        depots.push(json!({"name": name, "kind": "dir", "travelling": 0,
            "flows": own, "elsewhere": []}));
    }
    flows
}

/// The line of `depot` once it follows `short`, of these stages.
fn short_line(depot: &str, stages: &[&str]) -> String {
    let stages: Vec<Value> = (stages.iter().enumerate())
        .map(|(at, stage)| {
            let next: Vec<&str> = stages.get(at + 1).copied().into_iter().collect();
            panel_stage(stage, &next, None, None)
        })
        .collect();
    json!({"result": {"depot": depot, "kind": "dir", "crew": [], "flows": [
        {"name": "short", "type": "", "source": "store", "stages": stages}]}})
    .to_string()
}

const SMALLEST: [&str; 3] = ["backlog", "new", "merged"];

/// yardr's line, whose script stage `group` works by `command`.
fn line(group: &str, command: &str) -> String {
    let mut line = panel_line(&numbered("the check", 12));
    let at = &mut line["result"]["flows"][0]["stages"][3]["route"]["chain"][0];
    at["cmd"] = json!(command);
    at["name"] = json!(group);
    line.to_string()
}

fn with_yardr(
    dir: &std::path::Path,
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> std::path::PathBuf {
    let program = standin::make(dir);
    let follows = json!([{"flow": {"name": "short"}, "source": {"kind": "store"}}]);
    for (command, answer) in [
        ("flow-list", json!([{"name": "default", "source": "store"}])),
        ("flow-show", json!([])),
        ("flow-show.2", follows),
        ("flow-set", json!({"name": "short"})),
        ("flow-rm", json!({})),
        ("depot-flow", json!({})),
        ("group-set", json!({"name": "assembly"})),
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

/// Build on yardr's flow `name`, in a window with a yardr of this machine.
fn in_build<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    name: &str,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Footplate>,
    std::path::PathBuf,
    &'a mut VisualTestContext,
) {
    a_yard_of_jo(yard);
    yard.answer("Flows", &flows(None, None).to_string());
    yard.answer_for("Line", "depot", "yardr", &line("assembly", "scripts/old"));
    let (view, cx) = opened_in_build(yard, name, 1200., 800., cx);
    let program = with_yardr(dir, &view, cx);
    (view, program, cx)
}

/// What the yard tells of its flows, read as one of its events has them read.
fn board(v: &mut Footplate, answer: &Value, cx: &mut Context<Footplate>) {
    let flows = serde_json::from_value(answer["result"].clone()).unwrap();
    v.change(cx, |m| m.flows(flows));
}

/// The Overview of a yard whose flows are `answer`.
fn on_overview<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    answer: &Value,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, _, cx) = in_build(yard, dir, "default", cx);
    yard.answer("Flows", &answer.to_string());
    view.update(cx, |v, cx| {
        board(v, answer, cx);
        v.change(cx, |m| m.select(Selected::Arrivals));
    });
    wait(cx, "the way in", |cx| drawn(cx, "build new line"));
    (view, cx)
}

/// A yard whose two depots have no flow, with nothing under way.
fn bare() -> Value {
    json!({"result": {"travelling": 0, "unassigned": [], "depots": [
        {"name": "yardr", "kind": "git", "travelling": 0, "flows": [], "elsewhere": []},
        {"name": "notes", "kind": "dir", "travelling": 0, "flows": [], "elsewhere": []}]}})
}

/// Gives what is still to be answered the time to be, where a test says that
/// nothing comes of it.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..20 {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
}

fn said(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
}

fn flow_row(depot: &str, name: &str) -> Option<Selected> {
    Some(Selected::Flow(depot.into(), name.into(), String::new()))
}

/// Opens the form for `depot` with `short` typed in it.
fn form(depot: &str, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    let depot = depot.to_string();
    view.update_in(cx, move |v, window, cx| {
        v.build_open_new_line(&depot, window, cx)
    });
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    cx.simulate_input("short");
    cx.run_until_parked();
}

/// notes with a new line `short` just made from yardr's in Build, its toast
/// gone.
fn made<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Footplate>,
    std::path::PathBuf,
    &'a mut VisualTestContext,
) {
    let (view, program, cx) = in_build(yard, dir, "default", cx);
    form("notes", &view, cx);
    yard.answer("Flows", &flows(None, Some("short")).to_string());
    yard.answer_for("Line", "depot", "notes", &short_line("notes", &SMALLEST));
    cx.simulate_keystrokes("enter");
    wait(cx, "the new line", |cx| {
        drawn(cx, "build stage backlog") && drawn(cx, "toast undo line")
    });
    view.update(cx, |v, cx| v.notice(String::new(), cx));
    cx.run_until_parked();
    (view, program, cx)
}

/// The yard tells that a depot follows another flow before the write has
/// answered, and the row that was open is gone by then: the line that was
/// made is opened all the same, and the one before it as that is taken back.
#[gpui::test]
fn a_line_is_opened_though_the_yard_s_event_is_read_first(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    // The window opened the flow that stands, after a row they had opened.
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Arrivals, window, cx);
        v.change(cx, |m| m.open_line(flow_row("yardr", "default").unwrap()));
    });
    wait(cx, "the flow", |cx| drawn(cx, "build stage review"));
    form("yardr", &view, cx);
    let after = flows(Some(own("short")), None);
    yard.answer("Flows", &after.to_string());
    yard.answer_for("Line", "depot", "yardr", &short_line("yardr", &SMALLEST));
    view.update_in(cx, |v, _, cx| {
        v.build_make_line(cx);
        assert!(v.line_filing);
        board(v, &after, cx);
    });
    assert_eq!(open_row(&view, cx), Some(Selected::Arrivals));
    wait(cx, "the new line", |cx| drawn(cx, "build stage backlog"));
    assert_eq!(open_row(&view, cx), flow_row("yardr", "short"));

    let before = flows(None, None);
    yard.answer("Flows", &before.to_string());
    yard.answer_once_status("Line", 200, &short_line("yardr", &SMALLEST));
    yard.answer_for("Line", "depot", "yardr", &line("assembly", "scripts/old"));
    view.update_in(cx, |v, window, cx| {
        v.take_back(window, cx);
        assert!(v.line_filing);
        board(v, &before, cx);
    });
    wait(cx, "the old line", |cx| drawn(cx, "build stage review"));
    assert_eq!(open_row(&view, cx), flow_row("yardr", "default"));
    assert_eq!(said(&view, cx), "short removed from yardr");
}

/// Someone who opens the Overview while a line is made, or taken back, stays
/// there, also where the row that was open is gone by then.
#[gpui::test]
fn the_overview_that_was_opened_meanwhile_stays(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    form("yardr", &view, cx);
    let after = flows(Some(own("short")), None);
    yard.answer("Flows", &after.to_string());
    yard.answer_for("Line", "depot", "yardr", &short_line("yardr", &SMALLEST));
    view.update_in(cx, |v, window, cx| {
        v.build_make_line(cx);
        assert!(v.line_filing);
        v.set_departures(false, cx);
        v.select(Selected::Arrivals, window, cx);
        board(v, &after, cx);
    });
    answered(&view, cx);
    assert_eq!(said(&view, cx), "yardr follows short now");
    assert_eq!(open_row(&view, cx), Some(Selected::Arrivals));

    view.update_in(cx, |v, window, cx| {
        v.select(flow_row("yardr", "short").unwrap(), window, cx)
    });
    wait(cx, "the new line", |cx| drawn(cx, "build stage backlog"));
    let before = flows(None, None);
    yard.answer("Flows", &before.to_string());
    yard.answer_once_status("Line", 200, &short_line("yardr", &SMALLEST));
    yard.answer_for("Line", "depot", "yardr", &line("assembly", "scripts/old"));
    view.update_in(cx, |v, window, cx| {
        v.take_back(window, cx);
        assert!(v.line_filing);
        v.select(Selected::Arrivals, window, cx);
        board(v, &before, cx);
    });
    answered(&view, cx);
    assert_eq!(said(&view, cx), "short removed from yardr");
    assert_eq!(open_row(&view, cx), Some(Selected::Arrivals));
}

/// So does someone who steps to it by the keys; and one who opens the row
/// they stand on once more has gone nowhere.
#[gpui::test]
fn a_step_to_the_overview_is_a_move_and_the_same_row_is_none(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    form("yardr", &view, cx);
    let after = flows(Some(own("short")), None);
    yard.answer("Flows", &after.to_string());
    yard.answer_for("Line", "depot", "yardr", &short_line("yardr", &SMALLEST));
    view.update_in(cx, |v, window, cx| {
        v.build_make_line(cx);
        assert!(v.line_filing);
        v.select(flow_row("yardr", "default").unwrap(), window, cx);
        board(v, &after, cx);
    });
    answered(&view, cx);
    assert_eq!(open_row(&view, cx), flow_row("yardr", "short"));

    let before = flows(None, None);
    yard.answer("Flows", &before.to_string());
    yard.answer_once_status("Line", 200, &short_line("yardr", &SMALLEST));
    yard.answer_for("Line", "depot", "yardr", &line("assembly", "scripts/old"));
    view.update_in(cx, |v, window, cx| {
        v.set_flow_view(FlowView::List, cx);
        v.take_back(window, cx);
        assert!(v.line_filing);
        for _ in 0..12 {
            if v.model.as_ref().unwrap().selected() != Some(&Selected::Arrivals) {
                v.step(-1, window, cx);
            }
        }
        board(v, &before, cx);
    });
    assert_eq!(open_row(&view, cx), Some(Selected::Arrivals));
    answered(&view, cx);
    assert_eq!(said(&view, cx), "short removed from yardr");
    assert_eq!(open_row(&view, cx), Some(Selected::Arrivals));
}

/// A line that could not be read as it was made has no Undo, which could not
/// tell whether someone changed it since. And while a line is made the form
/// says nothing of the flow the depot follows, which may be that line.
#[gpui::test]
fn a_new_line_that_was_not_read_has_no_undo(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = in_build(&yard, dir.path(), "default", cx);
    form("notes", &view, cx);
    assert!(!drawn(cx, "new line says "));
    let after = flows(None, Some("short"));
    yard.answer("Flows", &after.to_string());
    yard.answer_for("Line", "depot", "notes", &short_line("notes", &SMALLEST));
    let busy = r#"{"error": {"code": "error", "message": "busy"}}"#;
    yard.answer_once_status("Line", 200, busy);
    view.update(cx, |v, cx| {
        v.build_make_line(cx);
        board(v, &after, cx);
    });
    assert!(drawn_untick(cx, "new line says "));
    wait(cx, "the new line", |cx| drawn(cx, "build stage backlog"));
    answered(&view, cx);
    assert_eq!(said(&view, cx), "notes follows short now");
    assert!(!drawn(cx, "toast undo line"));
    assert_eq!(
        cx.update(|window, cx| view.read(cx).undo_stands(window, cx)),
        None
    );
    assert!(!(standin::calls(&program).iter()).any(|call| call.starts_with("[flow] [rm]")));
}

/// A new line that someone filled in since is theirs too: ⌘Z has nothing to
/// take back once the line is read so, and an Undo that is pressed before it
/// is leaves the flow, with why.
#[gpui::test]
fn a_new_line_that_was_changed_since_is_not_removed(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = made(&yard, dir.path(), cx);
    let undo =
        |cx: &mut VisualTestContext| cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
    assert_eq!(undo(cx), Some("New Line"));
    let filled = ["backlog", "new", "review", "merged"];
    yard.answer_for("Line", "depot", "notes", &short_line("notes", &filled));
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "the refusal", |cx| drawn(cx, "toast fault"));
    assert_eq!(said(&view, cx), "Couldn’t undo: short changed since.");

    // The flow stands, and so does what they made of it. Read again, it has
    // nothing to take back.
    let made = model::Undo::Line(Box::new(model::LineRestore {
        flow_type: String::new(),
        depot: "notes".into(),
        flow: "short".into(),
        text: model::smallest_flow_json(),
        previous: None,
        back: Selected::Arrivals,
    }));
    view.update(cx, |v, cx| {
        v.build_undo = Some(made);
        v.change(cx, |m| m.reread_line("notes"));
    });
    wait(cx, "the other's stage", |cx| {
        drawn(cx, "build stage review") && undo(cx).is_none()
    });
    let calls = standin::calls(&program);
    assert!(
        !(calls.iter()).any(|call| call.starts_with("[flow] [rm]")),
        "{calls:?}"
    );
}

/// No form is opened while a write is out, whose answer would open another
/// flow under it: Build's pickers have no row for one meanwhile, as the menu
/// has none.
#[gpui::test]
fn no_form_of_a_new_line_opens_while_a_write_is_out(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = made(&yard, dir.path(), cx);
    yard.answer("Flows", &flows(None, None).to_string());
    view.update_in(cx, |v, window, cx| {
        v.take_back(window, cx);
        assert!(v.line_filing);
        assert!(!v.offers_new_line() && v.new_line_depot().is_none());
        v.build_pick_flow(NEW_LINE_KEY, window, cx);
        assert!(v.build_new_line.is_none());
    });
    wait(cx, "the old line", |cx| drawn(cx, "build stage review"));
    assert_eq!(said(&view, cx), "short removed from notes");
    click_on(cx, "build flow pick");
    wait(cx, "the flows", |cx| drawn(cx, "build new line"));
}

/// A person who went elsewhere while a line is being made stays there, on the
/// same row too: in the list of the flow, on the Arrivals board, or in a view
/// of a plugin.
#[gpui::test]
fn a_line_that_is_made_opens_under_nobody(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    form("notes", &view, cx);
    let after = flows(None, Some("short")).to_string();
    yard.answer("Flows", &after);
    yard.answer_for("Line", "depot", "notes", &short_line("notes", &SMALLEST));
    let at = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let m = v.model.as_ref().unwrap();
            (m.selected().cloned(), m.flow_view(), m.departures())
        })
    };
    let made = |cx: &mut VisualTestContext| {
        wait(cx, "the line is made", |cx| {
            said(&view, cx) == "notes follows short now"
        });
        settle(cx);
    };
    view.update_in(cx, |v, _, cx| {
        v.build_make_line(cx);
        v.set_flow_view(FlowView::List, cx);
    });
    made(cx);
    assert_eq!(
        at(cx),
        (flow_row("yardr", "default"), FlowView::List, false)
    );

    // As a press on the Arrivals row does.
    let bare = flows(Some(json!([])), None);
    yard.answer("Flows", &bare.to_string());
    view.update(cx, |v, cx| {
        v.notice(String::new(), cx);
        board(v, &bare, cx);
        v.change(cx, |m| m.select(Selected::Arrivals));
    });
    wait(cx, "the way in", |cx| drawn(cx, "first line"));
    form("notes", &view, cx);
    yard.answer("Flows", &after);
    view.update(cx, |v, cx| {
        v.build_make_line(cx);
        v.change(cx, |m| {
            m.set_departures(true);
            m.select(Selected::Arrivals)
        });
    });
    made(cx);
    assert_eq!(at(cx).0, Some(Selected::Arrivals));
    assert!(at(cx).2);
}

/// A view of a plugin has the pane whatever row is open under it: a line that
/// is made meanwhile is not opened under it, and the menu opens no form there.
#[cfg(debug_assertions)]
#[gpui::test]
fn a_new_line_leaves_a_view_of_a_plugin_alone(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    form("notes", &view, cx);
    yard.answer("Flows", &flows(None, Some("short")).to_string());
    view.update_in(cx, |v, window, cx| {
        v.build_make_line(cx);
        v.open_panel(crate::plugins::shot_view(), window, cx);
    });
    wait(cx, "the line is made", |cx| {
        said(&view, cx) == "notes follows short now"
    });
    settle(cx);
    view.read_with(cx, |v, _| {
        assert!(v.panel.plugin.is_some() && !v.model.as_ref().unwrap().building());
    });

    let none = flows(Some(json!([])), None);
    view.update_in(cx, |v, window, cx| {
        board(v, &none, cx);
        v.change(cx, |m| m.select(Selected::Arrivals));
        v.open_panel(crate::plugins::shot_view(), window, cx);
    });
    cx.run_until_parked();
    let can = view.update_in(cx, |v, window, cx| v.can(Id::MakeLine, window, cx));
    assert!(!can);
}

/// Where another flow of the depot was open, the line that is held is from
/// before the new flow: it is read, or says why it is not, and never that it
/// has no such flow.
#[gpui::test]
fn a_new_flow_is_not_said_to_be_missing_from_an_old_line(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "repo", cx);
    let served: Value = serde_json::from_str(&panel_flows()).unwrap();
    let mut both = own("short");
    let other = served["result"]["depots"][0]["flows"][1].clone();
    both.as_array_mut().unwrap().push(other);
    let after = flows(Some(both), None);
    yard.answer("Flows", &after.to_string());
    let refused = r#"{"error": {"code": "error", "message": "busy"}}"#;
    yard.answer_for("Line", "depot", "yardr", refused);
    view.update(cx, |v, cx| {
        board(v, &after, cx);
        v.change(cx, |m| {
            m.open_line(flow_row("yardr", "short").expect("a flow"))
        });
    });
    assert!(!drawn_untick(cx, "build gone"), "while it is read");
    wait(cx, "why it is not read", |cx| drawn(cx, "build again"));
    assert!(!drawn(cx, "build gone"));
    yard.answer_for("Line", "depot", "yardr", &short_line("yardr", &SMALLEST));
    click_on(cx, "build again");
    wait(cx, "the line", |cx| drawn(cx, "build stage backlog"));
}

/// What the form of a new line covers waits under it: the form of a worker,
/// and the sheet of a stage file, whose refusal the toast says.
#[gpui::test]
fn what_a_new_line_covers_is_said_in_the_toast(cx: &mut TestAppContext) {
    let yard = Yard::start();
    yard.answer(
        "PutStageFile",
        r#"{"error": {"code": "error", "message": "the store is locked"}}"#,
    );
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = with_groups(&yard, dir.path(), cx);
    unlock_as(&view, cx, true, true);
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build worker"));
    click_on(cx, "build type exec off");
    wait(cx, "the command groups", |cx| drawn(cx, "worker assembly"));
    click_on(cx, "worker assembly");
    wait(cx, "Save", |cx| drawn(cx, "build worker save"));
    let new_line = |cx: &mut VisualTestContext| {
        click_on(cx, "build flow pick");
        wait(cx, "the flows", |cx| drawn(cx, "build new line"));
        click_on(cx, "build new line");
        wait(cx, "the form", |cx| drawn(cx, "new line"));
    };
    new_line(cx);
    let shown = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.station_form_shown(StationForm::Worker))
    };
    assert!(!drawn(cx, "build worker save") && !shown(cx));
    cx.simulate_keystrokes("escape");
    wait(cx, "the panel again", |cx| drawn(cx, "build worker save"));
    assert!(shown(cx));
    click_on(cx, "build worker cancel");

    click_on(cx, "build read stagefile edit");
    wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
    stage_type(&view, cx, "Check it well.\n");
    click_on(cx, "build stagefile review editor save");
    cx.run_until_parked();
    view.update_in(cx, |v, window, cx| {
        v.confirm_stage_edit(cx);
        assert!(v.stage_edit.as_ref().unwrap().sending);
        v.build_pick_flow(NEW_LINE_KEY, window, cx);
    });
    wait(cx, "the refusal", |cx| drawn(cx, "toast fault"));
    assert!(drawn(cx, "new line") && !drawn(cx, "build sheet"));
    // The form is left first, and the text is in its sheet still.
    cx.simulate_keystrokes("escape");
    wait(cx, "the sheet again", |cx| drawn(cx, "build sheet"));
    assert!(!drawn(cx, "new line"));
}

/// Build in a yard whose groups and routes are read.
fn with_groups<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Footplate>,
    std::path::PathBuf,
    &'a mut VisualTestContext,
) {
    let route = |id: &str, stage: &str, group: &str| {
        json!({"id": id, "stage": stage,
        "depot": "yardr", "group": group})
    };
    let routes = [
        route("r1", "review", "reviewers"),
        route("r2", "merged", "assembly"),
    ];
    yard.answer("Routes", &json!({ "result": routes }).to_string());
    yard.answer(
        "Groups",
        &json!({"result": [
            {"name": "reviewers", "runner": "herdr", "limit": 1,
             "config": {"kind": "claude", "model": "opus"}},
            {"name": "assembly", "runner": "exec", "limit": 1,
             "config": {"cmd": "scripts/old"}}]})
        .to_string(),
    );
    let (view, program, cx) = in_build(yard, dir, "default", cx);
    wait(cx, "the routes", |cx| {
        view.read_with(cx, |v, _| {
            let m = v.model.as_ref().unwrap();
            m.routes().is_some() && m.groups().is_some()
        })
    });
    (view, program, cx)
}

/// Opens the command of yardr's script stage with `text` typed in it.
fn retype(text: &str, cx: &mut VisualTestContext) {
    if !drawn(cx, "build cmd edit") && !drawn(cx, "build cmd editor") {
        click_on(cx, "build stage merged");
    }
    if !drawn(cx, "build cmd editor") {
        click_on(cx, "build cmd edit");
    }
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    click_on(cx, "build cmd editor");
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input(text);
}

/// A press where `selector` is drawn now, with no turn of the executor: a
/// write that is out stays out.
fn press_at_once(cx: &mut VisualTestContext, selector: &'static str) {
    assert!(
        drawn_untick(cx, selector),
        "nothing is drawn for {selector}"
    );
    let position = cx.debug_bounds(selector).unwrap().center();
    let modifiers = gpui::Modifiers::default();
    cx.update(|window, cx| {
        let down = gpui::MouseDownEvent {
            position,
            modifiers,
            button: gpui::MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        };
        let up = gpui::MouseUpEvent {
            position,
            modifiers,
            button: gpui::MouseButton::Left,
            click_count: 1,
        };
        window.dispatch_event(gpui::PlatformInput::MouseDown(down), cx);
        window.dispatch_event(gpui::PlatformInput::MouseUp(up), cx);
    });
}

/// Waits until no write of Build's is with the yard.
fn answered(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    wait(cx, "the answer", |cx| {
        view.read_with(cx, |v, _| !v.line_filing)
    });
    settle(cx);
}

/// What stands in the command's editor, the name's field and the ones of a
/// new group, where they are open.
fn typed(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> [Option<String>; 4] {
    let read = |field: &Entity<InputState>, cx: &App| field.read(cx).value().to_string();
    view.read_with(cx, |v, cx| {
        let fields = v.build_worker.as_ref().map(|edit| &edit.fields);
        [
            v.build_cmd.as_ref().map(|edit| read(&edit.field, cx)),
            v.build_rename.as_ref().map(|open| read(&open.field, cx)),
            fields.map(|fields| read(&fields.group, cx)),
            fields.map(|fields| read(&fields.cmd, cx)),
        ]
    })
}

/// Picks the script's stage, and has the panel's three forms at hand.
fn in_panel(cx: &mut VisualTestContext) {
    click_on(cx, "build stage merged");
    wait(cx, "the panel", |cx| {
        drawn(cx, "build cmd edit") && drawn(cx, "build worker") && drawn(cx, "build rename")
    });
}

fn choose(cx: &mut VisualTestContext) {
    click_on(cx, "build type herdr off");
    wait(cx, "the groups", |cx| drawn(cx, "worker reviewers"));
    click_on(cx, "worker reviewers");
    wait(cx, "the worker's Save", |cx| drawn(cx, "build worker save"));
}

fn begin_rename(cx: &mut VisualTestContext) {
    click_on(cx, "build rename");
    wait(cx, "the name's field", |cx| drawn(cx, "build rename save"));
}

/// The panel has one form at a time, and so one Save: one in which nothing
/// was typed shuts as another opens. An empty command says what Save waits
/// for.
#[gpui::test]
fn the_panel_has_one_form_at_a_time(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (_view, _, cx) = with_groups(&yard, dir.path(), cx);
    in_panel(cx);
    retype("", cx);
    assert!(drawn(cx, "build cmd editor blank") && !drawn(cx, "build cmd editor words"));
    cx.simulate_input("scripts/new");
    assert!(drawn(cx, "build cmd editor words"));
    retype("scripts/old", cx);
    choose(cx);
    assert!(!drawn(cx, "build cmd editor"));
    click_on(cx, "build cmd edit");
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    assert!(!drawn(cx, "build worker save"));

    begin_rename(cx);
    assert!(!drawn(cx, "build cmd editor"));
    choose(cx);
    assert!(!drawn(cx, "build rename save"));
    begin_rename(cx);
    assert!(!drawn(cx, "build worker save"));
    click_on(cx, "build cmd edit");
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    assert!(!drawn(cx, "build rename save"));
}

/// What is typed in one of the panel's forms is not dropped for another: the
/// other does not open, the keys go where the text is, and who works the
/// stage says what is to be saved or cancelled first.
#[gpui::test]
fn what_is_typed_in_the_panel_keeps_its_place(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = with_groups(&yard, dir.path(), cx);
    in_panel(cx);
    let first = "Save or cancel the";
    // With the keys elsewhere, a press on another form's way in gives them
    // back to the field, where what comes next is typed.
    let press_and_type = |at: usize, text: &str, others: [&str; 2], cx: &mut VisualTestContext| {
        let mut text = text.to_string();
        for other in others {
            view.update_in(cx, |v, window, cx| {
                let focus = v.focus.clone();
                window.focus(&focus, cx)
            });
            click_on(cx, other);
            cx.simulate_input("2");
            text.push('2');
            assert_eq!(typed(&view, cx)[at].as_ref(), Some(&text), "{other}");
            assert!(!drawn(cx, "worker reviewers"));
            let kind = view.read_with(cx, |v, _| v.build_worker.as_ref().unwrap().fields.kind);
            assert_eq!(kind, None, "{other}");
        }
    };
    retype("scripts/typed", cx);
    click_on(cx, "build worker");
    cx.run_until_parked();
    assert!(!drawn(cx, "worker reviewers"));
    press_and_type(
        0,
        "scripts/typed",
        ["build rename", "build type herdr off"],
        cx,
    );
    assert!(!drawn(cx, "build rename save"));
    assert!(drawn(
        cx,
        &format!("build works held {first} command first.")
    ));
    assert!(
        drawn(cx, "build works meta"),
        "what runs it is said meanwhile"
    );
    click_on(cx, "build cmd editor cancel");
    wait(cx, "the command", |cx| drawn(cx, "build cmd edit"));

    begin_rename(cx);
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("shipped");
    press_and_type(1, "shipped", ["build cmd edit", "build type herdr off"], cx);
    assert!(!drawn(cx, "build cmd editor"));
    assert!(drawn(cx, &format!("build works held {first} name first.")));
    click_on(cx, "build rename cancel");
    wait(cx, "the name", |cx| drawn(cx, "build rename"));

    // A new group's name, and its command.
    new_command_group(cx);
    for (at, text) in [
        ("build group command", "scripts/check --all"),
        ("build group name", "checkers"),
    ] {
        in_group(at, text, cx);
        click_on(cx, "build rename");
        cx.run_until_parked();
        assert!(!drawn(cx, "build rename save"));
        let at = usize::from(at.ends_with("command")) + 2;
        assert_eq!(typed(&view, cx)[at].as_deref(), Some(text));
    }
    // A tile of the form's own is no other form, and lists its groups.
    click_on(cx, "build type manual off");
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        let edit = v.build_worker.as_ref().unwrap();
        assert_eq!(edit.fields.kind, Some("manual"));
    });
}

/// While one of the panel's forms is with the yard no other opens, so that a
/// refusal is said over what was typed, where it was.
#[gpui::test]
fn a_form_that_is_with_the_yard_keeps_its_place(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = with_groups(&yard, dir.path(), cx);
    let locked = json!({"error": "locked"});
    for command in ["group-set", "flow-set", "route-set"] {
        standin::answers(&program, command, 1, &locked);
    }
    let out = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.line_filing);
    in_panel(cx);
    retype("scripts/new --squash", cx);
    press_at_once(cx, "build cmd editor save");
    press_at_once(cx, "build type herdr off");
    press_at_once(cx, "build worker");
    assert!(out(cx) && !drawn_untick(cx, "worker reviewers"));
    answered(&view, cx);
    assert!(drawn(cx, "build cmd editor said") && !drawn(cx, "worker reviewers"));
    assert_eq!(typed(&view, cx)[0].as_deref(), Some("scripts/new --squash"));
    click_on(cx, "build cmd editor cancel");
    wait(cx, "the command", |cx| drawn(cx, "build cmd edit"));

    begin_rename(cx);
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("shipped");
    press_at_once(cx, "build rename save");
    press_at_once(cx, "build cmd edit");
    assert!(out(cx) && !drawn_untick(cx, "build cmd editor"));
    answered(&view, cx);
    assert!(drawn(cx, "build rename refused"));
    assert_eq!(typed(&view, cx)[1].as_deref(), Some("shipped"));
    click_on(cx, "build rename cancel");
    wait(cx, "the name", |cx| drawn(cx, "build rename"));

    choose(cx);
    press_at_once(cx, "build worker save");
    press_at_once(cx, "build cmd edit");
    assert!(out(cx) && !drawn_untick(cx, "build cmd editor"));
    answered(&view, cx);
    assert!(drawn(cx, "build form refused") && drawn(cx, "build worker save"));
    assert!(!drawn(cx, "build cmd editor"));
}

/// A + shuts the panel, and the name that was begun in it goes with it: it
/// has no keys once it is out of view.
#[gpui::test]
fn a_plus_shuts_the_name_that_was_begun(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = with_groups(&yard, dir.path(), cx);
    in_panel(cx);
    begin_rename(cx);
    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_keystrokes("escape");
    wait(cx, "the track alone", |cx| !drawn(cx, "build naming field"));
    view.read_with(cx, |v, _| {
        assert_eq!(v.layer_over(), None);
        assert_eq!(v.new_line_depot().as_deref(), Some("yardr"));
    });
}

/// A new stage's form and a name that was begun wait under the form of a new
/// line, as what else it covers does, and have no key meanwhile.
#[gpui::test]
fn what_is_begun_waits_under_a_new_line(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = with_groups(&yard, dir.path(), cx);
    let over = |cx: &mut VisualTestContext| {
        click_on(cx, "build flow pick");
        wait(cx, "the flows", |cx| drawn(cx, "build new line"));
        click_on(cx, "build new line");
        wait(cx, "the new line", |cx| drawn(cx, "new line"));
        view.read_with(cx, |v, _| {
            assert!(!v.build_rename_shown() && !v.station_form_shown(StationForm::Add));
        });
        cx.simulate_keystrokes("escape");
        wait(cx, "the track", |cx| drawn(cx, "build stage review"));
    };
    wait(cx, "the +", |cx| drawn(cx, "build plus 1"));
    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("approve");
    over(cx);
    assert!(drawn(cx, "build naming field"));
    view.read_with(cx, |v, cx| {
        let plus = v.build_plus.as_ref().unwrap();
        assert_eq!(plus.field.read(cx).value(), "approve");
    });
    click_on(cx, "build naming cancel");

    in_panel(cx);
    begin_rename(cx);
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("shipped");
    over(cx);
    assert!(drawn(cx, "build rename save"));
    assert_eq!(typed(&view, cx)[1].as_deref(), Some("shipped"));

    // It waits as well while the line that was made is open.
    form("notes", &view, cx);
    yard.answer("Flows", &flows(None, Some("short")).to_string());
    yard.answer_for("Line", "depot", "notes", &short_line("notes", &SMALLEST));
    cx.simulate_keystrokes("enter");
    wait(cx, "the new line", |cx| drawn(cx, "build stage backlog"));
    answered(&view, cx);
    view.read_with(cx, |v, _| assert_eq!(v.layer_over(), None));
    view.update_in(cx, |v, window, cx| {
        v.select(flow_row("yardr", "default").unwrap(), window, cx)
    });
    wait(cx, "the name", |cx| drawn(cx, "build rename save"));
    assert_eq!(typed(&view, cx)[1].as_deref(), Some("shipped"));
}

/// Types `text` in a field of a new group.
fn in_group(at: &'static str, text: &str, cx: &mut VisualTestContext) {
    let field = bounds_of(cx, at);
    cx.simulate_click(
        gpui::point(field.center().x, field.bottom() - px(8.)),
        gpui::Modifiers::default(),
    );
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(text);
}

/// Opens the form of a new group that runs a command, for the stage picked.
fn new_command_group(cx: &mut VisualTestContext) {
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build worker"));
    click_on(cx, "build type exec off");
    wait(cx, "the list", |cx| drawn(cx, "worker new"));
    click_on(cx, "worker new");
    wait(cx, "the form", |cx| drawn(cx, "build group command"));
}

/// An editor that waits in another flow changes nothing of it: a new group's
/// text keeps its place, and Esc lets go of the choice.
#[gpui::test]
fn an_editor_of_another_flow_leaves_the_panel_alone(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = with_groups(&yard, dir.path(), cx);
    let open = |name: &str, cx: &mut VisualTestContext| {
        let row = flow_row("yardr", name).unwrap();
        view.update_in(cx, |v, window, cx| v.select(row, window, cx));
        settle(cx);
    };
    open("repo", cx);
    view.update_in(cx, |v, window, cx| {
        let line = v.model.as_ref().unwrap().line_read_for("yardr").unwrap();
        let flow = line.flows.iter().find(|flow| flow.name == "repo").unwrap();
        let file = flow.stages[0].stage_file.clone();
        let at = crate::window::stagefile::StageAt::of("yardr", flow, "new");
        v.edit_stage_file(at, file.as_ref(), false, window, cx);
    });
    cx.run_until_parked();
    stage_type(&view, cx, "Build it well.\n");
    open("default", cx);
    view.read_with(cx, |v, _| assert!(v.stage_edit.is_some()));
    new_command_group(cx);
    in_group("build group command", "scripts/check", cx);
    click_on(cx, "build rename");
    cx.run_until_parked();
    assert!(!drawn(cx, "build rename save"));
    assert_eq!(typed(&view, cx)[3].as_deref(), Some("scripts/check"));
    let step = cx.update(|window, cx| view.read(cx).leave_state(window, cx).build_worker);
    assert!(step);
}

/// At the window's floor the way back to the track leaves the stage's page,
/// and a name that was begun on it is no layer any more.
#[gpui::test]
fn the_way_back_leaves_no_name_behind(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = with_groups(&yard, dir.path(), cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    click_on(cx, "build stage review");
    wait(cx, "the page", |cx| drawn(cx, "build back"));
    begin_rename(cx);
    click_on(cx, "build back");
    wait(cx, "the track", |cx| drawn(cx, "build stage review"));
    view.read_with(cx, |v, _| {
        assert_eq!(v.layer_over(), None);
        assert_eq!(v.new_line_depot().as_deref(), Some("yardr"));
    });
}

/// In a low window the form whose text is kept comes in view with the keys.
#[gpui::test]
fn what_is_typed_comes_in_view_in_a_low_window(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = with_groups(&yard, dir.path(), cx);
    let height = px(WINDOW_MIN_H);
    view.update(cx, |v, cx| {
        v.settings.text = 20;
        cx.notify();
    });
    cx.simulate_resize(gpui::size(px(1100.), height));
    let to_the_top = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        });
        cx.run_until_parked();
    };
    new_command_group(cx);
    in_group("build group command", "scripts/check", cx);
    to_the_top(cx);
    assert!(bounds_of(cx, "build group command").bottom() > height);
    click_on(cx, "build rename");
    settle(cx);
    assert!(bounds_of(cx, "build group command").bottom() <= height);
    assert!(bounds_of(cx, "build worker save").bottom() <= height);
}

/// A command whose group works the stage no more has no editor to be refused
/// in once the line is read again: the toast says why it was not saved.
#[gpui::test]
fn a_command_of_a_group_that_left_the_stage_is_refused_in_the_toast(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    retype("scripts/new", cx);
    // Another group has the stage, which has no line read again.
    let theirs = line("landers", "scripts/land");
    yard.answer_for("Line", "depot", "yardr", &theirs);
    click_on(cx, "build cmd editor save");
    wait(cx, "the other group's command", |cx| {
        drawn(cx, "build cmd scripts/land")
    });
    wait(cx, "the refusal", |cx| drawn(cx, "toast fault"));
    assert_eq!(
        said(&view, cx),
        "Not saved: no stage of yardr is worked by assembly now."
    );
    view.read_with(cx, |v, _| assert!(v.build_cmd.is_none()));
}

/// No command is opened from a line that is read again: it would be the one
/// that stood before the save.
#[gpui::test]
fn a_command_is_not_edited_over_an_old_line(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    retype("scripts/new", cx);
    // The write's own read is answered, and the one after it is not.
    let refused = r#"{"error": {"code": "error", "message": "busy"}}"#;
    yard.answer_once_status("Line", 200, &line("assembly", "scripts/old"));
    yard.answer_for("Line", "depot", "yardr", refused);
    click_on(cx, "build cmd editor save");
    wait(cx, "the failed read", |cx| {
        drawn(cx, "toast undo command") && drawn(cx, "build unread")
    });
    assert!(drawn(cx, "build cmd scripts/old"));
    click_on(cx, "build cmd edit");
    cx.run_until_parked();
    assert!(!drawn(cx, "build cmd editor"));
    yard.answer_for("Line", "depot", "yardr", &line("assembly", "scripts/new"));
    click_on(cx, "build again");
    wait(cx, "the new command", |cx| {
        drawn(cx, "build cmd scripts/new")
    });
    click_on(cx, "build cmd edit");
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    view.read_with(cx, |v, cx| {
        let edit = v.build_cmd.as_ref().unwrap();
        assert_eq!(edit.field.read(cx).value(), "scripts/new");
    });
}

/// What is mailed beside the form is of the depot it is for, and a depot that
/// has no flow says so in the picker however long its name is.
#[gpui::test]
fn the_form_s_depot_is_the_one_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (_view, _, cx) = in_build(&yard, dir.path(), "default", cx);
    click_on(cx, "build chat");
    click_on(cx, "build stage review");
    click_on(cx, "build depot");
    wait(cx, "the depots", |cx| drawn(cx, "build depot notes"));
    let note = bounds_of(cx, "build depot notes note").size.width;
    assert!(note > px(20.));
    let row = bounds_of(cx, &format!("build depot {LONG}"));
    let long = bounds_of(cx, &format!("build depot {LONG} note"));
    assert_eq!(long.size.width, note);
    assert!(long.right() <= row.right(), "{long:?} in {row:?}");
    click_on(cx, "build depot notes");
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    click_on(cx, "composer");
    cx.simulate_input("What should this start as?");
    cx.simulate_keystrokes("enter");
    wait(cx, "the mail", |_| !yard.asked("Mail").is_empty());
    assert_eq!(yard.asked("Mail")[0]["on"], "Build · notes · New Line");
}

/// The form over the Overview: at the page's margin at every width, with none
/// of the filters of the panel it stands in place of, and its depot off with
/// its other fields while the line is being made.
#[gpui::test]
fn the_form_over_the_overview_is_of_the_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let mut answer = bare();
    answer["result"]["travelling"] = json!(2);
    answer["result"]["unassigned"] = json!([
        {"bead": "yd-h", "title": "H", "expected": "1h", "remark": "held by jo",
         "tone": "red", "working": false, "held_by": "jo"},
        {"bead": "yd-m", "title": "M", "expected": "1h", "remark": "", "tone": "none",
         "working": true}]);
    let (view, cx) = on_overview(&yard, dir.path(), &answer, cx);
    assert!(drawn(cx, "panel stats"));
    click_on(cx, "build new line");
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    assert!(!drawn(cx, "panel stats"));
    for (w, h) in [(1200., 800.), (1440., 900.), (WINDOW_MIN, WINDOW_MIN_H)] {
        cx.simulate_resize(gpui::size(px(w), px(h)));
        cx.run_until_parked();
        let (title, card) = (bounds_of(cx, "arrivals title"), bounds_of(cx, "new line"));
        assert_eq!(title.left(), card.left(), "{w}");
    }
    let (cancel, make) = (
        bounds_of(cx, "new line cancel"),
        bounds_of(cx, "new line make"),
    );
    assert_eq!(cancel.top(), make.top(), "the buttons stand together");
    let list = |cx: &mut VisualTestContext| {
        click_on(cx, "build depot");
        cx.run_until_parked();
        drawn(cx, "build depot notes")
    };
    // None of them has a flow, so none is marked.
    assert!(list(cx) && !drawn(cx, "build depot notes note"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        v.build_new_line.as_mut().unwrap().sending = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!list(cx), "off while the line is made");
}

/// The page of a depot with no flow says so and has the way to its first
/// line, whose form stands on it; Undo leads back to the page. A window that
/// makes no lines reads the same words with no button.
#[gpui::test]
fn a_depot_with_no_flow_gets_its_line_on_its_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = in_build(&yard, dir.path(), "default", cx);
    let page = Selected::Line("notes".into());
    let open = |cx: &mut VisualTestContext| {
        let page = page.clone();
        view.update_in(cx, move |v, window, cx| v.select(page, window, cx));
        cx.run_until_parked();
    };
    let can = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(Id::MakeLine, window, cx))
    };
    // The row of a depot with nothing under way is folded among the quiet ones.
    view.update(cx, |v, cx| {
        v.switch_program = None;
        v.toggle_quiet(cx);
    });
    open(cx);
    assert_eq!(open_row(&view, cx), Some(page.clone()));
    assert!(drawn(cx, "first line") && !drawn(cx, "build new line"));
    assert!(!drawn(cx, "lines empty") && !can(cx));
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        cx.notify();
    });
    wait(cx, "the way in", |cx| drawn(cx, "build new line"));
    assert!(can(cx));
    cx.dispatch_action(MakeLine);
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    assert!(!drawn(cx, "build depot"), "it is the page's depot");
    cx.simulate_keystrokes("escape");
    wait(cx, "the page", |cx| drawn(cx, "first line"));
    click_on(cx, "build new line");
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    cx.simulate_input("short");
    yard.answer("Flows", &flows(None, Some("short")).to_string());
    yard.answer_for("Line", "depot", "notes", &short_line("notes", &SMALLEST));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    wait(cx, "the new line", |cx| {
        drawn(cx, "build stage backlog") && drawn(cx, "toast undo line")
    });
    yard.answer("Flows", &flows(None, None).to_string());
    click_on(cx, "toast undo line");
    wait(cx, "the page again", |cx| drawn(cx, "first line"));
    assert_eq!(open_row(&view, cx), Some(page));
}

/// Over a depot whose flows could not be read the Overview says of the other
/// alone that it has none.
#[gpui::test]
fn an_unread_depot_is_not_said_to_have_no_flow(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let mut answer = bare();
    answer["result"]["depots"][0]["error"] = json!("flows/default.flow: line 3");
    let (_view, cx) = on_overview(&yard, dir.path(), &answer, cx);
    assert!(drawn(cx, "first line notes has no flow yet."));
}
