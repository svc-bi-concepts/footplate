//! The Yard view's Depots page: the folders and repositories the yard's work
//! is done in. For a yard of this machine a row for each says its folder, the
//! branch its beads start from and the flow they follow, as `yardr depot
//! list` and the yard's own flows have them, and the page adds, changes and
//! removes them through the yardr of the yard's home: the form is
//! `depots/form.rs`'s. A yard at an address serves no call that changes a
//! depot, so there the page lists what the yard tells of its own, and asks
//! its yardmaster for a new one.
//!
//! The list is read again whenever the yard says that a depot changed
//! (`Model::depots_told`), and after each write of this window's own.

mod form;

use std::path::Path;

use gpui::{
    AnyElement, ClickEvent, Context, Div, Focusable as _, MouseButton, ScrollHandle, SharedString,
    Stateful, Window, div, prelude::*,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, IconName};

pub(super) use form::harnesses;
pub(crate) use form::{DepotForm, WIDE as FORM_WIDE, named};

use super::access::{cell, columns, heads, laid, row_room, said};
use super::agents::{
    CONFIRM_TALL, EDIT_KEY, MenuEntry, Question, RowState, UNDO_KEY, WHY_TALL, confirm_popover,
    dots_control, kit_hang, menu_frame, menu_on_right_press, page_group, page_row, why_panel,
};
use super::chrome::fault_line;
use super::keys::{Row, row, spell};
use super::metrics::FORM_WIDTH;
use super::providers::counted;
use super::route_edit::NEW_KEY;
use super::state::SwitchFor;
use super::ui::{self, tip_of};
use super::yard::YardEntry;
use super::{Footplate, MAC};
use crate::api::FlowDepot;
use crate::model::{self, Mode, Model, Notice, NoticeAct, Undo};
use crate::names;
use crate::setup::{Depot, Yardr};
use crate::theme::Palette;

/// The columns of a yard of this machine: the least each has, and its share
/// of what the row has over those.
const COLUMNS: [(&str, f32, f32); 4] = [
    ("Name", 8., 2.),
    ("Folder", 13., 4.),
    ("Base", 6., 1.5),
    ("Flow", 8., 2.),
];

/// The columns of a yard at an address, which tells no folder.
const FAR_COLUMNS: [(&str, f32, f32); 3] = [("Name", 9., 2.), ("Kind", 7., 1.5), ("Flow", 9., 3.)];

/// The room of a row's ⋯, in rems.
const DOTS_ROOM: f32 = 2.;

/// The folder's own words under a name.
const REMOVING: &str = "Removing…";
const NOT_REMOVED: &str = "Not removed";
const NOT_UNDONE: &str = "Not undone";

/// What the page keeps of the open yard: its depots as yardr last listed
/// them, what is asked of one, and the one change that can be taken back.
#[derive(Default)]
pub(crate) struct Depots {
    /// The last read, by name; none before the first.
    pub(crate) read: Option<Vec<Depot>>,
    /// Why the last read did not go.
    pub(crate) said: Option<String>,
    asking: bool,
    /// The count of [`Model::depots_told`] the last read was asked at.
    pub(crate) at: Option<u64>,
    /// The depot a question stands before the removal of.
    pub(crate) confirm: Option<String>,
    /// The depot that is being removed, or added while its form is shut.
    pub(crate) removing: Option<String>,
    pub(crate) adding: Option<String>,
    /// The depot whose removal, or whose undo, did not go: its name, which of
    /// the two, and why.
    pub(crate) failed: Option<(String, &'static str, String)>,
    /// The last change of a depot, while it stands.
    pub(crate) undo: Option<DepotUndo>,
    /// What is asked for a depot, in the dialog.
    pub(crate) form: Option<DepotForm>,
    /// What had the keys before it stood.
    form_back: Option<gpui::FocusHandle>,
    pub(crate) scroll: ScrollHandle,
    /// A shot's form or question stood already.
    #[cfg(debug_assertions)]
    posed: bool,
}

impl Depots {
    /// Whether the list is on its way, or asked for at the next frame.
    pub(crate) fn reading(&self) -> bool {
        self.asking || self.at.is_none()
    }

