//! Rule-level invariants from card AH (invariants::check): states that break a game rule,
//! not just the data structure.

use serde_json::json;
use taverngym::inject::game_from_json;
use taverngym::invariants::{check, check_hero_power_use, hero_power_limits};

fn violations(state: serde_json::Value) -> Vec<String> {
    let g = game_from_json(&json!({"seed": 1, "state": state})).unwrap();
    check(&g)
}

fn has(v: &[String], what: &str) -> bool {
    v.iter().any(|x| x.contains(what))
}

#[test]
fn no_trinket_before_turn_5() {
    let early =
        violations(json!({"turn": 4, "players": {"0": {"trinkets": ["@BG30_MagicItem_434"]}}}));
    assert!(has(&early, "trinket before turn 5"), "{early:?}");
    let offer = violations(
        json!({"turn": 3, "players": {"0": {"pending": [{"Trinket": {"options": ["@BG30_MagicItem_434"]}}]}}}),
    );
    assert!(has(&offer, "trinket before turn 5"), "{offer:?}");
    let ok =
        violations(json!({"turn": 6, "players": {"0": {"trinkets": ["@BG30_MagicItem_434"]}}}));
    assert!(!has(&ok, "trinket before turn 5"), "{ok:?}");
}

#[test]
fn upgrade_cost_is_not_negative() {
    let v = violations(json!({"turn": 3, "players": {"0": {"upgrade_cost": -1}}}));
    assert!(has(&v, "upgrade cost -1"), "{v:?}");
}

#[test]
fn hero_power_uses_stay_within_the_limit() {
    // Step check: a use made at the allowance is a violation; one made under it is not.
    let at = |uses: u32, trinkets: serde_json::Value| {
        game_from_json(&json!({"seed": 1, "state": {"turn": 6, "players": {"0": {
            "trinkets": trinkets,
            "powers": [{"card": "@TB_BaconShop_HP_041", "uses_turn": uses}]}}}}))
        .unwrap()
    };
    let before = at(1, json!([]));
    let limits = hero_power_limits(&before, 0);
    assert_eq!(limits[0].2, Some(1));
    let v = check_hero_power_use(&limits, 6, &at(2, json!([])), 0);
    assert!(has(&v, "Hero Power used again"), "{v:?}");
    let v = check_hero_power_use(
        &hero_power_limits(&at(0, json!([])), 0),
        6,
        &at(1, json!([])),
        0,
    );
    assert!(v.is_empty(), "{v:?}");
    // Sous Chef Sticker: one extra use.
    let sticker = at(1, json!(["@BG35_MagicItem_801"]));
    let v = check_hero_power_use(
        &hero_power_limits(&sticker, 0),
        6,
        &at(2, json!(["@BG35_MagicItem_801"])),
        0,
    );
    assert!(v.is_empty(), "{v:?}");
    // A new turn starts over.
    assert!(check_hero_power_use(&limits, 5, &at(2, json!([])), 0).is_empty());
}

#[test]
fn a_fresh_game_breaks_none() {
    let v = violations(json!({}));
    assert!(v.is_empty(), "{v:?}");
}

/// Replays the fuzz example's game for `seed` (same action choice) in every fuzz configuration
/// and returns the first invariant problem.
fn fuzz_replay(seed: u64) -> Option<String> {
    use taverngym::actions::Action;
    use taverngym::config::ContentMode;
    use taverngym::rng::Rng;
    use taverngym::{Game, RulesConfig};
    for mode in [ContentMode::Implemented, ContentMode::AllVanilla] {
        for (forced, timewarp) in [(false, false), (true, false), (false, true)] {
            let cfg = RulesConfig {
                content: mode,
                aberration_forced: forced,
                timewarp_enabled: timewarp,
                ..RulesConfig::default()
            };
            let mut g = Game::new(seed, cfg);
            let mut rng = Rng::new(seed ^ 0x5EED_F00D);
            for _ in 0..40_000u64 {
                if g.is_over() {
                    break;
                }
                let seats: Vec<usize> = (0..g.players.len())
                    .filter(|p| g.needs_action(*p))
                    .collect();
                if seats.is_empty() {
                    break;
                }
                let p = seats[rng.below(seats.len())];
                let legal = g.legal_actions(p);
                if legal.is_empty() {
                    break;
                }
                let end = Action::EndTurn.encode();
                let a = if legal.contains(&end) && rng.chance(1, 10) {
                    end
                } else {
                    legal[rng.below(legal.len())]
                };

                let (before, turn) = (hero_power_limits(&g, p), g.turn);
                g.apply_index(p, a).unwrap();
                let mut bad = check(&g);
                bad.extend(check_hero_power_use(&before, turn, &g, p));
                if !bad.is_empty() {
                    return Some(format!(
                        "{mode:?} {forced} {timewarp} turn {}: {}",
                        g.turn,
                        bad.join("; ")
                    ));
                }
            }
        }
    }
    None
}

/// Fuzz seed 733 (card BC): the Hero Power targets the Sous Chef Buddy, which leaves the board
/// after granting the extra use; the use was legal when it was made.
#[test]
fn fuzz_seed_733_sous_chef_leaving_is_not_a_violation() {
    assert_eq!(fuzz_replay(733), None);
}
