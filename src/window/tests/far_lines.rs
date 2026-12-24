//! Window tests of the lines of a yard at an address in Build. Such a yard
//! takes how a group runs from this window, and no other change of a line: for
//! those the same forms put a request in the yardmaster's line, unsent.

use super::*;
use crate::model::{LineAsked, WorkerAsked};

const FORM: &str = "Ask Yardmaster";

/// The yard's groups: agents, and one that runs a command.
fn groups() -> String {
    json!({"result": [
        {"name": "reviewers", "runner": "herdr", "limit": 1,
         "config": {"kind": "claude", "model": "opus"}},
        {"name": "assembly", "runner": "exec", "limit": 1,
         "config": {"cmd": "scripts/assemble --squash"}}]})
    .to_string()
}

/// The window on `yard`, followed at its address, in Build of yardr's own line
/// with the stage review picked.
fn at_review<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let depots = flows["result"]["depots"].as_array_mut().unwrap();
    // No bead is on its way, so that nothing holds the line.
    depots[0]["flows"][0]["stages"][1]["beads"] = json!([]);
    yard.answer("Flows", &flows.to_string());
    let line = panel_line(&numbered("the check", 12)).to_string();
    yard.answer_for("Line", "depot", "yardr", &line);
    let route = json!({"id": "r1", "stage": "review", "depot": "yardr", "group": "reviewers"});
    yard.answer("Routes", &json!({"result": [route]}).to_string());
    yard.answer("Groups", &groups());
    let models = json!([
        {"kind": "claude", "label": "Claude Code", "in_use": true, "models": ["opus", "sonnet"]},
        {"kind": "codex", "label": "Codex", "in_use": true, "models": ["gpt-5.5"]}]);
    let models = json!({"result": {"kinds": models}});
    yard.answer("Providers", &models.to_string());
    let file = dir.join("footplate/settings.json");
    Settings {
        yards: vec![listed("far", yard, &file)],
        open: "far".to_string(),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let (view, cx) = opened_at(Env::default(), &file, cx);
    cx.simulate_resize(gpui::size(px(1600.), px(1000.)));
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| {
                m.is_operator()
                    && !m.depots().is_empty()
                    && m.routes().is_some()
                    && m.groups().is_some()
                    && m.providers().is_some()
            })
        })
    });
    to_timetable(&view, cx);
    let own = Selected::Flow("yardr".into(), "default".into(), String::new());
    view.update_in(cx, |v, window, cx| v.select(own, window, cx));
    cx.run_until_parked();
    click_on(cx, "edit line");
    wait(cx, "the line", |cx| drawn(cx, "build stage review"));
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build worker"));
    (view, cx)
}

/// That the last request in the yardmaster's line is `asked`.
fn requested(view: &Entity<Footplate>, asked: LineAsked, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let (draft, words) = (typed(view, cx), asked.words());
    assert!(draft.ends_with(&words), "{draft:?} has no {words:?}");
}

fn retyped(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(text);
    cx.run_until_parked();
}

/// Each change of a line is asked for in words of its own, which stand under
/// one another in the yardmaster's line, and nothing is written or sent.
#[gpui::test]
fn a_change_of_a_line_is_asked_of_the_yardmaster(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = at_review(&yard, dir.path(), cx);
    let act = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.line_act("Save"))
    };
    assert_eq!(act(&view, cx), FORM);

    click_on(cx, "build rename");
    wait(cx, "the field", |cx| drawn(cx, "build rename save"));
    retyped("check", cx);
    click_on(cx, "build rename save");
    let renamed = LineAsked::StageRenamed {
        line: "default",
        stage: "review",
        to: "check",
    };
    requested(&view, renamed, cx);
    assert!(!drawn(cx, "build rename field"));

    click_on(cx, "build type exec off");
    wait(cx, "the command groups", |cx| drawn(cx, "worker assembly"));
    click_on(cx, "worker assembly");
    wait(cx, "its button", |cx| drawn(cx, "build worker save"));
    click_on(cx, "build worker save");
    let worked = LineAsked::StageWorked {
        line: "default",
        stage: "review",
        worker: WorkerAsked::Group("assembly"),
    };
    requested(&view, worked, cx);
    wait(cx, "the stage as it is", |cx| {
        !drawn(cx, "build worker save") && drawn(cx, "build runs limit 1")
    });

    click_on(cx, "build delete review");
    click_on(cx, "build confirm delete");
    let removed = LineAsked::StageRemoved {
        line: "default",
        stage: "review",
        onto: "approved",
    };
    requested(&view, removed, cx);
    assert!(
        drawn(cx, "build stage review"),
        "it stands until it is done"
    );

    click_on(cx, "build stage merged");
    click_on(cx, "build cmd edit");
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    click_on(cx, "build cmd editor");
    retyped("scripts/ship", cx);
    click_on(cx, "build cmd editor save");
    let command = LineAsked::Command {
        group: "assembly",
        cmd: "scripts/ship",
    };
    requested(&view, command, cx);
    assert!(!drawn(cx, "build cmd editor"));

    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("approve");
    let name = bounds_of(cx, "build naming field");
    let who = gpui::point(name.right() + px(60.), name.bottom() - px(10.));
    cx.simulate_click(who, gpui::Modifiers::default());
    wait(cx, "who can work it", |cx| drawn(cx, "worker new"));
    click_on(cx, "worker new");
    click_on(cx, "build type People off");
    click_on(cx, "build member jo off");
    view.update_in(cx, |v, window, cx| {
        let group = v.build_plus.as_ref().unwrap().fields.group.clone();
        window.focus(&group.focus_handle(cx), cx);
    });
    cx.simulate_input("signers");
    cx.run_until_parked();
    click_on(cx, "build naming add");
    let added = LineAsked::StageAdded {
        line: "default",
        stage: "approve",
        after: "review",
        before: "approved",
        worker: WorkerAsked::People {
            group: "signers",
            members: &["jo".to_string()],
        },
    };
    requested(&view, added, cx);
    assert!(!drawn(cx, "build naming"));

    assert_eq!(typed(&view, cx).matches("Please ").count(), 5);
    for call in ["Mail", "PutGroupSettings", "PutRoute", "PutStageFile"] {
        assert!(yard.asked(call).is_empty(), "{call}");
    }
}

