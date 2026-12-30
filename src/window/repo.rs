//! What Build says of a flow the yard holds where the depot's repository has
//! another, or none: one quiet line in the flow's head (`repo_gap_line`, over
//! `model::repo_gap`), and the sheet each of its two buttons opens
//! (`RepoSheet`). Apply lists the files that differ, read with `DepotFile` as
//! the sheet opens and again after each save, and opens each in the editor of
//! `stagefile.rs` over the file as it stands then, with the yard's text
//! proposed: one save is one commit, and the yard's flow goes on governing.
//! The flow's own file is first, since the yard refuses a text of a stage that
//! no flow file has. What a `.flow` file cannot say, and any change to a
//! `line.yaml`, is a bead for a builder instead. Take and Follow go back
//! (`PutDepotFlow` with neither a flow nor a text): their sheet says what
//! changes before the press, which passes the gate a save does.

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, InteractiveElement as _, Window, div, prelude::*,
    px, rems,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState},
};

use super::Footplate;
use super::RADIUS_CARD;
use super::build::{LayerHigh, build_low, review_part, sheet_head};
use super::providers::waiting;
use super::stagefile::{EditAt, RepoFile, SaveFrom, StageAt, StageSaved};
use super::ui::set_input_value;
use crate::api::{Client, Error, Line, LineFlow};
use crate::model::{self, GoBack, RepoFileGap, RepoGap, RepoPlace, ReviewPart, Selected};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META};
use crate::unlock;

const BEAD_MAYBE_FILED: &str = "The yard did not answer; the bead may have been filed. Read the bead list before trying again.";

/// What a button of the head's line opens its sheet for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RepoAct {
    Apply,
    Back(GoBack),
}

impl RepoAct {
    /// The key that opens its sheet, and in the sheet presses its button.
    fn key(self) -> &'static str {
        match self {
            RepoAct::Apply => "Alt+A",
            RepoAct::Back(GoBack::Take) => "Alt+T",
            RepoAct::Back(GoBack::Follow) => "Alt+F",
        }
    }
}

/// What the sheet shows once it is read.
enum RepoView {
    /// The files that differ, the flow's own first.
    Files(Vec<RepoFileGap>),
    /// The title and body of the bead that stands in the editor's place.
    Bead(String, String),
    /// What going back changes.
    Changes(Vec<ReviewPart>),
}

/// The sheet of one of the two buttons, while it stands over Build's pane.
pub(crate) struct RepoSheet {
    /// The flow it was opened on, with no stage.
    pub(crate) at: StageAt,
    pub(crate) act: RepoAct,
    /// The flow's name typed back, where no unlock is offered.
    pub(crate) typeback: Entity<InputState>,
    view: Option<RepoView>,
    /// How many reads were asked for: an answer to an older one is dropped.
    asked: usize,
    reading: bool,
    pub(crate) sending: bool,
    /// A FileBead call got no answer, so this sheet must not send it again.
    filed_maybe: bool,
    /// Going back got no answer: the line read next says whether it went.
    lost: bool,
    /// Why a file was not read, or the last press did not go.
    pub(crate) said: Option<String>,
    low: bool,
}

#[cfg(test)]
impl RepoSheet {
    /// What the sheet lists, a line each, once it is read.
    pub(crate) fn listed(&self) -> Option<Vec<String>> {
        Some(match self.view.as_ref().filter(|_| !self.reading)? {
            RepoView::Files(files) => (files.iter())
                .map(|file| format!("{}: {}", file.path, file.words))
                .collect(),
            RepoView::Bead(title, _) => vec![title.clone()],
            RepoView::Changes(parts) => (parts.iter())
                .map(|part| format!("{}: {}", part.title, part.words))
                .collect(),
        })
    }
}

