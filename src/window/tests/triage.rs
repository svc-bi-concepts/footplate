//! Window tests of the triage from All Yards: what the menu of a bead's row
//! offers and why not more, that each act reaches the bead's own yard and no
//! other, and what a refusal, a lost answer and a form that is left come to.

use super::menus_at::fills_the_bands;
use super::*;
use crate::model::OverviewFilter;
use crate::window::routing::RoutingAt;
use crate::window::triage::{Ask, Item};
use crate::window::ui::measured_text;

/// The yard the beads of these tests are of, which is not the open one.
const THERE: &str = "second home";

fn flows() -> String {
    let bead = |id: &str, more: Value| {
        let mut row = json!({"bead": id, "title": format!("Title of {id}"),
                             "entered_stage_at": "2026-10-08T09:30:00Z"});
        row.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        row
    };
    json!({"result": {"travelling": 9, "depots": [{"name": "rows", "flows": [
        {"name": "works", "type": "", "stages": [
            {"stage": "sort", "beads": [
                bead("tr-free", json!({})),
                bead("tr-asks", json!({})),
                bead("tr-other", json!({})),
                bead("tr-block", json!({"remark": "blocked by tr-work"}))]},
            {"stage": "build", "beads": [
                bead("tr-work", json!({"working": true, "worker": "build-2"})),
                bead("tr-held", json!({"remark": "held by yardmaster", "tone": "red"})),
                bead("tr-stall", json!({"remark": "stalled · 2h", "tone": "red"})),
                bead("tr-away", json!({"working": true, "worker": "peer far", "group": "to-far"}))]}]}]}]}})
    .to_string()
}

/// What `tr-free` may do, as the yard offers it.
fn moves(revision: &str) -> String {
    json!({"result": {"bead": "tr-free", "title": "Title of tr-free", "depot": "rows",
        "stage": "sort", "group": "hands", "since": "2026-10-08T09:30:00Z", "revision": revision,
        "actions": [
            {"kind": "done", "label": "sorted: move to review", "outcome": "sorted", "to": "review"},
            {"kind": "advance", "label": "drop it", "to": "dropped", "terminal": true, "note_required": true}]}})
    .to_string()
}

/// The window on "this machine" with All Yards in view, and the beads in the
/// second yard.
struct Stand {
    _dir: tempfile::TempDir,
    near: Yard,
    second: Yard,
    far: Yard,
}

impl Stand {
    fn new() -> Stand {
        let stand = Stand {
            _dir: tempfile::tempdir().unwrap(),
            near: Yard::start(),
            second: Yard::start(),
            far: Yard::start_tcp(),
        };
        a_yard_of_jo(&stand.near);
        a_second_yard_of_jo(&stand.second);
        a_far_yard_of_jo(&stand.far);
        let second = &stand.second;
        second.answer("Flows", &flows());
        second.answer("BeadMoves", r#"{"result": null}"#);
        second.answer_for("BeadMoves", "bead", "tr-free", &moves("rev-1"));
        second.answer(
            "OwnBeads",
            r#"{"result": [{"id": "tr-free", "created_by": "jo"},
                           {"id": "tr-held", "created_by": "yardmaster"}]}"#,
        );
        let ask = |to: &str| {
            json!({"ask": 4, "to": to, "asker": "yardmaster", "since": "2026-10-08T09:30:00Z",
                   "question": "Which one?", "context": [], "options": [], "state": "open"})
        };
        let bead = |id: &str, asks: Value| {
            json!({"result": {"id": id, "title": format!("Title of {id}"), "body": "",
                "stage": "sort", "status": "open", "labels": [], "notes": [], "asks": asks}})
            .to_string()
        };
        second.answer("Bead", &bead("tr-free", json!([])));
        second.answer_for(
            "Bead",
            "bead",
            "tr-other",
            &bead("tr-other", json!([ask("ana")])),
        );
        second.answer_for(
            "Bead",
            "bead",
            "tr-asks",
            &bead("tr-asks", json!([ask("jo")])),
        );
        let mut mine = ask("jo");
        mine["bead"] = json!("tr-asks");
        mine["bead_title"] = json!("Title of tr-asks");
        let queue = json!({"result": {"open": [mine], "decided": []}}).to_string();
        second.answer("UserAsks", &queue);
        second.answer("Mail", r#"{"result": {"seq": 30}}"#);
        stand
    }

