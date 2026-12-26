//! A yard for the tests, and in a debug build for the screenshots: a unix
//! socket in a temp dir that answers calls with the JSON a test gives it,
//! as docs/api.md of the yardr repository shows it, and serves the stream.
//! Or the same yard at its listener, a TCP port of this machine: the calls
//! under `/user/` for a device's token, `/user/me`, and a pairing that
//! gives a token for a code. Windows has no socket, so the yard there is at
//! its listener alone, and the yard a test starts with, [`Yard::start`], is
//! that one there: a test that never names its socket runs on both. Beside
//! the yard, [`Router`] stands for the edge in front of it, [`Posthog`]
//! for the capture that feedback is sent to, and [`Live`] for OpenAI's Live
//! socket that a voice session talks to (the provider's, not the yard's).

#[cfg(all(unix, debug_assertions))]
use std::collections::BTreeMap;
use std::collections::{HashMap, VecDeque};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::Value;

use crate::api::{Address, Client};
use crate::e2e;
use crate::pake;

/// The token of the device a yard at an address starts with, and who
/// `/user/me` says it is.
pub const TOKEN: &str = "yardr-dev-fake";
const ME: &str = r#"{"user": "jo", "said_by": "laptop", "yard": "south"}"#;

/// A TCP connection that sends what is written to it at once, as a Go
/// server's does by default, and so a real yard's. The fake writes a reply
/// in several small pieces, and Nagle's algorithm would hold each piece
/// after the first until the client has acknowledged the one before.
fn at_once(conn: TcpStream) -> TcpStream {
    let _ = conn.set_nodelay(true);
    conn
}

/// A connection to the yard, by its socket or its listener.
enum Wire {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl Wire {
    fn try_clone(&self) -> io::Result<Wire> {
        Ok(match self {
            #[cfg(unix)]
            Wire::Unix(conn) => Wire::Unix(conn.try_clone()?),
            Wire::Tcp(conn) => Wire::Tcp(conn.try_clone()?),
        })
    }

    fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Wire::Unix(conn) => conn.set_nonblocking(nonblocking),
            Wire::Tcp(conn) => conn.set_nonblocking(nonblocking),
        }
    }

    /// Whether the other end has hung up: a read that would block says it
    /// has not, one that gives nothing or fails says it has. What a client
    /// sends on a connection it only listens to is read and let go.
    fn hung_up(&mut self) -> bool {
        if self.set_nonblocking(true).is_err() {
            return true;
        }
        let mut sink = [0u8; 64];
        let gone = loop {
            match self.read(&mut sink) {
                Ok(0) => break true,
                Ok(_) => {}
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => break false,
                Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break true,
            }
        };
        let _ = self.set_nonblocking(false);
        gone
    }
}

impl Read for Wire {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Wire::Unix(conn) => conn.read(buf),
            Wire::Tcp(conn) => conn.read(buf),
        }
    }
}

impl Write for Wire {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Wire::Unix(conn) => conn.write(buf),
            Wire::Tcp(conn) => conn.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Wire::Unix(conn) => conn.flush(),
            Wire::Tcp(conn) => conn.flush(),
        }
    }
}

#[derive(Clone)]
struct Reply {
    status: u16,
    body: String,
    /// Sent in chunks of this many bytes, as a long reply of the server is.
    chunk: Option<usize>,
}

#[derive(Default)]
struct State {
    #[cfg(test)]
    ready: Option<std::sync::mpsc::Sender<()>>,
    answers: HashMap<String, Reply>,
    /// The yard takes what is written to it ([`Yard::live`]).
    live: bool,
    // Keep the Build shot's station metadata even when a rule disappears.
    // Undo carries just the flow rules, not routes, groups or files.
    shot_line: Option<Value>,
    /// The records of a shot's depots, which its local yardr changes.
    #[cfg(all(unix, debug_assertions))]
    shot_depots: Vec<Value>,
    /// The flows a shot's local yardr made, by name, as `flow set` took them.
    #[cfg(all(unix, debug_assertions))]
    shot_flows: BTreeMap<String, Value>,
    /// The flows that one removed.
    #[cfg(all(unix, debug_assertions))]
    shot_removed: Vec<String>,
    /// The rows of `Flows` and `Line` of a line that a depot follows no more,
    /// by the depot, the type and the flow: they stand again with it.
    #[cfg(all(unix, debug_assertions))]
    shot_gone: HashMap<(String, String, String), (Value, Option<Value>)>,
    /// Replies to the calls of a method with one argument a given string,
    /// by (method, argument, its value), before the standing one.
    answers_for: HashMap<(String, String, String), Reply>,
    /// The depots' repositories `DepotFile` reads and saves in, by depot
    /// ([`Yard::repository`]).
    repositories: HashMap<String, Repository>,
    /// Replies given once, before the standing one of `answers`.
    once: HashMap<String, VecDeque<Reply>>,
    /// The methods a call of which is read and never answered.
    silent: Vec<String>,
    /// The requests that are read and never answered: the connection is
    /// held open until the yard stops, so the client's read gives up for
    /// its timeout. By target prefix: "/call/Head" holds those calls,
    /// "/events" the streams before their head.
    stall: Vec<String>,
    /// The requests held once: the first whose target starts with one of
    /// these is held, and the rule is gone.
    stall_once: Vec<String>,
    /// The methods whose calls are held before they are answered
    /// ([`Yard::hold_calls`]), and the calls held now, one entry each.
    hold_calls: Vec<String>,
    calls_held: Vec<String>,
    asked: Vec<(String, Value)>,
    last_request: String,
    /// Every request that came, let in or not.
    requests: usize,
    /// When each request reached the yard. Kept so a
    /// timeout failure can show whether the client or the fake server stalled.
    request_times: Vec<(String, Instant)>,
    events: Vec<String>,
    streams: Vec<u64>,
    /// How many event lines the streams have written, those of every
    /// stream counted ([`Yard::events_sent`]).
    events_sent: usize,
    /// The streams opened before this many stay open and bring nothing,
    /// as one a proxy holds open after what was behind it went away: what
    /// is emitted meanwhile is the yard's all the same, its calls answer
    /// as they did, and a stream opened since brings what it asks for.
    muted: usize,
    /// The streams opened before this many have ended, the server staying
    /// ([`Yard::end_streams`]).
    ended: usize,
    /// The streams stay open when their client hangs up ([`Yard::hold_streams`]).
    held: bool,
    /// The stream of a session's screen ([`Yard::screen`]).
    screen: ScreenStream,
    /// The images the yard holds, by hash, and every hash asked for.
    blobs: HashMap<String, Vec<u8>>,
    blobs_asked: Vec<String>,
    /// How many more requests for an image go with no answer, by its hash
    /// ([`Yard::blob_unanswered`]).
    blobs_unanswered: HashMap<String, usize>,
    /// The conversations the yard holds, by whom they are with: a call of
    /// `Conversation` with that party is answered from its letters, by the
    /// call's `after`, `limit` and `before`.
    conversations: HashMap<String, Vec<Value>>,
    /// A yard built before `Conversation` had pages: it refuses `limit`
    /// and `before` as arguments the call does not have.
    old: bool,
    /// At an address: the tokens the yard lets in.
    devices: Vec<String>,
    /// The pairing that is open: its code, and the wrong codes so far.
    pairing: Option<(String, u32)>,
    /// The user and the device name the open pairing makes, where a user
    /// of the yard opened it for their own ([`open_for`]); none where the
    /// operator opened it, for the yard's one user and its one device.
    pairing_for: Option<(String, String)>,
    /// Who a paired device's token is, by token: the user and the device
    /// name `/user/me` says from then on. The tokens of no entry are jo's
    /// laptop.
    who: HashMap<String, (String, String)>,
    /// How many pairings a user of the yard opened: each has a code of its
    /// own.
    opened: u32,
    /// How many devices were paired: each has a token of its own.
    paired: u32,
    /// The yard's channel key pair, once a test has asked for it: the
    /// key a pairing QR's fourth field prints and a sealed pairing
    /// opens to.
    channel: Option<e2e::ChannelKey>,
    /// The device channel key each token proved at its sealed
    /// pairing, by token: what a handshake is let in by.
    pinned: HashMap<String, String>,
    /// The live channel sessions, by their tag: the session and the
    /// token of the device whose handshake founded it.
    sessions: HashMap<Vec<u8>, (Arc<e2e::Session>, String)>,
    /// How many channel handshakes the yard has answered with a session.
    handshakes: usize,
    /// The yard founds sessions and holds none: every sealed call is
    /// refused bare, as by a yard that forgets each session at once.
    forgetful: bool,
    /// The one live PAKE run of a typed code's redemption: a new start
    /// replaces it, and a finish, a failed confirmation or the pairing's
    /// end spends it.
    pake: Option<PakeRun>,
    stopped: bool,
}

/// The yard's stream of a session's screen, whichever session is asked for.
#[derive(Default)]
struct ScreenStream {
    /// The lines each stream opened from now on begins with. None where the
    /// yard serves no such stream, as one from before it.
    first: Option<Vec<String>>,
    /// The status and the words every one asked for is refused with.
    refused: Option<(u16, String)>,
    /// The lines said to the streams that were open then.
    said: Vec<String>,
    /// The sessions asked for so far, one for each stream asked for.
    asked: Vec<String>,
    /// How many streams are open now, how many were opened so far, and how
    /// many of those the yard cut.
    open: usize,
    opened: usize,
    cut: usize,
}

/// One frame's line of the stream of a session's screen: `text` as the
/// terminal's bytes, `at` the yard's milliseconds. A full one says the size
/// of the screen it draws.
pub fn screen_frame(at: u64, full: Option<(usize, usize)>, text: &str) -> String {
    let mut line = serde_json::json!({
        "at": at,
        "frame": base64::engine::general_purpose::STANDARD.encode(text),
    });
    if let Some((cols, rows)) = full {
        line["cols"] = cols.into();
        line["rows"] = rows.into();
        line["full"] = true.into();
    }
    line.to_string()
}

/// A typed code's redemption under way, as the yard holds it between the
/// steps: the id it answered the start with, its half of the run, and
/// whether the device's confirmation held.
struct PakeRun {
    id: String,
    responder: pake::Responder,
    confirmed: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

pub struct Yard {
    /// The socket's directory, when the yard made it: it goes with the yard.
    /// The screenshots name their socket instead, so they need no temp dir
    /// of `tempfile`'s, which the built footplate does not have.
    #[cfg(test)]
    #[allow(dead_code)]
    dir: Option<tempfile::TempDir>,
    socket: PathBuf,
    /// Of a yard at its listener: `http://127.0.0.1:<port>`.
    address: Option<String>,
    shared: Arc<Shared>,
    accept: Mutex<Option<JoinHandle<()>>>,
}

impl Yard {
    /// The yard a test starts with: at a socket in a temp dir of its own,
    /// and where there is no socket (Windows) at its listener, as
    /// [`Yard::start_tcp`]. [`Yard::client`] is a client of either; a test
    /// that reads [`Yard::socket`] is about the socket and is unix's alone.
    #[cfg(test)]
    pub fn start() -> Yard {
        #[cfg(unix)]
        {
            let dir = tempfile::tempdir().unwrap();
            let socket = dir.path().join("yard.sock");
            let mut yard = Yard::start_at(&socket);
            yard.dir = Some(dir);
            yard
        }
        #[cfg(not(unix))]
        Yard::start_tcp()
    }

    /// A yard at a socket the test names.
    #[cfg(unix)]
    pub fn start_at(socket: &Path) -> Yard {
        let _ = std::fs::remove_file(socket);
        let listener = UnixListener::bind(socket).unwrap();
        listener.set_nonblocking(true).unwrap();
        // The listener goes with the thread; the socket's file stays, as
        // that of a server that was killed does.
        Yard::run(socket.to_path_buf(), None, move || {
            listener.accept().map(|(conn, _)| Wire::Unix(conn))
        })
    }

    /// A yard at its listener, on a free port of this machine, with one
    /// device: the one whose token is [`TOKEN`].
    pub fn start_tcp() -> Yard {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let yard = Yard::run(PathBuf::new(), Some(address), move || {
            listener.accept().map(|(conn, _)| Wire::Tcp(at_once(conn)))
        });
        yard.shared.state.lock().unwrap().devices = vec![TOKEN.to_string()];
        yard
    }

    fn run(
        socket: PathBuf,
        address: Option<String>,
        accept: impl Fn() -> io::Result<Wire> + Send + 'static,
    ) -> Yard {
        let shared = Arc::new(Shared::default());
        let listener = address.is_some();
        let accept = thread::spawn({
            let shared = shared.clone();
            move || {
                while !shared.state.lock().unwrap().stopped {
                    match accept() {
                        Ok(conn) => {
                            let shared = shared.clone();
                            thread::spawn(move || serve(conn, &shared, listener));
                        }
                        Err(_) => thread::sleep(Duration::from_millis(2)),
                    }
                }
            }
        });
        Yard {
            #[cfg(test)]
            dir: None,
            socket,
            address,
            shared,
            accept: Mutex::new(Some(accept)),
        }
    }

    /// A client of the yard: by its socket, or at its address as the
    /// device it started with.
    pub fn client(&self) -> Client {
        #[cfg(unix)]
        if self.address.is_none() {
            return Client::new(&self.socket);
        }
        self.client_with(TOKEN)
    }

    /// For timeout tests: wait until the yard has answered or committed to
    /// a stall before reading. Use this client alone, one request at a time:
    /// the yard's readiness signals are shared, not tied to a connection.
    #[cfg(test)]
    pub fn synchronized_client(&self) -> Client {
        let (send, receive) = std::sync::mpsc::channel();
        self.shared.state.lock().unwrap().ready = Some(send);
        let mut client = self.client();
        client.ready = Some(Arc::new(Mutex::new(receive)));
        client
    }

    /// A client at the yard's address with a token of the test's.
    pub fn client_with(&self, token: &str) -> Client {
        Client::remote(Address::parse(self.address()).unwrap(), token)
    }

    /// The socket of a yard that has one: empty at its listener, so a test
    /// that reads it is about the socket, and unix's alone.
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// The address of a yard at its listener.
    pub fn address(&self) -> &str {
        self.address.as_deref().expect("a yard at its listener")
    }

    /// Whether the yard is at its listener, with no socket: the kind that
    /// [`Yard::client`] tells apart, for a test that sets up or expects
    /// something of the one kind and not the other.
    pub fn at_listener(&self) -> bool {
        self.address.is_some()
    }

    /// The operator opens a pairing: the next right code is answered with
    /// a token, once.
    pub fn pair(&self, code: &str) {
        let mut state = self.shared.state.lock().unwrap();
        state.pairing = Some((code.to_string(), 0));
        state.pairing_for = None;
    }

    /// The operator opens a pairing for this yard user and device, with
    /// the QR's code supplied by the test.
    pub fn pair_for(&self, user: &str, device: &str, code: &str) {
        let mut state = self.shared.state.lock().unwrap();
        state.pairing = Some((code.to_string(), 0));
        state.pairing_for = Some((user.to_string(), device.to_string()));
    }

    pub fn pairing_open(&self) -> bool {
        self.shared.state.lock().unwrap().pairing.is_some()
    }

    /// The tokens the yard lets in.
    pub fn devices(&self) -> Vec<String> {
        self.shared.state.lock().unwrap().devices.clone()
    }

    /// The operator adds a device by hand, with this token.
    pub fn add_device(&self, token: &str) {
        self.shared
            .state
            .lock()
            .unwrap()
            .devices
            .push(token.to_string());
    }

    /// The operator removes a device: its token is refused from now on,
    /// and the streams it holds are closed.
    pub fn remove_device(&self, token: &str) {
        let mut state = self.shared.state.lock().unwrap();
        state.devices.retain(|device| device != token);
        // Its channel goes with it: the pinned key and every session
        // it founded, as the yard drops them.
        state.pinned.remove(token);
        state.sessions.retain(|_, (_, of)| of != token);
        drop(state);
        self.shared.changed.notify_all();
    }

    /// The yard forgets every channel session it holds, as its server
    /// does when it restarts, and cuts the sealed streams that ride
    /// them: the devices stay paired, and a new handshake is let in.
    pub fn forget_sessions(&self) {
        self.shared.state.lock().unwrap().sessions.clear();
        self.shared.changed.notify_all();
    }

    /// From now on (`true`) the yard holds no session it founds: each
    /// handshake is let in, and every sealed call refused bare.
    pub fn forget_every_session(&self, forgetful: bool) {
        self.shared.state.lock().unwrap().forgetful = forgetful;
        self.forget_sessions();
    }

    /// How many channel handshakes the yard has let in.
    pub fn handshakes(&self) -> usize {
        self.shared.state.lock().unwrap().handshakes
    }

    /// The yard's channel public key, as a pairing QR's fourth field
    /// prints it: the yard's pair is made where it has none.
    pub fn channel_public(&self) -> String {
        let mut state = self.shared.state.lock().unwrap();
        let key = state
            .channel
            .get_or_insert_with(|| e2e::ChannelKey::generate().unwrap());
        e2e::channel_public(&key.public)
    }

    /// The device channel key a token proved at its sealed pairing,
    /// as it is printed: none for a device paired plainly.
    pub fn pinned_key(&self, token: &str) -> Option<String> {
        self.shared.state.lock().unwrap().pinned.get(token).cloned()
    }

    /// The yard takes what a person writes to it, for the demo window that
    /// is tried by hand: mail stands in its conversation, and an ask that is
    /// answered, declined or put aside leaves the queue for the history.
    #[cfg(all(unix, debug_assertions))]
    pub fn live(&self) {
        self.shared.state.lock().unwrap().live = true;
    }

    /// Original station details for the shot's local flow set and Undo.
    #[cfg(all(unix, debug_assertions))]
    pub fn shot_line(&self, original: Value) {
        self.shared.state.lock().unwrap().shot_line = Some(original);
    }

    /// The records of the depots a shot's `Flows` name, for its local yardr.
    #[cfg(all(unix, debug_assertions))]
    pub fn shot_depots(&self, mut depots: Vec<Value>) {
        depots.sort_by_key(|depot| depot["name"].to_string());
        self.shared.state.lock().unwrap().shot_depots = depots;
    }

    /// Inspect a shot's standing answer without recording a call or consuming
    /// a one-off reply. Some shots replace the shared boards as they open.
    #[cfg(all(debug_assertions, unix))]
    pub fn scripted_result(&self, method: &str, arg: Option<(&str, &str)>) -> Option<Value> {
        let state = self.shared.state.lock().unwrap();
        let reply = arg
            .and_then(|(key, value)| {
                state
                    .answers_for
                    .get(&(method.into(), key.into(), value.into()))
            })
            .or_else(|| state.answers.get(method))?;
        let mut answer: Value = serde_json::from_str(&reply.body).unwrap();
        answer.get_mut("result").map(Value::take)
    }

    /// What the yard answers to a call of the method from now on.
    pub fn answer(&self, method: &str, body: &str) {
        self.answer_status(method, 200, body);
    }

    pub fn answer_status(&self, method: &str, status: u16, body: &str) {
        self.set(
            method,
            Reply {
                status,
                body: body.into(),
                chunk: None,
            },
        );
    }

    pub fn answer_chunked(&self, method: &str, body: &str, chunk: usize) {
        self.set(
            method,
            Reply {
                status: 200,
                body: body.into(),
                chunk: Some(chunk),
            },
        );
    }

    /// What it answers from now on to a call of the method whose argument
    /// `arg` is `is`: the conversation with one party, mail to one peer. A
    /// number argument is `is` by its digits.
    pub fn answer_for(&self, method: &str, arg: &str, is: &str, body: &str) {
        let reply = Reply {
            status: 200,
            body: body.into(),
            chunk: None,
        };
        self.shared
            .state
            .lock()
            .unwrap()
            .answers_for
            .insert((method.into(), arg.into(), is.into()), reply);
    }

    /// Its groups, its routes and its depots' lines, each as the yard answers
    /// it: `Groups` and `Routes` as given, and `Flows` and each depot's `Line`
    /// with who serves every stage worked out from those routes as the yard
    /// does (docs/api.md of yardr). `depots` holds each depot with its lines:
    /// its flow's name, its bead type and its stages, the one that ends it
    /// with a `!` after it.
    pub fn routed(&self, groups: &Value, depots: &[RoutedDepot<'_>], routes: &Value) {
        let all = routes.as_array().cloned().unwrap_or_default();
        let flows: Vec<Value> = (depots.iter())
            .map(|(depot, lines)| {
                let served = |flow_type: &str, stage: &str| {
                    let (first, others) = routes_at(&all, depot, flow_type, stage);
                    (first.map(|route| line_route(&route, depot, groups)), others)
                };
                let mut flows = Vec::new();
                let mut line = Vec::new();
                for (name, flow_type, stages) in lines.iter() {
                    let mut at = Vec::new();
                    let mut read = Vec::new();
                    for stage in stages.iter() {
                        let terminal = stage.ends_with('!');
                        let stage = stage.trim_end_matches('!');
                        let (route, others) = served(flow_type, stage);
                        let group = route.as_ref().map(|route| route["chain"][0].clone());
                        at.push(serde_json::json!({
                            "stage": stage, "terminal": terminal, "lamp": "none", "beads": [],
                            "group": group.as_ref().map_or("", |g| g["name"].as_str().unwrap()),
                            "human": group.is_some_and(|g| g["runner"] == "manual"),
                        }));
                        read.push(serde_json::json!({
                            "stage": stage, "terminal": terminal, "route": route,
                            "other_routes": others,
                        }));
                    }
                    let source = "store";
                    flows.push(serde_json::json!({
                        "name": name, "type": flow_type, "source": source, "stages": at,
                    }));
                    line.push(serde_json::json!({
                        "name": name, "type": flow_type, "source": source, "stages": read,
                    }));
                }
                let line = serde_json::json!({"result": {
                    "depot": depot, "kind": "git", "flows": line, "crew": []}});
                self.answer_for("Line", "depot", depot, &line.to_string());
                serde_json::json!({"name": depot, "kind": "git", "travelling": 0,
                    "flows": flows, "elsewhere": []})
            })
            .collect();
        let flows = serde_json::json!({"travelling": 0, "depots": flows, "unassigned": []});
        for (call, result) in [("Groups", groups), ("Routes", routes), ("Flows", &flows)] {
            self.answer(call, &serde_json::json!({"result": result}).to_string());
        }
    }

    /// A yard with one depot, `shop`, whose two lines have stages and flows of
    /// the names table, two that read the same among them, and beads that
    /// stand still there, each for another reason: in `Flows`, or with `told`
    /// in the events before the head (20), as yardr logs them. An older yard
    /// tells of no seats either. The usage limit of `sh-quota` ends with the
    /// day of `waits::now`, and that of `sh-week` three days later.
    pub fn standing_still(&self, told: bool) {
        use serde_json::json;
        let group = |name: &str, runner: &str, limit: u32| {
            json!({"name": name, "runner": runner, "limit": limit, "members": ["jo"],
                   "config": {"kind": "claude"}})
        };
        let groups = json!([
            group("builders", "herdr", 2),
            group("reviewers", "herdr", 0),
            group("elders", "manual", 1),
            group("lander", "exec", 1)
        ]);
        let route = |id: &str, stage: &str, group: &str| {
            json!({"id": id, "stage": stage, "depot": "shop", "group": group,
                   "originator": "any", "now": [{"group": group, "state": "takes"}]})
        };
        let mut routes = vec![
            json!({"id": "w-decide", "stage": "decide", "group": "elders", "originator": "any",
                   "now": [{"group": "elders", "state": "takes"}]}),
            route("r-new", "new", "builders"),
            route("r-review", "review", "reviewers"),
            route("r-approved", "approved", "lander"),
            route("r-clear", "clear", "elders"),
            route("r-merge", "merge", "builders"),
            route("r-land", "land", "lander"),
        ];
        // A person approves what is released, where a script merges the rest.
        let mut ours = route("r-release", "approved", "elders");
        ours["type"] = json!("release");
        routes.insert(0, ours);
        let lines: RoutedDepot<'_> = (
            "shop",
            &[
                (
                    "starter.default",
                    "",
                    &[
                        "backlog",
                        "decide",
                        "new",
                        "review",
                        "review-security",
                        "approved",
                        "merge",
                        "merged!",
                    ],
                ),
                (
                    "it-ship",
                    "release",
                    &["new", "review", "clear", "approved", "land", "closed!"],
                ),
            ],
        );
        self.routed(&groups, &[lines], &json!(routes));

        let now = chrono::Utc::now();
        let since = (now - chrono::Duration::minutes(50)).to_rfc3339();
        let row = |bead: &str, title: &str, more: Value| {
            let mut row = json!({"bead": bead, "title": title, "working": false,
                                 "remark": "", "tone": "none", "entered_stage_at": since});
            for (key, value) in more.as_object().unwrap() {
                row[key] = value.clone();
            }
            row
        };
        let none = || json!({});
        let beads = [
            (
                "starter.default",
                "backlog",
                row("sh-later", "Sort the shelves", none()),
            ),
            (
                "starter.default",
                "decide",
                row(
                    "sh-you",
                    "Pick a colour for the door",
                    json!({"remark": "waits for jo"}),
                ),
            ),
            (
                "starter.default",
                "new",
                row(
                    "sh-work",
                    "Oil the hinges",
                    json!({"working": true, "worker": "builders-1", "group": "builders"}),
                ),
            ),
            (
                "starter.default",
                "new",
                row("sh-load", "Plane the tabletop", none()),
            ),
            (
                "starter.default",
                "new",
                row("sh-quota", "Write the price list", none()),
            ),
            (
                "starter.default",
                "new",
                row("sh-week", "Order the timber", none()),
            ),
            (
                "starter.default",
                "new",
                row("sh-seat", "Sand the chair legs", none()),
            ),
            (
                "starter.default",
                "new",
                row(
                    "sh-block",
                    "Varnish the tabletop",
                    json!({"remark": "blocked by sh-load", "tone": "red"}),
                ),
            ),
            (
                "starter.default",
                "review",
                row("sh-pause", "Fit the drawers", none()),
            ),
            (
                "starter.default",
                "review-security",
                row("sh-route", "Change the locks", none()),
            ),
            (
                "starter.default",
                "approved",
                row(
                    "sh-held",
                    "Hang the sign",
                    json!({"remark": "held by yardmaster", "tone": "red"}),
                ),
            ),
            (
                "it-ship",
                "new",
                row("sh-asks", "Print the catalogue", none()),
            ),
            ("it-ship", "new", row("sh-cap", "Fold the flyers", none())),
            (
                "it-ship",
                "land",
                row("sh-quiet", "Open the web shop", none()),
            ),
        ];
        let mut state = self.shared.state.lock().unwrap();
        let flows = state.answers.get_mut("Flows").unwrap();
        let mut answer: Value = serde_json::from_str(&flows.body).unwrap();
        answer["result"]["travelling"] = json!(beads.len() - 1);
        let depot = &mut answer["result"]["depots"][0];
        depot["travelling"] = json!(beads.len() - 1);
        for flow in depot["flows"].as_array_mut().unwrap() {
            let name = flow["name"].clone();
            for stage in flow["stages"].as_array_mut().unwrap() {
                let at = (beads.iter()).filter(|(of, at, _)| name == *of && stage["stage"] == *at);
                let at: Vec<Value> = at.map(|(_, _, row)| row.clone()).collect();
                stage["beads"] = json!(at);
                let seats = match stage["group"].as_str() {
                    Some("builders") => (2, 2),
                    Some("reviewers") => (0, 0),
                    Some("lander") => (1, 0),
                    _ => continue,
                };
                if told {
                    (stage["limit"], stage["taken"]) = (json!(seats.0), json!(seats.1));
                }
            }
        }
        flows.body = answer.to_string();
        drop(state);
        let ask = json!({"ask": 7, "to": "jo", "asker": "yardmaster", "since": since,
            "bead": "sh-asks", "bead_title": "Print the catalogue", "question": "How many copies?",
            "context": [], "options": [], "state": "open"});
        for (_, stage, row) in &beads {
            let asks = match row["bead"] == ask["bead"] {
                true => vec![ask.clone()],
                false => Vec::new(),
            };
            let bead = json!({"result": {"id": row["bead"], "title": row["title"], "body": "",
                "depot": "shop", "stage": stage, "status": "open", "labels": [], "notes": [],
                "asks": asks}});
            let id = row["bead"].as_str().unwrap();
            self.answer_for("Bead", "bead", id, &bead.to_string());
        }
        self.answer(
            "UserAsks",
            &json!({"result": {"open": [ask], "decided": []}}).to_string(),
        );
        if !told {
            return;
        }
        let load = "machine's load window is 91% used, the route asks under 80";
        let used = "claude's 5h window is 97% used, the route asks under 90";
        let used_week = "claude's weekly window is 98% used, the route asks under 90";
        let resets = |days: u64| {
            let day = crate::waits::now().date_naive() + chrono::Days::new(days);
            let end = day.and_hms_opt(23, 59, 0).unwrap();
            (end.and_local_timezone(chrono::Local).latest().unwrap()).to_rfc3339()
        };
        let passed = |reason: &str| json!([{"group": "builders", "reason": reason}]);
        for (seq, kind, bead, data) in [
            (
                11,
                "quota_wait",
                "sh-load",
                json!({"stage": "new", "cause": "machine", "reason": load, "passed": passed(load)}),
            ),
            (
                12,
                "quota_wait",
                "sh-quota",
                json!({"stage": "new", "cause": "quota", "reason": used, "passed": passed(used),
                    "resets_at": resets(0)}),
            ),
            (
                13,
                "unrouted",
                "sh-route",
                json!({"stage": "review-security", "reason": "no route for stage \"review-security\" type \"task\""}),
            ),
            // A route came for this one while the yard was paused.
            (
                14,
                "unrouted",
                "sh-cap",
                json!({"stage": "new", "reason": "no route for stage \"new\" type \"release\""}),
            ),
            (
                15,
                "capped",
                "sh-cap",
                json!({"stage": "new", "reason": "max_sessions is 0 (paused); the bead starts when the setting is raised (yardr settings set max_sessions <n>)"}),
            ),
            (
                16,
                "quota_wait",
                "sh-week",
                json!({"stage": "new", "cause": "quota", "reason": used_week,
                    "passed": passed(used_week), "resets_at": resets(3)}),
            ),
        ] {
            let event = json!({"seq": seq, "at": since, "kind": kind, "bead": bead, "data": data});
            self.emit(&event.to_string());
        }
    }

