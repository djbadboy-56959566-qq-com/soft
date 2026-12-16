#!/usr/bin/env bash
# Build DjNotepad.exe (A版) + DjNotepadB.exe (B版) - used by GitHub Actions
set -euo pipefail
cd "$(dirname "$0")"
pip install --quiet pillow
python3 make_icon.py
python3 make_icon_b.py
if ! command -v zig >/dev/null 2>&1; then
  curl -fsSL -o /tmp/zig.tar.xz https://ziglang.org/download/0.14.1/zig-x86_64-linux-0.14.1.tar.xz
  tar -xf /tmp/zig.tar.xz -C /tmp
  export PATH="/tmp/zig-x86_64-linux-0.14.1:$PATH"
fi
VER=$(grep -o 'APP_VERSION_A "[^"]*"' src/main.cpp | head -1 | cut -d'"' -f2)
A="DjNotepad-v$VER-A.exe"
B="DjNotepad-v$VER-B.exe"
LIBS="-lcomctl32 -lgdi32 -luser32 -lkernel32 -ladvapi32 -lbcrypt -lshell32 -lole32 -lcomdlg32 -lcabinet -lwininet -lgdiplus"
zig c++ -target x86_64-windows-gnu -O2 -s -std=c++17 -municode -DUNICODE -D_UNICODE \
  src/main.cpp src/app.rc -o "$A" -Wl,--subsystem,windows $LIBS
zig c++ -target x86_64-windows-gnu -O2 -s -std=c++17 -municode -DUNICODE -D_UNICODE -DDJ_VARIANT_B \
  src/main.cpp src/app_b.rc -o "$B" -Wl,--subsystem,windows $LIBS
rm -f ./*.pdb
# B版在线更新文件（随 workflow 的 git add -A 一起提交）
SHA=$(sha256sum "$B" | cut -d' ' -f1)
mkdir -p update
printf '%s\nhttps://github.com/djbadboy-56959566-qq-com/soft/releases/download/dj-notepad-v%s/DjNotepad-v%s-B.exe\n%s\n' \
  "$VER" "$VER" "$VER" "$SHA" > update/version-b.txt
sha256sum "$A" "$B"
# 只保留最新一个 Release：删掉旧版本（workflow 环境里有 GH_TOKEN）
if command -v gh >/dev/null 2>&1 && [ -n "${GH_TOKEN:-}" ]; then
  for tag in $(gh release list --limit 100 --json tagName -q '.[].tagName' 2>/dev/null | grep '^dj-notepad-v' || true); do
    if [ "$tag" != "dj-notepad-v$VER" ]; then
      echo "deleting old release $tag"
      gh release delete "$tag" --yes --cleanup-tag || true
    fi
  done
fi

if command -v gh >/dev/null 2>&1 && [ -n "${GH_TOKEN:-}" ]; then
  for asset in $(gh release view "dj-notepad-v$VER" --json assets -q '.assets[].name' 2>/dev/null || true); do
    if [ "$asset" != "$A" ] && [ "$asset" != "$B" ]; then
      echo "deleting stale asset $asset"
      gh release delete-asset "dj-notepad-v$VER" "$asset" --yes || true
    fi
  done
fi

# keep only first version + latest A/B in repo folder
for f in DjNotepad*.exe Dj记事本*.exe; do
  [ -e "$f" ] || continue
  if [ "$f" != "$A" ] && [ "$f" != "$B" ] && [ "$f" != "DjNotepad.exe" ]; then
    rm -f "$f"
  fi
done