    fn open<'a>(
        &self,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Footplate>, &'a mut VisualTestContext) {
        let file = three_yards(self._dir.path(), &self.second, &self.far);
        let (view, cx) = opened_at(env_on(&self.near, &file), &file, cx);
        cx.simulate_resize(gpui::size(px(1280.), px(1000.)));
        wait(cx, "the yards", |cx| {
            texts(&view, cx) == ["Shall I land it?"]
                && view.read_with(cx, |v, _| {
                    let model = v.held.get(THERE).and_then(|held| held.model.as_ref());
                    model.is_some_and(|m| !m.under_way().is_empty())
                })
        });
        view.update_in(cx, |v, window, cx| {
            v.set_mode(Mode::Timetable, window, cx);
            v.select(Selected::AllYards, window, cx);
        });
        assert!(drawn(cx, &row("tr-free")));
        (view, cx)
    }

    /// No yard but the second was written to, and nothing left All Yards.
    fn others_heard_nothing(&self, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
        for yard in [&self.near, &self.far] {
            assert_eq!(writes(yard), Vec::<String>::new());
        }
        assert_eq!(open_yard(view, cx), "this machine");
        assert_eq!(open_row(view, cx), Some(Selected::AllYards));
    }
}

/// What was asked of a yard but its reads, and what a window says of itself.
fn writes(yard: &Yard) -> Vec<String> {
    (yard.calls().into_iter())
        .filter(|method| !api::reads(method) && !method.starts_with("Ack"))
        .collect()
}

fn row(bead: &str) -> String {
    format!("all yards bead {THERE} {bead}")
}

fn item(bead: &str) -> Item {
    Item {
        yard: THERE.into(),
        bead: bead.into(),
    }
}

/// The menu's entries as they are drawn: what acts, and what only says why.
fn entries(
    view: &Entity<Footplate>,
    bead: &str,
    cx: &mut VisualTestContext,
) -> (Vec<String>, Vec<String>) {
    let all = view.read_with(cx, |v, _| {
        (v.triage_menu(&item(bead).key())
            .expect("the row's menu")
            .into_iter())
        .map(|entry| (entry.selector, entry.label, entry.disabled))
        .collect::<Vec<_>>()
    });
    for (selector, label, _) in &all {
        assert!(drawn(cx, selector), "{label}");
    }
    let (said, acts): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, _, off)| *off);
    let labels = |of: Vec<(String, String, bool)>| of.into_iter().map(|(_, l, _)| l).collect();
    (labels(acts), labels(said))
}

/// Opens the menu of `bead` by the right button and waits for the yard's word.
fn menu(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) {
    right_click_on(cx, &row(bead));
    offers_read(view, bead, cx);
}

fn offers_read(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) {
    wait(cx, "what the yard offers", |cx| {
        view.read_with(cx, |v, _| {
            let menu = v.triage_menu(&item(bead).key());
            menu.is_some_and(|menu| menu.iter().all(|entry| !entry.label.starts_with("Reading")))
        })
    });
}

/// Picks `entry` of the menu of `bead`.
fn pick(view: &Entity<Footplate>, bead: &str, entry: &str, cx: &mut VisualTestContext) {
    menu(view, bead, cx);
    click_on(cx, &format!("all yards menu {entry}"));
}

fn asked(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) -> Option<String> {
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        let model = v.held[THERE].model.as_ref().unwrap();
        let spot = model.bead_spot(bead)?;
        v.asked_words(THERE, spot.bead, spot.stage)
    })
}

fn noticed(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
}

fn said(cx: &mut VisualTestContext) -> String {
    wait(cx, "what the form says", |cx| drawn(cx, "triage said"));
    measured_text("triage said").0
}

