//! Window tests of Routing's depots: every route of the yard by depot, line
//! and stage, what the page says where the yard has not said it, and the way
//! from a stage to Lines and back.

use super::menus_at::{a_yard_of_bands, on_the_page};
use super::*;
use crate::fake::RoutedDepot;
use crate::window::routing::{RoutingAt, Served, depot_lines, routing_words};

/// A line of six stages, the last its end.
const LINE: &[&str] = &["backlog", "new", "review", "approved", "land", "merged!"];
/// One of two that shares `new` with it.
const FIX: &[&str] = &["new", "fix", "merged!"];

/// The groups of these yards: agents, one of them paused, people, a script
/// and another yard.
fn groups() -> Value {
    json!([
        {"name": "builders", "runner": "herdr", "limit": 3,
         "config": {"kind": "claude", "model": "opus"}},
        {"name": "codex-builders", "runner": "herdr", "limit": 0, "config": {"kind": "codex"}},
        {"name": "web-builders", "runner": "herdr", "limit": 0, "config": {"kind": "claude"}},
        {"name": "elders", "runner": "manual", "limit": 1, "config": {}, "members": ["jo", "sam"]},
        {"name": "lander", "runner": "exec", "limit": 1, "config": {}},
        {"name": "north", "runner": "peer", "limit": 1, "config": {"peer": "north"}}])
}

/// A route of `depot`'s own to `group`, which takes a bead now.
fn own(id: &str, depot: &str, stage: &str, group: &str) -> Value {
    json!({"id": id, "stage": stage, "depot": depot, "group": group,
        "now": [{"group": group, "state": "takes"}]})
}

/// One of the yard's.
fn wide(id: &str, stage: &str, group: &str) -> Value {
    let mut route = own(id, "", stage, group);
    route.as_object_mut().unwrap().remove("depot");
    route
}

/// The route `route` with `more` set in it.
fn with(mut route: Value, more: Value) -> Value {
    for (key, value) in more.as_object().unwrap() {
        route[key] = value.clone();
    }
    route
}

/// A yard with these depots and routes.
fn a_yard_routed(depots: &[RoutedDepot<'_>], routes: Value) -> Yard {
    let yard = a_yard_of_bands();
    yard.routed(&groups(), depots, &routes);
    yard
}

const WEB: RoutedDepot<'static> = ("web", &[("default", "", LINE)]);
const API: RoutedDepot<'static> = ("api", &[("default", "", LINE)]);

/// Opens Routing on `depot`, once its line was read.
fn on_depot<'a>(
    yard: &Yard,
    depot: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = on_the_page(yard, "routing", &format!("routing depot {depot}"), cx);
    click_on(cx, &format!("routing depot {depot}"));
    line_read(&view, depot, cx);
    (view, cx)
}

fn line_read(view: &Entity<Footplate>, depot: &str, cx: &mut VisualTestContext) {
    wait(cx, "the depot's line", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.routing_line(depot).is_some())
        })
    });
    cx.run_until_parked();
}

/// What was asked of the yard but its reads.
fn writes(yard: &Yard) -> Vec<String> {
    (yard.calls().into_iter())
        // The asks a person saw are marked as such whatever page is open.
        .filter(|call| !api::reads(call) && call != "AckUserInbox")
        .collect()
}

