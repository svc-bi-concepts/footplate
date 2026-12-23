//! Window tests of the Yard view's Depots page and its form.

use super::*;

/// Two depots' flows as the yard tells of them: `web` follows the yard's, and
/// `notes` none.
fn flows() -> String {
    json!({"result": {"travelling": 0, "unassigned": [], "depots": [
        {"name": "notes", "kind": "dir", "travelling": 0, "flows": [], "elsewhere": []},
        {"name": "web", "kind": "git", "travelling": 0, "elsewhere": [], "flows": [
            {"name": "default", "type": "", "source": "store", "stages": []}]},
    ]}})
    .to_string()
}

fn a_yard_with_depots(yard: Yard) -> Yard {
    let yard = super::menus_at::fills_the_bands(yard);
    yard.answer("Flows", &flows());
    yard
}

#[cfg(unix)]
mod near {
    use super::*;
    use crate::model::{NoticeAct, Undo};
    use crate::setup::standin;
    use crate::window::commands::Id;
    use std::path::Path;

    fn depot(name: &str, path: &Path, kind: &str, base: &str) -> Value {
        json!({"name": name, "path": path, "kind": kind, "base": base})
    }

    /// `web`, a repository, and `notes`, a plain folder, of the home in `dir`.
    fn listed(dir: &Path) -> [Value; 2] {
        let home = dir.join("home");
        let [notes, web] = ["notes", "web"].map(|name| home.join(name));
        std::fs::create_dir_all(&notes).unwrap();
        std::fs::create_dir_all(&web).unwrap();
        let mut web = depot("web", &web, "git", "main");
        web["test"] = json!("make check");
        [depot("notes", &notes, "dir", ""), web]
    }

