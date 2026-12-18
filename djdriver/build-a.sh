#!/bin/bash
set -e
cd ~/workspace/dj-driver
ZIG=~/workspace/tools/zig-x86_64-linux-0.14.1/zig
INC=~/workspace/tools/zig-x86_64-linux-0.14.1/lib/libc/include/any-windows-any
mkdir -p build
iconv -f UTF-8 -t GBK src-a/main.c > build/main_gbk.c
printf '1 ICON "../dj-driver.ico"\n' > build/icon.rc
$ZIG rc build/icon.rc build/icon.res
$ZIG cc -target x86-windows-gnu -nostdlib -Os -fno-stack-protector -fno-ident \
  -ffunction-sections -fdata-sections -Wl,--gc-sections -s \
  -I$INC -Wno-invalid-source-encoding -Wno-unknown-pragmas \
  -Wl,--subsystem,windows -Wl,-e,entry \
  build/main_gbk.c build/icon.res \
  -lkernel32 -luser32 -ladvapi32 -lgdi32 -lcomctl32 \
  -o "build/dj driver-A.exe"
python3 - << 'PY'
import struct
p="build/dj driver-A.exe"
d=bytearray(open(p,'rb').read())
pe=struct.unpack_from('<I',d,0x3c)[0]
# subsystem version 4.0 (Win95), OS version 4.0
struct.pack_into('<HH',d,pe+24+40,4,0)   # Major/MinorOperatingSystemVersion
struct.pack_into('<HH',d,pe+24+48,4,0)   # Major/MinorSubsystemVersion
open(p,'wb').write(d)
print("patched subsystem to 4.0, size",len(d))
PY
ls -l "build/dj driver-A.exe"