fn at(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<RoutingAt> {
    view.read_with(cx, |v, _| v.routing_at())
}

/// A yard-wide route to people alone beside the depots' own is no yard
/// without routes: the page shows them.
#[gpui::test]
fn a_yard_wide_route_to_people_hides_no_depot_s_routes(cx: &mut TestAppContext) {
    let yard = a_yard_routed(
        &[WEB, API],
        json!([
            with(
                wide("r-all", "backlog", "elders"),
                json!({"originator": "any"})
            ),
            own("r-web", "web", "new", "builders")
        ]),
    );
    let (view, cx) = on_the_page(&yard, "routing", "agents content", cx);
    assert!(!drawn(cx, "agents routes none"));
    // Its own routes are listed, the ones to people among them, and a press
    // leads to each depot's.
    assert_eq!(at(&view, cx), Some(RoutingAt::Wide("backlog".into())));
    assert!(drawn(cx, "agents route r-all link 0 is: people: jo, sam"));
    assert!(drawn(cx, "agents route r-all whose: Everyone's beads"));
    click_on(cx, "routing depot web");
    line_read(&view, "web", cx);
    assert!(drawn(cx, "routing stage /new link 0 name: builders"));
    assert!(drawn(cx, "routing stage /new scope: This depot's own"));
    assert!(drawn(cx, "routing stage /backlog scope: Yard-wide"));
}

/// The depots of a yard with no yard-wide route: 8, one of them with two
/// lines, and 72 routes of their own.
fn many() -> (Vec<RoutedDepot<'static>>, Value) {
    const TWO: RoutedDepot<'static> = ("d0", &[("default", "", LINE), ("fixes", "bug", FIX)]);
    let one = |name| (name, &[("default", "", LINE)] as &[_]);
    let depots = vec![
        TWO,
        one("d1"),
        one("d2"),
        one("d3"),
        one("d4"),
        one("d5"),
        one("d6"),
        one("d7"),
    ];
    let mut routes = Vec::new();
    for (depot, _) in &depots {
        for stage in &LINE[..5] {
            routes.push(own(&format!("{depot}-{stage}"), depot, stage, "builders"));
        }
        for (label, n) in [("docs", 0), ("eyes", 1), ("hard", 2), ("easy", 3)] {
            let route = own(&format!("{depot}-l{n}"), depot, "new", "elders");
            routes.push(with(route, json!({"label": label})));
        }
    }
    (depots, json!(routes))
}

/// A yard that has its routes in its depots alone shows each depot with its
/// lines, a stage a row in the line's order, and counts routes, depots and
/// lines each as what they are, in the entry and in the page's head.
#[gpui::test]
fn a_yard_of_depot_routes_alone_shows_every_one_of_them(cx: &mut TestAppContext) {
    let (depots, routes) = many();
    let yard = a_yard_routed(&depots, routes);
    let (view, cx) = on_the_page(&yard, "routing", "routing depot d0", cx);
    line_read(&view, "d0", cx);
    assert!(!drawn(cx, "agents routes none") && !drawn(cx, "routing label wide"));
    assert_eq!(at(&view, cx), Some(RoutingAt::Depot("d0".into())));
    let words = view.read_with(cx, |v, _| routing_words(v.model.as_ref().unwrap()));
    assert_eq!(
        words.as_deref(),
        Some("72 routes \u{b7} 8 depots \u{b7} 9 lines")
    );
    assert!(drawn(
        cx,
        "agents quiet: 9 routes of its own \u{b7} 2 lines"
    ));
    // Both lines, the depot's own first, each stage under the one before.
    let mut last = bounds_of(cx, "agents head stage").bottom();
    for (line, flow_type, stages) in [("default", "", LINE), ("fixes", "bug", FIX)] {
        let title = bounds_of(cx, &format!("routing line {flow_type}/{line}"));
        assert!(last <= title.top() + px(1.), "{line}: {title:?} {last:?}");
        last = title.bottom();
        for stage in stages {
            let stage = stage.trim_end_matches('!');
            let row = bounds_of(cx, &format!("routing stage {flow_type}/{stage}"));
            assert!(last <= row.top() + px(1.), "{stage}: {row:?} {last:?}");
            last = row.bottom();
        }
    }
    // Each head stands over its column.
    for part in ["name", "links", "route"] {
        let head = bounds_of(
            cx,
            &format!("routing head {}", part.replace("name", "stage")),
        );
        let cell = bounds_of(cx, &format!("routing stage /new {part}"));
        assert!(
            (head.left() - cell.left()).abs() < px(1.),
            "{part}: {head:?} {cell:?}"
        );
    }
    // Every depot is a row with how many routes are its own, and every route
    // is on its depot's page.
    for (depot, _) in &depots {
        assert!(
            drawn(cx, &format!("routing depot {depot} count")),
            "{depot}"
        );
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            let (lines, rest) = depot_lines(model, depot);
            let mut ids: Vec<&str> = (lines.iter().flat_map(|line| &line.stages))
                .flat_map(|stage| &stage.routes)
                .chain(&rest)
                .map(|route| route.id.as_str())
                .collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), 9, "{depot}");
        });
    }
    assert!(writes(&yard).is_empty(), "{:?}", writes(&yard));
}

