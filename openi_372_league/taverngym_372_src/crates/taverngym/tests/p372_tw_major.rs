//! Tests of the patch 37.2 package `p372_tw_major` (one test per card at least).

mod common;
#[allow(unused_imports)]
use common::*;

use taverngym::cards::{CardDef, CardKind};
use taverngym::event::Event;
use taverngym::state::ShopSlot;
use taverngym::types::Mech;

const AMALGADON: &str = "PREVIEW_201";
const BALL: &str = "PREVIEW_202";
const GATEKEEPER: &str = "PREVIEW_203";
const BUBBLEBOT: &str = "PREVIEW_204";
const CAGE_GNAWER: &str = "PREVIEW_205";
const CLUNKER: &str = "PREVIEW_206";
const CONCIERGE: &str = "PREVIEW_207";
const CONVERTER: &str = "PREVIEW_208";
const DELIVERER: &str = "PREVIEW_209";
const ENDURER: &str = "PREVIEW_210";
const ENGINEER: &str = "PREVIEW_211";
const EYE: &str = "PREVIEW_212";
const FLAT_TUSK: &str = "PREVIEW_213";
const FUEL: &str = "PREVIEW_214";
const FUTURE_FIGHTER: &str = "PREVIEW_215";
const GEM_SMUGGLER: &str = "PREVIEW_216";
const HARDLIGHT: &str = "PREVIEW_217";
const HUHURAN: &str = "PREVIEW_218";
const KTHIR: &str = "PREVIEW_219";
const LOOTER: &str = "PREVIEW_220";
const MECHEREL: &str = "PREVIEW_221";
const MIRROR_MAGE: &str = "PREVIEW_222";
const MOSHER: &str = "PREVIEW_223";
const MOUNT: &str = "PREVIEW_224";
const MUROZOND: &str = "PREVIEW_225";
const NETHER: &str = "PREVIEW_226";
const NIGHTMARE: &str = "PREVIEW_227";
const PHALANX: &str = "PREVIEW_228";
const REPLICATOR: &str = "PREVIEW_229";
const RITE: &str = "PREVIEW_230";
const SABERCAT: &str = "PREVIEW_231";
const SANCTIFIER: &str = "PREVIEW_232";
const SERGEANT: &str = "PREVIEW_233";
const SLINGER: &str = "PREVIEW_234";
const SPAWN: &str = "PREVIEW_235";
const STORY: &str = "PREVIEW_236";
const SWEET_TOOTH: &str = "PREVIEW_237";
const TERRORGUARD: &str = "PREVIEW_238";
const THUNDER_KNIGHT: &str = "PREVIEW_239";
const TICKATUS: &str = "PREVIEW_240";
const TOUR_GROUP: &str = "PREVIEW_241";
const VOIDPRIEST: &str = "PREVIEW_242";
const WALLOW: &str = "PREVIEW_243";
const WISDOMBALL: &str = "PREVIEW_244";

const PLANT: &str = "UNG_999t2t1";
const SKELETON: &str = "BG_ICC_026t";
const DRAGONSTORM: &str = "PREVIEW_068";
const COMMAND: &str = "PREVIEW_067";
const CORRUPTED_COIN: &str = "BG36_303";
const ECHOING_ROAR: &str = "BG28_814";
const DEEPWATER_CLAN: &str = "BG35_149";

/// A pool minion (normal form) matching `f`, without a script or trigger keywords that would
/// get in the way.
fn plain(f: impl Fn(&CardDef) -> bool) -> &'static str {
    &db()
        .iter()
        .find(|d| {
            d.kind == CardKind::Minion
                && d.pools.minion
                && d.normal.is_none()
                && !d.mech.has(Mech::BATTLECRY)
                && !d.mech.has(Mech::DEATHRATTLE)
                && !d.mech.has(Mech::RALLY)
                && !d.mech.has(Mech::MAGNETIC)
                && taverngym::script::script(d.cid).is_none_or(|s| {
                    s.on_event.is_none()
                        && s.battlecry.is_none()
                        && s.end_of_turn.is_none()
                        && s.start_of_turn.is_none()
                        && s.start_of_combat.is_none()
                        && s.activate.is_none()
                        && s.on_fill_shop.is_none()
                        && s.on_stats.is_none()
                })
                && f(d)
        })
        .unwrap_or_else(|| panic!("no plain minion"))
        .id
}

fn typed(r: Races) -> &'static str {
    plain(|d| d.races == r)
}

fn eid(g: &Game, p: PlayerId, i: usize) -> u32 {
    g.players[p].board[i].eid
}

fn hand_cards(g: &Game, p: PlayerId) -> Vec<CardId> {
    g.players[p].hand.iter().map(|h| h.item.card()).collect()
}

fn count_in_hand(g: &Game, p: PlayerId, id: &str) -> usize {
    hand_cards(g, p).iter().filter(|c| **c == cid(id)).count()
}

/// Answer a pending target choice with `target` (no-op without one).
fn answer_target(g: &mut Game, p: PlayerId, target: u32) {
    if let Some(Pending::Target { options, .. }) = g.players[p].pending.last() {
        let i = options.iter().position(|e| *e == target).unwrap();
        g.apply(p, Action::Choose(i)).unwrap();
    }
}