    /// The page of a yard of this machine, whose yardr lists `depots`.
    fn on_depots<'a>(
        yard: &Yard,
        dir: &Path,
        depots: &Value,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Footplate>, PathBuf, &'a mut VisualTestContext) {
        let (view, cx) = opened(yard, &["Shall I land it?"], cx);
        cx.simulate_resize(gpui::size(px(1280.), px(860.)));
        let (means, program, _) = stand_in_means(dir, false);
        standin::answers(&program, "doctor", 0, &standin::doctor_ready());
        standin::answers(&program, "status", 0, &standin::status(true, false));
        standin::answers(&program, "depot-list", 0, depots);
        view.update(cx, |v, cx| {
            v.means = means;
            v.refresh_switch(cx);
        });
        wait(cx, "the switch and the providers", |cx| {
            settled(&view, cx)
                && providers_of(&view, cx).is_some()
                && routes_of(&view, cx).is_some()
                && view.read_with(cx, |v, _| v.switch_status.is_some())
        });
        click_on(cx, "agents tile");
        click_on(cx, "agents entry depots");
        wait(cx, "the depots", |cx| {
            view.read_with(cx, |v, _| v.depots.read.is_some())
        });
        (view, program, cx)
    }

    /// The calls of `yardr depot` but its lists, each without its last words,
    /// which say the yard and who asks.
    fn asked(program: &Path) -> Vec<String> {
        (standin::calls(program).into_iter())
            .filter(|call| call.starts_with("[depot]") && !call.starts_with("[depot] [list]"))
            .map(|call| call.replace(" [--json]", "").replace(" [--actor=jo]", ""))
            .collect()
    }

    fn lists(program: &Path) -> usize {
        (standin::calls(program).iter())
            .filter(|call| call.starts_with("[depot] [list]"))
            .count()
    }

    fn typed_in(
        view: &Entity<Footplate>,
        cx: &mut VisualTestContext,
        field: fn(&crate::window::depots::DepotForm) -> &Entity<InputState>,
    ) -> String {
        view.read_with(cx, |v, cx| {
            field(v.depots.form.as_ref().unwrap())
                .read(cx)
                .value()
                .to_string()
        })
    }

    fn form_said(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
        view.read_with(cx, |v, _| v.depots.form.as_ref()?.said.clone())
    }

    fn stands(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> bool {
        view.read_with(cx, |v, _| v.depots.form.is_some())
    }

    fn fill(cx: &mut VisualTestContext, field: &str, words: &str) {
        click_on(cx, field);
        cx.simulate_keystrokes("secondary-a");
        cx.simulate_input(words);
        cx.run_until_parked();
    }

    fn act(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<NoticeAct> {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.act.clone())
    }

    /// A row for each depot with its folder from the person's home, its base
    /// and the flow it follows. The keys walk them, and Remove… asks first,
    /// saying what goes and what stays; a refusal is said at the row, and a
    /// depot that went leaves its files.
    #[gpui::test]
    fn the_depots_stand_in_rows_and_one_is_removed_after_a_question(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let both = listed(dir.path());
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!(both), cx);
        assert_eq!(measured_text("depot web folder").0, "~/web");
        assert_eq!(measured_text("depot web base").0, "main");
        assert_eq!(measured_text("depot web flow").0, "default");
        assert_eq!(measured_text("depot notes base").0, "None");
        assert_eq!(measured_text("depot notes flow").0, "None");
        assert_eq!(
            view.read_with(cx, |v, _| v.depots_words(v.model.as_ref().unwrap())),
            Some("2 depots".to_string())
        );

        cx.simulate_keystrokes("down down");
        assert_eq!(
            view.read_with(cx, |v, _| v.agents_band.clone()).as_deref(),
            Some("web")
        );
        cx.simulate_keystrokes("secondary-backspace");
        assert!(drawn(cx, "depot web confirm"));
        cx.simulate_keystrokes("escape");
        assert!(!drawn(cx, "depot web confirm"));
        assert!(
            asked(&program).is_empty(),
            "nothing is asked of the yard yet"
        );

        // The menu's Remove… asks the same, and the yard says why not.
        click_on(cx, "depot web dots");
        assert!(drawn(cx, "depot web menu edit"));
        click_on(cx, "depot web menu remove");
        let why = "depot web: 2 beads are in it";
        standin::answers(&program, "depot-rm", 1, &json!({"error": why}));
        click_on(cx, "depot web confirm remove");
        wait(cx, "the refusal", |cx| {
            view.read_with(cx, |v, _| v.depots.failed.is_some())
        });
        assert_eq!(
            view.read_with(cx, |v, _| v.depots.failed.clone()),
            Some(("web".to_string(), "Not removed", why.to_string()))
        );
        assert_eq!(measured_text("depot web under").0, "Not removed");
        cx.simulate_keystrokes("escape");
        assert!(view.read_with(cx, |v, _| v.depots.failed.is_none() && v.agents_shown()));

        standin::answers(
            &program,
            "depot-rm",
            0,
            &json!({"depot": "web", "routes": 0, "flow_pointers": []}),
        );
        standin::answers(&program, "depot-list", 0, &json!([both[0]]));
        cx.simulate_keystrokes("secondary-backspace");
        cx.simulate_keystrokes("enter");
        wait(cx, "that it went", |cx| !drawn(cx, "depot web"));
        assert_eq!(notice(&view, cx), "web removed. Its files stay in ~/web");
        assert!(dir.path().join("home/web").is_dir());
        assert_eq!(asked(&program), ["[depot] [rm] [--] [web]"; 2]);
    }

    /// A list that cannot be read says why, with the way to read it again;
    /// one that is empty has the way to the first depot. A depot that another
    /// adds is listed by the yard's event, and nothing is read without one.
    #[gpui::test]
    fn the_list_is_read_again_when_the_yard_says_so(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!([]), cx);
        assert!(drawn(cx, "depots none") && drawn(cx, "depots add first"));
        let before = lists(&program);
        click_on(cx, "agents entry connection");
        click_on(cx, "agents entry depots");
        cx.run_until_parked();
        assert_eq!(lists(&program), before);

        standin::answers(&program, "depot-list", 0, &json!(listed(dir.path())));
        yard.emit(
            r#"{"seq": 21, "kind": "depot_updated", "actor": "ana", "at": "2026-10-08T09:30:00Z", "data": {"depot": "web"}}"#,
        );
        wait(cx, "the depot another added", |cx| drawn(cx, "depot web"));

        standin::answers(
            &program,
            "depot-list",
            1,
            &json!({"error": "the store is locked"}),
        );
        view.update(cx, |v, cx| {
            v.depots.at = None;
            cx.notify();
        });
        wait(cx, "why not", |cx| drawn(cx, "depots said"));
        assert!(drawn(cx, "depot web"), "what was read stays in view");
        standin::answers(&program, "depot-list", 0, &json!(listed(dir.path())));
        click_on(cx, "depots again");
        wait(cx, "the depots again", |cx| !drawn(cx, "depots said"));
    }

    /// A folder becomes a depot: its name follows the folder until another is
    /// typed, one the yard has is refused before yardr is asked, and the
    /// depot gets the flow and agents of the harness that is picked.
    #[gpui::test]
    fn a_folder_is_added_with_its_flow(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let both = listed(dir.path());
        let essays = dir.path().join("home/My Essays");
        std::fs::create_dir_all(&essays).unwrap();
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!(both), cx);
        cx.simulate_keystrokes("n");
        assert!(stands(&view, cx) && drawn(cx, "depot form"));
        cx.simulate_keystrokes("enter");
        assert_eq!(
            form_said(&view, cx).as_deref(),
            Some("Choose the folder the work is in.")
        );
        cx.simulate_input("~/web");
        assert_eq!(typed_in(&view, cx, |form| &form.name), "web");
        cx.simulate_keystrokes("enter");
        assert_eq!(
            form_said(&view, cx).as_deref(),
            Some("This yard has a depot called web already.")
        );
        assert!(asked(&program).is_empty());

        view.update(cx, |v, cx| v.depot_folder_is(&essays, cx));
        cx.run_until_parked();
        assert_eq!(typed_in(&view, cx, |form| &form.folder), "~/My Essays");
        assert_eq!(typed_in(&view, cx, |form| &form.name), "my-essays");
        wait(cx, "that it is no repository", |cx| {
            drawn(cx, "depot base plain")
        });
        fill(cx, "depot name", "essays");
        view.update(cx, |v, cx| v.depot_folder_is(&essays, cx));
        cx.run_until_parked();
        assert_eq!(typed_in(&view, cx, |form| &form.name), "essays");

        let made = depot("essays", &essays, "dir", "");
        standin::answers(&program, "depot-add", 0, &made);
        standin::answers(&program, "depot-init", 0, &json!({"result": {}}));
        standin::answers(&program, "depot-list.2", 0, &json!(both));
        standin::answers(&program, "depot-list", 0, &json!([both[0], both[1], made]));
        click_on(cx, "depot save");
        wait(cx, "the depot", |cx| drawn(cx, "depot essays"));
        assert!(!stands(&view, cx));
        assert_eq!(notice(&view, cx), "essays added");
        let calls = asked(&program);
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert_eq!(
            calls[0],
            format!("[depot] [add] [--] [essays] [{}]", essays.display())
        );
        assert!(calls[1].starts_with("[depot] [init]"), "{}", calls[1]);
    }

    /// With Nobody Yet a depot is added alone. One whose flow could not be
    /// set up stands, and the window says what is missing.
    #[gpui::test]
    fn a_depot_stands_where_its_work_could_not_be_set_up(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let [notes, web] = listed(dir.path());
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!([web]), cx);
        standin::answers(&program, "depot-add", 0, &notes);
        standin::answers(
            &program,
            "depot-init",
            1,
            &json!({"error": "the pack is not here"}),
        );
        cx.simulate_keystrokes("n");
        cx.simulate_input("~/notes");
        cx.simulate_keystrokes("enter");
        wait(cx, "what came of it", |cx| !notice(&view, cx).is_empty());
        assert_eq!(
            notice(&view, cx),
            "notes is added, but its work is not set up: the pack is not here"
        );
        assert!(!stands(&view, cx));

        cx.simulate_keystrokes("escape n");
        cx.simulate_input("~/notes");
        view.update(cx, |v, _| {
            v.depots.form.as_mut().unwrap().chosen = Some("-".to_string())
        });
        let before = asked(&program).len();
        cx.simulate_keystrokes("enter");
        wait(cx, "the depot alone", |cx| {
            notice(&view, cx) == "notes added"
        });
        assert_eq!(asked(&program).len(), before + 1);
    }

    /// A repository is cloned by its address, which names it. One that cannot
    /// be cloned leaves the form as it was typed, with why; and a clone that
    /// is under way goes on where the form is shut.
    #[gpui::test]
    fn a_repository_is_cloned_by_its_address(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let both = listed(dir.path());
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!(both), cx);
        click_on(cx, "depots add");
        click_on(cx, "depot way clone");
        assert!(!drawn(cx, "depot base") && !drawn(cx, "depot choose"));
        cx.simulate_input("https://example.org/acme/Shop.git");
        assert_eq!(typed_in(&view, cx, |form| &form.name), "shop");
        standin::answers(
            &program,
            "depot-add",
            1,
            &json!({"error": "no such repository"}),
        );
        cx.simulate_keystrokes("enter");
        wait(cx, "the refusal", |cx| form_said(&view, cx).is_some());
        assert_eq!(form_said(&view, cx).as_deref(), Some("no such repository"));
        assert_eq!(
            typed_in(&view, cx, |form| &form.url),
            "https://example.org/acme/Shop.git"
        );
        assert_eq!(
            asked(&program),
            ["[depot] [add] [--clone=https://example.org/acme/Shop.git] [--test=] [--] [shop]"]
        );

        let shop = depot("shop", &dir.path().join("shop"), "git", "origin/main");
        standin::answers(&program, "depot-add", 0, &shop);
        standin::answers(&program, "depot-init", 0, &json!({"result": {}}));
        view.update_in(cx, |v, window, cx| {
            v.save_depot(window, cx);
            v.leave_depot_form(cx);
        });
        assert!(!view.read_with(cx, |v, _| v.adds_depots()));
        wait(cx, "the clone", |cx| notice(&view, cx) == "shop added");
        assert!(view.read_with(cx, |v, _| v.adds_depots()));
    }

    /// Edit… changes the record whole and points the flow, over the depot as
    /// it was read, and what it was comes back once.
    #[gpui::test]
    fn an_edit_is_saved_and_taken_back_once(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let [notes, web] = listed(dir.path());
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!([notes, web]), cx);
        standin::answers(
            &program,
            "flow-list",
            0,
            &json!([{"name": "default", "source": "store"}, {"name": "slow", "source": "store"}]),
        );
        standin::answers(
            &program,
            "flow-show",
            0,
            &json!([{"type": "", "source": {"kind": "store"}, "flow": {"name": "default"}}]),
        );
        standin::answers(&program, "depot-show", 0, &web);
        cx.simulate_keystrokes("down down");
        assert_eq!(
            view.read_with(cx, |v, _| v.acted_depot()).as_deref(),
            Some("web")
        );
        cx.simulate_keystrokes("enter");
        assert!(stands(&view, cx));
        wait(cx, "what it is pointed at", |cx| {
            view.read_with(cx, |v, _| {
                let form = v.depots.form.as_ref();
                form.is_some_and(|form| !form.busy)
            }) && drawn(cx, "depot pick")
        });
        cx.run_until_parked();
        assert!(!drawn(cx, "depot name") && !drawn(cx, "depot ways"));
        assert_eq!(typed_in(&view, cx, |form| &form.test), "make check");
        fill(cx, "depot test", "make test");
        let mut saved = web.clone();
        saved["test"] = json!("make test");
        standin::answers(&program, "depot-add", 0, &saved);
        standin::answers(&program, "depot-list", 0, &json!([notes, saved]));
        wait(cx, "that it was saved", |cx| {
            click_on(cx, "depot save");
            !stands(&view, cx)
        });
        assert_eq!(notice(&view, cx), "web saved");
        assert_eq!(act(&view, cx), Some(NoticeAct::Undo(Undo::Depot)));
        let path = dir.path().join("home/web").display().to_string();
        let put = |test: &str| {
            format!("[depot] [add] [--kind=git] [--base=main] [--test={test}] [--] [web] [{path}]")
        };
        assert!(asked(&program).contains(&put("make test")));
        wait(cx, "the depot as it is", |cx| {
            view.read_with(cx, |v, _| {
                let read = v.depots.read.as_ref().unwrap();
                read[1].test == "make test" && v.depots.undo.is_some()
            })
        });
        assert_eq!(
            cx.update(|window, cx| view.read(cx).undo_stands(window, cx)),
            Some("Depot Change")
        );

        standin::answers(&program, "depot-show", 0, &saved);
        standin::answers(&program, "depot-add", 0, &web);
        standin::answers(&program, "depot-list", 0, &json!([notes, web]));
        cx.simulate_keystrokes("secondary-z");
        wait(cx, "that it is back", |cx| {
            notice(&view, cx) == "web is as it was"
        });
        assert!(asked(&program).contains(&put("make check")));
        let calls = asked(&program).len();
        cx.simulate_keystrokes("secondary-z");
        cx.run_until_parked();
        assert_eq!(asked(&program).len(), calls, "it comes back once");
    }

    /// A depot that another changed since it was opened is not written over,
    /// by a save or by an undo, and the words stay in the form.
    #[gpui::test]
    fn a_depot_that_changed_meanwhile_is_not_written_over(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let [notes, web] = listed(dir.path());
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!([notes, web]), cx);
        standin::answers(&program, "flow-list", 0, &json!([]));
        standin::answers(&program, "flow-show", 0, &json!([]));
        let mut other = web.clone();
        other["base"] = json!("next");
        standin::answers(&program, "depot-show", 0, &other);
        view.update_in(cx, |v, window, cx| v.edit_depot("web", window, cx));
        fill(cx, "depot test", "make test");
        wait(cx, "the refusal", |cx| {
            click_on(cx, "depot save");
            form_said(&view, cx).is_some()
        });
        let said = form_said(&view, cx).unwrap();
        assert!(said.contains("web was changed since"), "{said}");
        assert_eq!(typed_in(&view, cx, |form| &form.test), "make test");
        assert!(!asked(&program).iter().any(|call| call.contains("[add]")));
        assert_eq!(view.read_with(cx, |v, _| v.depots.undo.clone()), None);
    }

    /// Lines has a + at the head of its depots, over the counts of the rows,
    /// and `n`: the form stands over Lines, and the depot it makes opens there
    /// with its row in view, also where nothing is under way in it.
    #[gpui::test]
    fn a_depot_is_added_from_lines_and_opens_there(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let both = listed(dir.path());
        let essays = dir.path().join("home/essays");
        std::fs::create_dir_all(&essays).unwrap();
        let (view, program, cx) = on_depots(&yard, dir.path(), &json!(both), cx);
        click_on(cx, "rail timetable");
        wait(cx, "Lines", |cx| drawn(cx, "row arrivals"));
        assert!(!view.read_with(cx, |v, _| v.agents_shown()));
        let (head, plus) = (
            bounds_of(cx, "section Depots"),
            bounds_of(cx, "lines add depot"),
        );
        assert!(
            (head.center().y - plus.center().y).abs() <= px(1.),
            "{head:?} {plus:?}"
        );

        cx.simulate_keystrokes("n");
        assert!(stands(&view, cx));
        cx.simulate_keystrokes("escape");
        assert!(!stands(&view, cx));
        click_on(cx, "lines add depot");
        assert!(stands(&view, cx) && !view.read_with(cx, |v, _| v.agents_shown()));
        // The list is held to as on the page: it is read for the form too.
        cx.simulate_input("~/web");
        cx.simulate_keystrokes("enter");
        assert_eq!(
            form_said(&view, cx).as_deref(),
            Some("This yard has a depot called web already.")
        );
        fill(cx, "depot folder", "~/essays");
        assert_eq!(typed_in(&view, cx, |form| &form.name), "essays");
        standin::answers(
            &program,
            "depot-add",
            0,
            &depot("essays", &essays, "dir", ""),
        );
        standin::answers(&program, "depot-init", 0, &json!({}));
        let mut told: Value = serde_json::from_str(&flows()).unwrap();
        told["result"]["depots"].as_array_mut().unwrap().push(
            json!({"name": "essays", "kind": "dir", "travelling": 0, "flows": [],
                "elsewhere": []}),
        );
        yard.answer("Flows", &told.to_string());
        assert!(!drawn(cx, "row essays"));
        click_on(cx, "depot save");
        wait(cx, "its page", |cx| {
            !stands(&view, cx) && drawn(cx, "flow head essays") && drawn(cx, "row essays")
        });
        assert_eq!(notice(&view, cx), "essays added");
        assert!(drawn(cx, "first line"), "its first line is one press away");
    }

    /// The key and the + are of the list of depots alone: another place, and
    /// Build, which has no list, let the key by.
    #[gpui::test]
    fn the_key_that_adds_a_depot_is_of_the_places_that_list_them(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let (view, _, cx) = on_depots(&yard, dir.path(), &json!(listed(dir.path())), cx);
        for place in ["rail decisions", "pages tile"] {
            click_on(cx, place);
            cx.simulate_keystrokes("n");
            assert!(!stands(&view, cx), "{place}");
        }
        click_on(cx, "rail timetable");
        view.update_in(cx, |v, window, cx| {
            let flow = Selected::Flow("web".into(), "default".into(), String::new());
            v.select(flow, window, cx);
            v.set_flow_view(crate::model::FlowView::Build, cx);
        });
        cx.run_until_parked();
        assert!(!drawn(cx, "lines add depot"));
        cx.simulate_keystrokes("n");
        assert!(!stands(&view, cx), "in Build");
    }

    /// Add Depot… in the Yard menu leads to the page and opens the form; it
    /// rests while the form stands, and while the yard is away.
    #[gpui::test]
    fn the_yard_menu_adds_a_depot_from_anywhere(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let yard = a_yard_with_depots(Yard::start());
        let (view, _, cx) = on_depots(&yard, dir.path(), &json!(listed(dir.path())), cx);
        let can = |cx: &mut VisualTestContext| {
            view.update_in(cx, |v, window, cx| v.can(Id::YardNewDepot, window, cx))
        };
        click_on(cx, "rail chat");
        assert!(can(cx));
        cx.dispatch_action(YardNewDepot);
        cx.run_until_parked();
        assert!(stands(&view, cx) && view.read_with(cx, |v, _| v.depots_shown()));
        assert!(!can(cx));
        cx.simulate_keystrokes("escape");
        assert!(!stands(&view, cx) && view.read_with(cx, |v, _| v.depots_shown()));
        view.update(cx, |v, cx| {
            v.told(
                session::Update::Down("the yard went away".into(), "away"),
                cx,
            )
        });
        assert!(!can(cx));
    }
}

