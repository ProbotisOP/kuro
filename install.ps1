# Kuro Windows Installer — https://github.com/ProbotisOP/kuro
# Usage: irm https://raw.githubusercontent.com/ProbotisOP/kuro/main/install.ps1 | iex
$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\Kuro"
$ExePath    = Join-Path $InstallDir "Kuro.exe"
$ReleaseUrl = "https://github.com/ProbotisOP/kuro/releases/latest/download/Kuro.exe"

Write-Host ""
Write-Host "  KURO — Native Rust Dynamic Notch for Windows 11" -ForegroundColor Cyan
Write-Host "  Installing to $InstallDir ..." -ForegroundColor Gray

Stop-Process -Name "Kuro" -Force -ErrorAction SilentlyContinue
Stop-Process -Name "kuro" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Invoke-WebRequest -Uri $ReleaseUrl -OutFile $ExePath -UseBasicParsing

# Create Start Menu shortcut
$StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Kuro.lnk"
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($StartMenu)
$Shortcut.TargetPath = $ExePath
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "Kuro — Native Rust Dynamic Notch for Windows 11"
$Shortcut.Save()

# Register Run on Windows Startup (toggleable anytime inside Kuro Settings & Tray)
$RunKey = "HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"
Set-ItemProperty -Path $RunKey -Name "Kuro" -Value "`"$ExePath`""

# Register Add/Remove Programs uninstall entry
$UninstKey = "HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Kuro"
New-Item -Path $UninstKey -Force | Out-Null
Set-ItemProperty -Path $UninstKey -Name "DisplayName" -Value "Kuro Dynamic Notch"
Set-ItemProperty -Path $UninstKey -Name "DisplayVersion" -Value "0.2.0"
Set-ItemProperty -Path $UninstKey -Name "Publisher" -Value "ProbotisOP"
Set-ItemProperty -Path $UninstKey -Name "InstallLocation" -Value $InstallDir
Set-ItemProperty -Path $UninstKey -Name "DisplayIcon" -Value $ExePath
Set-ItemProperty -Path $UninstKey -Name "UninstallString" -Value "powershell -NoProfile -ExecutionPolicy Bypass -Command `"Stop-Process -Name Kuro -Force -ErrorAction SilentlyContinue; Remove-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run' -Name Kuro -ErrorAction SilentlyContinue; Remove-Item '$StartMenu' -Force -ErrorAction SilentlyContinue; Remove-Item '$InstallDir' -Recurse -Force -ErrorAction SilentlyContinue; Remove-Item '$UninstKey' -Recurse -Force -ErrorAction SilentlyContinue`""

Write-Host "  Installed Kuro.exe + Start Menu shortcut + Run on Startup." -ForegroundColor Green
Write-Host "  Launching Kuro..." -ForegroundColor Cyan
Start-Process explorer.exe -ArgumentList "`"$ExePath`""
Write-Host "  Done! Look at the top of your screen (or press Ctrl+Alt+Space)." -ForegroundColor White
Write-Host ""
