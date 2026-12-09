//! Tests of the patch 37.2 package `p372_ret_a` (one test per card at least).

mod common;
#[allow(unused_imports)]
use common::*;
use taverngym::state::ShopSlot;

const SKELETON: &str = "BG_ICC_026t";
const ALLEYCAT: &str = "BG_CFM_315";
const AUTOMATON: &str = "BG_TTN_401";
const SEFIN: &str = "BG32_332";
const ASSEMBLER: &str = "BG32_172";
const BATTY: &str = "BG31_871";
const BULLY: &str = "BG35_432";
const JUNKER: &str = "BG29_503";
const CHIEFTAIN: &str = "BG35_143";
const DEFLECT: &str = "BGS_071";
const EARTHSONG: &str = "BG35_431";
const EVOKER: &str = "BG32_822";
const HOG: &str = "BG33_888";
const KANGOR: &str = "BGS_012";
const JAZZER: &str = "BG26_159";
const PIPER: &str = "BG26_160";
const REDTUSK: &str = "BG35_433";
const REEF: &str = "BG23_016";
const REVERBER: &str = "BG31_300";
const SCRAPER: &str = "BG26_148";
const SEWER_RAT: &str = "BG19_010";
const LIL_QUILBOAR: &str = "BG26_867";
const VOID_PUP: &str = "BG35_152";
const GHOUL: &str = "BG34_694";
const CLAN: &str = "BG35_149";
const ARROW: &str = "EBG_Spell_014";
const ECHOING_ROAR: &str = "BG28_814";

/// Run the warband's end of turn effects (player 0).
fn eot(g: &mut Game) {
    g.with_recruit(0, |c| {
        c.run_board_hook(0, |s| s.end_of_turn, 1, "end of turn")
    });
}

fn in_hand(g: &Game, id: &str) -> usize {
    let c = cid(id);
    g.players[0]
        .hand
        .iter()
        .filter(|h| h.item.card() == c)
        .count()
}

/// A game whose lobby has minion type `r`.
fn game_with(r: Races) -> Game {
    (1..200)
        .map(game)
        .find(|g| g.lobby_races.intersects(r))
        .unwrap()
}

fn magnetic_mech(c: CardId) -> bool {
    let d = db().get(c);
    d.kw.has(Kw::MAGNETIC) && d.races.intersects(Races::MECH)
}

