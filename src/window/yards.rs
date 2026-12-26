//! The yards' views: the switcher with its rows, the settings' row of each
//! yard, pairing and signing in, the row under the open yard's name that says
//! how it stands, and the away screen; and what the yardr of the open yard's
//! home is asked for on the Yard view's pages, its operator settings and
//! whether it starts at login.

use std::path::Path;

use gpui::{
    AnyElement, Context, Div, Focusable, FontWeight, SharedString, Window, div, prelude::*, px,
    relative, rems,
};
use gpui_kit::component::{Icon, IconName, Sizable as _, button::Button};

use super::Footplate;
use super::add_yard::in_dialog;
use super::agents::{
    CONFIRM_TALL, MenuAct, MenuEntry, MenuMore, Question, confirm_popover, dots_control, kit_hang,
    kit_hang_aligned, menu_frame_through, menu_on_right_press,
};
use super::ask::{OutsideKind, PAIRING_GIVES, read_label};
use super::chrome::{fault_line, field_row, noted, setting_help, under_row};
use super::commands;
use super::find_yard::{Found, machine_head, none_found};
use super::keys::{self, MAC, spell};
use super::layer::Layer;
use super::metrics::{
    ALONE_WIDTH, HEAD_INSET, HEAD_TRAIL, LIST, PANE_HEAD, PANE_SIDE, RADIUS_CONTROL, RAIL,
    ROW_LAMP, ROW_ONE, STATUS_ROW,
};
use super::number_key;
use super::state::{
    Adding, Away, Counts, Fix, FixAct, LoginDid, NOTHING_WAITS, OperatorBusy, Standing, Status,
    SwitchBusy, SwitchFor, SwitchRead, SwitchState, YardIdentity, channel_of, code_of,
    pairing_failure, yard_of,
};
use super::ui::{
    self, Level, MarkShape, button_bezel, button_filled, button_plain, floating, group, group_row,
    in_row, keys_hint, kit_link, measure, pane_head, scrolls, set_input_value, setting_note,
    status_mark, text_measured, tip_of, tip_words, tipped, tipped_row, yard_mark,
};
use super::words::begun;
use super::yard::LOGIN;
use crate::api::{self, Address, Client};
use crate::e2e;
use crate::fetch;
use crate::model::{self, Entry, Mode, Model, Selected};
use crate::session;
use crate::settings;
use crate::setup;
use crate::theme::{LINE_QUESTION, Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, TYPE_QUESTION};
use crate::yard;

impl Footplate {
    /// Which yard the window shows, in words: the whole telling, as the
    /// settings say it. The rail's tile has its name.
    pub(crate) fn which_yard(&self) -> String {
        let opened = self.settings.opened();
        match (self.env.address(&self.settings), &self.said) {
            (Some(address), Some(me)) => {
                let yard = match self.env.yard.is_none() && opened.is_hosted() {
                    true => match opened.member() {
                        Some((owner, _)) => {
                            format!("{} — member of {}'s yard", me.yard, owner)
                        }
                        None => me.yard.clone(),
                    },
                    false => me.yard.clone(),
                };
                let mut told =
                    format!("the yard {yard} at {address}, as its device {}", me.said_by);
                if self.env.yard.is_none() && opened.is_hosted() && !opened.account.is_empty() {
                    told.push_str(&format!(", signed in as {}", opened.account));
                }
                told
            }
            (Some(address), None) => format!("the yard at {address}"),
            (None, _) if opened.socket.is_empty() => "this machine's yard".to_string(),
            (None, _) => format!("the yard at the socket {}", opened.socket),
        }
    }
    /// Which yard the away screen names, short: the open one by the name
    /// the switcher lists it under, or the whole telling of the one yard
    /// the environment names. The whole telling stands in the settings.
    pub(crate) fn which_yard_short(&self) -> String {
        match self.env.yard {
            Some(_) => self.which_yard(),
            None => self
                .settings
                .yard(&self.yard)
                .map(|yard| yard.title())
                .unwrap_or_else(|| self.yard.clone()),
        }
    }
    pub(crate) fn yard_identity(&self, name: &str) -> Option<YardIdentity> {
        match &self.env.yard {
            Some(address) => Some(YardIdentity::Environment(
                address.clone(),
                self.env.token_file.clone(),
            )),
            None => self.settings.yard(name).cloned().map(YardIdentity::Listed),
        }
    }

    /// What the yard that is followed as `session` is called now: words that
    /// were written in it for a card go back to it by that, where it was given
    /// another name meanwhile. One followed no more has them by the name
    /// `yard` it had, where what is listed there reaches the yard it `was`,
    /// and none where it does not.
    pub(crate) fn written_in(
        &self,
        session: u64,
        yard: &str,
        was: &Option<YardIdentity>,
    ) -> Option<String> {
        self.yard_in(session)
            .or_else(|| (self.yard_identity(yard) == *was).then(|| yard.to_string()))
    }

    /// What the yard that is followed as `session` is called, the open one or
    /// one that is held.
    pub(crate) fn yard_in(&self, session: u64) -> Option<String> {
        if session == self.session {
            return Some(self.yard.clone());
        }
        let held = (self.held.iter()).find(|(_, held)| held.session == session);
        held.map(|(name, _)| name.clone())
    }

