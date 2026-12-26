//! Window tests of the ledger of key bindings: every binding a person had
//! before this work is still there, and the cheatsheets name it.

use super::*;
use gpui::{KeyBinding, KeyContext, OperatingSystem, PlatformInfo, PlatformTarget};

/// Every key of the window when this was written down, at d53df2d: the keys
/// as a binding writes them (`secondary` is cmd on a Mac and ctrl elsewhere),
/// the action by its name, and the context it answers in, or none where it
/// answers in every one. A new binding stands beside them: to change a row is
/// to take a key from someone who uses it.
const LEDGER: &[(&str, &str, Option<&str>)] = &[
    // With a line to type in, or a sheet that has fields.
    ("tab", "Next", Some("Footplate")),
    ("shift-tab", "Previous", Some("Footplate")),
    ("secondary-c", "Copy", Some("Footplate")),
    ("up", "ChoiceUp", Some("Footplate")),
    ("down", "ChoiceDown", Some("Footplate")),
    ("escape", "Leave", Some("Footplate")),
    ("secondary-end", "JumpNewest", Some("Footplate")),
    ("secondary-home", "JumpOldest", Some("Footplate")),
    ("pageup", "PageUp", Some("Footplate")),
    ("pagedown", "PageDown", Some("Footplate")),
    ("alt-up", "VersionUp", Some("Footplate")),
    ("alt-down", "VersionDown", Some("Footplate")),
    // Where the window has the keys: a card, a list, the yard row.
    ("tab", "Next", Some("FootplateNoLine")),
    ("shift-tab", "Previous", Some("FootplateNoLine")),
    ("secondary-c", "Copy", Some("FootplateNoLine")),
    ("up", "ChoiceUp", Some("FootplateNoLine")),
    ("down", "ChoiceDown", Some("FootplateNoLine")),
    ("escape", "Leave", Some("FootplateNoLine")),
    ("secondary-end", "JumpNewest", Some("FootplateNoLine")),
    ("secondary-home", "JumpOldest", Some("FootplateNoLine")),
    ("pageup", "PageUp", Some("FootplateNoLine")),
    ("pagedown", "PageDown", Some("FootplateNoLine")),
    ("x", "Dismiss", Some("FootplateNoLine")),
    ("shift-x", "DismissAll", Some("FootplateNoLine")),
    ("1", "Pick1", Some("FootplateNoLine")),
    ("2", "Pick2", Some("FootplateNoLine")),
    ("3", "Pick3", Some("FootplateNoLine")),
    ("4", "Pick4", Some("FootplateNoLine")),
    ("5", "Pick5", Some("FootplateNoLine")),
    ("6", "Pick6", Some("FootplateNoLine")),
    ("7", "Pick7", Some("FootplateNoLine")),
    ("8", "Pick8", Some("FootplateNoLine")),
    ("9", "Pick9", Some("FootplateNoLine")),
    ("enter", "Decide", Some("FootplateNoLine")),
    ("secondary-enter", "Approve", Some("FootplateNoLine")),
    ("d", "Decline", Some("FootplateNoLine")),
    ("a", "AskAbout", Some("FootplateNoLine")),
    ("e", "Expand", Some("FootplateNoLine")),
    ("i", "FocusWords", Some("FootplateNoLine")),
    ("/", "FocusFilter", Some("FootplateNoLine")),
    ("?", "ShowKeys", Some("FootplateNoLine")),
    (".", "OpenMenu", Some("FootplateNoLine")),
    ("secondary-z", "TakeBack", Some("FootplateNoLine")),
    ("n", "InviteTeammate", Some("FootplateNoLine")),
    // A weighty card's number, typed back.
    ("secondary-enter", "Approve", Some("FootplateApproveField")),
    // Decide's Put aside and Answered lists.
    ("pageup", "PageUp", Some("FootplateDecideHistory")),
    ("pagedown", "PageDown", Some("FootplateDecideHistory")),
    ("escape", "Leave", Some("FootplateDecideHistory")),
    ("?", "ShowKeys", Some("FootplateDecideHistory")),
    // A conversation with cards in it, and a card with the focus.
    ("f6", "NextInline", Some("FootplateThread")),
    ("shift-f6", "PreviousInline", Some("FootplateThread")),
    ("tab", "Next", Some("FootplateInline")),
    ("shift-tab", "Previous", Some("FootplateInline")),
    ("secondary-c", "Copy", Some("FootplateInline")),
    ("up", "ChoiceUp", Some("FootplateInline")),
    ("down", "ChoiceDown", Some("FootplateInline")),
    ("escape", "Leave", Some("FootplateInline")),
    ("secondary-end", "JumpNewest", Some("FootplateInline")),
    ("secondary-home", "JumpOldest", Some("FootplateInline")),
    ("pageup", "PageUp", Some("FootplateInline")),
    ("pagedown", "PageDown", Some("FootplateInline")),
    ("1", "InlineAction::Pick(1)", Some("FootplateInline")),
    ("2", "InlineAction::Pick(2)", Some("FootplateInline")),
    ("3", "InlineAction::Pick(3)", Some("FootplateInline")),
    ("4", "InlineAction::Pick(4)", Some("FootplateInline")),
    ("i", "InlineAction::Words", Some("FootplateInline")),
    ("t", "InlineAction::Number", Some("FootplateInline")),
    ("o", "InlineAction::Open", Some("FootplateInline")),
    ("?", "ShowKeys", Some("FootplateInline")),
    ("enter", "InlineAction::Answer", Some("FootplateInline")),
    (
        "secondary-enter",
        "InlineAction::Approve",
        Some("FootplateInline"),
    ),
    // The Yard view's operator pages.
    ("tab", "Next", Some("FootplateAgents")),
    ("shift-tab", "Previous", Some("FootplateAgents")),
    ("secondary-c", "Copy", Some("FootplateAgents")),
    ("up", "ChoiceUp", Some("FootplateAgents")),
    ("down", "ChoiceDown", Some("FootplateAgents")),
    ("escape", "Leave", Some("FootplateAgents")),
    ("secondary-end", "JumpNewest", Some("FootplateAgents")),
    ("secondary-home", "JumpOldest", Some("FootplateAgents")),
    ("pageup", "PageUp", Some("FootplateAgents")),
    ("pagedown", "PageDown", Some("FootplateAgents")),
    ("space", "Pull", Some("FootplateAgents")),
    ("g", "ShowGroups", Some("FootplateAgents")),
    (".", "ShowMenu", Some("FootplateAgents")),
    ("secondary-r", "AskLimits", Some("FootplateAgents")),
    (
        "secondary-backspace",
        "RemoveSignIn",
        Some("FootplateAgents"),
    ),
    ("?", "ShowKeys", Some("FootplateAgents")),
    ("enter", "EditGroup", Some("FootplateAgents")),
    ("secondary-z", "TakeBack", Some("FootplateAgents")),
    ("n", "NewDepot", Some("FootplateAgents")),
    // The Pages sheet, and a page painted in it.
    ("tab", "Next", Some("FootplatePages")),
    ("shift-tab", "Previous", Some("FootplatePages")),
    ("secondary-c", "Copy", Some("FootplatePages")),
    ("up", "ChoiceUp", Some("FootplatePages")),
    ("down", "ChoiceDown", Some("FootplatePages")),
    ("escape", "Leave", Some("FootplatePages")),
    ("secondary-end", "JumpNewest", Some("FootplatePages")),
    ("secondary-home", "JumpOldest", Some("FootplatePages")),
    ("pageup", "PageUp", Some("FootplatePages")),
    ("pagedown", "PageDown", Some("FootplatePages")),
    ("alt-up", "VersionUp", Some("FootplatePages")),
    ("alt-down", "VersionDown", Some("FootplatePages")),
    ("[", "PageOlder", Some("FootplatePages")),
    ("]", "PageNewer", Some("FootplatePages")),
    ("c", "PageComments", Some("FootplatePages")),
    ("f", "PageFiles", Some("FootplatePages")),
    ("a", "PageCommentOn", Some("FootplatePages")),
    ("secondary-o", "PageOpenHost", Some("FootplatePages")),
    ("o", "PageOpenAsked", Some("FootplatePages")),
    ("x", "PageDismissAsked", Some("FootplatePages")),
    ("r", "PageReload", Some("FootplatePages")),
    ("?", "ShowKeys", Some("FootplatePages")),
    ("up", "ChoiceUp", Some("FootplatePageWeb")),
    ("down", "ChoiceDown", Some("FootplatePageWeb")),
    ("alt-up", "VersionUp", Some("FootplatePageWeb")),
    ("alt-down", "VersionDown", Some("FootplatePageWeb")),
    ("tab", "zed::NoAction", Some("FootplatePageWeb")),
    ("shift-tab", "zed::NoAction", Some("FootplatePageWeb")),
    ("secondary-c", "zed::NoAction", Some("FootplatePageWeb")),
    // A plugin's view in Lines.
    (
        "left",
        "line_view::PreviousWagon",
        Some("FootplateLineView"),
    ),
    ("right", "line_view::NextWagon", Some("FootplateLineView")),
    ("enter", "line_view::OpenWagon", Some("FootplateLineView")),
    ("?", "ShowKeys", Some("FootplateLineView")),
    ("=", "line_view::ZoomIn", Some("FootplateLineView")),
    ("+", "line_view::ZoomIn", Some("FootplateLineView")),
    ("-", "line_view::ZoomOut", Some("FootplateLineView")),
    ("0", "line_view::FitLine", Some("FootplateLineView")),
    (
        "shift-left",
        "line_view::PanLeft",
        Some("FootplateLineView"),
    ),
    (
        "shift-right",
        "line_view::PanRight",
        Some("FootplateLineView"),
    ),
    ("shift-up", "line_view::PanUp", Some("FootplateLineView")),
    (
        "shift-down",
        "line_view::PanDown",
        Some("FootplateLineView"),
    ),
    ("tab", "Next", Some("FootplateLineView")),
    ("shift-tab", "Previous", Some("FootplateLineView")),
    ("secondary-c", "Copy", Some("FootplateLineView")),
    ("up", "ChoiceUp", Some("FootplateLineView")),
    ("down", "ChoiceDown", Some("FootplateLineView")),
    ("escape", "Leave", Some("FootplateLineView")),
    ("secondary-end", "JumpNewest", Some("FootplateLineView")),
    ("secondary-home", "JumpOldest", Some("FootplateLineView")),
    ("pageup", "PageUp", Some("FootplateLineView")),
    ("pagedown", "PageDown", Some("FootplateLineView")),
    // The switcher.
    ("up", "ChoiceUp", Some("FootplateSwitch")),
    ("down", "ChoiceDown", Some("FootplateSwitch")),
    ("enter", "Decide", Some("FootplateSwitch")),
    ("escape", "Leave", Some("FootplateSwitch")),
    ("+", "AddYard", Some("FootplateSwitch")),
    ("=", "AddYard", Some("FootplateSwitch")),
    ("?", "ShowKeys", Some("FootplateSwitch")),
    // Anywhere.
    ("enter", "AwayDetails", None),
    ("secondary-[", "PreviousMode", None),
    ("secondary-]", "NextMode", None),
    ("secondary-y", "SwitchYards", None),
    ("secondary-1", "Yard1", None),
    ("secondary-2", "Yard2", None),
    ("secondary-3", "Yard3", None),
    ("secondary-4", "Yard4", None),
    ("secondary-5", "Yard5", None),
    ("secondary-6", "Yard6", None),
    ("secondary-7", "Yard7", None),
    ("secondary-8", "Yard8", None),
    ("secondary-9", "Yard9", None),
    ("secondary-,", "OpenSettings", None),
    ("secondary-shift-y", "OpenYard", None),
    ("secondary-shift-p", "OpenPages", None),
    ("secondary-=", "Larger", None),
    ("secondary-+", "Larger", None),
    ("secondary--", "Smaller", None),
    ("secondary-0", "UsualSize", None),
    ("secondary-shift-l", "NextLook", None),
];

