//! What Build says of a flow the yard keeps where the depot's repository has
//! another, or none, on a yard that saves a line whole: one quiet row under
//! the flow's source (`repo_gap_line`, over `line_repo::repo_gap`), with a
//! button for each way between the two. Apply lists the files that differ,
//! read with `DepotFile`, and opens each in the editor of `stagefile.rs` over
//! the file as it stands, with the yard's text proposed: one save is one
//! commit, and the yard's flow goes on governing. What a `.flow` file has no
//! words for is a bead for a builder instead. Taking the repository's, or
//! following the depot's own flow, goes back (`PutDepotFlow` with neither a
//! flow nor a text). All stand in the sheet of `draft.rs`, and none of them
//! asks for a command in a terminal.
use super::draft::{LINE_CHANGED, LineSheet, SheetFor, save_failed_words};
use super::*;
use crate::api::{Client, Error, Line};
use crate::line_draft::{self, Part};
use crate::line_repo::{self, GoBack, RepoFileGap, RepoGap, RepoPlace};
use crate::window::stagefile::RepoFile;

/// What the sheet has of the repository, as far as it is read.
#[derive(Default)]
pub(crate) struct RepoList {
    view: Option<RepoView>,
    /// How many reads were asked for: an answer to an older one is dropped.
    asked: usize,
    reading: bool,
    /// The bead is being filed, or may have been: it is not filed twice.
    filing: bool,
}

/// What was read for the sheet.
enum RepoView {
    /// The files that differ, the flow's own first.
    Files(Vec<RepoFileGap>),
    /// The title and body of the bead that stands in the files' place.
    Bead(String, String),
    /// What going back changes.
    Changes(Vec<Part>),
}

