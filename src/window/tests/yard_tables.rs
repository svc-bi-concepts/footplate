//! Window tests of the Yard view's column, Agent Groups and Routing.

use super::colours::fills;
#[cfg(unix)]
use super::menus_at::fills_the_bands;
use super::menus_at::{a_yard_of_bands, on_the_page};
use super::*;
use crate::model::{NoticeAct, Undo};

/// A place on the row of the group `name` where no control of it stands.
fn on_row(cx: &mut VisualTestContext, name: &str) -> Point<Pixels> {
    let row = bounds_of(cx, &format!("agents group {name}"));
    gpui::point(row.left() + px(120.), row.center().y)
}

/// Presses at `at` as the `count`th press of a run of them.
pub(super) fn press_at(cx: &mut VisualTestContext, at: Point<Pixels>, count: usize) {
    let modifiers = gpui::Modifiers::default();
    cx.simulate_mouse_move(at, None, modifiers);
    cx.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: count,
    });
    cx.run_until_parked();
}

/// `key` held and let go, as a control that has the keys is pressed by it:
/// its press is the letting go, which `simulate_keystrokes` leaves out.
pub(super) fn press_key(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

fn band_of(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| v.agents_band.clone())
}

fn editing(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| {
        v.agents_editing.as_ref().map(|draft| draft.group.clone())
    })
}

/// The column's entries stand under the heads of their groups, in the order
/// Tab steps them; and of Routing and the stage chosen under it the stage
/// alone is filled.
#[gpui::test]
fn the_column_groups_its_entries_and_fills_one_row(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let entries = view.read_with(cx, |v, _| v.yard_entries());
    let mut last = px(0.);
    for (group, entries) in crate::window::yard::grouped(&entries) {
        let head = bounds_of(cx, &format!("section {}", group.key()));
        assert!(last <= head.top(), "{group:?}: {head:?} under {last:?}");
        last = head.bottom();
        for entry in entries {
            let row = bounds_of(cx, &entry.row());
            assert!(last <= row.top(), "{entry:?}: {row:?} under {last:?}");
            // One line's height where the row has one line and none to come.
            let two = drawn(cx, &format!("{} count", entry.row())) || entry.keeps_line(true);
            let tall = if two { px(48.) } else { px(32.) };
            assert_eq!(row.size.height, tall, "{entry:?}");
            last = row.bottom();
        }
    }
    let open = [palette(cx).open.into()];
    assert_eq!(fills(cx, "agents entry groups"), open);
    click_on(cx, "agents entry routing");
    wait(cx, "the stages", |cx| drawn(cx, "agents stage new"));
    hover_on(cx, "agents head");
    assert_eq!(fills(cx, "agents entry routing"), []);
    assert_eq!(fills(cx, "agents stage new"), open);
}

/// A press on a group's row has the keys act on it, a second at once opens
/// its editor, and a press on one of its controls is that control's alone.
#[gpui::test]
fn a_press_chooses_a_group_and_two_open_its_editor(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let (row, walked) = (
        "agents group sonnet-reviewers",
        "agents group sonnet-reviewers walked",
    );
    click_on(cx, "agents group sonnet-reviewers menu");
    assert_eq!(band_of(&view, cx), None);
    assert!(!drawn(cx, walked) && drawn(cx, "agents group sonnet-reviewers menu list"));
    assert_eq!(fills(cx, row), [palette(cx).open.into()]);
    cx.simulate_keystrokes("escape");

    let at = on_row(cx, "sonnet-reviewers");
    press_at(cx, at, 1);
    assert_eq!(band_of(&view, cx).as_deref(), Some("sonnet-reviewers"));
    assert_eq!(editing(&view, cx), None);
    let (bar, face) = (bounds_of(cx, walked), bounds_of(cx, row));
    assert_eq!(bar.size, gpui::size(px(2.), face.size.height));
    assert_eq!(bar.left(), face.left());
    // Return edits the row that was pressed.
    cx.simulate_keystrokes("enter");
    assert_eq!(editing(&view, cx).as_deref(), Some("sonnet-reviewers"));
    cx.simulate_keystrokes("escape");

    let at = on_row(cx, "workers");
    press_at(cx, at, 1);
    press_at(cx, at, 2);
    assert_eq!(editing(&view, cx).as_deref(), Some("workers"));
    assert!(drawn(cx, "agents group workers edit"));
    // A third quick press leaves what the second opened.
    press_at(cx, at, 3);
    assert_eq!(editing(&view, cx).as_deref(), Some("workers"));
    assert!(yard.asked("PutGroupSettings").is_empty());
}

