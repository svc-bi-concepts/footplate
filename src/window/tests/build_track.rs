//! Window tests of Build: the track, a stage's panel, the editors and what is
//! sent.

use super::*;

use crate::window::build::{BuildPick, undo_holds};

/// yardr's panel line with review gone from the default flow.
fn without_review(line: &Value) -> Value {
    let mut line = line.clone();
    let stages = &mut line["result"]["flows"][0]["stages"];
    stages.as_array_mut().unwrap().remove(1);
    stages[0]["next"] = json!(["approved"]);
    line
}

fn read(line: &Value) -> crate::api::Line {
    serde_json::from_value(line["result"].clone()).unwrap()
}

/// What Edit's Undo would take back now.
#[cfg(unix)]
fn undo_named(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<&'static str> {
    cx.update(|window, cx| view.read(cx).undo_stands(window, cx))
}

/// The flow an installed line brought is changed as the yard's own is: a stage
/// added, renamed, taken away and given to another, with the way back.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn an_installed_line_is_edited_as_the_yard_s_own(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let stages = &mut flows["result"]["depots"][0]["flows"][0]["stages"];
    stages[0]["beads"] = stages[1]["beads"].take();
    yard.answer("Flows", &flows.to_string());
    let mut line = panel_line(&numbered("the check", 12));
    line["result"]["flows"][0]["source"] = json!("pack starter");
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    standin::answers(&program, "flow-set", 0, &json!({"name": "default"}));
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    click_on(cx, "build stage review");
    for act in [
        "build plus 0",
        "build rename",
        "build delete review",
        "build worker",
    ] {
        assert!(drawn(cx, act), "{act}");
    }

    // `Flows` says "store" of it, and its beads are counted all the same.
    let mut busy = flows.clone();
    let stages = &mut busy["result"]["depots"][0]["flows"][0]["stages"];
    stages[1]["beads"] = json!([{"bead": "yd-r", "title": "R", "expected": "1h", "remark": "",
        "tone": "none", "working": false}]);
    let read = |flows: &Value| serde_json::from_value(flows["result"].clone()).unwrap();
    view.update(cx, |v, cx| v.change(cx, |m| m.flows(read(&busy))));
    click_on(cx, "build delete review");
    assert!(drawn(cx, "build held ok"));
    click_on(cx, "build held ok");
    view.update(cx, |v, cx| v.change(cx, |m| m.flows(read(&flows))));

    yard.answer_for("Line", "depot", "yardr", &without_review(&line).to_string());
    click_on(cx, "build delete review");
    click_on(cx, "build confirm delete");
    wait(cx, "the way back", |cx| drawn(cx, "toast undo deletion"));
    assert_eq!(undo_named(&view, cx), Some("Delete Stage"));
    let set = |calls: Vec<String>| calls.iter().filter(|c| c.contains("[flow] [set]")).count();
    assert_eq!(set(standin::calls(&program)), 1);
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    click_on(cx, "toast undo deletion");
    wait(cx, "review again", |cx| drawn(cx, "build stage review"));
    assert_eq!(set(standin::calls(&program)), 2);
}

/// Build's last write is ⌘Z's after its toast has gone, once, and not after a
/// read of the line that differs from what the write left.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn undo_takes_back_build_s_last_write_after_its_toast(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let stages = &mut flows["result"]["depots"][0]["flows"][0]["stages"];
    stages[0]["beads"] = stages[1]["beads"].take();
    yard.answer("Flows", &flows.to_string());
    let line = panel_line(&numbered("the check", 12));
    let deleted = without_review(&line);
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    standin::answers(&program, "flow-set", 0, &json!({"name": "default"}));
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    let delete = |cx: &mut VisualTestContext| {
        yard.answer_for("Line", "depot", "yardr", &deleted.to_string());
        click_on(cx, "build stage review");
        click_on(cx, "build delete review");
        click_on(cx, "build confirm delete");
        wait(cx, "the line without review", |cx| {
            drawn(cx, "toast undo deletion")
                && drawn(cx, "build stage approved")
                && !drawn(cx, "build stage review")
        });
        // While another write is on its way a press spends no undo, and
        // Edit's Undo has none to name.
        view.update_in(cx, |v, window, cx| {
            v.line_filing = true;
            v.press_notice_act(window, cx);
            assert_eq!(v.undo_stands(window, cx), None);
            assert!(v.build_undoes().is_none());
            v.line_filing = false;
            assert_eq!(v.undo_stands(window, cx), Some("Delete Stage"));
        });
        assert!(drawn(cx, "toast undo deletion"));
        // The toast goes, as its six seconds take it.
        view.update(cx, |v, cx| v.notice(String::new(), cx));
        cx.run_until_parked();
        assert!(!drawn(cx, "toast undo deletion"));
    };
    assert_eq!(undo_named(&view, cx), None);
    delete(cx);
    assert_eq!(undo_named(&view, cx), Some("Delete Stage"));

    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "review again", |cx| drawn(cx, "build stage review"));
    let original = read(&line);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("flow")).unwrap(),
        model::line_flow_json(&original.flows[0].stages)
    );
    assert_eq!(standin::calls(&program).len(), 2);
    assert_eq!(undo_named(&view, cx), None, "it is taken back once");

    // Someone else changes the flow: what ⌘Z would put back is not what
    // was changed any more.
    view.update(cx, |v, cx| {
        v.build_pick = None;
        v.notice(String::new(), cx);
    });
    delete(cx);
    assert_eq!(undo_named(&view, cx), Some("Delete Stage"));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    view.update(cx, |v, cx| v.change(cx, |m| m.reread_line("yardr")));
    wait(cx, "another's flow", |cx| drawn(cx, "build stage review"));
    assert_eq!(undo_named(&view, cx), None);
    cx.simulate_keystrokes("secondary-z");
    cx.run_until_parked();
    assert_eq!(standin::calls(&program).len(), 3, "nothing is written");
}

/// Whether a read of the line still stands as Build's write left it.
#[test]
fn an_undo_holds_while_the_line_reads_as_the_write_left_it() {
    let line = panel_line("");
    let (before, after) = (read(&line), read(&without_review(&line)));
    let flow = model::Undo::Flow(Box::new(model::FlowRestore {
        depot: "yardr".into(),
        flow: "default".into(),
        stage: "review".into(),
        text: model::line_flow_json(&before.flows[0].stages),
        after: model::line_flow_json(&after.flows[0].stages),
        added: None,
        renamed: None,
    }));
    assert!(undo_holds(&flow, &after));
    assert!(!undo_holds(&flow, &before));

    let worked = |id: &str, group: &str| {
        let mut line = panel_line("");
        let route = &mut line["result"]["flows"][0]["stages"][1]["route"];
        route["id"] = json!(id);
        route["chain"][0]["name"] = json!(group);
        read(&line)
    };
    let worker = model::Undo::Worker(Box::new(model::WorkerRestore {
        depot: "yardr".into(),
        stage: "review".into(),
        group: "checkers".into(),
        routes: vec![model::PreviousWorker {
            expected: json!({}),
            depot: "yardr".into(),
            id: "r-1".into(),
            previous: Some("reviewers".into()),
        }],
    }));
    for (line, holds, what) in [
        (worked("r-1", "checkers"), true, "as it was left"),
        (worked("r-1", "others"), false, "another worker"),
        (worked("r-9", "others"), true, "a route it did not touch"),
        (after, false, "the stage gone"),
    ] {
        assert_eq!(undo_holds(&worker, &line), holds, "{what}");
    }

    let command = |is: &str| {
        model::Undo::Command(Box::new(model::CommandRestore {
            depot: "yardr".into(),
            group: "assembly".into(),
            was: "scripts/old".into(),
            is: is.into(),
        }))
    };
    assert!(undo_holds(&command("scripts/assemble --squash"), &before));
    assert!(!undo_holds(&command("scripts/land"), &before));

    let prompt = |path: &str| {
        model::Undo::Prompt(Box::new(model::PromptRestore {
            depot: "yardr".into(),
            group: "reviewers".into(),
            path: path.into(),
            digest: String::new(),
        }))
    };
    let named = model::line_group(&before, "reviewers").unwrap();
    let named = &named.prompt.as_ref().unwrap().path;
    assert!(undo_holds(&prompt(named), &before));
    assert!(!undo_holds(&prompt("/elsewhere.md"), &before));

    let text = model::line_flow_json(&before.flows[0].stages);
    let made = |flow: &str, text: &str| {
        model::Undo::Line(Box::new(model::LineRestore {
            flow_type: String::new(),
            depot: "yardr".into(),
            flow: flow.into(),
            text: text.into(),
            previous: None,
            back: Selected::Arrivals,
        }))
    };
    assert!(undo_holds(&made("default", &text), &before));
    assert!(
        !undo_holds(&made("short", &text), &before),
        "pointed elsewhere"
    );
    assert!(
        !undo_holds(&made("default", ""), &before),
        "another changed it"
    );
}

