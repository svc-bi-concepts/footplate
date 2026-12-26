//! Window tests against a real yardr: a bead moved and a line edited in the
//! window, and read back from the yard by its own yardr. They are ignored:
//! `scripts/live-yard.sh` makes the throwaway yards, one or two for each test,
//! and runs them with an environment that leads to no other yard. Nothing is
//! scripted here, so a test takes its yard as the script left it and says what
//! it reads as after each act.

use super::*;
use std::path::Path;
use std::process::Command;

/// The operator of every throwaway yard, whom the script makes: no person of
/// a real yard, so that the script can look for the name in one.
const OPERATOR: &str = "live-yard";

/// One throwaway yard: its home, and the yardr that serves it.
struct Live {
    name: &'static str,
    home: PathBuf,
    yardr: PathBuf,
}

impl Live {
    /// The yard the script made under `name`.
    fn named(name: &'static str) -> Live {
        let var = |name: &str| PathBuf::from(std::env::var_os(name).expect(name));
        assert!(
            std::env::vars_os().all(|(name, _)| !name.to_string_lossy().starts_with("YARDR_")),
            "run scripts/live-yard.sh: a YARDR_ variable leads to another yard"
        );
        let home = var("FOOTPLATE_LIVE_YARDS").join(name);
        assert!(home.join("yard.sock").exists(), "no yard at {home:?}");
        Live {
            name,
            home,
            yardr: var("FOOTPLATE_REAL_YARDR"),
        }
    }

    fn socket(&self) -> PathBuf {
        self.home.join("yard.sock")
    }

    /// What yardr answers in this yard, past the window: how a test reads
    /// what an act came to, and how someone else changes the yard.
    fn yardr(&self, words: &[&str]) -> Value {
        let ran = Command::new(&self.yardr)
            .arg("--home")
            .arg(&self.home)
            .args(["--actor", OPERATOR, "--json"])
            .args(words)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stdout);
        assert!(ran.status.success(), "yardr {words:?}: {said}");
        serde_json::from_str(&said).unwrap_or_default()
    }

    /// Someone else's change: the flow `name` set to `rules`.
    fn set_flow(&self, name: &str, rules: &str) {
        let file = self.home.with_file_name(format!("{}.flow", self.name));
        std::fs::write(&file, rules).unwrap();
        self.yardr(&["flow", "set", name, "-f", file.to_str().unwrap()]);
    }

    fn flow(&self, name: &str) -> Value {
        self.yardr(&["flow", "show", name])["flow"].clone()
    }

    fn stages(&self, name: &str) -> Vec<String> {
        serde_json::from_value(self.flow(name)["stages"].clone()).unwrap()
    }

    /// The names of the yard's flows.
    fn flows(&self) -> Vec<String> {
        let flows = self.yardr(&["flow", "list"]);
        let name = |flow: &Value| flow["name"].as_str().unwrap().to_string();
        flows.as_array().unwrap().iter().map(name).collect()
    }

    /// Each route's stage and group, whatever its id.
    fn routes(&self) -> Vec<(String, String)> {
        let routes = self.yardr(&["route", "list"]);
        let mut routes: Vec<_> = (routes.as_array().unwrap().iter())
            .map(|route| {
                let word = |key: &str| route[key].as_str().unwrap().to_string();
                (word("stage"), word("group"))
            })
            .collect();
        routes.sort();
        routes
    }

    fn bead(&self, id: &str) -> Value {
        self.yardr(&["bead", "show", id])
    }

    fn stage_of(&self, id: &str) -> String {
        self.bead(id)["stage"].as_str().unwrap().to_string()
    }

    /// The open beads and where each stands.
    fn beads(&self) -> Vec<(String, String)> {
        let beads = self.yardr(&["bead", "list"]);
        let mut beads: Vec<_> = (beads.as_array().unwrap().iter())
            .map(|bead| {
                let word = |key: &str| bead[key].as_str().unwrap().to_string();
                (word("id"), word("stage"))
            })
            .collect();
        beads.sort();
        beads
    }

    /// The whole of what these tests can change: its beads with their
    /// revisions, its flows and its routes with their ids.
    fn whole(&self) -> Value {
        let flows = self.flows();
        json!({
            "beads": self.yardr(&["bead", "list", "--all"]),
            "flows": flows.iter().map(|name| self.yardr(&["flow", "show", name])).collect::<Vec<_>>(),
            "routes": self.yardr(&["route", "list"]),
            "depots": self.yardr(&["depot", "list"]),
        })
    }
}