    /// The switcher's list under the yard's name, or no longer: the yards
    /// the settings list, to open one of. While it shows, the window
    /// holds the keys, on the row of the open yard first. With one yard
    /// named by the environment there is nothing to switch between. A
    /// yard that is away has the list as any other: it is how the person
    /// leaves it.
    pub(crate) fn toggle_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_search(window, cx);
        cx.notify();
        if self.switching.take().is_some() {
            let conversation = self.model.as_ref().and_then(|m| m.selected_conversation());
            let focus = match conversation {
                // A yard that is away draws no line to type in, but one
                // that is reconnecting keeps its own.
                Some(_) if !self.row_covered() && (self.down.is_none() || self.reconnecting()) => {
                    self.line.focus_handle(cx)
                }
                _ => self.focus.clone(),
            };
            return window.focus(&focus, cx);
        }
        // Nor does the list open under what is asked for a yard.
        if self.env.yard.is_some() || in_dialog(self.adding.as_ref()) {
            return;
        }
        // Nor beside a question of the settings.
        self.drop_removals();
        let yards = &self.settings.yards;
        let open = yards.iter().position(|yard| yard.name == self.yard);
        self.switching = Some(open.unwrap_or(0));
        window.focus(&self.focus.clone(), cx);
        self.stand_finder(window, cx);
    }
    /// A press outside the switcher's list shuts it by the path esc takes,
    /// so the focus lands where esc lands it, and is no press on what
    /// stands under it. A press let through would reach the chip, whose
    /// click toggles: the list would open again as the press shut it. It
    /// would also reach the window's own press, which takes the focus off
    /// the line. The cheatsheet, the About card and an open image stand
    /// over the list, and a press on one of them is theirs.
    pub(crate) fn press_outside_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The listener is the frame's, drawn while the list stood: a press
        // that comes before the next frame finds the list shut, and must
        // not open it again.
        let over = [Layer::Keys, Layer::About, Layer::Image];
        if !self.stands(&[Layer::Switcher]) || self.stands(&over) {
            return;
        }
        cx.stop_propagation();
        self.toggle_switcher(window, cx);
    }
    /// Opens the yard at place `n` of the settings' list, counted from
    /// nought: the switcher's row, and its key from anywhere.
    pub(crate) fn switch_nth(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_search(window, cx);
        if let Some(name) = self.settings.yards.get(n).map(|yard| yard.name.clone()) {
            self.switch_to(&name, window, cx);
        }
    }
    /// Shows the yard called `name` in place of the open one, as it stands:
    /// it was followed all along. It is the one to open at the next start.
    /// The keys are as on a row that is opened: the line's in a conversation,
    /// and elsewhere the window's, so that a number picks on a card. Until a
    /// yard has answered they are the line's, as when the window starts. The
    /// yard that is open already stays as it is, unless it could not be
    /// opened: that is tried again.
    pub(crate) fn switch_to(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.switching = None;
        self.shut_menu();
        cx.notify();
        if self.env.yard.is_some() || self.settings.yard(name).is_none() {
            return;
        }
        let opens = name != self.yard || self.client.is_none();
        // The yard a pairing comes to is opened: no other is while one is away.
        if opens && self.pairing {
            self.asking_again(window, cx);
            return;
        }
        window.focus(&self.line.focus_handle(cx), cx);
        if opens {
            self.keep_all_yards(name, cx);
            self.set(self.settings.clone().opening(name), cx);
            self.reopen(cx);
        }
        if self.model.is_some() {
            self.focus_row(window, cx);
        }
    }
    /// All Yards is of no one yard: where it is the chosen row, the yard
    /// called `name` opens on it too, as far down as it stands.
    fn keep_all_yards(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref().filter(|m| m.all_yards_chosen()) else {
            return;
        };
        let off = match model.selected() {
            Some(Selected::AllYards) => px(0.) - self.decision.offset().y,
            _ => px(0.),
        };
        let place = self.places.entry(name.to_string()).or_default();
        place.rows[Mode::Timetable.index()] = Some(Selected::AllYards);
        place.off = off;
        self.set(self.settings.clone().with_mode(Mode::Timetable), cx);
    }
    /// What the status row at the list's head is for the open yard: its
    /// state with Start/Stop, or none.
    pub(crate) fn switch_for(&self) -> SwitchFor {
        // Windows has no yard of this machine, and no yardr to start or
        // stop one with: a yard there is another machine's, whatever the
        // settings list.
        if self.env.yard.is_some() || !cfg!(unix) {
            return SwitchFor::Far;
        }
        let Some(entry) = self.settings.yard(&self.yard) else {
            return SwitchFor::Far;
        };
        if entry.is_far() {
            return SwitchFor::Far;
        }
        if entry.socket.is_empty() {
            return SwitchFor::Near(None);
        }
        let socket = Path::new(&entry.socket);
        let home = socket
            .file_name()
            .is_some_and(|name| name == "yard.sock")
            .then(|| socket.parent())
            .flatten()
            .filter(|home| !home.as_os_str().is_empty())
            .map(Path::to_path_buf);
        match home {
            Some(home) => SwitchFor::Near(Some(home)),
            None => SwitchFor::NoHome,
        }
    }
    /// The yardr the switch runs for the open yard: the machine's, by
    /// its whole path, on the yard's home. None where there is no switch,
    /// or yardr is not there yet.
    pub(crate) fn switch_yardr(&self) -> Option<setup::Yardr> {
        let program = self.switch_program.clone()?;
        let home = match self.switch_for() {
            SwitchFor::Near(home) => home,
            SwitchFor::Far | SwitchFor::NoHome => return None,
        };
        Some(setup::Yardr {
            program,
            home,
            path: self
                .switch_path
                .clone()
                .unwrap_or_else(|| self.means.machine.path.clone()),
            actor: None,
        })
    }
    /// Reads the switch anew: the yardr to run, and what `status` says of
    /// the open yard. Off the window's thread, as the first run's work is;
    /// an answer that comes when another yard was opened since is dropped.
    /// Nothing is read while the first run is open: it owns finding yardr
    /// then, and the yard it makes is read once it ends.
    pub(crate) fn refresh_switch(&mut self, cx: &mut Context<Self>) {
        if self.first_run.is_some() || self.switch_busy.is_some() || self.switch_reading {
            return;
        }
        let home = match self.switch_for() {
            SwitchFor::Near(home) => home,
            SwitchFor::Far | SwitchFor::NoHome => return,
        };
        let (opening, edge_told) = (self.opening, self.edge_told);
        self.switch_reading = true;
        let (find, path, program) = (
            self.means.yardr.clone(),
            self.switch_path.clone(),
            self.switch_program.clone(),
        );
        let inherited = self.means.machine.path.clone();
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let (program, note) = match program {
                        Some(program) => (program, None),
                        None => match find() {
                            Ok((program, note)) => (program, note),
                            Err(why) => return SwitchRead::NoYardr(why),
                        },
                    };
                    let mut yardr = setup::Yardr {
                        program: program.clone(),
                        home,
                        path: path.clone().unwrap_or_else(|| inherited.clone()),
                        actor: None,
                    };
                    // Doctor widens the PATH once; where it fails, status
                    // is still asked with what there is.
                    if path.is_none() {
                        let _ = yardr.needs();
                    }
                    let status = yardr.status();
                    // This reads the yard's local settings, so it is known
                    // even while the yard's server is stopped.
                    let edge = status.as_ref().is_ok().then(|| yardr.edge_status());
                    SwitchRead::Ready {
                        program,
                        path: yardr.path.clone(),
                        status,
                        edge: Box::new(edge),
                        note,
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    // Another yard's from here on: its own reading owns
                    // the flag, if it has one.
                    return;
                }
                this.switch_reading = false;
                // A connect that ended meanwhile knows better than a
                // reading that began before it.
                let mut read = read;
                if this.edge_told != edge_told
                    && let SwitchRead::Ready { edge, .. } = &mut read
                {
                    **edge = this.switch_edge.clone();
                }
                this.read_switch(read, cx);
            })
            .ok();
        })
        .detach();
    }
    /// Runs yardr's installer for the switch, on the person's word, showing
    /// what it prints, and reads the switch with the yardr it left. A
    /// failure stands in the switch's note, in the installer's words.
    pub(crate) fn install_yardr(&mut self, cx: &mut Context<Self>) {
        if self.switch_busy.is_some() {
            return;
        }
        self.switch_busy = Some(SwitchBusy::Installing);
        self.switch_note = None;
        cx.notify();
        let install = self.means.install.clone();
        let (send, progress) = async_channel::bounded(1);
        cx.spawn(async move |this, cx| {
            while let Ok(line) = progress.recv().await {
                // A line that comes late is no match for how it ended.
                let shown = this.update(cx, |this, cx| {
                    if this.switch_busy == Some(SwitchBusy::Installing) {
                        this.switch_note = Some(line);
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let installed = cx
                .background_executor()
                .spawn(async move { install(Some(send)) })
                .await;
            this.update(cx, |this, cx| {
                this.switch_busy = None;
                match installed {
                    Ok(program) => {
                        this.switch_program = Some(program);
                        this.switch_note = None;
                        this.refresh_switch(cx);
                    }
                    Err(why) => this.switch_note = Some(why),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// What a reading of the switch came to is the status row's from
    /// here on.
    pub(crate) fn read_switch(&mut self, read: SwitchRead, cx: &mut Context<Self>) {
        let mut edge_now = None;
        match read {
            SwitchRead::NoYardr(why) => {
                self.switch_program = None;
                self.switch_status = None;
                self.switch_noyard = false;
                // An installer's words stand: the switch is read again by
                // itself, and that lookup only says less.
                self.switch_note.get_or_insert(why);
            }
            SwitchRead::Ready {
                program,
                path,
                status,
                edge,
                note,
            } => {
                edge_now = *edge;
                self.switch_program = Some(program);
                self.switch_path = Some(path);
                // A reading that went through clears what an earlier one
                // could not read; what there is to know of the yardr
                // stands instead.
                self.switch_note = note;
                match status {
                    Ok(status) => {
                        self.switch_status = Some(status);
                        self.switch_noyard = false;
                    }
                    Err(setup::StatusError::NoYard) => {
                        self.switch_status = None;
                        self.switch_noyard = true;
                    }
                    Err(setup::StatusError::Failed(why)) => {
                        self.switch_status = None;
                        self.switch_noyard = false;
                        // Both stand: what there is to say of the yardr
                        // first, then status's failure, and either alone
                        // would hide why.
                        self.switch_note = Some(match self.switch_note.take() {
                            Some(note) => format!("{note} {why}"),
                            None => why,
                        });
                    }
                }
            }
        }
        self.switch_edge = edge_now.clone();
        self.read_edge(edge_now, cx);
        // Agents & you stands on the yard this read: its operator settings
        // are read now that yardr is there to run.
        self.read_operator(cx);
        cx.notify();
    }
    /// The open yard is another: what the switch said of the last is
    /// gone. The yardr and the PATH stay: they are the window's.
    pub(crate) fn switch_reset(&mut self) {
        self.switch_status = None;
        self.switch_noyard = false;
        self.switch_reading = false;
        self.switch_busy = None;
        self.switch_troubles = Vec::new();
        self.switch_note = None;
        self.login_said = None;
        self.switch_question = None;
        self.switch_edge = None;
        self.leave_edge();
        if let Some(model) = self.model.as_mut() {
            model.edge_forgotten();
        }
    }
    /// Whether the open yard is proven to be a stopped one: its home
    /// holds a yard, and nothing answers there.
    pub(crate) fn yard_is_stopped(&self) -> bool {
        self.down.is_some() && self.switch_status.is_some()
    }
    /// Whether the open yard answered in this run and is away now, asked
    /// again every few seconds: its rows and its open row stay on screen
    /// as last seen, marked stale by the one quiet line, and its sends
    /// are held until it answers. A yard never reached, one that no
    /// longer lets this device in, and one that could not be opened keep
    /// the away screen, which says what to do.
    pub(crate) fn reconnecting(&self) -> bool {
        self.down.is_some() && self.model.is_some() && self.away == Away::Trying
    }
    /// Whether what the person has up stands: the yard answers, or it is
    /// being reconnected to and what was there stays as it was left. No
    /// view gives way to another for a yard that is being replaced.
    pub(crate) fn keeps_view(&self) -> bool {
        self.down.is_none() || self.reconnecting()
    }
    /// Whether the open yard is a stopped one of this machine that is
    /// reconnecting: the last reading says neither its server nor its
    /// daemon runs. Its row reads Stopped, not Reconnecting: the
    /// reading says what to start.
    pub(crate) fn stopped_while_reconnecting(&self) -> bool {
        self.reconnecting()
            && matches!(self.switch_for(), SwitchFor::Near(_))
            && matches!(
                self.switch_status.as_ref(),
                Some(status) if !status.server_running() && !status.daemon_running()
            )
    }
    /// Looks for the switch's yardr again, after there was none.
    pub(crate) fn switch_retry(&mut self, cx: &mut Context<Self>) {
        self.switch_note = None;
        self.refresh_switch(cx);
        cx.notify();
    }
    /// "Start at login", switched `on`. On is `up --login`: the login
    /// services are installed, and a yard that is stopped is started.
    /// Off removes the daemon's service; the daemon the service ran is
    /// stopped with it, and started again where the yard runs. What went
    /// is the switch's from here on; what could not be is said. A click
    /// on what it already is does nothing.
    pub(crate) fn set_login(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        if self.switch_busy.is_some() {
            return;
        }
        let is = self
            .switch_status
            .as_ref()
            .is_some_and(|status| status.starts_at_login());
        if is == on {
            return;
        }
        self.switch_busy = Some(SwitchBusy::Login);
        self.switch_note = None;
        self.login_said = None;
        // What yardr could not start or install the last time is asked of it
        // again, and is said no longer: the toast of it waits for no answer.
        if on {
            self.troubles_healed();
            if let Some(model) = self.model.as_mut()
                && model.notice.sent
            {
                model.notice = model::Notice::default();
            }
        }
        cx.notify();
        let (opening, running) = (self.opening, self.down.is_none());
        cx.spawn(async move |this, cx| {
            let did = cx
                .background_executor()
                .spawn(async move {
                    match on {
                        true => LoginDid::Checked(yardr.up_login()),
                        false => LoginDid::Unchecked(yardr.daemon_uninstall()),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    return;
                }
                this.switch_busy = None;
                match did {
                    LoginDid::Checked(Ok(up)) => {
                        let mut failed: Vec<String> = up
                            .login
                            .iter()
                            .filter(|unit| unit.error.is_some())
                            .map(|unit| unit.said())
                            .collect();
                        // It starts a stopped yard as well: what did not
                        // start is said as Start says it, and last, where
                        // `troubles_healed` takes it off again.
                        if !up.up {
                            this.switch_troubles = up.not_started();
                            if this.model.is_some() {
                                failed.extend(this.switch_troubles.clone());
                            }
                        }
                        if !failed.is_empty() {
                            this.login_told(model::Notice::sent(failed.join("\n")), cx);
                        }
                    }
                    LoginDid::Checked(Err(why)) => {
                        this.login_told(model::Notice::sent(why), cx);
                    }
                    LoginDid::Unchecked(Ok(uninstalled)) => {
                        if uninstalled.removed && uninstalled.unloaded && running {
                            this.start_yard(cx);
                        }
                        let said = match uninstalled.removed {
                            true => "The daemon's login service is removed. herdr's server still starts at login: its service is shared by every yard on this machine, and yardr removes it only once the yard is stopped.",
                            false => "No login service was installed.",
                        };
                        this.login_told(model::Notice::done(said.to_string()), cx);
                    }
                    LoginDid::Unchecked(Err(why)) => {
                        this.login_told(model::Notice::sent(why), cx);
                    }
                }
                this.refresh_switch(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// Says what a change of "Start at login" came to: over the window, or
    /// under the switch where no yard was read, since no toast stands then.
    fn login_told(&mut self, notice: model::Notice, cx: &mut Context<Self>) {
        match self.model.is_some() {
            true => self.say_in(self.session, notice, cx),
            false => self.login_said = Some(notice),
        }
    }
    /// Reads Agents & you anew: the near yard's operator settings, as the
    /// setup reads doctor. Off the window's thread; an answer that comes
    /// when another yard was opened since is dropped. Nothing is read
    /// unless the Yard view shows the entry, or for a yard at an address.
    pub(crate) fn read_operator(&mut self, cx: &mut Context<Self>) {
        if !self.agents_you_shown()
            || self.operator_busy.is_some()
            || self.operator_read
            || !self.model.as_ref().is_some_and(Model::is_operator)
        {
            return;
        }
        if !matches!(self.switch_for(), SwitchFor::Near(_)) {
            return;
        }
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        self.operator_busy = Some(OperatorBusy::Reading);
        self.operator_said = None;
        cx.notify();
        let opening = self.opening;
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move { yardr.operator() })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    return;
                }
                this.operator_busy = None;
                match read {
                    Ok(operator) => {
                        // Unset, or newer than this footplate: the setup's
                        // default, the most guidance.
                        this.operator_style = setup::style_at(&operator.style).unwrap_or(0);
                        let note = operator.note.clone();
                        set_input_value(this.handle, &this.operator_about, note, cx);
                        this.operator_kept = operator;
                        this.operator_read = true;
                    }
                    Err(why) => this.operator_said = Some(why),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// A press on a style: it stands chosen and is saved at once, with the
    /// line about the operator as the yard keeps it. While a save is
    /// underway it waits for its end; the style that is kept asks nothing.
    pub(crate) fn pick_operator_style(&mut self, at: usize, cx: &mut Context<Self>) {
        let key = setup::STYLES[at].0;
        if !self.operator_read || self.operator_busy == Some(OperatorBusy::Reading) {
            return;
        }
        // The press can be what took the person out of the line about them,
        // whose save is then on its way: the style follows it.
        if self.operator_busy == Some(OperatorBusy::Saving) {
            self.operator_style = at;
            self.operator_next = Some(at);
            cx.notify();
            return;
        }
        if self.operator_kept.style == key {
            return;
        }
        let settings = setup::OperatorSettings {
            style: key.to_string(),
            note: self.operator_kept.note.clone(),
        };
        self.save_operator(settings, false, cx);
    }
    /// Saves the line about the operator that is typed, with the style as it
    /// stands. An emptied line unsets the note.
    pub(crate) fn save_operator_about(&mut self, cx: &mut Context<Self>) {
        let settings = setup::OperatorSettings {
            style: setup::STYLES[self.operator_style].0.to_string(),
            note: self.operator_about.read(cx).value().trim().to_string(),
        };
        self.save_operator(settings, true, cx);
    }
    /// Saves the operator's settings, `about` where it is the line that was
    /// changed. What came of it stands under what was changed: a change
    /// reaches the next session, and a refused style goes back to the one
    /// the yard keeps, while a refused line stays as it was typed.
    fn save_operator(
        &mut self,
        settings: setup::OperatorSettings,
        about: bool,
        cx: &mut Context<Self>,
    ) {
        if self.operator_busy.is_some()
            || !self.operator_read
            || !self.model.as_ref().is_some_and(Model::is_operator)
        {
            return;
        }
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        self.operator_style = setup::style_at(&settings.style).unwrap_or(0);
        self.operator_busy = Some(OperatorBusy::Saving);
        self.operator_said = None;
        cx.notify();
        let opening = self.opening;
        cx.spawn(async move |this, cx| {
            let (saved, settings) = cx
                .background_executor()
                .spawn(async move {
                    let saved = yardr.set_operator(&settings.style, &settings.note);
                    (saved, settings)
                })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    return;
                }
                this.operator_busy = None;
                this.operator_about_said = about;
                this.operator_refused = saved.is_err();
                this.operator_said = Some(match saved {
                    Ok(()) => {
                        this.operator_kept = settings;
                        "Saved. The next session picks it up.".to_string()
                    }
                    Err(why) => {
                        this.operator_style =
                            setup::style_at(&this.operator_kept.style).unwrap_or(0);
                        why
                    }
                });
                if let Some(at) = this.operator_next.take() {
                    this.pick_operator_style(at, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// Tries Agents & you again, after it could not be read: yardr
    /// itself first, where it could not be had.
    pub(crate) fn operator_retry(&mut self, cx: &mut Context<Self>) {
        if self.switch_program.is_none() {
            self.switch_retry(cx);
        }
        self.operator_said = None;
        self.read_operator(cx);
        cx.notify();
    }
    /// The open yard is another: what Agents & you said of the last is
    /// gone, and the yard's own are read anew once the entry shows.
    pub(crate) fn agents_reset(&mut self, cx: &mut Context<Self>) {
        self.operator_style = 0;
        set_input_value(self.handle, &self.operator_about, String::new(), cx);
        self.operator_busy = None;
        self.operator_read = false;
        self.operator_said = None;
        self.operator_kept = setup::OperatorSettings::default();
        self.operator_next = None;
        // The yard's switches' confirm and changes are that yard's.
        self.yard_switch_confirm = None;
        self.yard_switch_busy.clear();
        // A pull belongs to the yard that was open when it was sent. Its
        // answer can arrive after another yard is shown, where its group
        // name might be the same.
        self.agents_pulled = None;
        // So do a group's Edit and the undo of its last save.
        self.agents_editing = None;
        self.agents_saved = None;
        // So does what a crew member was to switch to.
        self.crew_run = None;
        self.agents_undo_failed = None;
        // And a route's panel, popover and undo.
        self.agents_route_editing = None;
        self.agents_route_confirm = None;
        self.agents_route_saved = None;
        self.agents_route_failed = None;
        // The depots, with what is asked for one, are that yard's.
        self.depots.reset();
        // So are the beads that a line is asked for.
        self.assign = None;
        self.assign_back = None;
        // The Providers switch is scoped to that yard too; its late answer
        // is ignored with the old session, so do not carry its pulled state.
        self.providers_pulled = None;
        // The Invite form goes with what was typed: the card would be filed
        // in the yard shown now, whose keys it would hold unseen.
        self.shut_invite(None, cx);
    }

    /// The open yard is another: what Telemetry said of the last is gone
    /// with it. The preview itself is the model's, and goes with the
    /// yard's own.
    pub(crate) fn telemetry_reset(&mut self) {
        self.telemetry_busy = None;
        self.telemetry_said = None;
        self.telemetry_copied = None;
    }
    /// The device of the yard called `name` is to be paired again: the
    /// dialog, with a code to type for that yard's address. From where a
    /// yard said this device is not let in, it is the open one.
    pub(crate) fn pair_again(
        &mut self,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.asking_again(window, cx) {
            return;
        }
        self.code
            .update(cx, |input, cx| input.set_value("", window, cx));
        let name = name.unwrap_or_else(|| self.yard.clone());
        self.ask_yard(Adding::Again(name), &self.code.clone(), window, cx);
    }
    /// Opens the member yard's pairing form for a QR the operator opened on
    /// the yard's own screen. A pairing opened by the edge cannot give the
    /// device the pinned key this form requires.
    pub(crate) fn pair_this_device(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.env.yard.is_some() {
            return;
        }
        self.pair_again(Some(name.to_string()), window, cx);
    }
    /// The hosted yard called `name` is to be signed in again: the
    /// dialog, with the Kratos account's email and password to type for
    /// that yard's address. From where the edge no longer knows the
    /// session, it is the open one. The email stands filled where the yard
    /// names its account.
    pub(crate) fn sign_in_again(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.env.yard.is_some() || self.asking_again(window, cx) {
            return;
        }
        let account = self
            .settings
            .yard(name)
            .map(|yard| yard.account.clone())
            .unwrap_or_default();
        self.email
            .update(cx, |input, cx| input.set_value(&account, window, cx));
        self.password
            .update(cx, |input, cx| input.set_value("", window, cx));
        let asked = Adding::SignInAgain(name.to_string());
        self.ask_yard(asked, &self.email.clone(), window, cx);
    }
    /// Sends the code that is typed to the yard it is for, and opens that
    /// yard as the device the code was for: a yard that is added, at the
    /// address that is typed, or one of the list whose device is paired
    /// again. The token goes into that yard's own file and no other's. At
    /// a hosted yard of the list the session rides beside the code, and
    /// where it cannot be read that is said instead of pairing, naming
    /// which of the account's yards where the pairing's QR code or the
    /// yard names one; the yard names it from here on where the QR code
    /// did. What keeps a yard out of the list is said before anything is
    /// sent, and so is a token file that cannot be written: a code is used
    /// up by the yard it is sent to.
    pub(crate) fn pair(&mut self, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in {
            return;
        }
        let Some(adding) = self.adding.clone() else {
            return;
        };
        cx.notify();
        let kept = self.kept.clone();
        let (address, code) = (self.address.read(cx).value(), self.code.read(cx).value());
        let (address, code) = (address.as_str(), code.as_str());
        // Which of the account's yards a pairing of a hosted yard is for,
        // where what was typed for its code holds the edge QR code's
        // third segment. A pairing that fails names nothing.
        let payload = match &adding {
            Adding::Again(name)
                if self
                    .settings
                    .yard(name)
                    .is_some_and(|yard| yard.is_hosted()) =>
            {
                yard_of(code)
            }
            _ => None,
        };
        // The yard's channel key, where the pairing's QR text holds it
        // as its fourth field: in the address of a yard that is added,
        // or in what was typed for the code of one of the list. A field
        // that is no channel key is refused here, before anything is
        // sent, and the code is still good.
        let channel = match &adding {
            Adding::Far => yard::pairing_text(address, code).channel,
            _ => channel_of(code),
        };
        let channel = match channel {
            Some(text) => match e2e::parse_channel_public(&text) {
                Ok(key) => Some(key),
                Err(_) => {
                    self.yard_said = Some(
                        "That is no channel key: a pairing's fourth field is the yard's key. Nothing was sent, and the code is still good: paste the full QR with all four fields."
                            .to_string(),
                    );
                    return;
                }
            },
            None => None,
        };
        // A member's code is one the edge handed out: the router reads and
        // returns it, so the edge knows the password a PAKE would run on
        // and could sit in the run as either end. Only the QR an operator
        // opens on the yard's own screen seals a member's device, so a
        // typed code, or a QR without its key, is refused here, before
        // anything is sent, and it is still good. The run goes to the yard
        // the third segment names where one is typed, else the yard's own,
        // so either naming another account's yard refuses it.
        let member = match &adding {
            Adding::Again(name) => self.settings.yard(name).is_some_and(|yard| {
                yard.member().is_some()
                    || payload.as_ref().is_some_and(|named| {
                        api::member_yard(named)
                            .is_some_and(|(owner, _)| owner != yard.handle.trim())
                    })
            }),
            _ => false,
        };
        if member && channel.is_none() {
            self.yard_said = Some(
                "Pairing from this page cannot seal the app: the edge reads the code it gives a member. Ask the yard's operator to open a pairing QR on the yard's own screen, then paste the full QR here. Nothing was sent, and the code is still good.".to_string(),
            );
            return;
        }
        // The yard's address, the code, the file its token goes in, and
        // the settings once it is paired.
        let asked = match (&self.env.yard, &adding) {
            (_, Adding::Near)
            | (_, Adding::Hosted)
            | (_, Adding::SignInAgain(_))
            | (_, Adding::Rename(_)) => return,
            // The environment's yard is the one there is, and its token's
            // file the environment's.
            (Some(address), _) => self
                .env
                .token_of(&self.settings, "", kept.as_deref())
                .map(|file| (address.clone(), code_of(code), file, self.settings.clone())),
            (None, Adding::Again(name)) => self
                .env
                .token_of(&self.settings, name, kept.as_deref())
                .map(|file| {
                    let listed = self.settings.yard(name);
                    let address = listed.map(|yard| yard.address.clone()).unwrap_or_default();
                    let settings = self.settings.clone().opening(name);
                    (address, code_of(code), file, settings)
                }),
            (None, Adding::Far) => {
                let (address, code) = yard::typed(address, code);
                // Called by its address's host where no name is typed.
                let name = match self.yard_name.read(cx).value().trim() {
                    "" => settings::host_of(&address),
                    name => name.to_string(),
                };
                let token_file = self.settings.token_name(&name, kept.as_deref());
                let yard = settings::Yard::far(&name, &address, &token_file);
                let settings = self.settings.clone();
                settings
                    .with_yard(None, yard, kept.as_deref())
                    .and_then(|settings| {
                        let file = yard::token_path(&token_file, kept.as_deref())?;
                        Ok((address, code, file, settings.opening(&name)))
                    })
            }
        };
        let parsed = asked.and_then(|(text, code, file, settings)| {
            Ok((Address::parse(&text)?, code, file, settings))
        });
        let (address, code, file, settings) = match parsed {
            Ok(asked) => asked,
            Err(why) => {
                self.yard_said = Some(why);
                return;
            }
        };
        if code.is_empty() {
            self.yard_said = Some(
                "A code is wanted. The yard's operator opens a pairing and gives you its code: yardr user device pair <user> <device>"
                    .to_string(),
            );
            return;
        }
        // Pairing a hosted yard of the list again: the code is the edge's
        // to let through, with the session beside it.
        let session: Result<Option<String>, String> = match &adding {
            Adding::Again(name) => self
                .env
                .session_of(&self.settings, name, kept.as_deref())
                .and_then(|file| {
                    file.map(|file| yard::session_for(&file, &address))
                        .transpose()
                }),
            _ => Ok(None),
        };
        let session = match session {
            Ok(session) => session,
            Err(why) => {
                self.yard_said = Some(why);
                return;
            }
        };
        // Which of the account's yards the code goes to: the pairing's QR
        // code names one where it holds a third segment, else the yard's
        // own. A yard reached direct names none.
        let edge_yard = match &adding {
            Adding::Again(name) => payload.clone().unwrap_or_else(|| {
                self.settings
                    .yard(name)
                    .map(|yard| yard.edge_yard.clone())
                    .unwrap_or_default()
            }),
            _ => String::new(),
        };
        // A hosted yard's code that arrived with no key of the yard's, a
        // code typed or read aloud, is redeemed through the PAKE: the run
        // seals this device to the yard with nothing but the code, which
        // the edge never learns (the member's, which it does, was refused
        // above). A yard reached direct keeps its code-only pairing: it
        // takes sealed calls down its link alone, so a key pinned there
        // would be pinned for nothing.
        let pake = session.is_some() && channel.is_none();
        self.pairing = true;
        self.yard_asking = Some(adding.clone());
        self.yard_said = None;
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    // The files are made ready before the code is sent:
                    // a code is used up by the yard it is sent to, and a
                    // token (or its channel key) with no file to go in
                    // is lost. A sealed pairing makes this device's key
                    // pair for the yard here, and proves it in the
                    // handshake the code rides in.
                    let place = yard::token_place(&file).map_err(|err| {
                        format!(
                            "The token file {} cannot be written ({err}). The code was not sent, and is still good: name another file for this yard's token.",
                            file.display()
                        )
                    })?;
                    let device = match (&channel, pake) {
                        (None, false) => None,
                        _ => Some(e2e::ChannelKey::generate().map_err(|why| {
                            format!("This device's channel key could not be made ({why}). The code was not sent, and is still good.")
                        })?),
                    };
                    // Keep the channel file's ready place through the
                    // redeem, so it is written before the token after the
                    // yard answers, with the key of the yard's that the
                    // pairing pins: a QR's, or the one a typed code's run
                    // answers with.
                    let channel_place = match &device {
                        Some(device) => Some(yard::channel_place(&file, &device.private).map_err(
                            |err| {
                                format!(
                                    "The channel key file {} cannot be written ({err}). The code was not sent, and is still good.",
                                    yard::key_path(&file).display()
                                )
                            },
                        )?),
                        None => None,
                    };
                    let (paired, pinned) = match (&session, &channel, &device) {
                        (Some(session), Some(yard_key), Some(device)) => (
                            api::pair_hosted_sealed(
                                &address,
                                &code,
                                session,
                                &edge_yard,
                                &device.private,
                                yard_key,
                            )
                            .map_err(pairing_failure)?,
                            Some(*yard_key),
                        ),
                        (None, Some(yard_key), Some(device)) => (
                            api::pair_sealed(&address, &code, &device.private, yard_key)
                                .map_err(|err| err.to_string())?,
                            Some(*yard_key),
                        ),
                        (Some(session), None, Some(device)) => {
                            let (paired, yard_key) =
                                api::pair_hosted_pake(&address, &code, session, &edge_yard, device)
                                    .map_err(pairing_failure)?;
                            (paired, Some(yard_key))
                        }
                        (None, None, None) => (
                            api::pair(&address, &code).map_err(|err| err.to_string())?,
                            None,
                        ),
                        // A key and its device are made together, and a
                        // hosted yard's code with no key of its own runs
                        // the PAKE: no code is redeemed plain at an edge.
                        _ => unreachable!("a device key is made where a key is pinned"),
                    };
                    yard::keep_pair(
                        place,
                        channel_place.zip(pinned),
                        &paired.token,
                        &address,
                    )
                    .map_err(
                        |err| match err {
                            yard::PairingKeepError::Channel(err) => format!(
                                "The yard gave this device its token, but its channel key could not be kept in {} ({err}). The new token was not written. Remove this device from the yard (yardr user device rm {} {}) and open another pairing.",
                                yard::key_path(&file).display(),
                                paired.user,
                                paired.device
                            ),
                            yard::PairingKeepError::Token(err) => format!(
                                "The yard gave this device its token, and {} could not be written ({err}). The token is lost: its operator removes the device (yardr user device rm {} {}) and opens another pairing.",
                                file.display(),
                                paired.user,
                                paired.device
                            ),
                        },
                    )?;
                    Ok::<_, String>(format!(
                        "Paired: this is the device {} of {} in the yard {}.{}",
                        paired.device,
                        paired.user,
                        paired.yard,
                        // A yard reached direct pins a key as well (a QR's
                        // fourth field) and is called plain: calls are
                        // sealed to a hosted yard that pinned one alone,
                        // which is `Yard::sealed`, and the yards list's row.
                        match (&session, &pinned) {
                            (Some(_), Some(_)) => " Its calls are sealed to this yard.",
                            _ => "",
                        }
                    ))
                })
                .await;
            this.update(cx, |this, cx| {
                this.pairing = false;
                this.yard_asking = None;
                cx.notify();
                match answer {
                    Ok(said) => {
                        // The code is used up.
                        set_input_value(this.handle, &this.code, String::new(), cx);
                        this.shut_adding(cx);
                        // Pairing took place in the captured yard, but
                        // ordinary settings (size, look, notifications)
                        // may have changed while its answer was away.
                        let next = match (&this.env.yard, &adding) {
                            (Some(_), _) => Some(this.settings.clone()),
                            (None, Adding::Far) => settings
                                .yard(&settings.opened().name)
                                .cloned()
                                .and_then(|yard| {
                                    let name = yard.name.clone();
                                    this.settings
                                        .clone()
                                        .with_yard(None, yard, this.kept.as_deref())
                                        .ok()
                                        .map(|settings| settings.opening(&name))
                                }),
                            (None, Adding::Again(name)) => {
                                // The pairing's QR code named which of the
                                // account's yards where it holds a third
                                // segment: the yard names it from here on,
                                // an own yard spelled with its handle as its
                                // bare name. Where it cannot stand, the
                                // pairing stands without it, with the yard's
                                // own.
                                let mut settings = this.settings.clone();
                                if let Some(named) = payload.as_ref()
                                    && let Some(mut listed) = settings.yard(name).cloned()
                                    && listed.is_hosted()
                                {
                                    let kept = api::kept_edge_yard(named, &listed.handle);
                                    if listed.edge_yard != kept {
                                        listed.edge_yard = kept;
                                        if let Ok(pinned) = settings.clone().with_yard(
                                            Some(name),
                                            listed,
                                            this.kept.as_deref(),
                                        ) {
                                            settings = pinned;
                                        }
                                    }
                                }
                                settings
                                    .yard(name)
                                    .map(|_| settings.clone().opening(name))
                            }
                            (None, Adding::Near)
                            | (None, Adding::Hosted)
                            | (None, Adding::SignInAgain(_))
                            | (None, Adding::Rename(_)) => None,
                        };
                        if let Some(settings) = next {
                            this.set(settings, cx);
                            // The token before it is not the yard's any
                            // more: the yard is opened with the new one.
                            let again = match &adding {
                                Adding::Again(name) => Some(name.as_str()),
                                _ => None,
                            };
                            this.reopen_anew(again, cx);
                            this.yard_came_to(model::Notice::done(said), cx);
                        } else {
                            this.yard_came_to(model::Notice::fault(
                                "The yard paired this device, but its settings entry is no longer there. Add it again or remove the device at the yard: yardr user device rm <user> <device>".to_string(),
                            ), cx);
                        }
                    }
                    Err(why) => this.yard_came_to(model::Notice::fault(why), cx),
                }
            })
            .ok();
        })
        .detach();
    }
    /// Signs the Kratos account in for a hosted yard: one that is added,
    /// at the address that is typed, or one of the list whose session is
    /// signed in again. The session goes into that yard's own file and no
    /// other's, and the account stands with the yard. What keeps a yard
    /// out of the list is said before anything is sent. A yard that is
    /// added is paired next with the full QR from the yard's own screen.
    /// The password is sent and then stands nowhere: not in
    /// a field, a file or a setting.
    pub(crate) fn sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in {
            return;
        }
        let Some(adding) = self.adding.clone() else {
            return;
        };
        cx.notify();
        let kept = self.kept.clone();
        // The yard's name and address, the file its session goes in, and
        // the settings once it is signed in.
        let asked = match (&self.env.yard, &adding) {
            (_, Adding::Near)
            | (_, Adding::Far)
            | (_, Adding::Again(_))
            | (_, Adding::Rename(_)) => return,
            // The environment's yard is reached direct, and is signed in
            // nowhere: its fields are never asked for.
            (Some(_), _) => return,
            (None, Adding::SignInAgain(name)) => {
                let listed = match self.settings.yard(name) {
                    Some(listed) if listed.is_hosted() => listed.clone(),
                    _ => {
                        self.yard_said = Some(format!(
                            "The yard {name} is no longer a hosted yard of the list."
                        ));
                        return;
                    }
                };
                self.env
                    .session_of(&self.settings, name, kept.as_deref())
                    .and_then(|file| {
                        file.map(|file| (listed.address.clone(), file, self.settings.clone()))
                            .ok_or_else(|| {
                                format!("The yard {name} is no longer a hosted yard of the list.")
                            })
                    })
            }
            (None, Adding::Hosted) => {
                let address = self.address.read(cx).value().trim().to_string();
                // Called by its address's host where no name is typed.
                let name = match self.yard_name.read(cx).value().trim() {
                    "" => settings::host_of(&address),
                    name => name.to_string(),
                };
                let token_file = self.settings.token_name(&name, kept.as_deref());
                let session_file = self.settings.session_name(&name, kept.as_deref());
                let mut yard = settings::Yard::hosted(&name, &address, &token_file, &session_file);
                // Which of the account's yards at the edge; empty is the
                // account's own yard. The pairing's QR code may name one
                // still, when the device is paired next.
                yard.edge_yard = self.edge_yard.read(cx).value().trim().to_string();
                let settings = self.settings.clone();
                settings
                    .with_yard(None, yard, kept.as_deref())
                    .and_then(|settings| {
                        let file = yard::token_path(&session_file, kept.as_deref())?;
                        Ok((address, file, settings.opening(&name)))
                    })
            }
        };
        let parsed =
            asked.and_then(|(text, file, settings)| Ok((Address::parse(&text)?, file, settings)));
        let (address, file, settings) = match parsed {
            Ok(asked) => asked,
            Err(why) => {
                self.yard_said = Some(why);
                return;
            }
        };
        let email = self.email.read(cx).value().trim().to_string();
        if email.is_empty() {
            self.yard_said = Some("An email is wanted: your account's at the host.".to_string());
            return;
        }
        // The masked field gives up the password before the request starts,
        // whatever the edge takes to answer.
        let password = self.password.read(cx).value().to_string();
        self.password
            .update(cx, |input, cx| input.set_value("", window, cx));
        if password.is_empty() {
            self.yard_said = Some("A password is wanted: your account's at the host.".to_string());
            return;
        }
        self.signing_in = true;
        self.yard_asking = Some(adding.clone());
        self.yard_said = None;
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let signed =
                        api::sign_in(&address, &email, &password).map_err(|err| err.to_string())?;
                    // The session goes from the sign-in's answer into its
                    // file with the address it was signed in at, and
                    // nowhere else. The password bought nothing that is
                    // lost: where the file cannot be written, signing in
                    // again is the whole of it.
                    yard::keep_session(&file, &signed.session, &address).map_err(|err| {
                        format!(
                            "Signed in as {}, but {} could not be written ({err}). Sign in again.",
                            signed.account,
                            file.display()
                        )
                    })?;
                    Ok::<_, String>((signed.account, signed.handle))
                })
                .await;
            this.update(cx, |this, cx| {
                this.signing_in = false;
                this.yard_asking = None;
                cx.notify();
                // The password is sent: it stands in no field any longer,
                // whatever the sign-in came to.
                set_input_value(this.handle, &this.password, String::new(), cx);
                let (account, handle) = match answer {
                    Ok(signed) => signed,
                    Err(why) => {
                        this.yard_came_to(model::Notice::fault(why), cx);
                        return;
                    }
                };
                set_input_value(this.handle, &this.email, String::new(), cx);
                match &adding {
                    Adding::Hosted => {
                        // The account stands with the added yard, and the
                        // road goes on to pairing: the code's fields stand
                        // open with what the sign-in said. Ordinary
                        // settings may have changed while its answer was
                        // away, as with a pairing's.
                        let next = settings
                            .yard(&settings.opened().name)
                            .cloned()
                            .and_then(|mut yard| {
                                yard.account = account.clone();
                                yard.handle = handle.clone();
                                let name = yard.name.clone();
                                this.settings
                                    .clone()
                                    .with_yard(None, yard, this.kept.as_deref())
                                    .ok()
                                    .map(|settings| (settings.opening(&name), name))
                            });
                        match next {
                            Some((settings, name)) => {
                                this.set(settings, cx);
                                this.reopen(cx);
                                // Where the fields were left meanwhile the
                                // yard's own screen offers to pair.
                                if this.adding == Some(Adding::Hosted) {
                                    this.adding = Some(Adding::Again(name));
                                    let focus = this.code.focus_handle(cx);
                                    let handle = this.handle;
                                    // Afterwards: the window is not to be
                                    // had while the sign-in's answer is
                                    // still on its way.
                                    cx.defer(move |cx| {
                                        let _ = handle.update(cx, |_, window, cx| {
                                            window.focus(&focus, cx)
                                        });
                                    });
                                }
                                this.yard_came_to(model::Notice::done(format!(
                                    "Signed in as {account}: now pair this device with the full QR from the yard's own screen."
                                )), cx);
                            }
                            None => {
                                this.shut_adding(cx);
                                this.yard_came_to(model::Notice::fault(
                                    "Signed in, but its settings entry is no longer there. Add the yard again."
                                        .to_string(),
                                ), cx);
                            }
                        }
                    }
                    Adding::SignInAgain(name) => {
                        let next = this
                            .settings
                            .yard(name)
                            .cloned()
                            .and_then(|mut yard| match yard.is_hosted() {
                                true => {
                                    yard.account = account.clone();
                                    yard.handle = handle.clone();
                                    this.settings
                                        .clone()
                                        .with_yard(Some(name), yard, this.kept.as_deref())
                                        .ok()
                                        .map(|settings| settings.opening(name))
                                }
                                false => None,
                            });
                        match next {
                            Some(settings) => {
                                this.shut_adding(cx);
                                this.set(settings, cx);
                                // The session it was opened with is not
                                // the edge's any more: the yard is opened
                                // with the new one.
                                this.reopen_anew(Some(name), cx);
                                let said = format!("Signed in as {account}.");
                                this.yard_came_to(model::Notice::done(said), cx);
                            }
                            None => {
                                this.yard_came_to(model::Notice::fault(format!(
                                    "Signed in, but the yard {name} is no longer a hosted yard of the list. Add it again."
                                )), cx);
                            }
                        }
                    }
                    _ => {}
                }
            })
            .ok();
        })
        .detach();
    }
    /// How a yard of the settings is reached, in words: a yard at an
    /// address by it, with the signed-in account beside it where it has
    /// one; a yard of this machine by its socket, this run's where it
    /// names none. The switcher's second line and the settings' rows say it.
    pub(crate) fn yard_reach(yard: &settings::Yard) -> String {
        match (yard.is_far(), yard.socket.is_empty()) {
            (true, _) if yard.is_hosted() && !yard.account.is_empty() => {
                format!("{} · signed in as {}", yard.address, yard.account)
            }
            (true, _) => yard.address.clone(),
            (false, true) => "this run's socket".to_string(),
            (false, false) => yard.socket.clone(),
        }
    }
    /// What a yard's row says before how it is reached: that this device is
    /// sealed to it, or paired with it, which it is only where it has a token
    /// of it. A yard of this machine is the usual one, and is not said to be.
    fn yard_kind(&self, yard: &settings::Yard) -> Option<&'static str> {
        let file = self.kept.as_deref();
        match (yard.sealed(file), yard.kind()) {
            (true, _) => Some("Sealed to this yard"),
            (false, "local") => None,
            (false, _) if !yard.has_token(file) => Some("Not paired"),
            (false, _) => Some("Paired"),
        }
    }
    /// Whether the window has more than one yard to tell apart: only then is
    /// a yard named beside what is of it.
    pub(crate) fn several_yards(&self) -> bool {
        self.env.yard.is_none() && self.settings.yards.len() > 1
    }
    /// What the settings say of a yard of the list after its name and its
    /// kind: that it is not reached, with the short why, that it is the
    /// open one, or what waits in it now. Every yard is followed, so one
    /// that is not reached is asked again by itself, and says so until it
    /// answers.
    pub(crate) fn yard_state(&self, yard: &settings::Yard) -> String {
        match yard.name == self.yard && !self.unreached.contains_key(&yard.name) {
            true => "open".to_string(),
            false => self.yard_waits(&yard.name),
        }
    }
    /// What is said of the yard called `name` wherever its being open goes
    /// without saying, as in the menu bar's menu: that it is not reached,
    /// with the short why, or what waits in it now, the open yard's too.
    pub(crate) fn yard_waits(&self, name: &str) -> String {
        let model = match name == self.yard {
            true => self.model.as_ref(),
            false => self.held.get(name).and_then(|h| h.model.as_ref()),
        };
        match (self.unreached.get(name), model) {
            (Some(why), _) => format!("not reached: {why}"),
            (None, Some(model)) => Counts::of(model).line(),
            (None, None) => "looking for the yard".to_string(),
        }
    }
    /// The yards in the settings: what a pairing is for, every yard of
    /// the list as a card with its name, its kind, its reach and what
    /// waits in it, and the fields of one that is added. With a yard
    /// named by the environment there is that one alone, to pair again.
    pub(crate) fn talk_yards(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let quiet = |text: String| {
            div()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(text)
        };
        let shown = match self.hints() {
            true => format!(
                "This window shows {}. {} lists the yards; {} to 9 opens one.",
                self.which_yard(),
                spell("secondary-y", MAC),
                spell("secondary-1", MAC)
            ),
            false => format!("This window shows {}.", self.which_yard()),
        };
        let page =
            div().flex().flex_col().gap_3().child(quiet(shown)).child(
                setting_note("pairing gives", PAIRING_GIVES, palette).text_color(palette.text),
            );
        // What came of the last change, once nothing is asked for any more:
        // while something is, it is said there.
        let said = (self.yard_said.as_ref())
            .filter(|_| self.adding.is_none())
            .map(|said| self.yard_told(said, palette));
        if let Some(address) = &self.env.yard {
            return page
                .child(quiet(format!(
                    "FOOTPLATE_YARD is set, and this window is of the one yard it names: {address}. The yards of the settings are for a start without it."
                )))
                .child(div().flex().child(
                    button_bezel("yard again", "Pair Again\u{2026}").on_click(
                        cx.listener(|this, _, window, cx| this.pair_again(None, window, cx)),
                    ),
                ))
                .children(said);
        }
        let mut rows = group("yards", palette);
        for (place, listed) in self.settings.yards.iter().enumerate() {
            rows = rows.child(self.yard_card(listed, place == 0, palette, cx));
        }
        let add = tipped(
            button_bezel("yard add", "Add Yard\u{2026}")
                .on_click(cx.listener(|this, _, window, cx| this.open_add_yard(window, cx))),
            "yard add",
            commands::tip(commands::Id::NewYard),
        );
        page.child(rows)
            .child(div().flex().child(add))
            .children(said)
    }
    /// The row of one yard of the settings: its name, what kind it is and how
    /// it is reached, how it stands and what waits in it, then what opens it,
    /// pairs this device with it where it is another account's, and its ⋯. A
    /// yard that is renamed is renamed in place.
    pub(crate) fn yard_card(
        &self,
        listed: &settings::Yard,
        first: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let name = listed.name.clone();
        let open = name == self.yard;
        let away = self.unreached.contains_key(&name);
        let state = self.yard_state(listed);
        // What waits is said where something does.
        let count = (state == "open")
            .then(|| self.yard_waits(&name))
            .filter(|count| count != NOTHING_WAITS);
        let kind = self.yard_kind(listed);
        let mut acts = div().flex_none().flex().items_center().gap_2();
        if !open {
            acts = acts.child(
                in_row(button_bezel(format!("yard open {name}"), "Open")).on_click(cx.listener({
                    let name = name.clone();
                    move |this, _, window, cx| this.switch_to(&name, window, cx)
                })),
            );
        }
        // A yard of another account's is paired by its member alone: the
        // button is theirs, beside the yard.
        if listed.member().is_some() {
            acts = acts.child(
                in_row(button_bezel(
                    format!("yard pair this {name}"),
                    self.pair_label(listed),
                ))
                .on_click(cx.listener({
                    let name = name.clone();
                    move |this, _, window, cx| this.pair_this_device(&name, window, cx)
                })),
            );
        }
        // The ⋯ and, while it stands open, its kit menu hung under it.
        let at = format!("yard menu {name}");
        let key = format!("yard {name}");
        let menu = (self.providers_menu.as_deref() == Some(key.as_str()))
            .then(|| self.open_menu_for(&key))
            .flatten()
            .map(|popup| {
                let spot = self.panel_spots.spot(&at);
                menu_frame_through(format!("{at} list"), popup, spot, cx)
            });
        // Remove… asks where the menu stood.
        let removal = (self.yard_removing.as_ref())
            .filter(|asked| asked.yard == name)
            .map(|asked| {
                let name = name.clone();
                confirm_popover(
                    Question::new(
                        format!("yard removal {name}"),
                        asked.question.clone(),
                        self.panel_spots.hang(&at, CONFIRM_TALL),
                    )
                    .body(asked.goes.clone()),
                    "remove",
                    "Remove",
                    true,
                    palette,
                    cx,
                    Self::keep_yard,
                    move |this, cx| this.remove_yard(&name, cx),
                )
            });
        let dots = dots_control(
            at.clone(),
            menu.is_some() || removal.is_some(),
            cx.listener({
                let name = name.clone();
                move |this, _, _, cx| this.toggle_menu(&name, cx)
            }),
        );
        let dots = tipped_row(
            div()
                .id(SharedString::from(format!("{at} tip")))
                .child(dots),
            &format!("{at} tip"),
            tip_words("Yard Actions"),
        );
        acts = acts.child(kit_hang(
            div().relative().flex_none().child(dots),
            at,
            &self.panel_spots,
            removal.or(menu),
        ));
        let reach = match kind {
            Some(kind) => format!("{kind} \u{b7} {}", Self::yard_reach(listed)),
            None => begun(&Self::yard_reach(listed)),
        };
        let reached = format!("yard reach {name}");
        let second = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(tipped_row(
                div()
                    .id(SharedString::from(reached.clone()))
                    .debug_selector({
                        let selector = reached.clone();
                        move || selector.clone()
                    })
                    .min_w_0()
                    .truncate()
                    .child(reach.clone()),
                &reached,
                tip_words(reach),
            ))
            .children((!away && state != NOTHING_WAITS).then(|| {
                div()
                    .flex_none()
                    .flex()
                    .gap_1()
                    .child("\u{b7}")
                    .child(state.clone())
            }))
            .children(count.map(|count| {
                let selector = format!("yard count {name}");
                div()
                    .flex_none()
                    .flex()
                    .gap_1()
                    .child("\u{b7}")
                    .child(div().debug_selector(move || selector.clone()).child(count))
            }));
        // What keeps the window from it has a line of its own, whole.
        let kept_out = away.then(|| {
            div()
                .w_full()
                .flex()
                .items_start()
                .gap_1()
                .text_size(rems(TYPE_META))
                .text_color(palette.warn)
                .child(on_first_line(TYPE_META).child(status_mark(
                    MarkShape::Triangle,
                    palette.warn,
                    palette,
                )))
                .child(div().min_w_0().child(state))
        });
        // Where the words would have no room beside the buttons, these take
        // a line of their own.
        let line = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(yard_mark(&name, palette))
            .child(
                div()
                    .flex_1()
                    .min_w(rems(YARD_WORDS))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(rems(TYPE_LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(listed.title()),
                    )
                    .child(second)
                    .children(kept_out),
            )
            .child(acts.ml_auto());
        let renamed = matches!(&self.adding, Some(Adding::Rename(at)) if *at == name);
        let row = group_row(format!("yard row {name}"), first, palette).child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(line)
                .when(renamed, |el| {
                    el.child(
                        div()
                            .key_context(keys::FORM_CONTEXT)
                            .pl(px(ROW_LAMP + 12.))
                            .pb_1()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(self.rename_asked(&name, palette, cx)),
                    )
                }),
        );
        menu_on_right_press(row, key, cx)
    }
    /// "Start at login" on the Yard view's Start at login, which is listed
    /// for a yard of this machine alone (`Footplate::login_offered`): the
    /// yard's daemon starts at login, and herdr's server with it, by the one
    /// service every yard on this machine shares. On is the yard starting at
    /// login, both halves. A yard at an address starts nothing on this
    /// machine, so it has no such entry. The switch has its help under its
    /// label, and what yardr said under the row.
    pub(crate) fn login_card(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let quiet = |words: &str| setting_help("login help", words.to_string(), palette);
        let mut unread = false;
        let (help, control) = match self.switch_status.as_ref() {
            Some(status) if status.daemon_service().supported => {
                let on = status.starts_at_login();
                let tip = match on {
                    true => "Turn Off",
                    false => "Turn On",
                };
                let busy = self.switch_busy.is_some();
                let control = div().when(busy, |el| el.opacity(0.5)).child(ui::switch(
                    "login",
                    on,
                    Some(tip_of(tip, None)),
                    cx.listener(move |this, _: &bool, window, cx| {
                        // The kit's Switch takes the focus with a press:
                        // the window's keys go back to the window.
                        window.focus(&this.focus, cx);
                        this.set_login(!on, cx);
                    }),
                ));
                (self.login_help(status), control)
            }
            Some(_) => (
                "This system has no service manager yardr writes to: nothing starts at login"
                    .to_string(),
                div(),
            ),
            None => {
                unread = self.switch_note.is_some() && !self.switch_reading;
                let words = match unread {
                    true => "yardr could not be read",
                    false => "Asking yardr what starts at login\u{2026}",
                };
                (words.to_string(), div())
            }
        };
        let row = field_row(
            "login band",
            LOGIN,
            Some(quiet(&help)),
            control,
            (true, false),
            palette,
        );
        let note = self.switch_note.as_ref().map(|note| {
            under_row(match unread {
                true => fault_line("switch note", note.clone(), palette),
                false => setting_note("switch note", note.clone(), palette),
            })
        });
        let said = self.login_said.as_ref().map(|said| {
            under_row(match said.fault {
                true => fault_line("login said", said.text.clone(), palette),
                false => setting_note("login said", said.text.clone(), palette),
            })
        });
        group("login rows", palette)
            .child(match note.is_some() || said.is_some() {
                true => noted(row),
                false => row,
            })
            .children(said)
            .children(note)
    }
    /// The one line of help under "start at login". Where the yard is
    /// stopped and the switch is off, switching on starts the yard now
    /// as well as at every login (`up --login` starts a stopped yard),
    /// so it says so before the click.
    pub(crate) fn login_help(&self, status: &setup::Status) -> String {
        let help = "The yard's daemon and herdr's shared server start at login";
        // While the switch is busy a click starts nothing, so the help
        // names only login then.
        match !status.starts_at_login() && self.yard_is_stopped() && self.switch_busy.is_none() {
            true => format!("{help}; switching on starts the yard now as well"),
            false => help.to_string(),
        }
    }
    /// How the open yard stands. What the window is doing with it comes
    /// first, then whether it is away and why, then what the last reading of
    /// this machine's yardr says. A stopped yard reads as stopped while it
    /// reconnects too: the reading says what to start.
    pub(crate) fn switch_now(&self) -> SwitchState {
        let answers = self.yard_answers();
        let short = |else_: &str| {
            let why = self.unreached.get(&self.yard).copied();
            why.unwrap_or(else_).to_string()
        };
        match (self.switch_for(), self.away) {
            (SwitchFor::NoHome, _) => return SwitchState::NoHome,
            (SwitchFor::Far, _) if answers => return SwitchState::Far,
            (SwitchFor::Far, Away::Out) => {
                return SwitchState::NotLetIn(short(session::PAIR_AGAIN));
            }
            (SwitchFor::Far, Away::SignedOut) => {
                return SwitchState::SignedOut(short(session::SIGN_IN_AGAIN));
            }
            (SwitchFor::Far, _) if self.reconnecting() => return SwitchState::Reconnecting,
            (SwitchFor::Far, Away::Stopped) if self.env.yard.is_none() && self.client.is_none() => {
                return match self.settings.yard(&self.yard).filter(|yard| yard.is_far()) {
                    Some(_) => SwitchState::NoToken(self.down.clone().unwrap_or_default()),
                    None => SwitchState::Far,
                };
            }
            (SwitchFor::Far, _) => return SwitchState::Far,
            (SwitchFor::Near(_), _) => {}
        }
        match self.switch_busy {
            Some(SwitchBusy::Starting) => return SwitchState::Starting,
            Some(SwitchBusy::Stopping) => return SwitchState::Stopping,
            Some(SwitchBusy::Installing) => return SwitchState::Installing,
            _ => {}
        }
        let no_yardr = self.switch_program.is_none() && self.switch_note.is_some();
        match self.switch_status.as_ref() {
            _ if self.stopped_while_reconnecting() => SwitchState::Stopped,
            _ if self.reconnecting() => SwitchState::Reconnecting,
            _ if no_yardr => SwitchState::NoYardr { running: answers },
            _ if answers => SwitchState::Running,
            _ if !self.switch_troubles.is_empty() => {
                SwitchState::Troubles(self.switch_troubles.join("; "))
            }
            _ if self.switch_program.is_none() => SwitchState::Unread,
            _ if self.switch_noyard => SwitchState::NoYard,
            None => SwitchState::Unread,
            // Processes without a socket: half started, or half stopped.
            // Start repairs it, and is safe to repeat.
            Some(status) if status.server_running() || status.daemon_running() => {
                SwitchState::HalfStarted
            }
            Some(_) => SwitchState::Stopped,
        }
    }
    /// Whether the open yard answers now.
    pub(crate) fn yard_answers(&self) -> bool {
        self.model.is_some() && self.down.is_none()
    }
    /// What the status row's words need beside the state.
    pub(crate) fn standing(&self) -> Standing<'_> {
        Standing {
            operator: self.model.as_ref().is_none_or(Model::is_operator),
            near: !matches!(self.switch_for(), SwitchFor::Far),
            answers: self.yard_answers(),
            listed: self.env.yard.is_none(),
            yardr: self.switch_yardr().is_some(),
            note: self.switch_note.as_deref(),
        }
    }
    /// What the row under the yard's head says, if anything: in the Yard
    /// view always, elsewhere only what is news. The screen of a yard that
    /// is away says all of it itself, with the button for it, so there is no
    /// row over that screen. A first run has the yard in hand, and no row.
    pub(crate) fn status_shown(&self, palette: Palette) -> Option<Status> {
        if self.first_run.is_some() {
            return None;
        }
        let (state, standing) = (self.switch_now(), self.standing());
        if (self.agents_shown() && !self.settings_open) || self.switch_question.is_some() {
            return Some(status_line(&state, &standing, palette));
        }
        let told = self.down.is_some() && !self.reconnecting() && !self.sheet_open();
        match state {
            _ if told => None,
            state => status_news(&state, &standing, palette),
        }
    }
    /// The status row: one line under the yard's head, with the state's
    /// mark, its words and the one act that answers it, and under it what
    /// that means for this window, where it takes a sentence.
    pub(crate) fn status_row(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let status = self.status_shown(palette)?;
        let (shape, color) = status.mark;
        let selector = status.selector;
        let words = div()
            .id(selector)
            .debug_selector(move || selector.to_string())
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .truncate()
            .child(status.words);
        let words = match status.tip {
            Some(whole) => tipped_row(words, selector, tip_words(whole)),
            None => words,
        };
        // Under the words, not under their mark.
        let under = status.under.map(|under| {
            div()
                .debug_selector(|| "switch under".to_string())
                .w_full()
                .max_w(rems(LIST / 16.))
                .pl(px(ROW_LAMP + 8.))
                .pb_1p5()
                .text_color(palette.faint)
                .child(text_measured("switch under", under))
        });
        // Nobody was asked yet: the yard runs on, and Stop… is the way.
        let let_go = self.stop_let_go_shown().then(|| {
            div()
                .debug_selector(|| "stop let go".to_string())
                .w_full()
                .max_w(rems(LIST / 16.))
                .pl(px(ROW_LAMP + 8.))
                .pb_1p5()
                .text_color(palette.faint)
                .child(STOP_LET_GO)
        });
        // No wider than a list column, so that the button stands by its words
        // where the row runs across a whole pane.
        let said = div()
            .flex_none()
            .h(rems(STATUS_ROW / 16.))
            // The line under the row takes no height of its own.
            .mb(px(-1.))
            .w_full()
            .max_w(rems(LIST / 16.))
            .flex()
            .items_center()
            .gap_2()
            .child(status_mark(shape, color, palette).debug_selector(|| "switch dot".to_string()))
            .child(words)
            .children(status.fix.map(|fix| {
                in_row(button_bezel(fix.selector, fix.label))
                    .flex_none()
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.perform_fix(fix.act, window, cx)
                        }),
                    )
            }))
            // The question a stop asks hangs from its button.
            .children(self.stop_float(palette, cx));
        Some(
            div()
                .debug_selector(|| "status row".to_string())
                .flex_none()
                .w_full()
                .pl(px(HEAD_INSET))
                .pr(px(HEAD_TRAIL))
                .border_b_1()
                .border_color(palette.line)
                .flex()
                .flex_col()
                .text_size(rems(TYPE_META))
                .child(said)
                .children(under)
                .children(let_go),
        )
    }
    /// Does what the status row's button says: the one place a fix is done,
    /// wherever the button stands.
    pub(crate) fn perform_fix(&mut self, act: FixAct, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.yard.clone();
        match act {
            FixAct::Start => self.start_yard(cx),
            FixAct::Stop => self.stop_yard(cx),
            FixAct::Install => self.install_yardr(cx),
            FixAct::TryNow => match self.following_stop.as_ref() {
                // It is still followed: the wait before the next try ends,
                // and its rows stay as last seen.
                Some(following) => following.try_now(),
                None => self.reopen_anew(Some(&name), cx),
            },
            FixAct::SignIn => self.sign_in_again(&name, window, cx),
            FixAct::PairAgain => self.pair_again(None, window, cx),
            FixAct::PairThis => self.pair_this_device(&name, window, cx),
        }
    }
    /// What hangs from the row of "Stop…" where the question before stopping
    /// is asked: it stands at the row's start, so that the question is over
    /// the view it was asked in and not over the rail, and takes no room.
    pub(crate) fn stop_float(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        const AT: &str = "stop question at";
        let down = self.switch_question.as_ref()?;
        let hang = self.panel_spots.hang(AT, STOP_TALL);
        let question = self.stop_question(down, hang, palette, cx);
        let start = div().absolute().top_0().bottom_0().left_2().w_0();
        Some(kit_hang_aligned(
            start,
            AT.to_string(),
            &self.panel_spots,
            Some(question),
            gpui_kit::base::Align::Start,
        ))
    }
    /// `body` with the open yard's head over it, on the window's top line,
    /// and the status row under that: a place with no list column beside it,
    /// which would name no yard else. `selector` is the head's.
    pub(crate) fn under_yard_head(
        &self,
        selector: &'static str,
        body: impl IntoElement,
        top: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            // On the rail's ground, as a list column's head is, so that the
            // traffic lights stand over one ground.
            .child(
                self.yard_head(top, palette, cx)
                    .debug_selector(move || selector.to_string())
                    .bg(palette.side),
            )
            .children(self.status_row(palette, cx).map(|row| row.bg(palette.side)))
            .child(body)
            .into_any_element()
    }
    /// The switcher's list, which hangs under the yard's name: a row for each
    /// yard of the settings, on two lines. The first has the yard's mark in
    /// its colour, its name, what waits as a number, a check on the open one
    /// and its number key, the last three each in a column of its own; the
    /// second what kind of yard it is and how it is reached, dimmer. A yard
    /// that is not reached carries no count: the second line says why, with
    /// its mark and the button that rights it. A click opens a yard, as Enter
    /// does on the row the arrows are on; the foot's row opens Add Yard….
    /// A press outside it shuts it, as esc does.
    pub(crate) fn switcher(
        &self,
        at: usize,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let yards = self.settings.yards.iter().enumerate();
        let rows: Vec<AnyElement> = match &self.finder {
            None => yards
                .map(|(place, yard)| {
                    self.switcher_row(place, yard, None, place == at, palette, cx)
                        .into_any_element()
                })
                .collect(),
            Some(finder) if finder.shown.is_empty() => vec![none_found(palette)],
            Some(finder) => (finder.shown.iter().enumerate())
                .filter_map(|(n, row)| {
                    let (place, yard) = yards.clone().find(|(_, yard)| yard.name == row.yard)?;
                    let head = (row.head.as_ref()).map(|head| machine_head(head, n == 0, palette));
                    let row = self.switcher_row(place, yard, Some((n, row)), n == at, palette, cx);
                    Some(head.into_iter().chain([row.into_any_element()]))
                })
                .flatten()
                .collect(),
        };
        let scroll = self.finder.as_ref().map(|finder| finder.scroll.clone());
        let room = window.viewport_size();
        // Its keys in words stand under the last row while the window draws
        // key hints.
        let foot = div()
            .flex_none()
            .p_1()
            .border_t_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .child(
                div()
                    .id("switch add")
                    .debug_selector(|| "switch add".to_string())
                    .h(rems(ROW_ONE / 16.))
                    .px_2()
                    .rounded(px(RADIUS_CONTROL))
                    .flex()
                    .items_center()
                    .gap_2()
                    .hover(|el| el.bg(palette.under_pointer(false)))
                    .active(|el| el.bg(palette.open))
                    .child(
                        div()
                            .flex_none()
                            .size(px(ROW_LAMP))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(Icon::new(IconName::Plus).xsmall()),
                    )
                    .child(div().flex_1().child("Add Yard\u{2026}"))
                    .child(
                        div()
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(spell("secondary-n", MAC)),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_add_yard(window, cx))),
            )
            .when(self.hints(), |el| {
                el.child(
                    div()
                        .debug_selector(|| "switch hint".to_string())
                        .px_2()
                        .py_1()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(div().min_w_0().truncate().child(format!(
                            "\u{2191}\u{2193} move \u{b7} {} open \u{b7} {} close \u{b7}",
                            spell("enter", MAC),
                            spell("escape", MAC)
                        )))
                        // In a list with a field `?` is a letter of it.
                        .child(match self.finder.is_some() {
                            true => div()
                                .flex_none()
                                .child(format!("{} order", spell("tab", MAC)))
                                .into_any_element(),
                            false => keys_hint("keys hint switch", cx)
                                .flex_none()
                                .into_any_element(),
                        }),
                )
            });
        // The switcher-shut shot shuts the list as a press outside it
        // does, a breath after it was drawn, for the shot script to see
        // it stand first. A debug build's alone, as the states are.
        #[cfg(all(debug_assertions, unix))]
        if crate::shot::shuts_once() {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                this.update_in(cx, |this, window, cx| {
                    this.press_outside_switcher(window, cx)
                })
                .ok();
            })
            .detach();
        }
        let list = div()
            .absolute()
            .left(px(RAIL + 8.))
            // Under the yard's name, which opens it.
            .top(px(PANE_HEAD + 4.))
            .w(rems(match self.finder.is_some() {
                true => SWITCHER_FIND_WIDE / 16.,
                false => SWITCHER_WIDE / 16.,
            }))
            // Inside the window, whatever the text's size and however many
            // yards there are: the rows scroll, and the foot stays.
            .max_w((room.width - px(RAIL + 16.)).max(px(0.)))
            .max_h((room.height - px(PANE_HEAD + 12.)).max(px(0.)))
            .debug_selector(|| "switcher".to_string())
            // The list's blank spots, its margin and its padding, are the
            // list's: a press there is no press on the row of the column
            // under it. The rows and buttons stand in front of this, and
            // keep their clicks, their hover and their tooltips.
            .occlude()
            .text_size(rems(TYPE_LABEL))
            .text_color(palette.text)
            .flex()
            .flex_col()
            .on_mouse_down_out(
                cx.listener(|this, _, window, cx| this.press_outside_switcher(window, cx)),
            )
            .children(self.finder_head(palette, cx))
            .child(
                div()
                    .id("switch rows")
                    .min_h_0()
                    .overflow_y_scroll()
                    .when_some(scroll, |el, scroll| el.track_scroll(&scroll))
                    .p_1()
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .child(foot);
        floating(list, Level::Pop, palette)
    }
    /// What pairing this device with `yard` is called: again only where the
    /// device has a token of it.
    pub(crate) fn pair_label(&self, yard: &settings::Yard) -> &'static str {
        match yard.has_token(self.kept.as_deref()) {
            true => "Pair Again\u{2026}",
            false => PAIR_DEVICE,
        }
    }
    /// One yard of the switcher, `place` in the settings' list, which its key
    /// goes by, the one the arrows are on where `chosen`. A list that is
    /// searched says which row of it this is, and what it was `found` by.
    fn switcher_row(
        &self,
        place: usize,
        yard: &settings::Yard,
        found: Option<(usize, &Found)>,
        chosen: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let name = yard.name.clone();
        let named = |selector: String| move || selector.clone();
        let open = name == self.yard;
        let why = self.unreached.get(&yard.name).copied();
        let counts = match open {
            true => self.model.as_ref(),
            false => self.held.get(&name).and_then(|held| held.model.as_ref()),
        }
        .map(Counts::of);
        // What waits in a yard that is reached, the open one too, as a number
        // with its kinds in words under the pointer; nothing where nothing
        // waits.
        let count = div()
            .id(SharedString::from(format!("switch count {name}")))
            .debug_selector(named(format!("switch count {name}")))
            .flex_none()
            .text_right()
            .text_color(palette.text_accent);
        let count = match (why, counts) {
            (None, Some(counts)) if counts.waiting() > 0 => {
                let (number, words) = counts.switcher();
                let id = format!("switch count {name}");
                tipped_row(count, &id, tip_words(words)).child(text_measured(&id, number))
            }
            _ => count,
        };
        let kind = |mark: &str| {
            let kind = self.yard_kind(yard)?;
            Some(
                div()
                    .debug_selector(named(format!("switch kind {name}")))
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(text_measured(
                        &format!("switch kind {name}"),
                        format!("{kind}{mark}"),
                    )),
            )
        };
        let second = div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .text_size(rems(TYPE_META));
        let second = match why {
            Some(why) => second
                .child(status_mark(MarkShape::Triangle, palette.warn, palette))
                .child(
                    div()
                        .debug_selector(named(format!("switch why {name}")))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(palette.warn)
                        .child(format!("Not reached: {why}")),
                )
                .children(self.switcher_fix(yard, why, cx)),
            None => match found.and_then(|(_, row)| self.found_words(row)) {
                // Why it stands here goes before how it is reached.
                Some(words) => second.text_color(palette.faint).child(
                    div()
                        .debug_selector(named(format!("switch found {name}")))
                        .min_w_0()
                        .truncate()
                        .child(text_measured(&format!("switch found {name}"), words)),
                ),
                None => second
                    .text_color(palette.faint)
                    .children(kind(" \u{b7}"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(begun(&Self::yard_reach(yard))),
                    ),
            },
        };
        div()
            .id(SharedString::from(format!("switch {name}")))
            .debug_selector({
                let selector = format!("switch {name}");
                move || selector.clone()
            })
            .flex_none()
            .w_full()
            .min_h(px(SWITCHER_ROW))
            .px_2()
            .py(px(5.))
            .rounded(px(RADIUS_CONTROL))
            .flex()
            .items_start()
            .gap_2()
            .when(chosen, |el| el.bg(palette.open))
            .hover(|style| style.bg(palette.under_pointer(chosen)))
            .active(|style| style.bg(palette.open))
            .on_click(cx.listener({
                let name = name.clone();
                let at = found.map(|(at, _)| at);
                move |this, _, window, cx| match at {
                    Some(at) => this.open_found(at, window, cx),
                    None => this.switch_to(&name, window, cx),
                }
            }))
            // The yard's mark, in its colour, as the head's button has it.
            .child(on_first_line(TYPE_BODY).child(
                yard_mark(&yard.name, palette).debug_selector(named(format!("switch dot {name}"))),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .when(open, |el| el.font_weight(FontWeight::SEMIBOLD))
                                    .child(yard.title()),
                            )
                            .children(why.and_then(|_| kind("")))
                            .child(count)
                            .child(div().flex_none().size(rems(0.75)).children(open.then(|| {
                                Icon::new(IconName::Check).xsmall().text_color(palette.text)
                            })))
                            .child(
                                div()
                                    .debug_selector(named(format!("switch key {name}")))
                                    .flex_none()
                                    .min_w(rems(1.25))
                                    .text_right()
                                    .text_size(rems(TYPE_META))
                                    .text_color(palette.faint)
                                    .child(number_key(place).unwrap_or_default()),
                            ),
                    )
                    .child(second),
            )
    }
    /// The button that rights a yard that is not reached: signing in again
    /// where the session is what is out, else pairing again for a yard at an
    /// address, as the away screen offers them. A click on it rights the yard
    /// and does not open it.
    fn switcher_fix(
        &self,
        yard: &settings::Yard,
        why: &str,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let name = yard.name.clone();
        let signs = why == session::SIGN_IN_AGAIN;
        let (what, label) = match signs {
            true => ("sign in", "Sign In Again\u{2026}"),
            false if yard.is_far() => ("again", self.pair_label(yard)),
            false => return None,
        };
        let button = in_row(button_bezel(format!("switch {what} {name}"), label)).flex_none();
        Some(button.on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.switching = None;
            match signs {
                true => this.sign_in_again(&name, window, cx),
                false => this.pair_again(Some(name.clone()), window, cx),
            }
        })))
    }
    /// The away screen's first line where the yard was reached before and
    /// is not now: which yard, and why in a word or two.
    pub(crate) fn away_why(&self) -> Option<String> {
        let short = self.unreached.get(&self.yard).copied()?;
        Some(format!("{} · {short}", self.which_yard_short()))
    }
    /// What the away screen is about, of all it can say.
    pub(crate) fn away_as(&self) -> AwayAs {
        let tried = self.unreached.contains_key(&self.yard);
        match self.switch_now() {
            SwitchState::Starting => AwayAs::Starting,
            SwitchState::HalfStarted => AwayAs::Silent,
            SwitchState::Stopping => AwayAs::Stopping,
            _ if self.away == Away::Trying && !tried => AwayAs::Looking,
            _ if self.yard_is_stopped() => AwayAs::Stopped,
            _ if self.sets_up_here() => AwayAs::NoneMade,
            _ => AwayAs::Away,
        }
    }
    /// The away screen's words under its title: none where the yard is only
    /// stopped, which the title says whole; one plain sentence where none was
    /// ever made, with no socket, no error and no yardr command in it;
    /// anywhere else the telling, as it was sent.
    pub(crate) fn away_lead(&self, why: &str) -> Option<String> {
        match self.away_as() {
            AwayAs::Looking | AwayAs::Stopped => None,
            AwayAs::NoneMade => Some(NONE_MADE.to_string()),
            AwayAs::Starting | AwayAs::Stopping | AwayAs::Silent | AwayAs::Away => {
                Some(why.to_string())
            }
        }
    }
    /// Enter for the away screen's details: where no yard was made and no
    /// way's fields are open, they open, or shut again. Anywhere else the
    /// key is a field's, the line's or the switcher's, and this takes
    /// nothing: it answers beside those, and never stops the key.
    pub(crate) fn away_details_key(&mut self, cx: &mut Context<Self>) {
        let shows = self.layer_over() == Some(Layer::Away);
        if !shows || self.adding.is_some() || !self.sets_up_here() {
            return;
        }
        self.toggle_away_details(cx);
    }
    /// The away screen's one disclosure, where no yard was ever made: shut
    /// at first, it opens on a click or Enter.
    pub(crate) fn away_details_line(&self, cx: &mut Context<Self>) -> Div {
        let chevron = match self.away_details {
            true => IconName::ChevronDown,
            false => IconName::ChevronRight,
        };
        let line = div()
            .flex()
            .items_center()
            .gap_1()
            .child(Icon::new(chevron).xsmall())
            .child("Details");
        div().flex().child(
            in_row(button_plain("away details", ""))
                .child(line)
                .ml(px(-8.))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_away_details(cx))),
        )
    }
    /// What the open details hold: the error and where it was looked for,
    /// as they stood on the screen before.
    pub(crate) fn away_details_body(
        &self,
        why: &str,
        place: Option<String>,
        palette: Palette,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "away details why".to_string())
                    .child(why.to_string()),
            )
            .children(place.map(|place| {
                div()
                    .debug_selector(|| "away details place".to_string())
                    .text_color(palette.faint)
                    .child(place)
            }))
    }
    /// The screen of a yard that is away, one column alone beside the rail:
    /// how it stands, why as it was sent, what the window does next and where
    /// it looked; then the one act that rights it, filled, with the others
    /// and Add Yard… beside it. The one yard the environment names has no
    /// other.
    ///
    /// Where no yard was ever made the socket, the error and the hint at
    /// yardr status hide under Details, and setting one up is the act.
    pub(crate) fn away(
        &self,
        why: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let about = self.away_as();
        let state = self.switch_now();
        let status = status_line(&state, &self.standing(), palette);
        let alone = self.env.yard.is_some();
        let none_made = about == AwayAs::NoneMade;
        let looking = about == AwayAs::Looking;
        let quiet = |words: String| div().text_color(palette.faint).child(words);

        let (shape, color) = match about {
            AwayAs::Looking | AwayAs::NoneMade => (MarkShape::Ring, palette.disabled),
            _ => status.mark,
        };
        let title = div()
            .id("away why")
            .debug_selector(|| "away why".to_string())
            .min_w_0()
            .text_size(rems(TYPE_QUESTION))
            .line_height(relative(LINE_QUESTION))
            .font_weight(FontWeight::SEMIBOLD)
            .child(away_title(about, &self.which_yard_short()));
        let title = match self.away_why() {
            Some(told) => tipped_row(title, "away why", tip_words(told)),
            None => title,
        };
        let head = div()
            .flex()
            .items_start()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .h(rems(TYPE_QUESTION * LINE_QUESTION))
                    .flex()
                    .items_center()
                    .child(status_mark(shape, color, palette)),
            )
            .child(title);
        let words = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(head)
            .children(
                self.away_lead(why)
                    .map(|lead| quiet(lead).debug_selector(|| "away lead".to_string())),
            )
            .children(self.away_said(&state, &status, palette))
            .children((!looking).then(|| quiet(self.away_next(alone))))
            .children(
                (!none_made && !looking)
                    .then(|| self.client.as_ref().map(Client::place))
                    .flatten()
                    .map(quiet),
            )
            .children(none_made.then(|| self.away_details_line(cx)))
            .children((none_made && self.away_details).then(|| {
                let place = self.client.as_ref().map(Client::place);
                self.away_details_body(why, place, palette)
            }));

        // What came of the last pairing, sign-in or yard that went, once
        // nothing is asked for any more: no toast stands without a yard.
        let said = (self.yard_said.as_ref())
            .filter(|_| self.adding.is_none())
            .map(|said| self.yard_told(said, palette));
        let acts = (!looking).then(|| self.away_acts(about, status.fix, alone, cx));

        // Centred by its margins, which let go where the window is too low for
        // it: the screen scrolls then, from its first line.
        let column = measure(
            ALONE_WIDTH,
            true,
            div()
                .debug_selector(|| "away column".to_string())
                .flex()
                .flex_col()
                .gap_5()
                .child(words)
                .children(said)
                .children(acts),
        )
        .my_auto()
        .flex_none();
        scrolls(
            div()
                .id("away")
                .debug_selector(|| "away".to_string())
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.away_scroll)
                .flex()
                .flex_col()
                .p(px(PANE_SIDE))
                .text_size(rems(TYPE_BODY))
                .child(column),
            &self.away_scroll,
        )
    }

    /// What the window does next about a yard that is away.
    fn away_next(&self, alone: bool) -> String {
        match self.away {
            Away::Trying => "footplate tries again, waiting longer between tries.",
            Away::Out => "footplate does not ask again until this device has a token again.",
            Away::SignedOut => "footplate does not ask again until signed in again.",
            Away::Stopped if alone => {
                "footplate does not try again: the settings open a yard, and so does the next start."
            }
            Away::Stopped => {
                "footplate does not try again: the switcher opens another yard, and so do the settings."
            }
        }
        .to_string()
    }

    /// What this machine's yardr said that the title does not: what went
    /// wrong in starting the yard, or that there is no yardr to start it.
    fn away_said(&self, state: &SwitchState, status: &Status, palette: Palette) -> Option<Div> {
        let failed = match state {
            SwitchState::Troubles(_) => true,
            SwitchState::NoYardr { .. } => status.tip.is_some(),
            SwitchState::NoHome | SwitchState::Installing => false,
            _ => return None,
        };
        // The whole of it, where the status row has room for its first words.
        let whole = status.tip.clone().unwrap_or_else(|| status.words.clone());
        let selector = status.selector;
        Some(
            div()
                .flex()
                .items_start()
                .gap_2()
                .children(failed.then(|| {
                    on_first_line(TYPE_BODY).child(status_mark(
                        MarkShape::Triangle,
                        palette.warn,
                        palette,
                    ))
                }))
                .child(
                    div()
                        .debug_selector(move || selector.to_string())
                        .min_w_0()
                        .child(whole),
                ),
        )
    }

    /// The buttons that right the yard that is away: first the one that
    /// answers how it stands, filled, then pairing and signing in again where
    /// either may help. A yard at an address can have the device paired again, which is what helps when it
    /// no longer knows it; where the session is what is out that helps
    /// nothing, and is not offered. A hosted yard can be signed in to again.
    /// The one the environment names (`alone`) is signed in to nowhere, and
    /// has no other beside it. Last stands the way to another yard.
    fn away_acts(
        &self,
        about: AwayAs,
        fix: Option<Fix>,
        alone: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut acts: Vec<Fix> = Vec::new();
        let busy = matches!(
            self.switch_busy,
            Some(SwitchBusy::Starting | SwitchBusy::Stopping | SwitchBusy::Installing)
        );
        let none_made = about == AwayAs::NoneMade;
        acts.extend(fix);
        if acts.is_empty() && !none_made && !busy && self.away == Away::Trying {
            acts.push(Fix {
                label: "Try Now",
                selector: "away try",
                act: FixAct::TryNow,
            });
        }
        let pairs =
            self.client.as_ref().is_some_and(Client::is_remote) && self.away != Away::SignedOut;
        let hosted = self.env.yard.is_none()
            && (self.settings.yard(&self.yard)).is_some_and(|yard| yard.is_hosted());
        for (offered, label, selector, act) in [
            (pairs, "Pair Again\u{2026}", "pair again", FixAct::PairAgain),
            (
                hosted,
                "Sign In Again\u{2026}",
                "sign in again",
                FixAct::SignIn,
            ),
        ] {
            if offered && !acts.iter().any(|fix| fix.selector == selector) {
                acts.push(Fix {
                    label,
                    selector,
                    act,
                });
            }
        }
        let mut filled = true;
        let mut one = |id: &'static str, label: &'static str| match std::mem::take(&mut filled) {
            true => button_filled(id, label),
            false => button_bezel(id, label),
        };
        // This run's yard that is not there is made here, and no other. One
        // whose setup was left is made and does not run, or its start did not
        // end: that is gone on with.
        let here = match about {
            AwayAs::NoneMade => Some("Set Up a Yard Here"),
            AwayAs::Stopped | AwayAs::Silent if self.continues_setup(cx) => Some("Continue Setup"),
            _ => None,
        };
        let here = here.map(|label| {
            one("way here", label)
                .on_click(cx.listener(|this, _, window, cx| this.set_up_here(window, cx)))
        });
        let add = (!alone).then(|| {
            tipped(
                button_bezel("way add", "Add Yard\u{2026}")
                    .on_click(cx.listener(|this, _, window, cx| this.open_add_yard(window, cx))),
                "way add",
                commands::tip(commands::Id::NewYard),
            )
        });
        let acts: Vec<Button> = acts
            .into_iter()
            .map(
                |Fix {
                     label,
                     selector,
                     act,
                 }| {
                    one(selector, label).on_click(
                        cx.listener(move |this, _, window, cx| this.perform_fix(act, window, cx)),
                    )
                },
            )
            .collect();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(here)
            .children(acts)
            .children(add)
    }

    /// The yard row open: the notices, oldest first, and no line to type
    /// in. One key marks one read, and with shift every one, as the button
    /// in the row's head does while a notice is unread. The head says how many
    /// are where it has the room (`counted`); the list's row says it always.
    pub(crate) fn talk_yard(
        &self,
        model: &Model,
        counted: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            // Its cards have the keys a conversation's have.
            .key_context(super::keys::THREAD_CONTEXT)
            .debug_selector(|| "yard pane".to_string());
        let unread = model.notices().iter().filter(|n| !n.read).count();
        // The one `x` marks, and its button with it.
        let oldest = model.notices().iter().find(|n| !n.read).map(|n| n.seq);
        let mut head = pane_head("yard", "Yard Notices", palette);
        if let Some(lead) = self.yard_lead(palette, cx) {
            head = head.lead(lead);
        }
        if unread > 0 {
            if counted {
                head = head.quiet(format!("{unread} unread"));
            }
            head = head.trail(tipped(
                button_bezel("mark all read", "Mark All Read")
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_all(cx))),
                "mark all read",
                tip_of("Mark All Read", Some(spell("shift-x", MAC))),
            ));
        }
        // What stands here is said where a person asks, under the pointer on
        // the head.
        let head = tipped_row(
            div().id("yard about").flex_none().w_full().child(head),
            "yard about",
            tip_words(YARD_ABOUT),
        );
        // Its notices and the mail it sent itself, in the order they came.
        enum Said {
            Notice(model::YardNotice),
            Mail(Entry),
        }
        let mut said: Vec<(u64, Said)> = model
            .notices()
            .into_iter()
            .map(|n| (n.seq, Said::Notice(n)))
            .chain(
                model
                    .yard_mail()
                    .into_iter()
                    .map(|e| (e.seq, Said::Mail(e))),
            )
            .collect();
        said.sort_by_key(|(seq, _)| *seq);
        let list = div()
            .id("notices")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.conversation)
            .px(px(PANE_SIDE))
            .py_4()
            .flex()
            .flex_col()
            .gap_3();
        let list = if said.is_empty() {
            list.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child("No notices. The yard reports here what you subscribe to."),
            )
        } else {
            list.children(said.into_iter().map(|(_, said)| {
                let n = match said {
                    Said::Notice(n) => n,
                    Said::Mail(mut entry) => {
                        // The notices stand between the mails, so no mail
                        // reads under another's name here: every one carries
                        // its own.
                        entry.head = true;
                        // On the notices' own edge, past the room of their
                        // marks.
                        return div()
                            .ml_4()
                            .child(self.entry(entry, palette, cx))
                            .into_any_element();
                    }
                };
                // The notice carries the first 500 characters of a hook
                // delivery. The operator reads the whole of it on a press,
                // and a member never does: they receive the notice too, and
                // the yard serves the body to the operator alone.
                let seq = n.seq;
                let offered = n.hook && model.payload_offered();
                let shown = model.payloads_shown(&[seq]);
                let whole = match offered {
                    true => model.payload(seq),
                    false => None,
                }
                .map(|read| {
                    self.outside_lines(
                        &format!("hook {seq}"),
                        OutsideKind::Webhook,
                        read,
                        palette,
                        cx,
                    )
                })
                .unwrap_or_default();
                let marks = (Some(seq) == oldest).then(|| {
                    tipped(
                        in_row(button_plain(format!("notice read {seq}"), "Mark Read"))
                            .flex_none()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.change(cx, Model::dismiss)),
                            ),
                        &format!("notice read {seq}"),
                        tip_of("Mark Read", Some(spell("x", MAC))),
                    )
                });
                let mark = match n.read {
                    true => div().flex_none().size(px(ROW_LAMP)),
                    false => status_mark(MarkShape::Dot, palette.accent, palette),
                };
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .min_h(rems(NOTICE_HEAD))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(mark)
                            // A hook's delivery is of no bead.
                            .children((!n.bead.is_empty()).then(|| {
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(n.bead.clone())
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(rems(TYPE_META))
                                    .text_color(palette.faint)
                                    .child(model::clock(&n.at, &chrono::Local)),
                            )
                            .children(marks),
                    )
                    .child(
                        div()
                            .ml_4()
                            .when(n.read, |el| el.text_color(palette.faint))
                            .child(n.text),
                    )
                    // A hook delivery's files, as a note's are drawn.
                    .children(n.files.iter().map(|file| {
                        div()
                            .pl_4()
                            .pt_1()
                            .child(self.picture(file, false, false, palette, cx))
                    }))
                    .when(offered, |el| {
                        el.child(
                            div().pl_4().pt_1().flex().child(
                                kit_link(format!("read whole {seq}"), read_label(true, 1, shown))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.read_payloads(vec![seq], cx)
                                    })),
                            ),
                        )
                    })
                    .when(!whole.is_empty(), |el| {
                        el.child(
                            div()
                                .pl_4()
                                .pt_2()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(whole),
                        )
                    })
                    .into_any_element()
            }))
        };
        // The words are bounded where they stand, as `ui::keys_row`'s are (the
        // reason is there): with no bound they keep the width of their whole
        // line and run past the pane's right edge at the window's floor. No
        // flex_1, which would push the hint to the right edge. The row keeps
        // its own text size and padding, so it does not call `keys_row`.
        // Where the window draws no key hints the keys and the
        // cheatsheet's hint go, and what the line promises of the mail
        // stays, quiet, where the line stood.
        let hints = self.hints();
        let keys = match hints {
            true => div()
                .debug_selector(|| "keys text yard".to_string())
                .min_w_0()
                .child(format!("{}. {YARD_MAIL_READ}", yard_keys(MAC))),
            false => div()
                .debug_selector(|| "promise yard".to_string())
                .min_w_0()
                .child(YARD_MAIL_READ),
        };
        pane.child(head).child(list).child(
            div()
                .px(px(PANE_SIDE))
                .py_2()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .gap_1()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(keys)
                .when(hints, |el| {
                    el.child("·").child(keys_hint("keys hint yard", cx))
                }),
        )
    }
}

