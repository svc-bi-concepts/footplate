//! The system's unlock in front of a weighty approval, before the window
//! sends `weighed`: on a Mac Touch ID, a paired watch or the login
//! password, through LocalAuthentication; on Linux the desktop's own
//! password or fingerprint prompt, through polkit and footplate's action
//! (`assets/linux/dev.yardr.footplate.policy`). One gate per approval,
//! with no reuse window: a hand pressing through twenty cards stops at
//! each weighty one.
//!
//! The reasons, and what footplate says to polkit, are plain functions,
//! tested on any system. Whether the system offers the gate
//! ([`available`]) and asking it ([`evaluate`]) are the system's: macOS
//! and Linux, and nowhere else (Windows has none yet). Where there is no
//! gate the card asks the ask's number back instead, as a terminal does,
//! and sends `weighed` where the number matches.

/// What the system shows with its prompt for a run ask's approval: what
/// is approved, and in which yard. Never empty: the call throws on an
/// empty reason.
pub fn approve_reason(command: &str, yard: &str) -> String {
    match command.is_empty() {
        true => format!("approve in {yard}"),
        false => format!("approve {command} in {yard}"),
    }
}

/// What the system shows with its prompt for a secret ask's giving: the
/// names, and in which yard.
pub fn give_reason(names: &[String], yard: &str) -> String {
    match names.is_empty() {
        true => format!("give the secret in {yard}"),
        false => format!("give {} in {yard}", names.join(", ")),
    }
}

/// What the system shows with its prompt for a change to a stage file:
/// the stage, and in which yard. A save and a restore of the prior text
/// are both the change.
pub fn stage_file_reason(stage: &str, yard: &str) -> String {
    match stage.is_empty() {
        true => format!("change a stage file in {yard}"),
        false => format!("change the stage file of {stage} in {yard}"),
    }
}

/// What the system shows with its prompt for a change to a prompt: whose it
/// is (`kind` is `group` or `crew`, as the window says them), and in which
/// yard.
pub fn prompt_reason(kind: &str, name: &str, yard: &str) -> String {
    match name.is_empty() {
        true => format!("change a prompt in {yard}"),
        false => format!("change the prompt of {kind} {name} in {yard}"),
    }
}

/// What the system shows with its prompt for copying a depot's repository
/// flows into the yard: the depot, and in which yard.
pub fn copy_flows_reason(depot: &str, yard: &str) -> String {
    match depot.is_empty() {
        true => format!("copy repository flows into {yard}"),
        false => format!("copy the repository flows of {depot} into {yard}"),
    }
}

/// What the system shows with its prompt for a save of a repository flow's
/// stage file, which copies the depot's repository flows into the yard first:
/// one unlock for both changes, so it names both, the copy and the stage, and
/// in which yard.
pub fn copy_and_save_reason(stage: &str, depot: &str, yard: &str) -> String {
    match (stage.is_empty(), depot.is_empty()) {
        (false, false) => format!(
            "copy the repository flows of {depot} and change the stage file of {stage} in {yard}"
        ),
        _ => format!("copy repository flows and change a stage file in {yard}"),
    }
}

/// Whether the system offers the gate: macOS with a policy the person
/// can pass, Linux with polkit answering and footplate's action
/// installed, nothing elsewhere. Asked where a weighty card is drawn, and
/// where its control goes; it shows nothing of its own.
pub fn available() -> bool {
    #[cfg(target_os = "macos")]
    {
        mac::can_evaluate()
    }
    #[cfg(target_os = "linux")]
    {
        linux::available()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        false
    }
}

/// A prompt of the system's that stands until the person has answered it.
pub struct Prompt {
    /// What they answered: true where they passed it.
    pub answer: async_channel::Receiver<bool>,
    close: Box<dyn FnOnce()>,
}

impl Prompt {
    /// The prompt whose answer comes on `answer`, and which `close` takes
    /// off the screen.
    pub fn new(answer: async_channel::Receiver<bool>, close: impl FnOnce() + 'static) -> Self {
        Prompt {
            answer,
            close: Box::new(close),
        }
    }

