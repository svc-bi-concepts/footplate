//! How a flow the yard keeps stands to the depot's repository, and the ways
//! between the two, as plain functions: what the line under the flow's name
//! says of it (`repo_gap`), what going back to the repository or to the
//! depot's own flow does (`GoBack`), and which files of the repository read
//! otherwise than the yard's flow, with the text each would get
//! (`RepoFileGap`, `flow_file_over`). `src/window/build/repo.rs` draws them.

use crate::api::{FlowSave, Line, LineFlow, LineOutcome, LineStage, StageRole};
use crate::line_draft::{Part, flow_words, place_words};
use crate::model::{
    STAGE_FILE_NONE, StageSource, build_names, letters, line_breaks, line_flow_file,
    line_flow_text, line_stage_source, one_line,
};

/// How a flow the yard holds stands to the depot's repository, where the two
/// are not the same: what the quiet line in Build's head says of it, and which
/// buttons that line has. It is a normal state, which can stay for good.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RepoGap {
    /// The repository has no file for the flow.
    pub alone: bool,
    /// The depot is a plain folder, to which `DepotFile` commits nothing.
    pub folder: bool,
    pub back: Option<GoBack>,
}

/// The way back from a flow of the yard's: to the depot's repository, for
/// every flow with a file there, or, for a bead type's flow that only the
/// yard has, to the depot's own flow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GoBack {
    Take,
    Follow,
}

/// The gap between `flow` and the repository of `line`'s depot. None for a
/// flow that follows its file or reads as it does.
pub fn repo_gap(line: &Line, flow: &LineFlow) -> Option<RepoGap> {
    if !held_by_yard(flow) || flow.shadows.is_some() && !flow.differs_from_repo {
        return None;
    }
    let alone = flow.shadows.is_none();
    let own = line.flows.iter().find(|flow| flow.flow_type.is_empty());
    let back = match alone {
        // The yard goes back for the whole depot or not at all: its own flow
        // needs a file there too, or it would stay in front of this one.
        false => own
            .is_none_or(|own| own.shadows.is_some() || !held_by_yard(own))
            .then_some(GoBack::Take),
        true => (own.is_some() && !flow.flow_type.is_empty()).then_some(GoBack::Follow),
    };
    Some(RepoGap {
        alone,
        folder: line.kind == "dir",
        back,
    })
}

/// Whether the yard holds the flow, and the depot's repository does not.
pub fn held_by_yard(flow: &LineFlow) -> bool {
    matches!(
        line_stage_source(flow),
        StageSource::Store | StageSource::Pack(_)
    )
}

impl RepoGap {
    pub fn words(&self) -> &'static str {
        match (self.alone, self.folder) {
            (true, _) => "Only in the yard",
            (false, true) => "Differs from the directory",
            (false, false) => "Differs from the repository",
        }
    }
}

impl GoBack {
    /// What its button says.
    pub fn label(self, depot: &str, folder: bool) -> String {
        match (self, folder) {
            (GoBack::Take, true) => "Take the Directory’s".to_string(),
            (GoBack::Take, false) => "Take the Repository’s".to_string(),
            (GoBack::Follow, _) => format!("Follow {depot}’s Own Flow"),
        }
    }

    /// The call that goes back from the flow of the bead type `kind`: with
    /// neither a flow nor a text, and for Take with no type, so that it is
    /// held to the depot's own flow as it was read.
    pub fn save(self, line: &Line, kind: &str) -> FlowSave {
        let bead_type = match self {
            GoBack::Take => "",
            GoBack::Follow => kind,
        };
        let read = line.flows.iter().find(|flow| flow.flow_type == bead_type);
        FlowSave {
            depot: line.depot.clone(),
            bead_type: bead_type.to_string(),
            read: read.map_or(STAGE_FILE_NONE.to_string(), |flow| flow.digest.clone()),
            ..FlowSave::default()
        }
    }

