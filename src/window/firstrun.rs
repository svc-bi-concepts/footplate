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
//! the window opens the last step, "Use It From Your Phone", which acts on
//! the open yard (edge.rs), or the yardmaster's conversation where the yard
//! is connected already.

use std::any::Any;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, AnyWindowHandle, App, ClickEvent, ClipboardItem, Context, Div, Entity,
    EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton, PathPromptOptions, Pixels,
    ScrollHandle, SharedString, Stateful, Task, Window, div, prelude::*, px, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _,
    button::Button,
    input::{InputEvent, InputState},
    spinner::Spinner,
};

use super::agents::form;
use super::keys::{MAC, spell};
use super::metrics::{ALONE_WIDTH, CONTROL_ROW_H, PANE_HEAD, PANE_SIDE, ROW_ONE};
use super::ui::{self, input as kit_input, set_input_value};
use super::yard::YardEntry;
use crate::audio::Input;
use crate::feedback::Project;
use crate::fetch::{self, Machine};
use crate::select::{self, Selection};
use crate::setup::{self, Added, Doctor, Form, Item, Login, Need, Offer, Page, Reach, Yardr};
use crate::theme::{LINE_QUESTION, Palette, TYPE_BODY, TYPE_META, TYPE_QUESTION};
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
    /// Whether the system has an item of footplate's outside the window: in
    /// the menu bar, or in a desktop's tray ([`has_tray`]).
    pub tray: bool,
    /// Whether the window draws its key hints where the person has not
    /// chosen (`Settings::key_hints` is none): this system's default,
    /// `settings::key_hints_default`. A test draws them, so that it finds
    /// the bars and the caps where they stand.
    pub hints: bool,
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
    /// How long a card that opened by itself takes no answer
    /// (`Footplate::card_held`): what is pressed in that time was meant for
    /// the card before it. Nothing in a test, which answers the next card at
    /// once, but in the one that tries the hold.
    pub card_hold: Duration,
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
    /// Whether the frame the window is moved or resized to is kept in the
    /// settings, for the next launch to open in (place.rs). Shut in a
    /// test's window unless the test opens it, so that no test's settings
    /// gain a frame from a resize, and in a debug build's shot, whose
    /// window has the size its pictures are taken at.
    pub place: bool,
    /// Puts whether the system asks for less motion in `App::reduce_motion`,
    /// which gpui and the kit draw by. Asked as the window opens and each
    /// time it comes to the front, since a Mac and Windows say nothing when
    /// it changes. A test and a picture have no motion.
    pub motion: Rc<dyn Fn(&mut App)>,
    /// What only the system does for the menus' commands. Shut in a test,
    /// whose platform hides, minimizes and shows no file: one that asks for
    /// something stands in for it, and notes what it was asked.
    pub system: Systems,
}

/// What the system is asked to do for a command.
#[derive(Clone, Debug, PartialEq)]
pub enum SystemAct {
    Hide,
    HideOthers,
    ShowAll,
    Minimize,
    Zoom,
    BringAllToFront,
    /// The window closes, where closing it hides nothing.
    Close,
    /// The file is shown in its folder.
    Reveal(PathBuf),
}

/// Does a [`SystemAct`].
pub type Systems = Rc<dyn Fn(SystemAct, &mut Window, &mut App)>;

/// The system's answer to each.
#[cfg(not(test))]
fn system(act: SystemAct, window: &mut Window, cx: &mut App) {
    match act {
        SystemAct::Hide => cx.hide(),
        SystemAct::HideOthers => cx.hide_other_apps(),
        SystemAct::ShowAll => cx.unhide_other_apps(),
        SystemAct::Minimize => window.minimize_window(),
        SystemAct::Zoom => window.zoom_window(),
        SystemAct::BringAllToFront => {
            cx.activate(true);
            window.activate_window();
        }
        SystemAct::Close => window.remove_window(),
        // Settings nobody changed have no file yet: their folder then.
        SystemAct::Reveal(file) => match (file.exists(), file.parent()) {
            (false, Some(folder)) => cx.reveal_path(folder),
            _ => cx.reveal_path(&file),
        },
    }
}

/// Whether footplate draws an item in the menu bar or the tray of `os`, as
/// `std::env::consts::OS` names it: everywhere but on Windows.
pub(crate) fn has_tray(os: &str) -> bool {
    os != "windows"
}

