//! Patch 37.2 package "ret-b": returning minions with changes (37.2 values) that had no script
//! in the 9eb7b47 baseline.
//! Shared helpers: `super::preview` (mission, give_golden, cast_preferring, ...).
//! Golden texts of 37.2 are not published: golden = the numbers doubled (`me.g()`).

#[allow(unused_imports)]
use super::preview::*;
#[allow(unused_imports)]
use super::*;
use crate::script::{Hook, minion_has};
use crate::state::PlayerEffect;

const STAFF: &str = "BG28_886"; // Staff of Enrichment
const CUBLING: &str = "BG26_800t"; // 0/1 Taunt Cubling

/// Free Travel Winner: the "died in combat" watcher is a player effect (a dead minion gets no
/// event about its own death), as Timewarped Winner.
fn winner_watch(c: &mut Ctx, me: Me) {
    let card = db().normal_of(me.card);
    if let Some(p) = c.player(me.side)
        && !p.effects.iter().any(|x| x.card == card)
    {
        p.effects.push(PlayerEffect { card, stacks: 1 });
    }
}

/// Free Travel Winner counter: 0 = Mission open, -1 = Mission open and this died in the last
/// combat, 1 = Mission complete.
const WINNER_DIED: i32 = -1;

/// Trigger the end of turn effects of a friendly minion (its own and its attachments'), as many
/// times as your end of turn effects trigger (Drakkari Enchanter...).
fn trigger_end_of_turn(c: &mut Ctx, side: Side, t: EntityId) {
    let Some(m) = c.minion(t) else { return };
    let cards: Vec<(CardId, bool, i32)> = std::iter::once((m.card, m.golden, 0))
        .chain(
            m.attached
                .iter()
                .enumerate()
                .map(|(i, card)| (*card, db().get(*card).is_golden(), m.attachment_data_at(i))),
        )
        .collect();
    let mult = c.end_of_turn_mult(side);
    for (card, golden, data) in cards {
        let Some(fx) = script(card).and_then(|s| s.end_of_turn) else {
            continue;
        };
        for _ in 0..mult {
            if !c.on_board(t) {
                return;
            }
            let me = Me {
                side,
                eid: t,
                card,
                golden,
                opt: 0,
                pos: 0,
                data,
            };
            let prev = c.src.replace(card);
            fx(c, me);
            c.src = prev;
        }
    }
}

