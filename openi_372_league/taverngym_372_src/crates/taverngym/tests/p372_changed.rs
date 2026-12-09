//! Tests of the patch 37.2 package `p372_changed` (one test per card at least).

mod common;
#[allow(unused_imports)]
use common::*;
use taverngym::script::Me;
use taverngym::state::DeityState;

fn def(id: &str) -> &'static taverngym::cards::CardDef {
    db().get(cid(id))
}

fn hand_ids(g: &Game, p: PlayerId) -> Vec<String> {
    g.players[p]
        .hand
        .iter()
        .map(|h| db().get(h.item.card()).id.clone())
        .collect()
}

fn deity(g: &mut Game, p: PlayerId, card: &str) {
    g.players[p].deity = Some(DeityState {
        card: cid(card),
        atk: 0,
        hp: 0,
        golden: false,
        reborn: false,
    });
}

fn first_shop_minion(g: &Game, p: PlayerId) -> (usize, i32, i32) {
    g.players[p]
        .shop
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.item.as_minion().map(|m| (i, m.atk, m.hp)))
        .expect("a minion in the Tavern")
}

#[test]
fn intrepid_botanist_gives_an_extra_two_attack_or_two_health() {
    for (opt, golden, expect) in [(0, false, (2, 0)), (1, false, (0, 2)), (0, true, (4, 0))] {
        let mut g = game(37200);
        set_board(&mut g, 0, &[]);
        give(&mut g, 0, if golden { "BG32_237_G" } else { "BG32_237" });
        play_last(&mut g, 0);
        g.apply(0, Action::Choose(opt)).unwrap();
        let st = &g.players[0].stats;
        assert_eq!((st.spell_atk, st.spell_hp), expect, "opt {opt} golden {golden}");
    }
    let d = def("BG32_237");
    assert_eq!((d.tier, d.atk, d.hp), (3, 4, 5));
}

#[test]
fn sindorei_straight_shot_removes_every_bonus_keyword_from_its_target() {
    let mut g = game(37201);
    set_board(&mut g, 0, &["BG25_016"]);
    set_board(&mut g, 1, &["BG36_345"]);
    let all = [
        Kw::TAUNT,
        Kw::DIVINE_SHIELD,
        Kw::REBORN,
        Kw::VENOMOUS,
        Kw::WINDFURY,
        Kw::RESILIENT,
        Kw::CLEAVE,
    ];
    {
        let t = &mut g.players[1].board[0];
        t.set_stats(1, 100);
        for k in all {
            t.give(k);
        }
    }
    let mut c = combat_ctx(&mut g);
    let shot = c.boards[0][0].eid;
    let target = c.boards[1][0].eid;
    taverngym::combat::attack_now(&mut c, 0, shot);
    let t = c.minion(target).expect("the target survives");
    for k in Kw::BONUS {
        assert!(!t.has(k), "{k:?} removed");
    }
    assert!(t.has(Kw::CLEAVE), "not a Bonus Keyword: kept");
    assert_eq!(t.hp, 100 - 3, "no Divine Shield left to stop the hit");
}

#[test]
fn treasure_parrot_mission_pays_one_golden_touch() {
    let mut g = game(37202);
    set_board(&mut g, 0, &["BG36_763"]); // 5/5
    set_board(&mut g, 1, &["BG36_345"]);
    g.players[1].board[0].set_stats(1, 200);
    g.players[0].board[0].counter = 30;
    g.simulate_combat(0, Some(1), None);
    assert!(g.players[0].board[0].counter >= 35);
    let touches = hand_ids(&g, 0).iter().filter(|x| *x == "BG28_830").count();
    assert_eq!(touches, 1, "a Mission completes once");
    assert!(def("BG36_763").text.starts_with("Mission:"));
}

#[test]
fn felfire_conjurer_is_tier_six_and_keeps_its_end_of_turn_bonus() {
    let d = def("BG32_821");
    assert_eq!((d.tier, d.atk, d.hp), (6, 8, 7));
    let mut g = game(37203);
    set_board(&mut g, 0, &["BG32_821"]);
    g.apply(0, Action::EndTurn).unwrap();
    let st = &g.players[0].stats;
    assert_eq!((st.spell_atk, st.spell_hp), (1, 1));
}

