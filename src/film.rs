//! A film played inside the window, decoded by the system's own `ffmpeg` and
//! `ffprobe`: two programs found on the `PATH` and run as children. Nothing
//! is linked or bundled, so a system without them plays a film in its own
//! player, as Windows always does.
//!
//! A film's bytes come from a yard and are untrusted. They are read by
//! ffmpeg's process and never here, from a file in a temporary directory of
//! this film's own that goes with the [`Player`]. Every run is told to read
//! files alone (`-protocol_whitelist file`) and to take the bytes for an MP4
//! (`-f mp4`), so that no playlist dressed as a film has it reach for an
//! address, and its arguments go as a list, never through a shell. What comes
//! back is bounded: [`read_probe`] refuses a picture too large and a length
//! that does not read, and frames are read at the size this module asked for.
//!
//! The rules are plain and tested with no ffmpeg and no device: the argument
//! lists, [`Picture`] (which frame is shown at a place), [`Sound`] (what the
//! speaker was given, which is where the film is) and [`Clock`], which leads
//! where a film has no sound or the machine no speaker. [`Player`] puts them
//! together, and is asked by the window what to show and when to ask again
//! ([`Player::turn`]).
//!
//! Its children end with it: dropping a [`Decode`] kills the process and waits
//! for it. Should footplate itself be killed, their pipes close, and ffmpeg
//! ends at its next write.

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tempfile::TempDir;

/// The most frames of a film that wait in memory, the one on its way out of
/// the pipe among them: past that the pipe is full and holds ffmpeg back.
pub const WAITING: usize = 4;

/// The longest side a film may have. A frame past it is hundreds of
/// megabytes, and no screen shows it.
const LONGEST_SIDE: u32 = 8192;

/// The most frames a second that are drawn: a film with more has some left
/// out by ffmpeg, and one that says a thousand asks for no thousand.
const FASTEST: u32 = 60;

/// How much sound waits in memory, in frames of it: about half a second at
/// 48 kHz.
const SOUND_WAITING: usize = 24_000;

/// The most a speaker is believed to have queued ahead of what it asks for.
const AHEAD_AT_MOST: Duration = Duration::from_secs(1);

/// How long ffprobe has to answer, and ffmpeg to give its first frame.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);

/// How long the place a film is drawn in keeps a new size before the film is
/// decoded at it, so that a window's edge being dragged starts one ffmpeg and
/// not a hundred.
const SETTLED: Duration = Duration::from_millis(150);

/// How long the speaker may take nothing while a film plays before it is
/// taken for gone and a clock leads.
const SPEAKER_GONE: Duration = Duration::from_secs(2);

/// How soon to look again for a frame that ffmpeg has not given yet.
const LOOK_AGAIN: Duration = Duration::from_millis(10);

/// Why a film does not play here.
#[derive(Debug)]
pub enum Trouble {
    /// The file or a child could not be made.
    Io(io::Error),
    /// ffprobe or ffmpeg could not make a film of it: why, in a few words.
    Unreadable(&'static str),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Io(err) => write!(f, "{err}"),
            Trouble::Unreadable(why) => f.write_str(why),
        }
    }
}

impl From<io::Error> for Trouble {
    fn from(err: io::Error) -> Trouble {
        Trouble::Io(err)
    }
}

/// The two programs a film is played with, and whether its sound goes to the
/// machine's speaker, which a test's does not.
#[derive(Clone, Debug, PartialEq)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub aloud: bool,
}

impl Tools {
    /// Both programs as `path` (a `PATH`) has them, or none where either is
    /// missing. An application the Mac's Finder starts is given a `PATH`
    /// without Homebrew's folders, where a Mac has its ffmpeg, so they are
    /// looked in after it. Windows keeps its own player.
    pub fn here(path: &OsStr) -> Option<Tools> {
        if cfg!(windows) {
            return None;
        }
        let homebrew: &[&str] = match cfg!(target_os = "macos") {
            true => &["/opt/homebrew/bin", "/usr/local/bin"],
            false => &[],
        };
        let mut folders: Vec<PathBuf> = std::env::split_paths(path).collect();
        folders.extend(homebrew.iter().map(PathBuf::from));
        Tools::among(&folders)
    }

    /// Both programs from the first of `folders` that has each.
    fn among(folders: &[PathBuf]) -> Option<Tools> {
        let find = |name: &str| {
            folders
                .iter()
                .filter(|folder| folder.is_absolute())
                .map(|folder| folder.join(name))
                .find(|place| crate::fetch::stands(place))
        };
        Some(Tools {
            ffmpeg: find("ffmpeg")?,
            ffprobe: find("ffprobe")?,
            aloud: true,
        })
    }
}

/// What a film is, as ffprobe told it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Film {
    /// Its picture's size as it is shown, turned where the file says so.
    pub width: u32,
    pub height: u32,
    /// Its frames a second, as a fraction.
    pub rate: (u32, u32),
    pub length: Duration,
    pub sound: bool,
}

#[derive(Deserialize)]
struct Probe {
    #[serde(default)]
    streams: Vec<ProbeStream>,
    format: Option<ProbeFormat>,
}

#[derive(Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
}

#[derive(Deserialize)]
struct ProbeStream {
    codec_type: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    #[serde(default)]
    disposition: ProbeDisposition,
    #[serde(default)]
    side_data_list: Vec<ProbeSide>,
}

#[derive(Default, Deserialize)]
struct ProbeDisposition {
    /// 1 on a cover picture, which is no film.
    #[serde(default)]
    attached_pic: u8,
}

#[derive(Deserialize)]
struct ProbeSide {
    rotation: Option<f64>,
}

