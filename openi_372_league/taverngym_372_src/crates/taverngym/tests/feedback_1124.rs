//! Player reports of 11-24 (feedback_1124/diagnosis.md) and the user's rulings on them:
//! Double Time pairs, Dragonstorm and the Tavern-spell bonus, Golden Missions, type-tied 37.2
//! spells, Quest pairing with endless Rewards, what a Tavern spell is, Timewarped Rylak's type
//! and Tomb Turning without Wintergrasp Ghoul.

mod common;
use common::*;
use taverngym::content::{is_tavern_spell, is_tavern_spell_instance, make_golden};

const BANANA_APE: &str = "BG26_802";
const DOUBLE_TIME: &str = "BG34_HERO_002p";
const DRAGONSTORM: &str = "PREVIEW_068";
const CANNONEER: &str = "PREVIEW_001";
const ARTISAN: &str = "PREVIEW_037";
const PRESSURE: &str = "BG27_Quest_801";
const ENDLESS: [&str; 2] = ["BG24_Reward_311", "BG33_Reward_020"];
const BLOODFIN: &str = "PREVIEW_003";
const TW_RITUAL: &str = "BG34_Treasure_919";
const BANANA: &str = "BG28_897";
const RYLAK: &str = "PREVIEW_130";
const TOMB_TURNING: &str = "BG34_888";
const WINTERGRASP: &str = "BG34_694";

fn hand_ids(g: &Game) -> Vec<String> {
    g.players[0]
        .hand
        .iter()
        .map(|h| match &h.item {
            Item::Minion(m) => db().get(m.card).id.clone(),
            Item::Spell { card, .. } => db().get(*card).id.clone(),
            #[allow(unreachable_patterns)]
            _ => String::new(),
        })
        .collect()
}

// ---------------------------------------------------------------- #1 Double Time

#[test]
fn double_time_from_a_hero_power_choice_triples_an_existing_pair_on_a_full_board() {
    let mut g = game(11);
    g.cfg.triple_copies = 3;
    set_board(
        &mut g,
        0,
        &[
            "BG19_010",
            BANANA_APE,
            "BG35_814",
            "BGS_018",
            "BG35_604",
            BANANA_APE,
            "TB_BaconShop_HP_105t",
        ],
    );
    assert_eq!(g.players[0].board.len(), 7);
    g.players[0].pending.push(Pending::HeroPowerChoice {
        options: vec![cid(DOUBLE_TIME), cid("TB_BaconShop_HP_035")],
        slot: 0,
    });
    g.apply(0, Action::Choose(0)).unwrap();
    assert!(g.players[0].has_power(DOUBLE_TIME));
    let apes = g.players[0]
        .board
        .iter()
        .filter(|m| db().normal_of(m.card) == cid(BANANA_APE))
        .count();
    assert_eq!(apes, 0, "the pair left the board at once");
    assert!(
        g.players[0].hand.iter().any(|h| h
            .item
            .as_minion()
            .is_some_and(|m| m.golden && m.card == db().golden_of(cid(BANANA_APE)))),
        "a Golden Banana Ape in hand: {:?}",
        hand_ids(&g)
    );
}

#[test]
fn a_hero_power_choice_without_a_triple_rule_merges_nothing() {
    let mut g = game(12);
    g.cfg.triple_copies = 3;
    set_board(&mut g, 0, &[BANANA_APE, BANANA_APE]);
    g.players[0].pending.push(Pending::HeroPowerChoice {
        options: vec![cid("TB_BaconShop_HP_035")],
        slot: 0,
    });
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].board.len(), 2);
}

// ---------------------------------------------------------------- #2 Dragonstorm

#[test]
fn dragonstorm_adds_the_tavern_spell_bonus_at_the_end_of_turn() {
    let mut g = game(21);
    set_board(&mut g, 0, &["BG35_814"]);
    let (a0, h0) = (g.players[0].board[0].atk, g.players[0].board[0].max_hp);
    g.players[0].stats.spell_atk = 3;
    g.players[0].stats.spell_hp = 4;
    give(&mut g, 0, DRAGONSTORM);
    play_last(&mut g, 0);
    // The bonus is the one at the cast: a later bonus does not change it.
    g.players[0].stats.spell_atk = 100;
    end_turn_all(&mut g);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.max_hp), (a0 + 2 + 3, h0 + 2 + 4));
}

#[test]
fn dragonstorm_without_a_bonus_gives_plain_two_two() {
    let mut g = game(22);
    set_board(&mut g, 0, &["BG35_814"]);
    let (a0, h0) = (g.players[0].board[0].atk, g.players[0].board[0].max_hp);
    give(&mut g, 0, DRAGONSTORM);
    play_last(&mut g, 0);
    end_turn_all(&mut g);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.max_hp), (a0 + 2, h0 + 2));
}

#[test]
fn dragonstorm_bonus_packing_round_trips() {
    use taverngym::content::preview::{dragonstorm_pack, dragonstorm_unpack};
    for (a, h) in [(0, 0), (3, 4), (4022, 2012), (65535, 1)] {
        assert_eq!(dragonstorm_unpack(dragonstorm_pack(a, h)), (a, h));
    }
    assert_eq!(dragonstorm_unpack(0), (0, 0));
    assert_eq!(dragonstorm_unpack(dragonstorm_pack(-5, 70000)), (0, 65535));
}

