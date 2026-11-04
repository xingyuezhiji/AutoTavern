#!/usr/bin/env python3
"""OpenI entry: build 37.0.2 wheel, then run PPO league training.

Step 1: maturin build the taverngym wheel from source (37.0.2).
Step 2: install the fresh wheel.
Step 3: run ppo_league.py train (same as train_league_board_metax).
"""
import os, subprocess, sys, glob

def run(cmd, **kw):
    print(f"+ {cmd}", flush=True)
    subprocess.run(cmd, shell=True, check=True, **kw)

REPO = "/tmp/code/autotavern"
os.chdir(REPO)

# --- Step 1: install Rust toolchain if missing ---
run("which rustup || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable")
os.environ["PATH"] = os.path.expanduser("~/.cargo/bin") + ":" + os.environ["PATH"]

# --- Step 2: install maturin ---
run("pip install 'maturin>=1.15,<2'")

# --- Step 3: build the wheel ---
run("maturin build --release --features 'pyo3/extension-module' --manifest-path crates/taverngym-py/Cargo.toml --interpreter /opt/conda/bin/python")

# --- Step 4: find and install the fresh wheel ---
wheels = glob.glob("target/wheels/taverngym-*.whl")
assert wheels, f"no wheel built: {glob.glob('target/wheels/*')}"
wheel = sorted(wheels)[-1]
print(f"[wheel] installing: {wheel}", flush=True)
run(f"pip uninstall -y taverngym")
run(f"pip install {wheel}")

# --- Step 5: verify version ---
run("/opt/conda/bin/python -c \"import taverngym; print('version:', taverngym.game_version())\"")

# --- Step 6: run the league training (delegate to the normal entry) ---
sys.path.insert(0, ".")
from train_league_board_metax import main as league_main, DEFAULTS

DEFAULTS.update({
    "run-name": "ladder_3702_r300_20261105",
    "seed": "20261105",
    "device": "metax",
    "rounds": "300",
    "games": "32",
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
})

if __name__ == "__main__":
    league_main()
