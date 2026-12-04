#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds TCMalloc with Bazel and makes the bundle a Linux program links:
#   <out>/lib/libvyges_tcmalloc.a   one relocatable object, only the allocation functions global
#
# 🔑 WHY ONE PRELINKED, HIDDEN OBJECT. TCMalloc is built on Abseil, and the program may carry
# Abseil already (OR-tools does, at the same version: every symbol of it would be defined twice), or
# another C++ runtime. So the archive is `ld -r`-linked WITH its own Abseil and C++ runtime into one
# object, and every symbol but `malloc` and its family, operator new and delete, and TCMalloc's C
# entry points is made local.
#
# 🔑 CROSS: `VYGES_BUNDLE_TARGET=aarch64-unknown-linux-gnu` on an x86_64 host builds for arm64 — the
# same pinned compiler and flags, prelinked with the `aarch64-linux-gnu-` binutils.
#
# Usage: [VYGES_BUNDLE_TARGET=<triple>] scripts/bundle.sh <out-dir>   (Linux x86_64/arm64)
set -euo pipefail

out=${1:?usage: scripts/bundle.sh <out-dir>}
here=$(cd "$(dirname "$0")/.." && pwd)
bazel=${VYGES_BAZEL:-$(command -v bazelisk || command -v bazel || true)}
[ -n "$bazel" ] || { echo "bundle.sh: no bazelisk/bazel on PATH (set VYGES_BAZEL)" >&2; exit 1; }
[ "$(uname -s)" = Linux ] || { echo "bundle.sh: Linux only (elsewhere the crate links nothing)" >&2; exit 1; }

host=$(uname -m)-unknown-linux-gnu
target=${VYGES_BUNDLE_TARGET:-$host}
plat=(); tool=
if [ "$target" != "$host" ]; then
  case "$target" in
    aarch64-unknown-linux-gnu) plat=(--platforms=@llvm//platforms:linux_aarch64); tool=aarch64-linux-gnu- ;;
    *) echo "bundle.sh: no cross build for $target from $host" >&2; exit 1 ;;
  esac
fi
for t in ld objcopy nm readelf ar; do
  command -v "$tool$t" >/dev/null || { echo "bundle.sh: no $tool$t on PATH" >&2; exit 1; }
done

cd "$here"
llvm=@@llvm++llvm+llvm-project
runtimes=("$llvm//libcxx:libcxx.static" "$llvm//libcxxabi:libcxxabi.static" "$llvm//libunwind:libunwind.static")
# --remote_download_outputs=all: the builtins archive below is read from the output tree, but it is not a
# top-level output. With a warm disk cache Bazel (build without the bytes) leaves it undownloaded, the
# find comes back empty and the bundle stops on "missing or empty archive" (box, 2026-11-21).
"$bazel" build --remote_download_outputs=all "${plat[@]}" //:vyges_tcmalloc "${runtimes[@]}"

# The TARGET configuration's archive. Once something is built for the exec (tool) configuration
# too, cquery lists that copy as well — a second line that is not what the program runs.
files() { "$bazel" cquery "${plat[@]}" --output=files "$1" 2>/dev/null | grep '\.a$' | grep -v -- '-exec'; }
archive=$(files //:vyges_tcmalloc)
cxx=$(files "${runtimes[0]}"); cxxabi=$(files "${runtimes[1]}"); unwind=$(files "${runtimes[2]}")
# The builtins sit beside the archive in its configuration's output tree. ⚠️ That tree is named after
# `--cpu`, not the platform, so a cross build writes the same `k8-opt` the host build does (Bazel
# rebuilds on the next host build): the archive's ELF machine is checked after the link below.
bin=${archive%/libvyges_tcmalloc.a}
builtins=$(find -L "$bin/external/llvm+/runtimes/resource_directory_default" \
             -name libclang_rt.builtins.a | head -1)
for f in "$archive" "$cxx" "$cxxabi" "$unwind" "$builtins"; do
  [ -s "$f" ] || { echo "bundle.sh: missing or empty archive: $f" >&2; exit 1; }
done

visible='^(malloc|free|calloc|realloc|reallocarray|memalign|posix_memalign|aligned_alloc|valloc|pvalloc|cfree|malloc_usable_size|malloc_size|malloc_stats|malloc_trim|malloc_info|mallopt|mallinfo2?|free_sized|free_aligned_sized|sdallocx|nallocx|tc_[a-z_]+|_Zn[wa].*|_Zd[la].*|MallocExtension_.*)$'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# What stays visible: the C allocation functions, C++'s operator new and delete, and TCMalloc's own C
# entry points. Everything else (Abseil above all) becomes private.
"${tool}nm" -g --defined-only "$archive" 2>/dev/null | awk '{print $3}' | grep -E "$visible" | sort -u > "$work/keep.txt"
for f in malloc free calloc realloc posix_memalign _Znwm _ZdlPv MallocExtension_Internal_GetNumericProperty; do
  grep -qx "$f" "$work/keep.txt" || { echo "bundle.sh: $archive does not define $f" >&2; exit 1; }
done

"${tool}ld" -r -o "$work/whole.o" --whole-archive "$archive" --no-whole-archive \
   --start-group "$cxx" "$cxxabi" "$unwind" "$builtins" --end-group
"${tool}objcopy" --keep-global-symbols="$work/keep.txt" "$work/whole.o" "$work/local.o"
# ⛔ **Local symbols are not enough: COMDAT GROUPS are merged by their SIGNATURE NAME**, which
# localising a symbol does not change. An inline or template instance the program also has (a
# boost exception vtable, built against the other C++ runtime) shared one group signature with the
# program's copy; the linker kept the first group it saw and DISCARDED the other — leaving the
# program's references to a symbol in a dropped section (lld: "relocation R_X86_64_PC32 cannot be
# used against symbol 'vtable for boost::exception'"), or, linked the other way round, binding the
# program to this runtime's copy. Dropping the group sections makes every member an ordinary
# section of this object: private, like everything else in it.
"${tool}objcopy" --remove-section=.group "$work/local.o" "$work/vyges_tcmalloc.o"

machine=$("${tool}readelf" -h "$work/whole.o" | awk -F: '/Machine:/ {gsub(/^ +/, "", $2); print $2}')
case "$target:$machine" in
  x86_64-*:"Advanced Micro Devices X86-64"|aarch64-*:AArch64) ;;
  *) echo "bundle.sh: built for '$machine', not $target" >&2; exit 1 ;;
esac

# Nothing but the allocation functions may stay global and defined, and no group may remain to merge.
extra=$("${tool}nm" -g --defined-only "$work/vyges_tcmalloc.o" | awk '{print $3}' | grep -vxFf "$work/keep.txt" || true)
[ -z "$extra" ] || { echo "bundle.sh: symbols left global: $extra" >&2; exit 1; }
groups=$("${tool}readelf" -g --wide "$work/vyges_tcmalloc.o" | grep -c 'COMDAT group' || true)
[ "$groups" = 0 ] || { echo "bundle.sh: $groups COMDAT group(s) left" >&2; exit 1; }

mkdir -p "$out/lib"
rm -f "$out/lib/libvyges_tcmalloc.a"
"${tool}ar" rcsD "$out/lib/libvyges_tcmalloc.a" "$work/vyges_tcmalloc.o"
cp tcmalloc-pin.yaml LICENSE NOTICE "$out/"
echo "bundle.sh: $out/lib/libvyges_tcmalloc.a for $target ($(wc -l < "$work/keep.txt") visible functions)"
