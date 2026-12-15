#!/usr/bin/env bash
# Build DjNotepad.exe on Linux (cross-compile) - used by GitHub Actions
set -euo pipefail
cd "$(dirname "$0")"
pip install --quiet pillow
python3 make_icon.py
if ! command -v zig >/dev/null 2>&1; then
  curl -fsSL -o /tmp/zig.tar.xz https://ziglang.org/download/0.14.1/zig-x86_64-linux-0.14.1.tar.xz
  tar -xf /tmp/zig.tar.xz -C /tmp
  export PATH="/tmp/zig-x86_64-linux-0.14.1:$PATH"
fi
zig c++ -target x86_64-windows-gnu -O2 -s -std=c++17 -municode -DUNICODE -D_UNICODE \
  src/main.cpp src/app.rc -o DjNotepad.exe -Wl,--subsystem,windows \
  -lcomctl32 -lgdi32 -luser32 -lkernel32 -ladvapi32 -lbcrypt -lshell32 -lole32 \
  -lcomdlg32 -lcabinet -lwininet
sha256sum DjNotepad.exe
