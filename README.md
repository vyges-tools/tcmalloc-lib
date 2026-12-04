# vyges-tcmalloc-lib

Google's [TCMalloc](https://github.com/google/tcmalloc), built with **Bazel** at a pinned version into
one static archive (`libvyges_tcmalloc.a`), for a Rust binary to link as its allocator on Linux.

> Part of Vyges Loom. OpenROAD links this TCMalloc on Linux; our engines link the same version, so
> that run time and memory can be compared with it.

⚠️ Not gperftools, the separate project that Linux distributions package as `libtcmalloc`.

## Use

In a **binary** crate, never in a library:

```rust
extern crate vyges_tcmalloc_lib;
```

No `#[global_allocator]`: Rust's default allocator calls `malloc`, and in that binary `malloc`,
`free`, `operator new` and `operator delete` are TCMalloc's, for Rust, C and C++ alike.

Off Linux the crate is empty and the system allocator stays, as in OpenROAD.

`numeric_property("generic.current_allocated_bytes")` reads TCMalloc's own numbers.

## Pin

`MODULE.bazel` pins TCMalloc, Abseil and the hermetic LLVM compiler at OpenROAD's versions, and
`tcmalloc-pin.yaml` records them. TCMalloc has no releases. The pin moves when OpenROAD's does.

## One object, allocation functions only

`scripts/bundle.sh` prelinks TCMalloc, its Abseil and the toolchain's C++ runtime into ONE object in
which only the allocation functions are global. A program that holds Abseil already, or another C++
runtime, cannot collide with it.

## Getting the archive

`cargo build` on Linux takes the first of these:

1. `VYGES_TCMALLOC_PREBUILT_DIR=<dir>`, a bundle you already have (`scripts/fetch-bundle.sh <dir>`
   downloads one).
2. The bundle published for this checkout's build inputs (`scripts/bundle-id.sh`), downloaded and
   checked against its SHA-256. Set `VYGES_TCMALLOC_FROM_SOURCE=1` to skip it.
3. A build from source with `scripts/bundle.sh`, which needs `bazelisk` and binutils.

## License

Apache-2.0. See `NOTICE` for what the archive carries.
