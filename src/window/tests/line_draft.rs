//! Window tests of the changes of a line that wait for one save, on a yard
//! that takes a flow whole (`PutDepotFlow`): what stands on the track before
//! it, the ways back, the review, the one call with what is written around it,
//! and the ways between the yard's flow and the repository's.
// The stand-in yardr is a shell script.
#![cfg(unix)]

use super::*;
use crate::fake::digest;
use crate::model::LineAsked;
use crate::setup::standin;

/// yardr's line with its own flow alone, as a yard answers that takes one
/// whole: the flow has a digest to be held to.
fn whole_line() -> Value {
    let mut line = panel_line("Check it.\n");
    line["result"]["flows"].as_array_mut().unwrap().truncate(1);
    line["result"]["flows"][0]["digest"] = json!("d-1");
    line["result"]["flows"][0]["governs"] = json!([{"depot": "yardr", "type": ""}]);
    line["result"]["roles"] = json!([{"name": "builder"}]);
    line
}

fn groups() -> String {
    json!({"result": [
        {"name": "reviewers", "runner": "herdr", "limit": 1,
         "config": {"kind": "claude", "model": "opus"}},
        {"name": "assembly", "runner": "exec", "limit": 1,
         "config": {"cmd": "scripts/assemble --squash"}}]})
    .to_string()
}

/// The flows as the board has them, with no bead on its way.
fn board() -> String {
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let own = &mut flows["result"]["depots"][0]["flows"];
    own.as_array_mut().unwrap().truncate(1);
    own[0]["stages"][1]["beads"] = json!([]);
    flows.to_string()
}

fn scripted(yard: &Yard, line: &Value) {
    a_yard_of_jo(yard);
    yard.answer("Flows", &board());
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let route = json!({"id": "r1", "stage": "review", "depot": "yardr", "group": "reviewers"});
    yard.answer("Routes", &json!({"result": [route]}).to_string());
    yard.answer("Groups", &groups());
}

/// Build on yardr's own flow, on the yard's machine, with the calls its yardr
/// was told of.
fn in_build<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    line: &Value,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Footplate>,
    std::path::PathBuf,
    &'a mut VisualTestContext,
) {
    scripted(yard, line);
    let (view, cx) = opened_in_build(yard, "default", 1500., 1000., cx);
    let program = standin::make(dir);
    for (command, answer) in [
        ("route-add", json!({"id": "made"})),
        ("route-rm", json!({})),
        ("group-add", json!({})),
    ] {
        standin::answers(&program, command, 0, &answer);
    }
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    wait(cx, "the groups and routes", |cx| {
        view.read_with(cx, |v, _| {
            let m = v.model.as_ref().unwrap();
            m.groups().is_some() && m.routes().is_some()
        })
    });
    unlock_as(&view, cx, true, true);
    (view, program, cx)
}

fn told(program: &std::path::Path, what: &str) -> Vec<String> {
    let mut calls = standin::calls(program);
    calls.retain(|call| call.starts_with(what));
    calls
}

fn retyped(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(text);
    cx.run_until_parked();
}

/// Renames the stage that is picked.
fn rename(to: &str, cx: &mut VisualTestContext) {
    click_on(cx, "build rename");
    wait(cx, "the name's field", |cx| drawn(cx, "build rename save"));
    retyped(to, cx);
    click_on(cx, "build rename save");
    wait(cx, "the new name", |cx| {
        !drawn(cx, "build rename save") && drawn(cx, &format!("build stage {to}"))
    });
}

/// Puts `approve` between review and approved, worked by the script's group.
fn add_approve(cx: &mut VisualTestContext) {
    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("approve");
    click_on(cx, "build naming worker");
    wait(cx, "its groups", |cx| drawn(cx, "worker assembly"));
    click_on(cx, "worker assembly");
    click_on(cx, "build naming add");
    wait(cx, "the stage", |cx| drawn(cx, "build stage approve"));
}

fn delete(stage: &str, cx: &mut VisualTestContext) {
    click_on(cx, &format!("build stage {stage}"));
    click_on(cx, &format!("build delete {stage}"));
    click_on(cx, "build confirm delete");
    wait(cx, "the stage gone", |cx| {
        !drawn(cx, &format!("build stage {stage}"))
    });
}