/// Each bead's menu has what fits it, and one line for what can't be done.
#[gpui::test]
fn each_status_has_its_acts_and_its_reasons(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    let first = [
        "Open",
        "Copy ID",
        "Discuss with Yardmaster…",
        "Ask for Next Step…",
    ];
    for (bead, acts, why) in [
        (
            "tr-free",
            &["Sorted: move to review…", "Drop it…", "Withdraw…"][..],
            None,
        ),
        ("tr-asks", &["Answer…", "Ask to Close…"], None),
        (
            "tr-other",
            &["Ask to Close…"],
            Some("Can’t be moved now: a question waits on ana"),
        ),
        (
            "tr-block",
            &["Ask to Close…"],
            Some("Can’t be moved now: blocked by tr-work"),
        ),
        (
            "tr-work",
            &["Ask to Close…"],
            Some("Can’t be moved now: worked by build-2"),
        ),
        (
            "tr-held",
            &["Ask to Resume…", "Ask to Close…"],
            Some("Can’t be moved now: held by yardmaster"),
        ),
        (
            "tr-stall",
            &["Ask to Requeue…", "Ask to Close…"],
            Some("The yard offers you no move here"),
        ),
        (
            "tr-away",
            &["Ask to Close…"],
            Some("Can’t be moved now: it is at another yard"),
        ),
    ] {
        menu(&view, bead, cx);
        let (can, cannot) = entries(&view, bead, cx);
        assert_eq!(can[..4], first, "{bead}");
        assert_eq!(can[4..], *acts, "{bead}");
        let why: Vec<String> = why.into_iter().map(str::to_string).collect();
        assert_eq!(cannot, why, "{bead}");
        cx.simulate_keystrokes("escape");
        assert!(!drawn(cx, "all yards menu open"), "{bead}");
    }
    // The menus wrote nothing, and stood over the list.
    assert_eq!(writes(&stand.second), Vec::<String>::new());
    stand.others_heard_nothing(&view, cx);
}

/// The ⋯ of a row opens its menu and is no press on the row, which opens the
/// bead still; Copy ID copies it.
#[gpui::test]
fn the_row_s_button_opens_the_menu_and_the_row_the_bead(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    click_on(cx, &format!("{} dots", item("tr-held").key()));
    offers_read(&view, "tr-held", cx);
    assert!(drawn(cx, "all yards menu resume"));
    assert_eq!(open_row(&view, cx), Some(Selected::AllYards));
    click_on(cx, "all yards menu copy");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("tr-held"));
    assert!(!drawn(cx, "all yards menu copy"));
    stand.others_heard_nothing(&view, cx);

    click_on(cx, &row("tr-held"));
    assert_eq!(open_yard(&view, cx), THERE);
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("tr-held".into())));
}

/// The arrows walk the rows, `.` opens the menu of the one they are on, whose
/// entries the arrows walk then, and Return opens its bead.
#[gpui::test]
fn the_keys_walk_the_rows_and_open_their_menu(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    let on = |bead: &str| format!("all yards walked {THERE} {bead}");
    cx.simulate_keystrokes("down");
    assert!(drawn(cx, &on("tr-free")));
    cx.simulate_keystrokes("up");
    assert!(drawn(cx, &on("tr-free")), "it stops at the first");
    cx.simulate_keystrokes("down");
    assert!(drawn(cx, &on("tr-asks")));
    cx.simulate_keystrokes("up .");
    offers_read(&view, "tr-free", cx);
    assert!(drawn(cx, "all yards menu open"));
    // Past Open and Copy ID to the third.
    cx.simulate_keystrokes("down down enter");
    assert!(drawn(cx, "triage form"));
    let form = view.read_with(cx, |v, _| v.triage.form.as_ref().map(|f| f.ask.clone()));
    assert_eq!(form, Some(Ask::Discuss));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "triage form"));
    assert!(drawn(cx, &on("tr-free")));
    cx.simulate_keystrokes("enter");
    assert_eq!(open_yard(&view, cx), THERE);
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("tr-free".into())));
}

