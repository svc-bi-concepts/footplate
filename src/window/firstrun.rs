//! "Set up a yard here": the first run of a yard on this machine, from no
//! yard to talking with the yardmaster, with no terminal. It begins where
//! the window asks where the yard runs (welcome.rs), and each of its steps
//! is a command of the yardr on this machine (setup.rs): what yardr answers
//! is what is shown, in yardr's words where it refuses.
//!
//! The press on "Make a yard here" is the yes to what a yard needs: yardr
//! is found or installed (fetch.rs), and herdr is fetched where `yardr doctor
//! --json` names a file for it, said in lines under that button's row. Then
//! one screen (3 of 3) lists the agents, those on
//! this computer first: a person signs in to one or more, led by `yardr
//! harness login --json`, and installs others from their rows. "Go on"
//! creates the yard (`yardr init`) on the agent that runs the yardmaster,
//! with nothing asked: its names, its style and its model are the defaults;
//! it starts it (`yardr up`), and the window opens the yardmaster's
//! conversation, where the first work is handed over. A home that has a yard
//! already, which is stopped, is asked for nothing but its start.

use std::any::Any;
use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, AnyWindowHandle, App, ClickEvent, ClipboardItem, Context, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, MouseButton, SharedString, Task, Window, div, prelude::*,
    px, rems,
};
use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState},
    kbd::Kbd,
    link::Link,
};

use super::GoOn;
use super::providers::{meta_line, step_lamps, turning};
use super::ui::{input as kit_input, kit_link, mono_words, set_input_value, text_measured};
use super::{RADIUS_CONTROL, keys};
use crate::audio::Input;
use crate::feedback::Project;
use crate::fetch::{self, Machine};
use crate::model::YARDMASTER;
use crate::select::{self, Selection};
use crate::setup::{self, Doctor, Form, Item, Login, Need, Page, Yardr};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, TYPE_QUESTION, TYPE_SECTION};
use crate::titlebar::{self, Gesture};
use crate::update::Checks;
use crate::voice::{Mic, Queue, Start, Update};

/// Gives the yardr to run: where it is, and what there is to say of it
/// where the one an older footplate kept could not be moved. In a sentence,
/// why there is none.
pub type Finds = Arc<dyn Fn() -> Result<(PathBuf, Option<String>), String> + Send + Sync>;

/// Runs yardr's installer, sending what it prints as it goes, and gives the
/// yardr it left. In a sentence, why there is none.
pub type Installs =
    Arc<dyn Fn(Option<async_channel::Sender<String>>) -> Result<PathBuf, String> + Send + Sync>;

/// Asks the system for a program: in a sentence, why it could not.
pub type Asks = dyn Fn() -> Result<(), String> + Send + Sync;

/// Opens a page on the web in the person's browser.
pub type Opens = Rc<dyn Fn(&str, &mut App)>;

/// What the window does for a gesture on its top strip: moves, or zooms.
pub type Strip = Rc<dyn Fn(Gesture, &mut Window, &mut App)>;

/// Starts a voice session ([`voice::start_session`]): whether voice is on,
/// the settings' file, whom the conversation is with, the voice that speaks
/// (empty is the provider's own), and where the session tells its updates.
pub type Starts = Rc<dyn Fn(bool, Option<&Path>, &str, &str, mpsc::Sender<Update>) -> Start>;

/// Opens the microphone and the speaker for a session ([`crate::audio::open`]):
/// the microphone's frames go to the session, the speaker plays its queue.
/// The microphone is the one the settings keep the id of, empty for the
/// system's default. What it gives is held while the devices stand open, and
/// closes them when it is dropped; in a sentence, why there are none. It may
/// wait for a person (a Mac asks for the microphone's consent), so it is no
/// call for the window's thread.
pub type Plugs =
    Arc<dyn Fn(Mic, Arc<Mutex<Queue>>, &str) -> Result<Box<dyn Any + Send>, String> + Send + Sync>;

/// Lists the microphones the machine has ([`crate::audio::inputs`]), for the
/// Voice settings to offer. It asks the host, which may be slow to answer, so
/// it is no call for the window's thread.
pub type Lists = Arc<dyn Fn() -> Vec<Input> + Send + Sync>;

/// The time, for the minutes a session has stood and for how long nobody has
/// spoken in it.
pub type Clock = Rc<dyn Fn() -> Instant>;

/// Whether the window is out of view: footplate is hidden, or its window is
/// minimized.
pub type Hidden = Rc<dyn Fn() -> bool>;

/// What the first run, the window's top strip, its Feedback form, its voice
/// session and its saved pictures reach outside the window with. A test has
/// a stand-in for each.
#[derive(Clone)]
pub struct Means {
    pub yardr: Finds,
    pub install: Installs,
    /// What yardr is looked for by, and where a program that is fetched
    /// goes: the person's home, and footplate's own directory for programs.
    pub machine: Machine,
    pub open: Opens,
    /// The edge the account is signed in at.
    pub edge: String,
    /// Asks for git where a machine has none: Apple's own installer, which
    /// a Mac has. None elsewhere, and in a test.
    pub git: Option<Arc<Asks>>,
    /// Where the window's content reaches up into its title bar, as on a
    /// Mac, what the window does for a gesture on its top strip. None where
    /// the desktop draws a title bar above the window, and in a test, whose
    /// window has none.
    pub titlebar: Option<Strip>,
    /// Where feedback goes, if it is offered: yardr's PostHog project, none
    /// while its survey is. A form is never offered that sends nowhere.
    pub feedback: Option<Project>,
    /// How a voice session is started, what it hears and speaks through, the
    /// time it keeps, and whether the window is out of view. A test starts its
    /// sessions against a stand-in for OpenAI's socket, with stand-in devices.
    pub voice: Starts,
    pub devices: Plugs,
    pub inputs: Lists,
    pub now: Clock,
    pub hidden: Hidden,
    /// When the window last had a frame, as a standing voice session keeps
    /// it (`Footplate::watch_frames`): a Wayland compositor tells a client
    /// nothing of a window out of view, only that it sends it no frames, and
    /// `hidden` reads this for that.
    pub frame: Rc<Cell<Instant>>,
    /// The folder a picture is saved into: the person's Downloads, none
    /// where this machine names no place for one.
    pub downloads: Option<PathBuf>,
    /// The programs a film is played with here, looked for at each Play, so
    /// that one installed meanwhile is found: none in a test that stands in
    /// for none.
    pub films: Rc<dyn Fn() -> Option<crate::film::Tools>>,
    /// What draws a kept page in the Pages pane here: the system's web
    /// view where its build is proved, else why not. Asked when the pane
    /// draws, since the Mac's answer loads WebKit; a test has none, as
    /// Linux, unless it stands one in.
    pub web: Rc<dyn Fn() -> super::pages::Engine>,
    /// How the window learns that a newer footplate is out.
    pub updates: Checks,
}

