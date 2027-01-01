@echo off
rem Builds the sample add-ons into bin\sdk\<id>. To use one, copy that folder into %APPDATA%\HayateRs\plugins.
rem C# : the compiler that ships with Windows.   C++ : GCC (winget install BrechtSanders.WinLibs.POSIX.UCRT)   Rust : https://rustup.rs
setlocal
cd /d "%~dp0\.."
set CSC=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe
for %%s in (cs-sample cpp-sample) do (if not exist bin\sdk\%%s mkdir bin\sdk\%%s) & copy /y sdk\%%s\plugin.json bin\sdk\%%s\ >nul
"%CSC%" /nologo /codepage:65001 /optimize+ /platform:x64 /target:library /out:bin\sdk\cs-sample\cs-sample.dll sdk\cs-sample\src\*.cs /r:sdk\Hayate.dll /r:System.Core.dll /r:System.Windows.Forms.dll /r:System.Drawing.dll || exit /b 1
echo OK: bin\sdk\cs-sample
set RS=
where cargo >nul 2>nul && set RS=1
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set RS=1
if "%RS%"=="" (echo Rust not found: the Rust sample was skipped) else (call sdk\rust-sample\build.cmd "%CD%\bin\sdk\rust-sample" || exit /b 1)
set GPP=
for /d %%d in ("%LOCALAPPDATA%\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.*") do if exist "%%d\mingw64\bin\g++.exe" set GPP=%%d\mingw64\bin
if not "%GPP%"=="" set PATH=%GPP%;%PATH%
where g++ >nul 2>nul || (echo g++ not found: the C++ sample was skipped& exit /b 0)
g++ -O2 -Wall -Wextra -Wno-misleading-indentation -std=c++17 -finput-charset=UTF-8 -shared -static -s -o bin\sdk\cpp-sample\cpp-sample.dll sdk\cpp-sample\src\sample.cpp -lgdi32 -luser32 || exit /b 1
echo OK: bin\sdk\cpp-sample
if exist rust\tests\crash-addon.cpp g++ -O1 -Wall -Wno-misleading-indentation -std=c++17 -finput-charset=UTF-8 -shared -static -s -o bin\sdk\crash-addon.dll rust\tests\crash-addon.cpp -luser32 || exit /b 1