    /// Takes the prompt off the screen: left there it would be answered for
    /// nothing, and one of polkit's agents takes no second prompt while the
    /// first stands. One who was answering it at that moment may have passed it
    /// all the same, so whoever closes it takes no answer of it either.
    pub fn close(self) {
        (self.close)()
    }
}

/// Asks the system: answers true where the person passed, false where
/// they cancelled or failed. Never blocks the window: the answer comes
/// on the receiver, from whatever queue the system answers on. An empty
/// reason answers false without asking: the call throws on one.
pub fn evaluate(reason: &str) -> Prompt {
    let refused = || {
        let (tell, told) = async_channel::bounded(1);
        let _ = tell.try_send(false);
        Prompt::new(told, || ())
    };
    if reason.is_empty() {
        return refused();
    }
    #[cfg(target_os = "macos")]
    {
        mac::evaluate(reason)
    }
    #[cfg(target_os = "linux")]
    {
        linux::evaluate(reason)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        // No gate: refused, as a cancel is. Unreached, since
        // `available` is false wherever this builds.
        let _ = reason;
        refused()
    }
}

/// footplate's polkit action, as `assets/linux/dev.yardr.footplate.policy`
/// declares it: the person's own password, in an active session only.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ACTION: &str = "dev.yardr.footplate.approve";

/// How long the answer of whether polkit offers the gate holds before it
/// is asked again: long enough that drawing a card asks the bus nothing,
/// short enough that an action installed while footplate runs is found.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const PROBE_HOLDS: std::time::Duration = std::time::Duration::from_secs(30);

/// The process polkit is asked about: footplate itself. polkit holds the
/// pid to its start time and uid, so a pid reused by another process
/// passes nothing.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, PartialEq)]
struct Subject {
    pid: u32,
    start_time: u64,
    uid: u32,
}

/// The process details polkit checks, kept pure so their shape is tested
/// on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn process_subject(pid: u32, start_time: u64, uid: u32) -> Subject {
    Subject {
        pid,
        start_time,
        uid,
    }
}

/// A process's start time, in clock ticks since boot, from its
/// `/proc/<pid>/stat`: the 22nd field. The name, the 2nd, is in
/// parentheses and may hold spaces and parentheses itself, so the fields
/// are counted from the last `)`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn start_time(stat: &str) -> Option<u64> {
    let (_, rest) = stat.rsplit_once(')')?;
    // The fields after the name start at the 3rd: the 22nd is the 20th.
    rest.split_whitespace().nth(19)?.parse().ok()
}

/// What footplate passes polkit beside the action. The reason would be
/// `polkit.message`, the prompt's words, but polkit fails a check that
/// carries details from a caller not trusted with them (uid 0): there
/// the details are empty, and the prompt says the action file's message.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn details(reason: &str, uid: u32) -> Vec<(&'static str, String)> {
    match uid {
        0 => vec![("polkit.message", reason.to_string())],
        _ => vec![],
    }
}

/// Whether polkit's answer, asked without a prompt, offers the gate: the
/// person passes already (a rule of the system's says yes), or a prompt
/// would ask them. Neither is a session the action refuses, an inactive
/// one: a prompt there could pass nothing.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn offered(authorized: bool, challenge: bool) -> bool {
    authorized || challenge
}

#[cfg(target_os = "linux")]
mod linux {
    //! polkit on the system bus, through zbus. Each call runs on a thread
    //! of its own: the window is never held for the bus, nor for a prompt.

    use super::{ACTION, PROBE_HOLDS, Subject, details, offered, process_subject, start_time};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::{Duration, Instant};
    use zbus::zvariant::Value;

    /// How long drawing a card waits for polkit's first answer, which
    /// takes milliseconds where polkit runs. Where it is slower the card
    /// asks for the number until the answer comes.
    const FIRST_WAIT: Duration = Duration::from_millis(250);

    /// The flag that lets polkit prompt: CheckAuthorization's
    /// AllowUserInteraction.
    const ALLOW_USER_INTERACTION: u32 = 1;

