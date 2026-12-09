//! Patch 37.2: the changed Timewarp cards (Minor 12 + Major 11) and the returning Timewarp
//! cards / trinket that had no script (Timewarped Scroll, Vaelastrasz, Summoner, Macaw
//! Portrait).

mod common;
#[allow(unused_imports)]
use common::*;

use taverngym::cards::CardKind;
use taverngym::combat::run_rally;
use taverngym::types::Mech;

const GEORGE: &str = "BG34_HeroPowerSpell_006";
const GUFF: &str = "BG34_HeroPowerSpell_015";
const BUSKER: &str = "BG34_Giant_001";
const DEVOURER: &str = "BG34_Giant_583";
const GEOMANCER: &str = "BG34_Giant_305";
const HYENA: &str = "BG34_Giant_581";
const LUBBER: &str = "BG34_Giant_066";
const REWINDER: &str = "BG34_Giant_300";
const SAUROLISK: &str = "BG34_Giant_202";
const SENSEI: &str = "BG34_Giant_209";
const TIPPER: &str = "BG34_Giant_604";
const SMUGGLER: &str = "BG34_Giant_064";
const BANDIT: &str = "BG34_PreMadeChamp_078";
const BLOODBINDER: &str = "BG34_PreMadeChamp_076";
const CARETAKER: &str = "BG34_Giant_618";
const COLLECTOR: &str = "BG34_Giant_680";
const GOLDRINN: &str = "BG34_Giant_362";
const IMPFILTRATOR: &str = "BG34_PreMadeChamp_013";
const LIL_QUILBOAR: &str = "BG34_Giant_608";
const NALAA: &str = "BG34_Giant_205";
const NOMI: &str = "BG34_Giant_032";
const PAINTER: &str = "BG34_Giant_319";
const PRISMSCALE: &str = "BG34_PreMadeChamp_022";
const SCROLL: &str = "BG34_Treasure_610";
const VAELASTRASZ: &str = "BG34_Giant_585";
const SUMMONER: &str = "BG34_Giant_324";
const SUMMONING: &str = "BG34_Giant_324t";
const MACAW: &str = "BGS_078";
const MACAW_PORTRAIT: &str = "BG32_MagicItem_803";

const ANNOY: &str = "BG34_Giant_007"; // Tier 3 Mech
const SKELETON: &str = "BG_ICC_026t"; // 1/1 Undead
const ALLEYCAT: &str = "BG_CFM_315"; // 1/1 Beast
const REPAIR_JOB: &str = "BG36_624"; // Tavern spell: +4/+8
const GEM: &str = "BG20_GEM";

fn eid(g: &Game, p: PlayerId, i: usize) -> u32 {
    g.players[p].board[i].eid
}

fn hand_cards(g: &Game, p: PlayerId) -> Vec<CardId> {
    g.players[p].hand.iter().map(|h| h.item.card()).collect()
}

fn shop_stats(g: &Game, p: PlayerId) -> Vec<(i32, i32)> {
    g.players[p]
        .shop
        .iter()
        .filter_map(|s| s.item.as_minion().map(|m| (m.atk, m.hp)))
        .collect()
}

/// Answer the open target choice with entity `e`.
fn choose(g: &mut Game, p: PlayerId, e: u32) {
    let Some(Pending::Target { options, .. }) = g.players[p].pending.last().cloned() else {
        panic!("expected a target choice")
    };
    let i = options.iter().position(|x| *x == e).expect("a legal target");
    g.apply(p, Action::Choose(i)).unwrap();
}

