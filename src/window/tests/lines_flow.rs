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

/// The usage of the three providers the rail has a ring for.
fn three_rings() -> String {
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

/// The Overview's filter is one choice: every status at first, each of the
/// others with its count, one that counts nothing not offered, and the picked
/// one kept though what it counts has gone.
#[gpui::test]
fn the_overview_s_filters_are_one_choice_and_one_that_counts_nothing_is_not_offered(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_board());
    yard.answer("Arrivals", &arrivals_board());
    let (view, cx) = on_lines(&yard, 1280., cx);
    wait(cx, "the panel", |cx| drawn(cx, "panel track yardr default"));
    let picked = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().overview_filter())
    };
    assert_eq!(picked(cx), None);
    // Nothing here is worked, so no total says so and nothing offers it.
    assert!(!drawn(cx, "stat moving") && drawn(cx, "stat held"));
    let (all, held) = (bounds_of(cx, "stat transit"), bounds_of(cx, "stat held"));
    assert_eq!(all.center().y, held.center().y);
    click_on(cx, "lines filter");
    wait(cx, "the filters", |cx| drawn(cx, "option Held"));
    assert!(drawn(cx, "option all") && !drawn(cx, "option Working"));
    click_on(cx, "option Held");
    assert_eq!(picked(cx), Some(model::OverviewFilter::Held));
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
    assert!(drawn(cx, "panel filtered empty"));
    assert_eq!(picked(cx), Some(model::OverviewFilter::Held));
    pick_lines_filter(cx, "all");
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
    // The track over the list says of each stage who works it.
    let about = said(cx, "panel station yardr default new open");
    assert!(about.starts_with("Build · "), "{about}");
    assert!(about.contains("In yardr: new"), "{about}");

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
    assert!(drawn(cx, "build meta") && !drawn(cx, "build flow edit"));
    let (depot, flow) = (bounds_of(cx, "build depot"), bounds_of(cx, "build name"));
    assert!(depot.bottom() < flow.top());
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
    // Its file is edited in place where the flow is the repository's.
    assert!(drawn(cx, "build source words") && drawn(cx, "build flow edit"));
}

/// Build's head holds its pickers whole at every text size: the row is as high
/// as they are, clear of the window's edge and of the row under it, and where
/// one row has no room for them and for what the head offers, that has the
/// second. At the usual size its row is as every pane's.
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
            ["flow head", "build depot", "build flow pick", "build chat"]
                .map(|at| bounds_of(cx, at));
        assert!(depot.size.height > px(metrics::PANE_HEAD), "{depot:?}");
        assert!(depot.top() >= head.top() + px(3.), "{width}: {depot:?}");
        assert!(
            depot.right() < views.left() || views.top() >= depot.bottom(),
            "{width}: {depot:?} {views:?}"
        );
        assert!(views.right() <= px(width) && views.bottom() <= head.bottom());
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
    yard.answer("ProviderStatus", &three_rings());
    let line = panel_line(&numbered("the check", 12)).to_string();
    yard.answer_for("Line", "depot", "yardr", &line);
    let (view, cx) = on_lines(&yard, 1280., cx);
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), "".into());
        v.select(flow, window, cx)
    });
    wait(cx, "three rings", |cx| drawn(cx, "rail usage ring 2"));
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
            assert!(drawn(cx, "rail usage ring 0"), "{at} {width}");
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