    /// Whether `line`, read again, shows that the call for the type `kind`
    /// went.
    pub fn went(self, line: &Line, kind: &str) -> bool {
        match self {
            GoBack::Take => !line
                .flows
                .iter()
                .any(|flow| flow.shadows.is_some() && held_by_yard(flow)),
            GoBack::Follow => !line.flows.iter().any(|flow| flow.flow_type == kind),
        }
    }

    /// What it does, said before it is pressed: who follows what, which types
    /// keep a flow of their own, and what becomes of the yard's edits.
    pub fn says(self, line: &Line, kind: &str) -> Vec<String> {
        let depot = &line.depot;
        let what = match line.kind == "dir" {
            true => "directory",
            false => "repository",
        };
        match self {
            GoBack::Take => {
                let mut says = vec![format!(
                    "Every flow of {depot} that has a file in its {what} follows that file again."
                )];
                let keep: Vec<&str> = line
                    .flows
                    .iter()
                    .filter(|flow| !flow.flow_type.is_empty())
                    .filter(|flow| held_by_yard(flow) && flow.shadows.is_none())
                    .map(|flow| flow.flow_type.as_str())
                    .collect();
                match keep.as_slice() {
                    [] => {}
                    [one] => says.push(format!(
                        "{one} beads keep their flow, which only the yard has."
                    )),
                    all => says.push(format!(
                        "{} beads keep their flows, which only the yard has.",
                        build_names(all)
                    )),
                }
                says.push(
                    "The changes made in the yard stay there, unused, until the next one writes over them."
                        .to_string(),
                );
                says
            }
            GoBack::Follow => vec![
                format!(
                    "{} follow {depot}’s own flow again.",
                    place_words(depot, kind)
                ),
                "Their flow stays in the yard, unused.".to_string(),
            ],
        }
    }

    /// What stands under the flow once it went.
    pub fn done(self, depot: &str, kind: &str, folder: bool) -> String {
        match self {
            GoBack::Take if folder => format!("{depot} follows its directory again."),
            GoBack::Take => format!("{depot} follows its repository again."),
            GoBack::Follow => {
                format!(
                    "{} follow {depot}’s own flow now.",
                    place_words(depot, kind)
                )
            }
        }
    }
}

/// The file that holds every flow of a depot that has a line of its own in
/// its repository. The yard reads no `.flow` file beside it.
pub const REPO_LINE_FILE: &str = ".yardr/line.yaml";

/// Where a flow of the yard's stands in the depot's repository, or would.
#[derive(Clone, Debug, PartialEq)]
pub struct RepoPlace {
    /// The flow's file, or the `line.yaml` it is an entry of.
    pub file: String,
    /// The folder of its stage texts.
    pub texts: String,
    /// The entry it is in the `line.yaml`, or would be.
    pub entry: String,
}

impl RepoPlace {
    /// Of the file `flow` stands in front of; of a flow that has none, by its
    /// bead type and never by the yard's name for it.
    pub fn of(flow: &LineFlow) -> Self {
        let kind = &flow.flow_type;
        let entry = match kind.is_empty() {
            true => "default".to_string(),
            false => kind.clone(),
        };
        let file = match (&flow.shadows, kind.is_empty()) {
            (Some(shadow), _) => shadow.file.clone(),
            (None, true) => line_flow_file("default"),
            (None, false) => line_flow_file(&format!("type/{kind}")),
        };
        if let Some(rest) = file.strip_prefix(REPO_LINE_FILE) {
            let entry = rest.strip_prefix('#').map_or(entry, str::to_string);
            return RepoPlace {
                file: REPO_LINE_FILE.to_string(),
                texts: format!(".yardr/flows/{entry}"),
                entry,
            };
        }
        let texts = file.strip_suffix(".flow").unwrap_or(&file).to_string();
        RepoPlace { file, texts, entry }
    }

    pub fn text_file(&self, stage: &str) -> String {
        format!("{}/{stage}.md", self.texts)
    }
}

/// Whether the flow says who works one of its stages, and how many at once: a
/// `.flow` file has no words for that.
pub fn says_who_works(flow: &LineFlow) -> bool {
    let nothing = StageRole::default();
    (flow.stages.iter()).any(|stage| stage.role.as_ref().is_some_and(|role| *role != nothing))
}

