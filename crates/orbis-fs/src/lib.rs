//! Blocking file I/O. Native paths are passed directly to the SDK.
#![cfg_attr(orbis, no_std)]
#![forbid(unsafe_code)]

use core::ffi::CStr;
#[cfg(orbis)]
use orbis_sys::file::File as Backend;
#[cfg(not(orbis))]
use std::{
    fs::File as Backend,
    io::{Read, Write},
};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Error {
    InvalidPath,
    Interrupted,
    UnexpectedEof,
    WriteZero,
    Io(Option<i32>),
}

#[cfg(orbis)]
impl From<i32> for Error {
    fn from(code: i32) -> Self {
        if code == orbis_sys::file::EINTR {
            Self::Interrupted
        } else {
            Self::Io(Some(code))
        }
    }
}

#[cfg(not(orbis))]
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        if e.kind() == std::io::ErrorKind::Interrupted {
            Self::Interrupted
        } else {
            Self::Io(e.raw_os_error())
        }
    }
}

/// Owns a file until drop. Host paths must be UTF-8.
pub struct File(Backend);

pub fn remove_file(path: &CStr) -> Result<(), Error> {
    #[cfg(orbis)]
    orbis_sys::file::remove_file(path)?;
    #[cfg(not(orbis))]
    std::fs::remove_file(path.to_str().map_err(|_| Error::InvalidPath)?)?;
    Ok(())
}

impl File {
    pub fn open(path: &CStr) -> Result<Self, Error> {
        #[cfg(not(orbis))]
        let path = path.to_str().map_err(|_| Error::InvalidPath)?;
        Ok(Self(Backend::open(path)?))
    }

    /// Open for writing, creating or truncating the file.
    pub fn create(path: &CStr) -> Result<Self, Error> {
        #[cfg(not(orbis))]
        let path = path.to_str().map_err(|_| Error::InvalidPath)?;
        Ok(Self(Backend::create(path)?))
    }

    /// Atomically fail if the path already exists.
    pub fn create_new(path: &CStr) -> Result<Self, Error> {
        #[cfg(not(orbis))]
        let path = path.to_str().map_err(|_| Error::InvalidPath)?;
        Ok(Self(Backend::create_new(path)?))
    }

    /// A short read is allowed. Zero indicates EOF for a nonempty destination.
    pub fn read(&mut self, dst: &mut [u8]) -> Result<usize, Error> {
        Ok(self.0.read(dst)?)
    }

    pub fn read_exact(&mut self, dst: &mut [u8]) -> Result<(), Error> {
        transfer(dst.len(), Error::UnexpectedEof, |offset| {
            self.read(&mut dst[offset..])
        })
    }

    pub fn write(&mut self, src: &[u8]) -> Result<usize, Error> {
        Ok(self.0.write(src)?)
    }

    pub fn write_all(&mut self, src: &[u8]) -> Result<(), Error> {
        transfer(src.len(), Error::WriteZero, |offset| {
            self.write(&src[offset..])
        })
    }
}

impl core::fmt::Write for File {
    fn write_str(&mut self, src: &str) -> core::fmt::Result {
        self.write_all(src.as_bytes()).map_err(|_| core::fmt::Error)
    }
}

#[cfg(not(orbis))]
impl Read for File {
    fn read(&mut self, dst: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(dst)
    }
}

#[cfg(not(orbis))]
impl Write for File {
    fn write(&mut self, src: &[u8]) -> std::io::Result<usize> {
        self.0.write(src)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

fn transfer(
    len: usize,
    stalled: Error,
    mut op: impl FnMut(usize) -> Result<usize, Error>,
) -> Result<(), Error> {
    let mut offset = 0;
    while offset < len {
        match op(offset) {
            Ok(0) => return Err(stalled),
            Ok(n) => offset += n,
            Err(Error::Interrupted) => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_and_short_transfers() {
        let mut calls = [(0, Ok(2)), (2, Err(Error::Interrupted)), (2, Ok(1))].into_iter();
        transfer(3, Error::WriteZero, |offset| {
            let (expected, status) = calls.next().unwrap();
            assert_eq!(offset, expected);
            status
        })
        .unwrap();
        assert!(calls.next().is_none());
        assert_eq!(
            transfer(1, Error::WriteZero, |_| Ok(0)),
            Err(Error::WriteZero)
        );
        assert_eq!(transfer(0, Error::WriteZero, |_| panic!()), Ok(()));
    }
}
