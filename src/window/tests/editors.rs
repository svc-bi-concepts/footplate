//! Window tests of the stage file and prompt editors, wherever they open.

use super::*;
use crate::window::context::{EDIT_NOTE, edit_note};
use crate::window::stagefile::{
    EDITOR_MOVED, EDITOR_WORDS, FILE_BEAD, PROMPT_MOVED, REVIEW, ROLE_FILE_EDITOR_WORDS,
};

/// The Lines panel's drawer on `new` of yardr's default flow, on its Prompt
/// tab, over the line `line`.
fn prompt_drawer<'a>(
    yard: &Yard,
    line: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("Flows", &stage_file_flows());
    yard.answer_for("Line", "depot", "yardr", line);
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| v.select(Selected::Arrivals, window, cx));
    wait(cx, "the panel", |cx| drawn(cx, "panel track yardr default"));
    click_on(cx, "panel station yardr default new open");
    wait(cx, "the drawer", |cx| drawn(cx, "context drawer"));
    click_on(cx, "context tab prompt");
    wait(cx, "the read", |cx| drawn(cx, "context prompt file"));
    (view, cx)
}

/// Each sentence that says when a text is written or filed names the buttons
/// that do it as they are drawn: Review… under the field, then Save, or File
/// Bead over a depot's own role file. The sentences are body text, and the
/// editor stands in the text's place.
#[gpui::test]
fn what_an_edit_does_is_said_by_the_buttons_that_are_drawn(cx: &mut TestAppContext) {
    for said in [EDITOR_WORDS, ROLE_FILE_EDITOR_WORDS, EDIT_NOTE] {
        assert!(said.starts_with(REVIEW), "{said}");
    }
    assert!(EDITOR_WORDS.ends_with("until you save it there."));
    assert!(ROLE_FILE_EDITOR_WORDS.contains(FILE_BEAD));
    assert!(EDIT_NOTE.contains("Once you save it"));
    for said in [EDITOR_MOVED, PROMPT_MOVED] {
        assert!(said.contains("so saving is held"), "{said}");
    }

    let yard = Yard::start();
    let line = role_prompt_line("Build the thing.\n", "Mind the yard.\n", ROLE_COMMIT);
    let (view, cx) = prompt_drawer(&yard, &line, cx);
    let role = view.read_with(cx, |v, _| {
        let line = v.model.as_ref().unwrap().line_read_for("yardr").unwrap();
        let owner = model::PromptOwner::Group("builders".into());
        edit_note(model::line_prompt_of(line, &owner).unwrap(), "yardr")
    });
    assert!(
        role.starts_with(REVIEW) && role.contains(FILE_BEAD),
        "{role}"
    );
    reads_as_body(cx, "context foot note");
    assert!(drawn(cx, "context prompt text"));

    click_on(cx, "context edit");
    wait(cx, "the editor", |cx| drawn(cx, "context prompt editor"));
    assert!(!drawn(cx, "context prompt text"));
    assert!(drawn(cx, "context prompt editor save"));
    reads_as_body(cx, "context prompt editor words");
    stage_type(&view, cx, "Build the thing well.\n");
    click_on(cx, "context prompt editor save");
    wait(cx, "the review", |cx| {
        drawn(cx, "context prompt editor confirm")
    });
    // It files a bead and writes no prompt, so no name is asked for.
    reads_as_body(cx, "context prompt editor review weight");
    assert!(!drawn(cx, "context prompt editor review typeback"));
    assert_eq!(yard.asked("FileBead"), Vec::<Value>::new());
    click_on(cx, "context prompt editor cancel");
    assert!(drawn(cx, "context prompt text"));
}

