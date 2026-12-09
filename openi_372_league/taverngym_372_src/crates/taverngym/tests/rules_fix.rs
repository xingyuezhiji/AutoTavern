//! Rules the fork follows where the user's rulings differ from upstream (branch `rules-fix`).

mod common;
use common::*;

/// Every log line of the last simulated combat (needs `record_log`).
fn combat_log(g: &Game) -> Vec<String> {
    g.last_frames.iter().flat_map(|f| f.log.clone()).collect()
}

/// Which side's minion made the first attack of the last simulated combat.
fn first_attack_side(g: &Game) -> Option<char> {
    combat_log(g)
        .iter()
        .find(|l| l.contains(" attacks "))
        .and_then(|l| l.split("'s ").next())
        .and_then(|w| w.chars().last())
}

#[test]
fn first_attacker_ignores_tavern_tier() {
    // Same number of minions: random, whatever the Tavern Tiers are.
    let mut seen = [0; 2];
    for seed in 0..60 {
        let mut g = game(10_000 + seed);
        g.cfg.record_log = true;
        g.players[0].tier = 6;
        g.players[1].tier = 1;
        set_board(&mut g, 0, &["BG36_345"]);
        set_board(&mut g, 1, &["BG36_345"]);
        fight(&mut g);
        match first_attack_side(&g) {
            Some('0') => seen[0] += 1,
            Some('1') => seen[1] += 1,
            other => panic!("no first attack: {other:?}"),
        }
    }
    assert!(
        seen[0] > 0 && seen[1] > 0,
        "both sides go first sometimes: {seen:?}"
    );
}

#[test]
fn minion_start_of_combat_alternates_sides() {
    // p0 has more minions, so it goes first: p0's 1st, p1's 1st, p0's 2nd, p1's 2nd, p0's 3rd.
    // A minion without Start of Combat takes no turn. (Hopebringer: Start of Combat buff.)
    let mut g = game(10_100);
    g.cfg.record_log = true;
    set_board(
        &mut g,
        0,
        &["BG36_364", "BG36_345", "BG36_364", "BG36_364", "BG36_345"],
    );
    set_board(&mut g, 1, &["BG36_364", "BG36_364"]);
    fight(&mut g);
    let order: Vec<String> = combat_log(&g)
        .iter()
        .filter(|l| l.contains(" Start of Combat: "))
        .map(|l| l.split_whitespace().nth(1).unwrap().to_string())
        .collect();
    assert_eq!(order, ["p0", "p1", "p0", "p1", "p0"]);
}

#[test]
fn unaffordable_trinket_costs_the_gold_you_have() {
    // A paid offer with too little Gold for every option still opens; each option costs
    // min(price, Gold).
    use taverngym::cards::CardKind;
    let mut g = game(10_200);
    g.turn = 6;
    g.players[0].gold = 1;
    g.offer_trinkets(0, CardKind::TrinketLesser);
    let Some(Pending::Trinket { options, .. }) = g.players[0].pending.last().cloned() else {
        panic!("the offer opens")
    };
    let i = (0..options.len())
        .max_by_key(|i| g.trinket_price(0, options[*i]))
        .unwrap();
    let t = options[i];
    assert!(g.trinket_price(0, t) > 1, "list price above the Gold");
    assert!((0..options.len()).all(|i| g.option_legal(0, i)));
    g.apply(0, Action::Choose(i)).unwrap();
    assert_eq!(g.players[0].gold, 0);
    assert!(g.players[0].has_trinket_id(t));
}

#[test]
fn marin_and_buttons_ban_only_in_their_extra_offer() {
    // Souvenir Stand / Trip Vouchers / Ornate Clock: out of Marin's Turn 5 and Buttons' Turn 8
    // offers, offered as usual in the regular ones.
    for hero in ["BG30_HERO_304", "BG32_HERO_002"] {
        for id in [
            "BG30_MagicItem_888",
            "BG30_MagicItem_891",
            "BG32_MagicItem_271",
        ] {
            let mut g = game(10_300);
            g.players[0].hero = Some(cid(hero));
            g.players[1].hero = Some(cid(hero));
            g.players[1].hero_trinket_offer = true;
            assert!(g.trinket_eligible(0, cid(id)), "{hero} {id}: regular offer");
            assert!(
                !g.trinket_eligible(1, cid(id)),
                "{hero} {id}: hero's extra offer"
            );
        }
    }
}

