//! Window tests of Lines: the list, a flow, the boards and a bead's page.

use super::*;

/// What the row or button `id` said under the pointer in the frame drawn now.
fn said(cx: &mut VisualTestContext, id: &str) -> String {
    ui::key_tips_forget();
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    ui::key_tip_given(id).unwrap_or_default()
}

/// The window on `yard`'s Lines, `width` wide.
fn on_lines<'a>(
    yard: &Yard,
    width: f32,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(width), px(800.)));
    to_timetable(&view, cx);
    (view, cx)
}

/// The usage of the three providers the head has a dial for.
fn three_dials() -> String {
    let of = |provider: &str, plan: &str| {
        let mut limits = claude_limits(62);
        limits["provider"] = json!(provider);
        limits["plan"] = json!(plan);
        limits
    };
    let kinds = json!([
        {"kind": "claude", "source": "aiquokka", "provider": "claude", "unknown": ""},
        {"kind": "codex", "source": "aiquokka", "provider": "codex", "unknown": ""},
        {"kind": "opencode", "source": "aiquokka", "provider": "kimi", "unknown": ""},
    ]);
    status_answer(
        json!([
            of("claude", "max/default_claude_max_20x"),
            of("codex", "prolite"),
            of("kimi", "")
        ]),
        kinds,
        json!([]),
        json!([]),
    )
}

/// The Overview's filters are one choice: "All" at first, each with its
/// count, one that counts nothing not drawn, and the picked one drawn though
/// what it counts has gone.
#[gpui::test]
fn the_overview_s_filters_are_one_choice_and_one_that_counts_nothing_is_not_drawn(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_board());
    yard.answer("Arrivals", &arrivals_board());
    let (view, cx) = on_lines(&yard, 1280., cx);
    wait(cx, "the panel", |cx| drawn(cx, "panel track yardr default"));
    assert!(drawn(cx, "stat transit picked"));
    // Nothing here is worked.
    assert!(!drawn(cx, "stat moving"));
    let (all, held) = (bounds_of(cx, "stat transit"), bounds_of(cx, "stat held"));
    assert_eq!(all.center().y, held.center().y);
    click_on(cx, "stat held");
    assert!(drawn(cx, "stat held picked") && !drawn(cx, "stat transit picked"));
    assert!(drawn(cx, "panel track footplate default"));
    assert!(!drawn(cx, "panel track yardr default"));
    // The bead is held no longer: the filter stands, so that it can be left.
    let mut flows: Value = serde_json::from_str(&flows_board()).unwrap();
    let bead = &mut flows["result"]["depots"][1]["flows"][0]["stages"][0]["beads"][0];
    bead["remark"] = json!("");
    bead["tone"] = json!("none");
    view.update(cx, |v, cx| {
        let flows = serde_json::from_value(flows["result"].clone()).unwrap();
        v.model.as_mut().unwrap().flows(flows);
        cx.notify();
    });
    assert!(drawn(cx, "stat held picked") && drawn(cx, "panel filtered empty"));
    click_on(cx, "stat transit");
    assert!(!drawn(cx, "stat held") && drawn(cx, "panel track yardr default"));
}

/// Of a depot and its open flow only the flow's row is filled, and each of
/// the four things Lines shows says what it is: a depot's head, a flow and a
/// stage under the pointer, and all four where nothing is under way.
#[gpui::test]
fn lines_says_what_a_depot_a_flow_a_stage_and_a_bead_are(cx: &mut TestAppContext) {
    use super::colours::fills;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_board());
    yard.answer("Arrivals", &arrivals_board());
    let (_view, cx) = on_lines(&yard, 1280., cx);
    wait(cx, "the depots", |cx| drawn(cx, "row yardr"));
    assert!(said(cx, "depots head").starts_with("A depot is"));
    click_on(cx, "row yardr");
    wait(cx, "the flow's row", |cx| {
        drawn(cx, "flow row yardr default")
    });
    assert!(said(cx, "flow row yardr default").starts_with("A flow is"));
    click_on(cx, "flow row yardr default");
    wait(cx, "the flow", |cx| drawn(cx, "flow strip default"));
    let palette = palette(cx);
    let filled =
        |cx: &mut VisualTestContext, row: &str| fills(cx, row).contains(&palette.open.into());
    assert!(filled(cx, "flow row yardr default"));
    assert!(!filled(cx, "row yardr"));
    assert!(said(cx, "flow group default new").starts_with("A stage is"));
    assert!(said(cx, "flow knot default new").starts_with("A stage is"));

    // A yard with nothing on its way.
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer(
        "Flows",
        r#"{"result": {"travelling": 0, "depots": [], "unassigned": []}}"#,
    );
    let (_view, cx) = on_lines(&yard, 1280., cx);
    wait(cx, "the empty state", |cx| drawn(cx, "lines empty"));
}