    /// The open yard is another: nothing of the last one's stays.
    pub(crate) fn reset(&mut self) {
        let form_back = self.form_back.take();
        *self = Depots {
            form_back,
            ..Depots::default()
        };
    }
}

/// A change of a depot, as its undo needs it: the record as it was and as it
/// is, and the flow it was pointed at and is, where that changed too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DepotUndo {
    pub was: Depot,
    pub is: Depot,
    pub flow: Option<(Option<String>, Option<String>)>,
}

/// `path` as a person writes it: under their home from its `~`.
pub(crate) fn short_path(path: &str, home: Option<&Path>) -> String {
    let Some(rest) = home.and_then(|home| Path::new(path).strip_prefix(home).ok()) else {
        return path.to_string();
    };
    match rest.as_os_str().is_empty() {
        true => "~".to_string(),
        false => format!("~/{}", rest.display()),
    }
}

/// What is said of a depot that is pointed at no flow of the yard's, and so
/// goes by the one its repository brings.
const REPOSITORY_S_OWN: &str = "The Repository’s Own";

/// The flow a depot's own beads follow, as the yard tells it: none where it
/// has none of its own but only some types' flows, or the yard could not read
/// it. Edit… offers it in the same words.
fn flow_of(depot: Option<&FlowDepot>) -> Option<&str> {
    let flow = (depot?.flows.iter()).find(|flow| flow.flow_type.is_empty())?;
    Some(match flow.source.starts_with("repo") {
        true => REPOSITORY_S_OWN,
        false => &flow.name,
    })
}

/// What goes with a depot that is removed, and what stays.
fn removal_words(routes: usize, folder: &str) -> String {
    let stays = format!("Its files stay in {folder}.");
    match routes {
        0 => stays,
        1 => format!("Its route goes with it. {stays}"),
        n => format!("Its {n} routes go with it. {stays}"),
    }
}

/// What the entry's row counts.
fn depots_count(depots: usize) -> Option<String> {
    (depots > 0).then(|| counted(depots, "depot", "depots"))
}

fn menu_key(depot: &str) -> String {
    format!("depot {depot}")
}

impl Footplate {
    /// Whether the Yard view shows the page.
    pub(crate) fn depots_shown(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::Depots
    }

    /// The line under the entry's name.
    pub(crate) fn depots_words(&self, model: &Model) -> Option<String> {
        depots_count(match (self.depots_near(), &self.depots.read) {
            (true, Some(read)) => read.len(),
            _ => model.depots().len(),
        })
    }

    /// Whether the open yard is one of this machine, whose depots its yardr
    /// changes.
    fn depots_near(&self) -> bool {
        matches!(self.switch_for(), SwitchFor::Near(_))
    }

    /// The yardr of the yard's home, as the operator: the depots are theirs
    /// alone to change.
    pub(super) fn depot_cli(&self) -> Option<Yardr> {
        let model = self.model.as_ref().filter(|model| model.is_operator())?;
        let mut cli = self.switch_yardr()?;
        cli.actor = Some(model.me().into());
        Some(cli)
    }

    /// Whether a depot can be added, changed or removed now.
    pub(crate) fn changes_depots(&self) -> bool {
        self.depot_cli().is_some() && self.down.is_none() && self.depots.adding.is_none()
    }

    /// Whether the list of depots in Lines is in view, where Add Depot…
    /// stands too: not in Build, whose conversation has its place.
    pub(crate) fn lines_listed(&self) -> bool {
        !self.sheet_open()
            && self.panel.plugin.is_none()
            && self.mode() == Mode::Timetable
            && self.model.as_ref().is_some_and(|model| !model.building())
    }

    /// Whether Add Depot… stands.
    pub(crate) fn adds_depots(&self) -> bool {
        self.changes_depots() && self.depots.form.is_none()
    }