/// The head says nothing more of a plain flow of the yard's own, and of a
/// repository's where it comes from, with the way to its file and, over that,
/// what a save of it comes to.
#[gpui::test]
fn build_s_head_says_where_a_repository_s_flow_comes_from(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let text = "backlog -> new\nnew -> closed\n";
    let file = (".yardr/flows/repo.flow", text);
    yard.repository("yardr", &"abcdef01".repeat(5), &[file]);
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    assert!(drawn(cx, "build meta") && !drawn(cx, "build flow edit"));
    view.update_in(cx, |v, window, cx| {
        let repo = Selected::Flow("yardr".into(), "repo".into(), "".into());
        v.select(repo, window, cx)
    });
    wait(cx, "the repository's flow", |cx| {
        drawn(cx, "build source words") && drawn(cx, "build flow edit")
    });
    click_on(cx, "build flow edit");
    wait(cx, "the editor", |cx| drawn(cx, "build flowfile editor"));
    stage_type(&view, cx, &format!("{text}# Slower.\n"));
    click_on(cx, "build flowfile editor save");
    wait(cx, "the review", |cx| {
        drawn(cx, "build flowfile editor review weight")
            && drawn(cx, "build flowfile editor confirm")
    });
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
    assert!(said("yd-queued").ends_with("waits for a seat, starts by itself"));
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
    assert!(said("card", "yd-queued").ends_with("waits for a seat, starts by itself"));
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

/// A stage where work failed has the fault's mark on the Overview's track and
/// on the flow's own, though a bead there waits for the person, and says so
/// under the pointer; the dot of the accent is a wait's alone.
#[gpui::test]
fn a_stage_gone_wrong_is_not_drawn_as_one_that_waits_for_you(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let failed = flows_that_wait().replace(r#""remark":"held""#, r#""remark":"stalled""#);
    assert!(failed.contains("stalled"));
    yard.answer("Flows", &failed);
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
    wait(cx, "the strip", |cx| {
        drawn(cx, "panel station yardr default review open")
    });
    let about = said(cx, "panel station yardr default review open");
    assert!(about.contains("Something is wrong here."), "{about}");
    let about = said(cx, "panel station yardr default new open");
    assert!(about.contains("A bead here waits for you."), "{about}");
}

/// Where the Overview's totals or a track's stages run past the pane they
/// wrap, so that none is out of view, and a flow's name keeps its room before
/// its backlog is said.
#[gpui::test]
fn the_overview_keeps_what_it_says_inside_its_edge(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_that_wait());
    yard.answer("Waiting", &waiting_of(&["yd-asked", "yd-named"]));
    let (_view, cx) = on_lines(&yard, WINDOW_MIN, cx);
    wait(cx, "the track", |cx| drawn(cx, "panel track yardr default"));
    wait(cx, "who it waits for", |cx| {
        drawn(cx, "panel head yardr default status")
    });
    let whole = |cx: &mut VisualTestContext, wide: f32| {
        for at in [
            "stat transit",
            "lines filter",
            "panel head yardr default name",
            "panel head yardr default status",
            "panel head yardr default backlog",
            "panel station yardr default new",
            "panel station yardr default review",
            "panel station yardr default merged",
        ] {
            let at = bounds_of(cx, at);
            assert!(at.size.width > px(0.) && at.right() <= px(wide), "{at:?}");
        }
    };
    whole(cx, WINDOW_MIN);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    cx.run_until_parked();
    whole(cx, 1280.);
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

/// A row under the pointer on an open depot's ground is told from that ground
/// in both looks, and from the chosen row in the dark one. In the light look
/// the design system has one colour for a hairline and a chosen row, so there
/// the two are alike. A Mac marks no row under the pointer.
#[test]
fn a_hovered_row_on_the_recess_differs_from_it_and_from_the_open_row() {
    use crate::theme::veiled;
    for look in [Look::Light, Look::Dark] {
        let palette = Palette::of(look, WindowAppearance::Light);
        let hover = veiled(palette.under_pointer(false), palette.ground);
        assert_ne!(hover, palette.ground);
        assert_eq!(hover == palette.open, look == Look::Light);
    }
}

#[gpui::test]
fn an_idle_yard_still_lists_its_lines(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut flows: Value = serde_json::from_str(&flows_panel()).unwrap();
    let drafts = flows["result"]["depots"][2].take();
    yard.answer(
        "Flows",
        &json!({"result":{"depots":[drafts],"travelling":0}}).to_string(),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_timetable(&view, cx);
    click_on(cx, "row arrivals");
    wait(cx, "idle flow", |cx| {
        drawn(cx, "panel quiet drafts default")
    });
    assert!(!drawn(cx, "stat moving"));
    click_on(cx, "panel quiet drafts default");
    wait(cx, "idle flow selected", |cx| {
        drawn(cx, "flow strip default") && drawn(cx, "row drafts")
    });
}

#[gpui::test]
fn ask_yardmaster_keeps_the_draft_and_inserts_the_bead_only_once(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_two_beads(&yard);
    let mail = "over in bead-a after yd-zulu";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    cx.simulate_input("Keep this draft");
    for _ in 0..2 {
        click(cx, 12, mail, 10, 1.);
        wait(cx, "drawer ready", |cx| drawn(cx, "bead title bead-a"));
        click_on(cx, "ask yardmaster");
        assert_eq!(drawer_of(&view, cx), None);
        assert_eq!(
            open_row(&view, cx),
            Some(Selected::Conversation("yardmaster".into()))
        );
        assert_eq!(typed(&view, cx), "Keep this draft\nbead-a ");
    }
    cx.simulate_input("What changed?");
    assert_eq!(typed(&view, cx), "Keep this draft\nbead-a What changed?");
    assert!(!yard.calls().iter().any(|m| m == "Mail" || m == "MailPeer"));
}

#[gpui::test]
fn line_edit_returns_to_the_same_rows_on_escape(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_landings());
    yard.answer_for("Line", "depot", "yardr", &panel_line("review").to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1200.), px(540.)));
    to_timetable(&view, cx);
    open_flow_list(&view, cx, "yardr", "default");
    click_on(cx, "flow group default new");
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::point(px(0.), px(-100.)));
        cx.notify();
    });
    let before = bounds_of(cx, "flow row yd-b6");
    assert!(view.read_with(cx, |v, _| v.decision.offset().y < px(0.)));
    click_on(cx, "edit line");
    wait(cx, "the editor", |cx| drawn(cx, "build stage new"));
    assert_eq!(view.read_with(cx, |v, _| v.decision.offset().y), px(0.));
    cx.simulate_keystrokes("escape");
    wait(cx, "the list", |cx| drawn(cx, "edit line"));
    assert_eq!(bounds_of(cx, "flow row yd-b6"), before);
    assert!(!drawn(cx, "flow row yd-work"));
}