// ---------------------------------------------------------------- #4 Golden Missions

#[test]
fn making_a_completed_mission_minion_golden_starts_its_mission_over() {
    let mut g = game(41);
    let mut m = minion(&mut g, 0, CANNONEER);
    m.counter = 1; // completed (max Gold +1 already given)
    make_golden(&mut m);
    assert!(m.golden);
    assert_eq!(m.counter, 0);
    m.atk = 8;
    g.players[0].board = vec![m];
    end_turn_all(&mut g);
    assert_eq!(
        g.players[0].max_gold_bonus, 2,
        "the Golden's Mission: max Gold +2"
    );
}

#[test]
fn making_a_mission_minion_golden_keeps_progress_under_way() {
    let mut g = game(42);
    let mut m = minion(&mut g, 0, ARTISAN);
    m.counter = 3; // 3 of 5 cards bought
    make_golden(&mut m);
    assert_eq!(m.counter, 3);
}

// ---------------------------------------------------------------- #5 type-tied 37.2 spells

#[test]
fn type_tied_37_2_spells_are_only_in_lobbies_with_their_type() {
    let tied = [
        ("PREVIEW_067", Races::ELEMENTAL),
        ("PREVIEW_068", Races::DRAGON),
        ("PREVIEW_069", Races::BEAST),
        ("PREVIEW_070", Races::ELEMENTAL),
        ("PREVIEW_071", Races::ELEMENTAL),
        ("PREVIEW_072", Races::ELEMENTAL),
        ("PREVIEW_073", Races::ELEMENTAL),
        ("PREVIEW_075", Races::UNDEAD),
    ];
    let (mut with, mut without) = (0, 0);
    for seed in 0..40 {
        let g = Game::new(seed, RulesConfig::default());
        for (id, r) in tied {
            let has = g.spell_universe.contains(&cid(id));
            assert_eq!(has, g.lobby_races.intersects(r), "seed {seed} {id}");
            if has {
                with += 1;
            } else {
                without += 1;
            }
        }
        // Not tied to a type: always there.
        assert!(g.spell_universe.contains(&cid("PREVIEW_074")));
    }
    assert!(with > 0 && without > 0);
}

// ---------------------------------------------------------------- #6 Quest pairing

#[test]
fn a_state_quest_is_never_offered_with_an_endless_reward() {
    let mut g = game(61);
    let (mut pressure, mut endless, mut pressure_ok) = (0, 0, 0);
    for _ in 0..600 {
        g.players[0].pending.clear();
        g.with_recruit(0, |c| c.offer_quests(0, 3));
        let Some(Pending::Quest { options, .. }) = g.players[0].pending.last().cloned() else {
            panic!("a Quest choice")
        };
        for (q, r) in options {
            let (q, r) = (db().get(q).id.as_str(), db().get(r).id.as_str());
            let is_endless = ENDLESS.contains(&r);
            endless += usize::from(is_endless);
            if q == PRESSURE {
                pressure += 1;
                assert!(!is_endless, "Pressure the Authorities offered with {r}");
                pressure_ok += 1;
            }
        }
    }
    assert!(pressure > 0 && endless > 0 && pressure_ok == pressure);
}

// ---------------------------------------------------------------- #7 Tavern spells

#[test]
fn only_shop_spells_are_tavern_spells() {
    assert!(is_tavern_spell(cid(BANANA)));
    assert!(is_tavern_spell(cid("BG28_810"))); // Tavern Coin
    assert!(is_tavern_spell(cid(DRAGONSTORM)));
    assert!(!is_tavern_spell(cid(TW_RITUAL))); // Timewarp
    assert!(!is_tavern_spell(cid("PREVIEW_102"))); // Timewarp Power of Clocksworth
    assert!(!is_tavern_spell(cid("BG31_880"))); // Alliance Flag (generated)
    assert!(!is_tavern_spell(cid("BG28_604"))); // Butchering (generated)
    assert!(!is_tavern_spell(cid("BG26_813t"))); // The Goldenizer
    assert!(!is_tavern_spell(cid("BGS_Treasures_025"))); // a Darkmoon Prize
    // Bloodbinder's special Blood Gems still count.
    assert!(is_tavern_spell_instance(cid("BG20_GEM"), 4));
    assert!(!is_tavern_spell_instance(cid("BG20_GEM"), 0));
}

#[test]
fn golden_bloodfin_scholar_does_not_cast_a_timewarp_spell() {
    let mut g = game(71);
    set_board(&mut g, 0, &[BLOODFIN]);
    g.players[0].board[0].card = db().golden_of(cid(BLOODFIN));
    g.players[0].board[0].golden = true;
    give(&mut g, 0, TW_RITUAL);
    let before = g.players[0].stats.spells_cast;
    end_turn_all(&mut g);
    assert_eq!(
        g.players[0].stats.spells_cast, before,
        "no Timewarped Ritual copy cast"
    );
    assert_eq!(
        hand_ids(&g),
        vec![TW_RITUAL.to_string()],
        "no Tier 7 Discovers"
    );
}

