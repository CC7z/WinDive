@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"
echo Once calisan Boru oturumunu sistem tepsisinden kapatin.
echo Ses profili bu Windows hesabinda saklanacak.
".\BörüAI.exe" speaker enroll
if not errorlevel 1 ".\BörüAI.exe" speaker check
pause
