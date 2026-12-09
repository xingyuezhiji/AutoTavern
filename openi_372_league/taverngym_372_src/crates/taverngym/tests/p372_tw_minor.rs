//! Tests of the patch 37.2 package `p372_tw_minor` (one test per card at least).

mod common;
#[allow(unused_imports)]
use common::*;

use taverngym::cards::{CardDef, CardKind};
use taverngym::types::Mech;

const AMALGAM: &str = "PREVIEW_106";
const ASSISTANT: &str = "PREVIEW_107";
const AVALANCHE: &str = "PREVIEW_108";
const BREAKOUT: &str = "PREVIEW_109";
const TRAINER: &str = "PREVIEW_110";
const CONTORTIONIST: &str = "PREVIEW_111";
const CUB: &str = "PREVIEW_112";
const CUTLASSIER: &str = "PREVIEW_113";
const DUKE: &str = "PREVIEW_114";
const VENDOR: &str = "PREVIEW_115";
const GRAVEROBBER: &str = "PREVIEW_116";
const HOLMES: &str = "PREVIEW_117";
const MORCHIE: &str = "PREVIEW_118";
const MUSCLE: &str = "PREVIEW_119";
const MYCOLOGIST: &str = "PREVIEW_120";
const NECROMANCER: &str = "PREVIEW_121";
const OUTPOURER: &str = "PREVIEW_122";
const PICKY: &str = "PREVIEW_123";
const PIGGY: &str = "PREVIEW_124";
const PROPHET: &str = "PREVIEW_125";
const RECYCLEBOT: &str = "PREVIEW_126";
const REFLECTOR: &str = "PREVIEW_127";
const REVERBER: &str = "PREVIEW_128";
const ROT: &str = "PREVIEW_129";
const RYLAK: &str = "PREVIEW_130";
const SCRAPSMITH: &str = "PREVIEW_131";
const SOLDIER: &str = "PREVIEW_132";
const SCOUT: &str = "PREVIEW_133";
const TELESCOPE: &str = "PREVIEW_134";
const TRAVERSER: &str = "PREVIEW_135";
const TUMOR: &str = "PREVIEW_136";
const WILLBREAKER: &str = "PREVIEW_137";

const BANANA: &str = "BG28_897";
const LOCKBOX: &str = "BG36_520t";
const SATELLITE: &str = "BG31_171t";
const APPRENTICE: &str = "BG33_890t";
const ECHOING_ROAR: &str = "BG28_814";
const BLESSING: &str = "PREVIEW_069";

fn eid(g: &Game, p: PlayerId, i: usize) -> u32 {
    g.players[p].board[i].eid
}

fn hand_cards(g: &Game, p: PlayerId) -> Vec<CardId> {
    g.players[p].hand.iter().map(|h| h.item.card()).collect()
}

/// A pool minion (normal form, Tier <= `tier`) without Battlecry, Magnetic or Deathrattle that
/// satisfies `f`.
fn plain_minion(g: &Game, tier: u8, f: impl Fn(&CardDef) -> bool) -> String {
    g.universe
        .iter()
        .map(|c| db().get(*c))
        .find(|d| {
            d.kind == CardKind::Minion
                && d.pools.minion
                && d.normal.is_none()
                && d.tier <= tier
                && !d.mech.has(Mech::BATTLECRY)
                && !d.mech.has(Mech::DEATHRATTLE)
                && !d.kw.has(Kw::MAGNETIC)
                && !d.kw.has(Kw::REBORN)
                && f(d)
        })
        .map(|d| d.id.clone())
        .expect("no such pool minion")
}

/// Activate the board minion at `idx`, aiming at `target` when the effect asks for one.
fn activate(g: &mut Game, p: PlayerId, idx: usize, target: Option<u32>) {
    g.apply(p, Action::Activate(idx)).unwrap();
    if let Some(t) = target {
        let Some(Pending::Target { options, .. }) = g.players[p].pending.last() else {
            panic!("expected a target choice")
        };
        let i = options
            .iter()
            .position(|e| *e == t)
            .expect("target offered");
        g.apply(p, Action::Choose(i)).unwrap();
    }
}

fn discover_options(g: &Game, p: PlayerId) -> Vec<Item> {
    match g.players[p].pending.last() {
        Some(Pending::Discover { options, .. }) => options.clone(),
        other => panic!("expected a Discover, got {other:?}"),
    }
}