impl Means {
    /// This machine's.
    pub fn real() -> Means {
        // Tests look at no machine, and fetch nothing: a test that reaches
        // out for yardr stands in for it.
        #[cfg(not(test))]
        let machine = Machine::here();
        #[cfg(test)]
        let machine = match std::env::var_os("SHOT_OUT") {
            // A picture's run has a home of its own, with the canned yardr.
            Some(_) => Machine::here(),
            None => Machine::default(),
        };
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
            tray: has_tray(std::env::consts::OS),
            // Tests draw the hints on every system: they find the bars and
            // the key caps by their selectors.
            #[cfg(not(test))]
            hints: crate::settings::key_hints_default(cfg!(target_os = "macos")),
            #[cfg(test)]
            hints: true,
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
            card_hold: Duration::from_millis(500),
            #[cfg(test)]
            card_hold: Duration::ZERO,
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
            // None but where a shot poses one, which no test runs under.
            web: Rc::new(|| super::pages::shot_engine().unwrap_or(super::pages::Engine::None)),
            // A test's window keeps no frame: one that tries the keeping
            // opens the door itself.
            #[cfg(not(test))]
            place: !super::place::posed(),
            #[cfg(test)]
            place: false,
            // The kit asks the system: Reduce Motion on a Mac, Animation
            // effects on Windows, the desktop's portal on Linux, each behind
            // its cfg with the rule beside it (gpui-base's reduce_motion.rs).
            motion: Rc::new(|cx| match cfg!(test) || super::place::posed() {
                true => cx.set_reduce_motion(true),
                false => gpui_kit::base::apply_system_reduce_motion(cx),
            }),
            #[cfg(not(test))]
            system: Rc::new(system),
            #[cfg(test)]
            system: Rc::new(|_, _, _| {}),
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

impl Step {
    fn title(self) -> &'static str {
        match self {
            Step::Yardr => "Install yardr",
            Step::Needs => "What a Yard Needs",
            Step::Terminal => "Your Terminal",
            Step::Yard => "Create Your Yard",
            Step::Login => "Log In Your Agents",
            Step::Start => "Start the Yard",
            Step::Depot => "Choose a Folder",
            Step::Bead => "A First Piece of Work",
        }
    }
}

/// The steps this machine takes, in order, once doctor has said what it
/// has: the terminal's only where a terminal does not find the programs,
/// and nothing of a new yard where the machine has one. Before the check
/// nobody knows how many there are.
fn steps(doctor: Option<&Doctor>, terminal: bool) -> Option<Vec<Step>> {
    let yard = doctor?.yard;
    let mut steps = vec![Step::Yardr, Step::Needs];
    steps.extend(terminal.then_some(Step::Terminal));
    match yard {
        true => steps.push(Step::Start),
        false => steps.extend([
            Step::Yard,
            Step::Login,
            Step::Start,
            Step::Depot,
            Step::Bead,
        ]),
    }
    Some(steps)
}

/// Where the person is in `steps`, as the head says it.
fn place_of(step: Step, steps: Option<&[Step]>) -> String {
    let at =
        steps.and_then(|steps| Some((steps.iter().position(|one| *one == step)?, steps.len())));
    match at {
        Some((at, of)) => format!("Step {} of {of}", at + 1),
        // What the machine has is the second step however many follow.
        None if step == Step::Needs => "Step 2".to_string(),
        None => "Step 1".to_string(),
    }
}

/// How yardr says a program is installed by hand, with the command it names
/// taken out of the middle: what stands before the command and what stands
/// after it, every word as sent. Where the command is not in the line, the
/// line is whole and stands before it.
fn around(get: &str, command: Option<&str>) -> (String, String) {
    match command.and_then(|command| get.split_once(command)) {
        Some((before, after)) => (before.trim().to_string(), after.trim().to_string()),
        None => (get.to_string(), String::new()),
    }
}

/// The least and the most height of the column in a window `high` pixels
/// high: least enough that the title and the foot stay where they are from
/// one short step to the next, and at most what the window's top line and a
/// margin leave, past which the step's body scrolls.
fn column_heights(high: Pixels, rem: Pixels) -> (Pixels, Pixels) {
    let most = (high - px(PANE_HEAD + COLUMN_OVER + COLUMN_UNDER)).max(px(0.));
    ((rem * COLUMN_LEAST).min(most), most)
}

/// The room over and under the column, in pixels, and its least height, in
/// rems.
const COLUMN_OVER: f32 = 8.;
const COLUMN_UNDER: f32 = 20.;
const COLUMN_LEAST: f32 = 27.;

/// What a press on a command's "Copy" says.
const COPIED: &str = "Copied.";

/// Where what was chosen here is changed later, by the name that place has.
fn change_later() -> String {
    format!(
        "You can change this and the line about you later, in Yard, under {}.",
        YardEntry::AgentsYou.title()
    )
}

/// What a step shows: what it says and asks, and its acts at the foot's
/// trailing end, the one to take last.
#[derive(Default)]
struct Shown {
    body: Vec<AnyElement>,
    acts: Vec<AnyElement>,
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
    /// Whether that check found the terminal's step to be one of this
    /// machine's: the count of steps keeps it once it is answered.
    terminal: bool,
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
    /// The harness that pick is of: with another one chosen since, the pick
    /// begins anew at what that one recommends.
    modelled: Option<String>,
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
    /// Whether "Advanced" is open.
    advanced: bool,
    /// The person left, and may come back to what stands here: nothing looks
    /// again by itself meanwhile, and what ends does not take the window.
    left: bool,
    /// The step's body, which scrolls where the window is low, and the step
    /// it was drawn for last.
    scroll: ScrollHandle,
    scrolled: Option<Step>,
    /// What was said and what runs, which scrolls where yardr had much to
    /// say in a low window.
    news: ScrollHandle,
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
        // The steps after it, and this one with its defaults open, by the
        // name FOOTPLATE_SHOT_STEP has for it.
        match std::env::var("FOOTPLATE_SHOT_STEP").as_deref() {
            Ok("advanced") => this.advanced = true,
            Ok("login" | "left") => this.step = Step::Login,
            Ok("code") => {
                this.step = Step::Login;
                this.page = Some(Page {
                    url: "https://claude.com/cai/oauth/authorize".to_string(),
                    ..Page::default()
                });
                this.need = Some(Need::Input {
                    text: "Paste the code".to_string(),
                });
            }
            Ok("folder") => {
                this.step = Step::Depot;
                for (field, text) in [
                    (&this.folder, "/Users/jo/essays"),
                    (&this.depot, "essays"),
                    (&this.base, "main"),
                ] {
                    field.update(cx, |field, cx| field.set_value(text, window, cx));
                }
            }
            Ok("work") => {
                this.step = Step::Bead;
                this.made = "essays".to_string();
            }
            Ok("refused") => {
                this.said = Some("yardr init: the directory /Users/jo/.yardr holds files that are not a yard's: config.old, notes.txt and 14 more.\nMove them somewhere else, or name another directory for the yard with --home.\nNothing was written.\nThe same words are in /Users/jo/.yardr/log/init.log, with the whole list of the files and when each was written last.".to_string());
            }
            _ => {}
        }
        this.form.harness = "claude".to_string();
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
        this.terminal = true;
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
            terminal: false,
            shadowed: Vec::new(),
            existing: false,
            form: Form::default(),
            operator: field("Jo", name, window, cx),
            yardmaster: field("yardmaster", "yardmaster", window, cx),
            model: field("The pick above stands", "", window, cx),
            about: field("I teach history and do not read code", "", window, cx),
            harness: None,
            model_pick: None,
            modelled: None,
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
            advanced: false,
            left: false,
            scroll: ScrollHandle::new(),
            scrolled: None,
            news: ScrollHandle::new(),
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
        self.news.set_offset(gpui::point(px(0.), px(0.)));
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
        self.stand(Step::Yardr, cx);
        let find = self.means.yardr.clone();
        self.work(
            "Looking for yardr…",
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
        let installing = "Installing yardr…".to_string();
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
        self.stand(Step::Needs, cx);
        self.stop_looking();
        // A Mac and a Linux box both fetch programs to `~/.local/bin`. What
        // `reach` asks (the shell's file, and a Mac's login shell) is asked
        // here, beside doctor, and not when "go on" is pressed; so is the
        // file a fetch left, which the rows would otherwise read as they are
        // drawn.
        let (machine, apple) = (self.means.machine.clone(), self.means.apple);
        self.work(
            "Checking this machine…",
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
                this.terminal = reach.is_some();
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
        if self.left {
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
        let fetching = format!("Fetching {program} {} from {host}…", wanted.version);
        let installing = format!("Installing {program}…");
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
                            busy.starts_with("Fetching ") || busy.starts_with(&installing)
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
            self.stand(Step::Terminal, cx);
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
        self.reach = None;
        self.past_programs(window, cx);
        // Beside what the step after it says of itself.
        self.said = Some(match self.said.take() {
            Some(next) => format!("{said}\n{next}"),
            None => said,
        });
        cx.notify();
    }

    /// "Back", from a step before anything is written: the terminal's, or the
    /// yard's form. What was typed and chosen stays.
    fn back(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let step = match self.step {
            Step::Terminal => Step::Needs,
            Step::Yard if self.reach.is_some() => Step::Terminal,
            Step::Yard => Step::Needs,
            _ => return,
        };
        self.said = None;
        self.stand(step, cx);
        cx.notify();
    }

    /// The first run stands at `step`. The keys go with it where they were
    /// in it: to the first field of a step that is a form, and else to the
    /// first run itself, since the field that had them is gone, and nothing
    /// would hear Esc.
    fn stand(&mut self, step: Step, cx: &mut Context<Self>) {
        if self.step == step {
            return;
        }
        self.step = step;
        let to = match step {
            Step::Yard => self.operator.focus_handle(cx),
            Step::Depot => self.folder.focus_handle(cx),
            Step::Bead => self.title.focus_handle(cx),
            _ => self.focus.clone(),
        };
        self.hand_keys(to, cx);
    }

    /// Gives the keys to `to` where the first run has them now.
    fn hand_keys(&self, to: FocusHandle, cx: &mut Context<Self>) {
        let (handle, own) = (self.handle, self.focus.clone());
        // Afterwards: the window is not to be had from here.
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                if own.contains_focused(window, cx) {
                    window.focus(&to, cx);
                }
            });
        });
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
            self.stand(Step::Start, cx);
            self.said = Some("This machine has a yard already, which is not running.".to_string());
            cx.notify();
            return;
        }
        // What was picked before stands for as long as the machine has it:
        // the person may have come back to this step.
        let modelled = self.modelled == self.harness;
        let picked = (self.harness.as_deref().filter(|_| modelled)).and_then(|kind| {
            let offers = &self.installed_item(kind)?.offers;
            let pick = self.model_pick.as_deref();
            Some(pick.is_none_or(|pick| offers.iter().any(|offer| offer.model == pick)))
        });
        if picked != Some(true) {
            // Where the person was asked which agent they have, that is the
            // one; else the form asks, with the first of them chosen.
            let harness = match picked.is_some() || doctor.asks() {
                true => self.harness.clone(),
                false => (doctor.installed().first()).and_then(|item| item.harness.clone()),
            };
            self.modelled = harness.clone();
            self.model_pick = harness.as_deref().and_then(|kind| self.recommended(kind));
            self.harness = harness;
        }
        self.stand(Step::Yard, cx);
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
            "Creating the yard…",
            move || yardr.init(&asked),
            move |this, created, cx| match created {
                Ok(()) => {
                    this.yardr = Some(made);
                    this.form = form;
                    this.stand(Step::Login, cx);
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
                self.stand(Step::Start, cx);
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
        self.hand_keys(self.focus.clone(), cx);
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
        let answered = answer(login);
        self.hand_keys(self.focus.clone(), cx);
        if let Err(why) = answered {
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
        self.stand(Step::Start, cx);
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
            "Starting the yard…",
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
                Ok(up) if up.up => this.stand(Step::Depot, cx),
                Ok(up) => this.said = Some(up.not_started().join("\n")),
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
            "Looking for git…",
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
            "Setting up the folder…",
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
            |this, made, cx| match made {
                Ok(Ok(name)) => {
                    this.made = name;
                    this.stand(Step::Bead, cx);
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
            "Handing the work to the yard…",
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
    /// its edge is asked first, so that the window opens on what is next. One
    /// that was left meanwhile ends quietly: the person is somewhere else.
    fn talk(&mut self, cx: &mut Context<Self>) {
        let Some(yardr) = self.yardr.clone().filter(|_| !self.left) else {
            return;
        };
        self.work(
            "Opening the yard…",
            move || yardr.edge_status(),
            |this, edge, cx| {
                if this.left {
                    return;
                }
                cx.emit(Ended::Talking {
                    yardmaster: this.form.yardmaster.clone(),
                    edge,
                })
            },
            cx,
        );
    }

    /// The person leaves the first run where it stands: a login that is
    /// underway ends, and its code is kept nowhere. The rest that was typed
    /// and done stays for as long as the window runs ([`FirstRun::resume`]).
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.leave_login(cx);
        self.stop_looking();
        self.said = None;
        self.left = true;
        cx.emit(Ended::Left);
    }

    /// Whether what stands here can be gone on with, for the yard at
    /// `socket`: one that ran already has its own way in.
    pub fn resumes(&self, socket: &Path) -> bool {
        socket.parent().is_some_and(|home| home == self.home)
            && !matches!(self.step, Step::Depot | Step::Bead)
    }

    /// Whether the yard is there and has not run yet: what is left of the
    /// setup is its login and its start, and what follows them.
    pub fn made(&self) -> bool {
        matches!(self.step, Step::Login | Step::Start)
    }

    /// The person is back. A yard that was created is gone on with where it
    /// was left. Before that the machine is looked at again, since what it
    /// has may have changed, and the fields are as they were typed.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        self.left = false;
        match self.step {
            _ if self.busy.is_some() => {}
            Step::Login | Step::Start | Step::Depot | Step::Bead => {}
            _ if self.yardr.is_none() => self.find(cx),
            _ => self.check_again(cx),
        }
        cx.notify();
    }

    /// "Which of these do you have?": a button for each agent people know by
    /// name, all of one size and none chosen for them, with the sentence why
    /// under them for one that cannot be used on this machine. Then, smaller,
    /// the other harnesses that are installed.
    fn which(&self, doctor: &Doctor, palette: Palette, cx: &mut Context<Self>) -> Div {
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
                    .child(why)
            })
        });
        let others = doctor.others();
        let others = (!others.is_empty()).then(|| {
            let rows = others.into_iter().enumerate().map(|(at, item)| {
                let kind = item.harness.clone().unwrap_or_default();
                let chosen = self.harness.as_deref() == Some(kind.as_str());
                choice_row(
                    format!("setup agent {kind}"),
                    Self::provider_text(item),
                    chosen,
                    at == 0,
                    palette,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.choose(&kind, cx)))
            });
            labelled("Or one that is installed already")
                .child(ui::group("setup others", palette).children(rows))
        });
        div()
            .debug_selector(|| "setup which".to_string())
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Which of these do you have?"),
            )
            .child(div().grid().grid_cols(4).gap_2().children(agents))
            .children(held)
            .child(said_quietly(
                "footplate installs its program and signs you in on the maker's page. You can add the others later.",
                palette,
            ))
            .children(others)
    }

    /// The button of an agent people know by name: that name, its program
    /// under it, and whether that is installed. `marks` is whether any of them
    /// is, so that the names stand on one line across them.
    fn agent(&self, item: &Item, marks: bool, palette: Palette, cx: &Context<Self>) -> Button {
        let kind = item.harness.clone().unwrap_or_default();
        let id = format!("setup agent {kind}");
        let selector = id.clone();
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
                small("Installed").debug_selector(move || format!("setup installed {kind}"))
            }
            false => small("\u{a0}"),
        });
        kept(Button::new(SharedString::from(id)))
            .debug_selector(move || selector.clone())
            .accessibility_label(item.known().unwrap_or_default().to_string())
            .h_auto()
            .w_full()
            .px_1()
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
                            .font_weight(FontWeight::SEMIBOLD)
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
    /// yardr has for it and, where it names the command to paste, that
    /// command on its own with a button that copies it alone. A harness that
    /// another program answers for says so, with what that printed; where the
    /// one fetched stands behind it, the row offers nothing and says what
    /// keeps it from running. A harness whose version flag failed or hung is
    /// installed, with a warning.
    fn row(
        &self,
        item: &Item,
        first: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let another = item.another_state();
        let mark = match (item.found, &another) {
            (_, Some(_)) => ui::status_mark(ui::MarkShape::Triangle, palette.warn, palette),
            (true, _) => ui::status_mark(ui::MarkShape::Dot, palette.ok, palette),
            (false, _) => ui::status_mark(ui::MarkShape::Ring, palette.disabled, palette),
        };
        let state = another.unwrap_or_else(|| {
            match (item.found, item.harness.is_some() && !asked) {
                (true, _) => "Installed",
                (false, true) => "Not installed (one harness is enough)",
                (false, false) if program == "git" => {
                    "Not installed (needed only for a folder that is a git repository)"
                }
                (false, false) => "Not installed",
            }
            .to_string()
        });
        let install = installs.then(|| ui::in_row(self.install_button(&program, cx)));
        let website = (item.page().filter(|_| to_get))
            .map(|page| ui::in_row(self.website_button(&program, page, cx)));
        let line = rems(CONTROL_ROW_H / 16.);
        let head = div()
            .min_h(line)
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .gap_x_2()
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
                            .child(ui::text_measured(&format!("setup state {program}"), state)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap_2()
                    .children(install)
                    .children(website),
            );
        let mut words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(head)
            .children((!asked).then(|| {
                div()
                    .text_size(rems(TYPE_META))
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
        for (kind, said) in notes {
            let program = program.clone();
            words = words.children(said.map(|said| {
                div()
                    .debug_selector(move || format!("setup {kind} {program}"))
                    .text_color(palette.warn)
                    .child(said)
            }));
        }
        // Installed by hand: how, as yardr says it, with the command it
        // names to paste on a ground of its own and a button that copies
        // that command alone.
        if let Some(get) = item.get.as_ref().filter(|_| to_get && !installs) {
            let command = item
                .command
                .clone()
                .filter(|command| !command.trim().is_empty());
            let (before, after) = around(get, command.as_deref());
            let selector = format!("setup get {program}");
            let quiet = |words: AnyElement| div().text_color(palette.faint).child(words);
            let block = command.map(|command| {
                let code = ui::code_block(
                    &format!("setup command {program}"),
                    command.clone(),
                    false,
                    palette,
                );
                let copy = ui::in_row(kept(ui::button_bezel(
                    format!("setup copy {program}"),
                    "Copy",
                )))
                .on_click(cx.listener(move |this, _, _, cx| this.copy(&command, cx)));
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(code))
                    .child(div().flex_none().child(copy))
            });
            words = words
                .child(
                    quiet(ui::text_measured(
                        &selector,
                        format!("To install it: {before}").trim_end().to_string(),
                    ))
                    .debug_selector(move || selector),
                )
                .children(block)
                .children((!after.is_empty()).then(|| quiet(after.into_any_element())));
        }
        ui::group_row(format!("setup row {program}"), first, palette)
            .items_start()
            .gap_2()
            .text_size(rems(TYPE_BODY))
            // The mark stands on the middle of the name's line, which is as
            // high with buttons on it as without.
            .child(div().flex_none().h(line).flex().items_center().child(mark))
            .child(words)
            .into_any_element()
    }

    /// "Install", of the program of doctor's row `program`.
    fn install_button(&self, program: &str, cx: &mut Context<Self>) -> Button {
        let busy_blocks = !(program == "git" && self.means.apple);
        let id = format!("setup install {program}");
        let program = program.to_string();
        kept(ui::button_bezel(id, "Install"))
            .disabled(self.busy.is_some() && busy_blocks)
            .on_click(cx.listener(move |this, _, _, cx| this.install(&program, cx)))
    }

    /// "Open Website", the maker's of `program`.
    fn website_button(&self, program: &str, page: &str, cx: &mut Context<Self>) -> Button {
        let page = page.to_string();
        let id = format!("setup page {program}");
        kept(ui::button_bezel(id, "Open Website"))
            .on_click(cx.listener(move |this, _, _, cx| this.open(&page, cx)))
    }

    /// The ways on from a repository that git is missing for: what git's row
    /// offers, and another look.
    fn ways_to_git(&self, cx: &mut Context<Self>) -> [Option<Button>; 2] {
        let page = self.doctor.as_ref().and_then(|doctor| {
            let git = doctor.rows().into_iter().find(|item| item.program == "git");
            git.and_then(Item::page)
        });
        let get = match self.means.apple {
            true => Some(self.install_button("git", cx)),
            false => page.map(|page| self.website_button("git", page, cx)),
        };
        let check = kept(ui::button_bezel("setup check", "Check Again"))
            .disabled(self.busy.is_some())
            .on_click(cx.listener(|this, _, _, cx| this.look_for_git(cx)));
        [get, Some(check)]
    }

    /// "Copy": puts the command alone, or the sign-in code, on the clipboard,
    /// for a person to paste where it goes, and says so.
    fn copy(&mut self, words: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(words.to_string()));
        self.said = Some(COPIED.to_string());
        cx.notify();
    }

    /// The step's onward button: the one filled button, standing as the one
    /// to take. Disabled, taking no click, while the step is busy or where
    /// the step passes none: a click then would be refused anyway.
    fn onward(
        &self,
        id: &str,
        text: impl Into<SharedString>,
        click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    ) -> Button {
        let click = match self.busy.is_some() {
            true => None,
            false => click,
        };
        kept(ui::button_filled(id.to_string(), text))
            .disabled(click.is_none())
            .when_some(click, |el, click| el.on_click(click))
    }

    /// The way past a step that the yard is whole without: the yardmaster
    /// sets a depot up in conversation.
    fn skip(&self, cx: &mut Context<Self>) -> AnyElement {
        kept(ui::button_bezel("setup later", "Skip"))
            .disabled(self.busy.is_some())
            .on_click(cx.listener(|this, _, _, cx| {
                if this.busy.is_none() {
                    this.talk(cx)
                }
            }))
            .into_any_element()
    }

    /// A field under its label. `name` is what the field is called here and
    /// in its selector.
    fn typed(&self, name: &'static str, label: &'static str, input: &Entity<InputState>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(label)
            .child(
                div()
                    .debug_selector(move || format!("setup {name}"))
                    .child(kit_input(input)),
            )
    }

    /// The providers this machine has, one of them chosen.
    fn providers(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let installed = self.doctor.iter().flat_map(|doctor| doctor.installed());
        let rows = installed.enumerate().map(|(at, item)| {
            let kind = item.harness.clone().unwrap_or_default();
            let chosen = self.harness.as_deref() == Some(kind.as_str());
            let text = Self::provider_text(item);
            choice_row(
                format!("setup provider {kind}"),
                text,
                chosen,
                at == 0,
                palette,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                // Choosing a provider resets the pick to its
                // recommended entry.
                this.model_pick = this.recommended(&kind);
                this.harness = Some(kind.clone());
                this.modelled = this.harness.clone();
                cx.notify();
            }))
        });
        ui::group("setup providers", palette).children(rows)
    }

    /// The models yardr suggests for the provider, and the harness's own
    /// choice, one of them chosen.
    fn models(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let offers = self
            .harness
            .as_deref()
            .and_then(|kind| self.installed_item(kind))
            .map(|item| item.offers.clone())
            .unwrap_or_default();
        let own = choice_row(
            "setup model own".to_string(),
            OWN_CHOICE.to_string(),
            self.model_pick.is_none(),
            offers.is_empty(),
            palette,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.model_pick = None;
            cx.notify();
        }));
        let picks = offers.iter().enumerate().map(|(at, offer)| {
            let id = offer.model.clone();
            let chosen = self.model_pick.as_deref() == Some(id.as_str());
            choice_row(
                format!("setup model {id}"),
                Self::offer_text(offer),
                chosen,
                at == 0,
                palette,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model_pick = Some(id.clone());
                cx.notify();
            }))
        });
        ui::group("setup models", palette)
            .children(picks)
            .child(own)
    }

    /// What stands under "Advanced" while it is shut: who the yardmaster is
    /// and what it runs on, so that a default is taken knowingly.
    fn defaults(&self, cx: &App) -> String {
        let typed = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let model = match (typed(&self.model), self.model_pick.clone()) {
            (typed, _) if !typed.is_empty() => typed,
            (_, Some(pick)) => (self.harness.as_deref())
                .and_then(|kind| self.installed_item(kind))
                .and_then(|item| item.offers.iter().find(|offer| offer.model == pick))
                .map_or(pick, Self::offer_text),
            (_, None) => OWN_CHOICE.to_string(),
        };
        let name = typed(&self.yardmaster);
        [name, model]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// What the step shows.
    fn shown(&self, palette: Palette, cx: &mut Context<Self>) -> Shown {
        let faint = |text: &str| said_quietly(text, palette).into_any_element();
        let plain = |text: &str| div().child(text.to_string()).into_any_element();
        let mut shown = Shown::default();
        let Shown { body, acts } = &mut shown;
        match self.step {
            Step::Yardr => {
                body.push(faint(
                    "footplate uses the yardr on this machine, the program that runs a yard. Where there is none, it can run yardr's own installer from yardr.dev, which puts it in ~/.local/bin. This needs the network once.",
                ));
                if self.busy.is_none() {
                    let label = match self.said.as_deref() {
                        Some(fetch::NOT_THERE) => "Install yardr",
                        _ => "Try Again",
                    };
                    let click = cx.listener(|this, _, _, cx| this.install_yardr(cx));
                    acts.push(
                        self.onward("setup again", label, Some(click))
                            .into_any_element(),
                    );
                }
            }
            Step::Needs => {
                let look = cx.listener(|this, _, _, cx| this.check_again(cx));
                let Some(doctor) = &self.doctor else {
                    // The check got no answer: to look again is all there is
                    // to do.
                    if self.busy.is_none() {
                        acts.push(
                            self.onward("setup check", "Check Again", Some(look))
                                .into_any_element(),
                        );
                    }
                    return shown;
                };
                let check = kept(ui::button_bezel("setup check", "Check Again"))
                    .disabled(self.busy.is_some())
                    .on_click(look)
                    .into_any_element();
                let asks = doctor.asks();
                body.push(match asks {
                    true => self.which(doctor, palette, cx).into_any_element(),
                    false => faint(
                        "A yard needs herdr, which runs each agent, and one harness, the agent program itself.",
                    ),
                });
                // Of the harness that was picked, what its button has no room
                // for: how it comes where installing it takes more than the
                // press, and what doctor's version check came to.
                let told = |item: &Item| {
                    item.harness == self.harness
                        && (!item.installed() || item.version_warning().is_some())
                };
                let mut needs = doctor.rows();
                needs.retain(|item| !asks || item.harness.is_none() || told(item));
                needs.sort_by_key(|item| asks && item.harness.is_none());
                let mut rows = ui::group("setup needs", palette);
                for (at, item) in needs.into_iter().enumerate() {
                    rows = rows.child(self.row(item, at == 0, palette, cx));
                }
                body.push(rows.into_any_element());
                if doctor.server_waits() {
                    body.push(
                        said_quietly(
                            "herdr's server is not running yet. That keeps nothing back: starting the yard starts it.",
                            palette,
                        )
                        .debug_selector(|| "setup server waits".to_string())
                        .into_any_element(),
                    );
                }
                let chosen = self.harness.as_deref();
                let (ready, lacks) = (doctor.ready(chosen), doctor.lacks(chosen));
                if asks && !ready && !lacks {
                    body.push(faint("To go on, pick the one you have."));
                }
                // Once all is found there is nothing to look at again: the
                // foot is "Continue" alone. (The button of a check that got
                // no answer, above, stays.)
                if lacks {
                    acts.push(check);
                }
                let click =
                    ready.then(|| cx.listener(|this, _, window, cx| this.go_on(window, cx)));
                acts.push(
                    self.onward("setup go on", "Continue", click)
                        .into_any_element(),
                );
            }
            Step::Terminal => {
                let Some(reach) = &self.reach else {
                    return shown;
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
                let file = reach.shown();
                body.push(para("setup path where", match (&file, reach.shell.as_deref()) {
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
                body.push(
                    ui::code_block("setup path line", reach.line, true, palette).into_any_element(),
                );
                match file {
                    Some(file) => {
                        body.push(
                            said_quietly(
                                &format!(
                                    "footplate adds it only if you say so, as one line at the end of the file, and changes nothing else in it. A terminal opened after that finds {them}."
                                ),
                                palette,
                            )
                            .debug_selector(|| "setup path note".to_string())
                            .into_any_element(),
                        );
                        acts.push(
                            kept(ui::button_bezel("setup path later", "Skip"))
                                .on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.past_programs(window, cx)
                                    }),
                                )
                                .into_any_element(),
                        );
                        let click = cx.listener(|this, _, window, cx| this.add_line(window, cx));
                        acts.push(
                            self.onward("setup path add", format!("Add to {file}"), Some(click))
                                .into_any_element(),
                        );
                    }
                    None => {
                        let click =
                            cx.listener(|this, _, window, cx| this.past_programs(window, cx));
                        acts.push(
                            self.onward("setup path go on", "Continue", Some(click))
                                .into_any_element(),
                        );
                    }
                }
            }
            Step::Yard => {
                body.push(
                    self.typed("your name", "Your Name", &self.operator)
                        .into_any_element(),
                );
                // The person said which they have where setup asked.
                if self.doctor.as_ref().is_some_and(|doctor| !doctor.asks()) {
                    body.push(
                        labelled("Provider")
                            .child(self.providers(palette, cx))
                            .into_any_element(),
                    );
                }
                let codes = setup::STYLES.map(|(key, _, _)| format!("setup style {key}"));
                let segments: Vec<(&str, &str, Option<ui::Tip>)> = (codes.iter())
                    .zip(setup::STYLES)
                    .map(|(code, (_, name, _))| (code.as_str(), name, None))
                    .collect();
                let handle = cx.entity().downgrade();
                body.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .debug_selector(|| "setup savvy".to_string())
                                .child("How savvy are you with code and a terminal?"),
                        )
                        .child(div().flex().child(ui::segmented(
                            "setup styles",
                            &segments,
                            self.style,
                            move |at, _, cx| {
                                let at = *at;
                                let _ = handle.update(cx, |this, cx| {
                                    this.style = at;
                                    cx.notify();
                                });
                            },
                        )))
                        .child(
                            said_quietly(setup::STYLES[self.style].2, palette)
                                .debug_selector(|| "setup style note".to_string()),
                        )
                        .child(
                            said_quietly(&change_later(), palette)
                                .debug_selector(|| "setup change later".to_string()),
                        )
                        .into_any_element(),
                );
                body.push(
                    fold("setup advanced", palette)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.advanced = !this.advanced;
                            cx.notify();
                        }))
                        .child(ui::fold_chevron(self.advanced, palette.faint))
                        .child(div().flex_none().child("Advanced"))
                        .when(!self.advanced, |el| {
                            el.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(palette.faint)
                                    .child(self.defaults(cx)),
                            )
                        })
                        .into_any_element(),
                );
                if self.advanced {
                    body.push(
                        self.typed("yardmaster", "Yardmaster", &self.yardmaster)
                            .into_any_element(),
                    );
                    body.push(
                        labelled("Model")
                            .child(self.models(palette, cx))
                            .into_any_element(),
                    );
                    body.push(
                        self.typed("another model id", "Other Model ID", &self.model)
                            .into_any_element(),
                    );
                    body.push(
                        self.typed("about you", "About You", &self.about)
                            .into_any_element(),
                    );
                    body.push(
                        said_quietly(
                            "The yardmaster is the agent you talk with: it should run on the strongest model you have. The override and the line about you may stay empty.",
                            palette,
                        )
                        .debug_selector(|| "setup yardmaster note".to_string())
                        .into_any_element(),
                    );
                }
                acts.push(self.returned("setup create", "Create Yard", Self::create, true, cx));
            }
            Step::Login => {
                let kind = self.form.harness.clone();
                let logged_in = cx.listener(|this, _, _, cx| this.skip_login(cx));
                // A login that wants something is underway.
                match (
                    self.login.is_some() || self.need.is_some(),
                    self.login_led(),
                ) {
                    (false, true) => {
                        body.push(plain(&format!(
                            "The yard is created. Its agents run on {kind}, which wants to be logged in to its maker with your account. footplate keeps nothing of that login."
                        )));
                        acts.push(
                            kept(ui::button_bezel("setup logged in", "Already Logged In"))
                                .disabled(self.busy.is_some())
                                .on_click(logged_in)
                                .into_any_element(),
                        );
                        let click = cx.listener(|this, _, _, cx| this.log_in(cx));
                        acts.push(
                            self.onward("setup log in", "Log In", Some(click))
                                .into_any_element(),
                        );
                    }
                    (false, false) => {
                        body.push(plain(&format!(
                            "The yard is created. Its agents run on {kind}, which needs a terminal once to log in: start {kind} in a terminal and log in on its own screen. That is needed once, and nothing else here needs a terminal."
                        )));
                        acts.push(
                            self.onward("setup logged in", "I've Logged In", Some(logged_in))
                                .into_any_element(),
                        );
                    }
                    (true, _) => self.login_asks(&mut shown, palette, cx),
                }
            }
            Step::Start => {
                body.push(plain(
                    "Starting the yard starts herdr's server, the yard's own, and the yardmaster.",
                ));
                let click = cx.listener(|this, _, _, cx| this.start(cx));
                acts.push(
                    self.onward("setup start", "Start Yard", Some(click))
                        .into_any_element(),
                );
            }
            Step::Depot => {
                body.push(plain(
                    "The yard runs. Which folder is the work in? A git repository is worked on branches; any other folder is worked in as it is.",
                ));
                body.push(
                    div()
                        .flex()
                        .items_end()
                        .gap_2()
                        .child(self.typed("folder", "Folder", &self.folder))
                        .child(
                            // On the middle of the field, which is higher.
                            div()
                                .flex_none()
                                .h(rems(FIELD_H))
                                .flex()
                                .items_center()
                                .child(
                                    kept(ui::button_bezel("setup choose", "Choose Folder…"))
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.choose_folder(cx)),
                                        ),
                                ),
                        )
                        .into_any_element(),
                );
                let lacks_git = self.lacks_git(cx);
                body.extend(lacks_git.then(|| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .debug_selector(|| "setup no git".to_string())
                                .text_color(palette.warn)
                                .child(
                                    "This folder is a git repository, and git is not installed here.",
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .children(self.ways_to_git(cx).into_iter().flatten()),
                        )
                        .into_any_element()
                }));
                body.push(
                    div()
                        .flex()
                        .gap_3()
                        .child(self.typed("name", "Name", &self.depot))
                        .child(self.typed("base branch", "Base Branch", &self.base))
                        .into_any_element(),
                );
                body.push(faint(
                    "With no name the folder's is taken, and with no branch the one the folder has checked out. A folder that is no git repository has none.",
                ));
                acts.push(self.skip(cx));
                acts.push(self.returned(
                    "setup set up",
                    "Set Up Folder",
                    Self::set_up,
                    !lacks_git,
                    cx,
                ));
            }
            Step::Bead => {
                body.push(plain(&format!(
                    "{} is set up. What is the first thing to do there? The builders take it from here, and the yardmaster tells you how it goes.",
                    self.made
                )));
                body.push(self.typed("title", "Title", &self.title).into_any_element());
                body.push(
                    self.typed("done when", "Done When", &self.goal)
                        .into_any_element(),
                );
                let handle = cx.entity().downgrade();
                body.push(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(ui::switch(
                            "setup tell",
                            self.tell,
                            None,
                            move |on, _, cx| {
                                let on = *on;
                                let _ = handle.update(cx, |this, cx| {
                                    this.tell = on;
                                    cx.notify();
                                });
                            },
                        ))
                        .child("Tell me when work lands")
                        .into_any_element(),
                );
                acts.push(self.skip(cx));
                acts.push(self.returned(
                    "setup hand on",
                    "Hand to the Yard",
                    Self::first_bead,
                    true,
                    cx,
                ));
            }
        }
        shown
    }

    /// The onward button of a step that is a form: Return in one of its
    /// fields is the same press.
    fn returned(
        &self,
        id: &str,
        text: &'static str,
        does: fn(&mut Self, &mut Context<Self>),
        available: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let click = available.then(|| cx.listener(move |this, _, _, cx| does(this, cx)));
        let tip = ui::tip_of(text, Some(spell("enter", MAC)));
        ui::tipped(self.onward(id, text, click), id, tip).into_any_element()
    }

    /// What the login that is underway needs: the ways to log in, the page
    /// as a button with the code to type there, the code the page gives as a
    /// field, and the question before the one real call.
    fn login_asks(&self, shown: &mut Shown, palette: Palette, cx: &mut Context<Self>) {
        let Shown { body, acts } = shown;
        if let Some(page) = &self.page {
            let url = page.url.clone();
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(
                        // A device sign-in opens no page by itself.
                        div().w_full().child(match page.code {
                            Some(_) => "Sign in on the harness's page.",
                            None => "Sign in on the harness's page. It may have opened by itself.",
                        }),
                    )
                    .children(page.note.clone().map(|note| {
                        div()
                            .debug_selector(|| "setup page note".to_string())
                            .w_full()
                            .child(note)
                    }))
                    .child(
                        kept(ui::button_bezel("setup page", "Open Page"))
                            .on_click(cx.listener(move |this, _, _, cx| this.open(&url, cx))),
                    )
                    .into_any_element(),
            );
            body.extend(page.code.clone().map(|code| {
                let said = ui::mono_words(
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
                                kept(ui::button_bezel("setup copy code", "Copy")).on_click(
                                    cx.listener(move |this, _, _, cx| this.copy(&code, cx)),
                                ),
                            ),
                    )
                    .into_any_element()
            }));
        }
        acts.push(
            kept(ui::button_bezel("setup stop login", "Stop Login"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave_login(cx);
                    // What is said is of the login that is left: its code
                    // was copied, say.
                    this.said = None;
                    cx.notify();
                }))
                .into_any_element(),
        );
        match &self.need {
            None => body.push(waiting(WAITING, palette).into_any_element()),
            Some(Need::Choose { text, options }) => {
                body.push(div().child(text.clone()).into_any_element());
                let options = options.iter().enumerate().map(|(at, option)| {
                    let chosen = option.clone();
                    act_row(
                        format!("setup method {at}"),
                        option.clone(),
                        at == 0,
                        palette,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let chosen = chosen.clone();
                        this.answer(move |login| login.choose(&chosen), cx)
                    }))
                });
                body.push(
                    ui::group("setup methods", palette)
                        .children(options)
                        .into_any_element(),
                );
            }
            Some(Need::Input { .. }) => {
                body.push(
                    div()
                        .child("If the page gives you a code, put it in here. It is passed on to the harness and kept nowhere.")
                        .into_any_element(),
                );
                body.push(self.typed("code", "Code", &self.code).into_any_element());
                let click = cx.listener(|this, _, window, cx| this.give_code(window, cx));
                acts.push(
                    ui::tipped(
                        self.onward("setup code", "Send Code", Some(click)),
                        "setup code",
                        ui::tip_of("Send Code", Some(spell("enter", MAC))),
                    )
                    .into_any_element(),
                );
            }
            Some(Need::Confirm { text }) => {
                body.push(div().child(text.clone()).into_any_element());
                acts.push(
                    kept(ui::button_bezel("setup no proof", "Continue Without"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.answer(|login| login.confirm(false), cx)
                        }))
                        .into_any_element(),
                );
                let click =
                    cx.listener(|this, _, _, cx| this.answer(|login| login.confirm(true), cx));
                acts.push(
                    self.onward("setup prove", "Check", Some(click))
                        .into_any_element(),
                );
            }
            // These end a login, and are not kept as a need.
            Some(Need::Page(_)) | Some(Need::Done { .. }) | Some(Need::Failed(_)) => {}
        }
    }

    /// The step's foot: the way out at its start, where what it leaves can
    /// be gone on with, and at its end the way back, where there is one, and
    /// the step's own acts.
    fn foot(&self, acts: Vec<AnyElement>, cx: &mut Context<Self>) -> Div {
        // Nothing is written yet on these two: after them the yard is made,
        // and there is no way back.
        let back = matches!(self.step, Step::Terminal | Step::Yard).then(|| {
            kept(ui::button_bezel("setup back", "Back"))
                .disabled(self.busy.is_some())
                .on_click(cx.listener(|this, _, _, cx| this.back(cx)))
        });
        // What it leaves is gone on with later, which the last two steps are
        // not ([`FirstRun::resumes`]): "Skip" is the way out of those.
        let later = !matches!(self.step, Step::Depot | Step::Bead);
        let leave = later.then(|| {
            ui::tipped(
                kept(ui::button_plain("setup leave", "Finish Later")),
                "setup leave",
                ui::tip_of("Finish Later", Some(spell("escape", MAC))),
            )
            .on_click(cx.listener(|this, _, _, cx| this.leave(cx)))
        });
        div()
            .debug_selector(|| "setup foot".to_string())
            .flex_none()
            .pt_4()
            .flex()
            .items_end()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    // Its words stand on the column's edge.
                    .ml(rems(-0.75))
                    .children(leave),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .children(back)
                    .children(acts),
            )
    }
}