/// The panel folds a long text behind Show All, says how much is hidden and
/// what the notes on a title are under the pointer, and names no key for the
/// way back at the floor, since Esc has no step for it. The picked stage
/// keeps its fill under the pointer.
#[gpui::test]
fn the_panel_says_its_quiet_words_and_its_page_leads_back(cx: &mut TestAppContext) {
    use crate::window::ui::{key_tip_given, key_tips_forget};
    key_tips_forget();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    click_on(cx, "build stage review");
    wait(cx, "the fold", |cx| drawn(cx, "build read stagefile whole"));
    hover_on(cx, "build stage review");
    let picked = [palette(cx).picked().into()];
    assert_eq!(super::colours::fills(cx, "build stage review"), picked);
    click_on(cx, "build read stagefile whole");
    assert!(!drawn(cx, "build read stagefile whole"));

    click_on(cx, "build stage approved");
    wait(cx, "the members", |cx| drawn(cx, "build members note"));
    click_on(cx, "build stage merged");
    wait(cx, "the command", |cx| drawn(cx, "build cmd note"));

    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    wait(cx, "the page", |cx| drawn(cx, "build back"));
    assert_eq!(
        key_tip_given("build back").as_deref(),
        Some("Back to default")
    );
    let (back, panel) = (bounds_of(cx, "build back"), bounds_of(cx, "build panel"));
    assert!(back.right() < panel.center().x, "{back:?} over {panel:?}");
    click_on(cx, "build back");
    view.read_with(cx, |v, _| assert_eq!(v.build_pick, None));
}

/// In the smallest window a form in Build comes in view down to its buttons
/// as it opens and as it grows: what it still asks for, Cancel and the act
/// are seen, and the page stays where a reader puts it after.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_form_s_buttons_come_in_view_as_it_opens_and_grows(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    yard.answer(
        "Groups",
        &json!({"result": [
            {"name": "reviewers", "runner": "herdr", "config": {"kind": "codex"}},
            {"name": "people", "runner": "manual", "members": ["jo"]},
        ]})
        .to_string(),
    );
    yard.answer("Routes", r#"{"result": []}"#);
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    view.update(cx, |v, cx| {
        v.settings.text = 20;
        cx.notify();
    });
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    cx.run_until_parked();
    let within = |cx: &mut VisualTestContext, id: &str| {
        cx.run_until_parked();
        let pane = view.read_with(cx, |v, _| v.decision.bounds());
        let row = bounds_of(cx, id);
        assert!(
            pane.top() <= row.top() && row.bottom() <= pane.bottom(),
            "{id}: {row:?} in {pane:?}"
        );
    };
    click_on(cx, "build plus 0");
    within(cx, "build naming cancel");
    within(cx, "build naming add");
    // The page is the reader's after that.
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::Point::default());
        cx.notify();
    });
    cx.run_until_parked();
    let offset = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.decision.offset().y);
    assert_eq!(offset(cx), px(0.));
    click_on(cx, "build naming worker");
    wait(cx, "the list", |cx| drawn(cx, "worker new"));
    click_on(cx, "worker new");
    wait(cx, "what its agents may do", |cx| {
        drawn(cx, "new agents permission note")
    });
    within(cx, "build naming add");
    assert!(offset(cx) < px(0.));
    click_on(cx, "build naming cancel");

    view.update(cx, |v, cx| {
        v.build_pick = Some(BuildPick {
            depot: "yardr".into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: "merged".into(),
        });
        v.decision.set_offset(gpui::Point::default());
        cx.notify();
    });
    wait(cx, "the command", |cx| drawn(cx, "build cmd edit"));
    view.update_in(cx, |v, window, cx| {
        v.build_edit_cmd("yardr", "assembly", "make install", window, cx)
    });
    within(cx, "build cmd editor cancel");
    within(cx, "build cmd editor save");

    // A pick of who works a station brings its Save, under a track too.
    cx.simulate_resize(gpui::size(px(1000.), px(WINDOW_MIN_H)));
    click_on(cx, "build cmd editor cancel");
    view.update(cx, |v, cx| {
        v.build_pick.as_mut().unwrap().stage = "review".into();
        v.decision.set_offset(gpui::Point::default());
        cx.notify();
    });
    wait(cx, "the station", |cx| drawn(cx, "build worker"));
    let above = bounds_of(cx, "build worker").bottom()
        - view.read_with(cx, |v, _| v.decision.bounds().bottom());
    view.update(cx, |v, cx| {
        v.decision
            .set_offset(gpui::point(px(0.), -above.max(px(0.))));
        cx.notify();
    });
    cx.run_until_parked();
    click_on(cx, "build worker");
    wait(cx, "the list", |cx| drawn(cx, "worker people"));
    click_on(cx, "worker people");
    within(cx, "build worker cancel");
    within(cx, "build worker save");
}

/// The flow's name stands whole in the head's picker, which is all that says
/// it: the picker grows with the name, from the depot's width on.
#[test]
fn the_flow_s_picker_holds_its_name() {
    use crate::window::arrivals::build_flow_wide;
    use crate::window::metrics::words_wide;
    assert_eq!(build_flow_wide("default".len()), 7.5);
    for name in ["design.design", "type/release", "nightly-release-check"] {
        let wide = build_flow_wide(name.chars().count());
        // Its field's sides and its chevron take 42 of the pixels.
        assert!(
            wide * 16. - 42. >= words_wide(name.len(), 16.),
            "{name} {wide}"
        );
    }
    assert!(build_flow_wide(400) <= 20.);
}

/// Build on yardr's default flow with review picked, whose writes the
/// stand-in yardr at `program` answers, with the yard's groups and its route
/// for review read.
#[cfg(unix)]
pub(super) fn on_review<'a>(
    yard: &Yard,
    program: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let stages = &mut flows["result"]["depots"][0]["flows"][0]["stages"];
    stages[0]["beads"] = stages[1]["beads"].take();
    yard.answer("Flows", &flows.to_string());
    let route = json!({"id": "r1", "stage": "review", "depot": "yardr", "group": "reviewers"});
    yard.answer("Routes", &json!({"result": [route]}).to_string());
    yard.answer("Groups", &groups_with(&[]));
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(yard, "default", 1200., 800., cx);
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.to_path_buf());
        v.switch_path = Some("/usr/bin:/bin".into());
        v.env.yard = None;
        cx.notify();
    });
    wait(cx, "the routes", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().routes().is_some())
    });
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build worker"));
    (view, cx)
}

