//! User ruling 11-25: Orb of the Unknown (BG35_MagicItem_816 / 816t) and Mysterious Orb
//! (BG35_MagicItem_818) are out of the game in 37.2: no trinket offer holds them.

mod common;
use common::*;
use taverngym::cards::CardKind;

const GONE: [&str; 3] = ["BG35_MagicItem_816", "BG35_MagicItem_816t", "BG35_MagicItem_818"];

#[test]
fn removed_orbs_are_never_offered() {
    let gone: Vec<CardId> = GONE.iter().map(|id| cid(id)).collect();
    let mut g = game(701);
    assert!(g.trinket_universe.iter().all(|t| !gone.contains(t)), "not in the lobby pool");
    for (power, turn, kind) in [
        ("BG30_HERO_304p", 5, CardKind::TrinketLesser),
        ("BG32_HERO_002p", 8, CardKind::TrinketGreater),
    ] {
        g.players[0].powers.clear();
        g.set_hero_power(0, 0, cid(power));
        g.turn = turn;
        for i in 0..2000 {
            g.players[0].pending.clear();
            g.players[0].hero_trinket_offer = i % 2 == 0; // the hero's extra offer, and a regular one
            g.offer_trinkets(0, kind);
            g.players[0].hero_trinket_offer = false;
            if let Some(Pending::Trinket { options, .. }) = g.players[0].pending.last() {
                assert!(options.iter().all(|t| !gone.contains(t)), "{power}: offered a removed Orb");
            }
        }
    }
}