#[cfg(unix)]
#[gpui::test]
fn lines_depot_settings_open_copy_and_close_with_the_depot(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_board());
    yard.answer("Arrivals", &arrivals_board());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let opened = opened_pages(&view, cx);
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("My project");
    std::fs::create_dir(&folder).unwrap();
    let program = standin::make(dir.path());
    standin::answers(
        &program,
        "depot-show",
        0,
        &json!({
            "name":"yardr", "kind":"git", "path":folder, "base":"origin/main"
        }),
    );
    to_timetable(&view, cx);
    cx.run_until_parked();
    click_on(cx, "row yardr");
    view.update(cx, |v, _| {
        v.switch_program = Some(program);
        v.switch_path = Some("/usr/bin:/bin".into());
    });
    click_on(cx, "depot settings");
    wait(cx, "the local depot", |cx| drawn(cx, "open depot folder"));
    assert!(!drawn(cx, "copy depot remote"));
    click_on(cx, "copy depot path");
    assert_eq!(clipboard(cx).as_deref(), folder.to_str());
    click_on(cx, "open depot folder");
    assert_eq!(
        opened.borrow().as_slice(),
        [crate::save::file_url(
            folder.to_str().unwrap(),
            cfg!(windows)
        )]
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!drawn(cx, "depot drawer"));
    cx.simulate_keystrokes("alt-d");
    cx.run_until_parked();
    assert!(drawn(cx, "depot drawer"));
    click_on(cx, "row footplate");
    cx.run_until_parked();
    assert!(!drawn(cx, "depot drawer"));
    click_on(cx, "depot settings");
    cx.run_until_parked();
    assert!(!drawn(cx, "copy depot path"));
    click_on(cx, "close depot");
    cx.run_until_parked();
    assert!(!drawn(cx, "depot drawer"));
    // It does not wait unseen under a view.
    #[cfg(debug_assertions)]
    view.update_in(cx, |v, window, cx| {
        v.toggle_depot(cx);
        assert!(v.depot_panel.is_some());
        v.open_panel(crate::plugins::shot_view(), window, cx);
        assert!(v.depot_panel.is_none());
    });
}

