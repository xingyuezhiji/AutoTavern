//! Card attributes for the "id + attributes" card representation (our card W / card J plan):
//! a static row of numbers per card, indexed like the observation's `cards` (row 0 = empty
//! slot, row `CardId + 1` = that card), so a model can read what a card is even for an id it
//! has never trained on.
//!
//! Columns are a fixed vocabulary (the engine's kinds, types, keywords and mechanics), never
//! derived from the data: appending cards to the registry (`cards::FROZEN_LEN`) appends rows
//! and leaves every old row and every column as it was. Scalars use card W's signed log scale
//! `sign(v) ln(1 + |v|) / 10`.
//!
//! Card W's fields that `cards.json` does not carry (spell school, referenced keywords,
//! triggers, effect categories, mentioned types) come from our card I table
//! (`data/card_ext.json`), appended after the first `BASE_F` columns; `numbers` are read from the
//! English text.
//! `features_attr` is the optional observation block: the rows for an observation's card
//! indices, `FEATURES_ATTR` floats; the existing observation is unchanged.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

use crate::cards::{CardDb, CardDef, CardKind, db};
use crate::obs::OBS_CARDS;
use crate::types::{Kw, Races};

pub const ATTR_VERSION: &str = "tg-card-attrs-v2";

const KINDS: [(CardKind, &str); 10] = [
    (CardKind::Minion, "minion"),
    (CardKind::TavernSpell, "tavern_spell"),
    (CardKind::Spell, "spell"),
    (CardKind::Hero, "hero"),
    (CardKind::HeroPower, "hero_power"),
    (CardKind::TrinketLesser, "trinket_lesser"),
    (CardKind::TrinketGreater, "trinket_greater"),
    (CardKind::DarkGift, "dark_gift"),
    (CardKind::Quest, "quest"),
    (CardKind::QuestReward, "quest_reward"),
];
/// `types::Mech` bits in order.
const MECHS: [&str; 11] = [
    "BATTLECRY",
    "DEATHRATTLE",
    "START_OF_COMBAT",
    "END_OF_TURN",
    "AVENGE",
    "RALLY",
    "CHOOSE_ONE",
    "DISCOVER",
    "AURA",
    "MAGNETIC",
    "ACTIVATE",
];
const SCALARS: [&str; 7] = [
    "tier",
    "attack",
    "health",
    "cost",
    "armor",
    "golden_attack",
    "golden_health",
];
/// Numbers of the text (and of the golden version's text), first ones in order.
const NUMBER_SLOTS: usize = 4;

/// The first columns, from `cards.json` (v1).
pub const BASE_F: usize = KINDS.len()
    + Races::COUNT
    + Races::COUNT
    + Kw::OBS_COUNT
    + MECHS.len()
    + SCALARS.len()
    + 2
    + 2 * NUMBER_SLOTS;
/// Columns from our card I table (`data/card_ext.json`, built by `tools/gen_card_ext.py`):
/// one per vocabulary value of spell school, referenced keywords, triggers, effects and
/// mentioned types, then `ext_missing` (the card is not in that table). Appended after
/// `BASE_F`; the vocabulary only grows, so raising this appends columns.
pub const EXT_F: usize = 81;
pub const ATTR_F: usize = BASE_F + EXT_F;
/// Size of the optional observation block (`features_attr`).
pub const FEATURES_ATTR: usize = OBS_CARDS * ATTR_F;

/// Column names, in order: `kind=*`, `race=*`, `assoc=*` (hero-association types), `keyword=*`,
/// `mech=*`, the scalars, `has_golden`, `is_golden`, `number0..3`, `golden_number0..3`, then
/// `<field>=<value>` for the card I columns and `ext_missing`.
pub fn attr_names() -> Vec<String> {
    let mut n: Vec<String> = KINDS.iter().map(|k| format!("kind={}", k.1)).collect();
    n.extend(Races::NAMES.iter().map(|r| format!("race={r}")));
    n.extend(Races::NAMES.iter().map(|r| format!("assoc={r}")));
    n.extend(Kw::NAMES[..Kw::OBS_COUNT].iter().map(|k| format!("keyword={k}")));
    n.extend(MECHS.iter().map(|m| format!("mech={m}")));
    n.extend(SCALARS.iter().map(|s| s.to_string()));
    n.push("has_golden".into());
    n.push("is_golden".into());
    n.extend((0..NUMBER_SLOTS).map(|i| format!("number{i}")));
    n.extend((0..NUMBER_SLOTS).map(|i| format!("golden_number{i}")));
    for (field, vals) in &ext().vocab {
        n.extend(vals.iter().map(|v| format!("{field}={v}")));
    }
    n.push("ext_missing".into());
    n
}

/// The card I columns: vocabulary by field (in order) and each card's set columns.
struct Ext {
    vocab: Vec<(String, Vec<String>)>,
    cards: HashMap<String, Vec<usize>>,
}