/// What the away screen says under its title where no yard was ever made.
pub(crate) const NONE_MADE: &str =
    "Set one up on this machine, or open one that is already running somewhere.";

/// What the screen of a yard that is away is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AwayAs {
    /// The first try has not ended: nothing is known yet.
    Looking,
    Starting,
    Stopping,
    Stopped,
    /// Its processes run and nothing answers at its socket: a start or a stop
    /// that did not end.
    Silent,
    /// Nothing answers at this run's own socket, and no yard was made there.
    NoneMade,
    /// Any other yard that is not reached.
    Away,
}

/// The title of that screen, for the yard the list calls `yard`.
pub(crate) fn away_title(about: AwayAs, yard: &str) -> String {
    let yard = match yard == settings::HERE {
        true => "This machine\u{2019}s yard",
        false => yard,
    };
    match about {
        AwayAs::Looking => "Looking for the yard".to_string(),
        AwayAs::Starting => format!("{yard} is starting"),
        AwayAs::Stopping => format!("{yard} is stopping"),
        AwayAs::Stopped => format!("{yard} is stopped"),
        AwayAs::Silent => format!("{yard} does not answer"),
        AwayAs::NoneMade => "No yard has been made here yet".to_string(),
        AwayAs::Away => format!("{yard} is away"),
    }
}

