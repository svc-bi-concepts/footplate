//! What each command of `commands.rs` does and when it can. A command that
//! cannot run now has no listener on the window's root, which is what dims
//! its item in the menu bar; one that has nothing to do with what is in view
//! is heard by the application, with the window behind another or its yard
//! away. The menus and the system's title are told here what the window
//! shows.

use gpui::{Action, App, ClipboardItem, Context, Div, Focusable, InteractiveElement, Window};
use gpui_kit::base::input;

use super::ask::Approval;
use super::commands::{self, Bar, Id};
use super::firstrun::SystemAct;
use super::keys::{AGENTS_CONTEXT, NO_LINE_CONTEXT};
use super::layer::Layer;
use super::state::SwitchFor;
use super::yard::YardEntry;
use super::{AskAbout, Expand, FocusFilter, FocusWords, Footplate, JumpNewest, JumpOldest};
use crate::model::{FlowView, Mode, Model, NoticeAct, Selected, Undo};
use crate::settings::Closing;
use crate::theme::Look;

/// The commands the application hears itself, wherever the focus is and
/// whatever the window shows: they stand always, and one with nothing to do
/// does nothing.
const EVERYWHERE: &[Id] = {
    use Id::*;
    &[
        OpenAbout,
        OpenSettings,
        HideApp,
        HideOthers,
        ShowAll,
        Quit,
        NewYard,
        RevealSettings,
        CloseWindow,
        ToggleKeyHints,
        LookAuto,
        LookLight,
        LookDark,
        NextLook,
        Larger,
        Smaller,
        UsualSize,
        ToggleFullScreen,
        OpenPages,
        OpenYard,
        SwitchYards,
        SearchYard,
        Yards,
        Minimize,
        Zoom,
        BringAllToFront,
        Shortcuts,
        OpenManual,
        SendFeedback,
        OpenAppMenu,
    ]
};

/// What the system is asked for where closing does `closing`: nothing where
/// `stow` kept the window, and one that it could not keep closes.
pub(super) fn close_act(closing: Closing, stow: impl FnOnce() -> bool) -> Option<SystemAct> {
    match closing {
        Closing::Hide => Some(SystemAct::Hide),
        Closing::Keep if stow() => None,
        Closing::Keep | Closing::Quit => Some(SystemAct::Close),
    }
}

/// The page of the Yard view a command opens.
fn entry(id: Id) -> Option<YardEntry> {
    Some(match id {
        Id::OpenProviders => YardEntry::Providers,
        Id::OpenGroups => YardEntry::Groups,
        Id::OpenRouting => YardEntry::Routing,
        Id::OpenAgentsYou => YardEntry::AgentsYou,
        Id::OpenTeammates => YardEntry::Teammates,
        Id::OpenGrants => YardEntry::Grants,
        Id::OpenPairing => YardEntry::PairPhone,
        Id::OpenDepots => YardEntry::Depots,
        Id::OpenConnection => YardEntry::Connection,
        Id::OpenTelemetry => YardEntry::Telemetry,
        Id::OpenStartAtLogin => YardEntry::StartAtLogin,
        _ => return None,
    })
}

impl Footplate {
    /// Has the application hear the commands of [`EVERYWHERE`]: another yard
    /// is opened, and the settings are, from wherever the focus is, from a
    /// yard that is away and with no window in front. An action of the window
    /// goes by way of what has the focus, and while the yard is away that is
    /// a line that is not drawn: it would go nowhere. Quit is `main.rs`'s.
    pub(crate) fn hear_everywhere(window: &Window, cx: &mut Context<Self>) {
        macro_rules! hear {
            ($($id:ident),* $(,)?) => {
                $(Self::on_app_action::<super::$id>(window, cx, |this, window, cx| {
                    this.perform(Id::$id, window, cx)
                });)*
            };
        }
        hear!(
            OpenAbout,
            OpenSettings,
            HideApp,
            HideOthers,
            ShowAll,
            NewYard,
            RevealSettings,
            CloseWindow,
            ToggleKeyHints,
            LookAuto,
            LookLight,
            LookDark,
            NextLook,
            Larger,
            Smaller,
            UsualSize,
            ToggleFullScreen,
            OpenPages,
            OpenYard,
            SwitchYards,
            SearchYard,
            Minimize,
            Zoom,
            BringAllToFront,
            Shortcuts,
            OpenManual,
            SendFeedback,
            OpenAppMenu,
        );
        macro_rules! yards {
            ($($yard:ident $n:literal),*) => {
                $(Self::on_app_action::<super::$yard>(window, cx, |this, window, cx| {
                    this.open_nth($n, window, cx)
                });)*
            };
        }
        yards!(Yard1 0, Yard2 1, Yard3 2, Yard4 3, Yard5 4, Yard6 5, Yard7 6, Yard8 7, Yard9 8);
    }

