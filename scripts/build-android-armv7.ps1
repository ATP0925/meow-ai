param(
    [string]$NdkPath = "C:\Program Files (x86)\Android\AndroidNDK\android-ndk-r27c",
    [string]$AdbPath = "C:\Program Files (x86)\Android\android-sdk\platform-tools\adb.exe",
    [int]$ApiLevel = 28,
    [switch]$Deploy
)

$ErrorActionPreference = "Stop"

$cargoCmd = Get-Command cargo -ErrorAction SilentlyContinue
$cargo = if ($cargoCmd) { $cargoCmd.Source } else { "$env:USERPROFILE\.cargo\bin\cargo.exe" }
$binDir = Join-Path $NdkPath "toolchains\llvm\prebuilt\windows-x86_64\bin"
$linker = Join-Path $binDir "armv7a-linux-androideabi${ApiLevel}-clang.cmd"
$ar = Join-Path $binDir "llvm-ar.exe"
$strip = Join-Path $binDir "llvm-strip.exe"

if (-not (Test-Path $cargo)) { throw "cargo not found: $cargo" }
if (-not (Test-Path $linker)) { throw "NDK clang linker not found: $linker" }

$env:CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER = $linker
$env:AR_armv7_linux_androideabi = $ar
$env:CC_armv7_linux_androideabi = $linker

Write-Host "Building meow-cli for armv7-linux-androideabi (Android API $ApiLevel)..."
& $cargo build --release --target armv7-linux-androideabi --package meow-cli
if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

$outBin = "target\armv7-linux-androideabi\release\meow"
if (-not (Test-Path $outBin)) { throw "Built binary missing: $outBin" }

if (Test-Path $strip) {
    & $strip $outBin
}

$size = (Get-Item $outBin).Length
Write-Host "Built $outBin ($size bytes)"

if ($Deploy) {
    if (-not (Test-Path $AdbPath)) { throw "adb not found: $AdbPath" }
    Write-Host "Deploying to /data/local/tmp/meow..."
    & $AdbPath push $outBin /data/local/tmp/meow
    if ($LASTEXITCODE -ne 0) { throw "adb push failed" }
    & $AdbPath shell "chmod 755 /data/local/tmp/meow && /data/local/tmp/meow doctor"
    if ($LASTEXITCODE -ne 0) { throw "device doctor failed" }
}
