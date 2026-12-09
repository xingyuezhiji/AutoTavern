//! "The Tavern always ..." is kept at once, not only at the next Refresh: Timewarped Lubber's
//! extra Tavern spell is replaced right after it is bought; Timewarped New Recruit keeps 7 cards.

mod common;
#[allow(unused_imports)]
use common::*;

const LUBBER: &str = "BG34_Giant_066";
const LUBBER_G: &str = "BG34_Giant_066_G";
const NEW_RECRUIT: &str = "BG34_Treasure_917";

fn extras(g: &Game) -> usize {
    g.players[0].shop.iter().filter(|s| s.always_spell).count()
}

fn extra_slot(g: &Game) -> usize {
    g.players[0]
        .shop
        .iter()
        .position(|s| s.always_spell)
        .unwrap()
}

/// Player 0 with `board`, a Refreshed Tavern and plenty of Gold.
fn lubber_game(board: &[&str]) -> Game {
    let mut g = game(1);
    g.players[0].gold = 50;
    set_board(&mut g, 0, board);
    g.apply(0, Action::Refresh).unwrap();
    g
}

#[test]
fn buying_lubbers_extra_spell_replaces_it_at_once() {
    let mut g = lubber_game(&[LUBBER]);
    assert_eq!(extras(&g), 1);
    let len = g.players[0].shop.len();
    let slot = extra_slot(&g);
    let bought = g.players[0].shop[slot].sid;
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(extras(&g), 1, "a new extra spell right after the buy");
    assert!(g.players[0].shop.iter().all(|s| s.sid != bought));
    assert_eq!(g.players[0].shop.len(), len);
    // Again: always one.
    let slot = extra_slot(&g);
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(extras(&g), 1);
}

#[test]
fn golden_lubber_keeps_two_extra_spells() {
    let mut g = lubber_game(&[LUBBER_G]);
    assert_eq!(extras(&g), 2);
    let slot = extra_slot(&g);
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(extras(&g), 2);
    let slot = extra_slot(&g);
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(extras(&g), 2);
}

#[test]
fn lubbers_stack_one_plus_two() {
    // A normal (1) and a golden (2) Lubber: 3 extra spells.
    let mut g = lubber_game(&[LUBBER, LUBBER_G]);
    assert_eq!(extras(&g), 3);
    let slot = extra_slot(&g);
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(extras(&g), 3);
    let slot = extra_slot(&g);
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(extras(&g), 3);
}

#[test]
fn frozen_tavern_keeps_its_cards_and_the_extra_spell() {
    let mut g = lubber_game(&[LUBBER]);
    let before: Vec<_> = g.players[0].shop.iter().map(|s| s.sid).collect();
    g.apply(0, Action::Freeze).unwrap();
    end_turn_all(&mut g);
    let after: Vec<_> = g.players[0].shop.iter().map(|s| s.sid).collect();
    for sid in &before {
        assert!(
            after.contains(sid),
            "frozen card {sid} kept: {before:?} -> {after:?}"
        );
    }
    assert!(extras(&g) >= 1);
    // Buying the kept extra spell: replaced at once.
    let n = extras(&g);
    let slot = extra_slot(&g);
    g.players[0].gold = 50;
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(extras(&g), (n - 1).max(1));
}

#[test]
fn new_recruit_refills_to_seven_right_after_a_buy() {
    let mut g = game(7);
    give(&mut g, 0, NEW_RECRUIT);
    play_last(&mut g, 0);
    assert_eq!(g.players[0].shop.len(), 7);
    g.players[0].gold = 50;
    let slot = g.players[0]
        .shop
        .iter()
        .position(|s| s.item.as_minion().is_some())
        .unwrap();
    g.apply(0, Action::Buy(slot)).unwrap();
    assert_eq!(g.players[0].shop.len(), 7);
}