#[test]
fn golden_bloodfin_scholar_still_casts_a_shop_spell() {
    let mut g = game(72);
    set_board(&mut g, 0, &[BLOODFIN]);
    g.players[0].board[0].card = db().golden_of(cid(BLOODFIN));
    g.players[0].board[0].golden = true;
    give(&mut g, 0, BANANA);
    let before = g.players[0].stats.spells_cast;
    end_turn_all(&mut g);
    assert_eq!(g.players[0].stats.spells_cast, before + 2);
}

// ---------------------------------------------------------------- Timewarped Rylak

#[test]
fn timewarped_rylak_is_a_beast() {
    for id in [RYLAK, "PREVIEW_130_G"] {
        let d = db().get(cid(id));
        assert_eq!(d.races, Races::BEAST, "{id}");
        assert_eq!(d.tw_types, Races::BEAST, "{id}");
    }
}

// ---------------------------------------------------------------- Tomb Turning

#[test]
fn tomb_turning_never_discovers_wintergrasp_ghoul() {
    let seed = (0..200)
        .find(|&s| game(s).universe.contains(&cid(WINTERGRASP)))
        .expect("a lobby with Wintergrasp Ghoul");
    let mut g = game(seed);
    g.players[0].tier = 6;
    let mut undead = 0;
    for _ in 0..200 {
        g.players[0].pending.clear();
        g.players[0].hand.clear();
        give(&mut g, 0, TOMB_TURNING);
        play_last(&mut g, 0);
        let Some(Pending::Discover { options, .. }) = g.players[0].pending.last().cloned() else {
            panic!("a Discover")
        };
        for o in options {
            let m = o.as_minion().expect("a minion");
            assert_ne!(db().normal_of(m.card), cid(WINTERGRASP));
            assert!(db().get(m.card).races.intersects(Races::UNDEAD));
            undead += 1;
        }
    }
    assert!(undead > 0);
}

// ---------------------------------------------------------------- Unlocks on Turn N

/// Player 0 loses a minion (plain form `BG36_345`) in each of the next `n` rounds.
fn rounds_with_a_death(g: &mut Game, n: usize) {
    for _ in 0..n {
        set_board(g, 0, &["BG36_345_G"]);
        let mut big = minion(g, 0, "BG36_098");
        big.set_stats(50, 50);
        for p in 1..8 {
            g.players[p].board = vec![big.clone()];
        }
        end_turn_all(g);
    }
    g.players[0].pending.clear();
}

#[test]
fn reclaimed_souls_bought_in_a_minor_timewarp_on_turn_six_is_usable_at_once() {
    let mut g = game(3731);
    rounds_with_a_death(&mut g, 5);
    assert_eq!(g.turn, 6);
    let item = Item::Spell {
        card: cid("BG34_HeroPowerSpell_017"),
        data: 0,
    };
    g.players[0].pending.push(Pending::Timewarp {
        options: vec![(item, 1)],
        chronum: 1,
        major: false,
    });
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].powers[1].card, cid("BG23_HERO_306p"));
    assert!(
        g.can_hero_power(0, 1),
        "Turn 3 has passed and a minion died last combat"
    );
    g.players[0].hand.clear();
    g.apply(0, Action::HeroPower(1)).unwrap();
    assert!(matches!(
        g.players[0].pending.last(),
        Some(Pending::Discover { .. })
    ));
}

#[test]
fn unlock_turns_count_the_game_turn() {
    use taverngym::content::hero_power_unlock_turn;
    for (id, n) in [
        ("BG22_HERO_002p", 7),
        ("BG22_HERO_003p", 7),
        ("BG23_HERO_306p", 3),
        ("BG31_HERO_006p", 3),
        ("BG35_Anomaly_002t", 5),
        ("TB_BaconShop_HP_022", 3),
        ("TB_BaconShop_HP_039t", 3),
    ] {
        assert_eq!(hero_power_unlock_turn(cid(id)), n, "{id}");
    }
}

// ---------------------------------------------------------------- Amalgamation

#[test]
fn amalgamation_is_never_offered_on_kangors_apprentice() {
    use taverngym::content::gift_fits;
    let mut g = game(81);
    let amalgamation = cid("BG36_MidGameEffect_000t22");
    let (apprentice, queen) = (db().get(cid("BGS_012")), db().get(cid("BG22_402")));
    g.with_recruit(0, |c| {
        assert!(!gift_fits(c, 0, amalgamation, apprentice, 1));
        // Other typeless minions still can be Amalgams (official: typeless only).
        assert!(gift_fits(c, 0, amalgamation, queen, 1));
    });
}

// ---------------------------------------------------------------- Eternus

/// A game with Eternus on seat 0 (the 37.2 rules), past hero selection: turn 1 starts with the
/// Major Timewarp visit.
fn eternus_game(seed: u64) -> Game {
    let mut g = Game::new(seed, RulesConfig::patch_37_2());
    if let Some(Pending::HeroSelect { options }) = g.players[0].pending.last_mut() {
        options[0] = cid("PREVIEW_301");
    }
    for p in 0..8 {
        g.apply(p, Action::Choose(0)).unwrap();
    }
    g
}

