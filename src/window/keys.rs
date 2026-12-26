//! The window's keys: the contexts its bindings answer in, the binding
//! helper that resolves `secondary`, the one place that spells a key for a
//! person ([`spell`]), and the tables the cheatsheet names for each view.

use std::rc::Rc;

use gpui::{Action, App, KeyBinding, KeyBindingContextPredicate};

/// A binding whose keys may say `secondary`, which gpui resolves to this
/// system's (cmd on macOS, ctrl elsewhere) only in `KeyBinding::load`, from
/// the app's platform: `KeyBinding::new` refuses it.
pub(crate) fn key<A: Action>(keys: &str, action: A, context: Option<&str>, cx: &App) -> KeyBinding {
    boxed(keys, Box::new(action), context, cx)
}

/// [`key`], of an action of any kind.
pub(crate) fn boxed(
    keys: &str,
    action: Box<dyn Action>,
    context: Option<&str>,
    cx: &App,
) -> KeyBinding {
    let context = context.map(|context| {
        Rc::new(KeyBindingContextPredicate::parse(context).expect("a context footplate names"))
    });
    KeyBinding::load(keys, action, context, false, None, cx).expect("keys footplate names")
}

/// A key that came with the menus: as a binding writes it, what it asks, and
/// the context it answers in, or none where it answers in all.
pub(crate) type Extra = (&'static str, Box<dyn Action>, Option<&'static str>);

/// The keys of the commands that had none, and the Mac's own beside the ones
/// a command has everywhere. What another system does otherwise is asked of
/// `mac` alone. None is a letter without a modifier, and the fields' own
/// (⌘Z, ⌘C, ⌘X, ⌘V and ⌘A) are bound in no more contexts than they were: a
/// field must win them.
pub(crate) fn extra(mac: bool) -> Vec<Extra> {
    fn all<A: Action>(keys: &'static str, action: A) -> Extra {
        (keys, Box::new(action), None)
    }
    fn at<A: Action>(keys: &'static str, action: A, context: &'static str) -> Extra {
        (keys, Box::new(action), Some(context))
    }
    let mut extra = vec![
        all("secondary-/", super::Shortcuts),
        all("secondary-shift-a", super::AttachFiles),
        all("secondary-s", super::SavePicture),
        all("secondary-i", super::ToggleContext),
        all("secondary-k", super::GoTo),
        // A painted page keeps the keys it had.
        at("secondary-k", gpui::NoAction, PAGE_WEB_CONTEXT),
        // Not the key of Go to…, which was there first.
        all("secondary-shift-f", super::SearchYard),
        at("secondary-shift-f", gpui::NoAction, PAGE_WEB_CONTEXT),
        all("secondary-n", super::NewYard),
        at("secondary-n", gpui::NoAction, PAGE_WEB_CONTEXT),
        all("secondary-j", super::NextWaiting),
        at("secondary-j", gpui::NoAction, PAGE_WEB_CONTEXT),
        at("secondary-f", super::Find, NO_LINE_CONTEXT),
        at("secondary-f", super::Find, DECIDE_HISTORY_CONTEXT),
        at("tab", super::FocusNext, FORM_CONTEXT),
        at("shift-tab", super::FocusPrevious, FORM_CONTEXT),
        // The control of a form that has the keys takes these itself, as a
        // press of it: they are not the page's.
        at("enter", gpui::NoAction, FORM_CONTEXT),
        at("space", gpui::NoAction, FORM_CONTEXT),
    ];
    let places = [
        "alt-secondary-1",
        "alt-secondary-2",
        "alt-secondary-3",
        "alt-secondary-4",
        "alt-secondary-5",
        "alt-secondary-6",
        "alt-secondary-7",
        "alt-secondary-8",
        "alt-secondary-9",
    ];
    for (n, keys) in places.into_iter().enumerate() {
        extra.push((keys, super::commands::place(n), None));
        // A painted page keeps the keys it had.
        extra.push(at(keys, gpui::NoAction, PAGE_WEB_CONTEXT));
    }
    if mac {
        extra.extend([
            all("cmd-w", super::CloseWindow),
            all("cmd-m", super::Minimize),
            all("cmd-h", super::HideApp),
            all("alt-cmd-h", super::HideOthers),
            all("ctrl-cmd-f", super::ToggleFullScreen),
            all("ctrl-cmd-s", super::ToggleSidebar),
        ]);
        // The two ends of a scroll have these keys on a Mac; End and Home
        // stay bound beside them.
        for context in [
            super::line_view::CONTEXT,
            CONTEXT,
            NO_LINE_CONTEXT,
            AGENTS_CONTEXT,
            PAGES_CONTEXT,
            INLINE_CONTEXT,
        ] {
            extra.push(at("cmd-down", super::JumpNewest, context));
            extra.push(at("cmd-up", super::JumpOldest, context));
        }
    } else {
        extra.extend([
            all("f11", super::ToggleFullScreen),
            // The menu these systems have in place of a bar.
            all("f10", super::OpenAppMenu),
            all("ctrl-b", super::ToggleSidebar),
            // A painted page keeps this one too.
            at("ctrl-b", gpui::NoAction, PAGE_WEB_CONTEXT),
            // A field's Redo has Ctrl+Y alone from the kit.
            at("ctrl-shift-z", gpui_kit::base::input::Redo, "Input"),
        ]);
    }
    extra
}

