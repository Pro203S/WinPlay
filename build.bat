@echo off
setlocal
pushd "%~dp0" || exit /b 1
set "WINPLAY_BASH="
for /f "delims=" %%G in ('git --exec-path') do set "WINPLAY_BASH=%%G\..\..\..\bin\bash.exe"
if not exist "%WINPLAY_BASH%" (
    echo Git for Windows is required. Add git to PATH. 1>&2
    popd
    exit /b 1
)
"%WINPLAY_BASH%" --noprofile --norc -o igncr ./build.sh
set "BUILD_RESULT=%ERRORLEVEL%"
popd
exit /b %BUILD_RESULT%
