//! Window tests of the names that stand for stages and flows, whose ids are
//! never lost, and of the reason a row gives where its bead stands still.

use super::*;
use crate::window::ui::measured_text;

/// What the row or button `id` said under the pointer in the frame drawn now.
fn said(cx: &mut VisualTestContext, id: &str) -> String {
    ui::key_tips_forget();
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    ui::key_tip_given(id).unwrap_or_default()
}

/// What was asked of the yard but its reads, and what a window says of itself.
fn writes(yard: &Yard) -> Vec<String> {
    (yard.calls().into_iter())
        .filter(|call| !api::reads(call) && !call.starts_with("Ack"))
        .collect()
}

/// A time of day on 26 December 2026 or `days` after it, in this machine's
/// zone, for `waits::hold_now`.
fn at(days: u64, hour: u32, minute: u32) -> chrono::DateTime<chrono::Local> {
    let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap() + chrono::Days::new(days);
    let time = day.and_hms_opt(hour, minute, 0).unwrap();
    time.and_local_timezone(chrono::Local).latest().unwrap()
}

/// A yard whose beads stand still, and the window on its Lines, at noon.
fn on_shop<'a>(
    yard: &Yard,
    told: bool,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    crate::waits::hold_now(at(0, 12, 0));
    yard.standing_still(told);
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1400.)));
    to_timetable(&view, cx);
    wait(cx, "the depot", |cx| drawn(cx, "row shop"));
    if told {
        wait(cx, "what the events told", |cx| {
            view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                model.wait_of("sh-cap", "new").is_some()
            })
        });
    }
    (view, cx)
}

fn open(view: &Entity<Footplate>, row: Selected, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.select(row, window, cx));
    cx.run_until_parked();
}

fn flow(name: &str, flow_type: &str) -> Selected {
    Selected::Flow("shop".into(), name.into(), flow_type.into())
}

/// The line under the title of a bead's row in a flow's list.
fn row_says(cx: &mut VisualTestContext, bead: &str) -> String {
    assert!(drawn(cx, &format!("flow row {bead}")), "{bead}");
    measured_text(&format!("flow row {bead} meta")).0
}

/// A flow and its stages read by their names in the list, over the track, on
/// the board and in the drawer, each with its id under the pointer, and two
/// stages of one name each with its id beside it.
#[gpui::test]
fn a_line_reads_by_name_with_its_ids_under_the_pointer(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let (view, cx) = on_shop(&yard, true, cx);
    open(&view, flow("starter.default", ""), cx);
    let head = said(cx, "flow head shop starter.default");
    assert!(head.contains("In yardr: starter.default"), "{head}");
    for (stage, name) in [
        ("decide", "Question"),
        ("new", "Build"),
        ("review", "Review"),
        ("review-security", "Security Review"),
        ("approved", "Merge"),
    ] {
        let at = format!("flow group starter.default {stage}");
        let tip = said(cx, &at);
        assert_eq!(measured_text(&format!("{at} name")).0, name);
        assert!(tip.contains(&format!("In yardr: {stage}")), "{tip}");
    }

    // The drawer of a stage.
    view.update(cx, |v, cx| {
        let of = |word: &str| word.to_string();
        v.open_station(of("shop"), of("starter.default"), of(""), of("new"), cx);
    });
    wait(cx, "the drawer", |cx| drawn(cx, "context head"));
    assert_eq!(measured_text("context head").0, "Build");
    assert_eq!(said(cx, "context stage name"), "In yardr: new");
    assert_eq!(said(cx, "context flow name"), "In yardr: starter.default");
    cx.simulate_keystrokes("escape");

    // A person's `approved` is an approval, which another stage is too.
    open(&view, flow("it-ship", "release"), cx);
    view.update(cx, |v, cx| v.set_flow_view(FlowView::Board, cx));
    for (stage, name) in [
        ("new", "Build"),
        ("clear", "Approve (clear)"),
        ("approved", "Approve (approved)"),
        ("land", "Merge"),
        ("closed", "Done"),
    ] {
        let called = view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            let flow = model.flow("shop", "it-ship", "release").unwrap();
            crate::names::stage(&flow.stages, stage)
        });
        assert_eq!(called, name);
        let tip = said(cx, &format!("column it-ship {stage} name"));
        assert!(tip.contains(&format!("In yardr: {stage}")), "{tip}");
    }
    assert_eq!(writes(&yard), Vec::<String>::new());
}