#[test]
fn eternus_cards_bought_in_the_timewarp_stay_locked_on_turn_two_for_players_and_bots() {
    let mut checked = 0;
    for seed in 0..12 {
        let mut g = eternus_game(seed);
        assert_eq!(db().get(g.players[0].hero.unwrap()).id, "PREVIEW_301");
        // Turn 1: buy the first card of the visit (Choose(0)), then the turn ends (skipped).
        end_turn_all(&mut g);
        if g.turn != 2 || g.players[0].hand.is_empty() {
            continue;
        }
        assert!(g.players[0].hand.iter().all(|h| h.held && h.locked > 0));
        assert!(g.players[0].board.is_empty());
        // A player: no locked card can be played.
        for hand in 0..g.players[0].hand.len() {
            assert!(g.clone().apply(0, Action::Play { hand, pos: 0 }).is_err());
        }
        // The scripted bot: it never plays one either.
        let held: Vec<u32> = g.players[0].hand.iter().map(|h| h.hid).collect();
        taverngym::bot::play_turn(&mut g, 0);
        for hid in held {
            assert!(g.players[0].hand.iter().any(|h| h.hid == hid && h.held));
        }
        checked += 1;
    }
    assert!(checked > 0);
}

// ---------------------------------------------------------------- Timewarped Graverobber

#[test]
fn timewarped_graverobber_has_no_type() {
    for id in ["PREVIEW_116", "PREVIEW_116_G"] {
        let d = db().get(cid(id));
        assert_eq!(d.races, Races::NONE, "{id}");
        assert_eq!(d.tw_types, Races::NONE, "{id}");
    }
}

// ---------------------------------------------------------------- Timewarped Efficient Engineer

#[test]
fn timewarped_efficient_engineer_is_a_dragon() {
    for id in ["PREVIEW_211", "PREVIEW_211_G"] {
        let d = db().get(cid(id));
        assert_eq!(d.races, Races::DRAGON, "{id}");
        assert_eq!(d.tw_types, Races::DRAGON, "{id}");
    }
}

// ---------------------------------------------------------------- Compasses

