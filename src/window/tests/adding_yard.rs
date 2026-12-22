//! Window tests of the one Add Yard dialog.

use gpui::Action as _;

use super::*;

/// A window on this machine's yard, whose one row is open.
fn at_a_yard<'a>(
    dir: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Yard, Entity<Footplate>, &'a mut VisualTestContext) {
    let near = Yard::start();
    a_yard_of_jo(&near);
    let file = dir.join("settings.json");
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    (near, view, cx)
}

fn asked(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<Adding> {
    view.read_with(cx, |v, _| v.adding.clone())
}

fn value(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
    field: impl Fn(&Footplate) -> Entity<InputState>,
) -> String {
    view.read_with(cx, |v, cx| field(v).read(cx).value().to_string())
}

/// The key asks for a yard over whatever shows, with the keys in the first
/// field; Esc and Cancel leave it, and the keys are the line's again with
/// what was typed in it.
#[gpui::test]
fn a_yard_is_added_by_its_key_over_whatever_shows(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    cx.simulate_input("half");
    assert!(!drawn(cx, "yard form"));
    cx.simulate_keystrokes("secondary-n");
    assert!(drawn(cx, "yard form") && drawn(cx, "yard address"));
    assert_eq!(asked(&view, cx), Some(Adding::Far));
    // This machine's yard is listed, so the way opened at is the next.
    cx.simulate_input("far");
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "far");
    assert_eq!(typed(&view, cx), "half");
    // The key again leaves what stands as it is.
    cx.simulate_keystrokes("secondary-n");
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "far");

    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "yard form"));
    cx.simulate_input("way");
    assert_eq!(typed(&view, cx), "halfway");

    // From Go To…, which it takes the place of and which stays shut under it.
    cx.simulate_keystrokes("secondary-k");
    assert!(view.read_with(cx, |v, _| v.going.is_some()));
    cx.simulate_keystrokes("secondary-n");
    assert!(drawn(cx, "yard form") && view.read_with(cx, |v, _| v.going.is_none()));
    cx.simulate_keystrokes("secondary-k");
    assert!(view.read_with(cx, |v, _| v.going.is_none()));
    cx.simulate_keystrokes("escape");
    cx.simulate_input("!");
    assert_eq!(typed(&view, cx), "halfway!");

    // Over the settings and the Yard view too: Esc leaves the form alone.
    for sheet in ["secondary-,", "secondary-shift-y"] {
        cx.simulate_keystrokes(sheet);
        cx.simulate_keystrokes("secondary-n");
        assert!(drawn(cx, "yard form"), "{sheet}");
        assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "");
        click_on(cx, "yard cancel");
        assert!(!drawn(cx, "yard form"), "{sheet}");
        assert!(view.read_with(cx, |v, _| v.sheet_open()), "{sheet}");
        cx.simulate_keystrokes("escape");
        assert!(!view.read_with(cx, |v, _| v.sheet_open()), "{sheet}");
    }
}

/// The switcher's foot row asks the same way, and its list is shut.
#[gpui::test]
fn the_switcher_s_foot_asks_for_a_yard_over_the_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    click_on(cx, "yard chip");
    click_on(cx, "switch add");
    assert_eq!(switching(&view, cx), None);
    assert!(!settings_open(&view, cx));
    assert!(drawn(cx, "yard form"));
    cx.simulate_input("far");
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "far");
}

/// Another way keeps the name and the address that are typed, and drops
/// what is secret and what was said of the last try. Left and asked for
/// again, nothing of it stands.
#[gpui::test]
fn another_way_keeps_the_name_and_drops_the_secrets(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    cx.simulate_keystrokes("secondary-n");
    type_in(&view, cx, "far", "https://far.example", "K7QM-2XPD");
    view.update(cx, |v, _| v.yard_said = Some("refused".to_string()));
    click_on(cx, "add hosted");
    assert_eq!(asked(&view, cx), Some(Adding::Hosted));
    assert!(drawn(cx, "yard email") && drawn(cx, "yard password"));
    assert!(!drawn(cx, "yard code") && !drawn(cx, "yard said"));
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "far");
    assert_eq!(
        value(&view, cx, |v| v.address.clone()),
        "https://far.example"
    );
    assert_eq!(value(&view, cx, |v| v.code.clone()), "");
    view.update_in(cx, |v, window, cx| {
        v.password
            .update(cx, |input, cx| input.set_value("secret", window, cx))
    });
    click_on(cx, "add far");
    assert_eq!(value(&view, cx, |v| v.password.clone()), "");
    type_in(&view, cx, "far", "https://far.example", "K7QM-2XPD");
    cx.simulate_keystrokes("escape");
    assert_eq!(value(&view, cx, |v| v.code.clone()), "");
    cx.simulate_keystrokes("secondary-n");
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "");
    assert_eq!(value(&view, cx, |v| v.address.clone()), "");
}