fn says(cx: &mut VisualTestContext, words: &str) -> bool {
    drawn(cx, &format!("build draft says {words}"))
}

/// Opens the review and presses its Save.
fn save(cx: &mut VisualTestContext) {
    click_on(cx, "build draft review");
    wait(cx, "the review", |cx| drawn(cx, "build line sheet"));
    click_on(cx, "build line sheet go");
}

fn sheet_says(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| {
        let sheet = v.line_sheet.as_ref().expect("the sheet stands");
        sheet.said().unwrap_or_default().to_string()
    })
}

/// Has the line read again, as an event of the yard's does.
fn reread(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| v.change(cx, |m| m.reread_line("yardr")));
    wait(cx, "the line read again", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
}

/// Every change of a line stands on the track at once with its mark and none
/// is written: Undo and ⌘Z take back the newest, a Discard comes back whole,
/// and Esc leaves the review with all of it kept. One Save sends the flow in
/// one call, between the route of the new stage and those of the renamed one.
#[gpui::test]
fn changes_of_a_line_wait_for_one_save(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    assert!(!drawn(cx, "build draft"));

    add_approve(cx);
    assert!(drawn(cx, "build mark approve New"));
    assert!(says(cx, "1 change, not saved"));

    click_on(cx, "build stage review");
    rename("check", cx);
    assert!(drawn(cx, "build mark check Renamed"));
    assert!(says(cx, "2 changes, not saved"));

    // How many run at once stands as it is typed; what is no number says so.
    click_on(cx, "build stage new");
    wait(cx, "its panel", |cx| drawn(cx, "build max"));
    click_on(cx, "build max");
    cx.simulate_input("x");
    assert!(drawn(cx, "build role held"));
    retyped("2", cx);
    assert!(!drawn(cx, "build role held"));
    assert!(drawn(cx, "build mark new Changed"));
    click_on(cx, "build pace off");
    assert!(says(cx, "4 changes, not saved"));

    delete("approved", cx);
    assert!(says(cx, "5 changes, not saved"));
    view.read_with(cx, |v, cx| assert!(v.holds_unsent(&v.yard, cx)));
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "the stage back", |cx| drawn(cx, "build stage approved"));
    click_on(cx, "build draft undo");
    assert!(says(cx, "3 changes, not saved"));

    click_on(cx, "build draft discard");
    assert!(says(cx, "3 changes discarded"));
    assert!(drawn(cx, "build stage review") && !drawn(cx, "build stage approve"));
    assert!(!drawn(cx, "build draft review"));
    click_on(cx, "build draft undo");
    assert!(says(cx, "3 changes, not saved"));
    assert!(drawn(cx, "build stage check") && drawn(cx, "build stage approve"));

    click_on(cx, "build draft review");
    wait(cx, "the review", |cx| drawn(cx, "build change Stages"));
    assert!(drawn(cx, "build line sheet beside"));
    assert!(!drawn(cx, "build line sheet also"));
    cx.simulate_keystrokes("escape");
    wait(cx, "the track", |cx| !drawn(cx, "build line sheet"));
    assert!(says(cx, "3 changes, not saved"));
    assert!(yard.asked("PutDepotFlow").is_empty());
    assert!(told(&program, "[route]").is_empty());

    save(cx);
    wait(cx, "saved", |cx| {
        notice(&view, cx) == "Saved. In force for yardr now."
    });
    assert!(!drawn(cx, "build line sheet") && !drawn(cx, "build draft"));
    let sent = yard.asked("PutDepotFlow");
    assert_eq!(sent.len(), 1);
    let call = &sent[0];
    assert_eq!(
        (&call["depot"], &call["read"], &call["weighed"]),
        (&json!("yardr"), &json!("d-1"), &json!(true))
    );
    let flow = &call["flow"];
    assert_eq!(
        flow["stages"],
        json!(["new", "check", "approve", "approved", "merged"])
    );
    assert_eq!(flow["transitions"]["check"], json!(["approve"]));
    assert_eq!(flow["roles"], json!({"new": {"max": 2}}));
    // The text goes with its stage to the new name, and no other is sent.
    let files = call["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(
        (&files[0]["stage"], &files[0]["text"]),
        (&json!("check"), &json!("Check it.\n"))
    );
    let adds = told(&program, "[route] [add]");
    assert_eq!(adds.len(), 2, "{adds:?}");
    assert!(adds[0].contains("[--stage] [approve]") && adds[0].contains("[assembly]"));
    assert!(adds[1].contains("[check]") && adds[1].contains("[reviewers]"));
    let gone = told(&program, "[route] [rm]");
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert!(gone[0].contains("[r1]"));
    assert!(told(&program, "[flow] [set]").is_empty());
}

