// Generated Hero Power bans depend on the source (user rules 11-24):
// Sir Finley offers every group, King of Duality offers only Marin and the fixed-turn /
// every-N-turns powers, every other source offers none of them. Chef Cookie and Lord Barov
// come out of every source; the official exclusions hold for every source.
use std::collections::HashSet;
use taverngym::actions::Action;
use taverngym::cards::{CardId, cid, db};
use taverngym::content::{
    HpSource, hero_power_in_time_for, hero_power_pool, hero_power_unlock_tier,
    hero_power_unlock_turn,
};
use taverngym::script::{Me, script};
use taverngym::state::Pending;
use taverngym::types::Races;
use taverngym::{Game, RulesConfig};

/// Marin and the fixed-turn / every-N-turns powers: Finley and King of Duality only.
const FIXED_TURN: &[&str] = &[
    "BG30_HERO_304p",      // Marin
    "BG32_HERO_002p",      // Buttons
    "BG34_HERO_004p",      // Morchie
    "BG34_HERO_000p",      // Murozond
    "BG35_HERO_001p",      // Genn
    "TB_BaconShop_HP_106", // Tickatus
    "BG36_HERO_105p",      // Xavius
    "BG26_HERO_104p",      // E.T.C.
    "BG20_HERO_283p",      // Galewing
];
const SKIP_TURN: &[&str] = &["TB_BaconShop_HP_044", "BG22_HERO_201p", "PREVIEW_301p"];
const QUEST_LIKE: &[&str] = &[
    "BG24_HERO_100p",      // Denathrius
    "TB_BaconShop_HP_065", // Illidan
    "BG20_HERO_242p",      // Guff
    "BG33_HERO_001p_ALT",  // Lor'themar
    "TB_BaconShop_HP_087", // Ragnaros
    "TB_BaconShop_HP_036", // Jaraxxus
    "TB_BaconShop_HP_048", // Brann
    "BG22_HERO_200p",      // Ini
];
const EUDORA: &[&str] = &["TB_BaconShop_HP_074"];
const START_MINION: &[&str] = &[
    "TB_BaconShop_HP_105", // N'Zoth
    "BG21_HERO_030p",      // Sneed
    "TB_BaconShop_HP_033", // The Curator
    "BG31_HERO_801p",      // Jim Raynor
    "BG31_HERO_811p",      // Kerrigan
    "BG31_HERO_802p",      // Artanis
    "BG27_HERO_801p2",     // Thorim
    "BG36_HERO_101p",      // Teron
];
const TOGWAGGLE: &[&str] = &["BG23_HERO_305p"];
/// Allowed from every source.
const EVERYWHERE: &[&str] = &["BG21_HERO_020p", "TB_BaconShop_HP_081"]; // Chef Cookie, Lord Barov
/// Official exclusions (Edwin, Cariel, Flurgl): no source.
const OFFICIAL: &[&str] = &[
    "TB_BaconShop_HP_001",
    "BG21_HERO_000p",
    "TB_BaconShop_HP_056",
];

const FINLEY: &str = "TB_BaconShop_HP_057";
const GENN: &str = "BG35_HERO_001p";

/// (group, banned for King of Duality, banned for every other source). Finley: nothing.
fn groups() -> Vec<(&'static [&'static str], bool, bool)> {
    vec![
        (FIXED_TURN, false, true),
        (SKIP_TURN, true, true),
        (QUEST_LIKE, true, true),
        (EUDORA, true, true),
        (START_MINION, true, true),
        (TOGWAGGLE, true, true),
        (EVERYWHERE, false, false),
    ]
}

fn ids(v: &[&str]) -> Vec<CardId> {
    v.iter().map(|id| cid(id)).collect()
}

fn name(c: CardId) -> &'static str {
    db().get(c).id.as_str()
}

