//! Controlled pair, borrowing the lines-v1 framing. The fixture lives on
//! the child side, so only the timing-critical fields cross the pipe.
use crate::mac::{self, Map, Receiver};
use gpui::RenderImage;
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use yard_view::{Renderer, scene::Screen, yard_core::Description};

#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub w: usize,
    pub h: usize,
    pub k: usize,
    pub arm: &'static str,
    pub signal: bool,
}

impl Case {
    pub fn pixels(self) -> (usize, usize) {
        (self.w * self.k, self.h * self.k)
    }

    pub fn parse(args: &[String]) -> Self {
        let w = args[2].parse().unwrap();
        let h = match w {
            1440 => 900,
            2200 => 1400,
            _ => panic!("width"),
        };
        let k = args[3].parse().unwrap();
        assert!(matches!(k, 1 | 2));
        let arm = match args[0].as_str() {
            "pipe" => "pipe",
            "fd" => "fd",
            "iosurface" => "iosurface",
            _ => panic!("transport"),
        };
        let signal = match args[1].as_str() {
            "cpu" => false,
            "signal" => true,
            _ => panic!("scene"),
        };
        Self {
            w,
            h,
            k,
            arm,
            signal,
        }
    }
}

fn header(out: &mut impl Write, obj: Value) {
    let buf = serde_json::to_vec(&obj).unwrap();
    out.write_all(&(buf.len() as u32).to_le_bytes()).unwrap();
    out.write_all(&buf).unwrap();
    out.flush().unwrap();
}

fn read_header(input: &mut impl Read) -> Value {
    let mut len = [0; 4];
    input.read_exact(&mut len).unwrap();
    let n = u32::from_le_bytes(len) as usize;
    assert!(n <= 1024 * 1024);
    let mut buf = vec![0; n];
    input.read_exact(&mut buf).unwrap();
    serde_json::from_slice(&buf).unwrap()
}

fn synthetic(w: usize, h: usize, tick: usize) -> Vec<u8> {
    let mut image = vec![0; w * h * 4];
    for (y, row) in image.chunks_exact_mut(w * 4).enumerate() {
        let band = (y * 255 / h) as u8;
        for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
            let bright = ((x + tick * 8) % w) < w / 10;
            pixel.copy_from_slice(&[band, if bright { 216 } else { 48 }, (x >> 4) as u8, 255]);
        }
    }
    image
}

pub fn child(case: Case) {
    let (w, h) = case.pixels();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut input = io::stdin()
        .lock()
        .lines()
        .map(|line| serde_json::from_str::<Value>(&line.unwrap()).unwrap());
    let mut fd = None;
    let mut ring = None;
    if case.arm != "pipe" {
        let offer = input.next().unwrap();
        assert_eq!(offer["transports"], json!(["pipe", case.arm]));
        header(&mut out, json!({"transport":case.arm}));
        if case.arm == "fd" {
            fd = Some(Map::new(3, 4 * w * h, true));
        } else {
            ring = Some(Receiver::new(offer["service"].as_str().unwrap()));
        }
    }
    let mut renderer = case.signal.then(|| {
        let yard =
            Description::from_json(include_str!("../local/signalbox-rs/yards/line.json")).unwrap();
        let mut renderer = Renderer::default();
        renderer.set_board(yard.state_at(9 * 60 + 20));
        renderer
    });
    let screen = Screen {
        w: case.w as f32,
        h: case.h as f32,
        k: case.k as f32,
    };
    let mut zoomed = None;
    for req in input {
        assert_eq!(req["screen"], json!([case.w, case.h, case.k]));
        let tick = req["tick"].as_u64().unwrap() as usize;
        let pixels = if let Some(renderer) = renderer.as_mut() {
            let camera = if tick == 0 {
                [1., 0., 0.]
            } else {
                zoomed.expect("fit before animation")
            };
            let (frame, projection) = renderer
                .draw(screen, true, camera)
                .expect("Signalbox frame");
            if tick == 0 {
                // Signalbox stops posing figures below its legibility threshold.
                // Centre the zoom on the first station of the fitted scene.
                let p = projection.stations[0].1;
                let zoom = 5.;
                zoomed = Some([
                    zoom,
                    (screen.w / 2. - f32::from(p.x)) * zoom,
                    (screen.h / 2. - f32::from(p.y)) * zoom,
                ]);
            } else if tick == 1 {
                eprintln!("motion areas: {}", projection.motion.len());
                assert!(
                    !projection.motion.is_empty(),
                    "no Signalbox animation at this zoom"
                );
            }
            frame.bgra
        } else {
            synthetic(w, h, tick)
        };
        assert_eq!(pixels.len(), w * h * 4);
        let mut reply = json!({"api":"lines-v1","id":req["id"],"size":[w,h]});
        if let Some(ring) = ring.as_mut() {
            assert_eq!(req["surfaces"], 3);
            let slot = req["slot"].as_u64().unwrap() as u32;
            ring.write(slot, w, h, &pixels);
            reply["surface"] = json!(slot);
        } else if let Some(fd) = fd.as_mut() {
            fd.write(&pixels);
            reply["fd"] = json!(3);
        }
        header(&mut out, reply);
        if case.arm == "pipe" {
            out.write_all(&pixels).unwrap();
            out.flush().unwrap();
        }
    }
}