/// The film ffprobe's JSON tells of, refused where it has no picture, a side
/// past [`LONGEST_SIDE`], or a rate or a length that does not read.
fn read_probe(json: &str) -> Result<Film, Trouble> {
    let probe: Probe = serde_json::from_str(json)
        .map_err(|_| Trouble::Unreadable("ffprobe made nothing of the file"))?;
    let kind = |stream: &ProbeStream, kind: &str| stream.codec_type.as_deref() == Some(kind);
    let picture = probe
        .streams
        .iter()
        .find(|stream| kind(stream, "video") && stream.disposition.attached_pic == 0)
        .ok_or(Trouble::Unreadable("the file has no picture"))?;
    let (Some(width @ 1..=LONGEST_SIDE), Some(height @ 1..=LONGEST_SIDE)) =
        (picture.width, picture.height)
    else {
        return Err(Trouble::Unreadable(
            "the picture's size is none that is played",
        ));
    };
    // ffmpeg turns the frames it writes as the file says to.
    let turned = picture
        .side_data_list
        .iter()
        .find_map(|side| side.rotation)
        .is_some_and(|by| (by.abs() % 180. - 90.).abs() < 45.);
    let rate = picture
        .avg_frame_rate
        .as_deref()
        .and_then(|rate| rate.split_once('/'))
        .and_then(|(frames, seconds)| Some((frames.parse().ok()?, seconds.parse().ok()?)))
        .filter(|(frames, seconds): &(u32, u32)| *frames > 0 && *seconds > 0)
        .ok_or(Trouble::Unreadable("the frame rate does not read"))?;
    let length = probe
        .format
        .and_then(|format| format.duration)
        .and_then(|length| length.parse::<f64>().ok())
        .and_then(|length| Duration::try_from_secs_f64(length).ok())
        .filter(|length| !length.is_zero())
        .ok_or(Trouble::Unreadable("the length does not read"))?;
    Ok(Film {
        width: if turned { height } else { width },
        height: if turned { width } else { height },
        rate: match u64::from(rate.0) > u64::from(rate.1) * u64::from(FASTEST) {
            true => (FASTEST, 1),
            false => rate,
        },
        length,
        sound: probe.streams.iter().any(|stream| kind(stream, "audio")),
    })
}

/// How long `frames` frames of `rate` take.
fn frames_take(frames: u64, rate: (u32, u32)) -> Duration {
    let nanos = u128::from(frames) * u128::from(rate.1) * 1_000_000_000 / u128::from(rate.0);
    Duration::from_nanos(nanos.try_into().unwrap_or(u64::MAX))
}

/// The size a film is decoded at to fill `room` with its shape kept: scaled
/// down to it, and never up.
pub fn fitted(film: (u32, u32), room: (u32, u32)) -> (u32, u32) {
    let scale = (f64::from(room.0) / f64::from(film.0))
        .min(f64::from(room.1) / f64::from(film.1))
        .min(1.);
    let side = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (side(film.0), side(film.1))
}

/// A place in a film as the bar writes it, in minutes and seconds.
pub fn place_words(place: Duration) -> String {
    let seconds = place.as_secs();
    match seconds / 3600 {
        0 => format!("{}:{:02}", seconds / 60, seconds % 60),
        hours => format!("{hours}:{:02}:{:02}", seconds / 60 % 60, seconds % 60),
    }
}

/// What both programs are told before `-i`, and the file: a file is all they
/// may read, and it is taken for an MP4 whatever it holds.
fn reads(path: &Path) -> [OsString; 6] {
    [
        "-protocol_whitelist".into(),
        "file".into(),
        "-f".into(),
        "mp4".into(),
        "-i".into(),
        path.into(),
    ]
}

/// ffprobe's arguments. It has no `-nostdin` and reads none; its input is
/// closed as ffmpeg's is.
fn probe_args(path: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type,width,height,avg_frame_rate:stream_disposition=attached_pic\
         :stream_side_data=rotation:format=duration",
        "-of",
        "json",
    ]
    .map(OsString::from)
    .to_vec();
    args.extend(reads(path));
    args
}

/// ffmpeg's arguments up to the file, read from `from` on.
fn decode_args(path: &Path, from: Duration) -> Vec<OsString> {
    let mut args = ["-v", "error", "-nostdin", "-ss"]
        .map(OsString::from)
        .to_vec();
    args.push(format!("{}.{:06}", from.as_secs(), from.subsec_micros()).into());
    args.extend(reads(path));
    args
}

/// ffmpeg's arguments for the picture: raw BGRA frames of `size` on stdout,
/// at an even `rate` whatever the file's own frames keep.
fn picture_args(path: &Path, from: Duration, rate: (u32, u32), size: (u32, u32)) -> Vec<OsString> {
    let mut args = decode_args(path, from);
    args.extend(["-map", "0:V:0", "-vf"].map(OsString::from));
    args.push(
        format!(
            "fps=fps={}/{}:start_time=0,scale={}:{}",
            rate.0, rate.1, size.0, size.1
        )
        .into(),
    );
    args.extend(["-pix_fmt", "bgra", "-f", "rawvideo", "pipe:1"].map(OsString::from));
    args
}

/// ffmpeg's arguments for the sound: two channels of 32-bit float at the
/// speaker's own `rate` on stdout, silence where the file has a gap, so that
/// what is counted of it is time.
fn sound_args(path: &Path, from: Duration, rate: u32) -> Vec<OsString> {
    let mut args = decode_args(path, from);
    args.extend(["-map", "0:a:0", "-af", "aresample=async=1:first_pts=0"].map(OsString::from));
    args.extend(["-ac", "2", "-ar"].map(OsString::from));
    args.push(rate.to_string().into());
    args.extend(["-f", "f32le", "pipe:1"].map(OsString::from));
    args
}

/// A program that decodes, which ends with this: killed, and waited for, so
/// that none is left behind and none is left a zombie.
struct Decode(Child);

impl Decode {
    /// Starts `program`, whose stdout is the pipe answered beside it.
    fn start(
        program: &Path,
        args: Vec<OsString>,
    ) -> io::Result<(Decode, impl Read + Send + use<>)> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let out = child.stdout.take();
        let decode = Decode(child);
        let out = out.ok_or_else(|| io::Error::other("the program has no output"))?;
        Ok((decode, out))
    }
}

