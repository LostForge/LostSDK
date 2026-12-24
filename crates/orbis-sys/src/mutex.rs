//! Nonblocking mutual exclusion using an atomic flag.

use core::{
    cell::UnsafeCell,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    sync::atomic::{AtomicBool, Ordering},
};

/// A nonblocking mutex with no poisoning, waiting or fairness guarantee.
/// Forgetting a guard leaves the mutex locked.
#[derive(Default)]
pub struct Mutex<T> {
    held: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: Only the owner of the flag may access the cell through a shared
// mutex. Acquire/release ordering transfers exclusive access between threads,
// so the protected value must be safe to send but need not be Sync.
unsafe impl<T: Send> Sync for Mutex<T> {}

impl<T> Mutex<T> {
    /// Create an unlocked mutex.
    pub const fn new(value: T) -> Self {
        Self {
            held: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Make one attempt. Returns `None` on contention, including recursive locking.
    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        self.held
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()?;
        Some(MutexGuard {
            lock: self,
            exclusive: PhantomData,
        })
    }

    /// Exclusive access to the mutex already guarantees exclusive access to its data.
    pub fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    /// Consume the mutex and extract its data.
    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }
}

/// Exclusive access until drop, including during unwinding.
#[must_use = "dropping the guard immediately releases the mutex"]
pub struct MutexGuard<'a, T> {
    lock: &'a Mutex<T>,
    // A shared guard can expose &T, so it must also require T: Sync to be Sync.
    exclusive: PhantomData<&'a mut T>,
}

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: This is the only guard. The borrow cannot outlive the guard
        // or overlap a mutable borrow of it.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: The mutex excludes other guards and &mut self excludes all
        // other borrows through this guard for the returned lifetime.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for MutexGuard<'_, T> {
    fn drop(&mut self) {
        self.lock.held.store(false, Ordering::Release);
    }
}
