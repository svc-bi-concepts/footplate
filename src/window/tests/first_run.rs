//! Window tests of the first run, the away screens, the switcher and the
//! yards' section.
use super::*;

/// Fills the first run's window alone: no rail and no list, and on the top
/// line the settings, and the open yard where another one is listed.
#[cfg(unix)]
#[gpui::test]
fn the_first_run_fills_the_window_and_keeps_two_ways_out(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx, _) = at_yard(&dir, &standin::doctor_ready(), cx);
    assert!(!drawn(cx, "rail") && !drawn(cx, "list band"));
    // One yard: there is no other to switch to.
    assert!(drawn(cx, "settings") && !drawn(cx, "yard chip"));
    click_on(cx, "settings");
    assert!(settings_open(&view, cx));
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
    assert_eq!(step_of(&view, cx), Some(firstrun::Step::Yard));

    view.update(cx, |v, cx| {
        let far = settings::Yard::far("far", "https://127.0.0.1:1", "yard-far.token");
        v.settings.yards.push(far);
        cx.notify();
    });
    cx.run_until_parked();
    // The top line's words and the column share nothing.
    let (chip, step) = (bounds_of(cx, "yard chip"), bounds_of(cx, "setup column"));
    assert!(chip.bottom() <= step.top(), "{chip:?} {step:?}");
    click_on(cx, "yard chip");
    assert!(view.read_with(cx, |v, _| v.switching.is_some()));

    // Another yard opens in its place, and the first run waits.
    view.update_in(cx, |v, window, cx| v.switch_to("far", window, cx));
    cx.run_until_parked();
    assert!(!drawn(cx, "setup step"));
    assert!(view.read_with(cx, |v, _| v.first_run.is_none()
        && v.first_run_left.is_some()));
}