fn discover_options(g: &Game, p: PlayerId) -> Vec<Item> {
    match g.players[p].pending.last() {
        Some(Pending::Discover { options, .. }) => options.clone(),
        _ => vec![],
    }
}

fn discovers(g: &Game, p: PlayerId) -> usize {
    g.players[p]
        .pending
        .iter()
        .filter(|x| matches!(x, Pending::Discover { .. }))
        .count()
}

fn trigger_dr(g: &mut Game, p: PlayerId, i: usize) {
    let e = eid(g, p, i);
    g.with_recruit(p, |c| c.trigger_deathrattles(0, e));
}

fn deity(g: &Game, p: PlayerId) -> (i32, i32) {
    let d = g.players[p].deity.as_ref().expect("a Deity");
    (d.atk, d.hp)
}

fn with_shield(g: &mut Game, p: PlayerId, i: usize) {
    let m = &mut g.players[p].board[i];
    m.give(Kw::DIVINE_SHIELD);
    m.shield_hits = 1;
}

fn has_gift(m: &Minion) -> bool {
    m.attached
        .iter()
        .any(|a| db().get(*a).kind == CardKind::DarkGift)
}

#[test]
fn amalgadon_has_its_keywords_and_summons_plants() {
    let mut g = game(1);
    set_board(&mut g, 0, &[AMALGADON]);
    let m = &g.players[0].board[0];
    for k in [Kw::DIVINE_SHIELD, Kw::TAUNT, Kw::WINDFURY, Kw::VENOMOUS] {
        assert!(m.has(k));
    }
    trigger_dr(&mut g, 0, 0);
    let plants = g.players[0]
        .board
        .iter()
        .filter(|m| m.card == cid(PLANT))
        .count();
    assert_eq!(plants, 2);
    let mut g = game(1);
    set_board(&mut g, 0, &["PREVIEW_201_G"]);
    trigger_dr(&mut g, 0, 0);
    assert_eq!(g.players[0].board.len(), 5);
}