#[test]
fn powers_of_george_and_guff_cost_one_chronum() {
    let balance = db()
        .iter()
        .find(|d| d.name == "Natural Balance")
        .unwrap()
        .cid;
    for (id, power) in [(GEORGE, cid("TB_BaconShop_HP_010")), (GUFF, balance)] {
        assert_eq!(db().get(cid(id)).cost, 1, "{id}");
        let mut g = game(1);
        g.players[0].gold = 10;
        g.players[0]
            .shop
            .push(taverngym::state::ShopSlot::new(999_999, Item::spell(cid(id))));
        let i = g.players[0].shop.len() - 1;
        g.apply(0, Action::Buy(i)).unwrap();
        assert_eq!(g.players[0].powers.len(), 2, "{id}");
        assert_eq!(g.players[0].powers[1].card, power, "{id}");
    }
}

#[test]
fn busker_is_6_4_and_gives_gold_next_turn() {
    let mut g = game(2);
    give(&mut g, 0, BUSKER);
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(6, 4)]);
    assert_eq!(g.players[0].gold_next_turn, 1);
    let b = eid(&g, 0, 0);
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(b);
        c.resolve_deaths();
    }
    assert_eq!(g.players[0].gold_next_turn, 2);
}

#[test]
fn devourer_activates_to_consume_any_friendly_minion() {
    for (id, gain, mult) in [(DEVOURER, 3, 1), ("BG34_Giant_583_G", 6, 2)] {
        let mut g = game(3);
        g.players[0].gold = 4;
        set_board(&mut g, 0, &[id, SKELETON]);
        let base = stats(&g, 0)[0];
        // Not a Demon: any other friendly minion can be consumed.
        assert!(g.can_activate(0, 0));
        g.apply(0, Action::Activate(0)).unwrap();
        let skel = eid(&g, 0, 1);
        choose(&mut g, 0, skel);
        assert_eq!(stats(&g, 0), vec![(base.0 + mult, base.1 + mult)], "{id}");
        assert_eq!(g.players[0].gold, 4 + gain, "{id}");
        assert!(!g.can_activate(0, 0), "once per turn");
    }
    // Nothing at the start of the turn any more.
    let mut g = game(3);
    set_board(&mut g, 0, &[DEVOURER, "BG34_Giant_300"]);
    end_turn_all(&mut g);
    assert_eq!(g.players[0].board.len(), 2);
}

#[test]
fn geomancer_golden_gets_two_gems() {
    for (id, gems, bonus) in [(GEOMANCER, 1, 1), ("BG34_Giant_305_G", 2, 2)] {
        let mut g = game(4);
        set_board(
            &mut g,
            0,
            &[id, SKELETON, SKELETON, SKELETON, SKELETON, SKELETON],
        );
        let skels: Vec<u32> = (1..6).map(|i| eid(&g, 0, i)).collect();
        {
            let mut c = combat_ctx(&mut g);
            for s in skels {
                c.destroy(s);
                c.resolve_deaths();
            }
        }
        assert_eq!(hand_cards(&g, 0), vec![cid(GEM); gems], "{id}");
        assert_eq!(g.players[0].stats.gem_atk, bonus);
        assert_eq!(g.players[0].stats.gem_hp, bonus);
    }
}

#[test]
fn hyena_gains_2_3_permanently() {
    for (id, a, h) in [(HYENA, 2, 3), ("BG34_Giant_581_G", 4, 6)] {
        let mut g = game(5);
        set_board(&mut g, 0, &[id, ALLEYCAT]);
        let base = stats(&g, 0)[0];
        let cat = eid(&g, 0, 1);
        {
            let mut c = combat_ctx(&mut g);
            c.destroy(cat);
            c.resolve_deaths();
        }
        assert_eq!(stats(&g, 0)[0], (base.0 + a, base.1 + h), "{id}");
    }
}

#[test]
fn lubber_tavern_spells_give_an_extra_2_2() {
    for (id, x) in [(LUBBER, 2), ("BG34_Giant_066_G", 4)] {
        let mut g = game(6);
        set_board(&mut g, 0, &[id, SKELETON]);
        give(&mut g, 0, REPAIR_JOB);
        cast_on(&mut g, 0, 1);
        assert_eq!(stats(&g, 0)[1], (1 + 4 + x, 1 + 8 + x), "{id}");
    }
}