pub enum Picture {
    Image(Arc<RenderImage>),
    Slot(usize),
}

pub struct Frame {
    pub start: Instant,
    pub picture: Picture,
    pub creation: Duration,
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub struct Worker {
    process: Process,
    case: Case,
    map: Option<Map>,
    id: usize,
}

impl Worker {
    pub fn start(case: Case, ring: Option<&mac::Ring>) -> Self {
        let (w, h) = case.pixels();
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.arg("child")
            .args(std::env::args().skip(1).take(4))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let fd = (case.arm == "fd").then(|| mac::shared_fd(4 * w * h));
        if let Some(fd) = &fd {
            mac::inherit(&mut cmd, fd);
        }
        let mut process = Process(cmd.spawn().unwrap());
        let child = &mut process.0;
        if case.arm != "pipe" {
            let offer = json!({"transports":["pipe",case.arm],"service":ring.map(|r|r.name.to_str().unwrap())});
            writeln!(child.stdin.as_mut().unwrap(), "{offer}").unwrap();
            assert_eq!(
                read_header(child.stdout.as_mut().unwrap())["transport"],
                case.arm
            );
            if let Some(ring) = ring {
                ring.send(child.id());
            }
        }
        let map = fd.map(|fd| Map::new(fd.as_raw_fd(), 4 * w * h, false));
        Self {
            process,
            case,
            map,
            id: 0,
        }
    }

    pub fn pid(&self) -> u32 {
        self.process.0.id()
    }

    pub fn finish(mut self) {
        drop(self.process.0.stdin.take());
        assert!(self.process.0.wait().unwrap().success());
    }

    pub fn ask(&mut self, tick: usize) -> Frame {
        let c = self.case;
        let (w, h) = c.pixels();
        let n = 4 * w * h;
        let child = &mut self.process.0;
        let out = child.stdin.as_mut().unwrap();
        let input = child.stdout.as_mut().unwrap();
        self.id += 1;
        let slot = self.id % 3;
        let mut req = json!({"api":"lines-v1","screen":[c.w,c.h,c.k],"id":self.id,"tick":tick});
        if c.arm == "iosurface" {
            req["surfaces"] = json!(3);
            req["slot"] = json!(slot);
        }
        let request = format!("{req}\n");
        let start = Instant::now();
        out.write_all(request.as_bytes()).unwrap();
        let reply = read_header(input);
        assert_eq!(reply["api"], "lines-v1");
        assert_eq!(reply["size"], json!([w, h]));
        assert_eq!(reply["id"], self.id);
        if c.arm == "iosurface" {
            assert_eq!(reply["surface"], slot);
            return Frame {
                start,
                picture: Picture::Slot(slot),
                creation: Duration::ZERO,
            };
        }
        assert!(reply.get("surface").is_none());
        let pixels = if let Some(map) = &self.map {
            assert_eq!(reply["fd"], 3);
            map.copy()
        } else {
            assert!(reply.get("fd").is_none());
            let mut bytes = vec![0; n];
            input.read_exact(&mut bytes).unwrap();
            bytes
        };
        let before = Instant::now();
        let rgba = image::RgbaImage::from_raw(w as u32, h as u32, pixels).unwrap();
        let image = Arc::new(RenderImage::new([image::Frame::new(rgba)]));
        Frame {
            start,
            picture: Picture::Image(image),
            creation: before.elapsed(),
        }
    }
}
