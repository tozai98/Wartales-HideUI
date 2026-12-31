@echo off
setlocal
cd /d "%~dp0" || exit /b 1
powershell.exe -NoProfile -File "%~dp0Wartales-Combined-Test.ps1"
set "result=%errorlevel%"
if not "%result%"=="0" echo Setup stopped. Check the message above. Keep your security settings enabled.
pause
exit /b %result%
