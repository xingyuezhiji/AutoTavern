//! The card table is an append-only registry: a newer table keeps every old id at its
//! index, and states saved with the older table still load (`compat::adopt_card_table`).

use serde_json::Value;
use taverngym::cards::{CardDb, CardId, FROZEN_FINGERPRINT, FROZEN_LEN, db};
use taverngym::compat::{adopt_card_table, adopt_card_table_with};
use taverngym::{Game, RulesConfig};

const CARDS_JSON: &str = include_str!("../data/cards.json");

/// `cards.json` edited by `f` (on the parsed card list).
fn table_with(f: impl FnOnce(&mut Vec<Value>)) -> CardDb {
    let mut v: Value = serde_json::from_str(CARDS_JSON).unwrap();
    f(v["cards"].as_array_mut().unwrap());
    CardDb::from_json(&serde_json::to_string(&v).unwrap())
}

/// The current table plus one new card at the end (a copy of the first minion under a new id),
/// as `tools/gen_carddb.py` writes it for a patch that adds a card.
fn appended() -> CardDb {
    table_with(|cards| {
        let mut c = cards
            .iter()
            .find(|c| c["kind"] == "minion")
            .unwrap()
            .clone();
        c["id"] = Value::from("ZZ_REGISTRY_TEST_001");
        c["golden"] = Value::from("");
        c["normal"] = Value::from("");
        cards.push(c);
    })
}

fn saved_game() -> Game {
    let g = Game::new(7101, RulesConfig::default());
    serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap()
}

#[test]
fn the_frozen_prefix_is_pinned() {
    let d = db();
    assert!(d.len() >= FROZEN_LEN);
    assert_eq!(d.prefix_fingerprint(FROZEN_LEN), Some(FROZEN_FINGERPRINT));
    assert_eq!(d.prefix_fingerprint(d.len()), Some(d.fingerprint));
    assert_eq!(d.prefix_len_of(d.fingerprint), Some(d.len()));
}

#[test]
fn an_appended_card_keeps_every_old_id() {
    let old = db();
    let new = appended();
    assert_eq!(new.len(), old.len() + 1);
    for c in old.iter() {
        assert_eq!(new.find(&c.id), Some(c.cid), "{} moved", c.id);
        assert_eq!(new.get(c.cid).id, c.id);
    }
    assert_eq!(
        new.find("ZZ_REGISTRY_TEST_001"),
        Some(CardId(old.len() as u16))
    );
    assert_eq!(new.prefix_fingerprint(old.len()), Some(old.fingerprint));
    assert_eq!(new.prefix_len_of(old.fingerprint), Some(old.len()));
    assert_ne!(new.fingerprint, old.fingerprint);
}

#[test]
fn a_state_saved_with_the_older_table_loads_with_the_same_cards() {
    let new = appended();
    let before = saved_game();
    let mut g = before.clone();
    adopt_card_table_with(&mut g, &new).unwrap();
    assert_eq!(g.card_table, new.fingerprint);
    assert_eq!(g.pool.counts.len(), new.len());
    assert_eq!(
        &g.pool.counts[..before.pool.counts.len()],
        &before.pool.counts[..]
    );
    assert_eq!(*g.pool.counts.last().unwrap(), 0);
    // Every card id in the state names the same card in the new table.
    let names = |d: &CardDb, g: &Game| -> Vec<String> {
        g.universe
            .iter()
            .chain(g.trinket_universe.iter())
            .chain(g.deity.iter())
            .map(|c| d.get(*c).id.clone())
            .collect()
    };
    assert_eq!(names(&new, &g), names(db(), &before));
    // Adopting twice changes nothing.
    let once = serde_json::to_string(&g).unwrap();
    adopt_card_table_with(&mut g, &new).unwrap();
    assert_eq!(serde_json::to_string(&g).unwrap(), once);
}

#[test]
fn a_reordered_or_shorter_table_is_refused() {
    let mut swapped = table_with(|cards| cards.swap(10, 11));
    let mut g = saved_game();
    assert!(adopt_card_table_with(&mut g, &swapped).is_err());
    swapped = table_with(|cards| {
        cards.pop();
    });
    let mut g = saved_game();
    assert!(adopt_card_table_with(&mut g, &swapped).is_err());
    // A prefix fingerprint with a pool table of another length is refused too.
    let new = appended();
    let mut g = saved_game();
    g.pool.counts.pop();
    assert!(adopt_card_table_with(&mut g, &new).is_err());
}

#[test]
fn this_tables_and_pre_table_states_are_left_alone() {
    let mut g = saved_game();
    let s = serde_json::to_string(&g).unwrap();
    adopt_card_table(&mut g).unwrap();
    assert_eq!(serde_json::to_string(&g).unwrap(), s);
    assert!(g.check_loaded().is_ok());
    let mut old = saved_game();
    old.card_table = 0;
    adopt_card_table_with(&mut old, &appended()).unwrap();
    assert_eq!(old.card_table, 0);
}