#[test]
fn genn_bans_reinvigorating_light() {
    let mut g = game(10_400);
    let light = cid("BG36_MagicItem_411");
    assert!(g.trinket_eligible(0, light));
    g.players[0].hero = Some(cid("BG35_HERO_001"));
    assert!(!g.trinket_eligible(0, light));
}

const REDEMPTION: &str = "TB_Bacon_Secrets_10";
const SEWER_RAT: &str = "BG19_010"; // Deathrattle: summon a Half-Shell

fn ids(c: &Ctx, side: usize) -> Vec<String> {
    c.boards[side]
        .iter()
        .map(|m| db().get(m.card).id.clone())
        .collect()
}

#[test]
fn redemption_comes_after_deathrattle_and_reborn() {
    // Deathrattle, then Reborn, then Redemption, all where the minion stood.
    let mut g = game(10_500);
    set_board(&mut g, 0, &["BG36_345", SEWER_RAT, "BG35_155"]);
    g.players[0].board[1].give(Kw::REBORN);
    set_board(&mut g, 1, &["BG36_345"]);
    g.players[0].secrets.push(cid(REDEMPTION));
    let mut c = combat_ctx(&mut g);
    let rat = c.boards[0][1].eid;
    c.destroy(rat);
    c.resolve_deaths();
    let b = ids(&c, 0);
    assert_eq!(b.len(), 5, "{b:?}");
    assert_eq!(
        [&b[0], &b[2], &b[3], &b[4]],
        ["BG36_345", SEWER_RAT, SEWER_RAT, "BG35_155"]
    );
    assert_ne!(
        b[1], SEWER_RAT,
        "the Deathrattle's summon is left of both: {b:?}"
    );
    assert!(!c.boards[0][2].has(Kw::REBORN) && !c.boards[0][3].has(Kw::REBORN));
    drop(c);
    assert!(g.players[0].secrets.is_empty());
    // One slot short: the Deathrattle and Reborn get it, Redemption doesn't trigger (kept).
    let mut g = game(10_501);
    let mut board = vec![SEWER_RAT];
    board.extend(["BG35_155"; 5]);
    set_board(&mut g, 0, &board);
    g.players[0].board[0].give(Kw::REBORN);
    set_board(&mut g, 1, &["BG36_345"]);
    g.players[0].secrets.push(cid(REDEMPTION));
    let mut c = combat_ctx(&mut g);
    let rat = c.boards[0][0].eid;
    c.destroy(rat);
    c.resolve_deaths();
    let b = ids(&c, 0);
    assert_eq!(b.len(), 7, "{b:?}");
    assert_eq!(b[1], SEWER_RAT, "Reborn right of the Half-Shell: {b:?}");
    drop(c);
    assert_eq!(g.players[0].secrets, vec![cid(REDEMPTION)]);
}

#[test]
fn redemption_goes_to_the_leftmost_of_simultaneous_deaths() {
    let mut g = game(10_600);
    set_board(&mut g, 0, &["BG36_345", "BG35_155"]);
    set_board(&mut g, 1, &["BG36_345"]);
    g.players[0].secrets.push(cid(REDEMPTION));
    let mut c = combat_ctx(&mut g);
    let both: Vec<_> = c.boards[0].iter().map(|m| m.eid).collect();
    for e in both {
        c.destroy(e);
    }
    c.resolve_deaths();
    assert_eq!(ids(&c, 0), ["BG36_345"]);
}

#[test]
fn summoning_secret_waits_on_a_full_board() {
    // Venomstrike Trap with 7 minions: no trigger, the Secret is kept. With 6 it fires.
    for (n, fires) in [(7, false), (6, true)] {
        let mut g = game(10_700);
        set_board(&mut g, 0, &vec!["BG35_155"; n]);
        set_board(&mut g, 1, &["BG36_345"]);
        g.players[0].secrets.push(cid("TB_Bacon_Secrets_01"));
        let mut c = combat_ctx(&mut g);
        let (a, d) = (c.boards[1][0].eid, c.boards[0][0].eid);
        taverngym::combat::do_attack(&mut c, 1, a, d);
        assert_eq!(c.boards[0].len(), 7, "n = {n}");
        drop(c);
        assert_eq!(g.players[0].secrets.is_empty(), fires, "n = {n}");
    }
    // Redemption: the Deathrattle fills the board again first.
    let mut g = game(10_701);
    let mut board = vec![SEWER_RAT];
    board.extend(["BG35_155"; 6]);
    set_board(&mut g, 0, &board);
    set_board(&mut g, 1, &["BG36_345"]);
    g.players[0].secrets.push(cid(REDEMPTION));
    let mut c = combat_ctx(&mut g);
    let rat = c.boards[0][0].eid;
    c.destroy(rat);
    c.resolve_deaths();
    assert_eq!(c.boards[0].len(), 7);
    assert!(!ids(&c, 0).contains(&SEWER_RAT.to_string()));
    drop(c);
    assert_eq!(g.players[0].secrets, vec![cid(REDEMPTION)]);
}

