@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "status=1"
set "no_pause=0"
set "xtask_args="
for %%A in (%*) do (
    if /i "%%~A"=="--no-pause" set "no_pause=1"
    if /i "%%~A"=="--dev" set "xtask_args=-- --dev"
)
pushd "%~dp0" || goto done

where cargo.exe >nul 2>&1
if errorlevel 1 (
    echo Cargo was not found on PATH. Install Rust and open a new terminal. 1>&2
    goto leave
)

where rustup.exe >nul 2>&1
if not errorlevel 1 (
    rustup target add wasm32-unknown-unknown
    if errorlevel 1 goto leave
)

cargo run --release --locked -p xtask %xtask_args%
set "status=%errorlevel%"
if not "%status%"=="0" goto leave

if exist "pattern-grid.zip\" (
    echo Cannot write pattern-grid.zip because a directory has that name. 1>&2
    set "status=1"
    goto leave
)

set "archive=target\pattern-grid-%RANDOM%-%RANDOM%.zip"
"%SystemRoot%\System32\tar.exe" -a -c -f "%archive%" -C "target\pattern-grid" pattern-grid.wasm plugin.json README.md icons
if errorlevel 1 goto archive_failed
move /y "%archive%" "pattern-grid.zip" >nul
if errorlevel 1 goto archive_failed
echo Install package: "%CD%\pattern-grid.zip"
goto leave

:archive_failed
set "status=1"
if exist "%archive%" del /q "%archive%"

:leave
popd
:done
if not "%status%"=="0" echo Build failed. See the output above. 1>&2
if "%no_pause%"=="0" pause
exit /b %status%