/// A long change gives way in its sheet and scrolls: what the save copies and
/// weighs, the name it asks for and its buttons stay in view with nothing
/// scrolled, in body size. A pane at the window's floor has no room for all of
/// it, so its sheet scrolls, and the buttons come after every line of it.
#[gpui::test]
fn a_review_keeps_its_consequences_and_buttons_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let mut line = panel_line(&numbered("the check", 40));
    line["result"]["flows"][0]["source"] = json!("repo@abcdef0");
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    for (wide, high) in [(WINDOW_MIN, WINDOW_MIN_H), (960., 640.), (1280., 860.)] {
        let (view, cx) = opened_in_build(&yard, "default", wide, high, cx);
        view.update_in(cx, |v, window, cx| {
            let line = v.model.as_ref().unwrap().line_read_for("yardr").unwrap();
            let flow = line.flows[0].clone();
            let file = flow.stages[1].stage_file.clone();
            let at = stagefile::StageAt::of("yardr", &flow, &flow.stages[1].stage);
            v.edit_stage_file(at, file.as_ref(), false, window, cx);
        });
        wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
        stage_type(&view, cx, &numbered("another check", 60));
        let editor = "build stagefile review editor";
        click_on(cx, &format!("{editor} save"));
        wait(cx, "the review", |cx| {
            drawn(cx, &format!("{editor} confirm"))
        });
        let pane = bounds_of(cx, "flow build");
        let floor = wide == WINDOW_MIN;
        let confirm = bounds_now(cx, &format!("{editor} confirm"));
        for part in [
            "review copies",
            "review weight",
            "review copy weight",
            "review typeback words",
        ] {
            let part = format!("{editor} {part}");
            reads_as_body(cx, &part);
            let at = bounds_now(cx, &part);
            assert!(
                at.bottom() <= confirm.top() && (floor || at.bottom() <= pane.bottom()),
                "{part} {at:?} in {pane:?} at {wide}"
            );
        }
        for part in ["cancel", "back", "confirm"] {
            let at = bounds_now(cx, &format!("{editor} {part}"));
            assert!(
                floor || at.bottom() <= pane.bottom(),
                "{part} {at:?} in {pane:?}"
            );
        }
        let change = bounds_now(cx, &format!("{editor} review diff"));
        assert!(change.size.height >= px(40.), "{change:?}");
        assert_eq!(yard.asked("CopyRepoFlows"), Vec::<Value>::new());
        assert_eq!(yard.asked("PutStageFile"), Vec::<Value>::new());
    }
}

/// What a prompt's save reaches is read before its Save: with the whole list
/// asked for, a depot that was not read and a refusal in the foot, the sheet
/// grows past its usual height, and none of it is behind the weight line or
/// the buttons.
#[gpui::test]
fn a_prompt_s_review_shows_all_it_reaches_over_its_weight(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let mut line = panel_line(&numbered("the check", 3));
    let prompt = line["result"]["flows"][0]["stages"][1]["route"]["chain"][0]["prompt"].clone();
    line["result"]["crew"] = (1..=12)
        .map(|n| json!({"name": format!("hand-{n}"), "prompt": prompt.clone()}))
        .collect();
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let owner = model::PromptOwner::Group("reviewers".into());
    for (wide, high) in [(WINDOW_MIN, WINDOW_MIN_H), (960., 640.), (1280., 860.)] {
        let (view, cx) = opened_in_build(&yard, "default", wide, high, cx);
        view.update_in(cx, |v, window, cx| {
            let line = v.model.as_ref().unwrap().line_read_for("yardr").unwrap();
            let over = model::line_prompt_of(line, &owner).unwrap().clone();
            v.edit_prompt("yardr", &owner, &over, window, cx);
        });
        wait(cx, "the sheet", |cx| drawn(cx, "build prompt editor"));
        stage_type(&view, cx, &numbered("another rule", 30));
        view.update_in(cx, |v, window, cx| {
            v.review_stage_edit(window, cx);
            let edit = v.stage_edit.as_mut().unwrap();
            let reach = edit.reach.as_mut().unwrap();
            reach.all = true;
            for depot in ["web", "docs"] {
                let why = format!("the store of {depot} is busy");
                (reach.reads).push((depot.into(), stagefile::DepotRead::Failed(why)));
            }
            edit.said = Some("the prompt was not saved, as the yard says. ".repeat(6));
            cx.notify();
        });
        cx.run_until_parked();
        let editor = "build prompt editor";
        let weight = bounds_now(cx, &format!("{editor} review weight"));
        let confirm = bounds_now(cx, &format!("{editor} confirm"));
        assert!(weight.bottom() <= confirm.top(), "{weight:?} {confirm:?}");
        for part in ["assigned", "uses", "unread web", "unread docs"] {
            let at = bounds_now(cx, &format!("{editor} review reach {part}"));
            assert!(at.bottom() <= weight.top(), "{part} {at:?} {weight:?}");
        }
        assert_eq!(yard.asked("PutPrompt"), Vec::<Value>::new());
    }
}

