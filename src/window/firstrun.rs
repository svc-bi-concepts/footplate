//! "Set up a yard here": the first run of a yard on this machine, from no
//! yard to talking with the yardmaster, with no terminal. It stands where
//! the window says there is no yard, as the third way to one, and each of
//! its steps is a command of the yardr on this machine (setup.rs):
//! what yardr answers is what is shown, in yardr's words where it refuses.
//!
//! The steps, in order: yardr itself is found or installed (fetch.rs); the
//! person says which agent they have, by the names `yardr doctor --json` says
//! people know them by, and what the machine lacks is listed from the same
//! answer, and installed where yardr names a way; where the programs are in `~/.local/bin` and a
//! terminal does not look there, the person is asked whether the line that
//! makes it look is added to their shell's startup file (setup.rs, `Reach`);
//! the yard is created (`yardr init`); the harness
//! is logged in, led by `yardr harness login --json`; the yard is started
//! (`yardr up`); a folder becomes its first depot, with a first bead. Then
//! the window opens the last step, "Use it from your phone", which acts on
//! the open yard (edge.rs), or the yardmaster's conversation where the yard
//! is connected already.

use std::any::Any;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, AnyWindowHandle, App, ClickEvent, ClipboardItem, Context, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, MouseButton, PathPromptOptions, SharedString, Task, Window,
    div, prelude::*, rems,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState},
};

use super::ui::{input as kit_input, mono_words, set_input_value, text_measured};
use crate::audio::Input;
use crate::feedback::Project;
use crate::fetch::{self, Machine};
use crate::select::{self, Selection};
use crate::setup::{self, Added, Doctor, Form, Item, Login, Need, Offer, Page, Reach, Yardr};
use crate::theme::{Palette, TYPE_BODY, TYPE_META, TYPE_QUESTION, TYPE_TITLE};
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
    /// This is a Mac: git comes with Apple's own installer, and a terminal
    /// opens a login shell, which is asked for its PATH.
    pub apple: bool,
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
            apple: cfg!(target_os = "macos"),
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
    /// yardr itself is looked for, and installed where it is missing.
    Yardr,
    /// What the machine has of what a yard needs.
    Needs,
    /// The programs are in a directory a terminal does not look in: the
    /// line that makes it look, to add or not.
    Terminal,
    /// The yard to create.
    Yard,
    /// The harness's login.
    Login,
    /// Starting the yard.
    Start,
    /// A folder for the first depot.
    Depot,
    /// The first bead.
    Bead,
}

/// How many steps setup counts: the last is the window's own
/// (`Footplate::talk_phone`), on the yard once it runs.
pub(crate) const STEPS: usize = 6;

impl Step {
    fn title(self) -> &'static str {
        match self {
            Step::Yardr => "yardr itself",
            Step::Needs => "What this needs",
            Step::Terminal => "Your terminal",
            Step::Yard => "Your yard",
            Step::Login => "Logging in",
            Step::Start => "Start the yard",
            Step::Depot => "A folder to work in",
            Step::Bead => "A first piece of work",
        }
    }

    fn number(self) -> usize {
        match self {
            Step::Yardr | Step::Needs | Step::Terminal => 1,
            Step::Yard => 2,
            Step::Login => 3,
            Step::Start => 4,
            Step::Depot | Step::Bead => 5,
        }
    }
}

/// How the first run ended.
pub enum Ended {
    /// The yard runs: the yardmaster, by its name, is whom to talk with, and
    /// where the yard stands with its edge says whether a phone comes first.
    Talking {
        yardmaster: String,
        edge: Result<setup::EdgeStatus, String>,
    },
    /// The person left it. What was made stays as it is.
    Left,
}

pub struct FirstRun {
    means: Means,
    /// The yard's directory: where this run's socket is.
    home: PathBuf,
    pub step: Step,
    /// What is underway, in a few words: nothing else is started
    /// meanwhile.
    pub busy: Option<String>,
    /// What came of the last thing, where it did not come about, or what
    /// there is to know.
    pub said: Option<String>,
    yardr: Option<Yardr>,
    doctor: Option<Doctor>,
    /// What can be done for a terminal to find the programs in
    /// `~/.local/bin`, where doctor's check found anything to do: it is
    /// asked with the check, which is off the window's thread.
    reach: Option<Reach>,
    /// The harnesses that another program answers for while the one
    /// fetched for them stands already: their rows offer no fetch, which
    /// would do nothing. Read with the check, beside `reach`.
    shadowed: Vec<String>,
    /// The home has a yard already, which is not running: nothing of it
    /// is created again, and it is started.
    existing: bool,
    /// The yard as it was created: the commands after it are its
    /// operator's.
    form: Form,
    operator: Entity<InputState>,
    yardmaster: Entity<InputState>,
    model: Entity<InputState>,
    about: Entity<InputState>,
    /// The harness: the one the person says they have, or with a doctor
    /// that asks nothing the one chosen in the form. Beside it the style
    /// chosen there.
    harness: Option<String>,
    /// The model picked from the chosen harness's offers: None is the
    /// harness's own choice. Choosing a harness resets it to that
    /// harness's recommended offer, and a typed model id wins over it.
    model_pick: Option<String>,
    style: usize,
    /// The login that is underway, what it needs now, and the page it
    /// named, with the code to type there. The field's text is what the
    /// page gave: it goes to yardr and is in the field no longer.
    login: Option<Login>,
    need: Option<Need>,
    page: Option<Page>,
    code: Entity<InputState>,
    /// The window's one selection, which its Copy key copies: the code to
    /// type on the page is selected with the mouse, as a card's is.
    selection: Entity<Selection>,
    _leading: Option<Task<()>>,
    /// The automatic re-check's countdown: its stored spawn, the seconds
    /// until it looks again, and the delay the next one waits.
    _again: Option<Task<()>>,
    again_in: Option<u64>,
    again_after: u64,
    folder: Entity<InputState>,
    /// The folder that was not set up, since it is a git repository and git
    /// does not run here. It is said while that folder stands in the field.
    without_git: Option<PathBuf>,
    depot: Entity<InputState>,
    base: Entity<InputState>,
    /// The depot that was set up, which the first bead is of.
    made: String,
    title: Entity<InputState>,
    goal: Entity<InputState>,
    /// Whether the person is told when a bead lands.
    tell: bool,
    focus: FocusHandle,
    /// The window this is drawn in: a field the login asks for has the
    /// keys when it comes, which is with no key or click of its own.
    handle: AnyWindowHandle,
}

