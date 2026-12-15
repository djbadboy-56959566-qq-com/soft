@echo off
rem Build Dj Notepad (single exe) with zig cc or mingw-w64
cd /d %~dp0
python make_icon.py
where zig >nul 2>nul
if %errorlevel%==0 (
  zig c++ -target x86_64-windows-gnu -O2 -s -std=c++17 -municode -DUNICODE -D_UNICODE src\main.cpp src\app.rc -o DjNotepad.exe -Wl,--subsystem,windows -lcomctl32 -lgdi32 -luser32 -lkernel32 -ladvapi32 -lbcrypt -lshell32 -lole32 -lcomdlg32 -lcabinet -lwininet
) else (
  windres src\app.rc -O coff -o app_res.o
  g++ -O2 -s -std=c++17 -municode -mwindows -DUNICODE -D_UNICODE src\main.cpp app_res.o -o DjNotepad.exe -lcomctl32 -lgdi32 -luser32 -lkernel32 -ladvapi32 -lbcrypt -lshell32 -lole32 -lcomdlg32 -lcabinet -lwininet
)
echo Done: DjNotepad.exe
