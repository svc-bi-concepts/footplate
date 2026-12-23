//! Window tests of the Providers page and of the Yard view's own pages:
//! Agents & you, Connection, Telemetry and Start at login.

use super::*;

/// A yard whose Claude Code is on and whose Codex is as `codex` says, with
/// `lost` signed out, and the window on Providers once both are read.
fn on_providers<'a>(
    yard: &Yard,
    codex: Value,
    lost: Value,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("Providers", &steps_answer(codex));
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), json!([]), json!([]), lost),
    );
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    wait(cx, "the reads", |cx| {
        providers_of(&view, cx).is_some() && status_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    wait(cx, "the page", |cx| drawn(cx, "providers block Anthropic"));
    (view, cx)
}

/// A press on a row walks to it, and the bar under the page then names the
/// keys that act on that row; a press on its ⋯ is the menu's, and the row it
/// opened on stands chosen.
#[gpui::test]
fn a_press_walks_to_a_row_and_the_bar_names_its_keys(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_providers(&yard, json!({"installed": false}), json!([]), cx);
    let walked = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_band.clone());
    assert_eq!(walked(cx), None);
    assert!(!drawn(cx, "agents key ."));
    click_on(cx, "providers name Anthropic");
    assert_eq!(walked(cx).as_deref(), Some("block word claude"));
    for key in ["space", ".", "g"] {
        assert!(drawn(cx, &format!("agents key {key}")), "{key}");
    }
    cx.simulate_keystrokes(".");
    assert!(drawn(cx, "providers menu list block word claude"));
    cx.simulate_keystrokes("escape");
    assert_eq!(view.read_with(cx, |v, _| v.providers_menu.clone()), None);
    assert!(agents_open(&view, cx));
}

/// A kind not in use that is signed in keeps Remove Sign-In… in its ⋯: it
/// asks first, and Cancel sends nothing.
#[gpui::test]
fn a_kind_not_in_use_has_its_sign_in_removed_from_its_menu(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let codex = json!({"installed": true, "signed_in": "ChatGPT"});
    let (_view, cx) = on_providers(&yard, codex, json!([]), cx);
    assert!(drawn(cx, "providers offer codex"));
    assert!(drawn(cx, "providers state codex"));
    click_on(cx, "providers menu offer codex");
    click_on(cx, "providers menu item codex remove");
    wait(cx, "the question", |cx| {
        drawn(cx, "providers codex confirm")
    });
    assert!(yard.asked("ProviderStep").is_empty());
    click_on(cx, "providers codex confirm cancel");
    assert!(!drawn(cx, "providers codex confirm"));
    assert!(yard.asked("ProviderStep").is_empty());
}

/// What needs the person is whole at every width of the window, on as many
/// lines as it takes, with its step beside or under it and nothing past the
/// row's edge.
#[gpui::test]
fn a_cause_is_whole_in_the_smallest_window(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let lost = json!([{"kind": "claude", "at": in_minutes(-30), "crew": "yardmaster",
                       "group": ""}]);
    let (_view, cx) = on_providers(&yard, json!({"installed": false}), lost, cx);
    for (wide, high) in [(1280., 860.), (960., 640.), (WINDOW_MIN, 640.)] {
        cx.simulate_resize(gpui::size(px(wide), px(high)));
        let (row, cause, step) = (
            bounds_of(cx, "providers block Anthropic"),
            bounds_now(cx, "providers cause Anthropic"),
            bounds_now(cx, "providers step claude"),
        );
        assert_eq!(
            measured_text("providers cause Anthropic").0,
            "Claude Code sign-in lost 30m ago \u{b7} crew yardmaster"
        );
        assert!(
            measured_reach("providers cause Anthropic") <= cause.right() + px(1.)
                && cause.right() <= row.right()
                && step.right() <= row.right()
                && row.right() <= px(wide),
            "the cause runs out of its row at {wide}: {cause:?} {step:?} {row:?}"
        );
        assert!(!cause.intersects(&step), "at {wide}: {cause:?} {step:?}");
    }
}

