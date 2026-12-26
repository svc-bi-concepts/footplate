//! Window tests of the one command table: the menu bar, the shortcuts sheet
//! and what may run when.

use super::commands::{self, Bar, Command, Id, Listed, TABLE};
use super::firstrun::SystemAct;
use super::ledger::{Bound, named, on_each_system, said};
use super::menus_at::{a_yard_of_bands, on_the_page};
use super::*;
use gpui::{Action, OwnedMenu, OwnedMenuItem};
use gpui_kit::base::input;

/// The rows whose key the menu bar's item shows: the bound action itself.
fn bound_rows(mac: bool) -> impl Iterator<Item = (&'static Command, &'static str)> {
    let numbered = |id| matches!(id, Id::Yards | Id::Places);
    (TABLE.iter())
        .filter(move |command| command.in_bar && !numbered(command.id))
        .filter(move |command| command.shown.on(mac))
        .filter_map(move |command| Some((command, command.key?.on(mac))))
}

/// The bindings of `action`, first bound first.
fn bindings_of(action: &dyn Action, cx: &App) -> Vec<Bound> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let bindings = keymap
        .bindings()
        .filter(|binding| binding.action().partial_eq(action));
    bindings.map(|binding| said(binding, cx)).collect()
}

/// The keys as the system has them, of one as the table writes it.
fn here(keys: &str, cx: &App) -> String {
    said(&key(keys, gpui::NoAction, None, cx), cx).0
}

/// Whether the command can run, and whether anything in the window hears it.
fn stands(view: &Entity<Footplate>, cx: &mut VisualTestContext, id: Id) -> (bool, bool) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, cx| {
        let heard = window.is_action_available(&*commands::action(id), cx);
        (view.read(cx).can(id, window, cx), heard)
    })
}

/// Whether the command can run, which is whether its item stands.
fn can(view: &Entity<Footplate>, cx: &mut VisualTestContext, id: Id) -> bool {
    stands(view, cx, id).0
}

fn run(view: &Entity<Footplate>, cx: &mut VisualTestContext, id: Id) {
    view.update_in(cx, |v, window, cx| v.perform(id, window, cx));
    cx.run_until_parked();
}

/// The rows of a menu as the system was given them, those of a menu inside
/// it too, each with its mark.
fn rows_of(menu: &OwnedMenu) -> Vec<(String, bool)> {
    let mut rows = Vec::new();
    for item in &menu.items {
        match item {
            OwnedMenuItem::Action { name, checked, .. } => rows.push((name.clone(), *checked)),
            OwnedMenuItem::Submenu(menu) => rows.extend(rows_of(menu)),
            OwnedMenuItem::Separator | OwnedMenuItem::SystemMenu(_) => {}
        }
    }
    rows
}

/// The menu `name` as the window last gave it.
fn menu(cx: &mut VisualTestContext, name: &str) -> Vec<(String, bool)> {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let menus = cx.get_menus().unwrap_or_default();
        let menu = menus.iter().find(|menu| menu.name.as_ref() == name);
        rows_of(menu.unwrap_or_else(|| panic!("no menu {name}")))
    })
}

fn has(rows: &[(String, bool)], name: &str) -> bool {
    rows.iter().any(|(row, _)| row == name)
}

