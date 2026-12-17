#!/bin/bash
set -e
cd ~/workspace/dj-driver
ZIG=~/workspace/tools/zig-x86_64-linux-0.14.1/zig
mkdir -p build
printf '1 ICON "../dj-driver.ico"\n' > build/icon.rc
$ZIG rc build/icon.rc build/icon.res
export RUSTUP_HOME=~/workspace/rust-toolchain/rustup
export CARGO_HOME=~/workspace/rust-toolchain/cargo
export RUSTFLAGS="-C link-arg=$HOME/workspace/dj-driver/build/icon.res"
cd src-b
$CARGO_HOME/bin/cargo build --release --target x86_64-pc-windows-gnu 2>&1 | tail -5
cp target/x86_64-pc-windows-gnu/release/dj-driver-b.exe "../build/dj driver-B.exe"
ls -l "../build/dj driver-B.exe"
