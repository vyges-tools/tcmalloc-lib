// SPDX-License-Identifier: Apache-2.0
//! TCMalloc (github.com/google/tcmalloc), at the version the reference tool links, as the allocator
//! of a whole Linux binary: Rust's and that of any C or C++ code linked into it.
//!
//! A binary names the crate once and needs no `#[global_allocator]`: Rust's default allocator calls
//! `malloc`, and `malloc` is TCMalloc's.
//!
//! ```ignore
//! extern crate vyges_tcmalloc_lib; // only in a binary, never in a library
//! ```
//!
//! On any other system the crate is empty and the system allocator stays, as in the reference.

#[cfg(target_os = "linux")]
extern "C" {
    fn MallocExtension_Internal_GetNumericProperty(name: *const u8, len: usize, value: *mut usize) -> bool;
}

/// One of TCMalloc's own numbers, such as `generic.current_allocated_bytes` or
/// `generic.heap_size`. `None` for a name it does not know, and always off Linux.
pub fn numeric_property(name: &str) -> Option<usize> {
    #[cfg(target_os = "linux")]
    {
        let mut value = 0usize;
        // SAFETY: the name is passed with its length, the value is a valid place to write one.
        let known = unsafe { MallocExtension_Internal_GetNumericProperty(name.as_ptr(), name.len(), &mut value) };
        known.then_some(value)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = name;
        None
    }
}