pub(crate) const CONTEXT: &str = "Footplate";

/// The context while the cheatsheet stands over the window: its own key and
/// esc shut it, and no other is one of what it covers.
pub(crate) const KEYS_CONTEXT: &str = "FootplateKeys";

/// F6 walks the thread from its composer or a card. Only a focused
/// card itself takes the pick and approval keys.
pub(crate) const THREAD_CONTEXT: &str = "FootplateThread";
pub(crate) const INLINE_CONTEXT: &str = "FootplateInline";

/// The popover of a crew member's switch, over its conversation: Tab and the
/// arrows walk its Selects, each of which has its own keys while it is
/// focused, and Enter is Switch. The window's esc shuts it.
pub(crate) const CREW_RUN_CONTEXT: &str = "FootplateCrewRun";

/// The key of what a crew member runs on, where it may be switched.
pub(crate) const RUN_KEY: &str = "secondary-shift-m";

/// [`RUN_KEY`]'s row of the sheet.
pub(super) fn run_keys(mac: bool) -> Vec<Row> {
    vec![row(
        RUN_KEY,
        "what the crew member runs on: its model, effort and harness",
        mac,
    )]
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = footplate, no_json)]
pub(super) enum InlineAction {
    Pick(u64),
    Words,
    Number,
    Open,
    Answer,
    Approve,
}

/// Only conversations with answerable cards have these keys.
pub(super) fn inline_keys(mac: bool) -> [Row; 6] {
    [
        ("f6 · shift-f6", "the next, the previous card"),
        ("1–4 · enter", "pick on the focused card, answer it"),
        ("secondary-enter", "approve the focused run"),
        ("i · t", "type words or the card's number"),
        ("o", "open the whole card in Decide"),
        ("escape", "leave the field, then the card"),
    ]
    .map(|(keys, what)| row(keys, what, mac))
}

/// A line view's own keys, which the cheatsheet names ahead of Lines' while
/// a plugin's view stands in the pane with no bead drawer beside it: its key
/// hint bar names them, and the window may draw no bar
/// (`Footplate::hints`).
pub(super) fn line_view_keys(mac: bool) -> [Row; 5] {
    [
        ("← →", "the wagon before, after"),
        ("enter", "open the bead of the wagon they are on"),
        ("= · -", "zoom in, out"),
        ("0", "fit the line, or draw a view that failed again"),
        ("shift-← ↑ ↓ →", "pan"),
    ]
    .map(|(keys, what)| row(keys, what, mac))
}

/// Where no line is typed in: the yard row, and a decision with the window
/// focused, where a number key picks and `x` puts aside. With a
/// conversation open, with the line focused to type words in, with the
/// history's filter focused, or with the pairing pane's field focused,
/// those keys are the line's text.
pub(crate) const NO_LINE_CONTEXT: &str = "FootplateNoLine";

/// Where the number of a weighty card with no gate is typed back: its
/// approval's key approves from the field too, with what the field holds.
/// Only that key is bound here: a decline's words must not approve, and
/// no other card's field approves anything.
pub(crate) const APPROVE_FIELD_CONTEXT: &str = "FootplateApproveField";

/// Where the Yard view's operator pages stand: no field takes text there,
/// so space, `.` and Copy are the Agent Groups and Providers pages' (space
/// turns the switch of the row the keys are on, `.` opens its menu, Copy
/// copies a group's command),
/// Enter and ⌘Z an agent group's or a route's (its Edit,
/// or the Save of the one open, a route's Delete in its popover, and the
/// undo of the last change), `n` Routing's New Route…, and `g`, ⌘R and ⌘⌫ a
/// Providers row's (its groups, its limits asked again, its sign-in's
/// Remove…; ⌘⌫ on Routing a route's Delete Route…), with the keys every
/// sheet has besides. The Edit panel's fields (a group's Effort, a route's
/// conditions and New Route…'s filters) take text: with the focus in one
/// the keys are the window's usual. Connection uses `CONTEXT` because its
/// address fields take text.
pub(crate) const AGENTS_CONTEXT: &str = "FootplateAgents";

/// Where the Pages sheet draws in the proved web view, with the note box
/// unfocused: `↑` and `↓` walk its list, and `alt+↑` and `alt+↓` walk the
/// open page's versions; `[` and `]` do too. `c` and `f` open and shut the
/// comments and the version's files; `o` opens a page's requested address
/// after a second, `x` dismisses it, and `r` reloads a stopped page. With the
/// focus in the note box the keys are its text.
pub(crate) const PAGES_CONTEXT: &str = "FootplatePages";