/// The files of the repository that read other than the yard's `flow`, or the
/// bead in their place where a `.flow` file cannot hold it.
fn read_apply(client: &Client, line: &Line, flow: &LineFlow) -> Result<RepoView, Error> {
    let depot = &line.depot;
    let place = RepoPlace::of(flow);
    let has_line = place.file == model::REPO_LINE_FILE
        || client.depot_file(depot, model::REPO_LINE_FILE)?.found;
    if has_line || model::says_who_works(flow) {
        let (title, body) = model::repo_line_bead(depot, flow, has_line);
        return Ok(RepoView::Bead(title, body));
    }
    let mut files = Vec::new();
    let own = client.depot_file(depot, &place.file)?;
    if !own.found || !model::flow_file_reads_as(&own.text, &flow.stages) {
        let proposed = model::flow_file_over(&own.text, &flow.stages);
        let over = own.found.then_some(own.text.as_str());
        files.extend(RepoFileGap::of(&place.file, "", over, &proposed));
    }
    for stage in &flow.stages {
        let text = (stage.stage_file.as_ref()).map_or("", |file| file.text.as_str());
        // A flow that stands in front of a file says which texts differ. One
        // that only the yard has is compared here.
        if flow.shadows.is_some() && !stage.differs_from_repo || text.is_empty() && !own.found {
            continue;
        }
        let path = place.text_file(&stage.stage);
        let read = client.depot_file(depot, &path)?;
        let over = read.found.then_some(read.text.as_str());
        files.extend(RepoFileGap::of(&path, &stage.stage, over, text));
    }
    Ok(RepoView::Files(files))
}

/// What the depot's flows read as once they follow their files again, against
/// what they read as in the yard. A plain folder's files are not read, and
/// the stages of a `line.yaml` are not taken apart here: both are named.
fn read_take(client: &Client, line: &Line) -> Result<RepoView, Error> {
    let mut parts = Vec::new();
    let depot = &line.depot;
    let flows = line.flows.iter().filter(|flow| flow.differs_from_repo);
    for flow in flows.filter(|flow| flow.shadows.is_some() && model::held_by_yard(flow)) {
        let place = RepoPlace::of(flow);
        let folder = line.kind == "dir";
        let mut to = match folder || place.file == model::REPO_LINE_FILE {
            true => None,
            false => {
                let own = client.depot_file(depot, &place.file)?;
                model::flow_file_stages(&own.text)
            }
        };
        if to.is_none() {
            parts.push(ReviewPart {
                title: format!("Stages of {}", model::place_words(depot, &flow.flow_type)),
                words: format!("as {} has them", place.file),
                rows: Vec::new(),
            });
        }
        if folder {
            continue;
        }
        let stages = to.get_or_insert_with(|| flow.stages.clone());
        for stage in stages {
            let now = flow.stages.iter().find(|now| now.stage == stage.stage);
            stage.stage_file = now.and_then(|now| now.stage_file.clone());
            if now.is_none_or(|now| now.differs_from_repo) {
                let read = client.depot_file(depot, &place.text_file(&stage.stage))?;
                stage.stage_file.get_or_insert_default().text = read.text;
            }
        }
        parts.extend(model::go_back_parts(depot, flow, &to.unwrap_or_default()));
    }
    Ok(RepoView::Changes(parts))
}

impl Footplate {
    /// How the flow at `at` stands to its depot's repository, as the line
    /// reads now.
    fn repo_gap_at(&self, at: &StageAt) -> Option<RepoGap> {
        let line = self.model.as_ref()?.line_read_for(&at.depot)?;
        model::repo_gap(line, &*self.stage_flow_read(at)?)
    }

    fn offers(gap: RepoGap, act: RepoAct) -> bool {
        match act {
            RepoAct::Apply => !gap.folder,
            RepoAct::Back(back) => gap.back == Some(back),
        }
    }

    /// The key of `act`: it opens its sheet, and in that sheet presses its
    /// button, the first file's where it lists files.
    pub(super) fn repo_key(&mut self, act: RepoAct, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = &self.repo_sheet else {
            return self.open_repo_sheet(act, window, cx);
        };
        if sheet.act != act {
            return;
        }
        match &sheet.view {
            Some(RepoView::Files(files)) => {
                if let Some(file) = files.first().cloned() {
                    self.edit_repo_file(file, window, cx);
                }
            }
            Some(RepoView::Bead(..)) => self.file_repo_line(cx),
            Some(RepoView::Changes(_)) => self.go_back(cx),
            None => {}
        }
    }

