#!/usr/bin/env python3
"""Bot-only PPO entry for Hygon DCU (DTK/ROCm).

This mirrors train_bot_ppo_openi.py.  DCU exposes a CUDA-compatible runtime
through DTK/ROCm, so the trainer still uses device=cuda.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, ".")

# DTK is usually installed under /opt.  Keep discovery best-effort so an image
# with ROCm/DTK already on PATH still works.
dtk_roots = []
for base in (Path("/opt"), Path("/usr/local")):
    for name in ("dtk", "rocm", "hygon"):
        root = base / name
        if root.is_dir():
            dtk_roots.append(root)

utility = None
for name in ("rocminfo", "rocm-smi", "dcu-smi"):
    utility = shutil.which(name)
    if utility:
        break
if utility is None and not dtk_roots:
    raise RuntimeError("DTK/ROCm device utility unavailable; refuse a different accelerator")

for root in dtk_roots:
    for subdir in ("bin", "lib", "lib64"):
        path = root / subdir
        if path.is_dir() and str(path) not in os.environ["PATH"].split(os.pathsep):
            os.environ["PATH"] = str(path) + os.pathsep + os.environ["PATH"]
    for subdir in ("lib", "lib64"):
        path = root / subdir
        if path.is_dir():
            os.environ["LD_LIBRARY_PATH"] = str(path) + os.pathsep + os.environ.get("LD_LIBRARY_PATH", "")

# Source build from the current repo (includes 37.0.2 cards). If a prebuilt
# whl is present and matches source_hash, train.py will use it and skip the
# Rust build; otherwise it builds from source and auto-saves a new whl.
os.environ["TAVERN_ACCELERATOR"] = "dcu"

import train_league_board_metax as tlm


def dcu_environment(threads=None):
    threads = str(threads or os.environ.get("TAVERN_LEAGUE_THREADS", "8"))
    for variable in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS",
                     "NUMEXPR_NUM_THREADS", "VECLIB_MAXIMUM_THREADS"):
        os.environ[variable] = threads
    os.environ["TAVERN_ACCELERATOR"] = "dcu"
    return threads


tlm.metax_environment = dcu_environment

import train_gpu_fresh


def dcu_gpu_preflight():
    probe = """
import faulthandler, json, os, socket, torch
faulthandler.enable()
faulthandler.dump_traceback_later(30, repeat=True)
print(json.dumps({"event":"gpu_preflight","host":socket.gethostname(),
 "torch":torch.__version__,"torch_path":torch.__file__}), flush=True)
if not torch.cuda.is_available():
    raise RuntimeError("GPU unavailable; CPU training prohibited")
torch.cuda.set_device(0)
print("GPU allocation device: " + torch.cuda.get_device_name(0), flush=True)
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
        result = child.wait(timeout=300)
    except subprocess.TimeoutExpired:
        child.kill()
        raise RuntimeError("GPU allocation timed out after 300s; no training started")
    if result:
        raise RuntimeError(f"GPU allocation failed ({result}); no training started")


train_gpu_fresh.gpu_preflight = dcu_gpu_preflight

from train_league_board_metax import DEFAULTS, main as original_main

DEFAULTS.update({
    "run-name": "bot_ppo_18m_dcu_20261105",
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
    "core-coef": "100.0",
    "first-bonus": "4.5",
    "second-bonus": "1.0",
    "core-turn-bonus-coef": "100.0",
    "ladder-coef": "1.0",
    "board-coef": "0.3",
    "stray-coef": "0.01",
    "target-top4": "0.5",
    "lr": "6e-6",
    "ppo-epochs": "1",
    "init-kl": "0.1",
    "snapshot-every": "50",
    "max-snapshots": "4",
    "threads": "8",
    "guide-coef": "2.5",
    "clip": "0.2",
    "grad-clip": "1.0",
    "gae-lambda": "0.995",
    "kl-stop": "0.05",
    "entropy-coef": "0.002",
    # 29套T0/T1体系 dense reward 配置，对齐当前inference shaping强度
    "t0t1-core-coef": "100.0",
    "t0t1-transition-coef": "6.0",
    "t0t1-locked-coef": "8.0",
    "t0t1-off-comp-penalty": "6.0",
})

if __name__ == "__main__":
    original_main()
