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
        v.yard_refused("The code is spent.".to_string(), cx);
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
