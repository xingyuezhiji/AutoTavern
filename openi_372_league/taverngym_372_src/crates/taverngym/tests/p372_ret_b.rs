//! Tests of the patch 37.2 package `p372_ret_b` (one test per card at least).

mod common;
#[allow(unused_imports)]
use common::*;
use taverngym::combat::attack_now;

const WINNER: &str = "BG30_103";
const MANTID: &str = "BG22_402";
const MANASABER: &str = "BG26_800";
const CUBLING: &str = "BG26_800t";
const MACAW: &str = "BGS_078";
const SHADOWDANCER: &str = "BG32_891";
const INQUISITOR: &str = "BG32_892";
const WHELP: &str = "PREVIEW_076";
const ENGINEER: &str = "BG31_301";
const NETHER_DRAKE: &str = "BG24_003";
const IGNITION: &str = "BG28_595";
const DJINNI: &str = "BGS_121";
const SPARKBOT: &str = "BG33_809";
const JOUSTER: &str = "BG34_175";
const PAINTER: &str = "BG33_893";
const PEGGY: &str = "BG25_032";
const CAPTAIN: &str = "BG33_826";
const WARLORD: &str = "BG33_884";
const ABOMINATION: &str = "BG30_124";
const CRASHER: &str = "BG30_129";

const SKELETON: &str = "BG_ICC_026t"; // 1/1 Undead
const STAFF: &str = "BG28_886"; // Staff of Enrichment, Tier 3 Tavern spell
const SANCTIFY: &str = "BG33_817"; // Tier 4 Tavern spell
const MODULE: &str = "BG_BOT_911"; // Annoy-o-Module, Magnetic Mech
const TRIPLE_REWARD: &str = "TB_BaconShop_Triples_01";

const BONUS: [Kw; 6] = [
    Kw::TAUNT,
    Kw::DIVINE_SHIELD,
    Kw::WINDFURY,
    Kw::REBORN,
    Kw::VENOMOUS,
    Kw::RESILIENT,
];

fn eot(g: &mut Game) {
    g.with_recruit(0, |c| {
        c.run_board_hook(0, |s| s.end_of_turn, 1, "end of turn")
    });
}

