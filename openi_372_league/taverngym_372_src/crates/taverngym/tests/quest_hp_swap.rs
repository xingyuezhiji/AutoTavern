//! User ruling 11-25: the Quest taken through Sire Denathrius's Hero Power and its Reward sit in
//! the Hero Power: when that power is replaced, a Quest still in progress and a Reward that is not
//! one-shot go with it (ongoing effects stop; what they already did stays). Quests and Rewards
//! from other sources stay.

mod common;
use common::*;

const DENATHRIUS: &str = "BG24_HERO_100p";
const QUEST: &str = "BG24_Quest_114";
const BLOOD_MOON: &str = "BG27_Reward_815"; // Blood Gems +1/+1; two Blood Gems each turn
const RICHES: &str = "BG33_Reward_012"; // one-shot: a Coin Pouch, +5 max Gold
const VAULT: &str = "BG24_Reward_361";

fn rewards(g: &Game) -> Vec<String> {
    g.players[0].rewards.iter().map(|t| db().get(*t).id.clone()).collect()
}

fn quests(g: &Game) -> Vec<String> {
    g.players[0].quests.iter().map(|q| db().get(q.card).id.clone()).collect()
}

/// Denathrius's power, its Quest offer turned into (QUEST, reward), taken.
fn with_quest(seed: u64, reward: &str) -> Game {
    let mut g = game(seed);
    g.players[0].powers.clear();
    g.players[0].pending.clear();
    g.set_hero_power(0, 0, cid(DENATHRIUS));
    match g.players[0].pending.last_mut() {
        Some(Pending::Quest { options, types }) => {
            *options = vec![(cid(QUEST), cid(reward))];
            *types = vec![(0, 0)];
        }
        other => panic!("no Quest offer: {other:?}"),
    }
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(quests(&g), vec![QUEST]);
    g
}

fn complete(g: &mut Game, q: &str) {
    g.with_recruit(0, |c| c.quest_progress(0, cid(q), 9999));
}

fn swap_power(g: &mut Game) {
    g.players[0].pending.clear();
    give(g, 0, "EBG_Spell_037");
    play_last(g, 0);
    assert!(matches!(g.players[0].pending.last(), Some(Pending::HeroPowerChoice { .. })));
    g.apply(0, Action::Choose(0)).unwrap();
    assert_ne!(db().get(g.players[0].powers[0].card).id, DENATHRIUS);
}

#[test]
fn persistent_reward_goes_with_the_power_and_its_effect_stops() {
    let mut g = with_quest(601, BLOOD_MOON);
    complete(&mut g, QUEST);
    assert_eq!(rewards(&g), vec![BLOOD_MOON]);
    let (a, h) = (g.players[0].stats.gem_atk, g.players[0].stats.gem_hp);
    swap_power(&mut g);
    assert!(rewards(&g).is_empty(), "the Reward sat in the power");
    assert_eq!(g.players[0].stats.gem_atk, a - 1);
    assert_eq!(g.players[0].stats.gem_hp, h - 1);
}

#[test]
fn one_shot_reward_results_stay() {
    let mut g = with_quest(602, RICHES);
    complete(&mut g, QUEST);
    let bonus = g.players[0].max_gold_bonus;
    let hand = g.players[0].hand.len();
    swap_power(&mut g);
    assert_eq!(rewards(&g), vec![RICHES], "a one-shot Reward is not in the power");
    assert_eq!(g.players[0].max_gold_bonus, bonus);
    assert_eq!(g.players[0].hand.len(), hand, "the Coin Pouch stays");
}

#[test]
fn quest_in_progress_goes_and_other_sources_stay() {
    let mut g = with_quest(603, BLOOD_MOON);
    // Another Quest and Reward from elsewhere.
    g.with_recruit(0, |c| c.start_quest(0, cid("BG24_Quest_126"), cid(VAULT)));
    complete(&mut g, "BG24_Quest_126");
    assert_eq!(rewards(&g), vec![VAULT]);
    swap_power(&mut g);
    assert!(quests(&g).is_empty(), "the Quest in progress went with the power");
    assert_eq!(rewards(&g), vec![VAULT]);
    // It can't be completed any more.
    complete(&mut g, QUEST);
    assert_eq!(rewards(&g), vec![VAULT]);
}

#[test]
fn saves_without_the_record_keep_their_rewards() {
    let mut g = with_quest(604, BLOOD_MOON);
    complete(&mut g, QUEST);
    let mut v: serde_json::Value = serde_json::to_value(&g).unwrap();
    for p in v["players"].as_array_mut().unwrap() {
        p.as_object_mut().unwrap().remove("power_quests");
        p.as_object_mut().unwrap().remove("power_quest_offer");
    }
    let mut g: Game = serde_json::from_value(v).unwrap();
    swap_power(&mut g);
    assert_eq!(rewards(&g), vec![BLOOD_MOON]);
}

/// User 11-29: Sire Denathrius's Quest offer never pairs a Quest with Secret Culprit (Moira
/// Bronzebeard); other Quest offers keep it.
#[test]
fn denathrius_never_offers_secret_culprit() {
    let culprit = cid("BG28_Reward_510");
    let mut offers = 0;
    for seed in 0..400 {
        let mut g = game(seed);
        g.players[0].powers.clear();
        g.players[0].pending.clear();
        g.set_hero_power(0, 0, cid(DENATHRIUS));
        if let Some(Pending::Quest { options, .. }) = g.players[0].pending.last() {
            offers += 1;
            assert!(
                options.iter().all(|o| o.1 != culprit),
                "seed {seed}: Secret Culprit offered"
            );
        }
    }
    assert!(offers > 300, "only {offers} offers");
}
