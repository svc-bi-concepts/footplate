//! The changes of a line that wait for one save, on a yard that takes a flow
//! whole (`PutDepotFlow`): a stage put in, taken out or renamed, its text, and
//! who works it by role, how many at once and at what pace. Each is a [`Step`]
//! made over the flow as the yard has it, and laid over it again at every read
//! (`lay`), so that what the window shows is always the yard's line of now
//! with these changes on it, and a change that no longer fits goes and is
//! said. Plain functions over the yard's reads: nothing here calls or draws.

use std::collections::BTreeMap;

use crate::api::{FlowSave, FlowText, LineFlow, LineRoute, LineStage, LineStageFile, StageRole};
use crate::model::{self, DiffRow, LineDiff, STAGE_FILE_NONE};

/// One field of a stage's record, as it is set in its panel.
#[derive(Clone, Debug, PartialEq)]
pub enum RoleSet {
    /// The role that works the stage; empty for none.
    Role(String),
    /// How many of its beads run at once; none for no number of its own.
    Max(Option<u64>),
    /// Whether the stage waives its seats' conditions.
    PaceOff(bool),
}

/// Who works a stage that is put in: what is written of it beside the flow.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Works {
    pub group: String,
    /// `group add`'s flags where the group is made with the save.
    pub options: Option<Vec<String>>,
    /// The depots that have no route to it for the stage yet.
    pub depots: Vec<String>,
    /// How it stands on the line until the yard says so itself.
    pub route: LineRoute,
    /// What the yardmaster of a yard at an address is asked for, since such a
    /// yard takes neither from another machine.
    pub asked: String,
}

/// One change of a line, in the order it was made.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Added {
        stage: String,
        after: String,
        before: String,
        works: Box<Works>,
    },
    Removed {
        stage: String,
    },
    Renamed {
        from: String,
        to: String,
    },
    Set {
        stage: String,
        set: RoleSet,
    },
    Text {
        stage: String,
        text: String,
    },
}

impl Step {
    /// What it does, in a few words: what stands beside its Undo.
    pub fn words(&self) -> String {
        match self {
            Step::Added { stage, .. } => format!("{stage} added"),
            Step::Removed { stage } => format!("{stage} deleted"),
            Step::Renamed { from, to } => format!("{from} renamed to {to}"),
            Step::Set { stage, set } => match set {
                RoleSet::Role(role) if role.is_empty() => format!("Role of {stage} cleared"),
                RoleSet::Role(role) => format!("Role of {stage} set to {role}"),
                RoleSet::Max(None) => format!("{stage} has no number at once"),
                RoleSet::Max(Some(max)) => format!("{stage} set to {max} at once"),
                RoleSet::PaceOff(true) => format!("Pace of {stage} turned off"),
                RoleSet::PaceOff(false) => format!("{stage} held to pace"),
            },
            Step::Text { stage, .. } => format!("Instructions of {stage} changed"),
        }
    }

    /// Lays the change over `flow`, or says why it does not fit.
    fn over(&self, flow: &mut LineFlow) -> Result<(), String> {
        let gone = |stage: &str| format!("the line has no stage {stage} now");
        match self {
            Step::Added {
                stage,
                after,
                before,
                works,
            } => {
                if flow.stages.iter().any(|at| at.stage == *stage) {
                    return Err(format!("the line has a stage {stage} now"));
                }
                flow.stages = model::insert_stage(&flow.stages, after, stage, before)
                    .ok_or_else(|| format!("{after} doesn’t lead to {before} now"))?;
                if let Some(at) = stage_mut(flow, stage) {
                    at.route = Some(works.route.clone());
                }
            }
            Step::Removed { stage } => {
                flow.stages = model::without_stage(flow, stage).ok_or_else(|| gone(stage))?;
            }
            Step::Renamed { from, to } => {
                if !flow.stages.iter().any(|at| at.stage == *from) {
                    return Err(gone(from));
                }
                if flow.stages.iter().any(|at| at.stage == *to) {
                    return Err(format!("the line has a stage {to} now"));
                }
                flow.stages = model::renamed_stage(&flow.stages, from, to);
                if let Some(at) = stage_mut(flow, to) {
                    // The depot's own numbers are kept under the old name, so
                    // what is in force goes into the flow with the new one.
                    let (max, off) = (stage_max(at), stage_pace_off(at));
                    if at.depot_max.take().is_some() {
                        at.role.get_or_insert_default().max = max;
                    }
                    if !std::mem::take(&mut at.depot_pace).is_empty() {
                        at.role.get_or_insert_default().pace = pace_word(off);
                    }
                    if let Some(file) = &mut at.stage_file {
                        *file = drafted_file(None, &file.text);
                    }
                }
            }
            Step::Set { stage, set } => {
                let at = stage_mut(flow, stage).ok_or_else(|| gone(stage))?;
                let mut record = at.role.clone().unwrap_or_default();
                match set {
                    RoleSet::Role(role) => record.role = role.clone(),
                    RoleSet::Max(max) => {
                        record.max = *max;
                        at.depot_max = None;
                    }
                    RoleSet::PaceOff(off) => {
                        record.pace = pace_word(*off);
                        at.depot_pace.clear();
                    }
                }
                at.role = (record != StageRole::default()).then_some(record);
            }
            Step::Text { stage, text } => {
                let at = stage_mut(flow, stage).ok_or_else(|| gone(stage))?;
                at.stage_file = Some(drafted_file(at.stage_file.as_ref(), text));
            }
        }
        Ok(())
    }
}