/// Tab goes round an Edit panel's own controls and never to one of the page
/// under it, and Return and space press the one it is on; with none of them
/// reached yet Return saves, as before.
#[gpui::test]
fn tab_goes_round_the_editor_s_own_controls(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    cx.simulate_keystrokes("tab enter");
    assert_eq!(editing(&view, cx).as_deref(), Some("builders"));
    cx.run_until_parked();
    let at = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let form = |at: &gpui::KeyContext| at.contains(keys::FORM_CONTEXT);
            assert!(window.context_stack().iter().any(form), "out of the form");
            window.focused(cx)
        })
    };
    cx.simulate_keystrokes("tab");
    let first = at(cx);
    let mut round = 0;
    loop {
        cx.simulate_keystrokes("tab");
        round += 1;
        if at(cx) == first {
            break;
        }
        assert!(round < 20, "Tab does not come round");
    }
    assert!(round >= 6, "{round} controls");
    // The one before the first is the last.
    cx.simulate_keystrokes("shift-tab");
    assert_ne!(at(cx), first);
    cx.simulate_keystrokes("tab");
    assert_eq!(at(cx), first);
    assert_eq!(band_of(&view, cx).as_deref(), Some("builders"));
    assert_eq!(editing(&view, cx).as_deref(), Some("builders"));

    // Space on the stepper's buttons is a press of them, and pulls nothing.
    let limit = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.agents_editing.as_ref().unwrap().now.limit)
    };
    let was = limit(cx);
    for _ in 0..round {
        press_key(cx, "space");
        if limit(cx) != was {
            break;
        }
        // A list it opened shuts first.
        if view.read_with(cx, |v, cx| v.group_list_open(cx).is_some()) {
            cx.simulate_keystrokes("escape");
        }
        assert!(editing(&view, cx).is_some());
        cx.simulate_keystrokes("tab");
    }
    assert_eq!((limit(cx) - was).abs(), 1);
    assert!(yard.asked("PutGroupSettings").is_empty());
}

/// "Edit Prompt…" in the Edit panel leads to the prompt's editor, as the
/// menu's does (`tests/editors.rs` has the way there and back). A group with
/// no prompt has no such button.
#[gpui::test]
fn the_editor_leads_to_the_prompt_s(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    yard.answer("Flows", &stage_file_flows());
    yard.answer_for(
        "Line",
        "depot",
        "yardr",
        &prompt_line("Build the thing.\n", "Mind the yard.\n"),
    );
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    click_on(cx, "agents group gpt-reviewers menu");
    click_on(cx, "agents group gpt-reviewers menu edit");
    assert!(drawn(cx, "agents edit prompt"));
    assert!(!drawn(cx, "agents edit prompt text"));
    cx.simulate_keystrokes("escape");

    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    let (panel, button) = (
        bounds_of(cx, "agents group builders edit"),
        bounds_of(cx, "agents edit prompt text"),
    );
    assert!(button.right() <= panel.right() && button.size.height <= px(24.));
    click_on(cx, "agents edit prompt text");
    assert_eq!(editing(&view, cx), None);
    wait(cx, "the prompt's editor", |cx| {
        drawn(cx, "agents prompt editor")
    });
    assert!(drawn(cx, "agents prompt column"));
    assert!(yard.asked("PutGroupSettings").is_empty());
}

