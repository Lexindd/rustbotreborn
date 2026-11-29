@echo off
chcp 65001 >nul
echo ============================================
echo  RapidBot v0.1.0 Installer
echo ============================================
echo.

REM Check if running as admin (optional but recommended)
net session >nul 2>&1
if %errorLevel% neq 0 (
    echo Not running as Administrator. Installing to user folder.
    echo.
)

REM Check if RapidBot is running
tasklist /FI "IMAGENAME eq rapidbot-rs.exe" 2>NUL | find /I /N "rapidbot-rs.exe">nul
if "%ERRORLEVEL%"=="0" (
    echo RapidBot is currently running. Please close it before installing.
    choice /C YN /M "Close RapidBot now? (Y/N)"
    if errorlevel 2 (
        echo Please close RapidBot before installing.
        pause
        exit /b 1
    )
    taskkill /f /im rapidbot-rs.exe >nul 2>&1
    echo RapidBot closed.
)

REM ============================================
REM WebView2 Runtime Check & Install
REM ============================================
echo.
echo Checking WebView2 Runtime...

REM Check if WebView2 is installed
reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv 2>nul | find "pv" >nul
if %errorlevel% neq 0 (
    reg query "HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv 2>nul | find "pv" >nul
    if %errorlevel% neq 0 (
        echo WebView2 Runtime not found. Installing...
        echo Downloading WebView2 Bootstrapper...
        
        powershell -Command "
            $url = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703'
            $out = '%TEMP%\MicrosoftEdgeWebview2Setup.exe'
            try {
                Invoke-WebRequest -Uri $url -OutFile $out -UseBasicParsing
                Write-Host 'Download complete. Installing WebView2...'
                Start-Process -FilePath $out -ArgumentList '/silent /install' -Wait -NoNewWindow
                Write-Host 'WebView2 installed successfully.'
            } catch {
                Write-Error 'Failed to install WebView2. Please install manually from https://developer.microsoft.com/en-us/microsoft-edge/webview2/'
                exit 1
            }
        "
        if errorlevel 1 (
            echo.
            echo ERROR: WebView2 installation failed.
            echo Please install manually from: https://developer.microsoft.com/en-us/microsoft-edge/webview2/
            pause
            exit /b 1
        )
    ) else (
        echo WebView2 Runtime already installed.
    )
) else (
    echo WebView2 Runtime already installed.
)

echo.
echo WebView2 check complete.
echo.

REM Check if RapidBot is running
tasklist /FI "IMAGENAME eq rapidbot-rs.exe" 2>NUL | find /I /N "rapidbot-rs.exe">nul
if "%ERRORLEVEL%"=="0" (
    echo RapidBot is currently running. Please close it before installing.
    choice /C YN /M "Close RapidBot now? (Y/N)"
    if errorlevel 2 (
        echo Please close RapidBot before installing.
        pause
        exit /b 1
    )
    taskkill /f /im rapidbot-rs.exe >nul 2>&1
    echo RapidBot closed.
)

REM Create install directory
set INSTALL_PATH=%LOCALAPPDATA%\RapidBot
if not exist "%INSTALL_PATH%" (
    mkdir "%INSTALL_PATH%" 2>nul
    echo Created install directory: %INSTALL_PATH%
)

REM Copy files
echo Copying files...
copy /Y "%~dp0rapidbot-rs.exe" "%INSTALL_PATH%\rapidbot-rs.exe" >nul
copy /Y "%~dp0config.toml" "%INSTALL_PATH%\config.toml" >nul
if exist assets (
    if exist "%INSTALL_PATH%\assets" rmdir /s /q "%INSTALL_PATH%\assets" 2>nul
    xcopy /E /I /Y "%~dp0assets" "%INSTALL_PATH%\assets\"
)

REM Create Start Menu shortcut
powershell -Command "$shell = New-Object -ComObject WScript.Shell; $shortcut = $shell.CreateShortcut('%APPDATA%\Microsoft\Windows\Start Menu\Programs\RapidBot.lnk'); $shortcut.TargetPath = '%LOCALAPPDATA%\RapidBot\rapidbot-rs.exe'; $shortcut.WorkingDirectory = '%LOCALAPPDATA%\RapidBot'; $shortcut.Description = 'RapidBot - PixelPlace.io Automation'; $shortcut.Save()"

REM Create uninstaller
echo @echo off > "%LOCALAPPDATA%\RapidBot\uninstall.bat"
echo @echo off >> "%LOCALAPPDATA%\RapidBot\uninstall.bat"
echo rmdir /s /q "%%LOCALAPPDATA%%\RapidBot" 2^>nul >> "%LOCALAPPDATA%\RapidBot\uninstall.bat"
echo start "" "%%APPDATA%%\Microsoft\Windows\Start Menu\Programs\RapidBot.lnk" 2^>nul >> "%LOCALAPPDATA%\RapidBot\uninstall.bat"
echo del "%%USERPROFILE%%\Desktop\RapidBot.lnk" 2^>nul >> "%LOCALAPPDATA%\RapidBot\uninstall.bat"
echo echo RapidBot uninstalled. >> "%LOCALAPPDATA%\RapidBot\uninstall.bat"
echo pause >> "%LOCALAPPDATA%\RapidBot\uninstall.bat"

REM Create Start Menu shortcut
powershell -Command "$shell = New-Object -ComObject WScript.Shell; $shortcut = $shell.CreateShortcut('%APPDATA%\Microsoft\Windows\Start Menu\Programs\RapidBot.lnk'); $shortcut.TargetPath = '%LOCALAPPDATA%\RapidBot\rapidbot-rs.exe'; $shortcut.WorkingDirectory = '%LOCALAPPDATA%\RapidBot'; $shortcut.Description = 'RapidBot - PixelPlace.io Automation'; $shortcut.Save()"

echo.
echo ============================================
echo  Installation Complete!
echo ============================================
echo.
echo Install location: %LOCALAPPDATA%\RapidBot
echo Executable: %LOCALAPPDATA%\RapidBot\rapidbot-rs.exe
echo.
echo To run RapidBot:
echo   1. Start Menu > RapidBot
echo   2. Or run: %LOCALAPPDATA%\RapidBot\rapidbot-rs.exe
echo.
echo To uninstall:
echo   Run: %LOCALAPPDATA%\RapidBot\uninstall.bat
echo.
pause