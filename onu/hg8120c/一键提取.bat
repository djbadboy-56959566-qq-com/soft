@echo off
chcp 65001 >nul 2>&1
setlocal

cd /d "%~dp0"

where python >nul 2>&1
if errorlevel 1 (
    echo [ERROR] python not found in PATH.
    pause
    exit /b 1
)

echo.
echo  ============================================================
echo   HG8120C auto extract  ^|  192.168.1.1:23
echo  ============================================================
echo.

python "%~dp0hg8120c_auto.py" %*

set RC=%errorlevel%
echo.
if "%RC%"=="0" (
    echo  [DONE] result folder : %~dp0结果\
    echo  [DONE] summary file  : %~dp0hg8120.txt
) else if "%RC%"=="2" (
    echo  [RETRY] telnet port closed - run ONT maintenance tool once, then re-run.
) else if "%RC%"=="3" (
    echo  [FAIL] login/root failed - see log above.
) else (
    echo  [FAIL] see log above. RC=%RC%
)
echo.
pause
endlocal