/// A save the yard refuses says so in the review, keeps every change and takes
/// the routes made for it away again; a second press goes.
#[gpui::test]
fn a_refused_save_keeps_the_changes(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    add_approve(cx);
    let refusal = json!({"error": {"code": "error", "message": "not now"}});
    yard.answer_once_status("PutDepotFlow", 200, &refusal.to_string());
    save(cx);
    wait(cx, "the refusal", |cx| drawn(cx, "build line sheet said"));
    assert_eq!(sheet_says(&view, cx), "Not saved: not now");
    assert_eq!(told(&program, "[route] [rm]").len(), 1);
    assert!(says(cx, "1 change, not saved"));
    wait(cx, "the line", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    click_on(cx, "build line sheet go");
    wait(cx, "saved", |_| yard.asked("PutDepotFlow").len() == 2);
    wait(cx, "no change waits", |cx| !drawn(cx, "build draft"));
}

/// A route that cannot be made stops the save before the flow is written.
#[gpui::test]
fn no_flow_is_saved_with_nobody_to_work_its_stage(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    standin::answers(&program, "route-add", 1, &json!({"error": "locked"}));
    add_approve(cx);
    save(cx);
    wait(cx, "the refusal", |cx| drawn(cx, "build line sheet said"));
    assert!(sheet_says(&view, cx).starts_with("Not saved: "));
    assert!(yard.asked("PutDepotFlow").is_empty());
    assert!(says(cx, "1 change, not saved"));
}

/// A save that got no answer is not said to have failed, and the changes stay
/// until the line read next shows that it went.
#[gpui::test]
fn a_save_with_no_answer_is_settled_by_the_line(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    delete("approved", cx);
    yard.answer_nothing("PutDepotFlow");
    save(cx);
    wait(cx, "no answer", |cx| drawn(cx, "build line sheet said"));
    assert!(sheet_says(&view, cx).starts_with("This may have been saved"));
    assert!(says(cx, "1 change, not saved"));

    let mut line = whole_line();
    let stages = &mut line["result"]["flows"][0]["stages"];
    stages.as_array_mut().unwrap().remove(2);
    stages[1]["next"] = json!(["merged"]);
    line["result"]["flows"][0]["digest"] = json!("d-2");
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    reread(&view, cx);
    wait(cx, "the review shut", |cx| !drawn(cx, "build line sheet"));
    assert!(drawn(cx, "build draft dropped") && !drawn(cx, "build draft"));
    click_on(cx, "build draft dropped close");
    assert!(!drawn(cx, "build draft dropped"));
}

/// Where another changes the line meanwhile, what still fits stays on it and
/// what does not is let go and said, and a review that was open is seen again
/// before it is saved over the changed line.
#[gpui::test]
fn a_line_that_changed_is_seen_before_it_is_saved_over(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    click_on(cx, "build stage new");
    wait(cx, "its panel", |cx| drawn(cx, "build pace off"));
    click_on(cx, "build pace off");
    click_on(cx, "build stage approved");
    wait(cx, "its panel", |cx| drawn(cx, "build pace off"));
    click_on(cx, "build pace off");
    assert!(says(cx, "2 changes, not saved"));
    click_on(cx, "build draft review");
    wait(cx, "the review", |cx| drawn(cx, "build line sheet"));

    let mut line = whole_line();
    let stages = &mut line["result"]["flows"][0]["stages"];
    stages.as_array_mut().unwrap().remove(2);
    stages[1]["next"] = json!(["merged"]);
    line["result"]["flows"][0]["digest"] = json!("d-2");
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    reread(&view, cx);
    assert!(says(cx, "1 change, not saved") && drawn(cx, "build draft dropped"));
    click_on(cx, "build line sheet go");
    assert!(sheet_says(&view, cx).starts_with("The line changed"));
    assert!(yard.asked("PutDepotFlow").is_empty());

    // So is one that changed while the system's prompt stood.
    let prompt = declines::unlock_stands(&view, cx);
    click_on(cx, "build line sheet go");
    line["result"]["flows"][0]["digest"] = json!("d-3");
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    view.update(cx, |v, cx| v.change(cx, |m| m.reread_line("yardr")));
    wait(cx, "the line read again", |cx| {
        view.read_with(cx, |v, _| {
            let read = v.model.as_ref().unwrap().flow_as_read("yardr", "");
            read.unwrap().digest == "d-3"
        })
    });
    declines::passes(&prompt, cx);
    assert!(sheet_says(&view, cx).starts_with("The line changed"));
    assert!(yard.asked("PutDepotFlow").is_empty());
    assert!(says(cx, "1 change, not saved"));

    unlock_as(&view, cx, true, true);
    click_on(cx, "build line sheet go");
    wait(cx, "saved", |_| yard.asked("PutDepotFlow").len() == 1);
    assert_eq!(yard.asked("PutDepotFlow")[0]["read"], "d-3");
}

/// A new stage that takes the name a renamed one gave up keeps the route made
/// for it: only the renamed stage's own moves. Until that is saved no other
/// stage is added under the name.
#[gpui::test]
fn a_name_that_was_given_up_keeps_its_new_route(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    add_approve(cx);
    click_on(cx, "build stage review");
    rename("check", cx);

    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("review");
    click_on(cx, "build naming add");
    assert!(!drawn(cx, "build stage review"));
    click_on(cx, "build naming cancel");

    click_on(cx, "build stage approve");
    rename("review", cx);
    let route = |id: &str, group: &str| json!({"id": id, "stage": "review", "depot": "yardr", "group": group});
    let routes = json!({"result": [route("r1", "reviewers"), route("made", "assembly")]});
    yard.answer("Routes", &routes.to_string());
    save(cx);
    wait(cx, "saved", |cx| {
        notice(&view, cx) == "Saved. In force for yardr now."
    });
    let adds = told(&program, "[route] [add]");
    assert_eq!(adds.len(), 2, "{adds:?}");
    assert!(adds[0].contains("[review]") && adds[0].contains("[assembly]"));
    assert!(adds[1].contains("[check]") && adds[1].contains("[reviewers]"));
    let gone = told(&program, "[route] [rm]");
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert!(gone[0].contains("[r1]"));
}

/// Where the system has no unlock the line's name is typed back first.
#[gpui::test]
fn a_save_with_no_unlock_wants_the_line_s_name(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    unlock_as(&view, cx, false, false);
    delete("approved", cx);
    save(cx);
    assert!(sheet_says(&view, cx).contains("was not typed back"));
    assert!(yard.asked("PutDepotFlow").is_empty());
    click_on(cx, "build line sheet typeback");
    cx.simulate_input("default");
    cx.simulate_keystrokes("enter");
    wait(cx, "saved", |_| yard.asked("PutDepotFlow").len() == 1);
}

/// A text kept while other changes of its line wait joins them, for the same
/// save; alone it is saved by itself, with no flow in the call.
#[gpui::test]
fn a_text_joins_the_changes_that_wait(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = in_build(&yard, dir.path(), &whole_line(), cx);
    let edit = |text: &str, cx: &mut VisualTestContext| {
        click_on(cx, "build stage review");
        wait(cx, "its file", |cx| drawn(cx, "build read stagefile edit"));
        click_on(cx, "build read stagefile edit");
        wait(cx, "the editor", |cx| drawn(cx, "build sheet"));
        stage_type(&view, cx, text);
        click_on(cx, "build stagefile review editor save");
    };
    edit("Check it well.\n", cx);
    assert!(!drawn(cx, "build stagefile review editor review joins"));
    click_on(cx, "build stagefile review editor confirm");
    wait(cx, "the save", |_| yard.asked("PutDepotFlow").len() == 1);
    let call = &yard.asked("PutDepotFlow")[0];
    assert!(call["flow"].is_null());
    assert_eq!(
        call["files"],
        json!([{"stage": "review", "text": "Check it well.\n", "read": digest("Check it.\n")}])
    );
    wait(cx, "the line", |cx| {
        view.read_with(cx, |v, _| !v.line_held() && v.stage_edit.is_none())
    });

    click_on(cx, "build stage review");
    delete("approved", cx);
    edit("Check it twice.\n", cx);
    assert!(drawn(cx, "build stagefile review editor review joins"));
    click_on(cx, "build stagefile review editor confirm");
    assert!(says(cx, "2 changes, not saved"));
    assert_eq!(yard.asked("PutDepotFlow").len(), 1);
    save(cx);
    wait(cx, "both", |_| yard.asked("PutDepotFlow").len() == 2);
    let call = &yard.asked("PutDepotFlow")[1];
    assert_eq!(call["flow"]["stages"], json!(["new", "review", "merged"]));
    assert_eq!(call["files"][0]["text"], "Check it twice.\n");
}

/// Build on yardr's own flow, in a window on another machine than the yard.
fn far_build<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    line: &Value,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    scripted(yard, line);
    let file = dir.join("footplate/settings.json");
    Settings {
        yards: vec![listed("far", yard, &file)],
        open: "far".to_string(),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let (view, cx) = opened_at(Env::default(), &file, cx);
    cx.simulate_resize(gpui::size(px(1500.), px(1000.)));
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| {
                m.is_operator()
                    && !m.depots().is_empty()
                    && m.routes().is_some()
                    && m.groups().is_some()
            })
        })
    });
    unlock_as(&view, cx, true, true);
    to_timetable(&view, cx);
    let own = Selected::Flow("yardr".into(), "default".into(), String::new());
    view.update_in(cx, |v, window, cx| v.select(own, window, cx));
    cx.run_until_parked();
    click_on(cx, "edit line");
    wait(cx, "the line", |cx| drawn(cx, "build stage review"));
    (view, cx)
}