#[test]
fn ball_of_minions_gives_its_stats() {
    let mut g = game(2);
    set_board(&mut g, 0, &[BALL, SKELETON, SKELETON]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    let t = eid(&g, 0, 2);
    answer_target(&mut g, 0, t);
    assert_eq!(stats(&g, 0)[2], (11, 11));
    assert_eq!(stats(&g, 0)[1], (1, 1));
    assert_eq!(g.players[0].gold, 7);
    // Once per turn.
    assert!(g.apply(0, Action::Activate(0)).is_err());
}

#[test]
fn bronze_gatekeeper_is_magnetic_and_resilient() {
    let mut g = game(3);
    let m = minion(&mut g, 0, GATEKEEPER);
    assert!(m.has(Kw::MAGNETIC) && m.has(Kw::RESILIENT));
    assert_eq!((m.atk, m.hp), (1, 20));
    assert!(taverngym::script::implemented(cid(GATEKEEPER)));
}

#[test]
fn bubblebot_shields_neighbors_and_thickens_shields() {
    let mut g = game(4);
    set_board(&mut g, 0, &[SKELETON, BUBBLEBOT, SKELETON, SKELETON]);
    with_shield(&mut g, 0, 0);
    let mut c = combat_ctx(&mut g);
    c.run_board_hook(0, |s| s.start_of_combat, 1, "soc");
    assert_eq!(c.boards[0][0].shield_hits, 3);
    assert!(c.boards[0][2].has(Kw::DIVINE_SHIELD));
    assert_eq!(c.boards[0][2].shield_hits, 1);
    assert!(!c.boards[0][3].has(Kw::DIVINE_SHIELD));
    // The thick shield takes 3 hits.
    let a = c.boards[0][0].eid;
    for _ in 0..3 {
        assert_eq!(c.damage(0, a, 1), 0);
    }
    assert!(!c.boards[0][0].has(Kw::DIVINE_SHIELD));
}

#[test]
fn cage_gnawer_casts_blessing_when_a_beast_attacks() {
    let beast = typed(Races::BEAST);
    let mut g = game(5);
    set_board(&mut g, 0, &[CAGE_GNAWER, beast, SKELETON]);
    let (gn, b, s) = (eid(&g, 0, 0), eid(&g, 0, 1), eid(&g, 0, 2));
    g.with_recruit(0, |c| {
        for a in [gn, s, b] {
            c.emit(Event::Attacks {
                side: 0,
                attacker: a,
                defender: 0,
            });
        }
    });
    assert_eq!(g.players[0].stats.beast_atk, 1);
    assert_eq!(g.players[0].stats.beast_hp, 1);
}

#[test]
fn clunker_discovers_three_magnetic_mechs() {
    let mut g = game(6);
    set_board(&mut g, 0, &[CLUNKER]);
    g.players[0].gold = 10;
    g.players[0].tier = 6;
    g.apply(0, Action::Activate(0)).unwrap();
    assert_eq!(discovers(&g, 0), 3);
    for o in discover_options(&g, 0) {
        let d = db().get(o.card());
        assert!(d.kw.has(Kw::MAGNETIC) && d.races.intersects(Races::MECH));
    }
    assert_eq!(g.players[0].gold, 8);
}

#[test]
fn concierge_discounts_stat_spells() {
    let mut g = game(7);
    let base = g.spell_price(0, cid(DEEPWATER_CLAN));
    assert!(base >= 2);
    set_board(&mut g, 0, &[CONCIERGE]);
    assert_eq!(g.spell_price(0, cid(DEEPWATER_CLAN)), base - 1);
    // A spell that gives no stats is not discounted.
    assert_eq!(g.spell_price(0, cid(COMMAND)), db().get(cid(COMMAND)).cost);
    set_board(&mut g, 0, &["PREVIEW_207_G"]);
    assert_eq!(g.spell_price(0, cid(DEEPWATER_CLAN)), base - 2);
}

#[test]
fn converter_buffs_the_deity_by_discards() {
    let mut g = game(8);
    set_board(&mut g, 0, &[CONVERTER]);
    g.players[0].stats.cards_discarded = 2;
    let before = deity(&g, 0);
    trigger_dr(&mut g, 0, 0);
    let after = deity(&g, 0);
    assert_eq!((after.0 - before.0, after.1 - before.1), (12, 12));
}

#[test]
fn deliverer_discovers_a_golden_tier_4_minion() {
    let mut g = game(9);
    set_board(&mut g, 0, &[DELIVERER]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    let opts = discover_options(&g, 0);
    assert_eq!(opts.len(), 3);
    for o in &opts {
        let m = o.as_minion().unwrap();
        assert!(m.golden);
        assert_eq!(db().get(db().normal_of(m.card)).tier, 4);
    }
    g.apply(0, Action::Choose(0)).unwrap();
    assert!(g.players[0].hand[0].item.as_minion().unwrap().golden);
}

#[test]
fn endurer_gives_resilient_to_gemmed_minions_three_times() {
    // (a) + (d): Blood Gems from hand, 3 per turn across different minions.
    let mut g = game(10);
    set_board(&mut g, 0, &[ENDURER, SKELETON, SKELETON, SKELETON, SKELETON]);
    g.players[0].gold = 10;
    for i in 1..5 {
        give(&mut g, 0, "BG20_GEM");
        cast_on(&mut g, 0, i);
    }
    let resilient: Vec<bool> = g.players[0].board[1..]
        .iter()
        .map(|m| m.has(Kw::RESILIENT))
        .collect();
    assert_eq!(resilient, vec![true, true, true, false]);
    assert!(g.players[0].board[1].temp_kw.has(Kw::RESILIENT));
    assert_eq!(g.players[0].board[0].counter, 3);
}

#[test]
fn endurer_first_hand_gem_uses_one_charge() {
    // (a)
    let mut g = game(10);
    set_board(&mut g, 0, &[ENDURER, SKELETON]);
    g.players[0].gold = 10;
    give(&mut g, 0, "BG20_GEM");
    cast_on(&mut g, 0, 1);
    assert!(g.players[0].board[1].temp_kw.has(Kw::RESILIENT));
    assert_eq!(g.players[0].board[0].counter, 1);
}

#[test]
fn endurer_ignores_gems_not_played_from_hand() {
    // (b): gems an effect plays (minion / Hero Power style, and a non-gem hand spell).
    let mut g = game(10);
    set_board(&mut g, 0, &[ENDURER, SKELETON, SKELETON]);
    g.players[0].gold = 10;
    let t = eid(&g, 0, 1);
    g.with_recruit(0, |c| c.play_gem(0, t));
    assert_eq!(g.players[0].board[1].gems, 1);
    give(&mut g, 0, "BG28_698"); // Gem Confiscation: plays 3 Blood Gems
    cast_on(&mut g, 0, 2);
    assert!(g.players[0].board[2].gems >= 3);
    assert!(!g.players[0].board[1].has(Kw::RESILIENT));
    assert!(!g.players[0].board[2].has(Kw::RESILIENT));
    assert_eq!(g.players[0].board[0].counter, 0);
}

#[test]
fn endurer_second_hand_gem_on_same_minion_is_free() {
    // (c)
    let mut g = game(10);
    set_board(&mut g, 0, &[ENDURER, SKELETON, SKELETON, SKELETON]);
    g.players[0].gold = 10;
    for _ in 0..3 {
        give(&mut g, 0, "BG20_GEM");
        cast_on(&mut g, 0, 1);
    }
    assert_eq!(g.players[0].board[0].counter, 1);
    for i in [2, 3] {
        give(&mut g, 0, "BG20_GEM");
        cast_on(&mut g, 0, i);
    }
    assert!(g.players[0].board[2].has(Kw::RESILIENT));
    assert!(g.players[0].board[3].has(Kw::RESILIENT));
    assert_eq!(g.players[0].board[0].counter, 3);
}

#[test]
fn golden_endurer_follows_the_same_rules() {
    let mut g = game(10);
    set_board(&mut g, 0, &[ENDURER, SKELETON, SKELETON]);
    let golden = db().get(cid(ENDURER)).golden.unwrap();
    g.players[0].board[0].card = golden;
    g.players[0].board[0].golden = true;
    g.players[0].gold = 10;
    let t = eid(&g, 0, 2);
    g.with_recruit(0, |c| c.play_gem(0, t));
    assert_eq!(g.players[0].board[0].counter, 0);
    for _ in 0..2 {
        give(&mut g, 0, "BG20_GEM");
        cast_on(&mut g, 0, 1);
    }
    assert!(g.players[0].board[1].has(Kw::RESILIENT));
    assert!(!g.players[0].board[2].has(Kw::RESILIENT));
    assert_eq!(g.players[0].board[0].counter, 1);
}

#[test]
fn engineer_triggers_end_of_turn_effects() {
    let mut g = game(11);
    set_board(&mut g, 0, &[ENGINEER, SKELETON]);
    g.players[0].board[1].attach(cid(ECHOING_ROAR), 0);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    assert_eq!(stats(&g, 0)[1], (4, 4));
    assert_eq!(g.players[0].gold, 7);
}

#[test]
fn eye_of_gorath_gains_the_deity_stats() {
    let mut g = game(12);
    set_board(&mut g, 0, &[EYE]);
    {
        let d = g.players[0].deity.as_mut().unwrap();
        d.atk = 10;
        d.hp = 12;
    }
    let mut c = combat_ctx(&mut g);
    c.run_board_hook(0, |s| s.start_of_combat, 1, "soc");
    assert_eq!((c.boards[0][0].atk, c.boards[0][0].hp), (11, 13));
}

#[test]
fn flat_tusk_gems_quilboar_every_five_gold() {
    let boar = "BG20_101"; // Roadboar (the 37.2 pool has no Quilboar without any effect)
    let mut g = game(13);
    set_board(&mut g, 0, &[FLAT_TUSK, boar, SKELETON]);
    g.with_recruit(0, |c| c.emit(Event::GoldSpent { side: 0, amount: 3 }));
    assert_eq!(g.players[0].board[1].gems, 0);
    assert_eq!(g.players[0].board[0].counter, 3);
    g.with_recruit(0, |c| c.emit(Event::GoldSpent { side: 0, amount: 7 }));
    assert_eq!(g.players[0].board[1].gems, 2);
    assert_eq!(g.players[0].board[2].gems, 0);
    assert_eq!(g.players[0].board[0].counter, 0);
}

#[test]
fn fuel_discovers_two_gifted_tier_6_minions() {
    let mut g = game(14);
    g.turn = 6;
    g.players[0].tier = 6;
    give(&mut g, 0, FUEL);
    play_last(&mut g, 0);
    assert_eq!(discovers(&g, 0), 2);
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in &opts {
        let m = o.as_minion().unwrap();
        assert_eq!(db().get(m.card).tier, 6);
        assert!(has_gift(m));
    }
    g.apply(0, Action::Choose(0)).unwrap();
    let m = g.players[0].hand[0].item.as_minion().unwrap();
    assert!(has_gift(m));
}

#[test]
fn future_fighter_discounts_battlecry_minions() {
    let bc = db()
        .iter()
        .find(|d| d.kind == CardKind::Minion && d.pools.minion && d.mech.has(Mech::BATTLECRY))
        .unwrap()
        .id
        .clone();
    let mut g = game(15);
    let m = minion(&mut g, 0, &bc);
    let sid = m.eid;
    g.players[0].shop = vec![ShopSlot::new(sid, Item::Minion(m))];
    let base = g.slot_price(0, 0).unwrap().0;
    set_board(&mut g, 0, &[FUTURE_FIGHTER]);
    assert_eq!(g.slot_price(0, 0).unwrap().0, base - 1);
    set_board(&mut g, 0, &["PREVIEW_215_G"]);
    assert_eq!(g.slot_price(0, 0).unwrap().0, base - 2);
}

#[test]
fn gem_smuggler_gems_the_others_on_battlecry_and_activate() {
    let mut g = game(16);
    set_board(&mut g, 0, &[SKELETON, SKELETON]);
    give(&mut g, 0, GEM_SMUGGLER);
    play_last(&mut g, 0);
    assert_eq!(g.players[0].board[0].gems, 2);
    assert_eq!(g.players[0].board[2].gems, 0);
    g.apply(0, Action::Activate(2)).unwrap();
    assert_eq!(g.players[0].board[1].gems, 4);
    assert_eq!(g.players[0].board[2].gems, 0);
}

#[test]
fn hardlight_gains_attack_from_prevented_damage() {
    let mut g = game(17);
    set_board(&mut g, 0, &[HARDLIGHT, SKELETON]);
    with_shield(&mut g, 0, 1);
    let mut c = combat_ctx(&mut g);
    let (h, s) = (c.boards[0][0].eid, c.boards[0][1].eid);
    c.damage(0, s, 5);
    assert_eq!(c.boards[0][0].atk, 12);
    // Its own shield counts too; no shield, no gain.
    c.damage(0, h, 3);
    assert_eq!(c.boards[0][0].atk, 15);
    c.damage(0, h, 4);
    assert_eq!(c.boards[0][0].atk, 15);
}

#[test]
fn huhuran_triggers_deathrattles_and_rallies_of_played_minions() {
    let mut g = game(18);
    set_board(&mut g, 0, &[HUHURAN]);
    give(&mut g, 0, MOUNT);
    play_last(&mut g, 0);
    // Battlecry + triggered Deathrattle + triggered Rally.
    assert_eq!(count_in_hand(&g, 0, DRAGONSTORM), 3);
    // A minion with neither does nothing.
    give(&mut g, 0, SKELETON);
    play_last(&mut g, 0);
    assert_eq!(count_in_hand(&g, 0, DRAGONSTORM), 3);
}

#[test]
fn kthir_discards_the_hand_for_stats() {
    let mut g = game(19);
    set_board(&mut g, 0, &[KTHIR, SKELETON]);
    for _ in 0..3 {
        give(&mut g, 0, COMMAND);
    }
    g.apply(0, Action::Activate(0)).unwrap();
    assert!(g.players[0].hand.is_empty());
    assert_eq!(stats(&g, 0)[1], (16, 16));
    assert_eq!(g.players[0].stats.cards_discarded, 3);
}

#[test]
fn looter_replaces_low_tier_tavern_minions_with_bounties() {
    let bounties = ["BG33_811", "BG33_812", "BG33_813", "BG33_814", "BG33_815"];
    let mut g = game(20);
    set_board(&mut g, 0, &[LOOTER]);
    g.players[0].gold = 10;
    g.apply(0, Action::Refresh).unwrap();
    let shop = &g.players[0].shop;
    assert!(shop.iter().all(|s| s.item.as_minion().is_none()));
    let n = shop
        .iter()
        .filter(|s| bounties.contains(&db().get(s.item.card()).id.as_str()))
        .count();
    assert!(n >= 3, "{n} bounties");
    // Higher-Tier minions stay.
    let mut g = game(20);
    set_board(&mut g, 0, &[LOOTER]);
    g.players[0].tier = 6;
    g.players[0].gold = 10;
    g.apply(0, Action::Refresh).unwrap();
    for s in &g.players[0].shop {
        if let Some(m) = s.item.as_minion() {
            assert!(m.tier > 2);
        }
    }
}

#[test]
fn mecherel_regains_its_shield() {
    let mut g = game(21);
    set_board(&mut g, 0, &[MECHEREL, SKELETON]);
    with_shield(&mut g, 0, 1);
    let mut c = combat_ctx(&mut g);
    let (m, s) = (c.boards[0][0].eid, c.boards[0][1].eid);
    c.damage(0, m, 1);
    assert!(!c.boards[0][0].has(Kw::DIVINE_SHIELD));
    c.damage(0, s, 1);
    assert!(c.boards[0][0].has(Kw::DIVINE_SHIELD));
}

#[test]
fn mirror_mage_copies_a_non_timewarped_minion() {
    let mut g = game(22);
    set_board(&mut g, 0, &[MIRROR_MAGE, NIGHTMARE, SKELETON]);
    g.players[0].board[2].atk = 9;
    g.apply(0, Action::Activate(0)).unwrap();
    assert_eq!(hand_cards(&g, 0), vec![cid(SKELETON)]);
    // A plain copy.
    assert_eq!(g.players[0].hand[0].item.as_minion().unwrap().atk, 1);
}

#[test]
fn mosher_gives_a_demon_health_and_resilient() {
    let demon = typed(Races::DEMON);
    let mut g = game(23);
    set_board(&mut g, 0, &[MOSHER, demon]);
    assert!(g.players[0].board[0].has(Kw::RESILIENT));
    let hp = g.players[0].board[1].hp;
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    let t = eid(&g, 0, 1);
    answer_target(&mut g, 0, t);
    assert_eq!(g.players[0].board[1].hp, hp + 15);
    assert!(g.players[0].board[1].has(Kw::RESILIENT));
}

#[test]
fn mount_gets_dragonstorms() {
    let mut g = game(24);
    give(&mut g, 0, MOUNT);
    play_last(&mut g, 0);
    assert_eq!(count_in_hand(&g, 0, DRAGONSTORM), 1);
    trigger_dr(&mut g, 0, 0);
    assert_eq!(count_in_hand(&g, 0, DRAGONSTORM), 2);
    let e = eid(&g, 0, 0);
    g.with_recruit(0, |c| c.trigger_rally(0, e, 0));
    assert_eq!(count_in_hand(&g, 0, DRAGONSTORM), 3);
}

#[test]
fn murozond_discovers_a_2_cost_major_timewarp_card() {
    let mut g = game(25);
    set_board(&mut g, 0, &[MUROZOND]);
    g.apply(0, Action::Activate(0)).unwrap();
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in opts {
        let d = db().get(o.card());
        assert!(d.pools.timewarp && d.tier == 5 && d.cost == 2, "{}", d.id);
    }
}

#[test]
fn nether_construct_doubles_tavern_stats() {
    let tavern = |g: &Game| -> Vec<(i32, i32)> {
        g.players[0]
            .shop
            .iter()
            .filter_map(|s| s.item.as_minion().map(|m| (m.atk, m.hp)))
            .collect()
    };
    let mut g = game(26);
    set_board(&mut g, 0, &[NETHER]);
    g.players[0].gold = 10;
    let before = tavern(&g);
    assert!(!before.is_empty());
    g.apply(0, Action::Activate(0)).unwrap();
    let doubled: Vec<(i32, i32)> = before.iter().map(|(a, h)| (2 * a, 2 * h)).collect();
    assert_eq!(tavern(&g), doubled);
}

#[test]
fn nightmare_passes_on_a_nightmare_deathrattle() {
    let undead = typed(Races::UNDEAD);
    let mut g = game(27);
    set_board(&mut g, 0, &[NIGHTMARE, undead]);
    trigger_dr(&mut g, 0, 0);
    assert!(g.players[0].board[1].gained_dr.contains(&cid(NIGHTMARE)));
    // The Nightmare's own Deathrattle summoned nothing.
    assert_eq!(g.players[0].board.len(), 2);
    trigger_dr(&mut g, 0, 1);
    let nightmares = g.players[0]
        .board
        .iter()
        .filter(|m| m.card == cid(NIGHTMARE))
        .count();
    assert_eq!(nightmares, 2);
    // The summoned Nightmare holds no gained Deathrattle and passes again only to the Undead.
    let summoned = g.players[0]
        .board
        .iter()
        .position(|m| m.card == cid(NIGHTMARE) && m.gained_dr.is_empty())
        .expect("a summoned Nightmare");
    trigger_dr(&mut g, 0, summoned);
    for m in &g.players[0].board {
        let has = m.gained_dr.contains(&cid(NIGHTMARE));
        assert_eq!(has, m.card != cid(NIGHTMARE));
    }
}

#[test]
fn nightmare_never_passes_to_another_nightmare() {
    let undead = typed(Races::UNDEAD);
    for seed in 0..24 {
        for first in [NIGHTMARE, "PREVIEW_227_G"] {
            let mut g = game(seed);
            set_board(&mut g, 0, &[first, NIGHTMARE, "PREVIEW_227_G", undead]);
            trigger_dr(&mut g, 0, 0);
            let b = &g.players[0].board;
            assert!(b[1].gained_dr.is_empty(), "seed {seed}");
            assert!(b[2].gained_dr.is_empty(), "seed {seed}");
            assert_eq!(b[3].gained_dr, vec![b[0].card], "seed {seed}");
        }
    }
}

#[test]
fn nightmare_gives_nothing_with_only_nightmares() {
    for first in [NIGHTMARE, "PREVIEW_227_G"] {
        let mut g = game(30);
        set_board(&mut g, 0, &[first, NIGHTMARE, "PREVIEW_227_G"]);
        trigger_dr(&mut g, 0, 0);
        assert_eq!(g.players[0].board.len(), 3);
        assert!(g.players[0].board.iter().all(|m| m.gained_dr.is_empty()));
    }
}

#[test]
fn phalanx_buffs_one_of_each_type_and_improves() {
    let (beast, demon) = (typed(Races::BEAST), typed(Races::DEMON));
    let neutral = plain(|d| d.races.is_none());
    let mut g = game(28);
    set_board(&mut g, 0, &[PHALANX, beast, demon]);
    let before = stats(&g, 0);
    give(&mut g, 0, neutral);
    play_last(&mut g, 0);
    assert_eq!(g.players[0].board[0].counter, 1);
    trigger_dr(&mut g, 0, 0);
    let after = stats(&g, 0);
    assert_eq!(after[1], (before[1].0 + 4, before[1].1 + 4));
    assert_eq!(after[2], (before[2].0 + 4, before[2].1 + 4));
    // The Phalanx itself (an Amalgam, triggered while it lives) takes one of the other types
    // (user 11-25).
    assert_eq!(after[0], (before[0].0 + 4, before[0].1 + 4));
}

#[test]
fn replicator_discards_two_cards_to_summon_a_replicator() {
    let mut g = game(29);
    set_board(&mut g, 0, &[REPLICATOR]);
    give(&mut g, 0, SKELETON);
    give(&mut g, 0, COMMAND);
    give(&mut g, 0, COMMAND);
    trigger_dr(&mut g, 0, 0);
    assert_eq!(hand_cards(&g, 0), vec![cid(SKELETON)]);
    assert_eq!(g.players[0].board.len(), 2);
    assert!(g.players[0].board.iter().all(|m| m.card == cid(REPLICATOR)));
    // One card: nothing.
    trigger_dr(&mut g, 0, 0);
    assert_eq!(g.players[0].board.len(), 2);
    assert_eq!(g.players[0].hand.len(), 1);
}

#[test]
fn rite_of_atrocity_copies_and_gifts() {
    let beast = typed(Races::BEAST);
    let mut g = game(30);
    g.turn = 6;
    set_board(&mut g, 0, &[beast]);
    give(&mut g, 0, RITE);
    cast_on(&mut g, 0, 0);
    assert_eq!(g.players[0].hand.len(), 1);
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    assert!(
        opts.iter()
            .all(|o| db().get(o.card()).kind == CardKind::DarkGift)
    );
    let gift = opts[0].card();
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].hand.len(), 1);
    let m = g.players[0].hand[0].item.as_minion().unwrap();
    assert_eq!(m.card, cid(beast));
    assert!(m.attached.contains(&gift));
}

