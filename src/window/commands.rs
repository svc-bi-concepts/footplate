//! The window's commands, in one table: each one's title, its place in the
//! menus, its key and which systems show it. The Mac's menu bar, the Dock's
//! menu and the shortcuts are read off it, and nothing else in the tree
//! states a command's title or key but the views' own keys in `keys.rs`.
//! What a command does, and when it can, is `acts.rs`'s.

use gpui::{Action, Menu, MenuItem, OsAction, SharedString, SystemMenuType};
use gpui_kit::base::input;

use super::keys::{self, KeysView};
use super::keys::{AGENTS_CONTEXT, CONTEXT, DECIDE_HISTORY_CONTEXT, INLINE_CONTEXT};
use super::keys::{NO_LINE_CONTEXT, PAGES_CONTEXT};
use super::{line_view, ui};
use crate::model::FlowView;
use crate::theme::Look;

/// The commands by the names of their actions, and the action a menu's item
/// asks for each: the bound one, or the twin no key is bound to.
macro_rules! ids {
    ($($id:ident),* $(,)?) => {
        /// A command of the table, by its action's name. Edit's are the
        /// actions of the kit's fields, and the yards and the rail's places
        /// each stand for their nine.
        // Copy ID's action ends as the enum is named, and says what it does.
        #[allow(clippy::enum_variant_names)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub(crate) enum Id {
            $($id,)*
            EditUndo,
            EditRedo,
            EditCut,
            EditCopy,
            EditPaste,
            EditSelectAll,
            Yards,
            Places,
        }

        /// What a menu's item asks: the bound action, or the twin of one
        /// whose key the item must not take. The yards' and the places' are
        /// the first one's ([`yard`], [`place`]).
        pub(crate) fn action(id: Id) -> Box<dyn Action> {
            match id {
                $(Id::$id => Box::new(super::$id),)*
                Id::EditUndo => Box::new(input::Undo),
                Id::EditRedo => Box::new(input::Redo),
                Id::EditCut => Box::new(input::Cut),
                Id::EditCopy => Box::new(input::Copy),
                Id::EditPaste => Box::new(input::Paste),
                Id::EditSelectAll => Box::new(input::SelectAll),
                Id::Yards => yard(0),
                Id::Places => place(0),
            }
        }
    };
}

ids! {
    OpenAbout, OpenSettings, HideApp, HideOthers, ShowAll, Quit,
    NewYard, MakeLine, RenameLine, DeleteLine, AttachFiles, ToggleVoice, SavePicture, PageOpenHost, RevealSettings, CloseWindow,
    Find,
    ShowFlowList, ShowFlowBoard, ShowFlowBuild, ToggleSidebar, ToggleContext, ShowScreen, ToggleKeyHints,
    LookAuto, LookLight, LookDark, NextLook, Larger, Smaller, UsualSize,
    ViewZoomIn, ViewZoomOut, ViewFit, ReloadPage, ToggleFullScreen,
    OpenWork, OpenPages, OpenYard, PreviousMode, NextMode, JumpNewest, JumpOldest, SwitchYards, NextWaiting, GoTo, SearchYard,
    StartYard, StopYard, OpenProviders, OpenGroups, OpenRouting, OpenAgentsYou,
    OpenTeammates, OpenGrants, OpenPairing, OpenDepots, OpenConnection, OpenTelemetry,
    OpenStartAtLogin, YardInvite, YardNewGroup, YardNewRoute, YardNewDepot, BandToggle, BandEdit, BandShowGroups, AskLimits, RemoveSignIn,
    NoticeRead, NoticeReadAll,
    CardAnswer, CardApprove, CardAskAbout, CardPutAside, CardDecline, CardChangeLast,
    CardExpand, CardNote, CardCopyId,
    Minimize, Zoom, BringAllToFront,
    Shortcuts, OpenManual, SendFeedback,
    OpenAppMenu,
}

/// How many yards, and how many of the rail's places, have a number key.
pub(crate) const NUMBERED: usize = 9;

/// What opens the yard at place `n` of the list, counted from nought.
pub(crate) fn yard(n: usize) -> Box<dyn Action> {
    match n {
        0 => Box::new(super::Yard1),
        1 => Box::new(super::Yard2),
        2 => Box::new(super::Yard3),
        3 => Box::new(super::Yard4),
        4 => Box::new(super::Yard5),
        5 => Box::new(super::Yard6),
        6 => Box::new(super::Yard7),
        7 => Box::new(super::Yard8),
        _ => Box::new(super::Yard9),
    }
}