#[test]
fn rewinder_gives_demons_2_health() {
    for (id, x) in [(REWINDER, 2), ("BG34_Giant_300_G", 4)] {
        let mut g = game(7);
        set_board(&mut g, 0, &[id, "BG34_Giant_583", SKELETON]);
        let before = stats(&g, 0);
        let hp = g.players[0].health;
        g.with_recruit(0, |c| c.hero_damage(0, 3));
        assert_eq!(g.players[0].health, hp, "rewound");
        // Each Demon +2 (+4) Health; the Skeleton is no Demon.
        assert_eq!(
            stats(&g, 0),
            vec![
                (before[0].0, before[0].1 + x),
                (before[1].0, before[1].1 + x),
                (1, 1)
            ],
            "{id}"
        );
    }
    assert_eq!(db().get(cid(REWINDER)).hp, 6);
}

#[test]
fn saurolisk_gains_4_3_after_a_deathrattle() {
    for (id, a, h) in [(SAUROLISK, 4, 3), ("BG34_Giant_202_G", 8, 6)] {
        let mut g = game(8);
        set_board(&mut g, 0, &[id, BUSKER]);
        let base = stats(&g, 0)[0];
        let busker = eid(&g, 0, 1);
        {
            let mut c = combat_ctx(&mut g);
            c.destroy(busker);
            c.resolve_deaths();
        }
        assert_eq!(stats(&g, 0)[0], (base.0 + a, base.1 + h), "{id}");
    }
    assert_eq!(db().get(cid(SAUROLISK)).hp, 3);
}

#[test]
fn sensei_casts_repair_job_on_adjacent_mechs() {
    for (id, n) in [(SENSEI, 1), ("BG34_Giant_209_G", 2)] {
        let mut g = game(9);
        set_board(&mut g, 0, &[ANNOY, id, ANNOY, SKELETON]);
        let before = stats(&g, 0);
        g.apply(0, Action::EndTurn).unwrap();
        let after = stats(&g, 0);
        assert_eq!(after[0], (before[0].0 + 4 * n, before[0].1 + 8 * n), "{id}");
        assert_eq!(after[2], (before[2].0 + 4 * n, before[2].1 + 8 * n), "{id}");
        assert_eq!(after[1], before[1]);
        assert_eq!(after[3], before[3], "not adjacent");
        // Cast by you: Tavern spells.
        assert_eq!(g.players[0].stats.tavern_spells_cast, 2 * n);
    }
}

#[test]
fn tipper_activates_for_maximum_gold() {
    for (id, n) in [(TIPPER, 1), ("BG34_Giant_604_G", 2)] {
        let mut g = game(10);
        g.players[0].gold = 3;
        set_board(&mut g, 0, &[id]);
        g.apply(0, Action::Activate(0)).unwrap();
        assert_eq!(g.players[0].gold, 2, "costs 1");
        assert_eq!(g.players[0].max_gold_bonus, n, "{id}");
        assert!(!g.can_activate(0, 0), "once per turn");
        // Nothing at the end of the turn with unspent Gold.
        g.apply(0, Action::EndTurn).unwrap();
        assert_eq!(g.players[0].max_gold_bonus, n);
    }
    let mut g = game(10);
    g.players[0].gold = 0;
    set_board(&mut g, 0, &[TIPPER]);
    assert!(!g.can_activate(0, 0), "no Gold");
}

#[test]
fn whelp_smuggler_is_a_dragon_and_gives_health_on_attack_gain() {
    assert!(db().get(cid(SMUGGLER)).races.contains(Races::DRAGON));
    let mut g = game(11);
    set_board(&mut g, 0, &[SMUGGLER, SKELETON]);
    let skel = eid(&g, 0, 1);
    g.with_recruit(0, |c| c.buff(skel, 1, 0));
    assert_eq!(stats(&g, 0)[1], (2, 4));
}

