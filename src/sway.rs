//! The window kept in sway's scratchpad, where closing it would else quit
//! (design: bead footplate-gabf). gpui cannot hide a window on Linux, and a
//! window closed and opened again loses what its kit inputs hooked to the
//! first one, so under sway, and i3, which speaks the same IPC, a close
//! moves the window to the scratchpad and the tray's Show brings it back:
//! the window, and all it holds, is never closed.
//!
//! The rules are plain functions tested on any system: the IPC's frames
//! (`frame`, `header`), where footplate's window stands in the tree
//! (`find`, by its process under Wayland, where sway names one, or by its
//! X11 window under i3, where nodes carry none), the commands (`stow_words`,
//! `show_words`) and what an answer says (`succeeded`). The socket is
//! Linux's (and a unix test's), and its calls are tested against a
//! stand-in.

#![cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]

use serde_json::Value;
use std::ffi::OsString;
use std::path::PathBuf;

/// The socket of the sway, or the i3, footplate runs under: where it names
/// one in the environment, as each does for what it starts. On Linux alone.
pub fn socket() -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        socket_in(std::env::var_os("SWAYSOCK"), std::env::var_os("I3SOCK"))
    } else {
        None
    }
}

/// The socket `SWAYSOCK` names, else `I3SOCK`'s; an empty one is none.
fn socket_in(sway: Option<OsString>, i3: Option<OsString>) -> Option<PathBuf> {
    [sway, i3]
        .into_iter()
        .flatten()
        .find(|named| !named.is_empty())
        .map(PathBuf::from)
}

/// The magic that opens every message of the i3 IPC, both ways.
const MAGIC: &[u8; 6] = b"i3-ipc";
/// The header: the magic, the payload's length and its type, each a native
/// u32.
const HEADER: usize = MAGIC.len() + 8;
/// RUN_COMMAND: the payload is a command, the answer an array of results.
const RUN_COMMAND: u32 = 0;
/// GET_TREE: the answer is the whole tree of containers.
const GET_TREE: u32 = 4;
/// The workspace sway and i3 keep the scratchpad's hidden windows in.
const SCRATCH: &str = "__i3_scratch";
/// The most a reply may be, so that a stranger on the socket cannot have
/// footplate allocate without end. A tree of hundreds of windows is far
/// under it.
const MOST: usize = 64 << 20;

/// One message: its header, then its payload.
fn frame(kind: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + payload.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(payload.len() as u32).to_ne_bytes());
    out.extend_from_slice(&kind.to_ne_bytes());
    out.extend_from_slice(payload);
    out
}

/// A header's payload length and type, or none where it is no header.
fn header(bytes: &[u8; HEADER]) -> Option<(usize, u32)> {
    if &bytes[..MAGIC.len()] != MAGIC {
        return None;
    }
    let number = |at: usize| u32::from_ne_bytes(bytes[at..at + 4].try_into().unwrap());
    Some((number(MAGIC.len()) as usize, number(MAGIC.len() + 4)))
}

/// footplate's window as the tree has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its container's id, which `con_id` names in a command.
    pub id: i64,
    /// Whether it floats: a window shown from the scratchpad floats, so one
    /// that was tiled when it went is tiled again when it comes back.
    pub floating: bool,
    /// Whether it is hidden in the scratchpad.
    pub stowed: bool,
}

/// Where the window of process `pid`, or of X11 window `window` where
/// gpui runs on X11, stands in `tree` (GET_TREE's answer): the first
/// window found that is either. Sway names each window's process; i3 names
/// none, and names X11 windows alone.
pub fn find(tree: &Value, pid: u32, window: Option<u32>) -> Option<Found> {
    fn walk(
        node: &Value,
        pid: u32,
        window: Option<u32>,
        floating: bool,
        stowed: bool,
    ) -> Option<Found> {
        let stowed =
            stowed || (node["type"] == "workspace" && node["name"].as_str() == Some(SCRATCH));
        let ours = node["pid"].as_u64() == Some(u64::from(pid))
            || window.is_some_and(|window| node["window"].as_u64() == Some(u64::from(window)));
        if ours && let Some(id) = node["id"].as_i64() {
            return Some(Found {
                id,
                floating,
                stowed,
            });
        }
        let children = |key: &str| node[key].as_array().into_iter().flatten();
        children("nodes")
            .find_map(|child| walk(child, pid, window, floating, stowed))
            .or_else(|| {
                children("floating_nodes").find_map(|child| walk(child, pid, window, true, stowed))
            })
    }
    walk(tree, pid, window, false, false)
}