fn sot(g: &mut Game) {
    g.with_recruit(0, |c| {
        c.run_board_hook(0, |s| s.start_of_turn, 1, "start of turn")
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

fn game_with(r: Races) -> Game {
    (1..200)
        .map(game)
        .find(|g| g.lobby_races.intersects(r))
        .unwrap()
}

fn bonus_count(m: &Minion) -> usize {
    BONUS.iter().filter(|k| m.has(**k)).count()
}

/// Player 1 gets a harmless 0/100 punching bag.
fn bag(g: &mut Game) {
    set_board(g, 1, &[SKELETON]);
    g.players[1].board[0].set_stats(0, 100);
}

/// Answer a pending target choice (if any) with the board minion at `idx`.
fn choose_board(g: &mut Game, idx: usize) {
    let eid = g.players[0].board[idx].eid;
    if let Some(Pending::Target { options, .. }) = g.players[0].pending.last() {
        assert!(
            !options.contains(&g.players[0].board[0].eid),
            "another minion"
        );
        let i = options.iter().position(|e| *e == eid).unwrap();
        g.apply(0, Action::Choose(i)).unwrap();
    }
}

#[test]
fn free_travel_winner_mission_pays_once_after_surviving_combat() {
    let mut g = game(1);
    give(&mut g, 0, WINNER);
    play_last(&mut g, 0);
    // Dies in a combat: no reward at the next turn start.
    let w = g.players[0].board[0].eid;
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(w);
        c.resolve_deaths();
    }
    assert_eq!(g.players[0].board[0].counter, -1);
    sot(&mut g);
    assert_eq!(in_hand(&g, TRIPLE_REWARD), 0);
    assert_eq!(g.players[0].board[0].counter, 0);
    // Survives the next one: one Triple Reward.
    sot(&mut g);
    assert_eq!(in_hand(&g, TRIPLE_REWARD), 1);
    // The Mission is complete: never again, even after a death.
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(w);
        c.resolve_deaths();
    }
    sot(&mut g);
    sot(&mut g);
    assert_eq!(in_hand(&g, TRIPLE_REWARD), 1);
    // The golden gets two.
    let mut g = game(2);
    set_board(&mut g, 0, &["BG30_103_G"]);
    sot(&mut g);
    assert_eq!(in_hand(&g, TRIPLE_REWARD), 2);
}

#[test]
fn free_travel_winner_rewards_in_a_real_game() {
    let mut g = game(3);
    give(&mut g, 0, WINNER);
    play_last(&mut g, 0);
    end_turn_all(&mut g);
    assert_eq!(in_hand(&g, TRIPLE_REWARD), 1);
}

#[test]
fn mantid_queen_has_innate_venomous() {
    // Mantid Queen keeps its original Venomous (normal and golden).
    for id in [MANTID, "BG22_402_G"] {
        assert!(db().get(cid(id)).kw.has(Kw::VENOMOUS), "{id} card data");
        let mut g = game(4);
        give(&mut g, 0, id);
        play_last(&mut g, 0);
        assert!(g.players[0].board[0].has(Kw::VENOMOUS), "{id} played");
    }
}

#[test]
fn mantid_queen_gains_per_minion_type() {
    let mut g = game(4);
    // Undead, Beast, Demon: three types.
    set_board(&mut g, 0, &[MANTID, SKELETON, MANASABER, SHADOWDANCER]);
    bag(&mut g);
    let before = bonus_count(&g.players[0].board[0]);
    let mut c = combat_ctx(&mut g);
    c.run_board_hook(0, |s| s.start_of_combat, 1, "soc");
    let q = &c.boards[0][0];
    assert_eq!((q.atk, q.hp), (5 + 15, 5 + 15));
    assert_eq!(bonus_count(q), before + 3);
    drop(c);
    // Golden: +10/+10 and two keywords per type (one type here).
    set_board(&mut g, 0, &["BG22_402_G", SKELETON]);
    let before = bonus_count(&g.players[0].board[0]);
    let mut c = combat_ctx(&mut g);
    c.run_board_hook(0, |s| s.start_of_combat, 1, "soc");
    let q = &c.boards[0][0];
    assert_eq!((q.atk, q.hp), (10 + 10, 10 + 10));
    assert_eq!(bonus_count(q), (before + 2).min(6));
}

#[test]
fn manasaber_summons_two_cublings() {
    let mut g = game(5);
    set_board(&mut g, 0, &[MANASABER]);
    bag(&mut g);
    let mut c = combat_ctx(&mut g);
    let e = c.boards[0][0].eid;
    c.destroy(e);
    c.resolve_deaths();
    let cubs: Vec<(i32, i32, bool)> = c.boards[0]
        .iter()
        .map(|m| (m.atk, m.hp, m.has(Kw::TAUNT) && m.is_card(CUBLING)))
        .collect();
    assert_eq!(cubs, vec![(0, 1, true), (0, 1, true)]);
    drop(c);
    set_board(&mut g, 0, &["BG26_800_G"]);
    let mut c = combat_ctx(&mut g);
    let e = c.boards[0][0].eid;
    c.destroy(e);
    c.resolve_deaths();
    assert_eq!(c.boards[0].len(), 4);
    assert!(c.boards[0].iter().all(|m| m.is_card(CUBLING) && m.hp == 1));
}

#[test]
fn macaw_rally_triggers_the_left_most_other_deathrattle() {
    let mut g = game(6);
    set_board(&mut g, 0, &[MANASABER, MACAW]);
    bag(&mut g);
    let mut c = combat_ctx(&mut g);
    let macaw = c.boards[0][1].eid;
    attack_now(&mut c, 0, macaw);
    let cubs = c.boards[0].iter().filter(|m| m.is_card(CUBLING)).count();
    assert_eq!(cubs, 2, "Manasaber's Deathrattle once");
    assert!(c.boards[0][0].is_card(MANASABER), "it stays alive");
    drop(c);
    // Golden: twice.
    set_board(&mut g, 0, &[MANASABER, "TB_BaconUps_135"]);
    let mut c = combat_ctx(&mut g);
    let macaw = c.boards[0][1].eid;
    attack_now(&mut c, 0, macaw);
    let cubs = c.boards[0].iter().filter(|m| m.is_card(CUBLING)).count();
    assert_eq!(cubs, 4);
}

#[test]
fn shadowdancer_gives_a_staff_of_enrichment() {
    let mut g = game(7);
    set_board(&mut g, 0, &[SHADOWDANCER]);
    bag(&mut g);
    assert!(g.players[0].board[0].has(Kw::TAUNT));
    {
        let mut c = combat_ctx(&mut g);
        let e = c.boards[0][0].eid;
        c.destroy(e);
        c.resolve_deaths();
    }
    assert_eq!(in_hand(&g, STAFF), 1);
    set_board(&mut g, 0, &["BG32_891_G"]);
    {
        let mut c = combat_ctx(&mut g);
        let e = c.boards[0][0].eid;
        c.destroy(e);
        c.resolve_deaths();
    }
    assert_eq!(in_hand(&g, STAFF), 3);
}

#[test]
fn dream_inquisitor_hurts_your_hero_and_buffs_demons_on_tavern_spells() {
    let mut g = game(8);
    set_board(&mut g, 0, &[INQUISITOR, SHADOWDANCER, SKELETON]);
    let hp = g.players[0].health + g.players[0].armor;
    give(&mut g, 0, STAFF);
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(6, 6), (5, 4), (1, 1)]);
    assert_eq!(g.players[0].health + g.players[0].armor, hp - 1);
}

