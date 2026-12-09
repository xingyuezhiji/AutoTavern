//! Patch 37.2 package "heroes": Eternus (Dawn of the Infinite) and Vanessa the Ringleader
//! (Strategic Edge).
//! Shared helpers: `super::preview` (mission, give_golden, cast_preferring, ...).

#[allow(unused_imports)]
use super::preview::*;
#[allow(unused_imports)]
use super::*;
use crate::cards::CardKind;
use crate::state::Pending;

/// Dawn of the Infinite: Gold to spend before the cards bought in the Major Timewarp unlock.
pub const ETERNUS_GOLD: i32 = 45;

fn passive(s: Script) -> Script {
    Script {
        flags: s.flags | flag::PASSIVE,
        hero_power_uses: 0,
        ..s
    }
}

/// Strategic Edge: the Tier it Discovers from, 1 + the minions bought this turn (`turn_data`),
/// at most the highest regular Tier.
fn strategic_edge_tier(c: &Ctx, side: Side, card: CardId) -> i32 {
    let top = i32::from(c.g.cfg.max_regular_tier);
    1i32.saturating_add(c.turn_data(side, card)).min(top)
}

/// Dawn of the Infinite, turn 1: skip the turn (no Gold) and visit the Major Timewarp. The power
/// remembers what the visit offered, to lock what was bought from it: `values` holds the offered
/// minions' ids (> 0) and the hand ids the player had before the visit (< 0, negated); `memory`
/// the offered non-minion cards. `level`: 0 = not visited, 1 = visited (cards not locked yet),
/// 2 = done.
fn eternus_visit(c: &mut Ctx, me: Me) {
    if c.g.turn != 1 {
        return;
    }
    let Some(p) = c.owner[me.side] else { return };
    if c.power_mut(me.side, me.card).is_none_or(|h| h.level != 0) {
        return;
    }
    {
        let pl = &mut c.g.players[p];
        pl.gold = 0;
        pl.skipping = true;
    }
    let mut values: Vec<i32> = c.g.players[p]
        .hand
        .iter()
        .map(|h| -(h.hid as i32))
        .collect();
    let mut memory: Vec<CardId> = vec![];
    let depth = c.g.players[p].pending.len();
    // Cards of any type of the lobby, though the warband is empty (user ruling 11-29).
    super::timewarp::open_with(c, me.side, true, true);
    if c.g.players[p].pending.len() > depth
        && let Some(Pending::Timewarp { options, .. }) = c.g.players[p].pending.last()
    {
        for (item, _) in options {
            match item {
                Item::Minion(m) => values.push(m.eid as i32),
                other => memory.push(other.card()),
            }
        }
    }
    if let Some(h) = c.power_mut(me.side, me.card) {
        h.level = 1;
        h.values = values;
        h.memory = memory;
    }
}

/// Dawn of the Infinite: lock the cards bought in the turn-1 visit until 45 Gold (what is left
/// of it) is spent. Runs at the end of turn 1, or at the next turn start when the turn ended
/// without its end-of-turn effects.
fn eternus_lock(c: &mut Ctx, me: Me) {
    let Some(h) = c.power_mut(me.side, me.card) else {
        return;
    };
    if h.level != 1 {
        return;
    }
    h.level = 2;
    let values = std::mem::take(&mut h.values);
    let memory = std::mem::take(&mut h.memory);
    let left = (ETERNUS_GOLD - h.counter).max(0);
    if left == 0 {
        return;
    }
    let Some(pl) = c.player_ref(me.side) else {
        return;
    };
    let bought: Vec<EntityId> = pl
        .hand
        .iter()
        .filter(|x| !x.held)
        .filter(|x| match &x.item {
            Item::Minion(m) => values.contains(&(m.eid as i32)),
            other => memory.contains(&other.card()) && !values.contains(&-(x.hid as i32)),
        })
        .map(|x| x.hid)
        .collect();
    for hid in bought {
        super::hold_in_hand(c, me.side, hid, left, me.card);
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Vanessa the Ringleader - Strategic Edge: Discover a Tier 1 minion, a Tier higher for
        // each minion you bought this turn (up to the highest regular Tier).
        (
            "PREVIEW_300p",
            Script {
                hero_power: Some(|c, me, _| {
                    let tier = strategic_edge_tier(c, me.side, me.card);
                    c.discover_minion(me.side, me.card, 3, |d| i32::from(d.tier) == tier);
                }),
                on_event: Some(|c, me, e| {
                    if let Event::Bought { side, card, .. } = e
                        && *side == me.side
                        && db().get(*card).kind == CardKind::Minion
                    {
                        c.add_turn_data(me.side, me.card, 1);
                    }
                }),
                listens: ev::BOUGHT,
                // "Discover a Tier 1 minion. (Improved by each minion you've bought this
                // turn!)"
                shown: Some(|c, sh| vec![strategic_edge_tier(c, sh.side, sh.card)]),
                ..E
            },
        ),
        // Eternus - Dawn of the Infinite: skip your first turn to visit the Major Timewarp
        // instead. Lock cards you buy there until you spend 45 Gold. The locked cards are held
        // hand cards (`HandCard::held_gold`, `release_ready_held`); `counter` = Gold spent, for
        // "(45 left!)".
        (
            "PREVIEW_301p",
            passive(Script {
                start_of_turn: Some(|c, me| {
                    eternus_lock(c, me);
                    eternus_visit(c, me);
                }),
                end_of_turn: Some(eternus_lock),
                on_event: Some(|c, me, e| {
                    let Event::GoldSpent { side, amount } = e else {
                        return;
                    };
                    if *side != me.side {
                        return;
                    }
                    if let Some(h) = c.power_mut(me.side, me.card) {
                        h.counter = h.counter.saturating_add(*amount).min(ETERNUS_GOLD);
                    }
                }),
                listens: ev::GOLD_SPENT,
                // "Skip your first turn to visit the Major Timewarp instead. Lock cards you buy
                // until you spend 45 Gold. (45 left!)"
                shown: Some(|c, sh| {
                    vec![ETERNUS_GOLD, super::heroes::shown_left(c, sh, ETERNUS_GOLD)]
                }),
                ..E
            }),
        ),
    ]
}