/// Every Ask is a mail to the yardmaster of the bead's yard, with the bead in
/// its first line, and the row says that it was asked until the bead changes.
#[gpui::test]
fn an_ask_is_mail_to_the_beads_own_yardmaster(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    let sent = |n: usize, cx: &mut VisualTestContext| {
        wait(cx, "the mail", |_| stand.second.asked("Mail").len() == n);
        wait(cx, "the form's end", |cx| !drawn(cx, "triage form"));
        let mail = stand.second.asked("Mail")[n - 1].clone();
        assert_eq!(mail["to"], json!("yardmaster"));
        mail["text"].as_str().unwrap().to_string()
    };

    // Nothing typed, nothing to send.
    pick(&view, "tr-work", "discuss", cx);
    cx.simulate_keystrokes("enter");
    click_on(cx, "triage send");
    assert!(drawn(cx, "triage form") && stand.second.asked("Mail").is_empty());
    cx.simulate_input("How far is it?");
    cx.simulate_keystrokes("enter");
    let text = sent(1, cx);
    let (about, words) = text.split_once("\n\n").unwrap();
    for part in [
        "second home",
        "tr-work",
        "Title of tr-work",
        "build",
        "build-2",
    ] {
        assert!(about.contains(part), "{part}: {about}");
    }
    assert_eq!(words, "How far is it?");
    let on = stand.second.asked("Mail")[0]["on"].clone();
    assert_eq!(on, json!("All Yards · rows · works · build · tr-work"));
    assert_eq!(
        asked(&view, "tr-work", cx).as_deref(),
        Some("Asked just now")
    );
    assert_eq!(asked(&view, "tr-held", cx), None);
    // It stays with the yard under another name.
    let named = view.update(cx, |v, _| {
        v.rename_triage(THERE, "third home");
        let named = v
            .triage_asked()
            .map(|item| item.yard.clone())
            .collect::<Vec<_>>();
        v.rename_triage("third home", THERE);
        named
    });
    assert_eq!(named, ["third home"]);

    // The ready text goes as it stands, or changed.
    pick(&view, "tr-block", "next", cx);
    cx.simulate_input(" Thanks.");
    click_on(cx, "triage send");
    let text = sent(2, cx);
    assert!(text.ends_with("What is the next step for this bead, and who takes it? Thanks."));

    // A reason is optional for these two, and wanted to close.
    pick(&view, "tr-held", "resume", cx);
    click_on(cx, "triage send");
    let text = sent(3, cx);
    assert!(text.contains("held by yardmaster"), "{text}");
    assert!(
        text.ends_with("resume the bead if your rules allow it."),
        "{text}"
    );
    pick(&view, "tr-stall", "requeue", cx);
    cx.simulate_input("It hangs.");
    click_on(cx, "triage send");
    let text = sent(4, cx);
    assert!(
        text.ends_with("requeue it if your rules allow it.\n\nReason: It hangs."),
        "{text}"
    );
    pick(&view, "tr-other", "close", cx);
    click_on(cx, "triage send");
    assert!(drawn(cx, "triage form"));
    cx.simulate_input("Not needed.");
    click_on(cx, "triage send");
    let text = sent(5, cx);
    assert!(
        text.ends_with("Please close this bead if your rules allow it.\n\nReason: Not needed.")
    );

    // Nothing but mail was written, to that yard alone.
    assert_eq!(writes(&stand.second), ["Mail"; 5]);
    stand.others_heard_nothing(&view, cx);

    // A mail of the yard changes nothing of the bead; its own event does.
    stand
        .second
        .emit(r#"{"seq": 41, "kind": "mail", "bead": "tr-held", "data": {}}"#);
    stand
        .second
        .emit(r#"{"seq": 42, "kind": "bead_updated", "bead": "tr-work", "data": {}}"#);
    wait(cx, "the bead's change", |cx| {
        asked(&view, "tr-work", cx).is_none()
    });
    assert_eq!(
        asked(&view, "tr-held", cx).as_deref(),
        Some("Asked just now")
    );
}

/// A form that is left sends nothing, by Cancel and by Esc.
#[gpui::test]
fn a_form_that_is_left_sends_nothing(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    for (bead, entry) in [
        ("tr-free", "discuss"),
        ("tr-free", "next"),
        ("tr-free", "move 1"),
        ("tr-free", "withdraw"),
        ("tr-held", "resume"),
        ("tr-stall", "requeue"),
        ("tr-work", "close"),
    ] {
        for by_key in [true, false] {
            pick(&view, bead, entry, cx);
            cx.simulate_input("Words of a form that is left.");
            assert!(drawn(cx, "triage form"), "{entry}");
            match by_key {
                true => cx.simulate_keystrokes("escape"),
                false => click_on(cx, "triage cancel"),
            }
            assert!(!drawn(cx, "triage form"), "{entry}");
            assert_eq!(asked(&view, bead, cx), None);
        }
    }
    assert_eq!(writes(&stand.second), Vec::<String>::new());
    stand.others_heard_nothing(&view, cx);
}

/// Esc leaves what is nearest. A form in All Yards goes first and leaves the
/// list, also where the person came there from a stage that Routing had opened;
/// that stage itself leads back to Routing.
#[gpui::test]
fn esc_leaves_the_form_first_and_a_routed_stage_for_routing(cx: &mut TestAppContext) {
    let mut stand = Stand::new();
    stand.near = fills_the_bands(stand.near);
    stand.near.routed(
        &json!([{"name": "builders", "runner": "herdr", "limit": 3, "config": {"kind": "claude"}}]),
        &[("web", &[("default", "", &["new", "merged!"])])],
        &json!([{"id": "r-1", "stage": "new", "depot": "web", "group": "builders",
                 "now": [{"group": "builders", "state": "takes"}]}]),
    );
    let (view, cx) = stand.open(cx);
    let stage_from_routing = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            v.open_entry(YardEntry::Routing, window, cx)
        });
        wait(cx, "the depot", |cx| drawn(cx, "routing depot web"));
        click_on(cx, "routing depot web");
        wait(cx, "its stage", |cx| drawn(cx, "routing stage /new name"));
        click_on(cx, "routing stage /new name");
        wait(cx, "the way back", |cx| drawn(cx, "context to routing"));
    };
    let in_yard_view =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| (v.agents_shown(), v.routing_at()));

    stage_from_routing(cx);
    view.update_in(cx, |v, window, cx| v.select(Selected::AllYards, window, cx));
    pick(&view, "tr-free", "discuss", cx);
    assert!(drawn(cx, "triage form"));
    for _ in 0..2 {
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!drawn(cx, "triage form") && drawn(cx, &row("tr-free")));
        assert!(!in_yard_view(cx).0, "Esc went on to Routing");
    }

    stage_from_routing(cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        in_yard_view(cx),
        (true, Some(RoutingAt::Depot("web".into())))
    );
    assert_eq!(writes(&stand.second), Vec::<String>::new());
}

