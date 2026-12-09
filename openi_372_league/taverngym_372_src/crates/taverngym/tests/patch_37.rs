#![allow(dead_code)]
//! 37.0.0 - 37.0.3 effect changes (numbers from the official patch notes). Each test
//! names the patch and the new value; the card data side is in `patch_37_data.rs`.

mod common;
use common::*;
use taverngym::cards::CardKind;
use taverngym::event::Event;
use taverngym::script::{Me, script};

fn buy_trinket(g: &mut Game, p: PlayerId, id: &str) {
    g.players[p].gold = g.players[p].gold.max(db().get(cid(id)).cost);
    g.players[p].pending.push(Pending::Trinket {
        options: vec![cid(id)],
        free: false,
        replace: None,
    });
    g.apply(p, Action::Choose(0)).unwrap();
    assert!(g.players[p].has_trinket(id));
}

fn put_shop(g: &mut Game, p: PlayerId, id: &str) -> usize {
    let m = minion(g, p, id);
    let sid = m.eid;
    g.players[p]
        .shop
        .push(taverngym::state::ShopSlot::new(sid, Item::Minion(m)));
    g.players[p].shop.len() - 1
}

fn shop_stats(g: &Game, i: usize) -> (i32, i32) {
    let m = g.players[0].shop[i].item.as_minion().unwrap();
    (m.atk, m.hp)
}

fn emit(g: &mut Game, e: Event) {
    g.with_recruit(0, |c| c.emit(e));
}

fn spell_cast(target: u32, tavern: bool) -> Event {
    Event::SpellCast {
        side: 0,
        card: cid("BG28_888"),
        target,
        tavern,
        data: 0,
        opt: 0,
    }
}

fn hand_cards(g: &Game) -> Vec<String> {
    g.players[0]
        .hand
        .iter()
        .map(|h| db().get(h.item.card()).id.clone())
        .collect()
}

fn me_of(card: &str, eid: u32) -> Me {
    Me {
        side: 0,
        eid,
        card: cid(card),
        golden: false,
        opt: 0,
        pos: 0,
        data: 0,
    }
}

fn hand_minion_stats(g: &Game, i: usize) -> (i32, i32) {
    let m = g.players[0].hand[i].item.as_minion().unwrap();
    (m.atk, m.hp)
}

// ------------------------------------------------------------------------- 37.0.2 minions

#[test]
fn dark_paradox_tier2_gains_2_health_per_card() {
    let mut g = game(37001);
    set_board(&mut g, 0, &["BG36_360t3"]); // 6/2
    give(&mut g, 0, "BG36_345");
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (6, 4), "+2 Health (was +3 Attack)");
}

#[test]
fn dark_paradox_tier3_has_4_4_per_battlecry() {
    let mut g = game(37002);
    g.players[0].stats.battlecries_triggered = 2;
    let mut m = minion(&mut g, 0, "BG36_360t6"); // 4/4
    taverngym::engine::apply_bonuses(&g.cfg, &g.players[0], &mut m);
    assert_eq!(
        (m.atk, m.hp),
        (4 + 8, 4 + 8),
        "+4/+4 per Battlecry (was +3/+3)"
    );
}

#[test]
fn sacrificial_wrathguard_gives_the_tavern_2_1() {
    let mut g = game(37003);
    set_board(&mut g, 0, &["BG36_362"]);
    let e = g.players[0].board[0].eid;
    g.with_recruit(0, |c| {
        c.destroy(e);
        c.resolve_deaths();
    });
    let s = &g.players[0].stats;
    assert_eq!((s.tavern_atk, s.tavern_hp), (2, 1), "+2/+1 (was +2/+2)");
}

#[test]
fn eredar_escapist_after_5_damage() {
    let mut g = game(37004);
    set_board(&mut g, 0, &["BG36_733"]);
    let hit = |n| Event::HeroDamaged {
        side: 0,
        amount: n,
        in_combat: false,
    };
    emit(&mut g, hit(4));
    assert!(
        !hand_cards(&g).contains(&"BG28_607".to_string()),
        "4 is not enough"
    );
    emit(&mut g, hit(1));
    assert_eq!(
        hand_cards(&g),
        vec!["BG28_607".to_string()],
        "5 damage (was 4)"
    );
}

