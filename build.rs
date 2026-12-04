// SPDX-License-Identifier: Apache-2.0
//! Links `libvyges_tcmalloc.a` on Linux: TCMalloc + Abseil + its own C++ runtime, prelinked into one
//! object with only the allocation functions global (see `scripts/bundle.sh` for why). On any other
//! system the crate is empty and the binary keeps the system allocator, as the reference does.
//!
//! Two ways to get it, as for the sibling `-lib` crates:
//! - **Prebuilt:** `VYGES_TCMALLOC_PREBUILT_DIR=<dir>` holding `lib/libvyges_tcmalloc.a` (the bundle
//!   `scripts/fetch-bundle.sh` downloads). No Bazel, no compile.
//! - **From source (default):** `scripts/bundle.sh` into `OUT_DIR` — Bazel with the versions pinned
//!   in `MODULE.bazel`. `VYGES_BAZEL` names the launcher if it is not `bazelisk`/`bazel` on PATH.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=VYGES_TCMALLOC_PREBUILT_DIR");
    println!("cargo:rerun-if-env-changed=VYGES_BAZEL");
    for p in ["MODULE.bazel", "BUILD.bazel", ".bazelrc", ".bazelversion", "build-config", "scripts/bundle.sh"] {
        println!("cargo:rerun-if-changed={p}");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let lib = match env::var_os("VYGES_TCMALLOC_PREBUILT_DIR") {
        Some(dir) => PathBuf::from(dir).join("lib"),
        None => bundle(),
    };
    if !lib.join("libvyges_tcmalloc.a").exists() {
        panic!("{} has no libvyges_tcmalloc.a", lib.display());
    }
    println!("cargo:rustc-link-search=native={}", lib.display());
    // The whole archive: nothing asks for it by name, and `malloc` would otherwise be the C
    // library's whenever that comes first on the link line.
    println!("cargo:rustc-link-lib=static:+whole-archive,-bundle=vyges_tcmalloc");
    for l in ["pthread", "m", "dl"] {
        println!("cargo:rustc-link-lib={l}");
    }
}

fn bundle() -> PathBuf {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("bundle");
    let status = Command::new("bash")
        .arg(here.join("scripts/bundle.sh"))
        .arg(&out)
        .current_dir(&here)
        .status()
        .unwrap_or_else(|e| panic!("running scripts/bundle.sh: {e}"));
    if !status.success() {
        panic!("scripts/bundle.sh failed ({status}); or set VYGES_TCMALLOC_PREBUILT_DIR to a prebuilt bundle");
    }
    out.join("lib")
}