/// The window with `yards` in its list, on the first of them, as its operator.
fn on_yards<'a>(
    yards: &[&Live],
    dir: &Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let file = dir.join("footplate/settings.json");
    Settings {
        yards: (yards.iter())
            .map(|yard| settings::Yard::near(yard.name, yard.socket().to_str().unwrap()))
            .collect(),
        open: yards[0].name.to_string(),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let env = Env {
        socket: yards[0].socket(),
        ..Env::default()
    };
    let (view, cx) = opened_at(env, &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let program = yards[0].yardr.clone();
    view.update(cx, |v, _| {
        // The window looks for no yardr of the machine's: it is given this.
        v.means.yardr = Arc::new(move || Ok((program.clone(), None)));
        v.switch_path = std::env::var_os("PATH");
    });
    shows(&view, yards[0], cx);
    (view, cx)
}

/// Waits until the window shows `yard`, read, with its yardr at hand.
fn shows(view: &Entity<Footplate>, yard: &Live, cx: &mut VisualTestContext) {
    wait(cx, yard.name, |cx| {
        view.update(cx, |v, cx| {
            if v.switch_program.is_none() {
                v.refresh_switch(cx);
            }
            v.yard == yard.name
                && v.switch_yardr()
                    .is_some_and(|yardr| yardr.home.as_ref() == Some(&yard.home))
                && (v.model.as_ref()).is_some_and(|m| {
                    m.is_operator()
                        && !m.depots().is_empty()
                        && m.routes().is_some()
                        && m.groups().is_some()
                })
        })
    });
}

/// Opens the line `works` of the depot `rows` in Build, where a yard that was
/// left in Build is already.
fn in_build(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    to_timetable(view, cx);
    let row = Selected::Flow("rows".into(), "works".into(), String::new());
    view.update_in(cx, |v, window, cx| v.select(row, window, cx));
    wait(cx, "the flow", |cx| {
        drawn(cx, "edit line") || drawn(cx, "build name")
    });
    if drawn(cx, "edit line") {
        click_on(cx, "edit line");
    }
    line_read(view, "review", cx);
}

/// Waits until Build has the line read with `stage` in it and may write.
fn line_read(view: &Entity<Footplate>, stage: &str, cx: &mut VisualTestContext) {
    wait(cx, &format!("the line with {stage}"), |cx| {
        drawn(cx, &format!("build stage {stage}")) && view.read_with(cx, |v, _| !v.line_held())
    });
}

/// Opens the name of `stage`, or with none the line's, and types `name`. The
/// stage may be picked already, also from another yard with the same line.
fn name_it(view: &Entity<Footplate>, stage: Option<&str>, name: &str, cx: &mut VisualTestContext) {
    match stage {
        Some(stage) => {
            let picked = view.read_with(cx, |v, _| Some(v.build_pick.as_ref()?.stage.clone()));
            if picked.as_deref() != Some(stage) {
                click_on(cx, &format!("build stage {stage}"));
            }
            click_on(cx, "build rename");
        }
        None => click_on(cx, "build rename line"),
    }
    wait(cx, "the field", |cx| drawn(cx, "build rename field"));
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(name);
    cx.run_until_parked();
}

/// Waits for the notice `said`, which is no fault unless `fault`.
fn told(view: &Entity<Footplate>, said: &str, fault: bool, cx: &mut VisualTestContext) {
    let mut last = String::new();
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        cx.run_until_parked();
        let (text, is) = view.read_with(cx, |v, _| {
            let notice = &v.model.as_ref().unwrap().notice;
            (notice.text.clone(), notice.fault)
        });
        if text == said {
            assert_eq!(is, fault, "{said}");
            return;
        }
        last = text;
        thread::sleep(Duration::from_millis(5));
    }
    panic!("the window said {last:?}, not {said:?}");
}