/// Answer a pending target choice with `eid`.
fn target(g: &mut Game, eid: u32) {
    let Some(Pending::Target { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a target choice")
    };
    let i = options.iter().position(|e| *e == eid).unwrap();
    g.apply(0, Action::Choose(i)).unwrap();
}

/// Player 0's warband `ids` against a Skeleton: the left-most minion dies; returns the cards
/// of player 0's combat board afterwards.
fn left_most_dies(g: &mut Game, ids: &[&str]) -> Vec<CardId> {
    set_board(g, 0, ids);
    set_board(g, 1, &[SKELETON]);
    let mut c = combat_ctx(g);
    let e = c.boards[0][0].eid;
    c.destroy(e);
    c.resolve_deaths();
    c.boards[0].iter().map(|m| m.card).collect()
}

#[test]
fn alleycat_summons_a_cat_to_its_right() {
    let mut g = game(1);
    set_board(&mut g, 0, &[SKELETON]);
    give(&mut g, 0, ALLEYCAT);
    play_last(&mut g, 0);
    let b = &g.players[0].board;
    assert_eq!(b.len(), 3);
    assert_eq!(b[1].card, cid(ALLEYCAT));
    assert_eq!(b[2].card, cid("BG_CFM_315t"));
    assert_eq!((b[2].atk, b[2].hp), (1, 1));
    // Golden: a 2/2 Cat.
    let gold = db().golden_of(cid(ALLEYCAT));
    g.with_recruit(0, |c| c.give_card(0, gold));
    play_last(&mut g, 0);
    let b = &g.players[0].board;
    assert_eq!(b[4].card, db().golden_of(cid("BG_CFM_315t")));
    assert_eq!((b[4].atk, b[4].hp), (2, 2));
}

#[test]
fn ancestral_automaton_grows_with_each_other_automaton_summoned() {
    let mut g = game(2);
    give(&mut g, 0, AUTOMATON);
    give(&mut g, 0, AUTOMATON);
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(3, 4)], "its own summon is no bonus");
    assert_eq!(g.players[0].stats.automatons_summoned, 1);
    // The one in hand counts the summoned one.
    let h = g.players[0].hand[0].item.as_minion().unwrap();
    assert_eq!((h.atk, h.hp), (6, 6));
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(6, 6), (6, 6)]);
    // Wherever it is: a fresh one (Tavern, hand) has +6/+4; a Golden one twice that.
    let m = minion(&mut g, 0, AUTOMATON);
    assert_eq!((m.atk, m.hp), (9, 8));
    let gm = g.with_recruit(0, |c| c.new_minion(0, db().golden_of(cid(AUTOMATON))));
    assert_eq!((gm.atk, gm.hp), (6 + 12, 8 + 8));
    // Summoned in combat (Auto Assembler) counts this game too.
    set_board(&mut g, 1, &[SKELETON]);
    let asm = minion(&mut g, 0, ASSEMBLER);
    g.players[0].board.insert(0, asm);
    {
        let mut c = combat_ctx(&mut g);
        let e = c.boards[0][0].eid;
        c.destroy(e);
        c.resolve_deaths();
        let a = c.boards[0][0].clone();
        assert_eq!(a.card, cid(AUTOMATON));
        // Two others summoned before it.
        assert_eq!((a.atk, a.hp), (3 + 6, 4 + 4));
        // The two in the warband now count it.
        assert_eq!((c.boards[0][1].atk, c.boards[0][1].hp), (9, 8));
    }
    assert_eq!(g.players[0].stats.automatons_summoned, 3);
    assert_eq!(stats(&g, 0)[1..], [(9, 8), (9, 8)]);
}

#[test]
fn apprentice_of_sefin_gains_stats_and_a_bonus_keyword() {
    let mut g = game(3);
    set_board(&mut g, 0, &[SEFIN]);
    eot(&mut g);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.hp), (6, 6));
    assert_eq!(m.kw.count_bonus(), 1);
    eot(&mut g);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.hp), (8, 8));
    assert_eq!(m.kw.count_bonus(), 2, "a keyword it does not have yet");
}

#[test]
fn auto_assembler_summons_an_automaton() {
    let mut g = game(4);
    let after = left_most_dies(&mut g, &[ASSEMBLER]);
    assert_eq!(after, vec![cid(AUTOMATON)]);
    let mut g = game(4);
    let gold_id = db().get(db().golden_of(cid(ASSEMBLER))).id.clone();
    let after = left_most_dies(&mut g, &[gold_id.as_str()]);
    assert_eq!(after, vec![db().golden_of(cid(AUTOMATON))]);
}

#[test]
fn batty_terrorguard_feeds_another_demon_after_a_tavern_spell() {
    let mut g = game(5);
    set_board(&mut g, 0, &[BATTY, VOID_PUP]);
    let shop_minions = |g: &Game| {
        g.players[0]
            .shop
            .iter()
            .filter(|s| s.item.as_minion().is_some())
            .count()
    };
    let before = shop_minions(&g);
    assert!(before > 0);
    give(&mut g, 0, ARROW);
    cast_on(&mut g, 0, 0);
    assert_eq!(shop_minions(&g), before - 1);
    let pup = &g.players[0].board[1];
    assert!(
        pup.atk > 7 && pup.hp > 7,
        "the other Demon ate a Tavern minion"
    );
    assert_eq!(
        stats(&g, 0)[0],
        (6 + 4, 2),
        "Batty itself only got the Arrow"
    );
}

#[test]
fn bristleback_bully_gets_a_taunt_blood_gem() {
    let mut g = game(6);
    assert!(minion(&mut g, 0, BULLY).has(Kw::TAUNT));
    left_most_dies(&mut g, &[BULLY]);
    assert_eq!(in_hand(&g, "BG20_GEM_Taunt"), 1);
    set_board(&mut g, 0, &[JAZZER]);
    cast_on(&mut g, 0, 0);
    let m = &g.players[0].board[0];
    assert_eq!((m.atk, m.hp), (3, 4));
    assert!(m.has(Kw::TAUNT));
}

