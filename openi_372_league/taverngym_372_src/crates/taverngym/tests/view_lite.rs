//! `debug::view_lite` / `debug::seat_combats` (Python `view_lite` / `combats_json`) agree with
//! `debug::view` on a played-out 8-bot game, for every seat at several turns.

mod common;
#[allow(unused_imports)]
use common::*;
use serde_json::Value;
use taverngym::debug::{seat_combats, view, view_lite};
use taverngym::engine::Phase;

fn check(g: &Game) -> usize {
    let mut fought = 0;
    for p in 0..g.players.len() {
        let full = view(g, p);
        let lite = view_lite(g, p);
        let mut expect = full.clone();
        let m = expect.as_object_mut().unwrap();
        m.remove("combats").expect("view has combats");
        for o in m["opponents"].as_array_mut().unwrap() {
            o["board"] = Value::Array(vec![]);
            o["last_board"] = Value::Array(vec![]);
        }
        assert!(lite.get("combats").is_none(), "turn {} seat {p}", g.turn);
        assert_eq!(lite, expect, "view_lite, turn {} seat {p}", g.turn);
        let mine: Vec<Value> = full["combats"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["a"] == p || c["b"] == p)
            .cloned()
            .collect();
        fought += mine.len();
        assert_eq!(
            seat_combats(g, p),
            Value::Array(mine),
            "combats, turn {} seat {p}",
            g.turn
        );
    }
    fought
}

#[test]
fn view_lite_and_seat_combats_match_view() {
    let mut cfg = RulesConfig::patch_37_2();
    cfg.record_log = true;
    let mut g = Game::new(372, cfg);
    let (mut checks, mut fought, mut hidden) = (0, 0, 0);
    for _ in 0..400 {
        for p in 0..8 {
            taverngym::bot::play_turn(&mut g, p);
        }
        if g.turn >= 3 {
            fought += check(&g);
            checks += 1;
            hidden += view(&g, 0)["opponents"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|o| o["board"].as_array().is_some_and(|b| !b.is_empty()))
                .count();
        }
        if g.phase == Phase::GameOver || g.turn >= 16 {
            break;
        }
    }
    assert!(g.turn >= 12, "reached turn {}", g.turn);
    assert!(
        checks >= 10 && fought > 0 && hidden > 0,
        "{checks} {fought} {hidden}"
    );
}
