//! Patch 37.2 package "tw-minor": the 37 cards new to the Minor Timewarp (`PREVIEW_101`..
//! `PREVIEW_137`; Tier 3 = Minor, cost = Chronum). Texts: official 37.2 notes (zh-CN wins on
//! numbers). Golden texts are not published: "double the number" (`me.g()`); a Mission's
//! requirement stays, its reward doubles. Open rules are listed in the 37.2 progress notes
//! ("待定问题", tw-minor).

#[allow(unused_imports)]
use super::preview::*;
#[allow(unused_imports)]
use super::*;
use crate::cards::CardDef;
use crate::script::{Hook, minion_has};

const SATELLITE: &str = "BG31_171t"; // Magnetic Satellite
const APPRENTICE: &str = "BG33_890t"; // Magicfin Apprentice (casts its taught spell)
const PIGGY: &str = "PREVIEW_124";
/// Scrapsmith's Blood Gems: "gives a Quilboar Taunt, Divine Shield, or Reborn".
const SCRAP_GEMS: [&str; 3] = ["BG20_GEM_Taunt", "BG20_GEM_DivineShield", "BG20_GEM_Reborn"];

fn g_of(m: &Minion) -> i32 {
    if m.golden { 2 } else { 1 }
}

/// The Bonus Keywords of a keyword set.
fn bonus_of(kw: Kw) -> Vec<Kw> {
    BONUS_KWS.iter().copied().filter(|k| kw.has(*k)).collect()
}

/// "Gain its Bonus Keywords" (Avalanche Caller, Picky Eater, Tumor).
fn gain_keywords(c: &mut Ctx, eid: EntityId, kw: Kw) {
    for k in bonus_of(kw) {
        c.give_kw(eid, k);
    }
}

/// "Make 'X' your second Hero Power" (Casts When Bought), as the 34.2 Power of X spells.
fn power_of() -> Script {
    Script {
        spell: Some(|c, me, _| {
            let text = &db().get(me.card).text;
            let name = text.split('\'').nth(1).unwrap_or_default();
            if let Some(hp) = hero_power_named(name) {
                storm_replaced(c, me.side, 1);
                c.set_hero_power(me.side, 1, hp);
            }
        }),
        flags: flag::CAST_ON_BUY,
        ..E
    }
}

/// Pool minions (in the lobby, copies left) matching `f`.
fn pool_where(c: &Ctx, f: impl Fn(&CardDef) -> bool) -> Vec<CardId> {
    // Never the minion doing the discovering.
    let own = c.generating_minion();
    c.g.universe
        .iter()
        .copied()
        .filter(|x| Some(*x) != own && c.g.pool.get(*x) > 0 && f(db().get(*x)))
        .collect()
}

/// Discover (3 options) a minion of `cands` with a fitting Dark Gift (as Ominous Stone).
fn discover_gifted(c: &mut Ctx, side: Side, source: CardId, cands: Vec<CardId>) {
    let turn = c.g.turn;
    let cands: Vec<CardId> = cands
        .into_iter()
        .filter(|x| crate::recruit::gift_discoverable(db().get(*x), turn))
        .collect();
    let gifts = window_gifts(c);
    let options = gifted_options(c, side, &cands, 3, &gifts, Races::NONE, false);
    c.offer_discover(side, source, options);
}

/// The next opponent's warband as it last fought (a ghost: its last board) and its Tier.
fn next_opponent_board(c: &Ctx, side: Side) -> Option<(Vec<Minion>, u8)> {
    let p = c.owner[side]?;
    let o = match c.g.players[p].next_opponent {
        Some(o) => o,
        None => match c.g.eliminated.last() {
            Some(&e) if c.g.players[p].next_is_ghost => e,
            _ => return None,
        },
    };
    Some((c.g.fought_board(o).clone(), c.g.players[o].tier))
}

/// Growing Ooze (Timewarped Rot): PREVIEW_078.
fn growing_ooze() -> Option<CardId> {
    db().iter()
        .find(|d| d.name == "Growing Ooze" && d.normal.is_none() && d.is_minion())
        .map(|d| d.cid)
}

