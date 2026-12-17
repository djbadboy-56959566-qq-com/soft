#!/bin/bash
# Rust x86_64-pc-windows-gnu 链接器包装: 用 zig cc 链接, 过滤 rust 传的 mingw 参数
args=()
for a in "$@"; do
  case "$a" in
    -nodefaultlibs|-Wl,-Bstatic|-Wl,-Bdynamic|-lgcc_eh|-l:libpthread.a|-lmingwex|-lmingw32|-lgcc|-lmsvcrt|-lsynchronization) ;;
    *) args+=("$a") ;;
  esac
done
ZIG="${ZIG:-$(dirname "$0")/../tools/zig-x86_64-linux-0.14.1/zig}"
exec "$ZIG" cc -target x86_64-windows-gnu "${args[@]}" -lunwind
