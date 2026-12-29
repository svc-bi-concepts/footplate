//! The shell the views stand in: the rail, the list and the open
//! conversation, the settings and the keys, the tray and the badge,
//! and what answers the yard and the person: told and run, open and
//! follow, jump and scroll, dismiss and leave.

// A name only a screenshot state uses (shot.rs, a debug build's alone) is
// named by its path where it is used, not imported here: a release build
// has no such state, an import nothing else uses warns there, and the
// gate builds no release.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use gpui::{
    Action, AnyElement, App, ClipboardItem, Context, Div, Focusable, FontWeight, ListOffset,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Rgba, Role, ScrollHandle, SharedString,
    Stateful, Task, WeakEntity, Window, div, img, prelude::*, px, relative, rems, rgba,
};
use gpui_kit::component::{
    Disableable as _, Selectable as _, Sizable as _,
    button::{Button, ButtonGroup, ButtonRounded, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::{Dialog, DialogFooter},
    tooltip::Tooltip,
};

use crate::api::{self, Address, Asks, Client, OpenQueue, Reach};
use crate::draft;
use crate::fetch::Seen;
use crate::model::{
    self, Dot, Effect, FlowView, Kind, MailPart, MailRows, Mode, Model, News, Read, Route, Row,
    Selected, Target, Top, Width,
};
use crate::notify::{self, Permission};
use crate::select;
use crate::session::{self, Update};
use crate::settings::{self, Notify, Section, Settings};
use crate::setup;
use crate::theme::{
    Look, Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, crew_dot, yard_color, yard_ink,
};
use crate::titlebar::Gesture;
use crate::voice::{DEFAULT_VOICE, VOICES};
use crate::yard::{self, Env};

use super::Footplate;
use super::agents::{self, marked, rail_dot, ringed_dot};
use super::ask::group_head;
use super::asks::{dir_url, yard_field, yard_help, yard_submit};
use super::bead::{ROWS_BEFORE_MAIL, Thread};
use super::firstrun::{Ended, FirstRun};
use super::keys::{KeysView, SECONDARY, keys_for};
use super::metrics::{
    HEAD_INSET, LINE_MARK, LIST, MAIL_NEAR_TOP, NOTIFY_KIND, PAGE_GUTTER, RADIUS_CARD,
    RADIUS_CONTROL, RAIL, RAIL_LABEL, RAIL_TILE, READING_WIDTH, ROW_LAMP, ROW_LAMP_GAP,
    VOICE_LABEL, build_column, build_column_fits, build_pane, list_cap, pane_width, rail_tight,
};
use super::providers::turning;
use super::rail::{
    PROBE_AGAIN, Picture, Probe, SavedCopy, Unsent, ViewUp, reaches, run_address_of,
};
use super::screen::screen_control;
use super::search::{close_dialog, dialog_stands};
#[cfg(debug_assertions)]
use super::state::ApprovalPairing;
use super::state::{
    About, Adding, Anchor, Away, Counts, CrewAct, Held, MailSeen, NOT_OPENED, Place, SwitchBusy,
    rail_counts, waiting,
};
use super::ui::{
    Choice, Picker, RAIL_GLYPH, SEARCH_AT, band, chat_glyph, gear_glyph, input as kit_input,
    keys_hint, kit_link, page_glyph, search_glyph, select as kit_select, semaphore_glyph,
    set_input_placeholder, set_input_value, signalbox_glyph, track_glyph, work_glyph,
};
use super::updates::gear_tip;
use super::views::View;
use super::welcome::At;
use super::words::{footplate_words, unread_words, yardr_place, yardr_words};
use super::yard::setting_head;
use super::{Copy, Dismiss, JumpNewest, JumpOldest, Leave};

/// What a tile of the rail says and does ([`Footplate::rail_tile`]).
struct Tile {
    /// Its id, and what a test finds it by.
    name: String,
    label: SharedString,
    /// Its tooltip, which a screen reader reads as its name.
    tip: String,
    /// It is the place the window shows.
    open: bool,
    /// It can be pressed: not where it needs a yard that is away.
    live: bool,
    /// The count of what waits in it ([`rail_count`]).
    count: Option<Div>,
    /// It is drawn with less room over and under it ([`rail_tight`]).
    tight: bool,
}

/// Keep a place's name in its tooltip and screen-reader name when the yard
/// is away, followed by the reason it is dimmed and inert.
fn rail_tip(tip: String, live: bool) -> String {
    match live {
        true => tip,
        false => format!("{tip}: the yard is away"),
    }
}

/// The count of what waits in the rail's place `name`, in the accent where
/// it calls the person. It starts at its icon's right edge, so that it
/// covers no line of it, in a ring of the rail's ground two pixels wide.
fn rail_count(name: &str, label: String, calls: bool, palette: Palette) -> Div {
    let selector = format!("rail badge {name}");
    div()
        .absolute()
        .top(px(-1.))
        .left(px((RAIL_TILE + RAIL_GLYPH) / 2. - 2.))
        .p(px(2.))
        .rounded_full()
        .bg(palette.side)
        .child(
            div()
                .debug_selector(move || selector.clone())
                .h(px(16.))
                .min_w(px(16.))
                .px(px(2.))
                .rounded_full()
                .when(calls, |el| {
                    el.bg(palette.accent).text_color(palette.on_accent)
                })
                .when(!calls, |el| {
                    el.bg(Rgba {
                        a: 0.25,
                        ..palette.faint
                    })
                    .text_color(palette.text)
                })
                .text_size(px(RAIL_LABEL))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .child(label),
        )
}

/// Only time off the toast counts. Dropping the task cancels its timer.
pub(crate) struct ToastTimer {
    notice: model::Notice,
    remaining: Duration,
    running: Option<(std::time::Instant, Task<()>)>,
}

pub(crate) fn notice_ink(notice: &model::Notice, palette: Palette) -> Rgba {
    if notice.fault {
        palette.warn
    } else {
        palette.text
    }
}

/// Which picker of the Voice settings a screenshot state asks to open once
/// drawn (`settings-voice-list`, `settings-voice-microphone`).
#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VoicePick {
    Voice,
    /// Made by the `settings-voice-microphone` shot alone, which is unix only.
    #[cfg_attr(not(unix), allow(dead_code))]
    Microphone,
}

/// The Voice settings' two kit Selects (voice and microphone), made once
/// when the section first draws with voice on.
pub(crate) struct VoiceFields {
    pub voice: Picker,
    pub microphone: Picker,
}

/// What the Voice section says under its key field: all of what a voice
/// session sends, and what is kept of it, in the Feedback form's manner.
/// Held to every one of those by a test, as `PLAIN` is held in
/// `feedback.rs`: microphone audio going to OpenAI, what the person
/// says, the yard's and the counterpart's names, their answers, and the
/// up-to-30-day abuse-monitoring retention with `store` off.
pub const VOICE_PLAIN: &str = "Microphone audio from this machine streams to OpenAI during a voice session you start, with what you say, the yard's name and the name of who you are talking with, and what they answer in the open conversation. The voice speaks answers in its own words, which may differ from the mail; the written mail in the conversation is the record. No saved session is kept with store off, but what was said may appear in OpenAI's abuse-monitoring logs, kept for up to 30 days by default. Your key stays on this machine, in a file beside the settings. Nothing is sent while voice is off, or while no session stands.";

/// A label of the Voice section's rows, in the column their fields stand
/// after ([`VOICE_LABEL`]).
fn voice_label(text: &'static str) -> Div {
    div().w(rems(VOICE_LABEL)).flex_none().child(text)
}

/// The shell of one row of the list column: its width and padding, the open
/// row's fill, a hairline where the pointer is on a row that is not open (hover
/// drawn apart from selection, so exactly one row ever reads open), and the
/// pointer's cursor. `id` is its element id and its debug selector. What the
/// row says and what a press does are the caller's: the crew's and the yard's
/// rows through [`Footplate::row`], the Agents view's entries by theirs.
pub(crate) fn row_shell(id: String, chosen: bool, palette: Palette) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .mx_1()
        // A gap above and below, so that a chosen row's fill and a hovered
        // row's edge stand apart from the rows beside them.
        .my_0p5()
        .px_2()
        .py_1p5()
        .rounded_md()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .cursor_pointer()
        .border_1()
        .border_color(rgba(0x00000000))
        .when(chosen, |el| el.bg(palette.open))
        .when(!chosen, |el| {
            el.hover(|style| style.border_color(palette.line))
        })
}

/// What the list of a conversation is told when its rows went from `old` to
/// `new`, as the items it holds (the line above the oldest mail is the first):
/// the items that stand in place of others, and how many stand there now. The
/// rows that are the same at the front and at the back stay as they are, with
/// the heights the list measured for them.
fn mail_splice(old: &MailRows, new: &MailRows) -> (Range<usize>, usize) {
    let (was, now) = (old.rows(), new.rows());
    let mut front = 0;
    while front < was.min(now) && old.key(front) == new.key(front) {
        front += 1;
    }
    let mut back = 0;
    while back < (was - front).min(now - front)
        && old.key(was - 1 - back) == new.key(now - 1 - back)
    {
        back += 1;
    }
    (
        ROWS_BEFORE_MAIL + front..ROWS_BEFORE_MAIL + was - back,
        now - front - back,
    )
}

/// How long after an answer the yard is asked again what the open crew member
/// did last: it reads a file for each, and asks for no more than this.
const ACT_AGAIN: Duration = Duration::from_secs(10);

/// The yard row's name in the list: what the yard did, one entry an event,
/// and the mail of anyone with no row of their own.
pub(crate) const YARD_LOG: &str = "Yard log";

/// The window's own row's name in the list: mail to oneself.
pub(crate) const YOUR_NOTES: &str = "Your notes";