/// Each view's cheatsheet, with the contexts its view's keys answer in.
const SHEETS: [(KeysView, &[&str]); 20] = [
    (KeysView::Switcher, &["FootplateSwitch"]),
    (KeysView::Finder, &["FootplateSwitchFind", "Input"]),
    (KeysView::Settings, &["Footplate"]),
    (KeysView::Agents, &["FootplateAgents"]),
    (KeysView::Pages, &["FootplatePages"]),
    (KeysView::PagesHosted, &["FootplatePages"]),
    (KeysView::PagesFallback, &["Footplate"]),
    (KeysView::Conversation, &["Footplate"]),
    (KeysView::Card, &["FootplateNoLine", "Footplate"]),
    (KeysView::Waiting, &["FootplateNoLine", "Footplate"]),
    (KeysView::Moves, &["FootplateNoLine", "Footplate"]),
    (KeysView::DecideHistory, &["FootplateDecideHistory"]),
    (KeysView::Grants, &["FootplateAgents"]),
    (KeysView::Teammates, &["FootplateAgents", "Footplate"]),
    (KeysView::Pairing, &["FootplateAgents", "Footplate"]),
    (KeysView::Phone, &["FootplateAgents", "Footplate"]),
    (KeysView::Yard, &["FootplateNoLine"]),
    (KeysView::Timetable, &["FootplateNoLine"]),
    (KeysView::Build, &["FootplateNoLine", "Footplate"]),
    (KeysView::Away, &["Footplate"]),
];