impl Means {
    /// This machine's.
    pub fn real() -> Means {
        // Tests look at no machine, and fetch nothing: a test that reaches
        // out for yardr stands in for it.
        #[cfg(not(test))]
        let machine = Machine::here();
        #[cfg(test)]
        let machine = Machine::default();
        let frame = Rc::new(Cell::new(Instant::now()));
        Means {
            films: match cfg!(test) {
                true => Rc::new(|| None),
                false => {
                    let path = machine.path.clone();
                    Rc::new(move || crate::film::Tools::here(&path))
                }
            },
            yardr: {
                let machine = machine.clone();
                Arc::new(move || machine.yardr())
            },
            install: {
                let machine = machine.clone();
                Arc::new(move |progress| machine.install(progress))
            },
            machine,
            open: Rc::new(|url, cx| cx.open_url(url)),
            // Tests sign in nowhere: a test that does stands in an edge.
            #[cfg(not(test))]
            edge: setup::EDGE.to_string(),
            #[cfg(test)]
            edge: String::new(),
            git: (cfg!(target_os = "macos") && !cfg!(test))
                .then(|| Arc::new(setup::apple_tools) as Arc<Asks>),
            titlebar: (cfg!(target_os = "macos") && !cfg!(test))
                .then(|| Rc::new(titlebar::perform) as Strip),
            // Tests send nothing: a test that sends feedback stands in for
            // PostHog.
            feedback: Project::yardr().filter(|_| !cfg!(test)),
            // Tests reach no OpenAI, and open no microphone: a test that
            // talks stands in for both.
            #[cfg(not(test))]
            voice: Rc::new(crate::voice::start_session),
            #[cfg(test)]
            voice: Rc::new(|_, _, _, _, _| Start::Refused("no voice in a test".to_string())),
            #[cfg(not(test))]
            devices: Arc::new(|mic, speaker, microphone| {
                let devices = crate::audio::open(
                    move |frames| {
                        mic.send(frames);
                    },
                    speaker,
                    microphone,
                )?;
                Ok(Box::new(devices) as Box<dyn Any + Send>)
            }),
            #[cfg(test)]
            devices: Arc::new(|_, _, _| Ok(Box::new(()) as Box<dyn Any + Send>)),
            // A test lists no microphone of its machine: one that picks
            // among them stands in for the list.
            #[cfg(not(test))]
            inputs: Arc::new(crate::audio::inputs),
            #[cfg(test)]
            inputs: Arc::new(Vec::new),
            now: Rc::new(Instant::now),
            #[cfg(not(test))]
            hidden: {
                let frame = frame.clone();
                Rc::new(move || crate::hidden(frame.get()))
            },
            #[cfg(test)]
            hidden: Rc::new(|| false),
            frame,
            // A test saves nowhere on this machine: one that saves stands
            // in a folder of its own.
            #[cfg(not(test))]
            downloads: crate::save::downloads_here(),
            #[cfg(test)]
            downloads: None,
            #[cfg(not(test))]
            // Kept once it stands for the run; a build being checked is
            // asked again, which reads where its check stands.
            web: {
                let here: Rc<std::cell::RefCell<Option<super::pages::Engine>>> = Rc::default();
                Rc::new(move || {
                    #[cfg(debug_assertions)]
                    if let Some(engine) = super::pages::shot_engine() {
                        return engine;
                    }
                    if let Some(engine) = here.borrow().as_ref() {
                        return engine.clone();
                    }
                    let engine = super::pages::engine_here();
                    if engine.settled() {
                        *here.borrow_mut() = Some(engine.clone());
                    }
                    engine
                })
            },
            #[cfg(test)]
            web: Rc::new(|| super::pages::Engine::None),
            updates: Checks::real(),
        }
    }
}

/// Where the first run stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// yardr and herdr are put on this computer, where they are missing.
    Ready,
    /// The person signs in to their agents, and goes on to the yard.
    Agents,
    /// Starting the yard that is there already.
    Start,
}

/// How the first run ended.
pub enum Ended {
    /// The yard runs: the yardmaster, by its name, is whom to talk with, and
    /// where the yard stands with its edge is what the switch shows of it.
    Talking {
        yardmaster: String,
        edge: Result<setup::EdgeStatus, String>,
    },
    /// The person left it. What was made stays as it is.
    Left,
}

/// An agent that is signed in to, as far as the window can know.
struct Signed {
    kind: String,
    /// What its row says of that.
    words: String,
    /// The sign-in was made here, whether or not the agent then answered:
    /// the yard is told of it as it is created. Not of a person's word.
    here: bool,
    /// The sign-in was made here and nothing came of it that did not work:
    /// the row offers no other.
    sure: bool,
}

pub struct FirstRun {
    means: Means,
    /// The yard's directory: where this run's socket is.
    home: PathBuf,
    pub step: Step,
    /// What is underway, in a few words: nothing else is started
    /// meanwhile. An install and a look at the machine from the agents'
    /// screen are not it, since a person signs in beside them.
    pub busy: Option<String>,
    /// What came of the last thing, where it did not come about, or what
    /// there is to know. An agent's own is said at its row (`failed`).
    pub said: Option<String>,
    yardr: Option<Yardr>,
    doctor: Option<Doctor>,
    /// Why the last look at the machine came to nothing.
    unread: Option<String>,
    /// The harnesses that another program answers for while the one
    /// fetched for them stands already: their rows offer no fetch, which
    /// would do nothing. Read with the check.
    shadowed: Vec<String>,
    /// The program that is being put on this computer, and the last line
    /// its installer printed.
    installing: Option<(String, String)>,
    /// herdr was fetched without being asked for again, so that a doctor
    /// that does not find it then is no reason to fetch it for ever.
    fetched: bool,
    /// The home has a yard already, which is not running: nothing of it
    /// is created again, and it is started.
    existing: bool,
    /// The yard as it is created: the defaults, and the harness and its
    /// model once "Go on" is pressed.
    form: Form,
    /// This run created the yard, so that going on starts it and creates
    /// nothing. Doctor is not asked: it says the same of a yard that was
    /// there.
    made: bool,
    /// The agents that are signed in to, in the order they were.
    signed: Vec<Signed>,
    /// The one the person gave the yardmaster to, by kind; else it is the
    /// first of `signed`.
    given: Option<String>,
    /// By kind, why an agent was not installed or signed in to.
    failed: HashMap<String, String>,
    /// The sign-in that is underway, with its agent's kind, what it needs
    /// now, and the page it named, with the code to type there. The field's
    /// text is what the page gave: it goes to yardr and is in the field no
    /// longer.
    login: Option<(String, Login)>,
    need: Option<Need>,
    page: Option<Page>,
    code: Entity<InputState>,
    /// The window's one selection, which its Copy key copies: the code to
    /// type on the page is selected with the mouse, as a card's is.
    selection: Entity<Selection>,
    _leading: Option<Task<()>>,
    /// The look at the machine that is underway: a newer one takes its
    /// place, and so does an install, which looks once it is over.
    _look: Option<Task<()>>,
    /// The automatic re-check's countdown: its stored spawn, the seconds
    /// until it looks again, and the delay the next one waits.
    _again: Option<Task<()>>,
    again_in: Option<u64>,
    again_after: u64,
    focus: FocusHandle,
    /// The window this is drawn in: a field the sign-in asks for has the
    /// keys when it comes, which is with no key or click of its own.
    handle: AnyWindowHandle,
}

/// The first automatic re-check waits this long, in seconds, after a
/// check that leaves something to install by hand; each following one waits
/// twice as long, up to [`AGAIN_CAP`]. Installs take minutes, and the link
/// beside the countdown is the fast path.
const AGAIN_FIRST: u64 = 10;
const AGAIN_CAP: u64 = 120;

impl EventEmitter<Ended> for FirstRun {}

impl Focusable for FirstRun {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FirstRun {
    /// The first run of the yard at `socket`, for the person whose login
    /// is `name`. It starts by looking for yardr.
    pub fn new(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(means, socket, name, selection, handle, window, cx);
        this.find(cx);
        this
    }

    /// The first run posed for the screenshot `state`, with the shot's own
    /// answer of doctor. A debug build's alone, and a unix one's: nothing is
    /// fetched or read, no command runs and no timer ticks.
    #[cfg(all(debug_assertions, unix))]
    #[allow(clippy::too_many_arguments)]
    pub fn shot(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        state: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        use crate::shot::{agents_doctor, linux_doctor, other_doctor, setup_page};
        let mut this = Self::build(means, socket, name, selection, handle, window, cx);
        this.yardr = Some(Yardr {
            program: PathBuf::from("/none"),
            home: None,
            path: Default::default(),
            actor: None,
        });
        this.step = Step::Agents;
        let doctor = match state {
            "setup-blocked" => {
                this.step = Step::Start;
                return this;
            }
            "setup-copy" => {
                this.step = Step::Ready;
                this.said = Some("Copied.".to_string());
                linux_doctor(true)
            }
            "setup-making" => {
                this.step = Step::Ready;
                this.busy = Some(String::new());
                this.installing = Some(("herdr".to_string(), "12.4 of 31.8 MB".to_string()));
                return this;
            }
            "setup-linux" => linux_doctor(false),
            "setup-other" => other_doctor(),
            "setup-agents" => agents_doctor(&[]),
            "setup-agents-gemini" => agents_doctor(&["agy", "gemini"]),
            _ => agents_doctor(&["claude", "codex"]),
        };
        this.shadowed = doctor.shadowed(|_| true);
        this.doctor = Some(doctor);
        this.again_in = this.waits().then_some(7);
        match state {
            "setup-agents-installed" => this.signed_in("claude", "Signed in here", true, true),
            "setup-login" => {
                this.login = Some(("codex".to_string(), Login::posed()));
                this.page = Some(setup_page());
            }
            _ => {}
        }
        this
    }