/// While a pairing is away nothing is sent again, and the button that
/// leaves says that it recalls nothing. What came of it is said over the
/// window where the fields were left.
#[gpui::test]
fn a_pairing_that_is_away_is_left_and_not_recalled(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    cx.simulate_keystrokes("secondary-n");
    view.update(cx, |v, cx| {
        v.pairing = true;
        cx.notify();
    });
    click_on(cx, "add hosted");
    assert_eq!(asked(&view, cx), Some(Adding::Far));
    click_on(cx, "yard cancel");
    assert_eq!(asked(&view, cx), None);
    assert!(view.read_with(cx, |v, _| v.pairing));
    view.update(cx, |v, cx| {
        v.pairing = false;
        v.yard_came_to(model::Notice::fault("The code is spent.".to_string()), cx);
    });
    assert_eq!(notice(&view, cx), "The code is spent.");
}

/// The one yard the environment names has no list to add to: the key opens
/// the settings' yards, which say so.
#[gpui::test]
fn the_environment_s_yard_has_no_other_beside_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let far = Yard::start_tcp();
    a_far_yard_of_jo(&far);
    let token = dir.path().join("mac.token");
    yard::keep_token(&token, crate::fake::TOKEN).unwrap();
    let env = Env {
        yard: Some(far.address().to_string()),
        token_file: Some(token),
        ..Env::default()
    };
    let (view, cx) = opened_at(env, &dir.path().join("settings.json"), cx);
    wait(cx, "the environment's yard", |cx| {
        texts(&view, cx) == ["From afar."]
    });
    cx.simulate_keystrokes("secondary-n");
    assert!(settings_open(&view, cx) && !drawn(cx, "yard form"));
    assert_eq!(asked(&view, cx), None);
    assert!(drawn(cx, "yard again"));
}

/// At the window's floor and the largest text the dialog stands inside the
/// window: its fields scroll, and its title and buttons stay.
#[gpui::test]
fn the_dialog_keeps_its_buttons_in_the_smallest_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    view.update(cx, |v, cx| {
        let set = Settings {
            text: settings::TEXT_MAX,
            ..v.settings.clone()
        };
        v.set(set, cx)
    });
    cx.simulate_keystrokes("secondary-n");
    for way in ["far", "hosted"] {
        click_on(cx, &format!("add {way}"));
        for at in ["yard cancel", "yard pair", "yard sign in"] {
            if at.starts_with("yard pair") && way != "far"
                || at.starts_with("yard sign") && way != "hosted"
            {
                continue;
            }
            let at_bounds = bounds_of(cx, at);
            assert!(
                at_bounds.bottom() <= px(WINDOW_MIN_H) && at_bounds.right() <= px(WINDOW_MIN),
                "{at} {at_bounds:?}"
            );
        }
        assert!(bounds_of(cx, "add far").top() >= px(0.));
    }
}

/// In a drawn page the key is the page's: a new window there, or nothing.
#[test]
fn the_key_is_the_page_s_in_a_drawn_page() {
    let of = |context: Option<&str>| {
        keys::extra(true)
            .into_iter()
            .chain(keys::extra(false))
            .filter(|(keys, _, at)| *keys == "secondary-n" && *at == context)
            .map(|(_, action, _)| action.name())
            .collect::<Vec<_>>()
    };
    assert_eq!(of(None), [NewYard.name(); 2]);
    assert_eq!(of(Some(keys::PAGE_WEB_CONTEXT)), [gpui::NoAction.name(); 2]);
}

/// Over a card, the dialog has every key: none picks, approves or declines
/// what stands under it, and the switcher's list does not open under it.
#[gpui::test]
fn no_key_reaches_the_card_under_the_dialog(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let near = Yard::start();
    a_yard_of_jo(&near);
    near.answer("UserAsks", &asks_three());
    near.answer("Bead", &bead_three());
    let file = dir.path().join("settings.json");
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "the decision", |cx| {
        to_decisions(&view, cx);
        view.read_with(cx, |v, _| v.card().is_some())
    });
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    let chosen = chosen_of(&view, cx, "bead-a", 3);
    cx.simulate_keystrokes("secondary-n");
    cx.simulate_input("2dx?");
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "2dx?");
    assert!(view.read_with(cx, |v, _| v.card().is_none() && v.waiting_card().is_none()));
    cx.simulate_keystrokes("secondary-enter secondary-y");
    assert_eq!(switching(&view, cx), None);
    assert!(drawn(cx, "yard form"));
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), chosen);
    assert!(near.asked("AnswerAsk").is_empty() && near.asked("DeclineAsk").is_empty());
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.card().is_some()));
    cx.simulate_keystrokes("2");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
}

