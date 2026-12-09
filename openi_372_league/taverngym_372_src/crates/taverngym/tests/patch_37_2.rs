//! Patch 37.2 rules (official early look of 2026-11-23): the Resilient keyword, the Bonus
//! Keyword pool (Resilient in, Stealth out), the Deity summon rule and the timing of "once you
//! have space" effects.

mod common;
use common::*;
use taverngym::engine::SpaceReq;

const SKELETON: &str = "BG_ICC_026t";
const TENTACLE: &str = "BGFYM_002t"; // an Aberration token

#[test]
fn resilient_halves_the_damage_of_an_attack_rounded_up() {
    let mut g = game(1);
    set_board(&mut g, 0, &[SKELETON]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[0].set_stats(7, 50);
    g.players[1].board[0].set_stats(5, 50);
    g.players[1].board[0].give(Kw::RESILIENT);
    let mut c = combat_ctx(&mut g);
    let (a, d) = (c.boards[0][0].eid, c.boards[1][0].eid);
    taverngym::combat::do_attack(&mut c, 0, a, d);
    assert_eq!(c.boards[1][0].hp, 50 - 4, "7 damage halved, rounded up");
    assert_eq!(c.boards[0][0].hp, 50 - 5, "the attacker takes the full counter-damage");
    // Resilient only helps when attacked: attacking, it takes full damage.
    taverngym::combat::do_attack(&mut c, 1, d, a);
    assert_eq!(c.boards[1][0].hp, 46 - 7);
    assert_eq!(c.boards[0][0].hp, 45 - 5);
}

#[test]
fn resilient_replaces_stealth_in_the_bonus_keyword_pool() {
    assert!(Kw::BONUS.contains(&Kw::RESILIENT));
    assert!(!Kw::BONUS.contains(&Kw::STEALTH));
    assert_eq!(Kw::from_name("RESILIENT"), Kw::RESILIENT);
    // The observation layout of the baseline is unchanged: 12 keyword bits.
    assert_eq!(Kw::OBS_COUNT, 12);
    assert!(Kw::RESILIENT.0 >= 1 << Kw::OBS_COUNT);
}

#[test]
fn the_deity_needs_four_dead_aberrations_and_comes_where_the_last_one_died() {
    let mut g = game(3);
    set_board(
        &mut g,
        0,
        &[SKELETON, TENTACLE, TENTACLE, TENTACLE, TENTACLE, SKELETON],
    );
    set_board(&mut g, 1, &[SKELETON]);
    // 36.6.3 defaults: at the far right.
    {
        let mut c = combat_ctx(&mut g);
        for _ in 0..4 {
            let e = c.boards[0][1].eid;
            c.destroy(e);
            c.resolve_deaths();
        }
        assert_eq!(c.cs[0].deity_eid, c.boards[0][2].eid, "36.6.3: far right");
    }
    // 37.2: where the most recent Aberration died (official preview).
    g.cfg.deity_at_last_death = true;
    let mut c = combat_ctx(&mut g);
    for n in 1..=4 {
        let e = c.boards[0][1].eid;
        c.destroy(e);
        c.resolve_deaths();
        if n < 4 {
            assert_eq!(c.cs[0].deity_eid, 0, "{n} Aberrations died: no Deity yet");
        }
    }
    assert_eq!(c.boards[0].len(), 3);
    assert_eq!(
        c.cs[0].deity_eid, c.boards[0][1].eid,
        "the Deity stands where the last Aberration died, between the two Skeletons"
    );
}

#[test]
fn once_you_have_space_effects_wait_for_start_of_combat_to_finish() {
    let mut g = game(4);
    set_board(&mut g, 0, &[SKELETON]);
    set_board(&mut g, 1, &[SKELETON]);
    let mut c = combat_ctx(&mut g);
    c.soc_hold = true;
    let m = c.new_minion(0, cid(SKELETON));
    c.when_space(0, SpaceReq::Minion(m));
    assert_eq!(c.boards[0].len(), 1, "held while Start of Combat effects resolve");
    c.soc_hold = false;
    c.flush_waiting();
    assert_eq!(c.boards[0].len(), 2);
}

// ------------------------------------------------------------------ the 37.2 rules preset

/// `common::game` under the 37.2 preset (the rule switches are read as the game runs).
fn game_37_2(seed: u64) -> Game {
    let mut g = game(seed);
    g.cfg = RulesConfig {
        aberration_forced: true,
        triple_copies: g.cfg.triple_copies,
        ..RulesConfig::patch_37_2()
    };
    g
}

/// Everyone spends a Timewarp visit (there is no leaving), answers other choices with option 0
/// and ends the turn.
fn next_turn(g: &mut Game) {
    for p in 0..8 {
        g.players[p].health = 200;
        while let Some(pd) = g.players[p].pending.last() {
            let i = if matches!(pd, Pending::Timewarp { .. }) {
                (0..pd.len()).find(|i| g.option_legal(p, *i)).unwrap()
            } else {
                0
            };
            g.apply(p, Action::Choose(i)).unwrap();
        }
        if g.needs_action(p) {
            g.apply(p, Action::EndTurn).unwrap();
        }
    }
}

fn json(c: &RulesConfig) -> serde_json::Value {
    serde_json::to_value(c).unwrap()
}

fn timewarp_visit(g: &Game) -> Option<bool> {
    g.players[0].pending.iter().find_map(|x| match x {
        Pending::Timewarp { major, .. } => Some(*major),
        _ => None,
    })
}

fn trinket_offer(g: &Game) -> bool {
    g.players[0]
        .pending
        .iter()
        .any(|x| matches!(x, Pending::Trinket { .. }))
}

#[test]
fn the_preset_is_a_config_field_with_overrides() {
    let cfg = RulesConfig::from_json(r#"{"preset": "37.2"}"#).unwrap();
    assert_eq!(json(&cfg), json(&RulesConfig::patch_37_2()));
    assert!(cfg.timewarp_enabled && cfg.timewarp_turns == [6, 9] && cfg.timewarp_chronum == 2);
    assert_eq!((cfg.lesser_trinket_turn, cfg.greater_trinket_turn), (0, 0));
    assert_eq!(cfg.dark_gift_uses, 0);
    assert!(cfg.deity_at_last_death && !RulesConfig::default().deity_at_last_death);
    let cfg = RulesConfig::from_json(r#"{"preset": "37.2", "timewarp_chronum": 3}"#).unwrap();
    assert!(cfg.timewarp_enabled && cfg.timewarp_chronum == 3);
    let old = RulesConfig::from_json(r#"{"preset": "36.6.3"}"#).unwrap();
    assert_eq!(json(&old), json(&RulesConfig::default()));
    assert!(RulesConfig::from_json(r#"{"preset": "99.9"}"#).is_err());
    // The whole default config plus the preset (what the platform sends): the preset wins
    // over the keys that only repeat a default.
    let mut all = json(&RulesConfig::default());
    all["preset"] = "37.2".into();
    all["num_players"] = json(&RulesConfig::default())["num_players"].clone();
    let cfg = RulesConfig::from_json(&all.to_string()).unwrap();
    assert_eq!(json(&cfg), json(&RulesConfig::patch_37_2()));
}

#[test]
fn a_37_2_game_visits_the_timewarp_on_turns_6_and_9_without_season_trinkets_or_dark_gifts() {
    let mut g = game_37_2(5);
    while g.turn < 10 {
        let turn = g.turn;
        let want = match turn {
            6 => Some(false),
            9 => Some(true),
            _ => None,
        };
        assert_eq!(timewarp_visit(&g), want, "turn {turn}");
        assert!(!trinket_offer(&g), "turn {turn}: no season-wide trinket offer");
        g.players[0].gold = 10;
        assert!(!g.can_dark_gift(0), "turn {turn}: no season-wide Dark Gift");
        next_turn(&mut g);
        assert_eq!(g.turn, turn + 1);
    }
}

#[test]
fn the_36_6_3_defaults_still_offer_trinkets_and_dark_gifts() {
    let mut g = game(5);
    let (mut trinkets, mut gifts) = (vec![], false);
    while g.turn < 10 {
        let turn = g.turn;
        assert_eq!(timewarp_visit(&g), None);
        if trinket_offer(&g) {
            trinkets.push(turn);
        }
        g.players[0].gold = 10;
        gifts |= g.can_dark_gift(0);
        next_turn(&mut g);
    }
    // The offers of Turns 6 and 9 (the trinket picked on Turn 6 may bring more, as Ornate Clock or
    // Trip Vouchers do).
    assert_eq!(trinkets.first(), Some(&6));
    assert!(trinkets.contains(&9), "{trinkets:?}");
    assert!(gifts);
}

#[test]
fn marin_buttons_and_xavius_keep_their_own_trinkets_and_dark_gifts_in_37_2() {
    // Marin: a Lesser Trinket on Turn 5; Buttons: a Greater one on Turn 8; Xavius: a Dark Gift
    // minion every 4 turns.
    for (power, at) in [("BG30_HERO_304p", 5), ("BG32_HERO_002p", 8), ("BG36_HERO_105p", 4)] {
        let mut g = game_37_2(6);
        g.players[0].powers.clear();
        g.players[0].set_hero_power(0, cid(power));
        while g.turn < at {
            assert!(!trinket_offer(&g), "{power} turn {}", g.turn);
            next_turn(&mut g);
        }
        if power == "BG36_HERO_105p" {
            let Some(Pending::Discover { source, options }) = g.players[0].pending.last() else {
                panic!("Xavius: expected a Dark Gift Discover on turn {at}")
            };
            assert_eq!(*source, cid(power));
            assert!(options.iter().all(|o| {
                o.as_minion().is_some_and(|m| !m.attached.is_empty())
            }));
        } else {
            assert!(trinket_offer(&g), "{power}: a trinket offer on turn {at}");
        }
    }
}

// ------------------------------------------------------------------ N'Zoth, the third Deity

#[test]
fn nzoth_awakens_after_three_aberrations_with_taunt_and_returns_to_sleep() {
    let mut g = game(7);
    let nzoth = cid("PREVIEW_077");
    {
        let d = g.players[0].deity.as_mut().unwrap();
        d.card = nzoth;
        d.atk = 5;
        d.hp = 5;
    }
    set_board(&mut g, 0, &[TENTACLE; 6]);
    set_board(&mut g, 1, &[SKELETON]);
    let mut c = combat_ctx(&mut g);
    let kill_tentacle = |c: &mut Ctx| {
        let e = c.boards[0]
            .iter()
            .find(|m| m.is_card(TENTACLE))
            .map(|m| m.eid)
            .unwrap();
        c.destroy(e);
        c.resolve_deaths();
    };
    kill_tentacle(&mut c);
    kill_tentacle(&mut c);
    assert_eq!(c.cs[0].deity_eid, 0, "two Aberrations died: asleep");
    kill_tentacle(&mut c);
    let e = c.cs[0].deity_eid;
    let m = c.minion(e).expect("N'Zoth awakens after 3").clone();
    assert!(m.card == nzoth && m.has(Kw::TAUNT));
    assert_eq!((m.atk, m.hp), (5, 5));
    // It dies: back to sleep, and its own death is not one of the next three.
    c.destroy(e);
    c.resolve_deaths();
    assert!(!c.cs[0].deity_awakened);
    assert_eq!(c.cs[0].aberration_deaths, 0);
    kill_tentacle(&mut c);
    kill_tentacle(&mut c);
    assert!(!c.boards[0].iter().any(|m| m.card == nzoth));
    kill_tentacle(&mut c);
    assert!(c.boards[0].iter().any(|m| m.card == nzoth), "reawakened");
}

#[test]
fn cleave_with_venomous_spares_the_neighbours_and_resilient_halves_the_splash() {
    let mut g = game(8);
    set_board(&mut g, 0, &[SKELETON]);
    set_board(&mut g, 1, &[SKELETON, SKELETON, SKELETON]);
    g.players[0].board[0].set_stats(7, 50);
    g.players[0].board[0].give(Kw::CLEAVE);
    g.players[0].board[0].give(Kw::VENOMOUS);
    for m in g.players[1].board.iter_mut() {
        m.set_stats(1, 50);
    }
    g.players[1].board[2].give(Kw::RESILIENT);
    let mut c = combat_ctx(&mut g);
    let (a, mid) = (c.boards[0][0].eid, c.boards[1][1].eid);
    taverngym::combat::do_attack(&mut c, 0, a, mid);
    assert!(c.boards[1][1].destroyed, "Venomous destroys the attacked minion");
    assert!(!c.boards[1][0].destroyed && !c.boards[1][2].destroyed);
    assert_eq!(c.boards[1][0].hp, 50 - 7);
    assert_eq!(c.boards[1][2].hp, 50 - 4, "a Resilient neighbour takes half");
    assert!(!c.boards[0][0].has(Kw::VENOMOUS), "used up on the target");
}

/// Every script registers once: a card scripted in two content files panics here (and in
/// every game), so this fails fast after a merge.
#[test]
fn the_script_registry_builds() {
    let r = taverngym::script::registry();
    assert!(r.script(cid("BGS_078")).is_some(), "Monstrous Macaw");
    assert!(r.script(cid("PREVIEW_077")).is_some(), "N'Zoth");
}

/// Fuzz finding: a player never has more than 3 Quests at a time.
#[test]
fn a_fourth_quest_is_not_taken() {
    let mut g = game(9);
    g.with_recruit(0, |c| {
        for _ in 0..4 {
            c.start_quest(0, cid("BG24_Quest_352"), cid("BG24_Reward_719"));
        }
    });
    assert_eq!(g.players[0].quests.len(), 3);
}

// ------------------------------------------------------------------ Timewarp minion types

/// The types of the new Timewarp minions (user-reviewed table, 11-23): data and offers.
#[test]
fn new_timewarp_minions_carry_their_types_and_all_type_cards_go_to_any_typed_player() {
    let d = db();
    let races = |id: &str| d.get(cid(id)).races;
    assert_eq!(races("PREVIEW_119"), Races::MECH, "Muscle-o-Tron");
    assert_eq!(races("PREVIEW_107"), Races::DEMON, "Assistant");
    assert_eq!(races("PREVIEW_235"), Races::ABERRATION, "Spawn of N'Zoth (Deity card)");
    assert_eq!(races("PREVIEW_221"), Races::MURLOC.union(Races::MECH), "Mecherel");
    assert!(races("PREVIEW_115").is_none(), "Fruit Vendor has no type");
    for id in ["PREVIEW_106", "PREVIEW_201", "PREVIEW_228", "PREVIEW_241"] {
        assert_eq!(races(id), Races::ALL, "{id}: names with Amalgam are all types");
        // Neutral for the offer rules, like a trinket without a type: anyone may be offered it.
        assert!(d.get(cid(id)).tw_types.is_none());
        assert_eq!(d.get(d.golden_of(cid(id))).races, Races::ALL, "{id} golden");
    }
    // A player "in" one type (three minions of it, in the lobby) is offered the all-type cards
    // of the Major Timewarp, whatever that type is, and so is a player with no typed minion at
    // all (`Races::NONE`: a warband of typeless minions); typed cards of another type are not.
    for (ty, body) in [
        (Races::BEAST, "PREVIEW_066"),
        (Races::DEMON, "PREVIEW_029"),
        (Races::NONE, "PREVIEW_037"),
    ] {
        let mut g = game(31);
        g.lobby_races = if ty.is_none() { Races::BEAST } else { ty };
        set_board(&mut g, 0, &[body, body, body]);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..300 {
            let offer = g.with_recruit(0, |c| taverngym::content::timewarp::offer(c, 0, true));
            for (item, _) in offer {
                let def = d.get(item.card());
                // (A hero tied to a type may also be offered that type's cards.)
                assert!(
                    def.tw_types.is_none() || def.tw_types.intersects(g.lobby_races),
                    "{} offered to a {ty:?} player",
                    def.name
                );
                if ty.is_none() {
                    assert!(def.tw_types.is_none(), "{}: no typed minion", def.name);
                }
                seen.insert(def.id.clone());
            }
        }
        assert!(
            ["PREVIEW_201", "PREVIEW_228", "PREVIEW_241"]
                .iter()
                .any(|id| seen.contains(*id)),
            "{ty:?}: an all-type card is offered"
        );
    }
}

/// Every Mission card has its goal in the view table (the web UI shows progress from it).
#[test]
fn every_mission_card_has_a_goal_for_the_view() {
    for c in db().iter().filter(|c| c.text.contains("Mission:")) {
        assert!(
            taverngym::content::preview::mission_goal(c.cid).is_some(),
            "{} {} has no mission goal",
            c.id,
            c.name
        );
    }
}

/// The 37.2 Timewarp pools: 98 Minor and 109 Major cards. Timewarped Murcules and Timewarped
/// Nest Swarmer stay in: the official 37.2 removed list
/// (https://hearthstone.blizzard.com/en-us/news/24316976) does not include them (user, 11-24:
/// put them back).
#[test]
fn the_timewarp_pools_have_the_official_card_counts() {
    let count = |tier: u8| {
        db().iter()
            .filter(|c| c.pools.timewarp && c.normal.is_none() && c.tier == tier)
            .count()
    };
    assert_eq!((count(3), count(5)), (98, 109));
    for id in ["BG34_Giant_207", "BG34_Giant_687"] {
        assert!(db().get(cid(id)).pools.timewarp, "{id}");
    }
}

#[test]
fn random_and_discovered_spells_never_give_invoke_the_devourer() {
    // Invoke the Devourer (EBG_Spell_032) is never generated by "get a random Tavern spell" or a
    // Discover; it can still show up in the Tavern.
    let devourer = cid("EBG_Spell_032");
    let mut in_tavern = false;
    for seed in 0..200 {
        let mut g = game(seed);
        g.players[0].tier = 6;
        if !g.spell_universe.contains(&devourer) {
            g.spell_universe.push(devourer);
        }
        for _ in 0..20 {
            let s = g.with_recruit(0, |c| c.random_spell(|d| d.tier <= 6));
            assert_ne!(s, Some(devourer), "seed {seed}");
        }
        g.with_recruit(0, |c| c.discover_spell(0, devourer, 3, |d| d.tier == 5));
        if let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() {
            assert!(options.iter().all(|o| o.card() != devourer), "seed {seed}");
        }
        g.players[0].pending.clear();
        let t = g.with_recruit(0, |c| c.draw_pool_spell(|d| d.tier == 5));
        in_tavern |= t == Some(devourer);
    }
    assert!(in_tavern, "the Tavern still offers it");
}

/// The Amalgam-named Timewarp minions are all-type minions in play: every type's buffs reach
/// them (Tavern spells, "this game" bonuses, Tavern auras), while the Timewarp offer treats
/// them as neutral (no `tw_types`).
#[test]
fn amalgam_named_timewarp_minions_are_every_type_in_play() {
    const AMALGAM: &str = "PREVIEW_106"; // Timewarped Amalgam of the Deep, 5/6
    let mut g = game(41);
    set_board(&mut g, 0, &[AMALGAM, "PREVIEW_106_G"]);
    // Every "friendly <type>" check counts it.
    for r in Races::ALL.iter() {
        let n = g.with_recruit(0, |c| c.friendly_where(0, |m| m.is(r)).len());
        assert_eq!(n, 2, "{r:?}");
    }
    // A Beast buff: Goldrinn's Blessing (your Beasts have +1/+1 this game).
    give(&mut g, 0, "PREVIEW_069");
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(6, 7), (11, 13)]);
    // A Murloc buff: Deepwater Clan (a minion +2/+2, then your Murlocs +2/+2).
    give(&mut g, 0, "BG35_149");
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0), vec![(6 + 4, 7 + 4), (11 + 2, 13 + 2)]);
    // Tavern auras of any type: Elementals and "Murlocs in the Tavern have +2/+3".
    g.players[0].stats.tavern_elemental_atk = 1;
    g.players[0].stats.tavern_elemental_hp = 1;
    g.players[0].stats.tavern_race.push((Races::MURLOC.0, 2, 3));
    let m = g.with_recruit(0, |c| {
        let mut m = c.new_minion(0, cid(AMALGAM));
        let base = (m.atk, m.hp);
        c.apply_tavern_buffs(0, &mut m);
        (m.atk - base.0, m.hp - base.1)
    });
    assert_eq!(m, (1 + 2, 1 + 3));
    // The Timewarp offer treats it as neutral.
    assert!(db().get(cid(AMALGAM)).tw_types.is_none());
    assert_eq!(db().get(cid(AMALGAM)).races, Races::ALL);
}

/// The view lists a minion's gained Deathrattles (one entry per gain).
#[test]
fn the_view_shows_gained_deathrattles() {
    let mut g = game(51);
    set_board(&mut g, 0, &[SKELETON, SKELETON]);
    for _ in 0..3 {
        give(&mut g, 0, "PREVIEW_075"); // Unholy Ritual
        cast_on(&mut g, 0, 0);
    }
    let v = taverngym::debug::minion_json(&g.players[0].board[0]);
    let drs = v["gained_dr"].as_array().unwrap();
    assert_eq!(drs.len(), 3);
    assert!(drs.iter().all(|d| d["id"] == "PREVIEW_075"));
    assert_eq!(v["temp_dr"], 0);
    let plain = taverngym::debug::minion_json(&g.players[0].board[1]);
    assert_eq!(plain["gained_dr"].as_array().unwrap().len(), 0);
}

/// Armor of the two new heroes (official hero select screen): Vanessa 15, Eternus 18.
#[test]
fn the_new_heroes_have_their_official_armor() {
    assert_eq!(db().get(cid("PREVIEW_300")).armor, 15, "Vanessa the Ringleader");
    assert_eq!(db().get(cid("PREVIEW_301")).armor, 18, "Eternus");
}

/// The view names what an action set off in the recruit phase: Disguised Graverobber destroys
/// a Timewarped Warghoul standing next to a Deathrattle minion.
#[test]
fn the_view_lists_the_recruit_events_of_the_last_action() {
    const BONEHEAD: &str = "BG28_300"; // Deathrattle: summon two Skeletons
    const WARGHOUL: &str = "BG34_Giant_331"; // Deathrattle: trigger an adjacent Deathrattle
    let mut g = game(61);
    g.cfg.record_log = true;
    set_board(&mut g, 0, &[BONEHEAD, WARGHOUL]);
    let (bone, ghoul) = (g.players[0].board[0].eid, g.players[0].board[1].eid);
    give(&mut g, 0, "BG28_303"); // Disguised Graverobber: destroy a friendly Undead
    let hand = g.players[0].hand.len() - 1;
    g.apply(0, Action::Play { hand, pos: 2 }).unwrap();
    let Some(Pending::Target { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a target choice")
    };
    let i = options.iter().position(|e| *e == ghoul).unwrap();
    g.apply(0, Action::Choose(i)).unwrap();
    let v = taverngym::debug::view(&g, 0);
    let ev = v["me"]["recruit_events"].as_array().unwrap().clone();
    let has = |kind: &str, src: &str, tgt: Option<u32>| {
        ev.iter().any(|e| {
            e["kind"] == kind
                && e["source_card"]["id"] == src
                && tgt.is_none_or(|t| e["target_eid"] == t)
        })
    };
    assert!(has("battlecry", "BG28_303", Some(ghoul)), "{ev:?}");
    assert!(ev.iter().any(|e| e["kind"] == "death" && e["source_eid"] == ghoul));
    // The Warghoul's own Deathrattle, then the Bonehead's, triggered by the Warghoul.
    assert!(ev.iter().any(|e| e["kind"] == "deathrattle" && e["source_eid"] == ghoul));
    assert!(has("deathrattle", WARGHOUL, Some(bone)), "{ev:?}");
    let skeletons = ev
        .iter()
        .filter(|e| e["kind"] == "summon" && e["target_card"]["id"] == "BG_ICC_026t")
        .count();
    assert_eq!(skeletons, 2);
    // The next action starts a new list.
    g.players[0].gold = 10;
    g.apply(0, Action::Refresh).unwrap();
    let v = taverngym::debug::view(&g, 0);
    assert!(
        v["me"]["recruit_events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["kind"] != "death")
    );
}

/// A card whose text says its effect improves shows its current numbers (live text).
#[test]
fn improving_cards_show_their_current_numbers() {
    use taverngym::script::{Shown, script};
    // Every card of a pool (and every preview card) with such a text has a `shown` hook.
    let missing: Vec<String> = db()
        .iter()
        .filter(|c| {
            let p = c.pools;
            p.minion || p.tier7 || p.spell || p.trinket || p.timewarp || c.id.starts_with("PREVIEW_")
        })
        .filter(|c| {
            let t = c.text.as_str();
            t.contains("mprove") || t.contains("Upgrades each turn")
        })
        .filter(|c| script(c.cid).is_none_or(|s| s.shown.is_none()))
        .map(|c| format!("{} {}: {}", c.id, c.name, c.text))
        .collect();
    assert!(missing.is_empty(), "no live text:\n{}", missing.join("\n"));
    // Eclectic Musician: +3/+3, improved twice -> +9/+9; Hammer Hero: +1/+1 -> +3/+3.
    let mut g = game(71);
    for (id, base) in [("PREVIEW_015", 3), ("PREVIEW_028", 1)] {
        set_board(&mut g, 0, &[id]);
        g.players[0].board[0].counter = 2;
        let m = g.players[0].board[0].clone();
        let (en, zh) = g
            .with_recruit(0, |c| {
                let sh = Shown {
                    side: 0,
                    card: m.card,
                    golden: false,
                    minion: Some(&m),
                    data: 0,
                };
                taverngym::debug::live_text(c, &sh)
            })
            .expect("live text");
        let k = base * 3;
        assert!(en.contains(&format!("+{k}/+{k}")), "{id}: {en}");
        assert!(zh.contains(&format!("+{k}/+{k}")), "{id}: {zh}");
    }
    // Musician end of turn really improves: the counter the text reads grows.
    set_board(&mut g, 0, &["PREVIEW_015"]);
    g.with_recruit(0, |c| c.run_board_hook(0, |s| s.end_of_turn, 1, "end of turn"));
    assert_eq!(g.players[0].board[0].counter, 1);
}

/// The 108 minions of the official 37.2 removed list
/// (https://hearthstone.blizzard.com/en-us/news/24316976) are out of the Tavern pool, every
/// form of them (Dark Paradox has five). Conveyor Construct is not on the list (it came back in
/// 36.6.3) and stays in, for Mech lobbies.
#[test]
fn the_official_37_2_removed_minions_are_out_and_conveyor_construct_stays() {
    const REMOVED: [&str; 108] = [
        "Air Baller",
        "Auto Accelerator",
        "Auto Reveille",
        "Azsharan Cutlassier",
        "Barrier Banshee",
        "Bile Spitter",
        "Blue Volumizer",
        "Bramble Tunneler",
        "Bronze Timewalker",
        "Bronze Warden",
        "Buzzing Vermin",
        "Cadaver Caretaker",
        "Cage Gnawer",
        "Cataclysmic Harbinger",
        "Charging Czarina",
        "Clever Castaway",
        "Crater Miner",
        "Crimson Vindicator",
        "Dark Paradox",
        "Dark Puppeteer",
        "De-volition-ist",
        "Dead Bellringer",
        "Deathstrider",
        "Deft Deserter",
        "Devout Hellcaller",
        "Drone Duplicator",
        "Drustfallen Butcher",
        "Elemental of Surprise",
        "Elite Navigator",
        "Enterprising Escapee",
        "Eredar Escapist",
        "Eternal Knight",
        "Eternal Summoner",
        "Eternal Tycoon",
        "Expert Aviator",
        "Faceless Converter",
        "Falling Sky Golem",
        "Felboar",
        "Fetid Corroder",
        "Firelands Fugitive",
        "Flittering Bat",
        "Forest Rover",
        "Friendly Geist",
        "Fruit Vendor",
        "Gearfin",
        "Gem Rat",
        "Glambot",
        "Glim Guardian",
        "Greedy Conniver",
        "Green Volumizer",
        "Heroic Broodmother",
        "Hired Mount",
        "Hoarding Hyena",
        "Holy Vanguard",
        "Hopebringer",
        "Hot-Air Surveyor",
        "Humon'gozz",
        "Ichoron the Protector",
        "Insatiable Ur'zul",
        "Kelp Keeper",
        "Leyline Surfacer",
        "Lichling Hoarder",
        "Living Prison",
        "Lurking Lionfish",
        "Magicfin Mycologist",
        "Maritime Extortionist",
        "Mind Muck",
        "Mysterious K'Thir",
        "N'raqi Frostcaller",
        "N'raqi Sapper",
        "Nadina the Red",
        "Nightmare Corroder",
        "Nightmare Par-tea Guest",
        "Parasitic Fleshling",
        "Prodigious Tusker",
        "Ravaging Scorpid",
        "Red Volumizer",
        "Refreshing Anomaly",
        "Relentless Deflector",
        "Resourceful Robot",
        "Roaring Recruiter",
        "Sacrificial Wrathguard",
        "Sewer Escapee",
        "Ship Master Eudora",
        "Silent Deliverer",
        "Sky-hatch Runaway",
        "Sly Infiltrator",
        "Snare Trapper",
        "Snarky Shark",
        "Snazzy Phantom",
        "Soulkeeping Jailer",
        "Southsea Busker",
        "Spark Snapper",
        "Suspicious Prisonguard",
        "Tasty Lobster",
        "Thorned Trailblazer",
        "Trench Fighter",
        "Turbo Hogrider",
        "Turquoise Skitterer",
        "Twilight Tidehunter",
        "Tyrael",
        "Ultraviolet Ascendant",
        "Unwilling Slacker",
        "Utility Drone",
        "Veteran Brigand",
        "Vicious Mindslasher",
        "Victorious Geomant",
        "Wolf Pup",
    ];
    let d = db();
    for name in REMOVED {
        let forms: Vec<_> = d.iter().filter(|c| c.name == name && c.normal.is_none()).collect();
        assert!(!forms.is_empty(), "{name}: no such card");
        for c in forms {
            assert!(!c.pools.minion, "{} {name} is still in the pool", c.id);
        }
    }
    assert!(d.get(cid("BG34_171")).pools.minion, "Conveyor Construct");
}

/// Timewarp offers, Discovers and random gets follow the normal Tavern's type rule: a typed
/// minion only in a lobby with its type (Timewarped Goldrinn, a Beast with no offer tag, was
/// offered in Beast-less lobbies); typeless and all-type cards stay available.
#[test]
fn timewarp_cards_of_a_type_not_in_the_lobby_are_never_generated() {
    use taverngym::content::timewarp;
    let d = db();
    let lobby = Races::DEMON
        .union(Races::MECH)
        .union(Races::MURLOC)
        .union(Races::UNDEAD)
        .union(Races::NAGA);
    let ok = |card: CardId| timewarp::type_in_lobby(d.get(d.normal_of(card)), lobby);
    assert!(!timewarp::type_in_lobby(d.get(cid("BG34_Giant_362")), lobby), "Goldrinn");
    let (mut neutral, mut all_type) = (false, false);
    for seed in 0..40 {
        let mut g = game(seed);
        g.lobby_races = lobby;
        // Typeless minions: no type to be "in", so only untagged cards pass the offer tag rule.
        set_board(&mut g, 0, &["PREVIEW_037", "PREVIEW_037", "PREVIEW_037"]);
        for major in [false, true] {
            let offer = g.with_recruit(0, |c| timewarp::offer(c, 0, major));
            for (item, _) in &offer {
                let def = d.get(item.card());
                assert!(ok(item.card()), "{} offered without {:?} in the lobby", def.name, def.races);
                neutral |= def.kind != taverngym::cards::CardKind::Minion || def.races.is_none();
                all_type |= def.races == Races::ALL;
            }
            for cost in 1..=2 {
                let found = g.with_recruit(0, |c| timewarp::discover_cards(c, 0, major, cost, 3, false));
                for card in found {
                    assert!(ok(card), "{} Discovered", d.get(card).name);
                }
            }
        }
        // Timewarped Scroll becomes a random 2-Chronum Minor Timewarp card of this lobby.
        g.players[0].hand.clear();
        give(&mut g, 0, "BG34_Treasure_610");
        for h in &g.players[0].hand {
            assert!(ok(h.item.card()), "Scroll became {}", d.get(h.item.card()).name);
        }
    }
    assert!(neutral, "typeless cards are still offered");
    assert!(all_type, "all-type cards are still offered");
}