#[test]
fn bandit_activates_to_discard_any_card() {
    for (id, n) in [(BANDIT, 4), ("BG34_PreMadeChamp_078_G", 8)] {
        let mut g = game(12);
        set_board(&mut g, 0, &[id, SKELETON]);
        let base = stats(&g, 0);
        // No card in hand: it can't be Activated.
        assert!(!g.can_activate(0, 0));
        // A minion card counts ("a card").
        let hid = give(&mut g, 0, SKELETON);
        g.apply(0, Action::Activate(0)).unwrap();
        choose(&mut g, 0, hid);
        assert!(g.players[0].hand.is_empty());
        assert_eq!(g.players[0].stats.cards_discarded, 1);
        let s = stats(&g, 0);
        assert_eq!(s[0], (base[0].0 + n, base[0].1 + n), "{id}");
        assert_eq!(s[1], (base[1].0 + n, base[1].1 + n), "{id}");
        assert!(!g.can_activate(0, 0));
    }
    // Nothing at the start of the turn any more.
    let mut g = game(12);
    set_board(&mut g, 0, &[BANDIT]);
    give(&mut g, 0, GEM);
    end_turn_all(&mut g);
    assert_eq!(stats(&g, 0), vec![(7, 13)]);
    assert_eq!(g.players[0].hand.len(), 1);
}

#[test]
fn bloodbinder_activates_for_tavern_spell_gems() {
    for (id, n) in [(BLOODBINDER, 5), ("BG34_PreMadeChamp_076_G", 10)] {
        let mut g = game(13);
        set_board(&mut g, 0, &[id]);
        g.apply(0, Action::Activate(0)).unwrap();
        let hand = &g.players[0].hand;
        assert_eq!(hand.len(), n, "{id}");
        for h in hand {
            assert!(matches!(h.item, Item::Spell { card, data: 4 } if card == cid(GEM)));
        }
        assert!(!g.can_activate(0, 0));
        // A marked gem counts as a Tavern spell.
        cast_on(&mut g, 0, 0);
        assert_eq!(g.players[0].stats.tavern_spells_cast, 1);
    }
    // Nothing at the start of the turn any more.
    let mut g = game(13);
    set_board(&mut g, 0, &[BLOODBINDER]);
    end_turn_all(&mut g);
    assert!(g.players[0].hand.is_empty());
}

#[test]
fn caretaker_costs_one_and_overflow_skeletons_give_undead_attack() {
    assert_eq!(db().get(cid(CARETAKER)).cost, 1);
    let mut g = game(14);
    set_board(
        &mut g,
        0,
        &[
            CARETAKER, SKELETON, SKELETON, SKELETON, SKELETON, SKELETON, SKELETON,
        ],
    );
    let ct = eid(&g, 0, 0);
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(ct);
        c.resolve_deaths();
        assert_eq!(c.boards[0].len(), 7, "one Skeleton fits");
    }
    assert_eq!(g.players[0].stats.undead_atk, 4);
}

#[test]
fn collector_shields_with_another_golden_minion() {
    let mut g = game(15);
    set_board(&mut g, 0, &[COLLECTOR, BUSKER]);
    set_board(&mut g, 1, &[SKELETON]);
    let col = eid(&g, 0, 0);
    let foe = eid(&g, 1, 0);
    {
        let mut c = combat_ctx(&mut g);
        run_rally(&mut c, 0, col, foe);
        assert!(!c.minion(col).unwrap().has(Kw::DIVINE_SHIELD), "no Golden");
    }
    // A Golden Collector next to no other Golden minion: itself doesn't count.
    set_board(&mut g, 0, &["BG34_Giant_680_G", BUSKER]);
    let col = eid(&g, 0, 0);
    {
        let mut c = combat_ctx(&mut g);
        run_rally(&mut c, 0, col, foe);
        assert!(!c.minion(col).unwrap().has(Kw::DIVINE_SHIELD), "only itself");
    }
    // One other Golden minion is enough.
    set_board(&mut g, 0, &[COLLECTOR, "BG34_Giant_001_G"]);
    let col = eid(&g, 0, 0);
    {
        let mut c = combat_ctx(&mut g);
        run_rally(&mut c, 0, col, foe);
        assert!(c.minion(col).unwrap().has(Kw::DIVINE_SHIELD));
    }
}

