//! A single Mac Lines launch checks in one name. Every device size gets
//! its own three slots and return queue, even if the last scene lives on.
use objc2_core_foundation::CFRetained;
use objc2_core_video::CVPixelBuffer;
use std::{
    ffi::{CString, c_char, c_void},
    io,
    ptr::NonNull,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

type Buffer = CFRetained<CVPixelBuffer>;
const SLOTS: usize = 3;

unsafe extern "C" {
    fn lines_check_in(name: *const c_char) -> u32;
    fn lines_close(port: u32);
    fn lines_buffer(width: u32, height: u32) -> *mut CVPixelBuffer;
    fn lines_send(
        port: u32,
        child: i32,
        buffers: *const *const CVPixelBuffer,
        count: usize,
    ) -> bool;
    fn lines_frame(
        source: &CVPixelBuffer,
        slot: *mut c_void,
        release: unsafe extern "C" fn(*const c_void, *const c_void),
    ) -> *mut CVPixelBuffer;
}

struct Port(u32);
impl Port {
    fn open(name: &str) -> Option<Self> {
        let name = CString::new(name).ok()?;
        // SAFETY: the call copies this terminated string. A nonzero
        // result transfers the receive right to us.
        let port = unsafe { lines_check_in(name.as_ptr()) };
        (port != 0).then(|| Self(port))
    }
}
impl Drop for Port {
    fn drop(&mut self) {
        // SAFETY: this is the sole owner of the receive right.
        unsafe { lines_close(self.0) }
    }
}

pub(crate) struct Service {
    pub name: String,
    port: Port,
}

impl Service {
    pub fn open() -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("dev.yardr.footplate.lines.{}.{n}", std::process::id());
        Some(Self {
            port: Port::open(&name)?,
            name,
        })
    }

    pub fn reopen(name: &str) -> io::Result<Self> {
        Ok(Self {
            port: Port::open(name).ok_or_else(|| io::Error::other("Cannot check in the view."))?,
            name: name.to_owned(),
        })
    }

    // Send the grant down the pipe first. The child only looks us up
    // after reading it. Close the service on either outcome.
    pub fn send(self, child: u32, ring: &Ring) -> io::Result<()> {
        let ptrs = ring.buffers.each_ref().map(|b| &**b as *const _);
        // SAFETY: port and all three buffers live through the bounded call.
        if unsafe { lines_send(self.port.0, child as i32, ptrs.as_ptr(), SLOTS) } {
            Ok(())
        } else {
            Err(io::Error::other("Cannot give the view its surfaces."))
        }
    }
}

pub(crate) struct Ring {
    pub size: [u32; 2],
    buffers: [Buffer; SLOTS],
    free: mpsc::Receiver<usize>,
    release: mpsc::Sender<usize>,
}

// A fresh wrapper per frame. CF retains it across canvas, scene and
// command buffer, so even a coalesced or discarded frame returns once.
struct Slot(mpsc::Sender<usize>, usize);

unsafe extern "C" fn release_slot(_: *const c_void, ptr: *const c_void) {
    // SAFETY: lines_frame takes one Box on success. Its immutable
    // single-element array calls this release exactly once.
    let slot = unsafe { Box::from_raw(ptr.cast_mut().cast::<Slot>()) };
    let _ = slot.0.send(slot.1);
}

#[derive(Clone)]
pub(crate) struct Frame(pub Buffer);

// SAFETY: CoreVideo retains and releases are thread safe. Only an opaque
// reference travels to gpui. No Rust reference to pixel memory is made.
unsafe impl Send for Frame {}

impl Ring {
    pub fn new(size: [u32; 2]) -> io::Result<Self> {
        let make = || {
            // SAFETY: the caller checked the device size. CoreVideo
            // returns a retained buffer or null on allocation failure.
            let raw = unsafe { lines_buffer(size[0], size[1]) };
            let ptr =
                NonNull::new(raw).ok_or_else(|| io::Error::other("Cannot allocate a surface."))?;
            Ok::<_, io::Error>(unsafe { CFRetained::from_raw(ptr) })
        };
        let buffers = [make()?, make()?, make()?];
        let (release, free) = mpsc::channel();
        for i in 0..SLOTS {
            release.send(i).unwrap();
        }
        Ok(Self {
            size,
            buffers,
            free,
            release,
        })
    }

    pub fn grant(&self) -> io::Result<usize> {
        self.free
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| io::ErrorKind::TimedOut.into())
    }

    pub fn frame(&self, index: usize) -> io::Result<Frame> {
        let slot = Box::into_raw(Box::new(Slot(self.release.clone(), index))).cast();
        // SAFETY: the source lives through the call. On success the new
        // wrapper owns a surface reference and the release callback's Box.
        let raw = unsafe { lines_frame(&self.buffers[index], slot, release_slot) };
        let Some(ptr) = NonNull::new(raw) else {
            unsafe { drop(Box::from_raw(slot.cast::<Slot>())) };
            return Err(io::Error::other("Cannot present a surface."));
        };
        Ok(Frame(unsafe { CFRetained::from_raw(ptr) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_returns_only_after_the_last_frame_reference() {
        let ring = Ring::new([7, 3]).unwrap();
        let a = ring.grant().unwrap();
        let frame = ring.frame(a).unwrap();
        let scene = frame.clone();
        drop(frame);
        let b = ring.grant().unwrap();
        let c = ring.grant().unwrap();
        assert_eq!([a, b, c], [0, 1, 2]);
        assert!(ring.free.try_recv().is_err());
        let resized = Ring::new([8, 3]).unwrap();
        drop(scene);
        assert_eq!(ring.free.try_recv().unwrap(), a);
        assert!(ring.free.try_recv().is_err());
        assert_eq!(resized.free.try_iter().count(), SLOTS);
    }
}
