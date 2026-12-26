//! What stands over the panes, or in their place, and has the keys: the one
//! place that says so. A key answers what is in view and nothing under it,
//! so whatever asks "is something over this" asks the table here
//! ([`Footplate::layers_standing`]), and a new layer is a row of it. The
//! root's acts of what a layer covers rest while it stands
//! ([`Footplate::acts_rest`]), and so does a field under one that kept the
//! focus ([`Footplate::field_rests`]).

use gpui::{App, Context, Div, Focusable, KeyContext, Keystroke, Window, prelude::*};

use super::add_yard::in_dialog;
use super::build::StationForm;
use super::keys::{CONTEXT, KEYS_CONTEXT, SWITCH_CONTEXT};
use super::yard::YardEntry;
use super::{Footplate, find_yard, go_to};
use crate::model::{Model, PromptOwner, Selected};

/// A thing that stands over the panes, or where they do, and has the keys
/// while it does. What stands beside a pane is none (a bead's drawer, a
/// context drawer that is no page), and neither is what only tells and is
/// left behind by the next act: the toast, and why a pull did not go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    /// The window's own menu, where the system has no bar.
    AppMenu,
    /// The cheatsheet.
    Keys,
    /// The About card.
    About,
    /// The question before a plugin is removed.
    PluginRemoval,
    /// The question before a yard is taken off the list.
    YardRemoval,
    Feedback,
    /// What is asked for a yard, in its dialog.
    Adding,
    /// What is asked for a depot, in its dialog.
    DepotForm,
    NewGroup,
    /// What is asked for beads with no flow, in its dialog.
    Assign,
    /// What is asked or done about a bead of All Yards, in its dialog.
    Triage,
    /// The search box, in its dialog.
    Search,
    /// A ⋯ menu, or one at the pointer.
    Menu,
    /// A picture at its full size.
    Image,
    /// The question before the yard is stopped.
    StopQuestion,
    /// The list of yards.
    Switcher,
    GoTo,
    /// The usage panel at the rail's foot.
    Usage,
    /// A session's screen, in the place of the pane.
    Screen,
    /// What a crew member is to run on, over its conversation.
    CrewRun,
    /// The form of a new line, in Build or over Lines' Overview.
    NewLine,
    /// The form of Build's "+".
    BuildPlus,
    /// The question before a stage of Build's is deleted.
    BuildDelete,
    /// Where the flow of Build is read from, or how its two sources differ.
    LineSource,
    /// The field a stage of Build's is renamed in.
    BuildRename,
    /// The Teammates page's form.
    Invite,
    /// The editor of a group's prompt.
    GroupPrompt,
    /// A group's Edit panel.
    GroupEdit,
    /// A route's panel, an old route's or a new one's.
    RouteEdit,
    /// The question before a route is deleted.
    RouteDelete,
    /// The question before a depot is removed.
    DepotRemoval,
    /// The question before one of the yard's switches is turned on.
    YardSwitch,
    /// The question before a sign-in is removed.
    SignInRemoval,
    Settings,
    /// The Yard view.
    Yard,
    Pages,
    /// Work, with its bead sidebar or the bead over the whole pane.
    Work,
    /// The editor of a stage file or a prompt over Build's track, its review
    /// too.
    BuildEditor,
    FirstRun,
    /// The screen of a yard that is away.
    Away,
    /// A context drawer in a window with no room for it beside a pane.
    ContextPage,
    /// One of Decide's lists of what is dealt with, whose rows are read: the
    /// last waiting card is still the selected one under it.
    History,
}

impl Layer {
    /// Whether the yardmaster's conversation stands beside it, and is read and
    /// written in as anywhere.
    pub(super) fn beside_talk(self) -> bool {
        matches!(
            self,
            Layer::NewLine
                | Layer::BuildPlus
                | Layer::LineSource
                | Layer::BuildRename
                | Layer::BuildEditor
                | Layer::GroupPrompt
                // Beside Build alone: over a conversation it has its place.
                | Layer::Screen
        )
    }
}