/// The board has no sideways scroll: at each width of the window every cell
/// of a row stands inside it, and the status is whole at its trailing edge.
/// Where the columns would leave the title nothing a row is two lines, with
/// no column heads.
#[gpui::test]
fn the_board_stands_inside_its_pane_at_every_width(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_longest());
    yard.answer("Flows", &flows_board());
    let (_view, cx) = on_lines(&yard, 1280., cx);
    click_on(cx, "row arrivals board");
    wait(cx, "the board", |cx| drawn(cx, "arrival yd-hosted"));
    let mut heads = Vec::new();
    for width in [1280., 960., 624.] {
        cx.simulate_resize(gpui::size(px(width), px(700.)));
        cx.run_until_parked();
        heads.push(drawn(cx, "departures head"));
        for bead in ["yd-hosted", "yd-design"] {
            let row = bounds_of(cx, &format!("arrival {bead}"));
            assert!(
                row.right() <= px(width - metrics::PANE_SIDE),
                "{width} {row:?}"
            );
            for part in ["expected", "title", "platform", "line", "remark"] {
                let cell = bounds_of(cx, &format!("arrival {part} {bead}"));
                assert!(
                    cell.left() >= row.left()
                        && cell.right() <= row.right()
                        && cell.top() >= row.top()
                        && cell.bottom() <= row.bottom(),
                    "{width} {part}: {cell:?} in {row:?}"
                );
            }
            let status = bounds_of(cx, &format!("arrival remark {bead}"));
            assert!(
                row.right() - status.right() <= px(18.),
                "{status:?} {row:?}"
            );
        }
    }
    assert_eq!(heads, [true, false, false]);
}

/// Build's head has the depot's flows to choose from beside the depots, and
/// a pick opens that flow in Build.
#[gpui::test]
fn build_s_head_opens_another_flow_of_the_depot(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer_for(
        "Line",
        "depot",
        "yardr",
        &panel_line(&numbered("the check", 12)).to_string(),
    );
    let (view, cx) = opened_in_build(&yard, "default", 1280., 800., cx);
    // A plain flow of the yard's own is said once.
    assert!(drawn(cx, "build meta") && !drawn(cx, "build source words"));
    let (depot, flow) = (bounds_of(cx, "build depot"), bounds_of(cx, "build name"));
    assert!(depot.right() < flow.left());
    let open = |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.build_flow_open(cx));
    click_on(cx, "build flow pick");
    wait(cx, "the flows", |cx| drawn(cx, "build flow repo"));
    assert!(open(cx) && drawn(cx, "build flow default"));
    cx.simulate_keystrokes("escape");
    assert!(!open(cx));
    click_on(cx, "build flow pick");
    click_on(cx, "build flow repo");
    wait(cx, "the other flow", |cx| {
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            model.building()
                && model.selected()
                    == Some(&Selected::Flow("yardr".into(), "repo".into(), "".into()))
        })
    });
    assert!(!open(cx) && drawn(cx, "build stage new"));
    // The copy of its flows is offered where the flow is the repository's.
    assert!(drawn(cx, "build source words") && drawn(cx, "build source copy"));
}

