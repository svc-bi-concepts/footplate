//! What a person set and the window keeps between runs: the text size, the
//! look, the yards it can show and which of them is open, what the system
//! tells of, and whether footplate stays up in the menu bar. One small JSON file where the platform has a program's own
//! configuration: `~/Library/Application Support/footplate/settings.json`
//! on macOS, `%APPDATA%\footplate\settings.json` on Windows,
//! `$XDG_CONFIG_HOME/footplate/settings.json` elsewhere (`~/.config` when
//! that is not set). It is footplate's to write, on every change; a file
//! that is missing or that it cannot read is today's look. The frame the
//! window was left in is kept there too ([`Frame`]), once it was moved or
//! resized.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui::{Pixels, px};
use serde::{Deserialize, Serialize};

use crate::api::Address;
use crate::model::{Kind, Mode};
use crate::theme::Look;
use crate::update::Seen;
use crate::yard;

/// The text size the window was drawn with before there was a setting, in
/// pixels, and the ends of what can be set, a pixel a step. Below the
/// smallest the small lines (three quarters of it) are not read any more;
/// above the largest the left column leaves the conversation too little of
/// the smallest window.
pub const TEXT: u8 = 14;
pub const TEXT_MIN: u8 = 11;
pub const TEXT_MAX: u8 = 20;
/// How many minutes a voice session may stand with nobody speaking and
/// nothing waited for before it ends itself (design section 5, decision 6),
/// the fewest and the most a file may say.
pub const VOICE_IDLE: u8 = 5;
pub const VOICE_IDLE_MIN: u8 = 1;
pub const VOICE_IDLE_MAX: u8 = 60;

/// Whether the window draws its key hints where the person has not chosen
/// (`Settings::key_hints` is none): on no system, a Mac (`mac`) or another.
/// Each has every key in its menus, in the Keyboard Shortcuts and under the
/// pointer. One line, so that the design chooses otherwise in one place.
pub fn key_hints_default(_mac: bool) -> bool {
    false
}

/// What the one yard is called that a file names none for: this machine's,
/// by this run's socket.
pub const HERE: &str = "this machine";

/// The web view's base address where none is set: its default, as `yardr
/// web start` prints it. Pages and images open in the browser through it.
pub const WEB_VIEW: &str = "http://127.0.0.1:8791/";

/// A yard the window can show: its name in the switcher, and how it is
/// reached. Near, by its socket on this machine, or far, at an address, as
/// a device of its user with a token in a file of its own. What says
/// nothing is left out of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Yard {
    /// What the switcher calls it: no two of the list share one.
    pub name: String,
    /// Of a near yard: its socket's path. Empty is this run's socket, a
    /// path names another home's yard on this machine.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub socket: String,
    /// Of a far yard: its address. A yard with one is far.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// Of a far yard: the file its device's token is in, a bare name
    /// beside the settings or a whole path. The token is never here.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub token_file: String,
    /// Of a hosted yard: the file its session token is in, as the
    /// device's is, beside it. Empty on a yard reached direct. The
    /// session is never here.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub session_file: String,
    /// Of a hosted yard: the Kratos account signed in, as the sign-in
    /// answered it. Empty where none signed in, and on every yard
    /// reached direct.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// Of a hosted yard: the handle Kratos gives the signed-in account, as
    /// the sign-in answered it. Empty where none signed in, and on every
    /// yard reached direct. What tells an own yard from another account's
    /// where `edge_yard` names `Handle/Name`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub handle: String,
    /// Of a hosted yard: which of the account's yards at the edge, as the
    /// pairing named it or as it was typed. Empty is the account's own
    /// yard, and every call goes without naming one. Another account's is
    /// `owner/yard`; an own yard spelled with the account's own handle is
    /// kept as its bare name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub edge_yard: String,
    /// The web view's base address, through which this yard's pages and
    /// images open in the browser. Empty until one is set for the yard,
    /// and left out of the file while it is: then the yard's usual
    /// applies ([`Yard::usual_view`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub web_view: String,
    /// The sandbox origin's base address, through which this yard's
    /// pages run in the browser. Empty until one is set, and left out of
    /// the file while it is: then the yard's view, where it has one, on
    /// the sandbox port is the run base. A yard on a custom pages port,
    /// or one behind a proxy with a second name, is set here whole.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub run_base: String,
}

impl Yard {
    /// A yard of this machine, by `socket`, or by this run's where that
    /// is empty.
    pub fn near(name: &str, socket: &str) -> Yard {
        Yard {
            name: name.to_string(),
            socket: socket.to_string(),
            ..Yard::default()
        }
    }

    /// A yard at `address`, whose device's token is in `token_file`.
    pub fn far(name: &str, address: &str, token_file: &str) -> Yard {
        Yard {
            name: name.to_string(),
            address: address.to_string(),
            token_file: token_file.to_string(),
            ..Yard::default()
        }
    }

    /// A hosted yard at the edge's `address`, whose device's token is in
    /// `token_file` and whose session token is in `session_file`.
    pub fn hosted(name: &str, address: &str, token_file: &str, session_file: &str) -> Yard {
        Yard {
            name: name.to_string(),
            address: address.to_string(),
            token_file: token_file.to_string(),
            session_file: session_file.to_string(),
            ..Yard::default()
        }
    }

    pub fn is_far(&self) -> bool {
        !self.address.is_empty()
    }

    /// Whether the yard is reached through its edge, with a session token
    /// beside the device's.
    pub fn is_hosted(&self) -> bool {
        self.is_far() && !self.session_file.is_empty()
    }

    /// What kind of yard it is, as the switcher and the settings say it.
    pub fn kind(&self) -> &'static str {
        match self.is_far() {
            true => "paired",
            false => "local",
        }
    }

    /// Whether this yard is sealed to this device: a hosted yard with
    /// a channel key kept beside its token, reading for its address,
    /// so its calls are sealed in the channel that key founded. The
    /// yards list says a yard so held is sealed to this yard; a key
    /// that stands but does not read for the yard seals nothing, and
    /// says nothing here.
    pub fn sealed(&self, file: Option<&Path>) -> bool {
        if !self.is_hosted() {
            return false;
        }
        let Ok(address) = crate::api::Address::parse(&self.address) else {
            return false;
        };
        let Ok(token) = yard::token_path(&self.token_file, file) else {
            return false;
        };
        matches!(yard::channel_for(&token, &address), Ok(Some(_)))
    }

    /// Whether this device has a token of this yard: whether the file it is
    /// kept in is there. Nothing of it is read, so one of another yard's
    /// counts too.
    pub fn has_token(&self, file: Option<&Path>) -> bool {
        self.is_far() && yard::token_path(&self.token_file, file).is_ok_and(|path| path.is_file())
    }

    /// A hosted yard of another account, one the account is a member of, as
    /// its `edge_yard` names it: its owner's handle and the yard's name.
    /// None for any other yard: one reached direct, the account's own yard
    /// (empty, bare, or spelled with the account's own handle), or a name
    /// that is no `owner/yard`. Empty handle tells nothing from an own
    /// yard, so a slash there is another's.
    pub fn member(&self) -> Option<(String, String)> {
        match self.is_hosted() {
            false => None,
            true => match crate::api::member_yard(&self.edge_yard) {
                Some((owner, yard)) if owner != self.handle.trim() => {
                    Some((owner.to_string(), yard.to_string()))
                }
                _ => None,
            },
        }
    }

    /// What the list calls it: its name, and beside a yard of another
    /// account whose it is, so a member never takes it for one of their
    /// own. An own yard keeps its bare name.
    pub fn title(&self) -> String {
        match self.member() {
            Some((owner, _)) => format!("{} — member of {}'s yard", self.name, owner),
            None => self.name.clone(),
        }
    }

    /// The web view's base address where none is set for the yard: the
    /// view's default for a yard of this machine reached by this run's
    /// socket, and none for any other yard — one with another socket, a
    /// paired yard and a hosted one. No far yard's view is guessed from
    /// its address. `socket` is this run's.
    pub fn usual_view(&self, socket: &Path) -> Option<&str> {
        let here = !self.is_far() && (self.socket.is_empty() || Path::new(&self.socket) == socket);
        here.then_some(WEB_VIEW)
    }

    /// The web view's base address of the yard: the set one, else its
    /// usual. None is no web view: the yard's files say it is not set,
    /// and nothing is probed for it. `socket` is this run's.
    pub fn view(&self, socket: &Path) -> Option<&str> {
        match self.web_view.trim().is_empty() {
            false => Some(&self.web_view),
            true => self.usual_view(socket),
        }
    }

    /// Whether the yard is the same one `other` is, as what follows a
    /// yard or sends by it goes: the same name, reach and files. The web
    /// view's address and the run base say nothing of the yard itself: a
    /// change of them opens nothing anew and restores no draft less.
    pub fn same_yard(&self, other: &Yard) -> bool {
        self.name == other.name
            && self.socket == other.socket
            && self.address == other.address
            && self.token_file == other.token_file
            && self.session_file == other.session_file
            && self.account == other.account
            && self.handle == other.handle
            && self.edge_yard == other.edge_yard
    }

    /// With the web view's base address `address`: what opens the yard's
    /// pages in the browser. What is no address is refused with why, and
    /// nothing changed; empty is unset again: the yard's usual.
    pub fn with_web_view(mut self, address: &str) -> Result<Yard, String> {
        let address = address.trim();
        if address.is_empty() {
            self.web_view = String::new();
            return Ok(self);
        }
        Address::parse_view(address)?;
        self.web_view = address.to_string();
        Ok(self)
    }

    /// With the sandbox origin's base address `address`: what runs the
    /// yard's pages in the browser. What is no address is refused with
    /// why, and nothing changed; empty is the yard's view, where it has
    /// one, on the sandbox port again.
    pub fn with_run_base(mut self, address: &str) -> Result<Yard, String> {
        let address = address.trim();
        if address.is_empty() {
            self.run_base = String::new();
            return Ok(self);
        }
        Address::parse_run(address)?;
        self.run_base = address.to_string();
        Ok(self)
    }
}

/// The name a far yard gets where none is typed, and the one yard of a
/// file from before there were several: its address's host, shortened to
/// the first label, which names the machine. An address with no labels
/// in it keeps the whole host.
pub fn host_of(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority
            .rsplit_once(':')
            .map_or(authority, |(host, _)| host),
    };
    if host.parse::<std::net::IpAddr>().is_ok() {
        return host.to_string();
    }
    host.split('.').next().unwrap_or_default().to_string()
}

/// One of the settings' seven sections, as the sheet's side list shows
/// them: this window, how it looks, what the system tells of, the yards
/// it shows, voice, plugins and updates. Kept as the open one,
/// this window where none was chosen. A file naming one that is gone (the
/// crew's, from before it went, or Agents & you's, Connection's or
/// Telemetry's, which the Yard view holds now) opens the first: the rest
/// of the file is still read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String")]
pub enum Section {
    #[default]
    #[serde(rename = "this window")]
    ThisWindow,
    #[serde(rename = "appearance")]
    Appearance,
    #[serde(rename = "notifications")]
    Notifications,
    #[serde(rename = "yards")]
    Yards,
    #[serde(rename = "voice")]
    Voice,
    #[serde(rename = "plugins")]
    Plugins,
    #[serde(rename = "updates")]
    Updates,
}

/// What the switcher's yards stand by, where there are enough of them to be
/// ordered. One that a newer footplate keeps reads as the first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", rename_all = "lowercase")]
pub enum YardOrder {
    #[default]
    Added,
    Beads,
    Activity,
    Name,
    Machine,
}

impl From<String> for YardOrder {
    fn from(name: String) -> YardOrder {
        let named = |order: &YardOrder| order.title().to_lowercase() == name;
        YardOrder::ALL.into_iter().find(named).unwrap_or_default()
    }
}

impl YardOrder {
    pub const ALL: [YardOrder; 5] = [
        YardOrder::Added,
        YardOrder::Beads,
        YardOrder::Activity,
        YardOrder::Name,
        YardOrder::Machine,
    ];

    /// What the switcher calls it; the file has it in small letters.
    pub fn title(self) -> &'static str {
        match self {
            YardOrder::Added => "Added",
            YardOrder::Beads => "Beads",
            YardOrder::Activity => "Activity",
            YardOrder::Name => "Name",
            YardOrder::Machine => "Machine",
        }
    }

    /// What it does, under the pointer.
    pub fn about(self) -> &'static str {
        match self {
            YardOrder::Added => "In the order you added them",
            YardOrder::Beads => "Most to decide first, then to move and in transit",
            YardOrder::Activity => "Worked in now first, then the latest news",
            YardOrder::Name => "By name",
            YardOrder::Machine => "Together by the machine they are on",
        }
    }

    /// Whether nothing was picked: the file says nothing while it is so.
    pub fn is_first(&self) -> bool {
        *self == YardOrder::default()
    }
}

impl From<String> for Section {
    /// The section a file names, the first for a name that is none: one
    /// that was removed, or that a newer footplate keeps.
    fn from(name: String) -> Section {
        match name.as_str() {
            "this window" => Section::ThisWindow,
            "appearance" => Section::Appearance,
            "notifications" => Section::Notifications,
            "yards" => Section::Yards,
            "voice" => Section::Voice,
            "plugins" => Section::Plugins,
            "updates" => Section::Updates,
            _ => Section::default(),
        }
    }
}

impl Section {
    /// The seven, as the side list shows them.
    pub const ALL: [Section; 7] = [
        Section::ThisWindow,
        Section::Appearance,
        Section::Notifications,
        Section::Yards,
        Section::Voice,
        Section::Plugins,
        Section::Updates,
    ];

    /// The section's name, as the side list and the file say it.
    pub fn name(self) -> &'static str {
        match self {
            Section::ThisWindow => "this window",
            Section::Appearance => "appearance",
            Section::Notifications => "notifications",
            Section::Yards => "yards",
            Section::Voice => "voice",
            Section::Plugins => "plugins",
            Section::Updates => "updates",
        }
    }

    /// The section's name, as the side list shows it.
    pub fn title(self) -> &'static str {
        match self {
            Section::ThisWindow => "General",
            Section::Appearance => "Appearance",
            Section::Notifications => "Notifications",
            Section::Yards => "Yards",
            Section::Voice => "Voice",
            Section::Plugins => "Plugins",
            Section::Updates => "Updates",
        }
    }

    /// Whether the section is the first: the settings say nothing while
    /// it is.
    pub fn is_first(&self) -> bool {
        matches!(*self, Section::ThisWindow)
    }
}

/// The window's frame as it was left, which the next start opens it in
/// (window/place.rs): where it stood and how large, in the pixels and from
/// the origin the system gives a window's frame in, the display it stood
/// on, and whether it filled that display. Of a window that filled it, the
/// frame is the one it goes back to when it no longer does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The display it stood on, by the uuid the system gives the display.
    /// Empty where the system gives none, and the frame is then looked for
    /// by where it stood.
    pub uuid: String,
    pub state: FrameState,
}

impl Frame {
    /// Whether a window can stand in it: every number finite, and both
    /// sides more than nothing.
    pub fn stands(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|number| number.is_finite())
            && self.width > 0.
            && self.height > 0.
    }
}

/// How the window stood in its display when it was left: as a window, or
/// filling the display in one of the two ways a system has for that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameState {
    Windowed,
    Maximized,
    Fullscreen,
}

/// A kept frame read whole or not at all. One that lacks a value, holds
/// one of another kind or names a state there is none of is none kept,
/// and the window opens as on a first launch: the rest of the file is
/// read all the same, where a refusal here would lose every setting in it
/// ([`Settings::read`]).
fn whole_frame<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Frame>, D::Error> {
    let value = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value::<Frame>(value)
        .ok()
        .filter(Frame::stands))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Kept")]
