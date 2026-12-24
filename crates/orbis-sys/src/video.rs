//! Main VideoOut port, linear RGBA8. See tools/check-devices.c and ABI.md.
use crate::mutex::{Mutex, MutexGuard};
use core::{ffi::c_void, ptr};

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;
const ALIGN: usize = 2 * 1024 * 1024;
const SLOT: usize = (WIDTH * HEIGHT * 4).next_multiple_of(ALIGN);
const TOTAL: usize = 2 * SLOT;
const POLLS: usize = 2000;
static PORT: Mutex<bool> = Mutex::new(false);

#[repr(C)]
#[derive(Default)]
struct Attribute {
    fields: [u32; 6],
    reserved: [u64; 2],
}

#[repr(C)]
#[derive(Default)]
struct Status {
    counts: [u64; 3],
    arg: i64,
    reserved: [u64; 2],
    gpu_pending: i32,
    pending: i32,
    current: i32,
    padding: u32,
}

const _: () = {
    assert!(size_of::<Attribute>() == 40 && align_of::<Attribute>() == 8);
    assert!(size_of::<Status>() == 64 && align_of::<Status>() == 8);
    assert!(core::mem::offset_of!(Status, arg) == 24);
    assert!(core::mem::offset_of!(Status, current) == 56);
};

#[cfg(orbis)]
mod ffi {
    use super::*;
    unsafe extern "C" {
        pub fn sceVideoOutOpen(user: i32, bus: i32, index: i32, param: *const c_void) -> i32;
        pub fn sceVideoOutClose(handle: i32) -> i32;
        pub fn sceVideoOutSetBufferAttribute(
            attr: &mut Attribute,
            format: u32,
            tile: u32,
            aspect: u32,
            width: u32,
            height: u32,
            pitch: u32,
        );
        pub fn sceVideoOutRegisterBuffers(
            handle: i32,
            start: i32,
            ptrs: *const *mut c_void,
            count: i32,
            attr: &Attribute,
        ) -> i32;
        pub fn sceVideoOutUnregisterBuffers(handle: i32, set: i32) -> i32;
        pub fn sceVideoOutSetFlipRate(handle: i32, rate: i32) -> i32;
        pub fn sceVideoOutSubmitFlip(handle: i32, buffer: i32, mode: u32, arg: i64) -> i32;
        pub fn sceVideoOutGetFlipStatus(handle: i32, status: &mut Status) -> i32;
        pub fn sceKernelGetDirectMemorySize() -> usize;
        pub fn sceKernelAllocateDirectMemory(
            start: i64,
            end: i64,
            len: usize,
            alignment: usize,
            kind: i32,
            offset: &mut i64,
        ) -> i32;
        pub fn sceKernelMapDirectMemory(
            base: &mut *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            offset: i64,
            alignment: usize,
        ) -> i32;
        pub fn sceKernelMunmap(base: *mut c_void, len: usize) -> i32;
        pub fn sceKernelReleaseDirectMemory(offset: i64, len: usize) -> i32;
    }
}

#[cfg(all(test, not(orbis)))]
mod ffi;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Busy,
    Open(i32),
    Allocate(i32),
    Map(i32),
    NullMap,
    Register(i32),
    Rate(i32),
    Submit(i32),
    Status(i32),
    Sleep(i32),
    Timeout,
    Pending,
    Close(i32),
    Unmap(i32),
    Release(i32),
}

pub struct Video {
    unavailable: MutexGuard<'static, bool>,
    handle: Option<i32>,
    offset: Option<i64>,
    base: *mut c_void,
    set: Option<i32>,
    back: i32,
    sequence: i64,
    pending: bool,
}