/// Who ran each Start of Combat of the last simulated combat, in order ("p0" / "p1").
fn soc_order(g: &Game) -> Vec<String> {
    combat_log(g)
        .iter()
        .filter(|l| l.contains(" Start of Combat: "))
        .map(|l| l.split_whitespace().nth(1).unwrap().to_string())
        .collect()
}

#[test]
fn illidan_second_attack_only_by_the_original_right_most() {
    // Left- and right-most get +2/+1, the left-most attacks, then the original right-most.
    let mut g = game(10_800);
    g.cfg.record_log = true;
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_069"));
    set_board(&mut g, 0, &["BG36_345", "BG35_155", "BG36_345"]);
    set_board(&mut g, 1, &["BG35_155"]);
    fight(&mut g);
    let log = combat_log(&g);
    let soc_attacks: Vec<&String> = log
        .iter()
        .skip_while(|l| !l.contains("Start of Combat: "))
        .filter(|l| l.contains(" attacks "))
        .take(2)
        .collect();
    assert_eq!(soc_attacks.len(), 2, "{log:?}");
    assert!(
        soc_attacks.iter().all(|l| l.contains("p0's")),
        "{soc_attacks:?}"
    );
    // One minion: +2/+1 once and one attack.
    let mut g = game(10_801);
    g.cfg.record_log = true;
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_069"));
    set_board(&mut g, 0, &["BG36_345"]);
    set_board(&mut g, 1, &["BG36_345"]);
    g.simulate_combat(0, Some(1), None);
    // 3/3 + 2/1 = 5/4 attacks the enemy 3/3 once and wins at 5/1.
    let last = g.last_frames.last().unwrap();
    assert_eq!((last.boards[0][0].atk, last.boards[0][0].hp), (5, 1));
}

#[test]
fn hero_powers_start_of_combat_by_kind_then_side() {
    // Bru'kan, then Al'Akir, then Illidan, whichever side attacks first (p0 has more minions).
    let mut g = game(10_900);
    g.cfg.record_log = true;
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_069")); // Illidan
    g.set_hero_power(1, 0, cid("TB_BaconShop_HP_086")); // Al'Akir
    set_board(&mut g, 0, &["BG35_155", "BG35_155"]);
    set_board(&mut g, 1, &["BG35_155"]);
    fight(&mut g);
    assert_eq!(soc_order(&g), ["p1", "p0"]);
    let mut g = game(10_901);
    g.cfg.record_log = true;
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_086")); // Al'Akir
    g.set_hero_power(1, 0, cid("BG22_HERO_001p")); // Bru'kan, Fire chosen
    g.players[1].powers[0].counter = 2;
    set_board(&mut g, 0, &["BG35_155", "BG35_155"]);
    set_board(&mut g, 1, &["BG35_155"]);
    fight(&mut g);
    assert_eq!(soc_order(&g), ["p1", "p0"]);
}

#[test]
fn cariel_stops_offering_more_minions_at_seven() {
    // Conviction already buffs 7 minions: only +1 Attack / +1 Health are offered.
    for (more, options) in [(5, 3), (6, 2)] {
        let mut g = game(11_000 + more as u64);
        g.set_hero_power(0, 0, cid("BG21_HERO_000p"));
        g.players[0].powers[0].values = vec![more, 0, 0];
        end_turn_all(&mut g);
        let top = g.players[0].pending.last().expect("the improvement choice");
        assert_eq!(top.len(), options, "{} minions", more + 1);
    }
}

#[test]
fn inject_sets_the_hero_extra_offer_flag() {
    let mut g = game(11_100);
    taverngym::inject::inject(
        &mut g,
        &serde_json::json!({"players": {"0": {"hero_trinket_offer": true}}}),
    )
    .unwrap();
    assert!(g.players[0].hero_trinket_offer);
    assert!(!g.players[1].hero_trinket_offer);
}

