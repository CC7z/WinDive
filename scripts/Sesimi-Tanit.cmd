@echo off
setlocal
cd /d "%~dp0"
echo Once calisan Boru oturumunu sistem tepsisinden kapatin.
echo Ses profili bu Windows hesabinda saklanacak.
".\buadive.exe" speaker enroll
if not errorlevel 1 ".\buadive.exe" speaker check
pause
