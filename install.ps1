# FerroIDE Windows Installer (works both with downloaded release binaries and from source, or standalone!)
param(
    [string]$Version = "latest"
)

$ErrorActionPreference = "Stop"
$ScriptDir = if ($PSScriptRoot) { $PSScriptRoot } else { (Get-Location).Path }
$InstallDir = Join-Path $env:LOCALAPPDATA "FerroIDE"
New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null

$LocalGui = Join-Path $ScriptDir "ferro-ide.exe"
$LocalCli = Join-Path $ScriptDir "ferro.exe"
$BuildGui = Join-Path $ScriptDir "target\release\ferro-ide.exe"
$BuildCli = Join-Path $ScriptDir "target\release\ferro.exe"

if ((Test-Path $LocalGui) -and (Test-Path $LocalCli)) {
    Write-Host "==> Installing prebuilt binaries from $ScriptDir..." -ForegroundColor Cyan
    Copy-Item $LocalGui (Join-Path $InstallDir "ferro-ide.exe") -Force
    Copy-Item $LocalCli (Join-Path $InstallDir "ferro.exe") -Force
}
elseif ((Test-Path $BuildGui) -and (Test-Path $BuildCli)) {
    Write-Host "==> Installing built binaries from target\release..." -ForegroundColor Cyan
    Copy-Item $BuildGui (Join-Path $InstallDir "ferro-ide.exe") -Force
    Copy-Item $BuildCli (Join-Path $InstallDir "ferro.exe") -Force
}
elseif (Test-Path (Join-Path $ScriptDir "crates\ferro-ide\Cargo.toml")) {
    Write-Host "==> Building FerroIDE from source..." -ForegroundColor Cyan
    Push-Location $ScriptDir
    cargo build --release --workspace
    Pop-Location
    Copy-Item $BuildGui (Join-Path $InstallDir "ferro-ide.exe") -Force
    Copy-Item $BuildCli (Join-Path $InstallDir "ferro.exe") -Force
}
else {
    $BaseUrl = if ($Version -eq "latest") {
        "https://github.com/Jomart02/ferro-ide/releases/latest/download"
    } else {
        "https://github.com/Jomart02/ferro-ide/releases/download/$Version"
    }
    Write-Host "==> Downloading FerroIDE binaries from GitHub Releases ($Version)..." -ForegroundColor Cyan
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $ProgressPreference = "SilentlyContinue"
    Invoke-WebRequest -Uri "$BaseUrl/ferro-ide-windows-x86_64.exe" -OutFile (Join-Path $InstallDir "ferro-ide.exe") -UseBasicParsing
    Invoke-WebRequest -Uri "$BaseUrl/ferro-windows-x86_64.exe" -OutFile (Join-Path $InstallDir "ferro.exe") -UseBasicParsing
}

# Add to User PATH if missing
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$InstallDir*") {
    $NewPath = if ([string]::IsNullOrWhiteSpace($UserPath)) { $InstallDir } else { "$UserPath;$InstallDir" }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "==> Added $InstallDir to User PATH (restart terminal to run `ferro`)." -ForegroundColor Green
}

# Create Desktop shortcut
$WshShell = New-Object -ComObject WScript.Shell
$ShortcutPath = Join-Path ([Environment]::GetFolderPath("Desktop")) "FerroIDE.lnk"
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = Join-Path $InstallDir "ferro-ide.exe"
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "FerroIDE — Fast Rust & C++ Embedded Studio"
$Shortcut.Save()

Write-Host "==> FerroIDE installed to $InstallDir and Desktop shortcut created!" -ForegroundColor Green