/// The key a row has is one its action is bound to, in every context the row
/// names and no other; and on a Mac the first bound is that key, since it is
/// the one a menu's item shows.
#[gpui::test]
fn a_row_s_key_is_the_one_its_action_is_bound_to(cx: &mut TestAppContext) {
    on_each_system(cx, |mac, cx| {
        // The keys that differ are bound for the system the test runs on.
        if mac != keys::MAC {
            return;
        }
        cx.bind_keys([key("secondary-q", Quit, None, cx)]);
        for (command, keys) in bound_rows(mac) {
            let keys = here(keys, cx);
            let bound = bindings_of(&*commands::action(command.id), cx);
            // A Mac's menu shows the first one bound. Elsewhere the window's
            // own menu shows the row's, and the kit may have bound another
            // before it, as it has Ctrl+Y for Redo.
            match mac {
                true => assert_eq!(
                    bound.first().map(|row| &row.0),
                    Some(&keys),
                    "{:?}",
                    command.id
                ),
                false => assert!(
                    bound.iter().any(|row| row.0 == keys),
                    "{:?}: {keys} is not among {bound:?}",
                    command.id
                ),
            }
            let mut at: Vec<_> = (bound.iter())
                .filter(|row| row.0 == keys)
                .map(|row| row.2.clone().unwrap_or_default())
                .collect();
            // The fields' own are bound where the kit has a field or a text.
            if !(at.iter()).any(|at| at.is_empty() || at.starts_with("Footplate")) {
                continue;
            }
            let mut said: Vec<String> = command.at.iter().map(|at| at.to_string()).collect();
            if said.is_empty() {
                said.push(String::new());
            }
            at.sort();
            said.sort();
            assert_eq!(at, said, "{:?}", command.id);
        }
    });
}

/// A plain letter's item asks an action no key is bound to: AppKit would take
/// the letter, or ⌘↵, from whatever is typed in.
#[gpui::test]
fn a_twin_has_no_binding(cx: &mut TestAppContext) {
    on_each_system(cx, |_, cx| {
        for command in TABLE.iter().filter(|command| !command.in_bar) {
            let bound = bindings_of(&*commands::action(command.id), cx);
            assert!(bound.is_empty(), "{:?}: {bound:?}", command.id);
        }
    });
}

/// ⌘↵ approves on the card and in the field its number is typed back in,
/// and nowhere else, whatever menu there is.
#[gpui::test]
fn approve_fires_only_where_it_is_bound(cx: &mut TestAppContext) {
    on_each_system(cx, |_, cx| {
        let mut at: Vec<_> = (bindings_of(&Approve, cx).into_iter())
            .map(|(_, _, context)| context.unwrap_or_default())
            .collect();
        at.sort();
        assert_eq!(at, ["FootplateApproveField", "FootplateNoLine"]);
        assert!(bindings_of(&CardApprove, cx).is_empty());
    });
}

/// Every key the window binds is on a list a person can open: a view's
/// sheet, the keys of every view, or the menus; and what is on none says why.
#[gpui::test]
fn every_bound_action_is_listed_or_unlisted(cx: &mut TestAppContext) {
    const VIEWS: [KeysView; 19] = [
        KeysView::Switcher,
        KeysView::Settings,
        KeysView::Agents,
        KeysView::Pages,
        KeysView::PagesHosted,
        KeysView::PagesFallback,
        KeysView::Conversation,
        KeysView::Card,
        KeysView::Waiting,
        KeysView::Moves,
        KeysView::DecideHistory,
        KeysView::Grants,
        KeysView::Teammates,
        KeysView::Pairing,
        KeysView::Phone,
        KeysView::Yard,
        KeysView::Timetable,
        KeysView::Build,
        KeysView::Away,
    ];
    on_each_system(cx, |mac, cx| {
        if mac != keys::MAC {
            return;
        }
        let mut rows = commands::everywhere(mac);
        rows.extend(keys::inline_keys(mac));
        rows.extend(keys::run_keys(mac));
        rows.extend(keys::line_view_keys(mac));
        for view in VIEWS {
            rows.extend(keys::rows(view, false, mac));
        }
        rows.extend((TABLE.iter()).filter_map(|command| match command.listed {
            Listed::Views(_) => Some(keys::row(command.key?.on(mac), command.title, mac)),
            _ => None,
        }));
        let mut listed: Vec<String> = rows.iter().flat_map(|row| named(row, cx)).collect();
        // `+` and `=` are one key, which a list names once.
        listed.extend([here("=", cx), here("+", cx), here("secondary-=", cx)]);
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        for binding in keymap.bindings() {
            let (keys, action, _) = said(binding, cx);
            let ours = binding.action().name().starts_with("footplate::")
                || binding.action().name().starts_with("line_view::");
            let unlisted = commands::UNLISTED.iter().any(|(name, _)| *name == action);
            assert!(
                !ours || unlisted || listed.contains(&keys),
                "{action} on {keys} is on no list"
            );
        }
    });
}