/// The yard's groups: one of agents, one that runs a command, and `more`
/// people's groups of jo's.
#[cfg(unix)]
pub(super) fn groups_with(more: &[&str]) -> String {
    let mut groups = vec![
        json!({"name": "reviewers", "runner": "herdr", "limit": 1,
               "config": {"kind": "claude", "model": "opus"}}),
        json!({"name": "assembly", "runner": "exec", "limit": 1,
               "config": {"cmd": "scripts/assemble"}}),
    ];
    groups.extend(
        (more.iter()).map(|name| json!({"name": name, "runner": "manual", "members": ["jo"]})),
    );
    json!({ "result": groups }).to_string()
}

/// yardr's panel line with review under the name `to`.
#[cfg(unix)]
fn review_named(to: &str) -> Value {
    let mut line = panel_line(&numbered("the check", 12));
    let stages = &mut line["result"]["flows"][0]["stages"];
    stages[1]["stage"] = json!(to);
    stages[0]["next"] = json!([to]);
    line
}

/// The line the last read left stays in view while a write has it read
/// again, with the picked stage's panel, and nothing is written from it
/// until the answer is there. One that fails says so over it, with Try
/// Again, which mends it.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn the_line_stays_in_view_while_it_is_read_again(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    let stands = |cx: &mut VisualTestContext| {
        assert!(drawn(cx, "build stage review") && drawn(cx, "build panel name"));
        assert!(!drawn(cx, "build reading"));
    };
    let presses = |cx: &mut VisualTestContext| {
        for press in [
            "build rename",
            "build delete review",
            "build read stagefile edit",
            "build read prompt edit",
        ] {
            click_on(cx, press);
        }
        view.read_with(cx, |v, _| {
            assert!(v.build_rename.is_none() && v.build_delete.is_none());
            assert!(v.stage_edit.is_none());
        });
    };
    // The read is on its way: what asks for it is not made here.
    view.update(cx, |v, cx| {
        let asked = v.model.as_mut().unwrap().reread_line("yardr");
        assert_eq!(asked.len(), 1);
        cx.notify();
    });
    stands(cx);
    assert!(!drawn(cx, "build unread"));
    presses(cx);

    let locked = r#"{"error": {"code": "error", "message": "the store is locked"}}"#;
    yard.answer_once_status("Line", 200, locked);
    view.update(cx, |v, cx| v.build_read_again("yardr", cx));
    wait(cx, "the failure", |cx| drawn(cx, "build unread"));
    stands(cx);
    presses(cx);
    view.read_with(cx, |v, _| {
        let model = v.model.as_ref().unwrap();
        assert_eq!(model.line_why(), Some("the store is locked"));
    });
    assert!(standin::calls(&program).is_empty());

    click_on(cx, "build again");
    wait(cx, "the line", |cx| !drawn(cx, "build unread"));
    stands(cx);
    click_on(cx, "build rename");
    assert!(drawn(cx, "build rename field"));
}

/// A name the yard refuses stands in its field with what the yard said, and
/// not in a toast that goes; another one typed takes the words away, and one
/// the yard takes has the panel follow the stage, which it does not leave
/// meanwhile.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_refused_rename_keeps_what_was_typed(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    click_on(cx, "build rename");
    wait(cx, "the field", |cx| drawn(cx, "build rename field"));
    // The name stands picked as the field opens.
    cx.simulate_input("check");
    standin::answers(&program, "flow-set", 1, &json!({"error": "yd-a moved"}));
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| drawn(cx, "build rename refused"));
    view.update_in(cx, |v, window, cx| {
        let open = v.build_rename.as_ref().unwrap();
        assert_eq!(open.said.as_deref(), Some("Not renamed: yd-a moved."));
        assert_eq!(open.field.read(cx).value().as_str(), "check");
        assert!(open.field.focus_handle(cx).is_focused(window));
        assert_eq!(v.model.as_ref().unwrap().notice.text, "");
        assert_eq!(v.build_pick.as_ref().unwrap().stage, "review");
    });
    cx.simulate_input("s");
    assert!(!drawn(cx, "build rename refused"));

    for command in ["flow-set", "flow-set-stage", "route-rm"] {
        standin::answers(&program, command, 0, &json!({}));
    }
    standin::answers(&program, "route-add", 0, &json!({"id": "r2"}));
    let named = review_named("checks").to_string();
    yard.answer_for("Line", "depot", "yardr", &named);
    wait(cx, "the line", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    cx.simulate_keystrokes("enter");
    wait(cx, "the new name", |cx| {
        assert!(!drawn(cx, "build reading"));
        assert!(drawn(cx, "build panel name"), "the panel stays");
        drawn(cx, "build stage checks")
    });
    view.read_with(cx, |v, _| {
        assert!(v.build_rename.is_none());
        assert_eq!(v.build_pick.as_ref().unwrap().stage, "checks");
    });
    let calls = standin::calls(&program);
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.starts_with("[flow] [set] "))
            .count(),
        2
    );
}

/// The heading of a stage's panel holds its words at every text size: the
/// name whole, however long it is, with Rename beside it, and Cancel inside
/// the panel while it is renamed.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_stage_s_name_is_whole_at_a_larger_text_size(cx: &mut TestAppContext) {
    use crate::setup::standin;
    use crate::window::ui::measured_text;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    let within = |cx: &mut VisualTestContext, part: &str| {
        let (part, panel) = (bounds_of(cx, part), bounds_of(cx, "build panel"));
        assert!(
            part.left() > panel.left() && part.right() < panel.right(),
            "{part:?} in {panel:?}"
        );
    };
    let wide = |cx: &mut VisualTestContext| bounds_of(cx, "build caption Type").size.width;
    let usual = wide(cx);
    for text in [settings::TEXT_MIN, 20] {
        view.update(cx, |v, cx| {
            v.settings.text = text;
            cx.notify();
        });
        for (width, height) in [(1200., 800.), (WINDOW_MIN, WINDOW_MIN_H)] {
            cx.simulate_resize(gpui::size(px(width), px(height)));
            cx.run_until_parked();
            assert_eq!(measured_text("build panel name").0, "review", "at {text}");
            within(cx, "build rename");
            for tile in ["herdr on", "exec off", "manual off"] {
                within(cx, &format!("build type {tile}"));
            }
            click_on(cx, "build rename");
            wait(cx, "the field", |cx| drawn(cx, "build rename field"));
            for part in ["field", "cancel", "save"] {
                within(cx, &format!("build rename {part}"));
            }
            let (field, tile) = (
                bounds_of(cx, "build rename field"),
                bounds_of(cx, "build type herdr on"),
            );
            assert!(field.bottom() < tile.top());
            click_on(cx, "build rename cancel");
        }
        cx.simulate_resize(gpui::size(px(1200.), px(800.)));
        cx.run_until_parked();
        match text == 20 {
            true => assert!(wide(cx) > usual),
            false => assert!(wide(cx) < usual),
        }
    }

    let long = "production-approval-of-the-release";
    yard.answer_for("Line", "depot", "yardr", &review_named(long).to_string());
    view.update(cx, |v, cx| v.build_read_again("yardr", cx));
    let stage = format!("build stage {long}");
    wait(cx, "the long name", |cx| drawn(cx, &stage));
    click_on(cx, &stage);
    assert_eq!(measured_text("build panel name").0, long);
    within(cx, "build panel name");
    within(cx, "build rename");
}