/// An offered move is made with its note at the revision it was offered at.
/// One from an old revision is refused, which the form says, and the next
/// press is over what the yard offers then.
#[gpui::test]
fn a_move_goes_at_its_revision_and_a_stale_one_is_shown(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    pick(&view, "tr-free", "move 1", cx);
    let refusal = json!({"error": {"code": "conflict",
        "message": "tr-free has changed since rev-1: read it again"}});
    stand.second.answer("MoveBead", &refusal.to_string());
    stand
        .second
        .answer_for("BeadMoves", "bead", "tr-free", &moves("rev-2"));
    cx.simulate_input("All there.");
    click_on(cx, "triage send");
    assert_eq!(
        said(cx),
        "Not moved: tr-free has changed since rev-1: read it again"
    );
    let made = stand.second.asked("MoveBead");
    assert_eq!(made.len(), 1);
    assert_eq!(
        (&made[0]["revision"], &made[0]["note"]),
        (&json!("rev-1"), &json!("All there."))
    );

    stand.second.answer(
        "MoveBead",
        r#"{"result": {"bead": "tr-free", "stage": "review"}}"#,
    );
    click_on(cx, "triage send");
    wait(cx, "the move", |cx| !drawn(cx, "triage form"));
    let made = stand.second.asked("MoveBead");
    assert_eq!(made.len(), 2);
    assert_eq!(made[1]["revision"], json!("rev-2"));
    assert!(noticed(&view, cx).contains("Title of tr-free"));
    assert_eq!(writes(&stand.second), ["MoveBead"; 2]);
    stand.others_heard_nothing(&view, cx);
}