#[test]
fn invariant_paid_trinket_offer_only_on_trinket_turns() {
    // Card AH: Turns 6 / 9, plus Turns 5 / 8 (Marin's / Buttons' extra offer).
    let open = |turn: u32, power: Option<&str>| {
        let mut g = game(11_200);
        g.turn = turn;
        if power == Some("swap") {
            g.players[0].hero = Some(cid("BG20_HERO_202"));
        }
        if let Some(hp) = power.filter(|x| *x != "swap") {
            g.set_hero_power(0, 0, cid(hp));
        }
        let t = g.trinket_universe[0];
        g.players[0].pending.push(Pending::Trinket {
            options: vec![t],
            free: false,
            replace: None,
        });
        taverngym::invariants::check(&g)
            .iter()
            .any(|v| v.contains("trinket offer on turn"))
    };
    assert!(!open(6, None));
    assert!(!open(9, None));
    assert!(open(7, None));
    assert!(
        !open(5, None) && !open(8, None),
        "Turns 5 / 8: the offering power may be gone"
    );
    assert!(open(4, None) && open(10, None));
    assert!(!open(5, Some("BG30_HERO_304p"))); // Marin
    assert!(!open(8, Some("BG32_HERO_002p"))); // Buttons
    // A hero whose power changes each turn may have made it with the power it had.
    assert!(!open(5, Some("swap")) && !open(8, Some("swap")) && open(7, Some("swap")));
}

#[test]
fn a_truncated_combat_says_which_limit_cut_it() {
    use taverngym::combat::Truncation;
    let setup = |seed: u64| {
        let mut g = game(seed);
        set_board(&mut g, 0, &["BG35_155", "BG35_155", "BG35_155"]);
        set_board(&mut g, 1, &["BG35_155", "BG35_155", "BG35_155"]);
        g
    };
    let mut g = setup(11_300);
    let out = fight(&mut g);
    assert!(!out.truncated && out.truncation.is_none());
    let mut g = setup(11_301);
    g.cfg.max_combat_attacks = 1;
    let out = fight(&mut g);
    assert_eq!(
        (out.winner, out.truncation),
        (2, Some(Truncation::AttackCap))
    );
    let mut g = setup(11_302);
    g.cfg.max_effect_depth = 0;
    assert_eq!(fight(&mut g).truncation, Some(Truncation::EffectDepth));
    // The game counts them by reason.
    let mut g = game(11_303);
    for p in 0..8 {
        set_board(&mut g, p, &["BG35_155", "BG35_155", "BG35_155"]);
    }
    g.cfg.max_combat_attacks = 1;
    end_turn_all(&mut g);
    assert!(g.truncated_combats > 0);
    assert_eq!(g.truncated_by, [g.truncated_combats, 0, 0, 0]);
}

#[test]
fn marin_or_buttons_power_bans_in_its_extra_offer_whatever_the_hero() {
    // A hero holding Marin's / Buttons' power (Genn, BG20_HERO_202...): its extra offer bans
    // them too (user ruling 10-26: by the power).
    for hero in ["BG35_HERO_001", "BG20_HERO_202"] {
        let mut g = game(11_400);
        g.players[0].hero = Some(cid(hero));
        g.players[0].hero_trinket_offer = true;
        for id in [
            "BG30_MagicItem_888",
            "BG30_MagicItem_891",
            "BG32_MagicItem_271",
        ] {
            assert!(!g.trinket_eligible(0, cid(id)), "{hero} {id}");
        }
    }
}

/// The state as JSON without what only `record_log` writes (log lines, per-turn events, combat
/// frames, minion stat histories) and the flag itself.
fn without_log(g: &Game) -> String {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                // `recruit_events`: the views' list of what the last action set off, only
                // recorded with the log.
                for k in ["log", "turn_events", "frames", "mods", "record_log", "recruit_events"] {
                    m.remove(k);
                }
                m.values_mut().for_each(strip);
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(g).unwrap();
    strip(&mut v);
    v.to_string()
}

#[test]
fn record_log_does_not_change_the_game() {
    // Card BD samples 3000000005 / 3000000001 among them: same seed, same (bot) actions.
    for seed in [3_000_000_005u64, 3_000_000_001, 1, 2] {
        let mut a = Game::new(seed, RulesConfig::default());
        let mut b = Game::new(
            seed,
            RulesConfig {
                record_log: true,
                ..RulesConfig::default()
            },
        );
        while !a.is_over() {
            let mut moved = false;
            for p in 0..8 {
                if a.is_over() || !a.needs_action(p) {
                    continue;
                }
                let x = taverngym::bot::choose_action(&mut a, p).encode();
                let y = taverngym::bot::choose_action(&mut b, p).encode();
                assert_eq!(x, y, "seed {seed} turn {} p{p}", a.turn);
                a.apply_index(p, x).unwrap();
                b.apply_index(p, x).unwrap();
                moved = true;
            }
            assert!(moved);
        }
        assert_eq!(without_log(&a), without_log(&b), "seed {seed}");
    }
}

