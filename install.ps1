$ErrorActionPreference = "Stop"

$Repo = "nhridoy/Kothon"
$Version = if ($env:KOTHON_VERSION) { $env:KOTHON_VERSION } else { "0.1.2" }
$Tag = "v$Version"

$Arch = $env:PROCESSOR_ARCHITECTURE
if ($Arch -eq "ARM64") {
    $AssetArch = "arm64"
} elseif ($Arch -eq "AMD64") {
    $AssetArch = "x86_64"
} else {
    throw "Unsupported CPU architecture: $Arch"
}

$UninstallKey = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*"
$Installed = Get-ItemProperty $UninstallKey -ErrorAction SilentlyContinue |
    Where-Object { $_.DisplayName -like "Kothon*" } |
    Select-Object -First 1

if ($Installed) {
    if ($Installed.DisplayVersion -eq $Version) {
        Write-Host "Kothon $Version is already installed."
        exit 0
    }
    $answer = Read-Host "Kothon $($Installed.DisplayVersion) is installed. Update to $Version? [y/N]"
    if ($answer -notmatch "^[yY]") {
        Write-Host "Update skipped."
        exit 0
    }
}

$Asset = "Kothon-$Version-windows-$AssetArch-setup.exe"
$Url = "https://github.com/$Repo/releases/download/$Tag/$Asset"
$Temp = Join-Path $env:TEMP $Asset

Write-Host "Downloading $Asset..."
Invoke-WebRequest -Uri $Url -OutFile $Temp

Write-Host "Starting installer..."
Start-Process -FilePath $Temp -Wait
Remove-Item -Force $Temp -ErrorAction SilentlyContinue
Write-Host "Kothon $Version installer finished."