/// Each bead that stands still says why, in what the yard told, and the
/// condition that is not met is under the pointer and on the bead's own pane.
#[gpui::test]
fn a_bead_that_stands_still_says_why(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let (view, cx) = on_shop(&yard, true, cx);
    open(&view, flow("starter.default", ""), cx);
    for (bead, words) in [
        ("sh-load", "waits for the machine, starts by itself"),
        ("sh-seat", "waits for a seat, starts by itself"),
        ("sh-block", "blocked by sh-load"),
        ("sh-pause", "group reviewers is paused"),
        ("sh-route", "no route takes it"),
        ("sh-held", "held by yardmaster"),
    ] {
        let row = row_says(cx, bead);
        assert!(row.contains(words), "{bead}: {row}");
    }
    // A limit that ends today, and one that ends on another day, whatever the
    // hour is.
    for (now, quota, week) in [
        (at(0, 12, 0), " until 23:59", " until 29 Dec 23:59"),
        (at(0, 23, 55), " until 23:59", " until 29 Dec 23:59"),
        (at(1, 0, 5), "", " until 29 Dec 23:59"),
        (at(3, 0, 5), "", " until 23:59"),
    ] {
        crate::waits::hold_now(now);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        for (bead, until) in [("sh-quota", quota), ("sh-week", week)] {
            let row = row_says(cx, bead);
            let words = format!("waits for a usage limit{until}, starts by itself");
            assert!(row.ends_with(&words), "{bead} at {now}: {row}");
        }
    }
    crate::waits::hold_now(at(0, 12, 0));
    let you = row_says(cx, "sh-you");
    assert!(you.contains("waits for you"), "{you}");
    let work = row_says(cx, "sh-work");
    assert!(!work.contains("waits"), "{work}");
    let tip = said(cx, "flow row sh-load");
    assert!(tip.contains("load window is 91% used"), "{tip}");

    let tip = said(cx, "flow row sh-block");
    assert!(tip.contains("Blocked by sh-load"), "{tip}");

    click_on(cx, "flow row sh-load");
    wait(cx, "why it stands", |cx| drawn(cx, "bead still sh-load"));

    // A question to the reader, and a bead of which the yard says nothing.
    open(&view, flow("it-ship", "release"), cx);
    let asks = row_says(cx, "sh-asks");
    assert!(asks.contains("waits for your answer"), "{asks}");
    let cap = row_says(cx, "sh-cap");
    assert!(cap.ends_with("the yard is paused"), "{cap}");
    let quiet = row_says(cx, "sh-quiet");
    assert!(!quiet.contains("wait"), "{quiet}");
    assert_eq!(writes(&yard), Vec::<String>::new());

    // The wait is over as the yard says so, with no read of the row's own.
    open(&view, flow("starter.default", ""), cx);
    yard.emit(&json!({"seq": 21, "kind": "claimed", "bead": "sh-route"}).to_string());
    wait(cx, "the end of the wait", |cx| {
        !row_says(cx, "sh-route").contains("no route")
    });
}

/// A yard that logs no such thing and tells no seats is given no reason.
#[gpui::test]
fn an_older_yard_s_rows_give_no_reason(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let (view, cx) = on_shop(&yard, false, cx);
    open(&view, flow("starter.default", ""), cx);
    for bead in ["sh-load", "sh-quota", "sh-seat", "sh-pause", "sh-route"] {
        let row = row_says(cx, bead);
        assert!(!row.contains("wait") && !row.contains("paused"), "{row}");
        assert!(!row.contains("route"), "{row}");
        assert_eq!(said(cx, &format!("flow row {bead}")), "");
    }
    // What `Flows` itself remarks is said by any yard.
    assert!(row_says(cx, "sh-block").contains("blocked by sh-load"));
    assert_eq!(writes(&yard), Vec::<String>::new());
}

/// Go to… finds a flow by its name and by its id, and leads to the one flow.
#[gpui::test]
fn a_flow_is_found_by_its_name_and_by_its_id(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let (view, cx) = on_shop(&yard, true, cx);
    for typed in ["code change with", "it-ship"] {
        open(&view, Selected::Arrivals, cx);
        cx.simulate_keystrokes("secondary-k");
        assert!(drawn(cx, "go to"));
        cx.simulate_input(typed);
        assert!(drawn(cx, "go row shop › it-ship"), "{typed}");
        assert!(said(cx, "go row shop › it-ship").contains("it-ship"));
        cx.simulate_keystrokes("enter");
        assert_eq!(open_row(&view, cx), Some(flow("it-ship", "release")));
    }
    // So is a bead in the switcher, by both words for its stage.
    let told = view.read_with(cx, |v, _| {
        let model = v.model.as_ref().unwrap();
        (model.beads_told().iter())
            .find(|told| told.bead == "sh-route")
            .map(|told| told.about.map(str::to_string))
            .unwrap()
    });
    assert!(told.contains(&"review-security".into()) && told.contains(&"Security Review".into()));
}