/// A game past hero selection (turn 1) with every seat pinned to Patchwerk, as in mechanics.rs;
/// every type but Aberrations so no power is left out because of the lobby.
fn game(seed: u64) -> Game {
    let mut g = Game::new(seed, RulesConfig::default());
    for p in 0..8 {
        g.apply(p, Action::Choose(0)).unwrap();
    }
    assert_eq!(g.turn, 1);
    for p in 0..8 {
        g.players[p].hero = Some(cid("TB_BaconShop_HERO_34"));
        g.players[p].pending.clear();
        g.players[p].hand.clear();
        g.players[p].stats = Default::default();
        g.players[p].effects.clear();
        g.players[p].quests.clear();
        g.players[p].counters.clear();
        g.players[p].turn_data.clear(); // Master Nguyen's Turn 1 Storm offer
        g.players[p].max_gold_bonus = 0;
        g.players[p].skipping = false;
        g.players[p].board.clear();
        g.players[p].powers.clear();
        g.players[p].set_hero_power(0, cid("TB_BaconShop_HP_035"));
    }
    g.lobby_races = Races(Races::ALL.0 & !Races::ABERRATION.0);
    g
}

fn end_turn_all(g: &mut Game) {
    for p in 0..8 {
        while g.players[p].pending.last().is_some() {
            g.apply(p, Action::Choose(0)).unwrap();
        }
        if g.needs_action(p) {
            g.apply(p, Action::EndTurn).unwrap();
        }
    }
}

/// Every power an offer from `src` can give on `turn` (all candidates).
fn all_offered(turn: u32, src: HpSource) -> HashSet<CardId> {
    let mut g = game(31_000);
    g.turn = turn;
    g.with_recruit(0, |c| c.offer_hero_powers_from(0, 1000, 0, &[], src))
        .into_iter()
        .collect()
}

/// Whether the timing filters (Tier / Turn unlocks, "On Turn N", start of game) let `c` be
/// offered by `src` on `turn` at Tier 1.
fn in_time(c: CardId, turn: u32, src: HpSource) -> bool {
    hero_power_unlock_tier(c) <= 1
        && hero_power_unlock_turn(c) <= turn
        && hero_power_in_time_for(c, turn, src)
}

fn options_of(g: &Game) -> Vec<CardId> {
    g.players[0]
        .pending
        .iter()
        .flat_map(|p| match p {
            Pending::HeroPowerChoice { options, .. } => options.clone(),
            _ => vec![],
        })
        .collect()
}

#[test]
fn every_group_power_is_in_the_lobby_pool() {
    let g = game(31_001);
    let pool = hero_power_pool(&g);
    for (group, _, _) in groups() {
        for c in ids(group) {
            assert!(pool.contains(&c), "{} not in the pool", name(c));
        }
    }
}

#[test]
fn all_candidates_follow_the_table_per_source() {
    // Finley: turn 1 (his Discover at the start of the game); King of Duality: Turn 4; the
    // other sources on turns 1, 4 and 6.
    let cases = [
        (HpSource::Finley, 1),
        (HpSource::KingOfDuality, 4),
        (HpSource::Other, 1),
        (HpSource::Other, 4),
        (HpSource::Other, 6),
    ];
    for (src, turn) in cases {
        let offered = all_offered(turn, src);
        assert!(offered.len() > 20, "{src:?}: {}", offered.len());
        for c in ids(OFFICIAL) {
            assert!(
                !offered.contains(&c),
                "{src:?} turn {turn}: {} (official)",
                name(c)
            );
        }
        for (group, ban_duality, ban_other) in groups() {
            let banned = match src {
                HpSource::Finley => false,
                HpSource::KingOfDuality => ban_duality,
                HpSource::Other => ban_other,
            };
            for c in ids(group) {
                if banned {
                    assert!(
                        !offered.contains(&c),
                        "{src:?} turn {turn}: {} banned",
                        name(c)
                    );
                } else {
                    assert_eq!(
                        offered.contains(&c),
                        in_time(c, turn, src),
                        "{src:?} turn {turn}: {} allowed, offered iff in time",
                        name(c)
                    );
                }
            }
        }
    }
}

#[test]
fn finley_keeps_start_of_game_powers() {
    // On Turn 1 the start-of-game filter would drop them for any other source.
    let finley = all_offered(1, HpSource::Finley);
    for id in [
        "TB_BaconShop_HP_044", // A. F. Kay: skip your first two turns
        "BG22_HERO_201p",      // Ambassador Faelin: skip your first turn
        "PREVIEW_301p",        // Eternus: skip your first turn
        "TB_BaconShop_HP_105", // N'Zoth: start the game with a Fish
        "BG21_HERO_030p",      // Sneed: start the game with a Shredder
        "TB_BaconShop_HP_033", // The Curator: start the game with an Amalgam
        "BG31_HERO_801p",      // Jim Raynor: start the game with a Battlecruiser
        "BG24_HERO_100p",      // Denathrius: at the start of the game, choose a Quest
    ] {
        assert!(finley.contains(&cid(id)), "{id}");
        assert!(!hero_power_in_time_for(cid(id), 1, HpSource::Other), "{id}");
    }
}

