//! Native global allocator and fallible, initialized buffers.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;
use alloc::{collections::TryReserveError, vec::Vec};

#[cfg(orbis)]
#[global_allocator]
static HEAP: orbis_sys::allocator::System = orbis_sys::allocator::System;

/// Allocate exactly `len` zeroed bytes, reporting capacity or allocation failure.
pub fn try_zeroed(len: usize) -> Result<Vec<u8>, TryReserveError> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len)?;
    bytes.resize(len, 0);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_empty_large_and_overflow() {
        assert!(try_zeroed(0).unwrap().is_empty());
        assert_eq!(try_zeroed(16385).unwrap(), [0; 16385]);
        assert!(try_zeroed(usize::MAX).is_err());
    }
}