#[test]
fn emerald_proto_whelp_grows_at_end_of_turn() {
    let mut g = game(9);
    set_board(&mut g, 0, &[WHELP, "PREVIEW_076_G"]);
    let gold = minion(&mut g, 0, "PREVIEW_076_G");
    eot(&mut g);
    assert_eq!(stats(&g, 0), vec![(1, 4), (gold.atk + 2, gold.hp + 2)]);
}

#[test]
fn efficient_engineer_triggers_another_minions_end_of_turn() {
    let mut g = game(10);
    set_board(&mut g, 0, &[ENGINEER, WHELP]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    choose_board(&mut g, 1);
    assert_eq!(g.players[0].gold, 9);
    assert_eq!(stats(&g, 0)[1], (1, 4));
    // Golden: twice.
    let mut g = game(11);
    set_board(&mut g, 0, &["BG31_301_G", WHELP]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    choose_board(&mut g, 1);
    assert_eq!(stats(&g, 0)[1], (2, 5));
}

#[test]
fn nether_drake_buffs_dragons_and_improves() {
    let mut g = game(12);
    set_board(&mut g, 0, &[NETHER_DRAKE, SKELETON]);
    eot(&mut g);
    assert_eq!(stats(&g, 0), vec![(6, 14), (1, 1)]);
    eot(&mut g);
    assert_eq!(stats(&g, 0)[0], (10, 18));
    eot(&mut g);
    assert_eq!(stats(&g, 0)[0], (16, 24));
    // Golden: +4/+4, then +8/+8.
    set_board(&mut g, 0, &["BG24_003_G"]);
    let (a, h) = stats(&g, 0)[0];
    eot(&mut g);
    eot(&mut g);
    assert_eq!(stats(&g, 0)[0], (a + 12, h + 12));
}

#[test]
fn ignition_specialist_gets_two_tavern_spells() {
    let mut g = game(13);
    g.players[0].tier = 5;
    set_board(&mut g, 0, &[IGNITION]);
    eot(&mut g);
    let spells: Vec<CardId> = g.players[0].hand.iter().map(|h| h.item.card()).collect();
    assert_eq!(spells.len(), 2);
    for s in spells {
        let d = db().get(s);
        assert!(d.tier <= 5 && d.kind == taverngym::cards::CardKind::TavernSpell);
    }
    g.players[0].hand.clear();
    set_board(&mut g, 0, &["BG28_595_G"]);
    eot(&mut g);
    assert_eq!(g.players[0].hand.len(), 4);
}

#[test]
fn gentle_djinni_gets_a_random_elemental() {
    let mut g = game_with(Races::ELEMENTAL);
    g.players[0].tier = 6;
    set_board(&mut g, 0, &[DJINNI]);
    bag(&mut g);
    {
        let mut c = combat_ctx(&mut g);
        let e = c.boards[0][0].eid;
        c.destroy(e);
        c.resolve_deaths();
    }
    assert_eq!(g.players[0].hand.len(), 1);
    let card = g.players[0].hand[0].item.card();
    assert!(db().get(card).races.intersects(Races::ELEMENTAL));
}

#[test]
fn divine_sparkbot_gives_a_sanctify() {
    let mut g = game(14);
    set_board(&mut g, 0, &[SPARKBOT]);
    bag(&mut g);
    let m = &g.players[0].board[0];
    assert!(m.has(Kw::TAUNT) && m.has(Kw::DIVINE_SHIELD));
    {
        let mut c = combat_ctx(&mut g);
        let e = c.boards[0][0].eid;
        c.destroy(e);
        c.resolve_deaths();
    }
    assert_eq!(in_hand(&g, SANCTIFY), 1);
}

#[test]
fn junk_jouster_buffs_your_minions_after_a_magnetization() {
    let mut g = game(15);
    set_board(&mut g, 0, &[JOUSTER, SKELETON]);
    let module = minion(&mut g, 0, MODULE);
    g.with_recruit(0, |c| {
        c.add_to_hand(0, Item::Minion(module));
    });
    g.apply(0, Action::Magnetize { hand: 0, board: 0 }).unwrap();
    assert_eq!(stats(&g, 0)[1], (6, 6));
    assert!(g.players[0].board[0].atk >= 10);
}

#[test]
fn primitive_painter_counts_cards_of_tier_three_or_below() {
    let mut g = game(16);
    set_board(&mut g, 0, &[PAINTER]);
    give(&mut g, 0, MANASABER); // Tier 1 minion
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (7, 11));
    give(&mut g, 0, SANCTIFY); // Tier 4 spell: no
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (7, 11));
    give(&mut g, 0, STAFF); // Tier 3 spell
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (11, 15));
}

