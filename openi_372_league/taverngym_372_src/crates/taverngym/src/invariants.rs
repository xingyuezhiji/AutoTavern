//! State invariants for fuzzing and tests. Not used on the RL hot path.

use crate::cards::{CardId, db};
use crate::engine::Game;
use crate::script::{flag, script};
use crate::state::{Item, Pending, Player};
use crate::types::PlayerId;

/// Structural checks that must hold between any two actions. Returns the violations.
pub fn check(g: &Game) -> Vec<String> {
    let mut bad = vec![];
    let mut eids = std::collections::HashSet::new();
    for p in &g.players {
        let who = p.id;
        if p.board.len() > g.cfg.board_size {
            bad.push(format!("p{who}: {} minions on the board", p.board.len()));
        }
        let hand_limit = if g.cfg.experimental_mode {
            g.cfg.hand_size.max(p.timewarp_hand_limit)
        } else {
            g.cfg.hand_size
        };
        if p.hand.len() > hand_limit {
            bad.push(format!("p{who}: {} cards in hand", p.hand.len()));
        }
        // Everything the player can act on fits the action space and the observation.
        use crate::actions::{N_CHOICE, N_POWERS, N_SHOP};
        use crate::obs::{N_QUESTS, N_SECRETS};
        let options = p.pending.last().map_or(0, |x| x.len());
        for (what, n, max) in [
            (
                "Tavern cards",
                p.shop.len(),
                g.cfg.shop_max_cards.min(N_SHOP),
            ),
            ("options", options, N_CHOICE),
            ("hero powers", p.powers.len(), N_POWERS),
            (
                "quests",
                p.quests.len(),
                if g.cfg.experimental_mode {
                    usize::MAX
                } else {
                    N_QUESTS
                },
            ),
            ("secrets", p.secrets.len(), N_SECRETS),
            ("trinkets", p.trinkets.len(), 8),
        ] {
            if n > max {
                bad.push(format!("p{who}: {n} {what} (the interface shows {max})"));
            }
        }
        if !(1..=7).contains(&p.tier) {
            bad.push(format!("p{who}: tier {}", p.tier));
        }
        if p.gold < 0 {
            bad.push(format!("p{who}: gold {}", p.gold));
        }
        // fork: rule-level invariants from card AH added to the structural ones.
        rule_checks(g, p, &mut bad);
        if p.alive && p.health <= 0 {
            bad.push(format!("p{who}: alive with {} Health", p.health));
        }
        let hand = p.hand.iter().filter_map(|h| h.item.as_minion());
        let shop = p.shop.iter().filter_map(|s| s.item.as_minion());
        for (zone, m) in p
            .board
            .iter()
            .map(|m| ("board", m))
            .chain(hand.map(|m| ("hand", m)))
            .chain(shop.map(|m| ("tavern", m)))
        {
            if !eids.insert(m.eid) {
                bad.push(format!("p{who}: duplicate eid {} ({})", m.eid, m.name()));
            }
            if m.atk < 0 || m.max_hp <= 0 || m.hp > m.max_hp {
                bad.push(format!(
                    "p{who} {zone}: {} is {}/{} (max {})",
                    m.name(),
                    m.atk,
                    m.hp,
                    m.max_hp
                ));
            }
            if zone == "board" && m.hp <= 0 {
                bad.push(format!("p{who}: dead {} on the board", m.name()));
            }
        }
    }
    let mut places: Vec<u8> = g
        .players
        .iter()
        .filter(|p| !p.alive)
        .map(|p| p.placement)
        .collect();
    places.sort_unstable();
    if places.windows(2).any(|w| w[0] == w[1]) {
        bad.push(format!("duplicate placements {places:?}"));
    }
    bad
}

/// Rule-level invariants (card AH's list, the ones a state alone can decide): a sound data
/// structure can still break a game rule.
fn rule_checks(g: &Game, p: &Player, bad: &mut Vec<String>) {
    let who = p.id;
    // The Boutique Rewards (Quaint Boutique / Jumbo Warehouse): a trinket offer on a turn of
    // their own, as early as the turn after a Quest is completed.
    let boutique = p.rewards.iter().any(|r| {
        matches!(
            db().get(*r).id.as_str(),
            "BG33_Reward_014" | "BG33_Reward_015"
        )
    });
    // AH 2: no Trinket is offered or owned before turn 5 (Marin's extra offer is the earliest),
    // except by a Boutique Reward.
    let offered = p
        .pending
        .iter()
        .any(|x| matches!(x, Pending::Trinket { .. }));
    if g.turn < 5 && !boutique && (offered || !p.trinkets.is_empty()) {
        bad.push(format!("p{who}: trinket before turn 5 (turn {})", g.turn));
    }
    // fork: AH "Trinkets on Turns 6 and 9 only, plus the hero's extra offer" (Marin's power on
    // Turn 5, Buttons' on Turn 8): a paid offer open on another turn. A Greater turn moved by
    // Ornate Clock and the Boutique Rewards (an offer on a turn of their own) are allowed. Turns 5
    // and 8 are allowed for everyone: the power that made the offer may be swapped right after
    // (Nguyen, Genn, Hero Power Discovers...), which the state no longer shows.
    if p.pending.iter().any(Pending::paid_trinket_offer) {
        let t = g.turn;
        let allowed = t == g.cfg.lesser_trinket_turn
            || t == g.cfg.greater_trinket_turn
            || (p.greater_turn > 0 && t == p.greater_turn)
            || t == 5
            || t == 8
            || boutique;
        if !allowed {
            bad.push(format!("p{who}: trinket offer on turn {t}"));
        }
    }
    // AH 4: the upgrade cost is never negative.
    if p.upgrade_cost < 0 {
        bad.push(format!("p{who}: upgrade cost {}", p.upgrade_cost));
    }
}

