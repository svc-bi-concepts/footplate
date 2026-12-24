//! Window tests of a stage file drafted with the yardmaster: the sheet's Ask
//! Yardmaster, and an answer brought to the sheet's review.

use super::*;
use crate::window::stagefile::StageStep::{Edit, Review};

/// A mail from `from` that holds `text` as the file of `stage` of `flow`.
fn proposes(yard: &Yard, seq: u64, from: &str, (flow, stage): (&str, &str), text: &str) {
    let block = crate::markdown::fence_of(&format!("stage-file:yardr:{flow}:{stage}"), text);
    let mail = json!({"seq": seq, "kind": "mail", "actor": from, "at": "2026-10-08T09:32:00Z",
        "data": {"to": "jo", "to_user": true, "text": format!("Here.\n\n{block}")}});
    yard.emit(&mail.to_string());
}

/// The sheet's one button puts the stage and the text as typed in the
/// yardmaster's line, unsent. The answer opens at the sheet's review: another
/// takes its place, a text the conversation does not hold is not written over,
/// Cancel drops it, and Save writes it as any other change. A text from a file
/// opens in the same sheet, and neither takes the other's place.
#[gpui::test]
fn a_stage_file_is_drafted_with_the_yardmaster(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let stands = numbered("the check", 3);
    yard.answer_for("Line", "depot", "yardr", &panel_line(&stands).to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
    click_on(cx, "build read stagefile edit");
    wait(cx, "the sheet", |cx| drawn(cx, "build sheet ask"));

    // What is typed goes with it, and the person's own words after it.
    let typed = numbered("my check", 2);
    stage_type(&view, cx, &typed);
    click_on(cx, "build sheet ask");
    wait(cx, "the conversation", |cx| drawn(cx, "text 12"));
    cx.simulate_input("shorter");
    let line = view.read_with(cx, |v, cx| v.line.read(cx).value().to_string());
    for part in [
        "review in yardr (flow default, stage file flows/default/review.md, worked by reviewers)",
        &format!("```stage-file:yardr:default:review\n{typed}```"),
    ] {
        assert!(line.contains(part), "{part} in {line}");
    }
    assert!(line.ends_with("What I want: shorter"), "{line}");
    assert!(yard.asked("Mail").is_empty());

    // The text typed is in no mail yet: an answer does not take its place.
    let first = numbered("the first draft", 3);
    proposes(&yard, 21, "yardmaster", ("default", "review"), &first);
    wait(cx, "the proposal", |cx| drawn(cx, "review draft 21 0"));
    click_on(cx, "review draft 21 0");
    cx.run_until_parked();
    assert_eq!(stage_typed(&view, cx).as_deref(), Some(typed.as_str()));
    view.read_with(cx, |v, _| {
        let said = &v.model.as_ref().unwrap().notice.text;
        assert!(said.contains("inish or cancel the open edit"), "{said}");
    });

    // Send the draft from beside the open sheet. Once the conversation
    // holds the typed text, a proposal can replace it without a Cancel.
    unlock_as(&view, cx, false, false);
    click_on(cx, "composer");
    cx.simulate_keystrokes("enter");
    wait(cx, "the sent draft", |_| yard.asked("Mail").len() == 1);
    let mail = &yard.asked("Mail")[0];
    assert_eq!(mail["to"], "yardmaster");
    assert_eq!(mail["text"], line);
    yard.emit(
        &json!({"seq": 22, "kind": "mail", "actor": "jo", "at": "2026-10-08T09:33:00Z",
        "data": {"to": "yardmaster", "text": mail["text"]}})
        .to_string(),
    );
    wait(cx, "the draft in the conversation", |cx| {
        drawn(cx, "text 22")
    });
    proposes(&yard, 23, "yardmaster", ("default", "review"), &first);
    wait(cx, "the answer", |cx| drawn(cx, "review draft 23 0"));
    click_on(cx, "review draft 23 0");
    wait(cx, "the review", |cx| {
        drawn(cx, "build stagefile review editor review diff")
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some(first.as_str()));
    // A name typed for the first answer cannot confirm the next one.
    cx.simulate_input("review");
    let name = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            v.stage_edit
                .as_ref()
                .unwrap()
                .typeback
                .read(cx)
                .value()
                .to_string()
        })
    };
    assert_eq!(name(cx), "review");
    let second = numbered("the second draft", 3);
    proposes(&yard, 24, "yardmaster", ("default", "review"), &second);
    wait(cx, "the next proposal", |cx| drawn(cx, "review draft 24 0"));
    click_on(cx, "review draft 24 0");
    cx.run_until_parked();
    assert_eq!(stage_typed(&view, cx).as_deref(), Some(second.as_str()));
    assert_eq!(stage_step(&view, cx), Some(Review));
    assert_eq!(name(cx), "");

    // Cancel drops it with nothing written.
    click_on(cx, "build stagefile review editor cancel");
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert!(v.stage_edit.is_none()));
    assert_eq!(yard.asked("PutStageFile"), Vec::<Value>::new());

    // A new stage's form has the keys: no editor opens under it. The "+" is the
    // local operator's, whose yardr is a stand-in script, so on unix alone.
    #[cfg(unix)]
    {
        let dir = tempfile::tempdir().unwrap();
        let program = crate::setup::standin::make(dir.path());
        view.update(cx, |v, cx| {
            v.switch_program = Some(program);
            v.switch_path = Some("/usr/bin:/bin".into());
            cx.notify();
        });
        click_on(cx, "build plus 1");
        cx.simulate_input("check");
        click_on(cx, "review draft 24 0");
        cx.run_until_parked();
        view.read_with(cx, |v, cx| {
            assert!(v.stage_edit.is_none() && v.stage_proposal.is_none());
            let form = v.build_plus.as_ref().unwrap();
            assert_eq!(form.field.read(cx).value().as_ref(), "check");
            let said = &v.model.as_ref().unwrap().notice.text;
            assert!(said.contains("inish or cancel the open form"), "{said}");
        });
        click_on(cx, "build naming field");
        cx.simulate_keystrokes("escape");
    }

    click_on(cx, "review draft 24 0");
    wait(cx, "the review again", |cx| {
        drawn(cx, "build stagefile review editor confirm")
    });
    unlock_as(&view, cx, true, true);
    click_on(cx, "build stagefile review editor confirm");
    wait(cx, "the save", |_| yard.asked("PutStageFile").len() == 1);
    let put = &yard.asked("PutStageFile")[0];
    assert_eq!(
        (&put["text"], &put["expect_digest"]),
        (&json!(second), &json!(crate::fake::digest(&stands)))
    );

    // Saved, it is the text that stands: there is no change to review.
    wait(cx, "the saved line", |cx| {
        view.read_with(cx, |v, _| v.stage_edit.is_none() && !v.line_stale())
    });
    click_on(cx, "review draft 24 0");
    cx.run_until_parked();
    assert_eq!(stage_step(&view, cx), Some(Edit));
    view.read_with(cx, |v, _| {
        let said = &v.model.as_ref().unwrap().notice.text;
        assert!(said.contains("the one that stands"), "{said}");
    });
    click_on(cx, "build stagefile review editor cancel");

    // A file chosen in the picker once a proposal stands at its review does
    // not take its place, nor a proposal that of a file's text: each is said.
    let holds = |view: &Entity<Footplate>, cx: &mut VisualTestContext, text: &str| {
        wait(cx, "why it did not open", |cx| {
            view.read_with(cx, |v, _| {
                let said = &v.model.as_ref().unwrap().notice.text;
                said.contains("inish or cancel the open edit")
            })
        });
        assert_eq!(stage_typed(view, cx).as_deref(), Some(text));
        view.update(cx, |v, cx| v.notice(String::new(), cx));
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.md");
    std::fs::write(&path, "From a file.\n").unwrap();
    let last = "The last draft.\n";
    proposes(&yard, 25, "yardmaster", ("default", "review"), last);
    wait(cx, "the proposal", |cx| {
        drawn(cx, "review draft 25 0") && drawn(cx, "build read stagefile file")
    });
    click_on(cx, "build read stagefile file");
    click_on(cx, "review draft 25 0");
    wait(cx, "its review", |cx| {
        stage_typed(&view, cx).as_deref() == Some(last)
    });
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    holds(&view, cx, last);
    click_on(cx, "build stagefile review editor cancel");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile file"));
    click_on(cx, "build read stagefile file");
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    wait(cx, "the file's review", |cx| {
        stage_typed(&view, cx).as_deref() == Some("From a file.\n")
    });
    click_on(cx, "review draft 25 0");
    holds(&view, cx, "From a file.\n");
}