/// Build's head holds its pickers whole at every text size: the row is as high
/// as they are, clear of the window's edge and of the row under it, and where
/// the views leave the depot's no room for all of it, it is narrower with its
/// mark in view. At the usual size its row is as every pane's.
#[gpui::test]
fn build_s_pickers_are_whole_at_the_largest_text(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12)).to_string();
    yard.answer_for("Line", "depot", "yardr", &line);
    let (view, cx) = opened_in_build(&yard, "default", 1280., 860., cx);
    let usual = bounds_of(cx, "build depot");
    assert_eq!(usual.size, gpui::size(px(120.), px(32.)));
    assert_eq!(usual.center().y, px((metrics::PANE_HEAD - 1.) / 2.));
    view.update(cx, |v, cx| {
        v.settings.text = settings::TEXT_MAX;
        cx.notify();
    });
    for (width, height) in [(1280., 860.), (WINDOW_MIN, WINDOW_MIN_H)] {
        cx.simulate_resize(gpui::size(px(width), px(height)));
        cx.run_until_parked();
        let [head, depot, flow, views] =
            ["flow head", "build depot", "build flow pick", "flow list"]
                .map(|at| bounds_of(cx, at));
        assert!(depot.size.height > px(metrics::PANE_HEAD), "{depot:?}");
        assert!(depot.top() >= head.top() + px(3.), "{width}: {depot:?}");
        assert!(depot.right() < views.left(), "{width}: {depot:?} {views:?}");
        assert!(depot.size.width >= usual.size.width / 2., "{depot:?}");
        assert!(
            flow.left() > depot.right() || flow.top() >= depot.bottom() + px(3.),
            "{width}: {depot:?} {flow:?}"
        );
        assert!(flow.bottom() <= head.bottom(), "{flow:?} in {head:?}");
    }
}

/// The providers' usage stands at the rail's foot alone: a flow's head says
/// nothing of it in any of its views, at any width, and the choice of views
/// has the head's end to itself.
#[gpui::test]
fn a_flow_s_head_leaves_the_usage_to_the_rail(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer("Providers", &steps_answer(json!({})));
    yard.answer("ProviderStatus", &three_dials());
    let line = panel_line(&numbered("the check", 12)).to_string();
    yard.answer_for("Line", "depot", "yardr", &line);
    let (view, cx) = on_lines(&yard, 1280., cx);
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), "".into());
        v.select(flow, window, cx)
    });
    wait(cx, "three dials", |cx| drawn(cx, "rail usage meter 2"));
    for (to, at) in [
        (FlowView::List, "flow list"),
        (FlowView::Board, "flow board"),
        (FlowView::Build, "flow build"),
    ] {
        view.update(cx, |v, cx| v.set_flow_view(to, cx));
        for width in [1280., 960., 624.] {
            cx.simulate_resize(gpui::size(px(width), px(700.)));
            cx.run_until_parked();
            for gone in ["usage chip", "usage meter 0"] {
                assert!(!drawn(cx, gone), "{at} {width} {gone}");
            }
            assert!(drawn(cx, "rail usage meter 0"), "{at} {width}");
            let views = bounds_of(cx, at);
            assert!(views.right() <= px(width), "{at} {width} {views:?}");
            if to == FlowView::Build {
                continue;
            }
            // The mark between the crumbs stands before the flow's own, whole,
            // on whichever row that is.
            let (mark, here) = (
                bounds_of(cx, "flow crumb mark"),
                bounds_of(cx, "flow head yardr default"),
            );
            assert!(
                mark.right() <= here.left(),
                "{at} {width} {mark:?} {here:?}"
            );
            assert!(mark.top() < here.bottom() && here.top() < mark.bottom());
        }
    }
}