/// What the window hears is what can run, in every kind of place: an item is
/// dim exactly where it would do nothing. Those the application hears stand
/// always, and the fields' own go by the field.
#[cfg(unix)]
#[gpui::test]
fn a_command_that_cannot_run_has_no_listener(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &dir.path().join("settings.json"), cx);
    let held = |cx: &mut VisualTestContext, place: &str| {
        let mut on = Vec::new();
        for command in TABLE {
            let id = command.id;
            let (can, heard) = stands(&view, cx, id);
            let app = cx.update(|_, cx| {
                // What the application hears is available with no window.
                cx.is_action_available(&*commands::action(id))
            });
            let own = matches!(
                id,
                Id::EditUndo | Id::EditRedo | Id::EditCut | Id::EditPaste | Id::EditSelectAll
            );
            match heard {
                true => assert!(can, "{place}: {id:?} is heard and cannot run"),
                false => assert!(
                    !can || app || own || id == Id::Quit,
                    "{place}: {id:?} can run and nothing hears it"
                ),
            }
            if can {
                on.push(id);
            }
        }
        on
    };
    let card = held(cx, "a run ask's card");
    assert!(card.contains(&Id::CardApprove) && card.contains(&Id::CardDecline));
    assert!(!card.contains(&Id::CardAnswer) && !card.contains(&Id::AttachFiles));
    assert!(!card.contains(&Id::PageOpenHost) && !card.contains(&Id::RemoveSignIn));

    click_on(cx, "rail chat");
    let talk = held(cx, "a conversation");
    assert!(talk.contains(&Id::AttachFiles) && talk.contains(&Id::JumpNewest));
    assert!(!talk.contains(&Id::CardApprove) && !talk.contains(&Id::Find));

    click_on(cx, "rail timetable");
    held(cx, "Lines");
    cx.simulate_keystrokes("secondary-shift-y");
    held(cx, "the Yard view");
    cx.simulate_keystrokes("secondary-shift-p");
    held(cx, "Pages");
    cx.simulate_keystrokes("secondary-y");
    held(cx, "the switcher");
    cx.simulate_keystrokes("escape");

    click_on(cx, "settings");
    let settings = held(cx, "the settings");
    assert!(settings.contains(&Id::NextMode) && settings.contains(&Id::EditCopy));
    assert!(!settings.contains(&Id::AttachFiles) && !settings.contains(&Id::JumpNewest));
}

/// The keys that had listeners of their own and are the menus' now still do
/// what they did, in the states where a row's words would have said no.
#[gpui::test]
fn every_ledger_key_still_has_its_listener(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "providers", "providers block Anthropic", cx);
    // The limits are read again with no band walked to.
    let asked = yard.asked("ProviderStatus").len();
    cx.simulate_keystrokes("secondary-r");
    wait(cx, "the limits asked again", |_| {
        yard.asked("ProviderStatus").len() > asked
    });
    // A route's delete is asked about by the key of a sign-in's.
    click_on(cx, "agents entry routing");
    wait(cx, "the routes", |cx| drawn(cx, "agents route r-2"));
    assert!(!can(&view, cx, Id::RemoveSignIn));
    cx.simulate_keystrokes("down");
    assert!(can(&view, cx, Id::RemoveSignIn));
    cx.simulate_keystrokes("secondary-backspace");
    assert!(view.read_with(cx, |v, _| v.agents_route_confirm.is_some()));
    cx.simulate_keystrokes("escape");
    // The ends of a scroll, and the next place and the one before, leave the
    // sheet as they did.
    let mode = view.read_with(cx, |v, _| v.mode());
    cx.simulate_keystrokes("secondary-]");
    assert_ne!(view.read_with(cx, |v, _| v.mode()), mode);
    cx.simulate_keystrokes("secondary-[");
    assert_eq!(view.read_with(cx, |v, _| v.mode()), mode);
}