/// An Undo of a rename that puts the flow back and not its route says that it
/// failed and how far it went, and Build shows the stage by its old name, with
/// its panel.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn an_undo_of_a_name_left_half_way_shows_what_the_yard_has(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    takes_renames(&program);
    click_on(cx, "build rename");
    wait(cx, "the field", |cx| drawn(cx, "build rename field"));
    cx.simulate_input("checks");
    let as_it_was = panel_line(&numbered("the check", 12)).to_string();
    let named = review_named("checks").to_string();
    yard.answer_for("Line", "depot", "yardr", &named);
    cx.simulate_keystrokes("enter");
    wait(cx, "the new name", |cx| {
        drawn(cx, "build stage checks")
            && drawn(cx, "toast undo deletion")
            && view.read_with(cx, |v, _| !v.line_held())
    });

    standin::answers(
        &program,
        "route-add",
        1,
        &json!({"error": "the yard is busy"}),
    );
    // Asked right before the write, the yard has the new name still.
    let route = json!({"id": "r2", "stage": "checks", "depot": "yardr", "group": "reviewers"});
    yard.answer("Routes", &json!({"result": [route]}).to_string());
    yard.answer_once_status("Line", 200, &named);
    yard.answer_for("Line", "depot", "yardr", &as_it_was);
    let asked = yard.asked("Line").len();
    click_on(cx, "toast undo deletion");
    wait(cx, "the refusal", |cx| {
        told(&view, cx).starts_with("Undo failed")
    });
    assert_eq!(
        told(&view, cx),
        "Undo failed: The flow is back, but a route could not be put back: the yard is busy."
    );
    wait(cx, "the old name", |cx| {
        drawn(cx, "build stage review") && view.read_with(cx, |v, _| !v.line_held())
    });
    assert_eq!(yard.asked("Line").len(), asked + 2);
    assert!(!drawn(cx, "build stage checks"));
    assert!(drawn(cx, "build panel name"), "the panel stays");
    view.read_with(cx, |v, _| {
        assert_eq!(v.build_pick.as_ref().unwrap().stage, "review");
    });
}

/// A new stage the yard refuses stays in its form as it was typed, with what
/// the yard said. Where its group was made first the form has that group from
/// then on, so that Add again makes no second one.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_refused_stage_keeps_its_form_and_the_group_it_made(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("approve");
    // New Group… stands beside the list. Its name is offered, goes by who
    // works it, and has the keys: what is typed takes its place.
    click_on(cx, "build worker new");
    let offered = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let form = v.build_plus.as_ref().unwrap();
            form.fields.group.read(cx).value().to_string()
        })
    };
    wait(cx, "the name", |cx| offered(cx) == "approve-agents");
    assert!(!drawn(cx, "build worker new"));
    click_on(cx, "build type People off");
    wait(cx, "the people's name", |cx| {
        offered(cx) == "approve-people"
    });
    cx.simulate_input("approvers-two");
    click_on(cx, "build member jo off");
    assert_eq!(offered(cx), "approvers-two");
    view.update_in(cx, |v, window, cx| {
        let group = v.build_plus.as_ref().unwrap().fields.group.clone();
        window.focus(&group.focus_handle(cx), cx);
    });
    standin::answers(&program, "group-add", 0, &json!({}));
    standin::answers(&program, "route-add", 1, &json!({"error": "no such depot"}));
    yard.answer("Groups", &groups_with(&["approvers-two"]));
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| drawn(cx, "build form refused"));
    view.read_with(cx, |v, cx| {
        let form = v.build_plus.as_ref().unwrap();
        assert_eq!(form.field.read(cx).value().as_str(), "approve");
        assert_eq!(
            form.fields.said.as_deref(),
            Some("Not added: no such depot. The group approvers-two was made and stays.")
        );
        assert_eq!(v.model.as_ref().unwrap().notice.text, "");
    });
    assert!(!drawn(cx, "build group name"), "the group is made");

    standin::answers(&program, "route-add", 0, &json!({"id": "r2"}));
    standin::answers(&program, "flow-set", 0, &json!({}));
    wait(cx, "the group read", |cx| {
        view.read_with(cx, |v, _| {
            let groups = v.model.as_ref().unwrap().groups().unwrap_or_default();
            !v.line_held() && groups.iter().any(|group| group.name == "approvers-two")
        })
    });
    click_on(cx, "build naming add");
    wait(cx, "added", |cx| {
        view.read_with(cx, |v, _| v.build_plus.is_none())
    });
    let calls = standin::calls(&program);
    let made = |what: &str| calls.iter().filter(|call| call.starts_with(what)).count();
    assert_eq!(made("[group] [add]"), 1, "{calls:?}");
    assert_eq!(made("[flow] [set]"), 1, "{calls:?}");
}

/// A Type tile's list shut with nobody picked leaves the stage of the type it
/// was, and Esc lets go of a worker chosen and not saved, as Cancel does.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_type_tile_pressed_by_mistake_is_left_with_esc(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    let kind = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.build_worker.as_ref().unwrap().fields.kind)
    };
    click_on(cx, "build type exec off");
    wait(cx, "the command groups", |cx| drawn(cx, "worker assembly"));
    assert_eq!(kind(&view, cx), Some("exec"));
    cx.simulate_keystrokes("escape");
    wait(cx, "the list shut", |cx| !drawn(cx, "worker assembly"));
    assert_eq!(kind(&view, cx), None);
    assert!(!drawn(cx, "build worker save"));

    click_on(cx, "build type exec off");
    wait(cx, "the command groups", |cx| drawn(cx, "worker assembly"));
    click_on(cx, "worker assembly");
    wait(cx, "Save", |cx| drawn(cx, "build worker save"));
    cx.simulate_keystrokes("escape");
    wait(cx, "as it was", |cx| !drawn(cx, "build worker save"));
    assert_eq!(kind(&view, cx), None);
    assert!(drawn(cx, "build panel name"), "the panel stays");
    assert!(standin::calls(&program).is_empty());
}