    /// The root's listeners of the other commands, each only while it can
    /// run. A bound action's is its key's too, so the key and the item stand
    /// and fall together.
    pub(crate) fn listen(&self, root: Div, window: &Window, cx: &mut Context<Self>) -> Div {
        let context = self.key_context(window, cx);
        let mut root = root;
        for command in commands::TABLE {
            let id = command.id;
            let own = match id {
                // The fields' own; Undo is taken up below, and Copy always.
                Id::EditRedo | Id::EditCut | Id::EditPaste | Id::EditSelectAll => false,
                Id::EditUndo => self.undo_stands(window, cx).is_some(),
                Id::EditCopy => true,
                // Each place has its own, below.
                Id::Places => false,
                id => !EVERYWHERE.contains(&id) && self.can_in(id, context, window, cx),
            };
            if own {
                root = root.on_boxed_action(
                    &*commands::action(id),
                    cx.listener(move |this, _: &dyn Action, window, cx| {
                        this.perform(id, window, cx)
                    }),
                );
            }
        }
        if self.can_in(Id::Places, context, window, cx) {
            for n in 0..self.plugin_rail().len().min(commands::NUMBERED) {
                root = root.on_boxed_action(
                    &*commands::place(n),
                    cx.listener(move |this, _: &dyn Action, window, cx| {
                        this.open_place(n, window, cx)
                    }),
                );
            }
        }
        root
    }

    /// The yard at place `n` of the list. From the Dock's menu the window may
    /// be hidden or behind another: it comes forward with the yard.
    pub(crate) fn open_nth(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.settings.yards.get(n) {
            Some(yard) if !self.front => {
                let name = yard.name.clone();
                self.forward(Some(name), None, cx);
            }
            _ => self.switch_nth(n, window, cx),
        }
    }

    /// The rail's tile at place `n`, as a press on it opens it.
    pub(crate) fn open_place(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.plugin_rail().get(n).cloned() {
            self.show_view(view, window, cx);
        }
    }

    /// Whether the command can run now. For one whose action a key was bound
    /// to before it had a row, it is every state in which the key does
    /// something; and no menu's item acts where its key could not.
    pub(crate) fn can(&self, id: Id, window: &Window, cx: &App) -> bool {
        self.can_in(id, self.key_context(window, cx), window, cx)
    }