/// The first automatic re-check waits this long, in seconds, after a
/// check that leaves something missing; each following one waits twice as
/// long, up to [`AGAIN_CAP`]. Installs take minutes, and the button is the
/// fast path.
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

    /// Step 2 posed for a screenshot: the yard's form with a provider
    /// chosen, its model offers to pick from, and the scale to pick from.
    /// A debug build's alone, and a unix one's: nothing is fetched, and no
    /// command runs.
    #[cfg(all(debug_assertions, unix))]
    pub fn shot_step2(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(means, socket, name, selection, handle, window, cx);
        this.doctor = Some(crate::shot::setup_doctor());
        let harness = this.doctor.as_ref().and_then(|doctor| {
            doctor
                .installed()
                .first()
                .and_then(|item| item.harness.clone())
        });
        this.model_pick = harness.as_deref().and_then(|kind| this.recommended(kind));
        this.harness = harness;
        this.step = Step::Yard;
        this
    }

    /// The terminal's step posed for a screenshot: zsh, a home of `/Users/jo`
    /// and the three programs fetched, with nothing read or written. A
    /// debug build's alone, and a unix one's, as the second step's is.
    #[cfg(all(debug_assertions, unix))]
    pub fn shot_terminal(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(means, socket, name, selection, handle, window, cx);
        this.doctor = Some(crate::shot::setup_doctor());
        let home = PathBuf::from("/Users/jo");
        this.reach = Some(Reach {
            programs: ["yardr", "herdr", "claude"].map(String::from).to_vec(),
            shell: Some("zsh".to_string()),
            file: Some(home.join(".zshrc")),
            line: setup::path_line(Some(setup::Shell::Zsh)),
            home,
        });
        this.step = Step::Terminal;
        this
    }

    /// The step that lists what the machine has, posed for a screenshot with
    /// the answer `doctor` (the shot's own: a claude on PATH that is not
    /// Claude Code with the one fetched to `~/.local/bin` standing behind
    /// it, or a Linux box's herdr), after a check that left `said`, with the
    /// next look counting down where something is missing, and the harness
    /// `chosen` where one is. A debug build's alone, and a unix one's:
    /// nothing is fetched or read, and no command runs, and no timer ticks.
    #[cfg(all(debug_assertions, unix))]
    #[allow(clippy::too_many_arguments)]
    pub fn shot_needs(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        doctor: Doctor,
        chosen: Option<&str>,
        said: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(means, socket, name, selection, handle, window, cx);
        this.shadowed = doctor.shadowed(|_| true);
        this.again_in = doctor.lacks(chosen).then_some(7);
        this.harness = chosen.map(str::to_string);
        this.doctor = Some(doctor);
        this.step = Step::Needs;
        this.said = said.map(str::to_string);
        this
    }

    /// The login's step posed for a screenshot, at a device sign-in that
    /// waits for the person: the page, the note before it and the code to
    /// type there. A debug build's alone, and a unix one's: no login runs.
    #[cfg(all(debug_assertions, unix))]
    pub fn shot_login(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(means, socket, name, selection, handle, window, cx);
        this.form.harness = "codex".to_string();
        this.login = Some(Login::posed());
        this.page = Some(crate::shot::setup_page());
        this.step = Step::Login;
        this
    }

    /// The step that asks for a folder posed for a screenshot, at a git
    /// repository on a Linux box without git (`doctor`, the shot's own). A
    /// debug build's alone, and a unix one's: the folder is not looked at.
    #[cfg(all(debug_assertions, unix))]
    #[allow(clippy::too_many_arguments)]
    pub fn shot_no_git(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        doctor: Doctor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(means, socket, name, selection, handle, window, cx);
        let dir = "/home/jo/essays";
        this.folder
            .update(cx, |input, cx| input.set_value(dir, window, cx));
        this.depot
            .update(cx, |input, cx| input.set_value("essays", window, cx));
        this.without_git = Some(PathBuf::from(dir));
        this.doctor = Some(doctor);
        this.step = Step::Depot;
        this
    }

    /// The first run before it starts: its fields, with the login name
    /// standing in the operator's.
    fn build(
        means: Means,
        socket: &Path,
        name: &str,
        selection: &Entity<Selection>,
        handle: AnyWindowHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field =
            |hint: &'static str, text: &str, window: &mut Window, cx: &mut Context<Self>| {
                let text = text.to_string();
                let field = cx.new(|cx| {
                    let input = InputState::new(window, cx).placeholder(hint);
                    match text.is_empty() {
                        true => input,
                        false => input.default_value(text),
                    }
                });
                // Enter in a field is the step's own button.
                cx.subscribe_in(&field, window, |this, _, event: &InputEvent, _, cx| {
                    if matches!(
                        event,
                        InputEvent::PressEnter {
                            secondary: false,
                            shift: false,
                        }
                    ) {
                        this.submit(cx);
                    }
                })
                .detach();
                field
            };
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
            step: Step::Yardr,
            busy: None,
            said: None,
            yardr: None,
            doctor: None,
            reach: None,
            shadowed: Vec::new(),
            existing: false,
            form: Form::default(),
            operator: field("Jo", name, window, cx),
            yardmaster: field("yardmaster", "yardmaster", window, cx),
            model: field("the pick above stands", "", window, cx),
            about: field("I teach history and do not read code", "", window, cx),
            harness: None,
            model_pick: None,
            style: 0,
            login: None,
            need: None,
            page: None,
            selection: selection.clone(),
            code,
            _leading: None,
            _again: None,
            again_in: None,
            again_after: AGAIN_FIRST,
            folder: field("/Users/jo/essays", "", window, cx),
            without_git: None,
            depot: field("essays", "", window, cx),
            base: field("main", "", window, cx),
            made: String::new(),
            title: field("A first draft of the essay on 1848", "", window, cx),
            goal: field(
                "Done when it reads well aloud and is under 800 words.",
                "",
                window,
                cx,
            ),
            tell: true,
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

    /// Step 0: the yardr on this machine.
    fn find(&mut self, cx: &mut Context<Self>) {
        self.step = Step::Yardr;
        let find = self.means.yardr.clone();
        self.work(
            "looking for yardr…",
            move || find(),
            |this, found, cx| match found {
                Ok((program, note)) => {
                    this.use_yardr(program, cx);
                    // After the check began: it is what there is to know
                    // while the rows are read.
                    this.said = note;
                }
                Err(why) => this.said = Some(why),
            },
            cx,
        );
    }

    /// Step 0 where there is none: yardr's own installer, on the person's
    /// word, showing what it prints.
    fn install_yardr(&mut self, cx: &mut Context<Self>) {
        let install = self.means.install.clone();
        let installing = "installing yardr…".to_string();
        let (send, progress) = async_channel::bounded(1);
        self.work(
            &installing,
            move || install(Some(send)),
            |this, installed, cx| match installed {
                Ok(program) => this.use_yardr(program, cx),
                Err(why) => this.said = Some(why),
            },
            cx,
        );
        self.follow(progress, installing, cx);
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

    /// Step 1: what the machine has, as doctor says it. The automatic
    /// re-check stops: this check looks now, and what follows it is
    /// scheduled anew. The window's tests call it where no button does: a
    /// ready doctor has no "check again".
    pub(super) fn check(&mut self, cx: &mut Context<Self>) {
        let Some(mut yardr) = self.yardr.clone() else {
            return;
        };
        self.step = Step::Needs;
        self.stop_looking();
        // A Mac and a Linux box both fetch programs to `~/.local/bin`. What
        // `reach` asks (the shell's file, and a Mac's login shell) is asked
        // here, beside doctor, and not when "go on" is pressed; so is the
        // file a fetch left, which the rows would otherwise read as they are
        // drawn.
        let (machine, apple) = (self.means.machine.clone(), self.means.apple);
        self.work(
            "looking at what this machine has…",
            move || {
                let doctor = yardr.needs();
                let (reach, shadowed) = match doctor.as_ref().ok() {
                    Some(doctor) => (
                        setup::reach(&machine, &yardr.program, doctor, apple),
                        doctor.shadowed(fetch::stands),
                    ),
                    None => (None, Vec::new()),
                };
                (yardr, doctor, reach, shadowed)
            },
            |this, (yardr, doctor, reach, shadowed), cx| {
                this.yardr = Some(yardr);
                this.reach = reach;
                this.shadowed = shadowed;
                let lacks = match doctor {
                    Ok(doctor) => {
                        let lacks = doctor.lacks(this.harness.as_deref());
                        if let Some(words) = arrival_words(this.doctor.as_ref(), &doctor) {
                            this.said = Some(words);
                        }
                        this.doctor = Some(doctor);
                        lacks
                    }
                    Err(why) => {
                        this.said = Some(why);
                        true
                    }
                };
                if lacks {
                    this.look_again(cx);
                }
            },
            cx,
        );
    }

    /// "Check again": looks now, and the automatic re-check waits 10s anew.
    fn check_again(&mut self, cx: &mut Context<Self>) {
        self.again_after = AGAIN_FIRST;
        self.check(cx);
    }

    /// Looks again by itself after a check that leaves something missing:
    /// the countdown stands at the foot, and the check runs with no click.
    /// Where nothing is missing, nothing is scheduled. A check that failed
    /// counts as missing: doctor is asked anew.
    fn look_again(&mut self, cx: &mut Context<Self>) {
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

    /// The automatic re-check stops: the countdown leaves the foot, and
    /// its spawn is dropped.
    fn stop_looking(&mut self) {
        self._again = None;
        self.again_in = None;
    }

    /// The person has the agent of `kind`, a harness: it is the one the
    /// yard is created on. Where it is not installed, it is installed the
    /// way yardr names for it; where that is by hand, its row says how, and
    /// the machine is looked at again until it is there.
    fn choose(&mut self, kind: &str, cx: &mut Context<Self>) {
        let Some(doctor) = self.doctor.as_ref().filter(|_| self.busy.is_none()) else {
            return;
        };
        let lacks = doctor.lacks(Some(kind));
        let missing = match self.installed_item(kind) {
            Some(_) => None,
            None => doctor
                .known()
                .into_iter()
                .find(|item| item.harness.as_deref() == Some(kind))
                // A fetch would change nothing for one that another program
                // answers for while the fetched one stands.
                .filter(|item| !self.shadowed.contains(&item.program))
                .map(|item| item.program.clone()),
        };
        self.harness = Some(kind.to_string());
        self.said = None;
        cx.notify();
        if let Some(program) = missing {
            self.install(&program, cx);
        }
        // An install looks again itself once it is over.
        match lacks {
            false => self.stop_looking(),
            true if self.busy.is_none() && self.again_in.is_none() => {
                self.again_after = AGAIN_FIRST;
                self.look_again(cx);
            }
            true => {}
        }
    }

    /// Installs the program of doctor's row `program` the way yardr names
    /// for it, and looks again. git on a Mac is Apple's own installer,
    /// which shows its dialog and is waited for by nobody.
    fn install(&mut self, program: &str, cx: &mut Context<Self>) {
        let (Some(yardr), Some(doctor)) = (self.yardr.clone(), self.doctor.as_ref()) else {
            return;
        };
        if program == "git" && self.means.apple {
            let then = match (self.step, self.again_in) {
                (Step::Depot, _) => "When it is done, check again.",
                (_, Some(_)) => "When it is done, the page looks again by itself.",
                (_, None) => "Going on does not wait for it.",
            };
            self.said = Some(match setup::apple_tools() {
                Ok(()) => {
                    format!("Apple's installer is asked for git: it shows its own window. {then}")
                }
                Err(why) => why,
            });
            cx.notify();
            return;
        }
        let wanted = doctor
            .rows()
            .into_iter()
            .find(|item| item.program == program)
            .and_then(|item| item.fetch.clone());
        let (Some(wanted), Some(home), Some(own)) = (
            wanted,
            self.means.machine.home.clone(),
            self.means.machine.own.clone(),
        ) else {
            return;
        };
        let host = wanted.url.split('/').nth(2).unwrap_or_default().to_string();
        let fetching = format!("fetching {program} {} from {host}…", wanted.version);
        let installing = format!("installing {program}…");
        let (send, progress) = async_channel::bounded(1);
        self.work(
            &fetching,
            move || fetch::program_with_progress(&wanted, &home, &own, &yardr.path, Some(send)),
            |this, fetched, cx| match fetched {
                Ok(()) => this.check(cx),
                Err(why) => {
                    this.said = Some(why);
                    // It is missing still, and may come by hand.
                    if this.again_in.is_none() {
                        this.look_again(cx);
                    }
                }
            },
            cx,
        );
        self.follow(progress, installing, cx);
    }

    /// Shows what an installer prints as it runs, behind `installing`.
    fn follow(
        &self,
        progress: async_channel::Receiver<String>,
        installing: String,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            while let Ok(line) = progress.recv().await {
                if this
                    .update(cx, |this, cx| {
                        let is_installing = this.busy.as_deref().is_some_and(|busy| {
                            busy.starts_with("fetching ") || busy.starts_with(&installing)
                        });
                        if is_installing {
                            this.busy = Some(format!("{installing} {line}"));
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    /// Opens a page on the web: an `https://` address and nothing else.
    fn open(&mut self, url: &str, cx: &mut Context<Self>) {
        if setup::is_page(url) {
            (self.means.open.clone())(url, cx);
        }
    }

    /// Step 2 is shown once herdr and the harness are there, after the
    /// terminal's step where that has anything to do.
    fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.harness.as_deref();
        if !self
            .doctor
            .as_ref()
            .is_some_and(|doctor| doctor.ready(chosen))
        {
            return;
        }
        self.stop_looking();
        if self.reach.is_some() {
            self.step = Step::Terminal;
            self.said = None;
            cx.notify();
            return;
        }
        self.past_programs(window, cx);
    }

    /// The terminal's step, answered yes: the line is added to the shell's
    /// file. A file that cannot be read or written keeps the person on the
    /// step, with the refusal's words, to try again or go on without.
    fn add_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reach) = self.reach.as_ref() else {
            return;
        };
        let shown = reach.shown().unwrap_or_default();
        let said = match reach.add() {
            Ok(Added::Written) => format!(
                "Added to {shown}. A terminal opened from now on finds {}.",
                reach.named()
            ),
            Ok(Added::Named) => {
                format!("{shown} names ~/.local/bin on a PATH already, so nothing was added.")
            }
            Err(why) => {
                self.said = Some(why);
                cx.notify();
                return;
            }
        };
        self.past_terminal(window, cx);
        // Beside what the step after it says of itself.
        self.said = Some(match self.said.take() {
            Some(next) => format!("{said}\n{next}"),
            None => said,
        });
        cx.notify();
    }

    /// The terminal's step is over, and nothing was written: not now, or a
    /// shell whose file is not known. Nothing is kept of it, so the step
    /// comes again in a later run.
    fn past_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reach = None;
        self.past_programs(window, cx);
    }

    /// What follows the programs: the yard's form, or the start of a yard
    /// that is there.
    fn past_programs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doctor) = self.doctor.as_ref() else {
            return;
        };
        // A yard that is there is not created over: what its form would
        // say is the yard's own already.
        if doctor.yard {
            self.existing = true;
            self.step = Step::Start;
            self.said = Some("This machine has a yard already, which is not running.".to_string());
            cx.notify();
            return;
        }
        // Where the person was asked which agent they have, that is the one;
        // else the form asks, with the first of the installed ones chosen.
        let harness = match doctor.asks() {
            true => self.harness.clone(),
            false => doctor
                .installed()
                .first()
                .and_then(|item| item.harness.clone()),
        };
        self.model_pick = harness.as_deref().and_then(|kind| self.recommended(kind));
        self.harness = harness;
        self.step = Step::Yard;
        self.said = None;
        window.focus(&self.operator.focus_handle(cx), cx);
        cx.notify();
    }

    /// The step's own button, which Enter in a field of it is.
    fn submit(&mut self, cx: &mut Context<Self>) {
        match self.step {
            Step::Yard => self.create(cx),
            Step::Depot => self.set_up(cx),
            Step::Bead => self.first_bead(cx),
            Step::Yardr | Step::Needs | Step::Terminal | Step::Login | Step::Start => {}
        }
    }

    /// Creates the yard that is typed, and starts nothing.
    fn create(&mut self, cx: &mut Context<Self>) {
        let (Some(mut yardr), Some(harness)) = (self.yardr.clone(), self.harness.clone()) else {
            return;
        };
        let typed = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let form = Form {
            operator: typed(&self.operator),
            harness,
            yardmaster: match typed(&self.yardmaster).as_str() {
                "" => "yardmaster".to_string(),
                name => name.to_string(),
            },
            model: match typed(&self.model) {
                overrode if !overrode.is_empty() => overrode,
                _ => self.model_pick.clone().unwrap_or_default(),
            },
            style: setup::STYLES[self.style].0.to_string(),
            about: typed(&self.about),
        };
        if form.operator.is_empty() {
            self.said = Some("Your name is wanted: it is what the agents call you.".to_string());
            cx.notify();
            return;
        }
        // From here on the commands are the operator's, whatever the
        // login is called.
        yardr.actor = Some(form.operator.clone());
        let (asked, made) = (form.clone(), yardr.clone());
        self.work(
            "creating the yard…",
            move || yardr.init(&asked),
            move |this, created, _| match created {
                Ok(()) => {
                    this.yardr = Some(made);
                    this.form = form;
                    this.step = Step::Login;
                }
                Err(why) => this.said = Some(why),
            },
            cx,
        );
    }

    /// The installed harness of `kind`, as doctor spoke of it.
    fn installed_item(&self, kind: &str) -> Option<&Item> {
        self.doctor
            .as_ref()?
            .installed()
            .into_iter()
            .find(|item| item.harness.as_deref() == Some(kind))
    }

    /// The model id the pick resets to for `kind`: its offer recommended
    /// for a yardmaster, else the harness's own choice.
    fn recommended(&self, kind: &str) -> Option<String> {
        self.installed_item(kind)?
            .recommended_offer()
            .map(|offer| offer.model.clone())
    }

    /// The text of a provider's button: the maker and the program where
    /// doctor carries both ("Anthropic · Claude Code"), the one it
    /// carries where it carries one ("Claude Code", or the maker with
    /// the kind: "Anthropic · claude"), else the kind. One with no
    /// login recipe says it needs a terminal once.
    fn provider_text(item: &Item) -> String {
        let kind = item.harness.as_deref().unwrap_or_default();
        let provider = item.provider.as_deref().filter(|name| !name.is_empty());
        let label = item.label.as_deref().filter(|name| !name.is_empty());
        let name = match (provider, label) {
            (Some(provider), Some(label)) => format!("{provider} · {label}"),
            (None, Some(label)) => label.to_string(),
            (Some(provider), None) => format!("{provider} · {kind}"),
            (None, None) => kind.to_string(),
        };
        match item.harness_login {
            true => name,
            false => format!("{name} (needs a terminal once to log in)"),
        }
    }

    /// The text of an offer's button: its label, the yardmaster's pick
    /// marked.
    fn offer_text(offer: &Offer) -> String {
        let name = match offer.label.is_empty() {
            true => offer.model.as_str(),
            false => offer.label.as_str(),
        };
        match offer.for_yardmaster() {
            true => format!("{name} (recommended)"),
            false => name.to_string(),
        }
    }

    /// Whether yardr can lead the login of the yard's harness.
    fn login_led(&self) -> bool {
        self.doctor.as_ref().is_some_and(|doctor| {
            doctor.harnesses().iter().any(|item| {
                item.harness.as_deref() == Some(self.form.harness.as_str()) && item.harness_login
            })
        })
    }

    /// Starts the login yardr leads, and shows each thing it needs as it
    /// asks for it.
    fn log_in(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.as_ref() else {
            return;
        };
        if self.busy.is_some() || self.login.is_some() {
            return;
        }
        self.said = None;
        self.need = None;
        self.page = None;
        cx.notify();
        let login = match Login::start(yardr, &self.form.harness) {
            Ok(login) => login,
            Err(why) => {
                self.said = Some(why);
                return;
            }
        };
        let needs = login.needs.clone();
        self.login = Some(login);
        self._leading = Some(cx.spawn(async move |this, cx| {
            while let Ok(need) = needs.recv().await {
                let went = this.update(cx, |this, cx| this.needed(need, cx));
                if went.is_err() {
                    break;
                }
            }
        }));
    }

    /// The login needs `need` now, or is over.
    fn needed(&mut self, need: Need, cx: &mut Context<Self>) {
        cx.notify();
        match need {
            Need::Page(page) => self.page = Some(page),
            Need::Done { proved, said } => {
                self.leave_login(cx);
                self.step = Step::Start;
                self.said = Some(match (proved, said.is_empty()) {
                    (true, _) => "Logged in, and the harness answers.".to_string(),
                    (false, true) => "Logged in.".to_string(),
                    (false, false) => format!("Logged in, but the harness did not answer: {said}"),
                });
            }
            Need::Failed(why) => {
                self.leave_login(cx);
                self.said = Some(why);
            }
            need => {
                if matches!(need, Need::Input { .. }) {
                    // Afterwards: the window is not to be had from here.
                    let (handle, focus) = (self.handle, self.code.focus_handle(cx));
                    cx.defer(move |cx| {
                        let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                    });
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

    /// The login is over, or left: yardr's input closes, and nothing of
    /// what was typed for it stays in the field.
    fn leave_login(&mut self, cx: &mut Context<Self>) {
        self.login = None;
        self._leading = None;
        self.need = None;
        self.leave_page(cx);
        set_input_value(self.handle, &self.code, String::new(), cx);
    }

    /// The page is done with: the code to type there goes with it, and so
    /// does a selection over that.
    fn leave_page(&mut self, cx: &mut Context<Self>) {
        if self.page.take().is_some_and(|page| page.code.is_some()) {
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
    }

    /// An answer to the login that is underway.
    fn answer(
        &mut self,
        answer: impl FnOnce(&mut Login) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        let Some(login) = self.login.as_mut() else {
            return;
        };
        // What was asked is answered: the next thing the login needs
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

    /// The harness is logged in already, or is logged in in a terminal:
    /// on to starting.
    fn skip_login(&mut self, cx: &mut Context<Self>) {
        self.leave_login(cx);
        self.step = Step::Start;
        self.said = None;
        cx.notify();
    }

    /// Step 4: `yardr up`. What could not be started is said with the one
    /// thing to do, in yardr's words.
    fn start(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.clone() else {
            return;
        };
        let existing = self.existing;
        self.work(
            "starting the yard…",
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
                Ok(up) if up.up && existing => {
                    this.form.yardmaster = named.unwrap_or_else(|| "yardmaster".to_string());
                    this.talk(cx);
                }
                Ok(up) if up.up => this.step = Step::Depot,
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

    /// Asks the system for a folder, and puts it in the field with the
    /// name and the branch it leads to.
    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |this, cx| this.folder_is(&dir, cx)).ok();
        })
        .detach();
    }

    /// The folder is `dir`: the name and the base branch are offered for
    /// it, each to be changed. A repository whose branch cannot be read, for
    /// want of git, is said to be one.
    fn folder_is(&mut self, dir: &Path, cx: &mut Context<Self>) {
        let text = dir.to_string_lossy().into_owned();
        set_input_value(self.handle, &self.folder, text, cx);
        let name = setup::depot_name(dir);
        set_input_value(self.handle, &self.depot, name, cx);
        let path = self.yardr.as_ref().map(|yardr| yardr.path.clone());
        let path = path.unwrap_or_default();
        self.without_git = setup::wants_git(dir, &path).then(|| dir.to_path_buf());
        let branch = match self.without_git {
            Some(_) => String::new(),
            None => setup::branch_of(dir, &path).unwrap_or_default(),
        };
        set_input_value(self.handle, &self.base, branch, cx);
        cx.notify();
    }

    /// The folder in the field is a repository that git is missing for.
    fn lacks_git(&self, cx: &App) -> bool {
        self.without_git
            .as_deref()
            .is_some_and(|dir| dir == Path::new(self.folder.read(cx).value().trim()))
    }

    /// "Check again" at a repository that git is missing for: once git runs,
    /// its branch is offered as a chosen folder's is. Doctor is asked first,
    /// which names the directory where only the login shell finds git.
    fn look_for_git(&mut self, cx: &mut Context<Self>) {
        let (Some(mut yardr), Some(dir)) = (self.yardr.clone(), self.without_git.clone()) else {
            return;
        };
        self.work(
            "looking for git…",
            move || {
                // What doctor refuses is not what is asked here: git is
                // looked for on the PATH there is.
                let _ = yardr.needs();
                let branch = (!setup::wants_git(&dir, &yardr.path))
                    .then(|| setup::branch_of(&dir, &yardr.path).unwrap_or_default());
                (yardr, branch)
            },
            |this, (yardr, branch), cx| {
                this.yardr = Some(yardr);
                let Some(branch) = branch else {
                    return;
                };
                // A branch that was typed meanwhile stays.
                if this.lacks_git(cx) && this.base.read(cx).value().trim().is_empty() {
                    set_input_value(this.handle, &this.base, branch, cx);
                }
                this.without_git = None;
                this.said = Some("git is installed.".to_string());
            },
            cx,
        );
    }

    /// Step 5: the folder becomes a depot, set up from the yard's pack.
    /// A folder that is no git checkout is a depot of the plain kind. A
    /// repository is not set up as one where git does not run: that is said
    /// at the folder.
    fn set_up(&mut self, cx: &mut Context<Self>) {
        if self.lacks_git(cx) {
            return;
        }
        let Some(yardr) = self.yardr.clone() else {
            return;
        };
        let typed = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let (folder, name, base) = (typed(&self.folder), typed(&self.depot), typed(&self.base));
        let dir = PathBuf::from(&folder);
        if !dir.is_absolute() || !dir.is_dir() {
            self.said = Some(match folder.is_empty() {
                true => "A folder is wanted: the one the work is in.".to_string(),
                false => format!("{folder} is no folder on this machine."),
            });
            cx.notify();
            return;
        }
        let (harness, operator) = (self.form.harness.clone(), self.form.operator.clone());
        self.work(
            "setting the folder up…",
            move || {
                // Nothing is asked of yardr for a repository without git: the
                // folder comes back in place of a depot's name.
                if setup::wants_git(&dir, &yardr.path) {
                    return Ok(Err(dir));
                }
                let name = match name.is_empty() {
                    true => setup::depot_name(&dir),
                    false => name,
                };
                // The branch that is typed, else the one the folder has
                // checked out; a folder that is no checkout has none.
                let checkout = setup::branch_of(&dir, &yardr.path);
                let base = match (checkout, base.is_empty()) {
                    (None, _) => None,
                    (Some(_), false) => Some(base),
                    (Some(branch), true) => Some(branch),
                };
                yardr
                    .depot(&name, &dir, base.as_deref(), &harness, &operator)
                    .map(|()| Ok(name))
            },
            |this, made, _| match made {
                Ok(Ok(name)) => {
                    this.made = name;
                    this.step = Step::Bead;
                }
                Ok(Err(dir)) => this.without_git = Some(dir),
                Err(why) => this.said = Some(why),
            },
            cx,
        );
    }

    /// The first bead, handed to the builders, and the person told when
    /// beads land where they asked for it. Then the yardmaster.
    fn first_bead(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.clone() else {
            return;
        };
        let typed = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let (title, goal) = (typed(&self.title), typed(&self.goal));
        if title.is_empty() {
            self.said =
                Some("The work wants a title: a line that says what is to be done.".to_string());
            cx.notify();
            return;
        }
        let (depot, operator, tell) = (self.made.clone(), self.form.operator.clone(), self.tell);
        self.work(
            "handing the work to the yard…",
            move || {
                yardr.bead(&depot, &title, &goal)?;
                match tell {
                    true => yardr.subscribe(&operator, &depot),
                    false => Ok(()),
                }
            },
            |this, made, cx| match made {
                Ok(()) => this.talk(cx),
                Err(why) => this.said = Some(why),
            },
            cx,
        );
    }

    /// The end: the yard is the window's from here on. Where it stands with
    /// its edge is asked first, so that the window opens on what is next.
    fn talk(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.clone() else {
            return;
        };
        self.work(
            "opening the yard…",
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

    /// "Which of these do you have?": a button for each agent people know by
    /// name, all of one size and none chosen for them, with the sentence why
    /// under them for one that cannot be used on this machine. Then, smaller,
    /// the other harnesses that are installed. What a button has no room for,
    /// of the chosen one, is its row: how it comes where installing it takes
    /// more than the press, and what doctor's version check came to.
    fn which(&self, doctor: &Doctor, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let known = doctor.known();
        let marks = known.iter().any(|item| item.installed());
        let agents = known
            .iter()
            .map(|item| self.agent(item, marks, palette, cx));
        let held = known.iter().filter_map(|item| {
            let program = item.program.clone();
            item.unavailable.clone().map(|why| {
                div()
                    .debug_selector(move || format!("setup unavailable {program}"))
                    .text_size(rems(TYPE_META))
                    .child(why)
            })
        });
        let others = doctor.others();
        let others = (!others.is_empty()).then(|| {
            let others = others.into_iter().map(|item| {
                let kind = item.harness.clone().unwrap_or_default();
                let chosen = self.harness.as_deref() == Some(kind.as_str());
                self.blank(format!("setup agent {kind}"))
                    .small()
                    .disabled(self.busy.is_some())
                    .when(chosen, |el| el.bg(palette.open).border_color(palette.faint))
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.text)
                            .child(Self::provider_text(item)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(&kind, cx)))
            });
            div()
                .debug_selector(|| "setup others".to_string())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .text_size(rems(TYPE_META))
                .child("Or one that is installed already")
                .children(others)
        });
        let chosen = doctor.harnesses().into_iter().find(|item| {
            item.harness == self.harness && (!item.installed() || item.version_warning().is_some())
        });
        div()
            .debug_selector(|| "setup which".to_string())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Which of these do you have?"),
            )
            .child(div().grid().grid_cols(4).gap_2().children(agents))
            .children(held)
            .child(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child("footplate installs its program and signs you in on the maker's page. You can add the others later."),
            )
            .children(others)
            .children(chosen.map(|item| self.row(item, palette, cx)))
            .into_any_element()
    }

    /// The button of an agent people know by name: that name, its program
    /// under it, and whether that is installed. `marks` is whether any of them
    /// is, so that the names stand on one line across them.
    fn agent(&self, item: &Item, marks: bool, palette: Palette, cx: &Context<Self>) -> Button {
        let kind = item.harness.clone().unwrap_or_default();
        let chosen = self.harness.as_deref() == Some(kind.as_str());
        let held = item.unavailable.is_some();
        let small = |text: &str| {
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(text.to_string())
        };
        let mark = marks.then(|| match item.installed() {
            true => {
                let kind = kind.clone();
                small("installed").debug_selector(move || format!("setup installed {kind}"))
            }
            false => small("\u{a0}"),
        });
        self.blank(format!("setup agent {kind}"))
            .h_auto()
            .w_full()
            .py_2()
            .disabled(held || self.busy.is_some())
            .when(chosen, |el| el.bg(palette.open).border_color(palette.faint))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(match held {
                                true => palette.faint,
                                false => palette.text,
                            })
                            .child(item.known().unwrap_or_default().to_string()),
                    )
                    .child(small(item.called()))
                    .children(mark),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.choose(&kind, cx)))
    }

    /// A row of what the yard needs: the program, whether it is there,
    /// and where it is missing how it comes: installed from here where
    /// yardr names a way, and else from its maker's page, with the words
    /// yardr has for it and, where it names the command to paste, a button
    /// that copies that command alone. A harness that another program
    /// answers for says so, with what that printed; where the one fetched
    /// stands behind it, the row offers nothing and says what keeps it from
    /// running. A harness whose version flag failed or hung is installed,
    /// with a warning.
    fn row(&self, item: &Item, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let program = item.program.clone();
        // Where doctor gives a file to fetch, on any system: yardr pins one
        // for the machine it runs on, and a machine it pins none for gets
        // none, so that the row is the list it was.
        let can_fetch = item.fetch.is_some()
            && self.means.machine.home.is_some()
            && self.means.machine.own.is_some();
        let shadowed = self.shadowed.contains(&program);
        // A way to get it is wanted: it is missing, and what a fetch left is
        // not standing behind another program.
        let to_get = !item.found && !shadowed;
        let installs = to_get && (can_fetch || (program == "git" && self.means.apple));
        // The one the person said they have, under the question that asked.
        let asked = item.harness.is_some() && self.doctor.as_ref().is_some_and(Doctor::asks);
        let state = item.another_state().unwrap_or_else(|| {
            match (item.found, item.harness.is_some() && !asked) {
                (true, _) => "installed",
                (false, true) => "not installed (one harness is enough)",
                (false, false) if program == "git" => {
                    "not installed (needed only for a folder that is a git repository)"
                }
                (false, false) => "not installed",
            }
            .to_string()
        });
        let mut row = div()
            .flex()
            .flex_col()
            .gap_1()
            .debug_selector({
                let program = program.clone();
                move || format!("setup row {program}")
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(program.clone()),
                    )
                    .child(
                        // It may shrink to the column, and wrap there.
                        div()
                            .min_w_0()
                            .text_color(palette.faint)
                            .child(text_measured(&format!("setup state {program}"), state)),
                    )
                    .children(installs.then(|| self.install_button(&program, palette, cx)))
                    .children(
                        item.page()
                            .filter(|_| to_get)
                            .map(|page| self.page_button(&program, page, palette, cx)),
                    ),
            )
            .children((!asked).then(|| {
                div()
                    .text_sm()
                    .text_color(palette.faint)
                    .child(item.what_for.clone())
            }));
        // What doctor's version check came to, in the window's warn tone:
        // the program that answers as another, and what it printed; what
        // keeps the fetched one from running; a version flag that failed.
        let notes = [
            ("other", item.another_said()),
            ("shadow", item.shadow_said().filter(|_| shadowed)),
            ("warns", item.version_warning()),
        ];
        for (kind, words) in notes {
            let program = program.clone();
            row = row.children(words.map(|words| {
                div()
                    .debug_selector(move || format!("setup {kind} {program}"))
                    .text_sm()
                    .text_color(palette.warn)
                    .child(words)
            }));
        }
        // Installed by hand: how, as yardr says it, and where it names the
        // command to paste, a button that copies that command alone. The
        // line is not squeezed for the button, which would break herdr's
        // address in two: it stands beside the line where there is room,
        // and under it where there is none. A line longer than the column
        // wraps in it.
        if let Some(get) = item.get.as_ref().filter(|_| to_get && !installs) {
            let copy = item
                .command
                .clone()
                .filter(|command| !command.trim().is_empty())
                .map(|command| {
                    self.button(format!("setup copy {program}"), "copy", palette)
                        .on_click(cx.listener(move |this, _, _, cx| this.copy(&command, cx)))
                });
            let selector = format!("setup get {program}");
            row = row.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .text_sm()
                            .child(text_measured(&selector, format!("To install it: {get}")))
                            .debug_selector(move || selector),
                    )
                    .children(copy),
            );
        }
        row.into_any_element()
    }

    /// "install", of the program of doctor's row `program`.
    fn install_button(&self, program: &str, palette: Palette, cx: &mut Context<Self>) -> Button {
        let busy_blocks = !(program == "git" && self.means.apple);
        let id = format!("setup install {program}");
        let program = program.to_string();
        self.button(id, "install", palette)
            .disabled(self.busy.is_some() && busy_blocks)
            .on_click(cx.listener(move |this, _, _, cx| this.install(&program, cx)))
    }

    /// "open its page", the maker's of `program`.
    fn page_button(
        &self,
        program: &str,
        page: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Button {
        let page = page.to_string();
        self.button(format!("setup page {program}"), "open its page", palette)
            .on_click(cx.listener(move |this, _, _, cx| this.open(&page, cx)))
    }

    /// The ways on from a repository that git is missing for: what git's row
    /// offers, and another look.
    fn ways_to_git(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Button> {
        let page = self.doctor.as_ref().and_then(|doctor| {
            let git = doctor.rows().into_iter().find(|item| item.program == "git");
            git.and_then(Item::page)
        });
        let get = match self.means.apple {
            true => Some(self.install_button("git", palette, cx)),
            false => page.map(|page| self.page_button("git", page, palette, cx)),
        };
        let check = self
            .button("setup check".to_string(), "check again", palette)
            .disabled(self.busy.is_some())
            .on_click(cx.listener(|this, _, _, cx| this.look_for_git(cx)));
        get.into_iter().chain([check]).collect()
    }

    /// "copy": puts the command alone, or the sign-in code, on the clipboard,
    /// for a person to paste where it goes, and says so.
    fn copy(&mut self, words: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(words.to_string()));
        self.said = Some("Copied.".to_string());
        cx.notify();
    }

    /// A button of the first run. Callers whose click does nothing while
    /// `self.busy.is_some()` add `.disabled(self.busy.is_some())`.
    fn button(&self, id: String, text: &str, _palette: Palette) -> Button {
        self.blank(id).label(text.to_string())
    }

    /// `button` before it says anything.
    fn blank(&self, id: String) -> Button {
        Button::new(SharedString::from(id.clone()))
            .outline()
            .debug_selector(move || id)
            // A click on a button leaves the keys where they are: in the
            // field the person was typing in, or is about to.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }

    /// The step's onward button: the one filled button, standing as the one
    /// to take, with the keys kept where they are as `button` keeps them.
    /// Disabled, taking no click, while the step is busy or where the step
    /// passes none: a click then would be refused anyway.
    fn onward(
        &self,
        id: String,
        text: &str,
        _palette: Palette,
        click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    ) -> Button {
        let click = match self.busy.is_some() {
            true => None,
            false => click,
        };
        Button::new(SharedString::from(id.clone()))
            .primary()
            .label(text.to_string())
            .debug_selector(move || id)
            .disabled(click.is_none())
            .when_some(click, |el, click| el.on_click(click))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }

    /// A field with its name before it.
    fn typed(
        &self,
        name: &'static str,
        input: &Entity<InputState>,
        _palette: Palette,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(rems(6.)).flex_none().child(name))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .debug_selector(move || format!("setup {name}"))
                    .child(kit_input(input)),
            )
            .into_any_element()
    }

    /// What the step shows.
    fn body(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let faint = |text: &str| {
            div()
                .text_sm()
                .text_color(palette.faint)
                .child(text.to_string())
                .into_any_element()
        };
        let plain = |text: &str| div().child(text.to_string()).into_any_element();
        let mut body: Vec<AnyElement> = Vec::new();
        match self.step {
            Step::Yardr => {
                body.push(faint(
                    "footplate uses the yardr on this machine, the program that runs a yard. Where there is none, it can run yardr's own installer from yardr.dev, which puts it in ~/.local/bin. This needs the network once.",
                ));
                if self.busy.is_none() {
                    let label = match self.said.as_deref() {
                        Some(fetch::NOT_THERE) => "install yardr",
                        _ => "try again",
                    };
                    body.push(
                        self.onward(
                            "setup again".to_string(),
                            label,
                            palette,
                            Some(cx.listener(|this, _, _, cx| this.install_yardr(cx))),
                        )
                        .into_any_element(),
                    );
                }
            }
            Step::Needs => {
                let Some(doctor) = &self.doctor else {
                    if self.busy.is_none() {
                        body.push(
                            self.button("setup check".to_string(), "check again", palette)
                                .on_click(cx.listener(|this, _, _, cx| this.check_again(cx)))
                                .into_any_element(),
                        );
                    }
                    return body;
                };
                let asks = doctor.asks();
                body.push(match asks {
                    true => self.which(doctor, palette, cx),
                    false => faint(
                        "A yard needs herdr, which runs each agent, and one harness, the agent program itself.",
                    ),
                });
                let rows = doctor.rows().into_iter();
                for item in rows.filter(|item| !asks || item.harness.is_none()) {
                    body.push(self.row(item, palette, cx));
                }
                if doctor.server_waits() {
                    body.push(
                        div()
                            .debug_selector(|| "setup server waits".to_string())
                            .text_sm()
                            .text_color(palette.faint)
                            .child("herdr's server is not running yet. That keeps nothing back: starting the yard starts it.")
                            .into_any_element(),
                    );
                }
                let chosen = self.harness.as_deref();
                let (ready, lacks) = (doctor.ready(chosen), doctor.lacks(chosen));
                // Once all is found there is nothing to look at again: the
                // foot is "go on" alone. (The button of a check that got no
                // answer, above, stays.)
                body.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(lacks.then(|| {
                            self.button("setup check".to_string(), "check again", palette)
                                .disabled(self.busy.is_some())
                                .on_click(cx.listener(|this, _, _, cx| this.check_again(cx)))
                        }))
                        .child(
                            self.onward(
                                "setup go on".to_string(),
                                "go on",
                                palette,
                                ready.then(|| {
                                    cx.listener(|this, _, window, cx| this.go_on(window, cx))
                                }),
                            ),
                        )
                        .into_any_element(),
                );
                if !ready {
                    body.push(faint(match (asks, lacks) {
                        (false, _) => {
                            "Going on needs herdr and one harness installed. The page looks again by itself."
                        }
                        (true, true) => {
                            "Going on needs herdr and the one you pick installed. The page looks again by itself."
                        }
                        (true, false) => "To go on, pick the one you have.",
                    }));
                }
            }
            Step::Terminal => {
                let Some(reach) = &self.reach else {
                    return body;
                };
                let (are, them) = match reach.programs.len() {
                    1 => ("is", "it"),
                    _ => ("are", "them"),
                };
                // Each paragraph is named, for the test that holds the rows
                // apart.
                let para = |selector: &'static str, text: String| {
                    div()
                        .debug_selector(move || selector.to_string())
                        .child(text)
                        .into_any_element()
                };
                body.push(para(
                    "setup path why",
                    format!(
                        "{} {are} in ~/.local/bin, which a terminal does not look in. footplate finds {them} there, so nothing here waits on this.",
                        reach.named()
                    ),
                ));
                let shown = reach.shown();
                body.push(para("setup path where", match (&shown, reach.shell.as_deref()) {
                    (Some(file), Some(shell)) => format!(
                        "To have a terminal find {them} too, this line goes in {file}, which {shell} reads when a terminal opens:"
                    ),
                    (None, Some(shell)) => format!(
                        "footplate does not know where {shell} keeps its startup file, so it writes nothing. To have a terminal find {them}, add this line to that file yourself:"
                    ),
                    _ => format!(
                        "footplate does not know which shell a terminal runs here, so it writes nothing. To have a terminal find {them}, add this line to that shell's startup file yourself:"
                    ),
                }));
                let mut line = div()
                    .debug_selector(|| "setup path line".to_string())
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(palette.code)
                    .text_sm()
                    .child(reach.line);
                if let Some(mono) = select::mono(cx) {
                    line = line.font_family(mono);
                }
                body.push(line.into_any_element());
                match shown {
                    Some(file) => {
                        body.push(
                            div()
                                .debug_selector(|| "setup path note".to_string())
                                .text_sm()
                                .text_color(palette.faint)
                                .child(format!(
                                    "footplate adds it only if you say so, as one line at the end of the file, and changes nothing else in it. A terminal opened after that finds {them}."
                                ))
                                .into_any_element(),
                        );
                        body.push(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(self.onward(
                                    "setup path add".to_string(),
                                    &format!("add it to {file}"),
                                    palette,
                                    Some(
                                        cx.listener(|this, _, window, cx| {
                                            this.add_line(window, cx)
                                        }),
                                    ),
                                ))
                                .child(
                                    self.button("setup path later".to_string(), "not now", palette)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.past_terminal(window, cx)
                                        })),
                                )
                                .into_any_element(),
                        );
                    }
                    None => body.push(
                        div()
                            .flex()
                            .child(self.onward(
                                "setup path go on".to_string(),
                                "go on",
                                palette,
                                Some(cx.listener(|this, _, window, cx| {
                                    this.past_terminal(window, cx)
                                })),
                            ))
                            .into_any_element(),
                    ),
                }
            }
            Step::Yard => {
                body.push(self.typed("your name", &self.operator, palette, cx));
                // The person said which they have where setup asked.
                let doctor = self.doctor.as_ref().filter(|doctor| !doctor.asks());
                let kinds = doctor.map(|doctor| {
                    doctor.installed().into_iter().map(|item| {
                        let kind = item.harness.clone().unwrap_or_default();
                        let text = Self::provider_text(item);
                        let chosen = self.harness.as_deref() == Some(kind.as_str());
                        self.button(format!("setup provider {kind}"), &text, palette)
                            .when(chosen, |el| el.bg(palette.open).text_color(palette.text))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                // Choosing a provider resets the pick to its
                                // recommended entry.
                                this.model_pick = this.recommended(&kind);
                                this.harness = Some(kind.clone());
                                cx.notify();
                            }))
                    })
                });
                body.extend(kinds.map(|kinds| {
                    div()
                        .debug_selector(|| "setup providers".to_string())
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(div().w(rems(6.)).flex_none().child("provider"))
                        .children(kinds)
                        .into_any_element()
                }));
                body.push(self.typed("yardmaster", &self.yardmaster, palette, cx));
                let offers = self
                    .harness
                    .as_deref()
                    .and_then(|kind| self.installed_item(kind))
                    .map(|item| item.offers.clone())
                    .unwrap_or_default();
                let picks = offers.iter().map(|offer| {
                    let id = offer.model.clone();
                    let text = Self::offer_text(offer);
                    let chosen = self.model_pick.as_deref() == Some(id.as_str());
                    self.button(format!("setup model {id}"), &text, palette)
                        .when(chosen, |el| el.bg(palette.open).text_color(palette.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model_pick = Some(id.clone());
                            cx.notify();
                        }))
                });
                body.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(div().w(rems(6.)).flex_none().child("model"))
                        .children(picks)
                        .child(
                            self.button(
                                "setup model own".to_string(),
                                "the harness's own choice",
                                palette,
                            )
                            .when(self.model_pick.is_none(), |el| {
                                el.bg(palette.open).text_color(palette.text)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model_pick = None;
                                cx.notify();
                            })),
                        )
                        .into_any_element(),
                );
                body.push(self.typed("another model id", &self.model, palette, cx));
                body.push(
                    div()
                        .debug_selector(|| "setup savvy".to_string())
                        .child("How savvy are you with code and a terminal?")
                        .into_any_element(),
                );
                let styles = setup::STYLES.iter().enumerate().map(|(at, (key, _, _))| {
                    let name = setup::style_name(at);
                    self.button(format!("setup style {key}"), &name, palette)
                        .when(at == self.style, |el| {
                            el.bg(palette.open).text_color(palette.text)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.style = at;
                            cx.notify();
                        }))
                });
                body.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(styles)
                        .into_any_element(),
                );
                body.push(
                    div()
                        .debug_selector(|| "setup style note".to_string())
                        .text_sm()
                        .text_color(palette.faint)
                        .child(setup::STYLES[self.style].2.to_string())
                        .into_any_element(),
                );
                body.push(self.typed("about you", &self.about, palette, cx));
                body.push(
                    div()
                        .debug_selector(|| "setup change later".to_string())
                        .text_sm()
                        .text_color(palette.faint)
                        .child("You can change this and the line about you later, in Yard, under Agents & you.")
                        .into_any_element(),
                );
                body.push(
                    div()
                        .debug_selector(|| "setup yardmaster note".to_string())
                        .text_sm()
                        .text_color(palette.faint)
                        .child("The yardmaster is the agent you talk with: it should run on the strongest model you have. The override and the line about you may stay empty.")
                        .into_any_element(),
                );
                body.push(
                    div()
                        .flex()
                        .child(self.onward(
                            "setup create".to_string(),
                            "create (enter)",
                            palette,
                            Some(cx.listener(|this, _, _, cx| this.create(cx))),
                        ))
                        .into_any_element(),
                );
            }
            Step::Login => {
                let kind = self.form.harness.clone();
                match (&self.login, self.login_led()) {
                    (None, true) => {
                        body.push(plain(&format!(
                            "The yard is created. Its agents run on {kind}, which wants to be logged in to its maker with your account. footplate keeps nothing of that login."
                        )));
                        body.push(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(self.onward(
                                    "setup log in".to_string(),
                                    "log in",
                                    palette,
                                    Some(cx.listener(|this, _, _, cx| this.log_in(cx))),
                                ))
                                .child(
                                    self.button(
                                        "setup logged in".to_string(),
                                        "it is logged in already",
                                        palette,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| this.skip_login(cx))),
                                )
                                .into_any_element(),
                        );
                    }
                    (None, false) => {
                        body.push(plain(&format!(
                            "The yard is created. Its agents run on {kind}, which needs a terminal once to log in: start {kind} in a terminal and log in on its own screen. That is needed once, and nothing else here needs a terminal."
                        )));
                        body.push(
                            div()
                                .flex()
                                .child(self.onward(
                                    "setup logged in".to_string(),
                                    "it is logged in",
                                    palette,
                                    Some(cx.listener(|this, _, _, cx| this.skip_login(cx))),
                                ))
                                .into_any_element(),
                        );
                    }
                    (Some(_), _) => body.extend(self.login_asks(palette, cx)),
                }
            }
            Step::Start => {
                body.push(plain(
                    "Starting the yard starts herdr's server, the yard's own, and the yardmaster.",
                ));
                body.push(
                    div()
                        .flex()
                        .child(self.onward(
                            "setup start".to_string(),
                            "start the yard",
                            palette,
                            Some(cx.listener(|this, _, _, cx| this.start(cx))),
                        ))
                        .into_any_element(),
                );
            }
            Step::Depot => {
                body.push(plain(
                    "The yard runs. Which folder is the work in? A git repository is worked on branches; any other folder is worked in as it is.",
                ));
                body.push(self.typed("folder", &self.folder, palette, cx));
                let lacks_git = self.lacks_git(cx);
                body.extend(lacks_git.then(|| {
                    div()
                        .debug_selector(|| "setup no git".to_string())
                        .text_color(palette.warn)
                        .child("This folder is a git repository, and git is not installed here.")
                        .into_any_element()
                }));
                let (ways, choose) = match lacks_git {
                    true => (self.ways_to_git(palette, cx), "choose another folder…"),
                    false => (Vec::new(), "choose a folder…"),
                };
                body.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(ways)
                        .child(
                            self.button("setup choose".to_string(), choose, palette)
                                .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx))),
                        )
                        .into_any_element(),
                );
                body.push(self.typed("name", &self.depot, palette, cx));
                body.push(self.typed("base branch", &self.base, palette, cx));
                body.push(faint(
                    "With no name the folder's is taken, and with no branch the one the folder has checked out. A folder that is no git repository has none.",
                ));
                body.push(self.foot(
                    "setup set up",
                    "set up (enter)",
                    Self::set_up,
                    !lacks_git,
                    palette,
                    cx,
                ));
            }
            Step::Bead => {
                body.push(plain(&format!(
                    "{} is set up. What is the first thing to do there? The builders take it from here, and the yardmaster tells you how it goes.",
                    self.made
                )));
                body.push(self.typed("title", &self.title, palette, cx));
                body.push(self.typed("done when", &self.goal, palette, cx));
                body.push(
                    div()
                        .flex()
                        .child(
                            self.button(
                                "setup tell".to_string(),
                                match self.tell {
                                    true => "☑ tell me when work lands",
                                    false => "☐ tell me when work lands",
                                },
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tell = !this.tell;
                                cx.notify();
                            })),
                        )
                        .into_any_element(),
                );
                body.push(self.foot(
                    "setup hand on",
                    "hand it on (enter)",
                    Self::first_bead,
                    true,
                    palette,
                    cx,
                ));
            }
        }
        body
    }

    /// The step's own button, with the way past the step beside it: the
    /// yard is whole without a depot, and the yardmaster sets one up in
    /// conversation.
    fn foot(
        &self,
        id: &str,
        text: &str,
        does: fn(&mut Self, &mut Context<Self>),
        available: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let click = available.then(|| cx.listener(move |this, _, _, cx| does(this, cx)));
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(self.onward(id.to_string(), text, palette, click))
            .child(
                self.button("setup later".to_string(), "not now", palette)
                    .disabled(self.busy.is_some())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.busy.is_none() {
                            this.talk(cx)
                        }
                    })),
            )
            .into_any_element()
    }

    /// What the login that is underway needs: the ways to log in as
    /// buttons, the page as a button with the code to type there, the code
    /// the page gives as a field, and the question before the one real call.
    fn login_asks(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut asks: Vec<AnyElement> = Vec::new();
        if let Some(page) = &self.page {
            let url = page.url.clone();
            asks.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    // A device sign-in opens no page by itself.
                    .child(match page.code {
                        Some(_) => "Sign in on the harness's page.",
                        None => "Sign in on the harness's page. It may have opened by itself.",
                    })
                    .children(page.note.clone().map(|note| {
                        div()
                            .debug_selector(|| "setup page note".to_string())
                            .child(note)
                    }))
                    .child(
                        div().flex().child(
                            self.button("setup page".to_string(), "open the page", palette)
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
                                self.button("setup copy code".to_string(), "copy", palette)
                                    .on_click(
                                        cx.listener(move |this, _, _, cx| this.copy(&code, cx)),
                                    ),
                            ),
                    )
                    .into_any_element()
            }));
        }
        match &self.need {
            None => asks.push(
                div()
                    .text_color(palette.faint)
                    .child("waiting for the login…")
                    .into_any_element(),
            ),
            Some(Need::Choose { text, options }) => {
                asks.push(div().child(text.clone()).into_any_element());
                let options = options.iter().enumerate().map(|(at, option)| {
                    let chosen = option.clone();
                    self.button(format!("setup method {at}"), option, palette)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let chosen = chosen.clone();
                            this.answer(move |login| login.choose(&chosen), cx)
                        }))
                });
                asks.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(options)
                        .into_any_element(),
                );
            }
            Some(Need::Input { .. }) => {
                asks.push(
                    div()
                        .child("If the page gives you a code, put it in here. It is passed on to the harness and kept nowhere.")
                        .into_any_element(),
                );
                asks.push(self.typed("code", &self.code, palette, cx));
                asks.push(
                    div()
                        .flex()
                        .child(self.onward(
                            "setup code".to_string(),
                            "send (enter)",
                            palette,
                            Some(cx.listener(|this, _, window, cx| this.give_code(window, cx))),
                        ))
                        .into_any_element(),
                );
            }
            Some(Need::Confirm { text }) => {
                asks.push(div().child(text.clone()).into_any_element());
                asks.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(self.onward(
                            "setup prove".to_string(),
                            "check it",
                            palette,
                            Some(cx.listener(|this, _, _, cx| {
                                this.answer(|login| login.confirm(true), cx)
                            })),
                        ))
                        .child(
                            self.button("setup no proof".to_string(), "go on without", palette)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.answer(|login| login.confirm(false), cx)
                                })),
                        )
                        .into_any_element(),
                );
            }
            // These end a login, and are not kept as a need.
            Some(Need::Page(_)) | Some(Need::Done { .. }) | Some(Need::Failed(_)) => {}
        }
        asks.push(
            div()
                .flex()
                .child(
                    Button::new("setup stop login")
                        .outline()
                        .label("stop this login")
                        .debug_selector(|| "setup stop login".to_string())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.leave_login(cx);
                            // What is said is of the login that is left:
                            // its code was copied, say.
                            this.said = None;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );
        asks
    }
}