#[test]
fn clunker_junker_magnetizes_a_discovered_mech() {
    let mut g = game_with(Races::MECH);
    g.players[0].tier = 6;
    set_board(&mut g, 0, &[DEFLECT]);
    let host = g.players[0].board[0].eid;
    give(&mut g, 0, JUNKER);
    play_last(&mut g, 0);
    if matches!(g.players[0].pending.last(), Some(Pending::Target { .. })) {
        target(&mut g, host);
    }
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a Discover")
    };
    assert!(!options.is_empty());
    for o in options {
        assert!(magnetic_mech(o.card()));
    }
    let pick = options[0].card();
    let (a, h) = (db().get(pick).atk, db().get(pick).hp);
    g.apply(0, Action::Choose(0)).unwrap();
    assert!(
        g.players[0].hand.is_empty(),
        "the pick is Magnetized, not kept"
    );
    let m = &g.players[0].board[0];
    assert!(m.attached.contains(&pick));
    assert_eq!((m.atk, m.hp), (3 + a, 2 + h));
}

#[test]
fn deepwater_chieftain_and_deepwater_clan() {
    let mut g = game(8);
    give(&mut g, 0, CHIEFTAIN);
    play_last(&mut g, 0);
    assert_eq!(in_hand(&g, CLAN), 1);
    left_most_dies(&mut g, &[CHIEFTAIN]);
    assert_eq!(in_hand(&g, CLAN), 2, "Deathrattle too");
    // Clan on a non-Murloc: it and the Murlocs get +2/+2.
    set_board(&mut g, 0, &[CHIEFTAIN, ALLEYCAT]);
    cast_on(&mut g, 0, 1);
    assert_eq!(stats(&g, 0), vec![(5, 4), (3, 3)]);
    // On a Murloc: both parts.
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0), vec![(9, 8), (3, 3)]);
}