pub struct Settings {
    /// The size of the window's text, in pixels.
    pub text: u8,
    pub look: Look,
    /// How wide the bead sidebar was dragged, in pixels, before what the
    /// window has room for; none until the person drags it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bead_width: Option<u16>,
    /// Whether the window draws its key hints: the hint bars at a pane's
    /// foot, the key caps in buttons and the "? all keys" links. None until
    /// the person chooses, which is the system's default
    /// ([`key_hints_default`]), and left out of the file until then, so
    /// that a file from before the setting is as it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_hints: Option<bool>,
    /// Whether the person hid the list column, so that the pane has its
    /// room (`metrics::list_shown` says where it is shown all the same).
    /// Left out of the file while it is shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sidebar_hidden: bool,
    /// Restore the shared Lines row at startup. Individual bead ids stay in memory.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub all_yards: bool,
    /// The yards the window can show, in the order the switcher lists
    /// them: never none. They are left out of the file while they are the
    /// one yard nobody chose, so the file of a person who never chose is
    /// as it was.
    #[serde(skip_serializing_if = "nobody_chose")]
    pub yards: Vec<Yard>,
    /// What the switcher's yards stand by. The keys that open a yard by its
    /// place go by the list above all the same.
    #[serde(skip_serializing_if = "YardOrder::is_first")]
    pub yard_order: YardOrder,
    /// The name of the yard the window had open last, which the next start
    /// opens. Empty, or the name of none, is the first of the list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub open: String,
    /// What the rail has open: one choice for the window, whichever yard
    /// shows, which the next start opens. Left out of the file while it is
    /// the conversations, as the yards are.
    #[serde(skip_serializing_if = "Rail::is_first")]
    pub rail: Rail,
    /// The newest change seen when Timetable was last open in each yard,
    /// by yard: an event seq. A yard not named was never looked at, and
    /// starts from the head it is read at, with no dot. Left out of the
    /// file while none is named, as the yards are.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub timetable_seen: BTreeMap<String, u64>,
    /// The open asks the person has opened in Decide, by yard, each as
    /// `<bead> <ask>`: an ask not among them reads as new. The yard keeps no
    /// such thing, so the window does, trimmed to the asks still open as it
    /// adds one. Left out of the file while none is named, as the yards are.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub asks_seen: BTreeMap<String, BTreeSet<String>>,
    /// What the system tells of. Left out of the file while nothing was
    /// chosen, as the yards are.
    #[serde(skip_serializing_if = "Notify::is_usual")]
    pub notifications: Notify,
    /// Whether footplate has its item in the Mac's menu bar or a Linux
    /// desktop's tray. On until a person switches it off, and left out of
    /// the file while it is on. On a Mac it governs what closing the
    /// window does, and under sway or i3 too ([`Settings::closing`]).
    #[serde(skip_serializing_if = "is_on")]
    pub menu_bar: bool,
    /// The item's mark: white, black, or as the system draws it — a
    /// template in the Mac's menu bar, black in a Linux tray. The Linux
    /// panel's own theme is not told reliably, so auto there is black,
    /// and a person with a dark panel chooses white. Left out of the
    /// file while it is auto, as the look is.
    #[serde(skip_serializing_if = "Look::is_auto")]
    pub tray: Look,
    /// Whether talking with the yard by voice is on: off until a person
    /// switches it on in the settings, which is the opt-in, since what a
    /// voice session sends goes to OpenAI. Left out of the file while it
    /// is off, as the menu bar's is left out while it is on. The key
    /// itself is never here: it stands in `voice.key` beside the file.
    #[serde(skip_serializing_if = "is_off")]
    pub voice: bool,
    /// How many minutes a voice session stands with nobody speaking and no
    /// request waiting for its answer before it ends itself: Live bills by
    /// the second. Five until chosen, and left out of the file while it is
    /// five, as the text size is while it is usual.
    #[serde(skip_serializing_if = "is_usual_idle")]
    pub voice_idle: u8,
    /// Which voice speaks in a voice session, by the API name OpenAI gives
    /// it (`voice::VOICES`). Empty until one is chosen, which leaves it to
    /// the provider, and left out of the file while it is empty, as `open`
    /// is. A name the file holds that the provider does not know is sent as
    /// it stands, for the provider to refuse.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub voice_name: String,
    /// Which microphone a voice session hears through, by the host's id for
    /// it (`audio::Input::id`: `coreaudio:<UID>` on a Mac). Empty until one
    /// is chosen, which is the system's default, and left out of the file
    /// while it is empty, as `voice_name` is. An id the host no longer lists
    /// (the microphone is unplugged) is kept as it stands, for the day it is
    /// back, and the default opens meanwhile.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub voice_microphone: String,
    /// The settings' open section: the one the side list shows. Left out
    /// of the file while it is the first, as the rail's choice is.
    #[serde(skip_serializing_if = "Section::is_first")]
    pub section: Section,
    /// Whether the window looks by itself for a newer footplate, on its
    /// start and daily, and marks the gear where one is out. On until a
    /// person switches it off, and left out of the file while it is on, as
    /// the menu bar's is.
    #[serde(skip_serializing_if = "is_on")]
    pub update_check: bool,
    /// The last answer to that look. A debug build looks only when it is
    /// asked to: it goes by none of this and leaves it as it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_seen: Option<Seen>,
    /// The window's frame as it was left. None, and left out of the file,
    /// until the window was moved or resized: the window then opens as on
    /// a first launch, and the file of a person who never moved it is as
    /// it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<Frame>,
}

/// Puts `text` in the place of what `file` holds, by a file beside it that
/// is moved over it: whoever reads it finds the old text whole or the new.
/// It is the file a write would find: the one a link leads to, which stays
/// a link, with the mode it has. One that is not there yet, or that takes
/// no writing, is not replaced, nor is one whose directory takes no other
/// file.
fn replace(file: &Path, text: &str) -> io::Result<()> {
    use std::io::Write as _;
    let held = fs::OpenOptions::new().write(true).open(file)?.metadata()?;
    let file = fs::canonicalize(file)?;
    let beside = file.with_extension(format!("json.{}", std::process::id()));
    let moved = (|| {
        let mut new = fs::File::create(&beside)?;
        new.set_permissions(held.permissions())?;
        new.write_all(text.as_bytes())?;
        fs::rename(&beside, &file)
    })();
    if moved.is_err() {
        let _ = fs::remove_file(&beside);
    }
    moved
}

fn is_on(on: &bool) -> bool {
    *on
}

fn is_off(on: &bool) -> bool {
    !*on
}

fn is_usual_idle(minutes: &u8) -> bool {
    *minutes == VOICE_IDLE
}

fn nobody_chose(yards: &[Yard]) -> bool {
    yards == [Yard::near(HERE, "")]
}

/// The narrowest and the widest the bead sidebar is dragged, in pixels.
const BEAD_WIDTH: (u16, u16) = (320, 600);

/// What the rail has open: one of its modes, and what stands over that,
/// if anything does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rail {
    pub mode: Mode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<Over>,
}

impl Rail {
    fn is_first(&self) -> bool {
        *self == Rail::default()
    }
}

/// A place of the rail that is no mode and leaves the mode under it as it
/// is. The settings are none: they are left for the place they were opened
/// over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Over {
    Work,
    Pages,
    Yard,
    /// An installed view of the lines, by its id.
    View(String),
}

/// A settings file as it is read: today's, the one from before there
/// were several yards, which had `remote` and `address` for its one, the
/// one from before each yard kept its own web view and run base, which
/// named them once at the top, and the one from before the window had one
/// choice of the rail, which kept a mode for each yard (`modes`).
#[derive(Deserialize)]
#[serde(default)]
struct Kept {
    text: u8,
    look: Look,
    key_hints: Option<bool>,
    sidebar_hidden: bool,
    all_yards: bool,
    bead_width: Option<u16>,
    yards: Vec<Yard>,
    yard_order: YardOrder,
    open: String,
    rail: Option<Rail>,
    modes: BTreeMap<String, Mode>,
    timetable_seen: BTreeMap<String, u64>,
    asks_seen: BTreeMap<String, BTreeSet<String>>,
    remote: bool,
    address: String,
    notifications: Notify,
    menu_bar: bool,
    tray: Look,
    voice: bool,
    voice_idle: u8,
    voice_name: String,
    voice_microphone: String,
    section: Section,
    #[serde(deserialize_with = "whole_frame")]
    window: Option<Frame>,
    update_check: bool,
    update_seen: Option<Seen>,
    web_view: String,
    run_base: String,
}

impl Default for Kept {
    fn default() -> Self {
        Kept {
            text: TEXT,
            look: Look::Auto,
            key_hints: None,
            sidebar_hidden: false,
            all_yards: false,
            bead_width: None,
            yards: Vec::new(),
            yard_order: YardOrder::default(),
            open: String::new(),
            rail: None,
            modes: BTreeMap::new(),
            timetable_seen: BTreeMap::new(),
            asks_seen: BTreeMap::new(),
            remote: false,
            address: String::new(),
            notifications: Notify::default(),
            menu_bar: true,
            tray: Look::Auto,
            voice: false,
            voice_idle: VOICE_IDLE,
            voice_name: String::new(),
            voice_microphone: String::new(),
            section: Section::default(),
            window: None,
            update_check: true,
            update_seen: None,
            web_view: String::new(),
            run_base: String::new(),
        }
    }
}

impl From<Kept> for Settings {
    /// A file that lists no yards is one from before the list. Where it
    /// chose the yard at its address, that is the first, with the token
    /// file a pairing wrote then, and so the one that opens; this machine's
    /// follows it, which the window offered beside it then. Else it has
    /// this machine's alone. The next write keeps it as a list.
    fn from(kept: Kept) -> Settings {
        let moved_remote = kept.yards.is_empty() && kept.remote && !kept.address.is_empty();
        let yards = match kept.yards.is_empty() {
            false => kept.yards,
            true if kept.remote && !kept.address.is_empty() => vec![
                Yard::far(&host_of(&kept.address), &kept.address, yard::TOKEN_FILE),
                Yard::near(HERE, ""),
            ],
            true => vec![Yard::near(HERE, "")],
        };
        let mut yards = told_apart(yards);
        // Before the list, an unmatched `open` fell back to the paired
        // yard. Keep that behavior if it happens to match the new near yard.
        let open = if moved_remote
            && yards
                .iter()
                .any(|yard| yard.name == kept.open && !yard.is_far())
        {
            String::new()
        } else {
            kept.open
        };
        // A file from before each yard kept its own names the one web
        // view and run base at the top: they are the near yard's, which
        // keeps what was set. The view's default is no one's setting.
        // Where an entry already names its own, that is the newer one
        // and stands. Then they are written per yard only.
        let top_view = kept.web_view.trim();
        let top_view = match top_view.is_empty() || top_view == WEB_VIEW {
            true => "",
            false => top_view,
        };
        let top_run = kept.run_base.trim();
        if !top_view.is_empty() || !top_run.is_empty() {
            // These names were local settings. If the list has no near
            // yard (one may have been removed), keep them on a near entry
            // rather than assigning the laptop's address to a paired yard.
            let place = match yards.iter().position(|yard| !yard.is_far()) {
                Some(place) => place,
                None => {
                    yards.push(Yard::near(HERE, ""));
                    yards = told_apart(yards);
                    yards.len() - 1
                }
            };
            if !top_view.is_empty() && yards[place].web_view.trim().is_empty() {
                yards[place].web_view = top_view.to_string();
            }
            if !top_run.is_empty() && yards[place].run_base.trim().is_empty() {
                yards[place].run_base = top_run.to_string();
            }
        }
        // A file from before the one choice keeps a mode for each yard: the
        // one of the yard that opens is the window's.
        let rail = kept.rail.unwrap_or_else(|| {
            let opens = (yards.iter().find(|yard| yard.name == open)).or(yards.first());
            let mode = opens.and_then(|yard| kept.modes.get(&yard.name));
            Rail {
                mode: mode.copied().unwrap_or_default(),
                over: None,
            }
        });
        Settings {
            yards,
            yard_order: kept.yard_order,
            text: kept.text,
            look: kept.look,
            key_hints: kept.key_hints,
            sidebar_hidden: kept.sidebar_hidden,
            all_yards: kept.all_yards,
            bead_width: (kept.bead_width).map(|width| width.clamp(BEAD_WIDTH.0, BEAD_WIDTH.1)),
            open,
            rail,
            timetable_seen: kept.timetable_seen,
            asks_seen: kept.asks_seen,
            notifications: kept.notifications,
            menu_bar: kept.menu_bar,
            tray: kept.tray,
            voice: kept.voice,
            voice_idle: kept.voice_idle,
            voice_name: kept.voice_name,
            voice_microphone: kept.voice_microphone,
            section: kept.section,
            window: kept.window,
            update_check: kept.update_check,
            update_seen: kept.update_seen,
        }
    }
}

/// The yards of a file with a name each that no other has. Where they are
/// typed the settings refuse a name that is taken or empty; a list edited
/// by hand may have both, and a yard is opened, paired and removed by its
/// name: two of one name would be the first of them whichever was meant,
/// with the other's address beside it in the list. The later one is called
/// by its name and its place among them. One the file names none for is
/// called by its address's host, shortened, or "yard" with no address.
fn told_apart(mut yards: Vec<Yard>) -> Vec<Yard> {
    for place in 0..yards.len() {
        let name = match yards[place].name.trim() {
            "" if yards[place].is_far() => host_of(&yards[place].address),
            "" => String::new(),
            name => name.to_string(),
        };
        let base = match name.is_empty() {
            true => "yard".to_string(),
            false => name,
        };
        let taken = |name: &str| yards[..place].iter().any(|other| other.name == name);
        let mut told = base.clone();
        let mut n = 1;
        while taken(&told) {
            n += 1;
            told = format!("{base} {n}");
        }
        yards[place].name = told;
    }
    yards
}

/// Whether the system shows a notification for what arrives while the
/// window does not show it, and for which kinds. Off until a person
/// switches it on: nothing surprises one who did not ask. The kinds are
/// kept while it is off, for the next time it is on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notify {
    pub on: bool,
    pub mail: bool,
    pub decisions: bool,
    /// The yard's notices tell of every bead that moves, so they are not
    /// among what tells until they are chosen.
    pub notices: bool,
    /// Which kinds are told of with the system's own sound. A decision waits
    /// on the person, so it is heard until they switch that off; the rest is
    /// silent until they switch it on.
    pub mail_sound: bool,
    pub decisions_sound: bool,
    pub notices_sound: bool,
}

impl Default for Notify {
    fn default() -> Self {
        Notify {
            on: false,
            mail: true,
            decisions: true,
            notices: false,
            mail_sound: false,
            decisions_sound: true,
            notices_sound: false,
        }
    }
}

impl Notify {
    fn is_usual(&self) -> bool {
        *self == Notify::default()
    }

    /// Whether `kind` is among what tells; whether anything tells is `on`.
    pub fn chosen(&self, kind: Kind) -> bool {
        match kind {
            Kind::Mail => self.mail,
            Kind::Decision => self.decisions,
            Kind::Notice => self.notices,
        }
    }

    /// Whether the system tells of news of `kind`.
    pub fn tells(&self, kind: Kind) -> bool {
        self.on && self.chosen(kind)
    }

    /// With `kind` among what tells, or not.
    pub fn with(mut self, kind: Kind, tells: bool) -> Notify {
        match kind {
            Kind::Mail => self.mail = tells,
            Kind::Decision => self.decisions = tells,
            Kind::Notice => self.notices = tells,
        }
        self
    }

    /// Whether `other` tells of the same news, whatever has a sound.
    pub fn tells_the_same(&self, other: &Notify) -> bool {
        let told = |n: &Notify| (n.on, n.mail, n.decisions, n.notices);
        told(self) == told(other)
    }

    /// Whether news of `kind` is told of with a sound; whether it is told of
    /// at all is `tells`.
    pub fn sounds(&self, kind: Kind) -> bool {
        match kind {
            Kind::Mail => self.mail_sound,
            Kind::Decision => self.decisions_sound,
            Kind::Notice => self.notices_sound,
        }
    }

    /// With news of `kind` told of with a sound, or silently.
    pub fn with_sound(mut self, kind: Kind, sounds: bool) -> Notify {
        match kind {
            Kind::Mail => self.mail_sound = sounds,
            Kind::Decision => self.decisions_sound = sounds,
            Kind::Notice => self.notices_sound = sounds,
        }
        self
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            text: TEXT,
            look: Look::Auto,
            key_hints: None,
            sidebar_hidden: false,
            all_yards: false,
            bead_width: None,
            yards: vec![Yard::near(HERE, "")],
            yard_order: YardOrder::default(),
            open: String::new(),
            rail: Rail::default(),
            timetable_seen: BTreeMap::new(),
            asks_seen: BTreeMap::new(),
            notifications: Notify::default(),
            menu_bar: true,
            tray: Look::Auto,
            voice: false,
            voice_idle: VOICE_IDLE,
            voice_name: String::new(),
            voice_microphone: String::new(),
            section: Section::default(),
            window: None,
            update_check: true,
            update_seen: None,
        }
    }
}