/// A view's head has the keys' zoom as buttons, and Zoom to Fit does what
/// `0` does: a view that failed is asked for again.
#[gpui::test]
fn zoom_to_fit_does_what_its_key_does(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows_board());
    let (view, cx) = on_lines(&yard, 1280., cx);
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), "".into());
        v.select(flow, window, cx)
    });
    wait(cx, "the flow", |cx| drawn(cx, "flow strip default"));
    let dir = tempfile::tempdir().unwrap();
    let installed = crate::plugins::tests::installed_fixture(dir.path());
    view.update(cx, |v, cx| {
        v.installed = installed;
        cx.notify();
    });
    cx.run_until_parked();
    click_on(cx, "rail stops");
    wait(cx, "the view", |cx| drawn(cx, "line view status"));
    for (id, tip) in [
        ("view zoom out", "Zoom Out (-)"),
        ("view zoom in", "Zoom In (+)"),
        ("view fit", "Zoom to Fit (0)"),
    ] {
        assert_eq!(said(cx, id), tip);
    }
    // Where this build launches no view there is nothing to ask for.
    if crate::plugins::supported().is_err() {
        return;
    }
    let refusal = crate::plugins::tests::fixture_refusal();
    let told = |v: &Footplate| v.panel.failure.as_deref() == Some(refusal);
    wait(cx, "the refusal", |cx| view.read_with(cx, |v, _| told(v)));
    for press in ["view fit", "0"] {
        view.update(cx, |v, cx| {
            v.panel.failure = Some("It stopped.".into());
            cx.notify();
        });
        cx.run_until_parked();
        match press {
            "0" => cx.simulate_keystrokes("0"),
            _ => click_on(cx, press),
        }
        wait(cx, "asked again", |cx| view.read_with(cx, |v, _| told(v)));
    }
}

/// Why a view cannot be drawn is read whole in its pane: one line in the
/// middle where that has the room, and wrapped inside it where it has not.
#[gpui::test]
fn why_a_view_is_not_drawn_reads_whole_at_every_width(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows_board());
    let (view, cx) = on_lines(&yard, 1280., cx);
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), "".into());
        v.select(flow, window, cx)
    });
    wait(cx, "the flow", |cx| drawn(cx, "flow strip default"));
    let dir = tempfile::tempdir().unwrap();
    let installed = crate::plugins::tests::installed_fixture(dir.path());
    view.update(cx, |v, cx| {
        v.installed = installed;
        cx.notify();
    });
    cx.run_until_parked();
    click_on(cx, "rail stops");
    wait(cx, "the view", |cx| drawn(cx, "line view status"));
    if crate::plugins::supported().is_ok() {
        let refusal = crate::plugins::tests::fixture_refusal();
        wait(cx, "the refusal", |cx| {
            view.read_with(cx, |v, _| v.panel.failure.as_deref() == Some(refusal))
        });
    }
    let mut laid = |wide: f32| {
        cx.simulate_resize(gpui::size(px(wide), px(418.)));
        view.update(cx, |v, cx| {
            v.panel.failure = Some(
                "The kernel or a security module refused user namespaces for bubblewrap".into(),
            );
            cx.notify();
        });
        cx.run_until_parked();
        (
            bounds_of(cx, "line view status"),
            bounds_of(cx, "line view head"),
        )
    };
    let (words, head) = laid(1280.);
    let line = words.size.height;
    assert!(line < px(30.), "{words:?}");
    assert!((words.center().x - head.center().x).abs() <= px(1.));

    let (words, head) = laid(624.);
    assert!(words.size.height >= line * 2., "{words:?}");
    assert!(
        words.left() >= head.left() && words.right() <= head.right(),
        "{words:?} {head:?}"
    );
}

/// What waits for the reader is counted over the arrivals though no bead is
/// under way, as it is over the table, and opens Decide.
#[gpui::test]
fn the_board_counts_what_waits_with_nothing_under_way(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer(
        "Arrivals",
        &json!({"result": {"rows": [], "platforms": []}}).to_string(),
    );
    yard.answer("Flows", &flows_board());
    yard.answer("UserAsks", &asks_about("yd-zulu", "yardmaster", "Land it?"));
    let (view, cx) = on_lines(&yard, 1280., cx);
    click_on(cx, "row arrivals board");
    wait(cx, "the empty board", |cx| drawn(cx, "lines empty"));
    let (banner, empty) = (bounds_of(cx, "waits banner"), bounds_of(cx, "lines empty"));
    assert!(banner.bottom() < empty.top(), "{banner:?} {empty:?}");
    click_on(cx, "waits banner");
    wait(cx, "Decide", |cx| rail_mode(&view, cx) == Mode::Decisions);
}