#[test]
fn yshaarj_awakens_after_four_aberrations_and_returns_minions() {
    let mut g = game(37204);
    let mut b = vec![];
    for _ in 0..4 {
        let mut m = minion(&mut g, 0, "BG36_098"); // Zoatroid, an Aberration
        m.set_stats(1, 1);
        b.push(m);
    }
    g.players[0].board = b;
    deity(&mut g, 0, "BGFYM_011");
    let mut enemy = minion(&mut g, 1, "BG36_345");
    enemy.set_stats(100, 2000);
    g.players[1].board = vec![enemy];
    let out = fight(&mut g);
    assert_eq!(out.stats[0].deity_wakes, 1);
    assert!(out.stats[0].returned_max > 0, "Y'Shaarj's Deathrattle brought minions back");
}

#[test]
fn cthun_splits_its_stats_among_your_other_minions_after_it_awakens() {
    let mut g = game(37205);
    set_board(&mut g, 0, &["BGFYM_000", "BG36_345", "BG36_345"]);
    let eid = g.players[0].board[0].eid;
    g.players[0].board[0].set_stats(10, 6);
    let before = stats(&g, 0);
    g.with_recruit(0, |c| {
        taverngym::content::deity_awakened(
            c,
            Me {
                side: 0,
                eid,
                card: cid("BGFYM_000"),
                golden: false,
                opt: 0,
                pos: 0,
                data: 0,
            },
        );
    });
    let after = stats(&g, 0);
    let gained = (1..3).fold((0, 0), |s, i| {
        (s.0 + after[i].0 - before[i].0, s.1 + after[i].1 - before[i].1)
    });
    assert_eq!(gained, (10, 6), "the total is C'Thun's stats");
}

#[test]
fn zoatroid_sold_gives_a_one_one_tentacle() {
    let mut g = game(37206);
    set_board(&mut g, 0, &["BG36_098"]);
    g.apply(0, Action::Sell(0)).unwrap();
    let t = g.players[0]
        .hand
        .iter()
        .find_map(|h| h.item.as_minion().filter(|m| m.card == cid("BGFYM_002t")))
        .expect("a Tentacle");
    assert_eq!((t.atk, t.hp), (1, 1));
    assert!(!t.has(Kw::TAUNT), "the 37.2 Tentacle has no Taunt");
}

#[test]
fn underrot_spawn_summons_a_one_one_tentacle_and_gives_attack() {
    let mut g = game(37207);
    set_board(&mut g, 0, &["BG36_116", "BG36_345"]);
    let before = stats(&g, 0)[1];
    let mut c = combat_ctx(&mut g);
    let spawn = c.boards[0][0].eid;
    c.destroy(spawn);
    c.resolve_deaths();
    let tentacle = c.boards[0]
        .iter()
        .find(|m| m.card == cid("BGFYM_002t"))
        .expect("a Tentacle");
    assert_eq!((tentacle.atk, tentacle.hp), (1 + 1, 1));
    assert!(!tentacle.has(Kw::TAUNT));
    let other = c.boards[0].iter().find(|m| m.card == cid("BG36_345")).unwrap();
    assert_eq!((other.atk, other.hp), (before.0 + 1, before.1));
}

#[test]
fn drifting_sacrifice_has_taunt_and_reborn_and_buffs_the_deity() {
    let mut g = game(37208);
    set_board(&mut g, 0, &["BG36_113"]);
    assert!(g.players[0].board[0].has(Kw::TAUNT));
    assert!(g.players[0].board[0].has(Kw::REBORN));
    deity(&mut g, 0, "BGFYM_000");
    let e = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.trigger_deathrattles(0, e));
    let god = g.players[0].deity.as_ref().unwrap();
    assert_eq!((god.atk, god.hp), (2, 1));
}

#[test]
fn harbinger_aphlass_gives_plus_one_one_and_improves() {
    let mut g = game(37209);
    g.cfg.triple_copies = 99;
    set_board(&mut g, 0, &["BG36_300", "BGFYM_005"]); // Frostcaller (discards), Aph'lass
    deity(&mut g, 0, "BGFYM_000");
    give(&mut g, 0, "BG28_897");
    give(&mut g, 0, "BG28_897");
    for _ in 0..2 {
        g.players[0].board[0].activations = 0;
        g.apply(0, Action::Activate(0)).unwrap();
        g.apply(0, Action::Choose(0)).unwrap();
    }
    let d = g.players[0].deity.as_ref().unwrap();
    assert_eq!((d.atk, d.hp), (1 + 2, 1 + 2), "+1/+1, then +2/+2");
}