fn stage_mut<'a>(flow: &'a mut LineFlow, stage: &str) -> Option<&'a mut LineStage> {
    flow.stages.iter_mut().find(|at| at.stage == stage)
}

/// A text that waits for the save, in the place of the file `over`: its digest
/// stays the one the yard has.
fn drafted_file(over: Option<&LineStageFile>, text: &str) -> LineStageFile {
    LineStageFile {
        path: over.map_or(String::new(), |file| file.path.clone()),
        digest: over.map_or(STAGE_FILE_NONE.to_string(), |file| file.digest.clone()),
        text: text.to_string(),
        ..LineStageFile::default()
    }
}

/// How many of a stage's beads run at once, as it is in force: the depot's own
/// number before the flow's.
pub fn stage_max(stage: &LineStage) -> Option<u64> {
    let flow = || stage.role.as_ref().and_then(|record| record.max);
    stage.depot_max.or_else(flow)
}

/// Whether a stage waives its seats' conditions, as it is in force.
pub fn stage_pace_off(stage: &LineStage) -> bool {
    match stage.depot_pace.as_str() {
        "" => stage.role.as_ref().is_some_and(|role| role.pace == "off"),
        own => own == "off",
    }
}

fn pace_word(off: bool) -> String {
    if off { "off" } else { "" }.to_string()
}

/// Why a field of `stage` cannot be set so, or none where it can: the flow
/// says it already, and the depot's own number stands in front of it, which
/// the yard takes away only with a save that changes the flow's.
pub fn set_held(stage: &LineStage, set: &RoleSet) -> Option<String> {
    let record = stage.role.clone().unwrap_or_default();
    let stands = match set {
        RoleSet::Role(_) => false,
        RoleSet::Max(max) => *max == record.max && *max != stage_max(stage),
        RoleSet::PaceOff(off) => pace_word(*off) == record.pace && *off != stage_pace_off(stage),
    };
    stands.then(|| {
        "The flow says this already, and the depot’s own setting stands in front of it. Pick another value first, save it, and then this one.".to_string()
    })
}

/// The changes of one line that wait: of the flow the beads of `kind` in
/// `depot` follow (the depot's own where it is empty), by the name it has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineDraft {
    pub depot: String,
    pub kind: String,
    pub steps: Vec<Step>,
    /// The changes that went by themselves, since the line changed under
    /// them, and why.
    pub dropped: Vec<String>,
    /// What a Discard let go of, which the next Undo brings back.
    pub discarded: Vec<Step>,
    /// A save that got no answer: the line read next says whether it went.
    pub sent: Option<FlowSave>,
}

impl LineDraft {
    pub fn of(depot: &str, kind: &str) -> Self {
        LineDraft {
            depot: depot.to_string(),
            kind: kind.to_string(),
            ..LineDraft::default()
        }
    }

    pub fn is_of(&self, depot: &str, kind: &str) -> bool {
        self.depot == depot && self.kind == kind
    }