impl Settings {
    /// What `file` keeps, or today's look where there is no file or it does
    /// not say: nothing here is worth a word to the person at the start.
    pub fn read(file: &Path) -> Settings {
        let kept = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default();
        Settings {
            text: kept.text.clamp(TEXT_MIN, TEXT_MAX),
            voice_idle: kept.voice_idle.clamp(VOICE_IDLE_MIN, VOICE_IDLE_MAX),
            ..kept
        }
    }

    /// How long a voice session may stand with nobody speaking and nothing
    /// waited for.
    pub fn voice_idle_limit(&self) -> std::time::Duration {
        std::time::Duration::from_secs(
            u64::from(self.voice_idle.clamp(VOICE_IDLE_MIN, VOICE_IDLE_MAX)) * 60,
        )
    }

    /// Keeps them in `file`, whose directory is made when it is not there.
    /// The file is replaced whole ([`replace`]), so that a footplate killed
    /// as it writes leaves what was kept and never an empty file. Where it
    /// cannot be replaced it is written in place, and what refuses that is
    /// what the person is told.
    pub fn write(&self, file: &Path) -> io::Result<()> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        text.push('\n');
        replace(file, &text).or_else(|_| fs::write(file, text))
    }

    /// What closing the window does on `system`, where `host` is whether
    /// a host draws the tray's item: footplate goes on following its yards
    /// with the window hidden (a Mac's, while the menu bar item is on) or
    /// kept in sway's scratchpad (sway or i3, while the tray item is on
    /// and a host draws it), and else it quits. The item is the way back
    /// that is seen, so without it nothing is ever kept: a person who
    /// switched it off, or whose system has none, quits by closing.
    pub fn closing(&self, system: System, host: bool) -> Closing {
        match system {
            System::Mac if self.menu_bar => Closing::Hide,
            System::Sway if self.menu_bar && host => Closing::Keep,
            _ => Closing::Quit,
        }
    }

    /// The yard the window opens: the one it had open last, else the first
    /// of the list.
    pub fn opened(&self) -> &Yard {
        let named = self.yards.iter().find(|yard| yard.name == self.open);
        named
            .or(self.yards.first())
            .expect("the settings always list a yard")
    }

    /// The yard called `name`, if the list has one.
    pub fn yard(&self, name: &str) -> Option<&Yard> {
        self.yards.iter().find(|yard| yard.name == name)
    }

    /// With the yard called `name` the one to open.
    pub fn opening(self, name: &str) -> Settings {
        Settings {
            open: name.to_string(),
            ..self
        }
    }

    /// With the rail's mode the one given, and what stands over it as it is.
    pub fn with_mode(mut self, mode: Mode) -> Settings {
        self.rail.mode = mode;
        self
    }

    /// With `over` what stands over the rail's mode.
    pub fn with_over(mut self, over: Option<Over>) -> Settings {
        self.rail.over = over;
        self
    }

    /// When Timetable was last open in the yard called `yard`: the newest
    /// change seen then, an event seq. None where it never was.
    pub fn timetable_seen_of(&self, yard: &str) -> Option<u64> {
        self.timetable_seen.get(yard).copied()
    }

    /// With Timetable in the yard called `name` last open at the change
    /// `seq`.
    pub fn with_timetable_seen(mut self, name: &str, seq: u64) -> Settings {
        self.timetable_seen.insert(name.to_string(), seq);
        self
    }

    /// The asks opened in Decide in the yard called `yard`, each as
    /// `<bead> <ask>`.
    pub fn asks_seen_of(&self, yard: &str) -> Option<&BTreeSet<String>> {
        self.asks_seen.get(yard)
    }

    /// With `seen` the asks opened in the yard called `name`; none unnames
    /// the yard.
    pub fn with_asks_seen(mut self, name: &str, seen: BTreeSet<String>) -> Settings {
        match seen.is_empty() {
            true => self.asks_seen.remove(name),
            false => self.asks_seen.insert(name.to_string(), seen),
        };
        self
    }

    /// The far yard other than `name` whose token is in the same file as
    /// that one's, and the file: only a list edited by hand has such a
    /// pair, and neither of them is opened or paired until their files
    /// differ. `file` is where the settings are kept.
    pub fn shares(&self, name: &str, file: Option<&Path>) -> Option<(&Yard, PathBuf)> {
        let at = yard::token_path(
            &self.yard(name).filter(|yard| yard.is_far())?.token_file,
            file,
        )
        .ok()?;
        let others = self.yards.iter().filter(|other| other.is_far());
        let other = others.filter(|other| other.name != name).find(|other| {
            yard::token_path(&other.token_file, file).is_ok_and(|path| yard::same_file(&path, &at))
        })?;
        Some((other, at))
    }

    /// The far yard other than `name` whose token or session is in the
    /// same file as that one's session, and the file: only a list edited
    /// by hand has such a pair, and the hosted yard is not opened until
    /// they differ. `file` is where the settings are kept.
    pub fn session_shares(&self, name: &str, file: Option<&Path>) -> Option<(&Yard, PathBuf)> {
        let yard = self.yard(name).filter(|yard| yard.is_hosted())?;
        let at = yard::token_path(&yard.session_file, file).ok()?;
        let other = self
            .yards
            .iter()
            .filter(|other| other.is_far() && other.name != name)
            .find(|other| {
                [other.token_file.as_str(), other.session_file.as_str()]
                    .into_iter()
                    .filter(|held| !held.is_empty())
                    .filter_map(|held| yard::token_path(held, file).ok())
                    .any(|path| yard::same_file(&path, &at))
            })?;
        Some((other, at))
    }

    /// With `yard` in place of the one called `at`, or after the last of
    /// the list: a yard added, renamed or edited. What cannot stand in the
    /// list is refused with its reason before anything is paired or
    /// written: a name another yard has, an address, a token file or a
    /// session file that is none, and a file another yard's token or
    /// session is in. A yard that is renamed keeps its files and its mode
    /// under its new name, and stays the open one if it was.
    pub fn with_yard(
        mut self,
        at: Option<&str>,
        yard: Yard,
        file: Option<&Path>,
    ) -> Result<Settings, String> {
        let name = yard.name.trim().to_string();
        if name.is_empty() {
            return Err("A yard wants a name, to tell it from the others.".to_string());
        }
        let others = || {
            self.yards
                .iter()
                .filter(|other| Some(other.name.as_str()) != at)
        };
        if others().any(|other| other.name == name) {
            return Err(format!(
                "There is a yard called {name} already, and two may not share a name. Give this one another."
            ));
        }
        // A yard paired or signed in again keeps its web view and run
        // base: the entry below is built anew from its reach alone.
        let (web_view, run_base) = (
            yard.web_view.trim().to_string(),
            yard.run_base.trim().to_string(),
        );
        let mut yard = match yard.is_far() {
            true => {
                Address::parse(&yard.address)?;
                let path = yard::token_path(&yard.token_file, file)?;
                let taken = others()
                    .filter(|other| other.is_far())
                    .find(|other| holds(other, &path, file));
                if let Some(other) = taken {
                    return Err(format!(
                        "The token file {} is the yard {}'s, and two yards may not share one: whoever holds a token calls its yard as you. Name another file.",
                        path.display(),
                        other.name
                    ));
                }
                let session = yard.session_file.trim();
                if session.is_empty() {
                    Yard::far(&name, yard.address.trim(), yard.token_file.trim())
                } else {
                    let at = yard::token_path(session, file)?;
                    if yard::same_file(&at, &path) {
                        return Err(format!(
                            "The session file {} is the yard's own token file, and a session is kept in a file of its own. Name another file.",
                            at.display()
                        ));
                    }
                    let taken = others()
                        .filter(|other| other.is_far())
                        .find(|other| holds(other, &at, file));
                    if let Some(other) = taken {
                        return Err(format!(
                            "The session file {} is the yard {}'s, and two yards may not share one: whoever holds a session token is its yard's user at the edge. Name another file.",
                            at.display(),
                            other.name
                        ));
                    }
                    let mut kept =
                        Yard::hosted(&name, yard.address.trim(), yard.token_file.trim(), session);
                    kept.account = yard.account.trim().to_string();
                    kept.handle = yard.handle.trim().to_string();
                    kept.edge_yard =
                        crate::api::kept_edge_yard(yard.edge_yard.trim(), kept.handle.trim());
                    kept
                }
            }
            false => {
                let socket = yard.socket.trim();
                if !socket.is_empty() && !Path::new(socket).is_absolute() {
                    return Err(format!(
                        "{socket:?} is no path of a socket: give it whole, from /, or leave it empty for this machine's own yard."
                    ));
                }
                Yard::near(&name, socket)
            }
        };
        yard.web_view = web_view;
        yard.run_base = run_base;
        match at.and_then(|at| self.yards.iter().position(|other| other.name == at)) {
            Some(place) => {
                if self.open == self.yards[place].name {
                    self.open = name.clone();
                }
                // A yard that is renamed keeps when its Timetable was last
                // open under its new name; a yard added or edited keeps what
                // its name says.
                if let Some(from) = at
                    && from != name
                    && let Some(seen) = self.timetable_seen.remove(from)
                {
                    self.timetable_seen.insert(name.clone(), seen);
                }
                // And the asks opened in it.
                if let Some(from) = at
                    && from != name
                    && let Some(seen) = self.asks_seen.remove(from)
                {
                    self.asks_seen.insert(name.clone(), seen);
                }
                self.yards[place] = yard;
            }
            None => {
                self.yards.push(yard);
            }
        }
        Ok(self)
    }

    /// With the web view's base address `address` on the yard called
    /// `name`: what opens that yard's pages in the browser. What is no
    /// address, or no yard of the list, is refused with why, and nothing
    /// changed; empty is unset again: the yard's usual.
    pub fn with_yard_view(mut self, name: &str, address: &str) -> Result<Settings, String> {
        let Some(yard) = self.yards.iter_mut().find(|yard| yard.name == name) else {
            return Err(format!("The settings list no yard called {name}."));
        };
        *yard = yard.clone().with_web_view(address)?;
        Ok(self)
    }

    /// With the sandbox origin's base address `address` on the yard
    /// called `name`: what runs that yard's pages in the browser. What
    /// is no address, or no yard of the list, is refused with why, and
    /// nothing changed; empty is the yard's view, where it has one, on
    /// the sandbox port again.
    pub fn with_yard_run(mut self, name: &str, address: &str) -> Result<Settings, String> {
        let Some(yard) = self.yards.iter_mut().find(|yard| yard.name == name) else {
            return Err(format!("The settings list no yard called {name}."));
        };
        *yard = yard.clone().with_run_base(address)?;
        Ok(self)
    }

    /// The token file a new far yard called `name` gets: `yard-<name>.token`
    /// beside the settings, the name in small letters with `-` for what is
    /// neither a letter nor a digit, and with `-2`, `-3` and so on while
    /// another yard's token or session is in a file of that name or such
    /// a file is there already.
    pub fn token_name(&self, name: &str, file: Option<&Path>) -> String {
        self.credential_name(name, file, "token")
    }

    /// The session file a new hosted yard called `name` gets: as the
    /// token's, with `session` for its kind.
    pub fn session_name(&self, name: &str, file: Option<&Path>) -> String {
        self.credential_name(name, file, "session")
    }

    /// The file a new yard's token or session goes in: `yard-<name>.<kind>`
    /// beside the settings, the name in small letters with `-` for what is
    /// neither a letter nor a digit, and with `-2`, `-3` and so on while
    /// another yard's token or session is in a file of that name or such
    /// a file is there already.
    fn credential_name(&self, name: &str, file: Option<&Path>, kind: &str) -> String {
        let mut slug = String::new();
        for c in name.trim().chars().flat_map(char::to_lowercase) {
            match c.is_alphanumeric() {
                true => slug.push(c),
                false if !slug.ends_with('-') => slug.push('-'),
                false => {}
            }
        }
        let slug = match slug.trim_matches('-') {
            "" => "yard",
            slug => slug,
        };
        let taken = |credential_file: &str| {
            let path = yard::token_path(credential_file, file).ok();
            let theirs = self
                .yards
                .iter()
                .filter(|other| other.is_far())
                .any(|other| {
                    other.token_file == credential_file
                        || other.session_file == credential_file
                        || path.as_ref().is_some_and(|path| holds(other, path, file))
                });
            theirs || path.is_some_and(|path| path.exists())
        };
        let mut credential_file = format!("yard-{slug}.{kind}");
        let mut n = 1;
        while taken(&credential_file) {
            n += 1;
            credential_file = format!("yard-{slug}-{n}.{kind}");
        }
        credential_file
    }

    /// Whether the file of the token of the yard called `name`, and that of
    /// its session, would go with it from the list, as
    /// [`Settings::without`] takes them. Nothing is changed.
    pub fn goes_with(&self, name: &str, file: Option<&Path>) -> (bool, bool) {
        let Some(yard) = self.yard(name).filter(|yard| yard.is_far()) else {
            return (false, false);
        };
        let goes = |held: &str, managed: fn(&Path) -> bool| {
            yard::is_bare(held) && yard::token_path(held, file).is_ok_and(|path| managed(&path))
        };
        (
            self.shares(name, file).is_none()
                && goes(&yard.token_file, yard::is_managed_token_file),
            yard.is_hosted()
                && self.session_shares(name, file).is_none()
                && goes(&yard.session_file, yard::is_managed_session_file),
        )
    }

    /// Without the yard called `name`, and what became of its token's
    /// file and its session's file. Each is deleted only where it is a
    /// bare name beside the settings, footplate wrote it, and no other
    /// yard's token or session is in it; other files are left. A list is
    /// never empty: the last yard removed leaves this machine's.
    pub fn without(mut self, name: &str, file: Option<&Path>) -> (Settings, TokenLeft, TokenLeft) {
        let Some(yard) = self.yard(name).cloned() else {
            return (self, TokenLeft::None, TokenLeft::None);
        };
        let (token, session) = match yard.is_far() {
            false => (TokenLeft::None, TokenLeft::None),
            true => (
                leave(
                    &yard.token_file,
                    self.shares(name, file).map(|(other, _)| other.name.clone()),
                    yard::is_managed_token_file,
                    file,
                ),
                match yard.is_hosted() {
                    false => TokenLeft::None,
                    true => leave(
                        &yard.session_file,
                        self.session_shares(name, file)
                            .map(|(other, _)| other.name.clone()),
                        yard::is_managed_session_file,
                        file,
                    ),
                },
            ),
        };
        // The yard's channel key stands beside its token's file and
        // falls with it: deleted where the token's file was, and only
        // there — a file beside one that was left is left too.
        if matches!(token, TokenLeft::Deleted(_))
            && let Ok(path) = yard::token_path(&yard.token_file, file)
            && yard::is_managed_channel_file(&path)
        {
            let _ = fs::remove_file(yard::key_path(&path));
        }
        self.yards.retain(|other| other.name != name);
        if self.yards.is_empty() {
            self.yards.push(Yard::near(HERE, ""));
        }
        if self.open == name {
            self.open.clear();
        }
        self.timetable_seen.remove(name);
        self.asks_seen.remove(name);
        (self, token, session)
    }

    /// The text `by` steps larger, or smaller, within the ends.
    pub fn sized(self, by: i8) -> Settings {
        let text = self.text.saturating_add_signed(by);
        Settings {
            text: text.clamp(TEXT_MIN, TEXT_MAX),
            ..self
        }
    }

    /// The window's rem for this text size. Every size of the window that
    /// goes with its text is in rems, the text itself too (seven eighths of
    /// one), so this one number scales all of it; at the usual size it is
    /// gpui's own 16 pixels.
    pub fn rem(&self) -> Pixels {
        px(16. * f32::from(self.text) / f32::from(TEXT))
    }
}