/// A harness that lists no models is asked again from its own row: the read
/// is made anew, one at a time, and the cause goes once the models are told.
#[gpui::test]
fn a_harness_that_lists_no_models_is_asked_again_from_its_row(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let timeout = "list timed out after 20s";
    yard.answer("Providers", &providers_answer(timeout));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    click_on(cx, "agents tile");
    let idle = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            model.providers().is_some() && !model.providers_asking()
        })
    };
    wait(cx, "the page", |cx| {
        idle(&view, cx) && drawn(cx, "providers block OpenAI")
    });
    let cause = measured_text("providers cause OpenAI").0;
    assert!(cause.ends_with(timeout), "{cause}");
    // While a read is out the button waits for it.
    let asked = yard.asked("Providers").len();
    view.update(cx, |v, cx| {
        let _ = v.model.as_mut().unwrap().ask_providers();
        cx.notify();
    });
    cx.run_until_parked();
    click_on(cx, "providers list again codex");
    assert_eq!(yard.asked("Providers").len(), asked);
    view.update(cx, |v, cx| v.change(cx, Model::ask_providers));
    wait(cx, "the read", |cx| idle(&view, cx));

    yard.answer("Providers", &providers_answer(""));
    let asked = yard.asked("Providers").len();
    click_on(cx, "providers list again codex");
    wait(cx, "no cause", |cx| {
        idle(&view, cx) && !drawn(cx, "providers cause OpenAI")
    });
    assert_eq!(yard.asked("Providers").len(), asked + 1);
    assert!(!drawn(cx, "providers list again codex"));
}

/// The keys bring the row they walk to into view where the page is longer
/// than the window.
#[gpui::test]
fn the_row_walked_to_is_brought_into_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let codex = json!({"installed": true, "signed_in": "ChatGPT"});
    let (view, cx) = on_providers(&yard, codex, json!([]), cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    cx.simulate_keystrokes("tab tab");
    assert_eq!(
        view.read_with(cx, |v, _| v.agents_band.clone()).as_deref(),
        Some("offer codex")
    );
    cx.run_until_parked();
    let (pane, row) = (
        bounds_of(cx, "agents pane"),
        bounds_of(cx, "providers offer codex"),
    );
    assert!(
        row.top() >= pane.top() - px(1.) && row.bottom() <= pane.bottom() + px(1.),
        "the row walked to is out of view: {row:?} in {pane:?}"
    );
}

/// The window on Connection, with the settings kept in `file`.
fn on_connection<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    cx.update(|cx| {
        bind_keys(cx);
    });
    let (view, cx) = opened_kept(yard, file, cx);
    cx.simulate_keystrokes("secondary-shift-y");
    click_on(cx, "agents entry connection");
    (view, cx)
}

/// An address is kept by leaving its field and by Return, with Save beside
/// it only while it is another than is kept; what is no address says so
/// under its own row and changes nothing.
#[gpui::test]
fn an_address_is_kept_by_return_and_by_leaving_its_field(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = on_connection(&yard, &dir.path().join("settings.json"), cx);
    let (first, second) = (view_up(), view_up());
    // The window is in front: going behind another is no leaving.
    cx.update(|window, _| window.activate_window());
    assert!(!drawn(cx, "view effect") && !drawn(cx, "view save"));
    click_on(cx, "view address");
    cx.simulate_input(&first);
    assert!(drawn(cx, "view effect") && drawn(cx, "view save"));
    assert_eq!(entry_of(&view, cx).web_view, "");
    cx.simulate_keystrokes("enter");
    assert_eq!(entry_of(&view, cx).web_view, first);
    assert!(!drawn(cx, "view save") && !drawn(cx, "view effect"));
    // Leaving it for the other field keeps it too.
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(&second);
    assert_eq!(entry_of(&view, cx).web_view, first);
    click_on(cx, "run address");
    cx.run_until_parked();
    assert_eq!(entry_of(&view, cx).web_view, second);
    // What is no address is said under its row, and kept nowhere.
    cx.simulate_input("plantime");
    click_on(cx, "view address");
    cx.run_until_parked();
    assert_eq!(entry_of(&view, cx).run_base, "");
    assert!(drawn(cx, "run said") && !drawn(cx, "view said"));
    assert!(drawn(cx, "run save"));
}

