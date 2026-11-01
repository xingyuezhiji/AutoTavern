"""Guide + article logit shaping used by league opponents.

Single source for training (local and OpenI). It mirrors the arena connector's
live adapters (tavern-arena/selfplay.py and tavern-arena/my_agent_guided.py) so
that a "guided" opponent in the league is the same policy the live agent plays.

The S-comp cores and placement bands below also drive the learner's terminal
guide bonus in ppo_league.py (visible final board only).
"""
from __future__ import annotations

import json

ACT_END_TURN = 0
ACT_REFRESH = 1
ACT_UPGRADE = 3
ACT_HERO_POWER_0 = 4
ACT_HERO_POWER_1 = 5
ACT_DARK_GIFT = 6
ACT_BUY_BASE = 8
ACT_SELL_BASE = 16
ACT_CHOOSE_BASE = 30
ACTION_DIM = 245

# 种族强度（满分5）：5=本局核心可梭哈，4=能玩，3=凑数，1=不碰
RACE_SCORE = {
    "ELEMENTAL": 5, "UNDEAD": 5, "MECHANICAL": 5, "MURLOC": 5,
    "BEAST": 4, "DEMON": 4,
    "PIRATE": 3, "QUILBOAR": 3, "ABERRATION": 3, "NAGA": 3,
    "DRAGON": 1,
}

# One S-comp core per race, taken from tavern-arena/STRATEGY_GUIDE.md. NAGA has
# only two cross-race cards and cannot form a comp, so it is omitted. The
# terminal comp bonus grades core coverage together with race concentration.
GUIDE_CORE_NAMES = {
    "BEAST": ("狼宝宝", "香蕉猛猿", "巨狼戈德林", "阴森巨蟒", "嗡鸣害虫",
              "提图斯·瑞文戴尔"),
    "DEMON": ("愤怒编织者", "虔诚的萨特唤魔者", "提克迪奥斯", "缚魂狱卒",
              "魔焰执行者", "贪食的乌祖尔"),
    "MECHANICAL": ("多面辅助无人机", "自动起床号", "机智的机器人", "火花破坏机",
                   "达卡莱附魔师"),
    "MURLOC": ("凶饿的觅食者", "狂热变装鱼人", "合唱鱼人", "小瞎眼", "黑客鱼人",
               "布莱恩·铜须"),
    "DRAGON": ("琥珀卫士", "天诞逃生飞龙", "泰蕾苟萨", "奥术守护者卡雷苟斯",
               "赤红守备巨龙", "红衣纳迪娜"),
    "ELEMENTAL": ("火焰之地的逸火", "活化艾泽里特", "极紫外升腾者", "魔网浮灵",
                  "惊喜元素", "巴琳达·斯通赫尔斯"),
    "PIRATE": ("火药运输工", "海上勒索师", "舰长尤朵拉", "掠夺大师钩牙",
               "空军上将罗杰斯", "布莱恩·铜须"),
    "QUILBOAR": ("狂棍野猪人", "鲜血精研者", "地卜大师鲁古格", "老牌恶匪",
                 "得胜的地卜术师", "热气球测绘员"),
    "UNDEAD": ("复活的骑兵", "木乃伊工匠", "障蔽女妖", "永恒大亨", "时尚魅影",
               "提图斯·瑞文戴尔"),
    "ABERRATION": ("游荡摧心怪", "蛊心魔古厄夏", "神秘的克熙尔", "疑之影",
                   "预言者阿菲拉斯", "巴琳达·斯通赫尔斯"),
}

# Split of the graded comp score: S-core coverage versus same-race concentration.
COMP_CORE_WEIGHT = 0.6

# Guide placement rule: amplifiers belong at position 5 (second from the right),
# rush / start-of-combat openers at position 0, deathrattle summons at the end.
_AMPLIFIER_NAMES = ("提图斯·瑞文戴尔", "布莱恩·铜须", "达卡莱附魔师",
                    "巴琳达·斯通赫尔斯", "小瞎眼")

_CORE_CIDS = {}


def _validate_core_cards():
    """Resolve every core name to a real in-pool cid; fail loudly on a stale name."""
    global _CORE_CIDS
    try:
        import taverngym
    except Exception as exc:  # the guide only exists to drive taverngym games
        raise RuntimeError(f"guide core validation needs taverngym: {exc}") from exc
    by_name = {}
    for entry in json.loads(taverngym.catalog_json()):
        if entry.get("in_pool") and entry.get("implemented", True):
            by_name.setdefault(entry.get("name_zh"), set()).add(entry.get("cid"))
    missing, cores = [], {}
    for race, names in GUIDE_CORE_NAMES.items():
        ids = set()
        for name in names:
            found = by_name.get(name)
            if not found:
                missing.append(name)
            else:
                ids |= found
        cores[race] = frozenset(ids)
    if missing:
        raise ValueError(f"STRATEGY_GUIDE core cards missing from the pool: {sorted(missing)}")
    _CORE_CIDS = cores


