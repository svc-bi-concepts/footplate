//! Work: every bead that is worked, that waits for a seat and that landed
//! in the last 24 hours, across the depots, in one page of the rail. Its rows
//! are the yard's `Flows`, as Lines' are; the bead's sidebar opens beside
//! them.
use super::ui::{Choice, Picker, SEARCH_AT, pane_head, select as kit_select, tip_words};
use super::words::ALL_DEPOTS;
use super::{Footplate, metrics};
use crate::api::{FlowDepot, FlowLanding, FlowStage};
use crate::finished::Done;
use crate::model::{Outcome, waits};
use crate::names;
use crate::theme::{Palette, TYPE_BODY, TYPE_META, TYPE_TITLE};
use chrono::{DateTime, Duration, Local};
use gpui::{AnyElement, ListAlignment, ListState, SharedString, relative};
use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px, rems};
use std::cell::Cell;
use std::sync::LazyLock;
use std::time::{Duration as Span, Instant};

// One clock for the entire sample, including the bead notes and hover times.
static SAMPLE_TIME: LazyLock<DateTime<Local>> = LazyLock::new(Local::now);
fn sample_at(minutes: i64) -> DateTime<Local> {
    *SAMPLE_TIME - Duration::minutes(minutes)
}

const DEPOTS: [&str; 21] = [
    ALL_DEPOTS,
    "footplate",
    "yardr",
    "signalbox",
    "api",
    "archive",
    "billing",
    "cli",
    "connector",
    "design",
    "docs",
    "events",
    "gateway",
    "hooks",
    "infra",
    "mobile",
    "notifications",
    "reports",
    "search",
    "tools",
    "web",
];

struct Run {
    id: &'static str,
    flow: &'static str,
    group: &'static str,
    stages: &'static [&'static str],
}
const RUNS: &[Run] = &[
    Run {
        id: "footplate-k7d2",
        stages: &["Triage", "Building", "Review", "Test", "Release"],
        flow: "default",
        group: "builders",
    },
    Run {
        id: "yardr-p3v8",
        stages: &["Triage", "Building", "In review", "Approval", "Release"],
        flow: "default",
        group: "reviewers",
    },
    Run {
        id: "footplate-m4s9",
        stages: &["Open", "Review", "Testing", "Merge"],
        flow: "pull-request",
        group: "testers",
    },
    Run {
        id: "signalbox-r2q6",
        stages: &[
            "Plan",
            "Design",
            "Building",
            "Check",
            "Review",
            "Security review",
            "Test",
            "Decide",
            "Approved",
            "Merge",
            "Deploy",
            "Release",
        ],
        flow: "default",
        group: "builders",
    },
];
type Item = (usize, &'static str, &'static str, &'static str, Option<i64>);
const ACTIVE: &[Item] = &[
    (
        1,
        "Keep the editor open after a failed save",
        "Building",
        "Mira",
        Some(18),
    ),
    (
        2,
        "Recover sessions after a restart",
        "In review",
        "Theo",
        Some(12),
    ),
    (1, "Show comments beside a page", "Testing", "Kit", Some(7)),
    (
        3,
        "Smooth the camera at low zoom",
        "Building",
        "Bea",
        Some(3),
    ),
];

const QUEUED: &[Item] = &[
    (
        2,
        "Retry interrupted mail delivery",
        "Builders",
        "Waiting for a builder",
        None,
    ),
    (
        1,
        "Keep the selected depot on restart",
        "Reviewers",
        "Waiting for review",
        None,
    ),
    (
        1,
        "Add shortcuts to the prompt editor",
        "Builders",
        "Waiting for a builder",
        None,
    ),
    (
        3,
        "Reduce idle rendering on Linux",
        "Builders",
        "Waiting for a builder",
        None,
    ),
    (
        1,
        "Keep comments anchored when text wraps",
        "Reviewers",
        "Waiting for review",
        None,
    ),
    (
        2,
        "Show the retry reason on the session",
        "Builders",
        "Waiting for a builder",
        None,
    ),
    (
        1,
        "Remember the last selected tab",
        "Builders",
        "Waiting for a builder",
        None,
    ),
    (
        1,
        "Support keyboard navigation in search",
        "Testers",
        "Waiting for tests",
        None,
    ),
];
const DONE: &[Item] = &[
    (1, "Fix keyboard focus in search", "Done", "Mira", Some(4)),
    (2, "Show who paused a job", "Done", "Theo", Some(17)),
    (1, "Remember the drawer width", "Done", "Kit", Some(32)),
    (3, "Keep track labels readable", "Done", "Bea", Some(54)),
    (
        2,
        "Report lost connections sooner",
        "Done",
        "Theo",
        Some(60),
    ),
    (1, "Align the settings controls", "Done", "Mira", Some(120)),
    (2, "Preserve notes on retry", "Done", "Kit", Some(120)),
    (3, "Fix panning on a trackpad", "Done", "Bea", Some(180)),
    (1, "Wrap long file names", "Done", "Kit", Some(240)),
    (2, "Refresh the queue on wake", "Done", "Theo", Some(300)),
];
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
fn faint(p: Palette, t: impl Into<String>) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(p.faint)
        .child(t.into())
}
/// Compact bead list shared by Work and the stage drawer. The leading
/// mark, title, ID and status always align, regardless of the source.
pub(super) fn compact_bead_row(mark: impl IntoElement, content: Div, p: Palette) -> Div {
    row()
        .w_full()
        .flex_none()
        .px_2()
        .min_h(px(60.))
        .border_b_1()
        .border_color(p.line)
        .text_size(rems(TYPE_BODY))
        .child(row().w(px(16.)).flex_none().justify_center().child(mark))
        .child(content)
}

pub(super) fn queued_mark(p: Palette) -> Div {
    div()
        .size(px(8.))
        .rounded_full()
        .border_1()
        .border_color(p.faint)
}

pub(super) fn bead_identity(id: &str, p: Palette, cx: &gpui::App) -> Div {
    row().min_w_0().gap_1p5().child(
        faint(p, id.to_owned())
            .when_some(crate::select::mono(cx), |el, font| el.font_family(font))
            .min_w_0()
            .max_w(relative(0.65))
            .truncate(),
    )
}

pub(super) fn bead_lines(title: Div, identity: impl IntoElement) -> Div {
    col().flex_1().gap_0p5().child(title).child(identity)
}

