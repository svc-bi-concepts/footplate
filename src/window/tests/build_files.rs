//! Window tests of the texts given in Build from a Markdown file, and of a
//! group's first prompt.

use super::*;

use stagefile::StageStep::{Edit, Review};

/// A drop of the file at `path` on the element of `selector`.
fn drop_on(cx: &mut VisualTestContext, selector: &str, path: &std::path::Path) {
    let position = bounds_of(cx, selector).center();
    let paths = gpui::ExternalPaths(std::iter::once(path.to_path_buf()).collect());
    cx.simulate_event(gpui::FileDropEvent::Entered { position, paths });
    cx.simulate_event(gpui::FileDropEvent::Submit { position });
}

/// Why the last file was not taken, as the panel says it.
fn file_said(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| {
        v.build_file_said.as_ref().map(|(_, why)| why.clone())
    })
}

/// A Markdown file that is chosen, or dropped on the panel, stands in the
/// sheet at its review and is saved as an edit is; one dropped on the prompt
/// is the prompt's. What is no such text is refused at the text it was for,
/// and writes nothing.
#[gpui::test]
fn a_file_chosen_or_dropped_in_build_is_reviewed_and_saved(cx: &mut TestAppContext) {
    let first = numbered("the check", 12);
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer_for("Line", "depot", "yardr", &panel_line(&first).to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1200., 1000., cx);
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile file"));
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str, text: &[u8]| {
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    };

    // One left without a choice does nothing; another kind of file, one that
    // is no text and one past the prompt's bound are refused where they were
    // given.
    click_on(cx, "build read stagefile file");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(file_said(&view, cx), None);
    let picture = file("fence.png", b"text");
    drop_on(cx, "build read stagefile", &picture);
    wait(cx, "the refusal", |cx| {
        drawn(cx, "build read stagefile file said")
    });
    assert_eq!(
        file_said(&view, cx).as_deref(),
        Some("fence.png is no Markdown file (.md).")
    );
    let long = file("long.md", &[b'x'; model::PROMPT_MOST + 1]);
    drop_on(cx, "build read prompt", &long);
    wait(cx, "the bound", |cx| {
        drawn(cx, "build read prompt file said")
    });
    assert!(!drawn(cx, "build read stagefile file said"));
    assert!(view.read_with(cx, |v, _| v.stage_edit.is_none()));

    // The file's text is the proposed one, at the review, over the stage file
    // that stands; Back to Edit has it in the field; Save passes the gate.
    let given = file("check.md", b"Check it.\r\nTwice.\r\n");
    // One chosen once another yard was opened is not that yard's.
    click_on(cx, "build read stagefile file");
    view.update(cx, |v, _| v.session += 1);
    cx.simulate_path_prompt_response(|_| Some(vec![given.clone()]));
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.stage_edit.is_none()));
    view.update(cx, |v, _| v.session -= 1);
    click_on(cx, "build read stagefile file");
    cx.simulate_path_prompt_response(|_| Some(vec![given]));
    wait(cx, "the review", |cx| {
        drawn(cx, "build stagefile review editor review diff")
    });
    assert_eq!(file_said(&view, cx), None);
    assert_eq!(stage_step(&view, cx), Some(Review));
    assert_eq!(
        stage_typed(&view, cx).as_deref(),
        Some("Check it.\nTwice.\n")
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(stage_step(&view, cx), Some(Edit));
    click_on(cx, "build stagefile review editor save");
    unlock_as(&view, cx, true, false);
    click_on(cx, "build stagefile review editor confirm");
    cx.run_until_parked();
    assert_eq!(yard.asked("PutStageFile"), Vec::<Value>::new());
    unlock_as(&view, cx, true, true);
    click_on(cx, "build stagefile review editor confirm");
    wait(cx, "the save", |_| yard.asked("PutStageFile").len() == 1);
    assert_eq!(
        yard.asked("PutStageFile"),
        vec![
            json!({"flow": "default", "stage": "review", "text": "Check it.\nTwice.\n",
                "expect_digest": crate::fake::digest(&first), "actor": "jo", "weighed": true})
        ]
    );
    wait(cx, "the panel again", |cx| {
        view.read_with(cx, |v, _| v.stage_edit.is_none() && !v.line_stale())
            && drawn(cx, "build read prompt")
    });

    // The same text again changes nothing, and is said so.
    let same = file("same.md", b"Check it.\nTwice.\n");
    drop_on(cx, "build panel name", &same);
    wait(cx, "nothing to change", |cx| {
        view.read_with(cx, |v, _| {
            let notice = &v.model.as_ref().unwrap().notice.text;
            notice.starts_with("nothing to change")
        })
    });
    assert!(view.read_with(cx, |v, _| v.stage_edit.is_none()));

    // Dropped on the prompt it is the prompt's, over the one that stands.
    let rules = file("rules.md", b"Mind the yard.\n");
    drop_on(cx, "build read prompt", &rules);
    wait(cx, "the prompt's review", |cx| {
        drawn(cx, "build prompt editor review diff")
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Mind the yard.\n"));
    click_on(cx, "build prompt editor confirm");
    wait(cx, "the prompt's save", |_| {
        yard.asked("PutPrompt").len() == 1
    });
    assert_eq!(
        yard.asked("PutPrompt")[0]["text"],
        json!("Mind the yard.\n")
    );
}

/// A file for a stage of a repository's flow is reviewed over the file as the
/// repository has it, read as Edit reads it.
#[gpui::test]
fn a_file_for_a_repository_s_stage_is_reviewed_over_the_repository_s(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = repo_stage_in_build(&yard, Some(&"abcdef01".repeat(5)), cx);
    click_on(cx, "build stagefile new editor cancel");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new.md");
    std::fs::write(&path, "Build it well.\n").unwrap();
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile file"));
    drop_on(cx, "build read stagefile", &path);
    wait(cx, "the review", |cx| {
        drawn(cx, "build stagefile new editor review diff")
    });
    assert_eq!(yard.asked("DepotFile").len(), 2);
    assert_eq!(stage_step(&view, cx), Some(Review));
    view.read_with(cx, |v, _| {
        let edit = v.stage_edit.as_ref().unwrap();
        assert!(edit.repo.is_some());
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Build it well.\n"));
    let at = view.read_with(cx, |v, _| {
        let edit = v.stage_edit.as_ref().unwrap();
        edit.at.file().unwrap().clone()
    });
    click_on(cx, "build stagefile new editor cancel");

    // One dropped while an Edit of the file is still being read is refused in
    // words, and not lost with nothing said.
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile file"));
    let position = bounds_of(cx, "build read stagefile").center();
    let paths = gpui::ExternalPaths(std::iter::once(path).collect());
    cx.update(|window, cx| {
        view.update(cx, |v, cx| v.edit_repo_file(at, window, cx));
        for event in [
            gpui::FileDropEvent::Entered { position, paths },
            gpui::FileDropEvent::Submit { position },
        ] {
            window.dispatch_event(gpui::PlatformInput::FileDrop(event), cx);
        }
    });
    wait(cx, "the edit", |cx| drawn(cx, "build stagefile new editor"));
    assert_eq!(stage_step(&view, cx), Some(Edit));
    assert_eq!(
        file_said(&view, cx).as_deref(),
        Some("The stage file is being read. Give the file again in a moment.")
    );
}

/// A group that names no prompt is given one in Build, by the yardr of the
/// yard's machine alone: the text goes in a file of the yard's home and `group
/// set` names it, after the review and its gate. A refusal keeps the text,
/// and one undo unsets the prompt, but not where the group was given another.
/// The group's model and limit are written by the same command: what is picked
/// of them and not saved stands through both writes, and neither one's save or
/// undo names the other's keys.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn a_group_is_given_its_first_prompt_and_undo_takes_it_back(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let text = "Mind the yard.\n";
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let path = home.join(format!("roles/reviewers.{}.md", crate::fake::digest(text)));
    let named = path.to_str().unwrap().to_string();
    let line = |prompt: Value| {
        let mut line = panel_line(&numbered("the check", 12));
        line["result"]["flows"][0]["stages"][1]["route"]["chain"][0]["prompt"] = prompt;
        line.to_string()
    };
    let prompt = |path: &str| {
        json!({"path": path, "source": "file", "found": path, "text": text,
            "digest": crate::fake::digest(text), "carriable": true, "why": ""})
    };
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let reads = |prompt: Value| yard.answer_for("Line", "depot", "yardr", &line(prompt));
    reads(Value::Null);
    let limited = |limit: i64| {
        let group = json!({"name": "reviewers", "runner": "herdr", "limit": limit,
            "config": {"kind": "claude", "model": "opus"}});
        yard.answer("Groups", &json!({"result": [group]}).to_string())
    };
    limited(1);
    let (view, cx) = opened_in_build(&yard, "default", 1200., 1000., cx);
    let program = standin::make(dir.path());
    let toast = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
    };

    // Without the yardr of the yard's machine the panel only says there is
    // none.
    click_on(cx, "build stage review");
    wait(cx, "no prompt", |cx| drawn(cx, "build read prompt none"));
    assert!(!drawn(cx, "build read prompt add") && !drawn(cx, "build read prompt file"));
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        let open = v.yard.clone();
        let entry = (v.settings.yards.iter_mut()).find(|yard| yard.name == open);
        entry.unwrap().socket = home.join("yard.sock").to_str().unwrap().into();
        cx.notify();
    });
    wait(cx, "the ways to give one", |cx| {
        drawn(cx, "build read prompt add") && drawn(cx, "build read prompt file")
    });

    // Add Prompt… opens the sheet over nothing. Past the bound nothing is
    // written, and Cancel drops it.
    click_on(cx, "build read prompt add");
    wait(cx, "the sheet", |cx| drawn(cx, "build prompt editor"));
    assert_eq!(stage_step(&view, cx), Some(Edit));
    stage_type(&view, cx, &"x".repeat(model::PROMPT_MOST + 1));
    click_on(cx, "build prompt editor save");
    unlock_as(&view, cx, true, true);
    click_on(cx, "build prompt editor confirm");
    cx.run_until_parked();
    let said = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.stage_edit.as_ref().and_then(|edit| edit.said.clone())
        })
    };
    assert_eq!(
        said(&view, cx).as_deref(),
        Some("not saved: a prompt has 8192 bytes at the most, and this one has 8193")
    );
    assert!(!home.exists());
    click_on(cx, "build prompt editor cancel");

    // One more session is picked for the group and not saved.
    wait(cx, "the settings", |cx| {
        drawn(cx, "build runs limit more") && !drawn(cx, "build prompt editor")
    });
    click_on(cx, "build runs limit more");
    let pending = |cx: &mut VisualTestContext| {
        drawn(cx, "build runs limit 2") && drawn(cx, "build runs save")
    };
    wait(cx, "the pick", pending);

    // From a file it opens at its review. The yard's refusal keeps it.
    standin::answers(
        &program,
        "group-set",
        1,
        &json!({"error": "group reviewers: no"}),
    );
    let given = dir.path().join("rules.md");
    std::fs::write(&given, text).unwrap();
    drop_on(cx, "build read prompt", &given);
    wait(cx, "the review", |cx| {
        drawn(cx, "build prompt editor review diff")
    });
    click_on(cx, "build prompt editor confirm");
    wait(cx, "the refusal", |cx| {
        said(&view, cx).as_deref() == Some("not saved: group reviewers: no")
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some(text));

    // Saved: the file stands and the group names it. The line read right
    // before the write has none, the one after it has the prompt.
    standin::answers(&program, "group-set", 0, &json!({"name": "reviewers"}));
    wait(cx, "the line again", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    yard.answer_once_status("Line", 200, &line(Value::Null));
    reads(prompt(&named));
    click_on(cx, "build prompt editor confirm");
    wait(cx, "the prompt", |cx| {
        drawn(cx, "toast undo prompt") && drawn(cx, "build read prompt edit")
    });
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    let calls = standin::calls(&program);
    assert_eq!(calls.len(), 2);
    let set = format!("[--] [reviewers] [prompt={named}]");
    assert!(calls[1].starts_with("[group] [set]") && calls[1].ends_with(&set));
    assert_eq!(toast(&view, cx), "reviewers has a prompt now");
    assert!(view.read_with(cx, |v, _| v.stage_edit.is_none()));
    assert_eq!(yard.asked("PutPrompt"), Vec::<Value>::new());
    assert!(pending(cx), "the pick stands through the prompt's save");

    // Given another since, Undo writes nothing and says why.
    let restore = view.read_with(cx, |v, _| {
        match v.model.as_ref().unwrap().notice.act.clone() {
            Some(model::NoticeAct::Undo(model::Undo::Prompt(restore))) => *restore,
            act => panic!("{act:?}"),
        }
    });
    yard.answer_once_status("Line", 200, &line(prompt("/elsewhere.md")));
    click_on(cx, "toast undo prompt");
    wait(cx, "the refused undo", |cx| {
        toast(&view, cx) == "Couldn’t undo: the prompt of reviewers changed since."
    });
    assert_eq!(standin::calls(&program).len(), 2);

    // The limit saved, and taken back, with the prompt in place: each is of
    // the limit alone.
    wait(cx, "the line again", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    reads(prompt(&named));
    assert!(pending(cx), "the pick stands through a refused undo");
    click_on(cx, "build runs save");
    wait(cx, "the limit", |cx| drawn(cx, "toast undo runs"));
    limited(2);
    wait(cx, "the line again", |cx| {
        view.read_with(cx, |v, _| !v.line_held())
    });
    click_on(cx, "toast undo runs");
    wait(cx, "the limit as it was", |cx| {
        toast(&view, cx) == "reviewers is as it was"
    });
    let limit = |n: i64| {
        let home = home.display();
        format!(
            "[group] [set] [--limit] [{n}] [--json] [--home] [{home}] [--actor=jo] [--] [reviewers]"
        )
    };
    assert_eq!(standin::calls(&program)[2..], [limit(2), limit(1)]);

    // Else the group names none again, and the file stays. What is picked of
    // the group stands through that too.
    limited(1);
    view.update(cx, |v, cx| v.change(cx, Model::reread_groups));
    wait_reread(cx, "one session again", |cx| {
        drawn(cx, "build runs limit 1") && view.read_with(cx, |v, _| !v.line_held())
    });
    click_on(cx, "build runs limit more");
    wait(cx, "the pick", pending);
    yard.answer_once_status("Line", 200, &line(prompt(&named)));
    reads(Value::Null);
    view.update(cx, |v, cx| v.build_undo_prompt(restore, cx));
    wait(cx, "no prompt again", |cx| {
        toast(&view, cx) == "reviewers has no prompt again" && drawn(cx, "build read prompt add")
    });
    let calls = standin::calls(&program);
    assert_eq!(calls.len(), 5);
    assert!(calls[4].starts_with("[group] [set] [--unset] [prompt]"));
    assert!(calls[4].ends_with("[--] [reviewers]") && path.exists());
    assert!(pending(cx), "the pick stands through the prompt's undo");
}