/// A move that closes the bead has no Return, and wants its note.
#[gpui::test]
fn a_move_that_closes_has_a_press_of_its_own(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    pick(&view, "tr-free", "move 2", cx);
    click_on(cx, "triage send");
    cx.simulate_input("Not needed");
    cx.simulate_keystrokes("enter");
    assert!(drawn(cx, "triage form") && stand.second.asked("MoveBead").is_empty());
    assert_eq!(
        measured_text("triage what").0,
        "This closes tr-free in second home at once."
    );
    click_on(cx, "triage cancel");

    // Nor has one that came into a form's list with a refusal, whose Return
    // sent the moves it was opened with.
    let mut many: Value = serde_json::from_str(&moves("rev-1")).unwrap();
    many["result"]["actions"] = (1..8)
        .map(|n| json!({"kind": "advance", "label": format!("stage-{n}"), "to": format!("stage-{n}")}))
        .collect();
    let second = &stand.second;
    second.answer_for("BeadMoves", "bead", "tr-free", &many.to_string());
    let refusal = json!({"error": {"code": "conflict", "message": "tr-free has changed"}});
    second.answer("MoveBead", &refusal.to_string());
    pick(&view, "tr-free", "moves", cx);
    let choose = |at: usize, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            let form = v.triage.form.as_mut().unwrap();
            let Ask::Move { at: picked, .. } = &mut form.ask else {
                panic!("a move's form");
            };
            *picked = at;
            cx.notify();
        });
        click_on(cx, "triage field");
    };
    choose(0, cx);
    second.answer_for("BeadMoves", "bead", "tr-free", &moves("rev-2"));
    cx.simulate_input("Not needed");
    cx.simulate_keystrokes("enter");
    assert_eq!(said(cx), "Not moved: tr-free has changed");
    assert_eq!(second.asked("MoveBead").len(), 1);
    choose(1, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(second.asked("MoveBead").len(), 1);
    click_on(cx, "triage send");
    wait(cx, "the press", |_| second.asked("MoveBead").len() == 2);
}

/// A call that got no answer is made once: the bead is read again, and the
/// form says what it reads as.
#[gpui::test]
fn a_call_with_no_answer_is_read_again_and_not_repeated(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    let second = &stand.second;
    pick(&view, "tr-free", "move 1", cx);
    second.answer_nothing("MoveBead");
    click_on(cx, "triage send");
    assert_eq!(
        said(cx),
        "The yard did not answer, and the bead is as it was."
    );
    assert_eq!(second.asked("MoveBead").len(), 1);
    click_on(cx, "triage cancel");

    pick(&view, "tr-free", "withdraw", cx);
    second.answer_nothing("WithdrawBead");
    cx.simulate_input("Not needed.");
    click_on(cx, "triage send");
    assert_eq!(said(cx), "The yard did not answer, and the bead is open.");
    assert_eq!(second.asked("WithdrawBead").len(), 1);
    click_on(cx, "triage cancel");

    // A mail that is not in the conversation is not said to have gone, and one
    // that is there was sent.
    pick(&view, "tr-held", "resume", cx);
    second.answer_nothing("Mail");
    click_on(cx, "triage send");
    assert!(said(cx).starts_with("The yard did not answer, and the conversation does not show"));
    assert_eq!(second.asked("Mail").len(), 1);
    assert_eq!(asked(&view, "tr-held", cx), None);
    let text = second.asked("Mail")[0]["text"].clone();
    let letter = json!({"seq": 99, "at": "2026-10-08T09:30:00Z", "from": "jo",
                        "to": "yardmaster", "text": text, "read": true});
    second.answer("Conversation", &json!({"result": [letter]}).to_string());
    click_on(cx, "triage send");
    wait(cx, "the mail found", |cx| !drawn(cx, "triage form"));
    assert_eq!(
        asked(&view, "tr-held", cx).as_deref(),
        Some("Asked just now")
    );
    stand.others_heard_nothing(&view, cx);
}