    /// Takes one more change. Letters typed one after the other in one field
    /// are one change, and so is a text that is written again.
    pub fn take(&mut self, step: Step) {
        let field = |set: &RoleSet| std::mem::discriminant(set);
        let same = match (self.steps.last(), &step) {
            (Some(Step::Set { stage: a, set: was }), Step::Set { stage: b, set }) => {
                a == b && field(was) == field(set)
            }
            (Some(Step::Text { stage: a, .. }), Step::Text { stage: b, .. }) => a == b,
            _ => false,
        };
        if same {
            self.steps.pop();
        }
        self.discarded.clear();
        self.steps.push(step);
    }

    /// Takes the newest change back, or a Discard whole; answers the change.
    pub fn undo(&mut self) -> Option<Step> {
        self.dropped.clear();
        if self.steps.is_empty() {
            self.steps = std::mem::take(&mut self.discarded);
            return None;
        }
        self.steps.pop()
    }

    /// Lets go of every change, until an Undo brings them back.
    pub fn discard(&mut self) {
        self.dropped.clear();
        self.discarded = std::mem::take(&mut self.steps);
    }

    /// The group `name` stands by now, made by a save the yard then refused:
    /// the next save makes it no more.
    pub fn made(&mut self, name: &str) {
        for step in &mut self.steps {
            if let Step::Added { works, .. } = step
                && works.group == name
            {
                works.options = None;
            }
        }
    }

    /// Whether `read` has all that the save with no answer sent.
    fn went(&self, read: &LineFlow) -> bool {
        let Some(sent) = &self.sent else {
            return false;
        };
        let stages = serde_json::from_str(&model::line_flow_json(&read.stages)).ok();
        let text = |stage: &str| {
            let at = read.stages.iter().find(|at| at.stage == stage)?;
            Some(at.stage_file.as_ref()?.text.as_str())
        };
        (sent.flow.is_none() || sent.flow == stages)
            && (sent.files.iter()).all(|file| text(&file.stage) == Some(&file.text))
    }

    /// `read` with the changes on it, as the window shows it. A change that no
    /// longer fits goes, with why (`dropped`), and so do all of them once they
    /// leave the line as the yard has it.
    pub fn lay(&mut self, read: &LineFlow) -> LineFlow {
        if self.went(read) {
            // What is written around a save did not follow this one.
            let mut names: Vec<String> = (self.works().into_iter())
                .filter(|(_, works)| !works.group.is_empty())
                .map(|(stage, _)| stage)
                .collect();
            names.extend(self.renames(read).into_iter().map(|(_, to)| to));
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut said = "The save that got no answer went.".to_string();
            if !names.is_empty() {
                let names = model::build_names(&names);
                said.push_str(&format!(" Check in the panel who works {names}."));
            }
            self.sent = None;
            self.steps.clear();
            self.dropped = vec![said];
            return read.clone();
        }
        let mut shown = read.clone();
        let mut dropped = Vec::new();
        self.steps.retain(|step| match step.over(&mut shown) {
            Ok(()) => true,
            Err(why) => {
                dropped.push(format!("{} was let go: {why}.", step.words()));
                false
            }
        });
        self.dropped.extend(dropped);
        let texts = |flow: &LineFlow| -> Vec<Option<String>> {
            let text = |at: &LineStage| Some(at.stage_file.as_ref()?.text.clone());
            flow.stages.iter().map(text).collect()
        };
        // A number of the depot's own that gives way is a change, whatever
        // the flow says after it.
        let numbers = |flow: &LineFlow| -> Vec<(Option<u64>, bool)> {
            let number = |at: &LineStage| (stage_max(at), stage_pace_off(at));
            flow.stages.iter().map(number).collect()
        };
        if model::line_flow_json(&shown.stages) == model::line_flow_json(&read.stages)
            && texts(&shown) == texts(read)
            && numbers(&shown) == numbers(read)
        {
            self.steps.clear();
            return read.clone();
        }
        shown
    }

    /// What the yard has a stage of the shown line under: its own name before
    /// the renames; none for one that is put in here.
    pub fn read_as(&self, stage: &str) -> Option<String> {
        let mut name = stage.to_string();
        for step in self.steps.iter().rev() {
            match step {
                Step::Renamed { from, to } if *to == name => name = from.clone(),
                Step::Added { stage, .. } if *stage == name => return None,
                _ => {}
            }
        }
        Some(name)
    }

