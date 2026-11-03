#!/usr/bin/env python3
"""
OpenI 启智平台 BC 训练入口（wrapper）

用法（在 OpenI 训练任务启动命令里填这个）:
  python3 openi_bc_train.py

环境变量（由 OpenI 数据集挂载决定）:
  TAVERN_DATA_JSONL    —— v2 guided 数据 jsonl 路径（默认 /data/dataset/guided_bias_test_50_v2.jsonl）
  TAVERN_INIT_CKPT    —— 热启动 checkpoint 路径（默认 /data/model/tavern_guide_r0240.pt）
  TAVERN_EPOCHS        —— 默认 5
  TAVERN_LR            —— 默认 1e-5
  TAVERN_BATCH         —— 默认 256
  TAVERN_OUTPUT_DIR    —— 默认 /output/bc_r240_hp20_no_move
"""
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

# 在 OpenI 上，代码从 git 仓库拉到工作目录，模型/数据集从挂载点读取
# 设置 AUTO_TAVERN 指向代码目录，确保 import 正常
os.environ["AUTO_TAVERN"] = str(HERE)
sys.path.insert(0, str(HERE))

# OpenI 镜像可能缺 tensorboard，先装上
subprocess.run([sys.executable, "-m", "pip", "install", "tensorboard", "-q"], check=False)

data = os.environ.get("TAVERN_DATA_JSONL", "/data/dataset/guided_bias_test_50_v2.jsonl")
ckpt = os.environ.get("TAVERN_INIT_CKPT", "/data/model/tavern_guide_r0240.pt")
out = os.environ.get("TAVERN_OUTPUT_DIR", "/output/bc_r240_hp20_no_move")
epochs = os.environ.get("TAVERN_EPOCHS", "5")
lr = os.environ.get("TAVERN_LR", "1e-5")
batch = os.environ.get("TAVERN_BATCH", "256")

# Auto-detect device: OpenI 海光 C500 / Metax，fallback to cuda
device = "cuda"  # 默认走 CUDA；Metax 上 torch 会 fallback

cmd = [
    sys.executable, str(HERE / "bc_train.py"),
    "--data", data,
    "--checkpoint", ckpt,
    "--output", out,
    "--epochs", epochs,
    "--lr", lr,
    "--batch", batch,
    "--device", device,
]

print("[openi_bc_train] running:", " ".join(cmd))
sys.exit(subprocess.call(cmd))