/// What opens the rail's tile at place `n`, counted from nought.
pub(crate) fn place(n: usize) -> Box<dyn Action> {
    match n {
        0 => Box::new(super::Place1),
        1 => Box::new(super::Place2),
        2 => Box::new(super::Place3),
        3 => Box::new(super::Place4),
        4 => Box::new(super::Place5),
        5 => Box::new(super::Place6),
        6 => Box::new(super::Place7),
        7 => Box::new(super::Place8),
        _ => Box::new(super::Place9),
    }
}

/// A command's key as gpui writes it, on a Mac and on the other systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub mac: &'static str,
    pub other: &'static str,
}

impl Key {
    /// The key of the system.
    pub(crate) const fn on(self, mac: bool) -> &'static str {
        if mac { self.mac } else { self.other }
    }
}

/// The systems that show a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Everywhere,
    /// The Mac's alone: what its application menu and its windows have.
    Mac,
    /// The other systems' alone: what opens the menu they have for a bar.
    Others,
}

impl Shown {
    pub(crate) fn on(self, mac: bool) -> bool {
        match self {
            Shown::Everywhere => true,
            Shown::Mac => mac,
            Shown::Others => !mac,
        }
    }
}

/// Where the shortcuts list a command's key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Listed {
    /// With the keys that answer in every view.
    Everywhere,
    /// With the keys of these views.
    Views(&'static [KeysView]),
    /// Nowhere of its own: it has no key, or `keys::rows` lists the key.
    No,
}

/// The menus in the order they stand, and the one inside View.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuName {
    App,
    File,
    Edit,
    View,
    Appearance,
    Go,
    Yard,
    Card,
    Window,
    Help,
}

impl MenuName {
    const BAR: [MenuName; 9] = [
        MenuName::App,
        MenuName::File,
        MenuName::Edit,
        MenuName::View,
        MenuName::Go,
        MenuName::Yard,
        MenuName::Card,
        MenuName::Window,
        MenuName::Help,
    ];

    /// The menu's name. AppKit knows the Window and the Help menu by theirs:
    /// it lists the windows in the one and puts its search in the other.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            MenuName::App => crate::NAME,
            MenuName::File => "File",
            MenuName::Edit => "Edit",
            MenuName::View => "View",
            MenuName::Appearance => "Appearance",
            MenuName::Go => "Go",
            MenuName::Yard => "Yard",
            MenuName::Card => "Card",
            MenuName::Window => "Window",
            MenuName::Help => "Help",
        }
    }
}

/// One command.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Command {
    pub id: Id,
    /// Its title, or the first of two where what it does follows the state
    /// ([`title`]).
    pub title: &'static str,
    pub menu: MenuName,
    /// Between two groups of a menu stands a separator.
    pub group: u8,
    /// The key the shortcuts and the tooltips show.
    pub key: Option<Key>,
    /// Whether the menu bar's item asks the bound action itself, and so
    /// shows its key. A plain letter's item asks a twin no key is bound to:
    /// AppKit would take the letter from whatever is typed in.
    pub in_bar: bool,
    pub shown: Shown,
    /// Which column of the shortcuts lists its key.
    pub listed: Listed,
    /// The root's key contexts its key answers in ([`super::Footplate::key_context`]),
    /// none for one that answers in all: the menu's item stands in no other,
    /// so that it does nothing where its key would not.
    pub at: &'static [&'static str],
}

impl Command {
    const fn on(mut self, menu: MenuName, group: u8) -> Command {
        self.menu = menu;
        self.group = group;
        self
    }

    /// Its key on every system, bound in every context.
    const fn key(self, key: &'static str) -> Command {
        self.keys(key, key)
    }

    /// Its key on a Mac and on the other systems, where they differ.
    const fn keys(mut self, mac: &'static str, other: &'static str) -> Command {
        self.key = Some(Key { mac, other });
        self.listed = Listed::Everywhere;
        self
    }

    /// Its key, which the menu bar's item does not show ([`Command::in_bar`]).
    const fn twin(mut self, key: &'static str) -> Command {
        self.key = Some(Key {
            mac: key,
            other: key,
        });
        self.in_bar = false;
        self
    }

    /// Where its key answers; the views' own rows list such a key.
    const fn at(mut self, contexts: &'static [&'static str]) -> Command {
        self.at = contexts;
        self.listed = Listed::No;
        self
    }

    const fn views(mut self, views: &'static [KeysView]) -> Command {
        self.listed = Listed::Views(views);
        self
    }

    const fn mac(mut self) -> Command {
        self.shown = Shown::Mac;
        self
    }

    const fn others(mut self) -> Command {
        self.shown = Shown::Others;
        self
    }
}

const fn row(id: Id, title: &'static str) -> Command {
    Command {
        id,
        title,
        menu: MenuName::App,
        group: 0,
        key: None,
        in_bar: true,
        shown: Shown::Everywhere,
        listed: Listed::No,
        at: &[],
    }
}

