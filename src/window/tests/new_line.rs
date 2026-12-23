//! Window tests of what Build writes with a yardr of this machine and its one
//! way back: a depot's new line, and a script's command.
// The stand-in yardr is a shell script.
#![cfg(unix)]

use super::*;

use crate::setup::standin;
use crate::window::commands::Id;

/// The yard's flows, with `made` as the flow of the depot that has none.
fn flows(made: Option<&str>) -> String {
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let own = match made {
        Some(name) => json!([{"name": name, "type": "", "source": "store", "stages": [
            {"stage": "backlog", "group": "", "human": false, "lamp": "none", "beads": []}]}]),
        None => json!([]),
    };
    let depots = flows["result"]["depots"].as_array_mut().unwrap();
    depots.push(json!({"name": "notes", "kind": "dir", "travelling": 0,
        "flows": own, "elsewhere": []}));
    flows.to_string()
}

/// The line of the depot that has none, once it follows `name`.
fn notes_line(name: &str) -> String {
    json!({"result": {"depot": "notes", "kind": "dir", "crew": [], "flows": [
        {"name": name, "type": "", "source": "store", "stages": [
            panel_stage("backlog", &["new"], None, None),
            panel_stage("new", &["merged"], None, None),
            panel_stage("merged", &[], None, None)]}]}})
    .to_string()
}

/// yardr's line whose script runs `command`.
fn line(command: &str) -> String {
    let mut line = panel_line(&numbered("the check", 12));
    line["result"]["flows"][0]["stages"][3]["route"]["chain"][0]["cmd"] = json!(command);
    line.to_string()
}

/// A yardr of this machine for the window, which makes and removes a flow.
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

fn undo_named(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<&'static str> {
    cx.update(|window, cx| view.read(cx).undo_stands(window, cx))
}

fn said(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (String, bool) {
    view.read_with(cx, |v, _| {
        let notice = &v.model.as_ref().unwrap().notice;
        (notice.text.clone(), notice.fault)
    })
}

/// The File menu's New Line… opens the form for the depot in view, and is
/// dimmed where none can be made: with no yardr of the yard's machine, over
/// the form itself, and where neither Build nor an Overview with no flow is
/// in view. ⌘Z takes the line back once its toast has gone.
#[gpui::test]
fn a_new_line_is_made_from_the_menu_and_taken_back_by_its_key(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows(None));
    yard.answer_for("Line", "depot", "yardr", &line("scripts/assemble"));
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let can = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(Id::MakeLine, window, cx))
    };
    assert!(!can(cx), "no yardr");
    let dir = tempfile::tempdir().unwrap();
    let program = with_yardr(dir.path(), &view, cx);
    assert!(can(cx));
    cx.dispatch_action(OpenSettings);
    cx.run_until_parked();
    assert!(!can(cx), "under the settings");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // The form is the depot's in view, and turns to the one that is picked.
    cx.dispatch_action(MakeLine);
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    assert!(!can(cx), "the form stands");
    view.read_with(cx, |v, _| {
        assert_eq!(v.new_line_form().unwrap().depot, "yardr")
    });
    click_on(cx, "build depot");
    wait(cx, "the depots", |cx| drawn(cx, "build depot notes"));
    click_on(cx, "build depot notes");
    wait(cx, "the other depot", |cx| {
        view.read_with(cx, |v, _| {
            v.new_line_form().is_some_and(|form| form.depot == "notes")
        })
    });
    cx.simulate_input("short");
    yard.answer("Flows", &flows(Some("short")));
    yard.answer_for("Line", "depot", "notes", &notes_line("short"));
    cx.simulate_keystrokes("enter");
    wait(cx, "the new line", |cx| {
        drawn(cx, "build stage backlog") && drawn(cx, "toast undo line")
    });
    assert_eq!(undo_named(&view, cx), Some("New Line"));

    // The toast goes, and the key still takes the line back, once.
    view.update(cx, |v, cx| v.notice(String::new(), cx));
    cx.run_until_parked();
    assert!(!drawn(cx, "toast undo line"));
    let before = standin::calls(&program).len();
    yard.answer("Flows", &flows(None));
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "yardr's line again", |cx| {
        drawn(cx, "build stage review")
    });
    let tail = "[--json] [--actor=jo] [--]";
    assert_eq!(
        standin::calls(&program)[before + 1..],
        [
            format!("[depot] [flow] [--clear] {tail} [notes]"),
            format!("[flow] [rm] {tail} [short]"),
        ]
    );
    assert_eq!(
        said(&view, cx),
        ("short removed from notes".to_string(), false)
    );
    assert_eq!(undo_named(&view, cx), None, "it is taken back once");

    // The board of the Lines has no line to make beside one that is there.
    view.update_in(cx, |v, window, cx| v.select(Selected::Arrivals, window, cx));
    cx.run_until_parked();
    assert!(!can(cx), "a depot has a flow");
}

