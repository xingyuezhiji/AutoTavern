//! Card BI A4: the user's rulings (main-session-state) that had no test of their own. Tests only:
//! a failure here is a bug to report, not a reason to change the rule.

mod common;
use common::*;
use taverngym::cards::CardKind;

fn combat_log(g: &Game) -> Vec<String> {
    g.last_frames.iter().flat_map(|f| f.log.clone()).collect()
}

fn ids(c: &Ctx, side: usize) -> Vec<String> {
    c.boards[side]
        .iter()
        .map(|m| db().get(m.card).id.clone())
        .collect()
}

#[test]
fn start_of_combat_stages_trinkets_then_hero_powers_then_minions() {
    // 10-24: Trinkets -> Hero Powers -> ... -> minions, each stage for both sides. p0 attacks first
    // (more minions); p1's Trinket still comes before p0's Hero Power.
    let mut g = game(20_000);
    g.cfg.record_log = true;
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_086")); // Al'Akir
    set_board(&mut g, 0, &["BG36_364", "BG35_155"]); // Hopebringer
    set_board(&mut g, 1, &["BG35_155"]);
    g.players[1].trinkets.push(cid("BG30_MagicItem_902")); // Holy Mallet
    fight(&mut g);
    let soc: Vec<String> = combat_log(&g)
        .into_iter()
        .filter(|l| l.contains(" Start of Combat: "))
        .map(|l| l.split(" Start of Combat: ").nth(1).unwrap().to_string())
        .collect();
    let at = |name: &str| soc.iter().position(|x| x == name).unwrap();
    let mallet = db().get(cid("BG30_MagicItem_902")).name.clone();
    let akir = db().get(cid("TB_BaconShop_HP_086")).name.clone();
    let hope = db().get(cid("BG36_364")).name.clone();
    assert!(at(&mallet) < at(&akir) && at(&akir) < at(&hope), "{soc:?}");
}

#[test]
fn secrets_copy_goes_right_cobra_last_and_both_fire_in_acquisition_order() {
    // 10-24: the 3/3 copy right of the attacked minion, the Cobra at the end; several Secrets all
    // fire, in the order they were got; they fire on the attack, before the death.
    let mut g = game(20_100);
    g.cfg.record_log = true;
    set_board(&mut g, 0, &["BG36_345", "BG35_155"]);
    set_board(&mut g, 1, &["BG34_322"]); // 16/32: kills the defender
    g.players[0].secrets = vec![cid("TB_Bacon_Secrets_15"), cid("TB_Bacon_Secrets_01")];
    let mut c = combat_ctx(&mut g);
    let (a, d) = (c.boards[1][0].eid, c.boards[0][0].eid);
    taverngym::combat::do_attack(&mut c, 1, a, d);
    c.resolve_deaths();
    let b = ids(&c, 0);
    assert_eq!(
        b,
        ["BG36_345", "BG35_155", "BG_EX1_170"],
        "copy right of the dead one, Cobra last: {b:?}"
    );
    assert_eq!((c.boards[0][0].atk, c.boards[0][0].hp), (3, 3));
    drop(c);
    assert!(g.players[0].secrets.is_empty());
    let order: Vec<&String> = g
        .log
        .iter()
        .filter(|l| l.contains("Secret is revealed"))
        .collect();
    assert!(
        order[0].contains(&db().get(cid("TB_Bacon_Secrets_15")).name),
        "{order:?}"
    );
}

#[test]
fn an_unused_secret_stays_for_the_next_combat() {
    let mut g = game(20_200);
    set_board(&mut g, 0, &["BG35_155"]);
    set_board(&mut g, 1, &[]);
    g.players[0].secrets = vec![cid("TB_Bacon_Secrets_07")];
    fight(&mut g);
    assert_eq!(g.players[0].secrets, vec![cid("TB_Bacon_Secrets_07")]);
}

#[test]
fn akazamzarak_is_free_once_a_turn_and_offers_only_missing_normal_secrets() {
    let mut g = game(20_300);
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_020"));
    g.players[0].gold = 0;
    g.players[0].secrets = vec![cid("TB_Bacon_Secrets_01")];
    assert_eq!(g.hero_power_price(0, 0), Some(0));
    assert!(g.can_hero_power(0, 0), "0 Gold is enough");
    g.apply(0, Action::HeroPower(0)).unwrap();
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last().cloned() else {
        panic!("a Discover")
    };
    assert_eq!(options.len(), 3);
    for o in &options {
        let id = db().get(o.card()).id.clone();
        assert!(id != "TB_Bacon_Secrets_01" && !id.ends_with('b'), "{id}");
    }
    g.apply(0, Action::Choose(0)).unwrap();
    assert!(!g.can_hero_power(0, 0), "once a turn");
}