/// Whether the yard keeps a token or a session in `path`: either file
/// it names, by whichever way its directory is named.
fn holds(other: &Yard, path: &Path, file: Option<&Path>) -> bool {
    [other.token_file.as_str(), other.session_file.as_str()]
        .into_iter()
        .filter(|held| !held.is_empty())
        .filter_map(|held| yard::token_path(held, file).ok())
        .any(|theirs| yard::same_file(&theirs, path))
}

/// What became of the file `held` names where its yard goes: deleted
/// where it is a bare name beside the settings that footplate wrote and
/// no other yard keeps a token in, else left for its reason. `shared` is
/// the yard that keeps a token in it, where one does, and `managed`
/// whether footplate wrote this file.
fn leave(
    held: &str,
    shared: Option<String>,
    managed: impl FnOnce(&Path) -> bool,
    file: Option<&Path>,
) -> TokenLeft {
    let Ok(path) = yard::token_path(held, file) else {
        return TokenLeft::None;
    };
    if let Some(other) = shared {
        return TokenLeft::Shared(path, other);
    }
    if !yard::is_bare(held) {
        return TokenLeft::Elsewhere(path);
    }
    match fs::symlink_metadata(&path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => TokenLeft::Deleted(path),
        Err(err) => TokenLeft::DeleteFailed(path, err.to_string()),
        Ok(meta) if meta.file_type().is_file() && managed(&path) => match fs::remove_file(&path) {
            Ok(()) => TokenLeft::Deleted(path),
            Err(err) if err.kind() == io::ErrorKind::NotFound => TokenLeft::Deleted(path),
            Err(err) => TokenLeft::DeleteFailed(path, err.to_string()),
        },
        Ok(_) => TokenLeft::Unmanaged(path),
    }
}

/// The system the window closes on, as far as closing tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    /// Linux under sway or i3, whose IPC can keep a window in the
    /// scratchpad (src/sway.rs).
    Sway,
    /// Linux under any other desktop, which footplate cannot keep a window
    /// on: gpui's hide does nothing there.
    Linux,
    Windows,
}

impl System {
    /// The system this runs on: Linux is sway's where an i3-IPC socket is
    /// named in the environment.
    pub fn here() -> System {
        if cfg!(target_os = "macos") {
            System::Mac
        } else if cfg!(windows) {
            System::Windows
        } else if crate::sway::socket().is_some() {
            System::Sway
        } else {
            System::Linux
        }
    }
}

/// What closing the window does ([`Settings::closing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    /// The application is hidden with its window, which is not closed.
    Hide,
    /// The window is moved to sway's scratchpad and not closed.
    Keep,
    /// The window closes, and footplate quits with it.
    Quit,
}

/// What became of the token's file of a yard that was removed.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenLeft {
    /// It had none: a yard of this machine, or one whose file was no file.
    None,
    Deleted(PathBuf),
    /// It was a bare name, but the file could not be removed.
    DeleteFailed(PathBuf, String),
    /// It was a bare name, but footplate did not write this file.
    Unmanaged(PathBuf),
    /// Named by a whole path, and left where the person keeps it.
    Elsewhere(PathBuf),
    /// Left: the yard of this name keeps its token in it.
    Shared(PathBuf, String),
}

impl TokenLeft {
    /// What the settings say of a yard called `name` that was removed, in
    /// a line, with the command that removes the device at the yard:
    /// removing it here does not. `device` is its user and its name there,
    /// where the yard said them.
    pub fn said(&self, name: &str, device: Option<(&str, &str)>) -> String {
        let (user, device) = device.unwrap_or(("<user>", "<device>"));
        let stays = format!(
            "The device itself stays at the yard until its operator removes it: yardr user device rm {user} {device}"
        );
        match self {
            TokenLeft::None => format!("{name} is removed from the list. Its yard is as it was."),
            TokenLeft::Deleted(path) => format!(
                "{name} is removed, and its token's file {} with it. {stays}",
                path.display()
            ),
            TokenLeft::DeleteFailed(path, why) => format!(
                "{name} is removed from the list, but its token's file {} could not be removed ({why}). {stays}",
                path.display()
            ),
            TokenLeft::Unmanaged(path) => format!(
                "{name} is removed. Its file {} is left alone: footplate did not write it as a token file. {stays}",
                path.display()
            ),
            TokenLeft::Elsewhere(path) => format!(
                "{name} is removed. Its token's file {} is not beside the settings, and is left alone. {stays}",
                path.display()
            ),
            TokenLeft::Shared(path, other) => format!(
                "{name} is removed. Its token's file {} is left: the yard {other} keeps its token in it. {stays}",
                path.display()
            ),
        }
    }

    /// What the settings say of the session's file of a yard that was
    /// removed, beside what [`TokenLeft::said`] says of its token's:
    /// nothing where it had none.
    pub fn said_session(&self) -> Option<String> {
        match self {
            TokenLeft::None => None,
            TokenLeft::Deleted(path) => Some(format!(
                "Its session's file {} goes with it. The session itself stays signed in at the edge until it expires or is revoked.",
                path.display()
            )),
            TokenLeft::DeleteFailed(path, why) => Some(format!(
                "Its session's file {} could not be removed ({why}): remove it by hand. The session itself stays signed in at the edge until it expires or is revoked.",
                path.display()
            )),
            TokenLeft::Unmanaged(path) => Some(format!(
                "Its file {} is left alone: footplate did not write it as a session file.",
                path.display()
            )),
            TokenLeft::Elsewhere(path) => Some(format!(
                "Its session's file {} is not beside the settings, and is left alone.",
                path.display()
            )),
            TokenLeft::Shared(path, other) => Some(format!(
                "Its session's file {} is left: the yard {other} keeps a token in it.",
                path.display()
            )),
        }
    }
}

/// Where the settings are kept, or nowhere for a person without a home.
/// An absolute `$XDG_CONFIG_HOME` wins on either platform; a relative one
/// is ignored, as the XDG base directory specification has it.
pub fn file_under(
    macos: bool,
    xdg_config_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    let absolute = |dir: OsString| Some(PathBuf::from(dir)).filter(|dir| dir.is_absolute());
    let dir = match xdg_config_home.and_then(absolute) {
        Some(dir) => dir,
        None if macos => home.and_then(absolute)?.join("Library/Application Support"),
        None => home.and_then(absolute)?.join(".config"),
    };
    Some(dir.join(crate::NAME).join("settings.json"))
}

/// Where the settings are kept on Windows: `%APPDATA%\footplate`, the
/// person's own profile, which other users cannot read by default. No mode
/// is set on the file or its folder, as there is none to set: that is
/// also where the device's token lies beside it. An `APPDATA` that is not
/// an absolute path is none, as a relative `XDG_CONFIG_HOME` is.
pub fn file_under_appdata(appdata: Option<OsString>) -> Option<PathBuf> {
    let dir = Some(PathBuf::from(appdata?)).filter(|dir| dir.is_absolute())?;
    Some(dir.join(crate::NAME).join("settings.json"))
}

