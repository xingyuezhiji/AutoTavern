#!/usr/bin/env python3
"""
Tavern Arena league training entry (OpenI).

20261104e changes vs 20261104d:
- 血量健康线参与奖励：econ-bonus 只在 health >= 25 时支付，血量告急还硬冲
  5/6 本倒扣（复盘显示中期血线是最主要掉分点）
- 新增 hp-guard-coef: 6-13 回合血量低于 25 时按缺口扣分
- 真实天梯难度的闭环方向修正：top4 低于目标时下调难度，让学习者重新有胜率梯度
- 每轮/每次评估输出逐回合血量与身材曲线，方便直接看出中期崩盘点
- require-gpu=1：device 解析为 cpu 时直接报错，避免静默跑 CPU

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
import os
import sys
sys.path.insert(0, '.')
# The 37.0.2 rebuild needs a full Rust toolchain download inside the job (20+
# minutes on this image). The pinned prebuilt wheel covers every card in the
# 12k ladder library, so this run keeps it; drop this line to force a rebuild.
# League boosting runs source-build from the current repo.
from train_league_board_metax import main as original_main, DEFAULTS

DEFAULTS.update({
    "run-name": "ladder_hp_g32_r300_20261104e",
    "seed": "20261104",
    "device": "metax",
    "require-gpu": "1",
    "compress": "0",
    "rounds": "300",
    "games": "32",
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
    # 20261105f: 早停 + mix 校准
    # - early-stop 100 轮无新 best 就停
    # - guided 0.10（阵容攻略引导），lib 0.20（真人库别太强）
    # - bc3m/end 只留一点点防过拟合
    "early-stop-rounds": "100",
    "mix": "bot:0.45,end:0.05,bc3m:0.08,guided:0.15,lib:0.27",
    "eval-mix": "bot:0.45,end:0.05,bc3m:0.08,guided:0.15,lib:0.27",
})

if __name__ == "__main__":
    original_main()