#[test]
fn rite_of_atrocity_gift_survives_a_triple_from_the_copy() {
    // Feedback 20261126105748339ca4: the plain copy completed a triple before the Dark Gift
    // was chosen, so the gift (Golemancy) vanished. The gift must end up on the golden.
    let abom = "BG30_124";
    let mut g = game(30);
    g.cfg.triple_copies = 3;
    g.turn = 9;
    set_board(&mut g, 0, &[abom, abom]);
    give(&mut g, 0, RITE);
    cast_on(&mut g, 0, 0);
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty(), "the gift menu is offered");
    let gift = opts[0].card();
    g.apply(0, Action::Choose(0)).unwrap();
    assert!(g.players[0].pending.is_empty());
    let golden = g.players[0]
        .hand
        .iter()
        .filter_map(|h| h.item.as_minion())
        .find(|m| m.golden)
        .expect("the copy tripled into a golden");
    assert_eq!(golden.card, db().golden_of(cid(abom)));
    assert!(golden.attached.contains(&gift));
    assert!(g.players[0].board.iter().all(|m| m.card != cid(abom)));
}

#[test]
fn sabercat_grows_tavern_spells_on_deathrattle_deaths() {
    let mut g = game(31);
    set_board(&mut g, 0, &[SABERCAT, AMALGADON, SKELETON]);
    let (a, s) = (eid(&g, 0, 1), eid(&g, 0, 2));
    g.with_recruit(0, |c| {
        c.destroy(a);
        c.destroy(s);
        c.resolve_deaths();
    });
    assert_eq!(g.players[0].stats.spell_atk, 1);
}

