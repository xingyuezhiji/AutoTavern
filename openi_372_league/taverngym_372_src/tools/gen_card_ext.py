# -*- coding: utf-8 -*-
"""Card BE: extra card attribute columns from our card I table (hsjson 254477) ->
crates/taverngym/data/card_ext.json.

usage: python tools/gen_card_ext.py [features.jsonl]

The vocabulary only grows, like the card registry: values already in card_ext.json keep their
position, new ones are appended (and need `card_attrs::EXT_F` raised), so attribute columns never
move. Cards are keyed by hsjson cardId (TavernGym ids are the same; golden cards use the normal
card's row)."""
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates" / "taverngym" / "data" / "card_ext.json"
SRC = r"D:\user\data\card-features\254477\features.jsonl"
FIELDS = ["spell_school", "keywords_ref", "triggers", "effects", "races_mentioned"]


def values(v):
    return [p for p in str(v).split("|") if p] if v not in (None, "") else []


def main():
    src = Path(sys.argv[1] if len(sys.argv) > 1 else SRC)
    raw = src.read_bytes()
    rows = [json.loads(l) for l in raw.decode("utf-8").splitlines() if l.strip()]
    old = json.loads(OUT.read_text(encoding="utf-8")) if OUT.exists() else {"vocab": {}}
    vocab = {}
    for f in FIELDS:
        known = list(old["vocab"].get(f, []))
        seen = sorted({x for r in rows for x in values(r.get(f))} - set(known))
        vocab[f] = known + seen
    cards = {}
    for r in sorted(rows, key=lambda r: r["cardId"]):
        e = {f: values(r.get(f)) for f in FIELDS if values(r.get(f))}
        cards[r["cardId"]] = e
    out = {
        "source": str(src),
        "source_sha256": hashlib.sha256(raw).hexdigest(),
        "fields": FIELDS,
        "vocab": vocab,
        "cards": cards,
    }
    text = json.dumps(out, ensure_ascii=False, separators=(",", ":"), sort_keys=False)
    OUT.write_text(text + "\n", encoding="utf-8")
    print(f"wrote {OUT}: {len(cards)} cards, columns {sum(len(v) for v in vocab.values())}")


if __name__ == "__main__":
    main()
