//! 37.2 counter rules through the platform's action path (`Game::apply_index`, the flat action
//! index the Python `step` takes): Mission progress is kept across buys and turns and only
//! moves while the minion is on the board; a triple keeps the highest progress of its three
//! copies (a completed Mission counts as none); a repeating "after N ..." counter resets only
//! when it fires.

mod common;
use common::*;
use serde_json::Value;
use taverngym::debug::view;
use taverngym::state::ShopSlot;

const ARTISAN: &str = "PREVIEW_037";
const GARDENER: &str = "PREVIEW_023";
const SKELETON: &str = "BG_ICC_026t";
const BANANA: &str = "BG28_897";

fn act(g: &mut Game, a: Action) {
    g.apply_index(0, a.encode()).unwrap();
}

/// Put one card in the Tavern and buy it through the action index.
fn buy_one(g: &mut Game, id: &str) {
    let m = minion(g, 0, id);
    let item = if db().get(cid(id)).is_minion() {
        Item::Minion(m.clone())
    } else {
        Item::Spell { card: cid(id), data: 0 }
    };
    g.players[0].shop = vec![ShopSlot::new(m.eid, item)];
    g.players[0].gold = 99;
    act(g, Action::Buy(0));
}

fn board_progress(g: &Game, i: usize) -> (Value, Value) {
    let v = view(g, 0)["me"]["board"][i].clone();
    (v["mission_progress"].clone(), v["mission_done"].clone())
}

fn discovers(g: &Game) -> usize {
    g.players[0]
        .pending
        .iter()
        .filter(|p| matches!(p, Pending::Discover { .. }))
        .count()
}

fn with_counter(g: &mut Game, id: &str, n: i32) -> Minion {
    let mut m = minion(g, 0, id);
    m.counter = n;
    m
}

/// Three copies (two on the board, one added to the hand) merged by the engine's triple check;
/// the Golden is played from the hand through the action index.
fn triple_and_play(g: &mut Game, id: &str, counters: [i32; 3]) {
    g.cfg.triple_copies = 3;
    let a = with_counter(g, id, counters[0]);
    let b = with_counter(g, id, counters[1]);
    let c3 = with_counter(g, id, counters[2]);
    g.players[0].board = vec![a, b];
    g.with_recruit(0, |c| {
        c.add_to_hand(0, Item::Minion(c3));
        c.check_triples(0);
    });
    assert!(g.players[0].board.is_empty(), "the triple took both board copies");
    let hand = g.players[0]
        .hand
        .iter()
        .position(|h| h.item.as_minion().is_some_and(|m| m.golden))
        .expect("a Golden in hand");
    act(g, Action::Play { hand, pos: 0 });
    while discovers(g) > 0 || !g.players[0].pending.is_empty() {
        act(g, Action::Choose(0)); // the Triple Reward Discover
    }
    assert!(g.players[0].board[0].golden);
}

#[test]
fn artisan_counts_minion_and_spell_buys_across_turns() {
    let mut g = game(37201);
    set_board(&mut g, 0, &[ARTISAN, "PREVIEW_037_G"]);
    buy_one(&mut g, SKELETON);
    buy_one(&mut g, BANANA);
    assert_eq!(board_progress(&g, 0).0, 2);
    assert_eq!(board_progress(&g, 1).0, 2);
    end_turn_all(&mut g);
    assert_eq!(board_progress(&g, 0).0, 2, "progress is kept across turns");
    assert_eq!(board_progress(&g, 1).0, 2);
    buy_one(&mut g, SKELETON);
    buy_one(&mut g, BANANA);
    assert_eq!(board_progress(&g, 0).0, 4);
    buy_one(&mut g, SKELETON);
    assert_eq!(board_progress(&g, 0), (Value::from(5), Value::from(true)));
    assert_eq!(board_progress(&g, 1), (Value::from(5), Value::from(true)));
    assert_eq!(discovers(&g), 3, "1 Discover + 2 for the Golden");
}

#[test]
fn artisan_in_hand_does_not_count() {
    let mut g = game(37202);
    let m = minion(&mut g, 0, ARTISAN);
    g.with_recruit(0, |c| c.add_to_hand(0, Item::Minion(m)));
    buy_one(&mut g, SKELETON);
    let art = g.players[0]
        .hand
        .iter()
        .find_map(|h| h.item.as_minion().filter(|m| m.card == cid(ARTISAN)))
        .unwrap();
    assert_eq!(art.counter, 0);
}

#[test]
fn artisan_triple_keeps_the_highest_progress_then_advances() {
    let mut g = game(37203);
    triple_and_play(&mut g, ARTISAN, [2, 4, 0]);
    assert_eq!(board_progress(&g, 0), (Value::from(4), Value::from(false)));
    let zh = view(&g, 0)["me"]["board"][0]["text_zh"].as_str().unwrap().to_string();
    assert!(zh.contains("还剩1"), "{zh}");
    buy_one(&mut g, SKELETON);
    assert_eq!(board_progress(&g, 0), (Value::from(5), Value::from(true)));
    assert_eq!(discovers(&g), 2, "the Golden Discovers twice");
}

#[test]
fn artisan_triple_ignores_a_completed_copy() {
    let mut g = game(37204);
    triple_and_play(&mut g, ARTISAN, [5, 3, 0]);
    assert_eq!(board_progress(&g, 0), (Value::from(3), Value::from(false)));
}

#[test]
fn artisan_triple_by_buying_the_third_copy() {
    let mut g = game(37205);
    g.cfg.triple_copies = 3;
    let a = with_counter(&mut g, ARTISAN, 1);
    let b = with_counter(&mut g, ARTISAN, 2);
    g.players[0].board = vec![a, b];
    // The buy counts for both board copies (2, 3) before they merge with the bought one.
    buy_one(&mut g, ARTISAN);
    let gold = g.players[0]
        .hand
        .iter()
        .find_map(|h| h.item.as_minion().filter(|m| m.golden))
        .expect("Golden Artisan in hand");
    assert_eq!(gold.counter, 3);
}

#[test]
fn gardener_triple_keeps_progress_and_resets_when_it_fires() {
    let mut g = game(37206);
    triple_and_play(&mut g, GARDENER, [1, 2, 0]);
    assert_eq!(g.players[0].board[0].counter, 2);
    let hand_before = g.players[0].hand.len();
    give(&mut g, 0, SKELETON);
    let hand = g.players[0].hand.len() - 1;
    act(&mut g, Action::Play { hand, pos: 1 });
    assert_eq!(g.players[0].board[0].counter, 0, "reset after firing");
    assert_eq!(g.players[0].hand.len(), hand_before + 2, "the Golden gives 2 spells");
    end_turn_all(&mut g);
    give(&mut g, 0, SKELETON);
    let hand = g.players[0].hand.len() - 1;
    act(&mut g, Action::Play { hand, pos: 2 });
    assert_eq!(g.players[0].board[0].counter, 1, "progress counts on from 0, kept across turns");
}
