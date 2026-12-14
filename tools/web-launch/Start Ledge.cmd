@echo off
rem Open Ledge in the browser. Keep this file next to index.html.
title Ledge web
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0serve.ps1"
if errorlevel 1 pause
