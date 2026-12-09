//! Second optional observation block (`obs_extra`): client-visible counters the main
//! observation leaves out (card BE audit items 1/2/3/6/10/11/12/17/18).

use serde_json::json;
use taverngym::Game;
use taverngym::inject::game_from_json;
use taverngym::obs::observe;
use taverngym::obs_extra::{EXTRA_CARDS, EXTRA_F, extra_names, observe_extra};

fn at(name: &str) -> usize {
    extra_names()
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("no column {name}"))
}

fn game() -> Game {
    game_from_json(&json!({"seed": 4, "state": {"turn": 8, "phase": "Recruit", "players": {
        "0": {
            "stats": {"undead_atk": 3, "undead_hp": 1, "volumizer_atk": 2, "beetle_hp": 4,
                      "baller_bonus": 2, "lobster_bonus": 5, "streak": -2, "last_damage": -7,
                      "combats_won": 3, "combats_lost": 4, "tied_last": true},
            "powers": [{"card": "@TB_BaconShop_HP_041", "counter": 3, "cooldown": 1, "uses_turn": 1}],
            "trinkets": ["@BG30_MagicItem_434", "@BG35_MagicItem_801"],
            "counters": [["@BG35_MagicItem_801", 6]]
        },
        "1": {"trinkets": ["@BG30_MagicItem_434"], "stats": {"streak": 3, "last_damage": 9}}
    }}}))
    .unwrap()
}

#[test]
fn names_match_the_size() {
    assert_eq!(extra_names().len(), EXTRA_F);
}

#[test]
fn own_counters_are_shown() {
    let g = game();
    let (f, _) = observe_extra(&g, 0);
    assert_eq!(f.len(), EXTRA_F);
    assert_eq!(f[at("undead_atk")], 0.3);
    assert_eq!(f[at("undead_hp")], 0.1);
    assert_eq!(f[at("volumizer_atk")], 0.2);
    assert_eq!(f[at("beetle_hp")], 0.4);
    assert_eq!(f[at("baller_bonus")], 0.2);
    assert_eq!(f[at("lobster_bonus")], 0.5);
    assert_eq!(f[at("streak")], -0.4);
    assert_eq!(f[at("last_damage")], -7.0 / 20.0);
    assert_eq!(f[at("combats_lost")], 0.4);
    assert_eq!(f[at("tied_last")], 1.0);
    assert_eq!(f[at("power0_counter")], 0.3);
    assert_eq!(f[at("power0_uses_turn")], 1.0 / 3.0);
    assert_eq!(f[at("power0_cooldown")], 1.0 / 3.0);
    assert_eq!(f[at("trinket1_counter")], 0.6);
    assert_eq!(f[at("trinket0_counter")], 0.0);
}

#[test]
fn opponents_follow_the_main_observation_order() {
    let g = game();
    let (f, c) = observe_extra(&g, 0);
    assert_eq!(c.len(), EXTRA_CARDS);
    // Opponent 0 of seat 0 is seat 1 (as in obs.rs).
    assert_eq!(f[at("opp0_streak")], 0.6);
    assert_eq!(f[at("opp0_last_damage")], 9.0 / 20.0);
    assert_eq!(f[at("opp0_trinkets")], 0.25);
    let t = taverngym::cards::db().id("BG30_MagicItem_434");
    assert_eq!(c[0], t.idx() as i32 + 1);
    // Seen from seat 1, seat 0 is its last opponent slot (seat (1 + 7) % 8).
    let (f1, c1) = observe_extra(&g, 1);
    assert_eq!(f1[at("opp6_streak")], -0.4);
    assert_eq!(
        c1[6 * 4 + 1],
        taverngym::cards::db().id("BG35_MagicItem_801").idx() as i32 + 1
    );
}

#[test]
fn the_main_observation_is_unchanged() {
    let g = game();
    let a = observe(&g, 0);
    let _ = observe_extra(&g, 0);
    let b = observe(&g, 0);
    assert_eq!(a.floats, b.floats);
    assert_eq!(a.cards, b.cards);
}

#[test]
fn hero_select_hides_opponents() {
    let g = Game::new(9, taverngym::RulesConfig::default());
    let (f, c) = observe_extra(&g, 0);
    assert!(f[at("opp0_streak")..].iter().all(|x| *x == 0.0));
    assert!(c.iter().all(|x| *x == 0));
}
