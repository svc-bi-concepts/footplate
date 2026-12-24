//! Window tests of the key hints setting: the hint bars, the key caps in
//! buttons and the "all keys" links, drawn or not as the setting says.

use super::*;

/// Enter as this system draws it.
const ENTER: &str = if keys::MAC { "\u{21b5}" } else { "Enter" };

/// The window's key hints on or off, as the settings' switch leaves them.
fn hints_set(view: &Entity<Footplate>, cx: &mut VisualTestContext, on: bool) {
    view.update(cx, |v, cx| v.key_hints_on(on, cx));
    cx.run_until_parked();
}

/// Waits until the pane of the fixture's view says why it cannot be drawn. A
/// pane that changes its height asks for the view again, and says that it is
/// drawing until the thread has refused once more.
fn refused(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    wait(cx, "the view's refusal", |cx| {
        drawn(cx, "line view status")
            && view.read_with(cx, |v, _| {
                v.panel.failure.as_deref() == Some(crate::plugins::tests::fixture_refusal())
            })
    });
}

/// What the button `id` says under the pointer, as the frame drawn now gave
/// it: the kit's tooltip has no selector and the test platform reads no
/// text back, so the window keeps what it handed the button.
pub(super) fn tip_of(cx: &mut VisualTestContext, id: &str) -> Option<String> {
    ui::key_tips_forget();
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    ui::key_tip_given(id)
}

/// Rests the pointer on `selector` for as long as a tooltip waits, and
/// checks that one is painted then and not before, about as wide as `tip`
/// is in it: its ground is the one thing the frame gains. Then leaves it.
fn paints_under_the_pointer(cx: &mut VisualTestContext, selector: &str, tip: &str) {
    use gpui_kit::component::ActiveTheme as _;
    let grounds = |cx: &mut VisualTestContext| -> Vec<f32> {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, cx| {
            let ground: gpui::Background = cx.theme().popover.into();
            let quads = window.painted_quads().into_iter();
            quads
                .filter(|quad| quad.background == ground)
                .map(|quad| quad.bounds.size.width.0 / window.scale_factor())
                .collect()
        })
    };
    hover_on(cx, selector);
    let before = grounds(cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    let mut gained = grounds(cx);
    for width in before {
        if let Some(at) = gained.iter().position(|other| *other == width) {
            gained.remove(at);
        }
    }
    let (words, rem) = cx.update(|window, cx| {
        let run = gpui::TextRun {
            len: tip.len(),
            font: gpui::font(cx.theme().font_family.clone()),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let rem = window.rem_size();
        let line = window.text_system().shape_line(
            tip.to_string().into(),
            gpui::rems(0.875).to_pixels(rem),
            &[run],
            None,
        );
        (f32::from(line.width), f32::from(rem))
    });
    // The ground and each edge of its border are a quad. A command's tip
    // sets its key apart and its words smaller, and wraps past a width.
    let least = (0.75 * words).min(17.5 * rem);
    let wide = |width: &f32| *width >= least && *width <= words + 2. * rem;
    assert!(
        !gained.is_empty() && gained.iter().all(wide),
        "{selector}: a tooltip of {words} and its padding, not {gained:?}"
    );
    cx.simulate_mouse_move(
        gpui::point(px(1.), px(1.)),
        None,
        gpui::Modifiers::default(),
    );
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
}

/// A press takes the tooltip away for good, over the menu it opened and
/// beside it: neither one that stood nor one that was about to show is there
/// again until the pointer has left the control. A key takes it away too.
#[gpui::test]
fn a_tooltip_goes_with_a_press_or_a_key_until_the_pointer_has_left(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let none = gpui::Modifiers::default();
    let rest = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_millis(600));
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    };
    let away = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_move(gpui::point(px(500.), px(300.)), None, none);
        rest(cx);
        assert!(!drawn(cx, "tooltip"));
    };
    let tile = "settings";
    let nudge = |cx: &mut VisualTestContext| {
        let at = bounds_of(cx, tile).center() + gpui::point(px(3.), px(2.));
        cx.simulate_mouse_move(at, None, none);
    };
    away(cx);
    hover_on(cx, tile);
    rest(cx);
    assert!(drawn(cx, "tooltip"), "it shows where the pointer rests");

    // The one that stands, and the one that the next move would bring.
    click_on(cx, tile);
    assert!(view.read_with(cx, |v, _| v.settings_open));
    nudge(cx);
    rest(cx);
    assert!(!drawn(cx, "tooltip"), "a press takes it away");

    // The one that is about to show as the button is pressed.
    away(cx);
    hover_on(cx, tile);
    cx.executor().advance_clock(Duration::from_millis(300));
    let at = bounds_of(cx, tile).center();
    cx.simulate_mouse_down(at, MouseButton::Left, none);
    cx.simulate_mouse_up(at, MouseButton::Left, none);
    rest(cx);
    assert!(!drawn(cx, "tooltip"), "nor does it come after the press");

    // The pointer has left: it shows again, and a key takes it away.
    away(cx);
    hover_on(cx, tile);
    rest(cx);
    assert!(drawn(cx, "tooltip"), "it shows again");
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert!(!drawn(cx, "tooltip"), "a key takes it away");
}

/// The cheatsheet opened by `?`, with each of `rows` listed, and shut again
/// by esc.
fn sheet_lists(view: &Entity<Footplate>, cx: &mut VisualTestContext, rows: &[&str]) {
    cx.simulate_keystrokes("?");
    wait(cx, "the cheatsheet", |cx| {
        drawn(cx, "keys") && view.read_with(cx, |v, _| v.show_keys)
    });
    for row in rows {
        assert!(drawn(cx, &format!("keys row {row}")), "{row}");
    }
    cx.simulate_keystrokes("escape");
    wait(cx, "the cheatsheet shut", |cx| {
        !view.read_with(cx, |v, _| v.show_keys)
    });
}

/// A test's window draws its key hints until the setting says otherwise:
/// the stand-in's default is on, so that every test of a bar or a cap
/// stands as it did, and the setting alone turns them off and on again.
#[gpui::test]
fn the_setting_decides_and_the_stand_in_s_default_is_on(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    assert_eq!(settings_of(&view, cx).key_hints, None);
    assert!(view.read_with(cx, |v, _| v.means.hints && v.hints()));
    // The setting, once chosen, is the answer whatever the default.
    hints_set(&view, cx, false);
    assert_eq!(settings_of(&view, cx).key_hints, Some(false));
    assert!(!view.read_with(cx, |v, _| v.hints()));
    view.update(cx, |v, _| v.means.hints = false);
    hints_set(&view, cx, true);
    assert!(view.read_with(cx, |v, _| v.hints()));
    // With none chosen the system's default is.
    view.update(cx, |v, cx| {
        v.set(
            Settings {
                key_hints: None,
                ..v.settings.clone()
            },
            cx,
        )
    });
    assert!(!view.read_with(cx, |v, _| v.hints()));
}