impl Drop for Decode {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Asks ffprobe what the file at `path` is.
fn probe(ffprobe: &Path, path: &Path) -> Result<Film, Trouble> {
    let (_child, out) = Decode::start(ffprobe, probe_args(path))?;
    let (tell, told) = mpsc::channel();
    thread::spawn(move || {
        let mut json = String::new();
        // Far more than the few fields asked for take.
        let read = out.take(1 << 20).read_to_string(&mut json);
        let _ = tell.send(read.map(|_| json));
    });
    match told.recv_timeout(ANSWERS_WITHIN) {
        Ok(json) => read_probe(&json?),
        Err(_) => Err(Trouble::Unreadable("ffprobe gave no answer")),
    }
}

/// One picture of a film: its pixels as BGRA, and its time in the film.
pub struct Frame {
    pub bytes: Vec<u8>,
    pub size: (u32, u32),
    pub at: Duration,
}

/// The film's frames as ffmpeg gives them, and which of them is due.
struct Picture {
    /// None once ffmpeg has given its last frame, where it could not be
    /// started, and in a rule's test.
    child: Option<Decode>,
    frames: Receiver<Frame>,
    /// The frame that is not due yet.
    next: Option<Frame>,
    size: (u32, u32),
    /// Whether a frame has come since it was started.
    begun: bool,
    /// Whether every frame has come, or ffmpeg ended before that.
    done: bool,
    /// When the last frame that was due has had its time.
    through: Duration,
    rate: (u32, u32),
}

impl Picture {
    /// The frames `out` holds, the first of them at `from`, each `size` and
    /// `rate` apart, read on a thread that waits where [`WAITING`] of them do.
    fn read(
        child: Option<Decode>,
        mut out: impl Read + Send + 'static,
        from: Duration,
        size: (u32, u32),
        rate: (u32, u32),
    ) -> Picture {
        // The reader holds one more while the channel is full, and `next` is
        // another.
        let (give, frames): (SyncSender<Frame>, _) = mpsc::sync_channel(WAITING - 2);
        thread::spawn(move || {
            for n in 0.. {
                let mut bytes = vec![0; size.0 as usize * size.1 as usize * 4];
                if out.read_exact(&mut bytes).is_err() {
                    break;
                }
                let at = from.saturating_add(frames_take(n, rate));
                if give.send(Frame { bytes, size, at }).is_err() {
                    break;
                }
            }
        });
        Picture {
            child,
            frames,
            next: None,
            size,
            begun: false,
            done: false,
            through: from,
            rate,
        }
    }

    /// Has the next frame at hand where one has come.
    fn look(&mut self) {
        if self.next.is_none() && !self.done {
            match self.frames.try_recv() {
                Ok(frame) => self.take(frame),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.done = true;
                    // It has nothing left to do, and is not kept as a zombie
                    // for as long as the film stands.
                    self.child = None;
                }
            }
        }
    }

    fn take(&mut self, frame: Frame) {
        self.begun = true;
        self.next = Some(frame);
    }

    /// Waits for the first frame. A film that has none is none ffmpeg can
    /// decode, whatever ffprobe said of it.
    fn first(&mut self) -> Result<(), Trouble> {
        match self.frames.recv_timeout(ANSWERS_WITHIN) {
            Ok(frame) => {
                self.take(frame);
                Ok(())
            }
            Err(_) => Err(Trouble::Unreadable("ffmpeg decoded no frame of it")),
        }
    }

    /// The frame to show at `place` where it is another than the last: the
    /// newest whose time has come. The ones before it are late and skipped.
    fn turn(&mut self, place: Duration) -> Option<Frame> {
        let mut shown = None;
        loop {
            self.look();
            match self.next.take_if(|next| next.at <= place) {
                Some(frame) => {
                    self.through = frame.at.saturating_add(frames_take(1, self.rate));
                    shown = Some(frame);
                }
                None => return shown,
            }
        }
    }

    /// Whether the last frame has been shown for its time.
    fn over(&self, place: Duration) -> bool {
        self.done && self.next.is_none() && place >= self.through
    }
}

/// The film's sound on its way to the speaker, and what the speaker has been
/// given of it, which is where the film is. The speaker asks for it from its
/// own thread ([`Sound::give`]).
#[derive(Default)]
struct Sound {
    waiting: VecDeque<[f32; 2]>,
    /// Told apart from the ffmpeg of an earlier place, whose sound is dropped.
    run: u64,
    /// ffmpeg has given all of it.
    ended: bool,
    playing: bool,
    muted: bool,
    /// The frames given since the place it was started at.
    given: u64,
    /// The speaker's last ask: when it came, how many frames it took, and how
    /// long until the first of them is heard, behind what was queued before.
    last: Option<(Instant, u64, Duration)>,
}

impl Sound {
    /// Starts over from another place, and answers the run that may fill it.
    fn restart(&mut self) -> u64 {
        *self = Sound {
            run: self.run + 1,
            playing: self.playing,
            muted: self.muted,
            ..Sound::default()
        };
        self.run
    }

    /// Fills what the speaker asks for at `now`, to be heard `ahead` of that:
    /// silence while the film is
    /// paused or the sound has not come yet, which counts for nothing, and
    /// silence past its end, which counts, so that a picture longer than its
    /// sound goes on.
    fn give(&mut self, out: &mut [[f32; 2]], ahead: Duration, now: Instant) {
        out.fill([0.; 2]);
        if !self.playing {
            self.last = None;
            return;
        }
        let came = self.waiting.len().min(out.len());
        for (out, frame) in out.iter_mut().zip(self.waiting.drain(..came)) {
            if !self.muted {
                *out = frame;
            }
        }
        let took = match self.ended {
            true => out.len(),
            false => came,
        } as u64;
        self.given += took;
        self.last = Some((now, took, ahead.min(AHEAD_AT_MOST)));
    }

    /// How far from its start the speaker is at `now`, at `rate`: what it has
    /// been given, less what it cannot have played yet: its last ask, which it
    /// takes in pieces many frames of a film can fall into, and what was
    /// queued before that.
    fn place(&self, now: Instant, rate: u32) -> Duration {
        let given = frames_take(self.given, (rate, 1));
        match self.last {
            Some((at, took, ahead)) => {
                let left = ahead.saturating_add(frames_take(took, (rate, 1)));
                given.saturating_sub(left.saturating_sub(now.saturating_duration_since(at)))
            }
            None => given,
        }
    }
}

/// [`Sound`] between the thread that reads it and the speaker's.
#[derive(Default)]
struct Shared {
    sound: Mutex<Sound>,
    room: Condvar,
}