/// Withdraw names the bead and its yard, wants a reason and its own press, and
/// Return in it is a line of the reason.
#[gpui::test]
fn a_withdrawal_wants_a_reason_and_its_own_press(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    let second = &stand.second;
    pick(&view, "tr-free", "withdraw", cx);
    assert_eq!(
        measured_text("triage what").0,
        "This closes tr-free in second home at once."
    );
    click_on(cx, "triage send");
    cx.simulate_input("  ");
    click_on(cx, "triage send");
    cx.simulate_input("Not needed");
    cx.simulate_keystrokes("enter secondary-enter");
    assert!(drawn(cx, "triage form") && second.asked("WithdrawBead").is_empty());
    second.answer("WithdrawBead", r#"{"result": null}"#);
    click_on(cx, "triage send");
    wait(cx, "the withdrawal", |cx| !drawn(cx, "triage form"));
    let made = second.asked("WithdrawBead");
    assert_eq!(made.len(), 1);
    assert_eq!(
        (&made[0]["bead"], &made[0]["actor"]),
        (&json!("tr-free"), &json!("jo"))
    );
    assert_eq!(made[0]["reason"], json!("Not needed"));
    assert!(noticed(&view, cx).starts_with("Withdrawn · Title of tr-free"));
    // It is no Ask: the row says nothing of one.
    assert_eq!(asked(&view, "tr-free", cx), None);
    stand.others_heard_nothing(&view, cx);
}

/// A yard with none of these calls says so in the menu; one that lists the
/// person's requests and withdraws none turns the form to its yardmaster,
/// which its button alone sends.
#[gpui::test]
fn a_yard_that_is_too_old_is_asked_instead(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    pick(&view, "tr-free", "withdraw", cx);
    cx.simulate_input("Not needed.");
    // Nothing is scripted for it, which is the yard's `no such method`.
    click_on(cx, "triage send");
    assert!(said(cx).contains("too old to withdraw"));
    cx.simulate_keystrokes("enter");
    assert!(stand.second.asked("Mail").is_empty());
    click_on(cx, "triage send");
    wait(cx, "the mail", |cx| !drawn(cx, "triage form"));
    let text = stand.second.asked("Mail")[0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("Please close this bead") && text.contains("Reason: Not needed."));
    menu(&view, "tr-free", cx);
    assert!(drawn(cx, "all yards menu close") && !drawn(cx, "all yards menu withdraw"));
    cx.simulate_keystrokes("escape");
    // Read whole again it may be a newer yardr, and is asked anew.
    let state = Box::new(crate::session::load(&stand.second.client(), "jo").unwrap());
    view.update(cx, |v, cx| {
        let session = v.held[THERE].session;
        v.told_of(session, Update::Up(state), cx);
    });
    menu(&view, "tr-free", cx);
    assert!(drawn(cx, "all yards menu withdraw"));
    cx.simulate_keystrokes("escape");

    let old = |method: &str| {
        json!({"error": {"code": "", "message": format!("no such method {method}")}}).to_string()
    };
    stand.second.answer("BeadMoves", &old("BeadMoves"));
    stand.second.answer("OwnBeads", &old("OwnBeads"));
    menu(&view, "tr-stall", cx);
    assert_eq!(
        entries(&view, "tr-stall", cx).1,
        [
            "This yard’s yardr is too old to move it from here",
            "This yard’s yardr is too old to withdraw a request"
        ]
    );
    stand.others_heard_nothing(&view, cx);
}

/// A person who is not the yard's operator is told so where nothing is
/// offered, and may write to its yardmaster.
#[gpui::test]
fn someone_who_is_not_the_operator_may_ask(cx: &mut TestAppContext) {
    let stand = Stand::new();
    (stand.second).answer("Settings", r#"{"result": {"operator": "ana"}}"#);
    let (view, cx) = stand.open(cx);
    menu(&view, "tr-stall", cx);
    assert_eq!(
        entries(&view, "tr-stall", cx).1,
        ["The yard offers you no move, and you are not its operator"]
    );
    click_on(cx, "all yards menu requeue");
    click_on(cx, "triage send");
    wait(cx, "the mail", |_| stand.second.asked("Mail").len() == 1);
}

/// A yard that is lost under the form keeps what was typed and says why
/// nothing goes, and one that is found again takes it.
#[gpui::test]
fn a_yard_that_goes_away_holds_the_form(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    pick(&view, "tr-held", "resume", cx);
    cx.simulate_input("Since the file came.");
    view.update(cx, |v, cx| {
        v.held.get_mut(THERE).unwrap().down = Some("connection refused".into());
        cx.notify();
    });
    assert_eq!(said(cx), "Not reached: connection refused");
    click_on(cx, "triage send");
    cx.simulate_keystrokes("enter");
    assert!(drawn(cx, "triage form") && stand.second.asked("Mail").is_empty());
    view.update(cx, |v, cx| {
        v.held.get_mut(THERE).unwrap().down = None;
        cx.notify();
    });
    click_on(cx, "triage send");
    wait(cx, "the mail", |_| stand.second.asked("Mail").len() == 1);
    let text = stand.second.asked("Mail")[0]["text"].clone();
    assert!(
        text.as_str()
            .unwrap()
            .ends_with("Reason: Since the file came.")
    );
}

/// Answer… opens the one card of the question, in the bead's yard.
#[gpui::test]
fn answer_opens_the_question_s_own_card(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    pick(&view, "tr-asks", "answer", cx);
    assert_eq!(open_yard(&view, cx), THERE);
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("tr-asks".into()))
    );
    assert_eq!(writes(&stand.second), Vec::<String>::new());
}