    /// How the line marks each stage it changes: `New`, `Renamed` or
    /// `Changed`, by the name it is shown under.
    pub fn marks(&self) -> BTreeMap<String, &'static str> {
        let mut marks: BTreeMap<String, &'static str> = BTreeMap::new();
        for step in &self.steps {
            match step {
                Step::Added { stage, .. } => {
                    marks.insert(stage.clone(), "New");
                }
                Step::Removed { stage } => {
                    marks.remove(stage);
                }
                Step::Renamed { from, to } => {
                    let new = marks.remove(from) == Some("New");
                    marks.insert(to.clone(), if new { "New" } else { "Renamed" });
                }
                Step::Set { stage, .. } | Step::Text { stage, .. } => {
                    marks.entry(stage.clone()).or_insert("Changed");
                }
            }
        }
        marks
    }

    /// Who works each stage put in here, by the name it is saved under.
    pub fn works(&self) -> Vec<(String, Works)> {
        let mut all: Vec<(String, Works)> = Vec::new();
        for step in &self.steps {
            match step {
                Step::Added { stage, works, .. } => all.push((stage.clone(), (**works).clone())),
                Step::Removed { stage } => all.retain(|(name, _)| name != stage),
                Step::Renamed { from, to } => {
                    for (name, _) in all.iter_mut().filter(|(name, _)| name == from) {
                        *name = to.clone();
                    }
                }
                _ => {}
            }
        }
        all
    }

    /// The stages of the yard's own that have another name here, each as it was
    /// and as it is, whose routes go with them. One whose new name is the old
    /// one of another comes after that, so that the name is free by then.
    pub fn renames(&self, shown: &LineFlow) -> Vec<(String, String)> {
        let mut left: Vec<(String, String)> = (shown.stages.iter())
            .filter_map(|at| Some((self.read_as(&at.stage)?, at.stage.clone())))
            .filter(|(was, is)| was != is)
            .collect();
        let mut renames = Vec::new();
        while !left.is_empty() {
            let free = |(_, to): &(String, String)| !left.iter().any(|(was, _)| was == to);
            // Two that change names with each other are never free.
            let next = left.iter().position(free).unwrap_or(0);
            renames.push(left.remove(next));
        }
        renames
    }

    /// The one call that saves the changes: the flow whole where its stages,
    /// moves or roles change, and each text that is another than the yard has
    /// under that name, held to what was read.
    pub fn save(&self, read: &LineFlow, shown: &LineFlow) -> FlowSave {
        let (over, now) = (
            model::line_flow_json(&read.stages),
            model::line_flow_json(&shown.stages),
        );
        let files = (shown.stages.iter())
            .filter_map(|at| {
                let text = &at.stage_file.as_ref()?.text;
                let stood = read.stages.iter().find(|of| of.stage == at.stage);
                let file = stood.and_then(|of| of.stage_file.as_ref());
                if text.trim().is_empty() || file.is_some_and(|file| file.text == *text) {
                    return None;
                }
                Some(FlowText {
                    stage: at.stage.clone(),
                    text: text.clone(),
                    // One that a stage of this name left behind is written
                    // over: the line has not told of it.
                    read: match (stood, file) {
                        (None, _) => String::new(),
                        (_, None) => STAGE_FILE_NONE.to_string(),
                        (_, Some(file)) => file.digest.clone(),
                    },
                })
            })
            .collect();
        FlowSave {
            depot: self.depot.clone(),
            bead_type: self.kind.clone(),
            read: read.digest.clone(),
            flow: (over != now)
                .then(|| serde_json::from_str(&now).ok())
                .flatten(),
            files,
        }
    }
}

/// Whether changes of `flow` wait for one save here: the yard told what a save
/// is held to, and this window knows where the flow comes from.
pub fn saves_whole(flow: &LineFlow) -> bool {
    !flow.digest.is_empty() && model::line_stage_source(flow) != model::StageSource::Other
}

/// Whether the text of a stage of `flow` can be changed from this window: in
/// the yard, which takes any flow whole, or where the file is.
pub fn texts_change(flow: &LineFlow) -> bool {
    saves_whole(flow) || model::line_stage_source(flow).editable()
}

