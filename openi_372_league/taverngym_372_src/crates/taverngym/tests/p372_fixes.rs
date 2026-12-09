//! Patch 37.2 audit fixes (p372-fixes): the second Hero Power of the Minor Timewarp in the
//! global system, "once you have space" timing of Tavish / Teron, the 3-Chronum gate of the
//! Major Timewarp and the Mission fields of the debug view.

mod common;
use common::*;
use taverngym::config::ContentMode;
use taverngym::engine::SpaceReq;

const SKELETON: &str = "BG_ICC_026t";

/// The global 37.2 Timewarp (not the experimental mode), every card of the pool offerable.
fn timewarp_game(seed: u64) -> Game {
    let mut g = game(seed);
    g.cfg = RulesConfig {
        content: ContentMode::AllVanilla,
        triple_copies: 99,
        ..RulesConfig::patch_37_2()
    };
    assert!(g.cfg.timewarp_enabled && !g.cfg.experimental_mode);
    g
}

fn is_power_card(card: CardId) -> bool {
    let d = db().get(card);
    d.id.starts_with("BG34_HeroPowerSpell_") || d.text.contains("your second Hero Power")
}

// ------------------------------------------------------------------ #1 second Hero Power

#[test]
fn the_new_powers_are_hero_powers_of_the_minor_timewarp() {
    for id in ["PREVIEW_101", "PREVIEW_102", "PREVIEW_103", "PREVIEW_104", "PREVIEW_105"] {
        assert!(is_power_card(cid(id)), "{id} is a second Hero Power");
    }
}

#[test]
fn the_global_minor_timewarp_always_offers_exactly_one_second_hero_power() {
    let mut g = timewarp_game(11);
    let mut new_power_seen = false;
    for i in 0..300 {
        let offer = g.with_recruit(0, |c| taverngym::content::timewarp::offer(c, 0, false));
        let powers: Vec<&str> = offer
            .iter()
            .filter(|x| is_power_card(x.0.card()))
            .map(|x| db().get(x.0.card()).id.as_str())
            .collect();
        assert_eq!(powers.len(), 1, "offer {i}: {powers:?}");
        new_power_seen |= powers[0].starts_with("PREVIEW_10");
    }
    assert!(new_power_seen, "the 5 new Powers are offered too");
    // The Major Timewarp has none.
    for _ in 0..50 {
        let offer = g.with_recruit(0, |c| taverngym::content::timewarp::offer(c, 0, true));
        assert!(offer.iter().all(|x| !is_power_card(x.0.card())));
    }
}

#[test]
fn a_player_with_two_hero_powers_is_offered_none() {
    let mut g = timewarp_game(12);
    g.players[0].set_hero_power(1, cid("TB_BaconShop_HP_001"));
    for _ in 0..100 {
        let offer = g.with_recruit(0, |c| taverngym::content::timewarp::offer(c, 0, false));
        assert!(offer.iter().all(|x| !is_power_card(x.0.card())));
    }
}

// ------------------------------------------------------------------ #2 Tavish / Teron wait

fn held_until_start_of_combat_ends(req: impl Fn(&mut Ctx) -> SpaceReq) {
    let mut g = game(4);
    set_board(&mut g, 0, &[SKELETON]);
    set_board(&mut g, 1, &[SKELETON]);
    let mut c = combat_ctx(&mut g);
    c.soc_hold = true;
    let r = req(&mut c);
    c.when_space(0, r);
    assert_eq!(c.boards[0].len(), 1, "held while Start of Combat effects resolve");
    c.soc_hold = false;
    c.flush_waiting();
    assert_eq!(c.boards[0].len(), 2);
}

#[test]
fn tavish_owed_minion_waits_for_start_of_combat_to_finish() {
    held_until_start_of_combat_ends(|c| SpaceReq::Owed(c.new_minion(0, cid(SKELETON)), false));
}

#[test]
fn teron_in_place_copy_waits_for_start_of_combat_to_finish() {
    held_until_start_of_combat_ends(|c| SpaceReq::InPlace(c.new_minion(0, cid(SKELETON)), 0, 0));
}

// ------------------------------------------------------------------ #5 3-Chronum gate

#[test]
fn three_chronum_cards_need_a_saved_chronum() {
    let mut g = timewarp_game(13);
    let dear = |g: &mut Game| {
        (0..300)
            .filter(|_| {
                let offer =
                    g.with_recruit(0, |c| taverngym::content::timewarp::offer(c, 0, true));
                offer.iter().any(|x| x.1 >= 3)
            })
            .count()
    };
    assert_eq!(dear(&mut g), 0, "2 Chronum: never offered");
    g.players[0].chronum_saved = 1;
    assert!(dear(&mut g) > 0, "3 Chronum (one saved by Investment): can be offered");
}

// ------------------------------------------------------------------ #8 Mission view

#[test]
fn the_debug_view_shows_the_mission_goal_and_completion() {
    let mut g = game(5);
    set_board(&mut g, 0, &["PREVIEW_004", SKELETON]);
    let mut m = g.players[0].board[0].clone();
    let v = taverngym::debug::minion_json(&m);
    assert_eq!(v["mission_goal"], 5);
    assert_eq!(v["mission_done"], false);
    m.counter = 5;
    assert_eq!(taverngym::debug::minion_json(&m)["mission_done"], true);
    let plain = taverngym::debug::minion_json(&g.players[0].board[1]);
    assert!(plain["mission_goal"].is_null() && plain["mission_done"].is_null());
}