/// A yard with yard-wide routes alone serves each depot by them; its page
/// for them is what it was.
#[gpui::test]
fn a_yard_wide_route_serves_every_depot(cx: &mut TestAppContext) {
    let yard = a_yard_routed(
        &[WEB, API],
        json!([
            wide("r-new", "new", "builders"),
            wide("r-land", "land", "lander")
        ]),
    );
    let (view, cx) = on_depot(&yard, "api", cx);
    assert!(drawn(
        cx,
        "agents quiet: no routes of its own \u{b7} 1 line"
    ));
    for (stage, group) in [("new", "builders"), ("land", "lander")] {
        let row = format!("routing stage /{stage}");
        assert!(drawn(cx, &format!("{row} link 0 name: {group}")), "{stage}");
        assert!(drawn(cx, &format!("{row} scope: Yard-wide")), "{stage}");
        assert!(drawn(cx, &format!("{row} link 0 state: Takes now")));
    }
    assert!(drawn(cx, "routing stage /land link 0 is: a script"));
    // Its menu leads to the yard-wide route, where it can be edited.
    click_on(cx, "routing stage /new menu");
    click_on(cx, "routing stage /new menu wide");
    assert_eq!(at(&view, cx), Some(RoutingAt::Wide("new".into())));
    assert!(drawn(cx, "agents route r-new walked"));
}

/// What stands at a stage: who takes the operator's plain task by which
/// route, whose beads it takes, that nobody does, that the line ends. The
/// others open under it in the yard's order.
#[gpui::test]
fn a_stage_says_who_works_it_and_whose_beads_go_there(cx: &mut TestAppContext) {
    let yard = a_yard_routed(
        &[WEB, API],
        json!([
            with(wide("w-p0", "new", "builders"), json!({"bead_priority": 0})),
            with(own("o-bug", "web", "new", "elders"), json!({"type": "bug"})),
            with(
                own("o-docs", "web", "new", "elders"),
                json!({"label": "docs"})
            ),
            with(
                own("o-new", "web", "new", "builders"),
                json!({
                "when": "Weekly<80", "else": [{"name": "codex-builders", "when": "5h<90"},
                    {"name": "north"}, {"name": "wait"}],
                "now": [{"group": "builders", "state": "held", "why":
                    "Claude's Weekly window is 91% used, the route asks under 80"},
                    {"group": "codex-builders", "state": "paused"},
                    {"group": "north", "state": "takes"}]})
            ),
            wide("w-new", "new", "elders"),
            with(
                own("o-sam", "web", "review", "elders"),
                json!({"originator": "sam"})
            ),
            with(
                wide("w-app", "approved", "elders"),
                json!({"originator": "any"})
            ),
            wide("w-land", "land", "{depot}-builders")
        ]),
    );
    let (view, cx) = on_depot(&yard, "web", cx);
    let new = "routing stage /new";
    // The chain in order, each link with its condition, what the yard says
    // of it and what it is, and the wait at its end.
    for says in [
        "link 0 name: builders",
        "link 0 when: Weekly<80",
        "link 0 state: Held \u{b7} Weekly 91%",
        "link 0 is: Claude Code \u{b7} opus",
        "link 1 state: Paused",
        "link 1 when: 5h<90",
        "link 2 is: another yard: north",
        "link 2 state: Takes now",
        "waits",
        "scope: This depot's own",
        "whose: Only the operator's beads",
        "before: In place of the yard-wide one",
        "more",
    ] {
        assert!(drawn(cx, &format!("{new} {says}")), "{says}");
    }
    // Opened, the routes stand in the order the yard tries them, without the
    // one that is set aside.
    assert!(!drawn(cx, "routing stage /new routes"));
    click_on(cx, "routing stage /new more");
    let tops: Vec<_> = (["w-p0", "o-bug", "o-docs", "o-new"].iter())
        .map(|id| bounds_of(cx, &format!("{new} {id}")).top())
        .collect();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    assert!(!drawn(cx, "routing stage /new w-new"));
    assert!(drawn(cx, "routing stage /new o-docs takes: Label docs"));
    assert!(drawn(cx, "routing stage /new w-p0 takes: P0 beads"));
    assert!(view.read_with(cx, |v, _| v.agents_shown()));
    // A route of sam's alone takes none of the operator's plain tasks.
    assert!(drawn(cx, "routing stage /review says"));
    click_on(cx, "routing stage /review more");
    assert!(drawn(
        cx,
        "routing stage /review o-sam whose: Only sam's beads"
    ));
    assert!(drawn(cx, "routing stage /approved whose: Everyone's beads"));
    // A template has the depot's name, is paused as its group is, and no
    // verdict of the yard's on a group there is none of.
    assert!(drawn(cx, "routing stage /land link 0 name: web-builders"));
    assert!(drawn(cx, "routing stage /land link 0 state: Paused"));
    // The yard-wide one says where it is set aside.
    view.update(cx, |v, cx| {
        v.show_routing(RoutingAt::Wide("new".into()), cx)
    });
    cx.run_until_parked();
    assert!(drawn(cx, "agents route w-new aside: Set aside in web"));
    assert!(!drawn(cx, "agents route w-p0 aside: Set aside in web"));
}