fn section(p: Palette, title: &'static str, n: usize) -> Div {
    row()
        .w_full()
        .h(px(36.))
        .child(
            div()
                .text_size(rems(TYPE_TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(super::ui::count_chip(n, p))
}
const PENDING_IDS: [&str; QUEUED.len()] = [
    "yardr-n5a3",
    "footplate-r8w1",
    "footplate-b7c4",
    "signalbox-h9t4",
    "footplate-t5u1",
    "yardr-d1p2",
    "footplate-a9h4",
    "footplate-y8m3",
];
const RECENT_IDS: [&str; 10] = [
    "footplate-s3g5",
    "yardr-j8h3",
    "footplate-f6z1",
    "signalbox-y3d7",
    "yardr-k8q1",
    "footplate-t4n6",
    "yardr-d8p4",
    "signalbox-m7x1",
    "footplate-h8t3",
    "yardr-q4j3",
];
#[cfg(all(unix, debug_assertions))]
const DESCRIPTIONS: [&str; ACTIVE.len() + QUEUED.len() + DONE.len()] = [
    "Keep the draft and cursor position if the yard refuses a save. Show the reason beside the editor and let the person retry without retyping.",
    "Reconnect to running sessions after the yard restarts. Check that each session gets its original owner and no task runs twice.",
    "Show each comment next to the passage it refers to. Check that selecting a comment brings the passage into view.",
    "Reduce visible jumps when the camera follows a train at the widest zoom. Preserve manual pan and zoom controls.",
    "Retry messages that lost their connection before delivery. Keep the original message identifier to prevent duplicates.",
    "Reopen the last selected depot when Lines starts, falling back to All depots if the depot no longer exists.",
    "Let keyboard users move from the prompt text to review and back without losing their place.",
    "Stop drawing new frames when the yard is still and the window is in the background.",
    "Keep the selected comment aligned with its passage after resizing the page.",
    "Explain what happened on the last run and what the next attempt will retry.",
    "Reopen the tab the person selected when they return to a stage.",
    "Let the arrow keys select a search result and Enter open it.",
    "Return focus to the search field when a result is dismissed.",
    "Include the name of the person who paused the job in its activity history.",
    "Remember the drawer width between sessions and keep it within the available space.",
    "Prevent neighbouring track names from colliding as the map zooms out.",
    "Tell the viewer as soon as a yard connection drops and show when it returns.",
    "Use the same alignment for labels and controls across all settings sections.",
    "Keep notes attached to the original bead when its stage is retried.",
    "Use precise scroll deltas to keep the track under the pointer.",
    "Wrap long file names without pushing actions outside the window.",
    "Refresh pending work when the machine wakes after sleep.",
];
// Send the sample routes through the same Flows response the bead drawer reads.
#[cfg(all(unix, debug_assertions))]
pub(crate) fn sample_flows() -> serde_json::Value {
    if let Some(file) = std::env::var_os("WORK_PREVIEW_FILE") {
        return serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    }
    fixtures(None)
}

// Additional beads that don't take a seat. Keep their drawer replies
// and the stage lists together, including backlog on a quiet line.
const LINE_SAMPLES: &[(&str, &str, &str, &str, &str, &str)] = &[
    (
        "footplate",
        "release",
        "decide",
        "footplate-p512",
        "The sign-in's password label",
        "waits for jo",
    ),
    (
        "footplate",
        "release",
        "backlog",
        "footplate-u7x9",
        "Prepare the release notes",
        "",
    ),
    (
        "footplate",
        "release",
        "backlog",
        "footplate-c8a1",
        "Verify the upgrade on Linux",
        "",
    ),
    (
        "yardr",
        "default",
        "Approval",
        "yd-zulu",
        "Zulu's late turn",
        "late by 40m",
    ),
    (
        "yardr",
        "default",
        "Building",
        "yardr-b3s7",
        "Retry a suspended job",
        "held by Mira",
    ),
    (
        "signalbox",
        "default",
        "Check",
        "signalbox-e9h1",
        "Check track labels at high zoom",
        "held by Kit",
    ),
    (
        "docs",
        "documentation",
        "backlog",
        "docs-r1f2",
        "Document keyboard shortcuts",
        "",
    ),
];

fn fixtures(advance: Option<&str>) -> serde_json::Value {
    use serde_json::json;
    let mut depots = Vec::new();
    let mut total = 0;
    for (index, depot) in DEPOTS.iter().enumerate().skip(1) {
        let mut flows = Vec::new();
        let mut travelling = 0;
        for (run, &(d, title, current, worker, age)) in RUNS.iter().zip(ACTIVE) {
            if d != index {
                continue;
            }
            let next = advance == Some(run.id);
            let pos = run.stages.iter().position(|&s| s == current).unwrap() + usize::from(next);
            let mut stages:Vec<_> = run.stages.iter().enumerate().map(|(i,&stage)| {
                let mut beads=Vec::new();
                let mut group=match stage {
                    "Building" => "builders",
                    "Review" | "In review" => "reviewers",
                    "Test" | "Testing" => "testers",
                    _ => "",
                };
                if i==pos {
                    if !next { group=run.group; }
                    beads.push(json!({
                        "type":if run.flow=="default" {"task"}else{"pr"},
                        "expected":if run.id=="yardr-p3v8" {"10m–27m"}else{"—"},
                        "bead":run.id,"title":title,"worker":if next {"Sam"}else{worker},
                        "group":group,"working":true,"entered_stage_at":sample_at(if next {0}else{age.unwrap()}).to_rfc3339()
                    }));
                }
                json!({"stage":stage,"beads":beads,"terminal":i+1==run.stages.len(),"group":group})
            }).collect();
            travelling += 1;
            let mut landings = Vec::new();
            if run.flow == "default" {
                for (i, &(_, title, group, _, _)) in
                    QUEUED.iter().enumerate().filter(|(_, q)| q.0 == index)
                {
                    let group = group.to_lowercase();
                    let Some(stage) = stages.iter_mut().find(|s| s["group"] == group) else {
                        continue;
                    };
                    stage["limit"] = json!(1);
                    stage["taken"] = json!(1);
                    stage["beads"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"bead":PENDING_IDS[i],"title":title, "type":"task"}));
                    travelling += 1;
                }
                for (i, &(_, title, _, _, age)) in
                    DONE.iter().enumerate().filter(|(_, r)| r.0 == index)
                {
                    landings.push(json!({"bead":RECENT_IDS[i],"title":title,"landed_at":sample_at(age.unwrap()).to_rfc3339()}));
                }
            }
            // Exercise all three editor sources on the active sample depots.
            let source = match (*depot, run.flow) {
                ("footplate", "default") => "repo@9c78f91",
                _ => "store",
            };
            flows.push(json!({"source":source,"name":run.flow,"type":if run.flow=="default" {"task"}else{"pr"},"stages":stages,"landings":landings}));
        }
        // Extra routes include a pending decision and a backlog-only line.
        let extra = match *depot {
            "footplate" => Some((
                "release",
                &["backlog", "Prepare", "decide", "Sign", "Publish"][..],
            )),
            "docs" => Some((
                "documentation",
                &["backlog", "Draft", "Review", "Publish"][..],
            )),
            "mobile" => Some(("pull-request", &["Open", "Review", "Testing", "Merge"][..])),
            _ if flows.is_empty() => Some(("default", RUNS[0].stages)),
            _ => None,
        };
        if let Some((name, stages)) = extra {
            let stages: Vec<_> = stages
                .iter()
                .enumerate()
                .map(|(i, stage)| json!({"stage":stage, "terminal":i+1==stages.len(), "beads":[]}))
                .collect();
            flows.push(json!({"name":name, "type":"task", "source":"store", "stages":stages}));
        }
        for &(d, line, station, id, title, remark) in LINE_SAMPLES {
            if d != *depot {
                continue;
            }
            let flow = flows.iter_mut().find(|f| f["name"] == line).unwrap();
            let stage = flow["stages"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|s| s["stage"] == station)
                .unwrap();
            let held_by = remark.strip_prefix("held by ").unwrap_or("");
            if matches!(station, "decide" | "Approval") {
                stage["human"] = json!(true);
                stage["lamp"] = json!("turn");
            }
            if !held_by.is_empty() {
                stage["lamp"] = json!("fault");
            }
            stage["beads"].as_array_mut().unwrap().push(json!({
                "bead": id, "title": title, "remark":remark, "type":"task",
                "held_by":held_by, "tone":if held_by.is_empty() {"none"}else{"red"}
            }));
            travelling += usize::from(station != "backlog");
        }
        total += travelling;
        let kind = if matches!(*depot, "docs" | "design") {
            "dir"
        } else {
            "git"
        };
        depots.push(json!({"name":depot, "kind":kind,"travelling":travelling,"flows":flows}));
    }
    json!({"result":{"depots":depots,"travelling":total}})
}

/// Keep the stage drawer and the tracks on the same sample routes.
#[cfg(all(unix, debug_assertions))]
pub(crate) fn serve_lines(yard: &crate::fake::Yard, served: &serde_json::Value) {
    use serde_json::json;
    for depot in served["result"]["depots"].as_array().unwrap() {
        let name = depot["name"].as_str().unwrap();
        if std::env::var_os("WORK_PREVIEW_FILE").is_none() {
            yard.answer_for("FileBead","project",name,&json!({"result":{"id":format!("{name}-demo"),"title":"Review stage instructions","type":"task","stage":"new","status":"open","priority":2,"depot":name,"labels":[],"created_by":"jo","originator":"jo"}}).to_string());
        }
        let mut flows = depot["flows"].clone();
        for flow in flows.as_array_mut().unwrap() {
            if name == "signalbox"
                && flow["name"] == "default"
                && flow["source"] == "store"
                && std::env::var_os("WORK_PREVIEW_FILE").is_none()
            {
                flow["shadows"] = json!({"file":".yardr/flows/default.flow","source":"repo@abcdef0",
                    "back":"yardr depot source signalbox flow depot"});
            }
            let sample_repo = name == "footplate"
                && flow["name"] == "default"
                && std::env::var_os("WORK_PREVIEW_FILE").is_none();
            let shadowed = flow["shadows"].is_object();
            let stages = flow["stages"].as_array_mut().unwrap();
            for i in 0..stages.len() {
                let next = stages.get(i + 1).map(|s| s["stage"].clone());
                let stage = &mut stages[i];
                stage["open"] = json!(stage["beads"].as_array().map_or(0, Vec::len));
                if let Some(next) = next {
                    stage["next"] = json!([next]);
                }
                if let Some(group) = stage["group"].as_str().filter(|g| !g.is_empty()) {
                    stage["route"] = json!({"id":group, "chain":[{"name":group,"runner":"herdr","kind":"muse"}], "limit":stage["limit"]});
                }
                if sample_repo && stage["stage"] == "Building" {
                    let text = "Implement the change on the bead’s branch in its own worktree.\n\nRun the depot tests on the final commit. Leave a note on the bead with the changes, the commands you ran and anything you couldn’t verify.";
                    stage["stage_file"] = json!({"path":".yardr/flows/default/Building.md","text":text,"digest":crate::fake::digest(text)});
                }
                if name == "yardr" && stage["stage"] == "In review" {
                    stage["next"] = json!(["Approval", "Building"]);
                    stage["outcomes"] = json!([{"name":"approved","to":"Approval"},{"name":"changes requested","to":"Building"}]);
                    stage["stage_file"] = json!({"path":".yardr/flows/default/review.md",
                    "text":"Review the change against the bead’s acceptance criteria. Check the tests and leave a note describing what you verified.\n\n- Choose **approved** when the change meets the criteria.\n- Choose **changes requested** to send it back with a specific example of the problem."});
                }
            }
            if shadowed && name == "signalbox" && std::env::var_os("WORK_PREVIEW_FILE").is_none() {
                let mut baseline = stages.clone();
                for stage in &mut baseline {
                    if stage["stage"] == "Building" {
                        stage["stage_file"] = json!({"path":".yardr/flows/default/Building.md","text":"Build the change and run the test suite.\nRecord the results on the bead.\n"});
                    }
                }
                for stage in stages {
                    if stage["stage"] == "Building" {
                        stage["differs_from_repo"] = json!(true);
                        let text = "Build the change and run the smoke tests.\nRecord the results on the bead.\n";
                        stage["stage_file"] = json!({"path":"flows/default/Building.md","text":text,"digest":crate::fake::digest(text)});
                    }
                }
                flow["repository_stages"] = json!(baseline);
                flow["differs_from_repo"] = json!(true);
            }
        }
        yard.answer_for(
            "Line",
            "depot",
            name,
            &json!({"result":{"depot":name,"kind":depot["kind"],"flows":flows}}).to_string(),
        );
    }
}

#[cfg(all(unix, debug_assertions))]
pub(crate) fn serve_beads(yard: &crate::fake::Yard) {
    if std::env::var_os("WORK_PREVIEW_FILE").is_some() {
        return;
    }
    use serde_json::json;
    for &(depot, flow, stage, id, title, remark) in LINE_SAMPLES {
        if matches!(id, "footplate-p512" | "yd-zulu") {
            continue;
        } // Served with their open asks.
        yard.answer_for(
            "Bead",
            "bead",
            id,
            &json!({"result":{
                "id":id,"title":title,"depot":depot,"stage":stage,"status":"open",
                "labels":[depot,flow],"body":remark
            }})
            .to_string(),
        );
    }
    // The sample screen never reads a live terminal.
    for (run, &(_, title, stage, worker, _)) in RUNS.iter().zip(ACTIVE) {
        let screen = format!(
            "Sample session · {worker}\r\n\r\n{}  {title}\r\n{stage} · {}\r\n",
            run.id, run.group
        );
        yard.answer_for(
            "SessionScreen",
            "session",
            worker,
            &serde_json::json!({"result":{"screen":screen}}).to_string(),
        );
    }
    yard.answer_for(
        "SessionScreen",
        "session",
        "Sam",
        r#"{"result":{"screen":"Sample session · Sam"}}"#,
    );
    for (items, offset) in [
        (ACTIVE, 0),
        (QUEUED, ACTIVE.len()),
        (DONE, ACTIVE.len() + QUEUED.len()),
    ] {
        for (i, &(depot, title, stage, worker, age)) in items.iter().enumerate() {
            let (id, flow, author) = match offset {
                0 => (RUNS[i].id, RUNS[i].flow, worker),
                q if q == ACTIVE.len() => (PENDING_IDS[i], "default", "yardmaster"),
                _ => (RECENT_IDS[i], "default", worker),
            };
            let notes = age
                .map(|minutes| {
                    let at = sample_at(minutes).to_rfc3339();
                    let text = if offset == 0 {
                        format!("Entered the {stage} stage.")
                    } else {
                        "Done.".to_owned()
                    };
                    serde_json::json!({"seq":1,"kind":"note","author":author,"text":text,"at":at})
                })
                .into_iter()
                .collect::<Vec<_>>();
            let (body, notes) = if id == "yardr-p3v8" {
                let notes=REVIEW_NOTES.iter().enumerate().map(|(idx,(minutes,author,text))|{
                    serde_json::json!({"seq":idx+1,"kind":"note","author":author,"at":sample_at(*minutes).to_rfc3339(),"text":text})
                }).collect();
                (REVIEW_DESCRIPTION, notes)
            } else {
                (DESCRIPTIONS[i + offset], notes)
            };
            let mut result = serde_json::json!({"result":{
                "id":id,"title":title,"body":body,
                "stage":if offset==ACTIVE.len() {worker}else{stage},
                "labels":[DEPOTS[depot],flow],"status":if offset==ACTIVE.len()+QUEUED.len(){"closed"}else{"open"},
                "notes":notes,"asks":[]
            }});
            if id == "yardr-p3v8" {
                let bead = &mut result["result"];
                bead["labels"] = json!(["recovery", "kind:fix", "size:medium"]);
                bead["now"] = json!({"session":{"group":"reviewers","kind":"muse","model":"opus","state":"running","started_at":sample_at(12).to_rfc3339()}});
                bead["moves"] = json!([
                    {"from":"Triage","to":"Building","at":sample_at(197).to_rfc3339()},
                    {"from":"Building","to":"In review","outcome":"done","at":sample_at(12).to_rfc3339()}
                ]);
            }
            yard.answer_for("Bead", "bead", id, &result.to_string());
        }
    }
}
#[derive(Copy, Clone, PartialEq)]
enum Kind {
    Running,
    Queued,
    Done,
}

#[derive(Clone, Copy)]
enum Row {
    Heading(Kind, usize),
    Empty(Kind),
    Bead {
        depot: usize,
        flow: usize,
        stage: Option<usize>,
        index: usize,
    },
}

pub(super) struct Dashboard {
    depots: Vec<FlowDepot>,
    /// What `depots` was made of: the yard's own, and the beads that closed
    /// without landing, which stand in it beside the landings.
    told: Vec<FlowDepot>,
    finished: Vec<Done>,
    columns: [ListState; 2],
    rows: [Vec<Row>; 2],
    pub(super) filter: String,
    wide: bool,
    advanced: Option<String>,
    moved: std::collections::HashMap<String, Instant>,
    clock: Instant,
    ticking: Cell<bool>,
    sample: bool,
    snapshot: bool,
}

pub(super) fn is_sample() -> bool {
    cfg!(all(unix, debug_assertions))
        && matches!(
            std::env::var("FOOTPLATE_SHOT").as_deref(),
            Ok("work" | "lines-overview" | "lines-depot")
        )
}

impl Default for Dashboard {
    fn default() -> Self {
        Self {
            depots: vec![],
            told: vec![],
            finished: vec![],
            columns: std::array::from_fn(|_| ListState::new(0, ListAlignment::Top, px(60.))),
            rows: Default::default(),
            filter: String::new(),
            wide: false,
            advanced: None,
            moved: Default::default(),
            clock: Instant::now(),
            ticking: Cell::new(false),
            sample: is_sample(),
            snapshot: is_sample() && std::env::var_os("WORK_PREVIEW_FILE").is_some(),
        }
    }
}

impl Dashboard {
    pub(super) fn now(&self) -> DateTime<Local> {
        if self.sample {
            *SAMPLE_TIME
        } else {
            Local::now()
        }
    }

    fn sync(&mut self, depots: &[FlowDepot], finished: Vec<Done>, wide: bool) {
        // A depot that is gone, or another yard's, is no filter.
        if !depots.is_empty() && !depots.iter().any(|depot| depot.name == self.filter) {
            self.filter.clear();
        }
        if self.told == depots
            && self.finished == finished
            && self.wide == wide
            && !self.rows[0].is_empty()
        {
            return;
        }
        self.told = depots.to_vec();
        let mut depots = depots.to_vec();
        for done in &finished {
            let landings = &mut depots[done.depot].flows[done.flow].landings;
            landings.push(FlowLanding {
                bead: done.bead.clone(),
                title: done.title.clone(),
                landed_at: done.at.clone(),
            });
        }
        self.finished = finished;
        let changed_layout = self.wide != wide || self.rows[0].is_empty();
        self.wide = wide;
        let mut sections: [Vec<Row>; 3] = Default::default();
        let mut running = Vec::new();
        let mut recent = Vec::new();
        self.moved.retain(|_, at| at.elapsed() < Span::from_secs(1));
        for (d, depot) in depots.iter().enumerate() {
            if !self.filter.is_empty() && self.filter != depot.name {
                continue;
            }
            for (f, flow) in depot.flows.iter().enumerate() {
                for (s, stage) in flow.stages.iter().enumerate() {
                    for (i, b) in stage.beads.iter().enumerate() {
                        let row = Row::Bead {
                            depot: d,
                            flow: f,
                            stage: Some(s),
                            index: i,
                        };
                        if b.working {
                            let previous = self
                                .depots
                                .iter()
                                .find(|p| p.name == depot.name)
                                .and_then(|p| {
                                    p.flows.iter().find(|old| {
                                        old.name == flow.name && old.flow_type == flow.flow_type
                                    })
                                });
                            if s > 0
                                && previous.is_some_and(|old| {
                                    old.stages.get(s - 1).is_some_and(|prev| {
                                        prev.stage == flow.stages[s - 1].stage
                                            && prev
                                                .beads
                                                .iter()
                                                .any(|v| v.bead == b.bead && v.working)
                                    })
                                })
                            {
                                self.moved.insert(b.bead.clone(), Instant::now());
                            }
                            running.push((
                                DateTime::parse_from_rfc3339(&b.entered_stage_at).ok(),
                                row,
                            ));
                        } else if !stage.human
                            && !stage.terminal
                            && super::words::waits_for_seat(b, stage)
                        {
                            sections[1].push(row);
                        }
                    }
                }
                for (i, b) in flow.landings.iter().enumerate() {
                    recent.push((
                        DateTime::parse_from_rfc3339(&b.landed_at).ok(),
                        Row::Bead {
                            depot: d,
                            flow: f,
                            stage: None,
                            index: i,
                        },
                    ));
                }
            }
        }
        // Oldest stage entry first. Preserve yard order for ties and put
        // beads without a valid stage clock after all timed beads.
        running.sort_by_key(|(at, _)| (at.is_none(), *at));
        sections[0].extend(running.into_iter().map(|(_, row)| row));
        recent.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        sections[2].extend(recent.into_iter().map(|(_, r)| r));
        self.depots = depots;
        self.rows = Default::default();
        for (kind, items) in [Kind::Running, Kind::Queued, Kind::Done]
            .into_iter()
            .zip(sections)
        {
            let column = &mut self.rows[usize::from(wide && kind == Kind::Done)];
            column.push(Row::Heading(kind, items.len()));
            if items.is_empty() {
                column.push(Row::Empty(kind));
            }
            column.extend(items);
        }
        for (column, rows) in self.columns.iter().zip(&self.rows) {
            if changed_layout || column.item_count() != rows.len() {
                column.reset_with_uniform_height(rows.len(), px(60.));
            }
        }
    }
}

pub(super) fn text_width(w: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut run = w.text_style().to_run(text.len());
    run.font.weight = weight;
    let line =
        w.text_system()
            .shape_line(text.to_owned().into(), w.rem_size() * size, &[run], None);
    f32::from(line.width)
}

impl Footplate {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn work_track(
        &self,
        id: &str,
        stages: &[FlowStage],
        current: usize,
        timer: Option<(String, String)>,
        width: f32,
        p: Palette,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // Leave a short connector between each pair of stops. Try the whole
        // route at both spacings before dropping any of its labels.
        let len = stages.len();
        let shown: Vec<String> = (stages.iter())
            .map(|stage| names::stage(stages, &stage.stage))
            .collect();
        let halo_inset = if current == 0 { 4. } else { 0. };
        let timer = timer.map(|(span, tip)| {
            let duration = if span == "now" {
                "<1m".to_owned()
            } else {
                span
            };
            (
                format!("· {duration}"),
                format!("Entered {} · {tip}", shown[current]),
            )
        });
        let clock_width = timer.as_ref().map_or(0., |(label, _)| {
            text_width(w, label, TYPE_META, FontWeight::NORMAL) + 0.375 * f32::from(w.rem_size())
        });
        let width = width - halo_inset - clock_width;
        let mut all_labels = 0.;
        let mut near_labels = 0.;
        for (i, stage) in shown.iter().enumerate() {
            let weight = if i == current {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            };
            let label =
                text_width(w, stage, TYPE_META, weight) + f32::from(w.rem_size()) * 0.375 + 1.;
            all_labels += label;
            if i.abs_diff(current) <= 1 {
                near_labels += label;
            }
        }
        let dots = 7. * len as f32 + 3.;
        let links = (len - 1) as f32;
        let tight = all_labels + dots + links * 28. > width;
        let compact = all_labels + dots + links * 16. > width;
        // Keep every dot where possible. For exceptionally long routes centre
        // the visible stops around the current one and reserve the ellipses.
        let visible = if compact && near_labels + dots + links * 16. > width {
            (((width - near_labels - 32.) / 23.).floor() as usize)
                .max(3)
                .min(len)
        } else {
            len
        };
        let start = current.saturating_sub(visible / 2).min(len - visible);
        let end = start + visible;
        let motion = w.is_window_active()
            && !cx.reduce_motion()
            && self.sheet() == super::chrome::Sheet::Work
            && self.down.is_none()
            && !self.dashboard.snapshot
            && !stages[current]
                .beads
                .iter()
                .any(|b| b.bead == id && b.tone == "red");
        let progress = if motion {
            self.dashboard
                .moved
                .get(id)
                .map(|at| (at.elapsed().as_secs_f32() / 0.52).min(1.))
                .unwrap_or(1.)
        } else {
            1.
        };
        if progress < 1. {
            w.request_animation_frame();
        }
        // The halo changes slowly. One shared low-rate timer serves the visible rows.
        if motion && !self.dashboard.ticking.replace(true) {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Span::from_millis(80)).await;
                this.update(cx, |this, cx| {
                    this.dashboard.ticking.set(false);
                    if this.home_open && this.front {
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        let phase = self.dashboard.clock.elapsed().as_secs_f32() * std::f32::consts::TAU / 3.8
            + id.bytes().fold(0u8, u8::wrapping_add) as f32;
        let halo = if motion {
            0.14 + 0.075 * phase.sin()
        } else {
            0.
        };
        let mut line = row()
            .w_full()
            .pl(px(halo_inset))
            .overflow_hidden()
            .gap(px(if tight { 4. } else { 7. }));
        if start > 0 {
            line = line.child(faint(p, "…"));
        }
        for (i, stage) in stages.iter().enumerate().take(end).skip(start) {
            let distant = compact && i > current + 1;
            if i > start {
                let mut connector = div()
                    .flex_1()
                    .min_w(px(4.))
                    .h(px(1.))
                    .bg(p.strong)
                    .when(distant, |el| el.opacity(0.62));
                if i <= current {
                    let fill = if i == current { progress } else { 1. };
                    connector =
                        connector.child(div().h_full().w(relative(fill)).bg(p.faint).opacity(0.68));
                }
                line = line.child(connector);
            }
            let active = i == current;
            let mut stop = div()
                .size(px(7.))
                .rounded_full()
                .flex_none()
                .border_1()
                .border_color(p.faint)
                .when(distant, |el| el.opacity(0.58));
            if i < current {
                stop = stop.bg(p.faint);
            }
            if active {
                let light = ((progress - 0.65) / 0.35).clamp(0., 1.);
                stop = div()
                    .relative()
                    .flex_none()
                    .size(px(10.))
                    .rounded_full()
                    .bg(p.strong)
                    .child(
                        div()
                            .absolute()
                            .left(px(-4.))
                            .top(px(-4.))
                            .size(px(18.))
                            .rounded_full()
                            .bg(p.ok)
                            .opacity(halo * light),
                    )
                    .child(div().size_full().rounded_full().bg(p.ok).opacity(light));
            }
            let tip = super::arrivals::names_id(
                tip_words(format!("{} of {} · {}", i + 1, len, shown[i])),
                &shown[i],
                &stage.stage,
            );
            let hidden = compact || shown[i] != stage.stage;
            line = line.child(
                row()
                    .gap_1p5()
                    .min_w_0()
                    .when(!compact || i.abs_diff(current) > 1, |el| el.flex_none())
                    .child(stop)
                    .when(i.abs_diff(current) <= 1 || !compact, |el| {
                        el.child(
                            faint(p, shown[i].clone())
                                .truncate()
                                .min_w_0()
                                .when(active, |el| {
                                    el.text_color(p.text).font_weight(FontWeight::SEMIBOLD)
                                }),
                        )
                    })
                    .when(active, |el| {
                        el.when_some(timer.as_ref(), |el, (label, tip)| {
                            let tip = tip.clone();
                            el.child(
                                faint(p, label.clone())
                                    .flex_none()
                                    .id("inspector clock")
                                    .tooltip(tip_words(tip.clone()).build()),
                            )
                        })
                    })
                    .id(SharedString::from(format!("station-{id}-{i}")))
                    .when(hidden, |el| el.tooltip(tip.build())),
            );
        }
        if end < len {
            line = line.child(faint(p, "…"));
        }
        line.h(px(21.))
    }

    // Only offer a shortcut when the next heading is below the viewport.
    fn work_jump(&self, kind: Kind, w: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if kind == Kind::Done {
            return None;
        }
        let rows = &self.dashboard.rows[0];
        let Some(Row::Heading(Kind::Running, n)) = rows.first() else {
            return None;
        };
        let queue = n + 1;
        if *n == 0 || !matches!(rows.get(queue), Some(Row::Heading(Kind::Queued, 1..))) {
            return None;
        }
        let card_height = 23. + 5.4 * f32::from(w.rem_size());
        if 64. + 36. + *n as f32 * card_height + 48. <= f32::from(w.viewport_size().height) {
            return None;
        }
        let (index, label) = if kind == Kind::Running {
            (queue, "Jump to Queue")
        } else {
            (0, "Back to Working Now")
        };
        let link = super::ui::kit_link(format!("work-jump-{index}"), label).on_click(cx.listener(
            move |this, _, window, cx| {
                this.dashboard.columns[0].scroll_to(gpui::ListOffset {
                    item_ix: index,
                    // Skip the gap above Queued when jumping straight to it.
                    offset_in_item: if index == 0 {
                        px(0.)
                    } else {
                        window.rem_size() * 0.75
                    },
                });
                cx.notify();
            },
        ));
        Some(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .child(link)
                .into_any_element(),
        )
    }
    fn work_row(
        &self,
        item: Row,
        width: f32,
        p: Palette,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let board = &self.dashboard;
        let (d, f, s, i) = match item {
            Row::Heading(kind, count) => {
                let title = match kind {
                    Kind::Running => "Working Now",
                    Kind::Queued => "Queued",
                    Kind::Done => "Recently Done",
                };
                return div()
                    .w_full()
                    .when(
                        kind == Kind::Queued || (kind == Kind::Done && !board.wide),
                        |el| el.pt_3(),
                    )
                    .child(
                        section(p, title, count)
                            .children(self.work_jump(kind, w, cx))
                            .when(kind == Kind::Done, |el| {
                                el.child(div().flex_1()).child(faint(p, "Last 24 hours"))
                            }),
                    )
                    .id(("work-section", kind as usize))
                    .when(kind == Kind::Queued, |el| {
                        el.tooltip(
                            tip_words(
                                "Waiting for a seat in the group that normally handles this stage.",
                            )
                            .build(),
                        )
                    })
                    .into_any_element();
            }
            Row::Empty(kind) => {
                return faint(
                    p,
                    match kind {
                        Kind::Running => "Nothing running.",
                        Kind::Queued => "Nothing queued.",
                        Kind::Done => "Nothing done in the last 24 hours.",
                    },
                )
                .py_3()
                .into_any_element();
            }
            Row::Bead {
                depot,
                flow,
                stage,
                index,
            } => (depot, flow, stage, index),
        };
        let depot = &board.depots[d];
        let flow = &depot.flows[f];
        let away = (s.and_then(|s| flow.stages[s].beads.get(i)))
            .and_then(|b| self.model.as_ref()?.away_words(b));
        let (kind, id, title, at, group, worker) = if let Some(s) = s {
            let stage = &flow.stages[s];
            let b = &stage.beads[i];
            if b.working {
                (
                    Kind::Running,
                    &b.bead,
                    &b.title,
                    &b.entered_stage_at,
                    // Another yard's name says it, with no word of the group
                    // that sent it there.
                    away.as_ref().map_or(b.group.as_str(), |_| ""),
                    away.as_deref().unwrap_or(&b.worker),
                )
            } else {
                (
                    Kind::Queued,
                    &b.bead,
                    &b.title,
                    &b.entered_stage_at,
                    stage.group.as_str(),
                    "",
                )
            }
        } else {
            let b = &flow.landings[i];
            (Kind::Done, &b.bead, &b.title, &b.landed_at, "", "")
        };
        let active = kind == Kind::Running;
        let measure = |text: &str, size: f32, weight: FontWeight| text_width(w, text, size, weight);
        let inner_width = width - if active { 34. } else { 40. };
        let mut time_width = 0.;
        let time = DateTime::parse_from_rfc3339(at)
            .ok()
            .filter(|_| kind != Kind::Queued)
            .map(|stamp| {
                let span = waits(at, &board.now());
                let label = match (active, span.as_str()) {
                    (true, "now") => "<1m in stage".to_owned(),
                    (false, "now") => "Just now".to_owned(),
                    (true, _) => format!("{span} in stage"),
                    _ => format!("{span} ago"),
                };
                time_width = measure(&label, TYPE_META, FontWeight::NORMAL) + 8.;
                let event = if active {
                    {
                        let at = &flow.stages[s.unwrap()].stage;
                        format!("Entered {}", names::stage(&flow.stages, at))
                    }
                } else {
                    "Done".to_owned()
                };
                let tip = format!(
                    "{event} · {}",
                    stamp.with_timezone(&Local).format("%d %b %Y, %H:%M %Z")
                );
                faint(p, label)
                    .flex_none()
                    .id(SharedString::from(format!("time-{id}")))
                    .tooltip(tip_words(tip.clone()).build())
            });
        let mut info = Vec::new();
        if !id
            .strip_prefix(&depot.name)
            .is_some_and(|rest| rest.starts_with('-'))
        {
            info.push(depot.name.clone());
        }
        if !flow.name.is_empty() {
            info.push(names::flow(&flow.name).to_string());
        }
        if !group.is_empty() {
            info.push(group.to_owned());
        }
        let details = info.join(" · ");
        let separator = if group.is_empty() { "·" } else { "/" };
        let tip = if worker.is_empty() {
            details.clone()
        } else {
            format!("{details}  {separator}  {worker}")
        };
        let clipped_details =
            measure(&tip, TYPE_META, FontWeight::NORMAL) + id.len() as f32 * 7.3 + 16.
                > inner_width;
        let identity = bead_identity(id, p, cx)
            .when(!details.is_empty(), |el| {
                el.child(faint(p, "·"))
                    .child(faint(p, details).min_w_0().truncate())
            })
            .when(!worker.is_empty(), |el| {
                el.child(faint(p, separator)).child(
                    faint(p, worker)
                        .text_color(p.text)
                        .font_weight(FontWeight::SEMIBOLD)
                        .max_w(px(inner_width * 0.4))
                        .flex_none()
                        .truncate(),
                )
            })
            .id(SharedString::from(format!("work-info-{id}")))
            .when(clipped_details, |el| {
                el.tooltip(tip_words(tip.clone()).build())
            });
        let full_title = title.clone();
        let weight = match active {
            true => FontWeight::SEMIBOLD,
            false => FontWeight::NORMAL,
        };
        let clipped = measure(title, if active { TYPE_TITLE } else { TYPE_BODY }, weight)
            + time_width
            > inner_width;
        let selected = self.drawer.as_deref() == Some(id);
        let first = row()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(weight)
                    .when(active, |el| el.text_size(rems(TYPE_TITLE)))
                    .child(title.clone())
                    .id(SharedString::from(format!("work-title-{id}")))
                    .when(clipped, |el| {
                        el.tooltip(tip_words(full_title.clone()).build())
                    }),
            )
            .children(time);
        let content = bead_lines(first, identity).when(active, |el| {
            el.child(
                self.work_track(id, &flow.stages, s.unwrap(), None, width - 36., p, w, cx)
                    .mt_2(),
            )
        });
        let key = id.clone();
        let entry = if active {
            row()
                .w_full()
                .px_4()
                .py_3()
                .rounded(px(super::metrics::RADIUS_CARD))
                .border_1()
                .border_color(p.line)
                .bg(p.raised)
                .child(content)
        } else {
            let mark = if kind == Kind::Queued {
                queued_mark(p).into_any_element()
            } else {
                super::ui::outcome_glyph(Outcome::Approved, 14., p.faint).into_any_element()
            };
            compact_bead_row(mark, content, p).h(px(60.))
        };
        let entry = entry
            .id(SharedString::from(format!("work-{id}")))
            .debug_selector({
                let selector = format!("work {id}");
                move || selector
            })
            .when(selected, |el| {
                el.text_color(p.link)
                    .when(active, |el| el.border_color(p.link))
            })
            .when(!board.snapshot, |el| {
                el.hover(move |style| style.bg(p.under_pointer(false)))
                    .active(move |style| style.bg(p.open))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.toggle_bead_sidebar(&key, window, cx)
                    }))
            });
        div()
            .w_full()
            .when(active, |el| el.py_1())
            .child(entry)
            .into_any_element()
    }
    pub(super) fn home_beside(&self, w: &Window) -> bool {
        f32::from(w.viewport_size().width) >= 580. + self.inspector.width
    }
    fn work_width(&self, w: &Window) -> f32 {
        let mut width = f32::from(w.viewport_size().width);
        if self.drawer.is_some() && self.home_beside(w) {
            width -= self.inspector.width;
        }
        metrics::content_width(
            width - metrics::RAIL,
            f32::from(w.rem_size()),
            metrics::WIDE_WIDTH,
        )
    }
    pub(super) fn sync_home_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet() != super::chrome::Sheet::Work {
            return;
        }
        let wide = self.work_width(window) >= 45. * f32::from(window.rem_size());
        let now = chrono::Utc::now();
        if let Some(model) = &mut self.model {
            let effects = model.ask_finished(now);
            self.run(effects, cx);
        }
        let Some(model) = &self.model else {
            return;
        };
        // Pose the local sample on a substantial review once per preview launch.
        if self.dashboard.sample
            && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("work")
            && !self.dashboard.snapshot
            && self.dashboard.depots.is_empty()
            && model.flow_bead("yardr-p3v8").is_some()
            && self.drawer.is_none()
        {
            cx.defer_in(window, |this, w, cx| {
                if this.home_open && this.drawer.is_none() {
                    this.open_bead("yardr-p3v8".to_owned(), w, cx);
                }
            });
        }
        let finished = model.finished().done(model.depots(), now);
        self.dashboard.sync(model.depots(), finished, wide);
        let mut names: Vec<_> = model.depots().iter().map(|d| d.name.clone()).collect();
        names.sort_unstable();
        let searchable = names.len() > SEARCH_AT;
        names.insert(0, ALL_DEPOTS.to_owned());
        let items = names
            .into_iter()
            .map(|name| Choice::new(name.clone(), name.clone(), format!("home depot {name}")))
            .collect();
        let make = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                searchable,
                |this, value, window, cx| {
                    this.dashboard.filter = if value == ALL_DEPOTS {
                        String::new()
                    } else {
                        value.to_owned()
                    };
                    this.dashboard.rows[0].clear();
                    this.drawer = None;
                    this.bead_full = false;
                    window.focus(&this.focus, cx);
                    cx.notify();
                },
                window,
                cx,
            )
        };
        let mut picker = self
            .home_picker
            .take()
            .unwrap_or_else(|| make(searchable, window, cx));
        let selected = if self.dashboard.filter.is_empty() {
            ALL_DEPOTS
        } else {
            &self.dashboard.filter
        };
        picker.sync(items, selected, make, window, cx);
        self.home_picker = Some(picker);
    }
    fn work_list(
        &self,
        column: usize,
        width: f32,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        gpui::list(
            self.dashboard.columns[column].clone(),
            cx.processor(move |this, index: usize, w, cx| {
                let item = this.dashboard.rows[column][index];
                this.work_row(item, width, p, w, cx)
            }),
        )
        .size_full()
    }
    pub(super) fn home_page(&self, p: Palette, w: &Window, cx: &mut Context<Self>) -> Div {
        let area = self.work_width(w);
        let wide = self.dashboard.wide;
        let rem = f32::from(w.rem_size());
        let recent_width = (area / 3.).max(282.);
        let width = if wide {
            area - recent_width - rem * 1.5
        } else {
            area
        };
        // Narrower beside the sidebar, so that the page's name stays whole.
        let filters = div()
            .w(rems(match area < 32. * rem {
                true => 9.,
                false => 12.,
            }))
            .flex_none()
            .when_some(self.home_picker.as_ref(), |el, picker| {
                el.child(kit_select(picker).placeholder(ALL_DEPOTS))
            });
        let reset = self.dashboard.advanced.is_some();
        let demo = RUNS
            .iter()
            .zip(ACTIVE)
            .find(|(_, item)| {
                self.dashboard.filter.is_empty() || DEPOTS[item.0] == self.dashboard.filter
            })
            .map(|(run, _)| run.id);
        let mut header = pane_head("work", "Work", p).side(super::metrics::LINES_SIDE);
        if let Some(yard) = self.yard_lead(p, cx) {
            header = header.lead(yard);
        }
        header = header.after(filters);
        let sample = self.dashboard.sample;
        if sample {
            header = header.trail(faint(
                p,
                match self.dashboard.snapshot {
                    true => "Read-only preview",
                    false => "Sample data",
                },
            ));
        }
        if let Some(id) = demo.filter(|_| sample && !self.dashboard.snapshot && area >= 32. * rem) {
            let label = match reset {
                true => "Reset Sample",
                false => "Preview Transition",
            };
            header = header.trail(
                super::ui::kit_link("work-preview".to_owned(), label).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.dashboard.advanced = (!reset).then(|| id.to_owned());
                        let data = fixtures(this.dashboard.advanced.as_deref());
                        let flows = serde_json::from_value(data["result"].clone()).unwrap();
                        this.change(cx, |model| model.flows(flows));
                    },
                )),
            );
        }
        let body = div()
            .flex()
            .gap_6()
            .w(px(area))
            .h_full()
            .pt_3()
            .child(
                col()
                    .h_full()
                    .flex_1()
                    .child(self.work_list(0, width, p, cx)),
            )
            .when(wide, |el| {
                el.child(
                    col()
                        .h_full()
                        .w(px(recent_width))
                        .flex_none()
                        .child(self.work_list(1, recent_width, p, cx)),
                )
            });
        col()
            .debug_selector(|| "work page".to_string())
            .h_full()
            .flex_1()
            .text_size(rems(TYPE_BODY))
            .debug_selector(|| "work page".to_string())
            .child(header)
            .children(self.lead_status(p, cx))
            .child(div().flex().justify_center().min_h_0().flex_1().child(body))
    }
}

