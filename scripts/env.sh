#!/bin/bash
# env.sh — set up root-less build environment for Open31.
# Sources ~/.cargo/env and points pkg-config / linker at the local prefix.
# Usage: source scripts/env.sh

BUILD_ROOT="${BUILD_ROOT:-/home/z/my-project/work/build}"
PREFIX="$BUILD_ROOT/prefix"

# Rust
if [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi

# Local prefix
export PKG_CONFIG_PATH="$PREFIX/usr/lib/x86_64-linux-gnu/pkgconfig:$PREFIX/usr/share/pkgconfig:${PKG_CONFIG_PATH:-}"
export PKG_CONFIG_SYSROOT_DIR="$PREFIX"
export LD_LIBRARY_PATH="$PREFIX/usr/lib/x86_64-linux-gnu:${LD_LIBRARY_PATH:-}"
export LIBRARY_PATH="$PREFIX/usr/lib/x86_64-linux-gnu:${LIBRARY_PATH:-}"
export C_INCLUDE_PATH="$PREFIX/usr/include:${C_INCLUDE_PATH:-}"
export CPLUS_INCLUDE_PATH="$PREFIX/usr/include:${CPLUS_INCLUDE_PATH:-}"
export XDG_DATA_DIRS="$PREFIX/usr/share:/usr/local/share:/usr/share:${XDG_DATA_DIRS:-}"

# Helpful for debugging
export OPEN31_BUILD_PREFIX="$PREFIX"