fn buff_race(c: &mut Ctx, side: Side, r: Races, atk: i32, hp: i32) {
    for t in c.friendly_where(side, |m| m.is(r)) {
        c.buff(t, atk, hp);
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Free Travel Winner: Mission: once this minion survives combat, get a Triple Reward
        // (golden: 2). Checked at the start of the next turn, as Timewarped Winner: a Winner on
        // the board at turn start that didn't die in the last combat survived it.
        (
            "BG30_103",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Played { eid, .. } | Event::Summoned { eid, .. }
                        if *eid == me.eid)
                    {
                        winner_watch(c, me);
                    }
                }),
                listens: ev::PLAYED | ev::SUMMONED,
                persistent_event: Some(|c, me, e| {
                    if let Event::Died {
                        side, eid, card, ..
                    } = e
                        && *side == me.side
                        && c.combat
                        && db().normal_of(*card) == me.card
                        && let Some(p) = c.owner[me.side]
                        && let Some(m) = c.g.players[p].board.iter_mut().find(|m| m.eid == *eid)
                        && m.counter == 0
                    {
                        m.counter = WINNER_DIED;
                    }
                }),
                persistent_listens: ev::DIED,
                // The death watcher goes when the last Winner is sold.
                on_sell: Some(|c, me| {
                    let card = db().normal_of(me.card);
                    let other = c.boards[me.side]
                        .iter()
                        .any(|m| m.eid != me.eid && db().normal_of(m.card) == card);
                    if !other && let Some(p) = c.player(me.side) {
                        p.effects.retain(|x| x.card != card);
                    }
                }),
                start_of_turn: Some(|c, me| {
                    winner_watch(c, me);
                    let Some(m) = c.minion_mut(me.eid) else {
                        return;
                    };
                    if m.counter == WINNER_DIED {
                        m.counter = 0;
                        return;
                    }
                    if mission(c, me, 1, 1) {
                        for _ in 0..me.g() {
                            give_triple_reward(c, me.side);
                        }
                    }
                }),
                ..E
            },
        ),
        // Mantid Queen: Start of Combat: for each of your minion types, gain +5/+5 and a random
        // Bonus Keyword (golden: +10/+10 and two).
        (
            "BG22_402",
            Script {
                start_of_combat: Some(|c, me| {
                    let n = distinct_type_count(c, me.side);
                    for _ in 0..n {
                        c.buff(me.eid, 5 * me.g(), 5 * me.g());
                        for _ in 0..me.g() {
                            give_random_bonus_keyword(c, me.eid);
                        }
                    }
                }),
                ..E
            },
        ),
        // Manasaber: Deathrattle: summon two (golden: four) 0/1 Cublings with Taunt.
        (
            "BG26_800",
            Script {
                deathrattle: Some(|c, me| summon_n(c, me, CUBLING, 2 * me.g() as usize, false)),
                ..E
            },
        ),
        // Monstrous Macaw (BGS_078): scripted in `tw_dragons_pirates.rs` with Macaw Portrait.
        // Shadowdancer: Taunt. Deathrattle: get a (golden: 2) Staff of Enrichment.
        (
            "BG32_891",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, STAFF, me.g() as usize)),
                ..E
            },
        ),
        // Dream Inquisitor: whenever you cast a Tavern spell, deal 1 damage to your hero and
        // give your Demons +1/+1 (golden: trigger twice, two separate hits).
        (
            "BG32_892",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        for _ in 0..me.g() {
                            c.hero_damage(me.side, 1);
                            buff_race(c, me.side, Races::DEMON, 1, 1);
                        }
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Emerald Proto-Whelp: at the end of your turn, gain +1/+1 (+2/+2).
        (
            "PREVIEW_076",
            Script {
                end_of_turn: Some(|c, me| c.buff(me.eid, me.g(), me.g())),
                ..E
            },
        ),
        // Efficient Engineer: Activate (1): trigger another friendly minion's end of turn
        // effects (golden: twice).
        (
            "BG31_301",
            Script {
                activate: Some((1, TargetSpec::FriendlyOther, |c, me, t| {
                    if t == me.eid || c.minion(t).is_none() {
                        return;
                    }
                    for _ in 0..me.g() {
                        trigger_end_of_turn(c, me.side, t);
                    }
                })),
                ..E
            },
        ),
        // Nether Drake: at the end of your turn, give your Dragons +2/+2 and improve this
        // (counter = improvements in normal steps: base x (1 + counter), golden x (2 + counter)).
        (
            "BG24_003",
            Script {
                end_of_turn: Some(|c, me| {
                    let k = 2 * (me.g() + c.minion(me.eid).map_or(0, |m| m.counter));
                    buff_race(c, me.side, Races::DRAGON, k, k);
                    c.counter_perm(me.side, me.eid, me.g());
                }),
                flags: flag::IMPROVES,
                // "At the end of your turn, give your Dragons +2/+2 and improve this."
                shown: Some(|_, sh| {
                    let k = 2 * sh.g().saturating_add(sh.counter());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Ignition Specialist: at the end of your turn, get 2 (4) random Tavern spells (up to
        // your Tier).
        (
            "BG28_595",
            Script {
                end_of_turn: Some(|c, me| {
                    let tier = c.tier(me.side);
                    for _ in 0..2 * me.g() {
                        if let Some(s) = c.random_spell(|d| d.tier <= tier) {
                            c.give_card(me.side, s);
                        }
                    }
                }),
                ..E
            },
        ),
        // Gentle Djinni: Deathrattle: get a (golden: 2) random Elemental (up to your Tier).
        (
            "BGS_121",
            Script {
                deathrattle: Some(|c, me| {
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        if let Some(m) = c.random_minion(|d| {
                            d.races.intersects(Races::ELEMENTAL) && d.tier <= tier
                        }) {
                            c.give_card(me.side, m);
                        }
                    }
                }),
                ..E
            },
        ),
        // Divine Sparkbot: Taunt, Divine Shield. Deathrattle: get a (golden: 2) Sanctify.
        (
            "BG33_809",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, SANCTIFY, me.g() as usize)),
                ..E
            },
        ),
        // Junk Jouster: after you Magnetize a minion, give your minions +5/+5 (+10/+10).
        (
            "BG34_175",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Magnetized { side, .. } if *side == me.side) {
                        for t in c.friendly(me.side) {
                            c.buff(t, 5 * me.g(), 5 * me.g());
                        }
                    }
                }),
                listens: ev::MAGNETIZED,
                ..E
            },
        ),
        // Primitive Painter: after you play a card from Tier 3 or below, give your Murlocs +4/+4
        // (+8/+8). Any card with a Tier counts (minion, Tavern spell), by its printed Tier;
        // cards without a Tier (0) don't.
        (
            "BG33_893",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::CardPlayed { side, card, eid } = e
                        && *side == me.side
                        && *eid != me.eid
                        && (1..=3).contains(&db().get(*card).tier)
                    {
                        buff_race(c, me.side, Races::MURLOC, 4 * me.g(), 4 * me.g());
                    }
                }),
                listens: ev::CARD_PLAYED,
                ..E
            },
        ),
        // Peggy Sturdybone: whenever a card is added to your hand, give another friendly Pirate
        // +2/+2 (+4/+4), picked at random.
        (
            "BG25_032",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::CardAdded { side, .. } if *side == me.side)
                        && let Some(t) = c.random_friendly_other(me, |m| m.is(Races::PIRATE))
                    {
                        c.buff(t, 2 * me.g(), 2 * me.g());
                    }
                }),
                listens: ev::CARD_ADDED,
                ..E
            },
        ),
        // Wizened Captain: whenever you cast a Tavern spell, give your Pirates +3/+2 (+6/+4).
        (
            "BG33_826",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        buff_race(c, me.side, Races::PIRATE, 3 * me.g(), 2 * me.g());
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Bloodsnout Warlord: whenever a friendly Rally minion attacks, this plays 3 (6) Blood
        // Gems on all your minions.
        (
            "BG33_884",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Attacks { side, attacker, .. } = e else {
                        return;
                    };
                    if *side != me.side
                        || !c
                            .minion(*attacker)
                            .is_some_and(|m| minion_has(m, Hook::Rally))
                    {
                        return;
                    }
                    for t in c.friendly(me.side) {
                        gems_on(c, me.side, t, 3 * me.g());
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Thundering Abomination: whenever you summon an Undead, gain +2/+2 (+4/+4)
        // permanently; +6/+6 (+12/+12) instead if it doesn't fit. Playing an Undead counts
        // as summoning it (engine convention); summoning this one doesn't.
        (
            "BG30_124",
            Script {
                on_event: Some(|c, me, e| match e {
                    Event::Summoned { side, eid }
                        if *side == me.side
                            && *eid != me.eid
                            && c.minion(*eid).is_some_and(|m| m.is(Races::UNDEAD)) =>
                    {
                        c.buff_perm(me.side, me.eid, 2 * me.g(), 2 * me.g());
                    }
                    Event::ExcessSummon { side }
                        if *side == me.side
                            && c.excess_card
                                .is_some_and(|k| db().get(k).races.intersects(Races::UNDEAD)) =>
                    {
                        c.buff_perm(me.side, me.eid, 6 * me.g(), 6 * me.g());
                    }
                    _ => {}
                }),
                listens: ev::SUMMONED | ev::EXCESS_SUMMON,
                ..E
            },
        ),
        // Catacomb Crasher: whenever you would summon an excess minion, give your minions
        // +2/+2 (+4/+4) permanently.
        (
            "BG30_129",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::ExcessSummon { side } if *side == me.side) {
                        for t in c.friendly(me.side) {
                            c.buff_perm(me.side, t, 2 * me.g(), 2 * me.g());
                        }
                    }
                }),
                listens: ev::EXCESS_SUMMON,
                ..E
            },
        ),
    ]
}