/// The places step while the yard is reconnecting, as its rows still stand.
#[cfg(unix)]
#[gpui::test]
fn the_places_step_while_the_yard_reconnects(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    mails(&yard, &["Shall I land it?"]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    yard.stop();
    wait(cx, "that the yard reconnects", |cx| {
        view.read_with(cx, |v, _| v.reconnecting())
    });
    assert!(can(&view, cx, Id::NextMode) && can(&view, cx, Id::Places));
    let mode = view.read_with(cx, |v, _| v.mode());
    cx.simulate_keystrokes("secondary-]");
    assert_ne!(view.read_with(cx, |v, _| v.mode()), mode);
    cx.simulate_keystrokes("alt-secondary-1");
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Chat);
}

/// A twin stands only where its letter answers: with the card in view, the
/// keys the window's, and nothing over it.
#[cfg(unix)]
#[gpui::test]
fn a_twin_stands_only_where_its_key_acts(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &dir.path().join("settings.json"), cx);
    let on = [Id::CardApprove, Id::CardDecline, Id::CardPutAside];
    for id in on {
        assert!(can(&view, cx, id), "{id:?} on the card");
    }
    // While words are typed the letters are the line's: a run's card has one
    // for why it is declined.
    cx.simulate_keystrokes("d");
    cx.run_until_parked();
    assert!(line_focused(&view, cx));
    for id in on {
        assert!(!can(&view, cx, id), "{id:?} while a line has the keys");
    }
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!line_focused(&view, cx));
    assert!(can(&view, cx, Id::CardApprove));
    // Nothing is approved under what stands over the card.
    cx.simulate_keystrokes("secondary-y");
    for id in on {
        assert!(!can(&view, cx, id), "{id:?} under the switcher");
    }
    cx.simulate_keystrokes("escape");
    view.update_in(cx, |v, window, cx| {
        v.open_screen("s-1".into(), window, cx);
    });
    for id in on.into_iter().chain([Id::CardExpand, Id::CardAskAbout]) {
        assert!(!can(&view, cx, id), "{id:?} under a screen");
    }
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("secondary-,");
    for id in on.into_iter().chain([Id::CardExpand, Id::CardCopyId]) {
        assert!(!can(&view, cx, id), "{id:?} under the settings");
    }
    // One that cannot run does nothing, however it is asked.
    run(&view, cx, Id::CardApprove);
    assert!(yard.asked("ApproveAsk").is_empty());
}

/// The Card menu's Copy ID copies the bead's, and Show Whole Bead turns into
/// Show Less.
#[cfg(unix)]
#[gpui::test]
fn the_card_menu_acts_on_the_card_in_view(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &dir.path().join("settings.json"), cx);
    view.update(cx, |v, _| v.means.apple = true);
    run(&view, cx, Id::CardCopyId);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("bead-s"));
    assert!(has(&menu(cx, "Card"), "Show Whole Bead"));
    run(&view, cx, Id::CardExpand);
    assert!(has(&menu(cx, "Card"), "Show Less"));
}