/// Return is the press of a step that is a form, and of the code's field.
/// On the others it does nothing: those buttons install, write or start.
#[cfg(unix)]
#[gpui::test]
fn return_acts_in_the_forms_and_nowhere_else(cx: &mut TestAppContext) {
    use crate::setup::standin;
    use firstrun::Step;

    let dir = tempfile::tempdir().unwrap();
    let (mut means, program, _) = stand_in_means(dir.path(), true);
    let there = Arc::new(AtomicUsize::new(0));
    let (fetched, installed) = (program.clone(), there.clone());
    let (made, installs) = (program.clone(), there.clone());
    means.yardr = Arc::new(move || match installed.load(Ordering::SeqCst) {
        0 => Err(fetch::NOT_THERE.to_string()),
        _ => Ok((fetched.clone(), None)),
    });
    means.install = Arc::new(move |_| {
        installs.fetch_add(1, Ordering::SeqCst);
        Ok(made.clone())
    });
    // The terminal's step stands too.
    let bin = dir.path().join("home/.local/bin");
    let mut doctor = standin::doctor_ready();
    doctor["machine"][0]["path"] = json!(bin.join("herdr"));
    standin::answers(&program, "doctor", 0, &doctor);
    means.machine.shell = Some(login_shell(dir.path(), "zsh", "/usr/bin:/bin"));
    means.machine.within = std::time::Duration::from_secs(60);
    let (view, cx) = no_yard(dir.path(), cx);
    view.update(cx, |v, _| v.means = means);

    let nothing = |cx: &mut VisualTestContext, step: Step| {
        let calls = standin::calls(&program).len();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(step_of(&view, cx), Some(step));
        assert_eq!(standin::calls(&program).len(), calls, "{step:?}");
        let busy = view.read_with(cx, |v, cx| {
            v.first_run.as_ref().unwrap().read(cx).busy.clone()
        });
        assert_eq!(busy, None, "{step:?}");
    };

    click_on(cx, "way here");
    wait(cx, "that there is no yardr", |cx| {
        setup_said(&view, cx) == fetch::NOT_THERE
    });
    nothing(cx, Step::Yardr);
    assert_eq!(there.load(Ordering::SeqCst), 0);
    click_on(cx, "setup again");
    at_step(&view, cx, Step::Needs);
    nothing(cx, Step::Needs);
    click_on(cx, "setup go on");
    assert_eq!(step_of(&view, cx), Some(Step::Terminal));
    nothing(cx, Step::Terminal);
    assert!(!dir.path().join("home/.zshrc").exists());
    click_on(cx, "setup path later");
    assert_eq!(step_of(&view, cx), Some(Step::Yard));

    // The form: its first field has the keys.
    standin::answers(&program, "init", 0, &json!({"harness": "claude"}));
    cx.simulate_keystrokes("enter");
    at_step(&view, cx, Step::Login);
    nothing(cx, Step::Login);
    assert!(drawn(cx, "setup log in"));
    click_on(cx, "setup log in");
    wait(cx, "the ways to log in", |cx| drawn(cx, "setup method 0"));
    click_on(cx, "setup method 0");
    wait(cx, "the code's field", |cx| drawn(cx, "setup code"));
    // An empty code is not sent, and a typed one is.
    cx.simulate_input("good#code");
    cx.simulate_keystrokes("enter");
    wait(cx, "the question", |cx| drawn(cx, "setup prove"));
    let answered = standin::answered(&program).len();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(standin::answered(&program).len(), answered);
    assert!(drawn(cx, "setup prove"));
    click_on(cx, "setup no proof");
    at_step(&view, cx, Step::Start);
    nothing(cx, Step::Start);

    standin::answers(&program, "up", 0, &json!({"up": true, "parts": []}));
    click_on(cx, "setup start");
    at_step(&view, cx, Step::Depot);
    // The yard runs: what is left is not gone on with later, and Skip is
    // the way past it.
    assert!(drawn(cx, "setup later") && !drawn(cx, "setup leave"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(setup_said(&view, cx).starts_with("A folder is wanted"));
    let folder = dir.path().join("essays");
    std::fs::create_dir(&folder).unwrap();
    type_setup(&view, cx, "folder", folder.to_str().unwrap());
    standin::answers(&program, "depot-add", 0, &json!({"name": "essays"}));
    standin::answers(
        &program,
        "depot-init",
        0,
        &json!({"result": {"created": 9}}),
    );
    cx.simulate_keystrokes("enter");
    at_step(&view, cx, Step::Bead);
    assert!(drawn(cx, "setup later") && !drawn(cx, "setup leave"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(setup_said(&view, cx).starts_with("The work wants a title"));
}

/// Leaving ends a login that is underway and keeps nothing of its code. What
/// else was typed and done stands when the person comes back.
#[cfg(unix)]
#[gpui::test]
fn leaving_ends_the_login_and_keeps_the_rest(cx: &mut TestAppContext) {
    use crate::setup::standin;
    use firstrun::Step;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx, program) = at_yard(&dir, &standin::doctor_ready_with_offers(), cx);
    type_setup(&view, cx, "your name", "Jo Deed");
    click_on(cx, "setup provider codex");
    click_on(cx, "setup provider claude");
    click_on(cx, "setup advanced");
    click_on(cx, "setup model fable");
    click_on(cx, "setup leave");
    assert!(view.read_with(cx, |v, _| v.first_run.is_none()));
    assert!(drawn(cx, "way here"));

    // Before the yard is made the machine is looked at again.
    go_on_from_needs(&view, cx);
    assert_eq!(step_of(&view, cx), Some(Step::Yard));
    assert_eq!(setup_typed(&view, cx, "your name"), "Jo Deed");
    assert_eq!(setup_picked(&view, cx), Some("fable".to_string()));

    // From here on the home holds a yard, which nothing runs.
    standin::answers(&program, "init", 0, &json!({"harness": "claude"}));
    standin::answers(&program, "status", 0, &standin::status(false, false));
    click_on(cx, "setup create");
    at_step(&view, cx, Step::Login);
    click_on(cx, "setup log in");
    wait(cx, "the ways to log in", |cx| drawn(cx, "setup method 0"));
    click_on(cx, "setup method 0");
    wait(cx, "the code's field", |cx| drawn(cx, "setup code"));
    cx.simulate_input("good#code");
    assert_eq!(setup_typed(&view, cx, "code"), "good#code");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let left = view.read_with(cx, |v, _| {
        assert!(v.first_run.is_none());
        v.first_run_left.clone().unwrap()
    });
    left.read_with(cx, |left, cx| {
        assert_eq!(left.typed_in("code", cx), "");
        assert_eq!(left.typed_in("your name", cx), "Jo Deed");
        assert_eq!(left.said, None);
    });

    // The yard is made and stands stopped, and that screen has the way on:
    // the step is where it was, with no login underway.
    goes_on_with_setup(&view, cx, &program, Step::Login);
    assert!(drawn(cx, "setup log in") && !drawn(cx, "setup code"));
    assert!(
        !(standin::answered(&program).iter()).any(|answer| answer.contains("good#code")),
        "the code was sent"
    );

    // Left at the start of the yard, it is gone on with there.
    click_on(cx, "setup logged in");
    assert_eq!(step_of(&view, cx), Some(Step::Start));
    click_on(cx, "setup leave");
    goes_on_with_setup(&view, cx, &program, Step::Start);

    // So it is where its start did not end: its processes run and nothing
    // answers.
    standin::answers(&program, "status", 0, &standin::status(true, false));
    click_on(cx, "setup leave");
    waits_stopped(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.away_as()),
        yards::AwayAs::Silent
    );
    goes_on_with_setup(&view, cx, &program, Step::Start);
    standin::answers(&program, "status", 0, &standin::status(false, false));

    // While the yard is started there is nothing to go on with, and what
    // cannot be gone on with is not offered.
    click_on(cx, "setup leave");
    waits_stopped(&view, cx);
    view.update(cx, |v, cx| {
        v.switch_busy = Some(SwitchBusy::Starting);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!drawn(cx, "way here"));
    view.update(cx, |v, cx| {
        v.switch_busy = None;
        v.first_run_left = None;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(drawn(cx, "switch start") && !drawn(cx, "way here"));
    view.update_in(cx, |v, window, cx| v.set_up_here(window, cx));
    assert_eq!(step_of(&view, cx), None);
}

/// A setup left before it made its yard is not gone on with over one that
/// was made meanwhile some other way: that yard is only stopped, and Start is
/// its first act.
#[cfg(unix)]
#[gpui::test]
fn a_setup_left_before_its_yard_is_not_gone_on_with_over_another(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx, program) = at_yard(&dir, &standin::doctor_ready_with_offers(), cx);
    standin::answers(&program, "status", 0, &standin::status(false, false));
    click_on(cx, "setup leave");
    waits_stopped(&view, cx);
    assert!(view.read_with(cx, |v, _| v.first_run_left.is_some()));
    view.read_with(cx, |v, cx| assert!(!v.continues_setup(cx)));
    cx.simulate_resize(gpui::size(px(900.), px(700.)));
    assert!(drawn(cx, "switch start") && !drawn(cx, "way here"));
}

/// Waits until the window has read that its yard is made and stopped.
#[cfg(unix)]
fn waits_stopped(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    wait(cx, "the stopped yard read", |cx| {
        settled(view, cx) && view.read_with(cx, |v, _| v.yard_is_stopped())
    });
}

/// Presses the stopped yard's first button, before its Start, which goes on
/// with the setup at `step` and asks nothing of yardr.
#[cfg(unix)]
fn goes_on_with_setup(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
    program: &std::path::Path,
    step: firstrun::Step,
) {
    waits_stopped(view, cx);
    assert!(!view.read_with(cx, |v, _| v.sets_up_here()));
    let (way, start) = (bounds_of(cx, "way here"), bounds_of(cx, "switch start"));
    assert!(way.right() <= start.left(), "{way:?} {start:?}");
    let calls = crate::setup::standin::calls(program).len();
    click_on(cx, "way here");
    assert_eq!(step_of(view, cx), Some(step));
    assert_eq!(crate::setup::standin::calls(program).len(), calls);
}

/// "Back" stands where nothing is written yet, and takes nothing that was
/// typed with it.
#[cfg(unix)]
#[gpui::test]
fn back_stands_before_the_yard_is_made_and_not_after(cx: &mut TestAppContext) {
    use crate::setup::standin;
    use firstrun::Step;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = at_terminal(&dir, "zsh", true, cx);
    click_on(cx, "way here");
    at_step(&view, cx, Step::Needs);
    assert!(!drawn(cx, "setup back"));
    click_on(cx, "setup go on");
    assert_eq!(step_of(&view, cx), Some(Step::Terminal));
    click_on(cx, "setup back");
    assert_eq!(step_of(&view, cx), Some(Step::Needs));
    click_on(cx, "setup go on");
    click_on(cx, "setup path later");
    assert_eq!(step_of(&view, cx), Some(Step::Yard));
    type_setup(&view, cx, "your name", "Jo Deed");
    // The terminal's step was passed and is still there to go back to.
    click_on(cx, "setup back");
    assert_eq!(step_of(&view, cx), Some(Step::Terminal));
    click_on(cx, "setup path later");
    assert_eq!(setup_typed(&view, cx, "your name"), "Jo Deed");

    let program = dir.path().join("fetched/yardr");
    standin::answers(&program, "init", 0, &json!({"harness": "claude"}));
    click_on(cx, "setup create");
    at_step(&view, cx, Step::Login);
    assert!(!drawn(cx, "setup back"));
    click_on(cx, "setup logged in");
    assert_eq!(step_of(&view, cx), Some(Step::Start));
    assert!(!drawn(cx, "setup back"));
}

/// At the window's floor the step's body scrolls and its foot stays in
/// view, with every default open and the largest text.
#[cfg(unix)]
#[gpui::test]
fn the_foot_stays_in_view_in_the_smallest_window(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx, _) = at_yard(&dir, &standin::doctor_ready_with_offers(), cx);
    click_on(cx, "setup advanced");
    cx.simulate_resize(gpui::size(
        px(metrics::WINDOW_MIN),
        px(metrics::WINDOW_MIN_H),
    ));
    frames(cx);
    for selector in ["setup step", "setup foot", "setup create", "setup leave"] {
        let bounds = bounds_of(cx, selector);
        assert!(
            bounds.top() >= px(metrics::PANE_HEAD) && bounds.bottom() <= px(metrics::WINDOW_MIN_H),
            "{selector} {bounds:?}"
        );
    }
    let (body, foot) = (bounds_of(cx, "setup body"), bounds_of(cx, "setup foot"));
    assert!(body.size.height > px(120.), "{body:?}");
    assert!(body.bottom() <= foot.top() + px(1.), "{body:?} {foot:?}");
    // What is said stands over the foot, whole.
    type_setup(&view, cx, "your name", " ");
    click_on(cx, "setup create");
    let said = bounds_of(cx, "setup said");
    assert!(said.bottom() <= bounds_of(cx, "setup foot").top());
}

/// What explains and what warns is as large as what is read.
#[cfg(unix)]
#[gpui::test]
fn the_words_that_consent_or_warn_are_read_at_the_size_of_what_is_read(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (_view, cx, _) = at_yard(&dir, &standin::doctor_ready(), cx);
    reads_as_body(cx, "setup change later");
    reads_as_body(cx, "setup style note");
    click_on(cx, "setup advanced");
    reads_as_body(cx, "setup yardmaster note");
}

/// Tab goes from a field to what is chosen under it, where space chooses.
#[cfg(unix)]
#[gpui::test]
fn tab_goes_round_the_step_and_space_picks(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx, _) = at_yard(&dir, &standin::doctor_ready_with_offers(), cx);
    assert_eq!(setup_picked(&view, cx), Some("opus".to_string()));
    let space = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("space");
        let keystroke = gpui::Keystroke::parse("space").unwrap();
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
    };
    // The name's field has the keys: the first provider, then the second.
    cx.simulate_keystrokes("tab tab");
    space(cx);
    assert_eq!(setup_picked(&view, cx), Some("gpt-6-luna".to_string()));
    cx.simulate_keystrokes("shift-tab");
    space(cx);
    assert_eq!(setup_picked(&view, cx), Some("opus".to_string()));
    assert_eq!(step_of(&view, cx), Some(firstrun::Step::Yard));
    assert_eq!(setup_typed(&view, cx, "your name"), "jo");
}

/// A yard that is added in the settings while a first run stands under them
/// opens as one that is switched to does: the first run is left, and is not
/// what closing the settings shows. The settings keep the keys.
#[cfg(unix)]
#[gpui::test]
fn a_yard_added_in_the_settings_is_not_covered_by_the_first_run(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx, _) = at_yard(&dir, &standin::doctor_ready(), cx);
    type_setup(&view, cx, "your name", "Jo Deed");
    click_on(cx, "settings");
    let socket = dir.path().join("second/yard.sock");
    view.update_in(cx, |v, window, cx| {
        let set = |field: &Entity<gpui_kit::component::input::InputState>,
                   text: &str,
                   window: &mut Window,
                   cx: &mut Context<Footplate>| {
            field.update(cx, |field, cx| field.set_value(text, window, cx));
        };
        v.adding = Some(Adding::Near);
        set(&v.yard_name.clone(), "second", window, cx);
        set(&v.socket.clone(), socket.to_str().unwrap(), window, cx);
        v.add_near(cx);
    });
    cx.run_until_parked();
    assert!(settings_open(&view, cx));
    view.update_in(cx, |v, window, cx| {
        assert_eq!(v.yard, "second", "{:?}", v.yard_said);
        assert!(v.first_run.is_none());
        let left = v.first_run_left.as_ref().unwrap().read(cx);
        assert_eq!(left.typed_in("your name", cx), "Jo Deed");
        assert!(!v.line.focus_handle(cx).is_focused(window));
    });
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
    assert!(!drawn(cx, "setup step"));
}

