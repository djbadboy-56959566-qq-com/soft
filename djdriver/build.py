#!/usr/bin/env python3
"""Dj驱动备份1.0.2 构建脚本: A版(zig cc 32位纯C) + B版(Rust 64位)
本地与 GitHub Actions 共用。用法: python build.py [a|b|all]"""
import os, struct, subprocess, sys, shutil
from pathlib import Path

# Windows 云端 stdout 重定向时默认 cp1252, 打印中文会 UnicodeEncodeError 使构建误报失败
for _s in (sys.stdout, sys.stderr):
    try: _s.reconfigure(encoding="utf-8", errors="replace")
    except Exception: pass
ROOT = Path(__file__).resolve().parent
BUILD = ROOT / "build"
BUILD.mkdir(exist_ok=True)

def find_zig():
    if os.environ.get("ZIG"):
        return os.environ["ZIG"]
    cand = ROOT.parent / "tools" / "zig-x86_64-linux-0.14.1" / "zig"
    if cand.exists():
        return str(cand)
    z = shutil.which("zig")
    if z:
        return z
    sys.exit("找不到 zig, 请设置 ZIG 环境变量")

def run(cmd, **kw):
    print("+", " ".join(str(c) for c in cmd))
    subprocess.run(cmd, check=True, **kw)

def make_icon_res(zig):
    rc = BUILD / "icon.rc"
    rc.write_text('1 ICON "../dj-driver.ico"\n')
    run([zig, "rc", str(rc), str(BUILD / "icon.res")])

def build_a(zig):
    # 源码 UTF-8 -> GBK (A版 ANSI 程序, 中文按 GBK 显示)
    src = (ROOT / "src-a" / "main.c").read_text(encoding="utf-8")
    inc = (ROOT / "src-a" / "update.inc.c").read_text(encoding="utf-8")
    src = src.replace('#include "update.inc.c"', inc)
    gbk = BUILD / "main_gbk.c"
    gbk.write_bytes(src.encode("gbk"))
    make_icon_res(zig)
    zig_dir = Path(zig).resolve().parent
    inc = zig_dir / "lib" / "libc" / "include" / "any-windows-any"
    out = BUILD / "dj driver-A.exe"
    # 体积优化: -Os + 分段/gc-sections 去死代码 + -s 去符号表(不影响老系统兼容)
    cmd = [zig, "cc", "-target", "x86-windows-gnu", "-nostdlib", "-Os",
           "-fno-stack-protector", "-fno-ident",
           "-ffunction-sections", "-fdata-sections",
           "-Wl,--gc-sections", "-s"]
    if inc.exists():
        cmd.append(f"-I{inc}")
    cmd += ["-Wno-invalid-source-encoding", "-Wno-unknown-pragmas",
            "-Wl,--subsystem,windows", "-Wl,-e,entry",
            str(gbk), str(BUILD / "icon.res"),
            "-lkernel32", "-luser32", "-ladvapi32", "-lgdi32", "-lcomctl32",
            "-o", str(out)]
    run(cmd)
    # PE 子系统版本 patch 到 4.0 (Windows 95 可加载)
    d = bytearray(out.read_bytes())
    pe = struct.unpack_from("<I", d, 0x3C)[0]
    struct.pack_into("<HH", d, pe + 24 + 40, 4, 0)
    struct.pack_into("<HH", d, pe + 24 + 48, 4, 0)
    out.write_bytes(d)
    print(f"A版: {out} {len(d)} 字节")

def build_b(zig):
    make_icon_res(zig)
    env = dict(os.environ)
    # 本地工具链(若存在)
    tc = ROOT.parent / "rust-toolchain"
    if (tc / "cargo" / "bin").exists():
        env["RUSTUP_HOME"] = str(tc / "rustup")
        env["CARGO_HOME"] = str(tc / "cargo")
        cargo = str(tc / "cargo" / "bin" / "cargo")
    else:
        cargo = shutil.which("cargo") or "cargo"
    if sys.platform.startswith("win"):
        # Windows 云端: MSVC 目标 + 静态 CRT, 不依赖 MinGW/UCRT dll
        target = "x86_64-pc-windows-msvc"
        env["RUSTFLAGS"] = f"-C link-arg={BUILD / 'icon.res'} -C target-feature=+crt-static"
    else:
        target = "x86_64-pc-windows-gnu"
        env["RUSTFLAGS"] = f"-C link-arg={BUILD / 'icon.res'}"
        # Linux 交叉编译: 用 zig cc 做链接器(过滤 rust 传的 mingw 参数)
        env["CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER"] = str(ROOT / "zigcc-x64.sh")
    run([cargo, "build", "--release", "--target", target],
        cwd=ROOT / "src-b", env=env)
    src = ROOT / "src-b" / "target" / target / "release" / "dj-driver-b.exe"
    out = BUILD / "dj driver-B.exe"
    shutil.copy(src, out)
    print(f"B版: {out} {out.stat().st_size} 字节")

if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    zig = find_zig()
    if what in ("a", "all"):
        build_a(zig)
    if what in ("b", "all"):
        build_b(zig)
