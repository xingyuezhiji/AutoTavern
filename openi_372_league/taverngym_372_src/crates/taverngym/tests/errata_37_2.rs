//! 37.2 errata (iyingdi 5835611, user 11-26 "新改动贴实现一下"): a small patch, not a version.

mod common;
use common::*;

const DUELIST: &str = "PREVIEW_013";
const DJINNI: &str = "PREVIEW_014";
const MUROZOND: &str = "PREVIEW_225";
const TICKATUS: &str = "PREVIEW_240";
const LAST_ONE: &str = "BG34_320";
/// Skeleton: a 1/1 Undead token with no keywords (not an Elemental).
const SKELETON: &str = "BG_ICC_026t";

#[test]
fn djinni_triggers_when_a_non_elemental_gains_a_bonus_keyword() {
    let mut g = game(1);
    set_board(&mut g, 0, &[DJINNI, SKELETON]);
    let t = g.players[0].board[1].eid;
    g.with_recruit(0, |c| c.give_kw(t, Kw::TAUNT));
    assert_eq!(stats(&g, 0)[0], (6 + 3, 5 + 4));
    let d = db().get(cid(DJINNI));
    assert!(d.text_zh.contains("友方随从") && !d.text_zh.contains("友方元素"));
    assert!(db().get(cid("PREVIEW_014_G")).text_zh.contains("友方随从"));
}

#[test]
fn duelist_triggers_when_a_non_elemental_gains_a_bonus_keyword() {
    let mut g = game(2);
    set_board(&mut g, 0, &[DUELIST, SKELETON]);
    let before = stats(&g, 0);
    let t = g.players[0].board[1].eid;
    g.with_recruit(0, |c| c.give_kw(t, Kw::DIVINE_SHIELD));
    let after = stats(&g, 0);
    for i in 0..2 {
        assert_eq!(after[i], (before[i].0 + 6, before[i].1 + 6));
    }
    let d = db().get(cid(DUELIST));
    assert!(d.text_zh.contains("友方随从") && !d.text_zh.contains("友方元素"));
    assert!(db().get(cid("PREVIEW_013_G")).text_zh.contains("友方随从"));
}

#[test]
fn tickatus_activation_costs_3() {
    let mut g = game(3);
    set_board(&mut g, 0, &[TICKATUS]);
    g.players[0].gold = 2;
    assert!(g.apply(0, Action::Activate(0)).is_err());
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    assert_eq!(g.players[0].gold, 7);
    assert!(db().get(cid(TICKATUS)).text_zh.contains("发动（3）"));
}

#[test]
fn murozond_is_8_8() {
    let d = db().get(cid(MUROZOND));
    assert_eq!((d.atk, d.hp), (8, 8));
    let g = db().get(cid("PREVIEW_225_G"));
    assert_eq!((g.atk, g.hp), (16, 16));
}

#[test]
fn the_last_one_standing_is_back_in_the_tier_7_pool() {
    assert!(db().get(cid(LAST_ONE)).pools.tier7);
    assert_eq!(db().iter().filter(|c| c.pools.tier7).count(), 12);
    let last = cid(LAST_ONE);
    let mut seen = false;
    for seed in 0..40 {
        let mut g = game(seed);
        assert!(g.universe.contains(&last), "seed {seed}");
        assert_eq!(g.pool.get(last), 5);
        let pick = g.with_recruit(0, |c| c.random_minion(|d| d.pools.tier7));
        seen |= pick == Some(last);
    }
    assert!(seen, "a random Tier 7 minion can be The Last One Standing");
}
