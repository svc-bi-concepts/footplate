//! Window tests of Assign…: beads with no flow put on a line of a depot.

use super::*;

/// Two beads with no flow, beside a depot with a line of its own and one for
/// research, and one with none, which follows `made` where that is given.
fn flows(made: Option<&str>) -> String {
    let stage = |name: &str| json!({"stage": name, "group": "", "human": false, "lamp": "none", "beads": []});
    let line = |name: &str, kind: &str| {
        json!({"name": name, "type": kind, "source": "store",
            "stages": [stage("backlog"), stage("new"), stage("merged")]})
    };
    let own: Vec<Value> = made.iter().map(|name| line(name, "")).collect();
    let bead = |id: &str, title: &str, kind: &str| {
        json!({"bead": id, "title": title, "type": kind, "expected": "—", "remark": "",
            "tone": "none", "working": false})
    };
    json!({"result": {"travelling": 2, "unassigned": [
        bead("yd-1", "Sort the shelf", "task"),
        bead("yd-2", "Read about shelves", "research"),
    ], "depots": [
        {"name": "notes", "kind": "dir", "travelling": 0, "elsewhere": [], "flows": own},
        {"name": "web", "kind": "git", "travelling": 0, "elsewhere": [],
         "flows": [line("starter", ""), line("study", "research")]},
    ]}})
    .to_string()
}

fn form<T>(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
    read: impl FnOnce(&crate::window::assign::AssignForm, &App) -> T,
) -> Option<T> {
    view.read_with(cx, |v, cx| v.assign.as_ref().map(|form| read(form, cx)))
}

fn ids(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Vec<String> {
    form(view, cx, |form, _| {
        form.beads.iter().map(|bead| bead.id.clone()).collect()
    })
    .unwrap_or_default()
}

fn at_no_flow(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::NoLine, window, cx);
        v.set_mode(Mode::Timetable, window, cx);
        v.select(Selected::NoLine, window, cx);
    });
    cx.run_until_parked();
}

/// A yard at an address takes no bead's depot from here: the same form writes
/// the yardmaster what is wanted, for the person to send.
#[gpui::test]
fn a_yard_at_an_address_is_asked_to_assign_by_mail(cx: &mut TestAppContext) {
    let yard = Yard::start_tcp();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows(None));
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
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.is_operator() && !m.depots().is_empty())
        })
    });
    at_no_flow(&view, cx);
    click_on(cx, "no line assign yd-1");
    assert_eq!(ids(&view, cx), ["yd-1"]);
    click_on(cx, "assign depot");
    click_on(cx, "assign depot web");
    click_on(cx, "assign save");
    assert!(view.read_with(cx, |v, _| v.assign.is_none()));
    let words = typed(&view, cx);
    assert!(
        words.starts_with("Please put yd-1 on the line starter of the depot web."),
        "{words}"
    );

    // A depot that is not there yet has no line to pick.
    view.update(cx, |v, cx| v.set_line(String::new(), cx));
    at_no_flow(&view, cx);
    click_on(cx, "no line assign all");
    click_on(cx, "assign depot");
    click_on(cx, "assign new depot");
    assert!(drawn(cx, "assign form") && !drawn(cx, "assign line"));
    click_on(cx, "assign save");
    let words = typed(&view, cx);
    assert!(words.contains("put yd-1 and yd-2 on it"), "{words}");
    assert!(words.ends_with("Clone it from: "), "{words}");
    assert!(yard.asked("Mail").is_empty());
}

// The stand-in yardr is a shell script.
#[cfg(unix)]
mod near {
    use super::*;
    use crate::setup::standin;
    use std::path::{Path, PathBuf};