/// The Yard view's Agent Groups with the builders' Edit panel open, its
/// number of agents one more than it was.
pub(super) fn an_edit_panel<'a>(
    yard: &Yard,
    routes: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("Flows", &stage_file_flows());
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    yard.answer_for("Line", "depot", "yardr", &line);
    yard.answer("Providers", &providers_answer(""));
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), status_kinds(), json!([]), json!([])),
    );
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", routes);
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    wait(cx, "the reads", |cx| {
        groups_of(&view, cx).is_some()
            && providers_of(&view, cx).is_some()
            && view.read_with(cx, |v, _| {
                (v.model.as_ref())
                    .is_some_and(|model| model.routes().is_some() && !model.depots().is_empty())
            })
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    wait(cx, "the groups", |cx| {
        drawn(cx, "agents group builders menu")
    });
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    wait(cx, "the panel", |cx| drawn(cx, "agents edit save"));
    click_on(cx, "agents edit limit more");
    (view, cx)
}

/// Edit Prompt… in a group's Edit panel loses nothing that was changed in
/// the panel: it makes room for the prompt's editor and stands again after
/// it, whether the prompt was left or saved, with its change and its Save,
/// held to the settings it was opened over.
#[gpui::test]
fn the_edit_panel_keeps_its_changes_while_the_prompt_is_edited(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = an_edit_panel(&yard, &routes_answer(), cx);
    let draft = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            (v.agents_editing.as_ref()).map(|draft| (draft.read.limit, draft.now.limit))
        })
    };
    let changed = draft(cx).expect("the panel");
    assert_eq!(changed.1, changed.0 + 1);

    // Left by Esc, and again after a save of the prompt.
    for saves in [false, true] {
        click_on(cx, "agents edit prompt text");
        wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
        assert_eq!(draft(cx), None);
        assert!(!drawn(cx, "agents group builders edit"));
        match saves {
            false => cx.simulate_keystrokes("escape"),
            true => {
                stage_type(&view, cx, "Build the thing well.\n");
                click_on(cx, "agents prompt editor save");
                unlock_as(&view, cx, true, true);
                click_on(cx, "agents prompt editor confirm");
                wait(cx, "the save", |_| yard.asked("PutPrompt").len() == 1);
            }
        }
        wait(cx, "the panel again", |cx| drawn(cx, "agents edit save"));
        assert_eq!(draft(cx), Some(changed));
    }

    // Its Save is live and asks for the one change, over what was read.
    assert_eq!(yard.asked("PutGroupSettings"), Vec::<Value>::new());
    click_on(cx, "agents edit save");
    wait(cx, "the group's save", |_| {
        yard.asked("PutGroupSettings").len() == 1
    });
}

/// A prompt with text typed is not dropped by a press on another place: it
/// is out of the way there, and stands as it was when the page is back. One
/// with nothing typed is let go of.
#[gpui::test]
fn a_prompt_half_edited_waits_for_the_page_to_be_back(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = an_edit_panel(&yard, &routes_answer(), cx);
    let longer = "Build the thing well.\n";
    for typed in [true, false] {
        if !drawn(cx, "agents prompt editor") {
            view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
        }
        wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
        stage_type(
            &view,
            cx,
            match typed {
                true => longer,
                false => "Build the thing.\n",
            },
        );
        click_on(cx, "rail chat");
        wait(cx, "the crew", |cx| !drawn(cx, "agents content"));
        view.read_with(cx, |v, _| {
            assert_eq!(v.agents_prompt.is_some(), typed);
            assert_eq!(v.model.as_ref().unwrap().assist(), None);
        });
        click_on(cx, "agents tile");
        wait(cx, "the page", |cx| drawn(cx, "agents content"));
        assert_eq!(drawn(cx, "agents prompt editor"), typed);
        if typed {
            assert_eq!(stage_typed(&view, cx).as_deref(), Some(longer));
        }
    }
    assert_eq!(yard.asked("PutPrompt"), Vec::<Value>::new());
}

/// The change in an Edit panel waits for its page as well where the page was
/// left from the prompt's editor with nothing typed there: the editor is let
/// go of, and the panel it was opened from stands again.
#[gpui::test]
fn an_edit_panel_under_its_prompt_waits_for_the_page_to_be_back(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = an_edit_panel(&yard, &routes_answer(), cx);
    let limits = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            (v.agents_editing.as_ref()).map(|draft| (draft.read.limit, draft.now.limit))
        })
    };
    let changed = limits(cx).expect("the panel");
    assert_ne!(changed.0, changed.1);
    click_on(cx, "agents edit prompt text");
    wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
    click_on(cx, "rail chat");
    wait(cx, "the crew", |cx| !drawn(cx, "agents content"));
    assert!(view.read_with(cx, |v, _| v.agents_prompt.is_none()));
    click_on(cx, "agents tile");
    wait(cx, "the panel again", |cx| drawn(cx, "agents edit save"));
    assert_eq!(limits(cx), Some(changed));
}