/// Esc in an address's field shuts the view and keeps nothing: what was typed
/// stands in its field with its Save when the view is back, and leaving the
/// field from there keeps it.
#[gpui::test]
fn esc_in_an_address_keeps_nothing_and_loses_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = on_connection(&yard, &dir.path().join("settings.json"), cx);
    let base = view_up();
    cx.update(|window, _| window.activate_window());
    click_on(cx, "view address");
    cx.simulate_input(&base);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!agents_open(&view, cx));
    assert_eq!(entry_of(&view, cx).web_view, "");
    cx.simulate_keystrokes("secondary-shift-y");
    assert!(drawn(cx, "view save"));
    click_on(cx, "view address");
    click_on(cx, "run address");
    cx.run_until_parked();
    assert_eq!(entry_of(&view, cx).web_view, base);
}

/// An address that could not be written to the settings file says so where it
/// was typed: its Save is gone, since the window goes by it already.
#[gpui::test]
fn an_address_the_file_does_not_take_says_so_on_its_page(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let file = dir.path().join("kept").join("settings.json");
    let (view, cx) = on_connection(&yard, &file, cx);
    assert!(!drawn(cx, "connection said"));
    // The folder's place is taken by a file: nothing can be written there.
    std::fs::remove_dir_all(dir.path().join("kept")).ok();
    std::fs::write(dir.path().join("kept"), "").unwrap();
    click_on(cx, "view address");
    cx.simulate_input(&view_up());
    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |v, _| v.unkept.is_some()));
    assert!(drawn(cx, "connection said"));
}

/// A style the yard refuses goes back to the one it keeps, with its words
/// under the row; the line about the person is not touched.
#[cfg(unix)]
#[gpui::test]
fn a_refused_style_goes_back_with_the_yard_s_words_under_it(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    cx.update(|cx| {
        bind_keys(cx);
    });
    let (view, cx) = opened_kept(&yard, &dir.path().join("settings.json"), cx);
    let (means, program, _) = stand_in_means(dir.path(), false);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    standin::answers(
        &program,
        "settings-get",
        0,
        &json!([
            {"key": "operator_style", "value": "work", "from": "set"},
            {"key": "operator_note", "value": "I read code", "from": "set"},
        ]),
    );
    standin::answers(
        &program,
        "settings-set",
        1,
        &json!({"error": "the store is read-only"}),
    );
    view.update(cx, |v, _| v.means = means);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    wait(cx, "the switch read", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.switch_status.is_some())
    });
    cx.simulate_keystrokes("secondary-shift-y");
    click_on(cx, "agents entry agents-you");
    wait(cx, "the settings read", |cx| {
        view.read_with(cx, |v, _| v.operator_read)
    });
    click_on(cx, "agents style guide");
    wait(cx, "the refusal", |cx| drawn(cx, "agents said"));
    let said = operator_said(&view, cx);
    assert!(said.contains("the store is read-only"), "{said}");
    assert_eq!(view.read_with(cx, |v, _| v.operator_style), 2);
    assert_eq!(operator_about(&view, cx), "I read code");
    let (style, said, about) = (
        bounds_of(cx, "agents style band"),
        bounds_of(cx, "agents said"),
        bounds_of(cx, "agents about band"),
    );
    assert!(
        style.bottom() <= said.top() + px(1.) && said.bottom() <= about.top() + px(1.),
        "the words are not under the style: {style:?} {said:?} {about:?}"
    );
}

