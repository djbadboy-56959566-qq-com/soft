@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0签名.ps1" -Exe "%~1"
echo.
pause