/// While the prompt stands no Edit panel can be opened under it, by the menu
/// bar's Edit… or a key: it would take the place of the one that is kept.
#[gpui::test]
fn no_edit_panel_opens_under_the_prompt_s_editor(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = an_edit_panel(&yard, &routes_answer(), cx);
    let draft = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            (v.agents_editing.as_ref()).map(|draft| (draft.group.clone(), draft.now.limit))
        })
    };
    let changed = draft(cx).expect("the panel");
    click_on(cx, "agents edit prompt text");
    wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
    view.update(cx, |v, cx| {
        v.agents_band = Some("builders".into());
        v.edit_walked(cx);
    });
    assert_eq!(draft(cx), None);
    cx.simulate_keystrokes("escape");
    wait(cx, "the panel again", |cx| drawn(cx, "agents edit save"));
    assert_eq!(draft(cx), Some(changed));
}

/// A prompt's save that the yard takes once the page is left is said by the
/// toast there, as it is on the page.
#[gpui::test]
fn a_prompt_saved_as_the_page_is_left_says_so(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = an_edit_panel(&yard, &routes_answer(), cx);
    click_on(cx, "agents edit prompt text");
    wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
    stage_type(&view, cx, "Build the thing well.\n");
    click_on(cx, "agents prompt editor save");
    unlock_as(&view, cx, true, true);
    view.update_in(cx, |v, window, cx| {
        v.confirm_stage_edit(cx);
        v.toggle_agents(window, cx);
        assert!(!v.agents_shown());
    });
    wait(cx, "the save said", |cx| {
        view.read_with(cx, |v, _| {
            let notice = &v.model.as_ref().unwrap().notice;
            !notice.fault && notice.text.starts_with("builders: ")
        })
    });
    assert!(view.read_with(cx, |v, _| v.agents_prompt.is_none()));
}

/// Where no depot's line reads the prompt a notice says so, and the panel
/// stays as it was, with what was changed in it.
#[gpui::test]
fn the_edit_panel_stays_where_no_line_reads_the_prompt(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let none = json!({"result": []}).to_string();
    let (view, cx) = an_edit_panel(&yard, &none, cx);
    click_on(cx, "agents edit prompt text");
    view.read_with(cx, |v, _| {
        let draft = v.agents_editing.as_ref().expect("the panel");
        assert_eq!(draft.now.limit, draft.read.limit + 1);
        assert!(v.agents_prompt.is_none());
        assert!(!v.model.as_ref().unwrap().notice.text.is_empty());
    });
    assert!(drawn(cx, "agents edit save"));
}

/// A stage file saved from Build says so under its read in the panel, as in
/// the drawer, and only while the panel reads the text that was saved.
#[gpui::test]
fn a_stage_file_saved_from_build_says_so_in_its_panel(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 4)).to_string();
    yard.answer_for("Line", "depot", "yardr", &line);
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
    let saved = "build stagefile review saved";
    assert!(!drawn(cx, saved));

    click_on(cx, "build read stagefile edit");
    wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
    stage_type(&view, cx, &numbered("the check", 5));
    let editor = "build stagefile review editor";
    click_on(cx, &format!("{editor} save"));
    unlock_as(&view, cx, true, true);
    click_on(cx, &format!("{editor} confirm"));
    wait(cx, "the line of the save", |cx| drawn(cx, saved));
    assert!(bounds_of(cx, saved).top() >= bounds_of(cx, "build read stagefile text").bottom());
    let words = view.read_with(cx, |v, _| v.stage_saved.as_ref().unwrap().words.clone());
    assert!(words.contains(stagefile::RESTORE), "{words}");

    // Another stage's file was not saved, nor is this one while it differs.
    click_on(cx, "build stage new");
    wait(cx, "the other stage", |cx| !drawn(cx, saved));
    let of_another = |digest: String, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, _, cx| {
            cx.notify();
            std::mem::replace(&mut v.stage_saved.as_mut().unwrap().digest, digest)
        })
    };
    let digest = of_another("another".into(), cx);
    click_on(cx, "build stage review");
    wait(cx, "the panel again", |cx| {
        drawn(cx, "build read stagefile edit")
    });
    assert!(!drawn(cx, saved));
    of_another(digest, cx);
    wait(cx, "the line again", |cx| drawn(cx, saved));

    // The way back that the line names stands under it, and opens the review
    // of the text the file stood as before.
    let restore = "build stagefile review restore";
    assert!(bounds_of(cx, restore).top() >= bounds_of(cx, saved).bottom());
    // It rests while the line is read again, as Edit… does.
    view.update(cx, |v, cx| {
        assert_eq!(v.model.as_mut().unwrap().reread_line("yardr").len(), 1);
        cx.notify();
    });
    click_on(cx, restore);
    assert!(view.read_with(cx, |v, _| v.stage_edit.is_none()));
    view.update(cx, |v, cx| v.build_read_again("yardr", cx));
    wait(cx, "the line read", |cx| {
        view.read_with(cx, |v, _| !v.line_stale())
    });
    click_on(cx, restore);
    wait(cx, "the way back", |cx| {
        drawn(cx, &format!("{editor} confirm"))
    });
    assert_eq!(yard.asked("PutStageFile").len(), 1);
    // It is looked at and left, and is there still.
    assert!(!drawn(cx, saved));
    click_on(cx, &format!("{editor} cancel"));
    wait(cx, "the line once more", |cx| drawn(cx, saved));
    assert!(drawn(cx, restore));
}