impl Footplate {
    /// Each layer and whether it stands, the nearest to the person first: the
    /// order Esc leaves them in (`leave_step`).
    pub(crate) fn layers_standing(&self) -> [(Layer, bool); 42] {
        let yard = self.agents_shown() && !self.settings_open;
        let on = |entry| yard && self.yard_entry() == entry;
        let away = self.down.is_some() && !self.reconnecting();
        let in_view = !(self.sheet_open() || self.first_run.is_some() || away);
        let building = in_view && self.model.as_ref().is_some_and(Model::building);
        [
            (Layer::AppMenu, self.app_menu.is_open()),
            (Layer::Keys, self.show_keys),
            (Layer::About, self.about.is_some()),
            (
                Layer::PluginRemoval,
                self.settings_open && self.plugins.removing.is_some(),
            ),
            (
                Layer::YardRemoval,
                self.settings_open && self.yard_removing.is_some(),
            ),
            (Layer::Feedback, self.feedback.is_some()),
            (Layer::Adding, in_dialog(self.adding.as_ref())),
            (Layer::DepotForm, self.depots.form.is_some()),
            (Layer::NewGroup, self.new_group.is_some()),
            (Layer::Assign, self.assign.is_some()),
            (Layer::Triage, self.triage.form.is_some()),
            (Layer::Search, self.search.is_some()),
            (
                Layer::Menu,
                self.open_menu.is_some() || self.picture_menu.is_some(),
            ),
            (Layer::Image, self.image_open.is_some()),
            (Layer::StopQuestion, self.switch_question.is_some()),
            (Layer::Switcher, self.switching.is_some()),
            (Layer::GoTo, self.going.is_some()),
            (Layer::Usage, self.usage_shown()),
            (Layer::Screen, self.screen_open.is_some()),
            (Layer::CrewRun, self.crew_run.is_some()),
            (Layer::NewLine, in_view && self.new_line_form().is_some()),
            (
                Layer::BuildPlus,
                building && self.station_form_shown(StationForm::Add),
            ),
            (Layer::BuildDelete, building && self.build_delete.is_some()),
            (Layer::LineSource, building && self.source_stands()),
            (Layer::BuildRename, building && self.build_rename_shown()),
            (
                Layer::Invite,
                on(YardEntry::Teammates) && self.invite.is_some(),
            ),
            (Layer::GroupPrompt, self.group_prompt_shown()),
            (Layer::GroupEdit, self.group_panel_shown()),
            (Layer::RouteEdit, self.route_panel_shown()),
            (
                Layer::RouteDelete,
                on(YardEntry::Routing) && self.agents_route_confirm.is_some(),
            ),
            (
                Layer::DepotRemoval,
                on(YardEntry::Depots) && self.depots.confirm.is_some(),
            ),
            (
                Layer::YardSwitch,
                on(YardEntry::AgentsYou) && self.yard_switch_confirm.is_some(),
            ),
            (
                Layer::SignInRemoval,
                on(YardEntry::Providers) && self.providers_confirm.is_some(),
            ),
            (Layer::Settings, self.settings_open),
            (Layer::Yard, self.agents_shown()),
            (Layer::Pages, self.pages_shown()),
            (Layer::Work, self.work_shown()),
            (Layer::BuildEditor, building && self.build_editor_stands()),
            (Layer::FirstRun, self.first_run.is_some()),
            (Layer::Away, away),
            (Layer::ContextPage, self.context_paged()),
            (Layer::History, self.decide_history_list()),
        ]
    }

    /// Whether the editor that is open is one of the flow Build shows: of a
    /// stage of it, or of the prompt of a group that serves one. One with no
    /// place of its own left is of any ([`Footplate::editor_unplaced`]). It
    /// waits while the form of a new line has the pane.
    pub(crate) fn build_editor_stands(&self) -> bool {
        if self.new_line_form().is_some() {
            return false;
        }
        let model = self.model.as_ref();
        let Some((edit, model)) = self.stage_edit.as_ref().zip(model) else {
            return false;
        };
        let Some(Selected::Flow(depot, name, kind)) = model.selected() else {
            return false;
        };
        if self.editor_unplaced(depot) {
            return true;
        }
        if let Some(at) = edit.at.file() {
            return at.depot == *depot && at.flow == *name && at.flow_type == *kind;
        }
        let Some((at, PromptOwner::Group(group))) = edit.at.prompt_of() else {
            return false;
        };
        at == depot
            && model.line_read_for(depot).is_some_and(|line| {
                (line.flows.iter())
                    .filter(|flow| flow.name == *name && flow.flow_type == *kind)
                    .flat_map(|flow| &flow.stages)
                    .filter_map(|stage| stage.route.as_ref())
                    .any(|route| route.chain.iter().any(|served| served.name == *group))
            })
    }