/// The words telemetry is turned on under stand under its switch, at the
/// size of what is read, whether it is on or off, and how the data is
/// deleted stands over the payload.
#[gpui::test]
fn the_words_of_telemetry_s_consent_stand_under_its_switch(cx: &mut TestAppContext) {
    for on in [false, true] {
        let yard = Yard::start();
        a_yard_of_jo(&yard);
        let mut preview = json!({
            "install_id": "", "telemetry": "off", "since": "",
            "sending_day": "2026-10-28", "source_days": ["2026-10-27"],
            "hosted": false, "no_batch": "off"});
        if on {
            preview["install_id"] = json!("3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90");
            preview["telemetry"] = json!("on");
            preview["request"] = json!({"batch": [{"event": "yardr_daily"}]});
        }
        yard.answer("TelemetryShow", &json!({"result": preview}).to_string());
        let (_view, cx) = opened(&yard, &["Shall I land it?"], cx);
        cx.simulate_keystrokes("secondary-shift-y");
        click_on(cx, "agents entry telemetry");
        let switch = bounds_of(cx, "telemetry switch");
        for words in [
            "telemetry questions",
            "telemetry profile",
            "telemetry id words",
        ] {
            assert!(bounds_of(cx, words).top() >= switch.bottom(), "{words}");
            reads_as_body(cx, words);
        }
        assert_eq!(drawn(cx, "telemetry deletion"), on);
        if on {
            reads_as_body(cx, "telemetry deletion");
            assert!(
                bounds_of(cx, "telemetry deletion").bottom()
                    <= bounds_of(cx, "telemetry payload").top()
            );
        }
        assert!(yard.asked("TelemetrySet").is_empty());
    }
}

/// A page that is only read says so first, in one sentence, with nothing to
/// press.
#[gpui::test]
fn a_page_that_is_only_read_says_whose_it_is(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Settings", r#"{"result": {"operator": "mckean"}}"#);
    let (_view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_keystrokes("secondary-shift-y");
    click_on(cx, "agents entry agents-you");
    assert!(drawn(cx, "agents read only"));
    reads_as_body(cx, "agents read only");
    for control in [
        "agents style band",
        "agents about",
        "agents save",
        "shell cards",
    ] {
        assert!(!drawn(cx, control), "{control}");
    }
}

/// Every working style is whole and pressed at every width of the window:
/// side by side where the page has the room, else one under the other.
#[cfg(unix)]
#[gpui::test]
fn every_working_style_can_be_picked_at_every_width(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let (means, program, _) = stand_in_means(dir.path(), false);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    standin::answers(
        &program,
        "settings-get",
        0,
        &json!([{"key": "operator_style", "value": "show", "from": "set"}]),
    );
    standin::answers(&program, "settings-set", 0, &json!({}));
    view.update(cx, |v, _| v.means = means);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    cx.simulate_keystrokes("secondary-shift-y");
    click_on(cx, "agents entry agents-you");
    wait(cx, "the settings read", |cx| {
        view.read_with(cx, |v, _| v.operator_read)
    });
    for (wide, listed, style) in [(1280., false, "report"), (WINDOW_MIN, true, "guide")] {
        cx.simulate_resize(gpui::size(px(wide), px(700.)));
        assert_eq!(drawn(cx, "agents style list"), listed, "{wide}");
        let row = bounds_of(cx, "agents style band");
        for (key, ..) in crate::setup::STYLES {
            let at = bounds_now(cx, &format!("agents style {key}"));
            assert!(at.right() <= row.right(), "{key} at {wide}: {at:?} {row:?}");
        }
        click_on(cx, &format!("agents style {style}"));
        wait(cx, "the style kept", |cx| {
            view.read_with(cx, |v, _| {
                v.operator_kept.style == style && v.operator_busy.is_none()
            })
        });
    }
}