/// Where this run keeps them.
pub fn file() -> Option<PathBuf> {
    if cfg!(windows) {
        return file_under_appdata(std::env::var_os("APPDATA"));
    }
    file_under(
        cfg!(target_os = "macos"),
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bead_width_round_trips_and_limits_are_enforced() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        for (width, expected) in [
            (None, None),
            (Some(220), Some(320)),
            (Some(493), Some(493)),
            (Some(800), Some(600)),
        ] {
            Settings {
                bead_width: width,
                ..Settings::default()
            }
            .write(&file)
            .unwrap();
            assert_eq!(Settings::read(&file).bead_width, expected);
        }
    }

    #[test]
    fn what_is_written_is_read_back() {
        let dir = tempfile::tempdir().unwrap();
        // The directory is not there before the first change.
        let file = dir.path().join("footplate/settings.json");
        let set = Settings {
            text: 17,
            look: Look::Dark,
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(Settings::read(&file), set);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 17,\n  \"look\": \"dark\"\n}\n"
        );
    }

    #[test]
    fn a_change_replaces_the_file_and_leaves_nothing_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        for text in [15, 17, 14] {
            let set = Settings {
                text,
                ..Settings::default()
            };
            set.write(&file).unwrap();
            assert_eq!(Settings::read(&file), set);
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    /// Whoever holds the old file finds its text whole after a change: it
    /// was never cut short to be written again, so that a footplate killed
    /// on the way leaves it as it was.
    #[cfg(unix)]
    #[test]
    fn a_change_never_cuts_the_old_file_short_and_keeps_its_mode_and_its_link() {
        use std::io::Read as _;
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let dir = tempfile::tempdir().unwrap();
        let (config, dotfiles) = (dir.path().join("footplate"), dir.path().join("dotfiles"));
        let (file, kept) = (config.join("settings.json"), dotfiles.join("window.conf"));
        for folder in [&config, &dotfiles] {
            fs::create_dir(folder).unwrap();
        }
        symlink(&kept, &file).unwrap();
        let set = |text| Settings {
            text,
            ..Settings::default()
        };
        // The link leads to no file yet, and the first write makes it.
        set(15).write(&file).unwrap();
        fs::set_permissions(&kept, fs::Permissions::from_mode(0o640)).unwrap();

        let mut before = fs::File::open(&kept).unwrap();
        set(17).write(&file).unwrap();
        let mut old = String::new();
        before.read_to_string(&mut old).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&old).unwrap(), set(15));

        // The link is one still, and what it leads to has the change, in
        // the mode it had.
        assert_eq!(fs::read_link(&file).unwrap(), kept);
        assert_eq!(Settings::read(&kept), set(17));
        let mode = fs::metadata(&kept).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
        for folder in [&config, &dotfiles] {
            assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
        }
    }

    /// A file that cannot be replaced is written in place where a write
    /// can, and is refused, as it was, where no write can.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_replaced_is_written_in_place_or_refused() {
        use std::os::unix::fs::PermissionsExt as _;
        // No file mode holds root: what is refused below for another
        // person would be written.
        if yard::running_as_root() {
            eprintln!("skipped: root (euid 0) is not held by a file's mode");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("footplate");
        let file = folder.join("settings.json");
        let mode = |path: &Path, mode| {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        };
        let set = |text| Settings {
            text,
            ..Settings::default()
        };
        set(15).write(&file).unwrap();

        // A directory that takes no other file.
        mode(&folder, 0o500);
        let written = set(17).write(&file);
        mode(&folder, 0o700);
        written.unwrap();
        assert_eq!(Settings::read(&file), set(17));

        // A file its person let nobody write.
        mode(&file, 0o400);
        let refused = set(18).write(&file).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(Settings::read(&file), set(17));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[test]
    fn hints_default_by_system() {
        // Off on both: a Mac has its menu bar, and the other systems the
        // window's own menu, with every key in it.
        assert!(!key_hints_default(true));
        assert!(!key_hints_default(false));
    }

    #[test]
    fn a_hidden_sidebar_is_kept_and_one_that_is_shown_is_left_out_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        Settings::default().write(&file).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(!text.contains("sidebar_hidden"), "{text}");
        assert!(!Settings::read(&file).sidebar_hidden);
        let hidden = Settings {
            sidebar_hidden: true,
            ..Settings::default()
        };
        hidden.write(&file).unwrap();
        assert_eq!(Settings::read(&file), hidden);
    }

    #[test]
    fn key_hints_are_left_out_of_the_file_until_chosen_and_kept_after() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        // Nobody chose: the file says nothing of it, and reads as none.
        assert_eq!(Settings::default().key_hints, None);
        Settings::default().write(&file).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(!text.contains("key_hints"), "{text}");
        assert_eq!(Settings::read(&file).key_hints, None);
        // Either choice is kept, off as well as on, right after the look.
        for chosen in [false, true] {
            let set = Settings {
                key_hints: Some(chosen),
                ..Settings::default()
            };
            set.write(&file).unwrap();
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                format!(
                    "{{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"key_hints\": {chosen}\n}}\n"
                )
            );
            assert_eq!(Settings::read(&file), set);
            assert_eq!(Settings::read(&file).key_hints, Some(chosen));
        }
        // A file from before the setting loads as it did, with no choice
        // made, and is written back without one.
        fs::write(&file, "{\n  \"text\": 17,\n  \"look\": \"dark\"\n}\n").unwrap();
        let old = Settings::read(&file);
        assert_eq!(
            old,
            Settings {
                text: 17,
                look: Look::Dark,
                ..Settings::default()
            }
        );
        assert_eq!(old.key_hints, None);
        old.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 17,\n  \"look\": \"dark\"\n}\n"
        );
    }

    #[test]
    fn voice_is_off_until_chosen_and_the_file_holds_no_key() {
        // The section stands after Yards.
        assert_eq!(Section::Voice.name(), "voice");
        assert_eq!(Section::Voice.title(), "Voice");
        assert_eq!(
            Section::ALL,
            [
                Section::ThisWindow,
                Section::Appearance,
                Section::Notifications,
                Section::Yards,
                Section::Voice,
                Section::Plugins,
                Section::Updates,
            ]
        );
        assert_eq!(Section::from("voice".to_string()), Section::Voice);

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        // Off until chosen: a file that says nothing of it reads off,
        // and writing it off keeps nothing of it, as the menu bar's is
        // left out while it is on.
        assert!(!Settings::default().voice);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{\"look\": \"light\"}").unwrap();
        assert!(!Settings::read(&file).voice);
        Settings::default().write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("voice"));
        // On, the file says so; the key kept beside it is never in it.
        let key = dir.path().join("footplate").join(yard::VOICE_KEY_FILE);
        yard::keep_voice_key(&key, "sk-voice-test-key").unwrap();
        let set = Settings {
            voice: true,
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"voice\": true\n}\n"
        );
        assert_eq!(Settings::read(&file), set);

        // A session left standing with nobody speaking ends itself after
        // five minutes until another number is chosen, which the file keeps
        // beside the switch, within what makes sense.
        assert_eq!(Settings::default().voice_idle, VOICE_IDLE);
        assert_eq!(
            Settings::default().voice_idle_limit(),
            std::time::Duration::from_secs(300)
        );
        let set = Settings {
            voice: true,
            voice_idle: 10,
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"voice\": true,\n  \"voice_idle\": 10\n}\n"
        );
        assert_eq!(Settings::read(&file), set);
        assert_eq!(set.voice_idle_limit(), std::time::Duration::from_secs(600));
        for (written, read) in [(0, VOICE_IDLE_MIN), (200, VOICE_IDLE_MAX)] {
            fs::write(&file, format!("{{\"voice_idle\": {written}}}")).unwrap();
            assert_eq!(Settings::read(&file).voice_idle, read, "{written}");
        }

        // The voice that speaks is the provider's own until one is chosen:
        // nothing of it is in the file while none is, and a name the file
        // holds is read as it stands, whether or not the provider has it.
        assert_eq!(Settings::default().voice_name, "");
        let set = Settings {
            voice: true,
            voice_name: "quartz".to_string(),
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"voice\": true,\n  \"voice_name\": \"quartz\"\n}\n"
        );
        assert_eq!(Settings::read(&file), set);
        Settings {
            voice_name: String::new(),
            ..set
        }
        .write(&file)
        .unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("voice_name"));
        fs::write(&file, r#"{"voice_name": "nobody"}"#).unwrap();
        assert_eq!(Settings::read(&file).voice_name, "nobody");
        fs::write(&file, r#"{"voice_name": ""}"#).unwrap();
        assert_eq!(Settings::read(&file).voice_name, "");

        // The microphone heard through is the system's default until one is
        // chosen: nothing of it is in the file while none is, and the id the
        // file holds is read as it stands, whether or not the host lists it.
        assert_eq!(Settings::default().voice_microphone, "");
        let set = Settings {
            voice: true,
            voice_microphone: "coreaudio:BuiltInMicrophoneDevice".to_string(),
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"voice\": true,\n  \"voice_microphone\": \"coreaudio:BuiltInMicrophoneDevice\"\n}\n"
        );
        assert_eq!(Settings::read(&file), set);
        Settings {
            voice_microphone: String::new(),
            ..set
        }
        .write(&file)
        .unwrap();
        assert!(
            !fs::read_to_string(&file)
                .unwrap()
                .contains("voice_microphone")
        );
        fs::write(&file, r#"{"voice_microphone": "alsa:gone"}"#).unwrap();
        assert_eq!(Settings::read(&file).voice_microphone, "alsa:gone");
        fs::write(&file, r#"{"voice_microphone": ""}"#).unwrap();
        assert_eq!(Settings::read(&file).voice_microphone, "");
        // The voice that speaks and the microphone that hears are kept apart.
        fs::write(
            &file,
            r#"{"voice_name": "ash", "voice_microphone": "alsa:default"}"#,
        )
        .unwrap();
        let both = Settings::read(&file);
        assert_eq!(
            (both.voice_name.as_str(), both.voice_microphone.as_str()),
            ("ash", "alsa:default")
        );
    }

    #[test]
    fn a_missing_or_damaged_file_is_today_s_look() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let today = Settings {
            text: 14,
            look: Look::Auto,
            ..Settings::default()
        };
        assert_eq!(Settings::read(&file), today);
        for damaged in [
            "",
            "{\"text\": 17, \"look\": \"da",
            "[]",
            "{\"text\": \"large\"}",
            "{\"text\": 17, \"look\": \"sepia\"}",
            "{\"text\": 1000}",
        ] {
            fs::write(&file, damaged).unwrap();
            assert_eq!(Settings::read(&file), today, "{damaged}");
        }
        fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(Settings::read(&file), today);
    }

    #[test]
    fn a_file_with_one_value_keeps_it_and_a_size_out_of_range_is_the_nearest_end() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(&file, "{\"look\": \"light\"}").unwrap();
        assert_eq!(
            Settings::read(&file),
            Settings {
                text: 14,
                look: Look::Light,
                ..Settings::default()
            }
        );
        fs::write(&file, "{\"text\": 3, \"later\": true}").unwrap();
        assert_eq!(Settings::read(&file).text, TEXT_MIN);
        fs::write(&file, "{\"text\": 200}").unwrap();
        assert_eq!(Settings::read(&file).text, TEXT_MAX);
    }

    #[test]
    fn the_size_steps_by_a_pixel_and_stops_at_the_ends() {
        let set = Settings::default();
        assert_eq!(set.clone().sized(1).text, 15);
        assert_eq!(set.clone().sized(-1).text, 13);
        assert_eq!(set.clone().sized(1).look, set.look);
        let mut large = set.clone();
        let mut small = set.clone();
        for _ in 0..40 {
            large = large.sized(1);
            small = small.sized(-1);
        }
        assert_eq!((small.text, large.text), (TEXT_MIN, TEXT_MAX));
        // The usual size is gpui's own rem, so nothing moved for those who
        // set nothing.
        assert_eq!(set.rem(), px(16.));
        assert!(small.rem() < set.rem() && set.rem() < large.rem());
    }

    #[test]
    fn the_yards_are_kept_in_their_order_with_the_open_one_and_never_a_token() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // A path whole on this system: from /, or on Windows from a
        // drive's root, where a path from / is not whole. The file holds
        // it as JSON, which writes each backslash twice.
        let socket = if cfg!(windows) {
            r"C:\Users\shop\.yardr\yard.sock"
        } else {
            "/home/shop/.yardr/yard.sock"
        };
        let set = Settings::default()
            .with_yard(
                None,
                Yard::far(
                    "plantime",
                    "https://plantime.example.net",
                    "yard-plantime.token",
                ),
                Some(&file),
            )
            .unwrap()
            .with_yard(None, Yard::near("shop", socket), None)
            .unwrap()
            .opening("plantime");
        assert_eq!(set.opened().name, "plantime");
        assert_eq!(set.opened().kind(), "paired");
        assert_eq!(set.yards[0].kind(), "local");
        set.write(&file).unwrap();
        assert_eq!(Settings::read(&file), set);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"{
  "text": 14,
  "look": "auto",
  "yards": [
    {
      "name": "this machine"
    },
    {
      "name": "plantime",
      "address": "https://plantime.example.net",
      "token_file": "yard-plantime.token"
    },
    {
      "name": "shop",
      "socket": SOCKET
    }
  ],
  "open": "plantime"
}
"#
            .replace("SOCKET", &serde_json::to_string(socket).unwrap())
        );
        // The yard that was open last is opened, else the first: a name
        // of none, as of a yard removed by hand, is the first too.
        assert_eq!(set.clone().opening("").opened().name, HERE);
        assert_eq!(set.clone().opening("gone").opened().name, HERE);
        // A file that lists none has this machine's.
        fs::write(&file, r#"{"yards": []}"#).unwrap();
        assert_eq!(Settings::read(&file), Settings::default());
    }

    #[test]
    fn a_file_from_before_the_switch_went_reads_and_drops_its_choice() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // The Crew | Arrivals switch kept its choice per yard; the arrivals
        // row keeps none, and a file that still names it reads all the
        // same, with the choice dropped.
        fs::write(&file, r#"{"arrivals": ["this machine"], "open": ""}"#).unwrap();
        let set = Settings::read(&file);
        assert_eq!(set, Settings::default());
        // A write keeps no choice anymore.
        set.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("arrivals"));
    }

    #[test]
    fn a_file_of_one_yard_from_before_there_were_several_opens_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // Paired with the yard at an address: that far yard first, called
        // by the address's host shortened to its first label, with the
        // token file the pairing wrote then, and this machine's after it,
        // which the window offered beside it before there was a list.
        fs::write(
            &file,
            "{\n  \"text\": 15,\n  \"look\": \"dark\",\n  \"remote\": true,\n  \"address\": \"https://mac.example.net:8443/yard\"\n}\n",
        )
        .unwrap();
        let set = Settings::read(&file);
        assert_eq!(
            set.yards,
            [
                Yard::far("mac", "https://mac.example.net:8443/yard", "yard.token"),
                Yard::near(HERE, "")
            ]
        );
        assert_eq!(
            [set.yards[0].kind(), set.yards[1].kind()],
            ["paired", "local"]
        );
        assert_eq!((set.text, set.look), (15, Look::Dark));
        // The paired one opens, as it did.
        assert_eq!(set.opened().name, "mac");
        assert_eq!(set.opened().kind(), "paired");
        assert_eq!(
            yard::token_path(&set.opened().token_file, Some(&file)).unwrap(),
            dir.path().join("yard.token")
        );

        // An old unmatched open name also fell back to the only yard. Once
        // the near yard is added, it must not start matching that name.
        fs::write(
            &file,
            "{\"remote\": true, \"address\": \"https://mac.example.net:8443/yard\", \"open\": \"this machine\"}",
        )
        .unwrap();
        let moved = Settings::read(&file);
        assert_eq!(moved.opened().name, "mac");

        // The next write keeps it as a list, and reads back the same.
        set.write(&file).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(
            !text.contains("remote") && text.contains("\"yards\""),
            "{text}"
        );
        assert_eq!(Settings::read(&file), set);

        // An existing list is respected even if legacy fields remain: a
        // person who removed this machine's yard does not get it back.
        fs::write(
            &file,
            r#"{"remote": true, "address": "https://mac.example.net:8443/yard", "yards": [{"name": "mac.example.net", "address": "https://mac.example.net:8443/yard", "token_file": "yard.token"}]}"#,
        )
        .unwrap();
        assert_eq!(
            Settings::read(&file).yards,
            [Yard::far(
                "mac.example.net",
                "https://mac.example.net:8443/yard",
                "yard.token"
            )]
        );

        // This machine's yard was chosen, or nothing ever was: the one
        // yard is this machine's, and the file says nothing of it.
        for near in [
            "{\"text\": 15}",
            "{\"remote\": false, \"address\": \"https://mac.example.net\"}",
            "{\"remote\": true}",
        ] {
            fs::write(&file, near).unwrap();
            let set = Settings::read(&file);
            assert_eq!(set.yards, [Yard::near(HERE, "")], "{near}");
            assert!(!set.opened().is_far());
            set.write(&file).unwrap();
            assert!(!fs::read_to_string(&file).unwrap().contains("yards"));
        }
        assert_eq!(host_of("http://[::1]:8790"), "::1");
        assert_eq!(host_of("http://127.0.0.1:8790/"), "127.0.0.1");
        assert_eq!(host_of("https://mac.example.net"), "mac");
        assert_eq!(
            host_of("https://adventuretime.tail5cf2e8.ts.net"),
            "adventuretime"
        );
        assert_eq!(host_of("droplet"), "droplet");
    }

    #[test]
    fn yards_of_one_name_or_of_none_in_a_file_are_told_apart_when_it_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // Only a list edited by hand comes to this.
        fs::write(
            &file,
            r#"{"yards": [{"name": "mac", "address": "https://mac.example.net", "token_file": "yard.token"},
                          {"name": " mac ", "address": "https://twin.example.net", "token_file": "yard.token"},
                          {"name": "mac", "socket": "/home/mac/.yardr/yard.sock"},
                          {"name": "mac 2"},
                          {"address": "https://shop.example.net", "token_file": "shop.token"},
                          {"name": "  "}],
                "open": "mac"}"#,
        )
        .unwrap();
        let set = Settings::read(&file);
        let names: Vec<&str> = set.yards.iter().map(|yard| yard.name.as_str()).collect();
        // The one with an address and no name is called by its host's
        // first label; the one with neither is a yard.
        assert_eq!(names, ["mac", "mac 2", "mac 3", "mac 2 2", "shop", "yard"]);
        // Each is itself by its name: the one the switcher's row opens,
        // and the one whose address stands beside it.
        for yard in &set.yards {
            assert_eq!(set.clone().opening(&yard.name).opened(), yard);
            assert_eq!(set.yard(&yard.name), Some(yard));
        }
        assert_eq!(set.opened().address, "https://mac.example.net");
        // Two of them on one token file are found from either, as they
        // are refused to be opened and paired.
        assert_eq!(set.shares("mac", Some(&file)).unwrap().0.name, "mac 2");
        assert_eq!(set.shares("mac 2", Some(&file)).unwrap().0.name, "mac");
        // Removing one leaves the other, and the file both name.
        fs::write(dir.path().join("yard.token"), "yardr-dev-kept\n").unwrap();
        let (less, left, _) = set.clone().without("mac 2", Some(&file));
        assert_eq!(
            left,
            TokenLeft::Shared(dir.path().join("yard.token"), "mac".into())
        );
        assert_eq!(less.yard("mac"), set.yard("mac"));
        assert!(dir.path().join("yard.token").exists());
    }

    #[test]
    fn the_rail_s_choice_is_the_window_s_and_a_file_that_kept_one_for_each_yard_gives_the_open_one_s()
     {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let first = Settings::default();
        first.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("rail"));
        for over in [
            None,
            Some(Over::Work),
            Some(Over::Pages),
            Some(Over::Yard),
            Some(Over::View("signalbox".into())),
        ] {
            let set = (first.clone())
                .with_mode(Mode::Timetable)
                .with_over(over.clone());
            set.write(&file).unwrap();
            assert_eq!(Settings::read(&file), set, "{over:?}");
        }

        // From before: the mode of the yard that opens, named or the first
        // of the list, and chat where it had none.
        let old = |open: &str, rail: &str| {
            let text = format!(
                r#"{{"yards": [{{"name": "mac"}}, {{"name": "shop"}}, {{"name": "new"}}],
                    "open": "{open}", {rail}
                    "modes": {{"mac": "timetable", "shop": "decisions"}}}}"#
            );
            fs::write(&file, text).unwrap();
            Settings::read(&file)
        };
        for (open, mode) in [
            ("shop", Mode::Decisions),
            ("mac", Mode::Timetable),
            ("", Mode::Timetable),
            ("new", Mode::Chat),
        ] {
            let read = old(open, "");
            assert_eq!(read.rail, Rail { mode, over: None }, "{open:?}");
            assert_eq!(read.yards.len(), 3);
        }
        // Once: what is written has the one choice alone, and a file that
        // names it goes by it.
        old("shop", "").write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("modes"));
        assert_eq!(Settings::read(&file).rail.mode, Mode::Decisions);
        let named = old("shop", r#""rail": {"mode": "chat", "over": "work"},"#);
        assert_eq!(named.rail.mode, Mode::Chat);
        assert_eq!(named.rail.over, Some(Over::Work));
    }

    #[test]
    fn the_open_section_is_this_window_until_picked_and_left_out_while_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = Settings::default();
        assert_eq!(set.section, Section::ThisWindow);
        set.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("section"));
        // A file from before sections opens the first.
        assert_eq!(Settings::read(&file).section, Section::ThisWindow);
        let set = Settings {
            section: Section::Voice,
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(Settings::read(&file).section, Section::Voice);
    }

    #[test]
    fn looking_for_updates_is_on_until_switched_off_and_the_answer_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let usual = Settings::default();
        usual.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("update"));
        assert!(Settings::read(&file).update_check);
        let set = Settings {
            update_check: false,
            update_seen: Some(Seen {
                version: "0.13.0".to_string(),
                at: 1_800_000_000,
            }),
            ..usual
        };
        set.write(&file).unwrap();
        assert_eq!(Settings::read(&file), set);
    }

    #[test]
    fn a_file_naming_a_section_that_is_gone_opens_the_first_and_reads_on() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // The crew's section went, and a file kept open on it still reads:
        // its section is the first, and the rest stands.
        fs::write(&file, r#"{"text": 17, "section": "crew"}"#).unwrap();
        let set = Settings::read(&file);
        assert_eq!(set.section, Section::ThisWindow);
        assert_eq!(set.text, 17);
        fs::write(&file, r#"{"section": "this window"}"#).unwrap();
        assert_eq!(Settings::read(&file).section, Section::ThisWindow);
        fs::write(&file, r#"{"section": "updates"}"#).unwrap();
        assert_eq!(Settings::read(&file).section, Section::Updates);
        // Agents & you, Connection and Telemetry went to the Yard view: a
        // file kept open on any of them opens the first, and reads on.
        for gone in ["agents", "connection", "telemetry"] {
            fs::write(&file, format!(r#"{{"text": 15, "section": "{gone}"}}"#)).unwrap();
            let set = Settings::read(&file);
            assert_eq!(set.section, Section::ThisWindow, "{gone}");
            assert_eq!(set.text, 15, "{gone}");
        }
    }

    #[test]
    fn each_yard_s_timetable_seen_is_kept_over_a_rename_and_gone_with_the_yard() {
        let set = Settings::default();
        assert_eq!(set.timetable_seen_of("mac"), None);
        let set = set.with_timetable_seen("mac", 21);
        assert_eq!(set.timetable_seen_of("mac"), Some(21));
        assert_eq!(set.timetable_seen_of("shop"), None);

        // A yard that is renamed keeps its seq under its new name.
        let set = Settings::default()
            .with_yard(None, Yard::near("mac", ""), None)
            .unwrap()
            .with_timetable_seen("mac", 21);
        let set = set
            .with_yard(Some("mac"), Yard::near("shop", ""), None)
            .unwrap();
        assert_eq!(set.timetable_seen_of("shop"), Some(21));
        assert_eq!(set.timetable_seen_of("mac"), None);
        // The file keeps what is named, and leaves the map out while
        // none is.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        set.clone().write(&file).unwrap();
        assert_eq!(Settings::read(&file).timetable_seen_of("shop"), Some(21));
        Settings::default().write(&file).unwrap();
        assert!(
            !fs::read_to_string(&file)
                .unwrap()
                .contains("timetable_seen")
        );
        // Removing a yard drops its seq.
        let (less, _, _) = set.without("shop", Some(&file));
        assert_eq!(less.timetable_seen_of("shop"), None);
    }

    #[test]
    fn each_yard_s_asks_seen_are_kept_over_a_rename_and_gone_with_the_yard() {
        let seen: BTreeSet<String> = ["yardr-a1 3".to_string()].into();
        let set = Settings::default()
            .with_yard(None, Yard::near("mac", ""), None)
            .unwrap()
            .with_asks_seen("mac", seen.clone());
        assert_eq!(set.asks_seen_of("mac"), Some(&seen));
        assert_eq!(set.asks_seen_of("shop"), None);
        // None seen unnames the yard.
        assert_eq!(
            set.clone()
                .with_asks_seen("mac", BTreeSet::new())
                .asks_seen_of("mac"),
            None
        );
        // A yard that is renamed keeps them under its new name.
        let set = set
            .with_yard(Some("mac"), Yard::near("shop", ""), None)
            .unwrap();
        assert_eq!(set.asks_seen_of("shop"), Some(&seen));
        assert_eq!(set.asks_seen_of("mac"), None);
        // The file keeps what is named, and leaves the map out while none is.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        set.clone().write(&file).unwrap();
        assert_eq!(Settings::read(&file).asks_seen_of("shop"), Some(&seen));
        Settings::default().write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("asks_seen"));
        // Removing a yard drops them.
        let (less, _, _) = set.without("shop", Some(&file));
        assert_eq!(less.asks_seen_of("shop"), None);
    }

    fn two_far(file: &Path) -> Settings {
        Settings::default()
            .with_yard(
                None,
                Yard::far("mac", "https://mac.example.net", "yard.token"),
                Some(file),
            )
            .unwrap()
            .with_yard(
                None,
                Yard::far(
                    "plantime",
                    "https://plantime.example.net",
                    "yard-plantime.token",
                ),
                Some(file),
            )
            .unwrap()
    }

    #[test]
    fn no_two_yards_share_a_name_or_a_token_file_by_adding_renaming_or_editing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = two_far(&file);
        let refused = |at: Option<&str>, yard: Yard| {
            set.clone().with_yard(at, yard, Some(&file)).unwrap_err()
        };

        // Adding: a name that is taken, no name, an address that is none.
        let why = refused(None, Yard::near("mac", ""));
        assert!(
            why.starts_with("There is a yard called mac already"),
            "{why}"
        );
        let why = refused(None, Yard::near("  ", ""));
        assert!(why.starts_with("A yard wants a name"), "{why}");
        let why = refused(
            None,
            Yard::far("shop", "http://shop.example.net", "shop.token"),
        );
        assert!(why.contains("plain http"), "{why}");
        let why = refused(None, Yard::near("shop", "run/yard.sock"));
        assert!(why.contains("is no path of a socket"), "{why}");

        // Adding with the token file of another: by its bare name, and by
        // the whole path of the same file.
        let shared = |why: String, of: &str| {
            assert!(
                why.starts_with(&format!(
                    "The token file {} is the yard {of}'s",
                    dir.path()
                        .join(format!(
                            "{}.token",
                            match of {
                                "mac" => "yard",
                                _ => "yard-plantime",
                            }
                        ))
                        .display()
                )),
                "{why}"
            );
        };
        shared(
            refused(
                None,
                Yard::far("shop", "https://shop.example.net", "yard.token"),
            ),
            "mac",
        );
        let whole = dir.path().join("yard-plantime.token");
        shared(
            refused(
                None,
                Yard::far("shop", "https://shop.example.net", whole.to_str().unwrap()),
            ),
            "plantime",
        );
        // A token file that is neither a bare name nor a whole path.
        for none in ["", "tokens/shop.token", "../shop.token", "..", "/"] {
            let why = refused(None, Yard::far("shop", "https://shop.example.net", none));
            assert!(why.contains("names no token file"), "{none:?}: {why}");
        }

        // Editing a yard onto another's file is refused the same; onto
        // its own, as with another address, it is taken.
        shared(
            refused(
                Some("plantime"),
                Yard::far("plantime", "https://plantime.example.net", "yard.token"),
            ),
            "mac",
        );
        let moved = set
            .clone()
            .with_yard(
                Some("plantime"),
                Yard::far("plantime", "https://new.example.net", "yard-plantime.token"),
                Some(&file),
            )
            .unwrap();
        assert_eq!(moved.yards[2].address, "https://new.example.net");
        assert_eq!(moved.yards.len(), 3);

        // Renaming keeps the token file, so it cannot come to another's;
        // only the name may not be one that is taken. The open yard stays
        // the open one under its new name, in its place in the list.
        let why = refused(
            Some("plantime"),
            Yard {
                name: "mac".into(),
                ..set.yards[2].clone()
            },
        );
        assert!(
            why.starts_with("There is a yard called mac already"),
            "{why}"
        );
        let renamed = set
            .clone()
            .opening("mac")
            .with_yard(
                Some("mac"),
                Yard {
                    name: "plantime 2".into(),
                    ..set.yards[1].clone()
                },
                Some(&file),
            )
            .unwrap();
        assert_eq!(
            renamed.yards[1],
            Yard::far("plantime 2", "https://mac.example.net", "yard.token")
        );
        assert_eq!(renamed.opened().name, "plantime 2");
        assert_eq!(renamed.shares("plantime 2", Some(&file)), None);

        // A list edited by hand may still have two on one file: it is
        // found, from either of them.
        let mut edited = set.clone();
        edited.yards[2].token_file = "yard.token".into();
        let (other, at) = edited.shares("plantime", Some(&file)).unwrap();
        assert_eq!(
            (other.name.as_str(), at),
            ("mac", dir.path().join("yard.token"))
        );
        assert_eq!(
            edited.shares("mac", Some(&file)).unwrap().0.name,
            "plantime"
        );
        assert_eq!(edited.shares(HERE, Some(&file)), None);
    }

    #[test]
    fn a_hosted_yard_keeps_a_session_file_beside_its_token_and_none_share() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = two_far(&file);
        let refused = |at: Option<&str>, yard: Yard| {
            set.clone().with_yard(at, yard, Some(&file)).unwrap_err()
        };

        // A hosted yard stands in the list with both files, and reads back.
        let hosted = set
            .clone()
            .with_yard(
                None,
                Yard::hosted(
                    "south",
                    "https://south.example.net",
                    "yard-south.token",
                    "yard-south.session",
                ),
                Some(&file),
            )
            .unwrap();
        let south = hosted.yard("south").unwrap();
        assert!(south.is_far() && south.is_hosted());
        assert!(!hosted.yard("mac").unwrap().is_hosted());
        hosted.write(&file).unwrap();
        let read = Settings::read(&file);
        assert_eq!(read.yard("south"), Some(south));
        // The session is never in the settings, only its file.
        crate::yard::keep_session_token(
            &dir.path().join("yard-south.session"),
            "kratos-dev-session",
        )
        .unwrap();
        let kept = fs::read_to_string(&file).unwrap();
        assert!(kept.contains("\"session_file\": \"yard-south.session\""));
        assert!(!kept.contains("kratos-dev-session"));

        // A session file that is none, the yard's own token file, and
        // another yard's token or session file are all refused.
        let why = refused(
            None,
            Yard::hosted(
                "shop",
                "https://shop.example.net",
                "shop.token",
                "tokens/shop.session",
            ),
        );
        assert!(why.contains("names no token file"), "{why}");
        let why = refused(
            None,
            Yard::hosted(
                "shop",
                "https://shop.example.net",
                "shop.token",
                "shop.token",
            ),
        );
        assert!(
            why.starts_with("The session file") && why.contains("own token file"),
            "{why}"
        );
        let why = refused(
            None,
            Yard::hosted(
                "shop",
                "https://shop.example.net",
                "shop.token",
                "yard.token",
            ),
        );
        assert!(
            why.starts_with(&format!(
                "The session file {} is the yard mac's",
                dir.path().join("yard.token").display()
            )),
            "{why}"
        );
        // And a token file another yard's session is in.
        let with_hosted = hosted.clone();
        let why = with_hosted
            .with_yard(
                None,
                Yard::far("shop", "https://shop.example.net", "yard-south.session"),
                Some(&file),
            )
            .unwrap_err();
        assert!(
            why.starts_with(&format!(
                "The token file {} is the yard south's",
                dir.path().join("yard-south.session").display()
            )),
            "{why}"
        );

        // A list edited by hand may still share: the hosted yard's
        // session against another's token or session is found.
        let mut edited = hosted.clone();
        edited.yards.push(Yard::hosted(
            "twin",
            "https://twin.example.net",
            "twin.token",
            "yard.token",
        ));
        let (other, at) = edited.session_shares("twin", Some(&file)).unwrap();
        assert_eq!(
            (other.name.as_str(), at),
            ("mac", dir.path().join("yard.token"))
        );
        assert_eq!(edited.session_shares("mac", Some(&file)), None);
        assert_eq!(edited.session_shares(HERE, Some(&file)), None);
        // A token file named for a new yard skips another yard's session
        // file of that name, as it skips its token file.
        let odd = hosted
            .clone()
            .with_yard(
                None,
                Yard::hosted(
                    "odd",
                    "https://odd.example.net",
                    "odd.token",
                    "yard-shop.token",
                ),
                Some(&file),
            )
            .unwrap();
        assert_eq!(odd.token_name("shop", Some(&file)), "yard-shop-2.token");
    }

    #[test]
    fn a_hosted_yard_names_its_account_and_edge_yard_and_a_direct_one_names_neither() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = two_far(&file);

        // The account, its handle and which of its yards stand with the
        // hosted yard, trimmed, and read back.
        let mut south = Yard::hosted(
            "south",
            "https://south.example.net",
            "yard-south.token",
            "yard-south.session",
        );
        south.account = " jo@example.net ".to_string();
        south.handle = " jo ".to_string();
        south.edge_yard = " airy ".to_string();
        let hosted = set.clone().with_yard(None, south, Some(&file)).unwrap();
        assert_eq!(hosted.yard("south").unwrap().account, "jo@example.net");
        assert_eq!(hosted.yard("south").unwrap().handle, "jo");
        assert_eq!(hosted.yard("south").unwrap().edge_yard, "airy");
        hosted.write(&file).unwrap();
        let read = Settings::read(&file);
        assert_eq!(read.yard("south").unwrap().account, "jo@example.net");
        assert_eq!(read.yard("south").unwrap().handle, "jo");
        assert_eq!(read.yard("south").unwrap().edge_yard, "airy");
        let kept = fs::read_to_string(&file).unwrap();
        assert!(kept.contains("\"account\": \"jo@example.net\""), "{kept}");
        assert!(kept.contains("\"handle\": \"jo\""), "{kept}");
        assert!(kept.contains("\"edge_yard\": \"airy\""), "{kept}");

        // An own yard spelled with its handle is kept as its bare name;
        // another account's stays owner/yard.
        let mut own = Yard::hosted(
            "own",
            "https://south.example.net",
            "yard-own.token",
            "yard-own.session",
        );
        own.account = "jo@example.net".to_string();
        own.handle = "jo".to_string();
        own.edge_yard = "jo/lab".to_string();
        let kept = set.clone().with_yard(None, own, Some(&file)).unwrap();
        assert_eq!(kept.yard("own").unwrap().edge_yard, "lab");
        let mut member = Yard::hosted(
            "member",
            "https://south.example.net",
            "yard-member.token",
            "yard-member.session",
        );
        member.account = "jo@example.net".to_string();
        member.handle = "jo".to_string();
        member.edge_yard = "alice/lab".to_string();
        let kept = set.clone().with_yard(None, member, Some(&file)).unwrap();
        assert_eq!(kept.yard("member").unwrap().edge_yard, "alice/lab");
        assert_eq!(
            kept.yard("member").unwrap().member(),
            Some(("alice".to_string(), "lab".to_string()))
        );
        assert_eq!(
            kept.yard("member").unwrap().title(),
            "member — member of alice's yard"
        );

        // A bare own yard, and one of another account, are distinguished
        // by the signed-in handle; a missing handle cannot tell the two.
        for (edge_yard, handle, marked) in [
            ("", "jo", false),
            ("airy", "jo", false),
            ("jo/lab", "jo", false),
            ("alice/lab", "jo", true),
            ("alice/lab", "", true),
            ("airy", "", false),
        ] {
            let mut yard = Yard::hosted(
                "south",
                "https://south.example.net",
                "yard-south.token",
                "yard-south.session",
            );
            yard.handle = handle.to_string();
            yard.edge_yard = edge_yard.to_string();
            assert_eq!(yard.member().is_some(), marked, "{edge_yard} {handle}");
            match marked {
                true => assert!(
                    yard.title().starts_with("south — member of "),
                    "{}",
                    yard.title()
                ),
                false => assert_eq!(yard.title(), "south", "{edge_yard} {handle}"),
            }
        }

        // A yard reached direct keeps neither, whatever it was given.
        let mut shop = Yard::far("shop", "https://shop.example.net", "yard-shop.token");
        shop.account = "jo@example.net".to_string();
        shop.handle = "jo".to_string();
        shop.edge_yard = "airy".to_string();
        let direct = set.clone().with_yard(None, shop, Some(&file)).unwrap();
        assert_eq!(direct.yard("shop").unwrap().account, "");
        assert_eq!(direct.yard("shop").unwrap().handle, "");
        assert_eq!(direct.yard("shop").unwrap().edge_yard, "");
        assert_eq!(direct.yard("shop").unwrap().member(), None);
        assert_eq!(direct.yard("shop").unwrap().title(), "shop");
        let mut near = Yard::near("home", "");
        near.account = "jo@example.net".to_string();
        near.handle = "jo".to_string();
        near.edge_yard = "airy".to_string();
        let direct = set.clone().with_yard(None, near, Some(&file)).unwrap();
        assert_eq!(direct.yard("home").unwrap().account, "");
        assert_eq!(direct.yard("home").unwrap().handle, "");
        assert_eq!(direct.yard("home").unwrap().edge_yard, "");
    }

    #[test]
    fn a_new_yard_s_token_file_is_named_for_it_and_skips_what_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = two_far(&file);
        assert_eq!(set.token_name("Shop", Some(&file)), "yard-shop.token");
        assert_eq!(
            set.token_name("  The Shop, north (2) ", Some(&file)),
            "yard-the-shop-north-2.token"
        );
        assert_eq!(set.token_name("...", Some(&file)), "yard-yard.token");
        // Another yard's token is in a file of that name.
        assert_eq!(
            set.token_name("Plantime", Some(&file)),
            "yard-plantime-2.token"
        );
        // A file of that name is there already, whoever's it is.
        fs::write(dir.path().join("yard-plantime-2.token"), "").unwrap();
        fs::write(dir.path().join("yard-shop.token"), "").unwrap();
        assert_eq!(
            set.token_name("plantime", Some(&file)),
            "yard-plantime-3.token"
        );
        assert_eq!(set.token_name("shop", Some(&file)), "yard-shop-2.token");
        // What it names is taken as a new yard's.
        let name = set.token_name("plantime", Some(&file));
        let more = set
            .clone()
            .with_yard(
                None,
                Yard::far("plantime north", "https://north.example.net", &name),
                Some(&file),
            )
            .unwrap();
        assert_eq!(
            more.token_name("plantime", Some(&file)),
            "yard-plantime-4.token"
        );
    }

    #[test]
    fn a_new_hosted_yard_s_session_file_is_named_for_it_and_skips_what_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = two_far(&file);
        assert_eq!(set.session_name("Shop", Some(&file)), "yard-shop.session");
        assert_eq!(
            set.session_name("  The Shop, north (2) ", Some(&file)),
            "yard-the-shop-north-2.session"
        );
        // Another yard's session is in a file of that name.
        let hosted = set
            .clone()
            .with_yard(
                None,
                Yard::hosted(
                    "south",
                    "https://south.example.net",
                    "yard-south.token",
                    "yard-shop.session",
                ),
                Some(&file),
            )
            .unwrap();
        assert_eq!(
            hosted.session_name("shop", Some(&file)),
            "yard-shop-2.session"
        );
        // A file of that name is there already, whoever's it is.
        fs::write(dir.path().join("yard-shop.session"), "").unwrap();
        assert_eq!(set.session_name("shop", Some(&file)), "yard-shop-2.session");
    }

    #[test]
    fn removing_a_yard_deletes_its_token_file_only_where_it_is_footplate_s_alone() {
        let dir = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let own = other.path().join("shop.token");
        let set = two_far(&file)
            .with_yard(
                None,
                Yard::far("shop", "https://shop.example.net", own.to_str().unwrap()),
                Some(&file),
            )
            .unwrap()
            .opening("plantime");
        let beside = |name: &str| dir.path().join(name);
        for token in [
            beside("yard.token"),
            beside("yard-plantime.token"),
            own.clone(),
        ] {
            crate::yard::keep_token(&token, "yardr-dev-kept").unwrap();
        }

        // A bare name beside the settings, and no other yard's: deleted.
        // The open yard removed leaves the first to open. What is to go is
        // told before, and is what goes.
        assert_eq!(set.goes_with("plantime", Some(&file)), (true, false));
        assert_eq!(set.goes_with("shop", Some(&file)), (false, false));
        assert_eq!(set.goes_with(HERE, Some(&file)), (false, false));
        let (less, left, _) = set.clone().without("plantime", Some(&file));
        assert_eq!(left, TokenLeft::Deleted(beside("yard-plantime.token")));
        assert!(!beside("yard-plantime.token").exists() && beside("yard.token").exists());
        assert_eq!(less.yard("plantime"), None);
        assert_eq!((less.yards.len(), less.opened().name.as_str()), (3, HERE));
        let said = left.said("plantime", Some(("jo", "laptop")));
        assert!(
            said.starts_with("plantime is removed, and its token's file"),
            "{said}"
        );
        assert!(said.ends_with("yardr user device rm jo laptop"), "{said}");

        // A whole path is the person's own file: left, and said so.
        let (less, left, _) = less.without("shop", Some(&file));
        assert_eq!(left, TokenLeft::Elsewhere(own.clone()));
        assert!(own.exists());
        let said = left.said("shop", None);
        assert!(said.contains("is left alone"), "{said}");
        assert!(
            said.ends_with("yardr user device rm <user> <device>"),
            "{said}"
        );

        // A file another yard's token is in, as in a list edited by hand:
        // left, and the settings say which yard keeps it.
        let mut edited = less.clone();
        edited
            .yards
            .push(Yard::far("twin", "https://twin.example.net", "yard.token"));
        let (edited, left, _) = edited.without("twin", Some(&file));
        assert_eq!(left, TokenLeft::Shared(beside("yard.token"), "mac".into()));
        assert!(beside("yard.token").exists());
        assert!(
            left.said("twin", None)
                .contains("the yard mac keeps its token in it")
        );
        assert_eq!(edited, less);

        // A yard of this machine has no token, and one that is not listed
        // changes nothing.
        let (less, left, _) = less.without(HERE, Some(&file));
        assert_eq!(left, TokenLeft::None);
        assert_eq!(
            left.said(HERE, None),
            "this machine is removed from the list. Its yard is as it was."
        );
        assert_eq!(
            less.clone().without("nobody", Some(&file)),
            (less.clone(), TokenLeft::None, TokenLeft::None)
        );
        // The last one removed leaves this machine's: a list is never
        // empty.
        let (none, left, _) = less.without("mac", Some(&file));
        assert_eq!(left, TokenLeft::Deleted(beside("yard.token")));
        assert_eq!(none.yards, [Yard::near(HERE, "")]);

        // A path that cannot be removed is reported honestly; the settings
        // must not say it deleted a token file that is still there.
        let blocked = beside("yard-blocked.token");
        fs::create_dir(&blocked).unwrap();
        let blocked_set = Settings::default()
            .with_yard(
                None,
                Yard::far(
                    "blocked",
                    "https://blocked.example.net",
                    "yard-blocked.token",
                ),
                Some(&file),
            )
            .unwrap();
        let (_, left, _) = blocked_set.without("blocked", Some(&file));
        assert_eq!(left, TokenLeft::Unmanaged(blocked.clone()));
        assert!(left.said("blocked", None).contains("left alone"));
        assert!(blocked.is_dir());
    }

    #[test]
    fn removing_a_yard_leaves_a_bare_file_it_did_not_write() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let token = dir.path().join("device.token");
        // A valid token on one line may have been kept by another program.
        fs::write(&token, format!("{}\n", crate::fake::TOKEN)).unwrap();
        let set = Settings::default()
            .with_yard(
                None,
                Yard::far("external", "https://external.example.net", "device.token"),
                Some(&file),
            )
            .unwrap();

        assert_eq!(set.goes_with("external", Some(&file)), (false, false));
        let (less, left, _) = set.without("external", Some(&file));
        assert_eq!(left, TokenLeft::Unmanaged(token.clone()));
        assert_eq!(
            fs::read_to_string(token).unwrap(),
            format!("{}\n", crate::fake::TOKEN)
        );
        assert!(less.yard("external").is_none());
    }

    #[test]
    fn a_yard_is_sealed_to_this_device_where_its_channel_key_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = Settings::default()
            .with_yard(
                None,
                Yard::hosted(
                    "south",
                    "https://south.example.net",
                    "yard-south.token",
                    "yard-south.session",
                ),
                Some(&file),
            )
            .unwrap()
            .with_yard(
                None,
                Yard::far("mac", "https://mac.example.net", "yard-mac.token"),
                Some(&file),
            )
            .unwrap();
        let south = set.yard("south").unwrap();
        assert!(!south.has_token(Some(&file)));
        let mac = set.yard("mac").unwrap();
        assert!(!south.sealed(Some(&file)));
        // A channel key kept beside the hosted yard's token seals it;
        // the same beside a direct yard's seals nothing that is said.
        let key = crate::e2e::ChannelKey::generate().unwrap();
        let yard = crate::e2e::ChannelKey::generate().unwrap();
        let address = crate::api::Address::parse("https://south.example.net").unwrap();
        crate::yard::keep_token(&dir.path().join("yard-south.token"), "yardr-dev-kept").unwrap();
        crate::yard::keep_channel(
            &dir.path().join("yard-south.token"),
            &key.private,
            &yard.public,
            &address,
        )
        .unwrap();
        crate::yard::keep_channel(
            &dir.path().join("yard-mac.token"),
            &key.private,
            &yard.public,
            &crate::api::Address::parse("https://mac.example.net").unwrap(),
        )
        .unwrap();
        assert!(south.sealed(Some(&file)));
        assert!(!mac.sealed(Some(&file)));
        // Only the device's token pairs it: another file of the yard's does
        // not, and a yard of this machine has none.
        assert!(south.has_token(Some(&file)) && !mac.has_token(Some(&file)));
        assert!(!Yard::near(HERE, "").has_token(Some(&file)));
        // Removing the yard takes its channel key with its token's.
        let (less, _, _) = set.without("south", Some(&file));
        assert!(less.yard("south").is_none());
        assert!(!dir.path().join("yard-south.token.key").exists());
    }

    #[test]
    fn removing_a_hosted_yard_deletes_its_session_file_with_its_token_s() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let set = Settings::default()
            .with_yard(
                None,
                Yard::hosted(
                    "south",
                    "https://south.example.net",
                    "yard-south.token",
                    "yard-south.session",
                ),
                Some(&file),
            )
            .unwrap()
            .with_yard(
                None,
                Yard::far("mac", "https://mac.example.net", "yard.token"),
                Some(&file),
            )
            .unwrap();
        let beside = |name: &str| dir.path().join(name);
        crate::yard::keep_token(&beside("yard-south.token"), "yardr-dev-kept").unwrap();
        crate::yard::keep_session_token(&beside("yard-south.session"), "kratos-dev-kept").unwrap();

        // Both files footplate's own: both go, and both are said.
        assert_eq!(set.goes_with("south", Some(&file)), (true, true));
        assert_eq!(set.goes_with("mac", Some(&file)), (false, false));
        let (less, token, session) = set.clone().without("south", Some(&file));
        assert_eq!(token, TokenLeft::Deleted(beside("yard-south.token")));
        assert_eq!(session, TokenLeft::Deleted(beside("yard-south.session")));
        assert!(!beside("yard-south.token").exists() && !beside("yard-south.session").exists());
        let said = session.said_session().unwrap();
        assert!(
            said.starts_with(&format!(
                "Its session's file {} goes with it.",
                beside("yard-south.session").display()
            )),
            "{said}"
        );
        assert!(said.contains("stays signed in at the edge"), "{said}");
        // A yard reached direct has no session to say.
        let (_, _, session) = less.clone().without("mac", Some(&file));
        assert_eq!(session, TokenLeft::None);
        assert_eq!(session.said_session(), None);

        // A session file another yard's token is in is left, and the
        // settings say which yard keeps it; one footplate did not write
        // is left alone.
        let mut edited = set.clone();
        crate::yard::keep_token(&beside("yard.token"), "yardr-dev-kept").unwrap();
        edited.yards[1].session_file = "yard.token".into();
        let (_, _, session) = edited.without("south", Some(&file));
        assert_eq!(
            session,
            TokenLeft::Shared(beside("yard.token"), "mac".into())
        );
        assert!(beside("yard.token").exists());
        assert!(
            session
                .said_session()
                .unwrap()
                .contains("the yard mac keeps a token in it")
        );

        fs::write(beside("yard-south.session"), "kratos-dev-outside\n").unwrap();
        let (_, _, session) = set.clone().without("south", Some(&file));
        assert_eq!(session, TokenLeft::Unmanaged(beside("yard-south.session")));
        assert!(beside("yard-south.session").exists());
        assert!(
            session
                .said_session()
                .unwrap()
                .contains("footplate did not write it as a session file")
        );
    }

    #[cfg(unix)]
    #[test]
    fn removing_an_unpaired_symlink_leaves_it_and_its_target_alone() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let target = dir.path().join("external.token");
        let link = dir.path().join("yard-link.token");
        fs::write(&target, format!("{}\n", crate::fake::TOKEN)).unwrap();
        symlink(&target, &link).unwrap();
        let set = Settings::default()
            .with_yard(
                None,
                Yard::far("linked", "https://linked.example.net", "yard-link.token"),
                Some(&file),
            )
            .unwrap();

        let (_, left, _) = set.without("linked", Some(&file));
        assert_eq!(left, TokenLeft::Unmanaged(link.clone()));
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::read_to_string(target).unwrap(),
            format!("{}\n", crate::fake::TOKEN)
        );
    }

    #[test]
    fn notifications_are_off_until_they_are_chosen_and_the_choice_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // Nobody chose: nothing tells, whatever the kind, and the file of
        // a person who changes something else says nothing of it.
        let usual = Settings::default();
        for kind in [Kind::Mail, Kind::Decision, Kind::Notice] {
            assert!(!usual.notifications.tells(kind), "{kind:?}");
        }
        fs::write(&file, "{\"text\": 15}").unwrap();
        assert_eq!(Settings::read(&file).notifications, Notify::default());
        usual.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("notifications"));

        // Switched on, mail and decisions tell, and the yard's notices
        // only once they are chosen.
        let on = Notify {
            on: true,
            ..Notify::default()
        };
        assert!(on.tells(Kind::Mail) && on.tells(Kind::Decision) && !on.tells(Kind::Notice));
        let chosen = on.with(Kind::Notice, true).with(Kind::Mail, false);
        assert!(!chosen.tells(Kind::Mail) && chosen.tells(Kind::Notice));
        let set = Settings {
            notifications: chosen,
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(Settings::read(&file), set);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"notifications\": {\n    \"on\": true,\n    \"mail\": false,\n    \"decisions\": true,\n    \"notices\": true,\n    \"mail_sound\": false,\n    \"decisions_sound\": true,\n    \"notices_sound\": false\n  }\n}\n"
        );
        // Off again, the kinds stay for the next time, and nothing tells.
        let off = Notify {
            on: false,
            ..chosen
        };
        assert!(!off.tells(Kind::Notice) && off.chosen(Kind::Notice));
        // A file that names one of them keeps the others as they are usual.
        fs::write(&file, "{\"notifications\": {\"on\": true}}").unwrap();
        assert_eq!(Settings::read(&file).notifications, on);
    }

    #[test]
    fn a_decision_alone_sounds_until_another_kind_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let heard = |notify: &Notify| {
            [Kind::Mail, Kind::Decision, Kind::Notice].map(|kind| notify.sounds(kind))
        };
        assert_eq!(heard(&Notify::default()), [false, true, false]);
        // A file from before the sounds has the usual ones.
        fs::write(
            &file,
            "{\"notifications\": {\"on\": true, \"mail\": true, \"decisions\": true, \"notices\": true}}",
        )
        .unwrap();
        assert_eq!(
            heard(&Settings::read(&file).notifications),
            [false, true, false]
        );
        // Each kind is chosen by itself, and kept.
        let chosen = Notify::default()
            .with_sound(Kind::Mail, true)
            .with_sound(Kind::Decision, false)
            .with_sound(Kind::Notice, true);
        assert_eq!(heard(&chosen), [true, false, true]);
        let set = Settings {
            notifications: chosen,
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(Settings::read(&file), set);
        // A sound tells of nothing by itself.
        assert!(!chosen.tells(Kind::Mail));
    }

    #[test]
    fn the_menu_bar_item_is_on_until_it_is_switched_off_and_closing_keeps_footplate_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // Nobody chose: it is on, a file from before it says nothing of it
        // and has it on, and the file of a person who changes something
        // else still says nothing.
        let usual = Settings::default();
        assert!(usual.menu_bar);
        fs::write(&file, "{\"text\": 15}").unwrap();
        assert!(Settings::read(&file).menu_bar);
        usual.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("menu_bar"));
        // With the item on, closing hides on a Mac, keeps the window in
        // the scratchpad under sway or i3 where a host draws the item, and
        // quits everywhere else. Whether a host draws it is asked of the
        // tray's watcher on Linux alone; the Mac's menu bar always has one.
        let closing = |settings: &Settings| {
            [System::Mac, System::Sway, System::Linux, System::Windows]
                .into_iter()
                .flat_map(|system| [(system, true), (system, false)])
                .map(|(system, host)| (system, host, settings.closing(system, host)))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            closing(&usual),
            [
                (System::Mac, true, Closing::Hide),
                (System::Mac, false, Closing::Hide),
                (System::Sway, true, Closing::Keep),
                (System::Sway, false, Closing::Quit),
                (System::Linux, true, Closing::Quit),
                (System::Linux, false, Closing::Quit),
                (System::Windows, true, Closing::Quit),
                (System::Windows, false, Closing::Quit),
            ]
        );

        // Switched off, it is kept, and closing quits wherever it is.
        let off = Settings {
            menu_bar: false,
            ..Settings::default()
        };
        off.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"menu_bar\": false\n}\n"
        );
        assert_eq!(Settings::read(&file), off);
        assert!(
            closing(&off)
                .iter()
                .all(|(_, _, closing)| *closing == Closing::Quit)
        );
    }

    #[test]
    fn the_tray_s_mark_is_the_system_s_until_white_or_black_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // Nobody chose: it is auto, a file from before it says nothing of
        // it and has it auto, and the file of a person who changes
        // something else still says nothing.
        let usual = Settings::default();
        assert_eq!(usual.tray, Look::Auto);
        fs::write(&file, "{\"text\": 15}").unwrap();
        assert_eq!(Settings::read(&file).tray, Look::Auto);
        usual.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("tray"));

        // White and black are kept, and read back as chosen.
        for mark in [Look::Light, Look::Dark] {
            let set = Settings {
                tray: mark,
                ..Settings::default()
            };
            set.write(&file).unwrap();
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                format!(
                    "{{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"tray\": \"{}\"\n}}\n",
                    mark.name()
                )
            );
            assert_eq!(Settings::read(&file), set);
        }
    }

    #[test]
    fn a_yard_s_view_is_its_usual_until_one_is_set() {
        let socket = Path::new("/tmp/footplate-test/yard.sock");
        // A near yard reached by this run's socket: the view's default.
        // One with another socket, a paired yard and a hosted yard have
        // none: no far yard's view is guessed from its address.
        assert_eq!(Yard::near(HERE, "").view(socket), Some(WEB_VIEW));
        assert_eq!(
            Yard::near("second home", "/tmp/footplate-test/yard.sock").view(socket),
            Some(WEB_VIEW)
        );
        assert_eq!(
            Yard::near("second home", "/home/jo/.yardr/yard.sock").view(socket),
            None
        );
        assert_eq!(
            Yard::far("mac", "https://mac.example.net", "yard-mac.token").view(socket),
            None
        );
        assert_eq!(
            Yard::hosted(
                "trial",
                "https://my.yardr.dev",
                "yard-trial.token",
                "yard-trial.session"
            )
            .view(socket),
            None
        );
        // Set, the set one wins over the usual, of any yard.
        let view = "https://plantime.example.net:8443/yard/";
        assert_eq!(
            Yard::near(HERE, "")
                .with_web_view(view)
                .unwrap()
                .view(socket),
            Some(view)
        );
        assert_eq!(
            Yard::far("mac", "https://mac.example.net", "yard-mac.token")
                .with_web_view(view)
                .unwrap()
                .view(socket),
            Some(view)
        );
    }

    #[test]
    fn the_web_view_s_address_is_kept_per_yard() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // Nobody chose: unset, and left out of the file.
        let usual = Settings::default();
        assert_eq!(usual.yard(HERE).unwrap().web_view, "");
        usual.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("web_view"));
        // Set on a yard, it is kept on its entry and read back; empty is
        // unset again.
        let set = usual
            .with_yard_view(HERE, "https://plantime.example.net:8443/yard/")
            .unwrap();
        assert_eq!(
            set.yard(HERE).unwrap().web_view,
            "https://plantime.example.net:8443/yard/"
        );
        set.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"yards\": [\n    {\n      \"name\": \"this machine\",\n      \"web_view\": \"https://plantime.example.net:8443/yard/\"\n    }\n  ]\n}\n"
        );
        assert_eq!(Settings::read(&file), set);
        let unset = set.with_yard_view(HERE, "").unwrap();
        assert_eq!(unset.yard(HERE).unwrap().web_view, "");
        assert_eq!(unset, Settings::default());
        // What is no address is refused with why, in the view's words,
        // and so is no yard of the list.
        let why = Settings::default()
            .with_yard_view(HERE, "plantime")
            .unwrap_err();
        assert_eq!(
            why,
            "\"plantime\" is no address of the web view: one starts with https://, or with http:// for the web view on this machine"
        );
        let why = Settings::default()
            .with_yard_view(HERE, "http://plantime:8791")
            .unwrap_err();
        assert!(
            why.starts_with(
                "http://plantime:8791 is refused: plain http is for the web view on this machine alone"
            ),
            "{why}"
        );
        let why = Settings::default()
            .with_yard_view("elsewhere", WEB_VIEW)
            .unwrap_err();
        assert_eq!(why, "The settings list no yard called elsewhere.");
        // The browser's own address of a yard behind the edge is kept as it
        // is typed, its path with it, and read back; a query is refused in
        // the view's words.
        let edge = Settings::default()
            .with_yard_view(HERE, " https://my.yardr.dev/y/mac/ ")
            .unwrap();
        assert_eq!(
            edge.yard(HERE).unwrap().web_view,
            "https://my.yardr.dev/y/mac/"
        );
        edge.write(&file).unwrap();
        assert_eq!(Settings::read(&file), edge);
        let why = Settings::default()
            .with_yard_view(HERE, "https://my.yardr.dev/?x=1")
            .unwrap_err();
        assert!(
            why.starts_with(
                "\"https://my.yardr.dev/?x=1\" is no address of the web view: it has no space, no query,"
            ),
            "{why}"
        );
    }

    #[test]
    fn the_run_base_is_kept_per_yard() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // Nobody chose: empty, and left out of the file; then the
        // yard's view, where it has one, on the sandbox port is the run
        // base.
        let usual = Settings::default();
        assert_eq!(usual.yard(HERE).unwrap().run_base, "");
        usual.write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("run_base"));
        // Set on a yard, it is kept on its entry and read back; empty is
        // empty again.
        let set = usual
            .with_yard_run(HERE, "https://pages.example.net/")
            .unwrap();
        set.write(&file).unwrap();
        assert!(
            fs::read_to_string(&file)
                .unwrap()
                .contains("\"run_base\": \"https://pages.example.net/\"")
        );
        assert_eq!(Settings::read(&file), set);
        assert_eq!(
            set.with_yard_run(HERE, "")
                .unwrap()
                .yard(HERE)
                .unwrap()
                .run_base,
            ""
        );
        // What is no address is refused with why, in the run base's words.
        let why = Settings::default()
            .with_yard_run(HERE, "plantime")
            .unwrap_err();
        assert_eq!(
            why,
            "\"plantime\" is no address of the run base: one starts with https://, or with http:// for the run base on this machine"
        );
        let why = Settings::default()
            .with_yard_run(HERE, "http://plantime:8789")
            .unwrap_err();
        assert!(
            why.starts_with(
                "http://plantime:8789 is refused: plain http is for the run base on this machine alone"
            ),
            "{why}"
        );
    }

    #[test]
    fn a_top_level_view_and_run_base_move_into_the_near_yard_s_entry() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        // A file from before each yard kept its own names them once at
        // the top: the near yard keeps what was set, and they are
        // written per yard only.
        fs::write(
            &file,
            "{\"web_view\": \"https://plantime.example.net:8443/yard/\", \"run_base\": \"https://pages.example.net/\"}",
        )
        .unwrap();
        let read = Settings::read(&file);
        assert_eq!(
            read.yard(HERE).unwrap().web_view,
            "https://plantime.example.net:8443/yard/"
        );
        assert_eq!(
            read.yard(HERE).unwrap().run_base,
            "https://pages.example.net/"
        );
        read.write(&file).unwrap();
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert!(written.get("web_view").is_none());
        assert!(written.get("run_base").is_none());
        assert_eq!(
            written["yards"][0]["web_view"],
            "https://plantime.example.net:8443/yard/"
        );
        assert_eq!(
            written["yards"][0]["run_base"],
            "https://pages.example.net/"
        );
        // Among several yards they are the near one's, and a paired yard
        // keeps none.
        fs::write(
            &file,
            "{\"yards\": [{\"name\": \"mac\", \"address\": \"https://mac.example.net\", \"token_file\": \"yard-mac.token\"}, {\"name\": \"this machine\"}], \"web_view\": \"https://plantime.example.net:8443/yard/\"}",
        )
        .unwrap();
        let read = Settings::read(&file);
        assert_eq!(read.yard("mac").unwrap().web_view, "");
        assert_eq!(
            read.yard(HERE).unwrap().web_view,
            "https://plantime.example.net:8443/yard/"
        );
        fs::write(
            &file,
            "{\"yards\": [{\"name\": \"mac\", \"address\": \"https://mac.example.net\", \"token_file\": \"yard-mac.token\"}], \"web_view\": \"https://plantime.example.net:8443/yard/\", \"run_base\": \"https://pages.example.net/\"}",
        )
        .unwrap();
        let read = Settings::read(&file);
        assert_eq!(read.yard("mac").unwrap().web_view, "");
        assert_eq!(read.yard("mac").unwrap().run_base, "");
        assert_eq!(
            read.yard(HERE).unwrap().web_view,
            "https://plantime.example.net:8443/yard/"
        );
        assert_eq!(
            read.yard(HERE).unwrap().run_base,
            "https://pages.example.net/"
        );
        // The view's default at the top is no one's setting, and where an
        // entry already names its own, that is the newer one and stands.
        fs::write(&file, format!("{{\"web_view\": \"{WEB_VIEW}\"}}")).unwrap();
        assert_eq!(Settings::read(&file).yard(HERE).unwrap().web_view, "");
        fs::write(
            &file,
            "{\"yards\": [{\"name\": \"this machine\", \"web_view\": \"https://kept.example.net/\"}], \"web_view\": \"https://plantime.example.net:8443/yard/\"}",
        )
        .unwrap();
        assert_eq!(
            Settings::read(&file).yard(HERE).unwrap().web_view,
            "https://kept.example.net/"
        );
    }

    #[test]
    fn a_yard_paired_again_keeps_its_view_and_a_change_of_view_alone_is_the_same_yard() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::far("mac", "https://mac.example.net", "yard-mac.token")
            .with_web_view("https://plantime.example.net:8443/yard/")
            .unwrap()
            .with_run_base("https://pages.example.net/")
            .unwrap();
        let set = Settings::default()
            .with_yard(None, yard, Some(&file))
            .unwrap();
        // Paired again, the entry is built anew and keeps them.
        let again = set.yard("mac").unwrap().clone();
        let set = set.with_yard(Some("mac"), again, Some(&file)).unwrap();
        let kept = set.yard("mac").unwrap();
        assert_eq!(kept.web_view, "https://plantime.example.net:8443/yard/");
        assert_eq!(kept.run_base, "https://pages.example.net/");
        // What follows the yard goes on through a change of them alone.
        let moved = kept.clone().with_web_view(WEB_VIEW).unwrap();
        assert!(kept.same_yard(&moved));
        assert!(!kept.same_yard(&Yard::far(
            "mac",
            "https://shop.example.net",
            "yard-mac.token"
        )));
        // And through no change of which of the account's yards at the
        // edge: another yard there is another yard to follow.
        let mut named = kept.clone();
        named.edge_yard = "airy".to_string();
        assert!(!kept.same_yard(&named));
    }

    // Its paths are a unix system's: `/elsewhere` is no absolute path on
    // Windows, which `file_under_appdata`'s test stands for.
    #[cfg(unix)]
    #[test]
    fn the_file_is_where_the_platform_has_a_program_s_configuration() {
        let os = |s: &str| Some(OsString::from(s));
        assert_eq!(
            file_under(true, os("/elsewhere"), os("/Users/jo")),
            Some(PathBuf::from("/elsewhere/footplate/settings.json"))
        );
        assert_eq!(
            file_under(true, None, os("/Users/jo")),
            Some(PathBuf::from(
                "/Users/jo/Library/Application Support/footplate/settings.json"
            ))
        );
        assert_eq!(
            file_under(true, os("relative"), os("/Users/jo")),
            Some(PathBuf::from(
                "/Users/jo/Library/Application Support/footplate/settings.json"
            ))
        );
        assert_eq!(
            file_under(false, os("/home/jo/.cfg"), os("/home/jo")),
            Some(PathBuf::from("/home/jo/.cfg/footplate/settings.json"))
        );
        assert_eq!(
            file_under(false, os("relative"), os("/home/jo")),
            Some(PathBuf::from("/home/jo/.config/footplate/settings.json"))
        );
        assert_eq!(
            file_under(false, None, os("/home/jo")),
            Some(PathBuf::from("/home/jo/.config/footplate/settings.json"))
        );
        assert_eq!(file_under(false, None, None), None);
        assert_eq!(
            file_under(true, os("/elsewhere"), None),
            Some(PathBuf::from("/elsewhere/footplate/settings.json"))
        );
    }

    #[test]
    fn on_windows_the_file_is_under_appdata_when_that_is_a_whole_path() {
        // A whole path on any system the test runs on: the temp dir stands
        // for the profile's `AppData\Roaming`.
        let roaming = std::env::temp_dir().join("Roaming");
        assert_eq!(
            file_under_appdata(Some(roaming.clone().into_os_string())),
            Some(roaming.join("footplate").join("settings.json"))
        );
        assert_eq!(file_under_appdata(Some(OsString::from("Roaming"))), None);
        assert_eq!(file_under_appdata(Some(OsString::new())), None);
        assert_eq!(file_under_appdata(None), None);
    }

    /// A frame as a window is left in: on a display the system names.
    fn a_frame() -> Frame {
        Frame {
            x: 135.,
            y: 77.5,
            width: 1200.,
            height: 800.,
            uuid: "37d8832a-2d66-02ca-b9f7-8f30a301b230".to_string(),
            state: FrameState::Windowed,
        }
    }

    #[test]
    fn the_window_s_frame_is_written_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        // A window never moved keeps none, and the file says nothing of it:
        // the file of a person who never moved the window is as it was.
        assert_eq!(Settings::default().window, None);
        Settings::default().write(&file).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("window"));
        assert_eq!(Settings::read(&file).window, None);
        // Moved, the frame stands after everything else in the file, each
        // of its values under its own name.
        let set = Settings {
            look: Look::Dark,
            window: Some(a_frame()),
            ..Settings::default()
        };
        set.write(&file).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"text\": 14,\n  \"look\": \"dark\",\n  \"window\": {\n    \"x\": 135.0,\n    \
             \"y\": 77.5,\n    \"width\": 1200.0,\n    \"height\": 800.0,\n    \
             \"uuid\": \"37d8832a-2d66-02ca-b9f7-8f30a301b230\",\n    \
             \"state\": \"windowed\"\n  }\n}\n"
        );
        assert_eq!(Settings::read(&file), set);
        // Each state by its own word, and a display the system gave no
        // uuid for as an empty one.
        for (state, word) in [
            (FrameState::Windowed, "windowed"),
            (FrameState::Maximized, "maximized"),
            (FrameState::Fullscreen, "fullscreen"),
        ] {
            let set = Settings {
                window: Some(Frame {
                    uuid: String::new(),
                    state,
                    ..a_frame()
                }),
                ..Settings::default()
            };
            set.write(&file).unwrap();
            let text = fs::read_to_string(&file).unwrap();
            assert!(text.contains(&format!("\"state\": \"{word}\"")), "{text}");
            assert!(text.contains("\"uuid\": \"\""), "{text}");
            assert_eq!(Settings::read(&file), set, "{word}");
        }
    }

    #[test]
    fn a_broken_or_partial_frame_is_none_kept_and_the_rest_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let whole =
            r#"{"x": 10, "y": 20, "width": 900, "height": 700, "uuid": "", "state": "maximized"}"#;
        // Whole, it is read, whole numbers and all, with whatever else an
        // older or a newer footplate wrote beside its values.
        fs::write(&file, format!(r#"{{"text": 17, "window": {whole}}}"#)).unwrap();
        assert_eq!(
            Settings::read(&file),
            Settings {
                text: 17,
                window: Some(Frame {
                    x: 10.,
                    y: 20.,
                    width: 900.,
                    height: 700.,
                    uuid: String::new(),
                    state: FrameState::Maximized,
                }),
                ..Settings::default()
            }
        );
        let with_more = whole.replace("}", r#", "scale": 2}"#);
        fs::write(&file, format!(r#"{{"window": {with_more}}}"#)).unwrap();
        assert!(Settings::read(&file).window.is_some());
        // Anything less is none kept, so the window opens as on a first
        // launch, and the settings beside it are read all the same.
        for broken in [
            // A value is missing.
            r#"{"x": 10, "y": 20, "width": 900, "height": 700, "uuid": ""}"#,
            r#"{"x": 10, "y": 20, "width": 900, "uuid": "", "state": "windowed"}"#,
            r#"{"width": 900, "height": 700}"#,
            r#"{}"#,
            // A value of another kind.
            r#"{"x": "10", "y": 20, "width": 900, "height": 700, "uuid": "", "state": "windowed"}"#,
            r#"{"x": 10, "y": 20, "width": 900, "height": null, "uuid": "", "state": "windowed"}"#,
            r#"{"x": 10, "y": 20, "width": 900, "height": 700, "uuid": 7, "state": "windowed"}"#,
            // A state there is none of.
            r#"{"x": 10, "y": 20, "width": 900, "height": 700, "uuid": "", "state": "tiled"}"#,
            // A frame nothing stands in.
            r#"{"x": 10, "y": 20, "width": 0, "height": 700, "uuid": "", "state": "windowed"}"#,
            r#"{"x": 10, "y": 20, "width": 900, "height": -700, "uuid": "", "state": "windowed"}"#,
            // Not a frame at all.
            "null",
            "true",
            "\"1200x800\"",
            "[10, 20, 900, 700]",
        ] {
            fs::write(
                &file,
                format!(r#"{{"text": 17, "look": "dark", "window": {broken}}}"#),
            )
            .unwrap();
            assert_eq!(
                Settings::read(&file),
                Settings {
                    text: 17,
                    look: Look::Dark,
                    ..Settings::default()
                },
                "{broken}"
            );
        }
    }

    #[test]
    fn a_frame_stands_while_its_numbers_are_finite_and_its_sides_are_something() {
        assert!(a_frame().stands());
        // A window may stand left of or above its display's origin.
        assert!(
            Frame {
                x: -1800.,
                y: -40.,
                ..a_frame()
            }
            .stands()
        );
        for not in [
            Frame {
                x: f32::NAN,
                ..a_frame()
            },
            Frame {
                y: f32::INFINITY,
                ..a_frame()
            },
            Frame {
                width: 0.,
                ..a_frame()
            },
            Frame {
                height: -1.,
                ..a_frame()
            },
            Frame {
                width: f32::NAN,
                ..a_frame()
            },
        ] {
            assert!(!not.stands(), "{not:?}");
        }
    }
}
