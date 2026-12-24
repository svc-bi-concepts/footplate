//! A new group of agents is a name away: in Build, and on the Agent Groups
//! page. What it runs on stands filled in, and what it is started with is
//! what the form says.
// The stand-in yardr is a shell script.
#![cfg(unix)]

use super::build_track::{groups_with, on_review};
use super::*;

use crate::setup::standin;

/// What yardr says of a harness's agents, unwatched and watched.
fn permissions() -> Value {
    json!({"kind": "claude", "flags": {
        "unattended": ["--mode", "auto"],
        "permissions": [
            {"label": "plan", "args": ["--mode", "plan"], "description": "Reads and plans only."},
            {"label": "auto", "args": ["--mode", "auto"], "description": "Edits by itself."},
        ],
    }})
}

/// Return is all a new group of agents needs, for a stage that has one: its
/// name stands, picked for another to be typed over it, and it runs as the
/// group it follows does. It is told what it may do unasked, or it would stop
/// at the first question.
#[gpui::test]
fn a_new_group_of_agents_stands_filled_in(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    standin::answers(&program, "harness-show", 0, &permissions());
    let (view, cx) = on_review(&yard, &program, cx);
    click_on(cx, "build worker new");
    wait(cx, "what its agents may do", |cx| {
        drawn(cx, "new agents permission note")
    });
    assert!(!drawn(cx, "build worker new"));
    for row in ["harness", "model", "limit 1", "permission", "prompt"] {
        assert!(drawn(cx, &format!("new agents {row}")), "{row}");
    }
    click_on(cx, "new agents limit more");
    assert!(drawn(cx, "new agents limit 2"));
    // The panel's Type row stands for the new group: none is asked for again.
    assert!(!drawn(cx, "build type AI on"));
    click_on(cx, "build type manual off");
    assert!(drawn(cx, "build member jo off") && !drawn(cx, "new agents harness"));
    click_on(cx, "build type herdr on");
    assert!(drawn(cx, "new agents limit 2"));

    standin::answers(&program, "group-add", 0, &json!({}));
    standin::answers(&program, "route-set", 0, &json!({}));
    yard.answer("Groups", &groups_with(&[]));
    // The test platform types a line break in the field as well, which no
    // system does, so nothing may be picked there.
    cx.simulate_keystrokes("end enter");
    wait(cx, "the new worker", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().notice.text == "review-agents now works review"
        })
    });
    let calls = standin::calls(&program);
    let read = calls.iter().filter(|call| call.contains("[harness]"));
    assert_eq!(read.count(), 1);
    let added = calls.iter().find(|call| call.contains("[group] [add]"));
    assert_eq!(
        added.unwrap(),
        "[group] [add] [--runner] [herdr] [--limit] [2] [--set] [kind=claude] [--set] \
         [model=opus] [--set] [args=[\"--mode\",\"auto\"]] [--json] [--actor=jo] [--] \
         [review-agents]"
    );
}

/// The Agent Groups page of a yard of this machine that has builders on
/// Claude's opus, with its yardr.
fn on_groups<'a>(
    yard: &Yard,
    dir: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, PathBuf, &'a mut VisualTestContext) {
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let (means, program, _) = stand_in_means(dir, false);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    standin::answers(&program, "harness-show", 0, &permissions());
    view.update(cx, |v, cx| {
        v.means = means;
        v.refresh_switch(cx);
    });
    wait(cx, "the switch and the groups", |cx| {
        settled(&view, cx)
            && view.read_with(cx, |v, _| {
                v.switch_status.is_some() && v.model.as_ref().is_some_and(|m| m.groups().is_some())
            })
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    (view, program, cx)
}

fn stands(view: &Entity<Footplate>, cx: &VisualTestContext) -> bool {
    view.read_with(cx, |v, _| v.new_group.is_some())
}

fn said(view: &Entity<Footplate>, cx: &VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| {
        v.new_group.as_ref().and_then(|form| form.said.clone())
    })
}

