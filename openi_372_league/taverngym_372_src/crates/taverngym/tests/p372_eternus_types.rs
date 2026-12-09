//! User ruling 11-29: Eternus's turn-1 Major Timewarp may offer cards of any type in the lobby.

mod common;
use common::*;

fn start_of_turn(g: &mut Game, p: PlayerId) {
    g.with_recruit(p, |c| {
        c.run_player_hook(0, |s| s.start_of_turn, "start of turn")
    });
}

/// User 11-29: Eternus's turn-1 Major Timewarp may offer cards of any type in the lobby (the
/// warband is empty then, so the usual "3 minions of the type" rule would leave neutral cards
/// only).
#[test]
fn dawn_of_the_infinite_offers_cards_of_lobby_types_on_turn_one() {
    let mut typed = 0;
    for seed in 0..40 {
        let mut g = game(37400 + seed);
        g.players[0].set_hero_power(0, cid("PREVIEW_301p"));
        start_of_turn(&mut g, 0);
        let Some(Pending::Timewarp { options, .. }) = g.players[0].pending.last().cloned() else {
            panic!("seed {seed}: expected the Timewarp")
        };
        for (item, _) in &options {
            let t = db().get(item.card()).tw_types;
            if !t.is_none() {
                assert!(t.intersects(g.lobby_races), "seed {seed}: a type not in the lobby");
                typed += 1;
            }
        }
    }
    assert!(typed > 0, "no card of a type offered in 40 visits");
}
