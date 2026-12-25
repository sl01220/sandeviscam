#!/bin/bash
# Builds the CardputerZero binary on an x86-64 PC. Needs Rust only.
cd "$(dirname "$0")" || exit 1

# the last setting keeps this PC's folder names out of the program
exec cargo build --release --target aarch64-unknown-linux-musl --target-dir target/a64 \
  --config "target.aarch64-unknown-linux-musl.rustflags=[\"-Ctarget-cpu=cortex-a53\",\"-Ctarget-feature=-aes,-sha2\",\"--remap-path-prefix=$HOME=/build\"]" "$@"