/// Buy the first Tavern minion and play it; returns its entity id. It holds a pool copy.
fn buy_and_play(g: &mut Game) -> u32 {
    g.players[0].gold = 50;
    let i = g.players[0]
        .shop
        .iter()
        .position(|s| s.item.as_minion().is_some())
        .unwrap();
    g.apply(0, Action::Buy(i)).unwrap();
    play_last(g, 0);
    while g.players[0].pending.last().is_some() {
        g.apply(0, Action::Choose(0)).unwrap();
    }
    g.players[0].board.last().unwrap().eid
}

fn pool_ok(g: &Game) -> bool {
    let (held, initial) = taverngym::invariants::pool_balance(g);
    held == initial && taverngym::invariants::pool_species_violations(g).is_empty()
}

#[test]
fn golden_hammer_reverts_only_the_minion_it_made_golden() {
    // Card BI fuzz (seeds 5839 / 5416 / 10097 / 14248): the minion made Golden is transformed
    // (Shrine of Evolution keeps its entity id); at the next turn start the Hammer must not turn
    // the new minion back into the old card.
    let mut g = game(11_500);
    let eid = buy_and_play(&mut g);
    assert!(pool_ok(&g));
    give(&mut g, 0, "BG24_Reward_719t");
    cast_on(&mut g, 0, 0);
    assert!(g.players[0].board[0].golden);
    g.with_recruit(0, |c| {
        taverngym::content::grant_trinket(c, 0, cid("BG32_MagicItem_400"))
    });
    let now = g.players[0].board[0].card;
    assert_eq!(g.players[0].board[0].eid, eid, "transformed in place");
    assert!(pool_ok(&g));
    end_turn_all(&mut g);
    let m = g.players[0].board.iter().find(|m| m.eid == eid).unwrap();
    assert_eq!(m.card, now, "not turned back into the Hammer's minion");
    assert!(pool_ok(&g));
}

#[test]
fn kerrigan_morphs_only_a_zerg() {
    // Card BI fuzz (seed 7849): the minion Kerrigan's pick was for is no longer a Zerg
    // (transformed in place); the pick must not morph it.
    let mut g = game(11_600);
    let eid = buy_and_play(&mut g);
    let before = g.players[0].board[0].card;
    let power = cid("BG31_HERO_811p3");
    g.set_hero_power(0, 0, power);
    g.players[0].pending.clear();
    g.players[0].powers[0].values = vec![eid as i32];
    let ultra = g.with_recruit(0, |c| c.new_minion(0, cid("BG31_HERO_811t10")));
    g.players[0].pending.push(Pending::Discover {
        source: power,
        options: vec![Item::Minion(ultra)],
    });
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].board[0].card, before);
    assert!(pool_ok(&g));
}

#[test]
fn an_outside_policy_copying_the_bot_plays_the_same_game() {
    // User 10-26: the bot draws from its own stream per seat, not from the game's RNG, so a
    // policy outside the game (eval driver `ext:`) that answers what the bot would answer leaves
    // the game exactly as the built-in bot does.
    for seed in [3_000_000_000u64, 3_000_000_001, 7, 8, 9] {
        let mut a = Game::new(seed, RulesConfig::default());
        let mut b = Game::new(seed, RulesConfig::default());
        while !a.is_over() {
            let mut moved = false;
            for p in 0..8 {
                if a.is_over() || !a.needs_action(p) {
                    continue;
                }
                let x = taverngym::bot::choose_action(&mut a, p).encode();
                // Seat 0 of game b: the answer is computed on a copy, as an outside process sees
                // the state without touching the game.
                let y = if p == 0 {
                    taverngym::bot::choose_action(&mut b.clone(), p).encode()
                } else {
                    taverngym::bot::choose_action(&mut b, p).encode()
                };
                assert_eq!(x, y, "seed {seed} turn {} p{p}", a.turn);
                a.apply_index(p, x).unwrap();
                b.apply_index(p, y).unwrap();
                moved = true;
            }
            assert!(moved);
        }
        assert_eq!(without_log(&a), without_log(&b), "seed {seed}");
    }
}
