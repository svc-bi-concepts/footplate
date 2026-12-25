//! The window's words for its rows: what heads and counts say stands
//! where, and the colours that say what waits and for whom.

use std::collections::HashSet;

use gpui::{Div, Rgba, prelude::*};

use super::chrome::YARD_LOG;
use super::ui;
use crate::api::{Flow, FlowBead, FlowDepot, FlowStage};
use crate::fetch::Seen;
use crate::model::{
    self, ArrivalDetail, Dot, Mode, Model, Route, Selected, WorkingGroup, WorkingSplit,
    backlog_count, held_by_you, is_held, waits_on_you,
};
use crate::names;
use crate::theme::Palette;
use crate::waits;

/// What a backlog column's head says waits in it: the number with
/// "waiting", or that none does. Decide's heads do not use it. The
/// Decisions head says [`decide_words`] and the fold of the beads parked
/// for the person's move says [`bead_words`], so that one word does not
/// name two things there.
pub(crate) fn waiting_words(waiting: usize) -> String {
    plural(waiting, "none waiting", "waiting", "waiting")
}

/// What the Decisions head says is open: the number with "to decide", or
/// that none is.
pub(crate) fn decide_words(decisions: usize) -> String {
    plural(decisions, "none to decide", "to decide", "to decide")
}

/// What Lines' waiting words say on a yard that serves `Waiting`: the
/// calls in the accent ("N to decide", the Decide badge's own count)
/// with the beads to move after them in quiet words ("N to move"), each
/// where any are. The panel's summary and the board's banner draw the
/// same pair, so the two never disagree; a yard from before the call
/// keeps `waits_head`'s words instead.
pub(crate) fn decide_move_words(
    decisions: usize,
    parked: usize,
) -> (Option<String>, Option<String>) {
    let decide = (decisions > 0).then(|| decide_words(decisions));
    let to_move = count_words(parked, "to move", "to move");
    (decide, to_move)
}

/// What the Overview's "N your turn" says under the pointer: the split
/// `decide_move_words` words, one part where the other is none ("1 to
/// decide, 11 to move", "3 to move"). A yard from before `Waiting` says
/// nothing of the split, so its pill says "waiting on you". None where
/// nothing waits.
pub(crate) fn your_turn_tip(too_old: bool, decide: usize, to_move: usize) -> Option<String> {
    if too_old {
        return Some("waiting on you".to_string());
    }
    let (decide, to_move) = decide_move_words(decide, to_move);
    let parts: Vec<String> = decide.into_iter().chain(to_move).collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// What the Overview's "N moving" says under the pointer: the kinds line
/// `working_words` makes, then each working group with its seats on the
/// lines after it, as `working_tip` lists them. None where nothing moves.
pub(crate) fn moving_tip(moving: usize, split: &WorkingSplit) -> Option<String> {
    if moving == 0 {
        return None;
    }
    let kinds = working_words(moving, &split.kinds);
    Some(match working_tip(&split.groups) {
        Some(groups) => format!("{kinds}\n{groups}"),
        None => kinds,
    })
}

/// What a stage's head says stands on it, and the fold of the beads parked
/// for the person's move says stands in it: the number with "bead".
pub(crate) fn bead_words(beads: usize) -> String {
    plural(beads, "", "bead", "beads")
}

/// How long ago a landing landed, from its waits span: `landed 2h`,
/// `landed now`. Nothing for a time that cannot be read.
pub(crate) fn landed_age(waits: &str) -> String {
    match waits.is_empty() {
        true => String::new(),
        false => format!("landed {waits}"),
    }
}

/// What a stage column's head says under its name: the routed group's
/// name, then what the stage waits for. A siding says this depot's waiting
/// beads against its fold (`1 of 4 to fold`), not that it waits on a
/// person: the yard folds it by itself. Any other manual group says it
/// waits on a person, and no seats: its limit is a ceiling nobody reaches
/// and its `taken` counts the group's beads in every depot, where the
/// count before these words is this depot's. A group the yard serves says
/// its seats. A group with no route says why, as does a paused one, which
/// a siding's fold gives way to: a stage nothing can move through is the
/// one a person most needs named.
pub(crate) fn stage_group_words(stage: &FlowStage) -> String {
    if stage.group.is_empty() {
        return "no route matches".to_string();
    }
    let mut words = stage.group.clone();
    if stage.human && stage.fold.is_none() {
        words.push_str(" · waiting on a person");
    }
    match (stage.limit, stage.taken, stage.fold) {
        (Some(0), _, _) => words.push_str(" · paused"),
        (_, _, Some(fold)) => {
            words.push_str(&format!(" · {} of {fold} to fold", stage.beads.len()));
        }
        (Some(limit), Some(taken), None) if !stage.human => {
            let unit = if limit == 1 { "seat" } else { "seats" };
            words.push_str(&format!(" · {taken} of {limit} {unit}"));
        }
        _ => {}
    }
    words
}

/// Whether the bead waits for a seat at its stage: unclaimed, its
/// remark naming no held, blocked or waiting state, and its group's
/// agents all taken across the yard. Only a routed group with a limit
/// above 0 can be full; a late mark names no state that explains the
/// bead standing still, so it waits for an agent too.
pub(crate) fn waits_for_seat(bead: &FlowBead, stage: &FlowStage) -> bool {
    if bead.working {
        return false;
    }
    if bead.tone == "red"
        || is_held(&bead.remark)
        || bead.remark.starts_with("blocked by ")
        || bead.remark.starts_with("waits for ")
    {
        return false;
    }
    matches!(
        (stage.limit, stage.taken),
        (Some(limit), Some(taken)) if limit > 0 && taken >= limit
    )
}

/// What a bead's row or card says it waits for, where its remark does not:
/// the reader, where its dot is theirs (`you`), and a seat where its
/// stage's are all taken. A question open on a bead holds it at an agents'
/// stage too, and then the reader is the one it waits for. With it whether
/// the words are the reader's, in the accent. None where the remark says it,
/// naming them, and where it waits for neither.
pub(crate) fn bead_waits(
    model: &Model,
    bead: &FlowBead,
    stage: Option<&FlowStage>,
    you: bool,
) -> Option<(String, bool)> {
    if !you {
        return Some((stands_still(model, bead, stage)?.words, false));
    }
    if names_reader(&bead.remark, model.me()) {
        return None;
    }
    let words = match model.asked_beads().contains(bead.bead.as_str()) {
        true => "waits for your answer",
        false => "waits for you",
    };
    Some((words.to_string(), true))
}

/// Why a bead stands still where the yard's remark does not say it, and in
/// the yard's own words what is not met, empty where it sent none.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Still {
    pub words: String,
    pub why: String,
}

