//! Window tests of Lines: the list, a flow, the boards, the usage chip and a
//! bead's page.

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

/// The usage chip is never cut: with three dials it stands whole inside the
/// pane at every width, on the crumbs' row where that has room and on a row
/// of its own where not.
#[gpui::test]
fn the_usage_chip_stands_whole_at_every_width(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer("Providers", &steps_answer(json!({})));
    yard.answer("ProviderStatus", &three_dials());
    let (view, cx) = on_lines(&yard, 1280., cx);
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), "".into());
        v.select(flow, window, cx)
    });
    wait(cx, "three dials", |cx| drawn(cx, "usage meter 2"));
    let mut one_row = Vec::new();
    for width in [1280., 960., 624.] {
        cx.simulate_resize(gpui::size(px(width), px(700.)));
        cx.run_until_parked();
        let (chip, views) = (bounds_of(cx, "usage chip"), bounds_of(cx, "flow list"));
        one_row.push(chip.top() < views.bottom());
        let pane = view.update_in(cx, |v, window, _| v.pane(window));
        assert!(
            chip.left() >= px(width - pane) && chip.right() <= px(width),
            "{width} {chip:?}"
        );
        for at in 0..3 {
            let meter = bounds_of(cx, &format!("usage meter {at}"));
            let account = format!("usage meter {at} account");
            let right = match drawn(cx, &account) {
                true => bounds_of(cx, &account).right(),
                false => meter.right(),
            };
            assert!(
                meter.left() >= chip.left() && right <= chip.right(),
                "{width} {at} {meter:?} {chip:?}"
            );
            assert!(meter.bottom() <= chip.bottom());
        }
    }
    assert_eq!(one_row, [true, false, false]);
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
