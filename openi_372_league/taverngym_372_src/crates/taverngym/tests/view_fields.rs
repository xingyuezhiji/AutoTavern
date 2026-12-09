//! View fields that show hidden game state to the web client (`debug::view`): Deity
//! progress, missions, temporary keywords, per-turn uses, Activate limits, why a hand card is
//! locked, and live texts of scaling cards.

mod common;
#[allow(unused_imports)]
use common::*;
use serde_json::Value;
use taverngym::debug::view;
use taverngym::engine::CombatRecord;
use taverngym::state::{DeityState, ShopSlot};

fn deity(g: &mut Game, p: PlayerId, card: &str) {
    g.players[p].deity = Some(DeityState {
        card: cid(card),
        atk: 0,
        hp: 0,
        golden: false,
        reborn: false,
    });
}

fn me(g: &Game) -> Value {
    view(g, 0)["me"].clone()
}

#[test]
fn deity_shows_its_threshold_and_the_combat_frames_count_aberration_deaths() {
    let mut g = game(4101);
    deity(&mut g, 0, "PREVIEW_077"); // N'Zoth: 3
    assert_eq!(me(&g)["deity"]["threshold"], 3);
    assert_eq!(me(&g)["deity"]["aberrations_died"], 0);
    deity(&mut g, 0, "BGFYM_000"); // C'Thun: 4
    assert_eq!(me(&g)["deity"]["threshold"], 4);

    g.cfg.record_log = true;
    set_board(&mut g, 0, &["BG36_098", "BG36_098", "BG36_345"]);
    set_board(&mut g, 1, &["BG36_345"]);
    g.players[1].deity = None;
    let frames = {
        let mut c = combat_ctx(&mut g);
        let e = c.boards[0][0].eid;
        c.destroy(e);
        c.resolve_deaths();
        c.frame();
        let f = c.frames.last().unwrap();
        assert_eq!(f.deity[0], (1, 4, false), "one Aberration died of 4");
        assert_eq!(f.deity[1].1, 0, "no Deity on side 1");
        c.frames.clone()
    };
    g.last_combats.push(CombatRecord {
        turn: g.turn,
        a: 0,
        b: Some(1),
        winner: 2,
        damage: 0,
        truncated: false,
        frames,
    });
    let v = view(&g, 0);
    let f = v["combats"].as_array().unwrap().last().unwrap()["frames"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(f["deity"][0]["aberrations_died"], 1);
    assert_eq!(f["deity"][0]["threshold"], 4);
    assert_eq!(f["deity"][0]["awakened"], false);
    assert_eq!(f["deity"][1], Value::Null);
}

#[test]
fn missions_show_on_hand_and_tavern_cards() {
    let mut g = game(4102);
    give(&mut g, 0, "PREVIEW_004"); // a Mission of 5
    let mut m = minion(&mut g, 0, "PREVIEW_004");
    m.counter = 2;
    g.players[0].shop = vec![ShopSlot::new(9001, Item::Minion(m))];
    let v = me(&g);
    let h = &v["hand"][0];
    assert_eq!(h["mission_goal"], 5);
    assert_eq!(h["mission_progress"], 0);
    assert_eq!(h["mission_done"], false);
    let s = &v["shop"][0];
    assert_eq!(s["mission_goal"], 5);
    assert_eq!(s["mission_progress"], 2);
    assert_eq!(s["mission_done"], false);
}

#[test]
fn temporary_keywords_are_listed_apart() {
    let mut g = game(4103);
    set_board(&mut g, 0, &["BG36_345"]);
    let eid = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.give_kw_temp(eid, Kw::RESILIENT));
    let b = &me(&g)["board"][0];
    assert_eq!(b["temp_keywords"], serde_json::json!(["RESILIENT"]));
    assert!(
        b["keywords"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == "RESILIENT")
    );
}

#[test]
fn per_turn_uses_of_minions_trinkets_and_hero_powers() {
    let mut g = game(4104);
    set_board(&mut g, 0, &["PREVIEW_039", "PREVIEW_210_G", "BG36_345"]);
    g.players[0].board[0].counter = 1;
    let v = me(&g);
    assert_eq!(v["board"][0]["uses_max"], 3, "Ossifier: 3 times per turn");
    assert_eq!(v["board"][0]["uses_left"], 2);
    assert_eq!(v["board"][1]["uses_max"], 6, "golden Endurer: 6");
    assert_eq!(v["board"][1]["uses_left"], 6);
    assert_eq!(v["board"][2]["uses_max"], Value::Null);

    // Water Wheel: twice per turn, counted in `turn_data`.
    let wheel = cid("BG35_MagicItem_851");
    g.players[0].trinkets.push(wheel);
    g.players[0].turn_data.push((wheel, 1));
    let v = me(&g);
    assert_eq!(v["trinkets"][0]["uses_max"], 2);
    assert_eq!(v["trinkets"][0]["uses_left"], 1);

    // Patchwerk's passive power has no uses; Strategic Edge has one a turn.
    assert_eq!(v["hero_power"]["uses_max"], Value::Null);
    g.players[0].set_hero_power(0, cid("PREVIEW_300p"));
    g.players[0].gold = 20;
    assert_eq!(me(&g)["hero_power"]["uses_max"], 1);
    assert_eq!(me(&g)["hero_power"]["uses_left"], 1);
    g.apply(0, Action::HeroPower(0)).unwrap();
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(me(&g)["hero_power"]["uses_left"], 0);
    // Sous Chef Sticker: an extra use each turn.
    g.players[0].trinkets.push(cid("BG35_MagicItem_801"));
    assert_eq!(me(&g)["hero_power"]["uses_max"], 2);
    assert_eq!(me(&g)["hero_power"]["uses_left"], 1);
}