#[test]
fn deflect_o_bot_gains_attack_and_shield_on_combat_mech_summons() {
    let mut g = game(9);
    set_board(&mut g, 0, &[DEFLECT]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[0].kw.clear(Kw::DIVINE_SHIELD);
    // Not in the recruit phase.
    g.with_recruit(0, |c| {
        c.summon_card(0, 1, cid(AUTOMATON), 1);
    });
    assert_eq!(stats(&g, 0)[0], (3, 2));
    g.players[0].board.truncate(1);
    let mut c = combat_ctx(&mut g);
    assert!(!c.boards[0][0].has(Kw::DIVINE_SHIELD));
    c.summon_card(0, 1, cid(ALLEYCAT), 1);
    assert_eq!(c.boards[0][0].atk, 3, "not a Mech");
    c.summon_card(0, 1, cid(AUTOMATON), 1);
    assert_eq!(c.boards[0][0].atk, 5);
    assert!(c.boards[0][0].has(Kw::DIVINE_SHIELD));
}

#[test]
fn earthsong_shaman_gems_the_warband_once_plus_per_bonus_keyword() {
    let mut g = game(10);
    set_board(&mut g, 0, &[EARTHSONG, ALLEYCAT]);
    // Windfury is a Bonus Keyword: two passes.
    eot(&mut g);
    assert_eq!(stats(&g, 0), vec![(4 + 2, 5 + 2), (1 + 2, 1 + 2)]);
    let e = g.players[0].board[0].eid;
    g.with_recruit(0, |c| c.give_kw(e, Kw::TAUNT));
    eot(&mut g);
    assert_eq!(stats(&g, 0), vec![(9, 10), (6, 6)]);
}

#[test]
fn fire_forged_evoker_buffs_dragons_and_improves_after_tavern_spells() {
    let mut g = game(11);
    set_board(&mut g, 0, &[EVOKER, REVERBER, ALLEYCAT]);
    set_board(&mut g, 1, &[SKELETON]);
    {
        let mut c = combat_ctx(&mut g);
        c.run_board_hook(0, |s| s.start_of_combat, 1, "start of combat");
        let s: Vec<(i32, i32)> = c.boards[0].iter().map(|m| (m.atk, m.hp)).collect();
        assert_eq!(s, vec![(10, 8), (4, 4), (1, 1)]);
    }
    give(&mut g, 0, ARROW);
    cast_on(&mut g, 0, 2);
    assert_eq!(g.players[0].board[0].counter, 1);
    let mut c = combat_ctx(&mut g);
    c.run_board_hook(0, |s| s.start_of_combat, 1, "start of combat");
    let s: Vec<(i32, i32)> = c.boards[0].iter().map(|m| (m.atk, m.hp)).collect();
    assert_eq!(s, vec![(12, 10), (6, 6), (5, 1)]);
}

#[test]
fn hog_watcher_gets_a_divine_shield_blood_gem() {
    let mut g = game(12);
    give(&mut g, 0, HOG);
    play_last(&mut g, 0);
    assert_eq!(in_hand(&g, "BG20_GEM_DivineShield"), 1);
    set_board(&mut g, 0, &[JAZZER, ALLEYCAT]);
    cast_on(&mut g, 0, 1);
    assert!(
        !g.players[0].board[1].has(Kw::DIVINE_SHIELD),
        "not a Quilboar"
    );
    give(&mut g, 0, "BG20_GEM_DivineShield");
    cast_on(&mut g, 0, 0);
    assert!(g.players[0].board[0].has(Kw::DIVINE_SHIELD));
    assert_eq!(stats(&g, 0), vec![(3, 4), (2, 2)]);
}

#[test]
fn kangors_apprentice_summons_the_first_two_mechs_that_died() {
    let mut g = game(13);
    set_board(&mut g, 0, &[DEFLECT, JUNKER, ALLEYCAT, AUTOMATON, KANGOR]);
    set_board(&mut g, 1, &[SKELETON]);
    g.players[0].board[1].set_stats(30, 30);
    let mut c = combat_ctx(&mut g);
    let ids: Vec<u32> = c.boards[0].iter().map(|m| m.eid).collect();
    // Deaths: Alleycat (no Mech), Junker, Automaton, Deflect-o-Bot, then Kangor's Apprentice.
    for i in [2, 1, 3, 0, 4] {
        c.destroy(ids[i]);
        c.resolve_deaths();
    }
    let after: Vec<CardId> = c.boards[0].iter().map(|m| m.card).collect();
    assert_eq!(after, vec![cid(JUNKER), cid(AUTOMATON)]);
    let junker = &c.boards[0][0];
    assert_eq!((junker.atk, junker.hp), (3, 4), "a plain copy");
}

#[test]
fn moon_bacon_jazzer_and_prickly_piper_improve_blood_gems() {
    let mut g = game(14);
    give(&mut g, 0, JAZZER);
    play_last(&mut g, 0);
    assert_eq!(g.players[0].stats.gem_hp, 1);
    left_most_dies(&mut g, &[PIPER]);
    assert_eq!(g.players[0].stats.gem_atk, 1);
    set_board(&mut g, 0, &[ALLEYCAT]);
    give(&mut g, 0, "BG20_GEM");
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0), vec![(1 + 2, 1 + 2)]);
}

#[test]
fn redtusk_thornraiser_gets_a_reborn_blood_gem_each_turn() {
    let mut g = game(15);
    set_board(&mut g, 0, &[REDTUSK]);
    eot(&mut g);
    assert_eq!(in_hand(&g, "BG20_GEM_Reborn"), 1);
    cast_on(&mut g, 0, 0);
    let m = &g.players[0].board[0];
    assert!(m.has(Kw::REBORN));
    assert_eq!((m.atk, m.hp), (4, 8));
}

