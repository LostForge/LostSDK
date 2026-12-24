//! Application startup and debug output.
#![cfg_attr(orbis, no_std)]
#![deny(unsafe_code)]

use core::ffi::CStr;

/// Write one message to channel zero, or stderr on the host.
pub fn debug(text: &CStr) -> Result<(), i32> {
    #[cfg(orbis)]
    {
        match orbis_sys::debug(text) {
            0 => Ok(()),
            status => Err(status),
        }
    }
    #[cfg(not(orbis))]
    {
        use std::io::Write;
        std::io::stderr()
            .lock()
            .write_all(text.to_bytes())
            .map_err(|e| e.raw_os_error().unwrap_or(-1))
    }
}

#[cfg(orbis)]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    let _ = debug(c"LostSDK panic\n");
    orbis_sys::abort()
}

#[cfg(orbis)]
pub use orbis_sys::native_main as entry;

/// Run the same application function in a host binary.
#[cfg(not(orbis))]
#[macro_export]
macro_rules! entry {
    ($run:path) => {
        fn main() -> std::process::ExitCode {
            let code: i32 = $run();
            std::process::ExitCode::from(code as u8)
        }
    };
}