/// The stages of a flow file as the yard reads it: in the order its lines
/// name them, with its comments and spacing gone. None where it is no flow in
/// that format; one written in JSON is none too, and is written anew.
pub fn flow_file_stages(text: &str) -> Option<Vec<LineStage>> {
    fn at<'a>(stages: &'a mut Vec<LineStage>, name: &str) -> &'a mut LineStage {
        let place = stages.iter().position(|stage| stage.stage == name);
        let place = place.unwrap_or_else(|| {
            stages.push(LineStage {
                stage: name.to_string(),
                ..LineStage::default()
            });
            stages.len() - 1
        });
        &mut stages[place]
    }
    let mut stages: Vec<LineStage> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((from, to)) = line.split_once("->") else {
            let ["terminal"] = line.split_whitespace().skip(1).collect::<Vec<_>>()[..] else {
                return None;
            };
            at(&mut stages, line.split_whitespace().next()?).terminal = true;
            continue;
        };
        let from = from.trim();
        if from.is_empty() || from.contains(char::is_whitespace) {
            return None;
        }
        at(&mut stages, from);
        for edge in to.split('|') {
            let words: Vec<&str> = edge.split_whitespace().collect();
            let (to, outcome, then) = match words[..] {
                [to] => (to, None, None),
                [to, "on", name] => (to, Some((name, None)), None),
                [to, "on", name, "max", max, "then", then] => {
                    (to, Some((name, Some(max.parse().ok()?))), Some(then))
                }
                _ => return None,
            };
            for next in [Some(to), then].into_iter().flatten() {
                at(&mut stages, next);
                let leads = &mut at(&mut stages, from).next;
                if !leads.iter().any(|to| to == next) {
                    leads.push(next.to_string());
                }
            }
            if let Some((name, max)) = outcome {
                at(&mut stages, from).outcomes.push(LineOutcome {
                    name: name.to_string(),
                    to: to.to_string(),
                    max,
                    then_stage: then.unwrap_or_default().to_string(),
                });
            }
        }
    }
    (!stages.is_empty()).then_some(stages)
}

/// Whether the flow file `text` has the stages and moves of `stages`, however
/// it writes them.
pub fn flow_file_reads_as(text: &str, stages: &[LineStage]) -> bool {
    flow_file_stages(text).is_some_and(|read| line_flow_text(&read) == line_flow_text(stages))
}

/// The flow file `text` with the moves of `stages` in place of its own, under
/// the comments that stand above its first stage. A comment between the
/// stages is lost, which the difference shows before the commit.
pub fn flow_file_over(text: &str, stages: &[LineStage]) -> String {
    let text = line_breaks(text);
    let mut file: String = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty() || line.trim_start().starts_with('#'))
        .collect();
    if !file.is_empty() && !file.ends_with('\n') {
        file.push('\n');
    }
    file.push_str(&line_flow_text(stages));
    file
}

/// One file of the repository that reads other than the yard's flow, as the
/// list under Apply names it.
#[derive(Clone, Debug, PartialEq)]
pub struct RepoFileGap {
    pub path: String,
    /// The stage whose text it is; empty for the flow's own file.
    pub stage: String,
    /// The change counted, or that the file is new.
    pub words: String,
}

impl RepoFileGap {
    /// Of the file at `path`, which reads `over`, or is not there. None where
    /// it reads as `proposed` does.
    pub fn of(path: &str, stage: &str, over: Option<&str>, proposed: &str) -> Option<Self> {
        let words = match over {
            Some(over) if line_breaks(over) == line_breaks(proposed) => return None,
            None if proposed.is_empty() => return None,
            Some(over) => Part::of(String::new(), over, proposed).words,
            None => "New file".to_string(),
        };
        Some(RepoFileGap {
            path: path.to_string(),
            stage: stage.to_string(),
            words,
        })
    }