    /// Opens the sheet of `act` over the flow Build stands on, where its line
    /// offers it, and reads what it shows.
    pub(super) fn open_repo_sheet(
        &mut self,
        act: RepoAct,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.building_flow() else {
            return;
        };
        if !(self.repo_gap_at(&at)).is_some_and(|gap| Self::offers(gap, act)) {
            return;
        }
        let typeback = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&typeback, window, |this, _, event: &InputEvent, _, cx| {
            if let InputEvent::PressEnter {
                secondary: false,
                shift: false,
            } = event
            {
                this.go_back(cx);
            }
        })
        .detach();
        window.focus(&self.focus.clone(), cx);
        self.source_details = None;
        self.build_kind = None;
        self.repo_sheet = Some(RepoSheet {
            at,
            act,
            typeback,
            view: None,
            asked: 0,
            reading: false,
            sending: false,
            filed_maybe: false,
            lost: false,
            said: None,
            low: build_low(window),
        });
        self.read_repo_sheet(cx);
    }

    /// Reads what the open sheet shows, over the line as it stands. What it
    /// showed before stays until the answer is back.
    fn read_repo_sheet(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = &self.repo_sheet else {
            return;
        };
        let (at, act) = (sheet.at.clone(), sheet.act);
        let line = (self.model.as_ref()).and_then(|m| m.line_read_for(&at.depot));
        let (Some(line), Some(flow)) = (line.cloned(), self.stage_flow_read(&at)) else {
            return;
        };
        let flow = flow.into_owned();
        let Some(sheet) = self.repo_sheet.as_mut() else {
            return;
        };
        cx.notify();
        if act == RepoAct::Back(GoBack::Follow) {
            // Both flows are the line's.
            let own = line.flows.iter().find(|flow| flow.flow_type.is_empty());
            let to = own.map_or(&[][..], |own| &own.stages);
            let parts = model::go_back_parts(&at.depot, &flow, to);
            sheet.view = Some(RepoView::Changes(parts));
            return;
        }
        sheet.asked += 1;
        sheet.reading = true;
        let (asked, id, session) = (sheet.asked, sheet.typeback.entity_id(), self.session);
        self.ask_in(
            session,
            cx,
            move |client, _| match act {
                RepoAct::Apply => read_apply(client, &line, &flow),
                RepoAct::Back(_) => read_take(client, &line),
            },
            move |this, read, cx| {
                let sheet = this.repo_sheet.as_mut();
                let Some(sheet) =
                    sheet.filter(|s| s.typeback.entity_id() == id && s.asked == asked)
                else {
                    return;
                };
                sheet.reading = false;
                match read {
                    Ok(view) => {
                        // With nothing read before, what it says is of the
                        // read that failed.
                        if sheet.view.is_none() {
                            sheet.said = None;
                        }
                        sheet.view = Some(view);
                    }
                    Err(err) if model::line_too_old(&err) => {
                        sheet.said = Some(model::DEPOT_FILE_TOO_OLD.to_string())
                    }
                    Err(err) => sheet.said = Some(format!("Not read: {err}")),
                }
                cx.notify();
            },
        );
    }

    /// The line of `depot` was read while a sheet stood: it shuts where the
    /// flow stands to its repository no more as its button said, says what
    /// became of a press with no answer, and is read again otherwise.
    pub(super) fn repo_sheet_read(&mut self, depot: &str, cx: &mut Context<Self>) {
        let Some(sheet) = (self.repo_sheet.as_mut()).filter(|s| s.at.depot == depot && !s.sending)
        else {
            return;
        };
        let (at, act) = (sheet.at.clone(), sheet.act);
        let lost = std::mem::take(&mut sheet.lost);
        if let RepoAct::Back(back) = act
            && lost
        {
            let line = self.model.as_ref().and_then(|m| m.line_read_for(depot));
            if line.is_some_and(|line| back.went(line, &at.flow_type)) {
                return self.gone_back(back, cx);
            }
            if let Some(sheet) = self.repo_sheet.as_mut() {
                sheet.said = Some(model::GO_BACK_NOT_LANDED.to_string());
            }
        }
        match self.repo_gap_at(&at) {
            Some(gap) if Self::offers(gap, act) => self.read_repo_sheet(cx),
            _ => self.shut_repo_sheet(cx),
        }
    }

    /// Shuts the sheet; held while its call is on its way, whose answer it
    /// says.
    pub(super) fn shut_repo_sheet(&mut self, cx: &mut Context<Self>) {
        if self.repo_sheet.as_ref().is_some_and(|sheet| sheet.sending) {
            return;
        }
        self.repo_sheet = None;
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
        cx.notify();
    }

    /// Whether the sheet's buttons take a press: nothing is on its way, and
    /// the line it was read over still stands.
    fn repo_sheet_ready(&self) -> bool {
        !self.editor_open()
            && !self.reconnecting()
            && self.model.as_ref().is_some_and(|m| !m.line_rereading())
            && (self.repo_sheet.as_ref())
                .is_some_and(|sheet| !sheet.reading && !sheet.sending && !sheet.filed_maybe)
    }

    /// Opens `file` in the editor, on the review of the change: the file as
    /// the repository has it now, with the yard's text over it; or the draft
    /// of it, where one is kept.
    pub(super) fn edit_repo_file(
        &mut self,
        file: RepoFileGap,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.repo_sheet_ready() {
            return;
        }
        let Some(at) = self.repo_sheet.as_ref().map(|sheet| sheet.at.clone()) else {
            return;
        };
        if self.repo_draft(&at.depot, &file.path).is_some() {
            return self.open_draft(window, cx);
        }
        let Some(flow) = self.stage_flow_read(&at).map(|flow| flow.into_owned()) else {
            return;
        };
        let Some(sheet) = self.repo_sheet.as_mut() else {
            return;
        };
        sheet.asked += 1;
        sheet.reading = true;
        sheet.said = None;
        let (asked, id) = (sheet.asked, sheet.typeback.entity_id());
        cx.notify();
        let (session, handle) = (self.session, self.handle);
        let (depot, path) = (at.depot.clone(), file.path.clone());
        self.ask_in(
            session,
            cx,
            move |client, _| client.depot_file(&depot, &path),
            move |this, read, cx| {
                let sheet = this.repo_sheet.as_mut();
                let Some(sheet) =
                    sheet.filter(|s| s.typeback.entity_id() == id && s.asked == asked)
                else {
                    return;
                };
                sheet.reading = false;
                cx.notify();
                let read = match read {
                    Ok(read) => read,
                    Err(err) => {
                        sheet.said = Some(format!("Not opened: {err}"));
                        return;
                    }
                };
                let text = |stage: &str| {
                    let stage = flow.stages.iter().find(|of| of.stage == stage)?;
                    Some(stage.stage_file.as_ref()?.text.clone())
                };
                let seed = match file.stage.is_empty() {
                    true => model::flow_file_over(&read.text, &flow.stages),
                    false => text(&file.stage).unwrap_or_default(),
                };
                let over = read.found.then_some(read.text.as_str());
                if RepoFileGap::of(&file.path, &file.stage, over, &seed).is_none() {
                    // Another put it there meanwhile.
                    return this.read_repo_sheet(cx);
                }
                let at = match file.stage.is_empty() {
                    true => EditAt::FlowFile {
                        at,
                        path: file.path,
                    },
                    false => EditAt::StageFile(StageAt {
                        stage: file.stage,
                        ..at
                    }),
                };
                let text = read.text.clone();
                let repo = RepoFile::read(read, model::repo_source(&flow));
                let view = cx.entity();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        view.update(cx, |this, cx| {
                            // Only over the sheet it was pressed in: the
                            // person may be elsewhere by now.
                            let building =
                                (this.model.as_ref()).is_some_and(model::Model::building);
                            if this.session == session
                                && this.repo_sheet.is_some()
                                && building
                                && !this.sheet_open()
                                && !this.home_open
                            {
                                let digest = String::new();
                                this.open_editor(
                                    at,
                                    digest,
                                    text,
                                    seed,
                                    true,
                                    Some(repo),
                                    window,
                                    cx,
                                );
                            }
                        })
                    });
                });
            },
        );
    }

    /// File a bead, in the editor's place: a builder writes the flow into the
    /// repository's `line.yaml`. Nothing changes until its commit has passed
    /// review, so it passes no gate.
    fn file_repo_line(&mut self, cx: &mut Context<Self>) {
        if !self.repo_sheet_ready() {
            return;
        }
        let Some(sheet) = self.repo_sheet.as_mut() else {
            return;
        };
        let Some(RepoView::Bead(title, body)) = &sheet.view else {
            return;
        };
        let (title, body, at) = (title.clone(), body.clone(), sheet.at.clone());
        sheet.sending = true;
        sheet.said = None;
        cx.notify();
        let (session, project) = (self.session, at.depot.clone());
        self.ask_in(
            session,
            cx,
            move |client, me| client.file_bead(&title, &body, &project, me),
            move |this, filed, cx| {
                if this.session != session {
                    return;
                }
                if let Some(sheet) = this.repo_sheet.as_mut() {
                    sheet.sending = false;
                }
                match filed {
                    Ok(bead) => {
                        this.stage_saved = Some(StageSaved::filed(EditAt::StageFile(at), bead.id));
                        this.shut_repo_sheet(cx);
                    }
                    Err(err) => {
                        let maybe_filed = model::answer_lost(&err);
                        if let Some(sheet) = this.repo_sheet.as_mut() {
                            sheet.filed_maybe = maybe_filed;
                            sheet.said = Some(match maybe_filed {
                                true => BEAD_MAYBE_FILED.to_string(),
                                false => format!("Not filed: {err}"),
                            });
                        }
                        if maybe_filed {
                            this.stage_saved = Some(StageSaved {
                                at: EditAt::StageFile(at),
                                digest: String::new(),
                                words: BEAD_MAYBE_FILED.to_string(),
                                warning: "the filing got no answer".into(),
                                bead: None,
                            });
                            if let Some(sheet) = this.repo_sheet.as_mut() {
                                sheet.said = None;
                            }
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    /// Goes back as the open sheet says, through the gate of a save: the
    /// system's unlock, or the flow's name typed back.
    fn go_back(&mut self, cx: &mut Context<Self>) {
        if !self.repo_sheet_ready() {
            return;
        }
        let Some((back, at, typeback)) =
            self.repo_sheet
                .as_ref()
                .and_then(|sheet| match (sheet.act, &sheet.view) {
                    (RepoAct::Back(back), Some(_)) => {
                        Some((back, sheet.at.clone(), sheet.typeback.clone()))
                    }
                    _ => None,
                })
        else {
            return;
        };
        let line = (self.model.as_ref()).and_then(|m| m.line_read_for(&at.depot));
        let Some(save) = line.map(|line| back.save(line, &at.flow_type)) else {
            return;
        };
        let typed_back = !self.unlock_available();
        let named = typeback.read(cx).value().trim() == at.flow;
        let Some(sheet) = self.repo_sheet.as_mut() else {
            return;
        };
        if typed_back && !named {
            sheet.said = Some(format!("Not done: type {} to confirm it.", at.flow));
            return cx.notify();
        }
        sheet.sending = true;
        sheet.said = None;
        cx.notify();
        let place = model::place_words(&at.depot, &save.bead_type);
        let reason = unlock::line_reason(&place, &self.yard);
        let go = move |this: &mut Self, session: u64, cx: &mut Context<Self>| {
            this.put_line_in(session, save, at.flow, SaveFrom::Back(back), cx)
        };
        let session = self.session;
        if typed_back {
            set_input_value(self.handle, &typeback, String::new(), cx);
            return go(self, session, cx);
        }
        self.unlock_then(session, reason, cx, go, move |this, session, cx| {
            if session == this.session
                && let Some(sheet) = this.repo_sheet.as_mut()
            {
                sheet.sending = false;
            }
            cx.notify();
        });
    }

    /// The yard went back: the sheet shuts, the flow says so, and where a
    /// type's flow was given up Build shows the depot's own, which its beads
    /// follow now.
    pub(super) fn gone_back(&mut self, back: GoBack, cx: &mut Context<Self>) {
        let Some(sheet) = self.repo_sheet.as_mut() else {
            return;
        };
        sheet.sending = false;
        let at = sheet.at.clone();
        let line = (self.model.as_ref()).and_then(|m| m.line_read_for(&at.depot));
        let folder = line.is_some_and(|line| line.kind == "dir");
        let own = line.and_then(|line| line.flows.iter().find(|flow| flow.flow_type.is_empty()));
        let words = back.done(&at.depot, &at.flow_type, folder);
        let to = match (back, own) {
            (GoBack::Follow, Some(own)) => StageAt::of(&at.depot, own, ""),
            _ => at.clone(),
        };
        self.shut_repo_sheet(cx);
        self.stage_saved = Some(StageSaved::said(EditAt::StageFile(to.clone()), words));
        let there = self.model.as_ref().and_then(model::Model::build_place);
        let stands = there == Some((at.depot.as_str(), at.flow.as_str(), at.flow_type.as_str()));
        if to != at && stands {
            let (view, handle) = (cx.entity(), self.handle);
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    let row = Selected::Flow(to.depot, to.flow, String::new());
                    view.update(cx, |this, cx| this.select(row, window, cx))
                });
            });
        }
        cx.notify();
    }

    /// Going back did not go, or got no answer.
    pub(super) fn not_gone_back(&mut self, err: &Error) {
        if let Some(sheet) = self.repo_sheet.as_mut() {
            sheet.sending = false;
            sheet.lost = model::answer_lost(err);
            sheet.said = Some(model::go_back_failed_words(err));
        }
    }

    /// The quiet line of a flow's head: how it stands to the repository, and
    /// its buttons. None where the flow follows its file or reads as it does.
    pub(super) fn repo_gap_line(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let line = self.model.as_ref()?.line_read_for(depot)?;
        let gap = model::repo_gap(line, flow)?;
        let held = self.editor_open() || self.build_cards.is_some() || self.repo_sheet.is_some();
        let apply = (!gap.folder).then(|| {
            (
                "build gap apply",
                "Apply mine to the repository".to_string(),
                RepoAct::Apply,
            )
        });
        let back = (gap.back).map(|back| {
            (
                "build gap back",
                back.label(depot, gap.folder),
                RepoAct::Back(back),
            )
        });
        let mut row = div()
            .debug_selector(|| "build gap".into())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(Self::stage_words(
                gap.words(),
                "build gap words".into(),
                palette.faint,
            ));
        for (id, label, act) in [apply, back].into_iter().flatten() {
            row = row.child(
                Self::stage_control(
                    id.into(),
                    &label,
                    palette,
                    cx.listener(move |this, _, window, cx| this.open_repo_sheet(act, window, cx)),
                )
                .small()
                .tooltip(act.key())
                .disabled(held),
            );
        }
        Some(row)
    }

    /// The open sheet over `flow`, in the place of Build's review.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn repo_sheet_view(
        &self,
        sheet: &RepoSheet,
        flow: &LineFlow,
        line: &Line,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mono = select::mono(cx);
        let depot = &line.depot;
        let folder = line.kind == "dir";
        let ready = self.repo_sheet_ready();
        let words = |at: &str, words: String, color: gpui::Rgba| {
            Self::stage_words(words, at.to_string(), color)
                .flex_none()
                .into_any_element()
        };
        let title = match sheet.act {
            RepoAct::Apply => "Apply mine to the repository".to_string(),
            RepoAct::Back(back) => back.label(depot, folder),
        };
        let head = sheet_head(
            "flow",
            &title,
            model::line_flow_heading(flow),
            mono.clone(),
            palette,
        );
        let mut parts = vec![head.into_any_element()];
        let says = match (&sheet.act, &sheet.view) {
            (RepoAct::Back(back), _) => back.says(line, &flow.flow_type),
            (RepoAct::Apply, Some(RepoView::Files(files))) if !files.is_empty() => {
                vec!["Each file is one commit. The yard's flow goes on governing.".to_string()]
            }
            (RepoAct::Apply, Some(RepoView::Files(_))) => {
                vec![model::no_file_differs(flow).to_string()]
            }
            (RepoAct::Apply, Some(RepoView::Bead(title, _))) => vec![
                format!(
                    "This goes into {}, which a builder writes.",
                    model::REPO_LINE_FILE
                ),
                format!("The bead: {title}"),
            ],
            (RepoAct::Apply, _) => Vec::new(),
        };
        if !says.is_empty() {
            let says = says.into_iter().enumerate();
            let says =
                says.map(|(n, line)| words(&format!("build repo says {n}"), line, palette.text));
            let says = div().flex_none().flex().flex_col().gap_1().children(says);
            parts.push(says.into_any_element());
        }
        let mut list = div()
            .id("build repo list")
            .debug_selector(|| "build repo list".into())
            .map(|el| match sheet.low {
                false => el.flex_auto().min_h_0().overflow_y_scroll(),
                true => el.flex_none(),
            })
            .flex()
            .flex_col()
            .gap(px(6.));
        match &sheet.view {
            None if sheet.reading => {
                let reading = waiting("build repo reading", "Reading the repository…", palette);
                parts.push(reading.flex_none().into_any_element());
            }
            Some(RepoView::Files(files)) if !files.is_empty() => {
                let first = files[0].stage.is_empty();
                for (n, file) in files.iter().enumerate() {
                    let waits = n > 0 && first;
                    list = list.child(self.repo_file_row(file, waits, ready, palette, cx));
                    if let Some(draft) = self.repo_draft(depot, &file.path) {
                        list = list.child(self.draft_card(draft, palette, cx).flex_none());
                    }
                }
                parts.push(list.into_any_element());
            }
            Some(RepoView::Changes(changes)) if !changes.is_empty() => {
                for (n, part) in changes.iter().enumerate() {
                    let at = format!("build repo change {n}");
                    list = list.child(review_part(part, &at, mono.clone(), palette));
                }
                parts.push(list.gap_3().into_any_element());
            }
            _ => {}
        }
        let backs = matches!(sheet.act, RepoAct::Back(_));
        if backs && !self.unlock_available() {
            parts.push(
                Self::stage_typeback(
                    &sheet.typeback,
                    format!("Type {} to confirm it.", sheet.at.flow),
                    "build repo",
                    palette,
                )
                .flex_none()
                .into_any_element(),
            );
        }
        // What the last file's save left, which the next is pressed under.
        let at = StageAt::of(depot, flow, "");
        if let Some(saved) = self.saved_at(&at) {
            parts.push(
                Self::saved_line(saved, "build repo saved".into(), palette)
                    .flex_none()
                    .into_any_element(),
            );
        }
        if let Some(said) = &sheet.said {
            parts.push(words("build repo said", said.clone(), palette.warn));
        }
        let act = match (&sheet.act, &sheet.view) {
            (RepoAct::Back(back), view) => Some((
                "build repo confirm",
                match sheet.sending {
                    true => "Going back…".to_string(),
                    false => back.label(depot, folder),
                },
                view.is_some(),
            )),
            (RepoAct::Apply, Some(RepoView::Bead(..))) => Some((
                "build repo bead",
                match sheet.sending {
                    true => "Filing…".to_string(),
                    false => "File a bead".to_string(),
                },
                true,
            )),
            (RepoAct::Apply, _) => None,
        };
        let foot = div()
            .flex_none()
            .flex()
            .flex_row()
            .justify_end()
            .gap_2()
            .child(
                Self::stage_control(
                    "build repo close".into(),
                    "Close",
                    palette,
                    cx.listener(|this, _, _, cx| this.shut_repo_sheet(cx)),
                )
                .tooltip("Esc")
                .disabled(sheet.sending),
            )
            .children(act.map(|(id, label, read)| {
                Button::new(id)
                    .primary()
                    .label(label)
                    .debug_selector(move || id.into())
                    .tooltip(sheet.act.key())
                    .disabled(!ready || !read)
                    .on_click(cx.listener(move |this, _, _, cx| match backs {
                        true => this.go_back(cx),
                        false => this.file_repo_line(cx),
                    }))
            }));
        parts.push(foot.into_any_element());
        let high = match sheet.low {
            true => LayerHigh::Content,
            false => LayerHigh::Pane,
        };
        self.build_layer("build repo", parts, high, floor, pane, palette)
    }

    /// One file of the list: what it is, its path, the change counted, and
    /// the button that opens it; held where the flow's own file goes first.
    fn repo_file_row(
        &self,
        file: &RepoFileGap,
        waits: bool,
        ready: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = match file.stage.is_empty() {
            true => "flow file".to_string(),
            false => file.stage.clone(),
        };
        let words = match waits {
            true => format!("{} · after the flow file", file.words),
            false => file.words.clone(),
        };
        let row = format!("build repo file {name}");
        let opens = file.clone();
        div()
            .debug_selector(move || row.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .px_3()
            .py(px(6.))
            .min_h(px(48.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(rems(TYPE_LABEL))
                            .font_weight(FontWeight::MEDIUM)
                            .child(file.title()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x_2()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(Self::code_chip(
                                file.path.clone(),
                                format!("build repo path {name}"),
                                palette,
                                cx,
                            ))
                            .child(words),
                    ),
            )
            .child(
                Self::stage_control(
                    format!("build repo open {name}"),
                    "Review change",
                    palette,
                    cx.listener(move |this, _, window, cx| {
                        this.edit_repo_file(opens.clone(), window, cx)
                    }),
                )
                .small()
                .when(!waits, |el| el.tooltip("Alt+A opens the first"))
                .text_size(rems(TYPE_BODY))
                .disabled(waits || !ready),
            )
    }
}
