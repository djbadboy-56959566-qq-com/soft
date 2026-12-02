@echo off
chcp 65001 >nul
cd /d "%~dp0"

net session >nul 2>&1
if errorlevel 1 (
    echo 需要管理员权限，正在提权…
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

echo [1/2] 装入「受信任的根证书颁发机构」…
certutil -addstore Root "%~dp0cert\UNG220Z.cer"

echo [2/2] 装入「受信任的发布者」…
certutil -addstore TrustedPublisher "%~dp0cert\UNG220Z.cer"

echo.
echo 完成。UNG220Z.exe 现在显示发布者为「UNG220Z Tools」，签名状态为 Valid。
pause