/// Routing reads by name, and what is copied there is what yardr takes.
#[gpui::test]
fn routing_reads_by_name_and_copies_the_id(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let (view, cx) = on_shop(&yard, true, cx);
    click_on(cx, "agents tile");
    click_on(cx, "agents entry routing");
    wait(cx, "the depot", |cx| drawn(cx, "routing depot shop"));
    let wide = said(cx, "agents stage decide");
    assert!(wide.contains("In yardr: decide"), "{wide}");
    click_on(cx, "routing depot shop");
    wait(cx, "the depot's line", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().routing_line("shop").is_some()
        })
    });
    assert_eq!(
        said(cx, "routing line /starter.default name"),
        "In yardr: starter.default"
    );
    assert_eq!(said(cx, "routing stage /new called"), "In yardr: new");
    assert_eq!(
        said(cx, "routing stage release/approved called"),
        "In yardr: approved"
    );
    cx.simulate_keystrokes("down secondary-c");
    let copied = |cx: &mut VisualTestContext| cx.read_from_clipboard().and_then(|it| it.text());
    assert_eq!(copied(cx).as_deref(), Some("yardr route list --depot shop"));
    // Yard-wide routes and a group, by what yardr calls them.
    click_on(cx, "agents stage decide");
    cx.simulate_keystrokes("down secondary-c");
    assert_eq!(copied(cx).as_deref(), Some(agents::ROUTES_COMMAND));
    assert_eq!(writes(&yard), Vec::<String>::new());
}

/// At the window's floor the longest names stand inside their row, and a
/// bead's reason still begins in view, and is whole under the pointer and
/// beside the page.
#[gpui::test]
fn the_longest_names_stand_in_the_narrowest_window(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let (view, cx) = on_shop(&yard, true, cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(1400.)));
    open(&view, flow("starter.default", ""), cx);
    let inside = |cx: &mut VisualTestContext, at: &str| {
        let bounds = bounds_of(cx, at);
        assert!(
            bounds.left() >= px(0.) && bounds.right() <= px(WINDOW_MIN),
            "{at}: {bounds:?}"
        );
        assert!(bounds.size.width > px(0.), "{at}");
        bounds
    };
    let head = inside(cx, "flow group starter.default review-security");
    let name = measured_text("flow group starter.default review-security name").1;
    assert!(name.right() <= head.right(), "{name:?} {head:?}");
    for bead in ["sh-route", "sh-quota", "sh-week", "sh-load"] {
        let row = inside(cx, &format!("flow row {bead}"));
        let (title, meta) = (
            inside(cx, &format!("flow row {bead} title")),
            inside(cx, &format!("flow row {bead} meta")),
        );
        assert!(
            title.right() <= meta.left() || title.bottom() <= meta.top(),
            "{bead}"
        );
        assert!(meta.right() <= row.right(), "{bead}: {meta:?} {row:?}");
    }
    let whole = "Waits for a usage limit until 29 Dec 23:59, starts by itself";
    let cut = row_says(cx, "sh-week");
    assert!(cut.contains("waits for"), "{cut}");
    assert!(cut.ends_with('…'), "{cut}");
    // The row is as wide as it is drawn, and the reason has its whole share.
    let (row, meta) = (
        inside(cx, "flow row sh-week"),
        inside(cx, "flow row sh-week meta"),
    );
    let share = f32::from(meta.size.width) / f32::from(row.size.width);
    assert!((share - 0.45).abs() < 0.005, "{meta:?} {row:?}");
    let tip = said(cx, "flow row sh-week");
    assert!(tip.contains(whole), "{tip}");
    click_on(cx, "flow row sh-week");
    wait(cx, "why it stands", |cx| drawn(cx, "bead still sh-week"));
    assert_eq!(measured_text("bead still sh-week").0, whole);
    cx.simulate_keystrokes("escape");
    open(&view, flow("it-ship", "release"), cx);
    inside(cx, "flow head shop it-ship");
    inside(cx, "flow group it-ship land");
}
