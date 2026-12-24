//! Window tests of the settings as a place, and the Yard view's own pages.

use super::*;

/// The settings open on `section` over jo's yard.
fn settings_on<'a>(
    section: Section,
    file: &std::path::Path,
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let (view, cx) = opened_kept(yard, file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    view.update_in(cx, |v, window, cx| {
        v.settings.section = section;
        v.toggle_settings(window, cx);
    });
    assert!(settings_open(&view, cx));
    (view, cx)
}

/// The words of consent and of consequence stand whole at the size of the
/// text, each under the control it is of, in the widest window and in the
/// narrowest: what closing the window does under the item's switch, what a
/// voice session sends under voice's, and what it costs under the limit.
#[gpui::test]
fn what_a_switch_means_is_whole_under_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = settings_on(Section::ThisWindow, &file, &yard, cx);
    let under = |cx: &mut VisualTestContext, control: &str, note: &str| {
        for (wide, high) in [(1280., 860.), (WINDOW_MIN, WINDOW_MIN_H)] {
            cx.simulate_resize(gpui::size(px(wide), px(high)));
            let (switch, words) = (bounds_now(cx, control), bounds_now(cx, note));
            assert!(
                words.top() >= switch.bottom(),
                "{note} {words:?} is not under {control} {switch:?} at {wide}"
            );
            reads_as_body(cx, note);
        }
    };
    if cfg!(not(windows)) {
        under(cx, "menu bar switch", "menu bar note");
    }
    view.update(cx, |v, cx| v.pick_section(Section::Voice, cx));
    under(cx, "voice switch", "voice plain");
    view.update(cx, |v, cx| v.voice_on(true, cx));
    under(cx, "voice switch", "voice plain");
    under(cx, "voice idle 5", "voice idle line");
}

/// In the narrowest window a wide control stands under its words, and
/// nothing of a section leaves the pane at its side.
#[gpui::test]
fn nothing_of_a_section_leaves_a_narrow_pane(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = settings_on(Section::ThisWindow, &file, &yard, cx);
    view.update(cx, |v, cx| {
        v.voice_on(true, cx);
        v.resize(1, cx);
    });
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    let holds = |cx: &mut VisualTestContext, section: Section, controls: &[&str]| {
        view.update(cx, |v, cx| v.pick_section(section, cx));
        cx.run_until_parked();
        let pane = bounds_now(cx, "settings pane");
        for control in controls {
            let at = bounds_now(cx, control);
            assert!(
                at.left() >= pane.left() && at.right() <= pane.right(),
                "{control} {at:?} leaves the pane {pane:?}"
            );
        }
    };
    holds(
        cx,
        Section::ThisWindow,
        &["key hints switch", "settings reveal", "about show"],
    );
    holds(
        cx,
        Section::Appearance,
        &[
            "look auto",
            "look dark",
            "text smaller",
            "text larger",
            "text usual",
        ],
    );
    // Both of its controls go under their words together, from one edge:
    // beside the three looks the largest text broke the row's own word.
    let (look, text) = (
        bounds_now(cx, "look auto").left(),
        bounds_now(cx, "text smaller").left(),
    );
    assert!((look - text).abs() <= px(4.), "{look:?} and {text:?}");
    holds(
        cx,
        Section::Voice,
        &[
            "voice key",
            "voice pick",
            "voice microphone",
            "voice idle 5",
            "voice idle 10",
            "voice idle 30",
        ],
    );
    let (words, control) = (
        bounds_now(cx, "voice key line"),
        bounds_now(cx, "voice key"),
    );
    assert!(
        control.top() >= words.bottom(),
        "{control:?} beside {words:?}"
    );
    holds(cx, Section::Plugins, &["check-plugins", "pick-plugin"]);
    holds(
        cx,
        Section::Updates,
        &["update check now", "update check switch"],
    );
}

