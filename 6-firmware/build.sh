#!/bin/sh
# Compiles the program for the chip and wraps it up for flashing. With espup's toolchain installed, a plain
# `cargo build --release` in fw/ does the first half.
set -e
cd "$(dirname "$0")/fw"
cargo build --release "$@"
espflash save-image --chip esp32c3 --merge --skip-padding --flash-size 4mb target/riscv32imc-unknown-none-elf/release/butter-fw ../butter-firmware.bin