/// How the yard stands, in the words and the mark of the status row, with the
/// one act that answers it. The Yard view says it always.
pub(crate) fn status_line(state: &SwitchState, standing: &Standing, palette: Palette) -> Status {
    let fix = |label, selector, act| {
        Some(Fix {
            label,
            selector,
            act,
        })
    };
    let start = || fix("Start", "switch start", FixAct::Start);
    let install = || {
        let label = match standing.note {
            Some(fetch::NOT_THERE) => "Install yardr",
            _ => "Try Again",
        };
        fix(label, "switch try again", FixAct::Install)
    };
    // Whether what stands in yardr's way is a failure, not that it was never
    // installed.
    let failed = standing.note.is_some_and(|note| note != fetch::NOT_THERE);
    let rests = (MarkShape::Ring, palette.disabled);
    let runs = (MarkShape::Dot, palette.ok);
    let asks = (MarkShape::Dot, palette.accent);
    let fails = (MarkShape::Triangle, palette.warn);
    let said = |words: &str, mark, fix| Status {
        words: words.to_string(),
        under: None,
        selector: "switch state",
        mark,
        tip: None,
        fix,
    };
    // Said of a yard that runs.
    let guest = (!standing.operator).then_some("You are not its operator");
    match state {
        SwitchState::Running => Status {
            under: guest,
            ..said(
                "Running",
                runs,
                fix("Stop\u{2026}", "switch stop", FixAct::Stop),
            )
        },
        SwitchState::Far if standing.answers => Status {
            under: guest,
            ..said("Running", runs, None)
        },
        SwitchState::Far => said(
            "Not reached",
            rests,
            fix("Try Now", "away try", FixAct::TryNow),
        ),
        SwitchState::Starting => said("Starting\u{2026}", rests, None),
        SwitchState::HalfStarted => said("Not answering", rests, start()),
        SwitchState::Stopping => said("Stopping\u{2026}", rests, None),
        SwitchState::Installing => said("Installing yardr\u{2026}", rests, None),
        SwitchState::Stopped => said("Stopped", rests, start()),
        SwitchState::Unread => said("\u{2026}", rests, None),
        SwitchState::NoYard => said("No yard", rests, None),
        SwitchState::NoHome => Status {
            selector: "switch no home",
            ..said("The entry names no yard home", rests, None)
        },
        SwitchState::Troubles(words) => Status {
            tip: Some(words.clone()),
            ..said(words, fails, start())
        },
        SwitchState::NoYardr { running } => Status {
            under: guest.filter(|_| *running),
            tip: match standing.note.filter(|_| failed) {
                Some(note) => Some(note.to_string()),
                None => (*running && !standing.operator)
                    .then(|| "yardr is not installed on this machine".to_string()),
            },
            ..said(
                match running {
                    // Whose window it is comes first: the button says what
                    // is missing.
                    true if !standing.operator => "Running",
                    true => "Running \u{b7} yardr is not installed",
                    false => "yardr is not installed",
                },
                if failed { fails } else { asks },
                install(),
            )
        },
        SwitchState::Reconnecting => Status {
            selector: "reconnecting",
            ..said(
                "Reconnecting\u{2026}",
                rests,
                match standing.near {
                    false => fix("Try Now", "away try", FixAct::TryNow),
                    true if standing.yardr => start(),
                    true if standing.note.is_some() => install(),
                    true => None,
                },
            )
        },
        SwitchState::SignedOut(why) => said(
            why,
            asks,
            standing
                .listed
                .then(|| fix("Sign In Again\u{2026}", "sign in again", FixAct::SignIn))
                .flatten(),
        ),
        SwitchState::NotLetIn(why) => said(
            why,
            asks,
            standing
                .listed
                .then(|| fix("Pair Again\u{2026}", "pair again", FixAct::PairAgain))
                .flatten(),
        ),
        SwitchState::NoToken(why) => Status {
            tip: Some(why.clone()),
            ..said(
                NOT_PAIRED,
                asks,
                fix(PAIR_DEVICE, "pair this", FixAct::PairThis),
            )
        },
    }
}

