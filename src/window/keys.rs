//! The window's keys: the contexts its bindings answer in, the binding
//! helper that resolves `secondary`, and the tables the cheatsheet names for
//! each view.

use std::rc::Rc;

use gpui::{Action, App, KeyBinding, KeyBindingContextPredicate};

/// A binding whose keys may say `secondary`, which gpui resolves to this
/// system's (cmd on macOS, ctrl elsewhere) only in `KeyBinding::load`, from
/// the app's platform: `KeyBinding::new` refuses it.
pub(crate) fn key<A: Action>(keys: &str, action: A, context: Option<&str>, cx: &App) -> KeyBinding {
    let context = context.map(|context| {
        Rc::new(KeyBindingContextPredicate::parse(context).expect("a context footplate names"))
    });
    KeyBinding::load(keys, Box::new(action), context, false, None, cx)
        .expect("keys footplate names")
}

pub(crate) const CONTEXT: &str = "Footplate";

/// While the keys are a pane's (`typing.rs`): nothing is bound here, so a key
/// that is let through, as text or as an input method's own, does nothing of
/// the window's.
pub(crate) const TYPING_CONTEXT: &str = "FootplateTyping";

/// The first run, inside the window's own context: Enter is its step's
/// filled button. The code's field and a focused control have it first.
pub(crate) const SETUP_CONTEXT: &str = "FootplateSetup";

/// Where the yard runs (`welcome.rs`), which has no field: Enter is its
/// filled button, and a letter opens the details at its foot.
pub(crate) const WELCOME_CONTEXT: &str = "FootplateWelcome";

/// F6 walks the thread from its composer or a card. Only a focused
/// card itself takes the pick and approval keys.
pub(crate) const THREAD_CONTEXT: &str = "FootplateThread";
pub(crate) const INLINE_CONTEXT: &str = "FootplateInline";

/// The popover of a crew member's switch, over its conversation: Tab and the
/// arrows walk its Selects, each of which has its own keys while it is
/// focused, and Enter is Switch. The window's esc shuts it.
pub(crate) const CREW_RUN_CONTEXT: &str = "FootplateCrewRun";

/// The keys of what a crew member runs on, where it may be switched.
pub(super) fn run_keys() -> [(String, String); 2] {
    [
        (
            super::crewrun::run_key(),
            "what the member runs on: its model, effort and harness".into(),
        ),
        (
            "↑↓ · tab · enter · esc".into(),
            "in its menu and popover: move, switch, leave".into(),
        ),
    ]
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
pub(super) fn inline_keys() -> [(String, String); 6] {
    [
        ("F6 · shift+F6".into(), "the next, the previous card".into()),
        (
            "1–4 · enter".into(),
            "pick on the focused card, answer it".into(),
        ),
        (
            format!("{SECONDARY}+enter"),
            "approve the focused run".into(),
        ),
        ("i · t".into(), "type words or the card's number".into()),
        ("o".into(), "open the whole card in Decide".into()),
        (
            "esc".into(),
            "leave the field or return to the draft".into(),
        ),
    ]
}

/// Where no line is typed in: the yard row, and a decision with the window
/// focused, where a number key picks and `x` puts aside. With a
/// conversation open, with the line focused to type words in, with the
/// history's filter focused, or with the pairing pane's field focused,
/// those keys are the line's text.
pub(crate) const NO_LINE_CONTEXT: &str = "FootplateNoLine";

/// Beside the window's own context while an ask's picture stands full size
/// with others to step to: left and right step. The window holds the focus
/// then, so no line wants them for its caret.
pub(crate) const IMAGE_CONTEXT: &str = "FootplateImage";

/// Beside the window's own context while a film fills the window: space plays
/// and pauses it. The window holds the focus then too.
pub(crate) const FILM_CONTEXT: &str = "FootplateFilm";

/// Where the number of a weighty card with no gate is typed back: its
/// approval's key approves from the field too, with what the field holds.
/// Only that key is bound here: a decline's words must not approve, and
/// no other card's field approves anything.
pub(crate) const APPROVE_FIELD_CONTEXT: &str = "FootplateApproveField";

/// Where the Yard view's operator pages stand: no field takes text there,
/// so space, `.` and Copy are the Agent groups and Providers pages' (space
/// pulls the band walked to, `.` opens its menu, as on Harnesses, Copy copies
/// a group's command), Enter a harness's models, and Enter and ⌘Z an agent
/// group's or a route's (its Edit,
/// or the Save of the one open, a route's Delete in its popover, and the
/// undo of the last change), `n` Routing's New route…, and `g`, ⌘R and ⌘⌫ a
/// Providers band's (its groups, its limits asked again, its sign-in's
/// Remove…; ⌘⌫ on Routing a route's Delete route…), with the keys every
/// sheet has besides. The Edit panel's fields (a group's Effort, a route's
/// conditions and New route…'s filters) take text: with the focus in one
/// the keys are the window's usual. Connection uses `CONTEXT` because its
/// address fields take text.
pub(crate) const AGENTS_CONTEXT: &str = "FootplateAgents";

/// Where the Pages sheet draws in the proved web view, with the note box
/// unfocused: `↑` and `↓` walk its list, and `alt+↑` and `alt+↓` walk the
/// open page's versions; `[` and `]` do too. `c`, `f` and `l` open and shut
/// the comments, the version's files and the outside links; `o` opens a page's requested address
/// after a second, `x` dismisses it, and `r` reloads a stopped page. With the
/// focus in the note box the keys are its text.
pub(crate) const PAGES_CONTEXT: &str = "FootplatePages";

/// The Pages sheet's row and form controls: Enter and Space act on the
/// focused control while the rest of the Pages keys remain available.
pub(crate) const PAGE_LINKS_CONTEXT: &str = "FootplatePageLinks";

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

/// The key that is cmd on macOS and ctrl elsewhere, as the hints name it.
pub(crate) const SECONDARY: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};