impl Footplate {
    /// As [`Footplate::opened`], with each yard's stream watched as
    /// `watch` says and each yard tried again after `retry`: the tests
    /// wait less for a stuck one and for one that went away.
    pub(crate) fn watching(
        env: Env,
        name: String,
        file: Option<PathBuf>,
        watch: session::Watch,
        retry: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::bare(env, name, window, cx).kept_in(file, window, cx);
        this.watch = watch;
        this.retry = retry;
        this.reopen(cx);
        // A screenshot state that opens the settings (shot.rs): a debug
        // build's alone, on the section the state names.
        #[cfg(debug_assertions)]
        if let Some(section) = shot_section() {
            this.settings_open = true;
            this.settings.section = section;
        }
        #[cfg(debug_assertions)]
        if let Some(seen) = super::updates::shot_seen() {
            this.updates.seen = Some(seen);
        }
        // Picking Plugins through the settings would start a real fetch.
        #[cfg(debug_assertions)]
        if let Some(why) = crate::plugins::shot_catalog_error() {
            this.settings_open = true;
            this.settings.section = Section::Plugins;
            this.plugins.error = Some(why);
        }
        // The notifications shot shows the kind checkboxes as well as
        // the master control, in a state where they apply.
        // The switches' confirm shots open the popover at the switch, as a
        // press on it while it is off does.
        #[cfg(debug_assertions)]
        match std::env::var("FOOTPLATE_SHOT").as_deref() {
            Ok("yard-shell-cards-confirm" | "yard-shell-cards-far-confirm") => {
                this.yard_switch_confirm = Some(crate::model::SHELL_CARDS);
            }
            Ok("yard-general-cards-confirm") => {
                this.yard_switch_confirm = Some("general_cards");
            }
            _ => {}
        }
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("settings-notifications") {
            this.settings.notifications.on = true;
        }
        // The voice list shot shows the picker as it is used: voice on, a
        // voice chosen, and the list open under its field. The list opens at
        // its top, so the voice is one that stands in its first rows.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("settings-voice-list") {
            this.settings.voice = true;
            this.settings.voice_name = "beacon".to_string();
            this.voice_open_asked = Some(VoicePick::Voice);
        }
        // The microphone shot is the same for the microphone: voice on, the
        // machine listing microphones that are a stand-in's (the real
        // machine's names are none for a picture), the second chosen, and
        // the list open under its field.
        #[cfg(all(debug_assertions, unix))]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("settings-voice-microphone") {
            this.settings.voice = true;
            this.means.inputs = std::sync::Arc::new(crate::shot::inputs);
            this.settings.voice_microphone = crate::shot::inputs()[1].id.clone();
            this.voice_open_asked = Some(VoicePick::Microphone);
            this.read_inputs(cx);
        }
        // The Build depot list shot opens Build's depot picker once the
        // flow stands in Build.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("build-depots") {
            this.build_depots_asked = true;
        }
        // The voice shot stands a session in the yardmaster's conversation
        // once the yard is read (below), against a stand-in for OpenAI's
        // socket and devices that open nothing: it reaches no OpenAI, and
        // never asks a Mac for the microphone. Voice is on for it, and for
        // the two shots that stand no session. A debug build's alone, as
        // above, and a unix one's.
        #[cfg(all(debug_assertions, unix))]
        if let Some(url) = crate::shot::voice() {
            let url = url.to_string();
            this.settings.voice = true;
            this.means.voice = std::rc::Rc::new(move |on, _, with, voice, tell| {
                crate::voice::gated_start(
                    on,
                    || Ok(crate::shot::VOICE_KEY.to_string()),
                    &url,
                    with,
                    voice,
                    tell,
                )
            });
            this.means.devices =
                std::sync::Arc::new(|_, _, _| Ok(Box::new(()) as Box<dyn std::any::Any + Send>));
        }
        // The reconnecting shot and the voice-draft shot have a draft in the
        // composer: the yardmaster's conversation's, which opens first, in
        // the line once the yard is read.
        #[cfg(debug_assertions)]
        if matches!(
            std::env::var("FOOTPLATE_SHOT").as_deref(),
            Ok("reconnecting") | Ok("voice-draft")
        ) {
            this.drafts.put_text(
                "yardmaster",
                "Land it once the last bead is green.".to_string(),
            );
        }
        // The first screens' shots stand at their question: the account
        // needs no posing, and a way's fields are Connect's. A debug
        // build's alone, as above.
        #[cfg(debug_assertions)]
        match std::env::var("FOOTPLATE_SHOT").as_deref() {
            Ok("welcome-yard") => this.welcome.at = At::Yard,
            Ok("welcome-connect" | "refusal" | "answered" | "hosted") => {
                this.welcome.at = At::Connect;
            }
            Ok(state)
                if ["welcome-make", "welcome-mailed", "welcome-code"]
                    .iter()
                    .any(|posed| state.starts_with(posed)) =>
            {
                this.shot_account(state, window, cx);
            }
            _ => {}
        }
        // The refusal shot pairs with a yard at an http address off this
        // machine: the way's fields stand open and filled, and pair was
        // pressed, so the refusal is the line under them. A debug build's
        // alone, as the settings and the draft above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("refusal") {
            this.adding = Some(Adding::Far);
            this.yard_name
                .update(cx, |input, cx| input.set_value("droplet", window, cx));
            this.address.update(cx, |input, cx| {
                input.set_value("http://droplet-yard.tail5cf2e8.ts.net:8790", window, cx)
            });
            this.code
                .update(cx, |input, cx| input.set_value("K7QM-2XPD", window, cx));
            this.pair(cx);
        }
        // The member pairing shot opens its QR form: it tells the member
        // to use an operator-opened QR from the yard's own screen. A debug
        // build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("member-pair") {
            this.pair_this_device("south", window, cx);
        }
        // The answered and away shots stand with a way's fields open:
        // the first screen's when the yard answers under them, and the
        // away screen's of a yard that no longer lets the device in. A
        // debug build's alone, as above.
        #[cfg(debug_assertions)]
        if matches!(
            std::env::var("FOOTPLATE_SHOT").as_deref(),
            Ok("answered") | Ok("away")
        ) {
            this.adding = Some(Adding::Near);
            this.yard_name
                .update(cx, |input, cx| input.set_value("second home", window, cx));
            let socket = this.env.socket.to_string_lossy().into_owned();
            this.socket
                .update(cx, |input, cx| input.set_value(&socket, window, cx));
        }
        // The hosted shot is the first screen with the hosted way's fields
        // open and filled: the origin, which of the account's yards, and
        // the Kratos account's email and password, the password showing
        // marks. Nothing is sent. A debug build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("hosted") {
            this.adding = Some(Adding::Hosted);
            this.yard_name
                .update(cx, |input, cx| input.set_value("trial", window, cx));
            this.address.update(cx, |input, cx| {
                input.set_value("https://my.yardr.dev", window, cx)
            });
            this.edge_yard
                .update(cx, |input, cx| input.set_value("airy", window, cx));
            this.email.update(cx, |input, cx| {
                input.set_value("jo@example.net", window, cx)
            });
            this.password
                .update(cx, |input, cx| input.set_value("joes-password", window, cx));
        }
        // The rename shot is the settings' yards with the far yard's
        // rename form open in its card, with the old name standing. A
        // debug build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("settings-yards-rename") {
            this.adding = Some(Adding::Rename("far".to_string()));
            this.yard_name
                .update(cx, |input, cx| input.set_value("far", window, cx));
        }
        // The setup shots are the first run posed with the shot's own answer
        // of doctor, with nothing read, fetched or run (`FirstRun::shot`):
        // the start of a yard that is there, beside a yard that answers
        // (setup-blocked); the agents, with none here (setup-agents), two
        // here and one signed in to (setup-agents-installed), Antigravity here
        // beside a gemini with no row (setup-agents-gemini), a sign-in open
        // under its row (setup-login), a claude on PATH that is not Claude
        // Code (setup-other), and a Linux box where one cannot be used
        // (setup-linux); and the first step in its row, waiting for a herdr
        // that comes by hand (setup-copy) or as herdr is put here
        // (setup-making). A debug build's alone, as above, and one
        // with a socket: the shots are taken against a fake yard at one.
        #[cfg(all(debug_assertions, unix))]
        if let Ok(state) = std::env::var("FOOTPLATE_SHOT")
            && state.starts_with("setup-")
        {
            let first_run = cx.new(|cx| {
                FirstRun::shot(
                    this.means.clone(),
                    &this.env.socket,
                    &this.name,
                    &this.selection,
                    this.handle,
                    &state,
                    window,
                    cx,
                )
            });
            this.first_run = Some(first_run);
        }
        // The switcher shots open with the switcher's list standing, on
        // the open yard's row: four yards are paired, one of them away,
        // and the shot is the list; the second shuts it a second after it
        // drew, as a press outside it does (yards.rs); the member one
        // stands over an own and a member yard, the member marked. A debug
        // build's alone, as above.
        #[cfg(debug_assertions)]
        if matches!(
            std::env::var("FOOTPLATE_SHOT").as_deref(),
            Ok("switcher") | Ok("switcher-shut") | Ok("switcher-member")
        ) {
            this.show_switcher();
        }
        // The keys shot opens with the cheatsheet standing over the
        // card, as `?` leaves it. A debug build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("keys") {
            this.show_keys = true;
        }
        // The About shots open with the card standing over the yardmaster's
        // conversation: the first with the yardr the shot script installs,
        // the second with the card pointed at a machine that has none. A
        // debug build's alone, as above.
        #[cfg(debug_assertions)]
        match std::env::var("FOOTPLATE_SHOT").as_deref() {
            Ok("about") => this.show_about(window, cx),
            Ok("about-missing") => {
                this.means.machine = crate::fetch::Machine::default();
                this.show_about(window, cx);
            }
            _ => {}
        }
        // The Providers shots stand with Feedback offered as a release's
        // window has it, so that the rail's foot is whole: Providers,
        // Feedback and the gear. A debug build's alone, as above.
        #[cfg(all(debug_assertions, unix))]
        if matches!(
            std::env::var("FOOTPLATE_SHOT").as_deref(),
            Ok("providers")
                | Ok("providers-pane")
                | Ok("providers-assignments")
                | Ok("providers-windows")
                | Ok("providers-needs")
                | Ok("providers-ledger")
                | Ok("providers-fresh")
                | Ok("providers-unstaged")
                | Ok("providers-menu")
        ) {
            this.means.feedback = crate::shot::feedback();
        }
        // The feedback shot opens with the form standing over the
        // yardmaster's conversation, a message typed in it, and a capture
        // of this machine's to send to: the form is offered whatever the
        // tree's constants are. A debug build's alone, as above.
        #[cfg(all(debug_assertions, unix))]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("feedback") {
            this.means.feedback = crate::shot::feedback();
            // Once the window has put the focus in the composer, as it
            // does when the view is made: the form takes it then, as a
            // click on the rail's Feedback has it.
            let handle = this.handle;
            cx.spawn(async move |view, cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    view.update(cx, |this, cx| {
                        this.show_feedback(window, cx);
                        if let Some(form) = this.feedback.as_ref() {
                            form.message.update(cx, |line, cx| {
                                line.set_value(
                                    "The rail hides my longest depot name.\nCould it wrap, or show the whole name in its tip?",
                                    window,
                                    cx,
                                )
                            });
                            cx.notify();
                        }
                    })
                });
            })
            .detach();
        }
        // The reactions-hover shot poses the pointer on the last mail,
        // which reads under the one above's head: its bar of reactions
        // to tap floats on its top edge. A debug build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("reactions-hover") {
            this.react_hover = Some((15, super::state::Piece::Body));
        }
        // The column-hover shot poses the pointer on the last mail, a
        // code block of one line that reads under the one above's head:
        // its time stands in the gutter, and its bar of reactions floats
        // on its top edge. The last, so the hovered letter is in view
        // where the window opens at the newest mail. The column-copy shot
        // poses the pointer on the block itself too, so that its copy
        // control shows at the block's top right, clear of the bar. A
        // debug build's alone, as above.
        #[cfg(debug_assertions)]
        if matches!(
            std::env::var("FOOTPLATE_SHOT").as_deref(),
            Ok("column-hover" | "column-copy")
        ) {
            this.react_hover = Some((23, super::state::Piece::Body));
        }
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("column-copy") {
            this.selection
                .update(cx, |selection, cx| selection.pose_hover(23, 0, cx));
        }
        // The column-top shot poses the pointer on the head of mail 15, a
        // letter that begins a group: the list stands that head at its top
        // (`reconcile_scroll`), where the bar of reactions has no room
        // above the letter and stops at the list's top. A debug build's
        // alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("column-top") {
            this.react_hover = Some((15, super::state::Piece::Head));
        }
        // The reactions-zoom shot poses it on that letter's body, so its row
        // of actions shows, the thumbs in it.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("reactions-zoom") {
            this.react_hover = Some((15, super::state::Piece::Body));
        }
        // The letters-sent shot sends two letters itself, some seconds in,
        // so that a film of the window has the motion of each. A debug
        // build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("letters-sent") {
            cx.spawn_in(window, async move |this, cx| {
                for (wait, text) in [
                    (
                        5000,
                        "Land the edit too, and tell me when both are on main.",
                    ),
                    (1500, "And close the bead."),
                ] {
                    cx.background_executor()
                        .timer(Duration::from_millis(wait))
                        .await;
                    this.update_in(cx, |this, window, cx| {
                        this.set_line_in_window(text.into(), Some(window), cx);
                        this.send(window, cx);
                    })
                    .ok();
                }
            })
            .detach();
        }
        this
    }

    /// Says on the dock's icon how many things wait, where that is another
    /// number than it says now.
    pub(crate) fn badge(&mut self) {
        let open = std::iter::once(self.model.as_ref());
        let held = self.held.values().map(|held| held.model.as_ref());
        let waiting = waiting(open.chain(held).map(|model| model.map(Counts::of)));
        if waiting != self.waiting {
            self.waiting = waiting;
            #[cfg(all(target_os = "macos", not(test)))]
            crate::dock::badge(waiting);
        }
    }

    /// Says in the menu bar, or the tray, what waits, while the settings
    /// have the item there: the number the dock's icon was just told
    /// ([`Footplate::badge`] goes first), what it is of in words, and each
    /// yard that is followed with what the switcher says of it. With the
    /// item switched off there is none. The mark is the settings' choice
    /// either way, drawn without a restart.
    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    pub(crate) fn tray(&mut self) {
        // Before what it says: an item that is yet to be has its mark
        // from the start.
        self.tray.set_mark(self.settings.tray);
        let said = self.settings.menu_bar.then(|| {
            // A yard the environment names is the one that is followed.
            let named = self.env.yard.as_deref().map(|_| self.yard.as_str());
            let listed = self.settings.yards.iter().map(|yard| yard.name.as_str());
            let yards: Vec<&str> = match named {
                Some(named) => vec![named],
                None => listed.collect(),
            };
            // What waits over every yard, as the switcher says it of one;
            // the notices are not of the number, so not of its words.
            let open = std::iter::once(self.model.as_ref());
            let held = self.held.values().map(|held| held.model.as_ref());
            let waits = open.chain(held).flatten().map(Counts::of).fold(
                Counts::default(),
                |waits, yard| Counts {
                    mail: waits.mail + yard.mail,
                    decisions: waits.decisions + yard.decisions,
                    parked: waits.parked + yard.parked,
                    notices: 0,
                    changed: 0,
                },
            );
            crate::tray::said(
                self.waiting,
                &waits.line(),
                yards.into_iter().map(|yard| (yard, self.yard_waits(yard))),
            )
        });
        self.tray.say(said);
    }

    /// Does what a person chooses in the menu of the menu bar's item, as
    /// they choose it.
    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    pub(crate) fn heed_tray(
        chosen: async_channel::Receiver<crate::tray::Chosen>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        use crate::tray::Chosen;

        cx.spawn(async move |this, cx| {
            while let Ok(chosen) = chosen.recv().await {
                let done = this.update(cx, |this, cx| match chosen {
                    Chosen::Yard(yard) => this.forward(Some(yard), None, cx),
                    Chosen::Show => this.forward(None, None, cx),
                    Chosen::Quit => cx.quit(),
                });
                if done.is_err() {
                    break;
                }
            }
        })
    }

    /// Brings the window forward on the row of each notification of
    /// `system` a person activates, in the yard it is a row of.
    pub(crate) fn heed(system: &dyn notify::System, cx: &mut Context<Self>) -> Task<()> {
        let activated = system.activated();
        cx.spawn(async move |this, cx| {
            while let Ok((yard, row)) = activated.recv().await {
                if this
                    .update(cx, |this, cx| this.come_forward(yard, row, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
    }

    /// The window with `system` for its notifications, in place of this
    /// system's.
    #[cfg(test)]
    pub(crate) fn notified_by(
        mut self,
        system: Box<dyn notify::System>,
        cx: &mut Context<Self>,
    ) -> Self {
        self._heeding = Self::heed(system.as_ref(), cx);
        self.system = system;
        self.permission = None;
        if self.settings.notifications.on {
            self.ask_permission(cx);
        }
        self
    }

    /// Asks the system whether footplate may notify, which on macOS asks
    /// the person the first time. What it answers stands in the settings
    /// when it is a refusal.
    pub(crate) fn ask_permission(&mut self, cx: &mut Context<Self>) {
        let answer = self.system.ask();
        cx.spawn(async move |this, cx| {
            if let Ok(permission) = answer.recv().await {
                this.update(cx, |this, cx| {
                    this.permission = Some(permission);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Takes what arrived from the open yard's model, and has the system
    /// tell of what the settings choose and the window does not show.
    pub(crate) fn news(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_mut() else {
            return;
        };
        let news = model.take_news();
        #[cfg(test)]
        if let Some(trace) = self.ask_trace.upgrade() {
            trace.news(&news);
        }
        // A voice session in the conversation is directed to the cards the
        // other side asks.
        self.voice_asked(&news);
        let in_view = self.front && !self.row_covered();
        let yard = self.yard.clone();
        self.tell(&yard, news, in_view, cx);
    }

    /// Has the system tell of `news` that arrived in `yard`, where the
    /// settings choose it and the window does not show it: once the burst
    /// it came in is over, in one notification, which names its yard where
    /// there are several. `in_view` is whether the window is in front on
    /// that yard's rows.
    pub(crate) fn tell(
        &mut self,
        yard: &str,
        news: Vec<News>,
        in_view: bool,
        cx: &mut Context<Self>,
    ) {
        for news in news {
            let wanted = notify::wanted(&self.settings.notifications, &news, in_view);
            if wanted && self.burst.add(yard, news) {
                let generation = self.burst_generation;
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(notify::BURST).await;
                    this.update(cx, |this, _| {
                        let several = this.env.yard.is_none() && this.settings.yards.len() > 1;
                        let sound = this.burst.sounds(&this.settings.notifications);
                        if this.burst_generation == generation
                            && let Some(telling) = this.burst.take(several)
                        {
                            this.system.show(&telling, sound);
                        }
                    })
                    .ok();
                })
                .detach();
            }
        }
    }

    /// A notification was activated: the window comes forward on its row,
    /// in the yard it told of, which is opened where another is open. A
    /// row that is gone since leaves open what the yard has open, and a
    /// yard that is no longer listed leaves the window as it is: a row of
    /// that name in the open yard is another, where what is typed would
    /// reach this one.
    pub(crate) fn come_forward(&mut self, yard: String, row: Selected, cx: &mut Context<Self>) {
        self.forward(Some(yard), Some(row), cx);
    }

    /// Brings the window forward, out of hiding where closing hid it. With
    /// a `yard` and a `row` it is on that row of that yard, as a
    /// notification asks. With a yard alone, as its row in the menu bar
    /// asks, it is on the yard as the switcher opens it
    /// ([`Footplate::switch_to`]): on the row it was left on, or the yard's
    /// own where that is gone. With neither it is on whatever is open.
    ///
    /// Where the window is on the yard asked for, what stands over it in
    /// passing goes: the search box, the About card, a full-size picture with
    /// its menu, the switcher's list and the cheatsheet. The Feedback form,
    /// which may hold words, stays and keeps the focus it had, with what was
    /// asked for behind it. With neither a yard nor a row, or a yard the
    /// window does not switch to, nothing is shut here.
    pub(crate) fn forward(
        &mut self,
        yard: Option<String>,
        row: Option<Selected>,
        cx: &mut Context<Self>,
    ) {
        // A test hides nothing, and has nothing to show again.
        #[cfg(not(test))]
        crate::unhide();
        cx.activate(true);
        #[cfg(target_os = "linux")]
        let stowed = self.stowed.take();
        let (this, handle) = (cx.weak_entity(), self.handle);
        // Afterwards: the window is not to be had from here.
        cx.defer(move |cx| {
            // A window that is closed has nothing to bring forward.
            let _ = handle.update(cx, |_, window, cx| {
                // Out of sway's scratchpad first, where closing kept it.
                #[cfg(target_os = "linux")]
                if let (Some(stowed), Some(socket)) = (stowed, crate::sway::socket()) {
                    let (pid, x11) = Self::sway_window(window);
                    if let Err(err) = crate::sway::show(&socket, pid, x11, stowed) {
                        // Kept for the next Show to try again.
                        eprintln!("footplate: the window stays in the scratchpad: {err}");
                        let _ = this.update(cx, |this, _| this.stowed = Some(stowed));
                    }
                }
                window.activate_window();
                this.update(cx, |this, cx| {
                    let Some(yard) = yard else {
                        return;
                    };
                    // Kept before anything moves it: what a person goes on
                    // typing into the form must not reach the line behind.
                    // Under the About card the card has the focus, and the
                    // form takes it as it opens again.
                    let in_form = (this.feedback.is_some() && this.about.is_none())
                        .then(|| window.focused(cx))
                        .flatten();
                    if row.is_none() || this.yard != yard {
                        this.switch_to(&yard, window, cx);
                    }
                    // The window did not switch, to a yard listed no longer
                    // or while one is paired: what stands stays.
                    if this.yard != yard {
                        return;
                    }
                    this.shut_search(window, cx);
                    // The card's dialog closes now: left to the next frame, it
                    // would hand the focus back after the row took it. A
                    // Feedback form under the card has the same dialog, which
                    // that frame opens again.
                    if this.about.is_some() {
                        this.shut_about(window, cx);
                        close_dialog(window, cx);
                    }
                    this.shut_picture_menu(cx);
                    this.shut_image(window, cx);
                    this.leave_film(window, cx);
                    this.switching = None;
                    this.show_keys = false;
                    if let Some(row) = row {
                        this.show_row(row, window, cx);
                    } else if !this.pairing {
                        // Again, as `switch_to` did: shutting the box or a
                        // picture gave the focus to what had it before them.
                        window.focus(&this.line.focus_handle(cx), cx);
                    }
                    if let Some(focus) = in_form {
                        window.focus(&focus, cx);
                    }
                })
            });
        });
    }

    /// Follows every yard of the settings, and shows the one they open:
    /// each that is not followed yet is from here on, one that is listed
    /// no longer or otherwise is followed no longer, and the rest go on as
    /// they are. The yard to show is opened anew where it could not be
    /// opened before. With a yard named by the environment there is that
    /// one alone, opened anew.
    pub(crate) fn reopen(&mut self, cx: &mut Context<Self>) {
        self.reopen_anew(None, cx);
    }

    /// As [`Footplate::reopen`], with the yard called `anew` opened anew
    /// whatever is followed of it: its device was paired again, and the
    /// token it was opened with is not the yard's any more.
    pub(crate) fn reopen_anew(&mut self, anew: Option<&str>, cx: &mut Context<Self>) {
        if let Some(named) = self.env.yard.clone() {
            let opening = self.env.open(&self.settings, self.kept.as_deref());
            return self.follow(named, opening, cx);
        }
        let listed = self.settings.yards.clone();
        let show = self.settings.opened().name.clone();
        // Whether what is followed of a yard is followed further: it is
        // listed as it was opened, it is not to be opened anew, and it is
        // not the yard to show without a client to show it by. A change
        // of its web view or run base alone is the same yard, and goes
        // on.
        let goes_on = |name: &str, entry: &Option<settings::Yard>, client: &Option<Client>| {
            entry.as_ref().is_some_and(|entry| {
                listed
                    .iter()
                    .any(|yard| yard.name == name && yard.same_yard(entry))
            }) && anew != Some(name)
                && !(name == show && client.is_none())
        };
        self.held
            .retain(|name, held| goes_on(name, &held.entry, &held.client));
        let open_goes_on = goes_on(&self.yard, &self.entry, &self.client);
        for yard in &listed {
            let followed =
                (open_goes_on && yard.name == self.yard) || self.held.contains_key(&yard.name);
            if !followed {
                let chosen = self.settings.clone().opening(&yard.name);
                let opening = self.env.open(&chosen, self.kept.as_deref());
                let held = self.begin(&yard.name, Some(yard.clone()), opening, cx);
                self.held.insert(yard.name.clone(), held);
            }
        }
        if !(open_goes_on && self.yard == show) {
            self.show(&show, open_goes_on, cx);
        }
    }

    /// Follows `yard` behind the client from here on, as the open one, in
    /// place of what was followed under that name. The yard that was open
    /// is held aside, and goes on. Without a client the window says why
    /// there is none, and waits for another yard to be chosen.
    pub(crate) fn follow(
        &mut self,
        yard: String,
        opening: Result<Client, String>,
        cx: &mut Context<Self>,
    ) {
        self.held.remove(&yard);
        let keep = self.yard != yard;
        self.leave_yard(&yard, keep, cx);
        let held = self.begin(&yard, None, opening, cx);
        self.put(held);
        self.switch_reset();
        self.agents_reset(cx);
        self.telemetry_reset();
        self.agents_open = false;
        self.refresh_switch(cx);
    }

    /// Shows the yard called `yard`, which is held, as it stands: on the
    /// row it was left on, with what was typed there. The yard that was
    /// open is held aside in its turn where `keep` says so, and is
    /// followed no longer where not.
    pub(crate) fn show(&mut self, yard: &str, keep: bool, cx: &mut Context<Self>) {
        let Some(held) = self.held.remove(yard) else {
            return;
        };
        self.leave_yard(yard, keep, cx);
        self.put(held);
        self.arrive(cx);
        self.retarget_addresses(cx);
        self.switch_reset();
        self.agents_reset(cx);
        self.telemetry_reset();
        self.agents_open = false;
        self.refresh_switch(cx);
    }

    /// The addresses' fields hold the shown yard's set ones, and what a
    /// typed one said is gone with the yard it was typed for: the yard
    /// was switched. Its pages go by probes asked for it, which ask
    /// again.
    pub(crate) fn retarget_addresses(&mut self, cx: &mut Context<Self>) {
        let (view, run, usual) = match self.settings.yard(&self.yard) {
            Some(yard) => (
                yard.web_view.clone(),
                yard.run_base.clone(),
                yard.view(&self.env.socket).unwrap_or("").to_string(),
            ),
            None => (String::new(), String::new(), String::new()),
        };
        set_input_value(self.handle, &self.view, view, cx);
        set_input_value(self.handle, &self.run, run, cx);
        set_input_placeholder(self.handle, &self.view, usual, cx);
        let run_usual = self.run_usual();
        set_input_placeholder(self.handle, &self.run, run_usual, cx);
        self.view_said = None;
        self.run_said = None;
    }

    /// Starts following a yard behind the client, by a follower of its
    /// own, and gives what is held of it from here on: `yard` is its name,
    /// and `entry` the yard of the settings it is. Without a client it
    /// says why there is none, and nothing is asked.
    pub(crate) fn begin(
        &mut self,
        yard: &str,
        entry: Option<settings::Yard>,
        opening: Result<Client, String>,
        cx: &mut Context<Self>,
    ) -> Held {
        self.sessions += 1;
        let session = self.sessions;
        let is_member = entry.as_ref().is_some_and(|e| e.member().is_some());
        let mut held = Held {
            session,
            entry,
            client: None,
            following: None,
            following_stop: None,
            model: None,
            down: None,
            away: Away::Stopped,
            said: None,
            approving: None,
            approve_elsewhere: HashSet::new(),
            refused: HashMap::new(),
            ask_generation: 0,
            returns_read: None,
            line_filing: false,
        };
        let client = match opening {
            Ok(client) => client,
            Err(why) => {
                held.down = Some(why);
                self.unreached.insert(yard.to_string(), NOT_OPENED);
                return held;
            }
        };
        // The yard is followed on a thread of its own, which blocks on the
        // socket; what it learns comes here, as this following's.
        let (tell, told) = async_channel::unbounded::<Update>();
        let stop = session::FollowControl::default();
        held.following_stop = Some(stop.clone());
        let follower = thread::Builder::new().name("yard".into()).spawn({
            let (client, name, watch, retry) =
                (client.clone(), self.name.clone(), self.watch, self.retry);
            move || {
                session::follow_with_control(
                    &client,
                    &name,
                    retry,
                    watch,
                    stop,
                    is_member,
                    |update| tell.send_blocking(update).is_ok(),
                )
            }
        });
        held.following = Some(cx.spawn(async move |this, cx| {
            while let Ok(update) = told.recv().await {
                let heard = this.update(cx, |this, cx| this.told_of(session, update, cx));
                if heard.is_err() {
                    break;
                }
            }
        }));
        held.client = Some(client);
        held.away = Away::Trying;
        held.down = Some(match follower {
            Ok(_) => "Looking for the yard.".to_string(),
            Err(err) => format!("footplate could not start following the yard: {err}"),
        });
        held
    }

    /// Leaves the open yard for the one called `to`. Nothing of it is
    /// shown from here on, since a name there is not the same one here;
    /// what was written in it and not sent is kept aside for it, with
    /// where it stood, and what was written for `to` before is its again.
    /// Nothing typed of a secret is kept for either. The yard itself is
    /// held aside, with no row open, and goes on being followed; where
    /// `keep` says not, it is followed no longer.
    pub(crate) fn leave_yard(&mut self, to: &str, keep: bool, cx: &mut Context<Self>) {
        // The Pages list, its view identity and its comment field belong to
        // the yard that is left. A pending call's answer is dropped when the
        // opening changes, so leave no page or in-flight state on the next
        // yard's screen.
        self.pages = super::pages::Pages::default();
        self.panel.leave();
        // A voice session is of the conversation it was started in, in the
        // yard that is left: it ends, and is held with nothing.
        self.end_voice(cx);
        self.voice_refusal = None;
        // The line's text is the open row's of the yard that is left: it
        // stays with that, and is in the line again when the row is open.
        if let Some(from) = self.model.as_ref().and_then(|m| m.selected().cloned()) {
            // A yard left before it was put back where it stood has
            // nothing newer to say of that: its place stays the kept
            // one.
            if self.returning.is_none() {
                let mode = self.mode();
                let kept = self.places.get(&self.yard).cloned().unwrap_or_default();
                let place = self.place(mode, from.clone(), kept);
                self.places.insert(self.yard.clone(), place);
            }
            // What stands in the line is the draft of the row it is typed
            // in, which beside Build is not the open row.
            let typed_in = self.model.as_ref().and_then(Self::line_row).unwrap_or(from);
            self.keep_typed(&typed_in, cx);
        } else if self.model.is_some()
            && self.mode() == Mode::Decisions
            && let Some(kept) = self.places.get_mut(&self.yard)
        {
            // Decide with no card open, as in `set_mode`.
            kept.rows[Mode::Decisions.index()] = None;
        }
        self.returning = None;
        // The pointer's mark on a letter is of the yard that is left: a
        // seq alone names a letter, so the yard shown next would have its
        // own mail of that number under the bar. Its emoji's mark goes
        // with it, as where the open row changes. The bead drawer shuts
        // with them: its bead is a bead of the yard that is left. The
        // context drawer shuts with it: its stage is a stage of the
        // yard that is left.
        self.react_hover = None;
        self.depot_panel = None;
        self.drawer = None;
        self.inspector.line_return = None;
        self.bead_full = false;
        self.context = None;
        let words = std::mem::take(&mut self.ask_words);
        if !words.is_empty() {
            self.kept_words.insert(self.yard.clone(), words);
        }
        self.ask_words = self.kept_words.remove(to).unwrap_or_default();
        let files = std::mem::take(&mut self.note_files);
        if !files.is_empty() {
            self.kept_note_files.insert(self.yard.clone(), files);
        }
        self.note_files = self.kept_note_files.remove(to).unwrap_or_default();
        self.drafts.turn_to(to);
        // The approval's code and QR are for the screen the person is
        // leaving, not a yard to hold for later. A selected code is part
        // of the same sitting and goes with it.
        if self.approval_pairing.take().is_some() {
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
        // A yard that answered under a way's fields is held as up: it
        // answered, and goes on being followed.
        if self.answered_while_adding {
            self.answered_while_adding = false;
            if !self.unreached.contains_key(&self.yard) {
                self.down = None;
            }
        }
        // A selection over a sign-in code goes with the code, which is not
        // kept for the yard's return.
        if self.model.as_ref().is_some_and(|m| m.codes_read() > 0) {
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
        let mut was = Held {
            session: self.session,
            entry: self.entry.take(),
            client: self.client.take(),
            following: self.following.take(),
            following_stop: self.following_stop.take(),
            model: self.model.take(),
            down: self.down.take(),
            away: std::mem::replace(&mut self.away, Away::Stopped),
            said: self.said.take(),
            approving: self.approving.take(),
            approve_elsewhere: std::mem::take(&mut self.approve_elsewhere),
            refused: std::mem::take(&mut self.refused),
            ask_generation: self.ask_generation,
            returns_read: self.returns_read.take(),
            line_filing: self.line_filing,
        };
        let from = std::mem::replace(&mut self.yard, to.to_string());
        // The window before it had a yard has none to hold.
        if keep && !from.is_empty() {
            if let Some(model) = was.model.as_mut() {
                model.leave();
            }
            self.held.insert(from, was);
        }
        self.opening += 1;
        // An open screen is asked for again by itself, and the yard shown
        // next may have a session of the same name.
        self.end_typing(None, cx);
        self.screen_open = None;
        // Nor is the line at the foot, or the act it ends with, this yard's.
        self.crew_line = None;
        self.crew_act = CrewAct::default();
        self.switching = None;
        // What was found, and the words, are of the yard that is left.
        self.leave_search();
        self.away_details = false;
        self.images.clear();
        self.end_film();
        self.film_said = None;
        // An answer that comes after the yard is left is dropped (`ask`), so
        // a file on its way would read as fetched for good.
        self.copies.retain(|_, copy| *copy != SavedCopy::Fetching);
        self.ask_texts.clear();
        // An open editor names a stage file or a prompt of the yard that is
        // left.
        self.build_return = None;
        self.build_pick = None;
        self.build_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.build_cmd = None;
        self.build_plus = None;
        self.build_cards = None;
        self.build_role = None;
        self.build_kind = None;
        self.stage_edit = None;
        self.source_details = None;
        self.repo_sheet = None;
        self.stage_saved = None;
        self.line_filing = false;
        self.line_served_marks.clear();
        self.line_served_sending = None;
        self.line_filed = None;
        self.declining = None;
        self.back_position = None;
        // The row kept in place for older mail, and the view that moves back
        // to it, were of the conversation of the yard just left.
        self.anchor = None;
        self.settle = None;
        // A paging request and its scroll position belonged to the yard
        // just left; a returning yard may need to ask for the same page.
        self.older_at = None;
        self.set_line(String::new(), cx);
        self.forget_secret(cx);
        cx.notify();
    }

    /// What was held of a yard is the open yard's from here on.
    pub(crate) fn put(&mut self, mut held: Held) {
        self.session = held.session;
        self.entry = held.entry.take();
        self.client = held.client.take();
        self.following = held.following.take();
        self.following_stop = held.following_stop.take();
        self.model = held.model.take();
        self.line_filing = held.line_filing;
        self.down = held.down.take();
        self.away = held.away;
        self.said = held.said.take();
        self.approving = held.approving.take();
        self.approve_elsewhere = std::mem::take(&mut held.approve_elsewhere);
        self.refused = std::mem::take(&mut held.refused);
        self.ask_generation = held.ask_generation;
        self.returns_read = held.returns_read.take();
    }

    /// The yard that was held is shown: in its remembered mode, on the
    /// row that mode was left on, where that is still there, and the line
    /// has what was typed in it. A yard that has not answered yet has
    /// none, and is shown when it does ([`Footplate::told`]).
    pub(crate) fn arrive(&mut self, cx: &mut Context<Self>) {
        let mode = self.mode();
        let kept = self.places.get(&self.yard).cloned().unwrap_or_default();
        let covered = self.row_covered();
        let Some(model) = self.model.as_mut() else {
            return;
        };
        // Before the row opens, which marks what it shows.
        let mut effects = model.set_covered(covered);
        effects.extend(model.back_to(
            mode,
            kept.row(mode),
            kept.decided_expanded,
            kept.quiet_expanded,
            false,
            kept.flow_view,
        ));
        model.expand(&kept.expanded);
        model.show_texts(&kept.texts);
        model.show_expanded_landings(&kept.expanded_landings);
        model.fold_stages(&kept.folded_stages);
        model.set_decided_chip(kept.decided_chip);
        model.show_folds(&kept.decided_folds);
        // The filter's field is the window's, not the yard's: what is
        // typed is this yard's filter again.
        let typed = self.filter.read(cx).value().to_string();
        model.set_decide_filter(&typed);
        // Back on Timetable: it is looked at again, and the dot clears.
        let looked = (mode == Mode::Timetable).then(|| model.timetable_visited(true));
        if let Some(late) = self.late.take() {
            model.notice = late;
        }
        let to = model.selected().cloned();
        if let Some(looked) = looked {
            let yard = self.yard.clone();
            self.set(self.settings.clone().with_timetable_seen(&yard, looked), cx);
        }
        self.returning = kept
            .row(mode)
            .filter(|row| to.as_ref() == Some(row))
            .map(|row| ((row, kept.off), false));
        // The mode's list stands where it stood.
        let mut at = self.rows.offset();
        at.y = px(0.) - kept.list(mode);
        self.rows.set_offset(at);
        let typed = self.typed_for(to.as_ref());
        self.set_line(typed, cx);
        self.new_below = 0;
        self.scroll_to_newest();
        // A card that is to be put back where it stood is not told to its
        // top after that.
        if self.returning.is_none() {
            self.decision.scroll_to_item(0);
        }
        self.shown(cx);
        // A yard that is away is asked for nothing: what the row wants is
        // asked for when the yard is read again.
        if self.down.is_none() {
            self.pictures(cx);
            self.run(effects, cx);
        }
        cx.notify();
    }

    /// Does `f` in this window for the action `A`, wherever the focus is.
    pub(crate) fn on_app_action<A: Action>(
        window: &Window,
        cx: &mut Context<Self>,
        f: fn(&mut Self, &mut Window, &mut Context<Self>),
    ) {
        let (this, handle) = (cx.weak_entity(), window.window_handle());
        // The application's own, not the one a context has for its window.
        let app: &mut App = cx;
        app.on_action(move |_: &A, cx| {
            let this = this.clone();
            // Afterwards: the window is not to be had while the key that
            // came through it is still on its way.
            cx.defer(move |cx| {
                // A window that is closed has nothing to set.
                let _ = handle.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| f(this, window, cx))
                });
            });
        });
    }

    /// The rail's mode in the open yard: the remembered one, chat where
    /// none was.
    pub(crate) fn mode(&self) -> Mode {
        self.settings.mode_of(&self.yard)
    }

    /// What the follower of the following `session` learned: of the open
    /// yard, or of one that is held, which has it without showing it. Its
    /// mail, its asks and its notices are told of as the open yard's are,
    /// and nothing of it is seen. One that is followed no longer says
    /// nothing.
    pub(crate) fn told_of(&mut self, session: u64, update: Update, cx: &mut Context<Self>) {
        if session == self.session {
            return self.told(update, cx);
        }
        let Some((yard, held)) = self.held.iter_mut().find(|(_, h)| h.session == session) else {
            return;
        };
        let yard = yard.clone();
        let mut baseline_to_save = None;
        let mut removed = false;
        match update {
            Update::Up(state) => {
                let mut state = *state;
                let head = state.head;
                let fresh = held.model.is_none();
                held.said = state.yard.take();
                let parked_notice = state.parked_notice.clone();
                let arrivals_notice = state.arrivals_notice.clone();
                let flows_notice = state.flows_notice.clone();
                let grants_notice = state.grants_notice.clone();
                let teammates_notice = state.teammates_notice.clone();
                let pairing_notice = state.pairing_notice.clone();
                let (mut model, mut effects) = match held.model.as_ref() {
                    Some(before) => before.resumed(state, self.settings.mode_of(&yard)),
                    None => (Model::new_aside(state), Vec::new()),
                };
                // The state was read open alone: the history is read whole,
                // in the background, where it was not yet, and arms the
                // return timer below once it is in.
                effects.extend(model.seed());
                // The providers are asked as the yard is read whole: the
                // answer takes up to 20 seconds, so it cannot ride in the
                // state, and the rail's mark is there when the yard is
                // shown. A window that is not the operator's asks nothing.
                effects.extend(model.ask_agents());
                let notices: Vec<String> = [
                    parked_notice,
                    arrivals_notice,
                    flows_notice,
                    grants_notice,
                    teammates_notice,
                    pairing_notice,
                ]
                .into_iter()
                .flatten()
                .collect();
                if !notices.is_empty() {
                    model.notice = model::Notice::fault(notices.join("; "));
                }
                if fresh {
                    // A held yard is never looked at: the dot starts from
                    // when Timetable was last open, caught up to the head.
                    let seen = self.settings.timetable_seen_of(&yard);
                    let looked = model.adopt_timetable_seen(seen, head);
                    if seen.is_none() {
                        // Keep the first-run baseline so a later restart
                        // can still find changes that arrive while held.
                        baseline_to_save = Some((yard.clone(), looked));
                    }
                    if looked < head {
                        effects.push(Effect::Timetable {
                            from: looked,
                            until: head,
                        });
                    }
                }
                let news = model.take_news();
                held.model = Some(model);
                held.down = None;
                self.unreached.remove(&yard);
                self.run_in(session, effects, cx);
                // What the state read again says of a write that got no
                // answer when the yard was lost: what the window kept of
                // each it says was taken goes.
                self.settled(session, Vec::new(), cx);
                self.schedule_return_in(session, cx);
                // What arrived while the yard was away.
                self.tell(&yard, news, false, cx);
            }
            Update::Event(event) => self.change_in(session, cx, |m| m.event(&event)),
            Update::Down(why, short) => {
                held.down = Some(why);
                held.away = Away::Trying;
                self.unreached.insert(yard.clone(), short);
            }
            Update::Out(why) => {
                held.down = Some(why);
                held.away = Away::Out;
                self.unreached.insert(yard.clone(), session::PAIR_AGAIN);
            }
            Update::SignedOut(why) => {
                held.down = Some(why);
                held.away = Away::SignedOut;
                self.unreached.insert(yard.clone(), session::SIGN_IN_AGAIN);
            }
            Update::Removed => {
                removed = true;
            }
        }
        if removed {
            self.yard_removed(&yard, cx);
            return;
        }
        if let Some((yard, looked)) = baseline_to_save {
            self.set(self.settings.clone().with_timetable_seen(&yard, looked), cx);
        }
        cx.notify();
    }

    /// What the thread that follows the open yard learned.
    pub(crate) fn told(&mut self, update: Update, cx: &mut Context<Self>) {
        let was_down = self.down.is_some();
        match update {
            Update::Up(state) => {
                let mut state = *state;
                state.edge = self.switch_edge.clone();
                // The phone shots stand on a yard known not to be connected
                // before its yardr was asked. A debug build's alone.
                #[cfg(debug_assertions)]
                if matches!(
                    std::env::var("FOOTPLATE_SHOT").as_deref(),
                    Ok("phone" | "edge-connect")
                ) {
                    state.edge = Some(Ok(crate::setup::EdgeStatus::default()));
                }
                let head = state.head;
                self.said = state.yard.take();
                let parked_notice = state.parked_notice.clone();
                let arrivals_notice = state.arrivals_notice.clone();
                let flows_notice = state.flows_notice.clone();
                let grants_notice = state.grants_notice.clone();
                let teammates_notice = state.teammates_notice.clone();
                let pairing_notice = state.pairing_notice.clone();
                let open = self.model.as_ref().and_then(Self::line_row);
                let stood_on = self.model.as_ref().and_then(|m| m.selected().cloned());
                let fresh = self.model.is_none();
                // The yard was opened: in its remembered mode, on the row
                // that mode was left on, where that is still there. A
                // screenshot state opens in its own mode, and on its row if
                // it has one.
                let shot = fresh.then(shot_selected).flatten();
                let forced_shot_mode = fresh.then(shot_mode).flatten();
                let mode = shot
                    .as_ref()
                    .map(Selected::mode)
                    .or(forced_shot_mode)
                    .unwrap_or_else(|| self.mode());
                if fresh && mode != self.mode() {
                    let yard = self.yard.clone();
                    self.set(self.settings.clone().with_mode(&yard, mode), cx);
                }
                let kept = self
                    .places
                    .get(&self.yard)
                    .filter(|_| fresh)
                    .cloned()
                    .unwrap_or_default();
                let (mut model, mut effects) = match self.model.as_ref() {
                    Some(before) => {
                        let (mut model, mut effects) = before.resumed(state, mode);
                        // The drawer's bead was read into the model that is
                        // gone: read it into this one, while the drawer
                        // stands open on it. A shut drawer reads nothing.
                        if let Some(bead) = self.drawer.clone() {
                            let drawer_read = model.read_bead(&bead);
                            // `resumed` may already ask for it as the
                            // selected decision; one answer serves both.
                            if !effects.iter().any(
                                |effect| matches!(effect, Effect::Bead { bead: queued } if queued == &bead),
                            ) {
                                effects.extend(drawer_read);
                            }
                        }
                        // The row it stood on went while the yard was away.
                        if model.selected() != before.selected() {
                            self.context = None;
                        }
                        (model, effects)
                    }
                    None => Model::new_returning(
                        state,
                        mode,
                        if forced_shot_mode.is_some() {
                            None
                        } else {
                            kept.row(mode).or(shot)
                        },
                        kept.decided_expanded,
                        kept.quiet_expanded,
                        false,
                        kept.flow_view,
                        self.row_covered(),
                    ),
                };
                // As of a held yard: the history is read whole, in the
                // background, where it was not yet. A fold that stands open
                // from the start shows it once it is in.
                effects.extend(model.seed());
                // And the providers, as of a held yard.
                effects.extend(model.ask_agents());
                model.show_expanded_landings(&kept.expanded_landings);
                model.fold_stages(&kept.folded_stages);
                #[cfg(all(debug_assertions, unix))]
                if fresh && crate::shot::view_refused() {
                    let view = crate::plugins::shot_view();
                    self.installed = vec![view.clone()];
                    self.panel.plugin = Some(view);
                }
                // The folded shot is the flow's list with its backlog
                // folded to its head, as a press on it leaves it: a debug
                // build's alone, as the row above.
                #[cfg(debug_assertions)]
                if fresh && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("lines-folded") {
                    model.fold_stages(&std::collections::HashSet::from([(
                        "yardr".to_string(),
                        "default".to_string(),
                        String::new(),
                        "backlog".to_string(),
                    )]));
                }
                #[cfg(debug_assertions)]
                if fresh
                    && matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("toast-done" | "toast-fault")
                    )
                    && let Some(ask) = model.decided_rows().first()
                    && let Some(ran) = &ask.ran
                {
                    let at = (ask.bead.clone(), ask.ask);
                    model.notice = model::ran_notice(ask, ran);
                    model.last_answered = Some(at);
                }
                // The departures shot opens the arrivals pane under the
                // toggle: a debug build's alone, as the row above.
                #[cfg(debug_assertions)]
                if fresh && shot_departures() {
                    model.set_departures(true);
                }
                // The filtered panel shots set the selector before
                // the shot, as a press on it would.
                #[cfg(debug_assertions)]
                if fresh && let Some(filter) = shot_overview_filter() {
                    model.set_overview_filter(Some(filter));
                }
                // The old-yard Shell cards shot stands its row as a Turn on
                // refused by a yard from before the switch leaves it.
                #[cfg(debug_assertions)]
                if fresh && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("yard-shell-cards-old")
                {
                    model.switch_refused(
                        &crate::model::YARD_SWITCHES[0],
                        true,
                        &crate::api::Error::Refused {
                            code: "error".to_string(),
                            message: "no such method SetSwitch".to_string(),
                        },
                    );
                }
                let notices: Vec<String> = [
                    parked_notice,
                    arrivals_notice,
                    flows_notice,
                    grants_notice,
                    teammates_notice,
                    pairing_notice,
                ]
                .into_iter()
                .flatten()
                .collect();
                if !notices.is_empty() {
                    model.notice = model::Notice::fault(notices.join("; "));
                }
                // The model read again has no filter yet: what the field
                // holds is its filter, as on a yard switched to.
                let typed = self.filter.read(cx).value().to_string();
                model.set_decide_filter(&typed);
                if fresh {
                    // The dot starts from when Timetable was last open,
                    // caught up to the head. Opened looking, what is
                    // read is seen.
                    if mode == Mode::Timetable {
                        let looked = model.timetable_visited(true);
                        let yard = self.yard.clone();
                        self.set(self.settings.clone().with_timetable_seen(&yard, looked), cx);
                    } else {
                        let yard = self.yard.clone();
                        let seen = self.settings.timetable_seen_of(&yard);
                        let looked = model.adopt_timetable_seen(seen, head);
                        if seen.is_none() {
                            // The first-run baseline must survive a restart
                            // before the person first opens Timetable.
                            self.set(self.settings.clone().with_timetable_seen(&yard, looked), cx);
                        }
                        if looked < head {
                            effects.push(Effect::Timetable {
                                from: looked,
                                until: head,
                            });
                        }
                    }
                    model.expand(&kept.expanded);
                    model.show_texts(&kept.texts);
                    model.set_decided_chip(kept.decided_chip);
                    model.show_folds(&kept.decided_folds);
                    // The page shots open the card, so the note's rows
                    // show: a debug build's alone, as the settings and the
                    // draft of Footplate::opened.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("page") | Ok("page-unset") | Ok("page-unset-many")
                    ) && let Some((bead, ask)) = model.current_ask()
                    {
                        model.toggle_expand(&bead, ask);
                    }
                    self.returning = kept
                        .row(mode)
                        .filter(|row| model.selected() == Some(row))
                        .map(|row| ((row, kept.off), false));
                    // The mode's list stands where it stood.
                    let mut at = self.rows.offset();
                    at.y = px(0.) - kept.list(mode);
                    self.rows.set_offset(at);
                    // The page shots stand at the card's end, so the note's
                    // rows show: past its end, where the layout stops, as
                    // with a yard returned to. A debug build's alone.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("page") | Ok("page-unset") | Ok("page-unset-many")
                    ) && let Some(Selected::Decision(bead)) = model.selected()
                    {
                        self.returning =
                            Some(((Selected::Decision(bead.clone()), px(1_000_000.)), false));
                    }
                    // The run-texts shot opens the run card's tap and
                    // stands at the card's end, so its files show: as
                    // above, past its end, where the layout stops. A debug
                    // build's alone.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("run-texts")
                        && let Some(Selected::Decision(bead)) = model.selected().cloned()
                        && let Some((_, ask)) = model.current_ask()
                    {
                        model.toggle_texts(&bead, ask);
                        self.returning = Some(((Selected::Decision(bead), px(1_000_000.)), false));
                    }
                    // The waiting-end shot stands the parked bead's card at its
                    // end, where its moves and the line for their note are,
                    // and the lines-waiting-end shot the same bead's Lines
                    // details: as above, past its end, where the layout
                    // stops. The move back is picked, with its note typed, as
                    // a number key and the words would leave it. A debug
                    // build's alone.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("waiting-end") | Ok("lines-waiting-end")
                    ) && let Some(open) = model.selected().cloned()
                        && let Selected::Waiting(bead) | Selected::Bead(bead) = &open
                    {
                        model.choose_move(bead, 2);
                        self.set_line("the printed fares fail the check on page 2".to_string(), cx);
                        self.returning = Some(((open, px(1_000_000.)), false));
                    }
                    // The waiting-many shots stand the many-move card at its
                    // end, where the folded control or the moves and the line
                    // for their note are: as above, past its end, where the
                    // layout stops. The open state unfolds the moves, as a
                    // key would. A debug build's alone.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("waiting-many") | Ok("waiting-many-open")
                    ) && let Some(open) = model.selected().cloned()
                        && let Selected::Waiting(bead) = &open
                    {
                        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("waiting-many-open") {
                            model.expand_moves(bead);
                        }
                        self.returning = Some(((open, px(1_000_000.)), false));
                    }
                    // The image shot opens the mail's image over the
                    // window, as a click on its thumbnail does: the yard
                    // holds the shot's bytes, and they show when they
                    // come. A debug build's alone, as above, and a unix one's.
                    #[cfg(all(debug_assertions, unix))]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("image") {
                        let (hash, bytes) = crate::shot::IMAGE_OPEN;
                        self.image_open = Some(super::rail::ImageOpen {
                            hash: hash.to_string(),
                            bytes,
                            name: String::new(),
                            said: String::new(),
                            back: None,
                            among: Rc::default(),
                            at: 0,
                        });
                    }
                    // The decide-pictures-open shot stands the card's second
                    // picture full size, as a press on it does, with a step
                    // to either side of it. A debug build's alone, as above,
                    // and a unix one's.
                    #[cfg(all(debug_assertions, unix))]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("decide-pictures-open") {
                        let among: Rc<[api::BlobRef]> = crate::shot::pictures().into();
                        self.image_open = Some(super::rail::ImageOpen {
                            hash: among[1].hash.clone(),
                            bytes: among[1].bytes,
                            name: among[1].name.clone(),
                            said: String::new(),
                            back: None,
                            among,
                            at: 1,
                        });
                    }
                    #[cfg(all(debug_assertions, unix))]
                    match std::env::var("FOOTPLATE_SHOT").as_deref() {
                        Ok("decide-film-playing") => self.shot_film(false, cx),
                        Ok("decide-film-filled") => self.shot_film(true, cx),
                        _ => {}
                    }
                    // The image-menu shot opens the menu a right press on
                    // the mail's picture opens, where the pointer would
                    // have stood on it, over the thread. A debug build's
                    // alone, as above, and a unix one's.
                    #[cfg(all(debug_assertions, unix))]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("image-menu") {
                        let (hash, _) = crate::shot::IMAGE_OPEN;
                        let (x, y) = crate::shot::IMAGE_MENU_AT;
                        self.picture_menu = Some(super::rail::PictureMenu {
                            hash: hash.to_string(),
                            name: String::new(),
                            at: gpui::point(px(x), px(y)),
                        });
                    }
                    // The delivered-message and hook-message shots press
                    // `Read message` and `Read whole`, as the operator
                    // does: the delivery is asked for, and shows when it
                    // comes. A debug build's alone, as above.
                    #[cfg(debug_assertions)]
                    match std::env::var("FOOTPLATE_SHOT").as_deref() {
                        Ok("delivered-message") => effects.extend(model.toggle_payloads(&[141])),
                        Ok("hook-message") => effects.extend(model.toggle_payloads(&[25])),
                        _ => {}
                    }
                    // The drawer shot opens the bead beside the
                    // yardmaster's conversation, as a click on its chip
                    // does: the bead is read whole, and the drawer shows
                    // it once the call answers, on its Activity tab, where
                    // the notes and their pictures stand. A debug build's
                    // alone, as above.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("drawer") {
                        self.drawer = Some("yd-zulu".into());
                        self.inspector.side.tab = super::inspector::BeadTab::Activity;
                        effects.extend(model.read_bead("yd-zulu"));
                    }
                    // The bead's shots expand it from its sidebar once it is
                    // read (`shot_bead_window`).
                    #[cfg(all(debug_assertions, unix))]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("lines-bead"
                            | "lines-bead-edit"
                            | "lines-bead-review"
                            | "lines-bead-reading")
                    ) {
                        self.drawer = Some(crate::shot::SHOT_BEAD.into());
                        effects.extend(model.read_bead(crate::shot::SHOT_BEAD));
                    }
                    // The context shot opens the drawer on footplate's
                    // default flow at new, as a press on its station
                    // does: the depot's line is read, and the drawer
                    // shows it once the call answers. A debug build's
                    // alone, as above.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("lines-context") {
                        self.context = Some(super::context::ContextOpen {
                            subject: crate::model::ContextSubject::Stage {
                                depot: "footplate".into(),
                                flow: "default".into(),
                                flow_type: "task".into(),
                                stage: "new".into(),
                            },
                            tab: super::context::ContextTab::Stage,
                            served_open: false,
                            stage_whole: false,
                            prompt_whole: false,
                            role_whole: false,
                        });
                        effects.extend(model.open_context("footplate", "default", "task", "new"));
                    }
                    // The stage file's shots open the drawer on the pack's
                    // flow at new, on its Stage tab, over the depot's page;
                    // the review's opens the editor over it once the line
                    // is read (`shot_line_window`). A debug build's alone,
                    // as above.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("line-stage-edit") | Ok("line-stage-review")
                    ) {
                        self.context = Some(super::context::ContextOpen {
                            subject: crate::model::ContextSubject::Stage {
                                depot: "yardr".into(),
                                flow: "managed".into(),
                                flow_type: "".into(),
                                stage: "new".into(),
                            },
                            tab: super::context::ContextTab::Stage,
                            served_open: false,
                            stage_whole: false,
                            prompt_whole: false,
                            role_whole: false,
                        });
                        effects.extend(model.open_context("yardr", "managed", "", "new"));
                    }
                    // The served shot opens the drawer on yardr's
                    // default flow at new, as above, on its Group tab
                    // with the serving picker open and a group marked,
                    // as a pick leaves it. The mark is posed blind, from
                    // the data the state is served; the coverage test
                    // pins the rule it stands under. A debug build's
                    // alone, as above.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("lines-served") {
                        self.context = Some(super::context::ContextOpen {
                            subject: crate::model::ContextSubject::Stage {
                                depot: "yardr".into(),
                                flow: "default".into(),
                                flow_type: "".into(),
                                stage: "new".into(),
                            },
                            tab: super::context::ContextTab::Group,
                            served_open: true,
                            stage_whole: false,
                            prompt_whole: false,
                            role_whole: false,
                        });
                        self.line_served_marks.insert(
                            ("yardr".to_string(), "new".to_string(), "r-1".to_string()),
                            "reviewers".to_string(),
                        );
                        effects.extend(model.open_context("yardr", "default", "", "new"));
                    }
                    // The Build shots open yardr's default flow on its third
                    // view, as a press on Build does: the depot's line is
                    // read, and the pane draws it once the call answers (the
                    // panel shots then pick their stage, as `shot_line_window`
                    // does). A debug build's alone, as above, and a unix one's.
                    #[cfg(all(debug_assertions, unix))]
                    if std::env::var("FOOTPLATE_SHOT")
                        .as_deref()
                        .is_ok_and(crate::shot::builds)
                    {
                        effects.extend(model.set_flow_view(crate::model::FlowView::Build));
                    }
                    // The crew shots open the drawer on the yardmaster's
                    // conversation, as a press on its Context button
                    // does: the first depot's line and the member's prime
                    // are read, and the drawer shows them once the calls
                    // answer, on the Role tab or, for the prime's shot,
                    // the Prime one. A debug build's alone, as above.
                    #[cfg(debug_assertions)]
                    if let shot @ ("crew-context" | "crew-prime") =
                        std::env::var("FOOTPLATE_SHOT").unwrap_or_default().as_str()
                    {
                        self.context = Some(super::context::ContextOpen {
                            subject: crate::model::ContextSubject::Crew {
                                depot: "footplate".into(),
                                member: "yardmaster".into(),
                            },
                            tab: match shot {
                                "crew-prime" => super::context::ContextTab::Prime,
                                _ => super::context::ContextTab::Role,
                            },
                            served_open: false,
                            stage_whole: false,
                            prompt_whole: false,
                            role_whole: false,
                        });
                        effects.extend(model.open_crew_context("footplate", "yardmaster"));
                    }
                    // The Agents view's shots open it over the yardmaster's
                    // conversation, as a press on the rail's item does, on
                    // the entry the state names: the yard was asked as it was
                    // read, and the view shows the answer when it comes. A
                    // debug build's alone, as above.
                    #[cfg(debug_assertions)]
                    match std::env::var("FOOTPLATE_SHOT").as_deref() {
                        Ok(
                            "agents-pane"
                            | "agents-providers"
                            | "agents-windows"
                            | "agents-needs"
                            | "agents-models-unknown"
                            | "agents-models-earlier"
                            | "agents-ledger"
                            | "agents-fresh"
                            | "agents-unstaged",
                        ) => self.agents_open = true,
                        // OpenAI's row, whose groups are paused, with its
                        // "…" menu open: Turn on and Remove sign-in. A shot
                        // has no pointer to press it.
                        Ok("agents-menu") => {
                            self.agents_open = true;
                            self.providers_menu = Some("block word codex".to_string());
                        }
                        Ok("agents-groups") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Groups;
                        }
                        // The Pages sheet over the yardmaster's
                        // conversation, as a press on its item leaves it:
                        // its note box is made as the frame is drawn.
                        Ok(
                            "pages" | "pages-crew" | "pages-held" | "pages-edge" | "pages-deck"
                            | "pages-comment-on" | "pages-preedit" | "pages-checking"
                            | "pages-check-failed" | "pages-reading" | "pages-links"
                            | "pages-link-form",
                        ) => {
                            self.pages.open = true;
                            // Drawn only where the shot's yard answers for
                            // a page's links.
                            self.pages.links_open = true;
                            self.read_pages(cx);
                            self.ask_view_as(cx);
                        }
                        // The held Providers frame's three states: Muse's ⋯
                        // menu open, as a press leaves it; Codex's off
                        // refused, as the yard's answer leaves it (its words
                        // the yard's own for a group removed since); and Kimi's
                        // Remove sign-in… asking. A shot has no pointer.
                        Ok("agents-providers-menu") => {
                            self.agents_open = true;
                            self.providers_menu = Some("block word muse".to_string());
                        }
                        Ok("agents-providers-refused") => {
                            self.agents_open = true;
                            let _ = model.provider_step_read(
                                "codex",
                                crate::model::ProviderStep::Off,
                                &[],
                                Err(crate::api::Error::Refused {
                                    code: "error".into(),
                                    message: "group neon-reviewers: not found".into(),
                                }),
                            );
                            self.providers_failed = Some((
                                "codex".to_string(),
                                crate::model::ProviderStep::Off,
                                Vec::new(),
                            ));
                        }
                        Ok("agents-providers-remove") => {
                            self.agents_open = true;
                            self.providers_confirm = Some("kimi".to_string());
                        }
                        // The page by account: the full yard's with the first
                        // account's ⋯ menu open, as the frame has it.
                        Ok(
                            state @ ("agents-accounts"
                            | "agents-accounts-states"
                            | "agents-accounts-new"
                            | "agents-accounts-none"),
                        ) => {
                            self.agents_open = true;
                            self.providers_menu = (state == "agents-accounts")
                                .then(|| "account claude claude ambient".to_string());
                        }
                        // The Harnesses frames: Claude Code's models open
                        // with Codex's ⋯ menu; Codex's Remove sign-in…
                        // asking; and a new yard, with neither.
                        Ok(
                            state @ ("agents-harnesses"
                            | "agents-harnesses-remove"
                            | "agents-harnesses-new"),
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Harnesses;
                            match state {
                                "agents-harnesses" => {
                                    self.harness_open = Some("claude".to_string());
                                    self.providers_menu = Some(super::harnesses::band_key("codex"));
                                }
                                "agents-harnesses-remove" => {
                                    self.providers_confirm = Some("codex".to_string());
                                }
                                _ => {}
                            }
                        }
                        // The frame's two states: reviewers' ⋯ menu open, as
                        // a press would leave it, and kimi-builders' resume
                        // refused, as the yard's answer leaves it, since a
                        // shot has no pointer to press with.
                        Ok("agents-groups-menu") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Groups;
                            self.providers_menu = Some(super::agents::menu_key("reviewers"));
                        }
                        // The Edit panel's state: builders' panel open
                        // with its model changed, posed once the groups
                        // are read (`shot_group_edit`).
                        Ok(
                            "agents-groups-edit"
                            | "agents-groups-edit-model"
                            | "agents-groups-edit-list"
                            | "agents-groups-edit-other"
                            | "agents-groups-edit-offers",
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Groups;
                        }
                        Ok("agents-groups-failed") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Groups;
                            self.agents_failed = Some((
                                "kimi-builders".to_string(),
                                "Kimi is not signed in on this machine.".to_string(),
                                false,
                            ));
                        }
                        // The unfolded queue shot stands with all parked
                        // beads shown, as pressing "N more" leaves it.
                        Ok("decide-unfolded") => self.decide_parked_all = true,
                        // The put-aside shots stand in Put aside, as a
                        // press on its row leaves it; the decline shot with
                        // the run card's Decline pressed, its words asked.
                        Ok("decide-aside" | "decide-aside-gone") => {
                            self.decide_section = super::decide::DecideSection::Aside;
                        }
                        // An open question with Decline pressed, its words
                        // asked for.
                        Ok("decide-decline") => {
                            self.declining = Some(("bead-a".to_string(), 3));
                        }
                        Ok("decide-aside-decline") => {
                            self.decide_section = super::decide::DecideSection::Aside;
                            self.declining = Some(("bead-p".to_string(), 22));
                        }
                        // The Yard view's Agents & you, of the operator and
                        // a member, with its Shell cards row off, its confirm
                        // open, on, and refused by a yard from before the
                        // switch, and off, confirm and on at an address; and
                        // with the three switches, and General cards' confirm.
                        Ok(
                            "yard-agents-you"
                            | "yard-agents-you-member"
                            | "yard-shell-cards"
                            | "yard-shell-cards-confirm"
                            | "yard-shell-cards-on"
                            | "yard-shell-cards-old"
                            | "yard-shell-cards-far"
                            | "yard-shell-cards-far-confirm"
                            | "yard-shell-cards-far-on"
                            | "yard-switches"
                            | "yard-general-cards-confirm",
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::AgentsYou;
                        }
                        // The Yard view's Connection, of this machine's
                        // yard and of a far one behind the edge.
                        Ok("yard-connection" | "yard-connection-edge") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Connection;
                        }
                        // The Yard view's Telemetry, on, off and read.
                        Ok("yard-telemetry" | "yard-telemetry-off" | "yard-telemetry-reading") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Telemetry;
                        }
                        // The Yard view's Start at login, off and on as
                        // the shot's yardr says.
                        Ok("yard-start-at-login" | "yard-start-at-login-on") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::StartAtLogin;
                        }
                        Ok("agents-routing") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Routing;
                        }
                        // The Routing frame: stage new, the third band's
                        // ⋯ open, as a press would leave it.
                        // The route edit's shots: stage new, posed once
                        // the routes are read (`shot_route_edit`).
                        Ok(
                            "agents-routing-edit"
                            | "agents-routing-edit-pick"
                            | "agents-routing-delete",
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Routing;
                            self.agents_stage = Some("new".to_string());
                        }
                        Ok("agents-routing-new") => {
                            self.agents_open = true;
                            self.agents_entry = super::yard::YardEntry::Routing;
                            self.agents_stage = Some("new".to_string());
                            // The shot's yard is a unix one's alone.
                            #[cfg(unix)]
                            {
                                self.providers_menu = Some(super::agents::route_menu_key(
                                    crate::shot::FRAME_ROUTE_MENU,
                                ));
                            }
                        }
                        _ => {}
                    }
                    // The decisions shots stand with the history open; the
                    // filtered one with `docs` typed in its filter, as a
                    // `/` and the word would. A debug build's alone.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("decisions") | Ok("decisions-filtered") | Ok("decisions-more")
                    ) {
                        // The shot's yard serves no `UserOpenAsks`, so its
                        // state came whole: the history is held, and what
                        // opening it would read is not read.
                        let _ = model.toggle_decided();
                        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("decisions-filtered") {
                            model.set_decide_filter("docs");
                            set_input_value(self.handle, &self.filter, "docs".to_string(), cx);
                        }
                    }
                    // The filtered queue shots stand with words typed in the
                    // column's filter: a depot's name, which finds rows of
                    // two groups, and one that finds nothing. A debug
                    // build's alone.
                    #[cfg(debug_assertions)]
                    if let Some(words) = match std::env::var("FOOTPLATE_SHOT").as_deref() {
                        Ok("decide-filtered") => Some("yardr"),
                        Ok("decide-filtered-none") => Some("zebra"),
                        _ => None,
                    } {
                        model.set_decide_filter(words);
                        set_input_value(self.handle, &self.filter, words.to_string(), cx);
                    }
                    // The Change shot stands with the taken card's Change
                    // open, as its button leaves it. A debug build's alone.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("decide-default-change") {
                        model.open_change("signalbox-cw5t", 9);
                    }
                    // The edge-connect shot stands on "Use it from your
                    // phone" as it waits for the approval, posed as yardr's
                    // first document leaves it: nothing is run and no page
                    // opens. A debug build's alone.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("edge-connect") {
                        self.phone.account = super::state::Account::Had;
                        let ends = chrono::Utc::now() + chrono::TimeDelta::seconds(630);
                        self.edge_connect = Some(super::state::EdgeConnecting {
                            _run: None,
                            code: Some(crate::setup::EdgeCode {
                                edge_key: "Hh7vUqkq0Yw1oT3mZb5cD8eF2gJ4kL6nP9rS1tV3xYQ=".into(),
                                yard_key: "q2Wm8Rk4Tn6Yb1Xc3Vf5Zg7Hj9Lp0Ds2Qa4Se6Ru8Iw=".into(),
                                name: "demo".into(),
                                code: "WQ4F-7K2M".into(),
                                connect_url: "https://my.yardr.dev/connect".into(),
                                expires: ends.to_rfc3339(),
                            }),
                            _following: None,
                        });
                    }
                    // The pair-qr shot stands on the decided pairing card
                    // with the transient posed as the approval answered
                    // it, so the screen draws its QR, code and minutes
                    // with End; the pair-ended shot with the sitting
                    // posed ended, as End leaves it. A debug build's
                    // alone.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("pair-qr") | Ok("pair-ended")
                    ) {
                        effects.extend(model.show_decided("bead-s", 7));
                        effects.extend(model.select(Selected::Decided("bead-s".into(), 7)));
                        let ends = chrono::Utc::now() + chrono::TimeDelta::minutes(10);
                        let posed = match std::env::var("FOOTPLATE_SHOT").as_deref() {
                            Ok("pair-ended") => ApprovalPairing::Ended {
                                bead: "bead-s".into(),
                                ask: 7,
                                device: "watch".into(),
                                user: "jo".into(),
                                expired: false,
                            },
                            _ => ApprovalPairing::Shown {
                                bead: "bead-s".into(),
                                ask: 7,
                                pairing: crate::api::AskPairing {
                                    user: "jo".into(),
                                    device: "watch".into(),
                                    code: "K7QM-2XPD".into(),
                                    address: "https://mac.example.net".into(),
                                    expires: ends.to_rfc3339(),
                                    qr: "https://mac.example.net#K7QM-2XPD".into(),
                                    ..crate::api::AskPairing::default()
                                },
                                ending: false,
                                end_refused: String::new(),
                            },
                        };
                        self.approval_pairing = Some(posed);
                    }
                }
                self.model = Some(model);
                // As of a held yard: what the state read again says of a
                // write that got no answer settles it.
                let session = self.session;
                self.settled(session, Vec::new(), cx);
                // The screen shot opens the session's screen over
                // the window, as its Screen control does: the yard
                // holds the shot's bytes, and they show when they
                // come. The screen-hosted shot opens it the same
                // way: its yard is a hosted one from before the
                // yard served the screen down the link, so it
                // refuses the read as such, and the card says the
                // screen is read on the yard's machine. The
                // screen-refused shot opens it too, and its yard
                // refuses the read in many words, which the pane
                // shows in red. The screen-stopped shot's yard answers
                // the first read and refuses the next, which the
                // window makes by itself, and the screen-live one's
                // streams it, for the two of typing too, which shot_typing
                // poses. The screen-wide shot opens it
                // too, whose
                // pane is wider than the window, and which stands it
                // scrolled to the end of its lines, as a swipe to the
                // right would: past the end, where the layout stops,
                // as the page shot above. A debug build's alone, as
                // above, and a unix one's.
                #[cfg(all(debug_assertions, unix))]
                if matches!(
                    std::env::var("FOOTPLATE_SHOT").as_deref(),
                    Ok("screen")
                        | Ok("screen-hosted")
                        | Ok("screen-refused")
                        | Ok("screen-stopped")
                        | Ok("screen-wide")
                        | Ok("screen-live")
                        | Ok("screen-typing")
                        | Ok("screen-typing-refused")
                ) {
                    self.screen_open = Some(super::screen::ScreenOpen::new(
                        crate::shot::SCREEN_OPEN.to_string(),
                        None,
                    ));
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("screen-wide") {
                        self.screen_scroll
                            .set_offset(gpui::point(px(-1_000_000.), px(0.)));
                    }
                    // Before the conversation's mail is read, which else is at
                    // times marked read ahead of the first frame.
                    self.sync_covered(cx);
                    self.read_screen(cx);
                    self.shot_typing(cx);
                }
                // The yard answers: the away screen's details are shut,
                // for the next time it is away.
                self.away_details = false;
                // Where a way's fields stand open on the away screen, they
                // and the screen stand: what is typed stays in the field,
                // and the screen says the yard answers again. Shutting
                // them would give the keys to the line, and the rest of a
                // pairing's code to the yard that came back.
                if self.down.is_some() && self.adding.is_some() && !self.settings_open {
                    self.answered_while_adding = true;
                } else {
                    // The fields of a way to a yard stood where this yard is
                    // drawn now: they are asked for no longer, and the line
                    // has the keys, not a field that is not in view.
                    if self.down.take().is_some() && self.adding.is_some() && !self.settings_open {
                        self.shut_adding(cx);
                    }
                }
                self.unreached.remove(&self.yard);
                if fresh {
                    // The yard was opened: the line has what was typed in
                    // the row that is open, before the yard was left.
                    if let (Some(model), Some(late)) = (self.model.as_mut(), self.late.take()) {
                        model.notice = late;
                    }
                    let to = self.model.as_ref().and_then(|m| m.selected().cloned());
                    self.typed_back(to.as_ref(), None, cx);
                }
                // A yard just opened had no row open, so `turned` puts back
                // what is kept as well: it was taken above, and the line
                // stays as it is.
                self.turned(open, None, cx);
                // A yard read again moves nothing the person reads: only a
                // row that is not the one that stood there shows its newest,
                // or its card from the top. A yard just opened had none.
                let stands = self.model.as_ref().and_then(|m| m.selected()) == stood_on.as_ref();
                if fresh || !stands {
                    self.new_below = 0;
                    self.scroll_to_newest();
                    // A card that is to be put back where it stood is not
                    // told to its top after that.
                    if self.returning.is_none() {
                        self.decision.scroll_to_item(0);
                    }
                }
                // What the yard did not give while it was away is asked for
                // again.
                self.images
                    .retain(|_, picture| matches!(picture, Picture::Here(_)));
                self.shown(cx);
                self.pictures(cx);
                self.run(effects, cx);
                self.schedule_return(cx);
                // What arrived while the yard was away.
                self.news(cx);
                // The search box stood through it, and asks once more.
                self.search_again(cx);
                // The search shots open the box with words typed, once the
                // yard is read, as a person does. A debug build's alone, as
                // above, and a unix one's.
                #[cfg(all(debug_assertions, unix))]
                if fresh && let Some(words) = crate::shot::search_words() {
                    let (handle, entity) = (self.handle, cx.entity());
                    cx.defer(move |cx| {
                        let _ = handle.update(cx, |_, window, cx| {
                            entity.update(cx, |this, cx| {
                                this.shot_search(words, window, cx);
                                if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("search-done") {
                                    this.shot_search_done(cx);
                                }
                            })
                        });
                    });
                }
                // The voice shot taps the Voice button once the yard is
                // read, as a person does: the session stands in the open
                // conversation, and the stand-in's socket says the words
                // the caption shows. Once. A debug build's alone, as above,
                // and a unix one's. The other voice shots leave it standing.
                #[cfg(all(debug_assertions, unix))]
                if self.voices == 0
                    && crate::shot::voice().is_some()
                    && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("voice")
                {
                    self.toggle_voice(cx);
                }
                // The draft-over-edge shot poses what a send leaves when the
                // edge would not carry a whole file: a screenshot of about
                // 3 MB attached to the yardmaster's draft, taken off it as
                // `send` takes the files, and put back as `unsent` puts them,
                // marked with the words `model::over_edge` gives, the line
                // holding what was typed. Once, as the yard is opened. The
                // way to those words through the edge is the tests' of
                // `rail::post`. A debug build's alone, as above, and a unix
                // one's.
                #[cfg(all(debug_assertions, unix))]
                if fresh && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("draft-over-edge") {
                    let to = "yardmaster";
                    let bytes = crate::shot::screenshot();
                    let why = crate::model::over_edge(bytes.len());
                    let found = draft::Found {
                        name: "screenshot.png".to_string(),
                        size: bytes.len() as u64,
                        bytes,
                        refused: None,
                    };
                    let id = self.attach(to, found, cx);
                    let files = self.drafts.take(to);
                    let yard = self.yard.clone();
                    let unsent = Unsent {
                        text: "Here is the screen where the build stops.".to_string(),
                        files,
                        answering: None,
                        at: Some(id),
                        why,
                        no_replies: false,
                    };
                    self.unsent(&yard, to, to, unsent, cx);
                }
                // The replying shot poses what a press on Reply under the
                // yardmaster's last letter leaves: the line over the box that
                // names it, a few words typed, and the pointer still on the
                // letter. A debug build's alone, as above.
                #[cfg(debug_assertions)]
                if fresh && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("replying") {
                    let letter = draft::Answering {
                        seq: 16,
                        from: "yardmaster".to_string(),
                        line: "The next release has no blockers.".to_string(),
                    };
                    self.answer("yardmaster", Some(letter), cx);
                    self.set_line("Then cut it on Monday.".to_string(), cx);
                    self.react_hover = Some((16, super::state::Piece::Body));
                }
                // The yard answers: what a start could not start is
                // healed, whatever turn of the follower this is.
                self.switch_troubles = Vec::new();
            }
            Update::Event(event) => {
                // A voice session in the conversation is given the other
                // side's mail as it arrives.
                self.voice_hears(&event);
                // The last filing mailed is given the yardmaster's answer
                // the same way.
                self.line_hears(&event);
                self.change(cx, |m| m.event(&event))
            }
            Update::Down(why, short) => {
                self.down = Some(why);
                self.away = Away::Trying;
                self.unreached.insert(self.yard.clone(), short);
                // The question before stopping is for a yard that
                // answers; where it went away, it is asked anew.
                self.switch_question = None;
            }
            Update::Out(why) => {
                self.down = Some(why);
                self.away = Away::Out;
                self.unreached
                    .insert(self.yard.clone(), session::PAIR_AGAIN);
                self.switch_question = None;
                self.leave_main(cx);
            }
            Update::SignedOut(why) => {
                self.down = Some(why);
                self.away = Away::SignedOut;
                self.unreached
                    .insert(self.yard.clone(), session::SIGN_IN_AGAIN);
                self.switch_question = None;
                self.leave_main(cx);
            }
            Update::Removed => {
                let yard = self.yard.clone();
                self.yard_removed(&yard, cx);
                return;
            }
        }
        // The follower asks a yard that is away every few seconds: the
        // switch is read where that changed what answers, and not again
        // for every asking.
        if was_down != self.down.is_some() {
            self.refresh_switch(cx);
        }
        // A voice session that waits for the yard's answer is told it went.
        if self.down.is_some() && !was_down {
            self.voice_yard_away(cx);
        }
        cx.notify();
    }

    /// Changes the model of the following `session`, wherever its yard is
    /// by now: the open yard's as [`Footplate::change`] does, and that of
    /// a yard that is held with nothing shown, its calls made by its own
    /// client and what arrived in it told of as its. A yard followed no
    /// longer has none to change.
    pub(crate) fn change_in(
        &mut self,
        session: u64,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Model) -> Vec<Effect>,
    ) {
        if session == self.session {
            return self.change(cx, f);
        }
        let Some((yard, held)) = self.held.iter_mut().find(|(_, h)| h.session == session) else {
            return;
        };
        let Some(model) = held.model.as_mut() else {
            return;
        };
        let effects = f(model);
        let (yard, news) = (yard.clone(), model.take_news());
        self.run_in(session, effects, cx);
        self.tell(&yard, news, false, cx);
        cx.notify();
    }

    /// The model of the following `session`, of the open yard or of one
    /// that is held.
    pub(crate) fn model_in(&mut self, session: u64) -> Option<&mut Model> {
        if session == self.session {
            return self.model.as_mut();
        }
        let held = self.held.values_mut().find(|h| h.session == session)?;
        held.model.as_mut()
    }

    /// Changes the open yard's model and does what the change asks for. A
    /// conversation shows its newest, and the yard its notices; the open
    /// card never moves for mail or notices arriving.
    pub(crate) fn change(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Model) -> Vec<Effect>,
    ) {
        self.change_in_window(None, cx, f);
    }

    /// Like [`Self::change`], passing `window` through to the composer line so
    /// row and mode switches update text and placeholder immediately instead of
    /// deferring behind a borrowed window.
    pub(crate) fn change_in_window(
        &mut self,
        mut window: Option<&mut Window>,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Model) -> Vec<Effect>,
    ) {
        let line_preview = self.drawer.is_some() && self.line_list_open();
        let Some(model) = self.model.as_mut() else {
            return;
        };
        let before_sel = model.selected().cloned();
        // The row the line is typed in: the open row, or the yardmaster's
        // conversation where it stands beside Build.
        let before_row = Self::line_row(model);
        let before_span = model.span();
        let before_notices = model.notices().len() + model.yard_mail().len();
        let before_files = model.delivered_count();
        let before_codes = model.codes_read();
        let effects = f(model);
        // What was selected over a sign-in code is a copy of it, and goes
        // with the code: it is let go of with its card.
        if model.codes_read() < before_codes {
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
        let after_sel = model.selected().cloned();
        if line_preview && (before_sel != after_sel || model.flow_view() != FlowView::List) {
            self.drawer = None;
        }
        let after_row = Self::line_row(model);
        if let (Some(Selected::Conversation(name)), Some(Selected::Decision(_))) =
            (&before_sel, &after_sel)
        {
            self.back_position = Some(name.clone());
        }
        let returning_here = match (&before_sel, &after_sel) {
            (
                Some(Selected::Decision(_) | Selected::Decided(_, _) | Selected::Bead(_)),
                Some(Selected::Conversation(name)),
            ) => self.back_position.take().is_some_and(|back| back == *name),
            _ => false,
        };
        if before_sel != after_sel {
            if self.inspector.line_return.take().is_some() {
                self.bead_full = false;
            }
            self.depot_panel = None;
            // Another row is open than the one the yard was left on.
            self.returning = None;
            // A bead open full width shuts the drawer: one bead view
            // shows.
            if matches!(&after_sel, Some(Selected::Bead(_))) {
                self.drawer = None;
            }
            // The context drawer follows what it stands on: a stage's
            // the Lines views, a member's its conversation. Leaving
            // them shuts it, here and in the model, whose Line read
            // belonged to the depot it stood on.
            let follows = match self.context.as_ref() {
                Some(open) => match open.crew_member() {
                    Some(member) => {
                        matches!(&after_sel, Some(Selected::Conversation(open)) if open == member)
                    }
                    None => matches!(
                        &after_sel,
                        Some(
                            Selected::Arrivals
                                | Selected::Line(_)
                                | Selected::Flow(_, _, _)
                                | Selected::NoLine
                        )
                    ),
                },
                None => true,
            };
            if !follows {
                self.context = None;
                model.shut_context();
            }
            // The pointer's mark on a letter goes with the row. A letter
            // that is not drawn is told of no leave, so a pointer that
            // goes while the row is away would leave the mark standing,
            // and the bar would be over that letter when the row is open
            // again. Its emoji's mark goes with it, for the same reason.
            self.react_hover = None;
            match &after_sel {
                Some(Selected::Decision(_))
                | Some(Selected::Decided(_, _))
                | Some(Selected::Grants)
                | Some(Selected::Teammates)
                | Some(Selected::Pairing)
                | Some(Selected::Arrivals)
                | Some(Selected::Bead(_)) => {
                    self.decision.scroll_to_item(0);
                }
                // A scrolled conversation keeps its place. At the end,
                // a card may have grown from its preview while in Decide.
                _ if returning_here && !self.at_bottom() => {}
                _ => {
                    self.back_position = None;
                    self.new_below = 0;
                    self.scroll_to_newest();
                }
            }
        } else if before_row != after_row && model.thread().is_some() {
            // The yardmaster's conversation came to stand beside Build, or
            // another took its place: it shows its newest, as it opens.
            self.new_below = 0;
            self.scroll_to_newest();
        } else {
            match &after_sel {
                _ if model.thread().is_some() => {
                    // What is older than the oldest shown before was put in
                    // above it, what is newer than the newest below.
                    let (above, below) = match before_span {
                        Some((oldest, newest)) => (
                            model.span().is_some_and(|(now, _)| now < oldest),
                            model.mails_after(newest),
                        ),
                        None => (false, model.mails_after(0)),
                    };
                    if above || below > 0 {
                        if self.bottom_pending || self.at_bottom() {
                            self.scroll_to_newest();
                        } else {
                            // New mail below a view that stands scrolled
                            // up: the view does not move by itself, and
                            // the jump control carries how many arrived.
                            // Nor does it move for older mail above it.
                            if above {
                                self.keep_place();
                            }
                            self.new_below += below;
                        }
                    }
                }
                Some(Selected::Yard)
                    if model.notices().len() + model.yard_mail().len() != before_notices =>
                {
                    self.scroll_to_newest();
                }
                // A delivery's files that came after its notice make the
                // row taller where the view stands: a view at its newest
                // stays there, and one scrolled up is the reader's.
                Some(Selected::Yard)
                    if model.delivered_count() != before_files
                        && (self.bottom_pending || self.at_bottom()) =>
                {
                    self.scroll_to_newest();
                }
                _ => {}
            }
        }
        self.turned(before_row, window.as_deref_mut(), cx);
        // The selection leads and the mode follows: a row of another mode
        // opens its mode, and the yard remembers it. The row left is the
        // old mode's again when the person steps back. Decide with no card
        // open is left as such.
        if let Some(after) = &after_sel {
            let from = before_sel
                .as_ref()
                .map_or_else(|| self.mode(), Selected::mode);
            let to = after.mode();
            if from != to {
                let mut kept = self.places.get(&self.yard).cloned().unwrap_or_default();
                kept.rows[from.index()] = before_sel.clone();
                kept.lists[from.index()] = (px(0.) - self.rows.offset().y).max(px(0.));
                self.places.insert(self.yard.clone(), kept);
                if to != self.mode() {
                    let yard = self.yard.clone();
                    self.set(self.settings.clone().with_mode(&yard, to), cx);
                }
            }
        }
        self.shown_in_window(window, cx);
        self.pictures(cx);
        self.run(effects, cx);
        self.news(cx);
        cx.notify();
    }

    /// Whether the window shows a conversation of mail, whose view is the
    /// list's: the open row, or the yardmaster's beside Build. The yard row's
    /// notices are a column that scrolls, and a card scrolls as it did.
    pub(crate) fn mail_open(&self) -> bool {
        self.model.as_ref().and_then(|m| m.thread_name()).is_some()
    }

    /// Whether the conversation stands at its newest: the list was told to,
    /// or its last row ends at the bottom of the view; the yard row's scroll
    /// offset is at the bottom, within a pixel.
    pub(crate) fn at_bottom(&self) -> bool {
        if self.mail_open() {
            let items = self.mail.item_count();
            if self.mail.logical_scroll_top().item_ix >= items {
                return true;
            }
            let view = self.mail.viewport_bounds();
            return self
                .mail
                .bounds_for_item(items - 1)
                .is_some_and(|last| last.bottom() <= view.bottom() + px(1.));
        }
        let offset = self.conversation.offset();
        let max = self.conversation.max_offset();
        offset.y + max.y <= px(1.)
    }

    /// How far the view of the open conversation stands above its newest,
    /// as the heights the list has measured say: the rows below the view
    /// were all in it when the view came up from the newest, and what the
    /// view moved over above it is measured a view and more ahead, so the
    /// distance is exact over the ground a view has covered.
    pub(crate) fn mail_above_newest(&self) -> Pixels {
        (self.mail.max_offset_for_scrollbar().y + self.mail.scroll_px_offset_for_scrollbar().y)
            .max(px(0.))
    }

    /// Whether the jump control stands over the open conversation: one
    /// is open, the settings are not over it, and its view is above its
    /// newest.
    pub(crate) fn shows_jump(&self) -> bool {
        !self.bottom_pending && !self.covered() && self.mail_open() && !self.at_bottom()
    }

    /// Puts the conversation at its newest: the list is told to stand past
    /// its last row, which the layout of the next frame turns into the
    /// view that ends there, and the jump control stays out of the frame
    /// before it.
    pub(crate) fn scroll_to_newest(&mut self) {
        self.conversation.scroll_to_bottom();
        // A conversation that is not the open row stands as it stood: the
        // place a decision's card was opened from is kept through what the
        // yard answers meanwhile.
        if self.mail_open() {
            self.mail_to_newest();
        }
        self.bottom_pending = true;
        self.anchor = None;
        self.settle = None;
    }

    /// The list of the conversation stands past its last row, as for the
    /// newest, at once.
    pub(crate) fn mail_to_newest(&self) {
        self.mail.scroll_to(ListOffset {
            item_ix: self.mail.item_count(),
            offset_in_item: px(0.),
        });
    }

    /// Older mail is to be put in above the view of the open conversation:
    /// the row at the top of the view stays where it stood. The list keeps
    /// its view through rows put in above a row it stands on, but the line
    /// above the oldest mail, its day's break and its group's head stay at
    /// the front, and older mail that joins the group takes the break and
    /// the head away: where the view's top is in those, the oldest mail's
    /// body is the one kept, with its distance under the top. Taken from
    /// the rows the list was last told of, so that it holds wherever the
    /// rows are put in ([`Footplate::sync_mail`]).
    pub(crate) fn keep_place(&mut self) {
        // More was put in before the last was laid out: the row that was
        // kept first is the one that stands.
        if self.anchor.is_some() {
            return;
        }
        let top = self.mail.logical_scroll_top();
        let anchor = {
            let seen = self.mail_seen.borrow();
            let Some(seen) = seen.as_ref() else {
                return;
            };
            let Some(first) = seen.rows.row_of(0, MailPart::Body) else {
                return;
            };
            let first = ROWS_BEFORE_MAIL + first;
            if top.item_ix < first {
                seen.rows
                    .key(first - ROWS_BEFORE_MAIL)
                    .zip(self.mail.bounds_for_item(first))
                    .map(|(key, body)| Anchor {
                        key,
                        off: body.top() - self.mail.viewport_bounds().top(),
                    })
            } else {
                seen.rows
                    .key(top.item_ix - ROWS_BEFORE_MAIL)
                    .map(|key| Anchor {
                        key,
                        off: px(0.) - top.offset_in_item,
                    })
            }
        };
        self.anchor = anchor;
    }

    /// Tells the list of the open conversation what its mail is now, where
    /// that is not what it was told: the rows that stand in place of the
    /// ones that went, or all of them for another conversation. Made at the
    /// start of a frame, so that the frame is of the list as it is told. A
    /// conversation that is no other than the one the list stands for keeps
    /// its view: what is put in above it, or below it, moves nothing the
    /// reader sees, and the row [`Footplate::keep_place`] kept is put where
    /// it stood.
    pub(crate) fn sync_mail(&mut self, window: &mut Window) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let Some(key) = model.mail_key() else {
            return;
        };
        if self
            .mail_seen
            .borrow()
            .as_ref()
            .is_some_and(|seen| seen.yard == self.yard && seen.key == key)
        {
            return;
        }
        let Some(rows) = model.mail_rows().map(Rc::new) else {
            return;
        };
        let items = ROWS_BEFORE_MAIL + rows.rows();
        // A new ask changes the list even without a mail event.
        let follow = self.at_bottom() && self.anchor.is_none();
        let anchor = self.anchor.take();
        let anchor = match self.mail_seen.take() {
            Some(old) if old.yard == self.yard && old.key.row() == key.row() => {
                let (range, count) = mail_splice(&old.rows, &rows);
                self.mail.splice(range, count);
                anchor
            }
            // Another conversation: the row that was kept was of the other.
            _ => {
                self.mail.reset(items);
                None
            }
        };
        *self.mail_seen.borrow_mut() = Some(MailSeen {
            yard: self.yard.clone(),
            key,
            rows: rows.clone(),
        });
        if self.bottom_pending || follow {
            self.mail_to_newest();
            return;
        }
        let Some(anchor) = anchor else {
            return;
        };
        let Some(row) = rows.row_of_key(anchor.key) else {
            return;
        };
        let item = ROWS_BEFORE_MAIL + row;
        if anchor.off <= px(0.) {
            // The view's top was inside the row, or at its top.
            self.mail.scroll_to(ListOffset {
                item_ix: item,
                offset_in_item: px(0.) - anchor.off,
            });
        } else {
            // The row stood under the top of the view, with rows above it
            // that are not measured: the layout of this frame puts it at the
            // top and measures them, and the next moves the view back up.
            self.mail.scroll_to(ListOffset {
                item_ix: item,
                offset_in_item: px(0.),
            });
            self.settle = Some(anchor.off);
            window.request_animation_frame();
        }
    }

    /// Reads what the foot of the open conversation says of its crew member,
    /// where the yard answers, and keeps the view for it: the line takes its
    /// room in the last row, so a view that stood at the newest stands there
    /// again in the same frame, and one scrolled up is not moved. What the
    /// member did last is asked for as the line begins and by its clock.
    fn sync_crew_line(&mut self, cx: &mut Context<Self>) {
        let line = self
            .model
            .as_ref()
            .filter(|_| self.down.is_none())
            .and_then(Model::crew_line);
        let changed = line != self.crew_line;
        if changed {
            self.crew_line = line;
            self.crew_act.words = None;
            self.crew_act.line += 1;
            self.crew_act.due = None;
            self.crew_working_since = self
                .crew_line
                .as_ref()
                .is_some_and(|(_, state)| *state == model::CrewLine::Working)
                .then(Instant::now);
        }

        // An operator change can leave the line itself unchanged. The act
        // is private to the operator's window, so discard it as soon as the
        // model no longer offers that session's action.
        let can_show_act = self
            .model
            .as_ref()
            .filter(|model| model.crew_line() == self.crew_line)
            .and_then(Model::crew_act_of)
            .is_some();
        if !can_show_act {
            self.crew_act.words = None;
        }

        let working = self
            .crew_line
            .as_ref()
            .is_some_and(|(_, state)| *state == model::CrewLine::Working);
        if working && self.crew_clock.is_none() {
            self.crew_clock = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    let still_working = this.update(cx, |this, cx| {
                        if this
                            .crew_line
                            .as_ref()
                            .is_some_and(|(_, state)| *state == model::CrewLine::Working)
                        {
                            // The row keeps its height as the seconds count,
                            // so the list keeps its measure: without it the
                            // next frame takes the view for one above the
                            // newest, and shows the jump control.
                            cx.notify();
                            this.ask_crew_act(cx);
                            true
                        } else {
                            this.crew_clock = None;
                            false
                        }
                    });
                    if !matches!(still_working, Ok(true)) {
                        break;
                    }
                }
            }));
        } else if !working {
            self.crew_clock = None;
        }

        if !changed {
            return;
        }
        self.ask_crew_act(cx);
        let items = self.mail.item_count();
        if !self.mail_open() || items == 0 {
            return;
        }
        let follow = self.at_bottom() && self.anchor.is_none();
        self.mail.remeasure_items(items - 1..items);
        if follow {
            self.mail_to_newest();
        }
    }

    /// Asks the yard what the open crew member did last, where the line at
    /// the foot says they work and the time to ask has come: as the line
    /// begins, and [`ACT_AGAIN`] after each answer, while the window can be
    /// seen. A call that failed says nothing and leaves the line without an
    /// act; one the yard refused is not made again on this connection.
    fn ask_crew_act(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if self.crew_act.asking
            || self.pages.window_hidden
            || self.client.is_none()
            || self.crew_act.due.is_some_and(|due| now < due)
        {
            return;
        }
        // The line is the last frame's, and the model may have moved on: the
        // next frame changes the line, and asks for what it then says.
        let Some(name) = self
            .model
            .as_ref()
            .filter(|model| model.crew_line() == self.crew_line)
            .and_then(Model::crew_act_of)
        else {
            return;
        };
        self.crew_act.asking = true;
        let line = self.crew_act.line;
        let session = name.clone();
        self.ask(
            cx,
            move |client, _| client.session_action(&session),
            move |this, answer, cx| {
                this.crew_act.asking = false;
                let Some(model) = this.model.as_mut() else {
                    return;
                };
                if answer.as_ref().is_err_and(|err| !err.passes()) {
                    model.crew_act_refused();
                }
                if this.crew_act.line != line {
                    return;
                }
                if model.crew_act_of().as_deref() != Some(name.as_str()) {
                    this.crew_act.words = None;
                    return;
                }
                this.crew_act.words = answer.ok().and_then(|act| model.crew_act(&name, act));
                this.crew_act.due = Some(cx.background_executor().now() + ACT_AGAIN);
                cx.notify();
            },
        );
    }

    /// The window keeps what it knows of the scroll beyond the model's
    /// changes: the list is told what the mail is, the wheel moves it, and
    /// the layout applies a jump to the newest. What the window keeps of it
    /// is brought up to date whenever it draws, before it decides on the
    /// jump control.
    pub(crate) fn reconcile_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The row kept at the top of the view by the frame before: now the
        // view goes back up by what it stood under the top.
        let settled = self.settle.take();
        self.sync_mail(window);
        self.sync_crew_line(cx);
        if let Some(off) = settled {
            self.mail.scroll_by(px(0.) - off);
        }
        self.come_back(window);
        // A resize keeps a conversation that stood at its newest there:
        // the view is counted from the top, so a smaller one ends above
        // it. One scrolled up is not moved. A jump the layout has not
        // put there yet counts as standing there. What a card shows is no
        // part of it: the conversation stands as it stood, behind the card.
        let shown = self.mail_open()
            || matches!(
                self.model.as_ref().and_then(|m| m.selected()),
                Some(Selected::Yard)
            );
        if shown {
            let size = match self.mail_open() {
                true => self.mail.viewport_bounds().size,
                false => self.conversation.bounds().size,
            };
            if let Some((stood_size, stood_bottom)) = self.stood
                && size != stood_size
                && stood_bottom
            {
                self.scroll_to_newest();
            }
            self.stood = Some((size, self.bottom_pending || self.at_bottom()));
        }
        if self.bottom_pending {
            self.bottom_pending = false;
            return;
        }
        if shown && self.at_bottom() {
            self.new_below = 0;
        }
        // Not in the frame that has the kept row at the top: it stands off
        // its place until the next.
        if self.settle.is_none() {
            self.reach_top(cx);
        }
        // The arrivals shots show the list's end, where the arrivals row
        // stands, and the decisions-more shot the same, where the history's
        // more row is: a debug build's alone, as the page shot's stand at
        // its card's end. The layout says how far the end is, so the frame
        // that first has it whole stands there; past that the list is
        // the reader's.
        #[cfg(debug_assertions)]
        if matches!(
            std::env::var("FOOTPLATE_SHOT").as_deref(),
            Ok("yardmaster") | Ok("arrivals") | Ok("arrival") | Ok("decisions-more")
        ) {
            let max = self.rows.max_offset().y;
            if max > px(0.) && self.rows.offset().y == px(0.) {
                let mut at = self.rows.offset();
                at.y = px(0.) - max;
                self.rows.set_offset(at);
            }
        }
        // The column-top shot stands the head of mail 15 at the list's top
        // once the layout has the conversation, still at its newest as it
        // opens; past that the list is the reader's. The list is told where
        // the head is among its rows, before they are drawn. A debug build's
        // alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("column-top")
            && self.at_bottom()
            && self.mail.max_offset_for_scrollbar().y > px(0.)
            && let Some(row) = self
                .mail_seen
                .borrow()
                .as_ref()
                .and_then(|seen| seen.rows.row_of_key((15, MailPart::Head)))
        {
            self.mail.scroll_to(ListOffset {
                item_ix: ROWS_BEFORE_MAIL + row,
                offset_in_item: px(0.),
            });
        }
    }

    /// Where the open yard stands, on `row`: what is kept of it when
    /// another yard is opened.
    /// Where the open yard stands, on `row` in `mode`: what is kept of it
    /// when another yard is opened. The row and the list's scroll are the
    /// mode's own; the pane's scroll and the expanded cards are the yard's,
    /// for the row that was open. What other modes kept stands.
    pub(crate) fn place(&self, mode: Mode, row: Selected, mut kept: Place) -> Place {
        let off = match &row {
            // A jump to the newest that the layout has not applied yet
            // is where it stands all the same.
            Selected::Conversation(_) | Selected::Yard if self.bottom_pending => px(0.),
            Selected::Conversation(_) => self.mail_above_newest(),
            Selected::Yard => self.conversation.max_offset().y + self.conversation.offset().y,
            // The board, the lines, the flows, No line, the grants,
            // the teammates, the pairing and the bead read from the top,
            // as a card does.
            Selected::Decision(_)
            | Selected::Waiting(_)
            | Selected::Decided(_, _)
            | Selected::Grants
            | Selected::Teammates
            | Selected::Pairing
            | Selected::Arrivals
            | Selected::Line(_)
            | Selected::Flow(_, _, _)
            | Selected::NoLine
            | Selected::Bead(_) => px(0.) - self.decision.offset().y,
        };
        let model = self.model.as_ref();
        kept.rows[mode.index()] = Some(row);
        kept.lists[mode.index()] = (px(0.) - self.rows.offset().y).max(px(0.));
        kept.off = off.max(px(0.));
        kept.expanded = model.map(|m| m.expanded().clone()).unwrap_or_default();
        kept.texts = model.map(|m| m.texts().clone()).unwrap_or_default();
        kept.decided_expanded = model.is_some_and(Model::decided_expanded);
        kept.quiet_expanded = model.is_some_and(Model::quiet_expanded);
        kept.departures = false;
        kept.flow_view = model.map(Model::flow_view).unwrap_or_default();
        kept.expanded_landings = model
            .map(|m| m.expanded_landings().clone())
            .unwrap_or_default();
        kept.folded_stages = model.map(|m| m.folded_stages().clone()).unwrap_or_default();
        kept.decided_chip = model.and_then(|m| m.decided_chip());
        kept.decided_folds = model.map(|m| m.decided_folds().clone()).unwrap_or_default();
        kept
    }

    /// Puts what is shown where it stood when its yard was left for
    /// another. Not before the yard has answered for what the row shows:
    /// until then the row is shorter than it was, and the layout would
    /// hold the view within that. A conversation's place is counted from
    /// its newest, and how long it is the layout says: so the frame that
    /// first has it whole lays it out, and the one after moves the view.
    pub(crate) fn come_back(&mut self, window: &mut Window) {
        let Some(((row, off), laid)) = self.returning.take() else {
            return;
        };
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let here = match &row {
            Selected::Conversation(_) | Selected::Yard => model.answered(),
            Selected::Decision(bead)
            | Selected::Waiting(bead)
            | Selected::Decided(bead, _)
            | Selected::Bead(bead) => model.has_bead(bead),
            // The board's, a line's, a flow's, No line's, the
            // grants', the teammates' and the pairing's rows came with
            // the state: they are whole at once.
            Selected::Arrivals
            | Selected::Line(_)
            | Selected::Flow(_, _, _)
            | Selected::NoLine
            | Selected::Grants
            | Selected::Teammates
            | Selected::Pairing => true,
        };
        // Under a sheet nothing of the row is laid out, nor with a session's
        // screen in its place.
        if !here || self.covered() {
            self.returning = Some(((row, off), false));
            return;
        }
        // A jump to the newest asked for since is applied by this frame's
        // layout, over any offset set here: the next one has the place.
        if !laid || self.bottom_pending {
            self.returning = Some(((row, off), true));
            window.request_animation_frame();
            return;
        }
        match row {
            Selected::Conversation(_) => {
                // The view goes up by what is left of the distance, as far as
                // the rows above it are measured, and the layout measures a
                // view and more of them each time it moves: so over some
                // frames it stands where it stood. Where the window holds no
                // more mail above and the yard has more, the top asks for it,
                // and the view goes on when it is in.
                let left = off - self.mail_above_newest();
                if left.abs() <= px(1.) {
                    return;
                }
                let top = self.mail.logical_scroll_top();
                if left > px(0.) && top.item_ix == 0 && top.offset_in_item <= px(0.) {
                    // Nothing above to move over. Asked for at the top; with
                    // no more mail to ask for the place is beyond the mail
                    // there is, and the view stays at its oldest.
                    if model.top() == Top::Older {
                        self.returning = Some(((row, off), true));
                    }
                    return;
                }
                self.mail.scroll_by(px(0.) - left);
                self.returning = Some(((row, off), true));
                window.request_animation_frame();
            }
            Selected::Yard => {
                let mut at = self.conversation.offset();
                at.y = (off - self.conversation.max_offset().y).min(px(0.));
                self.conversation.set_offset(at);
            }
            // Where the card is shorter now, the layout stops at its end.
            Selected::Decision(_)
            | Selected::Waiting(_)
            | Selected::Decided(_, _)
            | Selected::Grants
            | Selected::Teammates
            | Selected::Pairing
            | Selected::Arrivals
            | Selected::Line(_)
            | Selected::Flow(_, _, _)
            | Selected::NoLine
            | Selected::Bead(_) => {
                let mut at = self.decision.offset();
                at.y = px(0.) - off;
                self.decision.set_offset(at);
            }
        }
    }

    /// Asks for the older mail of the open conversation when its view
    /// stands within half its height of the top, and the yard has older:
    /// before the top is reached, so that reading upwards rarely waits
    /// there.
    pub(crate) fn reach_top(&mut self, cx: &mut Context<Self>) {
        if self.covered() {
            return;
        }
        let Some(model) = self.model.as_mut() else {
            return;
        };
        let (Some(name), Some((oldest, _)), Top::Older) =
            (model.thread_name(), model.span(), model.top())
        else {
            return;
        };
        // The rows above the view are measured as far as a view and more
        // above it, so the height they add up to is the distance to the
        // top wherever that is less than half the view; it is more than
        // that wherever the top is further. No more rows than a few stand
        // above a view that is near the top.
        let top = self.mail.logical_scroll_top();
        let above = px(0.) - self.mail.scroll_px_offset_for_scrollbar().y;
        if top.item_ix > MAIL_NEAR_TOP || above >= self.mail.viewport_bounds().size.height / 2. {
            return;
        }
        let here = (name.to_string(), oldest, top.item_ix);
        if self.older_at.as_ref() == Some(&here) {
            return;
        }
        self.older_at = Some(here);
        let effects = model.older();
        self.run(effects, cx);
    }

    /// Puts `shown` at its newest at once: the offset is set, not
    /// asked for on the next frame.
    pub(crate) fn to_newest(shown: &ScrollHandle) {
        let max = shown.max_offset();
        let mut at = shown.offset();
        at.y = px(0.) - max.y;
        shown.set_offset(at);
    }

    /// Jumps the open conversation to its newest message: the control
    /// and its key. The list is told at once, so the control is gone in
    /// the frame that follows, and the line keeps the keys.
    pub(crate) fn jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.mail_open() {
            return;
        }
        self.mail_to_newest();
        self.new_below = 0;
        // The reader chose a place since the yard was opened.
        self.returning = None;
        window.focus(&self.line.focus_handle(cx), cx);
        cx.notify();
    }

    /// Whether the keys that move a view (the page keys, the ends, the jump)
    /// move the mail: no sheet covers it, and a conversation is the open row,
    /// or the yardmaster's stands beside Build and its line has the focus.
    /// With the focus elsewhere they move the flow's pane, as they did before
    /// the column.
    pub(crate) fn keys_move_mail(&self, window: &Window, cx: &App) -> bool {
        let open = self
            .model
            .as_ref()
            .is_some_and(|m| m.selected_conversation().is_some());
        !self.covered()
            && self.mail_open()
            && (open
                || self.line.focus_handle(cx).is_focused(window)
                || self.inline_focused(window, cx).is_some())
    }

    /// The scroll of what is shown, where it is a scroll handle's: the open
    /// card's, the board's or the bead's, or the yard row's. A history list
    /// shares the pane's handle; none is shown under settings or for a
    /// conversation of mail, whose view is the list's.
    pub(crate) fn scrolled(&self) -> Option<&ScrollHandle> {
        // The editor's review, where it is what stands: its field scrolls
        // itself.
        if self.editor_open() && self.screen_open.is_none() && !self.sheet_open() {
            return Some(&self.editor_scroll);
        }
        if self.covered() {
            return None;
        }
        if self.inspected_bead().is_some() {
            return Some(self.inspector.scroll(self.bead_full, &self.drawer_scroll));
        }
        let model = self.model.as_ref()?;
        // The type of the flow Build draws, which finds the one it is.
        let kind = model.build_place().map(|(_, _, kind)| kind);
        match model.selected() {
            Some(Selected::Flow(depot, ..))
                if model.building()
                    && self.build_cards.is_none()
                    && self.repo_sheet.is_none()
                    && !self.build_pick.as_ref().is_some_and(|pick| {
                        pick.depot == *depot && Some(pick.flow_type.as_str()) == kind
                    })
                    && !self.build_plus.as_ref().is_some_and(|plus| {
                        plus.depot == *depot && Some(plus.flow_type.as_str()) == kind
                    }) =>
            {
                Some(&self.build_scroll)
            }
            Some(Selected::Yard) => Some(&self.conversation),
            Some(
                Selected::Decision(_)
                | Selected::Waiting(_)
                | Selected::Decided(_, _)
                | Selected::Grants
                | Selected::Teammates
                | Selected::Pairing
                | Selected::Arrivals
                | Selected::Line(_)
                | Selected::Flow(_, _, _)
                | Selected::NoLine
                | Selected::Bead(_),
            ) => Some(&self.decision),
            None if self.decide_history_list() => Some(&self.decision),
            Some(Selected::Conversation(_)) | None => None,
        }
    }

    /// Moves what is shown by a page: down towards the newest, or up
    /// towards the oldest. A page is the height of the view less two
    /// lines, so the eye keeps its place; at an end the view stops.
    pub(crate) fn page(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let line = window.line_height();
        if self.drawer.is_none() && self.keys_move_mail(window, cx) {
            let step = (self.mail.viewport_bounds().size.height - line - line).max(px(0.));
            self.mail.scroll_by(if down { step } else { px(0.) - step });
            // The reader chose a place since the yard was opened.
            self.returning = None;
            cx.notify();
            return;
        }
        let Some(shown) = self.scrolled() else {
            return;
        };
        let step = (shown.bounds().size.height - line - line).max(px(0.));
        let max = shown.max_offset();
        let mut at = shown.offset();
        if down {
            at.y -= step;
        } else {
            at.y += step;
        }
        at.y = at.y.clamp(px(0.) - max.y, px(0.));
        shown.set_offset(at);
        // The reader chose a place since the yard was opened.
        self.returning = None;
        cx.notify();
    }

    /// Puts what is shown at its oldest: the first loaded mail, the
    /// card's top, the yard row's first notice. The focus stays where
    /// it is: unlike the jump to the newest, this is no return to
    /// writing.
    pub(crate) fn jump_oldest(
        &mut self,
        _: &JumpOldest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.keys_move_mail(window, cx) {
            self.mail.scroll_to(ListOffset {
                item_ix: 0,
                offset_in_item: px(0.),
            });
            cx.notify();
            return;
        }
        let Some(shown) = self.scrolled() else {
            return;
        };
        let mut at = shown.offset();
        at.y = px(0.);
        shown.set_offset(at);
        cx.notify();
    }

    /// The jump key: on a conversation the control and its key do the
    /// same thing; on the yard row or a card it puts the view at its
    /// newest too.
    pub(crate) fn jump_newest(
        &mut self,
        _: &JumpNewest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.keys_move_mail(window, cx) {
            self.jump(window, cx);
        } else if let Some(shown) = self.scrolled() {
            Self::to_newest(shown);
            cx.notify();
        }
    }

    /// The web view's base address of the yard the window shows: its
    /// set one, else its usual. None is no web view: the yard's files
    /// say it is not set, and nothing is probed for it.
    pub(crate) fn view_base(&self) -> Option<String> {
        self.settings
            .yard(&self.yard)?
            .view(&self.env.socket)
            .map(str::to_string)
    }

    /// The run base the shown yard uses where none is set: its web
    /// view's host on the sandbox port, or none where it has no view.
    pub(crate) fn run_usual(&self) -> String {
        self.view_base()
            .and_then(|base| Address::parse_view(&base).ok())
            .map(|view| view.run_base().to_string())
            .unwrap_or_default()
    }

    /// The run base the yard the window shows has set: empty where
    /// unset, and of the one yard the environment names, which keeps
    /// none.
    pub(crate) fn run_set(&self) -> String {
        self.settings
            .yard(&self.yard)
            .map(|yard| yard.run_base.clone())
            .unwrap_or_default()
    }

    /// Asks whether the web view answers at the shown yard's base
    /// address: a page carries Open when it does, how to start it when it
    /// does not, and that it is behind a login when it answers one the
    /// browser cannot pass. Once per yard and address while it answers; a
    /// "no" is asked again on a timer while a file's or page's row is
    /// drawn. Off the window's thread, as a call. Where the yard has no
    /// view nothing is asked, and nowhere is probed for it.
    pub(crate) fn view_probe(&mut self, cx: &mut Context<Self>) {
        let Some(base) = self.view_base() else {
            self.view_up = ViewUp::Unknown;
            return;
        };
        let Some(yard) = self.yard_identity(&self.yard) else {
            self.view_up = ViewUp::Unknown;
            return;
        };
        let asked = Probe { yard, base };
        match &self.view_up {
            ViewUp::Asked(asked_) | ViewUp::Answered(asked_, _) if asked_ == &asked => return,
            _ => {}
        }
        // The page shot shows the row with Open and run, and other shots
        // stand on a view that answers: it is taken as answering at its
        // address, so the shot is the row and not the probe. A debug build's
        // alone; where the address reads as none, the probe below says so.
        #[cfg(debug_assertions)]
        if let Some(staged) = shot_view()
            && api::Address::parse_view(&asked.base).is_ok()
        {
            self.view_up = ViewUp::Answered(asked, staged);
            return;
        }
        self.view_up = ViewUp::Asked(asked.clone());
        cx.spawn(async move |this, cx| {
            let base = asked.base.clone();
            let reach = cx
                .background_executor()
                .spawn(async move {
                    api::Address::parse_view(&base).map_or(Reach::Down, |address| reaches(&address))
                })
                .await;
            this.update(cx, |this, cx| {
                if matches!(&this.view_up, ViewUp::Asked(now) if now == &asked) {
                    this.view_up = ViewUp::Answered(asked.clone(), reach);
                    if reach != Reach::Up {
                        this.view_retry(asked, cx);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Asks the web view again after a "no" at `asked`, a refusal of a
    /// login included, in PROBE_AGAIN: a view started after the first probe
    /// is found without a restart. Only while a file's or page's row is
    /// drawn; a "yes" is never asked again, and neither is another yard or
    /// address.
    pub(crate) fn view_retry(&mut self, asked: Probe, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PROBE_AGAIN).await;
            this.update(cx, |this, cx| {
                if !matches!(&this.view_up, ViewUp::Answered(now, reach) if now == &asked && *reach != Reach::Up)
                {
                    return;
                }
                // The timer ticks on while the answer is "no"; the asking
                // waits for a row that shows it.
                if this.rows_shown.get() {
                    this.view_up = ViewUp::Unknown;
                    this.view_probe(cx);
                } else {
                    this.view_retry(asked, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// How the web view answers at the shown yard's address, if that was
    /// asked: what a page is drawn with.
    pub(crate) fn view_up_now(&self) -> Option<Reach> {
        let base = self.view_base()?;
        let yard = self.yard_identity(&self.yard)?;
        match &self.view_up {
            ViewUp::Answered(asked, reach) if asked.yard == yard && asked.base == base => {
                Some(*reach)
            }
            _ => None,
        }
    }

    /// Asks whether the sandbox origin answers at the shown yard's run
    /// base: a note's page carries run beside Open when it does, and why
    /// not when it does not. Once per yard and base while it answers; a
    /// "no" is asked again on a timer while a file's or page's row is
    /// drawn. Off the window's thread, as a call.
    pub(crate) fn run_probe(&mut self, cx: &mut Context<Self>) {
        if self.view_base().is_none() && self.run_set().trim().is_empty() {
            self.run_up = ViewUp::Unknown;
            return;
        }
        let Some(yard) = self.yard_identity(&self.yard) else {
            self.run_up = ViewUp::Unknown;
            return;
        };
        let asked = Probe {
            yard,
            base: self.run_asked(),
        };
        match &self.run_up {
            ViewUp::Asked(asked_) | ViewUp::Answered(asked_, _) if asked_ == &asked => return,
            _ => {}
        }
        // The page shot shows the row with Open and run: both are taken
        // as answering at their addresses, so the shot is the row and
        // not the probes. The edge shots take the origin as not answering,
        // since the edge serves none, and reach no host. A debug build's
        // alone; where an address reads as none, the probe below says so.
        #[cfg(debug_assertions)]
        if let Some(staged) = shot_run()
            && self.run_address().is_some()
        {
            self.run_up = ViewUp::Answered(asked, staged);
            return;
        }
        self.run_up = ViewUp::Asked(asked.clone());
        let run_setting = self.run_set();
        let view_setting = self.view_base().unwrap_or_default();
        cx.spawn(async move |this, cx| {
            let reach = cx
                .background_executor()
                .spawn(async move {
                    run_address_of(&run_setting, &view_setting)
                        .map_or(Reach::Down, |address| reaches(&address))
                })
                .await;
            this.update(cx, |this, cx| {
                if matches!(&this.run_up, ViewUp::Asked(now) if now == &asked) {
                    this.run_up = ViewUp::Answered(asked.clone(), reach);
                    if reach != Reach::Up {
                        this.run_retry(asked, cx);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Asks the sandbox origin again after a "no" at `asked`, a refusal of
    /// a login included, in PROBE_AGAIN: an origin started after the first
    /// probe is found without a restart. Only while a file's or page's row
    /// is drawn; a "yes" is never asked again, and neither is another yard
    /// or base.
    pub(crate) fn run_retry(&mut self, asked: Probe, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PROBE_AGAIN).await;
            this.update(cx, |this, cx| {
                if !matches!(&this.run_up, ViewUp::Answered(now, reach) if now == &asked && *reach != Reach::Up)
                {
                    return;
                }
                // The timer ticks on while the answer is "no"; the asking
                // waits for a row that shows it.
                if this.rows_shown.get() {
                    this.run_up = ViewUp::Unknown;
                    this.run_probe(cx);
                } else {
                    this.run_retry(asked, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// How the sandbox origin answers at the shown yard's run base, if that
    /// was asked: what a note's page is drawn with.
    pub(crate) fn run_up_now(&self) -> Option<Reach> {
        let yard = self.yard_identity(&self.yard)?;
        let asked = Probe {
            yard,
            base: self.run_asked(),
        };
        match &self.run_up {
            ViewUp::Answered(now, reach) if now == &asked => Some(*reach),
            _ => None,
        }
    }

    /// The run base as probed: the setting and the yard's view address,
    /// since the effective base is derived from the view's where none is
    /// set. An address holds no whitespace, so the join tells settings
    /// apart; the probe's yard tells the yards apart.
    pub(crate) fn run_asked(&self) -> String {
        format!(
            "{}\n{}",
            self.run_set(),
            self.view_base().unwrap_or_default()
        )
    }

    /// The sandbox origin's base address of the yard the window shows:
    /// the run base setting where one is set, else the yard's view,
    /// where it has one, on the sandbox port. None where neither reads
    /// as an address.
    pub(crate) fn run_address(&self) -> Option<api::Address> {
        run_address_of(&self.run_set(), &self.view_base().unwrap_or_default())
    }

    /// What `from` was open. When another is now, what is typed stays
    /// with the conversation or the ask it was typed in, and the line has
    /// what was typed in the one that is open, if one is. Where none was
    /// open (decisions with nothing to decide), nothing is left to keep,
    /// and the line has what was kept for the one that is open now before
    /// whatever it holds.
    pub(crate) fn turned(
        &mut self,
        from: Option<Selected>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let to = self.model.as_ref().and_then(Self::line_row);
        // A voice session belongs to the conversation it was started in.
        if !self.voice_is_here() {
            self.end_voice(cx);
        }
        let from = match from {
            Some(from) if Some(&from) != to.as_ref() => from,
            // The same row is open still: the line is as it was.
            Some(_) => return,
            None => {
                self.typed_back(to.as_ref(), window, cx);
                return;
            }
        };
        // What the head said of a session that could not be made was of the
        // row that is left.
        self.voice_refusal = None;
        // What was selected is of the conversation that is no longer shown.
        self.selection
            .update(cx, |selection, cx| selection.clear(cx));
        self.declining = None;
        self.keep_typed(&from, cx);
        let text = self.typed_for(to.as_ref());
        self.set_line_in_window(text, window, cx);
    }

    /// The row the line is typed in: the open row, or the conversation the
    /// window shows beside Build, whose draft the line holds while it
    /// stands. The line is one, and what is typed in it is kept with this
    /// row when another takes it.
    pub(crate) fn line_row(model: &Model) -> Option<Selected> {
        model.thread().or_else(|| model.selected().cloned())
    }

    /// What is typed in the line stays with `from`, the row it was typed
    /// in: the conversation's draft, or the ask's words.
    pub(crate) fn keep_typed(&mut self, from: &Selected, cx: &mut Context<Self>) {
        let typed = self.line.read(cx).value().to_string();
        match from {
            Selected::Conversation(name) => self.drafts.put_text(name, typed),
            Selected::Decision(bead) => {
                if let Some(ask) = self.model.as_ref().and_then(|m| m.current_for(bead)) {
                    self.ask_words.insert((bead.clone(), ask), typed);
                }
            }
            Selected::Decided(bead, ask) => {
                self.ask_words.insert((bead.clone(), *ask), typed);
            }
            // The note for a parked bead's move stays with the bead, under
            // no ask: none has the number 0.
            Selected::Waiting(bead) => {
                self.ask_words.insert((bead.clone(), 0), typed);
            }
            // The Lines details of a bead with moves end with the same
            // line: its note is the card's, kept the same way. A bead with
            // no moves draws no line to type in.
            Selected::Bead(bead) => {
                if self.model.as_ref().is_some_and(|m| m.has_moves(bead)) {
                    self.ask_words.insert((bead.clone(), 0), typed);
                }
            }
            // Nothing is typed on the yard row, the grants, the
            // teammates, the pairing, the board, a line, a flow or
            // No line.
            Selected::Yard
            | Selected::Grants
            | Selected::Teammates
            | Selected::Pairing
            | Selected::Arrivals
            | Selected::Line(_)
            | Selected::Flow(_, _, _)
            | Selected::NoLine => {}
        }
    }

    /// What was typed in the row `to` goes back in the line, before what
    /// the line holds. It is for a row opened with none left for it, where
    /// the line has no text of a row to keep: the yard's first answer, and
    /// the rail's return from a mode with no open row. `typed_for` takes it
    /// out of what is kept, so a second call for the same row finds none
    /// and leaves the line as it is.
    pub(crate) fn typed_back(
        &mut self,
        to: Option<&Selected>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let kept = self.typed_for(to);
        if kept.is_empty() {
            return;
        }
        let all = draft::rejoin(kept, self.line.read(cx).value().to_string());
        self.set_line_in_window(all, window, cx);
    }

    /// What was typed in the row `to`, for the line: the row is open.
    pub(crate) fn typed_for(&mut self, to: Option<&Selected>) -> String {
        match to {
            Some(Selected::Conversation(name)) => self.drafts.take_text(name),
            Some(Selected::Decision(_)) => self
                .model
                .as_ref()
                .and_then(|m| m.current_ask())
                .and_then(|(bead, ask)| self.ask_words.remove(&(bead, ask)))
                .unwrap_or_default(),
            Some(Selected::Decided(bead, ask)) => self
                .ask_words
                .remove(&(bead.clone(), *ask))
                .unwrap_or_default(),
            Some(Selected::Waiting(bead)) => self
                .ask_words
                .remove(&(bead.clone(), 0))
                .unwrap_or_default(),
            // The note of a bead with moves is the same on its Lines details.
            Some(Selected::Bead(bead))
                if self.model.as_ref().is_some_and(|m| m.has_moves(bead)) =>
            {
                self.ask_words
                    .remove(&(bead.clone(), 0))
                    .unwrap_or_default()
            }
            _ => String::new(),
        }
    }

    /// The card's toggle is pressed: what is typed is drawn as typed,
    /// for a look, or as marks again. The value is unchanged: it goes
    /// in its call as ever.
    pub(crate) fn toggle_secret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = !self.secret_shown;
        self.secret_shown = shown;
        self.secret
            .update(cx, |field, cx| field.set_masked(!shown, window, cx));
        cx.notify();
    }

    /// Makes a call off the window's thread, as the user the window is for,
    /// and hands its answer back to the window. An answer that comes when
    /// another yard was opened since is dropped: it says nothing of what
    /// the window shows now.
    pub(crate) fn ask<R: Send + 'static>(
        &self,
        cx: &mut Context<Self>,
        call: impl FnOnce(&Client, &str) -> R + Send + 'static,
        then: impl FnOnce(&mut Self, R, &mut Context<Self>) + 'static,
    ) {
        let opening = self.opening;
        self.ask_through(cx, call, move |this, answer, cx| {
            if this.opening == opening {
                then(this, answer, cx)
            }
        });
    }

    /// As [`Footplate::ask`], with the answer handed back whichever yard is
    /// open by then: for a call that carries what a person wrote, which is
    /// put back where it was written when it did not go, and for one whose
    /// answer changes the yard's model, which is held when another is
    /// shown. The call is the yard's it was made in, since its client is
    /// taken here.
    pub(crate) fn ask_through<R: Send + 'static>(
        &self,
        cx: &mut Context<Self>,
        call: impl FnOnce(&Client, &str) -> R + Send + 'static,
        then: impl FnOnce(&mut Self, R, &mut Context<Self>) + 'static,
    ) {
        self.ask_in(self.session, cx, call, then);
    }

    /// Makes a call of the following `session` off the window's thread, by
    /// that yard's client and as the user the yard has the window for, and
    /// hands its answer back to the window, whichever yard is open by
    /// then. A yard followed no longer is not asked.
    pub(crate) fn ask_in<R: Send + 'static>(
        &self,
        session: u64,
        cx: &mut Context<Self>,
        call: impl FnOnce(&Client, &str) -> R + Send + 'static,
        then: impl FnOnce(&mut Self, R, &mut Context<Self>) + 'static,
    ) {
        let (client, model) = match self.held.values().find(|h| h.session == session) {
            _ if session == self.session => (self.client.as_ref(), self.model.as_ref()),
            Some(held) => (held.client.as_ref(), held.model.as_ref()),
            None => return,
        };
        let Some(client) = client.cloned() else {
            return;
        };
        let me = model.map(|m| m.me().to_string()).unwrap_or_default();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { call(&client, &me) })
                .await;
            this.update(cx, |this, cx| then(this, answer, cx)).ok();
        })
        .detach();
    }

    /// The stamp of a read made now of the yard of the following
    /// `session`.
    pub(crate) fn stamp_in(&mut self, session: u64) -> u64 {
        self.model_in(session).map_or(0, |m| m.reads().make())
    }

    /// Changes the model of the following `session` as `f` does with the
    /// answer of the read of `read` stamped `stamp`, where that answer is
    /// newer than what the model holds of it: whether it was. An older one
    /// that answered later says nothing the model does not have. The read
    /// is back either way, which the gate is told, so a burst's wait ends.
    pub(crate) fn fresh_in(
        &mut self,
        session: u64,
        read: Read,
        stamp: u64,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Model) -> Vec<Effect>,
    ) -> bool {
        let fresh = self.model_in(session).is_some_and(|m| {
            m.gate_arrived(read);
            m.reads().fresh(read, stamp)
        });
        if fresh {
            self.change_in(session, cx, f);
        }
        fresh
    }

    /// The answer of a read of the queue of the yard of the following
    /// `session`, stamped `stamp`: each half of it is applied where it is
    /// newer than what the model holds of that half. The open rows and the
    /// history are judged apart ([`Read::Decided`]): a whole read that an
    /// open read made after it overtook has open rows that are older, and a
    /// history that is not, which is the only one there is. The read is back
    /// either way, which the gate is told. A whole answer settles the
    /// writes whose call got no answer, since it is the history that says
    /// what became of one ([`Model::settle_writes`]); an open one does no
    /// more than take back a warning for an ask that is no longer open.
    /// Whether any of it was applied.
    pub(crate) fn queue_in(
        &mut self,
        session: u64,
        stamp: u64,
        queue: OpenQueue,
        cx: &mut Context<Self>,
    ) -> bool {
        #[cfg(test)]
        if let Some(trace) = self.ask_trace.upgrade() {
            trace.queue(&queue);
        }
        let Some((open, history)) = self.model_in(session).map(|m| {
            m.gate_arrived(Read::Asks);
            let open = m.reads().fresh(Read::Asks, stamp);
            let history = queue.decided.is_some() && m.reads().fresh(Read::Decided, stamp);
            (open, history)
        }) else {
            return false;
        };
        let OpenQueue {
            open: rows,
            decided,
        } = queue;
        let decided = decided.filter(|_| history);
        match (open, decided) {
            (true, Some(decided)) => self.change_in(session, cx, |m| {
                m.asks(Asks {
                    open: rows,
                    decided,
                })
            }),
            (true, None) => self.change_in(session, cx, |m| m.open_asks(rows)),
            (false, Some(decided)) => self.change_in(session, cx, |m| m.decided_asks(decided)),
            (false, None) => return false,
        }
        match history {
            true => self.settled_in(session, stamp, cx),
            false => self.settled(session, Vec::new(), cx),
        }
        self.schedule_return_in(session, cx);
        self.step_card_in(session, cx);
        self.invite_card_in(session, cx);
        true
    }

    /// Opens in Decide the card a Providers row's step asked for, once the
    /// open asks of the yard of the following `session` hold it, as a press
    /// on its row would. Only while the view still shows: a person who
    /// went elsewhere while the yard filed it is not taken from there, and
    /// the row says "in Decide" for it.
    pub(crate) fn step_card_in(&mut self, session: u64, cx: &mut Context<Self>) {
        if session != self.session {
            return;
        }
        let shown = self.agents_shown();
        let Some(model) = self.model.as_mut() else {
            return;
        };
        if !shown {
            model.drop_provider_card();
            return;
        }
        if let Some((bead, ask)) = model.provider_card_ready() {
            self.open_card(bead, ask, cx);
        }
    }

    /// Opens an open ask's card in Decide, with the ask current, as a press
    /// on its row does: the sheet shuts, and the window keeps the keys.
    pub(crate) fn open_card(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        self.shut_sheets(cx);
        self.change(cx, |m| m.select(Selected::Decision(bead.clone())));
        self.select_ask(bead, ask, cx);
    }

    /// The read of `read` stamped `stamp` failed, in the yard of the
    /// following `session`: if it is still current, says so and, where
    /// `retryable`, makes it again after the window's retry while the yard
    /// is up. A yard that is down is its follower's: what it reads when it
    /// is up again has all of it. The gate is told too, so its wait ends;
    /// the failure stands as its interval, with the retry shortly after
    /// where one is made.
    pub(crate) fn read_failed_in(
        &mut self,
        session: u64,
        read: Read,
        stamp: u64,
        retryable: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(model) = self.model_in(session) else {
            return false;
        };
        let accepted = model.reads().accepts_failure(read, stamp);
        let retry = retryable && model.reads().failed(read, stamp);
        if !accepted {
            return false;
        }
        model.gate_failed(read);
        if !retry {
            return true;
        }
        let again_in = self.retry;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(again_in).await;
            this.update(cx, |this, cx| {
                let up = this.up_in(session);
                let again = this
                    .model_in(session)
                    .is_some_and(|m| m.reads().again(read));
                if again && up {
                    this.run_in(session, vec![read.effect()], cx);
                }
            })
            .ok();
        })
        .detach();
        true
    }

    /// Whether the yard of the following `session` answers, as its
    /// follower last said.
    pub(crate) fn up_in(&self, session: u64) -> bool {
        if session == self.session {
            return self.down.is_none();
        }
        self.held
            .values()
            .find(|h| h.session == session)
            .is_some_and(|h| h.down.is_none())
    }

    pub(crate) fn notice(&mut self, text: String, cx: &mut Context<Self>) {
        self.notice_in(self.session, text, cx);
    }

    pub(crate) fn notice_in(&mut self, session: u64, text: String, cx: &mut Context<Self>) {
        self.say_in(session, model::Notice::fault(text), cx);
    }

    pub(crate) fn done(&mut self, text: String, cx: &mut Context<Self>) {
        self.done_in(self.session, text, cx);
    }

    pub(crate) fn done_in(&mut self, session: u64, text: String, cx: &mut Context<Self>) {
        self.say_in(session, model::Notice::done(text), cx);
    }

    /// An outcome belongs to the yard that answered, even where the
    /// window has switched away while the call was out.
    pub(crate) fn say_in(&mut self, session: u64, notice: model::Notice, cx: &mut Context<Self>) {
        if session == self.session {
            self.toast_timer = None;
        }
        if let Some(model) = self.model_in(session) {
            model.notice = notice;
        } else if session == self.session && !notice.text.is_empty() {
            self.late = Some(notice);
        }
        cx.notify();
    }

    fn hover_toast(&mut self, over: bool, cx: &mut Context<Self>) {
        let Some(clock) = &mut self.toast_timer else {
            return;
        };
        let now = cx.background_executor().now();
        if over {
            if let Some((start, _)) = clock.running.take() {
                clock.remaining = clock.remaining.saturating_sub(now - start);
            }
        } else if clock.running.is_none() {
            let wait = cx.background_executor().timer(clock.remaining);
            let task = cx.spawn(async move |this, cx| {
                wait.await;
                this.update(cx, |this, cx| {
                    if let Some(clock) = &this.toast_timer
                        && this
                            .model
                            .as_ref()
                            .is_some_and(|m| m.notice == clock.notice)
                    {
                        this.notice(String::new(), cx);
                    }
                })
                .ok();
            });
            clock.running = Some((now, task));
        }
    }

    /// Use the actual buttons, including wrapped rows, pinned copies
    /// and inline cards. Nothing moves underneath when a toast arrives.
    pub(crate) fn clear_of_toast(&self, row: Div) -> Div {
        if self.model.as_ref().is_none_or(|m| m.notice.text.is_empty()) {
            return row;
        }
        let avoid = self.toast_avoid.clone();
        row.on_children_prepainted(move |bounds, _, _| avoid.borrow_mut().extend(bounds))
    }

    pub(crate) fn notice_toast(
        &mut self,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use super::{
            agents::FOOT_HIGH, ask::card_kit_button, metrics::RADIUS_CARD, ui::outcome_glyph,
        };
        use crate::theme::{TYPE_BODY, TYPE_CODE};
        let notice = self
            .model
            .as_ref()
            .map(|m| &m.notice)
            .filter(|n| !n.text.is_empty());
        if notice.is_none_or(|n| n.fault) {
            self.toast_timer = None;
        }
        let notice = notice?;
        if !notice.fault
            && self
                .toast_timer
                .as_ref()
                .is_none_or(|clock| clock.notice != *notice)
        {
            self.toast_timer = Some(ToastTimer {
                notice: notice.clone(),
                remaining: Duration::from_secs(6),
                running: None,
            });
            self.hover_toast(false, cx);
        }
        let notice = &self.model.as_ref()?.notice;
        let ink = notice_ink(notice, palette);
        let mut words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(rems(TYPE_BODY));
        if let Some(parts) = &notice.approval {
            words = words
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(parts.headline),
                        )
                        .when(!notice.fault && !self.agents_shown(), |row| {
                            let key = if cfg!(target_os = "macos") {
                                "⌘Z"
                            } else {
                                "Ctrl+Z"
                            };
                            row.child(
                                kit_link("toast take back".into(), format!("Take back ({key})"))
                                    .ml_auto()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.notice(String::new(), cx);
                                        window.dispatch_action(Box::new(super::TakeBack), cx);
                                    })),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(rems(TYPE_CODE))
                        .when_some(select::mono(cx), |el, mono| el.font_family(mono))
                        .child(parts.command.clone()),
                )
                .when(!parts.result.is_empty(), |el| {
                    el.child(div().text_color(palette.faint).child(parts.result.clone()))
                });
        } else {
            words = words.child(notice.text.clone());
        }
        let mut toast = div()
            .id("notice")
            .debug_selector(|| "notice".into())
            .occlude()
            .flex()
            .items_start()
            .gap_2()
            .p_4()
            .w(px(480.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .text_color(ink)
            .on_hover(cx.listener(|this, over, _, cx| this.hover_toast(*over, cx)))
            .child(if notice.fault {
                div()
                    .debug_selector(|| "toast fault".into())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("!")
            } else {
                div()
                    .debug_selector(|| "toast done".into())
                    .child(outcome_glyph(model::Outcome::Approved, LINE_MARK, ink))
            })
            .child(
                words
                    .id("toast words")
                    .max_h(window.viewport_size().height / 3.)
                    .overflow_y_scroll(),
            )
            .when(notice.fault, |el| {
                el.child(
                    card_kit_button("toast close".into(), true)
                        .ghost()
                        .label("Close")
                        .tooltip("Close (Esc)")
                        .on_click(cx.listener(|this, _, _, cx| this.notice(String::new(), cx))),
                )
            })
            .into_any_element();

        // Prepaint last so even a card opened by the same answer has
        // placed its buttons. Lift only when their rectangles intersect.
        let avoid = self.toast_avoid.clone();
        Some(
            gpui::canvas(
                move |bounds, window, cx| {
                    let gap = px(12.);
                    let size = toast.layout_as_root(
                        gpui::size(
                            gpui::AvailableSpace::MinContent,
                            gpui::AvailableSpace::MaxContent,
                        ),
                        window,
                        cx,
                    );
                    let mut at = gpui::point(
                        bounds.right() - size.width - gap,
                        bounds.bottom() - px(FOOT_HIGH) - gap - size.height,
                    );
                    let mut buttons = avoid.borrow_mut();
                    buttons.sort_by_key(|b| std::cmp::Reverse(b.bottom()));
                    for button in buttons.iter() {
                        if gpui::Bounds::new(at, size).intersects(button) {
                            at.y = (button.top() - size.height - gap).max(gap);
                        }
                    }
                    toast.prepaint_at(at, window, cx);
                    toast
                },
                |_, mut toast, window, cx| toast.paint(window, cx),
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }

    /// Does what a change of the open yard's model asks for.
    pub(crate) fn run(&mut self, effects: Vec<Effect>, cx: &mut Context<Self>) {
        self.run_in(self.session, effects, cx);
    }

    /// Does what a change of the model of the following `session` asks
    /// for: each call by that yard's client, and its answer to that yard's
    /// model, wherever the yard is by then.
    pub(crate) fn run_in(&mut self, session: u64, effects: Vec<Effect>, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                Effect::Read { name, after } => self.ask_in(
                    session,
                    cx,
                    {
                        let name = name.clone();
                        move |client, me| client.conversation(me, &name, after)
                    },
                    move |this, letters, cx| match letters {
                        Ok(letters) => {
                            this.change_in(session, cx, |m| m.conversation(&name, letters))
                        }
                        Err(err) => this.notice_in(
                            session,
                            format!("the conversation with {name} could not be read: {err}"),
                            cx,
                        ),
                    },
                ),
                Effect::Page { name, before } => self.ask_in(
                    session,
                    cx,
                    {
                        let name = name.clone();
                        move |client, me| client.conversation_page(me, &name, model::PAGE, before)
                    },
                    move |this, page, cx| match page {
                        Ok(page) => this.change_in(session, cx, |m| {
                            m.page(&name, before, page.letters, page.more)
                        }),
                        Err(err) => {
                            if let Some(model) = this.model_in(session) {
                                model.page_failed(&name, &err.to_string());
                            }
                            cx.notify();
                        }
                    },
                ),
                Effect::Ack { through } => self.ask_in(
                    session,
                    cx,
                    move |client, me| client.ack_user_inbox(me, through),
                    move |this, acked, cx| {
                        this.change_in(session, cx, |m| {
                            match acked {
                                Ok(()) => m.acked(through),
                                Err(err) => m.ack_failed(&err.to_string()),
                            }
                            Vec::new()
                        })
                    },
                ),
                Effect::Crew => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| Ok::<_, api::Error>((client.head()?, client.crew()?)),
                        move |this, crew, cx| match crew {
                            Ok((head, crew)) => {
                                this.fresh_in(session, Read::Crew, stamp, cx, |m| {
                                    m.listed(head, crew)
                                });
                            }
                            Err(err) => {
                                if this.read_failed_in(session, Read::Crew, stamp, true, cx) {
                                    this.notice_in(
                                        session,
                                        format!("the crew could not be read: {err}"),
                                        cx,
                                    );
                                }
                            }
                        },
                    )
                }
                Effect::Peers => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.peers(),
                        move |this, peers, cx| match peers {
                            Ok(peers) => {
                                this.fresh_in(session, Read::Peers, stamp, cx, |m| {
                                    m.linked(&peers)
                                });
                            }
                            Err(err) => {
                                if this.read_failed_in(session, Read::Peers, stamp, true, cx) {
                                    this.notice_in(
                                        session,
                                        format!("the linked yards could not be read: {err}"),
                                        cx,
                                    );
                                }
                            }
                        },
                    )
                }
                Effect::Users => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.users(),
                        move |this, users, cx| match users {
                            Ok(users) => {
                                this.fresh_in(session, Read::Users, stamp, cx, |m| m.users(users));
                            }
                            Err(err) => {
                                if this.read_failed_in(session, Read::Users, stamp, true, cx) {
                                    this.notice_in(
                                        session,
                                        format!("the users could not be read: {err}"),
                                        cx,
                                    );
                                }
                            }
                        },
                    )
                }
                Effect::Notifications => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, me| client.user_notifications(me, 0),
                        move |this, notifications, cx| match notifications {
                            Ok(notifications) => {
                                this.fresh_in(session, Read::Notifications, stamp, cx, |m| {
                                    m.notifications(notifications.notifications)
                                });
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Notifications,
                                    stamp,
                                    true,
                                    cx,
                                ) {
                                    this.notice_in(
                                        session,
                                        format!("the notices could not be read: {err}"),
                                        cx,
                                    );
                                }
                            }
                        },
                    )
                }
                Effect::AckNotifications { through } => self.ask_in(
                    session,
                    cx,
                    move |client, me| client.ack_user_notifications(me, through),
                    move |this, acked, cx| {
                        this.change_in(session, cx, |m| {
                            match acked {
                                Ok(()) => m.notifications_acked(through),
                                Err(err) => m.notifications_ack_failed(&err.to_string()),
                            }
                            Vec::new()
                        })
                    },
                ),
                // A yard too old for the Lines has no call to make again.
                Effect::Arrivals => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.arrivals(),
                        move |this, arrivals, cx| match arrivals {
                            Ok(board) => {
                                this.fresh_in(session, Read::Arrivals, stamp, cx, |m| {
                                    m.arrivals(board)
                                });
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Arrivals,
                                    stamp,
                                    !model::lines_too_old(&err),
                                    cx,
                                ) {
                                    this.change_in(session, cx, |m| {
                                        m.arrivals_failed(&err);
                                        Vec::new()
                                    });
                                }
                            }
                        },
                    )
                }
                Effect::Flows => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.flows(),
                        move |this, flows, cx| match flows {
                            Ok(board) => {
                                this.fresh_in(session, Read::Flows, stamp, cx, |m| m.flows(board));
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Flows,
                                    stamp,
                                    !model::lines_too_old(&err),
                                    cx,
                                ) {
                                    this.change_in(session, cx, |m| m.flows_failed(&err));
                                }
                            }
                        },
                    )
                }
                // A yard too old for the grants view has no call to make
                // again, nor has one that serves it on its machine alone.
                Effect::Grants => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.source_grants(),
                        move |this, grants, cx| match grants {
                            Ok(grants) => {
                                this.fresh_in(session, Read::Grants, stamp, cx, |m| {
                                    m.grants(grants);
                                    Vec::new()
                                });
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Grants,
                                    stamp,
                                    !model::grants_too_old(&err)
                                        && !model::grants_over_the_link(&err),
                                    cx,
                                ) {
                                    this.change_in(session, cx, |m| {
                                        m.grants_failed(&err);
                                        Vec::new()
                                    });
                                }
                            }
                        },
                    )
                }
                // A yard too old for the teammates view has no call to
                // make again.
                Effect::Teammates => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.teammates(),
                        move |this, teammates, cx| match teammates {
                            Ok(teammates) => {
                                this.fresh_in(session, Read::Teammates, stamp, cx, |m| {
                                    m.teammates(teammates);
                                    Vec::new()
                                });
                                #[cfg(debug_assertions)]
                                if session == this.session {
                                    let handle = this.handle;
                                    let entity = cx.entity();
                                    cx.defer(move |cx| {
                                        let _ = handle.update(cx, |_, window, cx| {
                                            entity
                                                .update(cx, |this, cx| this.shot_invite(window, cx))
                                        });
                                    });
                                }
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Teammates,
                                    stamp,
                                    !model::teammates_too_old(&err),
                                    cx,
                                ) {
                                    this.change_in(session, cx, |m| {
                                        m.teammates_failed(&err);
                                        Vec::new()
                                    });
                                }
                            }
                        },
                    )
                }
                // A yard too old for the pairing calls has no call to
                // make again.
                Effect::Pairing => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.device_pair_state(),
                        move |this, state, cx| match state {
                            Ok(pairing) => {
                                if this.fresh_in(session, Read::Pairing, stamp, cx, |m| {
                                    m.pairing_read(pairing);
                                    Vec::new()
                                }) {
                                    this.schedule_pairing_end_in(session, cx);
                                }
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Pairing,
                                    stamp,
                                    !model::pairing_too_old(&err),
                                    cx,
                                ) {
                                    this.change_in(session, cx, |m| {
                                        m.pairing_failed(&err);
                                        Vec::new()
                                    });
                                }
                            }
                        },
                    )
                }
                Effect::Telemetry => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, _| client.telemetry_show(),
                        move |this, preview, cx| match preview {
                            Ok(preview) => {
                                this.fresh_in(session, Read::Telemetry, stamp, cx, |m| {
                                    m.telemetry(preview);
                                    Vec::new()
                                });
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Telemetry,
                                    stamp,
                                    !model::telemetry_too_old(&err)
                                        && !model::telemetry_over_the_link(&err),
                                    cx,
                                ) {
                                    this.change_in(session, cx, |m| {
                                        m.telemetry_failed(&err);
                                        Vec::new()
                                    });
                                }
                            }
                        },
                    )
                }
                Effect::Timetable { from, until } => self.ask_in(
                    session,
                    cx,
                    move |client, me| client.timetable_news(me, from, until),
                    move |this, news, cx| match news {
                        Ok(news) => this.change_in(session, cx, |m| {
                            m.timetable_seeded(news, until);
                            Vec::new()
                        }),
                        Err(err) => this.notice_in(
                            session,
                            format!("the timetable's changes could not be read: {err}"),
                            cx,
                        ),
                    },
                ),
                Effect::Asks(width) => {
                    let stamp = self.stamp_in(session);
                    // A read made again after a failure is made as it was,
                    // in its own width.
                    let read = width.read();
                    self.ask_in(
                        session,
                        cx,
                        move |client, me| match width {
                            Width::Open => client.user_open_asks(me),
                            Width::Whole => client.user_asks(me).map(OpenQueue::whole),
                        },
                        move |this, queue, cx| match queue {
                            Ok(queue) => {
                                this.queue_in(session, stamp, queue, cx);
                            }
                            Err(err) => {
                                if this.read_failed_in(session, read, stamp, true, cx) {
                                    this.notice_in(
                                        session,
                                        format!("the decisions could not be read: {err}"),
                                        cx,
                                    );
                                }
                            }
                        },
                    )
                }
                // A yard too old for the call has none to make again.
                Effect::Waiting => {
                    let stamp = self.stamp_in(session);
                    self.ask_in(
                        session,
                        cx,
                        |client, me| client.waiting(me),
                        move |this, parked, cx| match parked {
                            Ok(parked) => {
                                this.fresh_in(session, Read::Waiting, stamp, cx, |m| {
                                    m.waiting(parked)
                                });
                            }
                            Err(err) => {
                                if this.read_failed_in(
                                    session,
                                    Read::Waiting,
                                    stamp,
                                    !model::waiting_too_old(&err),
                                    cx,
                                ) {
                                    this.change_in(session, cx, |m| m.waiting_failed(&err));
                                }
                            }
                        },
                    )
                }
                // Made only when a bead detail opens or changes for a bead
                // not already in `Waiting`. A yard too old for it has no
                // call to make again.
                Effect::BeadMoves { bead, generation } => self.ask_in(
                    session,
                    cx,
                    {
                        let bead = bead.clone();
                        move |client, me| client.bead_moves(&bead, me)
                    },
                    move |this, answered, cx| match answered {
                        Ok(row) => {
                            let had_row = row.is_some();
                            this.change_in(session, cx, |m| {
                                m.bead_moves(&bead, generation, row);
                                Vec::new()
                            });
                            if had_row
                                && session == this.session
                                && this.line.read(cx).value().is_empty()
                                && this.model.as_ref().is_some_and(|m| {
                                    m.selected() == Some(&Selected::Bead(bead.clone()))
                                })
                                && let Some(kept) = this.ask_words.remove(&(bead.clone(), 0))
                            {
                                this.set_line(kept, cx);
                            }
                        }
                        Err(err) => this.change_in(session, cx, |m| {
                            m.bead_moves_failed(&bead, generation, &err);
                            Vec::new()
                        }),
                    },
                ),
                // The trailing read of a gated kind, once its interval is
                // over: waited out, then made where the kind is still
                // wanted and none is out.
                Effect::Reread { read, after } => {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(after).await;
                        this.update(cx, |this, cx| {
                            this.change_in(session, cx, |m| m.reread(read));
                        })
                        .ok();
                    })
                    .detach();
                }
                // Made when the drawer or Build stands on a depot anew,
                // and again after a save.
                Effect::Line { depot, generation } => {
                    self.ask_in(
                        session,
                        cx,
                        {
                            let depot = depot.clone();
                            move |client, _| client.line(&depot)
                        },
                        move |this, answered, cx| match answered {
                            Ok(line) => {
                                this.change_in(session, cx, |m| {
                                    m.line_read(&depot, generation, line);
                                    Vec::new()
                                });
                                if session == this.session {
                                    this.line_read_under(&depot, cx);
                                }
                                // The editor's shots open once the line
                                // is read: a debug build's alone.
                                #[cfg(debug_assertions)]
                                this.shot_line_window(cx);
                            }
                            Err(err) => {
                                this.change_in(session, cx, |m| {
                                    m.line_failed(&depot, generation, &err);
                                    Vec::new()
                                });
                            }
                        },
                    )
                }
                // Made each time a "+" of Build picks a type. A yard too
                // old for it has no call to make again.
                Effect::ReadyStages { kind, generation } => self.ask_in(
                    session,
                    cx,
                    move |client, _| client.ready_stages(kind.wire()),
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| {
                            match answered {
                                Ok(rows) => m.ready_read(kind, generation, rows),
                                Err(err) => m.ready_failed(generation, &err),
                            }
                            Vec::new()
                        })
                    },
                ),
                // Made only when a crew drawer opens, and never at a yard
                // at an address: the yard serves the call on its socket
                // alone. A yard too old for it has no call to make again.
                Effect::Prime { crew, generation } => self.ask_in(
                    session,
                    cx,
                    {
                        let crew = crew.clone();
                        move |client, _| client.prime(&crew)
                    },
                    move |this, answered, cx| match answered {
                        Ok(prime) => this.change_in(session, cx, |m| {
                            m.prime_read(&crew, generation, prime);
                            Vec::new()
                        }),
                        Err(err) => this.change_in(session, cx, |m| {
                            m.prime_failed(&crew, generation, &err);
                            Vec::new()
                        }),
                    },
                ),
                // The first read of a yard, and every one of a yard that
                // keeps lists of models: it runs nothing.
                Effect::ProvidersKept { generation } => self.ask_in(
                    session,
                    cx,
                    |client, _| client.providers_kept(),
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| m.providers_kept(generation, answered))
                    },
                ),
                // Made as a list of models opens. The yard may run the
                // harness to answer, for up to 20 seconds.
                Effect::ModelList {
                    kind,
                    place,
                    generation,
                } => self.ask_in(
                    session,
                    cx,
                    {
                        let (kind, place) = (kind.clone(), place.clone());
                        move |client, _| client.model_list(&kind, &place)
                    },
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| {
                            m.model_list_read(&kind, &place, generation, answered);
                            Vec::new()
                        })
                    },
                ),
                // Of a yard that keeps no such lists.
                // Made when the window becomes the operator's, when the yard
                // is read whole and when the Agents view opens, and never
                // on an event, by the clock or to refresh: the yard runs its
                // agents to answer, which takes up to 20 seconds. An answer
                // of an older ask than the newest is dropped by its
                // generation, and a read of no stamp is made again by no
                // gate.
                Effect::Providers { generation } => self.ask_in(
                    session,
                    cx,
                    |client, _| client.providers(),
                    move |this, answered, cx| match answered {
                        Ok(providers) => this.change_in(session, cx, |m| {
                            m.providers_read(generation, providers);
                            Vec::new()
                        }),
                        Err(err) => this.change_in(session, cx, |m| {
                            m.providers_failed(generation, &err);
                            Vec::new()
                        }),
                    },
                ),
                // Made with `Providers`, and again on the events that change
                // what it says: the yard answers from its store, so it is
                // cheap. What an answer asks for is the one more read that
                // events made while it was out are owed.
                Effect::ProviderStatus { generation } => self.ask_in(
                    session,
                    cx,
                    |client, _| client.provider_status(),
                    move |this, answered, cx| match answered {
                        Ok(status) => this
                            .change_in(session, cx, |m| m.provider_status_read(generation, status)),
                        Err(err) => this
                            .change_in(session, cx, |m| m.provider_status_failed(generation, &err)),
                    },
                ),
                // Made wherever `Providers` is, and again on the events that
                // change a group or a route: the yard answers from its store,
                // so they are cheap. What an answer asks for is the one more
                // read that events made while it was out are owed.
                Effect::Groups { generation } => self.ask_in(
                    session,
                    cx,
                    |client, _| client.groups(),
                    move |this, answered, cx| match answered {
                        Ok(groups) => {
                            this.change_in(session, cx, |m| m.groups_read(generation, groups));
                            // The undo of the last save stands while the group
                            // reads as the save left it.
                            if session == this.session {
                                this.drop_stale_undo();
                                #[cfg(debug_assertions)]
                                this.shot_group_edit(cx);
                            }
                        }
                        Err(err) => {
                            this.change_in(session, cx, |m| m.groups_failed(generation, &err))
                        }
                    },
                ),
                Effect::Routes { generation } => self.ask_in(
                    session,
                    cx,
                    |client, _| client.routes(),
                    move |this, answered, cx| match answered {
                        Ok(routes) => {
                            this.change_in(session, cx, |m| m.routes_read(generation, routes));
                            // The undo of the last change of a route stands
                            // while the routes read as it left them.
                            if session == this.session {
                                this.drop_stale_route_undo();
                                #[cfg(debug_assertions)]
                                {
                                    let handle = this.handle;
                                    let entity = cx.entity();
                                    cx.defer(move |cx| {
                                        let _ = handle.update(cx, |_, window, cx| {
                                            entity.update(cx, |this, cx| {
                                                this.shot_route_edit(window, cx)
                                            })
                                        });
                                    });
                                }
                            }
                        }
                        Err(err) => {
                            this.change_in(session, cx, |m| m.routes_failed(generation, &err))
                        }
                    },
                ),
                // A press on a Providers row's button, or a pull of its
                // switch. A card it names is opened in Decide once the open
                // asks hold it, which the model reads again where they do
                // not; off, on and remove act at once and name none. Remove
                // goes weighed: the person confirmed it in its popover.
                Effect::ProviderStep { kind, step, groups } => {
                    let request_groups = groups.clone();
                    self.ask_in(
                        session,
                        cx,
                        {
                            let kind = kind.clone();
                            move |client, me| {
                                client.provider_step(
                                    &kind,
                                    step.word(),
                                    &request_groups,
                                    me,
                                    step == crate::model::ProviderStep::Remove,
                                )
                            }
                        },
                        move |this, answered, cx| {
                            let refused = answered
                                .as_ref()
                                .err()
                                .filter(|err| {
                                    !matches!(
                                        step,
                                        crate::model::ProviderStep::Off
                                            | crate::model::ProviderStep::On
                                            | crate::model::ProviderStep::Remove
                                    ) || !crate::model::answer_lost(err)
                                })
                                .map(ToString::to_string);
                            this.change_in(session, cx, |m| {
                                m.provider_step_read(&kind, step, &groups, answered)
                            });
                            this.provider_stepped(
                                session,
                                &kind,
                                step,
                                &groups,
                                refused.is_some(),
                                cx,
                            );
                            this.step_card_in(session, cx);
                        },
                    )
                }
                Effect::PutGroupLimit {
                    group,
                    limit,
                    expect,
                } => self.ask_in(
                    session,
                    cx,
                    {
                        let group = group.clone();
                        move |client, me| {
                            client.put_group_settings(
                                &group,
                                &[],
                                &[],
                                Some(limit),
                                serde_json::json!({ "limit": expect }),
                                me,
                                false,
                            )
                        }
                    },
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| m.group_settings_read(&answered));
                        this.group_pulled(session, &group, answered.err(), cx);
                    },
                ),
                Effect::Bead { bead } => {
                    // Stamped as the queue's reads are: the notes of a
                    // read made before a note's call ended cannot say the
                    // yard did not take it.
                    let stamp = self.stamp_in(session);
                    if let Some(model) = self.model_in(session) {
                        model.bead_asked(&bead);
                    }
                    self.ask_in(
                        session,
                        cx,
                        {
                            let bead = bead.clone();
                            move |client, _| client.bead(&bead)
                        },
                        move |this, answered, cx| match answered {
                            Ok(bead) => {
                                let id = bead.id.clone();
                                // A preview becomes a taller card as its
                                // options arrive. Keep the newest in view.
                                let follow =
                                    session == this.session && this.mail_open() && this.at_bottom();
                                this.change_in(session, cx, |m| {
                                    m.bead_loaded(bead);
                                    Vec::new()
                                });
                                // An editor over its text follows it.
                                if session == this.session {
                                    this.bead_read_under(&id, cx);
                                }
                                #[cfg(all(debug_assertions, unix))]
                                this.shot_bead_window(&id, cx);
                                if follow {
                                    this.scroll_to_newest();
                                }
                                // What its notes say settles the notes that
                                // got no answer.
                                this.settled_notes_in(session, &id, stamp, cx);
                                // The plain-select shot poses a selection over
                                // the open card's first context line, as a drag
                                // over it would: a debug build's alone.
                                #[cfg(debug_assertions)]
                                if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("plain-select")
                                    && let Some(model) = this.model.as_ref()
                                {
                                    pose_shot_selection(&this.selection, model, cx);
                                }
                            }
                            Err(err) => {
                                this.change_in(session, cx, |m| {
                                    m.bead_failed(&bead, &err.to_string());
                                    Vec::new()
                                });
                                // A note that got no answer waits for this
                                // read: it is made again after a while, while
                                // the yard answers.
                                this.reread_notes_in(session, &bead, cx);
                            }
                        },
                    )
                }
                // The ids go one after another on one thread, a connection
                // at a time: a long mail names many. The first the yard
                // does not answer ends the batch, since a yard that fails
                // one fails the rest, each after its own wait.
                Effect::Beads { beads } => {
                    let asked = beads.clone();
                    self.ask_in(
                        session,
                        cx,
                        move |client, _| {
                            let mut answers = Vec::new();
                            for bead in beads {
                                let answer = client.bead(&bead).map(|found| found.id);
                                let answered =
                                    matches!(answer, Ok(_) | Err(api::Error::Refused { .. }));
                                answers.push((bead, answer));
                                if !answered {
                                    break;
                                }
                            }
                            answers
                        },
                        move |this, answers, cx| {
                            this.change_in(session, cx, |m| {
                                m.beads_looked(&asked, answers);
                                Vec::new()
                            })
                        },
                    )
                }
                // As the ids above: the yard row may show many deliveries,
                // so they go one connection at a time, and the first call
                // that fails ends the batch.
                Effect::DeliveryFiles { seqs } => {
                    let asked = seqs.clone();
                    self.ask_in(
                        session,
                        cx,
                        move |client, _| {
                            let mut answers = Vec::new();
                            for seq in seqs {
                                let answer = client.delivery_files(seq);
                                let failed = answer.is_err();
                                answers.push((seq, answer));
                                if failed {
                                    break;
                                }
                            }
                            answers
                        },
                        move |this, answers, cx| {
                            this.change_in(session, cx, |m| {
                                m.delivery_files(&asked, answers);
                                Vec::new()
                            })
                        },
                    )
                }
                // A card's own bodies, asked as the person it asks: the yard
                // says the card is no one else's to read.
                Effect::HeldPayloads { bead, ask, held } => self.ask_in(
                    session,
                    cx,
                    {
                        let bead = bead.clone();
                        move |client, me| client.identity_held_payloads(&bead, ask, me)
                    },
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| {
                            m.held_read(&bead, ask, held, answered);
                            Vec::new()
                        })
                    },
                ),
                // A code card's sign-in code, asked as the person the card
                // is to. Drawn from the model as it stands and kept nowhere
                // else: nothing of the answer is logged or said.
                Effect::LoginCode {
                    bead,
                    ask,
                    generation,
                } => self.ask_in(
                    session,
                    cx,
                    {
                        let bead = bead.clone();
                        move |client, me| client.login_code(&bead, ask, me)
                    },
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| {
                            m.login_code_read(&bead, ask, generation, answered);
                            Vec::new()
                        })
                    },
                ),
                // One connection at a time, as the files above. A body the
                // yard pruned is no reason to stop: the others may be held.
                // The first failure that is no missing body ends the batch,
                // since a yard that fails one fails the rest, each after its
                // own wait.
                Effect::HookPayloads { seqs } => {
                    let asked = seqs.clone();
                    self.ask_in(
                        session,
                        cx,
                        move |client, _| {
                            let mut answers = Vec::new();
                            for seq in seqs {
                                let answer = client.hook_payload(seq);
                                let ended = matches!(&answer, Err(err) if !err.not_found());
                                answers.push((seq, answer));
                                if ended {
                                    break;
                                }
                            }
                            answers
                        },
                        move |this, answers, cx| {
                            this.change_in(session, cx, |m| {
                                m.payloads_read(&asked, answers);
                                Vec::new()
                            })
                        },
                    )
                }
            }
        }
    }

    /// Whom the open conversation is with, and where what is typed goes: the
    /// conversation the window shows, which beside Build is the
    /// yardmaster's.
    pub(crate) fn open(&self) -> Option<(String, Target)> {
        let model = self.model.as_ref()?;
        Some((model.thread_name()?.to_string(), model.target()?))
    }

    /// Nothing of a draft is lost to a failed send: what did not go is back
    /// where it was, in the conversation `to` of `yard`, before what was
    /// typed and attached since, the attachment that kept it is marked,
    /// the letter it answered is named again unless another was since, and
    /// the window says why `at`, whom it was written to, did not get
    /// it. It is written to nobody else instead, and where another yard is
    /// open by now it is in no line of that one: it waits in its own.
    pub(crate) fn unsent(
        &mut self,
        yard: &str,
        to: &str,
        at: &str,
        unsent: Unsent,
        cx: &mut Context<Self>,
    ) {
        let open = self.drafts.turn_to(yard);
        let here = open == yard;
        self.drafts.restore(to, unsent.files);
        if let Some(id) = unsent.at {
            self.drafts.refuse(id, &unsent.why);
        }
        // Not to a yard that takes no reply, nor under a voice session,
        // where nothing typed answers a letter.
        if let Some(letter) = unsent.answering
            && !unsent.no_replies
            && !(here && self.voiced(to))
            && self.drafts.answering(to).is_none()
        {
            self.answer(to, Some(letter), cx);
        }
        let shown = self.model.as_ref().and_then(|m| m.thread_name()) == Some(to);
        if here && shown {
            let back = draft::rejoin(unsent.text, self.line.read(cx).value().to_string());
            self.set_line(back, cx);
        } else {
            self.drafts.unsend(to, unsent.text);
        }
        self.drafts.turn_to(&open);
        let whom = match here {
            true => at.to_string(),
            false => format!("{at} in {yard}"),
        };
        self.notice(format!("not sent to {whom}: {}", unsent.why), cx);
    }

    pub(crate) fn select(&mut self, sel: Selected, window: &mut Window, cx: &mut Context<Self>) {
        if let Selected::Line(name) | Selected::Flow(name, ..) = &sel
            && self.model.as_ref().is_some_and(|m| {
                !m.quiet_expanded() && m.depot(name).is_some_and(|d| d.travelling == 0)
            })
        {
            self.toggle_quiet(cx);
        }
        self.shut_sheets(cx);
        self.repo_sheet = None;
        self.change_in_window(Some(window), cx, |m| m.select(sel));
        self.focus_row(window, cx);
    }

    /// Selects a row asked for from outside the view that is up, as a
    /// notification or the search box asks: the Work page, a bead in full
    /// with its drawer and a plugin's view go first, so that the row shows.
    /// [`Footplate::select`] is for a row chosen in the view that is up,
    /// where a drawer beside the conversation stays.
    pub(crate) fn show_row(&mut self, sel: Selected, window: &mut Window, cx: &mut Context<Self>) {
        self.home_open = false;
        self.drawer = None;
        self.bead_full = false;
        self.panel.leave();
        self.select(sel, window, cx);
    }

    /// What is typed goes to a conversation. Elsewhere the window holds
    /// the keys, and `x` marks a notice read.
    fn focus_row(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match self.model.as_ref().and_then(|m| m.selected_conversation()) {
            Some(_) => self.line.focus_handle(cx),
            None => self.focus.clone(),
        };
        window.focus(&focus, cx);
    }

    /// Opens what an ask or bead id in mail names: an open ask's card in
    /// Decide, with the ask current, a dealt-with ask where it stands,
    /// or the bead whole. The selection leads and the mode follows, as
    /// anywhere.
    pub(crate) fn open_reference(
        &mut self,
        target: select::RefTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            select::RefTarget::Ask {
                bead,
                ask,
                open: true,
            } => {
                self.select(Selected::Decision(bead.clone()), window, cx);
                self.select_ask(bead, ask, cx);
            }
            select::RefTarget::Ask {
                bead,
                ask,
                open: false,
            } => {
                // A folded "Decided" has no row to select: unfold it, as
                // opening the row from the list does. So has an ask past
                // the page the history draws: draw down to it.
                self.change(cx, |m| m.show_decided(&bead, ask));
                self.select(Selected::Decided(bead, ask), window, cx);
            }
            select::RefTarget::Bead { bead } => {
                self.open_bead(bead, window, cx);
            }
        }
    }

    /// Copies what is selected of the messages and the ask cards. A field
    /// copies its own selection while the focus is in it.
    pub(crate) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        // On the Agent groups entry the band walked to has its command
        // copied, as its menu's Copy command does.
        if self.copy_walked(cx) {
            return;
        }
        if let Some(text) = self.selection.read(cx).text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        }
    }

    pub(crate) fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        // The editor's keys are its own, a stage file's or a prompt's: a text
        // is no list to step, and Tab in its field does nothing. Nor is
        // Build's command field's.
        if self.stage_field_focused(window, cx) || self.build_field_focused(window, cx) {
            return;
        }
        // With a page's outside links open, Tab walks its controls instead
        // of leaving the sheet for the next conversation.
        if self.pages_shown() && self.pages.links_open && self.page_links_count().is_some() {
            let in_links = self.pages.links.controls_focused(window, cx);
            if by > 0 && !in_links && self.pages.links.focus_first(window, cx) {
                return;
            }
            match by > 0 {
                true => window.focus_next(cx),
                false => window.focus_prev(cx),
            }
            return;
        }
        // The Yard view has a list of its own, the entries the window lists,
        // which a step moves between as it moves between a mode's rows: it
        // goes to the next or the previous, around the ends, and the view
        // stays open. Ahead of Build's check below, since what stands under
        // the view is not stepped.
        // On the Agent groups entry a step walks its bands first, whose
        // switches space pulls (look.md's key hint bar: `tab switch`).
        if self.agents_shown() {
            return self.step_agents(by, cx);
        }
        if !self.sheet_open() && self.step_question(by, window, cx) {
            return;
        }
        if self.panel.plugin.is_some() && !self.sheet_open() {
            return self.step_panel(by, window, cx);
        }
        // The list is not drawn while Build is open: there are no rows to
        // step, and a step would leave Build for a row nobody can see.
        if self.model.as_ref().is_some_and(Model::building) {
            return;
        }
        self.shut_sheets(cx);
        let mode = self.mode();
        self.change_in_window(Some(window), cx, |m| m.step_in(mode, by));
        self.focus_row(window, cx);
    }

    /// Steps the rail to the mode `by` on from the open one, around the
    /// ends: the brackets, from anywhere.
    pub(crate) fn step_mode(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.show_view(self.next_view(by), window, cx);
    }

    /// Opens `mode`: the row it was left on, where that is still there,
    /// else its own default. The open row and the list's scroll stay the
    /// old mode's. Without a model there is no list to show, and its icons
    /// are inert.
    pub(crate) fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.mode();
        if self.model.is_none() {
            return;
        }
        if self.panel.plugin.is_some() {
            self.panel.leave();
            cx.notify();
        }
        if from == mode {
            // The row and scroll are still in place under the sheet, and
            // where a session's screen stands for them.
            if self.covered() {
                self.shut_sheets(cx);
                self.sheet_changed(cx);
                self.focus_row(window, cx);
                cx.notify();
            }
            return;
        }
        // Decide left with no card open is come back to so: the row kept of
        // an earlier visit would open a parked bead by itself.
        let open = self.model.as_ref().and_then(|m| m.selected().cloned());
        if open.is_some() || from == Mode::Decisions {
            let mut kept = self.places.get(&self.yard).cloned().unwrap_or_default();
            kept.rows[from.index()] = open;
            kept.lists[from.index()] = (px(0.) - self.rows.offset().y).max(px(0.));
            self.places.insert(self.yard.clone(), kept);
        }
        let yard = self.yard.clone();
        let mut settings = self.settings.clone().with_mode(&yard, mode);
        // Timetable opened or left: what was seen is kept, per yard.
        // Opening clears the dot.
        if (from == Mode::Timetable) != (mode == Mode::Timetable)
            && let Some(model) = self.model.as_mut()
        {
            let looked = model.timetable_visited(mode == Mode::Timetable);
            settings = settings.with_timetable_seen(&yard, looked);
        }
        self.set(settings, cx);
        let row = self.places.get(&yard).and_then(|kept| kept.row(mode));
        self.shut_sheets(cx);
        self.change_in_window(Some(window), cx, |m| m.show(mode, row));
        let mut at = self.rows.offset();
        at.y = px(0.)
            - self
                .places
                .get(&yard)
                .map(|kept| kept.list(mode))
                .unwrap_or(px(0.));
        self.rows.set_offset(at);
        self.focus_row(window, cx);
    }

    /// One key marks one notice read, on the open yard row; on a card `x`
    /// puts the ask aside.
    pub(crate) fn dismiss(&mut self, _: &Dismiss, _: &mut Window, cx: &mut Context<Self>) {
        if self.model.as_ref().and_then(|m| m.selected()) == Some(&Selected::Yard) {
            self.change(cx, |m| m.dismiss());
            return;
        }
        self.later_now(cx);
    }

    /// Marks every notice read, on the open yard row: shift-x and the
    /// button in the row's head. Elsewhere it does nothing.
    pub(crate) fn dismiss_all(&mut self, cx: &mut Context<Self>) {
        self.change(cx, |m| m.dismiss_all());
    }

    /// Leaves the fields of a way to a yard, where there is none. Where the
    /// yard answers under them, it opens, and the line has the keys, as when
    /// a yard is switched to.
    pub(crate) fn leave_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.yard_said = None;
        self.adding = None;
        self.welcome.pairs = None;
        let answers = self.answers_under_adding();
        self.answered_while_adding = false;
        if answers {
            self.down = None;
            self.refresh_switch(cx);
            window.focus(&self.line.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus.clone(), cx);
            self.welcome.hold_again();
        }
        cx.notify();
    }

    /// Esc leaves what it can: the cheatsheet, the About card, the Feedback
    /// form, a picture's menu, the image or the film over the window, a
    /// session's screen,
    /// the editor's field and then the editor (with the text kept), the letter
    /// the line answers (with the words kept), a decline asked for words, the
    /// words for the card's keys, the pick, then the
    /// words.
    pub(crate) fn leave(&mut self, _: &Leave, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_keys {
            self.show_keys = false;
            cx.notify();
            return;
        }
        if self.about.is_some() {
            return self.shut_about(window, cx);
        }
        if self.settings_open && self.plugins.removing.is_some() {
            return self.cancel_remove(cx);
        }
        if self.feedback.is_some() {
            return self.shut_feedback(window, cx);
        }
        if self.picture_menu.is_some() {
            return self.shut_picture_menu(cx);
        }
        if self.image_open.is_some() {
            return self.shut_image(window, cx);
        }
        if self.film_fills() {
            return self.leave_film(window, cx);
        }
        if self.switch_question.is_some() {
            return self.stop_left(cx);
        }
        if self.switching.is_some() {
            return self.toggle_switcher(window, cx);
        }
        // A session's screen stands in the place of all that follows, and
        // under what is above.
        if let Some(open) = &self.screen_open {
            // A name asked for in its head is asked for no more first.
            return match open.naming.is_some() {
                true => self.end_typing(None, cx),
                false => self.shut_screen(window, cx),
            };
        }
        // The editor stands there too, under a refusal's words. Esc in its
        // field leaves the field, and what is typed stays: Cancel is what
        // drops it.
        if self.editor_open() {
            if (self.model.as_ref()).is_some_and(|m| m.notice.fault && !m.notice.text.is_empty()) {
                return self.notice(String::new(), cx);
            }
            return self.leave_editor(window, cx);
        }
        // A crew member's menu or popover beside the line shuts first,
        // switching nothing, and the line has the keys.
        if self.leave_crew_run(window, cx) {
            return;
        }
        // The Teammates pane's Invite form shuts first, filing nothing.
        if self.invite.is_some() {
            return self.shut_invite(Some(window), cx);
        }
        // A group's Edit panel shuts first, with nothing saved, and the view
        // stays; before it, the field a model's id is typed in.
        if self.agents_editing.is_some() && self.agents_shown() {
            if self.leave_group_model(window, cx) {
                return;
            }
            return self.shut_group_edit(Some(window), cx);
        }
        // So does a route's, and its Delete popover, sending nothing.
        if self.agents_route_editing.is_some() && self.agents_shown() {
            return self.shut_route_edit(Some(window), cx);
        }
        if self.agents_route_confirm.is_some() && self.agents_shown() {
            return self.cancel_delete_route(cx);
        }
        // A switch's confirm shuts first, sending nothing, and the view
        // stays.
        if self.yard_switch_confirm.is_some() && self.agents_you_shown() {
            return self.yard_switch_cancel(cx);
        }
        // A refused pull's popover shuts first, and the view stays; so
        // does a confirm's.
        if (self.agents_failed.is_some()
            || self.agents_undo_failed.is_some()
            || self.agents_route_failed.is_some()
            || self.providers_failed.is_some()
            || self.providers_confirm.is_some())
            && self.agents_shown()
        {
            self.agents_failed = None;
            self.agents_undo_failed = None;
            self.agents_route_failed = None;
            self.providers_failed = None;
            self.providers_confirm = None;
            cx.notify();
            return;
        }
        // A Providers row's menu counts while the view stands, and a yard
        // card's while the settings do: a mode that shut the view leaves
        // its state behind, and an esc is not its.
        if self.providers_menu.is_some() && (self.agents_shown() || self.settings_open) {
            self.shut_menu();
            cx.notify();
            return;
        }
        // A menu or confirmation owns Esc first. Dismissing a toast
        // must still let Esc leave a field and forget any secret, but
        // must not also discard a card's pick or draft.
        // A letter the line answers waits for the next Esc, as a refused
        // reply has both.
        let answering = self
            .open()
            .map(|(with, _)| with)
            .filter(|with| self.drafts.answering(with).is_some())
            .filter(|_| self.line.focus_handle(cx).is_focused(window));
        if self
            .model
            .as_ref()
            .is_some_and(|m| m.notice.fault && !m.notice.text.is_empty())
        {
            self.notice(String::new(), cx);
            if answering.is_some() {
                return;
            }
            if !self.secret.focus_handle(cx).is_focused(window)
                && !self.line.focus_handle(cx).is_focused(window)
            {
                return;
            }
        }
        if let Some(with) = answering {
            return self.answer(&with, None, cx);
        }
        if self.settings_open {
            return self.toggle_settings(window, cx);
        }
        if self.agents_shown() {
            return self.toggle_agents(window, cx);
        }
        if self.pages_shown() {
            return self.toggle_pages(window, cx);
        }
        if let Some(first_run) = self.first_run.clone() {
            return first_run.update(cx, |first_run, cx| first_run.leave(cx));
        }
        // The fields of a way to a yard, where there is none.
        if self.down.is_some() && self.adding.is_some() {
            return self.leave_adding(window, cx);
        }
        if self.leave_question(cx) {
            return;
        }
        if self.declining.take().is_some() {
            self.shown(cx);
            window.focus(&self.focus.clone(), cx);
            cx.notify();
            return;
        }
        // Esc in Decide's filter leaves it, and what is typed stays.
        if self.filter.focus_handle(cx).is_focused(window) {
            window.focus(&self.focus.clone(), cx);
            return;
        }
        // Esc in Build's command field leaves it, and what is typed stays.
        if self.build_field_focused(window, cx) {
            window.focus(&self.focus.clone(), cx);
            return;
        }
        // Esc shuts Build's review of its changes: they stand on the line as
        // they did.
        if self.build_cards.is_some() {
            self.build_close_cards(cx);
            return;
        }
        // And the sheet of Apply, Take or Follow.
        if self.repo_sheet.is_some() {
            self.shut_repo_sheet(cx);
            return;
        }
        if self.build_kind.take().is_some() {
            cx.notify();
            return;
        }
        if self.source_details.take().is_some() && self.model.as_ref().is_some_and(|m| m.building())
        {
            cx.notify();
            return;
        }
        // Esc shuts the bead drawer: the focus is in it or the reading
        // pane from here on, past the overlays, the away fields, the
        // decline and the filter above, and ahead of the card's own
        // leavings below.
        if self.inspector.line_return.is_some() && !self.home_open {
            return self.return_to_line(window, cx);
        }
        if self.bead_full && self.drawer.is_some() {
            self.bead_full = false;
            window.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        if self.depot_panel.take().is_some() || self.drawer.take().is_some() {
            cx.notify();
            return;
        }
        // Esc shuts the context drawer, as it shuts the bead drawer
        // above it: one right-side panel stands at a time.
        if self.context.is_some() {
            self.shut_context(cx);
            return;
        }
        // Esc stops a connect to the edge that waits for its approval.
        if self.edge_connect.is_some() {
            self.leave_edge();
            cx.notify();
            return;
        }
        // Then it is the pane's "Not now", once the keys are out of the
        // device's name.
        if self.phone_open() && !self.home_open {
            if self.device_name.focus_handle(cx).is_focused(window) {
                return window.focus(&self.focus, cx);
            }
            return self.leave_phone(window, cx);
        }
        if let Some(card) = self.inline_focused(window, cx) {
            if card.focus.is_focused(window) {
                window.focus(&self.line.focus_handle(cx), cx);
            } else {
                window.focus(&card.focus, cx);
            }
            return cx.notify();
        }
        // Fields, menus and the proposal review own Escape first.
        if !self.home_open
            && self.model.as_ref().is_some_and(Model::building)
            && !self.build_depot_open(cx)
            && !self.line.focus_handle(cx).is_focused(window)
        {
            window.focus(&self.focus, cx);
            return self.set_flow_view(FlowView::List, cx);
        }
        // A history list has no waiting card under the pointer. Escape
        // returns to the waiting cards; it must not act on the hidden row.
        if self.decide_history_list() {
            return self.show_decide(super::decide::DecideSection::Waiting, cx);
        }
        // A parked bead's card leaves its line, then the pick, then the
        // words.
        if let Some(bead) = self.waiting_card() {
            return self.leave_waiting(bead, window, cx);
        }
        let Some((bead, ask)) = self.card() else {
            return;
        };
        // Esc in a secret's field leaves it, and nothing of it stays.
        if self.secret.focus_handle(cx).is_focused(window) {
            self.secret_typed.clear();
            self.secret
                .update(cx, |field, cx| field.set_value("", window, cx));
            self.shown(cx);
            window.focus(&self.focus.clone(), cx);
            return;
        }
        // Esc in a weighty card's number field leaves it, and what is
        // typed stays: the number is no secret.
        if self.typeback.focus_handle(cx).is_focused(window) {
            window.focus(&self.focus.clone(), cx);
            return;
        }
        if self.line.focus_handle(cx).is_focused(window) {
            window.focus(&self.focus.clone(), cx);
            return;
        }
        // The window holds the keys: first the pick, then the words.
        let chosen = self
            .model
            .as_ref()
            .and_then(|m| {
                let now = chrono::Utc::now();
                match m.selected() {
                    Some(Selected::Decision(b)) => m
                        .decision_detail(b, &now)
                        .and_then(|d| d.asks.into_iter().find(|a| a.ask == ask))
                        .map(|a| a.chosen),
                    Some(Selected::Decided(b, a)) => {
                        m.decided_detail(b, *a, &chrono::Local).map(|d| d.chosen)
                    }
                    _ => None,
                }
            })
            .unwrap_or(0);
        if chosen != 0 {
            self.change(cx, |m| {
                m.clear_choice(&bead, ask);
                Vec::new()
            });
        } else if !self.line.read(cx).value().is_empty() {
            self.set_line_in_window(String::new(), Some(window), cx);
            self.ask_words.remove(&(bead, ask));
        }
    }

    /// What a sheet that stands where the conversation is, the settings or
    /// the Agents view, does to the window as it opens or shuts.
    pub(crate) fn sheet_changed(&mut self, cx: &mut Context<Self>) {
        // The sheet takes the whole window: no letter is drawn under it, and
        // a pointer that leaves one is told of no leave. The mark goes with
        // the sheet, or the bar would wait over that letter when the
        // conversation shows again. Its emoji's mark goes with it, as where
        // the open row changes. The bead drawer shuts with them: the sheet
        // stands in place of the reading pane it stands beside. The
        // context drawer shuts with it, here and in the model.
        self.react_hover = None;
        self.depot_panel = None;
        self.drawer = None;
        self.leave_main(cx);
        self.shut_context(cx);
        // A card under a sheet is not in view, and neither is its field:
        // nothing typed of a secret waits there.
        self.forget_secret(cx);
        self.shown(cx);
    }

    /// Whether a sheet stands where the conversation is: the settings, or
    /// the Agents view. The keys are the window's while one does, and
    /// nothing of the row it covers is laid out, scrolled, answered or
    /// told of as seen.
    pub(crate) fn sheet_open(&self) -> bool {
        self.settings_open || self.agents_shown() || self.pages_shown()
    }

    /// Shuts the sheet that stands where the conversation is, whichever,
    /// and the session's screen or the editor that does: what opens a row or
    /// a mode shows it.
    pub(crate) fn shut_sheets(&mut self, cx: &mut Context<Self>) {
        self.leave_main(cx);
        self.settings_open = false;
        self.agents_open = false;
        self.pages.open = false;
    }

    /// Shows the settings where the conversation is, or what was open
    /// again. While they show, the window holds the keys: nothing typed
    /// goes to a line that is not in view.
    pub(crate) fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_search(window, cx);
        self.shut_menu();
        self.settings_open = !self.settings_open;
        // One sheet stands at a time.
        self.agents_open = false;
        self.pages.open = false;
        self.sheet_changed(cx);
        if self.settings_open && self.settings.section == Section::Plugins {
            self.check_plugins(cx);
        }
        // Voice opens onto its section: the microphones it offers are read,
        // so that the one chosen shows by its name.
        if self.settings_open && self.settings.section == Section::Voice {
            self.read_inputs(cx);
        }
        let conversation = self.model.as_ref().and_then(|m| m.selected_conversation());
        let focus = match conversation {
            Some(_) if !self.settings_open => self.line.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Draws the window with `settings` from now on and keeps them. What
    /// keeps them from being kept is said in the settings, and the window
    /// has them all the same until it closes.
    pub(crate) fn set(&mut self, settings: Settings, cx: &mut Context<Self>) {
        if settings == self.settings {
            return;
        }
        // What waits to be told of is dropped where the person changed what
        // they want told of. A sound chosen meanwhile drops nothing: the
        // waiting notification goes by it.
        if !settings
            .notifications
            .tells_the_same(&self.settings.notifications)
        {
            self.burst.clear();
            self.burst_generation = self.burst_generation.wrapping_add(1);
        }
        // The line and the messages take their colours from this.
        cx.set_global(settings.look);
        if let Some(file) = &self.kept {
            self.unkept = settings.write(file).err().map(|err| err.to_string());
        }
        let switched_on = settings.notifications.on && !self.settings.notifications.on;
        // The yards moved where another is to open, or one is listed no
        // longer as it was reached: a change of a web view or a run base
        // alone moves neither the switch nor what the agents' section
        // holds.
        let yards_moved = settings.open != self.settings.open
            || settings.yards.len() != self.settings.yards.len()
            || settings
                .yards
                .iter()
                .zip(self.settings.yards.iter())
                .any(|(set, was)| !set.same_yard(was));
        let shown = self.yard.clone();
        let view_of = |set: &Settings| {
            set.yard(&shown)
                .and_then(|yard| yard.view(&self.env.socket))
                .map(str::to_string)
        };
        let view_moved = view_of(&settings) != view_of(&self.settings);
        // The run base moves with its setting and with the view's, which
        // it is derived from where none is set.
        let run_set_of = |set: &Settings| set.yard(&shown).map(|yard| yard.run_base.clone());
        let run_moved = run_set_of(&settings) != run_set_of(&self.settings) || view_moved;
        self.settings = settings;
        if switched_on {
            self.ask_permission(cx);
        }
        if yards_moved {
            // The open yard may be another, or another home's: what the
            // switch said is gone, and read anew.
            self.switch_reset();
            self.agents_reset(cx);
            self.refresh_switch(cx);
        }
        if view_moved {
            // The address the field holds is the yard's again, its hint
            // the address in effect, and a note's pages go by whether
            // the view answers at it.
            let base = self
                .settings
                .yard(&shown)
                .map(|yard| yard.web_view.clone())
                .unwrap_or_default();
            set_input_value(self.handle, &self.view, base, cx);
            let effect = self
                .settings
                .yard(&shown)
                .and_then(|yard| yard.view(&self.env.socket))
                .unwrap_or("")
                .to_string();
            set_input_placeholder(self.handle, &self.view, effect, cx);
            self.view_probe(cx);
        }
        if run_moved {
            let base = self.run_set();
            let usual = self.run_usual();
            set_input_value(self.handle, &self.run, base, cx);
            set_input_placeholder(self.handle, &self.run, usual, cx);
            self.run_probe(cx);
        }
        cx.notify();
    }

    /// What closing the window does, on this system and by the settings.
    /// Whether a host draws the tray's item is asked only where it decides
    /// anything: under sway, with the item on.
    pub(crate) fn closing(&self) -> settings::Closing {
        let system = settings::System::here();
        #[cfg(target_os = "linux")]
        let host = system == settings::System::Sway && self.settings.menu_bar && self.tray.drawn();
        #[cfg(not(target_os = "linux"))]
        let host = false;
        self.settings.closing(system, host)
    }

    /// footplate has its item in the menu bar, or no longer.
    pub(crate) fn menu_bar_on(&mut self, on: bool, cx: &mut Context<Self>) {
        self.set(
            Settings {
                menu_bar: on,
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// The system tells of what arrives, or no longer.
    pub(crate) fn notify_on(&mut self, on: bool, cx: &mut Context<Self>) {
        self.set(
            Settings {
                notifications: Notify {
                    on,
                    ..self.settings.notifications
                },
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// `kind` is among what the system tells of, or no longer.
    pub(crate) fn notify_of(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let notifications = self.settings.notifications;
        self.set(
            Settings {
                notifications: notifications.with(kind, !notifications.chosen(kind)),
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// What the system tells of `kind` has a sound, or no longer.
    pub(crate) fn notify_sound(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let notifications = self.settings.notifications;
        self.set(
            Settings {
                notifications: notifications.with_sound(kind, !notifications.sounds(kind)),
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// Talking with the yard by voice is on, or no longer. The switch
    /// alone sends nothing: only a voice session the person starts does.
    pub(crate) fn voice_on(&mut self, on: bool, cx: &mut Context<Self>) {
        // Nothing is sent while voice is off: a session that stands ends
        // with the switch.
        if !on {
            self.end_voice(cx);
            self.voice_refusal = None;
        }
        self.set(
            Settings {
                voice: on,
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// A voice session left standing with nobody speaking ends itself after
    /// `minutes`.
    pub(crate) fn voice_idle(&mut self, minutes: u8, cx: &mut Context<Self>) {
        self.set(
            Settings {
                voice_idle: minutes,
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// The voice that speaks is `name`, or the provider's own where `name`
    /// is empty, and the list shuts. The provider fixes a session's voice
    /// when it starts, so the choice reaches the next session: a session that
    /// stands is sent nothing and speaks as it did.
    pub(crate) fn pick_voice(&mut self, name: &str, cx: &mut Context<Self>) {
        self.set(
            Settings {
                voice_name: name.to_string(),
                ..self.settings.clone()
            },
            cx,
        );
        cx.notify();
    }

    /// The microphone a voice session hears through is the one with host id
    /// `id`, or the system's default where `id` is empty. Devices open as a
    /// session starts, so the choice reaches the next session: one that
    /// stands is left as it was.
    pub(crate) fn pick_voice_input(&mut self, id: &str, cx: &mut Context<Self>) {
        self.set(
            Settings {
                voice_microphone: id.to_string(),
                ..self.settings.clone()
            },
            cx,
        );
        cx.notify();
    }

    /// The text a step larger or smaller.
    pub(crate) fn resize(&mut self, by: i8, cx: &mut Context<Self>) {
        self.set(self.settings.clone().sized(by), cx);
    }

    pub(crate) fn usual_size(&mut self, cx: &mut Context<Self>) {
        self.set(
            Settings {
                text: settings::TEXT,
                ..self.settings.clone()
            },
            cx,
        );
    }

    pub(crate) fn look(&mut self, look: Look, cx: &mut Context<Self>) {
        self.set(
            Settings {
                look,
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// The item's mark in the menu bar or the tray is the choice's:
    /// white, black, or as the system draws it. The item draws it
    /// without a restart.
    pub(crate) fn tray_mark(&mut self, mark: Look, cx: &mut Context<Self>) {
        self.set(
            Settings {
                tray: mark,
                ..self.settings.clone()
            },
            cx,
        );
    }

    /// Keeps the web view's base address that is typed, on the yard
    /// the window shows: its pages open in the browser through it. What
    /// is no address is said, and nothing changed.
    pub(crate) fn submit_view(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let address = self.view.read(cx).value().to_string();
        cx.notify();
        match self.settings.clone().with_yard_view(&self.yard, &address) {
            Ok(settings) => {
                self.view_said = None;
                self.set(settings, cx);
            }
            Err(why) => self.view_said = Some(why),
        }
    }

    /// The shown yard's web view is unset again: its usual.
    pub(crate) fn usual_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view_said = None;
        self.view
            .update(cx, |input, cx| input.set_value("", window, cx));
        let yard = self.yard.clone();
        if let Ok(settings) = self.settings.clone().with_yard_view(&yard, "") {
            self.set(settings, cx);
        }
    }

    /// Keeps the run base that is typed, on the yard the window shows:
    /// its pages run in the browser through it. What is no address is
    /// said, and nothing changed; empty is the yard's view, where it has
    /// one, on the sandbox port again.
    pub(crate) fn submit_run(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let address = self.run.read(cx).value().to_string();
        cx.notify();
        match self.settings.clone().with_yard_run(&self.yard, &address) {
            Ok(settings) => {
                self.run_said = None;
                self.set(settings, cx);
            }
            Err(why) => self.run_said = Some(why),
        }
    }

    /// Keeps the voice key that is typed, in `voice.key` beside the
    /// settings: talking with the yard by voice is spoken to OpenAI
    /// with it. Enter keeps it and clears the field. What is no key is
    /// said, and nothing changed; the key itself is never in the
    /// settings file.
    pub(crate) fn submit_voice_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.voice_key.read(cx).value().to_string();
        self.voice_key
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
        if key.trim().is_empty() {
            self.voice_said = Some("A key is wanted: your OpenAI project's.".to_string());
            return;
        }
        let Some(file) = self.kept.as_ref() else {
            self.voice_said = Some(
                "There is no home directory to keep the voice key in. Set FOOTPLATE_OPENAI_KEY."
                    .to_string(),
            );
            return;
        };
        match yard::keep_voice_key(&file.with_file_name(yard::VOICE_KEY_FILE), key.trim()) {
            Ok(()) => self.voice_said = None,
            Err(why) => self.voice_said = Some(why),
        }
    }

    /// The shown yard's run base is empty again: its view, where it has
    /// one, on the sandbox port.
    pub(crate) fn usual_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_said = None;
        self.run
            .update(cx, |input, cx| input.set_value("", window, cx));
        let yard = self.yard.clone();
        if let Ok(settings) = self.settings.clone().with_yard_run(&yard, "") {
            self.set(settings, cx);
        }
        cx.notify();
    }

    /// Shows the cheatsheet of the open view's keys, or shuts it again.
    /// The window keeps the focus it had: the keys still answer under
    /// the sheet, and esc shuts it first.
    pub(crate) fn toggle_keys(&mut self, cx: &mut Context<Self>) {
        self.show_keys = !self.show_keys;
        cx.notify();
    }

    /// Shows the About card: the version of this footplate, and what the
    /// yardr on this machine gives to `--version`, which is asked now, off the
    /// window's thread; the card stands meanwhile, saying so. One that
    /// stands already is left as it is, and esc shuts it. Alone, it has a
    /// dialog of its own, which the kit focuses as it opens and gives back as
    /// it closes. Over the Feedback form it is drawn in the form's dialog,
    /// which the kit does not focus again, so the card takes the keys itself
    /// and keeps what had them, to give back.
    pub(crate) fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.about.is_some() {
            return;
        }
        self.shut_search(window, cx);
        let focus = cx.focus_handle();
        let mut back = None;
        if self.feedback.is_some() {
            back = window.focused(cx);
            window.focus(&focus, cx);
        }
        self.about = Some(About {
            seen: None,
            focus,
            back,
        });
        cx.notify();
        let machine = self.means.machine.clone();
        cx.spawn(async move |this, cx| {
            let seen = cx
                .background_executor()
                .spawn(async move { machine.seen() })
                .await;
            this.update(cx, |this, cx| {
                // A card that was shut meanwhile has nothing to be told.
                if let Some(about) = this.about.as_mut() {
                    about.seen = Some(seen);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Shuts the About card. Where the Feedback form's dialog stands on
    /// with it gone, as when the card's button shuts it, the form has the keys
    /// again: the thanks, where it was sent meanwhile, else what had them
    /// before the card.
    pub(crate) fn shut_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(about) = self.about.take() {
            // Esc and a press outside close the dialog before they say so,
            // and the focus is back on what the dialog took over. The next
            // frame opens the form anew, which gives that back when it closes:
            // a field of the form put there now would be given back instead,
            // once the form is gone.
            if dialog_stands(window, cx)
                && let Some(form) = &self.feedback
                && let Some(focus) = form
                    .sent
                    .then_some(&form.thanks_focus)
                    .or(about.back.as_ref())
            {
                window.focus(focus, cx);
            }
            self.leave_dialog(super::state::Left::About(about));
        }
        cx.notify();
    }

    /// The open view, as the cheatsheet names its keys: the switcher
    /// and the settings over whatever they stand on, the away screen
    /// and the first run as one screen, else the open row, else the
    /// mode.
    pub(crate) fn keys_view(&self) -> KeysView {
        if self.switching.is_some() {
            return KeysView::Switcher;
        }
        if self.settings_open {
            return KeysView::Settings;
        }
        if self.agents_shown() {
            return KeysView::Agents;
        }
        if self.pages_shown() {
            return match (self.means.web)() {
                super::pages::Engine::Proved(_)
                    if self
                        .page_shown()
                        .as_deref()
                        .is_some_and(|id| self.page_host_url(id).is_some()) =>
                {
                    KeysView::PagesHosted
                }
                super::pages::Engine::Proved(_) => KeysView::Pages,
                _ => KeysView::PagesFallback,
            };
        }
        if self.image_open.is_some()
            || self.film_fills()
            || self.screen_open.is_some()
            || self.editor_open()
            || self.first_run.is_some()
            || self.switch_question.is_some()
        {
            return KeysView::Away;
        }
        if self.down.is_some() && !self.reconnecting() {
            return KeysView::Away;
        }
        if self.decide_history_list() {
            return KeysView::DecideHistory;
        }
        match self.model.as_ref().and_then(|m| m.selected().cloned()) {
            Some(Selected::Conversation(_)) => KeysView::Conversation,
            Some(Selected::Decision(_) | Selected::Decided(_, _)) => KeysView::Card,
            Some(Selected::Waiting(_)) => KeysView::Waiting,
            // The Lines details of a parked bead hold the card's keys for
            // its moves.
            Some(Selected::Bead(_)) if self.waiting_card().is_some() => KeysView::Moves,
            Some(Selected::Grants) => KeysView::Grants,
            Some(Selected::Teammates) => KeysView::Teammates,
            Some(Selected::Pairing) if self.phone_open() => KeysView::Phone,
            Some(Selected::Pairing) => KeysView::Pairing,
            Some(Selected::Yard) => KeysView::Yard,
            Some(Selected::Flow(_, _, _)) if self.model.as_ref().is_some_and(Model::building) => {
                KeysView::Build
            }
            Some(_) => KeysView::Timetable,
            None => match self.mode() {
                Mode::Decisions => KeysView::Card,
                Mode::Timetable => KeysView::Timetable,
                Mode::Chat => KeysView::Conversation,
            },
        }
    }

    /// From the yard's menu, by its key or its last row: the menu shuts, and
    /// the settings stand at their yards, where a further yard is added. A
    /// window of the one yard the environment names adds none.
    pub(crate) fn add_yard_from_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.env.yard.is_some() {
            return;
        }
        self.switching = None;
        if !self.settings_open {
            self.toggle_settings(window, cx);
        }
        // The yards section, whatever stood open.
        self.pick_section(Section::Yards, cx);
        cx.notify();
    }

    /// Whether a yard can be set up from here: the yard that is away is
    /// this run's own, at its socket, and nothing answers there. Another
    /// home's yard, and one at an address, are not footplate's to make.
    /// Nor is one that is only stopped: its home holds a yard already.
    pub(crate) fn sets_up_here(&self) -> bool {
        if !cfg!(unix) {
            return false;
        }
        let here = self.entry.as_ref().is_some_and(|yard| {
            !yard.is_far()
                && (yard.socket.is_empty() || std::path::Path::new(&yard.socket) == self.env.socket)
        });
        here && self.env.yard.is_none()
            && self.away == Away::Trying
            && !self.yard_is_stopped()
            && !self.answers_under_adding()
    }

    /// "Make a yard here": the first run begins, where the window asks
    /// where the yard runs. The yard goes on being asked for meanwhile, and
    /// is followed as soon as it answers, under the first run.
    pub(crate) fn set_up_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pairing || self.first_run.is_some() || !self.sets_up_here() {
            return;
        }
        // A yard that answered under the fields is left with them: where
        // it answers, it opens under the first run.
        if self.answered_while_adding {
            self.answered_while_adding = false;
            if !self.unreached.contains_key(&self.yard) {
                self.down = None;
                self.refresh_switch(cx);
            }
        }
        self.adding = None;
        self.yard_said = None;
        // Where the first run is left, the question it began at stands.
        self.welcome.at = At::Yard;
        let (means, socket, name) = (
            self.means.clone(),
            self.env.socket.clone(),
            self.name.clone(),
        );
        let (handle, selection) = (self.handle, self.selection.clone());
        let first_run =
            cx.new(|cx| FirstRun::new(means, &socket, &name, &selection, handle, window, cx));
        cx.subscribe(&first_run, |this, _, ended: &Ended, cx| {
            this.first_run = None;
            // A yard that was looked for in vain is looked for again after
            // a while that grows: the one that was just made is there now.
            if matches!(ended, Ended::Talking { .. }) && this.down.is_some() {
                let yard = this.yard.clone();
                this.reopen_anew(Some(&yard), cx);
                this.opened_first();
            }
            // The switch stood aside while the first run owned fetching:
            // what it made is read now.
            this.refresh_switch(cx);
            // The line has the keys, as when a yard is switched to.
            let (handle, focus) = (this.handle, this.line.focus_handle(cx));
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
            });
            if let Ended::Talking { yardmaster, edge } = ended {
                this.setup_yardmaster = Some(yardmaster.clone());
                // Known before the switch reads it, so that a phone is
                // offered what this yard needs from the start.
                let edge = Some(edge.clone());
                this.switch_edge = edge.clone();
                this.change(cx, |m| m.edge_read(edge));
                this.wanted_row = Some(this.yardmaster());
                this.seek_wanted(cx);
            }
            cx.notify();
        })
        .detach();
        window.focus(&first_run.focus_handle(cx), cx);
        self.first_run = Some(first_run);
        cx.notify();
    }

    /// Opens the row that is wanted, once the yard has it.
    pub(crate) fn seek_wanted(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.wanted_row.clone() else {
            return;
        };
        if self.first_run.is_some() || self.down.is_some() {
            return;
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        if !model.has_row(&row) {
            return;
        }
        self.wanted_row = None;
        self.shut_sheets(cx);
        self.change(cx, |m| m.select(row));
        // The keys go to it, as to a row the person opens.
        let (handle, this) = (self.handle, cx.weak_entity());
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| this.focus_row(window, cx)).ok()
            });
        });
    }

    /// Whether the yard answers under a way's open fields: it answered
    /// while they stood open, and is not away again since. The screen
    /// says so, and leaving the fields opens it.
    pub(crate) fn answers_under_adding(&self) -> bool {
        self.answered_while_adding && !self.unreached.contains_key(&self.yard)
    }

    /// Start in the status row: `yardr up`. Safe to repeat, so starting
    /// a yard that runs, or twice, changes nothing.
    pub(crate) fn start_yard(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        if self.switch_busy.is_some() {
            return;
        }
        self.switch_busy = Some(SwitchBusy::Starting);
        self.switch_troubles = Vec::new();
        self.switch_note = None;
        cx.notify();
        let opening = self.opening;
        cx.spawn(async move |this, cx| {
            let up = cx
                .background_executor()
                .spawn(async move { yardr.up() })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    return;
                }
                this.switch_busy = None;
                match up {
                    Ok(up) if up.up => {}
                    Ok(up) => {
                        this.switch_troubles = up.troubles();
                        if this.switch_troubles.is_empty() {
                            this.switch_troubles = vec![
                                "The yard did not start, and yardr did not say why.".to_string(),
                            ];
                        }
                    }
                    Err(why) => this.notice(why, cx),
                }
                this.refresh_switch(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Stop in the status row: `down` without the flag first, which on a
    /// yard with agents stops nothing and asks what it would stop. With
    /// no agent it stops the yard at once, and asks nothing.
    pub(crate) fn stop_yard(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        if self.switch_busy.is_some() || self.switch_question.is_some() {
            return;
        }
        self.switch_busy = Some(SwitchBusy::Asking);
        cx.notify();
        let opening = self.opening;
        cx.spawn(async move |this, cx| {
            let down = cx
                .background_executor()
                .spawn(async move { yardr.down(false) })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    return;
                }
                this.switch_busy = None;
                match down {
                    Ok(down) if down.confirm => {
                        // The question takes the conversation's place: no
                        // letter is drawn under it, and the pointer that
                        // leaves one is told of no leave. The mark goes
                        // with it, as with the settings, and its emoji's.
                        this.react_hover = None;
                        this.leave_main(cx);
                        this.switch_question = Some(down);
                    }
                    Ok(down) => {
                        let troubles = down.troubles();
                        if !troubles.is_empty() {
                            this.notice(troubles.join("\n"), cx);
                        }
                    }
                    Err(why) => this.notice(why, cx),
                }
                this.refresh_switch(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// "Stop them": `down` again, with the flag. The turn each agent is
    /// in is lost; what they have not committed stays in their worktrees.
    pub(crate) fn stop_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        if self.switch_busy.is_some() {
            return;
        }
        self.switch_question = None;
        self.switch_busy = Some(SwitchBusy::Stopping);
        cx.notify();
        let opening = self.opening;
        cx.spawn(async move |this, cx| {
            let down = cx
                .background_executor()
                .spawn(async move { yardr.down(true) })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    return;
                }
                this.switch_busy = None;
                match down {
                    Ok(down) => {
                        let troubles = down.troubles();
                        if !troubles.is_empty() {
                            this.notice(troubles.join("\n"), cx);
                        }
                    }
                    Err(why) => this.notice(why, cx),
                }
                this.refresh_switch(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// "Leave running": the question is gone, and nothing was stopped.
    pub(crate) fn stop_left(&mut self, cx: &mut Context<Self>) {
        self.switch_question = None;
        cx.notify();
    }

    /// The settings show `section` alone, and keep it the open one. A
    /// yard's menu shuts: it is of the yards section.
    pub(crate) fn pick_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.shut_menu();
        self.set(
            Settings {
                section,
                ..self.settings.clone()
            },
            cx,
        );
        if section == Section::Plugins {
            self.check_plugins(cx);
        }
        if section == Section::Voice {
            self.read_inputs(cx);
        }
    }

    /// A yard is to be added, in the settings or from where there is no
    /// yard: its fields are asked for, with the focus in its name. They
    /// are empty but for the socket of a yard of this machine, where this
    /// run's stands: the path to change for another home's yard.
    pub(crate) fn add_yard(&mut self, adding: Adding, window: &mut Window, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in || self.env.yard.is_some() {
            return;
        }
        self.shut_menu();
        let (near, hosted) = (adding == Adding::Near, adding == Adding::Hosted);
        self.adding = Some(adding);
        self.yard_said = None;
        for field in [
            &self.yard_name,
            &self.socket,
            &self.address,
            &self.edge_yard,
            &self.code,
            &self.email,
            &self.password,
        ] {
            field.update(cx, |input, cx| input.set_value("", window, cx));
        }
        if near {
            let socket = self.env.socket.to_string_lossy().into_owned();
            self.socket
                .update(cx, |input, cx| input.set_value(&socket, window, cx));
        }
        // The account that is signed in to is at the one edge.
        if hosted && self.account.is_some() {
            let edge = self.means.edge.clone();
            self.address
                .update(cx, |input, cx| input.set_value(&edge, window, cx));
        }
        window.focus(&self.yard_name.focus_handle(cx), cx);
        cx.notify();
    }

    /// The ⋯ menu of the yard called `name` stands open on its card, or
    /// shuts again: one menu at a time.
    pub(crate) fn toggle_menu(&mut self, name: &str, cx: &mut Context<Self>) {
        let key = format!("yard {name}");
        match self.providers_menu.as_deref() == Some(key.as_str()) {
            true => self.providers_menu = None,
            false => self.providers_menu = Some(key),
        }
        cx.notify();
    }

    /// No menu stands open: no ⋯ menu of a yard's card or of the Agents
    /// view.
    pub(crate) fn shut_menu(&mut self) {
        self.providers_menu = None;
        self.menu_select_first = false;
    }

    /// At the start of each frame where the Voice settings stand with voice
    /// on: the Voice and Microphone kit Selects made where missing, given
    /// their choices and chosen values where changed, and any list asked
    /// open by a shot opened once drawn.
    pub(crate) fn sync_voice_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.settings_open || self.settings.section != Section::Voice || !self.settings.voice {
            return;
        }
        let voice_items: Vec<Choice> =
            std::iter::once(Choice::new("", "default", "voice pick default").note(DEFAULT_VOICE))
                .chain(VOICES.iter().map(|(name, note)| {
                    Choice::new(*name, *name, format!("voice pick {name}")).note(*note)
                }))
                .collect();
        let mic_items: Vec<Choice> = std::iter::once(
            Choice::new("", "System default", "voice microphone default")
                .note("")
                .part_selectors("voice microphone name ", "voice microphone note "),
        )
        .chain(self.voice_inputs.iter().flatten().map(|input| {
            Choice::new(
                input.id.clone(),
                input.description.clone(),
                format!("voice microphone {}", input.id),
            )
            .note(input.id.clone())
            .part_selectors(
                format!("voice microphone name {}", input.id),
                format!("voice microphone note {}", input.id),
            )
        }))
        .collect();
        let make_voice = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                searchable,
                |this, value, window, cx| {
                    this.pick_voice(&value, cx);
                    window.focus(&this.focus, cx);
                },
                window,
                cx,
            )
        };
        let make_mic = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            let picker = Picker::new(
                searchable,
                |this, value, window, cx| {
                    this.pick_voice_input(&value, cx);
                    window.focus(&this.focus, cx);
                },
                window,
                cx,
            );
            // Opened, the Microphone list reads the machine's devices again
            // so a headset plugged in since the section showed is in it.
            picker.on_open(|this, cx| this.read_inputs(cx), cx);
            picker
        };
        let voice_chosen = self.settings.voice_name.clone();
        let mic_chosen = self.settings.voice_microphone.clone();
        let mut fields = self.voice_fields.take().unwrap_or_else(|| VoiceFields {
            voice: make_voice(voice_items.len() > SEARCH_AT, window, cx),
            microphone: make_mic(mic_items.len() > SEARCH_AT, window, cx),
        });
        fields
            .voice
            .sync(voice_items, &voice_chosen, make_voice, window, cx);
        fields
            .microphone
            .sync(mic_items, &mic_chosen, make_mic, window, cx);
        #[cfg(debug_assertions)]
        match self.voice_open_asked {
            Some(VoicePick::Voice) => {
                self.voice_open_asked = None;
                fields.voice.open_later(window, cx);
            }
            Some(VoicePick::Microphone) if self.voice_inputs.is_some() => {
                self.voice_open_asked = None;
                fields.microphone.open_later(window, cx);
            }
            _ => {}
        }
        self.voice_fields = Some(fields);
    }

    /// Whether the Voice settings' voice list stands open and in view.
    #[cfg(test)]
    pub(crate) fn voice_list_open(&self, cx: &App) -> bool {
        self.settings_open
            && self.settings.section == Section::Voice
            && self.settings.voice
            && (self.voice_fields.as_ref()).is_some_and(|fields| fields.voice.is_open(cx))
    }

    /// Whether the Voice settings' microphone list stands open and in view.
    #[cfg(test)]
    pub(crate) fn voice_input_list_open(&self, cx: &App) -> bool {
        self.settings_open
            && self.settings.section == Section::Voice
            && self.settings.voice
            && (self.voice_fields.as_ref()).is_some_and(|fields| fields.microphone.is_open(cx))
    }

    /// Reads the microphones the machine lists, off the window's thread: a
    /// host can be slow to answer, and nothing the person does waits on it.
    /// The Voice section shows what was read last until this answers.
    pub(crate) fn read_inputs(&mut self, cx: &mut Context<Self>) {
        let list = self.means.inputs.clone();
        cx.spawn(async move |this, cx| {
            let inputs = cx.background_executor().spawn(async move { list() }).await;
            this.update(cx, |this, cx| {
                this.voice_inputs = Some(inputs);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The yard called `name` is to be renamed: its card's menu shuts,
    /// and its new name is typed in its card, where the menu stood,
    /// with the old one standing.
    pub(crate) fn rename_start(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in || self.env.yard.is_some() {
            return;
        }
        self.shut_menu();
        self.adding = Some(Adding::Rename(name.to_string()));
        self.yard_said = None;
        self.yard_name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        window.focus(&self.yard_name.focus_handle(cx), cx);
        cx.notify();
    }

    /// Enter in a field of a yard, and the button under them: the yard of
    /// this machine is added, the code goes to the yard at the address, or
    /// the account is signed in at the edge's origin. With no yard asked
    /// for, Enter is the first screen's, in its account's fields.
    pub(crate) fn submit_yard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.adding.clone() {
            Some(Adding::Near) => self.add_near(cx),
            Some(Adding::Far) | Some(Adding::Again(_)) => self.pair(cx),
            Some(Adding::Hosted) | Some(Adding::SignInAgain(_)) => self.sign_in(window, cx),
            Some(Adding::Rename(_)) => self.rename_yard(cx),
            None => self.submit_account(window, cx),
        }
    }

    /// Adds the yard of this machine that is typed, and opens it. What
    /// keeps it out of the list is said, and nothing changed.
    pub(crate) fn add_near(&mut self, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in {
            return;
        }
        let name = self.yard_name.read(cx).value().trim().to_string();
        let socket = self.socket.read(cx).value().to_string();
        let yard = settings::Yard::near(&name, &socket);
        cx.notify();
        match self.settings.clone().with_yard(None, yard, None) {
            Ok(settings) => {
                self.yard_said = None;
                let first = self.opens_first(cx);
                self.shut_adding(cx);
                self.set(settings.opening(&name), cx);
                self.reopen(cx);
                if first {
                    self.opened_first();
                }
            }
            Err(why) => self.yard_said = Some(why),
        }
    }

    /// Gives the yard the typed name, and keeps it: its reach and its files
    /// stay, what was written for it stays written, and where it was the
    /// open one it still is. A name another yard has is said, and nothing
    /// changed.
    pub(crate) fn rename_yard(&mut self, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in || self.env.yard.is_some() {
            return;
        }
        let Some(Adding::Rename(from)) = self.adding.clone() else {
            return;
        };
        let name = self.yard_name.read(cx).value().trim().to_string();
        cx.notify();
        let Some(mut yard) = self.settings.yard(&from).cloned() else {
            self.yard_said = Some(format!("The yard {from} is no longer one of the list."));
            return;
        };
        yard.name = name.clone();
        match self
            .settings
            .clone()
            .with_yard(Some(&from), yard, self.kept.as_deref())
        {
            Ok(settings) => {
                self.yard_said = None;
                self.shut_adding(cx);
                // What the window kept under the old name is the new
                // name's: the followed yard, which goes on as it is, the
                // drafts, the places, the kept words and files, the
                // unreached mark and the waiting notifications.
                if let Some(mut held) = self.held.remove(&from) {
                    if let Some(entry) = held.entry.as_mut() {
                        entry.name = name.clone();
                    }
                    self.held.insert(name.clone(), held);
                }
                if self.yard == from {
                    self.yard = name.clone();
                    match self.entry.as_mut() {
                        Some(entry) => entry.name = name.clone(),
                        // Opened as this yard from the start, never left:
                        // it goes on as the yard it is listed as now.
                        None => self.entry = settings.yard(&name).cloned(),
                    }
                }
                self.drafts.rename(&from, &name);
                if let Some(place) = self.places.remove(&from) {
                    self.places.insert(name.clone(), place);
                }
                if let Some(words) = self.kept_words.remove(&from) {
                    self.kept_words.insert(name.clone(), words);
                }
                if let Some(files) = self.kept_note_files.remove(&from) {
                    self.kept_note_files.insert(name.clone(), files);
                }
                if let Some(short) = self.unreached.remove(&from) {
                    self.unreached.insert(name.clone(), short);
                }
                self.burst.rename(&from, &name);
                self.set(settings, cx);
                self.reopen(cx);
                // Only the name moved, so the switch reads for the yard
                // again: the read in set() ran while the settings still
                // kept the old name.
                self.refresh_switch(cx);
            }
            Err(why) => self.yard_said = Some(why),
        }
    }

    /// The fields of a yard are no longer asked for. The window holds the
    /// keys again: a field that is not drawn would take them nowhere.
    /// Where they stood in place of a yard that is away, the line has
    /// them, as when a yard is switched to: the yard they added is opened.
    pub(crate) fn shut_adding(&mut self, cx: &mut Context<Self>) {
        self.adding = None;
        let focus = match self.settings_open {
            true => self.focus.clone(),
            false => self.line.focus_handle(cx),
        };
        let handle = self.handle;
        // Afterwards: the window is not to be had while a key or click
        // that came through it is still on its way.
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
        cx.notify();
    }

    /// Takes the yard called `name` off the list, with what the window
    /// kept for it, and says what became of its token's file and how the
    /// device is removed at the yard: taking it off here does not. Where
    /// it was the open one, the first of the list is shown.
    pub(crate) fn remove_yard(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in || self.env.yard.is_some() {
            return;
        }
        // Who the device is there is what the yard said when it was read.
        let (model, said) = match self.held.get(name) {
            _ if name == self.yard => (self.model.as_ref(), self.said.as_ref()),
            Some(held) => (held.model.as_ref(), held.said.as_ref()),
            None => (None, None),
        };
        let device = model
            .zip(said)
            .map(|(model, said)| (model.me().to_string(), said.said_by.clone()));
        let (settings, left, session) = self.settings.clone().without(name, self.kept.as_deref());
        let device = device
            .as_ref()
            .map(|(user, device)| (user.as_str(), device.as_str()));
        let mut said = left.said(name, device);
        if let Some(sessions) = session.said_session() {
            said.push(' ');
            said.push_str(&sessions);
        }
        self.forget_yard(name, settings, said, cx);
    }

    /// A yard of another account whose owner removed the account's access,
    /// which its follower found: forgotten as removing it forgets one,
    /// rather than left standing as a yard that always fails, and the yard
    /// said is the one sentence that says why. The operator already removed
    /// the device with the user, so no token sentence stands beside it.
    pub(crate) fn yard_removed(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.env.yard.is_some() {
            return;
        }
        let Some(listed) = self.settings.yard(name).cloned() else {
            return;
        };
        let Some((owner, _)) = listed.member() else {
            return;
        };
        let (settings, _, _) = self.settings.clone().without(name, self.kept.as_deref());
        self.forget_yard(
            name,
            settings,
            format!("{owner} removed your access to {name}."),
            cx,
        );
    }

    /// Forgets the yard called `name` for the settings `settings` already
    /// without it, saying `said`: what removing and a removal share. Where
    /// it was the open one another is shown.
    fn forget_yard(
        &mut self,
        name: &str,
        settings: Settings,
        said: String,
        cx: &mut Context<Self>,
    ) {
        self.shut_menu();
        self.yard_said = Some(said);
        if matches!(&self.adding, Some(Adding::Again(at) | Adding::SignInAgain(at) | Adding::Rename(at)) if at == name)
        {
            self.shut_adding(cx);
        }
        self.set(settings, cx);
        // It is followed no longer, and where it was the open one another
        // is shown.
        self.reopen(cx);
        // The last yard removed leaves this machine's, which may be the
        // one that was to go: then it is still there, with what is its.
        if self.settings.yard(name).is_none() {
            for id in self.drafts.forget(name) {
                self.thumbs.remove(&id);
            }
            self.kept_words.remove(name);
            self.kept_note_files.remove(name);
            self.burst.forget(name);
            self.unreached.remove(name);
            self.places.remove(name);
        }
        cx.notify();
    }

    /// The settings' sheet, over whatever stood open: this window, how
    /// it looks, what the system tells of, the yards it shows, how this
    /// yard's agents work with the operator, and the addresses a note's
    /// pages go through, each with its controls, with its own sections
    /// down the left side and the file they are kept in as a footer.
    /// It stands at the rail's edge with no list beside it, so where the
    /// content reaches up into the title bar (`top` pixels) it starts under
    /// an empty band, as the list's head is one: the rail's line runs on
    /// along its foot, and the sheet's own lines down its sides begin under
    /// it, clear of the traffic lights.
    pub(crate) fn talk_settings(
        &self,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let head = div()
            .p_3()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Settings"))
            .child(
                Button::new("settings back")
                    .outline()
                    .label("back (esc)")
                    .debug_selector(|| "settings back".to_string())
                    .flex_none()
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_settings(window, cx))),
            );
        // What a setting is called, over its buttons and the keys for it.
        let setting = |name: String, keys: String| setting_head(name, keys, palette);
        let text = self.settings.text;
        let size = setting(
            "text size".to_string(),
            format!("{SECONDARY}+= larger · {SECONDARY}+- smaller · {SECONDARY}+0 the usual size"),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    Button::new("text smaller")
                        .outline()
                        .label("smaller")
                        .debug_selector(|| "text smaller".to_string())
                        .disabled(text == settings::TEXT_MIN)
                        .on_click(cx.listener(|this, _, _, cx| this.resize(-1, cx))),
                )
                .child(div().debug_selector(|| "text size".to_string()).child(
                    if text == settings::TEXT {
                        format!("{text} px, the usual size")
                    } else {
                        format!("{text} px")
                    },
                ))
                .child(
                    Button::new("text larger")
                        .outline()
                        .label("larger")
                        .debug_selector(|| "text larger".to_string())
                        .disabled(text == settings::TEXT_MAX)
                        .on_click(cx.listener(|this, _, _, cx| this.resize(1, cx))),
                )
                .child(
                    Button::new("text usual")
                        .outline()
                        .label("the usual size")
                        .debug_selector(|| "text usual".to_string())
                        .disabled(text == settings::TEXT)
                        .on_click(cx.listener(|this, _, _, cx| this.usual_size(cx))),
                ),
        );
        let picked = self.settings.look;
        let look = setting(
            "light or dark".to_string(),
            format!("{SECONDARY}+shift+l the next of auto, light, dark · auto is the desktop's"),
        )
        .child(
            div()
                .flex()
                .child(ButtonGroup::new("look").outline().small().children(
                    Look::ALL.into_iter().map(|look| {
                        Button::new(SharedString::from(format!("look {}", look.name())))
                            .label(look.name())
                            .selected(look == picked)
                            .tab_stop(false)
                            .debug_selector(move || format!("look {}", look.name()))
                            .on_click(cx.listener(move |this, _, _, cx| this.look(look, cx)))
                    }),
                )),
        );
        let yard = self.talk_yards(setting, palette, cx);
        let voice = self.voice_setting(setting, palette, cx);
        // What the system tells of: nothing, or the kinds that are chosen,
        // each with its sound beside it, and what the system said if it does
        // not let footplate notify.
        let notify = self.settings.notifications;
        let mut notifications =
            setting(
                "notifications".to_string(),
                "Notify me about things I can't see right now.".to_string(),
            )
            .child(div().flex().child(
                ButtonGroup::new("notify").outline().small().children(
                    [("off", false), ("on", true)].map(|(name, on)| {
                        Button::new(SharedString::from(format!("notify {name}")))
                            .label(name)
                            .selected(on == notify.on)
                            .tab_stop(false)
                            .debug_selector(move || format!("notify {name}"))
                            .on_click(cx.listener(move |this, _, _, cx| this.notify_on(on, cx)))
                    }),
                ),
            ));
        if notify.on {
            notifications = notifications.child(
                div().flex().flex_col().gap_2().children(
                    [
                        ("mail", Kind::Mail),
                        ("decisions", Kind::Decision),
                        ("the yard's notices", Kind::Notice),
                    ]
                    .map(|(name, kind)| {
                        let told = Checkbox::new(SharedString::from(format!("notify {name}")))
                            .label(name)
                            .checked(notify.chosen(kind))
                            .tab_stop(false)
                            .debug_selector(move || format!("notify {name}"))
                            .on_click(
                                cx.listener(move |this, _: &bool, _, cx| this.notify_of(kind, cx)),
                            );
                        let sound = Checkbox::new(SharedString::from(format!("sound {name}")))
                            .label("sound")
                            .accessibility_label(format!("sound for {name}"))
                            .checked(notify.sounds(kind))
                            .tab_stop(false)
                            .debug_selector(move || format!("sound {name}"))
                            .on_click(cx.listener(move |this, _: &bool, _, cx| {
                                this.notify_sound(kind, cx)
                            }));
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(div().w(rems(NOTIFY_KIND)).child(told))
                            .children(notify.chosen(kind).then_some(sound))
                    }),
                ),
            );
            if let Some(Permission::Refused(why)) = &self.permission {
                notifications = notifications.child(
                    div()
                        .debug_selector(|| "notify said".to_string())
                        .text_sm()
                        .text_color(palette.warn)
                        .child(why.clone()),
                );
            }
        }
        // The item is in a Mac's menu bar and in a Linux desktop's tray.
        // Closing hides on a Mac alone: elsewhere it quits either way.
        let menu_bar = {
            setting(
                "menu bar or tray item".to_string(),
                match cfg!(target_os = "macos") {
                    true => format!(
                        "while it is on, closing the window hides footplate, which goes on following its yards: its item in the menu bar says what waits and shows it again, as a click on its icon in the dock does, {SECONDARY}+q quits · off, there is no item and closing quits"
                    ),
                    false => "while it is on, footplate has an item in the desktop's tray, where a bar or a panel draws one: its icon says how many things wait, a click on it shows the window, and its menu lists the yards · off, there is no item".to_string(),
                },
            )
            .child(
                div().flex().child(
                    ButtonGroup::new("menu bar").outline().small().children(
                        [("off", false), ("on", true)].map(|(name, on)| {
                            Button::new(SharedString::from(format!("menu bar {name}")))
                                .label(name)
                                .selected(on == self.settings.menu_bar)
                                .tab_stop(false)
                                .debug_selector(move || format!("menu bar {name}"))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.menu_bar_on(on, cx)),
                                )
                        }),
                    ),
                ),
            )
        };
        // The item's mark, beside its switch: white, black, or as the
        // system draws it.
        let picked = self.settings.tray;
        let mark = setting(
            "tray mark".to_string(),
            "Auto matches the menu bar (Mac) or uses black (Linux tray).".to_string(),
        )
        .child(
            div()
                .flex()
                .child(ButtonGroup::new("tray").outline().small().children(
                    Look::ALL.into_iter().map(|mark| {
                        Button::new(SharedString::from(format!("tray {}", mark.name())))
                            .label(mark.name())
                            .selected(mark == picked)
                            .tab_stop(false)
                            .debug_selector(move || format!("tray {}", mark.name()))
                            .on_click(cx.listener(move |this, _, _, cx| this.tray_mark(mark, cx)))
                    }),
                )),
        );
        // The About card's second door: the application's menu has the
        // first, where a desktop shows one, and a Linux desktop shows none.
        let about = setting(
            "about footplate".to_string(),
            "which footplate this is, and which yardr is on this machine".to_string(),
        )
        .child(
            div().flex().child(
                Button::new("about show")
                    .outline()
                    .label("show")
                    .debug_selector(|| "about show".to_string())
                    .on_click(cx.listener(|this, _, window, cx| this.show_about(window, cx))),
            ),
        );
        // The sheet's own sections down the left side, as chat's rows are:
        // the open one stands out, and a click shows that section alone.
        let open = self.settings.section;
        let newer = self.update_told().is_some();
        let mut list = div()
            .id("settings sections")
            .flex_none()
            .w(rems(9.))
            .h_full()
            .overflow_y_scroll()
            .bg(palette.side)
            .border_r_1()
            .border_color(palette.line)
            .py_2();
        for section in Section::ALL {
            let at = format!("settings section {}", section.name());
            list = list.child(
                div()
                    .id(SharedString::from(at.clone()))
                    .debug_selector(move || at.clone())
                    .mx_1()
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .when(section == open, |el| el.bg(palette.open))
                    .when(section != open, |el| {
                        el.hover(|style| style.bg(palette.hover))
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section.title())
                    .children(
                        (section == Section::Updates && newer)
                            .then(|| rail_dot("settings section updates dot", palette)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_section(section, cx))),
            );
        }
        // The file they are kept in, as the footer's line, with what
        // opens its folder: no longer the head's subtitle.
        let saved = match &self.kept {
            Some(file) => format!("Saved to {}", file.display()),
            None => "Not kept: there is no home directory to keep them in.".to_string(),
        };
        let reveal = self
            .kept
            .as_ref()
            .and_then(|file| file.parent())
            .map(dir_url);
        let foot = div()
            .px_4()
            .py_2()
            .border_t_1()
            .border_color(palette.line)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            // Resolve the available footer width before
                            // measuring the path, so truncate() can draw
                            // its ellipsis.
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .debug_selector(|| "settings saved".to_string())
                            .text_sm()
                            .text_color(palette.faint)
                            .child(saved),
                    )
                    .children(reveal.map(|url| {
                        let open = self.means.open.clone();
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_sm().text_color(palette.faint).child("·"))
                            .child(
                                kit_link("settings reveal".to_string(), "reveal")
                                    .on_click(move |_, _, cx| (open)(&url, cx)),
                            )
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .gap_1()
                    .text_sm()
                    .text_color(palette.faint)
                    .child(format!("{SECONDARY}+, or esc goes back"))
                    .child("·")
                    .child(keys_hint("keys hint settings", cx)),
            );
        // The sheet stands centred in the window, over whatever stood
        // open: its own sections, not the timetable's rows beside them.
        let sheet = div()
            .debug_selector(|| "settings sheet".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .px(rems(PAGE_GUTTER))
            .justify_center()
            .bg(palette.side)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .max_w(px(READING_WIDTH))
                    .flex()
                    .flex_col()
                    .bg(palette.ground)
                    .border_l_1()
                    .border_r_1()
                    .border_color(palette.line)
                    .children(self.reconnect_strip(palette))
                    .child(head)
                    .child(
                        div().flex().flex_1().min_h_0().child(list).child(
                            div()
                                .id("settings pane")
                                .flex_1()
                                .min_h_0()
                                .min_w_0()
                                .overflow_y_scroll()
                                .p_4()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .children(match open {
                                    // Windows draws no such item: its controls are
                                    // left out there, as they would do nothing.
                                    Section::ThisWindow if cfg!(windows) => vec![size, about],
                                    Section::ThisWindow => vec![size, menu_bar, mark, about],
                                    Section::Appearance => vec![look],
                                    Section::Notifications => vec![notifications],
                                    Section::Yards => vec![yard],
                                    Section::Voice => vec![voice],
                                    Section::Plugins => self.plugin_settings(palette, cx),
                                    Section::Updates => self.updates_settings(palette, cx),
                                }),
                        ),
                    )
                    .when_some(self.unkept.clone(), |el, why| {
                        el.child(
                            div()
                                .px_4()
                                .py_1()
                                .text_sm()
                                .text_color(palette.warn)
                                .child(format!("! not kept: {why}")),
                        )
                    })
                    .child(foot),
            );
        match top > 0. {
            false => sheet.into_any_element(),
            true => div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .bg(palette.side)
                .child(band(top, palette).debug_selector(|| "settings band".to_string()))
                .child(sheet.min_h_0())
                .into_any_element(),
        }
    }

    /// Another name for the yard of this card, typed in it: the form
    /// stands where its ⋯ menu renamed it, with the old name standing,
    /// what came of the last try under the button, and the help under
    /// that.
    pub(crate) fn rename_asked(
        &self,
        name: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let busy = self.pairing || self.signing_in;
        let mut asked = vec![
            div()
                .debug_selector(|| "yard rename for".to_string())
                .child(format!("another name for {name}"))
                .into_any_element(),
            yard_field("name", &self.yard_name).into_any_element(),
            yard_submit("rename (enter)", "yard rename save", busy, palette, cx).into_any_element(),
        ];
        if let Some(said) = &self.yard_said {
            asked.push(
                div()
                    .debug_selector(|| "yard said".to_string())
                    .child(said.clone())
                    .into_any_element(),
            );
        }
        asked.push(
            yard_help(
                "Its reach and its files stay, and what was written for it stays written. No two yards share a name."
                    .to_string(),
                palette,
            )
            .into_any_element(),
        );
        asked
    }

    /// Talking with the yard by voice in the settings: the switch,
    /// which is the opt-in, the masked field the OpenAI key is typed
    /// in, which voice speaks, which microphone hears, how long a session
    /// may stand quiet, and the plain line of what a voice session sends. The
    /// section says `voice is on` while it is on; the switch alone
    /// sends nothing, opens no connection and reads no key.
    pub(crate) fn voice_setting(
        &self,
        setting: impl Fn(String, String) -> Div,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let on = self.settings.voice;
        let mut section =
            setting(
                "voice".to_string(),
                "Talk with the yard by voice, in the open conversation".to_string(),
            )
            .child(div().flex().child(
                ButtonGroup::new("voice").outline().small().children(
                    [("off", false), ("on", true)].map(|(name, voiced)| {
                        Button::new(SharedString::from(format!("voice {name}")))
                            .label(name)
                            .selected(voiced == on)
                            .tab_stop(false)
                            .debug_selector(move || format!("voice {name}"))
                            .on_click(cx.listener(move |this, _, _, cx| this.voice_on(voiced, cx)))
                    }),
                ),
            ));
        if on {
            section = section.child(
                div()
                    .debug_selector(|| "voice state".to_string())
                    .child("voice is on"),
            );
        }
        // What the head says where a session could not be made stands here
        // too, in the words of whoever refused it and never parsed: the
        // keeper's where no key is kept, OpenAI's where it refuses the key,
        // the devices' where the system said no to the microphone, with
        // where that is changed.
        section = section
            .children(self.voice_refusal_line("voice refused", palette))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(voice_label("key"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_w(rems(28.))
                            .debug_selector(|| "voice key".to_string())
                            .child(kit_input(&self.voice_key)),
                    ),
            )
            .child(
                div().flex().flex_wrap().items_center().gap_2().child(
                    Button::new("voice save")
                        .outline()
                        .label("save (enter)")
                        .debug_selector(|| "voice save".to_string())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.submit_voice_key(window, cx)),
                        ),
                ),
            );
        if let Some(said) = &self.voice_said {
            section = section.child(
                div()
                    .debug_selector(|| "voice said".to_string())
                    .child(said.clone()),
            );
        }
        // Which voice speaks, and the one thing to know of the choice: the
        // provider fixes a session's voice when it starts. It stands before
        // the idle limit, so that its list opens with room under it.
        section = section.child(self.voice_picker()).child(
            div()
                .debug_selector(|| "voice pick line".to_string())
                .text_sm()
                .text_color(palette.faint)
                .child("heard from the next session on, since OpenAI sets a session's voice when it starts"),
        );
        // Which microphone hears, and the same thing to know: the devices
        // open as a session starts.
        section = section.child(self.voice_input_picker()).child(
            div()
                .debug_selector(|| "voice microphone line".to_string())
                .text_sm()
                .text_color(palette.faint)
                .child("used from the next session on, since a session opens its microphone as it starts"),
        );
        // How long a session may stand with nobody speaking: Live bills by
        // the second, so a forgotten one ends itself.
        let idle = self.settings.voice_idle;
        section = section
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(voice_label("ends after"))
                    .child(
                        div().flex().child(
                            ButtonGroup::new("voice idle").outline().small().children(
                                [2u8, 5, 10, 30].map(|minutes| {
                                    Button::new(SharedString::from(format!("voice idle {minutes}")))
                                        .label(format!("{minutes} min"))
                                        .selected(minutes == idle)
                                        .tab_stop(false)
                                        .debug_selector(move || format!("voice idle {minutes}"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.voice_idle(minutes, cx)
                                        }))
                                }),
                            ),
                        ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "voice idle line".to_string())
                    .text_sm()
                    .text_color(palette.faint)
                    .child("with nobody speaking and nothing waited for, since OpenAI bills a session by the second"),
            );
        section.child(
            div()
                .debug_selector(|| "voice plain".to_string())
                .pr_4()
                .text_sm()
                .text_color(palette.faint)
                .child(VOICE_PLAIN),
        )
    }

    /// The voice that speaks, as the kit's Select: `default` (the provider's
    /// own, kept out of the settings file) and the voices OpenAI offers
    /// ([`VOICES`]), each with its quiet note at the right of its row. A name
    /// the list does not have, from a hand-edited file, stands in the field
    /// as its placeholder so it is seen and not hidden behind `default`.
    pub(crate) fn voice_picker(&self) -> Div {
        let chosen = self.settings.voice_name.as_str();
        let placeholder = match chosen.is_empty() {
            true => "default".to_string(),
            false => chosen.to_string(),
        };
        let picker = div()
            .flex_1()
            .min_w_0()
            .max_w(rems(22.))
            .debug_selector(|| "voice pick".to_string())
            .when_some(self.voice_fields.as_ref(), |el, fields| {
                el.child(kit_select(&fields.voice).placeholder(placeholder))
            });
        div()
            .flex()
            .items_start()
            .gap_2()
            .child(voice_label("voice").min_h(px(32.)).flex().items_center())
            .child(picker)
    }

    /// The microphone a voice session hears through, as the kit's Select:
    /// `System default` and each microphone the machine lists
    /// ([`Footplate::read_inputs`]) by what it is called, with the host's id
    /// quiet at the right of its row; gpui's `truncate()` ends either in an
    /// ellipsis where the row narrows. `System default` keeps the choice out
    /// of the settings file; a kept microphone the machine no longer lists
    /// stands in the field via its placeholder.
    pub(crate) fn voice_input_picker(&self) -> Div {
        let placeholder = self.voice_microphone_shown();
        let picker = div()
            .flex_1()
            .min_w_0()
            .max_w(rems(28.))
            .debug_selector(|| "voice microphone".to_string())
            .when_some(self.voice_fields.as_ref(), |el, fields| {
                el.child(kit_select(&fields.microphone).placeholder(placeholder))
            });
        div()
            .flex()
            .items_start()
            .gap_2()
            .child(
                voice_label("microphone")
                    .min_h(px(32.))
                    .flex()
                    .items_center(),
            )
            .child(picker)
    }

    /// What the microphone's field says: `System default` while none is
    /// chosen, else the chosen one by what it is called. One the list lacks
    /// (unplugged since it was chosen) stands by its id as the file keeps it,
    /// so that it is seen and not hidden behind `System default`, with the
    /// words that it was not found: a session opens the system's default
    /// meanwhile. Before the list is read it is the id alone.
    pub(crate) fn voice_microphone_shown(&self) -> String {
        let kept = self.settings.voice_microphone.as_str();
        if kept.is_empty() {
            return "System default".to_string();
        }
        match self.voice_inputs.as_deref() {
            Some(listed) => match listed.iter().find(|input| input.id == kept) {
                Some(input) => input.description.clone(),
                None => format!("{kept} (not found)"),
            },
            None => kept.to_string(),
        }
    }

    /// The question before stopping: the agents in the middle of
    /// something by name, the idle ones as a count, and that their work
    /// stays in worktrees. Nothing is stopped until "Stop them".
    pub(crate) fn stop_question(
        &self,
        down: &setup::Down,
        _palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let named = down.named();
        let idle = match (named.is_empty(), down.idle) {
            (true, 0) => "No agent runs.".to_string(),
            (true, 1) => "1 idle agent.".to_string(),
            (true, idle) => format!("{idle} idle agents."),
            (false, 0) => String::new(),
            (false, 1) => "1 more is idle.".to_string(),
            (false, idle) => format!("{idle} more are idle."),
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_8()
            .child(
                div()
                    .max_w(rems(32.5))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "stop question".to_string())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Stop the yard?"),
                    )
                    .children((!named.is_empty()).then(|| {
                        div()
                            .debug_selector(|| "stop working".to_string())
                            .child("These agents are in the middle of something:")
                    }))
                    .children(named.iter().map(|agent| div().ml_4().child(agent.said())))
                    .children((!idle.is_empty()).then(|| {
                        div()
                            .debug_selector(|| "stop idle".to_string())
                            .child(idle)
                    }))
                    .child(
                        div()
                            .debug_selector(|| "stop worktrees".to_string())
                            .child(
                                "What they have not committed stays in their worktrees; the turn they are in is lost.",
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("stop them").outline().label("Stop them")
                                    .debug_selector(|| "stop them".to_string())
                                    .on_click(cx.listener(|this, _, _, cx| this.stop_confirmed(cx))),
                            )
                            .child(
                                Button::new("leave running").outline().label("Leave running")
                                    .debug_selector(|| "leave running".to_string())
                                    .on_click(cx.listener(|this, _, _, cx| this.stop_left(cx))),
                            ),
                    ),
            )
    }

    /// The cheatsheet of the open view's keys, over the window: every
    /// key the view answers to, each with what it does. A click
    /// outside it shuts it, as esc and `?` again do.
    pub(crate) fn keys_layer(
        &self,
        view: KeysView,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut list = div().flex().flex_col().gap_1();
        let mut keys = keys_for(view, self.drawer.is_some());
        if self.editable_bead().is_some() {
            keys.push(("alt+e".into(), "edit the expanded bead’s text".into()));
        }
        if matches!(view, KeysView::Timetable) {
            self.depot_hints(&mut keys);
        }
        if matches!(view, KeysView::Conversation | KeysView::Build) && !self.inline_cards.is_empty()
        {
            keys.splice(0..0, super::keys::inline_keys());
        }
        if self.run_shown().is_some() {
            keys.extend(super::keys::run_keys());
        }
        for (key, does) in keys {
            list = list.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .debug_selector({
                        let key = key.clone();
                        move || format!("keys row {key}")
                    })
                    .child(
                        div()
                            .w(rems(13.))
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(key),
                    )
                    .child(div().flex_1().min_w_0().child(does)),
            );
        }
        div()
            .id("keys overlay")
            .debug_selector(|| "keys".to_string())
            // A click outside the card shuts it and is no click on what
            // stands under it.
            .block_mouse_except_scroll()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .right(px(0.))
            .bottom(px(0.))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_keys(cx)))
            .child(
                div()
                    .id("keys card")
                    .debug_selector(|| "keys card".to_string())
                    .max_w(rems(38.))
                    .max_h(relative(0.9))
                    .overflow_y_scroll()
                    .rounded_lg()
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.side)
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("keys · {}", view.name())),
                    )
                    .child(list)
                    .child(
                        div()
                            .text_sm()
                            .text_color(palette.faint)
                            .child("esc closes"),
                    ),
            )
            .child(
                Button::new("keys close")
                    .ghost()
                    .small()
                    .label("×")
                    .debug_selector(|| "keys close".to_string())
                    .absolute()
                    .top(rems(0.75))
                    .right(rems(1.))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_keys(cx))),
            )
    }

    /// The About card as the kit's Dialog: which footplate this is, and which
    /// yardr is on this machine, with its version and path, beside the icon. A
    /// click outside it shuts it, as esc and its button do.
    pub(crate) fn about_dialog(
        &self,
        dialog: Dialog,
        about: &About,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
    ) -> Dialog {
        // The yardr's line is the colour of what it says: the program's own
        // words are text, there being none is quiet, and its not saying
        // warns.
        let seen_color = match &about.seen {
            Some(Seen::Says { .. }) => palette.text,
            Some(Seen::Silent { .. }) => palette.warn,
            Some(Seen::Nothing) | None => palette.faint,
        };
        let row = |name: &'static str, selector: &'static str, words: AnyElement, color: Rgba| {
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(
                    div()
                        .w(rems(5.))
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .child(
                    div()
                        .debug_selector(move || selector.to_string())
                        .flex_1()
                        .min_w_0()
                        .text_color(color)
                        .child(words),
                )
        };
        let icon = self.icon.clone();
        let seen = about.seen.clone();
        let focus = about.focus.clone();
        let close_weak = weak.clone();
        let button_weak = weak;
        dialog
            .w(rems(28.).to_pixels(window.rem_size()))
            .close_button(false)
            .overlay_closable(true)
            .keyboard(true)
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                let _ = close_weak.update(cx, |this, cx| this.shut_about(window, cx));
            })
            .content(move |content, _, _| {
                content.child(
                    div()
                        .debug_selector(|| "about card".to_string())
                        .track_focus(&focus)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(img(icon.clone()).size(rems(4.5)).flex_none())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("About footplate"),
                                )
                                .child(row(
                                    "footplate",
                                    "about footplate",
                                    footplate_words().into_any_element(),
                                    palette.text,
                                ))
                                // Windows has no yardr of its own, so "not
                                // installed" would promise one.
                                .when(!cfg!(windows), |lines| {
                                    let words = yardr_words(seen.as_ref());
                                    lines.child(row(
                                        "yardr",
                                        "about yardr",
                                        match seen {
                                            Some(_) => words.into_any_element(),
                                            None => turning(words).into_any_element(),
                                        },
                                        seen_color,
                                    ))
                                })
                                .when_some(yardr_place(seen.as_ref()), |lines, place| {
                                    lines.child(row(
                                        "path",
                                        "about yardr path",
                                        place.into_any_element(),
                                        palette.faint,
                                    ))
                                }),
                        ),
                )
            })
            .footer(
                DialogFooter::new().child(
                    Button::new("about close")
                        .outline()
                        .label("close (esc)")
                        .debug_selector(|| "about close".to_string())
                        .on_click(move |_, window, cx| {
                            let _ = button_weak.update(cx, |this, cx| this.shut_about(window, cx));
                        }),
                ),
            )
    }

    /// Opens the away screen's details, or shuts them again.
    pub(crate) fn toggle_away_details(&mut self, cx: &mut Context<Self>) {
        self.away_details = !self.away_details;
        cx.notify();
    }

    /// The top strip of the window, where the content reaches up into the
    /// title bar, as on a Mac: a press that drags there moves the window,
    /// and a double-click does what the system's setting gives a title bar,
    /// as the bar the content has taken the place of did. The press goes to
    /// what is under it as ever, and only a drag moves the window, so a
    /// control in the strip is still a click. Where the window has no such
    /// title bar, or is in full screen, the root is as it was.
    pub(crate) fn title_strip(&self, root: Div, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(strip) = self
            .means
            .titlebar
            .clone()
            .filter(|_| !window.is_fullscreen())
        else {
            return root;
        };
        let (pressed, dragged) = (strip.clone(), strip);
        root.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                match this.title_press.down(event.position, event.click_count) {
                    Gesture::Nothing => {}
                    gesture => pressed(gesture, window, cx),
                }
            }),
        )
        .on_mouse_move(
            cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                match this.title_press.moved(event.position, event.dragging()) {
                    Gesture::Nothing => {}
                    gesture => dragged(gesture, window, cx),
                }
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, _| this.title_press.up()),
        )
    }

    /// Whether the rail's tile of `m` is lit: it is the mode the window
    /// shows, of a yard whose rows are there. The Agents view stands where
    /// the modes' panes do and is no mode's: while it shows no tile is lit,
    /// and the yard's chip has its ring.
    pub(crate) fn tile_lit(&self, m: Mode) -> bool {
        self.model.is_some() && View::Mode(m) == self.rail_view() && !self.agents_shown()
    }

    /// The rail on the window's far left: the open yard's chip on top, then
    /// a tile for each place of the window ([`Footplate::rail_tile`]):
    /// Search, Work, the three modes, Pages and the views the yard's plugins
    /// add, which scroll where the window is too low for them, and at the
    /// foot Feedback, where it is offered, over the settings' gear, which do
    /// not. Where the content reaches up into the title bar it starts with
    /// the band, `top` pixels of nothing for the traffic lights to stand
    /// over, with its hairline at the foot; the rail's own line down its
    /// right edge starts under the band, where the last light would
    /// otherwise stand on it. Each mode's tile carries what waits in it as a
    /// count, and in words in its tooltip: the unread mail, the open asks,
    /// the person's beads added or closed since they last had Lines open.
    /// While the yard is away the tiles that need it stand dimmed and inert,
    /// and the chip and the foot stay alive, because leaving is their job.
    /// In a window too low for them, `height` pixels, all of it stands
    /// tighter ([`rail_tight`]).
    pub(crate) fn rail(
        &self,
        palette: Palette,
        top: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let banded = top > 0.;
        // Search, Work and Pages, beside the views.
        let tiles = self.plugin_rail().len() + 3;
        let tight = rail_tight(height, top, tiles, self.means.feedback.is_some());
        let rail = div()
            .debug_selector(|| "rail".to_string())
            .w(px(RAIL))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .bg(palette.side)
            .when(!banded, |rail| {
                rail.pt_2().border_r_1().border_color(palette.line)
            })
            // The band is in pixels, as the title bar is: it keeps its
            // height whatever the text, and the chip's margin under it
            // goes with the text, as the padding it stands in for did.
            // The right line is its own element, from the band's foot down,
            // since a border would run up through the band.
            .when(banded, |rail| {
                rail.relative()
                    .child(band(top, palette).debug_selector(|| "rail band".to_string()))
                    .child(
                        div()
                            .debug_selector(|| "rail rule".to_string())
                            .absolute()
                            .top(px(top))
                            .bottom_0()
                            .right_0()
                            .w(px(1.))
                            .bg(palette.line),
                    )
            });
        rail.child(self.yard_chip(palette, cx).when(banded, |chip| chip.mt_2()))
            .child(self.rail_tiles(tight, palette, cx))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_center()
                    .pt(px(if tight { 4. } else { 8. }))
                    .pb(px(if tight { 8. } else { 12. }))
                    .children(
                        self.means
                            .feedback
                            .is_some()
                            .then(|| self.feedback_tile(palette, cx)),
                    )
                    .child(self.settings_gear(palette, cx)),
            )
    }

    /// The open yard's chip: its first two letters on its colour, so the
    /// yard picks and approvals count in is unmistakable. A click opens the
    /// yard's menu ([`Footplate::switcher`]), whichever way the window came
    /// by its yard. It carries the green dot of a yard of this machine that
    /// runs at its lower right, and one in the accent at its upper right
    /// where a provider needs the person; and a ring while the menu or the
    /// yard's Config stands, since no tile is lit then.
    fn yard_chip(&self, palette: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let letters: String = self.yard.chars().take(2).collect();
        let running = self.running_on_rail();
        let needing = self.agents_needing();
        let open = self.switching.is_some() || self.agents_shown();
        let shown = self
            .settings
            .yard(&self.yard)
            .map(|yard| yard.title())
            .unwrap_or_else(|| self.yard.clone());
        let mut tip = vec![shown];
        if running {
            tip.push("Yard running".to_string());
        }
        // The one yard the environment names has no other to switch to.
        if self.env.yard.is_none() {
            tip.push(format!("Switch yards ({SECONDARY}+y)"));
        }
        if marked(self.down.is_none(), needing) {
            tip.push(agents::tip(self.down.is_none(), needing));
        }
        let tip = SharedString::from(tip.join(" · "));
        div()
            .id("yard chip")
            .debug_selector(|| "yard chip".to_string())
            .role(Role::Button)
            .aria_label(tip.clone())
            .flex_none()
            .size(px(40.))
            .rounded(px(RADIUS_CONTROL))
            .bg(yard_color(&self.yard, palette.dark))
            .text_color(yard_ink(&self.yard, palette.dark))
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| this.toggle_switcher(window, cx)))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .relative()
            .child(letters)
            // The ring stands two pixels off the chip, and the dots over it.
            .when(open, |chip| {
                chip.child(
                    div()
                        .debug_selector(|| "yard chip open".to_string())
                        .absolute()
                        .inset(px(-3.5))
                        .rounded(px(RADIUS_CONTROL + 3.5))
                        .border(px(1.5))
                        .border_color(palette.faint),
                )
            })
            .when(running, |chip| {
                chip.child(
                    ringed_dot("yard running", palette.ok, palette)
                        .bottom(px(-5.))
                        .right(px(-5.)),
                )
            })
            .when(marked(self.down.is_none(), needing), |chip| {
                chip.child(
                    ringed_dot("yard chip dot", palette.accent, palette)
                        .top(px(-5.))
                        .right(px(-5.)),
                )
            })
    }

    /// The rail's tiles, top to bottom, in a scroll of their own.
    fn rail_tiles(&self, tight: bool, palette: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        // The modes, Search and Pages answer where a yard's rows are there.
        let live = self.model.is_some();
        let away = |tip: String| rail_tip(tip, live);
        // What waits in the open yard, for the tiles' counts. A
        // reconnecting yard keeps its model for its rows, but it is away
        // and has nothing current to show.
        let counts = rail_counts(
            self.model.as_ref(),
            self.down.is_some() && !self.answers_under_adding(),
        );
        let home = self.home_open && !self.sheet_open();
        let mut tiles = vec![
            self.rail_tile(
                Tile {
                    name: "search tile".to_string(),
                    label: "Search".into(),
                    tip: away(format!("Search ({SECONDARY}+k)")),
                    open: false,
                    live,
                    count: None,
                    tight,
                },
                |color| search_glyph(color).into_any_element(),
                |this, window, cx| this.toggle_search(window, cx),
                palette,
                cx,
            ),
            self.rail_tile(
                Tile {
                    name: "rail home".to_string(),
                    label: "Work".into(),
                    tip: "Work".to_string(),
                    open: home,
                    live: true,
                    count: None,
                    tight,
                },
                |color| work_glyph(color).into_any_element(),
                |this, window, cx| {
                    if this.inspector.line_return.is_some() {
                        this.return_to_line(window, cx);
                    }
                    this.shut_sheets(cx);
                    this.drawer = None;
                    this.bead_full = false;
                    this.depot_panel = None;
                    this.home_open = true;
                    cx.notify();
                },
                palette,
                cx,
            ),
        ];
        // The modes come first of the views, and the plugins' after them:
        // Pages stands between the two.
        let modes = tiles.len() + Mode::ALL.len();
        for view in self.plugin_rail() {
            // The count's words stand in the tooltip. A tile may have its
            // words and no count: the beads to move stand in Decide's
            // tooltip and call the person with no number.
            let said = match view {
                View::Mode(mode) => counts.and_then(|counts| counts.rail(mode)),
                View::Plugin(_) => None,
            };
            let mut tip = away(format!("{} ({SECONDARY}+[ or {SECONDARY}+])", view.label()));
            if let Some((_, words)) = said.as_ref() {
                tip = format!("{tip} — {words}");
            }
            // Mail and decisions wait on the person reading, so theirs read
            // in the accent, as the jump button's count does; changed beads
            // ask nothing of them, so Lines' stays muted, as the yard row's.
            let calls = view != View::Mode(Mode::Timetable);
            let tile = Tile {
                name: format!("rail {}", view.name()),
                label: view.label().to_owned().into(),
                tip,
                open: !home
                    && match view {
                        View::Mode(mode) => self.tile_lit(mode),
                        View::Plugin(_) => live && self.rail_view() == view && !self.sheet_open(),
                    },
                live,
                count: said
                    .and_then(|(label, _)| label)
                    .map(|label| rail_count(view.name(), label, calls, palette)),
                tight,
            };
            let icon = view.clone();
            tiles.push(self.rail_tile(
                tile,
                move |color| match icon {
                    View::Mode(Mode::Chat) => chat_glyph(color).into_any_element(),
                    View::Mode(Mode::Decisions) => semaphore_glyph(color).into_any_element(),
                    View::Mode(Mode::Timetable) => track_glyph(color).into_any_element(),
                    View::Plugin(ref p) if p.icon == "cabin" => {
                        signalbox_glyph(color).into_any_element()
                    }
                    View::Plugin(_) => track_glyph(color).into_any_element(),
                },
                move |this, window, cx| {
                    if this.home_open {
                        this.drawer = None;
                        this.bead_full = false;
                    }
                    this.home_open = false;
                    this.show_view(view.clone(), window, cx);
                    cx.notify()
                },
                palette,
                cx,
            ));
        }
        tiles.insert(
            modes.min(tiles.len()),
            self.rail_tile(
                Tile {
                    name: "pages tile".to_string(),
                    label: "Pages".into(),
                    tip: away(format!("Pages ({SECONDARY}+shift+p)")),
                    open: self.pages_shown(),
                    live,
                    count: None,
                    tight,
                },
                |color| page_glyph(color).into_any_element(),
                |this, window, cx| this.toggle_pages(window, cx),
                palette,
                cx,
            ),
        );
        div()
            .id("rail modes")
            .debug_selector(|| "rail modes".to_string())
            .flex_1()
            .min_h_0()
            .w_full()
            .pt(px(if tight { 6. } else { 8. }))
            .pb(px(if tight { 2. } else { 8. }))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(if tight { 2. } else { 4. }))
            .overflow_y_scroll()
            .children(tiles)
    }

    /// A place of the rail: its icon with its label under it, 52 pixels
    /// wide, one shell for every one of them. The open one reads in the text
    /// colour on the open ground: the accent is kept for what waits on the
    /// person reading, and the open place is not that. The others stand
    /// quiet and brighten under the pointer, as quiet text does; one that
    /// needs a yard which is away stands dimmed, and a press on it does
    /// nothing.
    fn rail_tile(
        &self,
        tile: Tile,
        glyph: impl FnOnce(Rgba) -> AnyElement,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Tile {
            name,
            label,
            tip,
            open,
            live,
            count,
            tight,
        } = tile;
        let hovered = live && self.rail_hover.as_deref() == Some(name.as_str());
        let color = match open || hovered {
            true => palette.text,
            false => palette.faint,
        };
        let shell = div();
        #[cfg(all(debug_assertions, unix))]
        let shell = shell.when(
            name == "rail chat"
                && self.pages_shown()
                && matches!(self.pages.page, Some((_, super::pages::Read::Here(_)))),
            crate::shot::crew_tile,
        );
        let (entity, id) = (cx.entity(), SharedString::from(name.clone()));
        shell
            .id(id.clone())
            .debug_selector({
                let name = name.clone();
                move || name.clone()
            })
            .role(Role::Button)
            .aria_label(tip.clone())
            .flex_none()
            .w(px(RAIL_TILE))
            .pt(px(if tight { 2. } else { 6. }))
            .pb(px(if tight { 2. } else { 5. }))
            .rounded(px(RADIUS_CARD))
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(if tight { 0. } else { 4. }))
            .when(open, |el| el.bg(palette.open))
            .when(!live, |el| el.opacity(0.5))
            .when(live, |el| {
                el.cursor_pointer()
                    .when(!open, |el| el.hover(|style| style.bg(palette.hover)))
                    .on_hover(move |over, _, cx| {
                        entity.update(cx, |this, cx| {
                            // The pointer may be on the next tile before
                            // it is said to have left this one.
                            match over {
                                true => this.rail_hover = Some(id.clone()),
                                false if this.rail_hover.as_ref() == Some(&id) => {
                                    this.rail_hover = None
                                }
                                false => {}
                            }
                            cx.notify();
                        });
                    })
                    .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)))
            })
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .child(
                div()
                    .debug_selector({
                        let name = name.clone();
                        move || format!("{name} glyph")
                    })
                    .child(glyph(color)),
            )
            .child(
                div()
                    .debug_selector(move || format!("{name} label"))
                    .flex_none()
                    .w(px(RAIL_TILE))
                    .text_center()
                    .whitespace_nowrap()
                    .text_size(px(RAIL_LABEL))
                    .line_height(px(12.))
                    .text_color(color)
                    .child(label),
            )
            .children(count)
            .into_any_element()
    }

    /// footplate's own settings, at the rail's foot: the gear alone, its
    /// name and its key in its tooltip. It carries the accent's dot where a
    /// newer footplate is out, clear of its teeth, and says so there too.
    fn settings_gear(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let newer = self.update_told();
        let tip = gear_tip(newer.as_ref());
        let gear = div();
        #[cfg(all(debug_assertions, unix))]
        let gear = crate::shot::gear_tip(gear);
        gear.id("settings")
            .debug_selector(|| "settings".to_string())
            .role(Role::Button)
            .aria_label(tip.clone())
            .flex_none()
            .size(px(40.))
            .rounded(px(RADIUS_CARD))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .when(self.settings_open, |el| el.bg(palette.open))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_settings(window, cx)))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .child(gear_glyph(match self.settings_open {
                true => palette.text,
                false => palette.faint,
            }))
            .children(newer.is_some().then(|| {
                ringed_dot("settings dot", palette.accent, palette)
                    .top(px(1.))
                    .right(px(0.))
            }))
    }

    /// The left column: the status row at its head, outside what scrolls
    /// so it stays in place, and `body` beneath it. Where the content
    /// reaches up into the title bar (`top` pixels) the head is the band:
    /// the rail's top continues into it, its row is centred on the traffic
    /// lights and begins clear of the last, and its line runs on from the
    /// rail's. It stands there with no status row too, empty, as a yard at
    /// an address has none, so that the first row never stands under the
    /// lights.
    pub(crate) fn column(
        &self,
        body: impl IntoElement,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.column_sized(LIST, body, palette, top, window, cx)
    }

    /// The left column at `list` pixels wide at the usual text size, which
    /// is [`LIST`] for every view but the Agents view's. The list is that
    /// wide, capped so the pane beside it keeps its 290 at the usual size
    /// (grown with the text as the list is): at the usual 960 the cap is 606
    /// and the list stands at its full 288; at the floor it narrows to 270 to
    /// keep the pane. metrics::LIST says why 288.
    pub(crate) fn column_sized(
        &self,
        list: f32,
        body: impl IntoElement,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let rem = f32::from(window.rem_size());
        let cap = list_cap(window.viewport_size().width, rem);
        let width = div().w(rems(list / 16.)).max_w(px(cap));
        self.column_of(width, body, palette, top, cx)
    }

    /// The left column's shell at `width`: the status row at its head, a row
    /// for each crew member that waits at a prompt, and `body` beneath them,
    /// as [`Footplate::column`] says. Build's column of the yardmaster's
    /// conversation stands in it at its own width.
    pub(crate) fn column_of(
        &self,
        width: Div,
        body: impl IntoElement,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let status = self.switch_rows(palette, cx);
        let banded = top > 0.;
        width
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .border_r_1()
            .border_color(palette.line)
            .children(match (banded, status.is_empty()) {
                (true, _) => Some(
                    band(top, palette)
                        .debug_selector(|| "list band".to_string())
                        .pl(px(HEAD_INSET))
                        .pr_3()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .children(status),
                ),
                (false, false) => Some(
                    div()
                        .flex_none()
                        .px_3()
                        .py_2p5()
                        .border_b_1()
                        .border_color(palette.line)
                        .children(status),
                ),
                (false, true) => None,
            })
            .children(self.blocked_rows(palette, cx))
            .child(body)
    }

    /// A row for each crew member that waits at a prompt in its pane, with
    /// its screen one press away. It stands in the column's shell, so that it
    /// is seen in whatever list is open and beside the first run, and nothing
    /// but the member's status takes it away. None while the yard is away:
    /// what it last said may be over.
    pub(crate) fn blocked_rows(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(model) = self.model.as_ref().filter(|_| self.down.is_none()) else {
            return Vec::new();
        };
        model
            .blocked_crew()
            .into_iter()
            .map(|name| {
                let selector = format!("blocked {name}");
                div()
                    .debug_selector(move || selector)
                    .flex_none()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(palette.line)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.text_accent)
                            .child(format!("{name} {}", model::AT_A_PROMPT)),
                    )
                    .children(model.screen_for_crew(name).map(|session| {
                        screen_control(session, format!("blocked screen {name}"), palette, cx)
                    }))
            })
            .collect()
    }

    /// The open mode's list: chat's crew with the yard row, decisions'
    /// expanded rows, or the timetable's arrivals row.
    pub(crate) fn list(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if matches!(self.rail_view(), View::Plugin(_)) {
            return self
                .list_panel(model, palette, top, window, cx)
                .into_any_element();
        }
        match self.mode() {
            Mode::Chat => self
                .list_chat(model, palette, top, window, cx)
                .into_any_element(),
            Mode::Decisions => self
                .list_decisions(model, palette, top, window, cx)
                .into_any_element(),
            // While Build is open the list of lines gives way: to the
            // yardmaster's conversation where the window has the room for
            // it, to the pane where it has not.
            Mode::Timetable if model.building() => self
                .list_building(model, palette, top, window, cx)
                .into_any_element(),
            Mode::Timetable => self
                .list_timetable(model, palette, top, window, cx)
                .into_any_element(),
        }
    }

    /// What stands in the list's place while Build is open: the yardmaster's
    /// conversation in a column of its own, the one Chat draws with
    /// the composer asking what to change, or nothing where the window is
    /// too narrow for it and the line has the width instead.
    pub(crate) fn list_building(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if !model.beside() {
            return div();
        }
        let thread = self
            .talk_conversation(model, model::YARDMASTER, Thread::Column, palette, cx)
            .into_any_element();
        let width = build_column(window.viewport_size().width, f32::from(window.rem_size()));
        self.column_of(div().w(px(width)), thread, palette, top, cx)
            .debug_selector(|| "build column".to_string())
    }

    /// The window says whether it is wide enough for the yardmaster's column
    /// beside a flow in Build, whenever it draws: a resize, a yard found
    /// again with a model that does not know yet.
    pub(crate) fn sync_room(&mut self, window: &Window, cx: &mut Context<Self>) {
        let room = build_column_fits(window.viewport_size().width, f32::from(window.rem_size()));
        if self.model.as_ref().is_some_and(|m| m.room() != room) {
            self.change(cx, |m| m.set_room(room));
        }
    }

    /// Whether something else is drawn where the open row's conversation
    /// would stand, so that nothing of the row is shown and none of its mail
    /// is marked read: a sheet, the Work page, a bead in full, a plugin's
    /// view, a session's screen, the editor, the question before stopping or
    /// the first run. A bead in full and the last four keep the list column beside them, which in Build
    /// is the yardmaster's conversation: they do not cover while that stands.
    /// One function, so that a new cover is added in one place.
    pub(crate) fn row_covered(&self) -> bool {
        // These take the list column's place as well.
        if self.sheet_open() || self.home_open || matches!(self.rail_view(), View::Plugin(_)) {
            return true;
        }
        (self.screen_open.is_some()
            || self.editor_open()
            || (self.bead_full && self.inspected_bead().is_some())
            || self.switch_question.is_some()
            || self.first_run.is_some())
            && !self.model.as_ref().is_some_and(Model::beside)
    }

    /// The window says whether something stands in the open row's place,
    /// whenever it draws, so that the model marks nothing read that the
    /// window does not show.
    pub(crate) fn sync_covered(&mut self, cx: &mut Context<Self>) {
        let covered = self.row_covered();
        if self.model.as_ref().is_some_and(|m| m.covered() != covered) {
            // A yard that is away is asked for nothing: what was seen is
            // acknowledged when it is read again.
            let away = self.down.is_some();
            self.change(cx, |m| {
                let effects = m.set_covered(covered);
                if away { Vec::new() } else { effects }
            });
        }
    }

    /// The width of a flow's pane in the window `window` draws: what the
    /// list leaves it, and in Build what the column does, since the list is
    /// not beside it then.
    pub(crate) fn flow_pane(model: &Model, window: &Window) -> f32 {
        let (wide, rem) = (window.viewport_size().width, f32::from(window.rem_size()));
        // The view is kept while another row is open, whose list is the mode's.
        match model.building() {
            true => build_pane(wide, rem, model.beside()),
            false => pane_width(wide, rem),
        }
    }

    /// What the mode's rows scroll in: the window never moves it, but each
    /// mode stands where it stood.
    pub(crate) fn list_body(&self) -> Stateful<Div> {
        div()
            .id("rows")
            .debug_selector(|| "rows".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.rows)
            .py_1()
    }

    /// Chat's list: this yard's crew, the linked yards' people, this
    /// yard's people, each under its head, then the yard row under its.
    /// A group with no rows stands without its head. The yard's
    /// notifications row lives here because notifications are mail the
    /// yard wrote to the person, and chat is where the person reads mail.
    pub(crate) fn list_chat(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let groups = [
            ("This yard's crew", model.crew_rows()),
            ("Linked yards", model.linked_rows()),
            ("People", model.people_rows()),
        ];
        let mut body = self.list_body();
        if groups.iter().all(|(_, rows)| rows.is_empty()) {
            body =
                body.child(
                    div().p_3().text_sm().text_color(palette.faint).child(
                        "This yard has no crew yet, and no linked yard exposes anyone to it.",
                    ),
                )
        } else {
            for (title, rows) in groups {
                if rows.is_empty() {
                    continue;
                }
                // A press on the head folds the group to it, and opens it
                // again; folded, the open row still stands under it.
                let folded = self.groups_folded.contains(title);
                body = body.child(
                    group_head(title, Some(rows.len()), Some(!folded), palette)
                        .id(SharedString::from(format!("group fold {title}")))
                        .debug_selector(move || format!("group fold {title}"))
                        .cursor_pointer()
                        .hover(|style| style.text_color(palette.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.groups_folded.remove(title) {
                                this.groups_folded.insert(title);
                            }
                            cx.notify();
                        })),
                );
                for row in rows {
                    if folded && !row.selected {
                        continue;
                    }
                    let sel = Selected::Conversation(row.name.clone());
                    body = body.child(self.row(row, sel, palette, cx));
                }
            }
        }
        // The person's own notes and the yard's log at the column's foot,
        // outside the list's scroll, on the side ground under a hairline
        // across the column: neither is a conversation with someone else,
        // and they stay in view however long the list. They are last in the
        // list's order, so that the list opens on the first conversation.
        let yard = model.yard_row();
        let notes = model.notes_row().map(|row| {
            let sel = Selected::Conversation(row.name.clone());
            self.row(row, sel, palette, cx)
        });
        let foot = div()
            .debug_selector(|| "yard log foot".to_string())
            .flex_none()
            .border_t_1()
            .border_color(palette.line)
            .bg(palette.side)
            .py_1()
            .children(notes)
            .child(self.row(yard, Selected::Yard, palette, cx));
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(body)
            .child(foot);
        self.column(body, palette, top, window, cx)
    }

    /// One bead's route as a strip: one dot per stage of its flow in
    /// travel order, each with the stage's name. The stages behind the
    /// bead read done, the bead's own reads current in the text colour,
    /// and the rest read ahead, a person's turn among them drawing no
    /// colour: the accent is kept for what waits on the person reading
    /// now, and the strip is not that. `what` names where the strip
    /// stands (`bead`), for its selectors.
    pub(crate) fn route_strip(
        &self,
        route: &Route,
        bead: &str,
        palette: Palette,
        what: &str,
    ) -> impl IntoElement + use<> {
        let names: Vec<&str> = route
            .stages
            .iter()
            .map(|stage| stage.name.as_str())
            .collect();
        Self::stage_strip(&names, Some(route.current), bead, palette, what)
    }

    /// A strip of stages as [`Footplate::route_strip`] draws a bead's
    /// route, with `current` the one the bead stands at, or none for a
    /// strip no bead is on, which reads every stage ahead: Build's other
    /// flows. `id` names the strip in its selectors beside `what`.
    pub(crate) fn stage_strip(
        stages: &[&str],
        current: Option<usize>,
        id: &str,
        palette: Palette,
        what: &str,
    ) -> impl IntoElement + use<> {
        let mut strip = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_1()
            .debug_selector({
                let (what, id) = (what.to_string(), id.to_string());
                move || format!("{what} strip {id}")
            });
        for (n, stage) in stages.iter().enumerate() {
            if n > 0 {
                strip = strip.child(div().h_px().w_3().flex_none().bg(palette.line));
            }
            let here = current == Some(n);
            let behind = current.is_some_and(|current| n < current);
            let (fill, edge, label) = match (here, behind) {
                (true, _) => (palette.text, palette.text, palette.text),
                (false, true) => (palette.faint, palette.faint, palette.faint),
                (false, false) => (rgba(0x00000000), palette.faint, palette.faint),
            };
            strip = strip.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .debug_selector({
                                let (what, id, stage) =
                                    (what.to_string(), id.to_string(), stage.to_string());
                                move || format!("{what} stop {id} {stage}")
                            })
                            .size(rems(0.5))
                            .rounded_full()
                            .flex_none()
                            .bg(fill)
                            .border_1()
                            .border_color(edge),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(label)
                            .when(here, |el| el.font_weight(FontWeight::SEMIBOLD))
                            .child(stage.to_string()),
                    ),
            );
        }
        strip
    }

    /// One conversation's row, or the yard's: the name with its state
    /// as a lamp before it where it has one (every row keeps the lamp's
    /// room), the words under it, the unread at the right. A linked name's peer suffix stands in its
    /// own colour, past a name that still ends in an ellipsis before it.
    /// The yard's notices are FYI, not waiting, so their count is a grey
    /// badge; every other count is quiet words, never a numeral badge.
    /// The open row keeps its fill, and a row under the pointer a
    /// hairline instead: hover drawn apart from selection, so exactly
    /// one row ever reads open. No row carries Screen: the open
    /// conversation's header holds the crew member's screen at its
    /// right edge instead.
    pub(crate) fn row(
        &self,
        row: Row,
        sel: Selected,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = match &sel {
            Selected::Yard => "row yard".to_string(),
            _ => format!("row {}", row.name),
        };
        let is_yard = matches!(sel, Selected::Yard);
        let name = row.name.clone();
        // A linked name's peer suffix, past the name: `@airy` in its own
        // colour, always shown whole, while the name ends in an ellipsis
        // before it.
        let mine = !is_yard && self.model.as_ref().is_some_and(|m| m.me() == name);
        let (who, peer) = match name.split_once('@') {
            _ if is_yard => (YARD_LOG.to_string(), None),
            _ if mine => (YOUR_NOTES.to_string(), None),
            Some((who, peer)) => (who.to_string(), Some(format!("@{peer}"))),
            None => (name.clone(), None),
        };
        // The lamp: a crew member's state, filled where its session runs
        // and a hollow ring where none does, in the room every row keeps
        // for one, so that all the names stand in one line.
        let dot = row.dot.map(|state| {
            let dot = div()
                .debug_selector(|| format!("row dot {}", name))
                .size(px(ROW_LAMP))
                .rounded_full()
                .flex_none();
            match state {
                Dot::Stopped => dot.border_1().border_color(crew_dot(state, palette)),
                _ => dot.bg(crew_dot(state, palette)),
            }
        });
        let lamp = div()
            .flex_none()
            .w(px(ROW_LAMP + ROW_LAMP_GAP))
            .h(rems(TYPE_LABEL * 1.5))
            .flex()
            .items_center()
            .children(dot);
        row_shell(id, row.selected, palette)
            .items_start()
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .child(lamp)
            .child(
                div()
                    .flex()
                    .flex_col()
                    // Resolve the available row width before measuring the
                    // name, so truncate() can draw its ellipsis.
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .min_w_0()
                            .text_size(rems(TYPE_LABEL))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .debug_selector(|| format!("row name {}", name))
                                    .when(row.unread > 0, |el| el.font_weight(FontWeight::SEMIBOLD))
                                    .child(div().min_w_0().truncate().child(who))
                                    .children(peer.map(|peer| {
                                        div()
                                            .debug_selector(|| format!("row peer {}", name))
                                            .flex_none()
                                            .text_color(palette.peer)
                                            .child(peer)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette.faint)
                            .truncate()
                            .child(row.line),
                    ),
            )
            .when(row.unread > 0, |el| match is_yard {
                true => el.child(
                    div()
                        .flex_none()
                        .debug_selector(|| format!("row unread {}", name))
                        .h(px(16.))
                        .min_w(px(16.))
                        .px(px(7.))
                        .rounded_full()
                        .bg(Rgba {
                            a: 0.25,
                            ..palette.faint
                        })
                        .text_color(palette.text)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(row.unread.to_string()),
                ),
                // Unread mail waits on the person reading, so it
                // reads in text rust; the yard's notices are FYI, and
                // keep their muted badge above.
                false => el.child(
                    div()
                        .flex_none()
                        .debug_selector(|| format!("row unread {}", name))
                        .text_size(rems(TYPE_META))
                        .text_color(palette.text_accent)
                        .child(unread_words(row.unread)),
                ),
            })
    }

    pub(crate) fn talk(
        &self,
        model: &Model,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if matches!(self.rail_view(), View::Plugin(_)) {
            return self.view_pane(model, palette, cx).into_any_element();
        }
        let track_width = || {
            let size = window.viewport_size().width;
            let rem = f32::from(window.rem_size());
            let mut width = pane_width(size, rem);
            if self.drawer.is_some() && !self.line_sidebar_overlays(window) {
                width -= self.inspector.width;
            } else if self.context.is_some() && super::metrics::context_beside(size, rem) {
                width -= super::metrics::CONTEXT_WIDTH * (rem / 16.).max(1.);
            }
            width
        };
        match model.selected() {
            Some(Selected::Conversation(with)) => self
                .talk_conversation(model, with, Thread::Pane, palette, cx)
                .into_any_element(),
            Some(Selected::Yard) => self.talk_yard(model, palette, cx).into_any_element(),
            Some(Selected::Arrivals) => self
                .talk_arrivals(model, track_width(), window, palette, cx)
                .into_any_element(),
            Some(Selected::Line(line)) => self
                .talk_flow(model, line, track_width(), window, palette, cx)
                .into_any_element(),
            Some(Selected::Flow(depot, name, flow_type)) => self
                .talk_flow_list(
                    model,
                    depot,
                    name,
                    flow_type,
                    if model.flow_view() == FlowView::Build {
                        Self::flow_pane(model, window)
                    } else {
                        track_width()
                    },
                    window,
                    palette,
                    cx,
                )
                .into_any_element(),
            Some(Selected::NoLine) => self.talk_no_line(model, palette, cx).into_any_element(),
            Some(Selected::Bead(bead)) => div()
                .flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .max_w(px(READING_WIDTH) + window.rem_size() * (2. * PAGE_GUTTER))
                        .child(self.talk_bead(model, bead, &self.decision, true, palette, cx)),
                )
                .into_any_element(),
            Some(Selected::Decision(_) | Selected::Waiting(_)) => self
                .talk_decide(model, window, palette, cx)
                .into_any_element(),
            Some(Selected::Decided(bead, ask)) => self
                .talk_decided(model, bead, *ask, palette, cx)
                .into_any_element(),
            Some(Selected::Grants) => self.talk_grants(model, palette, cx).into_any_element(),
            Some(Selected::Teammates) => self.talk_teammates(model, palette, cx).into_any_element(),
            Some(Selected::Pairing) if model.phone_steps() => {
                self.talk_phone(model, palette, cx).into_any_element()
            }
            Some(Selected::Pairing) => self.talk_pairing(model, palette, cx).into_any_element(),
            // Decide with no card open: its pane says so, or shows the
            // section of the column that is open.
            None if self.mode() == Mode::Decisions => self
                .talk_decide(model, window, palette, cx)
                .into_any_element(),
            // A mode with no row open. Chat always has the yard row, and
            // timetable the arrivals.
            None => div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .text_color(palette.faint)
                .child(match self.mode() {
                    Mode::Chat => "Nobody to write to yet.",
                    Mode::Decisions => "Nothing waits for you.",
                    Mode::Timetable => "None in transit.",
                })
                .into_any_element(),
        }
    }

    /// The control that jumps to the newest message: an arrow over the
    /// mail, with how many mails arrived below while the view stood
    /// scrolled up, marked in the accent when there are any.
    pub(crate) fn jump_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let marked = self.new_below > 0;
        let label = match marked {
            true => format!("↓ {}", self.new_below),
            false => "↓".to_string(),
        };
        Button::new("jump newest")
            .debug_selector(|| "jump newest".to_string())
            .absolute()
            .bottom(rems(0.75))
            .right(rems(0.75))
            .rounded(ButtonRounded::Large)
            .small()
            .map(|button| match marked {
                true => button.primary(),
                false => button.outline(),
            })
            .child(
                div()
                    .when(marked, |el| {
                        el.debug_selector(|| "jump newest count".to_string())
                    })
                    .child(label),
            )
            .on_click(cx.listener(|this, _, window, cx| this.jump(window, cx)))
    }

    /// The bead drawer at the window's right: one bead beside what is
    /// open, as [`Footplate::talk_bead`] draws it, with its own head
    /// above — the bead's id, Open for the bead full width, and its × —
    /// and the cheatsheet's hint below. None where no bead is open in
    /// it. The reading pane narrows to make room; nothing overlaps it.
    pub(crate) fn talk_drawer(
        &self,
        model: &Model,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let bead = self.drawer.clone()?;
        Some(
            div()
                .w(px(self.inspector.width))
                .relative()
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .bg(palette.side)
                .border_l_1()
                .border_color(palette.line)
                .when(self.line_sidebar_overlays(window), |panel| {
                    panel.absolute().top_0().right_0().occlude()
                })
                .id("drawer")
                .debug_selector(|| "drawer".to_string())
                .child(self.inspector_toolbar(&bead, palette, cx))
                // The bead fills what the head and the hint leave: its pane
                // is full height, so it stands in a wrapper that flexes.
                .child(div().flex_1().min_h_0().child(self.talk_bead(
                    model,
                    &bead,
                    &self.drawer_scroll,
                    false,
                    palette,
                    cx,
                )))
                .child(
                    div()
                        .flex_none()
                        .px_3()
                        .py_2()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .text_xs()
                        .child(keys_hint("keys hint drawer", cx)),
                )
                .child(self.inspector_grip(palette, cx)),
        )
    }
}