/// A check that got no answer leaves one thing to do, and its button does it.
#[cfg(unix)]
#[gpui::test]
fn a_check_with_no_answer_is_made_again_by_its_one_button(cx: &mut TestAppContext) {
    use crate::setup::standin;
    use firstrun::Step;

    let dir = tempfile::tempdir().unwrap();
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 1, &json!({"error": "the disk is full"}));
    let (view, cx) = no_yard(dir.path(), cx);
    view.update(cx, |v, _| v.means = means);
    click_on(cx, "way here");
    at_step(&view, cx, Step::Needs);
    assert!(!setup_said(&view, cx).is_empty());
    assert!(!drawn(cx, "setup go on") && !drawn(cx, "setup back"));
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    click_on(cx, "setup check");
    wait(cx, "the way on", |cx| drawn(cx, "setup go on"));
    assert!(!drawn(cx, "setup check"));
}

/// A long refusal in the smallest window leaves the step its room and the
/// foot in view, and all of it can be scrolled to.
#[cfg(unix)]
#[gpui::test]
fn a_long_refusal_scrolls_over_the_foot(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx, _) = at_yard(&dir, &standin::doctor_ready(), cx);
    cx.simulate_resize(gpui::size(
        px(metrics::WINDOW_MIN),
        px(metrics::WINDOW_MIN_H),
    ));
    let first_run = view.read_with(cx, |v, _| v.first_run.clone().unwrap());
    first_run.update(cx, |first_run, cx| {
        first_run.said = Some(vec!["a line that yardr said"; 30].join("\n"));
        cx.notify();
    });
    frames(cx);
    let (news, foot) = (bounds_of(cx, "setup news"), bounds_of(cx, "setup foot"));
    assert!(news.bottom() <= foot.top() + px(1.), "{news:?} {foot:?}");
    assert!(foot.bottom() <= px(metrics::WINDOW_MIN_H));
    assert!(news.size.height > px(80.), "{news:?}");
    assert!(bounds_of(cx, "setup body").size.height > px(80.));
    assert!(bounds_of(cx, "setup said").bottom() > news.bottom());
    cx.simulate_event(gpui::ScrollEvent {
        position: news.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-5000.))),
        ..Default::default()
    });
    frames(cx);
    let said = bounds_of(cx, "setup said");
    assert!(said.bottom() <= news.bottom() + px(1.), "{said:?} {news:?}");
}