    /// Asks yardr for the depots as the page or the form comes to show, and
    /// again each time the yard says that one changed. Called as each frame
    /// starts.
    pub(crate) fn sync_depots(&mut self, cx: &mut Context<Self>) {
        let shown = self.depots_shown() || self.depots.form.is_some();
        if !shown || self.depots.asking {
            return;
        }
        let Some(told) = self.model.as_ref().map(Model::depots_told) else {
            return;
        };
        if self.depots.at == Some(told) {
            return;
        }
        let Some(cli) = self.depot_cli() else {
            return;
        };
        self.depots.at = Some(told);
        self.depots.asking = true;
        self.on_yardr(
            cx,
            move || cli.depots(),
            |this, read, cx| {
                this.depots.asking = false;
                match read {
                    Ok(read) => {
                        this.depots.said = None;
                        this.depots.read = Some(read);
                        this.drop_stale_depot_undo();
                    }
                    Err(why) => this.depots.said = Some(why),
                }
                cx.notify();
            },
        );
    }

    /// The `yard-depots-add`, `yard-depots-edit` and `yard-depots-remove`
    /// shots: what a press opens on the page, once, over the depots as read.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_depots(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        if self.depots.posed || self.depots.read.is_none() || !state.starts_with("yard-depots-") {
            return;
        }
        self.depots.posed = true;
        match state.as_str() {
            "yard-depots-add" => {
                self.new_depot(window, cx);
                let home = self.means.machine.home.clone().unwrap_or_default();
                let view = cx.entity().downgrade();
                cx.defer(move |cx| {
                    let web = home.join("Projects/web");
                    let _ = view.update(cx, |this, cx| this.depot_folder_is(&web, cx));
                });
            }
            "yard-depots-edit" => self.edit_depot("footplate", window, cx),
            "yard-depots-far" => {}
            _ => self.confirm_remove_depot("footplate", cx),
        }
    }

    /// Runs `work`, a command of yardr, off the window's thread, and `then`
    /// with its answer unless another yard was opened since.
    pub(super) fn on_yardr<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        let opening = self.opening;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { work() }).await;
            this.update(cx, |this, cx| {
                if this.opening == opening {
                    then(this, answer, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Reads the depots again at the next frame.
    fn reread_depots(&mut self, cx: &mut Context<Self>) {
        self.depots.at = None;
        cx.notify();
    }

    /// Try Again: yardr itself first, where it could not be had.
    fn retry_depots(&mut self, cx: &mut Context<Self>) {
        if self.switch_program.is_none() {
            self.switch_retry(cx);
        }
        self.depots.said = None;
        self.reread_depots(cx);
    }

    /// The depot `name` as yardr last listed it.
    fn depot_read(&self, name: &str) -> Option<&Depot> {
        (self.depots.read.as_ref()?.iter()).find(|depot| depot.name == name)
    }

    /// The rows the keys walk: those of a yard whose depots can be changed.
    pub(crate) fn depot_names(&self) -> Vec<String> {
        let read = self.depots.read.as_ref().filter(|_| self.depots_near());
        (read.into_iter().flatten())
            .map(|depot| depot.name.clone())
            .collect()
    }

    /// The depot the keys act on, where they can.
    pub(crate) fn acted_depot(&self) -> Option<String> {
        let name = self.agents_band.clone().or_else(|| {
            let key = self.providers_menu.as_deref()?;
            key.strip_prefix("depot ").map(str::to_string)
        })?;
        (self.depots_shown() && self.changes_depots() && self.depot_read(&name).is_some())
            .then_some(name)
    }

    /// `.` and a press on a row's ⋯: its menu opens, or shuts again.
    pub(crate) fn toggle_depot_menu(&mut self, name: &str, cx: &mut Context<Self>) {
        let key = menu_key(name);
        let open = self.menu_at_dots(&key);
        self.next_act();
        if !open {
            self.providers_menu = Some(key);
        }
        cx.notify();
    }

    /// The entries of a depot's menu; none for one the yard has no more.
    pub(crate) fn depot_menu(&self, name: &str) -> Option<Vec<MenuEntry>> {
        self.depot_read(name)?;
        let held = !self.changes_depots() || self.depots.removing.is_some();
        let lined = self.model.as_ref()?.depot(name).is_some();
        let entry = |word: &str, label: &str, disabled, act| MenuEntry {
            selector: format!("depot {name} menu {word}"),
            label: label.to_string(),
            separated: word == "remove",
            danger: word == "remove",
            disabled,
            act,
            more: super::agents::MenuMore::default(),
        };
        let [edited, shown, removed] = [name; 3].map(str::to_string);
        Some(vec![
            entry(
                "edit",
                "Edit…",
                held,
                Box::new(move |this, window, cx| this.edit_depot(&edited, window, cx)),
            ),
            entry(
                "line",
                "Show in Lines",
                !lined,
                Box::new(move |this, window, cx| {
                    this.next_act();
                    this.select(model::Selected::Line(shown.clone()), window, cx)
                }),
            ),
            entry(
                "remove",
                "Remove…",
                held,
                Box::new(move |this, _, cx| this.confirm_remove_depot(&removed, cx)),
            ),
        ])
    }

    /// Enter: Edit… on the row walked to, or the question's Remove.
    pub(crate) fn depot_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.depots.confirm.clone() {
            return self.remove_depot(&name, cx);
        }
        if let Some(name) = self.acted_depot() {
            self.edit_depot(&name, window, cx);
        }
    }

    /// ⌘⌫ (Ctrl+Backspace): Remove… on the row walked to.
    pub(crate) fn walked_remove_depot(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.acted_depot() {
            self.confirm_remove_depot(&name, cx);
        }
    }

    /// Remove…: its question stands at the row's ⋯, and asks nothing of the
    /// yard yet.
    fn confirm_remove_depot(&mut self, name: &str, cx: &mut Context<Self>) {
        if !self.changes_depots() || self.depots.removing.is_some() {
            return;
        }
        self.next_act();
        self.agents_band = Some(name.to_string());
        self.agents_group_scroll_to = Some(name.to_string());
        self.depots.confirm = Some(name.to_string());
        cx.notify();
    }

    /// The question's Cancel, Esc, or a press outside it.
    pub(crate) fn cancel_remove_depot(&mut self, cx: &mut Context<Self>) {
        self.depots.confirm = None;
        cx.notify();
    }

    /// The question's Remove. The yard refuses it while beads or sessions
    /// are in the depot, which its row then says.
    fn remove_depot(&mut self, name: &str, cx: &mut Context<Self>) {
        let (Some(cli), Some(depot)) = (self.depot_cli(), self.depot_read(name).cloned()) else {
            return;
        };
        self.next_act();
        self.depots.removing = Some(depot.name.clone());
        let asked = depot.name.clone();
        self.on_yardr(
            cx,
            move || cli.remove_depot(&asked),
            move |this, removed, cx| {
                this.depots.removing = None;
                match removed {
                    Ok(()) => {
                        let home = this.means.machine.home.as_deref();
                        let folder = short_path(&depot.path, home);
                        let said = format!("{} removed. Its files stay in {folder}", depot.name);
                        this.agents_band = None;
                        this.done(said, cx);
                    }
                    Err(why) => this.depot_failed(&depot.name, NOT_REMOVED, why, cx),
                }
                this.reread_depots(cx);
            },
        );
    }

    /// What did not go of `name` is said at its row, and over the window
    /// where the page is not in view.
    fn depot_failed(
        &mut self,
        name: &str,
        what: &'static str,
        why: String,
        cx: &mut Context<Self>,
    ) {
        if !self.depots_shown() || self.depot_read(name).is_none() {
            return self.notice(format!("{name}: {} ({why})", what.to_lowercase()), cx);
        }
        self.agents_group_scroll_to = Some(name.to_string());
        self.depots.failed = Some((name.to_string(), what, why));
        cx.notify();
    }

    /// A depot was saved: what it was can come back once.
    fn depot_saved(&mut self, undo: DepotUndo, cx: &mut Context<Self>) {
        let saved = Notice::done(format!("{} saved", undo.is.name));
        self.depots.undo = Some(undo);
        self.say_in(self.session, saved.with(NoticeAct::Undo(Undo::Depot)), cx);
    }

    /// ⌘Z (Ctrl+Z) on the page, or the toast's Undo: the last save is put
    /// back, once, unless the depot was changed since.
    pub(crate) fn undo_depot_save(&mut self, cx: &mut Context<Self>) {
        let Some(cli) = self.depot_cli().filter(|_| self.changes_depots()) else {
            return;
        };
        let Some(undo) = self.depots.undo.take() else {
            return;
        };
        self.drop_depot_toast(cx);
        self.next_act();
        let name = undo.is.name.clone();
        self.on_yardr(
            cx,
            move || form::put_back(&cli, &undo),
            move |this, undone, cx| {
                match undone {
                    Ok(()) => this.done(format!("{name} is as it was"), cx),
                    Err(why) => this.depot_failed(&name, NOT_UNDONE, why, cx),
                }
                this.reread_depots(cx);
            },
        );
    }

    fn drop_depot_toast(&mut self, cx: &mut Context<Self>) {
        let offers = (self.model.as_ref())
            .is_some_and(|m| m.notice.act == Some(NoticeAct::Undo(Undo::Depot)));
        if offers {
            self.notice(String::new(), cx);
        }
    }

    /// The undo stands only while the depot reads as the save left it.
    fn drop_stale_depot_undo(&mut self) {
        let stale = (self.depots.undo.as_ref())
            .is_some_and(|undo| self.depot_read(&undo.is.name) != Some(&undo.is));
        if !stale {
            return;
        }
        self.depots.undo = None;
        if let Some(model) = self.model.as_mut()
            && model.notice.act == Some(NoticeAct::Undo(Undo::Depot))
        {
            model.notice.act = None;
        }
    }

    /// What the page's foot keeps of its key hint bar where none is drawn.
    pub(crate) fn depot_undo_promise(&self) -> Option<String> {
        let undo = (self.depots.undo.as_ref()).filter(|_| self.depots.confirm.is_none())?;
        let key = spell(UNDO_KEY, MAC);
        let name = &undo.is.name;
        Some(format!("The change to {name} can be taken back with {key}"))
    }

    /// The page's key hint bar.
    pub(crate) fn depot_bar_keys(&self) -> Vec<Row> {
        if self.depots.confirm.is_some() {
            return vec![row("escape", "cancel", MAC), row(EDIT_KEY, "remove", MAC)];
        }
        if !self.changes_depots() {
            return Vec::new();
        }
        let mut keys = match self.depot_names().is_empty() {
            true => Vec::new(),
            false => vec![
                row("\u{2191}\u{2193}", "depot", MAC),
                row(".", "menu", MAC),
                row(EDIT_KEY, "edit", MAC),
            ],
        };
        keys.push(row(NEW_KEY, "add depot", MAC));
        if self.depots.undo.is_some() {
            keys.push(row(UNDO_KEY, "undo", MAC));
        }
        keys
    }

    /// The button of the page's head, where there is one: Add Depot…, or for
    /// a yard at an address the way to ask its yardmaster for a depot.
    pub(crate) fn depots_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.depots_near() {
            self.depot_cli()?;
            let tip = super::commands::tip(super::commands::Id::YardNewDepot);
            return Some(
                ui::button_bezel("depots add", "Add Depot…")
                    .map(|button| ui::tipped(button, "depots add", tip))
                    .disabled(!self.adds_depots())
                    .on_click(cx.listener(|this, _, window, cx| this.new_depot(window, cx)))
                    .into_any_element(),
            );
        }
        self.yardmaster_line()?;
        Some(
            ui::button_bezel("depots ask", "Ask Yardmaster…")
                .on_click(cx.listener(|this, _, window, cx| this.ask_for_depot(window, cx)))
                .into_any_element(),
        )
    }

    /// The + at the head of the depots in Lines, which does what the page's
    /// button does.
    pub(crate) fn depots_plus(&self, cx: &mut Context<Self>) -> Option<Button> {
        let plus = |tip| ui::in_row(ui::button_symbol("lines add depot", IconName::Plus, tip));
        match self.switch_for() {
            SwitchFor::Near(_) => {
                self.depot_cli()?;
                let tip = super::commands::tip(super::commands::Id::YardNewDepot);
                let button = plus(tip).disabled(!self.adds_depots());
                Some(button.on_click(cx.listener(|this, _, window, cx| this.new_depot(window, cx))))
            }
            SwitchFor::Far => {
                self.yardmaster_line()?;
                let tip = tip_of("Ask Yardmaster for a Depot…", None);
                Some(
                    plus(tip).on_click(
                        cx.listener(|this, _, window, cx| this.ask_for_depot(window, cx)),
                    ),
                )
            }
            SwitchFor::NoHome => None,
        }
    }

    /// The yardmaster's conversation, where the yard has one.
    pub(crate) fn yardmaster_line(&self) -> Option<model::Selected> {
        let model = self.model.as_ref()?;
        (model.crew_context_offered(model::YARDMASTER))
            .then(|| model::Selected::Conversation(model::YARDMASTER.to_string()))
    }

    fn ask_for_depot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_yardmaster_for(model::DEPOT_WANTED, window, cx);
    }

    /// Ask Yardmaster…: its conversation opens with the words of the request
    /// in the line, for the person to finish and send.
    pub(crate) fn ask_yardmaster_for(
        &mut self,
        wanted: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(line) = self.yardmaster_line() else {
            return;
        };
        self.next_act();
        self.select(line, window, cx);
        let typed = self.line.read(cx).value().to_string();
        let words = model::build_discuss_line(&typed, wanted);
        self.set_line_in_window(words, Some(window), cx);
        window.focus(&self.line.focus_handle(cx), cx);
    }

    /// The page, under its head.
    pub(crate) fn depots_page(
        &self,
        body: Stateful<Div>,
        model: &Model,
        room: (f32, f32),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        match self.switch_for() {
            SwitchFor::Near(_) => self.near_depots(body, model, room, palette, cx),
            SwitchFor::Far => self.far_depots(body, model, room, palette),
            SwitchFor::NoHome => body.child(ui::setting_note(
                "depots no home",
                "This entry names no yard home, so its depots are neither read nor changed here.",
                palette,
            )),
        }
    }

    fn near_depots(
        &self,
        body: Stateful<Div>,
        model: &Model,
        (pane, rem): (f32, f32),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        // Why they could not be read, or why yardr is not there to be asked.
        let missing = (self.switch_note.as_ref())
            .filter(|_| self.switch_program.is_none() && !self.switch_reading);
        let said = self.depots.said.as_ref().or(missing).map(|why| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .pb_4()
                .child(fault_line("depots said", why.clone(), palette))
                .child(
                    ui::button_bezel("depots again", "Try Again")
                        .on_click(cx.listener(|this, _, _, cx| this.retry_depots(cx))),
                )
        });
        let unread = said.is_none() && self.depots.read.is_none();
        let adding = (self.depots.adding.as_ref()).filter(|_| self.depots.form.is_none());
        let body =
            body.children(said)
                .children(unread.then(|| {
                    ui::setting_note("depots asking", "Reading the yard’s depots…", palette)
                }))
                .children(adding.map(|name| {
                    ui::setting_note("depots adding", format!("Adding {name}…"), palette).pb_4()
                }));
        let Some(read) = self.depots.read.as_ref() else {
            return body;
        };
        if read.is_empty() {
            let button = ui::button_filled("depots add first", "Add Depot…")
                .disabled(!self.adds_depots())
                .on_click(cx.listener(|this, _, window, cx| this.new_depot(window, cx)));
            return body.child(ui::empty_state(
                "depots none",
                ui::track_glyph_at(32., palette.faint).into_any_element(),
                "No Depots",
                "A depot is a project’s folder. Add one to give the yard work in it.",
                Some(button),
                palette,
            ));
        }
        let widths = columns(row_room(pane, rem), DOTS_ROOM, COLUMNS);
        let last = read.len() - 1;
        let rows: Vec<AnyElement> = (read.iter().enumerate())
            .map(|(at, depot)| {
                self.depot_row(depot, model, (at == 0, at == last), widths, palette, cx)
            })
            .collect();
        body.child(
            page_group("depots", palette)
                .children(widths.map(|widths| heads(COLUMNS, widths, palette)))
                .children(rows),
        )
    }

    fn depot_row(
        &self,
        depot: &Depot,
        model: &Model,
        ends: (bool, bool),
        widths: Option<[f32; 4]>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = depot.name.clone();
        let at = |i: usize| widths.map(|widths| widths[i]);
        let quiet = |selector: &str, words: &str| {
            said(format!("depot {name} {selector}"), words.to_string())
                .text_color(palette.faint)
                .into_any_element()
        };
        let told = |selector: &str, words: &str| {
            let selector = format!("depot {name} {selector}");
            let whole = words.to_string();
            said(selector.clone(), words.to_string())
                .id(SharedString::from(selector))
                .truncate()
                .tooltip(move |window, cx| {
                    crate::select::Tooltip::new(whole.clone()).build(window, cx)
                })
                .into_any_element()
        };
        let failed = (self.depots.failed.as_ref()).filter(|(failed, _, _)| *failed == name);
        let under = match (failed, self.depots.removing.as_ref() == Some(&name)) {
            (Some((_, what, _)), _) => Some((*what, palette.warn)),
            (None, true) => Some((REMOVING, palette.faint)),
            (None, false) => None,
        };
        let under = under.map(|(words, ink)| {
            said(format!("depot {name} under"), words)
                .text_color(ink)
                .into_any_element()
        });
        let home = self.means.machine.home.as_deref();
        let cells = vec![
            cell(
                at(0),
                told("name", &name),
                under.into_iter().collect(),
                palette,
            ),
            cell(
                at(1),
                told("folder", &short_path(&depot.path, home)),
                Vec::new(),
                palette,
            ),
            cell(
                at(2),
                match depot.base.is_empty() {
                    true => quiet("base", "None"),
                    false => told("base", &depot.base),
                },
                Vec::new(),
                palette,
            ),
            cell(
                at(3),
                match flow_of(model.depot(&name)) {
                    None => quiet("flow", "None"),
                    Some(flow) => ui::named(
                        said(format!("depot {name} flow"), names::flow(flow).to_string())
                            .truncate(),
                        format!("depot {name} flow called"),
                        names::flow(flow),
                        flow,
                    ),
                },
                Vec::new(),
                palette,
            ),
        ];
        let key = menu_key(&name);
        let state = RowState::of(
            self.agents_band.as_deref() == Some(name.as_str()),
            self.menu_at_dots(&key) || self.menu_at_pointer(&key),
        );
        let pressed = name.clone();
        let shown = self.agents_group_scroll_to.as_deref() == Some(name.as_str());
        let row = page_row(format!("depot {name}"), ends, state, true, palette)
            .child(laid(cells, COLUMNS, widths, palette).flex_1())
            .child(self.depot_end(depot, palette, cx))
            .when(shown, |row| {
                row.child(self.brought_in_view(&self.depots.scroll, ends.0, cx))
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                match event.click_count() {
                    1 => {
                        this.next_act();
                        this.agents_band = Some(pressed.clone());
                        cx.notify();
                    }
                    2 if this.changes_depots() => this.edit_depot(&pressed, window, cx),
                    _ => {}
                }
            }));
        menu_on_right_press(row, key, cx).into_any_element()
    }

    /// A row's ⋯, with what hangs from it: its menu, the question before a
    /// removal, or why one did not go.
    fn depot_end(&self, depot: &Depot, palette: Palette, cx: &mut Context<Self>) -> Div {
        let name = depot.name.clone();
        let spot = format!("depot {name} edit");
        let key = menu_key(&name);
        let menu = (self.menu_at_dots(&key))
            .then(|| self.open_menu_for(&key))
            .flatten()
            .map(|menu| menu_frame(format!("depot {name} menu"), menu, cx));
        let float = self.depot_float(depot, &spot, palette, cx);
        // The ⋯ stands selected while its menu or its popover does under it.
        let dots = dots_control(
            format!("depot {name} dots"),
            self.menu_at_dots(&key) || float.is_some(),
            cx.listener(move |this, _, _, cx| this.toggle_depot_menu(&name, cx)),
        );
        div()
            .flex_none()
            // A press on a control is not the row's.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(kit_hang(dots, spot, &self.panel_spots, float.or(menu)))
    }

    fn depot_float(
        &self,
        depot: &Depot,
        spot: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let name = depot.name.clone();
        if self.depots.confirm.as_ref() == Some(&name) {
            let routes = (self.model.as_ref())
                .and_then(Model::routes)
                .unwrap_or_default();
            let own = routes
                .iter()
                .filter(|route| route.depot.as_ref() == Some(&name))
                .count();
            let folder = short_path(&depot.path, self.means.machine.home.as_deref());
            let ask = Question::new(
                format!("depot {name} confirm"),
                format!("Remove {name} from this yard?"),
                self.panel_spots.hang(spot, CONFIRM_TALL),
            )
            .body(removal_words(own, &folder));
            return Some(confirm_popover(
                ask,
                "remove",
                "Remove",
                true,
                palette,
                cx,
                Footplate::cancel_remove_depot,
                move |this, cx| this.remove_depot(&name, cx),
            ));
        }
        let (_, what, why) =
            (self.depots.failed.as_ref()).filter(|(failed, _, _)| *failed == name)?;
        Some(why_panel(
            format!("depot {name}"),
            what.to_string(),
            why,
            None,
            self.panel_spots.hang(spot, WHY_TALL),
            palette,
            cx,
        ))
    }

    /// The depots of a yard at an address, as it tells of them.
    fn far_depots(
        &self,
        body: Stateful<Div>,
        model: &Model,
        (pane, rem): (f32, f32),
        palette: Palette,
    ) -> Stateful<Div> {
        let depots = model.depots();
        let widths = columns(row_room(pane, rem), 0., FAR_COLUMNS);
        let at = |i: usize| widths.map(|widths| widths[i]);
        let last = depots.len().saturating_sub(1);
        let rows: Vec<Stateful<Div>> = (depots.iter().enumerate())
            .map(|(place, depot)| {
                let name = &depot.name;
                let told = |i, selector: &str, words: String| {
                    let words = said(format!("depot {name} {selector}"), words);
                    cell(at(i), words.into_any_element(), Vec::new(), palette)
                };
                let kind = match depot.kind.as_str() {
                    "dir" => "Folder",
                    _ => "Repository",
                };
                let flow = flow_of(Some(depot)).unwrap_or("None");
                let line = said(format!("depot {name} flow"), names::flow(flow).to_string());
                let key = format!("depot {name} flow called");
                let line = ui::named(line, key, names::flow(flow), flow);
                let cells = vec![
                    told(0, "name", name.clone()),
                    told(1, "kind", kind.to_string()),
                    cell(at(2), line, Vec::new(), palette),
                ];
                page_row(
                    format!("depot {name}"),
                    (place == 0, place == last),
                    RowState::Rest,
                    false,
                    palette,
                )
                .child(laid(cells, FAR_COLUMNS, widths, palette).flex_1())
            })
            .collect();
        let group = (!rows.is_empty()).then(|| {
            page_group("depots", palette)
                .children(widths.map(|widths| heads(FAR_COLUMNS, widths, palette)))
                .children(rows)
        });
        body.children(group).child(
            ui::measure(
                FORM_WIDTH,
                false,
                ui::setting_note("depots far", FAR_NOTE, palette),
            )
            .pt_4(),
        )
    }
}