/// A save says so in a toast that offers to take it back. The button, or the
/// key, does, once, and neither leaves an offer that does nothing.
#[gpui::test]
fn a_saved_group_is_taken_back_from_its_toast(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let act = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.act.clone())
    };
    let save = |cx: &mut VisualTestContext| {
        groups_quiet(&view, cx);
        click_on(cx, "agents group builders menu");
        click_on(cx, "agents group builders menu edit");
        click_on(cx, "agents edit limit more");
        click_on(cx, "agents edit save");
        wait(cx, "the toast", |cx| drawn(cx, "toast undo group"));
    };
    save(cx);
    assert_eq!(act(cx), Some(NoticeAct::Undo(Undo::Group)));
    assert_eq!(editing(&view, cx), None);
    click_on(cx, "toast undo group");
    wait(cx, "the group put back", |_| {
        yard.asked("PutGroupSettings").len() == 2
    });
    assert_eq!(yard.asked("PutGroupSettings")[1]["limit"], json!(3));
    wait(cx, "said", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().notice.text == "builders is as it was"
        })
    });
    assert_eq!(act(cx), None);

    save(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "put back by the key", |_| {
        yard.asked("PutGroupSettings").len() == 4
    });
    assert!(!drawn(cx, "toast undo group"));
    cx.simulate_keystrokes("secondary-z");
    cx.run_until_parked();
    assert_eq!(yard.asked("PutGroupSettings").len(), 4, "taken back once");

    // Pressed from another view, a refusal is said where the person is, in
    // the yard's words.
    save(cx);
    click_on(cx, "rail chat");
    yard.answer_once_status(
        "PutGroupSettings",
        200,
        &json!({"error": {"code": "error", "message": "not now"}}).to_string(),
    );
    click_on(cx, "toast undo group");
    wait(cx, "the refusal", |cx| {
        view.read_with(cx, |v, _| {
            let notice = &v.model.as_ref().unwrap().notice;
            notice.fault && notice.text == "builders was not put back: not now"
        })
    });
}

/// A group the yard would not change says under its name where it stands,
/// with the yard's words in the popover at its switch, until the next act.
#[gpui::test]
fn a_refused_switch_says_where_the_group_stands(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let short = |cx: &mut VisualTestContext, name: &'static str, on: bool| {
        view.read_with(cx, |v, _| v.refused_short(name, on))
    };
    assert!(!drawn(cx, "agents group builders under"));
    let height = bounds_of(cx, "agents group builders").size.height;
    yard.answer_once_status(
        "PutGroupSettings",
        200,
        &json!({"error": {"code": "error", "message": "no"}}).to_string(),
    );
    click_on(cx, "agents group builders switch");
    wait(cx, "the refusal", |cx| {
        drawn(cx, "agents group builders why words")
    });
    assert!(drawn(cx, "agents group builders under"));
    assert!(drawn(cx, "agents group builders switch on"));
    assert_eq!(short(cx, "builders", true), "Still running");
    assert_eq!(short(cx, "workers", false), "Still paused");
    // The row is as high as it was: nothing under it moves.
    assert_eq!(bounds_of(cx, "agents group builders").size.height, height);
    view.update(cx, |v, _| {
        let failed = v.agents_failed.as_mut().unwrap();
        failed.2 = true;
    });
    assert_eq!(short(cx, "builders", true), "May not have changed");
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "agents group builders under"));
    view.update(cx, |v, _| {
        v.agents_undo_failed = Some(("builders".into(), "no".into()));
    });
    assert_eq!(short(cx, "builders", true), "Not put back");
}