/// The bar says what the window shows: the yards and the places by name, the
/// look and the hints by their marks. It is set again as they change.
#[gpui::test]
fn the_menu_bar_follows_the_window(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    mails(&yard, &["Shall I land it?"]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    view.update(cx, |v, cx| {
        v.means.apple = true;
        cx.notify();
    });
    let go = menu(cx, "Go");
    for name in ["Crew", "Decide", "Lines", "Pages", "Yard", "Newest"] {
        assert!(has(&go, name), "{name} in {go:?}");
    }
    let marked = |cx: &mut VisualTestContext| {
        let rows = menu(cx, "View").into_iter();
        rows.filter(|row| row.1)
            .map(|row| row.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(marked(cx), ["Show Key Hints", "Auto"]);
    cx.update(|_, cx| cx.dispatch_action(&LookDark));
    cx.update(|_, cx| cx.dispatch_action(&ToggleKeyHints));
    assert_eq!(marked(cx), ["Dark"]);
    // The title names the place, and the sheet over it.
    let title = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.told_title.clone())
    };
    assert!(title(cx).starts_with("Crew — "), "{}", title(cx));
    cx.simulate_keystrokes("secondary-,");
    assert!(title(cx).starts_with("Settings — "), "{}", title(cx));
}

/// What only the system does goes through the one door: Close Window hides
/// where closing hides, and closes elsewhere, as the red button does.
#[gpui::test]
fn the_system_is_asked_through_one_door(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    mails(&yard, &["Shall I land it?"]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let asked: Rc<RefCell<Vec<SystemAct>>> = Rc::default();
    let into = asked.clone();
    let hides = view.update(cx, |v, _| {
        v.means.system = Rc::new(move |act, _, _| into.borrow_mut().push(act));
        v.kept = Some("/kept/settings.json".into());
        v.closing() == settings::Closing::Hide
    });
    for id in [
        Id::HideApp,
        Id::HideOthers,
        Id::ShowAll,
        Id::Minimize,
        Id::Zoom,
        Id::BringAllToFront,
        Id::RevealSettings,
        Id::CloseWindow,
    ] {
        run(&view, cx, id);
    }
    let close = match hides {
        true => SystemAct::Hide,
        false => SystemAct::Close,
    };
    assert_eq!(
        *asked.borrow(),
        [
            SystemAct::Hide,
            SystemAct::HideOthers,
            SystemAct::ShowAll,
            SystemAct::Minimize,
            SystemAct::Zoom,
            SystemAct::BringAllToFront,
            SystemAct::Reveal("/kept/settings.json".into()),
            close,
        ]
    );
}

/// Close Window keeps the window where closing keeps it, and only there: it
/// closes where the scratchpad did not take it, as by its close button.
#[test]
fn close_window_keeps_what_closing_keeps() {
    use settings::Closing;
    let act = |closing, taken| {
        let mut stowed = false;
        let act = super::acts::close_act(closing, || {
            stowed = true;
            taken
        });
        (act, stowed)
    };
    assert_eq!(act(Closing::Keep, true), (None, true));
    assert_eq!(act(Closing::Keep, false), (Some(SystemAct::Close), true));
    assert_eq!(act(Closing::Hide, true), (Some(SystemAct::Hide), false));
    assert_eq!(act(Closing::Quit, true), (Some(SystemAct::Close), false));
}

/// The Yard menu opens each page and form from any place, and the row of a
/// group's or a route's saved change is Edit's Undo.
#[gpui::test]
fn the_yard_menu_opens_its_pages_from_anywhere(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    click_on(cx, "rail chat");
    for (id, entry) in [
        (Id::OpenRouting, YardEntry::Routing),
        (Id::OpenDepots, YardEntry::Depots),
        (Id::OpenConnection, YardEntry::Connection),
        (Id::OpenProviders, YardEntry::Providers),
        (Id::OpenGroups, YardEntry::Groups),
    ] {
        run(&view, cx, id);
        assert_eq!(
            view.read_with(cx, |v, _| (v.agents_shown(), v.yard_entry())),
            (true, entry)
        );
    }
    // Nothing is walked to: the band's rows are dim, and stand once one is.
    assert!(!can(&view, cx, Id::BandToggle) && !can(&view, cx, Id::BandEdit));
    cx.simulate_keystrokes("tab");
    assert!(can(&view, cx, Id::BandToggle) && can(&view, cx, Id::BandEdit));
    run(&view, cx, Id::BandEdit);
    assert!(view.read_with(cx, |v, _| v.agents_editing.is_some()));
    // With the panel open Enter saves, which Edit must not.
    assert!(!can(&view, cx, Id::BandEdit));
    cx.simulate_keystrokes("escape");
    // New Route opens Routing and its panel, and the open panel keeps what is
    // written in it.
    run(&view, cx, Id::YardNewRoute);
    assert!(view.read_with(cx, |v, _| v.agents_route_editing.is_some()));
    assert!(!can(&view, cx, Id::YardNewRoute));
    let undo =
        |cx: &mut VisualTestContext| cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
    assert_eq!(undo(cx), None);
    run(&view, cx, Id::OpenTeammates);
    assert_eq!(people(&view, cx), Some(Selected::Teammates));
    // A group's save is no page's of People & Access to undo.
    assert_eq!(undo(cx), None);
}

/// Edit's rows reach the field that has the keys, and Copy the text that is
/// marked where none has.
#[gpui::test]
fn the_edit_menu_reaches_the_field(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    mails(&yard, &["Shall I land it?"]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_input("words");
    assert!(can(&view, cx, Id::EditPaste) && can(&view, cx, Id::EditSelectAll));
    cx.update(|window, cx| window.dispatch_action(Box::new(input::SelectAll), cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.dispatch_action(Box::new(input::Copy), cx));
    cx.run_until_parked();
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("words"));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus, cx));
    assert!(!can(&view, cx, Id::EditPaste) && can(&view, cx, Id::EditCopy));
    assert!(!can(&view, cx, Id::EditUndo));
    // The first bar is set before there is a window, and names no yard.
    assert!(!commands::menu_bar(&Bar::first(true)).is_empty());
}

/// The question before a yard is stopped, asked from the menu over the Yard
/// view, takes the view's place: no key and no row of the band walked to
/// under it acts, and esc leaves the question alone.
#[cfg(unix)]
#[gpui::test]
fn no_band_is_acted_on_under_the_stop_question(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    cx.simulate_keystrokes("tab");
    assert!(can(&view, cx, Id::BandToggle));
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    standin::answers(&program, "down", 1, &standin::down_confirm());
    view.update(cx, |v, cx| {
        v.means = means;
        v.refresh_switch(cx);
    });
    wait(cx, "that the yard can be stopped", |cx| {
        can(&view, cx, Id::StopYard)
    });
    run(&view, cx, Id::StopYard);
    wait(cx, "the question", |cx| {
        view.read_with(cx, |v, _| v.switch_question.is_some()) && drawn(cx, "stop question")
    });
    for id in [Id::BandToggle, Id::BandEdit, Id::YardNewRoute, Id::StopYard] {
        assert!(!can(&view, cx, id), "{id:?} under the question");
    }
    cx.simulate_keystrokes("space");
    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |v, _| v.agents_editing.is_none()));
    assert!(yard.asked("PutGroupSettings").is_empty());
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.switch_question.is_none() && v.agents_shown()));
    assert!(can(&view, cx, Id::BandToggle));
}