/// The reason, where the yard gives one: what its events told of the bead at
/// this stage, else that the stage's group is paused or has no seat free. None
/// of a bead that is worked, that its remark speaks of, that stands in a
/// backlog, at an end or at a person's stage, and none from a yard that tells
/// nothing of it.
pub(crate) fn stands_still(
    model: &Model,
    bead: &FlowBead,
    stage: Option<&FlowStage>,
) -> Option<Still> {
    let stage = stage.filter(|stage| {
        !bead.working && !stage.human && !stage.terminal && stage.stage != "backlog"
    })?;
    if bead.tone == "red" || !(bead.remark.is_empty() || model::is_late(&bead.remark)) {
        return None;
    }
    let paused = stage.limit == Some(0) && !stage.group.is_empty();
    // A pause of the one group it waited for came after the wait was told.
    let told = (model.wait_of(&bead.bead, &stage.stage))
        .filter(|wait| !paused || wait.groups.iter().any(|group| *group != stage.group));
    if let Some(wait) = told {
        let now = chrono::Local::now();
        let ahead = chrono::DateTime::parse_from_rfc3339(&wait.resets_at)
            .is_ok_and(|at| at.with_timezone(&chrono::Local) > now);
        let reset = match ahead {
            true => super::providers::when(&wait.resets_at, &now),
            false => String::new(),
        };
        return Some(Still {
            words: waits::words(wait, |group| model.seats_of(group), &reset),
            why: model::plain(&wait.why),
        });
    }
    let words = match (paused, waits_for_seat(bead, stage)) {
        (true, _) => waits::paused_words(&stage.group),
        (_, true) => waits::seat_words(),
        _ => return None,
    };
    Some(Still {
        words,
        why: String::new(),
    })
}

/// Whether a remark names the reader: `held by you`, `waits for you, ada`.
pub(crate) fn names_reader(remark: &str, me: &str) -> bool {
    model::you_first(remark, me) != remark
}

/// A yard can mark a whole stage as a fault for a hold or a dependency.
/// A stalled bead is red even if another bead on that stage is held.
pub(crate) fn failed(remark: &str, tone: &str) -> bool {
    !is_held(remark)
        && !remark.starts_with("blocked by ")
        && (tone == "red" || remark == "stalled" || remark.starts_with("stalled ·"))
}

