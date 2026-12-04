// SPDX-License-Identifier: Apache-2.0
//! Links `libvyges_tcmalloc.a` on Linux: TCMalloc + Abseil + its own C++ runtime, prelinked into one
//! object with only the allocation functions global (see `scripts/bundle.sh` for why). On any other
//! system the crate is empty and the binary keeps the system allocator, as the reference does.
//!
//! Where it comes from, the first that applies:
//! 1. `VYGES_TCMALLOC_PREBUILT_DIR=<dir>` holding `lib/libvyges_tcmalloc.a`.
//! 2. The bundle published for this checkout's build inputs, downloaded and checked against its
//!    SHA-256 by `scripts/fetch-bundle.sh`. Most of our binaries link this crate by default, and
//!    building one of them must not need Bazel. `VYGES_TCMALLOC_FROM_SOURCE=1` skips this.
//! 3. `scripts/bundle.sh`: Bazel with the versions pinned in `MODULE.bazel`. `VYGES_BAZEL` names the
//!    launcher if it is not `bazelisk`/`bazel` on PATH.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=VYGES_TCMALLOC_PREBUILT_DIR");
    println!("cargo:rerun-if-env-changed=VYGES_TCMALLOC_FROM_SOURCE");
    println!("cargo:rerun-if-env-changed=VYGES_BAZEL");
    for p in ["MODULE.bazel", "BUILD.bazel", ".bazelrc", ".bazelversion", "build-config", "scripts"] {
        println!("cargo:rerun-if-changed={p}");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let lib = match env::var_os("VYGES_TCMALLOC_PREBUILT_DIR") {
        Some(dir) => PathBuf::from(dir).join("lib"),
        None if env::var_os("VYGES_TCMALLOC_FROM_SOURCE").is_none() && script("fetch-bundle.sh") => out(),
        None if script("bundle.sh") => out(),
        None => panic!("no published bundle could be fetched and scripts/bundle.sh failed (see above); or set VYGES_TCMALLOC_PREBUILT_DIR"),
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

fn out() -> PathBuf {
    PathBuf::from(env::var("OUT_DIR").unwrap()).join("bundle").join("lib")
}

/// `scripts/<name> OUT_DIR/bundle`: whether it succeeded and left the archive there.
fn script(name: &str) -> bool {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib = out();
    let status = Command::new("bash").arg(here.join("scripts").join(name)).arg(lib.parent().unwrap()).current_dir(&here).status();
    matches!(status, Ok(s) if s.success()) && lib.join("libvyges_tcmalloc.a").exists()
}