/// The bar names the key that approves a command while it approves: a
/// decline that waits for its words has Return in its place.
#[cfg(unix)]
#[gpui::test]
fn the_bar_offers_no_approval_while_a_decline_waits(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let approve = format!("decide key {SECONDARY}+enter");
    assert!(drawn(cx, &approve) && !drawn(cx, "decide key enter"));
    cx.simulate_keystrokes("d");
    assert!(!drawn(cx, &approve) && drawn(cx, "decide key enter"));
    cx.simulate_keystrokes("escape");
    assert!(drawn(cx, &approve) && !drawn(cx, "decide key enter"));
}

/// Decide with hints off: no bar at the pane's foot and no "all keys" link.
/// A card's button is its words alone with hints on and off, and says its
/// key under the pointer either way. The card has the bar's height, `?` still opens the
/// cheatsheet, which lists what the bar named, and with hints on again the
/// pane stands exactly as it did.
#[gpui::test]
fn decide_draws_no_bar_cap_or_keys_link_with_hints_off_and_the_card_has_the_bar_s_height(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    let (view, cx) = opened_on_the_links(&yard, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    // The line starts focused: esc gives the window the keys.
    cx.simulate_keystrokes("escape");
    let buttons = [
        "send bead-a 3",
        "ask bead-a 3",
        "later bead-a 3",
        "decline bead-a 3",
    ];
    let bar_keys = [
        "1\u{2013}3",
        "enter",
        "x",
        "d",
        "\u{2191}\u{2193}",
        "pageup \u{b7} pagedown",
        ".",
        "e",
    ];

    // On, as every window was: the bar with its keys and its link, at the
    // pane's foot under the card.
    assert!(drawn(cx, "decide keys") && drawn(cx, "keys hint card"));
    for key in bar_keys {
        assert!(drawn(cx, &format!("decide key {key}")), "{key}");
    }
    let (pane, bands, bar) = (
        bounds_of(cx, "decide pane"),
        bounds_now(cx, "decide bands"),
        bounds_now(cx, "decide keys"),
    );
    assert_eq!(bar.size.height, px(agents::FOOT_HIGH));
    assert_eq!(bands.bottom(), bar.top());
    assert_eq!(bar.bottom(), pane.bottom());
    let stood = buttons.map(|id| bounds_now(cx, id));
    // Each says its key under the pointer; Decline what it always said
    // there after it.
    let says = [
        format!("Answer ({ENTER})"),
        "Ask About This (A)".to_string(),
        "Put Aside (X)".to_string(),
        format!("Decline\u{2026} (D) \u{b7} {}", ask::DECLINE_IS_NO_PICK),
    ];
    for (id, said) in buttons.iter().zip(&says) {
        assert_eq!(tip_of(cx, id).as_ref(), Some(said), "{id}");
    }

    // Off: neither the bar nor a key of it, nor the link.
    hints_set(&view, cx, false);
    assert!(!drawn(cx, "decide keys") && !drawn(cx, "keys hint card"));
    for key in bar_keys {
        assert!(!drawn(cx, &format!("decide key {key}")), "{key}");
    }
    // The card reaches down through where the bar stood, to the pane's
    // foot, from the same top.
    let off = bounds_of(cx, "decide bands");
    assert_eq!(off.top(), bands.top());
    assert_eq!(off.bottom(), bar.bottom());
    assert_eq!(off.bottom(), bounds_now(cx, "decide pane").bottom());
    assert!(off.bottom() > bar.top());
    // The buttons stand as they stood, and say what they said.
    for ((id, stood), said) in buttons.iter().zip(&stood).zip(&says) {
        assert_eq!(bounds_now(cx, id), *stood, "{id}");
        assert_eq!(tip_of(cx, id).as_ref(), Some(said), "{id}");
    }
    // Every key still acts, and `?` still opens the cheatsheet, which
    // lists each key the bar named.
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Card);
    sheet_lists(
        &view,
        cx,
        &[
            "1\u{2013}9",
            "enter",
            "x",
            "d",
            "\u{2191}\u{2193}",
            "pageup \u{b7} pagedown",
            ".",
            "e",
            &format!("{}+z", keys::SECONDARY),
        ],
    );
    cx.simulate_keystrokes("2");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);

    // On again: the pane as it stood, to the pixel of every bound.
    cx.simulate_keystrokes("1");
    hints_set(&view, cx, true);
    assert_eq!(bounds_of(cx, "decide bands"), bands);
    assert_eq!(bounds_now(cx, "decide keys"), bar);
    for (id, stood) in buttons.iter().zip(&stood) {
        assert_eq!(bounds_now(cx, id), *stood, "{id}");
    }
    assert!(drawn(cx, "keys hint card"));
}

/// A parked bead's card in Decide with hints off: no bar, and no chip of a
/// move's number on its button, which says the number under the pointer in
/// the yard's words for the move. The numbers still pick.
#[gpui::test]
fn a_parked_card_s_moves_lose_their_number_chips_and_say_them_under_the_pointer(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    // Room for both moves on one row, as the test platform draws them: the
    // second is named in few words.
    let long = "changes: send back to shape (note required)";
    let board = parked_board().replace(long, "changes: back to shape");
    assert_ne!(board, parked_board());
    yard.answer("Waiting", &board);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1412.), px(800.)));
    to_decisions(&view, cx);
    open_band(&view, cx, "bead-p");
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-p"));
    let moves = ["decide move bead-p 1", "decide move bead-p 2"];
    assert!(drawn(cx, "decide keys") && drawn(cx, "keys hint card"));
    let capped = moves.map(|id| bounds_of(cx, id));
    // Each has its number on its chip, so what it says under the pointer is
    // the move alone.
    for (id, label) in moves
        .iter()
        .zip(["done: move to build", "changes: back to shape"])
    {
        assert_eq!(tip_of(cx, id).as_deref(), Some(label), "{id}");
    }

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "decide keys") && !drawn(cx, "keys hint card"));
    for (id, capped) in moves.iter().zip(&capped) {
        let plain = bounds_of(cx, id);
        assert_eq!(plain.top(), capped.top(), "{id}");
        assert!(
            plain.size.width < capped.size.width,
            "{id} kept its chip: {plain:?} {capped:?}"
        );
    }
    assert_eq!(
        tip_of(cx, moves[0]).as_deref(),
        Some("done: move to build (1)")
    );
    let sent_back = "changes: back to shape (2)";
    assert_eq!(tip_of(cx, moves[1]).as_deref(), Some(sent_back));
    // The second waits for a note, which its button says: its key is painted
    // under the pointer all the same.
    paints_under_the_pointer(cx, moves[1], sent_back);
    // The numbers pick as they did, and the cheatsheet has them with the
    // keys the bar named.
    cx.simulate_keystrokes("2");
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().picked_move("bead-p")),
        Some(2)
    );
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Waiting);
    sheet_lists(
        &view,
        cx,
        &[
            "1\u{2013}9",
            "enter",
            "\u{2191}\u{2193}",
            ".",
            &format!("{}+z", keys::SECONDARY),
        ],
    );

    // On again, with the first move the one filled as it was: the row as
    // it stood.
    cx.simulate_keystrokes("1");
    hints_set(&view, cx, true);
    assert!(drawn(cx, "decide keys") && drawn(cx, "keys hint card"));
    for (id, capped) in moves.iter().zip(&capped) {
        assert_eq!(bounds_of(cx, id), *capped, "{id}");
    }
}