/// What a screenshot state takes the web view as at its address, in place
/// of asking: answering for the page, mail, image, image-menu and
/// yard-connection-edge shots, else none. A debug build's alone.
#[cfg(debug_assertions)]
fn shot_view() -> Option<Reach> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("page")
        | Ok("pages")
        | Ok("pages-crew")
        | Ok("pages-held")
        | Ok("pages-preedit")
        | Ok("pages-deck")
        | Ok("pages-comment-on")
        | Ok("pages-checking")
        | Ok("pages-check-failed")
        | Ok("pages-reading")
        | Ok("mail")
        | Ok("mail-files")
        | Ok("image")
        | Ok("image-menu")
        | Ok("yard-connection-edge") => Some(Reach::Up),
        _ => None,
    }
}

/// What a screenshot state takes the sandbox origin as at its address, in
/// place of asking: answering for the page shot; not answering for the
/// edge shot, whose address is no host the shot may call, and whose run
/// the edge does not serve; else none. A debug build's alone.
#[cfg(debug_assertions)]
fn shot_run() -> Option<Reach> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("page") => Some(Reach::Up),
        Ok("yard-connection-edge") => Some(Reach::Down),
        _ => None,
    }
}

/// The settings' section a screenshot state opens on: this window for
/// the `settings` shot, the named one for a `settings-<section>` shot,
/// the yards one for the rename shot too, else none. A debug build's
/// alone.
#[cfg(debug_assertions)]
fn shot_section() -> Option<Section> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("settings") => Some(Section::ThisWindow),
        Ok("settings-appearance") => Some(Section::Appearance),
        Ok("settings-yards") => Some(Section::Yards),
        Ok("settings-yards-rename") => Some(Section::Yards),
        Ok("member-pair") => Some(Section::Yards),
        Ok("settings-notifications") => Some(Section::Notifications),
        Ok("updates-current") | Ok("updates-available") => Some(Section::Updates),
        Ok("settings-voice") | Ok("settings-voice-list") | Ok("settings-voice-microphone") => {
            Some(Section::Voice)
        }
        _ => None,
    }
}

