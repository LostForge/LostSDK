//! OpenOrbis Pad.h / _types/pad.h. Tested against the SDK import stubs.
use crate::mutex::{Mutex, MutexGuard};
use core::{ffi::c_void, ptr};

const ALREADY_INITIALIZED: i32 = 0x8096_0003u32 as i32;
static INITIALIZED: Mutex<bool> = Mutex::new(false);
const BATCH: usize = 16;

#[repr(C)]
#[derive(Default)]
pub struct Sample {
    pub buttons: u32,
    pub left: [u8; 2],
    pub right: [u8; 2],
    pub triggers: [u8; 2],
    pad: u16,
    motion: [u32; 10],
    touch: [u8; 24],
    connected: u8,
    padding: [u8; 3],
    pub timestamp: u64,
    extension: [u8; 32],
}

const _: () = {
    assert!(size_of::<Sample>() == 120 && align_of::<Sample>() == 8);
    assert!(core::mem::offset_of!(Sample, connected) == 76);
    assert!(core::mem::offset_of!(Sample, timestamp) == 80);
};

#[cfg(orbis)]
mod ffi {
    use super::*;
    unsafe extern "C" {
        pub fn sceUserServiceInitialize(param: *mut c_void) -> i32;
        pub fn sceUserServiceGetInitialUser(user: &mut i32) -> i32;
        pub fn scePadInit() -> i32;
        pub fn scePadOpen(user: i32, kind: i32, index: i32, param: *mut c_void) -> i32;
        pub fn scePadReadState(handle: i32, state: &mut Sample) -> i32;
        pub fn scePadRead(handle: i32, data: &mut [Sample; BATCH], count: i32) -> i32;
        pub fn scePadClose(handle: i32) -> i32;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Busy,
    UserService(i32),
    Init(i32),
    User(i32),
    Open(i32),
    Read(i32),
    InvalidCount(i32),
    Close(i32),
}

/// One process-wide standard port. PadInit has no matching public termination API.
pub struct Pad {
    handle: Option<i32>,
    _port: MutexGuard<'static, bool>,
}

impl Pad {
    pub fn open() -> Result<Self, Error> {
        let mut initialized = INITIALIZED.try_lock().ok_or(Error::Busy)?;
        if !*initialized {
            // SAFETY: NULL selects default parameters. Both services are process-wide.
            match unsafe { ffi::sceUserServiceInitialize(ptr::null_mut()) } {
                0 | ALREADY_INITIALIZED => (),
                code => return Err(Error::UserService(code)),
            }
            // SAFETY: The guard serializes initialization and the service is ready.
            let code = unsafe { ffi::scePadInit() };
            if code != 0 {
                return Err(Error::Init(code));
            }
            *initialized = true;
        }
        let mut user = -1;
        // SAFETY: The output cell is writable and live through this call.
        let code = unsafe { ffi::sceUserServiceGetInitialUser(&mut user) };
        if code != 0 {
            return Err(Error::User(code));
        }
        // SAFETY: Standard port zero takes no extended configuration.
        let handle = unsafe { ffi::scePadOpen(user, 0, 0, ptr::null_mut()) };
        if handle < 0 {
            return Err(Error::Open(handle));
        }
        Ok(Self {
            handle: Some(handle),
            _port: initialized,
        })
    }

    pub fn read(&mut self) -> Result<Option<Sample>, Error> {
        let mut sample = Sample::default();
        // SAFETY: The port is open. Sample has the checked OrbisPadData layout
        // and accepts every possible bit pattern in its output fields.
        let code = unsafe { ffi::scePadReadState(self.handle.unwrap(), &mut sample) };
        if code != 0 {
            return Err(Error::Read(code));
        }
        Ok((sample.connected != 0).then_some(sample))
    }

    pub fn read_batch(&mut self) -> Result<impl Iterator<Item = Option<Sample>> + use<>, Error> {
        let mut data = core::array::from_fn(|_| Sample::default());
        // SAFETY: The open port receives a contiguous array of exactly count
        // writable OrbisPadData records. No pointer survives this call.
        let count = unsafe { ffi::scePadRead(self.handle.unwrap(), &mut data, BATCH as i32) };
        let used = match count {
            n if n < 0 => return Err(Error::Read(n)),
            0 => {
                data[0] = self.read()?.unwrap_or_default();
                1
            }
            n if n as usize <= BATCH => n as usize,
            n => return Err(Error::InvalidCount(n)),
        };
        Ok(data
            .into_iter()
            .take(used)
            .map(|s| (s.connected != 0).then_some(s)))
    }