/// A parked bead's moves under its details in Lines with hints off: the
/// line of keys under them and its "all keys" link go, the move Enter
/// makes has no cap and says Enter under the pointer, and the line for the
/// note stays. `?` still opens the cheatsheet, which has the moves' keys.
#[gpui::test]
fn a_parked_bead_s_moves_in_lines_draw_no_keys_line_and_the_pick_says_enter(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    lines_with_parked_beads(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    to_timetable(&view, cx);
    click_on(cx, "row No flow");
    wait(cx, "No flow", |cx| drawn(cx, "no line bead bead-q"));
    click_on(cx, "no line bead bead-q");
    wait(cx, "the bead", |cx| {
        has_bead(&view, cx, "bead-q") && drawn(cx, "waiting move bead-q 1")
    });
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Moves);
    assert!(drawn(cx, "keys hint waiting"));
    let note = bounds_of(cx, "parked note");
    // Its cap says Enter, so the button says nothing under the pointer.
    assert_eq!(tip_of(cx, "waiting move bead-q 1"), None);

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "keys hint waiting"));
    assert!(drawn(cx, "waiting move bead-q 1"));
    assert_eq!(bounds_of(cx, "parked note"), note);
    assert_eq!(
        tip_of(cx, "waiting move bead-q 1"),
        Some(format!("Move to build ({ENTER})"))
    );
    sheet_lists(&view, cx, &["1\u{2013}9", "enter", "i"]);

    hints_set(&view, cx, true);
    assert!(drawn(cx, "keys hint waiting"));
    assert_eq!(tip_of(cx, "waiting move bead-q 1"), None);
}

/// An open ask's card under the mail that names it with hints off: the
/// words of its keys beside its answer go. The answer and the way into
/// Decide are their words either way and say their keys under the pointer,
/// and the keys still act.
#[gpui::test]
fn an_inline_card_draws_no_cap_or_key_words_and_its_controls_say_their_keys(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let open = json!({"bead": "bead-a", "bead_title": "Move the links",
        "ask": 4, "question": "Send them to build?", "asker": "yardmaster",
        "since": "2026-10-10T11:00:00Z"});
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [open], "decided": []}}).to_string(),
    );
    yard.answer("Bead", &bead_three());
    let mail = "after ask 2 comes ask 4";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    wait(cx, "bead-a loaded for the inline card", |cx| {
        has_bead(&view, cx, "bead-a")
    });
    cx.run_until_parked();
    assert!(drawn(cx, "inline card bead-a 4"));
    assert!(drawn(cx, "inline keys bead-a 4"));
    let (send, link) = (
        bounds_of(cx, "send bead-a 4"),
        bounds_of(cx, "inline open bead-a 4"),
    );

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "inline keys bead-a 4"));
    assert!(drawn(cx, "inline card bead-a 4"));
    let plain = bounds_of(cx, "send bead-a 4");
    assert_eq!(plain, send);
    // The link stands where it stood, at the head's right end.
    assert_eq!(bounds_of(cx, "inline open bead-a 4").right(), link.right());
    let tip = tip_of(cx, "send bead-a 4").expect("the answer's key");
    assert!(
        tip.starts_with(ask::ANSWER_WORDS) && tip.ends_with(&format!("({ENTER})")),
        "{tip}"
    );
    assert_eq!(
        tip_of(cx, "inline open bead-a 4").as_deref(),
        Some("Open in Decide (O)")
    );
    paints_under_the_pointer(cx, "inline open bead-a 4", "Open in Decide (O)");
    // F6 still walks to the card and `o` still opens it in Decide.
    cx.simulate_keystrokes("f6 o");
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-a".into()))
    );
    // Its buttons there paint what they say, Decline the words it always
    // had after its key.
    paints_under_the_pointer(cx, "later bead-a 4", "Put Aside (X)");
    let decline = format!("Decline\u{2026} (D) \u{b7} {}", ask::DECLINE_IS_NO_PICK);
    paints_under_the_pointer(cx, "decline bead-a 4", &decline);
}

/// A secret ask's card with hints off keeps what its line of keys promised
/// of the value, quiet, where the line stood: where Enter sends it, that
/// leaving sends nothing, and the terminal's way. The keys that only say
/// what types what go, with the "all keys" link.
#[gpui::test]
fn a_secret_card_keeps_what_it_promises_of_the_value_where_its_keys_stood(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    assert!(drawn(cx, "keys text card") && drawn(cx, "keys hint card"));
    assert!(!drawn(cx, "promise card"));
    let keys = bounds_of(cx, "keys text card");
    let approval = view.read_with(cx, |v, _| v.card_approval("bead-s", 7));

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "keys text card") && !drawn(cx, "keys hint card"));
    assert!(!drawn(cx, "decide keys"));
    let promise = bounds_of(cx, "promise card");
    assert_eq!(promise.origin, keys.origin);
    // The sentences it keeps name no key that only types, and every
    // promise the line made.
    let promises = ask::secret_promises("bead-s", 7, approval, true);
    for kept in [
        "sends it to the yard",
        "Esc leaves, and nothing is sent",
        "in a terminal: yardr bead answer bead-s 7 --secret",
    ] {
        assert!(promises.contains(kept), "{kept}: {promises}");
    }
    assert!(!promises.contains("i types"), "{promises}");
    // The field still takes `i`, and the settings' file has the choice.
    cx.simulate_keystrokes("i");
    cx.simulate_input("abc");
    assert_eq!(secret_field(&view, cx).0, "abc");
    cx.simulate_keystrokes("escape");
    assert_eq!(Settings::read(&file).key_hints, Some(false));

    hints_set(&view, cx, true);
    assert!(!drawn(cx, "promise card"));
    assert_eq!(bounds_of(cx, "keys text card"), keys);
    assert!(drawn(cx, "keys hint card"));
}