#[test]
fn power_of_spells_make_a_second_hero_power() {
    let cases = [
        ("PREVIEW_101", "BG32_HERO_002p"), // Growing Collection
        ("PREVIEW_102", "BG34_HERO_002p"), // Double Time
        ("PREVIEW_103", "BG34_HERO_000p"), // Alternate Timeline
        ("PREVIEW_104", "BG28_HERO_400p"), // Lucky Roll
        ("PREVIEW_105", "BG31_HERO_005p"), // Cloning Gallery
    ];
    for (spell, hp) in cases {
        let mut g = game(1);
        g.players[0].pending.clear();
        g.with_recruit(0, |c| c.cast_spell(0, cid(spell), 0, 0, 0));
        assert_eq!(g.players[0].powers.len(), 2, "{spell}");
        assert_eq!(g.players[0].powers[1].card, cid(hp), "{spell}");
        assert_eq!(g.players[0].powers[0].card, cid("TB_BaconShop_HP_035"));
    }
}

#[test]
fn piggy_bank_bought_in_the_timewarp_gives_the_piggy_bank_hero_power() {
    // User 11-24: Timewarped Piggy Bank gives the 'Piggy Bank' Hero Power (gain 2 Gold, +1 each
    // turn, once per game) as the second one, like the Power of X cards; it is not cast for Gold.
    let mut g = game(2);
    g.turn = 6;
    g.players[0].pending.clear();
    g.players[0].gold = 0;
    let item = Item::Spell {
        card: cid(PIGGY),
        data: 0,
    };
    g.players[0].pending.push(Pending::Timewarp {
        options: vec![(item, 1)],
        chronum: 1,
        major: false,
    });
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].gold, 0, "no Gold on the purchase");
    assert!(
        g.players[0]
            .hand
            .iter()
            .all(|h| h.item.card() != cid(PIGGY))
    );
    assert_eq!(g.players[0].powers.len(), 2);
    assert_eq!(g.players[0].powers[0].card, cid("TB_BaconShop_HP_035"));
    assert_eq!(g.players[0].powers[1].card, cid("TB_BaconShop_HP_076"));
    // The power: 1 + the turn (7 on Turn 6), once per game.
    g.apply(0, Action::HeroPower(1)).unwrap();
    assert_eq!(g.players[0].gold, 7);
    assert!(!g.can_hero_power(0, 1));
}

#[test]
fn telescope_discovers_gifted_minions_of_the_most_common_type() {
    let mut g = game(3);
    g.turn = 8;
    g.players[0].tier = 4;
    let beast = plain_minion(&g, 3, |d| d.races == Races::BEAST);
    set_board(&mut g, 0, &[&beast, &beast]);
    give(&mut g, 0, TELESCOPE);
    play_last(&mut g, 0);
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in &opts {
        let m = o.as_minion().unwrap();
        assert!(m.races.intersects(Races::BEAST), "{}", m.name());
        assert!(m.tier <= 4);
        assert!(!m.attached.is_empty(), "{} has no Dark Gift", m.name());
    }
}

#[test]
fn amalgam_discovers_a_minion_of_the_chosen_type() {
    let mut g = game(4);
    g.players[0].gold = 5;
    let typed = plain_minion(&g, 1, |d| !d.races.is_none());
    let race = db().get(cid(&typed)).races;
    set_board(&mut g, 0, &[AMALGAM, &typed]);
    let t = eid(&g, 0, 1);
    activate(&mut g, 0, 0, Some(t));
    assert_eq!(g.players[0].gold, 4);
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in &opts {
        assert!(o.as_minion().unwrap().races.intersects(race));
    }
}

#[test]
fn assistant_adds_fodder_on_battlecry_and_rally() {
    let mut g = game(5);
    give(&mut g, 0, ASSISTANT);
    play_last(&mut g, 0);
    assert_eq!(g.players[0].fodder_queue, vec![1, 1, 1]);
    set_board(&mut g, 1, &[CUB]);
    let (a, t) = (eid(&g, 0, 0), eid(&g, 1, 0));
    {
        let mut c = combat_ctx(&mut g);
        c.trigger_rally(0, a, t);
    }
    assert_eq!(g.players[0].fodder_queue, vec![2, 2, 2]);
}

