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
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Rgba, ScrollHandle, SharedString,
    Stateful, Task, WeakEntity, Window, div, img, prelude::*, px, rems, rgba,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _,
    button::{Button, ButtonRounded, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::{Dialog, DialogFooter},
};

use crate::api::{self, Address, Asks, Client, OpenQueue, Reach};
use crate::audio::Input;
use crate::draft;
use crate::fetch::Seen;
use crate::model::{
    self, Effect, FlowView, Kind, MailPart, MailRows, Mode, Model, News, NoticeAct, Read, Route,
    Row, Selected, Target, Top, Width,
};
use crate::notify::{self, Permission};
use crate::select;
use crate::session::{self, Update};
use crate::settings::{self, Notify, Section, Settings};
use crate::setup;
use crate::theme::{Look, Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, TYPE_TITLE, crew_dot};
use crate::titlebar::Gesture;
use crate::voice::{DEFAULT_VOICE, VOICES};
use crate::yard::{self, Env};

use super::Footplate;
use super::add_yard::{in_dialog, yard_field, yard_help, yard_submit};
use super::agents::{Hang, Question, question_box};
use super::ask::group_head;
use super::bead::{ROWS_BEFORE_MAIL, Thread};
use super::build::StationForm;
#[cfg(all(debug_assertions, unix))]
use super::firstrun::Step;
use super::firstrun::{Ended, FirstRun, SystemAct};
use super::keys::{KeysView, MAC, spell};
use super::line_view::stand_under;
use super::metrics::{
    AGENTS_LIST, CONTEXT_WIDTH, ContextRoom, FORM_WIDTH, GROUP_GAP, LINE_MARK, LIST, LIST_INSET,
    MAIL_NEAR_TOP, PANE_SIDE, RADIUS_CONTROL, RAIL, RAIL_DOT, RAIL_FILL_X, RAIL_FILL_Y,
    RAIL_LABEL_LINE, RAIL_PAD_FOOT, RAIL_PAD_TOP, RAIL_TILE_H, ROW_LAMP, ROW_ONE, ROW_SIDE,
    ROW_TWO, SETTING_ROW, build_column, build_column_fits, build_pane, context_room, drawer_fits,
    letters_column, list_cap, list_shown, notices_head_counts, pane_width, pane_width_at,
    rail_has_search, rail_label, rail_tile_h,
};
use super::motion;
use super::rail::{
    PROBE_AGAIN, Picture, Probe, SavedCopy, Unsent, ViewUp, reaches, run_address_of,
};
use super::screen::screen_control;
use super::search::close_dialog;
#[cfg(debug_assertions)]
use super::state::ApprovalPairing;
use super::state::{
    About, Adding, Anchor, Away, Counts, CrewAct, Held, MailSeen, NOT_OPENED, Place, StopLetGo,
    SwitchBusy, SwitchState, rail_counts, waiting,
};
use super::ui::button_danger;
use super::ui::{
    self, Choice, GROUP_SIDE, MarkShape, Picker, SEARCH_AT, Tip, band, button_bezel, button_plain,
    gear_glyph, group, group_row, input as kit_input, keys_hint, lamp_glyph, measure, pane_head,
    scrolls, segmented, select as kit_select, semaphore_glyph, set_input_placeholder,
    set_input_value, setting_note, setting_row, status_mark, switch, text_measured, tip_of,
    tip_words, tipped, tipped_row, track_glyph,
};
use super::updates::gear_tip;
use super::views::{Stop, View};
use super::words::{
    crew_shape, footplate_words, reveal, tray_label, unread_words, yardr_place, yardr_words,
};
use super::yard::YardEntry;
use super::{Copy, Dismiss, JumpNewest, JumpOldest, Leave};

/// A tile of the rail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tile {
    Work,
    Crew,
    Decide,
    Lines,
    /// A Lines view's, by the plugin's id.
    Plugin(String),
    Pages,
    Yard,
    Settings,
}

/// The sheet that stands where a view's pane does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sheet {
    None,
    Work,
    Settings,
    Yard,
    Pages,
}

/// The one tile that is lit: the sheet's where one stands, else the view's
/// while a yard's rows are there to show (`live`), else none.
pub(crate) fn lit(view: View, sheet: Sheet, live: bool) -> Option<Tile> {
    match (sheet, view) {
        (Sheet::Settings, _) => Some(Tile::Settings),
        (Sheet::Yard, _) => Some(Tile::Yard),
        (Sheet::Pages, _) => Some(Tile::Pages),
        (Sheet::None | Sheet::Work, _) if !live => None,
        (Sheet::Work, _) => Some(Tile::Work),
        (Sheet::None, View::Mode(Mode::Chat)) => Some(Tile::Crew),
        (Sheet::None, View::Mode(Mode::Decisions)) => Some(Tile::Decide),
        (Sheet::None, View::Mode(Mode::Timetable)) => Some(Tile::Lines),
        (Sheet::None, View::Plugin(plugin)) => Some(Tile::Plugin(plugin.id.clone())),
    }
}

/// What the rail's top holds: room for the traffic lights, which a Mac draws
/// there, or for the window's own menu, which the other systems have no menu
/// bar for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RailTop {
    Lights,
    Menu,
}

pub(crate) fn rail_top(mac: bool) -> RailTop {
    match mac {
        true => RailTop::Lights,
        false => RailTop::Menu,
    }
}

/// What a tile that takes no press says of why.
pub(crate) const RAIL_AWAY: &str = "The yard is away";

/// The colour of a tile's glyph and its label: the text's, or the quietest
/// where the tile takes no press. A lit tile's is no other, since its fill
/// says it.
pub(crate) fn tile_ink(live: bool, palette: Palette) -> Rgba {
    match live {
        true => palette.text,
        false => palette.disabled,
    }
}

/// One tile of the rail, as wide as it: a glyph over its label, on the fill
/// of an open row where the tile is lit, with a dot at the glyph's corner
/// where something waits (`dot`). `id` is its selector; its label's and its
/// dot's are made of it. The caller gives a tile that is `live` its press.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rail_tile(
    id: &str,
    glyph: AnyElement,
    label: &str,
    lit: bool,
    live: bool,
    dot: Option<Rgba>,
    tip: Tip,
    palette: Palette,
) -> Stateful<Div> {
    let selector = id.to_string();
    let label_selector = format!("{id} label");
    let fill_selector = format!("{id} fill");
    let dot_selector = match id.strip_prefix("rail ") {
        Some(view) => format!("rail dot {view}"),
        None => format!("{id} dot"),
    };
    let group = SharedString::from(id.to_string());
    let fill = div()
        .id("fill")
        .debug_selector(move || fill_selector.clone())
        .size_full()
        .flex_1()
        .rounded(px(RADIUS_CONTROL))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(3.))
        .when(lit, |el| el.bg(palette.open))
        .when(live, |el| {
            el.group_hover(group.clone(), |el| el.bg(palette.under_pointer(lit)))
                .group_active(group.clone(), |el| el.bg(palette.open))
        })
        .child(
            div()
                .relative()
                .flex_none()
                .child(glyph)
                .children(dot.map(|color| {
                    div()
                        .debug_selector(move || dot_selector.clone())
                        .absolute()
                        .top(px(-1.))
                        .right(px(-RAIL_DOT + 1.))
                        .size(px(RAIL_DOT))
                        .rounded_full()
                        .bg(color)
                })),
        )
        .child(
            // The rail's width is the label's, not the fill's: a view of a
            // longer name yet is cut here, and whole in the tip.
            div().flex_none().w(px(RAIL)).flex().justify_center().child(
                div()
                    .debug_selector(move || label_selector.clone())
                    .min_w_0()
                    .overflow_hidden()
                    .truncate()
                    .text_color(tile_ink(live, palette))
                    .child(label.to_owned()),
            ),
        );
    let tile = div()
        .id(SharedString::from(id.to_string()))
        .debug_selector(move || selector.clone())
        .group(group)
        .flex_none()
        .w(px(RAIL))
        .min_h(px(RAIL_TILE_H))
        .px(px(RAIL_FILL_X))
        .py(px(RAIL_FILL_Y))
        .flex()
        .flex_col()
        .child(fill);
    tipped_row(tile, id, tip)
}

/// Only time off the toast counts. Dropping the task cancels its timer.
pub(crate) struct ToastTimer {
    notice: model::Notice,
    remaining: Duration,
    running: Option<(std::time::Instant, Task<()>)>,
}

/// The most a toast is wide, in pixels, and how far it stands from the
/// window's edges and from what it stands clear of.
const TOAST_WIDTH: f32 = 480.;
const TOAST_GAP: f32 = 12.;

/// Where a toast of `size` stands in `room`: at the end of its foot, lifted
/// over each of the `buttons` it would cover. It is lifted over the `commands`
/// that are to be approved as well, and over the `links` of their cards, but
/// not on to the window's top line: where there is no room over both, it stands
/// over a link, and where there is none over a command, over that. What it
/// stands over there counts as not seen ([`super::seen`]).
fn toast_place(
    room: gpui::Bounds<Pixels>,
    size: gpui::Size<Pixels>,
    buttons: &[gpui::Bounds<Pixels>],
    commands: &[gpui::Bounds<Pixels>],
    links: &[gpui::Bounds<Pixels>],
) -> gpui::Point<Pixels> {
    let gap = px(TOAST_GAP);
    let over = |more: &[&[gpui::Bounds<Pixels>]]| {
        let mut at = gpui::point(
            room.right() - size.width - gap,
            room.bottom() - gap - size.height,
        );
        let mut clear: Vec<_> = (buttons.iter())
            .chain(more.iter().copied().flatten())
            .collect();
        clear.sort_by_key(|over| std::cmp::Reverse(over.bottom()));
        for over in clear {
            if gpui::Bounds::new(at, size).intersects(over) {
                at.y = over.top() - size.height - gap;
            }
        }
        at
    };
    let fits = |at: &gpui::Point<Pixels>| at.y >= px(crate::titlebar::HEIGHT) + gap;
    (Some(over(&[commands, links])).filter(fits))
        .or_else(|| Some(over(&[commands])).filter(fits))
        .unwrap_or_else(|| {
            let at = over(&[]);
            gpui::point(at.x, at.y.max(gap))
        })
}

/// What stands under the pointer on a toast's act: the command as its menu
/// says it, with ⌘Z's keys where that key does the very same. A Show, and
/// a Change of an answer that is not the last one, have no key and no tip,
/// nor has any act where ⌘Z is a field's (`keyed`).
pub(crate) fn act_tip(
    act: &NoticeAct,
    last_answered: Option<&(String, u64)>,
    keyed: bool,
    mac: bool,
) -> Option<ui::Tip> {
    if !keyed {
        return None;
    }
    let key = Some(spell("secondary-z", mac));
    match act {
        NoticeAct::Undo(_) => Some(ui::tip_of("Undo", key)),
        NoticeAct::Change { bead, ask } => last_answered
            .is_some_and(|last| (&last.0, last.1) == (bead, *ask))
            .then(|| ui::tip_of("Change Last Answer", key)),
        NoticeAct::Show(_) => None,
    }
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

/// The width the wide controls of the settings share, in rems: a field, a
/// picker. Their leading edges then stand in one line.
const SETTING_CONTROL: f32 = 16.;

/// The minutes a voice session may stand quiet before it ends, as the
/// settings offer them.
const VOICE_IDLES: [u8; 4] = [2, 5, 10, 30];

/// The least width a setting's words keep beside a wide control, in rems.
const SETTING_WORDS: f32 = 9.;

/// Whether a setting's wide control stands under its words and not beside
/// them, in a pane `pane` pixels wide at a rem of `rem` pixels: where a group
/// has no room for the control and the least its words need.
pub(crate) fn setting_stacks(pane: f32, rem: f32) -> bool {
    let row = (pane - 2. * PANE_SIDE).min(FORM_WIDTH / 16. * rem) - 2. * GROUP_SIDE;
    row < (SETTING_CONTROL + SETTING_WORDS) * rem
}

/// A help line under a setting's label that a test finds by `selector`.
pub(crate) fn setting_help(
    selector: &str,
    words: impl Into<SharedString>,
    palette: Palette,
) -> AnyElement {
    let selector = selector.to_string();
    div()
        .debug_selector(move || selector)
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(words.into())
        .into_any_element()
}

/// One setting whose help line is an element, or whose control is wide: beside
/// its words, or under them where `stacked` ([`setting_stacks`]).
pub(crate) fn field_row(
    id: &str,
    label: &str,
    help: Option<AnyElement>,
    control: impl IntoElement,
    (first, stacked): (bool, bool),
    palette: Palette,
) -> Stateful<Div> {
    let words = div()
        .min_w_0()
        .flex()
        .flex_col()
        .text_size(rems(TYPE_LABEL))
        .child(label.to_string())
        .children(help);
    let row = group_row(id.to_string(), first, palette).min_h(px(SETTING_ROW));
    match stacked {
        true => row
            .flex_col()
            .items_start()
            .gap_2()
            .child(words.w_full())
            .child(div().max_w_full().child(control)),
        false => row
            .child(words.flex_1())
            .child(div().flex_none().child(control)),
    }
}

/// A row that has a note under it: as high as its words and its control, so
/// that the two read as one.
pub(crate) fn noted(row: Stateful<Div>) -> Stateful<Div> {
    row.min_h_0().pt_3().pb_1()
}

/// What a row of a group has under it, in line with its words: a note, a
/// fault.
pub(crate) fn under_row(el: impl IntoElement) -> Div {
    div().w_full().px(px(GROUP_SIDE)).pb_3().child(el)
}

/// A fault at the thing it is of: its mark and `words`, whole, in the error
/// red. `selector` is the words'.
pub(crate) fn fault_line(selector: &str, words: impl Into<SharedString>, palette: Palette) -> Div {
    let said = text_measured(selector, words);
    let selector = selector.to_string();
    div()
        .w_full()
        .flex()
        .items_start()
        .gap_2()
        .text_size(rems(TYPE_BODY))
        .text_color(palette.warn)
        .child(
            div()
                .flex_none()
                .h(select::line_of(TYPE_BODY))
                .flex()
                .items_center()
                .child(status_mark(MarkShape::Triangle, palette.warn, palette)),
        )
        .child(
            div()
                .debug_selector(move || selector)
                .flex_1()
                .min_w_0()
                .child(said),
        )
}

/// A read that failed, where what it reads would stand: `what` could not be
/// read, behind the fault's mark, under it `why` as the yard or the system
/// said it, whole, and `again`, the button that asks once more. `selector`
/// names it.
pub(crate) fn read_failed(
    selector: &str,
    what: &'static str,
    why: &str,
    again: Button,
    palette: Palette,
) -> Div {
    let named = selector.to_string();
    div()
        .debug_selector(move || named)
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .gap_3()
        .child(
            div()
                .w_full()
                .child(fault_line(&format!("{selector} words"), what, palette))
                .child(
                    div()
                        // In line with the sentence over it, past its mark.
                        .pl(px(super::metrics::ROW_LAMP + 8.))
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(why.to_string()),
                ),
        )
        .child(again)
}

/// A row of the General settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum General {
    KeyHints,
    /// The item in a Mac's menu bar or a Linux desktop's tray, with what
    /// closing the window does.
    Item,
    /// The item's mark.
    Mark,
    Shortcuts,
    Feedback,
    About,
    File,
}

/// The General settings' groups: `tray` is whether this system has an item
/// in its menu bar or tray, which Windows has not, and `feedback` whether
/// feedback is offered.
fn general_groups(tray: bool, feedback: bool) -> Vec<Vec<General>> {
    let mut window = vec![General::KeyHints];
    if tray {
        window.extend([General::Item, General::Mark]);
    }
    let mut help = vec![General::Shortcuts];
    if feedback {
        help.push(General::Feedback);
    }
    help.push(General::About);
    vec![window, help, vec![General::File]]
}

/// What closing the window does and what the item is for, by system: closing
/// hides on a Mac, is kept in the scratchpad under sway or i3 while a bar
/// draws the item, and quits either way elsewhere.
pub(crate) fn closing_words(system: settings::System) -> String {
    let tray = "While it is on, footplate has an item in the desktop's tray, where a bar or a panel draws one: its icon says how many things wait, a click on it shows the window, and its menu lists the yards.";
    match system {
        settings::System::Mac => format!(
            "While it is on, closing the window hides footplate, which goes on following its yards: its item in the menu bar says what waits and shows it again, as a click on its icon in the dock does. {} quits. Off, there is no item and closing quits.",
            spell("secondary-q", true)
        ),
        settings::System::Sway => format!(
            "{tray} Closing the window then keeps it in the scratchpad, and footplate goes on following its yards; {} quits. Off, or with no bar that draws it, closing quits.",
            spell("secondary-q", false)
        ),
        _ => format!("{tray} Off, there is no item."),
    }
}

/// The notes the microphones' rows carry, one for each in order: the host's
/// id where another is called the same, so that the two are told apart, and
/// none where the name says it all.
fn microphone_notes(inputs: &[Input]) -> Vec<SharedString> {
    let same = |name: &str| {
        inputs
            .iter()
            .filter(|input| input.description == name)
            .count()
    };
    inputs
        .iter()
        .map(|input| match same(&input.description) > 1 {
            true => input.id.clone().into(),
            false => SharedString::default(),
        })
        .collect()
}

/// The three looks side by side, `{code} {name}` each, `chosen` the one
/// that stands.
fn look_segments(
    code: &str,
    chosen: Look,
    on: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let ids = Look::ALL.map(|look| format!("{code} {}", look.name()));
    let segments: Vec<_> = ids
        .iter()
        .zip(Look::ALL)
        .map(|(id, look)| (id.as_str(), look.title(), None))
        .collect();
    let at = Look::ALL
        .iter()
        .position(|look| *look == chosen)
        .unwrap_or(0);
    segmented(code, &segments, at, on).into_any_element()
}

/// The room over and under a list row's words, in pixels: with one line of
/// a label the row is [`ROW_ONE`] high.
const ROW_PAD: f32 = 7.;

/// The shell of one row of the list column: its width and padding, the open
/// row's fill, and a fainter one where the pointer is or presses (hover drawn
/// apart from selection, so exactly one row ever reads open). It stands
/// [`ROW_ONE`] high at the least; a caller of two lines says [`ROW_TWO`].
/// `id` is its element id and its debug selector. What the
/// row says and what a press does are the caller's: the crew's and the yard's
/// rows through [`Footplate::row`], the Agents view's entries by theirs.
pub(crate) fn row_shell(id: String, chosen: bool, palette: Palette) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .mx(px(LIST_INSET))
        // A gap above and below, so that a chosen row's fill and a hovered
        // row's stand apart from the rows beside them.
        .my(px(1.))
        .min_h(px(ROW_ONE))
        .px(px(ROW_SIDE))
        .py(px(ROW_PAD))
        .rounded(px(RADIUS_CONTROL))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .when(chosen, |el| el.bg(palette.open))
        .hover(move |style| style.bg(palette.under_pointer(chosen)))
        .active(move |style| style.bg(palette.open))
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
pub(crate) const YARD_LOG: &str = "Yard Notices";

