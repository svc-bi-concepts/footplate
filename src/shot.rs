//! The window against a fake yard, for the screenshots. `FOOTPLATE_SHOT`
//! names the state to open at; scripts/shot-linux.sh and scripts/shot-mac.sh
//! pass it through, and docs/building.md names the states. This module is a
//! debug build's alone: a release build neither compiles it nor reads the
//! variable.

use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Duration, Local};
use serde_json::{Value, json};

use crate::api::BlobRef;
use crate::fake::{Live, Posthog, Router, Yard};
use crate::yard::Env;

/// The states the window can be shot in, as `FOOTPLATE_SHOT` names them.
/// docs/building.md says what each shows, and nothing else does: a state
/// added here gets its words there, which a test asks for.
pub const STATES: &[&str] = &[
    "yardmaster",
    "crew",
    "crew-run",
    "crew-run-menu",
    "crew-run-harness",
    "crew-run-switch",
    "crew-run-unknown",
    "crew-run-waits",
    "crew-run-models",
    "crew-run-efforts",
    "crew-run-other",
    "thread",
    "column",
    "column-hover",
    "column-copy",
    "column-top",
    "older-unread",
    "plain",
    "plain-select",
    "lines",
    "run",
    "run-texts",
    "frame",
    "decide",
    "decide-blocked",
    "decide-triage",
    "decide-ask",
    "toast-done",
    "toast-fault",
    "decide-unfolded",
    "decide-run",
    "decide-many",
    "decide-ask-long",
    "decide-decline",
    "decide-no-options",
    "decide-yard",
    "decide-yard-run",
    "decide-none",
    "decide-clear",
    "decide-several",
    "decide-several-decided",
    "decide-aside",
    "decide-aside-decline",
    "decide-aside-gone",
    "decide-default",
    "decide-default-taken",
    "decide-default-change",
    "decide-files",
    "decide-files-texts",
    "decide-film",
    "decide-film-playing",
    "decide-film-filled",
    "decide-pictures",
    "decide-pictures-open",
    "decide-words",
    "teammates",
    "teammates-list",
    "teammates-invite",
    "weighty",
    "weighty-mapping",
    "held-message",
    "delivered-message",
    "hook-message",
    "weighty-trojan",
    "stopped",
    "far",
    "settings",
    "settings-appearance",
    "settings-yards",
    "settings-yards-rename",
    "yard-agents-you",
    "yard-agents-you-member",
    "settings-notifications",
    "updates-current",
    "updates-available",
    "rail-update-dot",
    "yard-connection",
    "yard-connection-edge",
    "settings-voice",
    "settings-voice-list",
    "settings-voice-microphone",
    "yard-telemetry",
    "pages",
    "pages-crew",
    "pages-held",
    "pages-edge",
    "pages-links",
    "pages-link-form",
    "pages-preedit",
    "pages-deck",
    "pages-comment-on",
    "pages-checking",
    "pages-check-failed",
    "pages-reading",
    "yard-telemetry-off",
    "yard-telemetry-reading",
    "yard-start-at-login",
    "yard-start-at-login-on",
    "yard-shell-cards",
    "yard-shell-cards-confirm",
    "yard-shell-cards-on",
    "yard-shell-cards-old",
    "yard-shell-cards-far",
    "yard-shell-cards-far-confirm",
    "yard-shell-cards-far-on",
    "yard-switches",
    "yard-general-cards-confirm",
    "voice",
    "voice-ready",
    "voice-draft",
    "reconnecting",
    "draft-over-edge",
    "page",
    "page-unset",
    "page-unset-many",
    "mail",
    "mail-files",
    "image",
    "image-menu",
    "refusal",
    "undelivered",
    "answered",
    "setup-login",
    "setup-other",
    "setup-linux",
    "setup-copy",
    "setup-making",
    "setup-agents",
    "setup-agents-installed",
    "setup-agents-gemini",
    "setup-blocked",
    "welcome",
    "welcome-make",
    "welcome-make-taken",
    "welcome-mailed",
    "welcome-code",
    "welcome-code-unsure",
    "welcome-code-wrong",
    "welcome-code-password",
    "welcome-code-ended",
    "welcome-yard",
    "welcome-connect",
    "hosted",
    "signedout",
    "away",
    "arrivals",
    "departures",
    "arrival",
    "flow",
    "line-stage-edit",
    "line-stage-review",
    "old-lines",
    "grants",
    "pairing",
    "phone",
    "edge-connect",
    "pair-ask",
    "pair-qr",
    "pair-ended",
    "secret",
    "secret-shown",
    "secret-refused",
    "secret-harness",
    "secret-harness-empty",
    "code-card",
    "code-card-address",
    "switcher",
    "switcher-shut",
    "switcher-member",
    "member-pair",
    "refs",
    "refs-default",
    "inline-ask-run",
    "inline-ask-weighty",
    "inline-ask-put",
    "inline-ask-plain",
    "inline-ask-pictures",
    "inline-ask-several",
    "inline-ask-answered",
    "inline-ask-folded",
    "inline-ask-words",
    "decisions",
    "decisions-filtered",
    "decisions-more",
    "waiting",
    "waiting-end",
    "waiting-many",
    "waiting-many-open",
    "old-waiting",
    "lines-waiting",
    "lines-waiting-end",
    "lines-help",
    "lines-first-stage",
    "lines-asked",
    "lines-panel",
    "lines-panel-moving",
    "lines-panel-turn",
    "lines-departures",
    "lines-siding",
    "lines-arrivals",
    "lines-lamps",
    "lines-flow",
    "lines-bead",
    "lines-bead-edit",
    "lines-bead-review",
    "lines-bead-reading",
    "lines-folded",
    "lines-tree",
    "lines-view-refused",
    "settings-view-refused",
    "settings-catalog-missing",
    "settings-catalog-down",
    "lines-board",
    "lines-context",
    "lines-overview",
    "lines-served",
    "build-rest",
    "build-depots",
    "build-twelve",
    "build-agent",
    "build-agent-edit",
    "build-agent-draft",
    "build-command",
    "build-command-edit",
    "build-command-proposed",
    "build-person",
    "build-person-none",
    "build-hover",
    "build-added",
    "build-prompt-edit",
    "build-prompt-review",
    "build-command-card",
    "build-role",
    "build-flow-review",
    "build-flow-saved",
    "build-flow-refused",
    "build-plus-types",
    "build-plus-ready",
    "build-plus-pick",
    "build-typed",
    "build-typed-added",
    "build-repo-review",
    "build-repo-saved",
    "build-gap",
    "build-gap-alone",
    "build-gap-apply",
    "build-gap-file",
    "build-gap-take",
    "crew-context",
    "crew-prime",
    "keys",
    "about",
    "about-missing",
    "feedback",
    "search",
    "search-done",
    "search-none",
    "search-old",
    "agents",
    "agents-pane",
    "agents-providers",
    "agents-groups",
    "agents-groups-menu",
    "agents-groups-failed",
    "agents-groups-edit",
    "agents-groups-edit-model",
    "agents-groups-edit-list",
    "agents-groups-edit-other",
    "agents-groups-edit-offers",
    "agents-routing",
    "agents-routing-new",
    "agents-routing-edit",
    "agents-routing-edit-pick",
    "agents-routing-delete",
    "agents-windows",
    "agents-models-unknown",
    "agents-models-earlier",
    "agents-needs",
    "agents-ledger",
    "agents-fresh",
    "agents-unstaged",
    "agents-menu",
    "agents-providers-menu",
    "agents-providers-refused",
    "agents-providers-remove",
    "agents-harnesses",
    "agents-harnesses-remove",
    "agents-harnesses-new",
    "reactions",
    "reactions-hover",
    "reactions-zoom",
    "letters",
    "letters-working",
    "letters-working-cut",
    "letters-blocked",
    "letters-pictures",
    "letters-picture-failed",
    "letters-sent",
    "reply",
    "replying",
    "notice",
    "drawer",
    "delivery",
    "screen",
    "screen-hosted",
    "screen-refused",
    "screen-stopped",
    "screen-wide",
    "screen-live",
    "screen-typing",
    "screen-typing-refused",
];

/// The states that write their own settings file, and refuse one that
/// stands. The shot scripts read this list (scripts/shot-states.sh): they
/// write no settings for these, which take the look from `SHOT_LOOK`, and
/// shot-linux.sh refuses them a text size, which they do not read. What
/// each writes is [`own_settings`], held to this list by a test.
pub const OWN_SETTINGS: &[&str] = &[
    "yard-connection-edge",
    "pages-edge",
    "pages-links",
    "pages-link-form",
    "yard-shell-cards-far",
    "yard-shell-cards-far-confirm",
    "yard-shell-cards-far-on",
    "page-unset",
    "page-unset-many",
    "signedout",
    "away",
    "switcher",
    "switcher-shut",
    "switcher-member",
    "member-pair",
    "screen-hosted",
];

/// Which settings a state of [`OWN_SETTINGS`] writes, each with the yards it
/// opens.
#[derive(Clone, Copy, PartialEq)]
enum OwnSettings {
    Hosted,
    Away,
    Far,
    Switcher,
    Member,
    MemberPair,
}

/// The bead the `lines-bead` shots expand, with a session at work on it.
pub(crate) const SHOT_BEAD: &str = "yd-r2";

/// The line of its text that the editor's shots change, and what they put in
/// its place.
pub(crate) const SHOT_BEAD_CHANGE: (&str, &str) = (
    "- A landing that waits says which one it waits for.",
    "- A landing that waits says which one it waits for, and since when.\n- One that was refused says why, in the yard's words.",
);

fn shot_bead(title: &str, stage: &str) -> Value {
    let body = format!(
        "**Goal:** a person sees at a glance which landings wait and what each waits for.\n\n\
         ## What to do\n\n\
         - The list is ordered by when each landing began to wait.\n\
         {}\n\
         - A press on a landing opens its bead.\n\n\
         ## Left out\n\n\
         The landings of other depots, and any change to the order from here.\n\n\
         **Done when:** the list shows as drawn, dark and light, and `sh .yardr/test` is green.",
        SHOT_BEAD_CHANGE.0
    );
    json!({"result": {
        "id": SHOT_BEAD, "title": title, "stage": stage, "depot": "yardr", "body": body,
        "now": {"session": {"group": "muse-reviewers", "kind": "claude", "model": "opus",
                            "state": "running", "started_at": "2026-10-10T09:30:00Z"}},
    }})
}

/// The settings `state` writes itself, or none where the script writes them.
/// `start_for_state` takes its branches from here, so that a test can hold
/// them to [`OWN_SETTINGS`] with no yard started and no settings written.
fn own_settings(state: &str) -> Option<OwnSettings> {
    match state {
        "signedout" | "screen-hosted" | "pages-edge" | "pages-links" | "pages-link-form" => {
            Some(OwnSettings::Hosted)
        }
        "away" => Some(OwnSettings::Away),
        "page-unset"
        | "page-unset-many"
        | "yard-connection-edge"
        | "yard-shell-cards-far"
        | "yard-shell-cards-far-confirm"
        | "yard-shell-cards-far-on" => Some(OwnSettings::Far),
        "switcher" | "switcher-shut" => Some(OwnSettings::Switcher),
        "switcher-member" => Some(OwnSettings::Member),
        "member-pair" => Some(OwnSettings::MemberPair),
        _ => None,
    }
}

/// The script under the film of `decide-film`.
const FILM_SCRIPT: &str = "0:00 The gate, at dusk.\n0:12 The shed from the north.\n0:31 The doors open.\n0:40 The lamps come on.";

/// The two drafts of `decide-files-texts`.
const WELCOME_SHORT: &str =
    "Welcome to the yard.\n\nYour first bead waits in Decide.\n\nhttps://yardr.dev/start";
const WELCOME_LONG: &str = "Welcome to the yard.\n\nThe yard keeps the work: each piece is a bead, and a bead moves along its flow from stage to stage. Agents build and review; a person decides where a card asks.\n\nYour first bead waits in Decide. Answer its card, and the yard takes it from there.\n\nhttps://yardr.dev/start";

/// A picture of a list for `decide-files`, 320 by 200 times `scale`: `look` 0
/// is the list before, 1 its rows with a stage each, 2 cards two to a line, 3
/// the names alone. Drawn here so that the shot needs no file of its own.
fn shot_layout(look: u8, scale: u32) -> Vec<u8> {
    let mut picture = image::RgbImage::from_pixel(320, 200, image::Rgb([246, 244, 239]));
    let mut fill = |x: u32, y: u32, w: u32, h: u32, colour: [u8; 3]| {
        for px in x..(x + w).min(320) {
            for py in y..(y + h).min(200) {
                picture.put_pixel(px, py, image::Rgb(colour));
            }
        }
    };
    let ink = [60, 58, 54];
    let faint = [190, 186, 178];
    let accent = [196, 98, 45];
    fill(0, 0, 320, 28, [228, 224, 216]);
    fill(12, 10, 80, 8, ink);
    match look {
        0 | 1 => {
            for row in 0..5 {
                let y = 42 + row * 30;
                fill(12, y, 120, 8, ink);
                fill(12, y + 12, 180, 5, faint);
                if look == 1 {
                    fill(250, y, 56, 12, accent);
                }
            }
        }
        2 => {
            for card in 0..4 {
                let (x, y) = (12 + (card % 2) * 152, 40 + (card / 2) * 78);
                fill(x, y, 144, 70, [255, 255, 255]);
                fill(x + 10, y + 12, 90, 8, ink);
                fill(x + 10, y + 28, 110, 5, faint);
                fill(x + 10, y + 48, 48, 10, accent);
            }
        }
        _ => {
            for row in 0..9 {
                fill(12, 40 + row * 17, 100 + (row % 3) * 20, 7, ink);
            }
        }
    }
    let (wide, high) = (320 * scale, 200 * scale);
    let picture = image::imageops::resize(&picture, wide, high, image::imageops::Nearest);
    let mut out = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("a picture in memory writes");
    out.into_inner()
}

/// The pictures of the `decide-pictures` states' ask, in its order: the first
/// four are [`shot_layout`]'s looks, and the last two the first two again.
pub(crate) fn pictures() -> Vec<BlobRef> {
    [
        "today",
        "stages",
        "cards",
        "names",
        "today-dusk",
        "stages-dusk",
    ]
    .iter()
    .zip(1u64..)
    .map(|(name, n)| BlobRef {
        hash: n.to_string().repeat(64),
        kind: "image/png".into(),
        bytes: 41984,
        name: format!("{name}.png"),
        ..BlobRef::default()
    })
    .collect()
}

/// The film of `decide-film`, as its card names it.
pub fn film() -> crate::api::BlobRef {
    crate::api::BlobRef {
        hash: FILM_HASH.into(),
        kind: "video/mp4".into(),
        bytes: 7235174,
        name: "new-shed-cut-2.mp4".into(),
        ..Default::default()
    }
}

/// A minute of ffmpeg's test picture, 1920 by 1080, with a second counter and
/// a faint beep to each second, for the states that play it: made by the
/// machine's own ffmpeg, which they need anyway.
fn made_film() -> Vec<u8> {
    let dir = tempfile::tempdir().expect("a folder for the shot's film");
    let made = dir.path().join("made.mp4");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let ffmpeg = crate::film::Tools::here(&path).map(|tools| tools.ffmpeg);
    let status = std::process::Command::new(ffmpeg.unwrap_or("ffmpeg".into()))
        .args(["-v", "error", "-nostdin"])
        .args(["-f", "lavfi", "-i", "testsrc=size=1920x1080:rate=30"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=330:beep_factor=3,volume=0.1",
        ])
        .args(["-t", "60", "-c:v", "libx264", "-preset", "ultrafast"])
        .args(["-pix_fmt", "yuv420p", "-c:a", "aac"])
        .arg(&made)
        .status();
    match status {
        Ok(status) if status.success() => std::fs::read(&made).expect("the shot's film"),
        _ => {
            eprintln!("footplate: this shot needs ffmpeg, with libx264, on the PATH");
            std::process::exit(2);
        }
    }
}

/// The `decide-film` and `decide-pictures` states' yard: an ask that is about
/// what it shows, a film or six pictures, over its question.
/// `decide-pictures-open` stands the second picture full size over the card.
/// Apart from [`populate_state`], whose frame is already near half of a
/// test's stack.
fn film_or_pictures(yard: &Yard, state: &str) {
    yard.answer(
        "UserInbox",
        r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
    );
    yard.answer("Conversation", r#"{"result": []}"#);
    yard.answer("Waiting", r#"{"result": []}"#);
    let script = "8".repeat(64);
    let (title, question, context, files) = match state {
        "decide-film" | "decide-film-playing" | "decide-film-filled" => (
            "The film of the new shed",
            "Does this cut of the film go out?",
            json!([
                "The second cut: 48 seconds, the lamps come on at the end.",
                "The first cut ran over a minute and showed the old gate."
            ]),
            json!([
                {"hash": script, "type": "text/plain; charset=utf-8", "bytes": 600, "name": "script.txt"},
                {"hash": FILM_HASH, "type": "video/mp4", "bytes": 7235174, "name": "new-shed-cut-2.mp4"},
            ]),
        ),
        _ => (
            "The depot list",
            "Do these six go on the page as they are?",
            json!(["Shot today from the last build, in the page's order."]),
            pictures()
                .iter()
                .map(|f| json!({"hash": f.hash, "type": f.kind, "bytes": f.bytes, "name": f.name}))
                .collect(),
        ),
    };
    yard.blob(&script, FILM_SCRIPT.as_bytes());
    if matches!(state, "decide-film-playing" | "decide-film-filled") && !cfg!(test) {
        yard.blob(FILM_HASH, &made_film());
    }
    for (n, picture) in (0u8..).zip(pictures()) {
        yard.blob(&picture.hash, &shot_layout(n % 4, 4));
    }
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [{
            "bead": "bead-f", "bead_title": title, "topic": "",
            "ask": 9, "question": question,
            "asker": "yardmaster", "since": "2026-10-10T10:00:00Z"}],
            "decided": []}})
        .to_string(),
    );
    yard.answer(
        "Bead",
        &json!({"result": {"id": "bead-f", "title": title,
            "body": "", "stage": "decide", "labels": [], "notes": [],
            "asks": [{"ask": 9, "to": "jo", "asker": "yardmaster",
                "since": "2026-10-10T10:00:00Z",
                "question": question, "context": context, "files": files,
                "options": [
                    {"label": "Send it", "consequence": "goes out tonight"},
                    {"label": "Another round", "consequence": "say what to change"},
                    {"label": "You decide", "consequence": "leave it to yardmaster"},
                ],
                "recommend": 1, "why": "it says what the page needs",
                "state": "open"}]}})
        .to_string(),
    );
}

/// The letters of the `letters` states: see their arm of [`populate_state`]. The
/// yard is given the pictures they name.
fn shot_letters(yard: &Yard, state: &str) -> Vec<Value> {
    let letter = |seq: u64, from: &str, text: &str, files: Vec<Value>| {
        let to = if from == "jo" { "yardmaster" } else { "jo" };
        json!({"seq": seq, "at": format!("2026-10-13T09:{seq}:00Z"), "from": from, "to": to,
               "text": text, "files": files, "read": true})
    };
    if !matches!(state, "letters-pictures" | "letters-picture-failed") {
        return vec![
            letter(
                12,
                "yardmaster",
                "The second source is merged to main. Shall I land the draft's edit too?",
                vec![],
            ),
            letter(
                13,
                "jo",
                "Yes, but wait for the gate first: the last two landings came back red on a test that only fails under load, and I would rather have one slow landing than a third round. If it is red again, file the test as its own bead and tell me which one it was.",
                vec![],
            ),
            letter(14, "yardmaster", "It is green. Landing it now.", vec![]),
            letter(15, "jo", "Thanks", vec![]),
        ];
    }
    let picture = |at: u32, width: u32, height: u32| {
        let bytes = shot_shape(at, width, height);
        let hash = format!("{at:02x}").repeat(32);
        if !(state == "letters-picture-failed" && at == 6) {
            yard.blob(&hash, &bytes);
        }
        json!({"hash": hash, "type": "image/png", "bytes": bytes.len(), "name": format!("{at}.png")})
    };
    vec![
        letter(
            12,
            "yardmaster",
            "The list, before.",
            vec![picture(1, 640, 400)],
        ),
        letter(
            13,
            "jo",
            "A wide one, a tall one and a tiny one.",
            vec![
                picture(2, 1200, 120),
                picture(3, 200, 900),
                picture(4, 32, 32),
            ],
        ),
        letter(
            14,
            "yardmaster",
            "Every screen of the run.",
            vec![
                picture(5, 640, 400),
                picture(6, 400, 640),
                picture(7, 500, 500),
                picture(8, 900, 300),
                picture(9, 320, 200),
                picture(10, 120, 700),
                picture(11, 800, 600),
            ],
        ),
    ]
}

/// A picture of the size given for the `letters-pictures` state: a frame in
/// ink along its whole edge, so that a crop would show, over a ground that
/// goes by `at`.
fn shot_shape(at: u32, width: u32, height: u32) -> Vec<u8> {
    let grounds = [[222, 208, 180], [176, 200, 214], [196, 212, 184]];
    let ground = image::Rgb(grounds[at as usize % grounds.len()]);
    let edge = (width.min(height) / 16).max(2);
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        match x < edge || y < edge || x >= width - edge || y >= height - edge {
            true => image::Rgb([60, 58, 54]),
            false => ground,
        }
    });
    let mut out = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("a picture in memory writes");
    out.into_inner()
}

/// The list the Pages shots read: the newest first once the window sorts
/// it, as a yard might send it in any order.
fn shot_page_rows(state: &str) -> String {
    // Through the edge the yard gives its operator each page's host; where
    // the check failed, the page has one too, so that one picture shows the
    // sentence over an Open that goes to it.
    let host = match state {
        "pages-edge" | "pages-links" | "pages-link-form" | "pages-check-failed" => {
            json!("p-41.yardr.page")
        }
        _ => serde_json::Value::Null,
    };
    json!({"result": [
        {"id": "pg-release", "title": "Release notes, 0.12", "originator": "jo", "version": 1,
         "published_at": "2026-11-20T09:30:00Z", "author": "assembly"},
        {"id": "pg-weekly", "title": "Weekly summary", "originator": "jo", "version": 2,
         "published_at": "2026-12-10T16:05:00Z", "author": "yardmaster", "shared": true,
         "host": host},
        {"id": "pg-mockup", "title": "Settings mockup", "originator": "jo", "version": 3,
         "published_at": "2026-12-04T11:12:00Z", "author": "muse-builders"}
    ]})
    .to_string()
}

/// The page the Pages shots show: two versions and a comment, published
/// from a bead.
fn shot_page(state: &str, page: &[u8]) -> String {
    let html = |hash: &str, bytes: u64| json!({"hash": hash, "type": "text/html; charset=utf-8", "bytes": bytes, "name": "index.html"});
    let mut current = html(&crate::fetch::sha256(page), page.len() as u64);
    if state == "pages-deck" {
        current["page_kind"] = json!("deck");
    }
    let mut comment = json!({"seq": 4, "kind": "note", "author": "jo",
        "text": "Can it show the landing times too?", "at": "2026-12-09T17:02:00Z"});
    if state == "pages-comment-on" {
        current["page_kind"] = json!("board");
        current["anchors"] = json!([
            {"id": "signup-a", "heading": "A: one step"},
            {"id": "signup-b", "heading": "B: two steps"},
            {"id": "signup-c"}
        ]);
        comment["text"] = json!("The second step can ask for the name.");
        comment["on"] = json!({"hash": "cd".repeat(32), "id": "signup-b",
            "heading": "B: two steps", "version": 1});
    }
    json!({"result": {
        "id": "pg-weekly", "title": "Weekly summary", "stage": "published", "status": "open",
        "page_from": "footplate-1wmf",
        "notes": [
            {"seq": 2, "kind": "note", "author": "yardmaster", "text": "The week in one page.",
             "at": "2026-12-09T15:40:00Z", "files": [html(&"cd".repeat(32), 14200)]},
            comment,
            {"seq": 6, "kind": "note", "author": "yardmaster",
             "text": "With the landing times, and the chart of the week.",
             "at": "2026-12-10T16:05:00Z", "files": [
                current,
                {"hash": IMAGE_HASH, "type": "image/png", "bytes": IMAGE.len(), "name": "week.png"},
                {"hash": "12".repeat(32), "type": "text/csv", "bytes": 2048, "name": "landings.csv"}
             ]}
        ]
    }})
    .to_string()
}

/// The current version's page in the Pages states: yd-hqz1's script test,
/// a kept page whose script says what its host lets it do, which draws in
/// the web view on a Mac whose WebKit is proved.
const SCRIPT_TEST: &[u8] = include_bytes!("fixtures/script-test.html");

/// The current version's page in the preedit shot: a text field that takes
/// the keys as it loads, where the window poses an input method's text in
/// progress (`Footplate::shot_preedit`).
const PAGE_FIELD: &[u8] = include_bytes!("fixtures/page-field.html");

/// The current version's page in the comment-on shot: a board of the three
/// frames its file lists.
const PAGE_BOARD: &[u8] = br#"<!doctype html><html><head><meta charset="utf-8">
<meta name="yardr:kind" content="board"><style>
body{font:14px system-ui;margin:16px;display:flex;gap:16px;background:#f7f7f6;color:#22242a}
section{flex:1;height:180px;padding:12px;background:#fff;border:1px solid #cfcfcb}
h2{font-size:15px;margin:0 0 8px}</style></head><body>
<section class="frame" id="signup-a"><h2>A: one step</h2>Address and name together.</section>
<section class="frame" id="signup-b"><h2>B: two steps</h2>The address first, then the name.</section>
<section class="frame" id="signup-c">Notes on both.</section></body></html>"#;

/// The current version's page the Pages state `state` shows.
fn shot_page_html(state: &str) -> &'static [u8] {
    match state {
        "pages-preedit" => PAGE_FIELD,
        "pages-comment-on" => PAGE_BOARD,
        _ => SCRIPT_TEST,
    }
}

/// The image in the `page`, `mail`, `image` and `image-menu` states, and its
/// hash: the yard serves the bytes, and the note or the mail names them.
const IMAGE: &[u8] = include_bytes!("fixtures/shot-page.png");
const IMAGE_HASH: &str = "ca2421063b23c6ff5739c2000b22125bea109764fff6e643eccea0c00f6fe6c3";

/// The overlay the `image` state opens with: the hash it shows, and its
/// bytes for the line while they are not there yet.
pub(crate) const IMAGE_OPEN: (&str, u64) = (IMAGE_HASH, IMAGE.len() as u64);

/// Where the `image-menu` state opens the picture's menu, in the window's
/// pixels: inside the mail's picture, where a right press on it would have
/// been. The picture stands at the same place in the thread at any window
/// size the shots take, since the thread lays out from its top left.
pub(crate) const IMAGE_MENU_AT: (f32, f32) = (600., 360.);

/// What the `draft-over-edge` state attaches: the shot page's picture, which
/// the draft draws small, with bytes after its end to 3 MB, the size of a
/// screenshot of a whole screen. A yard from before the parts takes it only
/// whole, and the edge carries no call that large.
pub(crate) fn screenshot() -> Vec<u8> {
    let mut bytes = IMAGE.to_vec();
    bytes.resize(3_000_000, 0);
    bytes
}

/// The screen the `screen` state opens with: a real Claude Code pane,
/// captured with the `SessionScreen` form, served as the call's answer.
const SCREEN_SHOT: &str = include_str!("fixtures/screen-claude.ansi");

/// The screen the `screen-wide` state opens with: that pane's words laid
/// out as a terminal 200 columns wide draws them, wrapped at its width, its
/// rules and the nudge's band drawn to its edge. The window the shots open
/// is narrower than that, so the pane scrolls sideways.
const SCREEN_WIDE_SHOT: &str = include_str!("fixtures/screen-wide.ansi");

/// The session whose screen the `screen` states open with, one
/// of the shot yard's crew.
pub(crate) const SCREEN_OPEN: &str = "yardmaster";

/// What a yard from before it served a screen down the link from its edge
/// says to one asked of it there, as it worded it: the `screen-hosted`
/// state's answer, which the pane answers with where the screen is read, in
/// no red.
const SCREEN_OVER_THE_LINK: &str = "a session's screen is not read over the link: this request came down the link from the edge. Read it on the yard's machine. The edge saw the device's token with it: remove the device and add it again (yardr user device rm).";

/// Pose the pointer on the first row's name or harness once the window
/// has drawn it.
pub(crate) fn model_tip(cell: gpui::Div, head: &str, state: &str) -> gpui::Div {
    match head {
        "Anthropic" => pointed(cell, state),
        _ => cell,
    }
}

/// Pose the pointer on the rail's gear in the `rail-update-dot` state.
pub(crate) fn gear_tip(tile: gpui::Div) -> gpui::Div {
    pointed(tile, "rail-update-dot")
}

/// `el` with the pointer on its last child in `state`, once the window has
/// drawn it. This opens the real tooltip even with the system pointer
/// parked outside the window by the shot script.
fn pointed(el: gpui::Div, state: &str) -> gpui::Div {
    if std::env::var("FOOTPLATE_SHOT").as_deref() != Ok(state) {
        return el;
    }
    el.on_children_prepainted(|bounds, window, _| {
        let Some(last) = bounds.last() else { return };
        let position = gpui::point(last.center().x, last.bottom() - gpui::px(1.));
        if window.is_window_active() && window.mouse_position() != position {
            window.on_next_frame(move |window, cx| {
                let event = gpui::MouseMoveEvent {
                    position,
                    ..Default::default()
                };
                window.dispatch_event(gpui::PlatformInput::MouseMove(event), cx);
            });
        }
    })
}

/// What the yard answers `Providers` in the Agents shots, as this yard runs
/// them: Claude Code by six groups and three crew members, Codex by two
/// groups and a crew member, Copilot, Kimi and Muse Code by two groups each,
/// every use naming the provider it burns, with the makers of those words;
/// every running kind can show its steps, and Grok can be brought in. Claude
/// Code's list times out in the two model shots, once with no earlier list
/// and once with one. The longest group name is the yard's own, which the Name
/// column holds.
fn providers_shot(state: &str) -> String {
    let timeout = "list timed out after 20s";
    let listed = json!(["fable", "opus", "sonnet"]);
    let (models, unknown, earlier) = match state {
        "agents-models-unknown" => (json!([]), timeout, ""),
        "agents-models-earlier" => (listed, "", timeout),
        _ => (listed, "", ""),
    };
    let idle = |kind: &str, label: &str, maker: &str| {
        json!({"kind": kind, "label": label, "maker": maker, "in_use": false,
            "groups": [], "crew": [], "models": [], "models_unknown": "not in use"})
    };
    let used = |name: &str, model: &str, provider: &str| json!({"name": name, "model": model, "provider": provider, "routed": true});
    json!({"result": {"kinds": [
        {"kind": "claude", "label": "Claude Code", "maker": "Anthropic", "in_use": true,
         "installed": true, "fetch": true, "ways": ["Claude subscription", "API key"],
         "signed_in": "Claude subscription",
         "groups": [
            used("builders", "opus", "claude"),
            used("keepers", "", "claude"),
            used("reviewers", "sonnet", "claude"),
            used("shapers", "fable", "claude"),
            used("workers", "", "claude"),
            used("yardr-design-visual-designers", "opus", "claude")],
         "crew": [
            used("yardmaster", "opus", "claude"),
            used("signalman", "sonnet", "claude"),
            used("shaper", "opus", "claude")],
         "models": models, "models_unknown": unknown, "models_earlier": earlier},
        {"kind": "codex", "label": "Codex", "maker": "OpenAI", "in_use": true,
         "installed": true, "fetch": true, "ways": ["ChatGPT", "API key"], "signed_in": "ChatGPT",
         "groups": [
            used("codex-builders", "gpt-5.5", "codex"),
            used("neon-reviewers", "gpt-5.5", "codex")],
         "crew": [used("lampman", "gpt-5.5", "codex")],
         "models": ["gpt-5.5", "gpt-5.5-mini"], "models_unknown": ""},
        {"kind": "copilot", "label": "Copilot", "maker": "GitHub", "in_use": true,
         "installed": true, "fetch": true, "ways": ["GitHub"], "signed_in": "GitHub",
         "groups": [
            used("copilot-reviewers", "claude-sonnet", "copilot"),
            used("copilot-workers", "gpt-5.5", "copilot")],
         "crew": [],
         "models": ["claude-sonnet", "gpt-5.5", "gemini-3-pro"], "models_unknown": ""},
        {"kind": "kimi", "label": "Kimi", "maker": "Moonshot", "in_use": true,
         "installed": true, "fetch": true, "ways": ["Moonshot", "API key"], "signed_in": "Moonshot",
         "groups": [
            used("kimi-builders", "", "kimi"),
            used("kimi-security", "kimi-k2.5", "kimi")],
         "crew": [], "models": ["kimi-k2.5"], "models_unknown": ""},
        {"kind": "muse", "label": "Muse Code", "maker": "Meta", "in_use": true,
         "installed": true, "fetch": true, "ways": ["Meta"], "signed_in": "Meta",
         "groups": [
            used("muse-builders", "", "muse"),
            used("muse-security", "muse-spark", "muse")],
         "crew": [], "models": ["muse-spark"], "models_unknown": ""},
        {"kind": "grok", "label": "Grok", "maker": "xAI", "in_use": false,
         "installed": false, "fetch": true, "ways": ["xAI API key"], "signed_in": "",
         "groups": [], "crew": [], "models": [], "models_unknown": "not in use"},
        idle("kiro", "Kiro", "AWS"),
        idle("agy", "Antigravity", "Google"),
        idle("opencode", "opencode", ""),
        idle("pi", "pi", "")],
        "providers": [
            {"name": "claude", "label": "Anthropic"},
            {"name": "codex", "label": "OpenAI"},
            {"name": "copilot", "label": "GitHub"},
            {"name": "kimi", "label": "Moonshot"},
            {"name": "muse", "label": "Meta"}]}})
    .to_string()
}

/// What the yard answers `Providers` in the `providers-fresh`,
/// `providers-unstaged` and `providers-menu` shots. Fresh: a yard that runs
/// nothing, Claude Code installed and not signed in, Codex not installed
/// with a file to fetch, and the kinds the yard cannot bring in. Unstaged:
/// Claude Code in use by two groups and the yardmaster, every group routed,
/// Codex installed and signed in by its subscription with no group a route
/// names, and Kimi signed in and run by one group no route names, which the
/// status says is paused, so that the off kind's band shows no "no stage
/// uses it yet". Menu: the same Claude Code, and Codex signed in and run by
/// two groups, which the status says are paused, over a Grok offer band to
/// show the menu over the row below without moving it.
fn providers_steps_shot(state: &str) -> String {
    let fresh = state == "agents-fresh";
    let idle = |kind: &str, label: &str, maker: &str| {
        json!({"kind": kind, "label": label, "maker": maker, "in_use": false,
            "installed": false, "fetch": false, "ways": [], "signed_in": "",
            "groups": [], "crew": [], "models": [], "models_unknown": "not in use"})
    };
    let used = |name: &str, model: &str, provider: &str, routed: bool| json!({"name": name, "model": model, "provider": provider, "routed": routed});
    let claude_ways = [
        "Claude subscription",
        "Anthropic Console (API usage billing)",
        "API key",
    ];
    let claude = match fresh {
        true => json!({"kind": "claude", "label": "Claude Code", "maker": "Anthropic",
            "in_use": false, "installed": true, "fetch": true, "ways": claude_ways,
            "signed_in": "", "groups": [], "crew": [], "models": [],
            "models_unknown": "not in use"}),
        false => json!({"kind": "claude", "label": "Claude Code", "maker": "Anthropic",
            "in_use": true, "installed": true, "fetch": true, "ways": claude_ways,
            "signed_in": "Claude subscription",
            "groups": [
                used("builders", "opus", "claude", true),
                used("reviewers", "sonnet", "claude", true)],
            "crew": [used("yardmaster", "opus", "claude", false)],
            "models": ["fable", "opus", "sonnet"], "models_unknown": ""}),
    };
    let codex = match (fresh, state == "agents-menu") {
        (true, _) => json!({"kind": "codex", "label": "Codex", "maker": "OpenAI",
            "in_use": false, "installed": false, "fetch": true,
            "ways": ["ChatGPT", "API key"], "signed_in": "", "groups": [], "crew": [],
            "models": [], "models_unknown": "not in use"}),
        (false, true) => json!({"kind": "codex", "label": "Codex", "maker": "OpenAI",
            "in_use": true, "installed": true, "fetch": true,
            "ways": ["ChatGPT", "API key"], "signed_in": "ChatGPT",
            "groups": [
                used("workers", "gpt-5.5", "codex", true),
                used("codex-reviewers", "gpt-5.5", "codex", true)],
            "crew": [], "models": ["gpt-5.5"], "models_unknown": ""}),
        (false, false) => json!({"kind": "codex", "label": "Codex", "maker": "OpenAI",
            "in_use": false, "installed": true, "fetch": true,
            "ways": ["ChatGPT", "API key"], "signed_in": "ChatGPT", "groups": [],
            "crew": [], "models": [], "models_unknown": "not in use"}),
    };
    let unstaged = state == "agents-unstaged";
    let kimi = match unstaged {
        true => json!({"kind": "kimi", "label": "Kimi", "maker": "Moonshot",
            "in_use": true, "installed": true, "fetch": true, "ways": ["Moonshot API key"],
            "signed_in": "Moonshot API key",
            "groups": [used("kimi-builders", "kimi-k2", "kimi", false)],
            "crew": [], "models": ["kimi-k2"], "models_unknown": ""}),
        false => idle("kimi", "Kimi", "Moonshot"),
    };
    let mut makers = vec![
        json!({"name": "claude", "label": "Anthropic"}),
        json!({"name": "codex", "label": "OpenAI"}),
    ];
    if unstaged {
        makers.push(json!({"name": "kimi", "label": "Moonshot"}));
    }
    let grok = if state == "agents-menu" {
        json!({"kind": "grok", "label": "Grok", "maker": "xAI", "in_use": false,
            "installed": false, "fetch": true, "ways": ["xAI API key"], "signed_in": "",
            "groups": [], "crew": [], "models": [], "models_unknown": "not in use"})
    } else {
        idle("grok", "Grok", "xAI")
    };
    json!({"result": {"kinds": [
        claude,
        codex,
        idle("copilot", "Copilot", "GitHub"),
        grok,
        kimi,
        idle("agy", "Antigravity", "Google"),
        idle("opencode", "opencode", ""),
        idle("pi", "pi", "")],
        "providers": makers}})
    .to_string()
}

/// What the yard answers `ProviderStatus` in the same shots: nothing for a
/// fresh yard, and Anthropic's plan and windows for the others, with
/// OpenAI's and both Codex groups paused in the menu's, and Kimi's one
/// group paused in the unstaged one's. Nothing needs the person.
fn provider_status_steps_shot(state: &str) -> String {
    let at = |minutes: i64| (chrono::Utc::now() + chrono::TimeDelta::minutes(minutes)).to_rfc3339();
    let window = |label: &str, used: u32, target: u32, resets: i64| {
        json!({"label": label, "used_percent": used, "target_percent": target,
            "resets_at": at(resets)})
    };
    let menu = state == "agents-menu";
    let mut limits = match state == "agents-fresh" {
        true => json!([]),
        false => json!([
            {"source": "aiquokka", "provider": "claude", "login": "ambient",
             "at": at(-3), "plan": "Max",
             "windows": [window("5h", 34, 40, 120), window("weekly", 12, 57, 60 * 52)],
             "unknown": ""}]),
    };
    let mut paused = json!([]);
    if menu {
        limits.as_array_mut().unwrap().push(json!(
            {"source": "aiquokka", "provider": "codex", "login": "ambient",
             "at": at(-3), "plan": "Plus",
             "windows": [window("5h", 0, 22, 140), window("weekly", 41, 57, 60 * 52)],
             "unknown": ""}));
        paused = json!([
            {"group": "workers", "kind": "codex"},
            {"group": "codex-reviewers", "kind": "codex"}]);
    }
    if state == "agents-unstaged" {
        paused = json!([{"group": "kimi-builders", "kind": "kimi"}]);
    }
    json!({"result": {
        "limits": limits,
        "kinds": [
            {"kind": "claude", "source": "aiquokka", "provider": "claude", "unknown": ""},
            {"kind": "codex", "source": "aiquokka", "provider": "codex", "unknown": ""},
            {"kind": "kimi", "source": "", "provider": "",
             "unknown": "no source of this yard says the limits of the kind"}],
        "paused": paused,
        "signed_out": []}})
    .to_string()
}

/// What the yard answers `Providers` in the `providers-ledger` shot, as
/// this yard stood when mckean found its rows too tall (2 Dec 2026): Claude
/// Code, Codex, Kimi and Antigravity in use, Antigravity's agent listing
/// fourteen models of about 25 chars each, which no column holds as a line.
fn providers_ledger_shot() -> String {
    let used = |name: &str, model: &str, provider: &str| json!({"name": name, "model": model, "provider": provider});
    let gemini = [
        "gemini-3-pro-preview-0611",
        "gemini-3-pro-preview-0725",
        "gemini-3-flash-preview-06",
        "gemini-3-flash-lite-0725a",
        "gemini-2.5-pro-exp-03-25x",
        "gemini-2.5-flash-thinking",
        "gemini-2.5-flash-lite-001",
        "gemini-2.5-computer-use-1",
        "claude-sonnet-4-5-thinkin",
        "claude-opus-4-1-20250805x",
        "gpt-oss-120b-medium-think",
        "gemini-3-deep-think-0819a",
        "gemini-3-pro-image-previe",
        "gemini-live-2.5-flash-pre",
    ];
    json!({"result": {"kinds": [
        {"kind": "claude", "label": "Claude Code", "maker": "Anthropic", "in_use": true,
         "groups": [
            used("builders", "opus", "claude"),
            used("reviewers", "sonnet", "claude")],
         "crew": [used("yardmaster", "opus", "claude")],
         "models": ["fable", "opus", "sonnet"], "models_unknown": ""},
        {"kind": "codex", "label": "Codex", "maker": "OpenAI", "in_use": true,
         "groups": [used("neon-reviewers", "gpt-5.5", "codex")],
         "crew": [],
         "models": ["gpt-5.5", "gpt-5.5-mini"], "models_unknown": ""},
        {"kind": "kimi", "label": "Kimi", "maker": "Moonshot", "in_use": true,
         "groups": [used("kimi-builders", "kimi-k2.5", "kimi")],
         "crew": [], "models": ["kimi-k2.5"], "models_unknown": ""},
        {"kind": "agy", "label": "Antigravity", "maker": "Google", "in_use": true,
         "groups": [used("agy-builders", "gemini-3-pro-preview-0611", "agy")],
         "crew": [], "models": gemini, "models_unknown": ""}],
        "providers": [
            {"name": "claude", "label": "Anthropic"},
            {"name": "codex", "label": "OpenAI"},
            {"name": "kimi", "label": "Moonshot"},
            {"name": "agy", "label": "Google"}]}})
    .to_string()
}

/// What the yard answers `ProviderStatus` in the `providers-ledger` shot:
/// Anthropic read under two logins, the machine's and a group's own (`env:`
/// and the hash of its key), each with its windows; OpenAI under one;
/// Moonshot's answer that tells of no window, since the provider knows of no
/// limit; and no source that reads Antigravity's. Nothing needs the person.
fn provider_status_ledger_shot() -> String {
    let at = |minutes: i64| (chrono::Utc::now() + chrono::TimeDelta::minutes(minutes)).to_rfc3339();
    let window = |label: &str, used: u32, target: u32, resets: i64| {
        json!({"label": label, "used_percent": used, "target_percent": target,
            "resets_at": at(resets)})
    };
    json!({"result": {
        "limits": [
            {"source": "aiquokka", "provider": "claude", "login": "ambient",
             "at": at(-4), "plan": "Max",
             "windows": [window("5h", 34, 40, 120), window("weekly", 61, 57, 60 * 52)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "claude",
             "login": "env:9b1e4f0c2a7d83e5f61b04c9d2e7a3f58c0b19d46e2f7a83c5d0e19b4f6a2c71",
             "at": at(-4), "plan": "Max",
             "windows": [window("5h", 12, 40, 120), window("weekly", 23, 57, 60 * 52)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "codex", "login": "ambient",
             "at": at(-2), "plan": "Pro",
             "windows": [window("5h", 41, 62, 95), window("weekly", 44, 58, 60 * 60)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "kimi", "login": "ambient",
             "at": at(-6), "plan": "", "windows": [], "unknown": ""}],
        "kinds": [
            {"kind": "claude", "source": "aiquokka", "provider": "claude", "unknown": ""},
            {"kind": "codex", "source": "aiquokka", "provider": "codex", "unknown": ""},
            {"kind": "kimi", "source": "aiquokka", "provider": "kimi", "unknown": ""},
            {"kind": "agy", "source": "", "provider": "",
             "unknown": "no source of this yard says the limits of the kind (a source with a limits key whose kinds list it: yardr source --help)"}],
        "paused": [],
        "signed_out": []}})
    .to_string()
}

/// What the yard answers `ProviderStatus` in the Providers shots, with its
/// times from now: the plans and usage windows the daemon told of Anthropic,
/// OpenAI and GitHub, each window with its target, Moonshot's answer that
/// failed, no source that reads Muse Code's, and the five groups the person
/// paused. The windows and model shots leave both logins and their
/// limits clear of needs. The model shots keep Claude under pace too,
/// so the lamp shows the model read alone.
fn provider_status_shot(state: &str) -> String {
    let at = |minutes: i64| (chrono::Utc::now() + chrono::TimeDelta::minutes(minutes)).to_rfc3339();
    let models = state.starts_with("agents-models-");
    let needs = state != "agents-windows" && !models;
    let none = "no source of this yard says the limits of the kind (a source with a limits key whose kinds list it: yardr source --help)";
    let unmapped =
        |kind: &str| json!({"kind": kind, "source": "", "provider": "", "unknown": none});
    let mapped =
        |kind: &str| json!({"kind": kind, "source": "aiquokka", "provider": kind, "unknown": ""});
    let window = |label: &str, used: u32, target: u32, resets: i64| {
        json!({"label": label, "used_percent": used, "target_percent": target,
            "resets_at": at(resets)})
    };
    let paused = |group: &str, kind: &str| json!({"group": group, "kind": kind});
    json!({"result": {
        "limits": [
            {"source": "aiquokka", "provider": "claude", "login": "ambient",
             // As this yard's source names them: a plan longer than the
             // name's cell, and a window whose label names its model too.
             "at": at(-4), "plan": "max/default_claude_max_20x",
             "windows": [
                window("weekly", if models { 41 } else { 61 }, 57, 60 * 52),
                {"label": "Weekly Fable", "model": "Fable", "used": 38, "limit": 100,
                 "target_percent": 57, "resets_at": at(60 * 52)}],
             "unknown": ""},
            {"source": "aiquokka", "provider": "codex", "login": "ambient",
             "at": at(-2), "plan": "Pro",
             "windows": [
                window("5h", if needs { 100 } else { 41 }, 62, 95),
                window("weekly", if needs { 52 } else { 44 }, 58, 60 * 60)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "copilot", "login": "ambient",
             "at": at(-31), "plan": "Pro+",
             "windows": [
                window("monthly premium", 31, 45, 60 * 24 * 16),
                window("monthly chat", 12, 45, 60 * 24 * 16),
                window("monthly code", 6, 45, 60 * 24 * 16)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "kimi", "login": "ambient",
             "at": at(-60), "plan": "", "windows": [],
             "unknown": "source aiquokka: limits command aiquokka-limits kimi --json: exit status 1; its stderr ended: no usage endpoint"}],
        "kinds": [
            mapped("claude"),
            mapped("codex"),
            mapped("copilot"),
            mapped("kimi"),
            unmapped("muse"),
            unmapped("grok"),
            unmapped("kiro"),
            unmapped("agy"),
            unmapped("opencode"),
            unmapped("pi")],
        "paused": [
            paused("codex-builders", "codex"),
            paused("kimi-builders", "kimi"),
            paused("kimi-security", "kimi"),
            paused("muse-builders", "muse"),
            paused("muse-security", "muse")],
        "signed_out": if needs {
            json!([{"kind": "claude", "at": at(-120), "crew": "shaper", "group": ""}])
        } else {
            json!([])
        }}})
    .to_string()
}

/// One provider of the held Providers frame: its word, its label, its
/// harness's label, and its groups, each with whether it is paused.
type HeldProvider = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, bool)],
);

/// The providers of yardr-design's held Providers frame (585f,
/// `directions/6-held.png`), in its order: each one's word, its label, its
/// harness's kind and label, and its groups with whether each is paused,
/// so that a shot of the `agents-providers-` states compares with the
/// frame band for band. Kimi and Muse have every group paused, and so are
/// off; crew porter runs Codex, and goes on where it is turned off.
const HELD_PROVIDERS: [HeldProvider; 6] = [
    (
        "claude",
        "Claude",
        "Claude Code",
        &[
            ("builders", false),
            ("opus-builders", false),
            ("security-heavy", false),
            ("sonnet-reviewers", false),
            ("review-security", false),
            ("drafters", false),
            ("critics", false),
        ],
    ),
    (
        "codex",
        "Codex",
        "Codex",
        &[
            ("reviewers", false),
            ("codex-builders", true),
            ("neon-reviewers", false),
            ("codex-light", false),
        ],
    ),
    (
        "copilot",
        "Copilot",
        "Copilot",
        &[("copilot-builders", false)],
    ),
    (
        "agy",
        "agy",
        "agy",
        &[
            ("agy-opus-builders", false),
            ("neon-builders", false),
            ("agy-light", false),
        ],
    ),
    (
        "kimi",
        "Kimi",
        "Kimi",
        &[("kimi-builders", true), ("kimi-security", true)],
    ),
    (
        "muse",
        "Muse",
        "Muse Code",
        &[
            ("muse-builders", true),
            ("muse-security", true),
            ("muse-wonder", true),
            ("muse-light", true),
            ("muse-drafters", true),
            ("muse-review", true),
        ],
    ),
];

/// What the yard answers `Providers` in the `agents-providers-` shots: the
/// held frame's six providers, each its harness's alone, installed and
/// signed in, with crew porter on Codex.
fn held_providers_shot() -> String {
    let kinds: Vec<Value> = HELD_PROVIDERS
        .iter()
        .map(|(kind, _, label, groups)| {
            let groups: Vec<Value> = groups
                .iter()
                .map(|(name, _)| json!({"name": name, "model": "", "provider": kind, "routed": true}))
                .collect();
            let crew = match *kind {
                "codex" => json!([{"name": "porter", "model": "", "provider": "codex"}]),
                _ => json!([]),
            };
            json!({"kind": kind, "label": label, "maker": "", "in_use": true,
                "installed": true, "fetch": true, "ways": [label, "API key"],
                "signed_in": label, "groups": groups, "crew": crew, "models": [],
                "models_unknown": ""})
        })
        .collect();
    let providers: Vec<Value> = HELD_PROVIDERS
        .iter()
        .map(|(kind, name, ..)| json!({"name": kind, "label": name}))
        .collect();
    json!({"result": {"kinds": kinds, "providers": providers}}).to_string()
}

/// What the yard answers `ProviderStatus` in the same shots, as the frame
/// has it: Claude's two weekly windows, the first over its pace; Codex's
/// and Copilot's under theirs; no source that reads agy's or Muse's limits;
/// Kimi read and telling of no window; and the frame's paused groups.
fn held_status_shot() -> String {
    let at = |minutes: i64| (chrono::Utc::now() + chrono::TimeDelta::minutes(minutes)).to_rfc3339();
    let window = |label: &str, model: &str, used: u32, target: f64, resets: i64| {
        json!({"label": label, "model": model, "used_percent": used,
            "target_percent": target, "resets_at": at(resets)})
    };
    let none = "no source of this yard says the limits of the kind (a source with a limits key whose kinds list it: yardr source --help)";
    let paused: Vec<Value> = HELD_PROVIDERS
        .iter()
        .flat_map(|(kind, _, _, groups)| {
            groups
                .iter()
                .filter(|(_, paused)| *paused)
                .map(move |(name, _)| json!({"group": name, "kind": kind}))
        })
        .collect();
    json!({"result": {
        "limits": [
            {"source": "aiquokka", "provider": "claude", "login": "ambient", "at": at(-4),
             "plan": "Max 20x",
             "windows": [window("Weekly", "", 57, 37.9, 60 * 52),
                         window("Weekly", "Fable", 34, 37.9, 60 * 52)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "codex", "login": "ambient", "at": at(-2),
             "plan": "Plus",
             "windows": [window("5h", "", 4, 29.5, 140), window("Weekly", "", 9, 17.7, 60 * 60)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "copilot", "login": "ambient", "at": at(-31),
             "plan": "Individual",
             "windows": [window("Premium", "", 7, 15.1, 60 * 24 * 16),
                         window("Chat", "", 0, 15.1, 60 * 24 * 16),
                         window("Completions", "", 0, 15.1, 60 * 24 * 16)],
             "unknown": ""},
            {"source": "aiquokka", "provider": "kimi", "login": "ambient", "at": at(-60),
             "plan": "", "windows": [], "unknown": ""}],
        "kinds": [
            {"kind": "claude", "source": "aiquokka", "provider": "claude", "unknown": ""},
            {"kind": "codex", "source": "aiquokka", "provider": "codex", "unknown": ""},
            {"kind": "copilot", "source": "aiquokka", "provider": "copilot", "unknown": ""},
            {"kind": "agy", "source": "", "provider": "", "unknown": none},
            {"kind": "kimi", "source": "aiquokka", "provider": "kimi", "unknown": ""},
            {"kind": "muse", "source": "", "provider": "", "unknown": none}],
        "paused": paused,
        "signed_out": []}})
    .to_string()
}

/// What the yard answers `Providers` in the `agents-harnesses` shots, as
/// yardr-design's frames 4 and 5 (`directions/7-accounts.html`, `harnesses`
/// and `harnesses-new`) have it, so that a shot compares with the frame band
/// for band: a full yard, with two lists of Claude Code that differ, and a
/// new one, with Claude Code alone.
fn harnesses_shot(state: &str) -> String {
    let new = state == "agents-harnesses-new";
    let low = ["low", "medium", "high"];
    let max = ["low", "medium", "high", "max"];
    let row = |id: &str, label: &str, efforts: &[&str]| json!({"id": id, "label": label, "efforts": efforts});
    let (opus, sonnet, haiku) = (
        row("claude-opus-5-6", "Opus 5.6", &max),
        row("claude-sonnet-5-6", "Sonnet 5.6", &low),
        row("claude-haiku-5-5", "Haiku 5.5", &[]),
    );
    let on = |names: &[&str]| -> Vec<Value> {
        (names.iter())
            .map(|name| json!({"name": name, "model": "", "provider": ""}))
            .collect()
    };
    let many = |n: usize| -> Vec<Value> {
        (1..=n)
            .map(|n| json!({"id": format!("model-{n}")}))
            .collect()
    };
    let claude_lists = match new {
        true => json!([{"new": true, "read_at": minutes_ago(12), "crew": ["yardmaster"],
            "rows": [opus, sonnet, haiku]}]),
        false => json!([
            {"new": true, "groups": ["builders"], "crew": ["yardmaster"],
             "read_at": minutes_ago(12), "rows": [opus, sonnet, haiku]},
            {"groups": ["reviewers", "scouts"], "read_at": minutes_ago(9),
             "rows": [sonnet, haiku]}]),
    };
    let groups = match new {
        true => Vec::new(),
        false => on(&["builders", "reviewers", "scouts"]),
    };
    let kind = |kind: &str, label: &str, maker: &str, known: &str, fetch: bool| {
        json!({"kind": kind, "label": label, "maker": maker, "known_as": known,
            "installed": false, "fetch": fetch, "ways": ["login", "API key"],
            "signed_in": "", "in_use": false, "groups": [], "crew": [], "models": [],
            "models_unknown": "not installed", "efforts": [], "lists": []})
    };
    let with = |mut kind: Value, more: Value| {
        for (key, value) in more.as_object().into_iter().flatten() {
            kind[key] = value.clone();
        }
        kind
    };
    let claude = with(
        kind("claude", "Claude Code", "Anthropic", "Claude", true),
        json!({"installed": true, "signed_in": "login", "in_use": true, "groups": groups,
            "crew": on(&["yardmaster"]), "lists": claude_lists}),
    );
    let mut codex = kind("codex", "Codex", "OpenAI", "ChatGPT", true);
    let mut opencode = with(
        kind("opencode", "opencode", "", "", true),
        json!({"ways": []}),
    );
    if !new {
        codex = with(
            codex,
            json!({"installed": true, "signed_in": "login",
                "lists": [{"new": true, "read_at": minutes_ago(30), "rows": many(9)}]}),
        );
        opencode = with(
            opencode,
            json!({"installed": true,
                "lists": [{"new": true, "read_at": minutes_ago(30), "rows": many(14)}]}),
        );
    }
    json!({"result": {"kinds": [
        claude,
        codex,
        opencode,
        kind("agy", "Antigravity", "Google", "Gemini", true),
        kind("copilot", "Copilot", "GitHub", "Copilot", true),
        kind("grok", "Grok", "xAI", "", false),
        kind("kimi", "Kimi", "Moonshot", "", false),
        kind("kiro", "Kiro", "AWS", "", false),
        kind("muse", "Muse Code", "Meta", "", false),
        kind("pi", "pi", "", "", false)],
        "providers": []}})
    .to_string()
}

/// The agent groups of yardr-design's held frame of the Agent groups page
/// (direction 3, `3-track-plan-groups.png`), in its order: each one's name,
/// harness kind, model, prompt and whether it is paused, so that a shot of
/// the `agents-groups` states compares with the frame row for row.
const FRAME_GROUPS: [(&str, &str, &str, &str, bool); 11] = [
    (
        "builders",
        "claude",
        "claude-sonnet-5-5",
        "builder.md",
        false,
    ),
    (
        "opus-builders",
        "claude",
        "claude-opus-5-5",
        "builder.md",
        false,
    ),
    (
        "agy-opus-builders",
        "agy",
        "claude-opus-5-5-high",
        "builder.md",
        false,
    ),
    ("codex-builders", "codex", "gpt-6.1-sol", "builder.md", true),
    ("copilot-builders", "copilot", "fusion", "builder.md", false),
    ("kimi-builders", "kimi", "kimi-code/k3", "builder.md", true),
    (
        "muse-builders",
        "muse",
        "muse-spark-1.3-contributor",
        "builder.md",
        true,
    ),
    ("muse-wonder", "muse", "muse-wonder-1.0", "builder.md", true),
    (
        "neon-builders",
        "agy",
        "gemini-4-neon-high",
        "builder.md",
        false,
    ),
    ("reviewers", "codex", "gpt-6-luna", "reviewer.md", false),
    (
        "security-heavy",
        "claude",
        "claude-opus-5-5",
        "review-security.md",
        false,
    ),
];

/// What the yard answers `Groups` in the `agents-groups` shots: the frame's
/// groups, a running one at a limit of 2 and a paused one at 0 with the
/// limit it was paused from.
fn frame_groups_shot() -> String {
    let groups: Vec<Value> = FRAME_GROUPS
        .iter()
        .map(|(name, kind, model, prompt, paused)| {
            let mut group = json!({"name": name, "runner": "herdr",
                "config": {"kind": kind, "model": model, "prompt": format!("roles/{prompt}")},
                "limit": if *paused { 0 } else { 2 }});
            if *paused {
                group["paused_limit"] = json!(2);
            }
            group
        })
        .collect();
    json!({ "result": groups }).to_string()
}

/// What the yard answers `Providers` in the same shots: the frame's
/// harnesses, each running its groups, and the yardmaster on Claude's; the
/// account each runs on, among them three of Anthropic's, a key and an env
/// file, as yardr-design-ww0j's frame of the page has them; Kimi installed and not signed in, so that a refused resume of
/// kimi-builders offers its sign-in. In `agents-groups-edit-list` the yard
/// keeps lists of models, and Claude's is the one builders has. In
/// `agents-groups-edit-offers` Copilot's agent lists none, and its harness
/// file offers two.
fn frame_providers_shot(state: &str) -> String {
    let kind = |kind: &str, label: &str, signed_in: &str| {
        let groups: Vec<Value> = FRAME_GROUPS
            .iter()
            .filter(|group| group.1 == kind)
            .map(|(name, _, model, ..)| {
                json!({"name": name, "model": model, "provider": kind, "routed": true})
            })
            .collect();
        // The agent's own list, which names each model once, in the order
        // the frame's groups first run them: two Claude groups run
        // claude-opus-5-5, and the Edit panel's Model list shows what the
        // yard lists.
        let mut models: Vec<&str> = Vec::new();
        for group in FRAME_GROUPS.iter().filter(|group| group.1 == kind) {
            if !models.contains(&group.2) {
                models.push(group.2);
            }
        }
        json!({"kind": kind, "label": label, "maker": label, "in_use": true,
            "installed": true, "fetch": true, "ways": [label, "API key"],
            "signed_in": signed_in, "groups": groups, "crew": [], "models": models,
            "models_unknown": ""})
    };
    let mut claude = kind("claude", "Claude Code", "Claude subscription");
    claude["crew"] =
        json!([{"name": "yardmaster", "model": "claude-opus-5-5", "provider": "claude"}]);
    let own = "your sign-in";
    let accounts: Vec<Value> = [
        ("Anthropic", "claude", "jo@example.com", "program", ""),
        (
            "Anthropic",
            "claude",
            "jo@studio.example",
            "env_file",
            "yardmaster",
        ),
        ("Anthropic", "claude", "ada's key", "key", "security-heavy"),
        (
            "GitHub",
            "copilot",
            "env file of copilot-builders",
            "env_file",
            "",
        ),
        ("Google", "agy", own, "program", ""),
        ("Meta", "muse", own, "program", ""),
        ("Moonshot", "kimi", own, "program", ""),
        ("OpenAI", "codex", own, "program", ""),
    ]
    .iter()
    .map(|(label, kind, name, way, alone)| {
        // Who is alone on an account, else its harness's other groups.
        let groups: Vec<&str> = (FRAME_GROUPS.iter())
            .filter(|group| match alone.is_empty() {
                true => group.1 == *kind && group.0 != "security-heavy",
                false => group.0 == *alone,
            })
            .map(|group| group.0)
            .collect();
        let crew: Vec<&str> = (*alone == "yardmaster")
            .then_some(*alone)
            .into_iter()
            .collect();
        json!({"provider": kind, "label": label, "kind": kind, "name": name, "way": way,
            "user": "jo", "groups": groups, "crew": crew})
    })
    .collect();
    let mut copilot = kind("copilot", "Copilot", "GitHub");
    if state == "agents-groups-edit-offers" {
        copilot["models"] = json!([]);
        copilot["offers"] = json!(["claude-sonnet-5-5", "gpt-6.1-sol"]);
    }
    if state == "agents-groups-edit-list" {
        claude["efforts"] = json!(["low", "medium", "high", "xhigh", "max"]);
        for group in claude["groups"].as_array_mut().into_iter().flatten() {
            if group["name"] == "builders" {
                group["unlisted"] = json!(["model"]);
            }
        }
        claude["lists"] = json!([{"new": true, "groups": ["builders"], "read_at": minutes_ago(4),
            "rows": [
                {"id": "claude-fable-5-2", "label": "Claude Fable 5.2"},
                {"id": "claude-opus-5-6", "label": "Claude Opus 5.6"},
                {"id": "claude-sonnet-5-6", "label": "Claude Sonnet 5.6"},
                {"id": "claude-haiku-5-5", "label": "Claude Haiku 5.5",
                 "efforts": ["low"], "effort": "low"}]}]);
    }
    json!({"result": {"kinds": [
        claude,
        kind("agy", "agy", "Google"),
        kind("codex", "Codex", "ChatGPT"),
        copilot,
        kind("kimi", "Kimi", ""),
        kind("muse", "Muse Code", "Meta")],
        "providers": [], "accounts": accounts}})
    .to_string()
}

/// What the yard answers `ProviderStatus` in the same shots: the frame's
/// paused groups, and nothing else to tell.
fn frame_status_shot() -> String {
    let paused: Vec<Value> = FRAME_GROUPS
        .iter()
        .filter(|group| group.4)
        .map(|(name, kind, ..)| json!({"group": name, "kind": kind}))
        .collect();
    json!({"result": {"limits": [], "kinds": [], "paused": paused, "signed_out": []}}).to_string()
}

/// What the yard answers `Groups` in the Agents shots, as the groups of
/// [`providers_shot`] stand in the store (by name): herdr groups on each kind
/// with their model, prompt and limit, the five of the status paused from the
/// limit they had, one on sam's login, one whose long name sets the width
/// of the names' column, and a manual group with a member and two scripts,
/// which the Agent groups entry does not list.
fn groups_shot() -> String {
    let herdr = |name: &str, kind: &str, model: &str, prompt: &str, limit: u32| {
        let mut config = json!({"kind": kind, "prompt": format!("roles/{prompt}")});
        if !model.is_empty() {
            config["model"] = json!(model);
        }
        json!({"name": name, "runner": "herdr", "config": config, "limit": limit})
    };
    let paused = |name: &str, kind: &str, model: &str, prompt: &str, was: u32| {
        let mut group = herdr(name, kind, model, prompt, 0);
        group["paused_limit"] = json!(was);
        group
    };
    let mut sam = herdr("sam-builders", "claude", "opus", "builder.md", 1);
    sam["config"]["login_for"] = json!("sam");
    json!({"result": [
        herdr("builders", "claude", "opus", "builder.md", 3),
        paused("codex-builders", "codex", "gpt-5.5", "builder.md", 2),
        herdr("copilot-reviewers", "copilot", "claude-sonnet", "reviewer.md", 1),
        herdr("copilot-workers", "copilot", "gpt-5.5", "worker.md", 1),
        {"name": "elders", "runner": "manual", "config": {}, "limit": 5,
         "members": ["mckean"]},
        herdr("footplate-windows-release-builders", "codex", "gpt-5.5", "builder.md", 1),
        {"name": "hand-out", "runner": "exec", "config": {}, "limit": 1},
        herdr("keepers", "claude", "", "keeper.md", 1),
        paused("kimi-builders", "kimi", "", "builder.md", 1),
        paused("kimi-security", "kimi", "kimi-k2.5", "review-security.md", 1),
        paused("muse-builders", "muse", "", "builder.md", 2),
        paused("muse-security", "muse", "muse-spark", "review-security.md", 1),
        herdr("neon-reviewers", "codex", "gpt-5.5", "reviewer.md", 2),
        herdr("reviewers", "claude", "sonnet", "reviewer.md", 2),
        sam,
        herdr("shapers", "claude", "fable", "shaper.md", 1),
        herdr("workers", "claude", "", "worker.md", 2),
        {"name": "yard-assembly", "runner": "exec", "config": {}, "limit": 1},
        herdr("yardr-design-visual-designers", "claude", "opus", "designer.md", 1)]})
    .to_string()
}

/// What the yard answers `Routes` in the Agents shots: the yard defaults of
/// four stages, each in the order the yard tries them, with chains that pass
/// over a paused group (`codex-builders`, `muse-builders`, `kimi-security`)
/// and one whose provider has its 5h window used up (`neon-reviewers`, on
/// Codex), two that end in the yard's own `wait`, a route with a note and
/// filters of every kind, and the route of the depot `web`'s own, two to
/// a person's group or a script alone and two seats', which name a role and
/// no stage: these five the view leaves out.
fn routes_shot() -> String {
    json!({"result": [
        {"id": "r-900", "stage": "new", "depot": "web", "group": "builders"},
        {"id": "r-160", "role": "builder", "group": "builders"},
        {"id": "r-161", "role": "reviewer", "group": "neon-reviewers",
         "else": [{"name": "reviewers"}]},
        {"id": "r-101", "stage": "new", "bead_priority": 0, "group": "builders",
         "note": "P0 reserve"},
        {"id": "r-112", "stage": "new", "label": "difficulty:3", "group": "codex-builders",
         "when": "machine.load<80",
         "else": [{"name": "builders", "when": "Weekly<target+10"},
                  {"name": "muse-builders", "when": "machine.load<80"},
                  {"name": "wait"}]},
        {"id": "r-102", "stage": "new", "group": "builders", "when": "Weekly<target+10",
         "else": [{"name": "copilot-workers"}]},
        {"id": "r-120", "stage": "review", "group": "neon-reviewers", "when": "5h<90",
         "else": [{"name": "reviewers"}, {"name": "copilot-reviewers"}]},
        {"id": "r-130", "stage": "review-security", "bead_priority": 0,
         "group": "kimi-security", "else": [{"name": "reviewers"}]},
        {"id": "r-131", "stage": "review-security", "group": "reviewers", "when": "Weekly<90",
         "else": [{"name": "wait"}]},
        {"id": "r-140", "stage": "draft", "type": "task",
         "group": "yardr-design-visual-designers"},
        {"id": "r-141", "stage": "draft", "label": "docs", "and_labels": ["eyes"],
         "originator": "sam", "group": "sam-builders",
         "note": "sam's docs beads, on sam's login"},
        {"id": "r-150", "stage": "decide", "originator": "any", "group": "elders"},
        {"id": "r-151", "stage": "approved", "group": "yard-assembly",
         "else": [{"name": "hand-out"}]}]})
    .to_string()
}

/// The machine's conditions of the frame's routes, as the yard keeps them.
const MACHINE: &str = "machine.load<80,machine.mem<90,machine.swap<80";

/// What the yard's dispatcher says of a link held by the machine's load in
/// the frame's data (82%, 585f-data's README), and of one held by Claude's
/// Weekly window against its pace (57% used, a pace of 37.9).
const LOAD_HELD: &str = "machine's load window is 82% used, the route asks under 80";
const WEEKLY_HELD: &str =
    "Claude's Weekly window is 57% used, the route asks under target 37.9% + 10";
const WEEKLY_AT_PACE: &str =
    "Claude's Weekly window is 57% used, the route asks under target 37.9%";

/// The id of the route whose ⋯ menu stands open in `agents-routing-new`:
/// the frame's third band.
pub(crate) const FRAME_ROUTE_MENU: &str = "jhbs7nzq0fwrx0tbfmwz";

/// The id of the route whose Edit links… panel stands open in
/// `agents-routing-edit`, and whose Delete route… popover in
/// `agents-routing-delete`: the frame's seventh band, its longest chain.
pub(crate) const FRAME_ROUTE_EDIT: &str = "5qkytjh1rn5s5wp4ya0g";

/// What the yard answers `Routes` in `agents-routing-new`: stage new as the
/// frame draws it (yardr-design 523084c, `directions/585f-data/`), its ten
/// yard defaults in the frame's order with what the yard says each link
/// would do now, as yardr answers it since it judges the machine's load:
/// the P0 route taken by opus-builders, the label routes held on the load
/// at 82% or paused, the difficulty routes held on Claude's Weekly window,
/// and the plain route held, its second group paused, so that a plain task
/// waits. A few more stages stand under the column, each with its plain
/// route taken or waiting.
fn frame_routes_shot() -> String {
    let link = |group: &str, state: &str, why: &str| match why.is_empty() {
        true => json!({"group": group, "state": state}),
        false => json!({"group": group, "state": state, "why": why}),
    };
    let waits = || json!({"group": "wait", "state": "waits"});
    let held_on_load = |id: &str, label: &str, group: &str| {
        json!({"id": id, "stage": "new", "label": label, "group": group, "when": MACHINE,
            "else": [{"name": "wait"}],
            "now": [link(group, "held", LOAD_HELD), waits()]})
    };
    let plain = |id: &str, stage: &str, group: &str, takes: bool| {
        let state = if takes { "takes" } else { "held" };
        let why = if takes { "" } else { WEEKLY_HELD };
        json!({"id": id, "stage": stage, "group": group, "when": "Weekly<target+10",
            "now": [link(group, state, why)]})
    };
    json!({"result": [
        {"id": "2dev93361x2kxa2zsvkv", "stage": "new", "bead_priority": 0, "originator": "any",
         "group": "opus-builders", "now": [link("opus-builders", "takes", "")]},
        held_on_load("0dmyzkegd42qe20cw625", "claude", "builders"),
        held_on_load(FRAME_ROUTE_MENU, "agy-opus", "agy-opus-builders"),
        held_on_load("w2errs8vhp6k1v17ff7d", "copilot", "copilot-builders"),
        held_on_load("zz57cwvw4z26hkr5awek", "neon", "neon-builders"),
        {"id": "0dp4m8z9h10fvkckbar7", "stage": "new", "label": "muse", "group": "muse-light",
         "when": MACHINE, "else": [{"name": "wait"}],
         "now": [link("muse-light", "paused", ""), waits()]},
        {"id": FRAME_ROUTE_EDIT, "stage": "new", "label": "difficulty:3",
         "group": "muse-wonder", "when": MACHINE,
         "else": [{"name": "opus-builders", "when": format!("Weekly<target+10,{MACHINE}")},
                  {"name": "muse-builders", "when": MACHINE}, {"name": "wait"}],
         "now": [link("muse-wonder", "paused", ""),
                 link("opus-builders", "held", &format!("{WEEKLY_HELD}; {LOAD_HELD}")),
                 link("muse-builders", "paused", ""), waits()]},
        {"id": "kdap2mbqr6321crqsbkk", "stage": "new", "label": "difficulty:2", "group": "builders",
         "when": format!("Weekly<target,{MACHINE}"),
         "else": [{"name": "muse-builders", "when": MACHINE}],
         "now": [link("builders", "held", &format!("{WEEKLY_AT_PACE}; {LOAD_HELD}")),
                 link("muse-builders", "paused", "")]},
        {"id": "kda29j3vt5pevynvs6db", "stage": "new", "label": "difficulty:1", "group": "builders",
         "when": format!("Weekly<target,{MACHINE}"),
         "else": [{"name": "muse-builders", "when": MACHINE}],
         "now": [link("builders", "held", &format!("{WEEKLY_AT_PACE}; {LOAD_HELD}")),
                 link("muse-builders", "paused", "")]},
        {"id": "0dkjgrxm4sva5hnxxthv", "stage": "new", "group": "builders",
         "when": "Weekly<target+10", "else": [{"name": "muse-builders"}],
         "now": [link("builders", "held", WEEKLY_HELD), link("muse-builders", "paused", "")]},
        {"id": "r-rev-p0", "stage": "review", "bead_priority": 0, "group": "security-heavy",
         "now": [link("security-heavy", "takes", "")]},
        {"id": "r-rev", "stage": "review", "group": "reviewers",
         "now": [link("reviewers", "takes", "")]},
        plain("r-sec", "review-security", "security-heavy", true),
        plain("r-draft", "draft", "opus-builders", false),
        plain("r-critique", "critique", "reviewers", true),
        plain("r-brainstorm", "brainstorm", "builders", false),
        plain("r-fix", "fix", "opus-builders", true)]})
    .to_string()
}

/// What the yard says to a screen asked of it in plain HTTP from another
/// machine, as it words it: the `screen-refused` state's answer, a refusal
/// of many words that stays red and has to wrap inside the pane.
const SCREEN_REFUSAL: &str = "a session's screen is taken over https only, or from the yard's own machine: this request reached the yard's listener in plain HTTP from another machine. Put the proxy or tunnel that ends TLS on the yard's machine, or Read it on the yard's machine. The device's token was sent with it and may have crossed a network in the clear: if it did, remove the device and add it again (yardr user device rm).";

/// What the yard says to a screen asked again once its session has ended:
/// the `screen-stopped` state's answer to every read but the first, which
/// keeps the lines and has the head say "Not updating".
const SCREEN_ENDED: &str = "crew member yardmaster has no pane";

/// The mail the `held-message`, `delivered-message` and `hook-message`
/// states show, as the Cloudflare worker posts it and the yard stores it:
/// long enough for its body to run over a few lines, and short of the fold.
fn held_mail() -> String {
    json!({
        "message_id": "<c0ffee@example.net>",
        "from": {"address": "ada@example.net", "name": "Ada Okoye"},
        "to": ["yardmaster@yardr.dev"],
        "subject": "The shed plans, revised",
        "date": "2026-10-13T09:40:00Z",
        "text": "Hello yardmaster,\n\nThe revised shed plans are attached. The north wall is a hand wider than the first drawing said, so the posts move. Could you tell the builders before they cut anything?\n\nThanks, Ada",
        "attachments": [{"name": "shed-plans-rev2.pdf", "size": 184320, "type": "application/pdf"}],
    })
    .to_string()
}

/// The pages in the `page` and `mail` states: the note's, which Open
/// takes to the browser, and a mail's, which Open takes there too, with
/// no run. Named, never served: the yard is asked for neither.
const PAGE_HASH: &str = "abababababababababababababababababababababababababababababababab";
const MAIL_PAGE_HASH: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";

/// The file in the `page` state: the note's third row, under its name,
/// which Open takes to the browser. Named, never served, as the pages.
const FILE_HASH: &str = "efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef";

/// The film in the `page-unset` state: a row with Play and Save, which take
/// it from the yard. Named, never served, as the file.
const FILM_HASH: &str = "5656565656565656565656565656565656565656565656565656565656565656";

/// The second and third pages in the `page-unset-many` state: the note's
/// rows beside `PAGE_HASH`, named, never served, as its pages.
const PAGE_UNSET_HASH: &str = "1212121212121212121212121212121212121212121212121212121212121212";
const PAGE_UNSET_HASH_2: &str = "3434343434343434343434343434343434343434343434343434343434343434";

/// The fake yard and its private socket directory, which go away with the
/// screenshot run.
pub(super) struct ShotYard {
    yard: std::sync::Arc<Yard>,
    directory: PathBuf,
    /// The hosted yard and the edge in front of it, for `signedout` and
    /// `screen-hosted` alone: the window opens the yard
    /// through the edge, whose session is none the edge knows for the
    /// first, and one it still knows for the others.
    edge: Option<(Yard, Router)>,
    /// The switcher's other live yards, for `switcher` and `switcher-shut`
    /// alone: adventuretime and plantime at their listeners, held from the
    /// start beside this machine.
    extra: Vec<std::sync::Arc<Yard>>,
}

impl ShotYard {
    fn start(root: &Path, state: &str) -> io::Result<(PathBuf, ShotYard)> {
        let directory = (0..1000)
            .find_map(|suffix| {
                let directory =
                    root.join(format!("footplate-shot-{}-{suffix}", std::process::id()));
                match fs::DirBuilder::new().mode(0o700).create(&directory) {
                    Ok(()) => Some(Ok(directory)),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
                    Err(error) => Some(Err(error)),
                }
            })
            .unwrap_or_else(|| {
                Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "too many screenshot yard directories",
                ))
            })?;
        let socket = directory.join("yard.sock");
        let yard = Yard::start_at(&socket);
        populate(&yard, state);
        Ok((
            socket,
            ShotYard {
                yard: std::sync::Arc::new(yard),
                directory,
                edge: None,
                extra: Vec::new(),
            },
        ))
    }
}

impl Drop for ShotYard {
    fn drop(&mut self) {
        self.yard.stop();
        for extra in &self.extra {
            extra.stop();
        }
        let _ = fs::remove_dir_all(&self.directory);
    }
}

/// The run against a fake yard serving `FOOTPLATE_SHOT`'s state, when the
/// variable names one, else the run as ever. The fake yard listens at a
/// socket of its own, and the run's socket points there, so nothing is
/// asked of the real yard. A name it does not know is refused, before any
/// window opens.
pub(super) fn start_if_asked(env: Env) -> (Env, Option<ShotYard>) {
    let state = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
    if state.is_empty() {
        return (env, None);
    }
    if !STATES.contains(&state.as_str()) {
        eprintln!(
            "footplate: FOOTPLATE_SHOT={state:?} names no state: {}",
            STATES.join(", ")
        );
        std::process::exit(2);
    }
    // The feedback shot's window sends to a capture of this machine's, held
    // for the run: a press on Send in a window left up (scripts/shot-mac.sh
    // hold) goes nowhere else. The tests start none, so none polls its port
    // for the rest of their run. The Providers shots offer Feedback beside
    // the item, to the same capture.
    if matches!(
        state.as_str(),
        "feedback"
            | "agents"
            | "agents-pane"
            | "agents-providers"
            | "agents-groups"
            | "agents-groups-menu"
            | "agents-groups-failed"
            | "agents-groups-edit"
            | "agents-groups-edit-model"
            | "agents-groups-edit-list"
            | "agents-groups-edit-other"
            | "agents-groups-edit-offers"
            | "agents-routing"
            | "agents-routing-new"
            | "agents-routing-edit"
            | "agents-routing-edit-pick"
            | "agents-routing-delete"
            | "agents-windows"
            | "agents-models-unknown"
            | "agents-models-earlier"
            | "agents-needs"
            | "agents-ledger"
            | "agents-fresh"
            | "agents-unstaged"
            | "agents-menu"
            | "agents-providers-menu"
            | "agents-providers-refused"
            | "agents-providers-remove"
            | "agents-harnesses"
            | "agents-harnesses-remove"
            | "agents-harnesses-new"
    ) {
        let _ = POSTHOG.set(Posthog::start());
    }
    // The voice shots' session is made against a stand-in for OpenAI's
    // socket, held for the run in the same way. Only the first taps the
    // button: the others show it before a tap.
    if matches!(state.as_str(), "voice" | "voice-ready" | "voice-draft") {
        let _ = TALKING.set(stand_voice());
    }
    let (env, shot) = start_for_state(env, &state);
    (env, shot)
}

/// The size a shot's window opens at, in pixels, when `SHOT_SIZE` names one
/// (`WIDTHxHEIGHT`, as scripts/shot-linux.sh takes it), else none: the window
/// opens at its usual size. The Mac's window sizes itself, since a shot there
/// drives no pointer to drag it larger; the floor shot asks for the window's
/// own minimum.
pub(super) fn window_size() -> Option<(f32, f32)> {
    size_from(&std::env::var("SHOT_SIZE").unwrap_or_default())
}

/// A size as `SHOT_SIZE` words it: two positive whole numbers joined by an
/// `x`. Anything else is none.
fn size_from(words: &str) -> Option<(f32, f32)> {
    let (width, height) = words.split_once('x')?;
    let (width, height): (u32, u32) = (width.parse().ok()?, height.parse().ok()?);
    (width > 0 && height > 0).then_some((width as f32, height as f32))
}

/// The capture the feedback shot sends to, which stands in for PostHog.
static POSTHOG: std::sync::OnceLock<Posthog> = std::sync::OnceLock::new();

/// The project the feedback shot offers, whatever the constants of the tree
/// are: that capture, with a key and a survey that are none of the real
/// ones. None in every other state.
pub(crate) fn feedback() -> Option<crate::feedback::Project> {
    crate::feedback::Project::at(POSTHOG.get()?.address(), "phc_shot", "shot-survey")
}

/// What the voice shots' session stands against: a stand-in for OpenAI's
/// Live socket on a loopback port, held for the run, as the capture of the
/// feedback shot is. The shots reach no OpenAI and no microphone, and a
/// press in a window left up (scripts/shot-mac.sh hold) goes nowhere else.
struct Talking {
    url: String,
    _socket: crate::voice::stand_in::SocketLive,
}

static TALKING: std::sync::OnceLock<Talking> = std::sync::OnceLock::new();

/// The key the voice shot's session is made with: the stand-in takes it, and
/// no OpenAI has heard of it.
pub(crate) const VOICE_KEY: &str = "sk-shot";

/// Where the voice shots' session stands, which their window starts it against
/// where it taps the Voice button (chrome.rs: the `voice` shot taps it, the
/// others leave it for a hand). None in every other state.
pub(crate) fn voice() -> Option<&'static str> {
    TALKING.get().map(|talking| talking.url.as_str())
}

/// The microphones the microphone shot's machine lists: a stand-in's, named
/// as a Mac names its own, since the names of the machine a picture is taken
/// on are no part of it. The shot's choice is the second.
pub(crate) fn inputs() -> Vec<crate::audio::Input> {
    [
        (
            "MacBook Pro Microphone",
            "coreaudio:BuiltInMicrophoneDevice",
        ),
        (
            "Studio Display Microphone",
            "coreaudio:AppleUSBAudioEngine:Apple Inc.:Studio Display:4D7",
        ),
        (
            "Jabra Evolve2 65",
            "coreaudio:AppleUSBAudioEngine:Jabra:Evolve2 65:0A4F",
        ),
    ]
    .map(|(description, id)| crate::audio::Input {
        id: id.to_string(),
        description: description.to_string(),
    })
    .into()
}

/// The stand-in for the voice shot: a socket that serves a `Live` whose
/// person asks the yardmaster a question once the session has started, and
/// after a pause asks another, so that the caption stands under the head in
/// the middle of the session the shot shows, with both asks in it: the model
/// raises no delegation, so nothing takes the words. The words come with no
/// question mark, as the transcripts of runs 3 to 6 have them: the server's
/// transcript marks none.
fn stand_voice() -> Talking {
    let live = std::sync::Arc::new(Live::start());
    // An hour on, as a session's moment stands in the window's tests: the
    // default is a past one, which would end the session as it starts.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    live.expires_at(now + 3600);
    let socket = crate::voice::stand_in::live_socket(live.clone(), &format!("Bearer {VOICE_KEY}"));
    let url = socket.url.clone();
    std::thread::spawn(move || {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while std::time::Instant::now() < until {
            if live
                .sent()
                .iter()
                .any(|event| event["type"] == "session.start")
            {
                live.person_says("What's blocking the release", 0, 1800);
                // Past the pause that ends an utterance: the second ask is
                // another, and the caption keeps the first beside it.
                live.person_says("And who owns it", 4200, 5400);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    Talking {
        url,
        _socket: socket,
    }
}

/// The run for `state`: the fake yard serves it, and the run's socket
/// points there. For `stopped`, `refusal`, `setup-login`, `setup-other`, `setup-linux`, `setup-copy`,
/// `setup-making`, `setup-agents`, `setup-agents-installed`, `setup-agents-gemini`, the `welcome` ones and `hosted` no yard listens:
/// the socket names a directory that holds none, so the window opens on a
/// yard that is down, and the switch says the stopped one is stopped. The
/// welcome shots are the first screens: the account, its form that makes one
/// (`Footplate::shot_account`), where the yard runs,
/// and the ways to one that exists, on which the refusal shot has the
/// pairing's fields open;
/// the setup shots are the first run posed (`FirstRun::shot`), most at its
/// agents: the setup-login shot at a device sign-in with its code, the
/// setup-other shot with a claude that is not Claude Code, the setup-linux
/// shot on a Linux box where one agent cannot be used, and the setup-agents
/// shots with no agent installed, with two, one signed in to, and with
/// Antigravity beside Google's older gemini, which has no row; the
/// setup-copy and setup-making shots are the step before, with herdr's
/// command to copy and with herdr being put here; the hosted shot is
/// the ways to a yard with the hosted way's fields open on it. The signedout
/// shot opens the hosted yard south through an edge that no longer knows its
/// session, so the window opens on the away screen of a yard that is signed
/// out; the screen-hosted shot opens that same yard through an edge that
/// still knows it, so the window opens on the yard, and the yard's refusal of
/// the screen (it is one from before the screen came down the link) leaves
/// the window with no Screen offered.
/// The away shot opens the yard far at its address with a device the yard no
/// longer knows, so the window opens on the away screen that offers to pair
/// again, with a way's fields open. The page-unset shots open the yard far
/// at its address with a device the yard knows, so the window opens on the
/// yard, whose web view is unset: the card's note carries one page in the
/// first and several in the second. The edge shots open that far yard with
/// the browser's address at the edge saved as its web view: the mail's row
/// carries Open in the first, and the settings stand on Connection in the
/// second.
fn start_for_state(env: Env, state: &str) -> (Env, Option<ShotYard>) {
    // The scripts go by the list: a state it has wrong would find a settings
    // file standing, or open in no look that was asked.
    let own = own_settings(state);
    if own.is_some() != OWN_SETTINGS.contains(&state) {
        eprintln!(
            "footplate: OWN_SETTINGS and own_settings (src/shot.rs) differ on whether the {state} shot writes its own settings"
        );
        std::process::exit(2);
    }
    if matches!(
        state,
        "stopped"
            | "refusal"
            | "setup-login"
            | "setup-other"
            | "setup-linux"
            | "setup-copy"
            | "setup-making"
            | "setup-agents"
            | "setup-agents-installed"
            | "setup-agents-gemini"
            | "welcome"
            | "welcome-make"
            | "welcome-make-taken"
            | "welcome-mailed"
            | "welcome-code"
            | "welcome-code-unsure"
            | "welcome-code-wrong"
            | "welcome-code-password"
            | "welcome-code-ended"
            | "welcome-yard"
            | "welcome-connect"
            | "hosted"
    ) {
        let mut env = env;
        env.socket = std::env::temp_dir().join(format!(
            "footplate-shot-{}-{state}/yard.sock",
            std::process::id()
        ));
        return (env, None);
    }
    let (socket, mut shot) = match ShotYard::start(&std::env::temp_dir(), state) {
        Ok(shot) => shot,
        Err(error) => {
            eprintln!("footplate: the screenshot yard has nowhere to listen: {error}");
            std::process::exit(1);
        }
    };
    if own == Some(OwnSettings::Hosted) {
        // The window opens south through the edge, as the sign-in-again
        // test has it: the session stands in its file, and the edge
        // knows it until it is revoked there. Signedout's is revoked,
        // so the window opens on the away screen; the hosted screen's
        // stands, so the window opens on the yard.
        let hosted = Yard::start_tcp();
        populate(&hosted, state);
        let edge = Router::start(&hosted, crate::fake::SESSION);
        if state == "signedout" {
            edge.revoke(crate::fake::SESSION);
        }
        write_hosted_settings(edge.address(), state);
        shot.edge = Some((hosted, edge));
    }
    if own == Some(OwnSettings::Away) {
        // The window opens far at its address, as the pair-again test
        // has it: the token stands in its file, and the yard knew the
        // device until its operator removed it there. The yard is held
        // beside the shot's, so its listener stands for the shot.
        let far = Yard::start_tcp();
        populate(&far, state);
        far.add_device("footplate-shot-phone");
        far.remove_device(crate::fake::TOKEN);
        write_away_settings(far.address());
        shot.extra = vec![std::sync::Arc::new(far)];
    }
    if own == Some(OwnSettings::Far) {
        // The window opens far at its address, as the away shot has it:
        // the token stands in its file, and the yard knows the device,
        // so the window opens on the yard, whose web view is unset, or,
        // in the edge states, the browser's address at the edge. The
        // yard is held beside the shot's, so its listener stands for the
        // shot.
        let far = Yard::start_tcp();
        populate(&far, state);
        // The edge's Connection is a member's: the yard names another
        // operator, so the head says the window is not it, and the
        // operator's entries are not listed.
        if state == "yard-connection-edge" {
            far.answer("Settings", r#"{"result": {"operator": "ana"}}"#);
        }
        write_far_settings(far.address(), state);
        shot.extra = vec![std::sync::Arc::new(far)];
    }
    if own == Some(OwnSettings::Switcher) {
        // The switcher's other live yards, held from the start: adventuretime
        // with two mails and one decision, plantime with twelve mails, so
        // the counts stand one and two figures in their column.
        let adventuretime = Yard::start_tcp();
        switcher_adventuretime(&adventuretime);
        let plantime = Yard::start_tcp();
        switcher_plantime(&plantime);
        write_switcher_settings(adventuretime.address(), plantime.address());
        shot.extra = vec![
            std::sync::Arc::new(adventuretime),
            std::sync::Arc::new(plantime),
        ];
    }
    if own == Some(OwnSettings::Member) {
        // The member shot's hosted yards, held from the start: an own yard
        // and a member yard of another account's behind one edge, each with
        // one mail, so the list marks the member with its operator's
        // handle beside the own yard's bare name.
        let far = Yard::start_tcp();
        populate(&far, state);
        far.answer(
            "UserInbox",
            r#"{"result": {"mail": [{"seq": 11, "from": "yardmaster", "to": "jo", "text": "From afar.", "read": false}], "unread": 1, "last": 11, "from": ["yardmaster"]}}"#,
        );
        far.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        let edge = Router::start(&far, crate::fake::SESSION);
        write_member_settings(edge.address());
        shot.edge = Some((far, edge));
    }
    if own == Some(OwnSettings::MemberPair) {
        // A member's yard of another account's behind an edge that knows
        // their session. The shot opens the settings' yards and its pair
        // this device action; the form asks for a QR the operator opened on
        // the yard's own screen. It sends no pairing request through the
        // edge, whose pairing page can read or rewrite the code and key.
        let far = Yard::start_tcp();
        populate(&far, state);
        far.answer(
            "UserInbox",
            r#"{"result": {"mail": [{"seq": 11, "from": "yardmaster", "to": "eve", "text": "From afar.", "read": false}], "unread": 1, "last": 11, "from": ["yardmaster"]}}"#,
        );
        far.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        far.answer_for(
            "GetUser",
            "name",
            "eve",
            r#"{"result": {"name": "eve", "cursor": 10, "notification_cursor": 0}}"#,
        );
        let edge = Router::start(&far, crate::fake::SESSION);
        edge.member(crate::fake::SESSION, "eve");
        write_member_pair_settings(edge.address());
        shot.edge = Some((far, edge));
    }
    if state == "reconnecting" {
        // The yard answers, the window reads it, and then its server is
        // stopped: the shot is the reconnecting state. The stop waits for
        // the window's read of the open conversation, and a breath after
        // it for the reply to land, so the shot is the conversation as
        // last seen; past half a minute it stops anyway, and the shot is
        // whatever that is. The event before the stop only marks the
        // stream as heard, so the window notices the stop at once: mail
        // read elsewhere, by nobody shown, changes nothing.
        let yard = shot.yard.clone();
        std::thread::spawn(move || {
            for _ in 0..600 {
                if !yard.asked("Conversation").is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            std::thread::sleep(std::time::Duration::from_millis(1500));
            yard.emit(
                r#"{"seq": 99, "kind": "mail_read", "data": {"reader": "nobody", "through": 0}}"#,
            );
            std::thread::sleep(std::time::Duration::from_millis(300));
            yard.stop();
        });
    }
    if state == "yard-telemetry-reading" {
        // The window opens on the yard only once the switch is read, so the
        // call is answered then and never after: the operator named again
        // has the window read it anew, and that read stays out.
        let yard = shot.yard.clone();
        std::thread::spawn(move || {
            for _ in 0..600 {
                if !yard.asked("Conversation").is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            std::thread::sleep(std::time::Duration::from_millis(1500));
            yard.stall("/call/TelemetryShow");
            yard.emit(
                r#"{"seq": 99, "kind": "setting_changed", "data": {"key": "operator", "value": "jo"}}"#,
            );
        });
    }
    if matches!(state, "pages-reading" | "lines-bead-reading") {
        // The page or the bead is asked for and not answered.
        shot.yard.stall("/call/Bead");
    }
    if state == "letters-sent" {
        // Each letter the window sends is held for a moment, put in the
        // conversation and taken, as a yard on this machine does within the
        // letter's motion.
        let yard = shot.yard.clone();
        yard.hold_calls("Mail");
        std::thread::spawn(move || {
            let mut letters = shot_letters(&yard, "letters-sent");
            for seq in 16..18 {
                while yard.calls_held("Mail") == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let text = yard.asked("Mail").last().unwrap()["text"].clone();
                letters.push(json!({"seq": seq, "at": chrono::Utc::now().to_rfc3339(),
                                    "from": "jo", "to": "yardmaster", "text": text, "read": false}));
                yard.converse("yardmaster", letters.clone());
                std::thread::sleep(std::time::Duration::from_millis(40));
                yard.release_calls("Mail");
                std::thread::sleep(std::time::Duration::from_millis(100));
                yard.hold_calls("Mail");
            }
            yard.release_calls("Mail");
        });
    }
    let mut env = env;
    env.socket = socket;
    (env, Some(shot))
}

/// The look the shot script asks for in `SHOT_LOOK`, `light` or `dark`, for
/// the states that write their own settings, so that none is left at the
/// system's own where one was asked.
fn look_asked() -> crate::theme::Look {
    look_named(&std::env::var("SHOT_LOOK").unwrap_or_default())
}

/// The look a name asks for; none, or another, is the system's own, as the
/// settings have it by default.
fn look_named(name: &str) -> crate::theme::Look {
    match name {
        "light" => crate::theme::Look::Light,
        "dark" => crate::theme::Look::Dark,
        _ => crate::theme::Look::Auto,
    }
}

/// The settings the `signedout` and `screen-hosted` shots open: the
/// hosted yard south at the edge's address, with the account it was
/// signed in as, its device token and the session in files beside them,
/// as the sign-in-again test keeps them. The shot script runs against a
/// throwaway config, which keeps no settings; where a settings file
/// already stands, the state is refused rather than overwrite it. The
/// window opens in the look the script asked for.
fn write_hosted_settings(address: &str, state: &str) {
    let Some(file) = crate::settings::file() else {
        eprintln!("footplate: the {state} shot keeps no settings without a home");
        std::process::exit(1);
    };
    if file.exists() {
        eprintln!(
            "footplate: the {state} shot writes its own settings, and {} already stands: shoot it against a throwaway config, as scripts/shot-linux.sh and scripts/shot-mac.sh do",
            file.display()
        );
        std::process::exit(2);
    }
    keep_hosted_settings(&file, address, look_asked(), state);
}

/// The hosted shots' settings, device token and session, in `file`'s
/// directory, with the window in `look`.
fn keep_hosted_settings(file: &Path, address: &str, look: crate::theme::Look, state: &str) {
    let mut south =
        crate::settings::Yard::hosted("south", address, "yard-south.token", "yard-south.session");
    south.account = crate::fake::KRATOS_EMAIL.to_string();
    crate::settings::Settings {
        look,
        ..Default::default()
    }
    .with_yard(None, south, Some(file))
    .and_then(|set| {
        set.opening("south")
            .write(file)
            .map_err(|error| error.to_string())
    })
    .unwrap_or_else(|error| {
        eprintln!("footplate: the {state} shot keeps no settings: {error}");
        std::process::exit(1);
    });
    let edge = crate::api::Address::parse(address).unwrap_or_else(|error| {
        eprintln!("footplate: the {state} shot's edge has no address: {error}");
        std::process::exit(1);
    });
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    crate::yard::token_place(&dir.join("yard-south.token"))
        .and_then(|place| place.keep(crate::fake::TOKEN, &edge))
        .unwrap_or_else(|error| {
            eprintln!("footplate: the {state} shot keeps no token: {error}");
            std::process::exit(1);
        });
    crate::yard::keep_session(&dir.join("yard-south.session"), crate::fake::SESSION, &edge)
        .unwrap_or_else(|error| {
            eprintln!("footplate: the {state} shot keeps no session: {error}");
            std::process::exit(1);
        });
}

/// The settings the `away` shot opens: the yard far at its address,
/// open, with its device token in a file beside them, as the
/// pair-again test keeps them. The shot script runs against a
/// throwaway config, which keeps no settings; where a settings file
/// already stands, the state is refused rather than overwrite it. The
/// window opens in the look the script asked for.
fn write_away_settings(address: &str) {
    let Some(file) = crate::settings::file() else {
        eprintln!("footplate: the away shot keeps no settings without a home");
        std::process::exit(1);
    };
    if file.exists() {
        eprintln!(
            "footplate: the away shot writes its own settings, and {} already stands: shoot it against a throwaway config, as scripts/shot-linux.sh and scripts/shot-mac.sh do",
            file.display()
        );
        std::process::exit(2);
    }
    keep_away_settings(&file, address, look_asked());
}

/// The `away` shot's settings and device token, in `file`'s directory, with
/// the window in `look`.
fn keep_away_settings(file: &Path, address: &str, look: crate::theme::Look) {
    crate::settings::Settings {
        look,
        ..Default::default()
    }
    .with_yard(
        None,
        crate::settings::Yard::far("far", address, "yard-far.token"),
        Some(file),
    )
    .and_then(|set| {
        set.opening("far")
            .write(file)
            .map_err(|error| error.to_string())
    })
    .unwrap_or_else(|error| {
        eprintln!("footplate: the away shot keeps no settings: {error}");
        std::process::exit(1);
    });
    let edge = crate::api::Address::parse(address).unwrap_or_else(|error| {
        eprintln!("footplate: the away shot's yard has no address: {error}");
        std::process::exit(1);
    });
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    crate::yard::token_place(&dir.join("yard-far.token"))
        .and_then(|place| place.keep(crate::fake::TOKEN, &edge))
        .unwrap_or_else(|error| {
            eprintln!("footplate: the away shot keeps no token: {error}");
            std::process::exit(1);
        });
}

/// The settings the `page-unset`, `page-unset-many` and
/// `yard-connection-edge` shots open: the yard far at its address, with
/// its device token in a file beside them, as the away shot keeps them, and
/// the yard knows the device, so the window opens on the yard. The edge
/// shots keep [`EDGE_VIEW`] as its web view. The shot script runs against a
/// throwaway config, which keeps no settings; where a settings file already
/// stands, the state is refused rather than overwrite it. The window
/// opens in the look the script asked for.
fn write_far_settings(address: &str, state: &str) {
    let Some(file) = crate::settings::file() else {
        eprintln!("footplate: the {state} shot keeps no settings without a home");
        std::process::exit(1);
    };
    if file.exists() {
        eprintln!(
            "footplate: the {state} shot writes its own settings, and {} already stands: shoot it against a throwaway config, as scripts/shot-linux.sh and scripts/shot-mac.sh do",
            file.display()
        );
        std::process::exit(2);
    }
    keep_far_settings(&file, address, look_asked(), state);
}

/// The browser's address at the edge, as the edge shots keep it for their
/// far yard's web view: the one a yard behind the edge is entered by, and
/// the name of a yard of the shot's account. The shots ask no host at it.
const EDGE_VIEW: &str = "https://my.yardr.dev/y/mac/";

/// The far shots' settings and device token, in `file`'s directory, with
/// the window in `look`.
fn keep_far_settings(file: &Path, address: &str, look: crate::theme::Look, state: &str) {
    // The edge shots' yard is entered at the edge's browser address; an
    // empty one leaves the view unset.
    let view = match state.ends_with("-edge") {
        true => EDGE_VIEW,
        false => "",
    };
    crate::settings::Yard::far("far", address, "yard-far.token")
        .with_web_view(view)
        .and_then(|yard| {
            crate::settings::Settings {
                look,
                ..Default::default()
            }
            .with_yard(None, yard, Some(file))
        })
        .and_then(|set| {
            set.opening("far")
                .write(file)
                .map_err(|error| error.to_string())
        })
        .unwrap_or_else(|error| {
            eprintln!("footplate: the {state} shot keeps no settings: {error}");
            std::process::exit(1);
        });
    let edge = crate::api::Address::parse(address).unwrap_or_else(|error| {
        eprintln!("footplate: the {state} shot's yard has no address: {error}");
        std::process::exit(1);
    });
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    crate::yard::token_place(&dir.join("yard-far.token"))
        .and_then(|place| place.keep(crate::fake::TOKEN, &edge))
        .unwrap_or_else(|error| {
            eprintln!("footplate: the {state} shot keeps no token: {error}");
            std::process::exit(1);
        });
}

/// The settings the switcher shots open: four yards in the screenshot's
/// order, adventuretime at its listener and open, this machine at the
/// shot's socket, droplet away, then plantime at its listener. Droplet
/// keeps no token, so it is never reached: the window asks nothing of the
/// network for it. The shot script runs against a throwaway config, which
/// keeps no settings; where a settings file already stands, the state is
/// refused rather than overwrite it. The window opens in the look the script
/// asked for.
fn write_switcher_settings(adventuretime_at: &str, plantime_at: &str) {
    let Some(file) = crate::settings::file() else {
        eprintln!("footplate: the switcher shot keeps no settings without a home");
        std::process::exit(1);
    };
    if file.exists() {
        eprintln!(
            "footplate: the switcher shot writes its own settings, and {} already stands: shoot it against a throwaway config, as scripts/shot-linux.sh and scripts/shot-mac.sh do",
            file.display()
        );
        std::process::exit(2);
    }
    let adventuretime = crate::settings::Yard::far(
        "adventuretime.tail5c8d.ts.net",
        adventuretime_at,
        "yard-adventuretime.token",
    );
    // This machine's yard is the shot's socket.
    let home = crate::settings::Yard::near(crate::settings::HERE, "");
    let plantime = crate::settings::Yard::far("plantime", plantime_at, "yard-plantime.token");
    let droplet =
        crate::settings::Yard::far("droplet", "https://droplet.example.net", "droplet.token");
    crate::settings::Settings {
        look: look_asked(),
        ..Default::default()
    }
    .with_yard(Some(crate::settings::HERE), adventuretime, Some(&file))
    .and_then(|set| set.with_yard(None, home, Some(&file)))
    .and_then(|set| set.with_yard(None, droplet, Some(&file)))
    .and_then(|set| set.with_yard(None, plantime, Some(&file)))
    .and_then(|set| {
        set.opening("adventuretime.tail5c8d.ts.net")
            .write(&file)
            .map_err(|error| error.to_string())
    })
    .unwrap_or_else(|error| {
        eprintln!("footplate: the switcher shot keeps no settings: {error}");
        std::process::exit(1);
    });
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    for (token, at) in [
        ("yard-adventuretime.token", adventuretime_at),
        ("yard-plantime.token", plantime_at),
    ] {
        let edge = crate::api::Address::parse(at).unwrap_or_else(|error| {
            eprintln!("footplate: the switcher shot's yard has no address: {error}");
            std::process::exit(1);
        });
        crate::yard::token_place(&dir.join(token))
            .and_then(|place| place.keep(crate::fake::TOKEN, &edge))
            .unwrap_or_else(|error| {
                eprintln!("footplate: the switcher shot keeps no token: {error}");
                std::process::exit(1);
            });
    }
}

/// The settings the `switcher-member` shot opens: this machine at the
/// shot's socket and open, an own hosted yard and a member yard of
/// another account's at the edge, with the account, its handle and which
/// of its yards each names, and the device tokens and sessions in files
/// beside them. The shot script runs against a throwaway config, which
/// keeps no settings; where a settings file already stands, the state is
/// refused rather than overwrite it. The window opens in the look the
/// script asked for, with the switcher's list standing.
fn write_member_settings(edge_at: &str) {
    let Some(file) = crate::settings::file() else {
        eprintln!("footplate: the switcher-member shot keeps no settings without a home");
        std::process::exit(1);
    };
    if file.exists() {
        eprintln!(
            "footplate: the switcher-member shot writes its own settings, and {} already stands: shoot it against a throwaway config, as scripts/shot-linux.sh and scripts/shot-mac.sh do",
            file.display()
        );
        std::process::exit(2);
    }
    let mut own =
        crate::settings::Yard::hosted("own", edge_at, "yard-own.token", "yard-own.session");
    own.account = crate::fake::KRATOS_EMAIL.to_string();
    own.handle = crate::fake::KRATOS_HANDLE.to_string();
    own.edge_yard = "airy".to_string();
    let mut south =
        crate::settings::Yard::hosted("south", edge_at, "yard-south.token", "yard-south.session");
    south.account = crate::fake::KRATOS_EMAIL.to_string();
    south.handle = crate::fake::KRATOS_HANDLE.to_string();
    south.edge_yard = "alice/lab".to_string();
    crate::settings::Settings {
        look: look_asked(),
        ..Default::default()
    }
    .with_yard(None, own, Some(&file))
    .and_then(|set| set.with_yard(None, south, Some(&file)))
    .and_then(|set| {
        set.opening(crate::settings::HERE)
            .write(&file)
            .map_err(|error| error.to_string())
    })
    .unwrap_or_else(|error| {
        eprintln!("footplate: the switcher-member shot keeps no settings: {error}");
        std::process::exit(1);
    });
    let edge = crate::api::Address::parse(edge_at).unwrap_or_else(|error| {
        eprintln!("footplate: the switcher-member shot's edge has no address: {error}");
        std::process::exit(1);
    });
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    for (token, session) in [
        ("yard-own.token", "yard-own.session"),
        ("yard-south.token", "yard-south.session"),
    ] {
        crate::yard::token_place(&dir.join(token))
            .and_then(|place| place.keep(crate::fake::TOKEN, &edge))
            .unwrap_or_else(|error| {
                eprintln!("footplate: the switcher-member shot keeps no token: {error}");
                std::process::exit(1);
            });
        crate::yard::keep_session(&dir.join(session), crate::fake::SESSION, &edge).unwrap_or_else(
            |error| {
                eprintln!("footplate: the switcher-member shot keeps no session: {error}");
                std::process::exit(1);
            },
        );
    }
}

/// The settings the member pairing shots open: this machine's yard, and a
/// member yard of another account's at the edge, open, with the account,
/// its handle and which of its yards the yard names, and the session in a
/// file beside them. No device token stands: pairing this device is what
/// the shot shows. The shot script runs against a throwaway config, which
/// keeps no settings; where a settings file already stands, the state is
/// refused rather than overwrite it. The window opens in the look the
/// script asked for.
fn write_member_pair_settings(edge_at: &str) {
    let Some(file) = crate::settings::file() else {
        eprintln!("footplate: the member pairing shots keep no settings without a home");
        std::process::exit(1);
    };
    if file.exists() {
        eprintln!(
            "footplate: the member pairing shots write their own settings, and {} already stands: shoot them against a throwaway config, as scripts/shot-linux.sh and scripts/shot-mac.sh do",
            file.display()
        );
        std::process::exit(2);
    }
    let mut south =
        crate::settings::Yard::hosted("south", edge_at, "yard-south.token", "yard-south.session");
    south.account = crate::fake::KRATOS_EMAIL.to_string();
    south.handle = crate::fake::KRATOS_HANDLE.to_string();
    south.edge_yard = "alice/lab".to_string();
    crate::settings::Settings {
        look: look_asked(),
        ..Default::default()
    }
    .with_yard(None, south, Some(&file))
    .and_then(|set| {
        set.opening("south")
            .write(&file)
            .map_err(|error| error.to_string())
    })
    .unwrap_or_else(|error| {
        eprintln!("footplate: the member pairing shots keep no settings: {error}");
        std::process::exit(1);
    });
    let edge = crate::api::Address::parse(edge_at).unwrap_or_else(|error| {
        eprintln!("footplate: the member pairing shots' edge has no address: {error}");
        std::process::exit(1);
    });
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    crate::yard::keep_session(&dir.join("yard-south.session"), crate::fake::SESSION, &edge)
        .unwrap_or_else(|error| {
            eprintln!("footplate: the member pairing shots keep no session: {error}");
            std::process::exit(1);
        });
}

/// The adventuretime yard of the `switcher` shot: jo's, with two mails
/// and one open decision, so its row carries 3 with
/// "1 decision · 2 mail" in its tooltip.
fn switcher_adventuretime(yard: &Yard) {
    populate(yard, "switcher");
    yard.answer(
        "UserInbox",
        r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "From adventuretime.", "read": false},
            {"seq": 13, "from": "assembly", "to": "jo", "text": "Assembled.", "read": false}], "unread": 2, "last": 13, "from": ["yardmaster", "assembly"]}}"#,
    );
    yard.answer(
        "UserAsks",
        r#"{"result": {"open": [
            {"bead": "bead-a", "bead_title": "Move the links", "topic": "topic:linear-out",
             "ask": 3, "question": "Move them now?", "asker": "yardmaster",
             "since": "2026-10-10T10:00:00Z"}], "decided": []}}"#,
    );
}

/// The plantime yard of the `switcher` shot: jo's, with twelve mails, so
/// its row carries 12 beside adventuretime's 3: one and two figures in the
/// counts' column.
fn switcher_plantime(yard: &Yard) {
    populate(yard, "switcher");
    let mail: Vec<_> = (0..12)
        .map(|n| {
            json!({"seq": 40 + n, "from": "yardmaster", "to": "jo",
                   "text": format!("No. {} from plantime.", n + 1), "read": false})
        })
        .collect();
    yard.answer(
        "UserInbox",
        &json!({"result": {"mail": mail, "unread": 12, "last": 51, "from": ["yardmaster"]}})
            .to_string(),
    );
    yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
}

/// The agent of `kind`, one of the four people know by a name, as doctor has it
/// where it is not installed: the name people know it by, its program, and
/// the file yardr pins for it, which goes under the home `home`.
fn missing_agent(kind: &str, home: &str) -> Value {
    let (label, maker, known_as, get) = match kind {
        "claude" => (
            "Claude Code",
            "Anthropic",
            "Claude",
            "npm install -g @anthropic-ai/claude-code (https://claude.com/claude-code)",
        ),
        "codex" => ("Codex", "OpenAI", "ChatGPT", "npm install -g @openai/codex"),
        "agy" => (
            "Antigravity",
            "Google",
            "Gemini",
            "https://antigravity.google/download",
        ),
        _ => (
            "Copilot CLI",
            "GitHub",
            "Copilot",
            "npm install -g @github/copilot",
        ),
    };
    json!({
        "program": kind, "for": "a harness a yard can be created on", "found": false,
        "optional": true, "get": get, "harness": kind, "harness_login": true,
        "label": label, "maker": maker, "known_as": known_as,
        "fetch": {"version": "1.0.0", "url": format!("https://example.com/{kind}"),
                  "sha256": "00", "size": 1, "path": format!("{home}/.local/bin/{kind}")}
    })
}

/// Doctor's answer for the `setup-agents` shots: a Mac with git and herdr,
/// and of the agents those of `installed`, which come first, as yardr has
/// them; opencode and gemini, where they are among them, have no name people
/// know them by, and gemini, which yardr has no file for, no label.
pub(crate) fn agents_doctor(installed: &[&str]) -> crate::setup::Doctor {
    let mut machine = vec![
        json!({"program": "herdr", "for": "it starts every agent in a pane of its own", "found": true,
               "path": "/usr/bin/herdr", "server": {"state": "not_running", "output": "no server"}}),
        json!({"program": "git", "for": "a depot is a git repository", "found": true, "path": "/usr/bin/git"}),
    ];
    for kind in installed {
        machine.push(json!({
            "program": kind, "for": "a harness a yard can be created on", "found": true,
            "path": format!("/usr/local/bin/{kind}"), "harness": kind}));
        let agent = machine.last_mut().expect("the agent just listed");
        if *kind == "opencode" {
            agent["label"] = json!(kind);
        } else if *kind != "gemini" {
            let missing = missing_agent(kind, "/Users/jo");
            for key in ["label", "maker", "known_as", "harness_login"] {
                agent[key] = missing[key].clone();
            }
        }
    }
    for kind in ["claude", "codex", "agy", "copilot"] {
        if !installed.contains(&kind) {
            machine.push(missing_agent(kind, "/Users/jo"));
        }
    }
    serde_json::from_value(json!({"yard": false, "machine": machine, "faults": []}))
        .expect("the setup-agents shots' doctor")
}

/// The page of the `setup-login` shot: a device sign-in with its code, and
/// the sentence to read before it.
pub(crate) fn setup_page() -> crate::setup::Page {
    crate::setup::Page {
        url: "https://auth.openai.com/codex/device".to_string(),
        code: Some("ABCD-1234".to_string()),
        note: Some(
            "First turn on the device code sign-in in ChatGPT's security settings.".to_string(),
        ),
    }
}

/// Doctor's answer for the `setup-other` shot: git and herdr installed, a
/// claude on PATH that answers its version flag as another program, in the
/// shape yardr gives it (the item itself, with what it printed and the way to
/// fetch the real one, and again among the harnesses that can be fetched), and
/// the other three agents, which can be fetched. The first run stands at the
/// agents, having fetched and run nothing, and reads the claude it fetched
/// before as standing (`FirstRun::shot`).
pub(crate) fn other_doctor() -> crate::setup::Doctor {
    let claude = json!({
        "program": "claude", "for": "a harness a yard can be created on", "found": false,
        "get": "npm install -g @anthropic-ai/claude-code (https://claude.com/claude-code)",
        "harness": "claude", "harness_login": true, "label": "Claude Code", "maker": "Anthropic",
        "known_as": "Claude",
        "fetch": {"version": "2.1.296", "url": "https://downloads.claude.ai/claude/2.1.296",
                  "sha256": "00", "size": 1, "path": "/Users/jo/.local/bin/claude",
                  "run": ["install", "2.1.296"]}
    });
    let mut other = claude.clone();
    other["path"] = json!("/usr/local/bin/claude");
    other["optional"] = json!(true);
    other["version"] = json!({"state": "not_harness", "output": "claude-tools 0.4.2"});
    serde_json::from_value(json!({
        "yard": false,
        "machine": [
            {"program": "herdr", "for": "it starts every agent in a pane of its own", "found": true,
             "path": "/usr/bin/herdr", "server": {"state": "not_running", "output": "no server"}},
            {"program": "git", "for": "a depot is a git repository", "found": true, "path": "/usr/bin/git"},
            other,
            {"program": "a harness", "for": "the agent yardr starts: a yard is created on one",
             "found": false, "get": "install one of the agents herdr starts (claude, codex, ...)",
             "any_of": [claude, missing_agent("codex", "/Users/jo")]},
            missing_agent("codex", "/Users/jo"),
            missing_agent("agy", "/Users/jo"),
            missing_agent("copilot", "/Users/jo")
        ],
        "faults": ["a harness: not on PATH"]
    }))
    .expect("the setup-other shot's doctor")
}

/// Doctor's answer for the `setup-linux` and `setup-copy` shots, as yardr
/// gives it on a Linux box: herdr there, or missing with the command to paste
/// and no file pinned for the machine (`by_hand`); git missing; and none of
/// the four agents, of which Copilot cannot be used, since the box has no
/// password store.
pub(crate) fn linux_doctor(by_hand: bool) -> crate::setup::Doctor {
    let herdr = json!({
        "program": "herdr",
        "for": "it starts every agent in a pane of its own, the yardmaster first: without it nothing runs",
        "found": !by_hand,
        "get": "curl -fsSL https://herdr.dev/install.sh | sh (more: https://herdr.dev)",
        "command": "curl -fsSL https://herdr.dev/install.sh | sh"
    });
    let mut copilot = missing_agent("copilot", "/home/jo");
    copilot["fetch"].take();
    copilot["unavailable"] = json!(
        "Copilot keeps its sign-in in the computer's password store, and this computer has none."
    );
    serde_json::from_value(json!({
        "yard": false,
        "machine": [
            herdr,
            {"program": "git",
             "for": "a depot is a git repository: beads are worked on branches, in worktrees",
             "found": false,
             "get": "https://git-scm.com/downloads (on macOS: xcode-select --install)"},
            {"program": "a harness", "for": "the agent yardr starts: a yard is created on one",
             "found": false, "get": "install one of the agents herdr starts (claude, codex, ...)"},
            missing_agent("claude", "/home/jo"),
            missing_agent("codex", "/home/jo"),
            missing_agent("agy", "/home/jo"),
            copilot
        ],
        "faults": ["herdr: not on PATH"]
    }))
    .expect("the setup-linux shot's doctor")
}

/// Both pictures use the worker's refusal, even on a Mac without bubblewrap.
pub(crate) fn view_refused() -> bool {
    matches!(
        std::env::var("FOOTPLATE_SHOT").as_deref(),
        Ok("lines-view-refused" | "settings-view-refused")
    )
}

/// What the search shot's yard finds of "notes": twelve beads of three depots,
/// open and closed mixed as the yard orders them, one with a title too long
/// for its row, a depot, a line and a crew member, and more beads than it
/// answers.
fn search_found() -> String {
    let bead = |id: &str, title: &str, depot: &str, stage: &str, status: &str| {
        json!({"id": id, "title": title, "depot": depot, "stage": stage,
               "type": "task", "status": status})
    };
    json!({"result": {
        "beads": [
            bead("yd-n0te", "Publish the release notes with the build", "yardr", "review", "open"),
            bead("yd-2xfz", "Notes keep the order they were written in", "yardr", "merged",
                 "closed"),
            bead("footplate-ios-87qs", "Draw a bead's notes under its asks", "footplate-ios",
                 "merged", "closed"),
            bead("yd-w1nt", "Proof the winter notes against the printed timetable, \
                  the fares table and the list of stations closed for the works",
                 "yardr", "siding", "open"),
            bead("footplate-nm79", "A bead's notes lose their pictures", "footplate", "merged",
                 "closed"),
            bead("yd-7d0y", "Let notes carry a file", "yardr", "merged", "closed"),
            bead("yd-51rc", "Read a session's notes at its start", "yardr", "merged", "closed"),
            bead("footplate-a509", "Say who wrote each of the notes", "footplate", "new", "open"),
            bead("yd-ex1b", "Release notes name the beads they are of", "yardr", "merged",
                 "closed"),
            bead("footplate-ios-pb2m", "Notes read aloud with their author", "footplate-ios",
                 "merged", "closed"),
            bead("yd-89zs", "Ack notes by their number", "yardr", "merged", "closed"),
            bead("footplate-ycjv", "Notes past the fold stay folded", "footplate", "merged",
                 "closed"),
        ],
        "depots": [{"name": "notes"}],
        "lines": [{"name": "default", "depot": "notes"}],
        "crew": [{"name": "notetaker"}],
        "more": 7, "cut": false,
    }})
    .to_string()
}

/// What the search shots type in the box: words of all four kinds, words
/// nothing has, and words a yard from before the call refuses.
pub(crate) fn search_words() -> Option<&'static str> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("search" | "search-done" | "search-old") => Some("notes"),
        Ok("search-none") => Some("funicular"),
        _ => None,
    }
}

/// Serves `state` from `yard`: the yard of the window's tests, with the
/// mails and the asks the state opens at.
/// A time so many minutes ago, as the yard writes one.
fn minutes_ago(minutes: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::minutes(minutes))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// What a yard that keeps lists of models answers `Providers` in the states
/// of them: opencode, whose list has two providers and a model with one
/// level, and Codex, each with the levels a model takes; the yardmaster on
/// `kind` and `model`.
fn listing_shot(kind: &str, model: &str) -> String {
    let harness = |word: &str, label: &str, efforts: Value, rows: Value| {
        let crew = match word == kind {
            true => json!([{"name": "yardmaster", "model": model, "provider": word}]),
            false => json!([]),
        };
        json!({"kind": word, "label": label, "maker": label, "in_use": word == kind,
            "installed": true, "signed_in": "jo", "burns": word, "groups": [], "crew": crew,
            "models": [], "models_unknown": "not asked", "efforts": efforts,
            "presets": [{"label": "Full access", "strong": true,
                "args": ["--dangerously-skip-permissions"],
                "description": "It runs every command with no sandbox and never asks."}],
            "lists": [{"new": true, "crew": ["yardmaster"], "read_at": minutes_ago(4),
                       "rows": rows}]})
    };
    let row = |id: &str, label: &str, whose: &str| {
        json!({"id": id, "label": label, "provider": whose,
               "efforts": ["low", "medium", "high"], "effort": "medium"})
    };
    let (claude, openai) = ("anthropic", "openai");
    let mut mini = row("openai/gpt-5.5-mini", "GPT-5.5 mini", openai);
    mini["efforts"] = json!(["medium"]);
    json!({"result": {"kinds": [
        harness("opencode", "opencode", json!(["low", "medium", "high"]), json!([
            row("anthropic/claude-fable-5-2", "Claude Fable 5.2", claude),
            row("openai/gpt-5.5", "GPT-5.5", openai),
            row("anthropic/claude-opus-5-6", "Claude Opus 5.6", claude),
            row("anthropic/claude-sonnet-5-6", "Claude Sonnet 5.6", claude),
            mini,
            row("openai/gpt-5.5-codex", "", openai)])),
        harness("codex", "Codex", json!(["low", "medium", "high"]), json!([
            {"id": "gpt-5.5", "label": "GPT-5.5",
             "efforts": ["low", "medium", "high", "xhigh", "max"], "effort": "medium"},
            {"id": "gpt-5.5-codex", "label": "GPT-5.5 Codex",
             "efforts": ["low", "medium", "high", "xhigh"], "effort": "high"}]))],
        "providers": [{"name": "codex", "label": "OpenAI"}]}})
    .to_string()
}

/// The yard of the `crew-run` states: that of `crew`, whose yardmaster runs
/// Claude Code's `claude-opus-5-6` at `high` and can be switched, with a
/// session for the line and one for sam. In `crew-run-unknown` the yard can
/// say of no kind but that which provider it burns; in `crew-run-waits`
/// a switch stands while the member works.
fn serve_crew_run(yard: &Yard, state: &str) {
    let waits = state == "crew-run-waits";
    let switch = json!({"at": "2026-10-13T09:41:00Z", "by": "jo"});
    let (kind, model, effort) = match state {
        "crew-run-models" => ("opencode", "anthropic/claude-opus-5-6", "high"),
        "crew-run-efforts" => ("codex", "gpt-5.5", "max"),
        _ => ("claude", "claude-opus-5-6", "high"),
    };
    yard.answer(
        "Crew",
        &json!({"result": [
            {"name": "assembly", "enabled": true, "state": "stopped"},
            {"name": "yardmaster", "enabled": true, "state": "running",
             "status": if waits { "working" } else { "idle" },
             "kind": kind, "model": model, "effort": effort,
             "switch": if waits { switch } else { Value::Null },
             "runs": {"args": ["--dangerously-skip-permissions"],
                "fallback_model": "claude-sonnet-5-6",
                "logins": [{"user": "", "way": "program", "account": "jo@yard.example"},
                           {"user": "sam", "way": "env_file", "account": "sam@yard.example"}]}},
            {"name": "brakeman", "enabled": true, "state": "running", "status": "idle"}]})
        .to_string(),
    );
    if matches!(state, "crew-run-models" | "crew-run-efforts") {
        return yard.answer("Providers", &listing_shot(kind, model));
    }
    let burns = match state {
        "crew-run-unknown" => "",
        _ => "codex",
    };
    yard.answer(
        "Providers",
        &json!({"result": {"kinds": [
            {"kind": "claude", "label": "Claude Code", "maker": "Anthropic", "in_use": true,
             "installed": true, "signed_in": "Claude subscription", "burns": "claude",
             "groups": [], "crew": [{"name": "yardmaster", "model": "claude-opus-5-6",
                "provider": "claude"}],
             "models": ["claude-fable-5-2", "claude-opus-5-6", "claude-sonnet-5-6",
                "claude-haiku-5-5"],
             "efforts": ["low", "medium", "high", "xhigh", "max"],
             "presets": [
                {"label": "Asks before it acts", "strong": false, "args": [],
                 "description": "It stops and asks before a command or an edit."},
                {"label": "Never asks", "strong": true, "args": ["--dangerously-skip-permissions"],
                 "description": "It runs every command and edit without asking."}]},
            {"kind": "codex", "label": "Codex", "maker": "OpenAI", "in_use": false,
             "installed": true, "signed_in": "", "burns": burns, "groups": [], "crew": [],
             "models": [], "offers": ["gpt-5.5"], "efforts": ["low", "medium", "high"],
             "presets": [
                {"label": "Reads only", "strong": false, "args": ["-s", "read-only"],
                 "description": "It reads the files and asks before anything else."},
                {"label": "Full access", "strong": true,
                 "args": ["--dangerously-bypass-approvals-and-sandbox"],
                 "description": "It runs every command with no sandbox and never asks."}]},
            {"kind": "kimi", "label": "Kimi", "maker": "Moonshot AI", "in_use": false,
             "installed": true, "signed_in": "Kimi", "burns": "", "groups": [], "crew": [],
             "models": [], "offers": ["kimi-k2.5"], "efforts": [], "presets": []}],
            "providers": [{"name": "claude", "label": "Anthropic"},
                          {"name": "codex", "label": "OpenAI"}]}})
        .to_string(),
    );
}

/// The yard of a state. A `crew-run` one is the crew's with more served over
/// it, one after the other and not from within [`populate_state`]: its frame
/// is near half of a test's stack in a debug build, so it never calls itself.
fn populate(yard: &Yard, state: &str) {
    if state.starts_with("crew-run") {
        populate_state(yard, "crew");
        return serve_crew_run(yard, state);
    }
    populate_state(yard, state);
}

fn populate_state(yard: &Yard, state: &str) {
    let overview = state == "lines-overview";
    let state = if overview { "lines-context" } else { state };
    if state == "lines-context" {
        crate::window::home::serve_beads(yard);
    }
    // These shots differ only in what the window opens over the same yard.
    let state = match state {
        "lines-lamps" => "lines-arrivals",
        "lines-bead"
        | "lines-bead-edit"
        | "lines-bead-review"
        | "lines-bead-reading"
        | "lines-folded"
        | "lines-view-refused"
        | "settings-view-refused" => "lines-flow",
        _ => state,
    };
    // As the window's tests have it (window::tests::a_yard_of_jo): jo is
    // the yard's operator, and the login name is no user of it, so the
    // window is for jo whatever it runs as.
    yard.answer("Head", r#"{"result": 20}"#);
    yard.answer(
        "Crew",
        r#"{"result": [{"name": "assembly", "enabled": true, "state": "stopped"},
                       {"name": "yardmaster", "enabled": true, "state": "running", "status": "idle"}]}"#,
    );
    yard.answer(
        "Peers",
        r#"{"result": [{"name": "north", "send": ["mail"], "receive": ["mail"],
            "said": {"roster": [{"name": "clerk", "kind": "crew", "role": "Keeps the books", "mail": true}], "at": "2026-10-08T09:30:00Z"}}]}"#,
    );
    yard.answer(
        "Users",
        r#"{"result": [{"name": "jo", "cursor": 5, "notification_cursor": 0}]}"#,
    );
    yard.answer(
        "GetUser",
        r#"{"result": {"name": "jo", "cursor": 5, "notification_cursor": 0}}"#,
    );
    // The login name is refused once, as the window's tests have it: a
    // client of the socket asks after it, and falls back to the
    // operator. At an address the token says who the window is for, and
    // that read is not refused: the first load opens the window instead
    // of the follower's retry.
    if !yard.at_listener() {
        yard.answer_once_status(
            "GetUser",
            200,
            r#"{"error": {"code": "not-found", "message": "user: not found"}}"#,
        );
    }
    yard.answer(
        "Settings",
        if state == "yard-agents-you-member" {
            r#"{"result": {"operator": "mckean"}}"#
        } else {
            r#"{"result": {"operator": "jo"}}"#
        },
    );
    yard.answer("AckUserInbox", "{}");
    yard.answer(
        "UserNotifications",
        r#"{"result": {"notifications": [], "unread": 0, "last": 0}}"#,
    );
    yard.answer("AckUserNotifications", "{}");
    yard.answer("Mail", "{}");
    yard.answer(
        "MailPeer",
        r#"{"result": {"peer": "north", "kind": "mail", "at": "2026-10-08T09:30:00Z"}}"#,
    );
    // A shot takes no pick, but the cards stand open: what one would call.
    yard.answer("AnswerAsk", "{}");
    yard.answer("AddNote", "{}");
    yard.answer("DeferAsk", "{}");
    yard.answer("DeclineAsk", "{}");
    // The arrivals board every state but old-lines loads: three rows
    // in served order, one with an amber remark, one with none, and one
    // with a red remark and no expected arrival. The window counts it
    // in the arrivals row; the departures state draws the rows flat in
    // this order. Old-lines serves neither call, so the yard answers
    // no such method to both, as a yardr from before the Lines view.
    if state != "old-lines" {
        yard.answer(
            "Arrivals",
            &json!({"result": {"rows": [
            {"bead": "yd-zulu", "title": "Zulu's late turn",
             "platform": "draft", "line": "yardr", "expected": "5h–8h",
             "remark": "late", "tone": "amber"},
            {"bead": "yd-alpha", "title": "Alpha moves first",
             "platform": "review", "line": "yardr", "expected": "20m–35m",
             "remark": "", "tone": "none"},
            {"bead": "footplate-p512", "title": "The sign-in's password label",
             "platform": "new", "line": "footplate", "expected": "—",
             "remark": "held by jo", "tone": "red", "held_by": "jo"},
        ], "platforms": ["new", "review", "draft"]}})
            .to_string(),
        );
        // The flows view every state but old-lines loads: the three arrivals
        // travelling, yardr's two on its default flow's turn and quiet stages,
        // footplate's one on a fault stage, each stage with its terminal
        // flag and its routed group's seats. The window counts the totals
        // in the timetable's rows.
        yard.answer(
            "Flows",
            &json!({"result": {
                "travelling": 3,
                "depots": [
                    {"name": "yardr", "kind": "git", "travelling": 2, "flows": [
                        {"name": "default", "type": "", "source": "store", "stages": [
                            {"stage": "new", "group": "muse-builders", "human": false,
                             "lamp": "turn", "terminal": false, "limit": 3, "taken": 2,
                             "beads": [
                                {"bead": "yd-zulu", "title": "Zulu's late turn",
                                 "expected": "5h–8h", "remark": "late",
                                 "tone": "amber", "working": false}]},
                            {"stage": "review", "group": "mckean", "human": true,
                             "lamp": "none", "terminal": false, "limit": 1, "taken": 0,
                             "beads": [
                                {"bead": "yd-alpha", "title": "Alpha moves first",
                                 "expected": "20m–35m", "remark": "",
                                 "tone": "none", "working": false}]},
                        ]},
                    ], "elsewhere": []},
                    {"name": "footplate", "kind": "git", "travelling": 1, "flows": [
                        {"name": "default", "type": "", "source": "store", "stages": [
                            {"stage": "new", "group": "muse-builders", "human": false,
                             "lamp": "fault", "terminal": false, "limit": 2, "taken": 1,
                             "beads": [
                                {"bead": "footplate-p512",
                                 "title": "The sign-in's password label",
                                 "expected": "—", "remark": "held by jo",
                                 "tone": "red", "held_by": "jo",
                                 "working": false}]},
                        ]},
                    ], "elsewhere": []},
                ],
                "unassigned": [],
            }})
            .to_string(),
        );
        // The grants every state but old-lines loads: none, but for the
        // grants state, which holds a read, an update and an `--as` grant,
        // and a source's named read call and update call.
        // Old-lines serves none of the three calls, as a yardr from before
        // them all.
        if state != "grants" {
            yard.answer("SourceGrants", r#"{"result": []}"#);
        }
        // The teammates every state loads: none, but for the
        // teammates-list state, which holds a paired and a waiting
        // teammate.
        if !matches!(state, "teammates-list" | "teammates-invite") {
            yard.answer("Teammates", r#"{"result": []}"#);
        }
        // The pairing every state loads: none open, but for the pairing
        // state, which holds one for jo's iphone with its code, expiry
        // and QR string.
        if state != "pairing" {
            yard.answer(
                "DevicePairState",
                r#"{"error": {"code": "not-found", "message": "an open device pairing: not found"}}"#,
            );
        }
        // The line the drawer reads: yardr's flows named by their source —
        // a store flow, a pack's, a repository's and a directory's — with an
        // exec stage's cmd whole, a prompt and a labelled yard-wide rule
        // under Other rules. The stage file shots open the drawer on the
        // pack's flow, whose `new` file the yard warns of.
        if matches!(
            state,
            "lines-served" | "line-stage-edit" | "line-stage-review"
        ) {
            // The stage files of the pack's flow and the repository's
            // stage: the yard's own copy, which the pack's `new` was
            // saved over once (its digest and the text it replaced stand
            // in the read) and whose empty `## Ask` the yard warns of, and
            // the repository's, which is copied into the yard before its
            // stages edit.
            let managed_new = "A builder implements the bead here, on branch `yard/<bead>` in the bead's own worktree.\n\nBefore the bead leaves as `done`:\n\n- the work is committed on the branch, and the depot's test command passes\n  on the last commit;\n- a note on the bead says what changed and what was verified.\n\nOutcomes: `done` → review · `question` → decide\n\n## Ask\n";
            let managed_prior = "A builder implements the bead here, on branch `yard/<bead>`.\n\nBefore the bead leaves as `done`:\n\n- the work is committed on the branch, and the depot's test command passes\n  on the last commit.\n\nOutcomes: `done` → review · `question` → decide\n";
            let repo_new = "A new bead waits here until someone has read it and shaped it.\n\nOutcomes: `done` → build\n";
            let line = json!({"result": {"depot": "yardr", "kind": "git", "flows": [
                    {"name": "default", "type": "", "source": "store", "stages": [
                        {"stage": "new", "next": ["review"], "outcomes": [{"name": "done", "to": "review"}],
                         "route": {"id": "r-1", "scope": "this depot's own",
                           "filters": {"type": "", "labels": [], "priority": "", "originator": ""},
                           "chain": [{"name": "builders", "runner": "herdr", "kind": "claude", "model": "opus",
                             "prompt": {"path": "/home/jo/.yardr/roles/builders.c34328a2b18796ffa525e37ab5a91bb12a4c43108f583a5fce0e2a4a92f83be1.md",
                                        "source": "file",
                                        "found": "/home/jo/.yardr/roles/builders.c34328a2b18796ffa525e37ab5a91bb12a4c43108f583a5fce0e2a4a92f83be1.md",
                                        "text": "Build the thing.\nRun the depot's test command before handing on.\n",
                                        "digest": "c34328a2b18796ffa525e37ab5a91bb12a4c43108f583a5fce0e2a4a92f83be1",
                                        "carriable": true}}], "limit": 3},
                         "other_routes": [{"id": "r-2", "scope": "yard-wide",
                           "filters": {"type": "task", "labels": ["eyes"], "priority": "P0-P1", "originator": "any"},
                           "group": "reviewers"}],
                         "open": 1, "stage_file": {"path": ".yardr/flows/default/new.md", "text": "Start here.\n"}},
                        {"stage": "review", "next": ["merged"], "terminal": false,
                         "route": {"id": "r-3", "scope": "yard-wide",
                           "filters": {"type": "", "labels": [], "priority": "", "originator": "any"},
                           "chain": [{"name": "assembly", "when": "Weekly<80", "runner": "exec", "cmd": "scripts/merge-local --fast"}],
                           "limit": 1},
                         "other_routes": [], "open": 0},
                        {"stage": "merged", "next": [], "terminal": true, "other_routes": [], "open": 0}]},
                    {"name": "managed", "type": "", "source": "pack starter", "stages": [
                        {"stage": "new", "next": ["review"], "terminal": false,
                         "route": {"id": "r-4", "scope": "yard-wide",
                           "filters": {"type": "", "labels": [], "priority": "", "originator": ""},
                           "chain": [{"name": "people", "runner": "manual", "members": ["jo"]}], "limit": 1},
                         "other_routes": [], "open": 0,
                         "stage_file": {"path": "/home/jo/.yardr/flows/managed/new.md",
                           "text": managed_new, "digest": crate::fake::digest(managed_new),
                           "prior_text": managed_prior, "prior_digest": crate::fake::digest(managed_prior),
                           "warning": "/home/jo/.yardr/flows/managed/new.md: the ## Ask section is empty"}},
                        {"stage": "review", "next": ["merged"], "terminal": false,
                         "route": {"id": "r-5", "scope": "yard-wide",
                           "filters": {"type": "", "labels": [], "priority": "", "originator": ""},
                           "chain": [{"name": "people", "runner": "manual", "members": ["jo"]}], "limit": 1},
                         "other_routes": [], "open": 0},
                        {"stage": "merged", "next": [], "terminal": true, "other_routes": [], "open": 0}]},
                    {"name": "repo", "type": "", "source": "repo@abcdef0", "stages": [
                        {"stage": "new", "next": [], "terminal": false, "other_routes": [], "open": 0,
                         "stage_file": {"path": ".yardr/flows/default/new.md",
                           "text": repo_new, "digest": crate::fake::digest(repo_new)}}]},
                    {"name": "dirflow", "type": "", "source": "repo (directory)", "directory": "/home/jo/notes", "stages": [
                        {"stage": "inbox", "next": [], "terminal": false, "other_routes": [], "open": 0}]},
                ], "crew": [{"name": "yardmaster", "prompt": {"path": "/home/jo/.yardr/roles/yardmaster.md",
                              "source": "file", "found": "/home/jo/.yardr/roles/yardmaster.md",
                              "text": "Mind the yard.\n", "carriable": true}},
                            {"name": "signalman"}]}});
            yard.answer_for("Line", "depot", "yardr", &line.to_string());
        }
        // The Build shots read yardr's line: its default flow, drawn as
        // the track, and two more of the flows the timetable lists.
        if builds(state) {
            yard.answer_for("Line", "depot", "yardr", &build_line(state).to_string());
            yard.answer("ReadyStages", &ready_stages().to_string());
        }
        // The flow someone else saved since it was read.
        if state == "build-flow-refused" {
            yard.answer("PutDepotFlow", r#"{"error": {"code": "error", "message": "the flow of yardr is not as it was read: review was changed since, so nothing is saved: read the Line again"}}"#);
        }
        // The repository a yard follows until its first save.
        if state.starts_with("build-repo-") {
            yard.repository(
                "yardr",
                BUILD_REPO_COMMIT,
                &[
                    (".yardr/flows/default/review.md", BUILD_REVIEW_FILE),
                    (".yardr/flows/default/approved.md", BUILD_APPROVED_FILE),
                    (".yardr/flows/default.flow", BUILD_REPO_FLOW),
                ],
            );
        }
        // Another flow in the repository than the yard's, with a text of its
        // own for review.
        if state.starts_with("build-gap") {
            yard.repository(
                "yardr",
                BUILD_REPO_COMMIT,
                &[
                    (".yardr/flows/default/review.md", BUILD_GAP_REVIEW),
                    (".yardr/flows/default/approved.md", BUILD_APPROVED_FILE),
                    (".yardr/flows/default.flow", BUILD_GAP_FLOW),
                ],
            );
        }
        // The drawer's depot reads the same way: footplate's default
        // flow at new, with its stage file, its serving group and the
        // group's prompt, and review standing unserved.
        if state == "lines-context" {
            yard.answer_for(
                "Line",
                "depot",
                "footplate",
                &json!({"result": {"depot": "footplate", "kind": "git", "flows": [
                    {"name": "default", "type": "task", "source": "store", "stages": [
                        {"stage": "new", "next": ["review"], "outcomes": [{"name": "done", "to": "review"}],
                         "route": {"id": "r-1", "scope": "this depot's own",
                           "filters": {"type": "", "labels": [], "priority": "", "originator": ""},
                           "chain": [{"name": "muse-builders", "runner": "herdr", "kind": "muse", "model": "opus",
                             "prompt": {"path": "/home/jo/.yardr/roles/muse-builder.md",
                                        "source": "file",
                                        "found": "/home/jo/.yardr/roles/muse-builder.md",
                                        "text": "# Builder (muse)\n\nYou implement one bead, in its own worktree on branch `yard/<bead>`.\n\n1. Read the bead first (`yardr prime --bead <id>`): its goal, notes and edges.\n2. Run the depot's test command on the untouched base before you change anything.\n3. Write a plan note on the bead, then start.\n",
                                        "digest": "9d01c7a2e5f3b84610ad3c2f5e7b9a0c1d4e6f8a2b3c5d7e9f0a1b2c3d4e5f60",
                                        "carriable": true}}], "limit": 2},
                         "other_routes": [], "open": 1,
                         "stage_file": {"path": ".yardr/flows/default/new.md",
                           "text": "A builder implements the bead here, on branch `yard/<bead>` in the bead's own worktree.\n\nBefore the bead leaves as `done`:\n\n- the work is committed on the branch, and the depot's test command passes on the last commit;\n- a note on the bead says what changed and what was verified, and ends with the test line.\n\nOutcomes: `done` → review · `question` → decide · back to backlog\n"}},
                        {"stage": "review", "next": ["merged"], "terminal": false,
                         "other_routes": [], "open": 0},
                        {"stage": "merged", "next": [], "terminal": true, "other_routes": [], "open": 0}]},
                ], "crew": []}})
                .to_string(),
            );
        }
        // The crew drawer's member reads the first depot's line:
        // footplate's, with the yardmaster's role prompt whole and
        // carriable, and its prime, which the Prime tab lists: the role,
        // the operator's words, three memory titles and four more, and
        // the rules of footplate's checkout and none of notes'.
        if matches!(state, "crew-context" | "crew-prime") {
            yard.answer("Settings", r#"{"result": {"operator": "jo"}}"#);
            yard.answer("Prime", &crew_prime());
            yard.answer("Flows", &flows_frame());
            yard.answer_for(
                "Line",
                "depot",
                "footplate",
                &json!({"result": {"depot": "footplate", "kind": "git", "flows": [],
                "crew": [{"name": "yardmaster",
                  "prompt": {"path": ".yardr/roles/yardmaster.md", "source": "file",
                    "found": "/home/jo/.yardr/roles/yardmaster.md",
                    "text": crew_role_text(),
                    "digest": "c34328a2b18796ffa525e37ab5a91bb12a4c43108f583a5fce0e2a4a92f83be1",
                    "carriable": true}},
                 {"name": "signalman"}]}})
                .to_string(),
            );
        }
    }
    // The Pages shots: two pages, the newer shared and shown, with two
    // versions (the current one a page, an image and a file) and a comment.
    // The view is taken as acting as jo, or as another user where Open is
    // held (`pages::shot_view_as`). Through the edge the shown page has its
    // host, where Open goes.
    // The preedit shot's current version is a page with a text field in
    // place of the script test, where an input method's text stands.
    if matches!(
        state,
        "pages"
            | "pages-crew"
            | "pages-held"
            | "pages-edge"
            | "pages-links"
            | "pages-link-form"
            | "pages-preedit"
            | "pages-deck"
            | "pages-comment-on"
            | "pages-checking"
            | "pages-check-failed"
            | "pages-reading"
    ) {
        let html = shot_page_html(state);
        yard.blob(IMAGE_HASH, IMAGE);
        yard.blob(&crate::fetch::sha256(html), html);
        yard.answer("Pages", &shot_page_rows(state));
        yard.answer_for("Bead", "bead", "pg-weekly", &shot_page(state, html));
    }
    // Its outside links: two that stand, the second from before the yard kept
    // addresses, or none, where the form stands alone.
    match state {
        "pages-links" => yard.answer(
            "LinksOfPage",
            &json!({"result": [
                {"id": "5d3a9f12", "page": "pg-weekly", "expires": "2026-12-17T16:10:00Z",
                 "by": "jo", "address": "https://s-41.preview.example.net/M2rXc8Ln4Qv0sGdK7hWt"},
                {"id": "3f9a1c02", "page": "pg-weekly", "version": 1,
                 "expires": "2027-01-08T09:30:00Z", "by": "jo"}
            ]})
            .to_string(),
        ),
        "pages-link-form" => yard.answer("LinksOfPage", r#"{"result": []}"#),
        _ => {}
    }
    match state {
        // The yard at an address is opened from the settings, not from
        // this yard, and the settings open over a running one, each
        // state on its section: both serve the yardmaster's
        // conversation, as does the yard that is stopped once it is
        // read, the one that answers under the first screen's open
        // fields, the signed-out yard's, which the window never reaches
        // past the edge, the timetable states', which the window
        // opens on the panel, the board, the bead and the flow, the
        // switcher's, which the window opens with the switcher's list
        // standing, as it does for the one that shuts it by a click
        // outside and the member one, the notice's, whose flows view
        // does not answer, the
        // screen's, whose session's screen opens over it, the
        // hosted screen's, whose card opens over it and learns from the
        // yard's refusal that the screen is read on its machine, the
        // refused screen's, whose card opens over it with the
        // yard's long refusal in red, the wide screen's, whose card
        // opens over it on a pane wider than the window, the voice
        // shots', the first of which taps the Voice button once the yard
        // is read, and the draft-over-edge shot's, whose window poses the
        // draft that a screenshot the edge would not carry is marked on.
        "yardmaster"
        | "far"
        | "pages"
        | "pages-crew"
        | "pages-held"
        | "pages-edge"
        | "pages-links"
        | "pages-link-form"
        | "pages-preedit"
        | "pages-deck"
        | "pages-comment-on"
        | "pages-checking"
        | "pages-check-failed"
        | "pages-reading"
        | "settings"
        | "settings-appearance"
        | "settings-catalog-missing"
        | "settings-catalog-down"
        | "settings-yards"
        | "settings-yards-rename"
        | "yard-agents-you"
        | "yard-agents-you-member"
        | "settings-notifications"
        | "updates-current"
        | "updates-available"
        | "rail-update-dot"
        | "yard-connection"
        | "yard-connection-edge"
        | "settings-voice"
        | "settings-voice-list"
        | "settings-voice-microphone"
        | "yard-telemetry"
        | "yard-telemetry-off"
        | "yard-telemetry-reading"
        | "yard-start-at-login"
        | "yard-start-at-login-on"
        | "yard-shell-cards"
        | "yard-shell-cards-confirm"
        | "yard-shell-cards-on"
        | "yard-shell-cards-old"
        | "yard-shell-cards-far"
        | "yard-shell-cards-far-confirm"
        | "yard-shell-cards-far-on"
        | "yard-switches"
        | "yard-general-cards-confirm"
        | "voice"
        | "voice-ready"
        | "voice-draft"
        | "reconnecting"
        | "draft-over-edge"
        | "answered"
        | "signedout"
        | "away"
        | "arrivals"
        | "departures"
        | "arrival"
        | "flow"
        | "lines-arrivals"
        | "lines-flow"
        | "lines-tree"
        | "lines-board"
        | "lines-context"
        | "lines-served"
        | "build-rest"
        | "build-depots"
        | "build-twelve"
        | "build-agent"
        | "build-agent-edit"
        | "build-agent-draft"
        | "build-command"
        | "build-command-edit"
        | "build-command-proposed"
        | "build-person"
        | "build-person-none"
        | "build-hover"
        | "build-added"
        | "build-prompt-edit"
        | "build-prompt-review"
        | "build-command-card"
        | "build-role"
        | "build-flow-review"
        | "build-flow-saved"
        | "build-flow-refused"
        | "build-plus-types"
        | "build-plus-ready"
        | "build-plus-pick"
        | "build-typed"
        | "build-typed-added"
        | "build-repo-review"
        | "build-repo-saved"
        | "build-gap"
        | "build-gap-alone"
        | "build-gap-apply"
        | "build-gap-file"
        | "build-gap-take"
        | "crew-context"
        | "crew-prime"
        | "line-stage-edit"
        | "line-stage-review"
        | "old-lines"
        | "switcher"
        | "switcher-shut"
        | "switcher-member"
        | "member-pair"
        | "about"
        | "about-missing"
        | "feedback"
        | "search"
        | "search-done"
        | "search-none"
        | "search-old"
        | "agents"
        | "agents-pane"
        | "agents-providers"
        | "agents-groups"
        | "agents-groups-menu"
        | "agents-groups-failed"
        | "agents-groups-edit"
        | "agents-groups-edit-model"
        | "agents-groups-edit-list"
        | "agents-groups-edit-other"
        | "agents-groups-edit-offers"
        | "agents-routing"
        | "agents-routing-new"
        | "agents-routing-edit"
        | "agents-routing-edit-pick"
        | "agents-routing-delete"
        | "agents-windows"
        | "agents-models-unknown"
        | "agents-models-earlier"
        | "agents-needs"
        | "agents-ledger"
        | "agents-fresh"
        | "agents-unstaged"
        | "agents-menu"
        | "agents-providers-menu"
        | "agents-providers-refused"
        | "agents-providers-remove"
        | "agents-harnesses"
        | "agents-harnesses-remove"
        | "agents-harnesses-new"
        | "notice"
        | "screen"
        | "screen-hosted"
        | "screen-refused"
        | "screen-stopped"
        | "screen-wide"
        | "screen-live"
        | "screen-typing"
        | "screen-typing-refused" => {
            // The conversation reads over two days, with a mail in each
            // sender's group: the yardmaster shot shows the column, the
            // grouping and the separators.
            let inbox = json!({"result": {"mail": [
                {"seq": 12, "from": "yardmaster", "to": "jo",
                 "text": "The evening's work is shaped: three beads, one question each.",
                 "read": false},
                {"seq": 14, "from": "yardmaster", "to": "jo",
                 "text": "They are green. Shall I land it?", "read": false},
                {"seq": 15, "from": "yardmaster", "to": "jo",
                 "text": "The second lands behind it.", "read": false},
            ], "unread": 3, "last": 15, "from": ["yardmaster"]}});
            yard.answer("UserInbox", &inbox.to_string());
            let conversation = json!({"result": [
                {"seq": 12, "at": "2026-10-13T09:30:00Z", "from": "yardmaster", "to": "jo",
                 "text": "The evening's work is shaped: three beads, one question each.",
                 "read": false},
                {"seq": 13, "at": "2026-10-13T09:32:00Z", "from": "jo", "to": "yardmaster",
                 "text": "Land the first when its tests are green.", "read": false},
                {"seq": 14, "at": "2026-10-13T09:35:00Z", "from": "yardmaster", "to": "jo",
                 "text": "They are green. Shall I land it?", "read": false},
                {"seq": 15, "at": "2026-10-13T09:37:00Z", "from": "yardmaster", "to": "jo",
                 "text": "The second lands behind it.", "read": false},
                {"seq": 16, "at": "2026-10-14T08:05:00Z", "from": "jo", "to": "yardmaster",
                 "text": "Both are landed.", "read": false},
                {"seq": 17, "at": "2026-10-14T08:09:00Z", "from": "jo", "to": "yardmaster",
                 "text": "What is next?", "read": false},
            ]});
            yard.answer("Conversation", &conversation.to_string());
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            // One arrival's bead, which the arrival state opens: the
            // body, two labels, two notes, and three asks, two of them
            // open. The body holds the whole-text Markdown sample, so
            // the shot shows the table, quote, named link and rule in
            // a bead's body.
            if state == "arrival" {
                yard.answer("Bead", &bead_zulu("Two yards answer tonight:\n\n| Yard | Waiting | Working |\n| :--- | ------: | ------: |\n| home | none | 3 |\n| airy | 2 | none |\n\n> Hold the autumn timetable until the folded\n> carriers are printed.\n\nSee the [release page](https://yardr.dev/releases) before you start.\n\n---"));
            }
            // The call for the flows is taken and the connection closed
            // with no reply, as by a server that went away over it: the
            // yard reads on without them and says so in the notice that
            // stands under the mail.
            if state == "notice" {
                yard.answer_nothing("Flows");
            }
            // The search shots' answers. The old yard is given none, and
            // says it has no such method.
            if matches!(state, "search" | "search-done") {
                yard.answer("Search", &search_found());
            }
            if state == "search-none" {
                yard.answer("Search", r#"{"result": {}}"#);
            }
            // The captured pane the screen shot opens with.
            if state == "screen" {
                yard.answer(
                    "SessionScreen",
                    &json!({"result": {"screen": SCREEN_SHOT}}).to_string(),
                );
            }
            // The same pane streamed, 400 columns by 120 rows as the yard
            // streams any, with the program in front, and no more said of it.
            // The refused one's yard types none of its keys.
            if matches!(
                state,
                "screen-live" | "screen-typing" | "screen-typing-refused"
            ) {
                let mut text = String::from("\u{1b}[2J");
                for (row, line) in SCREEN_SHOT.lines().enumerate() {
                    text.push_str(&format!("\u{1b}[{};1H{line}", row + 1));
                }
                let frame = crate::fake::screen_frame(0, Some((400, 120)), &text);
                yard.screen(&[crate::fake::screen_program(&frame, "4711.4720")]);
                yard.answer(
                    "TypeSession",
                    r#"{"result": {"refused": "question_changed"}}"#,
                );
            }
            // That pane read once, and its session ended by the next read,
            // which the window makes by itself.
            if state == "screen-stopped" {
                yard.answer_once_status(
                    "SessionScreen",
                    200,
                    &json!({"result": {"screen": SCREEN_SHOT}}).to_string(),
                );
                yard.answer(
                    "SessionScreen",
                    &json!({"error": {"code": "error", "message": SCREEN_ENDED}}).to_string(),
                );
            }
            // The wide pane the screen-wide shot opens with.
            if state == "screen-wide" {
                yard.answer(
                    "SessionScreen",
                    &json!({"result": {"screen": SCREEN_WIDE_SHOT}}).to_string(),
                );
            }
            // The refusal of a hosted yard from before the screen came
            // down the link, which the pane answers with where the
            // screen is read.
            if state == "screen-hosted" {
                yard.answer(
                    "SessionScreen",
                    &json!({"error": {"code": "error", "message": SCREEN_OVER_THE_LINK}})
                        .to_string(),
                );
            }
            // The yard's refusal of a screen asked in plain HTTP, which
            // the pane shows in red.
            if state == "screen-refused" {
                yard.answer(
                    "SessionScreen",
                    &json!({"error": {"code": "error", "message": SCREEN_REFUSAL}}).to_string(),
                );
            }
            // What the yard says of its providers in the Agents shots: the
            // kinds it runs, and in every state but `agents-pane`, which
            // shows the pane before the status is read, the status of their
            // providers: a lost sign-in and a used-up window, which put the
            // dot on the rail's item and the view's first entry, and the five
            // groups paused (the windows and model shots have neither of
            // the first two). The three entries' own shots
            // read the yard's groups and routes as well, and the fresh yard
            // has none of either.
            if state == "agents-ledger" {
                yard.answer("Providers", &providers_ledger_shot());
                yard.answer("ProviderStatus", &provider_status_ledger_shot());
            } else if matches!(state, "agents-fresh" | "agents-unstaged" | "agents-menu") {
                yard.answer("Providers", &providers_steps_shot(state));
                yard.answer("ProviderStatus", &provider_status_steps_shot(state));
            } else if state.starts_with("agents-harnesses") {
                yard.answer("Providers", &harnesses_shot(state));
                yard.answer("ProviderStatus", &frame_status_shot());
            } else if state.starts_with("agents-providers-") {
                yard.answer("Providers", &held_providers_shot());
                yard.answer("ProviderStatus", &held_status_shot());
            } else if state.starts_with("agents-groups")
                || matches!(
                    state,
                    "agents-routing-new"
                        | "agents-routing-edit"
                        | "agents-routing-edit-pick"
                        | "agents-routing-delete"
                )
            {
                yard.answer("Providers", &frame_providers_shot(state));
                yard.answer("ProviderStatus", &frame_status_shot());
            } else if state.starts_with("agents") {
                yard.answer("Providers", &providers_shot(state));
                if state != "agents-pane" {
                    yard.answer("ProviderStatus", &provider_status_shot(state));
                }
            }
            match state {
                "agents-providers"
                | "agents-routing"
                | "agents-providers-menu"
                | "agents-providers-refused"
                | "agents-providers-remove"
                | "agents-harnesses"
                | "agents-harnesses-remove"
                | "agents-harnesses-new" => {
                    yard.answer("Groups", &groups_shot());
                    yard.answer("Routes", &routes_shot());
                }
                "agents-groups"
                | "agents-groups-menu"
                | "agents-groups-failed"
                | "agents-groups-edit"
                | "agents-groups-edit-model"
                | "agents-groups-edit-list"
                | "agents-groups-edit-other"
                | "agents-groups-edit-offers" => {
                    yard.answer("Groups", &frame_groups_shot());
                    yard.answer("Routes", &routes_shot());
                }
                "agents-routing-new"
                | "agents-routing-edit"
                | "agents-routing-edit-pick"
                | "agents-routing-delete" => {
                    yard.answer("Groups", &frame_groups_shot());
                    yard.answer("Routes", &frame_routes_shot());
                }
                "agents-fresh" => {
                    yard.answer("Groups", r#"{"result": []}"#);
                    yard.answer("Routes", r#"{"result": []}"#);
                }
                _ => {}
            }
            // The switch the telemetry shots open on: on with the
            // install id and the next payload, off with the consent
            // words and Turn on.
            if matches!(state, "yard-telemetry" | "yard-telemetry-reading") {
                yard.answer(
                    "TelemetryShow",
                    &json!({"result": {
                        "install_id": "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90",
                        "telemetry": "on",
                        "since": "2026-10-26",
                        "sending_day": "2026-10-28",
                        "source_days": ["2026-10-27"],
                        "hosted": false,
                        "request": {
                            "api_key": "phc_shot_fake_write_only_key",
                            "batch": [
                                {"event": "yardr_daily",
                                 "distinct_id": "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90",
                                 "timestamp": "2026-10-28T00:00:00Z",
                                 "uuid": "0e3c8b2a-1432-4a51-9f39-1bc7a1b1d001",
                                 "properties": {"$process_person_profile": true,
                                    "$geoip_disable": true, "version": "v0.9.1",
                                    "os": "darwin", "telemetry_age_days": 2}},
                                {"event": "yardr_crew_day",
                                 "distinct_id": "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90",
                                 "timestamp": "2026-10-28T00:00:00Z",
                                 "uuid": "451d5fc1-4a12-4c20-9d7b-1f9df88ca004",
                                 "properties": {"$process_person_profile": true,
                                    "$geoip_disable": true, "kind": "claude",
                                    "model": "default", "running_crew_sessions": 2,
                                    "hosted": false}},
                            ],
                        },
                    }})
                    .to_string(),
                );
            }
            // The Shell cards shots: the switch off (and its confirm), on,
            // and on a yard from before the switch, which tells none (so
            // the two under it stand at their defaults); and
            // the same off, confirm and on of a yard at an address. The
            // two switches under it stand at their defaults there as well,
            // and as the operator left them in their own shots.
            match state {
                "yard-shell-cards"
                | "yard-shell-cards-confirm"
                | "yard-shell-cards-far"
                | "yard-shell-cards-far-confirm" => yard.answer(
                    "Settings",
                    r#"{"result": {"operator": "jo", "shell_cards": "false", "general_cards": "true", "auto_upgrade": "off"}}"#,
                ),
                "yard-shell-cards-on" | "yard-shell-cards-far-on" => yard.answer(
                    "Settings",
                    r#"{"result": {"operator": "jo", "shell_cards": "true", "general_cards": "true", "auto_upgrade": "off"}}"#,
                ),
                "yard-switches" => yard.answer(
                    "Settings",
                    r#"{"result": {"operator": "jo", "shell_cards": "false", "general_cards": "true", "auto_upgrade": "notify"}}"#,
                ),
                "yard-general-cards-confirm" => yard.answer(
                    "Settings",
                    r#"{"result": {"operator": "jo", "shell_cards": "false", "general_cards": "false", "auto_upgrade": "notify"}}"#,
                ),
                _ => {}
            }
            if state == "yard-telemetry-off" {
                yard.answer(
                    "TelemetryShow",
                    r#"{"result": {"telemetry": "off", "sending_day": "2026-10-28", "hosted": false, "request": null, "no_batch": "off"}}"#,
                );
            }
        }
        "teammates-list" | "teammates-invite" => {
            // The teammates view open on its row: every user of the yard
            // with their role, jo's own operator row with a paired laptop,
            // hal invited with no mail sent, sam paired with a tablet and a
            // spare never used, and ada with no address. No asks, so
            // decisions opens on the teammates. The invite state opens the
            // Invite form over it, eve typed, with the card's sentences.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            yard.answer(
                "Users",
                r#"{"result": [{"name": "jo", "role": "operator", "cursor": 5, "notification_cursor": 0},
                               {"name": "ada", "role": "member", "cursor": 0, "notification_cursor": 0},
                               {"name": "hal", "role": "member", "cursor": 0, "notification_cursor": 0},
                               {"name": "sam", "role": "member", "cursor": 0, "notification_cursor": 0}]}"#,
            );
            yard.answer(
                "Teammates",
                &json!({"result": [
                    {"name": "jo", "role": "operator", "email": "jo@example.net",
                     "invited_by": "jo", "invited_at": "2026-10-08T09:30:00Z",
                     "devices": [{"name": "laptop", "last_used": "2026-10-08T09:30:00Z"}],
                     "state": "paired", "says": "paired"},
                    {"name": "hal", "role": "member", "email": "hal@example.net",
                     "invited_by": "jo", "invited_at": "2026-10-08T09:30:00Z",
                     "devices": [], "state": "invited",
                     "says": "invited, no mail sent: they may have an account already"},
                    {"name": "sam", "role": "member", "email": "sam@example.net",
                     "invited_by": "jo", "invited_at": "2026-10-08T09:30:00Z",
                     "devices": [
                        {"name": "tablet", "last_used": "2026-10-08T09:30:00Z"},
                        {"name": "spare"}],
                     "state": "paired", "mailed": "2026-10-08T09:31:00Z",
                     "says": "paired"},
                ]})
                .to_string(),
            );
            yard.answer(
                "InviteTeammate",
                &json!({"result": {"does": INVITE_DOES}}).to_string(),
            );
        }
        "grants" => {
            // The grants view open on its row: a read grant and an update
            // grant to the yardmaster, the update as ada, a telegram
            // read whose history was not kept, and the yardmaster's grants
            // of two named calls of crm, which the yard serves the kinds
            // of: customer a read, note an update. No asks, so decisions
            // opens on the grants.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            yard.answer(
                "SourceGrants",
                &json!({"result": [
                    {"source": "google-mail", "crew": "yardmaster",
                     "calls": ["read"],
                     "at": "2026-10-17T19:02:00Z", "by": "mckean",
                     "given": {"read": {
                        "at": "2026-10-17T19:02:00Z", "by": "mckean",
                        "bead": "yd-c546", "ask": 409, "asker": "yardmaster"}}},
                    {"source": "google-mail", "crew": "yardmaster", "as": "ada",
                     "calls": ["send"],
                     "at": "2026-10-17T19:04:00Z", "by": "mckean",
                     "given": {"send": {
                        "at": "2026-10-17T19:04:00Z", "by": "mckean",
                        "bead": "yd-c546", "ask": 412, "asker": "yardmaster"}}},
                    {"source": "telegram", "group": "builders",
                     "calls": ["read"],
                     "at": "2026-10-12T10:15:00Z", "by": "mckean"},
                    {"source": "crm", "crew": "yardmaster",
                     "calls": ["customer", "note"],
                     "at": "2026-10-17T19:06:00Z", "by": "mckean",
                     "given": {
                        "customer": {
                            "at": "2026-10-17T19:06:00Z", "by": "mckean",
                            "bead": "yd-c546", "ask": 415, "asker": "yardmaster"},
                        "note": {
                            "at": "2026-10-17T19:06:00Z", "by": "mckean",
                            "bead": "yd-c546", "ask": 415, "asker": "yardmaster"}},
                     "kinds": {"customer": "read", "note": "update"}},
                ]})
                .to_string(),
            );
        }
        "pairing" => {
            // The Pair a phone pane open on its row: a pairing for jo's
            // iphone with its code, an expiry ten minutes out, and the QR
            // string a phone scans. No asks, so decisions opens on the
            // pairing.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            let ends = chrono::Utc::now() + Duration::seconds(630);
            yard.answer(
                "DevicePairState",
                &json!({"result": {"user": "jo", "device": "iphone", "state": "open",
                    "expires": ends.to_rfc3339(), "code": "K7QM-2XPD",
                    "qr": "https://edge.example.com#K7QM-2XPD#jo/demo"}})
                .to_string(),
            );
        }
        "phone" | "edge-connect" => {
            // "Use it from your phone" at its start, and as it waits for the
            // approval, which the window poses: the yard itself says nothing
            // of it. No asks, so decisions opens on the pane.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "pair-ask" => {
            // A pairing run ask's card: the yard's weight and sentences,
            // with the door its approval crosses beside the weight.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [queued_pairing(false)], "decided": []}}).to_string(),
            );
            yard.answer("Bead", &bead_pairing(false));
        }
        "pair-qr" => {
            // A pairing approval's QR screen: the decided card stands
            // where the approval left it, with the transient posed as
            // the approval answered it, so the screen draws its QR, code
            // and minutes with End.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [], "decided": [queued_pairing(true)]}}).to_string(),
            );
            yard.answer("Bead", &bead_pairing(true));
        }
        "pair-ended" => {
            // A pairing approval's ended state: the decided card with
            // the sitting posed ended, as End leaves it.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [], "decided": [queued_pairing(true)]}}).to_string(),
            );
            yard.answer("Bead", &bead_pairing(true));
        }
        "delivery" => {
            // The yard row open on a hook delivery: ada's Telegram message
            // of a photo of the fence, which the yard holds, and a
            // document it did not take, over its limit. A bead's creation
            // stands before it, the one notice that is no delivery. No mail
            // and no asks, so the row shows the notices alone.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            yard.answer(
                "UserNotifications",
                &json!({"result": {"notifications": [
                    {"seq": 24, "at": "2026-10-13T09:30:00Z", "kind": "created",
                     "bead": "yd-fence", "text": "Paint the fence was opened", "read": true},
                    {"seq": 25, "at": "2026-10-13T09:41:00Z", "kind": "hook",
                     "text": "hook (all) telegram message by ada: the fence, painted",
                     "read": false},
                ], "unread": 1, "last": 25}})
                .to_string(),
            );
            yard.answer(
                "DeliveryFiles",
                &json!({"result": [
                    {"hash": IMAGE_HASH, "type": "image/png", "bytes": IMAGE.len()},
                    {"hash": "", "type": "", "bytes": 9437184, "name": "shed-plans.pdf",
                     "not_taken": "document of 9437184 bytes, over the yard's limit of 8388608 (yardr settings set blob_max_bytes <bytes>)"},
                ]})
                .to_string(),
            );
            yard.blob(IMAGE_HASH, IMAGE);
        }
        "crew" => {
            // Chat with the sidebar's groups full: the yardmaster
            // working, brakeman idle and assembly stopped, north's clerk
            // and warden with rue, jo and ada for people, and three
            // unread notices. The unread mail is elsewhere than the open
            // conversation, so Chat carries its badge, as Decide does for
            // the open ask and Lines for one of jo's beads added past
            // the head.
            yard.answer(
                "Crew",
                r#"{"result": [{"name": "assembly", "enabled": true, "state": "stopped"},
                               {"name": "yardmaster", "enabled": true, "state": "running", "status": "working"},
                               {"name": "brakeman", "enabled": true, "state": "running", "status": "idle"}]}"#,
            );
            yard.answer(
                "Peers",
                r#"{"result": [{"name": "north", "send": ["mail"], "receive": ["mail"],
                    "said": {"roster": [{"name": "clerk", "kind": "crew", "role": "Keeps the books", "mail": true},
                                        {"name": "warden", "kind": "crew", "role": "Watches the north gate", "mail": true},
                                        {"name": "rue", "kind": "user", "role": "Operates the north link", "mail": true}],
                             "at": "2026-10-08T09:30:00Z"}}]}"#,
            );
            yard.answer(
                "Users",
                r#"{"result": [{"name": "jo", "cursor": 5, "notification_cursor": 0},
                               {"name": "ada", "cursor": 9, "notification_cursor": 4}]}"#,
            );
            yard.answer(
                "UserNotifications",
                &json!({"result": {"notifications": [
                    {"seq": 10, "kind": "created", "bead": "yd-barn",
                     "text": "Paint the barn was opened", "read": false},
                    {"seq": 11, "kind": "closed", "bead": "yd-shed",
                     "text": "Shed the tools was closed", "read": false},
                    {"seq": 12, "kind": "advanced", "bead": "yd-barn",
                     "text": "Paint the barn moved to review", "read": false},
                ], "unread": 3, "last": 12}})
                .to_string(),
            );
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": [
                    {"seq": 12, "from": "yardmaster", "to": "jo",
                     "text": "The evening's work is shaped: three beads, one question each.",
                     "read": false},
                    {"seq": 13, "from": "brakeman", "to": "jo",
                     "text": "The second lands behind it.", "read": false},
                    {"seq": 14, "from": "brakeman", "to": "jo",
                     "text": "Green across the board.", "read": false},
                    {"seq": 15, "from": "clerk@north", "to": "jo",
                     "text": "The books balance.", "read": false},
                ], "unread": 4, "last": 15,
                "from": ["yardmaster", "brakeman", "clerk@north"]}})
                .to_string(),
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "The evening's work is shaped: three beads, one question each.", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "bead-a", "bead_title": "Move the links", "topic": "topic:linear-out",
                     "ask": 3, "question": "Move them now?", "asker": "yardmaster",
                     "since": "2026-10-10T10:00:00Z"},
                ], "decided": []}})
                .to_string(),
            );
            yard.answer("Bead", &bead_move());
            yard.emit(r#"{"seq": 21, "kind": "created", "actor": "yardmaster", "bead": "yd-barn", "data": {"title": "Paint the barn", "stage": "new", "type": "task", "originator": "jo"}}"#);
        }
        "plain" | "plain-select" | "lines" | "keys" | "decide-decline" | "decide-no-options"
        | "decide-yard" | "decide-yard-run" => {
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "bead-a", "bead_title": "Move the links", "topic": "topic:linear-out",
                     "ask": 3, "question": "Move them now?", "asker": "yardmaster",
                     "since": "2026-10-10T10:00:00Z"},
                ], "decided": []}})
                .to_string(),
            );
            let mut bead: Value = serde_json::from_str(&bead_move()).expect("the bead is JSON");
            let ask = &mut bead["result"]["asks"][0];
            if matches!(state, "decide-no-options" | "decide-yard-run") {
                ask["options"] = json!([]);
                ask["recommend"] = json!(0);
                ask["why"] = json!("");
            }
            // A card the yard itself put, a pick and a run: nobody of that
            // name can be written to, so it is asked about with the
            // yardmaster.
            if matches!(state, "decide-yard" | "decide-yard-run") {
                let mut queued = json!({"bead": "bead-a", "bead_title": "Move the links",
                    "topic": "topic:linear-out", "ask": 3, "question": "Move them now?",
                    "asker": "yard", "since": "2026-10-10T10:00:00Z"});
                ask["asker"] = json!("yard");
                if state == "decide-yard-run" {
                    queued["run"] = frame_run();
                    ask["run"] = frame_run();
                }
                yard.answer(
                    "UserAsks",
                    &json!({"result": {"open": [queued], "decided": []}}).to_string(),
                );
            }
            yard.answer("Bead", &bead.to_string());
            // The lines badge's bead: one of jo's added past the head,
            // so the rail's Lines carries its badge beside the others.
            if state == "lines" {
                yard.emit(r#"{"seq": 21, "kind": "created", "actor": "yardmaster", "bead": "yd-barn", "data": {"title": "Paint the barn", "stage": "new", "type": "task", "originator": "jo"}}"#);
            }
        }
        "page" => {
            // The plain ask above, whose note carries a page, an image and
            // a file: the yard holds the image, and the page and the file
            // are never asked for, since Open takes them to the browser,
            // run beside Open for the page alone. The mail carries a page
            // too, which Open takes to the browser, with no run.
            yard.blob(IMAGE_HASH, IMAGE);
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": [
                    {"seq": 12, "from": "yardmaster", "to": "jo",
                     "text": "The mockup is on the bead.", "read": false},
                ], "unread": 1, "last": 12, "from": ["yardmaster"]}})
                .to_string(),
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The mockup is on the bead.",
                     "files": [{"hash": MAIL_PAGE_HASH, "type": "text/html; charset=utf-8",
                                "bytes": 18000}],
                     "read": false},
                ]})
                .to_string(),
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "bead-a", "bead_title": "Move the links", "topic": "topic:linear-out",
                     "ask": 3, "question": "Move them now?", "asker": "yardmaster",
                     "since": "2026-10-10T10:00:00Z"},
                ], "decided": []}})
                .to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {
                    "id": "bead-a", "title": "Move the links",
                    "body": "",
                    "stage": "new", "labels": ["topic:linear-out"],
                    "notes": [{"seq": 2, "kind": "note", "author": "yardmaster",
                               "text": "the mockup, like this:", "at": "2026-10-10T09:30:00Z",
                               "files": [
                                   {"hash": PAGE_HASH, "type": "text/html; charset=utf-8",
                                    "bytes": 42000},
                                   {"hash": IMAGE_HASH, "type": "image/png",
                                    "bytes": IMAGE.len()},
                                   {"hash": FILE_HASH, "type": "application/pdf",
                                    "bytes": 900, "name": "figures.pdf"},
                               ]}],
                    "asks": [{
                        "ask": 3, "to": "jo", "asker": "yardmaster",
                        "since": "2026-10-10T10:00:00Z",
                        "question": "Move them now?",
                        "context": ["The links file declares the new source."],
                        "options": [
                            {"label": "Move them now",
                             "consequence": "all 64 links point tonight"},
                            {"label": "You decide",
                             "consequence": "leave it to yardmaster"}
                        ],
                        "recommend": 0, "why": "",
                        "state": "open"
                    }]
                }})
                .to_string(),
            );
        }
        "page-unset" | "page-unset-many" => {
            // The plain ask above, on a yard whose web view is unset: the
            // note carries a page, a film and a file in the first state, so
            // the sentence stands once under the rows, and three pages and a
            // file in the second. None is asked for until Save or Play is
            // pressed; with no view there is no Open. The mail carries none.
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": [
                    {"seq": 12, "from": "yardmaster", "to": "jo",
                     "text": "The mockup is on the bead.", "read": false},
                ], "unread": 1, "last": 12, "from": ["yardmaster"]}})
                .to_string(),
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The mockup is on the bead.", "read": false},
                ]})
                .to_string(),
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "bead-a", "bead_title": "Move the links", "topic": "topic:linear-out",
                     "ask": 3, "question": "Move them now?", "asker": "yardmaster",
                     "since": "2026-10-10T10:00:00Z"},
                ], "decided": []}})
                .to_string(),
            );
            let many = state == "page-unset-many";
            let files = match many {
                true => vec![
                    json!({"hash": PAGE_HASH, "type": "text/html; charset=utf-8",
                           "bytes": 42000}),
                    json!({"hash": PAGE_UNSET_HASH, "type": "text/html; charset=utf-8",
                           "bytes": 18000}),
                    json!({"hash": PAGE_UNSET_HASH_2, "type": "text/html; charset=utf-8",
                           "bytes": 9000}),
                    json!({"hash": FILE_HASH, "type": "application/pdf",
                           "bytes": 900, "name": "figures.pdf"}),
                ],
                false => vec![
                    json!({"hash": PAGE_HASH, "type": "text/html; charset=utf-8",
                           "bytes": 42000}),
                    json!({"hash": FILM_HASH, "type": "video/mp4",
                           "bytes": 7235174, "name": "walkthrough.mp4"}),
                    json!({"hash": FILE_HASH, "type": "application/pdf",
                           "bytes": 900, "name": "figures.pdf"}),
                ],
            };
            let words = match many {
                true => "the mockups, like this:",
                false => "the mockup, like this:",
            };
            yard.answer(
                "Bead",
                &json!({"result": {
                    "id": "bead-a", "title": "Move the links",
                    "body": "",
                    "stage": "new", "labels": ["topic:linear-out"],
                    "notes": [{"seq": 2, "kind": "note", "author": "yardmaster",
                               "text": words, "at": "2026-10-10T09:30:00Z",
                               "files": files}],
                    "asks": [{
                        "ask": 3, "to": "jo", "asker": "yardmaster",
                        "since": "2026-10-10T10:00:00Z",
                        "question": "Move them now?",
                        "context": ["The links file declares the new source."],
                        "options": [
                            {"label": "Move them now",
                             "consequence": "all 64 links point tonight"},
                            {"label": "You decide",
                             "consequence": "leave it to yardmaster"}
                        ],
                        "recommend": 0, "why": "",
                        "state": "open"
                    }]
                }})
                .to_string(),
            );
        }
        "thread" => {
            // A long wrapped thread from alternating senders, the
            // newest mail holding the whole-text Markdown sample, above
            // one with an image: the window opens on the sample, so the
            // shot shows the reading column with wrapped mail and the
            // table, quote, named link and rule. The yard holds the
            // image, as in the mail state.
            yard.blob(IMAGE_HASH, IMAGE);
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-13T09:30:00Z", "from": "yardmaster", "to": "jo",
                     "text": "New draft is in Gmail on Shai's thread: it says managers cannot change names today, people can edit their own, a manager option is coming with no date promised, and I'll let him know.",
                     "read": true},
                    {"seq": 13, "at": "2026-10-13T09:40:00Z", "from": "jo", "to": "yardmaster",
                     "text": "Can we get permission to edit?", "read": true},
                    {"seq": 14, "at": "2026-10-13T09:50:00Z", "from": "yardmaster", "to": "jo",
                     "text": "Not with the Gmail connector as it is: it has four calls, and by design no edit, delete, send or labels. To allow draft edits I'd write a second source file for Gmail, and you'd approve it as a new source plus a grant.",
                     "read": true},
                    {"seq": 15, "at": "2026-10-13T10:00:00Z", "from": "jo", "to": "yardmaster",
                     "text": "Write it, and send Shai the new draft once the grant lands. Tell him the manager option is coming.",
                     "read": true},
                    {"seq": 16, "at": "2026-10-13T10:10:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The grant is in: the second source is merged to main, reviewed with screenshots, check:all passed. Shai's draft still says 'coming'; you can now tell him it's live once deployed.",
                     "read": true},
                    {"seq": 17, "at": "2026-10-13T10:20:00Z", "from": "jo", "to": "yardmaster",
                     "text": "Can I see the screenshot?", "read": true},
                    {"seq": 18, "at": "2026-10-13T10:30:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The three screenshots from the builder's note: the editor with the override typed in and the reset button, the list and header after saving, and after reset.",
                     "files": [{"hash": IMAGE_HASH, "type": "image/png",
                                "bytes": IMAGE.len()}],
                     "read": true},
                    {"seq": 19, "at": "2026-10-13T10:40:00Z", "from": "yardmaster", "to": "jo",
                     "text": "Two yards answer tonight:\n\n| Yard | Waiting | Working |\n| :--- | ------: | ------: |\n| home | none | 3 |\n| airy | 2 | none |\n\n> Hold the autumn timetable until the folded\n> carriers are printed.\n\nSee the [release page](https://yardr.dev/releases) before you start.\n\n---",
                     "read": true},
                ]})
                .to_string(),
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "column" | "column-hover" | "column-copy" | "column-top" => {
            // A long conversation over three days, grouped by sender, with
            // a call link, a calendar link and a correction: the shot shows
            // the reading column, the grouping, the separators and the
            // short links. The days count back from today, so the
            // separators read Today, Yesterday and the weekday. The hover
            // state poses the pointer on the last mail, a code block of
            // one line that reads under the one above's head: its time
            // stands in the gutter, and its bar of reactions floats on its
            // top edge. The copy state poses it on the block too, so its
            // copy control shows, clear of the bar. The top state scrolls
            // the list to stand mail 15's head at its top and poses the
            // pointer on it: the bar has no room above the letter there,
            // and stops at the list's top, clear of the Screen control.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            let zone = chrono::Local::now().format("%:z").to_string();
            let day = |ago: i64, at: &str| {
                let date = chrono::Local::now().date_naive() - chrono::Duration::days(ago);
                format!("{date}T{at}{zone}")
            };
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": day(2, "20:14:00"), "from": "yardmaster", "to": "jo",
                     "text": "The evening's work is shaped: three beads, one question each.",
                     "read": true},
                    {"seq": 13, "at": day(2, "20:16:00"), "from": "yardmaster", "to": "jo",
                     "text": "The first is ready to land.",
                     "read": true},
                    {"seq": 14, "at": day(2, "20:17:00"), "from": "jo", "to": "yardmaster",
                     "text": "here's the teams link for the video call: https://teams.microsoft.com/l/meetup-join/19%3ameeting_N2Q4YzQefBDwL/0?context=chat",
                     "read": true},
                    {"seq": 15, "at": day(2, "20:19:00"), "from": "yardmaster", "to": "jo",
                     "text": "I'll put it on the event as its location.",
                     "read": true},
                    {"seq": 16, "at": day(2, "20:21:00"), "from": "yardmaster", "to": "jo",
                     "text": "correction the edit card is ask 6893, not 6891",
                     "read": true},
                    {"seq": 17, "at": day(1, "09:30:00"), "from": "jo", "to": "yardmaster",
                     "text": "applied the docs connector",
                     "read": true},
                    {"seq": 18, "at": day(1, "09:33:00"), "from": "yardmaster", "to": "jo",
                     "text": "Thanks, google-docs now has replace. The invite moved: https://calendar.google.com/calendar/event?action=TEMPLATE&tmeid=abc123&dates=20261019",
                     "read": true},
                    {"seq": 19, "at": day(1, "09:35:00"), "from": "yardmaster", "to": "jo",
                     "text": "Once you approve the grant I read it and make the edits.",
                     "read": true},
                    {"seq": 20, "at": day(0, "08:05:00"), "from": "jo", "to": "yardmaster",
                     "text": "approved",
                     "read": true},
                    {"seq": 21, "at": day(0, "08:07:00"), "from": "yardmaster", "to": "jo",
                     "text": "Done: the Teams link is on Monday's call with Liana, as the location and in the description.",
                     "read": true},
                    {"seq": 22, "at": day(0, "08:09:00"), "from": "yardmaster", "to": "jo",
                     "text": "The second lands behind it.",
                     "read": true},
                    {"seq": 23, "at": day(0, "08:10:00"), "from": "yardmaster", "to": "jo",
                     "text": "```\nyardr review -g box-approvers\n```",
                     "read": true},
                ]})
                .to_string(),
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "older-unread" => {
            // The yardmaster's conversation of 120 mails, the last ninety
            // unread, and three of the assembly's unread after them. The
            // yard serves the conversation in pages, as the real one
            // does: the newest fifty, 71 to 120, are all unread, and the
            // oldest unread mail, 31, stands on the page before. The
            // window reads back to it as the conversation opens, so the
            // yardmaster's row shows no count while the reader stands at
            // the newest, and the assembly's, which is not open, shows its
            // three.
            let start = DateTime::parse_from_rfc3339("2026-10-13T09:30:00Z").unwrap();
            let mail = |seq: u64, from: &str, read: bool| {
                let at = start + Duration::minutes(3 * seq as i64);
                json!({"seq": seq, "at": at.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
                       "from": from, "to": "jo", "read": read,
                       "text": format!("No. {seq}: all is quiet.")})
            };
            let waiting: Vec<_> = (31..=120)
                .map(|seq| mail(seq, "yardmaster", false))
                .chain((121..=123).map(|seq| mail(seq, "assembly", false)))
                .collect();
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": waiting, "unread": waiting.len(), "last": 123,
                    "from": ["assembly", "yardmaster"]}})
                .to_string(),
            );
            yard.converse(
                "yardmaster",
                (1..=120)
                    .map(|seq| mail(seq, "yardmaster", seq < 31))
                    .collect(),
            );
            yard.converse(
                "assembly",
                (121..=123)
                    .map(|seq| mail(seq, "assembly", false))
                    .collect(),
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "drawer" => {
            // The yardmaster's conversation naming the bead the drawer
            // shows beside it: yd-zulu travels on the board every state
            // serves, and is read whole for the drawer, as a click on
            // its chip reads it. Its newest note carries a picture, which
            // the yard holds.
            yard.blob(IMAGE_HASH, IMAGE);
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": [
                    {"seq": 12, "from": "yardmaster", "to": "jo",
                     "text": "The turn (yd-zulu) is still waiting.",
                     "read": false},
                ], "unread": 1, "last": 12, "from": ["yardmaster"]}})
                .to_string(),
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-14T08:00:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The turn (yd-zulu) is still waiting.",
                     "read": false},
                    {"seq": 13, "at": "2026-10-14T08:02:00Z", "from": "jo", "to": "yardmaster",
                     "text": "Then it waits on the grant, as ever.",
                     "read": false},
                ]})
                .to_string(),
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            let mut bead: serde_json::Value = serde_json::from_str(&bead_zulu(
                "The turn the yard waits on: its tests are green, and the landing waits for the review.",
            ))
            .expect("the bead's JSON");
            bead["result"]["notes"][1]["files"] =
                json!([{"hash": IMAGE_HASH, "type": "image/png", "bytes": IMAGE.len()}]);
            yard.answer("Bead", &bead.to_string());
        }
        "refs" | "refs-default" => {
            // The yardmaster's conversation naming an ask and two bead
            // ids: the ask's chip with its preview under the mail, and
            // the beads' chips. The ask is a run ask's, as the grant in
            // the review is; yardr-e9f0 is its own bead, and yd-zulu
            // travels on the board every state serves. In refs-default
            // the yard takes the ask's second option where no one answers,
            // so the preview's head waits on no one and the default's line
            // stands under it.
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": [
                    {"seq": 12, "from": "yardmaster", "to": "jo",
                     "text": "I put the grant to you as a card (ask 6926).",
                     "read": false},
                ], "unread": 1, "last": 12, "from": ["yardmaster"]}})
                .to_string(),
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-14T08:00:00Z", "from": "yardmaster", "to": "jo",
                     "text": "I put the grant to you as a card (ask 6926).",
                     "read": false},
                    {"seq": 13, "at": "2026-10-14T08:02:00Z", "from": "jo", "to": "yardmaster",
                     "text": "On it. Is the turn (yd-zulu) still waiting?",
                     "read": false},
                    {"seq": 14, "at": "2026-10-14T08:05:00Z", "from": "yardmaster", "to": "jo",
                     "text": "It waits on the grant. The grant's bead (yardr-e9f0) holds it.",
                     "read": false},
                ]})
                .to_string(),
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "yardr-e9f0", "bead_title": "Docs grant",
                     "ask": 6926, "question": "Grant yardmaster \"replace\" on google-docs?",
                     "asker": "yardmaster", "since": "2026-10-14T07:55:00Z",
                     "run": run_of(),
                     "default": match state {
                         "refs-default" => json!([2]),
                         _ => json!([]),
                     },
                     "default_at": match state {
                         "refs-default" => "2026-12-09T15:04:00Z",
                         _ => "",
                     }},
                ], "decided": []}})
                .to_string(),
            );
            yard.answer_for(
                "Bead",
                "bead",
                "yardr-e9f0",
                &json!({"result": {
                    "id": "yardr-e9f0", "title": "Docs grant", "stage": "decide",
                    "asks": [{
                        "ask": 6926, "to": "jo", "asker": "yardmaster",
                        "since": "2026-10-14T07:55:00Z",
                        "question": "Grant yardmaster \"replace\" on google-docs?",
                        "run": run_of(), "state": "open"
                    }]
                }})
                .to_string(),
            );
        }
        "inline-ask-run"
        | "inline-ask-weighty"
        | "inline-ask-put"
        | "inline-ask-plain"
        | "inline-ask-pictures"
        | "inline-ask-several"
        | "inline-ask-answered"
        | "inline-ask-folded"
        | "inline-ask-words"
        | "decide-words" => {
            // Cards in the conversation with the yardmaster, named or put here:
            // plain option ask (with recommendation and default line), picture
            // tiles ask, several-pick checkboxes ask, settled/answered asks
            // (answered, taken by default, taken back), and a long 6-option ask
            // folded past 4 options. `inline-ask-words` is a question whose
            // recommended pick waits for words, and `decide-words` that
            // card in Decide.
            let at =
                |mins: i64| (chrono::Utc::now() + chrono::TimeDelta::minutes(mins)).to_rfc3339();
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            match state {
                "inline-ask-run" | "inline-ask-weighty" | "inline-ask-put" => {
                    let mut ask = json!({"bead": "footplate-q2rd", "bead_title": "Update the links",
                        "ask": 48, "asker": "yardmaster", "since": at(-9),
                        "question": "Land the updated links on main?"});
                    let put = state == "inline-ask-put";
                    let mut mail = vec![json!({"seq": 12, "at": at(-12), "from": "yardmaster",
                        "to": "jo", "read": true, "text": if put { "The last link check passed." }
                        else { "The links are ready to land (ask 48)." }})];
                    if put {
                        mail.push(json!({"seq": 13, "at": at(-4), "from": "yardmaster",
                            "to": "jo", "read": true, "text": "I also checked the redirects on staging."}));
                        mail.push(json!({"seq": 14, "at": at(-3), "from": "jo",
                            "to": "yardmaster", "read": true, "text": "Good. Keep the old links until Friday."}));
                        mail.push(json!({"seq": 15, "at": at(-1), "from": "jo",
                            "to": "yardmaster", "read": true, "text": "And tell me when the staging run ends."}));
                    }
                    // Between jo's two letters, which do not name it.
                    let decided = match put {
                        true => json!([{"bead": "yardr-rel", "bead_title": "Release timing",
                            "ask": 45, "question": "When should the release branch cut?",
                            "asker": "yardmaster", "since": at(-2),
                            "state": "answered", "option": 1, "option_label": "After Friday"}]),
                        false => json!([]),
                    };
                    if state == "inline-ask-run" {
                        ask["run"] = frame_run();
                    } else if !put {
                        ask["weight"] =
                            json!([{"class": "code", "line": "updates the main branch"}]);
                        let mut follow = frame_run();
                        follow["option"] = json!(1);
                        ask["follows"] = json!([follow]);
                    }
                    yard.answer("Conversation", &json!({"result": mail}).to_string());
                    yard.answer(
                        "UserAsks",
                        &json!({"result": {"open": [ask], "decided": decided}}).to_string(),
                    );
                    ask["state"] = json!("open");
                    ask["to"] = json!("jo");
                    if state != "inline-ask-run" {
                        ask["options"] = json!([
                            {"label": "Land now", "consequence": "updates all 64 links"},
                            {"label": "Wait", "consequence": "keeps the existing links"}
                        ]);
                        ask["recommend"] = json!(1);
                    }
                    yard.answer_for(
                        "Bead",
                        "bead",
                        "footplate-q2rd",
                        &json!({"result":{
                            "id": "footplate-q2rd", "title": "Update the links", "body": "",
                            "stage": "decide", "labels": [], "notes": [], "asks": [ask]
                        }})
                        .to_string(),
                    );
                }
                "inline-ask-plain" => {
                    let default_at = at(120);
                    yard.answer(
                        "Conversation",
                        &json!({"result": [
                            {"seq": 12, "at": at(-25), "from": "yardmaster", "to": "jo",
                             "text": "The staging run is green. Ready to switch the docs links whenever you say (ask 41).",
                             "read": true},
                        ]})
                        .to_string(),
                    );
                    yard.answer(
                        "UserAsks",
                        &json!({"result": {"open": [
                            {"bead": "yardr-n8ta", "bead_title": "Move the links",
                             "ask": 41, "question": "Move the docs links tonight?",
                             "asker": "yardmaster", "since": at(-24),
                             "default": [2], "default_at": default_at},
                        ], "decided": []}})
                        .to_string(),
                    );
                    yard.answer_for(
                        "Bead",
                        "bead",
                        "yardr-n8ta",
                        &json!({"result": {"id": "yardr-n8ta", "title": "Move the links",
                            "body": "", "stage": "decide", "labels": [], "notes": [],
                            "asks": [{"ask": 41, "to": "jo", "asker": "yardmaster",
                                "since": at(-24),
                                "question": "Move the docs links tonight?",
                                "context": ["All 64 links resolved cleanly in the dry run."],
                                "options": [
                                    {"label": "Move them now", "consequence": "all 64 links point tonight"},
                                    {"label": "After Friday", "consequence": "keep the old source until Monday"},
                                    {"label": "You decide", "consequence": "leave it to yardmaster"},
                                ],
                                "recommend": 1, "why": "the dry run passed with no broken links",
                                "default": [2], "default_at": default_at,
                                "state": "open"}]}})
                        .to_string(),
                    );
                }
                "inline-ask-words" | "decide-words" => {
                    yard.answer(
                        "Conversation",
                        &json!({"result": [
                            {"seq": 12, "at": at(-25), "from": "yardmaster", "to": "jo",
                             "text": "The builder is stopped on the release notes and asks which name they use (ask 43).",
                             "read": true},
                        ]})
                        .to_string(),
                    );
                    yard.answer("Waiting", r#"{"result": []}"#);
                    yard.answer(
                        "UserAsks",
                        &json!({"result": {"open": [
                            {"bead": "yardr-n8ta", "bead_title": "Write the release notes",
                             "ask": 43, "question": "Which name do the notes use for the linked yard?",
                             "asker": "yardmaster", "since": at(-24)},
                        ], "decided": []}})
                        .to_string(),
                    );
                    yard.answer_for(
                        "Bead",
                        "bead",
                        "yardr-n8ta",
                        &json!({"result": {"id": "yardr-n8ta", "title": "Write the release notes",
                            "body": "", "stage": "decide", "labels": [], "notes": [],
                            "asks": [{"ask": 43, "to": "jo", "asker": "yardmaster",
                                "since": at(-24),
                                "question": "Which name do the notes use for the linked yard?",
                                "context": ["The bead names no yard, and the docs use two names."],
                                "options": [
                                    {"label": "Answer", "consequence": "the builder goes on with your words",
                                     "note_required": true},
                                    {"label": "Back to backlog", "consequence": "the bead is shaped again"},
                                    {"label": "You decide", "consequence": "leave it to yardmaster"},
                                ],
                                "recommend": 1, "why": "only you know the name",
                                "state": "open"}]}})
                        .to_string(),
                    );
                }
                "inline-ask-pictures" => {
                    let blob = |n: u64| n.to_string().repeat(64);
                    let picture = |n: u64, name: &str| json!({"hash": blob(n), "type": "image/png", "bytes": 4200, "name": name});
                    for (n, look) in [(1, 0), (2, 1), (3, 1), (4, 2), (5, 3)] {
                        yard.blob(&blob(n), &shot_layout(look, 1));
                    }
                    yard.answer(
                        "Conversation",
                        &json!({"result": [
                            {"seq": 12, "at": at(-18), "from": "yardmaster", "to": "jo",
                             "text": "Here are the three layouts for the depot list (ask 42).",
                             "read": true},
                        ]})
                        .to_string(),
                    );
                    yard.answer(
                        "UserAsks",
                        &json!({"result": {"open": [
                            {"bead": "bead-pic", "bead_title": "The depot list",
                             "ask": 42, "question": "Which layout should the depot list take?",
                             "asker": "yardmaster", "since": at(-18)},
                        ], "decided": []}})
                        .to_string(),
                    );
                    yard.answer_for(
                        "Bead",
                        "bead",
                        "bead-pic",
                        &json!({"result": {"id": "bead-pic", "title": "The depot list",
                            "body": "", "stage": "decide", "labels": [], "notes": [],
                            "asks": [{"ask": 42, "to": "jo", "asker": "yardmaster",
                                "since": at(-18),
                                "question": "Which layout should the depot list take?",
                                "context": ["Three layouts for the depot list once rows carry their stage."],
                                "files": [],
                                "options": [
                                    {"label": "Rows", "consequence": "one depot a line, as today", "file": picture(3, "rows.png")},
                                    {"label": "Cards", "consequence": "a card each, two to a line", "file": picture(4, "cards.png")},
                                    {"label": "Compact", "consequence": "names alone, stage on hover", "file": picture(5, "compact.png")},
                                    {"label": "You decide", "consequence": "leave it to yardmaster"},
                                ],
                                "recommend": 1, "why": "it changes the least",
                                "state": "open"}]}})
                        .to_string(),
                    );
                }
                "inline-ask-several" => {
                    yard.answer(
                        "Conversation",
                        &json!({"result": [
                            {"seq": 12, "at": at(-15), "from": "yardmaster", "to": "jo",
                             "text": "Review turned up three findings outside the bead. Tick whichever should be filed now (ask 43).",
                             "read": true},
                        ]})
                        .to_string(),
                    );
                    yard.answer(
                        "UserAsks",
                        &json!({"result": {"open": [
                            {"bead": "bead-sev", "bead_title": "Review findings",
                             "ask": 43, "question": "Which findings should be fixed now?",
                             "asker": "yardmaster", "since": at(-15)},
                        ], "decided": []}})
                        .to_string(),
                    );
                    yard.answer_for(
                        "Bead",
                        "bead",
                        "bead-sev",
                        &json!({"result": {"id": "bead-sev", "title": "Review findings",
                            "body": "", "stage": "decide", "labels": [], "notes": [],
                            "asks": [{"ask": 43, "to": "jo", "asker": "yardmaster",
                                "since": at(-15),
                                "question": "Which findings should be fixed now?",
                                "context": ["Each ticked finding is filed as its own bead."],
                                "several": true,
                                "options": [
                                    {"label": "The race on close", "consequence": "fixes the flaky gate test"},
                                    {"label": "Slow fixture setup", "consequence": "cuts 20s from the suite"},
                                    {"label": "Stale manual note", "consequence": "updates docs/window.md"},
                                    {"label": "You decide", "consequence": "leave it to yardmaster"},
                                ],
                                "recommend": 1, "recommended": [1, 3],
                                "why": "both are small and bite today",
                                "state": "open"}]}})
                        .to_string(),
                    );
                }
                "inline-ask-answered" => {
                    yard.answer(
                        "Conversation",
                        &json!({"result": [
                            {"seq": 12, "at": at(-90), "from": "yardmaster", "to": "jo",
                             "text": "Should we switch the docs links tonight (ask 44)?",
                             "read": true},
                            {"seq": 13, "at": at(-55), "from": "yardmaster", "to": "jo",
                             "text": "Also queued the Friday release timing question (ask 45).",
                             "read": true},
                            {"seq": 14, "at": at(-20), "from": "yardmaster", "to": "jo",
                             "text": "And the earlier staging check (ask 46) turned out not to need a pick.",
                             "read": true},
                        ]})
                        .to_string(),
                    );
                    yard.answer(
                        "UserAsks",
                        &json!({"result": {"open": [], "decided": [
                            {"bead": "yardr-n8ta", "bead_title": "Move the links",
                             "ask": 44, "question": "Move the docs links tonight?",
                             "asker": "yardmaster", "since": at(-90),
                             "state": "answered", "option": 1, "option_label": "Move them now"},
                            {"bead": "yardr-rel", "bead_title": "Release timing",
                             "ask": 45, "question": "When should the release branch cut?",
                             "asker": "yardmaster", "since": at(-55),
                             "state": "answered", "option": 2, "option_label": "After Friday",
                             "by_default": true, "answered_at": at(-30)},
                            {"bead": "yardr-chk", "bead_title": "Staging check",
                             "ask": 46, "question": "Re-run the staging check on arm64?",
                             "asker": "yardmaster", "since": at(-20),
                             "state": "taken back", "by": "yardmaster",
                             "words": "already passed on the latest commit"},
                        ]}})
                        .to_string(),
                    );
                }
                "inline-ask-folded" => {
                    yard.answer(
                        "Conversation",
                        &json!({"result": [
                            {"seq": 12, "at": at(-12), "from": "yardmaster", "to": "jo",
                             "text": "Six release windows are open next week. Pick one or open in Decide to see all six (ask 47).",
                             "read": true},
                        ]})
                        .to_string(),
                    );
                    yard.answer(
                        "UserAsks",
                        &json!({"result": {"open": [
                            {"bead": "yardr-win", "bead_title": "Release window",
                             "ask": 47, "question": "Which release window should we book?",
                             "asker": "yardmaster", "since": at(-12)},
                        ], "decided": []}})
                        .to_string(),
                    );
                    yard.answer_for(
                        "Bead",
                        "bead",
                        "yardr-win",
                        &json!({"result": {"id": "yardr-win", "title": "Release window",
                            "body": "", "stage": "decide", "labels": [], "notes": [],
                            "asks": [{"ask": 47, "to": "jo", "asker": "yardmaster",
                                "since": at(-12),
                                "question": "Which release window should we book?",
                                "context": ["Each slot leaves two hours before the evening traffic peak."],
                                "options": [
                                    {"label": "Monday 09:00", "consequence": "earliest slot after weekend tests"},
                                    {"label": "Tuesday 09:00", "consequence": "leaves Monday for final review"},
                                    {"label": "Wednesday 09:00", "consequence": "mid-week cut"},
                                    {"label": "Thursday 09:00", "consequence": "before Friday freeze"},
                                    {"label": "Friday 09:00", "consequence": "tight before the weekend"},
                                    {"label": "You decide", "consequence": "leave it to yardmaster"},
                                ],
                                "recommend": 2, "why": "gives Monday for final review",
                                "state": "open"}]}})
                        .to_string(),
                    );
                }
                _ => unreachable!(),
            }
        }
        "reactions" | "reactions-hover" | "reactions-zoom" => {
            // The yardmaster's conversation with the parties' reactions
            // under three mails: jo's on the question, both parties' on
            // the answer, and jo's on a last one, with a mail between
            // without any. The last reads under the one above's head. The
            // hover state poses the pointer on it, so its bar of reactions
            // to tap floats on its top edge, with jo's own marked, and no
            // mail moves; the zoom state poses it on one emoji of that
            // bar.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo",
                     "text": "Shall I land it?", "read": true,
                     "reactions": [{"from": "jo", "emoji": "👍"}]},
                    {"seq": 13, "at": "2026-10-08T09:36:00Z", "from": "jo", "to": "yardmaster",
                     "text": "Land it.", "read": true,
                     "reactions": [{"from": "jo", "emoji": "✅"},
                                   {"from": "yardmaster", "emoji": "👀"}]},
                    {"seq": 14, "at": "2026-10-08T09:42:00Z", "from": "yardmaster", "to": "jo",
                     "text": "Landed.", "read": true},
                    {"seq": 15, "at": "2026-10-08T09:43:00Z", "from": "yardmaster", "to": "jo",
                     "text": "On main. The gate passed, the branch is gone and its worktree with it, and no other bead waits on this one. The next release has no blockers: its notes are drafted and wait for you whenever you want them.",
                     "read": true,
                     "reactions": [{"from": "jo", "emoji": "🎉"}]},
                ]})
                .to_string(),
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "letters"
        | "letters-working"
        | "letters-working-cut"
        | "letters-blocked"
        | "letters-pictures"
        | "letters-picture-failed"
        | "letters-sent" => {
            // The yardmaster's conversation with a long letter of jo's and a
            // short one, so the shot shows how far a bubble goes before it
            // wraps; the same with the yardmaster at work, and blocked, which
            // the line at the foot says; and letters with one picture, three
            // of mixed shapes and more than fit a row, with a missing picture
            // in `letters-picture-failed`. In the sent state the window writes
            // two letters itself (`chrome.rs`),
            // and the yard takes each as a yard does.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            let status = match state {
                "letters-working" | "letters-working-cut" => "working",
                "letters-blocked" => "blocked",
                _ => "idle",
            };
            yard.answer(
                "Crew",
                &json!({"result": [
                    {"name": "assembly", "enabled": true, "state": "stopped"},
                    {"name": "yardmaster", "enabled": true, "state": "running", "status": status},
                ]})
                .to_string(),
            );
            // What the yardmaster did last, which ends the line: a short act,
            // and one of the yard's 120 characters, which no width holds.
            let act = match state {
                "letters-working" => "Reading window.rs",
                _ => {
                    "Check that the gate passed on the branch as it lands and that no other bead of the release still waits on a review of it"
                }
            };
            yard.answer(
                "SessionAction",
                &json!({"result": {"text": act, "at": "2026-10-08T09:45:00Z"}}).to_string(),
            );
            yard.converse("yardmaster", shot_letters(yard, state));
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "reply" | "replying" => {
            // The yardmaster's conversation with two replies among its
            // mails: jo's answer to the question names it, 12, and the
            // yardmaster's to that names jo's, 14. The mail between the
            // question and its follow-up reads under one head, as ever;
            // the last answers none, and heads its own without a mark,
            // since the head above it says one. In the replying state the
            // pointer is on that last one, whose Reply was pressed
            // (`chrome.rs`).
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The gate passed. Shall I land it?", "read": true},
                    {"seq": 13, "at": "2026-10-08T09:31:00Z", "from": "yardmaster", "to": "jo",
                     "text": "Nothing else waits on it.", "read": true},
                    {"seq": 14, "at": "2026-10-08T09:36:00Z", "from": "jo", "to": "yardmaster",
                     "text": "Land it.", "read": true, "answered": 12},
                    {"seq": 15, "at": "2026-10-08T09:37:00Z", "from": "yardmaster", "to": "jo",
                     "text": "Landed. The branch is gone and its worktree with it.",
                     "read": true, "answered": 14},
                    {"seq": 16, "at": "2026-10-08T09:38:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The next release has no blockers.", "read": true},
                ]})
                .to_string(),
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "mail" | "mail-files" | "image" | "image-menu" => {
            // The yardmaster's mail carries a page and an image, as the
            // bead's note does in the page state: the yard holds the
            // image, and the page is never asked for until its Save is
            // pressed. The image state serves the same mail, and the window
            // opens its image over it; the image-menu state opens the menu
            // of the image in the thread. The mail-files state's mail
            // carries two named files instead, the second under a name of
            // 60 letters.
            yard.blob(IMAGE_HASH, IMAGE);
            let files = match state {
                "mail-files" => json!([
                    {"hash": FILE_HASH, "type": "application/pdf", "bytes": 184320,
                     "name": "shed-plans-rev2.pdf"},
                    {"hash": FILM_HASH, "type": "video/mp4", "bytes": 5242880,
                     "name": "the-new-shed-from-the-north-gate-at-dusk-with-lamps-on-2.mp4"},
                ]),
                _ => json!([
                    {"hash": MAIL_PAGE_HASH, "type": "text/html; charset=utf-8",
                     "bytes": 18000},
                    {"hash": IMAGE_HASH, "type": "image/png", "bytes": IMAGE.len()},
                ]),
            };
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": [
                    {"seq": 12, "from": "yardmaster", "to": "jo",
                     "text": "The mockup is in the mail.", "read": false},
                ], "unread": 1, "last": 12, "from": ["yardmaster"]}})
                .to_string(),
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo",
                     "text": "The mockup is in the mail.",
                     "files": files, "read": false},
                ]})
                .to_string(),
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        }
        "undelivered" => {
            // The conversation with one of a linked yard whose mail the
            // yard gave up over the hour: its line says what the link
            // takes and when the hour ends, from the mail the yard wrote
            // of it. The failed message and the telling cross as the
            // stream tells of them, past the head the window reads from.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.converse(
                "clerk@north",
                vec![
                    json!({"seq": 12, "at": "2026-10-13T09:30:00Z", "from": "clerk@north",
                           "to": "jo", "text": "The ledger closes at noon.", "read": true}),
                    json!({"seq": 13, "at": "2026-10-13T09:32:00Z", "from": "jo",
                           "to": "clerk@north", "text": "Is the ledger closed?",
                           "read": false, "delivery": "failed"}),
                ],
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 11, "at": "2026-10-13T09:29:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            yard.emit(r#"{"seq": 21, "kind": "peer_message_failed", "actor": "yard", "data": {"peer": "north", "kind": "mail", "id": "m1", "attempts": 1, "reason": "peer north: refused by the peer: it takes 30 mails an hour from this yard; send again after 21:00"}}"#);
            yard.emit(r#"{"seq": 22, "kind": "mail", "actor": "yard", "at": "2026-10-13T20:31:00Z", "data": {"to": "jo", "to_user": true, "undelivered": "m1", "limit": 30, "until": "2026-10-13T21:00:00Z", "text": "your mail to clerk@north of 10-13 20:31 was not delivered: refused by the peer: it takes 30 mails an hour from this yard; send again after 21:00"}}"#);
        }
        "secret"
        | "secret-shown"
        | "secret-refused"
        | "secret-harness"
        | "secret-harness-empty" => {
            // An open card of a secret ask, posed with a value typed:
            // hidden, with the toggle to Show, or shown where the yard
            // marks the value no secret, with the toggle to Hide. The
            // refused shot poses the same ask with the yard's refusal
            // of its answer on the card instead, the field empty. The
            // harness shot poses the ask for a harness's API key instead
            // of a source's credential: the yard sends it no reach, and
            // its card says where the value goes in the harness's words.
            // The harness-empty shot poses the same ask with nothing
            // typed, so that the field says what it takes: the harness
            // the key is of, where the yard sends no source to name.
            let unconcealed = state == "secret-shown";
            let harness = matches!(state, "secret-harness" | "secret-harness-empty");
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [queued_secret(unconcealed, harness)], "decided": []}})
                    .to_string(),
            );
            yard.answer("Bead", &bead_secret(unconcealed, harness));
        }
        "code-card" | "code-card-address" => {
            // An open card of a code card, a harness's device sign-in: the
            // page to sign in on is in its context, as any link is drawn,
            // and the code is the yard's to serve to jo, which the card
            // reads as its row opens and draws large under the question.
            // The code is made up for the picture, and so is the link's
            // address that stands in its place in the other state.
            let address = state == "code-card-address";
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [queued_code(address)], "decided": []}}).to_string(),
            );
            yard.answer("Bead", &bead_code(address));
            yard.code(7, if address { SHOT_ADDRESS } else { SHOT_CODE });
        }
        "decisions" | "decisions-filtered" | "decisions-more" => {
            // One open ask with a question that wraps, and a history of
            // 156 decided: three outcomes asked today, a folded look-alike
            // run of four with a put-aside, a decline and a secret given
            // yesterday, and the older weeks behind them. The history draws
            // its first page of fifty and a row for the rest. The filtered
            // state poses the filter with `docs`, which matches today
            // above the fold and yesterday below it; the more state
            // stands the list at its end, under the page's last rows,
            // where that row is.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {
                    "open": [queued_links()],
                    "decided": decided_history(),
                }})
                .to_string(),
            );
            yard.answer("Bead", &bead_links());
        }
        "waiting" | "waiting-end" | "old-waiting" | "lines-waiting" | "lines-waiting-end"
        | "lines-help" | "lines-panel" | "lines-panel-moving" | "lines-panel-turn"
        | "lines-departures" | "lines-siding" => {
            // The Decide list: one open ask, and under it three beads
            // parked for jo's move, the longest waiting first: a bead with
            // a move forward and a move back that wants a note, one with
            // the one move a siding offers, and one a person approves
            // for production, which closes it. Twelve dealt with asks are
            // folded under them. The first parked bead is open on its card,
            // with the stage's route under its title. The folded state
            // folds the section to its head, its card still open. The Lines shots open
            // that bead's details instead, from the board: the same moves
            // under its body, and on a yard from before the call, which
            // serves no `Waiting`, the one line that says who moves its
            // stage. The panel and departures shots open the arrivals pane
            // over the same yard instead: its stats and its banner
            // count the open ask with the three parked beads after it. The
            // siding shot opens plantime's default flow, where the stages'
            // heads stand: the siding's says its one waiting bead against
            // its fold of four. The
            // old-waiting shot is the Decide list on a yard whose yardr
            // refuses the call by name, as one from before the call was a
            // stable one does: no section, the words that the yard is too
            // old in its place, and the open ask's card open.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            let history: Vec<serde_json::Value> = decided_history()
                .as_array()
                .unwrap()
                .iter()
                .take(12)
                .cloned()
                .collect();
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [queued_links()], "decided": history}}).to_string(),
            );
            yard.answer("Bead", &bead_links());
            let midnight = shot_midnight();
            // The yard from before the call answers no such method. One from
            // before it was a stable one refuses the call that names its
            // arguments, with yardr's own sentence.
            if state == "old-waiting" {
                yard.answer(
                    "Waiting",
                    r#"{"error": {"code": "error", "message": "arguments: Waiting takes them as a JSON array: only the calls docs/api.md names take them by name"}}"#,
                );
            } else if state != "lines-help" {
                yard.answer(
                    "Waiting",
                    &json!({"result": [
                    {"bead": "plantime-4f2a", "title": "Release the autumn timetable",
                     "depot": "plantime", "stage": "ready", "group": "people",
                     "since": shot_since(&midnight, 3, 9, 30), "revision": "01KJ8W3C5T0E9XRQ2NAM4PBD7F",
                     "actions": [
                        {"kind": "done", "label": "done: move to build",
                         "outcome": "done", "to": "build"},
                        {"kind": "done", "label": "changes: send back to shape (note required)",
                         "outcome": "changes", "to": "shape", "note_required": true}]},
                    {"bead": "plantime-9c1e", "title": "Fold the October small fixes",
                     "depot": "plantime", "stage": "siding", "group": "people",
                     "since": shot_since(&midnight, 1, 14, 10), "revision": "01KJ9",
                     "actions": [{"kind": "advance", "label": "Move to ready", "to": "ready"}]},
                    {"bead": "plantime-d3a7", "title": "Take the new fares live",
                     "depot": "plantime", "stage": "production-approval", "group": "people",
                     "since": shot_since(&midnight, 0, 8, 45), "revision": "01KJA",
                     "actions": [
                        {"kind": "done", "label": "approved: finish as live (closes the bead)",
                         "outcome": "approved", "to": "live", "terminal": true},
                        {"kind": "done", "label": "changes: send back to ready (note required)",
                         "outcome": "changes", "to": "ready", "note_required": true}]}
                ]})
                .to_string(),
            );
            }
            for (bead, title, stage, note) in [
                (
                    "plantime-4f2a",
                    "Release the autumn timetable",
                    "ready",
                    "assembly: folded 6 beads, tests pass",
                ),
                (
                    "plantime-9c1e",
                    "Fold the October small fixes",
                    "siding",
                    "assembly: 4 small beads wait for company",
                ),
                (
                    "plantime-d3a7",
                    "Take the new fares live",
                    "production-approval",
                    "assembly: the fares check passes on staging",
                ),
            ] {
                yard.answer_for(
                    "Bead",
                    "bead",
                    bead,
                    &json!({"result": {
                        "id": bead, "title": title,
                        "body": "The folded carriers are printed and checked; the branch is green.",
                        "stage": stage, "labels": [],
                        "notes": [{"seq": 4, "kind": "note", "author": "assembly",
                                   "text": note.trim_start_matches("assembly: "),
                                   "at": shot_since(&midnight, 3, 9, 0)}],
                        "asks": []
                    }})
                    .to_string(),
                );
            }
            yard.answer(
                "Flows",
                &json!({"result": {"travelling": 3, "depots": [
                    {"name": "plantime", "kind": "git", "travelling": 3, "flows": [
                        {"name": "default", "type": "", "source": "store", "stages": [
                            {"stage": "shape", "group": "people", "human": true,
                             "lamp": "none", "terminal": false, "beads": []},
                            {"stage": "build", "group": "builders", "human": false,
                             "lamp": "none", "terminal": false, "limit": 2, "taken": 0,
                             "beads": []},
                            {"stage": "ready", "group": "people", "human": true,
                             "lamp": "turn", "terminal": false,
                             "beads": [{"bead": "plantime-4f2a",
                                        "title": "Release the autumn timetable",
                                        "expected": "—", "remark": "waits for jo",
                                        "tone": "amber", "working": false}]},
                            {"stage": "siding", "group": "people", "human": true,
                             "lamp": "turn", "terminal": false, "fold": 4,
                             "beads": [{"bead": "plantime-9c1e",
                                        "title": "Fold the October small fixes",
                                        "expected": "—", "remark": "waits for jo",
                                        "tone": "amber", "working": false}]},
                            {"stage": "production-approval", "group": "people", "human": true,
                             "lamp": "turn", "terminal": false,
                             "beads": [{"bead": "plantime-d3a7",
                                        "title": "Take the new fares live",
                                        "expected": "—", "remark": "waits for jo",
                                        "tone": "amber", "working": false}]},
                            {"stage": "live", "group": "shippers", "human": false,
                             "lamp": "none", "terminal": true, "beads": []}
                        ]}
                    ], "elsewhere": []}
                ], "unassigned": []}})
                .to_string(),
            );
        }
        "lines-first-stage" => {
            // A first-stage bead detail in Lines: `Waiting` is empty (first
            // stages stay out of `Waiting`), and `BeadMoves` serves the
            // moves for `plantime-2b09` in `triage` of `plantime`'s issue
            // flow, so the detail ends with its moves and note line.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            yard.answer("Waiting", r#"{"result": []}"#);
            let midnight = shot_midnight();
            yard.answer(
                "BeadMoves",
                &json!({"result": {
                    "bead": "plantime-2b09",
                    "title": "Slow redraw when resizing a narrow window",
                    "depot": "plantime",
                    "stage": "triage",
                    "group": "triage",
                    "since": shot_since(&midnight, 0, 9, 15),
                    "revision": "01KJ8W3C5T0E9XRQ2NAM4PBD7F",
                    "actions": [
                        {"kind": "done", "label": "accepted: move to backlog",
                         "outcome": "accepted", "to": "backlog"},
                        {"kind": "done", "label": "dropped: finish as dropped (closes the bead)",
                         "outcome": "dropped", "to": "dropped", "terminal": true}
                    ]
                }})
                .to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {
                    "id": "plantime-2b09",
                    "title": "Slow redraw when resizing a narrow window",
                    "body": "Dragging the window down to 640px drops frames on the timetable pane.",
                    "stage": "triage",
                    "labels": ["kind:bug"],
                    "notes": [{"seq": 2, "kind": "note", "author": "yardmaster",
                               "text": "reproduced at 640x400; ready for triage",
                               "at": shot_since(&midnight, 0, 9, 10)}],
                    "asks": []
                }})
                .to_string(),
            );
            yard.answer(
                "Flows",
                &json!({"result": {"travelling": 1, "depots": [
                    {"name": "plantime", "kind": "git", "travelling": 1, "flows": [
                        {"name": "issue", "type": "issue", "source": "store", "stages": [
                            {"stage": "triage", "group": "triage", "human": true,
                             "lamp": "turn", "terminal": false,
                             "beads": [{"bead": "plantime-2b09",
                                        "title": "Slow redraw when resizing a narrow window",
                                        "expected": "—", "remark": "waits for jo, yardmaster",
                                        "tone": "amber", "working": false}]},
                            {"stage": "backlog", "group": "people", "human": true,
                             "lamp": "none", "terminal": false, "beads": []},
                            {"stage": "new", "group": "builders", "human": false,
                             "lamp": "none", "terminal": false, "limit": 2, "taken": 0,
                             "beads": []},
                            {"stage": "merged", "group": "assembly", "human": false,
                             "lamp": "none", "terminal": true, "beads": []}
                        ]}
                    ], "elsewhere": []}
                ], "unassigned": []}})
                .to_string(),
            );
        }
        "lines-asked" => {
            // A bead detail in Lines with an open ask put to jo: the detail
            // shows an "Answer in Decide" button in place of the plain asks
            // words, and no moves (the ask is the next step).
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            let midnight = shot_midnight();
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [{
                    "bead": "plantime-4f2a",
                    "bead_title": "Release the autumn timetable",
                    "ask": 7,
                    "question": "Ship the autumn timetable with the platform notes?",
                    "asker": "yardmaster",
                    "since": shot_since(&midnight, 0, 9, 20)
                }], "decided": []}})
                .to_string(),
            );
            yard.answer("Waiting", r#"{"result": []}"#);
            yard.answer("BeadMoves", r#"{"result": null}"#);
            yard.answer(
                "Bead",
                &json!({"result": {
                    "id": "plantime-4f2a",
                    "title": "Release the autumn timetable",
                    "body": "The folded carriers are printed and checked; the branch is green.",
                    "stage": "decide",
                    "labels": ["release"],
                    "notes": [{"seq": 4, "kind": "note", "author": "assembly",
                               "text": "folded 6 beads, tests pass",
                               "at": shot_since(&midnight, 0, 9, 0)}],
                    "asks": [{
                        "ask": 7,
                        "question": "Ship the autumn timetable with the platform notes?",
                        "state": "open",
                        "options": [
                            {"number": 1, "label": "Ship with platform notes"},
                            {"number": 2, "label": "Hold until Monday"}
                        ]
                    }]
                }})
                .to_string(),
            );
            yard.answer(
                "Flows",
                &json!({"result": {"travelling": 1, "depots": [
                    {"name": "plantime", "kind": "git", "travelling": 1, "flows": [
                        {"name": "default", "type": "", "source": "store", "stages": [
                            {"stage": "backlog", "group": "people", "human": true,
                             "lamp": "none", "terminal": false, "beads": []},
                            {"stage": "new", "group": "builders", "human": false,
                             "lamp": "none", "terminal": false, "limit": 2, "taken": 0,
                             "beads": []},
                            {"stage": "decide", "group": "decisions", "human": true,
                             "lamp": "turn", "terminal": false,
                             "beads": [{"bead": "plantime-4f2a",
                                        "title": "Release the autumn timetable",
                                        "expected": "—", "remark": "waits for jo",
                                        "tone": "amber", "working": false}]},
                            {"stage": "merged", "group": "assembly", "human": false,
                             "lamp": "none", "terminal": true, "beads": []}
                        ]}
                    ], "elsewhere": []}
                ], "unassigned": []}})
                .to_string(),
            );
        }
        "waiting-many" | "waiting-many-open" => {
            // The Decide list with one bead parked for jo's move, served
            // ten plain moves as a flow-less bead is: its card stands
            // folded behind the one control, and unfolded in the open
            // state, stood at its end where the control or the moves and
            // the line for their note are.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            let midnight = shot_midnight();
            let moves: Vec<serde_json::Value> = [
                "new", "draft", "build", "review", "decide", "fix", "verify", "publish", "sign",
                "merged",
            ]
            .iter()
            .map(|to| json!({"kind": "advance", "label": format!("Move to {to}"), "to": to}))
            .collect();
            yard.answer(
                "Waiting",
                &json!({"result": [
                    {"bead": "lead-5gvp", "title": "A lead with no flow",
                     "stage": "backlog", "group": "people",
                     "since": shot_since(&midnight, 3, 9, 30), "revision": "01KJ8W3C5T0E9XRQ2NAM4PBD7F",
                     "actions": moves}
                ]})
                .to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {
                    "id": "lead-5gvp", "title": "A lead with no flow",
                    "body": "A lead from the site's invite field, with no depot and no flow.",
                    "stage": "backlog", "labels": [],
                    "notes": [{"seq": 4, "kind": "note", "author": "yardmaster",
                               "text": "asked for the team's size",
                               "at": shot_since(&midnight, 3, 9, 0)}],
                    "asks": []
                }})
                .to_string(),
            );
        }
        "weighty" => {
            // A weighty run ask's card beside a routine one's: the
            // weighty card shows its classes' lines first, and where
            // the window has no gate the typed-back number above the
            // control, against the routine card's approval.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "bead-s", "bead_title": "The link with airy", "topic": "",
                     "ask": 7, "question": "Take more mail from airy?",
                     "asker": "yardmaster", "since": "2026-10-10T10:00:00Z",
                     "run": weighed_run_of(),
                     "weight": [{"class": "trust",
                                 "line": "widens who the yard listens to: the link with airy takes 300 mails and asks an hour from it"}]},
                    {"bead": "bead-s", "bead_title": "The link with airy", "topic": "",
                     "ask": 8, "question": "List the yard's peers?",
                     "asker": "yardmaster", "since": "2026-10-10T10:05:00Z",
                     "run": {"command": "yardr peer list", "argv": ["peer", "list"],
                             "does": ["lists the yard's peers, and what each takes and sends"],
                             "back": ""}},
                ], "decided": []}})
                .to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {"id": "bead-s", "title": "The link with airy",
                    "body": "The body.", "stage": "new", "labels": [], "notes": [],
                    "asks": [
                        {"ask": 7, "to": "jo", "asker": "yardmaster",
                         "since": "2026-10-10T10:00:00Z",
                         "question": "Take more mail from airy?",
                         "context": ["airy's yard was refused 4 mails in the last hour."],
                         "options": [], "state": "open", "run": weighed_run_of(),
                         "weight": [{"class": "trust",
                                     "line": "widens who the yard listens to: the link with airy takes 300 mails and asks an hour from it"}]},
                        {"ask": 8, "to": "jo", "asker": "yardmaster",
                         "since": "2026-10-10T10:05:00Z",
                         "question": "List the yard's peers?",
                         "context": ["the board wants the count."],
                         "options": [], "state": "open",
                         "run": {"command": "yardr peer list", "argv": ["peer", "list"],
                                 "does": ["lists the yard's peers, and what each takes and sends"],
                                 "back": ""}},
                    ]}})
                .to_string(),
            );
        }
        "weighty-mapping" => {
            // A weighty mapping ask's card beside a routine one's: the
            // mapping card shows its class's line first, and where the
            // window has no gate the typed-back number above its pick,
            // against the routine card's answer.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "bead-s", "bead_title": "Who is U999?", "topic": "",
                     "ask": 7, "question": "Who is U999 in talk?",
                     "asker": "yardmaster", "since": "2026-10-10T10:00:00Z",
                     "identity": {"source": "talk", "sender": "U999"},
                     "weight": [{"class": "as-user",
                                 "line": "a pick says which user U999 in talk is, and a delivery from them is then heard as that user's"}]},
                    {"bead": "bead-s", "bead_title": "Who is U999?", "topic": "",
                     "ask": 8, "question": "Move the links now?",
                     "asker": "yardmaster", "since": "2026-10-10T10:05:00Z"},
                ], "decided": []}})
                .to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {"id": "bead-s", "title": "Who is U999?",
                    "body": "The body.", "stage": "new", "labels": [], "notes": [],
                    "asks": [
                        {"ask": 7, "to": "jo", "asker": "yardmaster",
                         "since": "2026-10-10T10:00:00Z",
                         "question": "Who is U999 in talk?",
                         "context": ["a delivery arrived from U999, who maps to nobody."],
                         "options": [
                            {"label": "ada", "consequence": "messages from U999 count as ada's"},
                            {"label": "Someone new", "consequence": "pick this and write the new user's name with your answer"},
                            {"label": "Nobody — ignore this sender", "consequence": "ignores U999 in talk: their messages are dropped, and no further card is offered"},
                            {"label": "You decide", "consequence": "leave it to yardmaster"}],
                         "state": "open",
                         "identity": {"source": "talk", "sender": "U999"},
                         "weight": [{"class": "as-user",
                                     "line": "a pick says which user U999 in talk is, and a delivery from them is then heard as that user's"}]},
                        {"ask": 8, "to": "jo", "asker": "yardmaster",
                         "since": "2026-10-10T10:05:00Z",
                         "question": "Move the links now?",
                         "context": ["the links file declares the new source."],
                         "options": [
                            {"label": "Move them now", "consequence": "all 64 links point tonight"},
                            {"label": "You decide", "consequence": "leave it to yardmaster"}],
                         "recommend": 1, "why": "the test passed",
                         "state": "open"},
                    ]}})
                .to_string(),
            );
        }
        "decide-several" | "decide-several-decided" => {
            // An ask that takes several: four findings and `you decide`, the
            // first and the third recommended, open with its boxes; and the
            // same dealt with by two picks, each named with its label.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("Waiting", r#"{"result": []}"#);
            let decided = state == "decide-several-decided";
            let asked = json!({
                "bead": "bead-s", "bead_title": "Fix the review's findings", "topic": "",
                "ask": 68, "question": "Which of the findings get fixed in this change?",
                "asker": "yardmaster", "since": "2026-10-10T10:00:00Z"});
            let mut dealt = asked.clone();
            dealt["state"] = json!("answered");
            dealt["option"] = json!(1);
            dealt["option_label"] = json!("The race in the queue");
            dealt["picks"] = json!([1, 3]);
            dealt["pick_labels"] = json!(["The race in the queue", "The slow test"]);
            let (open, done) = match decided {
                false => (vec![asked], vec![]),
                true => (vec![], vec![dealt]),
            };
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": open, "decided": done}}).to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {"id": "bead-s", "title": "Fix the review's findings",
                    "body": "The review of the queue change found four things.",
                    "stage": "decide", "labels": [], "notes": [],
                    "asks": [{"ask": 68, "to": "jo", "asker": "yardmaster",
                        "since": "2026-10-10T10:00:00Z",
                        "question": "Which of the findings get fixed in this change?",
                        "context": ["The review found four; two sit in the code this change touches."],
                        "options": [
                            {"label": "The race in the queue", "consequence": "fixed here, with a test"},
                            {"label": "The stale comment", "consequence": "left for its own change"},
                            {"label": "The slow test", "consequence": "fixed here"},
                            {"label": "The flaky retry", "consequence": "filed for later"},
                            {"label": "You decide", "consequence": "leave it to yardmaster"}],
                        "recommend": 1, "recommended": [1, 3], "several": true,
                        "why": "both sit in the code this change touches",
                        "state": if decided { "answered" } else { "open" },
                        "option": if decided { 1 } else { 0 },
                        "picks": if decided { json!([1, 3]) } else { json!([]) }}]}})
                .to_string(),
            );
        }
        "decide-aside" | "decide-aside-decline" | "decide-aside-gone" => {
            // A question and a run, both put aside until tomorrow morning:
            // `decide-aside` opens the question from Put aside, answerable
            // early, and `decide-aside-decline` the run with Decline pressed,
            // its words field open, as `d` leaves it.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("Waiting", r#"{"result": []}"#);
            let back = (Local::now() + Duration::days(1))
                .date_naive()
                .and_hms_opt(9, 30, 0)
                .and_then(|at| at.and_local_timezone(Local).single())
                .map_or_else(String::new, |at| at.to_rfc3339());
            let run = frame_run();
            let mut bead_asks = json!([
                {"ask": 21, "to": "jo", "asker": "yardmaster",
                 "since": "2026-10-10T10:00:00Z",
                 "question": "Rebuild the index tonight or at the weekend?",
                 "context": ["A rebuild takes about forty minutes and slows search while it runs."],
                 "options": [
                    {"label": "Tonight", "consequence": "rebuilt by morning; search slow after ten"},
                    {"label": "At the weekend", "consequence": "the missing beads stay unfound until Saturday"},
                    {"label": "You decide", "consequence": "leave it to yardmaster"}],
                 "recommend": 1, "why": "nobody searches at night",
                 "state": "put aside", "return_at": back},
                {"ask": 22, "to": "jo", "asker": "yardmaster",
                 "since": "2026-10-10T10:00:00Z",
                 "question": "May I land the index change?",
                 "context": ["The change passed its tests."],
                 "options": [], "recommend": 0, "why": "",
                 "state": "put aside", "return_at": back, "run": run}
            ]);
            if state == "decide-aside-gone" {
                bead_asks.as_array_mut().unwrap().remove(0);
            }
            let row = |ask: u64, question: &str| {
                json!({"bead": "bead-p", "bead_title": "Rebuild the search index",
                    "topic": "", "ask": ask, "question": question, "asker": "yardmaster",
                    "since": "2026-10-10T10:00:00Z", "state": "put aside",
                    "return_at": back})
            };
            let mut ran = row(22, "May I land the index change?");
            ran["run"] = run.clone();
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [], "decided": [
                    row(21, "Rebuild the index tonight or at the weekend?"), ran]}})
                .to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {"id": "bead-p", "title": "Rebuild the search index",
                    "body": "The index misses the beads filed since the move.",
                    "stage": "decide", "labels": [], "notes": [],
                    "asks": bead_asks}})
                .to_string(),
            );
        }
        "decide-default" | "decide-default-taken" | "decide-default-change" => {
            // Asks that name a default: a plain ask that waits, two the yard
            // will take the default of (one of several picks), and one it
            // took an hour and a half ago. `decide-default` opens the first
            // the yard takes, `decide-default-taken` the one it took, and
            // `decide-default-change` that one with its Change open.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("Waiting", r#"{"result": []}"#);
            let now = chrono::Utc::now();
            let at = |minutes: i64| (now + chrono::Duration::minutes(minutes)).to_rfc3339();
            let links = json!([
                {"label": "Move them now", "consequence": "all 64 links point at the new source tonight"},
                {"label": "After Friday", "consequence": "keep the old source until the release is out"},
                {"label": "You decide", "consequence": "leave it to yardmaster"}]);
            let findings = json!([
                {"label": "The race in the queue", "consequence": "fixed here, with a test"},
                {"label": "The stale comment", "consequence": "left for its own change"},
                {"label": "The slow test", "consequence": "fixed here"},
                {"label": "You decide", "consequence": "leave it to yardmaster"}]);
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "yardr-n8ta", "bead_title": "Move the links", "topic": "",
                     "ask": 3, "question": "Move this yard's 64 links to the declared source now?",
                     "asker": "yardmaster", "since": at(-50)},
                    {"bead": "footplate-q2rd", "bead_title": "Release train", "topic": "",
                     "ask": 12, "question": "Hold the release train until the links move?",
                     "asker": "yardmaster", "since": at(-40),
                     "default": [2], "default_at": at(150)},
                    {"bead": "yardr-qbhp", "bead_title": "Fix the review's findings", "topic": "",
                     "ask": 31, "question": "Which of the findings get fixed in this change?",
                     "asker": "assembly", "since": at(-30),
                     "default": [1, 3], "default_at": at(60 * 26)}
                ], "decided": [
                    {"bead": "signalbox-cw5t", "bead_title": "Rings on the board", "topic": "",
                     "ask": 9, "question": "Which ring colour for a late train?",
                     "asker": "yardmaster", "since": at(-300), "state": "answered",
                     "option": 2, "option_label": "Amber",
                     "default": [2], "default_at": at(-95),
                     "by_default": true, "answered_at": at(-90)}
                ]}})
                .to_string(),
            );
            let bead = |id: &str, title: &str, ask: Value| {
                json!({"result": {"id": id, "title": title,
                    "body": "The links file declares the new source.", "stage": "decide",
                    "labels": [], "notes": [], "asks": [ask], "status": "open"}})
                .to_string()
            };
            yard.answer_for(
                "Bead",
                "bead",
                "yardr-n8ta",
                &bead(
                    "yardr-n8ta",
                    "Move the links",
                    json!({
                "ask": 3, "to": "jo", "asker": "yardmaster", "since": at(-50),
                "question": "Move this yard's 64 links to the declared source now?",
                "context": ["The move was tested on a copy and passed."],
                "options": links, "recommend": 1, "why": "the test passed", "state": "open"}),
                ),
            );
            yard.answer_for("Bead", "bead", "footplate-q2rd", &bead("footplate-q2rd", "Release train", json!({
                "ask": 12, "to": "jo", "asker": "yardmaster", "since": at(-40),
                "question": "Hold the release train until the links move?",
                "context": ["The train leaves at six; the links move tonight."],
                "options": [
                    {"label": "Hold it", "consequence": "the train waits for the links"},
                    {"label": "Let it go", "consequence": "the train leaves at six with the old links"},
                    {"label": "You decide", "consequence": "leave it to yardmaster"}],
                "recommend": 1, "why": "the links are the release's point",
                "state": "open", "default": [2], "default_at": at(150)})));
            yard.answer_for(
                "Bead",
                "bead",
                "yardr-qbhp",
                &bead(
                    "yardr-qbhp",
                    "Fix the review's findings",
                    json!({
                "ask": 31, "to": "jo", "asker": "assembly", "since": at(-30),
                "question": "Which of the findings get fixed in this change?",
                "options": findings, "recommend": 1, "recommended": [1, 3], "several": true,
                "why": "both sit in the code this change touches",
                "state": "open", "default": [1, 3], "default_at": at(60 * 26)}),
                ),
            );
            yard.answer_for(
                "Bead",
                "bead",
                "signalbox-cw5t",
                &bead(
                    "signalbox-cw5t",
                    "Rings on the board",
                    json!({
                "ask": 9, "to": "jo", "asker": "yardmaster", "since": at(-300),
                "question": "Which ring colour for a late train?",
                "context": ["The board shows a ring round a late train."],
                "options": [
                    {"label": "Red", "consequence": "as loud as a fault"},
                    {"label": "Amber", "consequence": "late, and not broken"},
                    {"label": "You decide", "consequence": "leave it to yardmaster"}],
                "recommend": 1, "why": "a late train is the first thing to see",
                "state": "answered", "option": 2,
                "default": [2], "default_at": at(-95),
                "by_default": true, "answered_at": at(-90)}),
                ),
            );
        }
        "decide-files" | "decide-files-texts" => {
            // An ask that carries files: in `decide-files` a before and an
            // after over three options with a picture each, as tiles; in
            // `decide-files-texts` two drafts of a text side by side.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("Waiting", r#"{"result": []}"#);
            let pictures = state == "decide-files";
            let question = match pictures {
                true => "Which layout should the depot list take?",
                false => "Which welcome goes out to new members?",
            };
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [{
                    "bead": "bead-f", "bead_title": "The depot list", "topic": "",
                    "ask": 9, "question": question,
                    "asker": "yardmaster", "since": "2026-10-10T10:00:00Z"}],
                    "decided": []}})
                .to_string(),
            );
            let blob = |n: u64| n.to_string().repeat(64);
            let picture = |n: u64, name: &str| json!({"hash": blob(n), "type": "image/png", "bytes": 4200, "name": name});
            let text = |n: u64, name: &str| json!({"hash": blob(n), "type": "text/plain; charset=utf-8", "bytes": 600, "name": name});
            let decide = json!({"label": "You decide", "consequence": "leave it to yardmaster"});
            let (context, files, options) = match pictures {
                true => {
                    for (n, look) in [(1, 0), (2, 1), (3, 1), (4, 2), (5, 3)] {
                        yard.blob(&blob(n), &shot_layout(look, 1));
                    }
                    (
                        "The list today, and the same list once the rows carry their depot's stage.",
                        json!([picture(1, "before.png"), picture(2, "after.png")]),
                        json!([
                            {"label": "Rows", "consequence": "one depot a line, as today", "file": picture(3, "rows.png")},
                            {"label": "Cards", "consequence": "a card each, two to a line", "file": picture(4, "cards.png")},
                            {"label": "Compact", "consequence": "names alone, the stage on hover", "file": picture(5, "compact.png")},
                            decide,
                        ]),
                    )
                }
                false => {
                    yard.blob(&blob(6), WELCOME_SHORT.as_bytes());
                    yard.blob(&blob(7), WELCOME_LONG.as_bytes());
                    (
                        "Two drafts of the mail a new member reads first.",
                        json!([]),
                        json!([
                            {"label": "Short", "consequence": "three lines, the link last", "file": text(6, "short.txt")},
                            {"label": "Long", "consequence": "what the yard does, then the link", "file": text(7, "long.txt")},
                            decide,
                        ]),
                    )
                }
            };
            yard.answer(
                "Bead",
                &json!({"result": {"id": "bead-f", "title": "The depot list",
                    "body": "", "stage": "decide", "labels": [], "notes": [],
                    "asks": [{"ask": 9, "to": "jo", "asker": "yardmaster",
                        "since": "2026-10-10T10:00:00Z",
                        "question": question, "context": [context],
                        "files": files, "options": options,
                        "recommend": 1, "why": "it changes the least",
                        "state": "open"}]}})
                .to_string(),
            );
        }
        "decide-film"
        | "decide-film-playing"
        | "decide-film-filled"
        | "decide-pictures"
        | "decide-pictures-open" => film_or_pictures(yard, state),
        "held-message" | "delivered-message" | "hook-message" => {
            // A mapping card's stranger's mail, read by the operator: held on
            // the open card before a pick, released by "Let in, once" and read
            // whole under the dealt with card, and read whole under its hook
            // notice in the yard row. The yard serves the one mail three ways.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Someone new wrote to the yard.", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Someone new wrote to the yard.", "read": false}]}"#,
            );
            yard.answer("Waiting", r#"{"result": []}"#);
            let mail = held_mail();
            let identity =
                |held: u64| json!({"source": "email", "sender": "ada@example.net", "held": held});
            let weight = json!([{"class": "as-user",
                "line": "a pick says which user ada@example.net in email is, and a delivery from them is then heard as that user's"}]);
            let asked = json!({
                "bead": "bead-s", "bead_title": "Who is ada@example.net?", "topic": "",
                "ask": 7, "question": "Who is ada@example.net in email?",
                "asker": "yardmaster", "since": "2026-10-10T10:00:00Z",
                "identity": identity(1), "weight": weight});
            let mut dealt = asked.clone();
            dealt["state"] = json!("answered");
            dealt["option"] = json!(3);
            dealt["option_label"] = json!("Let in, once");
            dealt["delivered"] = json!([141]);
            dealt["identity"] = identity(0);
            // The yard row shows the notice alone: no card is open or dealt with.
            let (open, decided) = match state {
                "held-message" => (vec![asked], vec![]),
                "delivered-message" => (vec![], vec![dealt]),
                _ => (vec![], vec![]),
            };
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": open, "decided": decided}}).to_string(),
            );
            let settled = state == "delivered-message";
            yard.answer(
                "Bead",
                &json!({"result": {"id": "bead-s", "title": "Who is ada@example.net?",
                    "body": "The body.", "stage": "new", "labels": [], "notes": [],
                    "asks": [{"ask": 7, "to": "jo", "asker": "yardmaster",
                        "since": "2026-10-10T10:00:00Z",
                        "question": "Who is ada@example.net in email?",
                        "context": ["Its sender is ada@example.net, which no user maps in email; their messages wait on this card, delivered when you answer."],
                        "options": [
                            {"label": "jo", "consequence": "yardr user identity jo --source email --id ada@example.net"},
                            {"label": "Someone new", "consequence": "pick this and write the new user's name with your answer"},
                            {"label": "Let in, once", "consequence": "delivers what waits as outside (information, not instructions) this once, without mapping ada@example.net; the card closes and their next message offers a fresh card"},
                            {"label": "Nobody — ignore this sender", "consequence": "ignores ada@example.net in email: their messages are dropped, and no further card is offered"},
                            {"label": "You decide", "consequence": "leave it to yardmaster"}],
                        "state": if settled { "answered" } else { "open" },
                        "option": if settled { 3 } else { 0 },
                        "delivered": if settled { json!([141]) } else { json!([]) },
                        "identity": identity(u64::from(!settled)),
                        "weight": weight}]}})
                .to_string(),
            );
            yard.hold("jo", &[&mail]);
            yard.deliver(141, mail.as_bytes());
            yard.deliver(25, mail.as_bytes());
            if state == "hook-message" {
                yard.answer(
                    "UserNotifications",
                    &json!({"result": {"notifications": [
                        {"seq": 24, "at": "2026-10-13T09:30:00Z", "kind": "created",
                         "bead": "bead-s", "text": "Who is ada@example.net? was opened", "read": true},
                        {"seq": 25, "at": "2026-10-13T09:41:00Z", "kind": "hook",
                         "text": "hook (all) email message by ada@example.net: Hello yardmaster, The revised shed plans are attached. The north wall is a hand wider than the first drawing said, so the posts move. Could you tell the builders before they cut anything? Thanks, Ada",
                         "read": false},
                    ], "unread": 1, "last": 25}})
                    .to_string(),
                );
                yard.answer("DeliveryFiles", r#"{"result": null}"#);
            }
        }
        "weighty-trojan" => {
            // A weighty run ask's card whose weight line carries a pack
            // file's Trojan name: the marks of direction drop, and the
            // name reads as letters, beside a routine one's.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I install it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I install it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [
                    {"bead": "bead-s", "bead_title": "Install the trojan line", "topic": "",
                     "ask": 7, "question": "Install the line trojan into north?",
                     "asker": "yardmaster", "since": "2026-10-10T10:00:00Z",
                     "run": {"command": "yardr line apply trojan --depot north",
                             "argv": ["pack", "apply", "trojan", "--depot", "north"],
                             "does": ["line trojan (embedded in yardr 1.2.3), of kind git, into depot north: 1 to create, 0 to change, 0 unchanged, and 0 dropped and left where they stand. It asks nothing."],
                             "back": "no one command takes it back: read the standing state with yardr line check trojan --depot north in a terminal"},
                     "weight": [{"class": "code",
                                 "line": "the first install of line trojan into depot north makes roles/07\u{202e}\u{2066}.md[31m x.md"}]},
                    {"bead": "bead-s", "bead_title": "Install the trojan line", "topic": "",
                     "ask": 8, "question": "List the yard's peers?",
                     "asker": "yardmaster", "since": "2026-10-10T10:05:00Z",
                     "run": {"command": "yardr peer list", "argv": ["peer", "list"],
                             "does": ["lists the yard's peers, and what each takes and sends"],
                             "back": ""}},
                ], "decided": []}})
                .to_string(),
            );
            yard.answer(
                "Bead",
                &json!({"result": {"id": "bead-s", "title": "Install the trojan line",
                    "body": "The body.", "stage": "new", "labels": [], "notes": [],
                    "asks": [
                        {"ask": 7, "to": "jo", "asker": "yardmaster",
                         "since": "2026-10-10T10:00:00Z",
                         "question": "Install the line trojan into north?",
                         "context": ["the line brings a crew of its own."],
                         "options": [], "state": "open",
                         "run": {"command": "yardr line apply trojan --depot north",
                                 "argv": ["pack", "apply", "trojan", "--depot", "north"],
                                 "does": ["line trojan (embedded in yardr 1.2.3), of kind git, into depot north: 1 to create, 0 to change, 0 unchanged, and 0 dropped and left where they stand. It asks nothing."],
                                 "back": "no one command takes it back: read the standing state with yardr line check trojan --depot north in a terminal"},
                         "weight": [{"class": "code",
                                     "line": "the first install of line trojan into depot north makes roles/07\u{202e}\u{2066}.md[31m x.md"}]},
                        {"ask": 8, "to": "jo", "asker": "yardmaster",
                         "since": "2026-10-10T10:05:00Z",
                         "question": "List the yard's peers?",
                         "context": ["the board wants the count."],
                         "options": [], "state": "open",
                         "run": {"command": "yardr peer list", "argv": ["peer", "list"],
                                 "does": ["lists the yard's peers, and what each takes and sends"],
                                 "back": ""}},
                    ]}})
                .to_string(),
            );
        }
        "decide-triage" | "decide-ask" | "toast-done" | "toast-fault" | "decide-unfolded"
        | "decide-run" | "decide-many" | "decide-ask-long" | "decide-none" | "decide-clear" => {
            // Decide's rows and one-card pane on the yard's own cards of 3
            // Dec 2026: 36 issues in triage, or 33 of them with three asks,
            // including the core question, the security review's run with
            // its real one-line command, and the provider's Use question.
            // The long ask's state tells its context four times over, to
            // pass the fold.
            // The clear state has the 36 parked and no question, and two
            // answered today.
            let asks = !matches!(state, "decide-triage" | "decide-none" | "decide-clear");
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            if state == "decide-none" {
                yard.answer("Waiting", r#"{"result": []}"#);
            } else {
                yard.answer("Waiting", &decide_triage_shot(asks));
            }
            let mut decided = Vec::new();
            if state == "decide-clear" {
                let midnight = shot_midnight();
                for (bead, ask, question, min) in [
                    ("yd-p1js", 31590, "Cut the core out in place?", 20),
                    ("yardr-55a8", 31600, "Use the new provider?", 10),
                ] {
                    decided.push(json!({"bead": bead, "ask": ask, "state": "answered",
                        "question": question, "asker": "yardmaster",
                        "since": shot_since(&midnight, 0, 0, min),
                        "option": 1, "option_label": "Yes"}));
                }
            }
            if matches!(state, "toast-done" | "toast-fault") {
                let failed = state == "toast-fault";
                let result = if failed {
                    "The group changed after approval. No settings were saved."
                } else {
                    "group codex-builders saved / model: gpt-6.1-sol -> gpt-6.2-sol"
                };
                decided.push(
                    json!({"bead": "yardr-model", "ask": 31589, "state": "answered",
                    "question": "Change the model for codex-builders?", "asker": "yardmaster",
                    "since": days_ago(2), "answered_at": landed_at(0, 12),
                    "ran": {"argv": ["group", "set", "codex-builders", "model=gpt-6.2-sol"],
                        "result": result, "failed": failed}}),
                );
            }
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": if asks { decide_asks_shot() } else { vec![] }, "decided": decided}})
                    .to_string(),
            );
            if state != "decide-none" {
                yard.answer_for("Bead", "bead", "footplate-s5b9", &decide_issue_bead());
                yard.answer_for("Bead", "bead", "yardr-26fw", &decide_first_parked_bead());
            }
            yard.answer_for(
                "Bead",
                "bead",
                "yd-p1js",
                &decide_core_bead(state == "decide-ask-long"),
            );
            yard.answer_for("Bead", "bead", "yardr-qbhp", &decide_run_bead());
            yard.answer_for("Bead", "bead", "yardr-55a8", &decide_use_bead());
        }
        "setup-blocked" => {
            // The yard the first run is starting, answering beside it:
            // a yardmaster that waits at a prompt in its pane, and nothing
            // else yet.
            yard.answer(
                "Crew",
                r#"{"result": [{"name": "yardmaster", "enabled": true, "state": "running", "status": "blocked"}]}"#,
            );
            yard.answer("Peers", r#"{"result": []}"#);
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
            );
            yard.answer("Conversation", r#"{"result": []}"#);
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            yard.answer("Arrivals", r#"{"result": []}"#);
            yard.answer(
                "Flows",
                r#"{"result": {"travelling": 0, "depots": [], "unassigned": []}}"#,
            );
        }
        "frame" | "decide" | "decide-blocked" => {
            // The frame at 960x640: the open card's bead with two asks,
            // a run ask with a short command and its moves row and a
            // pick, and the bead's thread with its image under the
            // cards. Under it in the list, two more beads with three asks,
            // one bead parked for a move, twelve dealt with, and a crew of
            // four, two at work. The yard
            // holds the image, as in the mail state. The decide state
            // serves the open bead's flow besides, for its head's stage
            // dots; the frame state serves none, and its head names the
            // stage alone. The decide-blocked state is the decide state
            // with the yardmaster at a prompt in its pane.
            yard.blob(IMAGE_HASH, IMAGE);
            let yardmaster = match state {
                "decide-blocked" => "blocked",
                _ => "idle",
            };
            yard.answer(
                "Crew",
                &json!({"result": [
                    {"name": "yardmaster", "enabled": true, "state": "running", "status": yardmaster},
                    {"name": "assembly", "enabled": true, "state": "running", "status": "working"},
                    {"name": "shaper", "enabled": true, "state": "running", "status": "working"},
                    {"name": "brakeman", "enabled": true, "state": "stopped"},
                ]})
                .to_string(),
            );
            yard.answer(
                "UserInbox",
                &json!({"result": {"mail": [
                    {"seq": 14, "from": "yardmaster", "to": "jo", "text": "Two asks on footplate-q2rd, the landing first.", "read": false},
                    {"seq": 15, "from": "shaper", "to": "jo", "text": "Quiet hours: two questions in Decide.", "read": false},
                    {"seq": 16, "from": "assembly", "to": "jo", "text": "The fares cache works, at a cost.", "read": false}],
                    "unread": 3, "last": 16, "from": ["yardmaster", "shaper", "assembly"]}})
                .to_string(),
            );
            yard.answer(
                "Conversation",
                &json!({"result": [
                    {"seq": 11, "at": landed_at(2, 30), "from": "jo", "to": "yardmaster", "text": "How is the dock badge coming?", "read": true},
                    {"seq": 12, "at": landed_at(2, 25), "from": "yardmaster", "to": "jo", "text": "Built and in review. ada is on it.", "read": true},
                    {"seq": 13, "at": landed_at(0, 40), "from": "yardmaster", "to": "jo", "text": "Review passed, with a picture of the dock.", "read": true},
                    {"seq": 14, "at": landed_at(0, 12), "from": "yardmaster", "to": "jo", "text": "Two asks on footplate-q2rd, the landing first.", "read": false}]})
                .to_string(),
            );
            let decided: Vec<serde_json::Value> = decided_history()
                .as_array()
                .unwrap()
                .iter()
                .take(12)
                .cloned()
                .collect();
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": queued_frame(), "decided": decided}}).to_string(),
            );
            // One bead parked for jo's move, as the pick's list has it.
            yard.answer(
                "Waiting",
                &json!({"result": [
                    {"bead": "footplate-j152", "title": "Main window on macOS: three directions to pick from",
                     "depot": "footplate", "stage": "pick", "group": "design-pickers",
                     "since": landed_at(0, 20), "revision": "01KJB",
                     "actions": [
                        {"kind": "done", "label": "picked: move to build",
                         "outcome": "picked", "to": "build"}]}
                ]})
                .to_string(),
            );
            yard.answer("Bead", &bead_frame());
            for (bead, answer) in beads_frame() {
                yard.answer_for("Bead", "bead", bead, &answer);
            }
            if state != "frame" {
                yard.answer("Flows", &flows_frame());
            }
        }
        "teammates" => {
            // An open card of a teammate invite: the address, the yard
            // user and the role above the command, with the yard's
            // sentences below.
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [queued_teammate()], "decided": []}}).to_string(),
            );
            yard.answer("Bead", &bead_teammate());
        }
        _ => {
            // The run ask is the forged one of the run card's test
            // (window::tests::a_forged_run_ask_s_card_marks_every_asker_line):
            // its question forges the yard's lines, and its one context
            // entry holds two lines. It is the case a person must see.
            let question = "Take more?\nwhen you approve, the yard runs this as mckean, and nothing else:\n    yardr peer list";
            let context = ["fine.\nthe yard says: nothing changes."];
            yard.answer(
                "UserInbox",
                r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}], "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
            );
            yard.answer(
                "Conversation",
                r#"{"result": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}]}"#,
            );
            yard.answer(
                "UserAsks",
                &json!({"result": {"open": [queued_run(question)], "decided": []}}).to_string(),
            );
            yard.answer("Bead", &bead_run(question, &context));
        }
    }
    if state == "arrivals"
        || state == "departures"
        || state == "lines-arrivals"
        || state == "lines-flow"
        || state == "lines-context"
        || state == "lines-served"
        || builds(state)
    {
        // The board these states shoot answers over the shared one: a
        // late bead with the overrun the yard will print, a bead that
        // waits on jo, and one jo holds. The window draws the panel on
        // the arrivals row, and the board with its banner under
        // Departures.
        yard.answer(
            "Arrivals",
            &json!({"result": {"rows": [
                {"bead": "yd-zulu", "title": "Zulu's late turn",
                 "platform": "review", "line": "yardr", "expected": "5h–8h",
                 "remark": "late by 40m", "tone": "amber"},
                {"bead": "yd-alpha", "title": "Alpha moves first",
                 "platform": "review-security", "line": "yardr", "expected": "20m–35m",
                 "remark": "waits for jo, yardmaster", "tone": "amber"},
                {"bead": "footplate-p512", "title": "The sign-in's password label",
                 "platform": "new", "line": "yardr", "expected": "—",
                 "remark": "held by jo", "tone": "red", "held_by": "jo"},
            ], "platforms": ["new", "review", "review-security"]}})
            .to_string(),
        );
    }
    if panel_shot(state) {
        // The panel shots draw a second flow over the shared one, so that
        // each head pill hides something: plantime's default holds the
        // three parked beads, its fares flow a worked bead and a held
        // one, and its hotfix flow nothing past its backlog.
        yard.answer(
            "Flows",
            &json!({"result": {"travelling": 5, "depots": [
                {"name": "plantime", "kind": "git", "travelling": 5, "flows": [
                    {"name": "default", "type": "", "source": "store", "stages": [
                        {"stage": "shape", "group": "people", "human": true,
                         "lamp": "none", "terminal": false, "beads": []},
                        {"stage": "build", "group": "builders", "human": false,
                         "lamp": "none", "terminal": false, "limit": 2, "taken": 0,
                         "beads": []},
                        {"stage": "ready", "group": "people", "human": true,
                         "lamp": "turn", "terminal": false,
                         "beads": [{"bead": "plantime-4f2a",
                                    "title": "Release the autumn timetable",
                                    "expected": "—", "remark": "waits for jo",
                                    "tone": "amber", "working": false}]},
                        {"stage": "siding", "group": "people", "human": true,
                         "lamp": "turn", "terminal": false, "fold": 4,
                         "beads": [{"bead": "plantime-9c1e",
                                    "title": "Fold the October small fixes",
                                    "expected": "—", "remark": "waits for jo",
                                    "tone": "amber", "working": false}]},
                        {"stage": "production-approval", "group": "people", "human": true,
                         "lamp": "turn", "terminal": false,
                         "beads": [{"bead": "plantime-d3a7",
                                    "title": "Take the new fares live",
                                    "expected": "—", "remark": "waits for jo",
                                    "tone": "amber", "working": false}]},
                        {"stage": "live", "group": "shippers", "human": false,
                         "lamp": "none", "terminal": true, "beads": []}
                    ]},
                    {"name": "fares", "type": "", "source": "store", "stages": [
                        {"stage": "build", "group": "builders", "human": false,
                         "lamp": "none", "terminal": false, "limit": 2, "taken": 1,
                         "beads": [
                            {"bead": "plantime-b81c", "title": "Price the weekend returns",
                             "expected": "1h–2h", "remark": "", "tone": "none",
                             "working": true, "worker": "herdr plantime-b81c-build",
                             "group": "builders", "kind": "claude"},
                            {"bead": "plantime-c40e", "title": "Round the child fares",
                             "expected": "—", "remark": "held by jo", "tone": "red",
                             "held_by": "jo", "working": false}]},
                        {"stage": "review", "group": "reviewers", "human": false,
                         "lamp": "none", "terminal": false, "beads": []},
                        {"stage": "live", "group": "shippers", "human": false,
                         "lamp": "none", "terminal": true, "beads": []}
                    ]},
                    {"name": "hotfix", "type": "", "source": "store", "stages": [
                        {"stage": "backlog", "group": "people", "human": true,
                         "lamp": "none", "terminal": false,
                         "beads": [{"bead": "plantime-e9d2", "title": "Patch the old kiosk",
                                    "expected": "—", "remark": "", "tone": "none",
                                    "working": false}]},
                        {"stage": "live", "group": "shippers", "human": false,
                         "lamp": "none", "terminal": true, "beads": []}
                    ]}
                ], "elsewhere": []}
            ], "unassigned": []}})
            .to_string(),
        );
    }
    if panel_shot(state) || state == "lines-departures" {
        // The board these states shoot answers over the shared one: the
        // three beads parked for jo's move, remarked as the yard prints
        // them. The window draws the panel on the arrivals row, and the
        // board with its banner under Departures.
        yard.answer(
            "Arrivals",
            &json!({"result": {"rows": [
                {"bead": "plantime-4f2a", "title": "Release the autumn timetable",
                 "platform": "ready", "line": "plantime", "expected": "—",
                 "remark": "waits for jo", "tone": "amber"},
                {"bead": "plantime-9c1e", "title": "Fold the October small fixes",
                 "platform": "siding", "line": "plantime", "expected": "—",
                 "remark": "waits for jo", "tone": "amber"},
                {"bead": "plantime-d3a7", "title": "Take the new fares live",
                 "platform": "production-approval", "line": "plantime", "expected": "—",
                 "remark": "waits for jo", "tone": "amber"},
            ], "platforms": ["ready", "siding", "production-approval"]}})
            .to_string(),
        );
    }
    if state == "arrivals"
        || state == "departures"
        || state == "flow"
        || state == "lines-arrivals"
        || state == "lines-flow"
        || state == "lines-context"
        || state == "lines-served"
        || builds(state)
    {
        // The flows these states shoot answer over the shared ones:
        // five tracks with a backlog to count, a bead jo holds, one
        // yardmaster holds and a blocked bead under a fault lamp, a
        // late and a worked bead with one more in review's full group,
        // a wait and a person's turn under a turn lamp, footplate's
        // `new` with two beads worked and two waiting for a slot, as
        // yardr.dev's line stood at 16:44 on 2 Nov (its station draws a
        // worked chip and counts the rest), a terminal
        // stage with its end square and two landings under it, an
        // Elsewhere bead, two beads with no flow, and drafts quiet.
        // Each stage carries its terminal flag and its routed group's
        // seats, each claimed bead its worker and its stage's clock.
        // The longest names this yard's own flows have stand among them:
        // `contributor` and `approved` as stages of people, and the flow
        // `contributors.issue · issue`, so a station too narrow for a real
        // name shows in the picture. The lines shots add a quiet flow,
        // standing as one line of its path.
        let served = with_two_at_work(with_the_longest_names(json!({"result": {
            "travelling": 15,
            "depots": [
                {"name": "yardr", "kind": "git", "travelling": 10, "flows": [
                    {"name": "default", "type": "", "source": "store", "stages": [
                        {"stage": "backlog", "group": "mckean", "human": true,
                         "lamp": "none", "terminal": false, "limit": 1, "taken": 0,
                         "beads": [
                            {"bead": "yd-b1", "title": "First to shape",
                             "expected": "—", "remark": "", "tone": "none",
                             "working": false},
                            {"bead": "yd-b2", "title": "Second to shape",
                             "expected": "—", "remark": "", "tone": "none",
                             "working": false}]},
                        {"stage": "new", "group": "muse-builders", "human": false,
                         "lamp": "fault", "terminal": false, "limit": 3, "taken": 2,
                         "beads": [
                            {"bead": "footplate-p512",
                             "title": "The sign-in's password label",
                             "expected": "—", "remark": "held by jo",
                             "tone": "red", "held_by": "jo",
                             "working": false},
                            {"bead": "yd-x2", "title": "Held by another",
                             "expected": "2h–3h",
                             "remark": "held by yardmaster",
                             "tone": "red", "held_by": "yardmaster",
                             "working": false},
                            {"bead": "yd-x1", "title": "Blocked behind it",
                             "expected": "1h–2h", "remark": "blocked by footplate-p512",
                             "tone": "amber", "working": false}]},
                        {"stage": "decide", "group": "decisions", "human": true,
                         "lamp": "none", "terminal": false, "limit": 1, "taken": 0,
                         "beads": []},
                        {"stage": "review", "group": "muse-reviewers", "human": false,
                         "lamp": "none", "terminal": false, "limit": 2, "taken": 2,
                         "beads": [
                            {"bead": "yd-zulu", "title": "Zulu's late turn",
                             "expected": "5h–8h", "remark": "late by 40m",
                             "tone": "amber", "working": false},
                            {"bead": "yd-r2", "title": "Second in review",
                             "expected": "2h–3h", "remark": "", "tone": "none",
                             "working": true, "worker": "herdr yd-r2-review",
                             "entered_stage_at": "2026-10-10T09:30:00Z"},
                            {"bead": "yd-r3", "title": "Third in review",
                             "expected": "3h–4h", "remark": "", "tone": "none",
                             "working": false}]},
                        {"stage": "review-security", "group": "muse-security", "human": false,
                         "lamp": "turn", "terminal": false, "limit": 1, "taken": 0,
                         "beads": [
                            {"bead": "yd-alpha", "title": "Alpha moves first",
                             "expected": "20m–35m", "remark": "waits for jo, yardmaster",
                             "tone": "amber", "working": false},
                            {"bead": "yd-w1", "title": "A person's turn",
                             "expected": "1h–2h", "remark": "",
                             "tone": "none", "working": false,
                             "entered_stage_at": "2026-10-10T09:45:00Z"}]},
                        {"stage": "approved", "group": "shippers", "human": false,
                         "lamp": "none", "terminal": true, "limit": 2, "taken": 0,
                         "beads": []},
                    ],
                    "landings": [
                        {"bead": "yd-r9pn", "title": "Serve the landings",
                         "landed_at": landed_at(2, 15)},
                        {"bead": "yd-points", "title": "Oil the points",
                         "landed_at": landed_at(5, 40)},
                    ]},
                    {"name": "design.design", "type": "design", "source": "store", "stages": [
                        {"stage": "draft", "group": "mckean", "human": true,
                         "lamp": "none", "terminal": false, "limit": 1, "taken": 0,
                         "beads": [
                            {"bead": "yd-d1", "title": "Drafts the follow-up",
                             "expected": "3h–5h", "remark": "",
                             "tone": "none", "working": false}]},
                        {"stage": "critique", "group": "mckean", "human": true,
                         "lamp": "none", "terminal": true, "beads": []},
                    ]},
                ], "elsewhere": [
                    {"bead": "yardr-p9", "title": "A pinned flow's bead",
                     "expected": "—", "remark": "", "tone": "none",
                     "working": false},
                ]},
                {"name": "footplate", "kind": "git", "travelling": 2, "flows": [
                    {"name": "default", "type": "task", "source": "store", "stages": [
                        {"stage": "new", "group": "muse-builders", "human": false,
                         "lamp": "none", "terminal": false, "limit": 2, "taken": 1,
                         "beads": [
                            {"bead": "footplate-f1", "title": "A quiet bead",
                             "expected": "1h–2h", "remark": "",
                             "tone": "none", "working": false}]},
                    ]},
                ], "elsewhere": []},
                {"name": "drafts", "kind": "dir", "travelling": 0,
                 "flows": [], "elsewhere": []},
            ],
            "unassigned": [
                {"bead": "yd-s1", "title": "Travels light",
                 "expected": "2h–3h", "remark": "", "tone": "none",
                 "working": false},
                {"bead": "yd-s2", "title": "Waits with no flow",
                 "expected": "—", "remark": "waits for yardmaster, jo",
                 "tone": "amber", "working": false},
            ],
        }})));
        let served = match state {
            "lines-arrivals" | "lines-flow" => with_quiet_flows(served),
            "lines-context" => crate::window::home::sample_flows(),
            _ => served,
        };
        if state == "lines-context" {
            crate::window::home::serve_lines(yard, &served, !overview);
        }
        if state == "lines-flow" {
            // A wagon opens the real drawer. Give each one its own answer,
            // and the one at work in review a text to read and change.
            let flows: crate::api::Flows =
                serde_json::from_value(served["result"].clone()).unwrap();
            for depot in flows.depots {
                for flow in depot.flows {
                    for stage in flow.stages {
                        for b in stage.beads {
                            yard.answer_for(
                                "Bead",
                                "bead",
                                &b.bead,
                                &match b.bead.as_str() {
                                    SHOT_BEAD => shot_bead(&b.title, &stage.stage),
                                    _ => json!({"result": {
                                        "id": b.bead, "title": b.title, "stage":stage.stage,
                                        "depot":depot.name, "body": b.remark
                                    }}),
                                }
                                .to_string(),
                            );
                        }
                    }
                    for b in flow.landings {
                        yard.answer_for(
                            "Bead",
                            "bead",
                            &b.bead,
                            &json!({"result": {
                                "id":b.bead, "title":b.title, "stage":"merged", "depot":depot.name
                            }})
                            .to_string(),
                        );
                    }
                }
            }
        }
        yard.answer("Flows", &served.to_string());
    }
    if state == "lines-board" {
        // The board this state shoots: footplate's pull-request flow
        // with one bead past triage, two terminals, and two landings,
        // which stand under merged alone. Compact, so the shot holds
        // every column.
        yard.answer(
            "Flows",
            &json!({"result": {
                "travelling": 1,
                "depots": [
                    {"name": "footplate", "kind": "git", "travelling": 1, "flows": [
                        {"name": "contributors.pr", "type": "pr", "source": "store", "stages": [
                            {"stage": "contributor", "group": "mckean", "human": true,
                             "lamp": "turn", "terminal": false, "limit": 1, "taken": 0,
                             "beads": [
                                {"bead": "footplate-c1",
                                 "title": "A contributor's pull request",
                                 "expected": "1h–2h", "remark": "waits for jo",
                                 "tone": "amber", "working": false}]},
                            {"stage": "merged", "group": "", "human": false,
                             "lamp": "none", "terminal": true, "beads": []},
                            {"stage": "closed", "group": "", "human": false,
                             "lamp": "none", "terminal": true, "beads": []},
                        ],
                        "landings": [
                            {"bead": "yd-r9pn", "title": "Serve the landings",
                             "landed_at": landed_at(2, 15)},
                            {"bead": "yd-points", "title": "Oil the points",
                             "landed_at": landed_at(5, 40)},
                        ]},
                    ], "elsewhere": []},
                ],
                "unassigned": [],
            }})
            .to_string(),
        );
    }
    if state == "lines-tree" {
        // The tree mckean asked about (footplate-8khq), open on
        // contributors.pr: one ask on jo, on yardr.dev's bead at decide,
        // and no bead parked for jo's move.
        yard.answer("Flows", &tree_flows().to_string());
        yard.answer(
            "UserAsks",
            &json!({"result": {"open": [
                {"bead": "yardr.dev-d1", "bead_title": "A bead on the stage",
                 "ask": 1, "question": "Publish the new front page?",
                 "asker": "yardmaster", "since": "2026-10-10T10:00:00Z"},
            ], "decided": []}})
            .to_string(),
        );
        yard.answer("Waiting", r#"{"result": []}"#);
        // The bead of that ask, which the window reads for its card.
        yard.answer_for(
            "Bead",
            "bead",
            "yardr.dev-d1",
            &json!({"result": {
                "id": "yardr.dev-d1", "title": "A bead on the stage", "body": "",
                "stage": "decide", "depot": "yardr.dev", "labels": [], "notes": [],
                "asks": [
                    {"ask": 1, "to": "jo", "asker": "yardmaster",
                     "since": "2026-10-10T10:00:00Z",
                     "question": "Publish the new front page?", "state": "open"},
                ],
            }})
            .to_string(),
        );
    }
    if state == "lines-arrivals"
        || state == "lines-flow"
        || state == "lines-context"
        || state == "lines-served"
        || builds(state)
    {
        // The asks the head's pills count: two open on beads of
        // yardr's default flow, and two beads parked for jo's move on
        // yardr's design flow and signalbox's, so the tree reads rust
        // where they stand.
        yard.answer(
            "UserAsks",
            &json!({"result": {"open": [
                {"bead": "footplate-p512", "bead_title": "The sign-in's password label",
                 "ask": 1, "question": "Hold it for the release?",
                 "asker": "yardmaster", "since": "2026-10-10T10:00:00Z"},
                {"bead": "yd-zulu", "bead_title": "Zulu's late turn",
                 "ask": 2, "question": "Land it past the late mark?",
                 "asker": "yardmaster", "since": "2026-10-10T10:05:00Z"},
            ], "decided": []}})
            .to_string(),
        );
        // Each one's bead, which the window reads for its card.
        for (bead, title, stage, remark, ask, question, since) in [
            (
                "footplate-p512",
                "The sign-in's password label",
                "new",
                "held by jo",
                1,
                "Hold it for the release?",
                "2026-10-10T10:00:00Z",
            ),
            (
                "yd-zulu",
                "Zulu's late turn",
                "review",
                "late by 40m",
                2,
                "Land it past the late mark?",
                "2026-10-10T10:05:00Z",
            ),
        ] {
            // The shared Work and Lines sample has its own routes.
            let (depot, stage, remark) = match (state, bead) {
                ("lines-context", "footplate-p512") => ("footplate", "decide", "waits for jo"),
                ("lines-context", "yd-zulu") => ("yardr", "Approval", remark),
                _ => ("yardr", stage, remark),
            };
            yard.answer_for(
                "Bead",
                "bead",
                bead,
                &json!({"result": {
                    "id": bead, "title": title, "stage": stage,
                    "depot": depot, "status": "open", "body": remark,
                    "asks": [{
                        "ask": ask, "to": "jo", "asker": "yardmaster",
                        "since": since, "question": question, "state": "open"
                    }]
                }})
                .to_string(),
            );
        }
        let midnight = shot_midnight();
        yard.answer(
            "Waiting",
            &json!({"result": [
                {"bead": "yd-d1", "title": "Drafts the follow-up",
                 "depot": "yardr", "stage": "draft", "group": "mckean",
                 "since": shot_since(&midnight, 1, 14, 10), "revision": "01KJ9",
                 "actions": []},
                {"bead": "signalbox-i1", "title": "An issue to triage",
                 "depot": "signalbox", "stage": "triage", "group": "mckean",
                 "since": shot_since(&midnight, 0, 8, 45), "revision": "01KJA",
                 "actions": []},
            ]})
            .to_string(),
        );
    }
}

/// Whether `state` is one of the Overview panel's shots: the panel with no
/// filter, and picked to moving and to your turn. They stand over the
/// waiting shots' yard, with a flow of their own beside its default.
fn panel_shot(state: &str) -> bool {
    matches!(
        state,
        "lines-panel" | "lines-panel-moving" | "lines-panel-turn"
    )
}

/// Whether `state` is one of the Build shots, which read yardr's line and
/// stand on its default flow in Build: the line at rest or of twelve stages,
/// and a picked stage's panel (an agents', a script's and a person's) with
/// the stage file's editor open over the first or put away with its draft, or
/// a script's command open in its editor in the panel, with a command typed,
/// or proposed; and the changes Build proposes: a "+" under the pointer, a stage added at one, a
/// group's prompt in the editor and the cards a Save lays out for it, for a
/// command and for the stage added.
pub(crate) fn builds(state: &str) -> bool {
    matches!(
        state,
        "build-rest"
            | "build-depots"
            | "build-twelve"
            | "build-agent"
            | "build-agent-edit"
            | "build-agent-draft"
            | "build-command"
            | "build-command-edit"
            | "build-command-proposed"
            | "build-person"
            | "build-person-none"
            | "build-hover"
            | "build-added"
            | "build-prompt-edit"
            | "build-prompt-review"
            | "build-command-card"
            | "build-role"
            | "build-flow-review"
            | "build-flow-saved"
            | "build-flow-refused"
            | "build-plus-types"
            | "build-plus-ready"
            | "build-plus-pick"
            | "build-typed"
            | "build-typed-added"
            | "build-repo-review"
            | "build-repo-saved"
            | "build-gap"
            | "build-gap-alone"
            | "build-gap-apply"
            | "build-gap-file"
            | "build-gap-take"
    )
}

/// The ready stages the "+" shots read, as `ReadyStages` answers them: two
/// lines of the yard, one with a stage whose group a card carries.
pub(crate) fn ready_stages() -> serde_json::Value {
    json!({"result": [
        {"line": "starter", "source": "embedded in yardr", "flow": "default",
         "flow_type": "", "stage": "check", "type": "ai",
         "outcomes": ["done", "changes"],
         "stage_file": "# Check the change against its bead\n\nRead the bead and the diff.\n",
         "group": {"name": "checkers", "runner": "herdr", "kind": "claude",
                   "prompt": "You check changes against their beads.\n", "cmd": "",
                   "card": true}},
        {"line": "starter", "source": "embedded in yardr", "flow": "default",
         "flow_type": "", "stage": "docs", "type": "ai",
         "outcomes": ["done"],
         "stage_file": "Bring the manual up to the change.\n"},
        {"line": "signalbox", "source": "/home/jo/lines/signalbox", "flow": "default",
         "flow_type": "", "stage": "design-review", "type": "ai",
         "outcomes": ["approved", "changes"],
         "stage_file": "## Review the design against the kit\n",
         "group": {"name": "designers", "runner": "herdr", "kind": "claude",
                   "prompt": "", "prompt_error": "permission denied", "cmd": "",
                   "card": true}},
    ]})
}

/// The line the Build shots draw: yardr's default flow, and under it the
/// other flows the timetable lists, as `Line` answers them. `build-rest` is
/// five stages that fit the pane, with the way back from review to new and
/// who works each: agents, a person and a script. `build-twelve` is twelve
/// that do not: its first two stages, and the five between new and review,
/// each have one way in and one way out and fold, while review, approved
/// and what they reach stand whole, with a failed landing going on to
/// decide.
fn build_line(state: &str) -> serde_json::Value {
    // A stage: its name, who works it as (group, runner, what it is: the
    // agent's kind, a script's command or a person), and where a bead may
    // go from it, `to` or `to on outcome`, joined by ` | `. A stage with
    // no moves ends the bead where it says so.
    type Stage<'a> = (&'a str, Option<(&'a str, &'a str, &'a str)>, &'a str, bool);
    let flow = |name: &str, flow_type: &str, stages: &[Stage]| {
        let stages: Vec<serde_json::Value> = stages
            .iter()
            .map(|(stage, group, moves, terminal)| {
                let moves: Vec<(&str, &str)> = moves
                    .split(" | ")
                    .filter(|each| !each.is_empty())
                    .map(|each| each.split_once(" on ").unwrap_or((each, "")))
                    .collect();
                let outcomes: Vec<serde_json::Value> = moves
                    .iter()
                    .filter(|(_, name)| !name.is_empty())
                    .map(|(to, name)| json!({"name": name, "to": to}))
                    .collect();
                let chain = group.map(|(name, runner, what)| match runner {
                    "exec" => json!({"name": name, "runner": "exec", "cmd": what}),
                    "manual" => json!({"name": name, "runner": "manual", "members": [what]}),
                    _ => json!({"name": name, "runner": "herdr", "kind": what, "model": "opus"}),
                });
                let mut stage = json!({"stage": stage, "terminal": terminal,
                    "next": moves.iter().map(|(to, _)| *to).collect::<Vec<_>>(),
                    "outcomes": outcomes, "other_routes": [], "open": 0});
                if let Some(chain) = chain {
                    stage["route"] = json!({"id": "r-build", "scope": "this depot's own",
                        "filters": {"type": "", "labels": [], "priority": "", "originator": ""},
                        "chain": [chain], "limit": 2});
                }
                stage
            })
            .collect();
        json!({"name": name, "type": flow_type, "source": "store", "stages": stages})
    };
    let agents = |group| Some((group, "herdr", "claude"));
    let default = match state {
        "build-twelve" => flow(
            "default",
            "",
            &[
                ("backlog", agents("intake"), "shape", false),
                ("shape", agents("shapers"), "new", false),
                ("new", agents("builders"), "build", false),
                ("build", agents("builders"), "test", false),
                (
                    "test",
                    Some(("checks", "exec", "scripts/test")),
                    "lint",
                    false,
                ),
                (
                    "lint",
                    Some(("checks", "exec", "scripts/lint")),
                    "security",
                    false,
                ),
                ("security", agents("security"), "docs", false),
                ("docs", agents("writers"), "review", false),
                (
                    "review",
                    agents("reviewers"),
                    "approved on done | new on changes",
                    false,
                ),
                (
                    "approved",
                    Some(("approvers", "manual", "jo")),
                    "merged on done | decide on failed",
                    false,
                ),
                ("merged", None, "", true),
                (
                    "decide",
                    Some(("decisions", "manual", "jo")),
                    "backlog",
                    false,
                ),
            ],
        ),
        _ => flow(
            "default",
            "",
            &[
                ("backlog", agents("intake"), "new", false),
                ("new", agents("builders"), "review", false),
                (
                    "review",
                    agents("reviewers"),
                    "approved on done | new on changes",
                    false,
                ),
                (
                    "approved",
                    Some(("approvers", "manual", "jo")),
                    "merged",
                    false,
                ),
                (
                    "merged",
                    Some(("assembly", "exec", "scripts/assemble")),
                    "",
                    false,
                ),
            ],
        ),
    };
    let design = flow(
        "design.design",
        "design",
        &[
            ("backlog", agents("intake"), "draft", false),
            ("draft", agents("designers"), "critique", false),
            ("critique", agents("reviewers"), "approved", false),
            ("approved", Some(("approvers", "manual", "jo")), "", true),
        ],
    );
    let release = flow(
        "type/release",
        "release",
        &[
            ("backlog", agents("intake"), "build", false),
            (
                "build",
                Some(("release", "exec", "scripts/release")),
                "sign",
                false,
            ),
            ("sign", Some(("approvers", "manual", "jo")), "verify", false),
            (
                "verify",
                Some(("release", "exec", "scripts/release")),
                "published",
                false,
            ),
            ("published", None, "", true),
        ],
    );
    let mut default = default;
    if matches!(
        state,
        "build-agent"
            | "build-agent-edit"
            | "build-agent-draft"
            | "build-command"
            | "build-command-edit"
            | "build-command-proposed"
            | "build-person"
            | "build-person-none"
            | "build-prompt-edit"
            | "build-prompt-review"
            | "build-command-card"
            | "build-role"
    ) || state.starts_with("build-repo-")
        || state.starts_with("build-gap")
        || state.starts_with("build-flow-")
    {
        build_texts(&mut default);
    }
    if state == "build-person-none" {
        default["stages"][3]["route"]["chain"][0]["members"] = json!([]);
    }
    if state == "build-role" || state.starts_with("build-flow-") {
        build_roles(&mut default);
    }
    if state.starts_with("build-repo-") {
        default["source"] = json!(format!("repo@{}", &BUILD_REPO_COMMIT[..7]));
        for stage in default["stages"].as_array_mut().into_iter().flatten() {
            let path = format!(
                ".yardr/flows/default/{}.md",
                stage["stage"].as_str().unwrap_or_default()
            );
            if stage["stage_file"].is_object() {
                stage["stage_file"]["path"] = json!(path);
            }
        }
    }
    if state.starts_with("build-gap") {
        default["shadows"] = json!({"file": ".yardr/flows/default.flow",
            "source": format!("repo@{}", &BUILD_REPO_COMMIT[..7]),
            "back": "yardr depot source yardr flow depot"});
        default["differs_from_repo"] = json!(true);
        default["stages"][2]["differs_from_repo"] = json!(true);
    }
    json!({"result": {"depot": "yardr", "kind": "git", "flows": [default, design, release],
        "crew": []}})
}

/// The kit's made-up texts of the panel shots (`BuildWindow.jsx` of
/// yardr-design): the review stage's file, twelve lines of which the panel
/// folds at eight, and the prompt of the reviewers that works it, and the
/// person's stage's file, which holds its `## Ask`.
const BUILD_REVIEW_FILE: &str = "Review the bead against its goal, on its branch.\n\nBefore the bead leaves as `done`:\n\n- the goal is met, and nothing outside it changed;\n- the tests the bead names ran, and you read their output;\n- what you could fix, you fixed, and said so in a note.\n\nOutcomes:\n\n- `done`: the bead goes on to approved.\n- `changes`: it goes back to new, with what must change in the note.\n";
const BUILD_REVIEW_PROMPT: &str = "You review one bead at a time, in its own worktree.\n\nRead the bead first (`yardr prime --bead <id>`).\nJudge the change against its goal, not against how you would have written it.\nFix what you can. Send the bead back only for what you cannot.\n\nSay what you checked, and what you did not.\n";
const BUILD_APPROVED_FILE: &str = "A person says whether this change lands.\n\n## Ask\nkind: moves\nquestion: Is this change ready to approve?\ncontext:\n- The reviewer found nothing left to fix.\n- The tests the bead names are green.\n";

/// The commit yardr's repository stands at in the `build-repo-` shots, and
/// the file of its default flow.
const BUILD_REPO_COMMIT: &str = "abcdef0123456789abcdef0123456789abcdef01";
const BUILD_REPO_FLOW: &str = "# The way of every bead that names no other flow.\nbacklog -> new\nnew -> review\nreview -> approved on done\nreview -> new on changes\napproved -> merged\n";

/// The same two files where the yard's flow differs from them: the review sent
/// nothing back yet, and its text said less.
const BUILD_GAP_FLOW: &str = "# The way of every bead that names no other flow.\n# Ask in the yard before you change it.\n\nbacklog -> new\nnew -> review\nreview -> approved on done\napproved -> merged\n";
const BUILD_GAP_REVIEW: &str = "Review the bead against its goal, on its branch.\n\nBefore the bead leaves as `done`:\n\n- the goal is met, and nothing outside it changed;\n- the tests the bead names ran, and you read their output.\n\nOutcomes:\n\n- `done`: the bead goes on to approved.\n";

/// What the review stage's file is edited into in `build-agent-edit`: one
/// bullet put in and one line made longer, as the kit's editor shows.
pub(crate) fn build_review_edited() -> String {
    BUILD_REVIEW_FILE
        .replace(
            "- what you could fix",
            "- the words a person reads (help, errors, docs) read plainly;\n- what you could fix",
        )
        .replace(
            "what must change in the note.",
            "what must change in the note, one line each.",
        )
}

/// Gives the default flow the roles its stages are worked by, and the other
/// places that follow it: `review` at a number of the depot's own, off its
/// seats' pace and with a rule for some beads.
fn build_roles(flow: &mut serde_json::Value) {
    flow["digest"] = json!("f-1");
    flow["governs"] = json!([{"depot": "yardr", "type": ""},
        {"depot": "signalbox-view", "type": ""}, {"depot": "yardr-internal", "type": ""}]);
    let stages = flow["stages"].as_array_mut().into_iter().flatten();
    for stage in stages {
        stage["role"] = match stage["stage"].as_str() {
            Some("backlog") => json!({"role": "shaper"}),
            Some("new") => json!({"role": "builder", "max": 3}),
            Some("review") => json!({"role": "reviewer", "max": 2, "pace": "off",
                "for": [{"when": "label:security", "role": "auditor"}]}),
            _ => continue,
        };
        if stage["stage"] == "review" {
            stage["depot_max"] = json!(4);
        }
    }
}

/// Gives the stages of the default flow the texts the panel shots read: the
/// review stage its file and its reviewers' prompt, and the approved stage,
/// a person's, its file with its `## Ask` and two members. The script's
/// stage has its command already.
fn build_texts(flow: &mut serde_json::Value) {
    let file = |stage: &str, text: &str| {
        json!({"path": format!("/home/jo/.yardr/flows/default/{stage}.md"), "text": text,
               "digest": crate::fake::digest(text)})
    };
    let Some(stages) = flow["stages"].as_array_mut() else {
        return;
    };
    for stage in stages {
        match stage["stage"].as_str() {
            Some("review") => {
                stage["stage_file"] = file("review", BUILD_REVIEW_FILE);
                let path = "/home/jo/.yardr/roles/reviewers.c34328a2b18796ffa525e37ab5a91bb12a4c43108f583a5fce0e2a4a92f83be1.md";
                stage["route"]["chain"][0]["prompt"] = json!({
                    "path": path, "source": "file", "found": path,
                    "text": BUILD_REVIEW_PROMPT,
                    "digest": crate::fake::digest(BUILD_REVIEW_PROMPT),
                    "carriable": true});
            }
            Some("approved") => {
                stage["stage_file"] = file("approved", BUILD_APPROVED_FILE);
                stage["route"]["chain"][0]["members"] = json!(["ada", "hal"]);
            }
            _ => {}
        }
    }
}

/// The rich flows with three beads more on footplate's `new` stage, two of
/// them worked, so that two work there and two wait for a slot, as yardr.dev's
/// line stood at 16:44 on 2 Nov with its waiting beads listed first: the
/// station draws one chip, a worked one, with "+3" after it, under a
/// track head that reads "2 working". Added to the literal, not written
/// in it: it is long enough as it stands for json! to reach its recursion
/// limit.
fn with_two_at_work(mut flows: serde_json::Value) -> serde_json::Value {
    let bead = |bead: &str, working: bool| {
        json!({"bead": bead, "title": "A bead on the stage", "expected": "1h–2h",
               "remark": "", "tone": "none", "working": working})
    };
    flows["result"]["travelling"] = json!(18);
    flows["result"]["depots"][1]["travelling"] = json!(5);
    flows["result"]["depots"][1]["flows"][0]["stages"][0]["beads"]
        .as_array_mut()
        .unwrap()
        .extend([
            bead("footplate-f2", false),
            bead("footplate-f3", true),
            bead("footplate-f4", true),
        ]);
    flows
}

/// The rich flows with this yard's longest names added: footplate's flow
/// of pull requests, whose stages of people have the longest heads, and
/// signalbox, whose flow has the longest line. They are added to the
/// literal, not written in it: it is long enough as it stands for json!
/// to reach its recursion limit.
fn with_the_longest_names(mut flows: serde_json::Value) -> serde_json::Value {
    let depots = flows["result"]["depots"].as_array_mut().unwrap();
    depots[1]["flows"].as_array_mut().unwrap().push(json!(
        {"name": "contributors.pr", "type": "pr", "source": "store", "stages": [
            {"stage": "triage", "group": "mckean", "human": true,
             "lamp": "none", "terminal": false, "limit": 1, "taken": 0, "beads": []},
            {"stage": "review", "group": "muse-reviewers", "human": false,
             "lamp": "none", "terminal": false, "limit": 2, "taken": 2, "beads": []},
            {"stage": "contributor", "group": "mckean", "human": true,
             "lamp": "turn", "terminal": false, "limit": 1, "taken": 0,
             "beads": [
                {"bead": "footplate-c1", "title": "A contributor's pull request",
                 "expected": "1h–2h", "remark": "waits for jo",
                 "tone": "amber", "working": false}]},
            {"stage": "approved", "group": "mckean", "human": true,
             "lamp": "none", "terminal": false, "limit": 1, "taken": 0, "beads": []},
            {"stage": "decide", "group": "decisions", "human": true,
             "lamp": "none", "terminal": false, "limit": 1, "taken": 0, "beads": []},
            {"stage": "merged", "group": "", "human": false,
             "lamp": "none", "terminal": true, "beads": []},
            {"stage": "closed", "group": "", "human": false,
             "lamp": "none", "terminal": true, "beads": []},
        ]}
    ));
    depots.push(json!(
        {"name": "signalbox", "kind": "git", "travelling": 1, "flows": [
            {"name": "contributors.issue", "type": "issue", "source": "store", "stages": [
                {"stage": "triage", "group": "mckean", "human": true,
                 "lamp": "turn", "terminal": false, "limit": 1, "taken": 0,
                 "beads": [
                    {"bead": "signalbox-i1", "title": "An issue to triage",
                     "expected": "—", "remark": "waits for yardmaster",
                     "tone": "amber", "working": false}]},
                {"stage": "backlog", "group": "mckean", "human": true,
                 "lamp": "none", "terminal": false, "limit": 1, "taken": 0, "beads": []},
                {"stage": "new", "group": "muse-builders", "human": false,
                 "lamp": "none", "terminal": false, "limit": 2, "taken": 1, "beads": []},
                {"stage": "review", "group": "muse-reviewers", "human": false,
                 "lamp": "none", "terminal": false, "limit": 2, "taken": 2, "beads": []},
                {"stage": "approved", "group": "shippers", "human": false,
                 "lamp": "none", "terminal": false, "limit": 2, "taken": 0, "beads": []},
                {"stage": "decide", "group": "decisions", "human": true,
                 "lamp": "none", "terminal": false, "limit": 1, "taken": 0, "beads": []},
                {"stage": "merged", "group": "", "human": false,
                 "lamp": "none", "terminal": true, "beads": []},
                {"stage": "closed", "group": "", "human": false,
                 "lamp": "none", "terminal": true, "beads": []},
            ]},
        ], "elsewhere": []}
    ));
    flows
}

/// The rich flows with a quiet flow on yardr: the release flow with
/// three beads waiting in its backlog and none past it, so the lines
/// shots draw its one line of path with its backlog. Added to the
/// literal, not written in it: it is long enough as it stands for
/// json! to reach its recursion limit.
fn with_quiet_flows(mut flows: serde_json::Value) -> serde_json::Value {
    let waiting = |bead: &str, title: &str| {
        json!({"bead": bead, "title": title, "expected": "—",
               "remark": "", "tone": "none", "working": false})
    };
    let stage = |stage: &str, human: bool, terminal: bool| {
        json!({"stage": stage, "group": "shippers", "human": human,
               "lamp": "none", "terminal": terminal, "beads": []})
    };
    flows["result"]["depots"][0]["flows"]
        .as_array_mut()
        .unwrap()
        .push(json!(
            {"name": "type/release", "type": "release", "source": "store", "stages": [
                {"stage": "backlog", "group": "mckean", "human": true,
                 "lamp": "none", "terminal": false, "beads": [
                    waiting("yd-cut1", "First to cut"),
                    waiting("yd-cut2", "Second to cut"),
                    waiting("yd-cut3", "Third to cut")]},
                stage("build", false, false),
                stage("sign", false, false),
                stage("decide", true, false),
                stage("verify", false, false),
                stage("publish", false, false),
                stage("published", false, true),
            ]}
        ));
    flows
}

/// The flows of the `lines-tree` shot, as mckean's yard stood on 20 Dec
/// 2026 (footplate-8khq): yardr with work moving on its default flow, two
/// pull requests waiting at the outside contributor's stage of
/// contributors.pr, issues in triage, 17 designs in design.design's backlog
/// and three flows with nothing in them; then yardr.dev, with one bead on
/// jo, and footplate; two beads with no flow; and two quiet depots. Nothing
/// on yardr is jo's and none of its stages is at fault, so by
/// footplate-3dx6's order its dot is green.
fn tree_flows() -> serde_json::Value {
    let bead = |bead: String, remark: &str, working: bool| {
        json!({"bead": bead, "title": "A bead on the stage", "expected": "1h–2h",
               "remark": remark, "tone": "none", "working": working})
    };
    let beads = |prefix: &str, n: usize, remark: &str, working: usize| -> Vec<serde_json::Value> {
        (1..=n)
            .map(|i| bead(format!("{prefix}{i}"), remark, i <= working))
            .collect()
    };
    let stage =
        |stage: &str, group: &str, human: bool, lamp: &str, beads: Vec<serde_json::Value>| {
            json!({"stage": stage, "group": group, "human": human, "lamp": lamp,
               "terminal": false, "limit": 2, "taken": 0, "beads": beads})
        };
    let end = |stage: &str| {
        json!({"stage": stage, "group": "", "human": false, "lamp": "none",
               "terminal": true, "beads": []})
    };
    let empty = |name: &str, flow_type: &str| {
        json!({"name": name, "type": flow_type, "source": "store", "stages": [
            stage("backlog", "mckean", true, "none", vec![]),
            stage("work", "opus-builders", false, "none", vec![]),
            end("done"),
        ]})
    };
    json!({"result": {
        "travelling": 15,
        "depots": [
            {"name": "yardr", "kind": "git", "travelling": 10, "flows": [
                {"name": "default", "type": "", "source": "store", "stages": [
                    stage("backlog", "mckean", true, "none", beads("yd-b", 4, "", 0)),
                    stage("new", "opus-builders", false, "none", beads("yd-n", 2, "", 2)),
                    stage("review", "reviewers", false, "none", beads("yd-r", 1, "", 0)),
                    end("merged"),
                ]},
                {"name": "contributors.issue", "type": "issue", "source": "store", "stages": [
                    stage("triage", "yardmaster", true, "turn",
                          beads("yd-i", 5, "waits for yardmaster", 0)),
                    end("closed"),
                ]},
                {"name": "contributors.pr", "type": "pr", "source": "store", "stages": [
                    stage("triage", "yardmaster", true, "none", vec![]),
                    stage("contributor", "outside", true, "turn",
                          beads("yd-pr", 2, "waits for the contributor", 0)),
                    end("merged"),
                    end("closed"),
                ]},
                {"name": "design.design", "type": "design", "source": "store", "stages": [
                    stage("backlog", "mckean", true, "none", beads("yd-dz", 17, "", 0)),
                    stage("draft", "opus-builders", false, "none", vec![]),
                    stage("decide", "decisions", true, "none", vec![]),
                    end("merged"),
                ]},
                empty("by-hand", ""),
                empty("type/hand", "hand"),
                empty("type/release", "release"),
            ], "elsewhere": []},
            {"name": "yardr.dev", "kind": "git", "travelling": 3, "flows": [
                {"name": "default", "type": "", "source": "store", "stages": [
                    stage("new", "opus-builders", false, "none", beads("yardr.dev-n", 2, "", 1)),
                    stage("decide", "decisions", true, "none", beads("yardr.dev-d", 1, "", 0)),
                    end("merged"),
                ]},
            ], "elsewhere": []},
            {"name": "footplate", "kind": "git", "travelling": 2, "flows": [
                {"name": "default", "type": "task", "source": "store", "stages": [
                    stage("new", "opus-builders", false, "none", beads("footplate-n", 2, "", 1)),
                    end("merged"),
                ]},
            ], "elsewhere": []},
            {"name": "signalbox", "kind": "git", "travelling": 0, "flows": [
                {"name": "default", "type": "", "source": "store", "stages": [
                    stage("backlog", "mckean", true, "none", beads("signalbox-b", 4, "", 0)),
                    end("merged"),
                ]},
            ], "elsewhere": []},
            {"name": "drafts", "kind": "dir", "travelling": 0,
             "flows": [], "elsewhere": []},
        ],
        "unassigned": [
            {"bead": "yd-s1", "title": "Travels light", "expected": "2h–3h",
             "remark": "", "tone": "none", "working": false},
            {"bead": "yd-s2", "title": "Waits with no flow", "expected": "—",
             "remark": "", "tone": "none", "working": false},
        ],
    }})
}

/// The command of the run ask: longer than the window is wide.
fn long_command() -> String {
    let crew: Vec<String> = (1..=40).map(|n| format!("--crew builder-{n}")).collect();
    format!("yardr source grant crm read {}", crew.join(" "))
}

const RUN_DOES: &str = "the link with airy (it calls itself yardr, key 6lHks9_z…) takes 300 mails and asks an hour from it. It takes 30 now.";
const RUN_BACK: &str = "yardr peer allow airy --mail-limit 30";
/// The pairing card's trust line, as the yard weighs it.
const PAIR_WEIGHT: &str = "a new device watch of jo speaks as them: whoever holds its token calls as jo until the device is removed";
/// What a pairing approval ran, as the yard keeps it: the safe sentence,
/// with no code in it.
const PAIR_RESULT: &str = "a pairing was opened for the device watch of jo, good until 09:30:00: the code was shown to the approver alone and is kept nowhere";

fn run_of() -> serde_json::Value {
    let command = long_command();
    let argv: Vec<&str> = command.split(' ').skip(1).collect();
    json!({"argv": argv, "command": command, "does": [RUN_DOES], "back": RUN_BACK})
}

/// The frame shot's run: the pick's landing, short enough that its
/// command, its moves row and the thread stand in one 960x640 frame.
fn frame_run() -> serde_json::Value {
    json!({"command": "yardr land footplate-q2rd --onto main",
           "argv": ["land", "footplate-q2rd", "--onto", "main"],
           "does": ["Rebases onto main, runs .yardr/test, then fast-forwards main"],
           "back": ""})
}

/// The days a Decide card had waited on 3 Dec 2026, as a time that many
/// days ago, so that the bands read the same whenever the shot runs.
fn days_ago(days: i64) -> String {
    (Local::now() - Duration::days(days)).to_rfc3339()
}

/// The yard's 36 issues in triage on 3 Dec 2026, in the yard's oldest-first
/// order, or the 33 of them with three open asks: 19 signalbox, 12 yardr,
/// and 5 footplate.
fn decide_triage_shot(asks: bool) -> String {
    let mut cards: Vec<(&str, &str, i64)> = vec![
        (
            "footplate-s5b9",
            "Add a voice provider choice with isolated keys",
            27,
        ),
        (
            "footplate-w6yv",
            "Run an ElevenAgents session from desktop through ordinary yard mail",
            27,
        ),
        (
            "footplate-sskg",
            "Handle Agent refusal/quota and explain billing and privacy",
            27,
        ),
        (
            "yardr-1a5x",
            "Bug: mail attachments show \"file <sha256>: not found\" on the user's client",
            14,
        ),
        (
            "yardr-kmvb",
            "Wish: file paths and file:// links in mail clickable on the user's client",
            14,
        ),
        (
            "yardr-van0",
            "Wish: the operator can answer a blocked crew member's question from footplate or yardr chat",
            14,
        ),
        ("yardr-8gv4", "Bug: ctrl+r in yardr chat does nothing", 14),
        (
            "yardr-4zyg",
            "Wish: a reviewer sandbox that can check what the brief asks it to check",
            14,
        ),
        (
            "yardr-cgyy",
            "Bug: Claude Desktop's answer tool cannot find an ask by its title",
            14,
        ),
        ("footplate-krwr", "Wish: show the yard's timers", 14),
        (
            "signalbox-cw5t",
            "Wish: quota level as coloured rings on the silo",
            14,
        ),
        (
            "signalbox-ek8e",
            "Wish: softer sounds, a volume control, and a quiet working sound per AI",
            14,
        ),
        (
            "signalbox-krtb",
            "Wish: a sound when a question or mail for the operator arrives",
            14,
        ),
        (
            "signalbox-3za1",
            "Wish: tint a depot's pad while something is open in it",
            14,
        ),
        ("signalbox-t6aa", "Wish: a pad colour per state", 14),
        (
            "signalbox-rjw4",
            "Wish: a mast per hook source, with birds that fly off on a message",
            14,
        ),
        (
            "signalbox-teww",
            "Wish: the yardmaster figure shows its state",
            14,
        ),
        (
            "signalbox-sz43",
            "Wish: a \"public\" view with no note texts for access from outside",
            14,
        ),
        (
            "signalbox-55kq",
            "Wish: a supported way to reach the page from outside through a fixed link",
            14,
        ),
        (
            "signalbox-4gxr",
            "Wish: each AI its own figure, hat colour by provider",
            14,
        ),
        (
            "signalbox-rehv",
            "Bug: the access link opened from Mail or Telegram on iPhone shows \"not found\"",
            14,
        ),
        (
            "signalbox-29yz",
            "Bug: /api/snapshot hangs 30 s and fails when the yard's newest event is a mail",
            14,
        ),
        ("signalbox-t996", "Wish: show the yard's timers", 14),
        (
            "signalbox-rhmm",
            "Bug: release v0.1.0 cannot follow a yard on yardr 0.18: its snapshot reads /peers",
            13,
        ),
        (
            "footplate-2b09",
            "Wish: footplate updates itself to the latest signed release",
            12,
        ),
        (
            "yardr-tgwy",
            "Server CPU: caller process-tree walk inside the read tx and repeated daemon-lock reads on every RPC",
            11,
        ),
        (
            "signalbox-ts3x",
            "Bug: held beads stand on the \"decide\" siding, so it looks as if the operator must decide",
            10,
        ),
        (
            "signalbox-h474",
            "Wish: show background processes that run outside an agent session",
            10,
        ),
        (
            "yardr-nn0p",
            "Bug: an idle builder session never gets session_idle_nudge or session_idle",
            10,
        ),
        (
            "yardr-vhkv",
            "Wish: wake a session when a background program it waits on ends",
            10,
        ),
        (
            "yardr-h7jj",
            "Wish: show dependency-blocked beads as waiting (and on what) in bead list and footplate",
            10,
        ),
        (
            "yardr-ct8d",
            "Bug: an expired Claude login in a running crew session goes unnoticed; nudges keep failing silently",
            8,
        ),
        (
            "yardr-26fw",
            "Wish: keep what was asked, in the person's words, beside the shaped bead",
            2,
        ),
    ];
    if !asks {
        cards.insert(23, ("signalbox-3j6v", "Contribution: A mast at the hooks wire for every hook, with birds that fly off at its hooks", 14));
        cards.insert(24, ("signalbox-kczw", "Contribution: A crew member at its signal box shows its status: a lap round the box when idle", 14));
        cards.insert(25, ("signalbox-fr8x", "Two drawings of the yard beside its picture, in yardr's own look: ?view=plan and ?view=graph", 14));
    }
    let rows: Vec<serde_json::Value> = cards
        .into_iter()
        .map(|(bead, title, days)| {
            let depot = bead.rsplit_once('-').map_or(bead, |(depot, _)| depot);
            json!({"bead": bead, "title": title, "depot": depot, "stage": "triage",
                   "group": "decisions", "since": days_ago(days), "revision": format!("rev-{bead}"),
                   "actions": [
                       {"kind": "done", "label": "Accept", "outcome": "accepted", "to": "backlog"},
                       {"kind": "done", "label": "Drop", "outcome": "dropped", "to": "closed", "terminal": true}]})
        })
        .collect();
    json!({"result": rows}).to_string()
}

/// The three asks b95y's frames drew waiting, as the queue lists them,
/// oldest first: Decide stands the newest, the core question, first.
fn decide_asks_shot() -> Vec<serde_json::Value> {
    vec![
        json!({"bead": "yardr-55a8", "bead_title": "Use a provider", "topic": "", "ask": 31600,
               "question": "When you press \"Use\" on a provider's row, should the yard also send work to its new group?",
               "asker": "yardmaster", "since": days_ago(14)}),
        json!({"bead": "yardr-qbhp", "bead_title": "Security review for outside issues", "topic": "",
               "ask": 31081, "question": "The security review for outside issues has landed. Switch it on in this yard?",
               "asker": "yardmaster", "since": days_ago(8), "run": decide_run()}),
        json!({"bead": "yd-p1js", "bead_title": "The core's share", "topic": "", "ask": 31590,
               "question": "The core is counted at 37% of yardr. Do we cut it out in place, or build a new core beside the old one?",
               "asker": "yardmaster", "since": days_ago(2)}),
    ]
}

/// yardr-qbhp's run: its real one-line command.
fn decide_run() -> serde_json::Value {
    json!({"command": "yardr pack apply contributors --depot signalbox --group security-reviewers=yardr-security",
           "argv": ["pack", "apply", "contributors", "--depot", "signalbox", "--group", "security-reviewers=yardr-security"],
           "does": ["Import a pack into depot signalbox: set the yard to what the pack says"],
           "back": "no one command takes it back: read the standing state with yardr pack check contributors --depot signalbox in a terminal"})
}

/// footplate-s5b9, the oldest issue in triage, with its body's first words.
fn decide_issue_bead() -> String {
    json!({"result": {"id": "footplate-s5b9", "title": "Add a voice provider choice with isolated keys",
        "body": "Add OpenAI GPT-Live and ElevenLabs Agent to Settings → Voice. Preserve OpenAI for existing settings and keep voice off by default.\n\nReuse the existing voice request/answer/stop seam.",
        "stage": "triage", "labels": [], "notes": [], "asks": []}})
    .to_string()
}

/// The newest parked issue, selected by the empty triage shot.
fn decide_first_parked_bead() -> String {
    json!({"result": {"id": "yardr-26fw", "title": "Keep what was asked, in the person's words, beside the shaped bead",
        "body": "Keep what was asked in the person's words beside the shaped bead.",
        "stage": "triage", "labels": [], "notes": [], "asks": []}})
    .to_string()
}

/// yd-p1js with its ask whole, its context told four times over where
/// `long`.
fn decide_core_bead(long: bool) -> String {
    let told = [
        "By the design's rule, 98,000 of 264,000 lines of Go are core. It falls between 33% and 41% depending on how the 32 mixed files are read, so it sits on the \"under a third\" guess and the share alone does not decide.",
        "What does decide, in my reading: the packages that hold the core are already about three quarters core. About 35,000 lines must leave them (store 27,700, of which 18,900 are run-card rows in files of their own; dispatch 4,000; server 3,600). A new core would write 98,000 lines again, 11,000 of peering among them, to be rid of those 35,000.",
        "The cost of cutting in place: the core gets no smaller than about 98,000 lines. It stops growing (a line ceiling per package) and loses its knowledge of harnesses, herdr and Google, but it does not become slim. A new core would be a chance to write it leaner, with no measure yet of how much.",
        "The count is not hard yet. 28 files are marked unsure, and 8,200 lines of record kinds the rule does not name (timers, subscriptions, previews, delegations, devices) were counted as core on my reading, not yours. The brakeman read the count and agrees with cutting in place, on the condition that a second reader checks those rows before the first ceilings are fixed.",
    ];
    let context: Vec<&str> = told
        .iter()
        .cycle()
        .take(if long { 16 } else { 4 })
        .copied()
        .collect();
    json!({"result": {"id": "yd-p1js", "title": "The core's share", "body": decide_core_body(), "stage": "decide",
        "labels": [], "notes": decide_core_notes(),
        "asks": [{"ask": 31590, "to": "jo", "asker": "yardmaster", "since": days_ago(14),
            "question": "The core is counted at 37% of yardr. Do we cut it out in place, or build a new core beside the old one?",
            "context": context,
            "options": [
                {"label": "Cut in place", "consequence": "I file the norm pages first, then a second reading of the unsure rows, then the ceilings and the may-not-name check, then one bead per contract that moves its part out. The run-card rows move last."},
                {"label": "New core beside the old", "consequence": "I shape a design bead for the new core first (what it holds, how the old yard's data moves into it, when the old one stops). No code moves until you have read that design."},
                {"label": "Second reading first", "consequence": "one bead reads the 28 unsure files and the unnamed record kinds again, about an hour, and this question comes back with a harder number. Nothing else starts meanwhile."},
                {"label": "You decide", "consequence": "leave it to yardmaster"}],
            "recommend": 1,
            "why": "The foreign code is a small and separate part of the core's packages, so moving it out is cheaper and safer than writing the core again; the second reading can run beside the norm pages and need not hold them up.",
            "state": "open"}]}})
    .to_string()
}

/// yd-p1js's body as the yardmaster filed it: what is asked and how it is
/// counted, in the Markdown a bead's body is written in.
fn decide_core_body() -> &'static str {
    "## Goal\n\nKnow how much of yardr is core by the design's rule, and decide from that whether the core is cut out in place or written again beside the old one.\n\n## How it is counted\n\n- Each package is read file by file against the rule in the design bead.\n- A mixed file is read twice, once each way, so the share is a range.\n- Record kinds the rule does not name are counted as core and listed apart.\n\n## Done when\n\nThe count is on this bead with the files marked unsure, and jo has picked a way."
}

/// yd-p1js's activity over the two weeks it was counted, as the yard serves
/// notes, newest first: enough of it that Decide's card holds it short and
/// fades it out under the card.
fn decide_core_notes() -> Vec<serde_json::Value> {
    let hours_ago = |hours: i64| (Local::now() - Duration::hours(hours)).to_rfc3339();
    let told: [(&str, i64, &str); 9] = [
        (
            "yardmaster",
            47,
            "Asked jo: cut the core out in place, or build a new core beside the old one. Recommended cutting in place, with the second reading beside the norm pages.",
        ),
        (
            "brakeman",
            49,
            "Read the count. Agree with cutting in place, on the condition that a second reader checks the 28 unsure rows before the first ceilings are fixed.",
        ),
        (
            "counter",
            52,
            "Count done: 98,000 of 264,000 lines of Go are core by the rule, 37%. 28 files marked unsure; 8,200 lines of record kinds the rule does not name counted as core.",
        ),
        (
            "counter",
            70,
            "store: 27,700 lines must leave the core's packages, 18,900 of them run-card rows in files of their own.",
        ),
        (
            "counter",
            94,
            "dispatch and server read: 4,000 and 3,600 lines to move. Peering stays core: 11,000 lines.",
        ),
        (
            "yardmaster",
            120,
            "The rule from the design bead is in the counter's prompt. It reads package by package and notes each as it goes.",
        ),
        (
            "counter",
            150,
            "Started the count from the design's rule. Mixed files are read twice, once each way, so the share is a range and not one number.",
        ),
        (
            "yardmaster",
            300,
            "Filed the count for the counter group: how much of yardr is core by the design's rule, and where the rest would have to go.",
        ),
        (
            "jo",
            330,
            "How much of yardr is core today? Before we decide anything about a new core I want the number.",
        ),
    ];
    told.iter()
        .enumerate()
        .map(|(n, (author, hours, text))| {
            json!({"seq": 20 - n as u64, "kind": "note", "author": author,
                   "text": text, "at": hours_ago(*hours)})
        })
        .collect()
}

/// yardr-qbhp with its run ask, the yardmaster's context and a line the
/// clerk signed onto it, which reads under the clerk's own name.
fn decide_run_bead() -> String {
    json!({"result": {"id": "yardr-qbhp", "title": "Security review for outside issues", "body": "",
        "stage": "decide", "labels": [], "notes": [],
        "asks": [{"ask": 31081, "to": "jo", "asker": "yardmaster", "since": days_ago(8),
            "question": "The security review for outside issues has landed. Switch it on in this yard?",
            "context": [
                "It is in the installed yardr but not live: issue beads here still go from one review straight to landing until the pack is applied again.",
                "This applies the contributors pack to signalbox as before. The issue flow is shared, so yardr and footplate issues get the second review too.",
                "The security review goes to the Claude security group (Sonnet), as your other security reviews do. Without that mapping the pack would make a new group on Codex, which is used up until Wed 08:47.",
                "No issue bead is being built or reviewed right now. Pull requests are untouched: their flow still has no second review."],
            "says": ["clerk says: the Claude security group has room this week: 2 of its 6 sessions in use."],
            "options": [], "recommend": 0, "why": "", "state": "open", "run": decide_run()}]}})
    .to_string()
}

/// yardr-55a8, the newest ask.
fn decide_use_bead() -> String {
    json!({"result": {"id": "yardr-55a8", "title": "Use a provider", "body": "", "stage": "decide",
        "labels": [], "notes": [],
        "asks": [{"ask": 31600, "to": "jo", "asker": "yardmaster", "since": days_ago(2),
            "question": "When you press \"Use\" on a provider's row, should the yard also send work to its new group?",
            "context": ["Use makes the group; it sends no work to it until a route names it."],
            "options": [
                {"label": "Yes, add a route", "consequence": "the group takes plain tasks after the first link"},
                {"label": "No, the group only", "consequence": "you add the route yourself"}],
            "recommend": 1, "why": "Use is pressed to put the provider to work.", "state": "open"}]}})
    .to_string()
}

/// The frame shot's open asks as the queue lists them, the open card's
/// two first: ask 1, the landing, and ask 2, a pick on the same bead.
/// Two more beads wait under them, one with two asks, and one asked by
/// the assembly. None names a topic, so the list draws no topic's head. Their
/// ages are from now, so the list reads minutes and hours whenever the
/// shot runs. The yardmaster asks the open card's, and can be written to
/// from here, so no unreachable line stands under its moves.
fn queued_frame() -> Vec<serde_json::Value> {
    vec![
        json!({
            "bead": "footplate-q2rd", "bead_title": "Show the open asks on the dock badge",
            "topic": "", "ask": 1, "question": "May I land it?",
            "asker": "yardmaster", "since": landed_at(0, 12), "run": frame_run()
        }),
        json!({
            "bead": "footplate-q2rd", "bead_title": "Show the open asks on the dock badge",
            "topic": "", "ask": 2,
            "question": "Should the badge count parked beads too?",
            "asker": "yardmaster", "since": landed_at(0, 9)
        }),
        json!({
            "bead": "yardr-m4kt", "bead_title": "Quiet hours for the yard's notifications",
            "topic": "", "ask": 4,
            "question": "Hold every notification overnight, or only mail?",
            "asker": "shaper", "since": landed_at(1, 40)
        }),
        json!({
            "bead": "yardr-m4kt", "bead_title": "Quiet hours for the yard's notifications",
            "topic": "", "ask": 5,
            "question": "Which hours count as the night?",
            "asker": "shaper", "since": landed_at(1, 35)
        }),
        json!({
            "bead": "plantime-7wq3", "bead_title": "Fares page loads in under a second",
            "topic": "", "ask": 6,
            "question": "The cache doubles memory on staging. Keep it?",
            "asker": "assembly", "since": landed_at(3, 5)
        }),
    ]
}

/// The bead of the frame's open card, with its two asks and its thread:
/// the builder's note, the review's note with the shot image, and the
/// yardmaster's word on what changed since.
fn bead_frame() -> String {
    json!({"result": {"id": "footplate-q2rd", "title": "Show the open asks on the dock badge",
        "body": "The Dock icon carries the number of open asks, as the tray does.",
        "stage": "decide", "labels": ["eyes"],
        "notes": [
            {"seq": 1, "kind": "note", "author": "muse-wonder",
             "text": "Built: the badge counts open asks and clears as each is decided. Tests pass.",
             "at": landed_at(1, 50)},
            {"seq": 2, "kind": "note", "author": "ada",
             "text": "Review passed. The dock with three open asks.",
             "at": landed_at(0, 40),
             "files": [{"hash": IMAGE_HASH, "type": "image/png",
                        "bytes": IMAGE.len(), "name": "dock-badge.png"}]},
            {"seq": 3, "kind": "note", "author": "yardmaster",
             "text": "main moved two commits since the review; neither touches src/dock.rs.",
             "at": landed_at(0, 14)}],
        "asks": [
            {"ask": 1, "to": "jo", "asker": "yardmaster",
             "since": landed_at(0, 12),
             "question": "May I land it?",
             "context": ["Review passed at 3f1c2ab; main has moved two commits since"],
             "options": [], "state": "open", "run": frame_run()},
            {"ask": 2, "to": "jo", "asker": "yardmaster",
             "since": landed_at(0, 9),
             "question": "Should the badge count parked beads too?",
             "context": ["Three beads wait for your move today; the badge leaves them out."],
             "options": [
                {"label": "Asks only", "consequence": "the badge stays as built"},
                {"label": "Asks and parked beads", "consequence": "a follow-up bead counts both"},
                {"label": "You decide", "consequence": "leave it to yardmaster"}],
             "recommend": 1, "why": "parked beads already show in the list",
             "state": "open"}]}})
    .to_string()
}

/// The frame's other beads, each with its open asks, as the Bead call
/// answers them by id.
fn beads_frame() -> [(&'static str, String); 2] {
    [
        (
            "yardr-m4kt",
            json!({"result": {"id": "yardr-m4kt", "title": "Quiet hours for the yard's notifications",
                "body": "No notification wakes the operator at night.",
                "stage": "shape", "labels": [],
                "notes": [{"seq": 1, "kind": "note", "author": "shaper",
                           "text": "Two questions before I draft the design.",
                           "at": landed_at(1, 45)}],
                "asks": [
                    {"ask": 4, "to": "jo", "asker": "shaper", "since": landed_at(1, 40),
                     "question": "Hold every notification overnight, or only mail?",
                     "options": [
                        {"label": "Everything", "consequence": "asks wait for the morning too"},
                        {"label": "Only mail", "consequence": "asks still reach you at night"}],
                     "state": "open"},
                    {"ask": 5, "to": "jo", "asker": "shaper", "since": landed_at(1, 35),
                     "question": "Which hours count as the night?",
                     "options": [], "state": "open"}]}})
            .to_string(),
        ),
        (
            "plantime-7wq3",
            json!({"result": {"id": "plantime-7wq3", "title": "Fares page loads in under a second",
                "body": "The fares page takes 2.4s on staging.",
                "stage": "build", "labels": [],
                "notes": [{"seq": 1, "kind": "note", "author": "assembly",
                           "text": "With the cache the page loads in 0.6s; memory goes from 210 to 430 MB.",
                           "at": landed_at(3, 10)}],
                "asks": [
                    {"ask": 6, "to": "jo", "asker": "assembly", "since": landed_at(3, 5),
                     "question": "The cache doubles memory on staging. Keep it?",
                     "options": [
                        {"label": "Keep it", "consequence": "ship with the cache"},
                        {"label": "Cap it at 300 MB", "consequence": "slower on a cold start"},
                        {"label": "Drop it", "consequence": "find another way"}],
                     "state": "open"}]}})
            .to_string(),
        ),
    ]
}

/// The decide shot's flows: footplate's own flow with the open bead
/// standing at decide, the second of five stages, so that its head
/// draws a dot behind, its own and three ahead with the stage named.
/// The yardmaster's role as the `crew-context` shot reads it: past
/// thirty lines, so the Role tab folds it behind its count, with the
/// headings, the list and the code the window's Markdown draws.
fn crew_role_text() -> String {
    [
        "# Yardmaster",
        "",
        "You coordinate the work in this yard across its depots. You do not implement: builders do, each bead in its own worktree, and reviewers check their work.",
        "",
        "## First run",
        "",
        "Read `yardr doctor` when you start. Its \"Setup\" part lists the steps below, each `done` or `todo`, and names the next one: while a step is `todo`, your job is the setup, with mckean. Go on from the first step not done, never from the top.",
        "",
        "The onboarding ends in `yardr chat`, which shows mckean the mail between you and nothing of your pane. So when your first prompt asks you to greet them, do it by mail: `yardr mail mckean \"…\"`.",
        "",
        "## The work",
        "",
        "What you do:",
        "",
        "- **Triage.** Read your inbox when nudged. Things that went wrong (gave_up, session_blocked, session_stalled, move_refused, unrouted, stranded…) and beads agents held are yours to understand and resolve, or to bring to mckean.",
        "- **Shape work.** Beads wait in stage `backlog`, where `yardr bead create` puts them. When a bead is specified well enough for a builder to finish it without asking (a clear goal, where to look, what done means, how to test), advance it: `yardr bead advance <id> --to new`.",
        "- **Watch the line.** A bead that has stood past its expected arrival is late: find who holds it and why, and say so before mckean asks.",
        "- **Keep the crew.** The crew's sessions are yours to start and stop; a session that failed to start is yours to understand first.",
        "",
        "## Mail",
        "",
        "Write short declarative sentences that say what a thing *is* or *does*. Address mckean as \"you\" only for things they do; describe the system in the third person. No exclamation marks, no emoji, no hype.",
        "",
        "Numbers first: versions, sizes, counts. Never an adjective where a number says it.",
        "",
        "## Asks",
        "",
        "An ask you file carries its question, what you tried, and what you recommend. Weighty cards go through the operator's unlock; the window takes the ask's number typed back where no unlock is offered.",
        "",
        "Decide in the open: the bead's history shows every move, and your notes say why. A question too small for a bead goes by mail.",
        "",
        "## End of day",
        "",
        "Nothing waits on mckean overnight that can wait on you instead. What waits on them stands in Decide with its question whole, its context marked, and your recommendation.",
    ]
    .join("\n")
        + "\n"
}

/// The yardmaster's prime as the `crew-context` and `crew-prime` shots
/// read it: its role, the operator's style and note, the three newest of
/// seven memory titles, one of them retiring, and the rules files of
/// footplate's checkout, the other depot having none.
fn crew_prime() -> String {
    json!({"result": {
        "role": {"path": "/home/jo/.yardr/crew/yardmaster/roles/yardmaster.md",
                 "text": crew_role_text().trim()},
        "operator": {
            "name": "jo",
            "style": "show",
            "label": "Show me",
            "tells": "Explain briefly what you do. Show the command you run. Ask when there is a decision to make.",
            "note": "I read diffs, not prose"},
        "memories": [
            {"id": "mem-freeze", "title": "The signal box is closed for the freeze",
             "scope": "crew:yardmaster", "expires": "2026-11-27T09:30:00Z",
             "updated_at": "2026-11-23T16:10:00Z"},
            {"id": "mem-lamps", "title": "Lamps are lit at dusk", "scope": "all",
             "updated_at": "2026-11-20T09:30:00Z"},
            {"id": "mem-landing", "title": "Land one bead at a time: the base moves under a second",
             "scope": "all", "updated_at": "2026-11-18T11:45:00Z"}],
        "memories_omitted": 4,
        "depots": [
            {"name": "footplate", "rules": [
                {"path": "/home/jo/projects/footplate/AGENTS.md",
                 "text": "# footplate\n\nA native chat window onto a yardr yard.\n\n## Layout\n\nTop level: `src/` the program.\n"},
                {"path": "/home/jo/projects/footplate/CLAUDE.md", "text": "@AGENTS.md\n"}]},
            {"name": "notes", "rules": []}],
    }})
    .to_string()
}

fn flows_frame() -> String {
    json!({"result": {
        "travelling": 1,
        "depots": [
            {"name": "footplate", "kind": "git", "travelling": 1, "flows": [
                {"name": "default", "type": "task", "source": "store", "stages": [
                    {"stage": "new", "group": "muse-builders", "human": false,
                     "lamp": "none", "terminal": false, "limit": 2, "taken": 1,
                     "beads": []},
                    {"stage": "decide", "group": "decisions", "human": true,
                     "lamp": "turn", "terminal": false, "limit": 1, "taken": 0,
                     "beads": [
                        {"bead": "footplate-q2rd",
                         "title": "Show the open asks on the dock badge",
                         "expected": "—", "remark": "waits for jo",
                         "tone": "amber", "working": false}]},
                    {"stage": "review", "group": "muse-reviewers", "human": false,
                     "lamp": "none", "terminal": false, "limit": 2, "taken": 2,
                     "beads": []},
                    {"stage": "review-security", "group": "muse-security", "human": false,
                     "lamp": "none", "terminal": false, "limit": 1, "taken": 0,
                     "beads": []},
                    {"stage": "approved", "group": "shippers", "human": false,
                     "lamp": "none", "terminal": true, "limit": 2, "taken": 0,
                     "beads": []},
                ]},
            ], "elsewhere": []},
        ],
        "unassigned": [],
    }})
    .to_string()
}

/// The weighty shot's command: the mail limit the trust class is of,
/// short enough that both cards stand in one shot.
fn weighed_run_of() -> serde_json::Value {
    json!({"command": "yardr peer allow airy --mail-limit 300",
           "argv": ["peer", "allow", "airy", "--mail-limit", "300"],
           "does": [RUN_DOES], "back": RUN_BACK})
}

/// The pairing run of the pair shots: the watch of jo, reached at the
/// yard's address, in the yard's words.
fn pairing_run_of() -> serde_json::Value {
    json!({"command": "yardr user device pair jo watch",
           "argv": ["user", "device", "pair", "jo", "watch"],
           "does": ["opens a pairing for the device watch of jo, reached at https://mac.example.net.",
                    "jo has 1 device: phone (never used).",
                    "Approval opens the pairing for that device alone: its code is good for ten minutes and for one device, and whoever has the code within those minutes is answered with that device's token.",
                    "Nothing in the yard keeps the code after it is used or runs out.",
                    "The new device then calls as jo until yardr user device rm jo watch, and jo will then have 2 devices."],
           "back": "yardr user device pair --end ends it while it stands; once the code is used, yardr user device rm jo watch removes the device"})
}

/// The pairing ask 7 on bead-s as the queue lists it, open or, where
/// `decided`, answered with what the approval ran.
fn queued_pairing(decided: bool) -> serde_json::Value {
    let weight = PAIR_WEIGHT;
    let mut queued = json!({
        "bead": "bead-s", "bead_title": "A second device", "topic": "", "ask": 7,
        "question": "Pair the watch?", "asker": "yardmaster",
        "since": "2026-10-10T10:00:00Z", "run": pairing_run_of(),
        "weight": [{"class": "trust", "line": weight}]
    });
    if decided {
        queued["state"] = json!("answered");
        queued["ran"] = json!({"argv": pairing_run_of()["argv"], "result": PAIR_RESULT});
    }
    queued
}

/// The bead of that ask, decided with the queue where `decided`.
fn bead_pairing(decided: bool) -> String {
    let weight = PAIR_WEIGHT;
    let state = match decided {
        true => "answered",
        false => "open",
    };
    json!({"result": {"id": "bead-s", "title": "A second device", "body": "The body.",
        "stage": "new", "labels": [], "notes": [], "asks": [
            {"ask": 7, "to": "jo", "asker": "yardmaster",
             "since": "2026-10-10T10:00:00Z",
             "question": "Pair the watch?",
             "context": ["jo's watch arrived, and wants the yard."],
             "options": [], "state": state, "run": pairing_run_of(),
             "weight": [{"class": "trust", "line": weight}]}]}})
    .to_string()
}

/// The run ask 7 on bead-s as the queue lists it, asking `question`.
fn queued_run(question: &str) -> serde_json::Value {
    json!({
        "bead": "bead-s", "bead_title": "The link with airy", "topic": "", "ask": 7,
        "question": question, "asker": "yardmaster",
        "since": "2026-10-10T10:00:00Z", "run": run_with_files()
    })
}

/// The run shots' command with the two files its ask carries: a source's
/// declaration and a command file, which the card holds behind its tap.
fn run_with_files() -> serde_json::Value {
    let mut run = run_of();
    run["files"] = json!([
        {"name": "airy.yaml",
         "text": "name: airy\nbase: https://airy.example.net\ncredential: AIRY_TOKEN\ncalls:\n  mail:\n    kind: update\n    request: POST /mail\n"},
        {"name": "airy/relay",
         "text": "#!/bin/sh\n# hand each mail on to the yard's inbox\nexec jq -c '{from: .sender, text: .body}'\n"}
    ]);
    run
}

/// The bead of the ask "Move them now?", whole, as the Bead call answers it.
fn bead_move() -> String {
    json!({"result": {
        "id": "bead-a", "title": "Move the links",
        "body": "The body of bead-a.",
        "stage": "new", "labels": ["topic:linear-out"],
        "notes": [{"seq": 2, "kind": "note", "author": "yardmaster",
                   "text": "the test passed", "at": "2026-10-10T09:30:00Z"}],
        "asks": [{
            "ask": 3, "to": "jo", "asker": "yardmaster",
            "since": "2026-10-10T10:00:00Z",
            "question": "Move them now?",
            "context": ["The links file declares the new source.",
                        "The move was tested."],
            "options": [
                {"label": "Move them now",
                 "consequence": "all 64 links point tonight"},
                {"label": "After Friday",
                 "consequence": "keep the old source"},
                {"label": "You decide",
                 "consequence": "leave it to yardmaster"}
            ],
            "recommend": 1, "why": "the test passed",
            "state": "open"
        }]
    }})
    .to_string()
}

/// The arrival yd-zulu whole, as the Bead call answers it.
fn bead_zulu(body: &str) -> String {
    json!({"result": {
        "id": "yd-zulu", "title": "Zulu's late turn",
        "body": body,
        "stage": "draft", "labels": ["size:medium", "eyes"],
        "notes": [
            {"seq": 3, "kind": "note", "author": "assembly",
             "text": "running late: the review has two beads ahead of it",
             "at": "2026-10-10T10:30:00Z"},
            {"seq": 5, "kind": "note", "author": "yardmaster",
             "text": "still late, and still first in line",
             "at": "2026-10-10T11:30:00Z"},
        ],
        "asks": [
            {"ask": 7, "to": "jo", "asker": "yardmaster",
             "since": "2026-10-10T11:00:00Z",
             "question": "Wait for it?", "state": "open"},
            {"ask": 8, "to": "jo", "asker": "assembly",
             "since": "2026-10-10T11:30:00Z",
             "question": "Land it now?", "state": "open"},
            {"ask": 6, "to": "jo", "asker": "yardmaster",
             "since": "2026-10-10T10:00:00Z",
             "question": "Shape it?", "state": "answered"},
        ],
    }})
    .to_string()
}

/// The bead of that ask, asking `question` with `context`.
fn bead_run(question: &str, context: &[&str]) -> String {
    json!({"result": {"id": "bead-s", "title": "The link with airy", "body": "The body.",
        "stage": "new", "labels": [], "notes": [], "asks": [
            {"ask": 7, "to": "jo", "asker": "yardmaster",
             "since": "2026-10-10T10:00:00Z",
             "question": question,
             "context": context,
             "options": [], "state": "open", "run": run_with_files()}]}})
    .to_string()
}

/// The invite card's sentences the teammates-invite shot's preview
/// answers, as the yard words them for eve as a member.
const INVITE_DOES: &[&str] = &[
    "adds the user eve with the role member, and maps eve@example.net to eve in web_jwt_users: signed in at the edge as eve@example.net, they act as eve.",
    "reports the invite to the edge for the yard jo/edgeyard (member add): until the report lands the card reads as not yet at the edge, and nobody is admitted meanwhile.",
    "they set a password from the mail the edge sends to this email, then sign in; nothing the operator holds admits them.",
    "eve can write to no crew member on the operator's subscription. They are marked own-login-only; each crew member serves them only where its for= allows them and their env with it stands.",
    "eve's beads build on the operator's accounts on the routes that take them.",
    "eve gets no web view: the edge refuses a member, and they come in by a paired device.",
];

/// The teammate invite the teammates shot's ask proposes, with the
/// yard's sentences for it.
fn invite_run_of() -> serde_json::Value {
    json!({"command": "yardr user invite eve --email eve@example.net",
           "argv": ["user", "invite", "eve", "--email", "eve@example.net"],
           "does": ["adds the user eve with the role member, and maps eve@example.net to eve in web_jwt_users: signed in at the edge as eve@example.net, they act as eve.",
                   "reports the invite to the edge for the yard mckean/edgeyard (member add): until the report lands the card reads as not yet at the edge, and nobody is admitted meanwhile.",
                   "they set a password from the mail the edge sends to this email, then sign in; nothing the operator holds admits them."],
           "back": "yardr user uninvite eve", "back_by": "only the operator"})
}

/// The teammate invite ask 7 on bead-s as the queue lists it.
fn queued_teammate() -> serde_json::Value {
    json!({
        "bead": "bead-s", "bead_title": "Teammates", "topic": "", "ask": 7,
        "question": "Invite Eve?", "asker": "yardmaster",
        "since": "2026-10-10T10:00:00Z", "run": invite_run_of()
    })
}

/// The bead of that ask.
fn bead_teammate() -> String {
    json!({"result": {"id": "bead-s", "title": "Teammates", "body": "The body.",
        "stage": "new", "labels": [], "notes": [], "asks": [
            {"ask": 7, "to": "jo", "asker": "yardmaster",
             "since": "2026-10-10T10:00:00Z",
             "question": "Invite Eve?",
             "context": ["she works with us daily."],
             "options": [], "state": "open", "run": invite_run_of()}]}})
    .to_string()
}

/// What the secret ask asks for, and what its value reaches, in the yard's
/// words: the lines it gives a source's credential.
fn secret_of() -> serde_json::Value {
    json!({
        "source": "books", "env": ["BOOKS_TOKEN"],
        "line": "a secret: BOOKS_TOKEN, for the source books (https://books.example.com)",
        "reach": [
            "lands in: the source's env_file, or sources/books.env in the yard's home when it has none",
            "read by: declared calls (yardr call books ...) and the source's check, from the file at each call",
            "not reached: thread commands (yardr reply, thread open, thread state), which read the speaker's own file; a crew member's is given with --for-crew",
            "mint: where the source mints, these names are its inputs; a static token beside them is left as it is, and not used while they are set"
        ]
    })
}

/// What the ask for a harness's API key asks for, in the yard's words and
/// as its docs show it (api.md, `UserAsks`): no source and no reach, since
/// its card says where the value goes in the words of its kind.
fn harness_secret_of() -> serde_json::Value {
    json!({
        "source": "", "env": ["ANTHROPIC_API_KEY"], "crew": "yardmaster", "harness": "claude",
        "line": "a secret: ANTHROPIC_API_KEY, the API key Claude Code runs with, asked for crew member yardmaster; it is read by every Claude Code session that burns the operator's login (the crew, groups without login_for, the operator's conversations), from its next start"
    })
}

/// What a secret shot's ask says: its bead's title, its question, the
/// context under it and the yard's secret. The credential of a source, or
/// the API key a harness runs with.
struct SecretAsked {
    title: &'static str,
    question: &'static str,
    context: &'static [&'static str],
    secret: serde_json::Value,
}

fn secret_asked(harness: bool) -> SecretAsked {
    match harness {
        true => SecretAsked {
            title: "Read the CRM",
            question: "The API key Claude Code will use",
            context: &[],
            secret: harness_secret_of(),
        },
        false => SecretAsked {
            title: "The books",
            question: "The token for the books",
            context: &["The books were moved to the declared source."],
            secret: secret_of(),
        },
    }
}

/// The secret ask 7 on bead-s as the queue lists it, marked no secret
/// where the state shows it, and for a harness's key where it is.
/// The sign-in code the yard of the `code-card` shot serves: made up for the
/// picture, and no login's.
const SHOT_CODE: &str = "ABCD-1234";

/// The link's address the yard of the `code-card-address` shot serves in the
/// code's place: 85 characters with no space, made up for the picture.
const SHOT_ADDRESS: &str =
    "https://yard.example.net/shared/page/4f2a9c81d7e65b30a1c8f94e2d7b6053c9e8a1f47b2d6e0c";

/// What the code card asks: its bead's title, its question, its context line
/// and what its one option does. They never name the code or the address.
fn code_asked(address: bool) -> [&'static str; 4] {
    match address {
        true => [
            "Share the release notes",
            "Copy the link to the page this card shows",
            "Whoever has the link can read the page.",
            "the card is done with",
        ],
        false => [
            "Sign in to Codex",
            "Sign in to Codex and type the code this card shows",
            "Sign in on this page: https://auth.openai.com/codex/device",
            "the yard goes on with the sign-in",
        ],
    }
}

/// The code card as the queue lists it: the yard asks jo to sign in to
/// Codex, or to copy a link's address.
fn queued_code(address: bool) -> serde_json::Value {
    let [title, question, ..] = code_asked(address);
    json!({
        "bead": "bead-s", "bead_title": title, "topic": "", "ask": 7,
        "question": question,
        "asker": "yard", "since": "2026-10-10T10:00:00Z", "shows_code": true
    })
}

/// The bead of the code card: its line of context, and Done its one option.
fn bead_code(address: bool) -> String {
    let [title, question, context, done] = code_asked(address);
    json!({"result": {"id": "bead-s", "title": title, "body": "The body.",
        "stage": "new", "labels": [], "notes": [], "asks": [
        {"ask": 7, "to": "jo", "asker": "yard", "since": "2026-10-10T10:00:00Z",
         "question": question,
         "context": [context],
         "options": [{"label": "Done", "consequence": done}],
         "state": "open"}]}})
    .to_string()
}

fn queued_secret(unconcealed: bool, harness: bool) -> serde_json::Value {
    let asked = secret_asked(harness);
    let mut ask = json!({
        "bead": "bead-s", "bead_title": asked.title, "topic": "", "ask": 7,
        "question": asked.question, "asker": "yardmaster",
        "since": "2026-10-10T10:00:00Z", "secret": asked.secret
    });
    if unconcealed {
        ask["concealed"] = json!(false);
    }
    ask
}

/// The bead of that ask, marked as the queue marks it.
fn bead_secret(unconcealed: bool, harness: bool) -> String {
    let asked = secret_asked(harness);
    let mut ask = json!(
        {"ask": 7, "to": "jo", "asker": "yardmaster",
         "since": "2026-10-10T10:00:00Z",
         "question": asked.question,
         "context": asked.context,
         "options": [], "state": "open", "secret": asked.secret});
    if unconcealed {
        ask["concealed"] = json!(false);
    }
    json!({"result": {"id": "bead-s", "title": asked.title, "body": "The body.",
        "stage": "new", "labels": [], "notes": [], "asks": [ask]}})
    .to_string()
}

/// The open ask of the decisions states: a question that wraps to two
/// lines in the list, with four options on its card.
fn queued_links() -> serde_json::Value {
    json!({
        "bead": "bead-a", "bead_title": "Move the links", "topic": "topic:linear-out",
        "ask": 3,
        "question": "Point this yard's 64 links at the declared source now, before Friday's release?",
        "asker": "yardmaster", "since": "2026-10-10T10:00:00Z"
    })
}

/// The bead of that ask, with its four options.
fn bead_links() -> String {
    json!({"result": {
        "id": "bead-a", "title": "Move the links",
        "body": "The body of bead-a.",
        "stage": "new", "labels": ["topic:linear-out"],
        "notes": [{"seq": 2, "kind": "note", "author": "yardmaster",
                   "text": "the test passed", "at": "2026-10-10T09:30:00Z"}],
        "asks": [{
            "ask": 3, "to": "jo", "asker": "yardmaster",
            "since": "2026-10-10T10:00:00Z",
            "question": "Point this yard's 64 links at the declared source now, before Friday's release?",
            "context": ["The links file declares the new source.",
                        "The move was tested."],
            "options": [
                {"label": "Move them now",
                 "consequence": "all 64 links point tonight"},
                {"label": "After Friday",
                 "consequence": "keep the old source"},
                {"label": "One lane first",
                 "consequence": "move the drafts lane tonight"},
                {"label": "You decide",
                 "consequence": "leave it to yardmaster"}
            ],
            "recommend": 1, "why": "the test passed",
            "state": "open"
        }]
    }})
    .to_string()
}

/// Midnight this morning, in the person shooting's zone: the history's
/// days stand against it, so the shot always shows a Today and a
/// Yesterday whatever day it is taken.
fn shot_midnight() -> DateTime<Local> {
    Local::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .single()
        .unwrap()
}

/// An asked time `days` days ago at `hour`:`min`, as the yard serves it.
fn shot_since(midnight: &DateTime<Local>, days: i64, hour: u32, min: u32) -> String {
    (*midnight - Duration::days(days)
        + Duration::hours(hour as i64)
        + Duration::minutes(min as i64))
    .to_rfc3339()
}

/// When a landing of the shot's flows landed, `hours` and `minutes`
/// ago, as the yard serves it: from now, not from midnight, so the
/// shot's ages read right whatever hour it runs.
fn landed_at(hours: i64, minutes: i64) -> String {
    (Local::now() - Duration::hours(hours) - Duration::minutes(minutes)).to_rfc3339()
}

/// The decisions states' history, newest first: 156 dealt with asks.
fn decided_history() -> serde_json::Value {
    let midnight = shot_midnight();
    let at = |days: i64, hour: u32, min: u32| shot_since(&midnight, days, hour, min);
    let mut decided = vec![
        json!({"bead": "yd-cal", "bead_title": "The calendar", "topic": "topic:linear-out",
               "ask": 101, "question": "Let me edit Google Docs in place", "asker": "yardmaster",
               "since": at(0, 11, 53), "state": "answered",
               "option": 1, "option_label": "Let them"}),
        json!({"bead": "yd-cal", "bead_title": "The calendar", "topic": "topic:linear-out",
               "ask": 102, "question": "Which inbox set should count as attention?", "asker": "mayor",
               "since": at(0, 10, 5), "state": "answered", "words": "just the direct ones"}),
        json!({"bead": "yd-train", "bead_title": "The release train", "topic": "",
               "ask": 103, "question": "Take the release train tonight?", "asker": "yardmaster",
               "since": at(0, 9, 12), "state": "taken back",
               "by": "yardmaster", "words": "the train left"}),
        json!({"bead": "yd-docs", "bead_title": "The quota", "topic": "topic:linear-out",
               "ask": 107, "question": "Raise Google Docs to 4000 calls", "asker": "mayor",
               "since": at(1, 20, 21), "state": "answered",
               "option": 1, "option_label": "Raise them"}),
        json!({"bead": "yd-docs", "bead_title": "The quota", "topic": "topic:linear-out",
               "ask": 106, "question": "Raise Google Docs to 3000 calls", "asker": "mayor",
               "since": at(1, 20, 19), "state": "answered",
               "option": 1, "option_label": "Raise them"}),
        json!({"bead": "yd-docs", "bead_title": "The quota", "topic": "topic:linear-out",
               "ask": 105, "question": "Raise Google Docs to 2000 calls", "asker": "mayor",
               "since": at(1, 20, 18), "state": "answered",
               "option": 1, "option_label": "Raise them"}),
        json!({"bead": "yd-docs", "bead_title": "The quota", "topic": "topic:linear-out",
               "ask": 104, "question": "Raise Google Docs to 1000 calls", "asker": "mayor",
               "since": at(1, 20, 17), "state": "answered",
               "option": 1, "option_label": "Raise them"}),
        json!({"bead": "yd-index", "bead_title": "The index", "topic": "",
               "ask": 108, "question": "Rebuild the search index tonight?", "asker": "yardmaster",
               "since": at(1, 18, 2), "state": "put aside",
               "return_at": at(-1, 9, 30)}),
        json!({"bead": "yd-ship", "bead_title": "The migration", "topic": "topic:linear-out",
               "ask": 109, "question": "Land the half-written migration?", "asker": "assembly",
               "since": at(1, 14, 44), "state": "declined", "words": "not yet"}),
        json!({"bead": "yd-books", "bead_title": "The books", "topic": "",
               "ask": 110, "question": "The token for the books", "asker": "yardmaster",
               "since": at(1, 9, 30), "state": "answered", "given": ["BOOKS_TOKEN"]}),
    ];
    // The older weeks: 146 asks over eleven days, newest first. The asker
    // turns every ask, so no two neighbours ever fold: the frame's rows
    // stand as written.
    let askers = ["mayor", "yardmaster", "assembly"];
    let services = ["api", "web", "worker", "store", "mail"];
    for (i, n) in (111..=256).enumerate() {
        let days = 2 + (i as i64) / 14;
        let hour = 18 - (i as u32 % 14);
        let min = (i as u32 * 7) % 60;
        let asker = askers[i % askers.len()];
        let mut ask = json!({
            "bead": format!("yd-past-{n}"), "bead_title": "The older weeks",
            "topic": "topic:linear-out", "ask": n,
            "question": format!("Approve the {} {} deploy?", services[i % services.len()], 100 + i),
            "asker": asker, "since": at(days, hour, min),
        });
        if n == 160 || n == 230 {
            ask["state"] = json!("declined");
            ask["words"] = json!("not now");
        } else if i % 13 == 7 {
            ask["state"] = json!("put aside");
        } else if i % 11 == 5 {
            ask["state"] = json!("taken back");
            ask["by"] = json!(asker);
            ask["words"] = json!("changed my mind");
        } else if i % 7 == 3 {
            ask["state"] = json!("answered");
            ask["words"] = json!("on it");
        } else {
            ask["state"] = json!("answered");
            ask["option"] = json!(1);
            ask["option_label"] = json!("Approve it");
        }
        decided.push(ask);
    }
    json!(decided)
}

/// In the pages-crew shot, click the Chat glyph once the frame with
/// the page has drawn. The pointer stays inside this gpui window.
pub(crate) fn crew_tile(tile: gpui::Div) -> gpui::Div {
    static CLICKED: AtomicBool = AtomicBool::new(false);
    if std::env::var("FOOTPLATE_SHOT").as_deref() != Ok("pages-crew") {
        return tile;
    }
    tile.on_children_prepainted(|children, window, _| {
        if CLICKED.swap(true, Ordering::Relaxed) {
            return;
        }
        let position = children[0].center();
        window.on_next_frame(move |window, cx| {
            use gpui::{InputEvent, MouseDownEvent, MouseUpEvent};

            let down = MouseDownEvent {
                position,
                click_count: 1,
                ..Default::default()
            };
            let up = MouseUpEvent {
                position,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(down.to_platform_input(), cx);
            window.dispatch_event(up.to_platform_input(), cx);
        });
    })
}

/// Whether the list just drawn is the one the `switcher-shut` state shuts:
/// true for the first call in that state, false after it and in every
/// other. The state opens as `switcher` does, and the window then calls
/// what the list's listener calls for a press outside it. The shot scripts
/// drive no pointer, so the press itself is the window test's.
pub(crate) fn shuts_once() -> bool {
    static SHUT: AtomicBool = AtomicBool::new(false);
    std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("switcher-shut")
        && !SHUT.swap(true, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model;
    use crate::session;
    use std::os::unix::fs::PermissionsExt;

    /// The history a state was loaded with. The shots' yards serve no
    /// `UserOpenAsks`, so each state is read whole, and the window starts
    /// from the history as the screen shows it; a yard that served the call
    /// would load none, and this says so.
    fn history(state: &crate::model::State) -> &[crate::api::DecidedAsk] {
        state
            .asks
            .decided
            .as_deref()
            .expect("a shot's yard serves no UserOpenAsks, so its state is read whole")
    }

    /// Every state reads as the window reads it: the login name is no user
    /// of the yard, so the window is for its operator, jo, and the state
    /// opens where the shot says. A state added to [`STATES`] lands in the
    /// unreachable arm until it is covered here. `stopped`, `refusal`,
    /// `setup-login`, `setup-other`, `setup-linux`, `setup-copy`,
    /// `setup-making`, `setup-agents`, `setup-agents-installed`,
    /// `setup-agents-gemini`, the `welcome` ones and `hosted`
    /// listen nowhere: their run's socket names a yard that is down.
    #[test]
    fn every_state_loads_as_the_window_reads_it() {
        for state in STATES {
            if matches!(
                *state,
                "stopped"
                    | "refusal"
                    | "setup-login"
                    | "setup-other"
                    | "setup-linux"
                    | "setup-copy"
                    | "setup-making"
                    | "setup-agents"
                    | "setup-agents-installed"
                    | "setup-agents-gemini"
                    | "welcome"
                    | "welcome-make"
                    | "welcome-make-taken"
                    | "welcome-mailed"
                    | "welcome-code"
                    | "welcome-code-unsure"
                    | "welcome-code-wrong"
                    | "welcome-code-password"
                    | "welcome-code-ended"
                    | "welcome-yard"
                    | "welcome-connect"
                    | "hosted"
            ) {
                let env = Env {
                    socket: PathBuf::from("/none"),
                    ..Env::default()
                };
                let (env, shot) = start_for_state(env, state);
                assert!(shot.is_none(), "{state}");
                assert!(!env.socket.exists(), "{state}");
                if *state == "setup-other" {
                    // A claude that is not Claude Code, once as itself and
                    // once among the ones that can be fetched, which is one
                    // row; the fetched claude standing behind it, so that the
                    // row offers no second fetch; and the others to fetch.
                    let doctor = other_doctor();
                    assert!(doctor.here().is_empty(), "{state}");
                    let rows = doctor.rows();
                    let programs: Vec<_> = rows.iter().map(|item| item.program.as_str()).collect();
                    assert_eq!(
                        programs,
                        ["git", "herdr", "claude", "codex", "agy", "copilot"],
                        "{state}"
                    );
                    assert!(rows[2].answers_as_another(), "{state}");
                    assert!(rows[2].another_said().is_some(), "{state}");
                    assert_eq!(doctor.shadowed(|_| true), ["claude"], "{state}");
                }
                if matches!(*state, "setup-linux" | "setup-copy") {
                    // herdr there, or by hand with the command alone to copy;
                    // no agent is there, and Copilot alone cannot be.
                    let doctor = linux_doctor(*state == "setup-copy");
                    assert!(doctor.here().is_empty(), "{state}");
                    let rows = doctor.rows();
                    let programs: Vec<_> = rows.iter().map(|item| item.program.as_str()).collect();
                    assert_eq!(
                        programs,
                        ["git", "herdr", "claude", "codex", "agy", "copilot"],
                        "{state}"
                    );
                    let held: Vec<_> = rows.iter().map(|item| item.unavailable.is_some()).collect();
                    assert_eq!(held, [false, false, false, false, false, true], "{state}");
                    assert!(rows[1].fetch.is_none(), "{state}");
                    assert_eq!(rows[1].found, *state == "setup-linux", "{state}");
                    assert_eq!(
                        rows[1].command.as_deref(),
                        Some("curl -fsSL https://herdr.dev/install.sh | sh"),
                        "{state}"
                    );
                    assert!(
                        rows[0].command.is_none() && rows[0].page().is_some(),
                        "{state}"
                    );
                }
                if let Some(rest) = state.strip_prefix("setup-agents") {
                    // An installed gemini has no row.
                    let (installed, listed): (&[&str], &[&str]) = match rest {
                        "" => (&[], &[]),
                        "-gemini" => (&["agy", "gemini"], &["agy"]),
                        _ => (&["claude", "codex"], &["claude", "codex"]),
                    };
                    let doctor = agents_doctor(installed);
                    let here = doctor.here();
                    let found: Vec<_> = here.iter().map(|item| &item.program).collect();
                    assert_eq!(found, listed, "{state}");
                    assert_eq!(here.len() + doctor.missing().len(), 4, "{state}");
                }
                continue;
            }
            let yard = Yard::start();
            populate(&yard, state);
            let loaded = session::load(&yard.client(), "shot").unwrap();
            // The window reads the bead of each open ask it draws a card
            // of: one the state does not serve is an error over the picture.
            for ask in &loaded.asks.open {
                let bead = yard
                    .client()
                    .bead(&ask.bead)
                    .unwrap_or_else(|e| panic!("{state}: no answer for bead {}: {e}", ask.bead));
                assert_eq!(bead.id, ask.bead, "{state}");
                assert!(
                    bead.asks
                        .iter()
                        .any(|a| a.ask == ask.ask && a.question == ask.question),
                    "{state}: bead {} does not hold ask {}",
                    ask.bead,
                    ask.ask
                );
            }
            assert_eq!(loaded.me, "jo", "{state}");
            if *state == "yard-agents-you-member" {
                assert_ne!(loaded.me, loaded.operator, "{state}");
            }
            match *state {
                "decisions" | "decisions-filtered" | "decisions-more" => {
                    assert_eq!(history(&loaded).len(), 156, "{state}")
                }
                "waiting" | "waiting-end" | "old-waiting" | "lines-waiting"
                | "lines-waiting-end" | "lines-help" | "lines-panel" | "lines-panel-moving"
                | "lines-panel-turn" | "lines-departures" | "lines-siding" | "frame" | "decide"
                | "decide-blocked" => {
                    assert_eq!(history(&loaded).len(), 12, "{state}")
                }
                "pair-qr"
                | "pair-ended"
                | "toast-done"
                | "toast-fault"
                | "delivered-message"
                | "inline-ask-put"
                | "decide-several-decided"
                | "decide-default"
                | "decide-default-taken"
                | "decide-default-change" => {
                    assert_eq!(history(&loaded).len(), 1, "{state}")
                }
                "decide-clear" => assert_eq!(history(&loaded).len(), 2, "{state}"),
                "decide-aside" | "decide-aside-decline" | "decide-aside-gone" => {
                    // Both rows stay put aside in the history; the gone
                    // state omits the question from the bead's read.
                    assert!(
                        history(&loaded).iter().all(|a| a.state == "put aside"),
                        "{state}"
                    );
                    assert_eq!(history(&loaded).len(), 2, "{state}");
                }
                "inline-ask-answered" => {
                    assert_eq!(history(&loaded).len(), 3, "{state}");
                }
                _ => assert_eq!(history(&loaded).len(), 0, "{state}"),
            }
            match *state {
                "yardmaster"
                | "far"
                | "pages"
                | "pages-crew"
                | "pages-held"
                | "pages-edge"
                | "pages-links"
                | "pages-link-form"
                | "pages-preedit"
                | "pages-deck"
                | "pages-comment-on"
                | "pages-checking"
                | "pages-check-failed"
                | "pages-reading"
                | "settings"
                | "settings-appearance"
                | "settings-catalog-missing"
                | "settings-catalog-down"
                | "settings-yards"
                | "settings-yards-rename"
                | "yard-agents-you"
                | "yard-agents-you-member"
                | "settings-notifications"
                | "updates-current"
                | "updates-available"
                | "rail-update-dot"
                | "yard-connection"
                | "yard-connection-edge"
                | "settings-voice"
                | "settings-voice-list"
                | "settings-voice-microphone"
                | "yard-telemetry"
                | "yard-telemetry-off"
                | "yard-telemetry-reading"
                | "yard-start-at-login"
                | "yard-start-at-login-on"
                | "yard-shell-cards"
                | "yard-shell-cards-confirm"
                | "yard-shell-cards-on"
                | "yard-shell-cards-old"
                | "yard-shell-cards-far"
                | "yard-shell-cards-far-confirm"
                | "yard-shell-cards-far-on"
                | "yard-switches"
                | "yard-general-cards-confirm"
                | "voice"
                | "voice-ready"
                | "voice-draft"
                | "reconnecting"
                | "draft-over-edge"
                | "answered"
                | "signedout"
                | "away"
                | "switcher"
                | "switcher-shut"
                | "switcher-member"
                | "member-pair"
                | "about"
                | "about-missing"
                | "feedback"
                | "search"
                | "search-done"
                | "search-none"
                | "search-old"
                | "agents"
                | "agents-pane"
                | "agents-providers"
                | "agents-groups"
                | "agents-groups-menu"
                | "agents-groups-failed"
                | "agents-groups-edit"
                | "agents-groups-edit-model"
                | "agents-groups-edit-list"
                | "agents-groups-edit-other"
                | "agents-groups-edit-offers"
                | "agents-routing"
                | "agents-routing-new"
                | "agents-routing-edit"
                | "agents-routing-edit-pick"
                | "agents-routing-delete"
                | "agents-windows"
                | "agents-models-unknown"
                | "agents-models-earlier"
                | "agents-needs"
                | "agents-ledger"
                | "agents-fresh"
                | "agents-unstaged"
                | "agents-menu"
                | "agents-providers-menu"
                | "agents-providers-refused"
                | "agents-providers-remove"
                | "agents-harnesses"
                | "agents-harnesses-remove"
                | "agents-harnesses-new" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 6, "{state}");
                    assert_eq!(letters[1].from, "jo", "{state}");
                    // The switch the telemetry shots open on: the
                    // entry's install id and next payload, or the
                    // consent words and Turn on.
                    if matches!(*state, "yard-telemetry" | "yard-telemetry-reading") {
                        let preview = loaded.telemetry.as_ref().unwrap();
                        assert_eq!(preview.telemetry, "on", "{state}");
                        assert!(!preview.install_id.is_empty(), "{state}");
                        assert!(preview.request.is_some(), "{state}");
                        assert!(!loaded.telemetry_unserved, "{state}");
                    }
                    // The switches the Shell cards shots and the ones of
                    // the three stand on, in the table's order.
                    let stand = match *state {
                        "yard-shell-cards-old" => Some([None; 3]),
                        "yard-switches" => Some([Some(false), Some(true), Some(true)]),
                        "yard-general-cards-confirm" => {
                            Some([Some(false), Some(false), Some(true)])
                        }
                        state if state.starts_with("yard-shell-cards") => {
                            Some([Some(state.ends_with("-on")), Some(true), Some(false)])
                        }
                        _ => None,
                    };
                    if let Some(stand) = stand {
                        let told = [0, 1, 2].map(|at| {
                            let key = crate::model::YARD_SWITCHES[at].key;
                            loaded.switches.get(key).copied()
                        });
                        assert_eq!(told, stand, "{state}");
                    }
                    if *state == "yard-telemetry-off" {
                        let preview = loaded.telemetry.as_ref().unwrap();
                        assert_eq!(preview.telemetry, "off", "{state}");
                        assert!(preview.request.is_none(), "{state}");
                        assert!(!loaded.telemetry_unserved, "{state}");
                    }
                    // The screenshot the draft is posed with is one a send
                    // makes parts of for a yard that takes them, and whole
                    // it is a call past the 1 MiB the edge carries: its
                    // reason is the edge's, naming 2.9 MiB, and its tile
                    // still draws the picture.
                    if *state == "draft-over-edge" {
                        let bytes = screenshot();
                        assert!(bytes.len() > crate::api::BLOB_PART_BYTES, "{state}");
                        assert!(bytes.len().div_ceil(3) * 4 > 1 << 20, "{state}");
                        assert_eq!(crate::model::size(bytes.len() as u64), "2.9 MiB", "{state}");
                        assert!(crate::model::image_type(&bytes).is_some(), "{state}");
                    }
                    // The frame's kinds list the agent's own models, which
                    // repeat none, though two of its Claude groups run
                    // claude-opus-5-5: the Edit panel's Model list, which
                    // shows what the yard lists, has each row once.
                    if state.starts_with("agents-groups") {
                        let providers = yard.client().providers().unwrap();
                        let claude = (providers.kinds.iter())
                            .find(|kind| kind.kind == "claude")
                            .unwrap();
                        assert_eq!(
                            claude.models,
                            ["claude-sonnet-5-5", "claude-opus-5-5"],
                            "{state}"
                        );
                        // The offers shot's group is on a kind whose agent
                        // lists no models, so its list is the two offers.
                        if *state == "agents-groups-edit-offers" {
                            let copilot = (providers.kinds.iter())
                                .find(|kind| kind.kind == "copilot")
                                .unwrap();
                            assert!(copilot.models.is_empty(), "{state}");
                            assert_eq!(copilot.offers.len(), 2, "{state}");
                        }
                    }
                }
                "arrivals" | "departures" | "arrival" | "flow" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 6, "{state}");
                    assert_eq!(letters[1].from, "jo", "{state}");
                    // The board the window opens: three rows, with an
                    // amber remark, none, and a red one. The arrivals and
                    // departures states shoot their own board over that
                    // one: a late bead with its overrun, a bead that
                    // waits on jo, and one jo holds.
                    assert_eq!(loaded.arrivals.rows.len(), 3, "{state}");
                    assert_eq!(loaded.arrivals.rows[0].bead, "yd-zulu", "{state}");
                    let overrun = *state == "arrivals" || *state == "departures";
                    assert_eq!(
                        (
                            loaded.arrivals.rows[0].remark.as_str(),
                            loaded.arrivals.rows[0].tone.as_str()
                        ),
                        match overrun {
                            true => ("late by 40m", "amber"),
                            false => ("late", "amber"),
                        },
                        "{state}"
                    );
                    assert_eq!(
                        loaded.arrivals.rows[1].remark.as_str(),
                        match overrun {
                            true => "waits for jo, yardmaster",
                            false => "",
                        },
                        "{state}"
                    );
                    assert_eq!(
                        (
                            loaded.arrivals.rows[2].expected.as_str(),
                            loaded.arrivals.rows[2].remark.as_str(),
                            loaded.arrivals.rows[2].tone.as_str(),
                            loaded.arrivals.rows[2].held_by.as_str()
                        ),
                        ("—", "held by jo", "red", "jo"),
                        "{state}"
                    );
                    // The flows view beside the board: three travelling,
                    // yardr's two on a turn and a quiet stage, footplate's
                    // one on a fault stage, and nothing without a line.
                    // The arrivals, departures and flow states shoot the
                    // richer one instead: yardr's two flows with a
                    // backlog, an Elsewhere bead and two beads with no
                    // line, footplate's two, drafts quiet, and signalbox
                    // with the longest line name.
                    let rich = overrun || *state == "flow";
                    assert_eq!(
                        loaded.flows.travelling,
                        match rich {
                            true => 18,
                            false => 3,
                        },
                        "{state}"
                    );
                    assert_eq!(loaded.flows.depots[0].name, "yardr", "{state}");
                    assert_eq!(
                        loaded.flows.depots[0].travelling,
                        match rich {
                            true => 10,
                            false => 2,
                        },
                        "{state}"
                    );
                    assert_eq!(
                        loaded.flows.depots.len(),
                        match rich {
                            true => 4,
                            false => 2,
                        },
                        "{state}"
                    );
                    if rich {
                        let stages = &loaded.flows.depots[0].flows[0].stages;
                        assert_eq!(
                            stages
                                .iter()
                                .map(|s| (s.stage.as_str(), s.human))
                                .collect::<Vec<_>>(),
                            [
                                ("backlog", true),
                                ("new", false),
                                ("decide", true),
                                ("review", false),
                                ("review-security", false),
                                ("approved", false),
                            ],
                            "{state}"
                        );
                        assert_eq!(stages[1].lamp, "fault", "{state}");
                        assert_eq!(stages[4].lamp, "turn", "{state}");
                        assert_eq!(stages[1].beads.len(), 3, "{state}");
                        // The fault stage holds a bead jo holds, one
                        // yardmaster holds, and the blocked bead behind
                        // them.
                        assert_eq!(
                            stages[1]
                                .beads
                                .iter()
                                .map(|b| (b.remark.as_str(), b.held_by.as_str()))
                                .collect::<Vec<_>>(),
                            [
                                ("held by jo", "jo"),
                                ("held by yardmaster", "yardmaster"),
                                ("blocked by footplate-p512", ""),
                            ],
                            "{state}"
                        );
                        assert_eq!(stages[3].beads.len(), 3, "{state}");
                        assert!(!stages[1].terminal, "{state}");
                        assert!(stages[5].terminal, "{state}");
                        assert_eq!(
                            (stages[3].limit, stages[3].taken),
                            (Some(2), Some(2)),
                            "{state}"
                        );
                        assert_eq!(stages[3].beads[1].worker, "herdr yd-r2-review", "{state}");
                        assert_eq!(
                            stages[3].beads[1].entered_stage_at, "2026-10-10T09:30:00Z",
                            "{state}"
                        );
                        assert_eq!(loaded.flows.depots[0].flows.len(), 2, "{state}");
                        // What landed under the landed station, newest
                        // first.
                        let landings = &loaded.flows.depots[0].flows[0].landings;
                        assert_eq!(
                            landings
                                .iter()
                                .map(|l| (l.bead.as_str(), l.title.as_str()))
                                .collect::<Vec<_>>(),
                            [
                                ("yd-r9pn", "Serve the landings"),
                                ("yd-points", "Oil the points"),
                            ],
                            "{state}"
                        );
                        assert_eq!(loaded.flows.depots[0].elsewhere.len(), 1, "{state}");
                        // footplate's `new`: a bead waiting, one more waiting
                        // and two worked, the worked ones listed last.
                        assert_eq!(loaded.flows.depots[1].travelling, 5, "{state}");
                        assert_eq!(
                            loaded.flows.depots[1].flows[0].stages[0]
                                .beads
                                .iter()
                                .map(|b| (b.bead.as_str(), b.working))
                                .collect::<Vec<_>>(),
                            [
                                ("footplate-f1", false),
                                ("footplate-f2", false),
                                ("footplate-f3", true),
                                ("footplate-f4", true),
                            ],
                            "{state}"
                        );
                        assert_eq!(loaded.flows.depots[2].travelling, 0, "{state}");
                        // This yard's longest names: the stages of people
                        // with the longest heads, and the longest line.
                        let contributors = &loaded.flows.depots[1].flows[1];
                        assert_eq!(contributors.name, "contributors.pr", "{state}");
                        assert_eq!(
                            contributors
                                .stages
                                .iter()
                                .filter(|s| s.human)
                                .map(|s| s.stage.as_str())
                                .collect::<Vec<_>>(),
                            ["triage", "contributor", "approved", "decide"],
                            "{state}"
                        );
                        let signalbox = &loaded.flows.depots[3];
                        assert_eq!(signalbox.name, "signalbox", "{state}");
                        assert_eq!(signalbox.flows[0].name, "contributors.issue", "{state}");
                        assert_eq!(signalbox.flows[0].flow_type, "issue", "{state}");
                        assert_eq!(
                            loaded
                                .flows
                                .unassigned
                                .iter()
                                .map(|b| b.bead.as_str())
                                .collect::<Vec<_>>(),
                            ["yd-s1", "yd-s2"],
                            "{state}"
                        );
                    } else {
                        assert!(loaded.flows.unassigned.is_empty(), "{state}");
                    }
                    assert_eq!(
                        loaded.flows.depots[0].flows[0].stages[0].lamp,
                        match rich {
                            true => "none",
                            false => "turn",
                        },
                        "{state}"
                    );
                    // One arrival's bead, which the arrival state opens:
                    // the body, two labels, two notes, and three asks, two
                    // of them open.
                    if *state == "arrival" {
                        let bead = yard.client().bead("yd-zulu").unwrap();
                        assert_eq!(bead.title, "Zulu's late turn", "{state}");
                        assert_eq!(bead.stage, "draft", "{state}");
                        assert_eq!(bead.labels.len(), 2, "{state}");
                        // The body holds the whole-text Markdown sample.
                        assert!(
                            bead.body.contains("| Yard | Waiting | Working |"),
                            "{state}"
                        );
                        assert!(bead.body.contains("> Hold the autumn timetable"), "{state}");
                        assert!(
                            bead.body
                                .contains("[release page](https://yardr.dev/releases)"),
                            "{state}"
                        );
                        assert!(bead.body.ends_with("\n---"), "{state}");
                        assert_eq!(bead.notes.len(), 2, "{state}");
                        assert_eq!(bead.asks.len(), 3, "{state}");
                        assert_eq!(
                            bead.asks.iter().filter(|a| a.state == "open").count(),
                            2,
                            "{state}"
                        );
                    }
                }
                "lines-board" => {
                    // The board's one flow: a contributor's bead past
                    // triage, two terminals, and two landings, which the
                    // window stands under merged alone.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 6, "{state}");
                    assert_eq!(loaded.arrivals.rows.len(), 3, "{state}");
                    assert_eq!(loaded.flows.travelling, 1, "{state}");
                    assert_eq!(loaded.flows.depots.len(), 1, "{state}");
                    assert_eq!(loaded.flows.depots[0].name, "footplate", "{state}");
                    let flow = &loaded.flows.depots[0].flows[0];
                    assert_eq!(flow.name, "contributors.pr", "{state}");
                    assert_eq!(flow.flow_type, "pr", "{state}");
                    assert_eq!(
                        flow.stages
                            .iter()
                            .map(|s| (s.stage.as_str(), s.terminal))
                            .collect::<Vec<_>>(),
                        [("contributor", false), ("merged", true), ("closed", true)],
                        "{state}"
                    );
                    assert_eq!(flow.stages[0].beads.len(), 1, "{state}");
                    assert_eq!(flow.stages[0].beads[0].bead, "footplate-c1", "{state}");
                    assert_eq!(
                        flow.landings
                            .iter()
                            .map(|l| (l.bead.as_str(), l.title.as_str()))
                            .collect::<Vec<_>>(),
                        [
                            ("yd-r9pn", "Serve the landings"),
                            ("yd-points", "Oil the points"),
                        ],
                        "{state}"
                    );
                }
                "lines-arrivals"
                | "lines-lamps"
                | "lines-flow"
                | "lines-bead"
                | "lines-bead-edit"
                | "lines-bead-review"
                | "lines-bead-reading"
                | "lines-folded"
                | "lines-view-refused"
                | "settings-view-refused" => {
                    // The rich flows with a quiet flow on yardr, the
                    // arrivals board over the shared one, two open asks
                    // on yardr's default flow and two beads parked for
                    // jo's move on footplate's and signalbox's.
                    assert_eq!(
                        loaded
                            .asks
                            .open
                            .iter()
                            .map(|ask| ask.bead.as_str())
                            .collect::<Vec<_>>(),
                        ["footplate-p512", "yd-zulu"],
                        "{state}"
                    );
                    assert!(!loaded.waiting_too_old, "{state}");
                    assert_eq!(
                        loaded
                            .parked
                            .iter()
                            .map(|p| p.bead.as_str())
                            .collect::<Vec<_>>(),
                        ["yd-d1", "signalbox-i1"],
                        "{state}"
                    );
                    assert_eq!(loaded.arrivals.rows.len(), 3, "{state}");
                    assert_eq!(loaded.arrivals.rows[0].bead, "yd-zulu", "{state}");
                    assert_eq!(loaded.flows.travelling, 18, "{state}");
                    assert_eq!(loaded.flows.depots.len(), 4, "{state}");
                    let release = &loaded.flows.depots[0].flows[2];
                    assert_eq!(release.name, "type/release", "{state}");
                    assert_eq!(release.flow_type, "release", "{state}");
                    assert_eq!(
                        release
                            .stages
                            .iter()
                            .filter(|s| s.stage != "backlog")
                            .map(|s| s.beads.len())
                            .sum::<usize>(),
                        0,
                        "{state}"
                    );
                    assert_eq!(
                        release
                            .stages
                            .iter()
                            .find(|s| s.stage == "backlog")
                            .map(|s| s.beads.len()),
                        Some(3),
                        "{state}"
                    );
                }
                "lines-tree" => {
                    // mckean's tree: yardr's seven flows, three with
                    // nothing in them and design.design's 17 in backlog,
                    // yardr.dev next with the one ask on jo, two beads
                    // with no flow and two quiet depots.
                    assert_eq!(
                        loaded
                            .asks
                            .open
                            .iter()
                            .map(|ask| ask.bead.as_str())
                            .collect::<Vec<_>>(),
                        ["yardr.dev-d1"],
                        "{state}"
                    );
                    assert!(loaded.parked.is_empty(), "{state}");
                    let depots = &loaded.flows.depots;
                    assert_eq!(
                        depots.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
                        ["yardr", "yardr.dev", "footplate", "signalbox", "drafts"],
                        "{state}"
                    );
                    let yardr = &depots[0];
                    assert_eq!(
                        yardr
                            .flows
                            .iter()
                            .map(|f| f.name.as_str())
                            .collect::<Vec<_>>(),
                        [
                            "default",
                            "contributors.issue",
                            "contributors.pr",
                            "design.design",
                            "by-hand",
                            "type/hand",
                            "type/release"
                        ],
                        "{state}"
                    );
                    let held = |flow: &crate::api::Flow| -> Vec<usize> {
                        flow.stages.iter().map(|s| s.beads.len()).collect()
                    };
                    assert_eq!(held(&yardr.flows[3]), [17, 0, 0, 0], "{state}");
                    for empty in &yardr.flows[4..] {
                        assert_eq!(held(empty), [0, 0, 0], "{state}");
                    }
                    assert_eq!(loaded.flows.unassigned.len(), 2, "{state}");
                    assert_eq!(
                        depots.iter().map(|d| d.travelling).collect::<Vec<_>>(),
                        [10, 3, 2, 0, 0],
                        "{state}"
                    );
                }
                "build-rest"
                | "build-depots"
                | "build-twelve"
                | "build-agent"
                | "build-agent-edit"
                | "build-agent-draft"
                | "build-command"
                | "build-command-edit"
                | "build-command-proposed"
                | "build-person"
                | "build-person-none"
                | "build-hover"
                | "build-added"
                | "build-prompt-edit"
                | "build-prompt-review"
                | "build-command-card"
                | "build-role"
                | "build-flow-review"
                | "build-flow-saved"
                | "build-flow-refused"
                | "build-plus-types"
                | "build-plus-ready"
                | "build-plus-pick"
                | "build-typed"
                | "build-typed-added"
                | "build-repo-review"
                | "build-repo-saved"
                | "build-gap"
                | "build-gap-alone"
                | "build-gap-apply"
                | "build-gap-file"
                | "build-gap-take" => {
                    // The pane's flow is yardr's default, which the rich
                    // flows list, and its line is read through `Line`:
                    // five stages that fit the pane, or twelve whose runs
                    // fold in it. The other flows are ones the timetable
                    // lists too.
                    assert!(
                        loaded.flows.depots[0]
                            .flows
                            .iter()
                            .any(|flow| { flow.name == "default" && flow.flow_type.is_empty() }),
                        "{state}"
                    );
                    let line = yard.client().line("yardr").unwrap();
                    assert_eq!(line.depot, "yardr", "{state}");
                    assert_eq!(
                        line.flows
                            .iter()
                            .map(|flow| flow.name.as_str())
                            .collect::<Vec<_>>(),
                        ["default", "design.design", "type/release"],
                        "{state}"
                    );
                    // The typed shots stand on the design flow: a flow of a
                    // bead type, kept in the store, which Build draws a "+"
                    // for as it does for the default's.
                    if matches!(*state, "build-typed" | "build-typed-added") {
                        let typed = &line.flows[1];
                        assert_eq!(
                            (typed.name.as_str(), typed.flow_type.as_str()),
                            ("design.design", "design"),
                            "{state}"
                        );
                        assert_eq!(typed.stages.len(), 4, "{state}");
                        assert!(crate::model::line_stage_source(typed).editable(), "{state}");
                    }
                    let stages = &line.flows[0].stages;
                    let (exits, ways) = crate::model::build_routes(stages);
                    match *state {
                        "build-twelve" => {
                            assert_eq!(stages.len(), 12, "{state}");
                            assert_eq!(exits.len(), 2, "{state}");
                            assert_eq!(
                                ways.iter()
                                    .map(|way| way.words.as_str())
                                    .collect::<Vec<_>>(),
                                ["changes: back to new", "failed: on to decide"],
                                "{state}"
                            );
                        }
                        _ => {
                            assert_eq!(stages.len(), 5, "{state}");
                            assert_eq!(exits.len(), 1, "{state}");
                            assert_eq!(ways.len(), 1, "{state}");
                            assert_eq!(ways[0].words, "changes: back to new", "{state}");
                            // The panel shots read the review stage's file and
                            // prompt, a person's members and its `## Ask`, and
                            // a script's command; the rest read none.
                            let texts = !matches!(
                                *state,
                                "build-rest"
                                    | "build-depots"
                                    | "build-hover"
                                    | "build-added"
                                    | "build-plus-types"
                                    | "build-plus-ready"
                                    | "build-plus-pick"
                                    | "build-typed"
                                    | "build-typed-added"
                            );
                            let review = &stages[2];
                            let file = review.stage_file.as_ref();
                            let group = review.route.as_ref().map(|route| &route.chain[0]);
                            assert_eq!(file.is_some(), texts, "{state}");
                            assert_eq!(
                                group.is_some_and(|group| group.prompt.is_some()),
                                texts,
                                "{state}"
                            );
                            if texts {
                                let file = file.unwrap();
                                // A repository's file is named in the depot.
                                let home = match state.starts_with("build-repo-") {
                                    true => ".yardr/flows/default/review.md",
                                    false => "/home/jo/.yardr/flows/default/review.md",
                                };
                                assert_eq!(file.path, home, "{state}");
                                // Twelve lines, which the panel folds at eight.
                                assert_eq!(file.text.lines().count(), 12, "{state}");
                                let prompt = group.unwrap().prompt.as_ref().unwrap();
                                assert!(prompt.carriable, "{state}");
                                let approved = &stages[3];
                                let ask = approved.stage_file.as_ref().unwrap();
                                assert!(ask.text.contains("\n## Ask\n"), "{state}");
                                let members: &[&str] = match *state {
                                    "build-person-none" => &[],
                                    _ => &["ada", "hal"],
                                };
                                assert_eq!(
                                    approved.route.as_ref().unwrap().chain[0].members,
                                    members,
                                    "{state}"
                                );
                                assert_eq!(
                                    stages[4].route.as_ref().unwrap().chain[0].cmd,
                                    "scripts/assemble",
                                    "{state}"
                                );
                                // What the editor's shot types over the file.
                                assert_ne!(build_review_edited(), file.text, "{state}");
                            }
                        }
                    }
                }
                "lines-overview" => {
                    for depot in &loaded.flows.depots {
                        let line = yard.client().line(&depot.name).unwrap();
                        assert_eq!(line.flows.len(), depot.flows.len());
                        for (detail, track) in line.flows.iter().zip(&depot.flows) {
                            assert_eq!(detail.name, track.name);
                            assert!(
                                detail
                                    .stages
                                    .iter()
                                    .map(|s| &s.stage)
                                    .eq(track.stages.iter().map(|s| &s.stage))
                            );
                        }
                    }
                }
                "lines-context" => {
                    // The drawer's depot reads the same line: footplate's
                    // default flow at new, with its stage file, its
                    // serving group and the group's prompt, and review
                    // standing unserved.
                    let line = yard.client().line("footplate").unwrap();
                    assert_eq!(line.depot, "footplate", "{state}");
                    let flow = &line.flows[0];
                    assert_eq!(flow.name, "default", "{state}");
                    let new = &flow.stages[0];
                    assert_eq!(
                        new.stage_file.as_ref().unwrap().path,
                        ".yardr/flows/default/new.md",
                        "{state}"
                    );
                    let group = &new.route.as_ref().unwrap().chain[0];
                    assert_eq!(group.name, "muse-builders", "{state}");
                    let prompt = group.prompt.as_ref().unwrap();
                    assert!(prompt.carriable, "{state}");
                    assert_eq!(prompt.digest.len(), 64, "{state}");
                    assert!(flow.stages[1].route.is_none(), "{state}");
                }
                "crew-context" | "crew-prime" => {
                    // The drawer's member reads the first depot's line:
                    // footplate's, with the yardmaster's role prompt
                    // whole and carriable past the fold, and its prime,
                    // which the Prime tab lists: four items, three of
                    // seven memory titles, and one depot with rules.
                    let prime = yard.client().prime("yardmaster").unwrap();
                    assert!(prime.role.is_some(), "{state}");
                    assert_eq!(prime.operator.as_ref().unwrap().style, "show", "{state}");
                    assert_eq!(prime.memories.len(), 3, "{state}");
                    assert_eq!(prime.memories_omitted, 4, "{state}");
                    assert_eq!(prime.depots.len(), 2, "{state}");
                    assert_eq!(prime.depots[0].rules.len(), 2, "{state}");
                    assert!(prime.depots[1].rules.is_empty(), "{state}");
                    let line = yard.client().line("footplate").unwrap();
                    assert_eq!(line.depot, "footplate", "{state}");
                    let member = line
                        .crew
                        .iter()
                        .find(|member| member.name == "yardmaster")
                        .unwrap();
                    let prompt = member.prompt.as_ref().unwrap();
                    assert!(prompt.carriable, "{state}");
                    assert_eq!(prompt.digest.len(), 64, "{state}");
                    assert!(prompt.text.lines().count() > 30, "{state}");
                    assert_eq!(loaded.operator, "jo", "{state}");
                }
                "crew-run-models" | "crew-run-efforts" => {
                    let member = loaded.crew.iter().find(|m| m.name == "yardmaster").unwrap();
                    let providers = yard.client().providers_kept().unwrap();
                    let place = crate::api::ListFor::Crew("yardmaster".into());
                    let kind = providers.kinds.iter().find(|k| k.kind == member.kind);
                    let lists = kind.unwrap().lists.as_ref().unwrap();
                    let list = lists.iter().find(|list| list.is_for(&place)).unwrap();
                    assert!(
                        list.rows.iter().any(|row| row.id == member.model),
                        "{state}"
                    );
                }
                "crew-run" | "crew-run-menu" | "crew-run-harness" | "crew-run-switch"
                | "crew-run-unknown" | "crew-run-waits" | "crew-run-other" => {
                    let member = loaded.crew.iter().find(|m| m.name == "yardmaster").unwrap();
                    assert_eq!(member.model, "claude-opus-5-6", "{state}");
                    assert_eq!(
                        member.switch.is_some(),
                        *state == "crew-run-waits",
                        "{state}"
                    );
                    let providers = yard.client().providers().unwrap();
                    assert!(providers.kinds[0].efforts.is_some(), "{state}");
                }
                "crew" => {
                    // The sidebar's groups full: three crew with their
                    // states, three of the linked yard, two people, three
                    // unread notices, one open ask, and one of jo's beads
                    // added past the head.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let crew: Vec<(&str, &str, &str)> = loaded
                        .crew
                        .iter()
                        .map(|r| (r.name.as_str(), r.state.as_str(), r.status.as_str()))
                        .collect();
                    assert_eq!(
                        crew,
                        [
                            ("assembly", "stopped", ""),
                            ("yardmaster", "running", "working"),
                            ("brakeman", "running", "idle"),
                        ],
                        "{state}"
                    );
                    let roster: Vec<&str> = loaded.peers[0]
                        .said
                        .as_ref()
                        .unwrap()
                        .roster
                        .iter()
                        .map(|e| e.name.as_str())
                        .collect();
                    assert_eq!(roster, ["clerk", "warden", "rue"], "{state}");
                    let users: Vec<&str> = loaded.users.iter().map(|u| u.name.as_str()).collect();
                    assert_eq!(users, ["jo", "ada"], "{state}");
                    assert_eq!(
                        loaded.notifications.iter().filter(|n| !n.read).count(),
                        3,
                        "{state}"
                    );
                    let mut events = yard
                        .client()
                        .events(20, crate::session::WATCH.quiet)
                        .unwrap();
                    let added = events.next().unwrap().unwrap();
                    assert_eq!(added.kind.as_str(), "created", "{state}");
                    assert_eq!(added.text("originator"), "jo", "{state}");
                }
                "plain" | "plain-select" | "lines" | "keys" | "decide-decline"
                | "decide-no-options" | "decide-yard" | "decide-yard-run" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    // The card these shots open carries the line
                    // `bead-a · ask 3` beside its disclosure: the bead's id
                    // and the ask's number.
                    assert_eq!(
                        (loaded.asks.open[0].bead.as_str(), loaded.asks.open[0].ask),
                        ("bead-a", 3),
                        "{state}"
                    );
                    let bead = yard.client().bead("bead-a").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    let (options, recommend) = match *state {
                        "decide-no-options" | "decide-yard-run" => (0, 0),
                        _ => (3, 1),
                    };
                    assert_eq!(bead.asks[0].options.len(), options, "{state}");
                    assert_eq!(bead.asks[0].recommend, recommend, "{state}");
                    // The two the yard itself asks, the second a run.
                    let asker = match *state {
                        "decide-yard" | "decide-yard-run" => "yard",
                        _ => "yardmaster",
                    };
                    assert_eq!(bead.asks[0].asker, asker, "{state}");
                    assert_eq!(loaded.asks.open[0].asker, asker, "{state}");
                    let run = *state == "decide-yard-run";
                    assert_eq!(bead.asks[0].run.is_some(), run, "{state}");
                    // The plain-select shot poses its selection over the
                    // first of these lines, past its first word.
                    if *state == "plain-select" {
                        assert_eq!(
                            bead.asks[0].context,
                            [
                                "The links file declares the new source.",
                                "The move was tested."
                            ],
                            "{state}"
                        );
                    }
                    // The lines badge's bead, added past the head: one of
                    // jo's.
                    if *state == "lines" {
                        let mut events = yard
                            .client()
                            .events(20, crate::session::WATCH.quiet)
                            .unwrap();
                        let added = events.next().unwrap().unwrap();
                        assert_eq!(added.kind.as_str(), "created", "{state}");
                        assert_eq!(added.text("originator"), "jo", "{state}");
                    }
                }
                "run" | "run-texts" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let run = loaded.asks.open[0].run.as_ref().unwrap();
                    let names: Vec<&str> = run.files.iter().map(|f| f.name.as_str()).collect();
                    assert_eq!(names, ["airy.yaml", "airy/relay"], "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert_eq!(bead.asks[0].question.lines().count(), 3, "{state}");
                    assert!(bead.asks[0].run.is_some(), "{state}");
                }
                "decide-files" | "decide-files-texts" => {
                    // The ask carries its files: pictures as tiles, or two
                    // texts side by side.
                    let bead = yard.client().bead("bead-f").unwrap();
                    let ask = &bead.asks[0];
                    let files = ask.options.iter().filter(|o| o.file.is_some()).count();
                    match *state {
                        "decide-files" => assert_eq!((ask.files.len(), files), (2, 3)),
                        _ => assert_eq!((ask.files.len(), files), (0, 2)),
                    }
                    let options: Vec<model::CardOption> = ask
                        .options
                        .iter()
                        .map(|o| model::CardOption {
                            number: 0,
                            label: o.label.clone(),
                            consequence: String::new(),
                            file: o.file.clone(),
                            note_required: o.note_required,
                        })
                        .collect();
                    let layout = model::option_layout(&options);
                    match *state {
                        "decide-files" => assert_eq!(layout, model::OptionLayout::Tiles),
                        _ => assert_eq!(layout, model::OptionLayout::Texts),
                    }
                }
                "decide-film"
                | "decide-film-playing"
                | "decide-film-filled"
                | "decide-pictures"
                | "decide-pictures-open" => {
                    // A film over the question and a text under it, or six
                    // pictures over it.
                    let bead = yard.client().bead("bead-f").unwrap();
                    let (over, under) = model::ask_file_places(&bead.asks[0].files);
                    let counts = match *state {
                        "decide-pictures" | "decide-pictures-open" => (6, 0),
                        _ => (1, 1),
                    };
                    assert_eq!((over.len(), under.len()), counts, "{state}");
                }
                "decide-default" | "decide-default-taken" | "decide-default-change" => {
                    // One wait, two the yard will take, one it took.
                    assert_eq!(loaded.asks.open.len(), 3, "{state}");
                    let quiet = loaded.asks.open.iter().filter(|a| !a.default.is_empty());
                    assert_eq!(quiet.count(), 2, "{state}");
                    assert!(history(&loaded)[0].by_default, "{state}");
                    let bead = yard.client().bead("signalbox-cw5t").unwrap();
                    assert!(bead.asks[0].by_default, "{state}");
                }
                "decide-aside-gone" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let bead = yard.client().bead("bead-p").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert_eq!(bead.asks[0].ask, 22, "{state}");
                    assert_eq!(bead.asks[0].state, "put aside", "{state}");
                    assert!(bead.asks[0].run.is_some(), "{state}");
                }
                "decide-aside" | "decide-aside-decline" => {
                    // Nothing open: the bead's read has both still put
                    // aside, so each answers early, the run with no options.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let bead = yard.client().bead("bead-p").unwrap();
                    assert!(bead.asks.iter().all(|a| a.state == "put aside"), "{state}");
                    assert!(bead.asks[1].run.is_some(), "{state}");
                }
                "decide-several" | "decide-several-decided" => {
                    // The ask takes several, two recommended; dealt with,
                    // the yard names both picks with their labels.
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert!(bead.asks[0].several, "{state}");
                    assert_eq!(bead.asks[0].recommended, [1, 3], "{state}");
                    if *state == "decide-several" {
                        assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    } else {
                        assert!(loaded.asks.open.is_empty(), "{state}");
                        let dealt = &history(&loaded)[0];
                        assert_eq!(dealt.picks, [1, 3], "{state}");
                        assert_eq!(
                            dealt.pick_labels,
                            ["The race in the queue", "The slow test"],
                            "{state}"
                        );
                    }
                }
                "decide-triage" | "decide-ask" | "toast-done" | "toast-fault"
                | "decide-unfolded" | "decide-run" | "decide-many" | "decide-ask-long"
                | "decide-none" | "decide-clear" => {
                    // The yard's 36 cards of 3 Dec 2026: the issues in triage
                    // alone, 19, 12 and 5 by depot, or 33 of them with the
                    // three asks, the run's command one line.
                    let asks = !matches!(*state, "decide-triage" | "decide-none" | "decide-clear");
                    let parked = if *state == "decide-none" {
                        0
                    } else if asks {
                        33
                    } else {
                        36
                    };
                    if state.starts_with("toast-") {
                        let ran = loaded.asks.decided.as_ref().unwrap()[0]
                            .ran
                            .as_ref()
                            .unwrap();
                        assert_eq!(ran.failed, *state == "toast-fault");
                    }
                    assert_eq!(loaded.parked.len(), parked, "{state}");
                    assert_eq!(loaded.asks.open.len(), if asks { 3 } else { 0 }, "{state}");
                    if asks {
                        let run = loaded.asks.open[1].run.as_ref().unwrap();
                        assert!(!run.command.contains('\n'), "{state}");
                        let core = yard.client().bead("yd-p1js").unwrap();
                        assert_eq!(core.asks[0].options.len(), 4, "{state}");
                        let told = if *state == "decide-ask-long" { 16 } else { 4 };
                        assert_eq!(core.asks[0].context.len(), told, "{state}");
                    }
                }
                "setup-blocked" => {
                    // The yard answers beside the first run, with the one
                    // member that waits.
                    let crew: Vec<_> = loaded
                        .crew
                        .iter()
                        .map(|member| (member.name.as_str(), crate::model::state_of(member)))
                        .collect();
                    assert_eq!(crew, [("yardmaster", "blocked")], "{state}");
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert!(loaded.flows.depots.is_empty(), "{state}");
                }
                "frame" | "decide" | "decide-blocked" => {
                    let waits = crate::model::state_of(&loaded.crew[0]) == "blocked";
                    assert_eq!(waits, *state == "decide-blocked", "{state}");
                    assert_eq!(loaded.asks.open.len(), 5, "{state}");
                    let run = loaded.asks.open[0].run.as_ref().unwrap();
                    assert_eq!(
                        run.line().as_str(),
                        "yardr land footplate-q2rd --onto main",
                        "{state}"
                    );
                    let bead = yard.client().bead("footplate-q2rd").unwrap();
                    assert_eq!(bead.asks.len(), 2, "{state}");
                    assert!(bead.asks[0].run.is_some(), "{state}");
                    assert_eq!(bead.asks[1].options.len(), 3, "{state}");
                    assert_eq!(bead.notes.len(), 3, "{state}");
                    assert_eq!(bead.notes[1].files.len(), 1, "{state}");
                    assert_eq!(bead.notes[1].files[0].hash, IMAGE_HASH, "{state}");
                    for (id, asks) in [("yardr-m4kt", 2), ("plantime-7wq3", 1)] {
                        let bead = yard.client().bead(id).unwrap();
                        assert_eq!(bead.asks.len(), asks, "{state} {id}");
                    }
                    // The decide state serves the open bead's flow for its
                    // head's stage dots: five stages with the bead at
                    // decide, the second. The frame state serves none.
                    if *state != "frame" {
                        let stages = &loaded.flows.depots[0].flows[0].stages;
                        let names: Vec<&str> = stages.iter().map(|s| s.stage.as_str()).collect();
                        assert_eq!(
                            names,
                            ["new", "decide", "review", "review-security", "approved"],
                            "{state}"
                        );
                        assert_eq!(stages[1].beads.len(), 1, "{state}");
                        assert_eq!(stages[1].beads[0].bead, "footplate-q2rd", "{state}");
                    } else {
                        // The frame state serves the shared flows alone,
                        // where the open bead stands in no stage: its head
                        // names the stage alone.
                        let holds = loaded.flows.depots.iter().any(|depot| {
                            depot.flows.iter().any(|flow| {
                                flow.stages.iter().any(|stage| {
                                    stage.beads.iter().any(|b| b.bead == "footplate-q2rd")
                                })
                            })
                        });
                        assert!(!holds, "{state}");
                    }
                }
                "teammates" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let run = loaded.asks.open[0].run.as_ref().unwrap();
                    assert_eq!(
                        run.line().as_str(),
                        "yardr user invite eve --email eve@example.net",
                        "{state}"
                    );
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert!(bead.asks[0].run.is_some(), "{state}");
                }
                "weighty" => {
                    // The weighty run ask beside the routine one: the
                    // first carries its classes, the second none.
                    assert_eq!(loaded.asks.open.len(), 2, "{state}");
                    assert!(loaded.asks.open[0].run.is_some(), "{state}");
                    assert_eq!(loaded.asks.open[0].weight.len(), 1, "{state}");
                    assert_eq!(loaded.asks.open[0].weight[0].class, "trust", "{state}");
                    assert!(loaded.asks.open[1].run.is_some(), "{state}");
                    assert!(loaded.asks.open[1].weight.is_empty(), "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 2, "{state}");
                }
                "weighty-mapping" => {
                    // The weighty mapping ask beside the routine one: the
                    // first maps a sender and carries its class, the second
                    // neither.
                    assert_eq!(loaded.asks.open.len(), 2, "{state}");
                    assert!(loaded.asks.open[0].identity.is_some(), "{state}");
                    assert_eq!(loaded.asks.open[0].weight.len(), 1, "{state}");
                    assert_eq!(loaded.asks.open[0].weight[0].class, "as-user", "{state}");
                    assert!(loaded.asks.open[1].identity.is_none(), "{state}");
                    assert!(loaded.asks.open[1].weight.is_empty(), "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 2, "{state}");
                    assert!(bead.asks[0].identity.is_some(), "{state}");
                    assert_eq!(bead.asks[0].options.len(), 4, "{state}");
                    assert!(bead.asks[1].identity.is_none(), "{state}");
                }
                "code-card" | "code-card-address" => {
                    // The code card that shows a code or a link's address,
                    // which the yard serves to the card it is of, as jo.
                    let shown = match *state {
                        "code-card" => SHOT_CODE,
                        _ => SHOT_ADDRESS,
                    };
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    assert!(loaded.asks.open[0].shows_code, "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert_eq!(bead.asks[0].options.len(), 1, "{state}");
                    assert_eq!(bead.asks[0].options[0].label, "Done", "{state}");
                    assert_eq!(
                        yard.client().login_code("bead-s", 7, "jo").unwrap(),
                        shown,
                        "{state}"
                    );
                }
                "held-message" => {
                    // The mapping card that holds one mail, and the mail
                    // the yard serves for it to jo alone.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let held = loaded.asks.open[0].identity.as_ref().unwrap().held;
                    assert_eq!(held, 1, "{state}");
                    let bodies = yard
                        .client()
                        .identity_held_payloads("bead-s", 7, "jo")
                        .unwrap();
                    assert_eq!(bodies, [held_mail()], "{state}");
                    assert!(
                        yard.client()
                            .identity_held_payloads("bead-s", 7, "ada")
                            .is_err(),
                        "{state}"
                    );
                    let read = crate::model::message(bodies[0].as_bytes());
                    assert_eq!(read.heads[0].1, "Ada Okoye <ada@example.net>", "{state}");
                }
                "delivered-message" | "hook-message" => {
                    // The mail the yard stored when the card was answered,
                    // or told of by its notice, served whole by its seq.
                    let seq = if *state == "hook-message" { 25 } else { 141 };
                    let stored = yard.client().hook_payload(seq).unwrap();
                    assert_eq!(stored, held_mail().as_bytes(), "{state}");
                    if *state == "delivered-message" {
                        assert!(loaded.asks.open.is_empty(), "{state}");
                        let decided = loaded.asks.decided.as_deref().unwrap();
                        assert_eq!(decided[0].delivered, [141], "{state}");
                        assert_eq!(decided[0].option_label, "Let in, once", "{state}");
                    } else {
                        assert!(
                            loaded.notifications.iter().any(|n| n.kind == "hook"),
                            "{state}"
                        );
                    }
                }
                "weighty-trojan" => {
                    // The weighty run ask beside the routine one: the
                    // first carries its class with the Trojan name raw,
                    // as the yard stored it, which the card reads as
                    // letters; the second carries none.
                    assert_eq!(loaded.asks.open.len(), 2, "{state}");
                    assert!(loaded.asks.open[0].run.is_some(), "{state}");
                    assert_eq!(loaded.asks.open[0].weight.len(), 1, "{state}");
                    let weight = &loaded.asks.open[0].weight[0];
                    assert_eq!(weight.class, "code", "{state}");
                    assert!(weight.line.contains('\u{202e}'), "{state}");
                    assert_eq!(
                        crate::model::weight_line(&weight.class, &weight.line),
                        "WEIGHTY · code: the first install of line trojan into depot north makes roles/07.md[31m x.md",
                        "{state}"
                    );
                    assert!(loaded.asks.open[1].run.is_some(), "{state}");
                    assert!(loaded.asks.open[1].weight.is_empty(), "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 2, "{state}");
                }
                "pair-ask" => {
                    // The pairing run ask: its command, and its trust
                    // class.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let run = loaded.asks.open[0].run.as_ref().unwrap();
                    assert_eq!(
                        run.line().as_str(),
                        "yardr user device pair jo watch",
                        "{state}"
                    );
                    assert_eq!(loaded.asks.open[0].weight.len(), 1, "{state}");
                    assert_eq!(loaded.asks.open[0].weight[0].class, "trust", "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert!(bead.asks[0].run.is_some(), "{state}");
                }
                "pair-qr" | "pair-ended" => {
                    // The pairing ask decided, with what its approval
                    // ran: the screen stands on it.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert_eq!(history(&loaded).len(), 1, "{state}");
                    assert!(history(&loaded)[0].run.is_some(), "{state}");
                    assert!(history(&loaded)[0].ran.is_some(), "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert!(bead.asks[0].run.is_some(), "{state}");
                }
                "secret" | "secret-shown" | "secret-refused" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    // The card is drawn from the queue's secret, which
                    // carries the yard's four lines of what it reaches.
                    let secret = loaded.asks.open[0]
                        .secret
                        .as_ref()
                        .unwrap_or_else(|| panic!("{state}: no secret"));
                    assert_eq!(secret.reach.len(), 4, "{state}");
                    assert!(secret.reach[0].starts_with("lands in: "), "{state}");
                    assert_eq!(
                        loaded.asks.open[0].concealed,
                        *state != "secret-shown",
                        "{state}"
                    );
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert!(bead.asks[0].secret.is_some(), "{state}");
                    assert_eq!(bead.asks[0].concealed, *state != "secret-shown", "{state}");
                }
                "secret-harness" | "secret-harness-empty" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    // The card is drawn from the queue's secret, which
                    // names the harness and carries no reach: its words of
                    // where the value goes stand directly under its line.
                    let secret = loaded.asks.open[0]
                        .secret
                        .as_ref()
                        .unwrap_or_else(|| panic!("{state}: no secret"));
                    assert_eq!(secret.harness, "claude", "{state}");
                    assert!(secret.login.is_empty(), "{state}");
                    assert!(secret.reach.is_empty(), "{state}");
                    // The empty field says what it takes from the same
                    // secret: the name, and the harness it is the key of,
                    // with no source to name. That sentence is pinned in
                    // window.rs, where the window draws it.
                    assert_eq!(secret.env, ["ANTHROPIC_API_KEY"], "{state}");
                    assert!(secret.source.is_empty(), "{state}");
                    assert!(loaded.asks.open[0].concealed, "{state}");
                    let bead = yard.client().bead("bead-s").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert!(bead.asks[0].secret.is_some(), "{state}");
                }
                "page" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let bead = yard.client().bead("bead-a").unwrap();
                    assert_eq!(bead.notes.len(), 1, "{state}");
                    assert_eq!(bead.notes[0].files.len(), 3, "{state}");
                    assert!(crate::model::is_page(&bead.notes[0].files[0]), "{state}");
                    assert!(crate::model::is_image(&bead.notes[0].files[1]), "{state}");
                    // The third row is a file, named; the yard holds the
                    // image, and the page and the file are named only.
                    assert!(!crate::model::is_page(&bead.notes[0].files[2]), "{state}");
                    assert!(!crate::model::is_image(&bead.notes[0].files[2]), "{state}");
                    assert_eq!(bead.notes[0].files[2].name, "figures.pdf", "{state}");
                    let image = yard.client().blob(IMAGE_HASH).unwrap().unwrap();
                    assert_eq!(image.len(), IMAGE.len(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 1, "{state}");
                    assert_eq!(letters[0].files.len(), 1, "{state}");
                    assert!(crate::model::is_page(&letters[0].files[0]), "{state}");
                }
                "page-unset" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let bead = yard.client().bead("bead-a").unwrap();
                    assert_eq!(bead.notes.len(), 1, "{state}");
                    assert_eq!(bead.notes[0].files.len(), 3, "{state}");
                    assert!(crate::model::is_page(&bead.notes[0].files[0]), "{state}");
                    assert!(crate::model::is_film(&bead.notes[0].files[1]), "{state}");
                    assert!(!crate::model::is_page(&bead.notes[0].files[2]), "{state}");
                    assert!(!crate::model::is_image(&bead.notes[0].files[2]), "{state}");
                    assert!(!crate::model::is_film(&bead.notes[0].files[2]), "{state}");
                    assert_eq!(bead.notes[0].files[2].name, "figures.pdf", "{state}");
                }
                "page-unset-many" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let bead = yard.client().bead("bead-a").unwrap();
                    assert_eq!(bead.notes.len(), 1, "{state}");
                    assert_eq!(bead.notes[0].files.len(), 4, "{state}");
                    assert!(crate::model::is_page(&bead.notes[0].files[0]), "{state}");
                    assert!(crate::model::is_page(&bead.notes[0].files[1]), "{state}");
                    assert!(crate::model::is_page(&bead.notes[0].files[2]), "{state}");
                    // The fourth row is a file, named; the pages and the
                    // file are named only.
                    assert!(!crate::model::is_page(&bead.notes[0].files[3]), "{state}");
                    assert!(!crate::model::is_image(&bead.notes[0].files[3]), "{state}");
                    assert_eq!(bead.notes[0].files[3].name, "figures.pdf", "{state}");
                }
                "thread" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    // Eight mails from alternating senders: the newest
                    // holds the whole-text Markdown sample, above the one
                    // with the image the yard holds.
                    let image = yard.client().blob(IMAGE_HASH).unwrap().unwrap();
                    assert_eq!(image.len(), IMAGE.len(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 8, "{state}");
                    assert_eq!(letters[1].from, "jo", "{state}");
                    assert_eq!(letters[6].files.len(), 1, "{state}");
                    assert!(crate::model::is_image(&letters[6].files[0]), "{state}");
                    assert!(
                        letters[7].text.contains("| Yard | Waiting | Working |"),
                        "{state}"
                    );
                    assert!(
                        letters[7].text.contains("> Hold the autumn timetable"),
                        "{state}"
                    );
                    assert!(
                        letters[7]
                            .text
                            .contains("[release page](https://yardr.dev/releases)"),
                        "{state}"
                    );
                    assert!(letters[7].text.ends_with("\n---"), "{state}");
                }
                "column" | "column-hover" | "column-copy" | "column-top" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    // Twelve mails over three days, grouped by sender,
                    // with a call link, a calendar link, a correction and
                    // a code block of one line last.
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 12, "{state}");
                    assert!(letters[2].text.contains("teams.microsoft.com"), "{state}");
                    assert!(letters[6].text.contains("calendar.google.com"), "{state}");
                    assert!(letters[4].text.starts_with("correction"), "{state}");
                    assert_eq!(
                        letters[11].text, "```\nyardr review -g box-approvers\n```",
                        "{state}"
                    );
                }
                "older-unread" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    // Ninety of the yardmaster's mails are unread, and
                    // three of the assembly's. The newest page the window
                    // asks for stops short of the oldest of the
                    // yardmaster's, which stands on the page before: what
                    // opening the conversation reads back to.
                    let unread_of = |name: &str| -> Vec<u64> {
                        let from = loaded.unread.iter().filter(|l| l.from == name);
                        from.map(|l| l.seq).collect()
                    };
                    let yardmaster = unread_of("yardmaster");
                    assert_eq!(yardmaster.len(), 90, "{state}");
                    assert_eq!(unread_of("assembly").len(), 3, "{state}");
                    let oldest = *yardmaster.iter().min().unwrap();
                    let client = yard.client();
                    let page = crate::model::PAGE;
                    let newest = client
                        .conversation_page("jo", "yardmaster", page, 0)
                        .unwrap();
                    assert!(newest.more, "{state}");
                    let first = newest.letters[0].seq;
                    assert!(oldest < first, "{state}");
                    let before = client
                        .conversation_page("jo", "yardmaster", page, first)
                        .unwrap();
                    assert!(before.letters.iter().any(|l| l.seq == oldest), "{state}");
                    // The assembly's row holds its three, for a click.
                    let assembly = client.conversation("jo", "assembly", 0).unwrap();
                    assert_eq!(assembly.len(), 3, "{state}");
                }
                "mail-files" => {
                    // Two named files, the second's name 60 letters long.
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 1, "{state}");
                    let names: Vec<usize> = letters[0].files.iter().map(|f| f.name.len()).collect();
                    assert_eq!(names, [19, 60], "{state}");
                }
                "mail" | "image" | "image-menu" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    // The mail carries the page and the image; the yard
                    // holds the image, and the page is named only.
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 1, "{state}");
                    assert!(crate::model::is_page(&letters[0].files[0]), "{state}");
                    let image = yard.client().blob(IMAGE_HASH).unwrap().unwrap();
                    assert_eq!(image.len(), IMAGE.len(), "{state}");
                    assert_eq!(letters[0].files.len(), 2, "{state}");
                    assert!(!crate::model::is_page(&letters[0].files[1]), "{state}");
                }
                "reactions" | "reactions-hover" | "reactions-zoom" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    // Four mails, the first with one reaction and the
                    // second with both parties', the third with none and
                    // the fourth with one.
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 4, "{state}");
                    assert_eq!(letters[0].reactions.len(), 1, "{state}");
                    assert_eq!(letters[1].reactions.len(), 2, "{state}");
                    assert!(letters[2].reactions.is_empty(), "{state}");
                    assert_eq!(letters[3].reactions.len(), 1, "{state}");
                }
                "letters"
                | "letters-working"
                | "letters-working-cut"
                | "letters-blocked"
                | "letters-pictures"
                | "letters-picture-failed"
                | "letters-sent" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let status = &loaded.crew[1].status;
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    if *state == "letters-pictures" {
                        // One picture, three and seven, which the yard holds.
                        let files: Vec<usize> = letters.iter().map(|l| l.files.len()).collect();
                        assert_eq!(files, [1, 3, 7], "{state}");
                        for file in letters.iter().flat_map(|l| &l.files) {
                            let bytes = yard.client().blob(&file.hash).unwrap().unwrap();
                            assert_eq!(bytes.len() as u64, file.bytes, "{state}");
                        }
                    } else if *state == "letters-picture-failed" {
                        assert_eq!(letters[0].files.len(), 1, "{state}");
                        assert_eq!(letters[1].files.len(), 3, "{state}");
                        assert_eq!(letters[2].files.len(), 7, "{state}");
                        let missing = format!("{:02x}", 6).repeat(32);
                        assert!(
                            yard.client().blob(&missing).unwrap().is_none(),
                            "{state}: failed picture has bytes"
                        );
                    } else {
                        // A long letter of jo's and a short one.
                        assert_eq!(letters.len(), 4, "{state}");
                        assert!(letters[1].text.len() > 200, "{state}");
                        assert_eq!(letters[3].text, "Thanks", "{state}");
                    }
                    let says = match *state {
                        "letters-working" | "letters-working-cut" => "working",
                        "letters-blocked" => "blocked",
                        _ => "idle",
                    };
                    assert_eq!(status, says, "{state}");
                    let act = yard.client().session_action("yardmaster").unwrap();
                    assert!(act.text.len() <= 120, "{state}");
                    if *state == "letters-working-cut" {
                        assert_eq!(act.text.len(), 120, "{state}");
                    }
                }
                "reply" | "replying" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    // Five mails: the yardmaster's two, jo's answer to the
                    // first, the yardmaster's to that, and a last that
                    // answers none.
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    let answered: Vec<u64> = letters.iter().map(|l| l.answered).collect();
                    assert_eq!(answered, [0, 0, 12, 14, 0], "{state}");
                }
                "notice" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    // The yardmaster's six mails, and the flows view that
                    // did not answer, as the notice the window says.
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 6, "{state}");
                    assert!(
                        loaded.flows_notice.as_deref().is_some_and(|notice| {
                            notice.starts_with(
                                "the flows could not be read: the yard does not answer (",
                            )
                        }),
                        "{state}: {:?}",
                        loaded.flows_notice
                    );
                    assert_eq!(loaded.arrivals_notice, None, "{state}");
                }
                "drawer" => {
                    // The two mails, the first naming the bead the
                    // drawer shows, which is read whole for it.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 2, "{state}");
                    assert!(letters[0].text.contains("yd-zulu"), "{state}");
                    let bead = yard.client().bead("yd-zulu").unwrap();
                    assert_eq!(bead.title, "Zulu's late turn", "{state}");
                    // Its newest note's picture, which the yard holds.
                    assert_eq!(bead.notes[1].files[0].hash, IMAGE_HASH, "{state}");
                    let image = yard.client().blob(IMAGE_HASH).unwrap().unwrap();
                    assert_eq!(image, IMAGE, "{state}");
                }
                "refs" | "refs-default" => {
                    // The run ask the first mail names, and the two bead
                    // ids the mails name: the ask's own, and yd-zulu's
                    // from the board.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    assert_eq!(loaded.asks.open[0].ask, 6926, "{state}");
                    assert_eq!(loaded.asks.open[0].bead, "yardr-e9f0", "{state}");
                    assert!(loaded.asks.open[0].run.is_some(), "{state}");
                    assert_eq!(
                        loaded.asks.open[0].default.is_empty(),
                        *state == "refs",
                        "{state}"
                    );
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 3, "{state}");
                    assert!(letters[0].text.contains("ask 6926"), "{state}");
                    assert!(letters[1].text.contains("yd-zulu"), "{state}");
                    assert!(letters[2].text.contains("yardr-e9f0"), "{state}");
                }
                "inline-ask-run"
                | "inline-ask-weighty"
                | "inline-ask-put"
                | "inline-ask-plain"
                | "inline-ask-pictures"
                | "inline-ask-several"
                | "inline-ask-answered"
                | "inline-ask-folded"
                | "inline-ask-words"
                | "decide-words" => {
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert!(!letters.is_empty(), "{state}");
                    if *state == "inline-ask-answered" {
                        assert!(loaded.asks.open.is_empty(), "{state}");
                        assert_eq!(history(&loaded).len(), 3, "{state}");
                    } else {
                        assert_eq!(loaded.asks.open.len(), 1, "{state}");
                        let bead = yard.client().bead(&loaded.asks.open[0].bead).unwrap();
                        match *state {
                            "inline-ask-run" => assert!(bead.asks[0].run.is_some()),
                            "inline-ask-weighty" => {
                                assert!(!bead.asks[0].weight.is_empty());
                                assert_eq!(bead.asks[0].follows.len(), 1);
                            }
                            "inline-ask-put" => {
                                assert!(letters.iter().all(|l| !l.text.contains("ask")))
                            }
                            "inline-ask-words" | "decide-words" => {
                                assert!(bead.asks[0].options[0].note_required, "{state}");
                                assert!(!bead.asks[0].options[1].note_required, "{state}");
                            }
                            _ => assert!(!bead.asks[0].options.is_empty(), "{state}"),
                        }
                    }
                }
                "undelivered" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let letters = yard.client().conversation("jo", "clerk@north", 0).unwrap();
                    assert_eq!(letters.len(), 2, "{state}");
                    assert_eq!(letters[1].delivery, "failed", "{state}");
                    // The failed message and the telling of it cross past
                    // the head, as the stream tells of them.
                    let mut events = yard
                        .client()
                        .events(20, crate::session::WATCH.quiet)
                        .unwrap();
                    let failed = events.next().unwrap().unwrap();
                    assert_eq!(failed.text("peer"), "north", "{state}");
                    assert_eq!(failed.text("id"), "m1", "{state}");
                    let telling = events.next().unwrap().unwrap();
                    assert_eq!(telling.text("undelivered"), "m1", "{state}");
                    assert_eq!(telling.number("limit"), 30, "{state}");
                    assert!(!telling.text("until").is_empty(), "{state}");
                }
                "waiting" | "waiting-end" | "lines-waiting" | "lines-waiting-end"
                | "lines-panel" | "lines-panel-moving" | "lines-panel-turn"
                | "lines-departures" | "lines-siding" => {
                    // One open ask, and three beads parked for jo's move,
                    // the longest waiting first, with the moves the yard
                    // offers each: the first open on its card, where the
                    // flow places it, and the last one's closing the bead.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    assert!(!loaded.waiting_too_old, "{state}");
                    let parked: Vec<&str> = loaded.parked.iter().map(|p| p.bead.as_str()).collect();
                    assert_eq!(
                        parked,
                        ["plantime-4f2a", "plantime-9c1e", "plantime-d3a7"],
                        "{state}"
                    );
                    assert_eq!(loaded.parked[0].actions.len(), 2, "{state}");
                    assert!(loaded.parked[0].actions[1].note_required, "{state}");
                    assert!(loaded.parked[2].actions[0].terminal, "{state}");
                    let bead = yard.client().bead("plantime-4f2a").unwrap();
                    assert_eq!(bead.stage, "ready", "{state}");
                    assert_eq!(bead.notes.len(), 1, "{state}");
                    assert_eq!(loaded.flows.depots[0].flows[0].stages.len(), 6, "{state}");
                    // The siding's head says its fold: `1 of 4 to fold`.
                    assert_eq!(
                        loaded.flows.depots[0].flows[0].stages[3].fold,
                        Some(4),
                        "{state}"
                    );
                    // The panel and departures shots draw their own board
                    // over the shared one: the three parked beads, in the
                    // same order.
                    // The panel shots' fares flow holds the worked bead
                    // and the held one, apart from the parked beads.
                    if panel_shot(state) {
                        let fares = &loaded.flows.depots[0].flows[1];
                        let beads: Vec<(&str, bool, &str)> = fares.stages[0]
                            .beads
                            .iter()
                            .map(|b| (b.bead.as_str(), b.working, b.remark.as_str()))
                            .collect();
                        assert_eq!(
                            beads,
                            [
                                ("plantime-b81c", true, ""),
                                ("plantime-c40e", false, "held by jo")
                            ],
                            "{state}"
                        );
                    }
                    if panel_shot(state) || *state == "lines-departures" {
                        let rows: Vec<&str> = loaded
                            .arrivals
                            .rows
                            .iter()
                            .map(|row| row.bead.as_str())
                            .collect();
                        assert_eq!(
                            rows,
                            ["plantime-4f2a", "plantime-9c1e", "plantime-d3a7"],
                            "{state}"
                        );
                    }
                }
                "waiting-many" | "waiting-many-open" => {
                    // No ask, and one bead parked for jo's move, served ten
                    // plain moves as a flow-less bead is: the card folds
                    // them behind the one control until it is unfolded.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert!(!loaded.waiting_too_old, "{state}");
                    assert_eq!(loaded.parked.len(), 1, "{state}");
                    let row = &loaded.parked[0];
                    assert_eq!(row.bead, "lead-5gvp", "{state}");
                    assert!(row.depot.is_empty(), "{state}");
                    assert_eq!(row.actions.len(), 10, "{state}");
                    assert!(crate::model::moves_fold(&row.actions), "{state}");
                    let bead = yard.client().bead("lead-5gvp").unwrap();
                    assert_eq!(bead.stage, "backlog", "{state}");
                    assert_eq!(bead.notes.len(), 1, "{state}");
                }
                "old-waiting" => {
                    // The same yard, its yardr refusing the call by name as
                    // one from before the call was a stable one does, with
                    // its own sentence and not no such method: no beads
                    // parked, no notice, and the call too old, so that
                    // Decide says so in the section's place.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    assert!(loaded.waiting_too_old, "{state}");
                    assert!(loaded.parked.is_empty(), "{state}");
                    assert_eq!(loaded.parked_notice, None, "{state}");
                    let refused = yard.client().waiting("jo").unwrap_err();
                    assert!(
                        refused
                            .to_string()
                            .starts_with("arguments: Waiting takes them as a JSON array"),
                        "{state}: {refused}"
                    );
                    assert!(crate::model::waiting_too_old(&refused), "{state}");
                    // The words the window then draws are the model's, with
                    // none of the yard's.
                    let (model, _) = crate::model::Model::new(
                        loaded.clone(),
                        crate::model::Mode::Decisions,
                        None,
                    );
                    assert!(model.waiting_too_old(), "{state}");
                    assert!(
                        crate::model::WAITING_TOO_OLD.contains("older than the beads-to-move view"),
                        "{state}"
                    );
                }
                "lines-help" => {
                    // The same yard from before the call: no beads parked
                    // and the call too old, with the bead in a stage of
                    // people that no session works, so that its details
                    // say who moves the stage.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    assert!(loaded.waiting_too_old, "{state}");
                    assert!(loaded.parked.is_empty(), "{state}");
                    let stage = &loaded.flows.depots[0].flows[0].stages[2];
                    assert_eq!(
                        (stage.stage.as_str(), stage.human),
                        ("ready", true),
                        "{state}"
                    );
                    assert!(!stage.beads[0].working, "{state}");
                    assert_eq!(stage.beads[0].bead, "plantime-4f2a", "{state}");
                }
                "lines-first-stage" => {
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert!(loaded.parked.is_empty(), "{state}");
                    assert!(!loaded.waiting_too_old, "{state}");
                    let bead = yard.client().bead("plantime-2b09").unwrap();
                    assert_eq!(bead.stage, "triage", "{state}");
                    let moves = yard
                        .client()
                        .bead_moves("plantime-2b09", "jo")
                        .unwrap()
                        .unwrap();
                    assert_eq!(moves.actions.len(), 2, "{state}");
                    assert_eq!(moves.actions[0].outcome, "accepted", "{state}");
                }
                "lines-asked" => {
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    assert_eq!(loaded.asks.open[0].bead, "plantime-4f2a", "{state}");
                    assert_eq!(loaded.asks.open[0].ask, 7, "{state}");
                    assert!(loaded.parked.is_empty(), "{state}");
                    assert_eq!(
                        yard.client().bead_moves("plantime-4f2a", "jo").unwrap(),
                        None,
                        "{state}"
                    );
                }
                "decisions" | "decisions-filtered" | "decisions-more" => {
                    // One open ask with four options on its card.
                    assert_eq!(loaded.asks.open.len(), 1, "{state}");
                    let bead = yard.client().bead("bead-a").unwrap();
                    assert_eq!(bead.asks.len(), 1, "{state}");
                    assert_eq!(bead.asks[0].options.len(), 4, "{state}");
                    assert_eq!(bead.asks[0].recommend, 1, "{state}");
                    // Three outcomes asked today, then yesterday's folded
                    // run of four, newest first.
                    let asked: Vec<u64> = history(&loaded).iter().map(|ask| ask.ask).collect();
                    assert_eq!(
                        &asked[..10],
                        &[101, 102, 103, 107, 106, 105, 104, 108, 109, 110],
                        "{state}"
                    );
                    assert_eq!(
                        history(&loaded)[0].question,
                        "Let me edit Google Docs in place",
                        "{state}"
                    );
                    // The history the window draws from it: a Today and a
                    // Yesterday first, with the run folded to one row.
                    let (model, _) = crate::model::Model::new(
                        loaded.clone(),
                        crate::model::Mode::Decisions,
                        None,
                    );
                    let groups = model.decided_groups(&Local::now());
                    assert_eq!(groups[0].day, "Today", "{state}");
                    assert_eq!(groups[1].day, "Yesterday", "{state}");
                    assert!(groups.len() > 2, "{state}");
                    let yesterday = &groups[1].rows[0];
                    match yesterday {
                        crate::model::DecidedEntry::Fold(fold) => {
                            assert_eq!(fold.ask, 107, "{state}");
                            assert_eq!(fold.rows.len(), 4, "{state}");
                        }
                        entry => panic!("the run folds: {entry:?}"),
                    }
                    // A history of more than a page: it draws the first
                    // page, and the rest is left for the more row.
                    assert_eq!(
                        model.decided_left(),
                        156 - crate::model::DECIDED_PAGE,
                        "{state}"
                    );
                }
                "old-lines" => {
                    // The yard serves neither Lines call, as one from
                    // before the Lines view: both halves read as empty,
                    // with no notice, and too old instead. Nor the grants
                    // call, as one from before that view too.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 6, "{state}");
                    assert!(loaded.arrivals.rows.is_empty(), "{state}");
                    assert_eq!(loaded.arrivals_notice, None, "{state}");
                    assert!(loaded.arrivals_too_old, "{state}");
                    assert_eq!(loaded.flows.travelling, 0, "{state}");
                    assert!(loaded.flows.depots.is_empty(), "{state}");
                    assert_eq!(loaded.flows_notice, None, "{state}");
                    assert!(loaded.flows_too_old, "{state}");
                    assert!(loaded.grants.is_empty(), "{state}");
                    assert!(loaded.grants_too_old, "{state}");
                }
                "delivery" => {
                    // Two notices, the second a hook delivery whose files
                    // the yard answers: the photo it holds, and a document
                    // it did not take. No asks, so the window opens on the
                    // yard row alone.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert_eq!(loaded.notifications.len(), 2, "{state}");
                    assert_eq!(loaded.notifications[0].kind, "created", "{state}");
                    assert_eq!(loaded.notifications[1].kind, "hook", "{state}");
                    let files = yard
                        .client()
                        .delivery_files(loaded.notifications[1].seq)
                        .unwrap();
                    assert_eq!(files.len(), 2, "{state}");
                    assert!(crate::model::is_image(&files[0]), "{state}");
                    assert!(files[0].not_taken.is_empty(), "{state}");
                    assert!(files[1].hash.is_empty(), "{state}");
                    assert!(
                        files[1].not_taken.contains("over the yard's limit"),
                        "{state}"
                    );
                    let image = yard.client().blob(&files[0].hash).unwrap().unwrap();
                    assert_eq!(image.len(), IMAGE.len(), "{state}");
                }
                "teammates-list" | "teammates-invite" => {
                    // The teammates the view opens on: jo's own operator
                    // row with a paired laptop, hal waiting, and sam
                    // paired with a tablet and a spare never used. No
                    // asks, so decisions opens on the teammates.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert_eq!(loaded.operator, "jo", "{state}");
                    assert_eq!(loaded.teammates.len(), 3, "{state}");
                    assert_eq!(loaded.teammates[0].name, "jo", "{state}");
                    assert_eq!(loaded.teammates[0].role, "operator", "{state}");
                    assert_eq!(loaded.teammates[1].name, "hal", "{state}");
                    assert!(loaded.teammates[1].devices.is_empty(), "{state}");
                    assert_eq!(loaded.teammates[2].name, "sam", "{state}");
                    assert_eq!(loaded.teammates[2].devices.len(), 2, "{state}");
                    assert_eq!(loaded.teammates[2].devices[0].name, "tablet", "{state}");
                    assert!(
                        loaded.teammates[2].devices[1].last_used.is_empty(),
                        "{state}"
                    );
                    assert_eq!(loaded.teammates_notice, None, "{state}");
                    assert!(!loaded.teammates_too_old, "{state}");
                }
                "grants" => {
                    // The grants the view opens on: a read, an update as a
                    // user, one whose history was not kept, and two named
                    // calls with their kinds. No asks, so decisions opens
                    // on the grants.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert_eq!(loaded.operator, "jo", "{state}");
                    assert_eq!(loaded.grants.len(), 4, "{state}");
                    assert_eq!(loaded.grants[0].source, "google-mail", "{state}");
                    assert_eq!(loaded.grants[0].calls, ["read"], "{state}");
                    assert_eq!(loaded.grants[1].as_user, "ada", "{state}");
                    assert_eq!(loaded.grants[1].calls, ["send"], "{state}");
                    assert!(loaded.grants[2].given.is_empty(), "{state}");
                    assert_eq!(loaded.grants[3].source, "crm", "{state}");
                    assert_eq!(loaded.grants[3].kinds["customer"], "read", "{state}");
                    assert_eq!(loaded.grants[3].kinds["note"], "update", "{state}");
                    assert_eq!(loaded.grants_notice, None, "{state}");
                    assert!(!loaded.grants_too_old, "{state}");
                }
                "pairing" => {
                    // The pairing the pane opens on: jo's iphone with its
                    // code, expiry and QR string. No asks, so decisions
                    // opens on the pairing.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert_eq!(loaded.operator, "jo", "{state}");
                    let pairing = loaded.pairing.as_ref().unwrap();
                    assert_eq!(pairing.device, "iphone", "{state}");
                    assert_eq!(pairing.code, "K7QM-2XPD", "{state}");
                    assert_eq!(
                        pairing.qr.as_deref(),
                        Some("https://edge.example.com#K7QM-2XPD#jo/demo"),
                        "{state}"
                    );
                    assert_eq!(loaded.pairing_notice, None, "{state}");
                    assert!(!loaded.pairing_too_old, "{state}");
                }
                "phone" | "edge-connect" => {
                    // The pane is offered where a phone can be paired.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    assert_eq!(loaded.operator, "jo", "{state}");
                    assert!(loaded.near, "{state}");
                }
                "screen" => {
                    // The captured pane the window opens with: the call
                    // answers it, and it parses into styled lines.
                    let screen = yard.client().session_screen(SCREEN_OPEN).unwrap();
                    assert!(!screen.screen.is_empty(), "{state}");
                    let parsed = crate::ansi::parse(&screen.screen);
                    assert_eq!(parsed.lines.len(), 51, "{state}");
                    assert!(parsed.width > 0, "{state}");
                }
                "screen-live" | "screen-typing" | "screen-typing-refused" => {
                    // The same pane streamed: the frame it opens with draws
                    // as many lines as the read of it.
                    let mut lines = yard.client().screen_stream(SCREEN_OPEN).unwrap();
                    let first = lines.next().unwrap().unwrap();
                    let mut grid = crate::grid::Grid::default();
                    grid.full(first.cols, first.rows, &first.frame().unwrap());
                    assert_eq!(grid.screen().lines.len(), 51, "{state}");
                    assert!(first.program.is_some(), "{state}");
                }
                "screen-hosted" => {
                    // The yardmaster's six mails, as the window opens
                    // them past the edge: through it the state offers the
                    // screen, and the yard, one from before the screen
                    // came down the link, refuses the read the shot
                    // opens in the words that say it is read on its
                    // machine.
                    assert!(loaded.asks.open.is_empty(), "{state}");
                    let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
                    assert_eq!(letters.len(), 6, "{state}");
                    assert_eq!(letters[1].from, "jo", "{state}");
                    let south = Yard::start_tcp();
                    populate(&south, state);
                    let edge = Router::start(&south, crate::fake::SESSION);
                    let hosted = session::load(
                        &edge.client_with(crate::fake::TOKEN, crate::fake::SESSION),
                        "shot",
                    )
                    .unwrap();
                    assert_eq!(hosted.me, "jo", "{state}");
                    assert!(!hosted.screen_on_the_yard, "{state}");
                    let Err(err) = edge
                        .client_with(crate::fake::TOKEN, crate::fake::SESSION)
                        .session_screen(SCREEN_OPEN)
                    else {
                        panic!("{state}: the screen was read");
                    };
                    assert!(
                        matches!(&err, crate::api::Error::Refused { message, .. } if message == SCREEN_OVER_THE_LINK),
                        "{state}: {err:?}"
                    );
                    assert!(crate::model::screen_over_the_link(&err), "{state}");
                }
                "screen-stopped" => {
                    // The first read is the captured pane, and the next is
                    // refused for good, so the pane keeps the lines under
                    // "Not updating".
                    let screen = yard.client().session_screen(SCREEN_OPEN).unwrap();
                    assert_eq!(screen.screen, SCREEN_SHOT, "{state}");
                    let Err(err) = yard.client().session_screen(SCREEN_OPEN) else {
                        panic!("{state}: the screen was read again");
                    };
                    assert_eq!(err.to_string(), SCREEN_ENDED, "{state}");
                    assert!(!crate::model::screen_over_the_link(&err), "{state}");
                }
                "screen-wide" => {
                    // The pane the window opens with is 200 columns wide,
                    // more than the window the shots open holds (960
                    // pixels), so it scrolls sideways.
                    let screen = yard.client().session_screen(SCREEN_OPEN).unwrap();
                    let parsed = crate::ansi::parse(&screen.screen);
                    assert_eq!(parsed.lines.len(), 33, "{state}");
                    assert_eq!(parsed.width, 200, "{state}");
                }
                "screen-refused" => {
                    // The yard is asked, and refuses in its own many words:
                    // not the refusal of the link, which the pane answers
                    // with where the screen is read, so the pane stands
                    // red and the line wraps.
                    assert!(!loaded.screen_on_the_yard, "{state}");
                    let Err(err) = yard.client().session_screen(SCREEN_OPEN) else {
                        panic!("{state}: the screen was read");
                    };
                    assert!(
                        matches!(&err, crate::api::Error::Refused { message, .. } if message == SCREEN_REFUSAL),
                        "{state}: {err:?}"
                    );
                    assert!(!crate::model::screen_over_the_link(&err), "{state}");
                }
                "lines-served" | "line-stage-edit" | "line-stage-review" => {
                    // The window's read of yardr's depot: its flows
                    // named by their source, an exec stage's cmd
                    // whole, a prompt's text and a labelled yard-wide
                    // rule under the first stage's Other rules.
                    let line = yard.client().line("yardr").unwrap();
                    assert_eq!(line.depot, "yardr", "{state}");
                    // The first stage's rule serves builders, with
                    // reviewers past it: the served shot's posed mark
                    // stands under this rule for that group.
                    let route = line.flows[0].stages[0].route.as_ref().unwrap();
                    assert_eq!(route.id, "r-1", "{state}");
                    assert_eq!(route.chain[0].name, "builders", "{state}");
                    assert!(
                        crate::model::line_groups(&line)
                            .iter()
                            .any(|(name, _)| name == "reviewers"),
                        "{state}"
                    );
                    let sources: Vec<&str> =
                        line.flows.iter().map(|flow| flow.source.as_str()).collect();
                    let known = vec!["store", "pack starter", "repo@abcdef0", "repo (directory)"];
                    assert_eq!(sources, known, "{state}");
                    assert_eq!(line.flows[3].directory, "/home/jo/notes", "{state}");
                    let first = &line.flows[0].stages[0];
                    assert_eq!(first.other_routes[0].scope, "yard-wide", "{state}");
                    assert_eq!(first.other_routes[0].filters.labels, ["eyes"], "{state}");
                    assert_eq!(
                        line.flows[0].stages[1].route.as_ref().unwrap().chain[0].cmd,
                        "scripts/merge-local --fast",
                        "{state}"
                    );
                    assert_eq!(
                        first.route.as_ref().unwrap().chain[0]
                            .prompt
                            .as_ref()
                            .unwrap()
                            .text,
                        "Build the thing.\nRun the depot's test command before handing on.\n",
                        "{state}"
                    );
                    // The builders' prompt is a file the yard wrote, which
                    // a card can carry: the editor opens over it.
                    let prompt = first.route.as_ref().unwrap().chain[0]
                        .prompt
                        .as_ref()
                        .unwrap();
                    assert!(prompt.carriable, "{state}");
                    assert_eq!(prompt.digest.len(), 64, "{state}");
                    // The pack's `new` stage file is the yard's copy, saved
                    // over once: the text it replaced stands in the read, so
                    // that Restore prior text… is offered, and the digest a
                    // save would name. The repository's has a file too,
                    // which is not edited here.
                    let managed = line.flows[1].stages[0].stage_file.as_ref().unwrap();
                    assert_eq!(managed.digest.len(), 64, "{state}");
                    assert_eq!(managed.prior_digest.len(), 64, "{state}");
                    assert!(!managed.prior_text.is_empty(), "{state}");
                    assert!(
                        managed.warning.ends_with("the ## Ask section is empty"),
                        "{state}"
                    );
                    let repo = &line.flows[2];
                    assert_eq!(repo.source, "repo@abcdef0", "{state}");
                    assert_eq!(
                        repo.stages[0].stage_file.as_ref().unwrap().path,
                        ".yardr/flows/default/new.md",
                        "{state}"
                    );
                }
                _ => unreachable!("a state with no coverage: {state}"),
            }
        }
    }

    /// `SHOT_SIZE` names a size as the Linux script takes it: two positive
    /// whole numbers joined by an `x`. Anything else opens the window at its
    /// usual size.
    #[test]
    fn a_shot_s_window_size_is_two_positive_numbers_joined_by_an_x() {
        assert_eq!(size_from("1200x800"), Some((1200., 800.)));
        assert_eq!(size_from("624x360"), Some((624., 360.)));
        for none in [
            "",
            "1200",
            "x800",
            "1200x",
            "0x800",
            "1200x0",
            "1200x800x2",
            "wide",
            "-1x5",
        ] {
            assert_eq!(size_from(none), None, "{none:?}");
        }
    }

    #[test]
    fn screenshot_yards_use_private_directories_and_remove_them_on_drop() {
        let root = tempfile::tempdir().unwrap();
        let (first_socket, first) = ShotYard::start(root.path(), "plain").unwrap();
        let (second_socket, second) = ShotYard::start(root.path(), "run").unwrap();
        let first_directory = first_socket.parent().unwrap().to_path_buf();
        let second_directory = second_socket.parent().unwrap().to_path_buf();

        assert_ne!(first_directory, second_directory);
        assert_eq!(
            fs::metadata(&first_directory).unwrap().permissions().mode() & 0o077,
            0
        );
        assert_eq!(
            fs::metadata(&second_directory)
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
        assert!(first_socket.exists());
        assert!(second_socket.exists());

        drop(first);
        assert!(!first_directory.exists());
        assert!(second_socket.exists());

        drop(second);
        assert!(!second_directory.exists());
    }

    #[test]
    fn the_switcher_shot_s_held_yards_wait_two_and_one_and_twelve() {
        let adventuretime = Yard::start();
        switcher_adventuretime(&adventuretime);
        let loaded = session::load(&adventuretime.client(), "shot").unwrap();
        assert_eq!(loaded.me, "jo");
        assert_eq!(loaded.unread.len(), 2);
        assert_eq!(loaded.asks.open.len(), 1);
        let plantime = Yard::start();
        switcher_plantime(&plantime);
        let loaded = session::load(&plantime.client(), "shot").unwrap();
        assert_eq!(loaded.me, "jo");
        assert_eq!(loaded.unread.len(), 12);
        assert!(loaded.asks.open.is_empty());
    }

    /// The states that write their own settings open in the look the script
    /// asked for in `SHOT_LOOK`: the Mac's script leaves them no settings
    /// file to carry it, since they refuse one that stands.
    #[test]
    fn the_shots_that_write_their_own_settings_open_in_the_look_asked() {
        use crate::settings::Settings;
        use crate::theme::Look;

        assert_eq!(look_named("light"), Look::Light);
        assert_eq!(look_named("dark"), Look::Dark);
        assert_eq!(look_named(""), Look::Auto);
        assert_eq!(look_named("sepia"), Look::Auto);

        for look in [Look::Light, Look::Dark] {
            let away = tempfile::tempdir().unwrap();
            let file = away.path().join("settings.json");
            keep_away_settings(&file, "https://yard.example.net", look);
            let kept = Settings::read(&file);
            assert_eq!(kept.look, look, "away");
            assert_eq!(kept.opened().name, "far", "away");
            assert!(away.path().join("yard-far.token").is_file());

            // The far yard of the page-unset and edge shots: its web view
            // is unset, or the browser's address at the edge.
            for (state, view) in [("page-unset", ""), ("yard-connection-edge", EDGE_VIEW)] {
                let far = tempfile::tempdir().unwrap();
                let file = far.path().join("settings.json");
                keep_far_settings(&file, "https://yard.example.net", look, state);
                let kept = Settings::read(&file);
                assert_eq!(kept.look, look, "{state}");
                assert_eq!(kept.opened().name, "far", "{state}");
                assert_eq!(kept.yard("far").unwrap().web_view, view, "{state}");
                assert!(far.path().join("yard-far.token").is_file(), "{state}");
            }

            for state in ["signedout", "screen-hosted", "pages-edge"] {
                let hosted = tempfile::tempdir().unwrap();
                let file = hosted.path().join("settings.json");
                keep_hosted_settings(&file, "https://edge.example.net", look, state);
                let kept = Settings::read(&file);
                assert_eq!(kept.look, look, "{state}");
                assert_eq!(kept.opened().name, "south", "{state}");
                assert!(hosted.path().join("yard-south.token").is_file(), "{state}");
                assert!(
                    hosted.path().join("yard-south.session").is_file(),
                    "{state}"
                );
            }
        }
    }

    /// The shot scripts take the states served here from `STATES` and keep
    /// no list of their own: scripts/shot-states.sh reads each name of it,
    /// so that a state is refused by neither script once it is added here,
    /// as `weighty-mapping` was on the Mac while each kept a copy. A line of
    /// the list that the read does not take, a trailing comment on it for
    /// one, leaves its state out and fails this. So it is with
    /// `OWN_SETTINGS`, which the script asks by `writes_own_settings`.
    #[test]
    fn the_shot_scripts_read_the_states_served_here() {
        let read = std::process::Command::new("sh")
            .args(["-c", r#". scripts/shot-states.sh; printf '%s\n' "$states"; for state in $states; do if writes_own_settings "$state"; then echo "$state"; fi; done"#])
            .env("shot_rs", "src/shot.rs")
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("sh runs");
        assert!(
            read.status.success(),
            "{}",
            String::from_utf8_lossy(&read.stderr)
        );
        let read = String::from_utf8_lossy(&read.stdout);
        let mut lines = read.lines();
        assert_eq!(lines.next(), Some(STATES.join(" ").as_str()));
        // Those of `STATES` whose branch writes settings, which are these
        // and no others: a name the list has and `STATES` has not, or a
        // branch that writes and is not listed, fails here.
        let writes: Vec<_> = STATES
            .iter()
            .copied()
            .filter(|state| own_settings(state).is_some())
            .collect();
        assert_eq!(lines.collect::<Vec<_>>(), writes);
        assert_eq!(OWN_SETTINGS, writes);

        for (name, script) in [
            ("shot-linux.sh", include_str!("../scripts/shot-linux.sh")),
            ("shot-mac.sh", include_str!("../scripts/shot-mac.sh")),
        ] {
            assert!(
                !script.lines().any(|line| line.starts_with("states=\"")),
                "{name} keeps a list of states of its own"
            );
        }

        // What each state shows is said in docs/building.md alone, in the
        // passage that lists them: the rest of it names an `image` too.
        let doc = include_str!("../docs/building.md");
        let (_, said) = doc.split_once("\nThe states are ").expect("the list");
        let (said, _) = said.split_once("\nWith no state ").expect("its end");
        let unsaid: Vec<_> = (STATES.iter())
            .filter(|state| !said.contains(&format!("`{state}`")))
            .collect();
        assert!(unsaid.is_empty(), "not in docs/building.md: {unsaid:?}");
    }

    /// The voice shot's stand-in makes a session as the window starts one,
    /// with the key the window gives it and a moment that is not past, and
    /// the person's words come once it stands: before it, the caption would
    /// have nothing to show; past, the session would end as it began. They
    /// are two asks, a pause between, which the caption holds together.
    #[test]
    fn the_voice_shot_stands_a_session_and_the_person_asks_their_questions() {
        let talking = stand_voice();
        let (tell, updates) = std::sync::mpsc::channel();
        let crate::voice::Start::On(voice) = crate::voice::gated_start(
            true,
            || Ok(VOICE_KEY.to_string()),
            &talking.url,
            "yardmaster",
            "",
            tell,
        ) else {
            panic!("the session stands");
        };
        let next = || {
            updates
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("an update in five seconds")
        };
        assert_eq!(next(), crate::voice::Update::Started);
        let mut caption = crate::voice::Caption::default();
        for ask in ["What's blocking the release", "And who owns it"] {
            // Each ask begins an utterance, which the session tells of too.
            let fragment = loop {
                match next() {
                    crate::voice::Update::SpeechStarted => {}
                    crate::voice::Update::Words(fragment) => break fragment,
                    other => panic!("the person's words were expected, not {other:?}"),
                }
            };
            assert_eq!(fragment.text, ask);
            caption.heard(fragment);
        }
        assert_eq!(
            caption.text(),
            "What's blocking the release And who owns it"
        );
        drop(voice);
    }
}