#[test]
fn lines_depot_summary_counts_all_lines_and_handles_missing_kinds() {
    use crate::window::arrivals::depot_summary;
    use gpui_kit::assets::IconName;

    let mut depot = FlowDepot::default();
    let (icon, text) = depot_summary(&depot);
    assert!(icon.is_none());
    assert_eq!(text, "0 lines · 0 in transit");

    depot.kind = "dir".into();
    depot.flows.push(Flow::default());
    let (icon, text) = depot_summary(&depot);
    assert!(matches!(icon, Some(IconName::Folder)));
    assert_eq!(text, "Directory · 1 line · 0 in transit");

    depot.kind = "git".into();
    depot.flows.push(Flow::default());
    depot.travelling = 8;
    let (icon, text) = depot_summary(&depot);
    assert!(matches!(icon, Some(IconName::GitBranch)));
    assert_eq!(text, "Git repository · 2 lines · 8 in transit");
}

#[gpui::test]
fn lines_sample_remote_copies_and_opens_the_full_url(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &flows_board());
    yard.answer("Arrivals", &arrivals_board());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let opened = opened_pages(&view, cx);
    to_timetable(&view, cx);
    wait(cx, "the depot", |cx| drawn(cx, "row footplate"));
    click_on(cx, "row footplate");
    view.update(cx, |v, cx| {
        v.depot_panel = Some(crate::window::depot::DepotPanel::sample_repository());
        cx.notify();
    });
    wait(cx, "the remote", |cx| drawn(cx, "copy depot remote"));
    let url = "https://github.com/yardr-dev/footplate";
    click_on(cx, "copy depot remote");
    assert_eq!(clipboard(cx).as_deref(), Some(url));
    click_on(cx, "open depot remote");
    assert_eq!(opened.borrow().as_slice(), [url]);
    click_on(cx, "copy depot path");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("/home/jo/projects/footplate")
    );
}

#[gpui::test]
fn the_line_view_keeps_long_group_names_inside_the_list(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows_mixed_groups());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    to_timetable(&view, cx);
    open_flow_list(&view, cx, "yardr", "default");
    for text in [settings::TEXT_MIN, settings::TEXT, settings::TEXT_MAX] {
        view.update(cx, |v, cx| {
            v.set(
                Settings {
                    text,
                    ..v.settings.clone()
                },
                cx,
            )
        });
        let new = bounds_of(cx, "flow group default new");
        let review = bounds_of(cx, "flow group default review");
        assert_eq!(new.size.height, review.size.height);
        assert!(bounds_of(cx, "flow group count default new 1").right() <= new.right());
    }
}

#[gpui::test]
fn a_line_s_click_shows_every_backlog_row_and_landed_beads_in_order(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows_landings());
    yard.answer_for("Bead", "bead", "yd-r9pn", &bead_landed());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1440.), px(1100.)));
    to_timetable(&view, cx);
    open_flow_list(&view, cx, "yardr", "default");
    assert!(drawn(cx, "flow group count default backlog 8"));
    for n in 1..=8 {
        assert!(drawn(cx, &format!("flow row yd-b{n}")));
    }
    for bead in ["yd-work", "yd-zulu", "yd-blocked", "yd-plain"] {
        assert!(drawn(cx, &format!("flow row {bead}")), "{bead}");
    }
    assert!(!drawn(cx, "flow landed yd-r9pn"));
    click_on(cx, "flow group default merged");
    wait(cx, "the landings", |cx| drawn(cx, "flow landed yd-q04p"));
    assert!(
        bounds_of(cx, "flow landed yd-r9pn").top() < bounds_of(cx, "flow landed yd-q04p").top()
    );
    click_on(cx, "flow landed yd-r9pn");
    wait(cx, "the preview", |cx| drawn(cx, "bead title yd-r9pn"));
    click_on(cx, "drawer open");
    wait(cx, "the landed bead", |cx| drawn(cx, "drawer collapse"));
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("yd-r9pn".into())));
    cx.simulate_keystrokes("escape");
    wait(cx, "back to the line", |cx| {
        drawn(cx, "flow landed yd-q04p")
    });
    cx.simulate_keystrokes("escape");
    open_flow_list(&view, cx, "yardr", "no-landings");
    assert!(!drawn(cx, "flow group no-landings merged"));
}

