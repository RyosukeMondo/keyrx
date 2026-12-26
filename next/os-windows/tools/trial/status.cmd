@echo off
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0trial.ps1" status
if not "%KEYRX_TRIAL_TEST%"=="1" pause