#[test]
fn sanctifier_casts_sanctify_per_shielded_minion() {
    let mut g = game(32);
    set_board(&mut g, 0, &[SANCTIFIER, SKELETON, SKELETON]);
    with_shield(&mut g, 0, 1);
    with_shield(&mut g, 0, 2);
    g.with_recruit(0, |c| c.run_board_hook(0, |s| s.end_of_turn, 1, "eot"));
    assert_eq!(stats(&g, 0)[1].0, 1 + 12);
    assert_eq!(stats(&g, 0)[0].0, 7);
}

#[test]
fn sergeant_improves_when_it_gains_attack() {
    let mut g = game(33);
    set_board(&mut g, 0, &[SERGEANT, SKELETON]);
    let s = eid(&g, 0, 0);
    g.with_recruit(0, |c| {
        c.buff(s, 0, 2);
        c.buff(s, 1, 0);
    });
    assert_eq!(g.players[0].board[0].counter, 1);
    trigger_dr(&mut g, 0, 0);
    assert_eq!(stats(&g, 0)[1], (1, 7));
}

#[test]
fn slinger_makes_another_murloc_golden() {
    let murloc = plain(|d| d.races == Races::MURLOC && d.golden.is_some());
    let mut g = game(34);
    set_board(&mut g, 0, &[murloc]);
    let t = eid(&g, 0, 0);
    give(&mut g, 0, SLINGER);
    play_last(&mut g, 0);
    answer_target(&mut g, 0, t);
    assert!(g.players[0].board[0].golden);
}

