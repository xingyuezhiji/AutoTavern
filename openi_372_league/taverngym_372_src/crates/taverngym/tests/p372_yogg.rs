//! Yogg-Saron's Puzzle Box casting Winner's Bread at the start of the turn (p372-yogg).

mod common;
use common::*;

const YOGG_POWER: &str = "TB_BaconShop_HP_039t"; // start of turn: cast a random Tavern spell
const PATCHWERK_POWER: &str = "TB_BaconShop_HP_035";
const WINNERS_BREAD: &str = "BG36_883"; // +2/+3; if you win your next combat, +4/+6 next turn

fn bread_pending(g: &Game) -> bool {
    g.players[0].scheduled.iter().any(|s| s.script == cid(WINNERS_BREAD))
}

/// Live 37.2 report: Winner's Bread cast by Yogg-Saron's Puzzle Box gave its +4/+6 at once.
/// The start-of-turn cast ran before the scheduled effects, so the Bread's "start of your next
/// turn" part counted down and fired (on the previous combat's result) in the same turn start.
#[test]
fn winners_bread_cast_by_yogg_waits_for_the_next_combat_and_turn() {
    let mut found = false;
    for seed in 0..400 {
        let mut g = game(seed);
        set_board(&mut g, 0, &["BG_CFM_315"]);
        g.players[0].board[0].atk = 100;
        g.players[0].board[0].hp = 100;
        g.players[0].board[0].max_hp = 100;
        g.players[0].tier = 2;
        g.set_hero_power(0, 0, cid(YOGG_POWER));
        end_turn_all(&mut g);
        // Turn 2: the Puzzle Box is off before Turn 3; this combat is won.
        let before = stats(&g, 0)[0];
        end_turn_all(&mut g);
        assert_eq!(g.turn, 3);
        if stats(&g, 0)[0] == before {
            continue; // another spell (or none), or the Bread on a Tavern minion, this seed
        }
        let after = stats(&g, 0)[0];
        if !bread_pending(&g) {
            // Pre-fix: the Bread fired at once on the won Turn 2 combat.
            assert_ne!(
                (after.0 - before.0, after.1 - before.1),
                (6, 9),
                "seed {seed}: Winner's Bread's +4/+6 came at once"
            );
            continue;
        }
        found = true;
        assert_eq!((after.0 - before.0, after.1 - before.1), (2, 3), "seed {seed}");
        // No more Puzzle Box casts; win the Turn 3 combat: the +4/+6 comes at Turn 4's start.
        g.set_hero_power(0, 0, cid(PATCHWERK_POWER));
        end_turn_all(&mut g);
        assert_eq!(g.turn, 4);
        assert!(g.players[0].stats.won_last, "seed {seed}");
        let last = stats(&g, 0)[0];
        assert_eq!((last.0 - after.0, last.1 - after.1), (4, 6), "seed {seed}");
        assert!(!bread_pending(&g), "seed {seed}");
        break;
    }
    assert!(found, "no seed had the Puzzle Box cast Winner's Bread");
}

/// The same spell cast from hand still fires at the start of the next turn after a won combat.
#[test]
fn winners_bread_from_hand_still_fires_next_turn() {
    let mut g = game(7);
    set_board(&mut g, 0, &["BG_CFM_315"]);
    g.players[0].board[0].atk = 100;
    g.players[0].board[0].hp = 100;
    g.players[0].board[0].max_hp = 100;
    give(&mut g, 0, WINNERS_BREAD);
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0)[0], (102, 103));
    end_turn_all(&mut g);
    assert!(g.players[0].stats.won_last);
    assert_eq!(stats(&g, 0)[0], (106, 109));
    assert!(!bread_pending(&g));
}
