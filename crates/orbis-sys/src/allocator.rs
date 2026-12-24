//! Aligned allocations backed by the SDK's libc.
use crate::raw;
use core::{
    alloc::{GlobalAlloc, Layout},
    ptr,
};

pub struct System;

// SAFETY: Each successful allocation belongs to the caller. posix_memalign
// handles concurrent requests, honors power-of-two alignment, and pairs with free.
unsafe impl GlobalAlloc for System {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut p = ptr::null_mut();
        let alignment = layout.align().max(size_of::<*mut u8>());
        // SAFETY: p is writable, the alignment is a power-of-two multiple of
        // pointer size, and GlobalAlloc callers supply a nonempty layout.
        if unsafe { raw::posix_memalign(&mut p, alignment, layout.size()) } == 0 {
            p.cast()
        } else {
            ptr::null_mut()
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
        // SAFETY: The caller returns a live pointer from this allocator once.
        unsafe { raw::free(ptr.cast()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn honors_overalignment_and_zeroing() {
        for align in [1, 8, 64, 16384] {
            let layout = Layout::from_size_align(257, align).unwrap();
            // SAFETY: The nonzero layout is valid. Only inspect initialized
            // bytes after a null check and release once using the same layout.
            unsafe {
                let p = System.alloc_zeroed(layout);
                assert!(!p.is_null());
                assert_eq!(p.align_offset(align), 0);
                assert!(core::slice::from_raw_parts(p, 257).iter().all(|b| *b == 0));
                System.dealloc(p, layout);
            }
        }
    }
}
