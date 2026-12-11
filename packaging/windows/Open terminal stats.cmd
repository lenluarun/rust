@echo off
"%~dp0rustycli.exe" stats --watch
if errorlevel 1 pause