/// A stage no route serves says so, but the one that ends the line.
#[gpui::test]
fn a_stage_with_no_route_says_that_its_beads_wait(cx: &mut TestAppContext) {
    let yard = a_yard_routed(&[WEB], json!([own("o-new", "web", "new", "builders")]));
    let (view, cx) = on_depot(&yard, "web", cx);
    assert!(drawn(cx, "routing stage /review says"));
    let served = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let (lines, _) = depot_lines(v.model.as_ref().unwrap(), "web");
            (lines[0].stages.iter())
                .map(|stage| format!("{:?}", stage.served))
                .collect::<Vec<_>>()
        })
    };
    let nobody = format!("{:?}", Served::Nobody);
    let ends = format!("{:?}", Served::Ends);
    let is = [&nobody, "Route(0)", &nobody, &nobody, &nobody, &ends];
    assert_eq!(served(cx), is);
}

/// A yard from before `now` shows the routes with no verdict, and one with
/// no `Line` call the groups its flows name and the depot's own routes.
#[gpui::test]
fn an_older_yard_s_routes_stand_with_no_verdict(cx: &mut TestAppContext) {
    let yard = a_yard_routed(
        &[WEB],
        json!([
        {"id": "o-new", "stage": "new", "depot": "web", "group": "builders"}]),
    );
    let (_, cx) = on_depot(&yard, "web", cx);
    assert!(drawn(cx, "routing stage /new link 0 name: builders"));
    assert!(!drawn(cx, "routing stage /new link 0 state"));

    let yard = a_yard_routed(&[WEB], json!([own("o-new", "web", "new", "builders")]));
    let gone = r#"{"error": {"code": "error", "message": "no such method Line"}}"#;
    yard.answer_for("Line", "depot", "web", gone);
    let (_, cx) = on_the_page(&yard, "routing", "routing line too old", cx);
    assert!(drawn(cx, "routing stage /new link 0 name: builders"));
    assert!(!drawn(cx, "routing stage /new scope: This depot's own"));
    assert!(!drawn(cx, "routing stage /new link 0 state"));
    // Its own route is there to see, and a stage that has none still says so.
    click_on(cx, "routing stage /new more");
    assert!(drawn(cx, "routing stage /new o-new link 0 name: builders"));
    assert!(drawn(cx, "routing stage /review says"));
}

/// `yard` as the thread that follows it reads it, with no route in it yet.
fn fresh_state(yard: &Yard) -> crate::model::State {
    match crate::session::load(&yard.client(), "jo") {
        Ok(state) => state,
        Err(_) => panic!("the yard could not be read"),
    }
}

/// The rows, the ones an earlier read left among them, and what the page says
/// over or in place of them: each state is told by an element no other has.
const STATES: [&str; 6] = [
    "agents asking",
    "agents notice",
    "agents routes none",
    "agents too old",
    "routing not operator",
    "routing stage /new",
];

fn states(cx: &mut VisualTestContext) -> Vec<&'static str> {
    (STATES.into_iter())
        .filter(|selector| drawn(cx, selector))
        .collect()
}

