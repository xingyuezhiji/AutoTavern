//! Card Z2 bridge: card P combat requests (requests.jsonl) -> TavernGym combats.
//!
//! Wrapper around taverngym (path dependency). Card BB: the position is written with
//! `taverngym::inject` (Hero, Hero Powers and Trinkets still through `DebugCmd` for their
//! "when gained" effects); the trial loop mirrors
//! `DebugCmd::CombatPreview` (fresh clone per trial, own seed per trial) but keeps the
//! raw `CombatOutcome::damage` so the capped signed damage can be histogrammed.
//!
//! usage: tg-bridge <requests.jsonl> <out_dir> [n=2000] [threads=8] [limit=0] [only_id]

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use serde_json::{Value, json};
use taverngym::cards::{CardKind, db};
use taverngym::debug::{DebugCmd, run_debug};
use taverngym::inject::{game_from_json, inject};
use taverngym::invariants;
use taverngym::rng::Rng;
use taverngym::script::implemented;
use taverngym::types::Kw;
use taverngym::{Game, RulesConfig};

const ME: usize = 0;
const OPP: usize = 1;

fn crc32(s: &str) -> u32 {
    let mut c: u32 = 0xFFFF_FFFF;
    for &b in s.as_bytes() {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn tribe_name(zh: &str) -> Option<&'static str> {
    Some(match zh {
        "野兽" => "BEAST",
        "恶魔" => "DEMON",
        "龙" => "DRAGON",
        "元素" => "ELEMENTAL",
        "机械" => "MECHANICAL",
        "鱼人" => "MURLOC",
        "海盗" => "PIRATE",
        "野猪人" => "QUILBOAR",
        "亡灵" => "UNDEAD",
        "畸变怪" => "ABERRATION",
        "纳迦" => "NAGA",
        _ => return None,
    })
}

/// Keywords the log string may carry; with the injection interface every `Kw` name is kept
/// (Z2 dropped MAGNETIC and the rest).
fn kw_ok(k: &str) -> bool {
    Kw::NAMES.contains(&k)
}

struct Gap {
    id: String,
    reason: &'static str,
}

#[derive(Default)]
struct Setup {
    missing: Vec<String>,
    gaps: Vec<Gap>,
    invariants: Vec<String>,
}

fn strip_skin(id: &str) -> &str {
    match id.find("_SKIN_") {
        Some(i) => &id[..i],
        None => id,
    }
}

/// Resolve a log card id; record a gap (the combat is then skipped) when it is not usable.
fn resolve(st: &mut Setup, id: &str, want: &[CardKind]) -> Option<String> {
    let base = strip_skin(id);
    let d = db();
    let Some(c) = d.find(base) else {
        st.gaps.push(Gap {
            id: id.to_string(),
            reason: "not_in_36.6.3",
        });
        return None;
    };
    let def = d.get(c);
    if !want.is_empty() && !want.contains(&def.kind) {
        st.gaps.push(Gap {
            id: id.to_string(),
            reason: "wrong_kind",
        });
        return None;
    }
    if !implemented(c) {
        st.gaps.push(Gap {
            id: id.to_string(),
            reason: "present_not_implemented",
        });
        return None;
    }
    if def.kind == CardKind::Hero {
        // Hero Power must be scripted too, else the hero is not one of the 116.
        if let Some(hp) = def.hero_power
            && !implemented(hp)
        {
            st.gaps.push(Gap {
                id: id.to_string(),
                reason: "hero_power_not_implemented",
            });
            return None;
        }
    }
    Some(base.to_string())
}

fn dbg(g: &mut Game, st: &mut Setup, what: &str, cmd: DebugCmd) -> bool {
    match run_debug(g, cmd) {
        Ok(_) => true,
        Err(e) => {
            st.missing.push(format!("debug_err:{what}:{e}"));
            false
        }
    }
}

/// "BG25_010_G 75/2 REBORN+TAUNT" -> (id, atk, hp, kws)
fn parse_board_entry(s: &str) -> Option<(String, i32, i32, Vec<String>)> {
    let mut it = s.split_whitespace();
    let id = it.next()?.to_string();
    let ah = it.next()?;
    let (a, h) = ah.split_once('/')?;
    let kws = it
        .next()
        .map(|k| k.split('+').map(|x| x.to_string()).collect())
        .unwrap_or_default();
    Some((id, a.parse().ok()?, h.parse().ok()?, kws))
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Card P buff name -> the `PlayerStats` fields holding it (Attack, Health). Card P's values
/// are what the client shows: the extra over the base effect (a Blood Gem's +1/+1 is not in
/// `gem`), like TavernGym's fields.
const BUFFS: [(&str, &str, &str); 5] = [
    ("spell", "spell_atk", "spell_hp"),
    ("gem", "gem_atk", "gem_hp"),
    ("undead", "undead_atk", "undead_hp"),
    ("volumizer", "volumizer_atk", "volumizer_hp"),
    ("shop", "tavern_atk", "tavern_hp"),
];

fn buff_stats(st: &mut Setup, tag: &str, season_buffs: &Value, inv_buffs: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for (k, fa, fh) in BUFFS {
        let b = &season_buffs[k];
        out.insert(fa.into(), json!(b["attack"].as_i64().unwrap_or(0)));
        out.insert(fh.into(), json!(b["health"].as_i64().unwrap_or(0)));
    }
    if let Some(o) = inv_buffs.as_object() {
        for (k, b) in o {
            let nz = match b {
                Value::Null => false,
                Value::Object(m) => m.values().any(|x| x.as_f64().is_some_and(|f| f != 0.0)),
                Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
                _ => true,
            };
            if nz && !BUFFS.iter().any(|x| x.0 == k) {
                st.missing.push(format!("{tag}:buff_not_expressible:{k}"));
            }
        }
    }
    Value::Object(out)
}

/// Hero Power state written after the power is set: `HeroPowerState` fields.
type PowerState = Value;

/// Log Hero Power ids that TavernGym scripts under another id: (TavernGym id, its state).
/// Bru'kan's chosen Element is the power's counter (`content/mod.rs` "Bru'kan"); Galewing's
/// flightpath is memory = [path], counter = turns (`content/mod.rs` "Galewing", the turns left
/// are not in the log: the path's full length); Rat King's type and Lucky Roll's roll live
/// elsewhere (recruit only).
fn power_variant(id: &str) -> Option<(String, PowerState)> {
    if let Some(k) = id.strip_prefix("BG22_HERO_001p_t") {
        let k: i32 = k.parse().ok()?;
        return (1..=4)
            .contains(&k)
            .then(|| ("BG22_HERO_001p".to_string(), json!({ "counter": k })));
    }
    if let Some(k) = id.strip_prefix("BG20_HERO_283p_t") {
        let k: i32 = k.parse().ok()?;
        return (1..=3).contains(&k).then(|| {
            (
                "BG20_HERO_283p".to_string(),
                json!({"counter": k, "memory": [format!("@{id}")]}),
            )
        });
    }
    if let Some(x) = id.strip_prefix("TB_BaconShop_HP_041")
        && x.len() == 1
    {
        return Some(("TB_BaconShop_HP_041".into(), json!({})));
    }
    if id == "BG28_HERO_400p2" {
        return Some(("BG28_HERO_400p".into(), json!({})));
    }
    None
}

/// A logged Hero Power -> (TavernGym id, its state), recording what is not usable.
fn power(st: &mut Setup, tag: &str, hp: &str) -> Option<(String, PowerState)> {
    let d = db();
    match d.find(hp) {
        Some(c) if implemented(c) => Some((hp.to_string(), json!({}))),
        found => match power_variant(hp) {
            Some((v, k)) if d.find(&v).is_some_and(implemented) => Some((v, k)),
            _ => {
                st.missing.push(format!(
                    "{tag}_power_{}:{hp}",
                    if found.is_some() {
                        "not_implemented"
                    } else {
                        "not_in_db"
                    }
                ));
                found.map(|_| (hp.to_string(), json!({})))
            }
        },
    }
}

fn board_spec(st: &mut Setup, tag: &str, entries: &[String], raw: &Value) -> Vec<Value> {
    let gifts: Vec<Option<String>> = raw
        .as_array()
        .map(|a| {
            a.iter()
                .map(|m| m.get("gift").and_then(|x| x.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if gifts.len() != entries.len() {
        st.missing.push(format!("{tag}:gift_alignment"));
    }
    let mut out = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let Some((id, atk, hp, kws)) = parse_board_entry(e) else {
            st.missing.push(format!("{tag}:unparsed_board_entry:{e}"));
            continue;
        };
        let Some(cid) = resolve(st, &id, &[CardKind::Minion]) else {
            continue;
        };
        for k in &kws {
            if !kw_ok(k) {
                st.missing.push(format!("{tag}:kw_dropped:{k}"));
            }
        }
        let kw: Vec<&String> = kws.iter().filter(|k| kw_ok(k)).collect();
        let mut m = json!({"$minion": cid, "atk": atk, "hp": hp, "$kw": kw});
        if gifts.len() == entries.len()
            && let Some(gift) = &gifts[i]
        {
            if db().find(gift).is_some() {
                m["attached"] = json!([format!("@{gift}")]);
            } else {
                st.missing.push(format!("{tag}:gift_not_in_db:{gift}"));
            }
        }
        out.push(m);
    }
    out
}

/// Hand from the engine-side state (ids "s14_X"); stats of minions as stored there.
fn hand_spec(st: &mut Setup, tag: &str, hand: &Value) -> Vec<Value> {
    let d = db();
    let mut out = Vec::new();
    for h in hand.as_array().into_iter().flatten() {
        let Some(raw) = h.get("id").and_then(|x| x.as_str()) else {
            continue;
        };
        let id = raw.strip_prefix("s14_").unwrap_or(raw);
        let base = strip_skin(id);
        let Some(c) = d.find(base) else {
            st.missing.push(format!("{tag}:hand_not_in_db:{id}"));
            continue;
        };
        let def = d.get(c);
        if def.kind == CardKind::Minion {
            let mut m = json!({"$minion": base});
            if let Some(a) = h.get("attack").and_then(|x| x.as_i64()) {
                m["atk"] = json!(a);
            }
            if let Some(x) = h.get("health").and_then(|x| x.as_i64()) {
                m["hp"] = json!(x);
            }
            out.push(json!({ "$hand": m }));
        } else if def.kind.is_spell() {
            out.push(json!({"$hand": {"$spell": base}}));
        } else {
            st.missing.push(format!("{tag}:hand_kind:{id}"));
        }
    }
    out
}

/// Tavish's shot loaded this turn (Lock and Load): owed until summoned at Start of Combat.
fn owed_spec(st: &mut Setup, tag: &str, season: &Value, used: Option<bool>) -> Vec<Value> {
    let m = &season["tavishMinion"];
    if m.is_null() || used == Some(false) {
        return vec![];
    }
    let raw = m["id"].as_str().unwrap_or("");
    let id = strip_skin(raw.strip_prefix("s14_").unwrap_or(raw));
    let Some(c) = db().find(id) else {
        st.missing.push(format!("{tag}:tavish_not_in_db:{id}"));
        return vec![];
    };
    if db().get(c).kind != CardKind::Minion {
        st.missing.push(format!("{tag}:tavish_kind:{id}"));
        return vec![];
    }
    let kw: Vec<String> = str_list(&m["keywords"])
        .into_iter()
        .filter(|k| kw_ok(k))
        .collect();
    vec![json!([
        "@BG22_HERO_000p_Alt",
        {"$minion": id, "atk": m["attack"].as_i64().unwrap_or(0), "hp": m["health"].as_i64().unwrap_or(1), "$kw": kw},
        true
    ])]
}

struct Built {
    g: Game,
    ghost: bool,
    alive: usize,
    turn: u32,
    st: Setup,
}

/// Card P request -> TavernGym game. Hero, Hero Powers and Trinkets go through `DebugCmd`
/// on an empty warband and hand (their "when gained" effects set player state; nothing they
/// add to the board or hand survives), then everything observed is written with
/// `inject::inject` exactly as logged: stats, keywords (MAGNETIC too), Dark Gifts as
/// attachments, "this game" buffs, Bru'kan's Element, Tavish's shot, the Deity, Secrets, hand.
fn build(req: &Value, seed: u64) -> Built {
    let mut st = Setup::default();
    let s = &req["state"];
    let o = &req["other"];
    let inv = &req["involved"];
    let tribes: Vec<String> = str_list(&s["season"]["tribes"]);
    let mut lobby = Vec::new();
    for t in &tribes {
        match tribe_name(t) {
            Some(n) => lobby.push(n.to_string()),
            None => st.missing.push(format!("tribe_unmapped:{t}")),
        }
    }
    let mut config = json!({"record_log": false});
    if lobby.is_empty() {
        st.missing.push("lobby_types_unknown".into());
    } else {
        config["lobby_races"] = json!(lobby.len());
        config["lobby_types"] = json!(lobby);
    }
    let mut g = match game_from_json(&json!({"seed": seed, "config": config})) {
        Ok(g) => g,
        Err(e) => {
            st.missing.push(format!("config_err:{e}"));
            Game::new(
                seed,
                RulesConfig {
                    record_log: false,
                    ..RulesConfig::default()
                },
            )
        }
    };
    let turn = req["round"].as_u64().unwrap_or(1) as u32;

    // Phase 1: what has "when gained" effects.
    let mut counters: [Vec<PowerState>; 2] = [vec![], vec![]];
    for (p, key) in [(ME, "my_hero"), (OPP, "opp_hero")] {
        let h = inv[key].as_str().unwrap_or("");
        if h.is_empty() {
            st.missing.push(format!("{key}:none"));
            continue;
        }
        if let Some(hid) = resolve(&mut st, h, &[CardKind::Hero]) {
            dbg(&mut g, &mut st, "hero", DebugCmd::SetHero { p, hero: hid });
        }
    }
    let my_powers = str_list(&inv["my_powers"]);
    let opp_power: Vec<String> = inv["opp_hero_power"]["cardId"]
        .as_str()
        .map(|x| vec![x.to_string()])
        .unwrap_or_default();
    for (p, tag, list) in [(ME, "my", &my_powers), (OPP, "opp", &opp_power)] {
        for (slot, hp) in list.iter().enumerate() {
            if let Some((id, k)) = power(&mut st, tag, hp) {
                dbg(
                    &mut g,
                    &mut st,
                    "power",
                    DebugCmd::SetHeroPower { p, slot, card: id },
                );
                counters[p].push(k);
            }
        }
    }
    if !inv["opp_hero_power"]["uses"].is_null() {
        st.missing.push("opp_power_uses".into());
    }
    for (p, key) in [(ME, "my_trinkets"), (OPP, "opp_trinkets")] {
        for t in str_list(&inv[key]) {
            if t.starts_with("BG30_Trinket_") {
                continue;
            }
            if let Some(tid) = resolve(
                &mut st,
                &t,
                &[CardKind::TrinketLesser, CardKind::TrinketGreater],
            ) {
                dbg(
                    &mut g,
                    &mut st,
                    "trinket",
                    DebugCmd::GiveTrinket { p, card: tid },
                );
            }
        }
    }

    // Phase 2: the observed position, written as is.
    let opp_seat = req["opponent"]["player_id"].as_u64();
    let opp_armor = s["opponents"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|x| {
                x["seatIndex"].as_u64().is_some()
                    && opp_seat.is_some()
                    && x["seatIndex"].as_u64().map(|v| v + 1) == opp_seat
            })
        })
        .and_then(|x| x["armor"].as_i64());
    let aberration = tribes.iter().any(|t| t == "畸变怪");
    let mut players = serde_json::Map::new();
    for (p, side, tag, board_key, buffs_key, used) in [
        (
            ME,
            s,
            "my",
            "my_board",
            "my_buffs",
            s["powerUsed"].as_bool(),
        ),
        (
            OPP,
            o,
            "opp",
            "opp_board",
            "opp_buffs",
            inv["opp_hero_power"]["used"].as_bool(),
        ),
    ] {
        let mut pl = json!({
            "board": board_spec(&mut st, tag, &str_list(&inv[board_key]), &side["board"]),
            "hand": hand_spec(&mut st, tag, &side["hand"]),
            "stats": buff_stats(&mut st, tag, &side["season"]["buffs"], &inv[buffs_key]),
        });
        if let Some(h) = side["health"].as_i64() {
            pl["health"] = json!(h);
        }
        if let Some(t) = side["tier"].as_u64() {
            pl["tier"] = json!(t);
        }
        if p == OPP
            && let Some(a) = opp_armor
        {
            pl["armor"] = json!(a);
        }
        let mut pw = serde_json::Map::new();
        for (i, k) in counters[p].iter().enumerate() {
            if k.as_object().is_some_and(|o| !o.is_empty()) {
                pw.insert(i.to_string(), k.clone());
            }
        }
        if !pw.is_empty() {
            pl["powers"] = Value::Object(pw);
        }
        let has_tavish = g.players[p]
            .powers
            .iter()
            .any(|h| db().get(h.card).id == "BG22_HERO_000p_Alt");
        if has_tavish {
            pl["owed"] = json!(owed_spec(&mut st, tag, &side["season"], used));
        }
        let d = &side["season"]["deity"];
        if aberration {
            match d["id"].as_str() {
                Some(id) if db().find(id).is_some() => {
                    pl["deity"] = json!({
                        "card": format!("@{id}"),
                        "atk": d["attack"].as_i64().unwrap_or(0),
                        "hp": d["health"].as_i64().unwrap_or(0),
                        "golden": d["golden"].as_bool().unwrap_or(false),
                        "reborn": false,
                    });
                }
                _ => st.missing.push(format!("{tag}:deity_unknown")),
            }
        }
        players.insert(p.to_string(), pl);
    }
    let mut my_secrets: Vec<Value> = vec![];
    for sc in str_list(&s["season"]["secrets"]) {
        my_secrets.push(json!(format!("@{sc}")));
    }
    let opp_secrets: Vec<Value> = str_list(&inv["opp_secrets"]["cardIds"])
        .into_iter()
        .map(|x| json!(format!("@{x}")))
        .collect();
    players.get_mut("0").unwrap()["secrets"] = json!(my_secrets);
    players.get_mut("1").unwrap()["secrets"] = json!(opp_secrets);
    let n_secret = inv["opp_secrets"]["count"].as_u64().unwrap_or(0) as usize;
    if n_secret > str_list(&inv["opp_secrets"]["cardIds"]).len() {
        st.missing.push("opp_secret_hidden".into());
    }
    let n_hand = inv["opp_hand"]["count"].as_u64().unwrap_or(0) as usize;
    if n_hand > str_list(&inv["opp_hand"]["cardIds"]).len() {
        st.missing.push("opp_hand_hidden".into());
    }
    let mut patch = json!({"turn": turn.max(1), "players": players});
    if aberration && let Some(id) = s["season"]["deity"]["id"].as_str() {
        patch["deity"] = json!(format!("@{id}"));
    }
    match inject(&mut g, &patch) {
        Ok(()) => {
            for p in [ME, OPP] {
                g.adopt_bonuses(p);
            }
            // Reported apart, not as a conversion gap: e.g. an opponent logged at 0 Health
            // or less is still fought.
            st.invariants = invariants::check(&g);
        }
        Err(e) => st.missing.push(format!("inject_err:{e}")),
    }
    for (tag, key) in [("my", "my_board"), ("opp", "opp_board")] {
        let p = if tag == "my" { ME } else { OPP };
        if g.players[p].board.len() != str_list(&inv[key]).len() {
            st.missing.push(format!("{tag}:board_size_after_setup"));
        }
    }

    let alive = 1 + s["opponents"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|x| x["health"].as_i64().unwrap_or(1) > 0)
                .count()
        })
        .unwrap_or(7);
    let ghost = req["facts"]["ghost"].as_bool().unwrap_or(false);
    st.missing.sort();
    st.missing.dedup();
    Built {
        g,
        ghost,
        alive,
        turn,
        st,
    }
}

fn simulate(b: &Built, base: u32, n: u32) -> (u32, u32, u32, BTreeMap<i32, u32>, u32) {
    let (mut w, mut t, mut l, mut trunc) = (0u32, 0u32, 0u32, 0u32);
    let mut hist = BTreeMap::new();
    let cap = b.g.cfg.damage_cap(b.turn, b.alive);
    for k in 0..n {
        let mut c = b.g.clone();
        c.rng = Rng::new(base.wrapping_add(k) as u64);
        let (target, ghost) = if b.ghost {
            c.ghost_player = Some(OPP);
            (
                None,
                Some((c.players[OPP].board.clone(), c.players[OPP].tier)),
            )
        } else {
            (Some(OPP), None)
        };
        let out = c.simulate_combat(ME, target, ghost);
        trunc += out.truncated as u32;
        let dmg = match cap {
            Some(cp) => out.damage.min(cp),
            None => out.damage,
        };
        let signed = match out.winner {
            0 => {
                w += 1;
                dmg
            }
            1 => {
                l += 1;
                -dmg
            }
            _ => {
                t += 1;
                0
            }
        };
        *hist.entry(signed).or_insert(0) += 1;
    }
    (w, t, l, hist, trunc)
}

fn info() {
    let cfg = RulesConfig::default();
    println!("CONFIG {}", serde_json::to_string(&cfg).unwrap());
    let d = db();
    let mut k: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    for c in d.iter() {
        let key = format!("{:?}", c.kind);
        let e = k.entry(key).or_insert([0; 4]);
        e[0] += 1;
        if implemented(c.cid) {
            e[1] += 1;
        }
        let pooled = match c.kind {
            CardKind::Minion => c.pools.minion && c.normal.is_none(),
            CardKind::Hero => c.pools.hero,
            CardKind::TavernSpell => c.pools.spell,
            CardKind::TrinketLesser | CardKind::TrinketGreater => c.pools.trinket,
            _ => false,
        };
        if pooled {
            e[2] += 1;
            if implemented(c.cid) {
                e[3] += 1;
            }
        }
    }
    println!("FINGERPRINT {:016x} COUNT {}", d.fingerprint, d.len());
    for (kk, v) in k {
        println!(
            "KIND {kk} total {} implemented {} pooled {} pooled_impl {}",
            v[0], v[1], v[2], v[3]
        );
    }
}

fn dump(b: &Built) {
    for p in [ME, OPP] {
        let pl = &b.g.players[p];
        let hero = pl.hero.map(|h| db().get(h).id.clone()).unwrap_or_default();
        let powers: Vec<String> = pl
            .powers
            .iter()
            .map(|h| db().get(h.card).id.clone())
            .collect();
        let trinkets: Vec<String> = pl
            .trinkets
            .iter()
            .map(|c| db().get(*c).id.clone())
            .collect();
        let secrets: Vec<String> = pl.secrets.iter().map(|c| db().get(*c).id.clone()).collect();
        println!(
            "seat {p}: hero {hero} powers {powers:?} tier {} hp {} armor {} trinkets {trinkets:?} secrets {secrets:?} hand {}",
            pl.tier,
            pl.health,
            pl.armor,
            pl.hand.len()
        );
        for m in &pl.board {
            println!(
                "  {} {}/{} kw={:?} golden={} attached={:?}",
                db().get(m.card).id,
                m.atk,
                m.hp,
                taverngym::types::Kw::NAMES
                    .iter()
                    .filter(|n| m.kw.has(taverngym::types::Kw::from_name(n)))
                    .collect::<Vec<_>>(),
                m.golden,
                m.attached
                    .iter()
                    .map(|c| db().get(*c).id.clone())
                    .collect::<Vec<_>>()
            );
        }
    }
    println!(
        "turn {} alive {} ghost {} cap {:?} missing {:?} gaps {:?}",
        b.turn,
        b.alive,
        b.ghost,
        b.g.cfg.damage_cap(b.turn, b.alive),
        b.st.missing,
        b.st.gaps
            .iter()
            .map(|g| (g.id.clone(), g.reason))
            .collect::<Vec<_>>()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--info") {
        info();
        return;
    }
    let input = &args[1];
    let out_dir = &args[2];
    let n: u32 = args.get(3).and_then(|x| x.parse().ok()).unwrap_or(2000);
    let threads: usize = args
        .get(4)
        .and_then(|x| x.parse().ok())
        .unwrap_or(8)
        .clamp(1, 8);
    let limit: usize = args.get(5).and_then(|x| x.parse().ok()).unwrap_or(0);
    let only = args.get(6).cloned();
    fs::create_dir_all(out_dir).unwrap();
    let text = fs::read_to_string(input).unwrap();
    let mut reqs: Vec<Value> = text
        .lines()
        .map(|l| l.trim_start_matches('\u{feff}'))
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    if let Some(id) = &only {
        reqs.retain(|r| r["id"].as_str() == Some(id.as_str()));
    }
    if limit > 0 {
        reqs.truncate(limit);
    }
    let t0 = Instant::now();
    let next = AtomicUsize::new(0);
    let rows: Mutex<Vec<(String, Value, f64)>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= reqs.len() {
                    break;
                }
                let r = &reqs[i];
                let id = r["id"].as_str().unwrap_or("").to_string();
                let ts = Instant::now();
                let row = if !r["skip"].is_null() {
                    json!({"id": id, "skip": "cardP_skip", "cardP_skip": r["skip"]})
                } else {
                    let base = crc32(&id);
                    let b = build(r, base as u64);
                    if only.is_some() {
                        dump(&b);
                    }
                    if !b.st.gaps.is_empty() {
                        let gaps: Vec<Value> = b
                            .st
                            .gaps
                            .iter()
                            .map(|g| json!({"id": g.id, "reason": g.reason}))
                            .collect();
                        json!({"id": id, "skip": "card_unmapped", "gaps": gaps})
                    } else {
                        let (w, t, l, hist, trunc) = simulate(&b, base, n);
                        let h: BTreeMap<String, u32> =
                            hist.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                        json!({
                            "id": id, "skip": null, "n": n, "win": w, "tie": t, "loss": l,
                            "truncated": trunc, "damage_hist": h,
                            "cardP_complete": r["complete"], "bridge_missing": b.st.missing,
                            "bridge_invariants": b.st.invariants,
                            "bridge_complete": r["complete"].as_bool() == Some(true) && b.st.missing.is_empty(),
                            "alive": b.alive, "ghost": b.ghost,
                        })
                    }
                };
                rows.lock().unwrap().push((id, row, ts.elapsed().as_secs_f64()));
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut f = fs::File::create(format!("{out_dir}/results.jsonl")).unwrap();
    let mut times = Vec::new();
    for (_, row, dt) in &rows {
        writeln!(f, "{}", serde_json::to_string(row).unwrap()).unwrap();
        times.push(*dt);
    }
    let mut ts = times.clone();
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| {
        if ts.is_empty() {
            0.0
        } else {
            ts[((ts.len() - 1) as f64 * p) as usize]
        }
    };
    let timing = json!({
        "combats": rows.len(), "n": n, "threads": threads,
        "wall_s": t0.elapsed().as_secs_f64(), "p50_s": q(0.5), "p95_s": q(0.95), "max_s": q(1.0),
        "card_table_fingerprint": format!("{:016x}", db().fingerprint),
    });
    fs::write(
        format!("{out_dir}/timing.json"),
        serde_json::to_string_pretty(&timing).unwrap(),
    )
    .unwrap();
    println!("{}", timing);
}