#[test]
fn onyxia_avenge_count_starts_again_each_combat_and_the_whelp_attacks_at_once() {
    let mut g = game(20_400);
    g.set_hero_power(0, 0, cid("BG22_HERO_305p"));
    g.players[0].powers[0].counter = 3;
    set_board(&mut g, 0, &["BG35_155"]);
    set_board(&mut g, 1, &[]);
    fight(&mut g);
    assert_eq!(
        g.players[0].powers[0].counter, 0,
        "reset at Start of Combat"
    );
    // Fourth friendly death: a 1/1 Whelp, which attacks right away.
    g.players[0].powers[0].counter = 3;
    set_board(&mut g, 0, &["BG36_345", "BG35_155"]);
    set_board(&mut g, 1, &["BG35_155"]);
    let mut c = combat_ctx(&mut g);
    let dead = c.boards[0][0].eid;
    c.destroy(dead);
    c.resolve_deaths();
    assert_eq!(c.boards[1][0].hp, 7, "the enemy took the Whelp's attack");
    drop(c);
    assert_eq!(g.players[0].powers[0].level, 1, "improved");
}

#[test]
fn sneed_summons_each_hand_card_once_per_combat() {
    // 10-26: each hand card at most once per combat; ties for highest Health are random.
    let mut g = game(20_500);
    set_board(&mut g, 0, &["BG21_HERO_030t", "BG21_HERO_030t"]);
    set_board(&mut g, 1, &["BG35_155"]);
    give(&mut g, 0, "BG34_322"); // 16/32, the highest
    let mut c = combat_ctx(&mut g);
    for _ in 0..2 {
        let s = c.boards[0]
            .iter()
            .find(|m| m.is_card("BG21_HERO_030t"))
            .unwrap()
            .eid;
        c.destroy(s);
        c.resolve_deaths();
    }
    let kodos = c.boards[0].iter().filter(|m| m.is_card("BG34_322")).count();
    assert_eq!(kodos, 1);
}

#[test]
fn murloc_holmes_decoy_is_up_to_the_opponents_tier() {
    // 10-26 (Q2): the wrong option's Tier is at most the opponent's Tier.
    for seed in 0..10 {
        let mut g = game(20_600 + seed);
        g.set_hero_power(0, 0, cid("BG23_HERO_303p2"));
        for p in 0..8 {
            set_board(&mut g, p, &["BG36_345"]);
        }
        end_turn_all(&mut g);
        g.players[0].gold = 10;
        g.apply(0, Action::HeroPower(0)).unwrap();
        let Some(Pending::Discover { options, .. }) = g.players[0].pending.last().cloned() else {
            panic!("a Discover")
        };
        let o = g.players[0].next_opponent.unwrap_or(0);
        let tier = g.players[o].tier;
        for x in &options {
            assert!(db().get(x.card()).tier <= tier, "seed {seed}");
        }
    }
}

#[test]
fn trastath_pick_unlocks_on_turn_seven() {
    let mut g = game(20_700);
    g.players[0].hand.clear();
    g.set_hero_power(0, 0, cid("BG36_HERO_101p"));
    g.apply(0, Action::Choose(0)).unwrap();
    assert!(g.players[0].hand[0].locked > 0);
    while g.turn < 6 {
        end_turn_all(&mut g);
        assert!(g.players[0].hand[0].locked > 0, "turn {}", g.turn);
    }
    end_turn_all(&mut g);
    assert_eq!(g.turn, 7);
    assert_eq!(g.players[0].hand[0].locked, 0);
}

#[test]
fn thorim_counts_refresh_and_upgrade_gold() {
    // 10-26: Tavern upgrades, Refreshes and Trinkets all count toward the 60.
    let mut g = game(20_800);
    g.players[0].hand.clear();
    g.set_hero_power(0, 0, cid("BG27_HERO_801p2"));
    g.apply(0, Action::Choose(0)).unwrap();
    g.players[0].gold = 20;
    let (r, u) = (g.refresh_price(0), g.upgrade_price(0));
    g.apply(0, Action::Refresh).unwrap();
    g.apply(0, Action::Upgrade).unwrap();
    assert_eq!(g.players[0].powers[0].counter, r + u);
}