/// A yard at an address says which depots it has, and changes none from here:
/// its yardmaster is asked for one, in words the person sends.
#[gpui::test]
fn a_yard_at_an_address_is_asked_for_a_depot_by_mail(cx: &mut TestAppContext) {
    let yard = a_yard_with_depots(Yard::start_tcp());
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
    click_on(cx, "agents tile");
    click_on(cx, "agents entry depots");
    assert!(drawn(cx, "depot web") && drawn(cx, "depots far"));
    assert_eq!(measured_text("depot notes kind").0, "Folder");
    assert!(!drawn(cx, "depot web dots") && !drawn(cx, "depots add"));
    cx.simulate_keystrokes("n");
    assert!(view.read_with(cx, |v, _| v.depots.form.is_none()));
    click_on(cx, "depots ask");
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()),
        Some(Selected::Conversation("yardmaster".to_string()))
    );
    assert_eq!(typed(&view, cx), crate::model::DEPOT_WANTED);

    // The + in Lines asks the same, and there is no line to make from here.
    view.update(cx, |v, cx| v.set_line(String::new(), cx));
    click_on(cx, "rail timetable");
    wait(cx, "Lines", |cx| drawn(cx, "lines add depot"));
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Line("web".into()), window, cx)
    });
    cx.run_until_parked();
    assert!(!drawn(cx, "depot new line"));
    cx.simulate_keystrokes("n");
    assert!(view.read_with(cx, |v, _| v.depots.form.is_none()));
    click_on(cx, "lines add depot");
    assert_eq!(typed(&view, cx), crate::model::DEPOT_WANTED);
    assert!(yard.asked("Mail").is_empty());
}