#[test]
fn ashen_corruptor_gives_the_tavern_1_2() {
    let mut g = game(37005);
    set_board(&mut g, 0, &["BG32_873"]);
    g.players[0].shop.clear();
    let i = put_shop(&mut g, 0, "BG36_345");
    let before = shop_stats(&g, i);
    emit(
        &mut g,
        Event::HeroDamaged {
            side: 0,
            amount: 1,
            in_combat: false,
        },
    );
    assert_eq!(
        shop_stats(&g, i),
        (before.0 + 1, before.1 + 2),
        "+1/+2 (was +2/+2)"
    );
}

#[test]
fn crimson_vindicator_has_windfury() {
    let mut g = game(37006);
    for id in ["BG36_241", "BG36_241_G"] {
        let m = minion(&mut g, 0, id);
        assert!(
            m.kw.has(Kw::WINDFURY) && m.kw.has(Kw::DIVINE_SHIELD),
            "{id}"
        );
    }
}

#[test]
fn living_azerite_gives_tavern_elementals_3_3() {
    let mut g = game(37007);
    set_board(&mut g, 0, &["BG28_707"]);
    emit(&mut g, spell_cast(0, true));
    let s = &g.players[0].stats;
    assert_eq!(
        (s.tavern_elemental_atk, s.tavern_elemental_hp),
        (3, 3),
        "+3/+3 (was +4/+3)"
    );
}

#[test]
fn ultraviolet_ascendant_gives_4_4() {
    let mut g = game(37008);
    set_board(&mut g, 0, &["BG31_810", "BGS_115t"]); // + a 3/3 Elemental
    let mut c = combat_ctx(&mut g);
    let e = c.boards[0][0].eid;
    let soc = script(cid("BG31_810")).unwrap().start_of_combat.unwrap();
    soc(&mut c, me_of("BG31_810", e));
    assert_eq!(
        (c.boards[0][1].atk, c.boards[0][1].hp),
        (7, 7),
        "+4/+4 (was +3/+3)"
    );
}

#[test]
fn unbound_tempest_after_3_elementals() {
    let mut g = game(37009);
    set_board(&mut g, 0, &["BG36_352"]); // 3/9
    g.players[0].shop.clear();
    put_shop(&mut g, 0, "BG35_602"); // 3/8 (37.2), the highest-Health minion in the Tavern
    for n in 1..=3 {
        give(&mut g, 0, "BGS_115t");
        play_last(&mut g, 0);
        let want = if n < 3 { (3, 9) } else { (6, 17) };
        assert_eq!(stats(&g, 0)[0], want, "after {n} Elementals (3, was 4)");
    }
}

#[test]
fn spark_snapper_magnetizes_a_2_2() {
    let mut g = game(37010);
    set_board(&mut g, 0, &["BG36_851"]);
    give(&mut g, 0, "BG_BOT_312t"); // Microbot 1/1 Mech
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[1], (3, 3), "2/2 Satellite (was 2/3)");
}

#[test]
fn glambot_magnetizes_a_5_5() {
    let mut g = game(37011);
    set_board(&mut g, 0, &["BG36_853", "BG_BOT_312t"]);
    let target = g.players[0].board[1].eid;
    emit(&mut g, spell_cast(target, true));
    assert_eq!(stats(&g, 0)[1], (6, 6), "5/5 Satellite (was 4/4)");
}

#[test]
fn shamanic_tidecaller_gives_murlocs_3_4() {
    let mut g = game(37012);
    set_board(&mut g, 0, &["BG36_704", "EX1_506a"]);
    let target = g.players[0].board[1].eid;
    emit(&mut g, spell_cast(target, true));
    assert_eq!(stats(&g, 0)[1], (4, 5), "+3/+4 (was +3/+3)");
}

#[test]
fn twilight_tidehunter_gives_9_9_and_natural_blessing_2_2() {
    let mut g = game(37013);
    set_board(&mut g, 0, &["BG36_703"]); // 3/7 Murloc
    give(&mut g, 0, "BG36_345"); // 3/3, left-most minion in hand
    give(&mut g, 0, "BG28_845"); // Natural Blessing
    cast_on(&mut g, 0, 0);
    assert_eq!(
        hand_minion_stats(&g, 0),
        (12, 12),
        "Tidehunter +9/+9 (was +8/+8)"
    );
    assert_eq!(
        stats(&g, 0)[0],
        (5, 9),
        "Natural Blessing +2/+2 (was +2/+1)"
    );
}

