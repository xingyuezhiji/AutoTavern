"""TavernArena connector policy: load best.pt, T0/T1 comp shaping.

Turn-aware: 7-8 turns = lock onto a comp; tier 5/6 shop = prioritize key cards.
"""
import json
import os
import sys
from collections import Counter
from pathlib import Path

import numpy as np
import torch

REPO = Path("/tmp/openi-autotavern")
sys.path.insert(0, str(REPO))

CKPT = os.environ.get("BEST_PT", str(Path.home() / "Downloads" / "best.pt"))

T0T1 = json.loads((REPO / "data" / "recommendation-local-t0t1.json").read_text())

# ==== 29 套体系完整定义（核心 + 过渡 + 饰品 + 打法阶段）====
# 完全对齐29套官方T0/T1手册
FULL_COMP_DEFS = {
    "t0-pirate-megaphone": {
        "title": "T0 海盗扩音机流",
        "cores": ["BG36_851", "BG36_367", "BG36_853", "BG34_170", "BG26_152"],
        "transitions": ["BG21_029", "BG21_030", "BG36_363", "BG36_364", "BG33_823"],
        "recommended_turn_up5": 7,
        "race": "pirate"
    },
    "t0-demon-devour": {
        "title": "T0 恶魔吞噬流",
        "cores": ["BG36_362", "BG21_004", "BG28_633", "BG36_731"],
        "transitions": ["BG21_001", "BG21_002", "BG30_196", "BG21_004"],
        "recommended_turn_up5": 7,
        "race": "demon"
    },
    "t0-quilboar-tea": {
        "title": "T0 野猪喝茶流",
        "cores": ["BG36_331", "BG34_689", "BG35_123", "TB_BaconShop_HERO_92_Buddy"],
        "transitions": ["BG30_121", "BG33_885", "BG33_883"],
        "recommended_turn_up5": 7,
        "race": "quilboar"
    },
    "t0-beast-lobster": {
        "title": "T0 野兽龙虾流",
        "cores": ["BG36_204", "BG36_208", "BG36_202", "BG35_604"],
        "transitions": ["BG36_200", "BG36_201", "BG36_203", "BG36_205"],
        "recommended_turn_up5": 7,
        "race": "beast"
    },
    "t0-elemental-thunder": {
        "title": "T0 元素雷暴流",
        "cores": ["BG34_444", "BG36_352", "TB_BaconUps_165"],
        "transitions": ["BG26_154", "BG29_813", "BG34_443", "BG34_442"],
        "recommended_turn_up5": 8,
        "race": "elemental"
    },
    "t0-aberrant-deathrattle": {
        "title": "T0 畸变怪亡语流",
        "cores": ["BG36_104", "BG36_320", "RLK_119", "BG35_123"],
        "transitions": ["BG36_097", "BG36_098", "BG36_099", "BG36_100"],
        "recommended_turn_up5": 8,
        "race": "aberrant"
    },
    "t0-undead-cull": {
        "title": "T0 亡灵宰割流",
        "cores": ["ULD_205", "BG36_511", "BG32_324"],
        "transitions": ["BG25_007", "BG32_320", "BG32_321", "BG32_322"],
        "recommended_turn_up5": 7,
        "race": "undead"
    },
    "t0-eternal-knight": {
        "title": "T0 永恒骑士流",
        "cores": ["BG25_008"],
        "transitions": ["BG25_007", "BG25_009", "BG25_010"],
        "recommended_turn_up5": 6,
        "race": "undefined"
    },
    "t1-murloc-stew": {
        "title": "T1 鱼人乱炖流",
        "cores": ["BG36_700", "BG32_336"],
        "transitions": ["BG22_403", "BG22_404", "BG32_335", "BG36_701"],
        "recommended_turn_up5": 7,
        "race": "murloc"
    },
    "t1-blue-dragon": {
        "title": "T1 蓝龙流",
        "cores": ["TB_BaconUps_109", "BG36_849", "BG34_Giant_314"],
        "transitions": ["BG26_303", "BG26_304", "BG34_312", "BG34_313"],
        "recommended_turn_up5": 8,
        "race": "dragon"
    },
    "t1-beast-beetle": {
        "title": "T1 野兽甲虫流",
        "cores": ["BG35_604"],
        "transitions": ["BG25_354", "BG35_602", "BG35_603"],
        "recommended_turn_up5": 7,
        "race": "beast"
    },
    "t1-elemental-smallpurple": {
        "title": "T1 元素小紫流",
        "cores": ["TB_BaconUps_045", "BG29_813"],
        "transitions": ["BG26_154", "BG29_812", "BG29_814"],
        "recommended_turn_up5": 7,
        "race": "elemental"
    },
    "t1-hack-keyword-murloc": {
        "title": "T1 黑客关键词鱼",
        "cores": ["BG36_700", "BG31_148", "BG22_403", "TB_BaconUps_045"],
        "transitions": ["BG22_402", "BG22_403", "BG31_147", "BG31_148"],
        "recommended_turn_up5": 8,
        "race": "murloc"
    },
    "t1-eternal-knight": {
        "title": "T1 永恒骑士亡语流",
        "cores": ["BG25_008", "BG25_009"],
        "transitions": ["BG25_007", "BG25_010", "BG25_011"],
        "recommended_turn_up5": 7,
        "race": "undefined"
    },
    "t1-beast-whitewolf": {
        "title": "T1 野兽白狼流",
        "cores": ["TB_BaconUps_085", "BG26_802", "BG25_354"],
        "transitions": ["BG23_093", "BG25_353", "BG25_355", "BGS_018"],
        "recommended_turn_up5": 8,
        "race": "beast"
    },
    "t1-hand-quilboar": {
        "title": "T1 手牌猪",
        "cores": ["BG36_331", "BG30_121"],
        "transitions": ["BG30_120", "BG30_122", "BG33_883"],
        "recommended_turn_up5": 7,
        "race": "quilboar"
    },
    "t1-divineshield-spell-dragon": {
        "title": "T1 圣盾法强龙",
        "cores": ["BG36_241", "BG36_364", "BG32_821"],
        "transitions": ["BG26_303", "BG26_304", "BG36_239", "BG36_240"],
        "recommended_turn_up5": 8,
        "race": "dragon"
    },
    "t1-demon-selfdamage": {
        "title": "T1 恶魔自伤流",
        "cores": ["BG26_523", "BG32_873", "TB_BaconUps_045"],
        "transitions": ["BG21_002", "BG26_522", "BG26_524"],
        "recommended_turn_up5": 8,
        "race": "demon"
    },
    "t1-aberrant-discard": {
        "title": "T1 畸变怪弃牌流",
        "cores": ["BG36_097"],
        "transitions": ["BG36_096", "BG36_098", "BG36_099"],
        "recommended_turn_up5": 7,
        "race": "aberrant"
    },
    "t1-blue-dragon-battlecry": {
        "title": "T1 蓝龙战吼流",
        "cores": ["TB_BaconUps_109", "TB_BaconUps_045", "BG36_849"],
        "transitions": ["TB_BaconUps_109", "BG26_303", "BG26_304"],
        "recommended_turn_up5": 8,
        "race": "dragon"
    },
    "t1-hand-poison-murloc": {
        "title": "T1 手牌毒鱼",
        "cores": ["BG35_883", "TB_BaconUps_045"],
        "transitions": ["BG35_881", "BG35_882", "BG35_884"],
        "recommended_turn_up5": 7,
        "race": "murloc"
    },
    "t1-demon-deathrattle": {
        "title": "T1 恶魔亡语流",
        "cores": ["BG36_362", "BG36_731", "BG25_354"],
        "transitions": ["BG21_001", "BG21_002", "BG36_360"],
        "recommended_turn_up5": 8,
        "race": "demon"
    },
    "t1-murloc-school": {
        "title": "T1 鱼人小学生流",
        "cores": ["BG22_403", "TB_BaconUps_045"],
        "transitions": ["BG22_401", "BG22_402", "BG22_404"],
        "recommended_turn_up5": 6,
        "race": "murloc"
    },
    "t1-beast-attack": {
        "title": "T1 野兽频率高攻流",
        "cores": ["BG26_802"],
        "transitions": ["BG23_093", "BG25_353"],
        "recommended_turn_up5": 7,
        "race": "beast"
    },
    "t1-beast-summon-attack": {
        "title": "T1 野兽召唤叠攻流",
        "cores": ["BG26_802"],
        "transitions": ["BG25_354", "BG23_093"],
        "recommended_turn_up5": 7,
        "race": "beast"
    },
    "t1-elemental-poetry": {
        "title": "T1 元素诗心龙流",
        "cores": ["BG29_813"],
        "transitions": ["BG26_154", "BG29_812", "BG29_814"],
        "recommended_turn_up5": 7,
        "race": "elemental"
    },
    "t1-beast-swarm-attack": {
        "title": "T1 野兽铺场叠攻流",
        "cores": ["TB_BaconUps_085", "BG26_802"],
        "transitions": ["BG23_093", "BG25_353", "BG25_355"],
        "recommended_turn_up5": 8,
        "race": "beast"
    },
    "t1-smallblind-combo": {
        "title": "T1 小瞎眼联动流",
        "cores": ["BG22_403", "TB_BaconUps_045"],
        "transitions": ["BG22_401", "BG22_402"],
        "recommended_turn_up5": 8,
        "race": "murloc"
    },
    "t1-pirate-elemental-dragon": {
        "title": "T1 海盗元素龙",
        "cores": ["BG36_851", "BG33_823"],
        "transitions": ["BG21_029", "BG26_154", "BG34_443"],
        "recommended_turn_up5": 8,
        "race": "mixed"
    },
    "t1-double-deathrattle": {
        "title": "T1 双亡语体系",
        "cores": ["BG36_362", "BG36_731"],
        "transitions": ["BG25_354", "BGS_018"],
        "recommended_turn_up5": 8,
        "race": "mixed"
    }
}