/// Asked for from a yard's ⋯ menu, which had the keys, the dialog gives them
/// back to the settings: the next Esc leaves those.
#[gpui::test]
fn pairing_from_a_yard_s_menu_gives_the_keys_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let near = Yard::start();
    a_yard_of_jo(&near);
    let far = Yard::start_tcp();
    a_far_yard_of_jo(&far);
    let file = dir.path().join("settings.json");
    Settings::default()
        .with_yard(
            None,
            settings::Yard::far("far", far.address(), "yard-far.token"),
            Some(&file),
        )
        .unwrap()
        .write(&file)
        .unwrap();
    yard::keep_token(&dir.path().join("yard-far.token"), crate::fake::TOKEN).unwrap();
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    click_on(cx, "yard menu far");
    click_on(cx, "yard again far");
    assert_eq!(asked(&view, cx), Some(Adding::Again("far".into())));
    cx.simulate_input("K7");
    assert_eq!(value(&view, cx, |v| v.code.clone()), "K7");
    // Tab stays among what the dialog holds.
    cx.simulate_keystrokes("tab shift-tab");
    cx.simulate_input("QM");
    assert_eq!(value(&view, cx, |v| v.code.clone()), "K7QM");
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "yard form") && settings_open(&view, cx));
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
    cx.simulate_input("hi");
    assert_eq!(typed(&view, cx), "hi");
}

/// About stands over the dialog and shuts to it, with what is typed.
#[gpui::test]
fn about_shuts_to_the_dialog_it_stood_over(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    cx.simulate_keystrokes("secondary-n");
    cx.simulate_input("fa");
    cx.dispatch_action(OpenAbout);
    assert!(view.read_with(cx, |v, _| v.about.is_some()));
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.about.is_none()));
    assert!(drawn(cx, "yard form"));
    cx.simulate_input("r");
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "far");
}

/// So with the Feedback form: one Esc shuts About, and the form has the keys
/// again in the field they were in, with what is typed.
#[gpui::test]
fn about_shuts_to_the_feedback_it_stood_over(cx: &mut TestAppContext) {
    let posthog = Posthog::start();
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    view.update(cx, |v, _| v.means.feedback = feedback_to(&posthog));
    let said = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let form = v.feedback.as_ref().expect("the form is open");
            form.message.read(cx).value().to_string()
        })
    };
    cx.dispatch_action(SendFeedback);
    cx.simulate_input("wa");
    cx.dispatch_action(OpenAbout);
    cx.run_until_parked();
    assert!(drawn(cx, "about card"));
    // What is typed under it is nobody's.
    cx.simulate_input("x");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!drawn(cx, "about card") && drawn(cx, "feedback card"));
    cx.simulate_input("rm");
    assert_eq!(said(cx), "warm");
    // From the address as from the message.
    cx.simulate_keystrokes("tab");
    assert_eq!(form_focus(&view, cx), "email");
    cx.dispatch_action(OpenAbout);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(form_focus(&view, cx), "email");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.feedback.is_none()));
    // Asked for under About, it has them as About is shut.
    cx.dispatch_action(OpenAbout);
    cx.run_until_parked();
    cx.dispatch_action(SendFeedback);
    cx.run_until_parked();
    assert!(drawn(cx, "about card"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(drawn(cx, "feedback card"));
    assert_eq!(form_focus(&view, cx), "message");
}

/// A yard that is away has no toast, so what a pairing came to after its
/// fields were left is said on its screen.
#[gpui::test]
fn the_away_screen_says_what_a_pairing_came_to(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    add_way(cx, "far");
    view.update(cx, |v, cx| {
        v.pairing = true;
        v.yard_asking = v.adding.clone();
        cx.notify();
    });
    click_on(cx, "yard cancel");
    assert!(!drawn(cx, "yard said"));
    // Its buttons wait for the pairing: each brings the fields back.
    let doors = ["way add", "way here"];
    for door in &doors[..if cfg!(unix) { 2 } else { 1 }] {
        click_on(cx, door);
        assert_eq!(asked(&view, cx), Some(Adding::Far), "{door}");
        assert!(drawn(cx, "yard form"), "{door}");
        click_on(cx, "yard cancel");
        assert!(!drawn(cx, "yard form"), "{door}");
    }
    view.update(cx, |v, cx| {
        v.pairing = false;
        v.yard_came_to(model::Notice::fault("The code is spent.".to_string()), cx);
    });
    let (said, acts) = (bounds_of(cx, "yard said"), bounds_of(cx, "way add"));
    assert!(said.bottom() <= acts.top(), "{said:?} {acts:?}");
    assert!(view.read_with(cx, |v, _| v.late.is_none()));
}

/// A pairing that is on its way holds one more, another yard's name, its
/// going and another yard. Its dialog was closed: each press that waits for
/// it brings that back, with what was typed.
#[gpui::test]
fn what_waits_for_a_pairing_brings_its_dialog_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    view.update(cx, |v, cx| {
        let shed = settings::Yard::near("shed", "/nowhere/yard.sock");
        let listed = v.settings.clone().with_yard(None, shed, None).unwrap();
        v.set(listed, cx);
    });
    cx.simulate_keystrokes("secondary-n");
    click_on(cx, "add far");
    type_in(&view, cx, "far", "https://far.example", "K7QM-2XPD");
    view.update(cx, |v, cx| {
        v.pairing = true;
        v.yard_asking = v.adding.clone();
        cx.notify();
    });
    click_on(cx, "yard cancel");
    assert!(!drawn(cx, "yard form"));

    let back = |door: &str, cx: &mut VisualTestContext| {
        assert_eq!(asked(&view, cx), Some(Adding::Far), "{door}");
        assert!(drawn(cx, "yard form") && drawn(cx, "yard pair"), "{door}");
        assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "far", "{door}");
        let address = value(&view, cx, |v| v.address.clone());
        assert_eq!(address, "https://far.example", "{door}");
        // Esc shuts it as Cancel does, over whatever asked.
        cx.simulate_keystrokes("escape");
        assert!(!drawn(cx, "yard form"), "{door}");
        assert!(view.read_with(cx, |v, _| v.pairing), "{door}");
    };
    cx.simulate_keystrokes("secondary-n");
    back("the key", cx);
    click_on(cx, "yard chip");
    click_on(cx, "switch add");
    back("the switcher's foot", cx);
    cx.simulate_keystrokes("secondary-2");
    back("another yard", cx);
    // The one that is open waits for nothing.
    cx.simulate_keystrokes("secondary-1");
    assert!(!drawn(cx, "yard form"));
    assert_eq!(open_yard(&view, cx), settings::HERE);
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    click_on(cx, "yard add");
    back("the settings", cx);
    for act in ["rename", "remove"] {
        click_on(cx, "yard menu this machine");
        click_on(cx, &format!("yard {act} this machine"));
        back(act, cx);
        assert!(!drawn(cx, "yard rename for"));
        assert!(!drawn(cx, "yard removal this machine"));
    }
    assert!(settings_open(&view, cx));
}

