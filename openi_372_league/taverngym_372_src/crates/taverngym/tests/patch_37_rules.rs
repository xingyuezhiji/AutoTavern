#![allow(dead_code)]
//! 37.0.0 - 37.0.3 rule changes and bug fixes (official patch notes): Dark Gift offers, lobby
//! limits, 37.0.0 / 37.0.1 fixes.

mod common;
use common::*;
use taverngym::cards::CardKind;
use taverngym::event::Event;
use taverngym::script::{Me, script};

fn buy_trinket(g: &mut Game, p: PlayerId, id: &str) {
    g.players[p].gold = g.players[p].gold.max(db().get(cid(id)).cost);
    g.players[p].pending.push(Pending::Trinket {
        options: vec![cid(id)],
        free: false,
        replace: None,
    });
    g.apply(p, Action::Choose(0)).unwrap();
    assert!(g.players[p].has_trinket(id));
}

fn put_shop(g: &mut Game, p: PlayerId, id: &str) -> usize {
    let m = minion(g, p, id);
    let sid = m.eid;
    g.players[p]
        .shop
        .push(taverngym::state::ShopSlot::new(sid, Item::Minion(m)));
    g.players[p].shop.len() - 1
}

fn shop_stats(g: &Game, i: usize) -> (i32, i32) {
    let m = g.players[0].shop[i].item.as_minion().unwrap();
    (m.atk, m.hp)
}

fn emit(g: &mut Game, e: Event) {
    g.with_recruit(0, |c| c.emit(e));
}

fn spell_cast(target: u32, tavern: bool) -> Event {
    Event::SpellCast {
        side: 0,
        card: cid("BG28_888"),
        target,
        tavern,
        data: 0,
        opt: 0,
    }
}

fn hand_cards(g: &Game) -> Vec<String> {
    g.players[0]
        .hand
        .iter()
        .map(|h| db().get(h.item.card()).id.clone())
        .collect()
}

fn me_of(card: &str, eid: u32) -> Me {
    Me {
        side: 0,
        eid,
        card: cid(card),
        golden: false,
        opt: 0,
        pos: 0,
        data: 0,
    }
}

fn hand_minion_stats(g: &Game, i: usize) -> (i32, i32) {
    let m = g.players[0].hand[i].item.as_minion().unwrap();
    (m.atk, m.hp)
}

const G: &str = "BG36_MidGameEffect_000";

fn gift(t: &str) -> String {
    format!("{G}{t}")
}

#[test]
fn dark_gift_two_typed_options_from_turn_7() {
    // 37.0.2: turns 7-9 offer at least 2 minions of your most common type (was 1).
    let cfg = RulesConfig::default();
    for turn in 7..=12 {
        let typed = cfg.dark_gift_slots(turn).iter().filter(|s| s.1).count();
        assert_eq!(typed, 2, "turn {turn}");
    }
    assert_eq!(cfg.dark_gift_slots(6).iter().filter(|s| s.1).count(), 1);
}

#[test]
fn late_dark_gifts_skip_four_minions_off_your_type() {
    // 37.0.3: after turn 9, no Tyrael / Falling Sky Golem / Cataclysmic Harbinger /
    // De-volition-ist unless it matches your most common type (Beasts here: none does).
    const LATE: [&str; 4] = ["BG36_356", "BG35_342", "BG35_123", "BG36_102"];
    let offered = |turn: u32| {
        let mut seen = 0;
        for seed in 0..150 {
            let mut g = game(37100 + seed);
            g.turn = turn;
            g.players[0].tier = 6;
            set_board(&mut g, 0, &["AV_113t3t2", "AV_113t3t2", "AV_113t3t2"]);
            let opts = g.with_recruit(0, |c| c.dark_gift_options(0));
            seen += opts
                .iter()
                .filter(|o| LATE.contains(&db().get(db().normal_of(o.card())).id.as_str()))
                .count();
        }
        seen
    };
    // 37.2 takes all four out of the pool: none is offered on turn 9 either; the turn-10
    // rule is kept for lobbies that still have them.
    for id in LATE {
        assert!(!db().get(cid(id)).pools.minion, "{id} left the pool in 37.2");
    }
    assert_eq!(offered(10), 0, "turn 10: none off your type");
}

#[test]
fn furtiveness_not_on_relentless_deflector_and_invulnerability_not_on_broodmother() {
    let mut g = game(37053);
    let fits = |g: &mut Game, t: &str, card: &str| {
        let def = db().get(cid(card));
        g.with_recruit(0, |c| {
            taverngym::content::gift_fits(c, 0, cid(&gift(t)), def, 1)
        })
    };
    assert!(
        !fits(&mut g, "t79", "BG34_405"),
        "37.0.2: Deflector without Furtiveness"
    );
    assert!(
        !fits(&mut g, "t60", "BG36_849"),
        "37.0.1: Broodmother without Invulnerability"
    );
    assert!(
        fits(&mut g, "t60", "BG36_210"),
        "Invulnerability still fits other minions"
    );
}