/// The bead sidebar's keys do what the shortcuts sheet says of them, though no
/// binding names them, and rest while something stands over the sidebar.
#[gpui::test]
fn the_bead_sidebar_s_keys_do_what_the_sheet_says(cx: &mut TestAppContext) {
    use crate::window::inspector::BeadTab;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows_panel());
    yard.answer("Bead", &bead_zulu());
    let (view, cx) = on_lines(&yard, 1440., cx);
    open_flow_list(&view, cx, "yardr", "default");
    click_on(cx, "flow row yd-zulu");
    wait(cx, "the sidebar", |cx| drawn(cx, "bead title yd-zulu"));
    let tab = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.inspector.side.tab);
    for (keys, shown) in [
        ("alt-2", BeadTab::Activity),
        ("alt-3", BeadTab::Details),
        ("alt-1", BeadTab::Description),
    ] {
        cx.simulate_keystrokes(keys);
        assert!(tab(cx) == shown, "{keys}");
    }
    // Under what stands over the window they are nobody's.
    cx.simulate_keystrokes("secondary-k");
    assert!(view.read_with(cx, |v, _| v.going.is_some()));
    cx.simulate_keystrokes("alt-2 alt-c");
    assert!(tab(cx) == BeadTab::Description);
    assert_eq!(clipboard(cx), None);
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("alt-c");
    assert_eq!(clipboard(cx).as_deref(), Some("yd-zulu"));
    cx.simulate_keystrokes("alt-enter");
    wait(cx, "the bead whole", |cx| drawn(cx, "drawer collapse"));
    cx.simulate_keystrokes("alt-enter");
    wait(cx, "the sidebar again", |cx| {
        drawer_of(&view, cx).as_deref() == Some("yd-zulu")
    });
}

/// A bead opened whole from a flow has its asks' cards under Description
/// alone: under Activity F6 leads to none of them, and a refusal of what was
/// answered there is said in the toast.
#[gpui::test]
fn a_card_behind_another_tab_takes_no_key_and_its_refusal_is_told(cx: &mut TestAppContext) {
    use crate::window::inspector::BeadTab;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows_panel());
    let mut bead: Value = serde_json::from_str(&bead_zulu()).unwrap();
    bead["result"]["asks"] = json!([{"ask": 7, "to": "jo", "asker": "yardmaster",
        "since": "2026-10-10T11:00:00Z", "question": "Which way?",
        "options": [{"label": "Left"}, {"label": "Right"}],
        "recommend": 1, "state": "open"}]);
    yard.answer("Bead", &bead.to_string());
    let mut asked = super::answer_in_place::queued(7);
    asked["bead"] = json!("yd-zulu");
    yard.answer("UserAsks", &super::answer_in_place::queue(&[asked]));
    yard.answer(
        "AnswerAsk",
        r#"{"error": {"code": "error", "message": "the ask moved on"}}"#,
    );
    let (view, cx) = on_lines(&yard, 1440., cx);
    open_flow_list(&view, cx, "yardr", "default");
    click_on(cx, "flow row yd-zulu");
    wait(cx, "the sidebar", |cx| drawn(cx, "bead title yd-zulu"));
    cx.simulate_keystrokes("alt-enter");
    wait(cx, "the card on the page", |cx| {
        drawn(cx, "inline card yd-zulu 7")
    });
    let on_card = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.inline_focused(window, cx).is_some())
    };
    cx.simulate_keystrokes("alt-2");
    assert!(!drawn(cx, "inline card yd-zulu 7"));
    cx.simulate_keystrokes("f6");
    assert!(!on_card(cx));
    cx.simulate_keystrokes("alt-1 f6");
    assert!(on_card(cx));
    // The person turns to Activity before the yard has answered.
    view.update_in(cx, |v, window, cx| {
        v.answer_inline("yd-zulu".into(), 7, cx);
        v.turn_bead_tab(BeadTab::Activity, window, cx);
    });
    wait(cx, "the refusal in the toast", |cx| {
        notice(&view, cx).contains("the ask moved on")
    });
}

