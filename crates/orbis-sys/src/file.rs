//! Owned descriptors using the SDK's fcntl.h and unistd.h.
use crate::{errno, raw};
use core::ffi::CStr;

const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0x200;
const O_TRUNC: i32 = 0x400;
const O_EXCL: i32 = 0x800;
pub const EINTR: i32 = 4;

// The SDK promotes mode_t for variadic open. shadPS4 binds a fixed u16.
#[cfg(not(shadps4))]
type OpenMode = i32;
#[cfg(shadps4)]
type OpenMode = u16;

pub struct File(i32);

pub fn remove_file(path: &CStr) -> Result<(), i32> {
    // SAFETY: path is a terminated C string valid throughout the call.
    if unsafe { raw::unlink(path.as_ptr()) } == 0 {
        Ok(())
    } else {
        Err(errno())
    }
}

impl File {
    pub fn open(path: &CStr) -> Result<Self, i32> {
        // SAFETY: The path is terminated. Both the variadic SDK and the
        // fixed-arity emulator ignore the mode when O_CREAT is clear.
        Self::owned(unsafe { raw::open(path.as_ptr(), O_RDONLY, 0 as OpenMode) })
    }

    pub fn create(path: &CStr) -> Result<Self, i32> {
        Self::open_write(path, O_TRUNC)
    }

    pub fn create_new(path: &CStr) -> Result<Self, i32> {
        Self::open_write(path, O_EXCL)
    }

    fn open_write(path: &CStr, mode: i32) -> Result<Self, i32> {
        // SAFETY: O_CREAT is accompanied by the target's mode argument and
        // the C string lives throughout the call.
        Self::owned(unsafe {
            raw::open(path.as_ptr(), O_WRONLY | O_CREAT | mode, 0o600 as OpenMode)
        })
    }

    fn owned(fd: i32) -> Result<Self, i32> {
        if fd < 0 { Err(errno()) } else { Ok(Self(fd)) }
    }

    pub fn read(&mut self, dst: &mut [u8]) -> Result<usize, i32> {
        // SAFETY: The descriptor is live and the buffer is exclusively borrowed.
        let n = unsafe { raw::read(self.0, dst.as_mut_ptr().cast(), dst.len()) };
        if n < 0 { Err(errno()) } else { Ok(n as usize) }
    }

    pub fn write(&mut self, src: &[u8]) -> Result<usize, i32> {
        // SAFETY: The descriptor is live and src is readable until return.
        let n = unsafe { raw::write(self.0, src.as_ptr().cast(), src.len()) };
        if n < 0 { Err(errno()) } else { Ok(n as usize) }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: No other owner can close this descriptor.
        unsafe { raw::close(self.0) };
    }
}