/// `n` asks for a group, by a name alone. A name another group has is held at
/// the form, since yardr would put the new one in its place; a refusal leaves
/// the form as it was typed; and one that was made shuts it, and the page
/// reads its groups again.
#[gpui::test]
fn the_groups_page_makes_a_group(cx: &mut TestAppContext) {
    let yard = super::menus_at::fills_the_bands(Yard::start());
    let dir = tempfile::tempdir().unwrap();
    let (view, program, cx) = on_groups(&yard, dir.path(), cx);
    let taken = view.read_with(cx, |v, _| {
        v.model.as_ref().unwrap().groups().unwrap()[0].name.clone()
    });
    assert!(drawn(cx, "agents new group"));
    cx.simulate_keystrokes("n");
    assert!(stands(&view, cx) && drawn(cx, "new group"));
    wait(cx, "what its agents may do", |cx| {
        drawn(cx, "new agents permission note")
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(said(&view, cx).unwrap(), "Give the group a name.");
    cx.simulate_input(&taken);
    cx.simulate_keystrokes("enter");
    let there = format!("There is already a group called {taken}.");
    assert_eq!(said(&view, cx).unwrap(), there);
    let added = |program: &std::path::Path| {
        (standin::calls(program).into_iter())
            .filter(|call| call.contains("[group] [add]"))
            .collect::<Vec<_>>()
    };
    assert!(added(&program).is_empty());

    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("docs-writers");
    assert_eq!(said(&view, cx), None);
    standin::answers(&program, "group-add", 1, &json!({"error": "no room"}));
    click_on(cx, "new group make");
    wait(cx, "the refusal", |cx| said(&view, cx).is_some());
    assert!(said(&view, cx).unwrap().contains("no room"));

    let asked = yard.asked("Groups").len();
    standin::answers(&program, "group-add", 0, &json!({}));
    cx.simulate_keystrokes("enter");
    wait(cx, "the group", |cx| !stands(&view, cx));
    wait(cx, "the groups again", |_| {
        yard.asked("Groups").len() > asked
    });
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone()),
        "docs-writers is ready for a stage"
    );
    let added = added(&program);
    assert_eq!(added.len(), 2);
    assert!(added[1].starts_with("[group] [add] [--runner] [herdr] [--limit] [1]"));
    assert!(
        added[1].contains("[--set] [args=[\"--mode\",\"auto\"]]"),
        "{}",
        added[1]
    );
    assert!(added[1].ends_with("[docs-writers]"));
}

/// New Group… in the Yard menu leads to the page and opens the form; it rests
/// while the form stands, and Esc shuts the form alone.
#[gpui::test]
fn the_yard_menu_makes_a_group_from_anywhere(cx: &mut TestAppContext) {
    use crate::window::commands::Id;
    let yard = super::menus_at::fills_the_bands(Yard::start());
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = on_groups(&yard, dir.path(), cx);
    let can = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(Id::YardNewGroup, window, cx))
    };
    click_on(cx, "rail chat");
    assert!(can(cx));
    cx.dispatch_action(YardNewGroup);
    cx.run_until_parked();
    assert!(stands(&view, cx));
    assert!(!can(cx));
    cx.simulate_keystrokes("escape");
    assert!(!stands(&view, cx) && drawn(cx, "agents new group"));
}

/// A yard at an address has no call that makes a group: its yardmaster is
/// asked for one, in words the person sends.
#[gpui::test]
fn a_yard_at_an_address_is_asked_for_a_group_by_mail(cx: &mut TestAppContext) {
    let yard = super::menus_at::fills_the_bands(Yard::start_tcp());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    Settings {
        yards: vec![listed("far", &yard, &file)],
        open: "far".to_string(),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let (view, cx) = opened_at(Env::default(), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the groups", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.is_operator() && m.groups().is_some())
        })
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    cx.simulate_keystrokes("n");
    assert!(!stands(&view, cx));
    click_on(cx, "agents new group");
    assert!(!stands(&view, cx));
    assert_eq!(typed(&view, cx), crate::model::GROUP_WANTED);
    assert!(yard.asked("Mail").is_empty());
}
