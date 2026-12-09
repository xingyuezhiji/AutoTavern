//! "From your warband last game" (Timewarped Thief BG34_Treasure_966 / Master Thief
//! BG34_Treasure_902): `RulesConfig::last_game_warbands` in, `Game::final_warband` out.

mod common;
use common::*;
use taverngym::config::SavedMinion;
use taverngym::state::{Item, Pending};
use taverngym::types::Kw;

fn saved(card: &str, atk: i32, hp: i32, kws: &[&str]) -> SavedMinion {
    SavedMinion {
        card: card.into(),
        atk,
        hp,
        keywords: kws.iter().map(|k| k.to_string()).collect(),
    }
}

fn pick_first(g: &mut taverngym::Game) -> taverngym::state::Minion {
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a Discover")
    };
    assert!(!options.is_empty() && options.len() <= 3);
    g.apply(0, Action::Choose(0)).unwrap();
    match &g.players[0].hand.last().unwrap().item {
        Item::Minion(m) => m.clone(),
        _ => panic!("expected a minion in hand"),
    }
}

#[test]
fn config_reads_and_checks_last_game_warbands() {
    let cfg = RulesConfig::from_json(
        r#"{"last_game_warbands": [[{"card": "BG36_345_G", "atk": 9, "hp": 8, "keywords": ["TAUNT"]}], []]}"#,
    )
    .unwrap();
    assert_eq!(
        cfg.last_game_warbands[0][0],
        saved("BG36_345_G", 9, 8, &["TAUNT"])
    );
    assert!(
        RulesConfig::from_json(
            r#"{"last_game_warbands": [[{"card": "NO_SUCH", "atk": 1, "hp": 1}]]}"#
        )
        .is_err()
    );
    assert!(RulesConfig::from_json(r#"{"last_game_warbands": [[{"card": "BG36_345", "atk": 1, "hp": 1, "keywords": ["FLYING"]}]]}"#).is_err());
    assert!(
        serde_json::to_value(RulesConfig::default())
            .unwrap()
            .get("last_game_warbands")
            .is_none()
    );
}

#[test]
fn master_thief_keeps_stats_and_bonus_keywords() {
    let mut g = game(3);
    g.cfg.last_game_warbands = vec![vec![saved("BG36_345", 30, 40, &["TAUNT", "DIVINE_SHIELD"])]];
    give(&mut g, 0, "BG34_Treasure_902");
    play_last(&mut g, 0);
    let m = pick_first(&mut g);
    assert_eq!((m.atk, m.hp, m.max_hp), (30, 40, 40));
    assert!(m.bonus_kw.has(Kw::TAUNT) && m.bonus_kw.has(Kw::DIVINE_SHIELD));
    assert!(m.kw.has(Kw::TAUNT));
}

#[test]
fn thief_sets_20_20_and_keeps_golden() {
    let mut g = game(4);
    g.cfg.last_game_warbands = vec![
        (0..7)
            .map(|_| saved("BG36_345_G", 5, 5, &["REBORN"]))
            .collect(),
    ];
    give(&mut g, 0, "BG34_Treasure_966");
    play_last(&mut g, 0);
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a Discover")
    };
    assert_eq!(options.len(), 3);
    let m = pick_first(&mut g);
    assert_eq!(taverngym::cards::db().get(m.card).id, "BG36_345_G");
    assert!(m.golden);
    assert_eq!((m.atk, m.hp), (20, 20));
    assert!(!m.bonus_kw.has(Kw::REBORN));
}

#[test]
fn no_previous_game_offers_nothing() {
    let mut g = game(5);
    give(&mut g, 0, "BG34_Treasure_966");
    play_last(&mut g, 0);
    assert!(g.players[0].pending.is_empty());
}

#[test]
fn final_warband_is_the_board_or_the_warband_a_seat_died_with() {
    let mut g = game(6);
    set_board(&mut g, 0, &["BG36_345", "BG36_345_G"]);
    let eid = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.give_kw_perm(0, eid, Kw::TAUNT));
    let w = g.final_warband(0);
    assert_eq!(w.len(), 2);
    assert_eq!(w[0].card, "BG36_345");
    assert!(w[0].keywords.contains(&"TAUNT".to_string()));
    assert_eq!(w[1].card, "BG36_345_G");
    set_board(&mut g, 1, &["BG36_345"]);
    g.players[1].last_board = g.players[1].board.clone();
    g.players[1].board.clear();
    g.players[1].alive = false;
    assert_eq!(g.final_warband(1).len(), 1);
}

#[test]
fn thieves_are_in_the_major_timewarp_only_after_six_minions_last_game() {
    let thief = |id: &str| id == "BG34_Treasure_966" || id == "BG34_Treasure_902";
    for (n, expect) in [(0, false), (5, false), (6, true)] {
        let mut seen = false;
        for seed in 0..200u64 {
            let mut g = game(seed);
            g.cfg.last_game_warbands = vec![(0..n).map(|_| saved("BG36_345", 1, 1, &[])).collect()];
            g.with_recruit(0, |c| taverngym::content::timewarp::open(c, 0, true));
            if let Some(Pending::Timewarp { options, .. }) = g.players[0].pending.last() {
                seen |= options
                    .iter()
                    .any(|o| thief(&taverngym::cards::db().get(o.0.card()).id));
            }
        }
        assert_eq!(seen, expect, "last game warband of {n} minions");
    }
}