    fn can_in(&self, id: Id, context: &str, window: &Window, cx: &App) -> bool {
        // A weighty run's number is typed back in a field of its own, where
        // the approval's key answers as it does on the card.
        let number = id == Id::CardApprove && self.typeback.focus_handle(cx).is_focused(window);
        let at = commands::command(id).at;
        if !at.is_empty() && !at.contains(&context) && !number {
            return false;
        }
        let model = self.model.as_ref();
        match id {
            // Not under a form, which is drawn over it (`toggle_keys`).
            Id::Shortcuts => !self.form_over(),
            id if EVERYWHERE.contains(&id) => true,
            Id::OpenWork => self.decides(),
            Id::MakeLine => self.new_line_depot().is_some(),
            Id::RenameLine => self.line_to_rename().is_some(),
            Id::DeleteLine => self.line_to_delete().is_some(),
            Id::AttachFiles => self.attaches(),
            Id::ToggleVoice => {
                self.voice.is_some()
                    || self
                        .talk_in_view()
                        .zip(model)
                        .is_some_and(|(with, model)| self.voice_offered(model, &with))
            }
            Id::SavePicture => self.image_open.is_some(),
            Id::PageOpenHost => (self.page_shown())
                .and_then(|id| self.page_host_url(&id))
                .is_some(),
            Id::ReloadPage => self.page_broken(),
            Id::EditUndo => {
                self.undo_stands(window, cx).is_some()
                    || window.is_action_available(&input::Undo, cx)
            }
            Id::EditCopy => true,
            Id::EditRedo | Id::EditCut | Id::EditPaste | Id::EditSelectAll => {
                window.is_action_available(&*commands::action(id), cx)
            }
            Id::Find => {
                self.mode() == Mode::Decisions && model.is_some_and(|m| m.decided_count() > 0)
            }
            Id::ShowFlowList | Id::ShowFlowBoard | Id::ShowFlowBuild => {
                self.flow_in_view().is_some()
            }
            Id::ToggleSidebar => self.sidebar_toggles(),
            Id::ToggleContext => {
                !self.covered()
                    && (self.context.is_some()
                        || (self.talk_in_view().zip(model))
                            .is_some_and(|(with, model)| model.crew_context_offered(&with)))
            }
            Id::ShowScreen => self.screen_offered().is_some(),
            Id::ViewZoomIn | Id::ViewZoomOut | Id::ViewFit => self.panel.plugin.is_some(),
            // Over nothing that asks for an answer or has a field of its own.
            Id::GoTo => {
                model.is_some()
                    && !self.over_panes()
                    && self.picture_menu.is_none()
                    && !self.stands(&[Layer::About, Layer::PluginRemoval, Layer::YardRemoval])
            }
            Id::SearchYard => self.search.is_some() || self.searches(),
            Id::Places | Id::PreviousMode | Id::NextMode => model.is_some(),
            Id::NextWaiting => !self.covered() && !self.waits_elsewhere().is_empty(),
            Id::JumpNewest | Id::JumpOldest => {
                self.keys_move_mail(window, cx) || self.scrolled().is_some()
            }
            Id::StartYard => self.start_offered(),
            Id::StopYard => self.stop_offered(),
            Id::OpenProviders
            | Id::OpenGroups
            | Id::OpenRouting
            | Id::OpenAgentsYou
            | Id::OpenTeammates
            | Id::OpenGrants
            | Id::OpenPairing
            | Id::OpenDepots
            | Id::OpenConnection
            | Id::OpenTelemetry
            | Id::OpenStartAtLogin => {
                self.yard_open()
                    && entry(id).is_some_and(|entry| self.yard_entries().contains(&entry))
            }
            Id::YardInvite => {
                !self.covered()
                    && self.invite.is_none()
                    && model.is_some_and(|m| !m.teammates_too_old())
                    && self.can_in(Id::OpenTeammates, "", window, cx)
            }
            Id::YardNewGroup => {
                !self.covered()
                    && self.makes_groups()
                    && self.can_in(Id::OpenGroups, "", window, cx)
            }
            // One that is being written keeps its words.
            Id::YardNewRoute => {
                !self.covered()
                    && !self.route_panel_shown()
                    // A new route is of a stage that has a yard-wide one.
                    && model.is_some_and(|m| m.routes().is_none() || !super::agents::routed(m).is_empty())
                    && self.can_in(Id::OpenRouting, "", window, cx)
            }
            Id::YardNewDepot => {
                !self.covered() && self.adds_depots() && self.can_in(Id::OpenDepots, "", window, cx)
            }
            Id::BandToggle => self.band_switches(),
            Id::BandEdit => self.band_edits(),
            Id::BandShowGroups => match self.yard_entry() {
                YardEntry::Providers => self.bands_have_keys() && self.acted_band().is_some(),
                YardEntry::Routing => {
                    self.bands_have_keys()
                        && (self.acted_route().is_some()
                            || (self.acted_stage())
                                .is_some_and(|stage| self.stage_group(&stage).is_some()))
                }
                _ => false,
            },
            Id::AskLimits => self.bands_have_keys() && self.yard_entry() == YardEntry::Providers,
            Id::RemoveSignIn => self.bands_have_keys() && self.band_removes(),
            Id::NoticeRead | Id::NoticeReadAll => {
                self.layer_over().is_none()
                    && model
                        .is_some_and(|m| m.selected() == Some(&Selected::Yard) && m.notice_unread())
            }
            Id::CardAnswer => self.enter_answers(cx),
            Id::CardApprove => self.card_approves() || self.card_asks_again(),
            Id::CardAskAbout => self.asked_in_view().is_some(),
            Id::CardPutAside => (self.asked_in_view()).is_some_and(|(bead, ask)| {
                self.write_sending(&bead, ask).is_none() && !self.ran_out(&bead, ask)
            }),
            Id::CardDecline => self.card_in_view().is_some_and(|(bead, ask)| {
                let open = self.asked_in_view().is_some()
                    || model.is_some_and(|m| m.aside_open(&bead, ask));
                open && self.write_sending(&bead, ask).is_none()
            }),
            Id::CardChangeLast => self.decides() && model.is_some_and(Model::last_answer_held),
            Id::CardExpand => self.card_in_view().is_some(),
            Id::CardNote => self.card_takes_words(cx),
            Id::CardCopyId => self.bead_in_view().is_some(),
            // What the application hears stands above.
            _ => false,
        }
    }