fn breakout(c: &mut Ctx, me: Me) {
    lockbox_or_hasten(c, me.side, me.g());
}

fn scrap_gem(c: &mut Ctx, me: Me) {
    for _ in 0..me.g() {
        if let Some(&id) = c.g.rng.pick(&SCRAP_GEMS) {
            c.give_card(me.side, cid(id));
        }
    }
}

std::thread_local! {
    /// The minion being sold, for its own "when you sell this" (`note_sold`).
    static SOLD: std::cell::Cell<Option<(i32, i32, Kw)>> = const { std::cell::Cell::new(None) };
}

/// Engine hook (`Ctx::sell_minion`): the stats and keywords of the minion being sold, read by
/// Timewarped Recyclebot's "when you sell this".
pub fn note_sold(m: &Minion) {
    SOLD.with(|s| s.set(Some((m.atk, m.max_hp, m.kw))));
}

/// Engine hook (`Ctx::stats_changed`): Timewarped Soldier gives what it gains to your Deity.
pub fn soldier_stat_gain(c: &mut Ctx, eid: EntityId, atk: i32, hp: i32) {
    let Some((side, i)) = c.locate(eid) else {
        return;
    };
    let m = &c.boards[side][i];
    if db().normal_of(m.card) != crate::cardid!("PREVIEW_132") {
        return;
    }
    let g = g_of(m);
    buff_deity(
        c,
        side,
        atk.max(0).saturating_mul(g),
        hp.max(0).saturating_mul(g),
    );
}