/// What a pairing comes to is said in the dialog that was brought back, and
/// then one more can be asked for, with nothing of it typed.
#[gpui::test]
fn a_pairing_s_answer_is_said_in_the_dialog_brought_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_near, view, cx) = at_a_yard(dir.path(), cx);
    cx.simulate_keystrokes("secondary-n");
    click_on(cx, "add far");
    // It lets each connection go with no answer.
    type_in(&view, cx, "far", &view_down(), "K7QM-2XPD");
    // In one go: a test's executor runs what was sent to its end before
    // anything else is pressed.
    view.update_in(cx, |v, window, cx| {
        v.pair(cx);
        assert!(v.pairing, "{:?}", v.yard_said);
        v.leave_adding(window, cx);
        v.open_add_yard(window, cx);
        assert_eq!(v.adding, Some(Adding::Far));
    });
    wait(cx, "what the pairing came to", |cx| {
        view.read_with(cx, |v, _| !v.pairing)
    });
    assert!(drawn(cx, "yard form") && drawn(cx, "yard said"));
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("secondary-n");
    assert!(drawn(cx, "yard form") && !drawn(cx, "yard said"));
    assert_eq!(value(&view, cx, |v| v.yard_name.clone()), "");
}

/// A sign-in's dialog comes back the same way, and goes on in its place to
/// the pairing that is next.
#[cfg(unix)]
#[gpui::test]
fn a_sign_in_s_dialog_comes_back_and_goes_on_to_pairing(cx: &mut TestAppContext) {
    use crate::fake::{KRATOS_EMAIL, KRATOS_PASSWORD, Router};

    let dir = tempfile::tempdir().unwrap();
    let far = Yard::start_tcp();
    a_far_yard_of_jo(&far);
    let edge = Router::start(&far, "kratos-dev-other");
    let (view, cx) = no_yard(dir.path(), cx);
    add_way(cx, "hosted");
    type_sign_in(
        &view,
        cx,
        "south",
        edge.address(),
        "airy",
        KRATOS_EMAIL,
        KRATOS_PASSWORD,
    );
    view.update_in(cx, |v, window, cx| {
        v.sign_in(window, cx);
        assert!(v.signing_in, "{:?}", v.yard_said);
        v.leave_adding(window, cx);
        v.pair_again(None, window, cx);
        assert_eq!(v.adding, Some(Adding::Hosted));
    });
    wait(cx, "the sign-in", |cx| {
        view.read_with(cx, |v, _| !v.signing_in)
    });
    assert_eq!(asked(&view, cx), Some(Adding::Again("south".to_string())));
    assert!(drawn(cx, "yard code") && drawn(cx, "yard said"));
}