pub(crate) fn stage_lamp(
    stage: &FlowStage,
    on_you: &HashSet<&str>,
    me: &str,
    waiting_too_old: bool,
) -> &'static str {
    if stage.beads.is_empty() {
        return "none";
    }
    if stage
        .beads
        .iter()
        .any(|b| !b.working && failed(&b.remark, &b.tone))
    {
        return "fault";
    }
    if stage.beads.iter().any(|bead| {
        on_you.contains(bead.bead.as_str()) || chip_you(bead, me, on_you, waiting_too_old)
    }) {
        return "you";
    }
    // Keep the stage marker for holds and blocks, without signalling failure.
    match stage.lamp.as_str() {
        "fault" => "waiting",
        "turn" => "turn",
        _ => "none",
    }
}

/// A stage's lamp as the panel draws it: [`stage_lamp`]'s fault,
/// reader-side `you` or served `turn`, else `moving` where a bead
/// stands worked, as the phones' strips mark a stage, and nothing
/// where none does. The line view's columns draw [`stage_lamp`] alone.
pub(crate) fn stage_state(
    stage: &FlowStage,
    on_you: &HashSet<&str>,
    me: &str,
    waiting_too_old: bool,
) -> &'static str {
    match stage_lamp(stage, on_you, me, waiting_too_old) {
        "none" | "waiting" if stage.beads.iter().any(|bead| bead.working) => "moving",
        lamp => lamp,
    }
}

/// A stage's beads in the stage drawer: the reader's waits
/// first, then the worked ones, then the remaining waits, each group in
/// the served order. The model keeps the yard's order for other views.
pub(crate) fn panel_beads<'a>(
    beads: &'a [FlowBead],
    on_you: &HashSet<&str>,
    me: &str,
    waiting_too_old: bool,
) -> Vec<&'a FlowBead> {
    let (reader, others): (Vec<_>, Vec<_>) = beads.iter().partition(|bead| {
        on_you.contains(bead.bead.as_str()) || chip_you(bead, me, on_you, waiting_too_old)
    });
    let (worked, waiting): (Vec<_>, Vec<_>) = others.into_iter().partition(|bead| bead.working);
    reader.into_iter().chain(worked).chain(waiting).collect()
}

/// What a track's head says of its line: how many of the beads on its
/// stages but the backlog's a session works and how many none does, the
/// backlog's own count, and the lamp the line burns. Counts are words: the
/// head says the first two where any stand, and the backlog always.
#[derive(Debug, PartialEq)]
pub(crate) struct LineCounts {
    pub(crate) held: usize,
    pub(crate) working: usize,
    pub(crate) waiting: usize,
    pub(crate) backlog: usize,
    pub(crate) lamp: &'static str,
}

/// Another person's turn on one stage or flow should not hide work
/// running on another. A fault or the reader's own turn still comes first.
fn stronger_lamp(a: &'static str, b: &'static str) -> &'static str {
    match (a, b) {
        ("fault", _) | (_, "fault") => "fault",
        ("you", _) | (_, "you") => "you",
        ("moving", _) | (_, "moving") => "moving",
        ("turn", _) | (_, "turn") => "turn",
        ("waiting", _) | (_, "waiting") => "waiting",
        _ => "none",
    }
}

/// A flow's head counts the beads and gives priority to `fault`, then
/// `you`, `moving` and `turn`. Only stages with a panel cell contribute
/// a lamp. The backlog is a count alone.
pub(crate) fn line_counts(
    flow: &Flow,
    on_you: &HashSet<&str>,
    me: &str,
    waiting_too_old: bool,
) -> LineCounts {
    let stages = || flow.stages.iter().filter(|stage| stage.stage != "backlog");
    let working = stages()
        .flat_map(|stage| &stage.beads)
        .filter(|bead| bead.working)
        .count();
    let held = stages()
        .flat_map(|stage| &stage.beads)
        .filter(|bead| !bead.working && is_held(&bead.remark))
        .count();
    let beads: usize = stages().map(|stage| stage.beads.len()).sum();
    let lamp = stages()
        .map(|stage| stage_state(stage, on_you, me, waiting_too_old))
        .fold("none", stronger_lamp);
    LineCounts {
        working,
        held,
        waiting: beads - working - held,
        backlog: backlog_count(flow),
        lamp,
    }
}

