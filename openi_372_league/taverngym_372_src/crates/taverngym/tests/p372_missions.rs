//! Every Mission card of the 37.2 pool: driving its condition moves `mission_progress` in the
//! view from 0 to the goal, then `mission_done`; the "(N left!)" text counts down live.

mod common;
use common::*;
use serde_json::Value;
use taverngym::debug::view;
use taverngym::state::ShopSlot;

const SKELETON: &str = "BG_ICC_026t";
const BANANA: &str = "BG28_897";
const SATELLITE: &str = "BG31_171t";
const GEM: &str = "BG20_GEM";

fn board_view(g: &Game, i: usize) -> Value {
    view(g, 0)["me"]["board"][i].clone()
}

/// The view of board slot `i` shows `n` of `goal` (done once n reaches it), and a "(N left!)"
/// text counts down with it.
fn check(g: &Game, i: usize, n: i32, goal: i32) {
    let v = board_view(g, i);
    let id = v["id"].clone();
    assert_eq!(v["mission_goal"], goal, "{id}: goal");
    assert_eq!(v["mission_progress"], n.min(goal), "{id}: progress");
    assert_eq!(v["mission_done"], n >= goal, "{id}: done");
    let card = db().get(db().id(v["id"].as_str().unwrap()));
    if card.text.contains("left!)") {
        let zh = v["text_zh"].as_str().unwrap();
        let en = v["text"].as_str().unwrap();
        assert_eq!(left_in(zh, "还剩"), Some((goal - n).max(0)), "{id}: {zh}");
        assert_eq!(left_in(en, "("), Some((goal - n).max(0)), "{id}: {en}");
    }
}

