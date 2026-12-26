//! The changes of a line that wait for one save, on a yard that takes a flow
//! whole (`PutDepotFlow`, `line_draft::saves_whole`): Add, Rename, Delete, the
//! role, number and pace of a stage and its text each stand on the track as
//! they are made, with a mark, and nothing is written. Under the line's name
//! one row counts them, with the way back (Undo, ⌘Z), Discard, and Review…,
//! which opens a sheet with every change in it and the one Save. A yard at an
//! address takes the same save. On a yard from before it Build writes each
//! change at once (`LineChanges::Here`) or asks the yardmaster for it.
//!
//! What no flow says is written around that save. On the yard's own machine a
//! new stage's group and routes are made before it and taken away again where
//! it is refused, and a renamed stage's routes follow after it. Another
//! machine's yard takes neither from here, so its yardmaster is asked for them
//! once the line stands.
use super::repo::RepoList;
use super::*;
use crate::api::{Client, Error, FlowSave, LineGroup, LineRoute};
use crate::line_draft::{self, LineDraft, Part, Step, Works};
use crate::line_repo::GoBack;
use crate::setup::Yardr;

/// What a sheet over a line is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SheetFor {
    /// The review of the changes that wait, and their Save.
    Save,
    /// The files of the repository that read otherwise than the yard's flow.
    Apply,
    /// Going back to the repository's flows, or to the depot's own.
    Back(GoBack),
}

/// A sheet over a line, of the flow the beads of `kind` in `depot` follow.
pub(crate) struct LineSheet {
    pub(crate) depot: String,
    pub(crate) kind: String,
    pub(crate) of: SheetFor,
    /// The flow as the yard had it when what the sheet shows was read: a Save
    /// pressed over another shows that one first.
    pub(super) over: String,
    pub(crate) typeback: Entity<InputState>,
    pub(crate) sending: bool,
    pub(super) said: Option<String>,
    /// The files, for [`SheetFor::Apply`].
    pub(super) list: Option<RepoList>,
}

/// What a save of a line came to.
struct Saved {
    flow: Option<LineFlow>,
    /// What went wrong after it, which leaves the save standing.
    left: Option<String>,
    asks: Vec<String>,
}

/// A save that did not go: why, whether it may have gone all the same, and the
/// group that was made for it and stays.
struct NotSaved {
    why: String,
    lost: bool,
    made: Vec<String>,
}

/// The save of a line and what is written around it on the yard's machine.
struct Saving {
    save: FlowSave,
    works: Vec<(String, Works)>,
    renames: Vec<(String, String)>,
    /// The depots that follow the flow, whose own routes a rename moves.
    followers: Vec<String>,
    /// None for a yard of another machine.
    cli: Option<Yardr>,
}

