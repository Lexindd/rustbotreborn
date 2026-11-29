<#>
.SYNOPSIS
    RapidBot Installer v0.1.0
.DESCRIPTION
    Installs RapidBot PixelPlace.io automation tool
#>

param(
    [string]$InstallPath = "$env:LOCALAPPDATA\RapidBot",
    [switch]$CreateDesktopShortcut,
    [switch]$CreateStartMenuShortcut
)

$ErrorActionPreference = "Stop"

Write-Host "============================================" -ForegroundColor Cyan
Write-Host "  RapidBot v0.1.0 Installer" -ForegroundColor Cyan
Write-Host "============================================" -ForegroundColor Cyan
Write-Host ""

$InstallPath = $InstallPath.TrimEnd('\')
$SourceDir = $PSScriptRoot
$ExeName = "rapidbot-rs.exe"
$ConfigFile = "config.toml"
$AssetsDir = "assets"

# Check if running as admin (optional but recommended)
if (-NOT ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole] "Administrator")) {
    Write-Warning "Not running as Administrator. Installing to user folder: $InstallPath"
}

# Check if app is running
$process = Get-Process -Name "rapidbot-rs" -ErrorAction SilentlyContinue
if ($process) {
    Write-Warning "RapidBot is currently running. Please close it before installing."
    $choice = Read-Host "Close RapidBot now? (Y/N)"
    if ($choice -eq 'Y' -or $choice -eq 'y') {
        Stop-Process -Name "rapidbot-rs" -Force
        Write-Host "RapidBot closed." -ForegroundColor Green
    } else {
        Write-Error "Please close RapidBot before installing."
        exit 1
    }
}

# Create install directory
if (-not (Test-Path $InstallPath)) {
    New-Item -ItemType Directory -Path $InstallPath -Force | Out-Null
    Write-Host "Created install directory: $InstallPath" -ForegroundColor Green
}

# Files to copy
$filesToCopy = @(
    "rapidbot-rs.exe",
    "config.toml"
)

Write-Host "Copying files..." -ForegroundColor Cyan
foreach ($file in $filesToCopy) {
    $src = Join-Path $PSScriptRoot $file
    $dst = Join-Path $InstallPath $file
    if (Test-Path $src) {
        Copy-Item -Path $src -Destination $dst -Force
        Write-Host "  Copied: $file" -ForegroundColor Green
    } else {
        Write-Warning "Source file not found: $file"
    }
}

# Copy assets folder
$assetsSrc = Join-Path $PSScriptRoot "assets"
$assetsDst = Join-Path $InstallPath "assets"
if (Test-Path $assetsSrc) {
    if (Test-Path $assetsDst) {
        Remove-Item -Path $assetsDst -Recurse -Force
    }
    Copy-Item -Path $assetsSrc -Destination $assetsDst -Recurse -Force
    Write-Host "Copied assets folder" -ForegroundColor Green
}

# Create Start Menu shortcut
$startMenuPath = [Environment]::GetFolderPath('StartMenu')
$shortcutPath = Join-Path $startMenuPath "Programs\RapidBot.lnk"
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = Join-Path $InstallPath "rapidbot-rs.exe"
$shortcut.WorkingDirectory = $InstallPath
$shortcut.Description = "RapidBot - PixelPlace.io Automation"
$shortcut.Save()
Write-Host "Created Start Menu shortcut" -ForegroundColor Green

# Desktop shortcut (optional)
if ($CreateDesktopShortcut) {
    $desktopPath = [Environment]::GetFolderPath('Desktop')
    $shortcutPath = Join-Path $desktopPath "RapidBot.lnk"
    $shortcut = $shell.CreateShortcut($shortcutPath)
    $shortcut.TargetPath = Join-Path $InstallPath "rapidbot-rs.exe"
    $shortcut.WorkingDirectory = $InstallPath
    $shortcut.Save()
    Write-Host "Created Desktop shortcut" -ForegroundColor Green
}

# Create uninstaller
$uninstallScript = @"
`$ErrorActionPreference = "Stop"
`$installPath = "$InstallPath"
Write-Host "Uninstalling RapidBot..."
Remove-Item -Path "`$installPath" -Recurse -Force -ErrorAction SilentlyContinue
`$startMenuPath = [Environment]::GetFolderPath('StartMenu')
`$shortcutPath = Join-Path `$startMenuPath "Programs\RapidBot.lnk"
if (Test-Path `$shortcutPath) { Remove-Item `$shortcutPath -Force }
`$desktopPath = [Environment]::GetFolderPath('Desktop')
`$desktopShortcut = Join-Path `$desktopPath "RapidBot.lnk"
if (Test-Path `$desktopShortcut) { Remove-Item `$desktopShortcut -Force }
Write-Host "RapidBot uninstalled successfully." -ForegroundColor Green
"@

$uninstallerPath = Join-Path $InstallPath "uninstall.ps1"
Set-Content -Path $uninstallerPath -Value $uninstallScript -Encoding UTF8

# Add to Apps & Features (optional, requires admin)
try {
    $uninstallKey = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RapidBot"
    if (-not (Test-Path $uninstallKey)) {
        New-Item -Path $uninstallKey -Force | Out-Null
    }
    Set-ItemProperty -Path $uninstallKey -Name "DisplayName" -Value "RapidBot"
    Set-ItemProperty -Path $uninstallKey -Name "DisplayVersion" -Value "0.1.0"
    Set-ItemProperty -Path $uninstallKey -Name "Publisher" -Value "RapidBot Team"
    Set-ItemProperty -Path $uninstallKey -Name "UninstallString" -Value "powershell.exe -ExecutionPolicy Bypass -File `"$InstallPath\uninstall.ps1`""
    Set-ItemProperty -Path $uninstallKey -Name "DisplayIcon" -Value (Join-Path $InstallPath "rapidbot-rs.exe")
    Set-ItemProperty -Path $uninstallKey -Name "NoModify" -Value 1
    Set-ItemProperty -Path $uninstallKey -Name "NoRepair" -Value 1
} catch {
    Write-Warning "Could not register in Apps & Features (requires Admin): $_"
}

Write-Host ""
Write-Host "============================================" -ForegroundColor Cyan
Write-Host "  Installation Complete!" -ForegroundColor Green
Write-Host "============================================" -ForegroundColor Cyan
Write-Host ""
Write-Host "Install location: $InstallPath" -ForegroundColor Cyan
Write-Host "Executable: $InstallPath\rapidbot-rs.exe" -ForegroundColor Cyan
Write-Host ""
Write-Host "To run RapidBot:" -ForegroundColor Cyan
Write-Host "  1. Start Menu > RapidBot" -ForegroundColor Cyan
Write-Host "  2. Or run: $InstallPath\rapidbot-rs.exe" -ForegroundColor Cyan
Write-Host ""
Write-Host "To uninstall:" -ForegroundColor Cyan
Write-Host "  Run: $InstallPath\uninstall.ps1" -ForegroundColor Cyan
Write-Host "  Or use Windows Apps & Features" -ForegroundColor Cyan
Write-Host ""

Read-Host "Press Enter to exit"