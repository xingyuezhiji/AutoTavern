//! User rule (11-25): "此外现在不再提供退出时空扭曲这个操作 不能退出". A Timewarp visit has no
//! leave option; it ends when no offer is affordable any more (the Chronum is spent) or by
//! the turn clock (the platform buys at random until then). A visit that could buy nothing
//! never opens, so no seat is ever left without a legal choice.

mod common;
use common::*;
use taverngym::actions::A_CHOOSE;

fn game_37_2(seed: u64) -> Game {
    let mut g = game(seed);
    g.cfg = RulesConfig {
        aberration_forced: true,
        triple_copies: g.cfg.triple_copies,
        ..RulesConfig::patch_37_2()
    };
    g
}

fn in_visit(g: &Game, p: PlayerId) -> bool {
    g.players[p]
        .pending
        .iter()
        .any(|x| matches!(x, Pending::Timewarp { .. }))
}

/// The leave index is never legal while a card is affordable, and every legal option is one.
fn check_no_leave(g: &Game, p: PlayerId) {
    let Some(Pending::Timewarp {
        options, chronum, ..
    }) = g.players[p].pending.last()
    else {
        return;
    };
    let mask = g.legal_mask(p);
    assert!(options.iter().any(|o| o.1 <= *chronum), "an open visit can buy something");
    assert!(!g.option_legal(p, options.len()), "leave is not an action");
    assert!(!mask[A_CHOOSE + options.len()], "leave is masked");
    for (i, o) in options.iter().enumerate() {
        assert_eq!(mask[A_CHOOSE + i], o.1 <= *chronum, "option {i}");
    }
    assert!(g.apply_ref_err(p, options.len()));
    let v = taverngym::debug::view(g, p);
    assert!(v["me"]["pending"]["leave"].is_null(), "no leave index in the view");
}

trait TryLeave {
    fn apply_ref_err(&self, p: PlayerId, i: usize) -> bool;
}
impl TryLeave for Game {
    fn apply_ref_err(&self, p: PlayerId, i: usize) -> bool {
        self.clone().apply(p, Action::Choose(i)).is_err()
    }
}

/// Buy (first legal option) until the visit closes; the number of purchases.
fn spend(g: &mut Game, p: PlayerId) -> usize {
    let mut n = 0;
    while let Some(Pending::Timewarp { .. }) = g.players[p].pending.last() {
        check_no_leave(g, p);
        let i = (0..16).find(|i| g.option_legal(p, *i)).expect("a legal buy");
        g.apply(p, Action::Choose(i)).unwrap();
        n += 1;
        // Answer whatever the bought card opened on top of the visit.
        while let Some(top) = g.players[p].pending.last() {
            if matches!(top, Pending::Timewarp { .. }) {
                break;
            }
            let j = (0..top.len()).find(|j| g.option_legal(p, *j)).unwrap();
            g.apply(p, Action::Choose(j)).unwrap();
        }
        assert!(n < 20);
    }
    n
}

#[test]
fn leave_is_never_legal_and_the_visit_ends_when_the_chronum_is_spent() {
    for major in [false, true] {
        for seed in 0..12 {
            let mut g = game_37_2(9100 + seed);
            g.with_recruit(0, |c| taverngym::content::timewarp::open(c, 0, major));
            if !in_visit(&g, 0) {
                continue;
            }
            assert!(spend(&mut g, 0) >= 1);
            assert!(!in_visit(&g, 0), "the visit closed by itself");
            assert!(g.legal_mask(0)[taverngym::actions::A_END], "the turn goes on");
        }
    }
}

#[test]
fn experimental_visit_has_no_leave_either() {
    let cfg = RulesConfig {
        experimental_mode: true,
        num_players: 2,
        hero_pool: vec!["TB_BaconShop_HERO_34".into()],
        hero_choices: 1,
        guaranteed_heroes: vec![],
        ..RulesConfig::default()
    };
    let mut g = Game::new(77, cfg);
    for p in 0..2 {
        g.apply(p, Action::Choose(0)).unwrap();
    }
    g.with_recruit(0, |c| taverngym::content::timewarp::open(c, 0, false));
    assert!(in_visit(&g, 0));
    spend(&mut g, 0);
    assert!(!in_visit(&g, 0));
}

#[test]
fn a_visit_that_can_buy_nothing_never_opens() {
    let mut g = game_37_2(9200);
    g.cfg.timewarp_chronum = 0;
    g.with_recruit(0, |c| taverngym::content::timewarp::open(c, 0, false));
    assert!(!in_visit(&g, 0), "nothing affordable: the visit ends at once");
    assert!(g.legal_mask(0)[taverngym::actions::A_END]);
}

#[test]
fn an_old_save_stuck_in_an_unaffordable_visit_is_not_a_dead_end() {
    // A state saved before the rule (or edited) with nothing affordable: the only legal
    // choice closes it, so the clock / bots can never stall.
    let mut g = game_37_2(9300);
    let item = Item::Minion(minion(&mut g, 0, "BG36_764"));
    g.players[0].pending.push(Pending::Timewarp {
        options: vec![(item, 2)],
        chronum: 1,
        major: false,
    });
    let mask = g.legal_mask(0);
    assert!(!mask[A_CHOOSE]);
    assert!(mask[A_CHOOSE + 1]);
    g.apply(0, Action::Choose(1)).unwrap();
    assert!(!in_visit(&g, 0));
}

#[test]
fn the_turn_end_buys_out_a_visit_without_leaving() {
    // End-of-turn resolution picks random legal options: it buys until the Chronum is spent.
    let mut g = game_37_2(9400);
    g.with_recruit(0, |c| taverngym::content::timewarp::open(c, 0, true));
    let Some(Pending::Timewarp { chronum, .. }) = g.players[0].pending.last().cloned() else {
        panic!("expected a visit")
    };
    // Resolve as the clock would: random legal choices (never a leave) until it closes.
    let mut rng = 1u64;
    while let Some(top) = g.players[0].pending.last() {
        let legal: Vec<usize> = (0..top.len()).filter(|i| g.option_legal(0, *i)).collect();
        if let Some(Pending::Timewarp { options, .. }) = g.players[0].pending.last() {
            assert!(!legal.contains(&options.len()));
        }
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        g.apply(0, Action::Choose(legal[(rng >> 33) as usize % legal.len()])).unwrap();
    }
    assert!(chronum > 0);
}
