#!/usr/bin/env python3
"""Bot-only PPO entry for ILUVATAR BI-V100 (CoreX).

This mirrors train_bot_ppo_openi.py, but uses the BI-V100/CoreX runtime instead
of the MetaX/MACA runtime.  The MetaX entry cannot run on BI-V100, and the
vendor-torch BI-V100 entry is intentionally CPU-only because torch.cuda.init()
hangs with that driver/torch combination.
"""
import os
import sys
from pathlib import Path

sys.path.insert(0, ".")

corex_roots = sorted(Path("/usr/local").glob("corex*"))
corex_bin = None
for root in corex_roots:
    candidate = root / "bin"
    if candidate.is_dir():
        corex_bin = candidate
        break
if corex_bin is None or not any(
    (corex_bin / name).is_file() for name in ("ix-smi", "ixsmi")
):
    raise RuntimeError("CoreX device utility unavailable; refuse a different accelerator")
os.environ["PATH"] = str(corex_bin) + os.pathsep + os.environ["PATH"]
os.environ["TAVERN_ACCELERATOR"] = "iluvatar"

# taverngym must use the repository's exact card catalog.
os.environ.setdefault("TAVERN_ACCEPT_STALE_SIM", "1")

import train_league_board_metax as tlm


def iluvatar_environment(threads=None):
    threads = str(threads or os.environ.get("TAVERN_LEAGUE_THREADS", "8"))
    for variable in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS",
                     "NUMEXPR_NUM_THREADS", "VECLIB_MAXIMUM_THREADS"):
        os.environ[variable] = threads
    os.environ["TAVERN_ACCELERATOR"] = "iluvatar"
    return threads


tlm.metax_environment = iluvatar_environment

# BI-V100/CoreX cold context initialization can take several minutes.
# Keep a bounded probe, but allow more than the generic 180s timeout.
import subprocess
import sys

import train_gpu_fresh


def iluvatar_gpu_preflight():
    accelerator = os.getenv("TAVERN_ACCELERATOR", "iluvatar")
    utilities = {"iluvatar": ("ix-smi", "ixsmi")}.get(accelerator, ("ix-smi", "ixsmi"))
    for executable in utilities:
        command = __import__("shutil").which(executable)
        if command:
            subprocess.run([command], timeout=15, check=False)

    os.environ.setdefault("PYTORCH_CUDA_ALLOC_CONF", "max_split_size_mb:128")
    probe = """
import faulthandler, json, os, socket, torch
faulthandler.enable()
faulthandler.dump_traceback_later(30, repeat=True)
print(json.dumps({"event":"gpu_preflight","host":socket.gethostname(),
 "torch":torch.__version__,"torch_path":torch.__file__,
 "cuda_visible":os.getenv("CUDA_VISIBLE_DEVICES")}), flush=True)
if not torch.cuda.is_available():
    raise RuntimeError("GPU unavailable; CPU training prohibited")
torch.cuda.set_device(0)
print("GPU allocation device: " + torch.cuda.get_device_name(0), flush=True)
expected = "iluvatar"
if expected not in torch.cuda.get_device_name(0).lower():
    raise RuntimeError("Allocated GPU does not match BI-V100/CoreX")
print("GPU allocation: empty tensor", flush=True)
x = torch.empty(1, device="cuda")
print("GPU allocation: fill tensor", flush=True)
x.fill_(1)
print("GPU allocation: synchronize", flush=True)
torch.cuda.synchronize()
assert x.item() == 1
print("GPU allocation passed", flush=True)
"""
    child = subprocess.Popen([sys.executable, "-u", "-c", probe], start_new_session=True)
    try:
        result = child.wait(timeout=600)
    except subprocess.TimeoutExpired:
        child.kill()
        raise RuntimeError("GPU allocation timed out after 600s; no training started")
    if result:
        raise RuntimeError(f"GPU preflight failed ({result}); no training started")


train_gpu_fresh.gpu_preflight = iluvatar_gpu_preflight

from train_league_board_metax import DEFAULTS, main as original_main

DEFAULTS.update({
    "run-name": "bot_ppo_18m_biv100_20261105",
    "seed": "20261105",
    "device": "cuda",
    "require-gpu": "1",
    "compress": "0",
    "rounds": "300",
    "early-stop-rounds": "75",
    "games": "16",
    "mix": "bot:0.85,guided:0.15",
    "eval-mix": "bot:0.9,guided:0.1",
    "eval-every": "25",
    "eval-games": "64",
    "library": "",
    "library-min-mix": "0",
    "fixed-ladder-band": "0",
    "hp-guard-coef": "0.75",
    "core-coef": "4.0",
    "first-bonus": "4.5",
    "second-bonus": "1.0",
    "core-turn-bonus-coef": "1.0",
    "ladder-coef": "1.0",
    "board-coef": "0.3",
    "stray-coef": "0.1",
    "target-top4": "0.5",
    "lr": "6e-6",
    "ppo-epochs": "1",
    "init-kl": "0.1",
    "snapshot-every": "50",
    "max-snapshots": "4",
    "threads": "8",
    "guide-coef": "0.7",
    "clip": "0.2",
    "grad-clip": "1.0",
    "gae-lambda": "0.995",
    "kl-stop": "0.05",
    "entropy-coef": "0.002",
})

if __name__ == "__main__":
    original_main()
