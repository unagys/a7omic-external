@echo off
setlocal
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\__a7mc.ps1" %*
exit /b %errorlevel%