    /// polkit's last answer of whether it offers the gate, when it was
    /// given, whether a thread is asking it now, and whether a card has
    /// waited for the first answer already: one that never comes holds
    /// the window once, not on every frame.
    struct Probe {
        offered: Option<bool>,
        at: Option<Instant>,
        asking: bool,
        waited: bool,
    }

    static PROBE: Mutex<Probe> = Mutex::new(Probe {
        offered: None,
        at: None,
        asking: false,
        waited: false,
    });
    static ANSWERED: Condvar = Condvar::new();

    /// The last answer, asked again on a thread where it is older than
    /// [`PROBE_HOLDS`]. Drawing a card asks this each frame: the bus is
    /// asked from here at most once in that time.
    pub(super) fn available() -> bool {
        let Ok(mut probe) = PROBE.lock() else {
            return false;
        };
        let stale = probe.at.is_none_or(|at| at.elapsed() >= PROBE_HOLDS);
        if stale && !probe.asking {
            probe.asking = true;
            std::thread::spawn(|| {
                let answer = async_io::block_on(ask_offered()).unwrap_or(false);
                if let Ok(mut probe) = PROBE.lock() {
                    probe.offered = Some(answer);
                    probe.at = Some(Instant::now());
                    probe.asking = false;
                }
                ANSWERED.notify_all();
            });
        }
        if probe.offered.is_none() && !probe.waited {
            probe.waited = true;
            probe = match ANSWERED.wait_timeout_while(probe, FIRST_WAIT, |p| p.offered.is_none()) {
                Ok((probe, _)) => probe,
                Err(_) => return false,
            };
        }
        probe.offered.unwrap_or(false)
    }

    /// The number of the next prompt, which polkit knows it by to take it back.
    static NEXT: AtomicU64 = AtomicU64::new(1);

    /// How often and how long apart a prompt is taken back where polkit does
    /// not know of it yet: the call that asks for it is on its way then.
    const CLOSE_TRIES: u32 = 10;
    const CLOSE_AGAIN: Duration = Duration::from_millis(100);

    /// A check whose prompt stands: the connection it was made on, which alone
    /// may take it back, and whether it was taken back before there was one.
    #[derive(Default)]
    struct Standing {
        connection: Option<zbus::Connection>,
        closed: bool,
    }

    pub(super) fn evaluate(reason: &str) -> super::Prompt {
        stands(reason, || async_io::block_on(zbus::Connection::system()))
    }