#[test]
fn spawn_of_nzoth_gives_its_stats_to_the_deity() {
    let mut g = game(35);
    set_board(&mut g, 0, &[SPAWN]);
    g.players[0].board[0].atk = 9;
    let before = deity(&g, 0);
    trigger_dr(&mut g, 0, 0);
    let after = deity(&g, 0);
    assert_eq!((after.0 - before.0, after.1 - before.1), (9, 7));
}

#[test]
fn story_gives_every_bonus_keyword() {
    let mut g = game(36);
    set_board(&mut g, 0, &[SKELETON]);
    give(&mut g, 0, STORY);
    cast_on(&mut g, 0, 0);
    for k in Kw::BONUS {
        assert!(g.players[0].board[0].has(k));
    }
}

#[test]
fn sweet_tooth_gets_corrupted_coins() {
    let mut g = game(37);
    give(&mut g, 0, SWEET_TOOTH);
    play_last(&mut g, 0);
    assert_eq!(count_in_hand(&g, 0, CORRUPTED_COIN), 1);
    trigger_dr(&mut g, 0, 0);
    assert_eq!(count_in_hand(&g, 0, CORRUPTED_COIN), 2);
}

#[test]
fn terrorguard_adds_fodder_after_a_tavern_spell() {
    let mut g = game(38);
    set_board(&mut g, 0, &[TERRORGUARD]);
    g.with_recruit(0, |c| {
        c.emit(Event::SpellCast {
            side: 0,
            card: cid(COMMAND),
            target: 0,
            tavern: true,
            data: 0,
            opt: 0,
        })
    });
    assert_eq!(g.players[0].fodder_queue, vec![2]);
}

