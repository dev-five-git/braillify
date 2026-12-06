#!/usr/bin/env bash
# Remove the LLVM bitcode sections that Rust leaves in a static library.
#
# The prebuilt `compiler_builtins` objects in Rust's std ship with embedded bitcode
# (`.llvmbc`/`.llvmcmd` on ELF and COFF, `__LLVM,__bitcode`/`__LLVM,__cmdline` on
# Mach-O), and LTO does not rewrite them. Since Go 1.27, cgo refuses to link an
# archive that carries those sections ("disallowed LTO section"). The machine code is
# untouched; only the unused bitcode copies are dropped.
#
# Needs the `llvm-tools` rustup component for `rust-objcopy`.
#
# usage: scripts/strip-llvm-bitcode.sh <archive.a>...
set -euo pipefail

host=$(rustc -vV | sed -n 's/^host: //p')
objcopy="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-objcopy"
[[ -x $objcopy || -x $objcopy.exe ]] || {
  echo "rust-objcopy not found; run: rustup component add llvm-tools" >&2
  exit 1
}

for archive in "$@"; do
  "$objcopy" \
    --remove-section=.llvmbc \
    --remove-section=.llvmcmd \
    --remove-section=__LLVM,__bitcode \
    --remove-section=__LLVM,__cmdline \
    "$archive"
done
