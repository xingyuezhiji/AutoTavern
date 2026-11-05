#!/usr/bin/env python3
"""Bot-only PPO entry for Ascend NPU.

This mirrors train_bot_ppo_openi.py, but targets an Ascend/CANN image instead
of the MetaX/MACA image.  It keeps the same 18M warm start and PPO settings.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, ".")

# Ascend images normally expose CANN through /usr/local/Ascend.  Keep the
# discovery best-effort so an image with CANN already on PATH still works.
ascend_root = Path("/usr/local/Ascend")
if ascend_root.is_dir():
    for toolkit in sorted(ascend_root.glob("ascend-toolkit/*")):
        for subdir in ("bin", "python/site-packages"):
            path = toolkit / subdir
            if path.is_dir() and str(path) not in os.environ["PATH"].split(os.pathsep):
                os.environ["PATH"] = str(path) + os.pathsep + os.environ["PATH"]
    for libdir in (ascend_root / "driver" / "lib64", ascend_root / "ascend-toolkit" / "latest" / "lib64"):
        if libdir.is_dir():
            os.environ["LD_LIBRARY_PATH"] = str(libdir) + os.pathsep + os.environ.get("LD_LIBRARY_PATH", "")

os.environ.setdefault("TAVERN_ACCEPT_STALE_SIM", "1")
os.environ["TAVERN_ACCELERATOR"] = "ascend"

# torch_npu must be imported before ppo_league imports torch.
try:
    import torch_npu  # noqa: F401
except Exception as exc:
    raise RuntimeError("torch_npu is unavailable; this entry requires an Ascend/CANN image") from exc

import train_league_board_metax as tlm


def ascend_environment(threads=None):
    threads = str(threads or os.environ.get("TAVERN_LEAGUE_THREADS", "8"))
    for variable in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS",
                     "NUMEXPR_NUM_THREADS", "VECLIB_MAXIMUM_THREADS"):
        os.environ[variable] = threads
    os.environ["TAVERN_ACCELERATOR"] = "ascend"
    return threads


tlm.metax_environment = ascend_environment

import train_gpu_fresh


def ascend_gpu_preflight():
    probe = """
import faulthandler, json, os, socket, torch
faulthandler.enable()
faulthandler.dump_traceback_later(30, repeat=True)
try:
    import torch_npu
except Exception as exc:
    raise RuntimeError(f"torch_npu unavailable: {exc}")
print(json.dumps({"event":"gpu_preflight","host":socket.gethostname(),
 "torch":torch.__version__,"torch_path":torch.__file__,
 "npu_available":torch.npu.is_available()}), flush=True)
if not torch.npu.is_available():
    raise RuntimeError("NPU unavailable; CPU training prohibited")
torch.npu.set_device(0)
name = torch.npu.get_device_name(0)
print("NPU allocation device: " + name, flush=True)
if "ascend" not in name.lower() and "910" not in name.lower():
    raise RuntimeError("Allocated device does not match Ascend: " + name)
print("NPU allocation: empty tensor", flush=True)
x = torch.empty(1, device="npu")
print("NPU allocation: fill tensor", flush=True)
x.fill_(1)
print("NPU allocation: synchronize", flush=True)
torch.npu.synchronize()
assert x.item() == 1
print("NPU allocation passed", flush=True)
"""
    child = subprocess.Popen([sys.executable, "-u", "-c", probe], start_new_session=True)
    try:
        result = child.wait(timeout=300)
    except subprocess.TimeoutExpired:
        child.kill()
        raise RuntimeError("NPU allocation timed out after 300s; no training started")
    if result:
        raise RuntimeError(f"NPU allocation failed ({result}); no training started")


train_gpu_fresh.gpu_preflight = ascend_gpu_preflight

from train_league_board_metax import DEFAULTS, main as original_main

DEFAULTS.update({
    "run-name": "bot_ppo_18m_ascend_20261105",
    "seed": "20261105",
    "device": "npu",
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