/// Where the pane has no room for one line a group's row has two or three, the
/// name with its controls and what it runs under it, whole inside the row down to
/// the window's floor.
#[gpui::test]
fn a_group_s_row_has_more_lines_in_a_narrow_pane(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    // A file with a longer name than its cell ends inside the row.
    let mut groups: Value = serde_json::from_str(&groups_answer()).unwrap();
    for group in groups["result"].as_array_mut().unwrap() {
        group["config"]["prompt"] = json!("roles/reviewer-of-every-security-change.md");
    }
    yard.answer("Groups", &groups.to_string());
    let (_, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let part = |name: &str| format!("agents group builders {name}");
    assert_eq!(
        bounds_of(cx, &part("harness")).center().y,
        bounds_of(cx, &part("name")).center().y
    );
    for wide in [960., 624.] {
        cx.simulate_resize(gpui::size(px(wide), px(640.)));
        cx.run_until_parked();
        let row = bounds_of(cx, "agents group builders");
        let (name, menu, switch) = (
            bounds_of(cx, &part("name")),
            bounds_of(cx, &part("menu")),
            bounds_of(cx, &part("switch")),
        );
        assert!(name.right() <= menu.left() && menu.right() <= switch.left());
        assert!(switch.right() <= row.right() && row.right() <= px(wide));
        let text = bounds_of(cx, &part("name text")).left();
        assert_eq!(bounds_of(cx, &part("harness")).left(), text);
        for cell in ["harness", "model", "prompt"] {
            let at = bounds_of(cx, &part(cell));
            assert!(at.top() >= name.bottom(), "{cell} at {wide}: {at:?}");
            assert!(at.right() <= row.right() && at.bottom() <= row.bottom());
        }
        // The next group's row is as high, whatever its words' lengths: at
        // the floor the model has a line of its own.
        let (harness, model) = (
            bounds_of(cx, &part("harness")),
            bounds_of(cx, &part("model")),
        );
        assert_eq!(model.top() >= harness.bottom(), wide < 700., "at {wide}");
        assert_eq!(
            bounds_of(cx, "agents group sonnet-reviewers").size.height,
            row.size.height
        );
    }
}

/// The group the keys walk to comes in view, at both ends of a page that
/// scrolls, and the page stays where it is while the next is in view.
#[gpui::test]
fn a_walk_brings_the_group_in_view(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let groups: Vec<Value> = (0..30)
        .map(|n| json!({"name": format!("g{n}"), "runner": "herdr", "limit": 1, "config": {}}))
        .collect();
    yard.answer("Groups", &json!({ "result": groups }).to_string());
    let (view, cx) = on_the_page(&yard, "groups", "agents group g0", cx);
    let within = |cx: &mut VisualTestContext, name: &str| {
        cx.run_until_parked();
        let (pane, row) = (
            bounds_of(cx, "agents pane"),
            bounds_of(cx, &format!("agents group {name}")),
        );
        pane.top() <= row.top() && row.bottom() <= pane.bottom()
    };
    let offset =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_groups_scroll.offset().y);
    assert!(!within(cx, "g29"));
    cx.simulate_keystrokes("tab");
    assert_eq!(
        (band_of(&view, cx).as_deref(), offset(cx)),
        (Some("g0"), px(0.))
    );
    for n in 1..30 {
        cx.simulate_keystrokes("tab");
        let name = format!("g{n}");
        assert_eq!(band_of(&view, cx), Some(name.clone()));
        assert!(within(cx, &name), "{name} is out of view");
    }
    assert!(offset(cx) < px(0.));
    for n in (0..29).rev() {
        cx.simulate_keystrokes("shift-tab");
        let name = format!("g{n}");
        assert!(within(cx, &name), "{name} is out of view");
    }
    // The first comes with the columns' heads over it.
    assert_eq!(offset(cx), px(0.));
}