#[test]
fn avalanche_caller_sells_a_minion_and_takes_its_stats_and_keywords() {
    let mut g = game(6);
    // Only a friendly Elemental can be sold (Dune Dweller), not the Skeleton.
    let body = "BG31_815".to_string();
    set_board(&mut g, 0, &[AVALANCHE, &body, "BG_ICC_026t"]);
    {
        let m = &mut g.players[0].board[1];
        m.atk = 5;
        m.hp = 7;
        m.max_hp = 7;
        m.give(Kw::TAUNT);
        m.give(Kw::DIVINE_SHIELD);
    }
    let gold = g.players[0].gold;
    let t = eid(&g, 0, 1);
    g.apply(0, Action::Activate(0)).unwrap();
    let Some(Pending::Target { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a target choice")
    };
    assert_eq!(options, &vec![t], "only the Elemental");
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].board.len(), 2);
    assert_eq!(g.players[0].gold, gold + 1);
    assert_eq!(stats(&g, 0)[0], (4 + 5, 6 + 7));
    let m = &g.players[0].board[0];
    assert!(m.kw.has(Kw::TAUNT) && m.kw.has(Kw::DIVINE_SHIELD));
}

#[test]
fn breakout_gets_a_lockbox_then_hastens_it() {
    let mut g = game(7);
    give(&mut g, 0, BREAKOUT);
    play_last(&mut g, 0);
    let lockbox = |g: &Game| {
        g.players[0].hand.iter().find_map(|h| match h.item {
            Item::Spell { card, data } if card == cid(LOCKBOX) => Some(data),
            _ => None,
        })
    };
    assert_eq!(lockbox(&g), Some(5));
    // Deathrattle: one turn sooner.
    let b = eid(&g, 0, 0);
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(b);
        c.resolve_deaths();
    }
    assert_eq!(lockbox(&g), Some(4));
    // Rally: one more.
    set_board(&mut g, 1, &[CUB]);
    let (b, t) = (eid(&g, 0, 0), eid(&g, 1, 0));
    {
        let mut c = combat_ctx(&mut g);
        c.trigger_rally(0, b, t);
    }
    assert_eq!(lockbox(&g), Some(3));
}

#[test]
fn clan_trainer_doubles_the_two_lowest_attack_minions() {
    let mut g = game(8);
    let body = plain_minion(&g, 1, |_| true);
    set_board(&mut g, 0, &[TRAINER, &body, &body, &body]);
    for (i, (a, h)) in [(1, 2), (9, 9), (2, 5)].into_iter().enumerate() {
        let m = &mut g.players[0].board[i + 1];
        m.atk = a;
        m.hp = h;
        m.max_hp = h;
    }
    g.players[0].gold = 2;
    activate(&mut g, 0, 0, None);
    assert_eq!(g.players[0].gold, 0);
    assert_eq!(stats(&g, 0), vec![(4, 4), (2, 4), (9, 9), (4, 10)]);
}

#[test]
fn contortionist_rally_improves_tavern_spells_for_the_game() {
    let mut g = game(9);
    set_board(&mut g, 0, &[CONTORTIONIST]);
    set_board(&mut g, 1, &[CUB]);
    let (a, t) = (eid(&g, 0, 0), eid(&g, 1, 0));
    {
        let mut c = combat_ctx(&mut g);
        c.trigger_rally(0, a, t);
    }
    assert_eq!(g.players[0].stats.spell_atk, 1);
    assert_eq!(g.players[0].stats.spell_hp, 1);
    // A Banana now gives +3/+3.
    give(&mut g, 0, BANANA);
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0)[0], (3 + 3, 5 + 3));
}

#[test]
fn cub_deathrattle_gets_goldrinns_blessing() {
    let mut g = game(10);
    set_board(&mut g, 0, &[CUB, "PREVIEW_112_G"]);
    let (a, b) = (eid(&g, 0, 0), eid(&g, 0, 1));
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(a);
        c.destroy(b);
        c.resolve_deaths();
    }
    let n = hand_cards(&g, 0)
        .iter()
        .filter(|c| **c == cid(BLESSING))
        .count();
    assert_eq!(n, 3);
}

#[test]
fn cutlassier_mission_after_fifteen_cards() {
    let mut g = game(11);
    set_board(&mut g, 0, &[CUTLASSIER]);
    for i in 0..16 {
        if g.players[0].hand.len() >= 9 {
            g.players[0].hand.clear();
        }
        give(&mut g, 0, BANANA);
        if i == 13 {
            assert_eq!(g.players[0].stats.spell_atk, 0);
        }
    }
    assert_eq!(g.players[0].board[0].counter, 15);
    assert_eq!(g.players[0].stats.spell_atk, 5);
    assert_eq!(g.players[0].stats.spell_hp, 5);
}

#[test]
fn duke_grows_with_each_discarded_card_wherever_it_is() {
    let mut g = game(12);
    set_board(&mut g, 0, &[DUKE]);
    give(&mut g, 0, DUKE);
    let a = give(&mut g, 0, BANANA);
    let b = give(&mut g, 0, BANANA);
    g.with_recruit(0, |c| {
        taverngym::recruit::discard_card(c, 0, a);
        taverngym::recruit::discard_card(c, 0, b);
    });
    assert_eq!(stats(&g, 0)[0], (4 + 8, 4 + 8));
    let held = g.players[0].hand[0].item.as_minion().unwrap();
    assert_eq!((held.atk, held.hp), (12, 12));
}