#[test]
fn peggy_buffs_another_pirate_when_a_card_is_added() {
    let mut g = game(17);
    set_board(&mut g, 0, &[PEGGY, CAPTAIN, SKELETON]);
    give(&mut g, 0, STAFF);
    assert_eq!(stats(&g, 0), vec![(2, 2), (8, 8), (1, 1)]);
    // No other Pirate: nothing.
    set_board(&mut g, 0, &[PEGGY, SKELETON]);
    give(&mut g, 0, STAFF);
    assert_eq!(stats(&g, 0), vec![(2, 2), (1, 1)]);
}

#[test]
fn wizened_captain_buffs_pirates_on_tavern_spells() {
    let mut g = game(18);
    set_board(&mut g, 0, &[CAPTAIN, SKELETON]);
    give(&mut g, 0, STAFF);
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0), vec![(9, 8), (1, 1)]);
}

#[test]
fn bloodsnout_warlord_gems_everyone_when_a_rally_minion_attacks() {
    let mut g = game(19);
    set_board(&mut g, 0, &[WARLORD, MACAW]);
    bag(&mut g);
    let mut c = combat_ctx(&mut g);
    let macaw = c.boards[0][1].eid;
    attack_now(&mut c, 0, macaw);
    assert_eq!((c.boards[0][0].atk, c.boards[0][0].hp), (5 + 3, 5 + 3));
    assert_eq!(c.boards[0][1].atk, 4 + 3);
    // A minion without Rally attacking: nothing.
    let w = c.boards[0][0].eid;
    attack_now(&mut c, 0, w);
    assert_eq!(c.boards[0][0].hp, 8);
}

#[test]
fn thundering_abomination_grows_on_undead_summons() {
    let mut g = game(20);
    set_board(&mut g, 0, &[ABOMINATION]);
    give(&mut g, 0, SKELETON);
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (4, 8));
    give(&mut g, 0, MANASABER); // a Beast: no
    play_last(&mut g, 0);
    assert_eq!(stats(&g, 0)[0], (4, 8));
    // Full board: +6/+6 for an Undead that doesn't fit, nothing for a Beast.
    set_board(
        &mut g,
        0,
        &[
            ABOMINATION,
            SKELETON,
            SKELETON,
            SKELETON,
            SKELETON,
            SKELETON,
            SKELETON,
        ],
    );
    g.with_recruit(0, |c| {
        c.summon_card(0, 7, cid(SKELETON), 1);
        c.summon_card(0, 7, cid(CUBLING), 1);
    });
    assert_eq!(stats(&g, 0)[0], (2 + 6, 6 + 6));
    // Permanent in combat.
    set_board(&mut g, 0, &[ABOMINATION]);
    bag(&mut g);
    {
        let mut c = combat_ctx(&mut g);
        c.summon_card(0, 1, cid(SKELETON), 1);
    }
    assert_eq!(stats(&g, 0)[0], (4, 8));
}