#[test]
fn lurking_leviathan_gives_two_attack_and_improves_by_two() {
    let mut g = game(37210);
    g.cfg.triple_copies = 99;
    set_board(&mut g, 0, &["BG35_602"]);
    let base = def("BG26_800").atk;
    for (k, expect) in [(0, base + 2), (1, base + 4)] {
        give(&mut g, 0, "BG26_800");
        play_last(&mut g, 0);
        assert_eq!(g.players[0].board[k + 1].atk, expect);
    }
    let d = def("BG35_602");
    assert_eq!((d.atk, d.hp), (3, 8));
}

#[test]
fn goldrinn_gives_beasts_five_five_for_the_game_wherever_they_are() {
    let d = def("BGS_018");
    assert_eq!((d.tier, d.atk, d.hp), (6, 5, 5));
    let mut g = game(37211);
    set_board(&mut g, 0, &["BGS_018", "BG26_800", "BG36_345"]);
    give(&mut g, 0, "BG26_800");
    let (ba, bh) = (g.players[0].board[1].atk, g.players[0].board[1].hp);
    let (na, nh) = (g.players[0].board[2].atk, g.players[0].board[2].hp);
    {
        let mut c = combat_ctx(&mut g);
        let gold = c.boards[0][0].eid;
        c.destroy(gold);
        c.resolve_deaths();
        let beast = c.boards[0].iter().find(|m| m.card == cid("BG26_800")).unwrap();
        assert_eq!((beast.atk, beast.hp), (ba + 5, bh + 5), "in combat");
        let late = c.new_minion(0, cid("BG26_800"));
        let e = c.summon(0, 0, late).unwrap();
        let m = c.minion(e).unwrap();
        assert_eq!((m.atk, m.hp), (ba + 5, bh + 5), "summoned later in combat");
    }
    assert_eq!((g.players[0].stats.beast_atk, g.players[0].stats.beast_hp), (5, 5));
    let b = &g.players[0].board;
    assert_eq!((b[1].atk, b[1].hp), (ba + 5, bh + 5), "on the board after combat");
    assert_eq!((b[2].atk, b[2].hp), (na, nh), "not a Beast");
    let h = g.players[0].hand[0].item.as_minion().unwrap();
    assert_eq!((h.atk, h.hp), (ba + 5, bh + 5), "in the hand");
    let future = minion(&mut g, 0, "BG26_800");
    assert_eq!((future.atk, future.hp), (ba + 5, bh + 5), "a Beast got later");
    // Golden: +10/+10.
    let mut g = game(37212);
    set_board(&mut g, 0, &["TB_BaconUps_085"]);
    let e = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.trigger_deathrattles(0, e));
    assert_eq!(g.players[0].stats.beast_atk, 10);
}

#[test]
fn devilish_distractor_gives_the_tavern_one_one() {
    let mut g = game(37213);
    g.cfg.triple_copies = 99;
    g.players[0].hand.clear();
    set_board(&mut g, 0, &["BG36_762"]);
    give(&mut g, 0, "BG28_897");
    cast_on(&mut g, 0, 0);
    let st = &g.players[0].stats;
    assert_eq!((st.tavern_atk, st.tavern_hp), (1, 1));
    let d = def("BG36_762");
    assert_eq!((d.atk, d.hp), (5, 8));
}

#[test]
fn tichondrius_gives_two_two_and_improves_at_the_end_of_turn() {
    let d = def("BG26_523");
    assert_eq!((d.tier, d.atk, d.hp), (6, 4, 8));
    let mut g = game(37214);
    set_board(&mut g, 0, &["BG26_523"]);
    g.with_recruit(0, |c| c.hero_damage(0, 1));
    assert_eq!(stats(&g, 0)[0], (4 + 2, 8 + 2));
    g.apply(0, Action::EndTurn).unwrap();
    assert_eq!(g.players[0].board[0].counter, 1);
    g.with_recruit(0, |c| c.hero_damage(0, 1));
    assert_eq!(stats(&g, 0)[0], (4 + 2 + 4, 8 + 2 + 4));
}

#[test]
fn scarlet_survivor_mission_gives_divine_shield_at_six_attack() {
    let mut g = game(37215);
    set_board(&mut g, 0, &["BG35_814"]); // 3/3
    let e = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.buff(e, 2, 0));
    assert!(!g.players[0].board[0].has(Kw::DIVINE_SHIELD));
    g.with_recruit(0, |c| c.buff(e, 1, 0));
    assert!(g.players[0].board[0].has(Kw::DIVINE_SHIELD));
    assert!(def("BG35_814").text.starts_with("Mission:"));
}