/// Work's list of depots has a search once there are many, which takes every
/// letter, those that are the window's keys too.
#[gpui::test]
fn work_s_search_of_many_depots_takes_every_letter(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut flows: Value = serde_json::from_str(&flows_panel()).unwrap();
    let depots = flows["result"]["depots"].as_array_mut().unwrap();
    for n in 0..12 {
        depots.push(json!({"name": format!("extra-{n}"), "kind": "git",
            "travelling": 0, "flows": []}));
    }
    depots.push(json!({"name": "dxaine", "kind": "git", "travelling": 0, "flows": []}));
    yard.answer("Flows", &flows.to_string());
    let (view, cx) = on_lines(&yard, 1440., cx);
    cx.simulate_keystrokes("secondary-] secondary-]");
    assert!(view.read_with(cx, |v, _| v.home_open));
    view.update_in(cx, |v, window, cx| {
        v.home_picker.as_ref().unwrap().open_later(window, cx)
    });
    wait(cx, "the list", |cx| drawn(cx, "home depot extra-0"));
    cx.simulate_keystrokes("d x a i n e");
    cx.run_until_parked();
    assert!(drawn(cx, "home depot dxaine") && !drawn(cx, "home depot extra-0"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.dashboard.filter.clone()),
        "dxaine"
    );
}

/// `Flows` lists what landed alone, so a picked deliverable is read from the
/// yard's `closed` events, and one given up is not done work.
#[gpui::test]
fn work_lists_what_landed_and_what_closed_in_another_final_stage(cx: &mut TestAppContext) {
    let at = (chrono::Utc::now() - chrono::Duration::hours(2)).to_rfc3339();
    let stage = |name: &str, terminal: bool| json!({"stage": name, "terminal": terminal});
    let flows = json!({"result": {"depots": [{"name": "demo-work", "flows": [
        {"name": "code", "stages": [stage("new", false), stage("merged", true)],
         "landings": [{"bead": "demo-work-land", "title": "Landed", "landed_at": at}]},
        {"name": "deliverable", "type": "deliverable",
         "stages": [stage("new", false), stage("picked", true), stage("dropped", true)]}
    ]}]}});
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Head", r#"{"result": 40}"#);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows.to_string());
    for (seq, bead, stage) in [
        (11, "demo-work-land", "merged"),
        (12, "demo-work-pick", "picked"),
        (13, "demo-work-drop", "dropped"),
    ] {
        yard.answer_for(
            "Bead",
            "bead",
            bead,
            &json!({"result": {
                "id": bead, "title": bead, "stage": stage, "status": "closed"
            }})
            .to_string(),
        );
        yard.emit(
            &json!({"seq": seq, "kind": "closed", "bead": bead, "at": at,
                    "data": {"reason": stage}})
            .to_string(),
        );
    }
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1440.), px(1100.)));
    cx.update(|window, cx| view.update(cx, |v, cx| v.show_work(window, cx)));
    wait(cx, "the picked deliverable", |cx| {
        drawn(cx, "work demo-work-pick")
    });
    assert!(drawn(cx, "work demo-work-land"));
    assert!(!drawn(cx, "work demo-work-drop"));
    // The landed one stood in `Flows`, so it was not read again.
    let read = yard.asked("Bead");
    assert_eq!(read.len(), 2, "{read:?}");

    // One that closes while Work is open joins the list, and its row opens
    // the bead as a landed one does.
    yard.answer_for(
        "Bead",
        "bead",
        "demo-work-late",
        &json!({"result": {
            "id": "demo-work-late", "title": "Late", "stage": "picked", "status": "closed"
        }})
        .to_string(),
    );
    yard.emit(
        &json!({"seq": 41, "kind": "closed", "bead": "demo-work-late", "at": at,
                "data": {"reason": "picked"}})
        .to_string(),
    );
    wait(cx, "the bead that closed meanwhile", |cx| {
        drawn(cx, "work demo-work-late")
    });
    click_on(cx, "work demo-work-pick");
    wait(cx, "the picked bead's sidebar", |cx| {
        drawn(cx, "bead title demo-work-pick")
    });
}
