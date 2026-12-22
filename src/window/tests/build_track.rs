//! Window tests of Build: the track, a stage's panel, the editors and what is
//! sent.

use super::*;

use crate::window::build::{
    BuildPick, CARDS_WORDS, CMD_GENERAL, CMD_SAYS, REVIEW, SEND, undo_holds,
};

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
}

/// A sentence that says when something is filed names the buttons that file
/// it, and those are drawn: Review… in the head once a change waits, and Send
/// to Yardmaster in the view it opens. The sentences are body text.
#[gpui::test]
fn what_build_says_of_filing_names_the_buttons_that_file(cx: &mut TestAppContext) {
    for said in [CMD_SAYS, CMD_GENERAL] {
        assert!(said.contains(REVIEW) && said.contains(SEND), "{said}");
    }
    assert!(CARDS_WORDS.contains(SEND));

    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer_for("Line", "depot", "yardr", &panel_line("Check.").to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1280., 860., cx);
    assert!(!drawn(cx, "build changes") && !drawn(cx, "build save"));
    view.update(cx, |v, cx| {
        v.build_pick = Some(BuildPick {
            depot: "yardr".into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: "merged".into(),
        });
        cx.notify();
    });
    cx.run_until_parked();
    click_on(cx, "build cmd edit");
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    reads_as_body(cx, "build cmd editor general");
    click_on(cx, "build cmd editor");
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("scripts/land");
    reads_as_body(cx, "build cmd editor words");
    click_on(cx, "build cmd editor propose");
    wait(cx, "the change", |cx| drawn(cx, "build save"));
    click_on(cx, "build save");
    wait(cx, "the cards", |cx| drawn(cx, "build cards mail"));
    for words in [
        "build cards words",
        "build card weight 0",
        "build card does 0 0",
    ] {
        reads_as_body(cx, words);
    }
    assert_eq!(yard.asked("Mail"), Vec::<Value>::new());
}

/// The panel folds a long text behind Show All, says how much is hidden and
/// what the notes on a title are under the pointer, and names no key for the
/// way back at the floor, since Esc has no step for it.
#[gpui::test]
fn the_panel_s_quiet_words_are_under_the_pointer(cx: &mut TestAppContext) {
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
    assert_eq!(
        key_tip_given("build read stagefile whole").as_deref(),
        Some("4 more lines")
    );
    click_on(cx, "build read stagefile whole");
    assert!(!drawn(cx, "build read stagefile whole"));

    click_on(cx, "build stage approved");
    wait(cx, "the members", |cx| drawn(cx, "build members note"));
    let members = key_tip_given("build members note").unwrap();
    assert!(members.contains("changed in a terminal"), "{members}");
    click_on(cx, "build stage merged");
    wait(cx, "the command", |cx| drawn(cx, "build cmd note"));
    let command = key_tip_given("build cmd note").unwrap();
    assert!(command.contains("changed where it lives"), "{command}");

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
    click_on(cx, "build plus 1");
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
    // Who works it stands beside the name.
    let name = bounds_of(cx, "build naming field");
    let who = gpui::point(name.right() + px(40.), name.bottom() - px(12.));
    cx.simulate_click(who, gpui::Modifiers::default());
    wait(cx, "the list", |cx| drawn(cx, "worker new"));
    click_on(cx, "worker new");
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
    within(cx, "build cmd editor propose");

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
fn on_review<'a>(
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
fn groups_with(more: &[&str]) -> String {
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
    let worker = bounds_of(cx, "build naming field");
    cx.simulate_click(
        gpui::point(worker.right() + px(60.), worker.bottom() - px(10.)),
        gpui::Modifiers::default(),
    );
    wait(cx, "who can work it", |cx| drawn(cx, "worker new"));
    click_on(cx, "worker new");
    click_on(cx, "build type People off");
    click_on(cx, "build member jo off");
    click_on(cx, "build group name");
    view.update_in(cx, |v, window, cx| {
        let group = v.build_plus.as_ref().unwrap().fields.group.clone();
        window.focus(&group.focus_handle(cx), cx);
    });
    cx.simulate_input("approvers-two");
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