#[test]
fn sir_finley_discover_offers_every_group() {
    let mut seen = HashSet::new();
    for seed in 0..300 {
        let mut g = game(32_000 + seed);
        g.set_hero_power(0, 0, cid(FINLEY));
        let o = options_of(&g);
        assert_eq!(o.len(), 3, "seed {seed}");
        for c in &o {
            assert!(!ids(OFFICIAL).contains(c), "seed {seed}: {}", name(*c));
        }
        seen.extend(o);
    }
    for (group, _, _) in groups() {
        for c in ids(group) {
            if in_time(c, 1, HpSource::Finley) {
                assert!(seen.contains(&c), "Finley never offered {}", name(c));
            }
        }
    }
}

#[test]
fn king_of_duality_offers_only_the_fixed_turn_group() {
    let mut seen = HashSet::new();
    for seed in 0..200 {
        let mut g = game(33_000 + seed);
        g.set_hero_power(0, 0, cid(GENN));
        for _ in 0..3 {
            g.players[0].pending.clear();
            end_turn_all(&mut g);
        }
        assert_eq!(g.turn, 4);
        let o = options_of(&g);
        assert_eq!(o.len(), 6, "seed {seed}: two Discovers of three");
        seen.extend(o);
    }
    for (group, ban_duality, _) in groups() {
        for c in ids(group) {
            if ban_duality {
                assert!(!seen.contains(&c), "King of Duality offered {}", name(c));
            } else if in_time(c, 4, HpSource::KingOfDuality) && c != cid(GENN) {
                assert!(
                    seen.contains(&c),
                    "King of Duality never offered {}",
                    name(c)
                );
            }
        }
    }
    for c in ids(OFFICIAL) {
        assert!(!seen.contains(&c), "{}", name(c));
    }
}

#[test]
fn other_sources_offer_none_of_the_groups() {
    let mut banned: Vec<CardId> = ids(OFFICIAL);
    for (group, _, ban_other) in groups() {
        if ban_other {
            banned.extend(ids(group));
        }
    }
    let mut seen = HashSet::new();
    let attach = |g: &mut Game, id: &str| {
        let card = cid(id);
        let fx = script(card).unwrap().on_attach.unwrap();
        g.with_recruit(0, |c| {
            fx(
                c,
                Me {
                    side: 0,
                    eid: 0,
                    card,
                    golden: false,
                    opt: 0,
                    pos: 0,
                    data: 0,
                },
            )
        });
    };
    let cast = |g: &mut Game, id: &str| {
        let card = cid(id);
        let fx = script(card).unwrap().spell.unwrap();
        g.with_recruit(0, |c| {
            fx(
                c,
                Me {
                    side: 0,
                    eid: 0,
                    card,
                    golden: false,
                    opt: 0,
                    pos: 0,
                    data: 0,
                },
                0,
            )
        });
    };
    for seed in 0..150 {
        for turn in [1, 4, 7] {
            for src in 0..5 {
                let mut g = game(34_000 + seed * 10 + u64::from(turn));
                g.turn = turn;
                match src {
                    0 => cast(&mut g, "EBG_Spell_037"),        // Unmasked Identity
                    1 => cast(&mut g, "BGS_Treasures_011"),    // Training Session
                    2 => attach(&mut g, "BG36_MagicItem_411"), // Reinvigorating Light
                    3 => attach(&mut g, "BG33_Reward_017"),    // Cosmic Reward
                    _ => g.set_hero_power(0, 0, cid("BG20_HERO_202p")), // Power of the Storm
                }
                let o = options_of(&g);
                assert!(!o.is_empty(), "seed {seed} turn {turn} source {src}");
                for c in &o {
                    assert!(
                        !banned.contains(c),
                        "source {src} turn {turn}: {}",
                        name(*c)
                    );
                }
                seen.extend(o);
            }
        }
    }
    for c in ids(EVERYWHERE) {
        assert!(seen.contains(&c), "{} never offered", name(c));
    }
}