/// The settings of the group that works a stage are changed in its panel, in
/// one write of the keys that changed, and Undo writes the old ones back. A
/// refusal leaves what was picked and says why, and so does a group that
/// somebody else changed since.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_group_s_model_and_limit_are_set_in_the_panel(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    yard.answer(
        "Providers",
        &json!({"result": {"kinds": [
            {"kind": "claude", "label": "Claude Code", "in_use": true, "models": ["opus", "sonnet"]},
            {"kind": "codex", "label": "Codex", "in_use": true, "models": ["gpt-5.5"]},
        ]}})
        .to_string(),
    );
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    wait(cx, "the settings", |cx| {
        drawn(cx, "build runs harness") && drawn(cx, "build runs limit 1")
    });
    assert!(!drawn(cx, "build works meta") && !drawn(cx, "build runs save"));

    // One form at a time: the worker is held while a setting is changed, and
    // Esc lets go of it.
    click_on(cx, "build runs limit more");
    wait(cx, "Save", |cx| drawn(cx, "build runs save"));
    assert!(drawn(cx, "build runs reaches"));
    click_on(cx, "build rename");
    assert!(!drawn(cx, "build rename field") && drawn(cx, "build runs limit 2"));
    assert!(drawn(cx, "build runs review 1 at once · opus"));
    assert!(drawn(
        cx,
        "build works held Save or cancel the settings first."
    ));
    click_on(cx, "build type exec off");
    assert!(!drawn(cx, "worker assembly"));
    cx.simulate_keystrokes("escape");
    wait(cx, "as it was", |cx| !drawn(cx, "build runs save"));
    assert!(drawn(cx, "build runs limit 1") && drawn(cx, "build panel name"));

    // Another harness has its own models, and the group's own is back with it.
    click_on(cx, "build runs harness");
    wait(cx, "the harnesses", |cx| {
        drawn(cx, "build runs harness pick codex")
    });
    click_on(cx, "build runs harness pick codex");
    click_on(cx, "build runs model");
    wait(cx, "its models", |cx| {
        drawn(cx, "build runs model pick gpt-5.5")
    });
    assert!(!drawn(cx, "build runs model pick opus"));
    click_on(cx, "build runs model pick gpt-5.5");
    click_on(cx, "build runs harness");
    wait(cx, "the harnesses", |cx| {
        drawn(cx, "build runs harness pick claude")
    });
    click_on(cx, "build runs harness pick claude");
    wait(cx, "nothing changed", |cx| !drawn(cx, "build runs save"));

    click_on(cx, "build runs model");
    wait(cx, "the models", |cx| {
        drawn(cx, "build runs model pick sonnet")
    });
    click_on(cx, "build runs model pick sonnet");
    click_on(cx, "build runs limit more");
    let said = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let edit = v.build_worker.as_ref()?;
            edit.fields.said.clone().filter(|_| !v.line_held())
        })
    };
    standin::answers(
        &program,
        "group-set",
        1,
        &json!({"error": "the store is locked"}),
    );
    click_on(cx, "build runs save");
    wait(cx, "the refusal", |cx| said(&view, cx).is_some());
    assert_eq!(said(&view, cx).unwrap(), "Not saved: the store is locked.");
    assert!(drawn(cx, "build form refused") && drawn(cx, "build runs limit 2"));
    assert_eq!(notice(&view, cx), "");
    let save = "[group] [set] [--limit] [2] [--json] [--actor=jo] [--] [reviewers] [model=sonnet]";
    assert_eq!(standin::calls(&program), [save]);

    // Somebody else's change is not written over, and is what the panel has
    // then, under what is picked here.
    let runs = |model: &str, limit: i64| {
        json!({"result": [{"name": "reviewers", "runner": "herdr", "limit": limit,
            "config": {"kind": "claude", "model": model}}]})
        .to_string()
    };
    standin::answers(&program, "group-set", 0, &json!({}));
    yard.answer("Groups", &runs("haiku", 1));
    click_on(cx, "build runs save");
    wait(cx, "the change", |cx| {
        said(&view, cx).is_some_and(|said| said.contains("changed since"))
    });
    assert_eq!(standin::calls(&program).len(), 1);
    yard.answer("Groups", &runs("opus", 1));
    view.update(cx, |v, cx| v.change(cx, Model::reread_groups));
    let reads = |view: &Entity<Footplate>, cx: &mut VisualTestContext, model: &str| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().groups().unwrap()[0].config.model == model
        })
    };
    wait_reread(cx, "the group as it was", |cx| reads(&view, cx, "opus"));

    let line = |model: &str| {
        let mut line = panel_line(&numbered("the check", 12));
        line["result"]["flows"][0]["stages"][1]["route"]["chain"][0]["model"] = json!(model);
        line.to_string()
    };
    yard.answer_for("Line", "depot", "yardr", &line("sonnet"));
    click_on(cx, "build runs save");
    wait(cx, "saved", |cx| drawn(cx, "toast undo runs"));
    assert_eq!(
        notice(&view, cx),
        "reviewers saved: model sonnet, 2 at once"
    );
    assert_eq!(standin::calls(&program)[1..], [save]);
    yard.answer("Groups", &runs("sonnet", 2));
    view.update(cx, |v, cx| v.change(cx, Model::reread_groups));
    wait_reread(cx, "the group as saved", |cx| reads(&view, cx, "sonnet"));
    assert!(drawn(cx, "build runs limit 2") && !drawn(cx, "build runs save"));
    assert!(drawn(cx, "build runs review 2 at once · sonnet"));
    assert_eq!(undo_named(&view, cx), Some("Group Change"));

    yard.answer_for("Line", "depot", "yardr", &line("opus"));
    click_on(cx, "toast undo runs");
    wait(cx, "undone", |cx| {
        notice(&view, cx) == "reviewers is as it was"
    });
    assert_eq!(
        standin::calls(&program)[2..],
        ["[group] [set] [--limit] [1] [--json] [--actor=jo] [--] [reviewers] [model=opus]"]
    );
}

/// Has the window read the yard's state again, as it does where the yard went
/// away and is back.
#[cfg(unix)]
fn found_again(yard: &Yard, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    let state = session::load(&yard.client(), "jo").unwrap();
    view.update(cx, |v, cx| v.told(Update::Up(Box::new(state)), cx));
}

/// Picks the command group for review under its Type tile, not saved yet.
#[cfg(unix)]
fn assembly_chosen(cx: &mut VisualTestContext) {
    click_on(cx, "build type exec off");
    wait(cx, "the command groups", |cx| drawn(cx, "worker assembly"));
    click_on(cx, "worker assembly");
    wait(cx, "Save", |cx| drawn(cx, "build worker save"));
}

/// A yard that goes away and is back leaves Build as it was: the line and the
/// picked stage's panel in view while the line is read again, a worker chosen
/// and not saved, and what is typed to the yardmaster beside it.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn build_stands_as_a_yard_is_found_again(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    click_on(cx, "build chat");
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.line.focus_handle(cx), cx)
    });
    cx.simulate_input("Shall review run a command?");
    assembly_chosen(cx);
    let asked = yard.asked("Line").len();
    found_again(&yard, &view, cx);
    // Before the yard has answered: it is written from by nothing.
    assert!(view.read_with(cx, |v, _| v.line_held()));
    for part in [
        "build stage review",
        "build panel name",
        "build worker save",
    ] {
        assert!(drawn_untick(cx, part), "{part}");
    }
    assert!(!drawn_untick(cx, "build reading"));
    wait(cx, "the line read again", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    assert_eq!(yard.asked("Line").len(), asked + 1);
    assert!(drawn(cx, "build worker save"));
    view.read_with(cx, |v, cx| {
        assert_eq!(v.line.read(cx).value(), "Shall review run a command?");
        let fields = &v.build_worker.as_ref().unwrap().fields;
        assert_eq!(
            (fields.worker.as_str(), fields.kind),
            ("assembly", Some("exec"))
        );
    });
}

/// So does the drawer of a stage's context: what it reads of the line stays in
/// view, and the line is read again under it. A flow stays on its Board.
#[cfg(unix)]
#[gpui::test]
fn a_drawer_and_a_board_stand_as_a_yard_is_found_again(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    click_on(cx, "exit line edit");
    wait(cx, "the flow's views", |cx| drawn(cx, "flow board"));
    click_on(cx, "flow board");
    found_again(&yard, &view, cx);
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.model.as_ref().unwrap().flow_view(),
            model::FlowView::Board
        )
    });
    cx.run_until_parked();

    view.update(cx, |v, cx| {
        let (depot, flow) = ("yardr".into(), "default".into());
        v.open_context(depot, flow, String::new(), "review".into(), cx)
    });
    wait(cx, "the stage's file", |cx| drawn(cx, "context stage file"));
    let asked = yard.asked("Line").len();
    found_again(&yard, &view, cx);
    assert!(drawn_untick(cx, "context stage file") && !drawn_untick(cx, "context empty"));
    wait(cx, "the line read again", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    assert_eq!(yard.asked("Line").len(), asked + 1);
    assert!(drawn(cx, "context stage file"));
}