#[test]
fn thunder_knight_gets_command_the_elements() {
    let mut g = game(39);
    give(&mut g, 0, THUNDER_KNIGHT);
    play_last(&mut g, 0);
    assert_eq!(count_in_hand(&g, 0, COMMAND), 1);
    trigger_dr(&mut g, 0, 0);
    assert_eq!(count_in_hand(&g, 0, COMMAND), 2);
}

#[test]
fn tickatus_discovers_a_tier_3_prize() {
    let mut g = game(40);
    set_board(&mut g, 0, &[TICKATUS]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in opts {
        assert_eq!(db().get(o.card()).prize_tier, 3);
    }
}

#[test]
fn tour_group_buffs_minions_of_the_played_tier_or_higher() {
    let t1 = plain(|d| d.tier == 1);
    let t3 = plain(|d| d.tier == 3);
    let mut g = game(41);
    set_board(&mut g, 0, &[TOUR_GROUP, t1]);
    let before = stats(&g, 0);
    give(&mut g, 0, t3);
    play_last(&mut g, 0);
    let after = stats(&g, 0);
    assert_eq!(after[0], (before[0].0 + 2, before[0].1 + 2));
    assert_eq!(after[1], before[1]);
    let d3 = db().get(cid(t3));
    assert_eq!(after[2], (d3.atk + 2, d3.hp + 2));
}

#[test]
fn tour_group_ignores_cards_without_a_tier() {
    // User 11-30: a card without a Tier (Blood Gem) does not trigger it.
    let t1 = plain(|d| d.tier == 1);
    let mut g = game(141);
    set_board(&mut g, 0, &[TOUR_GROUP, t1]);
    let before = stats(&g, 0);
    give(&mut g, 0, "BG20_GEM");
    cast_on(&mut g, 0, 1);
    let after = stats(&g, 0);
    assert_eq!(after[0], before[0], "Tour Group itself not buffed by a tierless card");
}

#[test]
fn voidpriest_copies_discarded_cards_three_times_per_turn() {
    let mut g = game(42);
    set_board(&mut g, 0, &[VOIDPRIEST]);
    let hids: Vec<u32> = (0..4).map(|_| give(&mut g, 0, COMMAND)).collect();
    g.with_recruit(0, |c| {
        for h in &hids {
            taverngym::recruit::discard_card(c, 0, *h);
        }
    });
    assert_eq!(count_in_hand(&g, 0, COMMAND), 3);
}

#[test]
fn wallow_discovers_a_gifted_minion_of_the_main_type() {
    let mut g = game(43);
    // A type of this lobby (the most common type only counts the lobby's types).
    let r = g.lobby_races.iter().next().unwrap();
    let t = typed(r);
    g.turn = 6;
    g.players[0].tier = 6;
    set_board(&mut g, 0, &[WALLOW, t, t]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    let opts = discover_options(&g, 0);
    assert!(!opts.is_empty());
    for o in &opts {
        let m = o.as_minion().unwrap();
        let d = db().get(m.card);
        // Of the type, or a typeless minion tied to it (`goes_with_type`).
        let fits = d.races.intersects(r) || (d.races.is_none() && d.assoc.intersects(r));
        assert!(d.tier >= 4 && fits, "{}", d.id);
        assert!(has_gift(m));
    }
}

#[test]
fn wisdomball_makes_every_refresh_this_turn_helpful() {
    // User 11-26: every Refresh this turn is helpful, not only the first; it stops next turn.
    let helpful = |g: &Game| g.log.iter().filter(|l| l.contains("helpful Refresh")).count();
    for seed in 0..20 {
        let mut g = game(44 + seed);
        g.cfg.record_log = true;
        g.players[0].gold = 20;
        g.apply(0, Action::Refresh).unwrap();
        assert_eq!(helpful(&g), 0, "seed {seed}");
        give(&mut g, 0, WISDOMBALL);
        play_last(&mut g, 0);
        for n in 1..=4 {
            g.apply(0, Action::Refresh).unwrap();
            assert_eq!(helpful(&g), n, "seed {seed}");
        }
        end_turn_all(&mut g);
        g.players[0].gold = 20;
        g.log.clear();
        for _ in 0..3 {
            g.apply(0, Action::Refresh).unwrap();
        }
        assert_eq!(helpful(&g), 0, "seed {seed}");
    }
}

#[test]
fn murozond_never_discovers_itself() {
    for seed in 0..200 {
        for golden in [false, true] {
            let mut g = game(seed);
            g.turn = 8;
            let card = if golden { "PREVIEW_225_G" } else { MUROZOND };
            set_board(&mut g, 0, &[card]);
            assert_eq!(g.players[0].board[0].golden, golden);
            g.players[0].hand.clear();
            g.apply(0, Action::Activate(0)).unwrap();
            let mut offers = vec![];
            while let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() {
                offers.push(options.clone());
                g.apply(0, Action::Choose(0)).unwrap();
            }
            assert_eq!(offers.len(), if golden { 2 } else { 1 }, "seed {seed}");
            assert_eq!(g.players[0].hand.len(), offers.len(), "seed {seed}");
            for o in offers.iter().flatten() {
                assert_ne!(db().normal_of(o.card()), cid(MUROZOND), "seed {seed}");
            }
        }
    }
}

#[test]
fn endurer_ignores_gems_cast_while_a_hand_gem_resolves() {
    // Report 11-28: the hand gem's Resilient makes Voidtouched Geopriestess cast Blood Gems on
    // every minion; those do not take Endurer's charges. Two hand gems: two charges, on their
    // targets.
    let mut g = game(10);
    set_board(
        &mut g,
        0,
        &["BG33_885", "PREVIEW_064", "BG34_Giant_597", "PREVIEW_005_G", "PREVIEW_064", ENDURER, "BG30_123"],
    );
    g.players[0].gold = 10;
    for i in [4usize, 1] {
        give(&mut g, 0, "BG20_GEM");
        cast_on(&mut g, 0, i);
    }
    let b = &g.players[0].board;
    let resilient: Vec<bool> = b.iter().map(|m| m.temp_kw.has(Kw::RESILIENT)).collect();
    assert_eq!(resilient, vec![false, true, false, false, true, false, false]);
    assert_eq!(b[5].counter, 2);
}