#[test]
fn murcules_gives_a_hand_minion_3_3() {
    let mut g = game(37014);
    set_board(&mut g, 0, &["BG27_023"]);
    give(&mut g, 0, "BG36_345");
    let killer = g.players[0].board[0].eid;
    emit(
        &mut g,
        Event::Killed {
            side: 0,
            killer,
            victim: 999_999,
        },
    );
    assert_eq!(hand_minion_stats(&g, 0), (6, 6), "+3/+3 (was +2/+2)");
    // Out of the 37.2 pool (user 11-25); the script stays for other ways to get it.
    assert!(!db().get(cid("BG27_023")).pools.minion);
}

#[test]
fn enterprising_escapee_every_5_gold() {
    let mut g = game(37015);
    set_board(&mut g, 0, &["BG36_523"]);
    let spend = |n| Event::GoldSpent { side: 0, amount: n };
    emit(&mut g, spend(4));
    assert!(g.players[0].hand.is_empty());
    emit(&mut g, spend(1));
    assert_eq!(g.players[0].hand.len(), 1, "a Lockbox after 5 Gold (was 6)");
}

#[test]
fn ship_master_eudora_gives_8_8() {
    let mut g = game(37016);
    set_board(&mut g, 0, &["BG33_828", "BG36_345"]);
    set_board(&mut g, 1, &["BG36_345"]);
    let mut c = combat_ctx(&mut g);
    let e = c.boards[0][0].eid;
    c.destroy(e);
    c.resolve_deaths();
    assert_eq!(
        (c.boards[0][0].atk, c.boards[0][0].hp),
        (11, 11),
        "+8/+8 (was +6/+6)"
    );
}

// Hooktusk "your Pirates" (37.0.2) is overridden by 37.2 ("your other Pirates +2/+2"):
// tests/mechanics.rs and tests/shown_minions_b.rs cover the 37.2 card.

#[test]
fn sanguine_refiner_and_champion_blood_gems_1_1() {
    let mut g = game(37018);
    set_board(&mut g, 0, &["BG33_885"]);
    let e = g.players[0].board[0].eid;
    let rally = script(cid("BG33_885")).unwrap().rally.unwrap();
    let (a0, h0) = (g.players[0].stats.gem_atk, g.players[0].stats.gem_hp);
    g.with_recruit(0, |c| rally(c, me_of("BG33_885", e), 0));
    let s = &g.players[0].stats;
    assert_eq!(
        (s.gem_atk - a0, s.gem_hp - h0),
        (1, 1),
        "Refiner +1/+1 (was +1/+2)"
    );
    // 37.0.3: Sanguine Champion's Battlecry +1/+1 (was +2/+1).
    let (a0, h0) = (g.players[0].stats.gem_atk, g.players[0].stats.gem_hp);
    give(&mut g, 0, "BG23_017");
    play_last(&mut g, 0);
    let s = &g.players[0].stats;
    assert_eq!(
        (s.gem_atk - a0, s.gem_hp - h0),
        (1, 1),
        "Champion +1/+1 (was +2/+1)"
    );
}

#[test]
fn the_last_one_standing_10_10_and_improves() {
    let mut g = game(37019);
    set_board(&mut g, 0, &["BG34_320"]); // 10/10, all types: it picks itself
    let e = g.players[0].board[0].eid;
    let rally = script(cid("BG34_320")).unwrap().rally.unwrap();
    g.with_recruit(0, |c| rally(c, me_of("BG34_320", e), 0));
    assert_eq!(stats(&g, 0)[0], (20, 20), "+10/+10 (was +15/+15)");
    g.with_recruit(0, |c| rally(c, me_of("BG34_320", e), 0));
    assert_eq!(stats(&g, 0)[0], (40, 40), "improved: +20/+20");
}

#[test]
fn champion_of_sargeras_gives_the_tavern_12_12() {
    let mut g = game(37020);
    give(&mut g, 0, "BG27_016");
    play_last(&mut g, 0);
    let s = &g.players[0].stats;
    assert_eq!((s.tavern_atk, s.tavern_hp), (12, 12), "+12/+12 (was +8/+8)");
}