#[test]
fn goldrinn_casts_goldrinns_blessing_twice() {
    for (id, n) in [(GOLDRINN, 2), ("BG34_Giant_362_G", 4)] {
        let mut g = game(16);
        set_board(&mut g, 0, &[id, ALLEYCAT]);
        let gold = eid(&g, 0, 0);
        {
            let mut c = combat_ctx(&mut g);
            c.destroy(gold);
            c.resolve_deaths();
            // The Beast in combat has it at once.
            assert_eq!((c.boards[0][0].atk, c.boards[0][0].hp), (1 + n, 1 + n));
        }
        assert_eq!(g.players[0].stats.beast_atk, n, "{id}");
        assert_eq!(g.players[0].stats.beast_hp, n, "{id}");
    }
}

#[test]
fn impfiltrator_triggers_every_7_gold() {
    let mut g = game(17);
    set_board(&mut g, 0, &[IMPFILTRATOR]);
    let before = shop_stats(&g, 0);
    g.with_recruit(0, |c| c.spend_gold(0, 6));
    assert_eq!(g.players[0].stats.tavern_atk, 0);
    g.with_recruit(0, |c| c.spend_gold(0, 1));
    assert_eq!(g.players[0].stats.tavern_atk, 3);
    assert_eq!(g.players[0].stats.tavern_hp, 3);
    for (b, a) in before.iter().zip(shop_stats(&g, 0)) {
        assert_eq!((a.0 - b.0, a.1 - b.1), (3, 3));
    }
}

#[test]
fn lil_quilboar_costs_one_and_gems_your_quilboar() {
    assert_eq!(db().get(cid(LIL_QUILBOAR)).cost, 1);
    let mut g = game(18);
    set_board(&mut g, 0, &[LIL_QUILBOAR, BANDIT]);
    let (lil, bandit) = (eid(&g, 0, 0), eid(&g, 0, 1));
    let mut c = combat_ctx(&mut g);
    c.destroy(lil);
    c.resolve_deaths();
    let m = c.minion(bandit).unwrap();
    assert_eq!((m.atk, m.hp, m.gems), (10, 16, 3));
}

#[test]
fn nalaa_buffs_one_of_each_type_at_end_of_turn_improved_by_tavern_spells() {
    assert_eq!(db().get(cid(NALAA)).races, Races::ALL);
    let mut g = game(19);
    set_board(&mut g, 0, &[NALAA, SKELETON, ALLEYCAT]);
    // Casting a spell does nothing by itself now.
    give(&mut g, 0, GEM);
    cast_on(&mut g, 0, 2);
    assert_eq!(stats(&g, 0), vec![(13, 13), (1, 1), (2, 2)]);
    let k = 1 + g.players[0].stats.tavern_spells_cast_turn;
    // One more Tavern spell this turn.
    give(&mut g, 0, REPAIR_JOB);
    cast_on(&mut g, 0, 1);
    let v = 3 * (k + 1);
    g.apply(0, Action::EndTurn).unwrap();
    assert_eq!(
        stats(&g, 0),
        vec![(13 + v, 13 + v), (5 + v, 9 + v), (2 + v, 2 + v)]
    );

    // Golden, no spell: +6/+6.
    let mut g = game(19);
    set_board(&mut g, 0, &["BG34_Giant_205_G", SKELETON]);
    g.apply(0, Action::EndTurn).unwrap();
    assert_eq!(stats(&g, 0), vec![(32, 32), (7, 7)]);
}