#[test]
fn stone_age_slab_activates_for_the_next_minion_bought_this_turn() {
    let mut g = game(37216);
    g.players[0].gold = 30;
    set_board(&mut g, 0, &["BG34_950"]);
    // Not Activated: nothing.
    let (slot, a, h) = first_shop_minion(&g, 0);
    g.apply(0, Action::Buy(slot)).unwrap();
    let m = g.players[0].hand.last().unwrap().item.as_minion().unwrap();
    assert_eq!((m.atk, m.hp), (a, h), "not Activated");
    // Activate (0): the next minion bought gets +20/+20, then doubled.
    let gold = g.players[0].gold;
    g.apply(0, Action::Activate(0)).unwrap();
    assert_eq!(g.players[0].gold, gold, "Activate (0)");
    assert!(!g.can_activate(0, 0), "once per turn");
    let (slot, a, h) = first_shop_minion(&g, 0);
    g.apply(0, Action::Buy(slot)).unwrap();
    let m = g.players[0].hand.last().unwrap().item.as_minion().unwrap();
    assert_eq!((m.atk, m.hp), ((a + 20) * 2, (h + 20) * 2));
    // Only the next one.
    g.apply(0, Action::Refresh).unwrap();
    let (slot, a, h) = first_shop_minion(&g, 0);
    g.apply(0, Action::Buy(slot)).unwrap();
    let m = g.players[0].hand.last().unwrap().item.as_minion().unwrap();
    assert_eq!((m.atk, m.hp), (a, h), "only the next minion");
}

#[test]
fn annoy_o_module_is_tier_two() {
    let d = def("BG_BOT_911");
    assert_eq!((d.tier, d.atk, d.hp), (2, 2, 4));
    let mut g = game(37217);
    set_board(&mut g, 0, &["BG_BOT_911"]);
    let m = &g.players[0].board[0];
    assert!(m.has(Kw::DIVINE_SHIELD) && m.has(Kw::TAUNT) && m.has(Kw::MAGNETIC));
}

#[test]
fn rescue_bot_gets_a_repair_job_on_battlecry_and_deathrattle() {
    let d = def("BG36_854");
    assert_eq!((d.tier, d.atk, d.hp), (4, 4, 1));
    let mut g = game(37218);
    set_board(&mut g, 0, &[]);
    give(&mut g, 0, "BG36_854");
    play_last(&mut g, 0);
    assert_eq!(hand_ids(&g, 0), vec!["BG36_624".to_string()], "Battlecry");
    let e = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.trigger_deathrattles(0, e));
    assert_eq!(hand_ids(&g, 0).len(), 2, "Deathrattle");
    // Golden: two each.
    let mut g = game(37219);
    set_board(&mut g, 0, &[]);
    give(&mut g, 0, "BG36_854_G");
    play_last(&mut g, 0);
    let jobs = hand_ids(&g, 0).iter().filter(|x| *x == "BG36_624").count();
    assert_eq!(jobs, 2);
}

#[test]
fn bubble_gunner_is_two_two_and_gains_one_bonus_keyword() {
    let d = def("BG31_149");
    assert_eq!((d.atk, d.hp), (2, 2));
    let mut g = game(37220);
    set_board(&mut g, 0, &[]);
    give(&mut g, 0, "BG31_149");
    play_last(&mut g, 0);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.hp), (2, 2));
    assert_eq!(m.kw.count_bonus(), 1);
    assert!(!m.has(Kw::STEALTH), "Stealth left the Bonus Keyword pool");
}

#[test]
fn shoalfin_mystic_is_tier_two_and_sells_for_spell_stats() {
    let d = def("BG32_860");
    assert_eq!((d.tier, d.atk, d.hp), (2, 3, 3));
    let mut g = game(37221);
    set_board(&mut g, 0, &["BG32_860"]);
    g.apply(0, Action::Sell(0)).unwrap();
    let st = &g.players[0].stats;
    assert_eq!((st.spell_atk, st.spell_hp), (1, 1));
}

#[test]
fn hackerfin_repeats_for_each_different_bonus_keyword() {
    let mut g = game(37222);
    g.cfg.triple_copies = 99;
    set_board(&mut g, 0, &["BG36_345", "BG36_345"]);
    g.players[0].board[0].give(Kw::TAUNT);
    g.players[0].board[0].give(Kw::RESILIENT);
    let before = stats(&g, 0)[1];
    give(&mut g, 0, "BG31_148");
    play_last(&mut g, 0);
    // Taunt + Resilient: the Battlecry happens 1 + 2 times.
    assert_eq!(stats(&g, 0)[1], (before.0 + 9, before.1 + 6));
    assert_eq!(stats(&g, 0)[2], (5, 3), "not itself");
}

