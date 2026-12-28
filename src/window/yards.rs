//! The yards' views: the switcher with its rows, each yard's card
//! with its login switch and agents settings, pairing and signing in,
//! and the away screen with the reconnecting strip.

use std::path::Path;

use gpui::{
    AnyElement, Context, Div, Focusable, FontWeight, Rgba, Role, SharedString, Stateful, Window,
    div, img, prelude::*, px, rems,
};
use gpui_kit::component::{
    Selectable as _, Sizable as _, ThemeStyled as _,
    button::{Button, ButtonGroup, ButtonVariants as _},
    tooltip::Tooltip,
};

use super::Footplate;
use super::agents::{
    MenuAct, MenuEntry, MenuMore, Tone, kit_hang, marked, menu_frame_through, rail_dot, tip,
};
use super::ask::{OutsideKind, PAIRING_GIVES, read_label};
use super::keys::SECONDARY;
use super::metrics::{LINE_MARK, RADIUS_CONTROL, RAIL, SWITCHER_MAX, SWITCHER_MIN};
use super::number_key;
use super::providers::Lamp;
use super::state::{
    Adding, Away, Counts, LoginDid, OperatorBusy, SwitchBusy, SwitchFor, SwitchRead, YardIdentity,
    channel_of, code_of, pairing_failure, yard_of,
};
use super::ui::{add_glyph, keys_hint, kit_link, outcome_glyph, set_input_value, sliders_glyph};
use super::yard::{LOGIN, Thing};
use crate::api::{self, Address, Client};
use crate::e2e;
use crate::fetch;
use crate::model::{self, Entry, Model};
use crate::session;
use crate::settings::{self, Section};
use crate::setup;
use crate::theme::{Palette, TYPE_LABEL, TYPE_META, yard_color};
use crate::titlebar;
use crate::yard;

/// A row the arrows stop at in the yard's menu, and which Enter opens: the
/// open yard's Config, a yard by its place in the settings' list, or what
/// adds one. The row itself and not its place in the menu, since Config
/// comes in once the yard is read, and the keys must stay on the row the
/// person sees them on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SwitchRow {
    Config,
    Yard(usize),
    Add,
}

/// A menu row's icon in pixels, the padding at its ends, and the gap
/// between what stands in it.
const SWITCH_ICON: f32 = 20.;
const SWITCH_PAD: f32 = 10.;
const SWITCH_GAP: f32 = 10.;

/// A yard's colour as a square, in the middle of the room a menu row's icon
/// takes, so that every row's words start at one place.
fn yard_square(name: &str, palette: Palette) -> Div {
    div()
        .flex_none()
        .w(px(SWITCH_ICON))
        .flex()
        .justify_center()
        .child(
            div()
                .size(px(10.))
                .rounded(px(3.))
                .bg(yard_color(name, palette.dark)),
        )
}

/// A menu row's two lines: its name, and `second` quiet under it.
fn switch_words(name: String, second: Div, palette: Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .truncate()
                .text_size(rems(TYPE_LABEL))
                .font_weight(FontWeight::MEDIUM)
                .child(name),
        )
        .child(
            second
                .min_w_0()
                .truncate()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint),
        )
}

