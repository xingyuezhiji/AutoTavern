//! Tests of the patch 37.2 package `p372_heroes` (one test per card at least).

mod common;
#[allow(unused_imports)]
use common::*;
use taverngym::types::Races;

fn power(g: &Game, p: PlayerId) -> &taverngym::state::HeroPowerState {
    &g.players[p].powers[0]
}

fn start_of_turn(g: &mut Game, p: PlayerId) {
    g.with_recruit(p, |c| {
        c.run_player_hook(0, |s| s.start_of_turn, "start of turn")
    });
}

/// The tiers of the top Discover's options.
fn discover_tiers(g: &Game, p: PlayerId) -> Vec<u8> {
    let Some(Pending::Discover { options, .. }) = g.players[p].pending.last() else {
        panic!("expected a Discover")
    };
    options.iter().map(|i| db().get(i.card()).tier).collect()
}

#[test]
fn strategic_edge_discovers_a_tier_one_minion_improved_by_minions_bought_this_turn() {
    let mut g = game(37300);
    g.players[0].set_hero_power(0, cid("PREVIEW_300p"));
    g.players[0].gold = 20;
    g.apply(0, Action::HeroPower(0)).unwrap();
    let tiers = discover_tiers(&g, 0);
    assert!(!tiers.is_empty() && tiers.iter().all(|t| *t == 1), "{tiers:?}");
    g.apply(0, Action::Choose(0)).unwrap();
    // Next turn's use, after buying two minions: Tier 3.
    let mut g = game(37301);
    g.players[0].set_hero_power(0, cid("PREVIEW_300p"));
    g.players[0].gold = 20;
    g.players[0].tier = 3;
    for _ in 0..2 {
        let slot = g.players[0]
            .shop
            .iter()
            .position(|s| s.item.as_minion().is_some())
            .unwrap();
        g.apply(0, Action::Buy(slot)).unwrap();
    }
    g.apply(0, Action::HeroPower(0)).unwrap();
    let tiers = discover_tiers(&g, 0);
    assert!(!tiers.is_empty() && tiers.iter().all(|t| *t == 3), "{tiers:?}");
}

#[test]
fn strategic_edge_counts_minions_not_spells_and_starts_over_each_turn() {
    let mut g = game(37302);
    g.players[0].set_hero_power(0, cid("PREVIEW_300p"));
    let hp = cid("PREVIEW_300p");
    g.with_recruit(0, |c| {
        c.emit(taverngym::event::Event::Bought {
            side: 0,
            card: cid("BG28_897"),
            eid: 0,
            sid: 0,
            price: 1,
        })
    });
    assert_eq!(g.with_recruit(0, |c| c.turn_data(0, hp)), 0, "a spell");
    g.players[0].turn_data.push((hp, 9));
    end_turn_all(&mut g);
    assert_eq!(g.with_recruit(0, |c| c.turn_data(0, hp)), 0, "a new turn");
    // Capped at the highest regular Tier.
    g.players[0].turn_data.push((hp, 9));
    g.players[0].gold = 20;
    g.apply(0, Action::HeroPower(0)).unwrap();
    let tiers = discover_tiers(&g, 0);
    assert!(!tiers.is_empty() && tiers.iter().all(|t| *t == 6), "{tiers:?}");
}

#[test]
fn dawn_of_the_infinite_skips_turn_one_for_the_major_timewarp_and_locks_its_cards() {
    let mut g = game(37303);
    g.players[0].set_hero_power(0, cid("PREVIEW_301p"));
    assert_eq!(g.turn, 1);
    start_of_turn(&mut g, 0);
    assert_eq!(g.players[0].gold, 0);
    assert!(g.players[0].skipping, "the first turn is skipped");
    let Some(Pending::Timewarp {
        options,
        chronum,
        major,
    }) = g.players[0].pending.last().cloned()
    else {
        panic!("expected the Timewarp")
    };
    assert!(major, "the Major Timewarp");
    // Buy a minion from it, then spend the rest (there is no leaving).
    let i = options
        .iter()
        .position(|(item, cost)| item.as_minion().is_some() && *cost <= chronum)
        .expect("an affordable minion");
    let bought = options[i].0.card();
    g.apply(0, Action::Choose(i)).unwrap();
    finish_timewarp(&mut g, 0);
    assert!(g.players[0].pending.is_empty());
    let hid = g.players[0]
        .hand
        .iter()
        .find(|h| h.item.card() == bought)
        .map(|h| h.hid)
        .expect("the bought card is in the hand");
    g.apply(0, Action::EndTurn).unwrap();
    let card = |g: &Game| g.players[0].hand.iter().find(|h| h.hid == hid).cloned().unwrap();
    assert!(card(&g).locked > 0 && card(&g).held, "locked after the visit");
    // A second start of turn does not visit again.
    start_of_turn(&mut g, 0);
    assert!(g.players[0].pending.is_empty());
    // Unlocked after 45 Gold spent.
    g.players[0].gold = 100;
    g.with_recruit(0, |c| c.spend_gold(0, 44));
    assert!(card(&g).locked > 0, "1 Gold left");
    assert_eq!(power(&g, 0).counter, 44);
    g.with_recruit(0, |c| c.spend_gold(0, 1));
    assert_eq!(card(&g).locked, 0, "unlocked");
    assert!(!card(&g).held);
}