/// Where the jump keys answer: every context but the switcher's, a history
/// list's and a painted page's.
const JUMPS: &[&str] = &[
    line_view::CONTEXT,
    CONTEXT,
    NO_LINE_CONTEXT,
    AGENTS_CONTEXT,
    PAGES_CONTEXT,
    INLINE_CONTEXT,
];

/// The views with something to jump in.
const SCROLLS: &[KeysView] = &[
    KeysView::Conversation,
    KeysView::Card,
    KeysView::Waiting,
    KeysView::Yard,
    KeysView::Timetable,
];

/// Every command, in the order of the menus: a row to a line. A command
/// stands here once its act exists: who makes the act adds its row, its key
/// (`keys::extra`) and its arms in `acts.rs`.
#[rustfmt::skip]
pub(crate) const TABLE: &[Command] = {
    use Id::*;
    use MenuName::*;
    const HERE: &[&str] = &[NO_LINE_CONTEXT];
    const BANDS: &[&str] = &[AGENTS_CONTEXT];
    const PAGE: &[&str] = &[PAGES_CONTEXT];
    const FIGURE: &[&str] = &[line_view::CONTEXT];
    &[
        row(OpenAbout, "About footplate").on(App, 0),
        row(OpenSettings, "Settings…").on(App, 1).key("secondary-,"),
        row(HideApp, "Hide footplate").on(App, 2).key("cmd-h").mac(),
        row(HideOthers, "Hide Others").on(App, 2).key("alt-cmd-h").mac(),
        row(ShowAll, "Show All").on(App, 2).mac(),
        row(Quit, "Quit footplate").on(App, 3).key("secondary-q"),
        row(OpenAppMenu, "Menu").on(App, 3).key("f10").others(),

        row(NewYard, "Add Yard…").on(File, 0).key("secondary-n"),
        row(MakeLine, "New Line…").on(File, 0),
        row(RenameLine, "Rename Line…").on(File, 0),
        row(DeleteLine, "Delete Line").on(File, 0),
        row(AttachFiles, "Attach Files…").on(File, 1).key("secondary-shift-a"),
        row(ToggleVoice, "Start Voice").on(File, 1),
        row(SavePicture, "Save Image").on(File, 2).key("secondary-s"),
        row(PageOpenHost, "Open Page in Browser").on(File, 2).key("secondary-o").at(PAGE),
        row(RevealSettings, "Show Settings File in Finder").on(File, 3),
        row(CloseWindow, "Close Window").on(File, 4).key("cmd-w").mac(),

        row(EditUndo, "Undo").on(Edit, 0).key("secondary-z"),
        row(EditRedo, "Redo").on(Edit, 0).key("secondary-shift-z"),
        row(EditCut, "Cut").on(Edit, 1).key("secondary-x"),
        row(EditCopy, "Copy").on(Edit, 1).key("secondary-c"),
        row(EditPaste, "Paste").on(Edit, 1).key("secondary-v"),
        row(EditSelectAll, "Select All").on(Edit, 1).key("secondary-a"),
        row(Find, "Find…").on(Edit, 2).key("secondary-f").at(&[NO_LINE_CONTEXT, DECIDE_HISTORY_CONTEXT])
            .views(&[KeysView::Card, KeysView::Waiting, KeysView::DecideHistory]),

        row(ShowFlowList, "List").on(View, 0),
        row(ShowFlowBoard, "Board").on(View, 0),
        row(ShowFlowBuild, "Build").on(View, 0),
        row(ToggleSidebar, "Hide Sidebar").on(View, 1).keys("ctrl-cmd-s", "ctrl-b"),
        row(ToggleContext, "Show Context").on(View, 1).key("secondary-i"),
        row(ShowScreen, "Show Screen").on(View, 1),
        row(ToggleKeyHints, "Show Key Hints").on(View, 1),
        row(LookAuto, "Auto").on(Appearance, 0),
        row(LookLight, "Light").on(Appearance, 0),
        row(LookDark, "Dark").on(Appearance, 0),
        row(NextLook, "Next Appearance").on(Appearance, 1).key("secondary-shift-l"),
        row(Larger, "Make Text Bigger").on(View, 2).key("secondary-+"),
        row(Smaller, "Make Text Smaller").on(View, 2).key("secondary--"),
        row(UsualSize, "Actual Size").on(View, 2).key("secondary-0"),
        row(ViewZoomIn, "Zoom In").on(View, 3).twin("=").at(FIGURE),
        row(ViewZoomOut, "Zoom Out").on(View, 3).twin("-").at(FIGURE),
        row(ViewFit, "Zoom to Fit").on(View, 3).twin("0").at(FIGURE),
        row(ReloadPage, "Reload Page").on(View, 4).twin("r").at(PAGE),
        row(ToggleFullScreen, "Enter Full Screen").on(View, 5).keys("ctrl-cmd-f", "f11"),

        row(GoTo, "Go to…").on(Go, 0).key("secondary-k"),
        row(SearchYard, "Search Yard…").on(Go, 0).key("secondary-shift-f"),
        row(Places, "Each View").on(Go, 1).key("alt-secondary-1–9"),
        row(OpenWork, "Work").on(Go, 1),
        row(OpenPages, "Pages").on(Go, 1).key("secondary-shift-p"),
        row(OpenYard, "Yard").on(Go, 1).key("secondary-shift-y"),
        row(PreviousMode, "Previous View").on(Go, 2).key("secondary-["),
        row(NextMode, "Next View").on(Go, 2).key("secondary-]"),
        row(JumpNewest, "Newest").on(Go, 3).keys("cmd-down", "secondary-end").at(JUMPS).views(SCROLLS),
        row(JumpOldest, "Oldest").on(Go, 3).keys("cmd-up", "secondary-home").at(JUMPS).views(SCROLLS),
        row(SwitchYards, "Switch Yard…").on(Go, 4).key("secondary-y"),
        row(Yards, "Each Yard").on(Go, 4).key("secondary-1–9"),
        row(NextWaiting, "Next Yard That Waits").on(Go, 4).key("secondary-j"),

        row(StartYard, "Start Yard").on(Yard, 0),
        row(StopYard, "Stop Yard…").on(Yard, 0),
        row(OpenProviders, "Providers").on(Yard, 1),
        row(OpenGroups, "Agent Groups").on(Yard, 1),
        row(OpenRouting, "Routing").on(Yard, 1),
        row(OpenAgentsYou, "Agents & You").on(Yard, 1),
        row(OpenTeammates, "Teammates").on(Yard, 2),
        row(OpenGrants, "Grants").on(Yard, 2),
        row(OpenPairing, "Pair a Phone").on(Yard, 2),
        row(OpenDepots, "Depots").on(Yard, 3),
        row(OpenConnection, "Connection").on(Yard, 3),
        row(OpenTelemetry, "Telemetry").on(Yard, 3),
        row(OpenStartAtLogin, "Start at Login").on(Yard, 3),
        row(YardInvite, "Invite Teammate…").on(Yard, 4).twin("n"),
        row(YardNewGroup, "New Group…").on(Yard, 4).twin("n"),
        row(YardNewRoute, "New Route…").on(Yard, 4).twin("n"),
        row(YardNewDepot, "Add Depot…").on(Yard, 4).twin("n"),
        row(BandToggle, "Turn On or Off").on(Yard, 5).twin("space").at(BANDS),
        row(BandEdit, "Edit…").on(Yard, 5).twin("enter").at(BANDS),
        row(BandShowGroups, "Show Groups").on(Yard, 5).twin("g").at(BANDS),
        row(AskLimits, "Refresh Limits").on(Yard, 5).key("secondary-r").at(BANDS),
        row(RemoveSignIn, "Remove Sign-In…").on(Yard, 5).key("secondary-backspace").at(BANDS),
        row(NoticeRead, "Mark Notice Read").on(Yard, 6).twin("x").at(HERE),
        row(NoticeReadAll, "Mark All Notices Read").on(Yard, 6).twin("shift-x").at(HERE),

        row(CardAnswer, "Answer").on(Card, 0).twin("enter").at(HERE),
        row(CardApprove, "Approve").on(Card, 0).twin("secondary-enter").at(HERE),
        row(CardAskAbout, "Ask About This").on(Card, 1).twin("a"),
        row(CardPutAside, "Put Aside").on(Card, 1).twin("x").at(HERE),
        row(CardDecline, "Decline…").on(Card, 1).twin("d").at(HERE),
        row(CardChangeLast, "Change Last Answer…").on(Card, 2).twin("secondary-z"),
        row(CardExpand, "Show Whole Bead").on(Card, 3).twin("e"),
        row(CardNote, "Add a Note").on(Card, 3).twin("i"),
        row(CardCopyId, "Copy ID").on(Card, 3),

        row(Minimize, "Minimize").on(Window, 0).key("cmd-m").mac(),
        row(Zoom, "Zoom").on(Window, 0).mac(),
        row(BringAllToFront, "Bring All to Front").on(Window, 1).mac(),

        row(Shortcuts, "Keyboard Shortcuts").on(Help, 0).key("secondary-/"),
        row(OpenManual, "footplate Manual").on(Help, 0),
        row(SendFeedback, "Send Feedback…").on(Help, 1),
    ]
};

