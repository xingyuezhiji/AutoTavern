#!/usr/bin/env python3
"""Fast bot-only PPO entry (OpenI, MetaX C500).

Why this exists: the ladder run spends most of its wall clock stepping the
10k+ real-board library (sync_library_seat per turn) and evaluating it. For a
quick decision/comp refresh it is enough to play the engine's own bots, which
keeps the composition reward but drops the library overhead.

What still teaches "T0/T1 lineups" without the library:
- core_coef / core_turn_bonus_coef pay the published HSReplay core pieces every
  turn (Mechs, Murlocs, Demons, Eternal Knights, ... the same comps the four
  10k-MMR replay extracts played).
- board_coef / stray_coef keep sized, comp-aligned boards above stat piles.
- ladder_coef tracks the per-turn 10k+ board totals.
- hp_guard keeps the mid-game health line that the replay review flagged.

The warm start is the r40 leader pinned under warmstart/, so decisions and
card evaluation carry over from the ladder run instead of restarting from BC.
"""
import os
import sys

sys.path.insert(0, ".")
# The 37.0.2 rebuild needs a full Rust toolchain download inside the job.
os.environ.setdefault("TAVERN_ACCEPT_STALE_SIM", "1")
from train_league_board_metax import DEFAULTS, main as original_main  # noqa: E402

DEFAULTS.update({
    "run-name": "bot_ppo_r200_20261105",
    "seed": "20261105",
    "device": "metax",
    "require-gpu": "1",
    "compress": "0",
    "rounds": "300",
    "early-stop-rounds": "75",
    "games": "16",
    "mix": "bot:0.85,guided:0.15",
    "eval-mix": "bot:0.9,guided:0.1",
    "eval-every": "25",
    "eval-games": "64",
    # Bot-only: no library means no board injection and no library rebuild.
    "library": "",
    "library-min-mix": "0",
    "fixed-ladder-band": "0",
    "hp-guard-coef": "0.5",
    "core-coef": "3.5",
    "first-bonus": "4.5",
    "second-bonus": "1.0",
    "core-turn-bonus-coef": "0.7",
    "ladder-coef": "1.0",
    "board-coef": "0.3",
    "stray-coef": "0.1",
    "target-top4": "0.5",
    "lr": "6e-6",
    "ppo-epochs": "2",
    # 20261105: round 1-16 showed the policy drifting away from the r40 warm
    # start (top4 0.94 -> 0.44, loss spikes to 0.42). The default init-kl 0.02
    # was too weak; the paper's 0.1 anchor plus a lower lr keeps the strong
    # initialization while still learning.
    "init-kl": "0.1",
    "snapshot-every": "50",
    "max-snapshots": "4",
    "threads": "16",
})

if __name__ == "__main__":
    original_main()
