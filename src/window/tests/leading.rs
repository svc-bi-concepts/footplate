//! Window tests of the line the window's text stands on
//! (`select::LEADING`): what stands beside a line of words is level with
//! it, though a line is lower than any button, box or plate beside it.
use super::*;
use crate::theme::{TYPE_CODE, TYPE_LABEL};

/// The middle of the first line of the words `selector` names, which stand
/// at `size` rems on the window's line, from the window's top in pixels.
fn first_line(cx: &mut VisualTestContext, selector: &str, size: f32) -> f32 {
    let rem = cx.update(|window, _| f32::from(window.rem_size()));
    f32::from(bounds_of(cx, selector).top()) + select::line_of(size).0 * rem / 2.
}

/// Copy beside the yard's commands on a run card, the card's own and its
/// follow-ons', is level with the first line of each.
#[gpui::test]
fn copy_stands_level_with_the_first_line_of_a_command(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut queued = queued_run("", false);
    queued["follows"] = follows_of_run();
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [queued], "decided": []}}).to_string(),
    );
    let mut bead: Value = serde_json::from_str(&bead_run_about(
        "Take more mail from airy?",
        &["airy's yard was refused 4 mails in the last hour."],
    ))
    .unwrap();
    bead["result"]["asks"][0]["follows"] = follows_of_run();
    yard.answer("Bead", &bead.to_string());
    let at = env_on(&yard, &file);
    let (_, cx) = opened_on_the_ask(at, &file, cx);
    for (command, copy) in [
        ("run command bead-s 7", "run copy bead-s 7"),
        ("follow command bead-s 7 1", "follow copy bead-s 7 1"),
        ("follow command bead-s 7 2", "follow copy bead-s 7 2"),
    ] {
        let line = first_line(cx, command, TYPE_CODE);
        let button = bounds_of(cx, copy);
        assert!(
            (f32::from(button.center().y) - line).abs() < 0.75,
            "{copy} {button:?} is not level with its command's line at {line}"
        );
    }
}

/// An option's number plate, and its box on a card that takes several, are
/// level with the first line of its words.
#[gpui::test]
fn an_option_s_plate_and_box_stand_level_with_its_words(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [
            {"bead": "bead-s", "bead_title": "Fix the review's findings", "topic": "",
             "ask": 68, "question": "Which of the findings get fixed?",
             "asker": "yardmaster", "since": "2026-10-10T10:00:00Z"}
        ], "decided": []}})
        .to_string(),
    );
    yard.answer(
        "Bead",
        &json!({"result": {"id": "bead-s", "title": "Fix the review's findings",
            "body": "", "stage": "decide", "labels": [], "notes": [],
            "asks": [{"ask": 68, "to": "jo", "asker": "yardmaster",
                "since": "2026-10-10T10:00:00Z",
                "question": "Which of the findings get fixed?", "context": [],
                "options": [
                    {"label": "The race", "consequence": "fixed here"},
                    {"label": "The stale comment",
                     "consequence": "left for a change of its own, with the other comments the review found stale in the files this one does not touch, and with a test"},
                ],
                "recommended": [1], "recommend": 1, "several": true, "state": "open"}]}})
        .to_string(),
    );
    let at = env_on(&yard, &file);
    let (_, cx) = opened_on_the_ask(at, &file, cx);
    for n in [1, 2] {
        let line = first_line(cx, &format!("pick words bead-s 68 {n}"), TYPE_LABEL);
        for mark in ["pick plate", "tick"] {
            let mark = format!("{mark} bead-s 68 {n}");
            let at = bounds_of(cx, &mark);
            assert!(
                (f32::from(at.center().y) - line).abs() < 1.5,
                "{mark} {at:?} is not level with its words' line at {line}"
            );
        }
    }
}

/// The quiet labels of Build's panel stand in one column, each level with what
/// it says, whether the window may change it or not, and Rename stands beside
/// the name it changes.
// The yardr that lets the window rename is a shell script's.
#[cfg(unix)]
#[gpui::test]
fn the_labels_of_build_s_panel_stand_in_one_column(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer(
        "Groups",
        &json!({"result": [{"name": "reviewers", "runner": "herdr", "limit": 1,
            "config": {"kind": "claude", "model": "opus"}}]})
        .to_string(),
    );
    let route = json!({"id": "r1", "stage": "review", "depot": "yardr", "group": "reviewers"});
    yard.answer("Routes", &json!({"result": [route]}).to_string());
    let line = panel_line(&numbered("the check", 12));
    yard.answer_for("Line", "depot", "yardr", &line.to_string());
    let (view, cx) = opened_in_build(&yard, "default", 1280., 860., cx);
    let level = |rows: &[(&str, &str)], cx: &mut VisualTestContext| {
        let left = bounds_of(cx, "build caption Type").left();
        let mut under = px(0.);
        for (label, says) in rows.iter().copied() {
            let at = bounds_of(cx, &format!("build caption {label}"));
            let says = bounds_of(cx, says);
            assert!(near(at.left(), left) && at.top() >= under, "{label} {at:?}");
            assert!(near(at.center().y, says.center().y), "{at:?} {says:?}");
            assert!(says.left() >= at.right(), "{at:?} {says:?}");
            under = at.bottom();
        }
    };

    // Read only: another's yard, as a test's window is until it is told of
    // a yardr of this machine.
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build panel name"));
    assert!(!drawn(cx, "build rename"));
    let served = [
        ("Type", "build type herdr"),
        ("Group", "build works name"),
        ("Runner", "build works meta"),
    ];
    level(&served, cx);

    // The operator's own: the type and the group are chosen in the same rows,
    // and what runs the group is set in rows of its own.
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        v.env.yard = None;
        cx.notify();
    });
    wait(cx, "Rename", |cx| drawn(cx, "build rename"));
    let served = [
        ("Type", "build type herdr on"),
        ("Group", "build worker"),
        ("Harness", "build runs harness words"),
        ("Model", "build runs model"),
        ("# Agents", "build runs limit 1"),
    ];
    level(&served, cx);
    let (rename, name) = (
        bounds_of(cx, "build rename"),
        bounds_of(cx, "build panel name"),
    );
    assert!(rename.left() >= name.right(), "{rename:?} {name:?}");
    assert!(
        (f32::from(rename.center().y) - f32::from(name.center().y)).abs() < 1.5,
        "Rename {rename:?} is not level with the name {name:?}"
    );
    click_on(cx, "build rename");
    wait(cx, "the field", |cx| drawn(cx, "build rename field"));
    level(&served, cx);
}

/// The copy control of a code block of one line stands in the middle of its
/// ground.
#[gpui::test]
fn a_code_block_s_copy_control_stands_in_the_middle_of_one_line(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mail = "```\ncargo test\n```";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    let ground = text_bounds(cx, 12);
    let chips = view.read_with(cx, |v, cx| v.selection.read(cx).chips_in(12));
    let [(0, chip)] = chips[..] else {
        panic!("one block has one control: {chips:?}");
    };
    assert!(chip.size.height < ground.size.height, "{chip:?} {ground:?}");
    assert!(
        near(chip.center().y, ground.center().y),
        "{chip:?} is not in the middle of {ground:?}"
    );
}