    /// The layer that has the keys, if any does: the nearest to the person of
    /// those that stand.
    pub(crate) fn layer_over(&self) -> Option<Layer> {
        let layers = self.layers_standing();
        layers.iter().find(|(_, stands)| *stands).map(|at| at.0)
    }

    /// Whether any of `these` stands, on top or under another.
    pub(crate) fn stands(&self, these: &[Layer]) -> bool {
        let layers = self.layers_standing();
        layers
            .iter()
            .any(|(at, stands)| *stands && these.contains(at))
    }

    /// The context the keys answer in under the layer on top, where it is
    /// the layer's own. None says that the place has more than one, by where
    /// the focus is, which [`Footplate::key_context`] tells apart.
    pub(crate) fn layer_context(&self) -> Option<&'static str> {
        match self.layer_over()? {
            Layer::Keys => Some(KEYS_CONTEXT),
            // Where it has a field the letters are the field's.
            Layer::Switcher if self.finder.is_some() => Some(find_yard::CONTEXT),
            Layer::Switcher => Some(SWITCH_CONTEXT),
            // Its field has the letters, and its rows the arrows.
            Layer::GoTo => Some(go_to::CONTEXT),
            // What is asked here is answered in its own fields, with a click
            // or by a menu's own keys, and left with esc: a letter is text or
            // nothing, and no key of what is under it.
            Layer::AppMenu
            | Layer::About
            | Layer::PluginRemoval
            | Layer::YardRemoval
            | Layer::Feedback
            | Layer::Adding
            | Layer::DepotForm
            | Layer::NewGroup
            | Layer::Assign
            | Layer::Triage
            | Layer::Search
            | Layer::Screen
            | Layer::CrewRun
            | Layer::Menu
            | Layer::Image
            | Layer::StopQuestion
            | Layer::Usage
            | Layer::Invite
            | Layer::GroupPrompt
            | Layer::YardSwitch
            | Layer::SignInRemoval
            | Layer::Settings
            | Layer::FirstRun
            | Layer::Away => Some(CONTEXT),
            Layer::NewLine
            | Layer::BuildPlus
            | Layer::BuildDelete
            | Layer::LineSource
            | Layer::BuildRename
            | Layer::GroupEdit
            | Layer::RouteEdit
            | Layer::RouteDelete
            | Layer::DepotRemoval
            | Layer::Yard
            | Layer::Pages
            | Layer::Work
            | Layer::BuildEditor
            | Layer::ContextPage
            | Layer::History => None,
        }
    }

    /// Has the root's acts rest while a layer stands over what they act on:
    /// each is let by only under what it is an act of, whether a key asked
    /// for it or a menu. They are heard on the way down, ahead of every
    /// listener of the window's, those of a card in a conversation too.
    pub(crate) fn acts_rest(root: Div, cx: &mut Context<Self>) -> Div {
        use Layer::*;
        macro_rules! only {
            ($root:expr, $under:expr => $($act:ty),* $(,)?) => {
                $root$(.capture_action(cx.listener(|this, _: &$act, _, cx| {
                    if !$under.contains(&this.layer_over()) {
                        cx.stop_propagation();
                    }
                })))*
            };
        }
        // What answers, picks, drops, writes on or sends from the open card
        // or the yard's log: with nothing over it.
        let root = only!(root, [None] =>
            super::Pick1, super::Pick2, super::Pick3, super::Pick4, super::Pick5,
            super::Pick6, super::Pick7, super::Pick8, super::Pick9,
            super::Approve, super::Decline, super::Dismiss, super::DismissAll,
            super::AskAbout, super::Expand, super::FocusWords, super::OpenMenu,
        );
        // Its own menu is shut by the key that opened it.
        let root = only!(root, [None, Some(Menu)] => super::ShowRun);
        macro_rules! beside {
            ($root:expr => $($act:ty),* $(,)?) => {
                $root$(.capture_action(cx.listener(|this, _: &$act, window, cx| {
                    if !this.talk_answers(window, cx) {
                        cx.stop_propagation();
                    }
                })))*
            };
        }
        let root = beside!(root =>
            super::NextInline, super::PreviousInline, super::keys::InlineAction,
        );
        let root = only!(root, [None] => super::EditFlowFile);
        let root = only!(root, [None, Some(LineSource)] =>
            super::AskYardmaster, super::ShowLineSource,
        );
        let root = only!(root, [None, Some(Switcher)] => super::Decide);
        let root = only!(root, [Some(Switcher)] => super::NextOrder, super::PreviousOrder);
        let root = only!(root, [None, Some(History)] => super::FocusFilter);
        let root = only!(root, [None, Some(Yard)] => super::TakeBack);
        let root = only!(root, [None, Some(GoTo), Some(Switcher), Some(Yard), Some(Pages)] =>
            super::ChoiceUp, super::ChoiceDown,
        );
        // A step of the list, of the Yard view's or of a panel's controls.
        let root = only!(root,
            [None, Some(Settings), Some(Yard), Some(Pages), Some(GroupEdit), Some(RouteEdit)] =>
            super::Next, super::Previous,
        );
        // The Yard view's bands, and what makes one.
        let root = only!(root, [Some(Yard)] =>
            super::Pull, super::ShowGroups, super::ShowMenu, super::NewRoute,
        );
        // Lines lists the depots too, whose `n` is asked after the Invite's:
        // that one lets the key by where Teammates does not stand.
        let root = only!(root, [None, Some(Yard)] => super::NewDepot, super::InviteTeammate);
        // Enter there is the Edit of a band, the Save of a panel or the
        // Delete of the question, as the key hint bar says.
        let root = only!(root,
            [Some(Yard), Some(GroupEdit), Some(RouteEdit), Some(RouteDelete), Some(DepotRemoval)] =>
            super::EditGroup,
        );
        only!(root, [Some(Pages)] =>
            super::PageOlder, super::PageNewer, super::VersionUp, super::VersionDown,
            super::PageComments, super::PageFiles, super::PageCommentOn,
            super::PageOpenAsked, super::PageDismissAsked, super::PageReload,
        )
    }

    /// Whether the cards of a conversation or a bead's page have their keys:
    /// with nothing over them, and in the conversation beside Build or beside a
    /// group's prompt, once it has the keys, under Build's forms and sheets and
    /// that prompt's, which stand over the line or the page alone. Build's
    /// question is answered or left first: Return is no card's.
    fn talk_answers(&self, window: &Window, cx: &App) -> bool {
        match self.layer_over() {
            None => true,
            Some(at) if at.beside_talk() => {
                self.line.focus_handle(cx).is_focused(window)
                    || self.inline_focused(window, cx).is_some()
            }
            Some(_) => false,
        }
    }

    /// Whether a key is no field's or control's under the layer on top, and
    /// the window's alone. What these three stand over is drawn beside them
    /// and keeps the focus it had, for when they are left: a word typed there
    /// would go to a line, and Enter would send it. Every other layer takes
    /// the focus, or stands where nothing of the panes is drawn.
    pub(crate) fn field_rests(&self, key: &Keystroke, window: &Window, cx: &App) -> bool {
        let stays = matches!(
            self.layer_over(),
            Some(Layer::Keys | Layer::Usage | Layer::StopQuestion)
        );
        if !stays || self.focus.is_focused(window) || key.key == "escape" {
            return false;
        }
        // The key passes where the window itself has it: the same act is asked
        // first with the field or without it.
        let Ok(root) = KeyContext::parse(self.key_context(window, cx)) else {
            return false;
        };
        let first = |under: &[KeyContext]| {
            let keymap = cx.key_bindings();
            let (bound, _) = keymap
                .borrow()
                .bindings_for_input(std::slice::from_ref(key), under);
            bound.first().map(|binding| binding.action().boxed_clone())
        };
        let (own, asked) = (first(&[root]), first(&window.context_stack()));
        // A chord that is bound to nothing is no field's: it types nothing,
        // and may be the system's, as the one for its next window is.
        let held = key.modifiers;
        let chord = held.platform || held.control || held.function;
        if asked.is_none() && chord && key.key_char.is_none() {
            return false;
        }
        // Enter is bound with no context, for the away screen, and passes on
        // to the field.
        !own.zip(asked).is_some_and(|(own, asked)| {
            own.partial_eq(&*asked) && !own.as_any().is::<super::AwayDetails>()
        })
    }

    /// Has the window ask [`Footplate::field_rests`] of every key before a
    /// field has it.
    pub(crate) fn hold_fields(window: &Window, cx: &mut Context<Self>) {
        let (this, handle) = (cx.weak_entity(), window.window_handle());
        cx.intercept_keystrokes(move |event, window, cx| {
            let rests = window.window_handle() == handle
                && this
                    .read_with(cx, |this, cx| {
                        this.field_rests(&event.keystroke, window, cx)
                    })
                    .unwrap_or_default();
            if rests {
                cx.stop_propagation();
            }
        })
        .detach();
    }
}
