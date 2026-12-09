//! Whole-state injection (`inject`): a position written from JSON, exactly, with no effect run.

use serde_json::{Value, json};
use taverngym::bot::run_bot_game;
use taverngym::cards::db;
use taverngym::inject::{game_from_json, inject};
use taverngym::invariants;
use taverngym::types::Kw;
use taverngym::{Game, RulesConfig};

fn id(c: taverngym::cards::CardId) -> String {
    db().get(c).id.clone()
}

/// A combat position with what `DebugCmd` cannot set: "this game" bonuses, the Deity, a Hero
/// Power's state, a magnetized minion, Tavish's loaded shot, Secrets and Trinkets.
fn spec() -> Value {
    json!({
        "seed": 42,
        "config": {"lobby_types": ["UNDEAD", "MECHANICAL", "BEAST", "DEMON", "ABERRATION"], "lobby_races": 5},
        "state": {
            "turn": 9,
            "players": {
                "0": {
                    "hero": "@BG22_HERO_001",
                    "powers": [{"card": "@BG22_HERO_001p", "counter": 4}],
                    "health": 17, "armor": 3, "tier": 5,
                    "board": [
                        {"$minion": "BG25_001", "atk": 5, "hp": 3, "$kw": ["TAUNT", "REBORN"]},
                        {"$minion": "BG25_001", "$golden": true, "atk": 9, "hp": 9, "$kw": ["DIVINE_SHIELD", "MAGNETIC"], "attached": ["@BG30_MagicItem_434"]}
                    ],
                    "hand": [{"$hand": {"$minion": "BG25_001", "atk": 4, "hp": 1}}, {"$hand": {"$spell": "BG28_500"}}],
                    "stats": {"undead_atk": 2, "spell_atk": 1, "gem_atk": 1, "gem_hp": 1, "volumizer_atk": 3, "tavern_atk": 4, "tavern_hp": 4},
                    "trinkets": ["@BG30_MagicItem_434"],
                    "secrets": ["@TB_Bacon_Secrets_01"],
                    "deity": {"card": "@BGFYM_011", "atk": 3, "hp": 4, "golden": false, "reborn": false}
                },
                "1": {
                    "hero": "@BG22_HERO_000",
                    "powers": [{"card": "@BG22_HERO_000p_Alt"}],
                    "health": 30, "tier": 4,
                    "board": [{"$minion": "BG25_001", "atk": 2, "hp": 1}],
                    "owed": [["@BG22_HERO_000p_Alt", {"$minion": "BG25_001", "atk": 4, "hp": 5}, true]]
                }
            }
        }
    })
}

#[test]
fn a_position_is_written_exactly() {
    let g = game_from_json(&spec()).unwrap();
    let me = &g.players[0];
    assert_eq!((me.health, me.armor, me.tier), (17, 3, 5));
    assert_eq!(id(me.hero.unwrap()), "BG22_HERO_001");
    assert_eq!(id(me.powers[0].card), "BG22_HERO_001p");
    assert_eq!(me.powers[0].counter, 4);
    assert_eq!(me.stats.undead_atk, 2);
    assert_eq!((me.stats.gem_atk, me.stats.gem_hp), (1, 1));
    assert_eq!(me.stats.volumizer_atk, 3);
    assert_eq!((me.stats.tavern_atk, me.stats.tavern_hp), (4, 4));
    let deity = me.deity.as_ref().unwrap();
    assert_eq!(
        (id(deity.card).as_str(), deity.atk, deity.hp),
        ("BGFYM_011", 3, 4)
    );
    assert_eq!(id(me.trinkets[0]), "BG30_MagicItem_434");
    assert_eq!(id(me.secrets[0]), "TB_Bacon_Secrets_01");
    // Stats as given: the Undead bonus is recorded as already included, not added again.
    let a = &me.board[0];
    assert_eq!((a.atk, a.hp, a.max_hp), (5, 3, 3));
    assert_eq!(a.pbonus_atk, 2);
    assert!(a.kw.has(Kw::TAUNT) && a.kw.has(Kw::REBORN) && !a.kw.has(Kw::DIVINE_SHIELD));
    let b = &me.board[1];
    assert!(b.golden);
    assert_eq!((b.atk, b.hp), (9, 9));
    assert!(b.kw.has(Kw::MAGNETIC) && b.kw.has(Kw::DIVINE_SHIELD));
    assert_eq!(b.shield_hits, 1);
    assert_eq!(b.attachment_data.len(), b.attached.len());
    assert_eq!(me.hand.len(), 2);
    let tav = &g.players[1];
    assert_eq!(tav.owed.len(), 1);
    assert_eq!((tav.owed[0].1.atk, tav.owed[0].1.hp), (4, 5));
    // Entity ids are unique and the state is sound.
    assert!(
        invariants::check(&g).is_empty(),
        "{:?}",
        invariants::check(&g)
    );
    // It fights.
    let mut c = g.clone();
    let out = c.simulate_combat(0, Some(1), None);
    assert!(out.winner <= 2);
}

#[test]
fn the_same_spec_gives_the_same_game() {
    let a = serde_json::to_string(&game_from_json(&spec()).unwrap()).unwrap();
    let b = serde_json::to_string(&game_from_json(&spec()).unwrap()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn a_whole_saved_state_round_trips() {
    // Any state, written over a fresh game, is reproduced field for field.
    let end = run_bot_game(3, RulesConfig::default());
    let v = serde_json::to_value(&end).unwrap();
    let mut g = Game::new(99, RulesConfig::default());
    inject(&mut g, &v).unwrap();
    let got = serde_json::to_value(&g).unwrap();
    assert_eq!(first_diff(&got, &v, "state"), None);
}

/// The first path where two JSON values differ.
fn first_diff(a: &Value, b: &Value, at: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            x.keys()
                .chain(y.keys())
                .find_map(|k| match (x.get(k), y.get(k)) {
                    (Some(p), Some(q)) => first_diff(p, q, &format!("{at}.{k}")),
                    (p, q) => Some(format!("{at}.{k}: {p:?} vs {q:?}")),
                })
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (p, q))| first_diff(p, q, &format!("{at}[{i}]"))),
        _ if a == b => None,
        _ => Some(format!("{at}: {} vs {}", trunc(a), trunc(b))),
    }
}

fn trunc(v: &Value) -> String {
    let s = v.to_string();
    s.chars().take(200).collect()
}

#[test]
fn an_empty_patch_changes_nothing() {
    let mut g = Game::new(5, RulesConfig::default());
    let before = serde_json::to_string(&g).unwrap();
    inject(&mut g, &json!({})).unwrap();
    assert_eq!(serde_json::to_string(&g).unwrap(), before);
}

#[test]
fn bad_patches_are_refused_and_leave_the_game_alone() {
    let mut g = Game::new(5, RulesConfig::default());
    let before = serde_json::to_string(&g).unwrap();
    for bad in [
        json!({"players": {"0": {"hero": "@NO_SUCH_CARD"}}}),
        json!({"players": {"9": {"health": 1}}}),
        json!({"players": {"0": {"board": [{"$minion": "BG25_001", "$nope": 1}]}}}),
        json!({"players": {"0": {"board": [{"$minion": "TB_Bacon_Secrets_01"}]}}}),
        json!({"players": {"0": {"board": [{"$minion": "BG25_001", "$kw": ["FLYING"]}]}}}),
        json!({"players": {"0": {"health": "lots"}}}),
        json!({"cfg": {"board_size": 12}}),
    ] {
        assert!(inject(&mut g, &bad).is_err(), "{bad}");
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
    }
    assert!(game_from_json(&json!({"sead": 1})).is_err());
}