#[test]
fn reef_explorer_discovers_a_type_you_dont_control() {
    let mut g = game(16);
    g.players[0].tier = 6;
    set_board(&mut g, 0, &[ALLEYCAT, CHIEFTAIN]);
    give(&mut g, 0, REEF);
    play_last(&mut g, 0);
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a Discover")
    };
    assert!(!options.is_empty());
    let have = Races::BEAST.union(Races::MURLOC);
    for o in options {
        let r = db().get(o.card()).races;
        assert!(!r.is_none() && (r.0 & !have.0 & Races::ALL.0) != 0, "{r:?}");
    }
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].hand.len(), 1);
}

const AMALGAM: &str = "TB_BaconShop_HP_033t";

/// Play Reef Explorer on `board`; the Discover options' types (None: no Discover).
fn reef_options(g: &mut Game, board: &[&str]) -> Option<Vec<Races>> {
    g.players[0].tier = 6;
    set_board(g, 0, board);
    give(g, 0, REEF);
    play_last(g, 0);
    match g.players[0].pending.last() {
        Some(Pending::Discover { options, .. }) => {
            Some(options.iter().map(|o| db().get(o.card()).races).collect())
        }
        _ => None,
    }
}

#[test]
fn reef_explorer_an_amalgam_occupies_one_type_only() {
    // User report (37.2): with an Amalgam on board Reef Explorer discovered nothing.
    let mut g = game(16);
    let opts = reef_options(&mut g, &[AMALGAM]).expect("an Amalgam alone: still a Discover");
    assert!(!opts.is_empty());
    let mut g = game(16);
    let opts = reef_options(&mut g, &[ALLEYCAT, AMALGAM, AMALGAM]).expect("Beast + 2 Amalgams");
    assert!(!opts.is_empty());
    for r in opts {
        assert!(r.intersects(Races(Races::ALL.0 & !Races::BEAST.0)), "{r:?}");
    }
}

#[test]
fn types_not_controlled_counts_an_amalgam_as_one_type() {
    use taverngym::content::types_not_controlled;
    let lobby = Races::BEAST.union(Races::MURLOC).union(Races::DEMON);
    let free = |board: &[&str]| {
        let mut g = game(16);
        g.lobby_races = lobby;
        set_board(&mut g, 0, board);
        g.with_recruit(0, |c| types_not_controlled(c, 0, |_| true))
    };
    assert_eq!(free(&[]), lobby);
    assert_eq!(free(&[AMALGAM]), lobby, "which type it takes is open");
    assert_eq!(free(&[AMALGAM, AMALGAM]), lobby);
    assert_eq!(
        free(&[AMALGAM, AMALGAM, AMALGAM]),
        Races::NONE,
        "3 Amalgams take all 3"
    );
    assert_eq!(free(&[ALLEYCAT]), Races::MURLOC.union(Races::DEMON));
    assert_eq!(
        free(&[ALLEYCAT, AMALGAM]),
        Races::MURLOC.union(Races::DEMON)
    );
    assert_eq!(free(&[ALLEYCAT, AMALGAM, AMALGAM]), Races::NONE);
    assert_eq!(free(&[ALLEYCAT, CHIEFTAIN]), Races::DEMON);
    assert_eq!(free(&[ALLEYCAT, CHIEFTAIN, AMALGAM]), Races::NONE);
}

#[test]
fn reverber_drake_casts_echoing_roar_on_a_friendly_dragon() {
    let mut g = game(17);
    set_board(&mut g, 0, &[EVOKER]);
    let ev = g.players[0].board[0].eid;
    give(&mut g, 0, REVERBER);
    play_last(&mut g, 0);
    if matches!(g.players[0].pending.last(), Some(Pending::Target { .. })) {
        target(&mut g, ev);
    }
    let m = &g.players[0].board[0];
    assert!(m.attached.contains(&cid(ECHOING_ROAR)));
    assert_eq!(m.counter, 1, "a Tavern spell you cast (Evoker improves)");
    eot(&mut g);
    assert_eq!(stats(&g, 0)[0], (8 + 3, 6 + 3));
}

