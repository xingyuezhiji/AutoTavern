//! Player reports of 12-01.

mod common;
use common::*;

/// Player report 12-01 (zzl, turn 12): Timewarped Engineer, Activated and then returned to the
/// hand by Repeat Customer, still could not Activate on the next turn after being played again.
/// The once-per-turn use is reset at the start of each turn for minions in the hand too.
#[test]
fn activate_used_then_returned_to_hand_is_usable_next_turn() {
    let mut g = game(1201);
    g.players[0].gold = 10;
    set_board(&mut g, 0, &["PREVIEW_211"]);
    assert!(g.can_activate(0, 0));
    g.apply(0, Action::Activate(0)).unwrap();
    assert!(!g.can_activate(0, 0), "once per turn");
    give(&mut g, 0, "BGS_Treasures_034");
    cast_on(&mut g, 0, 0);
    assert!(g.players[0].board.is_empty());
    end_turn_all(&mut g);
    g.players[0].gold = 10;
    let hand = g.players[0].hand.iter().position(|h| h.item.card() == cid("PREVIEW_211")).unwrap();
    g.apply(0, Action::Play { hand, pos: 0 }).unwrap();
    assert_eq!(g.players[0].board[0].card, cid("PREVIEW_211"));
    assert!(g.can_activate(0, 0), "a new turn: the Activate is usable again");
}

/// Player report 12-01 (我是区, turn 12): Putricide's Creation got the "your Undead have +X
/// Attack" bonus twice (502 Attack with +247, the other Undead at base + 247), from the Hero
/// Power and from Festergut alike. The Creation's two cards add their printed stats; the
/// player's bonuses apply once, to the Creation itself.
#[test]
fn putricide_creation_gets_the_undead_bonus_once() {
    let mut g = game(1202);
    let build = |g: &mut Game| {
        g.with_recruit(0, |c| {
            let mut template = c.new_minion(0, cid("BG25_HERO_100pt"));
            template.attached = vec![cid("BG25_005"), cid("BG_ICC_094")];
            taverngym::content::fresh_copy(c, 0, &template).unwrap()
        })
    };
    let plain = build(&mut g);
    g.players[0].stats.undead_atk = 10;
    g.players[0].stats.undead_hp = 3;
    let buffed = build(&mut g);
    assert_eq!(buffed.atk, plain.atk + 10);
    assert_eq!(buffed.max_hp, plain.max_hp + 3);
}

/// Player report 12-01 (zzl, turn 10): the minions in the Tavern could not be put in another
/// order (user 12-01: add it). `move_shop` reorders the Tavern for free during the turn; it is
/// not one of the flat actions (bots and the action space stay as they are).
#[test]
fn tavern_can_be_reordered() {
    let mut g = game(1203);
    let before: Vec<_> = g.players[0].shop.iter().map(|e| e.item.card()).collect();
    assert!(before.len() >= 3);
    let gold = g.players[0].gold;
    g.move_shop(0, 0, 2).unwrap();
    let after: Vec<_> = g.players[0].shop.iter().map(|e| e.item.card()).collect();
    assert_eq!(after[2], before[0]);
    assert_eq!(after[0], before[1]);
    assert_eq!(after[1], before[2]);
    assert_eq!(g.players[0].gold, gold);
    assert!(g.move_shop(0, 0, 9).is_err());
    assert!(g.move_shop(0, 1, 1).is_err());
}

/// User 12-04: Blood Gems that other minions play on Tenacious Thorn-witch count toward its
/// Mission too (a gem from the hand counts once, not twice).
#[test]
fn thorn_witch_counts_gems_played_on_it_by_effects() {
    let mut g = game(1204);
    set_board(&mut g, 0, &["PREVIEW_056"]);
    let me = g.players[0].board[0].eid;
    g.with_recruit(0, |c| taverngym::content::gems_on(c, 0, me, 3));
    assert_eq!(g.players[0].board[0].counter, 3, "effect gems count");
    give(&mut g, 0, "BG20_GEM");
    cast_on(&mut g, 0, 0);
    assert_eq!(g.players[0].board[0].counter, 4, "a hand gem counts once");
    give(&mut g, 0, "BG28_897");
    cast_on(&mut g, 0, 0);
    assert_eq!(g.players[0].board[0].counter, 5, "other spells cast on it still count");
}