#[test]
fn stalwart_kodo_gives_double_its_stats() {
    let mut g = game(37021);
    let a = vec![minion(&mut g, 0, "BG34_322")]; // 15/30
    let mut ctx = taverngym::engine::Ctx::new(&mut g, [a, vec![]], [Some(0), None], true);
    let m = ctx.new_minion(0, cid("BG_ICC_026t"));
    ctx.summon(0, 1, m);
    let s = ctx.boards[0].last().unwrap();
    assert_eq!((s.atk, s.hp), (1 + 30, 1 + 60), "double its stats (was 1x)");
}

// ------------------------------------------------------------------------- 37.0.3 minions

#[test]
fn felboar_after_4_spells() {
    let mut g = game(37022);
    set_board(&mut g, 0, &["BG28_633"]); // 2/6
    g.players[0].shop.clear();
    put_shop(&mut g, 0, "BG36_345");
    for n in 1..=4 {
        emit(&mut g, spell_cast(0, true));
        let want = if n < 4 { (2, 6) } else { (5, 9) };
        assert_eq!(stats(&g, 0)[0], want, "after {n} spells (4, was 3)");
    }
}

// ------------------------------------------------------------------------- 37.0.2 spells

#[test]
fn misplaced_tea_set_gives_3_3() {
    let mut g = game(37023);
    set_board(&mut g, 0, &["BGS_115t"]);
    give(&mut g, 0, "BG28_888");
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (6, 6), "+3/+3 (was +4/+4)");
}

#[test]
fn wave_of_gold_gives_3_3_twice_to_golden() {
    let mut g = game(37024);
    set_board(&mut g, 0, &["BG36_345", "BG36_345_G"]);
    give(&mut g, 0, "BG34_990");
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(6, 6), (12, 12)], "+3/+3 (was +3/+2)");
}

// ------------------------------------------------------------------------- 37.0.2 trinkets

#[test]
fn wand_of_divination_after_2_spells_and_not_with_quilboar() {
    let mut g = game(37025);
    buy_trinket(&mut g, 0, "BG36_MagicItem_307");
    set_board(&mut g, 0, &["BG36_345"]);
    let t = g.players[0].board[0].eid;
    let gold = g.players[0].gold;
    emit(&mut g, spell_cast(t, true));
    assert_eq!(g.players[0].gold, gold);
    emit(&mut g, spell_cast(t, true));
    assert_eq!(g.players[0].gold, gold + 1, "2 spells (was 3)");
    // Banned in Quilboar lobbies (37.0.2); Orb of the Unknown draws through the same check
    // (`trinket_eligible`), so it can't become the Wand there (37.0.3).
    let mut g = game(37026);
    let wand = cid("BG36_MagicItem_307");
    g.lobby_races = Races(g.lobby_races.0 | Races::QUILBOAR.0);
    assert!(!g.trinket_eligible(0, wand));
    g.lobby_races = Races(g.lobby_races.0 & !Races::QUILBOAR.0);
    assert!(g.trinket_eligible(0, wand));
}

#[test]
fn cursed_crystal_gives_2_2() {
    let mut g = game(37027);
    buy_trinket(&mut g, 0, "BG35_MagicItem_150");
    g.players[0].shop.clear();
    let i = put_shop(&mut g, 0, "BG36_345");
    emit(
        &mut g,
        Event::Refreshed {
            side: 0,
            auto: false,
        },
    );
    assert_eq!(shop_stats(&g, i), (5, 5), "+2/+2 (was +3/+3)");
}

#[test]
fn weighted_gauntlet_starts_at_7() {
    let mut g = game(37028);
    set_board(&mut g, 0, &["BG35_602"]); // 3/9
    buy_trinket(&mut g, 0, "BG36_MagicItem_414");
    end_turn_all(&mut g);
    let a = g.players[0].board[0].atk;
    assert_eq!(a, 3 + 7, "+7/+7 (was +1/+1)");
    g.players[0].hand.clear();
    g.apply(0, Action::EndTurn).unwrap();
    assert_eq!(g.players[0].board[0].atk, a + 14, "doubled: +14/+14");
    assert_eq!(
        db().get(cid("BG36_MagicItem_414")).kind,
        CardKind::TrinketGreater
    );
}

