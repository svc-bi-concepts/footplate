use objc2_core_foundation::CFRetained;
use objc2_core_video::CVPixelBuffer;
use std::ffi::{CString, c_char};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::ptr::NonNull;

pub type Buffer = CFRetained<CVPixelBuffer>;

unsafe extern "C" {
    fn check_in(name: *const c_char) -> u32;
    fn make_buffer(w: i32, h: i32) -> *mut CVPixelBuffer;
    fn hand_over(port: u32, pid: i32, buffers: *const *const CVPixelBuffer);
    fn connect_ring(name: *const c_char);
    fn fill_surface(index: u32, src: *const u8, row: usize, height: usize);
    fn release_ring();
    fn restrict_probe();
    fn wait_ns(ns: u64);
    fn first_byte(buffer: *const CVPixelBuffer) -> u8;
}

pub struct Ring {
    pub name: CString,
    pub buffers: [Buffer; 3],
    port: u32,
}

impl Ring {
    pub fn new(w: usize, h: usize) -> Self {
        let name = CString::new(format!(
            "dev.yardr.footplate.lines.{}.1",
            std::process::id()
        ))
        .unwrap();
        // The create rule gives us one retained reference per slot.
        unsafe {
            let port = check_in(name.as_ptr());
            let buffers = std::array::from_fn(|_| {
                CFRetained::from_raw(NonNull::new(make_buffer(w as i32, h as i32)).unwrap())
            });
            Self {
                name,
                buffers,
                port,
            }
        }
    }

    pub fn send(&self, pid: u32) {
        let ptrs = self.buffers.each_ref().map(|b| &**b as *const _);
        // hand_over sends all three ports synchronously and consumes the service.
        unsafe { hand_over(self.port, pid as i32, ptrs.as_ptr()) }
    }
}

// Exactly one receiver on the single child request thread.
pub struct Receiver;
impl Receiver {
    pub fn new(name: &str) -> Self {
        let name = CString::new(name).unwrap();
        unsafe { connect_ring(name.as_ptr()) }
        Self
    }

    pub fn write(&mut self, slot: u32, w: usize, h: usize, pixels: &[u8]) {
        assert_eq!(pixels.len(), 4 * w * h);
        unsafe { fill_surface(slot, pixels.as_ptr(), 4 * w, h) }
    }
}
impl Drop for Receiver {
    fn drop(&mut self) {
        unsafe { release_ring() }
    }
}

pub fn shared_fd(bytes: usize) -> OwnedFd {
    let name = CString::new(format!("/frames-{}", std::process::id())).unwrap();
    // Only the host opens by name. Unlink even before sizing the object.
    unsafe {
        let fd = libc::shm_open(
            name.as_ptr(),
            libc::O_RDWR | libc::O_CREAT | libc::O_EXCL,
            0o600,
        );
        assert!(fd >= 0, "shm_open: {}", std::io::Error::last_os_error());
        let fd = OwnedFd::from_raw_fd(fd);
        assert_eq!(libc::shm_unlink(name.as_ptr()), 0);
        assert_eq!(libc::ftruncate(fd.as_raw_fd(), bytes as i64), 0);
        fd
    }
}

pub fn inherit(cmd: &mut Command, fd: &OwnedFd) {
    let raw = fd.as_raw_fd();
    // dup2(fd,fd) leaves CLOEXEC set, so clear it explicitly in either case.
    unsafe {
        cmd.pre_exec(move || {
            if libc::dup2(raw, 3) < 0 || libc::fcntl(3, libc::F_SETFD, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

pub struct Map(*mut u8, usize);

// SAFETY: the owning mapping moves to the worker once, with no other
// Rust references. Request and reply fence access across processes.
unsafe impl Send for Map {}
impl Map {
    pub fn new(fd: i32, n: usize, writable: bool) -> Self {
        let prot = libc::PROT_READ | if writable { libc::PROT_WRITE } else { 0 };
        let p = unsafe { libc::mmap(std::ptr::null_mut(), n, prot, libc::MAP_SHARED, fd, 0) };
        assert_ne!(
            p,
            libc::MAP_FAILED,
            "mmap: {}",
            std::io::Error::last_os_error()
        );
        Self(p.cast(), n)
    }

    pub fn write(&mut self, bytes: &[u8]) {
        assert_eq!(self.1, bytes.len());
        // The reply is the fence. Never offer the slot during the host copy.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.0, self.1) }
    }
    pub fn copy(&self) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts(self.0, self.1) }.to_vec()
    }
}
impl Drop for Map {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.0.cast(), self.1);
        }
    }
}

pub fn probe() {
    let exe = std::env::current_exe().unwrap();
    match std::env::args().nth(1).as_deref() {
        Some("restricted") => {
            unsafe { restrict_probe() }
            Map::new(3, 4096, true).write(&[42; 4096]);
        }
        Some("receive") => {
            let mut receiver = Receiver::new(&std::env::args().nth(2).unwrap());
            for slot in 0..3 {
                receiver.write(slot, 4, 4, &[77 + slot as u8; 64]);
            }
        }
        _ => {
            let fd = shared_fd(4096);
            let mut cmd = Command::new(&exe);
            inherit(&mut cmd, &fd);
            assert!(cmd.arg("restricted").status().unwrap().success());
            assert_eq!(Map::new(fd.as_raw_fd(), 4096, false).copy(), [42; 4096]);
            eprintln!("deny-default child wrote all 4096 bytes through inherited fd 3");

            // Exercise CoreVideo allocation (including the property dictionary
            // callbacks), Mach transfer and the padded stride of a tiny buffer.
            let ring = Ring::new(4, 4);
            let mut child = Command::new(exe)
                .arg("receive")
                .arg(ring.name.to_str().unwrap())
                .spawn()
                .unwrap();
            ring.send(child.id());
            assert!(child.wait().unwrap().success());
            for (slot, buffer) in ring.buffers.iter().enumerate() {
                assert_eq!(unsafe { first_byte(&**buffer) }, 77 + slot as u8);
            }
            eprintln!("three distinct IOSurface writes received");
        }
    }
}

pub fn wait_until(at: std::time::Instant) {
    if let Some(delay) = at.checked_duration_since(std::time::Instant::now()) {
        unsafe { wait_ns(delay.as_nanos() as u64) }
    }
}