    /// Runs the command, if it can.
    pub(crate) fn perform(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can(id, window, cx) {
            return;
        }
        match id {
            Id::OpenAbout => self.show_about(window, cx),
            Id::OpenSettings => self.toggle_settings(window, cx),
            Id::HideApp => self.system(SystemAct::Hide, window, cx),
            Id::HideOthers => self.system(SystemAct::HideOthers, window, cx),
            Id::ShowAll => self.system(SystemAct::ShowAll, window, cx),
            Id::NewYard => self.open_add_yard(window, cx),
            Id::MakeLine => {
                if let Some(depot) = self.new_line_depot() {
                    self.build_open_new_line(&depot, window, cx);
                }
            }
            Id::RenameLine => {
                if let Some(line) = self.line_to_rename() {
                    self.build_rename_line_in(line, window, cx);
                }
            }
            Id::DeleteLine => {
                if let Some(line) = self.line_to_delete() {
                    self.build_delete_line(&line, cx);
                }
            }
            Id::AttachFiles => self.choose_attachments(cx),
            Id::ToggleVoice => self.toggle_voice(cx),
            Id::SavePicture => {
                if let Some(open) = &self.image_open {
                    let (hash, name) = (open.hash.clone(), open.name.clone());
                    self.save_picture(&hash, &name, cx);
                }
            }
            Id::PageOpenHost => self.open_page_host(cx),
            Id::RevealSettings => {
                if let Some(file) = self.kept.clone() {
                    self.system(SystemAct::Reveal(file), window, cx);
                }
            }
            Id::CloseWindow => self.close_window(window, cx),
            Id::EditUndo if self.undo_stands(window, cx).is_some() => self.take_back(window, cx),
            Id::EditCopy => self.copy(&super::Copy, window, cx),
            // The field's own, and what its host hears itself.
            Id::EditUndo
            | Id::EditRedo
            | Id::EditCut
            | Id::EditPaste
            | Id::EditSelectAll
            | Id::Quit => window.dispatch_action(commands::action(id), cx),
            Id::Find => self.focus_filter(&FocusFilter, window, cx),
            Id::ShowFlowList => self.set_flow_view(FlowView::List, cx),
            Id::ShowFlowBoard => self.set_flow_view(FlowView::Board, cx),
            Id::ShowFlowBuild => self.set_flow_view(FlowView::Build, cx),
            Id::ToggleSidebar => self.toggle_sidebar(cx),
            Id::ToggleContext => match (self.context.is_some(), self.talk_in_view()) {
                (true, _) => self.shut_context(cx),
                (false, Some(with)) => self.open_crew_context(with, cx),
                (false, None) => {}
            },
            Id::ShowScreen => {
                if let Some(session) = self.screen_offered() {
                    self.open_screen(session, window, cx);
                }
            }
            Id::ToggleKeyHints => self.key_hints_on(!self.hints(), cx),
            Id::LookAuto => self.look(Look::Auto, cx),
            Id::LookLight => self.look(Look::Light, cx),
            Id::LookDark => self.look(Look::Dark, cx),
            Id::NextLook => self.look(self.settings.look.next(), cx),
            Id::Larger => self.resize(1, cx),
            Id::Smaller => self.resize(-1, cx),
            Id::UsualSize => self.usual_size(cx),
            Id::ViewZoomIn => self.panel.zoom([0., 0.], 100., cx),
            Id::ViewZoomOut => self.panel.zoom([0., 0.], -100., cx),
            Id::ViewFit => self.fit_line(cx),
            Id::ReloadPage => self.reload_page(cx),
            Id::ToggleFullScreen => window.toggle_fullscreen(),
            Id::OpenWork => self.show_work(window, cx),
            Id::OpenPages => self.toggle_pages(window, cx),
            Id::OpenYard => self.toggle_agents(window, cx),
            Id::Places => self.open_place(0, window, cx),
            Id::PreviousMode => self.step_mode(-1, window, cx),
            Id::NextMode => self.step_mode(1, window, cx),
            Id::JumpNewest => self.jump_newest(&JumpNewest, window, cx),
            Id::JumpOldest => self.jump_oldest(&JumpOldest, window, cx),
            Id::SwitchYards => self.toggle_switcher(window, cx),
            Id::NextWaiting => self.next_waiting(window, cx),
            Id::GoTo => self.toggle_go_to(window, cx),
            Id::SearchYard => self.toggle_search(window, cx),
            Id::Yards => self.switch_nth(0, window, cx),
            Id::StartYard => self.start_yard(cx),
            Id::StopYard => self.stop_yard(cx),
            Id::OpenProviders
            | Id::OpenGroups
            | Id::OpenRouting
            | Id::OpenAgentsYou
            | Id::OpenDepots
            | Id::OpenConnection
            | Id::OpenTelemetry
            | Id::OpenStartAtLogin => {
                if let Some(entry) = entry(id) {
                    self.open_entry(entry, window, cx);
                }
            }
            Id::OpenTeammates => self.show_people(&Selected::Teammates, window, cx),
            Id::OpenGrants => self.show_people(&Selected::Grants, window, cx),
            Id::OpenPairing => self.show_people(&Selected::Pairing, window, cx),
            Id::YardInvite => {
                self.show_people(&Selected::Teammates, window, cx);
                self.open_invite(window, cx);
            }
            Id::YardNewGroup => {
                self.open_entry(YardEntry::Groups, window, cx);
                self.open_new_group(window, cx);
            }
            Id::YardNewRoute => {
                if !self.routes_walked() {
                    self.open_entry(YardEntry::Routing, window, cx);
                }
                self.routing_depot = None;
                self.new_route(window, cx);
            }
            Id::YardNewDepot => {
                if !self.depots_shown() && !self.lines_listed() {
                    self.open_entry(YardEntry::Depots, window, cx);
                }
                self.new_depot(window, cx);
            }
            Id::BandToggle => self.pull_walked(cx),
            Id::BandEdit if self.depots_shown() => self.depot_enter(window, cx),
            Id::BandEdit => match self.routes_walked() {
                true => self.route_enter(window, cx),
                false => self.edit_walked(cx),
            },
            Id::BandShowGroups => self.show_walked_groups(cx),
            Id::AskLimits => self.walked_limits(cx),
            Id::RemoveSignIn => self.walked_remove(cx),
            Id::NoticeRead => self.change(cx, Model::dismiss),
            Id::NoticeReadAll => self.dismiss_all(cx),
            Id::CardAnswer => self.decide(window, cx),
            Id::CardApprove => self.approve(cx),
            Id::CardAskAbout => self.ask_about(&AskAbout, window, cx),
            Id::CardPutAside => self.later_now(cx),
            Id::CardDecline => self.decline_now(window, cx),
            Id::CardChangeLast => self.answer_back(window, cx),
            Id::CardExpand => self.expand(&Expand, window, cx),
            Id::CardNote => self.focus_words(&FocusWords, window, cx),
            Id::CardCopyId => {
                if let Some(bead) = self.bead_in_view() {
                    cx.write_to_clipboard(ClipboardItem::new_string(bead));
                }
            }
            Id::Minimize => self.system(SystemAct::Minimize, window, cx),
            Id::Zoom => self.system(SystemAct::Zoom, window, cx),
            Id::BringAllToFront => self.system(SystemAct::BringAllToFront, window, cx),
            Id::Shortcuts => self.toggle_keys(cx),
            Id::OpenManual => {
                if !commands::MANUAL.is_empty() {
                    (self.means.open.clone())(commands::MANUAL, cx);
                }
            }
            Id::SendFeedback => self.show_feedback(window, cx),
            Id::OpenAppMenu => self.toggle_app_menu(window, cx),
        }
    }