    /// The prompt for `reason`, asked of the polkit that `connect` reaches.
    pub(super) fn stands(
        reason: &str,
        connect: impl FnOnce() -> zbus::Result<zbus::Connection> + Send + 'static,
    ) -> super::Prompt {
        let (tell, told) = async_channel::bounded(1);
        let reason = reason.to_string();
        let id = format!("footplate-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let standing = Arc::new(Mutex::new(Standing::default()));
        let (asked, named) = (standing.clone(), id.clone());
        std::thread::spawn(move || {
            let passed = connect().and_then(|connection| {
                if let Ok(mut standing) = asked.lock() {
                    if standing.closed {
                        return Ok(false);
                    }
                    standing.connection = Some(connection.clone());
                }
                let flags = ALLOW_USER_INTERACTION;
                let (authorized, _) =
                    async_io::block_on(check(&connection, &reason, flags, &named))?;
                Ok(authorized)
            });
            let _ = tell.try_send(passed.unwrap_or(false));
        });
        super::Prompt::new(told, move || {
            let connection = match standing.lock() {
                Ok(mut standing) => {
                    standing.closed = true;
                    standing.connection.take()
                }
                Err(_) => None,
            };
            let Some(connection) = connection else {
                return;
            };
            std::thread::spawn(move || {
                for _ in 0..CLOSE_TRIES {
                    if async_io::block_on(take_back(&connection, &id)).is_ok() {
                        return;
                    }
                    std::thread::sleep(CLOSE_AGAIN);
                }
            });
        })
    }

    /// Asked without a prompt: an action polkit does not have is an
    /// error, and so is a bus or a polkit that is not there.
    async fn ask_offered() -> zbus::Result<bool> {
        let connection = zbus::Connection::system().await?;
        let (authorized, challenge) = check(&connection, "", 0, "").await?;
        Ok(offered(authorized, challenge))
    }

    /// CancelCheckAuthorization: polkit has its agent take the prompt of the
    /// check `id` away, and that check ends in an error.
    async fn take_back(connection: &zbus::Connection, id: &str) -> zbus::Result<()> {
        connection
            .call_method(
                Some("org.freedesktop.PolicyKit1"),
                "/org/freedesktop/PolicyKit1/Authority",
                Some("org.freedesktop.PolicyKit1.Authority"),
                "CancelCheckAuthorization",
                &(id,),
            )
            .await?;
        Ok(())
    }

    /// CheckAuthorization of footplate's action for footplate itself:
    /// whether the person passed, and whether a prompt would ask them.
    /// With AllowUserInteraction it answers once the prompt is done with,
    /// passed, failed or cancelled; `id` is what it is taken back by, none
    /// where it is not.
    async fn check(
        connection: &zbus::Connection,
        reason: &str,
        flags: u32,
        id: &str,
    ) -> zbus::Result<(bool, bool)> {
        let me = subject()?;
        let mut kind = HashMap::new();
        kind.insert("pid", Value::from(me.pid));
        kind.insert("start-time", Value::from(me.start_time));
        // polkit reads the uid as int32.
        kind.insert("uid", Value::from(me.uid as i32));
        let details: HashMap<&str, String> = details(reason, me.uid).into_iter().collect();
        let reply = connection
            .call_method(
                Some("org.freedesktop.PolicyKit1"),
                "/org/freedesktop/PolicyKit1/Authority",
                Some("org.freedesktop.PolicyKit1.Authority"),
                "CheckAuthorization",
                &(("unix-process", kind), ACTION, details, flags, id),
            )
            .await?;
        let (authorized, challenge, _): (bool, bool, HashMap<String, String>) =
            reply.body().deserialize()?;
        Ok((authorized, challenge))
    }

    fn subject() -> zbus::Result<Subject> {
        let stat = std::fs::read_to_string("/proc/self/stat")
            .map_err(|e| zbus::Error::Failure(e.to_string()))?;
        let start_time = start_time(&stat)
            .ok_or_else(|| zbus::Error::Failure("no start time in /proc/self/stat".into()))?;
        // SAFETY: getuid takes nothing and cannot fail.
        let uid = unsafe { libc::getuid() };
        Ok(process_subject(std::process::id(), start_time, uid))
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::Bool;
    use objc2::{AllocAnyThread, msg_send};
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};

    /// Whether the person can pass the device owner's policy: Touch ID,
    /// a paired watch or the login password, whichever the Mac offers.
    pub(super) fn can_evaluate() -> bool {
        let context: Retained<LAContext> = context();
        // SAFETY: the context is valid and the policy is one the
        // framework names; the call throws none.
        unsafe {
            context
                .canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication)
                .is_ok()
        }
    }

    pub(super) fn evaluate(reason: &str) -> super::Prompt {
        let (tell, told) = async_channel::bounded(1);
        let context: Retained<LAContext> = context();
        // Held until the answer: without a strong reference the context
        // is released and the evaluation cancelled with it.
        let held = context.clone();
        let answered = RcBlock::new(move |passed: Bool, _error: *mut NSError| {
            let _ = &held;
            let _ = tell.try_send(passed.as_bool());
        });
        // SAFETY: the reason is checked non-empty by the caller, and the
        // block is sendable: it holds a channel's sender and a retained
        // context alone, and the framework copies it for its own queue.
        unsafe {
            context.evaluatePolicy_localizedReason_reply(
                LAPolicy::DeviceOwnerAuthentication,
                &NSString::from_str(reason),
                &answered,
            )
        };
        super::Prompt::new(told, move || {
            // SAFETY: the context is valid. The framework ends its prompt and
            // answers the block with a refusal; one that is over is left as
            // it is.
            unsafe { context.invalidate() }
        })
    }