/// What the new check found that the last one did not, in words: git,
/// herdr and harnesses by program ("herdr is installed."). None where
/// nothing arrived, or where no check came before.
fn arrival_words(before: Option<&Doctor>, after: &Doctor) -> Option<String> {
    let before = before?;
    let found_before = |program: &str| {
        before
            .rows()
            .iter()
            .any(|item| item.program.as_str() == program && item.found)
    };
    let names: Vec<&str> = after
        .rows()
        .iter()
        .filter(|item| item.found && !found_before(item.program.as_str()))
        .map(|item| item.program.as_str())
        .collect();
    match names.split_last() {
        None => None,
        Some((last, [])) => Some(format!("{last} is installed.")),
        Some((last, rest)) => Some(format!("{} and {last} are installed.", rest.join(", "))),
    }
}

impl Render for FirstRun {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::now(window, cx);
        div()
            .id("first run")
            .track_focus(&self.focus)
            .flex_1()
            .min_w_0()
            .h_full()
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
                        .w(rems(36.))
                        .max_w_full()
                        .mx_auto()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(palette.faint)
                                                .child("Set up a yard on this machine"),
                                        )
                                        .child(
                                            div()
                                                .debug_selector(|| "setup step".to_string())
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(format!(
                                                    "{} of {STEPS} · {}",
                                                    self.step.number(),
                                                    self.step.title()
                                                )),
                                        ),
                                )
                                .child(
                                    Button::new("setup leave")
                                        .outline()
                                        .label("leave (esc)")
                                        .debug_selector(|| "setup leave".to_string())
                                        .on_click(cx.listener(|this, _, _, cx| this.leave(cx))),
                                ),
                        )
                        .children(self.body(palette, cx))
                        .children(self.busy.as_ref().map(|busy| {
                            div()
                                .debug_selector(|| "setup busy".to_string())
                                .text_color(palette.faint)
                                .child(busy.clone())
                        }))
                        .children(self.said.as_ref().map(|said| {
                            div()
                                .debug_selector(|| "setup said".to_string())
                                .child(said.clone())
                        }))
                        .children(self.again_in.map(|left| {
                            div()
                                .debug_selector(|| "setup again".to_string())
                                .text_color(palette.faint)
                                .child(format!("Looking again in {left}s"))
                        })),
                ),
            )
    }
}