/// What the name's field says of a name that was refused.
fn refused_at_the_field(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> (String, Option<String>) {
    wait(cx, "the refusal", |cx| drawn(cx, "build rename refused"));
    view.read_with(cx, |v, cx| {
        let open = v.build_rename.as_ref().expect("the field stands");
        (open.field.read(cx).value().to_string(), open.said.clone())
    })
}

fn undo(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.take_back(window, cx));
}

/// Whether the yard takes the line whole (v0.26.0), so that what changes of its
/// stages waits for one save.
fn takes_whole(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |v, _| {
        let flow = v.model.as_ref().unwrap().flow_as_read("rows", "");
        crate::line_draft::saves_whole(flow.expect("the line is read"))
    })
}

/// Opens the review of the changes that wait and presses its Save.
fn save_whole(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    unlock_as(view, cx, true, true);
    click_on(cx, "build draft review");
    wait(cx, "the review", |cx| drawn(cx, "build line sheet go"));
    click_on(cx, "build line sheet go");
}

/// Waits until a save went and nothing waits any more.
fn saved_whole(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    told(view, "Saved. In force for rows now.", false, cx);
    wait(cx, "no change that waits", |cx| {
        !drawn(cx, "build draft") && view.read_with(cx, |v, _| !v.line_held())
    });
}

/// Opens the page of `bead` and waits for its moves.
fn on_page(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) {
    to_timetable(view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Bead(bead.into()), window, cx)
    });
    wait(cx, "the moves", |cx| {
        drawn(cx, &format!("waiting move {bead} 1"))
    });
}

/// The bead's first move is made by a press on its page, and the yard has the
/// bead there. The same move from the revision it was offered at is refused
/// then, by the client and in the window, and changes nothing.
#[gpui::test]
#[ignore = "needs a throwaway yard: scripts/live-yard.sh runs it"]
fn live_a_bead_moves_to_an_offered_stage_and_not_from_an_old_revision(cx: &mut TestAppContext) {
    let yard = Live::named("moved");
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = on_yards(&[&yard], dir.path(), cx);
    assert_eq!(yard.stage_of("works-sort"), "sort");
    on_page(&view, "works-sort", cx);
    let offered = |bead: &str, cx: &mut VisualTestContext| {
        view.update(cx, |v, _| {
            let model = v.model.as_mut().unwrap();
            model.choose_move(bead, 1);
            model.move_to_make(bead).expect("the move offered first")
        })
    };
    let (how, revision) = offered("works-sort", cx);
    assert_eq!(how.to, "review");
    click_on(cx, "waiting move works-sort 1");
    wait(cx, "the bead at review", |_| {
        yard.stage_of("works-sort") == "review"
    });

    let moved = yard.bead("works-sort");
    let refused = Client::new(yard.socket())
        .move_bead("works-sort", &how, "", &revision, OPERATOR)
        .expect_err("a move from an old revision");
    // For its revision, and not since review offers no such move.
    let refused = refused.to_string();
    assert!(refused.contains(&revision), "{refused}");
    assert_eq!(yard.bead("works-sort"), moved);

    // The window's own: the bead changes after its moves were read, and the
    // press comes before the window hears of it.
    on_page(&view, "works-late", cx);
    offered("works-late", cx);
    yard.yardr(&["bead", "update", "works-late", "--title", "Changed since"]);
    let changed = yard.bead("works-late");
    view.update(cx, |v, cx| v.make_picked_move("works-late".into(), cx));
    wait(cx, "the refusal", |cx| {
        drawn(cx, "waiting refused works-late")
    });
    let said = view.read_with(cx, |v, _| v.refused[&("works-late".to_string(), 0)].clone());
    assert!(said.contains("revision"), "{said}");
    assert_eq!(yard.bead("works-late"), changed);
    assert_eq!(yard.stage_of("works-late"), "sort");
}