/// A yard at an address takes the same save. Who works a stage it takes from
/// no other machine, so that is asked of its yardmaster once the line stands.
#[gpui::test]
fn a_far_yard_takes_the_save_and_its_yardmaster_the_rest(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = far_build(&yard, dir.path(), &whole_line(), cx);
    add_approve(cx);
    click_on(cx, "build stage review");
    rename("check", cx);
    click_on(cx, "build stage approve");
    rename("release", cx);
    save(cx);
    wait(cx, "the request", |cx| !typed(&view, cx).is_empty());
    let asked = LineAsked::StageRoutes {
        line: "default",
        stage: "review",
        to: "check",
    };
    let worker = LineAsked::StageWorked {
        line: "default",
        stage: "release",
        worker: crate::model::WorkerAsked::Group("assembly"),
    };
    assert_eq!(
        typed(&view, cx),
        format!("{}\n\n{}", asked.words(), worker.words())
    );
    assert_eq!(yard.asked("PutDepotFlow").len(), 1);
    assert!(yard.asked("Mail").is_empty());
}

/// A flow of the repository's is changed in the yard, which has it as its own
/// from the first save on; Build goes on over it under its new name.
#[gpui::test]
fn a_repository_s_flow_becomes_the_yard_s_with_its_first_save(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let mut line = whole_line();
    line["result"]["flows"][0]["source"] = json!("repo@abcdef0");
    let (view, _, cx) = in_build(&yard, dir.path(), &line, cx);
    delete("approved", cx);
    save(cx);
    wait(cx, "saved", |_| yard.asked("PutDepotFlow").len() == 1);
    // The yard tells of the flow's name by its own event, in either order.
    let named = board().replace("default", "yardr.default");
    let named = serde_json::from_str::<Value>(&named).unwrap()["result"].clone();
    let named = serde_json::from_value(named).unwrap();
    view.update(cx, |v, cx| v.change(cx, |m| m.flows(named)));
    wait(cx, "the yard's own", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().and_then(Model::selected).is_some_and(
                |row| matches!(row, Selected::Flow(_, name, _) if name == "yardr.default"),
            )
        })
    });
    wait(cx, "the line", |cx| {
        drawn(cx, "build stage merged") && !drawn(cx, "build stage approved")
    });
}

