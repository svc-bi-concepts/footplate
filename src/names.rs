//! The names a person reads in place of a stage's and a flow's id: one table
//! for each, and the rules that need the whole line. Display alone: what is
//! typed, copied, sent or named in a selector keeps the id, and so does all of
//! Build. A name no table has is shown as it is.

use crate::api::{FlowDepot, FlowStage};

/// What a stage is called wherever it stands. The three that go by their line
/// (`new`, `approved`, `land`) are [`by_line`]'s.
const STAGES: &[(&str, &str)] = &[
    ("backlog", "Backlog"),
    ("intake", "Backlog"),
    ("open", "Build"),
    ("make", "Build"),
    ("review", "Review"),
    ("review-security", "Security Review"),
    ("clear", "Approve"),
    ("in-pr", "Approve"),
    ("pick", "Approve"),
    ("merge", "Resolve Conflict"),
    ("decide", "Question"),
    ("push", "Hand Back"),
    ("returned", "Handed Back"),
    ("merged", "Done"),
    ("closed", "Done"),
];

const FLOWS: &[(&str, &str)] = &[
    ("starter.default", "Code Change"),
    ("starter.train", "Large Code Change"),
    ("footplate.intake", "Work for Another Yard"),
    ("footplate.short", "Footplate Change"),
    ("it-ship", "Code Change with Release"),
    ("dir.default", "Document Change"),
    ("dir.train", "Large Document Change"),
    ("prospect.deliverable", "Client Deliverable"),
    ("incident", "Incident"),
    ("home", "Home Tasks"),
];