/// From the conversation in Crew a proposal opens its flow in Build first, and
/// a repository's file is read before the review stands over it. The person's own
/// mail, and one that names a stage the yard does not have, offer none.
#[gpui::test]
fn a_proposal_in_crew_opens_its_flow_and_a_repository_s_file(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer_for("Line", "depot", "yardr", &panel_line("read").to_string());
    let commit = "abcdef01".repeat(5);
    let path = ".yardr/flows/repo/new.md";
    yard.repository("yardr", &commit, &[(path, "Build it.\n")]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    let draft = "Build it, and test it.\n";
    proposes(&yard, 21, "yardmaster", ("repo", "gone"), draft);
    let block = crate::markdown::fence_of("stage-file:yardr:repo:new", "Build it.\n");
    let own = json!({"seq": 22, "kind": "mail", "actor": "jo", "at": "2026-10-08T09:32:00Z",
        "data": {"to": "yardmaster", "text": block}});
    yard.emit(&own.to_string());
    proposes(&yard, 23, "yardmaster", ("repo", "new"), draft);
    wait(cx, "the proposal", |cx| drawn(cx, "review draft 23 0"));
    for seq in [21, 22] {
        assert!(drawn(cx, &format!("text {seq}")), "{seq}");
        assert!(!drawn(cx, &format!("review draft {seq} 0")), "{seq}");
    }

    // The settings opened while the line is still read: no editor takes the
    // keys from under them.
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            let draft = model::StageDraft {
                depot: "yardr".into(),
                flow: "default".into(),
                stage: "review".into(),
                text: "Read it.\n".into(),
            };
            v.open_stage_draft(draft, window, cx);
            assert!(v.stage_proposal.is_some());
            v.toggle_settings(window, cx);
        })
    });
    wait(cx, "the line", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().line_now("yardr").is_some()
        })
    });
    view.read_with(cx, |v, _| {
        assert!(v.settings_open && v.stage_edit.is_none() && v.stage_proposal.is_none());
    });
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.toggle_settings(window, cx);
            v.set_mode(model::Mode::Chat, window, cx);
        })
    });
    wait(cx, "the conversation", |cx| drawn(cx, "review draft 23 0"));

    click_on(cx, "review draft 23 0");
    wait(cx, "the review", |cx| {
        drawn(cx, "build stagefile new editor review diff")
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some(draft));
    view.read_with(cx, |v, _| {
        let edit = v.stage_edit.as_ref().unwrap();
        assert_eq!(edit.over_text, "Build it.\n");
        assert_eq!(edit.repo.as_ref().unwrap().read_at, commit);
        assert!(v.stage_proposal.is_none());
        // The conversation goes on beside it.
        assert!(v.model.as_ref().unwrap().beside());
    });
}