    fn context() -> Retained<LAContext> {
        // SAFETY: NSObject's init, on a context just allocated.
        unsafe { msg_send![LAContext::alloc(), init] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_s_prompt_names_what_is_approved_and_in_which_yard() {
        assert_eq!(
            approve_reason("yardr peer allow airy --mail-limit 300", "plantime"),
            "approve yardr peer allow airy --mail-limit 300 in plantime"
        );
        assert_eq!(
            give_reason(&["BOOKS_TOKEN".to_string()], "plantime"),
            "give BOOKS_TOKEN in plantime"
        );
        assert_eq!(
            give_reason(
                &[
                    "LEDGER_TOKEN".to_string(),
                    "LEDGER_UPDATE_TOKEN".to_string()
                ],
                "south"
            ),
            "give LEDGER_TOKEN, LEDGER_UPDATE_TOKEN in south"
        );
        // Never empty: the call throws on an empty reason.
        assert_eq!(approve_reason("", "plantime"), "approve in plantime");
        assert_eq!(give_reason(&[], "plantime"), "give the secret in plantime");
        // A stage file's change, a prompt's and a repository flow's copy are
        // named the same way, and are never empty either.
        assert_eq!(
            stage_file_reason("review", "plantime"),
            "change the stage file of review in plantime"
        );
        assert_eq!(
            stage_file_reason("", "plantime"),
            "change a stage file in plantime"
        );
        assert_eq!(
            prompt_reason("group", "builders", "plantime"),
            "change the prompt of group builders in plantime"
        );
        assert_eq!(
            prompt_reason("crew", "yardmaster", "plantime"),
            "change the prompt of crew yardmaster in plantime"
        );
        assert_eq!(
            prompt_reason("group", "", "plantime"),
            "change a prompt in plantime"
        );
        assert_eq!(
            copy_flows_reason("yardr", "plantime"),
            "copy the repository flows of yardr into plantime"
        );
        assert_eq!(
            copy_flows_reason("", "plantime"),
            "copy repository flows into plantime"
        );
        // One unlock for a save that copies first names both changes, and
        // is never empty either.
        assert_eq!(
            copy_and_save_reason("review", "yardr", "plantime"),
            "copy the repository flows of yardr and change the stage file of review in plantime"
        );
        for (stage, depot) in [("", "yardr"), ("review", ""), ("", "")] {
            assert_eq!(
                copy_and_save_reason(stage, depot, "plantime"),
                "copy repository flows and change a stage file in plantime"
            );
        }
    }

    #[test]
    fn polkit_is_asked_about_footplate_itself() {
        // A name with spaces and parentheses of its own: the fields are
        // counted from the last parenthesis.
        let stat = "4242 (foot (plate) x) S 1 4242 4242 0 -1 4194560 2711 0 0 0 \
                    12 5 0 0 20 0 9 0 873451 1210000000 9000 18446744073709551615";
        assert_eq!(start_time(stat), Some(873451));
        assert_eq!(start_time("4242 (footplate) S 1 2 3"), None);
        assert_eq!(start_time("no name here"), None);
        assert_eq!(
            process_subject(4242, 873451, 501),
            Subject {
                pid: 4242,
                start_time: 873451,
                uid: 501,
            }
        );
        assert_eq!(ACTION, "dev.yardr.footplate.approve");
    }

    #[test]
    fn polkit_takes_the_reason_only_from_a_trusted_caller() {
        let reason = approve_reason("yardr peer allow airy", "plantime");
        // A person's footplate passes no details: polkit fails the check
        // otherwise, and its prompt says the action file's message.
        assert_eq!(details(&reason, 501), vec![]);
        assert_eq!(
            details(&reason, 0),
            vec![(
                "polkit.message",
                "approve yardr peer allow airy in plantime".to_string()
            )]
        );
    }

    #[test]
    fn polkit_offers_the_gate_where_it_passes_or_would_prompt() {
        assert!(offered(false, true));
        assert!(offered(true, false));
        // An inactive session, which the action refuses outright.
        assert!(!offered(false, false));
    }

    /// A polkit that prompts for ever, unless its check is taken back.
    #[cfg(target_os = "linux")]
    struct Prompts {
        asked: std::sync::mpsc::Sender<String>,
        taken_back: std::sync::mpsc::Sender<String>,
        ends: async_channel::Receiver<()>,
        end: async_channel::Sender<()>,
    }

    #[cfg(target_os = "linux")]
    #[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
    impl Prompts {
        async fn check_authorization(
            &self,
            _subject: (
                String,
                std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
            ),
            action: String,
            _details: std::collections::HashMap<String, String>,
            flags: u32,
            id: String,
        ) -> zbus::fdo::Result<(bool, bool, std::collections::HashMap<String, String>)> {
            assert_eq!((action.as_str(), flags), (ACTION, 1));
            self.asked.send(id).unwrap();
            let _ = self.ends.recv().await;
            Err(zbus::fdo::Error::Failed("cancelled".into()))
        }

        async fn cancel_check_authorization(&self, id: String) {
            self.taken_back.send(id).unwrap();
            let _ = self.end.send(()).await;
        }
    }

    /// polkit's prompt is taken away by the name it was asked for by, on the
    /// connection it was asked on, and says then that nobody passed it. One
    /// that is closed before the bus is reached is never asked for.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_prompt_of_polkit_s_that_is_closed_goes_away() {
        use std::time::Duration;
        let within = Duration::from_secs(20);
        let (asked, was_asked) = std::sync::mpsc::channel();
        let (taken_back, was_taken_back) = std::sync::mpsc::channel();
        let (end, ends) = async_channel::unbounded();
        let (theirs, ours) = std::os::unix::net::UnixStream::pair().unwrap();
        let (reach, reached) = std::sync::mpsc::channel();
        let prompt = linux::stands("approve in plantime", move || {
            let client = zbus::connection::Builder::async_io_unix_stream(ours).p2p();
            let connection = async_io::block_on(client.build())?;
            reach.send(connection.clone()).unwrap();
            Ok(connection)
        });
        let polkit = async_io::block_on(
            zbus::connection::Builder::async_io_unix_stream(theirs)
                .server(zbus::Guid::generate())
                .unwrap()
                .p2p()
                .serve_at(
                    "/org/freedesktop/PolicyKit1/Authority",
                    Prompts {
                        asked,
                        taken_back,
                        ends,
                        end,
                    },
                )
                .unwrap()
                .build(),
        )
        .unwrap();
        let id = was_asked.recv_timeout(within).unwrap();
        assert!(!id.is_empty(), "none is one that nothing takes back");
        assert!(prompt.answer.try_recv().is_err(), "it stands");
        let answer = prompt.answer.clone();
        prompt.close();
        assert_eq!(was_taken_back.recv_timeout(within).unwrap(), id);
        assert_eq!(async_io::block_on(answer.recv()), Ok(false));

        let connection = reached.recv_timeout(within).unwrap();
        let (go, gone) = std::sync::mpsc::channel();
        let prompt = linux::stands("approve in plantime", move || {
            gone.recv().unwrap();
            Ok(connection)
        });
        let answer = prompt.answer.clone();
        prompt.close();
        go.send(()).unwrap();
        assert_eq!(async_io::block_on(answer.recv()), Ok(false));
        assert!(was_asked.try_recv().is_err());
        drop(polkit);
    }

    /// Needs Linux with polkit on the system bus, so ignored: run by hand
    /// as `FOOTPLATE_POLKIT=<answer> cargo test -- --ignored
    /// polkit_answers`, where the answer is what the system is set to
    /// give: `absent` (no action installed), `pass` or `refuse` (the
    /// action installed, and a rule of polkit's saying yes or no to it).
    /// A prompt of the desktop's is no part of it: that is tried by hand.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn polkit_answers() {
        let expected = std::env::var("FOOTPLATE_POLKIT").expect("FOOTPLATE_POLKIT is set");
        let passed = async_io::block_on(evaluate("approve in plantime").answer.recv()).unwrap();
        match expected.as_str() {
            "absent" | "refuse" => {
                assert!(!available());
                assert!(!passed);
            }
            "pass" => {
                assert!(available());
                assert!(passed);
            }
            other => panic!("FOOTPLATE_POLKIT={other}: absent, pass or refuse"),
        }
    }
}