    /// Asks the system for one of the things only it does.
    pub(crate) fn system(&mut self, act: SystemAct, window: &mut Window, cx: &mut Context<Self>) {
        (self.means.system.clone())(act, window, cx);
    }

    /// Close Window: what the window's own close button does. Where closing
    /// hides or keeps, the window goes out of view and all of it goes on.
    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_frame_of(window, cx);
        self.prepare_to_close(cx);
        let closing = self.closing();
        #[cfg(target_os = "linux")]
        let stow = || self.stow(window);
        // Closing keeps the window on Linux alone.
        #[cfg(not(target_os = "linux"))]
        let stow = || false;
        if let Some(act) = close_act(closing, stow) {
            self.system(act, window, cx);
        }
    }

    /// Whether something stands over the panes that asks for an answer or has
    /// a field of its own, Go to… with the rest: no command opens anything
    /// under it.
    pub(super) fn covered(&self) -> bool {
        self.stands(&[Layer::GoTo]) || self.over_panes()
    }

    /// Whether something hides the panes or a part of them, a menu too: what
    /// is drawn under it nobody has seen.
    pub(super) fn hides_panes(&self) -> bool {
        self.covered()
            || self.stands(&[
                Layer::AppMenu,
                Layer::Keys,
                Layer::About,
                Layer::Menu,
                Layer::Usage,
            ])
    }

    /// Whether something does that Go to… does not open over: a picture at
    /// full size, a session's screen, the switcher or the question before a
    /// yard is stopped; or the panes are not there, before a yard is made or
    /// while it is away.
    fn over_panes(&self) -> bool {
        self.stands(&[
            Layer::Image,
            Layer::Screen,
            Layer::Switcher,
            Layer::StopQuestion,
            Layer::Feedback,
            Layer::Adding,
            Layer::DepotForm,
            Layer::NewGroup,
            Layer::Assign,
            Layer::Triage,
            Layer::Search,
            Layer::FirstRun,
            Layer::Away,
        ])
    }

    /// Whether hiding the list column, or showing it again, would be seen: a
    /// yard's list stands or could. The sheets' columns are their way about,
    /// Build has another in its place, a context drawer may have its room, and
    /// with nothing open the list stands whatever was chosen.
    pub(crate) fn sidebar_toggles(&self) -> bool {
        self.decides()
            && !self.sheet_open()
            && !self.list_gives_way()
            && (self.model.as_ref()).is_some_and(|m| !m.building() && m.selected().is_some())
    }

    /// Whether Decide can be shown from here: a yard's rows are there, and
    /// nothing asks for an answer first.
    fn decides(&self) -> bool {
        self.model.is_some() && !self.covered()
    }

    /// Whose conversation is in view, the open row's or the yardmaster's
    /// beside Build.
    fn talk_in_view(&self) -> Option<String> {
        if self.covered() || self.sheet_open() {
            return None;
        }
        self.open().map(|(with, _)| with)
    }

    /// The card in view, with nothing over it (`layer.rs`). A history list of
    /// Decide's has none, though the last waiting card is still the one picked
    /// under it.
    fn card_in_view(&self) -> Option<(String, u64)> {
        self.card().filter(|_| self.layer_over().is_none())
    }

    /// The card in view where its ask is open.
    fn asked_in_view(&self) -> Option<(String, u64)> {
        let open = self.model.as_ref()?.current_ask()?;
        self.card_in_view().filter(|card| *card == open)
    }

    /// The bead of the card in view, or of the parked one.
    pub(crate) fn bead_in_view(&self) -> Option<String> {
        if let Some((bead, _)) = self.card_in_view() {
            return Some(bead);
        }
        self.waiting_card().filter(|_| self.layer_over().is_none())
    }

    /// Whether a file chosen now has somewhere to go: the note of the card in
    /// view, where the card takes one, or the open conversation's draft.
    fn attaches(&self) -> bool {
        let Some(model) = self.model.as_ref() else {
            return false;
        };
        match self.card_in_view() {
            Some((bead, ask)) => {
                (self.asked_in_view().is_some() || model.aside_open(&bead, ask))
                    && model.secret(&bead, ask).is_none()
                    && model.run(&bead, ask).is_none()
                    && !model.taken_back(&bead, ask)
            }
            None => self.talk_in_view().is_some(),
        }
    }

    /// The session whose screen the open conversation's head offers.
    fn screen_offered(&self) -> Option<String> {
        let with = self.talk_in_view()?;
        self.model.as_ref()?.screen_for_crew(&with)
    }

    /// The view the open flow stands in, where the flow's pane is shown.
    fn flow_in_view(&self) -> Option<FlowView> {
        let model = self.model.as_ref()?;
        let flow = matches!(model.selected(), Some(Selected::Flow(..)))
            && self.panel.plugin.is_none()
            && !self.sheet_open()
            && !self.covered();
        flow.then(|| model.flow_view())
    }

    /// Whether the status row offers Start: a yard of this machine that does
    /// not answer, with what could start it known and nothing under way.
    fn start_offered(&self) -> bool {
        if !self.switches() {
            return false;
        }
        self.reconnecting()
            || (!self.yard_answers()
                && (!self.switch_troubles.is_empty()
                    || (!self.switch_noyard && self.switch_status.is_some())))
    }

    /// Whether the status row offers Stop: a yard of this machine that
    /// answers.
    fn stop_offered(&self) -> bool {
        self.switches()
            && self.switch_question.is_none()
            && !self.reconnecting()
            && self.yard_answers()
    }

    fn switches(&self) -> bool {
        matches!(self.switch_for(), SwitchFor::Near(_))
            && self.first_run.is_none()
            && self.switch_busy.is_none()
            && self.switch_yardr().is_some()
    }

    /// Shows the Yard view at `entry`, as a press on its row does.
    pub(crate) fn open_entry(
        &mut self,
        entry: YardEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The settings stand over a Yard view that is open under them.
        if !self.agents_shown() || self.settings_open {
            self.agents_open = false;
            self.toggle_agents(window, cx);
        }
        self.agents_entry = entry;
        self.agents_row_to = true;
        self.leave_page(cx);
        cx.notify();
    }

    /// Whether the Yard view's bands have the keys: it shows, and neither a
    /// panel nor a question of a band's stands over them.
    fn bands_have_keys(&self) -> bool {
        self.layer_over() == Some(Layer::Yard)
    }

    /// Whether space would pull a switch: an agent group's, or that of a
    /// provider whose band has one.
    fn band_switches(&self) -> bool {
        let Some(name) = self.acted_band().filter(|_| self.bands_have_keys()) else {
            return false;
        };
        match self.yard_entry() {
            YardEntry::Providers => (self.provider_band_acts().iter())
                .any(|band| band.key == name && band.switch.is_some()),
            YardEntry::Groups => true,
            _ => false,
        }
    }

    /// Whether there is a band to edit and none is being edited: with a panel
    /// open Enter saves, which an item that says Edit must not do.
    fn band_edits(&self) -> bool {
        self.bands_have_keys()
            && match self.yard_entry() {
                YardEntry::Groups => self.acted_band().is_some(),
                YardEntry::Routing => self.acted_route().is_some() || self.acted_stage().is_some(),
                YardEntry::Depots => self.acted_depot().is_some(),
                _ => false,
            }
    }

    /// Whether ⌘⌫ has something to ask about: a provider whose sign-in can
    /// go, or a route.
    fn band_removes(&self) -> bool {
        match self.yard_entry() {
            YardEntry::Routing => self.acted_route().is_some(),
            YardEntry::Depots => self.acted_depot().is_some(),
            YardEntry::Providers => self.acted_band().is_some_and(|key| {
                (self.provider_band_acts().iter())
                    .any(|band| band.key == key && !band.removes.is_empty())
            }),
            _ => false,
        }
    }

    /// Whether Enter on the card in view would send something: the pick, the
    /// words, a decline's or a secret's value. On a run it approves nothing.
    fn enter_answers(&self, cx: &App) -> bool {
        let Some(((bead, ask), model)) = self.card_in_view().zip(self.model.as_ref()) else {
            return false;
        };
        if self.reconnecting() || self.write_sending(&bead, ask).is_some() {
            return false;
        }
        let changes = || {
            model
                .decided_detail(&bead, ask, &chrono::Utc)
                .is_some_and(|d| !d.taken_line.is_empty() && !d.changing)
        };
        self.giving().is_some()
            || self.declines(&bead, ask)
            || model
                .answer_action(&bead, ask, &self.line.read(cx).value())
                .is_some()
            || changes()
    }

    /// Whether the card in view offers an approval that can be given now:
    /// what [`Footplate::approve`] asks before its gate.
    fn card_approves(&self) -> bool {
        self.card_in_view().is_some_and(|(bead, ask)| {
            self.approvable_for(&bead, ask).is_some()
                && !self.declines(&bead, ask)
                && !self.approve_elsewhere.contains(&(bead.clone(), ask))
                && self.approving.is_none()
                && self.write_sending(&bead, ask).is_none()
                && self.client.is_some()
                && !self.reconnecting()
                && !matches!(self.card_approval(&bead, ask), Approval::Nowhere)
        })
    }

    /// Whether the card in view ran out and can be asked for again now.
    fn card_asks_again(&self) -> bool {
        self.card_in_view()
            .is_some_and(|(bead, ask)| self.asks_again(&bead, ask))
    }

    /// Whether the card in view has a line for words that `i` goes to: a
    /// parked bead's where it has a move to note, and an ask's but a run's,
    /// one taken back, one approved in a terminal and an answered one before
    /// another pick stands on it.
    fn card_takes_words(&self, cx: &App) -> bool {
        if self.layer_over().is_some() {
            return false;
        }
        if self.waiting_card().is_some() {
            return self.waiting_moves() > 0;
        }
        let Some((bead, ask)) = self.card() else {
            return false;
        };
        if (self.model.as_ref()).is_some_and(|m| m.taken_back(&bead, ask)) {
            return false;
        }
        self.declines(&bead, ask)
            || match self.card_approval(&bead, ask) {
                Approval::TypeBack => true,
                Approval::Nowhere => false,
                _ => !self.run_card() && !self.words_want_pick(&bead, ask, cx),
            }
    }

    /// ⌘Z where no field has it: the last route or group change taken back in
    /// the Yard view, Build's last write where it stands, and elsewhere the
    /// last answer opened again. What a standing toast offers goes first.
    pub(crate) fn take_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // People & Access has no write of its own to take back: there it is
        // the last answer, as over a card.
        if self.people_shown().is_some() {
            return self.answer_back(window, cx);
        }
        if self.depots_shown() {
            return self.undo_depot_save(cx);
        }
        // What waits on the line is newer than what Build wrote before it.
        if self.toast_undo().is_none() && self.draft_undoes() {
            return self.draft_undo(cx);
        }
        match (self.agents_shown(), self.routes_walked()) {
            (true, true) => self.undo_route_save(cx),
            (true, false) => self.undo_group_save(cx),
            _ => match self.toast_undo().is_none().then(|| self.build_undoes()) {
                Some(Some(undo)) => {
                    let act = NoticeAct::Undo(undo.clone());
                    self.perform_notice_act(act, window, cx)
                }
                _ => self.answer_back(window, cx),
            },
        }
    }

    /// Whether ⌘Z reaches [`Footplate::answer_back`]: no field has the keys
    /// and nothing stands over the panes, but for People & Access.
    pub(crate) fn takes_back(&self, window: &Window, cx: &App) -> bool {
        let context = self.key_context(window, cx);
        match self.people_shown() {
            Some(_) => self.bands_have_keys() && context == AGENTS_CONTEXT,
            None => self.layer_over().is_none() && context == NO_LINE_CONTEXT,
        }
    }

    /// What the toast that stands offers to undo.
    fn toast_undo(&self) -> Option<&Undo> {
        match self.model.as_ref()?.notice.act.as_ref()? {
            act @ NoticeAct::Undo(undo) if self.can_act(act) => Some(undo),
            _ => None,
        }
    }

    /// What Edit's Undo would take back, in the words its title has after
    /// "Undo": a write that [`Footplate::take_back`] reverses. The last answer
    /// is none, since ⌘Z opens it and reverses nothing: its row is the Card
    /// menu's. None either where the keys go to something else.
    pub(crate) fn undo_stands(&self, window: &Window, cx: &App) -> Option<&'static str> {
        // Elsewhere it is what a standing toast offers to undo, or the last
        // write of Build's where Build stands.
        if self.takes_back(window, cx) {
            return match self.model.as_ref()?.notice.act.as_ref() {
                // While it cannot be made (`can_act`) the row is dim: the key
                // does as little.
                Some(act @ NoticeAct::Undo(undo)) => self.can_act(act).then(|| undo.name()),
                // Build's own is no page's over it.
                _ if self.people_shown().is_some() => None,
                _ if self.draft_undoes() => Some("Line Change"),
                _ => self.build_undoes().map(Undo::name),
            };
        }
        if !self.bands_have_keys() || self.key_context(window, cx) != AGENTS_CONTEXT {
            return None;
        }
        if self.depots_shown() {
            return self.depots.undo.as_ref().map(|_| "Depot Change");
        }
        match self.routes_walked() {
            true => self.agents_route_saved.as_ref().map(|_| "Route Change"),
            false => self.agents_saved.as_ref().map(|_| "Group Change"),
        }
    }

    /// What the menus are drawn from now.
    pub(crate) fn bar(&self, window: &Window, cx: &App) -> Bar {
        let whole = |(bead, ask): (String, u64)| {
            let model = self.model.as_ref();
            model.is_some_and(|m| m.expanded().contains(&(bead, ask)))
        };
        Bar {
            mac: self.means.apple,
            yards: (self.settings.yards.iter())
                .map(|yard| yard.name.clone())
                .collect(),
            places: (self.plugin_rail().iter())
                .map(|view| view.label().to_string())
                .collect(),
            look: self.settings.look,
            key_hints: self.hints(),
            sidebar_hidden: self.settings.sidebar_hidden,
            context_shown: self.context.is_some(),
            fullscreen: window.is_fullscreen(),
            voice: self.voice.is_some(),
            flow_view: self.flow_in_view(),
            routing: self.routes_walked(),
            routing_depot: self.routes_walked() && self.depot_routed().is_some(),
            depots: self.depots_shown(),
            card_whole: self.card_in_view().is_some_and(whole),
            card_ran_out: (self.card_in_view()).is_some_and(|(bead, ask)| self.ran_out(&bead, ask)),
            undo: self.undo_stands(window, cx),
            feedback: self.means.feedback.is_some(),
        }
    }

    /// The name of what is shown, for the system's title: a sheet's, or the
    /// rail's place.
    fn place_name(&self) -> String {
        if self.settings_open {
            return "Settings".to_string();
        }
        if self.agents_shown() {
            return "Yard".to_string();
        }
        if self.pages_shown() {
            return "Pages".to_string();
        }
        if self.work_shown() {
            return "Work".to_string();
        }
        match &self.model {
            // The rail stands while the yard reconnects, and not while it is
            // away or a yard is being made.
            Some(_) if self.first_run.is_none() && (self.down.is_none() || self.reconnecting()) => {
                self.rail_view().label().to_string()
            }
            _ => String::new(),
        }
    }

    /// Tells the system what the window shows, as each frame begins: its
    /// title, for Mission Control and the Window menu, and on a Mac the menus
    /// and the Dock's. Each is told only of a change: gpui keeps the actions
    /// of every bar it was given.
    pub(crate) fn sync_app_menus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = commands::window_title(&self.place_name(), &self.yard);
        if self.told_title != title {
            window.set_window_title(&title);
            self.told_title = title;
        }
        let bar = self.bar(window, cx);
        if bar.mac && self.told_bar.as_ref() != Some(&bar) {
            cx.set_menus(commands::gpui_menus(&bar));
            cx.set_dock_menu(commands::dock(&bar));
            self.told_bar = Some(bar);
        }
    }
}