#[test]
fn nomi_buffs_the_tavern_5_5() {
    let mut g = game(20);
    set_board(&mut g, 0, &[NOMI]);
    assert!(db().get(cid(NOMI)).races.contains(Races::ELEMENTAL));
    let elemental = db()
        .iter()
        .find(|d| {
            d.kind == CardKind::Minion
                && d.pools.minion
                && d.normal.is_none()
                && d.races.intersects(Races::ELEMENTAL)
                && !d.mech.has(Mech::BATTLECRY)
        })
        .unwrap();
    let before = shop_stats(&g, 0);
    give(&mut g, 0, &elemental.id);
    play_last(&mut g, 0);
    for (b, a) in before.iter().zip(shop_stats(&g, 0)) {
        assert_eq!((a.0 - b.0, a.1 - b.1), (5, 5));
    }
    assert_eq!(g.players[0].stats.tavern_atk, 5);
    assert_eq!(g.players[0].stats.tavern_hp, 5);
}

#[test]
fn painter_buffs_all_your_minions() {
    for (id, k) in [(PAINTER, 1), ("BG34_Giant_319_G", 2)] {
        let mut g = game(21);
        set_board(&mut g, 0, &[SKELETON, id, SKELETON, SKELETON]);
        // One Tier 3 card played: improved once.
        give(&mut g, 0, ANNOY);
        play_last(&mut g, 0);
        let before = stats(&g, 0);
        g.apply(0, Action::EndTurn).unwrap();
        let after = stats(&g, 0);
        let v = 2 * k;
        for (b, a) in before.iter().zip(&after) {
            assert_eq!((a.0 - b.0, a.1 - b.1), (v, v), "{id}");
        }
    }
}

#[test]
fn prismscale_casts_azerite_empowerment_twice_at_end_of_turn() {
    for (id, n) in [(PRISMSCALE, 2), ("BG34_PreMadeChamp_022_G", 4)] {
        let mut g = game(22);
        set_board(&mut g, 0, &[id, SKELETON]);
        let before = stats(&g, 0);
        g.apply(0, Action::EndTurn).unwrap();
        // Each cast: +2/+2 twice.
        let v = 4 * n;
        assert_eq!(stats(&g, 0)[1], (before[1].0 + v, before[1].1 + v), "{id}");
        assert_eq!(g.players[0].stats.tavern_spells_cast, n);
        assert!(g.players[0].hand.is_empty());
    }
}

#[test]
fn scroll_becomes_a_two_cost_minor_timewarp_card_each_turn() {
    let mut g = game(23);
    give(&mut g, 0, SCROLL);
    // The turn it is got, it is already a random card (user report 37.2: "卷轴第一回合也是要变的").
    let mut seen = Vec::new();
    for turn in 0..6 {
        let hand = &g.players[0].hand;
        assert_eq!(hand.len(), 1);
        let d = db().get(hand[0].item.card());
        assert!(d.cid != cid(SCROLL), "turn {turn}");
        assert!(d.pools.timewarp && d.tier == 3 && d.cost == 2, "{}", d.name);
        // It keeps the Scroll's effect while it stays in the hand.
        assert_eq!(hand[0].shifting, Some(cid(SCROLL)));
        seen.push(d.cid);
        end_turn_all(&mut g);
    }
    // It changes every turn (random: not the same card six times).
    assert!(seen.windows(2).any(|w| w[0] != w[1]), "{seen:?}");
}

