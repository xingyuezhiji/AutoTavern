// Lord Barov (Friendly Wager, TB_BaconShop_HP_081): a correct guess gives 3 Tavern Coins at
// the start of the next turn; a tie in the guessed combat gives 1 (user rule 11-25).
mod common;
use common::*;

fn coins(g: &Game, p: PlayerId) -> usize {
    g.players[p]
        .hand
        .iter()
        .filter(|i| i.item.card() == cid("BG28_810"))
        .count()
}

/// Barov on player 0 with `guess` stored; player 1's last combat result set, then a new turn.
fn settle(guess: i32, won: bool, lost: bool) -> usize {
    let mut g = game(7301);
    g.set_hero_power(0, 0, cid("TB_BaconShop_HP_081"));
    g.players[0].powers[0].counter = guess;
    let st = &mut g.players[1].stats;
    st.won_last = won;
    st.lost_last = lost;
    st.tied_last = !won && !lost;
    g.start_turn();
    coins(&g, 0)
}

#[test]
fn barov_correct_guess_gives_three_coins() {
    assert_eq!(settle(2, true, false), 3);
    assert_eq!(settle(-2, false, true), 3, "the ghost beats player 1");
}

#[test]
fn barov_wrong_guess_gives_nothing() {
    assert_eq!(settle(2, false, true), 0);
    assert_eq!(settle(-2, true, false), 0);
}

#[test]
fn barov_tie_gives_one_coin() {
    assert_eq!(settle(2, false, false), 1, "guessed player tied");
    assert_eq!(settle(-2, false, false), 1, "guessed the ghost, it tied");
}
