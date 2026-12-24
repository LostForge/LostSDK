//! PS4 main output, following ps4-homebrew-dev/pacbrew SDL2 patches 0001 and
//! 0002 at 254eb455399402e2d1a4c8888c8c678a4dc8d956.
extern crate alloc;

use crate::mutex::{Mutex, MutexGuard};
use alloc::vec::Vec;
use core::ffi::{CStr, c_void};

type Init = unsafe extern "C" fn() -> i32;
type Open = unsafe extern "C" fn(i32, u32, i32, u32, u32, u32) -> i32;
type Output = unsafe extern "C" fn(i32, *const c_void) -> i32;
type Close = unsafe extern "C" fn(i32) -> i32;

#[derive(Clone, Copy)]
struct Api {
    init: Init,
    open: Open,
    output: Output,
    close: Close,
}

/// Failures retain the original signed platform code where available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioError {
    Busy,
    Load(i32),
    ModuleUnavailable,
    MissingExport(&'static CStr),
    Init(i32),
    Allocation,
    Open(i32),
    Output(i32),
    Drain(i32),
    Close(i32),
    Closed,
}

#[cfg(all(orbis, shadps4))]
fn load() -> Result<Api, AudioError> {
    // shadPS4 registers these exports directly in its AudioOut implementation.
    unsafe extern "C" {
        fn sceAudioOutInit() -> i32;
        fn sceAudioOutOpen(
            user: i32,
            port: u32,
            index: i32,
            frames: u32,
            hz: u32,
            format: u32,
        ) -> i32;
        fn sceAudioOutOutput(handle: i32, frames: *const c_void) -> i32;
        fn sceAudioOutClose(handle: i32) -> i32;
    }
    Ok(Api {
        init: sceAudioOutInit,
        open: sceAudioOutOpen,
        output: sceAudioOutOutput,
        close: sceAudioOutClose,
    })
}

