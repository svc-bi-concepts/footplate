//! Window tests of a switcher with many yards: its field, what its yards
//! stand by, and where a row that was found leads; and of All Yards, which
//! lists the beads of the same yards.

use super::*;
use crate::settings::YardOrder;
use crate::window::keys::KeysView;
use crate::window::ui::measured_text;

/// The flows of a yard with the bead `da-1b` at review.
const FLOWS: &str = r#"{"result": {"travelling": 3, "depots": [{"name": "rows", "flows": [
    {"name": "default", "type": "", "stages": [
        {"stage": "review", "beads": [{"bead": "da-1b", "title": "Clean the rows", "working": true}]}]}]}]}}"#;

/// This machine's yard, a second one here with a bead at review, a paired one
/// that waits with an ask, and four whose device has no token, which are
/// never asked for: as many as have the list searched.
fn seven_yards(dir: &std::path::Path, second: &Yard, far: &Yard) -> PathBuf {
    let file = three_yards(dir, second, far);
    let mut set = Settings::read(&file);
    for (name, host) in [
        ("web-mini", "mac-mini"),
        ("art-mini", "mac-mini"),
        ("zoo-big", "big"),
        ("data-big", "big"),
    ] {
        let address = format!("https://{host}.example.net");
        let yard = settings::Yard::far(name, &address, &format!("{name}.token"));
        set = set.with_yard(None, yard, Some(&file)).unwrap();
    }
    set.write(&file).unwrap();
    file
}

/// The window on the first of the seven, the others read.
fn on_seven<'a>(
    dir: &std::path::Path,
    (near, second, far): (&Yard, &Yard, &Yard),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, PathBuf, &'a mut VisualTestContext) {
    a_yard_of_jo(near);
    a_second_yard_of_jo(second);
    second.answer("Flows", FLOWS);
    a_far_yard_of_jo(far);
    let file = seven_yards(dir, second, far);
    let (view, cx) = opened_at(env_on(near, &file), &file, cx);
    wait(cx, "the yards that answer", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
            && state_of(&view, cx, "second home") == "2 mail"
            && state_of(&view, cx, "far") == "1 mail"
    });
    (view, file, cx)
}

/// The yards of the list from its top down, as they are drawn.
fn listed_now(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Vec<String> {
    let names: Vec<String> = view.read_with(cx, |v, _| {
        (v.settings.yards.iter())
            .map(|yard| yard.name.clone())
            .collect()
    });
    let mut at: Vec<(gpui::Pixels, String)> = Vec::new();
    for name in names {
        let row = format!("switch {name}");
        if drawn(cx, &row) {
            at.push((bounds_of(cx, &row).top(), name));
        }
    }
    at.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    at.into_iter().map(|(_, name)| name).collect()
}

/// A long list opens with the keys in its field. A name, a machine or a bead
/// of a yard that is not open finds it, the bead said in its row, and Return
/// goes to that bead.
#[gpui::test]
fn a_long_list_is_searched_and_return_goes_to_what_was_found(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, _, cx) = on_seven(dir.path(), (&near, &second, &far), cx);
    cx.simulate_keystrokes("secondary-y");
    assert!(drawn(cx, "switch find"));
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Finder);
    assert_eq!(listed_now(&view, cx).len(), 7);
    assert_eq!(switching(&view, cx), Some(0));

    // Its letters are text, those that act in a short list too, and none is
    // the window's.
    cx.simulate_input("+?x");
    assert!(drawn(cx, "switcher") && drawn(cx, "switch none") && !drawn(cx, "yard form"));
    cx.simulate_keystrokes("enter backspace backspace backspace");
    assert!(drawn(cx, "switcher"), "Return with nothing found leaves it");
    assert_eq!(listed_now(&view, cx).len(), 7);

    cx.simulate_input("mini");
    assert_eq!(listed_now(&view, cx), ["web-mini", "art-mini"]);
    cx.simulate_keystrokes("down down down");
    assert_eq!(switching(&view, cx), Some(1), "it stops at the last found");
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "switcher") && line_focused(&view, cx));
    assert_eq!(typed(&view, cx), "");

    // Opened again nothing is typed.
    cx.simulate_keystrokes("secondary-y");
    assert_eq!(listed_now(&view, cx).len(), 7);
    cx.simulate_input("clean ro");
    assert_eq!(listed_now(&view, cx), ["second home"]);
    assert!(drawn(cx, "switch found second home"));
    cx.simulate_keystrokes("enter");
    assert!(!drawn(cx, "switcher"));
    assert_eq!(open_yard(&view, cx), "second home");
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("da-1b".into())));

    // A yard found by its own name opens in the place that is open, and each
    // of its places as it stood.
    cx.simulate_keystrokes("secondary-y");
    cx.simulate_input("this");
    cx.simulate_keystrokes("enter");
    assert_eq!(open_yard(&view, cx), "this machine");
    assert_eq!(open_row(&view, cx), Some(Selected::Arrivals));
    to_chat(&view, cx);
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Conversation("yardmaster".into()))
    );
}

