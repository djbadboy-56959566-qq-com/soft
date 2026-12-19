#!/bin/bash
set -e
cd "$(dirname "$0")"
export RUSTUP_HOME=~/workspace/rust-toolchain/rustup
export CARGO_HOME=~/workspace/rust-toolchain/cargo
export PATH="$PWD:$CARGO_HOME/bin:$PATH"
ZIG=../tools/zig-x86_64-linux-0.14.1/zig

mkdir -p libs
# WaitOnAddress/WakeByAddress* are implemented in msvc_shims.c, so no
# synchronization.dll import is needed (stripped-Windows safe).
# Empty libuuid.a: WebView2LoaderStatic.lib carries a /DEFAULTLIB for it,
# but no GUID symbols from it are actually referenced.
$ZIG ar rcs libs/libuuid.a
# MSVC C++ runtime shims for the static WebView2 loader.
$ZIG cc -target x86_64-windows-gnu -O2 -c msvc_shims.c -o libs/msvc_shims.o
# Static loader from the webview2-com-sys crate (fetched by cargo first).
cargo fetch --target x86_64-pc-windows-gnu >/dev/null 2>&1 || true
cp "$CARGO_HOME"/registry/src/*/webview2-com-sys-0.39.1/x64/WebView2LoaderStatic.lib libs/

# Official Median icon (assets/median.ico, generated from the official
# 512px PNG) embedded as exe resource id 1 via zig rc.
$ZIG rc /fo libs/app.res.new app.rc
if ! cmp -s libs/app.res.new libs/app.res 2>/dev/null; then
  mv libs/app.res.new libs/app.res
  touch src/main.rs  # force relink so the new icon lands in the exe
else
  rm -f libs/app.res.new
fi
RUSTFLAGS="-C link-arg=$PWD/libs/app.res" cargo build --release --target x86_64-pc-windows-gnu
ls -l target/x86_64-pc-windows-gnu/release/dj-browser-skeleton.exe
