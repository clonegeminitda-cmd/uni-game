$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Dist = Join-Path $Root "dist"
Push-Location $Root
try {

if (Test-Path "$env:LOCALAPPDATA\Rust175\bin") {
    $env:PATH = "$env:LOCALAPPDATA\Rust175\bin;$env:LOCALAPPDATA\Rust175\lib\rustlib\x86_64-pc-windows-gnu\bin;$env:PATH"
}

Write-Host "=== 1. Running full workspace unit & integration tests ===" -ForegroundColor Cyan
cargo test --manifest-path (Join-Path $Root "Cargo.toml") --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

Write-Host "`n=== 2. Building Windows 7 SP1+ Standalone Release ===" -ForegroundColor Cyan
cargo build --manifest-path (Join-Path $Root "Cargo.toml") -p vietime-windows --release
if ($LASTEXITCODE -ne 0) { throw "Windows build failed" }

$WinDist = Join-Path $Dist "windows"
New-Item -ItemType Directory -Force -Path $WinDist | Out-Null
Copy-Item (Join-Path $Root "target\release\vietime-windows.exe") (Join-Path $WinDist "vietime-windows.exe") -Force
Copy-Item (Join-Path $Root "packaging\windows\*") $WinDist -Force
python (Join-Path $Root "scripts\embed_manifest.py") (Join-Path $WinDist "vietime-windows.exe")
if ($LASTEXITCODE -ne 0) { throw "Manifest embedding failed" }

Write-Host "`n=== 3. Verifying Windows 7 SP1 PE Compatibility & Live Self-Test ===" -ForegroundColor Cyan
python (Join-Path $Root "scripts\verify_win7_pe.py") (Join-Path $WinDist "vietime-windows.exe")
if ($LASTEXITCODE -ne 0) { throw "PE Win7 verification failed" }
& (Join-Path $WinDist "vietime-windows.exe") --self-test
if ($LASTEXITCODE -ne 0) { throw "Windows self-test failed with code $LASTEXITCODE" }
Write-Host "[OK] Live Windows hook + context monitor + tray self-test passed (exit 0)." -ForegroundColor Green

Write-Host "`n=== 4. Cross-Compiling Static Linux Editions (x86_64-unknown-linux-musl) ===" -ForegroundColor Cyan
cargo build --manifest-path (Join-Path $Root "Cargo.toml") --target x86_64-unknown-linux-musl --release -p vietime-linux-ibus -p vietime-linux-evdev -p vietime-ffi
if ($LASTEXITCODE -ne 0) { throw "Linux cross-build failed" }

$IbusDist = Join-Path $Dist "linux-ibus"
$EvdevDist = Join-Path $Dist "linux-evdev"
$FcitxDist = Join-Path $Dist "linux-fcitx5"
New-Item -ItemType Directory -Force -Path $IbusDist, $EvdevDist, $FcitxDist | Out-Null

$LinuxTarget = Join-Path $Root "target\x86_64-unknown-linux-musl\release"
Copy-Item (Join-Path $LinuxTarget "vietime-linux-ibus") $IbusDist -Force
Copy-Item (Join-Path $Root "packaging\linux-ibus\*") $IbusDist -Force

Copy-Item (Join-Path $LinuxTarget "vietime-linux-evdev") $EvdevDist -Force
Copy-Item (Join-Path $Root "packaging\linux-evdev\*") $EvdevDist -Force

Copy-Item (Join-Path $LinuxTarget "libvietime_ffi.a") $FcitxDist -Force
Copy-Item (Join-Path $Root "crates\vietime-ffi\include\vietime_ffi.h") $FcitxDist -Force
Copy-Item (Join-Path $Root "packaging\linux-fcitx5\*") $FcitxDist -Force

Write-Host "`n=== 5. Verifying Linux ELF64 Static Binaries ===" -ForegroundColor Cyan
python (Join-Path $Root "scripts\verify_linux_elf.py") (Join-Path $IbusDist "vietime-linux-ibus") (Join-Path $EvdevDist "vietime-linux-evdev")
if ($LASTEXITCODE -ne 0) { throw "Linux ELF verification failed" }

Write-Host "`n=== 6. Final Release Tree ===" -ForegroundColor Cyan
Get-ChildItem -Path $Dist -Recurse -File | ForEach-Object {
    "{0} ({1:N0} bytes)" -f $_.FullName.Substring($Dist.Length + 1), $_.Length
}
Write-Host "`nAll Windows & Linux editions verified and packaged in: $Dist" -ForegroundColor Green
} finally {
    Pop-Location
}