/// A run ask's card with hints on and off: Approve, Ask About This, Put
/// Aside and Decline… are their words, each saying its key under the
/// pointer, Approve its own key and never Enter alone, which a quiet line
/// under them says; the bar goes with the hints and the keys still act.
#[gpui::test]
fn a_run_card_s_moves_are_their_words_and_say_their_keys_under_the_pointer(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    let buttons = [
        "approve bead-s 7",
        "ask bead-s 7",
        "later bead-s 7",
        "decline bead-s 7",
    ];
    assert!(drawn(cx, "decide keys") && drawn(cx, "keys hint card"));
    let promised = bounds_of(cx, "promise card");
    // The bar names Approve's own key first, as it does on a run ask.
    let approve_key = decide::bar_keys(model::CardKind::Run, 0, true, false, keys::MAC)
        .remove(0)
        .code;
    assert!(drawn(cx, &format!("decide key {approve_key}")));
    let stood = buttons.map(|id| bounds_of(cx, id));

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "decide keys") && !drawn(cx, "keys hint card"));
    for (id, stood) in buttons.iter().zip(&stood) {
        assert_eq!(bounds_of(cx, id), *stood, "{id}");
    }
    assert_eq!(bounds_of(cx, "promise card"), promised);
    let approve = tip_of(cx, "approve bead-s 7").expect("Approve's key");
    assert!(
        approve.starts_with("Approve")
            && approve.ends_with(match keys::MAC {
                true => "(\u{2318}\u{21b5})",
                false => "(Ctrl+Enter)",
            }),
        "{approve}"
    );
    assert_eq!(
        tip_of(cx, "ask bead-s 7").as_deref(),
        Some("Ask About This (A)")
    );
    assert_eq!(
        tip_of(cx, "later bead-s 7").as_deref(),
        Some("Put Aside (X)")
    );
    // A run ask has no pick for a decline to be mistaken for: its Decline
    // says its key and no more.
    assert_eq!(
        tip_of(cx, "decline bead-s 7").as_deref(),
        Some("Decline\u{2026} (D)")
    );
    // The bar named the key that approves, which is not Enter: with no bar
    // the card says so under its moves, and Enter approves nothing still.
    let promise = bounds_of(cx, "promise card");
    assert!(promise.top() >= bounds_now(cx, "approve bead-s 7").bottom());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(yard.asked("ApproveAsk"), Vec::<Value>::new());
    sheet_lists(
        &view,
        cx,
        &[&format!("{}+enter", keys::SECONDARY), "x", "d", "a"],
    );

    hints_set(&view, cx, true);
    for (id, stood) in buttons.iter().zip(&stood) {
        assert_eq!(bounds_of(cx, id), *stood, "{id}");
    }
    assert_eq!(bounds_of(cx, "promise card"), promised);
}

/// A run ask's card taller than the pane, with hints off: its moves stand
/// at the pane's foot while its own are below the fold, the way to the
/// command in Approve's place, and what the card promises of Enter stands
/// under them there, not below the fold with the card's own line, with hints
/// on too. The approval's key shows the command and approves nothing. There
/// the card has the one line, under its own moves, and the key approves.
#[gpui::test]
fn a_run_card_past_the_fold_keeps_its_promise_beside_the_pinned_approve(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let told = ["airy's yard was refused 4 mails in the last hour."; 40];
    let (view, cx) =
        opened_on_a_run_ask_about(&yard, "Take more mail from airy?", &told, &file, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    super::decide_list::nothing_read_yet(&view, cx);
    wait(cx, "the pinned moves", |cx| {
        pinned(&view, cx) && drawn(cx, "pinned show command bead-s 7")
    });
    assert!(drawn(cx, "promise pinned"));
    assert!(!drawn(cx, "pinned approve bead-s 7"));

    hints_set(&view, cx, false);
    wait(cx, "the pinned promise", |cx| drawn(cx, "promise pinned"));
    let promise = bounds_of(cx, "promise pinned");
    let foot = bounds_of(cx, "decide pinned");
    assert!(promise.top() >= bounds_of(cx, "pinned show command bead-s 7").bottom());
    assert!(
        promise.bottom() <= foot.bottom() && foot.bottom() <= px(640.),
        "the promise is out of view: {promise:?} {foot:?}"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(yard.asked("ApproveAsk"), Vec::<Value>::new());

    // The card's own line takes over where its foot comes into view.
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the card's own foot", |cx| {
        !pinned(&view, cx) && !drawn(cx, "promise pinned")
    });
    assert!(bounds_of(cx, "run bead-s 7").top() >= px(0.));
    assert!(bounds_of(cx, "promise card").bottom() <= px(640.));
    assert_eq!(yard.asked("ApproveAsk"), Vec::<Value>::new());
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// A run ask put aside, opened from the history with hints off: the line
/// under it keeps its promise that Enter alone approves nothing, quiet,
/// where the keys stood, and loses the "all keys" link.
#[gpui::test]
fn a_decided_run_card_keeps_that_enter_alone_approves_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    // Put aside in the history and in the bead's own read: it can still be
    // approved from its card.
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [], "decided": [queued_run("put aside", false)]}}).to_string(),
    );
    let mut bead: Value = serde_json::from_str(&bead_run()).unwrap();
    bead["result"]["asks"][0]["state"] = json!("put aside");
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the decided", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 1)
        })
    });
    open_decided(&view, cx, "bead-s", 7);
    wait(cx, "the bead", |cx| {
        has_bead(&view, cx, "bead-s") && drawn(cx, "approve bead-s 7")
    });
    assert!(drawn(cx, "keys text decided") && drawn(cx, "keys hint decided"));
    assert!(!drawn(cx, "promise decided"));
    let keys = bounds_of(cx, "keys text decided");
    let approval = view.read_with(cx, |v, _| v.card_approval("bead-s", 7));
    assert_eq!(
        ask::run_promises(approval, true),
        "Return alone approves nothing"
    );
    assert!(ask::run_keys(approval, true).contains("Return alone approves nothing"));

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "keys text decided") && !drawn(cx, "keys hint decided"));
    assert_eq!(bounds_of(cx, "promise decided").origin, keys.origin);
    // Enter alone approves nothing still.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(yard.asked("ApproveAsk"), Vec::<Value>::new());

    hints_set(&view, cx, true);
    assert!(!drawn(cx, "promise decided"));
    assert_eq!(bounds_of(cx, "keys text decided"), keys);
}

/// A dealt-with pick ask's card with hints off: its line was keys alone,
/// so nothing stands in its place, and Decline on one that answers early
/// says its key ahead of what it always said.
#[gpui::test]
fn a_decided_pick_card_s_keys_line_goes_whole_and_decline_says_its_key(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &asks_decided(1, "Switch to attention"));
    yard.answer("Bead", &bead_decided());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    wait(cx, "the decided", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 6)
        })
    });
    open_decided(&view, cx, "bead-d", 11);
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-d"));
    wait(cx, "the options", |cx| drawn(cx, "pick words bead-d 11 1"));
    assert!(drawn(cx, "keys text decided") && drawn(cx, "keys hint decided"));

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "keys text decided") && !drawn(cx, "keys hint decided"));
    assert!(!drawn(cx, "promise decided"));
    // What shows the bead whole says its key, and what it does now.
    let whole = |cx: &mut VisualTestContext| tip_of(cx, "expand bead-d 11");
    assert_eq!(whole(cx).as_deref(), Some("Show Whole Bead (E)"));
    cx.simulate_keystrokes("escape e");
    assert_eq!(whole(cx).as_deref(), Some("Show Less (E)"));
    cx.simulate_keystrokes("e");
    // The numbers still change the pick.
    cx.simulate_keystrokes("escape 2");
    assert_eq!(decided_detail_of(&view, cx, "bead-d", 11).chosen, 2);

    // The one put aside answers early: its Decline says its key too.
    hints_set(&view, cx, true);
    open_decided(&view, cx, "bead-d", 13);
    wait(cx, "the put aside", |cx| drawn(cx, "decline bead-d 13"));
    let said = Some(format!(
        "Decline\u{2026} (D) \u{b7} {}",
        ask::DECLINE_IS_NO_PICK
    ));
    let stood = bounds_of(cx, "decline bead-d 13").size;
    assert_eq!(tip_of(cx, "decline bead-d 13"), said);
    hints_set(&view, cx, false);
    assert_eq!(bounds_of(cx, "decline bead-d 13").size, stood);
    assert_eq!(tip_of(cx, "decline bead-d 13"), said);
}