/// A stage and the line itself are renamed, a stage is added and another
/// deleted, and each is taken back: the yard's flow and routes read as the
/// window says after each, and every bead stands where it stood. A name that
/// would leave a bead behind is not given.
#[gpui::test]
#[ignore = "needs a throwaway yard: scripts/live-yard.sh runs it"]
fn live_a_line_is_edited_and_taken_back_with_its_beads_in_it(cx: &mut TestAppContext) {
    let yard = Live::named("edited");
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = on_yards(&[&yard], dir.path(), cx);
    in_build(&view, cx);
    let beads = yard.beads();

    // A bead stands at sort, so its stage keeps its name.
    let whole = yard.whole();
    name_it(&view, Some("sort"), "sift", cx);
    assert!(drawn(cx, "build rename held"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(yard.whole(), whole);
    click_on(cx, "build rename cancel");
    click_on(cx, "build stage review");

    if takes_whole(&view, cx) {
        edited_and_saved_whole(&view, &yard, cx);
    } else {
        edited_at_once(&view, &yard, cx);
    }
    // Two saves leave the texts as they were and a new digest.
    let (flow, routes) = (yard.flow("works"), yard.routes());
    let as_it_was = |cx: &mut VisualTestContext| {
        line_read(&view, "review", cx);
        assert_eq!(yard.flow("works"), flow);
        assert_eq!(yard.routes(), routes);
        assert_eq!(yard.beads(), beads);
        assert_eq!(yard.flows(), ["works"]);
    };
    let file = |name: &str| std::fs::read_to_string(yard.home.join("flows").join(name)).unwrap();

    name_it(&view, None, "house", cx);
    cx.simulate_keystrokes("enter");
    told(&view, "works renamed to house", false, cx);
    let mut house = flow.clone();
    house["name"] = json!("house");
    assert_eq!(yard.flow("house"), house);
    assert_eq!(yard.flows(), ["house"]);
    assert_eq!(file("house/review.md"), "Review it.\n");
    assert_eq!(
        (yard.routes(), yard.beads()),
        (routes.clone(), beads.clone())
    );
    line_read(&view, "review", cx);
    undo(&view, cx);
    told(&view, "house renamed to works", false, cx);
    as_it_was(cx);

    // A bead pinned to the line would be left with none: yardr keeps the old
    // flow, and what the rename had done by then is put back.
    yard.yardr(&["bead", "update", "works-new", "--meta", "flow=works"]);
    name_it(&view, None, "house", cx);
    cx.simulate_keystrokes("enter");
    let (typed, said) = refused_at_the_field(&view, cx);
    assert_eq!(typed, "house");
    let said = said.expect("why it was not renamed");
    assert!(said.contains("works-new"), "{said}");
    as_it_was(cx);
}

/// On a yard from before `PutDepotFlow` each change is written as it is made,
/// and its Undo takes it back.
fn edited_at_once(view: &Entity<Footplate>, yard: &Live, cx: &mut VisualTestContext) {
    let (flow, routes, beads) = (yard.flow("works"), yard.routes(), yard.beads());
    let as_it_was = |cx: &mut VisualTestContext| {
        line_read(view, "review", cx);
        assert_eq!(yard.flow("works"), flow);
        assert_eq!(yard.routes(), routes);
        assert_eq!(yard.beads(), beads);
        assert_eq!(yard.flows(), ["works"]);
    };
    name_it(view, Some("review"), "check", cx);
    cx.simulate_keystrokes("enter");
    told(view, "review renamed to check", false, cx);
    line_read(view, "check", cx);
    assert_eq!(yard.stages("works"), ["new", "sort", "check", "merged"]);
    assert_eq!(
        yard.flow("works")["transitions"],
        json!({"new": ["sort", "check"], "sort": ["check", "new"], "check": ["merged", "sort"]})
    );
    let hands = |stage: &str| (stage.to_string(), "hands".to_string());
    assert_eq!(yard.routes(), [hands("check"), hands("sort")]);
    let file = |name: &str| std::fs::read_to_string(yard.home.join("flows").join(name)).unwrap();
    assert_eq!(file("works/check.md"), "Review it.\n");
    assert_eq!(yard.beads(), beads);
    undo(view, cx);
    wait(cx, "the old name", |_| yard.routes() == routes);
    as_it_was(cx);

    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("sign-off");
    view.update(cx, |v, cx| {
        v.build_plus.as_mut().unwrap().fields.worker = "hands".into();
        cx.notify();
    });
    click_on(cx, "build naming add");
    line_read(view, "sign-off", cx);
    assert_eq!(
        yard.stages("works"),
        ["new", "sort", "sign-off", "review", "merged"]
    );
    assert_eq!(
        yard.routes(),
        [hands("review"), hands("sign-off"), hands("sort")]
    );
    assert_eq!(yard.beads(), beads);
    undo(view, cx);
    wait(cx, "the line without it", |_| yard.routes() == routes);
    as_it_was(cx);

    click_on(cx, "build stage review");
    click_on(cx, "build delete review");
    click_on(cx, "build confirm delete");
    told(view, "review deleted", false, cx);
    assert_eq!(yard.stages("works"), ["new", "sort", "merged"]);
    assert_eq!(yard.beads(), beads);
    undo(view, cx);
    wait(cx, "the stage again", |_| yard.flow("works") == flow);
    as_it_was(cx);
}

/// On one that takes the line whole nothing is written until its Save, which
/// writes all of it: the stages, their moves and texts, and the routes beside
/// them. A second save puts it back.
fn edited_and_saved_whole(view: &Entity<Footplate>, yard: &Live, cx: &mut VisualTestContext) {
    let (flow, routes, beads) = (yard.flow("works"), yard.routes(), yard.beads());
    let whole = yard.whole();
    name_it(view, Some("review"), "check", cx);
    cx.simulate_keystrokes("enter");
    line_read(view, "check", cx);
    click_on(cx, "build plus 1");
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    cx.simulate_input("sign-off");
    view.update(cx, |v, cx| {
        v.build_plus.as_mut().unwrap().fields.worker = "hands".into();
        cx.notify();
    });
    click_on(cx, "build naming add");
    line_read(view, "sign-off", cx);
    assert!(drawn(cx, "build draft says 2 changes, not saved"));
    assert_eq!(yard.whole(), whole);

    save_whole(view, cx);
    saved_whole(view, cx);
    assert_eq!(
        yard.stages("works"),
        ["new", "sort", "sign-off", "check", "merged"]
    );
    let hands = |stage: &str| (stage.to_string(), "hands".to_string());
    assert_eq!(
        yard.routes(),
        [hands("check"), hands("sign-off"), hands("sort")]
    );
    assert_eq!(yard.beads(), beads);
    let text = std::fs::read_to_string(yard.home.join("flows/works/check.md")).unwrap();
    assert_eq!(text, "Review it.\n");

    name_it(view, Some("check"), "review", cx);
    cx.simulate_keystrokes("enter");
    line_read(view, "review", cx);
    click_on(cx, "build stage sign-off");
    click_on(cx, "build delete sign-off");
    click_on(cx, "build confirm delete");
    wait(cx, "the stage gone", |cx| {
        !drawn(cx, "build stage sign-off")
    });
    save_whole(view, cx);
    saved_whole(view, cx);
    assert_eq!(yard.stages("works"), ["new", "sort", "review", "merged"]);
    assert_eq!(yard.flow("works")["transitions"], flow["transitions"]);
    // A stage's route stays as the stage goes, as on every yard.
    let mut stays = routes;
    stays.push(hands("sign-off"));
    stays.sort();
    assert_eq!(yard.routes(), stays);
    assert_eq!(yard.beads(), beads);
}

/// What someone else changed in a line a moment ago, before the window hears
/// of it, is not written over by a rename or an undo, nor is a flow made under
/// the name a line was to have. Once heard of, it stays in the next edit.
#[gpui::test]
#[ignore = "needs a throwaway yard: scripts/live-yard.sh runs it"]
fn live_an_edit_writes_over_nobody_else_s(cx: &mut TestAppContext) {
    let yard = Live::named("raced");
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = on_yards(&[&yard], dir.path(), cx);
    in_build(&view, cx);

    if takes_whole(&view, cx) {
        raced_and_saved_whole(&view, &yard, cx);
    } else {
        raced_at_once(&view, &yard, cx);
    }

    name_it(&view, None, "house", cx);
    yard.set_flow("house", "new -> let\nlet terminal\n");
    let theirs = yard.whole();
    view.update_in(cx, |v, window, cx| v.build_take_name(window, cx));
    let (_, said) = refused_at_the_field(&view, cx);
    assert_eq!(
        said.as_deref(),
        Some("Not renamed: there is already a flow called house.")
    );
    assert_eq!(yard.whole(), theirs);
}

fn raced_at_once(view: &Entity<Footplate>, yard: &Live, cx: &mut VisualTestContext) {
    name_it(view, Some("review"), "check", cx);
    yard.set_flow(
        "works",
        "new -> sort | review\nsort -> review | new\nreview -> audit | sort\n\
         audit -> merged\nmerged terminal\n",
    );
    let theirs = yard.whole();
    view.update_in(cx, |v, window, cx| v.build_take_name(window, cx));
    let (typed, said) = refused_at_the_field(view, cx);
    assert_eq!(typed, "check");
    assert_eq!(said.as_deref(), Some("Not renamed: works changed since."));
    assert_eq!(yard.whole(), theirs);
    line_read(view, "audit", cx);
    click_on(cx, "build rename cancel");

    // Heard of, the other's stage stays as this window deletes one.
    click_on(cx, "build delete review");
    click_on(cx, "build confirm delete");
    told(view, "review deleted", false, cx);
    assert_eq!(yard.stages("works"), ["new", "sort", "audit", "merged"]);
    wait(cx, "the line without it", |cx| {
        !drawn(cx, "build stage review") && view.read_with(cx, |v, _| !v.line_held())
    });
    yard.set_flow(
        "works",
        "new -> sort\nsort -> audit | new\naudit -> merged | sort\nmerged terminal\n",
    );
    let theirs = yard.whole();
    undo(view, cx);
    told(view, "Not restored: works changed since.", true, cx);
    assert_eq!(yard.whole(), theirs);
    line_read(view, "audit", cx);
}

/// A Save over a line that someone else changed since is refused whole, and
/// what waited stands over their line then, for the next Save.
fn raced_and_saved_whole(view: &Entity<Footplate>, yard: &Live, cx: &mut VisualTestContext) {
    name_it(view, Some("review"), "check", cx);
    cx.simulate_keystrokes("enter");
    line_read(view, "check", cx);
    unlock_as(view, cx, true, true);
    click_on(cx, "build draft review");
    wait(cx, "the review", |cx| drawn(cx, "build line sheet go"));
    yard.set_flow(
        "works",
        "new -> sort | review\nsort -> review | new\nreview -> audit | sort\n\
         audit -> merged\nmerged terminal\n",
    );
    let theirs = yard.whole();
    // Heard of or not by now, the first press saves nothing over it.
    click_on(cx, "build line sheet go");
    wait(cx, "their stage", |cx| {
        drawn(cx, "build stage audit")
            && drawn(cx, "build line sheet said")
            && view.read_with(cx, |v, _| !v.line_held())
    });
    assert_eq!(yard.whole(), theirs);
    click_on(cx, "build line sheet go");
    saved_whole(view, cx);
    assert_eq!(
        yard.stages("works"),
        ["new", "sort", "check", "audit", "merged"]
    );
}

/// Two yards with the same depot, line and beads: a move and an edit reach the
/// one that shows alone, also where the other is opened while the edit is on
/// its way, and ⌘Z there takes nothing of it back.
#[gpui::test]
#[ignore = "needs two throwaway yards: scripts/live-yard.sh runs it"]
fn live_an_act_reaches_the_yard_that_shows_alone(cx: &mut TestAppContext) {
    let (first, second) = (Live::named("first"), Live::named("second"));
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = on_yards(&[&first, &second], dir.path(), cx);
    let to = |yard: &Live, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.switch_to(yard.name, window, cx));
    };
    in_build(&view, cx);
    let untouched = first.whole();

    to(&second, cx);
    shows(&view, &second, cx);
    on_page(&view, "works-sort", cx);
    click_on(cx, "waiting move works-sort 1");
    wait(cx, "the second's bead", |_| {
        second.stage_of("works-sort") == "review"
    });
    assert_eq!(first.whole(), untouched);

    // A stage is renamed once no bead stands at it, so the late one goes too.
    // The board is read again a second after a burst of events, by the clock
    // the test holds.
    on_page(&view, "works-late", cx);
    click_on(cx, "waiting move works-late 1");
    wait(cx, "the late bead", |_| {
        second.stage_of("works-late") == "review"
    });
    in_build(&view, cx);
    wait_reread(cx, "the board", |cx| {
        view.read_with(cx, |v, _| {
            let flow = v.model.as_ref().unwrap().flow("rows", "works", "").unwrap();
            let sort = flow.stages.iter().find(|stage| stage.stage == "sort");
            sort.unwrap().beads.is_empty()
        })
    });
    let beads = second.beads();
    name_it(&view, Some("sort"), "sift", cx);
    // The press, and the other yard opened before the write has answered.
    if takes_whole(&view, cx) {
        cx.simulate_keystrokes("enter");
        line_read(&view, "sift", cx);
        save_whole(&view, cx);
        to(&first, cx);
    } else {
        view.update_in(cx, |v, window, cx| {
            v.build_take_name(window, cx);
            assert!(v.line_filing, "the rename is on its way");
            v.switch_to("first", window, cx);
        });
    }
    shows(&view, &first, cx);
    wait(cx, "the second's stage", |_| {
        second.stages("works") == ["new", "sift", "review", "merged"]
            && second.routes().iter().all(|(stage, _)| stage != "sort")
    });
    assert_eq!(second.beads(), beads);
    assert_eq!(first.whole(), untouched);

    // The first's ⌘Z has nothing to take back, and its own edit is its own.
    let renamed = second.whole();
    undo(&view, cx);
    cx.run_until_parked();
    assert_eq!(
        (first.whole(), second.whole()),
        (untouched, renamed.clone())
    );
    in_build(&view, cx);
    name_it(&view, Some("review"), "check", cx);
    cx.simulate_keystrokes("enter");
    if takes_whole(&view, cx) {
        line_read(&view, "check", cx);
        save_whole(&view, cx);
        saved_whole(&view, cx);
    } else {
        told(&view, "review renamed to check", false, cx);
    }
    assert_eq!(first.stages("works"), ["new", "sort", "check", "merged"]);
    assert_eq!(second.whole(), renamed);
}