/// A binding in the ledger's words, its keys as the system has them.
pub(super) type Bound = (String, String, Option<String>);

/// What `binding` is in the ledger's words.
pub(super) fn said(binding: &KeyBinding, cx: &App) -> Bound {
    let os = cx.platform_info().os;
    let keys: Vec<String> = (binding.keystrokes().iter())
        .map(|key| key.unparse(os))
        .collect();
    let action = binding.action();
    let name = action.name();
    let name = name.strip_prefix("footplate::").unwrap_or(name);
    let name = match action.as_any().downcast_ref::<keys::InlineAction>() {
        Some(act) => format!("{name}::{act:?}"),
        None => name.to_string(),
    };
    let context = binding.predicate().map(|context| context.to_string());
    (keys.join(" "), name, context)
}

/// The keys `keys` as the system has them.
fn here(keys: &str, cx: &App) -> String {
    said(&key(keys, gpui::NoAction, None, cx), cx).0
}

/// The ledger, its keys as the system has them.
fn ledger(cx: &App) -> Vec<Bound> {
    let rows = LEDGER.iter().map(|(keys, action, context)| {
        let context = context.map(str::to_string);
        (here(keys, cx), action.to_string(), context)
    });
    rows.collect()
}

/// `held`, asked of the window's keys as a Mac has them and as the other
/// systems do, whichever of them the test runs on: `secondary` is another key
/// there, so a binding made since can stand in the place of a ledger key on
/// one of them alone.
pub(super) fn on_each_system(cx: &TestAppContext, held: impl Fn(bool, &mut App)) {
    for (mac, os) in [
        (true, OperatingSystem::Mac),
        (false, OperatingSystem::Linux),
    ] {
        let mut cx = cx.new_app();
        let target = PlatformTarget::Native;
        cx.set_platform_info(PlatformInfo { os, target });
        cx.update(|cx| {
            bind_keys(cx);
            held(mac, cx);
        });
    }
}

