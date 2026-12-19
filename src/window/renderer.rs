//! lines-v1 transport. One child per open view. A stalled read or write is
//! interrupted by terminating the child, including when the pane closes.
use crate::plugins::Plugin;
use gpui::{Bounds, Pixels, Point, RenderImage, point, px, size};
use serde_json::Value;
use std::{
    collections::HashSet,
    io::{self, Read, Write},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Screen {
    pub w: f32,
    pub h: f32,
    pub k: f32,
}
impl Screen {
    fn pixels(self) -> Option<[u32; 2]> {
        let w = (self.w * self.k).round() as u32;
        let h = (self.h * self.k).round() as u32;
        ((1..=8192).contains(&w) && (1..=8192).contains(&h) && w * h <= 16_777_216)
            .then_some([w, h])
    }
}
pub(super) struct Snapshot {
    pub data: Value,
    pub beads: HashSet<String>,
}
pub(super) struct Request {
    pub generation: u64,
    pub snapshot: Arc<Snapshot>,
    pub screen: Screen,
    pub dark: bool,
    pub camera: [f32; 3],
}

/// A camera change reuses the last snapshot. Always send the first one
/// on a fresh pipe, even when the previous worker drew this generation.
fn write_request(
    out: &mut impl Write,
    id: u64,
    job: &Request,
    last: Option<u64>,
) -> io::Result<()> {
    let s = job.screen;
    if s.pixels().is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let changed = last != Some(job.generation);
    let bytes = serde_json::to_vec(&serde_json::json!({
        "api": "lines-v1", "id": id, "screen": [s.w, s.h, s.k],
        "camera": job.camera, "dark": job.dark,
        "data": changed.then_some(&job.snapshot.data)
    }))?;
    if bytes.len() >= 8 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    out.write_all(&bytes)?;
    out.write_all(b"\n")?;
    out.flush()
}

pub(super) struct Painted {
    pub image: Arc<RenderImage>,
    pub motion: Vec<[f32; 4]>,
    pub started: Instant,
    pub wagons: Vec<(String, Bounds<Pixels>)>,
    pub overflow: Vec<(usize, Point<Pixels>)>,
    pub stations: Vec<(String, Point<Pixels>)>,
    pub lines: Vec<(String, Point<Pixels>)>,
}

#[derive(serde::Deserialize)]
struct Header {
    api: String,
    id: u64,
    size: [u32; 2],
    #[serde(default)]
    motion: Vec<[f32; 4]>,
    wagons: Vec<(String, [f32; 4])>,
    overflow: Vec<(usize, [f32; 2])>,
    stations: Vec<(String, [f32; 2])>,
    lines: Vec<(String, [f32; 2])>,
}

fn read_frame(
    input: &mut impl Read,
    id: u64,
    job: &Request,
    started: Instant,
) -> io::Result<Painted> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > 1024 * 1024 {
        return Err(invalid());
    }
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes)?;
    let h: Header = serde_json::from_slice(&bytes)?;
    let [w, height] = job.screen.pixels().ok_or_else(invalid)?;
    let coord = |v: f32| v.abs() <= 1e6;
    if h.api != "lines-v1"
        || h.id != id
        || h.size != [w, height]
        || h.wagons.len() + h.lines.len() + h.stations.len() + h.overflow.len() + h.motion.len()
            > 8192
        || h.motion
            .iter()
            .any(|b| !b.iter().copied().all(coord) || b[2] <= 0. || b[3] <= 0.)
        || h.wagons.iter().any(|(bead, b)| {
            !job.snapshot.beads.contains(bead)
                || !b.iter().copied().all(coord)
                || b[2] < 0.
                || b[3] < 0.
        })
        || h.stations
            .iter()
            .chain(&h.lines)
            .any(|(name, p)| name.len() > 1024 || !p.iter().copied().all(coord))
        || h.overflow
            .iter()
            .any(|(n, p)| *n > 1_000_000 || !p.iter().copied().all(coord))
    {
        return Err(invalid());
    }
    let mut pixels = image::RgbaImage::new(w, height);
    input.read_exact(&mut pixels)?;
    let pos = |[x, y]: [f32; 2]| point(px(x), px(y));
    Ok(Painted {
        motion: h.motion,
        started,
        image: Arc::new(RenderImage::new([image::Frame::new(pixels)])),
        wagons: h
            .wagons
            .into_iter()
            .map(|(name, [x, y, w, h])| (name, Bounds::new(pos([x, y]), size(px(w), px(h)))))
            .collect(),
        lines: h
            .lines
            .into_iter()
            .map(|(name, p)| (name, pos(p)))
            .collect(),
        stations: h
            .stations
            .into_iter()
            .map(|(name, p)| (name, pos(p)))
            .collect(),
        overflow: h.overflow.into_iter().map(|(n, p)| (n, pos(p))).collect(),
    })
}