/// The Yard view's Providers, Agent groups and Routing pages with hints
/// off: no bar at the pane's foot, and the page's bands reach down through
/// where it stood; the keys still act and the cheatsheet has them. On
/// again, the pane is as it was.
#[gpui::test]
fn the_yard_view_s_pages_draw_no_bar_with_hints_off_and_their_bands_have_its_height(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Providers", &providers_answer(""));
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), status_kinds(), json!([]), json!([])),
    );
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", &routes_answer());
    yard.answer("Flows", &flows_board());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the reads", |cx| {
        providers_of(&view, cx).is_some()
            && status_of(&view, cx).is_some()
            && groups_of(&view, cx).is_some()
            && routes_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    for (entry, key) in [
        ("providers", "tab"),
        ("groups", "space"),
        ("routing", "\u{2191}\u{2193}"),
    ] {
        click_on(cx, &format!("agents entry {entry}"));
        wait(cx, "the page's bar", |cx| drawn(cx, "agents keys"));
        assert!(drawn(cx, &format!("agents key {key}")), "{entry}: {key}");
        let (content, pane, bar) = (
            bounds_of(cx, "agents content"),
            bounds_now(cx, "agents pane"),
            bounds_now(cx, "agents keys"),
        );
        assert_eq!(bar.size.height, px(agents::FOOT_HIGH), "{entry}");
        assert_eq!(pane.bottom(), bar.top(), "{entry}");
        assert_eq!(bar.bottom(), content.bottom(), "{entry}");

        hints_set(&view, cx, false);
        assert!(!drawn(cx, "agents keys"), "{entry}");
        assert!(!drawn(cx, &format!("agents key {key}")), "{entry}: {key}");
        let off = bounds_of(cx, "agents pane");
        assert_eq!(off.top(), pane.top(), "{entry}");
        assert_eq!(off.bottom(), bar.bottom(), "{entry}");
        assert!(off.bottom() > bar.top(), "{entry}");
        // `?` opens the view's cheatsheet, which lists the bar's keys.
        assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Agents);
        sheet_lists(
            &view,
            cx,
            &[
                "tab \u{b7} shift+tab",
                "space",
                ".",
                "g",
                "\u{2191}\u{2193}",
                "enter",
                "n",
            ],
        );

        hints_set(&view, cx, true);
        assert_eq!(bounds_of(cx, "agents pane"), pane, "{entry}");
        assert_eq!(bounds_now(cx, "agents keys"), bar, "{entry}");
    }
    // The keys act with no bar: Tab walks to a group's band and space
    // pulls its switch.
    click_on(cx, "agents entry groups");
    wait(cx, "the bands", |cx| {
        drawn(cx, "agents group builders switch on")
    });
    hints_set(&view, cx, false);
    yard.answer(
        "PutGroupSettings",
        &json!({"result": {"was": {"name": "builders", "limit": 4},
                           "is": {"name": "builders", "limit": 0}}})
        .to_string(),
    );
    cx.simulate_keystrokes("tab");
    assert_eq!(
        view.read_with(cx, |v, _| v.agents_band.clone()).as_deref(),
        Some("builders")
    );
    cx.simulate_keystrokes("space");
    wait(cx, "the pull", |_| {
        !yard.asked("PutGroupSettings").is_empty()
    });
}

/// A save's undo is one key and nothing else in the window. With hints off
/// the Agent groups page keeps what its bar said of it, as a quiet line at
/// the pane's foot where the bar stood: that the change can be taken back,
/// for exactly as long as the bar would name the undo. The panel's own keys
/// stand in no line, and with hints on the bar says it and no line is drawn.
#[gpui::test]
fn a_group_s_save_keeps_its_undo_in_view_at_the_foot_with_hints_off(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Providers", &providers_answer(""));
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), status_kinds(), json!([]), json!([])),
    );
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", &routes_answer());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the reads", |cx| {
        providers_of(&view, cx).is_some() && groups_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    wait(cx, "the bands", |cx| {
        drawn(cx, "agents group builders switch on")
    });
    let (content, bar, first) = (
        bounds_of(cx, "agents content"),
        bounds_now(cx, "agents keys"),
        bounds_now(cx, "agents key tab"),
    );
    let saved = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_saved.is_some());
    let editing =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_editing.is_some());

    hints_set(&view, cx, false);
    // Nothing saved yet: no bar and no line, and the bands have the foot.
    assert!(!drawn(cx, "agents keys") && !drawn(cx, agents::UNDO_PROMISE));
    assert_eq!(bounds_of(cx, "agents pane").bottom(), content.bottom());

    // A model saved from the Edit panel, which has keys of its own while it
    // stands: no line then either.
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    assert!(editing(cx));
    click_on(cx, "agents edit model");
    click_on(cx, "agents edit model pick sonnet");
    assert!(!drawn(cx, agents::UNDO_PROMISE));
    click_on(cx, "agents edit save");
    wait(cx, "the save", |cx| !editing(cx) && saved(cx));

    // The line stands where the bar stood, under its hairline, and the
    // bands end over it as they ended over the bar. No bar is drawn.
    wait(cx, "the undo's line", |cx| drawn(cx, agents::UNDO_PROMISE));
    assert!(!drawn(cx, "agents keys"));
    let line = bounds_of(cx, agents::UNDO_PROMISE);
    assert!(
        line.top() >= bar.top() && line.bottom() <= bar.bottom(),
        "{line:?} in {bar:?}"
    );
    // It starts where the bar's first key did.
    assert_eq!(line.left(), first.left(), "{line:?} in {bar:?}");
    assert_eq!(bounds_now(cx, "agents pane").bottom(), bar.top());
    // While the panel stands again the keys are its own, and the line goes;
    // esc shuts it with the save still to take back.
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    assert!(editing(cx) && saved(cx));
    assert!(!drawn(cx, agents::UNDO_PROMISE));
    cx.simulate_keystrokes("escape");
    assert!(!editing(cx));
    assert!(drawn(cx, agents::UNDO_PROMISE));

    // With hints on the bar names the undo, and the line is not drawn twice.
    hints_set(&view, cx, true);
    assert!(drawn(cx, &format!("agents key {}+z", keys::SECONDARY)));
    assert!(!drawn(cx, agents::UNDO_PROMISE));
    hints_set(&view, cx, false);
    assert!(drawn(cx, agents::UNDO_PROMISE));

    // The key takes the save back, once, and the line goes with the undo:
    // the bands have the foot again.
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "the undo", |_| {
        yard.asked("PutGroupSettings").len() == 2
    });
    wait(cx, "the line gone", |cx| {
        !saved(cx) && !drawn(cx, agents::UNDO_PROMISE)
    });
    assert_eq!(bounds_of(cx, "agents pane").bottom(), content.bottom());
}