#[test]
fn a_compass_offer_names_its_type_and_taking_it_keeps_that_type() {
    use taverngym::debug::view;
    for (seed, compass) in [
        (91, "BG30_MagicItem_426t"),
        (92, "BG32_MagicItem_901"),
        (93, "BG30_MagicItem_426"),
    ] {
        let mut g = game(seed);
        g.lobby_races = g.lobby_races.union(Races::MURLOC);
        let murloc = db()
            .iter()
            .find(|d| d.races == Races::MURLOC && d.pools.minion && d.tier == 1)
            .unwrap()
            .id
            .clone();
        set_board(&mut g, 0, &[&murloc, &murloc]); // two Murlocs
        g.players[0].gold = 20;
        g.players[0].pending.clear();
        g.offer_trinkets(0, taverngym::cards::CardKind::TrinketGreater);
        let Some(Pending::Trinket { options, .. }) = g.players[0].pending.last_mut() else {
            panic!("a trinket offer")
        };
        options[0] = cid(compass);
        let offer = options.clone();
        // Lock the types of this offer as the engine does for its own offers.
        g.with_recruit(0, |c| {
            taverngym::content::lock_offered_compass_types(c, 0, &offer)
        });
        let v = view(&g, 0);
        let text = v["me"]["pending"]["options"][0]["text_zh"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(text.contains("鱼人"), "{compass}: {text}");
        // The warband changes before the pick: the type stays the one offered.
        set_board(&mut g, 0, &["BG36_345"]);
        g.apply(0, Action::Choose(0)).unwrap();
        assert!(g.players[0].has_trinket(compass));
        let v = view(&g, 0);
        let t = v["me"]["trinkets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == compass)
            .unwrap();
        assert!(
            t["text_zh"].as_str().unwrap().contains("鱼人"),
            "{compass}: {t}"
        );
    }
}

#[test]
fn a_natural_trinket_offer_with_a_compass_names_its_type() {
    use taverngym::debug::view;
    let compasses = [
        "BG30_MagicItem_426",
        "BG30_MagicItem_426t",
        "BG32_MagicItem_901",
    ];
    let mut seen = 0;
    for seed in 0..400 {
        let mut g = game(seed);
        g.players[0].gold = 20;
        g.players[0].pending.clear();
        for kind in [
            taverngym::cards::CardKind::TrinketLesser,
            taverngym::cards::CardKind::TrinketGreater,
        ] {
            g.players[0].pending.clear();
            g.offer_trinkets(0, kind);
            let Some(Pending::Trinket { options, .. }) = g.players[0].pending.last() else {
                continue;
            };
            let Some(i) = options
                .iter()
                .position(|t| compasses.contains(&db().get(*t).id.as_str()))
            else {
                continue;
            };
            let v = view(&g, 0);
            let text = v["me"]["pending"]["options"][i]["text_zh"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(!text.contains("92") && !text.contains("数量最多"), "{text}");
            seen += 1;
        }
    }
    assert!(seen > 0);
}

// ---------------------------------------------------------------- Reports 11-25

/// Report 20261125001517c08714: a minion Discovered with a Dark Gift by Timewarped Telescope (or
/// Timewarped Sr. Scout) carried Harpy's Talons without its Divine Shield and Windfury.
#[test]
fn harpys_talons_from_a_timewarped_telescope_gives_divine_shield_and_windfury() {
    let talons = cid("BG36_MidGameEffect_000t13");
    for source in ["PREVIEW_134", "PREVIEW_133"] {
        let mut g = game(1125);
        g.turn = 7; // a turn with Dark Gifts in their window
        g.players[0].tier = 4;
        set_board(&mut g, 0, &["BG36_345"]);
        if source == "PREVIEW_134" {
            give(&mut g, 0, source);
            play_last(&mut g, 0);
        } else {
            let scout = minion(&mut g, 0, source);
            g.players[0].board.push(scout);
            g.apply(0, Action::Sell(1)).unwrap();
        }
        let Some(Pending::Discover { options, .. }) = g.players[0].pending.last_mut() else {
            panic!("{source}: a Discover, got {:?}", g.players[0].pending)
        };
        let Some(Item::Minion(m)) = options.get_mut(0) else {
            panic!("{source}: a minion option")
        };
        m.attached = vec![talons];
        m.attachment_data.clear();
        m.kw = Kw::NONE;
        g.apply(0, Action::Choose(0)).unwrap();
        let picked = g.players[0]
            .hand
            .iter()
            .filter_map(|h| h.item.as_minion())
            .find(|m| m.attached.contains(&talons))
            .expect("the pick in hand");
        assert!(picked.has(Kw::DIVINE_SHIELD), "{source}");
        assert!(picked.has(Kw::WINDFURY), "{source}");
    }
}

/// Report 2026112506052877ac1a: Stalwart Kodo ("After you summon a different minion in
/// combat...") buffed a summoned copy of a Stalwart Kodo.
#[test]
fn stalwart_kodo_does_not_buff_another_stalwart_kodo() {
    for kodo in ["BG34_322", "BG34_322_G"] {
        let mut g = game(1126);
        set_board(&mut g, 0, &[kodo]);
        let (a, h) = (g.players[0].board[0].atk, g.players[0].board[0].max_hp);
        let other = minion(&mut g, 0, "BG34_322");
        let plain = minion(&mut g, 0, "BG36_345");
        let (oa, oh) = (other.atk, other.max_hp);
        let (pa, ph) = (plain.atk, plain.max_hp);
        let mut c = combat_ctx(&mut g);
        let o = c.summon(0, 1, other).unwrap();
        let p = c.summon(0, 2, plain).unwrap();
        // 37.0.2: double (golden: quadruple) this minion's maximum stats.
        let k = if kodo.ends_with("_G") { 4 } else { 2 };
        let om = c.minion(o).unwrap();
        assert_eq!(
            (om.atk, om.max_hp),
            (oa, oh),
            "{kodo}: the other Kodo gets nothing"
        );
        let pm = c.minion(p).unwrap();
        // The plain minion: this Kodo's buff, and the other (normal, double) Kodo's.
        assert_eq!(
            (pm.atk, pm.max_hp),
            (pa + k * a + 2 * oa, ph + k * h + 2 * oh),
            "{kodo}"
        );
    }
}

// ---------------------------------------------------------------- Timewarped Prophet of the Boar

#[test]
fn timewarped_prophet_of_the_boar_has_no_type() {
    for id in ["PREVIEW_125", "PREVIEW_125_G"] {
        let d = db().get(cid(id));
        assert_eq!(d.races, Races::NONE, "{id}");
        assert_eq!(d.tw_types, Races::QUILBOAR, "{id}");
    }
}

#[test]
fn timewarped_prophet_of_the_boar_is_only_offered_with_quilboar() {
    // User 11-25: the card has no type, but it is a Quilboar card of the Timewarp: only in
    // lobbies with Quilboar (and to players in Quilboar), as before.
    let prophet = cid("PREVIEW_125");
    assert_eq!(db().get(prophet).races, Races::NONE);
    assert_eq!(db().get(prophet).tw_types, Races::QUILBOAR);
    let (mut with, mut without) = (0, 0);
    for seed in 0..400 {
        let mut g = game(seed);
        g.turn = 6;
        let quilboar = g.lobby_races.intersects(Races::QUILBOAR);
        let boar = db()
            .iter()
            .find(|d| d.races == Races::QUILBOAR && d.pools.minion && d.tier == 1)
            .unwrap()
            .id
            .clone();
        set_board(&mut g, 0, &[&boar, &boar, &boar]);
        g.players[0].pending.clear();
        g.with_recruit(0, |c| taverngym::content::timewarp::open(c, 0, false));
        let Some(Pending::Timewarp { options, .. }) = g.players[0].pending.last() else {
            continue;
        };
        let offered = options.iter().any(|(it, _)| it.card() == prophet);
        if !quilboar {
            assert!(
                !offered,
                "seed {seed}: offered without Quilboar in the lobby"
            );
            without += 1;
        } else if offered {
            with += 1;
        }
    }
    assert!(without > 0 && with > 0, "with {with} without {without}");
}

// ---------------------------------------------------------------- Murcules

#[test]
fn murcules_is_not_in_the_37_2_pool() {
    // User 11-25: "注意被移除的随从不会又回来". 37.0.3 put Murcules back; 37.2 does not have it.
    let murcules = cid("BG27_023");
    assert!(!db().get(murcules).pools.minion);
    assert!(!db().get(db().golden_of(murcules)).pools.minion);
    for seed in 0..30 {
        let g = Game::new(seed, RulesConfig::patch_37_2());
        assert!(!g.universe.contains(&murcules), "seed {seed}");
    }
    // Its 37.0.3 script and stats stay, for any other way it is generated.
    assert!(taverngym::script::script(murcules).is_some());
    assert_eq!((db().get(murcules).atk, db().get(murcules).hp), (5, 3));
}

// ---------------------------------------------------------------- Not generated spells

#[test]
fn robust_evolution_and_perfect_vision_are_never_generated_but_are_sold() {
    // User 11-25: random Tavern spells never give Robust Evolution (BG30_804) nor Perfect
    // Vision (BG28_838); the Tavern still sells them.
    let banned = [cid("BG30_804"), cid("BG28_838")];
    let mut g = game(1150);
    g.players[0].tier = 6;
    assert!(banned.iter().all(|b| g.spell_universe.contains(b)));
    let mut generated = 0;
    for _ in 0..1500 {
        let s = g.with_recruit(0, |c| c.random_spell(|d| d.tier <= 6));
        let s = s.expect("a random spell");
        assert!(!banned.contains(&s), "random_spell gave {}", db().get(s).id);
        generated += 1;
    }
    for _ in 0..300 {
        g.players[0].pending.clear();
        g.with_recruit(0, |c| {
            c.discover_spell(0, cid("BG28_168"), 3, |d| d.tier <= 6)
        });
        let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
            panic!("a Discover")
        };
        for o in options {
            assert!(
                !banned.contains(&o.card()),
                "Discover offered {}",
                db().get(o.card()).id
            );
            generated += 1;
        }
    }
    assert!(generated >= 1000);
    // Tavern rolls still draw them.
    let mut sold = [false, false];
    for _ in 0..3000 {
        if let Some(s) = g.with_recruit(0, |c| c.draw_pool_spell(|d| d.tier <= 6)) {
            for (i, b) in banned.iter().enumerate() {
                sold[i] |= s == *b;
            }
        }
        if sold == [true, true] {
            break;
        }
    }
    assert_eq!(sold, [true, true], "both still in Tavern rolls");
}

// ---------------------------------------------------------------- Timewarped Phalanx

/// User 11-25: Timewarped Phalanx is an Amalgam: its Deathrattle triggered while it lives
/// (Monstrous Macaw) can give itself the +2/+2 of a type.
#[test]
fn timewarped_phalanx_deathrattle_triggered_alive_can_buff_itself() {
    let mut buffed_self = 0;
    for seed in 0..20 {
        let mut g = game(seed);
        // Alone on the board: the only minion of any type is the Phalanx itself.
        set_board(&mut g, 0, &["PREVIEW_228"]);
        let (a, h) = (g.players[0].board[0].atk, g.players[0].board[0].max_hp);
        let e = g.players[0].board[0].eid;
        let mut c = combat_ctx(&mut g);
        c.trigger_deathrattles(0, e);
        let m = c.minion(e).unwrap();
        if (m.atk, m.max_hp) == (a + 2, h + 2) {
            buffed_self += 1;
        }
    }
    assert_eq!(
        buffed_self, 20,
        "the Phalanx is a friendly minion of a type"
    );
}

// ---------------------------------------------------------------- Chosen Deity

/// User 11-25: the room's host can choose the Deity (`RulesConfig::deity`).
#[test]
fn the_host_can_choose_the_deity() {
    for id in ["BGFYM_000", "BGFYM_011", "PREVIEW_077"] {
        for seed in 0..10 {
            let cfg = RulesConfig::from_json(
                &serde_json::json!({"preset": "37.2", "deity": id, "aberration_forced": true})
                    .to_string(),
            )
            .unwrap();
            let g = Game::new(seed, cfg);
            assert!(g.lobby_races.intersects(Races::ABERRATION));
            assert_eq!(g.deity, Some(cid(id)), "seed {seed}");
            // Saved and loaded: the choice stays.
            let s = serde_json::to_string(&g).unwrap();
            let back: Game = serde_json::from_str(&s).unwrap();
            assert_eq!(back.cfg.deity.as_deref(), Some(id));
            assert_eq!(back.deity, Some(cid(id)));
        }
    }
    // Only the three Deities.
    assert!(RulesConfig::from_json(r#"{"deity": "BG36_345"}"#).is_err());
    // Unset: random, and the default config does not write the field (old saves read None).
    let def = serde_json::to_value(RulesConfig::default()).unwrap();
    assert!(def.get("deity").is_none());
    let old: RulesConfig = serde_json::from_value(def).unwrap();
    assert_eq!(old.deity, None);
    let drawn: std::collections::HashSet<_> = (0..40)
        .map(|s| {
            let cfg = RulesConfig {
                aberration_forced: true,
                ..RulesConfig::default()
            };
            Game::new(s, cfg).deity
        })
        .collect();
    assert!(drawn.len() > 1, "random when unset");
}

// ---------------------------------------------------------------- Spirit of Air

/// User 11-25: Spirit of Air's Deathrattle triggered while it lives (Monstrous Macaw) may pick
/// itself.
#[test]
fn spirit_of_air_deathrattle_triggered_alive_can_pick_itself() {
    let mut g = game(1170);
    set_board(&mut g, 0, &["TB_BaconShop_HERO_76_Buddy"]);
    let e = g.players[0].board[0].eid;
    let mut c = combat_ctx(&mut g);
    c.trigger_deathrattles(0, e);
    let m = c.minion(e).unwrap();
    assert!(m.has(Kw::WINDFURY) && m.has(Kw::DIVINE_SHIELD) && m.has(Kw::TAUNT));
}

// ---------------------------------------------------------------- Ambitious Recruit

/// User 11-25: Ambitious Recruit's Battlecry ("Give a minion in your hand +6/+6") lets the
/// player choose the hand minion; with none in hand it does nothing and the card is played.
#[test]
fn ambitious_recruit_lets_the_player_choose_the_hand_minion() {
    let mut g = game(1180);
    g.players[0].hand.clear();
    let a = give(&mut g, 0, "BG36_345");
    let b = give(&mut g, 0, "BG19_010");
    give(&mut g, 0, "BG28_897"); // a spell: not a target
    give(&mut g, 0, "PREVIEW_002");
    let before: Vec<(u32, i32, i32)> = g.players[0]
        .hand
        .iter()
        .filter(|h| h.item.card() != cid("PREVIEW_002"))
        .filter_map(|h| h.item.as_minion().map(|m| (h.hid, m.atk, m.hp)))
        .collect();
    play_last(&mut g, 0);
    let Some(Pending::Target { options, .. }) = g.players[0].pending.last().cloned() else {
        panic!("a target choice, got {:?}", g.players[0].pending)
    };
    let mut opts = options.clone();
    opts.sort_unstable();
    let mut want = vec![a, b];
    want.sort_unstable();
    assert_eq!(opts, want, "only the minions in hand");
    // Choose the second one: it gets +6/+6, the first nothing.
    let i = options.iter().position(|x| *x == b).unwrap();
    g.apply(0, Action::Choose(i)).unwrap();
    for (hid, atk, hp) in before {
        let m = g.players[0]
            .hand
            .iter()
            .find(|h| h.hid == hid)
            .and_then(|h| h.item.as_minion())
            .unwrap();
        let k = if hid == b { 6 } else { 0 };
        assert_eq!((m.atk, m.hp), (atk + k, hp + k));
    }
    // No minion in hand: played, nothing asked.
    let mut g = game(1181);
    g.players[0].hand.clear();
    give(&mut g, 0, "PREVIEW_002");
    play_last(&mut g, 0);
    assert!(g.players[0].pending.is_empty());
    assert_eq!(g.players[0].board.len(), 1);
}

/// Ambitious Recruit's number: +6/+6 for each Tavern spell cast this turn on top of the base,
/// reset at the next turn; the hand text shows the number the Battlecry gives (golden x2).
#[test]
fn ambitious_recruit_text_and_buff_follow_this_turns_tavern_spells() {
    use taverngym::debug::view;
    for golden in [false, true] {
        let mut g = game(1182);
        g.players[0].gold = 50;
        g.players[0].hand.clear();
        set_board(&mut g, 0, &[]);
        let target = give(&mut g, 0, "BG36_345");
        let k = if golden { 2 } else { 1 };
        let text = |g: &Game| -> String {
            let v = view(g, 0);
            v["me"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .find(|h| {
                    h["id"]
                        .as_str()
                        .is_some_and(|id| id.starts_with("PREVIEW_002"))
                })
                .unwrap()["text"]
                .as_str()
                .unwrap()
                .to_string()
        };
        let recruit = if golden {
            "PREVIEW_002_G"
        } else {
            "PREVIEW_002"
        };
        g.with_recruit(0, |c| {
            let m = c.new_minion(0, cid(recruit));
            c.add_to_hand(0, Item::Minion(m));
        });
        for n in 0..3 {
            let want = 6 * k * (1 + n);
            assert!(
                text(&g).contains(&format!("+{want}/+{want}")),
                "{golden} {n}: {}",
                text(&g)
            );
            give(&mut g, 0, "BG28_810"); // Tavern Coin
            play_last(&mut g, 0);
        }
        // 3 spells this turn: the Battlecry gives what the text says.
        let want = 6 * k * 4;
        assert!(text(&g).contains(&format!("+{want}/+{want}")));
        let before = {
            let m = g.players[0].hand.iter().find(|x| x.hid == target).unwrap();
            let m = m.item.as_minion().unwrap();
            (m.atk, m.hp)
        };
        let i = g.players[0]
            .hand
            .iter()
            .position(|x| x.item.card() == cid(recruit))
            .unwrap();
        g.apply(0, Action::Play { hand: i, pos: 0 }).unwrap();
        let Some(Pending::Target { options, .. }) = g.players[0].pending.last().cloned() else {
            panic!("a target choice")
        };
        let j = options.iter().position(|x| *x == target).unwrap();
        g.apply(0, Action::Choose(j)).unwrap();
        let m = g.players[0].hand.iter().find(|x| x.hid == target).unwrap();
        let m = m.item.as_minion().unwrap();
        assert_eq!(
            (m.atk, m.hp),
            (before.0 + want, before.1 + want),
            "{golden}"
        );
        // The next turn starts over.
        let mut g2 = game(1183);
        g2.players[0].hand.clear();
        g2.with_recruit(0, |c| {
            let m = c.new_minion(0, cid(recruit));
            c.add_to_hand(0, Item::Minion(m));
        });
        give(&mut g2, 0, "BG28_810");
        play_last(&mut g2, 0);
        end_turn_all(&mut g2);
        let base = 6 * k;
        assert!(
            text(&g2).contains(&format!("+{base}/+{base}")),
            "{}",
            text(&g2)
        );
    }
}

// ---------------------------------------------------------------- Timewarped Ball of Minions

/// User 11-25: Timewarped Ball of Minions is an Amalgam (all types); like the other all-type
/// Timewarp cards it has no Timewarp type tag (any player can be offered it).
#[test]
fn timewarped_ball_of_minions_is_an_amalgam() {
    for id in ["PREVIEW_202", "PREVIEW_202_G"] {
        let d = db().get(cid(id));
        assert_eq!(d.races, Races::ALL, "{id}");
        assert_eq!(d.tw_types, Races::NONE, "{id}");
    }
    // On the board it counts for every type (one-of-each-type effects, "a Beast" checks).
    let mut g = game(1190);
    set_board(&mut g, 0, &["PREVIEW_202"]);
    let m = &g.players[0].board[0];
    assert!(m.is(Races::BEAST) && m.is(Races::MURLOC) && m.is(Races::UNDEAD));
}

// ---------------------------------------------------------------- Ossifier

/// Report 20261125152834bdb1a6: a spell cast on a Golden Ossifier summoned one Golden Skeleton;
/// it summons two (plain) 1/1 Skeletons (user 11-25), the normal one one.
#[test]
fn golden_ossifier_summons_two_plain_skeletons() {
    for (ossifier, n) in [("PREVIEW_039", 1), ("PREVIEW_039_G", 2)] {
        let mut g = game(1220);
        set_board(&mut g, 0, &[ossifier]);
        give(&mut g, 0, "BG28_897"); // Banana on it
        cast_on(&mut g, 0, 0);
        let skeletons: Vec<_> = g.players[0]
            .board
            .iter()
            .filter(|m| db().normal_of(m.card) == cid("BG_ICC_026t"))
            .collect();
        assert_eq!(skeletons.len(), n, "{ossifier}");
        assert!(
            skeletons
                .iter()
                .all(|m| !m.golden && (m.atk, m.hp) == (1, 1)),
            "{ossifier}"
        );
    }
    assert!(
        db().get(cid("PREVIEW_039_G"))
            .text
            .contains("two 1/1 Skeletons")
    );
}

// ---------------------------------------------------------------- 11-25 rulings

#[test]
fn unmasked_identity_is_never_generated() {
    // User 11-25: "随机法术不能出现发现技能": random Tavern spells (Discover, get / cast a
    // random spell) never give Unmasked Identity (EBG_Spell_037); the Tavern still sells it.
    let banned = cid("EBG_Spell_037");
    let mut g = game(1150);
    g.players[0].tier = 6;
    for _ in 0..1500 {
        let s = g.with_recruit(0, |c| c.random_spell(|d| d.tier <= 6));
        let s = s.expect("a random spell");
        assert_ne!(s, banned, "random_spell gave Unmasked Identity");
    }
    for _ in 0..300 {
        g.players[0].pending.clear();
        g.with_recruit(0, |c| c.discover_spell(0, cid("BG28_168"), 3, |d| d.tier <= 6));
        let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
            panic!("a Discover")
        };
        assert!(options.iter().all(|o| o.card() != banned), "Discover offered it");
    }
    if g.spell_universe.contains(&banned) {
        let sold = (0..3000).any(|_| {
            g.with_recruit(0, |c| c.draw_pool_spell(|d| d.tier <= 6)) == Some(banned)
        });
        assert!(sold, "still in Tavern rolls");
    }
}

#[test]
fn echoing_roar_keeps_the_spell_power_it_was_cast_with() {
    // User 11-25: "回响咆哮吃法强 吃打出的时候的法强": the end of turn +3/+3 adds the Tavern
    // spell bonus as it was when Echoing Roar was cast; later changes don't move it.
    let mut g = game(61025);
    set_board(&mut g, 0, &["BG_CFM_315"]);
    let eid = g.players[0].board[0].eid;
    let (a0, h0) = (g.players[0].board[0].atk, g.players[0].board[0].max_hp);
    g.players[0].stats.spell_atk = 2;
    g.players[0].stats.spell_hp = 1;
    g.with_recruit(0, |c| c.cast_spell(0, cid("BG28_814"), 0, eid, 0));
    let eot = |g: &mut Game| {
        g.with_recruit(0, |c| c.run_board_hook(0, |s| s.end_of_turn, 1, "end of turn"))
    };
    eot(&mut g);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.max_hp), (a0 + 5, h0 + 4), "+3/+3 plus +2/+1 at cast");
    g.players[0].stats.spell_atk = 10;
    g.players[0].stats.spell_hp = 10;
    eot(&mut g);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.max_hp), (a0 + 10, h0 + 8), "snapshot, not live");
}
