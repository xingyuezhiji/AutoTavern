#!/usr/bin/env python3
"""
Tavern Arena 万分局专属加速训练版本
- 跳过弱对手预热，直接从第一轮就开万分局满强度
- 核心阵容奖励提升到3.5，吃鸡奖励提升到4.5
- 强制模型优先凑齐完整HSReplay流派，完全抛弃散养低本随从策略
"""
import subprocess
import sys
sys.path.insert(0, '.')
from train_league_board_metax import main as original_main, DEFAULTS

# 覆盖所有加速参数（20261104：T7稳/T8升五新节奏 + best_openi 热启动 + 57场真实库重建）
DEFAULTS.update({
    "run-name": "ladder_hp_r150_20261104",
    "seed": "20261104",
    "rounds": "150",
    "games": "48",
    "fixed-ladder-band": "1",
    "core-coef": "3.5",
    "first-bonus": "4.5",
    "core-turn-bonus-coef": "0.7",
    "ladder-coef": "1.5",
    "target-top4": "0.75",
    "library-difficulty": "1.2",
    "library-min-mix": "0.7",
    "board-coef": "0.3",
    "stray-coef": "0.1",
    "lr": "6e-6",
    "ppo-epochs": "3",
})

if __name__ == "__main__":
    original_main()