/// Whether the stages of `flow` can be changed from Build: at once in the
/// yard's own store, or by a save of the whole.
pub fn stages_change(flow: &LineFlow) -> bool {
    flow.in_store() || saves_whole(flow)
}

/// The save of one stage's text alone, over the file it was read at: no flow
/// goes with it, so its moves and roles are not touched.
pub fn text_save(depot: &str, flow: &LineFlow, stage: &str, text: &str, read: &str) -> FlowSave {
    FlowSave {
        depot: depot.to_string(),
        bead_type: flow.flow_type.clone(),
        read: flow.digest.clone(),
        flow: None,
        files: vec![FlowText {
            stage: stage.to_string(),
            text: text.to_string(),
            read: read.to_string(),
        }],
    }
}

/// One text of a review: what it is, the change counted, and its lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub title: String,
    pub words: String,
    pub rows: Vec<DiffRow>,
}

impl Part {
    pub fn of(title: String, over: &str, now: &str) -> Self {
        let diff = model::line_diff(&model::line_breaks(over), &model::line_breaks(now));
        let count = |keep: fn(&LineDiff) -> bool| diff.iter().filter(|line| keep(line)).count();
        let words = change_words(
            count(|line| matches!(line, LineDiff::Removed(_))),
            count(|line| matches!(line, LineDiff::Added(_))),
        );
        Part {
            title,
            words,
            rows: model::line_diff_rows(&diff, 3),
        }
    }
}

/// A change counted: the lines taken out and put in, each only where there are
/// any.
pub fn change_words(taken: usize, put: usize) -> String {
    let lines = |n: usize| model::count_phrase(n, "line", "lines");
    match (taken, put) {
        (taken, 0) => format!("{} taken out", lines(taken)),
        (0, put) => format!("{} put in", lines(put)),
        (taken, put) => format!("{} taken out, {} put in", lines(taken), lines(put)),
    }
}

/// What the review shows of a line that goes from `read` to `shown`: its
/// stages with their moves and who works them, then each text that changes. A
/// text left behind with its stage is in the stages' own lines.
pub fn parts(read: &LineFlow, shown: &LineFlow) -> Vec<Part> {
    let mut parts = Vec::new();
    let (over, now) = (flow_words(&read.stages), flow_words(&shown.stages));
    if over != now {
        parts.push(Part::of("Stages".into(), &over, &now));
    }
    for at in &shown.stages {
        let text = |flow: &LineFlow| {
            let of = flow.stages.iter().find(|of| of.stage == at.stage)?;
            Some(of.stage_file.as_ref()?.text.clone())
        };
        let (over, now) = (
            text(read).unwrap_or_default(),
            text(shown).unwrap_or_default(),
        );
        if model::line_breaks(&over) != model::line_breaks(&now) {
            parts.push(Part::of(
                format!("Instructions of {}", at.stage),
                &over,
                &now,
            ));
        }
    }
    parts
}

/// What a stage's record says: its role, its number, its pace, then what it
/// says otherwise for some beads. None where it says nothing.
fn role_words(record: &StageRole) -> Option<String> {
    let mut all = Vec::new();
    let mut say = |role: &str, max: Option<u64>, pace: &str, whose: &str| {
        let mut words = Vec::new();
        if !role.is_empty() {
            words.push(format!("role {role}"));
        }
        words.extend(max.map(|max| format!("max {max}")));
        if !pace.is_empty() {
            words.push(format!("pace {pace}"));
        }
        if !words.is_empty() {
            all.push(format!("{whose}{}", words.join(", ")));
        }
    };
    say(&record.role, record.max, &record.pace, "");
    for entry in &record.entries {
        let whose = format!("for {}: ", entry.when);
        say(&entry.role, None, &entry.pace, &whose);
    }
    (!all.is_empty()).then(|| all.join("; "))
}

/// A flow as the review's lines have it: each stage in order with where it
/// leads, and under it what the flow says of who works it.
pub fn flow_words(stages: &[LineStage]) -> String {
    let mut text = String::new();
    for stage in stages {
        let name = &stage.stage;
        text.push_str(&match (stage.terminal, stage.next.is_empty()) {
            (true, _) => format!("{name} terminal\n"),
            (false, true) => format!("{name}, with no move out\n"),
            (false, false) => format!("{name} -> {}\n", model::line_edges(stage).join(" | ")),
        });
        if let Some(words) = stage.role.as_ref().and_then(role_words) {
            text.push_str(&format!("    {words}\n"));
        }
    }
    text
}

