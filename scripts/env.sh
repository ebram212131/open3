#!/bin/bash
# env.sh — environment for the root-less Open31 workspace build.
#
# Uses the prefix filled by scripts/apt-download-deps.sh (~/build/prefix).
# Usage: source scripts/env.sh && cargo build --release

export OPEN31_ROOT="${OPEN31_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
export PREFIX="${PREFIX:-$HOME/build/prefix}"

export PKG_CONFIG_PATH="$PREFIX/usr/lib/x86_64-linux-gnu/pkgconfig:$PREFIX/usr/share/pkgconfig"
export LD_LIBRARY_PATH="$PREFIX/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export LIBRARY_PATH="$PREFIX/usr/lib/x86_64-linux-gnu${LIBRARY_PATH:+:$LIBRARY_PATH}"
export C_INCLUDE_PATH="$PREFIX/usr/include${C_INCLUDE_PATH:+:$C_INCLUDE_PATH}"
export XDG_DATA_DIRS="$PREFIX/usr/share:/usr/local/share:/usr/share"
export OPEN31_ASSETS="$OPEN31_ROOT/assets"

# rustup (user-space) toolchain
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
