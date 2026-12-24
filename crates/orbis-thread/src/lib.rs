//! Nonblocking synchronization without a scheduler dependency.
//!
//! A mutex can protect a `Send` value such as `Cell`, but its guard cannot
//! be shared between threads unless the value is also `Sync`.
//! ```compile_fail
//! use core::cell::Cell;
//! use orbis_thread::MutexGuard;
//! fn requires_sync<T: Sync>() {}
//! requires_sync::<MutexGuard<'static, Cell<u32>>>();
//! ```
#![cfg_attr(orbis, no_std)]
#![forbid(unsafe_code)]

pub use orbis_sys::mutex::{Mutex, MutexGuard};

/// Sleep in chunks below one second. Native interruptions return errno.
pub fn sleep_us(mut micros: u32) -> Result<(), i32> {
    while micros > 0 {
        let chunk = micros.min(999_999);
        #[cfg(orbis)]
        orbis_sys::usleep(chunk)?;
        #[cfg(not(orbis))]
        std::thread::sleep(core::time::Duration::from_micros(chunk.into()));
        micros -= chunk;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;
    use std::thread;

    #[test]
    fn exclusive_and_guarded_access() {
        let mut lock = Mutex::new(2);
        *lock.get_mut() += 1;
        {
            let mut guard = lock.try_lock().unwrap();
            assert!(lock.try_lock().is_none());
            *guard *= 2;
        }
        assert_eq!(*lock.try_lock().unwrap(), 6);
        assert_eq!(lock.into_inner(), 6);
    }

    #[test]
    fn another_thread_can_only_acquire_after_release() {
        let lock = Mutex::new(Cell::new(0));
        thread::scope(|scope| {
            let guard = lock.try_lock().unwrap();
            guard.set(41);
            scope
                .spawn(|| assert!(lock.try_lock().is_none()))
                .join()
                .unwrap();
            drop(guard);
            scope
                .spawn(|| {
                    let guard = lock.try_lock().unwrap();
                    guard.set(guard.get() + 1);
                })
                .join()
                .unwrap();
        });
        assert_eq!(lock.into_inner().get(), 42);
    }

    #[cfg(panic = "unwind")]
    #[test]
    fn unwinding_releases_without_poisoning() {
        use std::panic::{AssertUnwindSafe, catch_unwind};
        let lock = Mutex::new(0);
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut guard = lock.try_lock().unwrap();
            *guard = 1;
            panic!("release the guard");
        }));
        assert!(result.is_err());
        assert_eq!(*lock.try_lock().unwrap(), 1);
    }
}
