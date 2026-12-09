//! Player reports of 11-28: Young Murk-Eye triggering Timewarped Slinger ("Battlecry: Make
//! another Murloc Golden") made few or no Murlocs Golden. The triggered Battlecry picked its
//! target among all other Murlocs, Golden ones too, so most picks did nothing. Its target is a
//! Murloc that can become Golden.

mod common;
use common::*;
use taverngym::cards::CardKind;
use taverngym::types::{Mech, Races};

const SLINGER: &str = "PREVIEW_234";
const GOLDEN_MURK_EYE: &str = "BG22_403_G";

fn plain_murlocs() -> Vec<&'static str> {
    db().iter()
        .filter(|d| {
            d.kind == CardKind::Minion
                && d.pools.minion
                && d.normal.is_none()
                && d.golden.is_some()
                && d.races == Races::MURLOC
                && !d.mech.has(Mech::BATTLECRY)
                && taverngym::script::script(d.cid).is_none_or(|s| s.end_of_turn.is_none())
        })
        .map(|d| d.id.as_str())
        .collect()
}

#[test]
fn a_triggered_slinger_gilds_a_murloc_that_is_not_golden() {
    let ms = plain_murlocs();
    let golden = db().get(db().get(cid(ms[0])).golden.unwrap()).id.as_str();
    let normal = ms[1];
    for seed in 0..12 {
        let mut g = game(seed);
        g.cfg.triple_copies = 99;
        set_board(&mut g, 0, &[GOLDEN_MURK_EYE, SLINGER, golden, normal]);
        g.players[0].shop.clear();
        g.apply(0, Action::EndTurn).unwrap();
        assert!(g.players[0].board[3].golden, "seed {seed}: the only non-Golden Murloc");
    }
}

/// With Brann the Battlecry runs twice on its target; the second run, its target already
/// Golden, makes another Murloc Golden.
#[test]
fn with_brann_the_second_slinger_run_gilds_another_murloc() {
    let normal = plain_murlocs()[1];
    for seed in 0..12 {
        let mut g = game(seed);
        g.cfg.triple_copies = 99;
        set_board(&mut g, 0, &["BG_LOE_077", "BG22_403", SLINGER, normal]);
        g.players[0].shop.clear();
        g.apply(0, Action::EndTurn).unwrap();
        let b = &g.players[0].board;
        assert!(b[1].golden && b[3].golden, "seed {seed}: both Murlocs Golden");
    }
}

/// User ruling 11-28: Blood Gem Barrage counts as a Tavern spell (its card type), though it
/// only comes from Razorfen Flapper: Timecap'n Hooktail triggers on it.
#[test]
fn blood_gem_barrage_is_a_tavern_spell() {
    let mut g = game(10);
    set_board(&mut g, 0, &["BG27_005", "BG34_682"]);
    g.players[0].gold = 10;
    g.players[0].hand.clear();
    give(&mut g, 0, "BG34_689");
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(2, 4), (6, 3)], "Hooktail: +1 Attack");
}