impl Saving {
    /// Makes what the new stages need, saves the line, then moves the routes
    /// of the renamed ones. A stage nobody reaches yet is no harm, and one
    /// that beads reach with nobody to work it is, so the routes stand first;
    /// a refusal takes them away again.
    fn run(self, client: &Client, me: &str, previous: &str) -> Result<Saved, NotSaved> {
        let (mut routes, mut made) = (Vec::new(), Vec::new());
        let back = |cli: &Yardr, routes: &[String]| -> String {
            let left: Vec<&String> = (routes.iter())
                .filter(|id| cli.remove_route(id).is_err())
                .collect();
            match left.is_empty() {
                true => String::new(),
                false => " A route made for it stays in Routing.".to_string(),
            }
        };
        if let Some(cli) = &self.cli {
            for (stage, works) in &self.works {
                let mut write = || -> Result<(), String> {
                    if let Some(options) = &works.options {
                        cli.add_group(&works.group, options)?;
                        made.push(works.group.clone());
                    }
                    for depot in &works.depots {
                        routes.push(cli.add_route(stage, depot, &works.group)?);
                    }
                    Ok(())
                };
                if let Err(why) = write() {
                    let left = back(cli, &routes);
                    return Err(NotSaved {
                        why: format!("Not saved: {}.{left}", why.trim_end_matches('.')),
                        lost: false,
                        made,
                    });
                }
            }
        }
        let flow = match client.put_depot_flow(&self.save, me, true) {
            Ok(flow) => flow,
            Err(err) => {
                // One with no answer may have gone: what it needs stays.
                let lost = model::answer_lost(&err);
                let left = match &self.cli {
                    Some(cli) if !lost => back(cli, &routes),
                    _ => String::new(),
                };
                return Err(NotSaved {
                    why: format!("{}{left}", save_failed_words(&err)),
                    lost,
                    made,
                });
            }
        };
        let left = (self.cli.as_ref()).and_then(|cli| self.move_routes(cli, client, &routes).err());
        // What the yardmaster of another machine's yard is asked for once the
        // line stands.
        let mut asks: Vec<String> = Vec::new();
        if self.cli.is_none() {
            let line = flow.as_ref().map_or(previous, |flow| flow.name.as_str());
            asks.extend(self.renames.iter().map(|(from, to)| {
                model::LineAsked::StageRoutes {
                    line,
                    stage: from,
                    to,
                }
                .words()
            }));
            // Move old routes before assigning a newly freed name.
            for (stage, works) in &self.works {
                if !works.asked.is_empty() {
                    asks.push(model::stage_worked(line, stage, &works.asked));
                }
            }
        }
        Ok(Saved { flow, left, asks })
    }

    /// Each route of a depot's own that names a renamed stage is made anew for
    /// the name it has now, and the old one removed. They are read once, before
    /// the first moves, so that none moves on with a stage that takes the name
    /// of another; those `made` with the save have their stage's name already.
    fn move_routes(&self, cli: &Yardr, client: &Client, made: &[String]) -> Result<(), String> {
        let Some((_, first)) = self.renames.first() else {
            return Ok(());
        };
        let stays = |to: &str, why: String| {
            format!(
                "Who works {to} was not carried over: {}. Choose it in the stage’s panel.",
                why.trim_end_matches('.')
            )
        };
        let followers: Vec<&str> = self.followers.iter().map(String::as_str).collect();
        let mut routes = (client.routes()).map_err(|err| stays(first, err.to_string()))?;
        routes.retain(|route| !made.contains(&route.id));
        for (from, to) in &self.renames {
            for route in model::build_rename_routes(&routes, &followers, from) {
                cli.restate_route(route, to)
                    .and_then(|_| cli.remove_route(&route.id))
                    .map_err(|why| stays(to, why))?;
            }
        }
        Ok(())
    }
}

/// Why a save of a line did not go, or that it may have.
pub(super) fn save_failed_words(err: &Error) -> String {
    match model::answer_lost(err) {
        true => format!("This may have been saved, no answer came: {err}"),
        false => format!("Not saved: {err}"),
    }
}

/// What a save of a line weighs.
const LINE_WEIGHT: &str = "changes the line that every bead in it follows";

/// What the sheet says where the line is no more the one it was opened over.
pub(super) const LINE_CHANGED: &str =
    "The line changed since this was opened. Look at it again, then press once more.";

/// The line as the yard has it that a sheet was looked at over: the flow by its
/// digest, and every flow of the depot where all of them go back.
fn sheet_over(model: &Model, depot: &str, kind: &str, of: SheetFor) -> Option<String> {
    let read = model.flow_as_read(depot, kind)?;
    Some(match of {
        SheetFor::Back(GoBack::Take) => (model.line_as_read(depot)?.flows.iter())
            .map(|flow| format!("{} {}\n", flow.flow_type, flow.digest))
            .collect(),
        _ => read.digest.clone(),
    })
}