#[test]
fn dawn_of_the_infinite_does_not_lock_cards_from_elsewhere() {
    let mut g = game(37304);
    g.players[0].set_hero_power(0, cid("PREVIEW_301p"));
    let before = give(&mut g, 0, "BG28_897");
    start_of_turn(&mut g, 0);
    // Finish the visit; a card arrives from elsewhere during the turn.
    finish_timewarp(&mut g, 0);
    let later = give(&mut g, 0, "BG36_345");
    g.apply(0, Action::EndTurn).unwrap();
    for hid in [before, later] {
        let h = g.players[0].hand.iter().find(|h| h.hid == hid).unwrap();
        assert_eq!(h.locked, 0, "not bought in the Timewarp");
    }
}

/// 37.2 lobby limits (opt-in `hero_lobby_37_2`).
#[test]
fn hero_lobby_limits_of_37_2() {
    let lobby = |seed: u64, p372: bool| {
        let cfg = RulesConfig {
            aberration_forced: true,
            hero_lobby_37_2: p372,
            ..RulesConfig::default()
        };
        Game::new(seed, cfg)
    };
    let seed = (0..500u64)
        .find(|s| lobby(*s, false).lobby_races.intersects(Races::PIRATE))
        .expect("a lobby with Pirates and Aberrations");
    let ids = |g: &Game| -> Vec<String> { g.lobby_heroes().map(|c| c.id.clone()).collect() };
    let old = ids(&lobby(seed, false));
    let new = ids(&lobby(seed, true));
    for h in ["TB_BaconShop_HERO_27", "TB_BaconShop_HERO_49"] {
        assert!(old.contains(&h.to_string()), "{h} in a 36.6.3 Pirate lobby");
        assert!(!new.contains(&h.to_string()), "{h} out of a 37.2 Pirate lobby");
    }
    for h in ["BG34_HERO_000", "BG34_HERO_004"] {
        assert!(!old.contains(&h.to_string()), "{h} out of a 36.6.3 Aberration lobby");
        assert!(new.contains(&h.to_string()), "{h} back in a 37.2 Aberration lobby");
    }
    // The default stays 36.6.3: the same lobby, the same random stream.
    assert_eq!(lobby(seed, false).lobby_races, lobby(seed, true).lobby_races);
}