/// The number right after the last `mark` in `text`.
fn left_in(text: &str, mark: &str) -> Option<i32> {
    let at = text.rfind(mark)? + mark.len();
    let digits: String = text[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

#[test]
fn obsessive_artisan_counts_bought_cards() {
    let mut g = game(3701);
    set_board(&mut g, 0, &["PREVIEW_037"]);
    g.players[0].gold = 99;
    check(&g, 0, 0, 5);
    for k in 1..=5 {
        let m = minion(&mut g, 0, SKELETON);
        g.players[0].shop = vec![ShopSlot::new(m.eid, Item::Minion(m))];
        g.apply(0, Action::Buy(0)).unwrap();
        check(&g, 0, k, 5);
    }
    assert!(matches!(
        g.players[0].pending.last(),
        Some(Pending::Discover { .. })
    ));
}

#[test]
fn bot_launcher_counts_friendly_shields_lost() {
    let mut g = game(3702);
    set_board(&mut g, 0, &["PREVIEW_004", SKELETON]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[1].set_stats(1, 100);
    g.players[1].board[0].set_stats(1, 500);
    {
        let mut c = combat_ctx(&mut g);
        let (sk, foe) = (c.boards[0][1].eid, c.boards[1][0].eid);
        for _ in 0..5 {
            c.give_kw(sk, Kw::DIVINE_SHIELD);
            taverngym::combat::do_attack(&mut c, 1, foe, sk);
        }
    }
    check(&g, 0, 5, 5);
}

#[test]
fn crafty_cookfire_counts_bonus_keywords() {
    let mut g = game(3703);
    set_board(&mut g, 0, &["PREVIEW_006", SKELETON, SKELETON]);
    let (a, b) = (g.players[0].board[1].eid, g.players[0].board[2].eid);
    let kws = [Kw::TAUNT, Kw::DIVINE_SHIELD, Kw::REBORN, Kw::WINDFURY];
    for (k, (t, kw)) in [a, b]
        .iter()
        .flat_map(|t| kws.iter().map(move |k| (*t, *k)))
        .enumerate()
    {
        g.with_recruit(0, |c| c.give_kw(t, kw));
        check(&g, 0, k as i32 + 1, 8);
    }
}

#[test]
fn crypt_crawler_counts_friendly_deaths() {
    let mut g = game(3704);
    set_board(&mut g, 0, &["PREVIEW_008"]);
    set_board(&mut g, 1, &[SKELETON]);
    {
        let mut c = combat_ctx(&mut g);
        for _ in 0..18 {
            let m = c.new_minion(0, cid(SKELETON));
            let e = c.summon(0, 1, m).unwrap();
            c.destroy(e);
            c.resolve_deaths();
        }
    }
    check(&g, 0, 18, 18);
}

#[test]
fn greymist_infiltrator_counts_damage_taken() {
    let mut g = game(3705);
    set_board(&mut g, 0, &["PREVIEW_027"]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[0].set_stats(1, 500);
    g.players[1].board[0].set_stats(4, 500);
    {
        let mut c = combat_ctx(&mut g);
        let (me, foe) = (c.boards[0][0].eid, c.boards[1][0].eid);
        for _ in 0..5 {
            taverngym::combat::do_attack(&mut c, 1, foe, me);
        }
    }
    check(&g, 0, 20, 20);
}

#[test]
fn imp_erial_counts_attacks_on_it() {
    let mut g = game(3706);
    set_board(&mut g, 0, &["PREVIEW_031"]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[0].set_stats(1, 500);
    g.players[1].board[0].set_stats(1, 500);
    {
        let mut c = combat_ctx(&mut g);
        let (me, foe) = (c.boards[0][0].eid, c.boards[1][0].eid);
        for _ in 0..5 {
            taverngym::combat::do_attack(&mut c, 1, foe, me);
        }
    }
    check(&g, 0, 5, 5);
}

#[test]
fn loti_counts_damage_dealt() {
    let mut g = game(3707);
    set_board(&mut g, 0, &["PREVIEW_034"]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[0].set_stats(10, 500);
    g.players[1].board[0].set_stats(1, 500);
    {
        let mut c = combat_ctx(&mut g);
        let (me, foe) = (c.boards[0][0].eid, c.boards[1][0].eid);
        for _ in 0..6 {
            taverngym::combat::do_attack(&mut c, 0, me, foe);
        }
    }
    check(&g, 0, 60, 60);
}

#[test]
fn thorn_witch_counts_spells_cast_on_it() {
    let mut g = game(3708);
    set_board(&mut g, 0, &["PREVIEW_056"]);
    for k in 1..=8 {
        give(&mut g, 0, GEM);
        cast_on(&mut g, 0, 0);
        check(&g, 0, k, 8);
    }
}

#[test]
fn cutlassier_counts_cards_added() {
    let mut g = game(3709);
    set_board(&mut g, 0, &["PREVIEW_113"]);
    for k in 1..=15 {
        if g.players[0].hand.len() >= 9 {
            g.players[0].hand.clear();
        }
        give(&mut g, 0, BANANA);
        check(&g, 0, k, 15);
    }
}

#[test]
fn muscle_o_tron_counts_magnetized_mechs() {
    let mut g = game(3710);
    set_board(&mut g, 0, &["PREVIEW_119"]);
    g.players[0].board[0].races = Races::MECH;
    for k in 1..=3 {
        give(&mut g, 0, SATELLITE);
        let hand = g.players[0].hand.len() - 1;
        g.apply(0, Action::Magnetize { hand, board: 0 }).unwrap();
        check(&g, 0, k, 3);
    }
}

#[test]
fn treasure_parrot_counts_damage_dealt() {
    let mut g = game(3711);
    set_board(&mut g, 0, &["BG36_763"]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[0].set_stats(7, 500);
    g.players[1].board[0].set_stats(1, 500);
    {
        let mut c = combat_ctx(&mut g);
        let (me, foe) = (c.boards[0][0].eid, c.boards[1][0].eid);
        for _ in 0..5 {
            taverngym::combat::do_attack(&mut c, 0, me, foe);
        }
    }
    check(&g, 0, 35, 35);
}

#[test]
fn imp_erial_progress_survives_a_real_combat() {
    let mut g = game(3712);
    set_board(&mut g, 0, &["PREVIEW_031"]);
    set_board(&mut g, 1, &[SKELETON, SKELETON, SKELETON]);
    g.players[0].board[0].set_stats(1, 500);
    for m in g.players[1].board.iter_mut() {
        m.set_stats(1, 1);
    }
    g.cfg.record_log = true;
    fight(&mut g);
    let n = g.players[0].board[0].counter;
    assert!(n >= 1, "attacked in the fight");
    check(&g, 0, n, 5);
    // The replay frames count up too.
    let seen: Vec<i32> = g
        .last_frames
        .iter()
        .filter_map(|f| f.boards[0].first().map(|m| m.counter))
        .collect();
    assert_eq!(seen.first(), Some(&0));
    assert_eq!(seen.last(), Some(&n));
}

#[test]
fn artisan_progress_through_full_turns() {
    let mut g = game(3713);
    g.players[0].gold = 99;
    let m = minion(&mut g, 0, "PREVIEW_037");
    g.players[0].shop = vec![ShopSlot::new(m.eid, Item::Minion(m))];
    g.apply(0, Action::Buy(0)).unwrap();
    play_last(&mut g, 0);
    check(&g, 0, 0, 5);
    end_turn_all(&mut g);
    g.players[0].gold = 99;
    g.apply(0, Action::Buy(0)).unwrap();
    check(&g, 0, 1, 5);
}

#[test]
fn ambitious_cannoneer_completes_at_seven_attack() {
    let mut g = game(3714);
    set_board(&mut g, 0, &["PREVIEW_001"]);
    let eot = |g: &mut Game| {
        g.with_recruit(0, |c| c.run_board_hook(0, |s| s.end_of_turn, 1, "end of turn"))
    };
    eot(&mut g);
    check(&g, 0, 0, 1);
    g.players[0].board[0].atk = 7;
    eot(&mut g);
    check(&g, 0, 1, 1);
}

#[test]
fn patron_gatherer_completes_on_a_full_warband() {
    let mut g = game(3715);
    set_board(
        &mut g,
        0,
        &["PREVIEW_042", SKELETON, SKELETON, SKELETON, SKELETON, SKELETON],
    );
    check(&g, 0, 0, 1);
    give(&mut g, 0, SKELETON);
    play_last(&mut g, 0);
    check(&g, 0, 1, 1);
}
