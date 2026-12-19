#!/bin/bash
# Rust x86_64-pc-windows-gnu 链接器包装: 用 zig cc 链接, 过滤 rust 传的 mingw 参数
args=()
for a in "$@"; do
  case "$a" in
    -nodefaultlibs|-Wl,-Bstatic|-Wl,-Bdynamic|-lgcc_eh|-l:libpthread.a|-lmingwex|-lmingw32|-lgcc|-lmsvcrt|-lsynchronization) ;;
    -lWebView2Loader.dll) args+=("$(dirname "$0")/libs/WebView2LoaderStatic.lib") ;;
    *) args+=("$a") ;;
  esac
done
ZIG="${ZIG:-$(dirname "$0")/../tools/zig-x86_64-linux-0.14.1/zig}"
# msvc_shims.o 必须排在最前面: 它直接定义 WaitOnAddress/WakeByAddress*/
# RoOriginateErrorW, 这样链接器不会再从导入库拉入
# api-ms-win-core-synch / winrt-error 的导入
# (精简系统删了 synchronization.dll 等时进程会在 main 前静默死亡)。
exec "$ZIG" cc -target x86_64-windows-gnu "$(dirname "$0")/libs/msvc_shims.o" "${args[@]}" \
  -lunwind -L"$(dirname "$0")/libs" -luuid -lole32
