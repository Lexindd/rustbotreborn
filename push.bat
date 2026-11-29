@echo off
chcp 65001 >nul
cd /d "%~dp0"

echo.
echo === Degisiklikler ===
git status --short
echo.

set "msg="
set /p msg=Commit mesaji (bos birakirsan tarih/saat yazilir): 
if "%msg%"=="" set "msg=update %date% %time:~0,5%"

git add -A
git commit -m "%msg%"
if errorlevel 1 (
    echo.
    echo Commit atilacak degisiklik yok ya da hata var.
    pause
    exit /b 1
)

git push -u origin HEAD
if errorlevel 1 (
    echo.
    echo PUSH BASARISIZ. Yukaridaki hatayi oku.
    pause
    exit /b 1
)

echo.
echo Tamam, GitHub'a gonderildi.
pause