/// The files of the repository that read otherwise than the yard's `flow`, or
/// the bead in their place where a `.flow` file cannot hold it.
fn read_apply(client: &Client, line: &Line, flow: &LineFlow) -> Result<RepoView, Error> {
    let depot = &line.depot;
    let place = RepoPlace::of(flow);
    let has_line = place.file == line_repo::REPO_LINE_FILE
        || client.depot_file(depot, line_repo::REPO_LINE_FILE)?.found;
    if has_line || line_repo::says_who_works(flow) {
        let (title, body) = line_repo::repo_line_bead(depot, flow, has_line);
        return Ok(RepoView::Bead(title, body));
    }
    let mut files = Vec::new();
    let own = client.depot_file(depot, &place.file)?;
    if !own.found || !line_repo::flow_file_reads_as(&own.text, &flow.stages) {
        let proposed = line_repo::flow_file_over(&own.text, &flow.stages);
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
    let folder = line.kind == "dir";
    let flows = line.flows.iter().filter(|flow| flow.differs_from_repo);
    for flow in flows.filter(|flow| flow.shadows.is_some() && line_repo::held_by_yard(flow)) {
        let place = RepoPlace::of(flow);
        let mut to = match folder || place.file == line_repo::REPO_LINE_FILE {
            true => None,
            false => {
                let own = client.depot_file(depot, &place.file)?;
                line_repo::flow_file_stages(&own.text)
            }
        };
        if to.is_none() {
            parts.push(Part {
                title: format!(
                    "Stages of {}",
                    line_draft::place_words(depot, &flow.flow_type)
                ),
                words: format!("As {} has them", place.file),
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
        parts.extend(line_repo::go_back_parts(
            depot,
            flow,
            &to.unwrap_or_default(),
        ));
    }
    Ok(RepoView::Changes(parts))
}

const BEAD_MAYBE_FILED: &str = "The yard did not answer, and the bead may have been filed. Look for it in Lines before filing it again.";

impl Footplate {
    /// How `flow`, as the yard has it, stands to its depot's repository, where
    /// this window can bring the two together.
    fn repo_gap_of(&self, depot: &str, kind: &str) -> Option<(RepoGap, &LineFlow)> {
        let model = self.model.as_ref()?;
        let flow = model.flow_as_read(depot, kind)?;
        if !line_draft::saves_whole(flow) || !model.is_operator() {
            return None;
        }
        Some((line_repo::repo_gap(model.line_as_read(depot)?, flow)?, flow))
    }

    /// The quiet row under a flow's source: how it stands to the repository,
    /// and the ways between the two. None where it follows its file, or reads
    /// as that does. Its buttons wait while changes of the line do, since what
    /// they write is the line the yard has.
    pub(super) fn repo_gap_line(
        &self,
        depot: &str,
        flow: &LineFlow,
        covered: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (gap, _) = self.repo_gap_of(depot, &flow.flow_type)?;
        let waits = self.text_waits(depot, &flow.flow_type);
        let held = covered || waits || self.line_held() || self.reconnecting();
        let apply = (!gap.folder).then(|| {
            (
                "build gap apply",
                "Apply to the Repository…".to_string(),
                SheetFor::Apply,
            )
        });
        let back = (gap.back).map(|back| {
            (
                "build gap back",
                format!("{}…", back.label(depot, gap.folder)),
                SheetFor::Back(back),
            )
        });
        let mut row = div()
            .debug_selector(|| "build gap".into())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(
                div()
                    .debug_selector(|| "build gap words".into())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(gap.words()),
            );
        for (id, label, of) in [apply, back].into_iter().flatten() {
            let button = ui::in_row(ui::button_plain(id, label))
                .disabled(held)
                .on_click(
                    cx.listener(move |this, _, window, cx| this.open_line_sheet(of, window, cx)),
                );
            let button = match waits {
                true => ui::tipped(
                    button,
                    id,
                    ui::tip_words("Save or discard the changes first."),
                ),
                false => button,
            };
            row = row.child(button);
        }
        Some(row)
    }

    /// Reads what the open sheet says of the repository, over the line as the
    /// yard has it. What it said before stays until the answer is back.
    pub(super) fn read_repo_list(&mut self, cx: &mut Context<Self>) {
        let Some((of, depot, kind)) =
            (self.line_sheet.as_ref()).map(|s| (s.of, s.depot.clone(), s.kind.clone()))
        else {
            return;
        };
        // Both flows of a Follow are in the line.
        if !matches!(of, SheetFor::Apply | SheetFor::Back(GoBack::Take)) {
            return;
        }
        let model = self.model.as_ref();
        let (Some(line), Some(flow)) = (
            model.and_then(|m| m.line_as_read(&depot)).cloned(),
            model.and_then(|m| m.flow_as_read(&depot, &kind)).cloned(),
        ) else {
            return;
        };
        let Some(sheet) = self.line_sheet.as_mut() else {
            return;
        };
        let list = sheet.list.get_or_insert_default();
        list.asked += 1;
        list.reading = true;
        let (asked, id, session) = (list.asked, sheet.typeback.entity_id(), self.session);
        cx.notify();
        self.ask_in(
            session,
            cx,
            move |client, _| match of {
                SheetFor::Apply => read_apply(client, &line, &flow),
                _ => read_take(client, &line),
            },
            move |this, read, cx| {
                let sheet = (this.line_sheet.as_mut()).filter(|s| s.typeback.entity_id() == id);
                let Some(sheet) = sheet else { return };
                let Some(list) = (sheet.list.as_mut()).filter(|list| list.asked == asked) else {
                    return;
                };
                list.reading = false;
                match read {
                    Ok(view) => {
                        list.view = Some(view);
                        // That the line changed holds of what stands now.
                        sheet.said.take_if(|said| said != LINE_CHANGED);
                    }
                    Err(err) => {
                        // A previous preview cannot authorize Take after a failed refresh.
                        list.view = None;
                        sheet.said = Some(format!("Not read: {err}"));
                    }
                }
                cx.notify();
            },
        );
    }

    /// The line of `depot` was read while a sheet stood over it: the sheet
    /// shuts where the line has no more of what it was opened for, and is read
    /// again otherwise.
    pub(crate) fn line_sheet_read(&mut self, depot: &str, cx: &mut Context<Self>) {
        let Some(sheet) = (self.line_sheet.as_ref()).filter(|s| s.depot == depot && !s.sending)
        else {
            return;
        };
        let (kind, of) = (sheet.kind.clone(), sheet.of);
        let gap = self.repo_gap_of(depot, &kind).map(|(gap, _)| gap);
        let stands = match of {
            SheetFor::Save => self.text_waits(depot, &kind),
            SheetFor::Apply => gap.is_some_and(|gap| !gap.folder),
            SheetFor::Back(back) => gap.is_some_and(|gap| gap.back == Some(back)),
        };
        match stands {
            true => self.read_repo_list(cx),
            false => {
                // A way back that got no answer, and is seen to have gone.
                let done = match of {
                    SheetFor::Back(back) if sheet.said.is_some() => (self.model.as_ref())
                        .and_then(|m| m.line_as_read(depot))
                        .filter(|line| back.went(line, &kind))
                        .map(|line| back.done(depot, &kind, line.kind == "dir")),
                    _ => None,
                };
                self.line_sheet = None;
                if let Some(words) = done {
                    self.say_in(self.session, model::Notice::done(words), cx);
                }
                cx.notify();
            }
        }
    }

    /// What going back changes of `flow`, as far as it is known here.
    pub(super) fn go_back_changes(&self, line: &Line, flow: &LineFlow, back: GoBack) -> Vec<Part> {
        match back {
            GoBack::Follow => {
                let own = line.flows.iter().find(|flow| flow.flow_type.is_empty());
                let to = own.map_or(&[][..], |own| &own.stages);
                line_repo::go_back_parts(&line.depot, flow, to)
            }
            GoBack::Take => {
                let list = self.line_sheet.as_ref().and_then(|s| s.list.as_ref());
                match list.and_then(|list| list.view.as_ref()) {
                    Some(RepoView::Changes(parts)) => parts.clone(),
                    _ => Vec::new(),
                }
            }
        }
    }

    /// Whether what going back changes is still being read, or was not read:
    /// it is seen before it is pressed.
    pub(super) fn repo_reads(&self) -> bool {
        (self.line_sheet.as_ref()).is_some_and(|sheet| {
            matches!(sheet.of, SheetFor::Back(GoBack::Take))
                && (sheet.list.as_ref()).is_none_or(|list| list.reading || list.view.is_none())
        })
    }

    /// Goes back, after the gate: the call says no flow and no text.
    pub(super) fn go_back_in(
        &mut self,
        session: u64,
        depot: String,
        kind: String,
        back: GoBack,
        cx: &mut Context<Self>,
    ) {
        let line = self.model_in(session).and_then(|m| m.line_as_read(&depot));
        let Some((save, folder)) = line.map(|line| (back.save(line, &kind), line.kind == "dir"))
        else {
            self.line_filed(session, None, cx);
            return;
        };
        self.ask_in(
            session,
            cx,
            move |client, me| client.put_depot_flow(&save, me, true),
            move |this, answer, cx| {
                let said = match &answer {
                    Ok(_) => Ok(()),
                    Err(err) => Err(save_failed_words(err)),
                };
                let told = this.line_filed(session, Some(said.clone()), cx);
                // The depot's own flow is what the type's beads follow now.
                let own = (this.model_in(session))
                    .filter(|_| said.is_ok() && back == GoBack::Follow)
                    .and_then(|m| m.flow_as_read(&depot, ""))
                    .map(|own| Selected::Flow(depot.clone(), own.name.clone(), String::new()));
                this.change_in(session, cx, |m| {
                    match said {
                        Ok(()) => {
                            m.notice = model::Notice::done(back.done(&depot, &kind, folder));
                        }
                        Err(why) if !told => m.notice = model::Notice::fault(why),
                        Err(_) => {}
                    }
                    m.reread_line(&depot)
                });
                if let Some(own) = own.filter(|_| this.session == session && told) {
                    let (view, handle) = (cx.entity(), this.handle);
                    cx.defer(move |cx| {
                        let _ = handle.update(cx, |_, window, cx| {
                            view.update(cx, |this, cx| this.select(own, window, cx))
                        });
                    });
                }
            },
        );
    }

    /// What the sheet of Apply holds: the files that differ, each with the way
    /// into its review, or the bead a builder is asked with.
    pub(super) fn repo_list(
        &self,
        sheet: &LineSheet,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let says = |at: &'static str, words: String| {
            div()
                .debug_selector(move || at.to_string())
                .text_size(rems(TYPE_BODY))
                .child(words)
        };
        let column = div().flex().flex_col().gap_2();
        let Some(list) = &sheet.list else {
            return column;
        };
        match &list.view {
            None if list.reading => {
                column.child(says("build repo reading", "Reading the repository…".into()))
            }
            None => column,
            Some(RepoView::Changes(_)) => column,
            Some(RepoView::Files(files)) if files.is_empty() => column.child(says(
                "build repo same",
                line_repo::no_file_differs(flow).to_string(),
            )),
            Some(RepoView::Files(files)) => {
                // The yard refuses a text of a stage no flow file has.
                let first = files[0].stage.is_empty();
                column
                    .child(says(
                        "build repo says",
                        "Each file is one commit. The yard’s flow stays in force.".into(),
                    ))
                    .children(files.iter().enumerate().map(|(n, file)| {
                        self.repo_file_row(file, n > 0 && first, list.reading, palette, cx)
                    }))
            }
            Some(RepoView::Bead(title, _)) => column
                .child(says(
                    "build repo says",
                    format!(
                        "This goes into {}, which a builder writes and a review checks. The yard’s flow stays in force.",
                        line_repo::REPO_LINE_FILE
                    ),
                ))
                .child(says("build repo bead title", format!("The bead: {title}")))
                .child(
                    div().flex().child(
                        ui::button_bezel(
                            "build repo bead",
                            match list.filing {
                                true => "Filing…",
                                false => "File Bead",
                            },
                        )
                        .disabled(list.filing || list.reading || self.reconnecting())
                        .on_click(cx.listener(|this, _, _, cx| this.file_repo_line(cx))),
                    ),
                ),
        }
    }

    /// One file that differs: what it is, its path, the change counted, and
    /// the button that opens it, held where the flow's own file goes first.
    fn repo_file_row(
        &self,
        file: &RepoFileGap,
        waits: bool,
        reading: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = match file.stage.is_empty() {
            true => "flow file".to_string(),
            false => file.stage.clone(),
        };
        let words = match waits {
            true => format!("{} · After the flow file", file.words),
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
            .py_2()
            .border_t_1()
            .border_color(palette.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(file.title()),
                    )
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(format!("{} · {words}", file.path)),
                    ),
            )
            .child(
                ui::in_row(ui::button_bezel(
                    format!("build repo open {name}"),
                    "Review…",
                ))
                .flex_none()
                .disabled(waits || reading || self.line_held() || self.reconnecting())
                .on_click(cx.listener(move |this, _, _, cx| this.open_repo_gap(&opens, cx))),
            )
    }

    /// Opens `file` in the editor, at the review of the change: the file as
    /// the repository has it now, with the yard's text over it.
    fn open_repo_gap(&mut self, file: &RepoFileGap, cx: &mut Context<Self>) {
        let Some(sheet) = self.line_sheet.as_mut() else {
            return;
        };
        let (depot, kind, id) = (
            sheet.depot.clone(),
            sheet.kind.clone(),
            sheet.typeback.entity_id(),
        );
        let list = sheet.list.get_or_insert_default();
        list.asked += 1;
        list.reading = true;
        let asked = list.asked;
        sheet.said = None;
        let Some(flow) = (self.model.as_ref())
            .and_then(|m| m.flow_as_read(&depot, &kind))
            .cloned()
        else {
            return;
        };
        cx.notify();
        let (session, handle, file) = (self.session, self.handle, file.clone());
        let (of, path) = (depot.clone(), file.path.clone());
        self.ask_in(
            session,
            cx,
            move |client, _| client.depot_file(&of, &path),
            move |this, read, cx| {
                let sheet = (this.line_sheet.as_mut()).filter(|s| s.typeback.entity_id() == id);
                let Some(sheet) = sheet else { return };
                let Some(list) = (sheet.list.as_mut()).filter(|list| list.asked == asked) else {
                    return;
                };
                list.reading = false;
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
                    true => line_repo::flow_file_over(&read.text, &flow.stages),
                    false => text(&file.stage).unwrap_or_default(),
                };
                let over = read.found.then_some(read.text.as_str());
                if RepoFileGap::of(&file.path, &file.stage, over, &seed).is_none() {
                    // Another put it there meanwhile.
                    return this.read_repo_list(cx);
                }
                let at = StageAt::of(&depot, &flow, &file.stage);
                let at = match file.stage.is_empty() {
                    true => EditAt::FlowFile {
                        at,
                        path: file.path,
                    },
                    false => EditAt::StageFile(at),
                };
                let text = read.text.clone();
                let repo = RepoFile::applied(read, flow.source.clone());
                let view = cx.entity();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        view.update(cx, |this, cx| {
                            if this.session == session && this.line_sheet_stands() {
                                this.open_repo_review(at, text, seed, repo, window, cx);
                            }
                        })
                    });
                });
            },
        );
    }

    /// File Bead: a builder writes the flow into the repository's `line.yaml`.
    /// Nothing changes until its commit has passed review, so it passes no
    /// gate.
    fn file_repo_line(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.line_sheet.as_mut() else {
            return;
        };
        let Some(list) = sheet.list.as_mut().filter(|list| !list.filing) else {
            return;
        };
        let Some(RepoView::Bead(title, body)) = &list.view else {
            return;
        };
        let (title, body, project) = (title.clone(), body.clone(), sheet.depot.clone());
        let id = sheet.typeback.entity_id();
        list.filing = true;
        sheet.said = None;
        cx.notify();
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, me| client.file_bead(&title, &body, &project, me),
            move |this, filed, cx| {
                let lost = filed.as_ref().is_err_and(model::answer_lost);
                let said = match filed {
                    Ok(bead) => Ok(format!("{} filed. A builder takes it from there.", bead.id)),
                    Err(_) if lost => Err(BEAD_MAYBE_FILED.to_string()),
                    Err(err) => Err(format!("Not filed: {err}")),
                };
                let open = (this.session == session)
                    .then_some(this.line_sheet.as_mut())
                    .flatten()
                    .filter(|sheet| sheet.typeback.entity_id() == id);
                let notice = match (said, open) {
                    (Ok(words), open) => {
                        if open.is_some() {
                            this.line_sheet = None;
                        }
                        model::Notice::done(words)
                    }
                    (Err(why), Some(sheet)) => {
                        sheet.said = Some(why);
                        if let Some(list) = sheet.list.as_mut() {
                            list.filing = lost;
                        }
                        return cx.notify();
                    }
                    (Err(why), None) => model::Notice::fault(why),
                };
                this.say_in(session, notice, cx);
                cx.notify();
            },
        );
    }
}

#[cfg(test)]
impl LineSheet {
    /// Why the sheet's button did nothing, as the sheet says it.
    pub(crate) fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }

    /// The files the sheet lists, once they are read.
    pub(crate) fn listed(&self) -> Option<Vec<String>> {
        let list = self.list.as_ref().filter(|list| !list.reading)?;
        match list.view.as_ref()? {
            RepoView::Files(files) => Some(files.iter().map(|file| file.path.clone()).collect()),
            _ => None,
        }
    }
}
