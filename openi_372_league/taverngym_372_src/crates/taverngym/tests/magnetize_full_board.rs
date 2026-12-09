//! User 11-26: with a full board (7 minions) a Magnetic minion in hand can still be
//! Magnetized onto a valid host (it takes no board slot); a normal play stays refused.

use taverngym::actions::{A_MAGNETIZE, A_PLAY, Action, N_BOARD, N_POS};
use taverngym::cards::{cid, db};
use taverngym::state::Item;
use taverngym::types::Mech;
use taverngym::{Game, RulesConfig};

fn game(seed: u64) -> Game {
    let mut g = Game::new(seed, RulesConfig::default());
    for p in 0..8 {
        g.apply(p, Action::Choose(0)).unwrap();
    }
    for p in 0..8 {
        g.players[p].hero = Some(cid("TB_BaconShop_HERO_34"));
        g.players[p].pending.clear();
        g.players[p].hand.clear();
        g.players[p].board.clear();
        g.players[p].stats = Default::default();
        g.players[p].effects.clear();
        g.players[p].quests.clear();
        g.players[p].counters.clear();
        g.players[p].skipping = false;
        g.players[p].powers.clear();
        g.players[p].set_hero_power(0, cid("TB_BaconShop_HP_035"));
    }
    g
}

#[test]
fn every_magnetic_minion_magnetizes_onto_a_full_board_of_mechs() {
    let mut checked = 0;
    let mut bad = Vec::new();
    for def in db().iter() {
        if !def.is_minion() || !def.mech.has(Mech::MAGNETIC) {
            continue;
        }
        let mut g = game(7);
        g.cfg.triple_copies = 99;
        let board: Vec<_> = (0..7)
            .map(|_| g.with_recruit(0, |c| c.new_minion(0, cid("BG26_146"))))
            .collect();
        g.players[0].board = board;
        g.players[0].gold = 10;
        let m = g.with_recruit(0, |c| c.new_minion(0, cid(&def.id)));
        g.with_recruit(0, |c| {
            c.add_to_hand(0, Item::Minion(m));
        });
        let mask = g.legal_mask(0);
        let plays = (0..N_POS).any(|p| mask[A_PLAY + p]);
        let mags = (0..N_BOARD).filter(|b| mask[A_MAGNETIZE + b]).count();
        if plays || mags != 7 {
            bad.push(format!("{} mask: plays={plays} mags={mags}", def.id));
            continue;
        }
        if g.apply(0, Action::Play { hand: 0, pos: 7 }).is_ok() {
            bad.push(format!("{} played onto a full board", def.id));
            continue;
        }
        if let Err(e) = g.apply(0, Action::Magnetize { hand: 0, board: 3 }) {
            bad.push(format!("{} magnetize refused: {e}", def.id));
            continue;
        }
        if g.players[0].board.len() != 7 {
            bad.push(format!("{} board {}", def.id, g.players[0].board.len()));
        }
        checked += 1;
    }
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(checked > 10, "only {checked} magnetic minions");
}