/// The yards stand by what is picked under the field, by a press or by Tab,
/// and do so the next time. A yard's own key goes by the settings' list
/// whatever they stand by.
#[gpui::test]
fn a_long_list_stands_by_what_is_picked(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, file, cx) = on_seven(dir.path(), (&near, &second, &far), cx);
    click_on(cx, "yard chip");
    let added = [
        "this machine",
        "second home",
        "far",
        "web-mini",
        "art-mini",
        "zoo-big",
        "data-big",
    ];
    assert_eq!(listed_now(&view, cx), added);

    click_on(cx, "switch by name");
    let by_name = [
        "art-mini",
        "data-big",
        "far",
        "second home",
        "this machine",
        "web-mini",
        "zoo-big",
    ];
    assert_eq!(listed_now(&view, cx), by_name);
    assert_eq!(switching(&view, cx), Some(4), "on the open yard");
    assert_eq!(Settings::read(&file).yard_order, YardOrder::Name);

    // The press left the keys with the field, and what is under it holds all
    // the orders.
    cx.simulate_input("zoo");
    assert_eq!(listed_now(&view, cx), ["zoo-big"]);
    cx.simulate_keystrokes("backspace backspace backspace");
    assert_eq!(listed_now(&view, cx), by_name);
    let (list, first) = (bounds_of(cx, "switcher"), bounds_of(cx, "switch by added"));
    let last = bounds_of(cx, "switch by machine");
    assert!(
        list.left() < first.left() && last.right() < list.right(),
        "{list:?} {first:?} {last:?}"
    );

    // The next is by machine, each under its head, this one's first.
    cx.simulate_keystrokes("tab");
    assert_eq!(Settings::read(&file).yard_order, YardOrder::Machine);
    let listed = listed_now(&view, cx);
    assert_eq!(
        listed[0],
        if near.at_listener() {
            "data-big"
        } else {
            "second home"
        }
    );
    let under = |cx: &mut VisualTestContext, machine: &str, yard: &str| {
        let head = bounds_of(cx, &format!("switch machine {machine}"));
        let row = bounds_of(cx, &format!("switch {yard}"));
        assert!(head.bottom() <= row.top(), "{machine} over {yard}");
    };
    under(cx, "big", "data-big");
    under(cx, "mini", "art-mini");

    // Around the end and on to the beads: the one with some in transit, which
    // its row says.
    cx.simulate_keystrokes("tab tab");
    assert_eq!(Settings::read(&file).yard_order, YardOrder::Beads);
    assert_eq!(listed_now(&view, cx)[0], "second home");
    assert!(drawn(cx, "switch found second home"));
    cx.simulate_keystrokes("tab");
    assert_eq!(Settings::read(&file).yard_order, YardOrder::Activity);
    assert_eq!(listed_now(&view, cx)[0], "second home", "it is worked in");
    cx.simulate_keystrokes("shift-tab shift-tab shift-tab");
    assert_eq!(Settings::read(&file).yard_order, YardOrder::Machine);

    // The key of the third of the list opens the third still.
    cx.simulate_keystrokes("secondary-3");
    assert_eq!(open_yard(&view, cx), "far");
    assert!(!drawn(cx, "switcher"));
}

/// A few yards are read at a glance: their list has no field, and stands as
/// they were added whatever was picked for a longer one.
#[gpui::test]
fn a_short_list_has_no_field(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    a_far_yard_of_jo(&far);
    let file = three_yards(dir.path(), &second, &far);
    let mut set = Settings::read(&file);
    set.yard_order = YardOrder::Name;
    set.write(&file).unwrap();
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    cx.simulate_keystrokes("secondary-y");
    assert!(drawn(cx, "switcher") && !drawn(cx, "switch find"));
    assert_eq!(
        listed_now(&view, cx),
        ["this machine", "second home", "far"]
    );
    cx.simulate_keystrokes("+");
    assert!(drawn(cx, "yard form"));
}

/// A list that is open as the yards are read has each take its place as it
/// is, and the arrows stay on the yard they were on.
#[gpui::test]
fn a_yard_that_is_read_late_takes_its_place(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, _, cx) = on_seven(dir.path(), (&near, &second, &far), cx);
    cx.simulate_keystrokes("secondary-y tab");
    assert_eq!(listed_now(&view, cx)[0], "second home");
    let model = view.update(cx, |v, cx| {
        cx.notify();
        v.held.get_mut("second home").unwrap().model.take()
    });
    cx.run_until_parked();
    assert_ne!(listed_now(&view, cx)[0], "second home");
    let on = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let shown = &v.finder.as_ref().unwrap().shown;
            shown[v.switching.unwrap()].yard.clone()
        })
    };
    assert_eq!(on(&view, cx), "this machine");
    view.update(cx, |v, cx| {
        cx.notify();
        v.held.get_mut("second home").unwrap().model = model;
    });
    cx.run_until_parked();
    assert_eq!(listed_now(&view, cx)[0], "second home");
    assert_eq!(on(&view, cx), "this machine");
}