    fn with_yardr(dir: &Path, view: &Entity<Footplate>, cx: &mut VisualTestContext) -> PathBuf {
        let program = standin::make(dir);
        for (command, answer) in [
            ("flow-list", json!([{"name": "starter", "source": "store"}])),
            ("flow-show", json!([])),
            ("flow-set", json!({"name": "notes"})),
            ("depot-flow", json!({})),
            ("depot-list", json!([])),
            (
                "bead-show",
                json!({"id": "yd-1", "type": "task", "stage": "new", "revision": "r7"}),
            ),
            ("bead-update", json!({})),
            ("bead-advance", json!({})),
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

    fn on_no_flow<'a>(
        yard: &Yard,
        dir: &Path,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Footplate>, PathBuf, &'a mut VisualTestContext) {
        a_yard_of_jo(yard);
        yard.answer("Flows", &flows(None));
        let (view, cx) = opened(yard, &["Shall I land it?"], cx);
        wait(cx, "the flows", |cx| {
            view.read_with(cx, |v, _| {
                (v.model.as_ref()).is_some_and(|m| m.is_operator() && !m.unassigned().is_empty())
            })
        });
        let program = with_yardr(dir, &view, cx);
        at_no_flow(&view, cx);
        (view, program, cx)
    }

    /// What was asked of yardr that writes, without the words every call has.
    fn wrote(program: &Path) -> Vec<String> {
        (standin::calls(program).into_iter())
            .filter(|call| {
                [
                    "[bead] [update]",
                    "[bead] [advance]",
                    "[flow] [set]",
                    "[depot] [flow]",
                ]
                .iter()
                .any(|write| call.starts_with(write))
            })
            .map(|call| {
                (["[--json]", "[--actor=jo]", "[--]"].into_iter())
                    .fold(call, |call, word| call.replace(&format!(" {word}"), ""))
            })
            .collect()
    }

    fn told(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
    }

    fn settles(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
        wait(cx, "yardr's answer", |cx| {
            form(view, cx, |form, _| !form.busy).unwrap_or(true)
        });
    }

    /// A row's Assign… opens the form and not the bead. The depot's line for
    /// the bead stands picked once a depot is; the bead goes there as it was
    /// read, keeping a stage the line has.
    #[gpui::test]
    fn a_bead_goes_to_the_line_of_a_depot(cx: &mut TestAppContext) {
        let (yard, dir) = (Yard::start(), tempfile::tempdir().unwrap());
        let (view, program, cx) = on_no_flow(&yard, dir.path(), cx);
        click_on(cx, "no line assign yd-1");
        assert_eq!(ids(&view, cx), ["yd-1"]);
        assert_eq!(
            view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()),
            Some(Selected::NoLine)
        );
        // Nothing goes with no depot chosen.
        click_on(cx, "assign save");
        assert!(form(&view, cx, |form, _| !form.busy).unwrap());
        click_on(cx, "assign depot");
        click_on(cx, "assign depot web");
        assert!(!drawn(cx, "assign name"));
        click_on(cx, "assign save");
        settles(&view, cx);
        assert_eq!(told(&view, cx), "yd-1 is on starter in web");
        assert!(!drawn(cx, "assign form"));
        assert_eq!(
            wrote(&program),
            ["[bead] [update] [--depot=web] [--revision=r7] [yd-1]"]
        );
    }

