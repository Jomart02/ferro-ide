# FerroIDE Windows Installer Script
# Copies ferro-ide.exe and ferro.exe to %LOCALAPPDATA%\FerroIDE, adds ferro to User PATH, and creates Desktop shortcut.

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$ReleaseDir = Join-Path $RepoRoot "target\release"
$InstallDir = Join-Path $env:LOCALAPPDATA "FerroIDE"

if (-not (Test-Path (Join-Path $ReleaseDir "ferro-ide.exe"))) {
    Write-Host "Building FerroIDE in release mode..." -ForegroundColor Cyan
    Push-Location $RepoRoot
    cargo build --release --workspace
    Pop-Location
}

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
Copy-Item (Join-Path $ReleaseDir "ferro-ide.exe") (Join-Path $InstallDir "ferro-ide.exe") -Force
Copy-Item (Join-Path $ReleaseDir "ferro.exe") (Join-Path $InstallDir "ferro.exe") -Force

# Add to User PATH if missing
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$InstallDir*") {
    $NewPath = if ([string]::IsNullOrWhiteSpace($UserPath)) { $InstallDir } else { "$UserPath;$InstallDir" }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "Added $InstallDir to User PATH (restart terminal to use `ferro` anywhere)." -ForegroundColor Green
}

# Create Desktop shortcut
$WshShell = New-Object -ComObject WScript.Shell
$ShortcutPath = Join-Path ([Environment]::GetFolderPath("Desktop")) "FerroIDE.lnk"
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = Join-Path $InstallDir "ferro-ide.exe"
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "FerroIDE — Fast Rust & C++ Embedded Studio"
$Shortcut.Save()

Write-Host "FerroIDE installed to $InstallDir and Desktop shortcut created!" -ForegroundColor Green