_validate_core_cards()


def _minion_text(minion):
    return " ".join(str(minion.get(k) or "") for k in
                    ("name_zh", "name", "text_zh", "text"))


def _guide_band(minion):
    name = minion.get("name_zh") or minion.get("name") or ""
    if name in _AMPLIFIER_NAMES:
        return "amplifier"
    text = _minion_text(minion)
    if "进击" in text or "战斗开始时" in text or "风怒" in text or "Rush" in text:
        return "front"
    if "甲虫" in text or "Beetle" in text:
        return "summon"
    if "亡语" in text and "召唤" in text:
        return "summon"
    return "carry"


def position_score(board):
    """0~1 match between the final board order and the guide placement bands."""
    n = len(board)
    if n < 2:
        return 0.0
    total = 0.0
    for i, minion in enumerate(board):
        p = i / (n - 1)
        band = _guide_band(minion)
        if band == "front":
            score = 1.0 - p
        elif band == "summon":
            score = p
        elif band == "amplifier":
            target = (n - 2) / (n - 1)
            score = 1.0 - abs(p - target) / max(target, 1.0 - target, 1e-6)
        else:
            score = 1.0 - abs(p - 0.5) / 0.5
        total += min(max(score, 0.0), 1.0)
    return total / n


def lineup_guide(board):
    """Comp score + placement score for one visible final board.

    The comp score is graded every game instead of gated on a coverage
    threshold: it blends how many of a comp's S-cores the board holds with how
    concentrated the board is in that comp's race (the guide's "don't spread
    across races" rule). Neutral minions such as Titus or Brann do not dilute
    the race share, because they are core to the comp too. Only board fields
    exposed by player_view() are read (cid / races / name / text), never hidden
    state.
    """
    minions = board or []
    cids = {m.get("cid") for m in minions if m.get("cid") is not None}
    raced = [m for m in minions if set(m.get("races") or []) - {"ALL"}]
    total = len(raced)
    best_race, best_score = None, 0.0
    for race, core in _CORE_CIDS.items():
        if not core:
            continue
        hits = len(core & cids)
        if not hits:
            continue
        coverage = hits / len(core)
        share = (sum(1 for m in raced if race in (m.get("races") or [])) / total) if total else 0.0
        score = COMP_CORE_WEIGHT * coverage + (1.0 - COMP_CORE_WEIGHT) * share
        if score > best_score:
            best_race, best_score = race, score
    return {
        "comp": best_race,
        "comp_score": round(best_score, 4),
        "position_score": round(position_score(minions), 4),
    }


T0_HERO = {
    "BG30_HERO_304": "marin",
    "BG31_HERO_005": "zerek",
    "TB_BaconShop_HERO_10": "gallywix",
    "TB_BaconShop_HERO_21": "akazamzarak",
    "BG25_HERO_100": "putricide",
}

GIFT_KEYWORDS = (
    ("refresh", ("刷新", "酒馆", "免费"), 1.6),
    ("economy", ("铸币", "金币", "铸币上限", "下回合", "两个回合", "经济"), 1.1),
    ("stats", ("+5/+5", "+5+5", "属性值", "身材", "抓取", "复制", "随从"), 0.8),
    ("keyword", ("圣盾", "风怒", "嘲讽", "复生", "剧毒", "潜行"), 0.45),
)


class GuideContext:
    """Cache each seat's player_view; full JSON serialization is expensive."""

    def __init__(self):
        self._cache = {}

    def snapshot(self, game, seat, turn, refresh=False):
        key = (seat, turn)
        if refresh or key not in self._cache:
            try:
                self._cache[key] = json.loads(game.player_view(seat))
            except Exception:
                self._cache[key] = None
        return self._cache[key]


def _me(view):
    return (view or {}).get("me") or {}


def _classify_gift_option(opt):
    text = " ".join(str(opt.get(k) or "") for k in ("name_zh", "text_zh", "name", "text"))
    for tag, keys, weight in GIFT_KEYWORDS:
        if any(k in text for k in keys):
            return tag, weight
    return None, 0.0