/// A context as a failure names it.
fn place(context: &Option<String>) -> &str {
    context.as_deref().unwrap_or("any context")
}

/// Every binding of the ledger is one the window registers: the same key has
/// the same act in the same context. One that is gone is named, with what
/// its key does there now and the keys its act has.
#[gpui::test]
fn every_binding_of_d53df2d_still_stands(cx: &mut TestAppContext) {
    on_each_system(cx, |_, cx| {
        let keymap = cx.key_bindings();
        let bound: Vec<Bound> = (keymap.borrow().bindings())
            .map(|binding| said(binding, cx))
            .collect();
        let mut gone = Vec::new();
        for row in ledger(cx).iter().filter(|row| !bound.contains(row)) {
            let (keys, action, context) = row;
            let now: Vec<&str> = (bound.iter())
                .filter(|(other, _, at)| other == keys && at == context)
                .map(|(_, act, _)| act.as_str())
                .collect();
            let moved: Vec<String> = (bound.iter())
                .filter(|(_, act, _)| act == action)
                .map(|(keys, _, at)| format!("{keys} in {}", place(at)))
                .collect();
            gone.push(format!(
                "{keys} was {action} in {}: there it is now {now:?}, and {action} is on {moved:?}",
                place(context)
            ));
        }
        assert!(gone.is_empty(), "\n{}", gone.join("\n"));
    });
}