/// The command `id`.
pub(crate) fn command(id: Id) -> &'static Command {
    (TABLE.iter())
        .find(|command| command.id == id)
        .expect("every command has its row")
}

/// The manual's address: none is published yet, and Help has no row for one.
pub(crate) static MANUAL: &str = "";

/// The bound actions no list of keys names, and why.
#[cfg(test)]
pub(crate) const UNLISTED: &[(&str, &str)] = &[
    ("AwayDetails", "the away screen's own sheet lists Enter"),
    ("FocusNext", "Tab in a form, as in every form"),
    ("FocusPrevious", "Shift+Tab in a form, as in every form"),
    (
        "NoAction",
        "leaves a painted page, and a form's control, the keys it had",
    ),
];

/// What the menus are drawn from. It holds what a person's own act changes,
/// and nothing that comes and goes with the yard: a menu held open would
/// close as the bar is set again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bar {
    pub mac: bool,
    /// The yards by name, in the order of the list.
    pub yards: Vec<String>,
    /// The rail's places by their labels, from the top.
    pub places: Vec<String>,
    pub look: Look,
    pub key_hints: bool,
    /// The person hid the list column.
    pub sidebar_hidden: bool,
    pub context_shown: bool,
    pub fullscreen: bool,
    /// A voice session stands.
    pub voice: bool,
    /// The view of the flow that is open.
    pub flow_view: Option<FlowView>,
    /// The Yard view shows Routing: its rows name a route.
    pub routing: bool,
    /// Routing shows a depot, whose rows open their stage in Lines.
    pub routing_depot: bool,
    /// The Yard view shows its depots.
    pub depots: bool,
    /// The open card shows the whole bead.
    pub card_whole: bool,
    /// Whether the card in view ran out: what approves asks again.
    pub card_ran_out: bool,
    /// What Undo would take back.
    pub undo: Option<&'static str>,
    pub feedback: bool,
}

