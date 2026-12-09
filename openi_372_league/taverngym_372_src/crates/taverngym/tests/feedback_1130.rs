//! Player reports of 11-30.

mod common;
use common::*;
use taverngym::types::Races;

/// User ruling 11-30: Demonology (Rally: add a Fodder to your next 3 Refreshes) is not offered
/// in a lobby without Demons, even on a Demon of another type (a Demon / Elemental through the
/// Elementals).
#[test]
fn demonology_needs_demons_in_the_lobby() {
    use taverngym::content::gift_fits;
    let gift = cid("BG36_MidGameEffect_000t66");
    let demon = db().get(cid("BG26_174"));
    assert!(demon.races.intersects(Races::DEMON));
    let mut g = game(1130);
    g.lobby_races = Races(Races::DEMON.0 | Races::ELEMENTAL.0 | Races::MECH.0);
    assert!(g.with_recruit(0, |c| gift_fits(c, 0, gift, demon, 1)), "Demons in the lobby");
    g.lobby_races = Races(Races::DRAGON.0 | Races::ELEMENTAL.0 | Races::MECH.0 | Races::UNDEAD.0);
    assert!(!g.with_recruit(0, |c| gift_fits(c, 0, gift, demon, 1)), "no Demons in the lobby");
}

/// User 11-30: the opponent list shows each opponent's current Hero Powers.
#[test]
fn opponents_view_lists_current_hero_powers() {
    let mut g = game(1132);
    g.players[1].powers.clear();
    g.players[1].set_hero_power(0, cid("BG24_HERO_100p"));
    let v = taverngym::debug::public_view(&g, 0);
    let o = v["opponents"].as_array().unwrap().iter().find(|o| o["id"] == 1).unwrap();
    let ids: Vec<&str> = o["powers"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["BG24_HERO_100p"]);
}

/// Player report 11-30: a Timewarped Scroll became a 2-Chronum "Power of X" (a second Hero Power,
/// PREVIEW_101 / 103 / 105) after the player had bought one. The Scroll never becomes a second
/// Hero Power card, whatever its id.
#[test]
fn timewarped_scroll_never_becomes_a_second_hero_power() {
    let mut seen = 0;
    for seed in 0..300 {
        let mut g = game(11300 + seed);
        g.players[0].hand.clear();
        give(&mut g, 0, "BG34_Treasure_610");
        g.with_recruit(0, |c| taverngym::content::hand_start_of_turn(c, 0));
        for h in &g.players[0].hand {
            let d = db().get(h.item.card());
            if d.id != "BG34_Treasure_610" {
                seen += 1;
            }
            assert!(!d.text.contains("your second Hero Power"), "seed {seed}: Scroll became {}", d.name);
        }
    }
    assert!(seen > 200, "the Scroll transformed only {seen} times");
}

/// Player report 11-30: Timewarped Traveler's Avenge gave a 1-Chronum "Power of X" (a second
/// Hero Power, PREVIEW_102 / 104). It never gives a second Hero Power card.
#[test]
fn timewarped_traveler_never_gives_a_second_hero_power() {
    let mut got = 0;
    for seed in 0..200 {
        let mut g = game(11400 + seed);
        g.players[0].hand.clear();
        set_board(&mut g, 0, &["BG34_Giant_605", "BG34_Giant_306", "BG34_Giant_306", "BG34_Giant_306", "BG34_Giant_306"]);
        let others: Vec<u32> = (1..5).map(|i| g.players[0].board[i].eid).collect();
        {
            let mut c = combat_ctx(&mut g);
            for e in others {
                c.destroy(e);
                c.resolve_deaths();
            }
        }
        for h in &g.players[0].hand {
            let d = db().get(h.item.card());
            got += 1;
            assert!(!d.text.contains("your second Hero Power"), "seed {seed}: Traveler gave {}", d.name);
        }
    }
    assert!(got >= 200, "only {got} cards");
}

/// User ruling 11-30: Street Magician (Akazamzarak's Buddy) is never offered by generic Buddy
/// sources (E.T.C.'s Sign a New Artist): it only changes Akazamzarak's own Hero Power.
#[test]
fn street_magician_not_in_generic_buddy_pool() {
    let magician = cid("TB_BaconShop_HERO_21_Buddy");
    for seed in 0..30 {
        let g = game(2100 + seed);
        assert!(
            !taverngym::content::buddy_pool(&g).contains(&magician),
            "seed {seed}"
        );
    }
}