    pub fn close(mut self) -> Result<(), Error> {
        self.finish()
    }

    fn finish(&mut self) -> Result<(), Error> {
        if let Some(handle) = self.handle.take() {
            // SAFETY: This owner consumes the live handle once.
            let code = unsafe { ffi::scePadClose(handle) };
            if code != 0 {
                return Err(Error::Close(code));
            }
        }
        Ok(())
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

#[cfg(all(test, not(orbis)))]
#[allow(non_snake_case)]
mod ffi {
    use super::*;
    use core::sync::atomic::{AtomicI32, Ordering::Relaxed};
    static INIT: AtomicI32 = AtomicI32::new(0);
    static OPEN: AtomicI32 = AtomicI32::new(-3);
    static READ: AtomicI32 = AtomicI32::new(0);
    static BATCH_READ: AtomicI32 = AtomicI32::new(0);
    static CLOSED: AtomicI32 = AtomicI32::new(0);

    pub(super) unsafe fn sceUserServiceInitialize(p: *mut c_void) -> i32 {
        assert!(p.is_null());
        ALREADY_INITIALIZED
    }
    pub(super) unsafe fn sceUserServiceGetInitialUser(out: &mut i32) -> i32 {
        *out = 17;
        0
    }
    pub(super) unsafe fn scePadInit() -> i32 {
        INIT.fetch_add(1, Relaxed)
    }
    pub(super) unsafe fn scePadOpen(user: i32, kind: i32, index: i32, p: *mut c_void) -> i32 {
        assert_eq!((user, kind, index, p), (17, 0, 0, ptr::null_mut()));
        OPEN.swap(42, Relaxed)
    }
    pub(super) unsafe fn scePadRead(handle: i32, data: &mut [Sample; BATCH], count: i32) -> i32 {
        assert_eq!((handle, count), (42, BATCH as i32));
        match BATCH_READ.fetch_add(1, Relaxed) {
            0 => {
                data[0].connected = 1;
                data[0].buttons = 0x4000;
                data[1].connected = 1;
                3
            }
            1 => -7,
            2 => count + 1,
            _ => 0,
        }
    }
    pub(super) unsafe fn scePadReadState(handle: i32, data: &mut Sample) -> i32 {
        assert_eq!(handle, 42);
        data.connected = 1;
        data.buttons = 0x4000;
        data.left = [10, 12];
        data.timestamp = 73;
        match READ.fetch_add(1, Relaxed) {
            0 => {
                data.connected = 0;
                0
            }
            1 => 0,
            _ => -8,
        }
    }
    pub(super) unsafe fn scePadClose(handle: i32) -> i32 {
        assert_eq!(handle, 42);
        CLOSED.fetch_add(1, Relaxed)
    }

    #[test]
    fn failed_open_reconnect_read_error_and_close_once() {
        assert!(matches!(Pad::open(), Err(Error::Open(-3))));
        let mut pad = Pad::open().unwrap();
        assert!(matches!(Pad::open(), Err(Error::Busy)));
        let mut batch = pad.read_batch().unwrap();
        assert_eq!(batch.next().unwrap().unwrap().buttons, 0x4000);
        assert_eq!(batch.next().unwrap().unwrap().buttons, 0);
        assert!(batch.next().unwrap().is_none());
        assert!(batch.next().is_none());
        assert!(matches!(pad.read_batch(), Err(Error::Read(-7))));
        assert!(matches!(pad.read_batch(), Err(Error::InvalidCount(17))));
        assert!(pad.read_batch().unwrap().next().unwrap().is_none());
        let data = pad.read().unwrap().unwrap();
        assert_eq!(
            (data.buttons, data.left, data.timestamp),
            (0x4000, [10, 12], 73)
        );
        assert!(matches!(pad.read(), Err(Error::Read(-8))));
        drop(pad);
        assert_eq!(Pad::open().unwrap().close(), Err(Error::Close(1)));
        assert_eq!(CLOSED.load(Relaxed), 2);
        assert_eq!(INIT.load(Relaxed), 1);
    }
}