COMP_CORES = {}  # normal_cid -> [comp titles]
COMP_TRANSITIONS = {}  # normal_cid -> [comp titles]
for url, comp in FULL_COMP_DEFS.items():
    title = comp["title"]
    for cid in comp["cores"]:
        COMP_CORES.setdefault(cid, []).append(title)
    for cid in comp["transitions"]:
        COMP_TRANSITIONS.setdefault(cid, []).append(title)

# 区分T0和T1权重，T0优先级 > T1
T0_TURBO_BIAS_MULT = 1.5  # T0体系核心偏置额外 ×1.5
for url, comp in FULL_COMP_DEFS.items():
    title = comp["title"]
    is_t0 = "T0 " in title
    for cid in comp["cores"]:
        COMP_CORES.setdefault(cid, []).append({
            "title": title,
            "is_t0": is_t0
        })
    for cid in comp["transitions"]:
        COMP_TRANSITIONS.setdefault(cid, []).append({
            "title": title,
            "is_t0": is_t0
        })

# Build reverse map from title to comp definition
COMP_TITLE_TO_DEF = {}
for url, comp in FULL_COMP_DEFS.items():
    COMP_TITLE_TO_DEF[comp["title"]] = comp

# Phase-aware: early turns prefer transition cards, later turns gradually upgrade to cores
EARLY_TRANSITION_BIAS = float(os.environ.get("TRANS_BIAS", "6.0"))

