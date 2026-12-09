//! Round-robin pairings (`RulesConfig::round_robin_pairing`, on in the 37.2 preset): over the
//! first 7 combats of an 8-player game everyone meets all 7 opponents once; afterwards the usual
//! random pairing.

mod common;
use common::*;

fn rr_game(seed: u64) -> Game {
    let mut g = Game::new(seed, RulesConfig::patch_37_2());
    for p in 0..8 {
        g.apply(p, Action::Choose(0)).unwrap();
    }
    g
}

/// Everyone ends the turn (resolving blocking choices first): the combat round runs.
fn play_turn(g: &mut Game) {
    for p in 0..8 {
        if !g.players[p].alive {
            continue;
        }
        while !g.players[p].pending.is_empty() {
            let a = g.legal_actions(p)[0];
            g.apply_index(p, a).unwrap();
        }
        if g.needs_action(p) {
            g.apply(p, Action::EndTurn).unwrap();
        }
    }
}

/// The announced pairing is symmetric and is the combat that follows; returns it.
fn announced(g: &Game) -> Vec<(usize, Option<usize>)> {
    let alive: Vec<usize> = (0..8).filter(|p| g.players[*p].alive).collect();
    for &p in &alive {
        match g.players[p].next_opponent {
            Some(o) => assert_eq!(g.players[o].next_opponent, Some(p)),
            None => assert!(g.players[p].next_is_ghost),
        }
    }
    alive.iter().map(|&p| (p, g.players[p].next_opponent)).collect()
}

#[test]
fn the_37_2_preset_turns_round_robin_on() {
    assert!(RulesConfig::patch_37_2().round_robin_pairing);
    assert!(!RulesConfig::default().round_robin_pairing);
    let cfg = RulesConfig::from_json(r#"{"preset": "37.2"}"#).unwrap();
    assert!(cfg.round_robin_pairing);
}

#[test]
fn the_first_7_combats_meet_every_opponent_once() {
    let mut firsts = std::collections::HashSet::new();
    for seed in 0..200 {
        let mut g = rr_game(seed);
        let mut met = vec![vec![]; 8];
        for _ in 0..7 {
            let pairs = announced(&g);
            assert_eq!(pairs.len(), 8, "seed {seed}: nobody has died");
            play_turn(&mut g);
            for (p, o) in pairs {
                let o = o.expect("no ghost with 8 alive");
                assert_eq!(g.players[p].last_opponent, Some(o), "seed {seed}");
                met[p].push(o);
            }
        }
        for (p, m) in met.iter().enumerate() {
            let mut s = m.clone();
            s.sort();
            let want: Vec<usize> = (0..8).filter(|&o| o != p).collect();
            assert_eq!(s, want, "seed {seed}: p{p} met {m:?}");
        }
        firsts.insert(met[0][0]);
    }
    assert!(firsts.len() >= 5, "the schedule is random per game: {firsts:?}");
}

#[test]
fn after_a_death_nobody_meets_a_player_again_while_others_remain() {
    for seed in 0..200 {
        let mut g = rr_game(seed);
        let mut met = vec![vec![]; 8];
        for turn in 1..=7 {
            if turn == 3 {
                // p7 dies in the recruit phase of turn 3; the announced pairings stand.
                g.players[7].health = 0;
                g.players[7].armor = 0;
                g.recruit_deaths();
            }
            let pairs = announced(&g);
            play_turn(&mut g);
            for (p, o) in pairs {
                let Some(o) = o else { continue };
                let unmet = (0..8).any(|x| x != p && g.players[x].alive && !met[p].contains(&x));
                assert!(
                    !met[p].contains(&o) || !unmet,
                    "seed {seed} turn {turn}: p{p} meets p{o} again (met {:?})",
                    met[p]
                );
                met[p].push(o);
            }
        }
    }
}

#[test]
fn after_round_7_the_usual_random_pairing_goes_on() {
    for seed in 0..50 {
        let mut g = rr_game(seed);
        for _ in 0..7 {
            play_turn(&mut g);
        }
        let mut seqs = std::collections::HashSet::new();
        for _ in 8..=14 {
            if g.is_over() {
                break;
            }
            let pairs = announced(&g);
            assert!(pairs.iter().filter(|(_, b)| b.is_none()).count() <= 1);
            for &(p, o) in &pairs {
                // The usual rule: nobody meets an opponent of their last 2 combats.
                assert!(!g.players[p].recent_opponents.contains(&o), "seed {seed}");
            }
            seqs.insert(pairs.clone());
            play_turn(&mut g);
            for (p, o) in pairs {
                assert_eq!(g.players[p].last_opponent, o, "seed {seed}");
            }
        }
        assert!(seqs.len() >= 2, "seed {seed}");
    }
}