/// The Plugins section has each installed view as a row with its switch and
/// the way to take it off, says what the catalog's failure kept from being
/// done and then the failure as it came, and asks before a view is removed.
#[gpui::test]
fn the_plugins_section_has_a_row_for_each_view_and_says_what_failed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = settings_on(Section::Appearance, &file, &yard, cx);
    let installed = crate::plugins::tests::installed_fixture(dir.path());
    let id = installed[0].id.clone();
    view.update(cx, |v, cx| {
        v.installed = installed;
        // The section as it stands once its list was asked for: the test
        // asks no catalog and reads no store.
        v.settings.section = Section::Plugins;
        v.plugins.error = Some("The catalog answered 503.".into());
        cx.notify();
    });
    cx.run_until_parked();
    // The reason stands under the plain sentence, both in the first group.
    let (fault, error) = (
        bounds_of(cx, "plugins fault"),
        bounds_of(cx, "plugins error"),
    );
    assert!(error.top() >= fault.bottom(), "{error:?} under {fault:?}");
    reads_as_body(cx, "plugins error");
    let row = bounds_of(cx, &format!("view {id}"));
    let switch = bounds_of(cx, &format!("view {id} switch"));
    let remove = bounds_of(cx, &format!("remove {id}"));
    assert!(row.top() >= error.bottom());
    assert!(row.contains(&switch.center()) && row.contains(&remove.center()));
    assert!(remove.right() <= switch.left());
    // Remove… asks first, and Esc takes the question back with the view
    // where it was.
    click_on(cx, &format!("remove {id}"));
    assert_eq!(
        view.read_with(cx, |v, _| v.plugins.removing.clone()),
        Some(id)
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(view.read_with(cx, |v, _| v.plugins.removing.clone()), None);
    assert!(settings_open(&view, cx));
    assert_eq!(view.read_with(cx, |v, _| v.installed.len()), 1);
}

/// What a key or a menu opens over Remove… of a view, or shows in place of
/// it, leaves no question behind: its Esc is its own, the settings are as they
/// were when it is left, and the view stays installed.
#[gpui::test]
fn a_view_s_removal_is_not_asked_under_what_is_opened_over_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    a_far_yard_of_jo(&far);
    let file = three_yards(dir.path(), &second, &far);
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    let posthog = crate::fake::Posthog::start();
    let installed = crate::plugins::tests::installed_fixture(dir.path());
    let id = installed[0].id.clone();
    view.update(cx, |v, _| {
        v.means.feedback = feedback_to(&posthog);
        v.installed = installed;
    });
    // The section as it stands once its list was asked for: the test asks no
    // catalog and reads no store.
    let ask = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            if v.settings_open {
                return;
            }
            v.settings.section = Section::Appearance;
            v.toggle_settings(window, cx);
        });
        view.update(cx, |v, cx| {
            v.settings.section = Section::Plugins;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(!drawn(cx, &format!("remove view {id}")));
        click_on(cx, &format!("remove {id}"));
        assert!(drawn(cx, &format!("remove view {id}")));
    };
    let asked = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.plugins.removing.is_some())
    };

    // What stands over the settings, and Esc at it.
    type Open = fn(&mut Footplate, &mut Window, &mut Context<Footplate>);
    type Stands = fn(&Footplate) -> bool;
    let over: [(&str, Open, Stands); 7] = [
        // What Linux and Windows have in place of a Mac's menu bar.
        (
            "the window's menu",
            |v, window, cx| {
                v.means.apple = false;
                v.toggle_app_menu(window, cx);
            },
            |v| v.app_menu.is_open(),
        ),
        (
            "Go to…",
            |v, window, cx| v.toggle_go_to(window, cx),
            |v| v.going.is_some(),
        ),
        (
            "Feedback",
            |v, window, cx| v.show_feedback(window, cx),
            |v| v.feedback.is_some(),
        ),
        (
            "the shortcuts",
            |v, _, cx| v.toggle_keys(cx),
            |v| v.show_keys,
        ),
        (
            "About",
            |v, window, cx| v.show_about(window, cx),
            |v| v.about.is_some(),
        ),
        (
            "the switcher",
            |v, window, cx| v.toggle_switcher(window, cx),
            |v| v.switching.is_some(),
        ),
        (
            "a yard to add",
            |v, window, cx| v.open_add_yard(window, cx),
            |v| v.adding.is_some(),
        ),
    ];
    for (name, open, stands) in over {
        ask(&view, cx);
        view.update_in(cx, open);
        assert!(!asked(&view, cx), "{name}");
        assert!(view.read_with(cx, |v, _| stands(v)), "{name}");
        cx.simulate_keystrokes("escape");
        assert!(!view.read_with(cx, |v, _| stands(v)), "{name}");
        assert!(settings_open(&view, cx), "{name}");
    }

    // What shows in place of them, at its key.
    let left = |view: &Entity<Footplate>, key: &str, cx: &mut VisualTestContext| {
        ask(view, cx);
        cx.simulate_keystrokes(key);
        assert!(!settings_open(view, cx), "{key}");
        view.update_in(cx, |v, window, cx| {
            v.settings.section = Section::Appearance;
            v.toggle_settings(window, cx);
        });
        assert!(!asked(view, cx), "{key}");
    };
    left(&view, "secondary-,", cx);
    left(&view, "secondary-shift-y", cx);
    left(&view, "secondary-shift-p", cx);
    left(&view, "secondary-]", cx);
    ask(&view, cx);
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second home's yard", |cx| {
        view.read_with(cx, |v, _| v.yard == "second home" && v.model.is_some())
    });
    assert!(!asked(&view, cx));
    // Another section of the settings, by its row.
    ask(&view, cx);
    click_on(cx, "settings section appearance");
    assert!(!asked(&view, cx));

    // A yard that goes from the list meanwhile takes no question of a view.
    ask(&view, cx);
    view.update(cx, |v, cx| {
        let mut set = v.settings.clone();
        set.yards.push(settings::Yard {
            edge_yard: "alice/barn".to_string(),
            ..settings::Yard::hosted("barn", "yards.example", "t", "s")
        });
        v.set(set, cx);
        v.yard_removed("barn", cx);
    });
    assert!(asked(&view, cx));
    assert_eq!(view.read_with(cx, |v, _| v.installed.len()), 1);
}