impl Bar {
    /// The bar before there is a window.
    pub(crate) fn first(mac: bool) -> Bar {
        Bar {
            mac,
            yards: Vec::new(),
            places: Vec::new(),
            look: Look::default(),
            key_hints: false,
            sidebar_hidden: false,
            context_shown: false,
            fullscreen: false,
            voice: false,
            flow_view: None,
            routing: false,
            routing_depot: false,
            depots: false,
            card_whole: false,
            card_ran_out: false,
            undo: None,
            feedback: false,
        }
    }
}

/// The command's title as the state has it.
pub(crate) fn title(id: Id, bar: &Bar) -> SharedString {
    let other = match id {
        Id::EditUndo => match bar.undo {
            Some(what) => return format!("Undo {what}").into(),
            None => None,
        },
        Id::ToggleVoice => bar.voice.then_some("End Voice"),
        Id::RevealSettings => (!bar.mac).then_some("Show Settings File in Folder"),
        Id::ToggleSidebar => bar.sidebar_hidden.then_some("Show Sidebar"),
        Id::ToggleContext => bar.context_shown.then_some("Hide Context"),
        Id::ToggleFullScreen => bar.fullscreen.then_some("Exit Full Screen"),
        Id::BandEdit => bar.routing_depot.then_some("Open Stage"),
        Id::BandShowGroups => bar.routing.then_some("Show Group"),
        Id::RemoveSignIn if bar.depots => Some("Remove Depot…"),
        Id::RemoveSignIn => bar.routing.then_some("Delete Route…"),
        Id::CardExpand => bar.card_whole.then_some("Show Less"),
        Id::CardApprove => bar.card_ran_out.then_some(super::ask::ASK_AGAIN),
        _ => None,
    };
    other.unwrap_or(command(id).title).into()
}

/// Whether the command's item has its mark: the one of a set that holds, or
/// a thing that is on.
pub(crate) fn checked(id: Id, bar: &Bar) -> bool {
    match id {
        Id::ShowFlowList => bar.flow_view == Some(FlowView::List),
        Id::ShowFlowBoard => bar.flow_view == Some(FlowView::Board),
        Id::ShowFlowBuild => bar.flow_view == Some(FlowView::Build),
        Id::ToggleKeyHints => bar.key_hints,
        Id::LookAuto => bar.look == Look::Auto,
        Id::LookLight => bar.look == Look::Light,
        Id::LookDark => bar.look == Look::Dark,
        _ => false,
    }
}

/// A line of a menu.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Row(Id),
    Separator,
    Sub(MenuSpec),
    /// The system's own Services, which AppKit fills.
    Services,
    /// The yard at a place of [`Bar::yards`].
    Yard(usize),
    /// The rail's place at one of [`Bar::places`].
    Place(usize),
}

/// A menu, as data.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MenuSpec {
    pub name: &'static str,
    pub items: Vec<Item>,
}

/// The menus of the system `bar` is of: the Mac's bar, or the rows the other
/// systems' one menu has.
pub(crate) fn menu_bar(bar: &Bar) -> Vec<MenuSpec> {
    (MenuName::BAR.into_iter())
        .map(|menu| spec(menu, bar))
        .filter(|menu| !menu.items.is_empty())
        .collect()
}

