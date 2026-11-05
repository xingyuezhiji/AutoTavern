#!/usr/bin/env python3
"""MetaX C500 entry for the board-reward PPO league (ppo_league.py).

OpenI passes the template run parameters as ``--key value`` pairs; anything the
template omits falls back to DEFAULTS below. The run is CPU-default because the
league is environment-stepping bound, the warm start is a 3M MLP, and a MACA
context probe can stall the whole task. Set TAVERN_LEAGUE_DEVICE=cuda to use the
accelerator and the train_gpu_fresh preflight.

The single checkpoint pinned under warmstart/ is the warm start: a model attached
by a copied template is ignored, so the baseline cannot drift silently. Remove
that file to fall back to one checkpoint (tavern_bc_policy.pt or a league export
such as tavern_league_board_best.pt) inside the attached model. An
opponent_pool.json adds frozen opponents; without it the run is self-play plus
the warm-start policies, and the trainer redistributes the 'frozen' mix weight.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent
ENTRY_ONLY = {"run-name", "device", "upload-every", "real-build", "require-gpu"}
DEFAULTS = {
    "rounds": "300",
    "games": "32",
    "device": "cpu",
    "upload-every": "40",
    "library": "real_games/opponent_library.jsonl",
    "library-difficulty": "0.9",
    # Comp-first reward mix. A pure stat pile on low-tier minions is now worth
    # very little (board-coef 0.5 on aligned stats plus stray-coef 0.25 on stray
    # stats), while the HSReplay core term dominates and first place pays double
    # the top4 bonus. This is what pushes the 10k+ ladder seat toward a real
    # composition instead of growing random low-tier minions.
    "board-coef": "0.5",
    "stray-coef": "0.25",
    "board-soft": "1",
    "guide-coef": "0.5",
    "core-coef": "2.8",
    "ladder-coef": "0.25",
    "synth-board": "0",
    "turn-bonus-coef": "0.08",
    "core-turn-bonus-coef": "0.45",
    "commit-coef": "0.6",
    "switch-penalty": "0.3",
    "econ-bonus": "0.4",
    "top4-bonus": "0.4",
    "first-bonus": "3.0",
    "mix": "bot:0.1,end:0.05,bc3m:0.15,guided:0.2,lib:0.5",
    "eval-mix": "bot:0.1,end:0.05,bc3m:0.15,guided:0.2,lib:0.5",
    "eval-games": "96",
    "eval-every": "10",
    "eval-seed": "600000",
    "snapshot-every": "10",
    "max-snapshots": "12",
    "ppo-epochs": "2",
    "batch-size": "512",
    "lr": "4e-6",
    "entropy-coef": "0.003",
    "target-top4": "0.55",
    "library-min-mix": "0.50",
    "real-build": "254477",
    "seed": "20261104",
    "threads": "8",
    "run-name": "ladder_anchor_r300",
}
FLAGS = {"resume", "fixed-ladder-band"}
WARM_START_NAMES = ("tavern_bc_policy.pt", "tavern_league_board_best.pt",
                    "tavern_ppo_final.pt", "best.pt")
TRAINER_FLAGS = {
    "checkpoint", "seed", "top4-bonus", "first-bonus", "second-bonus",
    "no-guided-opponent", "pool-snapshots",
    "stat-500", "stat-1000", "beetle-min", "poison-min",
    "resume", "rounds", "games", "mix", "eval-mix",
    "eval-games", "eval-every", "eval-seed", "early-stop-rounds", "target-top4", "snapshot-every",
    "library-min-mix",
    "max-snapshots", "ppo-epochs", "batch-size", "lr", "entropy-coef", "gae-lambda",
    "clip", "grad-clip", "kl-stop", "init-kl", "board-coef", "stray-coef",
    "board-soft", "guide-coef", "core-coef", "ladder-coef", "library",
    "library-difficulty",
    "library-difficulty-min", "library-difficulty-max",
    "synth-board", "turn-bonus-coef", "core-turn-bonus-coef",
    "fixed-ladder-band", "commit-coef", "switch-penalty", "econ-bonus",
    "hp-guard-coef", "compress",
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


def find_warm_start(model_root):
    """Return one policy checkpoint from an attached model, or None if ambiguous.

    League exports land in a model as tavern_league_board_best.pt while BC exports
    use tavern_bc_policy.pt; both are valid warm starts for the same architecture.
    """
    for name in WARM_START_NAMES:
        found = list(Path(model_root).rglob(name))
        if len(found) == 1:
            return str(found[0])
    everything = list(Path(model_root).rglob("*.pt"))
    if len(everything) == 1:
        return str(everything[0])
    return None


def repo_warm_start():
    """Warm start committed under warmstart/ when the task attaches no model.

    Prefer the 18M entity transformer over the legacy 3M MLP.  Keeping both
    files preserves the old baseline for ablations while making the stronger
    model the default for every OpenI run.
    """
    preferred = REPO_ROOT / "warmstart" / "tavern_entity18m_r125.pt"
    if preferred.is_file():
        return str(preferred)
    found = sorted((REPO_ROOT / "warmstart").rglob("*.pt"))
    return str(found[0]) if len(found) == 1 else None


def openi_paths(run_name):
    from c2net.context import prepare, upload_output

    ctx = prepare()
    model_root = getattr(ctx, "pretrain_model_path", None)
    # The repository warm start is the pinned baseline for this branch, so an
    # unrelated model attached by a copied template cannot silently replace it.
    init = repo_warm_start()
    if init is not None:
        manifests = []
        print("[entry] using the repository warm start pinned on this branch", flush=True)
        if model_root:
            print("[entry] the attached model is ignored", flush=True)
    elif model_root and (init := find_warm_start(model_root)) is not None:
        manifests = list(Path(model_root).rglob("opponent_pool.json"))
        if len(manifests) > 1:
            raise ValueError(f"attached model has {len(manifests)} opponent_pool.json files; expected at most one")
        os.environ["TAVERN_PRETRAIN_MODEL_DIR"] = str(model_root)
    else:
        names = sorted(p.name for p in Path(model_root).rglob("*.pt")) if model_root else []
        raise ValueError(f"no single checkpoint under warmstart/ and no attached warm start {names}")
    output = (Path(ctx.output_path).resolve() / run_name)
    output.mkdir(parents=True, exist_ok=True)
    print(f"[entry] warm start={Path(init).name}", flush=True)
    if not manifests:
        print("[entry] no opponent_pool.json in the attached model: running self-play only; "
              "the 'frozen' mix weight is redistributed by the trainer", flush=True)
    return init, (str(manifests[0]) if manifests else None), output, upload_output, ctx.dataset_path


def prepare_real_library(dataset_path, build_number):
    """Rebuild a compatible opponent library from the uploaded raw replay zip.

    The supplied library artifact has an intentionally incompatible simulator
    contract.  Raw observations are the source of truth: select only the 57
    latest same-build solo games and current catalog cards, then keep self
    recruitment-end boards.  The result stays under /tmp and is not uploaded
    as an unnecessary duplicate of the input dataset.
    """
    # Keep the replay bundle in the repository as the reproducible default;
    # an OpenI dataset mount remains a compatible override/fallback.
    roots = [REPO_ROOT / "real_games", Path(dataset_path)]
    source = next((p.parent for root in roots for p in root.rglob("matches.jsonl")
                   if (p.parent / "observations").is_dir()), None)
    if source is None:
        archive = next((p for root in roots for p in root.rglob("*.zip")
                        if "10000" in p.name), None)
        if archive is None:
            return None
        source = Path(tempfile.mkdtemp(prefix="autotavern-ladder-"))
        with zipfile.ZipFile(archive) as bundle:
            for name in bundle.namelist():
                if name == "matches.jsonl" or (name.startswith("observations/") and name.endswith(".jsonl")):
                    bundle.extract(name, source)
    from real_library import build
    import taverngym
    catalog = {card.get("id") for card in json.loads(taverngym.catalog_json())}
    out = Path(tempfile.gettempdir()) / f"autotavern-ladder-{build_number}.jsonl"
    game_ids = set()
    with (source / "matches.jsonl").open() as matches:
        for line in matches:
            match = json.loads(line)
            if (match.get("gameMode") == "battlegrounds" and
                    int(match.get("buildNumber") or 0) == build_number):
                game_ids.add(match["game_id"])
    build(str(source / "observations" / "*.jsonl"), str(out), catalog,
          game_ids=game_ids,
          perspective="self", stage="recruitment_end_at_phase_switch")
    return str(out)


def run(command):
    print("+ " + " ".join(command), flush=True)
    subprocess.run(command, cwd=REPO_ROOT, check=True)


def main():
    params = {**DEFAULTS, **parse_pairs(sys.argv[1:])}
    run_name = params.pop("run-name")
    real_build = int(params.pop("real-build", "254477"))
    threads = metax_environment(params.pop("threads", None))
    device = params.pop("device", "cpu") or os.environ.get("TAVERN_LEAGUE_DEVICE", "cpu")
    # The MetaX template exposes the accelerator as "metax"; torch still calls it
    # cuda, so accept the platform's name without leaking it into torch.device.
    device = {"metax": "cuda", "gpu": "cuda", "c500": "cuda"}.get(str(device).lower(), device)
    require_gpu = str(params.pop("require-gpu", "0")).lower() not in {"0", "false", "no", "off", ""}
    if require_gpu and device == "cpu":
        raise RuntimeError("require-gpu=1 但 device 解析为 cpu；请用 device=metax 提交 GPU 任务")
    os.environ["TAVERN_LEAGUE_DEVICE"] = device
    os.environ["TAVERN_UPLOAD_EVERY"] = str(params.pop("upload-every", "0"))
    if device != "cpu":
        from train_gpu_fresh import gpu_preflight

        gpu_preflight()

    init, manifest, output, upload, dataset_path = openi_paths(run_name)
    # Installation exposes taverngym's exact current card catalog, so rebuild
    # after it completes rather than trusting a stale prebuilt library.
    run([sys.executable, "-u", "-c",
         "import sys; sys.path.insert(0, sys.argv[1]);"
         "import train; train.install_environment()", str(REPO_ROOT)])
    # An empty --library means a bot-only run: do not spend time rebuilding
    # the real-ladder library the trainer would never load.
    rebuilt_library = prepare_real_library(dataset_path, real_build) if params.get("library") else None
    if rebuilt_library:
        params["library"] = rebuilt_library
        print(f"[entry] rebuilt real-human library from build {real_build}: {rebuilt_library}", flush=True)
    elif params.get("library"):
        print("[entry] no raw real-ladder dataset found; using configured library", flush=True)
    else:
        print("[entry] bot-only run: real-human library disabled", flush=True)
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

    league = [sys.executable, "-u", "ppo_league.py", "train",
              "--init", init, "--out", str(output),
              "--device", device, "--threads", threads]
    if manifest:
        league += ["--pool-manifest", manifest]
    run(league + forwarded)

    best = output / "best.pt"
    if best.is_file():
        # Final validation reuses the configured eval mix and games; a fixed
        # 128-game mixed-pool eval dominated short bot-only runs.
        run([sys.executable, "-u", "ppo_league.py", "eval",
             "--checkpoint", str(best),
             "--games", str(min(128, int(params.get("eval-games", "128")))),
             "--eval-mix", params.get("eval-mix", "bot:0.35,end:0.05,bc3m:0.3,guided:0.3"),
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
