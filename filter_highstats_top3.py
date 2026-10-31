#!/usr/bin/env python3
"""Filter pure-bot replay logs: keep only games where top-3 players each have at least one minion with total stats ≥ 500.

Reads lines of JSON records (arena replay lines, league audit dumps), writes kept records to stdout.
"""
import json, sys, os
import taverngym

POISON_KEYWORDS = {"VENOMOUS","POISONOUS","剧毒","Poisonous"}
BEETLE_NAMES = {"Beetle","甲虫"}

def _qualify_lineup(board):
    """Return True if lineup qualifies: poison ≥4 OR standard ≥3 ×500+ OR beetle ≥3 × stats≥400."""
    n_poison = sum(1 for mn in board if set((mn.get('keywords') or [])) & POISON_KEYWORDS)
    if n_poison >= 4:
        return True
    n_big5 = sum(1 for mn in board if (mn.get('attack',0)+mn.get('health',0)) >= 500)
    if n_big5 >= 3:
        return True
    n_beetle4 = sum(1 for mn in board if ((mn.get('name') or "") in BEETLE_NAMES or (mn.get('name_zh') or "") in BEETLE_NAMES) and (mn.get('attack',0)+mn.get('health',0)) >= 400)
    if n_beetle4 >= 3:
        return True
    return False

def main(src):
    kept = total = 0
    for ln, line in enumerate(open(src, encoding='utf-8', errors='replace'), 1):
        line = line.strip()
        if not line: continue
        try:
            rec = json.loads(line)
        except Exception:
            continue
        total += 1
        if 'type' in rec and rec['type'] == 'match_finished':
            game = taverngym.Game(seed=0)
            game.restore(bytes.fromhex(rec.get('replay','')))
        elif 'replay' in rec:
            game = taverngym.Game(seed=0)
            game.restore(bytes.fromhex(rec['replay']))
        else:
            continue
        final = [game.placements()[i] for i in range(8)]
        ok = all(
            _qualify_lineup(json.loads(game.player_view(s)).get('me',{}).get('board',[]))
            for s, p in enumerate(final) if p <= 3
        )
        if ok:
            print(json.dumps(rec, ensure_ascii=False))
            kept += 1
    print(f"[stats] total={total} kept={kept} kept_pct={100.*kept/max(total,1):.2f}%", file=sys.stderr)

if __name__ == "__main__":
    main(sys.argv[1])
