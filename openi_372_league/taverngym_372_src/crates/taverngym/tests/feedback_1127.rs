//! Player report of 11-27: a Golden Dream Inquisitor ("deal 1 damage to your hero ... twice")
//! gave Timewarped Archimonde only one Tavern spell discount. The Golden hits the hero twice,
//! so each hit is rewound and discounts the next Tavern spell by (1).

mod common;
use common::*;

const GOLDEN_INQUISITOR: &str = "BG32_892_G";
const ARCHIMONDE: &str = "BG34_Giant_596";
const STAFF: &str = "BG28_886"; // Staff of Enrichment, Tavern spell

#[test]
fn a_golden_dream_inquisitor_hits_the_hero_twice() {
    let mut g = game(12);
    set_board(&mut g, 0, &[GOLDEN_INQUISITOR, ARCHIMONDE]);
    let hp = g.players[0].health + g.players[0].armor;
    give(&mut g, 0, STAFF);
    play_last(&mut g, 0);
    assert_eq!(g.players[0].health + g.players[0].armor, hp, "both hits rewound");
    assert_eq!(g.players[0].stats.spell_discount_next, 2, "one discount per hit");
}

/// Report 11-27 (room 8s9mnz, turn 16 very slow with 5 players): a minion buffed in turn by two
/// cards kept one stat-breakdown entry per buff (2441 entries, 335 KB in each view and combat
/// frame). Adds from the same source since the last Set / Merge / Tavern now share one entry.
#[test]
fn alternating_buff_sources_keep_one_breakdown_entry_each() {
    use taverngym::state::ModKind;
    let mut g = game(13);
    let mut m = minion(&mut g, 0, "BG31_871");
    let (a, b) = (Some(cid("BG31_871")), Some(cid("BG32_892")));
    for _ in 0..1000 {
        m.record(a, ModKind::Add, 2, 3);
        m.record(b, ModKind::Add, 1, 1);
    }
    assert_eq!(m.mods.len(), 2, "one entry per source");
    assert_eq!((m.mods[0].atk, m.mods[0].hp), (2000, 3000));
    assert_eq!((m.mods[1].atk, m.mods[1].hp), (1000, 1000));
    // a Set in between still starts a new entry: the breakdown keeps its order
    m.record(None, ModKind::Set, 5, 5);
    m.record(a, ModKind::Add, 1, 1);
    assert_eq!(m.mods.len(), 4);
}
