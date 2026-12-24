//! Window tests of a line that is given another name: in Build's head, from
//! its menu and the File menu, by a yardr of this machine; and of a yard at an
//! address, whose yardmaster is asked.

use super::*;

/// A flow of the store as the board has it, with the types of bead it is for.
fn on_board(name: &str, kind: &str) -> Value {
    let source = match kind {
        "" => "store".to_string(),
        kind => format!("store, type {kind}"),
    };
    let stages = ["new", "sort", "merged"].map(
        |stage| json!({"stage": stage, "group": "", "human": false, "lamp": "none", "beads": []}),
    );
    json!({"name": name, "type": kind, "source": source, "stages": stages})
}

/// The yard's flows: yardr's own line, the repository's, and the chores' under
/// the name `chores`, which the depot web follows for its own beads.
fn flows(chores: &str) -> Value {
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let depots = flows["result"]["depots"].as_array_mut().unwrap();
    let own = depots[0]["flows"].as_array_mut().unwrap();
    own.push(on_board(chores, "chore"));
    depots.push(json!({"name": "web", "kind": "dir", "travelling": 0,
        "flows": [on_board(chores, "")], "elsewhere": []}));
    flows
}

/// yardr's line with the chores' flow under the name `chores`, as an installed
/// line brought it.
fn line(chores: &str) -> String {
    let mut line = panel_line(&numbered("the check", 12));
    let stages = [("new", "sort"), ("sort", "merged"), ("merged", "")].map(|(stage, next)| {
        let next: Vec<&str> = Some(next)
            .filter(|next| !next.is_empty())
            .into_iter()
            .collect();
        panel_stage(stage, &next, None, None)
    });
    let flows = line["result"]["flows"].as_array_mut().unwrap();
    flows.push(
        json!({"name": chores, "type": "chore", "source": "pack starter",
        "stages": stages}),
    );
    line.to_string()
}

fn chores(name: &str) -> Selected {
    Selected::Flow("yardr".into(), name.into(), "chore".into())
}

fn open_row(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<Selected> {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned())
}

/// The window on `row` of Lines.
fn on_row<'a>(
    yard: &Yard,
    row: Selected,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("Flows", &flows("chores").to_string());
    yard.answer_for("Line", "depot", "yardr", &line("chores"));
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| v.select(row, window, cx));
    cx.run_until_parked();
    (view, cx)
}

/// Types `name` over the one in the field, and leaves it there.
fn name_it(name: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(name);
    cx.run_until_parked();
}

// The stand-in yardr is a shell script.
#[cfg(unix)]
mod by_yardr {
    use super::*;
    use crate::setup::standin;
    use crate::window::commands::Id;

    /// The end of every command's words before the names it is given.
    const TAIL: &str = "[--json] [--actor=jo] [--]";