#[test]
fn diremuck_forager_summons_the_best_hand_murloc_once_it_has_space() {
    let mut g = game(37223);
    g.cfg.record_log = true;
    g.cfg.triple_copies = 99;
    set_board(&mut g, 0, &["BG27_556"]);
    set_board(&mut g, 1, &["BG36_345"]);
    give(&mut g, 0, "BG32_330"); // 3/3 Murloc
    give(&mut g, 0, "BG26_137"); // Bream Counter 6/6 Murloc
    g.simulate_combat(0, Some(1), None);
    let summoned: Vec<String> = g
        .last_frames
        .iter()
        .flat_map(|f| f.boards[0].iter())
        .filter(|m| m.combat_only)
        .map(|m| m.name().to_string())
        .collect();
    assert!(summoned.iter().any(|n| n == "Bream Counter"), "{summoned:?}");
    assert_eq!(g.players[0].hand.len(), 2, "for this combat only");
    assert!(!def("BG27_556").text.contains("Start of Combat"));
}

#[test]
fn surfing_sylvar_gives_adjacent_two_attack_per_golden_repeat() {
    let d = def("BG32_235");
    assert_eq!((d.tier, d.atk, d.hp), (3, 2, 4));
    let mut g = game(37224);
    set_board(&mut g, 0, &["BG36_345", "BG32_235", "BG36_345"]);
    let before = stats(&g, 0);
    g.apply(0, Action::EndTurn).unwrap();
    let after = stats(&g, 0);
    assert_eq!(after[0], (before[0].0 + 2, before[0].1));
    assert_eq!(after[2], (before[2].0 + 2, before[2].1));
    // One friendly Golden minion: twice.
    let mut g = game(37225);
    set_board(&mut g, 0, &["BG36_345", "BG32_235", "BG36_345_G"]);
    let before = stats(&g, 0);
    g.apply(0, Action::EndTurn).unwrap();
    let after = stats(&g, 0);
    assert_eq!(after[0].0, before[0].0 + 4);
    assert_eq!(after[2].0, before[2].0 + 4);
}

#[test]
fn hooktusk_gives_other_pirates_two_two_improved_by_goldens_played() {
    let d = def("BG36_344");
    assert_eq!((d.atk, d.hp), (8, 8));
    for (played, gain) in [(0, 2), (1, 4)] {
        let mut g = game(37226);
        set_board(&mut g, 0, &["BG36_344", "BG36_523"]); // Hooktusk, a Pirate
        g.players[0].stats.golden_played = played;
        let before = stats(&g, 0);
        g.with_recruit(0, |c| {
            c.discover_minion(0, cid("BG36_344"), 3, |d| d.tier == 1)
        });
        g.apply(0, Action::Choose(0)).unwrap();
        let after = stats(&g, 0);
        assert_eq!(after[1], (before[1].0 + gain, before[1].1 + gain));
        assert_eq!(after[0], before[0], "not Hooktusk itself");
    }
}

#[test]
fn king_mukla_hands_out_tavern_dish_bananas_each_turn() {
    let mut g = game(37227);
    g.players[0].set_hero_power(0, cid("TB_BaconShop_HP_038"));
    g.with_recruit(0, |c| {
        c.run_player_hook(0, |s| s.start_of_turn, "start of turn")
    });
    assert_eq!(hand_ids(&g, 0), vec!["BG28_897".to_string(); 2]);
    for p in 1..8 {
        assert_eq!(hand_ids(&g, p), vec!["BG28_897".to_string()], "player {p}");
    }
    // Only the given Bananas are marked as gifts (for the platform's history seats).
    assert!(g.players[0].gifted.is_empty());
    for p in 1..8 {
        assert_eq!(g.players[p].gifted, vec![g.players[p].hand[0].hid], "player {p}");
    }
    // A gift no longer in the hand is dropped from the list on the next gift.
    g.players[1].hand.clear();
    g.with_recruit(0, |c| {
        c.run_player_hook(0, |s| s.start_of_turn, "start of turn")
    });
    assert_eq!(g.players[1].gifted, vec![g.players[1].hand[0].hid]);
    assert_eq!(g.players[2].gifted.len(), 2);
}
