$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$pkgRoot = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'
$winlibsBin = Get-ChildItem $pkgRoot -Directory -Filter 'BrechtSanders.WinLibs.POSIX.MSVCRT*' -ErrorAction SilentlyContinue |
  ForEach-Object { Join-Path $_.FullName 'mingw64\bin' } |
  Where-Object { Test-Path (Join-Path $_ 'gcc.exe') } |
  Select-Object -First 1

if ($winlibsBin -and ($env:PATH -notlike "*$winlibsBin*")) {
  $env:PATH = "$winlibsBin;$env:PATH"
  Write-Host "Added WinLibs to PATH: $winlibsBin"
}

Set-Location $root
npm run tauri build