/// The same where the row stands only for news: nothing of a yard that runs,
/// of one elsewhere that there is nothing to say of, or before the first
/// reading.
pub(crate) fn status_news(
    state: &SwitchState,
    standing: &Standing,
    palette: Palette,
) -> Option<Status> {
    match state {
        SwitchState::Running | SwitchState::Far | SwitchState::Unread => None,
        state => Some(status_line(state, standing, palette)),
    }
}

/// How a yard at an address stands that this device has no token for: why is
/// a paragraph, which the away screen says whole and the row's tooltip too.
const NOT_PAIRED: &str = "Not paired";

/// The act that answers it, by one name wherever it stands: short enough for
/// [`NOT_PAIRED`] to be read beside it in a list column.
const PAIR_DEVICE: &str = "Pair Device\u{2026}";

/// What stands under Stop… once a stop was let go of before its question was
/// asked: nothing was stopped, and how it is asked for.
const STOP_LET_GO: &str = "Not stopped: Stop\u{2026} asks first";

/// About how high the question before stopping stands, in pixels: what says
/// on which side of its button it hangs.
const STOP_TALL: f32 = 260.;

/// How wide the switcher is and how low a row of it, in pixels at the usual
/// text size.
const SWITCHER_WIDE: f32 = 320.;
/// The same with a field: as wide as what the yards may stand by, in one row.
const SWITCHER_FIND_WIDE: f32 = 360.;
const SWITCHER_ROW: f32 = 44.;