/// How high the kit's field is, in rems.
const FIELD_H: f32 = 2.;

/// What leaves the model to the harness is called.
const OWN_CHOICE: &str = "Harness Default";

/// What stands while a login wants nothing of the person.
const WAITING: &str = "Waiting for the login…";

/// A click on a button leaves the keys where they are: in the field the
/// person was typing in, or is about to.
fn kept(button: Button) -> Button {
    button.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// A sentence that explains, whole and quiet, at the size of what is read.
fn said_quietly(text: &str, palette: Palette) -> Div {
    div()
        .w_full()
        .text_color(palette.faint)
        .child(text.to_string())
}

/// What goes on, with the mark that turns while it does.
fn waiting(words: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .text_color(palette.faint)
        .child(Spinner::new().small())
        .child(div().flex_1().min_w_0().child(words.into()))
}

/// A hairline at the foot of a body that `scroll` moves, while there is more
/// of it below: words cut by nothing look like words that end.
fn more_below(scroll: ScrollHandle, palette: Palette) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            // Asked as it is painted: the body is laid out by then.
            if scroll.max_offset().y + scroll.offset().y > px(1.) {
                window.paint_quad(gpui::fill(bounds, palette.line));
            }
        },
    )
    .absolute()
    .bottom_0()
    .left_0()
    .right_0()
    .h(px(1.))
}

