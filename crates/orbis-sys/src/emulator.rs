//! Freestanding shadPS4 0.21 entry. Never linked into a console build.
use core::{
    alloc::{GlobalAlloc, Layout},
    ffi::c_void,
    ptr,
};

// v0.11 crt/crt1.c process_param_t. Entry count one, optional pointers null.
// The emulator initializes the thread and HLE libraries before invoking _start.
#[repr(C, align(8))]
struct ProcessParam {
    size: u64,
    magic: u32,
    count: u32,
    optional: [u64; 10],
}
const _: () = assert!(size_of::<ProcessParam>() == 96);

#[used]
// SAFETY: This is the sole process block in builds without crt1.o.
#[unsafe(link_section = ".sce_process_param")]
static PARAM: ProcessParam = ProcessParam {
    size: 96,
    magic: 0x4942_524f,
    count: 1,
    optional: [0; 10],
};

#[macro_export]
macro_rules! native_main {
    ($run:path) => {
        // SAFETY: This isolated profile has no CRT. RunMainEntry passes the
        // parameter block and cleanup pointer using the x86-64 SysV ABI.
        #[unsafe(export_name = "_start")]
        pub extern "C" fn orbis_start(
            _: *const core::ffi::c_void,
            _: *const core::ffi::c_void,
        ) -> ! {
            let _ = $crate::debug(c"LostSDK SHADPS4 START\n");
            $crate::allocator::finish($run())
        }
    };
}

/// The emulator's process exit is unimplemented. Return control to the test
/// runner after application resources have been dropped, without busy-waiting.
pub fn finish(status: i32) -> ! {
    let mut line = *b"LostSDK SHADPS4 DONE code=000\n\0";
    let mut code = u8::try_from(status).unwrap_or(255);
    for digit in line[26..29].iter_mut().rev() {
        *digit = b'0' + code % 10;
        code /= 10;
    }
    if let Ok(s) = core::ffi::CStr::from_bytes_with_nul(&line) {
        let _ = crate::debug(s);
    }
    loop {
        let _ = crate::usleep(250_000);
    }
}

unsafe extern "C" {
    fn sceKernelMapFlexibleMemory(base: &mut *mut c_void, len: usize, prot: i32, flags: i32)
    -> i32;
    fn sceKernelReleaseFlexibleMemory(base: *mut c_void, len: usize) -> i32;
}

const PAGE: usize = 16 * 1024;
pub struct System;

// SAFETY: Each allocation owns a separate page-aligned mapping, released
// using the same rounded size. Unsupported over-alignment fails explicitly.
unsafe impl GlobalAlloc for System {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > PAGE {
            return ptr::null_mut();
        }
        let Some(size) = layout.size().checked_next_multiple_of(PAGE) else {
            return ptr::null_mut();
        };
        let mut p = ptr::null_mut();
        // SAFETY: A null input requests a fresh kernel-chosen CPU read/write mapping.
        let code = unsafe { sceKernelMapFlexibleMemory(&mut p, size, 3, 0) };
        if code == 0 { p.cast() } else { ptr::null_mut() }
    }
    unsafe fn dealloc(&self, address: *mut u8, layout: Layout) {
        // SAFETY: GlobalAlloc requires a live pointer and the original layout.
        unsafe {
            sceKernelReleaseFlexibleMemory(address.cast(), layout.size().next_multiple_of(PAGE))
        };
    }
}