/// The page of a depot that has lines has New Line… in its head, as the menu
/// does there. A bead type gives those beads a line of their own beside the
/// depot's, which stays, and the form says which goes on; Undo takes that one
/// back alone.
#[gpui::test]
fn a_depot_s_page_gives_one_type_of_bead_a_line_of_its_own(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows(None));
    yard.answer_for("Line", "depot", "yardr", &line("scripts/assemble"));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    to_timetable(&view, cx);
    let page = Selected::Line("yardr".into());
    let to = page.clone();
    view.update_in(cx, |v, window, cx| v.select(to, window, cx));
    cx.run_until_parked();
    assert!(!drawn(cx, "depot new line"), "no yardr");
    let dir = tempfile::tempdir().unwrap();
    let program = with_yardr(dir.path(), &view, cx);
    let can = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(Id::MakeLine, window, cx))
    };
    assert!(can(cx) && !drawn(cx, "first line"));

    click_on(cx, "depot new line");
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    assert!(!drawn(cx, "depot new line") && !can(cx));
    cx.simulate_input("sketch");
    wait(cx, "what it takes over", |cx| {
        drawn(
            cx,
            "new line says Takes over from default, which yardr follows now.",
        )
    });
    click_on(cx, "new line type");
    cx.simulate_input("odd type");
    cx.run_until_parked();
    assert!(drawn(cx, "new line held"));
    cx.simulate_keystrokes("enter");
    assert!(!standin::calls(&program).iter().any(|c| c.contains("[set]")));
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("design");
    cx.run_until_parked();
    assert!(!drawn(cx, "new line held"));
    assert!(drawn(
        cx,
        "new line says For yardr’s design beads. The others stay on default.",
    ));

    // yardr points the design beads at it, and the depot's own stay.
    let typed = json!([
        {"flow": {"name": "default"}, "source": {"kind": "store"}},
        {"flow": {"name": "sketch"}, "type": "design", "source": {"kind": "store"}},
    ]);
    standin::answers(&program, "flow-show.2", 0, &typed);
    let flow = |stages: Value| json!({"name": "sketch", "type": "design", "source": "store", "stages": stages});
    let mut board: Value = serde_json::from_str(&flows(None)).unwrap();
    board["result"]["depots"][0]["flows"]
        .as_array_mut()
        .unwrap()
        .push(flow(
            json!([{"stage": "backlog", "group": "", "human": false,
            "lamp": "none", "beads": []}]),
        ));
    let mut read: Value = serde_json::from_str(&line("scripts/assemble")).unwrap();
    read["result"]["flows"]
        .as_array_mut()
        .unwrap()
        .push(flow(json!([
            panel_stage("backlog", &["new"], None, None),
            panel_stage("new", &["merged"], None, None),
            panel_stage("merged", &[], None, None),
        ])));
    yard.answer("Flows", &board.to_string());
    yard.answer_for("Line", "depot", "yardr", &read.to_string());
    cx.simulate_keystrokes("enter");
    let made = Selected::Flow("yardr".into(), "sketch".into(), "design".into());
    wait(cx, "the new line in Build", |cx| {
        open_row(&view, cx) == Some(made.clone()) && drawn(cx, "build stage merged")
    });
    assert_eq!(
        said(&view, cx),
        ("yardr’s design beads follow sketch now".to_string(), false)
    );
    let tail = "[--json] [--actor=jo] [--]";
    let calls = standin::calls(&program);
    assert_eq!(
        calls.last().unwrap(),
        &format!("[depot] [flow] [--type=design] {tail} [yardr] [sketch]")
    );

    // The beads of the type go back to the depot's own line.
    yard.answer("Flows", &flows(None));
    click_on(cx, "toast undo line");
    wait(cx, "the page again", |cx| {
        open_row(&view, cx) == Some(page.clone())
    });
    assert_eq!(
        standin::calls(&program)[calls.len() + 1..],
        [
            format!("[depot] [flow] [--type=design] [--clear] {tail} [yardr]"),
            format!("[flow] [rm] {tail} [sketch]"),
        ]
    );
}