/// Asked, failed, no routes, too old and not the operator never look alike,
/// and "No Routes" stands only where the yard said it has none.
#[gpui::test]
fn what_the_page_cannot_show_it_says_each_in_its_own_way(cx: &mut TestAppContext) {
    // Asked, and no answer yet: drawn with no turn of the executor, which
    // would run the held call where it stands.
    let yard = a_yard_routed(&[WEB], json!([own("o-new", "web", "new", "builders")]));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the routes", |cx| routes_of(&view, cx).is_some());
    yard.hold_calls("Routes");
    let state = fresh_state(&yard);
    view.update_in(cx, |v, window, cx| {
        v.model = None;
        v.told(Update::Up(Box::new(state)), cx);
        v.open_entry(YardEntry::Routing, window, cx);
    });
    let asked = STATES.map(|state| drawn_untick(cx, state));
    assert_eq!(asked, STATES.map(|state| state == "agents asking"));
    yard.release_calls("Routes");
    wait(cx, "the depot", |cx| drawn(cx, "routing stage /new"));
    assert_eq!(states(cx), ["routing stage /new"]);

    // A read that fails keeps what was read, and Try Again asks once more.
    let failed = r#"{"error": {"code": "error", "message": "the store is locked"}}"#;
    let routes = yard.scripted_result("Routes", None).unwrap();
    yard.answer("Routes", failed);
    yard.emit(r#"{"seq": 21, "kind": "route_set", "actor": "yard", "data": {}}"#);
    wait(cx, "the failure", |cx| drawn(cx, "agents notice"));
    assert_eq!(states(cx), ["agents notice", "routing stage /new"]);
    assert!(drawn(cx, "routing kept"));
    yard.answer("Routes", &json!({ "result": routes }).to_string());
    click_on(cx, "routing again");
    wait(cx, "the routes", |cx| !drawn(cx, "agents notice"));
    assert_eq!(states(cx), ["routing stage /new"]);

    // So does a read of the depot's line, whose routes stand meanwhile.
    yard.answer_for("Line", "depot", "web", failed);
    yard.emit(r#"{"seq": 22, "kind": "flow_set", "actor": "yard", "data": {}}"#);
    wait(cx, "the line's failure", |cx| drawn(cx, "agents notice"));
    assert_eq!(states(cx), ["agents notice", "routing stage /new"]);
    assert!(drawn(cx, "routing stage /new scope: This depot's own"));

    // One that never had an answer.
    let yard = a_yard_routed(&[WEB], json!([]));
    yard.answer("Routes", failed);
    let (_, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the view", |cx| drawn(cx, "agents tile"));
    click_on(cx, "agents tile");
    wait(cx, "the entry", |cx| drawn(cx, "agents entry routing"));
    click_on(cx, "agents entry routing");
    wait(cx, "the failure", |cx| drawn(cx, "agents notice"));
    assert_eq!(states(cx), ["agents notice"]);
    assert!(!drawn(cx, "routing kept"));

    // One without a route, one without the call, and one whose operator the
    // person is not.
    let yard = a_yard_routed(&[WEB], json!([]));
    let (_, cx) = on_the_page(&yard, "routing", "agents routes none", cx);
    assert_eq!(states(cx), ["agents routes none"]);
    let yard = a_yard_routed(&[WEB], json!([]));
    let gone = r#"{"error": {"code": "error", "message": "no such method Routes"}}"#;
    yard.answer("Routes", gone);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the refusal", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(Model::routes_unserved)
        })
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry routing");
    assert_eq!(states(cx), ["agents too old"]);
    let yard = a_yard_routed(&[WEB], json!([own("o-new", "web", "new", "builders")]));
    yard.answer("Settings", r#"{"result": {"operator": "sam"}}"#);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    click_on(cx, "agents tile");
    assert!(!drawn(cx, "agents entry routing"));
    view.update(cx, |v, cx| {
        v.agents_entry = YardEntry::Routing;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(states(cx), ["routing not operator"]);
    assert!(yard.asked("Routes").is_empty() && yard.asked("Line").is_empty());
}

/// A press on a stage opens that depot's line and that stage in Lines, where
/// two depots have a stage of the name; the way back leads to where Routing
/// stood. Nothing of it writes.
#[gpui::test]
fn a_stage_opens_in_lines_and_the_way_back_keeps_the_place(cx: &mut TestAppContext) {
    let (depots, routes) = many();
    let yard = a_yard_routed(&depots, routes);
    let (view, cx) = on_depot(&yard, "d0", cx);
    cx.simulate_resize(gpui::size(px(1100.), px(560.)));
    cx.run_until_parked();
    let scroll =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_routes_scroll.offset().y);
    // The keys walk the stages over both lines; the last needs a scroll.
    for _ in 0..8 {
        cx.simulate_keystrokes("down");
    }
    cx.run_until_parked();
    let left = scroll(cx);
    assert!(left < px(0.), "{left:?}");
    let opened = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let stage = match v.context.as_ref().map(|open| open.subject.clone()) {
                Some(crate::model::ContextSubject::Stage {
                    depot,
                    flow,
                    flow_type,
                    stage,
                }) => Some([depot, flow, flow_type, stage]),
                _ => None,
            };
            (v.mode(), v.agents_shown(), stage)
        })
    };
    let stage = |parts: [&str; 4]| (Mode::Timetable, false, Some(parts.map(String::from)));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(opened(cx), stage(["d0", "fixes", "bug", "fix"]));
    let flow = Selected::Flow("d0".into(), "fixes".into(), "bug".into());
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()),
        Some(flow)
    );
    // Esc leads back to the page, its place and its row.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(at(&view, cx), Some(RoutingAt::Depot("d0".into())));
    assert!(view.read_with(cx, |v, _| v.agents_shown()));
    assert_eq!(scroll(cx), left);
    assert!(drawn(cx, "routing stage bug/fix walked"));

    // By a press, in another depot that has the stage too, and back by the
    // drawer's button.
    view.update(cx, |v, cx| {
        v.show_routing(RoutingAt::Depot("d3".into()), cx)
    });
    line_read(&view, "d3", cx);
    click_on(cx, "routing stage /new name");
    cx.run_until_parked();
    assert_eq!(opened(cx), stage(["d3", "default", "", "new"]));
    click_on(cx, "context to routing");
    cx.run_until_parked();
    assert_eq!(at(&view, cx), Some(RoutingAt::Depot("d3".into())));
    // A drawer that was opened in Lines itself leads nowhere but shut.
    click_on(cx, "routing stage /new name");
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        v.open_station(
            "d3".into(),
            "default".into(),
            "".into(),
            "review".into(),
            cx,
        )
    });
    cx.run_until_parked();
    assert!(!drawn(cx, "context to routing"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(opened(cx), (Mode::Timetable, false, None));
    // Nor does one that Routing opened, once it was shut and Lines opened
    // that stage itself.
    view.update_in(cx, |v, window, cx| {
        v.open_entry(YardEntry::Routing, window, cx)
    });
    click_on(cx, "routing stage /new name");
    wait(cx, "the way back", |cx| drawn(cx, "context to routing"));
    view.update(cx, |v, cx| {
        v.shut_context(cx);
        v.open_station("d3".into(), "default".into(), "".into(), "new".into(), cx)
    });
    cx.run_until_parked();
    assert!(!drawn(cx, "context to routing"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(opened(cx), (Mode::Timetable, false, None));
    assert!(writes(&yard).is_empty(), "{:?}", writes(&yard));
}

/// The keys and the menu of a depot's page change no route: Open Stage, Show
/// Group and Copy Command, and no Edit, Delete or New.
#[gpui::test]
fn a_depot_s_page_has_no_edit(cx: &mut TestAppContext) {
    let yard = a_yard_routed(
        &[WEB],
        json!([
            own("o-new", "web", "new", "builders"),
            own("o-land", "web", "land", "lander")
        ]),
    );
    let (view, cx) = on_depot(&yard, "web", cx);
    assert!(!drawn(cx, "agents new route"));
    cx.simulate_keystrokes("down down .");
    wait(cx, "the menu", |cx| {
        drawn(cx, "routing stage /new menu list")
    });
    for item in ["open", "group", "copy"] {
        assert!(
            drawn(cx, &format!("routing stage /new menu {item}")),
            "{item}"
        );
    }
    let labels = view.read_with(cx, |v, _| {
        (v.stage_menu("/new").unwrap().into_iter())
            .map(|entry| entry.label)
            .collect::<Vec<_>>()
    });
    assert_eq!(labels, ["Open Stage", "Show Group", "Copy Command"]);
    cx.simulate_keystrokes("escape n secondary-backspace");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| {
        v.agents_route_editing.is_none() && v.agents_route_confirm.is_none()
    }));
    cx.simulate_keystrokes("secondary-c");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("yardr route list --depot web"));
    // A script is no agent group to show; an agents' one is.
    assert_eq!(view.read_with(cx, |v, _| v.stage_group("/land")), None);
    cx.simulate_keystrokes("g");
    assert_eq!(agents_entry(&view, cx), YardEntry::Groups);
    assert!(drawn(cx, "agents group builders walked"));
    assert!(writes(&yard).is_empty(), "{:?}", writes(&yard));
}