impl Footplate {
    /// How the operator changes `flow` from this window, if they can: as a
    /// draft that one save writes where the yard takes a flow whole, whatever
    /// machine it is on and wherever the flow comes from; else at once, or by
    /// the yardmaster, and only a flow the yard keeps itself.
    pub(crate) fn flow_changes(&self, flow: &LineFlow) -> Option<LineChanges> {
        let model = self.model.as_ref().filter(|model| model.is_operator())?;
        if line_draft::saves_whole(flow) && model.is_operator() {
            return Some(LineChanges::Draft);
        }
        self.line_changes().filter(|_| flow.in_store())
    }

    /// What the button that makes a change of `flow` is called.
    pub(super) fn flow_act(&self, flow: &LineFlow, here: &'static str) -> &'static str {
        match self.flow_changes(flow) {
            Some(LineChanges::Asked) => ASK_YARDMASTER,
            _ => here,
        }
    }

    /// The flow open in Build, where changes of it wait or were just let go.
    fn drafted(&self) -> Option<(&LineDraft, &str, &str)> {
        let model = self.model.as_ref().filter(|model| model.building())?;
        let Some(Selected::Flow(depot, _, kind)) = model.selected() else {
            return None;
        };
        Some((model.draft(depot, kind)?, depot, kind))
    }

    /// Whether the text of a stage of `flow` waits with the line's other
    /// changes when it is kept: there are some, and one save writes all.
    pub(crate) fn text_waits(&self, depot: &str, kind: &str) -> bool {
        (self.model.as_ref())
            .and_then(|model| model.draft(depot, kind))
            .is_some_and(|draft| !draft.steps.is_empty())
    }

    /// Takes one more change of a line.
    pub(crate) fn draft_take(
        &mut self,
        depot: &str,
        kind: &str,
        step: Step,
        cx: &mut Context<Self>,
    ) {
        self.change(cx, |m| {
            m.draft_take(depot, kind, step);
            Vec::new()
        });
    }

    /// Whether ⌘Z takes back a change of the line that shows.
    pub(crate) fn draft_undoes(&self) -> bool {
        !self.line_filing
            && self
                .drafted()
                .is_some_and(|(draft, ..)| !draft.steps.is_empty() || !draft.discarded.is_empty())
    }

    /// Undo, and ⌘Z: the newest change goes, or what a Discard let go of is
    /// back. The panel stays with a stage that has its old name again.
    pub(crate) fn draft_undo(&mut self, cx: &mut Context<Self>) {
        if !self.draft_undoes() {
            return;
        }
        let Some((depot, kind)) = (self.drafted()).map(|(_, d, k)| (d.to_string(), k.to_string()))
        else {
            return;
        };
        let mut undone = None;
        self.change(cx, |m| {
            undone = (m.draft_change(&depot, &kind, LineDraft::undo)).flatten();
            Vec::new()
        });
        if let (Some(Step::Renamed { from, to }), Some(pick)) = (undone, self.build_pick.as_mut())
            && pick.depot == depot
            && pick.flow_type == kind
            && pick.stage == to
        {
            pick.stage = from;
        }
    }

    fn draft_discard(&mut self, cx: &mut Context<Self>) {
        let Some((depot, kind)) = (self.drafted()).map(|(_, d, k)| (d.to_string(), k.to_string()))
        else {
            return;
        };
        if !self.line_filing {
            self.change(cx, |m| {
                m.draft_change(&depot, &kind, LineDraft::discard);
                Vec::new()
            });
        }
    }

    /// Lets go of a draft that only says something by now.
    fn draft_read(&mut self, cx: &mut Context<Self>) {
        let Some((depot, kind)) = (self.drafted()).map(|(_, d, k)| (d.to_string(), k.to_string()))
        else {
            return;
        };
        self.change(cx, |m| {
            m.draft_change(&depot, &kind, |draft| draft.dropped.clear());
            if m.draft(&depot, &kind)
                .is_some_and(|draft| draft.steps.is_empty())
            {
                m.draft_drop(&depot, &kind);
            }
            Vec::new()
        });
    }

    /// The row under the line's name while changes of it wait: how many, the
    /// newest with its Undo, Discard and Review…; or what a Discard let go of,
    /// with the way back; and what went by itself as the line changed.
    pub(super) fn draft_row(
        &self,
        depot: &str,
        flow: &LineFlow,
        covered: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let draft = self.model.as_ref()?.draft(depot, &flow.flow_type)?;
        let (count, gone) = (draft.steps.len(), draft.discarded.len());
        let changes = |n: usize| model::count_phrase(n, "change", "changes");
        let words = match (count, gone) {
            (0, 0) => None,
            (0, gone) => Some(format!("{} discarded", changes(gone))),
            (count, _) => Some(format!("{}, not saved", changes(count))),
        };
        let held = covered || self.line_filing;
        let row = words.map(|words| {
            let newest = draft.steps.last().map(Step::words);
            let tip = ui::tip_of("Undo", Some(keys::spell("secondary-z", super::super::MAC)));
            let tip = match &newest {
                Some(words) => tip.help(format!("{words}.")),
                None => tip,
            };
            let undo = ui::in_row(ui::button_plain("build draft undo", "Undo"))
                .disabled(held)
                .on_click(cx.listener(|this, _, _, cx| this.draft_undo(cx)));
            let discard = (count > 0).then(|| {
                ui::in_row(ui::button_plain("build draft discard", "Discard"))
                    .disabled(held)
                    .on_click(cx.listener(|this, _, _, cx| this.draft_discard(cx)))
            });
            // A form that stands has its own act, which comes first.
            let form =
                self.build_plus.is_some() || self.build_rename.is_some() || self.worker_chosen();
            let review = (count > 0).then(|| {
                ui::in_row(match form {
                    true => ui::button_bezel("build draft review", "Review…"),
                    false => ui::button_filled("build draft review", "Review…"),
                })
                .disabled(held || form || self.line_held() || self.reconnecting())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_line_sheet(SheetFor::Save, window, cx)
                }))
            });
            self.clear_of_toast(div())
                .debug_selector(|| "build draft".to_string())
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .text_size(rems(TYPE_BODY))
                .child(
                    div()
                        .debug_selector({
                            let at = format!("build draft says {words}");
                            move || at.clone()
                        })
                        .child(words),
                )
                .child(ui::tipped(undo, "build draft undo", tip))
                .children(discard)
                .children(review)
        });
        let dropped = (!draft.dropped.is_empty()).then(|| {
            div()
                .debug_selector(|| "build draft dropped".to_string())
                .flex()
                .items_start()
                .gap_2()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.warn)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .children(draft.dropped.iter().map(|words| begun(words))),
                )
                .child(
                    ui::in_row(ui::button_plain("build draft dropped close", "Close"))
                        .on_click(cx.listener(|this, _, _, cx| this.draft_read(cx))),
                )
        });
        (row.is_some() || dropped.is_some()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .pt_1()
                .children(row)
                .children(dropped)
        })
    }

    /// Opens a sheet over the line that shows. One stands at a time, and none
    /// over an editor or while a write is with the yard.
    pub(crate) fn open_line_sheet(
        &mut self,
        of: SheetFor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.line_held() || self.build_editor_stands() || self.line_sheet.is_some() {
            return;
        }
        let Some(Selected::Flow(depot, _, kind)) =
            (self.model.as_ref()).and_then(|m| m.building().then(|| m.selected())?)
        else {
            return;
        };
        let (depot, kind) = (depot.clone(), kind.clone());
        let Some(over) = (self.model.as_ref()).and_then(|m| sheet_over(m, &depot, &kind, of))
        else {
            return;
        };
        let typeback = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &typeback,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.line_sheet_go(cx),
                InputEvent::Change => {
                    if let Some(sheet) = this.line_sheet.as_mut() {
                        sheet.said = None;
                    }
                    cx.notify()
                }
                _ => {}
            },
        )
        .detach();
        self.source_details = None;
        self.build_delete = None;
        self.decision.set_offset(gpui::point(px(0.), px(0.)));
        window.focus(&self.focus.clone(), cx);
        self.line_sheet = Some(LineSheet {
            depot,
            kind,
            of,
            over,
            typeback,
            sending: false,
            said: None,
            list: None,
        });
        self.read_repo_list(cx);
        cx.notify();
    }

    /// Whether a sheet stands over the line that shows.
    pub(crate) fn line_sheet_stands(&self) -> bool {
        self.line_sheet.as_ref().is_some_and(|sheet| {
            (self.model.as_ref()).is_some_and(|model| {
                model.building()
                    && matches!(model.selected(), Some(Selected::Flow(depot, _, kind))
                        if *depot == sheet.depot && *kind == sheet.kind)
            }) && self.new_line_form().is_none()
                && !self.build_editor_stands()
        })
    }

    /// Cancel, and Esc. A save that is with the yard goes on, and is told of
    /// in the toast.
    pub(crate) fn shut_line_sheet(&mut self, cx: &mut Context<Self>) {
        if self.line_sheet.take().is_some() {
            let (focus, handle) = (self.focus.clone(), self.handle);
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
            });
        }
        cx.notify();
    }

    /// What of the sheet the gate names: the flow's name as the line reads it,
    /// which is typed back where there is no unlock.
    fn line_sheet_name(&self) -> Option<String> {
        let sheet = self.line_sheet.as_ref()?;
        let read = (self.model.as_ref()?).flow_as_read(&sheet.depot, &sheet.kind)?;
        Some(read.name.clone())
    }

    /// The press of the sheet's own button: through the gate, then the write.
    fn line_sheet_go(&mut self, cx: &mut Context<Self>) {
        if self.line_held() || self.reconnecting() || self.client.is_none() || self.repo_reads() {
            return;
        }
        let (Some(name), Some(sheet), Some(model)) =
            (self.line_sheet_name(), &self.line_sheet, &self.model)
        else {
            return;
        };
        if sheet.sending || sheet.of == SheetFor::Apply {
            return;
        }
        let (depot, kind, of) = (sheet.depot.clone(), sheet.kind.clone(), sheet.of);
        let now = sheet_over(model, &depot, &kind, of);
        let over = sheet.over.clone();
        let mut said = None;
        if now.as_ref() != Some(&over) {
            // What stands in the sheet by now is the changed line: it is seen
            // before it is saved over.
            said = Some(LINE_CHANGED.to_string());
        }
        let typed = !self.unlock_available();
        if said.is_none() && typed && sheet.typeback.read(cx).value().trim() != name {
            said = Some(format!(
                "The line’s name, {name}, was not typed back, so nothing was saved."
            ));
        }
        let Some(sheet) = self.line_sheet.as_mut() else {
            return;
        };
        if let Some(said) = said {
            sheet.said = Some(said);
            sheet.over = now.unwrap_or_default();
            return cx.notify();
        }
        sheet.sending = true;
        sheet.said = None;
        self.line_filing = true;
        cx.notify();
        let go = move |this: &mut Self, session: u64, cx: &mut Context<Self>| {
            // The line may have been read anew while the system's prompt stood.
            let now = (this.model_in(session)).and_then(|m| sheet_over(m, &depot, &kind, of));
            if now.as_ref() != Some(&over) {
                return this.line_moved_on(session, now.unwrap_or_default(), cx);
            }
            match of {
                SheetFor::Save => this.save_draft_in(session, depot, kind, cx),
                SheetFor::Back(back) => this.go_back_in(session, depot, kind, back, cx),
                SheetFor::Apply => {}
            }
        };
        let session = self.session;
        if typed {
            return go(self, session, cx);
        }
        let reason = crate::unlock::line_reason(&name, &self.yard);
        self.unlock_then(session, None, reason, cx, go, move |this, session, cx| {
            this.line_filed(session, None, cx);
        });
    }

    /// The line is another by the time the unlock is passed: nothing is sent,
    /// and the sheet shows it as it is `now`, for one more press.
    fn line_moved_on(&mut self, session: u64, now: String, cx: &mut Context<Self>) {
        let told = self.line_filed(session, Some(Err(LINE_CHANGED.to_string())), cx);
        if self.session == session
            && let Some(sheet) = self.line_sheet.as_mut()
        {
            sheet.over = now;
            let depot = sheet.depot.clone();
            // It was read while the sheet waited, which that let pass.
            self.line_sheet_read(&depot, cx);
        }
        if !told {
            let why = "Not saved: the line changed meanwhile. Look at it again.";
            self.say_in(session, model::Notice::fault(why.to_string()), cx);
        }
    }

    /// A write of the sheet's has its answer: the line may be written again,
    /// and the sheet shuts, or says why it did not go. Whether it says so in
    /// view.
    pub(super) fn line_filed(
        &mut self,
        session: u64,
        said: Option<Result<(), String>>,
        cx: &mut Context<Self>,
    ) -> bool {
        cx.notify();
        if self.session != session {
            if let Some(held) = self.held.values_mut().find(|h| h.session == session) {
                held.line_filing = false;
            }
            return false;
        }
        self.line_filing = false;
        let stands = self.line_sheet_stands();
        let Some(sheet) = self.line_sheet.as_mut().filter(|sheet| sheet.sending) else {
            return false;
        };
        sheet.sending = false;
        match said {
            None => stands,
            Some(Err(why)) => {
                sheet.said = Some(why);
                stands
            }
            Some(Ok(())) => {
                self.line_sheet = None;
                stands
            }
        }
    }

    /// Writes the changes of the line of `kind` in `depot` that wait.
    fn save_draft_in(&mut self, session: u64, depot: String, kind: String, cx: &mut Context<Self>) {
        let cli = self.draft_cli(session);
        let Some(model) = self.model_in(session) else {
            self.line_filed(session, None, cx);
            return;
        };
        let (Some((save, shown)), Some(draft), Some(read)) = (
            model.draft_save(&depot, &kind),
            model.draft(&depot, &kind),
            model.flow_as_read(&depot, &kind),
        ) else {
            self.line_filed(session, None, cx);
            return;
        };
        let (works, renames) = (draft.works(), draft.renames(shown));
        let followers = (model.flow_depots(&depot, read).into_iter())
            .map(str::to_string)
            .collect();
        let line = read.name.clone();
        let read_name = line.clone();
        let saving = Saving {
            save: save.clone(),
            works,
            renames,
            followers,
            cli,
        };
        self.ask_in(
            session,
            cx,
            move |client, me| saving.run(client, me, &line),
            move |this, result, cx| this.draft_saved(session, read_name, save, result, cx),
        );
    }

    fn draft_saved(
        &mut self,
        session: u64,
        line: String,
        save: FlowSave,
        result: Result<Saved, NotSaved>,
        cx: &mut Context<Self>,
    ) {
        let (depot, kind) = (save.depot.clone(), save.bead_type.clone());
        let said = match &result {
            Ok(_) => Ok(()),
            Err(refused) => Err(refused.why.clone()),
        };
        let told = self.line_filed(session, Some(said), cx);
        let mut asks = Vec::new();
        self.change_in(session, cx, |m| {
            match result {
                Ok(saved) => {
                    asks = saved.asks;
                    m.draft_drop(&depot, &kind);
                    let flow = saved.flow.as_ref();
                    if let Some(flow) = flow.filter(|flow| flow.name != line) {
                        m.follow_rename(&line, &flow.name);
                    }
                    let words = line_draft::saved_words(&save, flow);
                    let mut wrong = line_draft::save_warnings(&save, flow);
                    wrong.extend(saved.left);
                    m.notice = match wrong.is_empty() {
                        true => model::Notice::done(words),
                        false => model::Notice::fault(format!("{words} {}", wrong.join(" "))),
                    };
                }
                Err(refused) => {
                    m.draft_change(&depot, &kind, |draft| {
                        for group in &refused.made {
                            draft.made(group);
                        }
                        draft.sent = refused.lost.then(|| save.clone());
                    });
                    if !told {
                        m.notice = model::Notice::fault(refused.why);
                    }
                }
            }
            let mut effects = m.reread_line(&depot);
            effects.extend(m.reread_groups());
            effects
        });
        if self.session == session && !asks.is_empty() {
            self.ask_line_words(asks.join("\n\n"), cx);
        }
    }

    /// The yardr that writes what goes with a save, for a yard of this machine
    /// that is still the one open.
    fn draft_cli(&self, session: u64) -> Option<Yardr> {
        let model = self.model.as_ref().filter(|_| self.session == session)?;
        let mut cli = self.switch_yardr()?;
        cli.actor = Some(model.me().into());
        Some(cli)
    }

    /// The sheet over Build's pane, where one stands over `flow`.
    pub(super) fn build_line_sheet(
        &self,
        depot: &str,
        flow: &LineFlow,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet = self.line_sheet.as_ref()?;
        if !self.line_sheet_stands() || (&*sheet.depot, &sheet.kind) != (depot, &flow.flow_type) {
            return None;
        }
        let model = self.model.as_ref()?;
        let read = model.flow_as_read(depot, &flow.flow_type)?;
        let place = line_draft::place_words(depot, &flow.flow_type);
        let mono = select::mono(cx);
        let (title, act, weighs) = match sheet.of {
            SheetFor::Save => ("Review Changes".to_string(), "Save", LINE_WEIGHT),
            SheetFor::Apply => ("Apply to the Repository".to_string(), "", ""),
            SheetFor::Back(back) => (
                back.label(depot, self.folder_depot(depot)),
                "Switch",
                LINE_WEIGHT,
            ),
        };
        let head = sheet_head("", &title, format!("For {place}"), mono.clone(), palette);
        let mut body = div()
            .id("build line sheet body")
            .debug_selector(|| "build line sheet body".to_string())
            .flex_1()
            .min_h(rems(8.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3();
        let changes = match sheet.of {
            SheetFor::Save => line_draft::parts(read, flow),
            SheetFor::Apply => Vec::new(),
            SheetFor::Back(back) => {
                let line = model.line_as_read(depot)?;
                body = body.children(
                    (back.says(line, &flow.flow_type).into_iter())
                        .map(|words| div().text_size(rems(TYPE_BODY)).child(words)),
                );
                self.go_back_changes(line, flow, back)
            }
        };
        if sheet.of == SheetFor::Apply {
            body = body.child(self.repo_list(sheet, read, palette, cx));
        }
        for (n, part) in changes.iter().enumerate() {
            body = body.child(change_part(part, n, mono.clone(), palette));
        }
        if sheet.of == SheetFor::Save {
            // Another place of the flow's is changed with this one.
            body = body.children(
                (line_draft::also_changes(read, depot, &flow.flow_type)).map(|words| {
                    div()
                        .debug_selector(|| "build line sheet also".to_string())
                        .text_size(rems(TYPE_BODY))
                        .child(words)
                }),
            );
            body = body.children(self.draft_beside(depot, &flow.flow_type).map(|words| {
                div()
                    .debug_selector(|| "build line sheet beside".to_string())
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(words)
            }));
        }
        let mut foot = div().flex_none().flex().flex_col().gap_3();
        if !act.is_empty() {
            foot = foot.child(Self::stage_weight(
                model::weight_line("code", weighs),
                "build line sheet weight".to_string(),
                palette,
            ));
            if !self.unlock_available() {
                foot = foot.child(self.stage_typeback(
                    &sheet.typeback,
                    format!(
                        "Type the line's name, {}, to save this weighty change",
                        read.name
                    ),
                    &read.name,
                    "build line sheet",
                    palette,
                    cx,
                ));
            }
        }
        if let Some(said) = &sheet.said {
            foot = foot.child(Self::stage_fault(
                said.clone(),
                "build line sheet said".to_string(),
                palette,
            ));
        }
        let shuts = match act.is_empty() {
            true => "Close",
            false => "Cancel",
        };
        let go = (!act.is_empty()).then(|| {
            let label = match (sheet.sending, sheet.of) {
                (true, SheetFor::Save) => "Saving…",
                (true, _) => "Switching…",
                (false, _) => act,
            };
            ui::button_filled("build line sheet go", label)
                .disabled(
                    sheet.sending || self.line_held() || self.reconnecting() || self.repo_reads(),
                )
                .on_click(cx.listener(|this, _, _, cx| this.line_sheet_go(cx)))
        });
        foot = foot.child(
            self.clear_of_toast(div())
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    ui::button_bezel("build line sheet cancel", shuts)
                        .on_click(cx.listener(|this, _, _, cx| this.shut_line_sheet(cx))),
                )
                .children(go),
        );
        let parts = vec![
            head.into_any_element(),
            body.into_any_element(),
            foot.into_any_element(),
        ];
        Some(self.build_layer("build line sheet", parts, floor, pane, palette, cx))
    }

    /// What is written beside the flow with a save, which the flow's lines do
    /// not say.
    fn draft_beside(&self, depot: &str, kind: &str) -> Option<String> {
        let draft = self.model.as_ref()?.draft(depot, kind)?;
        let far = self.switch_yardr().is_none();
        let mut says: Vec<String> = Vec::new();
        for (stage, works) in draft.works() {
            says.push(match (works.group.is_empty(), works.options.is_some()) {
                (true, _) => format!("Nobody works {stage} until a role or a group takes it."),
                (false, true) => format!("A new group, {}, works {stage}.", works.group),
                (false, false) => format!("{} works {stage}.", works.group),
            });
        }
        if far
            && draft
                .works()
                .iter()
                .any(|(_, works)| !works.group.is_empty())
        {
            says.push(
                "The yard is on another machine, so its yardmaster is asked for that: the words are put in your line to send."
                    .to_string(),
            );
        }
        (!says.is_empty()).then(|| says.join(" "))
    }

    /// Whether the depot is a plain folder, with no repository to commit to.
    pub(super) fn folder_depot(&self, depot: &str) -> bool {
        (self.model.as_ref())
            .and_then(|model| model.line_read_for(depot))
            .is_some_and(|line| line.kind == "dir")
    }
}

