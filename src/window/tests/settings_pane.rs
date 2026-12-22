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