/// A yard-wide route is edited as ever beside the depots' pages: what is
/// typed waits while one is looked at, and the save is the one write.
#[gpui::test]
fn a_yard_wide_route_is_edited_beside_the_depots(cx: &mut TestAppContext) {
    let yard = a_yard_routed(
        &[WEB],
        json!([
            wide("w-new", "new", "builders"),
            own("o-rev", "web", "review", "elders")
        ]),
    );
    let (view, cx) = on_the_page(&yard, "routing", "agents route w-new", cx);
    cx.simulate_keystrokes("down enter");
    wait(cx, "the panel", |cx| {
        drawn(cx, "agents route w-new edit panel") || {
            view.read_with(cx, |v, _| v.agents_route_editing.is_some())
        }
    });
    let fields = view.read_with(cx, |v, _| {
        v.agents_route_editing.as_ref().unwrap().links[0]
            .when
            .clone()
    });
    cx.update(|window, cx| {
        fields.update(cx, |field, cx| field.set_value("5h<90", window, cx));
    });
    cx.run_until_parked();
    click_on(cx, "routing depot web");
    line_read(&view, "web", cx);
    assert!(!view.read_with(cx, |v, _| v.route_panel_shown()));
    assert!(writes(&yard).is_empty());
    click_on(cx, "agents stage new");
    assert!(view.read_with(cx, |v, _| v.route_panel_shown()));
    view.update(cx, |v, cx| v.save_route_edit(cx));
    wait(cx, "the save", |_| yard.asked("PutRoute").len() == 1);
    let sent = yard.asked("PutRoute").remove(0);
    assert_eq!(
        (&sent["id"], &sent["edit"]["group"]),
        (
            &json!("w-new"),
            &json!({"name": "builders", "when": "5h<90"})
        )
    );
}