/// Each Hero Power slot of player `p` now: (card, uses this turn, uses allowed this turn). The
/// allowance is the script's uses plus the extra uses `Game::can_hero_power` grants (Sous Chef
/// Buddy on the board, golden: 2; Sous Chef Sticker); None for a passive power.
pub fn hero_power_limits(g: &Game, p: PlayerId) -> Vec<(CardId, u32, Option<u32>)> {
    let pl = &g.players[p];
    let extra: u32 = pl
        .board
        .iter()
        .filter(|m| m.is_card_id(crate::cardid!("BG21_HERO_020_Buddy")))
        .map(|m| if m.golden { 2 } else { 1 })
        .sum::<u32>()
        + pl.trinket_count(crate::cardid!("BG35_MagicItem_801"));
    pl.powers
        .iter()
        .map(|h| {
            let limit = script(h.card)
                .filter(|s| s.hero_power.is_some() && !s.has_flag(flag::PASSIVE))
                .map(|s| s.hero_power_uses + extra);
            (h.card, h.uses_turn, limit)
        })
        .collect()
}

/// fork: AH 7 as a step check (card BB; a state alone cannot decide it, card BC fuzz seed 733): a
/// Hero Power whose uses this turn went up during one action of `p` was under its allowance just
/// before (`before` = `hero_power_limits` then, same turn). The extra uses count when the power
/// is used: a Sous Chef that leaves the board afterwards does not make that use illegal.
pub fn check_hero_power_use(
    before: &[(CardId, u32, Option<u32>)],
    turn_before: u32,
    g: &Game,
    p: PlayerId,
) -> Vec<String> {
    if g.turn != turn_before {
        return vec![];
    }
    let mut bad = vec![];
    for ((card, uses, limit), h) in before.iter().zip(&g.players[p].powers) {
        if h.card == *card
            && h.uses_turn > *uses
            && let Some(limit) = limit
            && *uses >= *limit
        {
            bad.push(format!(
                "p{p}: Hero Power used again at {uses} uses of {limit} this turn ({})",
                db().get(*card).id
            ));
        }
    }
    bad
}

/// Pool copies: (copies in the pool and in every living player's zones, copies the lobby
/// started with). The two are equal whenever no choice is pending (options of an open
/// Discover hold copies outside these zones).
pub fn pool_balance(g: &Game) -> (u64, u64) {
    let initial: u64 = g
        .universe
        .iter()
        .map(|c| g.cfg.pool_copies_by_tier[(db().get(*c).tier as usize - 1).min(6)] as u64)
        .sum();
    // A count below zero (Pool) is copies held beyond the pool: summed signed.
    let mut held: i64 = g.pool.counts.iter().map(|n| i64::from(*n)).sum();
    let copies = |i: &Item| i.as_minion().map_or(0, |m| i64::from(m.pool_copies));
    for p in g.players.iter().filter(|p| p.alive) {
        held += p.board.iter().map(|m| i64::from(m.pool_copies)).sum::<i64>();
        held += p.hand.iter().map(|h| copies(&h.item)).sum::<i64>();
        held += p.shop.iter().map(|s| copies(&s.item)).sum::<i64>();
        held += p.hand_queue.iter().map(copies).sum::<i64>();
    }
    (held.max(0) as u64, initial)
}

/// Per-species conservation catches mixed triples returning copies to the wrong pool,
/// which the total-only check cannot detect. Call between choices, as for pool_balance.
pub fn pool_species_violations(g: &Game) -> Vec<String> {
    let mut held: Vec<i64> = g.pool.counts.iter().map(|n| i64::from(*n)).collect();
    for p in g.players.iter().filter(|p| p.alive) {
        for m in p
            .board
            .iter()
            .chain(p.hand.iter().filter_map(|h| h.item.as_minion()))
            .chain(p.shop.iter().filter_map(|s| s.item.as_minion()))
            .chain(p.hand_queue.iter().filter_map(Item::as_minion))
        {
            m.visit_pool_parts(|c, n| held[c.idx()] += i64::from(n));
        }
    }
    g.universe
        .iter()
        .filter_map(|c| {
            let initial = g.cfg.pool_copies_by_tier[(db().get(*c).tier as usize - 1).min(6)] as i64;
            (held[c.idx()] != initial)
                .then(|| format!("{}: pool {} != {initial}", db().get(*c).id, held[c.idx()]))
        })
        .collect()
}