/// Routing's last change, the same: with hints off its undo stands as a
/// quiet line at the foot while the bar would name it, not while the Delete
/// popover asks (whose keys are its own), and goes once the key took the
/// change back.
#[gpui::test]
fn a_route_s_change_keeps_its_undo_in_view_at_the_foot_with_hints_off(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Providers", &providers_answer(""));
    yard.answer("Groups", &frame_groups_answer());
    yard.answer("Routes", &frame_routes_answer(json!([])));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the reads", |cx| {
        groups_of(&view, cx).is_some() && routes_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    wait(cx, "the view", |cx| drawn(cx, "agents entry routing"));
    click_on(cx, "agents entry routing");
    wait(cx, "the bands", |cx| drawn(cx, "agents route r-10"));
    let (content, bar) = (
        bounds_of(cx, "agents content"),
        bounds_now(cx, "agents keys"),
    );
    let saved =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_route_saved.is_some());
    let editing =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_route_editing.is_some());

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "agents keys") && !drawn(cx, agents::UNDO_PROMISE));
    assert_eq!(bounds_of(cx, "agents pane").bottom(), content.bottom());

    // muse-builders after builders on r-2, saved from its panel.
    click_on(cx, "agents route r-2 menu");
    click_on(cx, "agents route r-2 menu edit");
    assert!(editing(cx));
    click_on(cx, "agents edit else");
    click_on(cx, "agents edit link 1 pick muse-builders");
    click_on(cx, "agents edit save");
    wait(cx, "the save", |cx| !editing(cx) && saved(cx));
    wait(cx, "the undo's line", |cx| drawn(cx, agents::UNDO_PROMISE));
    assert!(!drawn(cx, "agents keys"));
    let line = bounds_of(cx, agents::UNDO_PROMISE);
    assert!(
        line.top() >= bar.top() && line.bottom() <= bar.bottom(),
        "{line:?} in {bar:?}"
    );
    assert_eq!(bounds_now(cx, "agents pane").bottom(), bar.top());

    // While Delete Route… asks, the keys are the popover's: no line. Cancel
    // sends nothing, and the line is back.
    click_on(cx, "agents route r-3 menu");
    click_on(cx, "agents route r-3 menu delete");
    assert!(drawn(cx, "agents route r-3 confirm"));
    assert!(saved(cx) && !drawn(cx, agents::UNDO_PROMISE));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "agents route r-3 confirm"));
    assert!(drawn(cx, agents::UNDO_PROMISE));
    assert_eq!(yard.asked("PutRoute").len(), 1);

    // The key puts the chain back, once, and the line goes with the undo.
    cx.simulate_keystrokes("secondary-z");
    wait(cx, "the undo", |_| yard.asked("PutRoute").len() == 2);
    wait(cx, "the line gone", |cx| {
        !saved(cx) && !drawn(cx, agents::UNDO_PROMISE)
    });
    assert_eq!(bounds_of(cx, "agents pane").bottom(), content.bottom());
}

/// A kept page with hints off: no bar under its foot, so the page has the
/// bar's height, and the folds, the address's buttons and Reload are their
/// words, each saying its key under the pointer. The keys still act.
#[gpui::test]
fn a_page_s_foot_draws_no_bar_or_cap_with_hints_off_and_the_page_has_the_bar_s_height(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let page = fetch::sha256(PAGE_HTML);
    let (file, image) = ("12".repeat(32), fetch::sha256(&png()));
    yard.blob(&page, PAGE_HTML);
    yard.blob(&image, &png());
    yard.answer("Pages", &page_rows());
    yard.answer_for(
        "Bead",
        "bead",
        "pg-new",
        &page_bead(&page, &image, &file, &[(9, "Looks right.")]),
    );
    let (web, seen) = proved_web();
    let (view, cx) = pages_drawn_by(&yard, web, cx);
    wait(cx, "the page drawn", |cx| drawn(cx, "page web"));
    for part in ["page keys", "page key c", "page key [ ]"] {
        assert!(drawn(cx, part), "{part}");
    }
    let folds = ["page comments", "page files"];
    let (at, foot, bar) = (
        bounds_of(cx, "page web"),
        bounds_now(cx, "page foot"),
        bounds_now(cx, "page keys"),
    );
    assert_eq!(bar.size.height, px(agents::FOOT_HIGH));
    assert_eq!(bar.bottom(), foot.bottom());
    let capped = folds.map(|id| bounds_now(cx, id));
    for id in folds {
        assert_eq!(tip_of(cx, id), None, "{id}");
    }

    hints_set(&view, cx, false);
    for part in ["page keys", "page key c", "page key [ ]"] {
        assert!(!drawn(cx, part), "{part}");
    }
    // The page has the bar's height, from the same top.
    let off = bounds_of(cx, "page web");
    assert_eq!(off.top(), at.top());
    assert_eq!(off.size.height, at.size.height + bar.size.height);
    assert_eq!(bounds_now(cx, "page foot").bottom(), foot.bottom());
    for (id, capped) in folds.iter().zip(&capped) {
        let plain = bounds_now(cx, id);
        assert!(
            plain.size.width < capped.size.width,
            "{id} kept its cap: {plain:?} {capped:?}"
        );
    }
    assert_eq!(tip_of(cx, "page comments").as_deref(), Some("Comments (C)"));
    assert_eq!(tip_of(cx, "page files").as_deref(), Some("Files (F)"));
    // The keys act, and the cheatsheet has each the bar named.
    view.update_in(cx, |v, window, cx| window.focus(&v.focus, cx));
    assert!(!drawn(cx, "page comment 9"));
    cx.simulate_keystrokes("c");
    assert!(drawn(cx, "page comment 9"));
    cx.simulate_keystrokes("c");
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Pages);
    sheet_lists(
        &view,
        cx,
        &[
            "c",
            "f",
            "a",
            "[ \u{b7} ]",
            "\u{2191}\u{2193}",
            "o",
            "x",
            "r",
        ],
    );

    // What the page asked to open: its two buttons say their keys.
    seen.tell(crate::webview::Event::Asked("https://example.com/a".into()));
    wait(cx, "the address asked for", |cx| drawn(cx, "page asked"));
    assert!(!drawn(cx, "page key o") && !drawn(cx, "page key x"));
    assert_eq!(
        tip_of(cx, "page asked open").as_deref(),
        Some("Open Address (O)")
    );
    assert_eq!(
        tip_of(cx, "page asked dismiss").as_deref(),
        Some("Dismiss (X)")
    );
    let plain = bounds_of(cx, "page asked dismiss");
    hints_set(&view, cx, true);
    assert!(drawn(cx, "page key o") && drawn(cx, "page key x"));
    let capped = bounds_of(cx, "page asked dismiss");
    assert!(
        plain.size.width < capped.size.width,
        "Dismiss kept its cap: {plain:?} {capped:?}"
    );
    assert_eq!(tip_of(cx, "page asked open"), None);
    hints_set(&view, cx, false);

    // A page that stopped: Reload says its key.
    seen.tell(crate::webview::Event::Stopped);
    wait(cx, "the page stopped", |cx| drawn(cx, "page stopped"));
    assert!(!drawn(cx, "page key r"));
    assert_eq!(tip_of(cx, "page reload").as_deref(), Some("Reload (R)"));
}

