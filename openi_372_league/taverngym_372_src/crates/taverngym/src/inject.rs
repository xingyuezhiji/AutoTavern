//! Whole-state injection: write a complete position into a `Game` from JSON.
//!
//! `DebugCmd` edits a game the way a player could (add a minion, give a trinket...), and runs
//! the effects that go with it. A position read from a real game needs the opposite: every
//! field set exactly as observed, with no effect run. Since all game state is plain serde
//! data, injection is a JSON merge onto the game's own serialized form:
//!
//! - objects merge field by field; arrays and scalars are replaced; an object of index keys
//!   (`{"1": {...}}`) merges into those elements of an array (`players`, a board...);
//! - `"@ID"` is the card with that id (`CardId` is a number in the serialized state);
//! - `{"$minion": "ID", ...}` is a fresh instance of the card (new entity id, printed stats and
//!   innate keywords, no player bonus), with any `Minion` field overridden. `"atk"` / `"hp"`
//!   set the current stats (and `max_hp`, `peak_*`), `"$kw": [names]` sets the keywords
//!   (`Kw::NAMES`; a Divine Shield gets its hit), `"$golden": true` takes the golden card;
//! - `{"$spell": "ID", "data": n}` is a spell item; `{"$hand": item, ...}` and
//!   `{"$shop": item, ...}` wrap an item (a `$minion` or `$spell`) into a hand card / Tavern
//!   slot with a new id, `HandCard` / `ShopSlot` fields overridable.
//!
//! Nothing here runs a rule: the result is checked with `Game::check_loaded`, and the caller
//! decides what to do with `invariants::check`. Field names and meanings are the ones of
//! `state.rs` / `engine.rs` (`PlayerStats` for "this game" bonuses, `Player::deity`,
//! `HeroPowerState` for Hero Power state, `Player::owed` for Tavish's loaded shots...).

use serde_json::{Map, Value};

use crate::cards::{CardKind, db};
use crate::config::RulesConfig;
use crate::engine::Game;
use crate::script::script;
use crate::state::{HandCard, Item, Minion, ShopSlot};
use crate::types::Kw;

/// A new game from a spec: `{"seed": u64, "config": {RulesConfig fields}, "state": patch,
/// "adopt_bonuses": bool}`. `config` merges onto `RulesConfig::default()` before the game is
/// created (lobby types, damage cap...); `state` is applied with `inject`; `adopt_bonuses`
/// (default true) records every player's "this game" bonuses as already included in the
/// injected stats (`Game::adopt_bonuses`), as they are in what a game client shows.
pub fn game_from_json(spec: &Value) -> Result<Game, String> {
    let obj = spec.as_object().ok_or("the spec must be an object")?;
    for k in obj.keys() {
        if !matches!(k.as_str(), "seed" | "config" | "state" | "adopt_bonuses") {
            return Err(format!("unknown spec key {k}"));
        }
    }
    let seed = match obj.get("seed") {
        None => 0,
        Some(v) => v.as_u64().ok_or("seed must be an unsigned integer")?,
    };
    let mut cfg = serde_json::to_value(RulesConfig::default()).map_err(|e| e.to_string())?;
    if let Some(c) = obj.get("config") {
        merge(&mut cfg, c, "config")?;
    }
    let cfg: RulesConfig = serde_json::from_value(cfg).map_err(|e| format!("config: {e}"))?;
    cfg.validate()?;
    let mut g = Game::new(seed, cfg);
    if let Some(s) = obj.get("state") {
        inject(&mut g, s)?;
    }
    if obj
        .get("adopt_bonuses")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        for p in 0..g.players.len() {
            g.adopt_bonuses(p);
        }
    }
    Ok(g)
}