/// No key of the ledger has another act asked before its own: a binding made
/// since, in the same context or in all of them, takes the key as surely as
/// one put in its place.
#[gpui::test]
fn no_later_act_is_asked_before_one_of_the_ledger(cx: &mut TestAppContext) {
    on_each_system(cx, |_, cx| {
        let rows = ledger(cx);
        let mut contexts: Vec<Option<&str>> = LEDGER.iter().map(|row| row.2).collect();
        contexts.dedup();
        let keymap = cx.key_bindings();
        let mut taken = Vec::new();
        for (row, (keys, _, own)) in rows.iter().zip(LEDGER) {
            let typed = key(keys, gpui::NoAction, None, cx);
            let (typed, action) = (typed.keystrokes(), &row.1);
            // One with no context answers in every one.
            for context in contexts.iter().filter(|at| own.is_none() || *at == own) {
                let stack = context.map(|context| KeyContext::parse(context).expect("a context"));
                let (answers, _) = keymap.borrow().bindings_for_input(typed, stack.as_slice());
                let before = answers.iter().map(|answer| said(answer, cx));
                let before = before.take_while(|answer| answer.1 != *action);
                for (keys, act, at) in before.filter(|answer| !rows.contains(answer)) {
                    let context = context.unwrap_or("no context");
                    let at = place(&at);
                    taken.push(format!(
                        "{keys} was {action} in {context}: {act}, bound in {at}, is asked before it"
                    ));
                }
            }
        }
        assert!(taken.is_empty(), "\n{}", taken.join("\n"));
    });
}

/// The keys a row of a cheatsheet names, as the system has them: `1–9` is
/// nine of them and `↑↓` two.
pub(super) fn named(row: &keys::Row, cx: &App) -> Vec<String> {
    let mut all = Vec::new();
    for code in row.code.split(" · ") {
        let (mut held, mut last) = (String::new(), code);
        while let Some((modifier, rest)) = last.split_once('+')
            && !modifier.is_empty()
        {
            held.extend([modifier, "-"]);
            last = rest;
        }
        let each: Vec<String> = match last.split_once('–') {
            Some((first, last)) => {
                let digit = |n: &str| n.parse::<u8>().expect("a number key");
                (digit(first)..=digit(last))
                    .map(|n| n.to_string())
                    .collect()
            }
            None if last.contains(['←', '→', '↑', '↓']) => {
                let arrows = last.chars().filter_map(|arrow| match arrow {
                    '←' => Some("left"),
                    '→' => Some("right"),
                    '↑' => Some("up"),
                    '↓' => Some("down"),
                    _ => None,
                });
                arrows.map(str::to_string).collect()
            }
            None if last == "esc" => vec!["escape".to_string()],
            None => vec![last.to_string()],
        };
        all.extend(each.iter().map(|last| here(&format!("{held}{last}"), cx)));
    }
    all
}

