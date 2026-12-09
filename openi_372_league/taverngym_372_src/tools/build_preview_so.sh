#!/usr/bin/env bash
# Build the platform engine module (_core.abi3.so) of the current commit, like the platform's
# 9eb7b47 build (maturin build --release --locked), at 4 jobs + nice 19 next to training.
# Output: dist/preview/<commit>/_core.abi3.so (+ wheel, sha256).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH=/root/.cargo/bin:$PATH CARGO_BUILD_JOBS=4
C=$(git rev-parse --short HEAD); git diff --quiet HEAD -- crates tools || C="$C-dirty"
OUT=dist/preview/$C; rm -rf "$OUT"; mkdir -p "$OUT"
nice -n 19 /mnt/d/user/tools/wsl/venv-tavern/bin/maturin build --release --locked -o "$OUT" >"$OUT/build.log" 2>&1
W=$(ls "$OUT"/*.whl); (cd "$OUT" && python3 -c "import zipfile,sys;z=zipfile.ZipFile(sys.argv[1]);open('_core.abi3.so','wb').write(z.read('taverngym/_core.abi3.so'))" "$(basename "$W")")
mkdir -p "$OUT/check" && (cd "$OUT/check" && python3 -c "import zipfile,sys;zipfile.ZipFile(sys.argv[1]).extractall('.')" "../$(basename "$W")")
PYTHONPATH="$OUT/check" /mnt/d/user/tools/wsl/venv-tavern/bin/python -I -c "import sys;sys.path.insert(0,'$OUT/check');import taverngym,taverngym._core as c;print('import ok', taverngym.__file__)"
rm -rf "$OUT/check"
sha256sum "$OUT/_core.abi3.so" | tee "$OUT/sha256.txt"
echo "$OUT"