impl Video {
    pub fn open() -> Result<Self, Error> {
        let port = PORT.try_lock().ok_or(Error::Busy)?;
        if *port {
            return Err(Error::Busy);
        }
        // SAFETY: System user, main bus and index zero accept default parameters.
        let h = unsafe { ffi::sceVideoOutOpen(0xff, 0, 0, ptr::null()) };
        if h < 0 {
            return Err(Error::Open(h));
        }
        // Record each acquired resource before the next fallible operation.
        let mut video = Self {
            unavailable: port,
            handle: Some(h),
            offset: None,
            base: ptr::null_mut(),
            set: None,
            back: 0,
            sequence: 0,
            pending: false,
        };
        let mut offset = 0;
        // SAFETY: The full direct-memory range is queried first. The allocation
        // is a multiple of the alignment and the offset cell is writable.
        let code = unsafe {
            ffi::sceKernelAllocateDirectMemory(
                0,
                ffi::sceKernelGetDirectMemorySize() as i64,
                TOTAL,
                ALIGN,
                3,
                &mut offset,
            )
        };
        if code != 0 {
            return Err(Error::Allocate(code));
        }
        video.offset = Some(offset);
        let mut base = ptr::null_mut();
        // SAFETY: The offset covers TOTAL live bytes. Request CPU/GPU read-write
        // and let the kernel select a virtual address.
        let code =
            unsafe { ffi::sceKernelMapDirectMemory(&mut base, TOTAL, 0x33, 0, offset, ALIGN) };
        if code != 0 {
            return Err(Error::Map(code));
        }
        if base.is_null() {
            return Err(Error::NullMap);
        }
        video.base = base;
        let mut attr = Attribute::default();
        // SAFETY: The two disjoint aligned buffers are inside this mapping.
        // Initialize all bytes before making them visible to scanout or Rust.
        let set = unsafe {
            base.cast::<u8>().write_bytes(0, TOTAL);
            let pointers = [base, base.byte_add(SLOT)];
            ffi::sceVideoOutSetBufferAttribute(
                &mut attr,
                0x8000_2200,
                1,
                0,
                WIDTH as u32,
                HEIGHT as u32,
                WIDTH as u32,
            );
            ffi::sceVideoOutRegisterBuffers(h, 0, pointers.as_ptr(), 2, &attr)
        };
        if set < 0 {
            return Err(Error::Register(set));
        }
        video.set = Some(set);
        // SAFETY: The port owns a live registered buffer set. Rate zero is 60 Hz.
        let code = unsafe { ffi::sceVideoOutSetFlipRate(h, 0) };
        if code != 0 {
            return Err(Error::Rate(code));
        }
        let status = video.status()?;
        if status.pending != 0 || status.gpu_pending != 0 {
            return Err(Error::Pending);
        }
        video.back = i32::from(status.current == 0);
        video.sequence = status.arg.max(0);
        Ok(video)
    }

    fn status(&self) -> Result<Status, Error> {
        let mut status = Status::default();
        // SAFETY: The handle is live and the checked output layout accepts all bits.
        let code = unsafe { ffi::sceVideoOutGetFlipStatus(self.handle.unwrap(), &mut status) };
        if code != 0 {
            return Err(Error::Status(code));
        }
        Ok(status)
    }

    pub fn pixels(&mut self) -> Result<&mut [[u8; 4]], Error> {
        if self.pending {
            return Err(Error::Pending);
        }
        // SAFETY: back is 0 or 1, never the active or queued slot. Its initialized
        // pixels fit within SLOT and the exclusive borrow prevents flips or close.
        Ok(unsafe {
            let base = self.base.byte_add(self.back as usize * SLOT);
            core::slice::from_raw_parts_mut(base.cast(), WIDTH * HEIGHT)
        })
    }

    pub fn present(&mut self) -> Result<(), Error> {
        if self.pending {
            return Err(Error::Pending);
        }
        let seq = self.sequence.checked_add(1).unwrap_or(1);
        #[cfg(orbis)]
        // SAFETY: x86-64 includes SSE. Publish write-combined stores before submission.
        unsafe {
            core::arch::x86_64::_mm_sfence()
        };
        // SAFETY: No pixel borrows remain. This back slot belongs to the live set.
        let code = unsafe { ffi::sceVideoOutSubmitFlip(self.handle.unwrap(), self.back, 1, seq) };
        if code != 0 {
            return Err(Error::Submit(code));
        }
        self.pending = true;
        self.sequence = seq;
        self.wait()
    }

    pub fn wait(&mut self) -> Result<(), Error> {
        if !self.pending {
            return Ok(());
        }
        for _ in 0..POLLS {
            let status = self.status()?;
            if status.arg == self.sequence && status.current == self.back {
                self.back ^= 1;
                self.pending = false;
                return Ok(());
            }
            #[cfg(orbis)]
            crate::usleep(1000).map_err(Error::Sleep)?;
        }
        Err(Error::Timeout)
    }

    pub fn close(mut self) -> Result<(), Error> {
        self.finish()
    }

    fn finish(&mut self) -> Result<(), Error> {
        let Some(h) = self.handle.take() else {
            return Ok(());
        };
        // SAFETY: Registration belongs to this handle. Unregistration can fail
        // for the active scanout, so close the port before unmapping in all cases.
        let detached = self
            .set
            .is_none_or(|set| unsafe { ffi::sceVideoOutUnregisterBuffers(h, set) == 0 });
        // SAFETY: The handle has been taken and will never be used again.
        let close = unsafe { ffi::sceVideoOutClose(h) };
        if close != 0 {
            *self.unavailable = true;
            // The display may still read this region. Leave it mapped until exit.
            if !detached {
                return Err(Error::Close(close));
            }
        }
        if !self.base.is_null() {
            // SAFETY: No port can still reference these pixels, and no borrow survives.
            let code = unsafe { ffi::sceKernelMunmap(self.base, TOTAL) };
            if code != 0 {
                return Err(Error::Unmap(code));
            }
        }
        if let Some(offset) = self.offset {
            // SAFETY: Allocation succeeded and no mapping remains.
            let code = unsafe { ffi::sceKernelReleaseDirectMemory(offset, TOTAL) };
            if code != 0 {
                return Err(Error::Release(code));
            }
        }
        if close != 0 {
            return Err(Error::Close(close));
        }
        Ok(())
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}