/// Where a page painted in the Pages pane holds the keys (Linux's, after a
/// press in it): the arrows walk the list and its versions, and the window's
/// keys bound everywhere still answer; its other keys go to the page.
pub(crate) const PAGE_WEB_CONTEXT: &str = "FootplatePageWeb";

/// Where Decide shows its read-only history lists: only their own keys act
/// there, not the keys of the waiting card that remains selected underneath.
pub(crate) const DECIDE_HISTORY_CONTEXT: &str = "FootplateDecideHistory";

/// Where the switcher's list is open: the arrows move in it, Enter opens
/// the yard they are on, esc leaves it, + adds a yard, and no key is a
/// card's.
pub(crate) const SWITCH_CONTEXT: &str = "FootplateSwitch";

/// Where a form stands (a panel's fields and its buttons): Tab goes to the
/// next field and Shift+Tab to the one before, and the letters are the
/// text's.
pub(crate) const FORM_CONTEXT: &str = "FootplateForm";

/// Whether this is a Mac, which is all a key's spelling asks of the system.
/// The functions below take it as an argument, so that a test holds them to
/// both.
pub(crate) const MAC: bool = cfg!(target_os = "macos");

/// A row of the cheatsheet, or a key of a key hint bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    /// The keys in the words an element's selector has for them, which stay
    /// as they are however the keys are drawn (`cmd+shift+y`, `esc`, `d`).
    pub code: String,
    /// The keys as they are drawn ([`spell`]).
    pub keys: String,
    /// What they do.
    pub what: String,
}

/// The row of `keys`, each written as a binding writes it, several of them
/// parted by ` · ` as they are drawn.
pub(super) fn row(keys: &str, what: &str, mac: bool) -> Row {
    let each = |said: fn(&str, bool) -> String| {
        let said: Vec<String> = keys.split(" · ").map(|key| said(key, mac)).collect();
        said.join(" · ")
    };
    Row {
        code: each(code),
        keys: each(spell),
        what: what.to_string(),
    }
}

/// The modifiers a keystroke names, as it names them, and its key: what
/// follows the last of them, whatever it is, so that `secondary--` is the
/// minus sign with one held.
fn apart(keystroke: &str) -> (Vec<&str>, &str) {
    let (mut held, mut key) = (Vec::new(), keystroke);
    while let Some((modifier, rest)) = key.split_once('-')
        && ["secondary", "cmd", "ctrl", "alt", "shift"].contains(&modifier)
    {
        held.push(modifier);
        key = rest;
    }
    (held, key)
}

/// A keystroke as a selector has it.
fn code(keystroke: &str, mac: bool) -> String {
    let (mut said, key) = apart(keystroke);
    for modifier in &mut said {
        if *modifier == "secondary" {
            *modifier = if mac { "cmd" } else { "ctrl" };
        }
    }
    said.push(match key {
        "escape" => "esc",
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        "f6" => "F6",
        key => key,
    });
    said.join("+")
}

/// A keystroke as it is drawn: in the cheatsheet and a key hint bar, on a
/// button's cap, and in the brackets of what stands under the pointer. It is
/// written as a binding writes it (`secondary-shift-y`), and the system
/// spells it: a Mac puts its signs before the key with nothing between, in
/// the order its menus have them, and the others say each modifier in words
/// with a `+` after it. What no binding has, a span of keys such as `1–9` or
/// `↑↓`, stands as it is written.
pub(crate) fn spell(keystroke: &str, mac: bool) -> String {
    let (held, key) = apart(keystroke);
    let held = |modifier: &str| held.contains(&modifier);
    let mut drawn = String::new();
    for (down, sign, word) in [
        (held("ctrl") || held("secondary") && !mac, "⌃", "Ctrl+"),
        (held("alt"), "⌥", "Alt+"),
        (held("shift"), "⇧", "Shift+"),
        (held("cmd") || held("secondary") && mac, "⌘", "Super+"),
    ] {
        if down {
            drawn.push_str(if mac { sign } else { word });
        }
    }
    let named = match (key, mac) {
        ("enter", true) => "↵",
        ("backspace", true) => "⌫",
        ("escape", _) => "Esc",
        ("up", _) => "↑",
        ("down", _) => "↓",
        ("left", _) => "←",
        ("right", _) => "→",
        ("pageup", _) => "PgUp",
        ("pagedown", _) => "PgDn",
        // The other keys by their names, and a letter by itself, with the
        // first letter upper case as a keyboard has it.
        _ => {
            let mut letters = key.chars();
            drawn.extend(letters.next().into_iter().flat_map(char::to_uppercase));
            letters.as_str()
        }
    };
    drawn.push_str(named);
    drawn
}

/// A key as a sentence names it: Enter is a Mac's Return, and the others are
/// as they are drawn.
pub(crate) fn name(keystroke: &str, mac: bool) -> String {
    match (keystroke, mac) {
        ("enter", true) => "Return".to_string(),
        _ => spell(keystroke, mac),
    }
}