/// One text of a sheet: what it is with its change counted, over its lines.
fn change_part(part: &Part, n: usize, mono: Option<SharedString>, palette: Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .debug_selector({
                    let at = format!("build change {}", part.title);
                    move || at.clone()
                })
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_x_2()
                .child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(part.title.clone()),
                )
                .child(
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(part.words.clone()),
                ),
        )
        .child(crate::window::stagefile::change_box(
            &part.rows,
            &format!("build change {n}"),
            mono,
            palette,
        ))
}

/// How a stage that is put in stands on the line until the yard says so
/// itself: worked by the group chosen, as the yard has it, or by the one the
/// save makes, of which the runner is known alone.
pub(super) fn drafted_route(model: &Model, group: &str, runner: &str) -> LineRoute {
    let there = (model.groups().unwrap_or_default().iter()).find(|g| g.name == group);
    let chain = match (group.is_empty(), there) {
        (true, _) => Vec::new(),
        (false, Some(g)) => vec![LineGroup {
            name: g.name.clone(),
            runner: g.runner.clone(),
            kind: g.config.kind.clone(),
            model: g.config.model.clone(),
            members: g.members.clone(),
            ..LineGroup::default()
        }],
        (false, None) => vec![LineGroup {
            name: group.to_string(),
            runner: runner.to_string(),
            ..LineGroup::default()
        }],
    };
    LineRoute {
        chain,
        ..LineRoute::default()
    }
}
