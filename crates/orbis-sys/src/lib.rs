//! ABI boundary for the ps4-homebrew-dev SDK v0.11.
#![no_std]

#[cfg(all(
    orbis,
    not(all(
        target_arch = "x86_64",
        target_os = "freebsd",
        target_pointer_width = "64"
    ))
))]
compile_error!("Use cargo-orbis to configure the native ABI");

#[cfg(any(orbis, test))]
mod address;
#[cfg(any(all(orbis, not(shadps4)), all(test, unix, not(orbis))))]
pub mod allocator;
#[cfg(all(orbis, shadps4))]
#[path = "emulator.rs"]
pub mod allocator;
#[cfg(any(orbis, test))]
pub mod audio;
#[cfg(orbis)]
pub mod file;
pub mod mutex;
#[cfg(any(orbis, test))]
pub mod pad;
#[cfg(orbis)]
pub mod udp;
#[cfg(any(orbis, test))]
pub mod video;

#[cfg(any(orbis, all(test, unix)))]
pub mod raw {
    use core::ffi::{c_char, c_int, c_void};

    unsafe extern "C" {
        pub fn sceKernelDebugOutText(channel: c_int, text: *const c_char) -> c_int;
        pub fn abort() -> !;
        pub fn __error() -> *mut c_int;
        pub fn posix_memalign(ptr: *mut *mut c_void, alignment: usize, size: usize) -> c_int;
        pub fn free(ptr: *mut c_void);
        pub fn usleep(micros: u32) -> c_int;
        #[cfg(not(shadps4))]
        pub fn open(path: *const c_char, flags: c_int, ...) -> c_int;
        #[cfg(shadps4)]
        pub fn open(path: *const c_char, flags: c_int, mode: u16) -> c_int;
        pub fn read(fd: c_int, dst: *mut c_void, count: usize) -> isize;
        pub fn write(fd: c_int, src: *const c_void, count: usize) -> isize;
        pub fn close(fd: c_int) -> c_int;
        pub fn unlink(path: *const c_char) -> c_int;
    }
}

#[cfg(orbis)]
fn errno() -> i32 {
    // SAFETY: __error returns this thread's initialized errno cell.
    unsafe { *raw::__error() }
}

#[cfg(all(orbis, not(shadps4)))]
pub fn debug(text: &core::ffi::CStr) -> i32 {
    // SAFETY: The synchronous call receives a live NUL-terminated string.
    unsafe { raw::sceKernelDebugOutText(0, text.as_ptr()) }
}

#[cfg(all(orbis, shadps4))]
pub fn debug(text: &core::ffi::CStr) -> i32 {
    let bytes = text.to_bytes();
    // SAFETY: fd 1 is the emulator TTY and bytes lives through the synchronous write.
    let n = unsafe { raw::write(1, bytes.as_ptr().cast(), bytes.len()) };
    if n == bytes.len() as isize { 0 } else { -1 }
}

#[cfg(all(orbis, shadps4))]
pub fn abort() -> ! {
    allocator::finish(127)
}

#[cfg(all(orbis, not(shadps4)))]
pub fn abort() -> ! {
    // SAFETY: The C abort routine has no preconditions and never returns.
    unsafe { raw::abort() }
}

#[cfg(orbis)]
pub fn usleep(micros: u32) -> Result<(), i32> {
    // SAFETY: The scalar argument is passed by value. No pointers are retained.
    if unsafe { raw::usleep(micros) } == 0 {
        Ok(())
    } else {
        Err(errno())
    }
}

/// Emit exactly one C entry point in a native binary.
#[cfg(all(orbis, not(shadps4)))]
#[macro_export]
macro_rules! native_main {
    ($run:path) => {
        // SAFETY: The SDK CRT imports this one symbol with the C main signature.
        #[unsafe(export_name = "main")]
        pub extern "C" fn orbis_main(
            _: i32,
            _: *mut *mut core::ffi::c_char,
            _: *mut *mut core::ffi::c_char,
        ) -> i32 {
            $run()
        }
    };
}