#[cfg(all(orbis, not(shadps4)))]
fn load() -> Result<Api, AudioError> {
    use core::ffi::c_char;
    unsafe extern "C" {
        fn sceSysmoduleLoadModuleInternal(id: u32) -> i32;
        fn dlopen(name: *const c_char, flags: i32) -> *mut c_void;
        fn dlsym(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    // SAFETY: This fixed module ID is the SDK CRT's libSceAudioOut entry.
    let status = unsafe { sceSysmoduleLoadModuleInternal(0x8000_0001) };
    if status < 0 {
        return Err(AudioError::Load(status));
    }
    // SAFETY: The SDK accepts this static filename and RTLD_NOW | RTLD_LOCAL.
    // There is no audio termination API. Keep the module loaded for the process.
    let module = unsafe { dlopen(c"libSceAudioOut.sprx".as_ptr(), 2) };
    if module.is_null() {
        return Err(AudioError::ModuleUnavailable);
    }
    macro_rules! resolve {
        ($name:literal, $ty:ty) => {{
            // SAFETY: The module is live and the symbol name is NUL-terminated.
            let p = unsafe { dlsym(module, $name.as_ptr()) };
            if p.is_null() {
                return Err(AudioError::MissingExport($name));
            }
            // SAFETY: Each fixed name below is paired with its documented C
            // signature. The module outlives every use of the function pointer.
            unsafe { core::mem::transmute::<*mut c_void, $ty>(p) }
        }};
    }
    Ok(Api {
        init: resolve!(c"sceAudioOutInit", Init),
        open: resolve!(c"sceAudioOutOpen", Open),
        output: resolve!(c"sceAudioOutOutput", Output),
        close: resolve!(c"sceAudioOutClose", Close),
    })
}

type State = Option<Result<Api, AudioError>>;

/// Exclusive main port. Output blocks for pacing. Reuse one port throughout
/// playback and call [`Self::close`] to observe drain and close errors.
pub struct AudioOut {
    state: MutexGuard<'static, State>,
    api: Api,
    handle: Option<i32>,
    buffers: [Vec<[i16; 2]>; 2],
    next: usize,
}

impl AudioOut {
    /// Open the system user's main port at 48 kHz in signed 16-bit stereo.
    #[cfg(orbis)]
    pub fn open() -> Result<Self, AudioError> {
        static MODULE: Mutex<State> = Mutex::new(None);
        Self::start(&MODULE, load)
    }

    fn start(
        module: &'static Mutex<State>,
        load: impl FnOnce() -> Result<Api, AudioError>,
    ) -> Result<Self, AudioError> {
        let mut state = module.try_lock().ok_or(AudioError::Busy)?;
        let api = (*state.get_or_insert_with(|| {
            let api = load()?;
            // SAFETY: The process-wide lock serializes initialization.
            let status = unsafe { (api.init)() };
            if status < 0 && status as u32 != 0x8026_000e {
                return Err(AudioError::Init(status));
            }
            Ok(api)
        }))?;
        let mut buffers = [Vec::new(), Vec::new()];
        for buf in &mut buffers {
            buf.try_reserve_exact(256)
                .map_err(|_| AudioError::Allocation)?;
            buf.resize(256, [0; 2]);
        }
        // SAFETY: System user, main port, index zero, supported frame count,
        // sample rate and S16 stereo. Allocation precedes port acquisition.
        let handle = unsafe { (api.open)(0xff, 0, 0, 256, 48_000, 1) };
        if handle < 0 {
            return Err(AudioError::Open(handle));
        }
        Ok(Self {
            state,
            api,
            handle: Some(handle),
            buffers,
            next: 0,
        })
    }

    /// Submit exactly 256 interleaved left/right frames. An output error
    /// shuts down the port before returning the original error.
    pub fn write(&mut self, frames: &[[i16; 2]; 256]) -> Result<(), AudioError> {
        let handle = self.handle.ok_or(AudioError::Closed)?;
        let buf = &mut self.buffers[self.next];
        buf.copy_from_slice(frames);
        // SAFETY: These two fixed allocations alternate. Blocking submission
        // accepts this block before the previous block can be reused.
        let status = unsafe { (self.api.output)(handle, buf.as_ptr().cast()) };
        if status < 0 {
            let _ = self.finish();
            return Err(AudioError::Output(status));
        }
        self.next ^= 1;
        Ok(())
    }

    /// Wait for queued audio and close the port exactly once.
    pub fn close(mut self) -> Result<(), AudioError> {
        self.finish()
    }

    fn finish(&mut self) -> Result<(), AudioError> {
        let Some(handle) = self.handle.take() else {
            return Ok(());
        };
        // SAFETY: NULL drains a live port while both sample blocks are valid.
        let drain = unsafe { (self.api.output)(handle, core::ptr::null()) };
        // SAFETY: Taking the unique owned handle prevents duplicate close.
        let close = unsafe { (self.api.close)(handle) };
        if close < 0 {
            let err = AudioError::Close(close);
            *self.state = Some(Err(err));
            if drain < 0 {
                // Neither operation confirmed release. Preserve potentially
                // retained storage and reject further opens in this process.
                core::mem::forget(core::mem::take(&mut self.buffers));
            }
            return Err(err);
        }
        if drain < 0 {
            Err(AudioError::Drain(drain))
        } else {
            Ok(())
        }
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    static CALLS: Mutex<Vec<(i32, usize)>> = Mutex::new(Vec::new());
    static INITS: AtomicUsize = AtomicUsize::new(0);

    extern "C" fn init() -> i32 {
        INITS.fetch_add(1, Relaxed);
        0x8026_000e_u32 as i32
    }
    extern "C" fn open(user: i32, port: u32, index: i32, n: u32, hz: u32, fmt: u32) -> i32 {
        if (user, port, index, n, hz, fmt) == (255, 0, 0, 256, 48_000, 1) {
            9
        } else {
            -1
        }
    }
    extern "C" fn output(handle: i32, ptr: *const c_void) -> i32 {
        CALLS.try_lock().unwrap().push((handle, ptr as usize));
        0
    }
    extern "C" fn close(handle: i32) -> i32 {
        CALLS.try_lock().unwrap().push((handle, 1));
        0
    }
    const MOCK: Api = Api {
        init,
        open,
        output,
        close,
    };

    #[test]
    fn exclusive_port_alternates_owned_blocks_and_drains_once() {
        static STATE: Mutex<State> = Mutex::new(None);
        let samples = [[1, -1]; 256];
        let mut port = AudioOut::start(&STATE, || Ok(MOCK)).unwrap();
        assert!(matches!(
            AudioOut::start(&STATE, || Ok(MOCK)),
            Err(AudioError::Busy)
        ));
        for _ in 0..3 {
            port.write(&samples).unwrap();
        }
        assert_eq!(port.buffers[0], samples);
        assert_eq!(port.buffers[1], samples);
        port.close().unwrap();
        drop(AudioOut::start(&STATE, || panic!()).unwrap());
        assert_eq!(INITS.load(Relaxed), 1);
        let calls = CALLS.try_lock().unwrap();
        assert_ne!(calls[0].1, samples.as_ptr() as usize);
        assert_ne!(calls[0], calls[1]);
        assert_eq!(calls[0], calls[2]);
        assert_eq!(&calls[3..], &[(9, 0), (9, 1), (9, 0), (9, 1)]);
    }

    #[test]
    fn errors_close_the_port_and_prevent_unsafe_reuse() {
        static STATE: Mutex<State> = Mutex::new(None);
        extern "C" fn init() -> i32 {
            0
        }
        extern "C" fn fail(_: i32, _: *const c_void) -> i32 {
            -2
        }
        extern "C" fn fail_close(_: i32) -> i32 {
            -3
        }
        let api = Api {
            init,
            output: fail,
            close: fail_close,
            ..MOCK
        };
        let mut port = AudioOut::start(&STATE, || Ok(api)).unwrap();
        assert_eq!(port.write(&[[0; 2]; 256]), Err(AudioError::Output(-2)));
        assert_eq!(port.write(&[[0; 2]; 256]), Err(AudioError::Closed));
        drop(port);
        assert!(matches!(
            AudioOut::start(&STATE, || panic!()),
            Err(AudioError::Close(-3))
        ));
    }
}