/// The open view, as the cheatsheet names its keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeysView {
    Switcher,
    /// The switcher's list where it has a field: its letters are text.
    Finder,
    Settings,
    /// The Yard view (the Agents view of the code), a list column of the
    /// entries it lists with the chosen one's content beside it. Its
    /// operator pages add their own keys; Connection has fields, so its
    /// key context is the window's usual one.
    Agents,
    /// The Pages sheet where its page draws in the web view: versions,
    /// foot folds and what it asked to open.
    Pages,
    /// Pages where the selected page has an edge host to open in the browser.
    PagesHosted,
    /// The Pages sheet where it keeps the browser pane it had before the
    /// web view: the arrows walk its list and versions beside the window's
    /// keys.
    PagesFallback,
    /// Work: the bead sidebar's keys, where it stands.
    Work,
    Conversation,
    Card,
    Waiting,
    /// The Lines details of a bead the yard parks for the person: the
    /// waiting card's keys, in Lines.
    Moves,
    /// Decide's read-only Put aside or Answered list, before a history card
    /// is opened.
    DecideHistory,
    Grants,
    Teammates,
    Pairing,
    /// Pair a phone while it shows "Use It From Your Phone".
    Phone,
    Yard,
    Timetable,
    /// Build, which draws no list: no row is stepped, and the yardmaster's
    /// line beside the pane is a conversation's.
    Build,
    Away,
}

/// What the cheatsheet says the key that takes an answer back does, on a
/// card and on a parked bead's: Decide's key hint bar names it on both.
const LAST_ANSWER_AGAIN: &str = "change the last answer, where it can be picked again";