/// A label over what follows it.
fn labelled(label: &'static str) -> Div {
    div().flex().flex_col().gap_1().child(label)
}

/// A row that takes a press: the pointer's and the keys', which stand on it
/// as they would on a button.
fn pressable(row: Stateful<Div>, palette: Palette) -> Stateful<Div> {
    row.tab_index(0)
        .focus_visible(move |el| el.bg(palette.open))
        .hover(move |el| el.bg(palette.hover))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// The head that opens and shuts what stands under it.
fn fold(id: &'static str, palette: Palette) -> Stateful<Div> {
    let head = div()
        .id(id)
        .debug_selector(move || id.to_string())
        .w_full()
        .min_h(px(CONTROL_ROW_H))
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(super::metrics::RADIUS_CONTROL));
    pressable(head, palette)
}

/// One of several that exclude each other, in a group: its words whole, and
/// a check at the end of the one that is chosen.
fn choice_row(
    id: String,
    text: String,
    chosen: bool,
    first: bool,
    palette: Palette,
) -> Stateful<Div> {
    let check = Icon::new(IconName::Check)
        .xsmall()
        .flex_none()
        .text_color(palette.text_accent)
        .when(!chosen, |el| el.invisible());
    pressable(ui::group_row(id, first, palette), palette)
        .min_h(px(ROW_ONE))
        .py_1()
        .child(div().flex_1().min_w_0().child(text))
        .child(check)
}