#[test]
fn fruit_vendor_gets_three_bananas() {
    let mut g = game(13);
    set_board(&mut g, 0, &[VENDOR]);
    activate(&mut g, 0, 0, None);
    assert_eq!(hand_cards(&g, 0), vec![cid(BANANA); 3]);
}

#[test]
fn graverobber_destroys_a_minion_and_summons_it_on_death_until_next_turn() {
    let mut g = game(14);
    let body = plain_minion(&g, 1, |d| d.id != "BG32_236"); // not the always-Golden Laureate
    set_board(&mut g, 0, &[GRAVEROBBER, &body]);
    g.players[0].board[1].atk = 11;
    let t = eid(&g, 0, 1);
    activate(&mut g, 0, 0, Some(t));
    assert_eq!(g.players[0].board.len(), 1);
    assert_eq!(g.players[0].stats.tw_graves.len(), 1);
    let gr = eid(&g, 0, 0);
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(gr);
        c.resolve_deaths();
        assert_eq!(c.boards[0].len(), 1);
        assert_eq!(c.boards[0][0].card, cid(&body));
        assert_eq!(c.boards[0][0].atk, 11);
    }
    // The Deathrattle is gone at the start of the next turn.
    end_turn_all(&mut g);
    assert!(g.players[0].stats.tw_graves.is_empty());
}

#[test]
fn holmes_right_guess_copies_the_minion_wrong_guess_gets_nothing() {
    for right in [true, false] {
        let mut g = game(15);
        set_board(&mut g, 0, &[HOLMES]);
        // (Not Aureate Laureate, which is always Golden.)
        let body = plain_minion(&g, 1, |d| !d.races.is_none() && d.id != "BG32_236");
        let mut theirs = minion(&mut g, 1, &body);
        theirs.atk = 20;
        g.players[1].seen_board = vec![theirs];
        g.players[1].tier = 3;
        g.players[0].next_opponent = Some(1);
        activate(&mut g, 0, 0, None);
        let opts = discover_options(&g, 0);
        assert_eq!(opts.len(), 2);
        let names: Vec<String> = opts.iter().map(|o| db().get(o.card()).id.clone()).collect();
        let i = opts
            .iter()
            .position(|o| o.card() == cid(&body))
            .unwrap_or_else(|| panic!("{body} not in {names:?}"));
        g.apply(0, Action::Choose(if right { i } else { 1 - i }))
            .unwrap();
        let hand = &g.players[0].hand;
        if right {
            assert_eq!(hand.len(), 1);
            let m = hand[0].item.as_minion().unwrap();
            assert_eq!((m.card, m.atk), (cid(&body), 20));
        } else {
            assert!(hand.is_empty());
        }
    }
}

#[test]
fn morchie_discovers_two_cost_minor_timewarp_minions() {
    let mut g = game(16);
    g.turn = 6;
    set_board(&mut g, 0, &[MORCHIE]);
    g.players[0].gold = 4;
    activate(&mut g, 0, 0, None);
    assert_eq!(g.players[0].gold, 0);
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in &opts {
        let d = db().get(o.card());
        assert!(d.pools.timewarp && d.tier == 3 && d.cost == 2, "{}", d.name);
        assert_eq!(d.kind, CardKind::Minion);
    }
}

#[test]
fn muscle_o_tron_doubles_after_three_mechs() {
    let mut g = game(17);
    set_board(&mut g, 0, &[MUSCLE]);
    // Its type is not in the data yet: a Mech host is needed to Magnetize.
    g.players[0].board[0].races = Races::MECH;
    for i in 0..3 {
        give(&mut g, 0, SATELLITE);
        let before = stats(&g, 0)[0];
        let hand = g.players[0].hand.len() - 1;
        g.apply(0, Action::Magnetize { hand, board: 0 }).unwrap();
        let after = stats(&g, 0)[0];
        if i < 2 {
            assert_eq!(after, (before.0 + 6, before.1 + 6));
        } else {
            assert_eq!(after, (2 * (before.0 + 6), 2 * (before.1 + 6)));
        }
    }
    assert_eq!(g.players[0].board[0].counter, 3);
}