/// While a form is with the yard nothing in it is picked anew, so that a
/// refusal finds what it is of: not a type or a worker, and not a ready-made
/// stage.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_form_with_the_yard_is_not_changed_under_its_answer(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    yard.answer(
        "ReadyStages",
        &json!({"result": [{"line": "starter", "flow": "default", "stage": "polish",
                            "text": "Polish it."}]})
        .to_string(),
    );
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    assembly_chosen(cx);
    let chosen = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let fields = &v.build_worker.as_ref().unwrap().fields;
            (fields.worker.clone(), fields.kind)
        })
    };
    let worker_sending = |on: bool| {
        move |v: &mut Footplate, cx: &mut Context<Footplate>| {
            v.build_worker.as_mut().unwrap().fields.sending = on;
            v.line_filing = on;
            cx.notify();
        }
    };
    view.update(cx, worker_sending(true));
    click_on(cx, "build type manual off");
    assert_eq!(chosen(&view, cx), ("assembly".to_string(), Some("exec")));
    view.update(cx, worker_sending(false));
    click_on(cx, "build type manual off");
    assert_eq!(chosen(&view, cx), (String::new(), Some("manual")));
    cx.simulate_keystrokes("escape");

    click_on(cx, "build plus 1");
    wait(cx, "the ready-made ones", |cx| {
        drawn(cx, "build ready starter default polish")
    });
    let named = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let form = v.build_plus.as_ref().unwrap();
            form.field.read(cx).value().to_string()
        })
    };
    cx.simulate_input("approve");
    let sending = |on: bool| {
        move |v: &mut Footplate, cx: &mut Context<Footplate>| {
            v.build_plus.as_mut().unwrap().fields.sending = on;
            cx.notify();
        }
    };
    view.update(cx, sending(true));
    click_on(cx, "build ready starter default polish");
    assert_eq!(named(&view, cx), "approve");
    view.update(cx, sending(false));
    click_on(cx, "build ready starter default polish");
    assert_eq!(named(&view, cx), "polish");
}

/// A change of worker the yard refused halfway, and whose first half could
/// not be put back, is said in the toast: the line then has another worker,
/// and the form it was chosen in is gone with the one it stood on.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_worker_change_left_half_done_is_said_where_it_stays(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    let route = |id: &str, label: &str| {
        json!({"id": id, "stage": "review", "depot": "yardr", "group": "reviewers",
               "label": label})
    };
    let routes = json!({"result": [route("r0", "urgent"), route("r1", "")]});
    yard.answer("Routes", &routes.to_string());
    view.update(cx, |v, cx| v.change(cx, Model::reread_groups));
    wait_reread(cx, "both routes", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().routes().unwrap().len() == 2
        })
    });
    assembly_chosen(cx);
    let locked = json!({"error": "the store is locked"});
    for (call, status, answer) in [(1, 0, &json!({})), (2, 1, &locked), (3, 1, &locked)] {
        standin::answers(&program, &format!("route-set.{call}"), status, answer);
    }
    let mut line = panel_line(&numbered("the check", 12));
    line["result"]["flows"][0]["stages"][1]["route"]["chain"][0]["name"] = json!("assembly");
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    click_on(cx, "build worker save");
    wait(cx, "the line read again", |cx| {
        view.read_with(cx, |v, _| !v.line_held()) && standin::calls(&program).len() == 3
    });
    assert!(drawn(cx, "notice") && !drawn(cx, "build form refused"));
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.model.as_ref().unwrap().notice.text,
            "Couldn’t change worker: yardr: the store is locked. \
             Couldn’t restore r0 in yardr: the store is locked."
        );
    });
}

/// The words for who works a stage are the Type tiles' where the Served-by
/// picker names a group that runs a command.
#[test]
fn a_command_group_is_called_one_word_in_the_pickers() {
    use crate::window::line::serve_label;
    assert_eq!(serve_label("assembly", "script"), "assembly (command)");
    assert_eq!(serve_label("builders", "agents"), "builders (agents)");
    assert_eq!(serve_label("builders", ""), "builders");
}

/// `line` with a stage `security` after `after` in its default flow, as
/// someone else's change leaves it.
#[cfg(unix)]
fn with_security(line: &Value, after: &str) -> Value {
    let mut line = line.clone();
    let stages = line["result"]["flows"][0]["stages"].as_array_mut().unwrap();
    let at = stages.iter().position(|s| s["stage"] == *after).unwrap();
    let mut security = stages[at].clone();
    security["stage"] = json!("security");
    stages[at]["next"] = json!(["security"]);
    stages.insert(at + 1, security);
    line
}

/// The stages of the flow the stand-in yardr was last given.
#[cfg(unix)]
fn stages_written(dir: &tempfile::TempDir) -> Value {
    let flow = std::fs::read_to_string(dir.path().join("flow")).unwrap();
    serde_json::from_str::<Value>(&flow).unwrap()["stages"].take()
}

/// What the notice says now.
#[cfg(unix)]
fn told(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
}

/// The yard's word, in its stream, that the default flow changed.
#[cfg(unix)]
fn flow_event(seq: u64, kind: &str) -> String {
    json!({"seq": seq, "kind": kind, "actor": "yardmaster",
           "at": "2026-12-22T09:31:00Z", "data": {"flow": "default"}})
    .to_string()
}

/// Tells the window that the default flow changed, and leaves the read of the
/// line it asks for on its way.
#[cfg(unix)]
fn flow_moved(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    let event = serde_json::from_str(&flow_event(21, "flow_set")).unwrap();
    view.update(cx, |v, cx| {
        let asked = v.model.as_mut().unwrap().event(&event);
        let line = |effect: &&Effect| matches!(effect, Effect::Line { .. });
        assert_eq!(asked.iter().filter(line).count(), 1);
        assert!(v.line_held(), "nothing is written from the old line");
        cx.notify();
    });
    cx.run_until_parked();
}

/// Has the stand-in at `program` take a flow, a stage's file and its routes.
#[cfg(unix)]
fn takes_renames(program: &std::path::Path) {
    use crate::setup::standin;
    for (command, answer) in [
        ("flow-set", json!({})),
        ("flow-set-stage", json!({})),
        ("route-add", json!({"id": "r2"})),
        ("route-rm", json!({})),
    ] {
        standin::answers(program, command, 0, &answer);
    }
}

/// A flow changed from elsewhere while Build stands open is read again as the
/// yard tells of it: what is typed in an open form stays, the next write
/// keeps what the other one changed, and an undo of this window's own from
/// before it is not made.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_flow_changed_elsewhere_is_read_before_build_writes_it(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    standin::answers(&program, "flow-set", 0, &json!({}));
    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("sign-off");

    let line = panel_line(&numbered("the check", 12));
    let secured = with_security(&line, "approved");
    yard.answer_for("Line", "depot", "yardr", &secured.to_string());
    yard.emit(&flow_event(21, "flow_set"));
    wait(cx, "the other's stage", |cx| {
        drawn(cx, "build stage security")
    });
    view.read_with(cx, |v, cx| {
        let form = v.build_plus.as_ref().unwrap();
        assert_eq!(form.field.read(cx).value().as_str(), "sign-off");
        assert!(!v.line_held());
    });
    assert!(drawn(cx, "build naming field"));
    click_on(cx, "build naming cancel");

    click_on(cx, "build stage review");
    click_on(cx, "build delete review");
    click_on(cx, "build confirm delete");
    wait(cx, "deleted", |cx| told(&view, cx) == "review deleted");
    assert_eq!(
        stages_written(&dir),
        json!(["new", "approved", "security", "merged"])
    );

    // Another change after it: the undo offered would take it back.
    let deleted = with_security(&without_review(&line), "new");
    yard.answer_for("Line", "depot", "yardr", &deleted.to_string());
    yard.emit(&flow_event(22, "flow_set"));
    wait(cx, "the line again", |cx| !drawn(cx, "build stage review"));
    click_on(cx, "toast undo deletion");
    wait(cx, "the refusal", |cx| {
        told(&view, cx) == "default changed since."
    });
    assert_eq!(standin::calls(&program).len(), 1);
}