fn ext() -> &'static Ext {
    static E: OnceLock<Ext> = OnceLock::new();
    E.get_or_init(|| {
        let v: Value =
            serde_json::from_str(include_str!("../data/card_ext.json")).expect("card_ext.json");
        let mut vocab = vec![];
        let mut col: HashMap<(String, String), usize> = HashMap::new();
        for f in v["fields"].as_array().expect("fields") {
            let f = f.as_str().expect("field name").to_string();
            let vals: Vec<String> = v["vocab"][&f]
                .as_array()
                .expect("vocab")
                .iter()
                .map(|x| x.as_str().expect("value").to_string())
                .collect();
            for x in &vals {
                col.insert((f.clone(), x.clone()), col.len());
            }
            vocab.push((f, vals));
        }
        assert_eq!(
            col.len() + 1,
            EXT_F,
            "card_ext.json vocabulary != EXT_F - 1"
        );
        let mut cards = HashMap::new();
        for (id, e) in v["cards"].as_object().expect("cards") {
            let mut set = vec![];
            for (f, vals) in e.as_object().expect("card") {
                for x in vals.as_array().expect("values") {
                    let x = x.as_str().expect("value");
                    set.push(col[&(f.clone(), x.to_string())]);
                }
            }
            cards.insert(id.clone(), set);
        }
        Ext { vocab, cards }
    })
}

fn scale(v: f32) -> f32 {
    v.signum() * v.abs().ln_1p() / 10.0
}

/// The integers of a card text, in order (markup and other characters are separators).
pub fn text_numbers(text: &str) -> Vec<i64> {
    let mut out = vec![];
    let mut cur: Option<i64> = None;
    for ch in text.chars() {
        match ch.to_digit(10) {
            Some(d) => cur = Some(cur.unwrap_or(0).saturating_mul(10).saturating_add(d as i64)),
            None => {
                if let Some(v) = cur.take() {
                    out.push(v);
                }
            }
        }
    }
    out.extend(cur);
    out
}

fn bits(row: &mut [f32], i: &mut usize, mask: u32, n: usize) {
    for k in 0..n {
        row[*i] = (mask >> k & 1) as f32;
        *i += 1;
    }
}

fn fill(d: &CardDb, c: &CardDef, row: &mut [f32]) {
    let mut i = 0;
    for (k, _) in KINDS {
        row[i] = (c.kind == k) as u8 as f32;
        i += 1;
    }
    bits(row, &mut i, c.races.0 as u32, Races::COUNT);
    bits(row, &mut i, c.assoc.0 as u32, Races::COUNT);
    bits(row, &mut i, c.kw.0, Kw::OBS_COUNT);
    bits(row, &mut i, c.mech.0, MECHS.len());
    let golden = c.golden.map(|g| d.get(g));
    for v in [
        c.tier as i32,
        c.atk,
        c.hp,
        c.cost,
        c.armor,
        golden.map_or(0, |g| g.atk),
        golden.map_or(0, |g| g.hp),
    ] {
        row[i] = scale(v as f32);
        i += 1;
    }
    row[i] = golden.is_some() as u8 as f32;
    row[i + 1] = c.is_golden() as u8 as f32;
    i += 2;
    for text in [Some(&c.text), golden.map(|g| &g.text)] {
        let nums = text.map(|t| text_numbers(t)).unwrap_or_default();
        for k in 0..NUMBER_SLOTS {
            row[i] = nums.get(k).map_or(0.0, |v| scale(*v as f32));
            i += 1;
        }
    }
    debug_assert_eq!(i, BASE_F);
    // A golden card reads its normal card's row of the card I table.
    let base = c.normal.map_or(&c.id, |n| &d.get(n).id);
    match ext().cards.get(base) {
        Some(set) => set.iter().for_each(|k| row[BASE_F + k] = 1.0),
        None => row[ATTR_F - 1] = 1.0,
    }
}

/// The attribute rows of a card table: `(len + 1) x ATTR_F`, row 0 zeros.
pub fn attr_rows(d: &CardDb) -> Vec<f32> {
    let mut out = vec![0.0; (d.len() + 1) * ATTR_F];
    for c in d.iter() {
        let at = (c.cid.idx() + 1) * ATTR_F;
        fill(d, c, &mut out[at..at + ATTR_F]);
    }
    out
}

/// The attribute rows of this build's card table (built once).
pub fn table() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| attr_rows(db()))
}

/// The optional observation block: for each observation card index (`cards`, 0 = empty),
/// its attribute row. `out` must hold `cards.len() * ATTR_F` floats.
pub fn features_attr(cards: &[i32], out: &mut [f32]) -> Result<(), String> {
    if out.len() != cards.len() * ATTR_F {
        return Err(format!(
            "features_attr: {} floats for {} card slots, expected {}",
            out.len(),
            cards.len(),
            cards.len() * ATTR_F
        ));
    }
    if !cards.len().is_multiple_of(OBS_CARDS) {
        return Err(format!(
            "features_attr: {} card slots, not a multiple of OBS_CARDS {OBS_CARDS}",
            cards.len()
        ));
    }
    let t = table();
    let rows = t.len() / ATTR_F;
    for (ci, dst) in cards.iter().zip(out.chunks_mut(ATTR_F)) {
        let r = usize::try_from(*ci)
            .ok()
            .filter(|r| *r < rows)
            .ok_or_else(|| format!("features_attr: card index {ci} out of range"))?;
        dst.copy_from_slice(&t[r * ATTR_F..(r + 1) * ATTR_F]);
    }
    Ok(())
}

/// Sizes of the attribute outputs (for `layout()`-style reporting).
pub fn layout() -> Vec<(&'static str, usize)> {
    vec![("ATTR_F", ATTR_F), ("FEATURES_ATTR", FEATURES_ATTR)]
}
