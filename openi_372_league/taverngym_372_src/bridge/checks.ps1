# Full quality gate for the fork, one command (card BB / BC). Run from anywhere:
#   powershell -ExecutionPolicy Bypass -File bridge\checks.ps1 [-NoFuzz] [-NoGate]
# Steps (each must exit 0): fmt check; clippy in both forms (lib only, debug: the form that
# catches lib lints the all-targets run in the bridge workspace missed; and release
# --all-targets: upstream CI); clippy of the bridge; cargo test; fuzz 6 configs x 2000 games;
# bridge gate.ps1 (Brier threshold, determinism). See bridge\GATE.md.
param([switch]$NoFuzz, [switch]$NoGate)
$env:TEMP='D:\user\tmp'; $env:TMP='D:\user\tmp'
$env:RUSTUP_HOME='D:\user\tools\rust\rustup'; $env:CARGO_HOME='D:\user\tools\rust\cargo'
$env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-gnu'
$env:Path='D:\user\tools\rust\cargo\bin;' + $env:Path
$root = Split-Path $PSScriptRoot -Parent
$failed = @()
function Step($name, $dir, $cmd) {
    Set-Location $dir
    $t = Get-Date
    cmd /c "$cmd 2>&1" | Select-Object -Last 3 | ForEach-Object { "  $_" }
    $code = $LASTEXITCODE
    "$name exit=$code secs=$([int]((Get-Date) - $t).TotalSeconds)"
    if ($code -ne 0) { $script:failed += $name }
}
$tg = "$root\crates\taverngym"
Step 'fmt' $root 'cargo fmt --all --check'
Step 'fmt-bridge' "$root\bridge" 'cargo fmt --all --check'
Step 'clippy-lib' $tg 'cargo clippy --offline -j 8 -p taverngym -- -D warnings'
Step 'clippy-all-targets' $tg 'cargo clippy --offline -j 8 --release -p taverngym --all-targets -- -D warnings'
Step 'clippy-bridge' "$root\bridge" 'cargo clippy --offline -j 8 --release --all-targets -- -D warnings'
Step 'test' $tg 'cargo test --offline -j 8 --release -p taverngym --no-fail-fast -- --test-threads=8'
if (-not $NoFuzz) { Step 'fuzz' $tg 'cargo run --offline -j 8 --release -p taverngym --example fuzz -- 2000' }
if (-not $NoGate) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File "$root\bridge\gate.ps1" 2>&1 | Select-Object -Last 2 | ForEach-Object { "  $_" }
    "gate exit=$LASTEXITCODE"
    if ($LASTEXITCODE -ne 0) { $failed += 'gate' }
}
if ($failed.Count) { "FAILED: $($failed -join ', ')"; exit 1 }
'ALL PASS'
