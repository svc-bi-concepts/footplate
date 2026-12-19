mod mac;
mod wire;

use gpui::{
    App, Bounds, Context, Corners, Window, WindowBounds, WindowOptions, canvas, prelude::*, px,
    size,
};
use gpui_apple::metal_renderer::NEXT_DRAW;
use serde_json::json;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{process, thread};
use wire::{Case, Frame, Picture, Worker};

type Receipt = (Instant, Duration);
struct View {
    ring: Option<mac::Ring>,
    frame: Option<Frame>,
    pending: Option<(mpsc::Sender<Receipt>, mpsc::Sender<Instant>)>,
    case: Case,
}

impl Render for View {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let Some(frame) = &self.frame else {
            return gpui::div().into_any_element();
        };
        let picture = match &frame.picture {
            Picture::Image(image) => Ok(image.clone()),
            Picture::Slot(slot) => Err(self.ring.as_ref().unwrap().buffers[*slot].clone()),
        };
        let pending = self.pending.take();
        let case = self.case;
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                assert_eq!(bounds.size, size(px(case.w as f32), px(case.h as f32)));
                assert_eq!(window.scale_factor(), 2.);
                let before = Instant::now();
                match picture {
                    Ok(image) => window
                        .paint_image(bounds, bounds, Corners::default(), image, 0, false)
                        .unwrap(),
                    Err(buffer) => window.paint_surface(bounds, buffer),
                }
                if let Some((paint, draw)) = pending {
                    let now = Instant::now();
                    assert!(NEXT_DRAW.lock().replace(draw).is_none());
                    paint.send((now, now - before)).unwrap();
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

fn sample(pid: u32) -> [f64; 4] {
    let host = process::id();
    let list = format!("{host},{pid}");
    let ps = process::Command::new("/bin/ps")
        .args(["-p", &list, "-o", "pid=,%cpu=,rss="])
        .output()
        .unwrap();
    assert!(ps.status.success());
    let mut sample = [0.; 4];
    for line in std::str::from_utf8(&ps.stdout).unwrap().lines() {
        let mut fields = line.split_whitespace();
        let i = if fields.next().unwrap().parse::<u32>().unwrap() == host {
            0
        } else {
            2
        };
        sample[i] = fields.next().unwrap().parse().unwrap();
        sample[i + 1] = fields.next().unwrap().parse::<f64>().unwrap() / 1024.;
    }
    assert!(sample[1] > 0. && sample[3] > 0.);
    sample
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.
}

type Mail = async_channel::Sender<(Frame, mpsc::Sender<Receipt>, mpsc::Sender<Instant>)>;

fn measure(worker: &mut Worker, tx: &Mail, tick: usize) -> [f64; 3] {
    let frame = worker.ask(tick);
    let start = frame.start;
    let creation = frame.creation;
    let (paint, receipt) = mpsc::channel();
    let (draw, times) = mpsc::channel();
    tx.send_blocking((frame, paint, draw)).unwrap();
    let deadline = Duration::from_secs(10);
    let (painted, upload) = receipt.recv_timeout(deadline).expect("gpui paint");
    let draw_start = times.recv_timeout(deadline).expect("Metal draw");
    let completed = times.recv_timeout(deadline).expect("GPU completion");
    [
        ms(painted - start),
        ms(completed - start),
        ms(creation + upload + (completed - draw_start)),
    ]
}

fn bench(mut worker: Worker, tx: Mail, seconds: usize) {
    let pid = worker.pid();
    // GPU and shader startup belong to B4. Prime both camera positions.
    for tick in [0, 1, 0] {
        measure(&mut worker, &tx, tick);
    }
    for motion in [false, true] {
        let start = Instant::now();
        let end = start + Duration::from_secs(seconds as u64);
        let samples = thread::spawn(move || {
            (0..seconds)
                .map(|i| {
                    let at = start + Duration::from_millis(i as u64 * 1000 + 500);
                    mac::wait_until(at);
                    sample(pid)
                })
                .collect::<Vec<_>>()
        });
        let mut frames = Vec::new();
        let mut free = start;
        let mut wake_ms = Vec::new();
        let mut asked = 0;
        let target = if motion { seconds * 12 } else { 1 };
        for i in 0..target {
            let at = start + Duration::from_secs_f64(i as f64 / 12.);
            if at < free {
                continue;
            }
            mac::wait_until(at);
            wake_ms.push(ms(at.elapsed()));
            // One outstanding request. Skip missed ticks instead of catching up.
            if Instant::now() >= end || at.elapsed() >= Duration::from_secs_f64(1. / 12.) {
                continue;
            }
            asked += 1;
            let frame = measure(&mut worker, &tx, if motion { i + 1 } else { 0 });
            free = Instant::now();
            frames.push(frame);
        }
        mac::wait_until(end);
        let samples = samples.join().unwrap();
        println!(
            "{}",
            json!({"motion":motion,"samples":samples,"frames":frames,"asked":asked,"target":target,"wake_ms":wake_ms})
        );
    }
    worker.finish();
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.first().map(String::as_str) {
        Some("probe" | "restricted" | "receive") => return mac::probe(),
        Some("child") => return wire::child(Case::parse(&args[1..])),
        _ => {}
    }
    let case = Case::parse(&args);
    let seconds = args.get(4).map_or(30, |v| v.parse().unwrap());
    let (w, h) = case.pixels();
    let ring = (case.arm == "iosurface").then(|| mac::Ring::new(w, h));
    let worker = Worker::start(case, ring.as_ref());
    let (tx, rx) = async_channel::bounded(1);
    let thread = thread::spawn(move || bench(worker, tx, seconds));
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(case.w as f32), px(case.h as f32)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            is_resizable: false,
            ..Default::default()
        };
        cx.open_window(options, move |_, cx| {
            cx.new(|cx: &mut Context<View>| {
                cx.spawn(async move |view, cx| {
                    while let Ok((frame, paint, draw)) = rx.recv().await {
                        view.update(cx, |view, cx| {
                            if let Some(Frame {
                                picture: Picture::Image(image),
                                ..
                            }) = view.frame.replace(frame)
                            {
                                cx.drop_image(image, None);
                            }
                            view.pending = Some((paint, draw));
                            cx.notify();
                        })
                        .unwrap();
                    }
                    thread.join().unwrap();
                    cx.update(|cx| cx.quit());
                })
                .detach();
                View {
                    frame: None,
                    ring,
                    pending: None,
                    case,
                }
            })
        })
        .unwrap();
    });
}
