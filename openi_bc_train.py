#!/usr/bin/env python3
"""OpenI 启智平台 BC 训练入口（wrapper）。

平台现在统一用 c2net 访问挂载资源（见《关于云脑任务中统一路径访问方式的公告》）：

    from c2net.context import prepare
    ctx = prepare()
    ctx.dataset_path          # 数据集
    ctx.pretrain_model_path   # 关联模型
    ctx.output_path           # 输出（训练完 upload_output() 回传）

硬编码 /data/dataset/... 在新版任务里不存在，所以本入口不再信任固定路径：
按 c2net 上下文 + 环境变量 + 常见挂载点自动定位数据 jsonl 和热启动 checkpoint，
找不到时把挂载目录树打印出来，方便一眼看出到底挂到了哪里。

环境变量（全部可选）:
  TAVERN_DATA_JSONL     数据 jsonl（文件或目录）；留空=自动搜索
  TAVERN_DATA_GLOB      自动搜索用的 glob，默认 "*.jsonl"
  TAVERN_INIT_CKPT      热启动 checkpoint；留空=自动搜索
  TAVERN_OUTPUT_DIR     非 c2net 环境的输出目录，默认 ./outputs/bc_r240_hp20_no_move
  TAVERN_EPOCHS         默认 5
  TAVERN_LR             默认 1e-5
  TAVERN_BATCH          默认 256
  TAVERN_DEVICE         默认 cuda（metax/gpu/c500 都会映射成 cuda；不可用时回退 cpu）
  TAVERN_MAX_SAMPLES    每个文件最多加载多少样本，0=全部（冒烟测试用）
  TAVERN_SEARCH_ROOTS   额外搜索根目录，os.pathsep 分隔（调试用）
  TAVERN_DIAG=1         启动时先打印挂载目录树（排查路径用）
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

# 代码目录就是本文件目录；bc_train.py 依赖这个变量 import 同仓模块
os.environ["AUTO_TAVERN"] = str(HERE)
sys.path.insert(0, str(HERE))

DATA_NAME = "guided_bias_test_50_v2.jsonl"
CKPT_NAME = "tavern_guide_r0240.pt"
FEATURE_DIM = 4017
ACTION_DIM = 245

SKIP_DIR_NAMES = {".git", "__pycache__", "tb_logs", "node_modules", "target"}


def log(msg: str) -> None:
    print(f"[openi_bc_train] {msg}", flush=True)


# --------------------------------------------------------------------------- #
# 诊断输出
# --------------------------------------------------------------------------- #

def describe_tree(root: Path, max_depth: int = 3, max_entries: int = 60) -> None:
    """打印挂载目录树（限深限量），目录不存在也明确说明。"""
    root = Path(root)
    log(f"  tree of {root}: exists={root.exists()}")
    if not root.exists():
        return
    count = 0
    for dirpath, dirnames, filenames in os.walk(root, topdown=True):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIR_NAMES)
        depth = len(Path(dirpath).relative_to(root).parts)
        if depth > max_depth:
            dirnames[:] = []
            continue
        try:
            items = sorted(filenames)
        except OSError:
            continue
        for name in items[:max_entries]:
            p = Path(dirpath) / name
            try:
                size = p.stat().st_size
            except OSError:
                size = -1
            rel = p.relative_to(root)
            log(f"    {rel}  ({size} bytes)" if size >= 0 else f"    {rel}")
            count += 1
            if count >= max_entries:
                log("    ... (truncated)")
                return


_REJECTED: list[str] = []


def probe_jsonl(path: Path) -> bool:
    """快速判断一个 jsonl 是不是 selfplay 样本文件（而不是 LFS 指针/别的数据）。"""
    try:
        if path.stat().st_size < 1024:
            return False
        with open(path, "rb") as f:
            first = f.readline(400_000)
        head = first[:200].lower()
        if head.startswith(b"version https://git-lfs") or b"oid sha256" in head:
            _REJECTED.append(f"{path}: git-lfs pointer (文件未真正上传)")
            return False
        entry = json.loads(first)
        feats = entry.get("features") or []
        mask = entry.get("action_mask") or []
        if len(feats) != FEATURE_DIM or len(mask) != ACTION_DIM or "action" not in entry:
            _REJECTED.append(f"{path}: features={len(feats)} mask={len(mask)}"
                             f"（期望 {FEATURE_DIM}/{ACTION_DIM}）")
            return False
        return True
    except Exception as exc:  # noqa: BLE001
        _REJECTED.append(f"{path}: {exc.__class__.__name__}")
        return False


def describe_jsonl(path: Path) -> None:
    try:
        with open(path, "rb") as f:
            first = f.readline(400_000)
        entry = json.loads(first)
        log(f"  data head: features={len(entry.get('features') or [])} "
            f"cards={len(entry.get('cards') or [])} "
            f"mask={len(entry.get('action_mask') or [])} "
            f"action={entry.get('action')} placement={entry.get('placement')}")
        if len(entry.get("features") or []) != FEATURE_DIM:
            log(f"  WARN features 维度是 {len(entry.get('features') or [])}，"
                f"bc_train 期望 {FEATURE_DIM}，样本会被跳过")
    except Exception as exc:  # noqa: BLE001 - 诊断代码，不抛
        log(f"  data head unreadable: {exc!r}")


def probe_ckpt(path: Path) -> bool:
    try:
        if path.stat().st_size < 1024 * 1024:
            return False
        import torch

        payload = torch.load(str(path), map_location="cpu", weights_only=False)
        if not (isinstance(payload, dict) and "state_dict" in payload and "model_config" in payload):
            _REJECTED.append(f"{path}: 不是 BC checkpoint（缺 state_dict/model_config）")
            return False
        cfg = dict(payload["model_config"])
        if int(cfg.get("feature_dim", FEATURE_DIM)) != FEATURE_DIM or \
                int(cfg.get("action_dim", ACTION_DIM)) != ACTION_DIM:
            _REJECTED.append(f"{path}: checkpoint 维度不匹配 feature={cfg.get('feature_dim')} "
                             f"action={cfg.get('action_dim')}")
            return False
        return True
    except Exception as exc:  # noqa: BLE001
        _REJECTED.append(f"{path}: {exc.__class__.__name__}")
        return False


# --------------------------------------------------------------------------- #
# 挂载上下文与资源定位
# --------------------------------------------------------------------------- #

def c2net_context():
    """初始化 c2net；本地/未装 c2net 时返回 None，不中断。"""
    try:
        from c2net.context import prepare, upload_output  # type: ignore

        ctx = prepare()
        log("c2net context ready")
        for attr in ("code_path", "dataset_path", "pretrain_model_path", "output_path"):
            log(f"  c2net.{attr} = {getattr(ctx, attr, None)}")
        return ctx, upload_output
    except Exception as exc:  # noqa: BLE001 - 本地运行没有 c2net 是正常情况
        log(f"c2net unavailable ({exc.__class__.__name__}: {exc}); fallback to env paths")
        return None, None


def candidate_roots(ctx) -> list[Path]:
    roots: list[Path] = []

    def add(p) -> None:
        if not p:
            return
        try:
            pp = Path(str(p)).expanduser()
        except Exception:
            return
        if pp not in roots:
            roots.append(pp)

    for raw in os.environ.get("TAVERN_SEARCH_ROOTS", "").split(os.pathsep):
        if raw.strip():
            add(raw.strip())

    # 用户显式给了路径：即使写错也要把它当成线索（文件取父目录）
    for var in ("TAVERN_DATA_JSONL", "TAVERN_INIT_CKPT"):
        raw = os.environ.get(var)
        if raw:
            pp = Path(raw).expanduser()
            add(pp if pp.is_dir() else pp.parent)

    if ctx is not None:
        for attr in ("dataset_path", "pretrain_model_path", "code_path"):
            add(getattr(ctx, attr, None))

    for fixed in ("/tmp/dataset", "/tmp/model", "/data/dataset", "/data/model",
                  "/data", "/model", "/tmp", HERE, Path.cwd()):
        add(fixed)
    return roots


def _iter_candidates(root: Path, pattern: str, max_depth: int = 4,
                     max_files: int = 20000):
    """限深限量遍历 root，产出匹配 pattern 的文件。目录不存在时直接返回。"""
    import fnmatch

    if not root.is_dir():
        return
    seen = 0
    for dirpath, dirnames, filenames in os.walk(root, topdown=True):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIR_NAMES)
        depth = len(Path(dirpath).relative_to(root).parts)
        if depth >= max_depth:
            dirnames[:] = []
        for name in sorted(filenames):
            seen += 1
            if seen > max_files:
                return
            if fnmatch.fnmatch(name, pattern):
                yield Path(dirpath) / name


def find_resource(roots: list[Path], wanted_name: str, pattern: str,
                  validate, what: str) -> Path | None:
    """在候选根目录里按 精确文件名 → glob 顺序查找通过校验的文件。"""
    import time

    seen: set[Path] = set()
    attempts = 0
    BUDGET = 150
    deadline = time.monotonic() + 60

    def consider(p: Path) -> Path | None:
        nonlocal attempts
        if attempts > BUDGET or time.monotonic() > deadline:
            return None
        try:
            p = p.resolve()
        except OSError:
            return None
        if p in seen or not p.is_file():
            return None
        seen.add(p)
        attempts += 1
        if validate(p):
            log(f"  {what} -> {p} ({p.stat().st_size} bytes)")
            return p
        return None

    for wanted in (wanted_name, pattern):
        for root in roots:
            if not root.exists():
                continue
            if root.is_file():
                if wanted == wanted_name and root.name == wanted_name:
                    hit = consider(root)
                    if hit:
                        return hit
                continue
            for p in _iter_candidates(root, wanted):
                hit = consider(p)
                if hit:
                    return hit
            # 逐个根目录提前返回；全部扫完再换下一个 pattern
    return None


def resolve_data(ctx, roots: list[Path]) -> Path | None:
    raw = os.environ.get("TAVERN_DATA_JSONL")

    # 显式路径：是文件就直接用；是目录就在里面找
    if raw:
        pp = Path(raw).expanduser()
        if pp.is_file():
            log(f"  using TAVERN_DATA_JSONL file: {pp}")
            return pp
        if pp.is_dir():
            roots = [pp] + [r for r in roots if r != pp]

    pattern = os.environ.get("TAVERN_DATA_GLOB", "*.jsonl")
    return find_resource(roots, DATA_NAME, pattern, probe_jsonl, "dataset")


def resolve_ckpt(ctx, roots: list[Path]) -> Path | None:
    raw = os.environ.get("TAVERN_INIT_CKPT")
    if raw:
        pp = Path(raw).expanduser()
        if pp.is_file():
            log(f"  using TAVERN_INIT_CKPT file: {pp}")
            return pp
        if pp.is_dir():
            roots = [pp] + [r for r in roots if r != pp]

    # 1) 精确文件名（tavern_guide_r0240.pt）
    hit = find_resource(roots, CKPT_NAME, CKPT_NAME, probe_ckpt, "checkpoint")
    if hit:
        return hit

    # 2) 名字像 BC/热启动的 checkpoint（不要随便抓一个 *.pt 当热启动）
    import time

    deadline = time.monotonic() + 60
    for root in roots:
        if not root.is_dir() or time.monotonic() > deadline:
            continue
        for pat in ("*tavern*.pt", "*guide*.pt", "*policy*.pt"):
            for p in _iter_candidates(root, pat):
                if probe_ckpt(p):
                    log(f"  checkpoint (guessed by name) -> {p} ({p.stat().st_size} bytes)")
                    return p
    return None


def resolve_output(ctx) -> Path:
    run_name = os.environ.get("TAVERN_RUN_NAME", "bc_r240_hp20_no_move")
    if ctx is not None and getattr(ctx, "output_path", None):
        base = Path(ctx.output_path) / run_name
    elif os.environ.get("TAVERN_OUTPUT_DIR"):
        base = Path(os.environ["TAVERN_OUTPUT_DIR"])
    else:
        base = HERE / "outputs" / run_name
    base.mkdir(parents=True, exist_ok=True)
    return base


def resolve_device() -> str:
    device = (os.environ.get("TAVERN_DEVICE") or "cuda").strip().lower()
    return {"metax": "cuda", "gpu": "cuda", "c500": "cuda", "dcu": "cuda"}.get(device, device)


# --------------------------------------------------------------------------- #
# 主流程
# --------------------------------------------------------------------------- #

def main() -> int:
    ctx, upload_output = c2net_context()
    roots = candidate_roots(ctx)

    if os.environ.get("TAVERN_DIAG", "0") == "1":
        log("diagnostic mode: dumping mount roots")
        for root in roots[:8]:
            describe_tree(root)

    data = resolve_data(ctx, roots)
    if data is None:
        log("=" * 78)
        log("dataset jsonl not found. searched roots:")
        for root in roots:
            describe_tree(root)
        if _REJECTED:
            log("candidate files that failed validation (most recent 20):")
            for line in _REJECTED[-20:]:
                log(f"  {line}")
        log("=" * 78)
        log("把数据仓库（例如 zhong180/tavern_guided_v2）挂到任务的『数据集』里，"
            "或把 TAVERN_DATA_JSONL 指到真实 jsonl；上面的树就是容器里能看到的全部内容。")
        return 2

    ckpt = resolve_ckpt(ctx, roots)
    if ckpt is None:
        log("热启动 checkpoint 没找到：将从零训练（会打印提示）。")

    out = resolve_output(ctx)
    device = resolve_device()

    describe_jsonl(data)
    log(f"data      = {data}")
    log(f"checkpoint= {ckpt}")
    log(f"output    = {out}")
    log(f"device    = {device}")

    cmd = [sys.executable, str(HERE / "bc_train.py"),
           "--data", str(data),
           "--output", str(out),
           "--epochs", os.environ.get("TAVERN_EPOCHS", "5"),
           "--lr", os.environ.get("TAVERN_LR", "1e-5"),
           "--batch", os.environ.get("TAVERN_BATCH", "256"),
           "--device", device]
    if ckpt is not None:
        cmd += ["--checkpoint", str(ckpt)]
    max_samples = os.environ.get("TAVERN_MAX_SAMPLES", "0")
    if max_samples and max_samples != "0":
        cmd += ["--max-samples", max_samples]

    log("running: " + " ".join(cmd))
    code = subprocess.call(cmd, cwd=str(HERE))
    if code != 0:
        log(f"bc_train exited with code {code}")
        return code

    best = out / "best.pt"
    if best.is_file():
        shutil.copy2(best, out / "tavern_bc_policy.pt")
        log(f"published {out / 'tavern_bc_policy.pt'}")

    if upload_output is not None:
        try:
            upload_output()
            log("upload_output() done")
        except Exception as exc:  # noqa: BLE001 - 回传失败不影响训练结果
            log(f"upload_output failed: {exc!r}")

    log("done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