# Bias params
CORE_BIAS = float(os.environ.get("CORE_BIAS", "12.0"))
COMP_MATCH_BONUS = float(os.environ.get("COMP_BONUS", "8.0"))
OFF_COMP_PENALTY = float(os.environ.get("OFF_COMP", "-6.0"))
RACE_LOCK_BIAS = float(os.environ.get("RACE_LOCK", "2.0"))
TURN_LOCK_MULT = float(os.environ.get("TURN_MULT", "1.5"))   # 7-8 turns: multiply core bias
TIER56_MULT = float(os.environ.get("TIER_MULT", "1.3"))     # tier 5/6 shop: multiply core bias

A_BUY_START = 8
A_CHOOSE_START = 30

_model = None
_cfg = None


def _load():
    global _model, _cfg
    if _model is not None:
        return
    from ppo_league import load_policy
    model, payload = load_policy(CKPT, device="cpu")
    _model = model
    _cfg = payload.get("model_config", {})
    print(f"[my_agent] loaded {CKPT} arch={_cfg.get('architecture')} "
          f"params={sum(p.numel() for p in model.parameters()):,} "
          f"cores={len(COMP_CORES)}", file=sys.stderr, flush=True)


def _normal_id(card):
    return (card.get("normal_id") or card.get("id", "")).replace("_G", "")