/// Kinds of the paid trinket offers open for p0 at each turn start from Turn 2 to Turn 10.
fn trinket_turns(power: &str) -> Vec<(u32, CardKind)> {
    let mut g = game(20_900);
    g.set_hero_power(0, 0, cid(power));
    let mut seen = vec![];
    while g.turn < 10 {
        end_turn_all(&mut g);
        for q in &g.players[0].pending {
            if let Pending::Trinket {
                options,
                free: false,
                replace: None,
            } = q
            {
                seen.push((g.turn, db().get(options[0]).kind));
            }
        }
    }
    seen
}

#[test]
fn marin_extra_lesser_on_turn_five_buttons_extra_greater_on_eight_and_nine_still_comes() {
    use CardKind::{TrinketGreater as G, TrinketLesser as L};
    assert_eq!(trinket_turns("BG30_HERO_304p"), [(5, L), (6, L), (9, G)]);
    assert_eq!(trinket_turns("BG32_HERO_002p"), [(6, L), (8, G), (9, G)]);
    assert_eq!(trinket_turns("TB_BaconShop_HP_035"), [(6, L), (9, G)]);
}

#[test]
fn yshaarj_summon_that_works_from_hand_comes_twice() {
    // 10-26 (user): Y'Shaarj's power summons a minion of your Tier and puts one in your hand; a
    // Flighty Scout ("Start of Combat: if this is in your hand, summon a copy") then summons again
    // from the hand: two on the board. Seeds are tried until the power picks a Scout.
    let scout = cid("BG32_330");
    let mut checked = 0;
    for seed in 0..3000u64 {
        let mut g = game(21_000 + seed);
        g.cfg.record_log = true;
        if !g.universe.contains(&scout) {
            continue;
        }
        g.set_hero_power(0, 0, cid("TB_BaconShop_HP_103"));
        g.players[0].powers[0].counter = 1; // used this turn
        set_board(&mut g, 0, &[]);
        set_board(&mut g, 1, &["BG35_155"]);
        fight(&mut g);
        let log = combat_log(&g);
        let name = &db().get(scout).name;
        if !log.iter().any(|l| l.contains(&format!("summons {name}"))) {
            continue;
        }
        let summons = log
            .iter()
            .filter(|l| l.contains(&format!("summons {name}")))
            .count();
        assert_eq!(summons, 2, "seed {seed}: {log:?}");
        checked += 1;
        if checked == 3 {
            return;
        }
    }
    assert!(checked > 0, "the power never picked a Flighty Scout");
}

/// p0's board from (card, attack, health) and a combat context.
fn board(g: &mut Game, spec: &[(&str, i32, i32)]) {
    let ids: Vec<&str> = spec.iter().map(|x| x.0).collect();
    set_board(g, 0, &ids);
    for (m, x) in g.players[0].board.iter_mut().zip(spec) {
        m.atk = x.1;
        m.max_hp = x.2;
        m.hp = x.2;
    }
    set_board(g, 1, &["BG36_345"]);
}

fn stats_of(c: &Ctx) -> Vec<(i32, i32)> {
    c.boards[0].iter().map(|m| (m.atk, m.hp)).collect()
}

#[test]
fn stormpike_copy_goes_right_of_the_highest_health_minion() {
    // 10-26 (user): right next to the copied minion.
    let mut g = game(21_100);
    board(
        &mut g,
        &[("BG36_345", 3, 3), ("BG36_345", 2, 9), ("BG36_345", 3, 3)],
    );
    let mut c = combat_ctx(&mut g);
    c.when_space(
        0,
        taverngym::engine::SpaceReq::CopyHighest { by_health: true },
    );
    assert_eq!(stats_of(&c), [(3, 3), (2, 9), (2, 9), (3, 3)]);
}