/// A depot's tree row gives `fault` priority over `you`, then `moving`
/// and `turn` across its flows, just as a flow does across its stages.
pub(crate) fn depot_lamp(
    depot: &FlowDepot,
    on_you: &HashSet<&str>,
    me: &str,
    waiting_too_old: bool,
) -> &'static str {
    let flows = depot
        .flows
        .iter()
        .map(|flow| line_counts(flow, on_you, me, waiting_too_old).lamp);
    let elsewhere = depot.elsewhere.iter().map(|bead| {
        if !bead.working && failed(&bead.remark, &bead.tone) {
            "fault"
        } else if on_you.contains(bead.bead.as_str()) || chip_you(bead, me, on_you, waiting_too_old)
        {
            "you"
        } else if bead.working {
            "moving"
        } else {
            "none"
        }
    });
    flows.chain(elsewhere).fold("none", stronger_lamp)
}

/// The number of beads that need the reader's attention.
pub(crate) fn on_you_words(on_you: usize) -> String {
    format!("{on_you} waiting on you")
}

/// How many beads stand in a backlog, in words.
pub(crate) fn backlog_words(backlog: usize) -> String {
    format!("{backlog} in backlog")
}

/// What a flow's name says under the pointer after what a flow is: its type
/// and where it comes from, whole.
pub(crate) fn flow_origin_words(flow: &Flow) -> String {
    let mut parts = Vec::new();
    if !flow.flow_type.is_empty() {
        parts.push(format!("type {}", flow.flow_type));
    }
    match flow.source.as_str() {
        "" => {}
        "store" => parts.push("kept in the yard's store".to_string()),
        source => parts.push(format!("from {}", model::source_words(source))),
    }
    parts.join(" \u{b7} ")
}

/// What a stage's mark on a track says under the pointer, by the node
/// [`station_node`] gives it.
pub(crate) fn node_words(node: &str) -> &'static str {
    match node {
        "fault" => "Something is wrong here.",
        "you" => "A bead here waits for you.",
        "work" => "An agent is working here.",
        "people" => "People work this stage.",
        "end" => "The end of the flow.",
        _ => "Agents work this stage.",
    }
}

/// What a track's head says at its right: who the flow waits on, in
/// words with the tone they draw in — waiting on the reader where any
/// of its beads does, working where any is worked, else waiting. The
/// backlog stands after it, counted apart.
pub(crate) fn flow_status(flow: &Flow, on_you: usize) -> (String, &'static str) {
    if on_you > 0 {
        return (on_you_words(on_you), "you");
    }
    let counts = line_counts(flow, &HashSet::new(), "", false);
    if counts.working > 0 {
        return (working_words(counts.working, &[]), "working");
    }
    if counts.held > 0 {
        return (format!("{} held", counts.held), "held");
    }
    (plural(counts.waiting, "", "waiting", "waiting"), "waiting")
}

/// Whether the bead's chip on the track reads waiting on the reader:
/// unworked, and in the model's on-you set. On a yard from before
/// `Waiting`, a wait naming the reader in the remark still fills the
/// chip; on a yard that serves `Waiting`, the on-you set alone decides
/// so a wait for several names draws plain.
pub(crate) fn chip_you(
    bead: &FlowBead,
    me: &str,
    on_you: &HashSet<&str>,
    waiting_too_old: bool,
) -> bool {
    !bead.working
        && (on_you.contains(bead.bead.as_str())
            || (waiting_too_old && waits_on_you(&bead.remark, me)))
}

/// A station's node on the track: the end square where the stage
/// closes the bead, red for failure, rust where a bead waits on the
/// reader, the hollow ring where a stage waits on another person's
/// turn or people handle it, the working ring where a bead is worked,
/// and plain for a crew stage.
pub(crate) fn station_node(
    stage: &FlowStage,
    on_you: &HashSet<&str>,
    me: &str,
    waiting_too_old: bool,
) -> &'static str {
    if stage.terminal {
        return "end";
    }
    match stage_state(stage, on_you, me, waiting_too_old) {
        "fault" => "fault",
        "you" => "you",
        "turn" => "people",
        "moving" => "work",
        _ if stage.human => "people",
        _ => "crew",
    }
}

/// A quiet flow's path in one line: its stages but the backlog's in
/// travel order, the open track first and the ends after it.
pub(crate) fn flow_path(flow: &Flow) -> String {
    let mut tread = Vec::new();
    let mut ends = Vec::new();
    for stage in flow.stages.iter().filter(|stage| stage.stage != "backlog") {
        match stage.terminal {
            true => ends.push(names::stage(&flow.stages, &stage.stage)),
            false => tread.push(names::stage(&flow.stages, &stage.stage)),
        }
    }
    let mut path = tread.join(" › ");
    if !ends.is_empty() {
        if !path.is_empty() {
            path.push_str(" › ");
        }
        path.push_str(&ends.join(" / "));
    }
    path
}

