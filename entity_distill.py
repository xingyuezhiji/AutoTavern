#!/usr/bin/env python3
"""Distil a policy checkpoint into the paper's 18M entity transformer.

TavernAgent (arXiv:2610.33845) is an entity transformer, d=384 / 8 layers /
8 heads, 18M parameters, trained with PPO. Our shipped checkpoint is a 2.9M MLP,
so a straight architecture swap cannot reuse its weights. This script plays games
with the MLP teacher, records the learner states, and trains the transformer to
match the teacher's masked action distribution; the result is a warm start that
PPO can fine-tune (the same role tavern_bc_policy.pt plays for the MLP).

Only fields the runtime sees are used: observe2 features, card ids, legal mask.
"""
from __future__ import annotations

import argparse
import json
import time
from pathlib import Path

import numpy as np
import torch

import ppo_league as L
from tavern_bc_runtime import ModelConfig, TavernBCPolicy


def collect(teacher, games, seed, mix, device):
    payload = torch.load(teacher, map_location="cpu", weights_only=False)
    pool = L.build_pool(payload, device)
    critic = L.ValueNet().to(device)
    t0 = time.time()
    rows, placements, profiles, audit = L.rollout(
        L.load_policy(teacher, device)[0], critic, pool, games, seed, device,
        stochastic=False, mix=L.parse_mix(mix), rules=L.BoardRules(),
        record=True)
    feats, cards, masks = [], [], []
    for episode in rows:
        for feat, card, mask, _action, _logp, _value in episode:
            feats.append(feat)
            cards.append(card)
            masks.append(mask)
    feats = np.asarray(feats, dtype="float16")
    cards = np.asarray(cards, dtype="int32")
    masks = np.asarray(masks, dtype="bool")
    print(f"[distill] {len(feats)} decisions from {games} games in {time.time() - t0:.0f}s", flush=True)
    return feats, cards, masks, placements, profiles


def teacher_logits(model, feats, cards, masks, device, batch=512):
    out = np.empty((len(feats), 245), dtype="float32")
    with torch.no_grad():
        for start in range(0, len(feats), batch):
            end = min(len(feats), start + batch)
            f = torch.from_numpy(feats[start:end].astype("float32")).to(device)
            c = torch.from_numpy(cards[start:end].astype("int64")).to(device)
            m = torch.from_numpy(masks[start:end]).to(device)
            out[start:end] = model(f, c).masked_fill(~m, -1e9).cpu().numpy()
    return out


def evaluate_agreement(student, feats, cards, masks, targets, device, batch=256):
    student.eval()
    agree = 0
    total = 0
    with torch.no_grad():
        for start in range(0, len(feats), batch):
            end = min(len(feats), start + batch)
            f = torch.from_numpy(feats[start:end].astype("float32")).to(device)
            c = torch.from_numpy(cards[start:end].astype("int64")).to(device)
            m = torch.from_numpy(masks[start:end]).to(device)
            logits = student(f, c).masked_fill(~m, -1e9)
            want = torch.from_numpy(targets[start:end]).to(device).argmax(-1)
            agree += int((logits.argmax(-1) == want).sum())
            total += end - start
    return agree / max(total, 1)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--teacher", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--games", type=int, default=160)
    ap.add_argument("--seed", type=int, default=880001)
    ap.add_argument("--mix", default="bot:0.25,end:0.05,bc3m:0.3,guided:0.4")
    ap.add_argument("--dim", type=int, default=384)
    ap.add_argument("--layers", type=int, default=8)
    ap.add_argument("--heads", type=int, default=8)
    ap.add_argument("--epochs", type=int, default=3)
    ap.add_argument("--batch", type=int, default=256)
    ap.add_argument("--lr", type=float, default=6e-4)
    ap.add_argument("--val-games", type=int, default=32)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--device", default="cpu")
    args = ap.parse_args()

    torch.set_num_threads(args.threads)
    device = torch.device(args.device)
    torch.manual_seed(args.seed)

    feats, cards, masks, placements, _ = collect(
        args.teacher, args.games, args.seed, args.mix, device)
    vf, vc, vm, vp, _ = collect(
        args.teacher, args.val_games, args.seed + 1, args.mix, device)

    cfg = ModelConfig(architecture="entity_transformer", transformer_dim=args.dim,
                      transformer_layers=args.layers, transformer_heads=args.heads,
                      dropout=0.0)
    student = TavernBCPolicy(cfg).to(device)
    n = sum(p.numel() for p in student.parameters())
    print(f"[distill] student entity_transformer params={n / 1e6:.2f}M", flush=True)

    teacher = L.load_policy(args.teacher, device)[0]
    targets = teacher_logits(teacher, feats, cards, masks, device)
    val_targets = teacher_logits(teacher, vf, vc, vm, device)
    before = evaluate_agreement(student, vf, vc, vm, val_targets, device)
    print(f"[distill] initial val top-1 agreement={before:.3f}", flush=True)

    optimiser = torch.optim.AdamW(student.parameters(), lr=args.lr, weight_decay=1e-4)
    total_steps = args.epochs * max(1, len(feats) // args.batch)
    sched = torch.optim.lr_scheduler.OneCycleLR(
        optimiser, max_lr=args.lr, total_steps=total_steps, pct_start=0.1)
    order = np.random.default_rng(args.seed).permutation(len(feats))
    step = 0
    for epoch in range(args.epochs):
        student.train()
        running = 0.0
        t0 = time.time()
        for start in range(0, len(order) - args.batch + 1, args.batch):
            idx = order[start:start + args.batch]
            f = torch.from_numpy(feats[idx].astype("float32")).to(device)
            c = torch.from_numpy(cards[idx].astype("int64")).to(device)
            m = torch.from_numpy(masks[idx]).to(device)
            logits = student(f, c).masked_fill(~m, -1e9)
            logp = torch.log_softmax(logits, -1)
            teacher_p = torch.softmax(torch.from_numpy(targets[idx]).to(device), -1)
            loss = -(teacher_p * logp).sum(-1).mean()
            optimiser.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(student.parameters(), 1.0)
            optimiser.step()
            sched.step()
            step += 1
            running += float(loss)
        agree = evaluate_agreement(student, vf, vc, vm, val_targets, device)
        print(f"[distill] epoch={epoch + 1}/{args.epochs} loss={running / max(step, 1):.4f} "
              f"val_agreement={agree:.3f} ({time.time() - t0:.0f}s)", flush=True)

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    payload = torch.load(args.teacher, map_location="cpu", weights_only=False)
    torch.save({
        "model_type": "TavernBCPolicy",
        "model_config": cfg.__dict__,
        "state_dict": {k: v.detach().to(torch.float16).cpu()
                       for k, v in student.state_dict().items()},
        "storage_dtype": "float16",
        "ruleset_id": payload.get("ruleset_id"),
        "catalog_sha256": payload.get("catalog_sha256"),
        "taverngym_build_info": payload.get("taverngym_build_info"),
        "train_args": {"distilled_from": str(args.teacher), "games": args.games,
                       "mix": args.mix, "epochs": args.epochs,
                       "decisions": int(len(feats))},
        "metrics": {"teacher_placements": placements, "val_placements": vp},
    }, out)
    size = out.stat().st_size / 1e6
    print(f"[distill] wrote {out} ({size:.1f} MB) agreement={before:.3f}->{agree:.3f}", flush=True)


if __name__ == "__main__":
    main()
