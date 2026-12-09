//! A second Hero Power with an unlock condition (Power of Sylvanas: Reclaimed Souls, "Unlocks on
//! Turn 3") counts the game's turn, not the turn it was gained: gained on Turn 6 it is usable at
//! once; gained on Turn 2 it unlocks on Turn 3.

mod common;
use common::*;

const POWER_OF_SYLVANAS: &str = "BG34_HeroPowerSpell_017";
const RECLAIMED_SOULS: &str = "BG23_HERO_306p";

/// A combat where player 0's minion dies (plain form `BG36_345`).
fn combat_with_a_death(g: &mut Game) {
    set_board(g, 0, &["BG36_345_G"]);
    let mut big = minion(g, 1, "BG36_098");
    big.set_stats(50, 50);
    g.players[1].board = vec![big];
    g.simulate_combat(0, Some(1), None);
}

fn gain_power_of_sylvanas(g: &mut Game) {
    g.with_recruit(0, |c| c.cast_spell(0, cid(POWER_OF_SYLVANAS), 0, 0, 0));
    assert_eq!(g.players[0].powers[1].card, cid(RECLAIMED_SOULS));
}

#[test]
fn power_of_sylvanas_gained_on_turn_six_is_usable_at_once() {
    let mut g = game(3721);
    combat_with_a_death(&mut g);
    g.turn = 6;
    g.players[0].gold = 10;
    gain_power_of_sylvanas(&mut g);
    assert!(g.can_hero_power(0, 1), "Turn 3 has passed and a minion died last combat");
    g.players[0].hand.clear();
    g.apply(0, Action::HeroPower(1)).unwrap();
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a Discover")
    };
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].card(), cid("BG36_345"));
}

#[test]
fn power_of_sylvanas_gained_on_turn_two_unlocks_on_turn_three() {
    let mut g = game(3722);
    combat_with_a_death(&mut g);
    g.turn = 2;
    g.players[0].gold = 10;
    gain_power_of_sylvanas(&mut g);
    assert!(!g.can_hero_power(0, 1), "locked before Turn 3");
    combat_with_a_death(&mut g);
    g.turn = 3;
    g.players[0].gold = 10;
    assert!(g.can_hero_power(0, 1), "unlocked on Turn 3");
}
