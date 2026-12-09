//! Pool counts below zero (platform history seats keep a stored human's pool copies even
//! when this game's pool lacks them, user 11-25 卡池份数可以通融一下): such a card is simply
//! not available. No panic, no wrap-around, no negative weight; the state round-trips.
mod common;
use common::*;
use taverngym::invariants::pool_balance;

#[test]
fn negative_pool_count_means_none_left() {
    let mut g = game(25110);
    g.players[0].tier = 1;
    let (a, b) = (g.universe[0], g.universe[1]);
    g.universe = vec![a, b];
    g.pool.counts[a.0 as usize] = -3;
    g.pool.counts[b.0 as usize] = 9;
    assert_eq!(g.pool.get(a), 0);
    assert!(!g.pool.take(a));
    assert_eq!(g.pool.counts[a.0 as usize], -3);
    for _ in 0..30 {
        g.players[0].shop.clear();
        g.with_recruit(0, |c| c.fill_shop(0));
        assert!(g.players[0].shop.iter().all(|s| s.item.card() != a));
    }
    // returned copies pay the deficit off first
    g.pool.put(a, 2);
    assert_eq!(g.pool.counts[a.0 as usize], -1);
    assert_eq!(g.pool.get(a), 0);
    g.pool.put(a, 2);
    assert_eq!(g.pool.get(a), 1);
    assert!(g.pool.take(a));
    assert_eq!(g.pool.get(a), 0);
    // a negative count survives JSON (saves, the platform's state edits)
    g.pool.counts[a.0 as usize] = -4;
    let back: taverngym::state::Pool =
        serde_json::from_str(&serde_json::to_string(&g.pool).unwrap()).unwrap();
    assert_eq!(back.counts[a.0 as usize], -4);
    assert_eq!(back.get(a), 0);
}

#[test]
fn pool_balance_counts_a_deficit_as_copies_held_beyond_the_pool() {
    let mut g = game(25111);
    let (held, initial) = pool_balance(&g);
    let c = g.universe[0];
    let n = g.pool.counts[c.0 as usize];
    // a copy held beyond an empty pool: pool -1, the player holds one more copy
    g.pool.counts[c.0 as usize] = -1;
    let mut m = minion(&mut g, 0, &db().get(c).id.clone());
    m.pool_copies = (n + 1) as u8;
    g.players[0].board.push(m);
    assert_eq!(pool_balance(&g), (held, initial));
}