/// The column moves for the entry the keys or another place show, so that one
/// row is seen lit in the smallest window too, and as the view opens again
/// on it. A press on a row leaves the column where it stands.
#[gpui::test]
fn the_column_follows_the_entry_it_shows(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    cx.run_until_parked();
    let shown = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.yard_entry())
    };
    let within = |cx: &mut VisualTestContext, id: &str| {
        cx.run_until_parked();
        let (column, row) = (bounds_of(cx, "agents rows"), bounds_of(cx, id));
        column.top() <= row.top() && row.bottom() <= column.bottom()
    };
    let offset = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.agents_rows.offset().y)
    };
    let entries = view.read_with(cx, |v, _| v.yard_entries());
    let last = *entries.last().unwrap();
    assert!(!within(cx, &last.row()), "the column shows whole");
    // By a row of the palette, a mail's button or a menu.
    view.update_in(cx, |v, window, cx| v.open_entry(last, window, cx));
    assert!(within(cx, &last.row()));
    assert!(offset(cx) < px(0.));
    // As the view opens again on the entry it was left on.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!drawn(cx, "agents rows"));
    view.update(cx, |v, _| v.agents_rows.set_offset(gpui::Point::default()));
    click_on(cx, "agents tile");
    assert_eq!(shown(cx), last);
    assert!(within(cx, &last.row()));
    // By Tab, round the ends and through every entry; the first comes with
    // its group's head.
    let mut met = Vec::new();
    for _ in 0..200 {
        cx.simulate_keystrokes("tab");
        let entry = shown(cx);
        if met.last() == Some(&entry) {
            continue;
        }
        met.push(entry);
        let lit = match entry {
            YardEntry::Routing => "agents stage new".to_string(),
            _ => entry.row(),
        };
        assert!(within(cx, &lit), "{lit} is out of view");
        if entry == entries[0] {
            assert_eq!(offset(cx), px(0.));
        }
        if entry == last {
            break;
        }
    }
    assert_eq!(met, entries);
    // A press leaves it, on the row beside.
    let stands = offset(cx);
    let beside = entries[entries.len() - 2];
    assert!(within(cx, &beside.row()));
    click_on(cx, &beside.row());
    assert_eq!((shown(cx), offset(cx)), (beside, stands));
}