#[test]
fn scrap_scraper_gets_a_random_magnetic_mech() {
    let mut g = game_with(Races::MECH);
    g.players[0].tier = 6;
    left_most_dies(&mut g, &[SCRAPER]);
    assert_eq!(g.players[0].hand.len(), 1);
    assert!(magnetic_mech(g.players[0].hand[0].item.card()));
}

#[test]
fn sewer_rat_summons_a_taunt_turtle() {
    let mut g = game(19);
    let after = left_most_dies(&mut g, &[SEWER_RAT]);
    assert_eq!(after, vec![cid("BG19_010t")]);
    let t = minion(&mut g, 0, "BG19_010t");
    assert_eq!((t.atk, t.hp), (2, 3));
    assert!(t.has(Kw::TAUNT));
}

#[test]
fn three_lil_quilboar_plays_three_gems_on_each_quilboar() {
    let mut g = game(20);
    set_board(&mut g, 0, &[LIL_QUILBOAR, JAZZER, ALLEYCAT]);
    set_board(&mut g, 1, &[SKELETON]);
    let mut c = combat_ctx(&mut g);
    let e = c.boards[0][0].eid;
    c.destroy(e);
    c.resolve_deaths();
    let s: Vec<(i32, i32)> = c.boards[0].iter().map(|m| (m.atk, m.hp)).collect();
    assert_eq!(s, vec![(2 + 3, 3 + 3), (1, 1)]);
}

#[test]
fn void_pup_trainer_buffs_low_tier_tavern_minions_this_game() {
    let mut g = game(21);
    let low = minion(&mut g, 0, ALLEYCAT); // Tier 1
    let high = minion(&mut g, 0, KANGOR); // Tier 5
    g.players[0].shop.clear();
    for m in [low, high] {
        g.players[0]
            .shop
            .push(ShopSlot::new(m.eid, Item::Minion(m)));
    }
    give(&mut g, 0, VOID_PUP);
    play_last(&mut g, 0);
    let s: Vec<(i32, i32)> = g.players[0]
        .shop
        .iter()
        .map(|s| {
            let m = s.item.as_minion().unwrap();
            (m.atk, m.hp)
        })
        .collect();
    assert_eq!(s, vec![(4, 4), (3, 6)]);
    assert_eq!(g.players[0].stats.tavern_tier, vec![(3, 3, 3)]);
    // Minions offered later have it too.
    g.players[0].gold = 10;
    g.apply(0, Action::Refresh).unwrap();
    let mut seen = 0;
    for s in &g.players[0].shop {
        if let Some(m) = s.item.as_minion() {
            let d = db().get(m.card);
            if m.tier <= 3 {
                assert_eq!((m.atk, m.hp), (d.atk + 3, d.hp + 3), "{}", d.name);
                seen += 1;
            } else {
                assert_eq!((m.atk, m.hp), (d.atk, d.hp), "{}", d.name);
            }
        }
    }
    assert!(seen > 0);
}

#[test]
fn wintergrasp_ghoul_gets_a_tomb_turning() {
    let mut g = game(22);
    left_most_dies(&mut g, &[GHOUL]);
    assert_eq!(in_hand(&g, "BG34_888"), 1);
}

#[test]
fn pointy_arrow_gives_four_attack() {
    let mut g = game(23);
    set_board(&mut g, 0, &[ALLEYCAT]);
    give(&mut g, 0, ARROW);
    cast_on(&mut g, 0, 0);
    assert_eq!(stats(&g, 0), vec![(5, 1)]);
}

#[test]
fn reef_explorer_ignores_an_amalgams_types() {
    // User ruling 11-29: with an Amalgam on board Reef Explorer must still Discover; the
    // Amalgam's types are ignored (Beast + Murloc + Amalgam in a Beast/Murloc/Demon lobby:
    // Demons).
    let mut g = game(16);
    g.lobby_races = Races::BEAST.union(Races::MURLOC).union(Races::DEMON);
    let opts = reef_options(&mut g, &[ALLEYCAT, CHIEFTAIN, AMALGAM]).expect("a Discover");
    assert!(!opts.is_empty());
    for r in opts {
        assert!(r.intersects(Races::DEMON), "{r:?}");
    }
}