    /// What the yard answers to a file of `size` bytes put in parts of
    /// `part` bytes, as `PutBlobPart` answers: each part by its offset, with
    /// how many bytes the yard then holds, and the last with the file as
    /// `PutBlob` answers it, `blob` (the JSON of that answer). A part at
    /// any other offset is unscripted, and says no such method.
    pub fn answer_parts(&self, size: usize, part: usize, blob: &str) {
        for at in (0..size).step_by(part) {
            let held = size.min(at + part);
            let mut result = serde_json::json!({ "received": held });
            if held == size {
                result["blob"] = serde_json::from_str(blob).unwrap();
            }
            let body = serde_json::json!({ "result": result }).to_string();
            self.answer_for("PutBlobPart", "offset", &at.to_string(), &body);
        }
    }

    /// The held messages of a mapping card, as `IdentityHeldPayloads`
    /// serves them: to `actor` alone, the person the card asks. Any other
    /// caller is told what the listener tells one that is not the operator,
    /// that it has no such method, and so is a call before this is made.
    pub fn hold(&self, actor: &str, bodies: &[&str]) {
        let result = serde_json::json!({ "result": bodies }).to_string();
        self.answer_for("IdentityHeldPayloads", "actor", actor, &result);
    }

    /// The card a `ProviderStep` of `kind` files: the ask `ask` of the bead
    /// `bead`, which the yard answers for any step of the kind. What the
    /// card is, the queue says: a test puts it there with its open asks.
    pub fn file_step(&self, kind: &str, bead: &str, ask: u64) {
        let result = serde_json::json!({ "result": { "bead": bead, "ask": ask } }).to_string();
        self.answer_for("ProviderStep", "kind", kind, &result);
    }

    /// The sign-in code of the code card `ask`, as `LoginCode` serves it. A
    /// test's own, made up for it: a fake yard holds what it is told, and
    /// the real code of a real login is in none of this tree.
    pub fn code(&self, ask: u64, code: &str) {
        let result = serde_json::json!({ "result": { "code": code } }).to_string();
        self.answer_for("LoginCode", "ask", &ask.to_string(), &result);
    }

    /// The yard holds the code of the card `ask` no longer: it refuses the
    /// read in the one line it says for a card answered, declined or taken
    /// back and for a code let go of.
    pub fn lose_code(&self, ask: u64) {
        let gone = serde_json::json!({"error": {"code": "error", "message": CODE_GONE}});
        self.answer_for("LoginCode", "ask", &ask.to_string(), &gone.to_string());
    }

    /// What the yard stored of the hook event `seq`, as `HookPayload` serves
    /// it: the bytes as one base64 string, as Go writes a `[]byte`. A seq
    /// nothing was stored for is unscripted, and says no such method.
    pub fn deliver(&self, seq: u64, body: &[u8]) {
        let sent = base64::engine::general_purpose::STANDARD.encode(body);
        let result = serde_json::json!({ "result": sent }).to_string();
        self.answer_for("HookPayload", "seq", &seq.to_string(), &result);
    }

    /// The body of the hook event `seq` was pruned: not found, as the yard
    /// says it.
    pub fn prune(&self, seq: u64) {
        let why = format!("hook payload for event {seq}: not found");
        let result = serde_json::json!({"error": {"code": "not-found", "message": why}});
        self.answer_for("HookPayload", "seq", &seq.to_string(), &result.to_string());
    }

    /// The base of `depot`'s repository now stands at `commit` with these
    /// flow and stage files, for `DepotFile` to read and save: a depot given
    /// none has no such call. Said again, it is a commit after the last.
    pub fn repository(&self, depot: &str, commit: &str, files: &[(&str, &str)]) {
        let files = files
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        self.shared
            .state
            .lock()
            .unwrap()
            .repositories
            .entry(depot.into())
            .or_default()
            .commits
            .push((commit.into(), files));
    }

    /// What it answers to the next call of the method only.
    pub fn answer_once_status(&self, method: &str, status: u16, body: &str) {
        let reply = Reply {
            status,
            body: body.into(),
            chunk: None,
        };
        self.shared
            .state
            .lock()
            .unwrap()
            .once
            .entry(method.into())
            .or_default()
            .push_back(reply);
    }

    /// A call of the method is taken and the connection closed with no
    /// reply, as by a server that went away over it, until the method is
    /// given an answer again.
    pub fn answer_nothing(&self, method: &str) {
        self.shared.state.lock().unwrap().silent.push(method.into());
    }

    /// A request for `target` is taken and never answered: the connection
    /// is held open until the yard stops, as by a yard too busy to answer,
    /// so the client's read gives up for its timeout. By prefix of the
    /// request's target: "/call/Head" holds those calls, "/events" the
    /// streams before their head.
    pub fn stall(&self, target: &str) {
        self.shared.state.lock().unwrap().stall.push(target.into());
    }

    /// The next request for `target` alone is held as [`Yard::stall`]
    /// holds every one: the one after it is answered as ever.
    pub fn stall_once(&self, target: &str) {
        self.shared
            .state
            .lock()
            .unwrap()
            .stall_once
            .push(target.into());
    }

    /// From now on a call of the method is asked and held before it is
    /// answered, until [`Yard::release_calls`]: its caller waits as one of a
    /// yard that is slow, and does nothing else meanwhile. It is answered
    /// when it is let through, as the yard answers then. A test with
    /// something to do while a caller is in its call (a follower in a call
    /// reads no stream, so no quiet of its stream runs) holds the call and
    /// waits for [`Yard::calls_held`]. The client's own timeout still ends
    /// the wait, so a call is held for seconds, not for ever.
    ///
    /// Hold only what a follower thread calls across a turn of the
    /// executor: a call the window makes (any `ask_in` effect: UserAsks,
    /// Bead, ...) held across one stalls `run_until_parked` (and so
    /// `wait`) until the client's 30 s `CALL_TIMEOUT`, failing slow. To
    /// stage a slow or out-of-order answer for a window-made call, hold
    /// it, draw what the window says with `drawn_untick` (no turn of
    /// the executor), then [`Yard::release_calls`] before any turn — as
    /// the run-ask approve test does.
    pub fn hold_calls(&self, method: &str) {
        self.shared
            .state
            .lock()
            .unwrap()
            .hold_calls
            .push(method.into());
    }

    /// The calls of the method that are held are answered, and so are those
    /// that come after.
    pub fn release_calls(&self, method: &str) {
        self.shared
            .state
            .lock()
            .unwrap()
            .hold_calls
            .retain(|held| held != method);
        self.shared.changed.notify_all();
    }

    /// How many calls of the method are held now.
    pub fn calls_held(&self, method: &str) -> usize {
        let state = self.shared.state.lock().unwrap();
        state.calls_held.iter().filter(|m| *m == method).count()
    }

    fn set(&self, method: &str, reply: Reply) {
        let mut state = self.shared.state.lock().unwrap();
        state.silent.retain(|silent| silent != method);
        state.answers.insert(method.into(), reply);
    }

    /// The arguments of every call of the method so far.
    pub fn asked(&self, method: &str) -> Vec<Value> {
        let state = self.shared.state.lock().unwrap();
        state
            .asked
            .iter()
            .filter(|(m, _)| m == method)
            .map(|(_, args)| args.clone())
            .collect()
    }

    /// The method of every call so far, in the order they came.
    pub fn calls(&self) -> Vec<String> {
        let state = self.shared.state.lock().unwrap();
        state.asked.iter().map(|(m, _)| m.clone()).collect()
    }

    /// How many requests came so far, those that were not let in too.
    pub fn requests(&self) -> usize {
        self.shared.state.lock().unwrap().requests
    }

    /// How long after the first request each target arrived.
    pub fn request_times(&self) -> Vec<(String, Duration)> {
        let state = self.shared.state.lock().unwrap();
        let Some((_, first)) = state.request_times.first() else {
            return Vec::new();
        };
        state
            .request_times
            .iter()
            .map(|(target, at)| (target.clone(), at.duration_since(*first)))
            .collect()
    }

    /// The head of the last request, as it came.
    pub fn last_request(&self) -> String {
        self.shared.state.lock().unwrap().last_request.clone()
    }

    /// An event of the yard, one line of JSON with its seq: kept for the
    /// streams opened later, and sent to those that are open.
    pub fn emit(&self, event: &str) {
        self.shared.state.lock().unwrap().events.push(event.into());
        self.shared.changed.notify_all();
    }

    /// The streams that are open bring nothing from here on, and stay
    /// open.
    pub fn mute(&self) {
        let mut state = self.shared.state.lock().unwrap();
        state.muted = state.streams.len();
    }

    /// The streams that are open end and the server stays: an edge or a
    /// proxy that cuts them, or a link that drops and comes back. A stream
    /// opened since brings what it asks for.
    pub fn end_streams(&self) {
        let mut state = self.shared.state.lock().unwrap();
        state.ended = state.streams.len();
        drop(state);
        self.shared.changed.notify_all();
    }

    /// The streams stay open when their client hangs up, from here on: the
    /// yard of a proxy or a tunnel that takes a client's FIN for a half-close
    /// and goes on serving it. A real yard ends its stream then, and the
    /// fake does by default; a test of what a client does to stop its own
    /// stream asks for this one, or the yard's closing does the stopping.
    pub fn hold_streams(&self) {
        self.shared.state.lock().unwrap().held = true;
    }

    /// The yard serves the stream of a session's screen from here on: each
    /// one opened begins with `lines` ([`screen_frame`] makes a frame's).
    /// A yard is one from before the stream until a test asks for this.
    pub fn screen(&self, lines: &[String]) {
        let mut state = self.shared.state.lock().unwrap();
        state.screen.first = Some(lines.to_vec());
        state.screen.refused = None;
    }

    /// The streams of a screen that are open say `line` too. One that says
    /// why it `ended` closes after it.
    pub fn screen_says(&self, line: &str) {
        let mut state = self.shared.state.lock().unwrap();
        state.screen.said.push(line.to_string());
        drop(state);
        self.shared.changed.notify_all();
    }

    /// Every stream of a screen asked for from here on is refused, in plain
    /// text as the yard refuses one.
    pub fn refuse_screen(&self, status: u16, words: &str) {
        self.shared.state.lock().unwrap().screen.refused = Some((status, words.to_string()));
    }

    /// The streams of a screen that are open are cut, with no word of why.
    pub fn cut_screens(&self) {
        let mut state = self.shared.state.lock().unwrap();
        state.screen.cut = state.screen.opened;
        drop(state);
        self.shared.changed.notify_all();
    }

    /// The session of every stream of a screen asked for so far.
    pub fn screens_asked(&self) -> Vec<String> {
        self.shared.state.lock().unwrap().screen.asked.clone()
    }

    /// How many streams of a screen are open now. One its client left is
    /// open until the yard next looks.
    pub fn screens_open(&self) -> usize {
        self.shared.state.lock().unwrap().screen.open
    }

    /// An image the yard holds: `GET /blobs/<hash>` answers the bytes.
    pub fn blob(&self, hash: &str, bytes: &[u8]) {
        self.shared
            .state
            .lock()
            .unwrap()
            .blobs
            .insert(hash.into(), bytes.to_vec());
    }

    /// The next `times` requests for the image are taken and the connection
    /// closed with no reply, as by a server that goes away over them: a
    /// failure that passes. The one after them is answered as ever.
    #[cfg(test)]
    pub fn blob_unanswered(&self, hash: &str, times: usize) {
        self.shared
            .state
            .lock()
            .unwrap()
            .blobs_unanswered
            .insert(hash.into(), times);
    }

    /// The yard holds the conversation with `with`, these letters oldest
    /// first, and answers `Conversation` from it as docs/api.md says: what
    /// `after` and `before` leave, the newest `limit` of that, and `more`
    /// when the limit left older ones out.
    pub fn converse(&self, with: &str, letters: Vec<Value>) {
        self.shared
            .state
            .lock()
            .unwrap()
            .conversations
            .insert(with.into(), letters);
    }

    /// The yard is one built before `Conversation` had pages: a call with
    /// `limit` or `before` is refused, as any argument it does not have.
    pub fn old(&self) {
        self.shared.state.lock().unwrap().old = true;
    }

    /// The hash of every image asked for so far.
    pub fn blobs_asked(&self) -> Vec<String> {
        self.shared.state.lock().unwrap().blobs_asked.clone()
    }

    /// The `after` of every stream opened so far.
    pub fn streams_asked(&self) -> Vec<u64> {
        self.shared.state.lock().unwrap().streams.clone()
    }

    /// How many event lines the streams have written so far, each stream's
    /// counted. [`Yard::emit`] only hands an event to the streams: when this
    /// has gone up for it, the event is on the wire, and a client that reads
    /// has it at once.
    pub fn events_sent(&self) -> usize {
        self.shared.state.lock().unwrap().events_sent
    }

    /// The server goes away: its streams end and nothing listens any more.
    pub fn stop(&self) {
        self.shared.state.lock().unwrap().stopped = true;
        self.shared.changed.notify_all();
        if let Some(accept) = self.accept.lock().unwrap().take() {
            accept.join().unwrap();
        }
    }

