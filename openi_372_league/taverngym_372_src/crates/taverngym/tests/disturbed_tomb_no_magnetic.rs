//! Tomb Turning (BG34_888) never Discovers a Magnetic minion (user 11-26: "排除磁力牌").

mod common;
use common::*;
use taverngym::types::Mech;

const TOMB_TURNING: &str = "BG34_888";

fn magnetic(c: CardId) -> bool {
    let d = db().get(c);
    d.kw.has(Kw::MAGNETIC) || d.mech.has(Mech::MAGNETIC)
}

#[test]
fn tomb_turning_never_discovers_a_magnetic_minion() {
    let seed = (0..500)
        .find(|&s| {
            game(s).universe.iter().any(|&c| {
                let d = db().get(c);
                d.races.intersects(Races::UNDEAD) && magnetic(c)
            })
        })
        .expect("a lobby with a Magnetic Undead");
    let mut g = game(seed);
    g.players[0].tier = 6;
    let mut undead = 0;
    for _ in 0..400 {
        g.players[0].pending.clear();
        g.players[0].hand.clear();
        give(&mut g, 0, TOMB_TURNING);
        play_last(&mut g, 0);
        let Some(Pending::Discover { options, .. }) = g.players[0].pending.last().cloned() else {
            panic!("a Discover")
        };
        for o in options {
            let m = o.as_minion().expect("a minion");
            assert!(!magnetic(m.card), "offered Magnetic {}", db().get(m.card).id);
            assert!(db().get(m.card).races.intersects(Races::UNDEAD));
            undead += 1;
        }
    }
    assert!(undead > 0);
}