impl Shared {
    fn sound(&self) -> MutexGuard<'_, Sound> {
        self.sound.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the sound of run `run` from `out`, no further ahead than
    /// [`SOUND_WAITING`], until it ends or another place is asked for. A last
    /// piece that is not whole, some 20 ms, is let go.
    fn read(&self, run: u64, mut out: impl Read) {
        let mut bytes = [0; 8 * 1024];
        while out.read_exact(&mut bytes).is_ok() {
            let mut sound = self.sound();
            while sound.run == run && sound.waiting.len() >= SOUND_WAITING {
                sound = self
                    .room
                    .wait(sound)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            if sound.run != run {
                return;
            }
            let (frames, _) = bytes.as_chunks::<8>();
            sound.waiting.extend(frames.iter().map(|frame| {
                let [a, b, c, d, e, f, g, h] = *frame;
                [
                    f32::from_le_bytes([a, b, c, d]),
                    f32::from_le_bytes([e, f, g, h]),
                ]
            }));
        }
        let mut sound = self.sound();
        if sound.run == run {
            sound.ended = true;
        }
    }
}

/// The speaker of a film, with the ffmpeg that fills it.
struct Loud {
    shared: Arc<Shared>,
    child: Option<Decode>,
    speaker: Option<crate::audio::Speaker>,
    rate: u32,
    /// What it had been given when that last changed, and when.
    heard: (u64, Instant),
}

impl Loud {
    fn open(now: Instant) -> Result<Loud, String> {
        let shared = Arc::new(Shared::default());
        let speaker = crate::audio::film({
            let shared = shared.clone();
            move |out, ahead| {
                shared.sound().give(out, ahead, Instant::now());
                shared.room.notify_one();
            }
        })?;
        Ok(Loud {
            shared,
            child: None,
            rate: speaker.rate,
            speaker: Some(speaker),
            heard: (0, now),
        })
    }

    fn start(&mut self, ffmpeg: &Path, path: &Path, from: Duration) -> io::Result<()> {
        self.stop();
        let run = self.shared.sound().run;
        let (child, out) = Decode::start(ffmpeg, sound_args(path, from, self.rate))?;
        self.child = Some(child);
        let shared = self.shared.clone();
        thread::spawn(move || shared.read(run, out));
        Ok(())
    }

    /// Ends the ffmpeg that fills it, and drops what waits.
    fn stop(&mut self) {
        self.shared.sound().restart();
        self.shared.room.notify_all();
        self.child = None;
    }

    fn play(&mut self, on: bool, now: Instant) {
        let given = {
            let mut sound = self.shared.sound();
            sound.playing = on;
            sound.given
        };
        self.heard = (given, now);
        if let Some(speaker) = &self.speaker {
            speaker.play(on);
        }
    }

    /// Whether the speaker has taken nothing for [`SPEAKER_GONE`] though
    /// there was something for it, as one that was unplugged does.
    fn gone(&mut self, now: Instant) -> bool {
        let sound = self.shared.sound();
        if sound.given != self.heard.0 || (sound.waiting.is_empty() && !sound.ended) {
            self.heard = (sound.given, now);
        }
        now.saturating_duration_since(self.heard.1) >= SPEAKER_GONE
    }
}

impl Drop for Loud {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What leads where the speaker does not: time, counted while it runs.
#[derive(Clone, Copy, Default)]
struct Clock {
    passed: Duration,
    since: Option<Instant>,
}

impl Clock {
    fn place(&self, now: Instant) -> Duration {
        let running = self.since.map(|since| now.saturating_duration_since(since));
        self.passed.saturating_add(running.unwrap_or_default())
    }