#[test]
fn mycologist_discovers_a_spell_and_a_murloc_taught_it() {
    let mut g = game(18);
    set_board(&mut g, 0, &[MYCOLOGIST]);
    g.players[0].gold = 1;
    activate(&mut g, 0, 0, None);
    let opts = discover_options(&g, 0);
    let spell = opts[0].card();
    g.apply(0, Action::Choose(0)).unwrap();
    let hand = &g.players[0].hand;
    assert_eq!(hand.len(), 2);
    let murloc = hand
        .iter()
        .find_map(|h| h.item.as_minion())
        .expect("a Murloc");
    assert_eq!(murloc.card, cid(APPRENTICE));
    assert_eq!(murloc.counter, spell.0 as i32 + 1);
    assert!(hand.iter().any(|h| h.item.card() == spell));
}

#[test]
fn necromancer_discards_to_give_the_left_most_aberration_reborn() {
    let mut g = game(19);
    let ab = plain_minion(&g, 6, |d| d.races.intersects(Races::ABERRATION));
    // The Necromancer is an Aberration itself (types table, 11-23): it stands on the right.
    set_board(&mut g, 0, &[&ab, &ab, NECROMANCER]);
    let h = give(&mut g, 0, BANANA);
    g.apply(0, Action::Activate(2)).unwrap();
    let Some(Pending::Target { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a hand choice")
    };
    let i = options.iter().position(|e| *e == h).unwrap();
    g.apply(0, Action::Choose(i)).unwrap();
    assert!(g.players[0].hand.is_empty());
    assert_eq!(g.players[0].stats.cards_discarded, 1);
    assert!(g.players[0].board[0].kw.has(Kw::REBORN));
    assert!(!g.players[0].board[1].kw.has(Kw::REBORN));
}

#[test]
fn outpourer_casts_an_invocation_on_played_elementals() {
    let mut g = game(20);
    set_board(&mut g, 0, &[OUTPOURER]);
    let body = plain_minion(&g, 6, |_| true);
    // An Elemental (the type is set on the hand card: the lobby may have none).
    give(&mut g, 0, &body);
    let (a, h) = {
        let m = g.players[0].hand[0].item.as_minion_mut().unwrap();
        m.races = Races::ELEMENTAL;
        (m.atk, m.max_hp)
    };
    play_last(&mut g, 0);
    let m = &g.players[0].board[1];
    // Earth +3/+3 is the smallest Invocation.
    assert!(
        m.atk >= a + 3 && m.max_hp >= h + 3,
        "{} {}",
        m.atk,
        m.max_hp
    );
    assert_eq!(g.players[0].stats.tavern_spells_cast, 1);
    // Not for a non-Elemental.
    give(&mut g, 0, &body);
    g.players[0].hand[0].item.as_minion_mut().unwrap().races = Races::NONE;
    play_last(&mut g, 0);
    assert_eq!(g.players[0].stats.tavern_spells_cast, 1);
}

#[test]
fn picky_eater_consumes_a_tavern_minion_with_its_keywords() {
    let mut g = game(21);
    set_board(&mut g, 0, &[PICKY]);
    let slot = g.players[0]
        .shop
        .iter_mut()
        .find(|s| s.item.as_minion().is_some())
        .unwrap();
    let sid = slot.sid;
    let (a, h) = {
        let m = slot.item.as_minion_mut().unwrap();
        m.give(Kw::WINDFURY);
        (m.atk, m.max_hp)
    };
    activate(&mut g, 0, 0, Some(sid));
    assert!(g.players[0].shop.iter().all(|s| s.sid != sid));
    assert_eq!(stats(&g, 0)[0], (3 + a, 3 + h));
    assert!(g.players[0].board[0].kw.has(Kw::WINDFURY));
}

#[test]
fn prophet_gets_a_gem_and_plays_one_on_itself_after_a_quilboar() {
    let mut g = game(22);
    set_board(&mut g, 0, &[PROPHET]);
    let body = plain_minion(&g, 6, |_| true);
    give(&mut g, 0, &body);
    g.players[0].hand[0].item.as_minion_mut().unwrap().races = Races::QUILBOAR;
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (5, 9));
    assert_eq!(hand_cards(&g, 0), vec![cid("BG20_GEM")]);
}

#[test]
fn recyclebot_sold_gives_a_satellite_with_its_stats_and_keywords() {
    let mut g = game(23);
    set_board(&mut g, 0, &[RECYCLEBOT]);
    g.players[0].board[0].give(Kw::TAUNT);
    g.players[0].board[0].atk = 9;
    g.apply(0, Action::Sell(0)).unwrap();
    let m = g.players[0].hand[0].item.as_minion().unwrap();
    assert_eq!(m.card, cid(SATELLITE));
    assert_eq!((m.atk, m.max_hp), (9, 10));
    assert!(m.kw.has(Kw::TAUNT) && m.kw.has(Kw::MAGNETIC));
}