/// Merge `patch` (see the module doc) into `g`. On error `g` is unchanged.
pub fn inject(g: &mut Game, patch: &Value) -> Result<(), String> {
    let mut work = g.clone();
    let patch = expand(&mut work, patch, "state")?;
    let mut v = serde_json::to_value(&work).map_err(|e| e.to_string())?;
    merge(&mut v, &patch, "state")?;
    let out: Game = serde_json::from_value(v).map_err(|e| format!("state: {e}"))?;
    out.check_loaded()?;
    *g = out;
    Ok(())
}

fn card(id: &str, at: &str) -> Result<u16, String> {
    db().find(id)
        .map(|c| c.0)
        .ok_or_else(|| format!("{at}: unknown card id {id}"))
}

fn id_of<'a>(v: &'a Value, at: &str) -> Result<&'a str, String> {
    let s = v
        .as_str()
        .ok_or_else(|| format!("{at}: a card id string"))?;
    Ok(s.strip_prefix('@').unwrap_or(s))
}

/// Resolve the shorthands of a patch (bottom-up), allocating entity ids in `g`.
fn expand(g: &mut Game, v: &Value, at: &str) -> Result<Value, String> {
    match v {
        Value::String(s) => match s.strip_prefix('@') {
            Some(id) => Ok(Value::from(card(id, at)?)),
            None => Ok(v.clone()),
        },
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, x)| expand(g, x, &format!("{at}[{i}]")))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Value::Object(o) => {
            if o.contains_key("$minion") {
                minion(g, o, at)
            } else if o.contains_key("$spell") {
                let c = card(id_of(&o["$spell"], at)?, at)?;
                if !db().get(crate::cards::CardId(c)).kind.is_spell() {
                    return Err(format!(
                        "{at}: {} is not a spell",
                        db().get(crate::cards::CardId(c)).id
                    ));
                }
                let data = o.get("data").and_then(Value::as_i64).unwrap_or(0);
                for k in o.keys() {
                    if !matches!(k.as_str(), "$spell" | "data") {
                        return Err(format!("{at}: unknown spell key {k}"));
                    }
                }
                Ok(serde_json::json!({"Spell": {"card": c, "data": data}}))
            } else if let Some(item) = o.get("$hand") {
                let item = as_item(expand(g, item, &format!("{at}.$hand"))?);
                let hid = g.alloc_eid();
                let mut base = to_value(&HandCard {
                    hid,
                    item: Item::spell(crate::cards::CardId(0)),
                    locked: 0,
                    link: 0,
                    group: 0,
                    group_left: 0,
                    temporary: false,
                    src: 0,
                    combined: false,
                    held: false,
                    held_gold: 0,
                    held_by: None,
                    shifting: None,
                })?;
                base["item"] = item;
                overrides(g, &mut base, o, "$hand", at)?;
                Ok(base)
            } else if let Some(item) = o.get("$shop") {
                let item = as_item(expand(g, item, &format!("{at}.$shop"))?);
                let sid = g.alloc_eid();
                let mut base = to_value(&ShopSlot::new(sid, Item::spell(crate::cards::CardId(0))))?;
                base["item"] = item;
                overrides(g, &mut base, o, "$shop", at)?;
                Ok(base)
            } else {
                let mut out = Map::new();
                for (k, x) in o {
                    out.insert(k.clone(), expand(g, x, &format!("{at}.{k}"))?);
                }
                Ok(Value::Object(out))
            }
        }
        _ => Ok(v.clone()),
    }
}

fn to_value<T: serde::Serialize>(x: &T) -> Result<Value, String> {
    serde_json::to_value(x).map_err(|e| e.to_string())
}

/// A minion value (from `$minion`) as an `Item`; a spell item is already one.
fn as_item(v: Value) -> Value {
    if v.get("Spell").is_some() {
        v
    } else {
        serde_json::json!({ "Minion": v })
    }
}