fn spec(menu: MenuName, bar: &Bar) -> MenuSpec {
    let mut items = Vec::new();
    let mut group = None;
    let rows = (TABLE.iter()).filter(|command| {
        command.menu == menu
            && command.shown.on(bar.mac)
            && match command.id {
                Id::OpenManual => !MANUAL.is_empty(),
                Id::SendFeedback => bar.feedback,
                // A Mac puts its own Enter Full Screen in the View menu, with
                // the key its keyboards print: ours beside it would be a
                // second. The key answers all the same.
                Id::ToggleFullScreen => !bar.mac,
                // It opens the menu, and is no row of it.
                Id::OpenAppMenu => false,
                _ => true,
            }
    });
    for command in rows {
        if group.is_some_and(|group| group != command.group) {
            items.push(Item::Separator);
        }
        group = Some(command.group);
        match command.id {
            Id::Yards => items.extend((0..bar.yards.len().min(NUMBERED)).map(Item::Yard)),
            Id::Places => items.extend((0..bar.places.len().min(NUMBERED)).map(Item::Place)),
            Id::HideApp => {
                items.extend([Item::Services, Item::Separator, Item::Row(command.id)]);
            }
            Id::ToggleKeyHints => {
                items.push(Item::Row(command.id));
                items.push(Item::Sub(spec(MenuName::Appearance, bar)));
            }
            id => items.push(Item::Row(id)),
        }
    }
    MenuSpec {
        name: menu.name(),
        items,
    }
}

/// The Mac's menu bar. gpui dims an item while nothing in the window hears
/// its action, which is `acts.rs`'s to say, and shows the first key bound to
/// it.
pub(crate) fn gpui_menus(bar: &Bar) -> Vec<Menu> {
    menu_bar(bar)
        .into_iter()
        .map(|menu| gpui_menu(menu, bar))
        .collect()
}

fn gpui_menu(menu: MenuSpec, bar: &Bar) -> Menu {
    let items = menu.items.into_iter().map(|item| match item {
        Item::Row(id) => MenuItem::Action {
            name: title(id, bar),
            action: action(id),
            os_action: match id {
                Id::EditUndo => Some(OsAction::Undo),
                Id::EditRedo => Some(OsAction::Redo),
                Id::EditCut => Some(OsAction::Cut),
                Id::EditCopy => Some(OsAction::Copy),
                Id::EditPaste => Some(OsAction::Paste),
                Id::EditSelectAll => Some(OsAction::SelectAll),
                _ => None,
            },
            checked: checked(id, bar),
            disabled: false,
        },
        Item::Separator => MenuItem::Separator,
        Item::Sub(menu) => MenuItem::Submenu(gpui_menu(menu, bar)),
        Item::Services => MenuItem::os_submenu("Services", SystemMenuType::Services),
        Item::Yard(n) => plain(&bar.yards[n], yard(n)),
        Item::Place(n) => plain(&bar.places[n], place(n)),
    });
    Menu {
        name: menu.name.into(),
        items: items.collect(),
        disabled: false,
    }
}

fn plain(name: &str, action: Box<dyn Action>) -> MenuItem {
    MenuItem::Action {
        name: name.to_string().into(),
        action,
        os_action: None,
        checked: false,
        disabled: false,
    }
}

/// The Dock's menu: the yards, each opened by name, the window hidden or not.
pub(crate) fn dock(bar: &Bar) -> Vec<MenuItem> {
    (bar.yards.iter().take(NUMBERED).enumerate())
        .map(|(n, name)| plain(name, yard(n)))
        .collect()
}

/// What a control that performs the command says under the pointer: the
/// title its menu has, and its key.
pub(crate) fn tip(id: Id) -> ui::Tip {
    let command = command(id);
    let key = (command.key).map(|key| keys::spell(key.on(keys::MAC), keys::MAC));
    ui::tip_of(command.title, key)
}

/// The keys that answer in every view, as the shortcuts list them.
pub(crate) fn everywhere(mac: bool) -> Vec<keys::Row> {
    (TABLE.iter())
        .filter(|command| command.listed == Listed::Everywhere && command.shown.on(mac))
        .filter_map(|command| Some(keys::row(command.key?.on(mac), command.title, mac)))
        .collect()
}

