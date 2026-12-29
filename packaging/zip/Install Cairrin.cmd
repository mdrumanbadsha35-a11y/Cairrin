@echo off
if not exist "%~dp0install.ps1" (
  echo Please extract the whole zip first: right-click it and choose Extract All.
  pause
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
if errorlevel 1 (
  echo.
  echo Cairrin was not installed. The message above says why.
  pause
  exit /b 1
)
if not defined CAIRRIN_NO_START start "" "%LOCALAPPDATA%\Programs\cairrin\cairrin.exe"