/// The stage a bead leaving the backlog stands at next: the one after
/// the backlog in the served order, else the first past it.
pub(crate) fn next_stage(flow: &Flow) -> Option<&str> {
    let mut after = false;
    for stage in &flow.stages {
        if after && stage.stage != "backlog" {
            return Some(stage.stage.as_str());
        }
        if stage.stage == "backlog" {
            after = true;
        }
    }
    flow.stages
        .iter()
        .find(|stage| stage.stage != "backlog")
        .map(|stage| stage.stage.as_str())
}

/// The list's row of every depot, and what the way back to it says.
pub(crate) const ALL_DEPOTS: &str = "All Depots";

/// The list's row of every yard the window follows, over that of every depot.
pub(crate) const ALL_YARDS: &str = "All Yards";

/// What the way back from a bead's page names: where it was opened from,
/// as the list has it: All Yards, All Depots or Arrivals, the depot, the flow, or No Flow;
/// or the conversation, the yard's notices, or Decide.
pub(crate) fn bead_back_name(back: &Selected, departures: bool) -> String {
    match back {
        Selected::Conversation(name) => name.clone(),
        Selected::Yard => YARD_LOG.to_string(),
        Selected::Decision(_) | Selected::Waiting(_) | Selected::Decided(_, _) => {
            Mode::Decisions.label().to_string()
        }
        Selected::AllYards => ALL_YARDS.to_string(),
        Selected::Arrivals => match departures {
            true => "Arrivals".to_string(),
            false => ALL_DEPOTS.to_string(),
        },
        Selected::Line(line) => line.clone(),
        Selected::Flow(_, name, _) => names::flow(name).to_string(),
        Selected::NoLine => model::NO_FLOW.to_string(),
        _ => model::ARRIVALS.to_string(),
    }
}