/// Where the yard's flow reads otherwise than its file, Apply lists what
/// differs, the flow's own file first, and each is one commit behind a review;
/// Take has the depot follow its files again. Neither asks for a terminal.
#[gpui::test]
fn a_flow_goes_to_the_repository_and_back(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let mut line = whole_line();
    let flow = &mut line["result"]["flows"][0];
    flow["shadows"] = json!({"file": ".yardr/flows/default.flow", "source": "repo@abcdef0",
        "back": "yardr depot source yardr flow depot"});
    flow["differs_from_repo"] = json!(true);
    flow["stages"][1]["differs_from_repo"] = json!(true);
    let commit = "abcdef01".repeat(5);
    let text = ".yardr/flows/default/review.md";
    yard.repository(
        "yardr",
        &commit,
        &[
            (
                ".yardr/flows/default.flow",
                "new -> approved\napproved -> merged\nmerged terminal\n",
            ),
            (text, "Look at it.\n"),
        ],
    );
    let (view, program, cx) = in_build(&yard, dir.path(), &line, cx);
    wait(cx, "the gap", |cx| drawn(cx, "build gap words"));
    click_on(cx, "build gap apply");
    wait(cx, "the files", |cx| drawn(cx, "build repo file flow file"));
    let listed = view.read_with(cx, |v, _| v.line_sheet.as_ref().unwrap().listed());
    assert_eq!(listed.unwrap().len(), 2, "the flow's own file and one text");
    // The yard refuses a text of a stage that no flow file has.
    click_on(cx, "build repo open review");
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert!(v.stage_edit.is_none()));
    click_on(cx, "build repo open flow file");
    wait(cx, "its review", |cx| {
        view.read_with(cx, |v, _| v.stage_edit.is_some())
    });
    assert_eq!(stage_step(&view, cx), Some(stagefile::StageStep::Review));
    let proposed = stage_typed(&view, cx).unwrap();
    assert!(proposed.contains("new -> review"), "{proposed}");
    click_on(cx, "build flowfile editor confirm");
    wait(cx, "the commit", |_| {
        (yard.asked("DepotFile").iter()).any(|call| call["text"].is_string())
    });
    // The sheet is back over what is left.
    wait(cx, "one file left", |cx| {
        view.read_with(cx, |v, _| {
            let sheet = v.line_sheet.as_ref();
            sheet
                .and_then(|sheet| sheet.listed())
                .is_some_and(|files| files.len() == 1)
        })
    });
    click_on(cx, "build line sheet cancel");
    assert!(yard.asked("PutDepotFlow").is_empty());

    // With a change that waits the ways between the two wait too.
    delete("approved", cx);
    click_on(cx, "build gap back");
    assert!(!drawn(cx, "build line sheet"));
    click_on(cx, "build draft undo");
    click_on(cx, "build gap back");
    wait(cx, "what it changes", |cx| {
        drawn(cx, "build change Instructions of review, yardr")
    });
    // A failed refresh must not leave Take enabled on the old preview.
    let why = json!({"error": {"code": "error", "message": "repository offline"}});
    yard.answer_once_status("DepotFile", 200, &why.to_string());
    reread(&view, cx);
    wait(cx, "the failed refresh", |cx| {
        sheet_says(&view, cx).contains("repository offline")
    });
    click_on(cx, "build line sheet go");
    assert!(!drawn(cx, "build change Instructions of review, yardr"));
    assert!(yard.asked("PutDepotFlow").is_empty());
    reread(&view, cx);
    wait(cx, "the fresh preview", |cx| {
        drawn(cx, "build change Instructions of review, yardr")
    });
    click_on(cx, "build line sheet go");
    wait(cx, "gone back", |_| yard.asked("PutDepotFlow").len() == 1);
    let call = &yard.asked("PutDepotFlow")[0];
    assert!(call["flow"].is_null() && call["files"].is_null());
    assert_eq!(call["read"], "d-1");
    wait(cx, "the words", |cx| {
        notice(&view, cx) == "yardr follows its repository again."
    });
    assert!(told(&program, "[depot]").is_empty());
}