#[test]
fn reusable_batteries_twice_per_turn() {
    let mut g = game(37029);
    buy_trinket(&mut g, 0, "BG32_MagicItem_278");
    set_board(&mut g, 0, &["BG36_345", "BG36_345", "BG36_345"]);
    for i in 0..3 {
        let eid = g.players[0].board[i].eid;
        emit(
            &mut g,
            Event::Bought {
                side: 0,
                card: cid("BG36_345"),
                eid,
                sid: 0,
                price: 3,
            },
        );
    }
    assert_eq!(g.players[0].hand.len(), 2, "two Satellites (was one)");
}

#[test]
fn quartermasters_hook_after_40_gold() {
    let mut g = game(37030);
    buy_trinket(&mut g, 0, "BG36_MagicItem_408");
    emit(
        &mut g,
        Event::GoldSpent {
            side: 0,
            amount: 39,
        },
    );
    assert!(g.players[0].has_trinket("BG36_MagicItem_408"));
    emit(&mut g, Event::GoldSpent { side: 0, amount: 1 });
    assert!(
        !g.players[0].has_trinket("BG36_MagicItem_408"),
        "40 Gold (was 50)"
    );
}

#[test]
fn stuffed_coin_purse_gives_14_gold() {
    let mut g = game(37031);
    buy_trinket(&mut g, 0, "BG35_MagicItem_814");
    let gold = g.players[0].gold;
    emit(&mut g, Event::Upgraded { side: 0, tier: 6 });
    assert_eq!(g.players[0].gold, gold + 14, "14 Gold (was 12)");
}

#[test]
fn mama_bear_sticker_gives_7_7() {
    let mut g = game(37032);
    buy_trinket(&mut g, 0, "BG35_MagicItem_871");
    let mut c = combat_ctx(&mut g);
    let m = c.new_minion(0, cid("AV_113t3t2")); // 2/2 Beast
    c.summon(0, 0, m);
    assert_eq!(
        (c.boards[0][0].atk, c.boards[0][0].hp),
        (9, 9),
        "+7/+7 (was +6/+6)"
    );
}

#[test]
fn nerglish_phrasebook_5_5_and_10_10() {
    for (id, k) in [("BG30_MagicItem_914", 5), ("BG30_MagicItem_914t", 10)] {
        let mut g = game(37033);
        buy_trinket(&mut g, 0, id);
        give(&mut g, 0, "BG36_345");
        give(&mut g, 0, "BG36_345");
        play_last(&mut g, 0);
        assert_eq!(hand_minion_stats(&g, 0), (3 + k, 3 + k), "{id}");
    }
}

#[test]
fn lucky_tabby_after_6_and_stormcoil_after_5_deaths() {
    for (id, n) in [("BG30_MagicItem_931", 6), ("BG35_MagicItem_302", 5)] {
        let mut g = game(37034);
        buy_trinket(&mut g, 0, id);
        for k in 1..=n {
            emit(
                &mut g,
                Event::Died {
                    side: 0,
                    eid: 999_000 + k,
                    card: cid("BG36_345"),
                    races: Races::NONE,
                },
            );
            assert_eq!(
                g.players[0].hand.len(),
                usize::from(k == n),
                "{id} after {k}"
            );
        }
    }
}

#[test]
fn inductive_gyroblade_6_6_and_20_20() {
    for (id, k) in [("BG36_MagicItem_810", 6), ("BG36_MagicItem_810t", 20)] {
        let mut g = game(37035);
        buy_trinket(&mut g, 0, id);
        g.players[0].hand.clear();
        g.apply(0, Action::EndTurn).unwrap();
        let sat = g.players[0]
            .hand
            .iter()
            .find_map(|h| h.item.as_minion())
            .map(|m| (m.atk, m.hp));
        assert_eq!(sat, Some((k, k)), "{id}");
    }
}

#[test]
fn dragonhead_staff_after_11_attacks() {
    let mut g = game(37036);
    buy_trinket(&mut g, 0, "BG36_MagicItem_407");
    let attack = Event::Attacks {
        side: 0,
        attacker: 0,
        defender: 0,
    };
    for _ in 0..10 {
        emit(&mut g, attack.clone());
    }
    assert!(g.players[0].has_trinket("BG36_MagicItem_407"));
    emit(&mut g, attack);
    assert!(
        !g.players[0].has_trinket("BG36_MagicItem_407"),
        "11 attacks (was 13)"
    );
}