/// A plugin's line view with hints off: no bar under it, so its picture
/// has the bar's height, and the cheatsheet lists the view's own keys,
/// which the bar alone named. That a view that failed can be drawn again,
/// its bar's `0 retry`, is a button under the reason, which does it, where
/// this build can launch a view at all.
#[gpui::test]
fn a_line_view_draws_no_bar_with_hints_off_and_its_picture_has_the_bar_s_height(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Arrivals", &arrivals_board());
    yard.answer("Flows", &flows_board());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(
            Selected::Flow("yardr".into(), "default".into(), "".into()),
            window,
            cx,
        )
    });
    wait(cx, "the flow", |cx| drawn(cx, "flow strip default"));
    // An installed view that this build refuses to launch: the pane says
    // why, centred in what the head and the bar leave.
    let dir = tempfile::tempdir().unwrap();
    let installed = crate::plugins::tests::installed_fixture(dir.path());
    view.update(cx, |v, cx| {
        v.installed = installed;
        cx.notify();
    });
    cx.run_until_parked();
    click_on(cx, "rail stops");
    refused(&view, cx);
    // The bar names the views' tab on every system, and the key that draws
    // a failed view again only where this build can launch a view at all
    // (an Apple silicon Mac, a Linux with bubblewrap): elsewhere no key
    // does, and the bar names none.
    let launches = crate::plugins::supported().is_ok();
    assert!(drawn(cx, "line view keys") && drawn(cx, "line view key tab"));
    assert_eq!(drawn(cx, "line view key 0"), launches);
    // The button under the reason stands with the bar as without it.
    assert_eq!(drawn(cx, "line view retry"), launches);
    let (status, bar) = (
        bounds_of(cx, "line view status"),
        bounds_now(cx, "line view keys"),
    );
    assert_eq!(bar.size.height, px(agents::FOOT_HIGH));

    hints_set(&view, cx, false);
    refused(&view, cx);
    assert!(!drawn(cx, "line view keys") && !drawn(cx, "line view key tab"));
    assert!(!drawn(cx, "line view key 0"));
    let off = bounds_of(cx, "line view status");
    assert_eq!(off.size, status.size);
    // Where it can be drawn again a button under the reason says so, with
    // the bar as without it; in a body taller by the bar the two stand half
    // of it lower.
    assert_eq!(drawn(cx, "line view retry"), launches);
    let lower = status.center().y + px(agents::FOOT_HIGH / 2.);
    assert_eq!(off.center().y, lower);
    if launches {
        let retry = bounds_now(cx, "line view retry");
        assert!(retry.top() >= off.bottom(), "{retry:?} under {off:?}");
    }
    if launches {
        assert_eq!(
            tip_of(cx, "line view retry").as_deref(),
            Some("Try Again (0)")
        );
        // The button asks for the view again, as `0` does: another reason
        // standing goes, and the refusal is told afresh.
        let again = |cx: &mut VisualTestContext, press: &dyn Fn(&mut VisualTestContext)| {
            view.update(cx, |v, cx| {
                v.panel.failure = Some("It stopped.".into());
                cx.notify();
            });
            assert!(drawn(cx, "line view retry"));
            press(cx);
            wait(cx, "the view asked for again", |cx| {
                view.read_with(cx, |v, _| {
                    v.panel.failure.as_deref() == Some(crate::plugins::tests::fixture_refusal())
                })
            });
        };
        again(cx, &|cx| click_on(cx, "line view retry"));
        again(cx, &|cx| cx.simulate_keystrokes("0"));
        // A bead's drawer beside the view has the keys: the button stands
        // and does its work, and names no key that would not.
        view.update(cx, |v, cx| {
            v.drawer = Some("bead-a".into());
            cx.notify();
        });
        assert!(drawn(cx, "line view retry"));
        assert_eq!(tip_of(cx, "line view retry"), None);
        view.update(cx, |v, cx| {
            v.drawer = None;
            cx.notify();
        });
    }
    // `?` opens Lines' cheatsheet, with the view's own keys ahead of it.
    assert_eq!(
        view.read_with(cx, |v, _| v.keys_view()),
        KeysView::Timetable
    );
    let own = keys::line_view_keys(keys::MAC);
    let rows: Vec<&str> = own.iter().map(|row| row.code.as_str()).collect();
    sheet_lists(&view, cx, &rows);

    hints_set(&view, cx, true);
    refused(&view, cx);
    assert_eq!(bounds_of(cx, "line view status"), status);
    assert_eq!(bounds_now(cx, "line view keys"), bar);
    // Lines itself, with no plugin's view in the pane, lists none of them.
    click_on(cx, "rail timetable");
    assert!(!drawn(cx, "line view status"));
    cx.simulate_keystrokes("?");
    wait(cx, "the cheatsheet", |cx| {
        drawn(cx, "keys") && view.read_with(cx, |v, _| v.show_keys)
    });
    assert!(!drawn(cx, "keys row = \u{b7} -"));
}

/// A cheatsheet with more keys than the window has room for, as a card's
/// is, scrolls its rows between its title and its foot, which stay in view; where there is room the sheet is as high as they are.
#[gpui::test]
fn a_cheatsheet_longer_than_the_window_keeps_its_close_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = opened_on_the_links(&yard, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    cx.simulate_keystrokes("escape ?");
    wait(cx, "the cheatsheet", |cx| {
        drawn(cx, "keys") && view.read_with(cx, |v, _| v.show_keys)
    });
    let (card, list, esc) = (
        bounds_of(cx, "keys card"),
        bounds_now(cx, "keys list"),
        bounds_now(cx, "keys close"),
    );
    assert!(card.size.height < px(1600. - 32.), "{card:?}");

    cx.simulate_resize(gpui::size(px(1280.), px(480.)));
    let small = bounds_of(cx, "keys card");
    // It keeps clear of the window's edges.
    assert_eq!(small.size.height, px(480. - 32.));
    let (rows, last) = (bounds_now(cx, "keys list"), bounds_now(cx, "keys close"));
    // The rows give up all the height the window lacks.
    assert_eq!(last.size, esc.size);
    assert_eq!(small.bottom() - last.bottom(), card.bottom() - esc.bottom());
    assert_eq!(rows.top() - small.top(), list.top() - card.top());
    assert!(rows.bottom() < last.top(), "{rows:?} over {last:?}");
}