/// The flow a bead type has of its own goes back to the depot's.
#[gpui::test]
fn a_type_follows_the_depot_s_own_flow_again(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let mut line = whole_line();
    let mut bug = line["result"]["flows"][0].clone();
    bug["name"] = json!("yardr.bug");
    bug["type"] = json!("bug");
    bug["digest"] = json!("d-bug");
    bug["governs"] = json!([{"depot": "yardr", "type": "bug"}]);
    line["result"]["flows"].as_array_mut().unwrap().push(bug);
    let (view, _, cx) = in_build(&yard, dir.path(), &line, cx);
    let mut flows: Value = serde_json::from_str(&board()).unwrap();
    let own = flows["result"]["depots"][0]["flows"]
        .as_array_mut()
        .unwrap();
    let mut of_bugs = own[0].clone();
    of_bugs["name"] = json!("yardr.bug");
    of_bugs["type"] = json!("bug");
    own.push(of_bugs);
    let board = serde_json::from_value(flows["result"].clone()).unwrap();
    view.update(cx, |v, cx| v.change(cx, |m| m.flows(board)));
    let row = Selected::Flow("yardr".into(), "yardr.bug".into(), "bug".into());
    view.update_in(cx, |v, window, cx| v.select(row, window, cx));
    wait(cx, "the way back", |cx| drawn(cx, "build gap back"));
    // One that goes and gets no answer is told of by the line read next.
    yard.answer_nothing("PutDepotFlow");
    click_on(cx, "build gap back");
    wait(cx, "the sheet", |cx| drawn(cx, "build line sheet"));
    click_on(cx, "build line sheet go");
    wait(cx, "no answer", |cx| drawn(cx, "build line sheet said"));
    assert_eq!(yard.asked("PutDepotFlow")[0]["type"], "bug");
    yard.answer_for("Line", "depot", "yardr", &whole_line().to_string());
    reread(&view, cx);
    wait(cx, "the words", |cx| {
        notice(&view, cx).ends_with("follow yardr’s own flow now.")
    });
}