#[test]
fn bob_blehead_gives_3_gold() {
    let mut g = game(37037);
    g.players[0].gold = 5;
    buy_trinket(&mut g, 0, "BG30_MagicItem_998");
    assert_eq!(g.players[0].gold, 5 + 3, "3 Gold (was 2)");
}

#[test]
fn beetle_band_greater_avenge_8() {
    let s = script(cid("BG32_MagicItem_860t")).unwrap();
    assert_eq!(s.avenge.unwrap().0, 8, "Avenge (8) (was 7)");
}

#[test]
fn maw_caster_portrait_gives_1_gold() {
    let mut g = game(37038);
    buy_trinket(&mut g, 0, "BG32_MagicItem_205");
    let gold = g.players[0].gold;
    emit(
        &mut g,
        Event::Died {
            side: 0,
            eid: 999_001,
            card: cid("BG36_345"),
            races: Races::NONE,
        },
    );
    assert_eq!(g.players[0].gold, gold + 1, "1 Gold (was 2)");
}

#[test]
fn heart_of_the_forest_improves_every_5_spells() {
    let mut g = game(37039);
    buy_trinket(&mut g, 0, "BG32_MagicItem_801t");
    let heart = cid("BG32_MagicItem_801t");
    for n in 1..=5 {
        give(&mut g, 0, "BG28_888");
        play_last(&mut g, 0);
        let level = g.with_recruit(0, |c| c.card_level(0, heart));
        assert_eq!(level, i32::from(n == 5), "after {n} spells (5, was 6)");
    }
}

#[test]
fn gold_mallet_greater_gives_4_4() {
    let mut g = game(37040);
    set_board(&mut g, 0, &["BG35_602"]); // 3/8 (37.2)
    buy_trinket(&mut g, 0, "BG36_MagicItem_302t");
    g.players[0].hand.clear();
    g.apply(0, Action::EndTurn).unwrap();
    assert_eq!(stats(&g, 0)[0], (7, 12), "+4/+4 (was +4/+2)");
}

#[test]
fn miniature_ship_gives_pirates_4_4() {
    let mut g = game(37041);
    buy_trinket(&mut g, 0, "BG35_MagicItem_710");
    set_board(&mut g, 0, &["BGS_061t"]);
    emit(&mut g, spell_cast(0, true));
    assert_eq!(stats(&g, 0)[0], (5, 5), "+4/+4 (was +3/+3)");
}

#[test]
fn jar_o_gems_on_each_quilboar_attack() {
    let mut g = game(37042);
    buy_trinket(&mut g, 0, "BG30_MagicItem_546");
    set_board(&mut g, 0, &["BG28_633", "BG36_345"]); // Quilboar, typeless
    set_board(&mut g, 1, &["BG36_345"]);
    let mut c = combat_ctx(&mut g);
    let boar = c.boards[0][0].eid;
    let other = c.boards[0][1].eid;
    let before = (c.boards[0][0].atk, c.boards[0][0].hp);
    let attack = |a| Event::Attacks {
        side: 0,
        attacker: a,
        defender: 0,
    };
    c.emit(attack(other));
    assert_eq!(
        (c.boards[0][0].atk, c.boards[0][0].hp),
        before,
        "not a Quilboar"
    );
    c.emit(attack(boar));
    let now = (c.boards[0][0].atk, c.boards[0][0].hp);
    assert!(
        now.0 > before.0 && now.1 > before.1,
        "one Quilboar attack is enough"
    );
}

#[test]
fn all_purpose_kibble_gives_4_attack() {
    let mut g = game(37043);
    buy_trinket(&mut g, 0, "BG32_MagicItem_200");
    set_board(&mut g, 0, &["AV_113t3t2"]); // 2/2 Beast
    set_board(&mut g, 1, &["BG36_345"]);
    let mut c = combat_ctx(&mut g);
    let beast = c.boards[0][0].eid;
    c.emit(Event::Attacks {
        side: 0,
        attacker: beast,
        defender: 0,
    });
    assert_eq!(c.boards[0][0].atk, 6, "+4 Attack (was +3)");
}

#[test]
fn portable_factory_greater_discovers_tier_6() {
    let mut g = game(37044);
    buy_trinket(&mut g, 0, "BG32_MagicItem_361t");
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a Discover")
    };
    assert!(!options.is_empty());
    assert!(
        options.iter().all(|o| db().get(o.card()).tier == 6),
        "Tier 6 (was 5)"
    );
}

