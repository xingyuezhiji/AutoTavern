#!/usr/bin/env python3
"""MetaX C500 entry for the board-reward PPO league (ppo_league.py).

OpenI passes the template run parameters as ``--key value`` pairs; anything the
template omits falls back to DEFAULTS below. The run is CPU-default because the
league is environment-stepping bound, the warm start is a 3M MLP, and a MACA
context probe can stall the whole task. Set TAVERN_LEAGUE_DEVICE=cuda to use the
accelerator and the train_gpu_fresh preflight.

The attached model must contain exactly one tavern_bc_policy.pt (warm start) and
one opponent_pool.json (frozen opponent manifest).
"""
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent
ENTRY_ONLY = {"run-name"}
DEFAULTS = {
    "rounds": "120",
    "games": "24",
    "board-coef": "0.6",
    "board-soft": "1",
    "top4-bonus": "0.5",
    "mix": "bot:0.25,end:0.05,bc3m:0.15,guided:0.15,snap:0.2,frozen:0.2",
    "eval-mix": "bot:0.35,end:0.05,bc3m:0.3,guided:0.3",
    "eval-games": "64",
    "eval-every": "10",
    "eval-seed": "500000",
    "snapshot-every": "10",
    "max-snapshots": "6",
    "ppo-epochs": "2",
    "batch-size": "512",
    "lr": "1e-5",
    "entropy-coef": "0.002",
    "target-top4": "0.0",
    "seed": "20261103",
    "threads": "8",
    "run-name": "league_board_stage2",
}
FLAGS = {"resume"}
TRAINER_FLAGS = {
    "checkpoint", "seed", "top4-bonus", "no-guided-opponent", "pool-snapshots",
    "stat-500", "stat-1000", "beetle-min", "poison-min",
    "resume", "rounds", "games", "mix", "eval-mix",
    "eval-games", "eval-every", "eval-seed", "target-top4", "snapshot-every",
    "max-snapshots", "ppo-epochs", "batch-size", "lr", "entropy-coef", "gae-lambda",
    "clip", "grad-clip", "kl-stop", "init-kl", "board-coef", "board-soft",
}
# device/threads/init/out/pool-manifest are owned by this entry, never forwarded.



def parse_pairs(argv):
    """OpenI hands ``--key value`` pairs; valueless keys are boolean flags."""
    params, i = {}, 0
    while i < len(argv):
        token = argv[i]
        if not token.startswith("--"):
            raise ValueError(f"unexpected argument {token!r}; use --key value")
        key = token[2:].split("=", 1)[0]
        if "=" in token:
            params[key] = token.split("=", 1)[1]
        elif i + 1 < len(argv) and not argv[i + 1].startswith("--"):
            params[key] = argv[i + 1]
            i += 1
        else:
            # Valueless keys are boolean; unknown ones are reported and dropped below.
            params[key] = "1"
        i += 1
    return params


def metax_environment(threads=None):
    maca = Path(os.environ.get("MACA_PATH", "/opt/maca"))
    if not maca.is_dir():
        raise RuntimeError("MACA runtime directory unavailable")
    os.environ.setdefault("MACA_PATH", str(maca))
    os.environ["PATH"] = str(maca / "bin") + os.pathsep + os.environ["PATH"]
    if not shutil.which("mx-smi"):
        raise RuntimeError("MetaX device utility unavailable; refuse a different accelerator")
    os.environ["TAVERN_ACCELERATOR"] = "metax"
    subprocess.run(["mx-smi"], timeout=20, check=False)
    threads = str(threads or os.environ.get("TAVERN_LEAGUE_THREADS", "8"))
    for variable in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS",
                     "NUMEXPR_NUM_THREADS", "VECLIB_MAXIMUM_THREADS"):
        os.environ[variable] = threads
    return threads


def openi_paths(run_name):
    from c2net.context import prepare, upload_output

    ctx = prepare()
    model_root = getattr(ctx, "pretrain_model_path", None)
    if not model_root:
        raise ValueError("an attached model with tavern_bc_policy.pt is required")
    init = list(Path(model_root).rglob("tavern_bc_policy.pt"))
    if len(init) != 1:
        raise ValueError("attached model must contain exactly one tavern_bc_policy.pt")
    manifests = list(Path(model_root).rglob("opponent_pool.json"))
    if len(manifests) != 1:
        raise ValueError("attached model must contain exactly one opponent_pool.json")
    output = (Path(ctx.output_path).resolve() / run_name)
    output.mkdir(parents=True, exist_ok=True)
    os.environ["TAVERN_PRETRAIN_MODEL_DIR"] = str(model_root)
    return str(init[0]), str(manifests[0]), output, upload_output


def run(command):
    print("+ " + " ".join(command), flush=True)
    subprocess.run(command, cwd=REPO_ROOT, check=True)


def main():
    params = {**DEFAULTS, **parse_pairs(sys.argv[1:])}
    run_name = params.pop("run-name")
    threads = metax_environment(params.pop("threads", None))
    device = os.environ.get("TAVERN_LEAGUE_DEVICE", "cpu")
    if device != "cpu":
        from train_gpu_fresh import gpu_preflight

        gpu_preflight()

    init, manifest, output, upload = openi_paths(run_name)
    forwarded = []
    for key, value in params.items():
        if key not in TRAINER_FLAGS:
            print(f"[entry] ignoring template parameter --{key}={value}", flush=True)
            continue
        if key in FLAGS:
            if str(value).lower() not in {"0", "false", "no", "off", ""}:
                forwarded.append(f"--{key}")
            continue
        forwarded += [f"--{key}", value]

    run([sys.executable, "-u", "-c",
         "import sys; sys.path.insert(0, sys.argv[1]);"
         "import train; train.install_environment()", str(REPO_ROOT)])
    run([sys.executable, "-u", "ppo_league.py", "train",
         "--init", init, "--pool-manifest", manifest, "--out", str(output),
         "--device", device, "--threads", threads, *forwarded])

    best = output / "best.pt"
    if best.is_file():
        run([sys.executable, "-u", "ppo_league.py", "eval",
             "--checkpoint", str(best), "--games", "128",
             "--eval-mix", "bot:0.35,end:0.05,bc3m:0.3,guided:0.3",
             "--device", device, "--threads", threads,
             "--out", str(output / "best_eval.json")])
        shutil.copyfile(best, output / "tavern_league_board_best.pt")
    metrics = json.loads((output / "metrics.json").read_text())
    print(f"league rounds completed={metrics.get('rounds_completed')}", flush=True)
    if upload is not None:
        upload()
        print("C2Net output upload returned", flush=True)


if __name__ == "__main__":
    main()
