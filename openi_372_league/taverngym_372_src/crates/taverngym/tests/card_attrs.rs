//! Card attribute table (card W's "id + attributes" representation): one row per card index,
//! fixed columns, rows of old cards unchanged when cards are appended.

use serde_json::Value;
use taverngym::card_attrs::{ATTR_F, FEATURES_ATTR, attr_names, attr_rows, features_attr, table};
use taverngym::cards::{CardDb, db};
use taverngym::obs::{OBS_CARDS, observe};
use taverngym::{Game, RulesConfig};

const CARDS_JSON: &str = include_str!("../data/cards.json");

fn row(t: &[f32], index: usize) -> &[f32] {
    &t[index * ATTR_F..(index + 1) * ATTR_F]
}

fn col(name: &str) -> usize {
    attr_names()
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("no column {name}"))
}

#[test]
fn one_row_per_card_index_with_padding_zero() {
    let t = table();
    assert_eq!(attr_names().len(), ATTR_F);
    assert_eq!(t.len(), (db().len() + 1) * ATTR_F);
    assert!(row(t, 0).iter().all(|x| *x == 0.0));
    assert!(t.iter().all(|x| x.is_finite()));
}

#[test]
fn a_known_card_has_its_attributes() {
    // Risen Rider BG25_001: Tier 1 2/1 Undead with Taunt and Reborn (cards.rs test).
    let d = db();
    let c = d.id("BG25_001");
    let r = row(table(), c.idx() + 1);
    assert_eq!(r[col("kind=minion")], 1.0);
    assert_eq!(r[col("kind=hero")], 0.0);
    assert_eq!(r[col("race=UNDEAD")], 1.0);
    assert_eq!(r[col("keyword=TAUNT")], 1.0);
    assert_eq!(r[col("keyword=REBORN")], 1.0);
    assert_eq!(r[col("keyword=DIVINE_SHIELD")], 0.0);
    assert_eq!(r[col("has_golden")], 1.0);
    assert_eq!(r[col("is_golden")], 0.0);
    let lg = |v: f32| v.ln_1p() / 10.0;
    assert!((r[col("tier")] - lg(1.0)).abs() < 1e-6);
    assert!((r[col("attack")] - lg(2.0)).abs() < 1e-6);
    assert!((r[col("health")] - lg(1.0)).abs() < 1e-6);
    assert!((r[col("golden_attack")] - lg(4.0)).abs() < 1e-6);
    let g = row(table(), d.golden_of(c).idx() + 1);
    assert_eq!(g[col("is_golden")], 1.0);
}

#[test]
fn numbers_come_from_the_text_in_order() {
    let d = db();
    let c = d
        .iter()
        .find(|c| c.is_minion() && c.text.contains("+2/+1"))
        .expect("a +2/+1 card");
    let r = row(table(), c.cid.idx() + 1);
    let digits = taverngym::card_attrs::text_numbers(&c.text);
    assert!(
        digits.windows(2).any(|w| w == [2, 1]),
        "{} {:?}",
        c.text,
        digits
    );
    let lg = |v: f32| v.ln_1p() / 10.0;
    assert!((r[col("number0")] - lg(digits[0] as f32)).abs() < 1e-6);
}

#[test]
fn appending_a_card_keeps_old_rows() {
    let mut v: Value = serde_json::from_str(CARDS_JSON).unwrap();
    let cards = v["cards"].as_array_mut().unwrap();
    let mut extra = cards
        .iter()
        .find(|c| c["kind"] == "minion")
        .unwrap()
        .clone();
    extra["id"] = Value::from("ZZ_ATTR_TEST_001");
    extra["golden"] = Value::from("");
    cards.push(extra);
    let new = CardDb::from_json(&serde_json::to_string(&v).unwrap());
    let rows = attr_rows(&new);
    let old = table();
    assert_eq!(rows.len(), old.len() + ATTR_F);
    assert_eq!(&rows[..old.len()], old);
}

#[test]
fn the_optional_block_follows_the_card_indices() {
    let g = Game::new(3, RulesConfig::default());
    let o = observe(&g, 0);
    assert_eq!(o.cards.len(), OBS_CARDS);
    let mut out = vec![9.0; FEATURES_ATTR];
    features_attr(&o.cards, &mut out).unwrap();
    for (i, ci) in o.cards.iter().enumerate() {
        assert_eq!(
            &out[i * ATTR_F..(i + 1) * ATTR_F],
            row(table(), *ci as usize),
            "slot {i}"
        );
    }
    assert!(features_attr(&o.cards[1..], &mut out).is_err());
    assert!(features_attr(&[db().len() as i32 + 1], &mut [0.0; ATTR_F]).is_err());
}

// ---- card I columns (spell school, referenced keywords, triggers, effects, mentioned types),
// appended after the first 72.

const CARD_EXT: &str = include_str!("../data/card_ext.json");

#[test]
fn the_first_72_columns_are_unchanged_and_card_i_columns_follow() {
    use taverngym::card_attrs::{BASE_F, EXT_F};
    let n = attr_names();
    assert_eq!(BASE_F, 72);
    assert_eq!(ATTR_F, BASE_F + EXT_F);
    assert_eq!(n[0], "kind=minion");
    assert_eq!(n[71], "golden_number3");
    assert!(n[72].starts_with("spell_school="), "{}", n[72]);
    assert_eq!(n[ATTR_F - 1], "ext_missing");
    let ext: Value = serde_json::from_str(CARD_EXT).unwrap();
    let vocab: usize = ext["vocab"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v.as_array().unwrap().len())
        .sum();
    assert_eq!(EXT_F, vocab + 1);
}

#[test]
fn card_i_columns_match_the_table() {
    let ext: Value = serde_json::from_str(CARD_EXT).unwrap();
    let d = db();
    let mut checked = 0;
    for c in d.iter().filter(|c| !c.is_golden()) {
        let Some(e) = ext["cards"].get(&c.id) else {
            let r = row(table(), c.cid.idx() + 1);
            assert_eq!(r[col("ext_missing")], 1.0, "{}", c.id);
            continue;
        };
        let r = row(table(), c.cid.idx() + 1);
        assert_eq!(r[col("ext_missing")], 0.0);
        for (field, vals) in ext["vocab"].as_object().unwrap() {
            for v in vals.as_array().unwrap() {
                let v = v.as_str().unwrap();
                let want = e
                    .get(field)
                    .and_then(|x| x.as_array())
                    .is_some_and(|a| a.iter().any(|x| x == v));
                assert_eq!(
                    r[col(&format!("{field}={v}"))],
                    want as u8 as f32,
                    "{} {field}={v}",
                    c.id
                );
            }
        }
        // A golden card reads its normal card's row.
        if let Some(g) = c.golden {
            let gr = row(table(), g.idx() + 1);
            assert_eq!(&gr[72..], &r[72..], "{}", c.id);
        }
        checked += 1;
    }
    assert!(checked > 1500, "{checked}");
}
