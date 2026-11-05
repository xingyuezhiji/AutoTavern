#!/usr/bin/env python3
"""OpenI entry for ILUVATAR BI-V100 (standard NVIDIA GPU, no MACA/Metax).

Differences vs train_league_boosted_openi.py:
- skips metax_environment() (no MACA_PATH on this image)
- device = cuda directly
- threads = 30 (BI-V100 has 30 CPU cores)
"""
import os
import sys

sys.path.insert(0, ".")

# Import the board training module but monkey-patch the metax check.
import train_league_board_metax as tlm


def _fake_metax_environment(threads=None):
    """BI-V100: skip MACA check, just set thread counts."""
    threads = str(threads or os.environ.get("TAVERN_LEAGUE_THREADS", "30"))
    for v in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS",
              "NUMEXPR_NUM_THREADS", "VECLIB_MAXIMUM_THREADS"):
        os.environ[v] = threads
    return threads


tlm.metax_environment = _fake_metax_environment

# BI-V100: skip GPU preflight (Iluvatar torch init is slow, preflight times out)
import train_gpu_fresh
train_gpu_fresh.gpu_preflight = lambda: None

# Warm up CUDA before training starts (Iluvatar driver init takes 60-90s,
# training stalls silently if we let it happen mid-rollout).
import torch
print("[biv100] warming up CUDA...", flush=True)
torch.cuda.init()
_x = torch.empty(1, device="cuda")
_x.fill_(1)
torch.cuda.synchronize()
assert _x.item() == 1
print(f"[biv100] CUDA ready: {torch.cuda.get_device_name(0)}", flush=True)

from train_league_board_metax import DEFAULTS, main as original_main

DEFAULTS.update({
    "run-name": "ladder_biv100_r300_20261105",
    "seed": "20261105",
    "device": "cuda",
    "require-gpu": "1",
    "compress": "0",
    "rounds": "300",
    "games": "32",
    "threads": "30",
    "hp-guard-coef": "0.5",
    "fixed-ladder-band": "1",
    "core-coef": "3.5",
    "first-bonus": "4.5",
    "core-turn-bonus-coef": "0.7",
    "ladder-coef": "1.5",
    "target-top4": "0.55",
    "library": "real_games/opponent_library_12k.jsonl",
    "library-difficulty": "0.75",
    "library-difficulty-min": "0.7",
    "library-difficulty-max": "1.2",
    "library-min-mix": "0.7",
    "board-coef": "0.3",
    "stray-coef": "0.1",
    "lr": "1e-5",
    "ppo-epochs": "3",
    "eval-every": "20",
    "early-stop-rounds": "100",
    "mix": "bot:0.45,end:0.05,bc3m:0.08,guided:0.15,lib:0.27",
    "eval-mix": "bot:0.45,end:0.05,bc3m:0.08,guided:0.15,lib:0.27",
})

if __name__ == "__main__":
    original_main()