/// All Yards has the beads of every yard under its name, and says why a yard
/// has none. A press on one opens it in its own yard, whose way back leads to
/// the list, and the list stays the open row in the yard that is shown next.
#[gpui::test]
fn all_yards_lists_every_yard_s_beads_and_opens_each_in_its_own(app: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, file, cx) = on_seven(dir.path(), (&near, &second, &far), app);
    view.update_in(cx, |v, window, cx| {
        let flows = r#"{"travelling": 2, "depots": [{"name": "rows", "flows": [
            {"name": "default", "type": "", "stages": [
                {"stage": "backlog", "beads": [{"bead": "hm-0", "title": "Not begun"}]},
                {"stage": "build", "beads": [{"bead": "hm-1", "title": "Under way"}]}]}],
            "elsewhere": [{"bead": "hm-2", "title": "In no stage"}]}]}"#;
        let flows = serde_json::from_str(flows).unwrap();
        v.model.as_mut().unwrap().flows(flows);
        v.set_mode(Mode::Timetable, window, cx);
    });
    cx.run_until_parked();
    click_on(cx, "row all yards");
    let open_on = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        (open_yard(view, cx), open_row(view, cx).unwrap())
    };
    let here = || "this machine".to_string();
    assert_eq!(open_on(&view, cx), (here(), Selected::AllYards));

    // The rows of two yards, the open one and a held one, each under its yard.
    let tops = [
        "all yards head this machine",
        "all yards bead this machine hm-1",
        "all yards bead this machine hm-2",
        "all yards head second home",
        "all yards bead second home da-1b",
        "all yards head far",
    ]
    .map(|at| bounds_of(cx, at).top());
    assert!(tops.is_sorted(), "{tops:?}");
    assert!(!drawn(cx, "all yards bead this machine hm-0"));

    // A yard too old to tell of its beads, one with none, one that is away,
    // one that refused them and one that was not read yet each say so.
    let said = |yard: &str| measured_text(&format!("all yards line {yard}")).0;
    assert_eq!(said("far"), crate::model::LINES_TOO_OLD);
    view.update(cx, |v, cx| {
        let held = v.held.get_mut("far").unwrap();
        held.model.as_mut().unwrap().flows(Default::default());
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(said("far"), "Nothing in transit");
    let why = view.read_with(cx, |v, _| v.unreached["web-mini"]);
    assert_eq!(said("web-mini"), format!("Not reached: {why}"));
    view.update(cx, |v, cx| {
        let refused = crate::api::Error::Refused {
            code: "forbidden".into(),
            message: "jo may not read them".into(),
        };
        for name in ["far", "second home"] {
            let held = v.held.get_mut(name).unwrap();
            held.model.as_mut().unwrap().flows_failed(&refused);
        }
        v.unreached.remove("web-mini");
        cx.notify();
    });
    cx.run_until_parked();
    let refusal = said("far");
    assert!(refusal.starts_with("The flows could not be read"));
    assert!(refusal.contains("jo may not read them"), "{refusal}");
    assert_eq!(said("web-mini"), "Not read yet");

    // A refusal replaces even rows read earlier, until a fresh read succeeds.
    assert_eq!(said("second home"), refusal);
    assert!(!drawn(cx, "all yards bead second home da-1b"));
    view.update(cx, |v, cx| {
        let mut reply: serde_json::Value = serde_json::from_str(FLOWS).unwrap();
        let flows = serde_json::from_value(reply["result"].take()).unwrap();
        let held = v.held.get_mut("second home").unwrap();
        held.model.as_mut().unwrap().flows(flows);
        cx.notify();
    });
    cx.run_until_parked();

    // A bead of the held yard opens there, and its way back is the list.
    click_on(cx, "all yards bead second home da-1b");
    let there = || "second home".to_string();
    let bead = Selected::Bead("da-1b".into());
    assert_eq!(open_on(&view, cx), (there(), bead));
    view.update_in(cx, |v, window, cx| {
        let back = v.model.as_ref().unwrap().bead_opened_from();
        v.select(back, window, cx);
    });
    assert_eq!(open_on(&view, cx), (there(), Selected::AllYards));
    // So is it in the yard that is opened next.
    cx.simulate_keystrokes("secondary-1");
    assert_eq!(open_on(&view, cx), (here(), Selected::AllYards));
    // One of the open yard opens with no other yard.
    click_on(cx, "all yards bead this machine hm-1");
    let bead = Selected::Bead("hm-1".into());
    assert_eq!(open_on(&view, cx), (here(), bead));

    // A new window remembers the shared row, without reopening the bead.
    assert!(Settings::read(&file).all_yards);
    let (again, cx) = opened_at(env_on(&near, &file), &file, app);
    wait(cx, "the shared row after restart", |cx| {
        open_row(&again, cx) == Some(Selected::AllYards)
    });
    again.update_in(cx, |v, window, cx| v.select(Selected::Arrivals, window, cx));
    assert!(!Settings::read(&file).all_yards);
}