/// What a mark stands in at the start of words that may wrap, whose type is
/// `size`: as high as their first line at every text size, the mark in its
/// middle.
pub(crate) fn on_first_line(size: f32) -> Div {
    div()
        .flex_none()
        .h(rems(size * crate::select::LEADING))
        .flex()
        .items_center()
}

/// The least a settings' yard keeps for its words beside its buttons, in
/// rems.
const YARD_WORDS: f32 = 9.;

/// The least height of a notice's first line, in rems: with its button or
/// without.
const NOTICE_HEAD: f32 = 1.5;

/// What the yard's notices are, under the pointer on their head.
const YARD_ABOUT: &str =
    "What the yard reports, apart from every conversation, and mail from anyone who has no row.";

/// The keys of the yard row's foot, which mark its notices read: a key
/// hint, drawn while the window draws them.
fn yard_keys(mac: bool) -> String {
    format!(
        "{} marks one notice read, {} all of them",
        spell("x", mac),
        spell("shift-x", mac)
    )
}

/// What the yard row's foot promises after its keys, which stays in view
/// where they go: mail the yard sent is read by being shown, with no key.
pub(crate) const YARD_MAIL_READ: &str = "Mail is read when shown here";

/// The question before the yard `listed` is taken off the list: what goes
/// with it from this device, its token's file and its session's (`files`) and
/// what is written for it and not sent (`unsent`), what coming back takes, and
/// that the yard itself stays.
pub(crate) fn removal(
    listed: &settings::Yard,
    files: (bool, bool),
    unsent: bool,
) -> super::state::Removal {
    let name = match listed.name == settings::HERE {
        true => "this machine\u{2019}s yard",
        false => &listed.name,
    };
    let files = match files {
        (true, true) => {
            "This device\u{2019}s token and its sign-in go with it, so coming back needs signing in and pairing again. "
        }
        (true, false) => {
            "This device\u{2019}s token goes with it, so coming back needs pairing again. "
        }
        (false, true) => {
            "This device\u{2019}s sign-in goes with it, so coming back needs signing in again. "
        }
        (false, false) => "",
    };
    let unsent = match unsent {
        true => "What you wrote for it and have not sent goes too. ",
        false => "",
    };
    super::state::Removal {
        yard: listed.name.clone(),
        question: format!("Remove {name} from the list?"),
        goes: format!("{files}{unsent}The yard itself stays as it is."),
    }
}