/// What keeps the settings from their file is said at the foot of whichever
/// section shows, until they are kept again.
#[gpui::test]
fn a_change_that_is_not_kept_says_so_in_every_section(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    // A file stands where the settings' folder would.
    std::fs::write(dir.path().join("footplate"), "").unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = settings_on(Section::Appearance, &file, &yard, cx);
    view.update(cx, |v, cx| v.look(Look::Dark, cx));
    for section in [Section::ThisWindow, Section::Appearance, Section::Voice] {
        view.update(cx, |v, cx| v.pick_section(section, cx));
        cx.run_until_parked();
        assert!(drawn(cx, "settings unkept"), "{}", section.name());
    }
}

/// Remove… in a yard's menu asks first, at its ⋯, and says what goes with
/// the yard: the token this device has for it, and what is written there and
/// not sent. Cancel, Esc and a press elsewhere keep it; only the question's
/// own Remove takes it off the list.
#[gpui::test]
fn a_yard_is_taken_off_the_list_by_the_question_s_remove_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    a_far_yard_of_jo(&far);
    let file = three_yards(dir.path(), &second, &far);
    let token = dir.path().join("footplate/yard-far.token");
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    // Words for the far yard's jo, left in its line.
    cx.simulate_keystrokes("secondary-3");
    wait(cx, "the far yard", |cx| texts(&view, cx) == ["From afar."]);
    cx.simulate_input("half a thought");
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "this machine's yard again", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    let goes = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.yard_removing.as_ref().map(|r| r.goes.clone()))
    };
    let listed = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.settings.yard("far").is_some())
    };

    let ask = |cx: &mut VisualTestContext| {
        click_on(cx, "yard menu far");
        click_on(cx, "yard remove far");
        assert!(drawn(cx, "yard removal far") && !drawn(cx, "yard menu far list"));
        assert!(!drawn(cx, "yard removal second home"));
    };
    ask(cx);
    let said = goes(&view, cx).unwrap();
    assert!(said.contains("token goes with it"), "{said}");
    assert!(said.contains("have not sent goes too"), "{said}");
    click_on(cx, "yard removal far cancel");
    assert!(goes(&view, cx).is_none() && listed(&view, cx));
    ask(cx);
    cx.simulate_keystrokes("escape");
    assert!(goes(&view, cx).is_none() && listed(&view, cx));
    assert!(settings_open(&view, cx));
    // Another section, or the settings shut, leaves no question behind.
    ask(cx);
    cx.simulate_keystrokes("secondary-,");
    cx.simulate_keystrokes("secondary-,");
    assert!(goes(&view, cx).is_none() && listed(&view, cx) && token.exists());
    // Nor does what a key opens over the settings: its Esc is its own, and
    // the first press on it is no press outside a question.
    ask(cx);
    cx.simulate_keystrokes("secondary-n");
    assert!(goes(&view, cx).is_none());
    assert!(view.read_with(cx, |v, _| v.adding.is_some()));
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.adding.is_none()));
    assert!(settings_open(&view, cx));
    ask(cx);
    cx.simulate_keystrokes("secondary-y");
    assert!(goes(&view, cx).is_none());
    assert!(view.read_with(cx, |v, _| v.switching.is_some()));
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.switching.is_none()));
    assert!(settings_open(&view, cx) && listed(&view, cx));
    let posthog = crate::fake::Posthog::start();
    view.update(cx, |v, _| v.means.feedback = feedback_to(&posthog));
    ask(cx);
    view.update_in(cx, |v, window, cx| v.show_feedback(window, cx));
    assert!(goes(&view, cx).is_none());
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.feedback.is_none()));
    assert!(settings_open(&view, cx) && listed(&view, cx));
    ask(cx);
    cx.simulate_keystrokes("secondary-/");
    assert!(goes(&view, cx).is_none() && view.read_with(cx, |v, _| v.show_keys));
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.show_keys));
    assert!(settings_open(&view, cx) && listed(&view, cx));
    ask(cx);
    view.update_in(cx, |v, window, cx| v.show_about(window, cx));
    assert!(goes(&view, cx).is_none());
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.about.is_none()));
    assert!(settings_open(&view, cx) && listed(&view, cx));
    // Another yard that goes meanwhile takes no question with it but its own.
    view.update(cx, |v, cx| {
        let mut set = v.settings.clone();
        set.yards.push(settings::Yard {
            edge_yard: "alice/barn".to_string(),
            ..settings::Yard::hosted("barn", far.address(), "t", "s")
        });
        v.set(set, cx);
    });
    ask(cx);
    view.update(cx, |v, cx| v.yard_removed("barn", cx));
    assert!(view.read_with(cx, |v, _| v.settings.yard("barn").is_none()));
    assert!(goes(&view, cx).is_some());
    click_on(cx, "yard removal far cancel");
    assert!(goes(&view, cx).is_none() && listed(&view, cx));

    // It fits the narrowest window, whole.
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    ask(cx);
    let (bubble, act) = (
        bounds_of(cx, "yard removal far"),
        bounds_of(cx, "yard removal far remove"),
    );
    assert!(bubble.left() >= px(0.) && bubble.right() <= px(WINDOW_MIN));
    assert!(bubble.top() >= px(0.) && bubble.bottom() <= px(WINDOW_MIN_H));
    assert!(bubble.contains(&act.center()), "{act:?} in {bubble:?}");
    click_on(cx, "yard removal far remove");
    assert!(goes(&view, cx).is_none() && !listed(&view, cx) && !token.exists());

    // With nothing written for it and no token of its own, it says neither.
    click_on(cx, "yard menu this machine");
    click_on(cx, "yard remove this machine");
    let said = goes(&view, cx).unwrap();
    let token = cfg!(windows);
    assert_eq!(said.contains("token goes with it"), token, "{said}");
    assert!(said.ends_with("The yard itself stays as it is."), "{said}");
}

