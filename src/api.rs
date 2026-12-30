//! The yard's socket API, as docs/api.md of the yardr repository promises it
//! to a program that is not yardr: HTTP/1.1 over a unix socket, a call a
//! `POST /call/<Method>` with its arguments as a JSON object, the stream a
//! `GET /events?after=<seq>` of one JSON event a line.
//!
//! A yard that is not on this machine is reached at its listener instead,
//! as that page's "Over the network" has it: the same requests under
//! `/user/`, over TCP with TLS, each with the device's token.
//!
//! Only the calls and fields that page lists are read here. The few
//! lines of HTTP are written out, since a call is one request on one
//! connection and neither needs a runtime nor a client library with a unix
//! connector.
//!
//! The socket is a unix one: on Windows there is no yard of this machine to
//! reach by it, and a yard is reached at its address alone.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use std::{env, fmt, thread};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

use crate::e2e;
use crate::log;
use crate::pake;

/// What footplate says it is to the yard. Nothing is decided by it today.
const CLIENT: &str = concat!("footplate/", env!("CARGO_PKG_VERSION"));

/// How long a call may take to answer. The stream is silent while nothing
/// happens: it is read as long as its follower says (`Client::events`).
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a yard's address may take to be connected to.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The sandbox origin's port: a note's pages run there, on the web
/// view's host, unless the run base says otherwise.
const RUN_PORT: u16 = 8789;

/// A stream over the network is silent while nothing happens, and a link
/// that went away says nothing either: the system asks the other end after
/// this long a silence, then again every `KEEPALIVE_INTERVAL`, and after
/// `KEEPALIVE_RETRIES` asked with no answer the connection is dead. So a
/// dead stream ends within about a minute and is opened again, where the
/// system's own interval and count (75 s, 8 on macOS) take ten.
const KEEPALIVE: Duration = Duration::from_secs(30);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEPALIVE_RETRIES: u32 = 3;

/// A server that replaces itself with a newer build refuses calls meanwhile;
/// yardr makes the call again after this long, for up to that long.
const REPLACING_PAUSE: Duration = Duration::from_millis(100);
const REPLACING_PATIENCE: Duration = Duration::from_secs(30);

/// A GET the yard is slow to answer is asked again after this long, this
/// many times: GETs change nothing, so asking again is safe. Anything else
/// is asked once: a write may have run, and a read called by POST is no GET.
const SLOW_PAUSE: Duration = Duration::from_millis(100);
const SLOW_RETRIES: u32 = 1;

/// Pairing answers hold a device token, and sealed pairing answers
/// wrap one Noise message. The yard's answer is small; do not let a
/// relay turn either response into an unbounded read.
const PAIR_ANSWER_LIMIT: usize = 64 << 10;
/// The web view's `/health` is a few builds and times: what reads past
/// this is no view's health.
const HEALTH_LIMIT: usize = 16 << 10;
const SEALED_HANDSHAKE_ANSWER_LIMIT: usize = 65535;
/// The edge carries sealed answers in a 16 MiB body, ciphertext and
/// framing included.
const SEALED_ANSWER_LIMIT: usize = 16 << 20;

/// The error code of a server that is replacing itself, and of a name the
/// yard does not have.
const REPLACING: &str = "replacing";
pub const NOT_FOUND: &str = "not-found";

/// The code of the edge's refusal of a call for its size, which
/// [`Error::too_large`] tells.
const TOO_LARGE: &str = "too_large";

/// The most bytes `PutBlob` takes in a yard that has set no cap of its own.
pub const BLOB_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// The most bytes of a file that one call carries, and the size of each part
/// of a larger one (`PutBlobPart`). A call through the edge is bounded to
/// 1 MiB, and a file travels in base64, a third larger than its bytes: this
/// much is 512 KiB of it, which leaves the room docs/api.md says the link's
/// frame wants.
pub const BLOB_PART_BYTES: usize = 384 * 1024;

/// The most files a mail or a note carries in a yard that answers no
/// count of its own.
pub const FILES_MAX: u64 = 64;

/// Why a call or the stream did not answer.
#[derive(Debug)]
pub enum Error {
    /// Nothing listens: the socket is missing, refused, or went away.
    Down(io::Error),
    /// The yard is slow to answer: a connect, read or write gave up for
    /// its timeout (on macOS a slow unix socket reads as EAGAIN, "os error
    /// 35"). `idempotent` says the request changes nothing, so its timeout
    /// says nothing of the yard having done anything: a GET was asked
    /// again first, and a read is read again by the window. Anything else
    /// was asked once, and may have run. A call is a POST whether it reads
    /// or writes, so it is told by the call (`reads`) and not by the verb.
    /// `sent` says the request went out. Where the connect gave up, or the
    /// handshake a sealed call waits for first, it did not, so its write is
    /// said to be unsent and safe to send again.
    Slow { idempotent: bool, sent: bool },
    /// The call reached the yard, and the yard said no. `message` is a
    /// sentence for a person: shown, never read.
    Refused { code: String, message: String },
    /// What came back is not what docs/api.md says.
    Protocol(String),
    /// The yard's listener answered 401 with `WWW-Authenticate: Bearer`:
    /// the token is not a device's, or the device was removed. It is no
    /// fault that passes, so nothing is asked again until the device has a
    /// token again.
    NotLetIn,
    /// The edge answered 401 carrying `X-Edge-Refusal: session`: the
    /// session token is none Kratos knows, or none was sent. It is no
    /// fault that passes either, so nothing is asked again until signed
    /// in again. The device pairing is untouched.
    NotSignedIn,
    /// A 401 that is neither of those: it carries neither the edge's
    /// `X-Edge-Refusal: session` nor the listener's `WWW-Authenticate:
    /// Bearer`, so no check of this device refused it. Something else
    /// answered, as the yard's web view does a request the edge sent it by
    /// mistake. The device is not out, so this is no reason to pair again;
    /// what asked is asked again.
    Gateway,
    /// At the yard's address nothing is under `/user/`: 404 to a call. A
    /// yard answers so while it has no device at all, with a token or
    /// without, and so does an address that is no yard's listener.
    NoDevice,
    /// The stream said nothing for as long as its reader waits, and stands
    /// between two events: it may be read on. Its reader asks the yard
    /// whether anything happened meanwhile.
    Silent,
}

impl Error {
    /// Whether the yard answered that it has no such user, crew member or
    /// peer.
    pub fn not_found(&self) -> bool {
        matches!(self, Error::Refused { code, .. } if code == NOT_FOUND)
    }

    /// Whether the edge took the sign-in and refused the email or the
    /// password, and not that no sign-in could be asked for.
    pub fn bad_sign_in(&self) -> bool {
        matches!(self, Error::Refused { code, .. } if code == "bad_sign_in")
    }

    /// Whether the edge answered that the call is larger than it carries
    /// (a 413, which it says before the call reaches a yard): the yard has
    /// said nothing of it, and a call as large is refused again.
    pub fn too_large(&self) -> bool {
        matches!(self, Error::Refused { code, .. } if code == TOO_LARGE)
    }

    /// Whether the edge answered for its link and not the yard: the yard
    /// is away, gave no answer in time, or the link is busy. None of them
    /// is the yard's word on the call, so what asked is asked again.
    pub fn edge_link(&self) -> bool {
        matches!(self, Error::Refused { code, .. } if matches!(code.as_str(), "away" | "no_answer" | "busy"))
    }

    /// Whether what failed may pass by itself, so that a read is worth
    /// asking again in a while: nothing answered, or not in time, or what
    /// answered was the edge or a gateway and not the yard. An answer of
    /// the yard's, a device or session that is let in no longer and what
    /// cannot be read come back the same.
    pub fn passes(&self) -> bool {
        match self {
            Error::Slow { .. } | Error::Down(_) | Error::Silent | Error::Gateway => true,
            Error::Refused { .. } => self.edge_link(),
            Error::Protocol(_) | Error::NotLetIn | Error::NotSignedIn | Error::NoDevice => false,
        }
    }

    /// Whether the call may have run all the same: the edge sent it down
    /// the link and heard nothing back in time. (Away and busy are
    /// answered before it is sent.)
    pub fn may_have_run(&self) -> bool {
        matches!(self, Error::Refused { code, .. } if code == "no_answer")
    }

    /// How a request that failed so is said in the line it leaves
    /// ([`Sent`]).
    fn outcome(&self) -> &'static str {
        match self {
            Error::Slow { .. } | Error::Silent => "timeout",
            Error::Down(err) if timed_out(err) => "timeout",
            Error::Down(_) => "down",
            Error::Refused { .. }
            | Error::NotLetIn
            | Error::NotSignedIn
            | Error::Gateway
            | Error::NoDevice => "refused",
            Error::Protocol(_) => "unreadable",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Down(err) => write!(f, "the yard does not answer ({err})"),
            Error::Slow {
                idempotent: true, ..
            } => f.write_str("the yard is slow to answer; trying again"),
            Error::Slow {
                idempotent: false,
                sent: false,
            } => f.write_str(
                "the yard did not answer in time, and nothing was sent; it is safe to send again",
            ),
            Error::Slow {
                idempotent: false,
                sent: true,
            } => f.write_str(
                "the yard did not answer in time, and the action may or may not have happened",
            ),
            Error::Refused { message, .. } => f.write_str(message),
            Error::Protocol(what) => {
                write!(f, "the yard answered what footplate cannot read: {what}")
            }
            Error::NotLetIn => f.write_str("this device is no longer let in"),
            Error::NotSignedIn => f.write_str("this session is no longer signed in"),
            Error::Gateway => f.write_str(
                "a gateway turned the request away (401), which does not mean this device is out",
            ),
            Error::NoDevice => {
                f.write_str("the yard has no device, or the address is not a yard's")
            }
            Error::Silent => f.write_str("the yard's stream said nothing for a while"),
        }
    }
}

impl std::error::Error for Error {}

/// Whether the yard refused `UserOpenAsks` as a method it does not have: a
/// yardr from before the call. The yard's words are matched whole, with
/// their code, as the edge matches them for this call. It is one call's
/// fallback and no flag of the yard being old, so no prefix of "no such
/// method" is read: another call's refusal, or a refusal of this one for
/// other reasons, is not it. The message is read here, as the helpers of
/// `model` read the others', and when the words change the refusal shows
/// as any refusal does.
fn no_open_asks(err: &Error) -> bool {
    matches!(err, Error::Refused { code, message }
        if code == "error" && message == "no such method UserOpenAsks")
}

/// Whether the yard refused `PutBlobPart` as a method it does not have: a
/// yardr from before the call. Matched whole, as [`no_open_asks`] is, for
/// the same reason: it is one call's fallback (the file goes whole, as it
/// always did) and no flag of the yard being old.
fn no_blob_part(err: &Error) -> bool {
    matches!(err, Error::Refused { code, message }
        if code == "error" && message == "no such method PutBlobPart")
}

/// Whether the yard refused `Mail` for its `on` argument: a yardr from
/// before the line a window says of itself. The yard names the first of
/// the arguments it does not have, by name (`files` comes before `on`), so
/// a mail that carries a file to a yard that has neither is refused for the
/// file, as it always was, and is no case of this. Read as [`no_open_asks`]
/// reads its call's refusal, for the same reason: it is one call's
/// fallback, and when the words change the refusal shows as any refusal
/// does.
fn no_mail_on(err: &Error) -> bool {
    matches!(err, Error::Refused { code, message }
        if code == "error" && message.starts_with("argument \"on\": Mail has none of that name"))
}

/// Whether the yard refused `ProviderStep` for its `groups` argument: a
/// yardr from before off and on took the groups by name. The call is an
/// operator's, and the yard does not say back the name of an argument it does
/// not have there, since one could be a secret put in the wrong place (`an
/// argument: ProviderStep has none of that name`); the words that name it are
/// read as well. `groups` is the one argument sent that such a yard has not,
/// and a call refused for an argument did nothing, so it can be made again.
/// Read as [`no_open_asks`] reads its call's refusal: it is one call's
/// fallback, and when the words change the refusal shows as any refusal does.
fn no_step_groups(err: &Error) -> bool {
    let Error::Refused { code, message } = err else {
        return false;
    };
    code == "error"
        && ["an argument", "argument \"groups\""]
            .iter()
            .filter_map(|argument| message.strip_prefix(argument))
            .any(|rest| rest.starts_with(": ProviderStep has none of that name"))
}

/// How many bytes of a file the yard holds, where it refused a part for
/// starting past them. The yard says so in its words (docs/api.md, "with
/// the number of bytes held in the words"): `this part starts at offset
/// 786432, and the yard holds the first 393216 bytes of the file: send it
/// again from offset 393216`. Read here as `no_open_asks` reads its call's
/// refusal, and a refusal in other words, or of another kind, is none: it
/// shows as any refusal does.
fn blob_held(err: &Error) -> Option<usize> {
    let Error::Refused { code, message } = err else {
        return None;
    };
    if code != "error" {
        return None;
    }
    let (_, held) = message.split_once("the yard holds the first ")?;
    let (held, _) = held.split_once(" bytes of the file")?;
    held.parse().ok()
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Error::Down(err)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// `null` where a list (or an object) is promised is the empty one.
fn or_default<'de, D, T>(d: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// An ask the yard says nothing of is concealed: a yard from before the
/// ask said draws every secret hidden.
fn concealed() -> bool {
    true
}

/// The yard's settings, of which a client reads the operator, the cap on
/// a file, how many of them a mail or a note carries, and whether the
/// yard is a hosted one. The operator's words to their agents are in the
/// settings too, but the window reads them in what a prime says
/// ([`PrimeInputs`]), where the yard has them as its sessions read them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub operator: String,
    /// A whole number in a string; absent when the yard has set none.
    #[serde(default)]
    pub blob_max_bytes: String,
    /// A whole number in a string; absent when the yard answers none.
    #[serde(default)]
    pub files_max: String,
    /// `true` where the yard is a hosted one, `false` where its operator
    /// runs it. Absent to a device of no operator, whatever the yard is,
    /// and on a yard from before the key. Only `true` says hosted.
    #[serde(default)]
    pub hosted: String,
    /// `true` or `false`: whether the yardmaster may file a shell card,
    /// which the operator's device turns with [`Client::set_switch`].
    /// Absent to a device of no operator, and on a yard from before the
    /// key. `None` distinguishes those cases from an operator's explicit
    /// `false`; only `Some("true")` says on.
    #[serde(default)]
    pub shell_cards: Option<String>,
    /// `true` or `false`: whether the yardmaster may file a general card.
    /// An operator's device is always told it by a yard that has it, and a
    /// member's never; the socket leaves it out where nobody has set it.
    #[serde(default)]
    pub general_cards: Option<String>,
    /// `notify` or `off`: whether the yard mails of a new release. Told
    /// where `general_cards` is.
    #[serde(default)]
    pub auto_upgrade: Option<String>,
    /// The address the yard's listener stands at, empty where it has none.
    /// The socket tells it; a device is not told.
    #[serde(default)]
    pub hook_addr: String,
}

impl Settings {
    /// Whether a phone can reach the yard with no edge between them: its
    /// listener is off loopback. A public address for its hooks
    /// (`hook_public_url`) does not say so: what stands there is to pass
    /// `/hooks/` alone, and a phone pairs at `/user/pair`.
    pub fn own_address(&self) -> bool {
        let host = self.hook_addr.rsplit_once(':').map_or("", |(host, _)| host);
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let localhost = host.strip_suffix('.').unwrap_or(host);
        let loopback = localhost.eq_ignore_ascii_case("localhost")
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback());
        !self.hook_addr.is_empty() && !loopback
    }

    /// The value of the switch `key`, as [`Client::set_switch`] names it;
    /// `None` where the yard did not tell it.
    pub fn switch(&self, key: &str) -> Option<&str> {
        match key {
            "shell_cards" => self.shell_cards.as_deref(),
            "general_cards" => self.general_cards.as_deref(),
            "auto_upgrade" => self.auto_upgrade.as_deref(),
            _ => None,
        }
    }

    /// The most bytes `PutBlob` takes.
    pub fn blob_cap(&self) -> u64 {
        self.blob_max_bytes.parse().unwrap_or(BLOB_MAX_BYTES)
    }

    /// The most files a mail or a note carries.
    pub fn files_cap(&self) -> u64 {
        self.files_max.parse().unwrap_or(FILES_MAX)
    }
}

/// A file mail carries, or a note of a bead, or a hook delivery: an image,
/// a page, or any other bytes under the cap, with its base name. As a
/// letter, a note or `DeliveryFiles` names it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct BlobRef {
    /// The SHA-256 of its bytes, in hex: `GET /blobs/<hash>` answers them.
    #[serde(default)]
    pub hash: String,
    /// What the bytes are, as the yard read them: `image/png`,
    /// `image/jpeg`, `text/html; charset=utf-8` for a page, anything else
    /// for a file.
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub bytes: u64,
    /// The file's base name, as the sender gave it; empty for what was
    /// pasted, and for a letter from before files carried names.
    #[serde(default)]
    pub name: String,
    /// What a page declares itself to be: `deck` or `board`; empty for a
    /// document, for a file that is no page, and from an older yard.
    #[serde(default)]
    pub page_kind: String,
    /// A deck's slides or a board's frames, in file order: what a comment
    /// on the page can point at ([`Client::comment_page`]). The yard lists
    /// the first 200; empty on every other file and from an older yard.
    #[serde(default, deserialize_with = "or_default")]
    pub anchors: Vec<PageAnchor>,
    /// How many slides or frames the file has, where that is more than
    /// `anchors` lists; 0 otherwise.
    #[serde(default)]
    pub anchors_total: usize,
    /// On mail from a linked yard and on a hook delivery's file only: why
    /// this yard did not take the file, when it did not. There is none to
    /// ask for then, and no hash.
    #[serde(default)]
    pub not_taken: String,
}

/// One slide or frame of a page file: its element's `id`, and the first
/// heading inside it, empty where it has none.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PageAnchor {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub heading: String,
}

/// Where a comment on a page points: a slide or a frame of one version, as
/// that version had it, whatever a later one holds.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PageAt {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub heading: String,
    /// The page's version, counted from 1.
    #[serde(default)]
    pub version: u64,
}

/// What `PutBlobPart` answers for a part: how many bytes of the file the
/// yard holds from its start, which is where the next part starts, and with
/// the part that makes the file whole the file as `PutBlob` answers it.
#[derive(Deserialize)]
struct BlobPart {
    #[serde(default)]
    received: u64,
    #[serde(default)]
    blob: Option<BlobRef>,
}

/// A file `Mail`, `MailPeer` and `AddNote` carry, by the hash `PutBlob`
/// answered and the base name the person gave it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BlobFile {
    pub hash: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct User {
    pub name: String,
    /// The user's role: `operator` or `member`; absent reads as `member`.
    #[serde(default)]
    pub role: String,
    /// The user's mail is read through this seq.
    #[serde(default)]
    pub cursor: u64,
    /// The same for the user's notifications.
    #[serde(default)]
    pub notification_cursor: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CrewMember {
    pub name: String,
    #[serde(default)]
    pub enabled: bool,
    /// `stopped`, `running` or `failed`.
    #[serde(default)]
    pub state: String,
    /// What a running session does: `working`, `idle`, `blocked`, `unknown`,
    /// or nothing when none runs or the daemon has not looked yet.
    #[serde(default)]
    pub status: String,
    /// Whether the running session sits at its harness's login screen,
    /// which its runtime often reads as idle, and whether the yard leads
    /// that login through asks of the operator. The yard serves each only
    /// while true, so an absent field reads false, as does a yard from
    /// before it served them; the handle is not read. Both are listed on
    /// the `Crew` table of yardr's docs/api.md.
    #[serde(default)]
    pub login_screen: bool,
    #[serde(default)]
    pub login_led: bool,
    /// The harness kind, the model and the effort its config names: each
    /// empty where it names none, and the yard's default kind or the
    /// harness's own applies.
    #[serde(default, deserialize_with = "or_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "or_default")]
    pub model: String,
    #[serde(default, deserialize_with = "or_default")]
    pub effort: String,
    /// A change of those that not every session of it runs on yet; none
    /// where none stands, and from a yard from before `PutCrewSettings`.
    #[serde(default)]
    pub switch: Option<CrewSwitch>,
}

/// A change of what a crew member runs on, while its sessions move to it:
/// when it was made, and by whom.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CrewSwitch {
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub by: String,
}

/// Everything a session of a crew member runs on, as `PutCrewSettings`
/// answers it. A text that is empty is not set, or not known to the yard.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CrewRuns {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
    #[serde(default)]
    pub fallback_model: String,
    /// The flags the harness starts with, word for word.
    #[serde(default, deserialize_with = "or_default")]
    pub args: Vec<String>,
    /// The kind's permission preset whose flags are exactly `args`; empty
    /// where none is.
    #[serde(default)]
    pub preset: String,
    /// The provider it burns, by the word `Providers` has for it.
    #[serde(default)]
    pub provider: String,
    /// The login of each of its sessions, the line session's first.
    #[serde(default, deserialize_with = "or_default")]
    pub logins: Vec<CrewLogin>,
}

/// The login one session of a crew member runs on. It never holds a key.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct CrewLogin {
    /// Whose conversation the session is for; empty for the line session.
    #[serde(default)]
    pub user: String,
    /// How the login reaches the session: `env_file`, `env_command`, `key`
    /// or `program`; empty where a file that would say cannot be read.
    #[serde(default)]
    pub way: String,
    /// The address it names; empty where that is not known.
    #[serde(default)]
    pub account: String,
}

/// What `PutCrewSettings` answers: what the member's sessions ran on and
/// what they will. `expect` is the two as the yard wrote them, which a save
/// gives back: the person confirms the whole of the answer, a field this
/// window does not know included.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(try_from = "CrewAnswer")]
pub struct CrewChange {
    pub was: CrewRuns,
    pub is: CrewRuns,
    /// The switch that stands for the change; none for a plan, and where no
    /// session of the member runs.
    pub switch: Option<CrewSwitch>,
    pub expect: Value,
}

#[derive(Deserialize)]
struct CrewAnswer {
    was: Value,
    is: Value,
    #[serde(default)]
    switch: Option<CrewSwitch>,
}

impl TryFrom<CrewAnswer> for CrewChange {
    type Error = serde_json::Error;

    fn try_from(answer: CrewAnswer) -> std::result::Result<Self, Self::Error> {
        Ok(CrewChange {
            was: CrewRuns::deserialize(&answer.was)?,
            is: CrewRuns::deserialize(&answer.is)?,
            switch: answer.switch,
            expect: json!({"was": answer.was, "is": answer.is}),
        })
    }
}

/// The arrivals board as the yard serves it: the rows in arrival order.
/// footplate draws them flat in that order; the platforms list the yard
/// serves beside them is not read.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Arrivals {
    #[serde(default, deserialize_with = "or_default")]
    pub rows: Vec<Arrival>,
}

/// One row of the arrivals board: a bead still travelling, its title,
/// its platform (stage) and line (depot), the expected arrival as the
/// yard prints it, and the remark with its tone. Served ordered and
/// remarked; footplate draws the rows as they come.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Arrival {
    pub bead: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub platform: String,
    /// The depot the bead is worked in, `""` when it has none.
    #[serde(default)]
    pub line: String,
    /// The expected arrival as the yard prints it: the usual range, one
    /// span when both ends agree, `—` where the yard serves none.
    #[serde(default)]
    pub expected: String,
    #[serde(default)]
    pub remark: String,
    /// `red`, `amber` or `none`.
    #[serde(default)]
    pub tone: String,
    /// Who holds the bead, as the yard names them. Empty where no hold
    /// is on, and where the yard kept no holder: absent is unknown.
    #[serde(default)]
    pub held_by: String,
}

/// The flows view as the yard serves it: the depots as lines, each with
/// its travelling total, its flows, each flow its stages in travel order
/// with the open beads on each and its lamp, and its Elsewhere rows; the
/// beads travelling with no line; and the yard-wide travelling total.
/// footplate draws the lines, their flows, stages, beads and lamps as
/// they come, in the served order.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Flows {
    /// The yard's open beads outside the backlog: the depots' totals plus
    /// the unassigned count. Complete, not capped.
    #[serde(default)]
    pub travelling: usize,
    #[serde(default, deserialize_with = "or_default")]
    pub depots: Vec<FlowDepot>,
    /// The open beads outside the backlog with no depot, the newest
    /// change first, each row shaped as a flow bead.
    #[serde(default, deserialize_with = "or_default")]
    pub unassigned: Vec<FlowBead>,
}

/// One depot as the flows view shows it: its flows, and the open beads
/// in no stage of them. Every depot stands here, travelling or not.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FlowDepot {
    pub name: String,
    /// `git` or `dir`, as the depot is.
    #[serde(default)]
    pub kind: String,
    /// The depot's open beads outside the backlog.
    #[serde(default)]
    pub travelling: usize,
    #[serde(default, deserialize_with = "or_default")]
    pub flows: Vec<Flow>,
    /// The depot's open beads in no stage of the flows above, the newest
    /// change first, as on /flows.
    #[serde(default, deserialize_with = "or_default")]
    pub elsewhere: Vec<FlowBead>,
    /// Why the depot's flows could not be read; its beads are then all
    /// in Elsewhere. Absent when they read.
    #[serde(default)]
    pub error: String,
}

/// One flow of a depot: the depot's own (an empty type) or a bead
/// type's, with its stages in travel order and what landed under its
/// landed station in the trailing 24 hours.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Flow {
    pub name: String,
    /// The bead type it governs, `""` for the depot's own.
    #[serde(default, rename = "type")]
    pub flow_type: String,
    /// Where the flow comes from, as `yardr flow show` says it: `store`,
    /// `repo@<sha>`, `repo (directory)`.
    #[serde(default)]
    pub source: String,
    #[serde(default, deserialize_with = "or_default")]
    pub stages: Vec<FlowStage>,
    /// The beads that entered merged in the trailing 24 hours, newest
    /// first, at most 30, as on /flows. Absent from a yard too old to
    /// serve them.
    #[serde(default, deserialize_with = "or_default")]
    pub landings: Vec<FlowLanding>,
}

/// One bead that landed under a flow's landed station: its id, its
/// title as it stands now, and when it entered merged.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FlowLanding {
    pub bead: String,
    #[serde(default)]
    pub title: String,
    /// When the bead entered merged, as an RFC 3339 time.
    #[serde(default)]
    pub landed_at: String,
}

/// One stage of a flow and the open beads in it, with the stage's wait
/// light, whether entering it closes the bead, its routed group's seats
/// and, where the group is a siding, its fold.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FlowStage {
    pub stage: String,
    /// The group a bead of the flow's type would be routed to in this
    /// stage, `""` when no route matches.
    #[serde(default)]
    pub group: String,
    /// The group is a manual one.
    #[serde(default)]
    pub human: bool,
    /// `fault` where a held, blocked or stranded bead stands here,
    /// `turn` where only a person's turn does, `none` otherwise.
    #[serde(default)]
    pub lamp: String,
    /// The stage closes the bead entering it.
    #[serde(default)]
    pub terminal: bool,
    /// The routed group's seat limit, `0` pausing the group. Absent
    /// where no route matches, so a reader can tell unrouted from
    /// paused.
    #[serde(default)]
    pub limit: Option<usize>,
    /// How many of the routed group's seats live sessions hold across
    /// the whole yard, the same number on every stage routed to the
    /// group. Absent where no route matches.
    #[serde(default)]
    pub taken: Option<usize>,
    /// How many waiting beads fill one fold, set where the stage's group
    /// is a siding. Absent on every other stage, and from a yard too old
    /// to say it.
    #[serde(default)]
    pub fold: Option<usize>,
    #[serde(default, deserialize_with = "or_default")]
    pub beads: Vec<FlowBead>,
}

/// One bead of the flows view: the bead with its Arrivals row, so the
/// board and the flows can never disagree about it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FlowBead {
    pub bead: String,
    /// The bead's own type, independent of the flow's routing filters.
    #[serde(default, rename = "type")]
    pub bead_type: String,
    #[serde(default)]
    pub title: String,
    /// The expected arrival as the yard prints it: the usual range, one
    /// span when both ends agree, `—` where the yard serves none.
    #[serde(default)]
    pub expected: String,
    #[serde(default)]
    pub remark: String,
    /// `red` for a hold and a stall, `amber` for a block, a wait and a
    /// late mark, `none` with no remark.
    #[serde(default)]
    pub tone: String,
    /// Who holds the bead, as the yard names them. Empty where no hold
    /// is on, and where the yard kept no holder: absent is unknown.
    #[serde(default)]
    pub held_by: String,
    /// An agent's or a command's session claimed it; a manual group's
    /// claim is a person's turn and no work.
    #[serde(default)]
    pub working: bool,
    /// Who works it, as `yardr session list` shows the claiming
    /// session. Absent where no session claimed it, and on a manual
    /// group's claim.
    #[serde(default)]
    pub worker: String,
    /// The group whose session works the bead, as `yardr session list`
    /// shows it. Absent where `worker` is.
    #[serde(default)]
    pub group: String,
    /// The harness kind the session started with (`claude`, `muse`,
    /// ...). Absent where the session has none: a group whose runner
    /// is not herdr, or a session from before the yard recorded it.
    #[serde(default)]
    pub kind: String,
    /// The model the session started with, as served. Absent where
    /// its group's config named none, and the harness's own was used.
    #[serde(default)]
    pub model: String,
    /// When the bead entered its stage, as an RFC 3339 time. Absent
    /// where the stay has no clock, whether or not a session claimed it.
    #[serde(default)]
    pub entered_stage_at: String,
}

/// What `Line` answers: one depot's line whole — every flow that
/// governs the depot, its stages in the flow's order with who serves
/// each, its stage file, and the prompts of its groups and of the crew.
/// The operator's to read: a `cmd` and a prompt are told to a device of
/// the operator alone. No env file path stands anywhere in it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Line {
    pub depot: String,
    /// `git` or `dir`, as the depot is.
    #[serde(default)]
    pub kind: String,
    #[serde(default, deserialize_with = "or_default")]
    pub flows: Vec<LineFlow>,
    #[serde(default, deserialize_with = "or_default")]
    pub crew: Vec<LineCrew>,
}

/// One flow of a depot's line: the depot's own (an empty type) or a
/// bead type's, with where it comes from and any beads stranded outside
/// its stages.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineFlow {
    pub name: String,
    /// The bead type it governs, `""` for the depot's own.
    #[serde(default, rename = "type")]
    pub flow_type: String,
    /// `repo@<commit>`, `repo (directory)`, `pack <name>` or `store`.
    #[serde(default)]
    pub source: String,
    /// What a save of the flow names as the flow it was read as
    /// (`PutDepotFlow`'s `read`), to be compared and never taken apart: it
    /// moves with the flow, with the depot's pointers and with the
    /// repository's flows. Empty from a yard that saves no flow.
    #[serde(default)]
    pub digest: String,
    /// Every depot and bead type that follows the flow, this one among them:
    /// a save of it changes them all. Empty from a yard from before the
    /// field.
    #[serde(default, deserialize_with = "or_default")]
    pub governs: Vec<FlowPlace>,
    /// The directory a dir depot's directory flow was read from;
    /// empty on any other flow.
    #[serde(default)]
    pub directory: String,
    /// The file of the depot's repository this store flow stands in front
    /// of, whether or not anything differs: how a copy of the repository's
    /// flows reads after the window that made it is gone. Absent on a
    /// repository flow, on a store flow that stands in front of no file, and
    /// on a yard from before the field (yardr-449y).
    #[serde(default)]
    pub shadows: Option<LineShadow>,
    /// The yard's flow reads other than the files it stands in front of, as
    /// both stand now: its stages, moves and roles, the text of one of its
    /// stages, or, for the depot's own, a bead type's file there that the
    /// yard does not follow. Absent, and false, where they are the same.
    #[serde(default)]
    pub differs_from_repo: bool,
    /// Beads stranded in this flow at stages it no longer has.
    #[serde(default, deserialize_with = "or_default")]
    pub warnings: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub stages: Vec<LineStage>,
}

/// One place a flow governs: a depot's own beads, or with a `type` its beads
/// of that type.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FlowPlace {
    pub depot: String,
    #[serde(default, rename = "type", deserialize_with = "or_default")]
    pub bead_type: String,
}

/// What a flow says of a stage beside its moves: the role that works it, and
/// how many of its beads run at once and at what pace. A save of a flow
/// carries the record of every stage, and one left out of it is removed: so
/// what a later yard adds to a record is kept in `more` and goes back as it
/// came.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StageRole {
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub role: String,
    /// How many of the stage's beads run at once; none where it sets no
    /// number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u64>,
    /// `off` where the stage waives its seats' conditions; empty where it
    /// says nothing, which holds the stage to them.
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub pace: String,
    /// What is said otherwise for some beads, in order, as the yard wrote it.
    #[serde(
        default,
        rename = "for",
        deserialize_with = "or_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub entries: Vec<RoleEntry>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

/// One `for` entry of a stage's record: which beads it is of, and the role
/// and pace it sets for them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoleEntry {
    pub when: String,
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub role: String,
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "String::is_empty"
    )]
    pub pace: String,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

/// What one save of a line sends in `PutDepotFlow`: the place it is of, the
/// flow whole where its moves, stages or roles change, and the stage texts
/// that change with it. Neither of the two is the call that goes back: with no
/// type every flow of the depot that has a file in its repository follows that
/// file again, and with one its beads follow the depot's own flow.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowSave {
    pub depot: String,
    /// The bead type whose flow it is; empty for the depot's own.
    pub bead_type: String,
    /// The digest of the flow as the `Line` gave it, or `none`.
    pub read: String,
    /// The flow in the JSON the yard reads; none where the texts alone are
    /// saved.
    pub flow: Option<Value>,
    pub files: Vec<FlowText>,
}

/// One stage text of a [`FlowSave`], whole, with the digest it was read at:
/// `none` where the stage had no text, empty from a yard that named none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowText {
    pub stage: String,
    pub text: String,
    pub read: String,
}

/// The repository file a store flow stands in front of, as the yard reads
/// it now and keeps it nowhere: which file, the source the repository is
/// read at, and the command that points the depot back at it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineShadow {
    /// The file as the depot's repository names it, `.yardr/flows/default.flow`.
    #[serde(default)]
    pub file: String,
    /// `repo@<commit>` or `repo (directory)`, as a repository flow's `source`
    /// says it; it moves with the base.
    #[serde(default)]
    pub source: String,
    /// The yard's own command for going back, which footplate runs nowhere.
    #[serde(default)]
    pub back: String,
}

/// One stage of a line flow: where a bead in it may move, who serves
/// it, and its stage file where it has one.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineStage {
    pub stage: String,
    #[serde(default, deserialize_with = "or_default")]
    pub next: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub outcomes: Vec<LineOutcome>,
    /// Entering the stage closes the bead.
    #[serde(default)]
    pub terminal: bool,
    /// The stage's representative route, whole; absent where no
    /// route serves the stage, which `warnings` then says.
    #[serde(default)]
    pub route: Option<LineRoute>,
    #[serde(default, deserialize_with = "or_default")]
    pub other_routes: Vec<LineOther>,
    /// The open beads in the stage that this flow governs.
    #[serde(default)]
    pub open: usize,
    #[serde(default, deserialize_with = "or_default")]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub stage_file: Option<LineStageFile>,
    /// The stage's file, or its lack of one, reads other than the
    /// repository's.
    #[serde(default)]
    pub differs_from_repo: bool,
    /// What the flow says of who works the stage; absent where it says
    /// nothing.
    #[serde(default)]
    pub role: Option<StageRole>,
    /// The depot's own number for the stage, which is in force before the
    /// flow's; absent where it has none.
    #[serde(default)]
    pub depot_max: Option<u64>,
    /// The depot's own pace for it, likewise.
    #[serde(default, deserialize_with = "or_default")]
    pub depot_pace: String,
}

/// How work in a stage can end, as the flow offers it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineOutcome {
    pub name: String,
    pub to: String,
    /// How many rounds back to `to` this outcome allows; absent
    /// where there is no limit.
    #[serde(default)]
    pub max: Option<u64>,
    /// The stage it sends the bead to once `max` rounds are used;
    /// empty where there is no limit.
    #[serde(default, rename = "then")]
    pub then_stage: String,
}

/// A stage's representative route, whole: the route a probe bead of
/// the depot, of the flow's type at the default priority with no
/// labels reading as the operator's, would take.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineRoute {
    pub id: String,
    /// `this depot's own` or `yard-wide`, as the yard words it.
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub filters: LineFilters,
    #[serde(default, deserialize_with = "or_default")]
    pub chain: Vec<LineGroup>,
    /// The first group's seat limit, `0` pausing the group; absent
    /// where the first group is not in the yard's groups.
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Every filter a route sets, each shown as unset where it is unset:
/// an empty type takes any, empty labels none in particular, an
/// empty priority any, and an empty originator the operator's alone.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineFilters {
    #[serde(default, rename = "type")]
    pub filter_type: String,
    #[serde(default, deserialize_with = "or_default")]
    pub labels: Vec<String>,
    #[serde(default)]
    pub priority: String,
    /// `""` takes the operator's alone, `any` every originator's.
    #[serde(default)]
    pub originator: String,
}

/// One group of a route's chain, in order, with its quota condition
/// where it carries one and what its runner is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineGroup {
    pub name: String,
    /// The quota condition for this group; empty where it always holds.
    #[serde(default, rename = "when")]
    pub when: String,
    /// `herdr`, `exec`, `manual` or `peer`.
    #[serde(default)]
    pub runner: String,
    /// An exec group's command, whole; empty on any other runner.
    #[serde(default)]
    pub cmd: String,
    /// A herdr group's kind; empty on any other runner.
    #[serde(default, rename = "kind")]
    pub kind: String,
    #[serde(default)]
    pub model: String,
    /// The linked yard for a peer group; empty on any other runner.
    #[serde(default)]
    pub yard: String,
    #[serde(default, deserialize_with = "or_default")]
    pub members: Vec<String>,
    #[serde(default)]
    pub prompt: Option<LinePrompt>,
}

/// Every other effective route serving a stage, behind its
/// representative: its id, scope and filters, and its chain's first group.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineOther {
    pub id: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub filters: LineFilters,
    pub group: String,
}

/// A prompt as the line read names it: the path the config names,
/// where the text was found, the text whole, and whether a card can
/// carry it. One that cannot be read names the paths tried and fails
/// nothing else.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LinePrompt {
    pub path: String,
    /// `depot`, `home`, `pack <name>` or `file`; empty where not found.
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub found: String,
    /// The depot base commit the prompt was read at; empty elsewhere.
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub digest: String,
    #[serde(default)]
    pub carriable: bool,
    /// Why a card cannot carry it; empty where it can.
    #[serde(default)]
    pub why: String,
    #[serde(default, deserialize_with = "or_default")]
    pub tried: Vec<String>,
    #[serde(default)]
    pub error: String,
    /// What `PutPrompt` answers beside the prompt as it now stands: the file
    /// that holds the text the save replaced, which stays on disk, so that
    /// one more save of the old text puts it back. Empty on a read, and
    /// where the save replaced none.
    #[serde(default)]
    pub prior_path: String,
    /// The SHA-256 of that text; empty as `prior_path` is.
    #[serde(default)]
    pub prior_digest: String,
}

/// A stage's file: its path as `flow show` names it, and its text whole,
/// with the digest the yard holds it under, the text it stood as before
/// its last save where the yard kept one, and what the yard found wrong
/// with it.
/// Every field past the text is absent from a yard from before stage
/// files were edited, and reads as empty there.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineStageFile {
    pub path: String,
    #[serde(default)]
    pub text: String,
    /// The text's sha256 as 64 lowercase hex digits: what a save names as
    /// the file it was written over (`FlowText::read`).
    #[serde(default)]
    pub digest: String,
    /// The digest of the text the file stood as before its last save;
    /// empty where the yard kept none, as for a file never replaced.
    #[serde(default)]
    pub prior_digest: String,
    /// That text whole: what Restore prior text puts back.
    #[serde(default)]
    pub prior_text: String,
    /// `<path>: <why>` where the file's `## Ask` is broken. The yard saves
    /// such a file all the same, and says so on every read until it is
    /// fixed; empty where nothing is wrong.
    #[serde(default)]
    pub warning: String,
}

/// One stage `ReadyStages` answers: a reusable, non-terminal stage of a
/// line this yard knows, which Build's "+" offers under its line's name
/// as a ready stage of its type. The operator's to read, since it carries
/// the stage file and the line's group's prompt whole.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ReadyStage {
    /// The line's name.
    pub line: String,
    /// Where the line was read from, as `yardr line list` prints it.
    #[serde(default)]
    pub source: String,
    pub flow: String,
    /// The bead type of a typed flow, empty for a depot's own.
    #[serde(default)]
    pub flow_type: String,
    pub stage: String,
    /// `ai`, `human`, `script` or `peer`.
    #[serde(default, rename = "type")]
    pub stage_type: String,
    #[serde(default, deserialize_with = "or_default")]
    pub outcomes: Vec<String>,
    /// The stage's ask, its template: what whoever works a bead in it is
    /// shown. Empty where the stage has none. Never the group's prompt.
    #[serde(default)]
    pub stage_file: String,
    /// The line's group for the stage; absent where it names none.
    #[serde(default)]
    pub group: Option<ReadyGroup>,
    /// Why the line's source could not be read; such a record lists no
    /// stages.
    #[serde(default)]
    pub error: String,
}

/// The line's group of a ready stage, as a `group add` card would carry it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ReadyGroup {
    pub name: String,
    /// `herdr`, `manual`, `exec` or `peer`.
    #[serde(default)]
    pub runner: String,
    #[serde(default)]
    pub kind: String,
    /// The group's role text: another text than the stage file.
    #[serde(default)]
    pub prompt: String,
    /// Why the prompt could not be read; empty where it could, or none is
    /// named.
    #[serde(default)]
    pub prompt_error: String,
    /// An exec group's command; empty on any other runner.
    #[serde(default)]
    pub cmd: String,
    /// Whether a run ask's `group add` card can carry the group.
    #[serde(default)]
    pub card: bool,
}

/// A flow or stage file of a depot's repository as `DepotFile` reads it at
/// the tip of the depot's base: the text as the repository has it, with
/// `{{operator}}` where the `Line` read fills in a name, and the commit it
/// was read at, which a save is held to. A file that is not there is
/// `found` false and no error.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DepotFile {
    pub path: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub found: bool,
    pub commit: String,
}

/// What `DepotFile` answers to a save: the commit it made, on which base,
/// and the remote it was pushed to.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DepotFileSaved {
    pub commit: String,
    pub base: String,
    /// Empty where the depot's landings push nowhere: the commit is the
    /// yard's alone.
    #[serde(default)]
    pub pushed_to: String,
    /// The remote has the commit and the yard's own base is not at it yet;
    /// `warning` then says why.
    #[serde(default)]
    pub behind: bool,
    #[serde(default)]
    pub warning: String,
}

/// One crew member of the line, with its prompt where its config
/// names one; a member with none carries its name alone.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineCrew {
    pub name: String,
    #[serde(default)]
    pub prompt: Option<LinePrompt>,
}

/// One source's grant to one holder: what of it they may call, and as
/// whom, with when, by whom and on which card each call was given. What
/// `yardr source grants` prints, and footplate's grants view lists. A
/// holder's plain grant and its grant as a user are two records.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SourceGrant {
    pub source: String,
    /// The group that holds it, each session it starts; absent for a crew
    /// member's.
    #[serde(default)]
    pub group: String,
    /// The crew member that holds it; absent for a group's.
    #[serde(default)]
    pub crew: String,
    /// The user whose credential a call under it is made with; absent for
    /// a plain grant.
    #[serde(default, rename = "as")]
    pub as_user: String,
    /// `read` and the names of calls granted, sorted.
    #[serde(default, deserialize_with = "or_default")]
    pub calls: Vec<String>,
    /// When the record last gained a call: the record's, for no call in
    /// particular.
    #[serde(default)]
    pub at: String,
    /// Who gave the last call added to the record; the record's, for no
    /// call in particular.
    #[serde(default)]
    pub by: String,
    /// Each entry of `calls` to its own grant, keyed by the entry; a call
    /// with no key was granted before its history was kept, and a record
    /// with none has no `given`.
    #[serde(default, deserialize_with = "or_default")]
    pub given: HashMap<String, GrantGiven>,
    /// Each entry of `calls` to its kind, `read` or `update`, as the yard
    /// reads it from the source's declaration, keyed by the entry as `given`
    /// is. A call with no key has no kind served: its source is gone or
    /// unreadable, or no longer declares it. So has every call of a yard
    /// from before it served kinds. Absent is unknown, and the window takes
    /// it for an update (`model::grant_is_update`).
    #[serde(default, deserialize_with = "or_default")]
    pub kinds: HashMap<String, String>,
}

/// One device of a teammate's row: its name and when its token was
/// last resolved. Where it was resolved from is no device's business,
/// so it is not told.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct TeammateDevice {
    pub name: String,
    /// When its token was last resolved, as an RFC 3339 time; absent
    /// on a device never used.
    #[serde(default)]
    pub last_used: String,
}

/// One row of the yard's teammates: one address of the standing
/// `web_jwt_users` mapping with its yard user and devices. A row with
/// devices is paired; a row without is waiting. Whether anyone signed
/// in over the edge's web door is not told: nothing at the yard
/// records it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Teammate {
    /// The teammate's yard user name.
    pub name: String,
    /// Their role: `operator` or `member`.
    #[serde(default)]
    pub role: String,
    /// The mapped address they sign in with at the edge.
    #[serde(default)]
    pub email: String,
    /// Who invited them.
    #[serde(default)]
    pub invited_by: String,
    /// When they were invited, as an RFC 3339 time.
    #[serde(default)]
    pub invited_at: String,
    /// Their devices, by name; empty while none is paired.
    #[serde(default, deserialize_with = "or_default")]
    pub devices: Vec<TeammateDevice>,
    /// Where the person stands at the edge, the yard's word: `invited`,
    /// `accepted`, `paired` or `unknown`. A yard from before the edge's
    /// read sends none, which reads as `unknown`.
    #[serde(default)]
    pub state: String,
    /// When the edge last mailed them, as an RFC 3339 time; absent where
    /// the yard does not know of one.
    #[serde(default)]
    pub mailed: String,
    /// The words the yard gives for the state, which the row draws as they
    /// stand; a yard from before them sends none.
    #[serde(default)]
    pub says: String,
}

/// A file a crew member's session reads at prime, as it reads it: where
/// it stands and what it holds. A role is trimmed, with its first-run
/// section folded where the yard's setup is done; a rules file is whole.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PrimeFile {
    pub path: String,
    #[serde(default)]
    pub text: String,
}

/// What a prime says about the operator. The style, the answer it stands
/// for and what it asks of an agent come together and are empty where
/// only the note is set; the note is empty where only the style is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PrimeOperator {
    /// The operator, as the yard's `operator` setting names them.
    pub name: String,
    /// `guide`, `show`, `work` or `report`.
    #[serde(default)]
    pub style: String,
    /// The answer the style stands for, as the onboarding words it.
    #[serde(default)]
    pub label: String,
    /// What the style asks of an agent, as the prime tells it.
    #[serde(default)]
    pub tells: String,
    /// The one line the operator asked agents to know about them.
    #[serde(default)]
    pub note: String,
}

/// The title of one memory a prime lists, never its body: what a memory
/// keeps stays in the yard.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PrimeMemory {
    /// The id `Bead` reads the memory whole by; this window does not.
    pub id: String,
    pub title: String,
    /// `all`, or `crew:<name>` for the member's own.
    #[serde(default)]
    pub scope: String,
    /// When it retires itself, as an RFC 3339 time; absent for one that
    /// never does.
    #[serde(default)]
    pub expires: String,
    /// When it was last written, as an RFC 3339 time: the order of the
    /// list, newest first.
    #[serde(default)]
    pub updated_at: String,
}

/// One depot's standing rules for agents: the `AGENTS.md` and then the
/// `CLAUDE.md` at the root of its checkout, where they stand. Empty for a
/// depot with none, and for one whose checkout is gone.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PrimeDepot {
    pub name: String,
    #[serde(default, deserialize_with = "or_default")]
    pub rules: Vec<PrimeFile>,
}

/// What a crew member's session reads at prime that the operator and the
/// yard set, as `Prime` answers it: the role file, what the prime says of
/// the operator, the titles of the memories it lists and each depot's
/// rules. The member's own session state (handoff, inbox, timers, asks)
/// is a prime's rest and is not here.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PrimeInputs {
    /// Absent where the member's config names no prompt.
    #[serde(default)]
    pub role: Option<PrimeFile>,
    /// Absent on a yard with neither the operator's style nor their note.
    #[serde(default)]
    pub operator: Option<PrimeOperator>,
    /// The most recently written memories the prime lists, newest first.
    #[serde(default, deserialize_with = "or_default")]
    pub memories: Vec<PrimeMemory>,
    /// How many more memories the member has than the prime lists.
    #[serde(default)]
    pub memories_omitted: usize,
    /// Every depot of the yard, by name.
    #[serde(default, deserialize_with = "or_default")]
    pub depots: Vec<PrimeDepot>,
}

/// What `Providers` answers: the yard's harness kinds in its own order,
/// one row each, with who runs the kind and the models its installed agent
/// lists, and the maker of each provider word. The operator's to read, since
/// the yard runs each kind's agent in use to list them, which takes up to 20
/// seconds: the window asks once when it becomes the operator's, once when
/// the yard is read whole and once each time its pane opens, and never on an
/// event.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Providers {
    #[serde(default, deserialize_with = "or_default")]
    pub kinds: Vec<ProviderKind>,
    /// The maker of each provider word a group or crew member burns, for the
    /// pane to show a provider by. A yard from before it sends none, and a
    /// word it has no maker for has no entry.
    #[serde(default, deserialize_with = "or_default")]
    pub providers: Vec<ProviderName>,
    /// The yard's accounts, each with who runs on it: an empty list where it
    /// has none, and none from a yard from before it told them (yardr 0.28 and
    /// older).
    #[serde(default)]
    pub accounts: Option<Vec<Account>>,
}

impl Providers {
    /// The accounts the yard tells of, none from a yard from before them.
    pub fn accounts(&self) -> &[Account] {
        self.accounts.as_deref().unwrap_or_default()
    }
}

/// One sign-in of one harness at a provider, as the yard works it out at each
/// call. No key is in it and no path.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Account {
    /// Who is paid, in the yard's word (`claude`); empty where nothing says.
    pub provider: String,
    /// The same as a person reads it (`Anthropic`).
    pub label: String,
    /// The harness kind.
    pub kind: String,
    /// The login, in the word `ProviderStatus` has for it.
    pub login: String,
    /// What to call it: its address, `your key`, `env file of nightshift`,
    /// or `not known` where the login cannot be told.
    pub name: String,
    /// Why the login cannot be told; else empty.
    pub unknown: String,
    /// How the login reaches a session: `env_file`, `env_command`, `key` or
    /// `program`; empty for a file that cannot be read.
    pub way: String,
    /// `login` or `key`; empty where the yard cannot tell.
    pub by: String,
    /// Whose login it is: the operator for the machine's.
    pub user: String,
    pub address: String,
    /// `yes`, `lost`, or empty where the yard cannot tell.
    pub signed_in: String,
    /// When the login was lost; empty where it is not.
    #[serde(deserialize_with = "or_default")]
    pub lost_at: String,
    /// The sources that say its limits.
    #[serde(deserialize_with = "or_default")]
    pub sources: Vec<String>,
    /// The groups that start agents on it, paused ones too.
    #[serde(deserialize_with = "or_default")]
    pub groups: Vec<String>,
    /// The crew members with a session on it: one whose sessions run on
    /// several logins stands in each.
    #[serde(deserialize_with = "or_default")]
    pub crew: Vec<String>,
    /// Those of `crew` whose main session runs on it. None from a yard that
    /// tells its accounts and not this.
    pub crew_main: Option<Vec<String>>,
}

/// A provider word as the yard's sources use it (`claude`, `codex`), and the
/// maker the pane shows for it (`Anthropic`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ProviderName {
    pub name: String,
    #[serde(default)]
    pub label: String,
}

/// One harness kind of the yard: who makes it, which groups and crew
/// members run it, and the models its agent lists.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ProviderKind {
    /// The harness kind (`claude`, `codex`, ...), as a group or a crew
    /// member names it.
    pub kind: String,
    /// The harness's own display name (`Claude Code`).
    #[serde(default)]
    pub label: String,
    /// Who makes the harness (`Anthropic`). Empty where the yard names none:
    /// a harness that brings others' models, as opencode does. A yardr from
    /// before yardr-fcqg (0.28 and older) says `provider`: the alias is spent
    /// once no such yard is followed.
    #[serde(default, alias = "provider")]
    pub maker: String,
    /// The name people know the harness by (`ChatGPT` for Codex), as its
    /// file says; empty where it names none, and from a yard from before it.
    #[serde(default, deserialize_with = "or_default")]
    pub known_as: String,
    /// A herdr group or a crew member runs this kind.
    #[serde(default)]
    pub in_use: bool,
    /// The harness is installed on the yard's machine. None from a yard
    /// from before this field was sent, which offers no step.
    #[serde(default)]
    pub installed: Option<bool>,
    /// The yard has a pinned file to install the harness from on this
    /// machine.
    #[serde(default)]
    pub fetch: bool,
    /// The ways the harness signs in, in the yard's words
    /// (`ChatGPT`, `API key`); none where the yard knows of none.
    #[serde(default, deserialize_with = "or_default")]
    pub ways: Vec<String>,
    /// How the harness is signed in on the yard's machine (`key`, or a
    /// way's words); empty where it is not, and from an older yard.
    #[serde(default)]
    pub signed_in: String,
    #[serde(default, deserialize_with = "or_default")]
    pub groups: Vec<ProviderUse>,
    #[serde(default, deserialize_with = "or_default")]
    pub crew: Vec<ProviderUse>,
    /// The last models the installed agent listed. Empty while the kind
    /// is not in use or has never listed them. A yard of an earlier build
    /// sends `null` for a kind in use whose agent could not, and that reads
    /// as empty too.
    #[serde(default, deserialize_with = "or_default")]
    pub models: Vec<String>,
    /// Why `models` is empty, in the yard's words: `not in use`,
    /// `no model lister`, or what the agent's own listing said. Empty
    /// where the models were listed.
    #[serde(default)]
    pub models_unknown: String,
    /// Why the yard kept an earlier list. Empty for a fresh list, a kind
    /// with no list and a yard from before it kept lists.
    #[serde(default)]
    pub models_earlier: String,
    /// The reasoning efforts the kind takes, lowest first; empty for a kind
    /// that takes none. None from a yard from before it was sent, which is
    /// one from before `PutCrewSettings`: the two came together.
    #[serde(default)]
    pub efforts: Option<Vec<String>>,
    /// The permission presets of the kind, in the order a menu shows them.
    #[serde(default, deserialize_with = "or_default")]
    pub presets: Vec<ProviderPreset>,
    /// The models the kind's harness file offers, in use or not: what a
    /// menu shows where `models` is empty.
    #[serde(default, deserialize_with = "or_default")]
    pub offers: Vec<String>,
    /// The lists of its models the yard keeps, one for each login that has a
    /// list of its own; empty where none was read yet. None from a yard from
    /// before it kept them, which knows no argument of `Providers` but
    /// `skip_models`, and not that where it is older still.
    #[serde(default)]
    pub lists: Option<Vec<ModelList>>,
}

/// What a harness said it can run for one login, and who would have the
/// list under this harness, whichever they run.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ModelList {
    /// A group or crew member not made yet would have it.
    #[serde(default)]
    pub new: bool,
    #[serde(default, deserialize_with = "or_default")]
    pub groups: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub crew: Vec<String>,
    /// When the rows were read; empty where there are none.
    #[serde(default, deserialize_with = "or_default")]
    pub read_at: String,
    /// Why the last read failed, in the yard's words; else empty. The rows
    /// beside it are those of an earlier read.
    #[serde(default)]
    pub unknown: String,
    #[serde(default, deserialize_with = "or_default")]
    pub rows: Vec<ModelRow>,
}

impl ModelList {
    /// Whether it is the list `place` would have.
    pub fn is_for(&self, place: &ListFor) -> bool {
        match place {
            ListFor::Crew(name) => self.crew.contains(name),
            ListFor::Group(name) => self.groups.contains(name),
            ListFor::New => self.new,
        }
    }
}

/// One model of a list.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ModelRow {
    /// What the `model` setting takes.
    pub id: String,
    /// The name a person reads; empty where the harness gives none.
    #[serde(default)]
    pub label: String,
    /// The efforts this model takes; empty where the harness names none, and
    /// the kind's hold.
    #[serde(default, deserialize_with = "or_default")]
    pub efforts: Vec<String>,
    /// The effort it runs at where none is set; empty where the harness does
    /// not say.
    #[serde(default)]
    pub effort: String,
    /// Who is paid for it, for a harness that reaches several. A yardr
    /// from before yardr-fcqg (0.28 and older) says `subscription`: the alias
    /// is spent once no such yard is followed.
    #[serde(default, alias = "subscription")]
    pub provider: String,
}

impl ModelRow {
    /// What a person reads it by.
    pub fn name(&self) -> &str {
        match self.label.is_empty() {
            true => &self.id,
            false => &self.label,
        }
    }
}

/// Whose list of a harness's models is asked for: a crew member's, a group's,
/// or that of one not made yet. A name and not a login, since the yard works
/// out which login is theirs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ListFor {
    Crew(String),
    Group(String),
    New,
}

/// A permission preset of a harness kind: what a session started with it may
/// do.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ProviderPreset {
    pub label: String,
    #[serde(default)]
    pub description: String,
    /// Such a session never stops to ask. It says nothing more of what the
    /// session may do.
    #[serde(default)]
    pub strong: bool,
}

/// A group or a crew member on a kind, with the model it asks for and the
/// provider it burns.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ProviderUse {
    pub name: String,
    /// Empty where the harness's own default applies.
    #[serde(default)]
    pub model: String,
    /// The provider it burns, as a word of the sources' limits tables
    /// (`claude`): its own `provider` setting, else its kind's mapping.
    /// Empty where nothing says, and from a yard from before it was sent. A
    /// harness may reach several providers, so this is the use's own, not
    /// the kind's.
    #[serde(default)]
    pub provider: String,
    /// A route names the group, so a stage's beads reach it. True from a
    /// yard from before it was sent, and for a crew member, which no route
    /// names.
    #[serde(default = "yes")]
    pub routed: bool,
    /// Which of its settings, `model` or `effort`, its list lacks. Empty
    /// where the yard cannot tell, and from one from before it kept lists.
    #[serde(default, deserialize_with = "or_default")]
    pub unlisted: Vec<String>,
}

/// What a field the yard may leave out reads as where it is true unless
/// the yard says otherwise.
fn yes() -> bool {
    true
}

/// What `ProviderStep` answers: for `install` and `sign_in`, the bead and
/// the seq of the card the yard filed for the step, or the one that stands
/// for it already; for `off`, `on` and `remove`, which act at once, what
/// the yard did (`done`), with no bead and no ask.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ProviderCard {
    #[serde(default)]
    pub bead: String,
    #[serde(default)]
    pub ask: u64,
    #[serde(default)]
    pub done: String,
}

/// What `ProviderStatus` answers: what the yard's store holds of its
/// providers, with nothing run to say it: the usage windows the daemon last
/// told of each provider, which source says the limits of each harness kind,
/// the groups that are paused and the kinds whose sign-in was lost. The
/// operator's to read, and cheap, so the window asks it again on the events
/// that change it, where `Providers` runs the yard's agents and is asked only
/// when the window is read whole or its view opens. A list the yard has
/// nothing to say for is empty.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ProviderStatus {
    /// The latest answer told of each provider under each login, by source,
    /// provider and login; none for a provider the daemon told no answer of.
    #[serde(default, deserialize_with = "or_default")]
    pub limits: Vec<ProviderLimits>,
    /// Every harness kind, in display order, with the source and provider
    /// that say its limits.
    #[serde(default, deserialize_with = "or_default")]
    pub kinds: Vec<LimitsKind>,
    /// Each group that starts agents and has a limit of 0: it claims no bead
    /// until the limit is raised.
    #[serde(default, deserialize_with = "or_default")]
    pub paused: Vec<PausedGroup>,
    /// Each harness kind whose sign-in was lost, by kind.
    #[serde(default, deserialize_with = "or_default")]
    pub signed_out: Vec<SignedOutKind>,
}

/// One provider's answer under one login, as the daemon last told it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ProviderLimits {
    /// The source of the yard that answered.
    #[serde(default)]
    pub source: String,
    /// The provider as the source's file names it: the word a use's
    /// `provider` is, and a [`LimitsKind`]'s.
    #[serde(default)]
    pub provider: String,
    /// Whose login was read: `ambient` for the one the provider reads on the
    /// yard's machine, `env:` and a digest of a group's env file for that
    /// group's.
    #[serde(default)]
    pub login: String,
    /// When the daemon told this answer: when it last changed, which is long
    /// ago for a provider that stays quiet, and not when it was last read.
    #[serde(default)]
    pub at: String,
    /// The plan the provider names; empty where it names none, and for an
    /// answer that failed.
    #[serde(default)]
    pub plan: String,
    /// The provider's usage windows as it reported them; none for an answer
    /// that failed.
    #[serde(default, deserialize_with = "or_default")]
    pub windows: Vec<LimitWindow>,
    /// Why the provider gave no answer, in the words of its failure; empty
    /// for an answer.
    #[serde(default)]
    pub unknown: String,
}

/// One usage window of a provider. A provider says how far it is used as a
/// percent or counts instead, and says when it resets where it knows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LimitWindow {
    /// The provider's name for the window: `5h`, `weekly`.
    #[serde(default)]
    pub label: String,
    /// The one model the window counts for, in the provider's words; empty
    /// for a window every model draws from.
    #[serde(default, deserialize_with = "or_default")]
    pub model: String,
    /// How far the window is used, as a percent; absent where the provider
    /// counts instead.
    #[serde(default)]
    pub used_percent: Option<f64>,
    /// The share of the window that has passed, where the provider says.
    #[serde(default)]
    pub target_percent: Option<f64>,
    /// When the window resets (RFC 3339); empty where the provider does not
    /// say.
    #[serde(default, deserialize_with = "or_default")]
    pub resets_at: String,
    /// How much of the window is used, where the provider counts.
    #[serde(default)]
    pub used: Option<f64>,
    /// How much the window allows, where the provider counts.
    #[serde(default)]
    pub limit: Option<f64>,
}

/// Which source says the limits of a harness kind, by what the yard's
/// sources declare.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LimitsKind {
    pub kind: String,
    /// The source that says the limits of the kind; empty where none does.
    #[serde(default)]
    pub source: String,
    /// The provider that source names for the kind, whose [`ProviderLimits`]
    /// under the login `ambient` are the kind's; empty where no source says.
    #[serde(default)]
    pub provider: String,
    /// Where no source says the limits of the kind, the yard's words that
    /// say so; empty otherwise.
    #[serde(default)]
    pub unknown: String,
}

/// A group that starts agents and has a limit of 0.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PausedGroup {
    pub group: String,
    /// The harness kind its agents are: the group's own, or the yard's
    /// default.
    #[serde(default)]
    pub kind: String,
}

/// A harness kind whose sign-in was lost: its harness stopped at its login
/// screen, and no session of the kind has been seen working since.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SignedOutKind {
    pub kind: String,
    /// When its harness last stopped at its login screen.
    #[serde(default)]
    pub at: String,
    /// The crew member whose session it was; empty for a bead's session.
    #[serde(default)]
    pub crew: String,
    /// The group whose session it was; empty for a crew member's.
    #[serde(default)]
    pub group: String,
}

/// One group of the yard as `Groups` answers it: who works a stage, how, and
/// how many sessions at once. The operator's to read, as `Providers` is, and
/// cheap, since it comes from the yard's store with nothing run: the window
/// asks it where it asks `Providers`, and again on the events that change a
/// group.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Group {
    pub name: String,
    /// How the group works: `herdr` (agents in panes), `exec` (a script),
    /// `manual` (people) or `peer` (another yard).
    #[serde(default)]
    pub runner: String,
    /// The runner's settings, the keys a client reads of them; the rest of
    /// the answer's config is the runner's own and stays unread.
    #[serde(default, deserialize_with = "or_default")]
    pub config: GroupConfig,
    /// How many sessions of the group may run at once; 0 pauses it. A
    /// number the yard may send as it keeps it, so that one odd group does
    /// not fail the whole list.
    #[serde(default)]
    pub limit: i64,
    /// A manual group's members, who may move a bead out of its stages;
    /// none where anyone may.
    #[serde(default, deserialize_with = "or_default")]
    pub members: Vec<String>,
    /// The limit `yardr provider off` paused the group from, which `on`
    /// gives back; none where nothing is remembered.
    #[serde(default)]
    pub paused_limit: Option<i64>,
}

/// What `PutGroupSettings` answers: the group as it stood and as it stands
/// now, so that one more call with the two the other way round undoes it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GroupChange {
    pub was: Group,
    pub is: Group,
}

/// The keys of a group's config that the Agents view reads: each empty where
/// the group names none.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GroupConfig {
    /// A herdr group's harness kind; empty where the yard's default kind
    /// applies.
    #[serde(default, deserialize_with = "or_default")]
    pub kind: String,
    /// A herdr group's model; empty where the harness's own default applies.
    #[serde(default, deserialize_with = "or_default")]
    pub model: String,
    /// How hard a herdr group's agents reason, a level of its kind; empty
    /// where the harness's own applies.
    #[serde(default, deserialize_with = "or_default")]
    pub effort: String,
    /// The file a herdr group's role prompt is read from, as the config
    /// names it.
    #[serde(default, deserialize_with = "or_default")]
    pub prompt: String,
}

/// One route of the yard as `Routes` answers it: which group takes the beads
/// of a stage, and what a bead must be for the route to take it. A route with
/// no depot is a yard default, which serves every depot that has none of its
/// own with the same filters. Asked as `Groups` is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Route {
    pub id: String,
    /// The stage whose beads the route takes; empty where it is a seat's.
    #[serde(default, deserialize_with = "or_default")]
    pub stage: String,
    /// The role whose work the route takes, where it is a seat: such a route
    /// names no stage, and serves each stage whose flow names the role.
    #[serde(default, deserialize_with = "or_default")]
    pub role: String,
    /// The bead type it takes; none takes any.
    #[serde(default, rename = "type")]
    pub bead_type: Option<String>,
    /// The depot whose own route it is; none for a yard default.
    #[serde(default)]
    pub depot: Option<String>,
    /// A label a bead must have; none asks for none.
    #[serde(default)]
    pub label: Option<String>,
    /// The labels a bead must have besides `label`.
    #[serde(default, deserialize_with = "or_default")]
    pub and_labels: Vec<String>,
    /// It takes beads of this priority or more urgent (`1` is P0 and P1);
    /// none takes any.
    #[serde(default)]
    pub bead_priority: Option<i64>,
    /// The user whose beads it takes, or `any` for every user's; none takes
    /// the operator's alone.
    #[serde(default)]
    pub originator: Option<String>,
    /// The first group of the route's chain.
    #[serde(default)]
    pub group: String,
    /// The condition the first group is taken under, as `yardr route add`
    /// takes it after `@`; empty where it always holds.
    #[serde(default, deserialize_with = "or_default")]
    pub when: String,
    /// The groups tried after the first, in order (the yard's `else`).
    #[serde(default, rename = "else", deserialize_with = "or_default")]
    pub otherwise: Vec<RouteLink>,
    /// Why the route is there, in words; it takes no part in matching.
    #[serde(default, deserialize_with = "or_default")]
    pub note: String,
    /// What each link of the chain would do with a bead were the yard to
    /// judge it now, in chain order, up to the link that takes it, the first
    /// it cannot judge, or the `wait`. One entry stands for the link at its
    /// place, not for the group it names, which may stand twice. A yard from
    /// before it sends none.
    #[serde(default, deserialize_with = "or_default")]
    pub now: Vec<LinkNow>,
}

/// What the yard says one link of a route would do now: its group (or
/// [`WAIT`]), its state as the yard words it (`takes`, `held`, `paused`,
/// `used_up`, `unknown`, `waits`), kept as a string so that a state a later
/// yard adds is read too, why where the yard says, and when the window that
/// holds it resets (RFC 3339) where the provider said.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LinkNow {
    #[serde(default, deserialize_with = "or_default")]
    pub group: String,
    #[serde(default, deserialize_with = "or_default")]
    pub state: String,
    #[serde(default, deserialize_with = "or_default")]
    pub why: String,
    #[serde(default, deserialize_with = "or_default")]
    pub resets_at: String,
}

/// One group of a route's chain after the first, under its condition.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct RouteLink {
    /// The group, or [`WAIT`], which ends the chain.
    pub name: String,
    /// The condition the group is taken under, as typed; empty where it
    /// always holds.
    #[serde(default, deserialize_with = "or_default")]
    pub when: String,
}

/// The name that ends a route's chain where a group's would stand: the bead
/// waits.
pub const WAIT: &str = "wait";

impl Route {
    /// Whether the route is a yard default: it names no depot.
    pub fn is_default(&self) -> bool {
        self.depot.as_deref().is_none_or(str::is_empty)
    }

    /// The route's chain in the order the yard tries it: the first group and
    /// each of the others, each with its condition as typed.
    pub fn links(&self) -> impl Iterator<Item = (&str, &str)> {
        std::iter::once((self.group.as_str(), self.when.as_str())).chain(
            self.otherwise
                .iter()
                .map(|link| (link.name.as_str(), link.when.as_str())),
        )
    }
}

impl Route {
    /// The route's chain as `PutRoute` holds a `set` or an `rm` to it
    /// (`expect`), and as a `set` writes it (`edit`, with `group` an object
    /// of its own): its first group and condition, the groups after it and
    /// its note, a part the route has none of left out.
    pub fn chain_body(&self) -> Value {
        let mut chain = json!({ "group": self.group });
        if !self.when.is_empty() {
            chain["when"] = json!(self.when);
        }
        if !self.otherwise.is_empty() {
            chain["else"] = links_body(&self.otherwise);
        }
        if !self.note.is_empty() {
            chain["note"] = json!(self.note);
        }
        chain
    }

    /// The route as `PutRoute` adds it: its stage, the filters it takes and
    /// its chain, as `Routes` reads them; no id, which the yard gives, and
    /// no depot, since a depot's own route is chosen by the context
    /// drawer's Served-by picker.
    pub fn add_body(&self) -> Value {
        let mut route = self.chain_body();
        route["stage"] = json!(self.stage);
        if let Some(bead_type) = self.bead_type.as_ref().filter(|t| !t.is_empty()) {
            route["type"] = json!(bead_type);
        }
        if let Some(label) = self.label.as_ref().filter(|l| !l.is_empty()) {
            route["label"] = json!(label);
        }
        if !self.and_labels.is_empty() {
            route["and_labels"] = json!(self.and_labels);
        }
        if let Some(priority) = self.bead_priority {
            route["bead_priority"] = json!(priority);
        }
        if let Some(originator) = self.originator.as_ref().filter(|o| !o.is_empty()) {
            route["originator"] = json!(originator);
        }
        route
    }
}

/// A chain's links after the first as `PutRoute` takes them: each its name,
/// and its condition where it has one.
pub fn links_body(links: &[RouteLink]) -> Value {
    Value::Array(
        links
            .iter()
            .map(|link| match link.when.is_empty() {
                true => json!({ "name": link.name }),
                false => json!({ "name": link.name, "when": link.when }),
            })
            .collect(),
    )
}

/// Which change `PutRoute` makes to a yard-default route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteOp {
    /// Changes a route's chain: its groups, their conditions, its note.
    Set,
    /// Makes a route, which the yard gives an id.
    Add,
    /// Removes a route.
    Rm,
}

impl RouteOp {
    /// The op as the yard names it.
    pub fn word(self) -> &'static str {
        match self {
            RouteOp::Set => "set",
            RouteOp::Add => "add",
            RouteOp::Rm => "rm",
        }
    }
}

/// What `PutRoute` answers: the route as it stood and as it stands now (an
/// empty route, its id empty, before an `add` and after an `rm`), so that
/// one more call undoes it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct RouteChange {
    pub was: Route,
    pub is: Route,
}

/// What `UninviteTeammate` filed: the run ask's new bead and the ask's
/// seq on it. Approval, the edge-first removal and the retry are the
/// card's built path.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Uninvited {
    pub bead: String,
    #[serde(default)]
    pub ask: u64,
}

/// What `InviteTeammate` answered: a filing's new bead and the ask's seq
/// on it, or a preview's sentences, the card's own, in `does`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Invited {
    #[serde(default)]
    pub bead: String,
    #[serde(default)]
    pub ask: u64,
    #[serde(default, deserialize_with = "or_default")]
    pub does: Vec<String>,
}

/// The invite a person fills in: the user it makes, the address they
/// sign in with at the edge, `member` or `operator`, and whether a member
/// may write to the crew on the operator's subscription.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Invite {
    pub name: String,
    pub email: String,
    pub role: String,
    pub crew_talk: bool,
}

/// The yard's open device pairing: the device, the code as it was shown
/// when it opened, when it runs out, and the QR string a phone scans in
/// place of typing. An opening answers it with no QR string, which a read
/// of the state fills in; the state answers it whole. An empty QR string
/// is a yard connected to no edge, whose code is typed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DevicePairing {
    /// The user the pairing is for.
    #[serde(default)]
    pub user: String,
    /// The device's name.
    #[serde(default)]
    pub device: String,
    /// The code the device calls with, as `yardr user device pair` shows it.
    #[serde(default)]
    pub code: String,
    /// When the code runs out, as an RFC 3339 time.
    #[serde(default)]
    pub expires: String,
    /// What a QR code of the pairing holds: `<address>#<code>#<yard>`.
    /// None where no state was read yet; empty while the yard is
    /// connected to no edge.
    #[serde(default)]
    pub qr: Option<String>,
}

/// When one call of a grant was given and by whom, and the card it was
/// approved on where it was: the bead, the ask and who asked it. Asker is
/// empty where the ask's note is gone; it is never guessed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GrantGiven {
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub by: String,
    /// The bead of the card it was approved on; absent for a grant given
    /// at a terminal.
    #[serde(default)]
    pub bead: String,
    /// The ask it was approved on; absent for a grant at a terminal.
    #[serde(default)]
    pub ask: u64,
    /// Who asked it; absent for a grant at a terminal, and where the ask's
    /// note is gone.
    #[serde(default)]
    pub asker: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Peer {
    pub name: String,
    #[serde(default, deserialize_with = "or_default")]
    pub send: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub receive: Vec<String>,
    /// The names of the peer's yard the link trusts as a user of this one,
    /// each with that user: mail from `<name>@<peer>` is the user speaking.
    #[serde(default, deserialize_with = "or_default")]
    pub trust: HashMap<String, String>,
    /// What the peer last said of itself; a yard that has not said exposes
    /// nobody.
    #[serde(default)]
    pub said: Option<Said>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Said {
    #[serde(default, deserialize_with = "or_default")]
    pub roster: Vec<RosterEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct RosterEntry {
    pub name: String,
    /// `crew` or `user`.
    #[serde(default)]
    pub kind: String,
    /// One line of what they do, in the peer's words.
    #[serde(default)]
    pub role: String,
    /// Whether the peer's side of the link takes mail for them.
    #[serde(default)]
    pub mail: bool,
}

/// A part of a conversation, oldest first, and whether the yard has older
/// mail of it than this.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub letters: Vec<Letter>,
    pub more: bool,
}

/// One party's emoji on a mail, as [`Client::react`] put it there.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Reaction {
    /// Who put it: the mail's sender or its receiver.
    #[serde(default)]
    pub from: String,
    /// Which of the yard's fixed set it is.
    #[serde(default)]
    pub emoji: String,
}

/// One mail, of an inbox or a conversation.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Letter {
    pub seq: u64,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub read: bool,
    /// The parties' emoji on the mail, by who put them. A yard from
    /// before reactions sends no such field, and the mail reads as it
    /// always has.
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    /// The files it carries, in the order it was sent with them.
    #[serde(default, deserialize_with = "or_default")]
    pub files: Vec<BlobRef>,
    /// On mail to a linked yard only: `queued`, `sent` or `failed`.
    #[serde(default)]
    pub delivery: String,
    /// The seq of the mail this one answers, 0 where it answers none. A
    /// yard from before the field sends none, and the mail reads as it
    /// always has.
    #[serde(default)]
    pub answered: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Inbox {
    #[serde(default, deserialize_with = "or_default")]
    pub mail: Vec<Letter>,
    /// All the unread, shown or not.
    #[serde(default)]
    pub unread: u64,
    /// The seq of the newest unread, 0 when none is.
    #[serde(default)]
    pub last: u64,
    /// Who the unread are from, in the order they first wrote.
    #[serde(default, deserialize_with = "or_default")]
    pub from: Vec<String>,
}

/// Mail as it waits in the outbox for a peer: what `MailPeer` answers.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Queued {
    #[serde(default)]
    pub peer: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub at: String,
}

/// One notification of a user: what the yard reports apart from every
/// conversation.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Notification {
    pub seq: u64,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub bead: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub read: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Notifications {
    #[serde(default, deserialize_with = "or_default")]
    pub notifications: Vec<Notification>,
    /// All the unread, shown or not.
    #[serde(default)]
    pub unread: u64,
    /// The seq of the newest unread, 0 when none is.
    #[serde(default)]
    pub last: u64,
}

/// What a secret ask asks for: the answer is a value for each name, typed
/// into a field that does not echo and given with `GiveSecret`. Such an ask
/// has no options and takes no words.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Secret {
    /// The declared source the secret is the credential of.
    #[serde(default)]
    pub source: String,
    /// The harness kind whose API key is asked for (`claude`): set on a
    /// harness-key ask alone, and empty on any other, which is also what a
    /// yard from before the field sends. The card says where the value goes
    /// in the words of its kind, so a yard that does not say the kind is
    /// taken for one that asks for a file's.
    #[serde(default)]
    pub harness: String,
    /// The waiting login the value goes to: set on a waiting login's input
    /// alone, and empty on any other, as `harness` is.
    #[serde(default)]
    pub login: String,
    /// The group whose sessions get the values in their environment: set on
    /// an ask for a group's environment alone, and empty on any other, as
    /// `harness` is. Such an ask has no `source`.
    #[serde(default)]
    pub group: String,
    /// The names to ask the person a value for.
    #[serde(default, deserialize_with = "or_default")]
    pub env: Vec<String>,
    /// What the card says is asked for, in the yard's words and never the
    /// asker's: shown as it is.
    #[serde(default)]
    pub line: String,
    /// What the value reaches once it is given, in short lines for the card
    /// to carry under the line: where it lands, which reads use it, and
    /// which do not. Absent from a yard from before the field, and from a
    /// harness-key ask and a waiting login's input (`harness`, `login`),
    /// whose card says where the value goes in the words of their kind
    /// already: the card then has none. A group's ask (`group`) has a reach,
    /// and under it the words of a harness key's card (`secret_goes`), since
    /// each session of the group gets the values as a harness's session gets
    /// its key; an ask for a file's value has a reach and the file's words.
    #[serde(default, deserialize_with = "or_default")]
    pub reach: Vec<String>,
}

/// What `SessionScreen` answers: a running session's visible screen,
/// with the terminal's ANSI styling.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SessionScreen {
    #[serde(default)]
    pub screen: String,
}

/// What `SessionAction` answers: the latest thing the agent of a running
/// session did, in the yard's one line, and when. Both are empty where the
/// yard has nothing to say.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SessionAction {
    #[serde(default)]
    pub text: String,
    /// When the act was written (RFC 3339, as the yard gives it).
    #[serde(default)]
    pub at: String,
}

/// What `TelemetryShow` answers: the switch, the install id, and the exact
/// next request the daemon would send from the current state, without
/// sending it or advancing anything. What `yardr telemetry show` prints.
/// The operator's to read: on the listener to a device of theirs alone,
/// since the id groups the yard's events across time.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct TelemetryPreview {
    /// The yard's random install id, as PostHog sees it; absent while none
    /// is minted.
    #[serde(default)]
    pub install_id: String,
    /// `on` or `off`.
    #[serde(default)]
    pub telemetry: String,
    /// The UTC date of the latest consent grant; absent while none was
    /// given.
    #[serde(default)]
    pub since: String,
    /// The UTC day the batch is built for.
    #[serde(default)]
    pub sending_day: String,
    /// The eligible completed source days in the batch, oldest first;
    /// absent while none are eligible.
    #[serde(default, deserialize_with = "or_default")]
    pub source_days: Vec<String>,
    /// Whether the yard is a hosted one, which sends no daily snapshot.
    #[serde(default)]
    pub hosted: bool,
    /// The exact next request; null when there is no batch to send, and
    /// `no_batch` says why.
    #[serde(default)]
    pub request: Option<Value>,
    /// Why there is no batch, where there is none: `off`, `attempted`,
    /// `empty` or `no-id`.
    #[serde(default)]
    pub no_batch: String,
}

/// What `SetSwitch` answers: the switch named, as it was before the call
/// and as it is now.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SwitchChange {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub was: bool,
    #[serde(default)]
    pub is: bool,
}

/// What `TelemetrySet` answers: the switch as it stands now.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct TelemetryChange {
    /// `on` or `off`, as it stands now.
    #[serde(default)]
    pub telemetry: String,
    /// Whether the switch moved.
    #[serde(default)]
    pub changed: bool,
    /// The yard's install id; absent while none is minted.
    #[serde(default)]
    pub install_id: String,
    /// The UTC date of the latest consent grant; absent while none was
    /// given.
    #[serde(default)]
    pub since: String,
    /// The first full UTC day the latest grant counts from; absent while
    /// none was given.
    #[serde(default)]
    pub eligible_from: String,
    /// Where the daemon posts the daily batch.
    #[serde(default)]
    pub endpoint: String,
}

/// What `GiveSecret` answers: the names that were written and where, never
/// a value.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Given {
    #[serde(default, deserialize_with = "or_default")]
    pub given: Vec<String>,
    /// The file they are in, on the yard's machine.
    #[serde(default)]
    pub file: String,
    /// Where every variable of the source's credential is set now, in
    /// words; absent while one is still missing.
    #[serde(default)]
    pub credential: String,
    /// What the credential still wants, in words; absent when it is whole.
    #[serde(default)]
    pub missing: String,
    /// What is left to do with what was given, in one line of the yard's:
    /// the command that tells a person through the source their own
    /// address was given for. Absent when nothing is; shown as it is.
    #[serde(default)]
    pub next: String,
}

/// The command a run ask proposes: one yardr command of the yard's fixed
/// list, which the yard runs as its operator when the ask is approved with
/// `ApproveAsk`. All of it is the yard's, written from its own records when
/// the ask was, and none of it the asker's. Such an ask has no options and
/// takes no words.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Run {
    /// The command as the yard parsed it, without the leading `yardr`.
    #[serde(default, deserialize_with = "or_default")]
    pub argv: Vec<String>,
    /// The command whole, as it is typed in a terminal: shown as it is,
    /// never cut.
    #[serde(default)]
    pub command: String,
    /// The command's one line from its help, shown under the command.
    /// Absent on a yard from before the card said it.
    #[serde(default)]
    pub description: String,
    /// Every file the ask carries, in the yard's order: each source's
    /// declaration, each command file, and a role, flow, test, hook table
    /// or address the command would write, whole, for checking behind the
    /// card. Absent where the ask carries none.
    #[serde(default, deserialize_with = "or_default")]
    pub files: Vec<RunFile>,
}

/// One file a run ask carries: its name (`<source>.yaml`, a program's
/// name, `role`, `flow`, `test`, `hook table` or `address`) and its whole
/// text.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct RunFile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
}

impl Run {
    /// The command whole. A yard that sent the words alone has them put
    /// together as it does itself.
    pub fn line(&self) -> String {
        if self.command.is_empty() {
            command_line(&self.argv)
        } else {
            self.command.clone()
        }
    }
}

/// What an approved run ask ran: the command, and what it prints at a
/// terminal. A pack apply, and a source add that names commands, are
/// carried out by the yard's server after the approval is recorded: while
/// the answer holds "approved, to be carried out" the ask reads as being
/// carried out, and once the carrying out completes it, as ran or, where
/// `failed` is set, as failed with the failure in words.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Ran {
    #[serde(default, deserialize_with = "or_default")]
    pub argv: Vec<String>,
    #[serde(default)]
    pub result: String,
    /// The carrying out failed: `result` holds the failure in words, and
    /// the card reads as failed, not as ran. Absent on every approval
    /// that ran in its own write.
    #[serde(default)]
    pub failed: bool,
}

impl Ran {
    /// The command that ran, whole, as its argv words it.
    pub fn line(&self) -> String {
        command_line(&self.argv)
    }
}

/// A command of the yard's as it is typed in a terminal, from its words.
fn command_line(argv: &[String]) -> String {
    format!("yardr {}", argv.join(" "))
}

/// A pairing just opened by the approval of a `user device pair`
/// ask: the user and the device, the code as it is shown, the address
/// the device reaches the yard at, the yard's name there where the
/// address is the edge's, when the code runs out, the yard's channel
/// public key where it has one, and the QR string those fields make.
/// It is the direct return of the approving call alone: it stands in no
/// note, answer, event or later read, and the window holds it in the
/// approval's screen memory alone, dropping it when the screen is left
/// or the code runs out, and never logging or filing it. Absent on
/// every other approval, and on a yard from before the field.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AskPairing {
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub yard: String,
    #[serde(default)]
    pub expires: String,
    #[serde(default)]
    pub channel_key: String,
    #[serde(default)]
    pub qr: String,
}

/// One follow-on of a card: a run ask the yard runs after the card's own
/// command once it is approved, or once `option` is picked on a question,
/// in the order the card lists them. While its lead waits it is no card of
/// its own, and is approved on that card alone.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Follow {
    /// The follow-on's own ask: what the answer's `wait` names.
    #[serde(default)]
    pub ask: u64,
    /// The option of a question whose pick runs it; 0 under a run ask.
    #[serde(default)]
    pub option: u64,
    /// The command whole, as it is typed in a terminal: shown as it is,
    /// never cut.
    #[serde(default)]
    pub command: String,
    #[serde(default, deserialize_with = "or_default")]
    pub argv: Vec<String>,
    /// What the command does, a line each, from the yard's records.
    #[serde(default, deserialize_with = "or_default")]
    pub does: Vec<String>,
    /// Its weight, one entry a class; the card's own weight holds every
    /// class of these already.
    #[serde(default, deserialize_with = "or_default")]
    pub weight: Vec<AskWeight>,
}

impl Follow {
    /// The command whole, as [`Run::line`] has it.
    pub fn line(&self) -> String {
        if self.command.is_empty() {
            command_line(&self.argv)
        } else {
            self.command.clone()
        }
    }
}

/// What a card's follow-ons did after its command ran: those that ran, the
/// asks that still wait, and the yard's words for why the first of those
/// was refused.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FollowsRan {
    #[serde(default, deserialize_with = "or_default")]
    pub ran: Vec<Approved>,
    #[serde(default, deserialize_with = "or_default")]
    pub wait: Vec<u64>,
    #[serde(default)]
    pub refused: String,
}

/// What `ApproveAsk` answers: the command as it ran, and what it printed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Approved {
    #[serde(default, deserialize_with = "or_default")]
    pub argv: Vec<String>,
    /// The command as it ran in the card's words, where the argv keeps
    /// the yard's own (an import's `pack`); absent on a yard from before
    /// it said.
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub result: String,
    #[serde(default)]
    pub pairing: Option<AskPairing>,
    /// What the card's follow-ons did after this command; absent on a card
    /// with none, and on a yard from before follow-ons.
    #[serde(default)]
    pub follows: Option<FollowsRan>,
}

/// What a mapping ask maps: the source hearing by identity, the
/// sender's id in it as the delivery carried it, and the channel it
/// arrived in ("" where the envelope named none). Such an ask's picks
/// write a user's identity, so each goes through the weighty gate with
/// `weighed`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Identity {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub channel: String,
    /// How many deliveries wait on the card, kept until its answer: their
    /// bodies are in no ask, and the operator reads them with
    /// [`Client::identity_held_payloads`]. Absent where none wait, and on a
    /// yard from before the field.
    #[serde(default)]
    pub held: u64,
}

/// The push a depot-push ask turns on or off, in the yard's words; absent
/// on any other ask.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DepotPush {
    #[allow(dead_code)]
    #[serde(default)]
    pub depot: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub off: bool,
    #[allow(dead_code)]
    #[serde(default, deserialize_with = "or_default")]
    pub does: Vec<String>,
    #[allow(dead_code)]
    #[serde(default)]
    pub back: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub back_by: String,
}

/// One class of a card's weight, as the yard weighed it when it wrote
/// the card: the class, and the yard's line for it with what this card
/// does. A routine card has none. A client draws a class it does not know
/// as weighty, with its line.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AskWeight {
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub line: String,
}

/// One open question addressed to the user, as the queue lists it: the
/// question in plain words, without its options or context, which the card
/// reads with `Bead`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct OpenAsk {
    pub bead: String,
    #[serde(default)]
    pub bead_title: String,
    /// The bead's first `topic:` label, with its prefix, `""` when none.
    #[serde(default)]
    pub topic: String,
    /// The ask note's seq: what an answer names.
    #[serde(default)]
    pub ask: u64,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub asker: String,
    /// When the ask was written: how long it waits.
    #[serde(default)]
    pub since: String,
    /// What a secret ask asks for; absent on any other ask.
    #[serde(default)]
    pub secret: Option<Secret>,
    /// Whether a secret ask's value is drawn hidden. False where the
    /// source marks the asked names as no secret: the value is asked in
    /// the clear. Absent on a yard from before the ask said, and on any
    /// other ask: concealed.
    #[serde(default = "concealed")]
    pub concealed: bool,
    /// The command a run ask proposes; absent on any other ask.
    #[serde(default)]
    pub run: Option<Run>,
    /// The commands the yard runs after this card's, in order, once it is
    /// approved or the option each names is picked: drawn on the card, and
    /// how many were drawn goes with the approval or pick as `shown`.
    /// Empty on a card with none, on one no longer waiting, and on a yard
    /// from before follow-ons.
    #[serde(default, deserialize_with = "or_default")]
    pub follows: Vec<Follow>,
    /// What a mapping ask maps; absent on any other ask.
    #[serde(default)]
    pub identity: Option<Identity>,
    /// What a depot-push ask turns on or off; absent on any other ask.
    #[serde(default)]
    pub depot_push: Option<DepotPush>,
    /// The card's weight, one entry a class; absent on a routine card, and
    /// on a yard from before cards were weighed.
    #[serde(default, deserialize_with = "or_default")]
    pub weight: Vec<AskWeight>,
    /// Whether this is a code card: an ask the yard asked that shows a
    /// sign-in code, which the yard holds in memory while the login waits
    /// and [`Client::login_code`] reads. The code is in no field of the
    /// ask. Absent on any other ask and on a yard from before the field,
    /// where no code is asked for.
    #[serde(default)]
    pub shows_code: bool,
    /// The options the yard takes if nobody answers by `default_at`, in
    /// card order, while it will take them: such an ask is no wait, and
    /// counts in nothing that calls the person. Empty on an ask that names
    /// none, on one whose default the yard dropped, and on a yard from
    /// before defaults were said.
    #[serde(default, deserialize_with = "or_default")]
    pub default: Vec<u64>,
    /// When the yard takes `default` (RFC 3339); present with it.
    #[serde(default)]
    pub default_at: String,
}

/// One that is open no more: answered, put aside or declined by the user,
/// or taken back by its asker, newest first.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DecidedAsk {
    pub bead: String,
    #[serde(default)]
    pub bead_title: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub ask: u64,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub asker: String,
    #[serde(default)]
    pub since: String,
    /// `answered`, `put aside`, `declined` or `taken back`.
    #[serde(default)]
    pub state: String,
    /// The picked option's number; absent on a words answer, an aside ask
    /// and a declined one.
    #[serde(default)]
    pub option: u64,
    #[serde(default)]
    pub option_label: String,
    /// Every option picked, in card order, where an ask that takes several
    /// was answered with two or more: `option` is the first. Empty for one
    /// pick, and on a yard from before several picks.
    #[serde(default, deserialize_with = "or_default")]
    pub picks: Vec<u64>,
    /// The labels of `picks`, in the same order: a decided row carries no
    /// options. Empty with `picks`.
    #[serde(default, deserialize_with = "or_default")]
    pub pick_labels: Vec<String>,
    /// What went with the pick, the words answer, why declined, or why
    /// taken back. One another yard took back says where it ended.
    #[serde(default)]
    pub words: String,
    /// Who took it back; absent otherwise, and on one another yard took
    /// back.
    #[serde(default)]
    pub by: String,
    /// When a put-aside ask comes back; absent otherwise.
    #[serde(default)]
    pub return_at: String,
    /// What a secret ask asks for; absent on any other ask.
    #[serde(default)]
    pub secret: Option<Secret>,
    /// Whether a secret ask's value is drawn hidden, as on an open ask.
    #[serde(default = "concealed")]
    pub concealed: bool,
    /// The names a secret ask was given values for.
    #[serde(default, deserialize_with = "or_default")]
    pub given: Vec<String>,
    /// The command a run ask proposes; absent on any other ask.
    #[serde(default)]
    pub run: Option<Run>,
    /// What a mapping ask maps; absent on any other ask.
    #[serde(default)]
    pub identity: Option<Identity>,
    /// What a depot-push ask turns on or off; absent on any other ask.
    #[serde(default)]
    pub depot_push: Option<DepotPush>,
    /// The card's weight, one entry a class; absent on a routine card, and
    /// on a yard from before cards were weighed.
    #[serde(default, deserialize_with = "or_default")]
    pub weight: Vec<AskWeight>,
    /// What the yard ran when a run ask was approved; none until it is.
    #[serde(default)]
    pub ran: Option<Ran>,
    /// The seqs of the hook events a mapping pick released, as the
    /// operator reads them with [`Client::hook_payload`]; none until a
    /// pick does, and on a yard from before the field.
    #[serde(default, deserialize_with = "or_default")]
    pub delivered: Vec<u64>,
    /// The options the yard was to take if nobody answered by
    /// `default_at`, in card order: the ask's own, whether the yard took
    /// them or a person answered first. On an ask still open or put aside
    /// only while the yard will take them. Empty on an ask that names none,
    /// and on a yard from before defaults were said.
    #[serde(default, deserialize_with = "or_default")]
    pub default: Vec<u64>,
    /// When the yard was to take `default` (RFC 3339); present with it.
    #[serde(default)]
    pub default_at: String,
    /// Whether the answer that stands is the yard's, taken by default and
    /// no person's: a person's later pick takes it away.
    #[serde(default)]
    pub by_default: bool,
    /// When the yard took it (RFC 3339): the answer's own time, later than
    /// `default_at` where the daemon was not running then. Present with
    /// `by_default`.
    #[serde(default)]
    pub answered_at: String,
}

/// The person's decisions: the open asks, oldest first, with what they
/// dealt with beside them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Asks {
    #[serde(default, deserialize_with = "or_default")]
    pub open: Vec<OpenAsk>,
    #[serde(default, deserialize_with = "or_default")]
    pub decided: Vec<DecidedAsk>,
}

/// The person's queue as one read of it answers: the open asks always, and
/// the decided ones only where the read was whole. `UserOpenAsks` sends no
/// history, which is `None` here and not an empty one, so that a caller
/// applies exactly what the yard sent and never takes a history it was not
/// given for one that is empty. A yard from before that call is read whole
/// instead ([`Client::user_open_asks`]) and says the history with it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenQueue {
    pub open: Vec<OpenAsk>,
    pub decided: Option<Vec<DecidedAsk>>,
}

impl OpenQueue {
    /// What a whole read says: both halves.
    pub fn whole(asks: Asks) -> OpenQueue {
        OpenQueue {
            open: asks.open,
            decided: Some(asks.decided),
        }
    }
}

/// One move a parked bead is offered, in the yard's words: an outcome its
/// flow names (`done`), or a stage it allows next (`advance`). It is also
/// what [`Client::move_bead`] makes.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Move {
    /// `done`, which reports an outcome the flow names, or `advance`, which
    /// sends the bead to a stage by hand.
    #[serde(default)]
    pub kind: String,
    /// The move as `yardr review` prints it ("done: move to review"): shown
    /// as it is.
    #[serde(default)]
    pub label: String,
    /// The outcome a `done` move reports; absent on an `advance`.
    #[serde(default)]
    pub outcome: String,
    /// The stage the move enters.
    #[serde(default)]
    pub to: String,
    /// The move needs a note saying what should change: a move back to an
    /// earlier stage, but for the return to a question's asker.
    #[serde(default)]
    pub note_required: bool,
    /// Entering the stage closes the bead.
    #[serde(default)]
    pub terminal: bool,
}

impl Move {
    /// Whether this build can make the move: a kind it knows, `done` or
    /// `advance`. [`Client::move_bead`] refuses any other before a call, so
    /// the card says so instead of asking.
    pub fn makeable(&self) -> bool {
        matches!(self.kind.as_str(), "done" | "advance")
    }
}

/// One bead parked for the person, as `Waiting` lists it: open in a stage a
/// manual group works, the person one of its members, and nothing asked of
/// them that would move it. A bead that carries an open ask to the person
/// is among their decisions instead, and the yard lists it in one only.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Parked {
    pub bead: String,
    #[serde(default)]
    pub title: String,
    /// The depot it is worked in; empty where it has none.
    #[serde(default)]
    pub depot: String,
    /// Where it stands, and the manual group whose stage it is.
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub group: String,
    /// When the bead last changed: about when it began to wait.
    #[serde(default)]
    pub since: String,
    /// The bead's revision the row was read at: a move names it, and the
    /// yard refuses one made from a row the bead has changed since.
    #[serde(default)]
    pub revision: String,
    /// The moves offered to the person, in `yardr review`'s order; none
    /// where `flow_error` stands.
    #[serde(default, deserialize_with = "or_default")]
    pub actions: Vec<Move>,
    /// Why the bead's flow does not resolve, where it does not: no move
    /// exists until the flow is fixed.
    #[serde(default)]
    pub flow_error: String,
    /// Why entering the stage put no ask for its people, where that ask
    /// would stand. The bead still moves by hand.
    #[serde(default)]
    pub template_error: String,
}

/// What `MoveBead` answers: the bead, the stage the move entered, and
/// whether entering it closed the bead.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Moved {
    #[serde(default)]
    pub bead: String,
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub closed: bool,
}

/// One option of an ask, in order, `you decide` last.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AskOption {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub consequence: String,
    /// The one file the option stands for, a picture or a text to pick
    /// between; none on `You decide`, and on an ask with no files.
    #[serde(default)]
    pub file: Option<BlobRef>,
    /// The pick needs words with it, as a [`Move`] may need a note; false
    /// from a yard that does not say.
    #[serde(default)]
    pub note_required: bool,
}

/// One bead an ask is about, a step away from the card.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AboutBead {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub stage: String,
}

/// One of the bead's asks with its options, recommendation and state.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct BeadAsk {
    #[serde(default)]
    pub ask: u64,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub asker: String,
    #[serde(default)]
    pub since: String,
    #[serde(default)]
    pub question: String,
    #[serde(default, deserialize_with = "or_default")]
    pub context: Vec<String>,
    /// The lines crew signed onto the ask while it was open, each already
    /// `<author> says: <line>` as the yard wrote it. A run ask's come here,
    /// apart from its context, whose every line the card marks as the
    /// asker's; any other ask's come at the end of `context`. Empty from a
    /// yard from before them.
    #[serde(default, deserialize_with = "or_default")]
    pub says: Vec<String>,
    /// The files of the whole question, a before and an after, which its
    /// card draws above the options; empty on an ask with none, and on an
    /// ask from another yard, which carries none.
    #[serde(default, deserialize_with = "or_default")]
    pub files: Vec<BlobRef>,
    #[serde(default, deserialize_with = "or_default")]
    pub options: Vec<AskOption>,
    /// The recommended option's number; 0 when nothing is recommended.
    /// On an ask that takes several, the first of `recommended`.
    #[serde(default)]
    pub recommend: u64,
    /// Whether the ask takes one or more picks: one or more of its
    /// options, never all of them. False on any other ask, and on a yard
    /// from before several picks, where one pick answers it.
    #[serde(default)]
    pub several: bool,
    /// Every recommended option, in card order, where two or more are;
    /// empty for one or none, which `recommend` names.
    #[serde(default, deserialize_with = "or_default")]
    pub recommended: Vec<u64>,
    /// Why the recommended option, or every recommended one of an ask that
    /// takes several.
    #[serde(default)]
    pub why: String,
    #[serde(default, deserialize_with = "or_default")]
    pub about: Vec<AboutBead>,
    /// `open`, `answered`, `put aside`, `declined` or `taken back`.
    #[serde(default)]
    pub state: String,
    /// The picked option's number; 0 until one is picked. The first of
    /// `picks` where there are several.
    #[serde(default)]
    pub option: u64,
    /// Every option the answer picked, in card order, where it picked two
    /// or more; empty for one pick and for none.
    #[serde(default, deserialize_with = "or_default")]
    pub picks: Vec<u64>,
    #[serde(default)]
    pub words: String,
    /// Who took it back; absent otherwise, and on one another yard took
    /// back.
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub return_at: String,
    /// What a secret ask asks for; absent on any other ask.
    #[serde(default)]
    pub secret: Option<Secret>,
    /// Whether a secret ask's value is drawn hidden, as on an open ask.
    #[serde(default = "concealed")]
    pub concealed: bool,
    /// The names a secret ask was given values for; none until it is given.
    #[serde(default, deserialize_with = "or_default")]
    pub given: Vec<String>,
    /// The command a run ask proposes; absent on any other ask.
    #[serde(default)]
    pub run: Option<Run>,
    /// The commands the yard runs after this card's, in order, once it is
    /// approved or the option each names is picked: drawn on the card, and
    /// how many were drawn goes with the approval or pick as `shown`.
    /// Empty on a card with none, on one no longer waiting, and on a yard
    /// from before follow-ons.
    #[serde(default, deserialize_with = "or_default")]
    pub follows: Vec<Follow>,
    /// What a mapping ask maps; absent on any other ask.
    #[serde(default)]
    pub identity: Option<Identity>,
    /// What a depot-push ask turns on or off; absent on any other ask.
    #[serde(default)]
    pub depot_push: Option<DepotPush>,
    /// The card's weight, one entry a class, as the queue's own: the card
    /// draws the queue's, which is read again with it. Absent on a routine
    /// card, and on a yard from before cards were weighed.
    #[serde(default, deserialize_with = "or_default")]
    pub weight: Vec<AskWeight>,
    /// What the yard ran when a run ask was approved; none until it is.
    #[serde(default)]
    pub ran: Option<Ran>,
    /// The seqs of the hook events a mapping pick released, as the queue's
    /// own: none until a pick does.
    #[serde(default, deserialize_with = "or_default")]
    pub delivered: Vec<u64>,
    /// The options the yard was to take if nobody answered by
    /// `default_at`, in card order: the ask's own, whether the yard took
    /// them or a person answered first. On an ask still open or put aside
    /// only while the yard will take them. Empty on an ask that names none,
    /// and on a yard from before defaults were said.
    #[serde(default, deserialize_with = "or_default")]
    pub default: Vec<u64>,
    /// When the yard was to take `default` (RFC 3339); present with it.
    #[serde(default)]
    pub default_at: String,
    /// Whether the answer that stands is the yard's, taken by default and
    /// no person's: a person's later pick takes it away.
    #[serde(default)]
    pub by_default: bool,
    /// When the yard took it (RFC 3339): the answer's own time, later than
    /// `default_at` where the daemon was not running then. Present with
    /// `by_default`.
    #[serde(default)]
    pub answered_at: String,
}

/// One of the bead's notes as a client shows them: every note but the
/// asks and answers, which [`BeadAsk`] carries folded into their ask.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct BeadNote {
    #[serde(default)]
    pub seq: u64,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub at: String,
    /// The files it carries, in the order they were attached with.
    #[serde(default, deserialize_with = "or_default")]
    pub files: Vec<BlobRef>,
    /// The slide or frame a comment on a page points at; none on a comment
    /// on the whole page and on every other note.
    #[serde(default)]
    pub on: Option<PageAt>,
}

/// What `Search` found the words in, best first, at most so many of each
/// kind: `more` beads matched beyond those here. `cut` is a read of the
/// bodies and notes that the yard ended before it had read every bead.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Found {
    #[serde(default, deserialize_with = "or_default")]
    pub beads: Vec<FoundBead>,
    #[serde(default, deserialize_with = "or_default")]
    pub depots: Vec<FoundName>,
    /// The flows that govern a depot: an operator's alone.
    #[serde(default, deserialize_with = "or_default")]
    pub lines: Vec<FoundLine>,
    #[serde(default, deserialize_with = "or_default")]
    pub crew: Vec<FoundName>,
    #[serde(default)]
    pub more: u64,
    #[serde(default)]
    pub cut: bool,
}

/// A bead a search found. `inside` is where a word stands that only the
/// full read found, `text` for the body and `note` for a note, and empty
/// where the rest of the bead has every word.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FoundBead {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub depot: String,
    #[serde(default)]
    pub stage: String,
    /// `open` or `closed`.
    #[serde(default)]
    pub status: String,
    #[serde(default, rename = "in")]
    pub inside: String,
}

/// A depot or a crew member a search found.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FoundName {
    pub name: String,
}

/// A flow a search found, and the depot it governs.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct FoundLine {
    pub name: String,
    #[serde(default)]
    pub depot: String,
}

/// A published page as `Pages` lists it: the page bead's handle and title,
/// who it is for, its current version and when and by whom that was
/// published, whether it is shared with the yard's users, and its host at
/// the edge where it has one. The page
/// itself, its versions and comments, is the page bead ([`Client::page`]).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PageRow {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    /// Who the page is for; empty reads as the yard's operator.
    #[serde(default)]
    pub originator: String,
    #[serde(default)]
    pub version: u64,
    /// When the current version was published (RFC 3339).
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub shared: bool,
    /// The page's own host under the edge (`p-<id>.yardr.page`), where the
    /// yard is connected to one: the yard gives it to its operator alone, and
    /// none to a user who reads the page because it is shared.
    #[serde(default)]
    pub host: Option<String>,
}

/// A link that shows a published page to whoever holds its address, with no
/// account. Its `Debug` leaves the address out, since the address is all it
/// takes to read the page.
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PageLink {
    /// The link's name, which [`Client::end_page_link`] ends it by.
    pub id: String,
    /// The version it shows; 0 follows the page's current one.
    pub version: u64,
    /// When it stops opening (RFC 3339).
    pub expires: String,
    /// Who made it.
    pub by: String,
    /// The whole address. None in a list where the yard cannot tell it: a
    /// link made before the yard kept addresses, and every one of an older
    /// yard's.
    pub address: Option<String>,
}

impl fmt::Debug for PageLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageLink")
            .field("id", &self.id)
            .field("version", &self.version)
            .field("expires", &self.expires)
            .field("by", &self.by)
            .finish_non_exhaustive()
    }
}

/// A recorded transition. Only moves still in the event log are served.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct StageMove {
    pub from: String,
    pub to: String,
    pub at: String,
    pub outcome: String,
    pub instead_of: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BeadNow {
    pub session: Option<BeadSession>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BeadSession {
    pub group: String,
    pub kind: String,
    pub model: String,
    pub state: String,
    pub started_at: String,
}

/// One bead whole: body, stage, labels, notes and its asks.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Bead {
    #[serde(default, deserialize_with = "or_default")]
    pub moves: Vec<StageMove>,
    #[serde(default)]
    pub now: Option<BeadNow>,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub stage: String,
    #[serde(default, deserialize_with = "or_default")]
    pub labels: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    pub notes: Vec<BeadNote>,
    #[serde(default, deserialize_with = "or_default")]
    pub asks: Vec<BeadAsk>,
    /// `open` or `closed`. A yard that does not say reads as open: a pick
    /// the yard then refuses on a closed bead is said in its words.
    #[serde(default)]
    pub status: String,
    /// On a published page, the bead that published it; empty otherwise.
    #[serde(default)]
    pub page_from: String,
}

/// One event of the stream. `data` depends on the kind, and a client passes
/// over a kind or a field it does not know.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Event {
    pub seq: u64,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub actor: String,
    #[serde(default)]
    pub at: String,
    /// The bead the event is about, when it is about one.
    #[serde(default)]
    pub bead: String,
    #[serde(default, deserialize_with = "or_default")]
    pub data: Map<String, Value>,
}

impl Event {
    /// A text of the event's data, empty when it has none of that name.
    pub fn text(&self, field: &str) -> &str {
        self.data.get(field).and_then(Value::as_str).unwrap_or("")
    }

    /// A seq of the event's data, 0 when it has none of that name.
    pub fn number(&self, field: &str) -> u64 {
        self.data.get(field).and_then(Value::as_u64).unwrap_or(0)
    }

    /// The files of a `mail` event, none when it carries none. A `hook`
    /// event has none here: its `files` are the source's own refs, with no
    /// hash to read them by, and the yard's are [`Client::delivery_files`].
    pub fn files(&self) -> Vec<BlobRef> {
        if self.kind == "hook" {
            return Vec::new();
        }
        self.data
            .get("files")
            .and_then(|files| serde_json::from_value(files.clone()).ok())
            .unwrap_or_default()
    }

    pub fn flag(&self, field: &str) -> bool {
        self.data
            .get(field)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// Whether the event became a notification for `user`: its data names
    /// the notified users with the reason each.
    pub fn notified(&self, user: &str) -> bool {
        self.data
            .get("notified")
            .and_then(Value::as_object)
            .is_some_and(|n| n.contains_key(user))
    }

    /// Whether the event is one of `me`'s beads added or closed: a
    /// created or closed event about a bead whose originator is `me`.
    /// What lights the timetable's dot, live and in the catch-up after
    /// a restart. A yard from before closed carried its originator
    /// lights nothing for its closes: the field reads empty, as for
    /// another person's bead.
    pub fn timetable_news(&self, me: &str) -> bool {
        matches!(self.kind.as_str(), "created" | "closed")
            && !self.bead.is_empty()
            && !me.is_empty()
            && self.text("originator") == me
    }
}

/// The reply to a call: a result, nothing, or an error.
#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    result: Option<Value>,
    /// Beside a part of a list: there is more of the list.
    #[serde(default)]
    more: bool,
    #[serde(default)]
    error: Option<Refusal>,
}

#[derive(Deserialize)]
struct Refusal {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

/// The yard's socket: `$YARDR_HOME/yard.sock`, else `~/.yardr/yard.sock`.
pub fn socket_path() -> PathBuf {
    socket_under(
        env::var_os("YARDR_HOME").map(PathBuf::from),
        env::var_os("HOME").map(PathBuf::from),
    )
}

fn socket_under(yardr_home: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    match yardr_home.filter(|h| !h.as_os_str().is_empty()) {
        Some(h) => h.join("yard.sock"),
        None => home.unwrap_or_default().join(".yardr").join("yard.sock"),
    }
}

/// The address of a yard that is not reached by its socket: its listener,
/// or what stands in front of it with TLS. `https://`, or `http://` for a
/// host that is this machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Address {
    tls: bool,
    /// The host that is connected to, and with the port, when one was
    /// given, as the request's `Host` names it.
    host: String,
    authority: String,
    port: u16,
    /// What stands before `/user/`, with no slash at its end. A yard's
    /// web view behind the edge stands under its own, `/y/<name>`.
    path: String,
}

/// How the web view answered a probe of its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// It answered, and what it serves is the browser's to open.
    Up,
    /// It answered with a login the browser can never pass: the view of a
    /// yard behind the edge, on this machine, which asks for the edge's
    /// token that only the edge carries. What it serves has no Open.
    Refused,
    /// Nothing answered.
    Down,
}

impl Reach {
    /// What the status of the view's front page says, `None` being no
    /// answer. Any answer says the view runs, a refusal too: it is the
    /// browser's to show, and the login of a host that is not this machine
    /// is the person's own to pass. But a 401 or a 403 from this machine's
    /// own address is the edge's token missing, which no browser opening
    /// that address carries.
    pub fn of(status: Option<u16>, loopback: bool) -> Reach {
        match status {
            None => Reach::Down,
            Some(401 | 403) if loopback => Reach::Refused,
            Some(_) => Reach::Up,
        }
    }
}

/// What an address is read as: a yard's, the web view's, or the run
/// base's. The rules are the same; only the refusals say which.
#[derive(Clone, Copy)]
enum AddressOf {
    Yard,
    View,
    Run,
}

impl AddressOf {
    /// What the refusals call one: `a yard`, `the web view`, `the run
    /// base`.
    fn noun(self) -> &'static str {
        match self {
            AddressOf::Yard => "a yard",
            AddressOf::View => "the web view",
            AddressOf::Run => "the run base",
        }
    }

    /// What stands before it, as the plain-HTTP refusal names it.
    fn front(self) -> &'static str {
        match self {
            AddressOf::Yard => "the yard's listener",
            AddressOf::View => "the view",
            AddressOf::Run => "the sandbox origin",
        }
    }

    /// Why plain HTTP off this machine is refused, past what both share:
    /// a yard's token would cross the network, and the view has none.
    fn secret(self) -> &'static str {
        match self {
            AddressOf::Yard => " The token would cross the network for anyone to read.",
            AddressOf::View | AddressOf::Run => "",
        }
    }
}

/// Whether the host is this machine: `localhost` in any letters, or a
/// loopback address. Anything else is reached over the network, as an
/// edge's address is.
fn here(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

impl Address {
    /// Reads an address as `yardr user device pair` prints it. Plain HTTP
    /// is refused off this machine: the yard does no TLS and cannot tell
    /// whether anything in front of it does, so the rule is the client's.
    pub fn parse(text: &str) -> std::result::Result<Address, String> {
        Address::parse_as(text, AddressOf::Yard)
    }

    /// Reads the web view's base address, as `yardr web start` prints it:
    /// by the same rules as a yard's, since a page's bytes are the yard's
    /// to keep. Plain HTTP off this machine is refused with them. A yard
    /// behind the edge is entered by its path, `https://my.yardr.dev/y/mac/`,
    /// which is the view's as any proxy's path is.
    pub fn parse_view(text: &str) -> std::result::Result<Address, String> {
        Address::parse_as(text, AddressOf::View)
    }

    /// Reads the sandbox origin's base address, set as the run base: by
    /// the same rules as the view's, since a run page is the yard's to
    /// keep. Plain HTTP off this machine is refused with them.
    pub fn parse_run(text: &str) -> std::result::Result<Address, String> {
        Address::parse_as(text, AddressOf::Run)
    }

    fn parse_as(text: &str, of: AddressOf) -> std::result::Result<Address, String> {
        let text = text.trim();
        let noun = of.noun();
        let (tls, rest) = if let Some(rest) = text.strip_prefix("https://") {
            (true, rest)
        } else if let Some(rest) = text.strip_prefix("http://") {
            (false, rest)
        } else {
            return Err(format!(
                "{text:?} is no address of {noun}: one starts with https://, or with http:// for {noun} on this machine"
            ));
        };
        // The address goes into the head of every request as it is.
        if rest
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#' | '@'))
        {
            let why = format!(
                "{text:?} is no address of {noun}: it has no space, no query, no # and no name before an @"
            );
            // The edge once took the view's yard from a query; it is the
            // path now, which the refusal names for whoever kept the old
            // form.
            return Err(match (of, rest.split_once('?')) {
                (AddressOf::View, Some((front, query))) if query.starts_with("yard=") => {
                    let name = &query["yard=".len()..];
                    let scheme = if tls { "https" } else { "http" };
                    let front = front.trim_end_matches('/');
                    format!(
                        "{why}. The yard behind the edge is its path: {scheme}://{front}/y/{name}/"
                    )
                }
                _ => why,
            });
        }
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let no_host = || format!("{text:?} is no address of {noun}: it names no host");
        let (host, port) = match authority.strip_prefix('[') {
            // "[::1]:8790"
            Some(v6) => {
                let (host, suffix) = v6.split_once(']').ok_or_else(no_host)?;
                if host.parse::<std::net::Ipv6Addr>().is_err() {
                    return Err(no_host());
                }
                let port = match suffix {
                    "" => None,
                    suffix if suffix.starts_with(':') => Some(&suffix[1..]),
                    _ => return Err(no_host()),
                };
                (host, port)
            }
            None => match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            },
        };
        if host.is_empty()
            || host.contains(':') && !authority.starts_with('[')
            || !authority.starts_with('[') && (host.contains('[') || host.contains(']'))
        {
            return Err(no_host());
        }
        let port = match port {
            Some(port) => port
                .parse()
                .map_err(|_| format!("{text:?} is no address of {noun}: {port:?} is no port"))?,
            None if tls => 443,
            None => 80,
        };
        let here = here(host);
        if !tls && !here {
            return Err(format!(
                "{text} is refused: plain http is for {noun} on this machine alone (127.0.0.1, ::1, localhost).{} Give the https:// address of what stands in front of {}.",
                of.secret(),
                of.front()
            ));
        }
        Ok(Address {
            tls,
            host: host.to_string(),
            authority: authority.to_string(),
            port,
            path: path.trim_end_matches('/').to_string(),
        })
    }

    /// Whether `other` is the same yard's address: what is connected to
    /// and what is asked for there, however the host's letters are cased
    /// and whether or not the usual port is written out. Two yards behind
    /// one edge differ by their path alone.
    pub fn is(&self, other: &Address) -> bool {
        self.tls == other.tls
            && self.host.eq_ignore_ascii_case(&other.host)
            && self.port == other.port
            && self.path == other.path
    }

    /// What the base's front page is asked for as: the path and a slash,
    /// which is where the browser enters it.
    fn front(&self) -> String {
        format!("{}/", self.path)
    }

    /// How the web view answers at this base address: one GET of its front
    /// page. Any HTTP answer says it runs, even a refusal, which is the
    /// browser's to show and not this probe's, but for the login of this
    /// machine's own address that no browser can pass ([`Reach::of`]). The
    /// bytes go unread: the connection closes with them.
    pub fn answers(&self) -> Reach {
        let mut conn = match self.connect(Some(CALL_TIMEOUT)) {
            Ok(conn) => conn,
            Err(_) => return Reach::Down,
        };
        let asked = conn
            .write_all(
                format!(
                    "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {CLIENT}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
                    self.front(),
                    self.authority
                )
                .as_bytes(),
            )
            .and(conn.flush());
        if asked.is_err() {
            return Reach::Down;
        }
        Reach::of(
            respond(conn).ok().map(|(status, _)| status),
            here(&self.host),
        )
    }

    /// Who the web view at this base address acts as: the `view.as` of
    /// its `/health`, the user `yardr web serve --as` started it as. Empty
    /// where it says none (a view of logins, or one started without
    /// `--as`, leaves the field out), and None where nothing answered, or
    /// what answered was no health of a view. A published page opens only
    /// where this is the window's own user: the view shows its pages to
    /// that user alone, and a page is never opened for another.
    pub fn view_as(&self) -> Option<String> {
        #[derive(Deserialize)]
        struct Health {
            view: HealthView,
        }
        #[derive(Deserialize)]
        struct HealthView {
            #[serde(default, rename = "as")]
            acts_as: String,
        }
        let mut conn = self.connect(Some(CALL_TIMEOUT)).ok()?;
        conn.write_all(
            format!(
                "GET {}/health HTTP/1.1\r\nHost: {}\r\nUser-Agent: {CLIENT}\r\nAccept: application/json\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
                self.path, self.authority
            )
            .as_bytes(),
        )
        .and(conn.flush())
        .ok()?;
        let (status, mut body) = respond(conn).ok()?;
        if status != 200 {
            return None;
        }
        let bytes = read_bounded(&mut body, HEALTH_LIMIT).ok()?;
        serde_json::from_slice::<Health>(&bytes)
            .ok()
            .map(|health| health.view.acts_as)
    }

    /// The browser's URL for the page `hash` at this base address: the
    /// `/blobs/` route under it, on the view for Open and on the run base
    /// for run. The hash is what a note said, and goes into the URL's
    /// path: one that is no hex names no page, and opens nothing. Every
    /// URL made of an address stands under its path.
    pub fn page_url(&self, hash: &str) -> Option<String> {
        if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        Some(format!("{}{}/blobs/{hash}", self.origin(), self.path))
    }

    /// The browser's URL for the bead `id` at this base address: the
    /// `/beads/` route under it, for Open. The id is the yard's word, so
    /// every byte outside the unreserved set goes percent-encoded, and it
    /// stays one segment whatever it holds. An empty id opens nothing.
    pub fn bead_url(&self, id: &str) -> Option<String> {
        match id.is_empty() {
            true => None,
            false => Some(format!(
                "{}{}/beads/{}",
                self.origin(),
                self.path,
                encode_name(id)
            )),
        }
    }

    /// The browser's URL for the yard's telemetry page at this base
    /// address: the `/telemetry` route under it, for Open. The route is
    /// the view's own word and takes no argument, so it always opens.
    pub fn telemetry_url(&self) -> String {
        format!("{}{}/telemetry", self.origin(), self.path)
    }

    /// The browser's URL for the file `hash` under `name` at this base
    /// address: the `/blobs/<hash>/<name>` route on the view, for Open,
    /// which the browser saves under the name. The name is the sender's
    /// word, so every byte outside the unreserved set goes percent-encoded,
    /// and it stays one segment whatever it holds. An empty name opens the
    /// bare route, as a page does. A hash that is no hex names no file,
    /// and opens nothing.
    pub fn file_url(&self, hash: &str, name: &str) -> Option<String> {
        if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        match name.is_empty() {
            true => Some(format!("{}{}/blobs/{hash}", self.origin(), self.path)),
            false => Some(format!(
                "{}{}/blobs/{hash}/{}",
                self.origin(),
                self.path,
                encode_name(name)
            )),
        }
    }
}

/// A file's name for the `/blobs/<hash>/<name>` route: one segment,
/// whatever the sender gave; a value of a form goes the same way. The
/// unreserved bytes go as they are, every other byte percent-encoded, so no
/// `/`, `?`, `&` or `%` of it reaches the other side as anything but a byte
/// of it.
fn encode_name(name: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 15) as usize] as char);
            }
        }
    }
    out
}

impl Address {
    /// The sandbox origin's base address for the view at this base
    /// address: the view's host on the sandbox port, with no path: the
    /// edge's pick of a yard is the view's alone. A proxied
    /// second name is set as the run base instead.
    pub fn run_base(&self) -> Address {
        let authority = if self.host.contains(':') {
            format!("[{}]:{RUN_PORT}", self.host)
        } else {
            format!("{}:{RUN_PORT}", self.host)
        };
        Address {
            tls: self.tls,
            host: self.host.clone(),
            authority,
            port: RUN_PORT,
            path: String::new(),
        }
    }

    fn connect(&self, timeout: Option<Duration>) -> io::Result<Conn> {
        let mut last = io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} names no address", self.host),
        );
        let mut tcp = None;
        let addrs = (self.host.as_str(), self.port).to_socket_addrs()?;
        let addrs = in_order(&self.host, self.tls, addrs);
        if addrs.is_empty() && !self.tls {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "plain http did not resolve to a loopback address",
            ));
        }
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
                Ok(conn) => {
                    tcp = Some(conn);
                    break;
                }
                Err(err) => last = err,
            }
        }
        let Some(tcp) = tcp else {
            return Err(last);
        };
        tcp.set_read_timeout(timeout)?;
        tcp.set_write_timeout(Some(CALL_TIMEOUT))?;
        socket2::SockRef::from(&tcp).set_tcp_keepalive(
            &socket2::TcpKeepalive::new()
                .with_time(KEEPALIVE)
                .with_interval(KEEPALIVE_INTERVAL)
                .with_retries(KEEPALIVE_RETRIES),
        )?;
        if !self.tls {
            return Ok(Conn::Tcp(tcp));
        }
        let name = rustls::pki_types::ServerName::try_from(self.host.clone())
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
        let session = rustls::ClientConnection::new(tls()?, name).map_err(io::Error::other)?;
        Ok(Conn::Tls(Box::new(rustls::StreamOwned::new(session, tcp))))
    }
}

impl Address {
    /// The scheme and the host, with nothing after them.
    fn origin(&self) -> String {
        let scheme = if self.tls { "https" } else { "http" };
        format!("{scheme}://{}", self.authority)
    }
}

impl fmt::Display for Address {
    /// The address as it is typed, with no slash at its end: a yard at the
    /// edge is `https://my.yardr.dev/y/mac`, which the edge sends on to
    /// `/y/mac/` and which reads back as the same address.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.origin(), self.path)
    }
}

/// The addresses a host came to, in the order they are tried. Plain HTTP
/// may resolve only to loopback, so a changed hosts file cannot send a local
/// address and its token to another machine. `localhost` is `::1` and
/// `127.0.0.1`, and Windows lists `::1` first: a yard that listens on the
/// IPv4 loopback alone (yardr's listener does, and WSL2 passes its ports to
/// Windows' `localhost`) is refused at `::1` only after the system has sent
/// the SYN again, a second or two for each of the dozen calls a window opens
/// with. The IPv4 ones go first for that name; any other host keeps the
/// order it was given.
fn in_order(host: &str, tls: bool, addrs: impl Iterator<Item = SocketAddr>) -> Vec<SocketAddr> {
    let mut addrs: Vec<SocketAddr> = addrs
        .filter(|addr| tls || addr.ip().is_loopback())
        .collect();
    if host.eq_ignore_ascii_case("localhost") {
        addrs.sort_by_key(SocketAddr::is_ipv6);
    }
    addrs
}

/// How a server is trusted: by the roots this system trusts, read once.
/// yardr does no TLS itself, so what answers is the operator's proxy or
/// tunnel, with a certificate as any site has one.
pub(crate) fn tls() -> io::Result<Arc<rustls::ClientConfig>> {
    static CONFIG: OnceLock<std::result::Result<Arc<rustls::ClientConfig>, String>> =
        OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = rustls::RootCertStore::empty();
            let found = rustls_native_certs::load_native_certs();
            roots.add_parsable_certificates(found.certs);
            if roots.is_empty() {
                let why: Vec<String> = found.errors.iter().map(ToString::to_string).collect();
                return Err(format!(
                    "this system's root certificates could not be read: {}",
                    why.join("; ")
                ));
            }
            // The provider is named, not the process's default: gpui's tree
            // may bring another, and rustls then has no default to take.
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let mut config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|err| err.to_string())?
                .with_root_certificates(roots)
                .with_no_client_auth();
            // The requests are written out as HTTP/1.1.
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            Ok(Arc::new(config))
        })
        .clone()
        .map_err(io::Error::other)
}

/// One connection to a yard, whichever way it is reached.
enum Conn {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

enum EventSocket {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
}

/// A handle that shuts down an event stream while its reader is blocked.
/// Calls use their own connections and are not affected. It holds the
/// stream's own socket, so what is set on it is set on the stream.
///
/// The reader is woken whatever the yard does about it: a socket shut down
/// from another thread ends the read that waits on it on macOS and Linux,
/// and on Windows the read is cancelled besides, since the shutdown only
/// sends the FIN there and the read waits for the yard to answer it.
#[derive(Clone)]
pub struct EventStop(Arc<EventSocket>);

impl EventStop {
    pub fn stop(&self) {
        use std::net::Shutdown;

        match self.0.as_ref() {
            #[cfg(unix)]
            EventSocket::Unix(socket) => {
                let _ = socket.shutdown(Shutdown::Both);
            }
            EventSocket::Tcp(socket) => {
                let _ = socket.shutdown(Shutdown::Both);
                #[cfg(windows)]
                cancel_reads(socket);
            }
        }
    }
}

/// Cancels the read that waits on `socket`, whichever thread began it. The
/// stream's reader holds another handle of the socket than this one, since a
/// stop handle is a copy ([`Conn::event_stop`]); the cancel names the socket
/// and not the handle it was begun on. It runs after the shutdown, so that a
/// read begun after the cancel meets a socket that is shut down. A socket
/// with no read waiting is left as it was.
#[cfg(windows)]
fn cancel_reads(socket: &TcpStream) {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::IO::CancelIoEx;

    // SAFETY: the socket is open for as long as the borrow lasts. With no
    // OVERLAPPED named, CancelIoEx marks every I/O still pending on the
    // socket in this process, whichever thread began it, and does nothing
    // when none is.
    unsafe {
        CancelIoEx(socket.as_raw_socket() as HANDLE, std::ptr::null());
    }
}

impl Conn {
    fn event_stop(&self) -> io::Result<EventStop> {
        Ok(EventStop(Arc::new(match self {
            #[cfg(unix)]
            Conn::Unix(socket) => EventSocket::Unix(socket.try_clone()?),
            Conn::Tcp(socket) => EventSocket::Tcp(socket.try_clone()?),
            Conn::Tls(stream) => EventSocket::Tcp(stream.sock.try_clone()?),
        })))
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Conn::Unix(conn) => conn.read(buf),
            Conn::Tcp(conn) => conn.read(buf),
            Conn::Tls(conn) => conn.read(buf),
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Conn::Unix(conn) => conn.write(buf),
            Conn::Tcp(conn) => conn.write(buf),
            Conn::Tls(conn) => conn.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Conn::Unix(conn) => conn.flush(),
            Conn::Tcp(conn) => conn.flush(),
            Conn::Tls(conn) => conn.flush(),
        }
    }
}

/// Who a device's token is, as `GET /user/me` answers: in place of the
/// name a client on the yard's machine takes.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Me {
    /// The user every call is made as.
    pub user: String,
    /// The device's name.
    #[serde(default)]
    pub said_by: String,
    /// The yard's name.
    #[serde(default)]
    pub yard: String,
}

/// What a yard answers a pairing code with: the device's token, the one
/// time it is anywhere, and what `/user/me` says of it from then on.
#[derive(Clone, Deserialize)]
pub struct Paired {
    pub token: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub yard: String,
}

/// Whether `token` can stand in a request's head: one line of visible
/// characters, as a device's token is.
pub fn is_token(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic())
}

/// The refusal a broken sealed handshake ends in, and an answer that
/// does not open: the words the design names for a yard whose key the
/// app has pinned. `why` is for the log's reader, never the sentence:
/// nothing of it names a next step but these.
fn sealed_refusal(why: &str) -> Error {
    say(&format!("sealed call refused: {why}"));
    refused(
        "sealed",
        "The yard could not be reached sealed; update or pair again.",
    )
}

/// An inner answer's head as it travels sealed: its status and its
/// headers, told to the device alone. The request's head is written
/// the same way, as JSON beside its body.
#[derive(Deserialize)]
struct SealedHead {
    status: u16,
}

/// A sealed plaintext whole: the head as a length-prefixed JSON
/// block, then the body as it stands, as the yard joins and splits
/// it.
fn join_head(head: &[u8], body: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(4 + head.len() + body.len());
    plain.extend_from_slice(&(head.len() as u32).to_be_bytes());
    plain.extend_from_slice(head);
    plain.extend_from_slice(body);
    plain
}

/// [`join_head`] read back.
fn split_head(plain: &[u8]) -> std::result::Result<(&[u8], &[u8]), String> {
    if plain.len() < 4 {
        return Err("a sealed call with no head".to_string());
    }
    let n = u32::from_be_bytes(plain[..4].try_into().expect("a length's length")) as usize;
    if n > plain.len() - 4 {
        return Err(format!("a sealed head of {n} bytes in {}", plain.len()));
    }
    Ok((&plain[4..4 + n], &plain[4 + n..]))
}

enum BodyReadError {
    Read(io::Error),
    TooLong,
}

/// Reads at most `limit + 1` bytes, enough to tell whether an answer
/// exceeded its protocol bound without buffering the rest of it.
fn read_bounded(read: &mut impl Read, limit: usize) -> std::result::Result<Vec<u8>, BodyReadError> {
    let mut bytes = Vec::new();
    read.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(BodyReadError::Read)?;
    if bytes.len() > limit {
        return Err(BodyReadError::TooLong);
    }
    Ok(bytes)
}

/// The call reached the server, and the server said no: `message` is a
/// sentence for a person, shown, never read.
fn refused(code: &str, message: &str) -> Error {
    Error::Refused {
        code: code.to_string(),
        message: message.to_string(),
    }
}

/// The body's shape where the edge answers for no ready yard: the
/// router's noYard, a 403 of `{"error": "edge: <why>"}`. The yard's own
/// refusals carry `refused`, never this key.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EdgeError {
    error: String,
}

/// Where no yard is ready behind the edge, the edge's own 403: `status`
/// with a body of `{"error": "<sentence>"}` is the router's noYard for a
/// yard still building, stopped or failed, or a name of no yard of the
/// account. Anything else is none, and the caller's own arms run. Told by
/// which key the body carries, never by its prefix; one leading "edge: "
/// is the router's tag, not the person's words, and is stripped.
fn no_yard(status: u16, bytes: &[u8]) -> Option<Error> {
    if status != 403 {
        return None;
    }
    Some(refused("no_yard", &edge_sentence(bytes)?))
}

/// The sentence of an edge's `{"error": "<sentence>"}` body, with the one
/// leading "edge: " that is the router's tag and not the person's words
/// stripped. None where the body is no such object.
fn edge_sentence(bytes: &[u8]) -> Option<String> {
    let edge: EdgeError = serde_json::from_slice(bytes.trim_ascii()).ok()?;
    Some(
        edge.error
            .strip_prefix("edge: ")
            .unwrap_or(&edge.error)
            .to_string(),
    )
}

/// Where the edge answers a call for its link, not its yard: the router's
/// refuseCall. A 503 with `X-Edge-Refusal: away` where no link is up, a 504
/// where the yard gave no answer in time (with no refusal header), and a 429
/// with `X-Edge-Refusal: busy` past what the link holds, each with a body of
/// `{"error": "<sentence>"}`. Anything else is none, and the caller's own
/// arms run: a 503 of any other shape is the yard's own, while replacing.
/// Told by the status with its header and by which key the body carries,
/// never by the sentence's prefix; one leading "edge: " is the router's tag,
/// not the person's words, and is stripped.
fn edge_call_refusal(status: u16, refusal: Option<&str>, bytes: &[u8]) -> Option<Error> {
    let code = match status {
        503 if refusal.is_some_and(|r| r.eq_ignore_ascii_case("away")) => "away",
        504 => "no_answer",
        429 if refusal.is_some_and(|r| r.eq_ignore_ascii_case("busy")) => "busy",
        _ => return None,
    };
    Some(refused(code, &edge_sentence(bytes)?))
}

/// Where the edge answers a call larger than it carries: a device's call is
/// bounded to 1 MiB, and past it the router's readBody answers 413 with
/// `{"error": "<sentence>"}` before the call reaches any yard. Anything
/// else is none, and the caller's own arms run: the yard's own 413 is plain
/// text. Told by the status and by which key the body carries, never by the
/// sentence's prefix; one leading "edge: " is stripped, as `no_yard` strips
/// it.
fn edge_too_large(status: u16, bytes: &[u8]) -> Option<Error> {
    if status != 413 {
        return None;
    }
    Some(refused(TOO_LARGE, &edge_sentence(bytes)?))
}

/// Redeems a pairing code at a yard's address: one request with no token,
/// answered with the device's. The code is sent as it was typed; the yard
/// reads it without its dash and in either case.
pub fn pair(address: &Address, code: &str) -> Result<Paired> {
    pair_with(address, code, None, "", CALL_TIMEOUT, None)
}

/// As [`pair`], sealed: the code is redeemed inside a Noise
/// handshake to the yard's pinned channel public key (the pairing
/// QR's fourth field), under a device channel key made for that
/// yard, so neither the code nor the token it buys crosses readable.
/// The caller keeps the key pair: `device` is the private half it
/// made, and the public half the handshake proved is the yard's to
/// pin beside the token.
pub fn pair_sealed(
    address: &Address,
    code: &str,
    device: &[u8; 32],
    yard: &[u8; 32],
) -> Result<Paired> {
    pair_with(address, code, None, "", CALL_TIMEOUT, Some((device, yard)))
}

/// As [`pair_sealed`], at a hosted yard: the session token rides
/// beside the sealed code, naming which of the account's yards
/// where `edge_yard` names one.
pub fn pair_hosted_sealed(
    address: &Address,
    code: &str,
    session: &str,
    edge_yard: &str,
    device: &[u8; 32],
    yard: &[u8; 32],
) -> Result<Paired> {
    pair_with(
        address,
        code,
        Some(session),
        edge_yard,
        CALL_TIMEOUT,
        Some((device, yard)),
    )
}

/// As [`pair`], at a hosted yard: the session token rides beside the code,
/// which the edge checks before the code reaches the yard, naming which
/// of the account's yards where `edge_yard` names one; empty is the
/// account's own yard, and no header rides then. The window redeems no code
/// plain at an edge any more, since the edge would read the code and the
/// token (a QR's key seals it, or the PAKE, [`pair_hosted_pake`]): this
/// stays for the tests of what the edge itself refuses.
#[cfg(test)]
pub fn pair_hosted(
    address: &Address,
    code: &str,
    session: &str,
    edge_yard: &str,
) -> Result<Paired> {
    pair_with(address, code, Some(session), edge_yard, CALL_TIMEOUT, None)
}

/// A pairing code that was typed or read aloud, redeemed at a hosted yard
/// through a PAKE (`pake.rs`), where no QR gave this device the yard's
/// key: the device and the yard run SPAKE2 on the code in three posts of
/// the pairing path, and the device's channel key and the yard's cross
/// under the key the run derives. The session token rides beside each
/// step as it does beside any hosted pairing, and the edge that relays them
/// reads no code, no token, no key and no answer, and gets one guess at
/// the code a run and no test of a recorded one. That holds only where
/// the code itself never crossed the edge: a code the edge handed out, as
/// it does a member's, is known to it, and a member is sealed by the
/// operator's QR alone. The yard's key is the one its sealed answer
/// carries, which the device pins as a QR's is pinned, so `device` is the
/// key pair made for this yard, whose public half the yard records. The
/// device sends nothing that holds its key until the yard has shown it
/// holds the code, and no plain redemption follows a refusal: a yard that
/// takes no run, because it holds no channel key or is older than the
/// PAKE, is said so with the code unspent.
pub fn pair_hosted_pake(
    address: &Address,
    code: &str,
    session: &str,
    edge_yard: &str,
    device: &e2e::ChannelKey,
) -> Result<(Paired, [u8; 32])> {
    pair_pake_with(address, code, session, edge_yard, device, CALL_TIMEOUT)
}

/// A step of a PAKE redemption as the yard answers it: the fields each
/// step names, base64url without padding, and nothing else.
#[derive(Deserialize)]
struct PakeSaid {
    pake: PakeStep,
}

#[derive(Deserialize)]
struct PakeStep {
    step: String,
    #[serde(default)]
    session: String,
    #[serde(default)]
    msg: String,
    #[serde(default)]
    confirm: String,
    #[serde(default)]
    answer: String,
}

/// What a PAKE run's sealed answer holds: the pairing's answer, with the
/// yard's channel public key beside it for the device to pin.
#[derive(Deserialize)]
struct PakeAnswer {
    #[serde(flatten)]
    paired: Paired,
    channel_key: String,
}

fn pair_pake_with(
    address: &Address,
    code: &str,
    session: &str,
    edge_yard: &str,
    device: &e2e::ChannelKey,
    timeout: Duration,
) -> Result<(Paired, [u8; 32])> {
    let b64 = &base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let unread = || Error::Protocol("the pairing: a message of no shape".into());
    let step = |ask: Value, expected: &'static str| {
        pake_step(address, session, edge_yard, timeout, ask, expected)
    };
    // A code that is no code is refused before anything is sent, and it
    // is still good: the run starts from the cleaned code.
    let (first, opening) = pake::start(code).map_err(pake_failure)?;
    let exchange = step(
        json!({"pake": {"step": "start", "msg": b64.encode(first)}}),
        "exchange",
    )?;
    let second = b64.decode(&exchange.msg).map_err(|_| unread())?;
    let confirming = opening.finish(&second).map_err(pake_failure)?;
    let confirmed = step(
        json!({"pake": {
            "step": "confirm",
            "session": exchange.session,
            "confirm": b64.encode(confirming.confirmation()),
        }}),
        "confirmed",
    )?;
    // From here the yard has shown it holds the code, or nothing is sent.
    let verified = confirming
        .verify(&b64.decode(&confirmed.confirm).map_err(|_| unread())?)
        .map_err(pake_failure)?;
    let key = verified.seal_key(&device.public).map_err(pake_failure)?;
    let done = step(
        json!({"pake": {
            "step": "finish",
            "session": exchange.session,
            "key": b64.encode(key),
        }}),
        "done",
    )?;
    let sealed = b64.decode(&done.answer).map_err(|_| unread())?;
    let answer = verified.open_answer(&sealed).map_err(pake_failure)?;
    let answer: PakeAnswer = serde_json::from_slice(&answer)
        .map_err(|err| Error::Protocol(format!("the pairing: {err}")))?;
    if !is_token(&answer.paired.token) {
        return Err(Error::Protocol(
            "the pairing: no token in the answer".into(),
        ));
    }
    let yard = e2e::parse_channel_public(&answer.channel_key)
        .map_err(|why| Error::Protocol(format!("the pairing: the yard's channel key: {why}")))?;
    Ok((answer.paired, yard))
}

/// One step of a PAKE run: its post, and the yard's answer read as the
/// step `expected`. A refusal reads in the words of any redemption's, but
/// for a 400, which this form gives its own: at the start it is a yard that
/// takes no run (no channel key to exchange, or older than the PAKE), and
/// after it a run that is no longer live (ran out, or another began), and
/// neither spends the code or counts a try.
fn pake_step(
    address: &Address,
    session: &str,
    edge_yard: &str,
    timeout: Duration,
    ask: Value,
    expected: &'static str,
) -> Result<PakeStep> {
    let (status, mut reply) =
        pair_post(address, &ask.to_string(), Some(session), edge_yard, timeout)?;
    match status {
        200 => {
            let bytes = read_bounded(&mut reply, PAIR_ANSWER_LIMIT).map_err(|err| match err {
                BodyReadError::Read(err) => slow_or_down(err, false),
                BodyReadError::TooLong => {
                    Error::Protocol("the pairing answer is longer than the yard carries".into())
                }
            })?;
            let said: PakeSaid = serde_json::from_slice(&bytes)
                .map_err(|err| Error::Protocol(format!("the pairing: {err}")))?;
            match said.pake.step == expected {
                true => Ok(said.pake),
                false => Err(Error::Protocol(format!(
                    "the pairing: a step {:?} where {expected:?} was due",
                    said.pake.step
                ))),
            }
        }
        400 if expected == "exchange" => Err(refused(
            "no_pake",
            "This yard takes no typed code sealed: it holds no channel key, or is older than that. Update yardr on the yard, or paste the full pairing QR its operator opens on the yard's own screen. Nothing was spent, and the code is still good.",
        )),
        400 => Err(refused(
            "pake_over",
            "The run to pair this device ran out, or another began, before it finished. Nothing was spent: try the code again.",
        )),
        _ => Err(pair_refusal(status, &mut reply, true)
            .unwrap_or_else(|| Error::Protocol(format!("the pairing: status {status}")))),
    }
}

/// What a failed step of the device's half of a run is said as: no code,
/// a yard that did not show it holds the code, or a message of no shape.
/// `why` of the last is for the log's reader, never the sentence.
fn pake_failure(err: pake::Error) -> Error {
    match err {
        pake::Error::NoCode => refused("no_code", &err.to_string()),
        pake::Error::Unconfirmed => {
            say("typed code refused: the yard's confirmation does not hold");
            refused(
                "unconfirmed",
                "The answer did not show it came from the yard that holds the code. Nothing was sent on, and the code is not spent. Check the address, then try the code again.",
            )
        }
        pake::Error::Broken(why) => {
            say(&format!("typed code refused: {why}"));
            Error::Protocol(format!("the pairing: {why}"))
        }
    }
}

fn pair_with(
    address: &Address,
    code: &str,
    session: Option<&str>,
    edge_yard: &str,
    timeout: Duration,
    sealed: Option<(&[u8; 32], &[u8; 32])>,
) -> Result<Paired> {
    // A sealed redemption carries the code inside its handshake, and
    // is opened by it on the way back; a plain one carries the code
    // as it was typed. The opening lives until the answer is opened.
    let (body, opening) = match sealed {
        Some((device, yard)) => {
            let (first, opening) = e2e::start_pairing(device, yard, code)
                .map_err(|why| Error::Protocol(format!("the pairing: {why}")))?;
            (
                json!({ "sealed": base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(first) })
                    .to_string(),
                Some(opening),
            )
        }
        None => (json!({ "code": code }).to_string(), None),
    };
    let sealed_pair = opening.is_some();
    let (status, mut reply) = pair_post(address, &body, session, edge_yard, timeout)?;
    match status {
        200 => {
            let bytes = read_bounded(&mut reply, PAIR_ANSWER_LIMIT).map_err(|err| match err {
                BodyReadError::Read(err) => slow_or_down(err, false),
                BodyReadError::TooLong => {
                    Error::Protocol("the pairing answer is longer than the yard carries".into())
                }
            })?;
            // A sealed answer is opened with the device key that
            // asked: its Paired JSON, readable by this device alone.
            let bytes = match opening {
                Some(opening) => {
                    #[derive(Deserialize)]
                    struct Sealed {
                        sealed: String,
                    }
                    let sealed: Sealed = serde_json::from_slice(&bytes)
                        .map_err(|err| Error::Protocol(format!("the pairing: {err}")))?;
                    let reply = base64::engine::general_purpose::URL_SAFE_NO_PAD
                        .decode(sealed.sealed)
                        .map_err(|_| {
                            Error::Protocol("the pairing: a sealed answer of no shape".into())
                        })?;
                    opening
                        .open_answer(&reply)
                        .map_err(|why| Error::Protocol(format!("the pairing: {why}")))?
                }
                None => bytes,
            };
            let paired: Paired = serde_json::from_slice(&bytes)
                .map_err(|err| Error::Protocol(format!("the pairing: {err}")))?;
            if !is_token(&paired.token) {
                return Err(Error::Protocol(
                    "the pairing: no token in the answer".into(),
                ));
            }
            Ok(paired)
        }
        // A sealed redemption the yard would not open: the key it
        // was sealed to is not this yard's, and no code was read.
        400 if sealed_pair => Err(sealed_refusal("the yard refused the pairing handshake")),
        400 => Err(refused(
            "no_code",
            "That is no code: a code is eight letters and digits, as the yard printed them.",
        )),
        _ => Err(pair_refusal(status, &mut reply, session.is_some())
            .unwrap_or_else(|| Error::Protocol(format!("the pairing: status {status}")))),
    }
}

/// One POST of the pairing path, as every form of a redemption sends it: no
/// credential of the device's, the session token beside the body where the
/// yard is a hosted one, naming which of the account's yards where
/// `edge_yard` names one. The edge's own refusal of a session it does not
/// know is read here, since the code never reached the yard; any other
/// status is the caller's, with its body unread.
fn pair_post(
    address: &Address,
    body: &str,
    session: Option<&str>,
    edge_yard: &str,
    timeout: Duration,
) -> Result<(u16, Body)> {
    // A pairing is no read: a timed out one may already have made the
    // device, unless the connect gave up, which sent nothing.
    let mut conn = address
        .connect(Some(timeout))
        .map_err(|err| connect_error(err.into(), false))?;
    let edge = session
        .filter(|session| is_token(session))
        .map(|session| format!("X-Edge-Token: {session}\r\n"))
        .unwrap_or_default();
    let named = if is_token(edge_yard) {
        format!("X-Edge-Yard: {edge_yard}\r\n")
    } else {
        String::new()
    };
    conn.write_all(
        format!(
            "POST {}/user/pair HTTP/1.1\r\nHost: {}\r\nX-Yardr-Client: {CLIENT}\r\n{edge}{named}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            address.path,
            address.authority,
            body.len()
        )
        .as_bytes(),
    )
    .map_err(|err| slow_or_down(err, false))?;
    conn.flush().map_err(|err| slow_or_down(err, false))?;
    let (status, refuser, reply) = respond_call(conn).map_err(|err| slow_error(err, false))?;
    if status == 401 && refuser == Refuser::Edge {
        return Err(refused(
            "no_session",
            "Sign in first: the edge does not know this session, and the code never reached the yard. Then pair this device with the code.",
        ));
    }
    Ok((status, reply))
}

/// What the yard says to a pairing's code in any form of it, in the words
/// of the plain redemption: not the code (counted), the code right and
/// used, no pairing open. None for any other status, which each form reads
/// as its own. Through the edge a 403 is the router's noYard where no yard
/// is ready, told from the yard's wrong code by the body's shape.
fn pair_refusal(status: u16, reply: &mut Body, through_edge: bool) -> Option<Error> {
    match status {
        403 => {
            // Through the edge, a 403 is the router's noYard where no
            // yard is ready, told from the yard's wrong code by the
            // body's shape; of any other shape today's arm runs. The
            // router's refusal of a code opened for another account's
            // session has that shape too, and reads through here in its
            // own sentence, which says the code is spent.
            if through_edge {
                let bytes = match read_bounded(reply, PAIR_ANSWER_LIMIT) {
                    Ok(bytes) => bytes,
                    Err(BodyReadError::Read(err)) => return Some(slow_or_down(err, false)),
                    Err(BodyReadError::TooLong) => Vec::new(),
                };
                if let Some(edge) = no_yard(status, &bytes) {
                    return Some(edge);
                }
            }
            Some(refused(
                "wrong_code",
                "That is not the code. The yard counts a wrong one, and the fifth ends the pairing.",
            ))
        }
        409 => Some(refused(
            "not_added",
            "The code was right and is used up, but the yard could not add the device. Its operator opens another pairing.",
        )),
        401 | 404 => Some(refused(
            "no_pairing",
            "No pairing is open at this yard: none was opened, or the code was used, ran out or was ended. Its operator opens one: yardr user device pair <user> <device>",
        )),
        _ => None,
    }
}

/// What the edge answers a member's request for a pairing with: the code
/// the yard gave, which the same session redeems with [`pair_hosted`], and
/// whom it is for. The yard names the user, never the request.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Opened {
    pub code: String,
    /// The yard user the pairing is for: the one the yard maps the member's
    /// address to.
    #[serde(default)]
    pub user: String,
    /// The name the new device is given at the yard.
    #[serde(default)]
    pub device: String,
}

/// What a request for a pairing is told where nothing answers it as the
/// edge's own: the edge passed it on and the yard has no such path, as an
/// edge from before the call does.
#[cfg(test)]
const NO_DOOR: &str = "This edge does not open a pairing for a member from the app yet.";

/// Asks the edge to open a pairing for a new device of the member's own,
/// at a yard of another account that the account is a member of. The
/// session rides beside the request and is the whole of who asks: the edge
/// checks the membership and opens the pairing for the yard user the yard
/// maps this member to, never for one the request names. The code it
/// answers is good once, for ten minutes, and in this session alone:
/// [`pair_hosted`] with the same session redeems it, and another account's
/// session that presents it is refused, and spends it. `edge_yard` is
/// `owner/yard`, as every call to a member yard names it, and `device` the
/// name the new device is given.
#[cfg(test)]
pub fn open_pairing_hosted(
    address: &Address,
    session: &str,
    edge_yard: &str,
    device: &str,
) -> Result<Opened> {
    open_pairing_with(address, session, edge_yard, device, CALL_TIMEOUT)
}

#[cfg(test)]
fn open_pairing_with(
    address: &Address,
    session: &str,
    edge_yard: &str,
    device: &str,
    timeout: Duration,
) -> Result<Opened> {
    if !is_token(session) {
        return Err(refused(
            "no_session",
            "Sign in first: there is no session to open a pairing as. Then pair this device.",
        ));
    }
    let body = json!({ "device": device }).to_string();
    // Opening a pairing is no read: a timed out request may already have
    // opened it, unless the connect gave up, which sent nothing.
    let mut conn = address
        .connect(Some(timeout))
        .map_err(|err| connect_error(err.into(), false))?;
    let named = if is_token(edge_yard) {
        format!("X-Edge-Yard: {edge_yard}\r\n")
    } else {
        String::new()
    };
    conn.write_all(
        format!(
            "POST {}/user/pairing HTTP/1.1\r\nHost: {}\r\nX-Yardr-Client: {CLIENT}\r\nX-Edge-Token: {session}\r\n{named}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            address.path,
            address.authority,
            body.len()
        )
        .as_bytes(),
    )
    .map_err(|err| slow_or_down(err, false))?;
    conn.flush().map_err(|err| slow_or_down(err, false))?;
    let (status, refuser, mut reply) = respond_call(conn).map_err(|err| slow_error(err, false))?;
    if status == 401 {
        // The edge's own 401 is its session check. Any other was the
        // yard's or a gateway's, to which the edge passed on a path it
        // does not answer.
        return Err(match refuser {
            Refuser::Edge => refused(
                "no_session",
                "Sign in first: the edge does not know this session. Then pair this device.",
            ),
            Refuser::Yard | Refuser::Other => refused("no_door", NO_DOOR),
        });
    }
    let mut bytes = Vec::new();
    reply
        .read_to_end(&mut bytes)
        .map_err(|err| slow_or_down(err, false))?;
    match status {
        200 => {
            let opened: Opened = serde_json::from_slice(&bytes)
                .map_err(|err| Error::Protocol(format!("the pairing's opening: {err}")))?;
            if !is_token(&opened.code) {
                return Err(Error::Protocol(
                    "the pairing's opening: no code in the answer".into(),
                ));
            }
            Ok(opened)
        }
        404 | 405 => Err(refused("no_door", NO_DOOR)),
        // A yard that holds a pairing open already: the edge says whose, in
        // its own words.
        409 => Err(refused(
            "pairing_open",
            &edge_sentence(&bytes).unwrap_or_else(|| {
                "The yard has a pairing open. Try again in a few minutes.".to_string()
            }),
        )),
        _ => {
            if status == 403
                && let Some(edge) = no_yard(status, &bytes)
            {
                return Err(edge);
            }
            if matches!(status, 503 | 504 | 429)
                && let Some(edge) = edge_call_refusal(status, reply.refusal.as_deref(), &bytes)
            {
                return Err(edge);
            }
            // Any other refusal the edge words itself is shown as it comes.
            match edge_sentence(&bytes) {
                Some(sentence) if status >= 400 => Err(refused("refused", &sentence)),
                _ => Err(Error::Protocol(format!(
                    "the pairing's opening: status {status}"
                ))),
            }
        }
    }
}

/// What signing in at the edge answers: the session token, kept as the
/// device's is, the account it signed in as, and the handle Kratos gives
/// that account. The handle tells an own yard from another account's where
/// a hosted yard names `Handle/Name`.
#[derive(Clone, PartialEq)]
pub struct SignedIn {
    pub session: String,
    pub account: String,
    pub handle: String,
}

/// The session is a credential: it is in no log and no error.
impl fmt::Debug for SignedIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedIn")
            .field("account", &self.account)
            .field("handle", &self.handle)
            .finish_non_exhaustive()
    }
}

/// A yard of another account, one the account is a member of, as the edge
/// names it in `X-Edge-Yard`: its owner's handle, a slash and the yard's
/// name. None for any other name: the account's own yard's, or a slash with
/// a part missing, a third part, or a space.
pub fn member_yard(edge_yard: &str) -> Option<(&str, &str)> {
    let named = edge_yard.trim();
    if named.contains(char::is_whitespace) {
        return None;
    }
    let mut parts = named.split('/');
    let (owner, yard, end) = (parts.next()?, parts.next()?, parts.next());
    match end.is_some() || owner.is_empty() || yard.is_empty() {
        true => None,
        false => Some((owner, yard)),
    }
}

/// The name the edge's yard `named` is kept under. A yard of another
/// account stays `owner/yard`; one spelled with the account's own handle is
/// the account's own yard, kept by its bare name, so the list never calls a
/// yard of its own another's. Empty handle keeps what was named: with no
/// handle there is nothing to tell it by.
pub fn kept_edge_yard(named: &str, handle: &str) -> String {
    let named = named.trim();
    let handle = handle.trim();
    match member_yard(named) {
        Some((owner, yard)) if !handle.is_empty() && owner == handle => yard.to_string(),
        _ => named.to_string(),
    }
}

/// The edge's sentence, in its 403, for a pick that names no yard the
/// account holds. A yard of another account is the account's while its
/// membership is active, so this is also the answer to a member the owner
/// removed, before any yard is reached.
pub const HOLDS_NO_YARD: &str = "the account holds no yard of that name";

/// Signs the Kratos account in at the edge's `/kratos` path, with the API
/// flow a native client uses: one flow is opened, and the password method
/// answers it. The password goes to the typed address alone: the flow's
/// own action is not followed anywhere else, and no redirect is. A
/// refused sign-in names signing in, never pairing: the code is another
/// road. The password is in the request's body and in nothing else: no
/// error and no log.
pub fn sign_in(address: &Address, email: &str, password: &str) -> Result<SignedIn> {
    let flow = login_flow(address)?;
    match submit_login(address, &flow, email, password) {
        // A flow the edge forgot meanwhile is opened once more; one that
        // is forgotten twice is said, not tried a third time.
        Err(Error::Refused { code, .. }) if code == EXPIRED_FLOW => {
            let flow = login_flow(address)?;
            match submit_login(address, &flow, email, password) {
                Err(Error::Refused { code, .. }) if code == EXPIRED_FLOW => Err(refused(
                    "bad_sign_in",
                    "The sign-in expired before it was sent. Sign in again.",
                )),
                answered => answered,
            }
        }
        answered => answered,
    }
}

/// A submitted flow the edge forgot: answered once more with a new flow,
/// and never shown.
const EXPIRED_FLOW: &str = "expired_flow";

/// Opens a login flow at the edge's `/kratos` path: its id, which the
/// password answers.
fn login_flow(address: &Address) -> Result<String> {
    let mut conn = address
        .connect(Some(CALL_TIMEOUT))
        .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    conn.write_all(
        format!(
            "GET {}/kratos/self-service/login/api HTTP/1.1\r\nHost: {}\r\nX-Yardr-Client: {CLIENT}\r\nAccept: application/json\r\nConnection: close\r\n\r\n",
            address.path, address.authority
        )
        .as_bytes(),
    )
    .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    conn.flush()
        .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    let (status, mut reply) = respond(conn).map_err(|err| no_sign_in(address, &err.to_string()))?;
    if status != 200 {
        return Err(no_sign_in(address, &format!("status {status}")));
    }
    let mut bytes = Vec::new();
    reply
        .read_to_end(&mut bytes)
        .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    let flow: Value = serde_json::from_slice(&bytes)
        .map_err(|_| no_sign_in(address, "an answer that cannot be read"))?;
    flow["id"]
        .as_str()
        .filter(|id| is_token(id))
        .map(str::to_string)
        .ok_or_else(|| no_sign_in(address, "an answer with no flow"))
}

/// Answers the flow with the password method: the session token and the
/// account, the flow expired meanwhile, or the refusal in Kratos's words.
/// The submit goes to the typed address with the flow's id: the flow's own
/// action names the same URL by the edge's shape, and is not read for
/// where to send the password.
fn submit_login(address: &Address, flow: &str, email: &str, password: &str) -> Result<SignedIn> {
    let body = json!({
        "method": "password",
        "identifier": email,
        "password": password,
    })
    .to_string();
    let mut conn = address
        .connect(Some(CALL_TIMEOUT))
        .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    conn.write_all(
        format!(
            "POST {}/kratos/self-service/login?flow={flow} HTTP/1.1\r\nHost: {}\r\nX-Yardr-Client: {CLIENT}\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            address.path,
            address.authority,
            body.len()
        )
        .as_bytes(),
    )
    .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    conn.flush()
        .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    let (status, mut reply) = respond(conn).map_err(|err| no_sign_in(address, &err.to_string()))?;
    let mut bytes = Vec::new();
    reply
        .read_to_end(&mut bytes)
        .map_err(|err| no_sign_in(address, &format!("nothing answers ({err})")))?;
    match status {
        200 => {
            let answered: Value = serde_json::from_slice(&bytes)
                .map_err(|_| no_sign_in(address, "an answer that cannot be read"))?;
            let session = answered["session_token"]
                .as_str()
                .filter(|session| is_token(session))
                .ok_or_else(|| no_sign_in(address, "an answer with no session token"))?;
            let traits = &answered["session"]["identity"]["traits"];
            let account = [traits["email"].as_str(), traits["handle"].as_str()]
                .into_iter()
                .flatten()
                .map(str::trim)
                .find(|held| !held.is_empty())
                .map(|held| held.lines().next().unwrap_or_default().trim().to_string())
                .filter(|held| !held.is_empty())
                .unwrap_or_else(|| email.to_string());
            let handle = traits["handle"]
                .as_str()
                .map(str::trim)
                .filter(|held| !held.is_empty())
                .map(|held| held.lines().next().unwrap_or_default().trim().to_string())
                .filter(|held| !held.is_empty())
                .unwrap_or_default();
            Ok(SignedIn {
                session: session.to_string(),
                account,
                handle,
            })
        }
        400 => {
            let why = kratos_errors(&bytes)
                .first()
                .cloned()
                .unwrap_or_else(|| "the edge refused it with no reason".to_string());
            Err(refused(
                "bad_sign_in",
                &format!(
                    "The sign-in failed: {why}. Check the email and password, and sign in again."
                ),
            ))
        }
        410 => Err(refused(EXPIRED_FLOW, "The login flow expired.")),
        _ => Err(no_sign_in(address, &format!("status {status}"))),
    }
}

/// No sign-in answers there at all: nothing listens, it is no edge, or its
/// answer cannot be read. `why` is what was found, in a few words.
fn no_sign_in(address: &Address, why: &str) -> Error {
    refused(
        "no_sign_in",
        &format!("No sign-in answers at {address}: {why}. Check the origin, and sign in again."),
    )
}

/// What a refused login flow says: its messages, then each field's, in
/// Kratos's words.
fn kratos_errors(bytes: &[u8]) -> Vec<String> {
    let Ok(flow) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    let mut errors: Vec<String> = flow["ui"]["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|message| message["text"].as_str())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .collect();
    errors.extend(
        flow["ui"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|node| {
                node["messages"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
            })
            .filter_map(|message| message["text"].as_str())
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string),
    );
    errors
}

/// Reads the file a site has at `path`, which is no yard: one `GET` with
/// no token, as yardr's installer is fetched (fetch.rs). A status that is not
/// 200 is given with no bytes, and the site is not followed anywhere else:
/// a redirect is such a status. A file longer than `most` bytes is not
/// read to its end.
pub fn read(address: &Address, path: &str, most: u64) -> Result<(u16, Vec<u8>)> {
    let mut conn = address.connect(Some(CALL_TIMEOUT))?;
    conn.write_all(
        format!(
            "GET {}{path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {CLIENT}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
            address.path, address.authority
        )
        .as_bytes(),
    )?;
    conn.flush()?;
    let (status, reply) = respond(conn)?;
    if status != 200 {
        return Ok((status, Vec::new()));
    }
    let mut bytes = Vec::new();
    reply.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > most {
        return Err(Error::Protocol(format!(
            "{path} is longer than {most} bytes"
        )));
    }
    Ok((status, bytes))
}

/// Posts `body`, a JSON text, to `path` at a site that is no yard, and gives
/// the status it answers with ([`post_plain`]).
pub fn post_json(address: &Address, path: &str, body: &str) -> Result<u16> {
    let conn = post_plain(address, path, "application/json", body, CALL_TIMEOUT)?;
    let (status, _) = respond(conn).map_err(|err| slow_error(err, false))?;
    Ok(status)
}

/// The most that is read of an answer to a sign-up's calls.
const SIGN_UP_MOST: u64 = 64 * 1024;

/// What the edge answered a sign-up that is started.
#[derive(Clone, PartialEq)]
pub enum SignUpStart {
    /// Taken: a code is mailed, unless the address has an account already,
    /// which the edge does not tell apart. `signup` is its name of this
    /// sign-up, and the code is good for `minutes`.
    Code { signup: String, minutes: u64 },
    /// Taken by an edge from before the code: it mails a link, whose page
    /// sets the password.
    Link,
    /// The handle or the email has the wrong shape.
    Shape,
    /// An account has the handle.
    Taken,
    /// Too many tries, and how long to wait where the edge says.
    TooMany(Option<Duration>),
    /// It did not finish, and may have been taken all the same.
    Unfinished,
}

/// The sign-up's name ends it, together with the code: it is in no log and
/// no error.
impl fmt::Debug for SignUpStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SignUpStart::Code { minutes, .. } => f
                .debug_struct("Code")
                .field("minutes", minutes)
                .finish_non_exhaustive(),
            SignUpStart::Link => f.write_str("Link"),
            SignUpStart::Shape => f.write_str("Shape"),
            SignUpStart::Taken => f.write_str("Taken"),
            SignUpStart::TooMany(wait) => f.debug_tuple("TooMany").field(wait).finish(),
            SignUpStart::Unfinished => f.write_str("Unfinished"),
        }
    }
}

/// What the edge answered a sign-up that is ended with its code and a
/// password.
#[derive(Clone, Debug, PartialEq)]
pub enum SignUpEnd {
    /// The account is made: it is signed in to next.
    Made,
    /// The code is not six digits, or a part is missing.
    Shape,
    WrongCode,
    /// The code is good no longer, or the account has a password already.
    Ended,
    /// The code is right and the password is not taken, in Kratos's words.
    /// The same code goes with the next one.
    Password(String),
    /// Too many tries, and how long to wait where the edge says.
    TooMany(Option<Duration>),
    /// A step failed, and the account may be made all the same.
    Unfinished,
}

/// Asks the edge to mail a code to `email`, for an account named `handle`.
/// `last` is the name of the sign-up before this one, where there is one: it
/// shows that the handle that one holds is the asker's own. An edge from
/// before the code answers the JSON with a page, and is sent its form
/// ([`sign_up`]).
///
/// Each call of a sign-up is sent once. One that went out and got no answer
/// that can be read may have been taken, however the answer was lost, so
/// that is [`Error::Slow`] with `sent`. No error names what was sent.
pub fn sign_up_start(
    address: &Address,
    handle: &str,
    email: &str,
    last: Option<&str>,
) -> Result<SignUpStart> {
    sign_up_start_with(address, handle, email, last, CALL_TIMEOUT)
}

/// [`sign_up_start`], waiting `limit` for each answer.
fn sign_up_start_with(
    address: &Address,
    handle: &str,
    email: &str,
    last: Option<&str>,
    limit: Duration,
) -> Result<SignUpStart> {
    let mut body = json!({"handle": handle, "email": email});
    if let Some(last) = last {
        body["signup"] = json!(last);
    }
    let answer = sign_up_call(address, "/signup", &body, limit)?;
    Ok(match (answer.status, answer.word()) {
        (200, _) => match (answer.text("signup"), answer.body["minutes"].as_u64()) {
            (Some(signup), Some(minutes)) => SignUpStart::Code {
                signup: signup.to_string(),
                minutes,
            },
            _ => return Err(LOST),
        },
        (400, _) if answer.body.is_null() => match sign_up(address, handle, email, limit)? {
            200 => SignUpStart::Link,
            400 => SignUpStart::Shape,
            409 => SignUpStart::Taken,
            // Its page says an hour.
            429 => SignUpStart::TooMany(Some(Duration::from_secs(60 * 60))),
            503 => SignUpStart::Unfinished,
            status => return Err(Error::Protocol(format!("status {status}"))),
        },
        (400, _) => SignUpStart::Shape,
        (409, Some("handle-taken")) => SignUpStart::Taken,
        (429, _) => SignUpStart::TooMany(answer.wait),
        (500.., _) => SignUpStart::Unfinished,
        (status, _) => return Err(Error::Protocol(format!("status {status}"))),
    })
}

/// Ends the sign-up the edge calls `signup` with the code it mailed and the
/// password the account is to have. It gives no session: the account is
/// signed in to next ([`sign_in`]). Sent as [`sign_up_start`] is.
pub fn sign_up_end(
    address: &Address,
    signup: &str,
    code: &str,
    password: &str,
) -> Result<SignUpEnd> {
    sign_up_end_with(address, signup, code, password, CALL_TIMEOUT)
}

/// [`sign_up_end`], waiting `limit` for the answer.
fn sign_up_end_with(
    address: &Address,
    signup: &str,
    code: &str,
    password: &str,
    limit: Duration,
) -> Result<SignUpEnd> {
    let body = json!({"signup": signup, "code": code, "password": password});
    let answer = sign_up_call(address, "/signup/code", &body, limit)?;
    Ok(match (answer.status, answer.word()) {
        (200, _) if answer.text("status") == Some("made") => SignUpEnd::Made,
        (200, _) => return Err(LOST),
        (400, Some(_)) => SignUpEnd::Shape,
        (403, Some("wrong-code")) => SignUpEnd::WrongCode,
        (410, Some("ended")) => SignUpEnd::Ended,
        (422, Some("password")) => {
            let why = answer.text("why").and_then(|why| why.lines().next());
            SignUpEnd::Password(why.unwrap_or_default().trim().to_string())
        }
        (429, _) => SignUpEnd::TooMany(answer.wait),
        (500.., _) => SignUpEnd::Unfinished,
        (status, _) => return Err(Error::Protocol(format!("status {status}"))),
    })
}

/// A call that went out and whose answer was lost.
const LOST: Error = Error::Slow {
    idempotent: false,
    sent: true,
};

/// The edge's answer to a call of a sign-up. The body is null where it is
/// not JSON.
struct SignUpAnswer {
    status: u16,
    wait: Option<Duration>,
    body: Value,
}

impl SignUpAnswer {
    fn text(&self, key: &str) -> Option<&str> {
        let text = self.body[key].as_str()?.trim();
        (!text.is_empty()).then_some(text)
    }

    /// The word a refusal goes by.
    fn word(&self) -> Option<&str> {
        self.text("error")
    }
}

/// Posts a call of a sign-up, which takes no session, and reads its answer.
fn sign_up_call(
    address: &Address,
    path: &str,
    body: &Value,
    limit: Duration,
) -> Result<SignUpAnswer> {
    let conn = post_plain(address, path, "application/json", &body.to_string(), limit)?;
    let (status, reply) = respond(conn).map_err(|_| LOST)?;
    let wait = reply.wait;
    let mut bytes = Vec::new();
    reply
        .take(SIGN_UP_MOST)
        .read_to_end(&mut bytes)
        .map_err(|_| LOST)?;
    Ok(SignUpAnswer {
        status,
        wait,
        body: serde_json::from_slice(&bytes).unwrap_or_default(),
    })
}

/// Posts the sign-up page's own form, for an edge from before the code: the
/// password is set by the link it mails. The status is the answer and the
/// page is not read: 200 is made, or an address that has an account already.
fn sign_up(address: &Address, handle: &str, email: &str, limit: Duration) -> Result<u16> {
    let body = format!(
        "handle={}&email={}",
        encode_name(handle),
        encode_name(email)
    );
    let conn = post_plain(
        address,
        "/signup",
        "application/x-www-form-urlencoded",
        &body,
        limit,
    )?;
    let (status, _) = respond(conn).map_err(|_| LOST)?;
    Ok(status)
}

/// Sends `body`, of the type `kind`, to `path` at a site that is no yard, or
/// at the edge's own pages: one request with no token and none of the
/// headers a yard's or an edge's carry, as [`read`] asks for a file. A
/// redirect is not followed: it is a status like another. The post is asked once, since the site may have taken it when
/// the answer is slow ([`Error::Slow`] says whether the request went out).
/// Each step, the answer too, is waited for as long as `limit`.
fn post_plain(
    address: &Address,
    path: &str,
    kind: &str,
    body: &str,
    limit: Duration,
) -> Result<Conn> {
    let mut conn = address
        .connect(Some(limit))
        .map_err(|err| connect_error(err.into(), false))?;
    conn.write_all(
        format!(
            "POST {}{path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {CLIENT}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            address.path,
            address.authority,
            body.len()
        )
        .as_bytes(),
    )
    .map_err(|err| slow_or_down(err, false))?;
    conn.flush().map_err(|err| slow_or_down(err, false))?;
    Ok(conn)
}

/// How often a download is sent on to another address before it is given
/// up: a maker's release address answers with one or two.
const HOPS: usize = 5;

/// How long a download may take in all. The longest is a harness's
/// installer, of some hundred megabytes.
const DOWNLOAD_LONGEST: Duration = Duration::from_secs(30 * 60);

/// The most that is read of a response's status and headers. A server that
/// sends more is not one of those spoken with here.
const HEAD_MOST: u64 = 64 * 1024;

/// Reads the file at `url`, which is no yard and not yardr's own site: a
/// program `yardr doctor` names for a Mac, at its maker's address (fetch.rs).
/// Such an address may send on to the maker's storage, so a redirect is
/// followed here, [`HOPS`] times at the most and only to another `https://`
/// address (or one of this machine, as [`Address::parse`] has it). What is
/// read is taken for nothing by where it came from: the caller holds it to
/// the size and the checksum yardr wrote down. A file longer than `most`
/// bytes is not read to its end.
pub fn download(url: &str, most: u64) -> Result<Vec<u8>> {
    let started = Instant::now();
    let mut url = url.to_string();
    let mut secure = false;
    for _ in 0..=HOPS {
        let (address, target) = split_url(&url)?;
        // What began over TLS stays there: no address sends it on to a
        // port of this machine in the clear.
        if secure && !address.tls {
            return Err(Error::Protocol(format!(
                "the file is sent on to {address}, which is not https"
            )));
        }
        secure = address.tls;
        let mut conn = address.connect(Some(CALL_TIMEOUT))?;
        conn.write_all(
            format!(
                "GET {target} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {CLIENT}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
                address.authority
            )
            .as_bytes(),
        )?;
        conn.flush()?;
        let (status, location, _, reply) = respond_with_location(conn)?;
        match status {
            200 => {
                let mut bytes = Vec::new();
                let mut reply = reply.take(most.saturating_add(1));
                let mut some = vec![0u8; 64 * 1024];
                // Each read has its own time to answer in; the whole has
                // one too, so that a host cannot go on forever a byte at
                // a time.
                loop {
                    let n = reply.read(&mut some)?;
                    if n == 0 {
                        break;
                    }
                    bytes.extend_from_slice(&some[..n]);
                    if started.elapsed() > DOWNLOAD_LONGEST {
                        return Err(Error::Protocol(format!(
                            "the file at {address} took longer than {} minutes",
                            DOWNLOAD_LONGEST.as_secs() / 60
                        )));
                    }
                }
                if bytes.len() as u64 > most {
                    return Err(Error::Protocol(format!(
                        "the file at {address} is longer than {most} bytes"
                    )));
                }
                return Ok(bytes);
            }
            301 | 302 | 303 | 307 | 308 => {
                let to = location.ok_or_else(|| {
                    Error::Protocol(format!("{address} sends on to nowhere (status {status})"))
                })?;
                // "/elsewhere" is of the same host.
                url = match to.starts_with('/') {
                    true => format!("{}{to}", address.origin()),
                    false => to,
                };
            }
            status => {
                return Err(Error::Protocol(format!(
                    "{address} has no such file (status {status})"
                )));
            }
        }
    }
    Err(Error::Protocol(format!(
        "the file is sent on more than {HOPS} times"
    )))
}

/// An address of a file, as its host and what is asked of it there. The
/// second goes into the first line of a request as it is, so it has no
/// space and no control character; it may have a query, which a maker's
/// storage signs its addresses with.
fn split_url(url: &str) -> Result<(Address, String)> {
    let no = || Error::Protocol(format!("{url:?} is no address of a file"));
    let at = url.find("://").ok_or_else(no)? + 3;
    let end = url[at..]
        .find(['/', '?', '#'])
        .map_or(url.len(), |slash| at + slash);
    let address = Address::parse(&url[..end]).map_err(Error::Protocol)?;
    let target = url[end..].split('#').next().unwrap_or("");
    if target.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(no());
    }
    let target = match target {
        "" => "/".to_string(),
        query if query.starts_with('?') => format!("/{query}"),
        path => path.to_string(),
    };
    Ok((address, target))
}

/// A hosted yard's channel, where the device paired with it sealed:
/// this device's channel private key for the yard and the yard's
/// channel public key pinned beside it, with the one session a
/// handshake has founded. Every clone of the client shares it, so a
/// yard is opened once however many of its calls are in flight; a
/// fresh handshake replaces it, as the yard replaces a device's one
/// session with its next.
struct Channel {
    device: [u8; 32],
    yard: [u8; 32],
    session: std::sync::Mutex<Option<Arc<e2e::Session>>>,
}

/// How a yard is reached: by the socket of this machine's, or by the
/// address of another's listener with a device's token, and at a hosted
/// yard the session token beside it, naming which of the account's yards
/// where one is set. Windows has the second alone.
#[derive(Clone)]
enum Way {
    #[cfg(unix)]
    Socket(PathBuf),
    Listener {
        address: Address,
        token: String,
        session: Option<String>,
        edge_yard: String,
        channel: Option<Arc<Channel>>,
    },
}

/// A client of one yard. It holds no connection: every call opens its own.
#[derive(Clone)]
pub struct Client {
    way: Way,
}

/// Without the token: a client is printed where a test fails.
impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Client({})", self.place())
    }
}

impl Client {
    /// The yard of this machine, by its socket.
    #[cfg(unix)]
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Client {
            way: Way::Socket(socket.into()),
        }
    }

    /// A yard at an address, as the device `token` is of.
    pub fn remote(address: Address, token: impl Into<String>) -> Self {
        Client {
            way: Way::Listener {
                address,
                token: token.into(),
                session: None,
                edge_yard: String::new(),
                channel: None,
            },
        }
    }

    /// A hosted yard at its edge's address, as the device `token` is of
    /// with the Kratos `session` beside it. Every call carries both; one
    /// that is no token rides on no request, and the edge refuses the
    /// session for it. `edge_yard` names which of the account's yards it
    /// means, and every call names it where one is set; empty is the
    /// account's own yard, and no header rides then.
    pub fn remote_hosted(
        address: Address,
        token: impl Into<String>,
        session: impl Into<String>,
        edge_yard: impl Into<String>,
    ) -> Self {
        Client {
            way: Way::Listener {
                address,
                token: token.into(),
                session: Some(session.into()),
                edge_yard: edge_yard.into(),
                channel: None,
            },
        }
    }

    /// A hosted yard the device paired with sealed, as
    /// [`Client::remote_hosted`], with its channel key pair beside
    /// its token: `device` is this device's channel private key for
    /// the yard and `yard` the yard's channel public key it pinned.
    /// Every call is then sealed in a channel session founded at the
    /// yard's opening, and the token never crosses; a yard paired
    /// plainly is opened with [`Client::remote_hosted`] instead, and
    /// the two are never mixed for one yard.
    pub fn remote_sealed(
        address: Address,
        token: impl Into<String>,
        session: impl Into<String>,
        edge_yard: impl Into<String>,
        device: [u8; 32],
        yard: [u8; 32],
    ) -> Self {
        Client {
            way: Way::Listener {
                address,
                token: token.into(),
                session: Some(session.into()),
                edge_yard: edge_yard.into(),
                channel: Some(Arc::new(Channel {
                    device,
                    yard,
                    session: std::sync::Mutex::new(None),
                })),
            },
        }
    }

    /// Whether every call to the yard is sealed in its channel: a
    /// hosted yard the device paired with sealed. The yards list
    /// says a yard so held is sealed to this yard.
    pub fn sealed(&self) -> bool {
        matches!(
            &self.way,
            Way::Listener {
                channel: Some(_),
                ..
            }
        )
    }

    /// The yard's channel, where the device paired with it sealed.
    fn channel(&self) -> Option<&Arc<Channel>> {
        match &self.way {
            Way::Listener { channel, .. } => channel.as_ref(),
            #[cfg(unix)]
            Way::Socket(_) => None,
        }
    }

    /// Whether the yard is reached at an address, and not by its socket.
    pub fn is_remote(&self) -> bool {
        matches!(self.way, Way::Listener { .. })
    }

    /// Whether calls ride to a hosted yard: at an address with the
    /// session beside the token, where the edge may answer for no yard
    /// of its own. Every call comes to the yard down the link from the
    /// edge, which is why the yard serves some calls to no such client.
    pub fn hosted(&self) -> bool {
        matches!(
            self.way,
            Way::Listener {
                session: Some(_),
                ..
            }
        )
    }

    /// Where the yard is looked for, in words: the socket's path or the
    /// address.
    pub fn place(&self) -> String {
        match &self.way {
            #[cfg(unix)]
            Way::Socket(socket) => format!("The socket: {}", socket.display()),
            Way::Listener { address, .. } => format!("The yard: {address}"),
        }
    }

    /// Who the token is: the user every call is made as, the device and
    /// the yard. Of a yard at an address only; the socket has no such path.
    pub fn me(&self) -> Result<Me> {
        let (status, bytes, request, _) =
            self.get_body("/me", "", Some(CALL_TIMEOUT), |status| {
                status == 200 || self.hosted() && status == 403
            })?;
        let sent = Sent {
            verb: "GET",
            path: "/me",
            limit: Some(CALL_TIMEOUT),
            request: request.as_deref(),
            status: Some(status),
        };
        self.me_of(status, &bytes).map_err(|err| sent.failed(err))
    }

    /// Who the token is, from the answer to `/me`: the user, or why it is
    /// none.
    fn me_of(&self, status: u16, bytes: &[u8]) -> Result<Me> {
        // Through the edge, a 403 is the router's noYard where no yard
        // is ready, not this call's own refusal; of any other shape
        // today's arms run, on the status alone.
        if self.hosted()
            && status == 403
            && let Some(edge) = no_yard(status, bytes)
        {
            return Err(edge);
        }
        match status {
            200 => {}
            404 => return Err(Error::NoDevice),
            _ => {
                return Err(Error::Protocol(format!(
                    "who this device is: status {status}"
                )));
            }
        }
        serde_json::from_slice(bytes)
            .map_err(|err| Error::Protocol(format!("who this device is: {err}")))
    }

    /// Sends one request and reads the answer's head. A GET the yard is
    /// slow to answer is asked again, after a short pause, before its
    /// silence reads as an error; anything else is asked once, since it
    /// may have run. `idempotent` is whether the request changes nothing,
    /// which is what its silence is then said to be ([`Error::Slow`]): a
    /// read called by POST is said so, and is asked once all the same.
    fn send(
        &self,
        verb: &str,
        path: &str,
        headers: &str,
        body: &str,
        timeout: Option<Duration>,
        idempotent: bool,
    ) -> Result<(u16, Body)> {
        let mut tries = if verb == "GET" { SLOW_RETRIES + 1 } else { 1 };
        loop {
            match self.send_once(verb, path, headers, body, timeout, idempotent) {
                // A GET whose connect gave up is asked again too: it sent
                // nothing, and only a GET has another try.
                Err(Error::Slow { sent: false, .. }) if tries > 1 => {
                    tries -= 1;
                    thread::sleep(SLOW_PAUSE);
                }
                Err(Error::Down(err)) if timed_out(&err) && tries > 1 => {
                    tries -= 1;
                    thread::sleep(SLOW_PAUSE);
                }
                Err(Error::Down(err)) if timed_out(&err) => {
                    return Err(slow_or_down(err, idempotent));
                }
                reply => return reply,
            }
        }
    }

    /// Sends a finite GET and reads the body where its status needs one,
    /// and gives the status, the body, the edge's id for the request and
    /// what the edge refused it for ([`Body::refusal`]). A
    /// timeout anywhere in the request or body gets the same one retry: the
    /// yard's `/me` and blob answers are safe to ask for again. A body that
    /// cannot be read leaves its line ([`Sent`]), as a try that fails
    /// before its answer does.
    fn get_body(
        &self,
        path: &str,
        headers: &str,
        timeout: Option<Duration>,
        read_body: impl Fn(u16) -> bool,
    ) -> Result<Got> {
        if self.sealed() {
            // A sealed GET, whole like a sealed call: the same tries,
            // on the timeouts a plain GET is tried again for.
            let timeout = timeout.unwrap_or(CALL_TIMEOUT);
            let mut tries = SLOW_RETRIES + 1;
            loop {
                let result = self.sealed_exchange(
                    "GET",
                    &format!("/user{path}"),
                    &[("Accept", "application/json")],
                    &[],
                    false,
                    timeout,
                );
                match result {
                    Ok((status, bytes, request)) => {
                        let bytes = match read_body(status) {
                            true => bytes,
                            false => Vec::new(),
                        };
                        // What the edge refuses outside the seal is an
                        // error of the exchange already.
                        return Ok((status, bytes, request, None));
                    }
                    Err(Error::Slow { sent: false, .. }) if tries > 1 => {
                        tries -= 1;
                        thread::sleep(SLOW_PAUSE);
                    }
                    Err(Error::Down(err)) if timed_out(&err) && tries > 1 => {
                        tries -= 1;
                        thread::sleep(SLOW_PAUSE);
                    }
                    Err(Error::Down(err)) if timed_out(&err) => {
                        return Err(slow_or_down(err, true));
                    }
                    Err(err) => return Err(err),
                }
            }
        }
        let mut tries = SLOW_RETRIES + 1;
        loop {
            let result = (|| {
                let (status, mut body) = self.send_once("GET", path, headers, "", timeout, true)?;
                let mut bytes = Vec::new();
                if read_body(status) {
                    let request = body.request.clone();
                    let sent = Sent {
                        verb: "GET",
                        path,
                        limit: timeout,
                        request: request.as_deref(),
                        status: Some(status),
                    };
                    body.read_to_end(&mut bytes)
                        .map_err(|err| sent.failed(err.into()))?;
                }
                Ok((status, bytes, body.request, body.refusal))
            })();
            match result {
                // A GET whose connect gave up is asked again too: it sent
                // nothing.
                Err(Error::Slow { sent: false, .. }) if tries > 1 => {
                    tries -= 1;
                    thread::sleep(SLOW_PAUSE);
                }
                Err(Error::Down(err)) if timed_out(&err) && tries > 1 => {
                    tries -= 1;
                    thread::sleep(SLOW_PAUSE);
                }
                Err(Error::Down(err)) if timed_out(&err) => {
                    return Err(slow_or_down(err, true));
                }
                reply => return reply,
            }
        }
    }

    /// Sends one request on a connection of its own and reads the answer's
    /// head. `path` is as docs/api.md has it on the socket; at an address
    /// it stands under `/user/`, with the token beside it, and at a hosted
    /// yard the session token in `X-Edge-Token` beside that, naming which
    /// of the account's yards in `X-Edge-Yard` where one is set.
    /// `headers` are whole lines. A call's answer is waited for `timeout`
    /// long. `idempotent` is whether the request changes nothing: a
    /// connect that gave up sent nothing, and is said so
    /// ([`connect_error`]). A request that fails before its answer is in
    /// hand, and a 401, leave their line ([`Sent`]) here; what a caller
    /// refuses of an answer it has, it leaves.
    fn send_once(
        &self,
        verb: &str,
        path: &str,
        headers: &str,
        body: &str,
        timeout: Option<Duration>,
        idempotent: bool,
    ) -> Result<(u16, Body)> {
        let sent = Sent {
            verb,
            path,
            limit: timeout,
            request: None,
            status: None,
        };
        // At an address the connect has a wait of its own.
        let connecting = Sent {
            limit: if self.is_remote() {
                Some(CONNECT_TIMEOUT)
            } else {
                timeout
            },
            ..sent
        };
        let (mut conn, head) = self
            .open(verb, path, timeout)
            .map_err(|err| connecting.failed(connect_error(err, idempotent)))?;
        // In one write: over TLS each write is a record of its own.
        conn.write_all(format!("{head}X-Yardr-Client: {CLIENT}\r\n{headers}\r\n{body}").as_bytes())
            .and_then(|()| conn.flush())
            .map_err(|err| sent.failed(err.into()))?;
        let (status, refuser, body) = respond_call(conn).map_err(|err| sent.failed(err))?;
        let sent = Sent {
            request: body.request.as_deref(),
            status: Some(status),
            ..sent
        };
        // A 401 is a state of its own, and of three: the edge refused the
        // session, the yard the device, or neither did, told apart by the
        // response's shape ([`Refuser`]). Only the yard's says the device
        // is out: a 401 of any other shape is not its check.
        if status == 401 {
            return Err(sent.failed(refuser.error()));
        }
        Ok((status, body))
    }

    /// Connects to the yard, and gives the connection with the lines of the
    /// request's head that come first: its request line and, at an address,
    /// whose it is.
    fn open(&self, verb: &str, path: &str, timeout: Option<Duration>) -> Result<(Conn, String)> {
        Ok(match &self.way {
            #[cfg(unix)]
            Way::Socket(socket) => {
                let conn = UnixStream::connect(socket)?;
                conn.set_read_timeout(timeout)?;
                conn.set_write_timeout(Some(CALL_TIMEOUT))?;
                (
                    Conn::Unix(conn),
                    format!("{verb} {path} HTTP/1.1\r\nHost: yard\r\n"),
                )
            }
            Way::Listener {
                address,
                token,
                session,
                edge_yard,
                channel: _,
            } => {
                let edge = session
                    .as_deref()
                    .filter(|session| is_token(session))
                    .map(|session| format!("X-Edge-Token: {session}\r\n"))
                    .unwrap_or_default();
                let named = if is_token(edge_yard) {
                    format!("X-Edge-Yard: {edge_yard}\r\n")
                } else {
                    String::new()
                };
                (
                    address.connect(timeout)?,
                    format!(
                        "{verb} {}/user{path} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {token}\r\n{edge}{named}",
                        address.path, address.authority
                    ),
                )
            }
        })
    }

    /// The yard's channel session, founded where there is none: a
    /// Noise handshake to the yard's pinned channel key, sent as one
    /// outer call that names no call, whose sealed answer names the
    /// session every later call rides. It is the yard's opening, made
    /// beside the first sealed call or stream that wants it. A
    /// handshake that does not open — the key the app has pinned is
    /// not the yard's, or the yard speaks no channel — is a refusal
    /// in words, and no plain call is sent after it, ever: what is
    /// sealed stays sealed. A yard that pins no device of this key
    /// refuses the handshake bare: it has let the device go, and that
    /// alone is [`Error::NotLetIn`] of a sealed yard. The flag says
    /// whether the session was founded by this ask, and not held from
    /// before.
    fn sealed_session(&self) -> Result<(Arc<e2e::Session>, bool)> {
        let channel = self
            .channel()
            .ok_or_else(|| Error::Protocol("a sealed call of a yard with no channel".into()))?;
        let mut held = channel.session.lock().expect("the channel's session");
        if let Some(session) = &*held {
            return Ok((session.clone(), false));
        }
        let (first, opening) = e2e::start_channel(&channel.device, &channel.yard)
            .map_err(|why| sealed_refusal(&why))?;
        let (status, refuser, mut body) =
            self.outer_post(&first, None, false, Some(CALL_TIMEOUT))?;
        if status != 200 {
            let bytes = read_bounded(&mut body, PAIR_ANSWER_LIMIT).unwrap_or_default();
            let refusal = body.refusal.clone();
            drop(held);
            return Err(self.sealed_outer_error(true, status, refuser, &bytes, refusal.as_deref()));
        }
        let bytes = match read_bounded(&mut body, SEALED_HANDSHAKE_ANSWER_LIMIT) {
            Ok(bytes) => bytes,
            Err(BodyReadError::Read(err)) => return Err(slow_or_down(err, true)),
            Err(BodyReadError::TooLong) => {
                return Err(sealed_refusal(
                    "the handshake answer exceeds the channel bound",
                ));
            }
        };
        let session = opening
            .open_answer(&bytes)
            .map_err(|why| sealed_refusal(&why))?;
        *held = Some(session.clone());
        Ok((session, true))
    }

    /// Whether an outer answer is the yard's bare refusal of a sealed
    /// call: the session the call rode is one the yard does not hold
    /// (it restarted, it dropped the session unused, or the device's
    /// removal took it). The session is discarded, where it is still
    /// the one held, so that the next ask makes a new handshake; the
    /// handshake, and not this answer, says whether the device is let
    /// in. Nothing of the call was served: the yard refuses it before.
    fn session_gone(&self, status: u16, refuser: Refuser, session: &Arc<e2e::Session>) -> bool {
        if status != 401 || refuser != Refuser::Other {
            return false;
        }
        if let Some(channel) = self.channel() {
            let mut held = channel.session.lock().expect("the channel's session");
            if held.as_ref().is_some_and(|now| Arc::ptr_eq(now, session)) {
                *held = None;
            }
        }
        say("sealed session gone at the yard");
        true
    }

    /// What an outer answer that is no sealed answer says, told by
    /// whose refusal it is: the edge's own session (sign in again),
    /// a yard that answers as a plain listener does (it speaks no
    /// channel yet), the yard's bare refusal (of a handshake, no
    /// device pins the key: the device is no longer let in; of a call
    /// it is [`Client::session_gone`]'s, read before this, and what
    /// comes here of one is a session founded for that very call,
    /// refused all the same, which is tried again later as a
    /// gateway's 401 is), the edge's word for no ready yard or a link
    /// that could not carry the call, and a handshake the yard would
    /// not open (the refusal a broken handshake ends in). Nothing
    /// here falls back to a plain call.
    fn sealed_outer_error(
        &self,
        handshake: bool,
        status: u16,
        refuser: Refuser,
        bytes: &[u8],
        refusal: Option<&str>,
    ) -> Error {
        match status {
            401 => match refuser {
                Refuser::Edge => Error::NotSignedIn,
                Refuser::Yard => refused(
                    "sealed",
                    "This yard does not speak sealed calls yet: update yardr on the yard, and pair this device again.",
                ),
                Refuser::Other if handshake => Error::NotLetIn,
                Refuser::Other => Error::Gateway,
            },
            400 => sealed_refusal("the yard refused the handshake"),
            _ => match no_yard(status, bytes)
                .or_else(|| edge_call_refusal(status, refusal, bytes))
                .or_else(|| edge_too_large(status, bytes))
            {
                Some(edge) => edge,
                None => Error::Protocol(format!("the sealed call: status {status}")),
            },
        }
    }

    /// One outer call to the yard's channel path: `body` is a
    /// handshake's first message (which names no call) or a sealed
    /// call's record run under the call id `call` names, marked
    /// long-lived where `marked`. The edge's session and the yard it
    /// names ride outside, as every hosted call's do; the device
    /// token never does. The answer's head is read, as a call's is.
    fn outer_post(
        &self,
        body: &[u8],
        call: Option<&str>,
        marked: bool,
        timeout: Option<Duration>,
    ) -> Result<(u16, Refuser, Body)> {
        let (address, session, edge_yard) = match &self.way {
            Way::Listener {
                address,
                session,
                edge_yard,
                ..
            } => (address, session, edge_yard),
            #[cfg(unix)]
            Way::Socket(_) => {
                return Err(Error::Protocol(
                    "a sealed call of a yard with no address".into(),
                ));
            }
        };
        let sent = Sent {
            verb: "POST",
            path: e2e::OUTER_PATH,
            limit: timeout,
            request: None,
            status: None,
        };
        let connecting = Sent {
            limit: Some(CONNECT_TIMEOUT),
            ..sent
        };
        let mut conn = address
            .connect(timeout)
            .map_err(|err| connecting.failed(connect_error(err.into(), true)))?;
        let edge = session
            .as_deref()
            .filter(|session| is_token(session))
            .map(|session| format!("X-Edge-Token: {session}\r\n"))
            .unwrap_or_default();
        let named = if is_token(edge_yard) {
            format!("X-Edge-Yard: {edge_yard}\r\n")
        } else {
            String::new()
        };
        let call = call
            .map(|call| format!("X-Edge-E2E-Call: {call}\r\n"))
            .unwrap_or_default();
        let marker = match marked {
            true => "X-Edge-E2E-Stream: long-lived\r\n",
            false => "",
        };
        conn.write_all(
            format!(
                "POST {}{} HTTP/1.1\r\nHost: {}\r\nX-Yardr-Client: {CLIENT}\r\n{edge}{named}{call}{marker}Content-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                address.path,
                e2e::OUTER_PATH,
                address.authority,
                body.len()
            )
            .as_bytes(),
        )
        .and_then(|()| conn.write_all(body))
        .and_then(|()| conn.flush())
        .map_err(|err| sent.failed(err.into()))?;
        let (status, refuser, body) = respond_call(conn).map_err(|err| sent.failed(err))?;
        let sent = Sent {
            request: body.request.as_deref(),
            status: Some(status),
            ..sent
        };
        // A 401 of the edge's session is the caller's to tell apart
        // where it reads it, as a plain call's is; the yard's own
        // shapes are told there too. Everything else is an answer.
        match status {
            401 if refuser == Refuser::Edge => Err(sent.failed(Error::NotSignedIn)),
            _ => Ok((status, refuser, body)),
        }
    }

    /// One enveloped call, whole: the inner call `verb inner_path`
    /// with its body, sealed under a call id minted for it, and its
    /// answer opened against that call — its inner status and body,
    /// with the edge's id for the outer request. `marked` marks the
    /// events stream alone. A failed try leaves its line ([`Sent`])
    /// under the inner call's name, as a plain call's does. A session
    /// the yard no longer holds is founded again once, at once, and a
    /// call that only reads sent again on it ([`Client::session_gone`]).
    fn sealed_exchange(
        &self,
        verb: &str,
        inner_path: &str,
        inner_headers: &[(&str, &str)],
        inner_body: &[u8],
        marked: bool,
        timeout: Duration,
    ) -> Result<(u16, Vec<u8>, Option<String>)> {
        // The line's path is the inner call's, as a plain call's line
        // names it: the outer one is every sealed call's.
        let sent = Sent {
            verb,
            path: inner_path.strip_prefix("/user").unwrap_or(inner_path),
            limit: Some(timeout),
            request: None,
            status: None,
        };
        // One new handshake for a session the yard forgot, and no more;
        // and the call sent again on it only where it reads. The outer
        // 401 is not sealed: the edge could say it of a write the yard
        // served, and a write sent twice is the replay the channel
        // refuses. A write's session is still discarded, so the next
        // call founds a new one, and the write fails as a gateway's 401.
        let reads_only = verb == "GET" || inner_path.strip_prefix("/user/call/").is_some_and(reads);
        let mut again = reads_only;
        let (session, call, binding, status, refuser, mut body) = loop {
            let (session, fresh) = self
                .sealed_session()
                .map_err(|err| sent.failed(handshake_error(err)))?;
            let call = e2e::random16().map_err(|why| sent.failed(sealed_refusal(&why)))?;
            let binding = match marked {
                true => e2e::FirstBinding::marked("long-lived"),
                false => e2e::FirstBinding::plain(),
            };
            let mut header = serde_json::Map::new();
            for (name, value) in inner_headers {
                header.insert(
                    name.to_string(),
                    Value::Array(vec![Value::String(value.to_string())]),
                );
            }
            let head = json!({ "method": verb, "path": inner_path, "header": header }).to_string();
            let run = session
                .seal_whole(&call, &binding, &join_head(head.as_bytes(), inner_body))
                .map_err(|why| sent.failed(Error::Protocol(format!("the sealed call: {why}"))))?;
            let (status, refuser, body) = self.outer_post(
                &run,
                Some(&base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(call)),
                marked,
                Some(timeout),
            )?;
            // A session founded for this very call and refused all the
            // same is not founded again here: it is the caller's to try
            // later, as a gateway's 401.
            if self.session_gone(status, refuser, &session) && again && !fresh {
                again = false;
                continue;
            }
            break (session, call, binding, status, refuser, body);
        };
        let request = body.request.clone();
        let sent = Sent {
            request: request.as_deref(),
            status: Some(status),
            ..sent
        };
        if status != 200 {
            let bytes = read_bounded(&mut body, PAIR_ANSWER_LIMIT).unwrap_or_default();
            return Err(sent.failed(self.sealed_outer_error(
                false,
                status,
                refuser,
                &bytes,
                body.refusal.as_deref(),
            )));
        }
        let bytes = read_bounded(&mut body, SEALED_ANSWER_LIMIT).map_err(|err| match err {
            BodyReadError::Read(err) => sent.failed(slow_or_down(err, true)),
            BodyReadError::TooLong => sent.failed(Error::Protocol(
                "the sealed answer is longer than the edge carries".into(),
            )),
        })?;
        let plain = session
            .open_whole(&bytes, &call, &binding)
            .map_err(|why| sent.failed(Error::Protocol(format!("the sealed answer: {why}"))))?;
        let (head, inner) = split_head(&plain)
            .map_err(|why| sent.failed(Error::Protocol(format!("the sealed answer: {why}"))))?;
        let answer: SealedHead = serde_json::from_slice(head)
            .map_err(|err| sent.failed(Error::Protocol(format!("the sealed answer: {err}"))))?;
        Ok((answer.status, inner.to_vec(), request))
    }

    /// The seq of the newest event.
    pub fn head(&self) -> Result<u64> {
        self.answer("Head", json!({}))
    }

    pub fn settings(&self) -> Result<Settings> {
        self.answer("Settings", json!({}))
    }

    /// The users of the yard: each has a row to be written to in, the
    /// window's own among them.
    pub fn users(&self) -> Result<Vec<User>> {
        self.list("Users", json!({}))
    }

    /// One user; `not-found` for a name that is no user of the yard.
    pub fn get_user(&self, name: &str) -> Result<User> {
        self.answer("GetUser", json!({ "name": name }))
    }

    /// The crew, running or not.
    pub fn crew(&self) -> Result<Vec<CrewMember>> {
        self.list("Crew", json!({}))
    }

    /// The linked yards, each with the roster it last said.
    pub fn peers(&self) -> Result<Vec<Peer>> {
        self.list("Peers", json!({}))
    }

    /// The mail to a user, the unread first; `limit` 0 is all.
    pub fn user_inbox(&self, name: &str, limit: u64) -> Result<Inbox> {
        self.answer("UserInbox", json!({ "name": name, "limit": limit }))
    }

    /// Marks the user's mail read through a seq.
    pub fn ack_user_inbox(&self, name: &str, through: u64) -> Result<()> {
        self.call("AckUserInbox", json!({ "name": name, "through": through }))
            .map(drop)
    }

    /// What the yard reports to a user, apart from every conversation,
    /// oldest first; `limit` 0 is all the inbox keeps.
    pub fn user_notifications(&self, name: &str, limit: u64) -> Result<Notifications> {
        self.answer("UserNotifications", json!({ "name": name, "limit": limit }))
    }

    /// The files the yard fetched of a hook delivery, by the delivery's seq
    /// (the `seq` of its notification): each as the yard holds it, to be
    /// read with [`Client::blob`], or with the reason it was not taken.
    /// None while the yard has fetched none, which it does after it has
    /// told of the delivery: its `hook_files` event says when to ask again.
    pub fn delivery_files(&self, seq: u64) -> Result<Vec<BlobRef>> {
        self.list("DeliveryFiles", json!({ "seq": seq }))
    }

    /// The bodies a mapping card holds, open or put aside: the deliveries
    /// of a sender no user maps, each whole as its source sent it, oldest
    /// first, at most five. The operator's to read, and the person's whom
    /// the card asks; the yard says any other `no such method`. A card
    /// answered keeps them as hook events, which [`Client::hook_payload`]
    /// reads. `not-found` where the ask is no mapping card, or was
    /// answered since.
    pub fn identity_held_payloads(&self, bead: &str, ask: u64, actor: &str) -> Result<Vec<String>> {
        self.list(
            "IdentityHeldPayloads",
            json!({ "bead": bead, "ask": ask, "actor": actor }),
        )
    }

    /// The stored body of the hook event `seq`, as `yardr hook show` reads
    /// it, with a declared body secret removed: bytes, up to a megabyte,
    /// which the yard sends as one base64 string. The operator's to read.
    /// `not-found` where the body was pruned.
    pub fn hook_payload(&self, seq: u64) -> Result<Vec<u8>> {
        let sent: Option<String> = self.answer("HookPayload", json!({ "seq": seq }))?;
        BASE64
            .decode(sent.unwrap_or_default())
            .map_err(|err| Error::Protocol(format!("HookPayload: {err}")))
    }

    /// Marks the user's notifications read through a seq: a position of its
    /// own, which the mail's does not move.
    pub fn ack_user_notifications(&self, name: &str, through: u64) -> Result<()> {
        self.call(
            "AckUserNotifications",
            json!({ "name": name, "through": through }),
        )
        .map(drop)
    }

    /// The person's decisions: the open asks, oldest first, with what they
    /// dealt with beside them.
    pub fn user_asks(&self, name: &str) -> Result<Asks> {
        self.answer("UserAsks", json!({ "name": name }))
    }

    /// The person's open asks alone, oldest first: what the state, an event
    /// and a return need, with none of the decided history, which grows with
    /// every ask the person ever dealt with and is nearly all of
    /// [`Client::user_asks`]'s answer on a long-lived yard. A yard from
    /// before the call refuses it as a method it does not have, and then the
    /// queue is read whole instead, once for this read: its answer carries
    /// the history. Nothing is kept of a yard being old, so one pays a small
    /// refused round trip with each read, as the edge's own read does. Any
    /// other refusal comes back as it stands and the read is not made
    /// again: it is no missing method.
    pub fn user_open_asks(&self, name: &str) -> Result<OpenQueue> {
        // The type is the call's own, so that the call's name stands beside
        // its helper where the table of calls is checked against it.
        let open: Result<Asks> = self.answer("UserOpenAsks", json!({ "name": name }));
        match open {
            Ok(asks) => Ok(OpenQueue {
                open: asks.open,
                decided: None,
            }),
            Err(err) if no_open_asks(&err) => self.user_asks(name).map(OpenQueue::whole),
            Err(err) => Err(err),
        }
    }

    /// The beads parked for the person, longest waiting first, each with the
    /// moves it is offered and the revision a move is made from. A yard from
    /// before the call says it has no such method.
    pub fn waiting(&self, name: &str) -> Result<Vec<Parked>> {
        self.list("Waiting", json!({ "name": name }))
    }

    /// One bead's moves for the person, as [`Client::waiting`] lists them,
    /// with a flow's first stage served too. Answers `None` where the bead
    /// has no row for the person (not in a manual stage of theirs, carrying
    /// an open ask to them, closed, held, missing, or hidden from them). A
    /// yard from before the call says it has no such method.
    pub fn bead_moves(&self, bead: &str, name: &str) -> Result<Option<Parked>> {
        self.answer("BeadMoves", json!({ "bead": bead, "name": name }))
    }

    /// The arrivals board: the open beads still travelling, up to 15
    /// rows in arrival order, each with its expected arrival and remark.
    /// A yard not yet upgraded serves the rows as a bare list, which
    /// reads the same; no answer at all reads as an empty board.
    pub fn arrivals(&self) -> Result<Arrivals> {
        let result = self.call("Arrivals", json!({}))?.unwrap_or(Value::Null);
        match result {
            Value::Null => Ok(Arrivals::default()),
            Value::Array(rows) => {
                let rows: Vec<Arrival> = serde_json::from_value(Value::Array(rows))
                    .map_err(|err| Error::Protocol(format!("Arrivals: {err}")))?;
                Ok(Arrivals { rows })
            }
            board => serde_json::from_value(board)
                .map_err(|err| Error::Protocol(format!("Arrivals: {err}"))),
        }
    }

    /// The flows view: the depots as lines, each with its travelling
    /// total, its flows, each flow its stages in travel order with the
    /// open beads on each, its lamp, its terminal flag and its group's
    /// seats, each bead with who works it and when it entered its stage,
    /// and its Elsewhere rows; the beads travelling with no line; and the
    /// yard-wide travelling total. No answer at all reads as an empty
    /// view.
    pub fn flows(&self) -> Result<Flows> {
        let result = self.call("Flows", json!({}))?.unwrap_or(Value::Null);
        match result {
            Value::Null => Ok(Flows::default()),
            board => serde_json::from_value(board)
                .map_err(|err| Error::Protocol(format!("Flows: {err}"))),
        }
    }

    /// One depot's line: every flow that governs the depot, with its
    /// stages in the flow's order, who serves each stage, its stage
    /// file and the prompts of its groups and of the crew, whole. The
    /// operator's to read: on the socket the operator's alone, and over
    /// the listener a device of the operator's. Made when the context
    /// drawer or Build stands on a depot anew, after a save, and
    /// for each other depot of the yard, once, as a prompt's editor opens,
    /// to say where the prompt is used.
    pub fn line(&self, depot: &str) -> Result<Line> {
        self.answer("Line", json!({ "depot": depot }))
    }

    /// The ready stages of `stage_type` (`ai`, `human`, `script` or `peer`)
    /// of every line the yard knows, in name order: what Build's "+" offers
    /// once a type is picked. The operator's to read, as `Line` is: a stage
    /// file and a group's prompt come whole. Changes nothing.
    pub fn ready_stages(&self, stage_type: &str) -> Result<Vec<ReadyStage>> {
        self.answer("ReadyStages", json!({ "type": stage_type }))
    }

    /// Saves the flow of a depot or of one of its bead types, the stage texts
    /// that change with it, or the texts alone, in one write that is in force
    /// at once, and answers the flow as it now stands, which has another name
    /// where the place had none of its own before. Anything of it that moved
    /// since it was read is refused in the yard's words, with nothing
    /// written. `weighed` is the client's word that its person saw the
    /// change's weight and passed its gate: the yard refuses a write without
    /// it. Not a read: a timeout on it may have saved the flow.
    pub fn put_depot_flow(
        &self,
        save: &FlowSave,
        actor: &str,
        weighed: bool,
    ) -> Result<Option<LineFlow>> {
        let mut args = json!({
            "depot": save.depot,
            "read": save.read,
            "actor": actor,
        });
        if !save.bead_type.is_empty() {
            args["type"] = json!(save.bead_type);
        }
        if let Some(flow) = &save.flow {
            args["flow"] = flow.clone();
        }
        if !save.files.is_empty() {
            let file = |file: &FlowText| {
                let mut sent = json!({"stage": file.stage, "text": file.text});
                if !file.read.is_empty() {
                    sent["read"] = json!(file.read);
                }
                sent
            };
            args["files"] = save.files.iter().map(file).collect();
        }
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("PutDepotFlow", args)
    }

    /// Changes a group at once, with no card, as `yardr group set` does on
    /// the yard's machine: `set` writes config keys (`model`, `effort`,
    /// `login_for`) and `unset` removes them; `limit`, where given, is how
    /// many of its sessions run at once, and 0 pauses it. `expect` is the
    /// group as the window read it, an object with the value of each key the
    /// call changes and the `limit` it read: a group that holds another value
    /// since is refused in the yard's words, unless it already holds the one
    /// given, so a call that got no answer can be made again. A limit alone
    /// is not weighty; more than an effort or a limit alone is, and the yard
    /// refuses it without `weighed`. The answer is the group as it was and as
    /// it is. Not a read: a timeout on it may have changed the group.
    #[allow(clippy::too_many_arguments)]
    pub fn put_group_settings(
        &self,
        group: &str,
        set: &[(&str, &str)],
        unset: &[&str],
        limit: Option<i64>,
        expect: Value,
        actor: &str,
        weighed: bool,
    ) -> Result<GroupChange> {
        let mut args = json!({ "group": group, "actor": actor });
        if !set.is_empty() {
            let set: Map<String, Value> = set
                .iter()
                .map(|(key, value)| (key.to_string(), json!(value)))
                .collect();
            args["set"] = Value::Object(set);
        }
        if !unset.is_empty() {
            args["unset"] = json!(unset);
        }
        if let Some(limit) = limit {
            args["limit"] = json!(limit);
        }
        if expect.as_object().is_some_and(|expect| !expect.is_empty()) {
            args["expect"] = expect;
        }
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("PutGroupSettings", args)
    }

    /// Changes what a crew member runs on, with no card: `set` writes keys
    /// (`kind`, `model`, `effort`, `provider`), `unset` removes them, and
    /// `preset` names the permission preset a new kind starts with. With no
    /// `expect` it is the plan, which saves nothing and answers what the
    /// member's sessions run on and what they would. With `expect`, that
    /// answer given back ([`CrewChange::expect`]), it saves, and the yard
    /// refuses it where anything of the answer reads otherwise by then. More
    /// than an effort alone is weighty, and a save of it is refused without
    /// `weighed`. Each running session writes its handoff once it is idle,
    /// and the next starts on the new settings. Not a read: a timeout on a
    /// save may have changed the member.
    #[allow(clippy::too_many_arguments)]
    pub fn put_crew_settings(
        &self,
        crew: &str,
        set: &[(&str, &str)],
        unset: &[&str],
        preset: Option<&str>,
        expect: Option<&Value>,
        actor: &str,
        weighed: bool,
    ) -> Result<CrewChange> {
        let mut args = json!({ "crew": crew, "actor": actor });
        if !set.is_empty() {
            let set: Map<String, Value> = set
                .iter()
                .map(|(key, value)| (key.to_string(), json!(value)))
                .collect();
            args["set"] = Value::Object(set);
        }
        if !unset.is_empty() {
            args["unset"] = json!(unset);
        }
        if let Some(preset) = preset {
            args["preset"] = json!(preset);
        }
        if let Some(expect) = expect {
            args["expect"] = expect.clone();
        }
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("PutCrewSettings", args)
    }

    /// Sets, adds or removes a yard-default route at once, with no card, as
    /// `yardr route set`, `add` and `rm` do on the yard's machine: a `set`
    /// changes the chain of the route `id` (`edit`: its `group` with `when`,
    /// its `else`, a part left out staying), an `add` makes `route` (`id`
    /// left out, the yard gives one), an `rm` removes `id`. A `set` and an
    /// `rm` are held to the chain as the window read it (`expect`, which the
    /// yard requires of them), and the yard refuses a route that changed
    /// since in its own words, as it refuses an `add` that takes the same
    /// beads as a route that stands. Every op is weighty, so the yard
    /// refuses each without `weighed`. The answer is the route as it was and
    /// as it is. Not a read: a timeout on it may have changed the route.
    #[allow(clippy::too_many_arguments)]
    pub fn put_route(
        &self,
        op: RouteOp,
        id: &str,
        route: Option<Value>,
        edit: Option<Value>,
        expect: Option<Value>,
        actor: &str,
        weighed: bool,
    ) -> Result<RouteChange> {
        let mut args = json!({ "op": op.word(), "actor": actor });
        if !id.is_empty() {
            args["id"] = json!(id);
        }
        for (name, value) in [("route", route), ("edit", edit), ("expect", expect)] {
            if let Some(value) = value {
                args[name] = value;
            }
        }
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("PutRoute", args)
    }

    /// Writes the prompt of a herdr group or of a crew member, as the
    /// approval of a `group set` or `crew set` prompt card does, at once and
    /// with no card: `text` whole, over the prompt the read named by
    /// `expect_digest` (the `digest` of the `LinePrompt` it read). One of
    /// `group` and `crew` is named, the other left empty and left out of the
    /// call; `depot` is the one a group's prompt was read for, and is left
    /// out where empty. The yard answers the prompt as it now stands, with
    /// the file the text it replaced is kept in (`prior_path`,
    /// `prior_digest`), and says no in its own words to a prompt that moved
    /// since the read, a depot's own role file and a prompt no card can
    /// carry. `weighed` is the client's word that its person saw the
    /// change's weight and passed its gate: the yard refuses a write
    /// without it. It goes only where it is said. Not a read: a timeout on
    /// it may have written the prompt.
    #[allow(clippy::too_many_arguments)]
    pub fn put_prompt(
        &self,
        depot: &str,
        group: &str,
        crew: &str,
        text: &str,
        expect_digest: &str,
        actor: &str,
        weighed: bool,
    ) -> Result<LinePrompt> {
        let mut args = json!({
            "text": text,
            "expect_digest": expect_digest,
            "actor": actor,
        });
        for (name, value) in [("depot", depot), ("group", group), ("crew", crew)] {
            if !value.is_empty() {
                args[name] = json!(value);
            }
        }
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("PutPrompt", args)
    }

    /// Files one piece of work for `actor`, as a task with no stage named,
    /// in the depot `project` names: it starts where the depot's flow
    /// starts, at the priority a bead made with none has, exactly as
    /// `yardr bead create` makes one. The yard matches `project` against
    /// its depot names (an equal name in any case, else the one depot a
    /// partial name picks) and refuses, in its own words and listing them,
    /// where none or several match. It answers the bead filed. A person's
    /// own call: no `weighed` goes with it, since filing changes nothing
    /// until the work is done and has passed review. Not a read: a timeout
    /// on it may have filed the bead.
    pub fn file_bead(&self, title: &str, body: &str, project: &str, actor: &str) -> Result<Bead> {
        self.answer(
            "FileBead",
            json!({ "title": title, "body": body, "project": project, "actor": actor }),
        )
    }

    /// Replaces the text of `bead` with `body` for `actor`, the yard's
    /// operator, whoever filed it, and answers the bead as it now stands. A
    /// session at work on it is told that the text changed. `over` is the
    /// body as [`Client::bead`] read it, to the byte, and goes with the call
    /// where it is empty too: the yard refuses with `conflict` where the bead
    /// has another by then. The yard trims the blank ends of `body`, and
    /// takes a blank one as none given, which changes nothing and is no
    /// refusal. No `weighed` goes with it, as none does with a note. Not a
    /// read: a timeout on it may have changed the text.
    pub fn reword_bead(&self, bead: &str, body: &str, over: &str, actor: &str) -> Result<Bead> {
        #[derive(Deserialize)]
        struct Reworded {
            bead: Bead,
        }
        let reworded: Reworded = self.answer(
            "RewordBead",
            json!({ "bead": bead, "body": body, "over": over, "actor": actor }),
        )?;
        Ok(reworded.bead)
    }

    /// Reads a flow or stage file of a depot's repository at the tip of its
    /// base. `DepotFile` with no `text` changes nothing; it is not in
    /// `READS` all the same, since the same call with a text saves.
    pub fn depot_file(&self, depot: &str, path: &str) -> Result<DepotFile> {
        self.answer("DepotFile", json!({ "depot": depot, "path": path }))
    }

    /// Saves `text` whole as that file, in one commit on the depot's base,
    /// pushed as the depot's landings push. `read_at` is the commit the file
    /// was read at: one that changed since is refused, in the yard's words,
    /// as is a remote that takes no push. `weighed` is the client's word that
    /// its person saw the change's weight and passed its gate: the yard
    /// refuses a save without it. Not a read: a timeout on it may have saved
    /// the file.
    pub fn save_depot_file(
        &self,
        depot: &str,
        path: &str,
        text: &str,
        read_at: &str,
        actor: &str,
        weighed: bool,
    ) -> Result<DepotFileSaved> {
        let mut args = json!({
            "depot": depot,
            "path": path,
            "text": text,
            "read_at": read_at,
            "actor": actor,
        });
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("DepotFile", args)
    }

    /// Every grant of the yard's sources: who may make which calls of
    /// each, and as whom, with when, by whom and on which card each call
    /// was given. What `yardr source grants` prints. The operator's to
    /// read: on the listener to a device of theirs alone, on the socket
    /// to a caller on the yard's machine. No answer at all reads as none.
    pub fn source_grants(&self) -> Result<Vec<SourceGrant>> {
        self.list("SourceGrants", json!({}))
    }

    /// What a running session's pane shows: its visible screen with the
    /// terminal's ANSI styling. `session` is a session id or a crew
    /// member's name, the id first; a crew member's is its own session's
    /// screen. The read is passive: it moves nothing in the pane. The
    /// operator's to read: on the socket the operator's alone, and over
    /// the listener a device of the operator's. A screen can show what an
    /// agent printed, a secret among it: it is drawn, and never written
    /// anywhere.
    pub fn session_screen(&self, session: &str) -> Result<SessionScreen> {
        self.answer("SessionScreen", json!({ "session": session }))
    }

    /// The latest thing the agent of a running session did: `session` is
    /// what [`Client::session_screen`] takes. The words are the agent's
    /// own, so it is the operator's to read, as a screen is, and is drawn
    /// and never written anywhere. The yard reads it from the harness's
    /// file at each call, and asks for ten seconds between two.
    pub fn session_action(&self, session: &str) -> Result<SessionAction> {
        self.answer("SessionAction", json!({ "session": session }))
    }

    /// The yard's telemetry switch with the install id and the exact next
    /// request, as `yardr telemetry show` prints them: what the operator
    /// sees in the Yard view's Telemetry entry. The operator's to read: on
    /// the listener to
    /// a device of theirs alone. A yard from before the call, and one that
    /// serves it to no device that comes down the link from its edge, says
    /// so; the entry is then not listed.
    pub fn telemetry_show(&self) -> Result<TelemetryPreview> {
        self.answer("TelemetryShow", json!({}))
    }

    /// Turns the yard's telemetry on or off, as `yardr telemetry on` and
    /// `off` do; `actor` is the operator's name. Only an explicit `true`
    /// turns on. The operator's to change: on the listener to a device of
    /// theirs alone, and never down the link from the edge nor from the
    /// router's peer. Made only from the Telemetry entry's own button,
    /// never on a read.
    pub fn telemetry_set(&self, on: bool, actor: &str) -> Result<TelemetryChange> {
        self.answer("TelemetrySet", json!({ "on": on, "actor": actor }))
    }

    /// Turns a switch of the yard on or off, as `yardr settings set` does on
    /// the yard's machine; the switches are `shell_cards`, `general_cards`
    /// and `auto_upgrade`. On is weighty for the first two: `weighed` is the
    /// client's word that its person saw that and passed its confirm, and
    /// goes only where it is said, as for every weighty call. Off takes
    /// none, and `auto_upgrade` none either way. The operator's to change. Not a read: a
    /// timeout on it may have moved the switch.
    pub fn set_switch(
        &self,
        key: &str,
        on: bool,
        actor: &str,
        weighed: bool,
    ) -> Result<SwitchChange> {
        let mut args = json!({ "key": key, "on": on, "actor": actor });
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("SetSwitch", args)
    }

    /// The yard's teammates: one row per address of the standing
    /// `web_jwt_users` mapping, each with its yard user name, role,
    /// email, who invited them and when, and their devices with last
    /// use. A row with devices is paired; a row without is waiting.
    /// The operator's to read: on the listener to a device of theirs
    /// alone, down the link from the edge as an approval. No answer at
    /// all reads as none.
    pub fn teammates(&self) -> Result<Vec<Teammate>> {
        self.list("Teammates", json!({}))
    }

    /// What the session of the crew member `crew` reads at prime that the
    /// operator and the yard set, as `yardr prime --crew` prints it: its
    /// role file, what the prime says of the operator, the titles of its
    /// memories and each depot's rules files. The operator's to read, on
    /// the yard's socket alone: the yard serves no device the call, and
    /// answers one as a method it does not have, down the link from its
    /// edge too, so it is never made at a yard at an address. It refuses
    /// the whole read for a file longer than 1 MiB or one it cannot read,
    /// naming the depot and the file. Made only when the crew drawer
    /// opens.
    pub fn prime(&self, crew: &str) -> Result<PrimeInputs> {
        self.answer("Prime", json!({ "crew": crew }))
    }

    /// The yard's harness kinds in its own order, with the groups and crew
    /// members each is used by and the models its installed agent lists.
    /// The operator's to read: on the socket the operator's alone, and
    /// over the listener a device of the operator's. The yard runs the
    /// agent of each kind in use to list its models, under a 20-second
    /// bound, so an answer can take that long and the window asks only
    /// when it becomes the operator's, when the yard is read whole and
    /// when the Agents view opens.
    ///
    /// Only a yard from before `lists` is asked so: one that keeps lists
    /// would run a command for each of them, and is asked for the one a
    /// person opened ([`Client::model_list`]).
    pub fn providers(&self) -> Result<Providers> {
        self.answer("Providers", json!({}))
    }

    /// The same with the lists of models as the yard keeps them, however
    /// old, and no agent run. It is the first call of a client, since its
    /// answer says whether the yard keeps lists: a kind of an older yard has
    /// no `lists`, and one older still refuses the argument.
    pub fn providers_kept(&self) -> Result<Providers> {
        self.answer("Providers", json!({"skip_models": true}))
    }

    /// The same, with the list of `kind`'s models that `place` would have,
    /// whether it runs that kind or not. The yard answers a list it keeps at
    /// once, and runs the kind's own list command for one it does not, for
    /// up to 20 seconds.
    pub fn model_list(&self, kind: &str, place: &ListFor) -> Result<Providers> {
        self.answer(
            "Providers",
            match place {
                ListFor::Crew(name) => json!({"kind": kind, "crew": name}),
                ListFor::Group(name) => json!({"kind": kind, "group": name}),
                ListFor::New => json!({"kind": kind}),
            },
        )
    }

    /// What the yard's store holds of its providers: the usage windows the
    /// daemon last told of each, which source says the limits of each
    /// harness kind, the groups that are paused and the kinds whose sign-in
    /// was lost. Answered from the store, with no agent and no command run,
    /// so unlike [`Client::providers`] it is cheap and is asked again on the
    /// events that change it. The operator's to read, on the socket and
    /// over the listener for a device of theirs; to any other caller it is
    /// a method the yard does not have.
    pub fn provider_status(&self) -> Result<ProviderStatus> {
        self.answer("ProviderStatus", json!({}))
    }

    /// Every group of the yard in the store's order, with its runner, its
    /// config (the model, the prompt and the login it names), its limit and,
    /// for a manual group, its members: what the Agents view's Agent groups
    /// entry draws. Answered from the store with nothing run, so it is
    /// cheap. The operator's to read: on the socket as any read, over the
    /// listener a device of the operator's; to any other caller it is a
    /// method the yard does not have. No answer at all reads as none.
    pub fn groups(&self) -> Result<Vec<Group>> {
        self.list("Groups", json!({}))
    }

    /// Every route of the yard by stage, each in the order the yard tries
    /// them, those of a depot's own among the yard defaults: what the Agents
    /// view's Routing entry draws of the defaults. Asked as
    /// [`Client::groups`] is.
    pub fn routes(&self) -> Result<Vec<Route>> {
        self.list("Routes", json!({}))
    }

    /// Asks the yard for one step of a harness kind: `install`, `sign_in`,
    /// `off`, `on` or `remove`, never `use`, which made a group, and groups
    /// are made in Build. `install` and `sign_in` file a card on the
    /// providers journal, or answer the one that stands for the step
    /// already (and, for `sign_in` while a login of the kind is led, that
    /// login's own ask), and the card is the person's to answer in Decide.
    /// `off`, `on` and `remove` act at once and answer `done`: `off` pauses
    /// the groups named in `groups` and no other, `on` gives them their limit
    /// back, whoever of the crew runs the kind, and `remove` drops the key
    /// and signs the harness out, which the yard refuses without `weighed`
    /// (the person confirmed it) and while a crew member runs the kind. Each
    /// is refused in one line where it does not apply (`off already:
    /// workers`). `groups` is empty for every step but `off` and `on`, which
    /// go by it in place of the kind; a yard from before it is asked once
    /// more by the kind, whose every group it turns, and no other refusal
    /// asks again. `actor` is the operator, which the socket takes and the
    /// listener reads from the device. Not a read: a timeout may have filed
    /// it or done it.
    pub fn provider_step(
        &self,
        kind: &str,
        step: &str,
        groups: &[String],
        actor: &str,
        weighed: bool,
    ) -> Result<ProviderCard> {
        let by_kind = json!({ "kind": kind, "step": step, "actor": actor, "weighed": weighed });
        if !matches!(step, "off" | "on") {
            return self.answer("ProviderStep", by_kind);
        }
        let by_groups =
            json!({ "groups": groups, "step": step, "actor": actor, "weighed": weighed });
        match self.answer("ProviderStep", by_groups) {
            Err(err) if no_step_groups(&err) => self.answer("ProviderStep", by_kind),
            answered => answered,
        }
    }

    /// The sign-in code of a code card (an open ask with `shows_code`): the
    /// code a harness's device sign-in printed for the person to type on its
    /// page, which the yard holds in memory while the login waits. `actor`
    /// is the user the card is to. The operator's to read, on the socket and
    /// for a device of theirs, sealed or plain. The yard refuses, in the one
    /// line `This code is gone: the login it was for has ended.`, a card
    /// answered, declined or taken back, a code it no longer holds, an ask
    /// that shows none and a user the card is not to; the card shows the
    /// line in the code's place. Changes nothing. The answer is drawn and
    /// kept nowhere, so no error of this call repeats it: an answer with no
    /// string for a code is said without being quoted, where `answer` would
    /// have let serde name the value it found.
    pub fn login_code(&self, bead: &str, ask: u64, actor: &str) -> Result<String> {
        let result = self.call(
            "LoginCode",
            json!({ "bead": bead, "ask": ask, "actor": actor }),
        )?;
        result
            .as_ref()
            .and_then(|result| result.get("code"))
            .and_then(Value::as_str)
            .filter(|code| !code.trim().is_empty())
            .map(str::to_string)
            .ok_or_else(|| Error::Protocol("LoginCode: the answer holds no code".into()))
    }

    /// Files the removal of a teammate: the run ask `user uninvite
    /// <user>` on a new bead, addressed to the yard's operator, and
    /// answers the bead and the ask's seq on it. It files the ask and
    /// no more: approval is the card's path. `actor` is the operator's
    /// name on the socket; a device calls as its user. It refuses a
    /// user the yard has not, one no mapping names, and the caller's
    /// own user.
    pub fn uninvite_teammate(&self, user: &str, actor: &str) -> Result<Uninvited> {
        self.answer("UninviteTeammate", json!({ "user": user, "actor": actor }))
    }

    /// Files the invite of a teammate: the run ask `user invite <name>
    /// --email <email> --role <role>` on a new bead addressed to the yard's
    /// operator, and answers the bead and the ask's seq on it; approval is
    /// the card's path. With `preview` it files nothing and answers the
    /// card's sentences, or the card's refusal (a name taken, an address
    /// mapped, a yard with no edge). `actor` is the caller's name on the
    /// socket; a device calls as its user.
    pub fn invite_teammate(&self, invite: &Invite, preview: bool, actor: &str) -> Result<Invited> {
        self.answer(
            "InviteTeammate",
            json!({
                "name": invite.name,
                "email": invite.email,
                "role": invite.role,
                "crew_talk": invite.crew_talk,
                "preview": preview,
                "actor": actor,
            }),
        )
    }

    /// Opens a pairing for the device `name` of `user`: the reply's code
    /// is good for 10 minutes and for one device. A yard has one such
    /// pairing open at a time: opening while one lives, for a user the
    /// yard has not, or for a device the user has, is refused, as is a
    /// name the yard will not pair. `actor` is the operator's name. The
    /// operator's to open: the yard serves the call on its socket alone,
    /// never to a device. The reply names no QR string: read the state
    /// for it. When the call ends without a reply the pairing may have
    /// opened: read the state, and never say it opened.
    pub fn device_pair_open(&self, user: &str, name: &str, actor: &str) -> Result<DevicePairing> {
        self.answer(
            "DevicePairOpen",
            json!({ "user": user, "name": name, "actor": actor }),
        )
    }

    /// The yard's open device pairing back: the device, the code as it was
    /// shown when it opened, when it runs out, and the QR string a phone
    /// scans in place of typing. None is no pairing open. The operator's
    /// to read: the yard serves the call on its socket alone, never to a
    /// device.
    pub fn device_pair_state(&self) -> Result<Option<DevicePairing>> {
        let state: Result<DevicePairing> = self.answer("DevicePairState", json!({}));
        match state {
            Err(err) if err.not_found() => Ok(None),
            result => result.map(Some),
        }
    }

    /// Ends the yard's open device pairing: nothing is added, and the code
    /// is good for nothing then. With no pairing open the error is
    /// not-found. `actor` is the operator's name. The operator's to end:
    /// the yard serves the call on its socket alone, never to a device.
    /// When the call ends without a reply the pairing may have ended:
    /// read the state, and never say it ended.
    pub fn device_pair_close(&self, actor: &str) -> Result<()> {
        self.call("DevicePairClose", json!({ "actor": actor }))
            .map(drop)
    }

    /// Ends the open pairing of the user themselves: nothing is added,
    /// and the code is good for nothing then. Another user's pairing,
    /// and none, are both no pairing to them, with the error not-found.
    /// The yard serves the call on its socket and to any device, with
    /// its user held to the device's own; `user` is the caller's. When
    /// the call ends without a reply the pairing may have ended: the
    /// caller says the yard did not answer, and never says it ended.
    pub fn device_pair_close_self(&self, user: &str) -> Result<()> {
        self.call("DevicePairCloseSelf", json!({ "user": user }))
            .map(drop)
    }

    /// One bead whole: body, stage, labels, notes, its asks with their
    /// options, recommendation and state, and the about-beads.
    pub fn bead(&self, bead: &str) -> Result<Bead> {
        self.answer("Bead", json!({ "bead": bead }))
    }

    /// The beads, depots, lines and crew members that every one of `words`
    /// is found in, as `viewer` may read them. With `full` the bodies and
    /// notes are looked through too, of the open beads and those closed of
    /// late, and with `all` beside it of every bead. The yard keeps the
    /// words in no log, and neither does this.
    pub fn search(&self, words: &str, full: bool, all: bool, viewer: &str) -> Result<Found> {
        self.answer(
            "Search",
            json!({ "words": words, "full": full, "all": all, "viewer": viewer }),
        )
    }

    /// The published pages `viewer` may read, newest publication first, as
    /// the yard lists them. Over the network, through the edge too, the yard
    /// serves the device's own user and refuses a `viewer` that names
    /// another.
    pub fn pages(&self, viewer: &str) -> Result<Vec<PageRow>> {
        self.answer("Pages", json!({ "viewer": viewer }))
    }

    /// One published page whole, as `viewer` may read it: the page bead,
    /// whose notes with files are its versions, oldest first, and whose
    /// notes with none are its comments. A page `viewer` may not read is
    /// answered as missing (not-found), as one that is not there.
    pub fn page(&self, id: &str, viewer: &str) -> Result<Bead> {
        self.answer("Bead", json!({ "bead": id, "viewer": viewer }))
    }

    /// The links for someone outside that stand on the page `page`, first
    /// made first, each with its address where the yard can tell it. The
    /// page's originator's or an operator's to read, on the listener alone:
    /// the socket answers it as a method the yard does not have.
    pub fn links_of_page(&self, page: &str, actor: &str) -> Result<Vec<PageLink>> {
        let answer = self.call("LinksOfPage", json!({ "page": page, "actor": actor }));
        Ok(unquoted::<Option<_>>("LinksOfPage", answer)?.unwrap_or_default())
    }

    /// Makes a link to the page `page` that stands for `days` days and shows
    /// `version` of it, or with 0 the current one as it changes, and answers
    /// it with its address. The yard asks its edge for the address, for up to
    /// 20 seconds, which the usual wait covers. One try, whatever comes of
    /// it: a yard that replaces itself is not asked again as [`Client::call`]
    /// asks, since a second call makes a second link.
    pub fn make_page_link(
        &self,
        page: &str,
        version: u64,
        days: u64,
        actor: &str,
    ) -> Result<PageLink> {
        let args = json!({ "page": page, "version": version, "days": days, "actor": actor });
        let answer = self.call_once("MakePageLink", &args, CALL_TIMEOUT);
        let link: PageLink = unquoted("MakePageLink", answer.map(|reply| reply.result))?;
        match link.id.is_empty() || link.address.is_none() {
            true => Err(unreadable("MakePageLink")),
            false => Ok(link),
        }
    }

    /// Ends the link `link` of the page `page`: its address opens nothing
    /// from the next request.
    pub fn end_page_link(&self, page: &str, link: &str, actor: &str) -> Result<()> {
        self.call(
            "EndPageLink",
            json!({ "page": page, "link": link, "actor": actor }),
        )
        .map(drop)
    }

    /// Picks an option with words alongside, or answers an ask with no
    /// options with words (no `picks`). Words alone on an ask with options
    /// are refused, and go as a plain note instead. One pick goes as
    /// `option`, as it always did, so that a yard from before several picks
    /// takes it; two or more, on an ask that takes several, go as `picks`
    /// alone, since the yard refuses `option` beside them. `weighed` is the
    /// client's word that its person saw the card's weight and passed its
    /// gate: a mapping pick writes a user's identity and is refused
    /// without it. It goes only where it is said: a yard from before the
    /// argument takes the call as it always did. `shown` is how many
    /// follow-on commands the card the person picked on drew, which the
    /// yard holds the pick to; it goes only above 0, as `weighed` does.
    #[allow(clippy::too_many_arguments)]
    pub fn answer_ask(
        &self,
        bead: &str,
        ask: u64,
        picks: &[u64],
        words: &str,
        actor: &str,
        weighed: bool,
        shown: usize,
    ) -> Result<()> {
        let mut args = json!({ "bead": bead, "ask": ask, "actor": actor });
        match picks {
            [] => args["option"] = json!(0),
            [option] => args["option"] = json!(option),
            picks => args["picks"] = json!(picks),
        }
        if !words.is_empty() {
            args["words"] = json!(words);
        }
        if weighed {
            args["weighed"] = json!(true);
        }
        if shown > 0 {
            args["shown"] = json!(shown);
        }
        self.call("AnswerAsk", args).map(drop)
    }

    /// Makes one move `Waiting` offered the person, from the revision its row
    /// was read at, with `note` in the same write where it holds words. The
    /// yard takes exactly one of an outcome and a stage, so the move says
    /// which by its kind: the outcome of a `done`, the stage of an `advance`;
    /// a kind this build does not know is refused before any call. A call
    /// that ends without a reply may have moved the bead: it is not in
    /// `READS`, and the caller never makes it again, but reads the queue and
    /// the bead for what the yard says. The Waiting card makes it next, so
    /// until that lands only the tests do.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn move_bead(
        &self,
        bead: &str,
        how: &Move,
        note: &str,
        revision: &str,
        actor: &str,
    ) -> Result<Moved> {
        let mut args = json!({ "bead": bead, "revision": revision, "actor": actor });
        match how.kind.as_str() {
            "done" => args["outcome"] = json!(how.outcome),
            "advance" => args["to"] = json!(how.to),
            kind => {
                return Err(Error::Protocol(format!(
                    "a move of kind {kind:?}, which this footplate cannot make"
                )));
            }
        }
        if !note.trim().is_empty() {
            args["note"] = json!(note);
        }
        self.answer("MoveBead", args)
    }

    /// Answers a secret ask: each name of the ask with the value the person
    /// typed. The yard writes the values to the file the source's
    /// credential is read from and answers the names and the file. A value
    /// is the person's secret: it is in this call's body and in nothing
    /// else of the client, no error and no log. `weighed` is the client's
    /// word that its person saw the card's weight and passed its gate:
    /// every secret ask is weighty, and the yard refuses one without it.
    /// It goes only where it is said: a yard from before the argument
    /// takes the call as it always did.
    pub fn give_secret(
        &self,
        bead: &str,
        ask: u64,
        values: &[(String, String)],
        actor: &str,
        weighed: bool,
    ) -> Result<Given> {
        let values: serde_json::Map<String, Value> = values
            .iter()
            .map(|(name, value)| (name.clone(), json!(value)))
            .collect();
        let mut args = json!({ "bead": bead, "ask": ask, "values": values, "actor": actor });
        if weighed {
            args["weighed"] = json!(true);
        }
        self.answer("GiveSecret", args)
    }

    /// Approves a run ask: the yard runs the command the ask holds, as its
    /// operator, and answers the command as it ran with what it printed.
    /// The call names the ask and nothing of the command: the yard runs
    /// what it stored, never what a client sends. `weighed` is the
    /// client's word that its person saw the card's weight and passed its
    /// gate: a weighty card is refused without it. It goes only where it
    /// is said: a yard from before the argument takes the call as it
    /// always did. `shown` is how many follow-on commands the card the
    /// person approved on drew: the yard refuses an approval that drew
    /// fewer than the card carries, and runs nothing. It goes only above 0.
    pub fn approve_ask(
        &self,
        bead: &str,
        ask: u64,
        actor: &str,
        weighed: bool,
        shown: usize,
    ) -> Result<Approved> {
        // The one call whose arguments go in two forms. The yard's listener
        // takes every call's by name and no other way. Its socket takes
        // them by name only for the calls its API page names, and this one
        // is on that page only once the listener serves it: until then the
        // socket takes them in their order, which it takes of every call
        // (`bead, ask, actor, weighed, values, shown`). The trailing words
        // are left out where they are unsaid, as a yard from before them
        // takes the call; `shown` stands sixth, after a `values` of null,
        // since this window gives no values with an approval.
        let args = if self.is_remote() {
            let mut args = json!({ "bead": bead, "ask": ask, "actor": actor });
            if weighed {
                args["weighed"] = json!(true);
            }
            if shown > 0 {
                args["shown"] = json!(shown);
            }
            args
        } else if shown > 0 {
            json!([bead, ask, actor, weighed, null, shown])
        } else if weighed {
            json!([bead, ask, actor, true])
        } else {
            json!([bead, ask, actor])
        };
        self.answer("ApproveAsk", args)
    }

    /// Puts the ask aside: it leaves the queue and comes back as the yard
    /// says.
    pub fn defer_ask(&self, bead: &str, ask: u64, actor: &str) -> Result<()> {
        self.call(
            "DeferAsk",
            json!({ "bead": bead, "ask": ask, "actor": actor }),
        )
        .map(drop)
    }

    /// Ends the ask with no option picked: the person will not decide it.
    pub fn decline_ask(&self, bead: &str, ask: u64, words: &str, actor: &str) -> Result<()> {
        self.call(
            "DeclineAsk",
            json!({ "bead": bead, "ask": ask, "words": words, "actor": actor }),
        )
        .map(drop)
    }

    /// Puts a plain note on the bead, with the files `files` names by the
    /// hash `PutBlob` answered, each with its base name. Words about a
    /// question with no option chosen go here, and leave the ask open; a
    /// note with a file needs its words. A yard from before notes carried
    /// files refuses the argument, in its words.
    pub fn add_note(&self, bead: &str, text: &str, actor: &str, files: &[BlobFile]) -> Result<()> {
        let mut args = json!({ "bead": bead, "text": text, "actor": actor });
        if !files.is_empty() {
            args["files"] = json!(files);
        }
        self.call("AddNote", args).map(drop)
    }

    /// Puts a comment on the page `bead` that points at one slide or frame
    /// of it: the element `id` of the page file `hash`, which ties it to
    /// that version's bytes. The yard refuses a place its versions do not
    /// list. A comment on the whole page is [`Client::add_note`].
    pub fn comment_page(
        &self,
        bead: &str,
        text: &str,
        hash: &str,
        id: &str,
        actor: &str,
    ) -> Result<()> {
        let at = format!("{hash}#{id}");
        self.call(
            "CommentPage",
            json!({ "bead": bead, "text": text, "at": at, "actor": actor }),
        )
        .map(drop)
    }

    /// Sends mail to a crew member or a user of this yard, with the files
    /// `files` names by the hash `PutBlob` answered, each with its base
    /// name. With one, the text may be empty. `on` is the one line the
    /// window says of what it showed as the mail was written
    /// (`model::on_line`), which the yard shows behind the sender; left
    /// empty, the call is the one it always was. A yard from before `on`
    /// refuses the argument before it runs anything, in its words: the mail
    /// is then sent once more without it, since the line is a courtesy and
    /// the mail is not.
    pub fn mail(
        &self,
        to: &str,
        text: &str,
        actor: &str,
        files: &[BlobFile],
        on: &str,
    ) -> Result<()> {
        let mut args = json!({ "to": to, "text": text, "actor": actor });
        if !files.is_empty() {
            args["files"] = json!(files);
        }
        if on.is_empty() {
            return self.call("Mail", args).map(drop);
        }
        let plain = args.clone();
        args["on"] = json!(on);
        match self.call("Mail", args) {
            Err(err) if no_mail_on(&err) => self.call("Mail", plain).map(drop),
            sent => sent.map(drop),
        }
    }

    /// Answers the mail `seq`, one of the user's own, as mail to whoever
    /// wrote it, with `files` as [`Client::mail`] carries them: the yard reads
    /// the recipient from the letter and records which one it answers. The
    /// text is never empty, whatever files go with it. The call has no `on`,
    /// and the yard refuses an argument it does not know, so none is sent. A
    /// yard from before the call says it has no such method.
    pub fn reply_mail(&self, seq: u64, text: &str, actor: &str, files: &[BlobFile]) -> Result<()> {
        let mut args = json!({ "mail": seq, "message": text, "actor": actor });
        if !files.is_empty() {
            args["files"] = json!(files);
        }
        self.call("ReplyMail", args).map(drop)
    }

    /// Gives the yard a file: any bytes under the cap, for mail or a note
    /// to carry. What it is the yard reads from the bytes; its name goes
    /// on the mail or the note, not here. A file of up to
    /// [`BLOB_PART_BYTES`] goes whole in one call. A larger one goes in
    /// parts of that size, since a call through the edge is bounded to 1
    /// MiB and a whole file is a third more than its bytes in base64; a yard
    /// from before `PutBlobPart` is sent it whole, as it always was, which
    /// the edge may refuse ([`Error::too_large`]).
    pub fn put_blob(&self, bytes: &[u8]) -> Result<BlobRef> {
        if bytes.len() <= BLOB_PART_BYTES {
            return self.put_blob_whole(bytes);
        }
        match self.put_blob_parts(bytes) {
            Err(err) if no_blob_part(&err) => self.put_blob_whole(bytes),
            done => done,
        }
    }

    fn put_blob_whole(&self, bytes: &[u8]) -> Result<BlobRef> {
        self.answer("PutBlob", json!({ "data": BASE64.encode(bytes) }))
    }

    /// The file in parts, in order, each from where the yard says it holds
    /// the file to: the answer of the part that makes it whole carries the
    /// file, and is the answer. A part the yard refuses for starting past
    /// what it holds is sent again from there, once for the file: the yard
    /// lost what it had, and says where it is. Every other refusal, and a
    /// second of that one, is the call's.
    fn put_blob_parts(&self, bytes: &[u8]) -> Result<BlobRef> {
        let hash = crate::fetch::sha256(bytes);
        let mut at = 0;
        let mut resent = false;
        loop {
            let end = bytes.len().min(at + BLOB_PART_BYTES);
            let part: Result<BlobPart> = self.answer(
                "PutBlobPart",
                json!({
                    "hash": hash,
                    "bytes": bytes.len(),
                    "offset": at,
                    "data": BASE64.encode(&bytes[at..end]),
                }),
            );
            match part {
                Ok(BlobPart {
                    blob: Some(blob), ..
                }) => return Ok(blob),
                // The yard holds more than it did, and no more than the
                // file: that is where the next part starts. Anything else
                // would send the same part again for ever.
                Ok(BlobPart { received, .. })
                    if (at as u64) < received && received <= bytes.len() as u64 =>
                {
                    at = received as usize;
                }
                Ok(BlobPart { received, .. }) => {
                    return Err(Error::Protocol(format!(
                        "PutBlobPart: the yard holds {received} bytes of a file of {}, after a part at {at}",
                        bytes.len()
                    )));
                }
                Err(err) => match blob_held(&err) {
                    Some(held) if !resent && held < at => {
                        resent = true;
                        at = held;
                    }
                    _ => return Err(err),
                },
            }
        }
    }

    /// The bytes of an image, `None` for a hash the yard does not hold: it
    /// removes an image once no mail it still has names it.
    pub fn blob(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        // The hash is what a letter said, and goes into the request's first
        // line: one that is no hex is no image of the yard's.
        if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let path = format!("/blobs/{hash}");
        let (status, bytes, request, refusal) = self.get_body(
            &path,
            "Connection: close\r\n",
            Some(CALL_TIMEOUT),
            |status| status == 200 || self.hosted() && matches!(status, 403 | 503 | 504 | 429),
        )?;
        let sent = Sent {
            verb: "GET",
            path: &path,
            limit: Some(CALL_TIMEOUT),
            request: request.as_deref(),
            status: Some(status),
        };
        self.blob_of(hash, status, refusal.as_deref(), bytes)
            .map_err(|err| sent.failed(err))
    }

    /// The image `hash`, from the answer to its request: its bytes, none
    /// for one the yard does not hold, or why it is neither.
    fn blob_of(
        &self,
        hash: &str,
        status: u16,
        refusal: Option<&str>,
        bytes: Vec<u8>,
    ) -> Result<Option<Vec<u8>>> {
        // Through the edge, a 403 is the router's noYard where no yard
        // is ready, and a 503, 504 or 429 its refuseCall for the link,
        // not this call's own refusal; of any other shape today's arms
        // run, on the status alone.
        if self.hosted()
            && let Some(edge) =
                no_yard(status, &bytes).or_else(|| edge_call_refusal(status, refusal, &bytes))
        {
            return Err(edge);
        }
        match status {
            200 => Ok(Some(bytes)),
            404 => Ok(None),
            _ => Err(Error::Protocol(format!(
                "the image {hash}: status {status}"
            ))),
        }
    }

    /// Queues mail to one of a linked yard, `<to>@<peer>`, with the files
    /// `files` names as for [`Client::mail`]. The yard refuses mail with one
    /// when the link does not carry files, and says why.
    pub fn mail_peer(
        &self,
        to: &str,
        peer: &str,
        text: &str,
        actor: &str,
        files: &[BlobFile],
    ) -> Result<Queued> {
        let mut args = json!({ "to": to, "peer": peer, "text": text, "actor": actor });
        if !files.is_empty() {
            args["files"] = json!(files);
        }
        self.answer("MailPeer", args)
    }

    /// Puts the party `actor`'s reaction on the mail `seq`: one of the
    /// yard's fixed set, or `""` to take it away. One party holds one
    /// reaction: a new one replaces the old one. It answers nothing; the
    /// reaction is then a `reaction` event in the stream, and `reactions`
    /// on the letter.
    pub fn react(&self, seq: u64, emoji: &str, actor: &str) -> Result<()> {
        self.call(
            "React",
            json!({ "seq": seq, "emoji": emoji, "actor": actor }),
        )
        .map(drop)
    }

    /// The mail between the user `a` and `b`, oldest first, newer than
    /// `after`.
    pub fn conversation(&self, a: &str, b: &str, after: u64) -> Result<Vec<Letter>> {
        self.list("Conversation", json!({ "a": a, "b": b, "after": after }))
    }

    /// The newest `limit` mails between the user `a` and `b` that are older
    /// than the seq `before` (0: the newest of all), oldest first, and
    /// whether there are older ones still.
    ///
    /// A yard built before it had pages has no such arguments. One refuses
    /// them, and is asked for the conversation whole instead; one that
    /// answers everything to them says nothing of more. Either way the
    /// page is all there is, so nothing is asked for after it.
    pub fn conversation_page(&self, a: &str, b: &str, limit: u64, before: u64) -> Result<Page> {
        let mut args = json!({ "a": a, "b": b, "limit": limit });
        if before > 0 {
            args["before"] = json!(before);
        }
        match self.reply("Conversation", args) {
            Ok(reply) => {
                let letters: Option<Vec<Letter>> =
                    serde_json::from_value(reply.result.unwrap_or(Value::Null))
                        .map_err(|err| Error::Protocol(format!("Conversation: {err}")))?;
                Ok(Page {
                    letters: letters.unwrap_or_default(),
                    more: reply.more,
                })
            }
            // The code says no more than that the call was refused, and the
            // message is not to be read: whatever it was, the call without
            // the new arguments is refused for it again.
            Err(Error::Refused { code, .. }) if code == "error" => {
                let mut letters = self.conversation(a, b, 0)?;
                letters.retain(|l| before == 0 || l.seq < before);
                Ok(Page {
                    letters,
                    more: false,
                })
            }
            Err(err) => Err(err),
        }
    }

    /// The stream of events after a seq: those the yard still has, then
    /// every one as it happens. It ends when the server goes away. Its
    /// answer is waited for `quiet` long, and so is each event: a stream
    /// that says nothing for that long between two events gives
    /// [`Error::Silent`] and may be read on, and one that stops in the
    /// middle of an event has ended.
    pub fn events(&self, after: u64, quiet: Duration) -> Result<Events> {
        self.lines(&format!("/events?after={after}"), quiet, true)
    }

    /// The stream of a session's screen: the whole of it, then what changes,
    /// as it changes (docs/api.md of the yardr repository, "A session's pane,
    /// live"). `session` is as [`Client::session_screen`] takes it, and so
    /// is who may read it. The yard waits for the first frame before it
    /// answers, so its answer is waited for [`SCREEN_QUIET`] long and asked
    /// for once: a yard that does not serve the stream, for whatever reason,
    /// has the screen read by the call, and a second wait would only hold
    /// that up.
    pub fn screen_stream(&self, session: &str) -> Result<ScreenLines> {
        let path = format!("/screen?session={}", query_value(session));
        self.lines(&path, SCREEN_QUIET, false)
    }

    /// Types into the pane of a running session, as the operator, who passed
    /// the system's unlock as typing was turned on. One try, whatever comes of
    /// it: a yard that replaces itself is not asked again as [`Client::call`]
    /// asks, since a key typed twice may answer twice, and one that got no
    /// answer may have been typed. No error of this call repeats what was
    /// typed or answered.
    pub fn type_session(&self, session: &str, typed: &PaneKeys) -> Result<PaneTyped> {
        let keys: Vec<Value> = typed
            .keys
            .iter()
            .map(|key| match key {
                PaneKey::Text(text) => json!({ "text": text }),
                PaneKey::Key(key) => json!({ "key": key }),
            })
            .collect();
        let args = json!({ "session": session, "typing": {
            "kind": if typed.sentence { "sentence" } else { "key" },
            "unlocked": true,
            "program": typed.program,
            "rows": &*typed.rows,
            "keys": keys,
        }});
        let reply = self.call_once("TypeSession", &args, TYPE_TIMEOUT)?;
        serde_json::from_value(reply.result.unwrap_or_else(|| json!({})))
            .map_err(|_| Error::Protocol("TypeSession: the answer cannot be read".into()))
    }

    /// Opens the stream at `path`, whose every line is one `T`. Where
    /// `again`, one the yard is slow to answer is asked for once more.
    fn lines<T>(&self, path: &str, quiet: Duration, again: bool) -> Result<Lines<T>> {
        if self.sealed() {
            return self.sealed_lines(path, quiet);
        }
        let headers = "Accept: application/x-ndjson\r\n";
        let (status, body) = match again {
            true => self.send("GET", path, headers, "", Some(quiet), true)?,
            false => self
                .send_once("GET", path, headers, "", Some(quiet), true)
                .map_err(|err| slow_error(err, true))?,
        };
        let request = body.request.clone();
        let sent = Sent {
            verb: "GET",
            path,
            limit: Some(quiet),
            request: request.as_deref(),
            status: Some(status),
        };
        self.lines_of(status, body).map_err(|err| sent.failed(err))
    }

    /// The stream at `path` of a sealed yard: one marked outer call,
    /// whose answer's records are opened against its call as they
    /// cross, each value a line of the joined plaintext after its
    /// sealed head. The stream is waited for as a plain one is, and
    /// a silence, a gap and a truncation are told as a plain one's
    /// are.
    fn sealed_lines<T>(&self, path: &str, quiet: Duration) -> Result<Lines<T>> {
        // A session the yard forgot is founded again once, at once, and
        // the same stream opened on it, as a call is sent again
        // ([`Client::sealed_exchange`]).
        let mut again = true;
        let (session, call, binding, status, refuser, body) = loop {
            let (session, fresh) = self.sealed_session()?;
            let call = e2e::random16().map_err(|why| sealed_refusal(&why))?;
            let binding = e2e::FirstBinding::marked("long-lived");
            let head = json!({
                "method": "GET",
                "path": format!("/user{path}"),
                "header": { "Accept": ["application/x-ndjson"] },
            })
            .to_string();
            let run = session
                .seal_whole(&call, &binding, &join_head(head.as_bytes(), &[]))
                .map_err(|why| Error::Protocol(format!("the sealed stream: {why}")))?;
            let (status, refuser, body) = self.outer_post(
                &run,
                Some(&base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(call)),
                true,
                Some(quiet),
            )?;
            if self.session_gone(status, refuser, &session) && again && !fresh {
                again = false;
                continue;
            }
            break (session, call, binding, status, refuser, body);
        };
        if status != 200 {
            let refusal = body.refusal.clone();
            let mut body = body;
            let bytes = read_bounded(&mut body, PAIR_ANSWER_LIMIT).unwrap_or_default();
            return Err(self.sealed_outer_error(
                false,
                status,
                refuser,
                &bytes,
                refusal.as_deref(),
            ));
        }
        let stop = body.conn.get_ref().event_stop()?;
        let lines = SealedRead::open(body, session, &call, &binding)?;
        Ok(Lines::new(Box::new(lines), stop))
    }

    /// The stream, from the answer that opens it: its head read, or why it
    /// is none.
    fn lines_of<T>(&self, status: u16, mut body: Body) -> Result<Lines<T>> {
        // Through the edge, a 403 is the router's noYard where no yard
        // is ready, and a 503, a 504 or a 429 may be its own for the link,
        // not this call's own refusal; of any other shape today's arm runs,
        // on the status alone.
        if self.hosted() && matches!(status, 403 | 429 | 503 | 504) {
            let refusal = body.refusal.clone();
            let mut bytes = Vec::new();
            body.read_to_end(&mut bytes)
                .map_err(|err| slow_or_down(err, true))?;
            if let Some(edge) = no_yard(status, &bytes)
                .or_else(|| edge_call_refusal(status, refusal.as_deref(), &bytes))
            {
                return Err(edge);
            }
        }
        if status != 200 {
            return Err(Error::Protocol(format!(
                "the stream answered status {status}"
            )));
        }
        let stop = body.conn.get_ref().event_stop()?;
        Ok(Lines::new(Box::new(body), stop))
    }

    /// Which of `me`'s beads were added or closed after `after`
    /// through `until`, by bead, in the order they changed: the created
    /// and closed events with them as originator. The timetable's
    /// catch-up reads it for what changed while nobody followed: `after`
    /// is when Timetable was last open, `until` the head it was read at.
    /// Nothing is asked where there is no gap: a stream past the head
    /// would wait for what happens next. Past `until` the stream is
    /// left: what happens next comes down the follower's own. What the
    /// yard no longer has is quietly missed. A stream that sends more
    /// events than the gap holds seqs is not describing the gap, and is
    /// left where it outruns it: the gap holds one event of each seq
    /// after `after` through `until`, and no more, so the catch-up
    /// cannot be held open for ever by a yard replaying a seq it has
    /// already sent.
    pub fn timetable_news(&self, me: &str, after: u64, until: u64) -> Result<Vec<String>> {
        if after >= until {
            return Ok(Vec::new());
        }
        // The gap's events are the yard's already, and come at once.
        let events = self.events(after, CALL_TIMEOUT)?;
        let most = until - after;
        let mut read = 0;
        let mut seen = HashSet::new();
        let mut news = Vec::new();
        for event in events {
            let event = event?;
            read += 1;
            if event.seq > until || read > most {
                break;
            }
            if event.timetable_news(me) && seen.insert(event.bead.clone()) {
                news.push(event.bead);
            }
            if event.seq == until {
                break;
            }
        }
        Ok(news)
    }

    fn answer<T: DeserializeOwned>(&self, method: &str, args: Value) -> Result<T> {
        let result = self.call(method, args)?.unwrap_or(Value::Null);
        serde_json::from_value(result).map_err(|err| Error::Protocol(format!("{method}: {err}")))
    }

    fn list<T: DeserializeOwned>(&self, method: &str, args: Value) -> Result<Vec<T>> {
        Ok(self
            .answer::<Option<Vec<T>>>(method, args)?
            .unwrap_or_default())
    }

    /// Makes a call and gives its result, if it answered one. A server that
    /// is replacing itself did not run the call: it is made again, also
    /// through the moment in which nothing listens between the two builds.
    fn call(&self, method: &str, args: Value) -> Result<Option<Value>> {
        self.reply(method, args).map(|reply| reply.result)
    }

    /// As [`Client::call`], with what the reply says beside its result.
    fn reply(&self, method: &str, args: Value) -> Result<Reply> {
        let mut replacing: Option<Instant> = None;
        loop {
            let reply = self.call_once(method, &args, CALL_TIMEOUT);
            let again = match &reply {
                Err(Error::Refused { code, .. }) => code == REPLACING,
                Err(Error::Down(_)) => replacing.is_some(),
                _ => false,
            };
            if !again || replacing.get_or_insert_with(Instant::now).elapsed() >= REPLACING_PATIENCE
            {
                return reply;
            }
            thread::sleep(REPLACING_PAUSE);
        }
    }

    /// One try of a call at a sealed yard: the call sealed as one
    /// inner call, and its sealed answer read as a plain one's is,
    /// but for the edge's own shapes, which the outer answer already
    /// told. An inner 404 is no device's absence — the call was
    /// served, sealed — and reads as what it is.
    fn sealed_call_once(&self, method: &str, args: &Value, timeout: Duration) -> Result<Reply> {
        let body = args.to_string();
        let path = format!("/call/{method}");
        let (status, bytes, request) = self
            .sealed_exchange(
                "POST",
                &format!("/user/call/{method}"),
                &[("Content-Type", "application/json")],
                body.as_bytes(),
                false,
                timeout,
            )
            .map_err(|err| sealed_call_error(err, reads(method)))?;
        let sent = Sent {
            verb: "POST",
            path: &path,
            limit: Some(timeout),
            request: request.as_deref(),
            status: Some(status),
        };
        let reply: Reply = serde_json::from_slice(&bytes).map_err(|err| {
            sent.failed(Error::Protocol(format!(
                "{method}: status {status}, and no JSON object ({err})"
            )))
        })?;
        if let Some(Refusal { code, message }) = reply.error {
            return Err(sent.failed(Error::Refused { code, message }));
        }
        if status != 200 {
            return Err(sent.failed(Error::Protocol(format!("{method}: status {status}"))));
        }
        Ok(reply)
    }

    /// One try of a call, its answer waited for `timeout`. A try that fails
    /// leaves its line ([`Sent`]), with the edge's id where the answer's head
    /// carried one.
    fn call_once(&self, method: &str, args: &Value, timeout: Duration) -> Result<Reply> {
        if self.sealed() {
            return self.sealed_call_once(method, args, timeout);
        }
        let body = args.to_string();
        let path = format!("/call/{method}");
        let (status, mut reply) = self.send(
            "POST",
            &path,
            &format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            ),
            &body,
            Some(timeout),
            reads(method),
        )?;
        let request = reply.request.clone();
        let sent = Sent {
            verb: "POST",
            path: &path,
            limit: Some(timeout),
            request: request.as_deref(),
            status: Some(status),
        };
        self.reply_of(method, status, &mut reply)
            .map_err(|err| sent.failed(err))
    }

    /// What the answer to a call says, its head read: the reply, or why it
    /// is none.
    fn reply_of(&self, method: &str, status: u16, reply: &mut Body) -> Result<Reply> {
        // No call is answered 404 by a yard: at an address it is the answer
        // of one with nothing under /user/.
        if status == 404 && self.is_remote() {
            return Err(Error::NoDevice);
        }
        let mut bytes = Vec::new();
        reply
            .read_to_end(&mut bytes)
            .map_err(|err| slow_or_down(err, reads(method)))?;
        // Through the edge, a 403 is the router's noYard where no yard
        // is ready, and a 503, 504 or 429 its refuseCall for the link,
        // before the Reply parse the edge's string-error body is none of;
        // of any other shape today's parse runs.
        if self.hosted()
            && status == 403
            && let Some(edge) = no_yard(status, &bytes)
        {
            return Err(edge);
        }
        if self.hosted()
            && matches!(status, 503 | 504 | 429)
            && let Some(edge) = edge_call_refusal(status, reply.refusal.as_deref(), &bytes)
        {
            return Err(edge);
        }
        // And a 413 its readBody answers for a call past 1 MiB, in the
        // same shape.
        if self.hosted()
            && status == 413
            && let Some(edge) = edge_too_large(status, &bytes)
        {
            return Err(edge);
        }
        // An error has its status with it (200, or 503 while replacing), so
        // the body is read first, and the status only when it says nothing.
        let reply: Reply = serde_json::from_slice(&bytes).map_err(|err| {
            Error::Protocol(format!(
                "{method}: status {status}, and no JSON object ({err})"
            ))
        })?;
        if let Some(Refusal { code, message }) = reply.error {
            return Err(Error::Refused { code, message });
        }
        if status != 200 {
            return Err(Error::Protocol(format!("{method}: status {status}")));
        }
        Ok(reply)
    }
}

/// A sealed stream's plaintext as it is opened record by record:
/// the records of one outer answer, each opened against its call,
/// joined after the answer's sealed head. It reads as the outer
/// body does, so a silence of the outer stream is a silence here,
/// and a record that will not open, a gap, or an outer ending with
/// no final record ends the stream as a cut.
struct SealedRead {
    records: e2e::RecordReader<Body>,
    opener: e2e::CallOpener,
    plain: std::collections::VecDeque<u8>,
    ended: bool,
}

impl SealedRead {
    /// Opens a sealed stream on its outer body: its first records
    /// are read until the answer's sealed head stands whole, and
    /// what it says is checked as a plain stream's head is. The
    /// body after the head is what reads from here.
    fn open(
        body: Body,
        session: Arc<e2e::Session>,
        call: &[u8; e2e::CALL_SIZE],
        binding: &e2e::FirstBinding,
    ) -> Result<SealedRead> {
        let mut read = SealedRead {
            records: e2e::RecordReader::new(body),
            opener: e2e::CallOpener::new(session, call, binding),
            plain: std::collections::VecDeque::new(),
            ended: false,
        };
        // The head stands at the front of the joined plaintext: read
        // records until it and the length that names it stand whole.
        let mut head = Vec::new();
        let status = loop {
            if head.len() >= 4 {
                let n =
                    u32::from_be_bytes(head[..4].try_into().expect("a length's length")) as usize;
                if head.len() >= 4 + n {
                    let answer: SealedHead = serde_json::from_slice(&head[4..4 + n])
                        .map_err(|err| Error::Protocol(format!("the sealed stream: {err}")))?;
                    read.plain.extend(&head[4 + n..]);
                    break answer.status;
                }
            }
            match read.records.next_message() {
                Ok(Some(msg)) => {
                    let (plain, _) = read
                        .opener
                        .open(&msg)
                        .map_err(|why| Error::Protocol(format!("the sealed stream: {why}")))?;
                    head.extend_from_slice(&plain);
                }
                Ok(None) => {
                    return Err(Error::Protocol(
                        "the sealed stream ended before its head".into(),
                    ));
                }
                Err(err) => return Err(Error::Down(err)),
            }
        };
        if status != 200 {
            return Err(Error::Protocol(format!(
                "the stream answered status {status}"
            )));
        }
        Ok(read)
    }
}

impl Read for SealedRead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if !self.plain.is_empty() {
                let n = self.plain.len().min(buf.len());
                for slot in &mut buf[..n] {
                    *slot = self.plain.pop_front().expect("a byte counted");
                }
                return Ok(n);
            }
            if self.ended {
                return Ok(0);
            }
            match self.records.next_message()? {
                Some(msg) => {
                    let (plain, _) = self
                        .opener
                        .open(&msg)
                        .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why))?;
                    self.plain.extend(plain);
                }
                None => {
                    self.opener
                        .close()
                        .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why))?;
                    self.ended = true;
                }
            }
        }
    }
}

/// What a stream says, one `T` a line, until it ends.
pub struct Lines<T> {
    lines: BufReader<Box<dyn Read + Send>>,
    /// What is read of the next one: kept over a silence, so that one
    /// that stopped mid-line is told from one between two lines.
    line: String,
    stop: EventStop,
    of: std::marker::PhantomData<fn() -> T>,
}

/// The events of the yard's log, as they happen.
pub type Events = Lines<Event>;

/// The frames of a session's screen, as it changes.
pub type ScreenLines = Lines<ScreenLine>;

/// How long the stream of a session's screen may say nothing, before its
/// answer and between two lines: three of the yard's beats, one every five
/// seconds on a screen that stands still.
pub const SCREEN_QUIET: Duration = Duration::from_secs(15);

/// How long the yard's answer to keys typed into a pane is waited for: it may
/// wait two seconds itself for the program to read what came before.
const TYPE_TIMEOUT: Duration = Duration::from_secs(10);

/// One line of the stream of a session's screen: a frame, a beat with none,
/// or the last, which says why there are no more.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ScreenLine {
    /// The yard's milliseconds since the stream's first line. None on the
    /// last.
    #[serde(default)]
    pub at: Option<u64>,
    /// The size of the whole screen, on a frame that draws all of it.
    #[serde(default)]
    pub cols: usize,
    #[serde(default)]
    pub rows: usize,
    /// The frame draws the whole screen, and not what changed.
    #[serde(default)]
    pub full: bool,
    /// The terminal's bytes, in base64. None on a beat.
    #[serde(default)]
    frame: Option<String>,
    /// The session is over, or shows no more, and why, for a person.
    #[serde(default)]
    pub ended: Option<String>,
    /// The program in front in the pane, which [`Client::type_session`] names,
    /// on the first line and on a beat ([`ScreenLine::beat`]). None there
    /// says that nothing may be typed into the pane now, and a yard from
    /// before the call never names one.
    #[serde(default)]
    pub program: Option<String>,
}

impl ScreenLine {
    /// Whether the line is a beat, which says what program is in front, or
    /// that none may be typed to. A frame past the first says neither.
    pub fn beat(&self) -> bool {
        self.frame.is_none() && self.ended.is_none()
    }

    /// The frame's bytes, where the line carries one that can be read.
    pub fn frame(&self) -> Option<Vec<u8>> {
        BASE64.decode(self.frame.as_deref()?).ok()
    }
}

/// What [`Client::type_session`] types, and what the window showed as it was
/// typed (docs/api.md of the yardr repository, "Typing into a session's
/// pane"). It has no `Debug`, nor has [`PaneKey`]: what a person types is
/// written nowhere.
pub struct PaneKeys {
    /// A text written first and sent whole, and not keys as they are pressed.
    pub sentence: bool,
    /// The program that was in front as typing began.
    pub program: String,
    /// The mark of each row the window showed a moment before the first key.
    pub rows: Arc<[String]>,
    pub keys: Vec<PaneKey>,
}

/// One thing to type: a run of text, or a key by the yard's name for it.
pub enum PaneKey {
    Text(String),
    Key(String),
}

/// What became of the keys: none refused, or the check that stopped them, in
/// the yard's word and in words for a person.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct PaneTyped {
    #[serde(default)]
    pub refused: Option<String>,
    #[serde(default)]
    pub says: Option<String>,
}

/// `value` as it stands in a request's query: what is no letter, digit or one
/// of `-._~` goes as its bytes in hex.
fn query_value(value: &str) -> String {
    let mut said = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                said.push(char::from(byte));
            }
            _ => said.push_str(&format!("%{byte:02X}")),
        }
    }
    said
}

impl<T> Lines<T> {
    fn new(lines: Box<dyn Read + Send>, stop: EventStop) -> Lines<T> {
        Lines {
            lines: BufReader::new(lines),
            line: String::new(),
            stop,
            of: std::marker::PhantomData,
        }
    }

    pub fn stop_handle(&self) -> EventStop {
        self.stop.clone()
    }

    /// Waits `quiet` long for each line from here on, in place of what
    /// the stream was opened with.
    pub fn set_quiet(&self, quiet: Duration) -> io::Result<()> {
        match self.stop.0.as_ref() {
            #[cfg(unix)]
            EventSocket::Unix(socket) => socket.set_read_timeout(Some(quiet)),
            EventSocket::Tcp(socket) => socket.set_read_timeout(Some(quiet)),
        }
    }
}

impl<T: DeserializeOwned> Iterator for Lines<T> {
    type Item = Result<T>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match self.lines.read_line(&mut self.line) {
                Ok(0) => return None,
                Ok(_) => {
                    let line = std::mem::take(&mut self.line);
                    if line.trim().is_empty() {
                        continue;
                    }
                    return Some(
                        serde_json::from_str(&line)
                            .map_err(|err| Error::Protocol(format!("a stream's line: {err}"))),
                    );
                }
                Err(err) if timed_out(&err) && self.line.is_empty() => {
                    return Some(Err(Error::Silent));
                }
                Err(err) if timed_out(&err) => {
                    return Some(Err(Error::Slow {
                        idempotent: true,
                        sent: true,
                    }));
                }
                Err(err) => return Some(Err(Error::Down(err))),
            }
        }
    }
}

/// Whether a read gave up for its timeout: the system says so as a read
/// that would block (macOS and Linux) or one that timed out.
pub(crate) fn timed_out(err: &io::Error) -> bool {
    #[cfg(windows)]
    if matches!(err.raw_os_error(), Some(995)) {
        return false;
    }
    #[cfg(windows)]
    if matches!(err.raw_os_error(), Some(997)) {
        return true;
    }
    matches!(
        err.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

/// The calls this client makes that only read, as the "It reads" table of
/// docs/yards.md has them; a test holds the two to each other. A call is one
/// POST whether it reads or writes, so what a timeout on it says is told by
/// its name: a read that timed out changed nothing, and any other call, one
/// a later change adds with no row here too, may have run.
const READS: &[&str] = &[
    "Head",
    "Settings",
    "Users",
    "GetUser",
    "Crew",
    "Peers",
    "UserInbox",
    "UserNotifications",
    "DeliveryFiles",
    "IdentityHeldPayloads",
    "HookPayload",
    "LoginCode",
    "UserAsks",
    "UserOpenAsks",
    "Waiting",
    "BeadMoves",
    "Arrivals",
    "Flows",
    "Line",
    "ReadyStages",
    "SourceGrants",
    "SessionScreen",
    "SessionAction",
    "TelemetryShow",
    "Teammates",
    "Prime",
    "Providers",
    "ProviderStatus",
    "Groups",
    "Routes",
    "DevicePairState",
    "Bead",
    "Conversation",
    "Pages",
    "LinksOfPage",
    "Search",
];

/// What an answer that holds a link's address says where it cannot be read:
/// that alone, where serde would name the value it found.
fn unreadable(method: &str) -> Error {
    Error::Protocol(format!("{method}: the answer cannot be read"))
}

/// The answer of a call that may hold a link's address, read with no error
/// that quotes it ([`unreadable`]).
fn unquoted<T: DeserializeOwned>(method: &str, answer: Result<Option<Value>>) -> Result<T> {
    let result = answer.map_err(|err| match err {
        Error::Protocol(_) => unreadable(method),
        err => err,
    })?;
    serde_json::from_value(result.unwrap_or(Value::Null)).map_err(|_| unreadable(method))
}

/// Whether the call `method` only reads.
fn reads(method: &str) -> bool {
    READS.contains(&method)
}

/// An I/O failure of a yard connection as the call's error: one that gave
/// up for its timeout says the yard is slow, in plain words, and not the
/// raw OS error; anything else says the yard is down. `idempotent` is
/// whether the request changes nothing ([`Error::Slow`]). The request went
/// out: this is past the connect.
fn slow_or_down(err: io::Error, idempotent: bool) -> Error {
    match timed_out(&err) {
        true => Error::Slow {
            idempotent,
            sent: true,
        },
        false => Error::Down(err),
    }
}

/// A connect that failed as the call's error: one that gave up for its
/// timeout sent nothing, so its write is said to be unsent and safe to
/// send again ([`Error::Slow`]); anything else says the yard is down, as
/// ever. `idempotent` is whether the request changes nothing.
fn connect_error(err: Error, idempotent: bool) -> Error {
    match err {
        Error::Down(io) if timed_out(&io) => Error::Slow {
            idempotent,
            sent: false,
        },
        other => other,
    }
}

/// A response reader that already turned its I/O error into `Error`:
/// classify a timeout the same way as the connection's direct reads.
fn slow_error(err: Error, idempotent: bool) -> Error {
    match err {
        Error::Down(err) => slow_or_down(err, idempotent),
        other => other,
    }
}

/// The handshake a sealed call waits for first, giving up for its timeout
/// (connecting, sending or reading): only the handshake went out, so the call
/// was not sent ([`Error::Slow`]). Anything else passes as it is.
fn handshake_error(err: Error) -> Error {
    match slow_error(err, true) {
        Error::Slow { .. } => Error::Slow {
            idempotent: true,
            sent: false,
        },
        other => other,
    }
}

/// A sealed call that gave up for its timeout, told by whether the call only
/// reads ([`reads`]), which the exchange that failed does not know. A `Down`
/// that timed out is the sending, or the wait for the answer's head: past the
/// connect, so the call went out. A `Slow` says itself whether it went.
/// Anything else passes as it is.
fn sealed_call_error(err: Error, idempotent: bool) -> Error {
    match err {
        Error::Slow { sent, .. } => Error::Slow { idempotent, sent },
        other => slow_error(other, idempotent),
    }
}

/// A request as it went out, with what is known of it when it fails. A
/// failed request leaves one line on stderr, as `notify` and `tray` say what
/// they could not do, and in the log beside it, led by the time ([`log`]),
/// so that the edge's own line for it, which names the same id, can be found:
///
/// `footplate: call failed: request=<id|none> method=<verb> path=<path> outcome=<outcome> status=<status|none> timeout=<limit|none>`
///
/// `request` is the edge's id from the answer's `X-Edge-Request`, none where
/// no answer's head was read or it carried none. `outcome` is `timeout` (a
/// wait ran out), `down` (nothing answered, or the answer was cut off),
/// `refused` (the yard or the edge said no) or `unreadable` (what answered
/// is no reply). `status` is that of the answer's head, where it was read.
/// `timeout` is the wait set on the step that failed: the connect's own at
/// an address, else the request's. No token and no body is in it.
#[derive(Clone, Copy)]
struct Sent<'a> {
    verb: &'a str,
    /// As docs/api.md has it on the socket: at an address the request
    /// stands under `/user` too.
    path: &'a str,
    limit: Option<Duration>,
    request: Option<&'a str>,
    status: Option<u16>,
}

impl Sent<'_> {
    fn line(&self, err: &Error) -> String {
        let status = self.status.map_or("none".to_string(), |s| s.to_string());
        let limit = self.limit.map_or("none".to_string(), |l| format!("{l:?}"));
        format!(
            "call failed: request={} method={} path={} outcome={} status={status} timeout={limit}",
            self.request.unwrap_or("none"),
            self.verb,
            self.path,
            err.outcome(),
        )
    }

    /// Says the line, and gives the error back to be returned.
    fn failed(&self, err: Error) -> Error {
        say(&self.line(&err));
        err
    }
}

/// Says `line` on stderr, led by the program's name as its other lines are,
/// and keeps it in the log with the time ([`log`]): an app started by the
/// Finder or by launchd has its stderr on /dev/null, and would lose it.
fn say(line: &str) {
    #[cfg(test)]
    tests::said(line);
    // A test leaves the person's own log alone, and keeps in the file its
    // thread was given, where it was given one.
    #[cfg(test)]
    let file = tests::log_file();
    #[cfg(not(test))]
    let file = log::file();
    log::say(|text| eprintln!("{text}"), file.as_deref(), line);
}

/// Reads the status and the headers of a response, and gives its body.
fn respond(conn: Conn) -> Result<(u16, Body)> {
    let (status, _, _, body) = respond_with_location(conn)?;
    Ok((status, body))
}

/// As [`respond`], with whose a 401 would be ([`Refuser`]). A call's answer
/// is read so.
fn respond_call(conn: Conn) -> Result<(u16, Refuser, Body)> {
    let (status, _, refuser, body) = respond_with_location(conn)?;
    Ok((status, refuser, body))
}

/// Whose a 401 is, told by the answer's head alone. The edge refuses a
/// session it does not know with `X-Edge-Refusal: session`. The yard's
/// listener refuses a token that is no device's with `WWW-Authenticate:
/// Bearer`, on every such refusal (`refuse` of the yardr repository's
/// internal/rpc/user.go), and the edge passes the yard's answer through
/// with its headers but for its own refusal's, so it arrives so. A 401 with
/// neither was answered by something else, as the yard's web view answers a
/// request the edge sent down its socket by mistake; a message is shown,
/// never parsed, so its words say nothing here.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Refuser {
    Edge,
    Yard,
    Other,
}

impl Refuser {
    /// From what the head carried: `X-Edge-Refusal: session`, and a
    /// `WWW-Authenticate` that offers Bearer. The edge's header wins: the
    /// edge takes its own off whatever the yard sent, so it is the edge's.
    fn of(session_refused: bool, bearer: bool) -> Refuser {
        match (session_refused, bearer) {
            (true, _) => Refuser::Edge,
            (false, true) => Refuser::Yard,
            (false, false) => Refuser::Other,
        }
    }

    /// What a 401 of this refuser is.
    fn error(self) -> Error {
        match self {
            Refuser::Edge => Error::NotSignedIn,
            Refuser::Yard => Error::NotLetIn,
            Refuser::Other => Error::Gateway,
        }
    }
}

/// Whether a `WWW-Authenticate` value offers the Bearer scheme. One value
/// may hold several challenges, each a scheme and then its parameters.
fn offers_bearer(value: &str) -> bool {
    value.split(',').any(|challenge| {
        challenge
            .split_whitespace()
            .next()
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("bearer"))
    })
}

/// As [`respond`], with where the response sends on to, when it does,
/// and whose a 401 would be.
fn respond_with_location(conn: Conn) -> Result<(u16, Option<String>, Refuser, Body)> {
    let mut conn = BufReader::new(conn);
    let mut line = String::new();
    // A line of the head, read within what is left of the head's limit.
    let mut left = HEAD_MOST;
    let mut read_line = |conn: &mut BufReader<Conn>, line: &mut String| -> Result<usize> {
        let n = conn.take(left).read_line(line)?;
        left -= n as u64;
        if left == 0 && !line.ends_with('\n') {
            return Err(Error::Protocol(format!(
                "the answer's head is longer than {HEAD_MOST} bytes"
            )));
        }
        Ok(n)
    };
    if read_line(&mut conn, &mut line)? == 0 {
        // The server went away over the call, as it does between two
        // builds or over a connection it never served: nothing listens.
        // Whether that reads as a hang-up or a refusal is the kernel's
        // to say; either way the yard is down.
        return Err(Error::Down(io::ErrorKind::UnexpectedEof.into()));
    }
    // "HTTP/1.1 200 OK"
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| Error::Protocol(format!("no HTTP status in {:?}", line.trim_end())))?;
    let mut length = None;
    let mut chunked = false;
    let mut location = None;
    let mut session_refused = false;
    let mut refusal: Option<String> = None;
    let mut bearer = false;
    let mut request = None;
    let mut wait = None;
    loop {
        line.clear();
        if read_line(&mut conn, &mut line)? == 0 {
            return Err(Error::Down(io::ErrorKind::UnexpectedEof.into()));
        }
        let header = line.trim_end();
        if header.is_empty() {
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            length = value.parse::<u64>().ok();
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            chunked = value.to_ascii_lowercase().contains("chunked");
        } else if name.eq_ignore_ascii_case("location") {
            location = Some(value.to_string());
        } else if name.eq_ignore_ascii_case("x-edge-refusal") {
            session_refused = value.eq_ignore_ascii_case("session");
            refusal = Some(value.to_string());
        } else if name.eq_ignore_ascii_case("www-authenticate") {
            bearer |= offers_bearer(value);
        } else if name.eq_ignore_ascii_case("x-edge-request") {
            request = edge_request(value);
        } else if name.eq_ignore_ascii_case("retry-after") {
            wait = value.parse().ok().map(Duration::from_secs);
        }
    }
    let framing = match (chunked, length) {
        (true, _) => Framing::Chunked {
            left: 0,
            size: String::new(),
            done: false,
        },
        (false, Some(n)) => Framing::Length(n),
        (false, None) => Framing::UntilClosed,
    };
    Ok((
        status,
        location,
        Refuser::of(session_refused, bearer),
        Body {
            conn,
            framing,
            request,
            refusal,
            wait,
        },
    ))
}

/// What a finite GET answered ([`Client::get_body`]): the status, the body
/// where its status needs one, and what [`Body`] keeps of the edge's: its id
/// for the request, and what it refused it for.
type Got = (u16, Vec<u8>, Option<String>, Option<String>);

/// The body of a response, as the server frames it. Go's server sends a
/// short reply with its length and a long or a streamed one in chunks.
struct Body {
    conn: BufReader<Conn>,
    framing: Framing,
    /// The edge's id for the request this answers, as it echoes it in
    /// `X-Edge-Request`. None where the answer carried none: a yard reached
    /// without an edge, an edge from before the header, or a value that is
    /// no id.
    request: Option<String>,
    /// What the edge refused the request for, as it names it in
    /// `X-Edge-Refusal`: `away` where no link is up, `busy` past what one
    /// holds, `session` where it knows none. None where the answer
    /// carried none: a yard reached without an edge, or a 504, which the
    /// edge answers with no refusal header.
    refusal: Option<String>,
    /// How long to wait before asking again, from a `Retry-After` in
    /// seconds, as the edge writes it.
    wait: Option<Duration>,
}

/// The most bytes of an edge's request id that are kept: its own are 26,
/// and a line of the log must stay a line.
const EDGE_REQUEST_MOST: usize = 64;

/// The id the edge gave a request, from its `X-Edge-Request` value: one
/// token of visible characters, so that it stands in a line of the log as
/// one word. A value that is not one is no id.
fn edge_request(value: &str) -> Option<String> {
    (is_token(value) && value.len() <= EDGE_REQUEST_MOST).then(|| value.to_string())
}

enum Framing {
    Length(u64),
    /// `left` bytes remain of the chunk being read. `size` is what is read
    /// of the next chunk's size line: a read that gives up for its timeout
    /// may stop anywhere in it, and goes on from there.
    Chunked {
        left: u64,
        size: String,
        done: bool,
    },
    UntilClosed,
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        match &mut self.framing {
            Framing::UntilClosed => self.conn.read(buf),
            Framing::Length(left) => {
                if *left == 0 {
                    return Ok(0);
                }
                let want = buf.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                let n = self.conn.read(&mut buf[..want])?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                *left -= n as u64;
                Ok(n)
            }
            Framing::Chunked { left, size, done } => {
                if *done {
                    return Ok(0);
                }
                while *left == 0 {
                    // "<size in hex>[;extension]\r\n", after the line break
                    // that ended the chunk before, which reads as a line of
                    // nothing.
                    if self.conn.read_line(size)? == 0 {
                        // The server went away between two chunks: for the
                        // stream that is its end.
                        *done = true;
                        return Ok(0);
                    }
                    let size = std::mem::take(size);
                    if size.trim().is_empty() {
                        continue;
                    }
                    let hex = size.trim().split(';').next().unwrap_or("").trim();
                    *left = u64::from_str_radix(hex, 16).map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("no chunk size in {size:?}"),
                        )
                    })?;
                    if *left == 0 {
                        *done = true;
                        return Ok(0);
                    }
                }
                let want = buf.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                let n = self.conn.read(&mut buf[..want])?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                *left -= n as u64;
                Ok(n)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A listener off loopback is one a phone can reach; a public address
    /// for the yard's hooks says nothing of that.
    #[test]
    fn a_yard_has_an_address_of_its_own_where_a_phone_could_reach_it() {
        for (settings, own) in [
            (json!({}), false),
            (json!({"hook_addr": "127.0.0.1:8790"}), false),
            (json!({"hook_addr": "[::1]:8790"}), false),
            (json!({"hook_addr": "localhost:8790"}), false),
            (json!({"hook_addr": "LOCALHOST:8790"}), false),
            (json!({"hook_addr": "localhost.:8790"}), false),
            (json!({"hook_addr": "100.64.0.7:8790"}), true),
            (json!({"hook_addr": ":8790"}), true),
            (
                json!({"hook_public_url": "https://yard.example.com"}),
                false,
            ),
            (
                json!({"hook_addr": "127.0.0.1:8790",
                    "hook_public_url": "https://yard.example.com"}),
                false,
            ),
        ] {
            let read: Settings = serde_json::from_value(settings.clone()).unwrap();
            assert_eq!(read.own_address(), own, "{settings}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_overlap_pending_is_a_timeout() {
        assert!(timed_out(&io::Error::from_raw_os_error(997)));
        assert!(!timed_out(&io::Error::from_raw_os_error(995)));
    }

    thread_local! {
        /// The lines the requests of this test said on stderr.
        static SAID: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
        /// The file the requests of this test keep their lines in, where it
        /// set one ([`keep_in`]).
        static LOG: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }

    /// Where [`say`] leaves a line in a test, beside stderr, for the test
    /// to read: a call is made on the thread that asks it.
    pub(super) fn said(line: &str) {
        SAID.with(|said| said.borrow_mut().push(line.to_string()));
    }

    /// The lines said since this was last asked, in order.
    fn take_said() -> Vec<String> {
        SAID.with(|said| std::mem::take(&mut *said.borrow_mut()))
    }

    /// Holds a count of what the stand-in yard has noted to `want`, waiting
    /// up to five seconds for it to get there: a client that gave up on a
    /// call did so by its own clock, so the yard may still be on its way to
    /// noting it.
    fn assert_noted(want: usize, count: impl Fn() -> usize, words: &str) {
        let waiting = Instant::now();
        while count() < want && waiting.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(count(), want, "{words}");
    }

    /// The file [`say`] keeps its line in during a test: the one this test
    /// set for its thread, else none, so that no test writes the person's
    /// own log.
    pub(super) fn log_file() -> Option<PathBuf> {
        LOG.with(|file| file.borrow().clone())
    }

    /// Has the requests of this test keep their lines in a log under `dir`,
    /// which is not there yet, and gives its file.
    fn keep_in(dir: &std::path::Path) -> PathBuf {
        let file = dir.join("footplate/footplate.log");
        LOG.with(|kept| *kept.borrow_mut() = Some(file.clone()));
        file
    }

    /// A port of this machine that answers every connection with `reply`
    /// and closes: its address.
    fn answering(reply: Vec<u8>) -> String {
        answering_asked(reply).0
    }

    /// As [`answering`], with the head of each request it is asked, sent
    /// before the reply goes.
    fn answering_asked(reply: Vec<u8>) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sent, asked) = std::sync::mpsc::channel();
        thread::spawn(move || {
            for mut conn in listener.incoming().flatten() {
                let mut head = [0u8; 1024];
                let read = conn.read(&mut head).unwrap_or(0);
                let _ = sent.send(String::from_utf8_lossy(&head[..read]).into_owned());
                let _ = conn.write_all(&reply);
            }
        });
        (address, asked)
    }

    /// A download reads the file its address has, a query in the address
    /// and all, and no more of an answer's head than a head is long: a
    /// host that sends headers without end is not read without end.
    #[test]
    fn a_download_reads_a_file_and_not_a_head_without_end() {
        let file = answering(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".to_vec());
        assert_eq!(download(&format!("{file}/a?b=c"), 5).unwrap(), b"hello");
        assert!(matches!(
            download(&format!("{file}/a"), 4),
            Err(Error::Protocol(_))
        ));

        let mut endless = b"HTTP/1.1 200 OK\r\nX-Long: ".to_vec();
        endless.extend(vec![b'a'; 2 * HEAD_MOST as usize]);
        let Err(Error::Protocol(why)) = download(&answering(endless), 5) else {
            panic!("a head without end was read");
        };
        assert!(why.starts_with("the answer's head is longer than"), "{why}");

        // No address but one of the web, or of this machine, is asked.
        for no in [
            "ftp://127.0.0.1/x",
            "http://example.com/x",
            "127.0.0.1/x",
            "https://a b/x",
        ] {
            assert!(download(no, 5).is_err(), "{no}");
        }
        let (address, target) = split_url("https://example.com?x=1#top").unwrap();
        assert_eq!(
            (address.to_string().as_str(), target.as_str()),
            ("https://example.com", "/?x=1")
        );
    }
    use crate::fake::{KRATOS_EMAIL, KRATOS_HANDLE, KRATOS_PASSWORD, Router, SESSION, TOKEN, Yard};

    #[test]
    fn socket_is_under_yardr_home_else_the_home() {
        assert_eq!(
            socket_under(Some("/y".into()), Some("/h".into())),
            PathBuf::from("/y/yard.sock")
        );
        assert_eq!(
            socket_under(None, Some("/h".into())),
            PathBuf::from("/h/.yardr/yard.sock")
        );
        assert_eq!(
            socket_under(Some("".into()), Some("/h".into())),
            PathBuf::from("/h/.yardr/yard.sock")
        );
    }

    #[test]
    fn plain_http_stays_on_loopback_and_localhost_tries_ipv4_first() {
        let v6: SocketAddr = "[::1]:8790".parse().unwrap();
        let v4: SocketAddr = "127.0.0.1:8790".parse().unwrap();
        let other: SocketAddr = "10.0.0.7:8790".parse().unwrap();
        assert_eq!(in_order("localhost", false, [v6, v4].into_iter()), [v4, v6]);
        assert_eq!(in_order("LocalHost", false, [v6, v4].into_iter()), [v4, v6]);
        assert_eq!(in_order("localhost", false, [v4, v6].into_iter()), [v4, v6]);
        assert_eq!(in_order("localhost", false, [v6].into_iter()), [v6]);
        assert_eq!(
            in_order("yard.example.net", true, [v6, other, v4].into_iter()),
            [v6, other, v4]
        );
        assert_eq!(
            in_order("localhost", false, [other, v6, v4].into_iter()),
            [v4, v6]
        );
        assert!(in_order("localhost", false, [other].into_iter()).is_empty());
    }

    #[test]
    fn an_address_is_https_or_this_machine_s() {
        let address = Address::parse(" https://mac.example.net/ ").unwrap();
        assert_eq!(address.to_string(), "https://mac.example.net");
        assert_eq!(
            (address.tls, address.host.as_str(), address.port),
            (true, "mac.example.net", 443)
        );
        // A port and a path of its own, as a proxy may have them.
        let address = Address::parse("https://mac.example.net:8443/yard/").unwrap();
        assert_eq!(address.to_string(), "https://mac.example.net:8443/yard");
        assert_eq!(
            (
                address.port,
                address.authority.as_str(),
                address.path.as_str()
            ),
            (8443, "mac.example.net:8443", "/yard")
        );
        for (here, host, port) in [
            ("http://127.0.0.1:8790", "127.0.0.1", 8790),
            ("http://localhost", "localhost", 80),
            ("http://LOCALHOST:1", "LOCALHOST", 1),
            ("http://[::1]:8790", "::1", 8790),
            ("http://127.8.9.10", "127.8.9.10", 80),
        ] {
            let address = Address::parse(here).unwrap();
            assert_eq!(
                (address.tls, address.host.as_str(), address.port),
                (false, host, port),
                "{here}"
            );
            assert_eq!(address.to_string(), here);
        }
        // Plain HTTP off this machine: the token would be read on the way.
        for far in [
            "http://mac.example.net",
            "http://192.168.1.20:8790",
            "http://100.64.0.7",
            "http://[fd7a::1]:8790",
            "http://localhost.example.net",
            "http://0.0.0.0:8790",
        ] {
            let why = Address::parse(far).unwrap_err();
            assert!(
                why.starts_with(&format!("{far} is refused: plain http")),
                "{why}"
            );
        }
        // What is no address, and what would be more lines of a request.
        for none in [
            "",
            "mac.example.net",
            "ftp://mac.example.net",
            "https://",
            "https:///user",
            "https://mac.example.net:port",
            "https://mac.example.net:99999",
            "https://::1",
            "https://[::1",
            "https://[::1]junk",
            "https://[localhost]",
            "http://[::1]junk",
            "https://jo@mac.example.net",
            "https://mac.example.net/?a=b",
            // A yard takes no query.
            "https://mac.example.net/?x=1",
            "https://mac.example.net#K7QM-2XPD",
            "https://mac.example.net/a b",
            "https://mac.example.net\r\nX-User: jo",
        ] {
            let why = Address::parse(none).unwrap_err();
            assert!(why.contains("is no address of a yard"), "{none:?}: {why}");
        }
    }

    #[test]
    fn the_web_view_s_address_reads_as_an_address_in_the_view_s_words() {
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        assert_eq!(
            (address.tls, address.host.as_str(), address.port),
            (false, "127.0.0.1", 8791)
        );
        // What is no address is refused as the view's, not a yard's.
        let why = Address::parse_view("plantime").unwrap_err();
        assert_eq!(
            why,
            "\"plantime\" is no address of the web view: one starts with https://, or with http:// for the web view on this machine"
        );
        let why = Address::parse_view("http://plantime:8791").unwrap_err();
        assert_eq!(
            why,
            "http://plantime:8791 is refused: plain http is for the web view on this machine alone (127.0.0.1, ::1, localhost). Give the https:// address of what stands in front of the view."
        );
        let why = Address::parse_view("https://mac.example.net:port").unwrap_err();
        assert!(why.contains("is no address of the web view"), "{why}");
        // The browser enters a yard behind the edge by its path on the
        // edge's address, `/y/<name>/`, which is kept as any proxy's path
        // is, shown with no slash at its end and read back from what is
        // shown. The account's own yard is the edge's root.
        for (typed, shown, path) in [
            ("https://my.yardr.dev/", "https://my.yardr.dev", ""),
            (
                "https://my.yardr.dev/y/mac/",
                "https://my.yardr.dev/y/mac",
                "/y/mac",
            ),
            (
                " https://my.yardr.dev/y/mac ",
                "https://my.yardr.dev/y/mac",
                "/y/mac",
            ),
            (
                "https://my.yardr.dev:8443/y/mac/",
                "https://my.yardr.dev:8443/y/mac",
                "/y/mac",
            ),
        ] {
            let address = Address::parse_view(typed).unwrap();
            assert_eq!(address.path, path, "{typed}");
            assert_eq!(address.to_string(), shown, "{typed}");
            assert_eq!(Address::parse_view(shown).unwrap(), address, "{typed}");
        }
        // Two yards behind one edge differ by their path alone.
        let bare = Address::parse_view("https://my.yardr.dev/").unwrap();
        let mac = Address::parse_view("https://my.yardr.dev/y/mac/").unwrap();
        assert!(mac.is(&Address::parse_view("https://MY.yardr.dev:443/y/mac").unwrap()));
        assert!(!mac.is(&Address::parse_view("https://my.yardr.dev/y/north/").unwrap()));
        assert!(!mac.is(&bare));
        // The run base, which is the origin's and not the edge's, keeps no
        // path.
        assert_eq!(mac.run_base().to_string(), "https://my.yardr.dev:8789");
        assert_eq!(mac.run_base().path, "");
        // The edge's former form is refused with the path it is now, and
        // any other query is refused as any query is.
        let why = Address::parse_view("https://my.yardr.dev/?yard=mac").unwrap_err();
        assert_eq!(
            why,
            "\"https://my.yardr.dev/?yard=mac\" is no address of the web view: it has no space, no query, no # and no name before an @. The yard behind the edge is its path: https://my.yardr.dev/y/mac/"
        );
        let why = Address::parse_view("https://my.yardr.dev?yard=mac").unwrap_err();
        assert!(
            why.ends_with("The yard behind the edge is its path: https://my.yardr.dev/y/mac/"),
            "{why}"
        );
        for none in [
            "https://my.yardr.dev/?x=1",
            "https://my.yardr.dev/y/mac/?x=1",
            "https://my.yardr.dev/#x",
            "https://my.yardr.dev/y/mac\r\nX-User: jo",
        ] {
            let why = Address::parse_view(none).unwrap_err();
            assert_eq!(
                why,
                format!(
                    "{none:?} is no address of the web view: it has no space, no query, no # and no name before an @"
                ),
            );
        }
        // The plain-HTTP rule holds under the edge's path.
        let why = Address::parse_view("http://my.yardr.dev/y/mac/").unwrap_err();
        assert!(
            why.starts_with("http://my.yardr.dev/y/mac/ is refused: plain http"),
            "{why}"
        );
    }

    #[test]
    fn the_run_base_s_address_reads_as_an_address_in_the_run_base_s_words() {
        let address = Address::parse_run("https://pages.example.net/").unwrap();
        assert_eq!(
            (address.tls, address.host.as_str(), address.port),
            (true, "pages.example.net", 443)
        );
        // What is no address is refused as the run base's, not the view's.
        let why = Address::parse_run("plantime").unwrap_err();
        assert_eq!(
            why,
            "\"plantime\" is no address of the run base: one starts with https://, or with http:// for the run base on this machine"
        );
        let why = Address::parse_run("http://plantime:8789").unwrap_err();
        assert!(
            why.starts_with(
                "http://plantime:8789 is refused: plain http is for the run base on this machine alone"
            ),
            "{why}"
        );
        // The edge's old query is no hint here: the run base refuses it,
        // in the words it always had for a query.
        let why = Address::parse_run("https://pages.example.net/?x=1").unwrap_err();
        assert_eq!(
            why,
            "\"https://pages.example.net/?x=1\" is no address of the run base: it has no space, no query, no # and no name before an @"
        );
    }

    #[test]
    fn a_page_s_url_is_the_view_s_blobs_route_under_its_base() {
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        assert_eq!(
            address.page_url(&"ab".repeat(32)),
            Some(format!("http://127.0.0.1:8791/blobs/{}", "ab".repeat(32)))
        );
        // With no slash, and under a proxy's path, alike.
        let address = Address::parse_view("http://127.0.0.1:8791").unwrap();
        assert_eq!(
            address.page_url("cd").as_deref(),
            Some("http://127.0.0.1:8791/blobs/cd")
        );
        let address = Address::parse_view("https://mac.example.net/yard/").unwrap();
        assert_eq!(
            address.page_url("cd").as_deref(),
            Some("https://mac.example.net/yard/blobs/cd")
        );
        // At the edge, the account's own yard at its root and a named one
        // under its path, with no query.
        let address = Address::parse_view("https://my.yardr.dev/").unwrap();
        assert_eq!(
            address.page_url("cd").as_deref(),
            Some("https://my.yardr.dev/blobs/cd")
        );
        let address = Address::parse_view("https://my.yardr.dev/y/mac/").unwrap();
        assert_eq!(
            address.page_url("cd").as_deref(),
            Some("https://my.yardr.dev/y/mac/blobs/cd")
        );
        // And under the run base, which run hands to the browser.
        let address = Address::parse_view("http://127.0.0.1:8791/")
            .unwrap()
            .run_base();
        assert_eq!(
            address.page_url(&"ab".repeat(32)),
            Some(format!("http://127.0.0.1:8789/blobs/{}", "ab".repeat(32)))
        );
    }

    #[test]
    fn telemetry_s_url_is_the_view_s_telemetry_route_under_its_base() {
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        assert_eq!(
            address.telemetry_url(),
            "http://127.0.0.1:8791/telemetry".to_string()
        );
        // With no slash, and under a proxy's path, alike.
        let address = Address::parse_view("http://127.0.0.1:8791").unwrap();
        assert_eq!(
            address.telemetry_url(),
            "http://127.0.0.1:8791/telemetry".to_string()
        );
        let address = Address::parse_view("https://mac.example.net/yard/").unwrap();
        assert_eq!(
            address.telemetry_url(),
            "https://mac.example.net/yard/telemetry".to_string()
        );
        // At the edge, the account's own yard at its root and a named one
        // under its path.
        let address = Address::parse_view("https://my.yardr.dev/").unwrap();
        assert_eq!(
            address.telemetry_url(),
            "https://my.yardr.dev/telemetry".to_string()
        );
        let address = Address::parse_view("https://my.yardr.dev/y/mac/").unwrap();
        assert_eq!(
            address.telemetry_url(),
            "https://my.yardr.dev/y/mac/telemetry".to_string()
        );
    }

    #[test]
    fn a_page_whose_hash_is_no_hex_has_no_url() {
        // The hash is a yard's text: it chooses no other path of the view,
        // no query and no other host.
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        for hash in [
            "",
            "../api/x",
            "ab?x=1",
            "ab#x",
            "ab/../cd",
            "@evil.example",
            "ab cd",
        ] {
            assert_eq!(address.page_url(hash), None, "{hash:?}");
        }
    }

    #[test]
    fn a_file_s_url_names_it_under_its_hash_encoded_as_one_segment() {
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        let hash = "ab".repeat(32);
        assert_eq!(
            address.file_url(&hash, "report.pdf"),
            Some(format!("http://127.0.0.1:8791/blobs/{hash}/report.pdf"))
        );
        // The unreserved bytes go as they are; a space, a quote, a `%` and
        // anything outside ASCII go percent-encoded, and no `/`, `?` or `#`
        // of the name reaches the URL as anything but a byte of the name.
        assert_eq!(
            address.file_url(&hash, "a b/..?c#d%\"é.pdf"),
            Some(format!(
                "http://127.0.0.1:8791/blobs/{hash}/a%20b%2F..%3Fc%23d%25%22%C3%A9.pdf"
            ))
        );
        // Under a proxy's path, alike.
        let address = Address::parse_view("https://mac.example.net/yard/").unwrap();
        assert_eq!(
            address.file_url("cd", "report.pdf").as_deref(),
            Some("https://mac.example.net/yard/blobs/cd/report.pdf")
        );
        // An empty name opens the bare route, as a page does.
        assert_eq!(
            address.file_url("cd", "").as_deref(),
            Some("https://mac.example.net/yard/blobs/cd")
        );
        // At the edge, the account's own yard at its root and a named one
        // under its path, the name the one segment it was.
        let address = Address::parse_view("https://my.yardr.dev/").unwrap();
        assert_eq!(
            address.file_url("cd", "report.pdf").as_deref(),
            Some("https://my.yardr.dev/blobs/cd/report.pdf")
        );
        assert_eq!(
            address.file_url("cd", "").as_deref(),
            Some("https://my.yardr.dev/blobs/cd")
        );
        let address = Address::parse_view("https://my.yardr.dev/y/mac/").unwrap();
        assert_eq!(
            address.file_url("cd", "report.pdf").as_deref(),
            Some("https://my.yardr.dev/y/mac/blobs/cd/report.pdf")
        );
        assert_eq!(
            address.file_url("cd", "a?b#c.pdf").as_deref(),
            Some("https://my.yardr.dev/y/mac/blobs/cd/a%3Fb%23c.pdf")
        );
        assert_eq!(
            address.file_url("cd", "").as_deref(),
            Some("https://my.yardr.dev/y/mac/blobs/cd")
        );
    }

    #[test]
    fn a_file_whose_hash_is_no_hex_has_no_url() {
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        for hash in ["", "ab?x=1", "ab/../cd", "ab cd"] {
            assert_eq!(address.file_url(hash, "report.pdf"), None, "{hash:?}");
        }
    }

    #[test]
    fn a_bead_s_url_is_the_view_s_beads_route_with_its_id_as_one_segment() {
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        assert_eq!(
            address.bead_url("footplate-vnfq").as_deref(),
            Some("http://127.0.0.1:8791/beads/footplate-vnfq")
        );
        // Under a proxy's path, alike.
        let address = Address::parse_view("https://mac.example.net/yard/").unwrap();
        assert_eq!(
            address.bead_url("footplate-vnfq").as_deref(),
            Some("https://mac.example.net/yard/beads/footplate-vnfq")
        );
        // The id is the yard's word: no `/`, `?` or `#` of it reaches
        // the URL as anything but a byte of the id.
        let address = Address::parse_view("http://127.0.0.1:8791/").unwrap();
        assert_eq!(
            address.bead_url("a b/..?c#d%").as_deref(),
            Some("http://127.0.0.1:8791/beads/a%20b%2F..%3Fc%23d%25")
        );
        assert_eq!(address.bead_url(""), None);
        // At the edge, the account's own yard at its root and a named one
        // under its path.
        let address = Address::parse_view("https://my.yardr.dev/").unwrap();
        assert_eq!(
            address.bead_url("footplate-vnfq").as_deref(),
            Some("https://my.yardr.dev/beads/footplate-vnfq")
        );
        let address = Address::parse_view("https://my.yardr.dev/y/mac/").unwrap();
        assert_eq!(
            address.bead_url("footplate-vnfq").as_deref(),
            Some("https://my.yardr.dev/y/mac/beads/footplate-vnfq")
        );
        assert_eq!(address.bead_url(""), None);
    }

    #[test]
    fn the_view_answers_where_it_runs_and_nowhere_else() {
        // Any HTTP answer says it runs, even a refusal, but for a login
        // on this machine's own address: the edge's token is missing
        // there, and no browser opening it carries one.
        for (status, reach) in [
            (200, Reach::Up),
            (404, Reach::Up),
            (421, Reach::Up),
            (401, Reach::Refused),
            (403, Reach::Refused),
        ] {
            let view = answering(
                format!(
                    "HTTP/1.1 {status} Reply\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .into_bytes(),
            );
            assert_eq!(
                Address::parse_view(&view).unwrap().answers(),
                reach,
                "status {status}"
            );
        }
        // The front page is asked for where the browser enters it, under
        // a proxy's path and under the edge's path of a named yard.
        let (view, asked) = answering_asked(
            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
        );
        for (address, target) in [
            (view.clone(), "/"),
            (format!("{view}/proxy/"), "/proxy/"),
            (format!("{view}/y/mac/"), "/y/mac/"),
            (format!("{view}/y/mac"), "/y/mac/"),
        ] {
            assert_eq!(Address::parse_view(&address).unwrap().answers(), Reach::Up);
            let head = asked.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(
                head.starts_with(&format!("GET {target} HTTP/1.1\r\n")),
                "{address}: {head}"
            );
        }
        // A port nothing listens on: one that was bound, and is not now.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_eq!(
            Address::parse_view(&format!("http://127.0.0.1:{port}"))
                .unwrap()
                .answers(),
            Reach::Down
        );
    }

    #[test]
    fn a_login_no_browser_can_pass_is_no_open_on_this_machine_alone() {
        // The edge's token is missing from this machine's own address, and
        // a browser opening it carries none. A far host's login is the
        // browser's own to pass: its session with the edge answers it.
        for (status, loopback, reach) in [
            (Some(401), true, Reach::Refused),
            (Some(403), true, Reach::Refused),
            (Some(401), false, Reach::Up),
            (Some(403), false, Reach::Up),
            (Some(200), true, Reach::Up),
            (Some(200), false, Reach::Up),
            (Some(303), false, Reach::Up),
            (Some(404), true, Reach::Up),
            (Some(421), true, Reach::Up),
            (Some(500), true, Reach::Up),
            (None, true, Reach::Down),
            (None, false, Reach::Down),
        ] {
            assert_eq!(
                Reach::of(status, loopback),
                reach,
                "{status:?}, loopback {loopback}"
            );
        }
    }

    #[test]
    fn the_run_base_is_the_view_s_host_on_the_sandbox_port() {
        let run = Address::parse_view("http://127.0.0.1:8791/")
            .unwrap()
            .run_base();
        assert_eq!(run.to_string(), "http://127.0.0.1:8789");
        // A view on another port, and one under a proxy's path, alike:
        // the port is the sandbox's, and the path is none.
        let run = Address::parse_view("http://127.0.0.1:9000/")
            .unwrap()
            .run_base();
        assert_eq!(run.to_string(), "http://127.0.0.1:8789");
        let run = Address::parse_view("https://mac.example.net/yard/")
            .unwrap()
            .run_base();
        assert_eq!(run.to_string(), "https://mac.example.net:8789");
        let run = Address::parse_view("http://[::1]:8791/")
            .unwrap()
            .run_base();
        assert_eq!(run.to_string(), "http://[::1]:8789");
    }

    #[test]
    fn the_run_base_answers_where_it_runs_and_nowhere_else() {
        // Any HTTP answer says it runs, even the origin's 404 for no
        // route: the probe asks for the front page, which is none.
        let base = answering(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
        );
        assert_eq!(Address::parse_view(&base).unwrap().answers(), Reach::Up);
        // The origin of a yard behind the edge asks for the edge's token as
        // the view does, which a browser opening it here cannot carry: the
        // same probe reads it so.
        let base = answering(
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
        );
        assert_eq!(
            Address::parse_view(&base).unwrap().answers(),
            Reach::Refused
        );
        // A port nothing listens on: one that was bound, and is not now.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_eq!(
            Address::parse_view(&format!("http://127.0.0.1:{port}"))
                .unwrap()
                .answers(),
            Reach::Down
        );
    }

    /// A secret is given in its own call, by the socket and at an address
    /// alike: the value is in the call's body, and in nothing that comes
    /// back of the call, whatever the yard does with it.
    #[test]
    fn a_secret_is_given_by_the_socket_and_at_an_address() {
        const VALUE: &str = "bk-live-3f9a";
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let values = [("BOOKS_TOKEN".to_string(), VALUE.to_string())];
            let give = || client.give_secret("yd-crm", 18, &values, "jo", false);
            let without = |err: &Error| {
                assert!(!err.to_string().contains(VALUE), "{way}: {err}");
                assert!(!format!("{err:?}").contains(VALUE), "{way}: {err:?}");
            };
            // A yard that does not have the call says so, as of any method.
            let err = give().unwrap_err();
            assert_eq!(err.to_string(), "no such method GiveSecret", "{way}");
            without(&err);
            // One that has it answers the names and the file.
            yard.answer(
                "GiveSecret",
                r#"{"result": {"given": ["BOOKS_TOKEN"], "file": "/home/jo/.yardr/sources/books.env",
                    "credential": "BOOKS_TOKEN is set in /home/jo/.yardr/sources/books.env"}}"#,
            );
            let given = give().unwrap();
            assert_eq!(given.given, ["BOOKS_TOKEN"], "{way}");
            assert_eq!(given.file, "/home/jo/.yardr/sources/books.env", "{way}");
            assert!(given.credential.starts_with("BOOKS_TOKEN is set in"));
            assert_eq!(given.missing, "", "{way}");
            assert_eq!(given.next, "", "{way}");
            assert_eq!(
                yard.asked("GiveSecret").last(),
                Some(&json!({"bead": "yd-crm", "ask": 18,
                             "values": {"BOOKS_TOKEN": VALUE}, "actor": "jo"})),
                "{way}"
            );
            // Said, the client's word goes with it: every secret ask is
            // weighty, and the yard refuses one without it.
            client
                .give_secret("yd-crm", 18, &values, "jo", true)
                .unwrap();
            assert_eq!(
                yard.asked("GiveSecret").last(),
                Some(&json!({"bead": "yd-crm", "ask": 18,
                             "values": {"BOOKS_TOKEN": VALUE}, "actor": "jo",
                             "weighed": true})),
                "{way}"
            );
            // The value is in the body alone: no line of the request's head
            // has it.
            let head = yard.last_request();
            assert!(head.contains("/call/GiveSecret"), "{way}: {head}");
            assert!(!head.contains(VALUE), "{way}: {head}");
            // The yard says no, in its words.
            yard.answer(
                "GiveSecret",
                r#"{"error": {"code": "error", "message": "ask 18 on yd-crm is declined: it takes no secret"}}"#,
            );
            let err = give().unwrap_err();
            assert!(matches!(err, Error::Refused { .. }), "{way}: {err:?}");
            without(&err);
            // The yard went away over the call: no reply, and no word on
            // whether it wrote.
            yard.answer_nothing("GiveSecret");
            let err = give().unwrap_err();
            assert!(matches!(err, Error::Down(_)), "{way}: {err:?}");
            without(&err);
            // And what is no reply.
            yard.answer("GiveSecret", "not json");
            let err = give().unwrap_err();
            assert!(matches!(err, Error::Protocol(_)), "{way}: {err:?}");
            without(&err);
        }
    }

    /// A run ask is approved in its own call, which names the ask and
    /// nothing of the command: in their order on the socket, by name at an
    /// address, as the yard takes them on each.
    #[test]
    fn a_run_ask_is_approved_by_the_socket_and_at_an_address() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let approve = || client.approve_ask("yd-link", 2710, "jo", false, 0);
            // A yard that does not have the call, or does not serve it to
            // this window, says so as of any method.
            let err = approve().unwrap_err();
            assert_eq!(err.to_string(), "no such method ApproveAsk", "{way}");
            // One that has it answers the command as it ran and its result.
            yard.answer(
                "ApproveAsk",
                r#"{"result": {"bead": "yd-link", "ask": 2710, "asker": "yardmaster",
                    "argv": ["peer", "allow", "airy", "--mail-limit", "300"],
                    "does": ["the link with airy takes 300 mails and asks an hour from it. It takes 30 now."],
                    "result": "peer airy: takes 300 mails and asks an hour, and 2400 files"}}"#,
            );
            let approved = approve().unwrap();
            assert_eq!(
                approved.argv,
                ["peer", "allow", "airy", "--mail-limit", "300"],
                "{way}"
            );
            assert_eq!(
                approved.result, "peer airy: takes 300 mails and asks an hour, and 2400 files",
                "{way}"
            );
            let sent = yard.asked("ApproveAsk").last().cloned();
            if client.is_remote() {
                assert_eq!(
                    sent,
                    Some(json!({"bead": "yd-link", "ask": 2710, "actor": "jo"})),
                    "{way}"
                );
            } else {
                assert_eq!(sent, Some(json!(["yd-link", 2710, "jo"])), "{way}");
            }
            // Said, the client's word goes as the trailing word in either
            // form: a weighty card is refused without it.
            client.approve_ask("yd-link", 2710, "jo", true, 0).unwrap();
            let sent = yard.asked("ApproveAsk").last().cloned();
            if client.is_remote() {
                assert_eq!(
                    sent,
                    Some(json!({"bead": "yd-link", "ask": 2710, "actor": "jo", "weighed": true})),
                    "{way}"
                );
            } else {
                assert_eq!(sent, Some(json!(["yd-link", 2710, "jo", true])), "{way}");
            }
            // The follow-ons the card drew go as `shown`, by name, or sixth
            // in the order the socket takes, after a `values` of null; the
            // answer says what they did.
            yard.answer(
                "ApproveAsk",
                r#"{"result": {"bead": "yd-link", "ask": 2710, "argv": ["peer", "allow", "airy"],
                    "result": "ok", "follows": {"ran": [{"bead": "yd-link", "ask": 2711,
                    "argv": ["peer", "mail", "airy"], "result": "sent"}], "wait": [2712],
                    "refused": "ask 2712: the source is gone"}}}"#,
            );
            let ran = client.approve_ask("yd-link", 2710, "jo", false, 2).unwrap();
            let follows = ran.follows.unwrap();
            assert_eq!(follows.ran[0].argv, ["peer", "mail", "airy"], "{way}");
            assert_eq!(follows.wait, [2712], "{way}");
            assert_eq!(follows.refused, "ask 2712: the source is gone", "{way}");
            client.approve_ask("yd-link", 2710, "jo", true, 2).unwrap();
            let sent = yard.asked("ApproveAsk");
            let sent = &sent[sent.len() - 2..];
            if client.is_remote() {
                assert_eq!(
                    sent,
                    [
                        json!({"bead": "yd-link", "ask": 2710, "actor": "jo", "shown": 2}),
                        json!({"bead": "yd-link", "ask": 2710, "actor": "jo", "weighed": true, "shown": 2}),
                    ],
                    "{way}"
                );
            } else {
                assert_eq!(
                    sent,
                    [
                        json!(["yd-link", 2710, "jo", false, null, 2]),
                        json!(["yd-link", 2710, "jo", true, null, 2]),
                    ],
                    "{way}"
                );
            }
            // A pairing approval answers the transient beside the safe
            // sentence: the code, where the device reaches the yard, when
            // it runs out and the QR string, with the yard and the
            // channel key where there are any. Any other approval, and a
            // yard from before the field, answer none.
            assert_eq!(approved.pairing, None, "{way}");
            yard.answer(
                "ApproveAsk",
                r#"{"result": {"bead": "yd-crm", "ask": 65, "asker": "yardmaster",
                    "argv": ["user", "device", "pair", "jo", "watch"],
                    "does": ["opens a pairing for the device watch of jo."],
                    "result": "a pairing was opened for the device watch of jo, good until 09:30:00: the code was shown to the approver alone and is kept nowhere",
                    "pairing": {"user": "jo", "device": "watch", "code": "K7QM-2XPD",
                        "address": "https://mac.example.net", "expires": "2026-10-08T09:30:00Z",
                        "qr": "https://mac.example.net#K7QM-2XPD"}}}"#,
            );
            let pairing = approve().unwrap().pairing.unwrap();
            assert_eq!(pairing.user, "jo", "{way}");
            assert_eq!(pairing.device, "watch", "{way}");
            assert_eq!(pairing.code, "K7QM-2XPD", "{way}");
            assert_eq!(pairing.address, "https://mac.example.net", "{way}");
            assert_eq!(pairing.yard, "", "{way}");
            assert_eq!(pairing.expires, "2026-10-08T09:30:00Z", "{way}");
            assert_eq!(pairing.channel_key, "", "{way}");
            assert_eq!(pairing.qr, "https://mac.example.net#K7QM-2XPD", "{way}");
            // The yard says no, in its words, whole.
            let refusal = "ask 2710 says the link with airy takes 30 mails an hour now, and it takes 100: the card is from before that changed. Nothing ran. Decline it; it is asked again if it is still wanted.";
            yard.answer(
                "ApproveAsk",
                &json!({"error": {"code": "error", "message": refusal}}).to_string(),
            );
            assert_eq!(approve().unwrap_err().to_string(), refusal, "{way}");
            // The yard went away over the call: no reply, and no word on
            // whether the command ran.
            yard.answer_nothing("ApproveAsk");
            let err = approve().unwrap_err();
            assert!(matches!(err, Error::Down(_)), "{way}: {err:?}");
        }
    }

    #[test]
    fn a_run_ask_in_the_queue_and_on_the_bead() {
        let yard = Yard::start();
        let run = json!({"argv": ["peer", "allow", "airy", "--mail-limit", "300"],
            "command": "yardr peer allow airy --mail-limit 300",
            "does": ["the link with airy takes 300 mails and asks an hour from it. It takes 30 now."],
            "back": "yardr peer allow airy --mail-limit 30",
            "files": [{"name": "address", "text": "airy.example.net:8790\n"}]});
        let ran = json!({"argv": ["peer", "allow", "airy", "--mail-limit", "300"],
            "result": "peer airy: takes 300 mails and asks an hour, and 2400 files"});
        yard.answer(
            "UserAsks",
            &json!({"result": {
                "open": [{"bead": "yd-link", "ask": 18, "question": "Take more mail from airy?",
                          "asker": "yardmaster", "run": run}],
                "decided": [{"bead": "yd-link", "ask": 17, "question": "Take more mail from airy?",
                             "asker": "yardmaster", "state": "answered", "run": run, "ran": ran},
                            {"bead": "yd-link", "ask": 16, "question": "Move them now?",
                             "asker": "yardmaster", "state": "answered", "option": 1}]
            }})
            .to_string(),
        );
        let asks = yard.client().user_asks("jo").unwrap();
        let asked = asks.open[0].run.as_ref().unwrap();
        assert_eq!(asked.line(), "yardr peer allow airy --mail-limit 300");
        // The yard's sentences and take-back command still on the wire
        // are read past: the card draws neither.
        assert_eq!(
            asked.files,
            [RunFile {
                name: "address".into(),
                text: "airy.example.net:8790\n".into()
            }]
        );
        assert_eq!(asks.decided[0].run.as_ref(), Some(asked));
        let did = asks.decided[0].ran.as_ref().unwrap();
        assert_eq!(did.line(), "yardr peer allow airy --mail-limit 300");
        assert!(did.result.starts_with("peer airy: takes 300 mails"));
        // An import's argv stays the yard's `pack`, and what ran keeps the
        // argv's words.
        let import = Ran {
            argv: ["pack", "apply", "telegram"]
                .into_iter()
                .map(str::to_string)
                .collect(),
            ..Ran::default()
        };
        assert_eq!(import.line(), "yardr pack apply telegram");
        // Any other ask has neither.
        assert_eq!((&asks.decided[1].run, &asks.decided[1].ran), (&None, &None));
        // The words alone are put together as the yard does it.
        let words = Run {
            argv: asked.argv.clone(),
            ..Run::default()
        };
        assert_eq!(words.line(), asked.line());

        yard.answer(
            "Bead",
            &json!({"result": {"id": "yd-link", "asks": [
                {"ask": 18, "question": "Take more mail from airy?", "options": [],
                 "state": "open", "run": run},
                {"ask": 17, "question": "Take more mail from airy?", "options": [],
                 "state": "answered", "run": run, "ran": ran},
                {"ask": 16, "question": "Move them now?", "state": "answered", "option": 1}
            ]}})
            .to_string(),
        );
        let bead = yard.client().bead("yd-link").unwrap();
        assert_eq!(bead.asks[0].run.as_ref(), Some(asked));
        assert_eq!(bead.asks[0].ran, None);
        assert_eq!(bead.asks[1].ran.as_ref(), Some(did));
        assert_eq!(bead.asks[2].run, None);
    }

    /// A run ask that adds a source carries its files: each declaration
    /// and command file, whole, in the yard's order. The keys a yard still
    /// sends beside them (its sentences, the take-back command, the old
    /// `carried` and `pack`) are read past. An ask that carries none has
    /// no `files`, which reads as none.
    /// A carrying out that failed says so beside what it printed.
    #[test]
    fn a_run_ask_that_adds_a_source_carries_its_files() {
        let run: Run = serde_json::from_value(json!({
            "argv": ["pack", "apply", "telegram"],
            "command": "yardr connector apply telegram",
            "description": "Import a connector into the yard: set the yard to what it says",
            "does": ["connector telegram (embedded in yardr ecbab09), into the yard: it adds 1 source."],
            "back": "yardr source rm telegram",
            "back_by": "the operator",
            "carried": [{"name": "telegram", "text": "name: telegram\n",
                         "files": [{"program": "telegram/normalize", "text": "#!/bin/sh\n", "sha256": "dc24"}]}],
            "pack": {"name": "telegram", "kind": "source", "label": "ecbab09",
                     "plan": {"objects": [{"kind": "file", "name": "x", "action": "change"}]}},
            "files": [
                {"name": "telegram.yaml", "text": "name: telegram\nbase: https://api.telegram.org\n"},
                {"name": "telegram/normalize", "text": "#!/bin/sh\n"}
            ]
        }))
        .unwrap();
        assert_eq!(
            run.description,
            "Import a connector into the yard: set the yard to what it says"
        );
        assert_eq!(
            run.files,
            [
                RunFile {
                    name: "telegram.yaml".into(),
                    text: "name: telegram\nbase: https://api.telegram.org\n".into()
                },
                RunFile {
                    name: "telegram/normalize".into(),
                    text: "#!/bin/sh\n".into()
                }
            ]
        );
        // None carried: the key absent, or null.
        let bare: Run = serde_json::from_value(json!({
            "argv": ["peer", "list"], "command": "yardr peer list"
        }))
        .unwrap();
        assert!(bare.files.is_empty());
        let null: Run =
            serde_json::from_value(json!({"argv": ["peer", "list"], "files": null})).unwrap();
        assert!(null.files.is_empty());

        let failed: Ran = serde_json::from_value(json!({
            "argv": ["pack", "apply", "telegram"],
            "result": "ask 7 was carded at ecbab09, and the yard reads ecbab10 now, whose connector differs: nothing further was applied. Ask again if it is still wanted, or finish it with yardr connector apply telegram in a terminal.",
            "failed": true
        }))
        .unwrap();
        assert!(failed.failed);
        assert!(failed.result.contains("nothing further"));
        // Absent where the approval ran in its own write.
        let ran: Ran = serde_json::from_value(json!({
            "argv": ["pack", "apply", "telegram"],
            "result": "applied connector telegram to the yard: 1 created, 0 changed, 0 unchanged\ndeclared source telegram: added"
        }))
        .unwrap();
        assert!(!ran.failed);
    }

    #[test]
    fn a_secret_ask_in_the_queue_and_on_the_bead() {
        let yard = Yard::start();
        let secret = json!({"source": "books", "env": ["BOOKS_TOKEN"],
            "line": "a secret: BOOKS_TOKEN, for the source books (https://books.example.com)"});
        // What a yard that says what the value reaches sends with it: its
        // lines, in their order.
        let reach = [
            "lands in: the source's env_file, or sources/books.env in the yard's home when it has none",
            "read by: declared calls (yardr call books ...) and the source's check, from the file at each call",
            "not reached: thread commands (yardr reply, thread open, thread state), which read the speaker's own file; a crew member's is given with --for-crew",
        ];
        let reached = json!({"source": "books", "env": ["BOOKS_TOKEN"], "reach": reach,
            "line": "a secret: BOOKS_TOKEN, for the source books (https://books.example.com)"});
        // What a yard that says the kind of a secret sends: the harness
        // whose API key is asked for (with the crew member at whose login
        // screen it is asked, which the window does not read), and the
        // waiting login whose input it is. Neither has a source or a reach.
        // A group's ask has no source either, and names the group.
        let key = json!({"source": "", "env": ["ANTHROPIC_API_KEY"],
            "crew": "yardmaster", "harness": "claude",
            "line": "a secret: ANTHROPIC_API_KEY, the API key Claude Code runs with, asked for crew member yardmaster; it is read by every Claude Code session that burns the operator's login (the crew, groups without login_for, the operator's conversations), from its next start"});
        let waiting = json!({"source": "", "env": ["INPUT"], "login": "claude-example1",
            "line": "a secret: INPUT, for the waiting login claude-example1"});
        let grouped = json!({"source": "", "env": ["SIGN_TOKEN", "SIGN_USER"], "group": "signers",
            "line": "a secret: SIGN_TOKEN and SIGN_USER, for the group signers; each of its sessions gets them from its next start"});
        yard.answer(
            "UserAsks",
            &json!({"result": {
                "open": [{"bead": "yd-crm", "ask": 18, "question": "The token for the books",
                          "asker": "yardmaster", "secret": secret}],
                "decided": [{"bead": "yd-crm", "ask": 17, "question": "The token for the books",
                             "asker": "yardmaster", "state": "answered",
                             "secret": secret, "concealed": false, "given": ["BOOKS_TOKEN"]},
                            {"bead": "yd-crm", "ask": 16, "question": "Move them now?",
                             "asker": "yardmaster", "state": "answered", "option": 1},
                            {"bead": "yd-crm", "ask": 15, "question": "The token for the books",
                             "asker": "yardmaster", "state": "answered",
                             "secret": reached, "given": ["BOOKS_TOKEN"]},
                            {"bead": "yd-crm", "ask": 14, "question": "The key it runs with",
                             "asker": "yardmaster", "state": "answered",
                             "secret": key, "given": ["ANTHROPIC_API_KEY"]},
                            {"bead": "yd-crm", "ask": 13, "question": "The code the sign-in showed",
                             "asker": "yardmaster", "state": "answered",
                             "secret": waiting, "given": ["INPUT"]},
                            {"bead": "yd-crm", "ask": 12, "question": "The token the release is signed with",
                             "asker": "yardmaster", "state": "answered",
                             "secret": grouped, "given": ["SIGN_TOKEN", "SIGN_USER"]}]
            }})
            .to_string(),
        );
        let asks = yard.client().user_asks("jo").unwrap();
        let asked = asks.open[0].secret.as_ref().unwrap();
        assert_eq!(asked.source, "books");
        assert_eq!(asked.env, ["BOOKS_TOKEN"]);
        assert!(
            asked
                .line
                .starts_with("a secret: BOOKS_TOKEN, for the source books")
        );
        assert_eq!(asks.decided[0].given, ["BOOKS_TOKEN"]);
        assert_eq!(asks.decided[0].secret.as_ref(), Some(asked));
        // Any other ask has neither.
        assert_eq!(asks.decided[1].secret, None);
        assert!(asks.decided[1].given.is_empty());
        // The reach is the yard's lines in the order it sent them; a secret
        // it sent none for has none, as an ask from before the field has.
        assert!(asked.reach.is_empty());
        assert_eq!(asks.decided[2].secret.as_ref().unwrap().reach, reach);
        // The kind is the yard's to say: a harness key names its harness, a
        // waiting login's input its login, a group's ask its group, and any
        // other secret, as one from a yard from before the three fields,
        // names none.
        fn kind(secret: &Option<Secret>) -> (&str, &str, &str) {
            let secret = secret.as_ref().unwrap();
            (
                secret.harness.as_str(),
                secret.login.as_str(),
                secret.group.as_str(),
            )
        }
        assert_eq!(kind(&asks.open[0].secret), ("", "", ""));
        assert_eq!(kind(&asks.decided[2].secret), ("", "", ""));
        assert_eq!(kind(&asks.decided[3].secret), ("claude", "", ""));
        assert_eq!(kind(&asks.decided[4].secret), ("", "claude-example1", ""));
        assert_eq!(kind(&asks.decided[5].secret), ("", "", "signers"));
        // An ask the yard says nothing of is concealed, in the queue and
        // on the bead; one it marks unconcealed is not.
        assert!(asks.open[0].concealed);
        assert!(!asks.decided[0].concealed);
        assert!(asks.decided[1].concealed);

        yard.answer(
            "Bead",
            &json!({"result": {"id": "yd-crm", "asks": [
                {"ask": 18, "question": "The token for the books", "options": [],
                 "state": "open", "secret": secret},
                {"ask": 17, "question": "The token for the books", "options": [],
                 "state": "answered", "secret": secret, "concealed": false, "given": ["BOOKS_TOKEN"]},
                {"ask": 16, "question": "Move them now?", "state": "answered", "option": 1},
                {"ask": 15, "question": "The token for the books", "options": [],
                 "state": "answered", "secret": reached, "given": ["BOOKS_TOKEN"]},
                {"ask": 14, "question": "The key it runs with", "options": [],
                 "state": "answered", "secret": key, "given": ["ANTHROPIC_API_KEY"]},
                {"ask": 13, "question": "The code the sign-in showed", "options": [],
                 "state": "answered", "secret": waiting, "given": ["INPUT"]},
                {"ask": 12, "question": "The token the release is signed with", "options": [],
                 "state": "answered", "secret": grouped, "given": ["SIGN_TOKEN", "SIGN_USER"]}
            ]}})
            .to_string(),
        );
        let bead = yard.client().bead("yd-crm").unwrap();
        assert_eq!(bead.asks[0].secret.as_ref(), Some(asked));
        assert!(bead.asks[0].given.is_empty());
        assert_eq!(bead.asks[1].given, ["BOOKS_TOKEN"]);
        assert_eq!(bead.asks[2].secret, None);
        assert_eq!(bead.asks[3].secret.as_ref().unwrap().reach, reach);
        assert_eq!(kind(&bead.asks[0].secret), ("", "", ""));
        assert_eq!(kind(&bead.asks[4].secret), ("claude", "", ""));
        assert_eq!(kind(&bead.asks[5].secret), ("", "claude-example1", ""));
        assert_eq!(kind(&bead.asks[6].secret), ("", "", "signers"));
        assert!(bead.asks[0].concealed);
        assert!(!bead.asks[1].concealed);
        assert!(bead.asks[2].concealed);
    }

    /// The same client, the same requests, the same answers, whichever way
    /// the yard is reached.
    #[test]
    fn a_call_an_image_and_the_stream_by_the_socket_and_at_an_address() {
        // On Windows Yard::start() is the TCP yard, so both arms would be
        // the same yard twice; the stopped-yard tail below is three refused
        // connects, two seconds each there, and is covered once.
        #[cfg(unix)]
        let yards = vec![Yard::start(), Yard::start_tcp()];
        #[cfg(not(unix))]
        let yards = vec![Yard::start()];
        for yard in yards {
            let client = yard.client();
            let way = client.place();
            // A call, its result and what it was asked with.
            yard.answer(
                "GetUser",
                r#"{"result": {"name": "jo", "cursor": 3, "notification_cursor": 0}}"#,
            );
            assert_eq!(client.get_user("jo").unwrap().cursor, 3, "{way}");
            assert_eq!(yard.asked("GetUser"), vec![json!({"name": "jo"})], "{way}");
            // One that answers nothing, a list, and null for a list.
            yard.answer("AckUserInbox", "{}");
            client.ack_user_inbox("jo", 12).unwrap();
            yard.answer("Crew", r#"{"result": null}"#);
            assert_eq!(client.crew().unwrap(), vec![], "{way}");
            // The yard says no, in its words.
            yard.answer(
                "Mail",
                r#"{"error": {"code": "error", "message": "mail is 1 to 4096 bytes"}}"#,
            );
            let err = client.mail("yardmaster", "", "jo", &[], "").unwrap_err();
            assert_eq!(err.to_string(), "mail is 1 to 4096 bytes", "{way}");
            // What is no reply.
            yard.answer_status("Head", 500, "{}");
            assert!(matches!(client.head(), Err(Error::Protocol(_))), "{way}");
            // A server that replaces itself is asked again.
            yard.answer("Head", r#"{"result": 4}"#);
            yard.answer_once_status(
                "Head",
                503,
                r#"{"error": {"code": "replacing", "message": "the server is replacing itself"}}"#,
            );
            assert_eq!(client.head().unwrap(), 4, "{way}");
            assert_eq!(yard.asked("Head").len(), 3, "{way}");
            // A long reply in chunks.
            let text = "x".repeat(4000);
            let letters: Vec<Value> = (1..=20)
                .map(|seq| json!({"seq": seq, "from": "yardmaster", "to": "jo", "text": text}))
                .collect();
            yard.answer_chunked(
                "Conversation",
                &json!({ "result": letters }).to_string(),
                1000,
            );
            let got = client.conversation("jo", "yardmaster", 0).unwrap();
            assert_eq!((got.len(), got[19].text.as_str()), (20, text.as_str()));
            // An image: bytes that are no text, and the one that is gone.
            let bytes: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
            yard.blob(HASH, &bytes);
            assert_eq!(client.blob(HASH).unwrap(), Some(bytes), "{way}");
            assert_eq!(client.blob(&"00".repeat(32)).unwrap(), None, "{way}");
            // An image to the yard, larger than one write.
            yard.answer(
                "PutBlob",
                &json!({"result": {"hash": HASH, "type": "image/png", "bytes": 70}}).to_string(),
            );
            let large = vec![7u8; 300_000];
            assert_eq!(client.put_blob(&large).unwrap().hash, HASH, "{way}");
            assert_eq!(
                yard.asked("PutBlob"),
                vec![json!({"data": BASE64.encode(&large)})],
                "{way}"
            );
            // A file of more than one part goes in parts. A yard from
            // before `PutBlobPart` answers the first as a method it does
            // not have, and the file goes whole, as it always did.
            let mib = vec![7u8; 1 << 20];
            assert_eq!(client.put_blob(&mib).unwrap().hash, HASH, "{way}");
            assert_eq!(yard.asked("PutBlobPart"), vec![part_at(&mib, 0)], "{way}");
            assert_eq!(
                yard.asked("PutBlob")[1],
                json!({"data": BASE64.encode(&mib)}),
                "{way}"
            );
            // The same yard once it has the call takes it in three parts,
            // each where the answer before said the next starts, and the
            // file is the last answer's.
            let whole = crate::fetch::sha256(&mib);
            yard.answer_parts(
                mib.len(),
                BLOB_PART_BYTES,
                &json!({"hash": whole, "type": "application/octet-stream", "bytes": mib.len()})
                    .to_string(),
            );
            let put = client.put_blob(&mib).unwrap();
            assert_eq!((put.hash, put.bytes), (whole, mib.len() as u64), "{way}");
            assert_eq!(
                yard.asked("PutBlobPart")[1..],
                [0, BLOB_PART_BYTES, 2 * BLOB_PART_BYTES].map(|at| part_at(&mib, at)),
                "{way}"
            );
            assert_eq!(yard.asked("PutBlob").len(), 2, "{way}");
            // The stream: what is after the seq, then what happens, until
            // the server goes away.
            yard.emit(r#"{"seq": 3, "kind": "mail"}"#);
            yard.emit(r#"{"seq": 4, "kind": "mail", "data": {"text": "four"}}"#);
            let mut events = client.events(3, QUIET).unwrap();
            assert_eq!(events.next().unwrap().unwrap().text("text"), "four");
            yard.emit(r#"{"seq": 5, "kind": "crew_started"}"#);
            assert_eq!(events.next().unwrap().unwrap().seq, 5, "{way}");
            assert_eq!(yard.streams_asked(), vec![3], "{way}");
            yard.stop();
            assert!(events.next().is_none(), "{way}");
            // And nothing listens.
            let head = client.head();
            assert!(matches!(head, Err(Error::Down(_))), "{way}: {head:?}");
            assert!(
                matches!(client.events(0, QUIET), Err(Error::Down(_))),
                "{way}"
            );
            assert!(matches!(client.blob(HASH), Err(Error::Down(_))), "{way}");
        }
    }

    /// Windows: what stopping a stream rests on. A read already waiting on
    /// a socket is ended by cancelling the reads of another handle of it,
    /// which is what a stream's stop handle holds (a copy of the socket
    /// the reader reads), and a cancel that finds nothing waiting leaves
    /// the socket as it was. The peer here neither writes nor closes while
    /// the read waits, so nothing but the cancel can end the wait.
    #[cfg(windows)]
    #[test]
    fn cancelling_the_reads_of_a_socket_ends_a_read_waiting_on_another_handle_of_it() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        let handle = client.try_clone().unwrap();

        // With no read waiting the cancel has nothing to end, and the socket
        // reads on as before.
        cancel_reads(&handle);
        peer.write_all(b"x").unwrap();
        let mut byte = [0u8];
        assert_eq!(client.read(&mut byte).unwrap(), 1);
        assert_eq!(byte, *b"x");

        let (sent, received) = std::sync::mpsc::channel();
        let reader = thread::spawn(move || sent.send(client.read(&mut byte)).unwrap());
        // The cancel is made again until the reader answers: one that came
        // before the reader waits finds nothing, which is harmless, and the
        // test then fails for want of a wait to end, not for the cancel.
        let deadline = Instant::now() + Duration::from_secs(2);
        let waited = loop {
            thread::sleep(Duration::from_millis(50));
            cancel_reads(&handle);
            match received.try_recv() {
                Ok(waited) => break waited,
                Err(_) if Instant::now() < deadline => {}
                Err(_) => panic!("the cancel ends the wait of a read on another handle"),
            }
        };
        assert!(waited.is_err(), "{waited:?}");
        reader.join().unwrap();
    }

    /// The reader that waits for the next event of a quiet stream is woken
    /// by stopping it, whatever the yard does about that: these yards keep
    /// the stream open when their client hangs up, as a proxy that takes
    /// the FIN for a half-close does. Stopped before the reader waits, its
    /// read would fail at once on any system, so it has read an event first.
    #[test]
    fn stopping_an_idle_event_stream_unblocks_its_reader() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            yard.hold_streams();
            yard.emit(r#"{"seq": 1, "kind": "crew_started"}"#);
            let way = yard.client().place();
            let mut events = yard.client().events(0, QUIET).unwrap();
            let stop = events.stop_handle();
            let (read, first) = std::sync::mpsc::channel();
            let (sent, received) = std::sync::mpsc::channel();
            let reader = std::thread::spawn(move || {
                // The event that is there, and then the wait for another.
                let event = events.next();
                read.send(event).unwrap();
                sent.send(events.next()).unwrap();
            });
            let event = first.recv_timeout(Duration::from_secs(2)).unwrap();
            assert_eq!(event.unwrap().unwrap().seq, 1, "{way}");
            // Nothing says that the read is waiting. A little time makes it
            // so; a stop that came earlier still ends the reader, and the
            // test is then no proof, but never a failure.
            std::thread::sleep(Duration::from_millis(100));

            stop.stop();

            let ended = received
                .recv_timeout(Duration::from_secs(1))
                .unwrap_or_else(|_| panic!("{way}: stopping the stream wakes its reader"));
            assert!(!matches!(ended, Some(Ok(_))), "{way}: {ended:?}");
            reader.join().unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn at_an_address_a_request_stands_under_user_with_the_token() {
        let yard = Yard::start_tcp();
        let client = yard.client();
        let host = yard.address().strip_prefix("http://").unwrap().to_string();
        assert!(client.is_remote());
        assert_eq!(client.place(), format!("The yard: {}", yard.address()));
        // The token is in no word a client says of itself.
        assert!(!format!("{client:?}").contains(TOKEN));

        yard.answer("Head", r#"{"result": 12}"#);
        assert_eq!(client.head().unwrap(), 12);
        let request = yard.last_request();
        assert!(
            request.starts_with("POST /user/call/Head HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(request.contains(&format!("Host: {host}\r\n")), "{request}");
        assert!(
            request.contains(&format!("Authorization: Bearer {TOKEN}\r\n")),
            "{request}"
        );
        assert!(
            request.contains(&format!(
                "X-Yardr-Client: footplate/{}\r\n",
                env!("CARGO_PKG_VERSION")
            )),
            "{request}"
        );

        yard.blob(HASH, b"png");
        client.blob(HASH).unwrap();
        assert!(
            yard.last_request()
                .starts_with(&format!("GET /user/blobs/{HASH} HTTP/1.1\r\n"))
        );
        let _stream = client.events(7, QUIET).unwrap();
        assert!(
            yard.last_request()
                .starts_with("GET /user/events?after=7 HTTP/1.1\r\n")
        );

        // Who the token is.
        assert_eq!(
            client.me().unwrap(),
            Me {
                user: "jo".into(),
                said_by: "laptop".into(),
                yard: "south".into()
            }
        );
        assert!(yard.last_request().starts_with("GET /user/me HTTP/1.1\r\n"));

        // By the socket no request has a token to carry.
        let near = Yard::start();
        near.answer("Head", r#"{"result": 0}"#);
        near.client().head().unwrap();
        assert!(
            !near
                .last_request()
                .to_ascii_lowercase()
                .contains("authorization"),
            "{}",
            near.last_request()
        );
    }

    #[test]
    fn a_token_the_yard_does_not_know_is_not_let_in_and_nothing_is_asked_twice() {
        let yard = Yard::start_tcp();
        yard.answer("Head", r#"{"result": 12}"#);
        let stranger = yard.client_with("yardr-dev-unknown");
        let before = yard.requests();
        let err = stranger.head().unwrap_err();
        assert!(matches!(err, Error::NotLetIn), "{err:?}");
        assert_eq!(err.to_string(), "this device is no longer let in");
        // One request: a 401 is no fault that passes.
        assert_eq!(yard.requests(), before + 1);
        assert!(matches!(stranger.me(), Err(Error::NotLetIn)));
        assert!(matches!(stranger.blob(HASH), Err(Error::NotLetIn)));
        assert!(matches!(stranger.events(0, QUIET), Err(Error::NotLetIn)));
        assert_eq!(yard.requests(), before + 4);
        // The four left a line each: the yard's own 401, with no id, as no
        // edge stands in front of it.
        let refused = |method: &str, path: &str, status: u16, wait: &str| {
            format!(
                "call failed: request=none method={method} path={path} outcome=refused status={status} timeout={wait}"
            )
        };
        assert_eq!(
            take_said(),
            [
                refused("POST", "/call/Head", 401, "30s"),
                refused("GET", "/me", 401, "30s"),
                refused("GET", &format!("/blobs/{HASH}"), 401, "30s"),
                refused("GET", "/events?after=0", 401, "60s"),
            ]
        );
        // The call never reached the yard's store.
        assert_eq!(yard.asked("Head"), Vec::<Value>::new());

        // A device that is removed: its stream is closed, and its token is
        // refused from then on.
        let client = yard.client();
        assert_eq!(client.head().unwrap(), 12);
        let mut events = client.events(0, QUIET).unwrap();
        yard.add_device("yardr-dev-phone");
        yard.remove_device(TOKEN);
        assert!(events.next().is_none());
        assert!(matches!(client.head(), Err(Error::NotLetIn)));
        assert_eq!(take_said(), [refused("POST", "/call/Head", 401, "30s")]);

        // A yard with no device at all has nothing under /user/, with a
        // token or without: 404, which is said as what it is.
        yard.remove_device("yardr-dev-phone");
        for err in [client.me().unwrap_err(), client.head().unwrap_err()] {
            assert!(matches!(err, Error::NoDevice), "{err:?}");
        }
        assert_eq!(
            take_said(),
            [
                refused("GET", "/me", 404, "30s"),
                refused("POST", "/call/Head", 404, "30s"),
            ]
        );
        // An image that is gone is 404 too, and is no such thing: no
        // failure, so no line.
        yard.add_device(TOKEN);
        assert_eq!(client.blob(HASH).unwrap(), None);
        assert_eq!(take_said(), Vec::<String>::new());
    }

    /// Through the edge, a good pair reaches the yard: every call carries
    /// the session token beside the device's, and the yard answers the
    /// device as ever, without ever seeing the session.
    #[test]
    fn through_the_edge_a_good_pair_reaches_the_yard() {
        let yard = Yard::start_tcp();
        yard.answer("Head", r#"{"result": 12}"#);
        let edge = Router::start(&yard, SESSION);
        let client = edge.client_with(TOKEN, SESSION);
        assert_eq!(client.head().unwrap(), 12);
        assert_eq!(edge.proxied(), 1);
        // The call's body crossed the edge whole.
        assert_eq!(yard.asked("Head"), vec![serde_json::json!({})]);
        // Both tokens rode to the edge.
        let request = edge.last_request();
        assert!(
            request.starts_with("POST /user/call/Head HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(
            request.contains(&format!("Authorization: Bearer {TOKEN}\r\n")),
            "{request}"
        );
        assert!(
            request.contains(&format!("X-Edge-Token: {SESSION}\r\n")),
            "{request}"
        );
        // And the yard saw the device alone.
        let request = yard.last_request();
        assert!(
            request.contains(&format!("Authorization: Bearer {TOKEN}\r\n")),
            "{request}"
        );
        assert!(
            !request.to_ascii_lowercase().contains("x-edge-token"),
            "{request}"
        );
        // The session is in no word a client says of itself.
        assert!(!format!("{client:?}").contains(SESSION));
        // Who the pair is, and the stream after it.
        assert_eq!(client.me().unwrap().user, "jo");
        let _stream = client.events(0, QUIET).unwrap();
        assert_eq!(edge.proxied(), 3);
        assert!(
            edge.last_request()
                .contains(&format!("X-Edge-Token: {SESSION}\r\n"))
        );

        // A direct client sends no session header.
        yard.client().head().unwrap();
        assert!(
            !yard
                .last_request()
                .to_ascii_lowercase()
                .contains("x-edge-token"),
            "{}",
            yard.last_request()
        );
    }

    /// Through the edge, a named yard rides beside the session on every
    /// call and on the pairing; an unnamed one sends no header, and the
    /// edge reaches the account's own yard.
    #[test]
    fn through_the_edge_a_named_yard_rides_beside_the_session() {
        let yard = Yard::start_tcp();
        yard.answer("Head", r#"{"result": 12}"#);
        let edge = Router::start(&yard, SESSION);
        // Named: every call says which of the account's yards, beside
        // the session.
        let named = edge.client_with_yard(TOKEN, SESSION, "airy");
        assert_eq!(named.head().unwrap(), 12);
        assert_eq!(named.me().unwrap().user, "jo");
        let request = edge.last_request();
        assert!(request.contains("X-Edge-Yard: airy\r\n"), "{request}");
        assert!(
            request.contains(&format!("X-Edge-Token: {SESSION}\r\n")),
            "{request}"
        );
        // And the pairing too.
        yard.pair("K7QM-2XPD");
        let address = Address::parse(edge.address()).unwrap();
        pair_hosted(&address, "K7QM-2XPD", SESSION, "airy").unwrap();
        assert!(
            edge.last_request().contains("X-Edge-Yard: airy\r\n"),
            "{}",
            edge.last_request()
        );
        // Unnamed: no header rides, as today.
        edge.client_with(TOKEN, SESSION).head().unwrap();
        assert!(
            !edge
                .last_request()
                .to_ascii_lowercase()
                .contains("x-edge-yard"),
            "{}",
            edge.last_request()
        );
        // One that is no token rides on no request either.
        edge.client_with_yard(TOKEN, SESSION, "airy farm")
            .head()
            .unwrap();
        assert!(
            !edge
                .last_request()
                .to_ascii_lowercase()
                .contains("x-edge-yard"),
            "{}",
            edge.last_request()
        );
    }

    /// Through the edge, a request written after the edge has accepted
    /// waits for its bytes: the edge blocks for them instead of hanging
    /// up on the empty read, as a nonblocking accept would.
    #[test]
    fn the_edge_waits_for_a_request_written_late() {
        let yard = Yard::start_tcp();
        yard.answer("Head", r#"{"result": 12}"#);
        let edge = Router::start(&yard, SESSION);
        let target = edge.address().strip_prefix("http://").unwrap().to_string();
        let mut conn = TcpStream::connect(target).unwrap();
        // The edge accepts and reaches its read with nothing written:
        // many of its accept polls pass first.
        thread::sleep(Duration::from_millis(100));
        write!(
            conn,
            "POST /user/call/Head HTTP/1.1\r\nHost: edge\r\nAuthorization: Bearer {TOKEN}\r\nX-Edge-Token: {SESSION}\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
        )
        .unwrap();
        conn.flush().unwrap();
        let mut reply = String::new();
        BufReader::new(conn).read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 200 "), "{reply}");
        assert_eq!(edge.proxied(), 1);
    }

    /// The two 401s through the edge are told apart by the response's
    /// shape: the edge's own refuses the session, the yard's the device,
    /// and neither is asked twice. A third, which has neither's header, is
    /// no refusal of the device: it is said as what it is, and the calls
    /// beside it go on.
    #[test]
    fn a_refused_session_and_a_refused_device_are_told_apart() {
        let yard = Yard::start_tcp();
        yard.answer("Head", r#"{"result": 12}"#);
        let edge = Router::start(&yard, SESSION);

        // No session the edge knows: its own 401, and the yard hears
        // nothing of any of it.
        let stranger = edge.client_with(TOKEN, "kratos-dev-unknown");
        let err = stranger.head().unwrap_err();
        assert!(matches!(err, Error::NotSignedIn), "{err:?}");
        assert_eq!(err.to_string(), "this session is no longer signed in");
        assert_eq!(edge.proxied(), 0);
        assert_eq!(yard.requests(), 0);
        assert!(matches!(stranger.me(), Err(Error::NotSignedIn)));
        assert!(matches!(stranger.blob(HASH), Err(Error::NotSignedIn)));
        assert!(matches!(stranger.events(0, QUIET), Err(Error::NotSignedIn)));
        assert_eq!(edge.proxied(), 0);
        assert_eq!(yard.requests(), 0);

        // A session revoked at the edge is refused from then on.
        let client = edge.client_with(TOKEN, SESSION);
        assert_eq!(client.head().unwrap(), 12);
        edge.revoke(SESSION);
        assert!(matches!(client.head(), Err(Error::NotSignedIn)));
        assert_eq!(edge.proxied(), 1);
        assert_eq!(yard.asked("Head").len(), 1);

        // A device the yard does not know, with a good session: the
        // yard's own 401, passed through, which offers pairing again.
        edge.allow(SESSION);
        let wrong = edge.client_with("yardr-dev-unknown", SESSION);
        let err = wrong.head().unwrap_err();
        assert!(matches!(err, Error::NotLetIn), "{err:?}");
        assert_eq!(edge.proxied(), 2);
        // The call reached the yard, but never its store.
        assert_eq!(yard.asked("Head").len(), 1);

        // A known device with a good session, and the stream turned away
        // as a hosted vps yard's was (yardr-hosted-c0sb): a 401 of the
        // yard's web view, with neither header. It says nothing of the
        // device, which the calls beside it show, and it is not the words
        // of a device that is out.
        let known = edge.client_with(TOKEN, SESSION);
        edge.turn_away("/user/events");
        take_said();
        let Err(err) = known.events(0, QUIET) else {
            panic!("the stream opened");
        };
        assert!(matches!(err, Error::Gateway), "{err:?}");
        assert!(!err.to_string().contains("no longer"), "{err}");
        assert_eq!(
            take_said(),
            [
                "call failed: request=none method=GET path=/events?after=0 outcome=refused status=401 timeout=60s"
            ]
        );
        assert_eq!(known.head().unwrap(), 12);
        assert!(known.me().is_ok());
        // The turned-away request never reached the yard; the two calls did.
        assert_eq!(edge.proxied(), 4);
        // Passed again, the stream opens: the same device, the same session.
        edge.let_through();
        assert!(known.events(0, QUIET).is_ok());
    }

    /// A connection whose request has not arrived when the edge reads for
    /// it is held open for the request, not reset: the stranger's answer
    /// stays the edge's own 401, whatever its accept loop found first.
    #[test]
    fn a_request_that_is_not_there_when_the_edge_reads_is_waited_for() {
        use std::net::TcpStream;
        use std::time::Duration;

        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let at = edge.address().strip_prefix("http://").unwrap();
        let mut conn = TcpStream::connect(at).unwrap();
        // Nothing is sent, so the edge reads for the request before it
        // comes. A connection it closed would answer EOF; one it holds
        // open holds this read to its timeout instead.
        conn.set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        let waiting = conn.read(&mut [0u8; 1]).unwrap_err();
        assert!(
            matches!(
                waiting.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ),
            "expected the edge to keep waiting for a request, got {waiting:?}"
        );
        // And the request that comes then is refused as ever, at the edge.
        conn.set_read_timeout(Some(CALL_TIMEOUT)).unwrap();
        conn.write_all(
            b"POST /user/call HTTP/1.1\r\nHost: edge\r\nX-Edge-Token: kratos-dev-unknown\r\nContent-Length: 0\r\n\r\n",
        )
        .unwrap();
        let mut answer = String::new();
        conn.read_to_string(&mut answer).unwrap();
        assert!(
            answer.starts_with("HTTP/1.1 401 Unauthorized\r\n"),
            "{answer}"
        );
        assert!(
            answer.contains("\r\nX-Edge-Refusal: session\r\n"),
            "{answer}"
        );
        assert_eq!(edge.proxied(), 0);
        assert_eq!(yard.requests(), 0);
    }

    /// The shapes the two refusals are told by: the edge's carries
    /// `X-Edge-Refusal: session` with a body naming the edge, the yard's
    /// is plain `Unauthorized` with `WWW-Authenticate: Bearer` and no
    /// edge header — through the edge byte for byte. A 401 of the yard's
    /// web view has the words of its gateway and neither header.
    #[test]
    fn the_two_refusals_have_the_shapes_they_are_told_by() {
        use std::net::TcpStream;

        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let ask = |at: &str, head: &str| -> String {
            let mut conn = TcpStream::connect(at.strip_prefix("http://").unwrap()).unwrap();
            conn.write_all(head.as_bytes()).unwrap();
            let mut answer = String::new();
            conn.read_to_string(&mut answer).unwrap();
            answer
        };
        // The edge, with no session it knows.
        let answer = ask(
            edge.address(),
            "GET /user/me HTTP/1.1\r\nHost: edge\r\nConnection: close\r\n\r\n",
        );
        assert!(
            answer.starts_with("HTTP/1.1 401 Unauthorized\r\n"),
            "{answer}"
        );
        assert!(
            answer.contains("\r\nX-Edge-Refusal: session\r\n"),
            "{answer}"
        );
        assert!(
            answer.ends_with("{\"error\":\"edge: no Kratos session; sign in first\"}\n"),
            "{answer}"
        );
        // The yard, with no device it knows: direct, and through the edge
        // with a good session. The edge adds nothing.
        let head = "GET /user/me HTTP/1.1\r\nHost: yard\r\nAuthorization: Bearer unknown\r\nConnection: close\r\n\r\n";
        let direct = ask(yard.address(), head);
        assert!(
            direct.starts_with("HTTP/1.1 401 Unauthorized\r\n"),
            "{direct}"
        );
        assert!(
            direct.contains("\r\nWWW-Authenticate: Bearer\r\n"),
            "{direct}"
        );
        assert!(
            !direct.to_ascii_lowercase().contains("x-edge-refusal"),
            "{direct}"
        );
        assert!(direct.ends_with("Unauthorized\n"), "{direct}");
        let head = format!(
            "GET /user/me HTTP/1.1\r\nHost: edge\r\nAuthorization: Bearer unknown\r\nX-Edge-Token: {SESSION}\r\nConnection: close\r\n\r\n"
        );
        assert_eq!(ask(edge.address(), &head), direct);
        // The yard's web view, asked what is not its to answer: neither
        // header, so neither refusal.
        edge.turn_away("/user/me");
        let gateway = ask(edge.address(), &head);
        assert!(
            gateway.starts_with("HTTP/1.1 401 Unauthorized\r\n"),
            "{gateway}"
        );
        let lower = gateway.to_ascii_lowercase();
        assert!(
            !lower.contains("www-authenticate") && !lower.contains("x-edge-refusal"),
            "{gateway}"
        );
        assert!(
            gateway.ends_with(
                "the gateway's token is missing: the X-Edge-JWT header is not on the request\n"
            ),
            "{gateway}"
        );
    }

    /// Pairing through the edge: with a good session the code reaches the
    /// yard and the device is the yard's; with none the edge answers, and
    /// the code is never spent.
    #[test]
    fn pairing_through_the_edge_takes_a_session_first() {
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();

        // Without a session the edge knows, pairing says to sign in
        // first, and the pairing stays open.
        yard.pair("K7QM-2XPD");
        let Err(Error::Refused { code, message }) = pair(&address, "K7QM-2XPD") else {
            panic!("the edge let no session in");
        };
        assert_eq!(code, "no_session");
        assert!(message.starts_with("Sign in first"), "{message}");
        assert!(yard.pairing_open());
        assert_eq!(edge.proxied(), 0);

        // With one, the code is the device's token, once.
        let paired = pair_hosted(&address, "K7QM-2XPD", SESSION, "").unwrap();
        assert!(!yard.pairing_open());
        assert_eq!(edge.proxied(), 1);
        assert!(yard.devices().contains(&paired.token));
        assert_eq!(
            edge.client_with(&paired.token, SESSION).me().unwrap().user,
            "jo"
        );
        // The code is good once, and the session rode beside it.
        let Err(Error::Refused { code, .. }) = pair_hosted(&address, "K7QM-2XPD", SESSION, "")
        else {
            panic!("the code was good once");
        };
        assert_eq!(code, "no_pairing");
        assert!(
            edge.last_request()
                .contains(&format!("X-Edge-Token: {SESSION}\r\n")),
            "{}",
            edge.last_request()
        );
    }

    /// Pairing through the edge tells no ready yard from a wrong code:
    /// the edge's 403 reads as the yard not ready, and the code is never
    /// spent on it, while the yard's own 403 past a ready yard stays a
    /// wrong one.
    #[test]
    fn pairing_through_the_edge_tells_no_ready_yard_from_a_wrong_code() {
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();

        // No yard is ready: the edge's 403 is the yard not ready, in the
        // edge's sentence, and the pairing stays open.
        yard.pair("K7QM-2XPD");
        edge.no_yard("the yard is building");
        let Err(Error::Refused { code, message }) = pair_hosted(&address, "K7QM-2XPD", SESSION, "")
        else {
            panic!("no yard answered the code");
        };
        assert_eq!(code, "no_yard");
        assert_eq!(message, "the yard is building");
        assert!(yard.pairing_open());
        assert_eq!(edge.proxied(), 0);
        assert_eq!(yard.requests(), 0);

        // Past a ready yard, the yard's own 403 stays a wrong code: the
        // code is counted, and the pairing stays open for the next try.
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();
        let Err(Error::Refused { code, message }) = pair_hosted(&address, "WXYZ-2345", SESSION, "")
        else {
            panic!("a wrong code was taken");
        };
        assert_eq!(code, "wrong_code");
        assert!(message.starts_with("That is not the code."), "{message}");
        assert!(yard.pairing_open());
        assert_eq!(edge.proxied(), 1);
    }

    /// A member's pairing, opened at the edge with their own session: the
    /// edge answers the request itself and the yard hears nothing of it, the
    /// code redeems in the same session into a device that calls as the
    /// member's yard user, and the same code in another account's session
    /// is refused, spent, and adds no device. A pairing that stands is
    /// refused to a second opener with the yard user who holds it, and an
    /// edge that does not know the call is told from one that refuses it.
    #[test]
    fn a_member_opens_a_pairing_at_the_edge_with_their_own_session() {
        const OTHER: &str = "kratos-dev-other-account";
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        edge.allow(OTHER);
        edge.member(SESSION, "eve");
        let address = Address::parse(edge.address()).unwrap();

        // The member's session opens one, for the yard user the yard maps
        // them to and the device they name; the yard was asked nothing.
        let opened = open_pairing_hosted(&address, SESSION, "alice/lab", "phone").unwrap();
        assert_eq!(
            opened,
            Opened {
                code: "OPEN-0001".to_string(),
                user: "eve".to_string(),
                device: "phone".to_string(),
            }
        );
        let head = edge.last_request();
        assert!(
            head.starts_with("POST /user/pairing HTTP/1.1\r\n"),
            "{head}"
        );
        assert!(
            head.contains(&format!("X-Edge-Token: {SESSION}\r\n")),
            "{head}"
        );
        assert!(head.contains("X-Edge-Yard: alice/lab\r\n"), "{head}");
        // The session alone asks: no device's token rides with it.
        assert!(
            !head.to_ascii_lowercase().contains("authorization:"),
            "{head}"
        );
        assert_eq!((edge.proxied(), yard.requests()), (0, 0));
        assert!(yard.pairing_open());

        // A second request while it stands is told whose it is: the
        // member's own here, and the operator's when the operator opened
        // it. Neither replaces what stands.
        let Err(Error::Refused { code, message }) =
            open_pairing_hosted(&address, SESSION, "alice/lab", "tablet")
        else {
            panic!("a second pairing was opened");
        };
        assert_eq!(code, "pairing_open");
        assert_eq!(
            message,
            "a pairing is already open for eve, try again in a few minutes"
        );

        // Redeemed in the same session, the device calls as the member's
        // yard user from then on.
        let paired = pair_hosted(&address, &opened.code, SESSION, "alice/lab").unwrap();
        assert_eq!(
            (paired.user.as_str(), paired.device.as_str()),
            ("eve", "phone")
        );
        assert!(!yard.pairing_open());
        let me = edge
            .client_with_yard(&paired.token, SESSION, "alice/lab")
            .me()
            .unwrap();
        assert_eq!((me.user.as_str(), me.said_by.as_str()), ("eve", "phone"));

        // The same code in another account's session: refused at the edge
        // in its own words, spent, and no device is added. The yard hears
        // nothing of it.
        let again = open_pairing_hosted(&address, SESSION, "alice/lab", "laptop").unwrap();
        let (devices, proxied, asked) = (yard.devices(), edge.proxied(), yard.requests());
        let Err(Error::Refused { code, message }) =
            pair_hosted(&address, &again.code, OTHER, "alice/lab")
        else {
            panic!("another account redeemed the member's code");
        };
        assert_eq!(code, "no_yard");
        assert_eq!(
            message,
            "that pairing code was opened for another account; it is spent — open a new pairing"
        );
        assert_eq!(yard.devices(), devices);
        assert_eq!((edge.proxied(), yard.requests()), (proxied, asked));
        assert!(!yard.pairing_open());
        // Spent for the member too: the code is no one's now.
        let Err(Error::Refused { code, .. }) =
            pair_hosted(&address, &again.code, SESSION, "alice/lab")
        else {
            panic!("a spent code redeemed");
        };
        assert_eq!(code, "no_pairing");

        // A device's token never opens one, the member's own included: put
        // where the session goes it is no session the edge knows, and beside
        // the session in Authorization it is refused too. The yard hears
        // nothing either way, and no pairing is opened.
        let (proxied, asked) = (edge.proxied(), yard.requests());
        let Err(Error::Refused { code, .. }) =
            open_pairing_hosted(&address, &paired.token, "alice/lab", "watch")
        else {
            panic!("a device's token opened a pairing");
        };
        assert_eq!(code, "no_session");
        let body = r#"{"device": "watch"}"#;
        let request = format!(
            "POST /user/pairing HTTP/1.1\r\nHost: edge\r\nAuthorization: Bearer {}\r\nX-Edge-Token: {SESSION}\r\nX-Edge-Yard: alice/lab\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            paired.token,
            body.len()
        );
        let mut conn = TcpStream::connect(edge.address().strip_prefix("http://").unwrap()).unwrap();
        conn.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        conn.read_to_string(&mut answer).unwrap();
        assert!(
            answer.starts_with("HTTP/1.1 401 Unauthorized\r\n"),
            "{answer}"
        );
        assert!(answer.contains("X-Edge-Refusal: session\r\n"), "{answer}");
        assert_eq!((edge.proxied(), yard.requests()), (proxied, asked));
        assert!(!yard.pairing_open());

        // The operator's pairing stands: the member is told whose it is.
        yard.pair("ABCD-EFGH");
        let Err(Error::Refused { code, message }) =
            open_pairing_hosted(&address, SESSION, "alice/lab", "phone")
        else {
            panic!("a pairing was opened over the operator's");
        };
        assert_eq!(code, "pairing_open");
        assert!(message.contains("already open for jo"), "{message}");
        assert!(yard.pairing_open());

        // A session that is no member of the yard holds no such yard, and
        // one the edge does not know is told to sign in; neither opens a
        // pairing. With no session at all nothing is sent.
        let Err(Error::Refused { code, message }) =
            open_pairing_hosted(&address, OTHER, "alice/lab", "phone")
        else {
            panic!("a session with no membership opened a pairing");
        };
        assert_eq!(
            (code.as_str(), message.as_str()),
            ("no_yard", HOLDS_NO_YARD)
        );
        let Err(Error::Refused { code, message }) =
            open_pairing_hosted(&address, "kratos-unknown", "alice/lab", "phone")
        else {
            panic!("the edge let an unknown session in");
        };
        assert_eq!(code, "no_session");
        assert!(message.starts_with("Sign in first"), "{message}");
        let before = edge.last_request();
        let Err(Error::Refused { code, .. }) =
            open_pairing_hosted(&address, "", "alice/lab", "phone")
        else {
            panic!("a pairing was opened with no session");
        };
        assert_eq!(code, "no_session");
        assert_eq!(edge.last_request(), before);

        // An edge from before the call passes it on, and the yard has no
        // such path: 401 for its Bearer, 404 where it has no device. Neither
        // is read as the device or the session refused.
        let direct = Address::parse(yard.address()).unwrap();
        let Err(Error::Refused { code, message }) =
            open_pairing_hosted(&direct, SESSION, "alice/lab", "phone")
        else {
            panic!("the yard opened a pairing at a path it has not");
        };
        assert_eq!((code.as_str(), message.as_str()), ("no_door", NO_DOOR));
        for token in yard.devices() {
            yard.remove_device(&token);
        }
        let Err(Error::Refused { code, .. }) =
            open_pairing_hosted(&direct, SESSION, "alice/lab", "phone")
        else {
            panic!("a yard with no device opened a pairing");
        };
        assert_eq!(code, "no_door");
    }

    /// The pairing code of the tests below in every join it can take on a
    /// wire: as the yard writes it, as a person types it (a space) and whole,
    /// as the PAKE runs on it, each in capitals and in small letters. What
    /// crossed the edge is looked through for these and not for the code's
    /// halves: given four characters, a few hundred random ones of base64
    /// hold them about once in 10^4 runs of the suite, where given eight or
    /// more a message holds them about once in 10^12. No half of the code
    /// crosses a wire alone: it goes whole or not at all.
    const CODE_JOINS: [&str; 6] = [
        "K7QM-2XPD",
        "K7QM 2XPD",
        "K7QM2XPD",
        "k7qm-2xpd",
        "k7qm 2xpd",
        "k7qm2xpd",
    ];

    /// Whether `text` (a head, or the body of a pairing's request or answer
    /// as the edge read it) holds the code in any of its joins.
    fn holds_code(text: &str) -> bool {
        CODE_JOINS.into_iter().any(|join| text.contains(join))
    }

    /// The look for the code finds it in every join, and takes four letters
    /// of it for nothing: a message of random base64 holds those by chance,
    /// about once in 10^4 runs of the two tests below.
    #[test]
    fn the_code_is_found_whole_in_what_crossed_and_four_letters_of_it_are_not() {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
        // As long as a PAKE message (87 characters of base64url), holding
        // none of the code.
        let message = B64.encode(
            (0..65u8)
                .map(|i| i.wrapping_mul(37).wrapping_add(11))
                .collect::<Vec<_>>(),
        );
        let with = |piece: &str| {
            let (head, tail) = message.split_at(40);
            format!(r#"{{"msg":"{head}{piece}{tail}"}}"#)
        };
        assert!(!holds_code(&message), "{message}");
        for join in CODE_JOINS {
            assert!(join.len() >= 8, "{join:?}");
            assert!(holds_code(&with(join)), "{join:?}");
        }
        for half in ["K7QM", "2XPD", "k7qm", "2xpd"] {
            assert!(!holds_code(&with(half)), "{half:?}");
        }
    }

    /// A device pairs sealed through the edge and calls sealed, whether
    /// the pairing had the yard's key from its QR or a typed code ran the
    /// PAKE: the code and the token it buys cross readable nowhere, no call
    /// the edge carries can be opened by it, and the stream's events arrive
    /// past the edge's beats. The yard stands in its own listener here, with
    /// the stand-in edge in front of it.
    #[test]
    fn a_sealed_pairing_and_call_cross_the_edge_unread() {
        for typed in [false, true] {
            let yard = Yard::start_tcp();
            let yard_key = crate::e2e::parse_channel_public(&yard.channel_public()).unwrap();
            yard.pair("K7QM-2XPD");
            let edge = Router::start(&yard, SESSION);
            let address = Address::parse(edge.address()).unwrap();
            let device = crate::e2e::ChannelKey::generate().unwrap();

            // Either way the device ends with the token and the key it
            // pins the yard by: the QR's, or the one the run's sealed
            // answer carried, which must be the yard's own.
            let (paired, pinned) = match typed {
                false => (
                    pair_hosted_sealed(
                        &address,
                        "K7QM-2XPD",
                        SESSION,
                        "",
                        &device.private,
                        &yard_key,
                    )
                    .unwrap(),
                    yard_key,
                ),
                // As it is typed: small letters and a space.
                true => pair_hosted_pake(&address, "k7qm 2xpd", SESSION, "", &device).unwrap(),
            };
            assert_eq!(pinned, yard_key, "typed: {typed}");
            assert_eq!(
                yard.pinned_key(&paired.token).as_deref(),
                Some(crate::e2e::channel_public(&device.public).as_str())
            );
            assert_eq!(
                (paired.user.as_str(), paired.device.as_str()),
                ("jo", "laptop")
            );
            // Neither the code nor the token crossed at the edge: no head
            // that came to it holds either, nor a call's name, and no body
            // of a pairing it read holds either, nor a key of the device's
            // or the yard's.
            for head in edge
                .seen("POST /user/pair ")
                .into_iter()
                .chain(edge.seen("POST /user/e2e "))
            {
                assert!(!head.contains(&paired.token), "{head}");
                assert!(!holds_code(&head), "{head}");
            }
            let kept = edge.pairs();
            assert_eq!(kept.len(), if typed { 3 } else { 1 }, "typed: {typed}");
            for (asked, answered) in &kept {
                assert!(!holds_code(asked), "{asked}");
                assert!(!holds_code(answered), "{answered}");
                for secret in [
                    paired.token.as_str(),
                    &crate::e2e::channel_public(&device.public),
                    &crate::e2e::channel_public(&device.private),
                    &crate::e2e::channel_public(&yard_key),
                    "laptop",
                ] {
                    assert!(!asked.contains(secret), "{secret} in {asked}");
                    assert!(!answered.contains(secret), "{secret} in {answered}");
                }
            }

            let client = edge.client_sealed(&paired.token, SESSION, device.private, pinned);
            assert!(client.sealed());
            yard.answer("Head", r#"{"result": 12}"#);
            assert_eq!(client.head().unwrap(), 12);
            assert_eq!(client.me().unwrap().user, "jo");
            // The call was served at the yard, and the edge saw none of
            // it: no token on the wire, no method in a head.
            assert!(!yard.asked("Head").is_empty());
            for head in edge.seen("POST /user/e2e ") {
                assert!(!head.contains(&paired.token), "{head}");
                assert!(!head.contains("Head"), "{head}");
                assert!(!head.contains("Authorization"), "{head}");
            }

            // The stream, past a beat the edge writes on it.
            yard.emit(r#"{"seq": 1, "kind": "bead_claimed", "bead": "b-1"}"#);
            let mut events = client.events(0, QUIET).unwrap();
            let event = events.next().unwrap().unwrap();
            assert_eq!(event.seq, 1);
            assert!(edge.beated() >= 1);

            // So does a session's screen, down the same kind of stream: a
            // frame larger than one record's plaintext, a beat, and the
            // yard's last word. The edge sees no session's name.
            let whole = "x".repeat(70_000);
            yard.screen(&[
                crate::fake::screen_frame(0, Some((400, 120)), &whole),
                r#"{"at": 5000}"#.to_string(),
            ]);
            let mut lines = client.screen_stream("signal box").unwrap();
            let first = lines.next().unwrap().unwrap();
            assert_eq!((first.cols, first.rows, first.full), (400, 120, true));
            assert_eq!(first.frame().unwrap(), whole.as_bytes());
            let beat = lines.next().unwrap().unwrap();
            assert_eq!((beat.at, beat.frame()), (Some(5000), None));
            yard.screen_says(r#"{"ended": "the pane closed"}"#);
            let last = lines.next().unwrap().unwrap();
            assert_eq!(last.ended.as_deref(), Some("the pane closed"));
            assert_eq!(yard.screens_asked(), ["signal box"]);
            for head in edge.seen("POST /user/e2e ") {
                assert!(!head.contains("signal"), "{head}");
            }
            // The yard's refusal comes back sealed, and is no stream.
            yard.refuse_screen(409, "too many screens are watched\n");
            assert!(client.screen_stream("signal box").is_err());
        }
    }

    /// A typed code's run, held at every step. A code that is no code sends
    /// nothing; a wrong one is a counted try, the fifth ending the pairing,
    /// and the device sends nothing that holds its key; and an edge that
    /// rewrites any field of the run, in either direction, ends it in a
    /// refusal at the first message that does not hold, with nothing sent
    /// past it.
    #[test]
    fn a_typed_codes_run_is_held_at_every_step() {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
        let code = "K7QM-2XPD";
        let refused_as = |result: Result<(Paired, [u8; 32])>| match result {
            Err(Error::Refused { code, .. }) => code,
            Err(Error::Protocol(why)) => format!("protocol: {why}"),
            Err(other) => panic!("{other:?}"),
            Ok(_) => "paired".to_string(),
        };

        // A code that is no code is refused before anything is sent.
        let yard = Yard::start_tcp();
        yard.channel_public();
        yard.pair(code);
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();
        let device = crate::e2e::ChannelKey::generate().unwrap();
        assert_eq!(
            refused_as(pair_hosted_pake(&address, "nope", SESSION, "", &device)),
            "no_code"
        );
        assert_eq!(edge.proxied(), 0, "something was sent for no code");

        {
            // A yard without a channel key refuses the first step. It sends
            // nothing plain after it, and the code remains available for an
            // updated yard or its QR.
            let yard = Yard::start_tcp();
            yard.pair(code);
            let edge = Router::start(&yard, SESSION);
            let address = Address::parse(edge.address()).unwrap();
            let device = crate::e2e::ChannelKey::generate().unwrap();
            let Err(Error::Refused {
                code: refusal,
                message,
            }) = pair_hosted_pake(&address, code, SESSION, "", &device)
            else {
                panic!("a yard with no channel key took a typed code");
            };
            assert_eq!(refusal, "no_pake");
            assert!(message.contains("the code is still good"), "{message}");
            let kept = edge.pairs();
            assert_eq!(kept.len(), 1);
            // `"code"` with its quotes is a plain redemption's field: four
            // letters stand in random base64, a quote does not.
            assert!(
                !holds_code(&kept[0].0) && !kept[0].0.contains("\"code\""),
                "{}",
                kept[0].0
            );
            assert_eq!(edge.seen("POST /user/pair ").len(), 1);
            assert!(yard.pairing_open());
            assert_eq!(yard.devices(), vec![TOKEN.to_string()]);
        }

        // A wrong code is one try each, and the fifth ends the pairing. The
        // device's key is sent in no run of them: the yard's confirmation
        // is never given, so the run goes no further than the confirm.
        for tries in 1..=5 {
            assert_eq!(
                refused_as(pair_hosted_pake(
                    &address,
                    "K7QM-2XPE",
                    SESSION,
                    "",
                    &device
                )),
                "wrong_code"
            );
            assert_eq!(yard.pairing_open(), tries < 5, "after {tries} wrong codes");
        }
        assert_eq!(edge.pairs().len(), 5 * 2);
        assert_eq!(yard.devices(), vec![TOKEN.to_string()]);

        // An edge that turns one field of the run. `other` is a point of
        // the suite that is no message of this run; `zeros` a confirmation
        // of no run.
        let other = B64.encode(pake::start(code).unwrap().0);
        let zeros = B64.encode([0u8; 32]);
        let flipped = B64.encode([1u8; 65]);
        let off_curve = B64.encode([&[4u8][..], &[1u8; 64][..]].concat());
        // Each row: whether the edge turns an answer, the step it turns,
        // the field and what it is made, how the run ends (a part of its
        // words), how many requests reached the yard, and how many devices
        // stand there after it (the one it started with, and one for a run
        // that was redeemed).
        for (answer, step, field, to, ends, pairs, devices) in [
            // The yard's second message is another run's, or no point:
            // the device's confirmation is of a transcript the yard never
            // held, and counted; or the device refuses what it was sent.
            (true, "exchange", "msg", &other, "wrong_code", 2, 1),
            (
                true,
                "exchange",
                "msg",
                &flipped,
                "no uncompressed point",
                1,
                1,
            ),
            (
                true,
                "exchange",
                "msg",
                &off_curve,
                "invalid point encoding",
                1,
                1,
            ),
            // The device's first message is another's: the yard answers
            // a transcript the device was never in.
            (false, "start", "msg", &other, "wrong_code", 2, 1),
            // The device's confirmation is of no run.
            (false, "confirm", "confirm", &zeros, "wrong_code", 2, 1),
            // The yard's confirmation is of no run: the device refuses it,
            // and sends nothing that holds its key.
            (true, "confirmed", "confirm", &zeros, "unconfirmed", 2, 1),
            // A run that is no run of the yard's.
            (false, "confirm", "session", &zeros, "pake_over", 2, 1),
            (false, "finish", "session", &zeros, "pake_over", 3, 1),
            // The sealed key turned: the yard cannot open it, and the
            // pairing is not spent.
            (false, "finish", "key", &zeros, "pake_over", 3, 1),
            // The sealed answer turned: the yard did redeem, so a device
            // stands there whose token this app never had.
            (true, "done", "answer", &zeros, "does not open", 3, 2),
        ] {
            let yard = Yard::start_tcp();
            yard.channel_public();
            yard.pair(code);
            let edge = Router::start(&yard, SESSION);
            let (name, to) = (field.to_string(), to.clone());
            edge.rewrite_pairing(move |is_answer, json| {
                if is_answer == answer && json["pake"]["step"] == step {
                    json["pake"][name.as_str()] = to.clone().into();
                }
            });
            let address = Address::parse(edge.address()).unwrap();
            let device = crate::e2e::ChannelKey::generate().unwrap();
            let got = refused_as(pair_hosted_pake(&address, code, SESSION, "", &device));
            assert!(
                got.contains(ends),
                "{field} of the {} {step}: {got}",
                if answer { "answer to" } else { "request for" }
            );
            assert_eq!(edge.pairs().len(), pairs, "{field} of {step}");
            assert_eq!(yard.devices().len(), devices, "{field} of {step}");
        }
    }

    #[test]
    fn a_bounded_answer_read_stops_one_byte_past_its_limit() {
        let mut body = io::Cursor::new(b"0123456789".to_vec());
        assert!(matches!(
            read_bounded(&mut body, 4),
            Err(BodyReadError::TooLong)
        ));
        assert_eq!(body.position(), 5);

        let mut body = io::Cursor::new(b"small".to_vec());
        assert!(matches!(
            read_bounded(&mut body, 5),
            Ok(bytes) if bytes == b"small"
        ));
    }

    /// A handshake to a yard whose key the app has pinned, broken —
    /// the pinned key is another yard's — ends in the refusal words,
    /// and no plain call is sent after it: the yard hears no call at
    /// all, sealed or plain.
    #[test]
    fn a_broken_handshake_refuses_and_no_plain_call_is_sent() {
        let yard = Yard::start_tcp();
        let yard_key = crate::e2e::parse_channel_public(&yard.channel_public()).unwrap();
        yard.pair("K7QM-2XPD");
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();
        let device = crate::e2e::ChannelKey::generate().unwrap();
        let paired = pair_hosted_sealed(
            &address,
            "K7QM-2XPD",
            SESSION,
            "",
            &device.private,
            &yard_key,
        )
        .unwrap();

        // The same device and token, pinned to another yard's key.
        let other = crate::e2e::ChannelKey::generate().unwrap();
        let wrong = edge.client_sealed(&paired.token, SESSION, device.private, other.public);
        yard.answer("Head", r#"{"result": 12}"#);
        let asked = yard.asked("Head").len();
        let Err(Error::Refused { code, message }) = wrong.head() else {
            panic!("a handshake to the wrong key was answered");
        };
        assert_eq!(code, "sealed");
        assert_eq!(
            message,
            "The yard could not be reached sealed; update or pair again."
        );
        assert_eq!(yard.asked("Head").len(), asked, "a call reached the yard");
    }

    /// A device the yard removes is let go sealed too: its next call
    /// is refused as one no longer let in, its session discarded, and
    /// the pairing's fresh code is wanted — the same end as a plain
    /// device's, by the yard's bare refusal of the new handshake. A
    /// session the yard forgot (it restarted) is no such thing: the
    /// call is answered on one new handshake.
    #[test]
    fn a_removed_sealed_device_is_no_longer_let_in() {
        let yard = Yard::start_tcp();
        let yard_key = crate::e2e::parse_channel_public(&yard.channel_public()).unwrap();
        yard.pair("K7QM-2XPD");
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();
        let device = crate::e2e::ChannelKey::generate().unwrap();
        let paired = pair_hosted_sealed(
            &address,
            "K7QM-2XPD",
            SESSION,
            "",
            &device.private,
            &yard_key,
        )
        .unwrap();
        let client = edge.client_sealed(&paired.token, SESSION, device.private, yard_key);
        yard.answer("Head", r#"{"result": 12}"#);
        assert_eq!(client.head().unwrap(), 12);
        assert_eq!(yard.handshakes(), 1);

        yard.forget_sessions();
        assert_eq!(client.head().unwrap(), 12);
        assert_eq!(yard.handshakes(), 2);
        assert_eq!(
            yard.asked("Head").len(),
            2,
            "the refused call was not served"
        );

        // A write is not sent again on the new session: the bare 401
        // is not sealed, and the edge could say it of a write the yard
        // served. It fails as a gateway's 401, and the next call founds
        // a new session.
        yard.answer("Mail", r#"{"result": null}"#);
        yard.forget_sessions();
        assert!(matches!(
            client.mail("jo", "hello", "mckean", &[], ""),
            Err(Error::Gateway)
        ));
        assert!(yard.asked("Mail").is_empty(), "the write was sent once");
        assert_eq!(client.head().unwrap(), 12);
        assert_eq!(yard.handshakes(), 3);

        yard.remove_device(&paired.token);
        assert!(matches!(client.head(), Err(Error::NotLetIn)));
        // And again: the session was discarded, so the handshake
        // itself is refused the same way, not a stale session's call.
        assert!(matches!(client.head(), Err(Error::NotLetIn)));
    }

    /// Calls through the edge read no ready yard as the yard not ready:
    /// a call, who this device is, an image and the stream alike, and
    /// the yard hears none of them. Past a ready yard a 403 of any other
    /// shape keeps today's arms.
    #[test]
    fn calls_through_the_edge_read_no_ready_yard() {
        let yard = Yard::start_tcp();
        yard.answer("Head", r#"{"result": 12}"#);
        let edge = Router::start(&yard, SESSION);
        edge.no_yard("the yard is building");
        let client = edge.client_with(TOKEN, SESSION);

        let not_ready = |err: Error| {
            let Error::Refused { code, message } = err else {
                panic!("{err:?}");
            };
            assert_eq!(code, "no_yard");
            assert_eq!(message, "the yard is building");
        };
        not_ready(client.head().unwrap_err());
        not_ready(client.me().unwrap_err());
        not_ready(client.blob(HASH).unwrap_err());
        let Err(err) = client.events(0, QUIET) else {
            panic!("no yard opened a stream");
        };
        not_ready(err);
        assert_eq!(edge.proxied(), 0);
        assert_eq!(yard.requests(), 0);
        // Each of the four left its line, in the order they were made: the
        // edge's own refusal, with the status it came with and no id, as
        // the edge of this test echoes none.
        let refused = |method: &str, path: &str, wait: &str| {
            format!(
                "call failed: request=none method={method} path={path} outcome=refused status=403 timeout={wait}"
            )
        };
        assert_eq!(
            take_said(),
            [
                refused("POST", "/call/Head", "30s"),
                refused("GET", "/me", "30s"),
                refused("GET", &format!("/blobs/{HASH}"), "30s"),
                refused("GET", "/events?after=0", "60s"),
            ]
        );

        // Past a ready yard, a 403 of any other shape keeps today's
        // arms: the yard's own refusal reads as its own, and a bare one
        // as its status.
        let edge = Router::start(&yard, SESSION);
        let client = edge.client_with(TOKEN, SESSION);
        yard.answer_status(
            "Head",
            403,
            r#"{"error": {"code": "no_such", "message": "the yard says no"}}"#,
        );
        let err = client.head().unwrap_err();
        assert!(
            matches!(err, Error::Refused { ref code, .. } if code == "no_such"),
            "{err:?}"
        );
        yard.answer_status("Head", 403, "{}");
        let err = client.head().unwrap_err();
        assert!(matches!(err, Error::Protocol(_)), "{err:?}");
    }

    /// Calls through the edge read away, no answer and busy in the edge's
    /// words: a 503 with away, a 504, and a 429 with busy, each with the
    /// edge's string-error body, never as what footplate cannot read. The
    /// yard hears none of them. Past a ready yard a 503 of the yard's own
    /// shape keeps today's arms: replacing is the yard's, and a bare one
    /// its status.
    #[test]
    fn calls_through_the_edge_read_away_no_answer_and_busy() {
        let yard = Yard::start_tcp();
        yard.answer("Head", r#"{"result": 12}"#);
        let refused = |method: &str, path: &str, status: u16, wait: &str| {
            format!(
                "call failed: request=none method={method} path={path} outcome=refused status={status} timeout={wait}"
            )
        };
        for (set, code, message, status) in [
            ("away", "away", "the yard is away", 503),
            (
                "no_answer",
                "no_answer",
                "the yard gave no answer in time",
                504,
            ),
            (
                "busy",
                "busy",
                "the yard's link holds too many open calls and streams",
                429,
            ),
        ] {
            let edge = Router::start(&yard, SESSION);
            match set {
                "away" => edge.away(message),
                "no_answer" => edge.no_answer(message),
                _ => edge.busy(message),
            }
            let client = edge.client_with(TOKEN, SESSION);
            let Err(Error::Refused {
                code: got,
                message: said,
            }) = client.head()
            else {
                panic!("{set}: an away edge answered");
            };
            assert_eq!(got, code, "{set}");
            assert_eq!(said, message, "{set}");
            assert!(!said.contains("cannot read"), "{set}: {said}");
            assert_eq!(edge.proxied(), 0, "{set}");
            assert_eq!(
                take_said(),
                [refused("POST", "/call/Head", status, "30s")],
                "{set}"
            );
            // An image is refused in the same words, as what passes.
            let err = client.blob(HASH).unwrap_err();
            assert!(err.passes(), "{set}: {err:?}");
            assert_eq!(err.to_string(), message, "{set}");
            assert_eq!(
                take_said(),
                [refused("GET", &format!("/blobs/{HASH}"), status, "30s")],
                "{set}"
            );
        }
        assert_eq!(yard.requests(), 0);

        // Past a ready yard, the yard's own 503 keeps today's arms: its
        // refusal reads as its own, and a bare one as its status. The
        // edge's header alone, without its body, is none of the edge's.
        let edge = Router::start(&yard, SESSION);
        let client = edge.client_with(TOKEN, SESSION);
        yard.answer_status(
            "Head",
            503,
            r#"{"error": {"code": "no_such", "message": "the yard says no"}}"#,
        );
        let err = client.head().unwrap_err();
        assert!(
            matches!(err, Error::Refused { ref code, .. } if code == "no_such"),
            "{err:?}"
        );
        yard.answer_status("Head", 503, "{}");
        let err = client.head().unwrap_err();
        assert!(matches!(err, Error::Protocol(_)), "{err:?}");
        let _ = take_said();
    }

    /// The edge's noYard is told by its status and its body's key: a 403
    /// of `{"error": "<sentence>"}`, with one leading "edge: " stripped.
    /// Anything else is none, and the caller's own arms run.
    #[test]
    fn no_yard_reads_only_the_edge_s_403() {
        let some = |status: u16, body: &str| match no_yard(status, body.as_bytes()) {
            Some(Error::Refused { code, message }) => (code, message),
            answer => panic!("{answer:?}"),
        };
        for (body, message) in [
            (
                r#"{"error":"edge: the yard is building"}"#,
                "the yard is building",
            ),
            (
                "{\"error\":\"edge: the yard is building\"}\n",
                "the yard is building",
            ),
            (
                r#"{"error":"the yard is building"}"#,
                "the yard is building",
            ),
        ] {
            let (code, sentence) = some(403, body);
            assert_eq!(code, "no_yard", "{body}");
            assert_eq!(sentence, message, "{body}");
        }
        // Anything else is none: the yard's own refusal, an error of the
        // call's own shape, no JSON at all, and any other status.
        for body in [
            r#"{"refused":"wrong_code"}"#,
            r#"{"error":"edge: the yard is building","refused":"wrong_code"}"#,
            r#"{"error":"edge: the yard is building","extra":true}"#,
            r#"{"error":{"code":"no_such","message":"the yard says no"}}"#,
            "{}",
            "Forbidden",
            "",
        ] {
            assert!(no_yard(403, body.as_bytes()).is_none(), "{body}");
        }
        assert!(no_yard(200, r#"{"error":"edge: the yard is building"}"#.as_bytes()).is_none());
    }

    /// A yard of another account is `owner/yard`, and an own yard spelled
    /// with its handle is kept as its bare name.
    #[test]
    fn a_member_yard_is_owner_slash_yard_and_an_own_one_is_kept_bare() {
        assert_eq!(member_yard("alice/lab"), Some(("alice", "lab")));
        assert_eq!(member_yard(" alice/lab "), Some(("alice", "lab")));
        for named in [
            "",
            "airy",
            "jo/",
            "/lab",
            "a/b/c",
            "alice /lab",
            "alice/ lab",
            "alice/lab ",
            " Jo/lab",
        ] {
            let read = member_yard(named);
            match named.trim() {
                "alice/lab" | "Jo/lab" => assert!(read.is_some(), "{named}"),
                _ => assert_eq!(read, None, "{named}"),
            }
        }
        assert_eq!(kept_edge_yard("alice/lab", "jo"), "alice/lab");
        assert_eq!(kept_edge_yard("jo/lab", "jo"), "lab");
        assert_eq!(kept_edge_yard(" jo/lab ", " jo "), "lab");
        assert_eq!(kept_edge_yard("airy", "jo"), "airy");
        assert_eq!(kept_edge_yard("", "jo"), "");
        assert_eq!(kept_edge_yard("alice/lab", ""), "alice/lab");
        assert_eq!(HOLDS_NO_YARD, "the account holds no yard of that name");
    }

    /// The edge's refuseCall is told by its status with its header and its
    /// body's key: a 503 with away, a 504, and a 429 with busy, each of
    /// `{"error": "<sentence>"}`, with one leading "edge: " stripped.
    /// Anything else is none, and the caller's own arms run.
    #[test]
    fn edge_call_refusal_reads_only_the_edge_s_503_504_and_429() {
        let some = |status: u16, refusal: Option<&str>, body: &str| match edge_call_refusal(
            status,
            refusal,
            body.as_bytes(),
        ) {
            Some(Error::Refused { code, message }) => (code, message),
            answer => panic!("{status} {refusal:?} {body}: {answer:?}"),
        };
        for (status, refusal, body, code, message) in [
            (
                503,
                Some("away"),
                r#"{"error":"edge: the yard is away"}"#,
                "away",
                "the yard is away",
            ),
            (
                503,
                Some("Away"),
                "{\"error\":\"edge: the yard is away\"}\n",
                "away",
                "the yard is away",
            ),
            (
                503,
                Some("away"),
                r#"{"error":"the yard is away"}"#,
                "away",
                "the yard is away",
            ),
            (
                504,
                None,
                r#"{"error":"edge: the yard gave no answer in time"}"#,
                "no_answer",
                "the yard gave no answer in time",
            ),
            (
                504,
                None,
                "{\"error\":\"edge: the yard gave no answer in time\"}\n",
                "no_answer",
                "the yard gave no answer in time",
            ),
            (
                429,
                Some("busy"),
                r#"{"error":"edge: the yard's link holds too many open calls and streams"}"#,
                "busy",
                "the yard's link holds too many open calls and streams",
            ),
            (
                429,
                Some("BUSY"),
                "{\"error\":\"edge: the yard's link holds too many open calls and streams\"}\n",
                "busy",
                "the yard's link holds too many open calls and streams",
            ),
        ] {
            let (got, said) = some(status, refusal, body);
            assert_eq!(got, code, "{body}");
            assert_eq!(said, message, "{body}");
        }
        for (status, refusal, body) in [
            (503, None, r#"{"error":"edge: the yard is away"}"#),
            (503, Some("busy"), r#"{"error":"edge: the yard is away"}"#),
            (
                503,
                Some("away"),
                r#"{"error": {"code": "x", "message": "y"}}"#,
            ),
            (503, Some("away"), "{}"),
            (503, Some("away"), "Service Unavailable"),
            (504, None, r#"{"error": {"code": "x", "message": "y"}}"#),
            (504, None, "{}"),
            (504, None, "Gateway Timeout"),
            (429, None, r#"{"error":"edge: busy"}"#),
            (429, Some("away"), r#"{"error":"edge: busy"}"#),
            (
                429,
                Some("busy"),
                r#"{"error": {"code": "x", "message": "y"}}"#,
            ),
            (429, Some("busy"), "{}"),
            (200, Some("away"), r#"{"error":"edge: the yard is away"}"#),
            (403, None, r#"{"error":"edge: the yard is away"}"#),
        ] {
            assert!(
                edge_call_refusal(status, refusal, body.as_bytes()).is_none(),
                "{status} {refusal:?} {body}"
            );
        }
    }

    /// The edge's 413 for a call past 1 MiB is told by its status and its
    /// body's key, with one leading "edge: " stripped, as the edge's other
    /// refusals are. The yard's own 413 is plain text, and any other body or
    /// status is none: the caller's own arms run.
    #[test]
    fn edge_too_large_reads_only_the_edge_s_413() {
        for body in [
            r#"{"error":"edge: the call is larger than 1 MiB"}"#,
            "{\"error\":\"edge: the call is larger than 1 MiB\"}\n",
            r#"{"error":"the call is larger than 1 MiB"}"#,
        ] {
            let Some(err) = edge_too_large(413, body.as_bytes()) else {
                panic!("{body}");
            };
            assert!(err.too_large(), "{err:?}");
            assert_eq!(err.to_string(), "the call is larger than 1 MiB", "{body}");
        }
        for (status, body) in [
            (413, "Request Entity Too Large\n"),
            (413, r#"{"error": {"code": "x", "message": "y"}}"#),
            (413, "{}"),
            (400, r#"{"error":"edge: the call is larger than 1 MiB"}"#),
            (503, r#"{"error":"edge: the call is larger than 1 MiB"}"#),
            (200, r#"{"error":"edge: the call is larger than 1 MiB"}"#),
        ] {
            assert!(
                edge_too_large(status, body.as_bytes()).is_none(),
                "{status} {body}"
            );
        }
        // No other refusal is one for its size.
        assert!(!refused("away", "the yard is away").too_large());
        assert!(!Error::Protocol("PutBlob: status 413".into()).too_large());
    }

    /// What is worth asking again by itself: no answer, a late one, and the
    /// words of the edge or a gateway. Never what the yard said, nor what a
    /// person must right.
    #[test]
    fn what_passes_is_no_answer_and_no_word_of_the_yard() {
        let slow = |idempotent, sent| Error::Slow { idempotent, sent };
        for (err, passes) in [
            (Error::Down(io::ErrorKind::ConnectionRefused.into()), true),
            (slow(true, true), true),
            (slow(false, false), true),
            (Error::Silent, true),
            (Error::Gateway, true),
            (refused("away", "the yard is away"), true),
            (refused("no_answer", "the yard gave no answer"), true),
            (refused("busy", "the link is full"), true),
            (refused("no_yard", "the yard is building"), false),
            (refused(TOO_LARGE, "the call is too large"), false),
            (refused(NOT_FOUND, "no such image"), false),
            (refused("error", "no"), false),
            (Error::Protocol("status 500".into()), false),
            (Error::NotLetIn, false),
            (Error::NotSignedIn, false),
            (Error::NoDevice, false),
        ] {
            assert_eq!(err.passes(), passes, "{err:?}");
        }
    }

    #[test]
    fn signing_in_at_the_edge_answers_a_session_and_the_account() {
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();

        // One flow, then the password method: the session and the account
        // it signed in as. The flow's own action names another flow, and
        // is not followed: the submit answers the flow that was opened,
        // at the typed origin.
        let signed = sign_in(&address, KRATOS_EMAIL, KRATOS_PASSWORD).unwrap();
        assert!(is_token(&signed.session));
        assert_ne!(signed.session, SESSION);
        assert_eq!(signed.account, KRATOS_EMAIL);
        assert_eq!(signed.handle, KRATOS_HANDLE);
        // The log has no line of it, and a debug line no session.
        assert_eq!(take_said(), Vec::<String>::new());
        assert!(!format!("{signed:?}").contains(&signed.session));
        let submit = edge.last_request();
        assert!(
            submit.starts_with("POST /kratos/self-service/login?flow=test-flow-id HTTP/1.1\r\n"),
            "{submit}"
        );
        assert!(!submit.contains("another-flow"), "{submit}");
        // The minted session is the edge's from then on: every call with
        // it reaches the yard, and it opens no pairing's road by itself.
        assert_eq!(
            edge.client_with(TOKEN, &signed.session).me().unwrap().user,
            "jo"
        );
        assert!(!yard.pairing_open());
        assert!(yard.requests() > 0);
    }

    /// An edge from before the code answers the JSON with a page, and gets
    /// its form, posted once: its answer is the status, and one that is lost
    /// says that it went out and not whose it was.
    #[test]
    fn a_sign_up_is_posted_once_and_no_error_names_who() {
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();
        let ask = || sign_up_start(&address, "joe-2", "jo+yard@example.net", None);

        let hour = Duration::from_secs(60 * 60);
        for (status, says) in [
            (200, SignUpStart::Link),
            (400, SignUpStart::Shape),
            (409, SignUpStart::Taken),
            (429, SignUpStart::TooMany(Some(hour))),
            (503, SignUpStart::Unfinished),
        ] {
            edge.answer_sign_ups(Some(status));
            assert_eq!(ask().unwrap(), says);
        }
        // The JSON came first each time, and nothing of the kind after.
        assert_eq!(edge.code_posts().len(), 5);
        assert_eq!(
            edge.sign_ups(),
            ["handle=joe-2&email=jo%2Byard%40example.net"; 5]
        );
        let head = edge.last_request();
        assert!(head.starts_with("POST /signup HTTP/1.1\r\n"), "{head}");
        assert!(
            head.contains("\r\nContent-Type: application/x-www-form-urlencoded\r\n"),
            "{head}"
        );
        assert!(!head.to_lowercase().contains("token"), "{head}");

        // The edge hangs up on it, or takes longer than is waited: it went
        // out, and is not asked again.
        edge.answer_sign_ups(None);
        let hung_up = ask().unwrap_err();
        assert_eq!(edge.sign_ups().len(), 6);
        let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let waits = Address::parse(&format!("http://{}", quiet.local_addr().unwrap())).unwrap();
        let limit = Duration::from_millis(50);
        let slow = sign_up(&waits, "joe-2", "jo+yard@example.net", limit).unwrap_err();
        quiet.set_nonblocking(true).unwrap();
        assert!(quiet.accept().is_ok() && quiet.accept().is_err());
        for err in [&hung_up, &slow] {
            assert!(matches!(err, Error::Slow { sent: true, .. }), "{err:?}");
        }
        edge.stop();
        let gone = ask().unwrap_err();
        assert!(matches!(gone, Error::Down(_)), "{gone:?}");
        for err in [hung_up, slow, gone] {
            let words = format!("{err} {err:?}");
            assert!(
                !words.contains("joe") && !words.contains("yard@"),
                "{words}"
            );
        }
        assert_eq!(take_said(), Vec::<String>::new());
    }

    /// Each row of the edge's two tables is an answer of its own, posted as
    /// JSON and once, with the wait of a 429 and the words of a 422. An
    /// answer that is lost says that the call went out, and no error, debug
    /// line or log line has a word of what was typed or of the sign-up's name.
    #[test]
    fn a_sign_up_by_code_tells_the_edge_s_answers_apart() {
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();
        let start = |last| sign_up_start(&address, "joe-2", "jo+yard@example.net", last);
        let end = || sign_up_end(&address, "flow.account", "012345", "pass-words");
        let wait = |secs| Some(Duration::from_secs(secs));
        let word = |word: &str| json!({ "error": word });

        let code = SignUpStart::Code {
            signup: "flow.account".to_string(),
            minutes: 60,
        };
        assert!(!format!("{code:?}").contains("flow.account"));
        let begun = json!({"signup": "flow.account", "minutes": 60});
        for (status, retry, body, says) in [
            (200, None, begun, code),
            (400, None, word("shape"), SignUpStart::Shape),
            (409, None, word("handle-taken"), SignUpStart::Taken),
            (
                429,
                Some("90"),
                word("too-many"),
                SignUpStart::TooMany(wait(90)),
            ),
            (429, None, word("too-many"), SignUpStart::TooMany(None)),
            (
                429,
                Some("soon"),
                word("too-many"),
                SignUpStart::TooMany(None),
            ),
            (503, None, word("unfinished"), SignUpStart::Unfinished),
        ] {
            edge.answer_code("/signup", Some((status, retry, body)));
            assert_eq!(start(None).unwrap(), says);
        }
        start(Some("older.name")).unwrap();
        let refused = json!({"error": "password", "why": "It is in a breach.\nMore."});
        let why = SignUpEnd::Password("It is in a breach.".to_string());
        for (status, retry, body, says) in [
            (200, None, json!({"status": "made"}), SignUpEnd::Made),
            (400, None, word("shape"), SignUpEnd::Shape),
            (403, None, word("wrong-code"), SignUpEnd::WrongCode),
            (410, None, word("ended"), SignUpEnd::Ended),
            (422, None, refused, why),
            (
                429,
                Some("7200"),
                word("too-many"),
                SignUpEnd::TooMany(wait(7200)),
            ),
            (429, None, word("too-many"), SignUpEnd::TooMany(None)),
            (503, None, word("unfinished"), SignUpEnd::Unfinished),
        ] {
            edge.answer_code("/signup/code", Some((status, retry, body)));
            assert_eq!(end().unwrap(), says);
        }
        let head = edge.last_request();
        assert!(head.starts_with("POST /signup/code HTTP/1.1\r\n"), "{head}");
        assert!(
            head.contains("\r\nContent-Type: application/json\r\n"),
            "{head}"
        );
        assert!(!head.to_lowercase().contains("token"), "{head}");
        let posts = edge.code_posts();
        assert_eq!(posts.len(), 16);
        let asked = json!({"handle": "joe-2", "email": "jo+yard@example.net"});
        assert_eq!(posts[0], ("/signup".to_string(), asked.clone()));
        let mut again = asked;
        again["signup"] = json!("older.name");
        assert_eq!(posts[7].1, again);
        let ended = json!({"signup": "flow.account", "code": "012345", "password": "pass-words"});
        assert_eq!(posts[8], ("/signup/code".to_string(), ended));

        // What the edge does not say is no row of its: a page of something
        // else's in front of it, or a 200 that cannot be read.
        edge.answer_code("/signup/code", Some((403, None, Value::Null)));
        let mut errors = vec![end().unwrap_err()];
        assert!(matches!(errors[0], Error::Protocol(_)), "{errors:?}");
        // Lost: hung up on, answered past reading, or longer than is waited.
        let mut lost = Vec::new();
        for answer in [None, Some((200, None, json!({})))] {
            edge.answer_code("/signup", answer.clone());
            edge.answer_code("/signup/code", answer);
            lost.extend([start(None).unwrap_err(), end().unwrap_err()]);
        }
        assert_eq!(edge.code_posts().len(), 21);
        let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let waits = Address::parse(&format!("http://{}", quiet.local_addr().unwrap())).unwrap();
        let limit = Duration::from_millis(50);
        lost.extend([
            sign_up_start_with(&waits, "joe-2", "jo+yard@example.net", None, limit).unwrap_err(),
            sign_up_end_with(&waits, "flow.account", "012345", "pass-words", limit).unwrap_err(),
        ]);
        quiet.set_nonblocking(true).unwrap();
        assert!(quiet.accept().is_ok() && quiet.accept().is_ok() && quiet.accept().is_err());
        for err in &lost {
            assert!(matches!(err, Error::Slow { sent: true, .. }), "{err:?}");
        }
        // No form follows an edge that has the call.
        assert!(edge.sign_ups().is_empty());
        edge.stop();
        errors.extend([start(None).unwrap_err(), end().unwrap_err()]);
        assert!(matches!(errors[2], Error::Down(_)), "{errors:?}");
        errors.extend(lost);
        for err in errors {
            let words = format!("{err} {err:?}");
            for typed in ["joe", "yard@", "012345", "pass-words", "flow.account"] {
                assert!(!words.contains(typed), "{words}");
            }
        }
        assert_eq!(take_said(), Vec::<String>::new());
    }

    #[test]
    fn a_wrong_password_fails_the_sign_in_and_names_it() {
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();

        let Err(Error::Refused { code, message }) =
            sign_in(&address, KRATOS_EMAIL, "not-the-password")
        else {
            panic!("a wrong password signed in");
        };
        assert_eq!(code, "bad_sign_in");
        assert!(message.starts_with("The sign-in failed: "), "{message}");
        assert!(
            message.contains("provided credentials are invalid"),
            "{message}"
        );
        assert!(
            message.ends_with("Check the email and password, and sign in again."),
            "{message}"
        );
        // The password is in no error and in no line of the log, and the
        // refusal reached no yard.
        assert!(!message.contains("not-the-password"), "{message}");
        assert_eq!(take_said(), Vec::<String>::new());
        assert_eq!(edge.proxied(), 0);
        assert_eq!(yard.requests(), 0);
    }

    #[test]
    fn a_forgotten_flow_is_opened_once_more_then_said() {
        let yard = Yard::start_tcp();
        let edge = Router::start(&yard, SESSION);
        let address = Address::parse(edge.address()).unwrap();

        // Forgotten once: opened again, and the sign-in stands.
        edge.expire_logins(1);
        let signed = sign_in(&address, KRATOS_EMAIL, KRATOS_PASSWORD).unwrap();
        assert_eq!(signed.account, KRATOS_EMAIL);
        assert_eq!(
            edge.client_with(TOKEN, &signed.session).me().unwrap().user,
            "jo"
        );

        // Forgotten twice: said, not tried a third time, and the code for
        // it never leaves the client.
        edge.expire_logins(2);
        let Err(Error::Refused { code, message }) =
            sign_in(&address, KRATOS_EMAIL, KRATOS_PASSWORD)
        else {
            panic!("an expired sign-in stood");
        };
        assert_eq!(code, "bad_sign_in");
        assert_eq!(
            message,
            "The sign-in expired before it was sent. Sign in again."
        );
        assert_ne!(code, "expired_flow");
    }

    #[test]
    fn where_no_sign_in_answers_that_is_said() {
        let yard = Yard::start_tcp();
        let address = Address::parse(yard.address()).unwrap();

        // A yard with no edge has no such path: the sign-in names itself.
        let Err(Error::Refused { code, message }) =
            sign_in(&address, KRATOS_EMAIL, KRATOS_PASSWORD)
        else {
            panic!("no edge signed in");
        };
        assert_eq!(code, "no_sign_in");
        assert!(
            message.starts_with(&format!("No sign-in answers at {address}")),
            "{message}"
        );
        assert!(
            message.ends_with("Check the origin, and sign in again."),
            "{message}"
        );

        // And where nothing listens, the sign-in names itself too.
        yard.stop();
        let Err(Error::Refused { code, message }) =
            sign_in(&address, KRATOS_EMAIL, KRATOS_PASSWORD)
        else {
            panic!("nothing signed in");
        };
        assert_eq!(code, "no_sign_in");
        assert!(message.contains("nothing answers"), "{message}");
        assert!(!message.contains(KRATOS_PASSWORD), "{message}");
    }

    #[test]
    fn a_code_is_answered_with_the_device_s_token_once() {
        let yard = Yard::start_tcp();
        let address = Address::parse(yard.address()).unwrap();
        let refused = |code: &str| match pair(&address, code) {
            Err(Error::Refused { code, message }) => (code, message),
            Err(err) => panic!("{err:?}"),
            Ok(_) => panic!("{code} was taken"),
        };
        // No pairing is open: the path is as any other without a token.
        assert_eq!(refused("K7QM-2XPD").0, "no_pairing");

        // The operator opens one. The code as it is typed: small letters,
        // no dash.
        yard.pair("K7QM-2XPD");
        let request_before = yard.requests();
        let paired = pair(&address, "k7qm2xpd").unwrap();
        assert_eq!(yard.requests(), request_before + 1);
        let request = yard.last_request();
        assert!(
            request.starts_with("POST /user/pair HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(
            !request.to_ascii_lowercase().contains("authorization"),
            "{request}"
        );
        assert_eq!(
            (
                paired.user.as_str(),
                paired.device.as_str(),
                paired.yard.as_str()
            ),
            ("jo", "laptop", "south")
        );
        assert!(yard.devices().contains(&paired.token));
        // The token is the device's from then on.
        assert_eq!(yard.client_with(&paired.token).me().unwrap().user, "jo");
        // The code is good once.
        assert_eq!(refused("K7QM-2XPD").0, "no_pairing");

        // A wrong code is counted, and the fifth ends the pairing: the
        // right one comes too late then.
        yard.pair("ABCD-EFGH");
        // What is no code is no try.
        assert_eq!(refused("ABCD").0, "no_code");
        for _ in 0..5 {
            let (code, message) = refused("WXYZ-2345");
            assert_eq!(code, "wrong_code");
            assert!(message.starts_with("That is not the code."), "{message}");
        }
        assert!(!yard.pairing_open());
        assert_eq!(refused("ABCD-EFGH").0, "no_pairing");
        assert_eq!(yard.devices().len(), 2);

        // A yard with no device and no pairing has no such path at all.
        for token in yard.devices() {
            yard.remove_device(&token);
        }
        assert_eq!(refused("ABCD-EFGH").0, "no_pairing");
        // And one with a pairing open for its first device has.
        yard.pair("ABCD-EFGH");
        assert!(pair(&address, "ABCD-EFGH").is_ok());

        // A timed out pairing is not tried again: it may already have
        // made the device. The timeout is still said without an OS error.
        yard.pair("WXYZ-2345");
        yard.stall("/user/pair");
        let request_before = yard.requests();
        let err = match pair_with(
            &address,
            "WXYZ-2345",
            None,
            "",
            Duration::from_millis(100),
            None,
        ) {
            Err(err) => err,
            Ok(_) => panic!("the stalled pairing answered"),
        };
        assert!(
            matches!(
                &err,
                Error::Slow {
                    idempotent: false,
                    sent: true
                }
            ),
            "{err:?}"
        );
        assert_eq!(
            err.to_string(),
            "the yard did not answer in time, and the action may or may not have happened"
        );
        assert_noted(request_before + 1, || yard.requests(), "a stalled pairing");
        assert!(yard.pairing_open());

        yard.stop();
        assert!(matches!(pair(&address, "ABCD-EFGH"), Err(Error::Down(_))));
    }

    /// The handshake, the system's roots and a call's answer through them:
    /// against a site of the internet, since the fake yard speaks no TLS.
    /// Run by hand: `cargo test tls -- --ignored`.
    #[test]
    #[ignore = "asks a site of the internet"]
    fn tls_reaches_a_site_and_reads_its_answer() {
        let client = Client::remote(Address::parse("https://example.com").unwrap(), TOKEN);
        // No yard: its 404 is an HTTP answer read over TLS.
        let err = client.me().unwrap_err();
        assert!(matches!(err, Error::NoDevice), "{err:?}");
        // A name the certificate is not for is no yard to talk to.
        let wrong = Client::remote(
            Address::parse("https://wrong.host.badssl.com").unwrap(),
            TOKEN,
        );
        assert!(matches!(wrong.me(), Err(Error::Down(_))));
    }

    #[test]
    fn head() {
        let yard = Yard::start();
        yard.answer("Head", r#"{"result": 12}"#);
        assert_eq!(yard.client().head().unwrap(), 12);
        assert_eq!(yard.asked("Head"), vec![json!({})]);
    }

    #[test]
    fn settings_with_and_without_an_operator() {
        let yard = Yard::start();
        yard.answer(
            "Settings",
            r#"{"result": {"operator": "jo", "operator_style": "show", "operator_note": "I read diffs, not prose"}}"#,
        );
        // The operator's words are in the answer, and the window takes them
        // from the prime: the settings are read for who the operator is.
        let settings = yard.client().settings().unwrap();
        assert_eq!(settings.operator, "jo");
        yard.answer("Settings", r#"{"result": {"operator": "jo"}}"#);
        let settings = yard.client().settings().unwrap();
        assert_eq!(settings.operator, "jo");
        yard.answer("Settings", r#"{"result": {}}"#);
        assert_eq!(yard.client().settings().unwrap().operator, "");
        // The shell cards switch is explicit for an operator on a yard
        // that serves the key; absence stays distinct from an explicit off.
        yard.answer(
            "Settings",
            r#"{"result": {"operator": "jo", "shell_cards": "true"}}"#,
        );
        assert_eq!(
            yard.client().settings().unwrap().shell_cards.as_deref(),
            Some("true")
        );
        yard.answer("Settings", r#"{"result": {"operator": "jo"}}"#);
        assert_eq!(yard.client().settings().unwrap().shell_cards, None);
        // Each switch is read by its key, in the setting's own value.
        yard.answer(
            "Settings",
            r#"{"result": {"operator": "jo", "general_cards": "true", "auto_upgrade": "notify"}}"#,
        );
        let settings = yard.client().settings().unwrap();
        assert_eq!(settings.switch("shell_cards"), None);
        assert_eq!(settings.switch("general_cards"), Some("true"));
        assert_eq!(settings.switch("auto_upgrade"), Some("notify"));
        assert_eq!(settings.switch("operator"), None);
    }

    #[test]
    fn users() {
        let yard = Yard::start();
        yard.answer(
            "Users",
            r#"{"result": [{"name": "jo", "role": "operator", "cursor": 7, "notification_cursor": 0},
                           {"name": "sam", "cursor": 2, "notification_cursor": 0}]}"#,
        );
        // A role left out reads as none, which the window takes as a member.
        assert_eq!(
            yard.client().users().unwrap(),
            vec![
                User {
                    name: "jo".into(),
                    role: "operator".into(),
                    cursor: 7,
                    notification_cursor: 0
                },
                User {
                    name: "sam".into(),
                    role: String::new(),
                    cursor: 2,
                    notification_cursor: 0
                }
            ]
        );
    }

    #[test]
    fn get_user_and_the_one_the_yard_does_not_have() {
        let yard = Yard::start();
        yard.answer(
            "GetUser",
            r#"{"result": {"name": "jo", "cursor": 3, "notification_cursor": 0}}"#,
        );
        assert_eq!(yard.client().get_user("jo").unwrap().cursor, 3);
        assert_eq!(yard.asked("GetUser"), vec![json!({"name": "jo"})]);

        yard.answer(
            "GetUser",
            r#"{"error": {"code": "not-found", "message": "user nobody: not found"}}"#,
        );
        let err = yard.client().get_user("nobody").unwrap_err();
        assert!(err.not_found(), "{err:?}");
        assert_eq!(err.to_string(), "user nobody: not found");
    }

    #[test]
    fn crew_with_the_fields_that_may_be_absent() {
        let yard = Yard::start();
        yard.answer(
            "Crew",
            r#"{"result": [
                {"name": "yardmaster", "enabled": true, "state": "running", "status": "working", "started_at": "2026-10-08T09:30:00Z", "config": {"x": 1}},
                {"name": "assembly", "enabled": false, "state": "stopped"}
            ]}"#,
        );
        let crew = yard.client().crew().unwrap();
        assert_eq!(crew.len(), 2);
        assert_eq!(
            (
                crew[0].name.as_str(),
                crew[0].state.as_str(),
                crew[0].status.as_str()
            ),
            ("yardmaster", "running", "working")
        );
        assert_eq!(
            (
                crew[1].enabled,
                crew[1].state.as_str(),
                crew[1].status.as_str()
            ),
            (false, "stopped", "")
        );
    }

    /// A session at its harness's login screen says so on its login
    /// fields, which `Crew` serves only while true: what is present reads
    /// as served, and what is absent reads false, as on a yard from before
    /// it served them.
    #[test]
    fn crew_at_a_login_screen_carry_it_on_their_fields() {
        let yard = Yard::start();
        yard.answer(
            "Crew",
            r#"{"result": [
                {"name": "led", "enabled": true, "state": "running", "status": "idle",
                 "login_screen": true, "login_led": true},
                {"name": "screen", "enabled": true, "state": "running", "status": "idle",
                 "login_screen": true},
                {"name": "past", "enabled": true, "state": "running", "status": "idle",
                 "login_screen": false, "login_led": false},
                {"name": "plain", "enabled": true, "state": "running", "status": "working"},
                {"name": "bare", "enabled": true, "state": "running"}
            ]}"#,
        );
        let crew = yard.client().crew().unwrap();
        let logins: Vec<(&str, bool, bool)> = crew
            .iter()
            .map(|r| (r.name.as_str(), r.login_screen, r.login_led))
            .collect();
        assert_eq!(
            logins,
            [
                ("led", true, true),
                ("screen", true, false),
                ("past", false, false),
                ("plain", false, false),
                ("bare", false, false),
            ]
        );
    }

    #[test]
    fn arrivals_come_with_their_rows_in_arrival_order() {
        let yard = Yard::start();
        yard.answer(
            "Arrivals",
            r#"{"result": {"rows": [
                {"bead": "footplate-p512", "title": "The sign-in's password label",
                 "platform": "new", "line": "footplate", "expected": "—",
                 "remark": "held by jo", "tone": "red", "held_by": "jo"},
                {"bead": "yardr-bwm2", "title": "Hosted v0 trial",
                 "platform": "review", "line": "yardr", "expected": "20m–35m",
                 "remark": "", "tone": "none"},
                {"bead": "yd-links", "title": "Move the links",
                 "platform": "build", "line": "", "expected": "2h–3h",
                 "remark": "waits for decisions", "tone": "amber"}
            ], "platforms": ["new", "review", "build"]}}"#,
        );
        let board = yard.client().arrivals().unwrap();
        assert_eq!(yard.asked("Arrivals"), vec![json!({})]);
        let rows = &board.rows;
        assert_eq!(
            rows.iter().map(|row| row.bead.as_str()).collect::<Vec<_>>(),
            ["footplate-p512", "yardr-bwm2", "yd-links"]
        );
        assert_eq!(
            (
                rows[0].title.as_str(),
                rows[0].platform.as_str(),
                rows[0].line.as_str(),
                rows[0].expected.as_str(),
                rows[0].remark.as_str(),
                rows[0].tone.as_str(),
                rows[0].held_by.as_str()
            ),
            (
                "The sign-in's password label",
                "new",
                "footplate",
                "—",
                "held by jo",
                "red",
                "jo"
            )
        );
        assert_eq!(rows[1].remark.as_str(), "");
        assert_eq!(rows[1].tone.as_str(), "none");
        assert!(rows[1].held_by.is_empty());
        assert_eq!(rows[2].line.as_str(), "");
        assert_eq!(rows[2].remark.as_str(), "waits for decisions");
        assert_eq!(rows[2].tone.as_str(), "amber");
    }

    #[test]
    fn arrivals_from_a_yard_with_no_object_are_its_bare_rows() {
        let yard = Yard::start();
        // A yard not yet upgraded serves the bare list of rows.
        yard.answer(
            "Arrivals",
            r#"{"result": [
                {"bead": "yd-links", "title": "Move the links",
                 "platform": "new", "line": "", "expected": "2h–3h",
                 "remark": "", "tone": "none"}
            ]}"#,
        );
        let board = yard.client().arrivals().unwrap();
        assert_eq!(board.rows.len(), 1);
        assert_eq!(board.rows[0].bead.as_str(), "yd-links");
        // No answer at all is an empty board.
        yard.answer("Arrivals", r#"{"result": null}"#);
        assert_eq!(yard.client().arrivals().unwrap(), Arrivals::default());
    }

    #[test]
    fn flows_come_with_depots_flows_stages_beads_lamps_and_totals() {
        let yard = Yard::start();
        yard.answer(
            "Flows",
            r#"{"result": {"travelling": 4, "depots": [
                {"name": "yardr", "kind": "git", "travelling": 2, "flows": [
                    {"name": "default", "type": "", "source": "store", "stages": [
                        {"stage": "new", "group": "muse-builders", "human": false,
                         "lamp": "turn", "terminal": false, "limit": 3, "taken": 2,
                         "beads": [
                            {"bead": "yardr-bwm2", "title": "Hosted v0 trial",
                             "expected": "20m–35m", "remark": "waits for mckean",
                             "tone": "amber", "working": false}]},
                        {"stage": "review", "group": "mckean", "human": true,
                         "lamp": "none", "terminal": false, "limit": 1, "taken": 1,
                         "beads": []},
                        {"stage": "siding", "group": "siding", "human": true,
                         "lamp": "none", "terminal": false, "limit": 50, "taken": 4,
                         "fold": 4, "beads": []},
                        {"stage": "merged", "group": "", "human": false,
                         "lamp": "none", "terminal": true, "beads": []}
                    ],
                    "landings": [
                        {"bead": "yardr-r9pn", "title": "Serve the landings",
                         "landed_at": "2026-10-08T09:30:00Z"},
                        {"bead": "yardr-q04p", "title": "Overhaul the site",
                         "landed_at": "2026-10-08T08:15:00Z"}
                    ]},
                    {"name": "design", "type": "design", "source": "repo@0f415ee",
                     "stages": []}
                ], "elsewhere": [
                    {"bead": "yardr-pinned", "title": "A pinned flow's bead",
                     "expected": "—", "remark": "", "tone": "none", "working": true,
                     "worker": "herdr yardr-pinned-new",
                     "group": "muse-builders", "kind": "muse",
                     "model": "muse-spark-1.3-contributor",
                     "entered_stage_at": "2026-10-08T09:30:00Z"}
                ]},
                {"name": "drafts", "kind": "dir", "travelling": 1, "flows": [],
                 "elsewhere": [
                    {"bead": "yd-greet", "title": "The greeting",
                     "expected": "—", "remark": "held", "tone": "red", "working": false}
                 ],
                 "error": ".yardr/flows/default.flow: flow line 1: want a stage"}
            ], "unassigned": [
                {"bead": "yd-shed", "title": "Paint the shed",
                 "expected": "2h–3h", "remark": "", "tone": "none", "working": false}
            ]}}"#,
        );
        let board = yard.client().flows().unwrap();
        assert_eq!(yard.asked("Flows"), vec![json!({})]);
        assert_eq!(board.travelling, 4);
        assert_eq!(board.depots.len(), 2);
        let depot = &board.depots[0];
        assert_eq!((depot.name.as_str(), depot.kind.as_str()), ("yardr", "git"));
        assert_eq!(depot.travelling, 2);
        assert_eq!(depot.flows.len(), 2);
        assert_eq!(depot.flows[0].name.as_str(), "default");
        assert_eq!(depot.flows[0].flow_type.as_str(), "");
        assert_eq!(depot.flows[0].source.as_str(), "store");
        assert_eq!(depot.flows[1].flow_type.as_str(), "design");
        let stages = &depot.flows[0].stages;
        assert_eq!(stages.len(), 4);
        assert_eq!(
            (
                stages[0].stage.as_str(),
                stages[0].group.as_str(),
                stages[0].human,
                stages[0].lamp.as_str()
            ),
            ("new", "muse-builders", false, "turn")
        );
        assert!(!stages[0].terminal);
        assert_eq!((stages[0].limit, stages[0].taken), (Some(3), Some(2)));
        assert_eq!(stages[0].beads.len(), 1);
        assert_eq!(stages[0].beads[0].bead.as_str(), "yardr-bwm2");
        assert_eq!(stages[0].beads[0].remark.as_str(), "waits for mckean");
        assert_eq!(stages[0].beads[0].tone.as_str(), "amber");
        assert!(!stages[0].beads[0].working);
        assert!(stages[0].beads[0].worker.is_empty());
        assert!(stages[0].beads[0].group.is_empty());
        assert!(stages[0].beads[0].kind.is_empty());
        assert!(stages[0].beads[0].model.is_empty());
        assert!(stages[0].beads[0].entered_stage_at.is_empty());
        assert!(stages[0].beads[0].held_by.is_empty());
        assert_eq!(stages[1].lamp.as_str(), "none");
        assert_eq!((stages[1].limit, stages[1].taken), (Some(1), Some(1)));
        assert!(stages[1].beads.is_empty());
        // The fold is a siding stage's alone: a stage that says none, as
        // every stage of a yard too old to say it, reads none.
        assert_eq!((stages[0].fold, stages[1].fold), (None, None));
        assert_eq!(
            (
                stages[2].group.as_str(),
                stages[2].limit,
                stages[2].taken,
                stages[2].fold
            ),
            ("siding", Some(50), Some(4), Some(4))
        );
        // The terminal stage closes its beads; with no route it serves
        // no seats, absent rather than zero.
        assert!(stages[3].terminal);
        assert_eq!(
            (stages[3].limit, stages[3].taken, stages[3].fold),
            (None, None, None)
        );
        // What landed under the landed station, newest first; a flow
        // that serves none, or a yard too old to serve them, reads
        // empty.
        let landings = &depot.flows[0].landings;
        assert_eq!(landings.len(), 2);
        assert_eq!(
            (
                landings[0].bead.as_str(),
                landings[0].title.as_str(),
                landings[0].landed_at.as_str()
            ),
            ("yardr-r9pn", "Serve the landings", "2026-10-08T09:30:00Z")
        );
        assert_eq!(landings[1].bead.as_str(), "yardr-q04p");
        assert!(depot.flows[1].landings.is_empty());
        assert_eq!(depot.elsewhere.len(), 1);
        assert_eq!(depot.elsewhere[0].bead.as_str(), "yardr-pinned");
        assert!(depot.elsewhere[0].working);
        assert_eq!(depot.elsewhere[0].worker.as_str(), "herdr yardr-pinned-new");
        assert_eq!(depot.elsewhere[0].group.as_str(), "muse-builders");
        assert_eq!(depot.elsewhere[0].kind.as_str(), "muse");
        assert_eq!(
            depot.elsewhere[0].model.as_str(),
            "muse-spark-1.3-contributor"
        );
        assert_eq!(
            depot.elsewhere[0].entered_stage_at.as_str(),
            "2026-10-08T09:30:00Z"
        );
        assert!(depot.error.is_empty());
        let drafts = &board.depots[1];
        assert!(drafts.flows.is_empty());
        assert_eq!(drafts.elsewhere.len(), 1);
        // A hold from before the yard kept the holder reads `held`
        // with no holder: absent is unknown.
        assert_eq!(drafts.elsewhere[0].remark.as_str(), "held");
        assert!(drafts.elsewhere[0].held_by.is_empty());
        assert!(!drafts.error.is_empty());
        assert_eq!(board.unassigned.len(), 1);
        assert_eq!(board.unassigned[0].bead.as_str(), "yd-shed");
        // No answer at all is an empty view.
        yard.answer("Flows", r#"{"result": null}"#);
        assert_eq!(yard.client().flows().unwrap(), Flows::default());
    }

    #[test]
    fn source_grants_come_with_each_call_s_own_grant() {
        let yard = Yard::start();
        yard.answer(
            "SourceGrants",
            r#"{"result": [
                {"source": "crm", "crew": "yardmaster", "as": "jo",
                 "calls": ["read"], "at": "2026-10-08T09:30:00Z", "by": "jo",
                 "given": {"read": {"at": "2026-10-08T09:30:00Z", "by": "jo"}}},
                {"source": "crm", "group": "builders",
                 "calls": ["put", "read"], "at": "2026-10-08T09:30:00Z", "by": "jo",
                 "given": {
                    "put": {"at": "2026-10-08T09:30:00Z", "by": "jo",
                            "bead": "yd-crm", "ask": 57, "asker": "yardmaster"},
                    "read": {"at": "2026-10-08T09:30:00Z", "by": "jo"}}},
                {"source": "mail", "group": "builders",
                 "calls": ["read"], "at": "2026-10-12T10:15:00Z", "by": "mckean",
                 "kinds": null},
                {"source": "crm", "crew": "yardmaster",
                 "calls": ["customer", "note", "old"],
                 "at": "2026-10-12T10:15:00Z", "by": "mckean",
                 "kinds": {"customer": "read", "note": "update"}}
            ]}"#,
        );
        let grants = yard.client().source_grants().unwrap();
        assert_eq!(yard.asked("SourceGrants"), vec![json!({})]);
        assert_eq!(grants.len(), 4);
        assert_eq!(grants[0].source.as_str(), "crm");
        assert_eq!(grants[0].crew.as_str(), "yardmaster");
        assert!(grants[0].group.is_empty());
        assert_eq!(grants[0].as_user.as_str(), "jo");
        assert_eq!(grants[0].calls, ["read"]);
        assert_eq!(grants[0].given["read"].by.as_str(), "jo");
        assert!(grants[0].given["read"].bead.is_empty());
        assert_eq!(grants[1].group.as_str(), "builders");
        assert!(grants[1].crew.is_empty());
        assert!(grants[1].as_user.is_empty());
        assert_eq!(grants[1].calls, ["put", "read"]);
        let put = &grants[1].given["put"];
        assert_eq!(
            (
                put.by.as_str(),
                put.bead.as_str(),
                put.ask,
                put.asker.as_str()
            ),
            ("jo", "yd-crm", 57, "yardmaster")
        );
        // A record with no given has none: its calls were granted before
        // their history was kept.
        assert!(grants[2].given.is_empty());
        assert_eq!(grants[2].at.as_str(), "2026-10-12T10:15:00Z");
        // The kinds the yard served, one to each call it could read; a call
        // with none is left out, and a record from a yard before it served
        // kinds has no `kinds`, nor has one with a null.
        assert_eq!(grants[3].calls, ["customer", "note", "old"]);
        assert_eq!(grants[3].kinds["customer"], "read");
        assert_eq!(grants[3].kinds["note"], "update");
        assert!(!grants[3].kinds.contains_key("old"));
        assert!(grants[..3].iter().all(|grant| grant.kinds.is_empty()));
        // No answer at all is none.
        yard.answer("SourceGrants", r#"{"result": null}"#);
        assert!(yard.client().source_grants().unwrap().is_empty());
    }

    #[test]
    fn teammates_come_with_each_row_s_user_and_devices() {
        let yard = Yard::start();
        yard.answer(
            "Teammates",
            r#"{"result": [
                {"name": "hal", "role": "member", "email": "hal@example.net",
                 "invited_by": "jo", "invited_at": "2026-10-08T09:30:00Z",
                 "devices": []},
                {"name": "sam", "role": "member", "email": "sam@example.net",
                 "invited_by": "jo", "invited_at": "2026-10-08T09:30:00Z",
                 "devices": [
                    {"name": "tablet", "last_used": "2026-10-08T09:30:00Z"},
                    {"name": "spare"}],
                 "state": "paired", "mailed": "2026-10-08T09:31:00Z"}
            ]}"#,
        );
        let teammates = yard.client().teammates().unwrap();
        // A yard from before the edge's read says no state and no mail.
        assert_eq!(
            (teammates[0].state.as_str(), teammates[0].mailed.as_str()),
            ("", "")
        );
        assert_eq!(
            (teammates[1].state.as_str(), teammates[1].mailed.as_str()),
            ("paired", "2026-10-08T09:31:00Z")
        );
        assert_eq!(yard.asked("Teammates"), vec![json!({})]);
        assert_eq!(teammates.len(), 2);
        assert_eq!(teammates[0].name.as_str(), "hal");
        assert_eq!(teammates[0].role.as_str(), "member");
        assert_eq!(teammates[0].email.as_str(), "hal@example.net");
        assert_eq!(teammates[0].invited_by.as_str(), "jo");
        assert_eq!(teammates[0].invited_at.as_str(), "2026-10-08T09:30:00Z");
        assert!(teammates[0].devices.is_empty());
        assert_eq!(teammates[1].name.as_str(), "sam");
        assert_eq!(teammates[1].devices.len(), 2);
        assert_eq!(teammates[1].devices[0].name.as_str(), "tablet");
        assert_eq!(
            teammates[1].devices[0].last_used.as_str(),
            "2026-10-08T09:30:00Z"
        );
        // A device never used has no last use.
        assert_eq!(teammates[1].devices[1].name.as_str(), "spare");
        assert!(teammates[1].devices[1].last_used.is_empty());
        // No answer at all is none.
        yard.answer("Teammates", r#"{"result": null}"#);
        assert!(yard.client().teammates().unwrap().is_empty());
    }

    /// What the yard documents for `Prime` (docs/api.md), as its example
    /// has it: the call names the member, and the answer's four parts come
    /// whole, each with the fields it may leave out.
    #[test]
    fn a_prime_comes_with_its_role_operator_memories_and_depots() {
        let yard = Yard::start();
        yard.answer(
            "Prime",
            r##"{"result": {
                "role": {"path": "/home/jo/.yardr/crew/dispatcher/roles/dispatcher.md",
                         "text": "# Dispatcher\n\nKeep the signals clear."},
                "operator": {"name": "jo", "style": "show", "label": "Show me",
                             "tells": "Explain briefly what you do.",
                             "note": "I read diffs, not prose"},
                "memories": [
                    {"id": "mem-freeze", "title": "The signal box is closed for the freeze",
                     "scope": "crew:dispatcher", "expires": "2026-10-08T09:30:00Z",
                     "updated_at": "2026-10-08T09:30:00Z"},
                    {"id": "mem-lamps", "title": "Lamps are lit at dusk", "scope": "all",
                     "updated_at": "2026-10-07T09:30:00Z"}],
                "memories_omitted": 3,
                "depots": [
                    {"name": "drafts", "rules": []},
                    {"name": "notes", "rules": [
                        {"path": "/home/jo/notes/AGENTS.md", "text": "# Notes\n"},
                        {"path": "/home/jo/notes/CLAUDE.md", "text": "@AGENTS.md\n"}]}]
            }}"##,
        );
        let prime = yard.client().prime("dispatcher").unwrap();
        assert_eq!(yard.asked("Prime"), vec![json!({"crew": "dispatcher"})]);
        let role = prime.role.as_ref().unwrap();
        assert_eq!(
            role.path.as_str(),
            "/home/jo/.yardr/crew/dispatcher/roles/dispatcher.md"
        );
        assert_eq!(
            role.text.as_str(),
            "# Dispatcher\n\nKeep the signals clear."
        );
        let operator = prime.operator.as_ref().unwrap();
        assert_eq!(operator.name.as_str(), "jo");
        assert_eq!(operator.style.as_str(), "show");
        assert_eq!(operator.label.as_str(), "Show me");
        assert_eq!(operator.tells.as_str(), "Explain briefly what you do.");
        assert_eq!(operator.note.as_str(), "I read diffs, not prose");
        assert_eq!(prime.memories.len(), 2);
        assert_eq!(prime.memories[0].id.as_str(), "mem-freeze");
        assert_eq!(prime.memories[0].scope.as_str(), "crew:dispatcher");
        assert_eq!(prime.memories[0].expires.as_str(), "2026-10-08T09:30:00Z");
        assert_eq!(
            prime.memories[0].updated_at.as_str(),
            "2026-10-08T09:30:00Z"
        );
        // A memory that never retires has no expiry.
        assert!(prime.memories[1].expires.is_empty());
        assert_eq!(prime.memories_omitted, 3);
        assert_eq!(prime.depots.len(), 2);
        assert!(prime.depots[0].rules.is_empty());
        assert_eq!(prime.depots[1].name.as_str(), "notes");
        assert_eq!(prime.depots[1].rules.len(), 2);
        assert_eq!(
            prime.depots[1].rules[1].path.as_str(),
            "/home/jo/notes/CLAUDE.md"
        );
        assert_eq!(prime.depots[1].rules[1].text.as_str(), "@AGENTS.md\n");

        // A member whose config names no prompt has no role, a yard with
        // neither of the operator's words says nothing of them, a note
        // alone carries no style, and a list the yard sends as null is
        // empty.
        yard.answer(
            "Prime",
            r#"{"result": {"operator": {"name": "jo", "note": "I read diffs, not prose"},
                "memories": null, "memories_omitted": 0, "depots": null}}"#,
        );
        let prime = yard.client().prime("assembly").unwrap();
        assert_eq!(yard.asked("Prime")[1], json!({"crew": "assembly"}));
        assert_eq!(prime.role, None);
        let operator = prime.operator.as_ref().unwrap();
        assert_eq!(operator.note.as_str(), "I read diffs, not prose");
        assert!(
            operator.style.is_empty() && operator.label.is_empty() && operator.tells.is_empty()
        );
        assert!(prime.memories.is_empty());
        assert!(prime.depots.is_empty());
        yard.answer("Prime", r#"{"result": {"memories": [], "depots": []}}"#);
        assert_eq!(
            yard.client().prime("assembly").unwrap(),
            PrimeInputs::default()
        );

        // The yard refuses the whole read for a file it cannot give, in
        // words that name the depot and the file, and says it has no such
        // method where it is from before the call.
        yard.answer(
            "Prime",
            r#"{"error": {"code": "error", "message": "depot notes: /home/jo/notes/AGENTS.md is longer than 1048576 bytes"}}"#,
        );
        assert!(matches!(
            yard.client().prime("assembly"),
            Err(Error::Refused { message, .. }) if message.contains("depot notes: /home/jo/notes/AGENTS.md")
        ));
        let old = Yard::start();
        assert!(matches!(
            old.client().prime("assembly"),
            Err(Error::Refused { message, .. }) if message == "no such method Prime"
        ));
    }

    /// What the yard documents for `Providers` (docs/api.md), as its
    /// example has it: no arguments, the kinds in the yard's order, each
    /// with the groups and crew members on it, the provider each burns and
    /// the models listed, or why none were; and the maker of each provider
    /// word.
    #[test]
    fn providers_come_as_kinds_with_their_groups_crew_and_models() {
        let yard = Yard::start();
        yard.answer(
            "Providers",
            r#"{"result": {"kinds": [
                {"kind": "claude", "label": "Claude Code", "maker": "Anthropic", "in_use": true,
                 "groups": [{"name": "builders", "model": "opus", "provider": "claude"},
                            {"name": "keepers", "model": ""}],
                 "crew": [{"name": "yardmaster", "model": "opus", "provider": "claude"}],
                 "models": ["fable", "opus", "sonnet"], "models_unknown": "",
                 "models_earlier": "claude list timed out"},
                {"kind": "codex", "label": "Codex", "maker": "OpenAI", "in_use": true,
                 "groups": [{"name": "workers"}], "crew": [], "models": null,
                 "models_unknown": "codex: not signed in"},
                {"kind": "opencode", "label": "opencode", "in_use": false,
                 "groups": [], "crew": [], "models": [], "models_unknown": "not in use"},
                {"kind": "grok", "label": "Grok", "maker": "xAI", "in_use": false,
                 "installed": true, "fetch": true, "ways": ["ChatGPT", "API key"],
                 "signed_in": "key",
                 "groups": [{"name": "grok-workers", "routed": false},
                            {"name": "grok-routed", "routed": true}],
                 "crew": [], "models": [], "models_unknown": "not in use"}],
                "providers": [{"name": "claude", "label": "Anthropic"},
                              {"name": "kimi", "label": ""}]}}"#,
        );
        let providers = yard.client().providers().unwrap();
        assert_eq!(yard.asked("Providers"), vec![json!({})]);
        assert_eq!(providers.kinds.len(), 4);
        let claude = &providers.kinds[0];
        assert_eq!(
            (claude.kind.as_str(), claude.label.as_str()),
            ("claude", "Claude Code")
        );
        assert_eq!(claude.maker, "Anthropic");
        assert!(claude.in_use);
        assert_eq!(claude.groups[0].name, "builders");
        assert_eq!(claude.groups[0].model, "opus");
        // An empty model is the harness's own default.
        assert_eq!(claude.groups[1].model, "");
        assert_eq!(claude.crew[0].name, "yardmaster");
        // The provider a use burns is its own: the word the yard names, and
        // empty where it names none, as it is from a yard from before it did.
        assert_eq!(claude.groups[0].provider, "claude");
        assert_eq!(claude.groups[1].provider, "");
        assert_eq!(claude.crew[0].provider, "claude");
        // The makers of the provider words, in the yard's order; a label the
        // yard leaves out reads empty.
        assert_eq!(
            providers.providers,
            vec![
                ProviderName {
                    name: "claude".into(),
                    label: "Anthropic".into()
                },
                ProviderName {
                    name: "kimi".into(),
                    label: String::new()
                },
            ]
        );
        assert_eq!(claude.models, ["fable", "opus", "sonnet"]);
        assert_eq!(claude.models_unknown, "");
        assert_eq!(claude.models_earlier, "claude list timed out");
        // A kind whose agent could not list its models says why, and a
        // use that leaves its model out has the default. The yard of an
        // earlier build says `null` for the models of such a kind in use,
        // which is none, with its words kept.
        let codex = &providers.kinds[1];
        assert_eq!(codex.models_unknown, "codex: not signed in");
        assert_eq!(codex.models_earlier, "");
        assert!(codex.models.is_empty());
        assert_eq!(codex.groups[0].model, "");
        assert_eq!(codex.groups[0].provider, "");
        // A harness the yard names no maker of, not in use.
        let opencode = &providers.kinds[2];
        assert_eq!(opencode.maker, "");
        assert!(!opencode.in_use);
        assert_eq!(opencode.models_unknown, "not in use");
        // What the yard says of a harness it can bring in: installed, a file
        // to fetch, the ways it signs in and how it is signed in, and of
        // each group whether a route names it.
        let grok = &providers.kinds[3];
        assert_eq!(grok.installed, Some(true));
        assert!(grok.fetch);
        assert_eq!(grok.ways, ["ChatGPT", "API key"]);
        assert_eq!(grok.signed_in, "key");
        assert!(!grok.groups[0].routed);
        assert!(grok.groups[1].routed);
        // A yard from before them sends none: installation is unknown, there
        // is nothing to fetch, no way or sign-in, and every group is routed.
        assert_eq!(claude.installed, None);
        assert!(!claude.fetch);
        assert!(claude.ways.is_empty() && claude.signed_in.is_empty());
        assert!(claude.groups.iter().all(|group| group.routed));
        assert!(claude.crew.iter().all(|crew| crew.routed));

        // A list the yard sends as null is empty, and an answer with no
        // kinds is none.
        yard.answer(
            "Providers",
            r#"{"result": {"kinds": [{"kind": "claude", "in_use": false, "groups": null,
                "crew": null, "models": null}], "providers": null}}"#,
        );
        let providers = yard.client().providers().unwrap();
        let bare = &providers.kinds[0];
        assert!(bare.groups.is_empty() && bare.crew.is_empty() && bare.models.is_empty());
        assert!(providers.providers.is_empty());
        assert_eq!((bare.label.as_str(), bare.maker.as_str()), ("", ""));
        yard.answer("Providers", r#"{"result": {"kinds": null}}"#);
        assert_eq!(yard.client().providers().unwrap(), Providers::default());

        // An older yard says `provider` for the maker, and the provider a use
        // burns stays its own beside it.
        yard.answer(
            "Providers",
            r#"{"result": {"kinds": [{"kind": "claude", "provider": "Anthropic",
                "groups": [{"name": "builders", "provider": "claude"}]}]}}"#,
        );
        let older = yard.client().providers().unwrap();
        assert_eq!(older.kinds[0].maker, "Anthropic");
        assert_eq!(older.kinds[0].groups[0].provider, "claude");

        // A yard from before the call says it has no such method, which
        // the window takes as a yard to leave alone.
        let old = Yard::start();
        assert!(matches!(
            old.client().providers(),
            Err(Error::Refused { message, .. }) if message == "no such method Providers"
        ));
    }

    /// The lists a yard keeps, by its docs/api.md: the arguments of each
    /// read, whose list one is, what each row says, and which settings a use's
    /// list lacks. A yard from before them has none.
    #[test]
    fn the_lists_of_models_come_with_whom_each_is_for() {
        let yard = Yard::start();
        yard.answer(
            "Providers",
            r#"{"result": {"kinds": [
                {"kind": "codex", "in_use": true, "models_unknown": "not asked",
                 "groups": [{"name": "workers", "model": "old", "unlisted": ["model", "effort"]}],
                 "lists": [
                    {"new": true, "groups": ["workers"], "crew": null,
                     "read_at": "2026-10-08T10:00:00Z", "unknown": "", "partial": false,
                     "rows": [{"id": "gpt-5.5", "label": "GPT-5.5", "efforts": ["low"],
                               "effort": "low", "provider": "OpenAI"}, {"id": "bare"}]},
                    {"crew": ["shaper"], "unknown": "not signed in", "rows": null}]},
                {"kind": "grok", "lists": []}, {"kind": "older"}]}}"#,
        );
        let providers = yard.client().providers_kept().unwrap();
        let [codex, grok, older] = providers.kinds.as_slice() else {
            panic!("{providers:?}");
        };
        assert_eq!(codex.groups[0].unlisted, ["model", "effort"]);
        let lists = codex.lists.as_ref().unwrap();
        let (shaper, workers) = (
            ListFor::Crew("shaper".into()),
            ListFor::Group("workers".into()),
        );
        assert!(lists[0].is_for(&workers) && lists[0].is_for(&ListFor::New));
        assert!(!lists[0].is_for(&shaper) && lists[1].is_for(&shaper));
        assert_eq!(lists[0].rows[0].efforts, ["low"]);
        assert_eq!(lists[0].rows[0].name(), "GPT-5.5");
        assert_eq!(lists[0].rows[0].provider, "OpenAI");
        assert_eq!(lists[0].rows[1].name(), "bare");
        assert_eq!(lists[0].rows[1].provider, "");
        assert!(lists[1].rows.is_empty() && lists[1].read_at.is_empty());
        assert_eq!(grok.lists, Some(Vec::new()));
        assert_eq!(older.lists, None);

        for place in [&shaper, &workers, &ListFor::New] {
            yard.client().model_list("codex", place).unwrap();
        }
        assert_eq!(
            yard.asked("Providers"),
            vec![
                json!({"skip_models": true}),
                json!({"kind": "codex", "crew": "shaper"}),
                json!({"kind": "codex", "group": "workers"}),
                json!({"kind": "codex"}),
            ]
        );

        // An older yard says `subscription` for who is paid for a row.
        yard.answer(
            "Providers",
            r#"{"result": {"kinds": [{"kind": "codex", "lists": [
                {"rows": [{"id": "gpt-5.5", "subscription": "OpenAI"}]}]}]}}"#,
        );
        let older = yard.client().providers_kept().unwrap();
        let lists = older.kinds[0].lists.as_ref().unwrap();
        assert_eq!(lists[0].rows[0].provider, "OpenAI");
    }

    /// What the yard documents for `ProviderStep` (docs/api.md): the kind,
    /// the step and the operator, and the card it filed or the one that
    /// stands, by bead and seq. A refusal is said in the yard's words.
    #[test]
    fn a_provider_step_files_its_card_and_answers_where_it_stands() {
        let yard = Yard::start();
        yard.answer(
            "ProviderStep",
            r#"{"result": {"bead": "yard-providers", "ask": 100}}"#,
        );
        let card = yard
            .client()
            .provider_step("codex", "install", &[], "jo", false)
            .unwrap();
        assert_eq!(
            card,
            ProviderCard {
                bead: "yard-providers".into(),
                ask: 100,
                done: String::new(),
            }
        );
        assert_eq!(
            yard.asked("ProviderStep"),
            vec![json!({"kind": "codex", "step": "install", "actor": "jo", "weighed": false})]
        );
        // It files: a timeout on it does not say it did nothing.
        assert!(!reads("ProviderStep"));
        yard.answer(
            "ProviderStep",
            r#"{"error": {"code": "error", "message": "Codex is installed already"}}"#,
        );
        assert!(matches!(
            yard.client().provider_step("codex", "install", &[], "jo", false),
            Err(Error::Refused { message, .. }) if message == "Codex is installed already"
        ));
        // Off, on and remove act at once: the yard says what it did, with
        // no card; remove goes weighed.
        yard.answer(
            "ProviderStep",
            r#"{"result": {"done": "Codex removed: its key is gone and it is signed out"}}"#,
        );
        let done = yard
            .client()
            .provider_step("codex", "remove", &[], "jo", true)
            .unwrap();
        assert_eq!(
            (done.bead.as_str(), done.ask, done.done.as_str()),
            ("", 0, "Codex removed: its key is gone and it is signed out")
        );
        assert_eq!(
            yard.asked("ProviderStep").last(),
            Some(&json!({"kind": "codex", "step": "remove", "actor": "jo", "weighed": true}))
        );

        // Off and on name the groups, and no kind.
        let groups = ["workers".to_string(), "reviewers".to_string()];
        let turn = |step: &str| {
            let before = yard.asked("ProviderStep").len();
            let answered = yard
                .client()
                .provider_step("codex", step, &groups, "jo", false);
            (answered, yard.asked("ProviderStep").split_off(before))
        };
        let by_groups = |step: &str| json!({"groups": ["workers", "reviewers"], "step": step, "actor": "jo", "weighed": false});
        let by_kind =
            |step: &str| json!({"kind": "codex", "step": step, "actor": "jo", "weighed": false});
        for step in ["off", "on"] {
            let (answered, asked) = turn(step);
            assert!(answered.is_ok());
            assert_eq!(asked, [by_groups(step)]);
        }
        // Off and on still name their argument when the last read had no
        // groups. The step, not the slice's length, chooses the protocol.
        for step in ["off", "on"] {
            let before = yard.asked("ProviderStep").len();
            let answered = yard.client().provider_step("codex", step, &[], "jo", false);
            assert!(answered.is_ok());
            assert_eq!(
                yard.asked("ProviderStep").split_off(before),
                [json!({"groups": [], "step": step, "actor": "jo", "weighed": false})]
            );
        }
        // A yard from before `groups` refuses the argument, in the words of an
        // operator's call or in those that name it: asked again by the kind.
        for argument in ["an argument", "argument \"groups\""] {
            let stray = format!(
                "{argument}: ProviderStep has none of that name (it takes kind, step, actor, weighed)"
            );
            yard.answer_once_status(
                "ProviderStep",
                200,
                &json!({"error": {"code": "error", "message": stray}}).to_string(),
            );
            let (answered, asked) = turn("off");
            assert!(answered.is_ok());
            assert_eq!(asked, [by_groups("off"), by_kind("off")]);
        }
        // Any other refusal, and an answer that was lost, is not sent again.
        for (code, message) in [
            ("error", "off already: reviewers, workers"),
            ("no_answer", "the yard did not answer"),
        ] {
            yard.answer_once_status(
                "ProviderStep",
                200,
                &json!({"error": {"code": code, "message": message}}).to_string(),
            );
            let (answered, asked) = turn("off");
            assert!(answered.is_err());
            assert_eq!(asked, [by_groups("off")]);
        }
    }

    /// What the yard documents for `ProviderStatus` (docs/api.md), as its
    /// example has it: no arguments, the windows the daemon last told of
    /// each provider (a percent, or a count and its limit, a model where a
    /// window counts for one alone), an answer that failed with its words
    /// and no windows, which source says the limits of each kind or why none
    /// does, the groups paused and the kinds signed out. Every list the yard
    /// has nothing for may come as `null`.
    #[test]
    fn provider_status_comes_as_windows_kinds_paused_groups_and_lost_sign_ins() {
        let yard = Yard::start();
        yard.answer(
            "ProviderStatus",
            r#"{"result": {
                "limits": [
                    {"source": "aiquokka", "provider": "claude", "login": "ambient",
                     "at": "2026-10-08T09:30:00Z", "plan": "Max",
                     "windows": [
                        {"label": "5h", "target_percent": 38, "used_percent": 46,
                         "resets_at": "2026-10-08T14:30:00Z"},
                        {"label": "weekly", "model": "Fable",
                         "resets_at": "2026-10-09T09:30:00Z", "used": 38, "limit": 100},
                        {"label": "daily"}],
                     "unknown": ""},
                    {"source": "aiquokka", "provider": "moonshot", "login": "ambient",
                     "at": "2026-10-08T09:31:00Z", "plan": "", "windows": [],
                     "unknown": "source aiquokka: limits command exit status 1; its stderr ended: not logged in"}],
                "kinds": [
                    {"kind": "claude", "source": "aiquokka", "provider": "claude", "unknown": ""},
                    {"kind": "codex", "source": "", "provider": "",
                     "unknown": "no source of this yard says the limits of codex"}],
                "paused": [{"group": "reviewers", "kind": "codex"}],
                "signed_out": [
                    {"kind": "codex", "at": "2026-10-08T09:32:00Z", "crew": "", "group": "reviewers"},
                    {"kind": "claude", "at": "2026-10-08T09:33:00Z", "crew": "yardmaster", "group": ""}]}}"#,
        );
        let status = yard.client().provider_status().unwrap();
        assert_eq!(yard.asked("ProviderStatus"), vec![json!({})]);

        assert_eq!(status.limits.len(), 2);
        let claude = &status.limits[0];
        assert_eq!(
            (claude.source.as_str(), claude.provider.as_str()),
            ("aiquokka", "claude")
        );
        assert_eq!(claude.login, "ambient");
        assert_eq!(claude.at, "2026-10-08T09:30:00Z");
        assert_eq!(claude.plan, "Max");
        assert_eq!(claude.unknown, "");
        // A provider that counts says its used and its limit, one that
        // gives a percent says that and how much of the window has passed,
        // and what a window leaves out reads as none (and empty).
        let [five, weekly, daily] = &claude.windows[..] else {
            panic!("three windows: {:?}", claude.windows);
        };
        assert_eq!(five.label, "5h");
        assert_eq!(five.used_percent, Some(46.));
        assert_eq!(five.target_percent, Some(38.));
        assert_eq!(five.resets_at, "2026-10-08T14:30:00Z");
        assert_eq!(
            (five.used, five.limit, five.model.as_str()),
            (None, None, "")
        );
        assert_eq!(weekly.model, "Fable");
        assert_eq!((weekly.used, weekly.limit), (Some(38.), Some(100.)));
        assert_eq!((weekly.used_percent, weekly.target_percent), (None, None));
        assert_eq!(
            *daily,
            LimitWindow {
                label: "daily".into(),
                ..Default::default()
            }
        );
        // A provider that gave no answer says why, with no plan or windows.
        let moonshot = &status.limits[1];
        assert!(moonshot.plan.is_empty() && moonshot.windows.is_empty());
        assert!(moonshot.unknown.ends_with("not logged in"));

        assert_eq!(status.kinds[0].source, "aiquokka");
        assert_eq!(status.kinds[0].provider, "claude");
        assert_eq!(status.kinds[0].unknown, "");
        assert_eq!(status.kinds[1].kind, "codex");
        assert!(status.kinds[1].source.is_empty() && status.kinds[1].provider.is_empty());
        assert!(
            status.kinds[1]
                .unknown
                .starts_with("no source of this yard")
        );
        assert_eq!(
            status.paused,
            vec![PausedGroup {
                group: "reviewers".into(),
                kind: "codex".into()
            }]
        );
        // A sign-in lost says whose session it was: a group's, or a crew
        // member's.
        assert_eq!(
            status.signed_out,
            vec![
                SignedOutKind {
                    kind: "codex".into(),
                    at: "2026-10-08T09:32:00Z".into(),
                    crew: String::new(),
                    group: "reviewers".into()
                },
                SignedOutKind {
                    kind: "claude".into(),
                    at: "2026-10-08T09:33:00Z".into(),
                    crew: "yardmaster".into(),
                    group: String::new()
                },
            ]
        );

        // A list the yard sends as null is empty, a window's strings may be
        // null as well, and an answer with nothing in it is none.
        yard.answer(
            "ProviderStatus",
            r#"{"result": {"limits": [{"provider": "claude", "windows": null,
                "plan": "", "unknown": ""},
                {"provider": "kimi", "windows": [{"label": "5h", "model": null,
                 "resets_at": null, "used_percent": null}]}],
                "kinds": null, "paused": null, "signed_out": null}}"#,
        );
        let status = yard.client().provider_status().unwrap();
        assert!(status.limits[0].windows.is_empty());
        let window = &status.limits[1].windows[0];
        assert_eq!((window.model.as_str(), window.resets_at.as_str()), ("", ""));
        assert_eq!(window.used_percent, None);
        assert!(
            status.kinds.is_empty() && status.paused.is_empty() && status.signed_out.is_empty()
        );
        yard.answer("ProviderStatus", r#"{"result": {}}"#);
        assert_eq!(
            yard.client().provider_status().unwrap(),
            ProviderStatus::default()
        );

        // A yard from before the call, or a caller that is not the
        // operator's, is told it has no such method, which the window takes
        // as a yard to leave alone.
        let old = Yard::start();
        assert!(matches!(
            old.client().provider_status(),
            Err(Error::Refused { message, .. }) if message == "no such method ProviderStatus"
        ));
    }

    /// What the yard documents for `Groups` and `Routes` (docs/api.md), as
    /// its examples have them: no arguments, every group with the runner's
    /// config whole of which a client reads four keys, and every route with
    /// its filters, its first group and the groups tried after it; a key the
    /// yard leaves out reads as none, and a route with no depot is a yard
    /// default.
    #[test]
    fn groups_and_routes_come_as_the_store_holds_them() {
        let yard = Yard::start();
        yard.answer(
            "Groups",
            r#"{"result": [
                {"name": "builders", "runner": "herdr", "limit": 5,
                 "config": {"kind": "claude", "model": "opus", "args": ["--fast"], "retries": 3}},
                {"name": "elders", "runner": "manual", "config": {}, "limit": 5,
                 "members": ["jo"], "subscriptions": [{"source": "yardr", "scope": "all"}]},
                {"name": "grok-workers", "runner": "herdr", "config": {"kind": "grok"},
                 "limit": 0, "paused_limit": 3},
                {"name": "sam-workers", "runner": "herdr", "limit": 1,
                 "config": {"kind": "claude", "login_for": "sam", "prompt": "roles/worker.md"}},
                {"name": "line-script", "runner": "exec", "config": null, "limit": 1}]}"#,
        );
        let groups = yard.client().groups().unwrap();
        assert_eq!(yard.asked("Groups"), vec![json!({})]);
        // In the store's order, with the config's four keys and nothing of
        // the runner's own.
        assert_eq!(
            groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(),
            [
                "builders",
                "elders",
                "grok-workers",
                "sam-workers",
                "line-script"
            ]
        );
        let builders = &groups[0];
        assert_eq!(builders.runner, "herdr");
        assert_eq!(
            (
                builders.config.kind.as_str(),
                builders.config.model.as_str()
            ),
            ("claude", "opus")
        );
        assert_eq!(builders.limit, 5);
        assert_eq!(builders.paused_limit, None);
        assert!(builders.config.prompt.is_empty());
        // A manual group's members, and what it has none of.
        assert_eq!(groups[1].members, ["jo"]);
        assert_eq!(groups[1].config, GroupConfig::default());
        assert!(builders.members.is_empty());
        // A paused group remembers the limit it was paused from.
        assert_eq!((groups[2].limit, groups[2].paused_limit), (0, Some(3)));
        assert_eq!(groups[3].config.prompt, "roles/worker.md");
        // A config the yard sends as null is empty.
        assert_eq!(groups[4].config, GroupConfig::default());
        yard.answer("Groups", r#"{"result": null}"#);
        assert!(yard.client().groups().unwrap().is_empty());

        yard.answer(
            "Routes",
            r#"{"result": [
                {"id": "r-2", "stage": "draft", "type": "task", "depot": "linegit",
                 "label": "eyes", "bead_priority": 1, "originator": "any",
                 "group": "line-builder"},
                {"id": "r-3", "stage": "draft", "group": "line-builder", "when": "Weekly<80",
                 "else": [{"name": "line-missing", "when": "5h<90"}, {"name": "wait"}],
                 "now": [{"group": "line-builder", "state": "held",
                          "why": "claude's Weekly window is 91% used, the route asks under 80",
                          "resets_at": "2026-10-08T09:30:00Z"},
                         {"group": "line-missing", "state": "used_up"},
                         {"group": "wait", "state": "waits"}]},
                {"id": "r-6", "stage": "new", "label": "docs", "and_labels": ["eyes"],
                 "originator": "sam", "group": "sam-workers", "note": "sam's docs beads",
                 "depot": ""}]}"#,
        );
        let routes = yard.client().routes().unwrap();
        assert_eq!(yard.asked("Routes"), vec![json!({})]);
        assert_eq!(routes.len(), 3);
        // A route with a depot is that depot's own: the yard's defaults have
        // none, or an empty one.
        assert!(!routes[0].is_default() && routes[1].is_default() && routes[2].is_default());
        let own = &routes[0];
        assert_eq!(
            (
                own.bead_type.as_deref(),
                own.label.as_deref(),
                own.bead_priority
            ),
            (Some("task"), Some("eyes"), Some(1))
        );
        assert_eq!(own.originator.as_deref(), Some("any"));
        assert_eq!(own.links().collect::<Vec<_>>(), [("line-builder", "")]);
        // The chain is the first group then the others, each under its
        // condition as typed; `wait` is a link like the rest and ends it.
        assert_eq!(
            routes[1].links().collect::<Vec<_>>(),
            [
                ("line-builder", "Weekly<80"),
                ("line-missing", "5h<90"),
                (WAIT, "")
            ]
        );
        assert_eq!(routes[1].bead_type, None);
        // What each link would do now, by its place in the chain; a yard
        // from before it says nothing.
        assert!(routes[0].now.is_empty());
        assert_eq!(
            routes[1]
                .now
                .iter()
                .map(|link| (link.group.as_str(), link.state.as_str()))
                .collect::<Vec<_>>(),
            [
                ("line-builder", "held"),
                ("line-missing", "used_up"),
                (WAIT, "waits")
            ]
        );
        assert_eq!(routes[1].now[0].resets_at, "2026-10-08T09:30:00Z");
        assert!(routes[1].now[0].why.starts_with("claude's Weekly window"));
        assert!(routes[1].now[1].why.is_empty() && routes[1].now[1].resets_at.is_empty());
        assert_eq!(routes[2].and_labels, ["eyes"]);
        assert_eq!(routes[2].note, "sam's docs beads");
        yard.answer("Routes", r#"{"result": null}"#);
        assert!(yard.client().routes().unwrap().is_empty());

        // A yard from before the calls, or a caller that is not the
        // operator's, is told it has no such method, which the window takes
        // as a yard too old to say its groups.
        let old = Yard::start();
        assert!(matches!(
            old.client().groups(),
            Err(Error::Refused { message, .. }) if message == "no such method Groups"
        ));
        assert!(matches!(
            old.client().routes(),
            Err(Error::Refused { message, .. }) if message == "no such method Routes"
        ));
    }

    #[test]
    fn uninvite_teammate_files_with_the_user_and_answers_the_bead_and_the_ask() {
        let yard = Yard::start();
        yard.answer(
            "UninviteTeammate",
            r#"{"result": {"bead": "yd-uninvite", "ask": 83}}"#,
        );
        let filed = yard.client().uninvite_teammate("sam", "jo").unwrap();
        assert_eq!(
            yard.asked("UninviteTeammate"),
            vec![json!({"user": "sam", "actor": "jo"})]
        );
        assert_eq!(filed.bead.as_str(), "yd-uninvite");
        assert_eq!(filed.ask, 83);
    }

    /// An invite is filed with every field the form holds, and a preview
    /// with the same and `preview` true: the one answers the bead and the
    /// ask, the other the card's sentences.
    #[test]
    fn invite_teammate_files_or_previews_with_every_field() {
        let yard = Yard::start();
        let eve = Invite {
            name: "eve".into(),
            email: "eve@example.net".into(),
            role: "member".into(),
            crew_talk: true,
        };
        yard.answer(
            "InviteTeammate",
            r#"{"result": {"does": ["adds the user eve with the role member", "eve can write to the crew"]}}"#,
        );
        let preview = yard.client().invite_teammate(&eve, true, "jo").unwrap();
        assert_eq!(
            preview.does,
            [
                "adds the user eve with the role member",
                "eve can write to the crew"
            ]
        );
        assert!(preview.bead.is_empty());
        yard.answer(
            "InviteTeammate",
            r#"{"result": {"bead": "yd-invite", "ask": 100}}"#,
        );
        let filed = yard.client().invite_teammate(&eve, false, "jo").unwrap();
        assert_eq!((filed.bead.as_str(), filed.ask), ("yd-invite", 100));
        assert!(filed.does.is_empty());
        assert_eq!(
            yard.asked("InviteTeammate"),
            vec![
                json!({"name": "eve", "email": "eve@example.net", "role": "member",
                       "crew_talk": true, "preview": true, "actor": "jo"}),
                json!({"name": "eve", "email": "eve@example.net", "role": "member",
                       "crew_talk": true, "preview": false, "actor": "jo"}),
            ]
        );
    }

    #[test]
    fn device_pair_open_names_the_user_and_the_device_and_answers_the_code() {
        let yard = Yard::start();
        yard.answer(
            "DevicePairOpen",
            r#"{"result": {"user": "jo", "device": "iphone", "state": "open",
                "expires": "2026-10-30T12:30:00Z", "code": "K7QM-2XPD"}}"#,
        );
        let pairing = yard
            .client()
            .device_pair_open("jo", "iphone", "jo")
            .unwrap();
        assert_eq!(
            yard.asked("DevicePairOpen"),
            vec![json!({"user": "jo", "name": "iphone", "actor": "jo"})]
        );
        assert_eq!(pairing.user.as_str(), "jo");
        assert_eq!(pairing.device.as_str(), "iphone");
        assert_eq!(pairing.code.as_str(), "K7QM-2XPD");
        assert_eq!(pairing.expires.as_str(), "2026-10-30T12:30:00Z");
        // An opening names no QR string: the state is read for it.
        assert_eq!(pairing.qr, None);
    }

    /// The call says what docs/api.md asks, is made once whatever comes of it,
    /// a yard that replaces itself too, and what cannot be read of its answer
    /// is not quoted.
    #[test]
    fn type_session_is_asked_once() {
        let yard = Yard::start();
        let typed = |sentence| PaneKeys {
            sentence,
            program: "4711.4720".into(),
            rows: vec![String::new(), "9f86".to_string()].into(),
            keys: vec![PaneKey::Text("ls".into()), PaneKey::Key("enter".into())],
        };
        yard.answer("TypeSession", r#"{"result": {}}"#);
        let answer = yard.client().type_session("yardmaster", &typed(false));
        assert_eq!(answer.unwrap(), PaneTyped::default());
        assert_eq!(
            yard.asked("TypeSession"),
            [
                json!({"session": "yardmaster", "typing": {"kind": "key", "unlocked": true,
                "program": "4711.4720", "rows": ["", "9f86"],
                "keys": [{"text": "ls"}, {"key": "enter"}]}})
            ]
        );
        yard.answer(
            "TypeSession",
            r#"{"result": {"refused": "crew_text", "says": "by mail"}}"#,
        );
        let answer = yard.client().type_session("yardmaster", &typed(true));
        let answer = answer.unwrap();
        assert_eq!(answer.refused.as_deref(), Some("crew_text"));
        assert_eq!(answer.says.as_deref(), Some("by mail"));
        assert_eq!(yard.asked("TypeSession")[1]["typing"]["kind"], "sentence");

        yard.answer_status(
            "TypeSession",
            503,
            r#"{"error": {"code": "replacing", "message": "the yard is replacing itself"}}"#,
        );
        let answer = yard.client().type_session("yardmaster", &typed(false));
        assert!(matches!(answer, Err(Error::Refused { .. })), "{answer:?}");
        assert_eq!(yard.asked("TypeSession").len(), 3);
        yard.answer("TypeSession", r#"{"result": {"refused": ["rm -rf"]}}"#);
        let answer = yard.client().type_session("yardmaster", &typed(false));
        assert!(!answer.unwrap_err().to_string().contains("rm"));
        yard.answer_nothing("TypeSession");
        let answer = yard.client().type_session("yardmaster", &typed(false));
        assert!(crate::model::answer_lost(&answer.unwrap_err()));
        assert_eq!(yard.asked("TypeSession").len(), 5);
    }

    #[test]
    fn device_pair_state_reads_the_pairing_whole_and_no_pairing_as_none() {
        let yard = Yard::start();
        yard.answer(
            "DevicePairState",
            r#"{"result": {"user": "jo", "device": "iphone", "state": "open",
                "expires": "2026-10-30T12:30:00Z", "code": "K7QM-2XPD",
                "qr": "https://edge.example.com#K7QM-2XPD#jo/edgeyard"}}"#,
        );
        let pairing = yard.client().device_pair_state().unwrap().unwrap();
        assert_eq!(yard.asked("DevicePairState"), vec![json!({})]);
        assert_eq!(pairing.user.as_str(), "jo");
        assert_eq!(pairing.device.as_str(), "iphone");
        assert_eq!(pairing.code.as_str(), "K7QM-2XPD");
        assert_eq!(pairing.expires.as_str(), "2026-10-30T12:30:00Z");
        assert_eq!(
            pairing.qr.as_deref(),
            Some("https://edge.example.com#K7QM-2XPD#jo/edgeyard")
        );
        // No pairing open is the yard's not-found, and reads as none.
        yard.answer(
            "DevicePairState",
            r#"{"error": {"code": "not-found", "message": "an open device pairing: not found"}}"#,
        );
        assert!(yard.client().device_pair_state().unwrap().is_none());
        // Any other refusal is an error still.
        yard.answer(
            "DevicePairState",
            r#"{"error": {"code": "error", "message": "no such method DevicePairState"}}"#,
        );
        assert!(yard.client().device_pair_state().is_err());
    }

    #[test]
    fn device_pair_close_names_the_actor() {
        let yard = Yard::start();
        yard.answer(
            "DevicePairClose",
            r#"{"result": {"user": "jo", "device": "iphone", "state": "ended",
                "expires": "2026-10-30T12:30:00Z"}}"#,
        );
        yard.client().device_pair_close("jo").unwrap();
        assert_eq!(yard.asked("DevicePairClose"), vec![json!({"actor": "jo"})]);
    }

    #[test]
    fn device_pair_close_self_names_the_callers_own_user() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            // By name on the socket and at an address alike, as the yard
            // takes this call on each.
            yard.answer(
                "DevicePairCloseSelf",
                r#"{"result": {"user": "jo", "device": "watch", "state": "ended",
                    "expires": "2026-10-08T09:30:00Z"}}"#,
            );
            client.device_pair_close_self("jo").unwrap();
            assert_eq!(
                yard.asked("DevicePairCloseSelf"),
                vec![json!({"user": "jo"})],
                "{way}"
            );
            // Another user's pairing, and none, are no pairing to them.
            yard.answer(
                "DevicePairCloseSelf",
                r#"{"error": {"code": "not-found", "message": "an open device pairing: not found"}}"#,
            );
            let err = client.device_pair_close_self("jo").unwrap_err();
            assert!(err.not_found(), "{way}: {err:?}");
            // The yard went away over the call: no reply, and no word on
            // whether the pairing ended.
            yard.answer_nothing("DevicePairCloseSelf");
            let err = client.device_pair_close_self("jo").unwrap_err();
            assert!(matches!(err, Error::Down(_)), "{way}: {err:?}");
        }
    }

    #[test]
    fn session_screen_asks_by_session_and_answers_the_styled_screen() {
        let yard = Yard::start();
        yard.answer(
            "SessionScreen",
            r#"{"result": {"screen": "\u001b[1mYardr yardmaster\u001b[0m\n❯ "}}"#,
        );
        let screen = yard.client().session_screen("yardmaster").unwrap();
        assert_eq!(
            yard.asked("SessionScreen"),
            vec![json!({"session": "yardmaster"})]
        );
        assert_eq!(screen.screen, "\x1b[1mYardr yardmaster\x1b[0m\n❯ ");
    }

    #[test]
    fn session_action_asks_by_session_and_answers_the_latest_act() {
        // A yard from before the call says so, as of any method.
        let old = Yard::start();
        let err = old.client().session_action("yardmaster").unwrap_err();
        assert_eq!(err.to_string(), "no such method SessionAction");
        assert!(!err.passes());
        let yard = Yard::start();
        yard.answer(
            "SessionAction",
            r#"{"result": {"text": "Editing quota.go", "at": "2026-10-08T09:30:00Z"}}"#,
        );
        let act = yard.client().session_action("yardmaster").unwrap();
        assert_eq!(
            yard.asked("SessionAction"),
            vec![json!({"session": "yardmaster"})]
        );
        assert_eq!(act.text, "Editing quota.go");
        assert_eq!(act.at, "2026-10-08T09:30:00Z");
        // An act whose time does not read, and nothing to say.
        yard.answer("SessionAction", r#"{"result": {"text": "Running go"}}"#);
        let act = yard.client().session_action("yardmaster").unwrap();
        assert_eq!((act.text.as_str(), act.at.as_str()), ("Running go", ""));
        yard.answer("SessionAction", r#"{"result": {}}"#);
        let act = yard.client().session_action("yardmaster").unwrap();
        assert_eq!(act, SessionAction::default());
    }

    #[test]
    fn telemetry_show_asks_empty_and_answers_the_switch_the_id_and_the_next_request() {
        // A yard from before the call says so, as of any method.
        let old = Yard::start();
        let err = old.client().telemetry_show().unwrap_err();
        assert_eq!(err.to_string(), "no such method TelemetryShow");
        let yard = Yard::start();
        yard.answer(
            "TelemetryShow",
            r#"{"result": {"install_id": "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90", "telemetry": "on", "since": "2026-10-26", "sending_day": "2026-10-28", "source_days": ["2026-10-27"], "hosted": false, "request": {"api_key": "phc_write", "batch": [{"event": "yardr_daily", "distinct_id": "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90"}]}}}"#,
        );
        let preview = yard.client().telemetry_show().unwrap();
        assert_eq!(yard.asked("TelemetryShow"), vec![json!({})]);
        assert_eq!(preview.telemetry, "on");
        assert_eq!(preview.install_id, "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90");
        assert_eq!(preview.since, "2026-10-26");
        assert_eq!(preview.sending_day, "2026-10-28");
        assert_eq!(preview.source_days, ["2026-10-27"]);
        assert!(!preview.hosted);
        assert_eq!(
            preview.request.as_ref().unwrap()["batch"][0]["event"],
            json!("yardr_daily")
        );
        assert!(preview.no_batch.is_empty());
        // Off: no batch, and why; the id and the grant date are absent
        // where none was ever given.
        yard.answer(
            "TelemetryShow",
            r#"{"result": {"telemetry": "off", "sending_day": "2026-10-28", "hosted": false, "request": null, "no_batch": "off"}}"#,
        );
        let preview = yard.client().telemetry_show().unwrap();
        assert_eq!(preview.telemetry, "off");
        assert!(preview.install_id.is_empty());
        assert!(preview.since.is_empty());
        assert!(preview.source_days.is_empty());
        assert!(preview.request.is_none());
        assert_eq!(preview.no_batch, "off");
    }

    #[test]
    fn line_asks_by_depot_and_answers_flows_rules_prompts_and_crew() {
        // A yard from before the call says so, as of any method.
        let old = Yard::start();
        let err = old.client().line("yardr").unwrap_err();
        assert_eq!(err.to_string(), "no such method Line");
        let yard = Yard::start();
        yard.answer(
            "Line",
            r#"{"result": {"depot": "yardr", "kind": "git", "flows": [
              {"name": "default", "type": "", "source": "repo@abcdef0", "warnings": ["bead yd-old is stranded"], "stages": [
                {"stage": "new", "next": ["review"], "outcomes": [{"name": "done", "to": "review"}],
                 "terminal": false,
                 "route": {"id": "r-1", "scope": "yard-wide",
                   "filters": {"type": "", "labels": [], "priority": "", "originator": ""},
                   "chain": [{"name": "builders", "runner": "herdr", "kind": "claude", "model": "opus",
                     "prompt": {"path": "roles/builder.md", "source": "depot", "found": ".yardr/roles/builder.md", "text": "Build it.\n", "carriable": false, "why": "it is a relative path, read against each depot"}}],
                   "limit": 3},
                 "other_routes": [{"id": "r-2", "scope": "yard-wide",
                   "filters": {"type": "task", "labels": ["eyes"], "priority": "P0-P1", "originator": "any"},
                   "group": "reviewers"}],
                 "open": 2, "stage_file": {"path": ".yardr/flows/default/new.md", "text": "Start here.\n",
                   "digest": "d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1",
                   "prior_digest": "e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2",
                   "prior_text": "Begin here.\n",
                   "warning": ".yardr/flows/default/new.md: the ## Ask section is empty"}},
                {"stage": "run", "next": [], "terminal": false,
                 "route": {"id": "r-3", "scope": "this depot's own",
                   "filters": {"type": "", "labels": [], "priority": "", "originator": "any"},
                   "chain": [{"name": "assembly", "when": "Weekly<80", "runner": "exec", "cmd": "scripts/merge-local --fast"}],
                   "limit": 1},
                 "other_routes": [], "open": 0,
                 "stage_file": {"path": ".yardr/flows/default/run.md", "text": "Run it.\n"}},
                {"stage": "merged", "next": [], "terminal": true, "other_routes": [], "open": 0}
              ]},
              {"name": "yardr.bug", "type": "bug", "source": "store", "stages": [
                {"stage": "triage", "next": ["fixed"], "terminal": false, "other_routes": [], "open": 0,
                 "stage_file": {"path": "/home/jo/.yardr/flows/yardr.bug/triage.md", "text": "Find the cause.\n"}},
                {"stage": "fixed", "next": [], "terminal": true, "other_routes": [], "open": 0}
              ]}],
            "crew": [{"name": "yardmaster", "prompt": {"path": "/home/jo/.yardr/roles/yardmaster.md", "source": "file", "found": "/home/jo/.yardr/roles/yardmaster.md", "text": "Mind the yard.\n", "carriable": true}},
                     {"name": "signalman"}]}}"#,
        );
        let line = yard.client().line("yardr").unwrap();
        assert_eq!(yard.asked("Line"), vec![json!({"depot": "yardr"})]);
        assert_eq!(line.depot, "yardr");
        assert_eq!(line.kind, "git");
        assert_eq!(line.flows[0].source, "repo@abcdef0");
        assert_eq!(line.flows[0].warnings, ["bead yd-old is stranded"]);
        let stage = &line.flows[0].stages[0];
        assert_eq!(stage.route.as_ref().unwrap().id, "r-1");
        assert_eq!(stage.route.as_ref().unwrap().scope, "yard-wide");
        assert_eq!(stage.other_routes[0].filters.labels, ["eyes"]);
        assert_eq!(stage.other_routes[0].group, "reviewers");
        assert_eq!(
            stage.route.as_ref().unwrap().chain[0]
                .prompt
                .as_ref()
                .unwrap()
                .text,
            "Build it.\n"
        );
        let file = stage.stage_file.as_ref().unwrap();
        assert_eq!(file.text, "Start here.\n");
        // What a save needs of the file as read: its digest, the text it
        // replaced, and what the yard found wrong with it.
        assert_eq!(file.digest, "d1".repeat(32));
        assert_eq!(file.prior_digest, "e2".repeat(32));
        assert_eq!(file.prior_text, "Begin here.\n");
        assert_eq!(
            file.warning,
            ".yardr/flows/default/new.md: the ## Ask section is empty"
        );
        // A yard from before stage files were edited sends the path and
        // the text alone, which read as no digest, no prior and no warning.
        let bare = line.flows[0].stages[1].stage_file.as_ref().unwrap();
        assert_eq!(bare.text, "Run it.\n");
        assert_eq!(
            (
                &bare.digest,
                &bare.prior_digest,
                &bare.prior_text,
                &bare.warning
            ),
            (
                &String::new(),
                &String::new(),
                &String::new(),
                &String::new()
            )
        );
        assert_eq!(
            line.flows[0].stages[1].route.as_ref().unwrap().chain[0].cmd,
            "scripts/merge-local --fast"
        );
        assert_eq!(
            line.flows[0].stages[1].route.as_ref().unwrap().chain[0].when,
            "Weekly<80"
        );
        assert!(line.flows[0].stages[2].terminal);
        assert_eq!(line.flows[1].source, "store");
        assert_eq!(
            line.crew[0].prompt.as_ref().unwrap().text,
            "Mind the yard.\n"
        );
        assert!(line.crew[1].prompt.is_none());
        // A yard from before `shadows` (yardr-449y) sends none, even on the
        // store flow: it reads as none.
        assert!(line.flows.iter().all(|flow| flow.shadows.is_none()));

        // A yard that has it names the repository file a store flow stands
        // in front of, the source the repository is read at and the command
        // back; a repository flow and a
        // store flow in front of no file carry none.
        yard.answer(
            "Line",
            r#"{"result": {"depot": "yardr", "kind": "git", "flows": [
              {"name": "yardr.default", "type": "", "source": "store",
               "differs_from_repo": true,
               "shadows": {"file": ".yardr/flows/default.flow", "source": "repo@abcdef0",
                           "back": "yardr depot source yardr flow depot"},
               "stages": [{"stage": "new", "differs_from_repo": true}, {"stage": "done"}]},
              {"name": "yardr.bug", "type": "bug", "source": "store",
               "shadows": {"file": ".yardr/flows/type/bug.flow", "source": "repo (directory)",
                           "back": "yardr depot source yardr flow --type bug depot"},
               "stages": []},
              {"name": "default", "type": "task", "source": "repo@abcdef0", "stages": []},
              {"name": "scratch", "type": "train", "source": "store", "stages": []}],
              "crew": []}}"#,
        );
        let line = yard.client().line("yardr").unwrap();
        assert_eq!(
            line.flows[0].shadows,
            Some(LineShadow {
                file: ".yardr/flows/default.flow".into(),
                source: "repo@abcdef0".into(),
                back: "yardr depot source yardr flow depot".into(),
            })
        );
        assert_eq!(
            line.flows[1].shadows,
            Some(LineShadow {
                file: ".yardr/flows/type/bug.flow".into(),
                source: "repo (directory)".into(),
                back: "yardr depot source yardr flow --type bug depot".into(),
            })
        );
        assert_eq!(line.flows[2].shadows, None);
        assert_eq!(line.flows[3].shadows, None);
        // The flow and the stage that read other than the repository's say
        // so; where the key is absent they are the same.
        let differ: Vec<bool> = line.flows.iter().map(|f| f.differs_from_repo).collect();
        assert_eq!(differ, [true, false, false, false]);
        let stages = &line.flows[0].stages;
        assert_eq!(
            (stages[0].differs_from_repo, stages[1].differs_from_repo),
            (true, false)
        );
    }

    #[test]
    fn ready_stages_asks_by_type_and_reads_stage_and_group_text_whole() {
        let old = Yard::start();
        assert_eq!(
            old.client().ready_stages("ai").unwrap_err().to_string(),
            "no such method ReadyStages"
        );

        let yard = Yard::start();
        yard.answer(
            "ReadyStages",
            r#"{"result": [{"line":"starter","source":"embedded in yardr",
                "flow":"default","flow_type":"","stage":"check","type":"ai",
                "outcomes":["done","changes"],"stage_file":"Check it.\n",
                "group":{"name":"checkers","runner":"herdr","kind":"claude",
                    "prompt":"You check it.\n","cmd":"","card":true}}]}"#,
        );
        let rows = yard.client().ready_stages("ai").unwrap();
        assert_eq!(yard.asked("ReadyStages"), vec![json!({"type": "ai"})]);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].line.as_str(), rows[0].stage.as_str()),
            ("starter", "check")
        );
        assert_eq!(rows[0].stage_type, "ai");
        assert_eq!(rows[0].outcomes, ["done", "changes"]);
        assert_eq!(rows[0].stage_file, "Check it.\n");
        let group = rows[0].group.as_ref().unwrap();
        assert_eq!(
            (group.name.as_str(), group.runner.as_str()),
            ("checkers", "herdr")
        );
        assert_eq!(group.prompt, "You check it.\n");
        assert!(group.card);
    }

    /// A flow is saved in one call, by name on the socket and at an address
    /// alike: the place, the flow whole, the texts that go with it, each over
    /// what was read, and the operator, with the client's word that its person
    /// passed the gate only where it is said. A text alone goes with no flow,
    /// and a depot's own flow with no type. The yard answers the flow as it
    /// now stands, and says no in its own words, whole.
    #[test]
    fn a_depot_s_flow_is_put_by_name_over_what_was_read() {
        let digest = "d1".repeat(32);
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let flow = json!({"stages": ["new", "done"], "transitions": {"new": ["done"]},
                "terminal": ["done"], "roles": {"new": {"role": "builder"}}});
            let mut save = FlowSave {
                depot: "web".into(),
                bead_type: "design".into(),
                read: "aa-bb-cc".into(),
                flow: Some(flow.clone()),
                files: vec![
                    FlowText {
                        stage: "new".into(),
                        text: "Go.\n".into(),
                        read: digest.clone(),
                    },
                    FlowText {
                        stage: "done".into(),
                        text: "Say so.\n".into(),
                        read: String::new(),
                    },
                ],
            };
            // A yard from before the call says so, as of any method.
            let err = client.put_depot_flow(&save, "jo", true).unwrap_err();
            assert_eq!(err.to_string(), "no such method PutDepotFlow", "{way}");
            yard.answer(
                "PutDepotFlow",
                &json!({"result": {"name": "web.design", "type": "design", "source": "store",
                    "digest": "ee-ff-00", "governs": [{"depot": "web", "type": "design"}],
                    "stages": [{"stage": "new", "next": ["done"], "terminal": false,
                        "role": {"role": "builder", "max": 1, "pace": "off",
                            "for": [{"when": "label eyes", "role": "designer", "why": "it shows"}]},
                        "depot_max": 2, "depot_pace": "off"}]}})
                .to_string(),
            );
            let saved = client.put_depot_flow(&save, "jo", true).unwrap().unwrap();
            assert_eq!(
                yard.asked("PutDepotFlow").last(),
                Some(
                    &json!({"depot": "web", "type": "design", "read": "aa-bb-cc", "flow": flow,
                    "files": [{"stage": "new", "text": "Go.\n", "read": digest},
                        {"stage": "done", "text": "Say so.\n"}],
                    "actor": "jo", "weighed": true})
                ),
                "{way}"
            );
            assert_eq!(
                (saved.name.as_str(), saved.digest.as_str()),
                ("web.design", "ee-ff-00"),
                "{way}"
            );
            assert_eq!(saved.governs[0].bead_type, "design", "{way}");
            let stage = &saved.stages[0];
            assert_eq!(
                (stage.depot_max, stage.depot_pace.as_str()),
                (Some(2), "off")
            );
            // A record goes back as it came, with what this window does not
            // know of it.
            assert_eq!(
                serde_json::to_value(stage.role.as_ref().unwrap()).unwrap(),
                json!({"role": "builder", "max": 1, "pace": "off",
                    "for": [{"when": "label eyes", "role": "designer", "why": "it shows"}]}),
                "{way}"
            );
            // The texts alone, on the depot's own flow, with the client's
            // word left out where it is not said.
            save.bead_type.clear();
            save.flow = None;
            save.files.truncate(1);
            client.put_depot_flow(&save, "jo", false).unwrap();
            assert_eq!(
                yard.asked("PutDepotFlow").last(),
                Some(&json!({"depot": "web", "read": "aa-bb-cc", "actor": "jo",
                    "files": [{"stage": "new", "text": "Go.\n", "read": digest}]})),
                "{way}"
            );
            // A write is no read: a timeout on it may have saved the flow.
            assert!(!reads("PutDepotFlow"), "{way}");
            // The yard says no, in its words, whole.
            let refusal = "the flow of web is not as it was read: a pointer to a flow changed since, so nothing is saved: read the Line again";
            yard.answer(
                "PutDepotFlow",
                &json!({"error": {"code": "error", "message": refusal}}).to_string(),
            );
            let err = client.put_depot_flow(&save, "jo", true).unwrap_err();
            assert_eq!(err.to_string(), refusal, "{way}");
            // The yard went away over the call: no reply, and no word on
            // whether it wrote.
            yard.answer_nothing("PutDepotFlow");
            let err = client.put_depot_flow(&save, "jo", true).unwrap_err();
            assert!(matches!(err, Error::Down(_)), "{way}: {err:?}");
        }
    }

    /// A yard-default route is set, added or removed in its own call, by
    /// name on the socket and at an address alike: the op, the route's id
    /// (none for an add), the route to add, the chain to set and the chain
    /// as read, each where it is given, the operator, and `weighed` only
    /// where it is said. The yard answers the route as it was and as it is,
    /// and says no in its own words, whole.
    #[test]
    fn a_route_is_put_by_op_over_the_chain_it_was_read_at() {
        let read = Route {
            id: "r1".into(),
            stage: "new".into(),
            label: Some("eyes".into()),
            group: "builders".into(),
            when: "5h<90".into(),
            otherwise: vec![RouteLink {
                name: WAIT.into(),
                when: String::new(),
            }],
            ..Default::default()
        };
        // The chain as read, a part it has none of left out; the route to
        // add with its filters and no id.
        assert_eq!(
            read.chain_body(),
            json!({"group": "builders", "when": "5h<90", "else": [{"name": "wait"}]})
        );
        assert_eq!(
            read.add_body(),
            json!({"stage": "new", "label": "eyes", "group": "builders", "when": "5h<90",
                "else": [{"name": "wait"}]})
        );
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let rm = || {
                client.put_route(
                    RouteOp::Rm,
                    "r1",
                    None,
                    None,
                    Some(read.chain_body()),
                    "jo",
                    true,
                )
            };
            // A yard from before the call says so, as of any method.
            assert_eq!(
                rm().unwrap_err().to_string(),
                "no such method PutRoute",
                "{way}"
            );
            yard.answer(
                "PutRoute",
                &json!({"result": {
                    "was": {"id": "r1", "stage": "new", "group": "builders"},
                    "is": {"id": "", "stage": "", "group": ""}}})
                .to_string(),
            );
            let change = rm().unwrap();
            assert_eq!(
                yard.asked("PutRoute").last(),
                Some(&json!({"op": "rm", "id": "r1", "expect": read.chain_body(),
                    "actor": "jo", "weighed": true})),
                "{way}"
            );
            assert_eq!((change.was.id.as_str(), change.is.id.as_str()), ("r1", ""));
            // An add has no id and no expect; a set its edit.
            client
                .put_route(
                    RouteOp::Add,
                    "",
                    Some(read.add_body()),
                    None,
                    None,
                    "jo",
                    true,
                )
                .unwrap();
            assert_eq!(
                yard.asked("PutRoute").last(),
                Some(
                    &json!({"op": "add", "route": read.add_body(), "actor": "jo",
                    "weighed": true})
                ),
                "{way}"
            );
            client
                .put_route(
                    RouteOp::Set,
                    "r1",
                    None,
                    Some(json!({"else": []})),
                    Some(read.chain_body()),
                    "jo",
                    false,
                )
                .unwrap();
            assert_eq!(
                yard.asked("PutRoute").last(),
                Some(&json!({"op": "set", "id": "r1", "edit": {"else": []},
                    "expect": read.chain_body(), "actor": "jo"})),
                "{way}"
            );
            // A write is no read: a timeout on it may have changed the route.
            assert!(!reads("PutRoute"), "{way}");
            let refusal = "route r1 is builders, not workers: it changed since it was read. Nothing was written.";
            yard.answer(
                "PutRoute",
                &json!({"error": {"code": "error", "message": refusal}}).to_string(),
            );
            assert_eq!(rm().unwrap_err().to_string(), refusal, "{way}");
        }
    }

    /// `PutCrewSettings` with no `expect` is the plan; the save gives the
    /// plan's answer back whole, what this window does not know of it
    /// included.
    #[test]
    fn a_crew_members_switch_is_planned_then_saved_as_it_was_planned() {
        let yard = Yard::start();
        let client = yard.client();
        let was = json!({"kind": "claude", "model": "opus", "args": ["--skip"], "preset": "",
            "logins": [{"user": "", "way": "program", "account": ""}], "newer": 1});
        let is = json!({"kind": "codex", "model": "", "args": null, "logins": null});
        yard.answer(
            "PutCrewSettings",
            &json!({"result": {"was": was, "is": is, "switch": null}}).to_string(),
        );
        let set = [("kind", "codex")];
        let plan = client
            .put_crew_settings(
                "yardmaster",
                &set,
                &[],
                Some("full access"),
                None,
                "jo",
                false,
            )
            .unwrap();
        assert_eq!(
            yard.asked("PutCrewSettings").last(),
            Some(
                &json!({"crew": "yardmaster", "actor": "jo", "set": {"kind": "codex"},
                "preset": "full access"})
            )
        );
        assert_eq!(plan.was.logins[0].way, "program");
        assert!(plan.is.args.is_empty() && plan.is.logins.is_empty());
        assert_eq!((plan.is.kind.as_str(), &plan.switch), ("codex", &None));
        assert_eq!(plan.expect, json!({"was": was, "is": is}));
        client
            .put_crew_settings(
                "yardmaster",
                &[],
                &["model"],
                None,
                Some(&plan.expect),
                "jo",
                true,
            )
            .unwrap();
        assert_eq!(
            yard.asked("PutCrewSettings").last(),
            Some(
                &json!({"crew": "yardmaster", "actor": "jo", "unset": ["model"],
                "expect": {"was": was, "is": is}, "weighed": true})
            )
        );
    }

    /// A group's settings are written in their own call, by name on the
    /// socket and at an address alike: the group, its limit with the one it
    /// was read at, the operator, and the keys to set and unset with their
    /// read values only where the call changes them, `weighed` only where it
    /// is said. The yard answers the group as it was and as it is, and says
    /// no in its own words, whole.
    #[test]
    fn a_groups_settings_are_put_by_name_over_what_was_read() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            // A yard from before the call says so, as of any method.
            let err = client
                .put_group_settings(
                    "workers",
                    &[],
                    &[],
                    Some(0),
                    json!({"limit": 2}),
                    "jo",
                    false,
                )
                .unwrap_err();
            assert_eq!(err.to_string(), "no such method PutGroupSettings", "{way}");
            yard.answer(
                "PutGroupSettings",
                &json!({"result": {
                    "was": {"name": "workers", "runner": "herdr", "config": {"kind": "codex"},
                            "limit": 2},
                    "is": {"name": "workers", "runner": "herdr", "config": {"kind": "codex"},
                           "limit": 0}}})
                .to_string(),
            );
            // A limit alone: no keys, no word that it was weighed.
            let change = client
                .put_group_settings(
                    "workers",
                    &[],
                    &[],
                    Some(0),
                    json!({"limit": 2}),
                    "jo",
                    false,
                )
                .unwrap();
            assert_eq!(
                yard.asked("PutGroupSettings").last(),
                Some(
                    &json!({"group": "workers", "limit": 0, "expect": {"limit": 2},
                    "actor": "jo"})
                ),
                "{way}"
            );
            assert_eq!((change.was.limit, change.is.limit), (2, 0), "{way}");
            assert_eq!(change.is.name, "workers", "{way}");
            // Keys set and unset go with their read values, and the word.
            client
                .put_group_settings(
                    "workers",
                    &[("model", "gpt-6")],
                    &["effort"],
                    None,
                    json!({"model": "gpt-5.5", "effort": "high"}),
                    "jo",
                    true,
                )
                .unwrap();
            assert_eq!(
                yard.asked("PutGroupSettings").last(),
                Some(&json!({"group": "workers", "set": {"model": "gpt-6"},
                    "unset": ["effort"], "expect": {"model": "gpt-5.5", "effort": "high"},
                    "actor": "jo", "weighed": true})),
                "{way}"
            );
            // A write is no read: a timeout on it may have changed the group.
            assert!(!reads("PutGroupSettings"), "{way}");
            let refusal = "group workers has limit 3, not 2: it changed since it was read. Nothing was written.";
            yard.answer(
                "PutGroupSettings",
                &json!({"error": {"code": "error", "message": refusal}}).to_string(),
            );
            let err = client
                .put_group_settings(
                    "workers",
                    &[],
                    &[],
                    Some(0),
                    json!({"limit": 2}),
                    "jo",
                    false,
                )
                .unwrap_err();
            assert_eq!(err.to_string(), refusal, "{way}");
        }
    }

    /// A prompt is written in its own call, by name on the socket and at an
    /// address alike: the depot a group's was read for, the one of group and
    /// crew member that is named (the other is left out), the text whole,
    /// the digest it was read at and the operator, with the client's word
    /// that its person passed the gate only where it is said. The yard
    /// answers the prompt as it now stands with the file it kept the old
    /// text in, and says no in its own words, whole.
    #[test]
    fn a_prompt_is_put_by_name_over_the_digest_it_was_read_at() {
        let digest = "c3".repeat(32);
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            // A yard from before the call says so, as of any method.
            let err = client
                .put_prompt("notes", "keepers", "", "Keep.\n", &digest, "jo", true)
                .unwrap_err();
            assert_eq!(err.to_string(), "no such method PutPrompt", "{way}");
            yard.answer(
                "PutPrompt",
                &json!({"result": {
                    "path": "/home/jo/.yardr/roles/keepers.26.md", "source": "file",
                    "found": "/home/jo/.yardr/roles/keepers.26.md", "text": "Keep.\n",
                    "digest": "26".repeat(32),
                    "prior_path": "/home/jo/.yardr/roles/keepers.c3.md",
                    "prior_digest": digest, "carriable": true}})
                .to_string(),
            );
            let prompt = client
                .put_prompt("notes", "keepers", "", "Keep.\n", &digest, "jo", true)
                .unwrap();
            assert_eq!(
                yard.asked("PutPrompt").last(),
                Some(
                    &json!({"depot": "notes", "group": "keepers", "text": "Keep.\n",
                    "expect_digest": digest, "actor": "jo", "weighed": true})
                ),
                "{way}"
            );
            assert_eq!(prompt.path, "/home/jo/.yardr/roles/keepers.26.md", "{way}");
            assert_eq!(prompt.digest, "26".repeat(32), "{way}");
            assert_eq!(
                prompt.prior_path, "/home/jo/.yardr/roles/keepers.c3.md",
                "{way}"
            );
            assert_eq!(prompt.prior_digest, digest, "{way}");
            // A crew member is named in the place of the group, with no
            // depot, and the client's word is left out where it is not said.
            client
                .put_prompt("", "", "jo", "Keep.\n", &digest, "jo", false)
                .unwrap();
            assert_eq!(
                yard.asked("PutPrompt").last(),
                Some(&json!({"crew": "jo", "text": "Keep.\n",
                    "expect_digest": digest, "actor": "jo"})),
                "{way}"
            );
            // A read of the line names no prior: those fields stay empty.
            let read: LinePrompt = serde_json::from_str(r#"{"path": "roles/a.md"}"#).unwrap();
            assert_eq!(
                (read.prior_path.as_str(), read.prior_digest.as_str()),
                ("", "")
            );
            // A write is no read: a timeout on it may have written the prompt.
            assert!(!reads("PutPrompt"), "{way}");
            // The yard says no, in its words, whole.
            let refusal = "group keepers: its prompt roles/keepers.md holds sha256 7c9e41, not the c3c3c3 it was read as: it changed since it was read";
            yard.answer(
                "PutPrompt",
                &json!({"error": {"code": "error", "message": refusal}}).to_string(),
            );
            assert_eq!(
                client
                    .put_prompt("notes", "keepers", "", "Keep.\n", &digest, "jo", true)
                    .unwrap_err()
                    .to_string(),
                refusal,
                "{way}"
            );
            // The yard went away over the call: no reply, and no word on
            // whether it wrote.
            yard.answer_nothing("PutPrompt");
            let err = client
                .put_prompt("notes", "keepers", "", "Keep.\n", &digest, "jo", true)
                .unwrap_err();
            assert!(matches!(err, Error::Down(_)), "{way}: {err:?}");
        }
    }

    /// A bead's text is changed over the one it was read with, by name on the
    /// socket and at an address alike: `over` goes to the byte, and where it is
    /// empty too, since the yard checks nothing without it.
    #[test]
    fn a_bead_is_reworded_over_the_text_it_was_read_with() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let refusal = r#"unknown argument "over""#;
            yard.answer(
                "RewordBead",
                &json!({"error": {"code": "error", "message": refusal}}).to_string(),
            );
            let err = client.reword_bead("yd-1", "New.\n", "", "jo").unwrap_err();
            assert_eq!(err.to_string(), refusal, "{way}");
            assert_eq!(
                yard.asked("RewordBead").last(),
                Some(&json!({"bead": "yd-1", "body": "New.\n", "over": "", "actor": "jo"})),
                "{way}"
            );
            yard.answer(
                "RewordBead",
                r#"{"result": {"bead": {"id": "yd-1", "title": "One", "body": "New."}, "changed": true}}"#,
            );
            let bead = client
                .reword_bead("yd-1", "New.\n", "Old.\r\n ", "jo")
                .unwrap();
            assert_eq!(bead.body, "New.", "{way}");
            assert_eq!(
                yard.asked("RewordBead").last().unwrap()["over"],
                "Old.\r\n ",
                "{way}"
            );
            // A timeout on it may have changed the text.
            assert!(!reads("RewordBead"), "{way}");
            yard.answer_nothing("RewordBead");
            let err = client
                .reword_bead("yd-1", "New.\n", "Old.", "jo")
                .unwrap_err();
            assert!(matches!(err, Error::Down(_)), "{way}: {err:?}");
        }
    }

    /// A bead is filed in its own call, by name on the socket and at an
    /// address alike: the title, the body, the project that names the depot
    /// and the person it is filed for, and no word of a gate, since filing
    /// weighs nothing. The yard answers the bead it filed, and says no in its
    /// own words, whole; a call that got no answer may have filed it.
    #[test]
    fn a_bead_is_filed_by_title_and_body_in_the_depot_a_project_names() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            // A yard from before the call says so, as of any method.
            let err = client.file_bead("A", "B", "yardr", "jo").unwrap_err();
            assert_eq!(err.to_string(), "no such method FileBead", "{way}");
            yard.answer(
                "FileBead",
                &json!({"result": {
                    "id": "yd-role", "title": ".yardr/roles/builder.md: update the role file",
                    "body": "Replace it.\n", "type": "task", "stage": "new", "status": "open",
                    "priority": 2, "depot": "yardr", "labels": [],
                    "created_by": "jo", "originator": "jo"}})
                .to_string(),
            );
            let bead = client
                .file_bead(
                    ".yardr/roles/builder.md: update the role file",
                    "Replace it.\n",
                    "yardr",
                    "jo",
                )
                .unwrap();
            assert_eq!(
                yard.asked("FileBead").last(),
                Some(&json!({
                    "title": ".yardr/roles/builder.md: update the role file",
                    "body": "Replace it.\n", "project": "yardr", "actor": "jo"})),
                "{way}"
            );
            assert_eq!(
                (bead.id.as_str(), bead.stage.as_str(), bead.body.as_str()),
                ("yd-role", "new", "Replace it.\n"),
                "{way}"
            );
            // A write is no read: a timeout on it may have filed the bead.
            assert!(!reads("FileBead"), "{way}");
            // The yard says no, in its words, whole.
            let refusal = "I don't know which of your projects this belongs to. Your projects are: notes, yardr. Tell me which one you mean, and I'll file it there";
            yard.answer(
                "FileBead",
                &json!({"error": {"code": "error", "message": refusal}}).to_string(),
            );
            assert_eq!(
                client
                    .file_bead("A", "B", "storage", "jo")
                    .unwrap_err()
                    .to_string(),
                refusal,
                "{way}"
            );
            // The yard went away over the call: no reply, and no word on
            // whether it filed.
            yard.answer_nothing("FileBead");
            let err = client.file_bead("A", "B", "yardr", "jo").unwrap_err();
            assert!(matches!(err, Error::Down(_)), "{way}: {err:?}");
        }
    }

    /// A file of a depot's repository is read and saved by one call: with no
    /// text it reads, and answers the commit the file was read at, or that
    /// there is no such file; with one it saves over that commit, for the
    /// operator, with the client's word that its person passed the gate only
    /// where it is said.
    #[test]
    fn a_depot_s_file_is_read_and_saved_over_the_commit_it_was_read_at() {
        let (path, at) = (".yardr/flows/default/new.md", "4f".repeat(20));
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let save =
                |weighed: bool| client.save_depot_file("yardr", path, "", &at, "jo", weighed);
            // A yard from before the call says so, as of any method.
            for err in [
                client.depot_file("yardr", path).unwrap_err(),
                save(true).unwrap_err(),
            ] {
                assert_eq!(err.to_string(), "no such method DepotFile", "{way}");
            }
            yard.answer(
                "DepotFile",
                &json!({"result": {"path": path, "text": "For {{operator}}.\n",
                    "found": true, "commit": at}})
                .to_string(),
            );
            let file = client.depot_file("yardr", path).unwrap();
            assert_eq!(
                yard.asked("DepotFile").last(),
                Some(&json!({"depot": "yardr", "path": path})),
                "{way}"
            );
            assert_eq!(
                (file.text.as_str(), file.found, &file.commit),
                ("For {{operator}}.\n", true, &at),
                "{way}"
            );
            yard.answer(
                "DepotFile",
                &json!({"result": {"path": path, "commit": at, "base": "main",
                    "pushed_to": "origin", "behind": true, "warning": "the checkout is not clean"}})
                .to_string(),
            );
            // An empty text is a text, and is sent as one.
            let saved = save(true).unwrap();
            assert_eq!(
                yard.asked("DepotFile").last(),
                Some(
                    &json!({"depot": "yardr", "path": path, "text": "", "read_at": at,
                    "actor": "jo", "weighed": true})
                ),
                "{way}"
            );
            assert_eq!(
                (saved.base.as_str(), saved.pushed_to.as_str(), saved.behind),
                ("main", "origin", true),
                "{way}"
            );
            assert_eq!(saved.warning, "the checkout is not clean", "{way}");
            // Fields the yard leaves out read as empty.
            yard.answer(
                "DepotFile",
                &json!({"result": {"path": path, "commit": at, "base": "main", "behind": false}})
                    .to_string(),
            );
            let bare = save(false).unwrap();
            assert_eq!(
                yard.asked("DepotFile").last().unwrap()["weighed"],
                Value::Null
            );
            assert!(
                bare.pushed_to.is_empty() && bare.warning.is_empty(),
                "{way}"
            );
            // The call saves, so a timeout on it may have saved the file.
            assert!(!reads("DepotFile"), "{way}");
        }
    }

    #[test]
    fn telemetry_set_names_on_and_the_operator_and_answers_the_switch() {
        // A yard from before the call says so, as of any method.
        let old = Yard::start();
        let err = old.client().telemetry_set(true, "jo").unwrap_err();
        assert_eq!(err.to_string(), "no such method TelemetrySet");
        let yard = Yard::start();
        yard.answer(
            "TelemetrySet",
            r#"{"result": {"telemetry": "on", "changed": true, "install_id": "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90", "since": "2026-10-28", "eligible_from": "2026-10-29", "endpoint": "https://eu.i.posthog.com/batch/"}}"#,
        );
        let change = yard.client().telemetry_set(true, "jo").unwrap();
        assert_eq!(
            yard.asked("TelemetrySet"),
            vec![json!({"on": true, "actor": "jo"})]
        );
        assert_eq!(change.telemetry, "on");
        assert!(change.changed);
        assert_eq!(change.install_id, "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90");
        assert_eq!(change.since, "2026-10-28");
        assert_eq!(change.eligible_from, "2026-10-29");
        assert_eq!(change.endpoint, "https://eu.i.posthog.com/batch/");
        // Off names false: only an explicit true turns on.
        yard.answer(
            "TelemetrySet",
            r#"{"result": {"telemetry": "off", "changed": true, "install_id": "3f6d1c2e-9a4b-4e7a-b5c1-2d8f0a6e4b90", "endpoint": "https://eu.i.posthog.com/batch/"}}"#,
        );
        let change = yard.client().telemetry_set(false, "jo").unwrap();
        assert_eq!(
            yard.asked("TelemetrySet").last(),
            Some(&json!({"on": false, "actor": "jo"}))
        );
        assert_eq!(change.telemetry, "off");
    }

    #[test]
    fn set_switch_names_the_key_and_weighs_only_where_asked() {
        // A yard from before the call says so, as of any method.
        let old = Yard::start();
        let err = old
            .client()
            .set_switch("shell_cards", true, "jo", true)
            .unwrap_err();
        assert_eq!(err.to_string(), "no such method SetSwitch");
        let yard = Yard::start();
        yard.answer(
            "SetSwitch",
            r#"{"result": {"key": "shell_cards", "was": false, "is": true}}"#,
        );
        let change = yard
            .client()
            .set_switch("shell_cards", true, "jo", true)
            .unwrap();
        assert_eq!(
            change,
            SwitchChange {
                key: "shell_cards".into(),
                was: false,
                is: true
            }
        );
        // Off is sent with no `weighed` at all, not `false`.
        yard.answer(
            "SetSwitch",
            r#"{"result": {"key": "shell_cards", "was": true, "is": false}}"#,
        );
        let change = yard
            .client()
            .set_switch("shell_cards", false, "jo", false)
            .unwrap();
        assert!(change.was && !change.is);
        assert_eq!(
            yard.asked("SetSwitch"),
            vec![
                json!({"key": "shell_cards", "on": true, "actor": "jo", "weighed": true}),
                json!({"key": "shell_cards", "on": false, "actor": "jo"}),
            ]
        );
    }

    #[test]
    fn null_where_a_list_is_promised_is_the_empty_list() {
        let yard = Yard::start();
        yard.answer("Crew", r#"{"result": null}"#);
        assert_eq!(yard.client().crew().unwrap(), vec![]);
        yard.answer("Conversation", r#"{}"#);
        assert_eq!(
            yard.client().conversation("jo", "yardmaster", 0).unwrap(),
            vec![]
        );
        yard.answer("Peers", r#"{"result": [{"name": "north", "send": null, "receive": null, "said": {"roster": null, "at": "2026-10-08T09:30:00Z"}}]}"#);
        let peers = yard.client().peers().unwrap();
        assert_eq!(peers[0].send, Vec::<String>::new());
        assert_eq!(peers[0].said.as_ref().unwrap().roster, vec![]);
        yard.answer(
            "UserInbox",
            r#"{"result": {"mail": null, "unread": 0, "last": 0, "from": null}}"#,
        );
        assert_eq!(yard.client().user_inbox("jo", 1).unwrap(), Inbox::default());
    }

    #[test]
    fn peers_with_the_roster() {
        let yard = Yard::start();
        yard.answer(
            "Peers",
            r#"{"result": [
                {"name": "north", "send": ["mail"], "receive": ["mail"], "key": "k",
                 "trust": {"jo": "jo"},
                 "said": {"roster": [{"name": "clerk", "kind": "crew", "role": "Keeps the books", "mail": true}], "at": "2026-10-08T09:30:00Z"}},
                {"name": "south", "send": [], "receive": []}
            ]}"#,
        );
        let peers = yard.client().peers().unwrap();
        assert_eq!(peers[0].name, "north");
        assert_eq!(peers[0].send, vec!["mail"]);
        assert_eq!(
            peers[0].said.as_ref().unwrap().roster,
            vec![RosterEntry {
                name: "clerk".into(),
                kind: "crew".into(),
                role: "Keeps the books".into(),
                mail: true
            }]
        );
        assert_eq!(peers[1].said, None);
        // Whom the link trusts as a user of this yard; nobody when absent.
        assert_eq!(
            peers[0].trust,
            [("jo".to_string(), "jo".to_string())].into()
        );
        assert!(peers[1].trust.is_empty());
    }

    #[test]
    fn user_inbox() {
        let yard = Yard::start();
        yard.answer(
            "UserInbox",
            r#"{"result": {"mail": [{"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": false}],
                "unread": 1, "last": 12, "from": ["yardmaster"]}}"#,
        );
        let inbox = yard.client().user_inbox("jo", 10).unwrap();
        assert_eq!(
            yard.asked("UserInbox"),
            vec![json!({"name": "jo", "limit": 10})]
        );
        assert_eq!(
            (inbox.unread, inbox.last, inbox.from),
            (1, 12, vec!["yardmaster".to_string()])
        );
        assert_eq!(inbox.mail[0].seq, 12);
        assert_eq!(inbox.mail[0].from, "yardmaster");
        assert!(!inbox.mail[0].read);
    }

    #[test]
    fn ack_user_inbox_answers_nothing() {
        let yard = Yard::start();
        yard.answer("AckUserInbox", "{}");
        yard.client().ack_user_inbox("jo", 12).unwrap();
        assert_eq!(
            yard.asked("AckUserInbox"),
            vec![json!({"name": "jo", "through": 12})]
        );
    }

    #[test]
    fn user_notifications_and_ack() {
        let yard = Yard::start();
        yard.answer(
            "UserNotifications",
            r#"{"result": {"notifications": [
                {"seq": 10, "at": "2026-10-08T09:30:00Z", "kind": "created", "bead": "yd-shed",
                 "text": "yd-shed created (all) by yardmaster", "read": false},
                {"seq": 11, "kind": "noted", "text": "yd-shed noted", "read": true}
            ], "unread": 1, "last": 10}}"#,
        );
        let notifications = yard.client().user_notifications("jo", 0).unwrap();
        assert_eq!(
            yard.asked("UserNotifications"),
            vec![json!({"name": "jo", "limit": 0})]
        );
        assert_eq!((notifications.unread, notifications.last), (1, 10));
        assert_eq!(notifications.notifications.len(), 2);
        assert_eq!(
            notifications.notifications[0],
            Notification {
                seq: 10,
                at: "2026-10-08T09:30:00Z".into(),
                kind: "created".into(),
                bead: "yd-shed".into(),
                text: "yd-shed created (all) by yardmaster".into(),
                read: false,
            }
        );
        // The bead is absent when the event is about none.
        assert_eq!(notifications.notifications[1].bead, "");
        assert!(notifications.notifications[1].read);

        yard.answer("AckUserNotifications", "{}");
        yard.client().ack_user_notifications("jo", 10).unwrap();
        assert_eq!(
            yard.asked("AckUserNotifications"),
            vec![json!({"name": "jo", "through": 10})]
        );
    }

    /// `UserOpenAsks` answers the open rows and no history, which is none
    /// and not an empty one. A yard from before it refuses it as a method it
    /// has not, and the queue is read whole there, for that call alone: the
    /// words are matched whole with their code, as the edge matches them,
    /// so any other refusal comes back as it stands with no second read.
    #[test]
    fn user_open_asks_reads_the_open_rows_and_falls_back_on_the_yards_whole_words_only() {
        let yard = Yard::start();
        let open = r#"[{"bead": "yd-links", "bead_title": "Move the links", "topic": "topic:linear-out",
            "ask": 3, "question": "Move the links now?", "asker": "yardmaster",
            "since": "2026-10-08T09:30:00Z"}]"#;
        let decided = r#"[{"bead": "yd-links", "bead_title": "Move the links", "topic": "",
            "ask": 6, "question": "Send them to build?", "asker": "yardmaster",
            "since": "2026-10-07T09:30:00Z", "state": "answered", "option": 1}]"#;

        // The open rows, by the name: a history sent beside them, which the
        // call does not promise, is not taken for one asked for.
        yard.answer(
            "UserOpenAsks",
            &format!(r#"{{"result": {{"open": {open}, "decided": {decided}}}}}"#),
        );
        let queue = yard.client().user_open_asks("jo").unwrap();
        assert_eq!(yard.asked("UserOpenAsks"), vec![json!({"name": "jo"})]);
        assert_eq!(queue.open.len(), 1);
        assert_eq!(queue.open[0].question, "Move the links now?");
        assert_eq!(queue.decided, None);
        assert!(yard.asked("UserAsks").is_empty());
        // No open ask at all is an empty queue, with no history still.
        yard.answer("UserOpenAsks", r#"{"result": {"open": null}}"#);
        assert_eq!(
            yard.client().user_open_asks("jo").unwrap(),
            OpenQueue::default()
        );
        assert!(yard.asked("UserAsks").is_empty());

        // A yard from before the call: its words and its code, whole. The
        // queue is read whole instead and says its history, empty or not;
        // nothing is kept of the yard being old, so the next read asks again.
        yard.answer(
            "UserOpenAsks",
            r#"{"error": {"code": "error", "message": "no such method UserOpenAsks"}}"#,
        );
        yard.answer(
            "UserAsks",
            &format!(r#"{{"result": {{"open": {open}, "decided": {decided}}}}}"#),
        );
        for read in 1..=2 {
            let queue = yard.client().user_open_asks("jo").unwrap();
            assert_eq!(queue.open.len(), 1);
            assert_eq!(queue.decided.as_ref().map(Vec::len), Some(1));
            assert_eq!(queue.decided.unwrap()[0].state, "answered");
            assert_eq!(yard.asked("UserAsks").len(), read);
        }
        assert_eq!(yard.asked("UserAsks")[0], json!({"name": "jo"}));
        yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        let queue = yard.client().user_open_asks("jo").unwrap();
        assert_eq!(
            queue.decided,
            Some(Vec::new()),
            "whole, and nothing decided"
        );

        // Any other refusal is the read's own: it comes back as the yard
        // said it, and the whole queue is not read in its place.
        let whole = yard.asked("UserAsks").len();
        for (code, message) in [
            ("error", "no such method UserOpenAsks: gone"),
            ("error", "no such method UserOpenAsksX"),
            ("error", "no such method UserAsks"),
            (
                "error",
                "this device calls as jo: \"name\" is jo or left out, not kim",
            ),
            ("not-found", "no such method UserOpenAsks"),
            ("not-found", "user: not found"),
        ] {
            yard.answer(
                "UserOpenAsks",
                &json!({"error": {"code": code, "message": message}}).to_string(),
            );
            let Err(Error::Refused {
                code: said,
                message: words,
            }) = yard.client().user_open_asks("jo")
            else {
                panic!("{code} {message}: not a refusal");
            };
            assert_eq!((said.as_str(), words.as_str()), (code, message));
            assert_eq!(yard.asked("UserAsks").len(), whole, "{message}");
        }
        // Nor does an answer that cannot be read.
        yard.answer("UserOpenAsks", r#"{"result": [7]}"#);
        assert!(matches!(
            yard.client().user_open_asks("jo"),
            Err(Error::Protocol(_))
        ));
        assert_eq!(yard.asked("UserAsks").len(), whole);
        // The whole read of an old yard is itself refused: that refusal is
        // what comes back.
        yard.answer(
            "UserOpenAsks",
            r#"{"error": {"code": "error", "message": "no such method UserOpenAsks"}}"#,
        );
        yard.answer(
            "UserAsks",
            r#"{"error": {"code": "error", "message": "queue: unreadable"}}"#,
        );
        assert!(matches!(
            yard.client().user_open_asks("jo"),
            Err(Error::Refused { message, .. }) if message == "queue: unreadable"
        ));
    }

    #[test]
    fn user_asks_open_oldest_first_with_what_was_decided() {
        let yard = Yard::start();
        yard.answer(
            "UserAsks",
            r#"{"result": {"open": [
                {"bead": "yd-links", "bead_title": "Move the links", "topic": "topic:linear-out",
                 "ask": 3, "question": "Move the links now?", "asker": "yardmaster",
                 "since": "2026-10-08T09:30:00Z",
                 "identity": {"source": "talk", "sender": "U999", "held": 2},
                 "weight": [{"class": "outside", "line": "lets the yard change something outside it: crew member yardmaster may call send of google-mail (an update)"}],
                 "follows": null},
                {"bead": "yd-greet", "bead_title": "The greeting", "topic": "",
                 "ask": 5, "question": "What tone?", "asker": "yardmaster",
                 "since": "2026-10-09T09:30:00Z",
                 "default": [2], "default_at": "2026-10-09T13:30:00Z",
                 "follows": [{"ask": 7, "option": 2, "command": "yardr role set greeter warm",
                   "argv": ["role", "set", "greeter", "warm"], "does": ["sets the greeter's tone"],
                   "weight": [{"class": "code", "line": "changes what an agent is told"}]}]}
            ], "decided": [
                {"bead": "yd-links", "bead_title": "Move the links", "topic": "topic:linear-out",
                 "ask": 6, "question": "Send them to build?", "asker": "yardmaster",
                 "since": "2026-10-07T09:30:00Z", "state": "answered",
                 "option": 1, "option_label": "Send them", "words": "tonight",
                 "delivered": [141, 142],
                 "default": [1], "default_at": "2026-10-07T13:30:00Z",
                 "by_default": true, "answered_at": "2026-10-07T13:40:00Z",
                 "weight": [{"class": "trust", "line": "widens who the yard listens to: user kim"}]},
                {"bead": "yd-greet", "bead_title": "The greeting", "topic": "",
                 "ask": 12, "question": "Build the cleanup?", "asker": "assembly",
                 "since": "2026-10-06T09:30:00Z", "state": "put aside",
                 "return_at": "2026-10-10T09:30:00Z", "delivered": null},
                {"bead": "yd-links", "bead_title": "Move the links", "topic": "topic:linear-out",
                 "ask": 68, "question": "Which of the findings get fixed?", "asker": "yardmaster",
                 "since": "2026-10-08T09:30:00Z", "state": "answered",
                 "option": 1, "option_label": "The race in the queue",
                 "several": true, "recommended": [1, 3], "picks": [1, 3],
                 "pick_labels": ["The race in the queue", "The slow test"]}
            ]}}"#,
        );
        let asks = yard.client().user_asks("jo").unwrap();
        assert_eq!(yard.asked("UserAsks"), vec![json!({"name": "jo"})]);
        assert_eq!(asks.open.len(), 2);
        assert_eq!(
            (asks.open[0].bead.as_str(), asks.open[0].ask),
            ("yd-links", 3)
        );
        assert_eq!(asks.open[0].topic, "topic:linear-out");
        assert_eq!(asks.open[1].topic, "");
        assert_eq!(asks.decided.len(), 3);
        assert_eq!(
            (
                asks.decided[0].state.as_str(),
                asks.decided[0].option,
                asks.decided[0].option_label.as_str()
            ),
            ("answered", 1, "Send them")
        );
        assert_eq!(asks.decided[1].return_at, "2026-10-10T09:30:00Z");
        // The card's weight, one entry a class; absent on a routine card.
        assert_eq!(asks.open[0].weight.len(), 1);
        assert_eq!(asks.open[0].weight[0].class, "outside");
        assert!(
            asks.open[0].weight[0]
                .line
                .starts_with("lets the yard change")
        );
        assert!(asks.open[1].weight.is_empty());
        // A card's follow-ons, in the order they run, each with the option
        // whose pick runs it; none where the yard sends none or null.
        assert!(asks.open[0].follows.is_empty());
        let follow = &asks.open[1].follows[0];
        assert_eq!((follow.ask, follow.option), (7, 2));
        assert_eq!(follow.line(), "yardr role set greeter warm");
        assert_eq!(follow.does, ["sets the greeter's tone"]);
        assert_eq!(follow.weight[0].class, "code");
        assert_eq!(asks.decided[0].weight.len(), 1);
        assert_eq!(asks.decided[0].weight[0].class, "trust");
        assert!(asks.decided[1].weight.is_empty());
        // What a mapping ask maps; absent on any other ask.
        let identity = asks.open[0].identity.as_ref().unwrap();
        assert_eq!(
            (identity.source.as_str(), identity.sender.as_str()),
            ("talk", "U999")
        );
        assert!(asks.open[1].identity.is_none());
        // How many deliveries wait on the card, and the hook events a pick
        // released: none where the yard says none, and `null` is none.
        assert_eq!(identity.held, 2);
        assert_eq!(asks.decided[0].delivered, vec![141, 142]);
        assert_eq!(asks.decided[1].delivered, Vec::<u64>::new());
        // An answer of several picks names each with its label, `option`
        // the first; one pick, as an older yard's every answer, has none.
        assert_eq!(asks.decided[2].picks, [1, 3]);
        assert_eq!(
            asks.decided[2].pick_labels,
            ["The race in the queue", "The slow test"]
        );
        assert_eq!(asks.decided[2].option, 1);
        assert_eq!(asks.decided[0].picks, Vec::<u64>::new());
        assert_eq!(asks.decided[0].pick_labels, Vec::<String>::new());
        // An ask's default: what the yard takes and when, and whether it
        // took it and when; a row without them, as an older yard's every
        // row, names none.
        assert_eq!(
            (
                asks.open[1].default.as_slice(),
                asks.open[1].default_at.as_str()
            ),
            (&[2][..], "2026-10-09T13:30:00Z")
        );
        assert_eq!(
            (
                asks.open[0].default.as_slice(),
                asks.open[0].default_at.as_str()
            ),
            (&[][..], "")
        );
        let taken = &asks.decided[0];
        assert_eq!(
            (
                taken.default.as_slice(),
                taken.default_at.as_str(),
                taken.by_default,
                taken.answered_at.as_str()
            ),
            (
                &[1][..],
                "2026-10-07T13:30:00Z",
                true,
                "2026-10-07T13:40:00Z"
            )
        );
        let plain = &asks.decided[1];
        assert_eq!(
            (
                plain.default.len(),
                plain.default_at.as_str(),
                plain.by_default,
                plain.answered_at.as_str()
            ),
            (0, "", false, "")
        );
    }

    /// `Waiting` asks for the user by name alone, and reads its rows as
    /// docs/api.md shows them: the moves a row offers in the yard's words,
    /// the revision a move is made from, and a flow that does not resolve
    /// as a row with no move.
    #[test]
    fn waiting_lists_the_parked_beads_with_the_moves_the_yard_offers() {
        let yard = Yard::start();
        yard.answer(
            "Waiting",
            r#"{"result": [
                {"bead": "yd-notes", "title": "Publish the release notes", "depot": "yard",
                 "stage": "proof", "group": "elders", "since": "2026-10-08T09:30:00Z",
                 "revision": "01KJ8W3C5T0E9XRQ2NAM4PBD7F",
                 "actions": [
                    {"kind": "done", "label": "done: finish as published (closes the bead)",
                     "outcome": "done", "to": "published", "terminal": true},
                    {"kind": "done", "label": "changes: send back to draft (note required)",
                     "outcome": "changes", "to": "draft", "note_required": true}]},
                {"bead": "yd-fares", "title": "Take the new fares live", "stage": "ready",
                 "group": "people", "since": "2026-10-09T09:30:00Z", "revision": "01KJ9",
                 "actions": [{"kind": "advance", "label": "Move to build", "to": "build"}],
                 "template_error": "the stage's ask template does not parse"},
                {"bead": "yd-broken", "title": "No flow", "stage": "odd", "group": "people",
                 "since": "2026-10-10T09:30:00Z", "revision": "01KJA",
                 "actions": null, "flow_error": "flow default: stage odd is not in it"}
            ]}"#,
        );
        let rows = yard.client().waiting("jo").unwrap();
        // The user by name, and nothing else: a device is its own user's.
        assert_eq!(yard.asked("Waiting"), vec![json!({"name": "jo"})]);
        assert_eq!(
            rows.iter().map(|r| r.bead.as_str()).collect::<Vec<_>>(),
            ["yd-notes", "yd-fares", "yd-broken"]
        );
        let notes = &rows[0];
        assert_eq!(
            (
                notes.title.as_str(),
                notes.depot.as_str(),
                notes.stage.as_str(),
                notes.group.as_str(),
                notes.since.as_str(),
                notes.revision.as_str()
            ),
            (
                "Publish the release notes",
                "yard",
                "proof",
                "elders",
                "2026-10-08T09:30:00Z",
                "01KJ8W3C5T0E9XRQ2NAM4PBD7F"
            )
        );
        assert_eq!(notes.actions.len(), 2);
        let (finish, back) = (&notes.actions[0], &notes.actions[1]);
        assert_eq!(
            (
                finish.kind.as_str(),
                finish.label.as_str(),
                finish.outcome.as_str(),
                finish.to.as_str(),
                finish.note_required,
                finish.terminal
            ),
            (
                "done",
                "done: finish as published (closes the bead)",
                "done",
                "published",
                false,
                true
            )
        );
        assert_eq!(
            (back.outcome.as_str(), back.to.as_str(), back.note_required),
            ("changes", "draft", true)
        );
        // A depot the bead has not is absent; an advance move names no
        // outcome; a template that broke still moves by hand.
        let fares = &rows[1];
        assert_eq!(fares.depot, "");
        assert_eq!(
            (
                fares.actions[0].kind.as_str(),
                fares.actions[0].outcome.as_str(),
                fares.actions[0].to.as_str()
            ),
            ("advance", "", "build")
        );
        assert_eq!(
            fares.template_error,
            "the stage's ask template does not parse"
        );
        assert_eq!(fares.flow_error, "");
        // A flow that does not resolve is a row with no move, so that the
        // bead is not lost.
        let broken = &rows[2];
        assert!(broken.actions.is_empty());
        assert_eq!(broken.flow_error, "flow default: stage odd is not in it");

        // None waiting is an empty list, or none at all.
        yard.answer("Waiting", r#"{"result": []}"#);
        assert_eq!(yard.client().waiting("jo").unwrap(), vec![]);
        yard.answer("Waiting", r#"{"result": null}"#);
        assert_eq!(yard.client().waiting("jo").unwrap(), vec![]);
        // A yard from before the call has no such method, and says so in
        // the words the window reads as too old.
        let old = Yard::start();
        let err = old.client().waiting("jo").unwrap_err();
        assert_eq!(err.to_string(), "no such method Waiting");
        // A read: a timeout on it changed nothing.
        assert!(reads("Waiting"));
    }

    /// `BeadMoves` asks for one bead's moves for the user by bead and name,
    /// reading the same row shape as `Waiting`, `None` when the yard answers
    /// `null`, and `no such method` on a yard from before the call.
    #[test]
    fn bead_moves_reads_one_bead_or_none_for_the_user() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            // A yard from before the call says so, as for `Waiting`.
            let err = client.bead_moves("yd-triage", "jo").unwrap_err();
            assert_eq!(err.to_string(), "no such method BeadMoves", "{way}");
            yard.answer(
                "BeadMoves",
                r#"{"result": {
                    "bead": "yd-triage", "title": "Triage the issue", "depot": "yard",
                    "stage": "triage", "group": "triage", "since": "2026-10-08T09:30:00Z",
                    "revision": "01KJ8W3C5T0E9XRQ2NAM4PBD7F",
                    "actions": [
                        {"kind": "done", "label": "accepted: move to backlog",
                         "outcome": "accepted", "to": "backlog"},
                        {"kind": "done", "label": "dropped: finish as dropped (closes the bead)",
                         "outcome": "dropped", "to": "dropped", "terminal": true}
                    ]
                }}"#,
            );
            let row = client.bead_moves("yd-triage", "jo").unwrap().unwrap();
            assert_eq!(
                yard.asked("BeadMoves").last(),
                Some(&json!({"bead": "yd-triage", "name": "jo"})),
                "{way}"
            );
            assert_eq!(
                (
                    row.bead.as_str(),
                    row.title.as_str(),
                    row.depot.as_str(),
                    row.stage.as_str(),
                    row.group.as_str(),
                    row.revision.as_str()
                ),
                (
                    "yd-triage",
                    "Triage the issue",
                    "yard",
                    "triage",
                    "triage",
                    "01KJ8W3C5T0E9XRQ2NAM4PBD7F"
                ),
                "{way}"
            );
            assert_eq!(row.actions.len(), 2, "{way}");
            assert_eq!(
                (
                    row.actions[0].kind.as_str(),
                    row.actions[0].outcome.as_str(),
                    row.actions[0].to.as_str(),
                    row.actions[0].terminal
                ),
                ("done", "accepted", "backlog", false),
                "{way}"
            );
            assert!(row.actions[1].terminal, "{way}");
            // No row for this user (non-member, open ask, hidden, closed): null.
            yard.answer("BeadMoves", r#"{"result": null}"#);
            assert_eq!(client.bead_moves("yd-triage", "jo").unwrap(), None, "{way}");
            // A read: a timeout on it changed nothing.
            assert!(reads("BeadMoves"), "{way}");
        }
    }

    /// `MoveBead` makes the move a `Waiting` row offered, by the argument
    /// its kind names and not the other, with the revision of the row and the
    /// note where the line holds words, and says where the bead went.
    #[test]
    fn move_bead_makes_one_offered_move_from_the_revision_it_was_read_at() {
        let yard = Yard::start();
        yard.answer(
            "MoveBead",
            r#"{"result": {"bead": "yd-notes", "stage": "published", "closed": true}}"#,
        );
        let client = yard.client();
        let done = offered("done", "done", "published");
        let advance = offered("advance", "", "build");
        let moved = client
            .move_bead("yd-notes", &done, "read on the train", "01KJ8", "jo")
            .unwrap();
        assert_eq!(
            moved,
            Moved {
                bead: "yd-notes".into(),
                stage: "published".into(),
                closed: true
            }
        );
        // An advance names the stage, and no outcome; a blank line sends no
        // note, however it is blank; the answer says the bead stayed open
        // by saying nothing of closing.
        yard.answer(
            "MoveBead",
            r#"{"result": {"bead": "yd-fares", "stage": "build"}}"#,
        );
        let moved = client
            .move_bead("yd-fares", &advance, "", "01KJ9", "jo")
            .unwrap();
        assert_eq!(
            (moved.bead.as_str(), moved.stage.as_str(), moved.closed),
            ("yd-fares", "build", false)
        );
        client
            .move_bead("yd-fares", &advance, " \n ", "01KJ9", "jo")
            .unwrap();
        assert_eq!(
            yard.asked("MoveBead"),
            vec![
                json!({"bead": "yd-notes", "outcome": "done", "note": "read on the train",
                       "revision": "01KJ8", "actor": "jo"}),
                json!({"bead": "yd-fares", "to": "build", "revision": "01KJ9", "actor": "jo"}),
                json!({"bead": "yd-fares", "to": "build", "revision": "01KJ9", "actor": "jo"}),
            ]
        );

        // A move of a kind this build does not know is not made: the yard
        // takes exactly one of an outcome and a stage, and none is known.
        assert!(done.makeable() && advance.makeable());
        assert!(!offered("close", "", "closed").makeable());
        let before = yard.asked("MoveBead").len();
        let err = client
            .move_bead(
                "yd-fares",
                &offered("close", "", "closed"),
                "",
                "01KJ9",
                "jo",
            )
            .unwrap_err();
        assert!(matches!(err, Error::Protocol(_)), "{err}");
        assert_eq!(yard.asked("MoveBead").len(), before);

        // The yard's refusal is shown whole, as the yard worded it, and a
        // write, so a timeout on it says it may have run.
        yard.answer(
            "MoveBead",
            r#"{"error": {"code": "conflict", "message": "bead yd-fares is at revision 01KJB, not 01KJ9; read it again"}}"#,
        );
        let err = client
            .move_bead("yd-fares", &advance, "", "01KJ9", "jo")
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "bead yd-fares is at revision 01KJB, not 01KJ9; read it again"
        );
        assert!(!reads("MoveBead"));
    }

    /// A move as a `Waiting` row offers it.
    fn offered(kind: &str, outcome: &str, to: &str) -> Move {
        Move {
            kind: kind.into(),
            label: format!("{kind}: {to}"),
            outcome: outcome.into(),
            to: to.into(),
            ..Move::default()
        }
    }

    #[test]
    fn bead_whole_with_options_recommendation_and_state() {
        let yard = Yard::start();
        yard.answer(
            "Bead",
            r#"{"result": {
                "id": "yd-links", "title": "Move the links",
                "body": "The links file declares the new source.",
                "stage": "new", "labels": ["topic:linear-out"],
                "notes": [
                    {"seq": 2, "kind": "note", "author": "yardmaster",
                     "text": "the test passed on a copy", "at": "2026-10-08T09:30:00Z",
                     "files": [{"hash": "aa", "type": "image/png", "bytes": 70}]},
                    {"seq": 3, "kind": "note", "author": "yardmaster",
                     "text": "shipped", "at": "2026-10-08T09:31:00Z", "files": null}
                ],
                "asks": [
                    {"ask": 3, "to": "jo", "asker": "yardmaster",
                     "since": "2026-10-08T09:30:00Z",
                     "question": "Move this yard's links to the declared source now?",
                     "context": ["The links file declares the new source."],
                     "options": [
                        {"label": "Move them now", "consequence": "all 64 links point at the new source tonight"},
                        {"label": "You decide", "consequence": "leave it to yardmaster"}
                     ],
                     "recommend": 1, "why": "the test passed",
                     "about": [{"id": "yd-train", "title": "Release train", "stage": "new"}],
                     "state": "answered", "option": 1, "delivered": [141],
                     "default": [1], "default_at": "2026-10-08T10:30:00Z",
                     "by_default": true, "answered_at": "2026-10-08T10:31:00Z",
                     "identity": {"source": "talk", "sender": "U999", "channel": "general", "held": 1},
                     "weight": [{"class": "as-user", "line": "lets calls or words count as a person's: as ada"}]},
                    {"ask": 5, "to": "jo", "asker": "yardmaster",
                     "since": "2026-10-08T09:30:00Z",
                     "question": "What tone?", "context": ["the greeting is new."],
                     "options": [], "state": "open"},
                    {"ask": 68, "to": "jo", "asker": "yardmaster",
                     "since": "2026-10-08T09:30:00Z",
                     "question": "Which of the findings get fixed in this change?",
                     "files": [
                        {"hash": "bb", "type": "image/png", "bytes": 90, "name": "before.png"},
                        {"hash": "cc", "type": "text/plain; charset=utf-8", "bytes": 12}
                     ],
                     "options": [
                        {"label": "The race in the queue", "consequence": "fixed here",
                         "file": {"hash": "dd", "type": "image/jpeg", "bytes": 80, "name": "race.jpg"}},
                        {"label": "The stale comment", "consequence": "left"},
                        {"label": "The slow test", "consequence": "fixed here"},
                        {"label": "You decide", "consequence": "leave it to yardmaster"}
                     ],
                     "recommend": 1, "why": "both sit in this change",
                     "state": "answered", "option": 1,
                     "several": true, "recommended": [1, 3], "picks": [1, 3]}
                ]}}"#,
        );
        let bead = yard.client().bead("yd-links").unwrap();
        assert_eq!(yard.asked("Bead"), vec![json!({"bead": "yd-links"})]);
        assert_eq!(
            (bead.id.as_str(), bead.title.as_str()),
            ("yd-links", "Move the links")
        );
        assert_eq!(bead.labels, ["topic:linear-out"]);
        assert_eq!(bead.notes.len(), 2);
        assert_eq!(bead.notes[0].author, "yardmaster");
        assert_eq!(
            bead.notes[0].files,
            [BlobRef {
                hash: "aa".into(),
                kind: "image/png".into(),
                bytes: 70,
                ..BlobRef::default()
            }]
        );
        // `null` where a note's images are promised is none.
        assert_eq!(bead.notes[1].files, []);
        assert_eq!(bead.asks.len(), 3);
        let ask = &bead.asks[0];
        assert_eq!(ask.options.len(), 2);
        assert_eq!(ask.options[1].label, "You decide");
        assert_eq!((ask.recommend, ask.why.as_str()), (1, "the test passed"));
        assert_eq!(ask.about[0].id, "yd-train");
        assert_eq!(ask.state, "answered");
        // An ask with no options wants words.
        assert!(bead.asks[1].options.is_empty());
        assert_eq!(bead.asks[1].recommend, 0);
        // The card's weight, as the queue's own.
        assert_eq!(ask.weight.len(), 1);
        assert_eq!(ask.weight[0].class, "as-user");
        assert!(bead.asks[1].weight.is_empty());
        // What a mapping ask maps; absent on any other ask.
        let identity = ask.identity.as_ref().unwrap();
        assert_eq!(
            (
                identity.source.as_str(),
                identity.sender.as_str(),
                identity.channel.as_str()
            ),
            ("talk", "U999", "general")
        );
        assert!(bead.asks[1].identity.is_none());
        // How many deliveries wait on the card, and the hook events its
        // pick released, as the queue's own.
        assert_eq!(identity.held, 1);
        assert_eq!(ask.delivered, vec![141]);
        assert_eq!(bead.asks[1].delivered, Vec::<u64>::new());
        // An ask that takes several: every recommended option and every
        // pick, `recommend` and `option` the first of each. A yard's
        // reply without them, as an older yard's, reads as one pick.
        let several = &bead.asks[2];
        assert!(several.several);
        assert_eq!(several.recommended, [1, 3]);
        assert_eq!(several.picks, [1, 3]);
        assert_eq!((several.recommend, several.option), (1, 1));
        assert!(!ask.several);
        assert_eq!(ask.recommended, Vec::<u64>::new());
        assert_eq!(ask.picks, Vec::<u64>::new());
        // An ask's files: the context's, then one an option; a ref may
        // come without a name. A reply without them reads as none.
        assert_eq!(
            several.files,
            [
                BlobRef {
                    hash: "bb".into(),
                    kind: "image/png".into(),
                    bytes: 90,
                    name: "before.png".into(),
                    ..BlobRef::default()
                },
                BlobRef {
                    hash: "cc".into(),
                    kind: "text/plain; charset=utf-8".into(),
                    bytes: 12,
                    ..BlobRef::default()
                }
            ]
        );
        assert_eq!(
            several.options[0].file,
            Some(BlobRef {
                hash: "dd".into(),
                kind: "image/jpeg".into(),
                bytes: 80,
                name: "race.jpg".into(),
                ..BlobRef::default()
            })
        );
        assert!(several.options[1..].iter().all(|o| o.file.is_none()));
        assert_eq!(ask.files, []);
        assert!(ask.options.iter().all(|o| o.file.is_none()));
        // The yard's default, taken: when it took it. An ask, and a bead,
        // that say nothing of it, as an older yard's, name none and read
        // as open.
        assert_eq!(
            (
                ask.default.as_slice(),
                ask.default_at.as_str(),
                ask.by_default,
                ask.answered_at.as_str()
            ),
            (
                &[1][..],
                "2026-10-08T10:30:00Z",
                true,
                "2026-10-08T10:31:00Z"
            )
        );
        let plain = &bead.asks[1];
        assert_eq!(
            (
                plain.default.len(),
                plain.default_at.as_str(),
                plain.by_default,
                plain.answered_at.as_str()
            ),
            (0, "", false, "")
        );
        assert_eq!(bead.status, "");
    }

    #[test]
    fn null_where_a_bead_lists_are_promised_is_no_lists() {
        let yard = Yard::start();
        yard.answer(
            "Bead",
            r#"{"result": {"id": "yd-links", "title": "t", "body": "", "stage": "new",
                "labels": null, "notes": null, "asks": null}}"#,
        );
        let bead = yard.client().bead("yd-links").unwrap();
        assert_eq!(bead.labels, Vec::<String>::new());
        assert_eq!(bead.notes, vec![]);
        assert_eq!(bead.asks, vec![]);
    }

    #[test]
    fn answer_defer_decline_and_note_write_what_they_are_given() {
        let yard = Yard::start();
        yard.answer("AnswerAsk", "{}");
        yard.answer("DeferAsk", "{}");
        yard.answer("DeclineAsk", "{}");
        yard.answer("AddNote", "{}");
        let client = yard.client();
        // A pick with words in the one answer.
        client
            .answer_ask("yd-links", 3, &[1], "move them tonight", "jo", false, 0)
            .unwrap();
        // A pick alone sends no words.
        client
            .answer_ask("yd-links", 3, &[2], "", "jo", false, 0)
            .unwrap();
        // Words answer an ask with no options.
        client
            .answer_ask("yd-greet", 5, &[], "warmly", "jo", false, 0)
            .unwrap();
        // A mapping pick sends weighed, the client's word its person saw
        // the weight and passed the gate; a yard from before takes the
        // call without it as it always did.
        client
            .answer_ask("yd-links", 3, &[1], "", "jo", true, 0)
            .unwrap();
        // An ask that takes several: two picks or more go as `picks`
        // alone, which the yard refuses beside `option`.
        client
            .answer_ask("yd-fixes", 68, &[1, 3], "both today", "jo", false, 0)
            .unwrap();
        // A pick on a card that drew follow-ons says how many.
        client
            .answer_ask("yd-links", 3, &[1], "", "jo", false, 1)
            .unwrap();
        assert_eq!(
            yard.asked("AnswerAsk"),
            vec![
                json!({"bead": "yd-links", "ask": 3, "option": 1, "words": "move them tonight", "actor": "jo"}),
                json!({"bead": "yd-links", "ask": 3, "option": 2, "actor": "jo"}),
                json!({"bead": "yd-greet", "ask": 5, "option": 0, "words": "warmly", "actor": "jo"}),
                json!({"bead": "yd-links", "ask": 3, "option": 1, "actor": "jo", "weighed": true}),
                json!({"bead": "yd-fixes", "ask": 68, "picks": [1, 3], "words": "both today", "actor": "jo"}),
                json!({"bead": "yd-links", "ask": 3, "option": 1, "actor": "jo", "shown": 1}),
            ]
        );
        client.defer_ask("yd-links", 4, "jo").unwrap();
        assert_eq!(
            yard.asked("DeferAsk"),
            vec![json!({"bead": "yd-links", "ask": 4, "actor": "jo"})]
        );
        client
            .decline_ask("yd-greet", 5, "the greeting can wait", "jo")
            .unwrap();
        assert_eq!(
            yard.asked("DeclineAsk"),
            vec![
                json!({"bead": "yd-greet", "ask": 5, "words": "the greeting can wait", "actor": "jo"})
            ]
        );
        client
            .add_note("yd-greet", "the newcomer arrives Monday", "jo", &[])
            .unwrap();
        assert_eq!(
            yard.asked("AddNote"),
            vec![json!({"bead": "yd-greet", "text": "the newcomer arrives Monday", "actor": "jo"})]
        );
        // A comment on a page's slide names the file and the slide as one.
        yard.answer(
            "CommentPage",
            r#"{"result": {"id": "total", "version": 1}}"#,
        );
        client
            .comment_page("yd-report", "last week's", "a568", "total", "jo")
            .unwrap();
        assert_eq!(
            yard.asked("CommentPage"),
            vec![
                json!({"bead": "yd-report", "text": "last week's", "at": "a568#total", "actor": "jo"})
            ]
        );
        // A note with files names each hash with its name; without, no
        // argument goes, and a yard from before takes the call as it
        // always did.
        client
            .add_note(
                "yd-greet",
                "the mockup, third pass",
                "jo",
                &[
                    BlobFile {
                        hash: "aa".into(),
                        name: "mockup.html".into(),
                    },
                    BlobFile {
                        hash: "bb".into(),
                        name: "fence.png".into(),
                    },
                ],
            )
            .unwrap();
        assert_eq!(
            yard.asked("AddNote").last(),
            Some(
                &json!({"bead": "yd-greet", "text": "the mockup, third pass", "actor": "jo",
                    "files": [{"hash": "aa", "name": "mockup.html"}, {"hash": "bb", "name": "fence.png"}]})
            )
        );
    }

    #[test]
    fn an_event_names_its_bead_and_whom_it_notified() {
        let event: Event = serde_json::from_value(json!({
            "seq": 11, "kind": "noted", "actor": "yardmaster", "bead": "yd-shed",
            "data": {"note": 1, "notified": {"jo": "all"}}
        }))
        .unwrap();
        assert_eq!(event.bead, "yd-shed");
        assert!(event.notified("jo"));
        assert!(!event.notified("ada"));
        let bare: Event = serde_json::from_value(json!({"seq": 12, "kind": "mail"})).unwrap();
        assert_eq!(bare.bead, "");
        assert!(!bare.notified("jo"));
    }

    #[test]
    fn null_where_asks_are_promised_is_no_asks() {
        let yard = Yard::start();
        yard.answer("UserAsks", r#"{"result": {"open": null, "decided": null}}"#);
        assert_eq!(yard.client().user_asks("jo").unwrap(), Asks::default());
        yard.answer(
            "UserNotifications",
            r#"{"result": {"notifications": null, "unread": 0, "last": 0}}"#,
        );
        assert_eq!(
            yard.client().user_notifications("jo", 0).unwrap(),
            Notifications::default()
        );
    }

    /// Mail goes as it is asked, and what the yard refuses of it is its
    /// answer. The line a window says of what it showed goes with it as
    /// `on`, in the same call as the files, and a yard from before `on` is
    /// sent the mail once more without it: the mail goes either way. Only
    /// that refusal is read so: another's, or the second call's own, is the
    /// answer, with no third call.
    #[test]
    fn mail_and_what_the_yard_refuses() {
        let yard = Yard::start();
        yard.answer("Mail", "{}");
        yard.client()
            .mail("yardmaster", "Thanks. Land it.", "jo", &[], "")
            .unwrap();
        assert_eq!(
            yard.asked("Mail"),
            vec![json!({"to": "yardmaster", "text": "Thanks. Land it.", "actor": "jo"})]
        );

        yard.answer(
            "Mail",
            r#"{"error": {"code": "error", "message": "mail is 1 to 4096 bytes"}}"#,
        );
        let err = yard
            .client()
            .mail("yardmaster", "", "jo", &[], "")
            .unwrap_err();
        assert!(
            matches!(&err, Error::Refused { code, .. } if code == "error"),
            "{err:?}"
        );
        assert!(!err.not_found());

        let client = yard.client();
        let on = "Line · yardr · default · review";
        let refuse =
            |message: &str| json!({"error": {"code": "error", "message": message}}).to_string();
        let no_on =
            refuse("argument \"on\": Mail has none of that name (it takes to, text, actor, files)");
        let file = || {
            vec![BlobFile {
                hash: HASH.into(),
                name: "fence.png".into(),
            }]
        };
        let plain = json!({"to": "yardmaster", "text": "Thanks.", "actor": "jo"});
        let with_on = json!({"to": "yardmaster", "text": "Thanks.", "actor": "jo", "on": on});
        let with_file = json!({"to": "yardmaster", "text": "Thanks.", "actor": "jo",
            "files": [{"hash": HASH, "name": "fence.png"}]});
        let mut with_both = with_file.clone();
        with_both["on"] = json!(on);

        // A yard that has `on` takes it, with the files, in one call.
        yard.answer("Mail", "{}");
        let before = yard.asked("Mail").len();
        client.mail("yardmaster", "Thanks.", "jo", &[], on).unwrap();
        client
            .mail("yardmaster", "Thanks.", "jo", &file(), on)
            .unwrap();
        assert_eq!(
            yard.asked("Mail")[before..],
            [with_on.clone(), with_both.clone()]
        );

        // One from before it refuses the argument, in its words, and is
        // sent the same call again without it, files kept.
        let before = yard.asked("Mail").len();
        yard.answer_once_status("Mail", 200, &no_on);
        client.mail("yardmaster", "Thanks.", "jo", &[], on).unwrap();
        yard.answer_once_status("Mail", 200, &no_on);
        client
            .mail("yardmaster", "Thanks.", "jo", &file(), on)
            .unwrap();
        assert_eq!(
            yard.asked("Mail")[before..],
            [with_on.clone(), plain, with_both.clone(), with_file]
        );

        // The other refusals are the call's: a word about the mail, a
        // refusal of another argument (a yard older still has no `files`,
        // and is told of that first), and the second call's own.
        let cases = [
            (vec![], "mail is 1 to 4096 bytes", 1),
            (
                vec![],
                "argument \"files\": Mail has none of that name (it takes to, text, actor)",
                1,
            ),
            (vec![&no_on], "mail is 1 to 4096 bytes", 2),
        ];
        for (first, message, calls) in cases {
            let before = yard.asked("Mail").len();
            for refusal in first {
                yard.answer_once_status("Mail", 200, refusal);
            }
            yard.answer("Mail", &refuse(message));
            let err = client
                .mail("yardmaster", "Thanks.", "jo", &file(), on)
                .unwrap_err();
            assert_eq!(err.to_string(), message);
            assert_eq!(yard.asked("Mail").len() - before, calls, "{message}");
        }
    }

    /// A reply names the letter it answers and no recipient, and carries its
    /// files as mail does. What the yard refuses of it is its answer.
    #[test]
    fn a_reply_names_the_letter_it_answers() {
        let yard = Yard::start();
        yard.answer(
            "ReplyMail",
            r#"{"result": {"to": "yardmaster", "reply_to": 14}}"#,
        );
        let client = yard.client();
        client.reply_mail(14, "Land it.", "jo", &[]).unwrap();
        let file = BlobFile {
            hash: HASH.into(),
            name: "fence.png".into(),
        };
        client.reply_mail(14, "Like this.", "jo", &[file]).unwrap();
        assert_eq!(
            yard.asked("ReplyMail"),
            vec![
                json!({"mail": 14, "message": "Land it.", "actor": "jo"}),
                json!({"mail": 14, "message": "Like this.", "actor": "jo",
                    "files": [{"hash": HASH, "name": "fence.png"}]}),
            ]
        );

        // A yard from before the call has no such method.
        let old = Yard::start();
        let err = old.client().reply_mail(14, "Yes.", "jo", &[]).unwrap_err();
        assert_eq!(err.to_string(), "no such method ReplyMail");
    }

    #[test]
    fn a_reaction_is_put_and_taken_away() {
        let yard = Yard::start();
        yard.answer("React", "{}");
        let client = yard.client();
        client.react(13, "🎉", "jo").unwrap();
        client.react(13, "", "jo").unwrap();
        assert_eq!(
            yard.asked("React"),
            vec![
                json!({"seq": 13, "emoji": "🎉", "actor": "jo"}),
                json!({"seq": 13, "emoji": "", "actor": "jo"}),
            ]
        );

        // What the yard refuses is said in its words.
        yard.answer(
            "React",
            r#"{"error": {"code": "error", "message": "emoji 🍌 is none of 👍 👎 ❤️ 🎉 👀 ✅"}}"#,
        );
        let err = client.react(13, "🍌", "jo").unwrap_err();
        assert_eq!(err.to_string(), "emoji 🍌 is none of 👍 👎 ❤️ 🎉 👀 ✅");

        // A yard from before reactions has no such call.
        let old = Yard::start();
        let err = old.client().react(13, "👍", "jo").unwrap_err();
        assert_eq!(err.to_string(), "no such method React");
    }

    #[test]
    fn a_letter_carries_its_reactions_and_the_mail_it_answers_or_none() {
        let yard = Yard::start();
        yard.answer(
            "Conversation",
            r#"{"result": [
                {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo",
                 "text": "Shall I land it?", "read": false,
                 "reactions": [{"from": "jo", "emoji": "👍"}]},
                {"seq": 13, "at": "2026-10-08T09:31:00Z", "from": "jo", "to": "yardmaster",
                 "text": "Land it.", "read": true, "answered": 12}]}"#,
        );
        let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
        assert_eq!(
            letters[0].reactions,
            vec![Reaction {
                from: "jo".into(),
                emoji: "👍".into()
            }]
        );
        assert_eq!(letters[1].answered, 12);
        // A yard from before reactions sends no such field, and the mail
        // reads as it always has. A yard from before the answered number
        // sends none either, as one does for mail that answers none.
        assert_eq!(letters[1].reactions, vec![]);
        assert_eq!(letters[0].answered, 0);
    }

    /// The PNG of docs/api.md: one pixel, 70 bytes.
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
    const HASH: &str = "497790947d4666760ce38f3c00e852c71fdb66cae849bae8e9ede352719e1581";

    /// What a client asks of the file `bytes` as the part that starts at
    /// `at`: the whole file's hash and size, where the part starts, and the
    /// part in base64.
    fn part_at(bytes: &[u8], at: usize) -> Value {
        let end = bytes.len().min(at + BLOB_PART_BYTES);
        json!({
            "hash": crate::fetch::sha256(bytes),
            "bytes": bytes.len(),
            "offset": at,
            "data": BASE64.encode(&bytes[at..end]),
        })
    }

    #[test]
    fn the_cap_on_a_file_is_the_yard_s_or_8_mib() {
        let yard = Yard::start();
        yard.answer(
            "Settings",
            r#"{"result": {"blob_max_bytes": "1024", "operator": "jo"}}"#,
        );
        assert_eq!(yard.client().settings().unwrap().blob_cap(), 1024);
        yard.answer("Settings", r#"{"result": {"operator": "jo"}}"#);
        assert_eq!(yard.client().settings().unwrap().blob_cap(), 8388608);
        yard.answer("Settings", r#"{"result": {"blob_max_bytes": "many"}}"#);
        assert_eq!(yard.client().settings().unwrap().blob_cap(), 8388608);
    }

    #[test]
    fn the_count_on_a_letter_is_the_yard_s_or_64() {
        let yard = Yard::start();
        yard.answer(
            "Settings",
            r#"{"result": {"files_max": "32", "operator": "jo"}}"#,
        );
        assert_eq!(yard.client().settings().unwrap().files_cap(), 32);
        yard.answer("Settings", r#"{"result": {"operator": "jo"}}"#);
        assert_eq!(yard.client().settings().unwrap().files_cap(), 64);
        yard.answer("Settings", r#"{"result": {"files_max": "many"}}"#);
        assert_eq!(yard.client().settings().unwrap().files_cap(), 64);
    }

    #[test]
    fn put_blob_then_mail_with_the_hash() {
        let yard = Yard::start();
        let bytes = BASE64.decode(PNG).unwrap();
        yard.answer(
            "PutBlob",
            &json!({"result": {"hash": HASH, "type": "image/png", "bytes": 70}}).to_string(),
        );
        yard.answer("Mail", "{}");
        let blob = yard.client().put_blob(&bytes).unwrap();
        assert_eq!(yard.asked("PutBlob"), vec![json!({"data": PNG})]);
        assert_eq!(
            blob,
            BlobRef {
                hash: HASH.into(),
                kind: "image/png".into(),
                bytes: 70,
                name: String::new(),
                page_kind: String::new(),
                anchors: Vec::new(),
                anchors_total: 0,
                not_taken: String::new()
            }
        );
        yard.client()
            .mail(
                "yardmaster",
                "",
                "jo",
                &[BlobFile {
                    hash: blob.hash,
                    name: "fence.png".into(),
                }],
                "",
            )
            .unwrap();
        assert_eq!(
            yard.asked("Mail"),
            vec![json!({"to": "yardmaster", "text": "", "actor": "jo",
                "files": [{"hash": HASH, "name": "fence.png"}]})]
        );

        yard.answer(
            "PutBlob",
            r#"{"error": {"code": "error", "message": "the file is 9437184 bytes, over the yard's limit of 8388608 (yardr settings set blob_max_bytes <bytes>)"}}"#,
        );
        let err = yard.client().put_blob(&[7u8; 9 * 1024 * 1024]).unwrap_err();
        assert_eq!(
            err.to_string(),
            "the file is 9437184 bytes, over the yard's limit of 8388608 (yardr settings set blob_max_bytes <bytes>)"
        );
    }

    /// A file in parts goes on from where the yard says it holds the file
    /// to, whatever the yard's answers are: a part it refuses for starting
    /// past what it holds is sent again from there, once for the file, and
    /// every other refusal, and answers that do not move the file on, end
    /// the put with no more calls than it took to see them.
    #[test]
    fn a_file_in_parts_goes_on_from_where_the_yard_holds_it() {
        let file = vec![7u8; 1 << 20];
        let part = BLOB_PART_BYTES;
        let whole = crate::fetch::sha256(&file);
        let received = |held: usize| json!({"result": {"received": held}}).to_string();
        let done = json!({"result": {"received": file.len(),
            "blob": {"hash": whole, "type": "application/octet-stream", "bytes": file.len()}}})
        .to_string();
        let error =
            |message: String| json!({"error": {"code": "error", "message": message}}).to_string();
        // The yard's words for a part that starts past what it holds
        // (internal/blobpart of yardr), and for a file over its cap.
        let gap = |at: usize, held: usize| {
            error(format!(
                "this part starts at offset {at}, and the yard holds the first {held} bytes of the file: send it again from offset {held}"
            ))
        };
        let over = || {
            error("the file is 9437184 bytes, over the yard's limit of 8388608 (yardr settings set blob_max_bytes <bytes>)".into())
        };
        // What a put of the file ends in with the yard answering these in
        // turn, and the offsets of the parts it sent.
        let run = |answers: Vec<String>| {
            let yard = Yard::start();
            for answer in &answers {
                yard.answer_once_status("PutBlobPart", 200, answer);
            }
            let put = yard.client().put_blob(&file);
            let at = yard
                .asked("PutBlobPart")
                .iter()
                .map(|ask| ask["offset"].as_u64().unwrap() as usize)
                .collect::<Vec<_>>();
            (put, at)
        };

        // The yard lost what it held between two parts: it refuses the
        // second, saying it holds none, and the file goes on from its start.
        let (put, at) = run(vec![
            received(part),
            gap(part, 0),
            received(part),
            received(2 * part),
            done.clone(),
        ]);
        assert_eq!(put.unwrap().hash, whole);
        assert_eq!(at, [0, part, 0, part, 2 * part]);
        // Only once: the next refusal of the kind is the put's, in the yard's
        // words, and nothing is sent after it.
        let (put, at) = run(vec![
            received(part),
            gap(part, 0),
            received(part),
            gap(part, 0),
            received(2 * part),
        ]);
        assert_eq!(
            put.unwrap_err().to_string(),
            "this part starts at offset 393216, and the yard holds the first 0 bytes of the file: send it again from offset 0"
        );
        assert_eq!(at, [0, part, 0, part]);
        // A count that is not before the part's start is no gap, and any
        // other refusal is the yard's own, at the first part or after.
        let (put, at) = run(vec![received(part), gap(part, part)]);
        assert!(matches!(put, Err(Error::Refused { .. })), "{put:?}");
        assert_eq!(at, [0, part]);
        let (put, at) = run(vec![over()]);
        assert_eq!(
            put.unwrap_err().to_string(),
            "the file is 9437184 bytes, over the yard's limit of 8388608 (yardr settings set blob_max_bytes <bytes>)"
        );
        assert_eq!(at, [0]);
        let (put, at) = run(vec![received(part), over()]);
        assert!(matches!(put, Err(Error::Refused { .. })), "{put:?}");
        assert_eq!(at, [0, part]);

        // A yard that holds some of the file already says so, and the parts
        // it holds are not sent.
        let (put, at) = run(vec![received(2 * part), done.clone()]);
        assert_eq!(put.unwrap().hash, whole);
        assert_eq!(at, [0, 2 * part]);
        // Answers that do not move the file on end the put: none sends the
        // same part again for ever, and none sends a part past the file.
        for answer in [received(0), received(file.len() + 1)] {
            let (put, at) = run(vec![answer.clone(), answer]);
            assert!(matches!(put, Err(Error::Protocol(_))), "{put:?}");
            assert_eq!(at, [0]);
        }
        // The whole file held, and no file in the answer: a part of no bytes
        // at the end asks the yard to keep it, as the yard takes any part
        // sent again; a yard that still gives no file is not asked again.
        let (put, at) = run(vec![
            received(part),
            received(2 * part),
            received(file.len()),
            done,
        ]);
        assert_eq!(put.unwrap().hash, whole);
        assert_eq!(at, [0, part, 2 * part, file.len()]);
        let (put, at) = run(vec![
            received(part),
            received(2 * part),
            received(file.len()),
            received(file.len()),
        ]);
        assert!(matches!(put, Err(Error::Protocol(_))), "{put:?}");
        assert_eq!(at, [0, part, 2 * part, file.len()]);
    }

    /// Through the edge a call is bounded to 1 MiB, the whole of it, and a
    /// file of about 3 MB goes to the yard in parts that each fit, plain and
    /// sealed. To a yard from before the parts the file goes whole, as it
    /// always did, and the edge refuses it in its words before the yard
    /// hears of it.
    #[test]
    fn a_file_of_three_megabytes_goes_through_the_edge_in_parts() {
        let at_the_edge = |yard: &Yard| {
            let yard_key = crate::e2e::parse_channel_public(&yard.channel_public()).unwrap();
            yard.pair("K7QM-2XPD");
            let edge = Router::start(yard, SESSION);
            let device = crate::e2e::ChannelKey::generate().unwrap();
            let paired = pair_hosted_sealed(
                &Address::parse(edge.address()).unwrap(),
                "K7QM-2XPD",
                SESSION,
                "",
                &device.private,
                &yard_key,
            )
            .unwrap();
            let sealed = edge.client_sealed(&paired.token, SESSION, device.private, yard_key);
            let plain = edge.client_with(TOKEN, SESSION);
            (edge, [("plain", plain), ("sealed", sealed)])
        };
        // A screenshot's size, and no pattern a part could be mistaken
        // for another by.
        let shot: Vec<u8> = (0..3_000_000u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect();
        let whole = crate::fetch::sha256(&shot);
        let blob = json!({"hash": whole, "type": "image/png", "bytes": shot.len()}).to_string();
        let parts = shot.len().div_ceil(BLOB_PART_BYTES);
        assert_eq!(parts, 8);

        let yard = Yard::start_tcp();
        yard.answer_parts(shot.len(), BLOB_PART_BYTES, &blob);
        let (_edge, clients) = at_the_edge(&yard);
        for (way, client) in &clients {
            let before = yard.asked("PutBlobPart").len();
            let put = client.put_blob(&shot).unwrap();
            assert_eq!(
                (put.hash.as_str(), put.bytes),
                (&*whole, 3_000_000),
                "{way}"
            );
            let asked = yard.asked("PutBlobPart");
            assert_eq!(
                asked[before..],
                (0..parts)
                    .map(|n| part_at(&shot, n * BLOB_PART_BYTES))
                    .collect::<Vec<_>>(),
                "{way}"
            );
        }
        // None of them was a whole file.
        assert!(yard.asked("PutBlob").is_empty());

        // A yard from before the parts: the first part is refused as a method
        // it does not have, and the whole file is what the edge refuses, in
        // its words, so that it never reaches the yard.
        let old = Yard::start_tcp();
        old.answer(
            "PutBlob",
            &json!({"result": serde_json::from_str::<Value>(&blob).unwrap()}).to_string(),
        );
        let (_edge, clients) = at_the_edge(&old);
        for (way, client) in &clients {
            let err = client.put_blob(&shot).unwrap_err();
            assert!(err.too_large(), "{way}: {err:?}");
            assert_eq!(err.to_string(), "the call is larger than 1 MiB", "{way}");
            assert!(
                take_said().last().is_some_and(
                    |line| line.contains("path=/call/PutBlob outcome=refused status=413")
                ),
                "{way}"
            );
        }
        assert!(old.asked("PutBlob").is_empty(), "the edge sent it on");
        assert_eq!(old.asked("PutBlobPart").len(), clients.len());
        // A file the edge carries whole goes whole to such a yard.
        let small = &shot[..300_000];
        for (way, client) in &clients {
            assert_eq!(client.put_blob(small).unwrap().hash, whole, "{way}");
        }
        assert_eq!(old.asked("PutBlob").len(), clients.len());
        // The yard's own 413 is no edge's: it reads as it always did.
        old.answer_status("Head", 413, "Request Entity Too Large\n");
        let err = clients[0].1.head().unwrap_err();
        assert!(matches!(err, Error::Protocol(_)), "{err:?}");
    }

    #[cfg(unix)]
    #[test]
    fn an_image_by_its_hash_and_the_one_the_yard_does_not_hold() {
        let yard = Yard::start();
        // Bytes that are no text, and more than one read gives.
        let bytes: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        yard.blob(HASH, &bytes);
        assert_eq!(yard.client().blob(HASH).unwrap(), Some(bytes));
        let request = yard.last_request();
        assert!(
            request.starts_with(&format!("GET /blobs/{HASH} HTTP/1.1\r\n")),
            "{request}"
        );

        let gone = "00".repeat(32);
        assert_eq!(yard.client().blob(&gone).unwrap(), None);
        assert_eq!(yard.blobs_asked(), vec![HASH.to_string(), gone]);

        // What is no hash is not asked for: it would be a request of its own.
        assert_eq!(yard.client().blob("").unwrap(), None);
        assert_eq!(
            yard.client()
                .blob("ab HTTP/1.1\r\nX: y\r\n\r\nGET /blobs/cd")
                .unwrap(),
            None
        );
        assert_eq!(yard.client().blob("../yard.db").unwrap(), None);
        assert_eq!(yard.blobs_asked().len(), 2);

        yard.stop();
        assert!(matches!(yard.client().blob(HASH), Err(Error::Down(_))));
    }

    #[test]
    fn a_letter_and_a_mail_event_name_their_images() {
        let yard = Yard::start();
        yard.answer(
            "Conversation",
            &json!({"result": [
                {"seq": 12, "from": "jo", "to": "yardmaster", "text": "Paint the fence like this.", "read": false,
                 "files": [{"hash": HASH, "type": "image/png", "bytes": 70, "name": "fence.png"}]},
                {"seq": 13, "from": "yardmaster", "to": "jo", "text": "Will do.", "files": null},
                {"seq": 14, "from": "clerk@north", "to": "jo", "text": "The ledger.",
                 "files": [{"hash": HASH, "type": "image/png", "bytes": 70, "not_taken": "the link does not take files"}]}
            ]})
            .to_string(),
        );
        let letters = yard.client().conversation("jo", "yardmaster", 0).unwrap();
        let png = BlobRef {
            hash: HASH.into(),
            kind: "image/png".into(),
            bytes: 70,
            name: "fence.png".into(),
            page_kind: String::new(),
            anchors: Vec::new(),
            anchors_total: 0,
            not_taken: String::new(),
        };
        assert_eq!(letters[0].files, vec![png.clone()]);
        // One this yard did not take from a linked yard says why.
        assert_eq!(
            letters[2].files[0].not_taken,
            "the link does not take files"
        );
        assert_eq!(letters[1].files, vec![]);

        let event: Event = serde_json::from_value(json!({"seq": 12, "kind": "mail", "actor": "jo",
            "data": {"to": "yardmaster", "text": "Paint the fence like this.",
                     "files": [{"hash": HASH, "type": "image/png", "bytes": 70, "name": "fence.png"}]}}))
        .unwrap();
        assert_eq!(event.files(), vec![png]);
        let plain: Event =
            serde_json::from_value(json!({"seq": 13, "kind": "mail", "data": {"files": "none"}}))
                .unwrap();
        assert_eq!(plain.files(), vec![]);
        // A hook delivery's own files are the source's refs, with no hash:
        // read as a mail's they would be images of nothing the yard holds.
        let hook: Event = serde_json::from_value(json!({"seq": 139, "kind": "hook",
            "actor": "hook:telegram",
            "data": {"source": "telegram", "files": [{"id": "AgAD", "name": "photo.jpg",
                                                      "type": "image/jpeg", "size": 51200}]}}))
        .unwrap();
        assert_eq!(hook.files(), vec![]);
    }

    /// The files of a hook delivery are asked by the delivery's seq, by the
    /// socket and at an address alike: each as the yard holds it or with
    /// the reason it did not take it, and none while it has fetched none.
    #[test]
    fn a_delivery_s_files_are_asked_by_the_socket_and_at_an_address() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            // A yard from before the call says so, as of any method.
            let err = client.delivery_files(139).unwrap_err();
            assert_eq!(err.to_string(), "no such method DeliveryFiles", "{way}");
            // One that has it answers in the order the source named the
            // files, as docs/api.md shows.
            yard.answer(
                "DeliveryFiles",
                &json!({"result": [
                    {"hash": HASH, "type": "image/png", "bytes": 70},
                    {"hash": "", "type": "", "bytes": 1048576, "name": "shed-plans.pdf",
                     "not_taken": "document of 1048576 bytes, over the yard's limit of 8192"}
                ]})
                .to_string(),
            );
            let files = client.delivery_files(139).unwrap();
            assert_eq!(
                yard.asked("DeliveryFiles").last(),
                Some(&json!({"seq": 139}))
            );
            let under = if client.is_remote() { "/user" } else { "" };
            let request = yard.last_request();
            assert!(
                request.starts_with(&format!("POST {under}/call/DeliveryFiles HTTP/1.1\r\n")),
                "{way}: {request}"
            );
            assert_eq!(
                files,
                vec![
                    BlobRef {
                        hash: HASH.into(),
                        kind: "image/png".into(),
                        bytes: 70,
                        name: String::new(),
                        page_kind: String::new(),
                        anchors: Vec::new(),
                        anchors_total: 0,
                        not_taken: String::new(),
                    },
                    BlobRef {
                        hash: String::new(),
                        kind: String::new(),
                        bytes: 1048576,
                        name: "shed-plans.pdf".into(),
                        page_kind: String::new(),
                        anchors: Vec::new(),
                        anchors_total: 0,
                        not_taken: "document of 1048576 bytes, over the yard's limit of 8192"
                            .into(),
                    },
                ],
                "{way}"
            );
            // A delivery whose files are not fetched answers null, and a
            // list with nothing in it reads the same.
            yard.answer("DeliveryFiles", r#"{"result": null}"#);
            assert_eq!(client.delivery_files(140).unwrap(), vec![], "{way}");
            yard.answer("DeliveryFiles", r#"{"result": []}"#);
            assert_eq!(client.delivery_files(140).unwrap(), vec![], "{way}");
        }
    }

    /// A code card's sign-in code is asked by the socket and at an address
    /// alike, by the card and the person it is to, and is the one string of
    /// the answer. A yard from before the call says no such method, and one
    /// that has no code to give refuses in the line the card shows in its
    /// place. The call is a read, so a timeout on it says the yard did
    /// nothing. An answer with no string for a code is said as that and
    /// never quoted: what the yard sent in its place may be the code.
    #[test]
    fn a_code_card_s_sign_in_code_is_asked_by_the_socket_and_at_an_address() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let err = client.login_code("yd-crm", 35, "jo").unwrap_err();
            assert_eq!(err.to_string(), "no such method LoginCode", "{way}");
            assert!(reads("LoginCode"));

            yard.code(35, "K7QM-2XPD");
            assert_eq!(
                client.login_code("yd-crm", 35, "jo").unwrap(),
                "K7QM-2XPD",
                "{way}"
            );
            assert_eq!(
                yard.asked("LoginCode").last(),
                Some(&json!({"bead": "yd-crm", "ask": 35, "actor": "jo"})),
                "{way}"
            );
            let under = if client.is_remote() { "/user" } else { "" };
            assert!(
                yard.last_request()
                    .starts_with(&format!("POST {under}/call/LoginCode HTTP/1.1\r\n")),
                "{way}: {}",
                yard.last_request()
            );

            // A card answered, a code let go of: the yard's own line.
            yard.lose_code(35);
            let err = client.login_code("yd-crm", 35, "jo").unwrap_err();
            assert!(matches!(err, Error::Refused { .. }), "{way}: {err:?}");
            assert_eq!(err.to_string(), crate::fake::CODE_GONE, "{way}");

            // No string for a code, in whatever shape, is no code, and the
            // error says so without the value that stood there.
            for sent in [
                r#"{"result": null}"#,
                r#"{"result": {}}"#,
                r#"{"result": {"code": ""}}"#,
                r#"{"result": {"code": " "}}"#,
                r#"{"result": {"code": 60442}}"#,
                r#"{"result": "SECRET-60442"}"#,
            ] {
                yard.answer_for("LoginCode", "ask", "35", sent);
                let err = client.login_code("yd-crm", 35, "jo").unwrap_err();
                assert_eq!(
                    err.to_string(),
                    "the yard answered what footplate cannot read: LoginCode: the answer holds no code",
                    "{way}: {sent}"
                );
                assert!(!err.to_string().contains("60442"), "{way}: {sent}");
            }
        }
    }

    /// A page's outside links are listed, made and ended by the page and the
    /// link's name. The yard tells an address where it can; it stands in no
    /// `Debug`, no error of an answer that cannot be read, and no line of
    /// the log. A link is asked for once, whatever the yard answers: a
    /// second call would make a second link.
    #[test]
    fn a_page_s_outside_links_are_asked_and_no_address_is_told() {
        const SECRET: &str = "Zk3vQ9x_7hTnP2mWc4aLr8";
        let yard = Yard::start_tcp();
        let client = yard.client();
        let err = client.links_of_page("pg-new", "jo").unwrap_err();
        assert_eq!(err.to_string(), "no such method LinksOfPage");
        assert!(reads("LinksOfPage") && !reads("MakePageLink") && !reads("EndPageLink"));

        let address = format!("https://s-41.preview.example.net/{SECRET}");
        let row = json!({"id": "3f9a1c02", "page": "pg-new", "version": 2,
            "expires": "2027-01-04T09:30:00Z", "by": "jo", "address": address});
        yard.answer(
            "LinksOfPage",
            &json!({"result": [{"id": "8be40d67", "by": "jo"}, row]}).to_string(),
        );
        let links = client.links_of_page("pg-new", "jo").unwrap();
        assert_eq!((links[0].version, links[0].address.as_deref()), (0, None));
        assert_eq!(links[1].address.as_deref(), Some(address.as_str()));
        yard.answer("LinksOfPage", r#"{"result": null}"#);
        assert_eq!(client.links_of_page("pg-new", "jo").unwrap(), vec![]);

        yard.answer("MakePageLink", &json!({ "result": row }).to_string());
        let made = client.make_page_link("pg-new", 2, 30, "jo").unwrap();
        assert_eq!(made, links[1]);
        assert_eq!(
            yard.asked("MakePageLink"),
            [json!({"page": "pg-new", "version": 2, "days": 30, "actor": "jo"})]
        );
        yard.answer("EndPageLink", r#"{"result": {"id": "3f9a1c02"}}"#);
        client.end_page_link("pg-new", "3f9a1c02", "jo").unwrap();
        assert_eq!(
            yard.asked("EndPageLink"),
            [json!({"page": "pg-new", "link": "3f9a1c02", "actor": "jo"})]
        );
        let printed = format!("{made:?} {links:?}");
        assert!(printed.contains("3f9a1c02") && !printed.contains(SECRET));

        // An answer that is no link, in whatever shape: the error names the
        // call alone.
        take_said();
        for sent in [
            json!({ "result": address }),
            json!({"result": {"id": "3f9a1c02", "version": address}}),
            json!({"result": {"address": address}}),
            json!({"result": [address]}),
            json!(address),
            json!({"error": address}),
        ] {
            for method in ["LinksOfPage", "MakePageLink"] {
                yard.answer(method, &sent.to_string());
                let err = match method {
                    "LinksOfPage" => client.links_of_page("pg-new", "jo").unwrap_err(),
                    _ => client.make_page_link("pg-new", 0, 7, "jo").unwrap_err(),
                };
                assert_eq!(
                    err.to_string(),
                    format!(
                        "the yard answered what footplate cannot read: {method}: the answer cannot be read"
                    ),
                    "{sent}"
                );
                assert!(!format!("{err:?}").contains(SECRET), "{sent}");
            }
        }
        let said = take_said().join("\n");
        assert!(!said.contains(SECRET), "{said}");

        // A yard that replaces itself is not asked again for a link.
        let before = yard.asked("MakePageLink").len();
        yard.answer(
            "MakePageLink",
            r#"{"error": {"code": "replacing", "message": "the server is replacing itself"}}"#,
        );
        let err = client.make_page_link("pg-new", 0, 7, "jo").unwrap_err();
        assert_eq!(err.to_string(), "the server is replacing itself");
        assert_eq!(yard.asked("MakePageLink").len(), before + 1);
    }

    /// A mapping card's held messages and a hook delivery's whole body are
    /// asked by the socket and at an address alike: the first by the card
    /// and the person it asks, the second by the delivery's seq, which the
    /// yard sends as a base64 string. A yard from before either says no
    /// such method, one that pruned the body says not-found, and a string
    /// that is no base64 is no answer. Both are reads, so a timeout on
    /// them says the yard did nothing.
    #[test]
    fn a_card_s_held_messages_and_a_delivery_s_body_are_asked_by_the_socket_and_at_an_address() {
        for yard in [Yard::start(), Yard::start_tcp()] {
            let client = yard.client();
            let way = client.place();
            let err = client.identity_held_payloads("yd-hi", 7, "jo").unwrap_err();
            assert_eq!(
                err.to_string(),
                "no such method IdentityHeldPayloads",
                "{way}"
            );
            let err = client.hook_payload(139).unwrap_err();
            assert_eq!(err.to_string(), "no such method HookPayload", "{way}");
            assert!(reads("IdentityHeldPayloads") && reads("HookPayload"));

            // The bodies come as the yard holds them, oldest first, and
            // whole: a JSON object and a plain line alike.
            yard.answer(
                "IdentityHeldPayloads",
                &json!({"result": [r#"{"text": "Hello"}"#, "plain words"]}).to_string(),
            );
            assert_eq!(
                client.identity_held_payloads("yd-hi", 7, "jo").unwrap(),
                [r#"{"text": "Hello"}"#, "plain words"],
                "{way}"
            );
            assert_eq!(
                yard.asked("IdentityHeldPayloads").last(),
                Some(&json!({"bead": "yd-hi", "ask": 7, "actor": "jo"})),
                "{way}"
            );
            let under = if client.is_remote() { "/user" } else { "" };
            assert!(
                yard.last_request().starts_with(&format!(
                    "POST {under}/call/IdentityHeldPayloads HTTP/1.1\r\n"
                )),
                "{way}: {}",
                yard.last_request()
            );
            // A card that holds none answers null, which reads as none.
            yard.answer("IdentityHeldPayloads", r#"{"result": null}"#);
            assert_eq!(
                client.identity_held_payloads("yd-hi", 7, "jo").unwrap(),
                Vec::<String>::new(),
                "{way}"
            );

            // A body is the bytes under the string, whatever they are: an
            // invalid UTF-8 one comes whole, for the window to read.
            let bytes: Vec<u8> = b"{\"text\": \"Hi\"}\xff".to_vec();
            yard.answer(
                "HookPayload",
                &json!({"result": BASE64.encode(&bytes)}).to_string(),
            );
            assert_eq!(client.hook_payload(139).unwrap(), bytes, "{way}");
            assert_eq!(
                yard.asked("HookPayload").last(),
                Some(&json!({"seq": 139})),
                "{way}"
            );
            // An empty body is null or "", and both are no bytes.
            for empty in [r#"{"result": null}"#, r#"{"result": ""}"#] {
                yard.answer("HookPayload", empty);
                assert_eq!(client.hook_payload(139).unwrap(), Vec::<u8>::new(), "{way}");
            }
            // A body the yard pruned is not found, in its words.
            yard.answer(
                "HookPayload",
                r#"{"error": {"code": "not-found", "message": "hook payload for event 139: not found"}}"#,
            );
            assert!(client.hook_payload(139).unwrap_err().not_found(), "{way}");
            // A string that is no base64 is no answer the yard gives.
            yard.answer("HookPayload", r#"{"result": "not base64!"}"#);
            assert!(
                matches!(client.hook_payload(139), Err(Error::Protocol(why)) if why.starts_with("HookPayload: ")),
                "{way}"
            );
        }
    }

    #[test]
    fn mail_peer() {
        let yard = Yard::start();
        yard.answer(
            "MailPeer",
            r#"{"result": {"peer": "north", "kind": "mail", "at": "2026-10-08T09:30:00Z"}}"#,
        );
        let queued = yard
            .client()
            .mail_peer("clerk", "north", "Is the ledger closed?", "jo", &[])
            .unwrap();
        assert_eq!(
            yard.asked("MailPeer"),
            vec![
                json!({"to": "clerk", "peer": "north", "text": "Is the ledger closed?", "actor": "jo"})
            ]
        );
        assert_eq!(
            queued,
            Queued {
                peer: "north".into(),
                kind: "mail".into(),
                at: "2026-10-08T09:30:00Z".into()
            }
        );

        // With files the mail names each hash with its name, and needs no
        // text.
        yard.client()
            .mail_peer(
                "clerk",
                "north",
                "",
                "jo",
                &[BlobFile {
                    hash: HASH.to_string(),
                    name: "ledger.csv".into(),
                }],
            )
            .unwrap();
        assert_eq!(
            yard.asked("MailPeer")[1],
            json!({"to": "clerk", "peer": "north", "text": "", "actor": "jo",
                "files": [{"hash": HASH, "name": "ledger.csv"}]})
        );
    }

    #[test]
    fn conversation_with_a_crew_member_and_with_one_of_a_linked_yard() {
        let yard = Yard::start();
        yard.answer(
            "Conversation",
            r#"{"result": [
                {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it?", "read": true},
                {"seq": 14, "at": "2026-10-08T09:31:00Z", "from": "jo", "to": "clerk@north", "text": "Is the ledger closed?", "read": false, "delivery": "queued"}
            ]}"#,
        );
        let letters = yard.client().conversation("jo", "yardmaster", 5).unwrap();
        assert_eq!(
            yard.asked("Conversation"),
            vec![json!({"a": "jo", "b": "yardmaster", "after": 5})]
        );
        assert_eq!(
            (
                letters[0].seq,
                letters[0].read,
                letters[0].delivery.as_str()
            ),
            (12, true, "")
        );
        assert_eq!(
            (letters[1].to.as_str(), letters[1].delivery.as_str()),
            ("clerk@north", "queued")
        );
    }

    /// A yard that holds the conversation with the yardmaster, the mails
    /// 1 to `n`.
    fn long_conversation(n: u64) -> Yard {
        let yard = Yard::start();
        yard.converse(
            "yardmaster",
            (1..=n)
                .map(|seq| json!({"seq": seq, "from": "yardmaster", "to": "jo", "text": "x"}))
                .collect(),
        );
        yard
    }

    #[test]
    fn a_conversation_is_read_from_its_newest_end_a_page_at_a_time() {
        let yard = long_conversation(120);
        let client = yard.client();
        let newest = client.conversation_page("jo", "yardmaster", 50, 0).unwrap();
        assert_eq!(
            (newest.letters.len(), newest.letters[0].seq, newest.more),
            (50, 71, true)
        );
        let before = client
            .conversation_page("jo", "yardmaster", 50, 71)
            .unwrap();
        assert_eq!(
            (before.letters[0].seq, before.letters[49].seq, before.more),
            (21, 70, true)
        );
        let oldest = client
            .conversation_page("jo", "yardmaster", 50, 21)
            .unwrap();
        assert_eq!((oldest.letters.len(), oldest.more), (20, false));
        assert_eq!(
            yard.asked("Conversation"),
            vec![
                json!({"a": "jo", "b": "yardmaster", "limit": 50}),
                json!({"a": "jo", "b": "yardmaster", "limit": 50, "before": 71}),
                json!({"a": "jo", "b": "yardmaster", "limit": 50, "before": 21}),
            ]
        );
        // What is new is read after a seq, as ever.
        assert_eq!(
            client.conversation("jo", "yardmaster", 118).unwrap().len(),
            2
        );
    }

    #[test]
    fn a_yard_that_refuses_pages_is_asked_for_the_conversation_whole() {
        let yard = long_conversation(120);
        yard.old();
        let page = yard
            .client()
            .conversation_page("jo", "yardmaster", 50, 0)
            .unwrap();
        assert_eq!((page.letters.len(), page.more), (120, false));
        assert_eq!(
            yard.asked("Conversation"),
            vec![
                json!({"a": "jo", "b": "yardmaster", "limit": 50}),
                json!({"a": "jo", "b": "yardmaster", "after": 0}),
            ]
        );
        // What it refuses whole as well is the refusal that is told.
        yard.answer(
            "Conversation",
            r#"{"error": {"code": "error", "message": "user nobody: not found"}}"#,
        );
        let err = yard
            .client()
            .conversation_page("jo", "nobody", 50, 0)
            .unwrap_err();
        assert!(err.to_string().contains("user nobody"), "{err}");
        assert_eq!(yard.asked("Conversation").len(), 4);
    }

    #[test]
    fn a_yard_that_answers_all_to_a_page_has_no_more() {
        let yard = Yard::start();
        let letters: Vec<Value> = (1..=120)
            .map(|seq| json!({"seq": seq, "from": "yardmaster", "to": "jo", "text": "x"}))
            .collect();
        yard.answer("Conversation", &json!({ "result": letters }).to_string());
        let page = yard
            .client()
            .conversation_page("jo", "yardmaster", 50, 0)
            .unwrap();
        assert_eq!((page.letters.len(), page.more), (120, false));
        assert_eq!(yard.asked("Conversation").len(), 1);
    }

    #[test]
    fn a_long_reply_comes_in_chunks() {
        let yard = Yard::start();
        let text = "x".repeat(4000);
        let letters: Vec<Value> = (1..=20)
            .map(|seq| json!({"seq": seq, "from": "yardmaster", "to": "jo", "text": text}))
            .collect();
        yard.answer_chunked(
            "Conversation",
            &json!({ "result": letters }).to_string(),
            1000,
        );
        let got = yard.client().conversation("jo", "yardmaster", 0).unwrap();
        assert_eq!(got.len(), 20);
        assert_eq!(got[19].seq, 20);
        assert_eq!(got[19].text, text);
    }

    #[cfg(unix)]
    #[test]
    fn no_yard_is_an_error_and_no_panic() {
        let dir = tempfile::tempdir().unwrap();
        // The socket is missing.
        let missing = Client::new(dir.path().join("yard.sock"));
        assert!(matches!(missing.head(), Err(Error::Down(_))));
        assert!(matches!(missing.events(0, QUIET), Err(Error::Down(_))));
        // A sealed call needs an address before it can try to connect.
        assert!(matches!(
            missing.outer_post(&[], None, false, None),
            Err(Error::Protocol(why)) if why == "a sealed call of a yard with no address"
        ));
        // The file is there and nothing listens: the server is down.
        let yard = Yard::start();
        let client = yard.client();
        let socket = yard.socket().to_path_buf();
        yard.stop_listening();
        assert!(socket.exists());
        assert!(matches!(client.head(), Err(Error::Down(_))));
        assert!(matches!(
            client.mail("yardmaster", "hello", "jo", &[], ""),
            Err(Error::Down(_))
        ));
    }

    #[test]
    fn what_is_no_reply_is_an_error_and_no_panic() {
        let yard = Yard::start();
        let said = |status: u16| {
            format!(
                "call failed: request=none method=POST path=/call/Head outcome=unreadable status={status} timeout=30s"
            )
        };
        yard.answer("Head", "not JSON");
        assert!(matches!(yard.client().head(), Err(Error::Protocol(_))));
        assert_eq!(take_said(), [said(200)]);
        // A reply that came whole and is not the shape asked for is no
        // failed exchange: the call leaves no line.
        yard.answer("Head", r#"{"result": "twelve"}"#);
        assert!(matches!(yard.client().head(), Err(Error::Protocol(_))));
        assert_eq!(take_said(), Vec::<String>::new());
        yard.answer_status("Head", 500, "{}");
        assert!(matches!(yard.client().head(), Err(Error::Protocol(_))));
        assert_eq!(take_said(), [said(500)]);
    }

    /// As [`answering`], but each connection is held open after `reply`, as
    /// one whose rest is slow to come.
    fn holding(reply: Vec<u8>) -> (String, thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let finished = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut asked = [0u8; 1024];
            let _ = conn.read(&mut asked);
            let _ = conn.write_all(&reply);
            // The client closes after its timeout; waiting for that is both
            // the fixture's release and the end of this one-request server.
            let mut rest = [0u8; 1];
            while conn.read(&mut rest).unwrap_or(0) != 0 {}
        });
        (address, finished)
    }

    /// A call that fails leaves one line, with the edge's id where the head
    /// of the answer carried one, and `none` where it did not (a yard with
    /// no edge in front, an edge from before the header, a value that is no
    /// id): refused by the yard or by the edge, cut off, slow after its
    /// head, answered by the edge's own gateway error, and not answered at
    /// all. One that answers leaves none. Each line is kept in the log as
    /// well, led by the time, and a log at its cap is moved aside for a new
    /// one ([`log`]).
    #[test]
    fn a_failed_call_leaves_one_line_with_the_edge_s_request_id() {
        use chrono::SubsecRound as _;
        let dir = tempfile::tempdir().unwrap();
        let file = keep_in(dir.path());
        let started = chrono::Local::now().trunc_subsecs(3).fixed_offset();
        let mut said_all = Vec::new();
        let answer = |status: &str, headers: &str, body: &str| {
            format!(
                "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .into_bytes()
        };
        // Says more than it sends, as an answer cut off or slow in its body.
        let short = b"HTTP/1.1 200 OK\r\nX-Edge-Request: r-5\r\nContent-Length: 50\r\n\r\nshort";
        let refusal = r#"{"error": {"code": "no-such", "message": "no"}}"#;
        let long = format!("X-Edge-Request: r-{}\r\n", "0".repeat(EDGE_REQUEST_MOST));
        // What the listener sends, whether it holds the connection after,
        // and the id, outcome and status the line says.
        let cases = [
            (
                "the yard's refusal",
                answer("200 OK", "X-Edge-Request: r-1\r\n", refusal),
                false,
                "r-1",
                "refused",
                "200",
            ),
            (
                "the device out",
                answer(
                    "401 Unauthorized",
                    "WWW-Authenticate: Bearer\r\nX-Edge-Request: r-2\r\n",
                    "Unauthorized\n",
                ),
                false,
                "r-2",
                "refused",
                "401",
            ),
            (
                "turned away by a gateway, neither header",
                answer(
                    "401 Unauthorized",
                    "X-Edge-Request: r-9\r\n",
                    "the gateway's token is missing: the X-Edge-JWT header is not on the request\n",
                ),
                false,
                "r-9",
                "refused",
                "401",
            ),
            (
                "the session out, at the edge",
                answer(
                    "401 Unauthorized",
                    "X-Edge-Refusal: session\r\nX-Edge-Request: r-3\r\n",
                    "",
                ),
                false,
                "r-3",
                "refused",
                "401",
            ),
            (
                "the edge's own gateway error",
                answer("504 Gateway Timeout", "X-Edge-Request: r-4\r\n", "too slow"),
                false,
                "r-4",
                "unreadable",
                "504",
            ),
            (
                "cut off in its body",
                short.to_vec(),
                false,
                "r-5",
                "down",
                "200",
            ),
            (
                "slow in its body",
                short.to_vec(),
                true,
                "r-5",
                "timeout",
                "200",
            ),
            (
                "no id: an edge from before the header",
                answer("401 Unauthorized", "", ""),
                false,
                "none",
                "refused",
                "401",
            ),
            (
                "no id: two words",
                answer("401 Unauthorized", "X-Edge-Request: r 6\r\n", ""),
                false,
                "none",
                "refused",
                "401",
            ),
            (
                "no id: too long",
                answer("401 Unauthorized", &long, ""),
                false,
                "none",
                "refused",
                "401",
            ),
            (
                "hung up before any answer",
                Vec::new(),
                false,
                "none",
                "down",
                "none",
            ),
            (
                "no answer in time",
                Vec::new(),
                true,
                "none",
                "timeout",
                "none",
            ),
        ];
        // Only the held ones are meant to run out of their wait: the rest
        // are given so long a one that a busy machine never decides them.
        let (brief, ample) = (Duration::from_millis(100), Duration::from_secs(5));
        for (name, reply, held, id, outcome, status) in cases {
            let (address, wait, finished) = match held {
                true => {
                    let (address, finished) = holding(reply);
                    (address, brief, Some(finished))
                }
                false => (answering(reply), ample, None),
            };
            let client = Client::remote(Address::parse(&address).unwrap(), TOKEN);
            let Err(err) = client.call_once("Head", &json!({}), wait) else {
                panic!("{name}: the call answered");
            };
            if let Some(finished) = finished {
                finished.join().unwrap();
            }
            assert_eq!(err.outcome(), outcome, "{name}: {err:?}");
            let said = take_said();
            assert_eq!(
                said,
                [format!(
                    "call failed: request={id} method=POST path=/call/Head outcome={outcome} status={status} timeout={wait:?}"
                )],
                "{name}"
            );
            said_all.extend(said);
        }

        let address = answering(answer(
            "200 OK",
            "X-Edge-Request: r-8\r\n",
            r#"{"result": 4}"#,
        ));
        let client = Client::remote(Address::parse(&address).unwrap(), TOKEN);
        assert!(client.call_once("Head", &json!({}), ample).is_ok());
        assert_eq!(take_said(), Vec::<String>::new());

        // The log has each line said, in order, led by the time it was
        // said, and nothing of the call that answered.
        let kept = std::fs::read_to_string(&file).unwrap();
        let mut kept_lines = Vec::new();
        for entry in kept.lines() {
            let (at, line) = entry.split_once(' ').unwrap();
            let at = chrono::DateTime::parse_from_rfc3339(at).unwrap();
            assert!(started <= at && at <= chrono::Local::now(), "{entry}");
            kept_lines.push(line.to_string());
        }
        assert_eq!(kept_lines, said_all);

        // A log at its cap is moved aside whole when a line comes, and the
        // line begins another: the history is there, and the log is not
        // left to grow.
        let full = "a".repeat(usize::try_from(log::CAP).unwrap());
        std::fs::write(&file, &full).unwrap();
        let address = answering(Vec::new());
        let client = Client::remote(Address::parse(&address).unwrap(), TOKEN);
        assert!(client.call_once("Head", &json!({}), ample).is_err());
        let said = take_said();
        assert_eq!(said.len(), 1, "{said:?}");
        let kept = std::fs::read_to_string(&file).unwrap();
        assert_eq!(kept.lines().count(), 1, "{kept}");
        assert!(kept.ends_with(&format!(" {}\n", said[0])), "{kept}");
        assert_eq!(
            std::fs::read_to_string(file.with_extension("log.1")).unwrap(),
            full
        );
    }

    /// A 401 is told by its head, never by its words. Only the yard's own
    /// challenge, `WWW-Authenticate: Bearer`, says the device is out, and
    /// the edge's header says the session is. A 401 with neither, as the
    /// yard's web view answers a stream the edge sent it by mistake
    /// (yardr-hosted-c0sb), says nothing of the device: it is not said in
    /// the words of a device that is out.
    #[test]
    fn a_401_says_the_device_is_out_only_with_the_yard_s_challenge() {
        let gateway =
            "the gateway's token is missing: the X-Edge-JWT header is not on the request\n";
        for (name, headers, body, want) in [
            (
                "the yard's own",
                "WWW-Authenticate: Bearer\r\n",
                "Unauthorized\n",
                "device",
            ),
            (
                "in any case, with parameters",
                "www-authenticate: bearer realm=\"yardr\"\r\n",
                "",
                "device",
            ),
            (
                "among several challenges",
                "WWW-Authenticate: Basic realm=\"x\", Bearer\r\n",
                "",
                "device",
            ),
            (
                "in a header of its own",
                "WWW-Authenticate: Basic realm=\"x\"\r\nWWW-Authenticate: Bearer\r\n",
                "",
                "device",
            ),
            (
                "another scheme",
                "WWW-Authenticate: Basic realm=\"Bearer\"\r\n",
                "",
                "gateway",
            ),
            ("the web gateway's, neither header", "", gateway, "gateway"),
            (
                "the edge's, whatever else the head offers",
                "X-Edge-Refusal: session\r\nWWW-Authenticate: Bearer\r\n",
                "",
                "session",
            ),
        ] {
            let reply = format!(
                "HTTP/1.1 401 Unauthorized\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .into_bytes();
            let client = Client::remote(Address::parse(&answering(reply)).unwrap(), TOKEN);
            let err = client.head().unwrap_err();
            let (kind, said) = match &err {
                Error::NotLetIn => ("device", "this device is no longer let in"),
                Error::NotSignedIn => ("session", "this session is no longer signed in"),
                Error::Gateway => (
                    "gateway",
                    "a gateway turned the request away (401), which does not mean this device is out",
                ),
                other => panic!("{name}: {other:?}"),
            };
            assert_eq!((kind, err.to_string().as_str()), (want, said), "{name}");
            // The words of a device that is out are said of that alone.
            assert_eq!(
                err.to_string().contains("this device is no longer let in"),
                want == "device",
                "{name}"
            );
        }
        take_said();
    }

    /// The id is one short token, so the line stays one line of words; what
    /// is not known stands as `none`, and every outcome has its word.
    #[test]
    fn the_edge_s_id_is_one_short_token_and_the_line_says_what_it_does_not_know() {
        assert_eq!(edge_request("r-0123abcd").as_deref(), Some("r-0123abcd"));
        for no in ["", "r 1", "r\t1", "r-é", &"x".repeat(EDGE_REQUEST_MOST + 1)] {
            assert_eq!(edge_request(no), None, "{no:?}");
        }
        let sent = Sent {
            verb: "GET",
            path: "/me",
            limit: None,
            request: None,
            status: None,
        };
        assert_eq!(
            sent.line(&Error::NoDevice),
            "call failed: request=none method=GET path=/me outcome=refused status=none timeout=none"
        );
        for (err, outcome) in [
            (Error::Down(io::ErrorKind::ConnectionReset.into()), "down"),
            (Error::Down(io::ErrorKind::TimedOut.into()), "timeout"),
            (Error::Down(io::ErrorKind::WouldBlock.into()), "timeout"),
            (
                Error::Slow {
                    idempotent: true,
                    sent: true,
                },
                "timeout",
            ),
            (
                Error::Slow {
                    idempotent: false,
                    sent: false,
                },
                "timeout",
            ),
            (Error::Silent, "timeout"),
            (Error::NotLetIn, "refused"),
            (Error::NotSignedIn, "refused"),
            (Error::Gateway, "refused"),
            (Error::Protocol("no".into()), "unreadable"),
        ] {
            assert_eq!(err.outcome(), outcome, "{err:?}");
        }
    }

    #[test]
    fn a_call_refused_by_a_server_that_replaces_itself_is_made_again() {
        let yard = Yard::start();
        yard.answer("Head", r#"{"result": 4}"#);
        yard.answer_once_status(
            "Head",
            503,
            r#"{"error": {"code": "replacing", "message": "the server is replacing itself"}}"#,
        );
        assert_eq!(yard.client().head().unwrap(), 4);
        assert_eq!(yard.asked("Head").len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_call_names_the_client_and_no_revision() {
        let yard = Yard::start();
        yard.answer("Head", r#"{"result": 0}"#);
        yard.client().head().unwrap();
        let request = yard.last_request();
        assert!(
            request.starts_with("POST /call/Head HTTP/1.1\r\n"),
            "{request}"
        );
        assert!(
            request.contains(&format!(
                "X-Yardr-Client: footplate/{}\r\n",
                env!("CARGO_PKG_VERSION")
            )),
            "{request}"
        );
        assert!(
            !request.to_ascii_lowercase().contains("x-yardr-revision"),
            "{request}"
        );
    }

    #[test]
    fn the_stream_gives_the_events_after_a_seq_until_it_ends() {
        let yard = Yard::start();
        yard.emit(r#"{"seq": 12, "kind": "mail", "actor": "yardmaster", "data": {"text": "Shall I land it?", "to": "jo", "to_user": true}, "at": "2026-10-08T09:30:00Z"}"#);
        yard.emit(r#"{"seq": 15, "kind": "mail_read", "data": {"reader": "jo", "through": 12}}"#);
        let mut events = yard.client().events(11, QUIET).unwrap();

        let mail = events.next().unwrap().unwrap();
        assert_eq!(
            (
                mail.seq,
                mail.kind.as_str(),
                mail.actor.as_str(),
                mail.at.as_str()
            ),
            (12, "mail", "yardmaster", "2026-10-08T09:30:00Z")
        );
        assert_eq!(
            (mail.text("to"), mail.text("text"), mail.flag("to_user")),
            ("jo", "Shall I land it?", true)
        );
        assert_eq!(mail.text("to_peer"), "");

        let read = events.next().unwrap().unwrap();
        assert_eq!(
            (
                read.kind.as_str(),
                read.text("reader"),
                read.number("through")
            ),
            ("mail_read", "jo", 12)
        );

        // What happens while the stream is open comes as it happens: an
        // event of a kind and with fields footplate does not know, and one
        // with no data at all.
        yard.emit(r#"{"seq": 16, "kind": "bead_sung", "actor": "yard", "id": "e-16", "data": {"verse": 2}}"#);
        yard.emit(r#"{"seq": 17, "kind": "crew_started"}"#);
        let other = events.next().unwrap().unwrap();
        assert_eq!((other.seq, other.kind.as_str()), (16, "bead_sung"));
        let bare = events.next().unwrap().unwrap();
        assert_eq!((bare.seq, bare.data.len()), (17, 0));

        assert_eq!(yard.streams_asked(), vec![11]);
        // The server goes away: the stream ends, and nothing panics.
        yard.stop();
        assert!(events.next().is_none());
    }

    #[test]
    fn the_stream_gives_only_what_is_after_the_seq() {
        let yard = Yard::start();
        yard.emit(r#"{"seq": 3, "kind": "mail"}"#);
        yard.emit(r#"{"seq": 4, "kind": "mail"}"#);
        let mut events = yard.client().events(3, QUIET).unwrap();
        assert_eq!(events.next().unwrap().unwrap().seq, 4);
    }

    /// A session's screen as the yard streams it: the frames' bytes, a beat
    /// that brings none, and why it ended, with the session's name as it is
    /// and not as the query carries it.
    #[test]
    fn a_session_s_screen_is_streamed_until_it_says_why_it_ended() {
        let yard = Yard::start();
        yard.screen(&[
            crate::fake::screen_frame(0, Some((400, 120)), "\u{1b}[1;1H❯"),
            r#"{"at": 5000}"#.to_string(),
        ]);
        let mut lines = yard.client().screen_stream("a b/c&d=é").unwrap();
        let first = lines.next().unwrap().unwrap();
        assert_eq!(
            (first.at, first.cols, first.rows, first.full),
            (Some(0), 400, 120, true)
        );
        assert_eq!(first.frame().unwrap(), "\u{1b}[1;1H❯".as_bytes());
        let beat = lines.next().unwrap().unwrap();
        assert_eq!((beat.at, beat.frame()), (Some(5000), None));
        yard.screen_says(&crate::fake::screen_frame(5200, None, "x"));
        let change = lines.next().unwrap().unwrap();
        assert!(!change.full);
        assert_eq!(change.frame().unwrap(), b"x");
        yard.screen_says(r#"{"ended": "the pane closed"}"#);
        let last = lines.next().unwrap().unwrap();
        assert_eq!(
            (last.at, last.ended.as_deref()),
            (None, Some("the pane closed"))
        );
        assert!(lines.next().is_none());
        assert_eq!(yard.screens_asked(), ["a b/c&d=é"]);
    }

    /// How long a test's stream is read with nothing said: long enough
    /// that the tests of what it says never see it run out.
    const QUIET: Duration = Duration::from_secs(60);

    /// A stream at a port of this machine: the answer's head, then each
    /// part after its pause, written as it is. It is held open a while
    /// after the last part, as a stream that says nothing more is.
    fn streaming(parts: Vec<(Duration, Vec<u8>)>) -> Client {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut asked = [0u8; 1024];
            let _ = conn.read(&mut asked);
            let _ = conn.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n",
            );
            for (pause, part) in parts {
                thread::sleep(pause);
                let _ = conn.write_all(&part);
            }
            thread::sleep(Duration::from_secs(2));
        });
        Client::remote(Address::parse(&address).unwrap(), TOKEN)
    }

    /// An event as a chunk of the stream: its size line, the line, and
    /// the line break that ends the chunk.
    fn chunk(event: &str) -> Vec<u8> {
        let line = format!("{event}\n");
        format!("{:x}\r\n{line}\r\n", line.len()).into_bytes()
    }

    /// A stream that says nothing for as long as it is read is said to be
    /// silent between two events, and read on: what comes next is read
    /// whole, even where the silence fell inside a chunk's size line.
    #[test]
    fn a_silent_stream_is_said_so_between_two_events_and_read_on() {
        let first = r#"{"seq": 21, "kind": "mail"}"#;
        let second = chunk(r#"{"seq": 22, "kind": "noted", "bead": "yd-shed"}"#);
        let pause = Duration::from_millis(400);
        let client = streaming(vec![
            (Duration::ZERO, chunk(first)),
            (pause, second[..1].to_vec()),
            (pause, second[1..].to_vec()),
        ]);
        let mut events = client.events(20, Duration::from_millis(100)).unwrap();
        assert_eq!(events.next().unwrap().unwrap().seq, 21);
        let mut silences = 0;
        let event = loop {
            match events.next().unwrap() {
                Err(Error::Silent) => silences += 1,
                other => break other.unwrap(),
            }
        };
        assert!(silences >= 2, "{silences}");
        assert_eq!((event.seq, event.bead.as_str()), (22, "yd-shed"));
    }

    /// A stream that times out in the middle of an event has ended: what
    /// of the event came cannot be read on from, and the timeout is said
    /// plainly.
    #[test]
    fn a_stream_that_stops_in_the_middle_of_an_event_has_ended() {
        let whole = chunk(r#"{"seq": 21, "kind": "mail"}"#);
        let client = streaming(vec![(Duration::ZERO, whole[..12].to_vec())]);
        let mut events = client.events(20, Duration::from_millis(100)).unwrap();
        let Err(err) = events.next().unwrap() else {
            panic!("the partial event was complete");
        };
        assert!(
            matches!(
                &err,
                Error::Slow {
                    idempotent: true,
                    sent: true
                }
            ),
            "{err:?}"
        );
        assert_eq!(err.to_string(), "the yard is slow to answer; trying again");
    }

    /// A stream whose answer does not come is asked once more, then said
    /// to be slow in plain words; the wait stays bounded, as the follower's
    /// stop could not reach it before.
    #[test]
    fn a_stream_that_does_not_answer_is_not_waited_for_without_end() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let held = thread::spawn(move || {
            let (conn, _) = listener.accept().unwrap();
            thread::sleep(Duration::from_secs(2));
            drop(conn);
        });
        let client = Client::remote(Address::parse(&address).unwrap(), TOKEN);
        let asked = Instant::now();
        let Err(err) = client.events(20, Duration::from_millis(100)) else {
            panic!("a held stream opened");
        };
        assert!(
            matches!(
                err,
                Error::Slow {
                    idempotent: true,
                    sent: true
                }
            ),
            "{err:?}"
        );
        assert_eq!(err.to_string(), "the yard is slow to answer; trying again");
        assert!(asked.elapsed() < Duration::from_secs(1));
        held.join().unwrap();
    }

    /// A yard that never answers within the timeout is said to be slow, in
    /// plain words, and not the raw OS error (on macOS a slow unix socket
    /// reads as EAGAIN, "os error 35"): a GET is asked again, and one that
    /// answers then shows no error, while anything else is asked once,
    /// since it may have run.
    #[test]
    fn a_slow_yard_is_said_plainly_and_a_get_is_asked_again() {
        // On Windows Yard::start() is the TCP yard, so the socket arm is
        // unix's alone.
        #[cfg(unix)]
        let yards = vec![Yard::start(), Yard::start_tcp()];
        #[cfg(not(unix))]
        let yards = vec![Yard::start()];
        // The wait where an answer, or at least its head, has to arrive
        // within it: the GET answered the second time, and the calls after
        // the loop whose body stops. A try that gives up waits all of it, so
        // each of these costs a second; they have that room because a loaded
        // machine missed an answer at 100 ms.
        let answering = Duration::from_secs(1);
        for yard in yards {
            let client = yard.client();
            let way = client.place();
            let slow = Duration::from_millis(100);
            // Each try that gave up leaves a line, with no edge id: no head
            // came to carry one. It names the wait it gave up at, as a
            // `Duration` prints it.
            let gave_up = |method: &str, path: &str, timeout: &str| {
                format!(
                    "call failed: request=none method={method} path={path} outcome=timeout status=none timeout={timeout}"
                )
            };
            yard.answer("Head", r#"{"result": 4}"#);
            yard.answer("Crew", r#"{"result": []}"#);
            // A GET the yard never answers is asked again, then said
            // plainly.
            yard.stall("/call/Head");
            let Err(err) = client.send("GET", "/call/Head", "", "", Some(slow), true) else {
                panic!("{way}: a stalled yard answered");
            };
            assert!(
                matches!(
                    err,
                    Error::Slow {
                        idempotent: true,
                        sent: true
                    }
                ),
                "{way}: {err:?}"
            );
            assert_eq!(
                err.to_string(),
                "the yard is slow to answer; trying again",
                "{way}"
            );
            assert!(!err.to_string().contains("os error"), "{way}: {err}");
            assert_noted(2, || yard.asked("Head").len(), &way);
            assert_eq!(
                take_said(),
                [
                    gave_up("GET", "/call/Head", "100ms"),
                    gave_up("GET", "/call/Head", "100ms")
                ],
                "{way}"
            );
            // A GET that answers the second time shows no error.
            yard.stall_once("/call/Crew");
            let Ok((status, mut body)) =
                client.send("GET", "/call/Crew", "", "", Some(answering), true)
            else {
                panic!("{way}: the second try failed");
            };
            assert_eq!(status, 200, "{way}");
            let mut bytes = Vec::new();
            body.read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, br#"{"result": []}"#, "{way}");
            assert_noted(2, || yard.asked("Crew").len(), &way);
            // The try that gave up said so, though the call went on to answer.
            assert_eq!(take_said(), [gave_up("GET", "/call/Crew", "1s")], "{way}");
            // Anything else is asked once, and says it may have run.
            yard.stall("/call/Mail");
            let Err(err) = client.call_once("Mail", &json!({}), slow) else {
                panic!("{way}: a stalled yard answered");
            };
            assert!(
                matches!(
                    err,
                    Error::Slow {
                        idempotent: false,
                        sent: true
                    }
                ),
                "{way}: {err:?}"
            );
            assert_eq!(
                err.to_string(),
                "the yard did not answer in time, and the action may or may not have happened",
                "{way}"
            );
            assert!(!err.to_string().contains("os error"), "{way}: {err}");
            assert_noted(1, || yard.asked("Mail").len(), &way);
            assert_eq!(
                take_said(),
                [gave_up("POST", "/call/Mail", "100ms")],
                "{way}"
            );
            // A read is a POST too, and changed nothing: it is said to be
            // slow, as a GET is, not to have maybe run. Only a GET is asked
            // again, so it is asked once.
            yard.stall("/call/Flows");
            let Err(err) = client.call_once("Flows", &json!({}), slow) else {
                panic!("{way}: a stalled yard answered");
            };
            assert!(
                matches!(
                    err,
                    Error::Slow {
                        idempotent: true,
                        sent: true
                    }
                ),
                "{way}: {err:?}"
            );
            assert_eq!(
                err.to_string(),
                "the yard is slow to answer; trying again",
                "{way}"
            );
            assert_noted(1, || yard.asked("Flows").len(), &way);
            assert_eq!(
                take_said(),
                [gave_up("POST", "/call/Flows", "100ms")],
                "{way}"
            );
            // A stream whose head never comes is said plainly too.
            yard.stall("/events");
            let before = yard.requests();
            let Err(err) = client.events(20, slow) else {
                panic!("{way}: a stalled stream opened");
            };
            assert!(
                matches!(
                    err,
                    Error::Slow {
                        idempotent: true,
                        sent: true
                    }
                ),
                "{way}: {err:?}"
            );
            assert_eq!(
                err.to_string(),
                "the yard is slow to answer; trying again",
                "{way}"
            );
            assert_noted(before + 2, || yard.requests(), &way);
            assert_eq!(
                take_said(),
                [
                    gave_up("GET", "/events?after=20", "100ms"),
                    gave_up("GET", "/events?after=20", "100ms")
                ],
                "{way}"
            );
        }

        // The same retry covers a response body that starts but times out
        // before it is complete. The second answer is read whole.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let reply = br#"{"user":"jo","said_by":"laptop","yard":"south"}"#;
        let server = thread::spawn(move || {
            let read_head = |conn: &std::net::TcpStream| {
                let mut reader = BufReader::new(conn.try_clone().unwrap());
                let mut line = String::new();
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                        break;
                    }
                }
            };
            let (mut first, _) = listener.accept().unwrap();
            read_head(&first);
            write!(
                first,
                "HTTP/1.1 200 OK\r\nX-Edge-Request: r-first\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                reply.len()
            )
            .unwrap();
            first.write_all(&reply[..2]).unwrap();
            first.flush().unwrap();

            let (mut second, _) = listener.accept().unwrap();
            read_head(&second);
            write!(
                second,
                "HTTP/1.1 200 OK\r\nX-Edge-Request: r-second\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                reply.len()
            )
            .unwrap();
            second.write_all(reply).unwrap();
        });
        let client = Client::remote(Address::parse(&address).unwrap(), TOKEN);
        let (status, bytes, request, _) = client
            .get_body("/me", "", Some(answering), |_| true)
            .unwrap();
        assert_eq!(status, 200);
        assert_eq!(bytes, reply);
        // The answer read whole is the second's, and the try that timed out
        // in its body left its line, with the id its head carried.
        assert_eq!(request.as_deref(), Some("r-second"));
        assert_eq!(
            take_said(),
            [
                "call failed: request=r-first method=GET path=/me outcome=timeout status=200 timeout=1s"
            ]
        );
        server.join().unwrap();

        // A call whose head came and whose body stops is told by the call
        // too: a read is slow, a write may have run. Neither is asked again.
        let short = b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\nshort".to_vec();
        for (method, idempotent) in [("Flows", true), ("Mail", false)] {
            let (address, finished) = holding(short.clone());
            let client = Client::remote(Address::parse(&address).unwrap(), TOKEN);
            let Err(err) = client.call_once(method, &json!({}), answering) else {
                panic!("{method}: a body that stops answered");
            };
            finished.join().unwrap();
            assert!(
                matches!(
                    &err,
                    Error::Slow {
                        idempotent: said,
                        sent: true
                    } if *said == idempotent
                ),
                "{method}: {err:?}"
            );
            assert_eq!(
                take_said(),
                [format!(
                    "call failed: request=none method=POST path=/call/{method} outcome=timeout status=200 timeout=1s"
                )],
                "{method}"
            );
        }

        // A sealed call says the same, by the call, which the exchange under
        // it does not know. It is asked once: a write that may have run is
        // never sent again.
        let yard = Yard::start_tcp();
        let yard_key = crate::e2e::parse_channel_public(&yard.channel_public()).unwrap();
        yard.pair("K7QM-2XPD");
        let edge = Router::start(&yard, SESSION);
        let device = crate::e2e::ChannelKey::generate().unwrap();
        let paired = pair_hosted_sealed(
            &Address::parse(edge.address()).unwrap(),
            "K7QM-2XPD",
            SESSION,
            "",
            &device.private,
            &yard_key,
        )
        .unwrap();
        let client = edge.client_sealed(&paired.token, SESSION, device.private, yard_key);
        for (method, read, words) in [
            (
                "Mail",
                false,
                "the yard did not answer in time, and the action may or may not have happened",
            ),
            ("Flows", true, "the yard is slow to answer; trying again"),
        ] {
            yard.stall(&format!("/call/{method}"));
            let Err(err) = client.call_once(method, &json!({}), Duration::from_millis(100)) else {
                panic!("sealed {method}: a stalled yard answered");
            };
            assert!(
                matches!(&err, Error::Slow { idempotent, sent: true } if *idempotent == read),
                "sealed {method}: {err:?}"
            );
            assert_eq!(err.to_string(), words, "sealed {method}");
            assert_eq!(crate::model::answer_lost(&err), !read, "sealed {method}");
            assert_noted(1, || yard.asked(method).len(), &format!("sealed {method}"));
        }
    }

    /// A connect that gave up for its timeout sent nothing: a write says
    /// so, and that it is safe to send again, while a read is slow, as any
    /// other of its timeouts. A connect refused any other way says the
    /// yard is down, as ever. (No test waits out the connect's own ten
    /// seconds against a network that drops: this drives the mapping a
    /// failed connect takes.)
    #[test]
    fn a_connect_that_gave_up_says_nothing_was_sent() {
        for kind in [io::ErrorKind::TimedOut, io::ErrorKind::WouldBlock] {
            let err = connect_error(Error::Down(io::Error::new(kind, "the test gave up")), false);
            assert!(
                matches!(
                    err,
                    Error::Slow {
                        idempotent: false,
                        sent: false
                    }
                ),
                "{kind:?}: {err:?}"
            );
            assert_eq!(
                err.to_string(),
                "the yard did not answer in time, and nothing was sent; it is safe to send again",
                "{kind:?}"
            );
            assert!(!err.to_string().contains("gave up"), "{kind:?}: {err}");
            let err = connect_error(Error::Down(io::Error::new(kind, "the test gave up")), true);
            assert!(
                matches!(
                    err,
                    Error::Slow {
                        idempotent: true,
                        sent: false
                    }
                ),
                "{kind:?}: {err:?}"
            );
            assert_eq!(
                err.to_string(),
                "the yard is slow to answer; trying again",
                "{kind:?}"
            );
        }
        // Anything else of a connect is down, as ever.
        let err = connect_error(
            Error::Down(io::Error::new(io::ErrorKind::ConnectionRefused, "refused")),
            false,
        );
        assert!(matches!(err, Error::Down(_)), "{err:?}");
        let err = connect_error(Error::Protocol("no".into()), false);
        assert!(matches!(err, Error::Protocol(_)), "{err:?}");
    }

    /// What a sealed call says of a wait that ran out, by where it ran out
    /// and by whether the call reads: connecting, sending or waiting for the
    /// answer's head, reading its body, and in the handshake before the call,
    /// which gives up in the same three ways. What is no timeout passes as it
    /// is. (No test waits out the connect's or the handshake's own seconds:
    /// this drives the mappings a sealed call takes.)
    #[test]
    fn a_sealed_call_that_gave_up_is_told_by_the_call() {
        let gave_up = || io::Error::new(io::ErrorKind::TimedOut, "the test gave up");
        let connecting = || connect_error(Error::Down(gave_up()), true);
        let waiting = || Error::Down(gave_up());
        let reading = || slow_or_down(gave_up(), true);
        for read in [false, true] {
            // Each as the exchange has it, and whether the call went out.
            for (row, (err, sent)) in [
                (connecting(), false),
                (waiting(), true),
                (reading(), true),
                (handshake_error(connecting()), false),
                (handshake_error(waiting()), false),
                (handshake_error(reading()), false),
            ]
            .into_iter()
            .enumerate()
            {
                let said = sealed_call_error(err, read);
                assert!(
                    matches!(said, Error::Slow { idempotent, sent: went } if idempotent == read && went == sent),
                    "row {row}, read {read}: {said:?}"
                );
                // Only a write that went out may have run.
                assert_eq!(
                    crate::model::answer_lost(&said),
                    sent && !read,
                    "row {row}, read {read}"
                );
            }
        }
        // What is no timeout is as it was, from the handshake and after it.
        for err in [
            Error::Down(io::ErrorKind::ConnectionRefused.into()),
            Error::Protocol("no".into()),
            Error::Gateway,
            Error::NotLetIn,
            refused("sealed", "the yard refused the handshake"),
        ] {
            let was = format!("{err:?}");
            let said = sealed_call_error(handshake_error(err), false);
            assert_eq!(format!("{said:?}"), was);
        }
    }

    /// The connection to a yard at an address asks the other end after
    /// half a minute's silence, then every ten seconds, and is dead after
    /// three asked with no answer: within about a minute. Windows takes the
    /// time and the interval in one call and has none to read them back
    /// with, so this is the other systems' to check.
    #[cfg(not(windows))]
    #[test]
    fn a_connection_to_an_address_is_found_dead_within_a_minute() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address =
            Address::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let Conn::Tcp(tcp) = address.connect(Some(CALL_TIMEOUT)).unwrap() else {
            panic!("an address with no TLS is reached by TCP alone")
        };
        let socket = socket2::SockRef::from(&tcp);
        assert!(socket.keepalive().unwrap());
        assert_eq!(socket.tcp_keepalive_time().unwrap(), KEEPALIVE);
        assert_eq!(socket.tcp_keepalive_interval().unwrap(), KEEPALIVE_INTERVAL);
        assert_eq!(socket.tcp_keepalive_retries().unwrap(), KEEPALIVE_RETRIES);
        assert_eq!(
            (KEEPALIVE + KEEPALIVE_INTERVAL * KEEPALIVE_RETRIES).as_secs(),
            60
        );
    }

    fn bead_news(seq: u64, kind: &str, bead: &str, originator: &str) -> Event {
        serde_json::from_value(json!({
            "seq": seq, "kind": kind, "actor": "yardmaster", "bead": bead,
            "data": {"originator": originator},
        }))
        .unwrap()
    }

    #[test]
    fn timetable_news_is_one_of_mine_added_or_closed() {
        assert!(bead_news(21, "created", "yd-shed", "jo").timetable_news("jo"));
        assert!(bead_news(22, "closed", "yd-shed", "jo").timetable_news("jo"));
        assert!(!bead_news(21, "created", "yd-shed", "ada").timetable_news("jo"));
        assert!(!bead_news(22, "closed", "yd-shed", "ada").timetable_news("jo"));
        assert!(!bead_news(23, "advanced", "yd-shed", "jo").timetable_news("jo"));
        assert!(!bead_news(24, "noted", "yd-shed", "jo").timetable_news("jo"));
        assert!(!bead_news(25, "created", "", "jo").timetable_news("jo"));
        assert!(!bead_news(26, "created", "yd-shed", "jo").timetable_news(""));
        // A close that names no originator is nobody's.
        let bare: Event = serde_json::from_value(json!({
            "seq": 27, "kind": "closed", "actor": "yardmaster", "bead": "yd-shed",
            "data": {"reason": "merged"},
        }))
        .unwrap();
        assert!(!bare.timetable_news("jo"));
    }

    #[test]
    fn timetable_news_reads_the_gap_for_mine_added_or_closed() {
        let yard = Yard::start();
        yard.emit(r#"{"seq": 21, "kind": "created", "actor": "yardmaster", "bead": "yd-shed", "data": {"originator": "ada"}}"#);
        yard.emit(r#"{"seq": 22, "kind": "created", "actor": "yardmaster", "bead": "yd-barn", "data": {"originator": "jo"}}"#);
        yard.emit(r#"{"seq": 23, "kind": "noted", "actor": "yardmaster", "bead": "yd-barn", "data": {"note": 1}}"#);
        yard.emit(r#"{"seq": 24, "kind": "closed", "actor": "yardmaster", "bead": "yd-barn", "data": {"reason": "merged", "originator": "jo"}}"#);
        let client = yard.client();
        // One bead added and closed counts once.
        assert_eq!(
            client.timetable_news("jo", 20, 24).unwrap(),
            ["yd-barn".to_string()]
        );
        assert_eq!(
            client.timetable_news("jo", 20, 22).unwrap(),
            ["yd-barn".to_string()]
        );
        assert_eq!(
            client.timetable_news("ada", 20, 21).unwrap(),
            ["yd-shed".to_string()]
        );
        assert!(client.timetable_news("jo", 20, 21).unwrap().is_empty());
        assert!(client.timetable_news("jo", 22, 23).unwrap().is_empty());
        assert_eq!(
            client.timetable_news("jo", 20, 24).unwrap(),
            ["yd-barn".to_string()]
        );
    }

    #[test]
    fn timetable_news_asks_nothing_where_there_is_no_gap() {
        let yard = Yard::start();
        assert!(
            yard.client()
                .timetable_news("jo", 20, 20)
                .unwrap()
                .is_empty()
        );
        assert!(
            yard.client()
                .timetable_news("jo", 21, 20)
                .unwrap()
                .is_empty()
        );
        assert!(yard.streams_asked().is_empty());
    }

    #[test]
    fn timetable_news_leaves_the_stream_past_its_seq() {
        let yard = Yard::start();
        // Past `until` the stream is left, not waited on: what happens
        // next comes down the follower's own.
        yard.emit(r#"{"seq": 30, "kind": "created", "actor": "yardmaster", "bead": "yd-shed", "data": {"originator": "jo"}}"#);
        assert!(
            yard.client()
                .timetable_news("jo", 20, 25)
                .unwrap()
                .is_empty()
        );
        assert_eq!(yard.streams_asked(), vec![20]);
    }

    #[test]
    fn timetable_news_leaves_a_stream_that_outruns_its_gap() {
        let yard = Yard::start();
        // The gap 20..22 holds two seqs at most. A stream that sends
        // more events than that is not describing the gap — it replays
        // one seq and holds the catch-up open — and is left unread past
        // the gap's width, so the match it dangles later never lands.
        for _ in 0..3 {
            yard.emit(r#"{"seq": 21, "kind": "noted", "actor": "yardmaster", "bead": "yd-shed", "data": {}}"#);
        }
        yard.emit(r#"{"seq": 22, "kind": "created", "actor": "yardmaster", "bead": "yd-shed", "data": {"originator": "jo"}}"#);
        assert!(
            yard.client()
                .timetable_news("jo", 20, 22)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn timetable_news_reads_past_ten_thousand_events() {
        let yard = Yard::start();
        for seq in 21..=10_021 {
            let event = if seq == 10_021 {
                format!(
                    r#"{{"seq": {seq}, "kind": "closed", "bead": "yd-shed", "data": {{"originator": "jo"}}}}"#
                )
            } else {
                format!(r#"{{"seq": {seq}, "kind": "noted"}}"#)
            };
            yard.emit(&event);
        }
        assert_eq!(
            yard.client().timetable_news("jo", 20, 10_021).unwrap(),
            ["yd-shed".to_string()]
        );
    }

    /// Every literal method name passed through this file's call helpers has
    /// a row in docs/yards.md's tables of what the window reads and writes,
    /// saying when it is made: a new call ships its row. The names are found
    /// in the text of this file, passed through one of four helpers, so there
    /// is no list of them to keep. One way only: `GET /blobs/<hash>` has a
    /// row and no name to find. The row is in the table of reads exactly when
    /// `READS` has the name, which is what a timeout on the call says.
    #[test]
    fn the_yards_doc_rows_every_literal_helper_call() {
        let source = include_str!("api.rs");
        let mut calls = Vec::new();
        for helper in ["answer", "list", "call", "reply"] {
            // Put together here so that this test is not one of the calls it
            // looks for. rustfmt breaks a long call after its bracket, with
            // the name on the next line.
            let opening = format!("self.{helper}(");
            for (at, _) in source.match_indices(&opening) {
                let after = source[at + opening.len()..].trim_start();
                if let Some(name) = after.strip_prefix('"').and_then(|s| s.split('"').next()) {
                    calls.push(name);
                }
            }
        }
        // Few found means the calls are no longer written as they are looked
        // for, and every row would pass unread.
        assert!(calls.len() > 20, "found {calls:?}");
        calls.sort();
        calls.dedup();

        // From the reads' header to the end of the writes' table, whether the
        // checkout ends its lines with LF or CR LF.
        let mut writes = false;
        let tables = include_str!("../docs/yards.md")
            .lines()
            .skip_while(|line| !line.starts_with("| It reads |"))
            .take_while(|line| {
                writes |= line.starts_with("| It writes |");
                !writes || line.starts_with('|')
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            tables.contains("| It writes |"),
            "docs/yards.md's tables of what it reads and writes were not found"
        );
        // All at once, for a change that adds several.
        let rowless: Vec<_> = calls
            .iter()
            .filter(|call| !tables.contains(&format!("`{call}`")))
            .collect();
        assert!(
            rowless.is_empty(),
            "called in src/api.rs and with no row in docs/yards.md's tables: {rowless:?}"
        );

        // The table a call's row is in says whether a timeout on it is a
        // read's (`reads`). A row's first cell names its calls: the second
        // may speak of others.
        let named = |table: &str| -> Vec<String> {
            table
                .lines()
                .filter_map(|line| line.trim_start_matches('|').split('|').next())
                .flat_map(|cell| cell.split('`').skip(1).step_by(2))
                .map(str::to_string)
                .collect()
        };
        let (read_rows, write_rows) = tables.split_once("| It writes |").unwrap();
        let (read_rows, write_rows) = (named(read_rows), named(write_rows));
        let misfiled: Vec<_> = calls
            .iter()
            .filter(|call| {
                let rows = if reads(call) { &read_rows } else { &write_rows };
                !rows.iter().any(|row| row == **call)
            })
            .collect();
        assert!(
            misfiled.is_empty(),
            "in docs/yards.md's table of what it reads, and not in `READS` (or the other way about): {misfiled:?}"
        );
        // A name nothing calls says a timeout of nothing.
        let stale: Vec<_> = READS.iter().filter(|name| !calls.contains(name)).collect();
        assert!(
            stale.is_empty(),
            "in `READS` and called by nothing: {stale:?}"
        );
    }
}