/// A change that waits in the depot does not take away where a repository's
/// flow comes from, nor its copy with the words of its confirmation.
#[gpui::test]
fn a_waiting_change_leaves_a_flow_s_source_and_its_copy_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    click_on(cx, "build stage merged");
    wait(cx, "the script's panel", |cx| drawn(cx, "build cmd edit"));
    click_on(cx, "build cmd edit");
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    click_on(cx, "build cmd editor");
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("scripts/land");
    click_on(cx, "build cmd editor propose");
    wait(cx, "the change", |cx| drawn(cx, "build undo"));
    // The yard's own plain flow has nothing more to say.
    assert!(!drawn(cx, "build source words"));
    view.update_in(cx, |v, window, cx| {
        let repo = Selected::Flow("yardr".into(), "repo".into(), "".into());
        v.select(repo, window, cx)
    });
    wait(cx, "the repository's flow", |cx| {
        drawn(cx, "build source words") && drawn(cx, "build source copy")
    });
    assert!(drawn(cx, "build undo") && drawn(cx, "build save"));
    click_on(cx, "build source copy");
    wait(cx, "the confirmation", |cx| {
        drawn(cx, "build source copy weight") && drawn(cx, "build source copy confirm")
    });
    let (save, confirm) = (
        bounds_of(cx, "build save"),
        bounds_of(cx, "build source copy confirm"),
    );
    assert!(save.bottom() <= confirm.top(), "{save:?} {confirm:?}");
}

/// A flow with a bead that a question holds at an agents' stage whose agents
/// are all taken, one that waits there for an agent, one that is held at a
/// stage gone wrong, and a bead off its flow that waits for the person.
fn flows_that_wait() -> String {
    let bead = |id: &str, remark: &str, tone: &str| {
        json!({"bead": id, "title": format!("What {id} is"), "expected": "—",
               "remark": remark, "tone": tone, "working": false, "entered_stage_at": "2026-10-12T11:07:00Z"})
    };
    // One the yard does not say the time of.
    let mut timeless = bead("yd-late", "late by 40m", "amber");
    timeless["entered_stage_at"] = json!("");
    json!({"result": {
        "travelling": 5,
        "depots": [
            {"name": "yardr", "kind": "git", "travelling": 5, "flows": [
                {"name": "default", "type": "", "source": "store", "stages": [
                    {"stage": "backlog", "group": "jo", "human": true, "lamp": "none",
                     "beads": [bead("yd-later", "", "none")]},
                    {"stage": "new", "group": "muse-builders", "human": false,
                     "lamp": "turn", "limit": 1, "taken": 1,
                     "beads": [bead("yd-asked", "", "none"), bead("yd-queued", "late", "amber"),
                               timeless]},
                    {"stage": "review", "group": "muse-reviewers", "human": false,
                     "lamp": "fault", "limit": 2, "taken": 0,
                     "beads": [bead("yd-stuck", "held", "red"),
                               bead("yd-named", "waits for jo, ada", "amber")]},
                    {"stage": "merged", "group": "", "human": false, "lamp": "none",
                     "terminal": true, "beads": []},
                ]},
            ], "elsewhere": [bead("yd-pinned", "", "none")]},
        ],
        "unassigned": [],
    }})
    .to_string()
}