/// The row a screenshot state opens on instead of the yard's own: the
/// refused mail's conversation for the undelivered shot, the open card
/// for the plain, plain-select, page, run, run-texts, frame, teammates,
/// weighty-mapping, secret, secret-harness, secret-harness-empty, code-card,
/// code-card-address and pair-ask shots (the refused shot's with its refusal), the decided
/// pairing card for the pair-qr and pair-ended shots, the board for the arrivals
/// and departures shots, one arrival's bead for the arrival shot, yardr's line
/// for the flow shot, the first parked bead's card for the waiting shots,
/// the open ask's card for the old-waiting shot, whose yard parks none,
/// the arrivals pane for the lines-panel (and its filtered -moving and
/// -turn) and lines-departures shots,
/// plantime's default flow for the lines-siding shot, the
/// many-move bead's card for the waiting-many shots and the yard row for
/// the delivery shot, else none. A debug build's alone.
fn shot_selected() -> Option<Selected> {
    // The card shots open their cards, in decisions: a debug build's
    // alone, as the settings and the draft of Footplate::opened.
    #[cfg(debug_assertions)]
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("undelivered") => return Some(Selected::Conversation("clerk@north".into())),
        Ok("plain")
        | Ok("plain-select")
        | Ok("page")
        | Ok("page-unset")
        | Ok("page-unset-many")
        | Ok("lines")
        | Ok("keys")
        | Ok("decide-decline")
        | Ok("decide-no-options")
        | Ok("decide-yard")
        | Ok("decide-yard-run") => {
            return Some(Selected::Decision("bead-a".into()));
        }
        Ok("decisions") | Ok("decisions-filtered") | Ok("decisions-more") | Ok("old-waiting") => {
            return Some(Selected::Decision("bead-a".into()));
        }
        Ok("waiting") | Ok("waiting-end") => {
            return Some(Selected::Waiting("plantime-4f2a".into()));
        }
        Ok("waiting-many") | Ok("waiting-many-open") => {
            return Some(Selected::Waiting("lead-5gvp".into()));
        }
        // The same bead's Lines details, from the board.
        Ok("lines-waiting") | Ok("lines-waiting-end") | Ok("lines-help") => {
            return Some(Selected::Bead("plantime-4f2a".into()));
        }
        // A first-stage bead detail with its moves from `BeadMoves`, and a
        // bead detail with an open ask and its "Answer in Decide" button.
        Ok("lines-first-stage") => {
            return Some(Selected::Bead("plantime-2b09".into()));
        }
        Ok("lines-asked") => {
            return Some(Selected::Bead("plantime-4f2a".into()));
        }
        // The same yard's default flow, where the stages' heads stand.
        Ok("lines-siding") => {
            return Some(Selected::Flow(
                "plantime".into(),
                "default".into(),
                "".into(),
            ));
        }
        Ok("run")
        | Ok("run-texts")
        | Ok("teammates")
        | Ok("weighty")
        | Ok("weighty-mapping")
        | Ok("weighty-trojan")
        | Ok("secret")
        | Ok("secret-shown")
        | Ok("secret-refused")
        | Ok("secret-harness")
        | Ok("secret-harness-empty")
        | Ok("code-card")
        | Ok("code-card-address")
        | Ok("pair-ask") => {
            return Some(Selected::Decision("bead-s".into()));
        }
        Ok("frame") | Ok("decide") | Ok("decide-blocked") => {
            return Some(Selected::Decision("footplate-q2rd".into()));
        }
        Ok("decide-triage") => {
            return Some(Selected::Waiting("yardr-26fw".into()));
        }
        Ok("decide-ask" | "toast-done" | "toast-fault")
        | Ok("decide-unfolded")
        | Ok("decide-filtered")
        | Ok("decide-filtered-none")
        | Ok("decide-ask-long") => {
            return Some(Selected::Decision("yd-p1js".into()));
        }
        Ok("decide-many") => return Some(Selected::Decision("yardr-55a8".into())),
        Ok("decide-run") => return Some(Selected::Decision("yardr-qbhp".into())),
        Ok("held-message") | Ok("decide-several") => {
            return Some(Selected::Decision("bead-s".into()));
        }
        Ok("decide-several-decided") => return Some(Selected::Decided("bead-s".into(), 68)),
        Ok("decide-aside") => return Some(Selected::Decided("bead-p".into(), 21)),
        Ok("decide-aside-decline") => return Some(Selected::Decided("bead-p".into(), 22)),
        Ok("decide-aside-gone") => return Some(Selected::Decided("bead-p".into(), 21)),
        Ok("decide-words") => return Some(Selected::Decision("yardr-n8ta".into())),
        Ok("decide-default") => return Some(Selected::Decision("footplate-q2rd".into())),
        Ok("decide-default-taken") | Ok("decide-default-change") => {
            return Some(Selected::Decided("signalbox-cw5t".into(), 9));
        }
        Ok("decide-files")
        | Ok("decide-files-texts")
        | Ok("decide-film")
        | Ok("decide-film-playing")
        | Ok("decide-film-filled")
        | Ok("decide-pictures")
        | Ok("decide-pictures-open") => {
            return Some(Selected::Decision("bead-f".into()));
        }
        Ok("pair-qr") | Ok("pair-ended") | Ok("delivered-message") => {
            return Some(Selected::Decided("bead-s".into(), 7));
        }
        Ok("arrivals")
        | Ok("departures")
        | Ok("old-lines")
        | Ok("lines-panel")
        | Ok("lines-panel-moving")
        | Ok("lines-panel-turn")
        | Ok("lines-departures")
        | Ok("lines-arrivals")
        | Ok("lines-context")
        | Ok("lines-overview")
        | Ok("lines-served") => return Some(Selected::Arrivals),
        Ok("arrival") => return Some(Selected::Bead("yd-zulu".into())),
        Ok("flow") => return Some(Selected::Line("yardr".into())),
        Ok("lines-board" | "lines-lamps") => return Some(Selected::Line("footplate".into())),
        Ok(
            "lines-flow"
            | "lines-bead"
            | "lines-bead-edit"
            | "lines-bead-review"
            | "lines-bead-reading"
            | "lines-folded"
            | "lines-view-refused"
            | "settings-view-refused",
        ) => {
            return Some(Selected::Flow("yardr".into(), "default".into(), "".into()));
        }
        // The tree shot stands on the flow mckean had open (footplate-8khq).
        Ok("lines-tree") => {
            return Some(Selected::Flow(
                "yardr".into(),
                "contributors.pr".into(),
                "pr".into(),
            ));
        }
        // The typed Build shots stand on the design flow, a flow of a bead
        // type, as the others stand on yardr's default.
        Ok("build-typed") | Ok("build-typed-added") | Ok("build-gap-alone") => {
            return Some(Selected::Flow(
                "yardr".into(),
                "design.design".into(),
                "design".into(),
            ));
        }
        #[cfg(unix)]
        Ok(shot) if crate::shot::builds(shot) => {
            return Some(Selected::Flow("yardr".into(), "default".into(), "".into()));
        }
        // The drawer's stage file shots stand over yardr's depot page.
        Ok("line-stage-edit") | Ok("line-stage-review") => {
            return Some(Selected::Line("yardr".into()));
        }
        Ok("grants") => return Some(Selected::Grants),
        Ok("teammates-list") | Ok("teammates-invite") => return Some(Selected::Teammates),
        Ok("pairing" | "phone" | "edge-connect") => return Some(Selected::Pairing),
        Ok("delivery") | Ok("hook-message") => return Some(Selected::Yard),
        _ => {}
    }
    None
}