    pub fn title(&self) -> String {
        match self.stage.is_empty() {
            true => "Flow file".to_string(),
            false => format!("Instructions of {}", self.stage),
        }
    }
}

/// Why no file is listed under Apply though the yard says that the two
/// differ.
pub fn no_file_differs(flow: &LineFlow) -> &'static str {
    match flow.flow_type.is_empty() {
        true => {
            "No file of this flow differs. The repository has a flow for a bead type that follows this one in the yard, the yard has its stages in another order, or it has not read the last commit yet."
        }
        false => {
            "No file of this flow differs. The yard has its stages in another order, or has not read the last commit yet."
        }
    }
}

/// The bead that has a builder write `flow` into the repository's
/// `line.yaml`: its title and body. `has_line` is whether that file is there.
pub fn repo_line_bead(depot: &str, flow: &LineFlow, has_line: bool) -> (String, String) {
    let depot_name = depot;
    let at = RepoPlace::of(flow);
    let entry_name = at.entry.as_str();
    let stands = flow.shadows.is_some() && at.file == REPO_LINE_FILE;
    let depot = markdown_code_span(depot_name);
    let flow_name = markdown_code_span(&flow.name);
    let place = match flow.flow_type.as_str() {
        "" => format!("depot {depot}"),
        kind => format!("{} beads in depot {depot}", markdown_code_span(kind),),
    };
    let export = markdown_code_span(&format!(
        "yardr line export --depot {depot_name} <new directory>"
    ));
    let entry = markdown_code_span(entry_name);
    let stage_folder = markdown_code_span(&format!(".yardr/flows/{}/", at.entry));
    let mut body = format!(
        "Write the yard's flow {flow_name}, which governs {place}, into the repository of {depot} in a reviewed commit. The yard's flow goes on governing: change nothing in the yard.\n\nStart from {export}. It writes the flows that govern {depot}, with their stage texts and who works each stage."
    );
    body.push_str(&match has_line {
        true => format!(
            "\n\nThe repository has `{REPO_LINE_FILE}`, and the yard reads no `.flow` file beside one."
        ),
        false => format!(
            "\n\nThe flow says who works its stages, and a `.flow` file has no words for a role, `max`, `pace` or `for`. So it has to stand in `{REPO_LINE_FILE}`, which the repository does not have yet. The yard reads no `.flow` file beside one: make an entry there for every flow the repository has under `.yardr/flows` too."
        ),
    });
    let kind = match flow.flow_type.as_str() {
        "" => "with no `type`".to_string(),
        kind => format!("with {}", markdown_code_span(&format!("type: {kind}"))),
    };
    body.push_str(&match stands {
        true => format!(
            " Change its entry under `flows` called {entry}, and its stage texts in {stage_folder}. Keep the comments and what else the file says."
        ),
        false => format!(
            " Add an entry under `flows` called {entry}, {kind}, and its stage texts in {stage_folder}."
        ),
    });
    if flow.name != entry_name {
        body.push_str(&format!(
            "\n\nThe export calls the entry by the yard's name for it, {flow_name}. Call it {entry}: applying a line refuses a flow with the name of one in the store."
        ));
    }
    let title_place = match flow.flow_type.as_str() {
        "" => format!("depot {depot}"),
        kind => format!("{} beads in depot {depot}", markdown_code_span(kind)),
    };
    (
        format!("Write the flow of {title_place} to the repository"),
        body,
    )
}

/// One yard supplied identifier in a Markdown code span. The fence is longer
/// than any run in the value, and its text stays on one line with direction
/// marks removed before it is put into a bead's instructions.
pub(crate) fn markdown_code_span(text: &str) -> String {
    let text = one_line(&letters(text));
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let padded = text.starts_with('`')
        || text.ends_with('`')
        || (text.starts_with(' ') && text.ends_with(' '));
    let padding = if padded { " " } else { "" };
    format!("{fence}{padding}{text}{padding}{fence}")
}