/// A bead whose dot is the person's says in words that it waits for them, in
/// a flow's List and on its Board, which has the dot too; "waits for an
/// agent" is said of the ones no question holds alone, and a remark that
/// names the person is said once.
#[gpui::test]
fn a_bead_that_waits_for_you_says_so_in_the_list_and_on_the_board(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_that_wait());
    yard.answer(
        "Waiting",
        &waiting_of(&["yd-asked", "yd-late", "yd-named", "yd-pinned"]),
    );
    let (view, cx) = on_lines(&yard, 1280., cx);
    wait(cx, "the flow's row", |cx| drawn(cx, "row yardr"));
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), "".into());
        v.select(flow, window, cx);
        v.change(cx, |m| m.set_flow_view(FlowView::List));
    });
    wait(cx, "the list", |cx| {
        drawn(cx, "flow row yd-asked meta") && drawn(cx, "flow row yd-queued meta")
    });
    let said = |id: &str| measured_text(&format!("flow row {id} meta")).0;
    assert!(
        said("yd-asked").ends_with("waits for you"),
        "{}",
        said("yd-asked")
    );
    assert!(!said("yd-asked").contains("agent"), "{}", said("yd-asked"));
    assert!(said("yd-queued").ends_with("waits for an agent"));
    assert!(
        said("yd-named").ends_with("waits for you, ada"),
        "{}",
        said("yd-named")
    );
    assert_eq!(said("yd-named").matches("waits for").count(), 1);
    // What else the yard remarks is said still.
    assert_eq!(said("yd-late"), "late by 40m · waits for you");

    open_flow_board(&view, cx, "yardr", "default");
    wait(cx, "the board", |cx| drawn(cx, "card yd-asked"));
    for (bead, you) in [
        ("yd-asked", true),
        ("yd-queued", false),
        ("yd-stuck", false),
        ("yd-named", true),
    ] {
        assert_eq!(drawn(cx, &format!("card mark {bead}")), you, "{bead}");
    }
    let said = |card: &str, bead: &str| measured_text(&format!("{card} meta {bead}")).0;
    assert!(said("card", "yd-asked").ends_with("waits for you"));
    assert!(said("card", "yd-queued").ends_with("waits for an agent"));
    // Its remark says it, so the line over it does not.
    assert!(drawn(cx, "card remark yd-named"));
    assert!(!said("card", "yd-named").contains("waits for"));

    // One that stands off every flow, on its depot's page.
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Line("yardr".into()), window, cx)
    });
    wait(cx, "the depot's page", |cx| {
        drawn(cx, "elsewhere card yd-pinned")
    });
    assert!(drawn(cx, "elsewhere card mark yd-pinned"));
    assert!(said("elsewhere card", "yd-pinned").ends_with("waits for you"));
}

/// A stage gone wrong has the fault's triangle on the Overview's track and on
/// a flow's strip, though a bead there waits for the person, and says so
/// under the pointer; the dot of the accent is a wait's alone.
#[gpui::test]
fn a_stage_gone_wrong_is_not_drawn_as_one_that_waits_for_you(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_that_wait());
    yard.answer("Waiting", &waiting_of(&["yd-asked", "yd-named"]));
    let (view, cx) = on_lines(&yard, 1280., cx);
    wait(cx, "the track", |cx| drawn(cx, "panel track yardr default"));
    wait(cx, "the marks", |cx| {
        drawn(cx, "panel node yardr default new you")
    });
    assert!(drawn(cx, "panel node yardr default review fault"));
    assert!(!drawn(cx, "panel node yardr default review you"));
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), "".into());
        v.select(flow, window, cx);
        v.change(cx, |m| m.set_flow_view(FlowView::List));
    });
    wait(cx, "the strip", |cx| drawn(cx, "flow knot default review"));
    let about = said(cx, "flow knot default review");
    assert!(about.contains("Something is wrong here."), "{about}");
    let about = said(cx, "flow knot default new");
    assert!(about.contains("A bead here waits for you."), "{about}");
}

/// Where the Overview's filters or a track's stages run past the pane a mark
/// at its edge says that more follow, and a flow's name keeps its room before
/// its backlog is said; where they fit there is no mark.
#[gpui::test]
fn the_overview_says_that_more_stands_past_its_edge(cx: &mut TestAppContext) {
    use super::metrics::{PANE_SIDE, panel_head_backlog_fits, segments_overflow, track_overflows};
    let filters = [6, 8, 17, 6, 6];
    for (pane, more) in [(272., true), (390., true), (608., false), (932., false)] {
        assert_eq!(segments_overflow(pane, 16., &filters), more, "{pane}");
    }
    // Two stages fit the pane the window's floor leaves, and three do not;
    // nor do two at twice the text size.
    let floor = WINDOW_MIN - 64. - 270.;
    assert!(!track_overflows(floor, 16., 2) && track_overflows(floor, 16., 3));
    assert!(track_overflows(floor, 32., 2));
    assert!(floor - 2. * PANE_SIDE > 0.);
    // "default", "2 waiting for you" and "2 in backlog".
    assert!(!panel_head_backlog_fits(290., 16., 7, 17, 12));
    assert!(panel_head_backlog_fits(608., 16., 7, 17, 12));
    assert!(!panel_head_backlog_fits(608., 16., 7, 17, 0));

    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_that_wait());
    yard.answer("Waiting", &waiting_of(&["yd-asked", "yd-named"]));
    let (_view, cx) = on_lines(&yard, WINDOW_MIN, cx);
    wait(cx, "the track", |cx| drawn(cx, "panel track yardr default"));
    wait(cx, "who it waits for", |cx| {
        drawn(cx, "panel head yardr default status")
    });
    for mark in ["panel stats more", "panel track more yardr default"] {
        assert!(drawn(cx, mark), "{mark}");
        let at = bounds_of(cx, mark);
        assert!(at.right() <= px(WINDOW_MIN), "{mark} is cut: {at:?}");
    }
    assert!(!drawn(cx, "panel head yardr default backlog"));
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    cx.run_until_parked();
    for mark in ["panel stats more", "panel track more yardr default"] {
        assert!(!drawn(cx, mark), "{mark}");
    }
    assert!(drawn(cx, "panel head yardr default backlog"));
}

