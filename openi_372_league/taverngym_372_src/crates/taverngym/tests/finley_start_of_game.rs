// Sir Finley's start-of-game Discover in the real game flow: a start-of-game power picked
// from it acts as if the game started with it (official: the Discover is resolved before the
// game starts). Both orders: Finley's choice answered before the other players have picked
// their heroes (still Turn 0), and after (Turn 1 has begun).
use taverngym::actions::Action;
use taverngym::cards::{CardId, cid, db};
use taverngym::state::{Item, Pending};
use taverngym::{Game, RulesConfig};

const FINLEY_HERO: &str = "TB_BaconShop_HERO_40";

/// Player 0 picks Sir Finley and takes `power` from his Discover; `early`: before the other
/// seats pick their heroes.
fn finley_takes(seed: u64, power: &str, early: bool) -> Game {
    let mut g = Game::new(seed, RulesConfig::default());
    let Some(Pending::HeroSelect { options }) = g.players[0].pending.last_mut() else {
        panic!("hero select")
    };
    options[0] = cid(FINLEY_HERO);
    g.apply(0, Action::Choose(0)).unwrap();
    let pick = |g: &mut Game| {
        let Some(Pending::HeroPowerChoice { options, slot }) = g.players[0].pending.last_mut()
        else {
            panic!("Finley's Discover")
        };
        assert_eq!(*slot, 0);
        options[0] = cid(power);
        g.apply(0, Action::Choose(0)).unwrap();
    };
    if early {
        assert_eq!(g.turn, 0);
        pick(&mut g);
    }
    for p in 1..8 {
        while !g.players[p].pending.is_empty() {
            g.apply(p, Action::Choose(0)).unwrap();
            if g.turn >= 1 {
                break;
            }
        }
    }
    assert_eq!(g.turn, 1);
    if !early {
        pick(&mut g);
    }
    assert_eq!(g.players[0].powers[0].card, cid(power));
    g
}

fn board_ids(g: &Game) -> Vec<&'static str> {
    g.players[0]
        .board
        .iter()
        .map(|m| db().get(m.card).id.as_str())
        .collect()
}

fn discover_sources(g: &Game) -> Vec<CardId> {
    g.players[0]
        .pending
        .iter()
        .filter_map(|p| match p {
            Pending::Discover { source, .. } => Some(*source),
            _ => None,
        })
        .collect()
}

fn end_turn(g: &mut Game) {
    for p in 0..8 {
        while !g.players[p].pending.is_empty() {
            g.apply(p, Action::Choose(0)).unwrap();
        }
        if g.needs_action(p) {
            g.apply(p, Action::EndTurn).unwrap();
        }
    }
}

#[test]
fn finley_nzoth_starts_with_the_fish() {
    for early in [true, false] {
        for seed in 0..5 {
            let g = finley_takes(41_000 + seed, "TB_BaconShop_HP_105", early);
            assert_eq!(board_ids(&g), vec!["TB_BaconShop_HP_105t"], "early {early}");
        }
    }
}

#[test]
fn finley_sneed_starts_with_the_shredder() {
    for early in [true, false] {
        for seed in 0..5 {
            let g = finley_takes(41_100 + seed, "BG21_HERO_030p", early);
            assert_eq!(board_ids(&g), vec!["BG21_HERO_030t"], "early {early}");
        }
    }
}

#[test]
fn finley_faelin_skips_the_first_turn_and_discovers_three() {
    let faelin = cid("BG22_HERO_201p");
    for early in [true, false] {
        for seed in 0..5 {
            let mut g = finley_takes(41_200 + seed, "BG22_HERO_201p", early);
            let pl = &g.players[0];
            assert!(pl.skipping, "early {early}: Turn 1 is skipped");
            assert_eq!(pl.gold, 0, "early {early}: no Gold on Turn 1");
            // Discovers of a Tier 2, 4 and 6 minion, held in the hand until those Tiers.
            assert_eq!(discover_sources(&g), vec![faelin; 3], "early {early}");
            let mut tiers: Vec<u8> = g.players[0]
                .pending
                .iter()
                .filter_map(|p| match p {
                    Pending::Discover { options, .. } => match &options[0] {
                        Item::Minion(m) => Some(db().get(m.card).tier),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            tiers.sort();
            assert_eq!(tiers, vec![2, 4, 6], "early {early}");
            end_turn(&mut g);
            assert_eq!(g.turn, 2);
            assert!(!g.players[0].skipping, "early {early}: Turn 2 is played");
            assert!(g.players[0].gold > 0, "early {early}");
        }
    }
}

#[test]
fn finley_kay_skips_two_turns_then_discovers() {
    let kay = cid("TB_BaconShop_HP_044");
    for early in [true, false] {
        let mut g = finley_takes(41_300, "TB_BaconShop_HP_044", early);
        for turn in 1..=2 {
            assert_eq!(g.turn, turn);
            assert!(g.players[0].skipping, "early {early}: Turn {turn} skipped");
            assert_eq!(g.players[0].gold, 0, "early {early}: Turn {turn}");
            end_turn(&mut g);
        }
        assert_eq!(g.turn, 3);
        assert!(!g.players[0].skipping);
        assert_eq!(discover_sources(&g), vec![kay; 2], "early {early}");
    }
}

#[test]
fn finley_denathrius_chooses_a_quest() {
    for early in [true, false] {
        for seed in 0..5 {
            let mut g = finley_takes(41_400 + seed, "BG24_HERO_100p", early);
            let Some(Pending::Quest { options, .. }) = g.players[0].pending.last() else {
                panic!("early {early}: Denathrius's Quest choice")
            };
            assert_eq!(options.len(), 2, "early {early}");
            let (quest, reward) = options[1];
            g.apply(0, Action::Choose(1)).unwrap();
            let q = &g.players[0].quests;
            assert_eq!(q.len(), 1, "early {early}");
            assert_eq!((q[0].card, q[0].reward), (quest, reward), "early {early}");
        }
    }
}