#[test]
fn activate_limit_is_once_per_turn() {
    let mut g = game(4105);
    set_board(&mut g, 0, &["BG34_950", "PREVIEW_039"]);
    let v = me(&g);
    assert_eq!(v["board"][0]["activate_max"], 1);
    assert_eq!(v["board"][0]["activate_per"], "turn");
    assert_eq!(v["board"][0]["activations"], 0);
    assert_eq!(v["board"][1]["activate_max"], Value::Null);
}

#[test]
fn locked_hand_cards_say_why() {
    let mut g = game(4106);
    for _ in 0..3 {
        give(&mut g, 0, "BG36_345");
    }
    let tier = db().get(cid("BG36_345")).tier as i32;
    g.players[0].tier = 1;
    {
        let h = &mut g.players[0].hand;
        h[0].locked = 1;
        h[0].held = true;
        h[0].held_gold = 30;
        h[0].held_by = Some(cid("PREVIEW_301p"));
        h[1].locked = 1;
        h[1].held = true;
        h[1].held_gold = 0;
        h[1].held_by = Some(cid("BG22_HERO_201p"));
        h[2].locked = 2;
    }
    let v = me(&g);
    let h = &v["hand"];
    assert_eq!(h[0]["lock_reason"], "gold");
    assert_eq!(h[0]["lock_left"], 30);
    assert_eq!(h[0]["held_by"]["id"], "PREVIEW_301p");
    assert_eq!(h[1]["lock_reason"], "tier");
    assert_eq!(h[1]["lock_tier"], tier);
    assert_eq!(h[1]["lock_left"], (tier - 1).max(0));
    assert_eq!(h[1]["held_by"]["id"], "BG22_HERO_201p");
    assert_eq!(h[2]["lock_reason"], "turns");
    assert_eq!(h[2]["lock_left"], 2);
    assert_eq!(h[2]["held_by"], Value::Null);
}

#[test]
fn eternus_records_what_holds_the_cards() {
    let mut g = game(37303);
    g.players[0].set_hero_power(0, cid("PREVIEW_301p"));
    g.with_recruit(0, |c| {
        c.run_player_hook(0, |s| s.start_of_turn, "start of turn")
    });
    let Some(Pending::Timewarp {
        options, chronum, ..
    }) = g.players[0].pending.last().cloned()
    else {
        panic!("expected the Timewarp")
    };
    let i = options
        .iter()
        .position(|(item, cost)| item.as_minion().is_some() && *cost <= chronum)
        .expect("an affordable minion");
    let bought = options[i].0.card();
    g.apply(0, Action::Choose(i)).unwrap();
    finish_timewarp(&mut g, 0);
    g.apply(0, Action::EndTurn).unwrap();
    let v = me(&g);
    let card = v["hand"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["cid"] == bought.0)
        .unwrap()
        .clone();
    assert_eq!(card["lock_reason"], "gold");
    assert_eq!(card["lock_left"], 45);
    assert_eq!(card["held_by"]["id"], "PREVIEW_301p");
}

#[test]
fn scaling_cards_show_their_current_numbers() {
    let mut g = game(4107);
    set_board(&mut g, 0, &["PREVIEW_032", "PREVIEW_133"]);
    g.players[0].stats.elementals_played = 2;
    g.players[0].board[1].counter = 1; // one turn on the board: +2 Tiers (user 11-27)
    give(&mut g, 0, "PREVIEW_002");
    g.players[0].stats.tavern_spells_cast_turn = 1;
    let v = me(&g);
    let up = &v["board"][0];
    assert_eq!(up["live_text"], true);
    assert!(
        up["text"].as_str().unwrap().contains("+6/+6"),
        "{}",
        up["text"]
    );
    assert!(up["text_zh"].as_str().unwrap().contains("+6/+6"));
    let scout = &v["board"][1];
    assert!(
        scout["text"].as_str().unwrap().contains("Tier 4"),
        "{}",
        scout["text"]
    );
    assert!(scout["text_zh"].as_str().unwrap().contains("等级4"));
    let recruit = &v["hand"][0];
    assert!(
        recruit["text"].as_str().unwrap().contains("+12/+12"),
        "{}",
        recruit["text"]
    );
}