/// A form that is begun waits as it was typed while another place is in view,
/// where Esc does not reach it, and a pick of a flow in its place shuts it. A
/// line refused meanwhile is said in the toast, and stands in the form too.
#[gpui::test]
fn a_new_line_s_form_waits_out_of_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows(None));
    yard.answer_for("Line", "depot", "yardr", &line("scripts/assemble"));
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let dir = tempfile::tempdir().unwrap();
    let program = with_yardr(dir.path(), &view, cx);
    standin::answers(
        &program,
        "depot-flow",
        1,
        &json!({"error": "open beads in draft: n-1"}),
    );
    cx.dispatch_action(MakeLine);
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    cx.simulate_input("short");

    let here = open_row(&view, cx).unwrap();
    let go = |to: &Selected, cx: &mut VisualTestContext| {
        let to = to.clone();
        view.update_in(cx, move |v, window, cx| v.select(to, window, cx));
        cx.run_until_parked();
    };
    let crew = Selected::Conversation("yardmaster".into());
    go(&crew, cx);
    assert!(!drawn(cx, "new line"));
    cx.simulate_keystrokes("escape");
    cx.dispatch_action(OpenSettings);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    go(&here, cx);
    wait(cx, "the form again", |cx| drawn(cx, "new line"));
    let typed = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            (v.build_new_line.as_ref()).map(|form| form.field.read(cx).value().to_string())
        })
    };
    assert_eq!(typed(cx).as_deref(), Some("short"));

    // It is sent, and the person goes elsewhere before the yard answers.
    view.update_in(cx, |v, window, cx| {
        v.build_make_line(cx);
        v.select(crew.clone(), window, cx);
    });
    let refusal = "Not made: open beads in draft: n-1.";
    wait(cx, "the refusal", |cx| drawn(cx, "toast fault"));
    assert_eq!(said(&view, cx), (refusal.to_string(), true));
    go(&here, cx);
    wait(cx, "the refusal in the form", |cx| {
        drawn(cx, "new line refused")
    });
    assert_eq!(typed(cx).as_deref(), Some("short"));

    // What it was refused for goes as the name is typed on.
    click_on(cx, "new line");
    view.update_in(cx, |v, window, cx| {
        let field = v.new_line_form().unwrap().field.focus_handle(cx);
        window.focus(&field, cx);
    });
    cx.simulate_input("er");
    cx.run_until_parked();
    assert!(!drawn(cx, "new line refused"));

    click_on(cx, "build flow pick");
    wait(cx, "the flows", |cx| drawn(cx, "build flow default"));
    click_on(cx, "build flow default");
    wait(cx, "the track", |cx| {
        drawn(cx, "build stage review") && !drawn(cx, "new line")
    });
    assert_eq!(typed(cx), None);
}