def guide_shapings(game, seat, mask, logits, ctx):
    """Tempo / dark-gift / hero / race weighting from the 10月 up-ladder guide."""
    tags = {}
    l = logits.copy()
    turn = int(game.turn)

    has_choose = bool(mask[ACT_CHOOSE_BASE:ACT_CHOOSE_BASE + 16].any())
    view = ctx.snapshot(game, seat, turn, refresh=has_choose)
    me = _me(view)

    hero = T0_HERO.get((me.get("hero") or {}).get("id"))
    if hero:
        tags[f"hero_{hero}"] = True

    health = int(me.get("health") or 30) + int(me.get("armor") or 0)
    tier = int(me.get("tier") or 1)
    gold = int(me.get("gold") or 0)
    upgrade_price = int(me.get("upgrade_price") or 0)
    races = view.get("lobby_races") or []
    race_best = max((RACE_SCORE.get(r, 3) for r in races), default=3)
    if race_best >= 5:
        tags["race_strong_pool"] = True

    low_hp = health <= 15
    dead_gold = upgrade_price > 0 and gold - upgrade_price < 3

    def up(delta):
        if mask[ACT_UPGRADE]:
            l[ACT_UPGRADE] += delta

    def push(delta, tag, act=ACT_REFRESH):
        if mask[act]:
            l[act] += delta
            tags[tag] = True

    if turn == 1 and tier < 2:
        up(3.0)
        tags["guide_T2_upgrade_t2"] = True

    if turn in (2, 3):
        tn = turn + 1
        if mask[ACT_DARK_GIFT]:
            l[ACT_DARK_GIFT] += 3.5
            tags[f"guide_T{tn}_dark_gift"] = True
        push(1.5, f"guide_T{tn}_refresh")

    if turn == 4:
        if tier < 3:
            up(2.0)
            tags["guide_T5_upgrade_t3"] = True
        if mask[ACT_DARK_GIFT]:
            l[ACT_DARK_GIFT] += 2.5
            tags["guide_T5_dark_gift_t3"] = True
        push(1.0, "guide_T5_refresh")

    if turn == 5 and tier < 4:
        up(2.0)
        tags["guide_T6_after_trinket_upgrade"] = True

    if turn == 6 and tier < 5:
        if low_hp:
            up(-1.5)
            tags["guide_T7_hold_low_hp"] = True
        else:
            up(1.8)
            tags["guide_T7_push_t5"] = True
    if turn == 6:
        push(1.0, "guide_T7_refresh")

    if 7 <= turn <= 9:
        if tier >= 6:
            up(-4.0)
            tags["guide_T8_no_t6"] = True
        elif tier >= 5:
            up(-3.0)
            tags["guide_T8_no_t6"] = True
        up(-1.0)
        push(1.5, "guide_T8_refresh_key")
        if mask[ACT_DARK_GIFT]:
            l[ACT_DARK_GIFT] += 1.0

    if dead_gold and turn <= 9 and mask[ACT_UPGRADE]:
        up(-2.5)
        tags["guide_no_upgrade_no_gold"] = True

    if has_choose:
        kind = ((me.get("pending") or {}).get("kind"))
        options = (me.get("pending") or {}).get("options") or []
        for i, opt in enumerate(options[:16]):
            ci = ACT_CHOOSE_BASE + i
            if ci >= ACTION_DIM or not mask[ci]:
                continue
            gtag, weight = _classify_gift_option(opt) if isinstance(opt, dict) else (None, 0.0)
            l[ci] += 0.3 + weight
            if gtag:
                tags[f"gift_{kind}_{gtag}"] = True
        if not options:
            for ci in range(ACT_CHOOSE_BASE, min(ACT_CHOOSE_BASE + 16, ACTION_DIM)):
                if mask[ci]:
                    l[ci] += 0.3

    if hero == "putricide":
        if turn == 4 and tier < 3:
            up(1.0)
            tags["hero_putricide_jump_t3"] = True
        for hp in (ACT_HERO_POWER_0, ACT_HERO_POWER_1):
            if mask[hp]:
                l[hp] += 1.2
    elif hero == "zerek":
        if 1 <= turn <= 6:
            for hp in (ACT_HERO_POWER_0, ACT_HERO_POWER_1):
                if mask[hp]:
                    l[hp] += 2.0
        if mask[ACT_DARK_GIFT] and turn <= 6:
            l[ACT_DARK_GIFT] += 1.0
    elif hero == "marin":
        if turn == 4:
            for hp in (ACT_HERO_POWER_0, ACT_HERO_POWER_1):
                if mask[hp]:
                    l[hp] += 2.5
            tags["hero_marin_trinket_t5"] = True
        if turn >= 4 and mask[ACT_REFRESH]:
            l[ACT_REFRESH] += 0.8
    elif hero == "gallywix":
        if gold <= 6:
            for si in range(ACT_SELL_BASE, ACT_SELL_BASE + 7):
                if mask[si]:
                    l[si] += 1.2
            tags["hero_gallywix_sell_economy"] = True
    elif hero == "akazamzarak":
        for hp in (ACT_HERO_POWER_0, ACT_HERO_POWER_1):
            if mask[hp]:
                l[hp] += 2.5 if turn <= 3 else 0.8
        if turn <= 3:
            tags["hero_akazamzarak_early_secret"] = True

    if race_best >= 5 and turn >= 2:
        for bi in range(ACT_BUY_BASE, ACT_BUY_BASE + 8):
            if mask[bi]:
                l[bi] += 0.5
    elif race_best <= 2 and turn >= 3 and mask[ACT_REFRESH]:
        l[ACT_REFRESH] += 0.4

    l[~mask] = -float("inf")
    return l, tags