/// Another yard keeps Routing open, on the depot of the name it has too and
/// else on its first, and nothing of the yard before is drawn while it is
/// asked; a read that is out goes to the yard it was made for.
#[gpui::test]
fn another_yard_keeps_routing_open_and_draws_nothing_of_the_one_before(cx: &mut TestAppContext) {
    let near = a_yard_routed(
        &[API, WEB],
        json!([
            own("n-api", "api", "new", "builders"),
            own("n-web", "web", "new", "builders")
        ]),
    );
    let far = Yard::start();
    a_second_yard_of_jo(&far);
    far.answer("Providers", &providers_answer(""));
    far.answer(
        "ProviderStatus",
        &status_answer(json!([]), status_kinds(), json!([]), json!([])),
    );
    far.routed(
        &groups(),
        &[("docs", &[("default", "", LINE)]), WEB],
        &json!([own("f-web", "web", "new", "elders")]),
    );
    let dir = tempfile::tempdir().unwrap();
    let file = two_yards(dir.path(), &far);
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the reads", |cx| routes_of(&view, cx).is_some());
    view.update_in(cx, |v, window, cx| {
        v.open_entry(YardEntry::Routing, window, cx);
        v.show_routing(RoutingAt::Depot("web".into()), cx);
    });
    line_read(&view, "web", cx);
    cx.simulate_keystrokes("down down");
    assert!(drawn(cx, "routing stage /new link 0 name: builders"));
    let switch = |to: &'static str, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.switch_to(to, window, cx));
        cx.run_until_parked();
    };
    // While the other is asked: its page, with nothing of this one's. A read
    // of this one's line is out meanwhile, whose answer is this one's.
    let state = fresh_state(&far);
    far.hold_calls("Routes");
    near.hold_calls("Line");
    view.update_in(cx, |v, window, cx| {
        v.change(cx, Model::ask_routing);
        v.switch_to("second home", window, cx);
        v.model = None;
        v.told(Update::Up(Box::new(state)), cx);
    });
    assert!(drawn_untick(cx, "agents asking"));
    assert!(!drawn_untick(cx, "routing depot api") && !drawn_untick(cx, "routing stage /new"));
    assert_eq!(
        view.read_with(cx, |v, _| v.agents_entry),
        YardEntry::Routing
    );
    near.release_calls("Line");
    far.release_calls("Routes");
    wait(cx, "the other yard's routes", |cx| {
        drawn(cx, "routing depot docs")
    });
    line_read(&view, "web", cx);
    // The depot of that name, and the stage that was walked to.
    assert_eq!(at(&view, cx), Some(RoutingAt::Depot("web".into())));
    assert!(drawn(cx, "routing stage /new link 0 name: elders"));
    assert!(drawn(cx, "routing stage /new walked"));
    assert!(!drawn(cx, "routing depot api"));
    // One the first has not: its first, and back the pick stands.
    view.update(cx, |v, cx| {
        v.show_routing(RoutingAt::Depot("docs".into()), cx)
    });
    switch("this machine", cx);
    wait(cx, "the first yard", |cx| drawn(cx, "routing depot api"));
    assert_eq!(at(&view, cx), Some(RoutingAt::Depot("api".into())));
    line_read(&view, "api", cx);
    switch("second home", cx);
    wait(cx, "the second", |cx| drawn(cx, "routing depot docs"));
    assert_eq!(at(&view, cx), Some(RoutingAt::Depot("docs".into())));
    for yard in [&near, &far] {
        assert!(writes(yard).is_empty(), "{:?}", writes(yard));
    }
}

