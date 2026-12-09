# -*- coding: utf-8 -*-
"""Patch-preview cards: tools/overlays/preview.json -> crates/taverngym/data/cards.json.

Run from the repo root:  python3 tools/preview_cards.py
Idempotent: a card already in cards.json is updated in place (its registry position is kept),
a new one is appended after the existing table (normal form, then golden form), so every
existing card id / observation index stays where it was (cards::FROZEN_LEN).

preview.json:
{
  "meta": {"preview": "37.2 preview"},
  "cards": [
    {"id": "PREVIEW_001", "kind": "minion", "name_zh": "...", "name": "...", "tier": 3,
     "atk": 3, "hp": 4, "races": ["MURLOC"], "keywords": ["BATTLECRY"],
     "text_zh": "...", "text": "English text if published (else left = text_zh)",
     "pools": ["minion"],
     "golden": {"text_zh": "...", "text": "..."},        # optional; atk/hp default x2
     "source": "https://...", "status": "preview, values unconfirmed"}  # kept out of cards.json
  ],
  "pools": {"minion": {"add": [], "remove": []}},        # optional, same as patch overlays
  "changes": {"BG28_814": {"cost": 2}}                    # optional: fields of existing cards
}
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from gen_carddb import OUT, apply_overlay, render  # noqa: E402

SPEC = ROOT / "tools" / "overlays" / "preview.json"
PREFIX = "PREVIEW_"
DBF_BASE = 990000
META_ONLY = {"source", "status", "golden"}
DEFAULTS = {
    "kind": "minion",
    "name": "",
    "name_zh": "",
    "tier": 1,
    "atk": 0,
    "hp": 0,
    "armor": 0,
    "cost": 3,
    "races": [],
    "assoc": [],
    "keywords": [],
    "pools": [],
    "text": "",
    "text_zh": "",
}


def records(spec, n):
    """The normal and golden records of one preview card (`n` = its index, for the dbf)."""
    cid = spec["id"]
    if not cid.startswith(PREFIX) or cid.endswith("_G"):
        raise SystemExit(
            f"{cid}: preview ids are {PREFIX}<NNN> (golden added automatically)"
        )
    base = {**DEFAULTS, **{k: v for k, v in spec.items() if k not in META_ONLY}}
    if not base["text"]:
        base["text"] = base["text_zh"]
    minion = base["kind"] == "minion"
    normal = {
        **base,
        "dbf": DBF_BASE + 2 * n,
        "golden": f"{cid}_G" if minion else "",
        "normal": "",
    }
    if "minion" in normal["pools"]:
        normal["pool_tag"] = 1
    normal["reachable"] = bool(normal["pools"])
    out = [normal]
    if minion:
        g = spec.get("golden", {})
        golden = {
            **base,
            "id": f"{cid}_G",
            "dbf": DBF_BASE + 2 * n + 1,
            "golden": "",
            "normal": cid,
            # Golden Timewarp cards carry the pool tag too, like the official ones.
            "pools": ["timewarp"] if "timewarp" in normal["pools"] else [],
            "pool_tag": 0,
            "reachable": normal["reachable"],
            "atk": g.get("atk", 2 * base["atk"]),
            "hp": g.get("hp", 2 * base["hp"]),
            "text_zh": g.get("text_zh", base["text_zh"]),
            "text": g.get("text", g.get("text_zh", base["text"])),
        }
        out.append(golden)
    return out


def main():
    spec = json.loads(SPEC.read_text())
    db = json.loads(OUT.read_text())
    pos = {c["id"]: i for i, c in enumerate(db["cards"])}
    ids = [c["id"] for c in spec["cards"]]
    dup = {i for i in ids if ids.count(i) > 1}
    if dup:
        raise SystemExit(f"duplicate preview ids: {sorted(dup)}")
    added = updated = 0
    for n, card in enumerate(spec["cards"]):
        for rec in records(card, n):
            if rec["id"] in pos:
                db["cards"][pos[rec["id"]]] = rec
                updated += 1
            else:
                pos[rec["id"]] = len(db["cards"])
                db["cards"].append(rec)
                added += 1
    # A preview card dropped from preview.json keeps its registry slot, out of every pool.
    listed = {r for c in spec["cards"] for r in (c["id"], c["id"] + "_G")}
    for c in db["cards"]:
        if c["id"].startswith(PREFIX) and c["id"] not in listed:
            c["pools"], c["pool_tag"], c["reachable"] = [], 0, False
    # "changes": field changes of cards already in the table (same format as patch overlays).
    db = apply_overlay(
        db,
        {
            "cards": spec.get("changes", {}),
            "pools": spec.get("pools", {}),
            "meta": spec.get("meta", {}),
        },
    )
    db["meta"]["count"] = len(db["cards"])
    OUT.write_text(render(db))
    print(
        f"preview: {added} added, {updated} updated, table {len(db['cards'])} cards -> {OUT}"
    )


if __name__ == "__main__":
    main()