    fn play(&mut self, on: bool, now: Instant) {
        self.passed = self.place(now);
        self.since = on.then_some(now);
    }
}

/// What the window does after a turn of the player.
#[derive(Default)]
pub struct Turn {
    /// The frame to show from here on, where it is another.
    pub frame: Option<Frame>,
    /// How soon to ask again; none where nothing changes until the person
    /// does something.
    pub again: Option<Duration>,
}

/// A film that plays. Dropping it ends its children and takes its file away.
pub struct Player {
    // Dropped in this order: the children, then the file they read.
    picture: Picture,
    sound: Option<Loud>,
    clock: Clock,
    pub film: Film,
    tools: Tools,
    path: PathBuf,
    /// The place both children were started at.
    from: Duration,
    playing: bool,
    muted: bool,
    /// Whether the picture has begun since the film was started or put to
    /// another place: the sound waits for it.
    ready: bool,
    /// The film stands on its last frame, and Play starts it over.
    over: bool,
    /// Another size that is wanted, and since when.
    wanted: Option<((u32, u32), Instant)>,
    _dir: TempDir,
}

impl Player {
    /// Makes a film of `bytes`, to be drawn in `room` (in the screen's
    /// pixels) and paused at its start. It waits for ffprobe and for the
    /// first frame, so it is no call for the window's thread.
    pub fn open(tools: Tools, bytes: &[u8], room: (u32, u32)) -> Result<Player, Trouble> {
        let dir = tempfile::Builder::new()
            .prefix("footplate-film-")
            .tempdir()?;
        let path = dir.path().join("film.mp4");
        std::fs::write(&path, bytes)?;
        let film = probe(&tools.ffprobe, &path)?;
        let now = Instant::now();
        let mut sound = match film.sound && tools.aloud {
            true => Loud::open(now)
                .inspect_err(|why| crate::voice::say(&format!("a film plays with no sound: {why}")))
                .ok(),
            false => None,
        };
        let size = fitted((film.width, film.height), room);
        let mut picture = decoded(&tools, &path, &film, Duration::ZERO, size)?;
        if let Some(sound) = &mut sound {
            sound.start(&tools.ffmpeg, &path, Duration::ZERO)?;
        }
        picture.first()?;
        Ok(Player {
            picture,
            sound,
            clock: Clock::default(),
            film,
            tools,
            path,
            from: Duration::ZERO,
            playing: false,
            muted: false,
            ready: false,
            over: false,
            wanted: None,
            _dir: dir,
        })
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    /// Whether the sound is on, and none where there is none to turn off.
    pub fn sound_on(&self) -> Option<bool> {
        self.sound.as_ref().map(|_| !self.muted)
    }

    pub fn set_sound(&mut self, on: bool) {
        self.muted = !on;
        if let Some(sound) = &self.sound {
            sound.shared.sound().muted = !on;
        }
    }

    /// Where the film is: what the speaker has been given of it, or the
    /// clock's time, and its length once it is over.
    pub fn place(&self, now: Instant) -> Duration {
        if self.over {
            return self.film.length;
        }
        let since = match &self.sound {
            Some(sound) => sound.shared.sound().place(now, sound.rate),
            None => self.clock.place(now),
        };
        self.from.saturating_add(since).min(self.film.length)
    }

    /// Plays or pauses it. Play at its end starts it over.
    pub fn play(&mut self, on: bool, now: Instant) {
        self.playing = on;
        match on && self.over {
            true => self.go_to(Duration::ZERO, now),
            false => self.lead(now),
        }
    }

    /// Puts the film to another place: both children are ended, and started
    /// again there.
    pub fn go_to(&mut self, place: Duration, now: Instant) {
        self.from = place.min(self.last_place());
        self.over = false;
        self.ready = false;
        self.clock = Clock::default();
        self.lead(now);
        self.start_picture(self.from, self.picture.size);
        if let Some(sound) = &mut self.sound
            && let Err(err) = sound.start(&self.tools.ffmpeg, &self.path, self.from)
        {
            crate::voice::say(&format!("a film's sound could not be read: {err}"));
            self.sound = None;
        }
    }

    /// The room the film is drawn in now, in the screen's pixels. The same
    /// film goes on in it, decoded at the new size once that has
    /// [`SETTLED`].
    pub fn set_room(&mut self, room: (u32, u32), now: Instant) {
        let size = fitted((self.film.width, self.film.height), room);
        if size == self.picture.size {
            self.wanted = None;
        } else if self.wanted.is_none_or(|(wanted, _)| wanted != size) {
            self.wanted = Some((size, now));
        }
    }

    /// Brings the film to `now`: the frame that is due, the pause at its end,
    /// and when to ask again.
    pub fn turn(&mut self, now: Instant) -> Turn {
        if let Some((size, since)) = self.wanted
            && now.saturating_duration_since(since) >= SETTLED
        {
            self.wanted = None;
            self.start_picture(self.place(now).min(self.last_place()), size);
        }
        self.picture.look();
        if !self.ready && (self.picture.begun || self.picture.done) {
            self.ready = true;
            self.lead(now);
        }
        if self.playing && self.ready && self.sound.as_mut().is_some_and(|sound| sound.gone(now)) {
            crate::voice::say("a film's speaker is gone: it plays on with no sound");
            self.clock.passed = self.place(now).saturating_sub(self.from);
            self.sound = None;
            self.lead(now);
        }
        if let Some(sound) = &mut self.sound
            && sound.shared.sound().ended
        {
            sound.child = None;
        }
        let place = self.place(now);
        let frame = self.picture.turn(place);
        // From a place between two frames the last one's time runs a little
        // past the length, where no place is.
        let over = self.picture.over(place)
            || (self.picture.over(Duration::MAX) && place >= self.film.length);
        if self.playing && self.ready && over && self.sound_over() {
            self.playing = false;
            self.over = true;
            self.lead(now);
        }
        let coming = !self.picture.begun && !self.picture.done;
        let again = match &self.picture.next {
            Some(next) if self.playing => {
                Some((next.at.saturating_sub(place)).clamp(LOOK_AGAIN / 5, LOOK_AGAIN * 5))
            }
            _ if self.playing || coming || self.wanted.is_some() => Some(LOOK_AGAIN),
            _ => None,
        };
        Turn { frame, again }
    }

    fn sound_over(&self) -> bool {
        self.sound.as_ref().is_none_or(|sound| {
            let sound = sound.shared.sound();
            sound.ended && sound.waiting.is_empty()
        })
    }

    /// The last place that still has a frame: ffmpeg gives none from a place
    /// past the time of the last one.
    fn last_place(&self) -> Duration {
        (self.film.length).saturating_sub(frames_take(3, self.film.rate) / 2)
    }

    /// Has what leads run, or stand: it runs while the film plays and its
    /// picture has begun.
    fn lead(&mut self, now: Instant) {
        let on = self.playing && self.ready;
        match &mut self.sound {
            Some(sound) => sound.play(on, now),
            None => self.clock.play(on, now),
        }
    }

    fn start_picture(&mut self, from: Duration, size: (u32, u32)) {
        self.picture =
            decoded(&self.tools, &self.path, &self.film, from, size).unwrap_or_else(|err| {
                crate::voice::say(&format!("a film could not be read on: {err}"));
                Picture::read(None, io::empty(), from, size, self.film.rate)
            });
    }
}

/// `film`'s frames from `from` on, each `size`.
fn decoded(
    tools: &Tools,
    path: &Path,
    film: &Film,
    from: Duration,
    size: (u32, u32),
) -> io::Result<Picture> {
    let args = picture_args(path, from, film.rate, size);
    let (child, out) = Decode::start(&tools.ffmpeg, args)?;
    Ok(Picture::read(Some(child), out, from, size, film.rate))
}

/// Programs that stand in for ffprobe and ffmpeg, so that a test needs
/// neither: the probe says a film of ten frames a second, 160 by 90 and with
/// no sound, and the other gives those frames at any size and from any place,
/// each filled with its own number, and keeps what it was run with.
#[cfg(all(test, unix))]
pub mod standin {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const FFPROBE: &str = r#"#!/bin/sh
cat "$(dirname "$0")/film.json"
"#;