/// One of several acts in a group: a press takes it.
fn act_row(id: String, text: String, first: bool, palette: Palette) -> Stateful<Div> {
    pressable(ui::group_row(id, first, palette), palette)
        .min_h(px(ROW_ONE))
        .py_1()
        .child(div().flex_1().min_w_0().child(text))
        .child(ui::fold_chevron(false, palette.faint))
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
        // Another step starts at its top.
        if self.scrolled != Some(self.step) {
            self.scrolled = Some(self.step);
            self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        }
        let (least, most) = column_heights(window.viewport_size().height, window.rem_size());
        let steps = steps(self.doctor.as_ref(), self.terminal);
        let Shown { body, acts } = self.shown(palette, cx);
        let head = div()
            .flex_none()
            .pb_3()
            .flex()
            .flex_col()
            .child(
                div()
                    .debug_selector(|| "setup step".to_string())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(place_of(self.step, steps.as_deref())),
            )
            .child(
                div()
                    .debug_selector(|| "setup step title".to_string())
                    .text_size(rems(TYPE_QUESTION))
                    .line_height(rems(TYPE_QUESTION * LINE_QUESTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.step.title()),
            );
        let body = div()
            .id("setup body")
            .debug_selector(|| "setup body".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .gap_4()
            .children(
                // A row keeps its height: the body scrolls and squeezes
                // none.
                body.into_iter().map(|row| div().flex_none().child(row)),
            );
        // What the step is doing and what it said stand under the body and
        // over the buttons, in view however far the body is scrolled.
        let news = self.busy.is_some() || self.said.is_some() || self.again_in.is_some();
        let news = news.then(|| {
            let news = div()
                .id("setup news")
                .debug_selector(|| "setup news".to_string())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.news)
                .flex()
                .flex_col()
                .gap_1()
                .children(self.said.as_ref().map(|said| {
                    div()
                        .debug_selector(|| "setup said".to_string())
                        .flex_none()
                        .child(said.clone())
                }))
                .children(self.busy.as_ref().map(|busy| {
                    waiting(busy.clone(), palette)
                        .flex_none()
                        .debug_selector(|| "setup busy".to_string())
                }))
                .children(self.again_in.map(|left| {
                    div()
                        .debug_selector(|| "setup again".to_string())
                        .flex_none()
                        .text_color(palette.faint)
                        .child(format!("Looking again in {left}s"))
                }));
            div()
                .flex_none()
                .max_h(most * 0.35)
                .pt_3()
                .flex()
                .flex_col()
                .child(ui::scrolls(news, &self.news).child(more_below(self.news.clone(), palette)))
        });
        let foot = self.foot(acts, cx);
        form(div())
            .id("first run")
            .track_focus(&self.focus)
            .size_full()
            .px(px(PANE_SIDE))
            .pt(px(COLUMN_OVER))
            .pb(px(COLUMN_UNDER))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_size(rems(TYPE_BODY))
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
                        .w(rems(ALONE_WIDTH / 16.))
                        .max_w_full()
                        .min_h(least)
                        .max_h(most)
                        .mx_auto()
                        .flex()
                        .flex_col()
                        .child(head)
                        .child(
                            ui::scrolls(body, &self.scroll)
                                .child(more_below(self.scroll.clone(), palette)),
                        )
                        .children(news)
                        .child(foot),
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
        buttons.push((None, OWN_CHOICE.to_string()));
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

    /// The count is the machine's own: none before the check, the
    /// terminal's step where it stands, and two or three where the yard is
    /// there already.
    #[test]
    fn the_steps_are_the_ones_this_machine_takes() {
        use Step::*;
        let mut bare = doctor(&[("git", true, None)]);
        assert_eq!(steps(None, false), None);
        assert_eq!(steps(None, true), None);
        assert_eq!(
            steps(Some(&bare), false),
            Some(vec![Yardr, Needs, Yard, Login, Start, Depot, Bead])
        );
        assert_eq!(
            steps(Some(&bare), true),
            Some(vec![
                Yardr, Needs, Terminal, Yard, Login, Start, Depot, Bead
            ])
        );
        bare.yard = true;
        let there = bare;
        assert_eq!(steps(Some(&there), false), Some(vec![Yardr, Needs, Start]));
        assert_eq!(
            steps(Some(&there), true),
            Some(vec![Yardr, Needs, Terminal, Start])
        );

        assert_eq!(place_of(Yardr, None), "Step 1");
        assert_eq!(place_of(Needs, None), "Step 2");
        let all = steps(Some(&there), true).unwrap();
        assert_eq!(place_of(Start, Some(&all)), "Step 4 of 4");
        // A step the count has not got is not counted wrong.
        assert_eq!(place_of(Bead, Some(&all)), "Step 1");
    }

    /// Every word yardr has for an install by hand is shown, and the command
    /// is the one it named.
    #[test]
    fn a_command_is_taken_out_of_the_line_that_names_it() {
        let get = "curl -fsSL https://herdr.dev/install.sh | sh (more: https://herdr.dev)";
        let command = "curl -fsSL https://herdr.dev/install.sh | sh";
        assert_eq!(
            around(get, Some(command)),
            (String::new(), "(more: https://herdr.dev)".to_string())
        );
        assert_eq!(
            around("run it with sh -c x, then", Some("sh -c x")),
            ("run it with".to_string(), ", then".to_string())
        );
        for command in [None, Some("another")] {
            assert_eq!(around(get, command), (get.to_string(), String::new()));
        }
    }

    /// The column leaves the window's top line and its margins free, at the
    /// window's floor and at the largest text too.
    #[test]
    fn the_column_fits_every_window() {
        for (high, rem) in [(418., 16.), (418., 22.), (640., 16.), (1400., 16.)] {
            let (least, most) = column_heights(px(high), px(rem));
            assert!(least <= most, "{high} {rem}");
            assert!(most <= px(high - PANE_HEAD), "{high} {rem}");
        }
        assert_eq!(column_heights(px(1400.), px(16.)).0, px(COLUMN_LEAST * 16.));
        assert_eq!(column_heights(px(10.), px(16.)), (px(0.), px(0.)));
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
