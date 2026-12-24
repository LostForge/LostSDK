//! Host-only driver for the same Video lifecycle as the native calls.
#![allow(non_snake_case)]
extern crate alloc;

use super::*;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicI32, AtomicI64, Ordering::Relaxed};

static STORAGE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static EVENTS: Mutex<Vec<&str>> = Mutex::new(Vec::new());
static FRONT: AtomicI32 = AtomicI32::new(0);
static ARG: AtomicI64 = AtomicI64::new(0);
static FAIL: AtomicI32 = AtomicI32::new(0);

fn log(event: &'static str) {
    EVENTS.try_lock().unwrap().push(event);
}

pub(super) unsafe fn sceVideoOutOpen(user: i32, bus: i32, index: i32, p: *const c_void) -> i32 {
    assert!(p.is_null());
    assert_eq!((user, bus, index), (255, 0, 0));
    9
}
pub(super) unsafe fn sceKernelGetDirectMemorySize() -> usize {
    512 << 20
}
pub(super) unsafe fn sceKernelAllocateDirectMemory(
    start: i64,
    end: i64,
    len: usize,
    align: usize,
    kind: i32,
    offset: &mut i64,
) -> i32 {
    assert_eq!(
        (start, end, len, align, kind),
        (0, 512 << 20, 16 << 20, 2 << 20, 3)
    );
    *offset = 0x200000;
    0
}
pub(super) unsafe fn sceKernelMapDirectMemory(
    base: &mut *mut c_void,
    len: usize,
    prot: i32,
    flags: i32,
    offset: i64,
    align: usize,
) -> i32 {
    assert_eq!(
        (len, prot, flags, offset, align),
        (TOTAL, 0x33, 0, 0x200000, ALIGN)
    );
    if FAIL.load(Relaxed) == 1 {
        return -1;
    }
    let mut memory = STORAGE.try_lock().unwrap();
    memory.resize(TOTAL, 0xaa);
    *base = memory.as_mut_ptr().cast();
    0
}
pub(super) unsafe fn sceVideoOutSetBufferAttribute(
    _: &mut Attribute,
    format: u32,
    tile: u32,
    aspect: u32,
    w: u32,
    h: u32,
    pitch: u32,
) {
    assert_eq!(
        (format, tile, aspect, w, h, pitch),
        (0x80002200, 1, 0, 1920, 1080, 1920)
    );
}
pub(super) unsafe fn sceVideoOutRegisterBuffers(
    h: i32,
    start: i32,
    buffers: *const *mut c_void,
    count: i32,
    _: &Attribute,
) -> i32 {
    assert_eq!((h, start, count), (9, 0, 2));
    // SAFETY: Video supplies two live pointers for the duration of the call.
    let ptrs = unsafe { core::slice::from_raw_parts(buffers, 2) };
    assert_eq!(ptrs[1].addr() - ptrs[0].addr(), SLOT);
    if FAIL.load(Relaxed) == 2 { -2 } else { 7 }
}
pub(super) unsafe fn sceVideoOutSetFlipRate(h: i32, rate: i32) -> i32 {
    assert_eq!((h, rate), (9, 0));
    0
}
pub(super) unsafe fn sceVideoOutSubmitFlip(h: i32, slot: i32, mode: u32, arg: i64) -> i32 {
    assert_eq!((h, mode), (9, 1));
    assert_ne!(slot, FRONT.load(Relaxed));
    if FAIL.load(Relaxed) == 3 {
        return -3;
    }
    ARG.store(arg, Relaxed);
    FRONT.store(slot, Relaxed);
    0
}
pub(super) unsafe fn sceVideoOutGetFlipStatus(_: i32, status: &mut Status) -> i32 {
    status.arg = ARG.load(Relaxed);
    status.current = FRONT.load(Relaxed);
    match FAIL.load(Relaxed) {
        4 => status.arg -= 1,
        5 => status.current ^= 1,
        6 => return -6,
        _ => (),
    }
    0
}
pub(super) unsafe fn sceVideoOutUnregisterBuffers(h: i32, set: i32) -> i32 {
    assert_eq!((h, set), (9, 7));
    log("unregister");
    -9
}
pub(super) unsafe fn sceVideoOutClose(h: i32) -> i32 {
    assert_eq!(h, 9);
    log("close");
    if FAIL.load(Relaxed) == 7 { -7 } else { 0 }
}
pub(super) unsafe fn sceKernelMunmap(_: *mut c_void, len: usize) -> i32 {
    assert_eq!(len, TOTAL);
    log("unmap");
    STORAGE.try_lock().unwrap().clear();
    0
}
pub(super) unsafe fn sceKernelReleaseDirectMemory(offset: i64, len: usize) -> i32 {
    assert_eq!((offset, len), (0x200000, TOTAL));
    log("release");
    0
}

fn events(expected: &[&str]) {
    let mut events = EVENTS.try_lock().unwrap();
    assert_eq!(events.as_slice(), expected);
    events.clear();
}

#[test]
fn partial_setup_flip_fencing_and_teardown() {
    FAIL.store(1, Relaxed);
    assert!(matches!(Video::open(), Err(Error::Map(-1))));
    events(&["close", "release"]);
    FAIL.store(2, Relaxed);
    assert!(matches!(Video::open(), Err(Error::Register(-2))));
    events(&["close", "unmap", "release"]);

    FAIL.store(0, Relaxed);
    let mut v = Video::open().unwrap();
    assert!(matches!(Video::open(), Err(Error::Busy)));
    let first = v.pixels().unwrap();
    assert_eq!(first.len(), WIDTH * HEIGHT);
    assert_eq!(first[0], [0; 4]);
    first[0] = [4; 4];
    FAIL.store(3, Relaxed);
    assert_eq!(v.present(), Err(Error::Submit(-3)));
    assert_eq!(v.pixels().unwrap()[0], [4; 4]);
    FAIL.store(4, Relaxed);
    assert_eq!(v.present(), Err(Error::Timeout));
    assert_eq!(v.present(), Err(Error::Pending));
    FAIL.store(5, Relaxed);
    assert_eq!(v.wait(), Err(Error::Timeout));
    FAIL.store(6, Relaxed);
    assert_eq!(v.wait(), Err(Error::Status(-6)));
    assert!(matches!(v.pixels(), Err(Error::Pending)));
    FAIL.store(0, Relaxed);
    v.wait().unwrap();
    assert_eq!(v.pixels().unwrap()[0], [0; 4]);
    v.present().unwrap();
    assert_eq!(v.pixels().unwrap()[0], [4; 4]);
    v.close().unwrap();
    events(&["unregister", "close", "unmap", "release"]);

    let v = Video::open().unwrap();
    FAIL.store(7, Relaxed);
    assert_eq!(v.close(), Err(Error::Close(-7)));
    events(&["unregister", "close"]);
    assert!(matches!(Video::open(), Err(Error::Busy)));
    *STORAGE.try_lock().unwrap() = Vec::new();
}