/// The window's own row's name in the list: mail to oneself.
pub(crate) const YOUR_NOTES: &str = "Your Notes";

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
        this.open_kept_rail();
        this.reopen(cx);
        #[cfg(debug_assertions)]
        if let Ok(state) = std::env::var("FOOTPLATE_SHOT") {
            // A screenshot shows the key hints as a Mac's default has them,
            // whatever system draws it and whichever build (a test build's
            // stand-in draws them, and the picture harness is one): the
            // key-hints state alone stands them on. A debug build's alone.
            this.means.hints = shot_hints(&state);
            // The switches a picture of any state takes (shot.rs), over
            // what the state itself has. A unix build's, as the shots are.
            #[cfg(unix)]
            shot_switched(crate::shot::switches(), &mut this.settings, &mut this.means);
            // A screenshot state that opens the settings (shot.rs): a debug
            // build's alone, on the section the state names.
            if let Some(section) = shot_section(&state) {
                this.settings_open = true;
                this.settings.section = section;
            }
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
        // The form of a yard's first line opens over the Overview once the
        // switch has found the yardr that makes it.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("lines-no-flow-form") {
            this.build_new_line_pending = true;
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
        // The add-yard shot is what "Add Yard…" opens, over a yard that
        // answers. A debug build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("add-yard") {
            this.open_add_yard(window, cx);
        }
        // The answered shot stands with a way's fields open and filled,
        // over the yard that answered under them. A debug build's alone, as
        // above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("answered") {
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
            // Or the question before it is taken off the list, as it is asked
            // where this device has a token of it and words are not sent.
            if std::env::var("FOOTPLATE_SHOT_STEP").as_deref() == Ok("remove") {
                let listed = this.settings.yard("far");
                this.yard_removing =
                    listed.map(|yard| super::yards::removal(yard, (true, false), true));
            } else {
                this.adding = Some(Adding::Rename("far".to_string()));
                this.yard_name
                    .update(cx, |input, cx| input.set_value("far", window, cx));
            }
        }
        // The setup shot is step 2 of setting up a yard here, posed: no
        // yard answers, and the first run stands at the yard's form. The
        // setup-blocked shot is that first run at its folder step, beside a
        // yard that answers. A debug build's alone, as above, and one with a
        // socket: the shots are taken against a fake yard at one.
        #[cfg(all(debug_assertions, unix))]
        if let Ok(state @ ("setup" | "setup-blocked")) = std::env::var("FOOTPLATE_SHOT").as_deref()
        {
            let first_run = cx.new(|cx| {
                let mut first_run = FirstRun::shot_step2(
                    this.means.clone(),
                    &this.env.socket,
                    &this.name,
                    &this.selection,
                    this.handle,
                    window,
                    cx,
                );
                if state == "setup-blocked" {
                    first_run.step = Step::Depot;
                }
                first_run
            });
            // A second yard is listed, so that the top line names this one.
            if std::env::var("FOOTPLATE_SHOT_STEP").as_deref() == Ok("yards") {
                let far = settings::Yard::far("far", "https://127.0.0.1:1", "yard-far.token");
                this.settings.yards.push(far);
            }
            // Left at the login, over the stopped yard it made.
            match std::env::var("FOOTPLATE_SHOT_STEP").as_deref() {
                Ok("left") => this.first_run_left = Some(first_run),
                _ => this.first_run = Some(first_run),
            }
        }
        // The setup-terminal shot is the step that asks whether the PATH
        // line goes in the shell's file, posed on a zsh with nothing read
        // or written. A debug build's alone, and with a socket, as above.
        #[cfg(all(debug_assertions, unix))]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("setup-terminal") {
            let first_run = cx.new(|cx| {
                FirstRun::shot_terminal(
                    this.means.clone(),
                    &this.env.socket,
                    &this.name,
                    &this.selection,
                    this.handle,
                    window,
                    cx,
                )
            });
            this.first_run = Some(first_run);
        }
        // The setup-login shot is the login's step at a device sign-in: the
        // page to open, the note before it, and the code to type there. A
        // debug build's alone, and with a socket, as above.
        #[cfg(all(debug_assertions, unix))]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("setup-login") {
            let first_run = cx.new(|cx| {
                FirstRun::shot_login(
                    this.means.clone(),
                    &this.env.socket,
                    &this.name,
                    &this.selection,
                    this.handle,
                    window,
                    cx,
                )
            });
            this.first_run = Some(first_run);
        }
        // The setup-other shot is the step that lists what the machine has,
        // posed with a claude on PATH that is not Claude Code and the fetched
        // one standing behind it, with nothing read or fetched. The
        // setup-linux and setup-copy shots are the same step on a Linux box:
        // herdr with its one-click install, and herdr where yardr pins no
        // file for the machine, with its command to copy, after a click on
        // "copy". The setup-agents shots are the step as a Mac with git and
        // herdr has it, before the person says which agent they have: with
        // none installed, and with one of the four and opencode. A debug
        // build's alone, and with a socket, as above.
        #[cfg(all(debug_assertions, unix))]
        if let Ok(
            state @ ("setup-other"
            | "setup-linux"
            | "setup-copy"
            | "setup-agents"
            | "setup-agents-installed"),
        ) = std::env::var("FOOTPLATE_SHOT").as_deref()
        {
            use crate::shot::{agents_doctor, linux_doctor, other_doctor};
            let (doctor, chosen, said) = match state {
                "setup-linux" => (linux_doctor(true), None, None),
                "setup-copy" => (linux_doctor(false), None, Some("Copied.")),
                "setup-agents" => (agents_doctor(&[]), None, None),
                "setup-agents-installed" => (agents_doctor(&["claude", "opencode"]), None, None),
                _ => (other_doctor(), Some("claude"), Some("herdr is installed.")),
            };
            let first_run = cx.new(|cx| {
                FirstRun::shot_needs(
                    this.means.clone(),
                    &this.env.socket,
                    &this.name,
                    &this.selection,
                    this.handle,
                    doctor,
                    chosen,
                    said,
                    window,
                    cx,
                )
            });
            this.first_run = Some(first_run);
        }
        // The setup-no-git shot is the step that asks for a folder, posed at
        // a git repository on a Linux box without git. A debug build's alone,
        // and with a socket, as above.
        #[cfg(all(debug_assertions, unix))]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("setup-no-git") {
            let first_run = cx.new(|cx| {
                FirstRun::shot_no_git(
                    this.means.clone(),
                    &this.env.socket,
                    &this.name,
                    &this.selection,
                    this.handle,
                    crate::shot::linux_doctor(true),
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
            Ok("switcher") | Ok("switcher-shut") | Ok("switcher-many") | Ok("switcher-member")
        ) {
            let open = this
                .settings
                .yards
                .iter()
                .position(|yard| yard.name == this.yard)
                .unwrap_or(0);
            this.switching = Some(open);
            this.stand_finder(window, cx);
        }
        // The keys shot opens with the cheatsheet standing over the
        // card, as `?` leaves it. A debug build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("keys") {
            this.show_keys = true;
        }
        // The usage panel hangs from the rail once the rings stand there.
        #[cfg(debug_assertions)]
        if let Ok("rail-usage" | "rail-usage-kept") = std::env::var("FOOTPLATE_SHOT").as_deref() {
            this.usage_open = true;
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
        let in_view = self.front && !self.row_covered() && !self.context_paged();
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
                        let several = this.several_yards();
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
    /// its menu, the switcher's list, Go to…, the usage panel, the window's own
    /// menu and the cheatsheet. A form in a dialog, which may hold words, stays and keeps the focus it had, with what was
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
                    let in_form =
                        (this.form_over() && this.search.is_none() && this.about.is_none())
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
                        this.shut_about(cx);
                        close_dialog(window, cx);
                    }
                    this.shut_picture_menu(cx);
                    this.shut_image(window, cx);
                    this.shut_go_to(window, cx);
                    if this.app_menu.is_open() {
                        this.shut_app_menu(window, cx);
                    }
                    this.usage_open = false;
                    this.switching = None;
                    this.show_keys = false;
                    if let Some(row) = row {
                        this.show_row(row, window, cx);
                    } else if !this.pairing {
                        // Again, as `switch_to` did: shutting the box or a
                        // picture gave the focus to what had it before them.
                        window.focus(&this.line.focus_handle(cx), cx);
                        if this.model.is_some() {
                            this.focus_row(window, cx);
                        }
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
        let gone = |name: &String, held: &mut Held| !goes_on(name, &held.entry, &held.client);
        let gone: Vec<_> = self.held.extract_if(gone).collect();
        for (name, held) in gone {
            self.keep_picks(&name, held.model.as_ref());
        }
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

    /// The yard called `name` is followed no longer as it was, and `model` is
    /// what was read of it: what was chosen on its cards, with the writes that
    /// got no answer, is kept beside the words that were typed there, for when
    /// it is read anew. Of one that was not read since it was last opened anew,
    /// what was kept then stands.
    fn keep_picks(&mut self, name: &str, model: Option<&Model>) {
        if let Some(model) = model {
            self.kept_picks.insert(name.to_string(), model.picks());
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
        if let Some(held) = self.held.remove(&yard) {
            self.keep_picks(&yard, held.model.as_ref());
        }
        let keep = self.yard != yard;
        self.leave_yard(&yard, keep, cx);
        let held = self.begin(&yard, None, opening, cx);
        self.put(held);
        self.switch_reset();
        self.agents_reset(cx);
        self.telemetry_reset();
        // The Yard view stands on, at this yard's entries and none of its
        // rows, but for a stage of Routing's that this yard has too.
        self.leave_yards_page(cx);
        self.agents_row_to = self.agents_open;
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
        // The first run is of the yard that is left: it fills the window, and
        // would stand over the one that opens, whichever way that one came
        // (the switcher, or a yard added or removed in the settings).
        if let Some(first_run) = self.first_run.clone().filter(|_| yard != self.yard) {
            first_run.update(cx, |first_run, cx| first_run.leave(cx));
        }
        self.leave_yard(yard, keep, cx);
        self.put(held);
        self.arrive(cx);
        self.retarget_addresses(cx);
        self.switch_reset();
        self.agents_reset(cx);
        self.telemetry_reset();
        // The Yard view stands on, at this yard's entries and none of its
        // rows, but for a stage of Routing's that this yard has too.
        self.leave_yards_page(cx);
        self.agents_row_to = self.agents_open;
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
            commenting: false,
        };
        // A save made by an earlier following may never be answered: the
        // editor kept for the yard waits for it no longer.
        if let Some(edit) = self.kept_edits.get_mut(yard) {
            edit.sending = false;
        }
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
        // yard's screen. The comments typed and not sent are kept.
        let commenting = self.pages.sending;
        let drafts = self.page_drafts(cx);
        if !drafts.is_empty() {
            self.kept_page_drafts.insert(self.yard.clone(), drafts);
        }
        let on = std::mem::take(&mut self.pages.comment_on);
        if !on.is_empty() {
            self.kept_comment_on.insert(self.yard.clone(), on);
        }
        // The place itself stands on, and reads the next yard's
        // ([`Footplate::sync_pages`]).
        self.pages = super::pages::Pages {
            open: self.pages.open,
            window_hidden: self.pages.window_hidden,
            ..super::pages::Pages::default()
        };
        self.pages.drafts = self.kept_page_drafts.remove(to).unwrap_or_default();
        self.pages.comment_on = self.kept_comment_on.remove(to).unwrap_or_default();
        self.panel.reset();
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
            self.keep_typed(&typed_in, None, cx);
        } else if self.model.is_some()
            && self.mode() == Mode::Decisions
            && let Some(kept) = self.places.get_mut(&self.yard)
        {
            // Decide with no card open, as in `set_mode`.
            kept.rows[Mode::Decisions.index()] = None;
            kept.open = None;
        }
        // Lines is left with the yard, which may be come back to in another
        // place: what was seen until now is no news there.
        if keep
            && self.mode() == Mode::Timetable
            && let Some(model) = self.model.as_mut()
        {
            let looked = model.timetable_visited(false);
            let yard = self.yard.clone();
            self.set(self.settings.clone().with_timetable_seen(&yard, looked), cx);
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
        self.drawer = None;
        self.depot_panel = None;
        self.inspector.line_return = None;
        self.bead_full = false;
        self.context = None;
        // So do a session's screen, which would ask the next yard for a
        // session of that name, and a picture. The keys go by the row of the
        // yard shown next, and not back to what they were opened from.
        self.screen_open = None;
        self.image_open = None;
        self.picture_menu = None;
        // Its Decide opens on what waits, and not on the list this one was
        // left on.
        self.decide_section = super::decide::DecideSection::Waiting;
        self.decide_parked_all = false;
        self.keep_inline_words(cx);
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
        // An open editor names a stage file or a prompt of the yard that is
        // left: it goes with it, and with what is typed in it. A save on its
        // way is answered there (`save_answered_away`), and is not sent a
        // second time before it is; a yard followed no longer may not answer.
        let edit = self.stage_edit.take().filter(|edit| edit.changed(cx));
        if let Some(mut edit) = edit {
            edit.sending &= keep;
            self.kept_edits.insert(self.yard.clone(), edit);
        }
        self.stage_edit = self.kept_edits.remove(to);
        self.drafts.turn_to(to);
        // The approval's code and QR are for the screen the person is
        // leaving, not a yard to hold for later. A selected code is part
        // of the same sitting and goes with it.
        if self.approval_pairing.take().is_some() {
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
        // A selection over a sign-in code goes with the code, which is not
        // kept for the yard's return.
        if self.model.as_ref().is_some_and(|m| m.codes_read() > 0) {
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
        let on_screen = self.asks_on_screen();
        if !on_screen.is_empty() {
            let typed_on = self.typed_on.entry(self.yard.clone()).or_default();
            typed_on.extend(on_screen);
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
            commenting,
        };
        let from = std::mem::replace(&mut self.yard, to.to_string());
        // The window before it had a yard has none to hold.
        if keep && !from.is_empty() {
            if let Some(model) = was.model.as_mut() {
                model.leave();
            }
            self.held.insert(from, was);
        } else {
            self.keep_picks(&from, was.model.as_ref());
        }
        self.opening += 1;
        self.answer_wanted = None;
        self.filed_from = None;
        // An open screen is asked for again by itself, and the yard shown
        // next may have a session of the same name.
        self.screen_open = None;
        // Nor is the line at the foot, or the act it ends with, this yard's.
        self.crew_line = None;
        self.crew_act = CrewAct::default();
        self.switching = None;
        // What was found, and the words, are of the yard that is left.
        self.leave_search();
        self.away_details = false;
        self.images.clear();
        // An answer that comes after the yard is left is dropped (`ask`), so
        // a file on its way would read as fetched for good.
        self.copies.retain(|_, copy| *copy != SavedCopy::Fetching);
        self.ask_texts.clear();
        // Build's forms are of a line of the yard that is left.
        self.build_cmd = None;
        self.build_plus = None;
        self.build_pick_to = None;
        self.build_rename = None;
        self.build_worker = None;
        self.build_new_line = None;
        self.build_undo = None;
        self.build_file_said = None;
        self.build_return = None;
        self.usage_open = false;
        self.build_delete = None;
        self.source_details = None;
        self.line_sheet = None;
        self.mending = None;
        self.grant_asked = None;
        self.agents_prompt = None;
        self.repo_opening = None;
        self.stage_proposal = None;
        self.stage_saved = None;
        self.line_filing = false;
        self.line_served_marks.clear();
        self.line_served_sending = None;
        self.line_filed = None;
        self.back_position = None;
        // The row kept in place for older mail, and the view that moves back
        // to it, were of the conversation of the yard just left.
        self.anchor = None;
        self.settle = None;
        // A paging request and its scroll position belonged to the yard
        // just left; a returning yard may need to ask for the same page.
        self.older_at = None;
        self.inline_held = None;
        self.set_line(String::new(), cx);
        // The next yard may have an ask of the same bead and number.
        self.forget_secret(cx);
        self.secret_for = None;
        self.secret_wants = None;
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
        self.pages.sending = held.commenting;
        self.down = held.down.take();
        self.away = held.away;
        self.said = held.said.take();
        self.approving = held.approving.take();
        self.approve_elsewhere = std::mem::take(&mut held.approve_elsewhere);
        self.refused = std::mem::take(&mut held.refused);
        self.ask_generation = held.ask_generation;
        self.returns_read = held.returns_read.take();
    }

    /// The yard that was held is shown: in the rail's mode, on the row that
    /// mode was left on there, where that is still there, and the line
    /// has what was typed in it. A yard that has not answered yet has
    /// none, and is shown when it does ([`Footplate::told`]).
    pub(crate) fn arrive(&mut self, cx: &mut Context<Self>) {
        let mode = self.mode();
        let kept = self.places.get(&self.yard).cloned().unwrap_or_default();
        let covered = self.talk_covered();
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
            kept.departures,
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
        model.set_decided_filter(&typed);
        // Back on Timetable: it is looked at again, and the dot clears.
        let looked = (mode == Mode::Timetable).then(|| model.timetable_visited(true));
        if self.panel.plugin.is_some() && mode == Mode::Timetable {
            effects.extend(stand_under(model));
        }
        // As where the Yard view is opened: it shows what was last read of
        // this yard meanwhile.
        if self.agents_open && model.providers_offered() {
            effects.extend(model.ask_agents());
        }
        if let Some(late) = self.late.take() {
            model.notice = late;
        }
        let to = model.selected().cloned();
        if let Some(looked) = looked {
            let yard = self.yard.clone();
            self.set(self.settings.clone().with_timetable_seen(&yard, looked), cx);
        }
        self.returning = kept.returning(to.as_ref()).map(|at| (at, false));
        // The mode's list stands where it stood.
        let mut at = self.rows.offset();
        at.y = px(0.) - kept.list(mode);
        self.rows.set_offset(at);
        // Beside Build that is the draft to the yardmaster.
        let row = self.model.as_ref().and_then(Self::line_row);
        let typed = self.typed_for(row.as_ref());
        self.set_line(typed, cx);
        self.new_below = 0;
        self.scroll_to_newest();
        // A card that is to be put back where it stood is not told to its
        // top after that.
        if self.returning.is_none() {
            self.pane_to_top();
        }
        self.shown(cx);
        // A yard that is away is asked for nothing: what the row wants is
        // asked for when the yard is read again.
        if self.down.is_none() {
            self.pictures(cx);
            self.run(effects, cx);
        }
        // The key or the press that picked the yard answers nothing in it,
        // and on a card a digit picks and a letter acts: neither is typed.
        self.card_turns(None, cx);
        if (self.model.as_ref()).is_some_and(|m| m.selected_conversation().is_none()) {
            self.keys_from_line(cx);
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

    /// The rail's mode, whichever yard is open: the one the settings keep,
    /// chat where none was chosen.
    pub(crate) fn mode(&self) -> Mode {
        self.settings.rail.mode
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
                    Some(before) => before.resumed(state, self.settings.rail.mode),
                    None => {
                        let mut model = Model::new_aside(state);
                        let picks = self.kept_picks.remove(&yard);
                        let effects = picks.map(|picks| model.take_over(picks));
                        (model, effects.unwrap_or_default())
                    }
                };
                // The state was read open alone: the history is read whole,
                // in the background, where it was not yet, and arms the
                // return timer below once it is in.
                effects.extend(model.seed());
                effects.extend(model.read_waits());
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
                self.triage_up(session);
                self.run_in(session, effects, cx);
                // What the state read again says of a write that got no
                // answer when the yard was lost: what the window kept of
                // each it says was taken goes.
                self.settled(session, Vec::new(), cx);
                self.schedule_return_in(session, cx);
                // What arrived while the yard was away.
                self.tell(&yard, news, false, cx);
            }
            Update::Event(event) => {
                self.triage_heard(session, &event);
                self.change_in(session, cx, |m| m.event(&event))
            }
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
                self.triage_up(self.session);
                let (before_card, before_ask) = (self.answering(), self.open_ask());
                let before_sel = self.model.as_ref().and_then(|m| m.selected().cloned());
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
                // The row the line is typed in, which beside Build is the
                // yardmaster's conversation and not the open flow.
                let open = self.model.as_ref().and_then(Self::line_row);
                let fresh = self.model.is_none();
                // The yard was opened: in the rail's mode, on the row that
                // mode was left on there, where that is still there. A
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
                    self.set(self.settings.clone().with_mode(mode), cx);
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
                        // A context drawer whose row is gone goes with it.
                        if model.context().is_none() {
                            self.context = None;
                        }
                        (model, effects)
                    }
                    None => {
                        let (mut model, mut effects) = Model::new_returning(
                            state,
                            mode,
                            if forced_shot_mode.is_some() {
                                None
                            } else {
                                kept.row(mode).or(shot).or_else(|| {
                                    (mode == Mode::Timetable
                                        && self.settings.all_yards
                                        && self.several_yards())
                                    .then_some(Selected::AllYards)
                                })
                            },
                            kept.decided_expanded,
                            kept.quiet_expanded,
                            kept.departures,
                            kept.flow_view,
                            self.talk_covered(),
                        );
                        if let Some(picks) = self.kept_picks.remove(&self.yard) {
                            effects.extend(model.take_over(picks));
                        }
                        if self.panel.plugin.is_some() && mode == Mode::Timetable {
                            effects.extend(stand_under(&mut model));
                        }
                        (model, effects)
                    }
                };
                // As of a held yard: the history is read whole, in the
                // background, where it was not yet. A fold that stands open
                // from the start shows it once it is in.
                effects.extend(model.seed());
                effects.extend(model.read_waits());
                // And the providers, as of a held yard.
                effects.extend(model.ask_agents());
                model.fold_stages(&kept.folded_stages);
                #[cfg(all(debug_assertions, unix))]
                if fresh && crate::shot::view_open() {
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
                // An answer that another pick can replace, the words Esc
                // cleared from the open card, a parked bead's move, and words
                // whose question closed elsewhere, over the card that has them.
                #[cfg(debug_assertions)]
                if fresh {
                    let act = match std::env::var("FOOTPLATE_SHOT").as_deref() {
                        Ok("toast-answered") => model.decided_rows().first().map(|ask| {
                            let at = (ask.bead.clone(), ask.ask);
                            let said = format!("Answered: {}", ask.option_label);
                            (
                                said,
                                Some(at.clone()),
                                NoticeAct::Change {
                                    bead: at.0,
                                    ask: at.1,
                                },
                            )
                        }),
                        Ok("toast-undo") => Some((
                            "Draft cleared".to_string(),
                            None,
                            NoticeAct::Undo(model::Undo::Words {
                                bead: "yd-p1js".into(),
                                ask: 31590,
                                text: "Cut it, but count the rows again first.".into(),
                            }),
                        )),
                        Ok("toast-moved") => Some((
                            "Drop · Wish: show dependency-blocked beads on the board".to_string(),
                            None,
                            NoticeAct::Show(model::Show::Bead("yardr-blkd".into())),
                        )),
                        Ok("toast-kept") => {
                            self.set_line("Tonight, but not before ten.".to_string(), cx);
                            Some((
                                super::asks::WORDS_KEPT.to_string(),
                                None,
                                NoticeAct::Show(model::Show::Answer {
                                    bead: "bead-p".into(),
                                    ask: 21,
                                }),
                            ))
                        }
                        _ => None,
                    };
                    if let Some((said, last, act)) = act {
                        model.notice = model::Notice::done(said).with(act);
                        model.last_answered = last;
                    }
                }
                // The departures shot opens the arrivals pane under the
                // toggle: a debug build's alone, as the row above.
                #[cfg(debug_assertions)]
                if fresh && shot_departures() {
                    model.set_departures(true);
                }
                // A depot with nothing under way has no row while the quiet
                // ones are folded.
                #[cfg(debug_assertions)]
                if fresh
                    && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("lines-no-flow-depot")
                    && let Some(row) = shot_selected()
                {
                    model.toggle_quiet();
                    effects.extend(model.select(row));
                }
                // The filtered panel shots pick their head pill before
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
                model.set_decided_filter(&typed);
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
                    self.returning = kept.returning(model.selected()).map(|at| (at, false));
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
                        });
                    }
                    // The image-menu shot opens the menu a right press on
                    // the mail's picture opens, where the pointer would
                    // have stood on it, over the thread. A debug build's
                    // alone, as above, and a unix one's.
                    #[cfg(all(debug_assertions, unix))]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("image-menu") {
                        let (hash, _) = crate::shot::IMAGE_OPEN;
                        let (x, y) = crate::shot::IMAGE_MENU_AT;
                        let at = gpui::point(px(x), px(y));
                        self.open_picture_menu(hash.to_string(), String::new(), at, cx);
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
                    // it once the call answers, its notes and their
                    // pictures with it. A debug build's alone, as above.
                    #[cfg(debug_assertions)]
                    if matches!(
                        std::env::var("FOOTPLATE_SHOT").as_deref(),
                        Ok("drawer" | "lines-bead")
                    ) {
                        self.drawer = Some("yd-zulu".into());
                        self.inspector.side.tab = super::inspector::BeadTab::Activity;
                        effects.extend(model.read_bead("yd-zulu"));
                    }
                    // The bead that another yard has, beside its row.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("lines-away") {
                        self.drawer = Some("yd-r3".into());
                        effects.extend(model.read_bead("yd-r3"));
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
                    // A stage's beads, each with why it stands still.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("names-stage") {
                        self.context = Some(super::context::ContextOpen {
                            subject: crate::model::ContextSubject::Stage {
                                depot: "shop".into(),
                                flow: "starter.default".into(),
                                flow_type: "".into(),
                                stage: "new".into(),
                            },
                            tab: super::context::ContextTab::Beads,
                            served_open: false,
                            stage_whole: false,
                            prompt_whole: false,
                            role_whole: false,
                        });
                        effects.extend(model.open_context("shop", "starter.default", "", "new"));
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
                    // The drift drawer's shot opens it on the store flow at
                    // new, on its Stage tab, as above: the file there was
                    // edited after the flow was copied from the repository.
                    // A debug build's alone, as above.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("line-stage-drift-drawer") {
                        self.context = Some(super::context::ContextOpen {
                            subject: crate::model::ContextSubject::Stage {
                                depot: "yardr".into(),
                                flow: "default".into(),
                                flow_type: "".into(),
                                stage: "new".into(),
                            },
                            tab: super::context::ContextTab::Stage,
                            served_open: false,
                            stage_whole: false,
                            prompt_whole: false,
                            role_whole: false,
                        });
                        effects.extend(model.open_context("yardr", "default", "", "new"));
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
                    // The board of a flow with more stages than the pane has
                    // room for, as a press opens it. A debug build's alone.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("lines-board-wide") {
                        effects.extend(model.set_flow_view(crate::model::FlowView::Board));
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
                            | "agents-usage"
                            | "agents-usage-kept"
                            | "agents-fresh"
                            | "agents-unstaged",
                        ) => self.agents_open = true,
                        Ok("grants") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Grants;
                        }
                        Ok("teammates-list" | "teammates-invite") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Teammates;
                        }
                        Ok("pairing" | "pairing-new" | "phone" | "edge-connect") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::PairPhone;
                        }
                        // The depot's settings over its page, once that is
                        // the open row, as a press on their button opens them.
                        Ok("lines-depot") => {
                            let view = cx.entity();
                            cx.defer(move |cx| view.update(cx, |v, cx| v.toggle_depot(cx)));
                        }
                        // OpenAI's row, whose groups are paused, with its
                        // "…" menu open: Turn on and Remove sign-in. A shot
                        // has no pointer to press it.
                        Ok("agents-menu") => {
                            self.agents_open = true;
                            self.providers_menu = Some("block word codex".to_string());
                        }
                        Ok("agents-groups") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Groups;
                        }
                        // The Pages sheet over the yardmaster's
                        // conversation, as a press on its item leaves it:
                        // its note box is made as the frame is drawn.
                        Ok(
                            "pages" | "pages-crew" | "pages-held" | "pages-edge" | "pages-deck"
                            | "pages-comment-on" | "pages-preedit" | "pages-checking"
                            | "pages-check-failed" | "pages-unread",
                        ) => {
                            self.pages.open = true;
                            self.read_pages(cx);
                            self.ask_view_as(cx);
                        }
                        // The held Providers frame's three states: Muse's ⋯
                        // menu open, as a press leaves it; Codex's off
                        // refused, as the yard's answer leaves it (its words
                        // the yard's own for a kind crew runs); and Kimi's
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
                                Err(crate::api::Error::Refused {
                                    code: "error".into(),
                                    message: "Codex is run by crew porter: move them to another harness first".into(),
                                }),
                            );
                            self.providers_failed =
                                Some(("codex".to_string(), crate::model::ProviderStep::Off));
                        }
                        Ok("agents-providers-remove") => {
                            self.agents_open = true;
                            self.providers_confirm = Some("kimi".to_string());
                        }
                        // The frame's two states: reviewers' ⋯ menu open, as
                        // a press would leave it, and kimi-builders' resume
                        // refused, as the yard's answer leaves it, since a
                        // shot has no pointer to press with.
                        Ok("agents-groups-menu") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Groups;
                            self.providers_menu = Some(super::agents::menu_key("reviewers"));
                        }
                        // The Edit panel's state: builders' panel open
                        // with its model changed, posed once the groups
                        // are read (`shot_group_edit`), as builders' limit
                        // just saved is.
                        Ok(
                            "agents-groups-edit"
                            | "agents-groups-edit-model"
                            | "agents-groups-new"
                            | "agents-groups-saved"
                            | "agents-prompt",
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Groups;
                        }
                        Ok("agents-groups-failed") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Groups;
                            self.agents_failed = Some((
                                "kimi-builders".to_string(),
                                "Kimi is not signed in on this machine.".to_string(),
                                false,
                            ));
                        }
                        // Decide's menu frame: the open card's ⋯ open, as a
                        // press would leave it.
                        Ok("decide-menu") => {
                            self.providers_menu = Some("decide footplate-s5b9".to_string());
                        }
                        // The unfolded queue shot stands with all parked
                        // beads shown, as pressing "N more" leaves it.
                        Ok("decide-unfolded") => self.decide_parked_all = true,
                        // The put-aside shots stand in Put aside, as a
                        // press on its row leaves it; the decline shot with
                        // the run card's Decline pressed, its words asked.
                        Ok("decide-aside" | "decide-aside-gone" | "toast-kept") => {
                            self.decide_section = super::decide::DecideSection::Aside;
                        }
                        Ok("decide-aside-decline") => {
                            self.decide_section = super::decide::DecideSection::Aside;
                            model.begin_decline("bead-p", 22);
                        }
                        // The card in a letter of a question whose decline was
                        // begun in Decide, and waits there.
                        Ok("inline-ask-declining") => model.begin_decline("yardr-n8ta", 41),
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
                            self.agents_entry = YardEntry::AgentsYou;
                        }
                        // The question before stopping, over the Yard view:
                        // two agents at work and two idle.
                        Ok("yard-stop") => {
                            self.agents_open = true;
                            self.switch_question = serde_json::from_str(
                                r#"{"confirm": true, "working": 2, "idle": 2, "agents": [
                                    {"kind": "bead", "name": "essays-1a2b", "stage": "new",
                                     "group": "builders", "state": "working"},
                                    {"kind": "crew", "name": "yardmaster",
                                     "state": "blocked"}]}"#,
                            )
                            .ok();
                        }
                        // A stop whose question found nobody at it.
                        Ok("yard-stop-let-go") => {
                            self.agents_open = true;
                            self.stop_let_go = Some(StopLetGo::of(self.yard.clone()));
                        }
                        // The Yard view's Depots: the form and the question
                        // stand once yardr listed them (`shot_depots`).
                        Ok(
                            "yard-depots" | "yard-depots-add" | "yard-depots-edit"
                            | "yard-depots-remove" | "yard-depots-far",
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Depots;
                        }
                        // The Yard view's Connection, of this machine's
                        // yard and of a far one behind the edge.
                        Ok("yard-connection" | "yard-connection-edge") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Connection;
                        }
                        // The Yard view's Telemetry, on and off.
                        Ok("yard-telemetry" | "yard-telemetry-off") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Telemetry;
                        }
                        // The Yard view's Start at login, off and on as
                        // the shot's yardr says.
                        Ok("yard-start-at-login" | "yard-start-at-login-on") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::StartAtLogin;
                        }
                        Ok("agents-routing") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Routing;
                        }
                        // The depots' pages, and one stage with its routes
                        // open, as presses would leave them.
                        Ok(
                            state @ ("agents-routing-lines"
                            | "agents-routing-both"
                            | "agents-routing-stage"
                            | "agents-routing-failed"
                            | "agents-routing-none"),
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Routing;
                            self.routing_depot = Some("footplate".to_string());
                            if state == "agents-routing-stage" {
                                let at = ("footplate".to_string(), "/new".to_string());
                                self.routing_opened.insert(at);
                            }
                        }
                        Ok("names-routing") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Routing;
                            self.routing_depot = Some("shop".to_string());
                        }
                        // The Routing frame: stage new, the third band's
                        // ⋯ open, as a press would leave it.
                        // The route edit's shots: stage new, posed once
                        // the routes are read (`shot_route_edit`).
                        Ok(
                            "agents-routing-edit"
                            | "agents-routing-edit-pick"
                            | "agents-routing-add"
                            | "agents-routing-delete",
                        ) => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Routing;
                            self.agents_stage = Some("new".to_string());
                        }
                        Ok("agents-routing-new") => {
                            self.agents_open = true;
                            self.agents_entry = YardEntry::Routing;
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
                    // As any way to a page of the Yard view but a press on
                    // its row does.
                    self.agents_row_to = self.agents_open;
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
                            model.set_decided_filter("docs");
                            set_input_value(self.handle, &self.filter, "docs".to_string(), cx);
                        }
                    }
                    // The Change shot stands with the taken card's Change
                    // open, as its button leaves it. A debug build's alone.
                    #[cfg(debug_assertions)]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("decide-default-change") {
                        model.open_change("signalbox-cw5t", 9);
                    }
                    // The edge-connect shot stands on "Use It From Your Phone"
                    // as it waits for the approval, posed as yardr's first
                    // document leaves it: nothing is run and no page opens.
                    // A debug build's alone.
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
                self.card_turns(before_card, cx);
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
                // streams it. The screen-wide shot opens it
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
                ) {
                    self.screen_open = Some(super::screen::ScreenOpen::new(
                        crate::shot::SCREEN_OPEN.to_string(),
                        None,
                    ));
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("screen-wide") {
                        self.screen_scroll
                            .set_offset(gpui::point(px(-1_000_000.), px(0.)));
                    }
                    self.read_screen(cx);
                }
                // The yard answers: the away screen's details are shut,
                // for the next time it is away.
                self.away_details = false;
                // What is asked for a yard over the away screen stands on, with
                // the keys in it and what is typed: the yard opens under it.
                // Its line has the keys once that is left.
                if self.down.take().is_some() && self.adding_back.is_some() && !self.sheet_open() {
                    self.adding_back = Some(self.line.focus_handle(cx));
                }
                self.unreached.remove(&self.yard);
                if fresh {
                    // The yard was opened: the line has what was typed in
                    // the row that is open, before the yard was left.
                    if let (Some(model), Some(late)) = (self.model.as_mut(), self.late.take()) {
                        // Said over the window now, and not again on the
                        // yard's screen the next time it is away.
                        self.yard_said.take_if(|said| *said == late.text);
                        model.notice = late;
                    }
                    let to = self.model.as_ref().and_then(|m| m.selected().cloned());
                    self.typed_back(to.as_ref(), None, cx);
                    self.focus_first_row(cx);
                }
                // A yard just opened had no row open, so `turned` puts back
                // what is kept as well: it was taken above, and the line
                // stays as it is. The same row's card is another ask's where
                // its own was dealt with while the yard was away.
                let stands = self.model.as_ref().is_some_and(|m| {
                    m.selected() == before_sel.as_ref() && m.current_ask() == before_ask
                });
                if let (Some(Selected::Decided(bead, ask)), Some(model)) = (before_sel, &self.model)
                    && model.current_ask() == Some((bead, ask))
                {
                    self.decide_section = super::decide::DecideSection::Waiting;
                }
                let same = open == self.model.as_ref().and_then(Self::line_row);
                self.turned(open, before_ask.clone(), None, cx);
                if same {
                    self.ask_turned(before_ask, None, cx);
                }
                // As of a held yard: what the state read again says of a
                // write that got no answer settles it. Its words are with
                // their ask by now, as where the queue is read.
                let session = self.session;
                self.settled(session, Vec::new(), cx);
                // Its mail is read again: a card that was typed on is come back
                // to after that.
                self.card_due |= self.card_holds();
                // A yard read again moves nothing the person reads: only a
                // row that is not the one that stood there shows its newest,
                // or its card from the top. A yard just opened had none.
                if fresh || !stands {
                    self.new_below = 0;
                    self.scroll_to_newest();
                    // A card that is to be put back where it stood is not
                    // told to its top after that.
                    if self.returning.is_none() {
                        self.pane_to_top();
                    }
                }
                // What the yard did not give while it was away is asked for
                // again.
                self.images
                    .retain(|_, picture| matches!(picture, Picture::Here(_)));
                self.shown(cx);
                // The window starts with the keys in the line. On a card a
                // digit picks and a letter acts, and neither is typed.
                if fresh
                    && (self.model.as_ref()).is_some_and(|m| m.selected_conversation().is_none())
                {
                    self.keys_from_line(cx);
                }
                self.pictures(cx);
                self.run(effects, cx);
                self.schedule_return(cx);
                // The Pages place, where it stands, missed what the yard
                // said of its pages meanwhile.
                if !fresh {
                    self.pages_resumed(cx);
                }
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
                self.troubles_healed();
            }
            Update::Event(event) => {
                // A voice session in the conversation is given the other
                // side's mail as it arrives.
                self.voice_hears(&event);
                // The last filing mailed is given the yardmaster's answer
                // the same way.
                self.line_hears(&event);
                self.pages_hear(&event, cx);
                self.triage_heard(self.session, &event);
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
                self.screen_open = None;
            }
            Update::SignedOut(why) => {
                self.down = Some(why);
                self.away = Away::SignedOut;
                self.unreached
                    .insert(self.yard.clone(), session::SIGN_IN_AGAIN);
                self.switch_question = None;
                self.screen_open = None;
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
        let (before_card, before_ask) = (self.answering(), self.open_ask());
        let read_only = self.reads_only();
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
        // The sidebar beside a line's beads goes with the line, and with its
        // List and Board.
        if line_preview && (before_sel != after_sel || model.flow_view() == FlowView::Build) {
            self.drawer = None;
        }
        let after_row = Self::line_row(model);
        if let (
            Some(Selected::Conversation(name)),
            Some(Selected::Decision(_) | Selected::Bead(_)),
        ) = (&before_sel, &after_sel)
        {
            self.back_position = Some((name.clone(), before_span.map(|(_, newest)| newest)));
        }
        let returning_here = match (&before_sel, &after_sel) {
            (
                Some(Selected::Decision(_) | Selected::Decided(_, _) | Selected::Bead(_)),
                Some(Selected::Conversation(name)),
            ) => self.back_position.take().filter(|(back, _)| back == name),
            _ => None,
        };
        if before_sel != after_sel {
            // A bead opened from Lines is left with its row, and so are the
            // settings of a depot.
            if self.inspector.line_return.take().is_some() {
                self.bead_full = false;
            }
            self.depot_panel = None;
            // Another row is open than the one the yard was left on.
            self.returning = None;
            // And another than the card that was filed from a view.
            self.filed_from = None;
            // A bead open full width shuts the drawer: one bead view
            // shows.
            if matches!(&after_sel, Some(Selected::Bead(_))) {
                self.drawer = None;
            }
            // The context drawer follows what it stands on: a stage's
            // the Lines views, a member's its conversation. Leaving
            // them shuts it, here and in the model, whose Line read
            // belonged to the depot it stood on.
            let follows =
                (self.context.as_ref()).is_none_or(|open| open.subject.follows(after_sel.as_ref()));
            if !follows {
                self.context = None;
                model.shut_context();
            }
            // An ask that was put aside and is open again stands where it
            // stood, among the cards that wait.
            let came_back = match (&before_sel, &after_sel) {
                (Some(Selected::Decided(bead, ask)), Some(Selected::Decision(_))) => {
                    model.current_ask() == Some((bead.clone(), *ask))
                }
                _ => false,
            };
            if came_back {
                self.decide_section = super::decide::DecideSection::Waiting;
                // The pane takes it for no other card.
                let cards = model.decide_cards();
                let open = model.open_card(&cards);
                (self.decide_opened).set(open.map(|at| super::decide::card_key(&cards[at])));
            }
            // What arrived below while a decision or a page stood in its place.
            let meanwhile =
                returning_here.map(|(_, newest)| model.mails_after(newest.unwrap_or(0)));
            // The pointer's mark on a letter goes with the row. A letter
            // that is not drawn is told of no leave, so a pointer that
            // goes while the row is away would leave the mark standing,
            // and the bar would be over that letter when the row is open
            // again. Its emoji's mark goes with it, for the same reason.
            self.react_hover = None;
            match &after_sel {
                _ if came_back => {}
                Some(Selected::Decision(_))
                | Some(Selected::Decided(_, _))
                | Some(Selected::Grants)
                | Some(Selected::Teammates)
                | Some(Selected::Pairing)
                | Some(Selected::AllYards)
                | Some(Selected::Arrivals)
                | Some(Selected::Bead(_)) => {
                    self.pane_to_top();
                }
                // A scrolled conversation keeps its place. At the end,
                // a card may have grown from its preview while in Decide.
                _ if meanwhile.is_some() && !self.at_bottom() => {
                    self.new_below += meanwhile.unwrap_or(0);
                }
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
                        let newest = self.at_bottom() && !self.card_holds();
                        if self.bottom_pending || newest {
                            self.scroll_to_newest();
                        } else {
                            // New mail below a view that stands scrolled
                            // up, or at a card that has the keys: the view
                            // does not move by itself, and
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
        self.card_turns(before_card, cx);
        // It is answered again, with keys that did nothing a moment ago: what is
        // typed on was meant for the field that was gone.
        if read_only && !self.reads_only() {
            self.card_shows(cx);
        }
        self.turned(before_row, before_ask.clone(), window.as_deref_mut(), cx);
        if before_sel == after_sel {
            self.ask_turned(before_ask, window.as_deref_mut(), cx);
        }
        // The selection leads and the mode follows: a row of another mode
        // opens its mode, and the window remembers it. The row left is the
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
                    self.set(self.settings.clone().with_mode(to), cx);
                }
            }
        }
        if before_sel != after_sel && self.several_yards() {
            let all_yards = self.model.as_ref().is_some_and(Model::all_yards_chosen);
            if self.settings.all_yards != all_yards {
                let mut settings = self.settings.clone();
                settings.all_yards = all_yards;
                self.set(settings, cx);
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
        !self.bottom_pending && !self.talk_covered() && self.mail_open() && !self.at_bottom()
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
        // But a card that has the keys stays where it is typed on.
        let follow = self.at_bottom() && self.anchor.is_none() && !self.card_holds();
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
        // Nor is one at its newest where a card held it that is above that now.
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
            if let Some((_, newest, held)) = self.stood.filter(|(was, _, _)| *was != size) {
                if newest && !(held && self.newest_hides_card()) {
                    self.scroll_to_newest();
                }
                self.card_due |= held;
            }
            let newest = self.bottom_pending || self.at_bottom();
            self.stood = Some((size, newest, self.card_holds()));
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
            | Selected::AllYards
            | Selected::Arrivals
            | Selected::Line(_)
            | Selected::Flow(_, _, _)
            | Selected::NoLine
            | Selected::Bead(_) => px(0.) - self.decision.offset().y,
        };
        let model = self.model.as_ref();
        kept.open = Some(row.clone());
        kept.rows[mode.index()] = Some(row);
        kept.lists[mode.index()] = (px(0.) - self.rows.offset().y).max(px(0.));
        kept.off = off.max(px(0.));
        kept.expanded = model.map(|m| m.expanded().clone()).unwrap_or_default();
        kept.texts = model.map(|m| m.texts().clone()).unwrap_or_default();
        kept.decided_expanded = model.is_some_and(Model::decided_expanded);
        kept.quiet_expanded = model.is_some_and(Model::quiet_expanded);
        kept.departures = model.is_some_and(Model::departures);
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
            Selected::AllYards
            | Selected::Arrivals
            | Selected::Line(_)
            | Selected::Flow(_, _, _)
            | Selected::NoLine
            | Selected::Grants
            | Selected::Teammates
            | Selected::Pairing => true,
        };
        // Under a sheet nothing of the row is laid out, nor with a session's
        // screen in its place.
        if !here || self.talk_covered() {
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
            | Selected::AllYards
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
        if self.talk_covered() {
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
    /// or the yardmaster's stands beside Build or a group's prompt and has the
    /// focus. With the focus elsewhere they move the flow's pane, as they did
    /// before the column, or nothing: a jump gives the mail's line the keys,
    /// and what is typed for a prompt is not for the yardmaster.
    pub(crate) fn keys_move_mail(&self, window: &Window, cx: &App) -> bool {
        let open = self
            .model
            .as_ref()
            .is_some_and(|m| m.selected_conversation().is_some());
        !self.talk_covered()
            && self.mail_open()
            && (open && !self.sheet_open()
                || self.line.focus_handle(cx).is_focused(window)
                || self.inline_focused(window, cx).is_some())
    }

    /// The scroll of what is shown, where it is a scroll handle's: the open
    /// card's, the board's or the bead's, or the yard row's. A history list
    /// shares the pane's handle; none is shown under settings or for a
    /// conversation of mail, whose view is the list's.
    pub(crate) fn scrolled(&self) -> Option<&ScrollHandle> {
        if self.people_shown().is_some() {
            return Some(&self.people_scroll);
        }
        // The bead of Work's sidebar, and one over the whole pane. Work's own
        // columns are lists.
        if self.sheet() == Sheet::Work {
            self.drawer.as_ref()?;
            return Some(self.inspector.scroll(self.bead_full, &self.drawer_scroll));
        }
        if self.sheet_open() {
            return None;
        }
        if self.inspector.line_return.is_some() {
            return Some(self.inspector.scroll(self.bead_full, &self.decision));
        }
        // Build's track scrolls by itself, and the pages are its own where no
        // panel stands beside it.
        if self.model.as_ref().is_some_and(Model::building) && self.build_track_scrolls() {
            return Some(&self.build_scroll);
        }
        match self.model.as_ref()?.selected() {
            Some(Selected::Yard) => Some(&self.conversation),
            Some(
                Selected::Decision(_)
                | Selected::Waiting(_)
                | Selected::Decided(_, _)
                | Selected::Grants
                | Selected::Teammates
                | Selected::Pairing
                | Selected::AllYards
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
    /// lines, so the eye keeps its place; at an end the view stops. What
    /// stands pinned at the foot of Decide's pane covers the card, so a page
    /// ends there: none of a command is passed by unseen.
    pub(crate) fn page(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let line = window.line_height();
        if self.keys_move_mail(window, cx) {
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
        let view = shown.bounds();
        let high = match std::ptr::eq(shown, &self.decision) {
            true => px(self.command_floor()) - view.top(),
            false => view.size.height,
        };
        let step = (high - line - line).max(px(0.));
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

    /// What `from` was open, a decision's on its ask `at`. When another is
    /// now, what is typed stays with the conversation or the ask it was typed
    /// in, and the line has what was typed in the one that is open, if one is.
    /// Where none was open (decisions with nothing to decide), nothing is left
    /// to keep, and the line has what was kept for the one that is open now
    /// before whatever it holds.
    pub(crate) fn turned(
        &mut self,
        from: Option<Selected>,
        at: Option<(String, u64)>,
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
        self.keep_inline_words(cx);
        self.keep_typed(&from, at, cx);
        let text = self.typed_for(to.as_ref());
        self.set_line_in_window(text, window, cx);
    }

    /// The row is open still, and its card may be another ask's than
    /// `before`: the bead has several, and the person turned to one or the
    /// yard took one away. What is typed stays with the ask it was typed on,
    /// and the line has what was typed on the one that is open.
    fn ask_turned(
        &mut self,
        before: Option<(String, u64)>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let (Some(before), Some(now)) = (before, self.open_ask()) else {
            return;
        };
        if before == now {
            return;
        }
        let typed = self.line.read(cx).value().to_string();
        self.words_left(&before, &typed, cx);
        self.ask_words.insert(before, typed);
        let text = self.ask_words.remove(&now).unwrap_or_default();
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
    /// in: the conversation's draft, or the ask's words. `at` is the ask that
    /// was open, where the model has changed since: a bead whose question was
    /// dealt with elsewhere has it open no more, and its card keeps the words.
    pub(crate) fn keep_typed(
        &mut self,
        from: &Selected,
        at: Option<(String, u64)>,
        cx: &mut Context<Self>,
    ) {
        let typed = self.line.read(cx).value().to_string();
        match from {
            Selected::Conversation(name) => self.drafts.put_text(name, typed),
            Selected::Decision(bead) => {
                let open = at.filter(|(of, _)| of == bead).map(|(_, ask)| ask);
                let current = || self.model.as_ref()?.current_for(bead);
                if let Some(ask) = open.or_else(current) {
                    let at = (bead.clone(), ask);
                    self.words_left(&at, &typed, cx);
                    self.ask_words.insert(at, typed);
                }
            }
            Selected::Decided(bead, ask) => {
                self.ask_words.insert((bead.clone(), *ask), typed);
            }
            // The note for a parked bead's move stays with the bead, under
            // no ask: none has the number 0.
            Selected::Waiting(bead) => {
                self.keep_noted_move(bead, &typed);
                self.ask_words.insert((bead.clone(), 0), typed);
            }
            // The Lines details of a bead with moves end with the same
            // line: its note is the card's, kept the same way. A bead with
            // no moves draws no line to type in. Moves read for the page
            // alone are gone by the time it is left, so they are not asked.
            Selected::Bead(bead) => {
                self.keep_noted_move(bead, &typed);
                if !typed.is_empty() {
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
            | Selected::AllYards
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
        if open && !history {
            self.change_in(session, cx, Model::seek_provider_card);
        }
        self.invite_card_in(session, cx);
        if history {
            self.open_wanted_in(session, stamp, cx);
        }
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
        let view = self.agents_shown();
        // The usage panel's Sign In asks for one too, wherever it floats.
        let panel = self.usage_asked.is_some() && self.usage_shown();
        let Some(model) = self.model.as_mut() else {
            return;
        };
        if !view && !panel {
            model.drop_provider_card();
            return;
        }
        if let Some((bead, ask)) = model.provider_card_ready() {
            self.usage_open = false;
            self.open_card(bead, ask, cx);
            // It opens as the yard files it, whatever is pressed then.
            self.card_shows(cx);
            self.filed_from = view.then_some(model::Show::Providers);
            return;
        }
        // The one that stands may have been put aside: it opens from there.
        if let Some((bead, ask)) = model.provider_card_aside() {
            self.usage_open = false;
            let (view, handle) = (cx.entity().downgrade(), self.handle);
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    view.update(cx, |this, cx| {
                        this.open_answer(bead, ask, window, cx);
                        this.card_shows(cx);
                    })
                });
            });
        }
    }

    /// Opens an open ask's card in Decide, with the ask current, as a press
    /// on its row does: the sheet shuts, and the window keeps the keys.
    pub(crate) fn open_card(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        self.shut_sheets();
        self.decide_section = super::decide::DecideSection::Waiting;
        self.change(cx, |m| m.select(Selected::Decision(bead.clone())));
        self.select_ask(bead, ask, cx);
        self.row_to.set(true);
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

    /// Says a failure in yardr's words, as it printed them.
    pub(crate) fn notice_sent(&mut self, text: String, cx: &mut Context<Self>) {
        self.say_in(self.session, model::Notice::sent(text), cx);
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

    /// Esc cleared the words typed on the card of `ask` (0 for a parked
    /// bead's): the notice says so and has them back by its Undo. Blanks
    /// alone are no draft.
    pub(crate) fn draft_cleared(
        &mut self,
        bead: String,
        ask: u64,
        text: String,
        cx: &mut Context<Self>,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let undo = model::Undo::Words { bead, ask, text };
        self.say_in(
            self.session,
            model::Notice::done("Draft cleared".into()).with(NoticeAct::Undo(undo)),
            cx,
        );
    }

    /// The toast's button is pressed: the toast goes, and its act is done.
    /// One that cannot be done now stays, with its toast (`can_act`).
    pub(crate) fn press_notice_act(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let standing = self.model.as_ref().and_then(|m| m.notice.act.as_ref());
        if standing.is_some_and(|act| !self.can_act(act)) {
            return;
        }
        let Some(act) = self.model.as_mut().and_then(|m| m.notice.act.take()) else {
            return;
        };
        self.notice(String::new(), cx);
        self.perform_notice_act(act, window, cx);
    }

    /// Does what a notice offers, by the function that is its own. No key
    /// is sent, so it works in every view.
    pub(crate) fn perform_notice_act(
        &mut self,
        act: NoticeAct,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match act {
            NoticeAct::Undo(undo) => match undo {
                model::Undo::Flow(restore) => self.build_set_flow(*restore, true, cx),
                model::Undo::Worker(restore) => self.undo_worker(*restore, cx),
                model::Undo::Command(restore) => self.build_undo_cmd(*restore, cx),
                model::Undo::Runs(restore) => self.undo_runs(*restore, cx),
                model::Undo::Prompt(restore) => self.build_undo_prompt(*restore, cx),
                model::Undo::Line(restore) => self.undo_new_line(*restore, cx),
                model::Undo::LineGone(gone) => self.undo_delete_line(*gone, cx),
                model::Undo::LineNamed(named) => self.undo_rename_line(*named, cx),
                model::Undo::Group => self.undo_group_save(cx),
                model::Undo::Route => self.undo_route_save(cx),
                model::Undo::Depot => self.undo_depot_save(cx),
                model::Undo::Words { bead, ask, text } => {
                    self.draft_back(bead, ask, text, window, cx)
                }
            },
            NoticeAct::Change { bead, ask } => self.open_answer(bead, ask, window, cx),
            NoticeAct::Show(show) => match show {
                model::Show::Answer { bead, ask } => self.open_answer(bead, ask, window, cx),
                model::Show::Bead(bead) => self.select(Selected::Bead(bead), window, cx),
                model::Show::Providers => {
                    if !self.agents_shown() {
                        self.toggle_agents(window, cx);
                    }
                    self.agents_entry = YardEntry::Providers;
                    self.agents_row_to = true;
                    cx.notify();
                }
                model::Show::Teammates => self.show_people(&Selected::Teammates, window, cx),
            },
        }
    }

    /// A row whose controls the toast stands clear of. Use the actual
    /// buttons, including wrapped rows, pinned copies and inline cards.
    /// Nothing moves underneath when a toast arrives.
    pub(crate) fn clear_of_toast(&self, row: Div) -> Div {
        if self.model.as_ref().is_none_or(|m| m.notice.text.is_empty()) {
            return row;
        }
        let avoid = self.toast_avoid.clone();
        row.on_children_prepainted(move |bounds, _, _| avoid.borrow_mut().extend(bounds))
    }

    /// `block`, which the toast stands clear of where there is room over it
    /// ([`toast_place`]): what of it is in view, put in `kept`.
    pub(crate) fn past_toast(
        &self,
        block: impl IntoElement,
        kept: &std::rc::Rc<std::cell::RefCell<Vec<gpui::Bounds<Pixels>>>>,
    ) -> Div {
        let kept = kept.clone();
        let measure = gpui::canvas(
            move |bounds, window, _| {
                let seen = bounds.intersect(&window.content_mask().bounds);
                if seen.size.height > px(0.) {
                    kept.borrow_mut().push(seen);
                }
            },
            |_, _, _, _| {},
        );
        (div().relative().child(block)).child(measure.absolute().inset_0())
    }

    /// A foot that stays at a pane's end, which the toast stands clear of
    /// whole, its hairline and margins with it.
    pub(crate) fn foot_clear(&self, foot: impl IntoElement) -> Div {
        self.clear_of_toast(div().flex_none()).child(foot)
    }

    pub(crate) fn notice_toast(
        &mut self,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use super::metrics::CONTROL_H;
        use super::ui::{Level, button_bezel, button_plain, floating, outcome_glyph, tipped};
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
        let model = self.model.as_ref()?;
        let notice = &model.notice;
        let ink = notice_ink(notice, palette);
        // The toast's row stays aligned at its top, so that a long refusal
        // keeps its mark and its button beside its first line. The mark and
        // that line are centred in a button's height, whether the toast has
        // one or not. The words keep the same room under their last line,
        // so that they stand as far from the toast's foot as from its top.
        let line = select::line_of(TYPE_BODY);
        let first = rems(CONTROL_H / 16.);
        let mut words = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(rems(TYPE_BODY))
            .py((first - line) / 2.);
        if let Some(parts) = &notice.approval {
            words = words
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(parts.headline),
                )
                .child(
                    div()
                        .text_size(rems(TYPE_CODE))
                        .text_color(palette.text)
                        .when_some(select::mono(cx), |el, mono| el.font_family(mono))
                        .child(parts.command.clone()),
                )
                .when(!parts.result.is_empty(), |el| {
                    el.child(div().text_color(palette.faint).child(parts.result.clone()))
                });
        } else {
            words = words.child(super::words::notice_line(notice));
        }
        // One button at the trailing end: the act of what went well, and
        // Close on a fault.
        let button = match (&notice.act, notice.fault) {
            (_, true) => Some(
                tipped(
                    button_plain("toast close", "Close"),
                    "toast close",
                    ui::tip_of("Close", Some(spell("escape", MAC))),
                )
                .on_click(cx.listener(|this, _, _, cx| this.notice(String::new(), cx))),
            ),
            (Some(act), false) => {
                let last = (model.last_answered.as_ref()).filter(|_| model.last_answer_held());
                let button = button_bezel(act.selector(), act.label())
                    .disabled(!self.can_act(act))
                    .on_click(cx.listener(|this, _, window, cx| this.press_notice_act(window, cx)));
                Some(match act_tip(act, last, self.takes_back(window, cx), MAC) {
                    Some(tip) => tipped(button, act.selector(), tip),
                    None => button,
                })
            }
            (None, false) => None,
        };
        let widest = (window.viewport_size().width - px(2. * TOAST_GAP)).min(px(TOAST_WIDTH));
        let toast = floating(div().id("notice"), Level::Pop, palette)
            .debug_selector(|| "notice".into())
            .occlude()
            .flex()
            .items_start()
            .gap_2()
            .px_4()
            .py_3()
            .max_w(widest)
            .text_color(ink)
            .on_hover(cx.listener(|this, over, _, cx| this.hover_toast(*over, cx)))
            .child(
                if notice.fault {
                    div()
                        .debug_selector(|| "toast fault".into())
                        .child(Icon::new(IconName::TriangleAlert).size_4())
                } else {
                    div()
                        .debug_selector(|| "toast done".into())
                        .child(outcome_glyph(model::Outcome::Approved, LINE_MARK, ink))
                }
                .flex_none()
                .h(first)
                .flex()
                .items_center(),
            )
            .child(
                words
                    .id("toast words")
                    .debug_selector(|| "toast words".into())
                    .max_h(window.viewport_size().height / 3.)
                    .overflow_y_scroll(),
            )
            .children(button.map(|button| div().flex_none().ml_auto().pl_2().child(button)));
        // It drops in once for what it says. Its room is a box around it,
        // since the root of a layout has no margin to travel by.
        let mut toast = div()
            .child(motion::enter(
                toast,
                SharedString::from(format!("toast enters: {}", notice.text)),
                motion::Kind::Drop,
                motion::Side::Below,
                cx,
            ))
            .into_any_element();

        // Prepaint last so even a card opened by the same answer has
        // placed its buttons. Lift only when their rectangles intersect.
        let avoid = self.toast_avoid.clone();
        let (commands, links) = (self.toast_commands.clone(), self.toast_links.clone());
        let stands = self.toast_at.clone();
        Some(
            gpui::canvas(
                move |bounds, window, cx| {
                    let size = toast.layout_as_root(
                        gpui::size(
                            gpui::AvailableSpace::MaxContent,
                            gpui::AvailableSpace::MaxContent,
                        ),
                        window,
                        cx,
                    );
                    let at = toast_place(
                        bounds,
                        size,
                        &avoid.borrow(),
                        &commands.borrow(),
                        &links.borrow(),
                    );
                    stands.set(Some(gpui::Bounds::new(at, size)));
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
                Effect::Waits { from, until } => self.ask_in(
                    session,
                    cx,
                    move |client, _| client.waits_told(from, until),
                    move |this, told, cx| {
                        let Ok(told) = told else {
                            return;
                        };
                        this.change_in(session, cx, |m| {
                            m.waits_heard(&told);
                            Vec::new()
                        })
                    },
                ),
                Effect::Closes { from, until } => self.ask_in(
                    session,
                    cx,
                    move |client, _| client.closes_told(from, until),
                    move |this, told, cx| {
                        this.change_in(session, cx, |m| {
                            match told {
                                Ok(told) => m.finished_mut().events_told(&told),
                                Err(_) => m.finished_mut().events_failed(from, until),
                            }
                            Vec::new()
                        })
                    },
                ),
                Effect::FinishedBeads { beads } => self.ask_in(
                    session,
                    cx,
                    move |client, _| {
                        (beads.into_iter())
                            .map(|id| {
                                let read = client.bead(&id).ok();
                                (id, read)
                            })
                            .collect::<Vec<_>>()
                    },
                    move |this, read, cx| {
                        this.change_in(session, cx, |m| {
                            for (id, bead) in &read {
                                m.finished_mut().bead_told(id, bead.as_ref());
                            }
                            Vec::new()
                        })
                    },
                ),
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
                // Made as Routing shows a depot, and again where its line or
                // its routes changed.
                Effect::RoutingLine { depot, generation } => self.ask_in(
                    session,
                    cx,
                    {
                        let depot = depot.clone();
                        move |client, _| client.line(&depot)
                    },
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| {
                            match answered {
                                Ok(line) => m.routing_line_read(&depot, generation, line),
                                Err(err) => m.routing_line_failed(&depot, generation, &err),
                            }
                            Vec::new()
                        })
                    },
                ),
                // Made when the drawer or Build stands on a depot anew,
                // and again after a save, or where a flow changed.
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
                                    this.drop_stale_build_undo(&depot);
                                    this.build_line_follows(&depot);
                                    this.build_pick_follows(&depot);
                                    this.build_forms_follow(&depot, cx);
                                    this.stage_editor_follows(&depot);
                                    this.repo_line_read(&depot, cx);
                                    this.line_sheet_read(&depot, cx);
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
                Effect::ReadyStages { generation } => self.ask_in(
                    session,
                    cx,
                    move |client, _| client.ready_stages(""),
                    move |this, answered, cx| {
                        this.change_in(session, cx, |m| {
                            match answered {
                                Ok(rows) => m.ready_read(generation, rows),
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
                Effect::Limits { generation, groups } => self.ask_in(
                    session,
                    cx,
                    move |client, _| client.limits(&groups),
                    move |this, read, cx| {
                        this.change_in(session, cx, |m| {
                            m.limits_read(generation, read, chrono::Utc::now())
                        })
                    },
                ),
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
                                this.drop_lost_panels(cx);
                                #[cfg(debug_assertions)]
                                {
                                    this.shot_group_edit(cx);
                                    this.shot_group_prompt(cx);
                                }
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
                                this.drop_lost_panels(cx);
                                #[cfg(debug_assertions)]
                                {
                                    this.shot_group_prompt(cx);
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
                Effect::ProviderStep { kind, step } => self.ask_in(
                    session,
                    cx,
                    {
                        let kind = kind.clone();
                        move |client, me| {
                            client.provider_step(
                                &kind,
                                step.word(),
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
                            m.provider_step_read(&kind, step, answered)
                        });
                        this.provider_stepped(session, &kind, step, refused.is_some(), cx);
                        this.step_card_in(session, cx);
                    },
                ),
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
                                let follow = session == this.session
                                    && this.mail_open()
                                    && this.at_bottom()
                                    && !this.card_holds();
                                this.change_in(session, cx, |m| {
                                    m.bead_loaded(bead);
                                    Vec::new()
                                });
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
        // Where the attachment that kept it stands marked in the composer,
        // with the reason beside it, a notice over the mail would say it a
        // second time. A sheet over the conversation hides both.
        if here && shown && unsent.at.is_some() && !self.sheet_open() {
            cx.notify();
            return;
        }
        let whom = match here {
            true => at.to_string(),
            false => format!("{at} in {yard}"),
        };
        self.notice(format!("not sent to {whom}: {}", unsent.why), cx);
    }

    /// A press on a row of the list: it opens, and the list stays where it
    /// stands.
    pub(crate) fn row_pressed(
        &mut self,
        sel: Selected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(sel, window, cx);
        self.row_to.set(false);
    }

    /// Opens `sel`, whose row comes in view in the list, wherever it was
    /// opened from but the row itself ([`Footplate::row_pressed`]). A bead has
    /// no row of its own there.
    pub(crate) fn select(&mut self, sel: Selected, window: &mut Window, cx: &mut Context<Self>) {
        if YardEntry::of_people(&sel).is_some() {
            return self.show_people(&sel, window, cx);
        }
        if let Selected::Line(name) | Selected::Flow(name, ..) = &sel
            && self.model.as_ref().is_some_and(|m| {
                !m.quiet_expanded() && m.depot(name).is_some_and(|d| d.travelling == 0)
            })
        {
            self.toggle_quiet(cx);
        }
        self.shut_sheets();
        // An answer still waited for does not take the person from here.
        self.answer_wanted = None;
        self.row_to.set(!matches!(sel, Selected::Bead(_)));
        self.change_in_window(Some(window), cx, |m| m.select(sel));
        self.row_opened();
        self.card_opened();
        self.focus_row(window, cx);
    }

    /// The person opened a row: a line that is being made does not take them
    /// from the Overview, where that is the one.
    fn row_opened(&mut self) {
        let open = self.model.as_ref().and_then(Model::selected);
        self.overview_opened = open == Some(&Selected::Arrivals);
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
    /// the keys, and `x` marks a notice read; so it does where a sheet stands
    /// over the conversation, whose line is not in view.
    pub(crate) fn focus_row(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match self.model.as_ref().and_then(|m| m.selected_conversation()) {
            Some(_) if !self.sheet_open() => self.line.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
    }

    /// The line had the keys until the yard answered for the first time: they
    /// go by the row it opened on. What else has them by then, the settings'
    /// field or a dialog's, keeps them. Afterwards, since what the yard said
    /// comes with no window at hand.
    fn focus_first_row(&self, cx: &mut Context<Self>) {
        let (this, handle) = (cx.weak_entity(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| {
                    if this.line.focus_handle(cx).is_focused(window) {
                        this.focus_row(window, cx);
                    }
                })
            });
        });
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
                self.decide_section = super::decide::DecideSection::Waiting;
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
        // With a Decide card's ⋯ menu open, Copy is its Copy its id.
        if let Some(card) = self.decide_menu_card() {
            return self.decide_menu_act(&card, "copy", cx);
        }
        if let Some(text) = self.selection.read(cx).text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        }
    }

    pub(crate) fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        // Nothing moves under an open menu.
        if self.app_menu.is_open() || self.open_menu.is_some() {
            return;
        }
        // The editor's keys are its own, a stage file's or a prompt's: a text
        // is no list to step, and Tab in its field does nothing. Nor is
        // Build's command field's.
        if self.stage_field_focused(window, cx) || self.build_field_focused(window, cx) {
            return;
        }
        // The Yard view has a list of its own, the entries the window lists,
        // which a step moves between as it moves between a mode's rows: it
        // goes to the next or the previous, around the ends, and the view
        // stays open. Ahead of Build's check below, since what stands under
        // the view is not stepped.
        // On the Agent groups entry a step walks its bands first, whose
        // switches space pulls (look.md's key hint bar: `tab switch`).
        // In an Edit panel it goes to the panel's own controls.
        if self.agents_shown() && (self.group_panel_shown() || self.route_panel_shown()) {
            return super::agents::step_form(by > 0, window, cx);
        }
        if self.agents_shown() {
            return self.step_agents(by, cx);
        }
        // Work has no row to step, and what is under it is not in view.
        if self.sheet() == Sheet::Work {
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
        self.shut_sheets();
        let (mode, before) = (self.mode(), self.answering());
        self.change_in_window(Some(window), cx, |m| m.step_in(mode, by));
        self.row_opened();
        // With one row a step goes nowhere, and what stands may be a card that
        // opened by itself.
        if self.answering() != before {
            self.card_opened();
        }
        self.row_to.set(true);
        self.focus_row(window, cx);
    }

    /// Steps the rail to the tile `by` on from the open one, around the
    /// ends: the brackets, from anywhere. A step onto the Pages opens them
    /// and never shuts them, since the round holds them only where they are
    /// not the stop that shows.
    pub(crate) fn step_mode(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        match self.next_stop(by) {
            Stop::Work => self.show_work(window, cx),
            Stop::View(view) => self.show_view(view, window, cx),
            Stop::Pages if self.pages_shown() => {}
            Stop::Pages => self.toggle_pages(window, cx),
        }
    }

    /// Opens Work, over the place that shows: a bead opened from Lines goes
    /// back to its line first, so that the line is there as it was once Work
    /// is left.
    pub(crate) fn show_work(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.is_none() || self.sheet() == Sheet::Work {
            return;
        }
        if self.inspector.line_return.is_some() {
            self.return_to_line(window, cx);
        }
        self.shut_sheets();
        self.home_open = true;
        if let Some(model) = &mut self.model {
            model.finished_mut().refresh();
        }
        self.bead_full = false;
        self.depot_panel = None;
        self.sheet_changed(cx);
        window.focus(&self.focus.clone(), cx);
        cx.notify();
    }

    /// A press on the tile of `view`: it shows, and the list column comes
    /// back where the person hid it and the tile is the lit one, so that a
    /// pointer finds the way back too. In Build, which draws no list, the
    /// press shows the view as any other tile's does.
    fn press_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        let lit = !self.sheet_open() && self.rail_view() == view;
        if lit && self.settings.sidebar_hidden && self.sidebar_toggles() {
            return self.toggle_sidebar(cx);
        }
        self.show_view(view, window, cx);
    }

    /// Hides the list column, or shows it again, and keeps which.
    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let mut settings = self.settings.clone();
        settings.sidebar_hidden = !settings.sidebar_hidden;
        self.set(settings, cx);
        cx.notify();
    }

    /// Whether the list column gives the open context drawer its room, as the
    /// window was at the start of this frame.
    pub(crate) fn list_gives_way(&self) -> bool {
        (self.context_room).is_some_and(|room| room != ContextRoom::Beside)
    }

    /// Whether the open context drawer is a page, as the window was at the
    /// start of this frame: neither the list nor the pane is drawn.
    pub(crate) fn context_paged(&self) -> bool {
        self.context_room == Some(ContextRoom::Page)
    }

    /// Whether a list column stands beside the pane now. A context drawer
    /// with no room beside both has the list's, whatever the setting. Build has the
    /// yardmaster's conversation in its place where the window has the room
    /// for it, whatever the setting; the screen of a yard that is away and
    /// the first run of a yard that has not answered have none.
    pub(crate) fn list_stands(&self) -> bool {
        let place = self.sheet_open();
        let away = self.down.is_some() && !self.reconnecting();
        // Work and a bead over the whole pane have the list's room.
        let whole = self.bead_full && self.inspected_bead().is_some();
        // A session's screen has the room of the settings' list
        // (`Footplate::screen_place`).
        let screen = self.screen_open.is_some();
        match self.model.as_ref() {
            _ if screen && self.settings_open => false,
            _ if self.sheet() == Sheet::Work || whole && !place => false,
            _ if place => true,
            None => false,
            Some(_) if away || self.list_gives_way() => false,
            Some(model) if model.building() => model.beside(),
            Some(model) => list_shown(
                self.settings.sidebar_hidden,
                false,
                model.selected().is_none(),
            ),
        }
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
            if self.row_covered() {
                self.shut_sheets();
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
        let mut settings = self.settings.clone().with_mode(mode);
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
        self.shut_sheets();
        // A card under Put Aside whose ask waits again by now is among the ones
        // that wait.
        let aside = match &row {
            Some(Selected::Decided(bead, ask)) => Some((bead.clone(), *ask)),
            _ => None,
        };
        self.change_in_window(Some(window), cx, |m| m.show(mode, row));
        let waits = (self.model.as_ref()).and_then(Model::current_ask);
        if aside.is_some() && waits == aside {
            self.decide_section = super::decide::DecideSection::Waiting;
        }
        self.card_opened();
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
}

/// What Esc finds in the window, read once as it is pressed
/// ([`Footplate::leave_state`]): a field for each thing [`leave_step`] asks
/// after, in the order of its steps. One that begins `in_` says that the
/// keys are there; the rest say that a thing is open, which is not always
/// that it is in view: what a sheet covers, or a view that was left keeps,
/// is open still, and the table says where it is Esc's. Build's own are
/// read only while Build is in view: they wait there with what was typed.
/// Under a sheet or the Feedback form there is no parked bead and no open
/// card.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LeaveState {
    /// The window's own menu, where the system has no bar.
    pub app_menu: bool,
    /// The cheatsheet.
    pub keys: bool,
    /// The About card.
    pub about: bool,
    /// The question before a plugin is removed, in the settings.
    pub plugin_removal: bool,
    /// The question before a yard is taken off the list, in the settings.
    pub yard_removal: bool,
    /// The Feedback form.
    pub feedback: bool,
    /// What is asked for a yard, in its dialog.
    pub adding: bool,
    /// What is asked for a depot, in its dialog.
    pub depot_form: bool,
    pub new_group: bool,
    /// What is asked for beads with no flow, in its dialog.
    pub assign: bool,
    /// The form of a bead of All Yards, in its dialog.
    pub triage: bool,
    /// The search box, in its dialog.
    pub search: bool,
    /// A session's screen, in the place of the pane.
    pub screen: bool,
    /// The menu of a picture.
    pub picture_menu: bool,
    /// An image, over the window.
    pub image: bool,
    /// The question before the yard is stopped.
    pub stop_question: bool,
    /// The switcher's list.
    pub switcher: bool,
    /// Go to….
    pub go_to: bool,
    /// The form of a new line, in Build or over the Overview.
    pub crew_run: bool,
    pub new_line: bool,
    /// The form of Build's "+".
    pub build_plus: bool,
    /// The question before a stage of Build's is deleted.
    pub build_delete: bool,
    /// What is said of where the flow of Build is read from.
    pub line_source: bool,
    /// The field a stage of Build's is renamed in.
    pub build_rename: bool,
    pub build_worker: bool,
    /// The usage panel at the flow head's chip.
    pub usage: bool,
    /// The Teammates pane's Invite form.
    pub invite: bool,
    /// The editor of a group's prompt, in the Yard view.
    pub group_prompt: bool,
    /// The editor holds text that was typed, or its save is on its way.
    pub prompt_typed: bool,
    /// A group's Edit panel.
    pub group_edit: bool,
    /// A route's panel.
    pub route_edit: bool,
    /// The question before a route is deleted.
    pub route_delete: bool,
    /// The question before a depot is removed.
    pub depot_removal: bool,
    /// The question before one of the yard's switches is turned on.
    pub yard_switch: bool,
    /// The Yard view's Agents & you, where that switch is.
    pub agents_you: bool,
    /// A popover at a band of the Yard view: why a pull, a step or an undo
    /// did not go, or the question before a sign-in is removed.
    pub band_popover: bool,
    /// A ⋯ menu: the Yard view's, a yard card's in the settings or Decide's.
    pub menu: bool,
    /// The ⋯ menu of Decide's open card.
    pub card_menu: bool,
    /// A fault, in the window's toast.
    pub fault: bool,
    /// Another name typed in a yard's row, which the settings show.
    /// The line has the keys and answers a letter.
    pub answering: bool,
    pub yard_rename: bool,
    /// The settings.
    pub settings: bool,
    /// A connect to the edge that waits for its approval, in the Yard view.
    pub edge_connect: bool,
    /// The Yard view.
    pub yard: bool,
    /// The Pages sheet.
    pub pages: bool,
    /// The first run.
    pub first_run: bool,
    /// A decline that waits for its words.
    pub declining: bool,
    /// The history's filter.
    pub in_filter: bool,
    /// The review of a stage file's or a prompt's edit, in view, with the
    /// keys in it or in the window and its save not on its way.
    pub in_review: bool,
    /// The editor of a stage file or a prompt, or the name its review takes
    /// back.
    pub in_editor: bool,
    /// One of Build's fields.
    pub in_build_field: bool,
    /// A bead opened from Lines over the whole pane.
    pub from_line: bool,
    /// The bead of Work's sidebar over the whole pane.
    pub bead_full: bool,
    /// A depot's settings.
    pub depot_panel: bool,
    /// The bead drawer.
    pub drawer: bool,
    /// The context drawer.
    pub context: bool,
    /// The context drawer was opened from Routing.
    pub from_routing: bool,
    /// A card of the open conversation, or a field of it.
    pub in_inline_card: bool,
    /// The line editor, with no text being typed in it nor a menu open.
    pub line_edit: bool,
    /// One of Decide's history lists.
    pub history: bool,
    /// The parked bead whose moves are in view.
    pub parked: Option<String>,
    /// The bead and the ask of the open card.
    pub card: Option<(String, u64)>,
    /// The field of a secret.
    pub in_secret: bool,
    /// The field of a weighty card's number.
    pub in_number: bool,
    /// The line.
    pub in_line: bool,
    /// An option of the open card is picked.
    pub picked: bool,
    /// Words are typed in the line.
    pub words: bool,
}

/// How wide the question before stopping is, in pixels, and how high its
/// list of names stands at the most: eight lines and the room between them.
const STOP_WIDE: f32 = 340.;
const STOP_NAMES: f32 = 12.4;

/// What one press of Esc does: a step for each line of [`leave_step`], by
/// the name of what it leaves, which [`Footplate::perform_leave`] does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LeaveStep {
    AppMenu,
    Keys,
    About,
    PluginRemoval,
    YardRemoval,
    Feedback,
    /// What is asked for a depot.
    DepotForm,
    NewGroup,
    /// What is asked for beads with no flow.
    Assign,
    Triage,
    Search,
    Screen,
    PictureMenu,
    Image,
    StopQuestion,
    Switcher,
    GoTo,
    Usage,
    CrewRun,
    NewLine,
    BuildPlus,
    BuildDelete,
    LineSource,
    BuildRename,
    /// Another worker chosen for the picked stage and not saved.
    BuildWorker,
    Invite,
    /// The review of an edit, for the text it is of.
    Review,
    GroupPrompt,
    GroupEdit,
    RouteEdit,
    RouteDelete,
    DepotRemoval,
    YardSwitch,
    /// A connect to the edge that waits for its approval.
    EdgeConnect,
    BandPopover,
    Menu,
    /// A fault's toast, and with it what `then` leaves.
    Toast {
        then: Box<LeaveStep>,
    },
    /// The form in a yard's row of the settings that renames it.
    /// The letter the line answers is let go of, its words kept.
    Answering,
    YardRename,
    Settings,
    Yard,
    Pages,
    FirstRun,
    Adding,
    Declining,
    Filter,
    /// The field of an editor, or one of Build's.
    Field,
    /// A bead opened from Lines, for the line it was opened from.
    ToLine,
    /// The bead over the whole pane, for the sidebar.
    BeadFull,
    DepotPanel,
    Drawer,
    /// The drawer of a stage that was opened from Routing, for that.
    ToRouting,
    Context,
    InlineCard,
    /// The line editor, for the flow's list.
    LineEdit,
    History,
    Parked {
        bead: String,
    },
    Secret,
    Number,
    Line,
    Pick {
        bead: String,
        ask: u64,
    },
    Words {
        bead: String,
        ask: u64,
    },
    /// There is nothing to leave, or what there is is not Esc's to drop.
    Nothing,
}

/// What Esc leaves, by what stands in the window: the first of these lines
/// that holds, and that alone. What floats comes first, the nearest to the
/// person before what it stands on, then the sheet that stands in the
/// view's place, then what the view itself has open, and last the open
/// card's pick and its words.
pub(crate) fn leave_step(state: &LeaveState) -> LeaveStep {
    // Build is not in view under a sheet, and neither are its forms.
    let sheet = state.settings || state.yard || state.pages;
    match state {
        _ if state.app_menu => LeaveStep::AppMenu,
        _ if state.keys => LeaveStep::Keys,
        _ if state.about => LeaveStep::About,
        _ if state.plugin_removal && state.settings => LeaveStep::PluginRemoval,
        _ if state.yard_removal && state.settings => LeaveStep::YardRemoval,
        _ if state.feedback => LeaveStep::Feedback,
        // What is asked for a yard stands over all that is under it here.
        _ if state.adding => LeaveStep::Adding,
        _ if state.depot_form => LeaveStep::DepotForm,
        _ if state.new_group => LeaveStep::NewGroup,
        _ if state.assign => LeaveStep::Assign,
        _ if state.triage => LeaveStep::Triage,
        _ if state.search => LeaveStep::Search,
        _ if state.picture_menu => LeaveStep::PictureMenu,
        _ if state.image => LeaveStep::Image,
        _ if state.stop_question => LeaveStep::StopQuestion,
        _ if state.switcher => LeaveStep::Switcher,
        _ if state.go_to => LeaveStep::GoTo,
        // The usage panel floats over the form that stood when it opened.
        _ if state.usage => LeaveStep::Usage,
        // A session's screen stands in the place of all that follows.
        _ if state.screen => LeaveStep::Screen,
        // What a crew member is to switch to, over its conversation.
        _ if state.crew_run => LeaveStep::CrewRun,
        _ if state.new_line && !sheet => LeaveStep::NewLine,
        _ if state.build_plus && !sheet => LeaveStep::BuildPlus,
        _ if state.build_delete => LeaveStep::BuildDelete,
        _ if state.line_source && !sheet => LeaveStep::LineSource,
        _ if state.build_rename && !sheet => LeaveStep::BuildRename,
        _ if state.build_worker && !sheet => LeaveStep::BuildWorker,
        // The Teammates pane's Invite form shuts first, filing nothing.
        _ if state.invite => LeaveStep::Invite,
        // A card in the conversation beside a group's prompt is left for that
        // conversation's line, as beside Build: the prompt stands.
        _ if state.group_prompt && state.in_inline_card => LeaveStep::InlineCard,
        // The review of an edit goes back to the text, as its Back to Edit
        // does: nothing typed is dropped.
        _ if state.in_review => LeaveStep::Review,
        // A group's prompt editor shuts where nothing is typed in it, and
        // the view stays; text typed there is Cancel's to drop.
        _ if state.group_prompt && state.prompt_typed => LeaveStep::Nothing,
        _ if state.group_prompt => LeaveStep::GroupPrompt,
        // A group's Edit panel shuts first, with nothing saved, and the view
        // stays.
        _ if state.group_edit && state.yard => LeaveStep::GroupEdit,
        // So does a route's, and its Delete popover, sending nothing.
        _ if state.route_edit && state.yard => LeaveStep::RouteEdit,
        _ if state.route_delete && state.yard => LeaveStep::RouteDelete,
        // And the question before a depot is removed.
        _ if state.depot_removal && state.yard => LeaveStep::DepotRemoval,
        // A switch's confirm shuts first, sending nothing, and the
        // view stays.
        _ if state.yard_switch && state.agents_you => LeaveStep::YardSwitch,
        // A refused pull's popover shuts first, and the view stays; so
        // does a confirm's.
        _ if state.band_popover && state.yard => LeaveStep::BandPopover,
        // A Providers row's menu counts while the view stands, and a yard
        // card's while the settings do: a mode that shut the view leaves
        // its state behind, and an esc is not its.
        _ if (state.menu && (state.yard || state.settings)) || state.card_menu => LeaveStep::Menu,
        // A menu or confirmation owns Esc first. Dismissing a toast
        // must still let Esc leave a field and forget any secret, but
        // must not also discard a card's pick or draft.
        _ if state.fault => LeaveStep::Toast {
            then: Box::new(match state.in_secret || state.in_line {
                // A refused reply has both: its letter waits for the next Esc.
                _ if state.answering => LeaveStep::Nothing,
                true => leave_step(&LeaveState {
                    fault: false,
                    ..state.clone()
                }),
                false => LeaveStep::Nothing,
            }),
        },
        // The letter the line answers, before the words: they stay.
        _ if state.answering => LeaveStep::Answering,
        // Another name typed in a yard's row is given up, as its Cancel does.
        _ if state.yard_rename && state.settings => LeaveStep::YardRename,
        _ if state.settings => LeaveStep::Settings,
        // Esc stops a connect to the edge that waits for its approval, and the
        // page stays.
        _ if state.edge_connect && state.yard => LeaveStep::EdgeConnect,
        _ if state.yard => LeaveStep::Yard,
        _ if state.pages => LeaveStep::Pages,
        _ if state.first_run => LeaveStep::FirstRun,
        _ if state.declining => LeaveStep::Declining,
        // Esc in the history's filter leaves it, and what is typed stays.
        _ if state.in_filter => LeaveStep::Filter,
        // Esc in the editor of a stage file or a prompt leaves its field, and
        // what is typed stays: Cancel is what drops it. So it does in the
        // name its review takes back and in Build's command field.
        _ if state.in_editor || state.in_build_field => LeaveStep::Field,
        // A bead opened from Lines goes back to its line, past the field of a
        // card on it or of its moves' note.
        _ if state.from_line && !state.in_inline_card && !state.in_line => LeaveStep::ToLine,
        _ if state.bead_full && state.drawer => LeaveStep::BeadFull,
        _ if state.depot_panel => LeaveStep::DepotPanel,
        // Esc shuts the bead drawer: the focus is in it or the reading
        // pane from here on, past the overlays, the away fields, the
        // decline and the filter above, and ahead of the card's own
        // leavings below.
        _ if state.drawer => LeaveStep::Drawer,
        // Esc shuts the context drawer, as it shuts the bead drawer
        // above it: one right-side panel stands at a time.
        _ if state.context && state.from_routing => LeaveStep::ToRouting,
        _ if state.context => LeaveStep::Context,
        _ if state.in_inline_card => LeaveStep::InlineCard,
        // Fields, menus and forms own Esc first: with none, it leaves the
        // editor for the line's list, as Exit Edit Mode does. Each edit was
        // saved as it was made, and what is begun in a form waits there.
        _ if state.line_edit && !sheet => LeaveStep::LineEdit,
        // A history list has no waiting card under the pointer. Escape
        // returns to the waiting cards; it must not act on the hidden row.
        _ if state.history => LeaveStep::History,
        // A parked bead's card leaves its line, then the pick, then the
        // words.
        LeaveState {
            parked: Some(bead), ..
        } => LeaveStep::Parked { bead: bead.clone() },
        // The rest is the open card's. Where none is open what is typed
        // stays: a conversation's draft is not Esc's to clear.
        LeaveState { card: None, .. } => LeaveStep::Nothing,
        // Esc in a secret's field leaves it, and nothing of it stays.
        _ if state.in_secret => LeaveStep::Secret,
        // Esc in a weighty card's number field leaves it, and what is
        // typed stays: the number is no secret.
        _ if state.in_number => LeaveStep::Number,
        _ if state.in_line => LeaveStep::Line,
        // The window holds the keys: first the pick, then the words.
        LeaveState {
            card: Some((bead, ask)),
            picked: true,
            ..
        } => LeaveStep::Pick {
            bead: bead.clone(),
            ask: *ask,
        },
        LeaveState {
            card: Some((bead, ask)),
            words: true,
            ..
        } => LeaveStep::Words {
            bead: bead.clone(),
            ask: *ask,
        },
        _ => LeaveStep::Nothing,
    }
}

impl Footplate {
    /// Esc leaves one thing a press, wherever the keys are: the first that
    /// stands, in the order of [`leave_step`].
    pub(crate) fn leave(&mut self, _: &Leave, window: &mut Window, cx: &mut Context<Self>) {
        let step = leave_step(&self.leave_state(window, cx));
        self.perform_leave(step, window, cx);
    }

    /// The pane of a card or a page stands at its very top. A scroll to its
    /// first item would stand that at the pane's edge, past the margin over
    /// it.
    pub(crate) fn pane_to_top(&self) {
        self.decision.set_offset(gpui::point(px(0.), px(0.)));
        // What was to be brought into view was of what it showed before.
        self.card_foot_shows.set(false);
    }

    /// What stands in the window for Esc to leave, as it is now.
    pub(crate) fn leave_state(&self, window: &Window, cx: &App) -> LeaveState {
        // The away screen hides the cards of a yard that was read before:
        // what is picked or typed on one is not in view, nor Esc's.
        let work = self.sheet() == Sheet::Work;
        let hidden = work || self.down.is_some() && !self.reconnecting();
        let card = self.card().filter(|_| !hidden);
        let picked = card.as_ref().is_some_and(|(_, ask)| self.ask_picked(*ask));
        // What Build has open waits for it, with what was typed: in another
        // mode, in another flow or under a sheet it is not in view, nor
        // Esc's.
        let building = !self.sheet_open() && self.model.as_ref().is_some_and(Model::building);
        let in_filter = self.filter.focus_handle(cx).is_focused(window);
        LeaveState {
            app_menu: self.app_menu.is_open(),
            keys: self.show_keys,
            about: self.about.is_some(),
            plugin_removal: self.plugins.removing.is_some(),
            yard_removal: self.yard_removing.is_some(),
            feedback: self.feedback.is_some(),
            adding: in_dialog(self.adding.as_ref()),
            depot_form: self.depots.form.is_some(),
            new_group: self.new_group.is_some(),
            assign: self.assign.is_some(),
            triage: self.triage.form.is_some(),
            search: self.search.is_some(),
            screen: self.screen_open.is_some(),
            picture_menu: self.picture_menu.is_some(),
            image: self.image_open.is_some(),
            stop_question: self.switch_question.is_some(),
            switcher: self.switching.is_some(),
            go_to: self.going.is_some(),
            crew_run: self.crew_run.is_some(),
            new_line: !self.sheet_open() && self.new_line_form().is_some(),
            build_plus: building && self.station_form_shown(StationForm::Add),
            build_delete: building && self.build_delete.is_some(),
            line_source: building && self.source_stands(),
            build_rename: building && self.build_rename_shown(),
            // Not under an editor, which has the panel's place or the drawer's.
            build_worker: building
                && self.station_form_shown(StationForm::Worker)
                && self.worker_chosen()
                && !self.build_editor_stands()
                && !(self.stage_edit.as_ref()).is_some_and(|edit| self.context_shows(&edit.at)),
            usage: self.usage_shown(),
            invite: self.invite.is_some(),
            group_prompt: self.group_prompt_shown(),
            prompt_typed: (self.stage_edit.as_ref())
                .is_some_and(|edit| edit.sending || edit.changed(cx)),
            group_edit: self.group_panel_shown(),
            route_edit: self.route_panel_shown(),
            route_delete: self.agents_route_confirm.is_some(),
            depot_removal: self.depots.confirm.is_some(),
            yard_switch: self.yard_switch_confirm.is_some(),
            agents_you: self.agents_you_shown(),
            band_popover: self.agents_failed.is_some()
                || self.agents_undo_failed.is_some()
                || self.agents_route_failed.is_some()
                || self.depots.failed.is_some()
                || self.providers_failed.is_some()
                || self.providers_confirm.is_some(),
            menu: self.providers_menu.is_some(),
            card_menu: self.decide_menu_card().is_some(),
            fault: (self.model.as_ref())
                .is_some_and(|m| m.notice.fault && !m.notice.text.is_empty()),
            answering: self.line.focus_handle(cx).is_focused(window)
                && (self.open()).is_some_and(|(with, _)| self.drafts.answering(&with).is_some()),
            yard_rename: matches!(self.adding, Some(Adding::Rename(_)))
                && self.settings.section == Section::Yards,
            settings: self.settings_open,
            edge_connect: self.edge_connect.is_some(),
            yard: self.agents_shown(),
            pages: self.pages_shown(),
            first_run: self.first_run.is_some(),
            // A decline stands for as long as it is not left, so Esc leaves one
            // that is in view alone: not under a list of Done or the away
            // screen, and not from the history's filter, which has a press of
            // its own.
            declining: self.declining().is_some()
                && !hidden
                && !self.decide_history_list()
                && !in_filter,
            in_filter,
            in_review: self.stage_review_at_hand(window, cx),
            in_editor: self.stage_field_focused(window, cx),
            in_build_field: self.build_field_focused(window, cx),
            from_line: self.inspector.line_return.is_some(),
            bead_full: self.bead_full,
            depot_panel: self.depot_panel.is_some(),
            drawer: self.drawer.is_some(),
            context: self.context.is_some(),
            from_routing: self.leads_to_routing(),
            in_inline_card: self.inline_focused(window, cx).is_some(),
            line_edit: building
                && !hidden
                && !self.build_editor_stands()
                && !self.build_depot_open(cx)
                && !self.build_flow_open(cx)
                && !self.line.focus_handle(cx).is_focused(window),
            history: self.decide_history_list(),
            parked: self.waiting_card().filter(|_| !hidden),
            card,
            in_secret: self.secret.focus_handle(cx).is_focused(window),
            in_number: self.typeback.focus_handle(cx).is_focused(window),
            in_line: self.line.focus_handle(cx).is_focused(window),
            picked,
            words: !self.line.read(cx).value().is_empty(),
        }
    }

    /// Whether an option is picked on the open card, of its ask `ask`.
    fn ask_picked(&self, ask: u64) -> bool {
        let Some(model) = self.model.as_ref() else {
            return false;
        };
        match model.selected() {
            Some(Selected::Decision(bead)) => model
                .decision_detail(bead, &chrono::Utc::now())
                .and_then(|d| d.asks.into_iter().find(|a| a.ask == ask))
                .is_some_and(|a| a.chosen != 0),
            // A put-aside card stands with its recommended option as the
            // answer: only a pick of the person's own is one to leave.
            Some(Selected::Decided(bead, ask)) => model.choice_made(bead, *ask),
            _ => false,
        }
    }

    /// Does what [`leave_step`] said of a press.
    pub(crate) fn perform_leave(
        &mut self,
        step: LeaveStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match step {
            LeaveStep::AppMenu => self.shut_app_menu(window, cx),
            LeaveStep::Keys => {
                self.show_keys = false;
                cx.notify();
            }
            LeaveStep::About => self.shut_about(cx),
            LeaveStep::PluginRemoval => self.cancel_remove(cx),
            LeaveStep::YardRemoval => self.keep_yard(cx),
            LeaveStep::Feedback => self.shut_feedback(window, cx),
            LeaveStep::Adding | LeaveStep::YardRename => self.leave_adding(window, cx),
            LeaveStep::DepotForm => self.leave_depot_form(cx),
            LeaveStep::NewGroup => self.leave_new_group(cx),
            LeaveStep::Assign => self.leave_assign(cx),
            LeaveStep::Triage => self.leave_triage(cx),
            LeaveStep::Search => self.shut_search(window, cx),
            LeaveStep::Screen => self.shut_screen(window, cx),
            LeaveStep::PictureMenu => self.shut_picture_menu(cx),
            LeaveStep::Image => self.shut_image(window, cx),
            LeaveStep::StopQuestion => self.stop_left(cx),
            LeaveStep::Switcher => self.toggle_switcher(window, cx),
            LeaveStep::GoTo => self.shut_go_to(window, cx),
            LeaveStep::CrewRun => self.shut_crew_run(Some(window), cx),
            LeaveStep::NewLine => self.build_cancel_new_line(window, cx),
            LeaveStep::BuildPlus => self.build_cancel_plus(window, cx),
            LeaveStep::BuildDelete => self.cancel_build_delete(cx),
            LeaveStep::LineSource => self.shut_line_source(cx),
            LeaveStep::BuildRename => self.build_cancel_rename(window, cx),
            LeaveStep::BuildWorker => self.build_cancel_worker(window, cx),
            LeaveStep::Usage => {
                self.usage_open = false;
                cx.notify();
            }
            LeaveStep::Invite => self.shut_invite(Some(window), cx),
            LeaveStep::Review => self.back_to_stage_edit(window, cx),
            LeaveStep::GroupPrompt => self.shut_group_prompt(cx),
            LeaveStep::GroupEdit => self.shut_group_edit(Some(window), cx),
            LeaveStep::RouteEdit => self.shut_route_edit(Some(window), cx),
            LeaveStep::RouteDelete => self.cancel_delete_route(cx),
            LeaveStep::DepotRemoval => self.cancel_remove_depot(cx),
            LeaveStep::YardSwitch => self.yard_switch_cancel(cx),
            LeaveStep::EdgeConnect => self.stop_edge(cx),
            LeaveStep::BandPopover => {
                self.agents_failed = None;
                self.agents_undo_failed = None;
                self.agents_route_failed = None;
                self.depots.failed = None;
                self.providers_failed = None;
                self.providers_confirm = None;
                cx.notify();
            }
            LeaveStep::Menu => {
                self.shut_menu();
                cx.notify();
            }
            LeaveStep::Answering => {
                if let Some((with, _)) = self.open() {
                    self.answer(&with, None, cx);
                }
            }
            LeaveStep::Toast { then } => {
                self.notice(String::new(), cx);
                self.perform_leave(*then, window, cx);
            }
            LeaveStep::Settings => self.toggle_settings(window, cx),
            LeaveStep::Yard => {
                self.escape_yard_field(window, cx);
                self.toggle_agents(window, cx);
            }
            LeaveStep::Pages => self.toggle_pages(window, cx),
            LeaveStep::FirstRun => {
                if let Some(first_run) = self.first_run.clone() {
                    first_run.update(cx, |first_run, cx| first_run.leave(cx));
                }
            }
            LeaveStep::Declining => self.leave_decline(window, cx),
            // What is typed stays, and the window has the keys.
            LeaveStep::Filter | LeaveStep::Field | LeaveStep::Number | LeaveStep::Line => {
                window.focus(&self.focus.clone(), cx)
            }
            LeaveStep::ToLine => self.return_to_line(window, cx),
            LeaveStep::BeadFull => {
                self.bead_full = false;
                window.focus(&self.focus.clone(), cx);
                cx.notify();
            }
            LeaveStep::DepotPanel => {
                self.depot_panel = None;
                cx.notify();
            }
            LeaveStep::Drawer => {
                self.drawer = None;
                cx.notify();
            }
            LeaveStep::ToRouting => self.back_to_routing(window, cx),
            LeaveStep::Context => self.shut_context(cx),
            // From a field of the card to the card, and from the card to
            // the line, or to the window over a bead's page.
            LeaveStep::InlineCard => {
                if let Some(card) = self.inline_focused(window, cx) {
                    if card.focus.is_focused(window) {
                        window.focus(&self.beside_inline(cx), cx);
                    } else {
                        window.focus(&card.focus, cx);
                    }
                    cx.notify();
                }
            }
            LeaveStep::LineEdit => {
                window.focus(&self.focus.clone(), cx);
                self.set_flow_view(FlowView::List, cx);
            }
            LeaveStep::History => self.show_decide(super::decide::DecideSection::Waiting, cx),
            LeaveStep::Parked { bead } => self.leave_waiting(bead, window, cx),
            LeaveStep::Secret => {
                // Nor is the value given that its unlock is asked for.
                if let Some((bead, ask)) = self.open_ask() {
                    self.let_unlock_go(self.session, (&bead, ask), false, cx);
                }
                self.secret_typed.clear();
                self.secret
                    .update(cx, |field, cx| field.set_value("", window, cx));
                self.shown(cx);
                window.focus(&self.focus.clone(), cx);
            }
            LeaveStep::Pick { bead, ask } => self.change(cx, |m| {
                m.clear_choice(&bead, ask);
                Vec::new()
            }),
            // The one place Esc clears the words typed on an ask's card: a
            // parked bead's are `leave_waiting`'s.
            LeaveStep::Words { bead, ask } => {
                let text = self.line.read(cx).value().to_string();
                self.set_line_in_window(String::new(), Some(window), cx);
                self.ask_words.remove(&(bead.clone(), ask));
                self.draft_cleared(bead, ask, text, cx);
            }
            LeaveStep::Nothing => {}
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
        self.drawer = None;
        self.depot_panel = None;
        self.screen_open = None;
        self.shut_context(cx);
        // The question before stopping hangs from the Yard view: where
        // another view is asked for it goes, and the yard runs on.
        self.switch_question = None;
        // A card under a sheet is not in view, and neither is its field:
        // nothing typed of a secret waits there.
        self.forget_secret(cx);
        self.shown(cx);
    }

    /// Whether a sheet stands where the conversation is: the settings, the
    /// Agents view, the Pages or Work. The keys are the window's while one does, and
    /// nothing of the row it covers is laid out, scrolled, answered or
    /// told of as seen.
    pub(crate) fn sheet_open(&self) -> bool {
        self.settings_open || self.agents_shown() || self.pages_shown() || self.work_shown()
    }

    /// Whether something else is drawn where the conversation the window shows
    /// would stand ([`Model::thread`]), so that none of it is seen, scrolled or
    /// marked read: a sheet, the Work page, a bead over the whole pane, a
    /// plugin's view, a context drawer that is a page, the first run or a
    /// session's screen. The yardmaster's stands in a column of its own beside
    /// a prompt's editor in the Yard view, and beside a screen in Build. One
    /// function, so that a new cover is added in one place.
    pub(crate) fn talk_covered(&self) -> bool {
        let screen = self.screen_open.is_some();
        if self.group_prompt_talks() && !screen {
            return false;
        }
        self.sheet_open()
            || self.first_run.is_some()
            || self.context_paged()
            || (self.bead_full && self.inspected_bead().is_some())
            || matches!(self.rail_view(), View::Plugin(_))
            || (screen && !self.model.as_ref().is_some_and(Model::beside))
    }

    /// Whether something stands over the cards that are drawn where the row is.
    /// Those of a bead's own page are in view over the conversation it covers.
    pub(crate) fn cards_covered(&self) -> bool {
        match self.bead_full && self.inspected_bead().is_some() {
            true => self.row_covered(),
            false => self.talk_covered(),
        }
    }

    /// Whether something stands in the place of the open row's pane, a sheet
    /// or a session's screen: nothing of the row is laid out, scrolled,
    /// answered or told of as seen, and no key is for it.
    pub(crate) fn row_covered(&self) -> bool {
        self.sheet_open() || self.screen_open.is_some()
    }

    /// Shuts the sheet that stands where the conversation is, whichever,
    /// and the session's screen that does: what opens a row or a mode shows
    /// it.
    pub(crate) fn shut_sheets(&mut self) {
        self.screen_open = None;
        self.settings_open = false;
        self.agents_open = false;
        self.pages.open = false;
        // Work goes with its sidebar.
        if std::mem::take(&mut self.home_open) {
            self.drawer = None;
            self.bead_full = false;
        }
        // It hangs from the Yard view, and goes with it.
        self.switch_question = None;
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
        // so that the one chosen shows by its name, and a key is looked for.
        if self.settings_open && self.settings.section == Section::Voice {
            self.voice_key_stands = None;
            self.read_inputs(cx);
        }
        let conversation = self.model.as_ref().and_then(|m| m.selected_conversation());
        let focus = match conversation {
            Some(_) if !self.sheet_open() => self.line.focus_handle(cx),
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

    /// The system the settings' words on closing are for: this one, or
    /// where a Mac draws the window as another system's, a Linux desktop.
    fn closes_on(&self, mac: bool) -> settings::System {
        match settings::System::here() {
            _ if mac => settings::System::Mac,
            settings::System::Mac => settings::System::Linux,
            here => here,
        }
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

    /// Whether the window draws its key hints: the hint bars at a pane's
    /// foot, the key caps in its buttons and the "? all keys" links. What
    /// the person chose in the settings, else this system's default
    /// (`Means::hints`). It is the one lever: every such place asks it and
    /// nothing else decides, and where it says no, a button says its key
    /// under the pointer (`ui::tipped`) and the cheatsheet has them all.
    pub(crate) fn hints(&self) -> bool {
        self.settings.key_hints.unwrap_or(self.means.hints)
    }

    /// The window draws its key hints, or no longer: the person's choice,
    /// kept from now on.
    pub(crate) fn key_hints_on(&mut self, on: bool, cx: &mut Context<Self>) {
        self.set(
            Settings {
                key_hints: Some(on),
                ..self.settings.clone()
            },
            cx,
        );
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
            // What the last session was refused was refused without this key:
            // the next one says what still keeps it from starting.
            Ok(()) => {
                self.voice_said = None;
                self.voice_refusal = None;
            }
            Err(why) => self.voice_said = Some(why),
        }
        self.voice_key_stands = None;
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
    /// The window keeps the focus it had for when it is shut, and until
    /// then neither a key nor a letter reaches what is under the sheet
    /// (`field_rests`). It takes the About card's place, and does not come
    /// under a form, which is drawn over it and may hold words.
    pub(crate) fn toggle_keys(&mut self, cx: &mut Context<Self>) {
        if self.form_over() {
            return;
        }
        self.about = None;
        self.show_keys = !self.show_keys;
        if self.show_keys {
            self.drop_removals();
        }
        cx.notify();
    }

    /// Shows the About card: the version of this footplate, and what the
    /// yardr on this machine gives to `--version`, which is asked now, off the
    /// window's thread; the card stands meanwhile, saying so. One that
    /// stands already is left as it is. The window keeps the focus it had,
    /// as under the cheatsheet, and esc shuts it.
    pub(crate) fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.about.is_some() {
            return;
        }
        self.shut_search(window, cx);
        self.about = Some(About { seen: None });
        self.drop_removals();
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

    /// Shuts the About card.
    pub(crate) fn shut_about(&mut self, cx: &mut Context<Self>) {
        if let Some(about) = self.about.take() {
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
            return match self.finder.is_some() {
                true => KeysView::Finder,
                false => KeysView::Switcher,
            };
        }
        if self.settings_open {
            return KeysView::Settings;
        }
        if self.agents_shown() {
            return match self.yard_entry() {
                YardEntry::Grants => KeysView::Grants,
                YardEntry::Teammates => KeysView::Teammates,
                YardEntry::PairPhone if self.phone_open() => KeysView::Phone,
                YardEntry::PairPhone => KeysView::Pairing,
                _ => KeysView::Agents,
            };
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
            || self.screen_open.is_some()
            || self.first_run.is_some()
            || self.switch_question.is_some()
        {
            return KeysView::Away;
        }
        if self.down.is_some() && !self.reconnecting() {
            return KeysView::Away;
        }
        if self.sheet() == Sheet::Work {
            return KeysView::Work;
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

    /// Whether the open yard is this run's own, at its socket: the one yard
    /// that is set up from here. Another home's, and one at an address, are
    /// not footplate's to make.
    fn own_yard(&self) -> bool {
        self.entry.as_ref().is_some_and(|yard| {
            !yard.is_far()
                && (yard.socket.is_empty() || std::path::Path::new(&yard.socket) == self.env.socket)
        })
    }

    /// Whether a yard can be set up from here: the yard that is away is
    /// this run's own ([`Footplate::own_yard`]), and nothing answers there.
    /// One that is only stopped is not: its home holds a yard already. It
    /// takes a try that found nothing at the socket.
    pub(crate) fn sets_up_here(&self) -> bool {
        if !cfg!(unix) {
            return false;
        }
        self.own_yard()
            && self.env.yard.is_none()
            && self.away == Away::Trying
            && self.unreached.get(&self.yard) == Some(&session::NOTHING_ANSWERS)
            && !self.yard_is_stopped()
    }

    /// Whether a setup the person left can be gone on with where the yard it
    /// made stands stopped, or half started: the login, the folder and the
    /// first piece of work are still to come. Not while the yard is started
    /// or stopped, nor over a yard that was made some other way meanwhile.
    pub(crate) fn continues_setup(&self, cx: &App) -> bool {
        let made = |left: &gpui::Entity<FirstRun>| {
            let left = left.read(cx);
            left.resumes(&self.env.socket) && left.made()
        };
        self.own_yard()
            && self.env.yard.is_none()
            && self.yard_is_stopped()
            && self.switch_busy.is_none()
            && self.first_run_left.as_ref().is_some_and(made)
    }

    /// "Set Up a Yard Here", or "Continue Setup" where one was left: the
    /// first run begins, or goes on, where the window said there is no yard
    /// or a stopped one. The yard goes on being asked for meanwhile, and is
    /// followed as soon as it answers, under the first run.
    pub(crate) fn set_up_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let begins = self.sets_up_here();
        if self.first_run.is_some() || !(begins || self.continues_setup(cx)) {
            return;
        }
        if self.pairing {
            self.asking_again(window, cx);
            return;
        }
        self.adding = None;
        self.yard_said = None;
        // What was left is gone on with, as it was left.
        let left = self.first_run_left.take();
        if let Some(left) = left.filter(|left| left.read(cx).resumes(&self.env.socket)) {
            left.update(cx, |first_run, cx| first_run.resume(cx));
            window.focus(&left.focus_handle(cx), cx);
            self.first_run = Some(left);
            cx.notify();
            return;
        }
        // Over a yard that is made, only what was left is gone on with.
        if !begins {
            return;
        }
        let (means, socket, name) = (
            self.means.clone(),
            self.env.socket.clone(),
            self.name.clone(),
        );
        let (handle, selection) = (self.handle, self.selection.clone());
        let first_run =
            cx.new(|cx| FirstRun::new(means, &socket, &name, &selection, handle, window, cx));
        cx.subscribe(&first_run, |this, _, ended: &Ended, cx| {
            this.first_run_left = (this.first_run.take()).filter(|_| matches!(ended, Ended::Left));
            // The switch stood aside while the first run owned fetching:
            // what it made is read now.
            this.refresh_switch(cx);
            // The line has the keys, as when a yard is switched to; a sheet
            // that stands over the first run keeps them.
            if !this.sheet_open() {
                let (handle, focus) = (this.handle, this.line.focus_handle(cx));
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                });
            }
            if let Ended::Talking { yardmaster, edge } = ended {
                // Setup's last step, once, for a yard that is not connected:
                // known before the switch reads it, so that nothing else
                // shows first. It stands over the yardmaster's conversation,
                // which leaving it goes to.
                let edge = Some(edge.clone());
                this.switch_edge = edge.clone();
                this.read_edge(edge, cx);
                this.phone_wanted = true;
                this.wanted_row = Some(Selected::Conversation(yardmaster.clone()));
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
        // "Use It From Your Phone" stands over the row where the yard is to be
        // connected for it.
        let phone = std::mem::take(&mut self.phone_wanted) && model.edge_offered();
        self.wanted_row = None;
        self.shut_sheets();
        self.change(cx, |m| m.select(row));
        self.row_to.set(true);
        if phone {
            let (handle, this) = (self.handle, cx.weak_entity());
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    let open = |this: &mut Self, cx: &mut Context<Self>| {
                        this.show_people(&Selected::Pairing, window, cx)
                    };
                    this.update(cx, open).ok()
                });
            });
        }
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
        self.stop_let_go = None;
        self.troubles_healed();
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
                let said = match up {
                    Ok(up) => up.not_started(),
                    Err(why) => vec![why],
                };
                // The screen of a yard that was never read says it beside
                // Start. One that is reconnecting has its panes, whose row
                // says only that it is stopped: it is said over them.
                if !said.is_empty() && this.model.is_some() {
                    this.notice_sent(said.join("\n"), cx);
                }
                this.switch_troubles = said;
                this.refresh_switch(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// What the last start could not start is said no longer, on the away
    /// screen or over the window: it is started again, or the yard answers.
    /// Start at Login says before it what its services were refused
    /// (`set_login`), which is true still and stays.
    pub(crate) fn troubles_healed(&mut self) {
        let said = std::mem::take(&mut self.switch_troubles).join("\n");
        let Some(model) = self.model.as_mut().filter(|_| !said.is_empty()) else {
            return;
        };
        let Some(before) = model.notice.text.strip_suffix(&said) else {
            return;
        };
        match before.strip_suffix('\n') {
            Some(before) => model.notice = model::Notice::sent(before.to_string()),
            None if before.is_empty() => model.notice = model::Notice::default(),
            None => {}
        }
    }

    /// Stop in the status row: `down` without the flag first, which on a
    /// yard with agents stops nothing and asks what it would stop. With
    /// no agent it stops the yard at once, and asks nothing. The Yard view
    /// opens first, wherever this was asked from: the question hangs from
    /// its Stop, and the window has the keys, so that Return answers
    /// nothing. Where the person has gone on by the time yardr answers, the
    /// stop is let go of ([`Footplate::ask_at_stop`]).
    pub(crate) fn stop_yard(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        if self.switch_busy.is_some() || self.switch_question.is_some() {
            return;
        }
        self.go_to_stop(cx);
        self.stop_let_go = None;
        self.switch_busy = Some(SwitchBusy::Asking);
        cx.notify();
        let (opening, yard) = (self.opening, self.yard.clone());
        cx.spawn(async move |this, cx| {
            let down = cx
                .background_executor()
                .spawn(async move { yardr.down(false) })
                .await;
            this.update(cx, |this, cx| {
                if this.opening != opening {
                    // Another yard shows, or this one opened anew.
                    if down.is_ok_and(|down| down.confirm) {
                        this.stop_let_go = Some(StopLetGo::of(yard));
                        cx.notify();
                    }
                    return;
                }
                this.switch_busy = None;
                match down {
                    Ok(down) if down.confirm => this.ask_at_stop(down, cx),
                    Ok(down) => {
                        let troubles = down.troubles();
                        if !troubles.is_empty() {
                            this.notice_sent(troubles.join("\n"), cx);
                        }
                    }
                    Err(why) => this.notice_sent(why, cx),
                }
                this.refresh_switch(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Opens the Yard view, where it does not show, with the keys in the
    /// window: the question before stopping stands at the view's Stop. A
    /// sheet to read that stands over it goes, as it would hide the
    /// question; what else is open stays as it is.
    fn go_to_stop(&mut self, cx: &mut Context<Self>) {
        self.later(cx, |this, window, cx| {
            if !this.agents_shown() || this.settings_open {
                this.agents_open = false;
                this.toggle_agents(window, cx);
            }
            this.show_keys = false;
            this.shut_about(cx);
            window.focus(&this.focus, cx);
            this.stop_from = Some(this.next_to_leave(window, cx));
        });
    }

    /// The question before stopping, which yardr took its time to: it hangs
    /// from the Yard view's Stop where the person is there still. Where they
    /// went elsewhere meanwhile the stop is let go of, as it is where the
    /// question is left for another view, and a line under Stop says so: no
    /// one is taken from what they are at, and nothing is stopped.
    fn ask_at_stop(&mut self, down: setup::Down, cx: &mut Context<Self>) {
        self.later(cx, move |this, window, cx| {
            match this.stays_at_stop(window, cx) {
                true => {
                    window.focus(&this.focus, cx);
                    this.stop_let_go = None;
                    this.switch_question = Some(down);
                }
                false => this.stop_let_go = Some(StopLetGo::of(this.yard.clone())),
            }
        });
    }

    /// Whether the person is at the Yard view's Stop, where the yard still
    /// answers. Either nothing stands over the view or is open in it, and no
    /// field of it is typed in; or it is as it was when Stop was pressed (a
    /// panel of the view open under the menu bar, say), with the keys where
    /// that press left them: who has gone nowhere is asked.
    fn stays_at_stop(&self, window: &Window, cx: &App) -> bool {
        let at = self.next_to_leave(window, cx);
        let typing =
            self.in_yard_field(window, cx) || self.device_name.focus_handle(cx).is_focused(window);
        let left_alone = self.stop_from.as_ref() == Some(&at)
            && self.agents_shown()
            && !self.settings_open
            && self.focus.is_focused(window);
        self.yard_answers() && (left_alone || (at == LeaveStep::Yard && !typing))
    }

    /// What the next Esc would leave, but for a toast: what one tells took
    /// nobody anywhere.
    fn next_to_leave(&self, window: &Window, cx: &App) -> LeaveStep {
        leave_step(&LeaveState {
            fault: false,
            ..self.leave_state(window, cx)
        })
    }

    /// Does `then` with the window, once the key or click that asked is no
    /// longer on its way: the window is not to be had while it is. Not where
    /// another yard was opened by then.
    fn later(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (handle, this, opening) = (self.handle, cx.entity(), self.opening);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| {
                    if this.opening == opening {
                        then(this, window, cx);
                        cx.notify();
                    }
                })
            });
        });
    }

    /// The line a stop that was let go of leaves goes with the view it was
    /// read in, however that is left. Called at the start of each frame.
    pub(crate) fn sync_stop_let_go(&mut self) {
        let shown = self.stop_let_go_shown();
        self.stop_let_go = (self.stop_let_go.take())
            .filter(|left| shown || !left.read)
            .map(|left| StopLetGo {
                read: left.read || shown,
                ..left
            });
    }

    /// Whether the Yard view says that a stop was let go of: under the Stop
    /// of the yard it was of, where that is offered.
    pub(crate) fn stop_let_go_shown(&self) -> bool {
        self.agents_shown()
            && !self.settings_open
            && self.switch_now() == SwitchState::Running
            && (self.stop_let_go.as_ref()).is_some_and(|left| left.yard == self.yard)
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
                            this.notice_sent(troubles.join("\n"), cx);
                        }
                    }
                    Err(why) => this.notice_sent(why, cx),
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
        // Each section stands from its top.
        self.settings_scroll.set_offset(gpui::Point::default());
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
            self.voice_key_stands = None;
            self.read_inputs(cx);
        }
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

    /// No menu stands open: no ⋯ menu of a yard's card, of the Agents
    /// view or of Decide, nor a question of the settings.
    pub(crate) fn shut_menu(&mut self) {
        self.drop_removals();
        self.providers_menu = None;
        self.menu_select_first = false;
    }

    /// What Remove… asked in the settings, of a yard or of a view of Lines,
    /// is asked no longer, and nothing is removed. Whatever opens over it
    /// calls this: a question left standing there would take the first Esc,
    /// and the first press as one outside itself.
    pub(crate) fn drop_removals(&mut self) {
        self.yard_removing = None;
        self.plugins.removing = None;
    }

    /// At the start of each frame where the Voice settings stand with voice
    /// on: whether a key is kept looked for where that is not known, the Voice
    /// and Microphone kit Selects made where missing, given their choices and
    /// chosen values where changed, and any list asked open by a shot opened
    /// once drawn.
    pub(crate) fn sync_voice_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.settings_open || self.settings.section != Section::Voice || !self.settings.voice {
            return;
        }
        // What is kept is never shown: its field says that it is.
        if self.voice_key_stands.is_none() {
            let stands = yard::voice_key_stands(self.kept.as_deref());
            self.voice_key_stands = Some(stands);
            let says = if stands { "Kept on this machine" } else { "" };
            self.voice_key
                .update(cx, |input, cx| input.set_placeholder(says, window, cx));
        }
        let voice_items: Vec<Choice> =
            std::iter::once(Choice::new("", "default", "voice pick default").note(DEFAULT_VOICE))
                .chain(VOICES.iter().map(|(name, note)| {
                    Choice::new(*name, *name, format!("voice pick {name}")).note(*note)
                }))
                .collect();
        let inputs = self.voice_inputs.as_deref().unwrap_or_default();
        let notes = microphone_notes(inputs);
        let mic_items: Vec<Choice> = std::iter::once(
            Choice::new("", "System default", "voice microphone default")
                .note("")
                .part_selectors("voice microphone name ", "voice microphone note "),
        )
        .chain(inputs.iter().zip(notes).map(|(input, note)| {
            Choice::new(
                input.id.clone(),
                input.description.clone(),
                format!("voice microphone {}", input.id),
            )
            .note(note)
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
        if self.env.yard.is_some() || self.asking_again(window, cx) {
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
    /// the Kratos account is signed in at the edge's origin.
    pub(crate) fn submit_yard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.adding.clone() {
            Some(Adding::Near) => self.add_near(cx),
            Some(Adding::Far) | Some(Adding::Again(_)) => self.pair(cx),
            Some(Adding::Hosted) | Some(Adding::SignInAgain(_)) => self.sign_in(window, cx),
            Some(Adding::Rename(_)) => self.rename_yard(cx),
            None => {}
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
                self.shut_adding(cx);
                self.set(settings.opening(&name), cx);
                self.reopen(cx);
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
                self.rename_unlocks(&from, &name);
                self.rename_triage(&from, &name);
                if let Some(place) = self.places.remove(&from) {
                    self.places.insert(name.clone(), place);
                }
                if let Some(words) = self.kept_words.remove(&from) {
                    self.kept_words.insert(name.clone(), words);
                }
                if let Some(picks) = self.kept_picks.remove(&from) {
                    self.kept_picks.insert(name.clone(), picks);
                }
                if let Some(typed_on) = self.typed_on.remove(&from) {
                    self.typed_on.insert(name.clone(), typed_on);
                }
                if let Some(files) = self.kept_note_files.remove(&from) {
                    self.kept_note_files.insert(name.clone(), files);
                }
                if let Some(drafts) = self.kept_page_drafts.remove(&from) {
                    self.kept_page_drafts.insert(name.clone(), drafts);
                }
                if let Some(on) = self.kept_comment_on.remove(&from) {
                    self.kept_comment_on.insert(name.clone(), on);
                }
                if let Some(edit) = self.kept_edits.remove(&from) {
                    self.kept_edits.insert(name.clone(), edit);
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
        // Where the fields stood in the dialog, once that has shut.
        if self.adding_back.is_some() {
            self.adding_back = Some(focus.clone());
        }
        let handle = self.handle;
        // Afterwards: the window is not to be had while a key or click
        // that came through it is still on its way.
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
        cx.notify();
    }

    /// Remove… in a yard's menu: the question at its ⋯, which says what goes
    /// with it. Nothing goes until that is answered.
    pub(crate) fn ask_remove_yard(&mut self, name: &str, cx: &mut Context<Self>) {
        cx.notify();
        let Some(listed) = self.settings.yard(name) else {
            return;
        };
        // The last yard of this machine stands in the list again, with what
        // was written for it.
        let stays = self.settings.yards.len() == 1 && name == settings::HERE;
        let files = self.settings.goes_with(name, self.kept.as_deref());
        let unsent = !stays && self.holds_unsent(name, cx);
        self.yard_removing = Some(super::yards::removal(listed, files, unsent));
    }

    /// The question is left, and the yard stays.
    pub(crate) fn keep_yard(&mut self, cx: &mut Context<Self>) {
        self.yard_removing = None;
        cx.notify();
    }

    /// Whether anything is written for the yard called `name` and not sent:
    /// what goes with it where it is forgotten ([`Footplate::forget_yard`]).
    pub(crate) fn holds_unsent(&self, name: &str, cx: &App) -> bool {
        let open = name == self.yard;
        let (words, files) = match open {
            true => (Some(&self.ask_words), Some(&self.note_files)),
            false => (self.kept_words.get(name), self.kept_note_files.get(name)),
        };
        let (comments, edit) = match open {
            true => (
                !self.page_drafts(cx).is_empty(),
                (self.stage_edit.as_ref()).is_some_and(|edit| edit.changed(cx)),
            ),
            false => (
                self.kept_page_drafts.contains_key(name),
                self.kept_edits.contains_key(name),
            ),
        };
        // Changes of a line that wait for its save.
        let line = match open {
            true => self.model.as_ref(),
            false => self.held.get(name).and_then(|held| held.model.as_ref()),
        };
        self.drafts.holds(name)
            || comments
            || line.is_some_and(Model::drafts_wait)
            || edit
            || words.is_some_and(|words| words.values().any(|words| !words.trim().is_empty()))
            || files.is_some_and(|files| files.values().any(|files| !files.is_empty()))
            || (open && !self.line.read(cx).value().trim().is_empty())
            || (open && self.inline_cards.values().any(|card| card.has_words(cx)))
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
        // The question about another yard is still that yard's, and one about
        // a view of Lines is no yard's.
        let asked = self.yard_removing.take().filter(|asked| asked.yard != name);
        let view = self.plugins.removing.take();
        self.shut_menu();
        self.yard_removing = asked;
        self.plugins.removing = view;
        if matches!(&self.adding, Some(Adding::Again(at) | Adding::SignInAgain(at) | Adding::Rename(at)) if at == name)
        {
            self.shut_adding(cx);
        }
        let session = match name == self.yard {
            true => Some(self.session),
            false => self.held.get(name).map(|held| held.session),
        };
        self.set(settings, cx);
        // It is followed no longer, and where it was the open one another
        // is shown.
        self.reopen(cx);
        self.yard_came_to(model::Notice::fault(said), cx);
        // The last yard removed leaves this machine's, which may be the
        // one that was to go: then it is still there, with what is its.
        if self.settings.yard(name).is_none() {
            if let Some(session) = session {
                self.forget_unlocks(session);
            }
            for id in self.drafts.forget(name) {
                self.thumbs.remove(&id);
            }
            self.kept_words.remove(name);
            self.kept_picks.remove(name);
            self.typed_on.remove(name);
            self.kept_note_files.remove(name);
            self.kept_page_drafts.remove(name);
            self.kept_comment_on.remove(name);
            self.kept_edits.remove(name);
            self.burst.forget(name);
            self.unreached.remove(name);
            self.places.remove(name);
        }
        cx.notify();
    }

    /// The settings as a place: their sections in the list column, under the
    /// open yard's head, and the chosen one's rows in the pane, in groups.
    /// They are left as any place is, by Esc, their key or another tile.
    pub(crate) fn talk_settings(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let open = self.settings.section;
        let newer = self.update_told().is_some();
        let sections = Section::ALL.map(|section| {
            let row = format!("settings section {}", section.name());
            row_shell(row, section == open, palette)
                .on_click(cx.listener(move |this, _, _, cx| this.pick_section(section, cx)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(rems(TYPE_LABEL))
                        .child(section.title()),
                )
                .when(section == Section::Updates && newer, |el| {
                    el.justify_between().child(
                        div()
                            .debug_selector(|| "settings section updates dot".to_string())
                            .flex_none()
                            .size(px(ROW_LAMP))
                            .rounded_full()
                            .bg(palette.accent),
                    )
                })
        });
        let list = div()
            .id("settings sections")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .py_1()
            .children(sections);
        let column = self.column_sized(AGENTS_LIST, list, palette, top, window, cx);
        let rem = f32::from(window.rem_size());
        let pane = pane_width_at(AGENTS_LIST, window.viewport_size().width, rem);
        let stacked = setting_stacks(pane, rem);
        let groups = match open {
            Section::ThisWindow => self.general_setting(palette, cx),
            Section::Appearance => vec![self.appearance_setting(stacked, palette, cx)],
            Section::Notifications => vec![self.notify_setting(palette, cx)],
            Section::Yards => vec![self.talk_yards(palette, cx)],
            Section::Voice => self.voice_setting(stacked, palette, cx),
            Section::Plugins => self.plugin_settings(stacked, palette, cx),
            Section::Updates => self.updates_settings(palette, cx),
        };
        let rows = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GROUP_GAP))
            .children(groups)
            // What keeps a change from the file, whichever section shows.
            .children(
                self.unkept
                    .as_ref()
                    .map(|why| fault_line("settings unkept", format!("Not kept: {why}"), palette)),
            );
        let body = div()
            .id("settings pane")
            .debug_selector(|| "settings pane".to_string())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.settings_scroll)
            .px(px(PANE_SIDE))
            .py(px(GROUP_GAP))
            .child(measure(FORM_WIDTH, false, rows));
        let pane = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(pane_head("settings", open.title(), palette))
            .child(scrolls(body, &self.settings_scroll));
        vec![column.into_any_element(), pane.into_any_element()]
    }

    /// The General settings: what the window draws and where it stays when it
    /// is closed, where help is, and the file it is all kept in.
    fn general_setting(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let mac = self.means.apple;
        general_groups(self.means.tray, self.means.feedback.is_some())
            .into_iter()
            .enumerate()
            .map(|(at, rows)| {
                let mut block = group(&format!("settings group {at}"), palette);
                for (n, row) in rows.into_iter().enumerate() {
                    block = self.general_row(block, row, n == 0, mac, palette, cx);
                }
                block
            })
            .collect()
    }

    /// `block` with one of the General settings' rows added, and what stands
    /// under it.
    fn general_row(
        &self,
        block: Div,
        row: General,
        first: bool,
        mac: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        match row {
            General::KeyHints => {
                let hints = self.hints();
                let control = switch(
                    "key hints",
                    hints,
                    None,
                    cx.listener(move |this, _: &bool, window, cx| {
                        // The kit's Switch focuses itself on a click: the
                        // window's keys go back to the window.
                        window.focus(&this.focus, cx);
                        this.key_hints_on(!hints, cx);
                    }),
                );
                block.child(setting_row(
                    "setting key hints",
                    KEY_HINTS_NAME,
                    Some(KEY_HINTS_WHERE),
                    control,
                    first,
                    palette,
                ))
            }
            General::Item => {
                let on = self.settings.menu_bar;
                let control = switch(
                    "menu bar",
                    on,
                    None,
                    cx.listener(move |this, _: &bool, window, cx| {
                        window.focus(&this.focus, cx);
                        this.menu_bar_on(!on, cx);
                    }),
                );
                let row = setting_row(
                    "setting item",
                    tray_label(mac),
                    None,
                    control,
                    first,
                    palette,
                );
                let note =
                    setting_note("menu bar note", closing_words(self.closes_on(mac)), palette);
                block.child(noted(row)).child(under_row(note))
            }
            General::Mark => {
                let control = look_segments(
                    "tray",
                    self.settings.tray,
                    cx.listener(|this, at: &usize, _, cx| this.tray_mark(Look::ALL[*at], cx)),
                );
                let row = setting_row("setting mark", "Icon style", None, control, first, palette);
                let help = match mac {
                    true => "Auto matches the menu bar",
                    false => "Auto is black",
                };
                block.child(tipped_row(
                    row,
                    "setting mark",
                    tip_of("Icon Style", None).help(help),
                ))
            }
            General::Shortcuts => {
                let show = button_bezel("key hints sheet", KEY_SHEET_LINK)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_keys(cx)));
                block.child(field_row(
                    "setting shortcuts",
                    KEY_SHEET_NAME,
                    Some(setting_help("key sheet line", KEY_SHEET_WHERE, palette)),
                    show,
                    (first, false),
                    palette,
                ))
            }
            General::Feedback => {
                let send = button_bezel("settings feedback", "Send Feedback…")
                    .on_click(cx.listener(|this, _, window, cx| this.show_feedback(window, cx)));
                block.child(setting_row(
                    "setting feedback",
                    "Send feedback",
                    None,
                    send,
                    first,
                    palette,
                ))
            }
            General::About => {
                let show = button_bezel("about show", "About")
                    .on_click(cx.listener(|this, _, window, cx| this.show_about(window, cx)));
                block.child(setting_row(
                    "setting about",
                    "About footplate",
                    None,
                    show,
                    first,
                    palette,
                ))
            }
            General::File => block.child(self.kept_row(first, mac, palette, cx)),
        }
    }

    /// The row of the file the settings are kept in: its path, cut in the
    /// middle where it is long and whole under the pointer, and what opens
    /// its folder; or that there is nowhere to keep them.
    fn kept_row(
        &self,
        first: bool,
        mac: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .text_size(rems(TYPE_LABEL))
            .child("Settings file");
        let row = group_row("setting file", first, palette).min_h(px(SETTING_ROW));
        let Some(file) = &self.kept else {
            return row.child(
                words.child(
                    div()
                        .debug_selector(|| "settings saved".to_string())
                        .text_color(palette.faint)
                        .child("Not kept: there is no home directory to keep them in."),
                ),
            );
        };
        let path = file.display().to_string();
        let whole = tip_words(path.clone());
        let saved = div()
            .id("settings saved")
            .debug_selector(|| "settings saved".to_string())
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_middle()
            .text_size(rems(TYPE_META))
            .when_some(select::mono(cx), |el, mono| el.font_family(mono))
            .text_color(palette.faint)
            .child(path);
        // As the menu's own command does, the file picked out in its folder.
        let show = {
            let file = file.to_path_buf();
            div()
                .flex_none()
                .child(
                    button_bezel("settings reveal", reveal(mac)).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.system(SystemAct::Reveal(file.clone()), window, cx)
                        },
                    )),
                )
        };
        row.child(words.child(tipped_row(saved, "settings saved", whole)))
            .child(show)
    }

    /// How the window looks: light or dark, and the size of its text.
    fn appearance_setting(&self, stacked: bool, palette: Palette, cx: &mut Context<Self>) -> Div {
        let look = look_segments(
            "look",
            self.settings.look,
            cx.listener(|this, at: &usize, _, cx| this.look(Look::ALL[*at], cx)),
        );
        let look = field_row(
            "setting look",
            "Appearance",
            None,
            look,
            (true, stacked),
            palette,
        );
        let look = tipped_row(
            look,
            "setting look",
            tip_of("Next Appearance", Some(spell("secondary-shift-l", MAC)))
                .help("Auto is the desktop's"),
        );
        let text = self.settings.text;
        // The way back to the usual size stands before the stepper, so that
        // neither of its buttons moves from under the pointer as it comes.
        let usual = (text != settings::TEXT).then(|| {
            tipped(
                button_plain("text usual", "Reset")
                    .on_click(cx.listener(|this, _, _, cx| this.usual_size(cx))),
                "text usual",
                tip_of("Usual Size", Some(spell("secondary-0", MAC))),
            )
        });
        let smaller = tipped(
            button_bezel("text smaller", "−")
                .disabled(text == settings::TEXT_MIN)
                .on_click(cx.listener(|this, _, _, cx| this.resize(-1, cx))),
            "text smaller",
            tip_of("Smaller", Some(spell("secondary--", MAC))),
        );
        let larger = tipped(
            button_bezel("text larger", "+")
                .disabled(text == settings::TEXT_MAX)
                .on_click(cx.listener(|this, _, _, cx| this.resize(1, cx))),
            "text larger",
            tip_of("Larger", Some(spell("secondary-=", MAC))),
        );
        let stepper = div()
            .flex()
            .items_center()
            .gap_2()
            .when(stacked, |el| el.flex_row_reverse())
            .children(usual)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(smaller)
                    .child(
                        div()
                            .debug_selector(|| "text size".to_string())
                            .min_w(rems(2.75))
                            .text_center()
                            .text_size(rems(TYPE_LABEL))
                            .child(format!("{text} px")),
                    )
                    .child(larger),
            );
        let size = field_row(
            "setting text",
            "Text size",
            None,
            stepper,
            (false, stacked),
            palette,
        );
        group("settings group look", palette)
            .child(look)
            .child(size)
    }

    /// What the system tells of: nothing, or the kinds that are chosen, each
    /// with its sound at the row's end, and what the system said where it does
    /// not let footplate notify.
    fn notify_setting(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let notify = self.settings.notifications;
        let on = notify.on;
        let control = switch(
            "notify",
            on,
            None,
            cx.listener(move |this, _: &bool, window, cx| {
                window.focus(&this.focus, cx);
                this.notify_on(!on, cx);
            }),
        );
        let block = group("settings group notify", palette).child(setting_row(
            "setting notify",
            "Notifications",
            Some("About what you can't see in the window right now"),
            control,
            true,
            palette,
        ));
        if !on {
            return block;
        }
        let refused = match &self.permission {
            Some(Permission::Refused(why)) => Some(why.clone()),
            _ => None,
        };
        block
            .children(refused.map(|why| under_row(fault_line("notify said", why, palette))))
            .children(
                [
                    ("mail", "Mail", Kind::Mail),
                    ("decisions", "Decisions", Kind::Decision),
                    ("the yard's notices", "Yard notices", Kind::Notice),
                ]
                .map(|(code, label, kind)| {
                    let id = format!("notify {code}");
                    let selector = id.clone();
                    let heard = format!("sound {code}");
                    let sounds = heard.clone();
                    let sound = notify.chosen(kind).then(|| {
                        Checkbox::new(SharedString::from(heard))
                            .label("Sound")
                            .accessibility_label(format!("sound for {code}"))
                            .text_size(rems(TYPE_LABEL))
                            .checked(notify.sounds(kind))
                            .tab_stop(false)
                            .debug_selector(move || sounds)
                            .on_click(cx.listener(move |this, _: &bool, window, cx| {
                                window.focus(&this.focus, cx);
                                this.notify_sound(kind, cx);
                            }))
                    });
                    group_row(format!("setting {id}"), false, palette)
                        .min_h(px(SETTING_ROW))
                        .child(
                            Checkbox::new(SharedString::from(id))
                                .label(label)
                                .text_size(rems(TYPE_LABEL))
                                .checked(notify.chosen(kind))
                                .tab_stop(false)
                                .debug_selector(move || selector)
                                .on_click(cx.listener(move |this, _: &bool, window, cx| {
                                    window.focus(&this.focus, cx);
                                    this.notify_of(kind, cx);
                                })),
                        )
                        .child(div().flex_1())
                        .children(sound)
                }),
            )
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
                .child(format!("Another name for {name}"))
                .into_any_element(),
            yard_field("name", &self.yard_name).into_any_element(),
            yard_submit("Rename", "yard rename save", busy, cx).into_any_element(),
        ];
        if let Some(said) = &self.yard_said {
            asked.push(self.yard_told(said, palette).into_any_element());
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

    /// Talking with the yard by voice in the settings: the switch, which is
    /// the opt-in, over all of what a voice session sends ([`VOICE_PLAIN`]);
    /// and while it is on, the masked field the OpenAI key is typed in, which
    /// voice speaks, which microphone hears, and how long a session may stand
    /// quiet, with what it costs. The switch alone sends nothing, opens no
    /// connection and reads no key.
    pub(crate) fn voice_setting(
        &self,
        stacked: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let on = self.settings.voice;
        let control = switch(
            "voice",
            on,
            None,
            cx.listener(move |this, _: &bool, window, cx| {
                window.focus(&this.focus, cx);
                this.voice_on(!on, cx);
            }),
        );
        let state = match on {
            // On is not enough to talk: no session starts without a key.
            true if self.voice_key_stands == Some(false) => {
                setting_help("voice state", "Voice needs your OpenAI key", palette)
            }
            true => setting_help("voice state", "Voice is on", palette),
            false => setting_help(
                "voice for",
                "Talk with the yard by voice, in the open conversation",
                palette,
            ),
        };
        let consent = group("settings group voice", palette)
            .child(field_row(
                "setting voice",
                "Voice",
                Some(state),
                control,
                (true, false),
                palette,
            ))
            // What the head says where a session could not be made stands
            // here too, in the words of whoever refused it and never parsed:
            // the keeper's where no key is kept, OpenAI's where it refuses
            // the key, the devices' where the system said no to the
            // microphone, with where that is changed.
            .children(
                self.voice_refusal
                    .clone()
                    .map(|why| under_row(fault_line("voice refused", why, palette))),
            )
            .child(under_row(setting_note("voice plain", VOICE_PLAIN, palette)));
        if !on {
            return vec![consent];
        }
        // Return keeps the key, and so does Save, which stands while one is
        // typed. Leaving the field does not: the key kept is not shown, and
        // half of one typed would take its place.
        let typed = !self.voice_key.read(cx).value().is_empty();
        let key = div()
            .w(rems(SETTING_CONTROL))
            .max_w_full()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .debug_selector(|| "voice key".to_string())
                    .child(kit_input(&self.voice_key)),
            )
            .children(typed.then(|| {
                button_bezel("voice save", "Save")
                    .flex_none()
                    .on_click(cx.listener(|this, _, window, cx| this.submit_voice_key(window, cx)))
            }));
        let idle = self.settings.voice_idle;
        let segments =
            VOICE_IDLES.map(|minutes| (format!("voice idle {minutes}"), format!("{minutes} min")));
        let segments: Vec<_> = segments
            .iter()
            .map(|(code, label)| (code.as_str(), label.as_str(), None))
            .collect();
        let ends = segmented(
            "voice idle",
            &segments,
            VOICE_IDLES
                .iter()
                .position(|minutes| *minutes == idle)
                .unwrap_or(usize::MAX),
            cx.listener(|this, at: &usize, _, cx| this.voice_idle(VOICE_IDLES[*at], cx)),
        );
        // Each picker's line is the one thing to know of its choice: the
        // provider fixes a session's voice when it starts, and the devices
        // open as it does.
        let session = group("settings group session", palette)
            .child(field_row(
                "setting voice key",
                "API key",
                Some(setting_help(
                    "voice key line",
                    "Your OpenAI project's",
                    palette,
                )),
                key,
                (true, stacked),
                palette,
            ))
            .children(
                self.voice_said
                    .clone()
                    .map(|said| under_row(fault_line("voice said", said, palette))),
            )
            .child(field_row(
                "setting voice name",
                "Speaking voice",
                Some(setting_help(
                    "voice pick line",
                    "Heard from the next session on, since OpenAI sets a session's voice when it starts",
                    palette,
                )),
                self.voice_picker(),
                (false, stacked),
                palette,
            ))
            .child(field_row(
                "setting voice microphone",
                "Microphone",
                Some(setting_help(
                    "voice microphone line",
                    "Used from the next session on, since a session opens its microphone as it starts",
                    palette,
                )),
                self.voice_input_picker(),
                (false, stacked),
                palette,
            ))
            // How long a session may stand with nobody speaking: Live bills
            // by the second, so a forgotten one ends itself.
            .child(noted(field_row(
                "setting voice idle",
                "End after",
                None,
                ends,
                (false, stacked),
                palette,
            )))
            .child(under_row(setting_note(
                "voice idle line",
                "With nobody speaking and nothing waited for, since OpenAI bills a session by the second",
                palette,
            )));
        vec![consent, session]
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
        div()
            .w(rems(SETTING_CONTROL))
            .max_w_full()
            .debug_selector(|| "voice pick".to_string())
            .when_some(self.voice_fields.as_ref(), |el, fields| {
                el.child(kit_select(&fields.voice).placeholder(placeholder))
            })
    }

    /// The microphone a voice session hears through, as the kit's Select:
    /// `System default` and each microphone the machine lists
    /// ([`Footplate::read_inputs`]) by what it is called, with the host's id
    /// quiet at the right of its row where another is called the same
    /// ([`microphone_notes`]); gpui's `truncate()` ends either in an
    /// ellipsis where the row narrows. `System default` keeps the choice out
    /// of the settings file; a kept microphone the machine no longer lists
    /// stands in the field via its placeholder.
    pub(crate) fn voice_input_picker(&self) -> Div {
        let placeholder = self.voice_microphone_shown();
        div()
            .w(rems(SETTING_CONTROL))
            .max_w_full()
            .debug_selector(|| "voice microphone".to_string())
            .when_some(self.voice_fields.as_ref(), |el, fields| {
                el.child(kit_select(&fields.microphone).placeholder(placeholder))
            })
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

    /// The question before stopping, which hangs as `hang` says: the agents
    /// in the middle of something by name, the idle ones as a count, and that
    /// their work stays in worktrees. Nothing is stopped until "Stop Them".
    pub(crate) fn stop_question(
        &self,
        down: &setup::Down,
        hang: Hang,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let named = down.named();
        let idle = match (named.is_empty(), down.idle) {
            (true, 0) => "No agent runs.".to_string(),
            (true, 1) => "1 idle agent.".to_string(),
            (true, idle) => format!("{idle} idle agents."),
            (false, 0) => String::new(),
            (false, 1) => "1 more is idle.".to_string(),
            (false, idle) => format!("{idle} more are idle."),
        };
        // Past eight names the list scrolls, so that the buttons stay by the
        // question.
        let agents = div()
            .id("stop agents")
            .debug_selector(|| "stop agents".to_string())
            .max_h(rems(STOP_NAMES))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .children(named.iter().map(|agent| {
                div()
                    .flex_none()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .text_color(palette.faint)
                            .child("\u{2022}"),
                    )
                    .child(div().min_w_0().child(agent.said()))
            }));
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .children((!named.is_empty()).then(|| {
                div()
                    .debug_selector(|| "stop working".to_string())
                    .child("These agents are in the middle of something:")
            }))
            .children((!named.is_empty()).then_some(agents))
            .children((!idle.is_empty()).then(|| {
                div().debug_selector(|| "stop idle".to_string()).child(idle)
            }))
            .child(div().debug_selector(|| "stop worktrees".to_string()).child(
                "What they have not committed stays in their worktrees; the turn they are in is lost.",
            ));
        let buttons = div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                button_bezel("leave running", "Leave Running")
                    .on_click(cx.listener(|this, _, _, cx| this.stop_left(cx))),
            )
            .child(
                button_danger("stop them", "Stop Them", palette)
                    .on_click(cx.listener(|this, _, _, cx| this.stop_confirmed(cx))),
            );
        let ask = Question::new(
            "stop question".to_string(),
            "Stop the yard?".to_string(),
            hang,
        )
        .wide(STOP_WIDE)
        .body(body);
        question_box(ask, buttons, palette, cx, Self::stop_left)
    }

    /// The About card as the kit's Dialog: the icon over which footplate this
    /// is, and which yardr is on this machine, with its version and path. A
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
        let line = |selector: &'static str, words: String, color: Rgba| {
            div()
                .debug_selector(move || selector.to_string())
                .max_w_full()
                .text_color(color)
                .child(words)
        };
        let icon = self.icon.clone();
        let seen = about.seen.clone();
        let close_weak = weak.clone();
        let button_weak = weak;
        dialog
            .w(rems(20.).to_pixels(window.rem_size()))
            .close_button(false)
            .overlay_closable(true)
            .keyboard(true)
            .on_ok(|_, _, _| false)
            .on_close(move |_, _, cx| {
                let _ = close_weak.update(cx, |this, cx| this.shut_about(cx));
            })
            .content(move |content, _, cx| {
                content.child(
                    div()
                        .debug_selector(|| "about card".to_string())
                        .w_full()
                        .pt_4()
                        .flex()
                        .flex_col()
                        .items_center()
                        .text_center()
                        .text_size(rems(TYPE_BODY))
                        .child(img(icon.clone()).size(rems(5.)).flex_none())
                        .child(
                            div()
                                .pt_3()
                                .text_size(rems(TYPE_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("footplate"),
                        )
                        .child(line("about footplate", footplate_words(), palette.faint))
                        // Windows has no yardr of its own, so "not
                        // installed" would promise one.
                        .when(!cfg!(windows), |lines| {
                            lines.child(div().pt_4().max_w_full().child(line(
                                "about yardr",
                                format!("yardr {}", yardr_words(seen.as_ref())),
                                seen_color,
                            )))
                        })
                        .when_some(yardr_place(seen.as_ref()), |lines, place| {
                            lines.child(
                                line("about yardr path", place, palette.faint)
                                    .text_size(rems(TYPE_META))
                                    .when_some(select::mono(cx), |el, mono| el.font_family(mono)),
                            )
                        }),
                )
            })
            .footer(
                DialogFooter::new().justify_center().child(
                    button_bezel("about close", "Close")
                        .tab_stop(false)
                        .on_click(move |_, _, cx| {
                            let _ = button_weak.update(cx, |this, cx| this.shut_about(cx));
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

    /// The sheet that stands where the conversation is, as the rail knows
    /// them.
    pub(crate) fn sheet(&self) -> Sheet {
        match (self.settings_open, self.agents_shown(), self.pages_shown()) {
            (true, _, _) => Sheet::Settings,
            (_, true, _) => Sheet::Yard,
            (_, _, true) => Sheet::Pages,
            // Settings stand over Work, and leave it as it was.
            _ if self.work_shown() => Sheet::Work,
            _ => Sheet::None,
        }
    }

    /// The tile that is lit, if any.
    pub(crate) fn lit_tile(&self) -> Option<Tile> {
        lit(self.rail_view(), self.sheet(), self.model.is_some())
    }

    /// The rail on the window's far left: the room of the window's top line
    /// ([`Footplate::rail_top_part`]), then a tile for each view and one for
    /// the Pages, which scroll where the window is short, and at its foot
    /// the Yard, where one is open, how far the providers are used
    /// ([`Footplate::rail_usage`]) and the settings, which stay in view. The
    /// tile of what shows is filled. A tile carries a dot where something in
    /// it waits, and its tooltip says what in words. While the yard is away
    /// the views and the Pages stand dimmed and take no press; the foot stays
    /// alive, because leaving is its job.
    pub(crate) fn rail(
        &self,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // The modes answer where a yard's rows are there to show.
        let live = self.model.is_some();
        // What waits in the open yard, for the tiles' dots. A reconnecting
        // yard keeps its model for its rows, but it is away and has nothing
        // current to show.
        let away = self.down.is_some();
        let counts = rail_counts(self.model.as_ref(), away);
        // Work, the Pages and the settings stand in every rail. In a low window
        // the tiles stand closer, so that each stays in view.
        // The search's goes first: its key and its command are there without it.
        let high = f32::from(self.panel_spots.window().height);
        let count = self.plugin_rail().len() + 3 + usize::from(self.yard_open());
        let search = rail_has_search(high, count);
        let tile_h = rail_tile_h(high, count + usize::from(search));
        let mut tiles = div()
            .id("rail modes")
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .pt(px(RAIL_PAD_TOP))
            .overflow_y_scroll();
        if search {
            tiles = tiles.child(self.search_tile(palette, cx).min_h(px(tile_h)));
        }
        let lit = self.lit_tile();
        let work = rail_tile(
            "home",
            super::ui::work_glyph(tile_ink(live, palette)).into_any_element(),
            "Work",
            lit == Some(Tile::Work),
            live,
            None,
            match live {
                true => tip_words("Work"),
                false => tip_words("Work").help(RAIL_AWAY),
            },
            palette,
        )
        .min_h(px(tile_h))
        .when(live, |tile| {
            tile.on_click(cx.listener(|this, _, window, cx| this.show_work(window, cx)))
        });
        tiles = tiles.child(work);
        for view in self.plugin_rail() {
            let ink = tile_ink(live, palette);
            let glyph: AnyElement = match view {
                View::Mode(Mode::Chat) => lamp_glyph(ink).into_any_element(),
                View::Mode(Mode::Decisions) => semaphore_glyph(ink).into_any_element(),
                View::Mode(Mode::Timetable) => track_glyph(ink).into_any_element(),
                View::Plugin(ref p) if p.icon == "cabin" => {
                    super::ui::signalbox_glyph(ink).into_any_element()
                }
                View::Plugin(_) => track_glyph(ink).into_any_element(),
            };
            // What waits, as a dot at the glyph's corner, and in words in
            // the tooltip. A tile may have its words and no dot: the beads
            // to move stand in Decide's tooltip and call the person with no
            // mark. Mail and decisions wait on the person reading, so theirs
            // is in the accent; changed beads ask nothing of them, so Lines'
            // is quiet.
            let said = match view {
                View::Mode(mode) => counts.and_then(|counts| counts.rail(mode)),
                View::Plugin(_) => None,
            };
            let keys = format!(
                "{} or {}",
                spell("secondary-[", MAC),
                spell("secondary-]", MAC)
            );
            let tip = tip_of(view.label().to_owned(), Some(keys));
            let tip = match (live, said.as_ref()) {
                (false, _) => tip.help(RAIL_AWAY),
                (true, Some((_, words))) => tip.help(words.clone()),
                (true, None) => tip,
            };
            let waits = said.is_some_and(|(label, _)| label.is_some());
            let dot = waits.then_some(match view {
                View::Mode(Mode::Timetable) => palette.faint,
                _ => palette.accent,
            });
            let tile = rail_tile(
                &format!("rail {}", view.name()),
                glyph,
                view.label(),
                lit.is_some() && lit == self::lit(view.clone(), Sheet::None, true),
                live,
                dot,
                tip,
                palette,
            )
            .min_h(px(tile_h));
            #[cfg(all(debug_assertions, unix))]
            let posed = view == View::Mode(Mode::Chat)
                && self.pages_shown()
                && matches!(self.pages.page, Some((_, super::pages::Read::Here(_))));
            let tile =
                tile.when(live, |tile| {
                    tile.on_click(cx.listener(move |this, _, window, cx| {
                        this.press_view(view.clone(), window, cx)
                    }))
                });
            #[cfg(all(debug_assertions, unix))]
            let tile = div()
                .flex_none()
                .child(tile)
                .when(posed, crate::shot::crew_tile);
            tiles = tiles.child(tile);
        }
        let tiles = tiles.child(self.pages_tile(palette, cx).min_h(px(tile_h)));
        let providers = self.yard_open().then(|| {
            (self.model.as_ref())
                .filter(|model| model.providers_offered())
                .map_or(0, |model| {
                    model.providers_needing(&chrono::Utc::now()).len()
                })
        });
        // The gear carries the Yard tile's mark where a newer footplate is
        // out, and its tooltip says so.
        let newer = self.update_told();
        let gear = rail_tile(
            "settings",
            gear_glyph(palette.text).into_any_element(),
            "Settings",
            lit == Some(Tile::Settings),
            true,
            newer.is_some().then_some(palette.accent),
            gear_tip(newer.as_ref()),
            palette,
        )
        .min_h(px(tile_h))
        .on_click(cx.listener(|this, _, window, cx| this.toggle_settings(window, cx)));
        #[cfg(all(debug_assertions, unix))]
        let gear = crate::shot::gear_tip(div()).child(gear);
        div()
            .debug_selector(|| "rail".to_string())
            .w(px(RAIL))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .pb(px(RAIL_PAD_FOOT))
            .bg(palette.side)
            .text_size(px(rail_label(self.settings.rem().into())))
            .line_height(rems(RAIL_LABEL_LINE / 16.))
            .child(
                band(top, palette)
                    .debug_selector(|| "rail band".to_string())
                    .child(self.rail_top_part(cx)),
            )
            .child(tiles)
            .children(
                providers.map(|needing| self.agents_tile(needing, palette, cx).min_h(px(tile_h))),
            )
            .children(self.rail_usage(tile_h, !away, palette, cx))
            .child(gear)
    }

    /// The left column: the open yard's head and what there is to say of it
    /// ([`Footplate::column_of`]), outside what scrolls, and `body` beneath.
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

    /// The left column's shell at `width`: the open yard's head on the
    /// window's top line, the status row under it where there is something to
    /// say, a row for each crew member that waits at a prompt, and `body`. It
    /// stands on the rail's ground, so that the two read
    /// as one side of the window, with one line between it and the pane.
    /// Build's column of the yardmaster's conversation stands in it at its
    /// own width.
    pub(crate) fn column_of(
        &self,
        width: Div,
        body: impl IntoElement,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        width
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.side)
            .border_r_1()
            .border_color(palette.line)
            .child(self.yard_head(top, palette, cx))
            .children(self.status_row(palette, cx))
            .children(self.blocked_rows(palette, cx))
            .child(body)
    }

    /// A row for each crew member that waits at a prompt in its pane, with
    /// its screen one press away. It stands in the column's shell, so that it
    /// is seen in whatever list is open, and over the first run, and nothing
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
                    .items_center()
                    .gap_2()
                    .pl(px(super::metrics::HEAD_INSET))
                    .pr_2()
                    .py_1()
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
                .list_building(model, palette, top, cx)
                .into_any_element(),
            Mode::Timetable => self
                .list_timetable(model, palette, top, window, cx)
                .into_any_element(),
        }
    }

    /// What stands in the list's place while Build is open: the yardmaster's
    /// conversation in a column of its own, the one the Crew view draws with
    /// the composer asking what to change, or nothing where the window is
    /// too narrow for it and the line has the width instead.
    pub(crate) fn list_building(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        if !model.beside() {
            return div();
        }
        let thread = self
            .talk_conversation(model, model::YARDMASTER, Thread::Column, palette, cx)
            .into_any_element();
        let wide = build_column(self.panel_spots.window().width, self.settings.rem().into());
        self.column_of(div().w(px(wide)), thread, palette, top, cx)
            .debug_selector(|| "build column".to_string())
    }

    /// The window says whether it is wide enough for the yardmaster's column
    /// beside a flow in Build, whenever it draws: a resize, a yard found
    /// again with a model that does not know yet. What it has for the
    /// context drawer that stands is kept here too, for the frame, at the
    /// text size this frame is drawn in.
    pub(crate) fn sync_room(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (wide, rem) = (window.viewport_size().width, f32::from(self.settings.rem()));
        self.context_room = (self.context_stands()).then(|| context_room(wide, rem));
        self.sync_page_keys(window, cx);
        // Build's column gives way to a context drawer as the list does.
        let room = build_column_fits(wide, rem) && !self.list_gives_way();
        if self.model.as_ref().is_some_and(|m| m.room() != room) {
            self.change(cx, |m| m.set_room(room));
        }
        let several = self.several_yards();
        if self
            .model
            .as_ref()
            .is_some_and(|m| m.several_stale(several))
        {
            self.change(cx, |m| m.set_several(several));
        }
    }

    /// A context drawer that is a page leaves the pane undrawn, and a key
    /// pressed in a field that is not drawn goes nowhere: the window has the
    /// keys meanwhile. What had them has them again after, but where another
    /// row or a sheet took the page's place: what is typed there is not the
    /// line's. Under a picture, a screen or another yard's list it waits.
    fn sync_page_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.line.focus_handle(cx);
        let row = self.model.as_ref().and_then(|m| m.selected().cloned());
        if self.context_paged() {
            let card = self.inline_focused_at(window, cx).zip(window.focused(cx));
            if line.is_focused(window) || card.is_some() {
                self.keys_wait = Some(super::context::KeysWait { row, card });
            } else if !self.build_field_focused(window, cx) {
                return;
            }
            window.focus(&self.focus.clone(), cx);
        } else if !self.covered()
            && let Some(wait) = self.keys_wait.take()
            && wait.row == row
            && !self.sheet_open()
            && self.focus.is_focused(window)
        {
            let card = (wait.card).filter(|(at, _)| self.inline_cards.contains_key(at));
            window.focus(&card.map_or(line, |(_, card)| card), cx);
        }
    }

    /// The width of the pane beside the list, or of the pane alone where the
    /// list is hidden, in the window `window` draws, less the drawer that
    /// stands beside it.
    pub(crate) fn pane(&self, window: &Window) -> f32 {
        let (wide, rem) = (window.viewport_size().width, f32::from(window.rem_size()));
        pane_width(wide, rem, self.list_stands()) - self.drawer_beside(window)
    }

    /// What a drawer takes of the pane it stands beside: the context
    /// drawer's width, the bead drawer's, or nothing.
    fn drawer_beside(&self, window: &Window) -> f32 {
        let (wide, rem) = (window.viewport_size().width, f32::from(window.rem_size()));
        let beside = |width: f32| width.max(width / 16. * rem);
        if self.context_stands() && context_room(wide, rem) != ContextRoom::Page {
            beside(CONTEXT_WIDTH)
        } else if self.drawer.is_some() && drawer_fits(wide, rem) {
            self.inspector.width
        } else {
            0.
        }
    }

    /// The window says whether something stands in the open row's place,
    /// whenever it draws, so that the model marks nothing read that the
    /// window does not show.
    pub(crate) fn sync_covered(&mut self, cx: &mut Context<Self>) {
        let covered = self.talk_covered();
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
    pub(crate) fn flow_pane(&self, model: &Model, window: &Window) -> f32 {
        let (wide, rem) = (window.viewport_size().width, f32::from(window.rem_size()));
        match model.flow_view() == FlowView::Build {
            true => build_pane(wide, rem, model.beside()) - self.drawer_beside(window),
            false => self.pane(window),
        }
    }

    /// What the mode's rows scroll in: each mode stands where it stood, and
    /// moves only for a row chosen by a key or from another place
    /// ([`Footplate::row_in_view`]).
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

    /// What brings a row of [`Footplate::list_body`] in view, in the frame
    /// after it was opened from elsewhere than by a press on it (`row_to`),
    /// where it is the chosen one; the `first` of its list with the head over
    /// it. Of an ask that has two rows, the first alone.
    pub(crate) fn row_in_view(&self, chosen: bool, first: bool) -> Option<AnyElement> {
        self.row_in_view_of(&self.rows, chosen, first)
    }

    /// The same in a list that scrolls by `rows`.
    pub(crate) fn row_in_view_of(
        &self,
        rows: &ScrollHandle,
        chosen: bool,
        first: bool,
    ) -> Option<AnyElement> {
        (chosen && self.row_to.take())
            .then(|| super::agents::brings_in_view(rows, first).into_any_element())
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
        // Each group by the name a test and the folds know it by, and the
        // title it wears.
        let groups = [
            ("This yard's crew", "Crew", model.crew_rows()),
            ("Linked yards", "Linked Yards", model.linked_rows()),
            ("People", "People", model.people_rows()),
        ];
        let mut body = self.list_body();
        if groups.iter().all(|(_, _, rows)| rows.is_empty()) {
            body = body.child(
                div()
                    .debug_selector(|| "chat nobody".to_string())
                    .mx(px(LIST_INSET))
                    .px(px(ROW_SIDE))
                    .py_3()
                    .text_size(rems(crate::theme::TYPE_BODY))
                    .text_color(palette.faint)
                    .child("Nobody to write to yet."),
            );
        }
        let mut first = true;
        for (code, title, rows) in groups {
            if rows.is_empty() {
                continue;
            }
            // A press on the head folds the group to it, and opens it
            // again; folded, the open row still stands under it.
            let folded = self.groups_folded.contains(code);
            body = body.child(
                group_head(code, title, Some(rows.len()), Some(!folded), palette)
                    .id(SharedString::from(format!("group fold {code}")))
                    .debug_selector(move || format!("group fold {code}"))
                    .hover(|style| style.text_color(palette.text))
                    .active(|style| style.text_color(palette.text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.groups_folded.remove(code) {
                            this.groups_folded.insert(code);
                        }
                        cx.notify();
                    })),
            );
            for row in rows {
                if folded && !row.selected {
                    continue;
                }
                let sel = Selected::Conversation(row.name.clone());
                let in_view = self.row_in_view(row.selected, std::mem::take(&mut first));
                body = body.child(self.row(row, sel, in_view, palette, cx));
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
            self.row(row, sel, None, palette, cx)
        });
        let foot = div()
            .debug_selector(|| "yard log foot".to_string())
            .flex_none()
            .border_t_1()
            .border_color(palette.line)
            .bg(palette.side)
            .py_1()
            .children(notes)
            .child(self.row(yard, Selected::Yard, None, palette, cx));
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(super::ui::scrolls(body, &self.rows))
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
        let names: Vec<(&str, &str)> = route
            .stages
            .iter()
            .map(|stage| (stage.name.as_str(), stage.shown.as_str()))
            .collect();
        Self::stage_strip(&names, Some(route.current), bead, palette, what)
    }

    /// A strip of stages as [`Footplate::route_strip`] draws a bead's
    /// route, with `current` the one the bead stands at, or none for a
    /// strip no bead is on, which reads every stage ahead: Build's other
    /// flows. Each is its id and what it is called. `id` names the strip in its
    /// selectors beside `what`.
    pub(crate) fn stage_strip(
        stages: &[(&str, &str)],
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
        for (n, (stage, shown)) in stages.iter().enumerate() {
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
            let stop = div()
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
                        .text_size(rems(TYPE_META))
                        .text_color(label)
                        .when(here, |el| el.font_weight(FontWeight::SEMIBOLD))
                        .child(shown.to_string()),
                );
            let key = format!("{what} stage {id} {stage}");
            strip = strip.child(ui::named(stop, key, shown, stage));
        }
        strip
    }

    /// One conversation's row, or the yard's: a mark for its state where it
    /// has one (every row keeps the mark's room, so the names stand in one
    /// line), the name, and at the right a dot and a number while mail in it
    /// is unread. A second line stands only where it says more than the mark
    /// and the group do ([`model::Row::says`]); the rest is in the tooltip. A
    /// linked name's peer suffix stands in its own colour, past a name that
    /// still ends in an ellipsis before it. No row carries Screen: the open
    /// conversation's head has it. `in_view` stands in a row that is to come
    /// in view.
    pub(crate) fn row(
        &self,
        row: Row,
        sel: Selected,
        in_view: Option<AnyElement>,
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
        // The lamp: a crew member's state, a dot where it works or waits, a
        // ring where it rests and a triangle where it failed, in the room
        // every row keeps for one, so that all the names stand in one line.
        let dot = row.dot.map(|state| {
            super::ui::status_mark(crew_shape(state), crew_dot(state, palette), palette)
                .debug_selector(|| format!("row dot {}", name))
        });
        let lamp = div()
            .flex_none()
            // The row's own gap stands after it, which is a lamp's.
            .w(px(ROW_LAMP))
            .h(select::line_of(TYPE_LABEL))
            .flex()
            .items_center()
            .children(dot);
        // What the mark and the group cannot say, under the name; the rest is
        // in the tooltip.
        let says = row.says().map(str::to_string);
        let shell = row_shell(id.clone(), row.selected, palette)
            .when(says.is_some(), |el| el.min_h(px(ROW_TWO)).items_start())
            .on_click(
                cx.listener(move |this, _, window, cx| this.row_pressed(sel.clone(), window, cx)),
            );
        super::ui::tipped_row(shell, &id, {
            // The row itself says its line only where its mark does not.
            let tip = super::ui::tip_words(super::words::capital(&row.line));
            match row.unread {
                0 => tip,
                unread => tip.help(unread_words(unread)),
            }
        })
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
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(div().min_w_0().truncate().child(who))
                                .children(peer.map(|peer| {
                                    div()
                                        .debug_selector(|| format!("row peer {}", name))
                                        .flex_none()
                                        .font_weight(FontWeight::NORMAL)
                                        .text_color(palette.peer)
                                        .child(peer)
                                })),
                        ),
                )
                .children(says.map(|says| {
                    div()
                        .debug_selector(|| format!("row says {}", name))
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .truncate()
                        .child(says)
                })),
        )
        // Unread mail waits on the person reading: a dot in the accent
        // and how many. The yard's notices wait for nobody, so theirs is
        // the number alone, quiet.
        .when(row.unread > 0, |el| {
            el.child(
                div()
                    .flex_none()
                    .debug_selector(|| format!("row unread {}", name))
                    .h(select::line_of(TYPE_LABEL))
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(rems(TYPE_META))
                    .text_color(match is_yard {
                        true => palette.faint,
                        false => palette.text,
                    })
                    .when(!is_yard, |el| {
                        el.child(super::ui::status_mark(
                            super::ui::MarkShape::Dot,
                            palette.accent,
                            palette,
                        ))
                    })
                    .child(row.unread.to_string()),
            )
        })
        .children(in_view)
    }

    /// The width of the column a conversation in the pane is read in: what
    /// the list and the drawer that stands beside it leave of the window.
    fn talk_room(&self, window: &Window) -> f32 {
        letters_column(self.pane(window), f32::from(window.rem_size()))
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
        // Beside Build's line the conversation is the column's, which says so
        // itself.
        if !model.building() {
            self.letters_room.set(self.talk_room(window));
        }
        let room = (self.pane(window), f32::from(window.rem_size()));
        match model.selected() {
            Some(Selected::Conversation(with)) => self
                .talk_conversation(model, with, Thread::Pane, palette, cx)
                .into_any_element(),
            Some(Selected::Yard) => {
                let rem = f32::from(window.rem_size());
                let counted = notices_head_counts(self.pane(window), rem);
                self.talk_yard(model, counted, palette, cx)
                    .into_any_element()
            }
            Some(Selected::AllYards) => self.talk_all_yards(palette, cx).into_any_element(),
            Some(Selected::Arrivals) => self
                .talk_arrivals(model, self.pane(window), window, palette, cx)
                .into_any_element(),
            Some(Selected::Line(line)) => self
                .talk_flow(model, line, self.pane(window), window, palette, cx)
                .into_any_element(),
            Some(Selected::Flow(depot, name, flow_type)) => self
                .talk_flow_list(
                    model,
                    depot,
                    name,
                    flow_type,
                    self.flow_pane(model, window),
                    window,
                    palette,
                    cx,
                )
                .into_any_element(),
            Some(Selected::NoLine) => self.talk_no_line(model, palette, cx).into_any_element(),
            Some(Selected::Bead(bead)) => {
                let page = self
                    .talk_bead(model, bead, &self.decision, true, palette, cx)
                    .into_any_element();
                self.recheck_page(window, cx);
                page
            }
            Some(Selected::Decision(_) | Selected::Waiting(_)) => self
                .talk_decide(model, window, palette, cx)
                .into_any_element(),
            Some(Selected::Decided(bead, ask)) => {
                self.recheck_dealt(window, cx);
                self.talk_decided(model, bead, *ask, palette, cx)
                    .into_any_element()
            }
            // The Yard view's: no row of a mode opens them.
            Some(people @ (Selected::Grants | Selected::Teammates | Selected::Pairing)) => self
                .talk_people(model, people, room, palette, cx)
                .into_any_element(),
            // Decide with no card open: its pane says so, or shows the
            // section of the column that is open.
            None if self.mode() == Mode::Decisions => self
                .talk_decide(model, window, palette, cx)
                .into_any_element(),
            // A mode with no row open.
            None => {
                let (glyph, title, sentence) = match self.mode() {
                    Mode::Chat => (
                        super::ui::bot_glyph(32., palette.faint).into_any_element(),
                        "No Conversations",
                        "This yard has no crew yet, and no linked yard exposes anyone to it.",
                    ),
                    Mode::Decisions => (
                        super::ui::person_glyph(32., palette.faint).into_any_element(),
                        "Nothing Waits for You",
                        "",
                    ),
                    Mode::Timetable => (
                        super::ui::track_glyph_at(32., palette.faint).into_any_element(),
                        "Nothing Under Way",
                        "",
                    ),
                };
                super::ui::empty_state("talk empty", glyph, title, sentence, None, palette)
                    .into_any_element()
            }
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
                false => button,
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

    /// The bead sidebar at the window's right: one bead beside what is open,
    /// as [`Footplate::talk_bead`] draws it under its toolbar
    /// ([`Footplate::inspector_toolbar`]), with the cheatsheet's hint below
    /// and its left edge to drag. None where no bead is open in it. The
    /// reading pane narrows to make room; beside a line's beads, in a window
    /// with no room for both, it stands over them.
    pub(crate) fn talk_drawer(
        &self,
        model: &Model,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let bead = self.drawer.clone()?;
        Some(motion::enter(
            div()
                .w(px(self.inspector.width))
                .relative()
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .bg(palette.ground)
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
                // The cheatsheet's hint at the drawer's foot, while the
                // window draws its key hints: where it draws none the bead
                // has the foot's height.
                .children(self.hints().then(|| {
                    div()
                        .flex_none()
                        .px(px(super::metrics::PANE_SIDE))
                        .py_2()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .text_size(rems(TYPE_META))
                        .child(keys_hint("keys hint drawer", cx))
                }))
                .child(self.inspector_grip(palette, cx)),
            "drawer enters",
            motion::Kind::Slide,
            motion::Side::Below,
            cx,
        ))
    }
}

/// What the settings call the row that turns the window's key hints on and
/// off (`Footplate::hints`).
pub(crate) const KEY_HINTS_NAME: &str = "Show key hints";

/// What the settings say under that name: where a key is found while the
/// window draws no hint of it.
pub(crate) const KEY_HINTS_WHERE: &str = "While it is off, a button says its key under the pointer";

/// What the settings call the row that opens the cheatsheet, where `?` is no
/// key, and what its button reads.
pub(crate) const KEY_SHEET_NAME: &str = "Keyboard shortcuts";
pub(crate) const KEY_SHEET_LINK: &str = "Show";

/// What the row says of `?`: it opens the sheet of the view it is pressed in
/// and no other, and is a typed character while a line has the keys, which
/// Esc gives back. The words promise no more than that.
pub(crate) const KEY_SHEET_WHERE: &str =
    "? shows those of the view it is pressed in, after Esc where text is being typed";

/// Whether a screenshot state draws the window's key hints where its
/// settings choose neither: as a Mac's default has them, the pictures'
/// system, but for the state that shows them on. A debug build's alone.
#[cfg(debug_assertions)]
pub(crate) fn shot_hints(state: &str) -> bool {
    state == "key-hints" || settings::key_hints_default(true)
}

/// The window a screenshot is taken of as its switches ask for it (shot.rs),
/// each of them on its own: its text at another size, the window as a
/// system that is no Mac has it, under the desktop's own title bar, and the
/// key hints drawn. A debug build's alone, and with a socket, as the shots.
#[cfg(all(debug_assertions, unix))]
fn shot_switched(
    switches: crate::shot::Switches,
    settings: &mut Settings,
    means: &mut super::firstrun::Means,
) {
    if let Some(text) = switches.text {
        settings.text = text;
    }
    if switches.other {
        means.apple = false;
        means.titlebar = None;
    }
    if switches.hints {
        means.hints = true;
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
        | Ok("pages-unread")
        | Ok("mail")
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
fn shot_section(state: &str) -> Option<Section> {
    match state {
        "settings" => Some(Section::ThisWindow),
        "settings-appearance" => Some(Section::Appearance),
        "settings-yards" => Some(Section::Yards),
        "settings-yards-rename" => Some(Section::Yards),
        "member-pair" => Some(Section::Yards),
        "settings-notifications" => Some(Section::Notifications),
        "updates-current" | "updates-available" => Some(Section::Updates),
        "settings-voice" | "settings-voice-list" | "settings-voice-microphone" => {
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
        | Ok("keys") => {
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
        Ok("decide-triage" | "toast-moved") => {
            return Some(Selected::Waiting("yardr-26fw".into()));
        }
        Ok("decide-menu") => {
            return Some(Selected::Waiting("footplate-s5b9".into()));
        }
        Ok(
            "decide-ask" | "key-hints" | "other-menu" | "quick" | "quick-typed" | "toast-done"
            | "toast-fault" | "toast-answered" | "toast-undo",
        )
        | Ok("decide-unfolded")
        | Ok("decide-ask-long") => {
            return Some(Selected::Decision("yd-p1js".into()));
        }
        Ok("decide-many") => return Some(Selected::Decision("yardr-55a8".into())),
        Ok("decide-run" | "decide-run-refused" | "behind") => {
            return Some(Selected::Decision("yardr-qbhp".into()));
        }
        Ok("held-message") | Ok("decide-several") => {
            return Some(Selected::Decision("bead-s".into()));
        }
        Ok("decide-several-decided") => return Some(Selected::Decided("bead-s".into(), 68)),
        Ok("decide-aside") => return Some(Selected::Decided("bead-p".into(), 21)),
        Ok("decide-aside-decline") => return Some(Selected::Decided("bead-p".into(), 22)),
        Ok("decide-aside-gone" | "toast-kept") => {
            return Some(Selected::Decided("bead-p".into(), 21));
        }
        Ok("decide-words") => return Some(Selected::Decision("yardr-n8ta".into())),
        Ok("decide-default") => return Some(Selected::Decision("footplate-q2rd".into())),
        Ok("decide-general") => return Some(Selected::Decision("signalbox-cw5t".into())),
        Ok("decide-ran-out") => return Some(Selected::Decision("footplate-q2rd".into())),
        Ok("decide-default-taken") | Ok("decide-default-change") => {
            return Some(Selected::Decided("signalbox-cw5t".into(), 9));
        }
        Ok("decide-files") | Ok("decide-files-texts") => {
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
        | Ok("lines-context" | "lines-overview")
        | Ok("lines-no-flow" | "lines-no-flow-form")
        | Ok("lines-served") => return Some(Selected::Arrivals),
        Ok(state) if state.starts_with("lines-all-yards") => {
            return Some(Selected::AllYards);
        }
        Ok("names-all-yards") => return Some(Selected::AllYards),
        Ok("names-flow" | "names-stage") => {
            let flow = "starter.default".into();
            return Some(Selected::Flow("shop".into(), flow, "".into()));
        }
        Ok("arrival") => return Some(Selected::Bead("yd-zulu".into())),
        Ok("flow") => return Some(Selected::Line("yardr".into())),
        Ok("lines-no-flow-depot") => return Some(Selected::Line("drafts".into())),
        Ok("lines-assign-rows" | "lines-assign" | "lines-assign-new") => {
            return Some(Selected::NoLine);
        }
        Ok("lines-board" | "lines-lamps" | "lines-depot") => {
            return Some(Selected::Line("footplate".into()));
        }
        Ok(
            "lines-flow"
            | "lines-folded"
            | "lines-bead"
            | "lines-away"
            | "lines-board-wide"
            | "lines-view-refused"
            | "lines-view-failed"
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
        Ok("build-typed") => {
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
        Ok("line-stage-edit") | Ok("line-stage-review") | Ok("line-stage-drift-drawer") => {
            return Some(Selected::Line("yardr".into()));
        }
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
        Ok("decide-none" | "decide-clear" | "decide-next")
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

/// The head pill a filtered panel shot picks before the shot: moving for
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

    /// A toast stands at the foot's end, over each button it would cover and
    /// over a command that is to be read: not over one so tall that it would
    /// stand on the window's top line, which it leaves where it is.
    #[test]
    fn a_toast_stands_clear_of_buttons_and_of_a_command_with_room_over_it() {
        let at = |x: f32, y: f32, wide: f32, high: f32| {
            gpui::Bounds::new(gpui::point(px(x), px(y)), gpui::size(px(wide), px(high)))
        };
        let room = at(0., 0., 1000., 700.);
        let place = |buttons: &[_], commands: &[_], links: &[_]| {
            let size = gpui::size(px(400.), px(80.));
            f32::from(toast_place(room, size, buttons, commands, links).y)
        };
        assert_eq!(place(&[], &[], &[]), 608.);
        assert_eq!(place(&[], &[at(0., 640., 580., 40.)], &[]), 608.);
        assert_eq!(place(&[at(700., 640., 90., 28.)], &[], &[]), 548.);
        assert_eq!(place(&[], &[at(300., 500., 600., 150.)], &[]), 408.);
        // Over the button it would cover the command, and goes over that.
        let (button, command) = (at(700., 660., 90., 28.), at(300., 500., 600., 150.));
        assert_eq!(place(&[button], &[command], &[]), 408.);
        assert_eq!(place(&[button], &[at(300., 60., 600., 590.)], &[]), 568.);
        // Over the command it would cover the card's link, and goes over that
        // too where there is room, and else over the command alone.
        let link = at(800., 460., 120., 24.);
        assert_eq!(place(&[button], &[command], &[link]), 368.);
        let (link, command) = (at(800., 130., 120., 24.), at(300., 220., 600., 430.));
        assert_eq!(place(&[button], &[command], &[link]), 128.);
    }

    /// One tile of the rail is lit at most: the sheet's while one stands,
    /// else the view's while there are rows to show, else none.
    #[test]
    fn one_tile_at_most_is_lit() {
        let views = [
            (View::Mode(Mode::Chat), Tile::Crew),
            (View::Mode(Mode::Decisions), Tile::Decide),
            (View::Mode(Mode::Timetable), Tile::Lines),
        ];
        let sheets = [
            (Sheet::Settings, Tile::Settings),
            (Sheet::Yard, Tile::Yard),
            (Sheet::Pages, Tile::Pages),
        ];
        for (view, tile) in views {
            for live in [true, false] {
                for (sheet, own) in &sheets {
                    assert_eq!(lit(view.clone(), *sheet, live).as_ref(), Some(own));
                }
                let none = lit(view.clone(), Sheet::None, live);
                assert_eq!(none, live.then(|| tile.clone()));
            }
        }
    }

    /// The rail's top is the traffic lights' on a Mac, which has a menu bar,
    /// and the window's own menu's elsewhere.
    #[test]
    fn the_rail_s_top_holds_the_lights_or_the_menu() {
        assert_eq!(rail_top(true), RailTop::Lights);
        assert_eq!(rail_top(false), RailTop::Menu);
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

    /// A screenshot draws the window as a Mac's default has its key hints,
    /// on whatever system it is taken, so the pictures show what a Mac's
    /// person sees first; the key-hints state alone shows them on. A debug
    /// build's alone, as the shots are.
    #[cfg(debug_assertions)]
    #[test]
    fn a_shot_has_the_mac_s_key_hints_but_for_the_state_that_shows_them() {
        assert_eq!(shot_hints("decide-ask"), settings::key_hints_default(true));
        assert_eq!(shot_hints("settings"), settings::key_hints_default(true));
        assert!(shot_hints("key-hints"));
    }

    /// Each switch of a screenshot changes its own part of the window and
    /// nothing else: the text's size, the system it is drawn as, the hints.
    #[cfg(all(debug_assertions, unix))]
    #[test]
    fn a_shot_s_switches_each_change_one_thing() {
        use crate::shot::Switches;
        use crate::window::firstrun::Means;

        let posed = |switches: Switches| {
            let mut settings = Settings::default();
            let mut means = Means {
                apple: true,
                hints: false,
                titlebar: Some(Rc::new(|_, _, _| {})),
                ..Means::real()
            };
            shot_switched(switches, &mut settings, &mut means);
            (
                settings.text,
                means.apple,
                means.titlebar.is_some(),
                means.hints,
            )
        };
        let off = Switches::default();
        assert_eq!(posed(off), (settings::TEXT, true, true, false));
        let text = Switches {
            text: Some(18),
            ..off
        };
        assert_eq!(posed(text), (18, true, true, false));
        let other = Switches { other: true, ..off };
        assert_eq!(posed(other), (settings::TEXT, false, false, false));
        let hints = Switches { hints: true, ..off };
        assert_eq!(posed(hints), (settings::TEXT, true, true, true));
    }

    /// The row that turns the key hints off says where a key is found then,
    /// and the row of the sheet what `?` opens: the sheet of the view it is
    /// pressed in, not of every view; and where text is typed it is a
    /// character until esc.
    #[test]
    fn the_key_hints_rows_say_where_the_keys_are_found_when_they_are_off() {
        assert_eq!(KEY_HINTS_NAME, "Show key hints");
        assert_eq!(KEY_SHEET_NAME, "Keyboard shortcuts");
        for named in ["While it is off", "under the pointer"] {
            assert!(KEY_HINTS_WHERE.contains(named), "{named}");
        }
        for named in [
            "?",
            "of the view it is pressed in",
            "after Esc where text is being typed",
        ] {
            assert!(KEY_SHEET_WHERE.contains(named), "{named}");
        }
        assert!(!KEY_SHEET_WHERE.contains("every key"));
    }

    /// The General settings have the item's switch and its mark where the
    /// system draws one, and neither on Windows, where nothing is said of it;
    /// Feedback stands where it is offered. The rest is every system's.
    #[test]
    fn the_general_rows_are_each_system_s_own() {
        use crate::window::firstrun::has_tray;
        use General::*;

        let help = vec![Shortcuts, Feedback, About];
        for os in ["macos", "linux"] {
            assert_eq!(
                general_groups(has_tray(os), true),
                [vec![KeyHints, Item, Mark], help.clone(), vec![File]],
                "{os}"
            );
        }
        assert_eq!(
            general_groups(has_tray("windows"), true),
            [vec![KeyHints], help, vec![File]]
        );
        assert_eq!(
            general_groups(true, false)[1],
            [Shortcuts, About],
            "feedback is not offered"
        );
    }

    /// Closing the window hides it on a Mac and keeps it in the scratchpad
    /// under sway, and the words say so there and nowhere else; what off
    /// means is said on each.
    #[test]
    fn what_closing_does_is_said_as_each_system_does_it() {
        use settings::System;

        let (mac, other) = (closing_words(System::Mac), closing_words(System::Linux));
        let sway = closing_words(System::Sway);
        for named in [
            "keeps it in the scratchpad",
            "Ctrl+Q quits",
            "with no bar that draws it, closing quits",
        ] {
            assert!(sway.contains(named), "{named}");
            assert!(!other.contains(named), "{named}");
        }
        for named in [
            "closing the window hides footplate",
            "goes on following its yards",
            "a click on its icon in the dock",
            "\u{2318}Q quits",
            "Off, there is no item and closing quits",
        ] {
            assert!(mac.contains(named), "{named}");
        }
        for named in [
            "the desktop's tray",
            "its menu lists the yards",
            "Off, there is no item",
        ] {
            assert!(other.contains(named), "{named}");
        }
        assert!(!other.contains("closing"));
    }

    /// A wide control stands beside its words in the pane the window opens
    /// with, and under them in the narrowest one, and in one whose text has
    /// outgrown it.
    #[test]
    fn a_wide_control_goes_under_its_words_where_the_pane_is_narrow() {
        let at = |window: f32, rem: f32| {
            setting_stacks(pane_width_at(AGENTS_LIST, px(window), rem), rem)
        };
        assert!(!at(1280., 16.));
        assert!(!at(960., 16.));
        assert!(at(super::super::metrics::WINDOW_MIN, 16.));
        assert!(at(960., 32.));
    }

    /// A microphone's id is beside its name only where another is called the
    /// same: it is what tells the two apart, and says nothing else.
    #[test]
    fn a_microphone_s_id_is_said_where_its_name_is_not_enough() {
        let input = |id: &str, name: &str| Input {
            id: id.into(),
            description: name.into(),
        };
        let listed = [
            input("coreaudio:A", "USB Microphone"),
            input("coreaudio:B", "Jabra"),
            input("coreaudio:C", "USB Microphone"),
        ];
        assert_eq!(
            microphone_notes(&listed),
            ["coreaudio:A", "", "coreaudio:C"]
        );
        assert_eq!(microphone_notes(&listed[1..]), ["", ""]);
        assert!(microphone_notes(&[]).is_empty());
    }
}