#[cfg(test)]
impl FirstRun {
    /// The provider row as drawn: each installed harness's kind with
    /// its button's text.
    pub fn provider_buttons(&self) -> Vec<(String, String)> {
        self.doctor
            .iter()
            .flat_map(|doctor| doctor.installed())
            .map(|item| {
                (
                    item.harness.clone().unwrap_or_default(),
                    Self::provider_text(item),
                )
            })
            .collect()
    }

    /// The model pick as drawn: each button's picked id (None is the
    /// harness's own choice) with its text.
    pub fn model_buttons(&self) -> Vec<(Option<String>, String)> {
        let mut buttons: Vec<(Option<String>, String)> = self
            .harness
            .as_deref()
            .and_then(|kind| self.installed_item(kind))
            .map(|item| item.offers.clone())
            .unwrap_or_default()
            .iter()
            .map(|offer| (Some(offer.model.clone()), Self::offer_text(offer)))
            .collect();
        buttons.push((None, "the harness's own choice".to_string()));
        buttons
    }

    /// The picked model id: None is the harness's own choice, which a
    /// typed model id still wins over.
    pub fn picked_model(&self) -> Option<String> {
        self.model_pick.clone()
    }

    /// The kind of the harness that is chosen.
    pub fn chosen(&self) -> Option<String> {
        self.harness.clone()
    }