#[test]
fn reflector_recasts_on_the_minion_to_the_left() {
    let mut g = game(24);
    let body = plain_minion(&g, 1, |_| true);
    set_board(&mut g, 0, &[&body, &body, REFLECTOR]);
    let base = stats(&g, 0);
    give(&mut g, 0, BANANA);
    cast_on(&mut g, 0, 1);
    let s = stats(&g, 0);
    assert_eq!(s[1], (base[1].0 + 2, base[1].1 + 2));
    assert_eq!(s[0], (base[0].0 + 2, base[0].1 + 2));
    assert_eq!(s[2], base[2]);
    // Its cast is not yours.
    assert_eq!(g.players[0].stats.tavern_spells_cast, 1);
    // Nothing left of the left-most minion.
    give(&mut g, 0, BANANA);
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0)[1], s[1]);
}

#[test]
fn reverber_drake_casts_echoing_roar_on_itself_and_another() {
    let mut g = game(25);
    let body = plain_minion(&g, 1, |_| true);
    set_board(&mut g, 0, &[REVERBER, &body]);
    let t = eid(&g, 0, 1);
    activate(&mut g, 0, 0, Some(t));
    let roar = cid(ECHOING_ROAR);
    assert!(g.players[0].board[0].attached.contains(&roar));
    assert!(g.players[0].board[1].attached.contains(&roar));
    assert_eq!(g.players[0].stats.tavern_spells_cast, 2);
}

#[test]
fn rot_reacts_twice_per_turn_to_spells_cast_on_it() {
    let mut g = game(26);
    set_board(&mut g, 0, &[ROT]);
    for _ in 0..3 {
        give(&mut g, 0, BANANA);
        cast_on(&mut g, 0, 0);
    }
    assert_eq!(stats(&g, 0)[0], (5 + 6, 6 + 6));
    assert_eq!(g.players[0].board[0].counter, 2);
    end_turn_all(&mut g);
    assert_eq!(g.players[0].board[0].counter, 0);
}

#[test]
fn rylak_deathrattle_triggers_the_adjacent_battlecries() {
    let mut g = game(27);
    set_board(&mut g, 0, &[BREAKOUT, RYLAK, BREAKOUT]);
    let r = eid(&g, 0, 1);
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(r);
        c.resolve_deaths();
    }
    // First Battlecry: a Lockbox; second: it opens a turn sooner.
    let boxes: Vec<i32> = g.players[0]
        .hand
        .iter()
        .filter_map(|h| match h.item {
            Item::Spell { card, data } if card == cid(LOCKBOX) => Some(data),
            _ => None,
        })
        .collect();
    assert_eq!(boxes, vec![4]);
}

#[test]
fn scrapsmith_gets_a_keyword_blood_gem() {
    let mut g = game(28);
    give(&mut g, 0, SCRAPSMITH);
    play_last(&mut g, 0);
    let gems = ["BG20_GEM_Taunt", "BG20_GEM_DivineShield", "BG20_GEM_Reborn"].map(cid);
    let hand = hand_cards(&g, 0);
    assert_eq!(hand.len(), 1);
    assert!(gems.contains(&hand[0]));
    let s = eid(&g, 0, 0);
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(s);
        c.resolve_deaths();
    }
    assert_eq!(hand_cards(&g, 0).len(), 2);
}

#[test]
fn soldier_gives_its_stat_gains_to_the_deity() {
    let mut g = game(29);
    set_board(&mut g, 0, &[SOLDIER]);
    let deity = |g: &Game| {
        let d = g.players[0].deity.as_ref().expect("a Deity");
        (d.atk, d.hp)
    };
    let before = deity(&g);
    give(&mut g, 0, BANANA);
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0)[0], (6, 8));
    assert_eq!(deity(&g), (before.0 + 2, before.1 + 2));
}

#[test]
fn sr_scout_sold_discovers_a_gifted_minion_of_its_tier() {
    let mut g = game(30);
    g.turn = 8;
    set_board(&mut g, 0, &[SCOUT]);
    g.players[0].board[0].counter = 1;
    g.apply(0, Action::Sell(0)).unwrap();
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in &opts {
        let m = o.as_minion().unwrap();
        assert_eq!(m.tier, 4, "{}", m.name());
        assert!(!m.attached.is_empty());
    }
    // user 11-27: it goes up 2 Tiers a turn, Tier 6 at most.
    let mut g = game(30);
    g.turn = 8;
    set_board(&mut g, 0, &[SCOUT]);
    g.players[0].board[0].counter = 3;
    g.apply(0, Action::Sell(0)).unwrap();
    for o in &discover_options(&g, 0) {
        assert_eq!(o.as_minion().unwrap().tier, 6);
    }
    // It improves at the start of each turn on the board.
    let mut g = game(30);
    set_board(&mut g, 0, &[SCOUT]);
    end_turn_all(&mut g);
    assert_eq!(g.players[0].board[0].counter, 1);
}

