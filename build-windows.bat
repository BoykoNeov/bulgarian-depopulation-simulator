@echo off
rem Build the offline Windows executables (requires Rust: https://rustup.rs).
rem Zero external crates, so after installing Rust this works fully offline.
setlocal
cd /d %~dp0
cargo build --release
if errorlevel 1 exit /b 1
copy /Y target\release\bg-depop.exe bg-depop.exe >nul
copy /Y target\release\bg-depop-gui.exe bg-depop-gui.exe >nul
echo Built bg-depop.exe and bg-depop-gui.exe
echo Double-click bg-depop-gui.exe for the interactive simulator.
endlocal