#[test]
fn leeroy_and_dark_paradox_get_no_gift_offers() {
    // 37.0.1: Leeroy no Jaws of Death, Tier 4 Dark Paradox no Toreth's Blessing. Already
    // covered: neither is ever a Dark Gift Discover candidate.
    for id in ["BG23_318", "BG36_360t4", "BG36_360t5"] {
        assert!(
            !taverngym::recruit::gift_discoverable(db().get(cid(id)), 10),
            "{id}"
        );
    }
}

#[test]
fn kithix_only_in_aberration_lobbies() {
    // 37.0.3.
    assert_eq!(db().get(cid("BG36_HERO_002")).lobby_req, Races::ABERRATION);
    let kithix = cid("BG36_HERO_002");
    for seed in 0..80 {
        let g = Game::new(seed, RulesConfig::default());
        let aberrations = g.lobby_races.intersects(Races::ABERRATION);
        let offered = g.players.iter().any(|p| match p.pending.last() {
            Some(Pending::HeroSelect { options }) => options.contains(&kithix),
            _ => false,
        });
        assert!(aberrations || !offered, "seed {seed}");
    }
}

#[test]
fn hooktusk_triggers_on_nellies_ship_crew_pick() {
    // 37.0.1: Timewarped Nellie's Ship's Discover counts as a Discover.
    let mut g = game(37054);
    set_board(&mut g, 0, &["BG36_344", "BG34_Giant_074t"]);
    let e = g.players[0].board[1].eid;
    let sot = script(cid("BG34_Giant_074t"))
        .unwrap()
        .start_of_turn
        .unwrap();
    g.with_recruit(0, |c| sot(c, me_of("BG34_Giant_074t", e)));
    assert!(matches!(
        g.players[0].pending.last(),
        Some(Pending::Discover { .. })
    ));
    let ship = stats(&g, 0)[1];
    g.apply(0, Action::Choose(0)).unwrap();
    // 37.2 Hooktusk: "give your other Pirates +2/+2": the Ship (Beast and Pirate) gets it.
    assert_eq!(stats(&g, 0)[0], (8, 8), "Hooktusk itself unchanged");
    assert_eq!(stats(&g, 0)[1], (ship.0 + 2, ship.1 + 2), "the Pirate Ship +2/+2");
    assert!(g.players[0].hand.is_empty(), "the Pirate boards the ship");
}

#[test]
fn reborn_used_in_the_recruit_phase_stays_used() {
    // 37.0.1 fix; the engine already behaved so.
    let mut g = game(37055);
    set_board(&mut g, 0, &["BG36_345"]);
    g.players[0].board[0].give(Kw::REBORN);
    let e = g.players[0].board[0].eid;
    g.with_recruit(0, |c| {
        c.destroy(e);
        c.resolve_deaths();
    });
    assert_eq!(g.players[0].board.len(), 1);
    assert!(!g.players[0].board[0].has(Kw::REBORN));
    end_turn_all(&mut g);
    assert!(
        !g.players[0].board[0].has(Kw::REBORN),
        "not back after combat"
    );
}

#[test]
fn hoarding_hyenas_mirror_does_not_stall() {
    // 37.0.0 fix; the engine already settled it.
    let mut g = game(37056);
    let hyenas = ["BG36_210"; 7];
    set_board(&mut g, 0, &hyenas);
    set_board(&mut g, 1, &hyenas);
    let out = fight(&mut g);
    assert!(!out.truncated, "{:?}", out.truncation);
}

#[test]
fn stormpike_strength_summons_once_per_combat() {
    // 37.0.0 fix (Stormpike Strength / Frostwolf Fervor triggered twice); already once.
    for hp in ["BG22_HERO_003p", "BG22_HERO_002p"] {
        let mut g = game(37057);
        g.turn = 8;
        g.players[0].set_hero_power(0, cid(hp));
        set_board(&mut g, 0, &["BG35_602"; 7]);
        set_board(&mut g, 1, &["BG36_345"]);
        let mut c = combat_ctx(&mut g);
        c.run_player_hook(0, |s| s.start_of_combat, "soc");
        for _ in 0..3 {
            let e = c.boards[0][0].eid;
            c.destroy(e);
            c.resolve_deaths();
        }
        assert_eq!(c.boards[0].len(), 7 - 3 + 1, "{hp}: one copy");
    }
}

#[test]
fn mask_of_ancient_ones_keeps_the_deity_gains() {
    // 37.0.0 fix (reduced stats); the engine adds the Golden difference to the current stats.
    let mut g = game(37058);
    let d = g.players[0]
        .deity
        .clone()
        .expect("a Deity (Aberrations forced)");
    let (base, gold) = (db().get(d.card), db().get(db().golden_of(d.card)));
    g.players[0].deity.as_mut().unwrap().atk += 5;
    buy_trinket(&mut g, 0, "BG36_MagicItem_602");
    let now = g.players[0].deity.clone().unwrap();
    assert!(now.golden);
    assert_eq!(now.atk, d.atk + 5 + gold.atk - base.atk);
    assert_eq!(now.hp, d.hp + gold.hp - base.hp);
}

#[test]
fn gunpowder_courier_text_shows_5_gold() {
    // 37.0.1: the card text said "(6 Gold left!)" for a 5 Gold counter.
    assert!(db().get(cid("BG26_810")).text.contains("(5 Gold left!)"));
}