/// A yard with no agent group and no crew says so in the middle of the page;
/// one whose crew is listed says it in a line over them.
#[gpui::test]
fn a_yard_with_no_group_says_so(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    yard.answer("Groups", r#"{"result": []}"#);
    let (_, cx) = on_the_page(&yard, "groups", "agents groups none", cx);
    assert!(drawn(cx, "agents crew"));
    assert!(!drawn(cx, "agents groups") && !drawn(cx, "agents quiet"));
    // The crew's table has the columns' heads then, which stand over the
    // groups where there are any.
    let (table, first) = (
        bounds_of(cx, "agents crew rows"),
        bounds_of(cx, "agents crew yardmaster"),
    );
    assert!(
        first.top() - table.top() > px(16.),
        "{first:?} in {table:?}"
    );
    let (line, crew) = (
        bounds_of(cx, "agents groups none"),
        bounds_of(cx, "agents crew"),
    );
    assert!(line.bottom() <= crew.top());
    assert!(!drawn(cx, "agents entry groups count"));
}

/// The number of agents the open Edit panel of a group holds, and whether
/// the panel is drawn.
fn agents_of(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (Option<i64>, bool) {
    let now = view.read_with(cx, |v, _| {
        (v.agents_editing.as_ref()).map(|draft| draft.now.limit)
    });
    (now, drawn(cx, "agents group builders edit"))
}

/// A change in a group's Edit panel waits for its page, whichever way the
/// page was left, and takes no key and no act of another page meanwhile. A
/// panel with nothing changed in it does not come back.
#[gpui::test]
fn what_was_changed_in_an_edit_panel_waits_for_its_page(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let edit = |cx: &mut VisualTestContext| {
        click_on(cx, "agents group builders menu");
        click_on(cx, "agents group builders menu edit");
        assert!(drawn(cx, "agents group builders edit"));
    };
    edit(cx);
    let read = agents_of(&view, cx).0.unwrap();
    click_on(cx, "agents edit limit more");
    let changed = Some(read + 1);
    assert_eq!(agents_of(&view, cx), (changed, true));

    // By its key and by the rail, to a mode and with the view itself.
    let groups = |cx: &mut VisualTestContext| {
        if !agents_open(&view, cx) {
            cx.simulate_keystrokes("secondary-shift-y");
            cx.run_until_parked();
        }
        click_on(cx, "agents entry groups");
        cx.run_until_parked();
    };
    for leave in [
        "secondary-shift-y",
        "secondary-,",
        "rail chat",
        "agents tile",
    ] {
        match leave.starts_with("secondary") {
            true => cx.simulate_keystrokes(leave),
            false => click_on(cx, leave),
        }
        cx.run_until_parked();
        assert!(!agents_open(&view, cx), "{leave}");
        assert_eq!(agents_of(&view, cx), (changed, false), "{leave}");
        groups(cx);
        assert_eq!(agents_of(&view, cx), (changed, true), "{leave}");
    }

    // To another page of the view, whose acts and keys are its own.
    click_on(cx, "agents entry providers");
    wait(cx, "the providers", |cx| {
        drawn(cx, "providers block Anthropic")
    });
    assert_eq!(agents_of(&view, cx), (changed, false));
    cx.simulate_keystrokes("tab");
    cx.simulate_keystrokes("tab");
    assert!(band_of(&view, cx).is_some(), "Tab did not walk the page");
    click_on(cx, "providers menu block word claude");
    cx.simulate_keystrokes("escape");
    assert_eq!(agents_of(&view, cx), (changed, false));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!agents_open(&view, cx), "Esc went to a panel out of view");
    groups(cx);
    assert_eq!(agents_of(&view, cx), (changed, true));

    // A press beside it on its own page is Cancel, as before.
    let at = on_row(cx, "sonnet-reviewers");
    press_at(cx, at, 1);
    assert_eq!(agents_of(&view, cx), (None, false));
    // With nothing changed it is let go of with its page.
    edit(cx);
    cx.simulate_keystrokes("secondary-shift-y");
    cx.run_until_parked();
    groups(cx);
    assert_eq!(agents_of(&view, cx), (None, false));
    assert!(yard.asked("PutGroupSettings").is_empty());
}

/// A yard that is lost for a moment takes none of its pages from the list:
/// the page that shows stands as last seen, with what was changed in its
/// Edit panel, which is saved once the yard is back.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn a_moment_s_loss_takes_no_page_and_no_change(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("yard.sock");
    let file = dir.path().join("footplate/settings.json");
    Settings::default().write(&file).unwrap();
    let yard = fills_the_bands(Yard::start_at(&socket));
    let env = Env {
        socket: socket.clone(),
        ..Env::default()
    };
    let (view, cx) = watching_at(env, &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the groups", |cx| groups_of(&view, cx).is_some());
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    wait(cx, "the bands", |cx| drawn(cx, "agents group builders"));
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    click_on(cx, "agents edit limit more");
    let changed = agents_of(&view, cx);
    assert!(changed.0.is_some() && changed.1);
    let listed =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| (v.yard_entry(), v.yard_entries()));
    let before = listed(cx);
    assert_eq!(before.0, YardEntry::Groups);

    yard.stop();
    wait(cx, "that the yard reconnects", |cx| {
        view.read_with(cx, |v, _| v.reconnecting())
    });
    cx.run_until_parked();
    assert_eq!(listed(cx), before);
    assert_eq!(agents_of(&view, cx), changed);
    // A save meanwhile fails in words, and can be made again.
    click_on(cx, "agents edit save");
    wait(cx, "that it did not go", |cx| {
        view.read_with(cx, |v, _| {
            let draft = v.agents_editing.as_ref().unwrap();
            !draft.sending && draft.said.is_some()
        })
    });
    assert_eq!(agents_of(&view, cx), changed);
    let yard = fills_the_bands(Yard::start_at(&socket));
    wait(cx, "the yard again", |cx| {
        view.read_with(cx, |v, _| v.down.is_none())
    });
    cx.run_until_parked();
    assert_eq!(listed(cx), before);
    assert_eq!(agents_of(&view, cx), changed);
    click_on(cx, "agents edit save");
    wait(cx, "the save", |_| {
        yard.asked("PutGroupSettings").len() == 1
    });

    // So does a switch: the group stands as it was, and its row says why.
    yard.stop();
    wait(cx, "that the yard reconnects", |cx| {
        view.read_with(cx, |v, _| v.reconnecting())
    });
    click_on(cx, "agents group builders switch");
    wait(cx, "that it was not pulled", |cx| {
        view.read_with(cx, |v, _| {
            let failed = v.agents_failed.as_ref();
            v.agents_pulled.is_none() && failed.is_some_and(|failed| failed.0 == "builders")
        })
    });
}