# --- 《10月上分攻略》 + HSReplay 第14赛季补充表 ---
_JUMP_T3_HEROES = ("普崔塞德", "教授", "大鸟", "曲奇")
_KEY_CARD_PARTS = (
    "手速磁力", "活体艾泽里特", "酒馆强化", "吞噬酒馆", "指向性法术",
    "自伤提升属性", "无限经济亡灵", "关键词鱼人",
    "罗杰斯", "活化艾泽里特", "巴琳达", "奥术吸收",
    "纺织工", "时尚魅影", "丧钟死灵",
    "自动起床号", "砰砰箱",
    "飞行专家",
    "美味龙虾", "猎头狮鹫", "逐亡陆行鸟", "瑞文", "香蕉猛猿", "甲虫", "深潜巨兽",
    "神秘的克熙尔", "达卡莱", "亚煞极", "腐泥侵蚀", "守门融合怪", "克苏恩",
    "邪能野猪人", "鲜血宝石弹幕", "恶魔干扰者",
    "逃脱大师", "回溯", "铜须",
    "灰烬腐蚀者", "下水道逃生鱼人", "德鲁斯特堕落屠夫",
    "疑之影", "暴虐巨蝎", "牺牲的愤怒卫士", "无面转化者",
    "热气球测绘员", "魔鳍", "炫彩机器人", "怒胆喷毒鱼人",
    "极速野猪骑士", "上进的逃兵", "剃刀沼泽舞扇者", "无羁雷暴",
    "希望信使", "永恒骑士", "梦魇侵蚀怪", "赤红守备巨龙",
    "机智的机器人", "萨满招潮者", "卡雷苟斯", "戈德林",
    "铜须", "布莱恩·铜须", "猿", "暴怒的猿",
)

_TRINKET_TIERS = {
    "S": ("永恒肖像", "加重护手", "参训证书", "血缚耳环", "多彩罗盘恶魔",
          "神圣魔杖", "猪猪储蓄罐", "暮光神锤", "野猪之神标签"),
    "A": ("朝圣小鬼标签", "多彩罗盘野猪人", "袋中旋风", "多彩罗盘畸变怪",
          "透视玻璃杯", "怨毒熏香", "集市标签", "被诅咒的水晶", "珠宝盒",
          "吞魔之爪", "摧心怪标签", "红宝石獠牙", "回溯者肖像", "蛇首之杖",
          "多彩罗盘亡灵", "不祥之石", "滑翔龙翼", "辐光护手", "鬃尖笔墨套装",
          "腐蚀的节杖", "神秘墓碑", "巨龙头骨", "神圣重槌", "狮子鱼肖像",
          "天灾之杖", "泣血之心", "华丽的时钟", "舒适的棺椁", "吸魂器"),
    "B": ("鲜活气泡", "恶魔挂毯", "典狱长标签", "精神鞭笞者肖像", "多彩罗盘鱼人",
          "好斗的斥候肖像", "废铁回收机标签", "扩音机肖像", "死亡护命匣",
          "口袋工厂", "甲虫之戒", "水车", "神秘宝珠", "熊妈妈标签",
          "副厨师长标签", "艾泽拉斯星球仪", "黄金吊坠", "多彩之泪", "战吼图腾",
          "复苏之光", "螺号肖像", "魔化血刀", "漂浮蜡烛套装", "诺米标签",
          "闪光水晶", "腐蚀的铸币肖像"),
    "D": ("龙首法杖", "点金补给", "地精钱包", "摇滚音乐盒", "伦德尔标签",
          "爱心吊坠", "调酒机器人的油壶", "牧人号角", "多彩罗盘元素",
          "法术扳手", "大教堂模型", "磁感旋刃", "沉没的船锚", "冰寒之花",
          "防护龟壳", "投球手肖像", "上锁宝箱肖像", "商贩元素肖像",
          "满当当的钱包", "老旧的烛台", "诈骗犯肖像", "积雷标签", "古神信物",
          "捣蛋鬼标签", "戏法手套", "达拉然之眼", "异变神龛", "尤格糕点",
          "应急锯刃", "多彩罗盘海盗", "复用电池"),
    "F": ("军需官的铁钩",),
}
_TRINKET_SCORE = {"S": 0.8, "A": 0.5, "B": 0.2, "C": 0.0, "D": -0.3, "F": -0.6}