/// The window's title for the system: what is shown, and of which yard, and
/// the application's name while no yard is shown.
pub(crate) fn window_title(place: &str, yard: &str) -> String {
    match (place, yard) {
        ("", _) | (_, "") => crate::NAME.to_string(),
        (place, yard) => format!("{place} — {yard}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(mac: bool) -> Bar {
        Bar {
            yards: vec!["home".into(), "plantime".into()],
            places: vec!["Crew".into(), "Decide".into(), "Lines".into()],
            feedback: true,
            ..Bar::first(mac)
        }
    }

    /// Every item of the menus, those of a menu inside one too.
    fn items(menus: Vec<MenuSpec>) -> Vec<Item> {
        let mut all = Vec::new();
        for item in menus.into_iter().flat_map(|menu| menu.items) {
            match item {
                Item::Sub(menu) => all.extend(items(vec![menu])),
                item => all.push(item),
            }
        }
        all
    }

    fn names(menus: &[MenuSpec]) -> Vec<&'static str> {
        menus.iter().map(|menu| menu.name).collect()
    }

    /// Each command has one row, and its row says its own id.
    #[test]
    fn a_command_has_one_row() {
        for command in TABLE {
            let rows = TABLE.iter().filter(|other| other.id == command.id).count();
            assert_eq!(rows, 1, "{:?}", command.id);
        }
    }

    /// AppKit looks at an item's key before the focused field has it, so an
    /// item with a plain letter would take it from what is typed: only a key
    /// held with a modifier stands in the bar, and the rest are twins.
    #[test]
    fn the_bar_shows_a_key_only_with_a_modifier() {
        let in_bar = |command: &&Command| command.in_bar && command.shown.on(true);
        for command in TABLE.iter().filter(in_bar) {
            let Some(key) = command.key else { continue };
            let held = ["secondary-", "cmd-", "ctrl-"];
            assert!(
                held.iter().any(|held| key.mac.contains(held)),
                "{:?} shows {}",
                command.id,
                key.mac
            );
        }
    }

    /// A Mac's bar has its nine menus in the order a Mac's has them, with the
    /// system's own where AppKit looks for them.
    #[test]
    fn a_mac_s_bar_has_its_menus_in_order() {
        let menus = menu_bar(&bar(true));
        assert_eq!(
            names(&menus),
            [
                "footplate",
                "File",
                "Edit",
                "View",
                "Go",
                "Yard",
                "Card",
                "Window",
                "Help"
            ]
        );
        let app = &menus[0].items;
        assert_eq!(app.first(), Some(&Item::Row(Id::OpenAbout)));
        assert_eq!(app.last(), Some(&Item::Row(Id::Quit)));
        assert!(app.contains(&Item::Services));
        // No menu begins, ends or doubles a separator.
        for menu in &menus {
            assert_ne!(menu.items.first(), Some(&Item::Separator), "{}", menu.name);
            assert_ne!(menu.items.last(), Some(&Item::Separator), "{}", menu.name);
            let doubled = (menu.items.windows(2))
                .any(|pair| pair[0] == Item::Separator && pair[1] == Item::Separator);
            assert!(!doubled, "{}", menu.name);
        }
    }

    /// Off a Mac the one menu holds every row but those of a Mac's own menus,
    /// and no menu is left with none.
    #[test]
    fn every_row_is_in_the_popup_off_a_mac() {
        let menus = menu_bar(&bar(false));
        assert_eq!(
            names(&menus),
            [
                "footplate",
                "File",
                "Edit",
                "View",
                "Go",
                "Yard",
                "Card",
                "Help"
            ]
        );
        let items = items(menus);
        assert!(!items.contains(&Item::Services));
        for command in TABLE {
            let there = match command.id {
                Id::Yards => items.contains(&Item::Yard(1)),
                Id::Places => items.contains(&Item::Place(2)),
                id => items.contains(&Item::Row(id)),
            };
            // The manual has no address yet, and the menu does not open itself.
            let shown =
                command.shown.on(false) && !matches!(command.id, Id::OpenManual | Id::OpenAppMenu);
            assert_eq!(there, shown, "{:?}", command.id);
        }
    }

    /// The yards and the rail's places stand by name, the first nine: the
    /// tenth has no key and is opened from the list.
    #[test]
    fn the_yards_and_the_places_stand_by_name() {
        let mut many = bar(true);
        many.yards = (1..=11).map(|n| format!("yard {n}")).collect();
        let items = items(menu_bar(&many));
        assert!(items.contains(&Item::Yard(8)) && !items.contains(&Item::Yard(9)));
        assert_eq!(dock(&many).len(), 9);
        assert!(dock(&Bar::first(true)).is_empty());
    }

    /// Feedback has a row where it is offered, and the manual none while it
    /// has no address.
    #[test]
    fn a_row_with_nowhere_to_go_is_left_out() {
        let offered = items(menu_bar(&bar(true)));
        assert!(offered.contains(&Item::Row(Id::SendFeedback)));
        assert!(!offered.contains(&Item::Row(Id::OpenManual)));
        let none = items(menu_bar(&Bar::first(true)));
        assert!(!none.contains(&Item::Row(Id::SendFeedback)));
    }

    /// A Mac puts its own full screen item in the View menu, so ours is not
    /// beside it; the other systems have ours, and the sheet lists the key
    /// everywhere.
    #[test]
    fn a_mac_s_view_menu_has_one_full_screen_item_its_own() {
        let ours = Item::Row(Id::ToggleFullScreen);
        assert!(!items(menu_bar(&bar(true))).contains(&ours));
        assert!(items(menu_bar(&bar(false))).contains(&ours));
    }

    /// A title that follows the state says what the item would do now.
    #[test]
    fn a_title_says_what_the_item_would_do_now() {
        let (off, mut on) = (bar(true), bar(true));
        on.voice = true;
        on.context_shown = true;
        on.sidebar_hidden = true;
        on.fullscreen = true;
        on.routing = true;
        on.card_whole = true;
        on.card_ran_out = true;
        on.undo = Some("Route Change");
        for (id, before, after) in [
            (Id::EditUndo, "Undo", "Undo Route Change"),
            (Id::ToggleVoice, "Start Voice", "End Voice"),
            (Id::ToggleSidebar, "Hide Sidebar", "Show Sidebar"),
            (Id::ToggleContext, "Show Context", "Hide Context"),
            (
                Id::ToggleFullScreen,
                "Enter Full Screen",
                "Exit Full Screen",
            ),
            (Id::BandShowGroups, "Show Groups", "Show Group"),
            (Id::RemoveSignIn, "Remove Sign-In…", "Delete Route…"),
            (Id::CardExpand, "Show Whole Bead", "Show Less"),
            (Id::CardApprove, "Approve", "Ask Again"),
            (Id::OpenSettings, "Settings…", "Settings…"),
        ] {
            assert_eq!(title(id, &off), before);
            assert_eq!(title(id, &on), after);
        }
        assert_eq!(
            (
                title(Id::RevealSettings, &bar(true)),
                title(Id::RevealSettings, &bar(false))
            ),
            (
                "Show Settings File in Finder".into(),
                "Show Settings File in Folder".into()
            )
        );
    }

    /// One of a set has the mark, and a flow's views none while no flow is
    /// open.
    #[test]
    fn one_of_a_set_is_marked() {
        let marked = |bar: &Bar| {
            let marked = TABLE.iter().map(|command| command.id);
            marked.filter(|id| checked(*id, bar)).collect::<Vec<_>>()
        };
        assert_eq!(marked(&bar(true)), [Id::LookAuto]);
        let on = Bar {
            look: Look::Dark,
            flow_view: Some(FlowView::Board),
            key_hints: true,
            ..bar(true)
        };
        assert_eq!(
            marked(&on),
            [Id::ShowFlowBoard, Id::ToggleKeyHints, Id::LookDark]
        );
    }

    /// The keys of every view are listed once, in the system's own signs, and
    /// a Mac's own are on a Mac alone.
    #[test]
    fn the_keys_of_every_view_are_listed_in_the_system_s_signs() {
        let keys = |mac| {
            let rows = everywhere(mac).into_iter();
            rows.map(|row| (row.what, row.keys)).collect::<Vec<_>>()
        };
        let has = |mac, what: &str, key: &str| keys(mac).contains(&(what.into(), key.into()));
        assert!(has(true, "Settings…", "⌘,") && has(false, "Settings…", "Ctrl+,"));
        assert!(has(true, "Each Yard", "⌘1–9") && has(false, "Each Yard", "Ctrl+1–9"));
        assert!(has(true, "Enter Full Screen", "⌃⌘F") && has(false, "Enter Full Screen", "F11"));
        assert!(has(true, "Hide Sidebar", "⌃⌘S") && has(false, "Hide Sidebar", "Ctrl+B"));
        // The menu opens by a key where there is no bar.
        assert!(has(false, "Menu", "F10"));
        assert!(!keys(true).iter().any(|(what, _)| what == "Menu"));
        assert!(has(true, "Close Window", "⌘W"));
        assert!(!keys(false).iter().any(|(what, _)| what == "Close Window"));
        // A view's own key is its view's to list.
        assert!(!keys(true).iter().any(|(what, _)| what == "Refresh Limits"));
    }

    /// A control's tip has its menu's title and key.
    #[test]
    fn a_control_s_tip_is_its_menu_s_title_and_key() {
        let settings = Some(keys::spell("secondary-,", keys::MAC));
        assert_eq!(tip(Id::OpenSettings), ui::tip_of("Settings…", settings));
        assert_eq!(
            tip(Id::StopYard),
            ui::tip_of(command(Id::StopYard).title, None)
        );
    }

    #[test]
    fn the_title_names_the_place_and_the_yard() {
        assert_eq!(window_title("Decide", "plantime"), "Decide — plantime");
        assert_eq!(window_title("", "plantime"), "footplate");
        assert_eq!(window_title("Settings", ""), "footplate");
    }
}