    /// The first run before it starts, with the yard it would create: its
    /// operator is the person by their login name.
    fn build(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code = cx.new(|cx| InputState::new(window, cx).masked(true));
        cx.subscribe_in(&code, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(
                event,
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                }
            ) {
                this.give_code(window, cx);
            }
        })
        .detach();
        FirstRun {
            means,
            home: socket.parent().map(Path::to_path_buf).unwrap_or_default(),
            step: Step::Ready,
            busy: None,
            said: None,
            yardr: None,
            doctor: None,
            unread: None,
            shadowed: Vec::new(),
            installing: None,
            fetched: false,
            existing: false,
            form: Form {
                operator: setup::operator_name(name),
                yardmaster: YARDMASTER.to_string(),
                style: setup::STYLES[0].0.to_string(),
                ..Form::default()
            },
            made: false,
            signed: Vec::new(),
            given: None,
            failed: HashMap::new(),
            login: None,
            need: None,
            page: None,
            selection: selection.clone(),
            code,
            _leading: None,
            _look: None,
            _again: None,
            again_in: None,
            again_after: AGAIN_FIRST,
            focus: cx.focus_handle(),
            handle,
        }
    }

    /// Does `work` away from the window and hands what it came to to
    /// `then`, with `busy` shown meanwhile. Nothing is started while
    /// something is underway.
    fn work<T: Send + 'static>(
        &mut self,
        busy: &str,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(busy.to_string());
        self.said = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let came = cx.background_executor().spawn(async move { work() }).await;
            this.update(cx, |this, cx| {
                this.busy = None;
                then(this, came, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The yardr on this computer, which is put here where there is none:
    /// "Set up a yard here" was the person's yes to it, and to herdr.
    fn find(&mut self, cx: &mut Context<Self>) {
        let find = self.means.yardr.clone();
        self.work(
            "Looking for yardr on this computer",
            move || find(),
            |this, found, cx| match found {
                Ok((program, note)) => {
                    this.use_yardr(program, cx);
                    this.said = note;
                }
                Err(_) => {
                    let install = this.means.install.clone();
                    this.put(
                        "yardr",
                        move |lines| install(Some(lines)),
                        Self::use_yardr,
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn use_yardr(&mut self, program: PathBuf, cx: &mut Context<Self>) {
        self.yardr = Some(Yardr {
            program,
            home: Some(self.home.clone()),
            path: self.means.machine.path.clone(),
            actor: None,
        });
        self.check(cx);
    }

    /// Puts `program` on this computer by `install`, away from the window,
    /// showing what its installer prints. Where that fails it says why, at
    /// the agent's row for an agent.
    fn put<T: Send + 'static>(
        &mut self,
        program: &str,
        install: impl FnOnce(async_channel::Sender<String>) -> Result<T, String> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        // A look that began before the install knows nothing of it.
        self.stop_looking();
        self._look = None;
        self.installing = Some((program.to_string(), String::new()));
        self.said = None;
        cx.notify();
        let (send, lines) = async_channel::bounded(1);
        let printing = program.to_string();
        cx.spawn(async move |this, cx| {
            while let Ok(line) = lines.recv().await {
                let shown = this.update(cx, |this, cx| {
                    // A line that comes after the install is over is not
                    // the next one's.
                    if let Some((program, printed)) = &mut this.installing
                        && *program == printing
                    {
                        *printed = line;
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    break;
                }
            }
        })
        .detach();
        let program = program.to_string();
        cx.spawn(async move |this, cx| {
            let came = cx
                .background_executor()
                .spawn(async move { install(send) })
                .await;
            this.update(cx, |this, cx| {
                cx.notify();
                match came {
                    // An agent's row says it is being installed until the
                    // look that follows finds it.
                    Ok(came) => then(this, came, cx),
                    Err(why) => {
                        this.installing = None;
                        let agent = this.agent(&program).and_then(|item| item.harness.clone());
                        match agent {
                            Some(kind) => {
                                this.failed.insert(kind, why);
                                this.look_again(cx);
                            }
                            None => this.said = Some(why),
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// What the machine has, as doctor says it. The automatic re-check
    /// stops: this check looks now, and what follows it is scheduled anew.
    /// On the agents' screen it runs beside whatever the person does, and
    /// holds none of it back.
    fn check(&mut self, cx: &mut Context<Self>) {
        let Some(mut yardr) = self.yardr.clone() else {
            return;
        };
        self.stop_looking();
        if self.step == Step::Ready {
            self.busy = Some("Looking at what this computer has".to_string());
            self.said = None;
        }
        cx.notify();
        self._look = Some(cx.spawn(async move |this, cx| {
            let (path, came) = cx
                .background_executor()
                .spawn(async move {
                    // The file a fetch left is asked for here, and not as
                    // the rows are drawn.
                    let came = yardr.needs().map(|doctor| {
                        let shadowed = doctor.shadowed(fetch::stands);
                        (doctor, shadowed)
                    });
                    (yardr.path, came)
                })
                .await;
            this.update(cx, |this, cx| {
                cx.notify();
                // The PATH alone: whom the commands act as may have been
                // settled since the look began.
                if let Some(yardr) = &mut this.yardr {
                    yardr.path = path;
                }
                this.installing = None;
                this.unread = None;
                match came {
                    Ok((doctor, shadowed)) => {
                        this.doctor = Some(doctor);
                        this.shadowed = shadowed;
                    }
                    Err(why) => this.unread = Some(why),
                }
                if this.step == Step::Ready {
                    this.busy = None;
                    this.herdr(cx);
                }
                this.look_again(cx);
            })
            .ok();
        }));
    }

    /// After a look from the first step: herdr is there, and the agents are
    /// next; or it is fetched, once; or it comes by hand, which its row says.
    fn herdr(&mut self, cx: &mut Context<Self>) {
        let Some(doctor) = self.doctor.as_ref().filter(|_| self.unread.is_none()) else {
            return;
        };
        let missing = doctor.item("herdr").filter(|herdr| !herdr.found);
        match missing.map(|herdr| self.fetches(herdr)) {
            None => self.past_programs(cx),
            Some(false) => {}
            Some(true) if self.fetched => {
                self.said = Some(
                    "herdr was put on this computer, and yardr does not find it there.".to_string(),
                )
            }
            Some(true) => {
                self.fetched = true;
                self.install("herdr", cx);
            }
        }
    }

    /// "try again" of the first step, which goes on from what is there.
    fn try_again(&mut self, cx: &mut Context<Self>) {
        self.fetched = false;
        self.again_after = AGAIN_FIRST;
        self.said = None;
        self.unread = None;
        match self.yardr {
            Some(_) => self.check(cx),
            None => self.find(cx),
        }
    }

    /// "Check again": looks now, and the automatic re-check waits 10s anew.
    fn check_again(&mut self, cx: &mut Context<Self>) {
        self.again_after = AGAIN_FIRST;
        self.check(cx);
    }

    /// Whether the machine is worth another look with no click: something
    /// is missing that a person installs by hand, or doctor did not answer.
    /// Once the yard is made nothing here waits for a program.
    fn waits(&self) -> bool {
        let Some(doctor) = self.doctor.as_ref().filter(|_| self.unread.is_none()) else {
            return self.unread.is_some() && !self.made;
        };
        match self.step {
            Step::Ready => doctor
                .item("herdr")
                .is_some_and(|herdr| !herdr.found && !self.fetches(herdr)),
            Step::Agents => {
                !self.made
                    && doctor.missing().iter().any(|item| {
                        item.unavailable.is_none()
                            && (!self.fetches(item) || self.shadowed.contains(&item.program))
                    })
            }
            Step::Start => false,
        }
    }

    /// Looks again by itself after a check that leaves something to wait
    /// for ([`Self::waits`]): the countdown stands under the rows, and the
    /// check runs with no click.
    fn look_again(&mut self, cx: &mut Context<Self>) {
        if self.installing.is_some() || self.again_in.is_some() || !self.waits() {
            return;
        }
        let wait = self.again_after;
        self.again_after = (wait * 2).min(AGAIN_CAP);
        self.again_in = Some(wait);
        self._again = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let fire = this.update(cx, |this, cx| match this.again_in {
                    Some(left) if left > 1 => {
                        this.again_in = Some(left - 1);
                        cx.notify();
                        None
                    }
                    Some(_) => {
                        this.again_in = None;
                        Some(true)
                    }
                    None => Some(false),
                });
                match fire {
                    Ok(Some(true)) => {
                        this.update(cx, |this, cx| this.check(cx)).ok();
                        break;
                    }
                    Ok(None) => {}
                    _ => break,
                }
            }
        }));
    }

    /// The automatic re-check stops: the countdown goes, and its spawn is
    /// dropped.
    fn stop_looking(&mut self) {
        self._again = None;
        self.again_in = None;
    }

    /// Whether `item` is installed from here: doctor gives a file to fetch,
    /// which yardr pins for the machine it runs on, on any system.
    fn fetches(&self, item: &Item) -> bool {
        item.fetch.is_some()
            && self.means.machine.home.is_some()
            && self.means.machine.own.is_some()
    }

    /// The agent doctor names by the program `program`.
    fn agent(&self, program: &str) -> Option<&Item> {
        let agents = self.doctor.as_ref()?.harnesses().into_iter();
        agents.into_iter().find(|item| item.program == program)
    }

    /// Installs `program`, herdr or an agent's, the way yardr names for it,
    /// and looks again. One is installed at a time.
    fn install(&mut self, program: &str, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.installing.is_some() || self.made {
            return;
        }
        let item = self
            .agent(program)
            .or_else(|| self.doctor.as_ref()?.item(program));
        let (Some(yardr), Some(item), Some(home), Some(own)) = (
            self.yardr.clone(),
            item,
            self.means.machine.home.clone(),
            self.means.machine.own.clone(),
        ) else {
            return;
        };
        let (kind, Some(wanted)) = (item.harness.clone(), item.fetch.clone()) else {
            return;
        };
        self.failed.remove(&kind.unwrap_or_default());
        self.put(
            program,
            move |lines| {
                fetch::program_with_progress(&wanted, &home, &own, &yardr.path, Some(lines))
            },
            |this, (), cx| this.check(cx),
            cx,
        );
    }

    /// Opens a page on the web: an `https://` address and nothing else.
    fn open(&mut self, url: &str, cx: &mut Context<Self>) {
        if setup::is_page(url) {
            (self.means.open.clone())(url, cx);
        }
    }

    /// What follows the programs: the agents, or the start of the yard that
    /// is there, which is not created over. A Mac without git is offered it
    /// by Apple's own installer, once, which is waited for by nobody: only a
    /// folder that is a git repository needs it.
    fn past_programs(&mut self, cx: &mut Context<Self>) {
        let Some(doctor) = self.doctor.as_ref() else {
            return;
        };
        let git = doctor.item("git").is_some_and(|git| !git.found);
        self.existing = doctor.yard;
        self.step = match self.existing {
            true => Step::Start,
            false => Step::Agents,
        };
        if self.existing {
            self.said = Some("This machine has a yard already, which is not running.".to_string());
        }
        let Some(ask) = self.means.git.clone().filter(|_| git) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let asked = cx.background_executor().spawn(async move { ask() }).await;
            if let Err(why) = asked {
                this.update(cx, |this, cx| {
                    this.said = Some(why);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// The agents that are signed in to and still here, in the order they
    /// were signed in to.
    fn signed(&self) -> impl Iterator<Item = &Signed> {
        self.signed
            .iter()
            .filter(|signed| self.installed_item(&signed.kind).is_some())
    }

    /// The agent that runs the yardmaster: the one the yard was created on;
    /// before that the one the person gave it to, else the first that was
    /// signed in to.
    fn runner(&self) -> Option<&str> {
        if self.made {
            return Some(&self.form.harness);
        }
        self.signed()
            .find(|signed| Some(&signed.kind) == self.given.as_ref())
            .or_else(|| self.signed().next())
            .map(|signed| signed.kind.as_str())
    }

    /// The installed harness of `kind`, as doctor spoke of it.
    fn installed_item(&self, kind: &str) -> Option<&Item> {
        self.doctor
            .as_ref()?
            .installed()
            .into_iter()
            .find(|item| item.harness.as_deref() == Some(kind))
    }

    /// The agent of `kind` is signed in to, with `words` on its row; `here`
    /// and `sure` as [`Signed`] has them.
    fn signed_in(&mut self, kind: &str, words: &str, here: bool, sure: bool) {
        self.failed.remove(kind);
        let now = Signed {
            kind: kind.to_string(),
            words: words.to_string(),
            here,
            sure,
        };
        // Signed in to again, it keeps its turn.
        match self.signed.iter_mut().find(|signed| signed.kind == kind) {
            Some(signed) => *signed = now,
            None => self.signed.push(now),
        }
    }

    /// "Already signed in": the person's word, since asking the agent costs
    /// them a call.
    fn already(&mut self, kind: &str, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        if self.signing() == Some(kind) {
            self.leave_login(cx);
        }
        self.signed_in(kind, "You said it is signed in", false, false);
        cx.notify();
    }

    /// "Go on": creates the yard on the agent that runs the yardmaster, and
    /// starts it. After a refusal, a press does what is left to do.
    fn go_on(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Some(kind) = self.runner().map(str::to_string) else {
            return;
        };
        self.leave_login(cx);
        match self.made {
            true => self.start(cx),
            false => self.create(kind, cx),
        }
    }

    /// Creates the yard on the harness `kind`, with its recommended model,
    /// and then starts it. Where yardr refuses, its words stand over "Go on",
    /// and another agent can run the yardmaster.
    fn create(&mut self, kind: String, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.as_mut() else {
            return;
        };
        // From here on the commands are the operator's, whatever the
        // login is called.
        yardr.actor = Some(self.form.operator.clone());
        let yardr = yardr.clone();
        // The offer recommended for a yardmaster, else none, which is the
        // harness's own choice.
        self.form.model = self
            .installed_item(&kind)
            .and_then(Item::recommended_offer)
            .map(|offer| offer.model.clone())
            .unwrap_or_default();
        self.form.harness = kind;
        self.form.signed_in = self
            .signed()
            .filter(|signed| signed.here)
            .map(|signed| signed.kind.clone())
            .collect();
        let asked = self.form.clone();
        self.work(
            STARTING,
            move || yardr.init(&asked),
            |this, created, cx| match created {
                Ok(()) => {
                    this.made = true;
                    this.stop_looking();
                    this.start(cx);
                }
                Err(why) => this.said = Some(why),
            },
            cx,
        );
    }

    /// The kind of the agent whose sign-in is underway.
    fn signing(&self) -> Option<&str> {
        self.login.as_ref().map(|(kind, _)| kind.as_str())
    }

    /// Starts the sign-in yardr leads for the agent of `kind`, and shows
    /// each thing it needs as it asks for it. One is underway at a time:
    /// another ends here.
    fn sign_in(&mut self, kind: &str, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.clone().filter(|_| self.busy.is_none()) else {
            return;
        };
        self.leave_login(cx);
        self.said = None;
        self.failed.remove(kind);
        cx.notify();
        let login = match Login::start(&yardr, kind) {
            Ok(login) => login,
            Err(why) => {
                self.failed.insert(kind.to_string(), why);
                return;
            }
        };
        let needs = login.needs.clone();
        self.login = Some((kind.to_string(), login));
        self._leading = Some(cx.spawn(async move |this, cx| {
            while let Ok(need) = needs.recv().await {
                let went = this.update(cx, |this, cx| this.needed(need, cx));
                if went.is_err() {
                    break;
                }
            }
        }));
    }

    /// The sign-in needs `need` now, or is over.
    fn needed(&mut self, need: Need, cx: &mut Context<Self>) {
        let Some(kind) = self.signing().map(str::to_string) else {
            return;
        };
        cx.notify();
        match need {
            Need::Page(page) => self.page = Some(page),
            Need::Done { proved, said } => {
                self.leave_login(cx);
                self.said = None;
                // Signed in either way: the sign-in is made, and what it
                // came to when it was tried is yardr's to say.
                match proved || said.trim().is_empty() {
                    true => self.signed_in(&kind, "Signed in here", true, true),
                    false => {
                        let name = self.name_of(&kind);
                        let words = format!("Signed in here, but {name} did not answer: {said}");
                        self.signed_in(&kind, &words, true, false)
                    }
                }
            }
            Need::Failed(why) => {
                self.leave_login(cx);
                self.said = None;
                self.signed.retain(|signed| signed.kind != kind);
                self.failed.insert(kind, why);
            }
            need => {
                if matches!(need, Need::Input { .. }) {
                    self.focus_later(self.code.focus_handle(cx), cx);
                }
                // The question comes once the sign-in is made: its page is
                // done with, and a code to type there would mislead.
                if matches!(need, Need::Confirm { .. }) {
                    self.leave_page(cx);
                }
                self.need = Some(need);
            }
        }
    }

    /// Gives `focus` the keys, afterwards: the window is not to be had from
    /// here.
    fn focus_later(&self, focus: FocusHandle, cx: &mut Context<Self>) {
        let handle = self.handle;
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
    }

    /// The sign-in is over, or left: yardr's input closes, and nothing of
    /// what was typed for it stays in the field.
    fn leave_login(&mut self, cx: &mut Context<Self>) {
        if self.login.take().is_none() {
            return;
        }
        self._leading = None;
        self.need = None;
        self.leave_page(cx);
        set_input_value(self.handle, &self.code, String::new(), cx);
        // The field that may have had them goes.
        self.focus_later(self.focus.clone(), cx);
    }

    /// The page is done with: the code to type there goes with it, and so
    /// does a selection over that.
    fn leave_page(&mut self, cx: &mut Context<Self>) {
        if self.page.take().is_some_and(|page| page.code.is_some()) {
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
    }

    /// An answer to the sign-in that is underway.
    fn answer(
        &mut self,
        answer: impl FnOnce(&mut Login) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        let Some((_, login)) = self.login.as_mut() else {
            return;
        };
        // What was asked is answered: the next thing the sign-in needs
        // takes its place, and a page stays for as long as it is good.
        self.need = None;
        if let Err(why) = answer(login) {
            self.said = Some(why);
        }
        cx.notify();
    }

    /// Enter in the code's field: what the page gave goes to yardr, and
    /// is in the field no longer.
    fn give_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.need, Some(Need::Input { .. })) {
            return;
        }
        let typed = self.code.read(cx).value().to_string();
        self.code
            .update(cx, |input, cx| input.set_value("", window, cx));
        if typed.trim().is_empty() {
            return;
        }
        self.answer(|login| login.input(typed.trim().to_string()), cx);
    }

    /// `yardr up`, and then the yardmaster. What could not be started is
    /// said with the one thing to do, in yardr's words.
    fn start(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.clone() else {
            return;
        };
        let existing = self.existing;
        self.work(
            STARTING,
            move || {
                let up = yardr.up();
                // A yard that was there has its own yardmaster, whose name
                // doctor reads once the yard answers.
                let named = match &up {
                    Ok(up) if up.up && existing => yardr
                        .doctor()
                        .ok()
                        .and_then(|doctor| doctor.yardmaster().map(str::to_string)),
                    _ => None,
                };
                (up, named)
            },
            move |this, (up, named), cx| match up {
                Ok(up) if up.up => {
                    if let Some(named) = named {
                        this.form.yardmaster = named;
                    }
                    this.talk(cx);
                }
                Ok(up) => {
                    this.said = Some(match up.troubles() {
                        troubles if troubles.is_empty() => {
                            "The yard did not start, and yardr did not say why.".to_string()
                        }
                        troubles => troubles.join("\n"),
                    })
                }
                Err(why) => this.said = Some(why),
            },
            cx,
        );
    }

    /// The end: the yard is the window's from here on. Where it stands with
    /// its edge is asked first, for the switch to have at once.
    fn talk(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.clone() else {
            return;
        };
        self.work(
            STARTING,
            move || yardr.edge_status(),
            |this, edge, cx| {
                cx.emit(Ended::Talking {
                    yardmaster: this.form.yardmaster.clone(),
                    edge,
                })
            },
            cx,
        );
    }

    /// The person leaves the first run where it stands.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.leave_login(cx);
        cx.emit(Ended::Left);
    }

    /// Enter is the step's filled button. While a sign-in is underway it is
    /// the sign-in's, which has a field of its own.
    fn enter(&mut self, cx: &mut Context<Self>) {
        if self.login.is_some() || self.busy.is_some() {
            return;
        }
        match self.step {
            Step::Ready if self.stuck() => self.try_again(cx),
            Step::Ready => {}
            Step::Agents if self.runner().is_some() => self.go_on(cx),
            Step::Agents => {
                if let Some(kind) = self.first_to_sign_in() {
                    self.sign_in(&kind, cx)
                }
            }
            Step::Start => self.start(cx),
        }
    }

    /// The first step came to nothing, and "try again" is what is left. A
    /// herdr that comes by hand is waited for instead.
    fn stuck(&self) -> bool {
        self.step == Step::Ready
            && self.busy.is_none()
            && self.installing.is_none()
            && (self.unread.is_some() || !self.waits())
    }

    /// The kind whose Sign in is the screen's filled button: the first
    /// installed one that has one, until any agent is signed in to.
    fn first_to_sign_in(&self) -> Option<String> {
        if self.runner().is_some() {
            return None;
        }
        let here = self.doctor.as_ref()?.here();
        let first = here
            .into_iter()
            .find(|item| item.harness_login && item.unavailable.is_none())?;
        first.harness.clone()
    }

    /// The agent of `kind` as its row names it.
    fn name_of(&self, kind: &str) -> String {
        self.item_of(kind)
            .map_or(kind.into(), |item| item.called())
            .into_owned()
    }

    /// Whose page the agent of `kind` is signed in to on: its maker's, or its
    /// own where doctor names none.
    fn maker_of(&self, kind: &str) -> String {
        self.item_of(kind)
            .map_or(kind.into(), |item| item.maker())
            .into_owned()
    }

    fn item_of(&self, kind: &str) -> Option<&Item> {
        let agents = self.doctor.as_ref()?.harnesses().into_iter();
        agents
            .into_iter()
            .find(|item| item.harness.as_deref() == Some(kind))
    }

    /// "Copy": puts the command alone, or the sign-in code, on the clipboard,
    /// for a person to paste where it goes, and says so.
    fn copy(&mut self, words: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(words.to_string()));
        self.said = Some("Copied.".to_string());
        cx.notify();
    }

    /// A button of the first run. Callers whose click does nothing while
    /// `self.busy.is_some()` add `.disabled(self.busy.is_some())`.
    fn button(&self, id: String, text: &str) -> Button {
        Button::new(SharedString::from(id.clone()))
            .outline()
            .label(text.to_string())
            .debug_selector(move || id)
            // A click on a button leaves the keys where they are: in the
            // field the person was typing in, or is about to.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }

    /// The step's onward button: the one filled button, standing as the one
    /// to take, with the keys kept where they are as `button` keeps them.
    /// Disabled, taking no click, while the step is busy.
    fn onward(
        &self,
        id: String,
        text: &str,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Button {
        Button::new(SharedString::from(id.clone()))
            .primary()
            .label(text.to_string())
            .debug_selector(move || id)
            .disabled(self.busy.is_some())
            .on_click(click)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }

    /// A quiet word that acts on the row it stands in.
    fn link(
        &self,
        id: String,
        text: &str,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Link {
        kit_link(id, text.to_string())
            .disabled(self.busy.is_some())
            .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
    }

    /// What the step is called, and the line under that.
    fn head(&self) -> (&'static str, Option<String>) {
        match self.step {
            Step::Ready | Step::Start => ("Start the yard", None),
            Step::Agents => {
                let here = self.doctor.as_ref().map(Doctor::here).unwrap_or_default();
                let names: Vec<Cow<str>> = here.iter().map(|item| item.called()).collect();
                match names.is_empty() {
                    true => (
                        "Put an agent on this computer",
                        Some("Install one you have an account with, then sign in to it on its maker's page. The first you sign in to runs the yardmaster.".to_string()),
                    ),
                    false => (
                        "Sign in to your agents",
                        Some(format!(
                            "footplate found {} on this computer. Sign in to one or more, each on its maker's page. The first you sign in to runs the yardmaster; you can change that later.",
                            listed(&names)
                        )),
                    ),
                }
            }
        }
    }

    /// What the step shows.
    fn body(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        match self.step {
            Step::Agents => self.agents(palette, cx),
            Step::Ready | Step::Start => vec![
                div()
                    .child("Starting the yard starts herdr's server, the yard's own, and the yardmaster.")
                    .into_any_element(),
                div()
                    .flex()
                    .child(self.onward(
                        "setup start".to_string(),
                        "start the yard",
                        cx.listener(|this, _, _, cx| this.start(cx)),
                    ))
                    .into_any_element(),
            ],
        }
    }

    /// The first step, which is lines alone: one for yardr and one for herdr,
    /// with what an installer prints under the one that is underway.
    fn programs(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let herdr = self.doctor.as_ref().and_then(|doctor| doctor.item("herdr"));
        let there = [
            ("yardr", self.yardr.is_some()),
            ("herdr", herdr.is_some_and(|herdr| herdr.found)),
        ];
        let mut lines: Vec<AnyElement> = Vec::new();
        for (program, _) in there.into_iter().filter(|(_, there)| *there) {
            lines.push(
                div()
                    .debug_selector(move || format!("setup there {program}"))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Icon::new(IconName::Check).xsmall().flex_none())
                    .child(format!("{program} is on this computer"))
                    .into_any_element(),
            );
        }
        let underway = match &self.installing {
            Some((program, _)) => Some(format!("Putting {program} on this computer")),
            None => self.busy.clone(),
        };
        lines.extend(underway.map(|words| {
            div()
                .debug_selector(|| "setup busy".to_string())
                .child(turning(words))
                .into_any_element()
        }));
        lines.extend(self.printed(palette));
        if self.stuck() {
            lines.push(
                div()
                    .flex()
                    .child(self.onward(
                        "setup try again".to_string(),
                        "try again",
                        cx.listener(|this, _, _, cx| this.try_again(cx)),
                    ))
                    .into_any_element(),
            );
        } else if let Some(herdr) = herdr.filter(|_| self.waits()) {
            lines.push(self.herdr_row(herdr, palette, cx));
        }
        lines.extend(self.looks(palette, cx));
        lines
    }

    /// The last line the installer that runs has printed.
    fn printed(&self, palette: Palette) -> Option<AnyElement> {
        let (_, line) = self.installing.as_ref()?;
        (!line.is_empty()).then(|| {
            meta_line(line.clone(), palette)
                .debug_selector(|| "setup printed".to_string())
                .into_any_element()
        })
    }

    /// Why the last look came to nothing, and when the next one is, with
    /// the link that looks now.
    fn looks(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut looks: Vec<AnyElement> = Vec::new();
        looks.extend(self.unread.clone().map(|why| {
            div()
                .debug_selector(|| "setup unread".to_string())
                .text_color(palette.warn)
                .child(why)
                .into_any_element()
        }));
        looks.extend(self.again_in.map(|left| {
            div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_x_2()
                .child(
                    meta_line(format!("Looking again in {left}s"), palette)
                        .debug_selector(|| "setup again".to_string()),
                )
                // "try again" is the same press, where it stands.
                .children((!self.stuck()).then(|| {
                    self.link("setup check".to_string(), "Check again", cx, |this, cx| {
                        this.check_again(cx)
                    })
                }))
                .into_any_element()
        }));
        looks
    }

    /// herdr where yardr names no way to fetch it: what it is for, and how
    /// it comes.
    fn herdr_row(&self, herdr: &Item, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        div()
            .debug_selector(|| "setup row herdr".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("herdr"))
                    .child(div().text_color(palette.faint).child("not installed"))
                    .children(self.page_button(herdr, cx)),
            )
            .child(
                div()
                    .text_color(palette.faint)
                    .child(herdr.what_for.clone()),
            )
            .children(self.by_hand(herdr, cx))
            .into_any_element()
    }

    /// How `item` is installed by hand, as yardr says it, and where it names
    /// the command to paste, a button that copies that command alone. The
    /// line is not squeezed for the button, which would break herdr's
    /// address in two: it stands beside the line where there is room, and
    /// under it where there is none. A line longer than the column wraps in
    /// it.
    fn by_hand(&self, item: &Item, cx: &mut Context<Self>) -> Option<AnyElement> {
        let get = item.get.as_ref()?;
        let program = &item.program;
        let command = item.command.clone();
        let copy = command
            .filter(|command| !command.trim().is_empty())
            .map(|command| {
                self.button(format!("setup copy {program}"), "Copy")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy(&command, cx)))
            });
        let selector = format!("setup get {program}");
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .child(text_measured(&selector, format!("To install it: {get}")))
                        .debug_selector(move || selector),
                )
                .children(copy)
                .into_any_element(),
        )
    }

    /// "Open its page", the maker's of `item`, where yardr's words name one.
    fn page_button(&self, item: &Item, cx: &mut Context<Self>) -> Option<Button> {
        let page = item.page()?.to_string();
        Some(
            self.button(format!("setup page {}", item.program), "Open its page")
                .on_click(cx.listener(move |this, _, _, cx| this.open(&page, cx))),
        )
    }

    /// The agents: those on this computer, and the ones that can be.
    fn agents(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(doctor) = &self.doctor else {
            return Vec::new();
        };
        let filled = self.first_to_sign_in();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (head, selector, agents) in [
            ("On this computer", "setup here", doctor.here()),
            ("Not on this computer", "setup missing", doctor.missing()),
        ] {
            if agents.is_empty() {
                continue;
            }
            rows.push(
                div()
                    .debug_selector(move || selector.to_string())
                    .pt_2()
                    .text_size(rems(TYPE_SECTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(head)
                    .into_any_element(),
            );
            for item in agents {
                let fill = filled.is_some() && filled == item.harness;
                rows.push(self.agent_row(item, fill, palette, cx));
            }
        }
        rows.extend(self.looks(palette, cx));
        rows
    }

    /// An agent's row: its name, a line under it, how far it is, and its one
    /// button; and under those what its sign-in asks for while that is
    /// underway. `fill` is whether its Sign in is the screen's filled one.
    fn agent_row(
        &self,
        item: &Item,
        fill: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kind = item.harness.clone().unwrap_or_default();
        let program = item.program.clone();
        let installed = item.installed();
        let signing = self.signing() == Some(kind.as_str());
        let signed = self.signed().find(|signed| signed.kind == kind);
        let installing = self
            .installing
            .as_ref()
            .is_some_and(|(installing, _)| *installing == program);
        let shadowed = self.shadowed.contains(&program);
        let by_hand = !installed && !shadowed && !self.fetches(item) && item.unavailable.is_none();
        let line = match (&item.unavailable, signed) {
            (Some(why), _) => Some(why.clone()),
            (_, Some(signed)) => Some(signed.words.clone()),
            _ if installing => Some("Putting it on this computer".to_string()),
            // Doctor's one line for them all is no agent to sign in to.
            _ if item.harness.is_none() => None,
            _ if item.harness_login => Some(format!("Signs in on {}'s page", item.maker())),
            _ if installed => Some(format!(
                "It needs a terminal once: start {program} in one, and sign in on its own screen."
            )),
            _ => Some("It needs a terminal once to sign in.".to_string()),
        };
        let lit = [installed, signed.is_some(), false];
        div()
            .debug_selector({
                let program = program.clone();
                move || format!("setup row {program}")
            })
            .flex()
            .flex_col()
            .gap_1p5()
            .pb_2p5()
            .border_b_1()
            .border_color(palette.line)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_x_4()
                    .gap_y_1p5()
                    .child(
                        // A least width, so that the acts go under a name
                        // they would squeeze.
                        div()
                            .flex_1()
                            .min_w(rems(14.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(rems(TYPE_LABEL))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(match item.harness.is_some() {
                                        true => item.called().into_owned(),
                                        false => "An agent".to_string(),
                                    }),
                            )
                            .children(line.map(|line| {
                                let selector = format!("setup line {program}");
                                div()
                                    .text_size(rems(TYPE_META))
                                    .text_color(palette.faint)
                                    .child(text_measured(&selector, line))
                                    .debug_selector(move || selector)
                            }))
                            .children(item.harness.is_some().then(|| {
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_x_3()
                                    .pt_1()
                                    .children(step_lamps(
                                        &format!("setup lamp {program}"),
                                        lit,
                                        None,
                                        palette,
                                    ))
                            })),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_3()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .children(self.acts(item, fill, installing, by_hand, cx)),
                    ),
            )
            .children(self.printed(palette).filter(|_| installing))
            .children(self.notes(item, &kind, palette))
            .children(by_hand.then(|| self.by_hand(item, cx)).flatten())
            .children(signing.then(|| {
                div()
                    .debug_selector(|| "setup signing".to_string())
                    .px_3()
                    .py_2p5()
                    .rounded(px(RADIUS_CONTROL))
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.side)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(self.login_asks(&kind, palette, cx))
            }))
            .into_any_element()
    }

    /// What stands at the right of an agent's row: its button, or in its
    /// place what is underway or came of it.
    fn acts(
        &self,
        item: &Item,
        fill: bool,
        installing: bool,
        by_hand: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let kind = item.harness.clone().unwrap_or_default();
        let program = item.program.clone();
        if item.unavailable.is_some() {
            return Vec::new();
        }
        if installing {
            return vec![turning("Installing").into_any_element()];
        }
        if by_hand {
            let page = self.page_button(item, cx);
            return page
                .map(IntoElement::into_any_element)
                .into_iter()
                .collect();
        }
        if !item.installed() {
            if self.shadowed.contains(&program) {
                return Vec::new();
            }
            let held = self.busy.is_some() || self.installing.is_some() || self.made;
            return vec![
                self.button(format!("setup install {program}"), "Install")
                    .disabled(held)
                    .on_click(cx.listener(move |this, _, _, cx| this.install(&program, cx)))
                    .into_any_element(),
            ];
        }
        if self.signing() == Some(kind.as_str()) {
            let words = match self.page {
                Some(_) => "Waiting for the page",
                None => "Signing in",
            };
            return vec![turning(words).into_any_element()];
        }
        let sign_in = |this: &mut Self, kind: &str, cx: &mut Context<Self>| this.sign_in(kind, cx);
        let mut acts: Vec<AnyElement> = Vec::new();
        if let Some(signed) = self.signed().find(|signed| signed.kind == kind) {
            // Neither a word given by mistake nor a sign-in that did not
            // answer is the last of it.
            if !signed.sure && item.harness_login {
                let kind = kind.clone();
                acts.push(
                    self.link(
                        format!("setup sign in {kind}"),
                        "Sign in again",
                        cx,
                        move |this, cx| sign_in(this, &kind, cx),
                    )
                    .into_any_element(),
                );
            }
            if self.runner() == Some(kind.as_str()) {
                acts.push(
                    div()
                        .debug_selector(move || format!("setup runs {kind}"))
                        .child("runs the yardmaster")
                        .into_any_element(),
                );
            } else if !self.made {
                acts.push(
                    self.link(
                        format!("setup give {kind}"),
                        "Run the yardmaster on it",
                        cx,
                        move |this, cx| {
                            this.given = Some(kind.clone());
                            cx.notify();
                        },
                    )
                    .into_any_element(),
                );
            }
            return acts;
        }
        let already = kind.clone();
        acts.push(
            self.link(
                format!("setup already {kind}"),
                "Already signed in",
                cx,
                move |this, cx| this.already(&already, cx),
            )
            .into_any_element(),
        );
        if item.harness_login {
            let id = format!("setup sign in {kind}");
            let click = cx.listener(move |this, _: &ClickEvent, _, cx| sign_in(this, &kind, cx));
            acts.push(match fill {
                true => self.onward(id, "Sign in", click).into_any_element(),
                false => self
                    .button(id, "Sign in")
                    .disabled(self.busy.is_some())
                    .on_click(click)
                    .into_any_element(),
            });
        }
        acts
    }

    /// What went wrong at an agent's row, in the window's warn tone: why it
    /// was not installed or signed in to, and what doctor's version check
    /// came to (the program that answers as another and what it printed, what
    /// keeps the fetched one from running, a version flag that failed).
    fn notes(&self, item: &Item, kind: &str, palette: Palette) -> Vec<AnyElement> {
        let program = &item.program;
        let another = item.another_state().zip(item.another_said());
        let shadowed = self.shadowed.contains(program);
        [
            ("failed", self.failed.get(kind).cloned()),
            ("other", another.map(|(is, said)| format!("{is}. {said}"))),
            ("shadow", item.shadow_said().filter(|_| shadowed)),
            ("warns", item.version_warning()),
        ]
        .into_iter()
        .filter_map(|(note, words)| {
            let selector = format!("setup {note} {program}");
            Some(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.warn)
                    .child(text_measured(&selector, words?))
                    .debug_selector(move || selector)
                    .into_any_element(),
            )
        })
        .collect()
    }

    /// What the sign-in that is underway needs: the ways to sign in as
    /// buttons, the page as a button with the code to type there, the code
    /// the page gives as a field, and the question before the one real call.
    /// None of its buttons is filled: that one is the screen's.
    fn login_asks(&self, kind: &str, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let maker = self.maker_of(kind);
        let mut asks: Vec<AnyElement> = Vec::new();
        if let Some(page) = &self.page {
            let url = page.url.clone();
            // A device sign-in opens no page by itself.
            let opened = match page.code {
                Some(_) => "",
                None => " It may have opened by itself.",
            };
            asks.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(text_measured(
                        "setup page words",
                        format!("Sign in on {maker}'s page.{opened}"),
                    ))
                    .children(page.note.clone().map(|note| {
                        div()
                            .debug_selector(|| "setup page note".to_string())
                            .child(note)
                    }))
                    .child(
                        div().flex().child(
                            self.button("setup page".to_string(), "Open the page")
                                .on_click(cx.listener(move |this, _, _, cx| this.open(&url, cx))),
                        ),
                    )
                    .into_any_element(),
            );
            asks.extend(page.code.clone().map(|code| {
                let said = mono_words(
                    "setup page code".to_string(),
                    select::key(("setup", "page code", code.as_str())),
                    code.clone(),
                    TYPE_QUESTION,
                    &self.selection,
                    cx,
                );
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child("Type this code on the page:")
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .child(said)
                            .child(
                                self.button("setup copy code".to_string(), "Copy").on_click(
                                    cx.listener(move |this, _, _, cx| this.copy(&code, cx)),
                                ),
                            ),
                    )
                    .into_any_element()
            }));
        }
        // What stands beside the button that ends the sign-in.
        let mut buttons: Vec<Button> = Vec::new();
        match &self.need {
            None if self.page.is_none() => asks.push(
                div()
                    .text_color(palette.faint)
                    .child("Waiting for the sign-in…")
                    .into_any_element(),
            ),
            Some(Need::Choose { text, options }) => {
                asks.push(div().child(text.clone()).into_any_element());
                for (at, option) in options.iter().enumerate() {
                    let chosen = option.clone();
                    buttons.push(self.button(format!("setup method {at}"), option).on_click(
                        cx.listener(move |this, _, _, cx| {
                            let chosen = chosen.clone();
                            this.answer(move |login| login.choose(&chosen), cx)
                        }),
                    ));
                }
            }
            Some(Need::Input { .. }) => {
                asks.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(text_measured(
                            "setup code words",
                            format!("If the page gives you a code, put it in here. It is passed on to {maker} and kept nowhere."),
                        ))
                        .child(
                            div()
                                .debug_selector(|| "setup code field".to_string())
                                .child(kit_input(&self.code)),
                        )
                        .into_any_element(),
                );
                buttons.push(
                    self.button("setup code".to_string(), "Send (enter)")
                        .on_click(cx.listener(|this, _, window, cx| this.give_code(window, cx))),
                );
            }
            Some(Need::Confirm { text }) => {
                asks.push(div().child(text.clone()).into_any_element());
                for (id, label, yes) in [
                    ("setup prove", "Check it", true),
                    ("setup no proof", "Skip the check", false),
                ] {
                    buttons.push(self.button(id.to_string(), label).on_click(cx.listener(
                        move |this, _, _, cx| this.answer(|login| login.confirm(yes), cx),
                    )));
                }
            }
            // These end a sign-in, and are not kept as a need.
            None | Some(Need::Page(_)) | Some(Need::Done { .. }) | Some(Need::Failed(_)) => {}
        }
        asks.push(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(buttons)
                .child(self.link(
                    "setup stop login".to_string(),
                    "Stop this sign-in",
                    cx,
                    |this, cx| {
                        this.leave_login(cx);
                        // What is said is of the sign-in that is left: its
                        // code was copied, say.
                        this.said = None;
                        cx.notify();
                    },
                ))
                .into_any_element(),
        );
        asks
    }

    /// The foot of the agents' screen, which the rows scroll over: what did
    /// not come about, how many are signed in to, and "Go on".
    fn foot(&self, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let signed = self.signed().count();
        let none = self
            .doctor
            .as_ref()
            .is_none_or(|doctor| doctor.here().is_empty());
        let (words, color) = match (self.runner().is_some(), none) {
            (true, _) => (
                format!(
                    "{signed} signed in. You can sign in to more now, or later in Config, under Providers."
                ),
                palette.faint,
            ),
            (false, true) => (
                "Install one agent and sign in to it to go on.".to_string(),
                palette.text_accent,
            ),
            (false, false) => (
                "Sign in to one agent to go on.".to_string(),
                palette.text_accent,
            ),
        };
        let busy = self.busy.is_some();
        let go_on = Button::new("setup go on")
            // Off, it is no second fill beside the first "Sign in".
            .map(|el| match self.runner().is_some() {
                true => el.primary(),
                false => el.outline(),
            })
            .label(match busy {
                true => STARTING,
                false => "Go on",
            })
            .when(!busy, |el| el.child(Kbd::label("↵")))
            .debug_selector(|| "setup go on".to_string())
            .loading(busy)
            .disabled(busy || self.runner().is_none())
            .on_click(cx.listener(|this, _, _, cx| this.go_on(cx)))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
        div()
            .debug_selector(|| "setup foot".to_string())
            .flex_none()
            .w_full()
            .border_t_1()
            .border_color(palette.line)
            .px_8()
            .py_3()
            .child(
                div()
                    .w(rems(COLUMN))
                    .max_w_full()
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(self.said_line().map(|said| {
                        // As long as yardr's words are, "Go on" stays in
                        // view under them.
                        div()
                            .id("setup said scroll")
                            .max_h(rems(6.))
                            .overflow_y_scroll()
                            .child(said)
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .debug_selector(|| "setup count".to_string())
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(rems(TYPE_META))
                                    .text_color(color)
                                    .child(text_measured("setup count", words)),
                            )
                            .child(div().flex_none().child(go_on)),
                    ),
            )
            .into_any_element()
    }

    /// What there is to say, where it is said.
    fn said_line(&self) -> Option<AnyElement> {
        self.said.as_ref().map(|said| {
            div()
                .debug_selector(|| "setup said".to_string())
                .child(said.clone())
                .into_any_element()
        })
    }
}

/// What the window says while the yard is created and started.
const STARTING: &str = "Starting your yard";

/// The width of the first run's column, in rems, on its rows and its foot.
pub(crate) const COLUMN: f32 = 36.;

/// Names as a sentence has them: "Claude Code, Codex and opencode".
fn listed(names: &[Cow<str>]) -> String {
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

impl Render for FirstRun {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::now(window, cx);
        let root = div()
            .key_context(keys::SETUP_CONTEXT)
            .track_focus(&self.focus)
            // A control the keys were moved to answers Enter itself.
            .on_action(cx.listener(
                |this, _: &GoOn, window, cx| match this.focus.is_focused(window) {
                    true => this.enter(cx),
                    false => cx.propagate(),
                },
            ))
            .flex()
            .flex_col();
        // Getting ready is lines alone, in the row of the screen that asked
        // where the yard runs.
        if self.step == Step::Ready {
            return root
                .debug_selector(|| "setup column".to_string())
                .w_full()
                .gap_2()
                .children(self.programs(palette, cx))
                .children(self.said_line());
        }
        let (title, line) = self.head();
        let agents = self.step == Step::Agents;
        root.flex_1()
            .min_w_0()
            .h_full()
            .child(
                div()
                    .id("first run")
                    .debug_selector(|| "setup scroll".to_string())
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .p_8()
                    .child(
                        // Two divs, not one (reading_column in window.rs stands
                        // the same shape): `w_full` with `max_w` keeps the height
                        // its text has at full width once the max clamps it,
                        // short of the rows it holds. The column has a width of
                        // its own, which `max_w_full` keeps inside a narrow window:
                        // with `max_w` alone its rows were measured at none, a
                        // paragraph as one line and a row of buttons as two, and
                        // drawn wrapped over the rows below.
                        div().w_full().child(
                            div()
                                .debug_selector(|| "setup column".to_string())
                                .w(rems(COLUMN))
                                .max_w_full()
                                .mx_auto()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .text_size(rems(TYPE_BODY))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            kit_link(
                                                "setup leave".to_string(),
                                                "← Where your yard runs",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| this.leave(cx))),
                                        )
                                        .children(agents.then(|| {
                                            div()
                                                .text_size(rems(TYPE_META))
                                                .text_color(palette.faint)
                                                .child(text_measured("setup number", "3 of 3"))
                                        })),
                                )
                                .child(
                                    div()
                                        .text_size(rems(TYPE_QUESTION))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(text_measured("setup step", title))
                                        .debug_selector(|| "setup step".to_string()),
                                )
                                .children(line.map(|line| {
                                    div()
                                        .text_color(palette.faint)
                                        .child(text_measured("setup lede", line))
                                        .debug_selector(|| "setup lede".to_string())
                                }))
                                .children(self.body(palette, cx))
                                .children(
                                    self.busy
                                        .as_ref()
                                        .filter(|_| self.step == Step::Start)
                                        .map(|busy| turning(busy.clone())),
                                )
                                .children(self.said_line().filter(|_| !agents)),
                        ),
                    ),
            )
            .children(agents.then(|| self.foot(palette, cx)))
    }
}

#[cfg(test)]
impl FirstRun {
    /// The kind of the agent that runs the yardmaster.
    pub fn runs(&self) -> Option<String> {
        self.runner().map(str::to_string)
    }

    /// The kind of the agent whose sign-in is underway.
    pub fn signs(&self) -> Option<String> {
        self.signing().map(str::to_string)
    }

    /// What stands in the code's field.
    pub fn typed_code(&self, cx: &App) -> String {
        self.code.read(cx).value().to_string()
    }

    /// The PATH of what is started.
    pub fn path(&self) -> Option<std::ffi::OsString> {
        self.yardr.as_ref().map(|yardr| yardr.path.clone())
    }
}