_GIFT_BONUS = {
    "超凡脱俗": 0.8, "泰坦之力": 0.7, "鹰身人之爪": 0.6, "死亡之拥": 0.6,
    "战争之痕": 0.6, "法术虹吸": 0.6, "不断复制": 0.6, "时光倒转": 0.5,
    "高超效率": 0.5, "死亡之口": 0.5, "魅影匪徒": 0.5, "神明崇拜": 0.5,
    "敏捷灵动": 0.45, "无懈可击": 0.45, "回荡恐怖": 0.4,
    "顽强抗性": 0.4, "进攻献祭": 0.4, "防御献祭": 0.4, "魔像秘术": 0.4,
    "暴烈毒性": 0.4, "融合怪": 0.35, "同类亲和": 0.35, "坚韧刚毅": 0.3,
    "刷新眼界": 0.3, "托雷斯的祝福": 0.3, "泰蕾苟萨的祝福": 0.3,
    "稳健成长": -0.2, "隐秘鬼祟": -0.1, "倾心于左": -0.1,
}


def article_shaping(view, turn, mask, logits):
    """Tempo, trinket, dark-gift and key-card rules the base shaper misses."""
    me = (view or {}).get("me") or {}
    hero = ((me.get("hero") or {}).get("name_zh") or "")
    hp = int(me.get("health") or 0) + int(me.get("armor") or 0)
    tier = int(me.get("tier") or 1)
    gold = int(me.get("gold") or 0)
    upgrade_price = int(me.get("upgrade_price") or 0)
    l = logits

    if mask[ACT_UPGRADE]:
        if turn == 2 and tier < 3 and not any(k in hero for k in _JUMP_T3_HEROES):
            l[ACT_UPGRADE] -= 2.5
        if turn == 3 and tier < 3:
            l[ACT_UPGRADE] += 2.0
        if turn == 6 and tier < 5 and hp <= 26:
            l[ACT_UPGRADE] -= 3.3
        if turn >= 10 and tier == 5 and upgrade_price and gold - upgrade_price < 3:
            l[ACT_UPGRADE] -= 2.5
        if hp <= 15 and turn < 6 and tier < 4:
            l[ACT_UPGRADE] -= 3.0

    if turn in (5, 8) or "trinket" in str((me.get("pending") or {}).get("kind") or ""):
        pending = me.get("pending") or {}
        kind = str(pending.get("kind") or "")
        for i, opt in enumerate((pending.get("options") or [])[:16]):
            ci = ACT_CHOOSE_BASE + i
            if ci >= len(mask) or not mask[ci] or not isinstance(opt, dict):
                continue
            name = opt.get("name_zh") or ""
            if "trinket" in kind or turn in (5, 8):
                for tier_name, names in _TRINKET_TIERS.items():
                    if any(n == name or n in name or name in n for n in names):
                        l[ci] += _TRINKET_SCORE[tier_name]
                        break
                cost = opt.get("cost")
                if turn == 5 and cost is not None:
                    if cost <= 2:
                        l[ci] += 0.3
                    elif cost == 3:
                        l[ci] += 0.1
                    else:
                        l[ci] -= 0.4
            else:
                for key, bonus in _GIFT_BONUS.items():
                    if key in name:
                        l[ci] += bonus
                        break

    races = set((view or {}).get("lobby_races") or [])
    for i, card in enumerate((me.get("shop") or [])[:8]):
        ai = ACT_BUY_BASE + i
        if ai >= len(mask) or not mask[ai] or not isinstance(card, dict):
            continue
        name = card.get("name_zh") or ""
        if turn >= 3 and any(k in name for k in _KEY_CARD_PARTS):
            card_races = set(card.get("races") or [])
            if not card_races or card_races & races:
                l[ai] += 0.5
        if card.get("owned") == 2:
            l[ai] += 0.25
    return l