/// A stage file's save waits while the line is read again: what it sends goes
/// by whether the flow is a repository's still, so its copy is never left out.
#[gpui::test]
fn a_save_waits_for_the_line_that_says_what_it_copies(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "repo", 1200., 800., cx);
    click_on(cx, "build stage new");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
    click_on(cx, "build read stagefile edit");
    wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
    stage_type(&view, cx, "Build it, then test it.\n");
    let editor = "build stagefile new editor";
    click_on(cx, &format!("{editor} save"));
    let copies = format!("{editor} review copies");
    wait(cx, "the review", |cx| drawn(cx, &copies));
    unlock_as(&view, cx, true, true);
    view.update(cx, |v, cx| {
        assert_eq!(v.model.as_mut().unwrap().reread_line("yardr").len(), 1);
        cx.notify();
    });
    click_on(cx, &format!("{editor} confirm"));
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert!(!v.stage_edit.as_ref().unwrap().sending));
    view.update(cx, |v, cx| v.build_read_again("yardr", cx));
    wait(cx, "the line read", |cx| {
        view.read_with(cx, |v, _| !v.line_stale())
    });
    assert_eq!(yard.asked("PutStageFile"), Vec::<Value>::new());
    assert_eq!(
        stage_typed(&view, cx).as_deref(),
        Some("Build it, then test it.\n")
    );
    assert!(drawn(cx, &copies));
    click_on(cx, &format!("{editor} confirm"));
    wait(cx, "the save", |_| yard.asked("PutStageFile").len() == 1);
    assert_eq!(yard.asked("CopyRepoFlows").len(), 1);
}

/// An editor over one repository flow follows it to its copy where the copy
/// was asked for from another, and where the line was read again before the
/// yard's answer, as its word of each flow it copied has it be.
#[gpui::test]
fn an_editor_follows_its_flow_to_a_copy_already_read(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let mut line = panel_line(&numbered("the check", 12));
    let flows = line["result"]["flows"].as_array_mut().unwrap();
    let mut chores = flows[1].clone();
    chores["name"] = json!("chores");
    chores["type"] = json!("chore");
    flows.push(chores);
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "repo", 1200., 800., cx);
    unlock_as(&view, cx, true, true);
    view.update_in(cx, |v, window, cx| {
        let line = v.model.as_ref().unwrap().line_read_for("yardr").unwrap();
        let of = |flow: usize| stagefile::StageAt::of("yardr", &line.flows[flow], "new");
        let (repo, chores) = (of(1), of(2));
        let file = line.flows[2].stages[0].stage_file.clone();
        v.edit_stage_file(chores, file.as_ref(), false, window, cx);
        v.ask_copy_flow(repo, window, cx);
    });
    stage_type(&view, cx, "Tidy it.\n");
    for (at, name) in [(1, "yardr.repo"), (2, "chores.local")] {
        line["result"]["flows"][at]["name"] = json!(name);
        line["result"]["flows"][at]["source"] = json!("store");
    }
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    view.update(cx, |v, cx| v.build_read_again("yardr", cx));
    wait(cx, "the copies read", |cx| {
        view.read_with(cx, |v, _| !v.line_stale())
    });
    let copied = |kind: &str, flow: &str| {
        json!({"type": kind, "from": "", "flow": flow, "stage_files": 1,
               "replaced": false, "back": ""})
    };
    let made = json!({"depot": "yardr",
        "flows": [copied("", "yardr.repo"), copied("chore", "chores.local")]});
    yard.answer("CopyRepoFlows", &json!({ "result": made }).to_string());
    view.update(cx, |v, cx| v.confirm_copy_flow(cx));
    wait(cx, "the copy", |cx| {
        view.read_with(cx, |v, _| v.stage_copy.is_none() && !v.line_stale())
    });
    view.read_with(cx, |v, _| {
        let edit = v.stage_edit.as_ref().unwrap();
        assert_eq!(edit.at.stage().unwrap().flow, "chores.local");
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Tidy it.\n"));
}