/// A save whose panel is out of view as the yard answers takes the keys from
/// nobody: what is being written in a conversation is written on there. What
/// the yard refused is said where the person is, and stands in the panel.
#[gpui::test]
fn a_save_answered_out_of_view_leaves_the_keys_alone(cx: &mut TestAppContext) {
    for refused in [false, true] {
        let yard = a_yard_of_bands();
        let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
        click_on(cx, "agents group builders menu");
        click_on(cx, "agents group builders menu edit");
        click_on(cx, "agents edit limit more");
        if refused {
            yard.answer(
                "PutGroupSettings",
                r#"{"error":{"code":"error","message":"the group is held"}}"#,
            );
        }
        // The person is in a conversation before the yard has said a word.
        view.update_in(cx, |v, window, cx| {
            v.save_group_edit(cx);
            v.select(Selected::Conversation("yardmaster".into()), window, cx);
        });
        cx.run_until_parked();
        cx.simulate_input("a letter");
        assert_eq!(agents_of(&view, cx).0.is_some(), refused);
        assert_eq!(typed(&view, cx), "a letter", "refused: {refused}");
        assert_eq!(yard.asked("PutGroupSettings").len(), 1);
        let said = view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone());
        assert_eq!(said.contains("the group is held"), refused, "{said}");
    }
}

/// What stands over an Edit panel has the presses to itself: Go to… and the
/// shortcuts are opened over it, used and left, and the change is in it still.
#[gpui::test]
fn a_press_over_an_edit_panel_is_none_beside_it(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    click_on(cx, "agents edit limit more");
    let changed = agents_of(&view, cx);
    assert!(changed.0.is_some() && changed.1);
    for (key, pressed) in [("secondary-k", "go field"), ("secondary-/", "keys card")] {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        assert!(drawn(cx, pressed), "{key}");
        click_on(cx, pressed);
        assert_eq!(agents_of(&view, cx).0, changed.0, "{key}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(agents_of(&view, cx), changed, "{key}");
    }
    // A place chosen there leaves the page, and the change waits for it.
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("yardmaster");
    cx.run_until_parked();
    click_on(cx, "go chosen");
    assert!(!agents_open(&view, cx));
    assert_eq!(agents_of(&view, cx), (changed.0, false));
    // The group's own row is where a provider's or a route's Show Group goes:
    // the panel that waited has the keys, and no row under it.
    view.update(cx, |v, cx| {
        v.agents_open = true;
        v.show_group("sonnet-reviewers", cx);
    });
    cx.run_until_parked();
    assert_eq!(agents_of(&view, cx), changed);
    assert_eq!(band_of(&view, cx), None);
}

/// A panel whose group the yard has no more goes, and says that what was
/// changed in it was not saved: with no row to hang from it would hold the
/// page's keys with nothing drawn.
#[gpui::test]
fn an_edit_panel_goes_with_its_group(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let said = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
    };
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    click_on(cx, "agents edit limit more");
    click_on(cx, "agents entry providers");
    assert!(agents_of(&view, cx).0.is_some());
    // Another read that has it changes nothing.
    view.update(cx, |v, cx| v.drop_lost_panels(cx));
    assert!(agents_of(&view, cx).0.is_some() && said(cx).is_empty());
    let left: Vec<Value> = serde_json::from_str::<Value>(&groups_answer()).unwrap()["result"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|group| group["name"] != "builders")
        .cloned()
        .collect();
    yard.answer("Groups", &json!({ "result": left }).to_string());
    view.update(cx, |v, cx| v.change(cx, model::Model::reread_groups));
    wait(cx, "the groups again", |cx| {
        agents_of(&view, cx) == (None, false)
    });
    assert!(said(cx).starts_with("builders is no group"), "{}", said(cx));
    click_on(cx, "agents entry groups");
    cx.simulate_keystrokes("tab");
    assert!(band_of(&view, cx).is_some(), "the page has no keys");
}