/// What a bead's details say under its title: its depot, and the stage too
/// where no route strip under it says where the bead stands. The head over
/// them has the id.
pub(crate) fn bead_sub(detail: &ArrivalDetail, route: Option<&Route>) -> String {
    let mut parts = vec![detail.line.as_str()];
    if route.is_none() {
        parts.push(names::alone(&detail.stage));
    }
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// When a bead is expected, as its details say it: nothing where the yard
/// expects it at no time.
pub(crate) fn arrives(expected: &str) -> Option<String> {
    (!matches!(expected, "" | "\u{2014}")).then(|| format!("arrives {expected}"))
}

/// Who works the bead, for the hover over a worked bead and the
/// one line in its details: the tooltip's words with the details
/// line's. The first line names the session as the yard names it,
/// without its runner word where the runner is herdr, since the
/// second line says the rest; any other worker stays whole. The
/// second line is the group, kind and model, each where served: an
/// exec or peer claim shows its group alone. None where no session
/// works the bead, and the session's name alone where the yard
/// serves none of the three.
pub(crate) fn worker_words(bead: &FlowBead) -> Option<(String, String)> {
    if bead.worker.is_empty() {
        return None;
    }
    let session = model::worker_session(&bead.worker);
    let rest = [bead.group.as_str(), bead.kind.as_str(), bead.model.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if rest.is_empty() {
        return Some((session.to_string(), format!("worked by {session}")));
    }
    Some((
        format!("{session}\n{rest}"),
        format!("worked by {session} · {rest}"),
    ))
}

/// [`worker_words`], or the yard that has the bead where another does: no
/// session works it here.
pub(crate) fn who_words(model: &model::Model, bead: &FlowBead) -> Option<(String, String)> {
    let away = model.away_words(bead).map(|away| (away.clone(), away));
    away.or_else(|| worker_words(bead))
}

/// What the panel's head says is being worked: the number with
/// "working", split by served kind where two or more kinds work, most
/// first. One kind alone drops the split, as nothing is split: "5
/// working: 3 muse, 2 claude", "2 working".
pub(crate) fn working_words(working: usize, kinds: &[(String, usize)]) -> String {
    if kinds.len() < 2 {
        return format!("{working} working");
    }
    let split = kinds
        .iter()
        .map(|(kind, n)| format!("{n} {kind}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{working} working: {split}")
}

/// What the panel's "N working" tooltip says: each working group with
/// its seats, one per line. None where no worked bead names a group,
/// so an old yard shows no tooltip.
pub(crate) fn working_tip(groups: &[WorkingGroup]) -> Option<String> {
    if groups.is_empty() {
        return None;
    }
    Some(
        groups
            .iter()
            .map(working_group_words)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// What the tooltip says for one working group: its name with its
/// seats where a current stage names them, the name alone where none
/// does. Paused reads as paused, as a stage column's head does.
pub(crate) fn working_group_words(group: &WorkingGroup) -> String {
    match (group.limit, group.taken) {
        (Some(0), _) => format!("{} · paused", group.name),
        (Some(limit), Some(taken)) => {
            let seats = match limit {
                1 => "seat",
                _ => "seats",
            };
            format!("{} · {taken} of {limit} {seats}", group.name)
        }
        _ => group.name.clone(),
    }
}

/// What the folded Decided says was dealt with: the number with
/// "decided".
pub(crate) fn decided_words(decided: usize) -> String {
    plural(decided, "", "decided", "decided")
}

/// What the history's more row says is not drawn yet: the number with
/// "left".
pub(crate) fn left_words(left: usize) -> String {
    plural(left, "", "left", "left")
}

/// Holds are informational. Distinguish the reader's own hold with
/// normal text and reserve red for failures.
pub(crate) fn remark_color(
    remark: &str,
    tone: &str,
    held_by: &str,
    me: &str,
    palette: Palette,
) -> Rgba {
    if is_held(remark) {
        if held_by_you(held_by, me) {
            palette.text
        } else {
            palette.faint
        }
    } else if failed(remark, tone) {
        palette.warn
    } else if waits_on_you(remark, me) {
        palette.text_accent
    } else {
        palette.faint
    }
}

/// In priority order, flow and depot dots show red for `fault`, rust for
/// the reader's turn (`you`), green for `moving`, then quiet strong for
/// another person's turn, holds or dependencies. No dot for an empty stage.
pub(crate) fn lamp_color(lamp: &str, palette: Palette) -> Option<Rgba> {
    match lamp {
        "fault" => Some(palette.warn),
        "you" => Some(palette.accent),
        "moving" => Some(palette.ok),
        "turn" | "waiting" => Some(palette.strong),
        _ => None,
    }
}

/// The shape a lamp of [`lamp_color`] is drawn in: what moves or waits on
/// the reader is a dot, what waits on another person, a hold or another bead a ring, a fault a
/// triangle.
pub(crate) fn lamp_shape(lamp: &str) -> ui::MarkShape {
    match lamp {
        "fault" => ui::MarkShape::Triangle,
        "turn" | "waiting" => ui::MarkShape::Ring,
        _ => ui::MarkShape::Dot,
    }
}

/// The shape of a crew member's state, whose colour is `theme::crew_dot`'s:
/// a dot for one at work or waiting on the person, a ring for one that rests
/// or has no session, a triangle for one that failed.
pub(crate) fn crew_shape(dot: Dot) -> ui::MarkShape {
    match dot {
        Dot::Working | Dot::Blocked => ui::MarkShape::Dot,
        Dot::Idle | Dot::Stopped => ui::MarkShape::Ring,
        Dot::Failed => ui::MarkShape::Triangle,
    }
}

/// A lamp as a mark: a red triangle for fault, a rust dot for `you`, a quiet
/// ring for `turn`, a green dot for moving, and none where none burns.
/// A stage's is drawn from [`stage_lamp`] or [`stage_state`], so an
/// empty stage stands unlit; the panel's worked headcode wears the
/// same dot.
pub(crate) fn lamp_dot(lamp: &str, selector: String, palette: Palette) -> Option<Div> {
    let color = lamp_color(lamp, palette)?;
    Some(ui::status_mark(lamp_shape(lamp), color, palette).debug_selector(move || selector.clone()))
}

/// Holds and dependency waits keep the ordinary bead ID colour.
pub(crate) fn headcode_color(working: bool, remark: &str, tone: &str, palette: Palette) -> Rgba {
    if !working && failed(remark, tone) {
        palette.warn
    } else {
        palette.text
    }
}

/// What the Crew head says is unread in it: the number with "unread",
/// or that none is. "Waiting" beside Crew would read as crew that
/// waits, where it is mail that is not read.
pub(crate) fn unread_words(unread: usize) -> String {
    plural(unread, "none unread", "unread", "unread")
}

const ASK_ONE: &str = "open question";
const ASK_MANY: &str = "open questions";

/// What a bead's asks line says: how many questions it has open, where none
/// of them is this person's to answer.
pub(crate) fn ask_words(asks: usize) -> String {
    plural(asks, "", ASK_ONE, ASK_MANY)
}

/// What the About card says of this footplate: its release as the tag
/// names it, as yardr's own `--version` names a release.
pub(crate) fn footplate_words() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

/// What the About card says of the yardr on this machine: its own answer
/// to `--version`, that there is none, or why it would not say. None is
/// what it says until the program has been asked.
pub(crate) fn yardr_words(seen: Option<&Seen>) -> String {
    match seen {
        None => "reading…".to_string(),
        Some(Seen::Nothing) => "not installed".to_string(),
        Some(Seen::Says { line, .. }) => line.clone(),
        Some(Seen::Silent { why, .. }) => format!("could not say its version ({why})"),
    }
}

/// What opens the folder a file is in, as the system calls what shows it.
pub(crate) fn reveal(mac: bool) -> &'static str {
    match mac {
        true => "Show in Finder",
        false => "Show in Folder",
    }
}

/// footplate's item outside its window: in a Mac's menu bar, or in a
/// desktop's tray.
pub(crate) fn tray_label(mac: bool) -> &'static str {
    match mac {
        true => "Menu bar item",
        false => "Tray item",
    }
}

/// Where the About card's yardr is, where there is one.
pub(crate) fn yardr_place(seen: Option<&Seen>) -> Option<String> {
    match seen? {
        Seen::Nothing => None,
        Seen::Says { path, .. } | Seen::Silent { path, .. } => Some(path.display().to_string()),
    }
}

/// A count in words: the zero words where none stand, else the
/// number with the one word for one and the many for more. A count
/// with no custom none passes an empty zero, and none counts with
/// the many words, as "0 beads"; where none standing says nothing
/// at all, that is [`count_words`]' job instead.
pub(crate) fn plural(n: usize, zero: &str, one: &str, many: &str) -> String {
    match n {
        0 if !zero.is_empty() => zero.to_string(),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// How many things wait, in words: none where none do, one numbered
/// with its single word, more with their many. What [`Counts::line`]
/// and the rail's tooltips say.
pub(crate) fn count_words(n: usize, one: &str, more: &str) -> Option<String> {
    match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {more}")),
    }
}

/// `words` with a capital first letter, as a line of the window's own begins.
/// What the yard sent is never put through it.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The plain words a line of the window's own opens with where it was made
/// with a small letter, since the same words also stand after a mark or a
/// name. None of them is a name, a program or a command.
const OPENERS: [&str; 31] = [
    "a",
    "an",
    "decline",
    "finish",
    "gave",
    "invite",
    "it",
    "left",
    "less",
    "listening",
    "looking",
    "no",
    "not",
    "nothing",
    "off",
    "on",
    "put",
    "putting",
    "reading",
    "removal",
    "speaking",
    "starting…",
    "taken",
    "that",
    "the",
    "this",
    "wait",
    "waiting",
    "words",
    "you",
    "your",
];

/// `text` as a line on its own: with a capital first letter where it opens
/// with a plain word ([`OPENERS`]). One that opens with anything else, a
/// name, a command or what a program printed, stands as it came.
pub(crate) fn begun(text: &str) -> String {
    let first = text.split([' ', ':', ',', ';', '.']).next();
    // A stage is often named `approved`, so that word opens a line of the
    // window's own only as its approvals' lines have it.
    let ours = text.starts_with("approved, ") || first.is_some_and(|word| OPENERS.contains(&word));
    match ours {
        true => capital(text),
        false => text.to_string(),
    }
}

/// What a toast says of `notice`. A fault in the window's own words is a line
/// as any is; what went well may begin with the name of a stage or a group,
/// and what yardr said of its own failure stands as it said it.
pub(crate) fn notice_line(notice: &model::Notice) -> String {
    match notice.fault && !notice.sent {
        true => begun(&notice.text),
        false => notice.text.clone(),
    }
}

/// The words that stay small inside a label in title case, unless they are
/// its first or its last.
#[cfg(test)]
const SMALL_WORDS: [&str; 13] = [
    "a", "an", "the", "and", "or", "at", "by", "for", "in", "of", "on", "to", "with",
];

/// The names that keep their own spelling wherever they stand.
#[cfg(test)]
const OWN_NAMES: [&str; 7] = [
    "yardr",
    "footplate",
    "herdr",
    "exec",
    "manual",
    "my.yardr.dev",
    "yardr.dev/edge",
];

/// Whether `label` is written as what is pressed is: each word begins with a
/// capital but the small ones between the first and the last, a verb's own
/// particle has its capital (`Sign In Again`), and no key and no parenthesis
/// stands in it. A part in braces is what a format puts there, a name or a
/// number, and keeps its own case.
#[cfg(test)]
pub(crate) fn title_case(label: &str) -> bool {
    if label.contains([
        '(', ')', '\u{2318}', '\u{21e7}', '\u{2325}', '\u{2303}', '\u{21b5}',
    ]) || label.contains("cmd+")
        || label.contains("ctrl+")
    {
        return false;
    }
    let words: Vec<&str> = label.split_whitespace().collect();
    words.iter().enumerate().all(|(at, word)| {
        let own = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '{');
        let small = own.to_lowercase();
        let capital = own.starts_with(char::is_uppercase);
        let particle = at > 0
            && match words[at - 1] {
                "Sign" | "Log" => small == "in",
                "Turn" => small == "on",
                _ => false,
            };
        let ends = at == 0 || at + 1 == words.len();
        if !own.starts_with(char::is_alphabetic) || OWN_NAMES.contains(&own) {
            true
        } else if SMALL_WORDS.contains(&small.as_str()) {
            capital == (ends || particle)
        } else {
            capital
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5.1: small words are small but at the ends, a verb keeps its particle,
    /// and no key stands in a label.
    #[test]
    fn a_line_of_the_window_s_own_is_begun_and_a_name_stands_as_it_is() {
        assert_eq!(
            begun("the flows could not be read: gone"),
            "The flows could not be read: gone"
        );
        assert_eq!(
            begun("not sent: no such project"),
            "Not sent: no such project"
        );
        assert_eq!(begun("listening"), "Listening");
        // The voice's state beside the composer's button: each of its words
        // begins as "Listening" does, and a name stands as it is written.
        assert_eq!(begun("starting…"), "Starting…");
        assert_eq!(begun("speaking"), "Speaking");
        assert_eq!(begun("yardmaster is working"), "yardmaster is working");
        assert_eq!(
            begun("approved, ran: yardr peer"),
            "Approved, ran: yardr peer"
        );
        for as_sent in [
            "yardr web start",
            "mckean is away",
            "theta: gone",
            "not_kept",
            "",
        ] {
            assert_eq!(begun(as_sent), as_sent);
        }
    }

    /// A toast's fault begins with a capital only where the words are the
    /// window's own.
    #[test]
    fn a_toast_shows_what_yardr_said_as_it_said_it() {
        let text = "the login service could not be loaded";
        assert_eq!(
            notice_line(&model::Notice::fault(text.into())),
            "The login service could not be loaded"
        );
        assert_eq!(notice_line(&model::Notice::sent(text.into())), text);
        assert!(model::Notice::sent(text.into()).fault, "it is a fault");
        let done = "approved, on a line of its own, added";
        assert_eq!(notice_line(&model::Notice::done(done.into())), done);
    }

    #[test]
    fn a_line_begins_with_a_capital() {
        assert_eq!(capital("shell cards off"), "Shell cards off");
        assert_eq!(capital("11 groups"), "11 groups");
        assert_eq!(capital("Off"), "Off");
        assert_eq!(capital(""), "");
    }

    #[test]
    fn a_label_is_in_title_case() {
        for label in [
            "Set Up a Yard Here",
            "On This Machine",
            "Sign In Again\u{2026}",
            "Sign In to {}\u{2026}",
            "Turn On",
            "Turn On {kind}",
            "Copy ID",
            "Install yardr",
            "Approve in {yard}",
            "Answer: {number} \u{b7} {label}",
            "Show {hidden} More Lines",
            "\u{2212}",
        ] {
            assert!(title_case(label), "{label}");
        }
        for label in [
            "read the whole",
            "Sign in Again",
            "Turn on {kind}",
            "Set Up A Yard",
            "Served by",
            "Close (esc)",
            "Save cmd+s",
            "Approve \u{2318}\u{21b5}",
            "Show all",
        ] {
            assert!(!title_case(label), "{label}");
        }
    }

    #[test]
    fn a_lamp_has_a_shape() {
        use ui::MarkShape::{Dot as Filled, Ring, Triangle};
        assert_eq!(lamp_shape("moving"), Filled);
        assert_eq!(lamp_shape("you"), Filled);
        assert_eq!(lamp_shape("turn"), Ring);
        assert_eq!(lamp_shape("fault"), Triangle);
        assert_eq!(crew_shape(Dot::Working), Filled);
        assert_eq!(crew_shape(Dot::Blocked), Filled);
        assert_eq!(crew_shape(Dot::Idle), Ring);
        assert_eq!(crew_shape(Dot::Stopped), Ring);
        assert_eq!(crew_shape(Dot::Failed), Triangle);
    }
}
