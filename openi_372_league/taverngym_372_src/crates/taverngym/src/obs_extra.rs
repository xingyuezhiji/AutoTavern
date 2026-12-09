//! Second optional observation block: client-visible counters that `obs::observe` leaves out
//! (card BE observation audit, items 1/2/3/6/10/11/12/17/18). "Client-visible" is our reading
//! of the game's interface, not checked field by field against the client.
//!
//! Off unless called; the main observation (`OBS_FLOATS` + `OBS_CARDS`) is unchanged. Floats
//! (`EXTRA_F`, names in `extra_names`) and card indices (`EXTRA_CARDS`: each opponent's first
//! `OPP_TRINKETS` trinkets, `CardId + 1`, 0 = none). Opponents are in the main observation's
//! order and, as there, hidden during hero selection; an opponent's main type is read only from
//! the warband this player was shown (`Game::board_shown`).

use crate::actions::N_POWERS;
use crate::cards::CardId;
use crate::engine::{Game, Phase};
use crate::obs::N_OPP;
use crate::types::{PlayerId, Races};

/// Trinket slots shown for the player (as the main observation's trinket card indices).
pub const N_TRINKETS: usize = 8;
/// Trinkets shown per opponent.
pub const OPP_TRINKETS: usize = 4;
const SELF_F: usize = 15;
const POWER_F: usize = 4;
const TRINKET_F: usize = 2;
const OPP_EXTRA_F: usize = 3 + Races::COUNT;
pub const EXTRA_F: usize =
    SELF_F + N_POWERS * POWER_F + N_TRINKETS * TRINKET_F + N_OPP * OPP_EXTRA_F;
pub const EXTRA_CARDS: usize = N_OPP * OPP_TRINKETS;

pub fn extra_names() -> Vec<String> {
    let mut n: Vec<String> = [
        "undead_atk",
        "undead_hp",
        "volumizer_atk",
        "volumizer_hp",
        "beetle_atk",
        "beetle_hp",
        "baller_bonus",
        "lobster_bonus",
        "knight_bonus",
        "eternal_knight_deaths",
        "streak",
        "last_damage",
        "combats_won",
        "combats_lost",
        "tied_last",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for s in 0..N_POWERS {
        for f in ["counter", "cooldown", "uses_turn", "level"] {
            n.push(format!("power{s}_{f}"));
        }
    }
    for s in 0..N_TRINKETS {
        for f in ["counter", "level"] {
            n.push(format!("trinket{s}_{f}"));
        }
    }
    for o in 0..N_OPP {
        for f in ["streak", "last_damage", "trinkets"] {
            n.push(format!("opp{o}_{f}"));
        }
        for r in Races::NAMES {
            n.push(format!("opp{o}_main_type={r}"));
        }
    }
    n
}

fn lookup(list: &[(CardId, i32)], c: CardId) -> i32 {
    list.iter().find(|(k, _)| *k == c).map_or(0, |x| x.1)
}

/// The most common minion type on a warband (minions of every type are not counted; ties go to
/// the first type in `Races::NAMES` order); None for no typed minion.
fn main_type(board: &[crate::state::Minion]) -> Option<usize> {
    let mut n = [0u32; Races::COUNT];
    for m in board.iter().filter(|m| m.races != Races::ALL) {
        for (i, k) in n.iter_mut().enumerate() {
            *k += (m.races.0 >> i & 1) as u32;
        }
    }
    let best = *n.iter().max()?;
    (best > 0).then(|| n.iter().position(|k| *k == best).unwrap())
}

/// The block for player `p`: (`EXTRA_F` floats, `EXTRA_CARDS` card indices).
pub fn observe_extra(g: &Game, p: PlayerId) -> (Vec<f32>, Vec<i32>) {
    let pl = &g.players[p];
    let st = &pl.stats;
    let mut f: Vec<f32> = Vec::with_capacity(EXTRA_F);
    f.extend([
        st.undead_atk as f32 / 10.0,
        st.undead_hp as f32 / 10.0,
        st.volumizer_atk as f32 / 10.0,
        st.volumizer_hp as f32 / 10.0,
        st.beetle_atk as f32 / 10.0,
        st.beetle_hp as f32 / 10.0,
        st.baller_bonus as f32 / 10.0,
        st.lobster_bonus as f32 / 10.0,
        st.knight_bonus as f32 / 10.0,
        st.eternal_knight_deaths as f32 / 10.0,
        st.streak as f32 / 5.0,
        st.last_damage as f32 / 20.0,
        st.combats_won as f32 / 10.0,
        st.combats_lost as f32 / 10.0,
        st.tied_last as u8 as f32,
    ]);
    for s in 0..N_POWERS {
        match pl.powers.get(s) {
            Some(h) => f.extend([
                h.counter as f32 / 10.0,
                h.cooldown as f32 / 3.0,
                h.uses_turn as f32 / 3.0,
                h.level as f32 / 5.0,
            ]),
            None => f.extend([0.0; POWER_F]),
        }
    }
    for s in 0..N_TRINKETS {
        match pl.trinkets.get(s) {
            Some(t) => f.extend([
                lookup(&pl.counters, *t) as f32 / 10.0,
                lookup(&pl.levels, *t) as f32 / 5.0,
            ]),
            None => f.extend([0.0; TRINKET_F]),
        }
    }
    let mut c: Vec<i32> = vec![0; EXTRA_CARDS];
    let all = pl.sees_all_boards;
    let hidden = g.phase == Phase::HeroSelect && !all;
    let n = g.players.len();
    for i in 0..N_OPP {
        let o = (i < n - 1).then(|| &g.players[(p + 1 + i) % n]);
        match o {
            Some(o) if !hidden => {
                f.extend([
                    o.stats.streak as f32 / 5.0,
                    o.stats.last_damage as f32 / 20.0,
                    o.trinkets.len() as f32 / OPP_TRINKETS as f32,
                ]);
                let mt = main_type(g.board_shown(p, o.id, all).0);
                f.extend((0..Races::COUNT).map(|r| (mt == Some(r)) as u8 as f32));
                for (k, t) in o.trinkets.iter().take(OPP_TRINKETS).enumerate() {
                    c[i * OPP_TRINKETS + k] = t.idx() as i32 + 1;
                }
            }
            _ => f.extend([0.0; OPP_EXTRA_F]),
        }
    }
    debug_assert_eq!(f.len(), EXTRA_F);
    (f, c)
}

/// Sizes of this block (for `layout()`-style reporting).
pub fn layout() -> Vec<(&'static str, usize)> {
    vec![("EXTRA_F", EXTRA_F), ("EXTRA_CARDS", EXTRA_CARDS)]
}