/// The open view, as the cheatsheet names its keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeysView {
    Switcher,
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
    /// Pair a phone while it shows "Use it from your phone".
    Phone,
    Yard,
    Timetable,
    /// Build, which draws no list: no row is stepped, and the yardmaster's
    /// line beside the pane is a conversation's.
    Build,
    Away,
}

impl KeysView {
    /// The view in the cheatsheet's title.
    pub(crate) fn name(self) -> &'static str {
        match self {
            KeysView::Switcher => "the switcher",
            KeysView::Settings => "the settings",
            KeysView::Agents => "Config",
            KeysView::Pages => "Pages",
            KeysView::PagesHosted => "Pages",
            KeysView::PagesFallback => "Pages",
            KeysView::Conversation => "this conversation",
            KeysView::Card => "this card",
            KeysView::Waiting => "this bead to move",
            KeysView::Moves => "this bead's moves",
            KeysView::DecideHistory => "Decide history",
            KeysView::Grants => "Grants",
            KeysView::Teammates => "Teammates",
            KeysView::Pairing => "Pair a phone",
            KeysView::Phone => super::edge::PHONE_TITLE,
            KeysView::Yard => "the yard row",
            KeysView::Timetable => "Lines",
            KeysView::Build => "Build",
            KeysView::Away => "this screen",
        }
    }
}