#[test]
fn traverser_gets_a_chromadrake_and_triggers_its_battlecry() {
    let mut g = game(31);
    set_board(&mut g, 0, &[TRAVERSER]);
    end_turn_all(&mut g);
    let drakes = [
        "BG34_634t",
        "BG34_635t",
        "BG34_636t",
        "BG34_637t",
        "BG34_638t",
    ]
    .map(cid);
    let hand = hand_cards(&g, 0);
    assert!(hand.iter().any(|c| drakes.contains(c)), "{hand:?}");
    assert!(g.players[0].stats.battlecries_triggered >= 1);
}

#[test]
fn tumor_gains_the_stats_and_keywords_of_discarded_minions() {
    let mut g = game(32);
    set_board(&mut g, 0, &[TUMOR]);
    let body = plain_minion(&g, 1, |_| true);
    let h = give(&mut g, 0, &body);
    let (a, hp) = {
        let m = g.players[0].hand[0].item.as_minion_mut().unwrap();
        m.give(Kw::VENOMOUS);
        (m.atk, m.max_hp)
    };
    g.with_recruit(0, |c| {
        taverngym::recruit::discard_card(c, 0, h);
    });
    assert_eq!(stats(&g, 0)[0], (2 + a, 8 + hp));
    assert!(g.players[0].board[0].kw.has(Kw::VENOMOUS));
    // A discarded spell gives nothing.
    let s = give(&mut g, 0, BANANA);
    g.with_recruit(0, |c| {
        taverngym::recruit::discard_card(c, 0, s);
    });
    assert_eq!(stats(&g, 0)[0], (2 + a, 8 + hp));
}

#[test]
fn willbreaker_gets_three_linked_spells() {
    let mut g = game(33);
    set_board(&mut g, 0, &[WILLBREAKER]);
    g.players[0].gold = 1;
    activate(&mut g, 0, 0, None);
    let hand = &g.players[0].hand;
    assert_eq!(hand.len(), 3);
    let group = hand[0].group;
    assert_ne!(group, 0);
    for h in hand {
        assert_eq!(h.group, group);
        assert_eq!(h.group_left, 1);
        assert!(taverngym::content::is_tavern_spell(h.item.card()));
    }
}

// ------------------------------------------------------------------ golden versions

#[test]
fn golden_holmes_right_guess_gets_two_copies() {
    let mut g = game(15);
    set_board(&mut g, 0, &["PREVIEW_117_G"]);
    let body = plain_minion(&g, 1, |d| !d.races.is_none() && d.id != "BG32_236");
    let mut theirs = minion(&mut g, 1, &body);
    theirs.atk = 20;
    g.players[1].seen_board = vec![theirs];
    g.players[1].tier = 3;
    g.players[0].next_opponent = Some(1);
    activate(&mut g, 0, 0, None);
    let opts = discover_options(&g, 0);
    let i = opts.iter().position(|o| o.card() == cid(&body)).unwrap();
    g.apply(0, Action::Choose(i)).unwrap();
    let got: Vec<(CardId, i32)> = g.players[0]
        .hand
        .iter()
        .map(|h| h.item.as_minion().map(|m| (m.card, m.atk)).unwrap())
        .collect();
    assert_eq!(got, vec![(cid(&body), 20); 2]);
}

#[test]
fn golden_graverobber_summons_the_destroyed_minion_twice() {
    let mut g = game(14);
    let body = plain_minion(&g, 1, |d| d.id != "BG32_236");
    set_board(&mut g, 0, &["PREVIEW_116_G", &body]);
    let t = eid(&g, 0, 1);
    activate(&mut g, 0, 0, Some(t));
    let gr = eid(&g, 0, 0);
    let mut c = combat_ctx(&mut g);
    c.destroy(gr);
    c.resolve_deaths();
    let cards: Vec<CardId> = c.boards[0].iter().map(|m| m.card).collect();
    assert_eq!(cards, vec![cid(&body); 2]);
}

