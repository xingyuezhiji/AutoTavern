//! Player report of 11-26: Double Time with a full hand merged two board copies and the Golden
//! card was lost. A triple whose copies are all on the board waits while the hand is full and
//! happens once a hand slot is free.

mod common;
use common::*;

const BANANA_APE: &str = "BG26_802";
const DOUBLE_TIME: &str = "BG34_HERO_002p";
const COIN: &str = "BG28_810";

fn apes_on_board(g: &Game) -> usize {
    g.players[0]
        .board
        .iter()
        .filter(|m| m.card == cid(BANANA_APE))
        .count()
}

fn golden_ape_in_hand(g: &Game) -> bool {
    g.players[0].hand.iter().any(|h| {
        h.item
            .as_minion()
            .is_some_and(|m| m.card == db().golden_of(cid(BANANA_APE)))
    })
}

#[test]
fn a_board_only_triple_waits_for_a_hand_slot() {
    let mut g = game(11);
    g.cfg.triple_copies = 3;
    set_board(&mut g, 0, &[BANANA_APE, BANANA_APE]);
    let limit = g.cfg.hand_size;
    while g.players[0].hand.len() < limit {
        give(&mut g, 0, COIN);
    }
    g.players[0].pending.push(Pending::HeroPowerChoice {
        options: vec![cid(DOUBLE_TIME), cid("TB_BaconShop_HP_035")],
        slot: 0,
    });
    g.apply(0, Action::Choose(0)).unwrap();
    assert!(g.players[0].has_power(DOUBLE_TIME));
    assert_eq!(apes_on_board(&g), 2, "hand full: the pair stays on the board");
    assert!(!golden_ape_in_hand(&g));
    assert_eq!(g.players[0].hand.len(), limit);
    play_last(&mut g, 0); // cast a Tavern Coin: one hand slot is free
    assert_eq!(apes_on_board(&g), 0, "the pair merged once a slot was free");
    assert!(golden_ape_in_hand(&g), "the Golden is in hand, not lost");
}