/// Every key the open `view` answers to, each with what it does: the
/// view's own keys first, then the window's, which answer everywhere.
/// Named as the footers and docs/window.md name them. With the bead drawer
/// open, the views it stands beside name esc shutting it.
pub(crate) fn keys_for(view: KeysView, drawer: bool) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = match view {
        KeysView::Switcher => vec![
            ("↑↓".into(), "move in the list".into()),
            ("enter".into(), "opens the row they are on".into()),
            ("esc".into(), "leaves the list".into()),
            ("+".into(), "adds a yard".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::Settings => vec![("esc".into(), "back to what was open".into())],
        KeysView::Agents => vec![
            (
                "tab · shift+tab".into(),
                "the next, the previous band, then entry".into(),
            ),
            ("↑↓".into(), "the route before, after, on Routing".into()),
            ("space".into(), "pulls the band's switch".into()),
            (
                "enter".into(),
                "a harness's models; edits an agent group or a route's links, or saves the edit".into(),
            ),
            (
                format!("{SECONDARY}+z"),
                "puts back what the last edit, add or delete did".into(),
            ),
            ("n".into(), "a new route, on Routing".into()),
            (".".into(), "opens the band's menu".into()),
            ("r".into(), "the band's routes".into()),
            ("g".into(), "a provider's groups, a route's group".into()),
            (
                format!("{SECONDARY}+r"),
                "asks the providers' limits again".into(),
            ),
            (
                format!("{SECONDARY}+backspace"),
                "removes a provider's sign-in, or deletes a route, after asking".into(),
            ),
            (
                format!("{SECONDARY}+c"),
                "copies the band's command, on Agent groups and Routing".into(),
            ),
            ("esc".into(), "back to what was open".into()),
        ],
        KeysView::Pages | KeysView::PagesHosted => {
            let mut pages = vec![
                ("↑↓".into(), "the page before, after".into()),
                ("alt+↑ · alt+↓".into(), "the newer, older version".into()),
                ("[ · ]".into(), "the version before, after".into()),
                ("c".into(), "opens or shuts the comments".into()),
                ("f".into(), "opens or shuts the version's words and files".into()),
                ("l".into(), "opens or shuts the page's outside links".into()),
                (
                    "tab · shift+tab · enter · space".into(),
                    "with outside links open, move between and use their controls".into(),
                ),
                (
                    "a".into(),
                    "lists the slides or frames a comment can point at".into(),
                ),
                (
                    "o".into(),
                    "opens what the page asked to, in the browser, a second after it asked".into(),
                ),
                ("x".into(), "dismisses what the page asked to open".into()),
                ("r".into(), "draws a page that stopped again".into()),
                ("esc".into(), "back to what was open".into()),
            ];
            if view == KeysView::PagesHosted {
                pages.push((
                    format!("{SECONDARY}+o"),
                    "opens this page at its host in the browser".into(),
                ));
            }
            pages
        }
        KeysView::PagesFallback => vec![
            ("↑↓".into(), "the page before, after".into()),
            ("alt+↑ · alt+↓".into(), "the newer, older version".into()),
            (
                "tab · shift+tab · enter · space".into(),
                "with outside links open, move between and use their controls".into(),
            ),
            ("esc".into(), "back to what was open".into()),
        ],
        KeysView::Conversation => vec![
            ("enter".into(), "sends the draft as one mail".into()),
            ("shift+enter".into(), "breaks the line".into()),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            (
                format!("{SECONDARY}+home · {SECONDARY}+end"),
                "the oldest loaded, the newest".into(),
            ),
            (format!("{SECONDARY}+c"), "copies what is selected".into()),
        ],
        KeysView::Card => vec![
            ("1–9".into(), "choose an option".into()),
            ("↑↓".into(), "choose, even while words are typed".into()),
            (
                "enter".into(),
                "sends the pick with the line's words".into(),
            ),
            ("shift+enter".into(), "breaks the line".into()),
            ("i".into(), "types the words in".into()),
            ("x".into(), "puts the ask aside".into()),
            ("d".into(), "declines with words".into()),
            ("a".into(), "asks about this".into()),
            ("e".into(), "expands to the bead whole, or folds it".into()),
            (
                "/".into(),
                "in decisions, the history with its filter typed in".into(),
            ),
            (
                format!("{SECONDARY}+enter"),
                "on a run ask's card, approves it, after unlocking where the card is weighty, or after its number is typed where no unlock is offered"
                    .into(),
            ),
            (
                "esc".into(),
                "leaves the decline, the words, the pick, then the words".into(),
            ),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            (
                format!("{SECONDARY}+home · {SECONDARY}+end"),
                "the oldest loaded, the newest".into(),
            ),
            ("?".into(), "this list".into()),
        ],
        KeysView::Waiting => vec![
            ("1–9".into(), "pick a move".into()),
            ("↑↓".into(), "pick, even while a note is typed".into()),
            (
                "enter".into(),
                "makes the move picked, with the note typed".into(),
            ),
            ("shift+enter".into(), "breaks the line".into()),
            ("i".into(), "types the note in".into()),
            (
                "/".into(),
                "in decisions, the history with its filter typed in".into(),
            ),
            ("esc".into(), "leaves the line, the pick, then the note".into()),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            (
                format!("{SECONDARY}+home · {SECONDARY}+end"),
                "the oldest loaded, the newest".into(),
            ),
            ("?".into(), "this list".into()),
        ],
        KeysView::Moves => vec![
            ("1–9".into(), "pick a move".into()),
            ("↑↓".into(), "pick, even while a note is typed".into()),
            (
                "enter".into(),
                "makes the move picked, with the note typed".into(),
            ),
            ("shift+enter".into(), "breaks the line".into()),
            ("i".into(), "types the note in".into()),
            ("esc".into(), "leaves the line, the pick, then the note".into()),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::DecideHistory => vec![
            ("pageup · pagedown".into(), "scroll by a page".into()),
            ("esc".into(), "back to waiting cards".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::Grants => vec![
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::Teammates => vec![
            ("n".into(), "invites a teammate".into()),
            ("enter".into(), "in the invite's fields, files it for review".into()),
            ("esc".into(), "shuts the invite, filing nothing".into()),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::Pairing => vec![
            ("enter".into(), "in the name, opens the pairing".into()),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::Phone => vec![
            (
                "enter".into(),
                "the filled button: makes an account, connects, or opens the page to approve on"
                    .into(),
            ),
            (
                "esc".into(),
                "stops a connect that waits, then not now: the yardmaster".into(),
            ),
            ("h".into(), "you have the account, then the app".into()),
            ("i".into(), "types the phone's name in".into()),
            ("s".into(), "starts the yard with this computer".into()),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::Yard => vec![
            ("x".into(), "marks one notice read".into()),
            ("shift+x".into(), "marks every notice read".into()),
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            (
                format!("{SECONDARY}+home · {SECONDARY}+end"),
                "the first notice, the newest".into(),
            ),
            ("?".into(), "this list".into()),
        ],
        KeysView::Timetable => vec![
            (
                "tab · shift+tab".into(),
                "the next, the previous row".into(),
            ),
            ("pageup · pagedown".into(), "scroll by a page".into()),
            ("?".into(), "this list".into()),
        ],
        KeysView::Build => vec![
            ("alt+y".into(), "open or close Yardmaster chat".into()),
            ("alt+s".into(), "show or hide line source details".into()),
            (
                "alt+f".into(),
                "edits the flow's file, where a repository holds it".into(),
            ),
            (
                "enter".into(),
                "in the yardmaster's line, sends the draft as one mail".into(),
            ),
            ("shift+enter".into(), "breaks the line".into()),
            (
                "pageup · pagedown".into(),
                "scroll by a page, the yardmaster's conversation with its line focused".into(),
            ),
            ("?".into(), "this list".into()),
        ],
        KeysView::Away => vec![
            (
                "enter".into(),
                "the filled button, or what the open fields are for".into(),
            ),
            (
                "tab · shift+tab".into(),
                "the next or the previous control, before there is a yard".into(),
            ),
            (
                "d".into(),
                "opens the details, where it asks where your yard runs".into(),
            ),
            (
                "esc".into(),
                "leaves the way's fields, or goes back one screen".into(),
            ),
        ],
    };
    // With the bead drawer open, esc shuts it: the views whose reading
    // pane it stands beside name that key. A card's esc row says it with
    // the decline, ahead of the card's own leavings; the switcher's esc
    // leaves the list, the settings shut the drawer as they open, and
    // the away screen stands in place of the reading pane it shuts from.
    if drawer {
        rows.push((
            "alt+1 · alt+2 · alt+3".into(),
            "bead description, activity or details".into(),
        ));
        rows.push(("alt+c".into(), "copy the bead ID".into()));
        rows.push(("alt+y".into(), "draft a question for the yardmaster".into()));
        rows.push((
            "alt+w".into(),
            "watch the worker’s terminal when available".into(),
        ));
        rows.push((
            "alt+enter".into(),
            "expand the bead or return to the sidebar".into(),
        ));
        match view {
            KeysView::Conversation
            | KeysView::Grants
            | KeysView::Teammates
            | KeysView::Pairing
            | KeysView::Phone
            | KeysView::Yard
            | KeysView::Timetable
            | KeysView::Build => {
                rows.insert(0, ("esc".into(), "shuts the bead drawer".into()));
            }
            KeysView::Card => {
                if let Some(esc) = rows.iter_mut().find(|(key, _)| key == "esc") {
                    esc.1 = "leaves the decline and shuts the bead drawer, then the words, the pick, then the words".into();
                }
            }
            KeysView::Waiting => {
                if let Some(esc) = rows.iter_mut().find(|(key, _)| key == "esc") {
                    esc.1 = "shuts the bead drawer, then leaves the line, the pick, then the note"
                        .into();
                }
            }
            // A bead open full width shuts the drawer, so none stands
            // beside its details.
            KeysView::Switcher
            | KeysView::Settings
            | KeysView::Agents
            | KeysView::Pages
            | KeysView::PagesHosted
            | KeysView::PagesFallback
            | KeysView::Away
            | KeysView::Moves
            | KeysView::DecideHistory => {}
        }
    }
    // The window's keys, which answer in every view.
    rows.extend([
        (
            format!("{SECONDARY}+[ · {SECONDARY}+]"),
            "the modes back, forth".into(),
        ),
        (
            format!("{SECONDARY}+k"),
            "searches beads, depots, lines and crew".into(),
        ),
        (
            super::typing::typing_key(),
            "types into the pane of an open Screen, and takes the keys back".into(),
        ),
        (
            format!("{SECONDARY}+y"),
            "the yard's menu: its Config, and the yards".into(),
        ),
        (
            format!("{SECONDARY}+1–9"),
            "opens the yard at that place".into(),
        ),
        (
            format!("{SECONDARY}+,"),
            "the settings, and what was open again".into(),
        ),
        (
            format!("{SECONDARY}+shift+y"),
            "the yard's Config, and what was open again".into(),
        ),
        (
            format!("{SECONDARY}+= · {SECONDARY}+- · {SECONDARY}+0"),
            "the text larger, smaller, the usual size".into(),
        ),
        (
            format!("{SECONDARY}+shift+l"),
            "the next of auto, light, dark".into(),
        ),
    ]);
    rows
}

/// The key that approves a run ask, as its button and its keys name it.
/// Off macOS it is drawn as the control sign and the return arrow, two
/// characters as on the Mac: `ctrl+enter` widens the Approve chip by
/// eight, enough to push Decline off the card's one row at 960px.
pub(crate) const APPROVE_KEY: &str = if cfg!(target_os = "macos") {
    "\u{2318}\u{21b5}"
} else {
    "\u{2303}\u{21b5}"
};