enum Watch {
    Drawing,
    Idle,
    Stop,
}
pub(super) struct Worker {
    pub jobs: async_channel::Sender<Request>,
    stop: mpsc::Sender<Watch>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.stop.send(Watch::Stop);
    }
}

impl Worker {
    pub fn start(
        plugin: Arc<Plugin>,
        ready: async_channel::Sender<Result<(u64, Painted), String>>,
        cx: &mut gpui::App,
    ) -> (Self, gpui::Subscription) {
        let (send, jobs) = async_channel::bounded::<Request>(1);
        let (stop, watch) = mpsc::channel();
        let timer = stop.clone();
        // On Quit the window can be gone before the watchdog runs.
        // Let gpui wait for the same cleanup as closing the pane.
        let (finished, done) = async_channel::bounded::<()>(1);
        let quit = stop.clone();
        let subscription = cx.on_app_quit(move |_| {
            let _ = quit.send(Watch::Stop);
            let done = done.clone();
            async move {
                let _ = done.recv().await;
            }
        });
        std::thread::spawn(move || {
            let mut view = match plugin.launch(|| jobs.is_closed()) {
                Ok(view) => view,
                Err(why) => {
                    let _ = ready.force_send(Err(why.to_string()));
                    return;
                }
            };
            let mut input = view.child.stdin.take().unwrap();
            let mut output = view.child.stdout.take().unwrap();
            let closing = ready.clone();
            std::thread::spawn(move || {
                let mut drawing = false;
                loop {
                    let event = if drawing {
                        watch.recv_timeout(Duration::from_secs(15)).ok()
                    } else {
                        watch.recv().ok()
                    };
                    match event {
                        Some(Watch::Drawing) => drawing = true,
                        Some(Watch::Idle) => drawing = false,
                        _ => break,
                    }
                }
                // The cage owns the child. Drop reaps it and clears the
                // Metal cache before letting the next worker start.
                drop(view);
                drop(finished);
                drop(closing);
            });
            let mut last = None;
            let mut id = 0u64;
            while let Ok(job) = jobs.recv_blocking() {
                let started = Instant::now();
                id += 1;
                if timer.send(Watch::Drawing).is_err() {
                    break;
                }
                let result = write_request(&mut input, id, &job, last)
                    .and_then(|()| read_frame(&mut output, id, &job, started));
                last = Some(job.generation);
                let _ = timer.send(Watch::Idle);
                let failed = result.is_err();
                if cfg!(debug_assertions) {
                    eprintln!(
                        "{} frame {} {:.0}x{:.0} {:.1} ms {}",
                        plugin.id,
                        id,
                        job.screen.w,
                        job.screen.h,
                        started.elapsed().as_secs_f64() * 1000.,
                        if failed { "failed" } else { "ready" }
                    );
                }
                let Ok(picture) = result else { break };
                if ready.force_send(Ok((job.generation, picture))).is_err() {
                    break;
                }
            }
            let _ = timer.send(Watch::Stop);
        });
        (Self { jobs: send, stop }, subscription)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_views_check_dimensions_generation_and_bead_scope() {
        let req = Request {
            generation: 1,
            screen: Screen {
                w: 2.,
                h: 1.,
                k: 2.,
            },
            camera: [1., 0., 0.],
            dark: true,
            snapshot: Arc::new(Snapshot {
                data: serde_json::json!({"depots": []}),
                beads: HashSet::from(["a".to_owned()]),
            }),
        };
        for (last, full) in [(None, true), (Some(1), false), (Some(0), true)] {
            let mut wire = Vec::new();
            write_request(&mut wire, 3, &req, last).unwrap();
            assert!(wire.ends_with(b"\n"));
            let sent: Value = serde_json::from_slice(&wire).unwrap();
            assert_eq!(sent["api"], "lines-v1");
            assert_eq!(sent["id"], 3);
            assert_eq!(sent["screen"], serde_json::json!([2., 1., 2.]));
            assert_eq!(
                &sent["data"],
                if full {
                    &req.snapshot.data
                } else {
                    &Value::Null
                }
            );
        }
        let frame = |id: u64, width: usize, bead: &str| {
            let header = serde_json::to_vec(&serde_json::json!({
                "api": "lines-v1", "id": id, "size": [width, 2],
                "wagons": [[bead, [1., 1., 1., 1.]]],
                "overflow": [], "lines": [], "stations": []
            }))
            .unwrap();
            let mut data = (header.len() as u32).to_le_bytes().to_vec();
            data.extend(header);
            data.extend([0; 32]);
            data
        };
        let read = |b: &[u8]| read_frame(&mut &b[..], 1, &req, Instant::now()).is_ok();
        assert!(read(&frame(1, 4, "a")));
        assert!(!read(&frame(2, 4, "a")));
        assert!(!read(&frame(1, 4, "b")));
        assert!(!read(&frame(1, 5, "a")));
        assert!(!read(&[255; 4]));
        let mut cut = frame(1, 4, "a");
        cut.pop();
        assert!(!read(&cut));
    }
}