/// What a yard at an address allows, under its depots.
const FAR_NOTE: &str = "This yard runs on another machine. Its yardmaster can add a depot, with a card you approve. Depots are changed and removed on that machine.";

/// The head's tip: what a depot is.
pub(crate) fn depots_tip() -> ui::Tip {
    tip_of("Depots", None).help("The folders and repositories this yard’s work is done in.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A depot's flow is the one of its own beads: by its name where it is
    /// the yard's, and as the repository's where it comes from there.
    #[test]
    fn a_depot_s_flow_is_its_own_beads_one() {
        let depot = |flows: serde_json::Value| -> FlowDepot {
            serde_json::from_value(serde_json::json!({"name": "web", "flows": flows})).unwrap()
        };
        let store = depot(serde_json::json!([
            {"name": "issue", "type": "issue", "source": "store"},
            {"name": "default", "type": "", "source": "store"},
        ]));
        assert_eq!(flow_of(Some(&store)), Some("default"));
        for source in ["repo@abcdef0", "repo (directory)"] {
            let own = depot(serde_json::json!([{"name": "default", "source": source}]));
            assert_eq!(flow_of(Some(&own)), Some(REPOSITORY_S_OWN));
        }
        let typed = depot(serde_json::json!([
            {"name": "issue", "type": "issue", "source": "store"},
        ]));
        assert_eq!(flow_of(Some(&typed)), None);
        assert_eq!(flow_of(Some(&depot(serde_json::json!([])))), None);
        assert_eq!(flow_of(None), None);
    }
}