/// A bead that another yard of the list has is asked about there.
#[gpui::test]
fn a_bead_at_another_yard_is_asked_about_there(cx: &mut TestAppContext) {
    let stand = Stand::new();
    stand.second.answer(
        "Groups",
        r#"{"result": [{"name": "to-far", "runner": "peer", "enabled": true, "config": {"peer": "far"}}]}"#,
    );
    stand.far.answer("Mail", r#"{"result": {"seq": 50}}"#);
    let (view, cx) = stand.open(cx);
    wait(cx, "the groups", |cx| {
        view.read_with(cx, |v, _| {
            v.held[THERE].model.as_ref().unwrap().groups().is_some()
        })
    });
    menu(&view, "tr-away", cx);
    assert_eq!(
        entries(&view, "tr-away", cx).1,
        ["Can’t be moved now: it is at far"]
    );
    click_on(cx, "all yards menu discuss");
    assert_eq!(
        measured_text("triage what").0,
        "Mail to the yardmaster of far."
    );
    cx.simulate_input("How far is it?");
    click_on(cx, "triage send");
    wait(cx, "the mail", |_| stand.far.asked("Mail").len() == 1);
    assert!(stand.second.asked("Mail").is_empty() && stand.near.asked("Mail").is_empty());
    assert_eq!(
        asked(&view, "tr-away", cx).as_deref(),
        Some("Asked just now")
    );
}

/// The statuses of All Depots stand over all yards too: a yard with none of
/// the picked ones has no group, and where no yard has any the list says so.
#[gpui::test]
fn the_statuses_filter_every_yard(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    assert!(drawn(cx, "lines filter"));
    let filter = |to: Option<OverviewFilter>, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.triage.filter = to;
            cx.notify();
        });
        cx.run_until_parked();
    };
    let stats = view.read_with(cx, |v, _| v.all_yards_stats());
    assert_eq!((stats.in_transit, stats.held), (8, 1));
    filter(Some(OverviewFilter::Held), cx);
    assert!(drawn(cx, &row("tr-held")) && !drawn(cx, &row("tr-free")));
    // A yard that can't be read keeps its place and its reason.
    assert!(drawn(cx, "all yards line far"));
    filter(Some(OverviewFilter::Late), cx);
    assert!(!drawn(cx, &format!("all yards head {THERE}")));
    assert!(drawn(cx, "all yards filtered empty"));
    // It is a pick of its own: All Depots keeps every status.
    view.update_in(cx, |v, window, cx| v.select(Selected::Arrivals, window, cx));
    let there = view.read_with(cx, |v, _| v.model.as_ref().unwrap().overview_filter());
    assert_eq!(there, None);
    view.update_in(cx, |v, window, cx| v.select(Selected::AllYards, window, cx));
    filter(None, cx);
    assert!(drawn(cx, &row("tr-free")));
}

/// The row the arrows come to is brought in view, in a window too low for
/// all of them, and by no more than that.
#[gpui::test]
fn the_walked_row_is_in_view(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (view, cx) = stand.open(cx);
    cx.simulate_resize(gpui::size(px(900.), px(420.)));
    cx.run_until_parked();
    let in_view = |bead: &str, cx: &mut VisualTestContext| {
        let (page, at) = (bounds_of(cx, "all yards page"), bounds_of(cx, &row(bead)));
        at.top() >= page.top() && at.bottom() <= page.bottom()
    };
    assert!(!in_view("tr-stall", cx));
    let items = view.read_with(cx, |v, _| v.all_yards_items());
    for item in &items {
        cx.simulate_keystrokes("down");
        assert!(in_view(&item.bead, cx), "{item:?}");
    }
    assert!(!in_view(&items[0].bead, cx));
    for item in items.iter().rev().skip(1) {
        cx.simulate_keystrokes("up");
        assert!(in_view(&item.bead, cx), "{item:?}");
    }
}