#[test]
fn stormpike_waiting_copy_takes_the_highest_health_minion_when_space_comes() {
    // 10-26 (user): full board, the highest-Health minion is hurt while the copy waits; the copy
    // is of whichever minion has the most Health when a slot frees, right of it.
    let mut g = game(21_200);
    board(
        &mut g,
        &[
            ("BG36_345", 1, 1),
            ("BG36_345", 2, 9),
            ("BG36_345", 3, 3),
            ("BG36_345", 4, 7),
            ("BG36_345", 3, 3),
            ("BG36_345", 3, 3),
            ("BG36_345", 3, 3),
        ],
    );
    let mut c = combat_ctx(&mut g);
    c.when_space(
        0,
        taverngym::engine::SpaceReq::CopyHighest { by_health: true },
    );
    assert_eq!(c.boards[0].len(), 7, "full: it waits");
    c.boards[0][1].hp = 2; // the 2/9 is hurt: the 4/7 has the most Health now
    let first = c.boards[0][0].eid;
    c.destroy(first);
    c.resolve_deaths();
    assert_eq!(
        stats_of(&c),
        [(2, 2), (3, 3), (4, 7), (4, 7), (3, 3), (3, 3), (3, 3)]
    );
}

#[test]
fn highest_attack_copy_goes_right_of_the_copied_minion() {
    // 10-26 (user): BG22_HERO_002p (copy of the highest-Attack minion) like Stormpike Strength:
    // right next to it, the target taken when space comes.
    let mut g = game(21_300);
    board(
        &mut g,
        &[("BG36_345", 3, 3), ("BG36_345", 9, 2), ("BG36_345", 3, 3)],
    );
    let mut c = combat_ctx(&mut g);
    c.when_space(
        0,
        taverngym::engine::SpaceReq::CopyHighest { by_health: false },
    );
    assert_eq!(stats_of(&c), [(3, 3), (9, 2), (9, 2), (3, 3)]);
}

#[test]
fn a_health_price_cannot_kill_you() {
    // 10-27 (user): a price paid with Health (Hasty Excavation, the stickers, Malchezaar) can't
    // take you to 0; it is not legal then. Damage your own minions deal can (Wrath Weaver below).
    let excavation = |health: i32, armor: i32| {
        let mut g = game(21_400);
        g.players[0].health = health;
        g.players[0].armor = armor;
        g.players[0].gold = 0;
        g.players[0].shop.clear();
        let spell = Item::spell(cid("BG28_571"));
        g.players[0]
            .shop
            .push(taverngym::state::ShopSlot::new(9_999, spell));
        let legal = g.legal_mask(0)[Action::Buy(0).encode()];
        let ok = g.apply(0, Action::Buy(0)).is_ok();
        (
            legal,
            ok,
            g.players[0].health + g.players[0].armor,
            g.players[0].alive,
        )
    };
    // Hasty Excavation costs 3 Health.
    assert_eq!(excavation(3, 0), (false, false, 3, true));
    assert_eq!(excavation(1, 2), (false, false, 3, true));
    assert_eq!(excavation(4, 0), (true, true, 1, true));
    // Malchezaar's Refresh paid with Health.
    for (health, legal) in [(1, false), (2, true)] {
        let mut g = game(21_401);
        g.players[0].gold = 0;
        g.players[0].health = health;
        g.players[0].armor = 0;
        set_board(&mut g, 0, &["BG26_524"]);
        assert_eq!(
            g.legal_mask(0)[Action::Refresh.encode()],
            legal,
            "health {health}"
        );
        assert_eq!(
            g.apply(0, Action::Refresh).is_ok(),
            legal,
            "health {health}"
        );
        assert!(g.players[0].health >= 1);
    }
    // Wrath Weaver: "After you play a Demon, deal 1 damage to your hero" - this can kill.
    let mut g = game(21_402);
    g.players[0].health = 1;
    g.players[0].armor = 0;
    set_board(&mut g, 0, &["BGS_004"]);
    give(&mut g, 0, "BG35_155"); // a Demon
    play_last(&mut g, 0);
    assert!(g.players[0].health <= 0);
}

#[test]
fn with_a_soul_rewinder_a_health_price_may_go_below_zero() {
    // 10-27 (user): the Health is taken, then rewound, with no death check between: with a Soul
    // Rewinder the payment may take you below 0.
    let mut g = game(21_500);
    g.players[0].health = 1;
    g.players[0].armor = 0;
    g.players[0].gold = 0;
    set_board(&mut g, 0, &["BG26_174"]); // Soul Rewinder
    g.players[0].shop.clear();
    g.players[0].shop.push(taverngym::state::ShopSlot::new(
        9_999,
        Item::spell(cid("BG28_571")), // Hasty Excavation: 3 Health
    ));
    assert!(g.legal_mask(0)[Action::Buy(0).encode()]);
    g.apply(0, Action::Buy(0)).unwrap();
    assert_eq!(g.players[0].health, 1, "rewound");
    assert!(g.players[0].alive);
}