#[test]
fn golden_necromancer_gives_the_two_left_most_aberrations_reborn() {
    let mut g = game(19);
    let ab = plain_minion(&g, 6, |d| d.races.intersects(Races::ABERRATION));
    set_board(&mut g, 0, &[&ab, &ab, &ab, "PREVIEW_121_G"]);
    let h = give(&mut g, 0, BANANA);
    g.apply(0, Action::Activate(3)).unwrap();
    let Some(Pending::Target { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a hand choice")
    };
    let i = options.iter().position(|e| *e == h).unwrap();
    g.apply(0, Action::Choose(i)).unwrap();
    let rb: Vec<bool> = (0..3)
        .map(|i| g.players[0].board[i].kw.has(Kw::REBORN))
        .collect();
    assert_eq!(rb, vec![true, true, false]);
}

/// Answer every pending Discover in turn (first option), returning each offer.
fn take_all_discovers(g: &mut Game, p: PlayerId) -> Vec<Vec<Item>> {
    let mut offers = vec![];
    while let Some(Pending::Discover { options, .. }) = g.players[p].pending.last() {
        offers.push(options.clone());
        g.apply(p, Action::Choose(0)).unwrap();
    }
    offers
}

#[test]
fn morchie_never_discovers_itself() {
    for seed in 0..200 {
        for golden in [false, true] {
            let mut g = game(seed);
            g.turn = 6;
            let card = if golden { "PREVIEW_118_G" } else { MORCHIE };
            set_board(&mut g, 0, &[card]);
            assert_eq!(g.players[0].board[0].golden, golden);
            g.players[0].gold = 4;
            g.players[0].hand.clear();
            activate(&mut g, 0, 0, None);
            let offers = take_all_discovers(&mut g, 0);
            // Golden: two Discovers, one after the other.
            assert_eq!(offers.len(), if golden { 2 } else { 1 }, "seed {seed}");
            assert_eq!(g.players[0].hand.len(), offers.len(), "seed {seed}");
            for o in offers.iter().flatten() {
                let n = db().normal_of(o.card());
                assert_ne!(n, cid(MORCHIE), "seed {seed} golden {golden}");
            }
        }
    }
}

#[test]
fn amalgam_never_discovers_itself() {
    for seed in 0..200 {
        for golden in [false, true] {
            let mut g = game(seed);
            g.players[0].gold = 5;
            g.players[0].tier = 6;
            // Make it a lobby minion with copies left so the same-type Discover could pick it.
            g.universe.push(cid(AMALGAM));
            g.pool.put(cid(AMALGAM), 50);
            let typed = plain_minion(&g, 1, |d| !d.races.is_none() && d.id != AMALGAM);
            let card = if golden { "PREVIEW_106_G" } else { AMALGAM };
            set_board(&mut g, 0, &[card, &typed]);
            g.players[0].hand.clear();
            let t = eid(&g, 0, 1);
            activate(&mut g, 0, 0, Some(t));
            let offers = take_all_discovers(&mut g, 0);
            assert_eq!(offers.len(), if golden { 2 } else { 1 }, "seed {seed}");
            assert_eq!(g.players[0].hand.len(), offers.len(), "seed {seed}");
            for o in offers.iter().flatten() {
                assert_ne!(db().normal_of(o.card()), cid(AMALGAM), "seed {seed}");
            }
        }
    }
}

/// Timewarped Rot is an Aberration (official card art; user, 11-25): it is offered only in a
/// lobby with Aberrations, never in an Undead lobby without them.
#[test]
fn timewarped_rot_is_an_aberration_and_needs_aberrations_in_the_lobby() {
    use taverngym::content::timewarp;
    use taverngym::types::Races;
    let rot = cid(ROT);
    assert_eq!(db().get(rot).races, Races::ABERRATION);
    assert_eq!(db().get(rot).tw_types, Races::ABERRATION);
    let found = |lobby: Races, board: &[&str]| -> bool {
        let mut g = game(1);
        g.lobby_races = lobby;
        set_board(&mut g, 0, board);
        g.with_recruit(0, |c| timewarp::discover_cards(c, 0, false, 2, 100, true))
            .contains(&rot)
    };
    let base = Races::BEAST.union(Races::ELEMENTAL).union(Races::MECH);
    let undead = ["BG25_010", "BG25_010", "BG25_010"];
    let aberrations = ["BG36_308", "BG36_308", "BG36_308"];
    assert!(
        !found(base.union(Races::UNDEAD), &undead),
        "offered in an Undead lobby without Aberrations"
    );
    assert!(
        found(base.union(Races::ABERRATION), &aberrations),
        "not offered in an Aberration lobby"
    );
}