#[test]
fn scroll_card_stops_changing_once_it_leaves_the_hand() {
    // A seed where the Scroll became a minion: played, it stays that minion.
    let mut g = (0..200)
        .map(game)
        .find_map(|mut g| {
            give(&mut g, 0, SCROLL);
            (db().get(g.players[0].hand[0].item.card()).kind == CardKind::Minion).then_some(g)
        })
        .expect("a seed where the Scroll is a minion");
    g.apply(0, Action::Play { hand: 0, pos: 0 }).unwrap();
    while !g.players[0].pending.is_empty() {
        g.apply(0, Action::Choose(0)).unwrap();
    }
    let on_board = g.players[0].board[0].card;
    end_turn_all(&mut g);
    assert_eq!(g.players[0].board[0].card, on_board);
}

#[test]
fn vaelastrasz_rally_gets_random_dragons() {
    for (id, n) in [(VAELASTRASZ, 1), ("BG34_Giant_585_G", 2)] {
        let mut g = game(24);
        g.players[0].tier = 3;
        set_board(&mut g, 0, &[id]);
        set_board(&mut g, 1, &[SKELETON]);
        let (v, foe) = (eid(&g, 0, 0), eid(&g, 1, 0));
        {
            let mut c = combat_ctx(&mut g);
            run_rally(&mut c, 0, v, foe);
        }
        let hand = hand_cards(&g, 0);
        assert_eq!(hand.len(), n, "{id}");
        for x in hand {
            let d = db().get(x);
            assert!(d.races.intersects(Races::DRAGON) && d.tier <= 3, "{}", d.name);
        }
    }
}

#[test]
fn summoner_spellcraft_transforms_the_tavern_into_the_chosen_type() {
    assert_eq!(db().get(cid(SUMMONER)).spellcraft, Some(cid(SUMMONING)));
    let seed = (0..200)
        .find(|s| game(*s).lobby_races.contains(Races::MECH))
        .expect("a lobby with Mechs");
    let mut g = game(seed);
    set_board(&mut g, 0, &[SUMMONER, ANNOY]);
    let tiers: Vec<u8> = g.players[0]
        .shop
        .iter()
        .filter_map(|s| s.item.as_minion().map(|m| m.tier))
        .collect();
    assert!(!tiers.is_empty());
    give(&mut g, 0, SUMMONING);
    cast_on(&mut g, 0, 1);
    let after: Vec<(u8, Races)> = g.players[0]
        .shop
        .iter()
        .filter_map(|s| s.item.as_minion().map(|m| (m.tier, m.races)))
        .collect();
    assert_eq!(after.iter().map(|x| x.0).collect::<Vec<_>>(), tiers);
    for (_, r) in after {
        assert!(r.intersects(Races::MECH), "{r:?}");
    }
}

#[test]
fn macaw_portrait_gets_a_macaw_whose_rally_also_triggers_a_battlecry() {
    let mut g = game(25);
    g.with_recruit(0, |c| {
        taverngym::content::grant_trinket(c, 0, cid(MACAW_PORTRAIT))
    });
    assert_eq!(hand_cards(&g, 0), vec![cid(MACAW)]);
    // Busker: Battlecry and Deathrattle, 1 Gold next turn each.
    set_board(&mut g, 0, &[MACAW, BUSKER]);
    set_board(&mut g, 1, &[SKELETON]);
    let (m, foe) = (eid(&g, 0, 0), eid(&g, 1, 0));
    {
        let mut c = combat_ctx(&mut g);
        run_rally(&mut c, 0, m, foe);
    }
    assert_eq!(g.players[0].gold_next_turn, 2);

    // Without the Portrait: the Deathrattle only; golden: twice.
    for (id, n) in [(MACAW, 1), ("TB_BaconUps_135", 2)] {
        let mut g = game(25);
        set_board(&mut g, 0, &[id, BUSKER]);
        set_board(&mut g, 1, &[SKELETON]);
        let (m, foe) = (eid(&g, 0, 0), eid(&g, 1, 0));
        {
            let mut c = combat_ctx(&mut g);
            run_rally(&mut c, 0, m, foe);
        }
        assert_eq!(g.players[0].gold_next_turn, n, "{id}");
    }
}