/// The cheatsheets and the bindings name the same keys: no sheet has a key
/// that nothing binds where its view's keys answer, and no key of the ledger
/// is on none.
#[gpui::test]
fn the_cheatsheets_name_the_keys_that_are_bound_and_no_other(cx: &mut TestAppContext) {
    on_each_system(cx, |mac, cx| {
        // The window that runs has Quit's from `main.rs`.
        cx.bind_keys([key("secondary-q", Quit, None, cx)]);
        let keymap = cx.key_bindings();
        let bound: Vec<Bound> = (keymap.borrow().bindings())
            .map(|binding| said(binding, cx))
            .collect();
        // The fields' keys, which are the kit's, and the ones that differ are
        // bound for the system the test runs on: a command's row of the other
        // system's own is asked after there.
        let stands = |row: &keys::Row| {
            let field = |at: &Option<String>| at.as_deref().is_none_or(|at| at == "Input");
            mac == keys::MAC
                || (named(row, cx).iter())
                    .all(|keys| (bound.iter()).any(|(other, _, at)| other == keys && field(at)))
        };
        // Each view's sheet, and the rows that stand ahead of a conversation's
        // with a card in it and of Lines' with a plugin's view.
        let mut sheets = vec![
            (
                "inline".to_string(),
                keys::inline_keys(mac).to_vec(),
                vec!["FootplateInline", "FootplateThread"],
            ),
            (
                "crew run".to_string(),
                keys::run_keys(mac).to_vec(),
                vec!["FootplateThread"],
            ),
            (
                "line view".to_string(),
                keys::line_view_keys(mac).to_vec(),
                vec!["FootplateLineView"],
            ),
        ];
        for (view, contexts) in SHEETS {
            for drawer in [false, true] {
                let shown = shortcuts::Shown {
                    view,
                    drawer,
                    run: false,
                    inline: false,
                    plugin: false,
                    depot: None,
                };
                // The view's own rows are asked after on either system.
                let own = keys::rows(view, drawer, mac);
                let mut rows = shortcuts::columns(shown, mac).0;
                rows.retain(|row| own.iter().any(|own| own.code == row.code) || stands(row));
                // The bead sidebar's are heard by the window itself, with no
                // binding (`the_bead_sidebar_s_keys_do_what_the_sheet_says`).
                let heard = keys::BEAD_KEYS.map(|(keys, what)| keys::row(keys, what, mac).code);
                rows.retain(|row| !heard.contains(&row.code));
                sheets.push((format!("{view:?}"), rows, contexts.to_vec()));
            }
        }
        // The other column of every sheet: what answers everywhere.
        let mut all = commands::everywhere(mac);
        all.retain(stands);
        sheets.push(("everywhere".to_string(), all, Vec::new()));
        // A view's rows of the other system may name a key that only that
        // system binds; the test asks after those there.
        if mac != keys::MAC {
            let anywhere = |keys: &String| bound.iter().any(|(other, ..)| other == keys);
            for (_, rows, _) in &mut sheets {
                rows.retain(|row| named(row, cx).iter().all(anywhere));
            }
        }
        // `+` and `=` are one key, which a sheet names once.
        let one = |keys: &str| keys.replace('+', "=");
        let mut listed = std::collections::HashSet::new();
        for (sheet, rows, contexts) in &sheets {
            for row in rows {
                for keys in named(row, cx) {
                    // The window's own, or a field's, which has the kit's.
                    let acts = bound.iter().filter(|(other, _, at)| {
                        let at = at.as_deref();
                        *other == keys
                            && at.is_none_or(|at| at == "Input" || contexts.contains(&at))
                    });
                    let acts: Vec<String> = acts.map(|(_, action, _)| action.clone()).collect();
                    assert!(
                        !acts.is_empty(),
                        "{sheet} names {keys}: nothing binds it there"
                    );
                    listed.extend(acts.into_iter().map(|action| (one(&keys), action)));
                }
            }
        }
        let unlisted: Vec<Bound> = (ledger(cx).into_iter())
            .filter(|(keys, action, _)| {
                action != "zed::NoAction" && !listed.contains(&(one(keys), action.clone()))
            })
            .collect();
        assert!(unlisted.is_empty(), "on no sheet: {unlisted:?}");
    });
}