/// In the smallest window a stage stands over its groups and its route, and
/// nothing leaves the pane.
#[gpui::test]
fn a_narrow_pane_stacks_a_stage(cx: &mut TestAppContext) {
    let (depots, routes) = many();
    let yard = a_yard_routed(&depots, routes);
    let (_, cx) = on_depot(&yard, "d0", cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    cx.run_until_parked();
    let page = bounds_of(cx, "agents content");
    let row = "routing stage /new";
    let [name, links, route, menu] =
        ["name", "links", "route", "menu"].map(|part| bounds_of(cx, &format!("{row} {part}")));
    assert!(name.bottom() <= links.top() + px(1.) && links.bottom() <= route.top() + px(1.));
    for part in [name, links, route, menu] {
        assert!(
            page.left() <= part.left() && part.right() <= page.right(),
            "{part:?}"
        );
    }
}

/// There a yard-wide stage keeps its own name in the head, and a group's name
/// beside a condition longer than the pane, which goes under it whole.
#[gpui::test]
fn a_narrow_pane_keeps_every_name_beside_a_long_condition(cx: &mut TestAppContext) {
    let when = "Weekly<target+10,machine.load<80,machine.mem<90,machine.swap<80";
    let yard = a_yard_routed(
        &[WEB],
        json!([with(
            wide("w-new", "new", "builders"),
            json!({"when": when})
        )]),
    );
    let (_, cx) = on_the_page(&yard, "routing", "agents route w-new", cx);
    let wide = bounds_of(cx, "agents route w-new link 0 name: builders").size;
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    cx.run_until_parked();
    let page = bounds_of(cx, "agents content");
    let name = bounds_of(cx, "agents route w-new link 0 name: builders");
    let condition = bounds_of(cx, &format!("agents route w-new link 0 when: {when}"));
    assert_eq!(name.size.width, wide.width);
    assert!(name.bottom() <= condition.top() + px(1.));
    assert!(condition.right() <= page.right() && condition.size.height > name.size.height);
    let stage = bounds_of(cx, "agents head stage");
    assert!(stage.size.width > px(20.), "{stage:?}");
}