/// What the yard's menu is drawn of ([`Footplate::switch_items`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum SwitchItem {
    Row(SwitchRow),
    /// The state of a yard of this machine that runs, with Stop.
    Status,
    /// A hairline between two groups.
    Rule,
    /// The head over the yards.
    Yards,
    /// The one yard the environment names, which is no row to stop at.
    Named,
}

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
    /// The yard's menu at the rail's head, or no longer: the open yard's
    /// Config, and the yards the settings list, to open one of. While it
    /// shows, the window holds the keys, on the row of the open yard first.
    /// A yard that is away has the menu as any other: it is how the person
    /// leaves it.
    pub(crate) fn toggle_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_search(window, cx);
        cx.notify();
        if self.switching.take().is_some() {
            let conversation = self.model.as_ref().and_then(|m| m.selected_conversation());
            let focus = match conversation {
                // A yard that is away draws no line to type in, but one
                // that is reconnecting keeps its own.
                Some(_) if !self.covered() && (self.down.is_none() || self.reconnecting()) => {
                    self.line.focus_handle(cx)
                }
                _ => self.focus.clone(),
            };
            return window.focus(&focus, cx);
        }
        self.show_switcher();
        window.focus(&self.focus.clone(), cx);
    }
    /// Stands the menu open, on the row of the open yard, or on its first
    /// where no yard is listed.
    pub(crate) fn show_switcher(&mut self) {
        let rows = self.switch_rows_listed();
        let open = (self.settings.yards.iter())
            .position(|yard| yard.name == self.yard)
            .map(SwitchRow::Yard)
            .filter(|row| rows.contains(row));
        self.switching = Some(open.or(rows.first().copied()).unwrap_or(SwitchRow::Config));
        self.show_switch_row();
    }
    /// What the menu holds, top to bottom: one element of its scroll each.
    /// Config stands where a yard is open, with the state of one that runs
    /// here under it; the window of the one yard the environment names has
    /// that yard's name in the place of the list, and adds none.
    fn switch_items(&self) -> Vec<SwitchItem> {
        let mut items = Vec::new();
        if self.yard_open() {
            items.push(SwitchItem::Row(SwitchRow::Config));
            // Config's own list column has it at its head while it shows.
            if self.running_on_rail() && !self.agents_shown() {
                items.push(SwitchItem::Status);
            }
            items.push(SwitchItem::Rule);
        }
        items.push(SwitchItem::Yards);
        if self.env.yard.is_some() {
            items.push(SwitchItem::Named);
            return items;
        }
        items.extend((0..self.settings.yards.len()).map(|n| SwitchItem::Row(SwitchRow::Yard(n))));
        items.push(SwitchItem::Rule);
        items.push(SwitchItem::Row(SwitchRow::Add));
        items
    }
    /// The menu's rows the arrows stop at, in order.
    pub(crate) fn switch_rows_listed(&self) -> Vec<SwitchRow> {
        (self.switch_items().into_iter())
            .filter_map(|item| match item {
                SwitchItem::Row(row) => Some(row),
                _ => None,
            })
            .collect()
    }
    /// The arrows in the menu: the row `by` further, stopping at its ends.
    pub(crate) fn step_switcher(&mut self, by: isize, cx: &mut Context<Self>) {
        let rows = self.switch_rows_listed();
        let at = rows.iter().position(|row| Some(*row) == self.switching);
        let to = at.map_or(0, |at| {
            at.saturating_add_signed(by)
                .min(rows.len().saturating_sub(1))
        });
        if let Some(row) = rows.get(to) {
            self.switching = Some(*row);
        }
        self.show_switch_row();
        cx.notify();
    }
    /// Scrolls the menu to the row the keys are on, where it is too long for
    /// the window.
    fn show_switch_row(&self) {
        let on = self.switching.map(SwitchItem::Row);
        if let Some(at) = (self.switch_items().iter()).position(|item| Some(*item) == on) {
            self.switch_scroll.scroll_to_item(at);
        }
    }
    /// Opens a row of the menu: Enter on the one the keys are on, or a click.
    pub(crate) fn open_switch_row(
        &mut self,
        row: SwitchRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match row {
            SwitchRow::Yard(n) => self.switch_nth(n, window, cx),
            SwitchRow::Add => self.add_yard_from_switcher(window, cx),
            SwitchRow::Config => {
                self.switching = None;
                // A view that stands already stays: its key and esc shut it.
                match self.agents_shown() {
                    true => self.leave_main(cx),
                    false => self.toggle_agents(window, cx),
                }
                cx.notify();
            }
        }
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
        if self.switching.is_none()
            || self.show_keys
            || self.about.is_some()
            || self.image_open.is_some()
            || self.film_fills()
        {
            return;
        }
        cx.stop_propagation();
        self.toggle_switcher(window, cx);
    }
    /// Opens the yard at place `n` of the settings' list, counted from
    /// nought: the switcher's row, and its key from anywhere.
    /// The window of the one yard the environment names has no other.
    pub(crate) fn switch_nth(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.env.yard.is_some() {
            return;
        }
        self.shut_search(window, cx);
        if let Some(name) = self.settings.yards.get(n).map(|yard| yard.name.clone()) {
            self.switch_to(&name, window, cx);
        }
    }
    /// Shows the yard called `name` in place of the open one, as it stands:
    /// it was followed all along. It is the one to open at the next start.
    /// The line has the focus, as when the window starts. The yard that is
    /// open already stays as it is, unless it could not be opened: that is
    /// tried again.
    pub(crate) fn switch_to(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.switching = None;
        self.shut_menu();
        cx.notify();
        if self.pairing || self.env.yard.is_some() || self.settings.yard(name).is_none() {
            return;
        }
        window.focus(&self.line.focus_handle(cx), cx);
        if name == self.yard && self.client.is_some() {
            return;
        }
        self.set(self.settings.clone().opening(name), cx);
        self.reopen(cx);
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
                this.welcome.read = true;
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
    /// What the switch's button says where there is no yardr: the offer,
    /// and once an install failed, that it can be tried again.
    fn switch_install_word(&self) -> &'static str {
        match self.switch_note.as_deref() {
            Some(fetch::NOT_THERE) => "install yardr",
            _ => "try again",
        }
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
        self.change(cx, |m| m.edge_read(edge_now));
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
        self.switch_question = None;
        self.switch_edge = None;
        self.setup_yardmaster = None;
        self.welcome.turned();
        self.leave_edge();
        if let Some(model) = self.model.as_mut() {
            model.edge_forgotten();
        }
    }
    /// Whether the open yard is proven to be a stopped one: its home
    /// holds a yard, and nothing answers there.
    pub(crate) fn yard_is_stopped(&self) -> bool {
        self.down.is_some() && self.switch_status.is_some() && !self.answers_under_adding()
    }
    /// Whether the open yard answered in this run and is away now, asked
    /// again every few seconds: its rows and its open row stay on screen
    /// as last seen, marked stale by the one quiet line, and its sends
    /// are held until it answers. A yard never reached, one that no
    /// longer lets this device in, and one that could not be opened keep
    /// the away screen, which says what to do. So does one that answered
    /// while a way's fields stood open: it is not away, but its screen
    /// stands until the person leaves the fields.
    pub(crate) fn reconnecting(&self) -> bool {
        self.down.is_some()
            && self.model.is_some()
            && self.away == Away::Trying
            && !self.answered_while_adding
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
    /// Whether the window says "Reconnecting…" itself: a yard at an
    /// address has no status row to say it.
    pub(crate) fn says_reconnecting(&self) -> bool {
        self.reconnecting() && matches!(self.switch_for(), SwitchFor::Far)
    }
    /// The quiet line where the list has no status row for it: a yard at
    /// an address, while it is reconnecting. A yard of this machine says
    /// it in the status row instead. A small strip at the top of the
    /// conversation; after the reconnect it goes away with the state.
    pub(crate) fn reconnect_strip(&self, palette: Palette) -> Option<impl IntoElement> {
        self.says_reconnecting().then(|| {
            div()
                .debug_selector(|| "reconnecting".to_string())
                .flex_none()
                .px_3()
                .py_1()
                .text_sm()
                .text_color(palette.faint)
                .border_b_1()
                .border_color(palette.line)
                .child("Reconnecting…")
        })
    }
    /// What says the yard is reconnecting at the top of a view that has no
    /// list column: the strip of a yard at an address, or the status row of
    /// one of this machine, which otherwise stands at the list's head.
    pub(crate) fn reconnect_head(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.reconnecting() {
            return None;
        }
        if let Some(strip) = self.reconnect_strip(palette) {
            return Some(strip.into_any_element());
        }
        let status = self.switch_rows(palette, cx);
        (!status.is_empty()).then(|| {
            div()
                .flex_none()
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(palette.line)
                .children(status)
                .into_any_element()
        })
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
                        let failed: Vec<String> = up
                            .login
                            .iter()
                            .filter(|unit| unit.error.is_some())
                            .map(|unit| unit.said())
                            .collect();
                        if !failed.is_empty() {
                            this.notice(failed.join("\n"), cx);
                        }
                    }
                    LoginDid::Checked(Err(why)) => this.notice(why, cx),
                    LoginDid::Unchecked(Ok(uninstalled)) => {
                        if uninstalled.removed && uninstalled.unloaded && running {
                            this.start_yard(cx);
                        }
                        this.done(
                            match uninstalled.removed {
                                true => "The daemon's login service is removed. herdr's server still starts at login: its service is shared by every yard on this machine, and yardr removes it only once the yard is stopped.",
                                false => "No login service was installed.",
                            }
                            .to_string(),
                            cx,
                        );
                    }
                    LoginDid::Unchecked(Err(why)) => this.notice(why, cx),
                }
                this.refresh_switch(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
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
                        set_input_value(this.handle, &this.operator_about, operator.note, cx);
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
    /// Saves Agents & you: the chosen style and the line about the
    /// operator. An emptied line unsets the note. What came of it stands
    /// under the section: a change reaches the next session.
    pub(crate) fn save_operator(&mut self, cx: &mut Context<Self>) {
        if self.operator_busy.is_some()
            || !self.operator_read
            || !self.model.as_ref().is_some_and(Model::is_operator)
        {
            return;
        }
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        let style = setup::STYLES[self.operator_style].0.to_string();
        let note = self.operator_about.read(cx).value().trim().to_string();
        self.operator_busy = Some(OperatorBusy::Saving);
        self.operator_said = None;
        cx.notify();
        let opening = self.opening;
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn(async move { yardr.set_operator(&style, &note) })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    return;
                }
                this.operator_busy = None;
                this.operator_said = Some(match saved {
                    Ok(()) => "Saved. The next session picks it up.".to_string(),
                    Err(why) => why,
                });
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
        // The Providers switch is scoped to that yard too; its late answer
        // is ignored with the old session, so do not carry its pulled state.
        self.providers_pulled = None;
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
    /// settings, with a code to type for that yard's address. From where a
    /// yard said this device is not let in, it is the open one.
    pub(crate) fn pair_again(
        &mut self,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pairing || self.signing_in {
            return;
        }
        if !self.settings_open {
            self.toggle_settings(window, cx);
        }
        // The code is typed in the yards section, whatever stood open.
        self.pick_section(Section::Yards, cx);
        self.shut_menu();
        self.adding = Some(Adding::Again(name.unwrap_or_else(|| self.yard.clone())));
        self.yard_said = None;
        self.code
            .update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&self.code.focus_handle(cx), cx);
        cx.notify();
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
        if self.pairing || self.signing_in || self.env.yard.is_some() {
            return;
        }
        self.pair_again(Some(name.to_string()), window, cx);
    }
    /// The hosted yard called `name` is to be signed in again: the
    /// settings, with the account's email and password to type for
    /// that yard's address. From where the edge no longer knows the
    /// session, it is the open one. The email stands filled where the yard
    /// names its account.
    pub(crate) fn sign_in_again(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pairing || self.signing_in || self.env.yard.is_some() {
            return;
        }
        if !self.settings_open {
            self.toggle_settings(window, cx);
        }
        // The account is typed in the yards section, whatever stood open.
        self.pick_section(Section::Yards, cx);
        self.shut_menu();
        self.adding = Some(Adding::SignInAgain(name.to_string()));
        self.yard_said = None;
        let account = self
            .settings
            .yard(name)
            .map(|yard| yard.account.clone())
            .unwrap_or_default();
        self.email
            .update(cx, |input, cx| input.set_value(&account, window, cx));
        self.password
            .update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&self.email.focus_handle(cx), cx);
        cx.notify();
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
                cx.notify();
                match answer {
                    Ok(said) => {
                        // The code is used up.
                        set_input_value(this.handle, &this.code, String::new(), cx);
                        this.yard_said = Some(said);
                        let first = this.opens_first(cx);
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
                            if first {
                                this.opened_first();
                            }
                        } else {
                            this.yard_said = Some(
                                "The yard paired this device, but its settings entry is no longer there. Add it again or remove the device at the yard: yardr user device rm <user> <device>".to_string(),
                            );
                        }
                    }
                    Err(why) => this.yard_said = Some(why),
                }
            })
            .ok();
        })
        .detach();
    }
    /// Signs the account in for a hosted yard: one that is added,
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
        let parsed = asked.and_then(|(text, file, settings)| {
            let address = Address::parse(&text)?;
            Ok((address, text, file, settings))
        });
        let (address, address_text, file, settings) = match parsed {
            Ok(asked) => asked,
            Err(why) => {
                self.yard_said = Some(why);
                return;
            }
        };
        // The account that is signed in to already answers for its own edge,
        // and for no other: nothing is asked for it, and no password sent.
        let held = match adding {
            Adding::Hosted => self.account_at(&address_text).cloned(),
            _ => None,
        };
        if let Some(signed) = held {
            return self.take_in(adding, address, file, settings, move || Ok(signed), cx);
        }
        let (email, password) = match self.typed_account(window, cx) {
            Ok(typed) => typed,
            Err(why) => {
                self.yard_said = Some(why);
                return;
            }
        };
        let edge = address.clone();
        let sign = move || api::sign_in(&edge, &email, &password).map_err(|err| err.to_string());
        self.take_in(adding, address, file, settings, sign, cx)
    }
    /// The email and the password that are typed, or which is wanted. The
    /// masked field gives up the password before the request starts,
    /// whatever the edge takes to answer.
    pub(crate) fn typed_account(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(String, String), String> {
        let email = self.email.read(cx).value().trim().to_string();
        if email.is_empty() {
            return Err("An email is wanted: the account to sign in as.".to_string());
        }
        let password = self.password.read(cx).value().to_string();
        self.password
            .update(cx, |input, cx| input.set_value("", window, cx));
        if password.is_empty() {
            return Err("A password is wanted: the account's.".to_string());
        }
        Ok((email, password))
    }
    /// Takes in the account `signed` answers with, off the window's thread,
    /// for the hosted yard at `address`: its session goes into `file`, that
    /// yard's own, and the yard goes on to its pairing, or is opened again
    /// where it was signed in to again. `settings` are the ones with the yard
    /// in them.
    fn take_in(
        &mut self,
        adding: Adding,
        address: Address,
        file: std::path::PathBuf,
        settings: settings::Settings,
        signed: impl FnOnce() -> Result<api::SignedIn, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.signing_in = true;
        self.yard_said = None;
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let signed = signed()?;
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
                cx.notify();
                // The password is sent: it stands in no field any longer,
                // whatever the sign-in came to.
                set_input_value(this.handle, &this.password, String::new(), cx);
                let (account, handle) = match answer {
                    Ok(signed) => signed,
                    Err(why) => {
                        this.yard_said = Some(why);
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
                                let first = this.opens_first(cx);
                                this.set(settings, cx);
                                this.reopen(cx);
                                // Before there is a conversation its device
                                // is paired where it was added.
                                this.welcome.pairs = first.then(|| name.clone());
                                this.adding = Some(Adding::Again(name));
                                this.yard_said = Some(format!(
                                    "Signed in as {account}: now pair this device with the full QR from the yard's own screen."
                                ));
                                let focus = this.code.focus_handle(cx);
                                let handle = this.handle;
                                // Afterwards: the window is not to be had
                                // while the sign-in's answer is still on
                                // its way.
                                cx.defer(move |cx| {
                                    let _ = handle.update(cx, |_, window, cx| {
                                        window.focus(&focus, cx)
                                    });
                                });
                            }
                            None => {
                                this.yard_said = Some(
                                    "Signed in, but its settings entry is no longer there. Add the yard again."
                                        .to_string(),
                                );
                                this.shut_adding(cx);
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
                                this.yard_said = Some(format!("Signed in as {account}."));
                                this.shut_adding(cx);
                                this.set(settings, cx);
                                // The session it was opened with is not
                                // the edge's any more: the yard is opened
                                // with the new one.
                                this.reopen_anew(Some(name), cx);
                            }
                            None => {
                                this.yard_said = Some(format!(
                                    "Signed in, but the yard {name} is no longer a hosted yard of the list. Add it again."
                                ));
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
            (false, true) => "by this run's socket".to_string(),
            (false, false) => yard.socket.clone(),
        }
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
    pub(crate) fn talk_yards(
        &self,
        setting: impl Fn(String, String) -> Div,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let faint = |text: String| div().text_sm().text_color(palette.faint).child(text);
        let mut yard = setting(
            "yards".to_string(),
            format!(
                "the window shows {} · {SECONDARY}+y lists them · {SECONDARY}+1 to 9 opens one",
                self.which_yard()
            ),
        )
        .child(
            div()
                .debug_selector(|| "pairing gives".to_string())
                .text_sm()
                .child(PAIRING_GIVES),
        );
        match &self.env.yard {
            Some(address) => {
                yard = yard
                    .child(faint(format!(
                        "FOOTPLATE_YARD is set, and this window is of the one yard it names: {address}. The yards of the settings are for a start without it."
                    )))
                    .child(div().flex().child(
                        Button::new("yard again")
                            .primary()
                            .label("pair again")
                            .debug_selector(|| "yard again".to_string())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pair_again(None, window, cx)
                            })),
                    ));
            }
            None => {
                for listed in &self.settings.yards {
                    yard = yard.child(self.yard_card(listed, palette, cx));
                }
                yard = yard.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        // A yard of this machine is reached by its socket,
                        // which Windows has not.
                        .children(cfg!(unix).then(|| {
                            Button::new("add near")
                                .outline()
                                .label("add a yard of this machine")
                                .debug_selector(|| "add near".to_string())
                                .when(self.adding == Some(Adding::Near), |el| el.bg(palette.open))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.add_yard(Adding::Near, window, cx)
                                }))
                        }))
                        .child(
                            Button::new("add far")
                                .outline()
                                .label("add a yard at an address")
                                .debug_selector(|| "add far".to_string())
                                .when(self.adding == Some(Adding::Far), |el| el.bg(palette.open))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.add_yard(Adding::Far, window, cx)
                                })),
                        )
                        .child(
                            Button::new("add hosted")
                                .outline()
                                .label("add a hosted yard")
                                .debug_selector(|| "add hosted".to_string())
                                .when(self.adding == Some(Adding::Hosted), |el| {
                                    el.bg(palette.open)
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.add_yard(Adding::Hosted, window, cx)
                                })),
                        ),
                );
            }
        }
        yard.children(self.yard_asked(palette, cx))
    }
    /// One yard of the list as a card: its name, its kind, its reach and
    /// what waits in it, with Open where it is not the open one and a ⋯
    /// menu holding pair again, rename and remove (and the sign-in again
    /// of a hosted yard). Where the yard is renamed, the form stands in
    /// its card, where its menu stood. Nothing on a card is a setting of
    /// the yard: start at login is the Yard view's.
    pub(crate) fn yard_card(
        &self,
        listed: &settings::Yard,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = listed.name.clone();
        let open = name == self.yard;
        let state = self.yard_state(listed);
        let count = (state == "open").then(|| self.yard_waits(&name));
        let reach = match (listed.is_far(), listed.socket.is_empty()) {
            (true, _) if listed.is_hosted() && !listed.account.is_empty() => {
                format!("{} · signed in as {}", listed.address, listed.account)
            }
            (true, _) => listed.address.clone(),
            (false, true) => "by this run's socket".to_string(),
            (false, false) => listed.socket.clone(),
        };
        let mut actions = div().flex_none().flex().items_center().gap_2();
        if !open {
            let at = format!("yard open {name}");
            actions = actions.child(
                Button::new(SharedString::from(at.clone()))
                    .outline()
                    .label("open")
                    .debug_selector(move || at.clone())
                    .on_click(cx.listener({
                        let name = name.clone();
                        move |this, _, window, cx| this.switch_to(&name, window, cx)
                    })),
            );
        }
        // A yard of another account's is paired by its member alone: the
        // button is theirs, beside the yard.
        if listed.member().is_some() {
            let at = format!("yard pair this {name}");
            actions = actions.child(
                Button::new(SharedString::from(at.clone()))
                    .primary()
                    .label("pair this device")
                    .debug_selector(move || at.clone())
                    .on_click(cx.listener({
                        let name = name.clone();
                        move |this, _, window, cx| this.pair_this_device(&name, window, cx)
                    })),
            );
        }
        // The ⋯ and, while it stands open, its kit menu hung under it, as
        // the Agents and Decide bands hang theirs.
        let at = format!("yard menu {name}");
        let key = format!("yard {name}");
        let menu = (self.providers_menu.as_deref() == Some(key.as_str()))
            .then(|| self.open_menu_for(&key))
            .flatten()
            .map(|popup| {
                let spot = self.panel_spots.spot(&at);
                menu_frame_through(format!("{at} list"), popup, spot, cx)
            });
        let dots = div().relative().flex_none().child(
            Button::new(SharedString::from(at.clone()))
                .outline()
                .label("…")
                .debug_selector({
                    let at = at.clone();
                    move || at.clone()
                })
                .tooltip("Yard actions")
                .on_click(cx.listener({
                    let name = name.clone();
                    move |this, _, _, cx| this.toggle_menu(&name, cx)
                })),
        );
        actions = actions.child(kit_hang(dots, at, &self.panel_spots, menu));
        let mut card = div()
            .debug_selector({
                let name = name.clone();
                move || format!("yard row {name}")
            })
            .rounded_lg()
            .border_1()
            .border_color(palette.line)
            .bg(palette.side)
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(listed.title()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_sm()
                                            .text_color(palette.faint)
                                            .child(match listed.sealed(self.kept.as_deref()) {
                                                true => "sealed to this yard",
                                                false => listed.kind(),
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_right()
                                            .text_sm()
                                            .text_color(palette.faint)
                                            .child(state),
                                    ),
                            ),
                    )
                    .child(actions),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette.faint)
                    .truncate()
                    .child(reach),
            );
        if let Some(count) = count {
            card = card.child(
                div()
                    .debug_selector({
                        let name = name.clone();
                        move || format!("yard count {name}")
                    })
                    .text_sm()
                    .text_color(palette.faint)
                    .text_right()
                    .child(count),
            );
        }
        if matches!(&self.adding, Some(Adding::Rename(at)) if *at == name) {
            card = card.children(self.rename_asked(&name, palette, cx));
        }
        card
    }
    /// "Start at login" on the Yard view's Start at login, which is listed
    /// for a yard of this machine alone (`Footplate::login_offered`), as
    /// its one band: the yard's daemon starts at login, and herdr's server
    /// with it, by the one service every yard on this machine shares. On is
    /// the yard starting at login, both halves, with its lamp lit. A yard at
    /// an address starts nothing on this machine, so it has no such entry.
    /// The switch stands at the band's right end, its help line under the
    /// pointer on the name and on the switch, and under the face one faint
    /// line for what came of a switch.
    pub(crate) fn login_card(&self, palette: Palette, cx: &mut Context<Self>) -> Thing {
        let mut thing = Thing::new("login band", LOGIN, palette);
        match self.switch_status.as_ref() {
            Some(status) if status.daemon_service().supported => {
                let on = status.starts_at_login();
                let help = self.login_help(status);
                thing.tip = Some(help.clone());
                thing.lamp = Some(match on {
                    true => Lamp::Ok,
                    false => Lamp::Off,
                });
                thing.tone = match on {
                    true => Tone::Plain,
                    false => Tone::Quiet,
                };
                thing.right.push(
                    div()
                        .id("login help")
                        .child(ButtonGroup::new("login").outline().small().children(
                            [("off", false), ("on", true)].map(|(name, want)| {
                                Button::new(SharedString::from(format!("login {name}")))
                                    .label(name)
                                    .selected(want == on)
                                    .tab_stop(false)
                                    .debug_selector(move || format!("login {name}"))
                                    .on_click(
                                        cx.listener(move |this, _, _, cx| this.set_login(want, cx)),
                                    )
                            }),
                        ))
                        .when(self.switch_busy.is_some(), |el| el.opacity(0.5))
                        .tooltip(move |window, cx| Tooltip::new(help.clone()).build(window, cx))
                        .into_any_element(),
                );
            }
            Some(_) => {
                thing = thing.quiet_value(
                    "this system has no service manager yardr writes to: nothing starts at login",
                    palette,
                );
            }
            None => {
                thing = match (&self.switch_note, self.switch_reading) {
                    (Some(_), false) => thing.quiet_value("yardr could not be read.", palette),
                    _ => thing.waiting_value(
                        "login asking",
                        "asking yardr what starts at login…",
                        palette,
                    ),
                };
            }
        }
        thing.below.extend(self.switch_note.as_ref().map(|note| {
            div()
                .debug_selector(|| "switch note".to_string())
                .text_sm()
                .text_color(palette.faint)
                .truncate()
                .child(note.clone())
                .into_any_element()
        }));
        thing
    }
    /// The one line of help under "start at login". Where the yard is
    /// stopped and the switch is off, switching on starts the yard now
    /// as well as at every login (`up --login` starts a stopped yard),
    /// so it says so before the click.
    pub(crate) fn login_help(&self, status: &setup::Status) -> String {
        let help = "the yard's daemon and herdr's shared server start at login";
        // While the switch is busy a click starts nothing, so the help
        // names only login then.
        match !status.starts_at_login() && self.yard_is_stopped() && self.switch_busy.is_none() {
            true => format!("{help}; switching on starts the yard now as well"),
            false => help.to_string(),
        }
    }
    /// A healthy local yard needs only a mark on the rail. Keep recovery
    /// actions in the open whenever the connection or installation needs help.
    pub(super) fn running_on_rail(&self) -> bool {
        self.first_run.is_none()
            && self.model.is_some()
            && self.down.is_none()
            && self.switch_busy.is_none()
            && self.switch_question.is_none()
            && (self.switch_program.is_some() || self.switch_note.is_none())
            && matches!(self.switch_for(), SwitchFor::Near(_))
    }
    /// The status row at each mode's list head. A yard at an address has
    /// none: its processes are elsewhere. "Start at login" is a switch of
    /// the Yard view, with the faint line for what came of a switch beside
    /// it there.
    pub(crate) fn switch_rows(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.first_run.is_some() || (self.running_on_rail() && !self.agents_shown()) {
            return Vec::new();
        }
        match self.switch_for() {
            SwitchFor::Far => Vec::new(),
            SwitchFor::NoHome => vec![
                div()
                    .debug_selector(|| "switch no home".to_string())
                    .text_size(rems(0.8))
                    .text_color(palette.faint)
                    .child("the entry names no yard home")
                    .into_any_element(),
            ],
            SwitchFor::Near(_) => vec![self.switch_state(palette, cx)],
        }
    }
    /// The one status row: a coloured dot, the yard's state, and
    /// Start/Stop as a quiet text button at the right end. Running where
    /// it answers, Starting and Stopping while it is started or stopped,
    /// Stopped where nothing runs, or what the last start could not
    /// start, in yardr's words. A stopped yard reads Stopped while it
    /// reconnects too: the reading says what to start. Where the yard
    /// answered in this run and is away now, and the reading says
    /// something still runs or none says yet, the row is the one quiet
    /// line that says so, Reconnecting with a grey dot, and Start stands
    /// where a reading knows what to start.
    pub(crate) fn switch_state(&self, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let running = self.model.is_some() && (self.down.is_none() || self.answers_under_adding());
        let (state, dot, button): (String, Rgba, Option<(&str, &str)>) = match self.switch_busy {
            Some(SwitchBusy::Starting) => ("Yard starting…".to_string(), palette.accent, None),
            Some(SwitchBusy::Stopping) => ("Yard stopping…".to_string(), palette.accent, None),
            Some(SwitchBusy::Installing) => ("Installing yardr…".to_string(), palette.accent, None),
            _ if self.stopped_while_reconnecting() => (
                "Yard stopped".to_string(),
                palette.faint,
                Some(("switch start", "Start")),
            ),
            _ if self.reconnecting() => (
                "Reconnecting…".to_string(),
                palette.faint,
                match (self.switch_yardr().is_some(), self.switch_note.is_some()) {
                    (true, _) => Some(("switch start", "Start")),
                    (false, true) => Some(("switch try again", self.switch_install_word())),
                    (false, false) => None,
                },
            ),
            _ if self.switch_program.is_none() && self.switch_note.is_some() => match running {
                true => (
                    "Yard running · yardr is not installed".to_string(),
                    palette.warn,
                    Some(("switch try again", self.switch_install_word())),
                ),
                false => (
                    "yardr is not installed".to_string(),
                    palette.warn,
                    Some(("switch try again", self.switch_install_word())),
                ),
            },
            _ if running => (
                "Yard running".to_string(),
                palette.ok,
                Some(("switch stop", "Stop")),
            ),
            _ if !self.switch_troubles.is_empty() => (
                self.switch_troubles.join("; "),
                palette.warn,
                Some(("switch start", "Start")),
            ),
            _ if self.switch_program.is_none() => ("…".to_string(), palette.faint, None),
            _ if self.switch_noyard => ("No yard".to_string(), palette.faint, None),
            _ => match self.switch_status.as_ref() {
                None => ("…".to_string(), palette.faint, None),
                // Processes without a socket: half started, or half
                // stopped. Start repairs it, and is safe to repeat.
                Some(status) if status.server_running() || status.daemon_running() => (
                    "Yard starting…".to_string(),
                    palette.accent,
                    Some(("switch start", "Start")),
                ),
                Some(_) => (
                    "Yard stopped".to_string(),
                    palette.faint,
                    Some(("switch start", "Start")),
                ),
            },
        };
        let mut row = div()
            .debug_selector(|| "switch state".to_string())
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "switch dot".to_string())
                    .size(rems(0.5))
                    .rounded_full()
                    .bg(dot)
                    .flex_none(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(0.8))
                    .truncate()
                    .when(state == "Reconnecting…", |el| {
                        el.debug_selector(|| "reconnecting".to_string())
                    })
                    .child(state),
            );
        if let Some((id, text)) = button {
            let button = Button::new(id)
                .ghost()
                .small()
                .label(text.to_string())
                .debug_selector(move || id.to_string())
                .flex_none();
            row = row.child(match id {
                "switch start" => {
                    button.on_click(cx.listener(|this, _, _, cx| this.start_yard(cx)))
                }
                "switch stop" => button.on_click(cx.listener(|this, _, window, cx| {
                    if this.switching.is_some() {
                        this.toggle_switcher(window, cx);
                    }
                    this.stop_yard(cx);
                })),
                _ => button.on_click(cx.listener(|this, _, _, cx| this.install_yardr(cx))),
            });
        }
        row.into_any_element()
    }
    /// The yard's menu as a popover to the right of the rail's head, on the
    /// kit's popover surface: Config, which opens the open yard's own view,
    /// with the accent's dot where a provider needs the person and, under
    /// it, the state of a yard that runs here, with Stop; then the yards;
    /// then what adds one, with a hairline between the three. A click opens
    /// a row, as Enter does on the one the arrows are on. A press outside it
    /// shuts it, as esc does. It stands over whatever the window shows, and
    /// its rows scroll where the window is too low for them.
    pub(crate) fn switcher(
        &self,
        on: SwitchRow,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rows: Vec<AnyElement> = (self.switch_items().into_iter())
            .map(|item| match item {
                SwitchItem::Row(row @ SwitchRow::Config) => {
                    let (live, needing) = (self.down.is_none(), self.agents_needing());
                    self.switch_row("switch config", row, on, tip(live, needing), palette, cx)
                        .child(sliders_glyph(SWITCH_ICON, palette.faint))
                        .child(switch_words(
                            "Config".to_string(),
                            div().child("providers, groups, routing"),
                            palette,
                        ))
                        .when(marked(live, needing), |el| {
                            el.child(rail_dot("switch config dot", palette))
                        })
                        .into_any_element()
                }
                SwitchItem::Row(SwitchRow::Yard(n)) => self.switch_yard(n, on, palette, cx),
                SwitchItem::Row(row @ SwitchRow::Add) => self
                    .switch_row("switch add", row, on, "Add a yard (+)".into(), palette, cx)
                    .child(add_glyph(SWITCH_ICON, palette.faint))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(rems(TYPE_LABEL))
                            .child("Add a yard"),
                    )
                    .into_any_element(),
                // Under Config's name, past its icon.
                SwitchItem::Status => div()
                    .flex_none()
                    .pl(px(SWITCH_PAD + SWITCH_ICON + SWITCH_GAP))
                    .pr(px(SWITCH_PAD))
                    .pb_1()
                    .child(self.switch_state(palette, cx))
                    .into_any_element(),
                SwitchItem::Rule => div()
                    .flex_none()
                    .h(px(1.))
                    .mx(px(4.))
                    .my(px(6.))
                    .bg(palette.line)
                    .into_any_element(),
                SwitchItem::Yards => div()
                    .debug_selector(|| "switch yards".to_string())
                    .flex_none()
                    .px(px(SWITCH_PAD))
                    .pt_1()
                    .pb_1()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child("Yards")
                    .into_any_element(),
                SwitchItem::Named => {
                    let tip = format!(
                        "{} · paired · {}",
                        self.yard,
                        self.env.yard.as_deref().unwrap_or_default()
                    );
                    div()
                        .id("switch named")
                        .debug_selector(|| "switch named".to_string())
                        .aria_label(tip.clone())
                        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(SWITCH_GAP))
                        .px(px(SWITCH_PAD))
                        .py(px(6.))
                        .child(yard_square(&self.yard, palette))
                        .child(switch_words(
                            self.yard.clone(),
                            div().child(format!(
                                "paired · {}",
                                self.env.yard.as_deref().unwrap_or_default()
                            )),
                            palette,
                        ))
                        .child(outcome_glyph(
                            model::Outcome::Approved,
                            LINE_MARK,
                            palette.faint,
                        ))
                        .into_any_element()
                }
            })
            .collect();
        // The list between its narrowest and its widest, capped at the
        // window's width less the rail and 8 pixels' margin each side, so
        // it never runs past the window's edge. In rems, with the text.
        let rem = f32::from(window.rem_size());
        let avail = (f32::from(window.viewport_size().width) - (RAIL + 16.)).max(0.) / rem;
        let max = avail.min(SWITCHER_MAX);
        let min = SWITCHER_MIN.min(max);
        // Level with the chip, which stands below the title bar's room
        // where the content reaches up into it, and inside the window's foot
        // by as much.
        let top = 8. + titlebar::inset(self.means.titlebar.is_some(), window.is_fullscreen());
        let tallest = (f32::from(window.viewport_size().height) - top - 8.).max(0.);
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
        div()
            .absolute()
            .left(px(RAIL + 8.))
            .top(px(top))
            .min_w(rems(min))
            .max_w(rems(max))
            .max_h(px(tallest))
            .flex()
            .flex_col()
            .debug_selector(|| "switcher".to_string())
            // The menu's blank spots, its margin and its padding, are the
            // menu's: a press there is no press on the row of the column
            // under it. The rows and buttons stand in front of this, and
            // keep their clicks, their hover and their tooltips.
            .occlude()
            .popover_style(cx)
            .p(px(6.))
            .on_mouse_down_out(
                cx.listener(|this, _, window, cx| this.press_outside_switcher(window, cx)),
            )
            .child(
                div()
                    .id("switch list")
                    .debug_selector(|| "switch list".to_string())
                    .role(Role::Menu)
                    .aria_label("Yards")
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.switch_scroll)
                    .children(rows),
            )
            .child(
                div()
                    .debug_selector(|| "switch hint".to_string())
                    .flex_none()
                    .flex()
                    .justify_end()
                    .px(px(SWITCH_PAD))
                    .pt_1()
                    .child(keys_hint("keys hint switch", cx).flex_none()),
            )
    }
    /// A row of the menu, whose words the caller fills in: lit where the
    /// keys are on it, and named by `tip` in its tooltip and to a screen
    /// reader.
    fn switch_row(
        &self,
        selector: &str,
        row: SwitchRow,
        on: SwitchRow,
        tip: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let name = selector.to_string();
        div()
            .id(SharedString::from(name.clone()))
            .debug_selector(move || name.clone())
            .role(Role::MenuItem)
            .aria_label(tip.clone())
            .flex_none()
            .flex()
            .items_center()
            .gap(px(SWITCH_GAP))
            .px(px(SWITCH_PAD))
            .py(px(6.))
            .rounded(px(RADIUS_CONTROL))
            .cursor_pointer()
            .when(row == on, |el| el.bg(palette.open))
            .when(row != on, |el| el.hover(|style| style.bg(palette.hover)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_switch_row(row, window, cx);
            }))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
    }
    /// The menu's row of the yard at place `n` of the settings' list, on two
    /// lines beside its colour: its name, then its kind and its address, or
    /// why it is not reached in red with the button that rights it. At its
    /// right its waiting count, its number key and a check on the open one,
    /// each in a column of its own.
    fn switch_yard(
        &self,
        n: usize,
        on: SwitchRow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(yard) = self.settings.yards.get(n) else {
            return div().into_any_element();
        };
        let name = yard.name.clone();
        let open = name == self.yard;
        let why = self.unreached.get(&yard.name).copied();
        let counts = match open {
            true => self.model.as_ref(),
            false => self.held.get(&name).and_then(|held| held.model.as_ref()),
        }
        .map(Counts::of);
        let kind = match yard.sealed(self.kept.as_deref()) {
            true => "sealed to this yard",
            false => yard.kind(),
        };
        let reach = match why {
            Some(why) => format!("not reached: {why}"),
            None => Self::yard_reach(yard),
        };
        // What waits, in words, for the tooltip. A yard that is not reached
        // carries no count, since its second line says why.
        let waits = counts.filter(|_| why.is_none()).map(|c| c.switcher());
        let tip = [
            Some(yard.title()),
            Some(kind.to_string()),
            Some(reach.clone()),
        ]
        .into_iter()
        .flatten()
        .chain(waits.as_ref().map(|(_, words)| words.clone()))
        .collect::<Vec<_>>()
        .join(" · ");
        let second = div()
            .debug_selector({
                let name = name.clone();
                move || format!("switch kind {name}")
            })
            .flex()
            .min_w_0()
            .child(div().flex_none().child(format!("{kind} ·\u{a0}")))
            .child(
                div()
                    .when(why.is_some(), |el| {
                        let name = name.clone();
                        el.debug_selector(move || format!("switch why {name}"))
                            .text_color(palette.warn)
                    })
                    .min_w_0()
                    .truncate()
                    .child(reach),
            );
        // The button that rights a yard not reached: signing in again where
        // the session is what is out, else pairing again for a yard at an
        // address, as the away screen offers them. A click rights the yard
        // instead of opening it.
        let again = match why {
            Some(session::SIGN_IN_AGAIN) => Some(("switch sign in", "sign in again")),
            Some(_) if yard.is_far() => Some(("switch again", "pair again")),
            _ => None,
        }
        .map(|(selector, label)| {
            let (sel, name) = (format!("{selector} {name}"), name.clone());
            let signs_in = why == Some(session::SIGN_IN_AGAIN);
            Button::new(SharedString::from(sel.clone()))
                .primary()
                .small()
                .label(label)
                .debug_selector(move || sel.clone())
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.switching = None;
                    match signs_in {
                        true => this.sign_in_again(&name, window, cx),
                        false => this.pair_again(Some(name.clone()), window, cx),
                    }
                }))
                .flex_none()
        });
        let row = SwitchRow::Yard(n);
        self.switch_row(&format!("switch {name}"), row, on, tip, palette, cx)
            .child(yard_square(&name, palette).debug_selector({
                let name = name.clone();
                move || format!("switch dot {name}")
            }))
            .child(switch_words(yard.title(), second, palette))
            .children(again)
            .child(
                div()
                    .debug_selector({
                        let name = name.clone();
                        move || format!("switch count {name}")
                    })
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    // What waits reads in text rust; a yard with nothing
                    // waiting keeps its dim zero.
                    .text_color(match counts.is_some_and(|c| c.waiting() > 0) {
                        true => palette.text_accent,
                        false => palette.faint,
                    })
                    .children(waits.map(|(number, _)| number)),
            )
            .child(
                div()
                    .debug_selector(move || format!("switch key {name}"))
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .children(number_key(n)),
            )
            // The check's column stands on every row, so that the counts'
            // and the keys' line up.
            .child(div().flex_none().size(px(LINE_MARK)).when(open, |el| {
                el.debug_selector(|| "switch open".to_string())
                    .child(outcome_glyph(
                        model::Outcome::Approved,
                        LINE_MARK,
                        palette.faint,
                    ))
            }))
            .into_any_element()
    }
    /// The away screen's first line where the yard was reached before and
    /// is not now: which yard, and why in a word or two.
    pub(crate) fn away_why(&self) -> Option<String> {
        let short = self.unreached.get(&self.yard).copied()?;
        Some(format!("{} · {short}", self.which_yard_short()))
    }
    /// The away screen's first words: a yard that is only stopped says
    /// that, with where to start it; anywhere else the telling stands.
    pub(crate) fn away_lead(&self, why: &str) -> String {
        if self.yard_is_stopped() {
            return "This yard is stopped. Start it with Start, at the top of the list."
                .to_string();
        }
        why.to_string()
    }
    /// No yard: which, and why in a word or two, then why in words, where
    /// it was looked for, and whether it is tried again. Where no yard was
    /// ever made on this computer the first screens stand instead
    /// (welcome.rs).
    /// A yard that no longer lets this device in is not: the device is
    /// paired again from here. One whose session the edge no longer lets
    /// in says to sign in again, and pairing is not offered. A yard that
    /// is only stopped says that, and points at Start at the top of the
    /// list. It stands beside the rail, whose head opens another yard;
    /// the one yard the environment names has no other. Under the words
    /// are the ways to a yard from here, which are
    /// the settings' own: each asks for what the settings ask for a yard
    /// that is added, in the same fields, and opens the yard it adds.
    /// Where the yard answers under a way's open fields, one line says so
    /// in place of whether it is tried again, with the key that opens it.
    pub(crate) fn away(
        &self,
        why: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let place = self.client.as_ref().map(Client::place);
        let alone = self.env.yard.is_some();
        let again = match self.away {
            Away::Trying => {
                "footplate tries again, waiting longer between tries.".to_string()
            }
            Away::Out => {
                "footplate does not ask again until this device has a token again.".to_string()
            }
            Away::SignedOut => {
                "footplate does not ask again until signed in again.".to_string()
            }
            Away::Stopped if alone => {
                "footplate does not try again: the settings open a yard, and so does the next start."
                    .to_string()
            }
            Away::Stopped => {
                "footplate does not try again: the switcher opens another yard, and so do the settings."
                    .to_string()
            }
        };
        let answers = self.answers_under_adding();
        let pair_again =
            self.client.as_ref().is_some_and(Client::is_remote) && self.away != Away::SignedOut;
        let sign_in_again = self.env.yard.is_none()
            && self
                .settings
                .yard(&self.yard)
                .is_some_and(|yard| yard.is_hosted());
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_8()
            .child(img(self.icon.clone()).size(rems(4.5)))
            .child(
                // The words in the ways' own column, so the whole block
                // is centred as one and the ways stand on the text's
                // left edge. Three divs, as the ways have it below: the
                // max stands on a block of its own, so the column under
                // it has its width before its texts measure.
                div().w_full().child(
                    div().max_w(rems(32.5)).mx_auto().child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(self.away_why().map(|told| {
                                div()
                                    .debug_selector(|| "away why".to_string())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(told)
                            }))
                            .children((!answers).then(|| {
                                div()
                                    .debug_selector(|| "away lead".to_string())
                                    .child(self.away_lead(why))
                            }))
                            .children(
                                place.map(|place| div().text_color(palette.faint).child(place)),
                            )
                            // Where the yard answers under a way's open fields,
                            // one line says so, with the key that opens it, in
                            // place of whether it is tried again.
                            .children(answers.then(|| {
                                div()
                                    .debug_selector(|| "away answers".to_string())
                                    .text_color(palette.faint)
                                    .child("This yard answers again: esc opens it.")
                            }))
                            .children(
                                (!answers).then(|| div().text_color(palette.faint).child(again)),
                            ),
                    ),
                ),
            )
            // The ways to a yard: one entry each, and a further way is one
            // more. The environment's yard is the one there is, and has
            // none.
            .when(!alone, |el| {
                // A yard on this machine is reached by its socket, which
                // Windows has not: the first way is left out there.
                let ways = [
                    ("way near", "open a yard on this machine", Adding::Near),
                    ("way far", "pair with a yard at an address", Adding::Far),
                    ("way hosted", "open a hosted yard", Adding::Hosted),
                ]
                .into_iter()
                .filter(|(_, _, adding)| cfg!(unix) || *adding != Adding::Near);
                el.child(
                    // Three divs: the max stands on a block of its own, so
                    // the column under it has its width before its texts
                    // measure. A flex column with the max itself measures
                    // them at full width and keeps one line's height once
                    // the max clamps it, and the help spills over the row
                    // under the ways.
                    div().w_full().child(
                        div().max_w(rems(32.5)).mx_auto().child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    // The ways stand one to a line, not beside
                                    // each other: a wrapping row under the
                                    // column's width keeps the height of one line
                                    // and spills the rest over whatever stands
                                    // under it.
                                    div().flex().flex_col().items_start().gap_2().children(
                                        ways.map(|(id, text, adding)| {
                                            Button::new(id)
                                                .outline()
                                                .label(text.to_string())
                                                .debug_selector(move || id.to_string())
                                                .when(self.adding == Some(adding.clone()), |el| {
                                                    el.bg(palette.open)
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.add_yard(adding.clone(), window, cx)
                                                    },
                                                ))
                                        }),
                                    ),
                                )
                                .children(self.yard_asked(palette, cx)),
                        ),
                    ),
                )
            })
            // The actions stand in their own row under the ways, in the
            // ways' own column, so no button ever stands on a way's
            // lines. Apart from the ways on purpose: pairing rights the
            // yard that is away, where a way opens another. A yard at
            // an address that is away for whatever reason: the device
            // can be paired again, which is what helps when the yard no
            // longer knows it. Where the session is what is out,
            // pairing again helps nothing, so it is not offered. A hosted
            // yard that is away: its session can be
            // signed in again, which is what helps when the edge no
            // longer knows it. The one yard the environment names is
            // reached direct, and is signed in nowhere.
            .when(pair_again || sign_in_again, |el| {
                el.child(
                    // Two divs, not one, as reading_column has it:
                    // `w_full` with `max_w` keeps the height its text
                    // has at full width once the max clamps it.
                    div().w_full().child(
                        div()
                            .max_w(rems(32.5))
                            .mx_auto()
                            .flex()
                            .items_center()
                            .gap_2()
                            .children(pair_again.then(|| {
                                Button::new("pair again")
                                    .primary()
                                    .label("pair again")
                                    .debug_selector(|| "pair again".to_string())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.pair_again(None, window, cx)
                                    }))
                            }))
                            .children(sign_in_again.then(|| {
                                Button::new("sign in again")
                                    .primary()
                                    .label("sign in again")
                                    .debug_selector(|| "sign in again".to_string())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let name = this.yard.clone();
                                        this.sign_in_again(&name, window, cx)
                                    }))
                            })),
                    ),
                )
            })
    }
    /// The yard row open: the notices, oldest first, and no line to type
    /// in. One key marks one read, and with shift every one, as the button
    /// in the row's head does while a notice is unread.
    pub(crate) fn talk_yard(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .debug_selector(|| "yard pane".to_string());
        let unread = model.notices().iter().filter(|n| !n.read).count();
        let head = div()
            .p_3()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("yard"))
                    .when(unread > 0, |el| {
                        el.child(
                            Button::new("mark all read").outline().label(format!("mark {unread} read (X)"))
                                .debug_selector(|| "mark all read".to_string())
                                .on_click(cx.listener(|this, _, _, cx| this.dismiss_all(cx))),
                        )
                    }),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette.faint)
                    .child("What the yard reports, apart from every conversation, and mail from anyone who has no row."),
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
            .p_4()
            .flex()
            .flex_col()
            .gap_3();
        let list = if said.is_empty() {
            list.child(
                div()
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
                        return self.entry(entry, palette, cx).into_any_element();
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
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_color(palette.faint)
                                    .child(model::clock(&n.at, &chrono::Local)),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(n.bead.clone()),
                            ),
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
        let keys = div()
            .debug_selector(|| "keys text yard".to_string())
            .min_w_0()
            .child("x marks one notice read, X all of them; mail is read when shown here");
        pane.children(self.reconnect_strip(palette))
            .child(head)
            .child(list)
            .child(
                div()
                    .px_4()
                    .py_2()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_baseline()
                    .gap_1()
                    .text_sm()
                    .text_color(palette.faint)
                    .child(keys)
                    .child("·")
                    .child(keys_hint("keys hint yard", cx)),
            )
    }
}

/// The entries of the ⋯ menu on the card of the yard `listed`, in the
/// order the card offered them: pair again (a far yard paired by no
/// member), sign in again (a hosted one), rename and remove.
pub(crate) fn yard_card_entries(listed: &settings::Yard) -> Vec<MenuEntry> {
    let name = listed.name.clone();
    let entry = |what: &str, label: &str, act: MenuAct| MenuEntry {
        selector: format!("yard {what} {name}"),
        label: label.to_string(),
        separated: false,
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
            "pair again",
            Box::new(move |this, window, cx| this.pair_again(Some(name.clone()), window, cx)),
        ));
    }
    if listed.is_hosted() {
        let name = name.clone();
        entries.push(entry(
            "sign in",
            "sign in again",
            Box::new(move |this, window, cx| this.sign_in_again(&name, window, cx)),
        ));
    }
    let renamed = name.clone();
    entries.push(entry(
        "rename",
        "rename",
        Box::new(move |this, window, cx| this.rename_start(&renamed, window, cx)),
    ));
    let removed = name.clone();
    entries.push(entry(
        "remove",
        "remove",
        Box::new(move |this, _, cx| this.remove_yard(&removed, cx)),
    ));
    entries
}
