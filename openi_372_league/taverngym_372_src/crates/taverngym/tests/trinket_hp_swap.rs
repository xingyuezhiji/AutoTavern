//! User ruling 11-25: the trinket chosen through Marin's / Buttons' Hero Power sits in the Hero
//! Power: when that power is replaced, the trinket goes with it (its ongoing effect stops;
//! what it already did stays). Trinkets from other sources stay.

mod common;
use common::*;
use taverngym::content::grant_trinket;

const MARIN: &str = "BG30_HERO_304p";
const BUTTONS: &str = "BG32_HERO_002p";
const GAUNTLET: &str = "BG30_MagicItem_841"; // Tavern minions have +3/+3
const PENDANT: &str = "BG30_MagicItem_541"; // Tavern minions have +2/+2
const TIP_JAR: &str = "BG30_MagicItem_996"; // gain 4 Gold, max Gold +4
const BOAR: &str = "BG30_MagicItem_988t"; // 5 Blood Gems; Blood Gems give an extra +3/+3
const BLOOD_GEM: &str = "BG20_GEM";

fn ids(g: &Game) -> Vec<String> {
    g.players[0].trinkets.iter().map(|t| db().get(*t).id.clone()).collect()
}

/// A game with `power` on turn `turn` and its extra trinket offer on top, turned into `pick`.
fn at_offer(power: &str, turn: u32, seed: u64, pick: &str) -> Game {
    let mut g = game(seed);
    g.players[0].powers.clear();
    g.set_hero_power(0, 0, cid(power));
    while g.turn < turn {
        for p in 0..8 {
            g.players[p].pending.clear();
        }
        end_turn_all(&mut g);
    }
    let top = g.players[0].pending.len().checked_sub(1).expect("an offer");
    match &mut g.players[0].pending[top] {
        Pending::Trinket { options, .. } => *options = vec![cid(pick)],
        other => panic!("not a trinket offer: {other:?}"),
    }
    g.players[0].gold = 50;
    g
}

fn swap_power(g: &mut Game) {
    g.players[0].pending.clear();
    give(g, 0, "EBG_Spell_037");
    play_last(g, 0);
    assert!(matches!(g.players[0].pending.last(), Some(Pending::HeroPowerChoice { .. })));
    g.apply(0, Action::Choose(0)).unwrap();
}

fn shop_atk(g: &Game) -> Vec<i32> {
    g.players[0]
        .shop
        .iter()
        .filter_map(|s| s.item.as_minion().map(|m| m.atk))
        .collect()
}

#[test]
fn marin_trinket_goes_with_her_power_and_its_aura_stops() {
    let mut g = at_offer(MARIN, 5, 501, GAUNTLET);
    g.apply(0, Action::Choose(0)).unwrap();
    g.with_recruit(0, |c| grant_trinket(c, 0, cid(PENDANT)));
    assert_eq!(ids(&g), vec![GAUNTLET, PENDANT]);
    assert_eq!(g.players[0].stats.tavern_atk, 5);
    let before = shop_atk(&g);
    swap_power(&mut g);
    assert_ne!(db().get(g.players[0].powers[0].card).id, MARIN);
    assert_eq!(ids(&g), vec![PENDANT], "only the trinket from Marin's power goes");
    assert_eq!(g.players[0].stats.tavern_atk, 2);
    assert_eq!(g.players[0].stats.tavern_hp, 2);
    let after = shop_atk(&g);
    assert_eq!(after.len(), before.len());
    for (a, b) in after.iter().zip(&before) {
        assert_eq!(*a, b - 3, "Tavern minions lose the Gauntlet's +3");
    }
}

#[test]
fn marin_one_shot_results_stay() {
    let mut g = at_offer(MARIN, 5, 503, TIP_JAR);
    g.apply(0, Action::Choose(0)).unwrap();
    let bonus = g.players[0].max_gold_bonus;
    assert!(bonus >= 4);
    swap_power(&mut g);
    assert!(ids(&g).is_empty());
    assert_eq!(g.players[0].max_gold_bonus, bonus, "the max Gold already gained stays");
}

#[test]
fn buttons_trinket_goes_with_his_power() {
    let mut g = at_offer(BUTTONS, 8, 502, BOAR);
    g.apply(0, Action::Choose(0)).unwrap();
    let gems = |g: &Game| {
        g.players[0]
            .hand
            .iter()
            .filter(|h| matches!(h.item, Item::Spell { card, .. } if db().get(card).id == BLOOD_GEM))
            .count()
    };
    assert_eq!(gems(&g), 5);
    let (a0, h0) = (g.players[0].stats.gem_atk, g.players[0].stats.gem_hp);
    swap_power(&mut g);
    assert!(ids(&g).is_empty());
    assert_eq!(g.players[0].stats.gem_atk, a0 - 3);
    assert_eq!(g.players[0].stats.gem_hp, h0 - 3);
    assert_eq!(gems(&g), 5, "the Blood Gems already got stay");
}

#[test]
fn power_replaced_before_the_offer_removes_nothing() {
    let mut g = game(504);
    g.players[0].powers.clear();
    g.set_hero_power(0, 0, cid(MARIN));
    g.with_recruit(0, |c| grant_trinket(c, 0, cid(PENDANT)));
    swap_power(&mut g);
    assert_eq!(ids(&g), vec![PENDANT]);
    assert_eq!(g.players[0].stats.tavern_atk, 2);
}