/// Start Yard stands on the screen of a yard that is stopped as footplate
/// starts, with nothing pressed yet: the line has the focus and is not drawn.
#[cfg(unix)]
#[gpui::test]
fn start_yard_stands_on_the_away_screen(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("second/yard.sock");
    std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
    let file = dir.path().join("footplate/settings.json");
    Settings {
        yards: vec![settings::Yard::near("second", socket.to_str().unwrap())],
        open: "second".to_string(),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let env = Env {
        socket: dir.path().join("yard.sock"),
        ..Env::default()
    };
    let (view, cx) = opened_at(env, &file, cx);
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(false, false));
    standin::answers(&program, "up", 0, &json!({"up": true, "parts": []}));
    view.update(cx, |v, cx| {
        v.means = means;
        v.refresh_switch(cx);
    });
    wait(cx, "that the yard can be started", |cx| {
        can(&view, cx, Id::StartYard)
    });
    assert!(cx.update(|window, cx| view.read(cx).line.focus_handle(cx).is_focused(window)));
    assert_eq!(stands(&view, cx, Id::StartYard), (true, true));
    assert_eq!(stands(&view, cx, Id::StopYard), (false, false));
    cx.dispatch_action(StartYard);
    wait(cx, "up run", |_| {
        (standin::calls(&program).iter()).any(|call| call.starts_with("[up]"))
    });
}