/// In the smallest window the form over the Overview has its fields one under
/// another, none over the next, with its buttons in view.
#[gpui::test]
fn a_new_line_s_fields_have_room_in_the_smallest_window(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut bare: Value = serde_json::from_str(&flows(None)).unwrap();
    bare["result"]["depots"][0]["flows"] = json!([]);
    yard.answer("Flows", &flows(None));
    yard.answer_for("Line", "depot", "yardr", &line("scripts/assemble"));
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let dir = tempfile::tempdir().unwrap();
    with_yardr(dir.path(), &view, cx);
    yard.answer("Flows", &bare.to_string());
    view.update(cx, |v, cx| {
        let flows = serde_json::from_value(bare["result"].clone()).unwrap();
        v.change(cx, |m| {
            m.flows(flows);
            m.select(Selected::Arrivals)
        });
    });
    wait(cx, "the way in", |cx| drawn(cx, "first line"));
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    cx.run_until_parked();
    click_on(cx, "build new line");
    wait(cx, "the form", |cx| drawn(cx, "new line"));
    let card = bounds_of(cx, "new line");
    let (depot, name, kind, starts) = (
        bounds_of(cx, "build depot"),
        bounds_of(cx, "new line name"),
        bounds_of(cx, "new line type"),
        bounds_of(cx, "new line starts"),
    );
    for (upper, lower) in [(depot, name), (name, kind), (kind, starts)] {
        let apart = upper.bottom() <= lower.top() || upper.right() <= lower.left();
        assert!(apart, "{upper:?} {lower:?}");
    }
    for field in [depot, name, kind, starts] {
        assert!(field.right() <= card.right(), "{field:?} in {card:?}");
        assert!(field.size.width >= px(120.), "{field:?}");
    }
    for button in ["new line cancel", "new line make"] {
        let button = bounds_of(cx, button);
        assert!(button.right() <= card.right() && button.bottom() <= card.bottom());
        assert!(button.bottom() <= px(WINDOW_MIN_H), "{button:?}");
    }
}

/// ⌘Z writes a script's old command back once the toast has gone, and has
/// nothing to take back once the group runs another. A save refused while
/// another stage is in view, or another place, is said in the toast.
#[gpui::test]
fn a_command_is_taken_back_by_its_key_and_refused_in_the_toast(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let reads = |command: &str| yard.answer_for("Line", "depot", "yardr", &line(command));
    reads("scripts/old");
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let dir = tempfile::tempdir().unwrap();
    let program = with_yardr(dir.path(), &view, cx);
    click_on(cx, "build stage merged");
    wait(cx, "the command", |cx| drawn(cx, "build cmd scripts/old"));
    let retype = |text: &str, cx: &mut VisualTestContext| {
        click_on(cx, "build cmd edit");
        wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
        click_on(cx, "build cmd editor");
        cx.simulate_keystrokes("secondary-a");
        cx.simulate_input(text);
    };
    let save = |cx: &mut VisualTestContext| {
        retype("scripts/new", cx);
        yard.answer_once_status("Line", 200, &line("scripts/old"));
        reads("scripts/new");
        click_on(cx, "build cmd editor save");
        wait(cx, "the saved command", |cx| {
            drawn(cx, "toast undo command") && drawn(cx, "build cmd scripts/new")
        });
        view.update(cx, |v, cx| v.notice(String::new(), cx));
        cx.run_until_parked();
    };
    save(cx);
    assert_eq!(undo_named(&view, cx), Some("Command Change"));
    yard.answer_once_status("Line", 200, &line("scripts/new"));
    reads("scripts/old");
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "the old command", |cx| {
        drawn(cx, "build cmd scripts/old")
    });
    assert!(standin::calls(&program)[1].ends_with("[assembly] [cmd=scripts/old]"));
    assert_eq!(undo_named(&view, cx), None, "it is taken back once");

    // Another's change to the command takes the undo away.
    save(cx);
    reads("scripts/theirs");
    view.update(cx, |v, cx| v.change(cx, |m| m.reread_line("yardr")));
    wait(cx, "another's command", |cx| {
        drawn(cx, "build cmd scripts/theirs")
    });
    assert_eq!(undo_named(&view, cx), None);

    // The person has gone elsewhere by the time the yard refuses.
    standin::answers(&program, "group-set", 1, &json!({"error": "not allowed"}));
    retype("scripts/mine", cx);
    view.update_in(cx, |v, window, cx| {
        v.build_save_cmd(cx);
        v.select(Selected::Conversation("yardmaster".into()), window, cx);
    });
    wait(cx, "the refusal", |cx| drawn(cx, "toast fault"));
    assert_eq!(said(&view, cx).0, "Not saved: not allowed.");
}