    const FFMPEG: &str = r#"#!/bin/sh
export LC_ALL=C
D=$(dirname "$0")
echo "$$ $*" >> "$D/runs"
[ -e "$D/broken" ] && exit 1
from=0 size= last=
for arg; do
    [ "$last" = -ss ] && from=$arg
    case "$arg" in *scale=*) size=${arg##*scale=} ;; esac
    last=$arg
done
tenths=${from#*.}
n=$((${from%.*} * 10 + ${tenths%?????}))
bytes=$((${size%:*} * ${size#*:} * 4))
frames=$(cat "$D/frames")
while [ "$n" -lt "$frames" ]; do
    head -c "$bytes" /dev/zero | tr '\0' "\\$(printf %03o "$n")" || exit 0
    n=$((n + 1))
done
"#;

    /// The stand-ins in `dir`, for a film of `frames` frames.
    pub fn make(dir: &Path, frames: u32) -> Tools {
        let put = |name: &str, script: &str| {
            let program = dir.join(name);
            fs::write(&program, script).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
            program
        };
        let seconds = f64::from(frames) / 10.;
        let film = serde_json::json!({
            "streams": [{"codec_type": "video", "width": 160, "height": 90,
                         "avg_frame_rate": "10/1"}],
            "format": {"duration": format!("{seconds:.6}")},
        });
        fs::write(dir.join("film.json"), film.to_string()).unwrap();
        fs::write(dir.join("frames"), frames.to_string()).unwrap();
        Tools {
            ffprobe: put("ffprobe", FFPROBE),
            ffmpeg: put("ffmpeg", FFMPEG),
            aloud: false,
        }
    }

    /// From here on the stand-in for ffmpeg gives no frame.
    pub fn break_it(tools: &Tools) {
        fs::write(tools.ffmpeg.with_file_name("broken"), "").unwrap();
    }

    /// Each run of the stand-in for ffmpeg: its process id and its arguments.
    pub fn runs(tools: &Tools) -> Vec<(i32, String)> {
        fs::read_to_string(tools.ffmpeg.with_file_name("runs"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(pid, args)| (pid.parse().unwrap(), args.to_string()))
            .collect()
    }

    /// Whether a process stands, or a zombie of it.
    pub fn stands(pid: i32) -> bool {
        // SAFETY: signal 0 only asks whether the process is there.
        unsafe { libc::kill(pid, 0) == 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TENTH: Duration = Duration::from_millis(100);

    fn words(args: Vec<OsString>) -> Vec<String> {
        args.into_iter()
            .map(|arg| arg.into_string().unwrap())
            .collect()
    }

    /// Every run may read files alone, takes the file for an MP4 before it is
    /// named, and has its path as one argument, whatever is in it.
    #[test]
    fn every_run_is_held_to_a_file_that_is_an_mp4() {
        let path = Path::new("/tmp/a film; rm -rf $HOME -i x.mp4");
        let from = Duration::from_millis(1500);
        let picture = words(picture_args(path, from, (30_000, 1001), (640, 360)));
        let sound = words(sound_args(path, from, 44_100));
        for args in [&words(probe_args(path)), &picture, &sound] {
            let at = args.iter().position(|arg| arg == "-i").unwrap();
            assert_eq!(args[at + 1], path.to_str().unwrap());
            assert_eq!(args.iter().filter(|arg| *arg == "-i").count(), 1);
            assert_eq!(
                args[at - 4..at],
                ["-protocol_whitelist", "file", "-f", "mp4"]
            );
        }
        for args in [&picture, &sound] {
            let at = args.iter().position(|arg| arg == "-i").unwrap();
            assert!(args[..at].contains(&"-nostdin".to_string()));
            let ss = args.iter().position(|arg| arg == "-ss").unwrap();
            assert!(ss < at, "the place is sought in the file: {args:?}");
            assert_eq!(args[ss + 1], "1.500000");
            assert_eq!(args.last().unwrap(), "pipe:1");
        }
        assert!(
            picture.contains(&"fps=fps=30000/1001:start_time=0,scale=640:360".to_string())
                && picture.contains(&"bgra".to_string())
        );
        let sound = sound.join(" ");
        assert!(
            sound.ends_with("-ac 2 -ar 44100 -f f32le pipe:1"),
            "{sound}"
        );
    }

    /// What ffprobe says is a film, or refused: a side past 8192, and a
    /// length or a rate that does not read.
    #[test]
    fn a_probe_reads_a_film_and_refuses_what_is_none() {
        let probe = |width: u32, turned: i32, rate: &str, length: &str| {
            read_probe(
                &serde_json::json!({
                    "streams": [
                        {"codec_type": "audio", "avg_frame_rate": "0/0"},
                        {"codec_type": "video", "width": 600, "height": 600,
                         "avg_frame_rate": "0/0", "disposition": {"attached_pic": 1}},
                        {"codec_type": "video", "width": width, "height": 1080,
                         "avg_frame_rate": rate, "disposition": {"attached_pic": 0},
                         "side_data_list": [{}, {"rotation": turned}]}],
                    "format": {"duration": length}})
                .to_string(),
            )
        };
        let film = probe(1920, 0, "30000/1001", "62.5").unwrap();
        assert_eq!(
            film,
            Film {
                width: 1920,
                height: 1080,
                rate: (30_000, 1001),
                length: Duration::from_millis(62_500),
                sound: true,
            }
        );
        let turned = probe(1920, -90, "30/1", "1").unwrap();
        assert_eq!((turned.width, turned.height), (1080, 1920));
        assert_eq!(probe(1920, 180, "30/1", "1").unwrap().width, 1920);
        assert_eq!(probe(8192, 0, "1000/1", "1").unwrap().rate, (60, 1));
        for (width, rate, length) in [
            (8193, "30/1", "1"),
            (0, "30/1", "1"),
            (1920, "0/0", "1"),
            (1920, "30/1", "N/A"),
            (1920, "30/1", "0"),
            (1920, "30/1", "-1"),
            (1920, "30/1", "inf"),
            (1920, "30/1", "1e300"),
        ] {
            assert!(
                probe(width, 0, rate, length).is_err(),
                "{width} {rate} {length}"
            );
        }
        for none in ["", "{}", r#"{"streams": [{"codec_type": "audio"}]}"#] {
            assert!(read_probe(none).is_err(), "{none}");
        }
    }

    #[test]
    fn a_film_is_scaled_down_to_its_room_and_never_up() {
        assert_eq!(fitted((1920, 1080), (960, 960)), (960, 540));
        assert_eq!(fitted((1080, 1920), (960, 960)), (540, 960));
        assert_eq!(fitted((320, 180), (4000, 4000)), (320, 180));
        assert_eq!(fitted((320, 180), (0, 0)), (1, 1));
        assert_eq!(place_words(Duration::from_millis(62_900)), "1:02");
        assert_eq!(place_words(Duration::from_secs(3723)), "1:02:03");
    }

    /// Asks until `ready`, since a reader's thread gives in its own time.
    fn until(what: &str, mut ready: impl FnMut() -> bool) {
        let started = Instant::now();
        while !ready() {
            assert!(started.elapsed() < Duration::from_secs(20), "never: {what}");
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// `count` frames of one pixel, ten a second, each its number.
    fn picture(count: u8, from: Duration) -> Picture {
        let bytes: Vec<u8> = (0..count).flat_map(|n| [n; 4]).collect();
        Picture::read(None, io::Cursor::new(bytes), from, (1, 1), (10, 1))
    }

    /// The frame shown at a place in the sound is the newest that is due: one
    /// that is early waits, late ones are skipped, and the last stands until
    /// its time is through.
    #[test]
    fn the_frame_shown_follows_the_sound_and_late_ones_are_skipped() {
        const RATE: u32 = 1000;
        let start = Instant::now();
        let mut sound = Sound {
            playing: true,
            waiting: vec![[0.5; 2]; 450].into(),
            ..Sound::default()
        };
        let mut picture = picture(9, Duration::ZERO);
        until("the first frame", || {
            picture.look();
            picture.begun
        });
        let first = picture.turn(sound.place(start, RATE)).unwrap();
        assert_eq!((first.bytes[0], first.at), (0, Duration::ZERO));

        // The speaker takes 100 ms of it, and plays that by and by.
        let mut out = [[0.; 2]; 100];
        sound.give(&mut out, Duration::ZERO, start);
        assert_eq!(out[99], [0.5; 2]);
        assert_eq!(sound.place(start, RATE), Duration::ZERO);
        assert!(picture.turn(sound.place(start, RATE)).is_none());
        let place = sound.place(start + TENTH / 2, RATE);
        assert_eq!(place, TENTH / 2);
        assert!(picture.turn(place).is_none(), "the second frame is early");
        // It asks for nothing more, so the film goes no further.
        assert_eq!(sound.place(start + TENTH * 9, RATE), TENTH);

        // Three asks later the frames between are late.
        for n in 1..4 {
            sound.give(&mut out, Duration::ZERO, start + TENTH * n);
        }
        let place = sound.place(start + TENTH * 4, RATE);
        assert_eq!(place, TENTH * 4);
        let mut shown = Vec::new();
        until("the fifth frame", || {
            shown.extend(picture.turn(place).map(|frame| frame.bytes[0]));
            shown.last() == Some(&4)
        });

        // The sound runs out: what is not there yet counts for nothing, and
        // once it has ended the silence counts, so that the picture goes on.
        sound.give(&mut out, Duration::ZERO, start + TENTH * 4);
        assert_eq!(
            sound.place(start + TENTH * 9, RATE),
            Duration::from_millis(450)
        );
        assert_eq!((out[49], out[50]), ([0.5; 2], [0.; 2]));
        sound.ended = true;
        sound.give(&mut out, Duration::ZERO, start + TENTH * 5);
        assert_eq!(
            sound.place(start + TENTH * 9, RATE),
            Duration::from_millis(550)
        );
        // What a speaker has queued is not heard yet: it holds the film back.
        sound.give(&mut out, TENTH * 2, start + TENTH * 6);
        for (heard, place) in [(6, 350), (7, 450), (9, 650), (20, 650)] {
            let place = Duration::from_millis(place);
            assert_eq!(sound.place(start + TENTH * heard, RATE), place);
        }
        until("the last frame", || {
            shown.extend(picture.turn(TENTH * 8).map(|frame| frame.bytes[0]));
            picture.look();
            picture.done
        });
        assert_eq!(shown.last(), Some(&8));
        assert!(!picture.over(TENTH * 8) && picture.over(TENTH * 9));

        // Paused it gives silence that counts for nothing, and muted it gives
        // silence that counts.
        let mut sound = Sound {
            waiting: vec![[0.5; 2]; 200].into(),
            muted: true,
            ..Sound::default()
        };
        sound.give(&mut out, Duration::ZERO, start);
        assert_eq!((sound.given, out[0]), (0, [0.; 2]));
        sound.playing = true;
        sound.give(&mut out, Duration::ZERO, start);
        assert_eq!((sound.given, out[0]), (100, [0.; 2]));
        assert_eq!(sound.restart(), 1);
        assert!(sound.waiting.is_empty() && sound.playing && sound.muted);
        assert_eq!(sound.place(start, RATE), Duration::ZERO);
    }

    /// No more than four frames wait, however many ffmpeg would give: the pipe
    /// is not read past them.
    #[test]
    fn at_most_four_frames_wait_in_memory() {
        struct Counted(Arc<Mutex<usize>>);
        impl Read for Counted {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                *self.0.lock().unwrap() += 1;
                Ok(buf.len())
            }
        }
        let read = Arc::new(Mutex::new(0));
        let mut picture =
            Picture::read(None, Counted(read.clone()), Duration::ZERO, (1, 1), (10, 1));
        until("four frames", || {
            picture.look();
            *read.lock().unwrap() == WAITING
        });
        thread::sleep(Duration::from_millis(50));
        assert_eq!(*read.lock().unwrap(), WAITING);
        // One is shown, and one more is read.
        assert!(picture.turn(Duration::ZERO).is_some());
        until("a fifth", || *read.lock().unwrap() == WAITING + 1);
    }

    /// The sound is read no further ahead than its bound, and the reader of
    /// an earlier place ends and gives nothing.
    #[test]
    fn the_sound_waits_for_the_speaker_and_an_earlier_place_s_is_dropped() {
        let shared = Arc::new(Shared::default());
        let reader = thread::spawn({
            let shared = shared.clone();
            move || shared.read(0, io::repeat(0))
        });
        until("the sound is full", || {
            shared.sound().waiting.len() >= SOUND_WAITING
        });
        assert!(shared.sound().waiting.len() < SOUND_WAITING + 1024);
        shared.sound().restart();
        shared.room.notify_all();
        reader.join().unwrap();
        assert!(shared.sound().waiting.is_empty() && !shared.sound().ended);
        shared.read(0, io::empty());
        assert!(!shared.sound().ended, "an earlier run ends nothing");
        shared.read(1, io::Cursor::new(vec![0; 16 * 1024]));
        assert!(shared.sound().ended);
        assert_eq!(shared.sound().waiting.len(), 2048);
    }

    /// The programs are found where both are, first folder first, and nowhere
    /// where one is missing.
    #[cfg(unix)]
    #[test]
    fn the_programs_are_found_on_the_path_or_not_at_all() {
        let (one, both) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let tools = standin::make(both.path(), 1);
        std::fs::write(one.path().join("ffmpeg"), "no program").unwrap();
        let folders = [
            PathBuf::from("bin"),
            one.path().to_path_buf(),
            both.path().to_path_buf(),
        ];
        let found = Tools::among(&folders).unwrap();
        assert_eq!(
            (found.ffmpeg, found.ffprobe),
            (tools.ffmpeg.clone(), tools.ffprobe)
        );
        assert_eq!(Tools::among(&folders[..2]), None);
        let path = std::env::join_paths(&folders).unwrap();
        assert_eq!(Tools::here(&path).unwrap().ffmpeg, tools.ffmpeg);
    }

    /// Turns `player` at `now` until it has shown frame `n`.
    #[cfg(unix)]
    fn shows(player: &mut Player, n: u8, now: Instant) {
        until(&format!("frame {n}"), || {
            let frame = player.turn(now).frame;
            frame.is_some_and(|frame| frame.bytes.iter().all(|byte| *byte == n))
        });
    }

    /// A film over the stand-ins: it plays by the clock, pauses, goes to
    /// another place, goes on at another size, stands on its last frame and
    /// starts over; its children end with each, and with it.
    #[cfg(unix)]
    #[test]
    fn a_film_plays_is_put_to_another_place_ends_and_leaves_no_child() {
        let dir = tempfile::tempdir().unwrap();
        let tools = standin::make(dir.path(), 60);
        let mut player = Player::open(tools.clone(), b"a film", (80, 80)).unwrap();
        let file = player.path.clone();
        assert_eq!(std::fs::read(&file).unwrap(), b"a film");
        assert_eq!(player.film.length, Duration::from_secs(6));
        assert_eq!(player.sound_on(), None);
        let start = Instant::now();

        // Paused, it shows its first frame and asks for no more.
        shows(&mut player, 0, start);
        assert_eq!(player.turn(start).again, None);
        assert_eq!(player.place(start + TENTH * 9), Duration::ZERO);
        player.play(true, start);
        assert!(player.turn(start).again.is_some());
        shows(&mut player, 1, start + TENTH);
        shows(&mut player, 5, start + TENTH * 5);
        player.play(false, start + TENTH * 5);
        assert_eq!(player.place(start + TENTH * 50), TENTH * 5);

        // Another place, paused: its frame shows, and Play goes on from it.
        let at = start + TENTH * 50;
        player.go_to(TENTH * 20, at);
        shows(&mut player, 20, at);
        assert_eq!(player.place(at + TENTH), TENTH * 20);
        player.play(true, at);
        shows(&mut player, 21, at + TENTH);

        // Another room: the size changes once it has settled, and the place
        // does not.
        player.set_room((160, 160), at + TENTH);
        player.turn(at + TENTH);
        assert_eq!(standin::runs(&tools).len(), 2);
        let settled = at + TENTH + SETTLED * 2;
        until("a frame at the new size", || {
            let frame = player.turn(settled).frame;
            frame.is_some_and(|frame| frame.size == (160, 90) && frame.bytes[0] == 24)
        });
        assert_eq!(player.place(settled), TENTH * 24);

        // Its end: it stands on the last frame, and Play starts it over.
        let end = at + TENTH * 60;
        let mut last = 0;
        until("the end", || {
            if let Some(frame) = player.turn(end).frame {
                last = frame.bytes[0];
            }
            !player.playing()
        });
        assert_eq!((last, player.place(end)), (59, player.film.length));
        assert_eq!(player.turn(end).again, None);
        for (pid, _) in standin::runs(&tools) {
            assert!(!standin::stands(pid), "none is left while the film stands");
        }
        player.play(true, end);
        shows(&mut player, 0, end);
        assert_eq!(player.place(end), Duration::ZERO);

        // Past the end is as far as a frame is still to come.
        player.go_to(TENTH * 900, end);
        shows(&mut player, 58, end);
        shows(&mut player, 59, end + TENTH);

        // One with most of the film still to give is ended with the player.
        player.go_to(Duration::ZERO, end);
        shows(&mut player, 0, end);
        let runs = standin::runs(&tools);
        assert_eq!(runs.len(), 6, "{runs:?}");
        let (last, earlier) = runs.split_last().unwrap();
        assert!(earlier.iter().all(|(pid, _)| !standin::stands(*pid)));
        assert!(standin::stands(last.0), "a child is waited for as it ends");
        drop(player);
        assert!(!standin::stands(last.0));
        assert!(!file.exists() && !file.parent().unwrap().exists());

        // One that ffmpeg gives no frame of is no film to play here.
        standin::break_it(&tools);
        assert!(matches!(
            Player::open(tools, b"", (80, 80)),
            Err(Trouble::Unreadable(_))
        ));
    }

    /// The real programs, where the machine has both: a film of a few frames
    /// that ffmpeg makes is played to its end, its picture right side up in
    /// BGRA. The gate needs no ffmpeg, and says so where there is none.
    #[cfg(unix)]
    #[test]
    fn a_real_film_is_decoded_where_ffmpeg_is_here() {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let Some(tools) = Tools::here(&path) else {
            return eprintln!("not run: no ffmpeg and ffprobe here");
        };
        let tools = Tools {
            aloud: false,
            ..tools
        };
        let dir = tempfile::tempdir().unwrap();
        let made = dir.path().join("made.mp4");
        // Blue at first and red from the third frame; mpeg4, which every
        // build of ffmpeg can write.
        let status = Command::new(&tools.ffmpeg)
            .args(["-v", "error", "-nostdin", "-f", "lavfi", "-i"])
            .arg("color=blue:size=64x32:rate=10:duration=0.2")
            .args(["-f", "lavfi", "-i"])
            .arg("color=red:size=64x32:rate=10:duration=0.4")
            .args(["-filter_complex", "[0][1]concat", "-c:v", "mpeg4"])
            .arg(&made)
            .status()
            .unwrap();
        assert!(status.success());
        let bytes = std::fs::read(&made).unwrap();
        let mut player = Player::open(tools, &bytes, (32, 32)).unwrap();
        assert_eq!((player.film.width, player.film.height), (64, 32));
        assert_eq!((player.film.rate, player.film.sound), ((10, 1), false));
        let start = Instant::now();
        player.play(true, start);
        let mut shown = Vec::new();
        until("six frames", || {
            if let Some(frame) = player.turn(start + TENTH * shown.len() as u32).frame {
                assert_eq!(frame.size, (32, 16));
                shown.push([frame.bytes[0], frame.bytes[1], frame.bytes[2]]);
            }
            shown.len() == 6
        });
        until("its end", || {
            player.turn(start + TENTH * 9);
            !player.playing()
        });
        let near =
            |got: [u8; 3], want: [u8; 3]| got.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 30);
        assert!(near(shown[0], [255, 0, 0]), "blue first: {shown:?}");
        assert!(near(shown[5], [0, 0, 255]), "then red: {shown:?}");
    }
}