#[test]
fn catacomb_crasher_buffs_permanently_on_excess_summons() {
    let mut g = game(21);
    set_board(
        &mut g,
        0,
        &[
            CRASHER, SKELETON, SKELETON, SKELETON, SKELETON, SKELETON, SKELETON,
        ],
    );
    g.with_recruit(0, |c| {
        c.summon_card(0, 7, cid(CUBLING), 2);
    });
    assert_eq!(stats(&g, 0)[0], (4 + 4, 10 + 4));
    assert_eq!(stats(&g, 0)[6], (1 + 4, 1 + 4));
    bag(&mut g);
    {
        let mut c = combat_ctx(&mut g);
        c.summon_card(0, 7, cid(CUBLING), 1);
    }
    assert_eq!(stats(&g, 0)[0], (10, 16), "kept after combat");
}

#[test]
fn efficient_engineer_triggers_akali_on_its_copy_turn() {
    // Akali, Rock Rhino (Voone's buddy): "at the end of every 2 turns". On the turn it copies
    // ("this turn!"), Efficient Engineer triggers it: a plain copy of the left-most hand card.
    const AKALI: &str = "BG26_HERO_104_Buddy";
    let mut g = game(15);
    set_board(&mut g, 0, &[ENGINEER, AKALI]);
    give(&mut g, 0, STAFF);
    end_turn_all(&mut g); // turn 1 end: "1 turn left"
    assert_eq!(in_hand(&g, STAFF), 1);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    choose_board(&mut g, 1);
    assert_eq!(
        in_hand(&g, STAFF),
        2,
        "Engineer triggers Akali on its copy turn"
    );
    // Its own end of turn still copies that turn.
    end_turn_all(&mut g);
    assert_eq!(in_hand(&g, STAFF), 3);
    // Not the copy turn: nothing, and the count is not moved.
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    choose_board(&mut g, 1);
    assert_eq!(in_hand(&g, STAFF), 3);
    end_turn_all(&mut g);
    assert_eq!(in_hand(&g, STAFF), 3);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    choose_board(&mut g, 1);
    assert_eq!(in_hand(&g, STAFF), 4);
}

#[test]
fn scouts_improve_at_the_end_of_turn_so_engineer_and_drakkari_reach_them() {
    // User 11-29: Patient Scout's "Improves each turn" is an end of turn effect (Drakkari
    // Enchanter doubles it in the game), so Efficient Engineer also improves it once.
    // Timewarped Scout too (feedback 11-30).
    for scout in ["BG24_715", "PREVIEW_133", "BG34_Giant_333"] {
        let mut g = game(30);
        set_board(&mut g, 0, &[ENGINEER, scout]);
        g.players[0].gold = 10;
        g.apply(0, Action::Activate(0)).unwrap();
        choose_board(&mut g, 1);
        assert_eq!(g.players[0].board[1].counter, 1, "{scout}: Engineer improves it");
        let mut g = game(31);
        set_board(&mut g, 0, &["BG26_ICC_901", scout]);
        g.with_recruit(0, |c| {
            let mult = c.end_of_turn_mult(0);
            c.run_board_hook(0, |s| s.end_of_turn, mult, "end of turn")
        });
        assert_eq!(g.players[0].board[1].counter, 2, "{scout}: Drakkari doubles it");
    }    // Timewarped Engineer triggers all friendly end of turn effects: Timewarped Scout improves.
    let mut g = game(32);
    set_board(&mut g, 0, &["PREVIEW_211", "BG34_Giant_333"]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    assert_eq!(g.players[0].board[1].counter, 1, "Timewarped Engineer improves it");
}