#[test]
fn sky_golem_portrait_deathrattle_gives_3_3() {
    let mut g = game(37045);
    set_board(&mut g, 0, &["BG36_345"]);
    let dr = script(cid("BG35_MagicItem_740"))
        .unwrap()
        .deathrattle
        .unwrap();
    g.with_recruit(0, |c| dr(c, me_of("BG35_MagicItem_740", 0)));
    assert_eq!(stats(&g, 0)[0], (6, 6), "+3/+3 (was +2/+2)");
}

#[test]
fn secret_schematic_spells_cost_2_or_more() {
    let mut g = game(37046);
    g.players[0].tier = 6;
    buy_trinket(&mut g, 0, "BG36_MagicItem_840");
    for _ in 0..40 {
        emit(
            &mut g,
            Event::Bought {
                side: 0,
                card: cid("BG_BOT_312t"),
                eid: 0,
                sid: 0,
                price: 3,
            },
        );
        g.players[0].hand.retain(|h| {
            assert!(
                db().get(h.item.card()).cost >= 2,
                "a spell costing (2) or more"
            );
            false
        });
    }
}

#[test]
fn trusty_crowbar_gives_20_20() {
    let mut g = game(37047);
    buy_trinket(&mut g, 0, "BG35_MagicItem_713");
    set_board(&mut g, 0, &["BG36_345"]);
    give(&mut g, 0, "BGS_061t");
    assert_eq!(stats(&g, 0)[0], (23, 23), "+20/+20 (was +16/+16)");
}

#[test]
fn booty_bay_brew_greater_gives_8_8() {
    let mut g = game(37048);
    buy_trinket(&mut g, 0, "BG30_MagicItem_924t");
    set_board(&mut g, 0, &["BGS_061t", "BGS_061t"]);
    emit(&mut g, Event::GoldSpent { side: 0, amount: 1 });
    assert_eq!(stats(&g, 0), vec![(9, 9), (9, 9)], "+8/+8 (was +6/+6)");
}

// ------------------------------------------------------------------------- 37.0.2 Dark Gifts

const G: &str = "BG36_MidGameEffect_000";

fn gift(t: &str) -> String {
    format!("{G}{t}")
}

#[test]
fn desecration_has_3_2_per_discard() {
    let mut g = game(37049);
    g.players[0].stats.cards_discarded = 2;
    let mut m = minion(&mut g, 0, "BG36_345");
    let base = (m.atk, m.hp);
    m.attached.push(cid(&gift("t88")));
    taverngym::engine::apply_bonuses(&g.cfg, &g.players[0], &mut m);
    assert_eq!(
        (m.atk, m.hp),
        (base.0 + 6, base.1 + 4),
        "+3/+2 each (was +3/+3)"
    );
}

#[test]
fn incubation_hostility_resistance_static_stats() {
    for (t, want) in [("t4", (6, 6)), ("t71", (15, 0)), ("t7", (0, 15))] {
        let mut g = game(37050);
        set_board(&mut g, 0, &["BG36_345"]);
        let e = g.players[0].board[0].eid;
        let id = gift(t);
        let attach = script(cid(&id)).unwrap().on_attach.unwrap();
        g.with_recruit(0, |c| attach(c, me_of(&id, e)));
        assert_eq!(stats(&g, 0)[0], (3 + want.0, 3 + want.1), "{id}");
    }
}

#[test]
fn hostility_still_doubles_attack_at_start_of_combat() {
    let mut g = game(37051);
    set_board(&mut g, 0, &["BG36_345"]);
    g.players[0].board[0].atk = 18; // 3 + 15
    let mut c = combat_ctx(&mut g);
    let e = c.boards[0][0].eid;
    let soc = script(cid(&gift("t71"))).unwrap().start_of_combat.unwrap();
    soc(&mut c, me_of(&gift("t71"), e));
    assert_eq!(c.boards[0][0].atk, 36);
}

#[test]
fn toughened_shield_gives_2_health() {
    let mut g = game(37052);
    set_board(&mut g, 0, &["BG36_345"]);
    g.players[0].board[0].attached.push(cid(&gift("t75")));
    give(&mut g, 0, "BG36_345");
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (3, 5), "+2 Health (was +3)");
}
