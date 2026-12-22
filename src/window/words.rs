//! The window's words for its rows: what heads and counts say stands
//! where, and the colours that say what waits and for whom.

use std::collections::HashSet;

use gpui::{Div, Rgba, div, prelude::*, rems};

use crate::api::{Flow, FlowBead, FlowDepot, FlowStage};
use crate::fetch::Seen;
use crate::model::{
    self, ArrivalDetail, Route, Selected, WorkingGroup, WorkingSplit, backlog_count, held_by_you,
    is_held, waits_on_you,
};
use crate::theme::Palette;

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
/// seats all taken across the yard. Only a routed group with a limit
/// above 0 can be full; a late mark names no state that explains the
/// bead standing still, so it waits for a seat too.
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

/// A yard can mark a whole stage as a fault for a hold or a dependency.
/// A stalled bead is red even if another bead on that stage is held.
fn failed(remark: &str, tone: &str) -> bool {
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

/// What a depot's tree row says of its flows: how many move and how
/// many stand quiet, each where any do. None where the depot governs
/// no flow at all, whose row says its transit alone.
#[cfg(test)]
pub(crate) fn moving_quiet_words(moving: usize, quiet: usize) -> Option<String> {
    let mut parts = Vec::new();
    if moving > 0 {
        parts.push(plural(moving, "", "flow moving", "flows moving"));
    }
    if quiet > 0 {
        parts.push(plural(quiet, "", "quiet", "quiet"));
    }
    match parts.is_empty() {
        true => None,
        false => Some(parts.join(", ")),
    }
}

/// The number of beads that need the reader’s attention.
pub(crate) fn on_you_words(on_you: usize) -> String {
    format!("{on_you} waiting on you")
}

/// What the Depots head says stands under it: the rows with beads.
#[cfg(test)]
pub(crate) fn with_beads_words(rows: usize) -> String {
    plural(rows, "no beads", "with a bead", "with beads")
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
    let mut tread: Vec<&str> = Vec::new();
    let mut ends: Vec<&str> = Vec::new();
    for stage in flow.stages.iter().filter(|stage| stage.stage != "backlog") {
        match stage.terminal {
            true => ends.push(stage.stage.as_str()),
            false => tread.push(stage.stage.as_str()),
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

/// What the bead's quiet back link names: where it was opened from —
/// the panel or the departures board, the depot, the flow, or No flow.
pub(crate) fn bead_back_name(back: &Selected, departures: bool) -> String {
    match back {
        Selected::Arrivals => match departures {
            true => "arrivals".to_string(),
            false => "All depots".to_string(),
        },
        Selected::Line(line) => line.clone(),
        Selected::Flow(_, name, _) => name.clone(),
        Selected::NoLine => "no flow".to_string(),
        _ => model::ARRIVALS.to_string(),
    }
}

/// What a bead's details head says under its title: the id with the
/// line, and the stage too where no route strip under it says where
/// the bead stands.
pub(crate) fn bead_sub(detail: &ArrivalDetail, route: Option<&Route>) -> String {
    let mut parts = vec![detail.bead.as_str()];
    if route.is_none() {
        parts.push(detail.stage.as_str());
    }
    parts.push(detail.line.as_str());
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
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
/// another person’s turn, holds or dependencies. No dot for an empty stage.
pub(crate) fn lamp_color(lamp: &str, palette: Palette) -> Option<Rgba> {
    match lamp {
        "fault" => Some(palette.warn),
        "you" => Some(palette.accent),
        "moving" => Some(palette.ok),
        "turn" | "waiting" => Some(palette.strong),
        _ => None,
    }
}

/// A lamp as a dot: red for fault, rust for `you`, quiet strong for
/// `turn`, the running green for moving, and no dot where none burns.
/// A stage's is drawn from [`stage_lamp`] or [`stage_state`], so an
/// empty stage stands unlit; the panel's worked headcode wears the
/// same dot.
pub(crate) fn lamp_dot(lamp: &str, selector: String, palette: Palette) -> Option<Div> {
    let color = lamp_color(lamp, palette)?;
    Some(
        div()
            .debug_selector(move || selector.clone())
            .size(rems(0.5))
            .rounded_full()
            .bg(color)
            .flex_none(),
    )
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

const ASK_ONE: &str = "question, among your decisions";
const ASK_MANY: &str = "questions, among your decisions";

/// What an arrival's asks line says: how many questions the bead has
/// open, which are the Decisions rows' job.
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