/// The entries of the ⋯ menu on the card of the yard `listed`, in the
/// order the card offered them: pair again (a far yard paired by no
/// member), sign in again (a hosted one) and rename; then, apart, remove,
/// which asks first. `pair` is what pairing with it is called.
pub(crate) fn yard_card_entries(listed: &settings::Yard, pair: &str) -> Vec<MenuEntry> {
    let name = listed.name.clone();
    let entry = |what: &str, label: &str, act: MenuAct| MenuEntry {
        selector: format!("yard {what} {name}"),
        label: label.to_string(),
        separated: what == "remove",
        danger: what == "remove",
        disabled: false,
        act,
        more: MenuMore::default(),
    };
    let mut entries = Vec::new();
    if listed.is_far() && listed.member().is_none() {
        let name = name.clone();
        entries.push(entry(
            "again",
            pair,
            Box::new(move |this, window, cx| this.pair_again(Some(name.clone()), window, cx)),
        ));
    }
    if listed.is_hosted() {
        let name = name.clone();
        entries.push(entry(
            "sign in",
            "Sign In Again\u{2026}",
            Box::new(move |this, window, cx| this.sign_in_again(&name, window, cx)),
        ));
    }
    let renamed = name.clone();
    entries.push(entry(
        "rename",
        "Rename\u{2026}",
        Box::new(move |this, window, cx| this.rename_start(&renamed, window, cx)),
    ));
    let removed = name.clone();
    entries.push(entry(
        "remove",
        "Remove\u{2026}",
        Box::new(move |this, window, cx| {
            if !this.asking_again(window, cx) {
                this.ask_remove_yard(&removed, cx);
            }
        }),
    ));
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A yard of this machine that answers its operator, with a yardr.
    fn standing() -> Standing<'static> {
        Standing {
            operator: true,
            near: true,
            answers: true,
            listed: true,
            yardr: true,
            note: None,
        }
    }

    fn palette() -> Palette {
        Palette::of(crate::theme::Look::Light, gpui::WindowAppearance::Light)
    }

    /// The away screen's title names the yard and how it stands, and the
    /// entry every list begins with is no name of a yard.
    #[test]
    fn the_away_screen_s_title_says_which_yard_and_how_it_stands() {
        let titles = |yard: &str| {
            [
                AwayAs::Looking,
                AwayAs::Starting,
                AwayAs::Stopping,
                AwayAs::Stopped,
                AwayAs::Silent,
                AwayAs::NoneMade,
                AwayAs::Away,
            ]
            .map(|about| away_title(about, yard))
        };
        assert_eq!(
            titles("shop"),
            [
                "Looking for the yard",
                "shop is starting",
                "shop is stopping",
                "shop is stopped",
                "shop does not answer",
                "No yard has been made here yet",
                "shop is away",
            ]
        );
        assert_eq!(
            titles(settings::HERE)[3],
            "This machine\u{2019}s yard is stopped"
        );
    }

    /// Every state says itself, and offers the one act that answers it or
    /// none.
    #[test]
    fn every_state_of_the_yard_has_its_words_and_its_one_act() {
        use FixAct::*;
        let why = || "away".to_string();
        for (state, words, act) in [
            (SwitchState::Running, "Running", Some(Stop)),
            (SwitchState::Starting, "Starting\u{2026}", None),
            (SwitchState::HalfStarted, "Not answering", Some(Start)),
            (SwitchState::Stopping, "Stopping\u{2026}", None),
            (SwitchState::Installing, "Installing yardr\u{2026}", None),
            (SwitchState::Stopped, "Stopped", Some(Start)),
            (
                SwitchState::Reconnecting,
                "Reconnecting\u{2026}",
                Some(Start),
            ),
            (SwitchState::Unread, "\u{2026}", None),
            (SwitchState::NoYard, "No yard", None),
            (SwitchState::NoHome, "The entry names no yard home", None),
            (SwitchState::Troubles(why()), "away", Some(Start)),
            (
                SwitchState::NoYardr { running: true },
                "Running \u{b7} yardr is not installed",
                Some(Install),
            ),
            (
                SwitchState::NoYardr { running: false },
                "yardr is not installed",
                Some(Install),
            ),
            (SwitchState::SignedOut(why()), "away", Some(SignIn)),
            (SwitchState::NotLetIn(why()), "away", Some(PairAgain)),
            (SwitchState::NoToken(why()), NOT_PAIRED, Some(PairThis)),
            (SwitchState::Far, "Running", None),
        ] {
            let status = status_line(&state, &standing(), palette());
            assert_eq!(status.words, words, "{state:?}");
            assert_eq!(status.fix.map(|fix| fix.act), act, "{state:?}");
        }
        let unpaired = status_line(&SwitchState::NoToken(why()), &standing(), palette());
        assert_eq!(unpaired.fix.map(|fix| fix.label), Some(PAIR_DEVICE));
        // A yard elsewhere is asked again, since nothing here starts it.
        let far = Standing {
            near: false,
            answers: false,
            ..standing()
        };
        for state in [SwitchState::Far, SwitchState::Reconnecting] {
            let status = status_line(&state, &far, palette());
            assert_eq!(status.fix.map(|fix| fix.act), Some(TryNow), "{state:?}");
        }
        // The environment's yard is paired and signed in elsewhere.
        let env = Standing {
            listed: false,
            ..standing()
        };
        for state in [SwitchState::SignedOut(why()), SwitchState::NotLetIn(why())] {
            assert_eq!(status_line(&state, &env, palette()).fix, None, "{state:?}");
        }
        // A window that is not the operator's says so beside a running yard.
        let guest = Standing {
            operator: false,
            ..standing()
        };
        let under = |state: &SwitchState, of: &Standing| status_line(state, of, palette()).under;
        for state in [
            SwitchState::Running,
            SwitchState::Far,
            SwitchState::NoYardr { running: true },
        ] {
            let status = status_line(&state, &guest, palette());
            assert_eq!(status.words, "Running");
            assert_eq!(status.under, Some("You are not its operator"), "{state:?}");
            assert_eq!(under(&state, &standing()), None, "{state:?}");
        }
        for state in [
            SwitchState::Stopped,
            SwitchState::NoYardr { running: false },
        ] {
            assert_eq!(under(&state, &guest), None, "{state:?}");
        }
    }

    /// The question before a yard is taken off the list says what goes from
    /// this device and no more: nothing of a token that is not footplate's,
    /// nothing unsent where there is none, and always that the yard stays.
    #[test]
    fn a_yard_s_removal_says_what_goes_with_it() {
        let far = settings::Yard::far("far", "https://far.example", "yard-far.token");
        for (files, unsent, goes) in [
            ((false, false), false, "The yard itself stays as it is."),
            (
                (true, false),
                false,
                "This device\u{2019}s token goes with it, so coming back needs pairing again. The yard itself stays as it is.",
            ),
            (
                (true, true),
                false,
                "This device\u{2019}s token and its sign-in go with it, so coming back needs signing in and pairing again. The yard itself stays as it is.",
            ),
            (
                (false, true),
                true,
                "This device\u{2019}s sign-in goes with it, so coming back needs signing in again. What you wrote for it and have not sent goes too. The yard itself stays as it is.",
            ),
        ] {
            let asked = removal(&far, files, unsent);
            assert_eq!(asked.yard, "far");
            assert_eq!(asked.question, "Remove far from the list?");
            assert_eq!(asked.goes, goes);
        }
        let here = settings::Yard::near(settings::HERE, "");
        assert_eq!(
            removal(&here, (false, false), false).question,
            "Remove this machine\u{2019}s yard from the list?"
        );
    }

    /// The button says Install where yardr was never there, and Try Again
    /// after an install that failed, whose words are under the pointer.
    #[test]
    fn a_missing_yardr_is_installed_or_tried_again() {
        for (note, label, tip) in [
            (fetch::NOT_THERE, "Install yardr", None),
            ("no net", "Try Again", Some("no net")),
        ] {
            let standing = Standing {
                yardr: false,
                note: Some(note),
                ..standing()
            };
            let state = SwitchState::NoYardr { running: false };
            let status = status_line(&state, &standing, palette());
            assert_eq!(status.fix.map(|fix| fix.label), Some(label));
            assert_eq!(status.tip.as_deref(), tip);
            let again = status_line(&SwitchState::Reconnecting, &standing, palette());
            assert_eq!(again.fix.map(|fix| fix.label), Some(label));
        }
    }

    /// The row stands under the yard's name only where there is news: none
    /// for a yard that runs, one elsewhere with nothing to say of it, or one
    /// not read yet.
    #[test]
    fn a_status_row_only_for_news() {
        let why = || "away".to_string();
        for (state, news) in [
            (SwitchState::Running, false),
            (SwitchState::Far, false),
            (SwitchState::Unread, false),
            (SwitchState::NoToken(why()), true),
            (SwitchState::NoHome, true),
            (SwitchState::Starting, true),
            (SwitchState::Stopping, true),
            (SwitchState::Installing, true),
            (SwitchState::Stopped, true),
            (SwitchState::Reconnecting, true),
            (SwitchState::NoYardr { running: true }, true),
            (SwitchState::Troubles(why()), true),
            (SwitchState::NoYard, true),
            (SwitchState::HalfStarted, true),
            (SwitchState::SignedOut(why()), true),
            (SwitchState::NotLetIn(why()), true),
        ] {
            let shown = status_news(&state, &standing(), palette());
            assert_eq!(shown.is_some(), news, "{state:?}");
        }
    }

    /// The yard row's foot says its keys and then when mail is read, as
    /// one line while the window draws its key hints; what it promises of
    /// the mail names no key, and stands alone where it draws none. The key
    /// that marks one notice read and the one that marks them all are the
    /// same letter: the second says its shift.
    #[test]
    fn the_yard_row_s_foot_is_its_keys_then_what_it_promises_of_mail() {
        for (mac, all) in [(true, "⇧X"), (false, "Shift+X")] {
            assert_eq!(
                format!("{}. {YARD_MAIL_READ}", yard_keys(mac)),
                format!("X marks one notice read, {all} all of them. Mail is read when shown here")
            );
        }
        assert_eq!(YARD_MAIL_READ, "Mail is read when shown here");
    }
}