/// A place a flow governs, in a sentence: `web`, or `design beads in web`.
pub fn place_words(depot: &str, kind: &str) -> String {
    match kind {
        "" => depot.to_string(),
        kind => format!("{kind} beads in {depot}"),
    }
}

/// Whom a save of `flow` for `depot`'s beads of the type `kind` changes beside
/// them: every other place that follows the flow. None where no other does.
pub fn also_changes(flow: &LineFlow, depot: &str, kind: &str) -> Option<String> {
    let others: Vec<String> = (flow.governs.iter())
        .filter(|place| (place.depot.as_str(), place.bead_type.as_str()) != (depot, kind))
        .map(|place| place_words(&place.depot, &place.bead_type))
        .collect();
    let names: Vec<&str> = others.iter().map(String::as_str).collect();
    (!names.is_empty()).then(|| format!("Also changes {}.", model::build_names(&names)))
}

/// What is said after a save: that it is in force, and for whom, by the flow
/// as the yard answers it, or the place it was of where it answers none.
pub fn saved_words(save: &FlowSave, saved: Option<&LineFlow>) -> String {
    let mut places = vec![place_words(&save.depot, &save.bead_type)];
    for place in saved.iter().flat_map(|flow| &flow.governs) {
        let words = place_words(&place.depot, &place.bead_type);
        if !places.contains(&words) {
            places.push(words);
        }
    }
    let names: Vec<&str> = places.iter().map(String::as_str).collect();
    format!("Saved. In force for {} now.", model::build_names(&names))
}