#[test]
fn new_heroes_offered_with_weight_5() {
    // 37.2 preset: Vanessa and Eternus weigh 5 in the hero offer draws; the 36.6.3 default
    // stays uniform. (Guaranteed heroes off, so only the weights shape the deal.)
    assert!(RulesConfig::default().hero_offer_weights.is_empty());
    let new = ["PREVIEW_300", "PREVIEW_301"];
    let cfg = RulesConfig {
        guaranteed_heroes: vec![],
        ..RulesConfig::patch_37_2()
    };
    assert_eq!(
        cfg.hero_offer_weights,
        vec![("PREVIEW_300".to_string(), 5), ("PREVIEW_301".to_string(), 5)]
    );
    use std::collections::HashMap;
    // Per hero: lobbies it could be offered in, lobbies it was the first draw, lobbies offered.
    let mut eligible: HashMap<String, u32> = HashMap::new();
    let mut first: HashMap<String, u32> = HashMap::new();
    let mut offered: HashMap<String, u32> = HashMap::new();
    let seeds = 6000u64;
    for seed in 0..seeds {
        let g = Game::new(seed, cfg.clone());
        for h in g.lobby_heroes() {
            *eligible.entry(h.id.clone()).or_default() += 1;
        }
        let mut dealt = vec![];
        for p in &g.players {
            let Some(Pending::HeroSelect { options }) = p.pending.first() else {
                panic!("no hero offer")
            };
            dealt.extend(options.iter().map(|c| db().get(*c).id.clone()));
        }
        *first.entry(dealt[0].clone()).or_default() += 1;
        let n = dealt.len();
        dealt.sort();
        dealt.dedup();
        assert_eq!(dealt.len(), n, "a hero offered to two seats (seed {seed})");
        for h in dealt {
            *offered.entry(h).or_default() += 1;
        }
    }
    let rate = |m: &HashMap<String, u32>, h: &str| {
        m.get(h).copied().unwrap_or(0) as f64 / eligible[h] as f64
    };
    let others: Vec<&String> = eligible.keys().filter(|h| !new.contains(&h.as_str())).collect();
    let mean = |m: &HashMap<String, u32>| {
        others.iter().map(|h| rate(m, h)).sum::<f64>() / others.len() as f64
    };
    let (first_other, offered_other) = (mean(&first), mean(&offered));
    let first_new = new.iter().map(|h| rate(&first, h)).sum::<f64>() / 2.0;
    for h in new {
        eprintln!(
            "{h}: first draw {:.4} ({:.2}x), offered {:.4} ({:.2}x)",
            rate(&first, h),
            rate(&first, h) / first_other,
            rate(&offered, h),
            rate(&offered, h) / offered_other
        );
    }
    eprintln!("other heroes ({}): first draw {first_other:.4}, offered {offered_other:.4}", others.len());
    // One draw: 5x (the first seat's first option is one draw from the whole lobby).
    let ratio = first_new / first_other;
    assert!((4.25..=5.75).contains(&ratio), "first-draw ratio {ratio:.2}");
    // Over the whole deal (16 draws without replacement) the new heroes are still far ahead.
    for h in new {
        assert!(rate(&offered, h) > 2.5 * offered_other, "{h} offered rate");
    }
}

#[test]
fn hero_offer_weights_validated() {
    let bad = r#"{"preset": "37.2", "hero_offer_weights": [["PREVIEW_300", 0]]}"#;
    assert!(RulesConfig::from_json(bad).is_err());
    let cfg = RulesConfig::from_json(r#"{"preset": "37.2"}"#).unwrap();
    assert_eq!(cfg.hero_offer_weights.len(), 2);
    let cfg = RulesConfig::from_json(r#"{"preset": "36.6.3"}"#).unwrap();
    assert!(cfg.hero_offer_weights.is_empty());
}

#[test]
fn new_heroes_guaranteed_in_37_2() {
    // 37.2: both new heroes are offered in every game (official: "For the first two weeks
    // after the patch goes live, both new heroes are offered in every game"). The 36.6.3
    // default keeps Drest'agath and Kith'ix. As with the old guarantee, a hero the deal
    // already gave to a seat stays there (both can share a seat); one moved in by the
    // guarantee goes to a seat that has no guaranteed hero yet.
    let cfg = RulesConfig::patch_37_2();
    assert_eq!(cfg.guaranteed_heroes, vec!["PREVIEW_300".to_string(), "PREVIEW_301".to_string()]);
    assert_eq!(
        RulesConfig::default().guaranteed_heroes,
        vec!["BG36_HERO_000".to_string(), "BG36_HERO_002".to_string()]
    );
    let mut shared = 0;
    for seed in 0..500u64 {
        let g = Game::new(seed, cfg.clone());
        let seat_of = |id: &str| {
            g.players.iter().position(|p| {
                let Some(Pending::HeroSelect { options }) = p.pending.first() else {
                    panic!("no hero offer")
                };
                options.iter().any(|c| db().get(*c).id == id)
            })
        };
        let (a, b) = (seat_of("PREVIEW_300"), seat_of("PREVIEW_301"));
        assert!(a.is_some() && b.is_some(), "seed {seed}: {a:?} {b:?}");
        shared += usize::from(a == b);
        let mut dealt: Vec<CardId> = g
            .players
            .iter()
            .flat_map(|p| match p.pending.first() {
                Some(Pending::HeroSelect { options }) => options.clone(),
                _ => vec![],
            })
            .collect();
        let n = dealt.len();
        dealt.sort();
        dealt.dedup();
        assert_eq!(dealt.len(), n, "seed {seed}: a hero offered twice");
    }
    eprintln!("both new heroes in one seat: {shared}/500");
}