/// A question before a delete waits while the line is read again, and goes
/// with its stage where that is gone, as the field of a stage's name does:
/// neither keeps the keys unseen.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn what_is_asked_of_a_stage_goes_with_it(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    let line = panel_line(&numbered("the check", 12));
    let gone = without_review(&line);
    let reread = |line: &Value, view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        yard.answer_for("Line", "depot", "yardr", &line.to_string());
        view.update(cx, |v, cx| v.build_read_again("yardr", cx));
        wait(cx, "the line", |cx| {
            view.read_with(cx, |v, _| !v.line_held())
        });
        cx.run_until_parked();
    };
    click_on(cx, "build delete review");
    wait(cx, "the question", |cx| drawn(cx, "build confirm delete"));
    flow_moved(&view, cx);
    click_on(cx, "build confirm delete");
    assert!(drawn(cx, "build confirm delete"), "the question stands");
    reread(&line, &view, cx);
    assert!(drawn(cx, "build confirm delete"), "and is asked still");
    assert!(standin::calls(&program).is_empty());
    reread(&gone, &view, cx);
    assert!(!drawn(cx, "build stage review") && !drawn(cx, "build confirm delete"));
    view.read_with(cx, |v, _| assert!(v.build_delete.is_none()));

    reread(&line, &view, cx);
    click_on(cx, "build rename");
    wait(cx, "the field", |cx| drawn(cx, "build rename field"));
    cx.simulate_input("check");
    reread(&line, &view, cx);
    view.read_with(cx, |v, cx| {
        let open = v.build_rename.as_ref().expect("the field stands");
        assert_eq!(open.field.read(cx).value().as_str(), "check");
    });
    reread(&gone, &view, cx);
    view.update_in(cx, |v, window, _| {
        assert!(v.build_rename.is_none());
        assert!(v.focus.is_focused(window), "the window has the keys");
    });
}

/// A flow that changed with no word of it yet is read right before each write
/// of Build's, and is not written over: a delete, a new name, a new stage and
/// an undo each say so, and what was typed stays.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn build_writes_over_no_change_it_was_not_told_of(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    takes_renames(&program);
    yard.answer("Groups", &groups_with(&["approvers"]));
    view.update(cx, |v, cx| v.change(cx, Model::reread_groups));
    let line = panel_line(&numbered("the check", 12));
    let secured = with_security(&line, "approved").to_string();
    let read_first = |cx: &mut VisualTestContext| {
        yard.answer_for("Line", "depot", "yardr", &line.to_string());
        view.update(cx, |v, cx| v.build_read_again("yardr", cx));
        wait(cx, "the line as it was", |cx| {
            !drawn(cx, "build stage security") && view.read_with(cx, |v, _| !v.line_held())
        });
        yard.answer_for("Line", "depot", "yardr", &secured);
    };

    read_first(cx);
    click_on(cx, "build delete review");
    click_on(cx, "build confirm delete");
    wait(cx, "the delete's refusal", |cx| {
        told(&view, cx) == "Not deleted: default changed since."
    });
    wait(cx, "the other's stage", |cx| {
        drawn(cx, "build stage security")
    });

    read_first(cx);
    click_on(cx, "build rename");
    cx.simulate_input("check");
    cx.simulate_keystrokes("enter");
    wait(cx, "the name's refusal", |cx| {
        drawn(cx, "build rename refused")
    });
    view.read_with(cx, |v, cx| {
        let open = v.build_rename.as_ref().unwrap();
        assert_eq!(
            open.said.as_deref(),
            Some("Not renamed: default changed since.")
        );
        assert_eq!(open.field.read(cx).value().as_str(), "check");
    });
    wait(cx, "the other's stage", |cx| {
        drawn(cx, "build stage security")
    });
    click_on(cx, "build rename cancel");

    read_first(cx);
    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("sign-off");
    view.update(cx, |v, cx| {
        v.build_plus.as_mut().unwrap().fields.worker = "approvers".into();
        cx.notify();
    });
    click_on(cx, "build naming add");
    wait(cx, "the form's refusal", |cx| {
        drawn(cx, "build form refused")
    });
    view.read_with(cx, |v, cx| {
        let form = v.build_plus.as_ref().unwrap();
        assert_eq!(
            form.fields.said.as_deref(),
            Some("Not added: default changed since.")
        );
        assert_eq!(form.field.read(cx).value().as_str(), "sign-off");
    });
    assert_eq!(standin::calls(&program), Vec::<String>::new());
    click_on(cx, "build naming cancel");

    // The write went, and the change came after it, before its undo.
    read_first(cx);
    let deleted = without_review(&line);
    yard.answer_for("Line", "depot", "yardr", &deleted.to_string());
    click_on(cx, "build stage review");
    click_on(cx, "build delete review");
    click_on(cx, "build confirm delete");
    wait(cx, "the line without it", |cx| {
        told(&view, cx) == "review deleted"
            && !drawn(cx, "build stage review")
            && view.read_with(cx, |v, _| !v.line_held())
    });
    let changed = with_security(&deleted, "approved").to_string();
    yard.answer_for("Line", "depot", "yardr", &changed);
    click_on(cx, "toast undo deletion");
    wait(cx, "the undo's refusal", |cx| {
        told(&view, cx) == "Not restored: default changed since."
    });
    assert_eq!(standin::calls(&program).len(), 1);
}

/// A rename moves the stage's file and its routes as the yard has them then,
/// and nothing where a route changed with no word of it yet; its Undo takes
/// back no route another set or removed since.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_rename_takes_no_file_or_route_back(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    takes_renames(&program);
    let route = |id: &str, stage: &str, group: &str| {
        json!({"result": [{"id": id, "stage": stage, "depot": "yardr", "group": group}]})
            .to_string()
    };
    click_on(cx, "build rename");
    cx.simulate_input("check");
    yard.answer("Routes", &route("r1", "review", "assembly"));
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| drawn(cx, "build rename refused"));
    view.read_with(cx, |v, _| {
        let open = v.build_rename.as_ref().unwrap();
        assert_eq!(
            open.said.as_deref(),
            Some("Not renamed: The routes changed. Check them again.")
        );
    });
    assert!(standin::calls(&program).is_empty());
    wait(cx, "the routes", |cx| {
        view.read_with(cx, |v, _| {
            let routes = v.model.as_ref().unwrap().routes().unwrap_or_default();
            !v.line_held() && routes.iter().any(|route| route.group == "assembly")
        })
    });

    // The file was written meanwhile, which changes no word of the flow.
    let newer = panel_line("Check it twice.\n").to_string();
    yard.answer_once_status("Line", 200, &newer);
    yard.answer_for("Line", "depot", "yardr", &review_named("check").to_string());
    cx.simulate_keystrokes("enter");
    wait(cx, "renamed", |cx| {
        told(&view, cx) == "review renamed to check"
            && drawn(cx, "build stage check")
            && view.read_with(cx, |v, _| !v.line_held())
    });
    assert_eq!(
        std::fs::read_to_string(dir.path().join("stage")).unwrap(),
        "Check it twice.\n"
    );
    let calls = standin::calls(&program).len();
    let undo = view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.act.clone());
    let undo = undo.expect("the toast's Undo");
    let gone = json!({"result": []}).to_string();
    for routes in [route("r2", "check", "reviewers"), gone] {
        yard.answer("Routes", &routes);
        view.update_in(cx, |v, window, cx| {
            v.notice(String::new(), cx);
            v.perform_notice_act(undo.clone(), window, cx)
        });
        wait(cx, "the undo's refusal", |cx| {
            told(&view, cx).ends_with("The route in yardr changed.")
                && view.read_with(cx, |v, _| !v.line_held())
        });
        assert_eq!(standin::calls(&program).len(), calls, "{routes}");
    }
}

