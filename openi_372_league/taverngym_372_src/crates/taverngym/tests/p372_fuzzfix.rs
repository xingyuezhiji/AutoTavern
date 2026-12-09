//! Patch 37.2 fuzz findings (p372-fuzzfix).

mod common;
use common::*;

const DREAM_INQUISITOR: &str = "BG32_892"; // a Tavern spell cast deals 1 damage to your hero
const UNTAMED_SORCERY: &str = "BG28_Reward_514"; // start of turn: cast 5 random Tavern spells

/// fuzz372 tw seed 6015855: a hero died in the recruit phase, the combat round it started
/// ran on into the next turn, and a start-of-turn effect (Dream Inquisitor + spells cast by
/// Yogg-Tastic Pastry) took another hero below 0 Health; nobody eliminated it.
#[test]
fn a_hero_killed_at_the_start_of_the_next_turn_is_eliminated_too() {
    let mut g = game(6015855);
    set_board(&mut g, 2, &[DREAM_INQUISITOR]);
    g.players[2].rewards.push(cid(UNTAMED_SORCERY));
    g.players[2].health = 1;
    g.players[2].armor = 0;
    for p in 1..8 {
        g.apply(p, Action::EndTurn).unwrap();
    }
    let turn = g.turn;
    // The last seat dies in its recruit phase (Lich Baz'hial's power): the round is fought.
    g.players[0].health = 2;
    g.players[0].armor = 0;
    g.players[0].gold = 10;
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_049"));
    g.apply(0, Action::HeroPower(0)).unwrap();
    if !g.players[0].pending.is_empty() {
        g.apply(0, Action::Choose(0)).unwrap();
    }
    assert!(!g.players[0].alive);
    assert_eq!(g.turn, turn + 1, "the round was fought and the next turn began");
    assert!(g.players[2].health <= 0, "Untamed Sorcery's spells hurt p2 through Dream Inquisitor");
    assert!(!g.players[2].alive, "eliminated at once");
    assert!(taverngym::invariants::check(&g).is_empty(), "{:?}", taverngym::invariants::check(&g));
}

/// fuzz372 exp seed 5065997: in combat, Monstrous Macaw with Macaw Portrait triggered a
/// Battlecry that cast random Tavern spells; Robust Evolution transformed a minion of the
/// combat board and took a pool copy for the new minion, lost with the combat board after the
/// fight (pool 1518 != 1519, Bristleback Bully).
#[test]
fn robust_evolution_in_combat_leaves_the_pool_alone() {
    const ROBUST_EVOLUTION: &str = "BG30_804";
    let mut g = game(5065997);
    set_board(&mut g, 0, &["BG_ICC_026t"]);
    set_board(&mut g, 1, &["BG_ICC_026t"]);
    let before = g.pool.counts.clone();
    {
        let mut c = combat_ctx(&mut g);
        let t = c.boards[0][0].eid;
        c.cast_spell(0, cid(ROBUST_EVOLUTION), 0, t, 0);
        assert_ne!(c.boards[0][0].card, cid("BG_ICC_026t"), "transformed");
        assert_eq!(c.boards[0][0].eid, t);
    }
    assert!(g.pool.counts == before, "a combat-only minion takes no pool copy");
    // In the Tavern the new minion takes its copy as before.
    let t = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.cast_spell(0, cid(ROBUST_EVOLUTION), 0, t, 0));
    let m = &g.players[0].board[0];
    assert_eq!(m.pool_copies, 1);
    assert_eq!(i32::from(g.pool.get(m.card)) + 1, before[m.card.idx()]);
}

/// fuzz372 twab seeds 5053403 / 5053528 (at 004d7ae, eps 15): a Quest completed by Turn 3 gave
/// Quaint Boutique, whose "at the start of your next turn ... choose a Lesser Trinket to buy"
/// came on Turn 4. A card effect, not a broken rule: the "no trinket before Turn 5" invariant
/// lets the Boutique Rewards through (as the paid-offer check already did).
#[test]
fn a_boutique_reward_may_bring_a_trinket_before_turn_5() {
    let has_early = |g: &Game| {
        taverngym::invariants::check(g)
            .iter()
            .any(|x| x.contains("trinket before turn 5"))
    };
    for reward in ["BG33_Reward_014", "BG33_Reward_015"] {
        let mut g = game(5053403);
        g.turn = 4;
        g.players[0].trinkets.push(cid("BG30_MagicItem_434"));
        assert!(has_early(&g), "no Boutique: still a violation");
        g.players[0].rewards.push(cid(reward));
        assert!(!has_early(&g), "{reward}: allowed");
    }
}
