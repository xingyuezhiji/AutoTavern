#!/usr/bin/env python3
"""
Tavern Arena league training entry (OpenI).

20261104b changes vs ladder_hp_r150_20261104:
- device defaults to metax so the C500 GPU is actually used (the previous run
  silently trained on CPU because env vars were placed in CLI args)
- graded library ladder: start at 0.8, closed-loop ramp clipped to [0.7, 1.1]
  (the previous run pinned difficulty at max within a few rounds and the
  learner never saw a win gradient)
- target-top4 0.55 so best.pt is actually reachable and saved
- rounds 500 x games 64 for ~4x the decisions of the previous run
- lr 1e-5, eval every 20 rounds to cut eval overhead
"""
import sys
sys.path.insert(0, '.')
from train_league_board_metax import main as original_main, DEFAULTS

DEFAULTS.update({
    "run-name": "ladder_12k_r500_20261104c",
    "seed": "20261104",
    "device": "metax",
    "rounds": "500",
    "games": "64",
    "fixed-ladder-band": "1",
    "core-coef": "3.5",
    "first-bonus": "4.5",
    "core-turn-bonus-coef": "0.7",
    "ladder-coef": "1.5",
    # 0.55 is reachable in the mixed eval pool; the closed loop then keeps the
    # library near the learner's level instead of pegging it at max.
    "target-top4": "0.55",
    # 12k library: real players at 12000 rating, stronger than the 10k pool.
    # Difficulty starts at 0.75 and ramps up to 1.2 (vs 10k's 0.8->1.1).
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
})

if __name__ == "__main__":
    original_main()