    /// Beads of two types go to the depot's own line, and the one whose type
    /// has another line there is given a type that has none. One that is at a
    /// stage the line lacks starts at its first. Where a bead can't go, the
    /// form stands with it alone and says why.
    #[gpui::test]
    fn all_go_until_one_that_can_not(cx: &mut TestAppContext) {
        let (yard, dir) = (Yard::start(), tempfile::tempdir().unwrap());
        let (view, program, cx) = on_no_flow(&yard, dir.path(), cx);
        let bead = |kind: &str, stage: &str, depot: &str| json!({"type": kind, "stage": stage, "depot": depot, "revision": "r1"});
        standin::answers(&program, "bead-show.1", 0, &bead("task", "draft", ""));
        standin::answers(
            &program,
            "bead-show.2",
            0,
            &bead("research", "new", "notes"),
        );
        standin::answers(&program, "bead-show.3", 0, &bead("research", "new", ""));
        click_on(cx, "no line assign all");
        assert_eq!(ids(&view, cx), ["yd-1", "yd-2"]);
        click_on(cx, "assign depot");
        click_on(cx, "assign depot web");
        cx.run_until_parked();
        click_on(cx, "assign save");
        settles(&view, cx);
        assert_eq!(ids(&view, cx), ["yd-2"]);
        assert_eq!(
            form(&view, cx, |form, _| form.said.clone()).unwrap(),
            Some("yd-1 is on starter in web. yd-2 is in notes by now.".to_string())
        );
        assert!(drawn(cx, "assign said"));
        // The rest is tried again by itself. Of its own type, its line is that
        // for research now, unless another is picked.
        click_on(cx, "assign line");
        click_on(cx, "assign line starter");
        click_on(cx, "assign save");
        settles(&view, cx);
        assert_eq!(
            wrote(&program),
            [
                "[bead] [update] [--depot=web] [--revision=r1] [yd-1]",
                "[bead] [advance] [--to=backlog] [yd-1]",
                "[bead] [update] [--depot=web] [--type=task] [--revision=r1] [yd-2]",
            ]
        );
        assert_eq!(told(&view, cx), "yd-2 is on starter in web");
    }

    /// A depot with no line gets one in the same form, called as the depot
    /// where nothing else is typed.
    #[gpui::test]
    fn a_depot_with_no_line_gets_one_for_the_bead(cx: &mut TestAppContext) {
        let (yard, dir) = (Yard::start(), tempfile::tempdir().unwrap());
        let (view, program, cx) = on_no_flow(&yard, dir.path(), cx);
        click_on(cx, "no line assign yd-1");
        click_on(cx, "assign depot");
        click_on(cx, "assign depot notes");
        wait(cx, "the name", |cx| {
            form(&view, cx, |form, cx| form.name.read(cx).value() == "notes").unwrap()
        });
        assert!(drawn(cx, "assign name") && drawn(cx, "assign starts"));
        yard.answer("Flows", &flows(Some("notes")));
        click_on(cx, "assign save");
        settles(&view, cx);
        assert_eq!(told(&view, cx), "yd-1 is on notes in notes");
        let wrote = wrote(&program);
        assert_eq!(wrote.len(), 3, "{wrote:?}");
        assert!(wrote[0].starts_with("[flow] [set]"), "{wrote:?}");
        assert!(wrote[0].ends_with("[notes]"), "{wrote:?}");
        assert_eq!(wrote[1], "[depot] [flow] [notes] [notes]");
        assert_eq!(
            wrote[2],
            "[bead] [update] [--depot=notes] [--revision=r7] [yd-1]"
        );
    }

    /// New Depot… has the depot's own form over this one: left, the beads'
    /// form is as it was; once the depot stands it is the one they go to.
    #[gpui::test]
    fn a_new_depot_is_made_over_the_form(cx: &mut TestAppContext) {
        let (yard, dir) = (Yard::start(), tempfile::tempdir().unwrap());
        let (view, _, cx) = on_no_flow(&yard, dir.path(), cx);
        click_on(cx, "no line assign yd-1");
        click_on(cx, "assign depot");
        click_on(cx, "assign new depot");
        assert!(view.read_with(cx, |v, _| v.depots.form.is_some() && v.assign.is_some()));
        assert!(drawn(cx, "depot form") && !drawn(cx, "assign form"));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(view.read_with(cx, |v, _| v.depots.form.is_none()));
        assert!(drawn(cx, "assign form"));
        assert_eq!(ids(&view, cx), ["yd-1"]);

        view.update(cx, |v, cx| assert!(v.assign_depot_made("notes", cx)));
        assert!(drawn(cx, "assign name"));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(view.read_with(cx, |v, _| v.assign.is_none()));
        assert!(!view.update(cx, |v, cx| v.assign_depot_made("notes", cx)));
    }
}