fn found(table: &[(&str, &'static str)], id: &str) -> Option<&'static str> {
    (table.iter()).find_map(|(of, name)| (*of == id).then_some(*name))
}

/// What a flow is called.
pub fn flow(id: &str) -> &str {
    found(FLOWS, id).unwrap_or(id)
}

/// What the stage at `at` of a line is called, before another of the line is
/// looked at. `new` is a build only where a group that is no person's works it
/// and a review comes after it; what is approved is merged by a script, and
/// waits for a person's approval where one works the stage.
pub fn by_line(stages: &[FlowStage], at: usize) -> &str {
    let stage = &stages[at];
    let id = stage.stage.as_str();
    match id {
        "new" => {
            let reviewed = (stages[at + 1..].iter())
                .any(|after| matches!(after.stage.as_str(), "review" | "review-security"));
            match !stage.human && !stage.group.is_empty() && reviewed {
                true => "Build",
                false => id,
            }
        }
        "approved" | "land" => match stage.human {
            true => "Approve",
            false => "Merge",
        },
        _ => alone(id),
    }
}

/// What a stage is called where its line is not known, as one of another yard:
/// the id where the name goes by the line.
pub fn alone(id: &str) -> &str {
    found(STAGES, id).unwrap_or(id)
}

/// `name` for `id`, with the id beside it where one of `others` that is
/// another stage has the same name.
fn told_apart<'a>(
    id: &str,
    name: &str,
    others: impl Iterator<Item = (&'a str, &'a str)>,
) -> String {
    let mut others = others;
    match name != id && others.any(|(other, same)| other != id && same == name) {
        true => format!("{name} ({id})"),
        false => name.to_string(),
    }
}

/// What the stage `id` of the line `stages` is called. One the line does not
/// have is called as one of no known line.
pub fn stage(stages: &[FlowStage], id: &str) -> String {
    let Some(at) = stages.iter().position(|stage| stage.stage == id) else {
        return alone(id).to_string();
    };
    let others = (0..stages.len()).map(|n| (stages[n].stage.as_str(), by_line(stages, n)));
    told_apart(id, by_line(stages, at), others)
}

/// What each of `ids` is called where they are listed for the whole yard, as
/// the yard-wide routes are: by a name that every line with the stage gives
/// it, else by the id.
pub fn wide(depots: &[FlowDepot], ids: &[&str]) -> Vec<String> {
    let name = |id: &str| -> String {
        let mut named = (depots.iter().flat_map(|depot| &depot.flows)).filter_map(|flow| {
            let at = flow.stages.iter().position(|stage| stage.stage == id)?;
            Some(by_line(&flow.stages, at))
        });
        match named.next() {
            None => alone(id).to_string(),
            Some(first) => match named.all(|other| other == first) {
                true => first.to_string(),
                false => id.to_string(),
            },
        }
    };
    let names: Vec<String> = ids.iter().map(|id| name(id)).collect();
    (ids.iter().zip(&names))
        .map(|(id, name)| {
            let others = ids.iter().copied().zip(names.iter().map(String::as_str));
            told_apart(id, name, others)
        })
        .collect()
}

/// The id as the pointer is told it, where what is `shown` is another name.
pub fn real(shown: &str, id: &str) -> Option<String> {
    (shown != id).then(|| format!("In yardr: {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Flow;

    /// A line of `<id>`, `<id>*` for a person's stage and `<id>!` for one that
    /// no route takes.
    fn line(ids: &str) -> Vec<FlowStage> {
        (ids.split(' '))
            .map(|word| FlowStage {
                stage: word.trim_end_matches(['*', '!']).to_string(),
                human: word.ends_with('*'),
                group: match word.ends_with('!') {
                    true => String::new(),
                    false => "builders".to_string(),
                },
                ..FlowStage::default()
            })
            .collect()
    }

    fn names(ids: &str) -> Vec<String> {
        let line = line(ids);
        (line.iter()).map(|of| stage(&line, &of.stage)).collect()
    }

    #[test]
    fn every_stage_of_the_table_has_its_name_and_an_unknown_one_its_id() {
        for (id, name) in [
            ("backlog", "Backlog"),
            ("intake", "Backlog"),
            ("open", "Build"),
            ("make", "Build"),
            ("review", "Review"),
            ("review-security", "Security Review"),
            ("clear", "Approve"),
            ("in-pr", "Approve"),
            ("pick", "Approve"),
            ("approved", "Merge"),
            ("land", "Merge"),
            ("merge", "Resolve Conflict"),
            ("decide", "Question"),
            ("push", "Hand Back"),
            ("returned", "Handed Back"),
            ("merged", "Done"),
            ("closed", "Done"),
            ("triage-2", "triage-2"),
        ] {
            assert_eq!(stage(&line(id), id), name, "{id}");
        }
        assert_eq!(stage(&line("new"), "gone"), "gone");
    }

    #[test]
    fn every_flow_of_the_table_has_its_name_and_an_unknown_one_its_id() {
        for (id, name) in [
            ("starter.default", "Code Change"),
            ("starter.train", "Large Code Change"),
            ("footplate.intake", "Work for Another Yard"),
            ("footplate.short", "Footplate Change"),
            ("it-ship", "Code Change with Release"),
            ("dir.default", "Document Change"),
            ("dir.train", "Large Document Change"),
            ("prospect.deliverable", "Client Deliverable"),
            ("incident", "Incident"),
            ("home", "Home Tasks"),
            ("default", "default"),
            ("Starter.default", "Starter.default"),
        ] {
            assert_eq!(flow(id), name);
        }
    }

    /// `new` is a build where agents or scripts have it and a review follows.
    #[test]
    fn new_is_a_build_only_by_what_its_line_says() {
        assert_eq!(names("new review")[0], "Build");
        assert_eq!(names("backlog new check review-security")[1], "Build");
        // A person's, one nobody works, and one with no review after it.
        assert_eq!(names("new* review")[0], "new");
        assert_eq!(names("new! review")[0], "new");
        assert_eq!(names("new merged")[0], "new");
        assert_eq!(names("review new")[1], "new");
        assert_eq!(alone("new"), "new");
    }

    #[test]
    fn a_person_s_approved_is_an_approval_and_a_script_s_a_merge() {
        assert_eq!(names("review approved")[1], "Merge");
        assert_eq!(names("review approved*")[1], "Approve");
        assert_eq!(names("review land*")[1], "Approve");
        assert_eq!(alone("approved"), "approved");
        assert_eq!(alone("land"), "land");
        assert_eq!(alone("merged"), "Done");
    }

    /// Two of one name keep their ids beside it, and those alone.
    #[test]
    fn two_stages_of_one_name_keep_their_ids() {
        assert_eq!(
            names("new review clear in-pr approved land closed"),
            [
                "Build",
                "Review",
                "Approve (clear)",
                "Approve (in-pr)",
                "Merge (approved)",
                "Merge (land)",
                "Done"
            ]
        );
        // One's approval is no other's merge.
        assert_eq!(names("approved* land"), ["Approve", "Merge"]);
    }

    /// Over the whole yard a stage has a name where its lines agree on it.
    #[test]
    fn a_stage_of_the_whole_yard_is_named_where_its_lines_agree() {
        let depot = |lines: &[&str]| FlowDepot {
            flows: (lines.iter())
                .map(|ids| Flow {
                    stages: line(ids),
                    ..Flow::default()
                })
                .collect(),
            ..FlowDepot::default()
        };
        let ids = ["new", "approved", "decide", "odd"];
        let agreed = [depot(&["new review approved"]), depot(&["new review"])];
        assert_eq!(wide(&agreed, &ids), ["Build", "Merge", "Question", "odd"]);
        let split = [depot(&["new review approved", "new approved*"])];
        assert_eq!(wide(&split, &ids), ["new", "approved", "Question", "odd"]);
        assert_eq!(
            wide(&agreed, &["clear", "pick"]),
            ["Approve (clear)", "Approve (pick)"]
        );
    }

    #[test]
    fn the_id_stands_behind_a_name_and_not_behind_itself() {
        assert_eq!(real("Build", "new").as_deref(), Some("In yardr: new"));
        assert_eq!(real("new", "new"), None);
    }
}