/// The command that moves the window `id` to the scratchpad.
pub fn stow_words(id: i64) -> String {
    format!("[con_id={id}] move scratchpad")
}

/// The command that shows the window `found` again from the scratchpad,
/// tiled again where it was tiled when it went.
pub fn show_words(found: Found, was_floating: bool) -> String {
    let id = found.id;
    if was_floating {
        format!("[con_id={id}] scratchpad show")
    } else {
        // A comma keeps the criteria for the command after it.
        format!("[con_id={id}] scratchpad show, floating disable")
    }
}

/// Whether every command of RUN_COMMAND's answer succeeded.
pub fn succeeded(answer: &Value) -> bool {
    answer
        .as_array()
        .is_some_and(|all| !all.is_empty() && all.iter().all(|one| one["success"] == true))
}

/// What a stow keeps for the show that brings the window back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stowed {
    /// Whether the window floated before it went.
    pub floating: bool,
}

#[cfg(any(target_os = "linux", all(test, unix)))]
mod ipc {
    //! The socket itself: one connection a call, held to a second each way,
    //! so that a compositor that does not answer holds the window that
    //! long at most.

    use super::{
        Found, GET_TREE, HEADER, MOST, RUN_COMMAND, Stowed, find, frame, header, show_words,
        stow_words, succeeded,
    };
    use serde_json::Value;
    use std::io::{self, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::Path;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(1);

    fn failed(words: &str) -> io::Error {
        io::Error::other(format!("sway: {words}"))
    }

    /// Sends one message of `kind` and reads its answer, which must be of
    /// the same kind.
    fn ask(socket: &Path, kind: u32, payload: &str) -> io::Result<Value> {
        let mut stream = UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(WAIT))?;
        stream.set_write_timeout(Some(WAIT))?;
        stream.write_all(&frame(kind, payload.as_bytes()))?;
        let mut head = [0; HEADER];
        stream.read_exact(&mut head)?;
        let (length, answered) = header(&head).ok_or_else(|| failed("no i3-ipc header"))?;
        if answered != kind || length > MOST {
            return Err(failed("an answer of another kind or past its size"));
        }
        let mut body = vec![0; length];
        stream.read_exact(&mut body)?;
        serde_json::from_slice(&body).map_err(|err| failed(&err.to_string()))
    }

    fn run(socket: &Path, command: &str) -> io::Result<()> {
        if succeeded(&ask(socket, RUN_COMMAND, command)?) {
            Ok(())
        } else {
            Err(failed(&format!("{command:?} failed")))
        }
    }

    fn ours(socket: &Path, pid: u32, window: Option<u32>) -> io::Result<Found> {
        find(&ask(socket, GET_TREE, "")?, pid, window)
            .ok_or_else(|| failed("footplate's window is not in the tree"))
    }

    /// Moves the window of process `pid` (or X11 window `window`) to the
    /// scratchpad.
    pub fn stow(socket: &Path, pid: u32, window: Option<u32>) -> io::Result<Stowed> {
        let found = ours(socket, pid, window)?;
        run(socket, &stow_words(found.id))?;
        Ok(Stowed {
            floating: found.floating,
        })
    }

