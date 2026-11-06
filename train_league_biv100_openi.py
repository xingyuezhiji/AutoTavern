#!/usr/bin/env python3
"""OpenI entry for ILUVATAR BI-V100.

BI-V100's Iluvatar driver is incompatible with the vendor torch 2.1 build:
torch.cuda.init() hangs for 10+ minutes.  We run on CPU instead - the 3M MLP
is tiny, and taverngym (the bottleneck) is already CPU-bound.
"""
import os
import sys

# Skip 20-min Rust rebuild: use the vendor taverngym wheel pre-installed in
# the OpenI image.  New 37.0.2 cards are unavailable, but the 12k library only
# uses cards present in the 36.6.3 wheel.
os.environ.setdefault("TAVERN_ACCEPT_STALE_SIM", "1")

sys.path.insert(0, ".")

import train_league_board_metax as tlm


def _fake_metax_environment(threads=None):
    threads = str(threads or os.environ.get("TAVERN_LEAGUE_THREADS", "30"))
    for v in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS",
              "NUMEXPR_NUM_THREADS", "VECLIB_MAXIMUM_THREADS"):
        os.environ[v] = threads
    return threads


tlm.metax_environment = _fake_metax_environment

# Skip GPU preflight entirely.
import train_gpu_fresh
train_gpu_fresh.gpu_preflight = lambda: None

from train_league_board_metax import DEFAULTS, main as original_main

DEFAULTS.update({
    "run-name": "ladder_biv100_r300_20261105",
    "seed": "20261105",
    "device": "cpu",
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