/// The Decide shots with no card open still open their mode, though no
/// selected card can name it. This has no effect in release builds, which
/// have no shots.
fn shot_mode() -> Option<Mode> {
    #[cfg(debug_assertions)]
    if matches!(
        std::env::var("FOOTPLATE_SHOT").as_deref(),
        Ok("decide-none" | "decide-clear")
    ) {
        return Some(Mode::Decisions);
    }
    None
}

/// Whether a screenshot state opens the arrivals pane on the
/// departures board: the departures shots, under the toggle. A debug
/// build's alone.
#[cfg(debug_assertions)]
fn shot_departures() -> bool {
    matches!(
        std::env::var("FOOTPLATE_SHOT").as_deref(),
        Ok("departures") | Ok("lines-departures")
    )
}

/// The filter a panel shot picks before the shot: moving for
/// lines-panel-moving, your turn for lines-panel-turn. A debug build's
/// alone.
#[cfg(debug_assertions)]
fn shot_overview_filter() -> Option<model::OverviewFilter> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("lines-panel-moving") => Some(model::OverviewFilter::Moving),
        Ok("lines-panel-turn") => Some(model::OverviewFilter::YourTurn),
        _ => None,
    }
}

/// The selection the plain-select shot poses: the open card's first
/// context line past its first word, as a drag over it would. A debug
/// build's alone.
#[cfg(debug_assertions)]
fn pose_shot_selection(
    selection: &gpui::Entity<select::Selection>,
    model: &Model,
    cx: &mut Context<Footplate>,
) {
    let Some((bead, ask)) = model.current_ask() else {
        return;
    };
    let detail = model.decision_detail(&bead, &chrono::Local::now());
    let Some(line) = detail
        .as_ref()
        .and_then(|detail| detail.asks.iter().find(|asked| asked.ask == ask))
        .and_then(|asked| asked.context.first())
    else {
        return;
    };
    // Past the first word, so the shot shows a selection and not the
    // whole line.
    let start = line.find(' ').map(|at| at + 1).unwrap_or(0);
    let key = super::expanded_text_key(select::key((bead, ask)), "context", 0, line);
    selection.update(cx, |selection, cx| {
        selection.pose(key, line.clone().into(), start..line.len(), cx)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_away_rail_place_keeps_its_name_in_its_tip() {
        assert_eq!(
            rail_tip("Search (⌘+k)".to_string(), false),
            "Search (⌘+k): the yard is away"
        );
        assert_eq!(rail_tip("Search (⌘+k)".to_string(), true), "Search (⌘+k)");
    }

    /// The line the Voice section says is held to everything a voice
    /// session sends and keeps: microphone audio going to OpenAI, what
    /// the person says, the yard's and the counterpart's names, their
    /// answers, and the up-to-30-day abuse-monitoring retention with
    /// `store` off. Every one of those is named in it.
    #[test]
    fn the_plain_line_names_all_a_voice_session_sends_and_keeps() {
        assert_eq!(
            VOICE_PLAIN,
            "Microphone audio from this machine streams to OpenAI during a voice session you start, with what you say, the yard's name and the name of who you are talking with, and what they answer in the open conversation. The voice speaks answers in its own words, which may differ from the mail; the written mail in the conversation is the record. No saved session is kept with store off, but what was said may appear in OpenAI's abuse-monitoring logs, kept for up to 30 days by default. Your key stays on this machine, in a file beside the settings. Nothing is sent while voice is off, or while no session stands."
        );
        for named in [
            "Microphone audio",
            "streams to OpenAI",
            "during a voice session you start",
            "what you say",
            "the yard's name",
            "the name of who you are talking with",
            "what they answer",
            "in its own words",
            "the written mail in the conversation is the record",
            "No saved session is kept with store off",
            "abuse-monitoring logs",
            "up to 30 days",
            "Your key stays on this machine",
            "in a file beside the settings",
            "Nothing is sent while voice is off",
            "while no session stands",
        ] {
            assert!(VOICE_PLAIN.contains(named), "{named}");
        }
    }
}