/// What going back changes of one flow of the yard's, `now`, as the window
/// shows it before the press: the stages and moves, and each text of a stage
/// that reads otherwise in `to`. A text the flow leaves behind with a stage is
/// in the stages' own lines.
pub fn go_back_parts(depot: &str, now: &LineFlow, to: &[LineStage]) -> Vec<Part> {
    let place = place_words(depot, &now.flow_type);
    let mut parts = Vec::new();
    let (over, back) = (flow_words(&now.stages), flow_words(to));
    if over != back {
        parts.push(Part::of(format!("Stages of {place}"), &over, &back));
    }
    let text = |stages: &[LineStage], name: &str| {
        let stage = stages.iter().find(|stage| stage.stage == name)?;
        Some(line_breaks(&stage.stage_file.as_ref()?.text))
    };
    for stage in to {
        let name = &stage.stage;
        let (over, back) = (
            text(&now.stages, name).unwrap_or_default(),
            text(to, name).unwrap_or_default(),
        );
        if over != back {
            let title = format!("Instructions of {name}, {place}");
            parts.push(Part::of(title, &over, &back));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api;

    /// A flow of the yard's with the stages of the flow file `text`.
    fn gap_flow(name: &str, kind: &str, text: &str) -> LineFlow {
        LineFlow {
            name: name.into(),
            flow_type: kind.into(),
            source: "store".into(),
            digest: format!("{name}-1"),
            stages: flow_file_stages(text).unwrap(),
            ..LineFlow::default()
        }
    }

    fn in_front(mut flow: LineFlow, file: &str) -> LineFlow {
        flow.shadows = Some(api::LineShadow {
            file: file.into(),
            source: "repo@abcdef0".into(),
            ..api::LineShadow::default()
        });
        flow.differs_from_repo = true;
        flow
    }

    #[test]
    fn a_flow_file_reads_as_its_moves_and_keeps_the_comments_above_them() {
        let text = "# Ours.\n\n  # Ask.\nnew->a on done|new on again max 3 then b\n# mid\na -> b\nb terminal\n";
        let stages = flow_file_stages(text).unwrap();
        let names: Vec<&str> = stages.iter().map(|stage| stage.stage.as_str()).collect();
        assert_eq!(names, ["new", "a", "b"]);
        assert!(stages[2].terminal);
        assert_eq!(stages[0].next, ["a", "new", "b"]);
        // Spacing and comments are no difference; a move is.
        assert!(flow_file_reads_as(text, &stages));
        assert!(!flow_file_reads_as("new -> a\na terminal\n", &stages));
        let over = flow_file_over(text, &stages);
        assert!(over.starts_with("# Ours.\n\n  # Ask.\nnew -> "), "{over}");
        assert!(!over.contains("# mid"), "{over}");
        assert!(flow_file_reads_as(&over, &stages));
        // A stage with no way on and no mark of an end stands where a move
        // leads to it, and nowhere else.
        let ends = flow_file_stages("new -> a\n").unwrap();
        assert_eq!(flow_file_over("# Ours.\n", &ends), "# Ours.\nnew -> a\n");
        // A file that is not there, one of comments alone, and one in JSON.
        assert_eq!(flow_file_over("", &stages), line_flow_text(&stages));
        assert!(flow_file_over("# Ours.", &stages).starts_with("# Ours.\nnew -> "));
        for text in [
            "",
            "# Ours.\n",
            "{\"new\": [\"a\"]}",
            "new a\n",
            "new -> a at b\n",
        ] {
            assert_eq!(flow_file_stages(text), None, "{text}");
            assert!(!flow_file_reads_as(text, &stages), "{text}");
        }
    }

    #[test]
    fn a_flow_that_is_not_the_repository_s_says_so_with_the_ways_that_are_open() {
        let own = gap_flow("default", "", "new -> done\ndone terminal\n");
        let bug = gap_flow("web.bug", "bug", "new -> done\ndone terminal\n");
        let (own_file, bug_file) = (".yardr/flows/default.flow", ".yardr/flows/type/bug.flow");
        let gap = |flows: &[LineFlow], at: usize| {
            let line = Line {
                depot: "web".into(),
                kind: "git".into(),
                flows: flows.to_vec(),
                ..Line::default()
            };
            repo_gap(&line, &line.flows[at]).map(|gap| (gap.words(), gap.back))
        };
        let (differs, alone) = ("Differs from the repository", "Only in the yard");
        let both = [
            in_front(own.clone(), own_file),
            in_front(bug.clone(), bug_file),
        ];
        assert_eq!(gap(&both, 0), Some((differs, Some(GoBack::Take))));
        assert_eq!(gap(&both, 1), Some((differs, Some(GoBack::Take))));
        // A type's flow has a file, and the depot's own has none.
        let one = [own.clone(), in_front(bug.clone(), bug_file)];
        assert_eq!(gap(&one, 0), Some((alone, None)));
        assert_eq!(gap(&one, 1), Some((differs, None)));
        let other = [in_front(own, own_file), bug.clone()];
        assert_eq!(gap(&other, 1), Some((alone, Some(GoBack::Follow))));
        let mut alike = both.clone();
        alike[0].differs_from_repo = false;
        assert_eq!(gap(&alike, 0), None);
        let mut follows = bug;
        follows.source = "repo@abcdef0".into();
        assert_eq!(gap(&[follows], 0), None);
    }

    #[test]
    fn a_flow_s_files_are_named_by_its_type_and_not_by_the_yard_s_name() {
        let text = "new -> done\ndone terminal\n";
        let place = |flow: &LineFlow| {
            let at = RepoPlace::of(flow);
            (at.file.clone(), at.text_file("new"), at.entry)
        };
        let is = |file: &str, text: &str, entry: &str| (file.into(), text.into(), entry.into());
        let (own, bug) = (
            gap_flow("web.default", "", text),
            gap_flow("web.bug", "bug", text),
        );
        assert_eq!(
            place(&own),
            is(
                ".yardr/flows/default.flow",
                ".yardr/flows/default/new.md",
                "default"
            )
        );
        assert_eq!(
            place(&bug),
            is(
                ".yardr/flows/type/bug.flow",
                ".yardr/flows/type/bug/new.md",
                "bug"
            )
        );
        // The file it stands in front of has the say, as an entry has.
        assert_eq!(
            place(&in_front(own, ".yardr/flows/web.flow")),
            is(
                ".yardr/flows/web.flow",
                ".yardr/flows/web/new.md",
                "default"
            )
        );
        assert_eq!(
            place(&in_front(bug, ".yardr/line.yaml#fix")),
            is(REPO_LINE_FILE, ".yardr/flows/fix/new.md", "fix")
        );
    }

    #[test]
    fn a_flow_bead_keeps_yard_names_as_markdown_data() {
        let flow = LineFlow {
            name: "memo` [click](https://example.test)\nnext".into(),
            flow_type: "mem`o".into(),
            stages: vec![api::LineStage {
                stage: "review".into(),
                role: Some(api::StageRole {
                    role: "builder".into(),
                    ..api::StageRole::default()
                }),
                ..api::LineStage::default()
            }],
            shadows: Some(api::LineShadow {
                file: ".yardr/flows/type/mem`o.flow".into(),
                ..api::LineShadow::default()
            }),
            ..LineFlow::default()
        };
        let (title, body) = repo_line_bead("yard`r", &flow, false);
        assert!(!title.contains('\n'), "{title}");
        assert!(title.contains(&markdown_code_span("mem`o")), "{title}");
        assert!(title.contains(&markdown_code_span("yard`r")), "{title}");
        assert!(body.contains(&markdown_code_span(&flow.name)), "{body}");
        assert!(body.contains(&markdown_code_span("type: mem`o")), "{body}");
        assert!(
            body.contains(&markdown_code_span(".yardr/flows/mem`o/")),
            "{body}"
        );
        assert!(
            body.contains(&markdown_code_span(
                "yardr line export --depot yard`r <new directory>"
            )),
            "{body}"
        );
        assert!(!body.contains("memo` [click](https://example.test)\nnext"));
    }
}