/// Waits until All Yards of the open window has the row of `bead`.
fn in_all_yards(view: &Entity<Footplate>, rows: &[(&str, &str)], cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.set_mode(Mode::Timetable, window, cx);
        v.select(Selected::AllYards, window, cx);
    });
    for (yard, bead) in rows {
        wait(cx, bead, |cx| {
            drawn(cx, &format!("all yards bead {yard} {bead}"))
        });
    }
}

/// Opens the menu of a bead of All Yards and picks `entry` once it is offered.
fn triage(yard: &Live, bead: &str, entry: &str, cx: &mut VisualTestContext) {
    right_click_on(cx, &format!("all yards bead {} {bead}", yard.name));
    let entry = format!("all yards menu {entry}");
    wait(cx, &entry, |cx| drawn(cx, &entry));
    click_on(cx, &entry);
    assert!(drawn(cx, "triage form"));
}

/// Sends the form and waits until it has shut.
fn triage_sent(cx: &mut VisualTestContext) {
    click_on(cx, "triage send");
    wait(cx, "the form's end", |cx| {
        if drawn(cx, "triage said") {
            panic!("{}", crate::window::ui::measured_text("triage said").0);
        }
        !drawn(cx, "triage form")
    });
}

/// From All Yards with one yard open, the beads of the other are discussed,
/// asked about, moved and withdrawn, each in its own yard: the open one reads
/// as it did. A held bead stays held, and only the mail has arrived.
#[gpui::test]
#[ignore = "needs two throwaway yards: scripts/live-yard.sh runs it"]
fn live_the_beads_of_all_yards_are_triaged_in_their_own_yard(cx: &mut TestAppContext) {
    let (open, other) = (Live::named("near"), Live::named("there"));
    let dir = tempfile::tempdir().unwrap();
    let held = "works-late";
    other.yardr(&["bead", "hold", held]);
    let (view, cx) = on_yards(&[&open, &other], dir.path(), cx);
    let rows = [
        ("near", "works-sort"),
        ("there", "works-sort"),
        ("there", held),
    ];
    in_all_yards(&view, &rows, cx);
    let untouched = open.whole();
    let mail = |yard: &Live| {
        let mail = Client::new(yard.socket())
            .conversation_page(OPERATOR, "yardmaster", 30, 0)
            .unwrap();
        (mail.letters.iter())
            .map(|mail| mail.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(mail(&other), Vec::<String>::new());

    triage(&other, "works-sort", "discuss", cx);
    cx.simulate_input("How far is it?");
    triage_sent(cx);
    triage(&other, "works-sort", "next", cx);
    triage_sent(cx);
    let sent = mail(&other);
    assert_eq!(sent.len(), 2);
    assert!(sent.iter().all(|text| text.contains("works-sort")));
    assert!(sent.iter().any(|text| text.ends_with("How far is it?")));

    let before = other.bead(held);
    triage(&other, held, "resume", cx);
    cx.simulate_input("The file came.");
    triage_sent(cx);
    assert_eq!(mail(&other).len(), 3);
    assert_eq!(other.bead(held), before, "it stays held");
    assert!(!before["hold"].is_null(), "{before}");
    let says = view.read_with(cx, |v, _| {
        let model = v.held["there"].model.as_ref().unwrap();
        let spot = model.bead_spot(held).unwrap();
        v.asked_words("there", spot.bead, spot.stage)
    });
    assert_eq!(says.as_deref(), Some("Asked just now"));

    // An offered move, with its note.
    triage(&other, "works-sort", "move 1", cx);
    cx.simulate_input("Sorted.");
    triage_sent(cx);
    wait(cx, "the bead at review", |_| {
        other.stage_of("works-sort") == "review"
    });

    // The operator's own request is withdrawn: closed, with the reason.
    triage(&other, "works-sort", "withdraw", cx);
    click_on(cx, "triage send");
    assert!(drawn(cx, "triage form"), "it wants a reason");
    cx.simulate_input("Not needed any more.");
    triage_sent(cx);
    let closed = other.bead("works-sort");
    assert_eq!(closed["status"], json!("closed"));
    assert!(
        closed.to_string().contains("Not needed any more."),
        "{closed}"
    );
    wait(cx, "the row gone", |cx| {
        // A burst's last read of the flows waits by the window's clock.
        cx.executor().advance_clock(crate::model::READ_INTERVAL);
        !drawn(cx, "all yards bead there works-sort")
    });

    assert_eq!(mail(&other).len(), 3, "neither was mail");
    assert_eq!(mail(&open), Vec::<String>::new());
    assert_eq!(open.whole(), untouched);
    assert_eq!(open_yard(&view, cx), "near");
}