/// The yard's warnings of the texts `save` wrote, as it found them.
pub fn save_warnings(save: &FlowSave, saved: Option<&LineFlow>) -> Vec<String> {
    let stages = saved.iter().flat_map(|flow| &flow.stages);
    stages
        .filter(|at| save.files.iter().any(|file| file.stage == at.stage))
        .filter_map(|at| at.stage_file.as_ref())
        .filter(|file| !file.warning.is_empty())
        .map(|file| file.warning.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::FlowPlace;

    fn stage(name: &str, next: &[&str], text: &str) -> LineStage {
        LineStage {
            stage: name.into(),
            next: next.iter().map(|to| to.to_string()).collect(),
            terminal: next.is_empty(),
            stage_file: (!text.is_empty()).then(|| LineStageFile {
                path: format!("/y/{name}.md"),
                text: text.into(),
                digest: format!("d-{name}"),
                ..LineStageFile::default()
            }),
            ..LineStage::default()
        }
    }

    fn flow() -> LineFlow {
        LineFlow {
            name: "web.default".into(),
            source: "store".into(),
            digest: "aa".into(),
            governs: vec![
                FlowPlace {
                    depot: "web".into(),
                    bead_type: String::new(),
                },
                FlowPlace {
                    depot: "api".into(),
                    bead_type: "bug".into(),
                },
            ],
            stages: vec![
                stage("backlog", &["new"], ""),
                stage("new", &["review"], "Build it.\n"),
                stage("review", &["merged", "new"], "Read it.\n"),
                stage("merged", &[], ""),
            ],
            ..LineFlow::default()
        }
    }

    fn added(stage: &str, after: &str, before: &str) -> Step {
        Step::Added {
            stage: stage.into(),
            after: after.into(),
            before: before.into(),
            works: Box::new(Works {
                group: "qa".into(),
                ..Works::default()
            }),
        }
    }

    fn names(flow: &LineFlow) -> Vec<&str> {
        flow.stages.iter().map(|at| at.stage.as_str()).collect()
    }

    /// The changes stand on the line in the order they were made, one save has
    /// all of them, and each text of it is held to what was read of it.
    #[test]
    fn every_change_goes_in_one_save_over_what_was_read() {
        let read = flow();
        let mut draft = LineDraft::of("web", "");
        draft.take(added("test", "new", "review"));
        draft.take(Step::Renamed {
            from: "new".into(),
            to: "build".into(),
        });
        draft.take(Step::Text {
            stage: "test".into(),
            text: "Try it.\n".into(),
        });
        draft.take(Step::Text {
            stage: "review".into(),
            text: "Read all of it.\n".into(),
        });
        draft.take(Step::Set {
            stage: "review".into(),
            set: RoleSet::Role("reviewer".into()),
        });
        let shown = draft.lay(&read);
        assert_eq!(
            names(&shown),
            ["backlog", "build", "test", "review", "merged"]
        );
        let save = draft.save(&read, &shown);
        assert_eq!((save.depot.as_str(), save.read.as_str()), ("web", "aa"));
        let sent = save.flow.unwrap();
        assert_eq!(sent["transitions"]["build"], serde_json::json!(["test"]));
        assert_eq!(
            sent["transitions"]["review"],
            serde_json::json!(["merged", "build"])
        );
        assert_eq!(sent["roles"]["review"]["role"], "reviewer");
        let files: Vec<_> = (save.files.iter())
            .map(|file| (file.stage.as_str(), file.text.as_str(), file.read.as_str()))
            .collect();
        // The renamed stage takes its text along.
        assert_eq!(
            files,
            [
                ("build", "Build it.\n", ""),
                ("test", "Try it.\n", ""),
                ("review", "Read all of it.\n", "d-review"),
            ]
        );
        assert_eq!(
            draft.renames(&shown),
            [("new".to_string(), "build".to_string())]
        );
        assert_eq!(draft.works()[0].0, "test");
        let marks = draft.marks();
        assert_eq!(marks["test"], "New");
        assert_eq!(marks["build"], "Renamed");
        assert_eq!(marks["review"], "Changed");
        let titles: Vec<String> = parts(&read, &shown).into_iter().map(|p| p.title).collect();
        assert_eq!(
            titles,
            [
                "Stages",
                "Instructions of build",
                "Instructions of test",
                "Instructions of review"
            ]
        );
        assert_eq!(
            also_changes(&read, "web", "").as_deref(),
            Some("Also changes bug beads in api.")
        );
    }

    /// A name that one stage gives up and another takes is free before it is
    /// taken: the routes of the two are never taken for each other's.
    #[test]
    fn a_name_is_given_up_before_another_stage_takes_it() {
        let named = |from: &str, to: &str| Step::Renamed {
            from: from.into(),
            to: to.into(),
        };
        let pair = |was: &str, is: &str| (was.to_string(), is.to_string());
        let mut draft = LineDraft::of("web", "");
        draft.take(named("review", "check"));
        draft.take(named("new", "review"));
        let shown = draft.lay(&flow());
        assert_eq!(
            draft.renames(&shown),
            [pair("review", "check"), pair("new", "review")]
        );
        let mut swapped = LineDraft::of("web", "");
        swapped.take(named("review", "held"));
        swapped.take(named("new", "review"));
        swapped.take(named("held", "new"));
        let shown = swapped.lay(&flow());
        assert_eq!(swapped.renames(&shown).len(), 2);
    }

    /// Where a save with no answer is seen to have gone, what it did not take
    /// along is named: who works a stage that was renamed or put in.
    #[test]
    fn a_save_seen_to_have_gone_names_whose_workers_to_check() {
        let mut draft = LineDraft::of("web", "");
        draft.take(added("test", "new", "review"));
        draft.take(Step::Renamed {
            from: "new".into(),
            to: "build".into(),
        });
        let shown = draft.lay(&flow());
        draft.sent = Some(draft.save(&flow(), &shown));
        draft.lay(&shown);
        assert!(draft.steps.is_empty());
        assert_eq!(
            draft.dropped,
            ["The save that got no answer went. Check in the panel who works test and build."]
        );
    }

    /// A text alone sends no flow, so no role is written over; changes that
    /// lead back to what stands are none.
    #[test]
    fn a_text_goes_alone_and_what_changes_nothing_goes() {
        let read = flow();
        let mut draft = LineDraft::of("web", "");
        draft.take(Step::Text {
            stage: "new".into(),
            text: "Build.\n".into(),
        });
        draft.take(Step::Text {
            stage: "new".into(),
            text: "Build all.\n".into(),
        });
        assert_eq!(draft.steps.len(), 1, "a text written again is one change");
        let shown = draft.lay(&read);
        let save = draft.save(&read, &shown);
        assert!(save.flow.is_none());
        assert_eq!(save.files[0].read, "d-new");
        draft.steps = vec![
            added("test", "new", "review"),
            Step::Removed {
                stage: "test".into(),
            },
        ];
        assert_eq!(draft.lay(&read), read);
        assert!(draft.steps.is_empty());
    }

    /// The line changed under the changes: what still fits stays over it, and
    /// what does not goes and is said.
    #[test]
    fn a_change_that_no_longer_fits_is_let_go_and_said() {
        let mut draft = LineDraft::of("web", "");
        draft.take(added("test", "new", "review"));
        draft.take(Step::Renamed {
            from: "review".into(),
            to: "check".into(),
        });
        let mut now = flow();
        now.stages.remove(1);
        now.stages[0].next = vec!["review".into()];
        let shown = draft.lay(&now);
        assert_eq!(names(&shown), ["backlog", "check", "merged"]);
        assert_eq!(draft.steps.len(), 1);
        assert_eq!(
            draft.dropped,
            ["test added was let go: new doesn’t lead to review now."]
        );
    }

    /// The depot's own number is the one in force. Setting another gives it
    /// up, the flow's own is held while it stands in front, and a rename takes
    /// it along.
    #[test]
    fn a_number_of_the_depots_own_gives_way_and_goes_along() {
        let mut read = flow();
        read.stages[1].role = Some(StageRole {
            role: "builder".into(),
            max: Some(2),
            ..StageRole::default()
        });
        read.stages[1].depot_max = Some(1);
        assert_eq!(stage_max(&read.stages[1]), Some(1));
        assert!(set_held(&read.stages[1], &RoleSet::Max(Some(2))).is_some());
        assert!(set_held(&read.stages[1], &RoleSet::Max(Some(3))).is_none());
        let mut draft = LineDraft::of("web", "");
        draft.take(Step::Renamed {
            from: "new".into(),
            to: "build".into(),
        });
        let shown = draft.lay(&read);
        assert_eq!(shown.stages[1].role.as_ref().unwrap().max, Some(1));
        assert_eq!(shown.stages[1].depot_max, None);
        assert_eq!(shown.stages[1].role.as_ref().unwrap().role, "builder");
    }

    /// Only a yard that says what a save is held to takes a whole line, and
    /// there a repository's flow is changed too.
    #[test]
    fn a_yard_without_a_digest_keeps_the_write_at_once() {
        let mut flow = flow();
        assert!(saves_whole(&flow) && stages_change(&flow));
        flow.source = "repo@abc".into();
        assert!(stages_change(&flow));
        flow.digest.clear();
        assert!(!saves_whole(&flow) && !stages_change(&flow));
        flow.source = "store".into();
        assert!(!saves_whole(&flow) && stages_change(&flow));
    }

    #[test]
    fn a_discard_comes_back_whole_and_goes_with_the_next_change() {
        let set = |stage: &str| Step::Set {
            stage: stage.into(),
            set: RoleSet::PaceOff(true),
        };
        let mut draft = LineDraft::of("web", "");
        draft.take(set("new"));
        draft.take(set("review"));
        draft.discard();
        assert!(draft.steps.is_empty());
        assert_eq!(draft.undo(), None, "no one change came back");
        assert_eq!(draft.steps.len(), 2);
        draft.discard();
        draft.take(set("new"));
        assert_eq!((draft.steps.len(), draft.discarded.len()), (1, 0));
    }

    #[test]
    fn a_group_that_a_refused_save_made_is_not_made_again() {
        let mut draft = LineDraft::of("web", "");
        draft.take(Step::Added {
            stage: "check".into(),
            after: "new".into(),
            before: "review".into(),
            works: Box::new(Works {
                group: "checkers".into(),
                options: Some(vec!["--runner".into(), "herdr".into()]),
                depots: vec!["web".into()],
                ..Works::default()
            }),
        });
        draft.made("others");
        assert!(draft.works()[0].1.options.is_some());
        draft.made("checkers");
        let works = &draft.works()[0].1;
        assert_eq!((&works.options, works.depots.len()), (&None, 1));
    }
}
