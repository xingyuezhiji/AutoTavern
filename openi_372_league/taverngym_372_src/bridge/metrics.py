# -*- coding: utf-8 -*-
"""Card Z2 step 5: card P (our engine) vs TavernGym bridge on the same combats."""

import collections
import json
import math
import sys

pc_path, br_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3]


def load(p):
    with open(p, encoding="utf-8-sig") as f:
        return [json.loads(l) for l in f if l.strip()]


ours = {r["id"]: r for r in load(pc_path)}
tg = {r["id"]: r for r in load(br_path)}
CLS = ["win", "tie", "loss"]


def probs_tg(r):
    n = r["n"]
    return {"win": r["win"] / n, "tie": r["tie"] / n, "loss": r["loss"] / n}, n


def brier(p, actual):
    return sum((p[c] - (1.0 if c == actual else 0.0)) ** 2 for c in CLS)


def argmax(p):
    return max(CLS, key=lambda c: (p[c], -CLS.index(c)))


rows = []
only_ours = only_tg = 0
tg_skip = collections.Counter()
gap_list = collections.Counter()
gap_combats = collections.defaultdict(set)
for cid, b in tg.items():
    if b.get("skip") == "card_unmapped":
        for g in b["gaps"]:
            gap_list[(g["id"], g["reason"])] += 1
            gap_combats[g["reason"]].add(cid)
for cid in sorted(set(ours) | set(tg)):
    o, b = ours.get(cid), tg.get(cid)
    o_ok = o is not None
    b_ok = b is not None and b.get("skip") is None
    if b is not None and b.get("skip") is not None:
        tg_skip[b["skip"]] += 1
    if o_ok and not b_ok:
        only_ours += 1
        continue
    if b_ok and not o_ok:
        only_tg += 1
        continue
    if not (o_ok and b_ok):
        continue
    actual = o["actual"]
    po = {"win": o["p_win"], "tie": o["p_tie"], "loss": o["p_loss"]}
    pt, n = probs_tg(b)
    k = b[actual]
    rows.append(
        {
            "id": cid,
            "round": o["round"],
            "actual": actual,
            "complete": bool(o["complete"]),
            "bridge_complete": bool(b["bridge_complete"]),
            "brier_o": o["brier"],
            "brier_t": brier(pt, actual),
            "ll_o": o["loglik"],
            "ll_t": math.log((k + 0.5) / (n + 1.5)),
            "agree_o": argmax(po) == actual,
            "agree_t": argmax(pt) == actual,
            "p_o": o["p_actual"],
            "p_t": pt[actual],
            "involved": o.get("involved"),
            "bridge_missing": b["bridge_missing"],
            "truncated_t": b.get("truncated", 0),
            "signed": o.get("actual_signed_damage"),
        }
    )


def group(name, rs):
    if not rs:
        return {"group": name, "n": 0}
    m = len(rs)
    return {
        "group": name,
        "n": m,
        "brier_o": round(sum(r["brier_o"] for r in rs) / m, 4),
        "brier_t": round(sum(r["brier_t"] for r in rs) / m, 4),
        "ll_o": round(sum(r["ll_o"] for r in rs), 2),
        "ll_t": round(sum(r["ll_t"] for r in rs), 2),
        "agree_o": round(sum(r["agree_o"] for r in rs) / m, 4),
        "agree_t": round(sum(r["agree_t"] for r in rs) / m, 4),
    }


groups = [
    group("全部 (两边都可跑)", rows),
    group("卡P 信息完整", [r for r in rows if r["complete"]]),
    group("卡P 信息不完整", [r for r in rows if not r["complete"]]),
    group(
        "卡P 完整 且 bridge 无转换缺失",
        [r for r in rows if r["complete"] and r["bridge_complete"]],
    ),
    group(
        "卡P 完整 但 bridge 有转换缺失",
        [r for r in rows if r["complete"] and not r["bridge_complete"]],
    ),
]
top = sorted(rows, key=lambda r: (-abs(r["p_o"] - r["p_t"]), r["id"]))[:20]
miss = collections.Counter()
for r in rows:
    for m in r["bridge_missing"]:
        key = (
            m.split(":")[0]
            if not m.startswith(("my:", "opp:"))
            else ":".join(m.split(":")[:2])
        )
        miss[key] += 1
out = {
    "ours_runnable": len(ours),
    "tg_runnable": sum(1 for b in tg.values() if b.get("skip") is None),
    "both": len(rows),
    "only_ours": only_ours,
    "only_tg": only_tg,
    "tg_skip": dict(tg_skip),
    "groups": groups,
    "gap_by_reason_combats": {k: len(v) for k, v in gap_combats.items()},
    "gap_list": [
        {"id": k[0], "reason": k[1], "combats": v} for k, v in gap_list.most_common()
    ],
    "bridge_missing_counts": dict(miss.most_common()),
    "truncated_combats_tg": sum(1 for r in rows if r["truncated_t"]),
    "top20": [
        {
            k: r[k]
            for k in (
                "id",
                "round",
                "actual",
                "signed",
                "complete",
                "p_o",
                "p_t",
                "brier_o",
                "brier_t",
                "bridge_missing",
                "involved",
            )
        }
        for r in top
    ],
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=1)
print(
    json.dumps(
        {
            k: out[k]
            for k in (
                "ours_runnable",
                "tg_runnable",
                "both",
                "only_ours",
                "only_tg",
                "tg_skip",
                "groups",
                "gap_by_reason_combats",
                "truncated_combats_tg",
                "bridge_missing_counts",
            )
        },
        ensure_ascii=False,
        indent=1,
    )
)