def _shape_logits(logits, context):
    pv = context.get("player_view") or {}
    me = pv.get("me") or {}
    shop = me.get("shop") or []
    hand = me.get("hand") or []
    board = me.get("board") or []
    turn = context.get("turn", 0)
    tier = me.get("tier", 1)

    # === 自动站位排序逻辑 ===
    def rank_card_priority(card):
        name = card.get("name_zh", "") or ""
        cid = _normal_id(card)
        keywords = card.get("keywords") or []
        # 优先级数字越小越靠左
        # 1: 进击随从放第1位（优先攻击）
        if any(k in keywords for k in ["CHARGE", "WINDFURY"]) and "龙虾" not in name and "狮鹫" not in name:
            return 1
        # T0龙虾体系：狮鹫风怒复生放最左第一位
        if "狮鹫" in name or "狮鹫" in cid:
            return 0
        # 2: 加buff随从放前面
        if any(k in keywords for k in ["AURA", "BATTLECRY"]) or "buff" in name.lower() or "加攻" in name or "buff" in name:
            return 2
        # 3: 龙虾放第2/3位，作为最左边的亡语
        if "龙虾" in name or "螯击龙虾" in name or "深潜狮子鱼" in name:
            return 3
        # 4: 普通亡语随从放后面
        if "REBORN" in keywords or "DEATHRATTLE" in keywords or "召唤" in name or "亡语" in name:
            return 4
        # 5: 瑞文戴尔（瑞文）放狮鹫和龙虾之后
        if "瑞文" in name or "瑞文戴尔" in name or "瑞文戴尔男爵" in name:
            return 5
        # 6: 复仇随从放最后
        if "VENGEANCE" in keywords or "复仇" in name:
            return 9
        return 5

    # === 严格单种族锁体系规则：禁止跨种族乱凑非体系组合 ===
    owned_races = Counter()
    for c in board:
        races = c.get("races") or []
        for r in races:
            owned_races[r] += 1
    top_race, top_n = owned_races.most_common(1)[0] if owned_races else (None, 0)
    # 场上 >=4个随从，但是top种族占比不到70%，跨种族乱堆直接触发大惩罚
    if len(board) >=4 and top_race and top_n * 1.0 / len(board) < 0.7:
        for i, slot in enumerate(shop):
            if i >= 8 or not slot:
                continue
            races = slot.get("races") or []
            # 不增加top种族的卡直接-10惩罚，强制锁单种族体系
            if top_race not in races:
                logits[A_BUY_START + i] -= 10.0

    owned_comp_titles = set()
    owned_t0_count = 0
    for c in board + hand:
        cid = _normal_id(c)
        if cid in COMP_CORES:
            for entry in COMP_CORES[cid]:
                if isinstance(entry, dict):
                    owned_comp_titles.add(entry["title"])
                    if entry["is_t0"]:
                        owned_t0_count += 1
                else:
                    owned_comp_titles.add(entry)
    owned_ids = Counter(_normal_id(c) for c in board + hand)

    combo_extra = 0.0
    # 已持有2个以上T0体系核心，全局额外+8奖励，全力锁定T0
    if owned_t0_count >= 2:
        combo_extra += 8.0
    if owned_ids.get("BG32_111", 0) >= 1 or owned_ids.get("BG25_008", 0) >= 1:
        combo_extra = max(combo_extra, 6.0)
    if owned_ids.get("TB_BaconShop_HERO_92_Buddy", 0) >= 1:
        combo_extra = max(combo_extra, 5.0)
    if owned_ids.get("BG34_689", 0) >= 1:
        combo_extra = max(combo_extra, 5.0)

    # === 严格按攻略锁体系：锁定一个体系之后永远不换，完全跟着图片攻略走 ===
    locked_comp = None
    # turn >=6 之后，必须持有同体系2~3个核心，确认体系之后才永久锁定，避免前期误锁
    if turn >= 6 and len(owned_comp_titles) == 1 and owned_t0_count >= 2:
        locked_title = next(iter(owned_comp_titles))
        for url, comp in FULL_COMP_DEFS.items():
            if comp["title"] == locked_title:
                locked_comp = comp
                break
    # 已经锁定体系之后，商店里只有该体系的过渡/核心卡允许买，其他所有卡直接-8惩罚
    if locked_comp:
        allowed_ids = set(locked_comp["cores"] + locked_comp["transitions"])
        for i, slot in enumerate(shop):
            if i >= 8 or not slot:
                continue
            cid = _normal_id(slot)
            if cid not in allowed_ids:
                logits[A_BUY_START + i] -= 8.0

    # 重新排序站位，自动满足规则
    if len(board) >= 2 and turn >= 5:
        sorted_board = sorted(board, key=rank_card_priority)
        # 如果排序后新顺序和旧顺序不同，直接触发位置重排动作偏置
        old_ids = [_normal_id(c) for c in board]
        new_ids = [_normal_id(c) for c in sorted_board]
        if old_ids != new_ids:
            # 自动给移动位置动作加奖励偏置
            for i in range(min(7, len(sorted_board))):
                logits[A_CHOOSE_START + 32 + i] += 8.0

    board_races = Counter(r for c in board for r in (c.get("races") or []))
    top_race, top_n = board_races.most_common(1)[0] if board_races else (None, 0)

    # Turn-aware multiplier: turns 7-8 is the window to lock a comp.
    turn_mult = TURN_LOCK_MULT if 7 <= turn <= 10 else 1.0
    # Tier-aware: tier 5/6 shop has the key cards.
    tier_mult = TIER56_MULT if tier >= 5 else 1.0
    locked = len(owned_comp_titles) > 0

    for i, slot in enumerate(shop):
        if i >= 8 or not slot:
            continue
        cid = _normal_id(slot)
        bias = 0.0
        t0_multi = 1.0

        # 早期回合（turn <= 4）优先拿体系过渡随从
        if cid in COMP_TRANSITIONS and turn <= 4:
            transition_bonus = EARLY_TRANSITION_BIAS
            # T0过渡卡额外 ×1.5 权重
            for entry in COMP_TRANSITIONS[cid]:
                if isinstance(entry, dict) and entry["is_t0"]:
                    t0_multi = T0_TURBO_BIAS_MULT
                    break
            bias += transition_bonus * t0_multi
            # 如果已持有同体系核心，过渡卡再额外加奖励
            for entry in COMP_TRANSITIONS[cid]:
                t = entry["title"] if isinstance(entry, dict) else entry
                if t in owned_comp_titles:
                    bias += 4.0 * (T0_TURBO_BIAS_MULT if "T0 " in t else 1.0)
                    break

        if cid in COMP_CORES:
            core_bonus = CORE_BIAS * turn_mult * tier_mult
            # T0核心卡额外 ×1.5 权重，优先级远高于T1
            for entry in COMP_CORES[cid]:
                if isinstance(entry, dict) and entry["is_t0"]:
                    t0_multi = T0_TURBO_BIAS_MULT
                    break
            core_bonus *= t0_multi
            bias += core_bonus
            for entry in COMP_CORES[cid]:
                t = entry["title"] if isinstance(entry, dict) else entry
                if t in owned_comp_titles:
                    bias += COMP_MATCH_BONUS * tier_mult * (T0_TURBO_BIAS_MULT if "T0 " in t else 1.0)
                    break
            bias += combo_extra
        elif locked:
            # 中期之后，非体系过渡/非体系核心直接罚分，逐步从过渡替换到核心
            if cid not in COMP_TRANSITIONS:
                bias += OFF_COMP_PENALTY * turn_mult
            else:
                # 已锁定体系的后期回合，过渡随从逐渐减分，引导替换为核心
                locked_title = next(iter(owned_comp_titles))
                if turn >= COMP_TITLE_TO_DEF[locked_title]["recommended_turn_up5"] + 1:
                    bias -= 4.0

        races = slot.get("races") or []
        if top_race and top_n >= 3:
            if top_race in races:
                bias += RACE_LOCK_BIAS
            else:
                bias -= RACE_LOCK_BIAS * 0.5

        logits[A_BUY_START + i] += bias

    choices = me.get("choice") or []
    for i, slot in enumerate(choices):
        if i >= 16 or not slot:
            continue
        cid = _normal_id(slot)
        bias = 0.0
        t0_multi = 1.0
        if cid in COMP_CORES:
            core_bonus = CORE_BIAS
            for entry in COMP_CORES[cid]:
                if isinstance(entry, dict) and entry["is_t0"]:
                    t0_multi = T0_TURBO_BIAS_MULT
                    break
            core_bonus *= t0_multi
            bias += core_bonus
            for entry in COMP_CORES[cid]:
                t = entry["title"] if isinstance(entry, dict) else entry
                if t in owned_comp_titles:
                    bias += COMP_MATCH_BONUS * (T0_TURBO_BIAS_MULT if "T0 " in t else 1.0)
                    break
        logits[A_CHOOSE_START + i] += bias

    return logits


def act(observation, context):
    _load()
    feats = np.asarray(observation["features"], dtype=np.float32)
    cards = np.asarray(observation["cards"], dtype=np.int64)
    mask = np.asarray(observation["action_mask"], dtype=bool)

    with torch.no_grad():
        logits = _model(
            torch.from_numpy(feats.copy()).unsqueeze(0),
            torch.from_numpy(cards.copy()).unsqueeze(0),
        )[0].float().cpu().numpy()

    logits = _shape_logits(logits, context)
    masked = np.where(mask, logits, -np.inf)
    if not np.isfinite(masked).any():
        return int(np.argmax(mask))
    return int(np.argmax(masked))
