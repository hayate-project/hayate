@echo off
rem Builds rust-sample.dll next to plugin.json. build.cmd [folder] : also copies the DLL and plugin.json into that folder.
rem Needs only 64-bit Rust (https://rustup.rs). The source code of Hayate is not needed.
rem After building, choose "reload" in the plugin menu of Hayate.
setlocal
cd /d "%~dp0"
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set PATH=%USERPROFILE%\.cargo\bin;%PATH%
where cargo >nul 2>nul || (echo Rust was not found. Install it from https://rustup.rs& exit /b 1)
if not defined CARGO_TARGET_DIR set CARGO_TARGET_DIR=%LOCALAPPDATA%\hayate-addon-target
cargo build --release || exit /b 1
copy /y "%CARGO_TARGET_DIR%\release\rust_sample.dll" rust-sample.dll >nul || exit /b 1
if not "%~1"=="" (if not exist "%~1" mkdir "%~1") & copy /y rust-sample.dll "%~1\" >nul & copy /y plugin.json "%~1\" >nul || exit /b 1
echo OK: %~dp0rust-sample.dll