    /// A yardr of this machine for the window, which has the chores' flow with
    /// one stage file, whose text is `Sort it.`.
    fn with_yardr(
        dir: &std::path::Path,
        view: &Entity<Footplate>,
        cx: &mut VisualTestContext,
    ) -> std::path::PathBuf {
        let program = standin::make(dir);
        let file = dir.join("sort.md");
        std::fs::write(&file, "Sort it.\n").unwrap();
        let shown = |name: &str| {
            json!({"flow": {"name": name, "stages": ["new", "sort", "merged"]},
                "stage_files": {"sort": file}})
        };
        let listed = |name: &str| json!([{"name": "default", "source": "store"}, {"name": name, "source": "store"}]);
        for (command, answer) in [
            ("flow-list", listed("chores")),
            ("flow-list.2", listed("house")),
            ("flow-show", shown("chores")),
            ("flow-show.2", shown("house")),
            ("flow-set", json!({})),
            ("flow-set-stage", json!({})),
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

    /// Runs the window until yardr was told `command` after its first `before`
    /// calls, and no further: the write's answer is still to come, so that what
    /// the yard tells of the write is heard ahead of it.
    fn told_yardr(
        program: &std::path::Path,
        before: usize,
        command: &str,
        cx: &mut VisualTestContext,
    ) {
        let told = || {
            let calls = standin::calls(program);
            calls[before..].iter().any(|call| call.contains(command))
        };
        while !told() {
            assert!(cx.executor().tick(), "yardr was not told {command}");
        }
    }

    /// The commands of `calls` with no file named, which is another each time.
    fn plain(calls: &[String]) -> Vec<String> {
        let words = |call: &String| {
            let words = call.split_inclusive("] ").map(str::trim);
            let words: Vec<&str> = words.filter(|word| !word.starts_with("[/")).collect();
            words.join(" ").replace(&format!("{TAIL} "), "")
        };
        calls.iter().map(words).collect()
    }

    fn said(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (String, bool) {
        view.read_with(cx, |v, _| {
            let notice = &v.model.as_ref().unwrap().notice;
            (notice.text.clone(), notice.fault)
        })
    }

    /// What the yard says of its flows and yardr's line from now on, told as
    /// its own event has it read.
    fn now_called(name: &str, yard: &Yard, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
        yard.answer("Flows", &flows(name).to_string());
        yard.answer_for("Line", "depot", "yardr", &line(name));
        let board = serde_json::from_value(flows(name)["result"].clone()).unwrap();
        view.update(cx, |v, cx| v.change(cx, |m| m.flows(board)));
    }

    /// Build on the chores' line, with one of its stages picked.
    fn in_build<'a>(
        yard: &Yard,
        dir: &std::path::Path,
        cx: &'a mut TestAppContext,
    ) -> (
        Entity<Footplate>,
        std::path::PathBuf,
        &'a mut VisualTestContext,
    ) {
        let (view, cx) = on_row(yard, chores("chores"), cx);
        let program = with_yardr(dir, &view, cx);
        click_on(cx, "edit line");
        wait(cx, "the line", |cx| drawn(cx, "build stage sort"));
        click_on(cx, "build stage sort");
        (view, program, cx)
    }

    fn picked(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (String, String) {
        view.read_with(cx, |v, _| {
            let pick = v.build_pick.as_ref().expect("a stage is picked");
            (pick.flow.clone(), pick.stage.clone())
        })
    }

    /// Rename beside the line's name gives it another at once, with its stage
    /// files, for every depot that follows it, and the old flow goes last.
    /// Build stays on it, and on its stage, though the yard tells of it before
    /// the write has answered; and ⌘Z is the same rename back.
    #[gpui::test]
    fn a_line_is_renamed_where_it_stands_and_takes_its_name_back(cx: &mut TestAppContext) {
        let yard = Yard::start();
        let dir = tempfile::tempdir().unwrap();
        let (view, program, cx) = in_build(&yard, dir.path(), cx);
        let before = standin::calls(&program).len();
        click_on(cx, "build rename line");
        assert!(drawn(cx, "build rename field") && !drawn(cx, "build name"));
        name_it("house", cx);
        view.update_in(cx, |v, window, cx| v.build_take_name(window, cx));
        told_yardr(&program, before, "[flow] [rm]", cx);
        now_called("house", &yard, &view, cx);
        assert_eq!(open_row(&view, cx), Some(chores("house")));
        wait(cx, "the toast", |cx| drawn(cx, "toast undo rename line"));
        let done = ("chores renamed to house in 2 depots".to_string(), false);
        assert_eq!(said(&view, cx), done);
        let calls = standin::calls(&program);
        assert_eq!(
            plain(&calls[before..]),
            [
                "[flow] [list] [--json] [--actor=jo]",
                "[flow] [show] [chores]",
                "[flow] [set] [-f] [house]",
                "[flow] [set-stage] [-f] [house] [sort]",
                "[depot] [flow] [--type=chore] [yardr] [house]",
                "[depot] [flow] [web] [house]",
                "[flow] [rm] [chores]",
            ]
        );
        let kept = std::fs::read_to_string(dir.path().join("stage")).unwrap();
        assert_eq!(kept, "Sort it.\n");
        wait(cx, "the panel on its stage", |cx| {
            picked(&view, cx) == ("house".to_string(), "sort".to_string())
        });
        assert!(drawn(cx, "build name") && !drawn(cx, "build rename field"));
        assert!(view.read_with(cx, |v, _| v.model.as_ref().unwrap().building()));

        view.update(cx, |v, cx| v.notice(String::new(), cx));
        cx.run_until_parked();
        let named = cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
        assert_eq!(named, Some("Rename Line"));
        let before = standin::calls(&program).len();
        view.update_in(cx, |v, window, cx| v.take_back(window, cx));
        told_yardr(&program, before, "[flow] [rm]", cx);
        now_called("chores", &yard, &view, cx);
        wait(cx, "the old name", |cx| !said(&view, cx).0.is_empty());
        let back = ("house renamed to chores in 2 depots".to_string(), false);
        assert_eq!(said(&view, cx), back);
        let calls = plain(&standin::calls(&program)[before..]);
        assert_eq!(calls[2], "[flow] [set] [-f] [chores]");
        assert_eq!(calls.last().unwrap(), "[flow] [rm] [house]");
        assert_eq!(open_row(&view, cx), Some(chores("chores")));
        wait(cx, "the panel on its stage", |cx| {
            picked(&view, cx) == ("chores".to_string(), "sort".to_string())
        });
        let named = cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
        assert_eq!(named, None, "it is taken back once");
    }

    /// A name that a flow has, or that yardr takes for none, is held under the
    /// field and nothing is asked. One that yardr refuses half way is put back
    /// as it was, and the field says why with the name still in it.
    #[gpui::test]
    fn a_name_that_can_t_be_given_is_said_at_its_field(cx: &mut TestAppContext) {
        let yard = Yard::start();
        let dir = tempfile::tempdir().unwrap();
        let (view, program, cx) = in_build(&yard, dir.path(), cx);
        let before = standin::calls(&program).len();
        click_on(cx, "build rename line");
        for name in ["default", "my chores", "-house"] {
            name_it(name, cx);
            assert!(drawn(cx, "build rename held"), "{name}");
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
        }
        assert_eq!(standin::calls(&program).len(), before);

        // Another stage is looked at, with the name still in the field.
        name_it("house", cx);
        assert!(!drawn(cx, "build rename held"));
        click_on(cx, "build stage new");
        assert!(drawn(cx, "build rename field"));

        let why = json!({"error": "flow chores is in use by bead yd-p"});
        standin::answers(&program, "flow-rm", 1, &why);
        standin::answers(&program, "flow-rm.2", 0, &json!({}));
        click_on(cx, "build rename save");
        wait(cx, "the refusal", |cx| drawn(cx, "build rename refused"));
        let calls = plain(&standin::calls(&program)[before..]);
        assert_eq!(
            calls[4..],
            [
                "[depot] [flow] [--type=chore] [yardr] [house]",
                "[depot] [flow] [web] [house]",
                "[flow] [rm] [chores]",
                "[depot] [flow] [--type=chore] [yardr] [chores]",
                "[depot] [flow] [web] [chores]",
                "[flow] [rm] [house]",
            ]
        );
        view.read_with(cx, |v, cx| {
            let open = v.build_rename.as_ref().unwrap();
            assert_eq!(
                open.said.as_deref(),
                Some("Not renamed: flow chores is in use by bead yd-p.")
            );
            assert_eq!(open.field.read(cx).value().as_str(), "house");
            assert!(!open.sending && !v.line_filing && v.build_undo.is_none());
        });
        assert_eq!(open_row(&view, cx), Some(chores("chores")));

        // Beads of a linked yard that arrive on it would find no line.
        yard.answer(
            "Peers",
            &json!({"result": [{"name": "north", "send": [], "receive": ["beads"],
                "intakes": [{"depot": "yardr", "flow": "chores"}]}]})
            .to_string(),
        );
        standin::answers(
            &program,
            "flow-list.2",
            0,
            &json!([
            {"name": "chores", "source": "store"}]),
        );
        let before = standin::calls(&program).len();
        click_on(cx, "build rename save");
        wait(cx, "the refusal", |cx| {
            let said = view.read_with(cx, |v, _| v.build_rename.as_ref()?.said.clone());
            said.is_some_and(|said| said.contains("beads from north arrive on chores"))
        });
        assert_eq!(standin::calls(&program).len(), before + 1, "the list alone");
        cx.simulate_keystrokes("escape");
        assert!(drawn(cx, "build name") && !drawn(cx, "build rename field"));
    }

    /// Rename… in a line's ⋯ opens Build on it with the field in its name's
    /// place, and Rename Line… in the File menu does for the open one. A line
    /// of the repository's has neither.
    #[gpui::test]
    fn a_line_is_renamed_from_its_menu_too(cx: &mut TestAppContext) {
        let yard = Yard::start();
        let page = Selected::Line("yardr".into());
        let (view, cx) = on_row(&yard, page, cx);
        let dir = tempfile::tempdir().unwrap();
        let program = with_yardr(dir.path(), &view, cx);
        let before = standin::calls(&program).len();
        let can = |cx: &mut VisualTestContext| {
            view.update_in(cx, |v, window, cx| v.can(Id::RenameLine, window, cx))
        };
        assert!(!can(cx), "a depot's page has no one line");
        click_on(cx, "line yardr repo  dots");
        assert!(drawn(cx, "line yardr repo  menu build"));
        assert!(!drawn(cx, "line yardr repo  menu rename"));
        cx.simulate_keystrokes("escape");
        click_on(cx, "line yardr chores chore dots");
        click_on(cx, "line yardr chores chore menu rename");
        wait(cx, "the field", |cx| drawn(cx, "build rename field"));
        assert_eq!(open_row(&view, cx), Some(chores("chores")));
        assert!(!can(cx), "the field stands");
        // The keys are the field's, and the same name is no rename.
        cx.simulate_keystrokes("enter");
        assert!(!drawn(cx, "build rename field"));
        assert!(can(cx));
        cx.dispatch_action(RenameLine);
        wait(cx, "the field again", |cx| drawn(cx, "build rename field"));
        cx.simulate_keystrokes("escape");
        assert!(!drawn(cx, "build rename field"));
        assert_eq!(standin::calls(&program).len(), before);
        view.update_in(cx, |v, window, cx| {
            v.select(
                Selected::Flow("yardr".into(), "repo".into(), String::new()),
                window,
                cx,
            )
        });
        cx.run_until_parked();
        assert!(!can(cx), "it has its name in the repository");
    }
}

/// A yard at an address takes no flow from here: the same field puts the
/// request in its yardmaster's line, for the person to send.
#[gpui::test]
fn a_yard_at_an_address_is_asked_for_the_name(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows("chores").to_string());
    yard.answer_for("Line", "depot", "yardr", &line("chores"));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    Settings {
        yards: vec![listed("far", &yard, &file)],
        open: "far".to_string(),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let (view, cx) = opened_at(Env::default(), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.is_operator() && !m.depots().is_empty())
        })
    });
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| v.select(chores("chores"), window, cx));
    cx.run_until_parked();
    click_on(cx, "edit line");
    wait(cx, "the line", |cx| drawn(cx, "build stage sort"));
    click_on(cx, "build rename line");
    name_it("house", cx);
    click_on(cx, "build rename save");
    assert!(!drawn(cx, "build rename field"));
    assert_eq!(
        typed(&view, cx),
        crate::model::LineAsked::Renamed {
            line: "chores",
            to: "house"
        }
        .words()
    );
    assert_eq!(open_row(&view, cx), Some(chores("chores")));
    assert!(yard.asked("Mail").is_empty());
}