    /// What a test types in the field `name`.
    pub fn type_in(&mut self, name: &str, text: &str, cx: &mut Context<Self>) {
        let field = match name {
            "your name" => &self.operator,
            "yardmaster" => &self.yardmaster,
            "another model id" => &self.model,
            "about you" => &self.about,
            "code" => &self.code,
            "folder" => &self.folder,
            "name" => &self.depot,
            "base branch" => &self.base,
            "title" => &self.title,
            "done when" => &self.goal,
            other => panic!("the first run has no field {other}"),
        };
        set_input_value(self.handle, field, text.to_string(), cx);
    }

    /// What stands in the field `name`.
    pub fn typed_in(&self, name: &str, cx: &App) -> String {
        let field = match name {
            "your name" => &self.operator,
            "code" => &self.code,
            "name" => &self.depot,
            "base branch" => &self.base,
            other => panic!("the first run has no field {other}"),
        };
        field.read(cx).value().to_string()
    }

    /// The folder is `dir`, as the system's chooser gives one.
    pub fn chose(&mut self, dir: &Path, cx: &mut Context<Self>) {
        self.folder_is(dir, cx);
    }

    /// What the terminal's step offers, where it has anything to do.
    pub fn reach(&self) -> Option<Reach> {
        self.reach.clone()
    }