#[cfg(all(unix, debug_assertions))]
const REVIEW_DESCRIPTION: &str = r#"Reconnect to running sessions after the yard restarts. Keep each session with its original worker and make sure the same task never starts twice.

## What goes wrong

A restart clears the yard’s in-memory list of sessions. A worker can still be running when the scheduler looks for the next bead. If the scheduler sees an empty seat, it may dispatch the same bead a second time.

## Acceptance criteria

- Restore each live session with its existing ID, worker and group.
- Keep in-flight work visible while a worker reconnects.
- Release a seat only after confirming that its worker has stopped.
- Leave paused groups and manual decisions unchanged.

## Recovery order

Read the last saved session list before the first dispatch. Pair each record with the worker that still owns it. If a worker is temporarily unreachable, show that uncertainty and retry on the next check.

```rust
let saved = store.sessions()?;
let live = workers.list()?;
let plan = reconcile(saved, live);
apply(plan)?;
```

The second pass should produce the same result as the first. A worker that checks in twice must still occupy a single seat.

## How to verify

1. Start two tasks in the same group and record their session IDs.
2. Restart the yard while both tasks are running.
3. Confirm that the original workers resume and the queue stays in order.
4. Stop one worker and check that exactly one seat becomes available.

Repeat with the worker list unavailable for the first check. Neither task should be reassigned until ownership is known."#;
#[cfg(all(unix, debug_assertions))]
const REVIEW_NOTES: &[(i64, &str, &str)] = &[
    (
        192,
        "Mira",
        "I can reproduce this with two workers in the same group. The second session appears just after the yard comes back up.",
    ),
    (
        164,
        "Kit",
        "Added a restart case with both workers still running.",
    ),
    (
        141,
        "Mira",
        "The scheduler gets the first empty list before either worker checks in. I moved the initial dispatch behind the recovery pass.",
    ),
    (
        128,
        "Bea",
        "Please keep the original session ID. The session screen and the activity history both use it.",
    ),
    (
        100,
        "Mira",
        "The stored ID now wins when a worker reconnects. I also kept the existing group assignment so the recovered task still counts against the original limit.",
    ),
    (
        76,
        "Kit",
        "The two-worker case passes. I’m checking what happens if only one worker responds.",
    ),
    (
        62,
        "Kit",
        "One case still fails. An unreachable worker looks identical to a stopped worker on the first check. The scheduler releases its seat and another worker picks up the same task.\n\nI’ve added a test that withholds the worker list until the second check and then returns both original sessions.",
    ),
    (
        45,
        "Mira",
        "Added a separate state for a worker whose status is unknown. Its seat stays reserved until the next check.",
    ),
    (
        32,
        "Kit",
        "All restart tests pass locally. The late worker keeps its original ID and the queue advances once when it stops.",
    ),
    (
        21,
        "Mira",
        "Ready for review. The change is confined to session recovery and the first dispatch after startup.",
    ),
    (
        12,
        "Theo",
        "Started reviewing the recovery order and the new regression tests.",
    ),
    (
        9,
        "Theo",
        "The restart path looks good. Both workers keep their seats and the original session IDs survive a second recovery pass. I still want to check one ordering issue before approving this.\n\n## Remaining check\n\nIf a worker reconnects between reading the saved sessions and listing live workers, the second pass must treat both records as the same session.\n\n```rust\nassert_eq!(active.len(), 2);\nassert_eq!(available_seats, 0);\n```\n\nI’ll repeat the test with a delayed response and compare the two session lists.",
    ),
    (
        5,
        "Kit",
        "Verified the paused group too. No new work started after the restart.",
    ),
    (
        2,
        "Theo",
        "The delayed reconnect passes with two live workers. I’m now checking the last case, where one worker finishes while the yard is still restoring the other session. The original worker should release exactly one seat and the next queued bead should start once.\n\nThe test records the session IDs before and after the restart and compares both lists before dispatch resumes.",
    ),
];
