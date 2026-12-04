// SPDX-License-Identifier: Apache-2.0
//! The allocator of this very process is TCMalloc: what Rust, C and C++ allocate shows in its own
//! count of live bytes.
#![cfg(target_os = "linux")]

use std::ffi::c_void;
use std::hint::black_box;
use std::sync::Mutex;
use vyges_tcmalloc_lib::numeric_property;

const MB: usize = 1 << 20;
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    #[link_name = "_Znwm"]
    fn operator_new(n: usize) -> *mut c_void;
    #[link_name = "_ZdlPv"]
    fn operator_delete(p: *mut c_void);
}

fn live() -> usize {
    numeric_property("generic.current_allocated_bytes").expect("TCMalloc answers")
}

/// `make` allocates 64 MB that TCMalloc counts, and `drop` gives them back. 1 MB of slack: the test
/// harness's own threads allocate and free a little meanwhile. `black_box`: an optimised build drops an
/// allocation nothing reads.
fn counted<T>(what: &str, make: impl FnOnce() -> T, drop: impl FnOnce(T)) {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let before = live();
    let held = black_box(make());
    let during = live();
    assert!(during >= before + 63 * MB, "{what}: {before} then {during}");
    drop(black_box(held));
    let after = live();
    assert!(after + 63 * MB <= during, "{what}: {during} then {after} once freed");
}

#[test]
fn rust_allocates_through_it() {
    counted("Vec", || vec![1u8; 64 * MB], drop);
    counted("many small boxes", || (0..(64 * MB / 64)).map(|i| Box::new([i as u64; 8])).collect::<Vec<_>>(), drop);
}

#[test]
fn c_and_cpp_allocate_through_it() {
    // SAFETY: each pointer is given back once, to the function that pairs with its own.
    unsafe {
        counted("malloc", || malloc(64 * MB), |p| free(p));
        counted("operator new", || operator_new(64 * MB), |p| operator_delete(p));
    }
}

#[test]
fn an_unknown_property_is_none() {
    assert_eq!(numeric_property("vyges.no_such_number"), None);
}

#[test]
fn threads_free_what_others_allocated() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u64>>();
    let makers: Vec<_> = (0..8u64)
        .map(|t| {
            let tx = tx.clone();
            std::thread::spawn(move || (0..20_000u64).for_each(|i| tx.send(vec![t ^ i; (i % 97 + 1) as usize]).unwrap()))
        })
        .collect();
    drop(tx);
    let n = std::thread::spawn(move || rx.iter().filter(|v| v.iter().all(|x| *x == v[0])).count()).join().unwrap();
    makers.into_iter().for_each(|m| m.join().unwrap());
    assert_eq!(n, 160_000);
}

#[test]
fn over_aligned_memory_is_aligned() {
    for shift in 3..=16 {
        let l = std::alloc::Layout::from_size_align(100, 1 << shift).unwrap();
        // SAFETY: a non-zero layout, freed with the same one.
        unsafe {
            let p = std::alloc::alloc(l);
            assert!(!p.is_null() && (p as usize).is_multiple_of(1 << shift), "align {}", 1 << shift);
            std::alloc::dealloc(p, l);
        }
    }
}
