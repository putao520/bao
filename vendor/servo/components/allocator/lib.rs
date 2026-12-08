/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Allocator introspection for memory profiling.
//!
//! BAO PATCH (2026-12-08, user ruling R12 — pure-Rust program W1): the custom
//! allocator feature set (`install-global-allocator` / `use-jemalloc` /
//! `allocation-tracking`) is deleted wholesale. The process allocator is
//! System unconditionally; no `#[global_allocator]` is installed by this
//! crate, and the jemalloc introspection platform is gone together with the
//! tikv-jemalloc-sys/tikv-jemallocator dependencies. Only the System
//! introspection platform remains (usable_size / libc_compat / heap_reports),
//! which is safe because Rust allocations now always flow through the system
//! allocator.

use std::os::raw::c_void;

pub struct HeapReport {
    pub path: &'static str,
    pub size: Option<usize>,
}

pub use crate::platform::*;

type EnclosingSizeFn = unsafe extern "C" fn(*const c_void) -> usize;

/// # Safety
/// No restrictions. The passed pointer is never dereferenced.
/// This function is only marked unsafe because the MallocSizeOfOps APIs
/// requires an unsafe function pointer.
#[expect(non_upper_case_globals)]
pub static enclosing_size: Option<EnclosingSizeFn> = None;

#[cfg(not(windows))]
mod platform {
    pub use std::alloc::System as Allocator;
    use std::os::raw::c_void;

    /// Get the size of a heap block.
    ///
    /// # Safety
    ///
    /// Passing a non-heap allocated pointer to this function results in undefined behavior.
    pub unsafe extern "C" fn usable_size(ptr: *const c_void) -> usize {
        #[cfg(target_vendor = "apple")]
        unsafe {
            libc::malloc_size(ptr)
        }

        #[cfg(not(target_vendor = "apple"))]
        unsafe {
            libc::malloc_usable_size(ptr as *mut _)
        }
    }

    /// Memory allocation APIs compatible with libc
    pub mod libc_compat {
        pub use libc::{free, malloc, realloc};
    }

    pub fn heap_reports() -> Vec<crate::HeapReport> {
        Vec::new()
    }
}

#[cfg(windows)]
mod platform {
    pub use std::alloc::System as Allocator;
    use std::os::raw::c_void;

    use windows_sys::Win32::Foundation::FALSE;
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapSize, HeapValidate};

    /// Get the size of a heap block.
    ///
    /// # Safety
    ///
    /// Passing a non-heap allocated pointer to this function results in undefined behavior.
    pub unsafe extern "C" fn usable_size(mut ptr: *const c_void) -> usize {
        unsafe {
            let heap = GetProcessHeap();

            if HeapValidate(heap, 0, ptr) == FALSE {
                ptr = *(ptr as *const *const c_void).offset(-1)
            }

            HeapSize(heap, 0, ptr) as usize
        }
    }

    pub fn heap_reports() -> Vec<crate::HeapReport> {
        Vec::new()
    }
}