/// A key that is saved after a session was refused for the want of one takes
/// that refusal with it: the section does not say that nothing is kept over a
/// field that says the key is.
#[gpui::test]
fn a_voice_key_that_is_saved_answers_the_refusal_for_want_of_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    Settings {
        voice: true,
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    let none = yard::voice_key_as(None, Some(&file)).unwrap_err();
    view.update(cx, |v, _| v.voice_refusal = Some(none.clone()));
    let refusal = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.voice_refusal.clone())
    };
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section voice");
    assert!(drawn(cx, "voice refused"));
    // What is no key leaves it as it stands.
    click_on(cx, "voice key");
    cx.simulate_keystrokes("enter");
    assert_eq!(refusal(&view, cx), Some(none));
    cx.simulate_input("sk-voice-test-key");
    click_on(cx, "voice save");
    assert_eq!(refusal(&view, cx), None);
    assert_eq!(view.read_with(cx, |v, _| v.voice_key_stands), Some(true));
}

/// A press beside the Feedback form leaves what is typed in it, in the
/// message or in the address alone: Cancel and Esc are what drop it. With
/// nothing typed the same press shuts it, and so it does the thanks. It
/// never reaches what stands under the form.
#[gpui::test]
fn a_press_beside_the_feedback_form_keeps_what_is_typed(cx: &mut TestAppContext) {
    let posthog = Posthog::start();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    view.update(cx, |v, _| v.means.feedback = feedback_to(&posthog));
    let typed = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        form_of(view, cx).map(|(message, email, _)| (message, email))
    };

    ask_feedback(cx);
    cx.simulate_input("The names");
    click_on(cx, "settings");
    let words = Some(("The names".to_string(), String::new()));
    assert_eq!(typed(&view, cx), words);
    assert!(drawn(cx, "feedback card") && !settings_open(&view, cx));
    // The message has the keys still.
    cx.simulate_input(" wrap");
    assert_eq!(form_focus(&view, cx), "message");
    cx.simulate_keystrokes("escape");
    assert_eq!(typed(&view, cx), None);

    ask_feedback(cx);
    cx.simulate_keystrokes("tab");
    cx.simulate_input("ada@example.com");
    click_on(cx, "settings");
    let words = Some((String::new(), "ada@example.com".to_string()));
    assert_eq!(typed(&view, cx), words);
    click_on(cx, "feedback cancel");
    assert_eq!(typed(&view, cx), None);

    ask_feedback(cx);
    click_on(cx, "settings");
    assert_eq!(typed(&view, cx), None);
    assert!(!settings_open(&view, cx));

    ask_feedback(cx);
    cx.simulate_input("The names wrap.");
    posthog.answer(200);
    click_on(cx, "feedback send");
    wait(cx, "the thanks", |cx| drawn(cx, "feedback thanks"));
    click_on(cx, "settings");
    assert_eq!(typed(&view, cx), None);
    assert!(!settings_open(&view, cx));
}