/// The drawer of a stage keeps what it shows while the line is read again,
/// with its Edit off until the answer is there, and says over it that a read
/// failed, with Try Again.
#[gpui::test]
fn the_drawer_keeps_its_stage_over_a_read_that_failed(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &stage_file_flows());
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    yard.answer_for("Line", "depot", "yardr", &line);
    let (view, cx) = on_lines(&yard, 1280., cx);
    view.update_in(cx, |v, window, cx| v.select(Selected::Arrivals, window, cx));
    wait(cx, "the panel", |cx| drawn(cx, "panel track yardr default"));
    click_on(cx, "panel station yardr default new open");
    wait(cx, "the drawer", |cx| drawn(cx, "context drawer"));
    click_on(cx, "context tab prompt");
    wait(cx, "the read", |cx| drawn(cx, "context prompt file"));

    let locked = r#"{"error": {"code": "error", "message": "the store is locked"}}"#;
    yard.answer_once_status("Line", 200, locked);
    view.update(cx, |v, cx| v.build_read_again("yardr", cx));
    wait(cx, "the failure", |cx| drawn(cx, "build unread"));
    assert!(drawn(cx, "context prompt file") && !drawn(cx, "context empty"));
    click_on(cx, "context edit");
    view.read_with(cx, |v, _| assert!(v.stage_edit.is_none()));

    click_on(cx, "build again");
    wait(cx, "the line", |cx| !drawn(cx, "build unread"));
    click_on(cx, "context edit");
    view.read_with(cx, |v, _| assert!(v.stage_edit.is_some()));
}

/// What waits for the reader or is held by them says "you" on the bead's page
/// and in the row of one with no flow, as it does in a flow's rows; a name
/// that is not theirs stands as the yard printed it.
#[gpui::test]
fn a_bead_s_page_calls_the_reader_you(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let bead = |id: &str, remark: &str| {
        json!({"bead": id, "title": format!("What {id} is"), "expected": "—",
               "remark": remark, "tone": "amber", "working": false})
    };
    let mut flows: Value = serde_json::from_str(&flows_that_wait()).unwrap();
    flows["result"]["unassigned"] = json!([
        bead("yd-both", "waits for jo, ada"),
        bead("yd-ada", "held by ada"),
        bead("yd-mine", "held by jo"),
    ]);
    yard.answer("Flows", &flows.to_string());
    let (_view, cx) = on_lines(&yard, 1280., cx);
    wait(cx, "No Flow", |cx| drawn(cx, "row No flow"));
    for (id, says) in [
        ("yd-both", "waits for you, ada"),
        ("yd-ada", "held by ada"),
        ("yd-mine", "held by you"),
    ] {
        click_on(cx, "row No flow");
        let row = format!("no line bead {id}");
        wait(cx, "the row", |cx| drawn(cx, &row));
        let at = format!("no line bead remark {id}");
        assert_eq!(measured_text(&at).0, format!("· {says}"));
        let whole = json!({"id": id, "title": "Paint the shed", "body": "One line.",
                           "stage": "backlog", "labels": [], "notes": [], "asks": []});
        yard.answer("Bead", &json!({ "result": whole }).to_string());
        click_on(cx, &row);
        let at = format!("bead remark {id}");
        wait(cx, "the page", |cx| drawn(cx, &at));
        assert_eq!(measured_text(&at).0, says);
    }
}
