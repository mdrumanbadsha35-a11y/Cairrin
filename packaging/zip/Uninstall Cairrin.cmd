@echo off
if not exist "%~dp0install.ps1" (
  echo Please extract the whole zip first: right-click it and choose Extract All.
  pause
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" -Uninstall
pause