/// Another worker chosen for a stage and not saved stays chosen where someone
/// else changed who works it, and is a choice no more where it is the same.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_worker_chosen_stays_as_the_line_is_read_again(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    assembly_chosen(cx);
    for (by, chosen) in [("others", "assembly"), ("assembly", "")] {
        let mut line = panel_line(&numbered("the check", 12));
        line["result"]["flows"][0]["stages"][1]["route"]["chain"][0]["name"] = json!(by);
        yard.answer_for("Line", "depot", "yardr", &line.to_string());
        view.update(cx, |v, cx| v.build_read_again("yardr", cx));
        wait(cx, "the line", |cx| {
            view.read_with(cx, |v, _| !v.line_held())
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            let edit = v.build_worker.as_ref().unwrap();
            assert_eq!(edit.fields.worker, chosen, "worked by {by}");
        });
        assert_eq!(drawn(cx, "build worker save"), !chosen.is_empty(), "{by}");
    }
}

/// Esc is of what is in view in Build: a stage half named, or half renamed,
/// waits while another flow is shown, and under the usage panel, which the
/// first Esc shuts.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn esc_keeps_a_build_form_that_is_not_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = crate::setup::standin::make(dir.path());
    let window = json!([{"name": "Weekly", "used_percent": 40, "target_percent": 60}]);
    let source = json!([{"provider": "claude", "windows": window}]);
    let status = status_answer(source, status_kinds(), json!([]), json!([]));
    yard.answer("ProviderStatus", &status);
    let (view, cx) = on_review(&yard, &program, cx);
    let shown = |flow: &str, cx: &mut VisualTestContext| {
        let flow = Selected::Flow("yardr".into(), flow.into(), String::new());
        view.update_in(cx, |v, window, cx| v.select(flow, window, cx));
        wait(cx, "the line", |cx| drawn(cx, "build stage new"));
        cx.run_until_parked();
    };
    let added = |v: &Footplate, cx: &App| {
        (v.build_plus.as_ref()).map(|form| form.field.read(cx).value().to_string())
    };
    let renamed = |v: &Footplate, cx: &App| {
        (v.build_rename.as_ref()).map(|form| form.field.read(cx).value().to_string())
    };
    // The "+" and a stage's name each, over another flow and under the panel.
    type Typed<'a> = &'a dyn Fn(&Footplate, &App) -> Option<String>;
    let forms: [(&str, &str, Typed); 2] = [
        ("build plus 1", "build naming field", &added),
        ("build rename", "build rename field", &renamed),
    ];
    for (press, field, typed) in forms {
        if !drawn(cx, press) {
            click_on(cx, "build stage review");
        }
        click_on(cx, press);
        wait(cx, "the field", |cx| drawn(cx, field));
        cx.simulate_input("check");
        let stands = |cx: &mut VisualTestContext| {
            let typed = view.read_with(cx, |v, cx| typed(v, cx));
            assert_eq!(typed.as_deref(), Some("check"), "{press}");
        };
        shown("repo", cx);
        assert!(!drawn(cx, field), "{press}");
        assert_eq!(view.read_with(cx, |v, _| v.layer_over()), None, "{press}");
        // Esc leaves Edit Line there, and nothing that waits in it.
        cx.simulate_keystrokes("escape");
        wait(cx, "the list", |cx| drawn(cx, "edit line"));
        stands(cx);
        click_on(cx, "edit line");
        shown("default", cx);
        wait(cx, "the field again", |cx| drawn(cx, field));
        stands(cx);

        view.update(cx, |v, cx| {
            v.usage_open = true;
            cx.notify();
        });
        wait(cx, "the usage panel", |cx| {
            view.read_with(cx, |v, _| v.usage_shown())
        });
        cx.simulate_keystrokes("escape");
        assert!(!view.read_with(cx, |v, _| v.usage_open), "{press}");
        stands(cx);
        cx.simulate_keystrokes("escape");
        assert_eq!(view.read_with(cx, |v, cx| typed(v, cx)), None, "{press}");
    }
}

/// A new group half written in Who works it waits as the "+" does: through a
/// look at Decide and at another flow, where Esc is not its own. It goes with
/// another stage picked, and waits while Edit Line is left for the list.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_worker_half_written_waits_while_build_is_out_of_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = crate::setup::standin::make(dir.path());
    let (view, cx) = on_review(&yard, &program, cx);
    let to = |flow: &str, cx: &mut VisualTestContext| {
        let flow = Selected::Flow("yardr".into(), flow.into(), String::new());
        view.update_in(cx, |v, window, cx| v.select(flow, window, cx));
        cx.run_until_parked();
    };
    let half_written = |cx: &mut VisualTestContext| {
        click_on(cx, "build type exec off");
        wait(cx, "the list", |cx| drawn(cx, "worker new"));
        click_on(cx, "worker new");
        wait(cx, "the fields", |cx| drawn(cx, "build group name"));
        cx.simulate_input("checkers");
    };
    let written = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let group = &v.build_worker.as_ref()?.fields.group;
            Some(group.read(cx).value().to_string()).filter(|name| !name.is_empty())
        })
    };
    half_written(cx);
    to_decisions(&view, cx);
    cx.simulate_keystrokes("escape");
    to_timetable(&view, cx);
    wait(cx, "the fields again", |cx| drawn(cx, "build group name"));
    assert_eq!(written(cx).as_deref(), Some("checkers"));
    to("repo", cx);
    cx.simulate_keystrokes("escape");
    wait(cx, "the list", |cx| drawn(cx, "edit line"));
    click_on(cx, "edit line");
    to("default", cx);
    wait(cx, "the fields again", |cx| drawn(cx, "build group name"));
    assert_eq!(written(cx).as_deref(), Some("checkers"));

    // A list left open there has no key of Decide's.
    click_on(cx, "build worker");
    wait(cx, "the list", |cx| drawn(cx, "worker new"));
    to_decisions(&view, cx);
    assert!(!cx.update(|window, cx| view.read(cx).build_field_focused(window, cx)));
    to_timetable(&view, cx);
    wait(cx, "the panel", |cx| drawn(cx, "build worker"));

    // The first press beside the list shuts it.
    click_on(cx, "build stage merged");
    click_on(cx, "build stage merged");
    wait(cx, "the other stage", |cx| written(cx).is_none());
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build worker"));
    half_written(cx);
    view.update(cx, |v, cx| v.set_flow_view(FlowView::List, cx));
    cx.run_until_parked();
    assert!(!drawn(cx, "build group name"));
    view.update(cx, |v, cx| v.set_flow_view(FlowView::Build, cx));
    wait(cx, "the fields again", |cx| drawn(cx, "build group name"));
    assert_eq!(written(cx).as_deref(), Some("checkers"));
}