    /// Shows that window again where it is in the scratchpad, as it stood
    /// when `stowed`: whether it is hidden is asked of the tree, so that one
    /// the person brought back themselves is not toggled away again.
    /// Whether it was shown.
    pub fn show(socket: &Path, pid: u32, window: Option<u32>, stowed: Stowed) -> io::Result<bool> {
        let found = ours(socket, pid, window)?;
        if !found.stowed {
            return Ok(false);
        }
        run(socket, &show_words(found, stowed.floating))?;
        Ok(true)
    }
}

#[cfg(any(target_os = "linux", all(test, unix)))]
pub use ipc::{show, stow};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_socket_is_sway_s_else_i3_s() {
        let named = |sway: Option<&str>, i3: Option<&str>| {
            socket_in(sway.map(OsString::from), i3.map(OsString::from))
        };
        assert_eq!(named(None, None), None);
        assert_eq!(named(Some(""), Some("")), None);
        assert_eq!(
            named(Some("/run/sway.sock"), Some("/run/i3.sock")),
            Some("/run/sway.sock".into())
        );
        assert_eq!(
            named(Some(""), Some("/run/i3.sock")),
            Some("/run/i3.sock".into())
        );
        assert_eq!(
            named(None, Some("/run/i3.sock")),
            Some("/run/i3.sock".into())
        );
    }

    #[test]
    fn a_message_is_the_magic_its_length_and_its_type_then_its_payload() {
        let message = frame(RUN_COMMAND, b"move scratchpad");
        assert_eq!(&message[..6], b"i3-ipc");
        assert_eq!(&message[HEADER..], b"move scratchpad");
        let head: [u8; HEADER] = message[..HEADER].try_into().unwrap();
        assert_eq!(header(&head), Some((15, RUN_COMMAND)));
        let mut other = head;
        other[0] = b'x';
        assert_eq!(header(&other), None);
    }

    /// A tree as sway gives it: an output with a workspace whose window is
    /// tiled and another's floating, and the scratchpad's workspace.
    fn sway_tree(ours: Value, where_: &str) -> Value {
        let other = json!({"id": 9, "type": "con", "pid": 77, "app_id": "foot"});
        let mut tiled = vec![other];
        let mut floating = vec![];
        let mut stowed = vec![];
        match where_ {
            "tiled" => tiled.push(ours),
            "floating" => floating.push(ours),
            _ => stowed.push(ours),
        }
        json!({"id": 1, "type": "root", "nodes": [
            {"id": 2, "type": "output", "name": "__i3", "nodes": [
                {"id": 3, "type": "workspace", "name": "__i3_scratch", "nodes": [],
                 "floating_nodes": stowed}]},
            {"id": 4, "type": "output", "name": "HEADLESS-1", "nodes": [
                {"id": 5, "type": "workspace", "name": "1", "nodes": tiled,
                 "floating_nodes": floating}]}]})
    }

    #[test]
    fn footplate_s_window_is_found_by_its_process_or_its_x11_window() {
        let ours = || json!({"id": 12, "type": "con", "pid": 4242, "app_id": "footplate"});
        let found = |where_, window| find(&sway_tree(ours(), where_), 4242, window);
        assert_eq!(
            found("tiled", None),
            Some(Found {
                id: 12,
                floating: false,
                stowed: false
            })
        );
        assert_eq!(
            found("floating", None),
            Some(Found {
                id: 12,
                floating: true,
                stowed: false
            })
        );
        // Hidden in the scratchpad, it floats there too.
        assert_eq!(
            found("stowed", None),
            Some(Found {
                id: 12,
                floating: true,
                stowed: true
            })
        );
        // Another process's window is not footplate's.
        assert_eq!(find(&sway_tree(ours(), "tiled"), 1, None), None);

        // i3 names no process: the X11 window is footplate's, held in a
        // floating container where it floats.
        let i3 = |held: Value| {
            json!({"id": 1, "type": "root", "nodes": [
                {"id": 4, "type": "output", "name": "DP-1", "nodes": [
                    {"id": 6, "type": "con", "name": "content", "nodes": [
                        {"id": 5, "type": "workspace", "name": "1", "nodes": [],
                         "floating_nodes": [held]}]}]}]})
        };
        let window = json!({"id": 30, "type": "con", "window": 6291459});
        let held = json!({"id": 31, "type": "floating_con", "nodes": [window]});
        assert_eq!(
            find(&i3(held), 4242, Some(6291459)),
            Some(Found {
                id: 30,
                floating: true,
                stowed: false
            })
        );
        assert_eq!(find(&i3(json!({})), 4242, Some(6291459)), None);
    }

    #[test]
    fn the_window_goes_to_the_scratchpad_and_comes_back_as_it_stood() {
        assert_eq!(stow_words(12), "[con_id=12] move scratchpad");
        let found = Found {
            id: 12,
            floating: true,
            stowed: true,
        };
        // Shown from the scratchpad it floats: one that was tiled is tiled
        // again, which takes it out of the scratchpad.
        assert_eq!(
            show_words(found, false),
            "[con_id=12] scratchpad show, floating disable"
        );
        assert_eq!(show_words(found, true), "[con_id=12] scratchpad show");
        assert!(succeeded(&json!([{"success": true}, {"success": true}])));
        assert!(!succeeded(
            &json!([{"success": true}, {"success": false, "error": "no"}])
        ));
        assert!(!succeeded(&json!([])));
        assert!(!succeeded(&json!({"success": true})));
    }

    /// A stand-in sway on a socket of its own: it answers GET_TREE with the
    /// tree as its commands left it, and RUN_COMMAND with success, and keeps
    /// each command it was sent.
    #[cfg(unix)]
    fn stand_in(
        path: &std::path::Path,
        tree: Value,
    ) -> std::sync::Arc<std::sync::Mutex<(Value, Vec<String>)>> {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixListener;
        use std::sync::{Arc, Mutex};

        let listener = UnixListener::bind(path).unwrap();
        let state = Arc::new(Mutex::new((tree, Vec::new())));
        let kept = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut head = [0; HEADER];
                if stream.read_exact(&mut head).is_err() {
                    continue;
                }
                let (length, kind) = header(&head).unwrap();
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                let mut state = kept.lock().unwrap();
                let answer = if kind == GET_TREE {
                    state.0.clone()
                } else {
                    let command = String::from_utf8(body).unwrap();
                    let stowed = command.ends_with("move scratchpad");
                    let ours = json!({"id": 12, "type": "con", "pid": 4242});
                    state.0 = sway_tree(ours, if stowed { "stowed" } else { "tiled" });
                    state.1.push(command);
                    json!([{"success": true}])
                };
                let answer = serde_json::to_vec(&answer).unwrap();
                stream.write_all(&frame(kind, &answer)).unwrap();
            }
        });
        state
    }

    #[cfg(unix)]
    #[test]
    fn a_stowed_window_is_shown_once_and_one_shown_already_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("sway-ipc.sock");
        let ours = json!({"id": 12, "type": "con", "pid": 4242});
        let sway = stand_in(&socket, sway_tree(ours, "tiled"));
        let commands = || sway.lock().unwrap().1.clone();

        let stowed = stow(&socket, 4242, None).unwrap();
        assert_eq!(stowed, Stowed { floating: false });
        assert_eq!(commands(), ["[con_id=12] move scratchpad"]);
        assert!(show(&socket, 4242, None, stowed).unwrap());
        assert_eq!(
            commands()[1..],
            ["[con_id=12] scratchpad show, floating disable"]
        );
        // Out of the scratchpad, a show again sends nothing: scratchpad show
        // would hide it.
        assert!(!show(&socket, 4242, None, stowed).unwrap());
        assert_eq!(commands().len(), 2);
        // Another process has no window here to stow, and nothing is sent.
        assert!(stow(&socket, 1, None).is_err());
        assert_eq!(commands().len(), 2);
        // No sway at all is an error, not a wait.
        assert!(stow(&dir.path().join("none.sock"), 4242, None).is_err());
    }
}