/// Merge the non-shorthand keys of `o` onto `base`.
fn overrides(
    g: &mut Game,
    base: &mut Value,
    o: &Map<String, Value>,
    skip: &str,
    at: &str,
) -> Result<(), String> {
    let mut rest = Map::new();
    for (k, x) in o {
        if k != skip {
            rest.insert(k.clone(), expand(g, x, &format!("{at}.{k}"))?);
        }
    }
    merge(base, &Value::Object(rest), at)
}

fn minion(g: &mut Game, o: &Map<String, Value>, at: &str) -> Result<Value, String> {
    let d = db();
    let mut c = crate::cards::CardId(card(id_of(&o["$minion"], at)?, at)?);
    if d.get(c).kind != CardKind::Minion {
        return Err(format!("{at}: {} is not a minion", d.get(c).id));
    }
    if o.get("$golden").and_then(Value::as_bool) == Some(true) {
        c = d.golden_of(c);
    }
    let mut m = Minion::new(g.alloc_eid(), c);
    if let Some(s) = script(c) {
        m.give(s.innate);
        m.bonus_kw = Kw::NONE;
        if let Some(f) = s.on_create {
            f(&mut m);
        }
    }
    if let Some(kws) = o.get("$kw") {
        let mut kw = Kw::NONE;
        for k in kws.as_array().ok_or_else(|| format!("{at}.$kw: a list"))? {
            let name = k.as_str().ok_or_else(|| format!("{at}.$kw: names"))?;
            if !Kw::NAMES.contains(&name) {
                return Err(format!("{at}.$kw: unknown keyword {name}"));
            }
            kw.set(Kw::from_name(name));
        }
        m.kw = kw;
        m.bonus_kw = Kw(kw.0 & !d.get(c).kw.0);
        m.temp_kw = Kw::NONE;
        m.shield_hits = if kw.has(Kw::DIVINE_SHIELD) {
            m.shield_max.max(1)
        } else {
            0
        };
    }
    if let Some(a) = o.get("atk").and_then(Value::as_i64) {
        m.atk = a as i32;
        m.peak_atk = m.atk;
    }
    if let Some(h) = o.get("hp").and_then(Value::as_i64) {
        m.hp = h as i32;
        m.max_hp = m.hp;
        m.peak_hp = m.hp;
    }
    let mut v = to_value(&m)?;
    let mut rest = Map::new();
    for (k, x) in o {
        if !matches!(k.as_str(), "$minion" | "$golden" | "$kw" | "atk" | "hp") {
            if k.starts_with('$') {
                return Err(format!("{at}: unknown minion key {k}"));
            }
            rest.insert(k.clone(), expand(g, x, &format!("{at}.{k}"))?);
        }
    }
    merge(&mut v, &Value::Object(rest), at)?;
    // Attachments given without their state start with none (`attachment_data` 0).
    let n = v["attached"].as_array().map_or(0, Vec::len);
    if let Some(data) = v["attachment_data"].as_array_mut()
        && data.len() < n
    {
        data.resize(n, Value::from(0));
    }
    Ok(v)
}

/// Deep merge (see the module doc).
fn merge(dst: &mut Value, patch: &Value, at: &str) -> Result<(), String> {
    match (dst, patch) {
        (Value::Object(d), Value::Object(p)) => {
            for (k, x) in p {
                let here = format!("{at}.{k}");
                match d.get_mut(k) {
                    Some(slot) => merge(slot, x, &here)?,
                    None => {
                        d.insert(k.clone(), x.clone());
                    }
                }
            }
            Ok(())
        }
        (Value::Array(d), Value::Object(p))
            if !p.is_empty() && p.keys().all(|k| k.parse::<usize>().is_ok()) =>
        {
            for (k, x) in p {
                let i: usize = k.parse().unwrap();
                let len = d.len();
                let slot = d
                    .get_mut(i)
                    .ok_or_else(|| format!("{at}: index {i} out of range ({len})"))?;
                merge(slot, x, &format!("{at}[{i}]"))?;
            }
            Ok(())
        }
        (d, p) => {
            *d = p.clone();
            Ok(())
        }
    }
}