    /// As `stop`, named for the test that is about the socket left behind.
    pub fn stop_listening(&self) {
        self.stop();
    }
}

impl Drop for Yard {
    fn drop(&mut self) {
        self.stop();
    }
}

fn serve(conn: Wire, shared: &Shared, listener: bool) {
    // A client that hangs up mid-reply is no failure of the test.
    let _ = serve_one(conn, shared, listener);
    #[cfg(test)]
    ready(shared);
}

/// An answer that is no call's: its status, and a body.
fn plain(conn: &mut Wire, status: &str, kind: &str, body: &str) -> io::Result<()> {
    write!(
        conn,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    conn.flush()
}

/// A code as the yard reads it: without its dash and spaces, in capitals.
fn code_of(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// A wrong code at the open pairing: counted, and the fifth ends the
/// pairing.
fn wrong_try(state: &mut State) {
    if let Some((_, wrong)) = state.pairing.as_mut() {
        *wrong += 1;
        if *wrong == 5 {
            state.pairing = None;
        }
    }
}

/// The open pairing is redeemed: it ends, and a device is added with a
/// token of its own, under the key its handshake or its run pinned where it
/// proved one. Answers the token, and the user and the name the device is
/// paired as.
fn redeem(state: &mut State, device_key: Option<String>) -> (String, String, String) {
    state.pairing = None;
    state.paired += 1;
    let token = format!("yardr-dev-paired-{}", state.paired);
    state.devices.push(token.clone());
    let (user, device) = state
        .pairing_for
        .take()
        .unwrap_or(("jo".to_string(), "laptop".to_string()));
    state
        .who
        .insert(token.clone(), (user.clone(), device.clone()));
    if let Some(key) = device_key {
        state.pinned.insert(token.clone(), key);
    }
    (token, user, device)
}

/// `POST /user/pair`: a token for the right code, once. A wrong code is
/// counted, and the fifth ends the pairing. A sealed code is redeemed
/// inside its handshake, and its answer sealed back: the pairing's
/// first message is opened before any code is read, so one that does
/// not open is no try against the pairing. A typed code's PAKE is the
/// third form ([`pair_pake`]).
fn pair(conn: &mut Wire, shared: &Shared, body: &[u8]) -> io::Result<()> {
    const JSON: &str = "application/json";
    let asked: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    if asked["pake"].is_object() {
        return pair_pake(conn, shared, &asked["pake"]);
    }
    // The yard's channel half of a sealed redemption, opened first.
    let mut opening: Option<(e2e::PairingHandshake, String)> = None;
    let typed = match asked["sealed"].as_str() {
        Some(sealed) => {
            let first = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(sealed)
                .unwrap_or_default();
            let private = shared
                .state
                .lock()
                .unwrap()
                .channel
                .as_ref()
                .map(|key| key.private);
            let Some(private) = private else {
                return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n");
            };
            match e2e::open_pairing(&private, &first) {
                Ok(opened) => {
                    let code = code_of(&opened.code);
                    let device = opened.device_key.clone();
                    opening = Some((opened, device));
                    code
                }
                Err(_) => return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n"),
            }
        }
        None => asked["code"].as_str().map(code_of).unwrap_or_default(),
    };
    if typed.len() != 8 {
        return plain(conn, "400 Bad Request", "text/plain", "no code\n");
    }
    let mut state = shared.state.lock().unwrap();
    let Some((code, _)) = state.pairing.as_ref() else {
        unreachable!("the path is there while a pairing is open")
    };
    if code_of(code) != typed {
        wrong_try(&mut state);
        drop(state);
        return plain(conn, "403 Forbidden", JSON, r#"{"refused": "wrong_code"}"#);
    }
    // A sealed pairing pins the device key its handshake proved,
    // under the token it bought.
    let (token, user, device) = redeem(
        &mut state,
        opening.as_ref().map(|(_, device)| device.clone()),
    );
    drop(state);
    let answer = format!(
        r#"{{"token": "{token}", "user": "{user}", "device": "{device}", "yard": "south"}}"#
    );
    match opening {
        Some((opened, _)) => {
            let sealed = opened.seal_answer(answer.as_bytes()).unwrap_or_default();
            let body = format!(
                r#"{{"sealed": "{}"}}"#,
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sealed)
            );
            plain(conn, "200 OK", JSON, &body)
        }
        None => plain(conn, "200 OK", JSON, &answer),
    }
}

/// The PAKE form of `POST /user/pair`, as the yard answers it (the yardr
/// repository's docs/users.md, "By a typed code, through a PAKE"): three
/// steps of one run over the code of the pairing that is open. A yard that
/// holds no channel key serves no run, as the real one; a step that names
/// no live run, or that is out of its order, or that is no message, is 400
/// and no try; a confirmation that does not hold is a wrong code, counted,
/// and spends the run; a finish spends it whatever it carries, and the
/// token crosses sealed under the run's key, with the yard's channel key
/// beside it for the device to pin.
fn pair_pake(conn: &mut Wire, shared: &Shared, ask: &Value) -> io::Result<()> {
    const JSON: &str = "application/json";
    let b64 = &base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let bad = |conn: &mut Wire| plain(conn, "400 Bad Request", "text/plain", "Bad Request\n");
    let field = |name: &str| ask[name].as_str().and_then(|text| b64.decode(text).ok());
    let said = |conn: &mut Wire, step: Value| {
        plain(
            conn,
            "200 OK",
            JSON,
            &serde_json::json!({ "pake": step }).to_string(),
        )
    };
    let mut state = shared.state.lock().unwrap();
    match ask["step"].as_str() {
        Some("start") => {
            // No channel key, no run: there is no static key to exchange.
            let code = state.pairing.as_ref().map(|(code, _)| code.clone());
            let (Some(first), Some(code), true) = (field("msg"), code, state.channel.is_some())
            else {
                return bad(conn);
            };
            let Ok((second, responder)) = pake::answer(&code, &first) else {
                return bad(conn);
            };
            let id = b64.encode(e2e::random16().unwrap_or([0; e2e::TAG_SIZE]));
            state.pake = Some(PakeRun {
                id: id.clone(),
                responder,
                confirmed: false,
            });
            drop(state);
            said(
                conn,
                serde_json::json!({"step": "exchange", "session": id, "msg": b64.encode(second)}),
            )
        }
        Some("confirm") => {
            let confirm = field("confirm");
            let live = state
                .pake
                .as_mut()
                .filter(|run| ask["session"].as_str() == Some(run.id.as_str()));
            let (Some(run), Some(confirm)) = (live, confirm) else {
                return bad(conn);
            };
            match run.responder.confirm(&confirm) {
                Ok(yard) => {
                    run.confirmed = true;
                    drop(state);
                    said(
                        conn,
                        serde_json::json!({"step": "confirmed", "confirm": b64.encode(yard)}),
                    )
                }
                Err(_) => {
                    state.pake = None;
                    wrong_try(&mut state);
                    drop(state);
                    plain(conn, "403 Forbidden", JSON, r#"{"refused": "wrong_code"}"#)
                }
            }
        }
        Some("finish") => {
            // A finish before the confirmation is refused and the run
            // lives on; a confirmed one is spent by it.
            let confirmed = state.pake.as_ref().is_some_and(|run| {
                run.confirmed && ask["session"].as_str() == Some(run.id.as_str())
            });
            if !confirmed {
                return bad(conn);
            }
            let run = state.pake.take().expect("a confirmed run is live");
            let Some(sealed) = field("key") else {
                return bad(conn);
            };
            let Ok(device) = run.responder.open_key(&sealed) else {
                return bad(conn);
            };
            let Some(yard) = state.channel.as_ref().map(|key| key.public) else {
                return bad(conn);
            };
            let (token, user, name) = redeem(&mut state, Some(e2e::channel_public(&device)));
            drop(state);
            let answer = serde_json::json!({
                "token": token, "user": user, "device": name, "yard": "south",
                "channel_key": e2e::channel_public(&yard),
            });
            let Ok(sealed) = run.responder.seal_answer(answer.to_string().as_bytes()) else {
                return bad(conn);
            };
            said(
                conn,
                serde_json::json!({"step": "done", "answer": b64.encode(sealed)}),
            )
        }
        _ => bad(conn),
    }
}

/// A sealed plaintext joined: its head length-prefixed, then its
/// body, as the client joins and splits it.
fn join_head(head: &[u8], body: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(4 + head.len() + body.len());
    plain.extend_from_slice(&(head.len() as u32).to_be_bytes());
    plain.extend_from_slice(head);
    plain.extend_from_slice(body);
    plain
}

/// [`join_head`] read back, none for a plaintext with no whole head.
fn split_head(plain: &[u8]) -> Option<(&[u8], &[u8])> {
    if plain.len() < 4 {
        return None;
    }
    let n = u32::from_be_bytes(plain[..4].try_into().ok()?) as usize;
    if n > plain.len() - 4 {
        return None;
    }
    Some((&plain[4..4 + n], &plain[4 + n..]))
}

/// One whole sealed answer: its head and body sealed under its call,
/// and the outer answer that carries it.
fn sealed_answer(
    conn: &mut Wire,
    session: &Arc<e2e::Session>,
    call: &[u8; e2e::CALL_SIZE],
    binding: &e2e::FirstBinding,
    status: u16,
    kind: &str,
    body: &[u8],
) -> io::Result<()> {
    let head = serde_json::json!({
        "status": status,
        "header": { "Content-Type": [kind] },
    })
    .to_string();
    let run = session
        .seal_whole(call, binding, &join_head(head.as_bytes(), body))
        .unwrap_or_default();
    write!(
        conn,
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nX-Edge-E2E: sealed\r\nX-Edge-E2E-Call: {}\r\nContent-Length: {}\r\n\r\n",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(call),
        run.len()
    )?;
    conn.write_all(&run)?;
    conn.flush()
}

/// `POST /user/e2e` at the yard: with no call named, a handshake,
/// whose answer is the tag of the session it founds; with one, the
/// enveloped call it names, opened whole and served as the plain
/// call it is. A session the yard does not know, and a device no
/// record pins, are refused bare, with no token's challenge: down a
/// link there is no token to challenge.
fn e2e_call(
    conn: &mut Wire,
    shared: &Shared,
    body: &[u8],
    call_header: Option<&str>,
    stream_header: Option<&str>,
) -> io::Result<()> {
    let private = shared
        .state
        .lock()
        .unwrap()
        .channel
        .as_ref()
        .map(|key| key.private);
    let Some(private) = private else {
        return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n");
    };
    let Some(call_text) = call_header else {
        // The handshake: opened to the yard's channel key, for a
        // device whose key a sealed pairing pinned, still let in.
        let opened = match e2e::open_channel(&private, body) {
            Ok(opened) => opened,
            Err(_) => return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n"),
        };
        let token = {
            let state = shared.state.lock().unwrap();
            state
                .pinned
                .iter()
                .find(|(_, key)| **key == opened.device_key)
                .map(|(token, _)| token.clone())
                .filter(|token| state.devices.contains(token))
        };
        let Some(token) = token else {
            return plain(conn, "401 Unauthorized", "text/plain", "Unauthorized\n");
        };
        let tag = e2e::random16().unwrap_or([0u8; e2e::TAG_SIZE]);
        let (reply, session) = match opened.seal_answer(&tag) {
            Ok(answer) => answer,
            Err(_) => return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n"),
        };
        let mut state = shared.state.lock().unwrap();
        state.handshakes += 1;
        if !state.forgetful {
            state.sessions.insert(tag.to_vec(), (session, token));
        }
        drop(state);
        write!(
            conn,
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",
            reply.len()
        )?;
        conn.write_all(&reply)?;
        return conn.flush();
    };
    let call: [u8; e2e::CALL_SIZE] = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(call_text)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .unwrap_or([0u8; e2e::CALL_SIZE]);
    if call == [0u8; e2e::CALL_SIZE] {
        return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n");
    }
    let tag = e2e::split_records(body)
        .ok()
        .and_then(|msgs| msgs.into_iter().next())
        .filter(|msg| msg.len() >= e2e::TAG_SIZE)
        .map(|msg| msg[..e2e::TAG_SIZE].to_vec());
    let found = tag.and_then(|tag| {
        let state = shared.state.lock().unwrap();
        state
            .sessions
            .get(&tag)
            .map(|(session, token)| (tag.clone(), session.clone(), token.clone()))
    });
    let Some((tag, session, token)) = found else {
        return plain(conn, "401 Unauthorized", "text/plain", "Unauthorized\n");
    };
    if !shared.state.lock().unwrap().devices.contains(&token) {
        shared.state.lock().unwrap().sessions.remove(&tag);
        return plain(conn, "401 Unauthorized", "text/plain", "Unauthorized\n");
    }
    let binding = e2e::FirstBinding {
        path: e2e::OUTER_PATH.to_string(),
        marker: stream_header.unwrap_or_default().to_string(),
        present: stream_header.is_some(),
    };
    plain_e2e(conn, shared, &session, &call, &binding, body, &token)
}

/// An enveloped call opened and served, under the session it rode.
fn plain_e2e(
    conn: &mut Wire,
    shared: &Shared,
    session: &Arc<e2e::Session>,
    call: &[u8; e2e::CALL_SIZE],
    binding: &e2e::FirstBinding,
    body: &[u8],
    token: &str,
) -> io::Result<()> {
    let opened = match session.open_whole(body, call, binding) {
        Ok(opened) => opened,
        Err(_) => return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n"),
    };
    let Some((head, inner)) = split_head(&opened) else {
        return plain(conn, "400 Bad Request", "text/plain", "Bad Request\n");
    };
    let asked: Value = serde_json::from_slice(head).unwrap_or(Value::Null);
    let method = asked["method"].as_str().unwrap_or_default();
    let path = asked["path"].as_str().unwrap_or_default().to_string();
    let is_events = path == "/user/events" || path.starts_with("/user/events?");
    if binding.present
        && let Some(asked) = path.strip_prefix("/user/screen?session=")
        && shared.state.lock().unwrap().screen.first.is_some()
    {
        if let Err((status, words)) = screen_asked(shared, asked) {
            return sealed_answer(
                conn,
                session,
                call,
                binding,
                status,
                "text/plain",
                words.as_bytes(),
            );
        }
        let mut sealer = sealed_head(conn, session, call, binding)?;
        return screen_stream(conn, shared, |conn, line| {
            let run = sealer.seal(line.as_bytes()).unwrap_or_default();
            conn.write_all(&run)
        });
    }
    if binding.present && !is_events {
        return sealed_answer(
            conn,
            session,
            call,
            binding,
            403,
            "text/plain",
            b"a call marked long-lived is no events stream\n",
        );
    }
    if is_events {
        let after: u64 = path
            .split("after=")
            .nth(1)
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        return sealed_stream(conn, shared, session, call, binding, after, token);
    }
    if method == "GET" && path == "/user/me" {
        let me = shared.state.lock().unwrap().who.get(token).cloned().map_or(
            ME.to_string(),
            |(user, device)| {
                format!(r#"{{"user": "{user}", "said_by": "{device}", "yard": "south"}}"#)
            },
        );
        return sealed_answer(
            conn,
            session,
            call,
            binding,
            200,
            "application/json",
            me.as_bytes(),
        );
    }
    if let Some(hash) = path.strip_prefix("/user/blobs/") {
        let blob = shared.state.lock().unwrap().blobs.get(hash).cloned();
        return match blob {
            Some(bytes) => sealed_answer(conn, session, call, binding, 200, "image/png", &bytes),
            None => sealed_answer(
                conn,
                session,
                call,
                binding,
                404,
                "text/plain",
                b"no such image\n",
            ),
        };
    }
    if method == "POST"
        && let Some(name) = path.strip_prefix("/user/call/")
    {
        return match call_reply(shared, name, inner, true) {
            Some(reply) => sealed_answer(
                conn,
                session,
                call,
                binding,
                reply.status,
                "application/json",
                reply.body.as_bytes(),
            ),
            None => Ok(()),
        };
    }
    sealed_answer(
        conn,
        session,
        call,
        binding,
        404,
        "text/plain",
        b"not found\n",
    )
}

/// The head of a sealed stream's answer, outer and inner, and the sealer its
/// lines go through.
fn sealed_head(
    conn: &mut Wire,
    session: &Arc<e2e::Session>,
    call: &[u8; e2e::CALL_SIZE],
    binding: &e2e::FirstBinding,
) -> io::Result<e2e::CallSealer> {
    write!(
        conn,
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nX-Edge-E2E: sealed\r\nX-Edge-E2E-Call: {}\r\n\r\n",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(call)
    )?;
    conn.flush()?;
    let mut sealer = e2e::CallSealer::new(session.clone(), call, binding);
    let head = serde_json::json!({
        "status": 200,
        "header": { "Content-Type": ["application/x-ndjson"] },
    })
    .to_string();
    let first = sealer
        .seal(&join_head(head.as_bytes(), &[]))
        .unwrap_or_default();
    conn.write_all(&first)?;
    conn.flush()?;
    Ok(sealer)
}

/// Notes that the stream of the session `asked`, as the request's query has
/// it, was asked for, or says what it is refused with.
fn screen_asked(shared: &Shared, asked: &str) -> Result<(), (u16, String)> {
    let mut state = shared.state.lock().unwrap();
    let mut session = Vec::new();
    let mut bytes = asked.bytes();
    while let Some(byte) = bytes.next() {
        session.push(match byte {
            b'%' => {
                let hex: String = bytes.by_ref().take(2).map(char::from).collect();
                u8::from_str_radix(&hex, 16).unwrap_or(b'%')
            }
            byte => byte,
        });
    }
    state
        .screen
        .asked
        .push(String::from_utf8_lossy(&session).into_owned());
    match (&state.screen.refused, &state.screen.first) {
        (Some(refused), _) => Err(refused.clone()),
        (None, None) => Err((404, "404 page not found\n".to_string())),
        (None, Some(_)) => Ok(()),
    }
}

/// The stream of a session's screen past its head: the lines it begins with,
/// then every one said since, each through `write`, until it says why it
/// ended, the yard cuts it or its client hangs up.
fn screen_stream(
    conn: &mut Wire,
    shared: &Shared,
    mut write: impl FnMut(&mut Wire, &str) -> io::Result<()>,
) -> io::Result<()> {
    let mut reader = conn.try_clone()?;
    let mut state = shared.state.lock().unwrap();
    let mut lines = state.screen.first.clone().unwrap_or_default();
    let mut heard = state.screen.said.len();
    let number = state.screen.opened;
    state.screen.opened += 1;
    state.screen.open += 1;
    let done = loop {
        lines.extend(state.screen.said[heard..].iter().cloned());
        heard = state.screen.said.len();
        let cut = state.stopped || number < state.screen.cut;
        drop(state);
        let mut done = None;
        for line in lines.drain(..) {
            let ended = serde_json::from_str::<Value>(&line).is_ok_and(|l| !l["ended"].is_null());
            let wrote = write(conn, &format!("{line}\n")).and_then(|()| conn.flush());
            if wrote.is_err() || ended {
                done = Some(wrote);
                break;
            }
        }
        if done.is_none() && (cut || reader.hung_up()) {
            done = Some(Ok(()));
        }
        state = shared.state.lock().unwrap();
        if let Some(done) = done {
            break done;
        }
        if state.screen.said.len() == heard {
            state = shared.changed.wait_timeout(state, LOOK).unwrap().0;
        }
    };
    state.screen.open -= 1;
    done
}

/// The sealed events stream: the answer's records as events cross,
/// each event a line of the joined plaintext, the first record
/// holding the sealed head. It ends as the plain stream ends: cut on
/// the yard's stop or its device's removal, with no final record.
fn sealed_stream(
    conn: &mut Wire,
    shared: &Shared,
    session: &Arc<e2e::Session>,
    call: &[u8; e2e::CALL_SIZE],
    binding: &e2e::FirstBinding,
    after: u64,
    token: &str,
) -> io::Result<()> {
    let mut sealer = sealed_head(conn, session, call, binding)?;
    let mut reader = conn.try_clone()?;
    let mut state = shared.state.lock().unwrap();
    state.streams.push(after);
    let opened = state.streams.len() - 1;
    let mut sent = 0;
    let mut last = last_event(&state, after);
    loop {
        while sent < state.events.len() {
            let event = state.events[sent].clone();
            sent += 1;
            let seq = serde_json::from_str::<Value>(&event)
                .ok()
                .and_then(|e| e["seq"].as_u64())
                .unwrap_or(0);
            if seq > after && opened >= state.muted {
                let run = sealer
                    .seal(format!("{event}\n").as_bytes())
                    .unwrap_or_default();
                drop(state);
                conn.write_all(&run)?;
                conn.flush()?;
                state = shared.state.lock().unwrap();
                state.events_sent += 1;
            }
        }
        if let Some(event) = last.take() {
            let run = sealer
                .seal(format!("{event}\n").as_bytes())
                .unwrap_or_default();
            conn.write_all(&run)?;
            conn.flush()?;
        }
        let removed = !state.devices.contains(&token.to_string());
        // A session the yard forgot takes the stream it carried with it.
        let forgotten = !state
            .sessions
            .values()
            .any(|(held, _)| Arc::ptr_eq(held, session));
        if state.stopped || removed || forgotten || opened < state.ended {
            return Ok(());
        }
        state = shared.changed.wait_timeout(state, LOOK).unwrap().0;
        if !state.held && reader.hung_up() {
            return Ok(());
        }
    }
}

/// A user of the yard opens a pairing for a device of their own, as the
/// yard's web page does for the user the edge's token maps: a code for the
/// user and the device name. A pairing that is open already is refused with
/// the user who holds it, the operator's included.
fn open_for(shared: &Shared, user: &str, device: &str) -> Result<String, String> {
    let mut state = shared.state.lock().unwrap();
    if state.pairing.is_some() {
        return Err(state
            .pairing_for
            .as_ref()
            .map_or("jo".to_string(), |(holder, _)| holder.clone()));
    }
    state.opened += 1;
    let code = format!("OPEN{:04}", state.opened);
    state.pairing = Some((code.clone(), 0));
    state.pairing_for = Some((user.to_string(), device.to_string()));
    Ok(format!("{}-{}", &code[..4], &code[4..]))
}

/// Whether a request for `target` is held without answer: one whose
/// prefix is stalled, or the first for a prefix stalled once.
fn stalled(shared: &Shared, target: &str) -> bool {
    let mut state = shared.state.lock().unwrap();
    if state.stall.iter().any(|prefix| target.starts_with(prefix)) {
        return true;
    }
    if let Some(held) = state
        .stall_once
        .iter()
        .position(|prefix| target.starts_with(prefix))
    {
        state.stall_once.remove(held);
        return true;
    }
    false
}

#[cfg(test)]
fn ready(shared: &Shared) {
    if let Some(ready) = &shared.state.lock().unwrap().ready {
        let _ = ready.send(());
    }
}

/// Holds a stalled request's connection open until the yard stops, as a
/// yard that never answers holds it.
fn hold_until_stopped(shared: &Shared) {
    #[cfg(test)]
    ready(shared);
    let mut state = shared.state.lock().unwrap();
    while !state.stopped {
        state = shared.changed.wait_timeout(state, LOOK).unwrap().0;
    }
}

fn serve_one(conn: Wire, shared: &Shared, listener: bool) -> io::Result<()> {
    conn.set_nonblocking(false)?;
    let mut reader = BufReader::new(conn.try_clone()?);
    let mut conn = conn;
    let mut head = String::new();
    let mut length = 0usize;
    let mut token = None;
    let mut e2e_call_header: Option<String> = None;
    let mut e2e_stream_header: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        head.push_str(&line);
        if line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("authorization") {
                token = value.trim().strip_prefix("Bearer ").map(str::to_string);
            } else if name.eq_ignore_ascii_case("x-edge-e2e-call") {
                e2e_call_header = Some(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("x-edge-e2e-stream") {
                e2e_stream_header = Some(value.trim().to_string());
            }
        }
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    let mut target = head.split_whitespace().nth(1).unwrap_or("").to_string();
    {
        let mut state = shared.state.lock().unwrap();
        state.last_request = head.clone();
        state.requests += 1;
        state.request_times.push((target.clone(), Instant::now()));
    }

    // At the listener everything is under /user/, for a device's token:
    // 404 in a yard with no device, 401 for whatever else is not let in,
    // whatever was asked for. The pairing alone takes a code instead.
    if listener {
        let (pairing, devices, known) = {
            let state = shared.state.lock().unwrap();
            let known = token.as_ref().is_some_and(|t| state.devices.contains(t));
            (state.pairing.is_some(), state.devices.len(), known)
        };
        // Who the device is: the user and the name it was paired as, jo's
        // laptop for one the yard started with.
        let me = token
            .as_ref()
            .and_then(|token| shared.state.lock().unwrap().who.get(token).cloned())
            .map_or(ME.to_string(), |(user, device)| {
                format!(r#"{{"user": "{user}", "said_by": "{device}", "yard": "south"}}"#)
            });
        if target == "/user/pair" && pairing {
            if stalled(shared, &target) {
                hold_until_stopped(shared);
                return Ok(());
            }
            return pair(&mut conn, shared, &body);
        }
        // The channel's path takes no token: the handshake in it is
        // the credential. It is the yard's alone whatever state the
        // devices stand in.
        if target == "/user/e2e" {
            return e2e_call(
                &mut conn,
                shared,
                &body,
                e2e_call_header.as_deref(),
                e2e_stream_header.as_deref(),
            );
        }
        if devices == 0 {
            return plain(
                &mut conn,
                "404 Not Found",
                "text/plain",
                "404 page not found\n",
            );
        }
        let under = target.strip_prefix("/user").map(str::to_string);
        match under {
            Some(path) if known => target = path,
            // As the yard refuses a token it does not know: plain
            // `Unauthorized` with `WWW-Authenticate: Bearer`, which the
            // edge passes through byte for byte, adding nothing.
            _ => {
                let body = "Unauthorized\n";
                write!(
                    conn,
                    "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Bearer\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )?;
                return conn.flush();
            }
        }
        if target == "/me" {
            return plain(&mut conn, "200 OK", "application/json", &me);
        }
    }
    // The stream of a device ends when the device is removed.
    let token = token.filter(|_| listener);

    // A stalled request is read and never answered: the connection is held
    // open until the yard stops, so the client's read gives up for its
    // timeout. A stalled call was still asked.
    if stalled(shared, &target) {
        if let Some(method) = target.strip_prefix("/call/") {
            let args: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            shared
                .state
                .lock()
                .unwrap()
                .asked
                .push((method.to_string(), args));
        }
        hold_until_stopped(shared);
        return Ok(());
    }

    if let Some(query) = target.strip_prefix("/events") {
        let after: u64 = query
            .strip_prefix("?after=")
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        return stream(conn, shared, after, token);
    }
    if let Some(asked) = target.strip_prefix("/screen?session=") {
        if let Err((status, words)) = screen_asked(shared, asked) {
            return plain(&mut conn, &format!("{status} X"), "text/plain", &words);
        }
        write!(
            conn,
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n"
        )?;
        conn.flush()?;
        return screen_stream(&mut conn, shared, |conn, line| {
            write!(conn, "{:x}\r\n{line}\r\n", line.len())
        });
    }
    if let Some(hash) = target.strip_prefix("/blobs/") {
        let blob = {
            let mut state = shared.state.lock().unwrap();
            state.blobs_asked.push(hash.to_string());
            if let Some(left) = state.blobs_unanswered.get_mut(hash)
                && *left > 0
            {
                *left -= 1;
                return Ok(());
            }
            state.blobs.get(hash).cloned()
        };
        match blob {
            Some(bytes) => {
                write!(
                    conn,
                    "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
                    bytes.len()
                )?;
                conn.write_all(&bytes)?;
            }
            // The one answer that is no JSON.
            None => {
                let line = "no such image\n";
                write!(
                    conn,
                    "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{line}",
                    line.len()
                )?;
            }
        }
        return conn.flush();
    }

    let method = target.strip_prefix("/call/").unwrap_or("").to_string();
    let Some(reply) = call_reply(shared, &method, &body, listener) else {
        return Ok(());
    };
    let head = format!(
        "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nX-Yardr-Revision: fake\r\nX-Yardr-Pid: 1\r\n",
        reply.status
    );
    match reply.chunk {
        None => write!(
            conn,
            "{head}Content-Length: {}\r\n\r\n{}",
            reply.body.len(),
            reply.body
        )?,
        Some(size) => {
            write!(conn, "{head}Transfer-Encoding: chunked\r\n\r\n")?;
            for chunk in reply.body.as_bytes().chunks(size) {
                write!(conn, "{:x}\r\n", chunk.len())?;
                conn.write_all(chunk)?;
                conn.write_all(b"\r\n")?;
            }
            conn.write_all(b"0\r\n\r\n")?;
        }
    }
    conn.flush()
}

/// Whether the yard is one of the shots' that a local yardr changes: one with
/// a line of its own, or with depots.
fn is_a_shot_s(state: &State) -> bool {
    #[cfg(all(unix, debug_assertions))]
    if !state.shot_depots.is_empty() {
        return true;
    }
    state.shot_line.is_some()
}

/// The yard's answer to one call, plain or sealed: the call recorded
/// as asked, held where the test holds it, and answered from what the
/// test stands the yard answering. None where the method is silent:
/// the call is taken and never answered.
fn call_reply(shared: &Shared, method: &str, body: &[u8], listener: bool) -> Option<Reply> {
    let mut state = shared.state.lock().unwrap();
    let args: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    state.asked.push((method.to_string(), args.clone()));
    if !listener
        && is_a_shot_s(&state)
        && matches!(
            method,
            "ShotGroupAdd" | "ShotGroupSet" | "ShotRouteAdd" | "ShotRouteRm" | "ShotRouteSet"
        )
    {
        let answer = shot_worker(&mut state, method, body);
        return Some(Reply {
            status: if answer.is_some() { 200 } else { 400 },
            body: answer.unwrap_or_default().to_string(),
            chunk: None,
        });
    }
    #[cfg(all(unix, debug_assertions))]
    if !listener && method == "ShotDepot" {
        let body = shot_depot(&mut state, body)
            .unwrap_or_else(|why| serde_json::json!({ "error": why }))
            .to_string();
        shared.changed.notify_all();
        return Some(Reply {
            status: 200,
            body,
            chunk: None,
        });
    }
    if !listener && let Some(at) = method.strip_prefix("ShotStageSet/") {
        let ok = at
            .split_once('/')
            .and_then(|(flow, stage)| shot_stage_set(&mut state, flow, stage, body))
            .is_some();
        return Some(Reply {
            status: if ok { 200 } else { 400 },
            body: if ok {
                "{}"
            } else {
                r#"{"error":"unknown shot stage"}"#
            }
            .into(),
            chunk: None,
        });
    }
    if !listener && let Some(name) = method.strip_prefix("ShotFlowSet/") {
        let ok = shot_flow_set(&mut state, name, &args).is_some();
        if ok {
            shared.changed.notify_all();
        }
        return Some(Reply {
            status: if ok { 200 } else { 400 },
            body: if ok {
                "{}"
            } else {
                r#"{"error":"unknown shot flow"}"#
            }
            .into(),
            chunk: None,
        });
    }
    // A held call is asked and not answered yet: it waits here, with the
    // lock let go, for the test to let it through.
    if state.hold_calls.contains(&method.to_string()) {
        state.calls_held.push(method.to_string());
        while !state.stopped && state.hold_calls.contains(&method.to_string()) {
            state = shared.changed.wait_timeout(state, LOOK).unwrap().0;
        }
        if let Some(at) = state.calls_held.iter().position(|m| m == method) {
            state.calls_held.remove(at);
        }
    }
    let by_arg = state
        .answers_for
        .iter()
        .find(|((m, arg, is), _)| {
            // A string argument is matched by its value, and a number by
            // its digits.
            m == method
                && (args[arg.as_str()] == is.as_str()
                    || args[arg.as_str()]
                        .as_u64()
                        .is_some_and(|n| n.to_string() == *is))
        })
        .map(|(_, reply)| reply.clone());
    if state.silent.contains(&method.to_string()) {
        return None;
    }
    // As the yard takes the arguments of `ApproveAsk`, where it has the
    // call: at its listener by name, as every call's there, and on its
    // socket in their order, since by name the socket takes only the
    // calls its API page names.
    let misshapen = method == "ApproveAsk"
        && state.answers.contains_key(method)
        && args.is_object() != listener;
    let refused = misshapen.then(|| {
        let why = if listener {
            "arguments: over the network ApproveAsk takes them as a JSON object, by name"
        } else {
            "arguments: ApproveAsk takes them as a JSON array: only the calls docs/api.md names take them by name"
        };
        Reply {
            status: 200,
            body: serde_json::json!({"error": {"code": "error", "message": why}}).to_string(),
            chunk: None,
        }
    });
    if state.live {
        live_write(&mut state, method, &args);
        shared.changed.notify_all();
    }
    let once = state.once.get_mut(method).and_then(VecDeque::pop_front);
    let held = (method == "Conversation")
        .then(|| conversation(&state, &args))
        .flatten();
    let scripted = refused
        .or(once)
        .or(by_arg)
        .or(held)
        .or_else(|| state.answers.get(method).cloned());
    // A write to the line a test left unscripted is the yard's own to
    // answer, from the line the test scripted.
    let written = match scripted {
        Some(_) => None,
        None if method == "DepotFile" => depot_file(&mut state, &args),
        None => line_write(&mut state, method, &args)
            .or_else(|| group_write(&mut state, method, &args))
            .or_else(|| crew_write(&mut state, method, &args))
            .or_else(|| route_write(&mut state, method, &args)),
    };
    Some(scripted.or(written).unwrap_or_else(|| Reply {
        status: 200,
        body: format!(r#"{{"error":{{"code":"error","message":"no such method {method}"}}}}"#),
        chunk: None,
    }))
}

fn shot_worker(state: &mut State, method: &str, body: &[u8]) -> Option<Value> {
    let args = std::str::from_utf8(body)
        .ok()?
        .split_terminator('\0')
        .collect::<Vec<_>>();
    if method == "ShotGroupSet" {
        // Up to --, the window's own flags; then the group and the one
        // setting: `cmd=<it>`, or `prompt=<file>`, which is `--unset prompt`
        // among the flags where it is taken back.
        let [.., before, setting] = args.as_slice() else {
            return None;
        };
        let unset = args.starts_with(&["--unset", "prompt"]);
        // An unset has no setting after the group.
        let name = if unset { setting } else { before };
        let (key, value, read) = if unset {
            ("prompt", Value::Null, Value::Null)
        } else if let Some(path) = setting.strip_prefix("prompt=") {
            let text = std::fs::read_to_string(path).ok()?;
            let read = serde_json::json!({"path": path, "source": "file", "found": path,
                "digest": digest(&text), "text": text, "carriable": true, "why": ""});
            ("prompt", path.into(), read)
        } else {
            let given = setting.strip_prefix("cmd=")?;
            let cmd = serde_json::from_str(given).unwrap_or_else(|_| given.to_string());
            ("cmd", Value::from(cmd.clone()), cmd.into())
        };
        let mut groups: Value = serde_json::from_str(&state.answers.get("Groups")?.body).ok()?;
        let rows = groups["result"].as_array_mut()?;
        rows.iter_mut().find(|g| g["name"] == *name)?["config"][key] = value;
        state.answers.get_mut("Groups")?.body = groups.to_string();
        let reply = state
            .answers_for
            .get_mut(&("Line".into(), "depot".into(), "yardr".into()))?;
        let mut line: Value = serde_json::from_str(&reply.body).ok()?;
        let flows = line["result"]["flows"].as_array_mut()?;
        for stage in
            (flows.iter_mut()).flat_map(|f| f["stages"].as_array_mut().into_iter().flatten())
        {
            // Asked, not indexed: that would give a stage without a route one.
            let chain = stage.pointer_mut("/route/chain");
            for group in chain.and_then(Value::as_array_mut).into_iter().flatten() {
                if group["name"] == *name {
                    group[key] = read.clone();
                }
            }
        }
        reply.body = line.to_string();
        return Some(serde_json::json!({}));
    }
    if method != "ShotGroupAdd" {
        let reply = state.answers.get_mut("Routes")?;
        let mut routes: Value = serde_json::from_str(&reply.body).ok()?;
        let rows = routes["result"].as_array_mut()?;
        let route = if method == "ShotRouteRm" {
            let id = *args.last()?;
            rows.remove(rows.iter().position(|r| r["id"] == id)?)
        } else if method == "ShotRouteSet" {
            // --group g[@when], each --else (one empty drops them), -- id.
            let id = *args.last()?;
            let row = rows.iter_mut().find(|r| r["id"] == id)?;
            let mut links = Vec::new();
            for pair in args.as_chunks::<2>().0 {
                match pair[0] {
                    "--group" => {
                        let (group, when) = pair[1].split_once('@').unwrap_or((pair[1], ""));
                        row["group"] = group.into();
                        row["when"] = when.into();
                    }
                    "--else" if pair[1].is_empty() => {}
                    "--else" => {
                        let (link, when) = pair[1].split_once('@').unwrap_or((pair[1], ""));
                        links.push(serde_json::json!({"name": link, "when": when}));
                    }
                    _ => break,
                }
            }
            // `route set` keeps the groups after the first unless it is
            // given --else.
            if args.contains(&"--else") {
                row["else"] = links.into();
            }
            row.clone()
        } else {
            // The flags of `yardr route add`, as Build's Add and a rename
            // give them, up to the window's own (--json, --actor).
            let mut route = serde_json::json!({});
            for pair in args.as_chunks::<2>().0 {
                let value = pair[1];
                match pair[0] {
                    "--stage" | "--depot" | "--note" | "--originator" => {
                        route[&pair[0][2..]] = value.into()
                    }
                    "--type" => route["type"] = value.into(),
                    "--bead-priority" => route["bead_priority"] = value.parse::<i64>().ok()?.into(),
                    "--label" => match route["label"].is_null() {
                        true => route["label"] = value.into(),
                        false => {
                            let mut more =
                                route["and_labels"].as_array().cloned().unwrap_or_default();
                            more.push(value.into());
                            route["and_labels"] = more.into();
                        }
                    },
                    "--group" => {
                        let (group, when) = value.split_once('@').unwrap_or((value, ""));
                        route["group"] = group.into();
                        route["when"] = when.into();
                    }
                    "--else" => {
                        let (link, when) = value.split_once('@').unwrap_or((value, ""));
                        let mut links = route["else"].as_array().cloned().unwrap_or_default();
                        links.push(serde_json::json!({"name": link, "when": when}));
                        route["else"] = links.into();
                    }
                    _ => break,
                }
            }
            let (depot, stage) = (route["depot"].as_str()?, route["stage"].as_str()?);
            route["id"] = format!("r-{depot}-{stage}").into();
            rows.insert(0, route.clone());
            route
        };
        reply.body = routes.to_string();
        shot_route_line(state, &route);
        return Some(route);
    }
    let mut group = serde_json::json!({"name":args.last()?,"limit":1,"config":{}});
    for pair in args.as_chunks::<2>().0 {
        match pair[0] {
            "--runner" => group["runner"] = pair[1].into(),
            "--members" => {
                group["members"] = serde_json::json!(pair[1].split(',').collect::<Vec<_>>())
            }
            "--set" => {
                let (k, v) = pair[1].split_once('=')?;
                group["config"][k] = v.into();
            }
            "--limit" => {}
            _ => break,
        }
    }
    let reply = state.answers.get_mut("Groups")?;
    let mut groups: Value = serde_json::from_str(&reply.body).ok()?;
    groups["result"].as_array_mut()?.push(group);
    reply.body = groups.to_string();
    Some(serde_json::json!({}))
}

/// The shot's lines after its route `changed` was made, set or removed: the
/// stage it names is served, in each depot's line, by the depot's own route,
/// else the yard default, and by one for the flow's bead type before one for
/// any, as the yard reads it, with the group's chain as `Line` gives it. Where
/// `changed` served it and no route does now, nobody serves it.
fn shot_route_line(state: &mut State, changed: &Value) {
    let rows = |key: &str| {
        state
            .answers
            .get(key)
            .and_then(|a| serde_json::from_str::<Value>(&a.body).ok())
            .and_then(|v| v["result"].as_array().cloned())
            .unwrap_or_default()
    };
    let (routes, groups) = (rows("Routes"), rows("Groups"));
    let lines = (state.answers_for.iter_mut())
        .filter(|((method, by, _), _)| method == "Line" && by == "depot");
    for ((_, _, depot), reply) in lines {
        let Ok(mut line) = serde_json::from_str::<Value>(&reply.body) else {
            continue;
        };
        let flows = line["result"]["flows"].as_array_mut();
        for flow in flows.into_iter().flatten() {
            route_stages(flow, depot, &routes, &groups, changed);
        }
        reply.body = line.to_string();
    }
}

/// The stages of one flow of `depot`'s line, for [`shot_route_line`].
fn route_stages(
    flow: &mut Value,
    depot: &str,
    routes: &[Value],
    groups: &[Value],
    changed: &Value,
) {
    let kind = flow["type"].as_str().unwrap_or_default().to_string();
    let unset = |said: &Value| said.as_str().is_none_or(str::is_empty);
    let stages = flow["stages"].as_array_mut().into_iter().flatten();
    for stage in stages.filter(|stage| stage["stage"] == changed["stage"]) {
        let of = |own: bool, typed: bool| {
            routes.iter().find(|r| {
                r["stage"] == stage["stage"]
                    && if own {
                        r["depot"] == depot
                    } else {
                        unset(&r["depot"])
                    }
                    && if typed {
                        r["type"] == *kind
                    } else {
                        unset(&r["type"])
                    }
            })
        };
        let ways = [(true, true), (true, false), (false, true), (false, false)];
        let Some(route) = ways.into_iter().find_map(|(own, typed)| of(own, typed)) else {
            if stage["route"]["id"] == changed["id"] {
                stage["route"] = Value::Null;
            }
            continue;
        };
        let Some(g) = groups.iter().find(|g| g["name"] == route["group"]) else {
            continue;
        };
        let scope = match route["depot"].is_null() {
            true => "yard-wide",
            false => "this depot's own",
        };
        let mut chain = stage["route"]["chain"][0].clone();
        if chain["name"] != g["name"] {
            chain = serde_json::json!({"name": g["name"], "runner": g["runner"],
                    "members": g["members"].as_array().cloned().unwrap_or_default(),
                    "kind": g["config"]["kind"].as_str().unwrap_or_default(),
                    "model": g["config"]["model"].as_str().unwrap_or_default(),
                    "cmd": g["config"]["cmd"].as_str().unwrap_or_default()});
        }
        stage["route"] = serde_json::json!({"id": route["id"], "scope": scope,
                "chain": [chain], "limit": 1});
    }
}

/// What a write of the person's leaves in a yard that is [`Yard::live`]: an
/// event for a mail, and for an ask its row among the decided.
fn live_write(state: &mut State, method: &str, args: &Value) -> Option<()> {
    let now = chrono::Utc::now().to_rfc3339();
    if method == "Mail" {
        let head = state.answers.get_mut("Head")?;
        let seq = serde_json::from_str::<Value>(&head.body).ok()?["result"].as_u64()? + 1;
        head.body = serde_json::json!({ "result": seq }).to_string();
        let mut data = serde_json::json!({ "to": args["to"], "text": args["text"] });
        if !args["files"].is_null() {
            data["files"] = args["files"].clone();
        }
        let event = serde_json::json!({"seq": seq, "kind": "mail", "actor": args["actor"],
            "at": now, "data": data});
        state.events.push(event.to_string());
        return Some(());
    }
    let ended = match method {
        "AnswerAsk" | "ApproveAsk" => "answered",
        "DeclineAsk" => "declined",
        "DeferAsk" => "put aside",
        _ => return None,
    };
    // `ApproveAsk` goes to the socket in its arguments' order.
    let (bead, ask) = (
        args["bead"].as_str().or_else(|| args[0].as_str())?,
        args["ask"].as_u64().or_else(|| args[1].as_u64())?,
    );
    let of = ("Bead".to_string(), "bead".to_string(), bead.to_string());
    let reply = state.answers_for.get_mut(&of)?;
    let mut read: Value = serde_json::from_str(&reply.body).ok()?;
    let mut asks = read["result"]["asks"].as_array_mut()?.iter_mut();
    let asked = asks.find(|row| row["ask"] == ask)?;
    // The yard names the option that was picked beside its number.
    let picked = args["option"].as_u64().and_then(|n| n.checked_sub(1));
    let label = picked.map_or(Value::Null, |at| {
        asked["options"][at as usize]["label"].clone()
    });
    let end = |ask: &mut Value| {
        ask["state"] = ended.into();
        for said in ["option", "picks", "words"] {
            if !args[said].is_null() {
                ask[said] = args[said].clone();
            }
        }
        if !label.is_null() {
            ask["option_label"] = label.clone();
        }
    };
    end(asked);
    reply.body = read.to_string();
    let reply = state.answers.get_mut("UserAsks")?;
    let mut queue: Value = serde_json::from_str(&reply.body).ok()?;
    let open = queue["result"]["open"].as_array_mut()?;
    let mut row = open.remove(open.iter().position(|row| row["ask"] == ask)?);
    end(&mut row);
    queue["result"]["decided"].as_array_mut()?.insert(0, row);
    reply.body = queue.to_string();
    Some(())
}

/// Only the shot's local yardr sends this: the stage file of `stage` of
/// the store flow `flow` is the text sent, at the store's path.
fn shot_stage_set(state: &mut State, flow: &str, stage: &str, text: &[u8]) -> Option<()> {
    let text = std::str::from_utf8(text).ok()?;
    let reply = state
        .answers_for
        .get_mut(&("Line".into(), "depot".into(), "yardr".into()))?;
    let mut line: Value = serde_json::from_str(&reply.body).ok()?;
    let at = line["result"]["flows"]
        .as_array_mut()?
        .iter_mut()
        .filter(|f| f["name"] == flow && f["source"] == "store")
        .flat_map(|f| f["stages"].as_array_mut().into_iter().flatten())
        .find(|s| s["stage"] == stage)?;
    at["stage_file"] = serde_json::json!({
        "path": format!("flows/{flow}/{stage}.md"),
        "text": text,
    });
    reply.body = line.to_string();
    Some(())
}

/// `yardr depot` and `yardr flow show`, as a shot's local yardr sends their
/// words: the record changes, the flows the yard tells of with it, and the
/// event says so.
#[cfg(all(unix, debug_assertions))]
fn shot_depot(state: &mut State, body: &[u8]) -> Result<Value, String> {
    let unread = || "a shot takes no such depot command".to_string();
    let words: Vec<&str> = std::str::from_utf8(body)
        .map_err(|_| unread())?
        .split_terminator('\0')
        .collect();
    let (command, rest) = words.split_first().ok_or_else(unread)?;
    let split = rest.iter().position(|word| *word == "--");
    let (flags, names) = rest.split_at(split.unwrap_or(rest.len()));
    let flag = |name: &str| {
        (flags.iter())
            .find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_default()
    };
    if *command == "list" {
        return Ok(Value::Array(state.shot_depots.clone()));
    }
    if *command == "flow-list" {
        let standing = ["default", "design.design", "type/release"].map(String::from);
        let removed = |name: &&String| !state.shot_removed.contains(name);
        let named = (standing.iter().filter(removed)).chain(state.shot_flows.keys());
        let listed = named.map(|name| serde_json::json!({"name": name, "source": "store"}));
        return Ok(listed.collect());
    }
    let name = *names.get(1).ok_or_else(unread)?;
    let gone = || format!("depot {name}: not found");
    let at = (state.shot_depots.iter()).position(|depot| depot["name"] == name);
    let reply = state.answers.get("Flows").ok_or_else(unread)?;
    let mut told: Value = serde_json::from_str(&reply.body).map_err(|_| unread())?;
    let flows = told["result"]["depots"].as_array_mut().ok_or_else(unread)?;
    let lined = flows.iter().position(|depot| depot["name"] == name);
    let (answer, event) = match *command {
        "show" => return at.map(|at| state.shot_depots[at].clone()).ok_or_else(gone),
        "flow-show" => {
            // A name that is no depot's is a flow's, read to be copied.
            let Some(at) = lined else {
                let mut flow = shot_rules(state, name).ok_or_else(gone)?;
                flow["name"] = name.into();
                return Ok(serde_json::json!({"flow": flow, "stage_files": {}}));
            };
            let stored = (flows[at]["flows"].as_array().into_iter().flatten())
                .filter(|flow| flow["source"] == "store");
            let shown = stored.map(|flow| {
                serde_json::json!({"type": flow["type"], "source": {"kind": "store"},
                    "flow": {"name": flow["name"]}})
            });
            return Ok(shown.collect());
        }
        "flow-rm" => {
            let used = flows.iter().any(|depot| {
                (depot["flows"].as_array().into_iter().flatten()).any(|flow| flow["name"] == name)
            });
            if used || shot_rules(state, name).is_none() {
                return Err(format!("flow {name}: a depot follows it, or there is none"));
            }
            state.shot_flows.remove(name);
            state.shot_removed.push(name.to_string());
            return Ok(serde_json::json!({}));
        }
        "add" => {
            let clone = !flag("--clone").is_empty();
            let path = match names.get(2) {
                Some(path) => path.to_string(),
                None => return Err(unread()),
            };
            let base = match clone {
                true => "origin/main",
                false => flag("--base"),
            };
            let kind = if base.is_empty() { "dir" } else { "git" };
            let depot = serde_json::json!({"name": name, "path": path, "kind": kind,
                "base": base, "test": flag("--test")});
            match at {
                Some(at) => state.shot_depots[at] = depot.clone(),
                None => state.shot_depots.push(depot.clone()),
            }
            (state.shot_depots).sort_by_key(|depot| depot["name"].to_string());
            if lined.is_none() {
                flows.push(
                    serde_json::json!({"name": name, "kind": kind, "travelling": 0,
                    "flows": [], "elsewhere": []}),
                );
            }
            (depot, "depot_updated")
        }
        "init" => {
            let depot = &mut flows[lined.ok_or_else(gone)?];
            shot_point(state, depot, "", Some("default"));
            (serde_json::json!({"result": {}}), "flow_pointer_set")
        }
        "flow" => {
            let depot = &mut flows[lined.ok_or_else(gone)?];
            let clear = flags.contains(&"--clear");
            let flow = names.get(2).filter(|_| !clear).copied();
            shot_point(state, depot, flag("--type"), flow);
            let event = if clear {
                "flow_pointer_cleared"
            } else {
                "flow_pointer_set"
            };
            (serde_json::json!({}), event)
        }
        "rm" => {
            let held = lined.is_some_and(|at| flows[at]["travelling"].as_u64() > Some(0));
            if held {
                return Err(format!(
                    "depot {name}: open beads are in it; close or move them first"
                ));
            }
            state.shot_depots.remove(at.ok_or_else(gone)?);
            if let Some(at) = lined {
                flows.remove(at);
            }
            (serde_json::json!({"depot": name}), "depot_removed")
        }
        _ => return Err(unread()),
    };
    if let Some(reply) = state.answers.get_mut("Flows") {
        reply.body = told.to_string();
    }
    let head = state.answers.get_mut("Head").ok_or_else(unread)?;
    let read: Value = serde_json::from_str(&head.body).map_err(|_| unread())?;
    let seq = read["result"].as_u64().unwrap_or_default() + 1;
    head.body = serde_json::json!({ "result": seq }).to_string();
    let event = serde_json::json!({"seq": seq, "kind": event, "actor": "jo",
        "at": "2026-10-08T09:30:00Z", "data": {"depot": name}});
    state.events.push(event.to_string());
    Ok(answer)
}

/// The rules of a shot's flow `name`, as `flow set` takes them: of one its
/// yardr made, or of one in the line of yardr or of another depot, also where
/// that depot follows it no more.
#[cfg(all(unix, debug_assertions))]
fn shot_rules(state: &State, name: &str) -> Option<Value> {
    if let Some(rules) = state.shot_flows.get(name) {
        return Some(rules.clone());
    }
    let of = |line: &Value| {
        let flows = line["result"]["flows"].as_array()?;
        let named = |flow: &&Value| flow["name"] == name && flow["source"] == "store";
        flows.iter().find(named).cloned()
    };
    let told = |(call, reply): (&(String, String, String), &Reply)| {
        (call.0 == "Line").then(|| of(&serde_json::from_str(&reply.body).ok()?))?
    };
    let gone = (state.shot_gone.iter()).find(|(line, _)| line.2 == name);
    let flow = (state.shot_line.as_ref().and_then(of))
        .or_else(|| state.answers_for.iter().find_map(told))
        .or_else(|| gone.and_then(|(_, rows)| rows.1.clone()))?;
    let stages = flow["stages"].as_array()?;
    let by_stage = |key: &str| -> Value {
        let told = stages.iter().filter(|stage| stage[key].is_array());
        let told = told.filter_map(|stage| Some((stage["stage"].as_str()?, stage[key].clone())));
        (told.map(|(stage, of)| (stage.to_string(), of)))
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    let terminal = stages.iter().filter(|stage| stage["terminal"] == true);
    Some(serde_json::json!({
        "stages": stages.iter().map(|stage| &stage["stage"]).collect::<Vec<_>>(),
        "transitions": by_stage("next"),
        "outcomes": by_stage("outcomes"),
        "terminal": terminal.map(|stage| &stage["stage"]).collect::<Vec<_>>(),
    }))
}

/// Points the beads of `depot` (its row of `Flows`) of the type `kind`, or its
/// own where that is empty, at the shot's flow `name`, or at none, there and
/// in what the yard answers to its `Line`.
#[cfg(all(unix, debug_assertions))]
fn shot_point(state: &mut State, depot: &mut Value, kind: &str, name: Option<&str>) {
    let rules = name.and_then(|name| shot_rules(state, name));
    let keys = |of: &Value| of["stages"].as_array().cloned().unwrap_or_default();
    let stages: Vec<Value> = rules.iter().flat_map(keys).collect();
    let row = |stages: Vec<Value>| {
        name.map(|name| {
            serde_json::json!({"name": name, "type": kind, "source": "store", "stages": stages})
        })
    };
    let named = depot["name"].as_str().unwrap_or_default().to_string();
    let at = |name: &str| (named.clone(), kind.to_string(), name.to_string());
    // A line that stood before stands again as it did, with its beads.
    let back = name.and_then(|name| state.shot_gone.remove(&at(name)));
    let typed = |flows: &Value| {
        let mut flows = flows.as_array().into_iter().flatten();
        (flows.find(|flow| flow["type"].as_str().unwrap_or_default() == kind)).cloned()
    };
    let went = typed(&depot["flows"]).filter(|_| name.is_none());
    if let Some((row, _)) = &back {
        shot_beads(depot, row, false);
        // Its rules are the ones of its own line again.
        state.shot_flows.remove(name.unwrap_or_default());
    }
    if let Some(row) = &went {
        shot_beads(depot, row, true);
    }
    let seat = |flows: &mut Value, row: Option<Value>| {
        let mut held = flows.as_array().cloned().unwrap_or_default();
        held.retain(|flow| flow["type"].as_str().unwrap_or_default() != kind);
        held.extend(row);
        held.sort_by_key(|flow| flow["type"].as_str().unwrap_or_default().to_string());
        *flows = Value::Array(held);
    };
    let board = stages.iter().map(|stage| {
        serde_json::json!({"stage": stage, "group": "", "human": false, "lamp": "none",
            "beads": []})
    });
    let board = match &back {
        Some((stood, _)) => Some(stood.clone()),
        None => row(board.collect()),
    };
    seat(&mut depot["flows"], board);
    let of = |key: &str, stage: &Value| {
        (rules.as_ref())
            .and_then(|rules| rules[key].get(stage.as_str()?).cloned())
            .unwrap_or_else(|| serde_json::json!([]))
    };
    let line = stages.iter().map(|stage| {
        let ends = (rules.as_ref())
            .and_then(|rules| rules["terminal"].as_array())
            .is_some_and(|terminal| terminal.contains(stage));
        serde_json::json!({"stage": stage, "next": of("transitions", stage), "outcomes": of("outcomes", stage),
            "terminal": ends, "open": 0, "other_routes": []})
    });
    let line = match back {
        Some((_, Some(stood))) => Some(stood),
        _ => row(line.collect()),
    };
    let reply = (state.answers_for)
        .entry(("Line".into(), "depot".into(), named.clone()))
        .or_insert_with(|| Reply {
            status: 200,
            body: serde_json::json!({"result": {"depot": depot["name"], "kind": depot["kind"],
                "crew": [], "flows": []}})
            .to_string(),
            chunk: None,
        });
    if let Ok(mut told) = serde_json::from_str::<Value>(&reply.body) {
        if let Some(row) = went {
            let flow = row["name"].as_str().unwrap_or_default();
            let rows = (row.clone(), typed(&told["result"]["flows"]));
            state.shot_gone.insert(at(flow), rows);
        }
        seat(&mut told["result"]["flows"], line);
        reply.body = told.to_string();
    }
}

/// The beads of `row`, a line of `depot` that goes or comes back, stand on the
/// depot's own line meanwhile, in the stages it has too.
#[cfg(all(unix, debug_assertions))]
fn shot_beads(depot: &mut Value, row: &Value, onto: bool) {
    let list = |of: &Value| of.as_array().cloned().unwrap_or_default();
    let own = (depot["flows"].as_array_mut().into_iter().flatten())
        .find(|flow| flow["type"].as_str().unwrap_or_default().is_empty());
    let Some(own) = own.filter(|_| row["type"].as_str().is_some_and(|kind| !kind.is_empty()))
    else {
        return;
    };
    for stage in own["stages"].as_array_mut().into_iter().flatten() {
        let moved = (list(&row["stages"]).into_iter())
            .filter(|of| of["stage"] == stage["stage"])
            .flat_map(|of| list(&of["beads"]))
            .collect::<Vec<_>>();
        let mut beads = list(&stage["beads"]);
        beads.retain(|bead| !moved.iter().any(|of| of["bead"] == bead["bead"]));
        if onto {
            beads.extend(moved);
        }
        stage["beads"] = beads.into();
    }
}

/// Keeps the flow `name` that is none of the shot's own lines, with `rules`,
/// for every depot that follows it too. None for one of the shot's own.
#[cfg(all(unix, debug_assertions))]
fn shot_flow_made(state: &mut State, name: &str, rules: &Value) -> Option<()> {
    let has = |line: &Value| {
        let mut flows = line["result"]["flows"].as_array().into_iter().flatten();
        flows.any(|flow| flow["name"] == name)
    };
    // One of its own that no depot follows any more is made anew.
    let key = ("Line".into(), "depot".into(), "yardr".into());
    let line = (state.answers_for.get(&key)).and_then(|of| serde_json::from_str(&of.body).ok());
    if state.shot_line.as_ref().is_some_and(has) && line.as_ref().is_some_and(has) {
        return None;
    }
    state.shot_flows.insert(name.to_string(), rules.clone());
    let mut told: Value = serde_json::from_str(&state.answers.get("Flows")?.body).ok()?;
    for depot in told["result"]["depots"].as_array_mut()? {
        let follow = (depot["flows"].as_array().into_iter().flatten())
            .filter(|flow| flow["name"] == name)
            .map(|flow| flow["type"].as_str().unwrap_or_default().to_string())
            .collect::<Vec<_>>();
        for kind in follow {
            shot_point(state, depot, &kind, Some(name));
        }
    }
    state.answers.get_mut("Flows")?.body = told.to_string();
    shot_flow_told(state, name)
}

/// The yard's word that the flow `name` was set.
fn shot_flow_told(state: &mut State, name: &str) -> Option<()> {
    let head = state.answers.get_mut("Head")?;
    let seq = serde_json::from_str::<Value>(&head.body).ok()?["result"].as_u64()? + 1;
    head.body = serde_json::json!({"result":seq}).to_string();
    state
        .events
        .push(serde_json::json!({"seq":seq,"kind":"flow_set","data":{"flow":name}}).to_string());
    Some(())
}

/// Only the shot's local yardr sends this. Publish the changed Line and
/// its event together, before the command returns to the window.
fn shot_flow_set(state: &mut State, name: &str, rules: &Value) -> Option<()> {
    #[cfg(all(unix, debug_assertions))]
    state.shot_removed.retain(|removed| removed != name);
    #[cfg(all(unix, debug_assertions))]
    if shot_flow_made(state, name, rules).is_some() {
        return Some(());
    }
    let rows = |key: &str| {
        state
            .answers
            .get(key)
            .and_then(|a| serde_json::from_str::<Value>(&a.body).ok())
            .and_then(|v| v["result"].as_array().cloned())
            .unwrap_or_default()
    };
    let routes = rows("Routes");
    let groups = rows("Groups");
    let original = state.shot_line.as_ref()?["result"]["flows"]
        .as_array()?
        .iter()
        .find(|f| f["name"] == name && f["source"] == "store")?
        .clone();
    let reply = state
        .answers_for
        .get_mut(&("Line".into(), "depot".into(), "yardr".into()))?;
    let mut line: Value = serde_json::from_str(&reply.body).ok()?;
    let flow = line["result"]["flows"]
        .as_array_mut()?
        .iter_mut()
        .find(|f| f["name"] == name)?;
    // What the flow holds now, which an earlier write may have changed,
    // and what it held when the shot began.
    let current = flow["stages"].as_array().cloned().unwrap_or_default();
    let keys = rules["stages"].as_array()?;
    let mut stages = Vec::new();
    for (at, key) in keys.iter().enumerate() {
        let named = |stages: &[Value]| stages.iter().find(|s| s["stage"] == *key).cloned();
        // A stage renamed stands where the old name stood, which the new
        // flow no longer has, with what it had: its route and its file.
        let renamed = || {
            let mut stage = current
                .get(at)
                .filter(|s| !keys.contains(&s["stage"]))?
                .clone();
            stage["stage"] = key.clone();
            Some(stage)
        };
        let mut stage = named(&current)
            .or_else(|| named(original["stages"].as_array()?))
            .or_else(renamed)
            .or_else(||{
                let route=routes.iter().find(|r|r["stage"]==*key && (r["depot"].is_null() || r["depot"]=="yardr"))?;
                let scope = if route["depot"].is_null() {"yard-wide"} else {"this depot's own"};
                let g=groups.iter().find(|g|g["name"]==route["group"])?;
                let chain=serde_json::json!({"name":g["name"],"runner":g["runner"],"members":g["members"].as_array().cloned().unwrap_or_default(),"kind":g["config"]["kind"].as_str().unwrap_or_default(),"model":g["config"]["model"].as_str().unwrap_or_default(),"cmd":g["config"]["cmd"].as_str().unwrap_or_default()});
                Some(serde_json::json!({"stage":key,"open":0,"other_routes":[],"route":{"id":route["id"],"scope":scope,"chain":[chain],"limit":1}}))
            })?;
        let key = key.as_str()?;
        stage["next"] = rules["transitions"]
            .get(key)
            .cloned()
            .unwrap_or_else(|| serde_json::json!([]));
        stage["outcomes"] = rules["outcomes"]
            .get(key)
            .cloned()
            .unwrap_or_else(|| serde_json::json!([]));
        stage["terminal"] = Value::Bool(rules["terminal"].as_array()?.contains(&stage["stage"]));
        stages.push(stage);
    }
    flow["stages"] = Value::Array(stages);
    reply.body = line.to_string();
    shot_flow_told(state, name)
}

/// What the yard answers to `PutGroupSettings` where a test scripted no
/// answer to it: the `Groups` answer it did script is the yard's groups, and
/// a save changes it, so that the next read shows the group as it now
/// stands. The yard's checks are the ones the window must meet: a change of
/// more than an effort alone or a limit alone is refused without `weighed`;
/// each key set or unset, and the limit, is held to the value read
/// (`expect`, where a key left out was not set), unless the group already
/// holds the one given; a limit given clears the one `provider off`
/// remembered. Nothing is written where any check fails. None where no
/// scripted `Groups` has the group, or the call is another: a yard from
/// before the call, which says there is no such method.
fn group_write(state: &mut State, method: &str, args: &Value) -> Option<Reply> {
    if method != "PutGroupSettings" {
        return None;
    }
    let reply = state.answers.get_mut("Groups")?;
    let mut groups: Value = serde_json::from_str(&reply.body).ok()?;
    let name = args["group"].as_str()?;
    let group = groups["result"]
        .as_array_mut()?
        .iter_mut()
        .find(|group| group["name"] == name)?;
    let refuse = |message: String| {
        Some(Reply {
            status: 200,
            body: serde_json::json!({"error": {"code": "error", "message": message}}).to_string(),
            chunk: None,
        })
    };
    // Each config key the call changes, with the value it gives (none for
    // a key unset).
    let mut keys: Vec<(String, Option<Value>)> = Vec::new();
    if let Some(set) = args["set"].as_object() {
        keys.extend(
            set.iter()
                .map(|(key, value)| (key.clone(), Some(value.clone()))),
        );
    }
    if let Some(unset) = args["unset"].as_array() {
        keys.extend(
            unset
                .iter()
                .filter_map(Value::as_str)
                .map(|key| (key.to_string(), None)),
        );
    }
    let limit = args["limit"].as_i64();
    let changed: Vec<&str> = (keys.iter().map(|(key, _)| key.as_str()))
        .chain(limit.map(|_| "limit"))
        .collect();
    let weighty = !matches!(changed.as_slice(), ["effort"] | ["limit"] | []);
    if weighty && args["weighed"] != serde_json::json!(true) {
        return refuse(NOT_WEIGHED.to_string());
    }
    for (key, given) in &keys {
        let now = group["config"].get(key.as_str()).cloned();
        let read = args["expect"].get(key.as_str()).cloned();
        if now != *given && now != read {
            let words = |value: &Option<Value>| match value {
                Some(value) => value.to_string(),
                None => "none".to_string(),
            };
            return refuse(format!(
                "group {name} has {key} {}, not {}: it changed since it was read. Nothing was written.",
                words(&now),
                words(&read)
            ));
        }
    }
    if let Some(limit) = limit {
        let read = &args["expect"]["limit"];
        let now = group["limit"].as_i64().unwrap_or(0);
        if now != limit && read.as_i64() != Some(now) {
            return refuse(format!(
                "group {name} has limit {now}, not {read}: it changed since it was read. Nothing was written."
            ));
        }
    }
    let was = group.clone();
    for (key, given) in keys {
        if !group["config"].is_object() {
            group["config"] = serde_json::json!({});
        }
        let config = group["config"].as_object_mut()?;
        match given {
            Some(value) => config.insert(key, value),
            None => config.remove(&key),
        };
    }
    if let Some(limit) = limit {
        group["limit"] = serde_json::json!(limit);
        if let Some(group) = group.as_object_mut() {
            group.remove("paused_limit");
        }
    }
    let is = group.clone();
    reply.body = groups.to_string();
    Some(Reply {
        status: 200,
        body: serde_json::json!({"result": {"was": was, "is": is}}).to_string(),
        chunk: None,
    })
}

/// A depot of [`Yard::routed`] with its lines, each its flow's name, its bead
/// type and its stages.
pub type RoutedDepot<'a> = (&'a str, &'a [(&'a str, &'a str, &'a [&'a str])]);

/// The routes in effect at a stage of a depot's line, as `Line` tells them:
/// the one a plain bead of the operator's takes, of the line's type or a task,
/// and every other, those for another type among them, by their first group. A
/// yard-wide route is in effect where no route of the depot's own takes the
/// same beads.
fn routes_at(
    routes: &[Value],
    depot: &str,
    flow_type: &str,
    stage: &str,
) -> (Option<Value>, Vec<Value>) {
    let word = |route: &Value, key: &str| route[key].as_str().unwrap_or_default().to_string();
    let beads = |route: &Value| {
        ["type", "label", "originator"]
            .map(|key| word(route, key))
            .into_iter()
            .chain([
                route["bead_priority"].to_string(),
                route["and_labels"].to_string(),
            ])
            .collect::<Vec<_>>()
    };
    let here: Vec<&Value> = (routes.iter())
        .filter(|route| route["stage"] == stage)
        .collect();
    let own: Vec<&Value> = (here.iter().copied())
        .filter(|route| route["depot"] == depot)
        .collect();
    let mut served: Vec<&Value> = (here.into_iter())
        .filter(|route| match route["depot"].as_str() {
            Some(of) => of == depot,
            None => !own.iter().any(|own| beads(own) == beads(route)),
        })
        .collect();
    let plain = match flow_type {
        "" => "task",
        of => of,
    };
    let first = served.iter().position(|route| {
        ["", plain].contains(&word(route, "type").as_str())
            && word(route, "label").is_empty()
            && route["bead_priority"].is_null()
            && ["", "any"].contains(&word(route, "originator").as_str())
    });
    let first = first.map(|at| served.remove(at).clone());
    let others = (served.into_iter())
        .map(|route| {
            serde_json::json!({
                "id": route["id"], "scope": scope(route), "filters": filters(route),
                "group": word(route, "group").replace("{depot}", depot),
            })
        })
        .collect();
    (first, others)
}

/// A route's scope and its filters as `Line` words them.
fn scope(route: &Value) -> &'static str {
    match route["depot"].is_null() {
        true => "yard-wide",
        false => "this depot's own",
    }
}

fn filters(route: &Value) -> Value {
    let labels: Vec<&Value> = (route["label"].as_str().map(|_| &route["label"]).into_iter())
        .chain(route["and_labels"].as_array().into_iter().flatten())
        .collect();
    serde_json::json!({
        "type": route["type"].as_str().unwrap_or_default(),
        "labels": labels,
        "priority": route["bead_priority"].as_i64().map_or(String::new(), |p| format!("P{p}")),
        "originator": route["originator"].as_str().unwrap_or_default(),
    })
}

/// A route whole, as `Line` tells the one a plain task takes.
fn line_route(route: &Value, depot: &str, groups: &Value) -> Value {
    let link = |name: &Value, when: &Value| {
        let name = name.as_str().unwrap_or_default().replace("{depot}", depot);
        let group = (groups.as_array().into_iter().flatten()).find(|group| group["name"] == name);
        let group = group.cloned().unwrap_or_default();
        serde_json::json!({
            "name": name, "when": when.as_str().unwrap_or_default(),
            "runner": group["runner"].as_str().unwrap_or_default(),
            "kind": group["config"]["kind"].as_str().unwrap_or_default(),
            "model": group["config"]["model"].as_str().unwrap_or_default(),
            "members": group["members"], "yard": group["config"]["peer"].as_str().unwrap_or_default(),
        })
    };
    let chain: Vec<Value> = std::iter::once(link(&route["group"], &route["when"]))
        .chain(
            (route["else"].as_array().into_iter().flatten())
                .map(|next| link(&next["name"], &next["when"])),
        )
        .collect();
    serde_json::json!({
        "id": route["id"], "scope": scope(route), "filters": filters(route), "chain": chain,
    })
}

/// What a session of the crew member `member` runs on, as the yard works it
/// out: its row of the scripted `Crew`, whose `runs` (the stand-in's own key)
/// holds what `Crew` does not tell a window (`args`, `fallback_model`,
/// `provider`, `logins`), and its kind's of the scripted `Providers`, whose
/// `burns` and whose presets' `args` are the stand-in's own too.
fn crew_runs(member: &Value, kinds: &Value) -> Value {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let kind = match text(&member["kind"]) {
        kind if kind.is_empty() => "claude".to_string(),
        kind => kind,
    };
    let known = (kinds.as_array().into_iter().flatten()).find(|row| row["kind"] == kind.as_str());
    let runs = &member["runs"];
    let args = match runs["args"].is_array() {
        true => runs["args"].clone(),
        false => serde_json::json!([]),
    };
    let preset = known
        .and_then(|known| known["presets"].as_array())
        .and_then(|presets| presets.iter().find(|preset| preset["args"] == args))
        .map(|preset| text(&preset["label"]));
    let provider = match text(&runs["provider"]) {
        word if word.is_empty() => known.map(|known| text(&known["burns"])).unwrap_or_default(),
        word => word,
    };
    let logins = match runs["logins"].is_array() {
        true => runs["logins"].clone(),
        false => serde_json::json!([{"user": "", "way": "program", "account": ""}]),
    };
    serde_json::json!({
        "kind": kind, "model": text(&member["model"]), "effort": text(&member["effort"]),
        "fallback_model": text(&runs["fallback_model"]), "args": args,
        "preset": preset.unwrap_or_default(), "provider": provider, "logins": logins,
    })
}

/// What the yard answers to `PutCrewSettings` where a test scripted no
/// answer to it: a call without `expect` is the plan, which answers what the
/// member runs on and what it would and writes nothing; one with it saves in
/// the scripted `Crew`, with a `switch` where a session runs. The yard's
/// checks are the ones the window must meet: a save of more than an effort
/// alone is refused without `weighed`; a change of kind takes the old kind's
/// settings away and names a preset where the new kind has any, and no other
/// change names one; a save is refused where a field of `expect` reads
/// otherwise now, and is answered where it stands already. None where no
/// scripted `Crew` has the member, the scripted `Providers` is one from
/// before the call (no `efforts`), or the call is another.
fn crew_write(state: &mut State, method: &str, args: &Value) -> Option<Reply> {
    if method != "PutCrewSettings" {
        return None;
    }
    let read: Value = serde_json::from_str(&state.answers.get("Providers")?.body).ok()?;
    let kinds = read["result"]["kinds"].clone();
    if !(kinds.as_array()?.iter()).any(|kind| kind["efforts"].is_array()) {
        return None;
    }
    let reply = state.answers.get_mut("Crew")?;
    let mut crew: Value = serde_json::from_str(&reply.body).ok()?;
    let name = args["crew"].as_str()?;
    let member = (crew["result"].as_array_mut()?.iter_mut()).find(|row| row["name"] == name)?;
    let answer = |body: Value| {
        Some(Reply {
            status: 200,
            body: body.to_string(),
            chunk: None,
        })
    };
    let refuse = |message: String| {
        answer(serde_json::json!({"error": {"code": "error", "message": message}}))
    };
    let expect = &args["expect"];
    let saves = expect.is_object();
    let set = args["set"].as_object().cloned().unwrap_or_default();
    let unset: Vec<&str> = (args["unset"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    let mut keys = set.keys().map(String::as_str).chain(unset.iter().copied());
    if saves && !keys.all(|key| key == "effort") && args["weighed"] != serde_json::json!(true) {
        return refuse(NOT_WEIGHED.to_string());
    }
    let was = crew_runs(member, &kinds);
    if saves && was == expect["is"] && was != expect["was"] {
        let switch = member["switch"].clone();
        return answer(serde_json::json!({"result": {"was": was, "is": was, "switch": switch}}));
    }
    let mut now = member.clone();
    let moves = set.get("kind").is_some_and(|kind| *kind != was["kind"]);
    let presets = |kind: &Value| {
        (kinds.as_array().into_iter().flatten())
            .find(|row| row["kind"] == *kind)
            .and_then(|row| row["presets"].as_array().cloned())
            .unwrap_or_default()
    };
    if moves {
        let mut args_now = serde_json::json!([]);
        let offered = presets(&set["kind"]);
        if !offered.is_empty() {
            let picked = offered.iter().find(|row| row["label"] == args["preset"]);
            let Some(picked) = picked else {
                return refuse(format!(
                    "crew member {name}: a change to {} names the permission preset its sessions start with",
                    set["kind"]
                ));
            };
            args_now = picked["args"].clone();
        }
        for key in ["model", "effort"] {
            now[key] = serde_json::json!("");
        }
        let users: Vec<Value> = (was["logins"].as_array().into_iter().flatten())
            .map(
                |login| serde_json::json!({"user": login["user"], "way": "program", "account": ""}),
            )
            .collect();
        now["runs"] = serde_json::json!({"args": args_now, "logins": users});
    } else if !args["preset"].is_null() {
        return refuse(format!(
            "crew member {name}: a preset goes with a change of kind"
        ));
    }
    for (key, value) in &set {
        match key.as_str() {
            "provider" => now["runs"]["provider"] = value.clone(),
            key => now[key] = value.clone(),
        }
    }
    for key in unset {
        match key {
            "provider" => now["runs"]["provider"] = serde_json::json!(""),
            key => now[key] = serde_json::json!(""),
        }
    }
    let is = crew_runs(&now, &kinds);
    if !saves {
        return answer(serde_json::json!({"result": {"was": was, "is": is, "switch": null}}));
    }
    for (half, reads) in [("was", &was), ("is", &is)] {
        for (field, value) in reads.as_object()? {
            if *value != expect[half][field] {
                return refuse(format!(
                    "crew member {name}: {half}.{field} is {value}, not the {} it was confirmed as: it changed since it was read, so read the change again and confirm that",
                    expect[half][field]
                ));
            }
        }
    }
    let switch = match now["state"] == "running" {
        true => serde_json::json!({"at": "2026-10-08T09:30:00Z", "by": args["actor"]}),
        false => Value::Null,
    };
    now["switch"] = switch.clone();
    *member = now;
    reply.body = crew.to_string();
    answer(serde_json::json!({"result": {"was": was, "is": is, "switch": switch}}))
}

/// What the yard answers to `PutRoute` where a test scripted no answer to
/// it: the `Routes` answer it did script is the yard's routes, and each op
/// changes it, so that the next read shows the route as it now stands. The
/// yard's checks are the ones the window must meet: every op is refused
/// without `weighed`; a `set` and an `rm` without `expect`, or with one
/// whose chain (group, condition, the groups after it, note) is not the
/// route's, are refused naming both; an `add` of a route that takes the
/// same beads as one that stands (its stage and filters) is refused naming
/// that one; an `add` of a depot route, or a `set` or `rm` of one, is
/// refused. A `set` changes the chain alone, a part of `edit` left out
/// staying; an `add` stands after the last route of its stage with the id
/// `r-put-<n>`, `n` counting the
/// routes. The answer is the route as it was and as it is, an empty route
/// for an `add`'s `was` and an `rm`'s `is`. None where no `Routes` was
/// scripted, or the call is another.
fn route_write(state: &mut State, method: &str, args: &Value) -> Option<Reply> {
    if method != "PutRoute" {
        return None;
    }
    let reply = state.answers.get_mut("Routes")?;
    let mut routes: Value = serde_json::from_str(&reply.body).ok()?;
    let rows = routes["result"].as_array_mut()?;
    let answer = |body: Value| {
        Some(Reply {
            status: 200,
            body: body.to_string(),
            chunk: None,
        })
    };
    let refuse = |message: String| {
        answer(serde_json::json!({"error": {"code": "error", "message": message}}))
    };
    if args["weighed"] != serde_json::json!(true) {
        return refuse(NOT_WEIGHED.to_string());
    }
    let empty = serde_json::json!({"id": "", "stage": "", "group": ""});
    // A route's chain as `expect` names it: each part, absent where empty.
    let chain = |route: &Value| {
        let mut chain = serde_json::json!({"group": route["group"]});
        for key in ["when", "note"] {
            if route[key].as_str().is_some_and(|value| !value.is_empty()) {
                chain[key] = route[key].clone();
            }
        }
        if route["else"]
            .as_array()
            .is_some_and(|links| !links.is_empty())
        {
            chain["else"] = route["else"].clone();
        }
        chain
    };
    // What a route takes: its stage and its filters.
    let takes = |route: &Value| {
        [
            "stage",
            "type",
            "label",
            "and_labels",
            "bead_priority",
            "originator",
            "depot",
        ]
        .map(|key| route[key].clone())
    };
    let op = args["op"].as_str().unwrap_or("");
    if op == "add" {
        let route = &args["route"];
        if route["depot"]
            .as_str()
            .is_some_and(|depot| !depot.is_empty())
        {
            return refuse("a depot's own route is set in its Line window".to_string());
        }
        if let Some(standing) = rows.iter().find(|row| takes(row) == takes(route)) {
            return refuse(format!(
                "route {} already takes these beads. Nothing was written.",
                standing["id"].as_str().unwrap_or("")
            ));
        }
        let mut is = route.clone();
        is["id"] = serde_json::json!(format!("r-put-{}", rows.len() + 1));
        let after = rows
            .iter()
            .rposition(|row| row["stage"] == route["stage"])
            .map_or(rows.len(), |at| at + 1);
        rows.insert(after, is.clone());
        reply.body = routes.to_string();
        return answer(serde_json::json!({"result": {"was": empty, "is": is}}));
    }
    let id = args["id"].as_str().unwrap_or("");
    let Some(at) = rows.iter().position(|row| row["id"] == id) else {
        return refuse(format!("no route {id}"));
    };
    if rows[at]["depot"]
        .as_str()
        .is_some_and(|depot| !depot.is_empty())
    {
        return refuse("a depot's own route is set in its Line window".to_string());
    }
    if args["expect"].is_null() {
        return refuse(format!("route {id}: the call says no route it was read as"));
    }
    let now = chain(&rows[at]);
    let read = chain(&args["expect"]);
    if now != read {
        return refuse(format!(
            "route {id} is {now}, not {read}: it changed since it was read. Nothing was written."
        ));
    }
    let was = rows[at].clone();
    let is = match op {
        "rm" => {
            rows.remove(at);
            empty
        }
        "set" => {
            let route = &mut rows[at];
            let edit = &args["edit"];
            if let Some(group) = edit.get("group") {
                route["group"] = group["name"].clone();
                match group["when"].as_str().filter(|when| !when.is_empty()) {
                    Some(when) => route["when"] = serde_json::json!(when),
                    None => {
                        route.as_object_mut()?.remove("when");
                    }
                }
            }
            if let Some(links) = edit.get("else") {
                route["else"] = links.clone();
            }
            if let Some(note) = edit.get("note") {
                route["note"] = note.clone();
            }
            // What the yard says each link would do now is its own to
            // judge again: a changed chain has none until it is read.
            if was != *route {
                route.as_object_mut()?.remove("now");
            }
            route.clone()
        }
        _ => return refuse(format!("no op {op}")),
    };
    reply.body = routes.to_string();
    answer(serde_json::json!({"result": {"was": was, "is": is}}))
}

/// The digest the yard holds a stage file under: its text's sha256, in
/// 64 lowercase hex digits. What a test names a file by in the line it
/// scripts, and what `PutStageFile` answers for the text it wrote.
pub fn digest(text: &str) -> String {
    crate::fetch::sha256(text.as_bytes())
}

/// The line the yard refuses `LoginCode` with where it has no code to give
/// (docs/api.md): the card shows it in the code's place.
pub const CODE_GONE: &str = "This code is gone: the login it was for has ended.";

/// The base of a depot's repository: each commit with the flow and stage
/// files it holds, the newest last.
#[derive(Default)]
struct Repository {
    commits: Vec<(String, HashMap<String, String>)>,
}

/// What the yard answers to `DepotFile` where a test scripted no answer to
/// it and gave the depot a repository: a read of the file at the newest
/// commit, or a commit of the text over it. The checks are the ones the
/// window must meet: `weighed`, a whole commit it was read at, a file that
/// did not change since, a text that is not the one there. A save shows in
/// the scripted lines, as the yard's next read of them would: the stage file
/// at that path and the commit its flow is read at.
fn depot_file(state: &mut State, args: &Value) -> Option<Reply> {
    let repository = state.repositories.get_mut(args["depot"].as_str()?)?;
    let path = args["path"].as_str()?;
    let (tip, files) = repository.commits.last()?;
    let standing = files.get(path).cloned();
    let reply = |body: Value| Reply {
        status: 200,
        body: body.to_string(),
        chunk: None,
    };
    let refusal = |why: String| {
        Some(reply(
            serde_json::json!({"error": {"code": "error", "message": why}}),
        ))
    };
    let Some(text) = args["text"].as_str() else {
        return Some(reply(serde_json::json!({"result": {
            "path": path, "text": standing.as_deref().unwrap_or_default(),
            "found": standing.is_some(), "commit": tip,
        }})));
    };
    if args["weighed"] != true {
        return refusal(NOT_WEIGHED.into());
    }
    let read_at = args["read_at"].as_str().unwrap_or_default();
    let Some((_, then)) = repository.commits.iter().find(|(at, _)| at == read_at) else {
        return refusal(format!("read_at {read_at:?} is no commit of the base"));
    };
    if then.get(path) != standing.as_ref() {
        return refusal(format!(
            "{path} changed since it was read. Nothing was written."
        ));
    }
    if standing.as_deref() == Some(text) {
        return refusal(format!("{path} already reads so. Nothing was written."));
    }
    let mut files = files.clone();
    files.insert(path.into(), text.into());
    let commit = digest(&format!("{tip}{path}{text}"))[..40].to_string();
    repository.commits.push((commit.clone(), files));
    let replies = state
        .answers_for
        .iter_mut()
        .filter(|((method, ..), _)| method == "Line")
        .map(|(_, reply)| reply)
        .chain(state.answers.get_mut("Line"));
    for reply in replies {
        let Ok(mut line) = serde_json::from_str::<Value>(&reply.body) else {
            continue;
        };
        if line["result"]["depot"] != args["depot"] {
            continue;
        }
        for flow in line["result"]["flows"].as_array_mut().into_iter().flatten() {
            if !flow["source"]
                .as_str()
                .is_some_and(|s| s.starts_with("repo@"))
            {
                continue;
            }
            flow["source"] = format!("repo@{}", &commit[..7]).into();
            let name = flow["name"].as_str().unwrap_or_default().to_string();
            for stage in flow["stages"].as_array_mut().into_iter().flatten() {
                let stage_name = stage["stage"].as_str().unwrap_or_default();
                if path == format!(".yardr/flows/{name}/{stage_name}.md") {
                    stage["stage_file"] =
                        serde_json::json!({"path": path, "text": text, "digest": digest(text)});
                }
            }
        }
        reply.body = line.to_string();
    }
    Some(reply(serde_json::json!({"result": {
        "path": path, "commit": commit, "base": "main", "pushed_to": "origin", "behind": false,
    }})))
}

/// The refusal the yard says to a call that is weighty and was not made
/// by a person who passed the gate.
const NOT_WEIGHED: &str =
    "this change is weighty: the call says it was weighed, and this one did not";

/// What the yard answers to `PutStageFile`, `PutDepotFlow` ([`flow_write`]) and `PutPrompt`
/// where a test scripted no answer to them: the answers to `Line` it did
/// script are the yard's flows, stage files and prompts, and the write
/// changes those, so that the next read of the line shows what was written,
/// as a yard's does. None where the call is none
/// of these, or no scripted line has what it names: a yard from before the
/// calls, which says there is no such method. The yard's checks are the ones
/// the window must meet — `weighed`, the digest of the file or prompt as it
/// was read, a store flow and not a repository's, a prompt a card can carry
/// — and its warning is its own rule for the `## Ask` heading, nothing of
/// the yard's real grammar.
fn line_write(state: &mut State, method: &str, args: &Value) -> Option<Reply> {
    let mut lines: Vec<(&mut Reply, Value)> = state
        .answers_for
        .iter_mut()
        .filter(|((method, ..), _)| method == "Line")
        .map(|(_, reply)| reply)
        .chain(state.answers.get_mut("Line"))
        .filter_map(|reply| {
            let line = serde_json::from_str(&reply.body).ok()?;
            Some((reply, line))
        })
        .collect();
    let refusal = |why: &str| Reply {
        status: 200,
        body: serde_json::json!({"error": {"code": "error", "message": why}}).to_string(),
        chunk: None,
    };
    let answer = |result: Value| Reply {
        status: 200,
        body: serde_json::json!({"result": result}).to_string(),
        chunk: None,
    };
    match method {
        "PutStageFile" => {
            let (flow, stage) = (args["flow"].as_str()?, args["stage"].as_str()?);
            let at = lines
                .iter_mut()
                .position(|(_, line)| stage_in(line, flow, stage).is_some())?;
            if args["weighed"] != true {
                return Some(refusal(NOT_WEIGHED));
            }
            let (source, standing) = {
                let (source, stage) = stage_in(&mut lines[at].1, flow, stage)?;
                (source, stage["stage_file"].clone())
            };
            if source.starts_with("repo") {
                return Some(refusal(&format!(
                    "flow {flow} is a repository flow: its stage files are saved in the repository"
                )));
            }
            let text = args["text"].as_str().unwrap_or_default();
            let now = standing["text"].as_str().map(|text| {
                match standing["digest"]
                    .as_str()
                    .filter(|digest| !digest.is_empty())
                {
                    Some(digest) => digest.to_string(),
                    None => digest(text),
                }
            });
            // The digest the call names: none where no file stands, empty
            // for the file that stands, whatever it is.
            let over = args["expect_digest"].as_str().unwrap_or_default();
            let moved = match (over, &now) {
                ("", _) => false,
                ("none", now) => now.is_some(),
                (over, now) => now.as_deref() != Some(over),
            };
            if moved {
                let short = |digest: &str| digest.get(..12).unwrap_or(digest).to_string();
                return Some(refusal(&format!(
                    "stage file {flow}/{stage} changed since it was read: it is now {}, not {}. Nothing was written.",
                    now.as_deref().map_or("none".to_string(), short),
                    short(over)
                )));
            }
            let path = standing["path"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("/home/jo/.yardr/flows/{flow}/{stage}.md"));
            let mut file = serde_json::json!({"path": path, "text": text, "digest": digest(text)});
            if let (Some(prior), Some(prior_digest)) = (standing["text"].as_str(), &now) {
                file["prior_text"] = prior.into();
                file["prior_digest"] = prior_digest.as_str().into();
            }
            if let Some(why) = ask_warning(text) {
                file["warning"] = format!("{path}: {why}").into();
            }
            for (reply, line) in &mut lines {
                if let Some((source, stage)) = stage_in(line, flow, stage)
                    && !source.starts_with("repo")
                {
                    stage["stage_file"] = file.clone();
                    if let Some(flows) = line["result"]["flows"].as_array_mut() {
                        for read in flows
                            .iter_mut()
                            .filter(|f| f["name"] == flow && f["repository_stages"].is_array())
                        {
                            let original = read["repository_stages"].as_array().unwrap().clone();
                            let stages = read["stages"].as_array_mut().unwrap();
                            for item in stages.iter_mut() {
                                let before = original
                                    .iter()
                                    .find(|s| s["stage"] == item["stage"])
                                    .and_then(|s| s["stage_file"]["text"].as_str());
                                item["differs_from_repo"] =
                                    (before != item["stage_file"]["text"].as_str()).into();
                            }
                            read["differs_from_repo"] =
                                stages.iter().any(|s| s["differs_from_repo"] == true).into();
                        }
                    }
                    reply.body = line.to_string();
                }
            }
            Some(answer(file))
        }
        "PutDepotFlow" => {
            // The one line of the depot, whichever scripted answers hold it:
            // a save changes them all alike.
            let mut after = None;
            for (reply, line) in &mut lines {
                // One whose flows have no digest is from before the call.
                let flows = line["result"]["flows"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                if line["result"]["depot"] != args["depot"]
                    || flows.iter().all(|flow| flow["digest"].as_str().is_none())
                {
                    continue;
                }
                match flow_write(&mut line["result"], args) {
                    Err(why) => return Some(refusal(&why)),
                    Ok(flow) => after = Some(flow),
                }
                reply.body = line.to_string();
            }
            after.map(answer)
        }
        "PutPrompt" => {
            let (kind, name) = match (args["group"].as_str(), args["crew"].as_str()) {
                (Some(group), None) => ("group", group),
                (None, Some(crew)) => ("crew", crew),
                _ => return None,
            };
            // A group's prompt is read for a depot, a crew member's for none.
            let depot = args["depot"].as_str().filter(|_| kind == "group");
            let at = lines.iter_mut().position(|(_, line)| {
                depot.is_none_or(|depot| line["result"]["depot"] == depot)
                    && !prompts_in(line, kind, name).is_empty()
            })?;
            if args["weighed"] != true {
                return Some(refusal(NOT_WEIGHED));
            }
            let standing = prompts_in(&mut lines[at].1, kind, name)[0].clone();
            let subject = format!("{} {name}", kind.replace("crew", "crew member"));
            if standing["carriable"] != true {
                return Some(refusal(&format!(
                    "{subject}: its prompt {} is not saved from a device: {}",
                    standing["path"].as_str().unwrap_or_default(),
                    standing["why"].as_str().unwrap_or_default()
                )));
            }
            let text = args["text"].as_str().unwrap_or_default();
            let stands = standing["text"].as_str().unwrap_or_default();
            let now = match standing["digest"]
                .as_str()
                .filter(|digest| !digest.is_empty())
            {
                Some(digest) => digest.to_string(),
                None => digest(stands),
            };
            // The digest the call names, as the yard holds it: a prompt that
            // moved is refused unless it already reads as the text sent.
            let over = args["expect_digest"].as_str().unwrap_or_default();
            if now != over && stands != text {
                return Some(refusal(&format!(
                    "{subject}: its prompt {} holds sha256 {now}, not the {over} it was read as: it changed since it was read",
                    standing["found"].as_str().unwrap_or_default()
                )));
            }
            // A relative group role found in the yard's home is written in
            // place: its config path and the file the Line reads stay put,
            // while the old text is kept in a digest-named file. Every other
            // carriable prompt is pointed at a new digest-named file.
            let in_place = kind == "group"
                && standing["source"] == "home"
                && standing["path"]
                    .as_str()
                    .is_some_and(|path| !path.starts_with('/'));
            let path = match in_place {
                true => standing["path"].clone(),
                false => format!("/home/jo/.yardr/roles/{name}.{}.md", digest(text)).into(),
            };
            let found = match in_place {
                true => standing["found"].clone(),
                false => path.clone(),
            };
            let source = match in_place {
                true => standing["source"].clone(),
                false => "file".into(),
            };
            let prompt = serde_json::json!({
                "path": path, "source": source, "found": found, "text": text,
                "digest": digest(text), "carriable": true,
            });
            // Every reading of the prompt moves to the new file, as the yard's
            // next read of the line would say it.
            for (reply, line) in &mut lines {
                let mut changed = false;
                for read in prompts_in(line, kind, name) {
                    if read["source"] == standing["source"] && read["found"] == standing["found"] {
                        *read = prompt.clone();
                        changed = true;
                    }
                }
                if changed {
                    reply.body = line.to_string();
                }
            }
            let mut saved = prompt;
            if stands != text {
                saved["prior_path"] = match in_place {
                    true => format!("/home/jo/.yardr/roles/{name}.{now}.md").into(),
                    false => standing["found"].clone(),
                };
                saved["prior_digest"] = now.into();
            }
            Some(answer(saved))
        }
        _ => None,
    }
}

/// The stage `stage` of the flow `flow` in a scripted answer to `Line`,
/// with the source its flow is read from.
fn stage_in<'a>(line: &'a mut Value, flow: &str, stage: &str) -> Option<(String, &'a mut Value)> {
    let flow = line["result"]["flows"]
        .as_array_mut()?
        .iter_mut()
        .find(|read| read["name"] == flow)?;
    let source = flow["source"].as_str().unwrap_or_default().to_string();
    let stage = flow["stages"]
        .as_array_mut()?
        .iter_mut()
        .find(|read| read["stage"] == stage)?;
    Some((source, stage))
}

/// Saves `args` in `line`, a depot's scripted `Line`, and answers the flow as
/// it now stands. The checks are the ones the window must meet: `weighed`,
/// the digest the flow was read at, each text's own digest and something in
/// it, a stage the flow has, and a type with no flow of its own whose texts
/// come with none. A first save on a flow that is not the store's takes every
/// flow of the depot into it, each under the depot's own name, and moves
/// their digests, as a pointer of the depot does. The flow's stages take
/// what the call says of them and keep who serves them.
fn flow_write(line: &mut Value, args: &Value) -> Result<Value, String> {
    if args["weighed"] != true {
        return Err(NOT_WEIGHED.into());
    }
    let depot = args["depot"].as_str().unwrap_or_default().to_string();
    let kind = args["type"].as_str().unwrap_or_default().to_string();
    let place = match kind.as_str() {
        "" => depot.clone(),
        kind => format!("{kind} beads in {depot}"),
    };
    let flows = line["flows"].as_array_mut().ok_or("no flows")?;
    let typed = |flow: &Value, kind: &str| flow["type"].as_str().unwrap_or_default() == kind;
    let own = flows.iter().position(|flow| typed(flow, &kind));
    let from = own
        .or_else(|| flows.iter().position(|flow| typed(flow, "")))
        .ok_or("no flow governs it")?;
    let digest_of = |of: &Value| of.as_str().unwrap_or_default().to_string();
    if digest_of(&args["read"]) != digest_of(&flows[from]["digest"]) {
        return Err(format!(
            "the flow of {place} is not as it was read: the flow changed since, so nothing is saved: read the Line again"
        ));
    }
    let given = &args["flow"];
    if given.is_null() && args["files"].is_null() {
        return go_back(flows, &depot, &kind);
    }
    if given.is_null() && own.is_none() {
        return Err(format!(
            "{place} has no flow of its own for these stage texts: save them with one"
        ));
    }
    let mut flow = flows[from].clone();
    if own.is_none() {
        flow["type"] = kind.as_str().into();
        flow["governs"] = serde_json::json!([{"depot": depot, "type": kind}]);
        for stage in flow["stages"].as_array_mut().into_iter().flatten() {
            stage["stage_file"] = Value::Null;
            stage["open"] = 0.into();
        }
    }
    if !given.is_null() {
        let had = flow["stages"].as_array().cloned().unwrap_or_default();
        let named = |stage: &str| had.iter().find(|had| had["stage"] == stage).cloned();
        flow["stages"] = given["stages"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|name| {
                let name = name.as_str().unwrap_or_default();
                let mut stage = named(name)
                    .unwrap_or_else(|| serde_json::json!({"stage": name, "other_routes": []}));
                let list = |of: &Value| match of[name].is_array() {
                    true => of[name].clone(),
                    false => serde_json::json!([]),
                };
                stage["next"] = list(&given["transitions"]);
                stage["outcomes"] = list(&given["outcomes"]);
                stage["terminal"] = given["terminal"]
                    .as_array()
                    .is_some_and(|ends| ends.iter().any(|end| end == name))
                    .into();
                // A number of the depot's own gives way where the save
                // changes the flow's.
                for (key, of) in [("depot_max", "max"), ("depot_pace", "pace")] {
                    if stage["role"][of] != given["roles"][name][of] {
                        stage[key] = Value::Null;
                    }
                }
                stage["role"] = given["roles"][name].clone();
                stage
            })
            .collect();
    }
    for file in args["files"].as_array().into_iter().flatten() {
        let (name, text) = (
            file["stage"].as_str().unwrap_or_default(),
            file["text"].as_str().unwrap_or_default(),
        );
        let stage = flow["stages"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .find(|stage| stage["stage"] == name)
            .ok_or_else(|| format!("the flow of {place} has no stage {name}"))?;
        if text.trim().is_empty() {
            return Err(format!("the text of stage {name} has nothing in it"));
        }
        let standing = stage["stage_file"].clone();
        let now = standing["text"].as_str().map(|text| {
            match standing["digest"].as_str().unwrap_or_default() {
                "" => digest(text),
                digest => digest.to_string(),
            }
        });
        if let Some(read) = file["read"].as_str()
            && now.as_deref().unwrap_or("none") != read
        {
            return Err(format!(
                "the text of stage {name} is not as it was read, so nothing is saved: read the Line again"
            ));
        }
        let path = standing["path"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("/home/jo/.yardr/flows/{depot}/{name}.md"));
        let mut saved = serde_json::json!({"path": path, "text": text, "digest": digest(text)});
        if let (Some(prior), Some(now)) = (standing["text"].as_str(), now) {
            saved["prior_text"] = prior.into();
            saved["prior_digest"] = now.into();
        }
        if let Some(why) = ask_warning(text) {
            saved["warning"] = format!("{path}: {why}").into();
        }
        stage["stage_file"] = saved;
    }
    let store = |flow: &mut Value| {
        let kind = flow["type"].as_str().unwrap_or("");
        flow["name"] = match kind {
            "" => format!("{depot}.default"),
            kind => format!("{depot}.{kind}"),
        }
        .into();
        flow["source"] = "store".into();
    };
    let first = flow["source"] != "store" || own.is_none();
    if first {
        store(&mut flow);
    }
    let at = own.unwrap_or(flows.len());
    match own {
        Some(at) => flows[at] = flow,
        None => flows.push(flow),
    }
    if first {
        flows
            .iter_mut()
            .filter(|flow| flow["source"] != "store")
            .for_each(store);
        let moved = digest(&flows[at].to_string());
        for flow in flows.iter_mut() {
            flow["digest"] = digest(&format!("{moved}{}", flow["name"])).into();
        }
    }
    let now = digest(&flows[at].to_string());
    flows[at]["digest"] = now.into();
    Ok(flows[at].clone())
}

/// Goes back in `flows`, a depot's scripted ones: with no `kind` every flow
/// that stands in front of a file follows that file again, under its name in
/// the repository, and with one the flow of that type goes, whose beads follow
/// the depot's own, which is the answer. A test scripts what the yard refuses.
fn go_back(flows: &mut Vec<Value>, depot: &str, kind: &str) -> Result<Value, String> {
    if kind.is_empty() {
        let mut went = false;
        for flow in flows.iter_mut().filter(|flow| flow["shadows"].is_object()) {
            let shadow = flow["shadows"].take();
            let file = shadow["file"].as_str().unwrap_or_default();
            let name = file.trim_start_matches(".yardr/flows/");
            flow["name"] = name.trim_end_matches(".flow").into();
            flow["source"] = shadow["source"].clone();
            flow["differs_from_repo"] = false.into();
            went = true;
        }
        if !went {
            return Err(format!(
                "no flow of the yard stands in front of a file of depot {depot}'s repository, so there is nothing to go back to"
            ));
        }
    } else {
        flows.retain(|flow| flow["type"] != kind);
    }
    let own = flows.iter().find(|flow| flow["type"] == "");
    Ok(own.cloned().unwrap_or_default())
}

/// Every prompt in a scripted answer to `Line` that is `name`'s: a group's,
/// which every stage in every flow that names the group in its chain reads
/// as one, or a crew member's.
fn prompts_in<'a>(line: &'a mut Value, kind: &str, name: &str) -> Vec<&'a mut Value> {
    let result = &mut line["result"];
    let mut found = Vec::new();
    match kind {
        "crew" => {
            for member in result["crew"].as_array_mut().into_iter().flatten() {
                if member["name"] == name && member["prompt"].is_object() {
                    found.push(&mut member["prompt"]);
                }
            }
        }
        _ => {
            for flow in result["flows"].as_array_mut().into_iter().flatten() {
                for stage in flow["stages"].as_array_mut().into_iter().flatten() {
                    let chain = stage["route"]["chain"].as_array_mut();
                    for group in chain.into_iter().flatten() {
                        if group["name"] == name && group["prompt"].is_object() {
                            found.push(&mut group["prompt"]);
                        }
                    }
                }
            }
        }
    }
    found
}

/// What the stand-in yard finds wrong with a stage file's `## Ask`: the
/// heading with nothing under it before the next one.
fn ask_warning(text: &str) -> Option<&'static str> {
    let mut lines = text.lines();
    lines.find(|line| line.trim_end() == "## Ask")?;
    let filled = lines
        .take_while(|line| !line.starts_with("## "))
        .any(|line| !line.trim().is_empty());
    (!filled).then_some("the ## Ask section is empty")
}

/// The answer to `Conversation` from a conversation the yard holds, none
/// when it holds none with that party.
fn conversation(state: &State, args: &Value) -> Option<Reply> {
    let reply = |body: String| Reply {
        status: 200,
        body,
        chunk: None,
    };
    let paged = ["limit", "before"]
        .into_iter()
        .find(|name| !args[*name].is_null());
    if let Some(name) = paged.filter(|_| state.old) {
        return Some(reply(
            serde_json::json!({"error": {"code": "error", "message": format!(
                "argument \"{name}\": Conversation has none of that name (it takes a, b, after)"
            )}})
            .to_string(),
        ));
    }
    let letters = state.conversations.get(args["b"].as_str()?)?;
    let number = |name: &str| args[name].as_u64().unwrap_or(0);
    let (after, limit, before) = (number("after"), number("limit"), number("before"));
    let left: Vec<&Value> = letters
        .iter()
        .filter(|l| {
            let seq = l["seq"].as_u64().unwrap_or(0);
            seq > after && (before == 0 || seq < before)
        })
        .collect();
    let cut = match limit as usize {
        0 => 0,
        limit => left.len().saturating_sub(limit),
    };
    let mut body = serde_json::json!({ "result": left[cut..] });
    if cut > 0 {
        body["more"] = Value::Bool(true);
    }
    Some(reply(body.to_string()))
}

/// How often a stream that has nothing to send looks whether its client is
/// still there.
const LOOK: Duration = Duration::from_millis(50);

/// The stream: the events with a seq after `after`, then every one as the
/// test emits it, until the yard stops or the client hangs up. A real yard
/// sees the hang-up and ends the stream, and a client that stops its own
/// stream by shutting its end down could rely on that: where shutting down
/// wakes no reader blocked on the same socket (Windows) it is the yard's
/// closing that does. A client may not rely on it, so a test of stopping
/// has [`Yard::hold_streams`] keep the stream open.
fn stream(
    mut conn: Wire,
    shared: &Shared,
    after: u64,
    device: Option<String>,
) -> std::io::Result<()> {
    write!(
        conn,
        "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n"
    )?;
    conn.flush()?;
    let mut state = shared.state.lock().unwrap();
    let opened = state.streams.len();
    state.streams.push(after);
    let mut sent = 0;
    let mut last = last_event(&state, after);
    loop {
        while sent < state.events.len() {
            let event = &state.events[sent];
            sent += 1;
            let seq = serde_json::from_str::<Value>(event)
                .ok()
                .and_then(|e| e["seq"].as_u64())
                .unwrap_or(0);
            if seq > after && opened >= state.muted {
                let line = format!("{event}\n");
                write!(conn, "{:x}\r\n{line}\r\n", line.len())?;
                conn.flush()?;
                state.events_sent += 1;
            }
        }
        if let Some(event) = last.take() {
            let line = format!("{event}\n");
            write!(conn, "{:x}\r\n{line}\r\n", line.len())?;
            conn.flush()?;
        }
        // Cut off, as a server that is killed cuts it: no last chunk. So is
        // the stream of a device that was removed.
        let removed = device.as_ref().is_some_and(|d| !state.devices.contains(d));
        if state.stopped || removed || opened < state.ended {
            return Ok(());
        }
        state = shared.changed.wait_timeout(state, LOOK).unwrap().0;
        if !state.held && conn.hung_up() {
            return Ok(());
        }
    }
}

/// The event at the yard's head, for a stream opened before it: a yard has
/// one of each seq up to its head, where a test scripts a head alone. None
/// where the events scripted reach it, and on a yard whose streams bring
/// nothing.
fn last_event(state: &State, after: u64) -> Option<String> {
    let head = serde_json::from_str::<Value>(&state.answers.get("Head")?.body).ok()?;
    let head = head["result"].as_u64().filter(|head| *head > after)?;
    let reached = (state.events.iter())
        .filter_map(|event| serde_json::from_str::<Value>(event).ok()?["seq"].as_u64())
        .any(|seq| seq >= head);
    let muted = state.muted > 0 || state.ended > 0;
    (!reached && !muted).then(|| serde_json::json!({"seq": head, "kind": "told"}).to_string())
}

/// The session token a stand-in edge lets in, in the tests and the
/// screenshots.
#[cfg(any(test, debug_assertions))]
pub const SESSION: &str = "kratos-dev-session";

/// The Kratos account the stand-in edge signs in, and its password: what
/// the hosted tests sign in with, and the signed-out shot's account.
#[cfg(any(test, debug_assertions))]
pub const KRATOS_EMAIL: &str = "jo@example.net";
#[cfg(any(test, debug_assertions))]
pub const KRATOS_PASSWORD: &str = "sign-me-in-1";
/// The handle Kratos answers the account has.
#[cfg(any(test, debug_assertions))]
pub const KRATOS_HANDLE: &str = "jo";
/// The login flow the stand-in answers: any other is expired.
#[cfg(any(test, debug_assertions))]
const KRATOS_FLOW: &str = "test-flow-id";

/// The most of a call's body the edge reads: the router's `maxDeviceBody`.
#[cfg(any(test, debug_assertions))]
const EDGE_CALL_MAX: usize = 1 << 20;

/// What the edge answers a session it does not know: its own 401, naming
/// the edge, carrying `X-Edge-Refusal: session`. The yard's own 401 it
/// passes through byte for byte, adding nothing.
#[cfg(any(test, debug_assertions))]
const NO_SESSION: &str = "{\"error\":\"edge: no Kratos session; sign in first\"}\n";

#[cfg(any(test, debug_assertions))]
#[derive(Clone)]
struct EdgeRefusal {
    status: u16,
    /// The `X-Edge-Refusal` value the edge answers with: `away` for 503,
    /// `busy` for 429, none for 403 and 504.
    refusal: Option<String>,
    /// The router's sentence after its "edge: " tag.
    why: String,
}

#[cfg(any(test, debug_assertions))]
#[derive(Default)]
struct EdgeShared {
    sessions: Mutex<Vec<String>>,
    last_request: Mutex<String>,
    /// How many requests were proxied to the yard.
    proxied: Mutex<usize>,
    /// The open relays, each with the session it was proxied for.
    relays: Mutex<Vec<(String, TcpStream)>>,
    /// How many logins to answer expired before one succeeds: a flow the
    /// edge forgot is opened again.
    expire: Mutex<u32>,
    /// How many sessions a sign-in minted: each is known from then on.
    logins: Mutex<u32>,
    /// A pause before login answers, so the window can be checked while
    /// its request is still in flight.
    login_delay: Mutex<Duration>,
    /// The router's refusal past the session check, where one stands in
    /// for every request: no ready yard (403), no live link (503), no
    /// answer in time (504), or past what the link holds (429). None
    /// where every request past the session check is proxied.
    edge_refusal: Mutex<Option<EdgeRefusal>>,
    /// The paths a request for which is turned away with the 401 of the
    /// yard's web gateway, reaching no yard.
    turned_away: Mutex<Vec<String>>,
    /// The yard behind the edge, for the pairings the edge opens as a
    /// member.
    yard: Arc<Shared>,
    /// The sessions that are active members of the yard, each with the
    /// yard user the yard maps it to ([`Router::member`]).
    members: Mutex<HashMap<String, String>>,
    /// The yard user a sign-in's session is a member as, where the account
    /// that signs in is a member ([`Router::member_signs_in`]).
    login_member: Mutex<Option<String>>,
    /// The head of every request that came, in order.
    heads: Mutex<Vec<String>>,
    /// How many beats the relays have written on marked sealed
    /// streams: a zero-length record after the answer's head, as the
    /// link's pacing writes on the device leg.
    beated: Mutex<usize>,
    /// The pairing the edge opened and the session it opened it for: the
    /// code stands for that session alone.
    opener: Mutex<Option<(String, String)>>,
    /// The body of each pairing request that crossed, and of the answer the
    /// yard gave it, as the edge read them, oldest first.
    pairs: Mutex<Vec<(String, String)>>,
    /// What the edge does to the pairing path's JSON before it passes it on,
    /// where a test makes it a rewriting edge ([`Router::rewrite_pairing`]).
    rewrite: Mutex<Option<Arc<PairRewrite>>>,
    stopped: Mutex<bool>,
}

/// Turns a pairing request's JSON body (`false`) or the yard's answer's
/// (`true`) on its way across the edge.
#[cfg(any(test, debug_assertions))]
type PairRewrite = dyn Fn(bool, &mut Value) + Send + Sync;

/// What the yard's web view answers a request it is sent with no minted
/// token: `http.Error` of internal/web's JWT gateway, 401 with the plain
/// sentence, and none of the listener's `WWW-Authenticate: Bearer`. The
/// edge's router sends a hosted yard's stream down that socket by mistake
/// (yardr-hosted-c0sb).
#[cfg(any(test, debug_assertions))]
const GATEWAY_REFUSAL: &str =
    "the gateway's token is missing: the X-Edge-JWT header is not on the request\n";

/// A stand-in for the hosted edge in front of a yard at its listener: it
/// checks `X-Edge-Token` as the router checks the Kratos session, proxies
/// a known session to the yard with the credential stripped, and refuses
/// any other with the edge's own 401, reaching no yard. A body past 1 MiB it
/// answers 413 as the router does, reaching no yard either. Where the edge
/// refuses every request it answers its own 403, 503, 504 or 429 past the
/// session check, and a path
/// it is told to turn away it answers with the web gateway's 401 (a hosted
/// vps yard's stream, sent down the wrong socket). Under
/// `/kratos` it answers the login API flow, minting a session a sign-in
/// for the account it knows. The yard answers the device token as ever; a test
/// stops the yard before the edge, so no relayed stream outlives what it
/// relays.
#[cfg(any(test, debug_assertions))]
pub struct Router {
    /// `http://127.0.0.1:<port>`.
    address: String,
    shared: Arc<EdgeShared>,
    accept: Mutex<Option<JoinHandle<()>>>,
}

#[cfg(any(test, debug_assertions))]
impl Router {
    /// An edge in front of `yard`, which lets `session` in.
    pub fn start(yard: &Yard, session: &str) -> Router {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let target = yard
            .address()
            .strip_prefix("http://")
            .unwrap_or_else(|| yard.address())
            .to_string();
        let shared = Arc::new(EdgeShared {
            sessions: Mutex::new(vec![session.to_string()]),
            yard: yard.shared.clone(),
            ..Default::default()
        });
        let accept = thread::spawn({
            let shared = shared.clone();
            let origin = address.clone();
            move || {
                while !*shared.stopped.lock().unwrap() {
                    match listener.accept() {
                        Ok((conn, _)) => {
                            let conn = at_once(conn);
                            let shared = shared.clone();
                            let target = target.clone();
                            let origin = origin.clone();
                            thread::spawn(move || {
                                let _ = serve_edge(conn, &target, &origin, &shared);
                            });
                        }
                        Err(_) => thread::sleep(Duration::from_millis(2)),
                    }
                }
            }
        });
        Router {
            address,
            shared,
            accept: Mutex::new(Some(accept)),
        }
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    /// A client at the edge's address with this device token and session,
    /// for the account's own yard: no yard is named.
    pub fn client_with(&self, token: &str, session: &str) -> Client {
        self.client_with_yard(token, session, "")
    }

    /// A client at the edge's address with this device token and session,
    /// naming which of the account's yards with each call.
    pub fn client_with_yard(&self, token: &str, session: &str, yard: &str) -> Client {
        Client::remote_hosted(
            Address::parse(self.address()).unwrap(),
            token,
            session,
            yard,
        )
    }

    /// How many beats the relays have written on marked sealed
    /// streams: one a stream that stands open.
    pub fn beated(&self) -> usize {
        *self.shared.beated.lock().unwrap()
    }

    /// A sealed client at the edge's address: the device whose token
    /// and channel key these are, in a session of the account's, for
    /// the account's own yard.
    pub fn client_sealed(
        &self,
        token: &str,
        session: &str,
        device: [u8; 32],
        yard: [u8; 32],
    ) -> Client {
        Client::remote_sealed(
            Address::parse(self.address()).unwrap(),
            token,
            session,
            "",
            device,
            yard,
        )
    }

    /// The next `n` logins answer expired, as a flow the edge forgot: the
    /// client opens another.
    pub fn expire_logins(&self, n: u32) {
        *self.shared.expire.lock().unwrap() = n;
    }

    /// Holds login answers for `delay`, so an in-flight request can be
    /// observed in a window test.
    pub fn delay_logins(&self, delay: Duration) {
        *self.shared.login_delay.lock().unwrap() = delay;
    }

    /// The edge knows this session from now on.
    pub fn allow(&self, session: &str) {
        self.shared
            .sessions
            .lock()
            .unwrap()
            .push(session.to_string());
    }

    /// This session is an active member of the yard behind the edge, acting
    /// there as `user`: the edge opens a pairing for a device of its own at
    /// that user (`POST /user/pairing`, which the edge answers itself, as
    /// the router does), and the code it gives redeems in this session
    /// alone. A session that is no member is refused, and reaches no yard.
    pub fn member(&self, session: &str, user: &str) {
        self.shared
            .members
            .lock()
            .unwrap()
            .insert(session.to_string(), user.to_string());
    }

    /// The account the stand-in signs in is an active member of the yard,
    /// acting there as `user`: every session a sign-in mints from now on is
    /// a member's, as [`Router::member`] makes one.
    pub fn member_signs_in(&self, user: &str) {
        *self.shared.login_member.lock().unwrap() = Some(user.to_string());
    }

    /// The edge knows this session no more, as Kratos after a revocation:
    /// the next request with it is refused, and what it relayed is cut,
    /// as a removed device's streams are.
    pub fn revoke(&self, session: &str) {
        self.shared
            .sessions
            .lock()
            .unwrap()
            .retain(|known| known != session);
        let mut relays = self.shared.relays.lock().unwrap();
        for (_, live) in relays.iter().filter(|(known, _)| known == session) {
            let _ = live.shutdown(std::net::Shutdown::Both);
        }
        relays.retain(|(known, _)| known != session);
    }

    /// No yard is ready behind the edge: every request past the session
    /// check is refused with the edge's own 403, as the router's noYard
    /// for a yard still building, stopped or failed, or a name of no
    /// yard of the account, reaching no yard. `why` is the router's
    /// sentence after its "edge: " tag.
    pub fn no_yard(&self, why: &str) {
        *self.shared.edge_refusal.lock().unwrap() = Some(EdgeRefusal {
            status: 403,
            refusal: None,
            why: why.to_string(),
        });
    }

    /// No link is up behind the edge: every request past the session
    /// check is refused with the edge's own 503, as the router's
    /// refuseCall for a yard that is away, reaching no yard. `why` is
    /// the router's sentence after its "edge: " tag.
    pub fn away(&self, why: &str) {
        *self.shared.edge_refusal.lock().unwrap() = Some(EdgeRefusal {
            status: 503,
            refusal: Some("away".to_string()),
            why: why.to_string(),
        });
    }

    /// The yard gave no answer in time: every request past the session
    /// check is refused with the edge's own 504, as the router's
    /// refuseCall, reaching no yard further. `why` is the router's
    /// sentence after its "edge: " tag.
    pub fn no_answer(&self, why: &str) {
        *self.shared.edge_refusal.lock().unwrap() = Some(EdgeRefusal {
            status: 504,
            refusal: None,
            why: why.to_string(),
        });
    }

    /// The edge did not reach the yard: every request past the session
    /// check is answered 502, as while the router or the yard behind it
    /// is replaced, reaching no yard.
    pub fn bad_gateway(&self, why: &str) {
        *self.shared.edge_refusal.lock().unwrap() = Some(EdgeRefusal {
            status: 502,
            refusal: None,
            why: why.to_string(),
        });
    }

    /// The edge carries again: what it refused is let through.
    pub fn back(&self) {
        *self.shared.edge_refusal.lock().unwrap() = None;
    }

    /// Past what the link holds: every request past the session check
    /// is refused with the edge's own 429, as the router's refuseCall
    /// for a link holding as many open calls and streams as the edge
    /// carries, reaching no yard. `why` is the router's sentence after
    /// its "edge: " tag.
    pub fn busy(&self, why: &str) {
        *self.shared.edge_refusal.lock().unwrap() = Some(EdgeRefusal {
            status: 429,
            refusal: Some("busy".to_string()),
            why: why.to_string(),
        });
    }

    /// A request for `path` (as the edge has it, `/user/events`, the query
    /// aside) is answered as the yard's web view answers a request with no
    /// minted token: 401, plain words, no `WWW-Authenticate`, and the
    /// listener hears nothing of it. Every other request passes, as the
    /// calls of a hosted vps yard do while its stream is turned away.
    pub fn turn_away(&self, path: &str) {
        self.shared
            .turned_away
            .lock()
            .unwrap()
            .push(path.to_string());
    }

    /// Every path that was turned away passes again.
    pub fn let_through(&self) {
        self.shared.turned_away.lock().unwrap().clear();
    }

    /// The head of the last request, as it came to the edge.
    pub fn last_request(&self) -> String {
        self.shared.last_request.lock().unwrap().clone()
    }

    /// The heads of the requests that came to the edge, oldest first, whose
    /// first line starts with `line`: `POST /user/pairing `, say.
    pub fn seen(&self, line: &str) -> Vec<String> {
        let heads = self.shared.heads.lock().unwrap();
        heads
            .iter()
            .filter(|head| head.starts_with(line))
            .cloned()
            .collect()
    }

    /// How many requests reached the yard through the edge.
    pub fn proxied(&self) -> usize {
        *self.shared.proxied.lock().unwrap()
    }

    /// The body of each pairing request that crossed the edge and of the
    /// answer the yard gave it, as the edge read them: what a carrier that
    /// keeps its traffic holds of a pairing. Oldest first.
    pub fn pairs(&self) -> Vec<(String, String)> {
        self.shared.pairs.lock().unwrap().clone()
    }

    /// From now on the edge rewrites the pairing path's JSON as it passes
    /// it on: `turn` is handed each request's body (`false`) and each
    /// answer's (`true`), and may change any field of it. What the edge
    /// keeps of the traffic ([`Router::pairs`]) is what it read, before
    /// it turned anything.
    pub fn rewrite_pairing(&self, turn: impl Fn(bool, &mut Value) + Send + Sync + 'static) {
        *self.shared.rewrite.lock().unwrap() = Some(Arc::new(turn));
    }

    /// The edge goes away: nothing listens any more.
    pub fn stop(&self) {
        *self.shared.stopped.lock().unwrap() = true;
        if let Some(accept) = self.accept.lock().unwrap().take() {
            accept.join().unwrap();
        }
    }
}

#[cfg(any(test, debug_assertions))]
impl Drop for Router {
    fn drop(&mut self) {
        self.stop();
    }
}

/// One request at the edge: under `/kratos` the login API flow, which
/// takes no session, else refused with the edge's own 401 where the
/// session is none it knows, else proxied to the yard with the credential
/// stripped and the yard's answer relayed byte for byte.
#[cfg(any(test, debug_assertions))]
fn serve_edge(conn: TcpStream, target: &str, origin: &str, shared: &EdgeShared) -> io::Result<()> {
    // The listener is nonblocking so it can be stopped, and what it
    // accepts inherits that: serve blocking, as the yard does, or a
    // request read before its bytes arrive hangs up instead of waiting
    // for them.
    conn.set_nonblocking(false)?;
    let mut reader = BufReader::new(conn.try_clone()?);
    let mut conn = conn;
    let mut head = String::new();
    let mut length = 0usize;
    let mut session = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        head.push_str(&line);
        if line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("x-edge-token") {
                session = Some(value.trim().to_string());
            }
        }
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    *shared.last_request.lock().unwrap() = head.clone();
    shared.heads.lock().unwrap().push(head.clone());
    let asked = head.lines().next().unwrap_or_default().to_string();
    if asked.starts_with("GET /kratos/self-service/login/api ")
        || asked.starts_with("POST /kratos/self-service/login")
    {
        return serve_kratos(conn, origin, &asked, &body, shared);
    }
    let known = session
        .as_ref()
        .is_some_and(|token| shared.sessions.lock().unwrap().contains(token));
    if !known {
        return refuse_session(&mut conn);
    }
    // The router reads a call to 1 MiB and no further (its readBody): a
    // larger one is answered 413 in the edge's words and reaches no yard, so
    // a file that a whole `PutBlob` would carry past it must go in parts.
    // The body was read whole above, as a client that is still writing it
    // would otherwise be cut off mid-write.
    if body.len() > EDGE_CALL_MAX {
        let body = "{\"error\":\"edge: the call is larger than 1 MiB\"}\n";
        write!(
            conn,
            "HTTP/1.1 413 Payload Too Large\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        return conn.flush();
    }
    // Past the session check, the edge's own refusal where one stands
    // in: 403 with no header, 503 with away, 504 with none, 429 with
    // busy, 502 where the yard was not reached. The yard hears nothing
    // of the request.
    if let Some(refusal) = shared.edge_refusal.lock().unwrap().clone() {
        let body = format!("{{\"error\":\"edge: {}\"}}\n", refusal.why);
        let reason = match refusal.status {
            403 => "Forbidden",
            502 => "Bad Gateway",
            503 => "Service Unavailable",
            504 => "Gateway Timeout",
            429 => "Too Many Requests",
            _ => "Error",
        };
        let header = refusal
            .refusal
            .map(|r| format!("X-Edge-Refusal: {r}\r\n"))
            .unwrap_or_default();
        write!(
            conn,
            "HTTP/1.1 {} {reason}\r\n{header}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            refusal.status,
            body.len()
        )?;
        return conn.flush();
    }
    let asker = session.clone().unwrap_or_default();
    // A member's request for a pairing is the edge's own to answer, as the
    // router answers it: no part of it is the yard's path.
    if asked.starts_with("POST /user/pairing ") {
        return serve_pairing(conn, &head, &body, &asker, shared);
    }
    // A pairing's code presented in a session other than the one it was
    // opened for is refused and spent, and the yard hears nothing of it.
    if asked.starts_with("POST /user/pair ") {
        let typed = serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|body| body["code"].as_str().map(code_of))
            .unwrap_or_default();
        let mut opener = shared.opener.lock().unwrap();
        if let Some((code, opened_for)) = opener.clone()
            && code_of(&code) == typed
        {
            *opener = None;
            if opened_for != asker {
                drop(opener);
                let mut yard = shared.yard.state.lock().unwrap();
                yard.pairing = None;
                yard.pairing_for = None;
                drop(yard);
                let body = "{\"error\":\"edge: that pairing code was opened for another account; it is spent — open a new pairing\"}\n";
                write!(
                    conn,
                    "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )?;
                return conn.flush();
            }
        }
    }
    let path = asked.split_whitespace().nth(1).unwrap_or("");
    let path = path.split('?').next().unwrap_or(path);
    if shared.turned_away.lock().unwrap().iter().any(|p| p == path) {
        write!(
            conn,
            "HTTP/1.1 401 Unauthorized\r\nContent-Type: text/plain; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\n\r\n{GATEWAY_REFUSAL}",
            GATEWAY_REFUSAL.len()
        )?;
        return conn.flush();
    }
    // The Kratos credential never rides on: the yard verifies devices,
    // not the account's session.
    let mut head: String = head
        .lines()
        .filter(|line| !line.is_empty())
        .filter(|line| {
            line.split_once(':')
                .is_none_or(|(name, _)| !name.eq_ignore_ascii_case("x-edge-token"))
        })
        .map(|line| format!("{line}\r\n"))
        .collect();
    head.push_str("\r\n");
    if asked.starts_with("POST /user/pair ") {
        *shared.proxied.lock().unwrap() += 1;
        return relay_pair(conn, &head, &body, target, shared);
    }
    relay(
        conn,
        &head,
        &body,
        target,
        &session.unwrap_or_default(),
        shared,
    )
}

/// The head with its `Content-Length` made `length`, for a body the edge
/// turned.
#[cfg(any(test, debug_assertions))]
fn with_length(head: &str, length: usize) -> String {
    let mut out: String = head
        .lines()
        .filter(|line| !line.is_empty())
        .filter(|line| {
            line.split_once(':')
                .is_none_or(|(name, _)| !name.eq_ignore_ascii_case("content-length"))
        })
        .map(|line| format!("{line}\r\n"))
        .collect();
    out.push_str(&format!("Content-Length: {length}\r\n\r\n"));
    out
}

/// A JSON body turned by the edge's hook, or as it was where the hook
/// leaves it be or the body is no JSON.
#[cfg(any(test, debug_assertions))]
fn turned(hook: &Option<Arc<PairRewrite>>, answer: bool, body: &[u8]) -> Vec<u8> {
    let (Some(hook), Ok(mut json)) = (hook, serde_json::from_slice::<Value>(body)) else {
        return body.to_vec();
    };
    hook(answer, &mut json);
    json.to_string().into_bytes()
}

/// One request of the pairing path proxied to the yard: the edge reads
/// the request and the answer whole, keeps both as it read them, and passes
/// each on turned by the hook of a rewriting edge where a test set one. The
/// yard answers a pairing with a length, so the answer is read to its end.
#[cfg(any(test, debug_assertions))]
fn relay_pair(
    conn: TcpStream,
    head: &str,
    body: &[u8],
    target: &str,
    shared: &EdgeShared,
) -> io::Result<()> {
    let mut conn = conn;
    let hook = shared.rewrite.lock().unwrap().clone();
    let sent = turned(&hook, false, body);
    let mut yard = at_once(TcpStream::connect(target)?);
    yard.write_all(with_length(head, sent.len()).as_bytes())?;
    yard.write_all(&sent)?;
    yard.flush()?;
    let mut reply = Vec::new();
    yard.read_to_end(&mut reply)?;
    let at = reply
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map_or(reply.len(), |at| at + 4);
    let (reply_head, reply_body) = reply.split_at(at);
    shared.pairs.lock().unwrap().push((
        String::from_utf8_lossy(body).into_owned(),
        String::from_utf8_lossy(reply_body).into_owned(),
    ));
    let reply_body = turned(&hook, true, reply_body);
    conn.write_all(with_length(&String::from_utf8_lossy(reply_head), reply_body.len()).as_bytes())?;
    conn.write_all(&reply_body)?;
    conn.flush()
}

/// One request of the login API flow: a flow is opened, and the
/// password method answers it. A sign-in for the account the edge knows
/// mints a session, which is known from then on; any other is refused as
/// Kratos refuses it, in the flow with its messages. The flow's own action
/// names another flow than the one opened: the client answers the flow it
/// opened, never the action's.
#[cfg(any(test, debug_assertions))]
fn serve_kratos(
    mut conn: TcpStream,
    origin: &str,
    asked: &str,
    body: &[u8],
    shared: &EdgeShared,
) -> io::Result<()> {
    let reply = |conn: &mut TcpStream, status: &str, body: String| -> io::Result<()> {
        write!(
            conn,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )?;
        conn.flush()
    };
    let action = format!("{origin}/kratos/self-service/login?flow=another-flow");
    if asked.starts_with("GET ") {
        let flow = serde_json::json!({
            "id": KRATOS_FLOW,
            "type": "api",
            "ui": {"action": action, "method": "POST", "nodes": []},
        });
        return reply(&mut conn, "200 OK", flow.to_string());
    }
    let expired = {
        let mut expire = shared.expire.lock().unwrap();
        match *expire {
            0 => false,
            n => {
                *expire = n - 1;
                true
            }
        }
    };
    let flow = asked
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .split("flow=")
        .nth(1)
        .unwrap_or_default()
        .split('&')
        .next()
        .unwrap_or_default();
    if expired || flow != KRATOS_FLOW {
        let gone = serde_json::json!({"error": {"code": 410, "status": "Gone", "message": "The login flow expired."}});
        return reply(&mut conn, "410 Gone", gone.to_string());
    }
    let answered: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let good = answered["method"].as_str() == Some("password")
        && answered["identifier"].as_str() == Some(KRATOS_EMAIL)
        && answered["password"].as_str() == Some(KRATOS_PASSWORD);
    let delay = *shared.login_delay.lock().unwrap();
    thread::sleep(delay);
    if !good {
        let refused = serde_json::json!({
            "id": KRATOS_FLOW,
            "type": "api",
            "ui": {
                "action": action,
                "method": "POST",
                "messages": [{"id": 4000006, "text": "The provided credentials are invalid, check for spelling mistakes in your password or username, email address, or phone number.", "type": "error"}],
                "nodes": [],
            },
        });
        return reply(&mut conn, "400 Bad Request", refused.to_string());
    }
    let mut logins = shared.logins.lock().unwrap();
    *logins += 1;
    let session = format!("kratos-test-session-{}", *logins);
    shared.sessions.lock().unwrap().push(session.clone());
    if let Some(user) = shared.login_member.lock().unwrap().clone() {
        shared.members.lock().unwrap().insert(session.clone(), user);
    }
    let signed = serde_json::json!({
        "session_token": session,
        "session": {
            "id": "test-session-id",
            "identity": {
                "id": "test-identity-id",
                "traits": {"email": KRATOS_EMAIL, "handle": KRATOS_HANDLE},
            },
        },
    });
    reply(&mut conn, "200 OK", signed.to_string())
}

/// The edge's own 401 for a session it does not know, naming the edge and
/// carrying `X-Edge-Refusal: session`.
#[cfg(any(test, debug_assertions))]
fn refuse_session(conn: &mut TcpStream) -> io::Result<()> {
    write!(
        conn,
        "HTTP/1.1 401 Unauthorized\r\nX-Edge-Refusal: session\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{NO_SESSION}",
        NO_SESSION.len()
    )?;
    conn.flush()
}

/// The value of the request's header `name`, from the head as it came.
#[cfg(any(test, debug_assertions))]
fn header_of(head: &str, name: &str) -> Option<String> {
    head.lines().find_map(|line| {
        let (head_name, value) = line.split_once(':')?;
        head_name
            .trim()
            .eq_ignore_ascii_case(name)
            .then(|| value.trim().to_string())
    })
}

/// `POST /user/pairing`, which the edge answers itself: a session that is an
/// active member of the yard has a pairing opened at the yard for a device
/// of its own, for the yard user the yard maps it to, and the code stands
/// for that session alone. Any other session is refused as holding no such
/// yard, and a request while the yard has a pairing open is told whose it is.
/// A device's token never opens one: a request that carries it, in
/// `Authorization` or in place of the session, is refused as one with no
/// session, and the yard hears nothing.
#[cfg(any(test, debug_assertions))]
fn serve_pairing(
    mut conn: TcpStream,
    head: &str,
    body: &[u8],
    session: &str,
    shared: &EdgeShared,
) -> io::Result<()> {
    let reply = |conn: &mut TcpStream, status: &str, body: Value| -> io::Result<()> {
        let body = format!("{body}\n");
        write!(
            conn,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        conn.flush()
    };
    if header_of(head, "authorization").is_some() {
        return refuse_session(&mut conn);
    }
    let member = shared.members.lock().unwrap().get(session).cloned();
    let Some(user) = member else {
        let why = format!("edge: {}", crate::api::HOLDS_NO_YARD);
        return reply(
            &mut conn,
            "403 Forbidden",
            serde_json::json!({ "error": why }),
        );
    };
    let device = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|body| body["device"].as_str().map(str::to_string))
        .unwrap_or_default();
    let yard = header_of(head, "x-edge-yard").unwrap_or_default();
    match open_for(&shared.yard, &user, &device) {
        Ok(code) => {
            *shared.opener.lock().unwrap() = Some((code.clone(), session.to_string()));
            let opened = serde_json::json!({
                "code": code, "user": user, "device": device, "yard": yard,
            });
            reply(&mut conn, "200 OK", opened)
        }
        Err(holder) => {
            let why =
                format!("edge: a pairing is already open for {holder}, try again in a few minutes");
            reply(
                &mut conn,
                "409 Conflict",
                serde_json::json!({ "error": why }),
            )
        }
    }
}

/// One request proxied to the yard, its answer relayed byte for byte. The
/// relay is cut when its session is revoked, and forgotten when it ends. A
/// session revoked since the request passed the check is refused here.
#[cfg(any(test, debug_assertions))]
fn relay(
    mut conn: TcpStream,
    head: &str,
    body: &[u8],
    target: &str,
    session: &str,
    shared: &EdgeShared,
) -> io::Result<()> {
    let peer = conn.peer_addr().ok();
    {
        // The session is asked for again as the relay is listed: a revoke
        // since the check found no relay to cut, and this one would outlive
        // its session. `Router::revoke` forgets the session before it takes
        // this lock, so it either finds the relay or is seen here.
        let mut relays = shared.relays.lock().unwrap();
        if !shared
            .sessions
            .lock()
            .unwrap()
            .iter()
            .any(|known| known == session)
        {
            drop(relays);
            return refuse_session(&mut conn);
        }
        relays.push((session.to_string(), conn.try_clone()?));
    }
    *shared.proxied.lock().unwrap() += 1;
    let result = relay_inner(&mut conn, head, body, target, shared);
    if let Some(peer) = peer {
        shared
            .relays
            .lock()
            .unwrap()
            .retain(|(_, live)| live.peer_addr().ok() != Some(peer));
    }
    result
}

#[cfg(any(test, debug_assertions))]
fn relay_inner(
    conn: &mut TcpStream,
    head: &str,
    body: &[u8],
    target: &str,
    shared: &EdgeShared,
) -> io::Result<()> {
    // A marked sealed stream is paced with beats where it stands
    // idle: one zero-length record stands in for the link's pacing
    // here, written before the yard's first record crosses.
    let marked = head
        .lines()
        .next()
        .is_some_and(|line| line.contains("/user/e2e"))
        && head.lines().any(|line| {
            line.split_once(':').is_some_and(|(name, value)| {
                name.trim().eq_ignore_ascii_case("x-edge-e2e-stream")
                    && value.trim() == "long-lived"
            })
        });
    let mut yard = at_once(TcpStream::connect(target)?);
    yard.write_all(head.as_bytes())?;
    yard.write_all(body)?;
    yard.flush()?;
    let mut yard = BufReader::new(yard);
    loop {
        let mut line = String::new();
        if yard.read_line(&mut line)? == 0 {
            return Ok(());
        }
        conn.write_all(line.as_bytes())?;
        if line == "\r\n" {
            break;
        }
    }
    if marked {
        conn.write_all(&[0, 0, 0, 0])?;
        *shared.beated.lock().unwrap() += 1;
    }
    conn.flush()?;
    io::copy(&mut yard, conn)?;
    Ok(())
}

/// What a [`Posthog`] keeps of the requests and answers them with.
#[cfg(any(test, debug_assertions))]
struct PosthogShared {
    /// The head and the body of each request, in the order they came.
    sent: Mutex<Vec<(String, String)>>,
    /// What every request is answered with.
    status: Mutex<u16>,
    stopped: Mutex<bool>,
}

/// PostHog's capture for the tests and the shots, which is no yard: a port of
/// this machine that reads each request whole, keeps it, and answers every
/// one with the status it was told to, 200 until then. It checks nothing of
/// a request: the test reads what came ([`Posthog::sent`]), so that the
/// real host and the real key are never needed.
#[cfg(any(test, debug_assertions))]
pub struct Posthog {
    /// `http://127.0.0.1:<port>`.
    address: String,
    shared: Arc<PosthogShared>,
    accept: Mutex<Option<JoinHandle<()>>>,
}

#[cfg(any(test, debug_assertions))]
impl Posthog {
    pub fn start() -> Posthog {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let shared = Arc::new(PosthogShared {
            sent: Mutex::new(Vec::new()),
            status: Mutex::new(200),
            stopped: Mutex::new(false),
        });
        let accept = thread::spawn({
            let shared = shared.clone();
            move || {
                while !*shared.stopped.lock().unwrap() {
                    match listener.accept() {
                        Ok((conn, _)) => {
                            let conn = at_once(conn);
                            let shared = shared.clone();
                            thread::spawn(move || {
                                let _ = serve_posthog(conn, &shared);
                            });
                        }
                        Err(_) => thread::sleep(Duration::from_millis(2)),
                    }
                }
            }
        });
        Posthog {
            address,
            shared,
            accept: Mutex::new(Some(accept)),
        }
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    /// Every request from now on is answered with `status`.
    pub fn answer(&self, status: u16) {
        *self.shared.status.lock().unwrap() = status;
    }

    /// The head and the body of each request that came, in order.
    pub fn sent(&self) -> Vec<(String, String)> {
        self.shared.sent.lock().unwrap().clone()
    }

    /// Nothing listens any more.
    pub fn stop(&self) {
        *self.shared.stopped.lock().unwrap() = true;
        if let Some(accept) = self.accept.lock().unwrap().take() {
            accept.join().unwrap();
        }
    }
}

#[cfg(any(test, debug_assertions))]
impl Drop for Posthog {
    fn drop(&mut self) {
        self.stop();
    }
}

/// One request at the capture: kept whole, and answered.
#[cfg(any(test, debug_assertions))]
fn serve_posthog(conn: TcpStream, shared: &PosthogShared) -> io::Result<()> {
    // The listener is nonblocking so it can be stopped, and what it
    // accepts inherits that: served blocking, as the yard is.
    conn.set_nonblocking(false)?;
    let mut reader = BufReader::new(conn.try_clone()?);
    let mut conn = conn;
    let mut head = String::new();
    let mut length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        head.push_str(&line);
        if line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    shared
        .sent
        .lock()
        .unwrap()
        .push((head, String::from_utf8_lossy(&body).into_owned()));
    let status = *shared.status.lock().unwrap();
    let answer = r#"{"status":1}"#;
    write!(
        conn,
        "HTTP/1.1 {status} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
        answer.len()
    )?;
    conn.flush()
}

/// How many bytes of `content` the stand-in takes in one append. The
/// reference limits an append to 500 tokens and a token is at least a byte,
/// so a client under this is under that, and one over it is told so.
#[cfg(any(test, debug_assertions))]
const LIVE_APPEND_BYTES: usize = 500;

/// What the model says by itself when a delegation is not answered in its
/// acknowledgement delay (the 'Lemme check.' of runs 3 and 4).
#[cfg(any(test, debug_assertions))]
const LIVE_FILLER: &str = "Lemme check.";

/// The built-in voices a session may start in, and the one it speaks in when
/// it names none: the Live WebSocket reference's, under `session.start`
/// (https://developers.openai.com/api/reference/resources/live/primary-websocket,
/// read 3 Nov 2026), where `audio.output.voice` is `"alloy"`, `"ash"`,
/// `"ballad"` "or 28 more", or a custom voice's id of 1 to 128 characters,
/// and "defaults to `marin`". Written out here from the reference and not
/// taken from the module that starts the session, so that a name that module
/// offers and the provider does not know is a refusal in a test.
#[cfg(any(test, debug_assertions))]
const LIVE_VOICES: [&str; 31] = [
    "alloy", "ash", "ballad", "beacon", "bossa", "brise", "cedar", "cinder", "coral", "delta",
    "echo", "flitz", "gleam", "harema", "juni", "marin", "meridian", "nira", "noeul", "nuri",
    "quartz", "ripple", "sage", "shida", "shimmer", "sillage", "stone", "tempo", "verse", "vesper",
    "willow",
];
#[cfg(any(test, debug_assertions))]
const LIVE_DEFAULT_VOICE: &str = "marin";

/// An append a [`Live`] took.
#[cfg(any(test, debug_assertions))]
#[derive(Clone, Debug, PartialEq)]
pub struct LiveAppend {
    /// `commentary` or `thinking`.
    pub kind: String,
    /// The id the client gave it, which the stand-in's acknowledgement names.
    pub event_id: String,
    /// The delegation it came under: none for general context.
    pub delegation_id: Option<String>,
    pub content: String,
}

#[cfg(any(test, debug_assertions))]
#[derive(Default)]
struct LiveState {
    /// Every event the client sent, as JSON, in order.
    sent: Vec<Value>,
    /// What the server sends next, as text, in order.
    said: VecDeque<String>,
    appends: Vec<LiveAppend>,
    /// The delegations raised, by the ids the stand-in gave them.
    delegations: Vec<String>,
    /// The delegations whose automatic acknowledgement is still to come.
    unanswered: Vec<String>,
    expires_at: i64,
    started: bool,
    closed: bool,
    events: u64,
    /// The speech the server has queued and not sent.
    audio: VecDeque<Vec<i16>>,
    dropped: usize,
    /// The format and rate `session.started` says the audio came out as,
    /// where a test has the server resolve it otherwise than asked.
    resolved_audio: Option<(String, u64)>,
}

#[cfg(any(test, debug_assertions))]
impl LiveState {
    /// Queues an event of the server's, with an `event_id` of its own.
    fn say(&mut self, mut event: Value) {
        self.events += 1;
        event["event_id"] = serde_json::json!(format!("evt_{}", self.events));
        self.said.push_back(event.to_string());
    }

    /// An `error` that names the client's event, where it had an id.
    fn refuse(&mut self, client_event_id: Option<String>, message: &str) {
        let mut error = serde_json::json!({
            "type": "invalid_request_error",
            "code": "invalid_event",
            "message": message,
        });
        if let Some(id) = client_event_id {
            error["client_event_id"] = id.into();
        }
        self.say(serde_json::json!({ "type": "error", "error": error }));
    }

    fn start(&mut self, event: &Value, id: Option<String>) {
        let session = &event["session"];
        let format = &session["audio"]["format"];
        let voice = &session["audio"]["output"]["voice"];
        let rate = format["rate"].as_u64().unwrap_or(24_000);
        let delay = session["delegation"]["acknowledgement_delay_ms"]
            .as_u64()
            .unwrap_or(0);
        let problem = if self.started {
            Some("The session has started already.")
        } else if !(format.is_null()
            || (format["type"] == "audio/pcm" && [16_000, 24_000].contains(&rate)))
        {
            Some("Audio is PCM at 16000 or 24000 Hz.")
        } else if session["delegation"]["type"] != "client" {
            Some("This stand-in delegates to the client alone.")
        } else if delay > 800 {
            Some("acknowledgement_delay_ms is 0 to 800.")
        } else {
            None
        };
        if let Some(problem) = problem {
            return self.refuse(id, problem);
        }
        // A voice is one of the reference's names or a custom voice's id, or
        // none at all, which is the provider's own; the refusal says which
        // value it would not take.
        let known = voice.is_null()
            || voice
                .as_str()
                .is_some_and(|name| LIVE_VOICES.contains(&name))
            || voice["id"]
                .as_str()
                .is_some_and(|id| (1..=128).contains(&id.len()));
        if !known {
            let shown = voice
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| voice.to_string());
            return self.refuse(
                id,
                &format!(
                    "Invalid value: '{shown}'. 'session.audio.output.voice' is a built-in voice or a custom voice's id."
                ),
            );
        }
        self.started = true;
        // The resolved audio is what was asked unless a test has the server
        // resolve it otherwise, as a server's defaults may.
        let (resolved_format, resolved_rate) = self
            .resolved_audio
            .clone()
            .unwrap_or_else(|| ("audio/pcm".to_string(), rate));
        let started = serde_json::json!({
            "type": "session.started",
            "client_event_id": id,
            "session": {
                "id": "live_fake",
                "model": "gpt-live-1",
                "status": "active",
                "expires_at": self.expires_at,
                "instructions": session["instructions"],
                "input": [],
                "audio": {
                    "format": { "type": resolved_format, "rate": resolved_rate },
                    "output": {
                        "voice": if voice.is_null() { serde_json::json!(LIVE_DEFAULT_VOICE) } else { voice.clone() },
                    },
                },
                "delegation": { "type": "client", "acknowledgement_delay_ms": delay },
            },
        });
        self.say(started);
    }

    /// A `session.commentary.append` or `session.thinking.append`, taken as
    /// the reference has it: `content` (not `text`), a `delegation_id` that is
    /// there, and null or an id a delegation of this session gave.
    fn append(&mut self, kind: &str, event: &Value, id: Option<String>) {
        let content = event["content"].as_str();
        let delegation = &event["delegation_id"];
        let problem = if !self.started {
            Some("The session has not started.")
        } else if event.get("delegation_id").is_none() {
            Some("delegation_id is required: null for general context.")
        } else if !(delegation.is_null() || delegation.is_string()) {
            Some("delegation_id is a string or null.")
        } else if delegation
            .as_str()
            .is_some_and(|id| !self.delegations.iter().any(|known| known == id))
        {
            Some("delegation_id names no delegation of this session.")
        } else if content.is_none() {
            Some("content is required: the field is content, not text.")
        } else if content.is_some_and(|content| content.len() > LIVE_APPEND_BYTES) {
            Some("content is over 500 tokens.")
        } else {
            None
        };
        if let Some(problem) = problem {
            return self.refuse(id, problem);
        }
        self.appends.push(LiveAppend {
            kind: kind.to_string(),
            event_id: id.clone().unwrap_or_default(),
            delegation_id: delegation.as_str().map(str::to_string),
            content: content.unwrap_or_default().to_string(),
        });
        // Any thinking or commentary append cancels every acknowledgement
        // still to come, those of other delegations too.
        self.unanswered.clear();
        self.say(serde_json::json!({
            "type": format!("session.{kind}.appended"),
            "client_event_id": id,
            "start_ms": 0,
            "end_ms": 0,
        }));
    }

    fn close(&mut self, reason: &str, id: Option<String>) {
        self.closed = true;
        self.say(serde_json::json!({
            "type": "session.closed",
            "client_event_id": id,
            "reason": reason,
            "usage": { "seconds": 1.5 },
            "session": {},
        }));
    }
}

/// OpenAI's Live socket for the tests and the voice screenshot: the server's
/// side of one session as the events that cross it, text for text, with no
/// socket in between (the WebSocket client is the session's, and has its own
/// tests; `voice::stand_in` serves this over one). The test hands it what the
/// client sends ([`Live::receive`]), scripts what the server says
/// ([`Live::person_says`], [`Live::voice_says`], [`Live::delegate`],
/// [`Live::queue_audio`]) and reads what it says back ([`Live::take`]) and
/// what it kept ([`Live::sent`], [`Live::appends`]).
///
/// It holds a client to the reference and not to the harness: a start in a
/// rate the socket does not take, or in a voice that is neither a built-in
/// one nor a custom voice's id, an append with `text` for `content`, one
/// with no `delegation_id`, one under an id no delegation of the session
/// gave, one over 500 bytes, each is answered with an `error` that names it
/// by `client_event_id`. A session says in `session.started` which voice it
/// speaks in: the one asked for, or the provider's own where none was. A
/// valid append is acknowledged by that id, and
/// cancels every acknowledgement still to come ([`Live::delay_passes`]). The
/// speech the server has queued can be dropped, as the server drops it when
/// the person speaks over it ([`Live::interrupt`]). No yard is asked
/// anything: this is the provider's, and the yard's fake is never involved.
#[cfg(any(test, debug_assertions))]
pub struct Live {
    state: Mutex<LiveState>,
}

#[cfg(any(test, debug_assertions))]
impl Live {
    pub fn start() -> Live {
        Live {
            state: Mutex::new(LiveState {
                expires_at: 1_788_555_600,
                ..LiveState::default()
            }),
        }
    }

    /// The moment, in Unix seconds, `session.started` will say the session
    /// ends.
    pub fn expires_at(&self, unix: i64) {
        self.state.lock().unwrap().expires_at = unix;
    }

    /// The audio `session.started` will say the session came out as, in
    /// place of what was asked: the resolved configuration is the server's
    /// to give, and a client that plays what it asked for is wrong where the
    /// two differ.
    pub fn resolves_audio(&self, format: &str, rate: u64) {
        self.state.lock().unwrap().resolved_audio = Some((format.to_string(), rate));
    }

    /// An event of the client's, as it sends it. Kept in [`Live::sent`], and
    /// answered as the server answers it: `session.start` with
    /// `session.started`, an append with its acknowledgement, `session.close`
    /// with `session.closed`; what is wrong with it with an `error`. Once the
    /// session is closed nothing is heard.
    pub fn receive(&self, event: &str) {
        let mut state = self.state.lock().unwrap();
        let Ok(event) = serde_json::from_str::<Value>(event) else {
            return state.refuse(None, "The event is not JSON.");
        };
        state.sent.push(event.clone());
        if state.closed {
            return;
        }
        let id = event["event_id"].as_str().map(str::to_string);
        match event["type"].as_str() {
            Some("session.start") => state.start(&event, id),
            Some(kind @ ("session.commentary.append" | "session.thinking.append")) => {
                let kind = kind
                    .strip_prefix("session.")
                    .and_then(|kind| kind.strip_suffix(".append"))
                    .unwrap_or(kind);
                state.append(kind, &event, id)
            }
            // The microphone's audio: heard, and nothing is made of it.
            Some("session.input_audio.append") => {}
            Some("session.close") => state.close("close_requested", id),
            other => state.refuse(id, &format!("Not an event of this stand-in: {other:?}.")),
        }
    }

    /// The person's words, a piece of them, from `start_ms` to `end_ms` on
    /// the session's timeline.
    pub fn person_says(&self, text: &str, start_ms: u64, end_ms: u64) {
        self.state.lock().unwrap().say(serde_json::json!({
            "type": "session.input_transcript.delta",
            "delta": text,
            "start_ms": start_ms,
            "end_ms": end_ms,
        }));
    }

    /// The voice's own words, a piece of them.
    pub fn voice_says(&self, text: &str, start_ms: u64, end_ms: u64) {
        self.state.lock().unwrap().say(serde_json::json!({
            "type": "session.output_transcript.delta",
            "delta": text,
            "start_ms": start_ms,
            "end_ms": end_ms,
        }));
    }

    /// The model delegates: `session.delegation.created` at `offset_ms` on the
    /// timeline, with an id of the stand-in's. It carries no words. The
    /// delegation's acknowledgement is due until an append comes.
    pub fn delegate(&self, offset_ms: u64) -> String {
        let mut state = self.state.lock().unwrap();
        let id = format!("item_fake{}", state.delegations.len() + 1);
        state.delegations.push(id.clone());
        state.unanswered.push(id.clone());
        state.say(serde_json::json!({
            "type": "session.delegation.created",
            "offset_ms": offset_ms,
            "delegation": { "id": id, "type": "delegation", "target": "client" },
        }));
        id
    }

    /// The acknowledgement delay passes. Each delegation no append has come
    /// for is acknowledged by the model itself, in a word of its own
    /// ('Lemme check.'), as in runs 3, 4 and 6: how many were.
    pub fn delay_passes(&self) -> usize {
        let mut state = self.state.lock().unwrap();
        let due = std::mem::take(&mut state.unanswered);
        for _ in &due {
            state.say(serde_json::json!({
                "type": "session.output_transcript.delta",
                "delta": LIVE_FILLER,
                "start_ms": 0,
                "end_ms": 0,
            }));
        }
        due.len()
    }

    /// Speech the server has to say: a piece of PCM, mono 16-bit, queued and
    /// not sent until [`Live::play`].
    pub fn queue_audio(&self, pcm: Vec<i16>) {
        self.state.lock().unwrap().audio.push_back(pcm);
    }

    /// Sends up to `chunks` of the queued speech, as
    /// `session.output_audio.delta`, and says how many it sent.
    pub fn play(&self, chunks: usize) -> usize {
        let mut state = self.state.lock().unwrap();
        let mut sent = 0;
        while sent < chunks
            && let Some(pcm) = state.audio.pop_front()
        {
            let bytes: Vec<u8> = pcm.iter().flat_map(|sample| sample.to_le_bytes()).collect();
            let delta = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
            state.say(serde_json::json!({
                "type": "session.output_audio.delta",
                "delta": delta,
            }));
            sent += 1;
        }
        sent
    }

    /// The person speaks over the voice, and the server stops: the speech it
    /// has queued and not sent is dropped, and how many chunks were is said.
    /// What it had sent stands sent.
    pub fn interrupt(&self) -> usize {
        let mut state = self.state.lock().unwrap();
        let dropped = state.audio.len();
        state.audio.clear();
        state.dropped += dropped;
        dropped
    }

    /// The session's moment comes: the server closes it, as it says it will
    /// in `session.started`.
    pub fn expire(&self) {
        self.state.lock().unwrap().close("expired", None);
    }

    /// What the server has said since the last call, in order.
    pub fn take(&self) -> Vec<String> {
        self.state.lock().unwrap().said.drain(..).collect()
    }

    /// Every event the client sent, in order, as JSON.
    pub fn sent(&self) -> Vec<Value> {
        self.state.lock().unwrap().sent.clone()
    }

    /// The appends it took, in order.
    pub fn appends(&self) -> Vec<LiveAppend> {
        self.state.lock().unwrap().appends.clone()
    }

    /// How many chunks of queued speech were dropped by interruptions.
    pub fn dropped(&self) -> usize {
        self.state.lock().unwrap().dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Shutdown;

    /// Enter relay just after revoke removed the session but found no
    /// stream to cut. Without a second check the follower would wait for
    /// its quiet check to learn of the revocation (footplate-sejw).
    #[test]
    fn a_session_revoked_as_its_stream_opens_leaves_no_relay() {
        let shared = EdgeShared::default();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (conn, _) = listener.accept().unwrap();
        // An empty target makes any attempt to reach the yard fail at once.
        let head = "GET /user/events?after=0 HTTP/1.1\r\n\r\n";
        relay(conn, head, b"", "", SESSION, &shared).unwrap();
        assert!(shared.relays.lock().unwrap().is_empty());
        assert_eq!(*shared.proxied.lock().unwrap(), 0);
        let mut answer = String::new();
        client.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 401 "), "{answer}");
        assert!(answer.contains("X-Edge-Refusal: session"), "{answer}");
    }

    /// `PutRoute` only changes yard defaults; a depot route stays in the
    /// Line window, for both `set` and `rm`.
    #[test]
    fn a_depot_route_is_not_changed_by_put_route() {
        let yard = Yard::start();
        yard.answer(
            "Routes",
            r#"{"result":[{"id":"r-own","stage":"new","depot":"web","group":"builders"}]}"#,
        );
        let client = yard.client();
        for op in [crate::api::RouteOp::Set, crate::api::RouteOp::Rm] {
            let err = client
                .put_route(
                    op,
                    "r-own",
                    None,
                    (op == crate::api::RouteOp::Set).then(|| serde_json::json!({"else": []})),
                    Some(serde_json::json!({"group": "builders"})),
                    "jo",
                    true,
                )
                .unwrap_err();
            assert_eq!(
                err.to_string(),
                "a depot's own route is set in its Line window"
            );
        }
    }

    /// Opens the stream of `yard` as a client does, reads its head, hangs
    /// up on the client's side only (it still reads) and gives what the
    /// yard sends from then on, for as long as `wait`.
    fn hang_up_on(yard: &Yard, wait: Duration) -> io::Result<Vec<u8>> {
        let host = yard.address().strip_prefix("http://").unwrap();
        let mut conn = TcpStream::connect(host).unwrap();
        // The head is waited for as long as a slow machine needs.
        conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        // In one write, as the client sends it.
        let request = format!(
            "GET /user/events?after=0 HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {TOKEN}\r\n\r\n"
        );
        conn.write_all(request.as_bytes()).unwrap();
        let mut reader = BufReader::new(conn.try_clone().unwrap());
        // The head of the answer: the stream is open.
        loop {
            let mut line = String::new();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0, "the stream opened");
            if line == "\r\n" {
                break;
            }
        }
        conn.shutdown(Shutdown::Write).unwrap();
        // Not waited for for ever where the yard does not end it.
        conn.set_read_timeout(Some(wait)).unwrap();
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest)?;
        Ok(rest)
    }

    /// A client that hangs up its end of a stream has the stream ended by
    /// the yard, as a real yard ends it: that wakes a follower stopped
    /// while it waits for an event on a system where shutting down one's
    /// own end wakes nothing that reads (Windows). A test that must not be
    /// helped so holds the streams, and then the yard leaves them open.
    #[test]
    fn a_stream_whose_client_hung_up_is_ended_by_the_yard_unless_it_is_held() {
        let yard = Yard::start_tcp();
        let rest = hang_up_on(&yard, Duration::from_secs(5)).expect("the yard ended the stream");
        assert!(rest.is_empty());

        yard.hold_streams();
        // Several of the yard's looks at its connection go by.
        let err = hang_up_on(&yard, 5 * LOOK).expect_err("the yard held the stream open");
        assert!(
            matches!(
                err.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ),
            "{err}"
        );
    }

    /// A call that is held is asked and not answered: its caller waits in it
    /// until the call is let through, and is answered then as the yard
    /// answers then. Calls that come after are not held.
    #[test]
    fn a_held_call_is_answered_when_it_is_let_through() {
        let yard = Yard::start();
        yard.answer("Head", r#"{"result": 20}"#);
        yard.hold_calls("Head");
        let (answered, answer) = std::sync::mpsc::channel();
        let caller = thread::spawn({
            let client = yard.client();
            move || answered.send(client.head()).unwrap()
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while yard.calls_held("Head") == 0 && std::time::Instant::now() < deadline {
            thread::yield_now();
        }
        assert_eq!(yard.calls_held("Head"), 1);
        assert_eq!(yard.asked("Head").len(), 1);
        assert!(answer.try_recv().is_err(), "a held call is not answered");

        yard.answer("Head", r#"{"result": 21}"#);
        yard.release_calls("Head");
        let head = answer.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(head.unwrap(), 21);
        assert_eq!(yard.calls_held("Head"), 0);
        assert_eq!(yard.client().head().unwrap(), 21);
        caller.join().unwrap();
    }

    /// The events a [`Live`] has said, as JSON, in order.
    fn said(live: &Live) -> Vec<Value> {
        live.take()
            .iter()
            .map(|event| serde_json::from_str(event).unwrap())
            .collect()
    }

    const LIVE_START: &str = r#"{"type":"session.start","event_id":"s1","session":{"model":"gpt-live-1","instructions":"Help.","audio":{"format":{"type":"audio/pcm","rate":24000}},"delegation":{"type":"client","acknowledgement_delay_ms":800},"store":false}}"#;

    /// [`LIVE_START`] asking for `voice` as `audio.output.voice`, whatever it
    /// is.
    fn live_start_in(voice: Value) -> String {
        let mut event: Value = serde_json::from_str(LIVE_START).unwrap();
        event["session"]["audio"]["output"] = serde_json::json!({ "voice": voice });
        event.to_string()
    }

    /// A scripted session, as the reference has its events: started with the
    /// moment it ends, deltas of both voices, a delegation, appends recorded
    /// and acknowledged under their ids, speech sent and then dropped, a
    /// close. The client's side is raw JSON here, so that the stand-in is
    /// held to the reference and not to the module that uses it.
    #[test]
    fn the_live_stand_in_answers_a_scripted_session_end_to_end() {
        let live = Live::start();
        live.expires_at(1_788_555_600);
        live.receive(LIVE_START);
        let started = said(&live);
        assert_eq!(started.len(), 1);
        assert_eq!(started[0]["type"], "session.started");
        assert_eq!(started[0]["client_event_id"], "s1");
        assert_eq!(started[0]["session"]["expires_at"], 1_788_555_600);
        assert_eq!(started[0]["session"]["instructions"], "Help.");
        assert_eq!(started[0]["session"]["audio"]["format"]["rate"], 24000);
        // No voice was asked for: the session speaks in the provider's own.
        assert_eq!(started[0]["session"]["audio"]["output"]["voice"], "marin");
        assert_eq!(
            started[0]["session"]["delegation"]["acknowledgement_delay_ms"],
            800
        );
        // A server may resolve the audio otherwise than it was asked, and a
        // test says so: `session.started` carries the resolved format, which
        // is what a client must play by.
        let other = Live::start();
        other.resolves_audio("audio/pcmu", 8_000);
        other.receive(LIVE_START);
        assert_eq!(
            said(&other)[0]["session"]["audio"]["format"],
            serde_json::json!({ "type": "audio/pcmu", "rate": 8000 })
        );

        // Deltas, both ways, with their places on the timeline.
        live.person_says("Hello", 2000, 2200);
        live.voice_says("Hi!", 2200, 2600);
        let id = live.delegate(3600);
        let events = said(&live);
        assert_eq!(events.len(), 3);
        assert_eq!(events[0]["type"], "session.input_transcript.delta");
        assert_eq!(events[0]["delta"], "Hello");
        assert_eq!(
            (events[0]["start_ms"].as_u64(), events[0]["end_ms"].as_u64()),
            (Some(2000), Some(2200))
        );
        assert_eq!(events[1]["type"], "session.output_transcript.delta");
        assert_eq!(events[1]["delta"], "Hi!");
        assert_eq!(events[2]["type"], "session.delegation.created");
        assert_eq!(events[2]["offset_ms"], 3600);
        assert_eq!(events[2]["delegation"]["id"], id.as_str());
        // Every event of the server's has an id of its own.
        assert!(events.iter().all(|event| event["event_id"].is_string()));
        assert_ne!(events[0]["event_id"], events[1]["event_id"]);

        // Appends are recorded and acknowledged by the id the client gave.
        live.receive(&format!(
            r#"{{"type":"session.thinking.append","event_id":"e1","delegation_id":"{id}","content":""}}"#
        ));
        live.receive(&format!(
            r#"{{"type":"session.commentary.append","event_id":"e2","delegation_id":"{id}","content":"It shipped."}}"#
        ));
        live.receive(
            r#"{"type":"session.thinking.append","event_id":"e3","delegation_id":null,"content":"A decision waits."}"#,
        );
        let acknowledged = said(&live);
        assert_eq!(
            acknowledged
                .iter()
                .map(|event| (
                    event["type"].as_str().unwrap(),
                    event["client_event_id"].as_str().unwrap()
                ))
                .collect::<Vec<_>>(),
            [
                ("session.thinking.appended", "e1"),
                ("session.commentary.appended", "e2"),
                ("session.thinking.appended", "e3"),
            ]
        );
        assert_eq!(
            live.appends(),
            [
                LiveAppend {
                    kind: "thinking".into(),
                    event_id: "e1".into(),
                    delegation_id: Some(id.clone()),
                    content: String::new()
                },
                LiveAppend {
                    kind: "commentary".into(),
                    event_id: "e2".into(),
                    delegation_id: Some(id.clone()),
                    content: "It shipped.".into()
                },
                LiveAppend {
                    kind: "thinking".into(),
                    event_id: "e3".into(),
                    delegation_id: None,
                    content: "A decision waits.".into()
                },
            ]
        );
        // The microphone's audio is heard and nothing is made of it.
        live.receive(r#"{"type":"session.input_audio.append","audio":"AAA="}"#);
        assert!(live.take().is_empty());

        // Speech queued, some of it sent, the rest dropped when the person
        // speaks over it.
        for n in 1..=4 {
            live.queue_audio(vec![n, -n]);
        }
        assert_eq!(live.play(2), 2);
        let audio = said(&live);
        assert_eq!(audio[0]["type"], "session.output_audio.delta");
        assert_eq!(audio[0]["delta"], "AQD//w==");
        assert_eq!(audio[1]["delta"], "AgD+/w==");
        assert_eq!(live.interrupt(), 2);
        assert_eq!(live.play(2), 0);
        assert!(live.take().is_empty());
        assert_eq!(live.dropped(), 2);

        // A close is answered, and after it nothing is heard.
        live.receive(r#"{"type":"session.close","event_id":"c1"}"#);
        let closed = said(&live);
        assert_eq!(closed[0]["type"], "session.closed");
        assert_eq!(closed[0]["reason"], "close_requested");
        live.receive(&format!(
            r#"{{"type":"session.commentary.append","event_id":"e4","delegation_id":"{id}","content":"late"}}"#
        ));
        assert!(live.take().is_empty());
        assert_eq!(live.appends().len(), 3);
        // All of it, kept as it was sent.
        assert_eq!(
            live.sent()
                .iter()
                .map(|event| event["type"].as_str().unwrap().to_string())
                .collect::<Vec<_>>(),
            [
                "session.start",
                "session.thinking.append",
                "session.commentary.append",
                "session.thinking.append",
                "session.input_audio.append",
                "session.close",
                "session.commentary.append",
            ]
        );
    }

    #[test]
    fn the_live_stand_in_refuses_what_the_reference_refuses() {
        let refused = |live: &Live, event: &str| -> Option<String> {
            live.receive(event);
            let said = said(live);
            assert_eq!(said.len(), 1, "{event}: {said:?}");
            assert_eq!(said[0]["type"], "error", "{event}");
            said[0]["error"]["client_event_id"]
                .as_str()
                .map(str::to_string)
        };
        // Before the session starts there is nothing to append to.
        let live = Live::start();
        let early = r#"{"type":"session.commentary.append","event_id":"a0","delegation_id":null,"content":"x"}"#;
        assert_eq!(refused(&live, early).as_deref(), Some("a0"));
        // Audio the socket does not take, another way to delegate, a delay
        // past the greatest, a voice that is no built-in name and no custom
        // voice's id (one with none, or with one past 128 characters), a
        // second start.
        for start in [
            LIVE_START.replace("24000", "44100"),
            LIVE_START.replace("audio/pcm", "audio/pcmu"),
            LIVE_START.replace(r#""type":"client""#, r#""type":"responses""#),
            LIVE_START.replace("800", "900"),
            live_start_in(serde_json::json!("nobody")),
            live_start_in(serde_json::json!(7)),
            live_start_in(serde_json::json!({ "id": "" })),
            live_start_in(serde_json::json!({ "id": "v".repeat(129) })),
        ] {
            assert_eq!(refused(&live, &start).as_deref(), Some("s1"), "{start}");
        }
        live.receive(LIVE_START);
        assert_eq!(said(&live).len(), 1);
        assert_eq!(refused(&live, LIVE_START).as_deref(), Some("s1"));
        let id = live.delegate(0);
        assert_eq!(said(&live).len(), 1);
        // Each fault in an append is an error that names the append.
        let with = |fields: &str| {
            format!(r#"{{"type":"session.commentary.append","event_id":"a1",{fields}}}"#)
        };
        for fields in [
            // `text`, not `content`.
            format!(r#""delegation_id":"{id}","text":"x""#),
            // No delegation_id at all: it is required, and may be null.
            r#""content":"x""#.to_string(),
            // An id no delegation of the session gave.
            r#""delegation_id":"item_other","content":"x""#.to_string(),
            r#""delegation_id":7,"content":"x""#.to_string(),
            // Over the limit of 500 tokens, as 500 bytes bound it.
            format!(r#""delegation_id":"{id}","content":"{}""#, "x".repeat(501)),
        ] {
            assert_eq!(
                refused(&live, &with(&fields)).as_deref(),
                Some("a1"),
                "{fields}"
            );
        }
        assert!(live.appends().is_empty());
        // The edge of the limit, and a null id, are fine.
        live.receive(&with(&format!(
            r#""delegation_id":"{id}","content":"{}""#,
            "x".repeat(500)
        )));
        live.receive(&with(r#""delegation_id":null,"content":"""#));
        assert_eq!(said(&live).len(), 2);
        assert_eq!(live.appends().len(), 2);
        // What is not JSON, and what the stand-in does not model, is refused
        // too; an event with no id is refused without one to name.
        assert_eq!(refused(&live, "not json"), None);
        assert_eq!(
            refused(&live, r#"{"type":"session.update","event_id":"u1"}"#).as_deref(),
            Some("u1")
        );
        assert_eq!(
            refused(
                &live,
                r#"{"type":"session.commentary.append","delegation_id":null}"#
            ),
            None
        );
    }

    /// A start that names a voice is answered in it: each built-in name of the
    /// reference, and a custom voice's id, come back as they were asked for.
    #[test]
    fn the_live_stand_in_starts_in_the_voice_it_is_asked_for() {
        let started_in = |voice: Value| -> Value {
            let live = Live::start();
            live.receive(&live_start_in(voice));
            let said = said(&live);
            assert_eq!(said.len(), 1, "{said:?}");
            assert_eq!(said[0]["type"], "session.started", "{said:?}");
            said[0]["session"]["audio"]["output"]["voice"].clone()
        };
        for name in LIVE_VOICES {
            assert_eq!(started_in(serde_json::json!(name)), name);
        }
        let custom = serde_json::json!({ "id": "voice_abc123" });
        assert_eq!(started_in(custom.clone()), custom);
        // The names are the reference's thirty-one, none twice.
        let mut names = LIVE_VOICES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 31);
        assert!(LIVE_VOICES.contains(&LIVE_DEFAULT_VOICE));
    }

    #[test]
    fn the_live_stand_in_speaks_its_filler_unless_an_append_came_first() {
        let live = Live::start();
        live.receive(LIVE_START);
        live.take();
        // Two delegations, no append: the delay passes and each is
        // acknowledged by the model itself.
        live.delegate(1000);
        live.delegate(2000);
        live.take();
        assert_eq!(live.delay_passes(), 2);
        let spoken = said(&live);
        assert!(
            spoken
                .iter()
                .all(|event| event["type"] == "session.output_transcript.delta"
                    && event["delta"] == "Lemme check.")
        );
        // Once they were, none is due again.
        assert_eq!(live.delay_passes(), 0);
        // An append under one delegation cancels the acknowledgement of that
        // one and of every other still to come: here two were due.
        let third = live.delegate(3000);
        live.delegate(4000);
        live.take();
        live.receive(&format!(
            r#"{{"type":"session.thinking.append","event_id":"q1","delegation_id":"{third}","content":""}}"#
        ));
        assert_eq!(live.delay_passes(), 0);
        assert!(
            said(&live)
                .iter()
                .all(|event| event["type"] == "session.thinking.appended")
        );
        // The session's moment comes, and the server closes it.
        live.expire();
        let closed = said(&live);
        assert_eq!(closed.last().unwrap()["type"], "session.closed");
        assert_eq!(closed.last().unwrap()["reason"], "expired");
    }
}