/// Engine hook (`recruit::discard_effects`): Timewarped Tumor gains the Bonus Keywords and stats
/// of a discarded minion.
pub fn tumor_discarded(c: &mut Ctx, side: Side, m: &Minion) {
    let tumor = crate::cardid!("PREVIEW_136");
    let tumors: Vec<(EntityId, i32)> = c.boards[side]
        .iter()
        .filter(|x| x.alive() && db().normal_of(x.card) == tumor)
        .map(|x| (x.eid, g_of(x)))
        .collect();
    for (t, g) in tumors {
        c.buff(t, m.atk.saturating_mul(g), m.max_hp.saturating_mul(g));
        gain_keywords(c, t, m.kw);
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    let mut v = spells_and_powers();
    v.extend(minions_a());
    v.extend(minions_b());
    v
}

fn spells_and_powers() -> Vec<(&'static str, Script)> {
    vec![
        // Power of Buttons / Clocksworth / Murozond / Snake Eyes / Zerek: Casts When Bought. Make
        // 'Growing Collection' / 'Double Time' / 'Alternate Timeline' / 'Lucky Roll' / 'Cloning
        // Gallery' your second Hero Power.
        ("PREVIEW_101", power_of()),
        ("PREVIEW_102", power_of()),
        ("PREVIEW_103", power_of()),
        ("PREVIEW_104", power_of()),
        ("PREVIEW_105", power_of()),
        // Timewarped Piggy Bank: Casts When Bought. Make 'Piggy Bank' (TB_BaconShop_HP_076: gain
        // 2 Gold, +1 each turn, once per game) your second Hero Power. User 11-24: it gives the
        // power, it is not cast for Gold (the preview text "Gain 2 Gold. (Upgrades each turn!)" is
        // that power's).
        (PIGGY, power_of()),
        // Timewarped Telescope: Discover a minion of your most common type with a Dark Gift
        // (Tier up to yours, as Planar Telescope; no type: any minion).
        (
            "PREVIEW_134",
            Script {
                spell: Some(|c, me, _| {
                    let r = c.most_common_race(me.side).unwrap_or(Races::NONE);
                    let tier = c.tier(me.side);
                    let cands = pool_where(c, |d| {
                        d.tier <= tier && (r.is_none() || d.races.intersects(r))
                    });
                    discover_gifted(c, me.side, me.card, cands);
                }),
                ..E
            },
        ),
    ]
}

fn minions_a() -> Vec<(&'static str, Script)> {
    vec![
        // Timewarped Amalgam of the Deep: Activate (1): choose another friendly minion; Discover a
        // minion of the same type (a typeless choice finds none).
        (
            "PREVIEW_106",
            Script {
                activate: Some((1, TargetSpec::FriendlyOther, |c, me, t| {
                    let Some(r) = c.minion(t).map(|m| m.races) else {
                        return;
                    };
                    if r.is_none() {
                        return;
                    }
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        c.discover_minion(me.side, me.card, 3, |d| {
                            d.races.intersects(r) && d.tier <= tier
                        });
                    }
                })),
                ..E
            },
        ),
        // Timewarped Assistant: Battlecry and Rally: add a Fodder to your next 3 Refreshes.
        (
            "PREVIEW_107",
            Script {
                battlecry: Some(|c, me, _| c.add_fodder(me.side, me.g() as u8, 3)),
                rally: Some(|c, me, _| c.add_fodder(me.side, me.g() as u8, 3)),
                ..E
            },
        ),
        // Timewarped Avalanche Caller: Activate (0): sell a friendly Elemental to gain its Bonus
        // Keywords and stats (the official zh-CN text; the en article says "a friendly minion").
        (
            "PREVIEW_108",
            Script {
                activate: Some((
                    0,
                    TargetSpec::FriendlyRaceOther(Races::ELEMENTAL),
                    |c, me, t| {
                        let Some((s, i)) = c.locate(t) else { return };
                        if s != me.side {
                            return;
                        }
                        let (a, h, kw) = {
                            let m = &c.boards[s][i];
                            (m.atk, m.max_hp, m.kw)
                        };
                        c.sell_minion(s, i);
                        c.buff(
                            me.eid,
                            a.max(0).saturating_mul(me.g()),
                            h.max(0).saturating_mul(me.g()),
                        );
                        gain_keywords(c, me.eid, kw);
                    },
                )),
                ..E
            },
        ),
        // Timewarped Breakout: Battlecry, Deathrattle and Rally: get a Lockbox; with one already,
        // it opens 1 (2) turn(s) sooner instead.
        (
            "PREVIEW_109",
            Script {
                battlecry: Some(|c, me, _| breakout(c, me)),
                deathrattle: Some(breakout),
                rally: Some(|c, me, _| breakout(c, me)),
                ..E
            },
        ),
        // Timewarped Clan Trainer: Activate (2): double the stats of your two (four) lowest-Attack
        // minions (this one included; ties random).
        (
            "PREVIEW_110",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    let mut ms: Vec<(EntityId, i32)> = c.boards[me.side]
                        .iter()
                        .filter(|m| m.alive())
                        .map(|m| (m.eid, m.atk))
                        .collect();
                    c.g.rng.shuffle(&mut ms);
                    ms.sort_by_key(|x| x.1);
                    for (t, _) in ms.into_iter().take(2 * me.g() as usize) {
                        c.multiply_stats(t, 2, 2, true);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Contortionist: Rally: your Tavern spells give an extra +1/+1 this game.
        (
            "PREVIEW_111",
            Script {
                rally: Some(|c, me, _| {
                    let g = me.g();
                    c.bump_player_stat(me.side, |st| {
                        st.spell_atk = st.spell_atk.saturating_add(g);
                        st.spell_hp = st.spell_hp.saturating_add(g);
                    });
                }),
                ..E
            },
        ),
        // Timewarped Cub: Deathrattle: get a Goldrinn's Blessing.
        (
            "PREVIEW_112",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, BLESSING, me.g() as usize)),
                ..E
            },
        ),
        // Timewarped Cutlassier: Mission: add 15 cards to your hand: your Tavern spells give an
        // extra +5/+5 this game (counter = cards added).
        (
            "PREVIEW_113",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::CardAdded { side, .. } if *side == me.side)
                        && mission(c, me, 1, 15)
                    {
                        let k = 5 * me.g();
                        c.bump_player_stat(me.side, |st| {
                            st.spell_atk = st.spell_atk.saturating_add(k);
                            st.spell_hp = st.spell_hp.saturating_add(k);
                        });
                    }
                }),
                listens: ev::CARD_ADDED,
                // "Mission: Add 15 cards to your hand for your Tavern spells to give an extra
                // +5/+5 this game. (15 left!)"
                shown: Some(|_, sh| vec![15, 5 * sh.g(), 5 * sh.g(), (15 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Timewarped Duke: +4/+4 for each card you've discarded this game, wherever it is
        // (`engine::bonus_of`).
        ("PREVIEW_114", E),
        // Timewarped Fruit Vendor: Activate (0): get 3 Tavern Dish Bananas.
        (
            "PREVIEW_115",
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    give_n(c, me.side, BANANA, 3 * me.g() as usize)
                })),
                ..E
            },
        ),
        // Timewarped Graverobber: Activate (0): destroy another friendly minion to gain
        // "Deathrattle: summon that minion" until next turn (the minion as it was destroyed,
        // kept in `PlayerStats::tw_graves` under this minion's id).
        (
            "PREVIEW_116",
            Script {
                activate: Some((0, TargetSpec::FriendlyOther, |c, me, t| {
                    let Some(m) = c.minion(t).cloned() else {
                        return;
                    };
                    c.destroy(t);
                    c.resolve_deaths();
                    if let Some(p) = c.player(me.side) {
                        p.stats.tw_graves.push((me.eid, m));
                    }
                })),
                deathrattle: Some(|c, me| {
                    let stored: Vec<Minion> = c
                        .player_ref(me.side)
                        .map(|p| {
                            p.stats
                                .tw_graves
                                .iter()
                                .filter(|x| x.0 == me.eid)
                                .map(|x| x.1.clone())
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut pos = summon_pos(c, me);
                    for m in stored {
                        for _ in 0..me.g() {
                            let mut x = m.clone();
                            x.eid = c.g.alloc_eid();
                            x.pool_copies = 0;
                            x.pool_parts.clear();
                            x.hp = x.max_hp;
                            x.destroyed = false;
                            x.attacked = false;
                            x.attacks = 0;
                            if c.summon(me.side, pos, x).is_some() {
                                pos += 1;
                            }
                        }
                    }
                }),
                // The gained Deathrattle lasts until next turn.
                start_of_turn: Some(|c, me| {
                    if let Some(p) = c.player(me.side) {
                        p.stats.tw_graves.retain(|x| x.0 != me.eid);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Holmes: Activate (0): guess which minion is in your next opponent's warband
        // (two options, as Murloc Holmes: one of theirs and a likely-looking one they don't have);
        // right: get a copy of that minion (as it is there; golden: two copies), wrong: nothing.
        (
            "PREVIEW_117",
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    let Some((board, tier)) = next_opponent_board(c, me.side) else {
                        return;
                    };
                    let theirs: Vec<CardId> = board.iter().map(|m| m.card).collect();
                    let Some(&right) = c.g.rng.pick(&theirs) else {
                        return;
                    };
                    let plain: Vec<CardId> = theirs.iter().map(|x| db().normal_of(*x)).collect();
                    let main = db().get(db().normal_of(right)).races;
                    let fits = |d: &CardDef| d.tier <= tier && !plain.contains(&d.cid);
                    let Some(wrong) = c
                        .random_minion(|d| fits(d) && (main.is_none() || d.races.intersects(main)))
                        .or_else(|| c.random_minion(fits))
                    else {
                        return;
                    };
                    let wrong = if db().get(right).is_golden() {
                        db().golden_of(wrong)
                    } else {
                        wrong
                    };
                    let mut options = vec![right, wrong];
                    c.g.rng.shuffle(&mut options);
                    let items = options
                        .into_iter()
                        .map(|x| Item::Minion(c.new_minion(me.side, x)))
                        .collect();
                    c.offer_discover(me.side, me.card, items);
                })),
                discover_pick: Some(|c, side, source, item| {
                    let card = item.card();
                    let (board, _) = next_opponent_board(c, side)?;
                    let m = board.iter().find(|m| m.card == card)?;
                    if db().get(source).is_golden() {
                        let extra = c.full_copy(m);
                        c.add_to_hand(side, Item::Minion(extra));
                    }
                    let copy = c.full_copy(m);
                    Some(Item::Minion(copy))
                }),
                ..E
            },
        ),
        // Timewarped Morchie: Activate (4): Discover a 2-Cost minion from the Minor Timewarp (the
        // cards a visit would offer this player: `timewarp::discover_minions`).
        (
            "PREVIEW_118",
            Script {
                activate: Some((4, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let cands = super::timewarp::discover_minions(c, me.side, false, 2, 3);
                        let options = cands
                            .into_iter()
                            .map(|x| Item::Minion(c.new_minion(me.side, x)))
                            .collect();
                        c.offer_discover(me.side, me.card, options);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Muscle-o-Tron: Mission: Magnetize 3 Mechs to this to double its stats
        // (golden: doubled twice). Counter = Mechs magnetized to it.
        (
            "PREVIEW_119",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Magnetized { side, host, card } = e else {
                        return;
                    };
                    if *side != me.side
                        || *host != me.eid
                        || !db().get(*card).races.intersects(Races::MECH)
                    {
                        return;
                    }
                    if mission(c, me, 1, 3) {
                        for _ in 0..me.g() {
                            c.multiply_stats(me.eid, 2, 2, true);
                        }
                    }
                }),
                listens: ev::MAGNETIZED,
                // "Mission: Magnetize 3 Mechs to this to double this minion's stats. (3 left!)"
                shown: Some(|_, sh| vec![3, (3 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Timewarped Mycologist: Activate (1): Discover a Tavern spell and get a 1/1 Murloc (a
        // Magicfin Apprentice) taught that spell.
        (
            "PREVIEW_120",
            Script {
                activate: Some((1, TargetSpec::None, |c, me, _| {
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        c.discover_spell(me.side, me.card, 3, |d| d.tier <= tier);
                    }
                })),
                discover_pick: Some(|c, side, _, item| {
                    let card = item.card();
                    let mut a = c.new_minion(side, cid(APPRENTICE));
                    a.counter = card.0 as i32 + 1; // taught spell
                    c.add_to_hand(side, Item::Minion(a));
                    Some(item)
                }),
                ..E
            },
        ),
        // Timewarped Necromancer: Reborn. Activate (0): discard a card to give your left-most
        // (golden: two left-most) Aberration(s) Reborn.
        (
            "PREVIEW_121",
            Script {
                activate: Some((0, TargetSpec::Hand, |c, me, t| {
                    if crate::recruit::discard_card(c, me.side, t).is_none() {
                        return;
                    }
                    let targets: Vec<EntityId> = c.boards[me.side]
                        .iter()
                        .filter(|m| m.alive() && m.is(Races::ABERRATION))
                        .take(me.g() as usize)
                        .map(|m| m.eid)
                        .collect();
                    for t in targets {
                        c.give_kw(t, Kw::REBORN);
                    }
                })),
                ..E
            },
        ),
    ]
}

fn minions_b() -> Vec<(&'static str, Script)> {
    vec![
        // Timewarped Outpourer: whenever you play an Elemental, cast a random Elemental
        // Invocation on it.
        (
            "PREVIEW_122",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Played { side, eid, played } = e else {
                        return;
                    };
                    if *side != me.side
                        || played.source == me.eid
                        || !played.races.intersects(Races::ELEMENTAL)
                    {
                        return;
                    }
                    let target = *eid;
                    for _ in 0..me.g() {
                        let Some(&inv) = c.g.rng.pick(&INVOCATIONS) else {
                            return;
                        };
                        c.you_cast(me.side, cid(inv), 0, target, 0);
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // Timewarped Picky Eater: Activate (0): choose a minion in the Tavern; consume it to gain
        // its Bonus Keywords and stats.
        (
            "PREVIEW_123",
            Script {
                activate: Some((0, TargetSpec::Tavern, |c, me, t| {
                    if let Some(kw) = c.consume(me.side, me.eid, t, me.g()) {
                        gain_keywords(c, me.eid, kw);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Prophet of the Boar: Taunt. After you play a Quilboar, get a Blood Gem and
        // play another on this.
        (
            "PREVIEW_125",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Played { side, played, .. } = e else {
                        return;
                    };
                    if *side != me.side
                        || played.source == me.eid
                        || !played.races.intersects(Races::QUILBOAR)
                    {
                        return;
                    }
                    for _ in 0..me.g() {
                        c.give_card(me.side, cid(BLOOD_GEM));
                        c.play_gem(me.side, me.eid);
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // Timewarped Recyclebot: when you sell this, get a Magnetic Satellite with this minion's
        // Bonus Keywords and stats (`note_sold`).
        (
            "PREVIEW_126",
            Script {
                on_sell: Some(|c, me| {
                    let Some((a, h, kw)) = SOLD.with(|s| s.get()) else {
                        return;
                    };
                    let mut m = c.new_minion(me.side, cid(SATELLITE));
                    m.set_stats(
                        a.max(0).saturating_mul(me.g()),
                        h.max(1).saturating_mul(me.g()),
                    );
                    for k in bonus_of(kw) {
                        m.give(k);
                    }
                    c.add_to_hand(me.side, Item::Minion(m));
                }),
                ..E
            },
        ),
        // Timewarped Reflector: after you cast a Tavern spell on a friendly minion, this casts it
        // (golden: twice) on the minion to the left of that one. Its own casts are not yours: they
        // don't trigger it again (`Ctx::cast_spell`).
        (
            "PREVIEW_127",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::SpellCast {
                        side,
                        card,
                        target,
                        tavern,
                        data,
                        opt,
                    } = *e
                    else {
                        return;
                    };
                    if side != me.side || !tavern || target == 0 {
                        return;
                    }
                    let Some(i) = c.boards[side]
                        .iter()
                        .position(|m| m.eid == target && m.alive())
                    else {
                        return;
                    };
                    let Some(left) = i.checked_sub(1).map(|j| c.boards[side][j].eid) else {
                        return;
                    };
                    for _ in 0..me.g() {
                        c.cast_spell(side, card, data, left, opt);
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Timewarped Reverber Drake: Activate (0): cast Echoing Roar on this and another friendly
        // minion.
        (
            "PREVIEW_128",
            Script {
                activate: Some((0, TargetSpec::FriendlyOther, |c, me, t| {
                    let roar = cid(ECHOING_ROAR);
                    for _ in 0..me.g() {
                        c.you_cast(me.side, roar, 0, me.eid, 0);
                        if c.minion(t).is_some() {
                            c.you_cast(me.side, roar, 0, t, 0);
                        }
                    }
                })),
                ..E
            },
        ),
        // Timewarped Rot: after you cast a spell on this, get a Growing Ooze (2 times per turn;
        // counter = uses this turn). Growing Ooze is not in the data yet: nothing is given.
        (
            "PREVIEW_129",
            Script {
                on_event: Some(|c, me, e| {
                    if !aimed_at_me(c, me, e) {
                        return;
                    }
                    let Some(m) = c.minion_mut(me.eid).filter(|m| m.counter < 2) else {
                        return;
                    };
                    m.counter += 1;
                    if let Some(ooze) = growing_ooze() {
                        for _ in 0..me.g() {
                            c.give_card(me.side, ooze);
                        }
                    }
                }),
                listens: ev::SPELL_CAST,
                start_of_turn: Some(|c, me| {
                    if let Some(m) = c.minion_mut(me.eid) {
                        m.counter = 0;
                    }
                }),
                flags: flag::TURN_USES,
                ..E
            },
        ),
        // Timewarped Rylak: Taunt. Deathrattle: trigger the Battlecries of the adjacent minions.
        (
            "PREVIEW_130",
            Script {
                deathrattle: Some(|c, me| {
                    let side = me.side;
                    let near: Vec<EntityId> = if c.on_board(me.eid) {
                        c.neighbors(me.eid)
                    } else {
                        let b = &c.boards[side];
                        me.pos
                            .checked_sub(1)
                            .and_then(|i| b.get(i))
                            .into_iter()
                            .chain(b.get(me.pos))
                            .map(|m| m.eid)
                            .collect()
                    };
                    for _ in 0..me.g() {
                        for &n in &near {
                            if c.minion(n)
                                .is_some_and(|m| m.alive() && minion_has(m, Hook::Battlecry))
                            {
                                c.trigger_battlecry_ext(side, n);
                            }
                        }
                    }
                }),
                ..E
            },
        ),
        // Timewarped Scrapsmith: Battlecry and Deathrattle: get a Blood Gem that gives a Quilboar
        // Taunt, Divine Shield or Reborn (one of the three, at random).
        (
            "PREVIEW_131",
            Script {
                battlecry: Some(|c, me, _| scrap_gem(c, me)),
                deathrattle: Some(scrap_gem),
                ..E
            },
        ),
        // Timewarped Soldier: whenever this gains stats, also give them to your Deity
        // (`soldier_stat_gain`).
        ("PREVIEW_132", E),
        // Timewarped Sr. Scout: when you sell this, Discover a Tier 2 minion with a Dark Gift; the
        // Tier goes up 2 each turn on the board (user 11-27; up to 6; golden: two Discovers);
        // at the end of your turn, like Patient Scout (user 11-29).
        (
            "PREVIEW_133",
            Script {
                end_of_turn: Some(|c, me| {
                    if let Some(m) = c.find_any_mut(me.eid) {
                        m.counter = m.counter.saturating_add(1);
                    }
                }),
                on_sell: Some(|c, me| {
                    let t = me.data.saturating_mul(2).saturating_add(2).clamp(2, 6) as u8;
                    for _ in 0..me.g() {
                        let cands = pool_where(c, |d| d.tier == t);
                        discover_gifted(c, me.side, me.card, cands);
                    }
                }),
                on_merge: Some(|g, parts| {
                    g.counter = parts.iter().map(|m| m.counter).max().unwrap_or(0);
                }),
                // "When you sell this, Discover a Tier 2 minion with a Dark Gift. (Improves each
                // turn!)"
                shown: Some(|_, sh| vec![sh.counter().saturating_mul(2).saturating_add(2).clamp(2, 6)]),
                ..E
            },
        ),
        // Timewarped Traverser: at the end of your turn, get a random Chromadrake and trigger its
        // Battlecry.
        (
            "PREVIEW_135",
            Script {
                end_of_turn: Some(|c, me| {
                    for _ in 0..me.g() {
                        let Some(&id) = c.g.rng.pick(&CHROMADRAKES) else {
                            return;
                        };
                        let card = cid(id);
                        let hid = c.give_card(me.side, card).unwrap_or(0);
                        let mult = c.battlecry_mult(me.side);
                        c.trigger_battlecry_part(me.side, hid, card, 0, 0, mult);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Tumor: whenever you discard a minion, gain its Bonus Keywords and stats
        // (`tumor_discarded`).
        ("PREVIEW_136", E),
        // Timewarped Willbreaker: Activate (1): get 3 random Tavern spells; after you cast one,
        // discard the others (golden: 6, cast two).
        (
            "PREVIEW_137",
            Script {
                activate: Some((1, TargetSpec::None, |c, me, _| {
                    let tier = c.tier(me.side);
                    let cards: Vec<CardId> = (0..3 * me.g())
                        .filter_map(|_| c.random_spell(|d| d.tier <= tier))
                        .collect();
                    crate::recruit::give_linked_group(c, me.side, &cards, me.g() as u8);
                })),
                ..E
            },
        ),
    ]
}