    /// The PATH of what is started.
    pub fn path(&self) -> Option<std::ffi::OsString> {
        self.yardr.as_ref().map(|yardr| yardr.path.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A doctor whose machine holds `items`, each found or not; a harness
    /// carries its kind. Read as JSON, as yardr's answer is.
    fn doctor(items: &[(&str, bool, Option<&str>)]) -> Doctor {
        let machine: Vec<serde_json::Value> = items
            .iter()
            .map(|(program, found, harness)| {
                serde_json::json!({
                    "program": program,
                    "found": found,
                    "harness": harness,
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({"machine": machine})).unwrap()
    }

    #[test]
    fn arrival_words_names_each_arrival_in_its_own_shape() {
        let git = doctor(&[("git", true, None)]);
        assert_eq!(
            arrival_words(
                Some(&git),
                &doctor(&[("git", true, None), ("herdr", true, None)])
            ),
            Some("herdr is installed.".to_string())
        );
        let herdr = doctor(&[("herdr", true, None)]);
        assert_eq!(
            arrival_words(
                Some(&herdr),
                &doctor(&[("git", true, None), ("herdr", true, None)])
            ),
            Some("git is installed.".to_string())
        );
        let bare = doctor(&[("git", true, None), ("herdr", true, None)]);
        assert_eq!(
            arrival_words(
                Some(&bare),
                &doctor(&[
                    ("git", true, None),
                    ("herdr", true, None),
                    ("claude", true, Some("claude")),
                ])
            ),
            Some("claude is installed.".to_string())
        );
    }

    #[test]
    fn arrival_words_joins_several_and_says_nothing_otherwise() {
        let bare = doctor(&[("git", true, None)]);
        assert_eq!(
            arrival_words(
                Some(&bare),
                &doctor(&[
                    ("git", true, None),
                    ("herdr", true, None),
                    ("claude", true, Some("claude")),
                    ("codex", true, Some("codex")),
                ])
            ),
            Some("herdr, claude and codex are installed.".to_string())
        );
        // Nothing arrived: still missing, or as it was.
        assert_eq!(arrival_words(Some(&bare), &bare), None);
        // The first check has no check before it: nothing is new.
        assert_eq!(
            arrival_words(None, &doctor(&[("git", true, None), ("herdr", true, None)])),
            None
        );
    }
}
