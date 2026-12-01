$ErrorActionPreference = 'Stop'

$Version = 'v0.1.0'
$Url = "https://github.com/kgoutham745/nl-terminal/releases/download/$Version/nlterm-$Version-windows-x86_64.exe"
$ExpectedSha256 = '3ab5bee265dfe83af910c84e30d17cc746a108a2e59a75f69eb9cd543a5296f7'

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\nlterm'
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$TempExe = Join-Path $env:TEMP "nlterm-$Version.exe"
$TargetExe = Join-Path $InstallDir 'nlterm.exe'

Write-Host "Downloading NL-Terminal ($Version) for Windows..." -ForegroundColor Cyan
Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $TempExe

$ActualSha256 = (Get-FileHash -Path $TempExe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($ActualSha256 -ne $ExpectedSha256) {
    Remove-Item -Force $TempExe -ErrorAction SilentlyContinue
    throw "SHA256 mismatch! Expected $ExpectedSha256, got $ActualSha256"
}

Move-Item -Force $TempExe $TargetExe

$UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$Segments = @()
if ($UserPath) {
    $Segments = $UserPath -split ';' | Where-Object { $_ -and $_.Trim() -ne '' }
}
if ($Segments -notcontains $InstallDir) {
    $NewPath = ($Segments + $InstallDir) -join ';'
    [Environment]::SetEnvironmentVariable('Path', $NewPath, 'User')
    Write-Host "Added $InstallDir to your User PATH." -ForegroundColor Green
}

if (($env:Path -split ';') -notcontains $InstallDir) {
    $env:Path = "$env:Path;$InstallDir"
}

Write-Host "Installed nlterm to $TargetExe" -ForegroundColor Green
Write-Host "Run 'nlterm --setup' to configure your AI provider, model, and API key." -ForegroundColor Yellow