/// A yard at an address makes a bead type its own flow in one call, under the
/// name it gives it, as a copy of the depot's own with its texts, also where
/// that is the repository's. One the type has is not written over: its
/// yardmaster is asked for another.
#[gpui::test]
fn a_far_yard_makes_a_type_its_own_flow(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    let dir = tempfile::tempdir().unwrap();
    let mut line = whole_line();
    line["result"]["flows"][0]["source"] = json!("repo@abcdef0");
    let (view, cx) = far_build(&yard, dir.path(), &line, cx);
    cx.dispatch_action(MakeLine);
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    assert!(!drawn(cx, "new line given yardr.default"), "it has its own");
    view.update_in(cx, |v, window, cx| {
        let form = v.build_new_line.as_mut().unwrap();
        form.copy = "default".into();
        (form.kind).update(cx, |field, cx| field.set_value("bug", window, cx));
    });
    wait(cx, "its name", |cx| drawn(cx, "new line given yardr.bug"));

    // A chosen flow that disappeared is not a request for the smallest line.
    view.update(cx, |v, _| {
        v.build_new_line.as_mut().unwrap().copy = "gone".into();
    });
    click_on(cx, "new line make");
    wait(cx, "the missing copy", |cx| drawn(cx, "new line refused"));
    assert!(yard.asked("PutDepotFlow").is_empty());
    view.update(cx, |v, _| {
        v.build_new_line.as_mut().unwrap().copy = "default".into();
    });

    let mut flows: Value = serde_json::from_str(&board()).unwrap();
    let own = &mut flows["result"]["depots"][0]["flows"];
    let mut of_bugs = own[0].clone();
    of_bugs["name"] = json!("yardr.bug");
    of_bugs["type"] = json!("bug");
    own.as_array_mut().unwrap().push(of_bugs);
    yard.answer("Flows", &flows.to_string());
    click_on(cx, "new line make");
    wait(cx, "made", |cx| {
        notice(&view, cx) == "yardr’s bug beads follow yardr.bug now"
    });
    let call = &yard.asked("PutDepotFlow")[0];
    assert_eq!(
        (&call["type"], &call["read"]),
        (&json!("bug"), &json!("d-1"))
    );
    assert_eq!(
        call["flow"]["stages"],
        json!(["new", "review", "approved", "merged"])
    );
    let texts = call["files"].as_array().unwrap();
    assert_eq!(texts.len(), 3);
    assert!(texts.iter().all(|text| text["read"].is_null()));
    wait(cx, "it open", |cx| {
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            matches!(model.selected(), Some(Selected::Flow(_, name, _)) if name == "yardr.bug")
        })
    });
    assert_eq!(typed(&view, cx), "", "nobody is asked for it");
}
