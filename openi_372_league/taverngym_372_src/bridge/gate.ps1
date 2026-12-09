# Card BB regression gate, one command: build the bridge (offline) and run gate.py.
# usage: powershell -ExecutionPolicy Bypass -File bridge\gate.ps1 [gate.py args...]   (summary: bridge\gate-out\summary.json)
# Default dataset 309_h9 (3450 both-runnable): pass = Brier all <= tg-base-1 baseline 0.2520 + 0.005 = 0.2570,
# deterministic rerun. --dataset 166_h9: the first 166 games (baseline 0.2387, threshold 0.2437).
$ErrorActionPreference = 'Stop'
$env:TEMP='D:\user\tmp'; $env:TMP='D:\user\tmp'
$env:RUSTUP_HOME='D:\user\tools\rust\rustup'; $env:CARGO_HOME='D:\user\tools\rust\cargo'
$env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-gnu'
$env:Path='D:\user\tools\rust\cargo\bin;' + $env:Path
$env:PYTHONIOENCODING='utf-8'
Set-Location $PSScriptRoot
cmd /c "cargo build --release --offline -j 8 2>&1"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& 'D:\user\tools\envs\tavern\python.exe' -I "$PSScriptRoot\gate.py" @args
exit $LASTEXITCODE