/// The switcher with hints off: its foot is "+ add a yard" alone, with
/// neither the line of its keys nor the "all keys" link; `?` still opens
/// its cheatsheet, which has each key the line named.
#[gpui::test]
fn the_switcher_s_foot_is_add_a_yard_alone_with_hints_off(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    click_on(cx, "yard chip");
    assert!(drawn(cx, "switcher"));
    assert!(drawn(cx, "switch hint") && drawn(cx, "keys hint switch"));
    assert!(drawn(cx, "switch add"));

    hints_set(&view, cx, false);
    assert!(drawn(cx, "switcher"));
    assert!(!drawn(cx, "switch hint") && !drawn(cx, "keys hint switch"));
    assert!(drawn(cx, "switch add"));
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Switcher);
    sheet_lists(&view, cx, &["\u{2191}\u{2193}", "enter", "esc", "+"]);
    // The list stands under the cheatsheet it opened, and esc leaves it.
    assert!(drawn(cx, "switcher"));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "switcher"));

    hints_set(&view, cx, true);
    click_on(cx, "yard chip");
    assert!(drawn(cx, "switch hint") && drawn(cx, "keys hint switch"));
}

/// The yard row with hints off: its foot loses the keys that mark notices
/// read and the "all keys" link, and keeps what it promises of mail, quiet,
/// where the line stood. `?` still opens its cheatsheet, which has the keys.
#[gpui::test]
fn the_yard_row_s_foot_keeps_when_mail_is_read_and_loses_its_keys(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserNotifications", &notices_many(2));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    view.update_in(cx, |v, window, cx| v.select(Selected::Yard, window, cx));
    wait(cx, "the yard row", |cx| {
        view.read_with(cx, |v, _| {
            v.model
                .as_ref()
                .is_some_and(|m| m.selected() == Some(&Selected::Yard))
        })
    });
    cx.run_until_parked();
    assert!(drawn(cx, "keys text yard") && drawn(cx, "keys hint yard"));
    assert!(!drawn(cx, "promise yard"));
    let keys = bounds_of(cx, "keys text yard");

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "keys text yard") && !drawn(cx, "keys hint yard"));
    assert_eq!(bounds_of(cx, "promise yard").origin, keys.origin);
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Yard);
    sheet_lists(&view, cx, &["x", "shift+x"]);

    hints_set(&view, cx, true);
    assert!(!drawn(cx, "promise yard"));
    assert_eq!(bounds_of(cx, "keys text yard"), keys);
}

/// The bead drawer with hints off: no "all keys" link at its foot, and the
/// bead reaches down to the drawer's foot.
#[gpui::test]
fn the_bead_drawer_draws_no_keys_link_with_hints_off_and_the_bead_has_its_height(
    cx: &mut TestAppContext,
) {
    let yard = Yard::start();
    a_yard_of_two_beads(&yard);
    let mail = "over in bead-a after yd-zulu";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    assert!(drawn(cx, "text 12"));
    click(cx, 12, mail, 10, 1.);
    assert_eq!(drawer_of(&view, cx), Some("bead-a".to_string()));
    assert!(drawn(cx, "keys hint drawer"));
    let bead = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.drawer_scroll.bounds())
    };
    let (drawer, on, hint) = (
        bounds_of(cx, "drawer"),
        bead(&view, cx),
        bounds_of(cx, "keys hint drawer"),
    );
    assert!(on.bottom() <= hint.top(), "{on:?} {hint:?}");

    hints_set(&view, cx, false);
    assert!(!drawn(cx, "keys hint drawer"));
    let off = bead(&view, cx);
    assert_eq!(off.top(), on.top());
    assert_eq!(off.bottom(), drawer.bottom());
    assert!(off.bottom() > hint.top(), "{off:?} {hint:?}");
    assert_eq!(drawer_of(&view, cx), Some("bead-a".to_string()));

    hints_set(&view, cx, true);
    assert_eq!(bead(&view, cx), on);
    assert!(drawn(cx, "keys hint drawer"));
}

/// The settings' "Show key hints" row: a switch that stands as the window
/// draws, a line that says where the keys are found while it is off, and
/// a link that opens the cheatsheet, which the settings have no key for.
/// A press writes the setting, absent from the file until then, and the
/// window follows at once: the settings' own foot, and the card behind
/// them.
#[gpui::test]
fn the_settings_switch_writes_the_setting_and_the_window_follows_at_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &asks_three());
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the decision", |cx| {
        to_decisions(&view, cx);
        view.read_with(cx, |v, _| {
            v.model
                .as_ref()
                .is_some_and(|m| m.selected() == Some(&Selected::Decision("bead-a".into())))
        })
    });
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    assert!(drawn(cx, "decide keys"));
    // Not chosen yet: the file holds no word of it.
    assert_eq!(settings_of(&view, cx).key_hints, None);
    let kept = std::fs::read_to_string(&file).unwrap();
    assert!(!kept.contains("key_hints"), "{kept}");

    cx.simulate_keystrokes("secondary-,");
    assert!(settings_open(&view, cx));
    // The row stands in the first section, with its switch on as the window
    // draws, and under it the row that opens the cheatsheet.
    assert!(drawn(cx, "key hints switch") && drawn(cx, "key hints switch on"));
    let (switch, sheet) = (
        bounds_of(cx, "key hints switch"),
        bounds_of(cx, "key hints sheet"),
    );
    assert!(sheet.top() >= switch.bottom(), "{sheet:?} under {switch:?}");
    click_on(cx, "settings section appearance");
    assert!(!drawn(cx, "key hints switch"));
    click_on(cx, "settings section this window");

    // Off: written at once.
    click_on(cx, "key hints switch");
    assert_eq!(settings_of(&view, cx).key_hints, Some(false));
    assert_eq!(Settings::read(&file).key_hints, Some(false));
    assert!(drawn(cx, "key hints switch off") && !drawn(cx, "key hints switch on"));
    assert!(!view.read_with(cx, |v, _| v.hints()));
    // The button opens the cheatsheet of the settings; esc shuts it, and
    // the settings stand.
    click_on(cx, "key hints sheet");
    wait(cx, "the cheatsheet", |cx| {
        drawn(cx, "keys") && view.read_with(cx, |v, _| v.show_keys)
    });
    assert_eq!(view.read_with(cx, |v, _| v.keys_view()), KeysView::Settings);
    assert!(drawn(cx, "keys row esc"));
    cx.simulate_keystrokes("escape");
    wait(cx, "the cheatsheet shut", |cx| {
        !view.read_with(cx, |v, _| v.show_keys)
    });
    assert!(settings_open(&view, cx));
    // Behind the settings the card follows: no bar, no "all keys".
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
    assert!(drawn(cx, "decide bands"));
    assert!(!drawn(cx, "decide keys") && !drawn(cx, "keys hint card"));

    // On again by the same switch: written, and the window follows.
    cx.simulate_keystrokes("secondary-,");
    assert!(drawn(cx, "key hints switch off"));
    click_on(cx, "key hints switch");
    assert_eq!(settings_of(&view, cx).key_hints, Some(true));
    assert_eq!(Settings::read(&file).key_hints, Some(true));
    assert!(drawn(cx, "key hints switch on"));
    cx.simulate_keystrokes("escape");
    assert!(drawn(cx, "decide keys") && drawn(cx, "keys hint card"));
}