/// Every key the open `view` answers to as its own, each with what it does;
/// the ones that answer everywhere are the command table's
/// (`commands::everywhere`). Each is written as its binding writes it, and drawn as `mac` spells it.
/// With the bead sidebar open, the views it stands beside name esc shutting
/// it.
pub(crate) fn rows(view: KeysView, drawer: bool, mac: bool) -> Vec<Row> {
    let mut rows: Vec<(&str, &str)> = match view {
        KeysView::Switcher => vec![
            ("↑↓", "move in the list"),
            ("enter", "open the yard they are on"),
            ("escape", "leave the list"),
            ("+", "add a yard"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Finder => vec![
            ("↑↓", "move in the list"),
            (
                "enter",
                "open the yard they are on, at the bead it was found by",
            ),
            (
                "tab · shift-tab",
                "stand the yards by the next, the previous order",
            ),
            ("escape", "leave the list"),
        ],
        KeysView::Settings => vec![("escape", "back to what was open")],
        KeysView::Agents => vec![
            ("tab · shift-tab", "the next, the previous row, then page"),
            ("↑↓", "the row before, after, on Routing and Depots"),
            ("space", "turn the row's switch on or off"),
            (
                "enter",
                "edit an agent group, a route's links or a depot, save the edit, or open a depot's stage",
            ),
            (
                "secondary-z",
                "put back what the last edit, add or delete did",
            ),
            (
                "n",
                "a new group, on Agent Groups, route, on Routing, or depot, on Depots",
            ),
            (".", "open the row's menu"),
            ("g", "a provider's groups, a route's or a stage's group"),
            ("secondary-r", "ask the providers' limits again"),
            (
                "secondary-backspace",
                "remove a sign-in, a route or a depot, after asking",
            ),
            (
                "secondary-c",
                "copy the row's command, on Agent Groups and Routing",
            ),
            ("escape", "back to what was open"),
        ],
        KeysView::Pages | KeysView::PagesHosted => {
            let mut pages = vec![
                ("↑↓", "the page before, after"),
                ("alt-up · alt-down", "the newer, older version"),
                ("[ · ]", "the version before, after"),
                ("c", "open or shut the comments"),
                ("f", "open or shut the version's words and files"),
                ("a", "list the slides or frames a comment can point at"),
                (
                    "o",
                    "open what the page asked to, in the browser, a second after it asked",
                ),
                ("x", "dismiss what the page asked to open"),
                ("r", "draw a page again that stopped or could not be read"),
                ("escape", "back to what was open"),
            ];
            if view == KeysView::PagesHosted {
                pages.push(("secondary-o", "open this page at its host in the browser"));
            }
            pages
        }
        KeysView::PagesFallback => vec![
            ("↑↓", "the page before, after"),
            ("alt-up · alt-down", "the newer, older version"),
            ("escape", "back to what was open"),
        ],
        KeysView::Work => vec![("?", "show these shortcuts")],
        KeysView::Conversation => vec![
            ("enter", "send the draft as one mail"),
            ("shift-enter", "break the line"),
            ("tab · shift-tab", "next, previous row"),
            ("pageup · pagedown", "scroll by a page"),
            ("secondary-home · secondary-end", "oldest loaded, newest"),
            ("secondary-c", "copy what is selected"),
        ],
        KeysView::Card => vec![
            ("1–9", "choose an option"),
            // In Decide the arrows open the card before and the card after
            // (`Footplate::decide_steps`): they choose on a card opened
            // from the history alone, which stands by itself.
            (
                "↑↓",
                "the card before, after, even while words are typed; on a card from the history, choose",
            ),
            ("enter", "send the pick with the line's words"),
            ("shift-enter", "break the line"),
            ("i", "type the words in"),
            ("x", "put the ask aside"),
            ("d", "decline with words"),
            ("a", "ask about this"),
            ("e", "expand to the bead whole, or fold it"),
            ("/", "in Decide, find in the history"),
            (".", "in Decide, open the card's menu"),
            ("secondary-z", LAST_ANSWER_AGAIN),
            (
                "secondary-enter",
                "approve a run ask; a weighty one after the unlock, or its number typed where no unlock is offered; one that ran out is asked for again",
            ),
            (
                "escape",
                "leave the decline, the words, the pick, then the words",
            ),
            ("tab · shift-tab", "next, previous row"),
            ("pageup · pagedown", "scroll by a page"),
            ("secondary-home · secondary-end", "oldest loaded, newest"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Waiting => vec![
            ("1–9", "pick a move"),
            // A parked bead's card stands in Decide, where the arrows open
            // the card before and the card after; under a bead's details
            // in Lines (`KeysView::Moves`) they pick a move.
            ("↑↓", "the card before, after, even while a note is typed"),
            ("enter", "make the move picked, with the note typed"),
            ("shift-enter", "break the line"),
            ("i", "type the note in"),
            ("/", "in Decide, find in the history"),
            (".", "in Decide, open the card's menu"),
            ("secondary-z", LAST_ANSWER_AGAIN),
            ("escape", "leave the line, the pick, then the note"),
            ("tab · shift-tab", "next, previous row"),
            ("pageup · pagedown", "scroll by a page"),
            ("secondary-home · secondary-end", "oldest loaded, newest"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Moves => vec![
            ("1–9", "pick a move"),
            ("↑↓", "pick, even while a note is typed"),
            ("enter", "make the move picked, with the note typed"),
            ("shift-enter", "break the line"),
            ("i", "type the note in"),
            ("escape", "leave the line, the pick, then the note"),
            ("tab · shift-tab", "next, previous row"),
            ("pageup · pagedown", "scroll by a page"),
            ("?", "show these shortcuts"),
        ],
        KeysView::DecideHistory => vec![
            ("pageup · pagedown", "scroll by a page"),
            ("escape", "back to waiting cards"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Grants => vec![
            ("tab · shift-tab", "next, previous page"),
            ("pageup · pagedown", "scroll by a page"),
            ("escape", "back to what was open"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Teammates => vec![
            ("n", "invite a teammate"),
            ("enter", "in the invite's fields, files it for review"),
            (
                "escape",
                "shut the invite, filing nothing, then back to what was open",
            ),
            ("tab · shift-tab", "next, previous page"),
            ("pageup · pagedown", "scroll by a page"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Pairing => vec![
            ("enter", "in the name, open the pairing"),
            ("tab · shift-tab", "next, previous page"),
            ("pageup · pagedown", "scroll by a page"),
            ("escape", "back to what was open"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Phone => vec![
            (
                "enter",
                "the filled button: make an account, connect, or open the page to approve on",
            ),
            (
                "escape",
                "stop a connect that waits, then back to what was open",
            ),
            ("h", "you have the account, then the app"),
            ("i", "type the phone's name in"),
            ("s", "start the yard with this computer"),
            ("tab · shift-tab", "next, previous page"),
            ("pageup · pagedown", "scroll by a page"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Yard => vec![
            ("x", "mark one notice read"),
            ("shift-x", "mark every notice read"),
            ("tab · shift-tab", "next, previous row"),
            ("pageup · pagedown", "scroll by a page"),
            ("secondary-home · secondary-end", "first notice, newest"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Timetable => vec![
            ("up · down", "in All Yards, next, previous bead"),
            ("enter", "in All Yards, open the bead"),
            (".", "in All Yards, open the bead's menu"),
            ("tab · shift-tab", "next, previous row"),
            ("pageup · pagedown", "scroll by a page"),
            ("n", "add a depot, on the yard's machine"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Build => vec![
            (
                "enter",
                "in the yardmaster's line, send the draft as one mail",
            ),
            ("shift-enter", "break the line"),
            (
                "pageup · pagedown",
                "scroll by a page, the yardmaster's conversation with its line focused",
            ),
            (
                "alt-y",
                "ask the yardmaster beside the line, or hide the chat",
            ),
            (
                "alt-s",
                "where the line is read from, or how its two sources compare",
            ),
            ("alt-f", "edit the flow's file, where a repository holds it"),
            ("escape", "leave the editor for the line's list"),
            ("?", "show these shortcuts"),
        ],
        KeysView::Away => vec![
            ("enter", "open the details, where no fields stand open"),
            ("escape", "leave the way's fields"),
        ],
    };
    // With the bead sidebar open, esc shuts it: the views whose reading
    // pane it stands beside name that key. A card's esc row says it with
    // the decline, ahead of the card's own leavings; the switcher's esc
    // leaves the list, the settings shut the drawer as they open, and
    // the away screen stands in place of the reading pane it shuts from.
    if drawer {
        // The sidebar stands beside these views alone: under any other
        // sheet its keys rest (`Footplate::inspector_keys`).
        if matches!(
            view,
            KeysView::Conversation
                | KeysView::Yard
                | KeysView::Timetable
                | KeysView::Build
                | KeysView::Work
                | KeysView::Card
                | KeysView::Waiting
        ) {
            rows.extend(BEAD_KEYS);
        }
        match view {
            KeysView::Conversation | KeysView::Yard | KeysView::Timetable | KeysView::Work => {
                rows.insert(0, ("escape", "shut the bead sidebar"));
            }
            KeysView::Build => {
                if let Some(esc) = rows.iter_mut().find(|(key, _)| *key == "escape") {
                    esc.1 = "shut the bead sidebar, then leave the editor for the line's list";
                }
            }
            KeysView::Card => {
                if let Some(esc) = rows.iter_mut().find(|(key, _)| *key == "escape") {
                    esc.1 = "leave the decline and shut the bead sidebar, then the words, the pick, then the words";
                }
            }
            KeysView::Waiting => {
                if let Some(esc) = rows.iter_mut().find(|(key, _)| *key == "escape") {
                    esc.1 = "shut the bead sidebar, then leave the line, the pick, then the note";
                }
            }
            // A bead open full width shuts the drawer, so none stands
            // beside its details.
            KeysView::Switcher
            | KeysView::Finder
            | KeysView::Settings
            | KeysView::Agents
            | KeysView::Grants
            | KeysView::Teammates
            | KeysView::Pairing
            | KeysView::Phone
            | KeysView::Pages
            | KeysView::PagesHosted
            | KeysView::PagesFallback
            | KeysView::Away
            | KeysView::Moves
            | KeysView::DecideHistory => {}
        }
    }
    rows.into_iter()
        .map(|(keys, what)| row(keys, what, mac))
        .collect()
}

/// The bead sidebar's own keys, which no binding has: the window hears them
/// before a field does (`Footplate::inspector_keys`).
pub(crate) const BEAD_KEYS: [(&str, &str); 6] = [
    (
        "alt-1 · alt-2 · alt-3",
        "the bead's description, activity or details",
    ),
    ("alt-c", "copy the bead's id"),
    ("alt-y", "ask the yardmaster about the bead"),
    ("alt-w", "watch the screen of who works the bead"),
    ("alt-t", "open the bead in the yard that has it"),
    ("alt-enter", "expand the bead, or go back to the sidebar"),
];

/// What a row's code calls the key that is cmd on a Mac and ctrl elsewhere,
/// for the tests that find a row by it.
#[cfg(test)]
pub(crate) const SECONDARY: &str = if MAC { "cmd" } else { "ctrl" };

/// [`rows`] as the tests read them: the keys in a selector's words, and what
/// they do.
#[cfg(test)]
pub(crate) fn keys_for(view: KeysView, drawer: bool) -> Vec<(String, String)> {
    let rows = rows(view, drawer, MAC).into_iter();
    rows.map(|row| (row.code, row.what)).collect()
}

/// The key that approves a run ask, which its button, its cap and Decide's
/// key hint bar name.
pub(crate) const APPROVE_KEY: &str = "secondary-enter";

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(view: KeysView) -> Vec<String> {
        keys_for(view, false)
            .into_iter()
            .map(|(key, _)| key)
            .collect()
    }

    /// Every view the cheatsheet has keys of.
    const VIEWS: [KeysView; 21] = [
        KeysView::Switcher,
        KeysView::Finder,
        KeysView::Settings,
        KeysView::Agents,
        KeysView::Pages,
        KeysView::PagesHosted,
        KeysView::PagesFallback,
        KeysView::Work,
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

    /// What the systems do otherwise is their extra keys alone: the rest are
    /// the same, in the same places, and none takes a letter or a key of the
    /// fields' from what is typed.
    #[test]
    fn the_extra_keys_differ_by_system_alone() {
        let said = |mac| {
            let rows = extra(mac).into_iter();
            rows.map(|(keys, action, context)| (keys, action.name(), context))
                .collect::<Vec<_>>()
        };
        let (mac, other) = (said(true), said(false));
        let own = |of: &[(&'static str, &'static str, Option<&'static str>)],
                   than: &[(&'static str, &'static str, Option<&'static str>)]| {
            let rows = of.iter().filter(|row| !than.contains(row));
            let mut keys: Vec<_> = rows.map(|row| row.0).collect();
            keys.dedup();
            keys
        };
        assert_eq!(
            own(&mac, &other)[..6],
            [
                "cmd-w",
                "cmd-m",
                "cmd-h",
                "alt-cmd-h",
                "ctrl-cmd-f",
                "ctrl-cmd-s"
            ]
        );
        assert_eq!(own(&mac, &other).len(), 6 + 6 * 2);
        assert_eq!(own(&other, &mac), ["f11", "f10", "ctrl-b", "ctrl-shift-z"]);
        // A painted page has Ctrl+B for itself, bound after the window's.
        let sides = (other.iter()).filter(|row| row.0 == "ctrl-b");
        let sides: Vec<_> = sides.map(|row| (row.0, row.2)).collect();
        assert_eq!(
            sides,
            [("ctrl-b", None), ("ctrl-b", Some(PAGE_WEB_CONTEXT))]
        );
        for (keys, action, context) in mac.iter().chain(&other) {
            // In a form alone Tab, Return and space are its controls'.
            let form = *context == Some(FORM_CONTEXT);
            let function = ["f10", "f11"].contains(keys);
            assert!(
                keys.contains('-') || function || form,
                "{keys} is no letter"
            );
            let field = ["z", "c", "x", "v", "a"].map(|key| format!("secondary-{key}"));
            assert!(
                context.is_some() || !field.iter().any(|field| field == keys),
                "{action} takes {keys} from a field"
            );
        }
    }

    /// A key is spelled as its system spells it: a Mac's signs in its menus'
    /// order with nothing between them, and elsewhere each modifier in words.
    #[test]
    fn a_key_is_spelled_for_its_system() {
        for (keystroke, mac, elsewhere) in [
            ("secondary-shift-y", "⇧⌘Y", "Ctrl+Shift+Y"),
            ("secondary-,", "⌘,", "Ctrl+,"),
            ("secondary-enter", "⌘↵", "Ctrl+Enter"),
            ("secondary-backspace", "⌘⌫", "Ctrl+Backspace"),
            ("secondary-z", "⌘Z", "Ctrl+Z"),
            ("secondary-1", "⌘1", "Ctrl+1"),
            ("alt-up", "⌥↑", "Alt+↑"),
            ("secondary-home", "⌘Home", "Ctrl+Home"),
            ("enter", "↵", "Enter"),
            ("escape", "Esc", "Esc"),
            ("space", "Space", "Space"),
            ("tab", "Tab", "Tab"),
            ("shift-tab", "⇧Tab", "Shift+Tab"),
            ("d", "D", "D"),
            ("?", "?", "?"),
            (".", ".", "."),
            ("f6", "F6", "F6"),
            ("pageup", "PgUp", "PgUp"),
            ("pagedown", "PgDn", "PgDn"),
            // Two of a system's own keys, and every modifier at once.
            ("ctrl-b", "⌃B", "Ctrl+B"),
            ("ctrl-alt-shift-secondary-left", "⌃⌥⇧⌘←", "Ctrl+Alt+Shift+←"),
            // The signs a keystroke is put together with are keys too.
            ("-", "-", "-"),
            ("+", "+", "+"),
            ("secondary--", "⌘-", "Ctrl+-"),
            // A span of keys stands as it is written.
            ("secondary-1–9", "⌘1–9", "Ctrl+1–9"),
            ("↑↓", "↑↓", "↑↓"),
            ("shift-← ↑ ↓ →", "⇧← ↑ ↓ →", "Shift+← ↑ ↓ →"),
        ] {
            assert_eq!(spell(keystroke, true), mac, "{keystroke} on a Mac");
            assert_eq!(spell(keystroke, false), elsewhere, "{keystroke} elsewhere");
        }
        // A Mac's own modifier, in a binding no other system has.
        assert_eq!(spell("alt-cmd-h", true), "⌥⌘H");
        assert_eq!(spell("ctrl-cmd-f", true), "⌃⌘F");
    }

    /// In a sentence Enter is a Mac's Return, and every other key is as it
    /// is drawn.
    #[test]
    fn a_sentence_names_a_key_as_its_system_does() {
        for (keystroke, mac, elsewhere) in [
            ("enter", "Return", "Enter"),
            ("escape", "Esc", "Esc"),
            ("secondary-y", "⌘Y", "Ctrl+Y"),
        ] {
            assert_eq!(name(keystroke, true), mac, "{keystroke} on a Mac");
            assert_eq!(name(keystroke, false), elsewhere, "{keystroke} elsewhere");
        }
    }

    /// What a selector calls a row's keys does not change with how they are
    /// drawn: it is what the cheatsheet drew before the keys had a speller.
    #[test]
    fn a_row_s_code_stays_as_it_was_however_its_keys_are_drawn() {
        for (keys, mac, elsewhere) in [
            ("secondary-shift-y", "cmd+shift+y", "ctrl+shift+y"),
            ("f6 · shift-f6", "F6 · shift+F6", "F6 · shift+F6"),
            ("alt-up · alt-down", "alt+↑ · alt+↓", "alt+↑ · alt+↓"),
            ("escape", "esc", "esc"),
            ("d", "d", "d"),
            (
                "secondary-= · secondary-- · secondary-0",
                "cmd+= · cmd+- · cmd+0",
                "ctrl+= · ctrl+- · ctrl+0",
            ),
        ] {
            assert_eq!(row(keys, "", true).code, mac, "{keys} on a Mac");
            assert_eq!(row(keys, "", false).code, elsewhere, "{keys} elsewhere");
        }
        let modes = row("secondary-[ · secondary-]", "the modes", true);
        assert_eq!((&*modes.keys, &*modes.what), ("⌘[ · ⌘]", "the modes"));
    }

    /// Every row of every view's cheatsheet is on both systems, in the same
    /// order and with the same words, and is drawn in the signs of the one
    /// it is on.
    #[test]
    fn a_cheatsheet_has_the_same_rows_on_every_system_in_its_own_signs() {
        for view in VIEWS {
            for drawer in [false, true] {
                let mut mac = rows(view, drawer, true);
                let mut elsewhere = rows(view, drawer, false);
                // With the rows that stand ahead of some views'.
                mac.extend(inline_keys(true).into_iter().chain(line_view_keys(true)));
                elsewhere.extend(inline_keys(false).into_iter().chain(line_view_keys(false)));
                assert_eq!(mac.len(), elsewhere.len(), "{view:?}");
                for (mac, elsewhere) in mac.iter().zip(&elsewhere) {
                    assert_eq!(mac.what, elsewhere.what, "{view:?}");
                    assert_eq!(mac.code.replace("cmd", "ctrl"), elsewhere.code);
                    for word in ["Ctrl", "Alt", "Shift", "Super", "Enter", "Backspace"] {
                        assert!(!mac.keys.contains(word), "{view:?}: {}", mac.keys);
                    }
                    for sign in ['⌃', '⌥', '⇧', '⌘', '↵', '⌫'] {
                        assert!(
                            !elsewhere.keys.contains(sign),
                            "{view:?}: {}",
                            elsewhere.keys
                        );
                    }
                }
            }
        }
    }

    /// The cheatsheet lists every key a key hint bar names for its view,
    /// so that a window that draws no bar (`Footplate::hints`) still says
    /// each of them: Decide's bar on an ask's card and on a parked bead's,
    /// the Yard view's three bars, the Pages foot's, and a line view's.
    /// `e` is left out of a parked bead's: its bar names the key, and the
    /// key does nothing there.
    #[test]
    fn the_cheatsheet_lists_every_key_a_hint_bar_names() {
        let undo = format!("{SECONDARY}+z");
        let approve = format!("{SECONDARY}+enter");
        // Decide, an ask's card: the picks, Enter, the approval, put
        // aside, decline, the cards, the scroll, the menu, the whole bead
        // and the answer taken back.
        for key in [
            "1–9",
            "enter",
            approve.as_str(),
            "x",
            "d",
            "↑↓",
            "pageup · pagedown",
            ".",
            "e",
            undo.as_str(),
        ] {
            assert!(keys(KeysView::Card).contains(&key.to_string()), "{key}");
        }
        // Decide, a parked bead's card.
        for key in ["1–9", "↑↓", "pageup · pagedown", ".", undo.as_str()] {
            assert!(keys(KeysView::Waiting).contains(&key.to_string()), "{key}");
        }
        // The arrows' row says what the bar said of them, that they open
        // the card before and the card after, and never that they choose
        // there: a row that named another act would send a person with no
        // bar to the wrong key.
        for view in [KeysView::Card, KeysView::Waiting] {
            let arrows = keys_for(view, false)
                .into_iter()
                .find(|(key, _)| key == "↑↓")
                .map(|(_, does)| does)
                .unwrap_or_default();
            assert!(arrows.starts_with("the card before, after"), "{arrows}");
        }
        // Under a bead's details in Lines they pick a move, as before.
        assert!(keys_for(KeysView::Moves, false).contains(&(
            "↑↓".to_string(),
            "pick, even while a note is typed".to_string()
        )));
        // The Yard view: Providers', Agent Groups' and Routing's bars.
        for key in [
            "tab · shift+tab",
            "space",
            ".",
            "g",
            "enter",
            "↑↓",
            "n",
            "esc",
            undo.as_str(),
        ] {
            assert!(keys(KeysView::Agents).contains(&key.to_string()), "{key}");
        }
        // Pages: the versions, the folds, and what the page asked to open.
        for key in ["[ · ]", "c", "f", "a", "o", "x", "r"] {
            assert!(keys(KeysView::Pages).contains(&key.to_string()), "{key}");
        }
        assert!(keys(KeysView::PagesHosted).contains(&format!("{SECONDARY}+o")));
        // A line view: the wagons, Enter, the zoom, the fit or the retry,
        // and the pan, ahead of Lines' own, which have its tab.
        let line = line_view_keys(MAC).map(|row| row.code);
        assert_eq!(line, ["← →", "enter", "= · -", "0", "shift+← ↑ ↓ →"]);
        assert!(keys(KeysView::Timetable).contains(&"tab · shift+tab".to_string()));
        // The switcher's foot and the yard row's.
        for key in ["↑↓", "enter", "esc", "+", "?"] {
            assert!(keys(KeysView::Switcher).contains(&key.to_string()), "{key}");
        }
        for key in ["x", "shift+x"] {
            assert!(keys(KeysView::Yard).contains(&key.to_string()), "{key}");
        }
    }
}
