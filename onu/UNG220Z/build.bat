@echo off
chcp 65001 >nul
cd /d "%~dp0"

echo [1/3] 准备 Python 虚拟环境…
if not exist ".venv\Scripts\python.exe" (
    python -m venv .venv || (
        echo 未找到 python，请先安装 Python 3.10+ 并勾选 Add to PATH
        pause & exit /b 1
    )
)

echo [2/3] 安装 PyInstaller…
".venv\Scripts\python.exe" -m pip install -q --disable-pip-version-check pyinstaller

echo [3/3] 打包…
".venv\Scripts\python.exe" -m PyInstaller --onefile --console --clean --noconfirm ^
    --name UNG220Z --exclude-module passlib UNG220Z.py
if exist "dist\UNG220Z.exe" (
    move /y "dist\UNG220Z.exe" "UNG220Z.exe" >nul
    echo.
    echo 编译完成： %cd%\UNG220Z.exe
    echo.
    if exist "%~dp0签名.bat" (
        echo [4/4] 调用 签名.bat 加数字签名…
        call "%~dp0签名.bat" "UNG220Z.exe"
        exit /b
    )
) else (
    echo 打包失败，请检查上面的报错信息
)
pause