/// So are a new line, which may start as a copy of one that a depot follows,
/// and a line that goes.
#[gpui::test]
fn a_line_is_asked_for_and_asked_away(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = at_review(&yard, dir.path(), cx);
    cx.dispatch_action(MakeLine);
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    // The names it is held to are the flows its depots follow, the
    // repository's among them.
    for name in ["default", "repo"] {
        retyped(name, cx);
        assert!(drawn(cx, "new line held"), "{name} is taken");
    }
    retyped("sketch", cx);
    click_on(cx, "new line make");
    let made = LineAsked::Made {
        depot: "yardr",
        kind: "",
        line: "sketch",
        copy: "",
    };
    requested(&view, made, cx);
    assert!(!drawn(cx, "new line"));

    let own = Selected::Flow("yardr".into(), "default".into(), String::new());
    view.update(cx, |v, cx| v.build_delete_line(&own, cx));
    let gone = LineAsked::Removed {
        depot: "yardr",
        kind: "",
        line: "default",
        shared: false,
    };
    requested(&view, gone, cx);
    assert!(yard.asked("Mail").is_empty());
}

/// The model of a group and how many run at once are written at once, by the
/// yard's own call, and Undo puts them back. The yard takes no other harness
/// from here, so that is no choice. A refusal keeps what was picked.
#[gpui::test]
fn how_a_group_runs_is_saved_at_the_yard(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = at_review(&yard, dir.path(), cx);
    wait(cx, "the settings", |cx| drawn(cx, "build runs limit 1"));
    assert!(drawn(cx, "build runs harness words") && !drawn(cx, "build runs harness"));

    click_on(cx, "build runs model");
    wait(cx, "the models", |cx| {
        drawn(cx, "build runs model pick sonnet")
    });
    click_on(cx, "build runs model pick sonnet");
    click_on(cx, "build runs limit more");
    let refusal = json!({"error": {"code": "error", "message": "not now"}});
    yard.answer_once_status("PutGroupSettings", 200, &refusal.to_string());
    click_on(cx, "build runs save");
    wait(cx, "the refusal", |cx| drawn(cx, "build form refused"));
    view.read_with(cx, |v, _| {
        let said = v.build_worker.as_ref().unwrap().fields.said.clone();
        assert_eq!(said.as_deref(), Some("Not saved: not now."));
    });
    assert!(drawn(cx, "build runs limit 2"));

    wait(cx, "the line read again", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    let line = |model: &str| {
        let mut line = panel_line(&numbered("the check", 12));
        line["result"]["flows"][0]["stages"][1]["route"]["chain"][0]["model"] = json!(model);
        line.to_string()
    };
    yard.answer_for("Line", "depot", "yardr", &line("sonnet"));
    click_on(cx, "build runs save");
    wait(cx, "saved", |cx| drawn(cx, "toast undo runs"));
    let sent = yard.asked("PutGroupSettings");
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1]["group"], "reviewers");
    assert_eq!(sent[1]["set"], json!({"model": "sonnet"}));
    assert_eq!(sent[1]["limit"], json!(2));
    assert_eq!(sent[1]["expect"], json!({"model": "opus", "limit": 1}));
    assert_eq!(sent[1]["weighed"], json!(true));
    assert_eq!(
        notice(&view, cx),
        "reviewers saved: model sonnet, 2 at once"
    );
    assert_eq!(typed(&view, cx), "", "the yardmaster is not asked");

    yard.answer_for("Line", "depot", "yardr", &line("opus"));
    click_on(cx, "toast undo runs");
    wait(cx, "undone", |cx| {
        notice(&view, cx) == "reviewers is as it was"
    });
    let sent = yard.asked("PutGroupSettings");
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[2]["set"], json!({"model": "opus"}));
    assert_eq!(sent[2]["limit"], json!(1));
}
