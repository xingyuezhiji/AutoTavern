//! Patch-preview cards (`PREVIEW_<NNN>`, data in `tools/overlays/preview.json`, applied to
//! `data/cards.json` by `tools/preview_cards.py`). Values follow the official reveal text and
//! may change at release. Golden forms use the normal form's script (`me.g()` = 2 when golden);
//! the golden texts are not published, so "double the number" is an assumption everywhere.
//!
//! Patch 37.2 (official early look of 2026-11-23): the 66 new minions and 9 new Tavern spells,
//! plus the returning / changed cards that had no script in the 9eb7b47 baseline.

use super::*;
use crate::engine::SpaceReq;

pub const BANANA: &str = "BG28_897"; // Tavern Dish Banana
pub const BIG_BRANN_PLAY: &str = "BGS_Treasures_030";
pub const ELEMENTAL_OF_SURPRISE: &str = "BG26_175";
pub const ECHOING_ROAR: &str = "BG28_814";
pub const SANCTIFY: &str = "BG33_817";
pub const AUTOMATON: &str = "BG_TTN_401"; // Ancestral Automaton
pub const COMMAND: &str = "PREVIEW_067"; // Command the Elements
pub const DRAGONSTORM: &str = "PREVIEW_068";
pub const BLESSING: &str = "PREVIEW_069"; // Goldrinn's Blessing
pub const UNHOLY_RITUAL: &str = "PREVIEW_075";
pub const MONKEY: &str = "PREVIEW_061t";
pub const GROWING_OOZE: &str = "PREVIEW_078";
/// The Elemental Invocations: Earth, Fire, Air, Water.
pub const INVOCATIONS: [&str; 4] = ["PREVIEW_071", "PREVIEW_072", "PREVIEW_070", "PREVIEW_073"];

/// Mission progress: add `n` to the minion's counter (kept through combat). True once, when
/// the counter reaches `goal`; a completed Mission stays completed (counter >= goal).
pub fn mission(c: &mut Ctx, me: Me, n: i32, goal: i32) -> bool {
    let Some(before) = c.minion(me.eid).map(|m| m.counter) else {
        return false;
    };
    if before >= goal || n <= 0 {
        return false;
    }
    c.counter_perm(me.side, me.eid, n) >= goal
}

/// A Golden copy of `card` to the hand (it gives its Triple Reward when played).
pub fn give_golden(c: &mut Ctx, side: Side, card: CardId) {
    let mut m = c.new_minion(side, db().golden_of(card));
    m.triple_reward = true;
    c.take_pool_copy(&mut m);
    c.add_to_hand(side, Item::Minion(m));
}

/// A random Bonus Keyword the minion doesn't have, until next turn.
pub fn random_bonus_keyword_temp(c: &mut Ctx, eid: EntityId) {
    let have = c.find_any(eid).map(|m| m.kw).unwrap_or(Kw::NONE);
    let missing: Vec<Kw> = BONUS_KWS
        .iter()
        .copied()
        .filter(|k| !have.has(*k))
        .collect();
    if let Some(&k) = c.g.rng.pick(&missing) {
        c.give_kw_temp(eid, k);
    }
}

/// Whether the minion that just died had a Deathrattle then: its own, an attached or a gained
/// one (the death record); the printed tag when there is no record.
pub fn died_with_deathrattle(c: &Ctx, side: Side, eid: EntityId, card: CardId) -> bool {
    c.dead_record(side, eid)
        .map_or(db().get(card).mech.has(Mech::DEATHRATTLE), |d| {
            d.had_deathrattle
        })
}

pub fn random_invocations(c: &mut Ctx, side: Side, n: i32) {
    give_random_of(c, side, &INVOCATIONS, n);
}

pub fn friendly_of(c: &Ctx, side: Side, r: Races) -> Vec<EntityId> {
    c.friendly_where(side, |m| m.is(r))
}

pub fn gained_keyword(me: Me, e: &Event) -> bool {
    matches!(e, Event::KeywordGained { side, .. } if *side == me.side)
}

pub fn attacked(me: Me, e: &Event) -> bool {
    matches!(e, Event::Attacks { defender, .. } if *defender == me.eid)
}

/// Where a Deathrattle (or an on-board effect) summons: the death position, or right of the
/// minion while it is alive.
pub fn summon_pos(c: &Ctx, me: Me) -> usize {
    if me.pos == 0 && c.on_board(me.eid) {
        c.pos_right_of(me.eid)
    } else {
        me.pos
    }
}

/// Cast Tavern spell `s` for `side`, aimed at `prefer` when that is a legal target, else at a
/// random legal one (not cast when it needs a target and has none).
pub fn cast_preferring(c: &mut Ctx, side: Side, s: CardId, data: i32, prefer: EntityId) {
    let spec = effect_target_spec(s).unwrap_or(TargetSpec::None);
    let t = if spec == TargetSpec::None {
        0
    } else {
        let targets = c.legal_targets(side, spec, 0);
        if targets.contains(&prefer) {
            prefer
        } else if let Some(&t) = c.g.rng.pick(&targets) {
            t
        } else {
            return;
        }
    };
    let opt = c.g.rng.below(2) as u8;
    c.you_cast(side, s, data, t, opt);
}

/// Dragonstorm's Tavern-spell bonus (Attack, Health) at its cast, stored in the attachment data:
/// Attack in the high 16 bits, Health in the low 16 (each clamped to 0..=65535). An attachment
/// from an older state has data 0: no bonus.
pub fn dragonstorm_pack(atk: i32, hp: i32) -> i32 {
    let a = atk.clamp(0, 0xFFFF) as u32;
    let h = hp.clamp(0, 0xFFFF) as u32;
    (a << 16 | h) as i32
}

pub fn dragonstorm_unpack(data: i32) -> (i32, i32) {
    let d = data as u32;
    ((d >> 16) as i32, (d & 0xFFFF) as i32)
}

/// Ambitious Recruit's buff: +6/+6 (golden +12/+12), "improved by Tavern spells you've cast this
/// turn": the base again for each one (`PlayerStats::tavern_spells_cast_turn`, reset at every
/// turn start; only shop Tavern spells count). The official step per spell is not published:
/// +6/+6 each is the engine's reading.
pub fn recruit_buff(c: &Ctx, side: Side, g: i32) -> i32 {
    let n = c
        .player_ref(side)
        .map_or(0, |p| p.stats.tavern_spells_cast_turn);
    6i32.saturating_mul(g).saturating_mul(n.saturating_add(1))
}

fn invocation(c: &mut Ctx, me: Me, t: EntityId, n: i32, kw: Kw) {
    spell_buff(c, me, t, n, n);
    if c.find_any(t).is_some_and(|m| m.is(Races::ELEMENTAL)) {
        c.give_kw_temp(t, kw);
    }
}

pub fn hand_minions(c: &Ctx, side: Side) -> Vec<EntityId> {
    c.player_ref(side)
        .map(|p| {
            p.hand
                .iter()
                .filter(|h| h.item.as_minion().is_some())
                .map(|h| h.hid)
                .collect()
        })
        .unwrap_or_default()
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    let mut v = new_minions();
    v.extend(new_spells());
    // N'Zoth: "Deity (3), Taunt. Deathrattle: Return to sleep. Reawakens after 3 friendly
    // Aberrations die (except Deities)." The count starts over when it goes back to sleep.
    // Growing Ooze: "If you discard this, give your minions and Deity +2/+1. Improve future
    // Growing Oozes. (Can't be tripled.)" -- the effect is in `content::on_discard`, the
    // triple rule in `engine::triple_need_of`; here only the numbers shown.
    v.push((
        GROWING_OOZE,
        Script {
            shown: Some(|c, sh| {
                let n = c.player_ref(sh.side).map_or(0, |p| p.stats.oozes_discarded);
                vec![2 * (1 + n), 1 + n]
            }),
            ..E
        },
    ));
    v.push((
        "PREVIEW_077",
        Script {
            deathrattle: Some(|c, me| {
                let s = &mut c.cs[me.side];
                s.deity_awakened = false;
                s.aberration_deaths = 0;
            }),
            ..E
        },
    ));
    v
}

/// The goal of a card's Mission (its `counter` runs up to it), for the views. A Mission is
/// complete once the counter has reached the goal.
pub fn mission_goal(card: CardId) -> Option<i32> {
    Some(match db().get(db().normal_of(card)).id.as_str() {
        // Free Travel Winner and Scarlet Survivor: counter 1 = complete.
        "PREVIEW_001" | "PREVIEW_042" | "BG30_103" | "BG35_814" => 1,
        "PREVIEW_119" => 3,  // Timewarped Muscle-o-Tron
        "PREVIEW_113" => 15, // Timewarped Cutlassier
        "PREVIEW_004" | "PREVIEW_031" | "PREVIEW_037" => 5,
        "PREVIEW_006" | "PREVIEW_056" => 8,
        "PREVIEW_008" => 18,
        "PREVIEW_027" => 20,
        "PREVIEW_034" => 60,
        "BG36_763" => 35, // Treasure Parrot
        _ => return None,
    })
}

fn new_minions() -> Vec<(&'static str, Script)> {
    vec![
        // Ambitious Cannoneer: Mission: end your turn with this at 7+ Attack: max Gold +1.
        (
            "PREVIEW_001",
            Script {
                end_of_turn: Some(|c, me| {
                    if c.minion(me.eid).is_some_and(|m| m.atk >= 7) && mission(c, me, 1, 1) {
                        c.add_max_gold(me.side, me.g());
                    }
                }),
                ..E
            },
        ),
        // Ambitious Recruit: Battlecry: give a minion in your hand +6/+6, improved by Tavern
        // spells cast this turn. The player chooses the hand minion (user 11-25); none in hand:
        // nothing. A triggered Battlecry takes a random one (`TargetSpec::HandMinion`).
        (
            "PREVIEW_002",
            Script {
                battlecry: Some(|c, me, t| {
                    let k = recruit_buff(c, me.side, me.g());
                    if hand_minions(c, me.side).contains(&t) {
                        c.buff(t, k, k);
                    }
                }),
                battlecry_target: TargetSpec::HandMinion,
                // "Battlecry: Give a minion in your hand +6/+6.": the same number the Battlecry
                // gives.
                shown: Some(|c, sh| {
                    let k = recruit_buff(c, sh.side, sh.g());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Bloodfin Scholar: end of turn, cast a copy of the left-most Tavern spell in your hand
        // (targets this if possible).
        (
            "PREVIEW_003",
            Script {
                end_of_turn: Some(|c, me| {
                    let spell = c.player_ref(me.side).and_then(|p| {
                        p.hand.iter().find_map(|h| match h.item {
                            Item::Spell { card, data } if is_tavern_spell_instance(card, data) => {
                                Some((card, data, h.hid))
                            }
                            _ => None,
                        })
                    });
                    let Some((card, data, hid)) = spell else { return };
                    // The copy keeps Squirky's extra on that card (report 11-28).
                    let (ea, eh) = c.player_ref(me.side).map_or((0, 0), |p| {
                        p.stats
                            .spell_card_extra
                            .iter()
                            .filter(|x| x.0 == hid)
                            .fold((0, 0), |(a, h), x| (a + x.1, h + x.2))
                    });
                    let prev = c.copied_spell_extra.replace((card, ea, eh));
                    for _ in 0..me.g() {
                        cast_preferring(c, me.side, card, data, me.eid);
                    }
                    c.copied_spell_extra = prev;
                }),
                ..E
            },
        ),
        // Bot Launcher: Mission: once 5 friendly minions lose Divine Shield, get two random
        // Magnetic Mechs.
        (
            "PREVIEW_004",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::ShieldLost { side, .. } if *side == me.side)
                        && mission(c, me, 1, 5)
                    {
                        let tier = c.tier(me.side);
                        for _ in 0..2 * me.g() {
                            if let Some(m) = c.random_minion(|d| {
                                d.kw.has(Kw::MAGNETIC)
                                    && d.races.intersects(Races::MECH)
                                    && d.tier <= tier
                            }) {
                                c.give_card(me.side, m);
                            }
                        }
                    }
                }),
                listens: ev::SHIELD_LOST,
                ..E
            },
        ),
        // Brutal Bristlethorn: after you spend 5 Gold, gain a random Bonus Keyword until next
        // turn.
        (
            "PREVIEW_005",
            Script {
                on_event: Some(|c, me, e| {
                    gold_counter(c, me, e, 5, |c, me| {
                        for _ in 0..me.g() {
                            random_bonus_keyword_temp(c, me.eid);
                        }
                    })
                }),
                listens: ev::GOLD_SPENT,
                ..E
            },
        ),
        // Crafty Cookfire: Mission: once friendly minions gain Bonus Keywords 8 times, get an
        // Elemental of Surprise.
        (
            "PREVIEW_006",
            Script {
                on_event: Some(|c, me, e| {
                    if gained_keyword(me, e) && mission(c, me, 1, 8) {
                        give_n(c, me.side, ELEMENTAL_OF_SURPRISE, me.g() as usize);
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                ..E
            },
        ),
        // Crooked Banker: Activate (1): reduce the cost of cards in the Tavern by (1).
        (
            "PREVIEW_007",
            Script {
                activate: Some((1, TargetSpec::None, |c, me, _| {
                    let g = me.g();
                    if let Some(p) = c.player(me.side) {
                        for s in p.shop.iter_mut() {
                            s.discount += g;
                        }
                    }
                })),
                ..E
            },
        ),
        // Crypt Crawler: Mission: once 18 friendly minions die, your Undead have +10 Attack
        // this game.
        (
            "PREVIEW_008",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Died { side, .. } if *side == me.side)
                        && mission(c, me, 1, 18)
                    {
                        let k = 10 * me.g();
                        c.bump_player_stat(me.side, |st| {
                            st.undead_atk = st.undead_atk.saturating_add(k)
                        });
                    }
                }),
                listens: ev::DIED,
                ..E
            },
        ),
        // Cunning Chameleon: Activate (2): Discover a Deathrattle minion; copy its Deathrattle
        // until next turn. The pick goes to the hand like any Discover. Golden: Discover twice
        // (two menus, two cards, two Deathrattles), as the other golden Discover cards.
        (
            "PREVIEW_009",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        offer_targeted_transform(c, me.side, me.card, me.eid, 3, |d| {
                            d.mech.has(Mech::DEATHRATTLE) && d.tier <= tier
                        });
                    }
                })),
                discover_pick: Some(|c, side, source, item| {
                    let Some(t) = take_transform_target(c, side, source) else {
                        return Some(item);
                    };
                    let card = item.card();
                    if let Some(m) = c.find_any_mut(t) {
                        m.gained_dr.push(card);
                        m.temp_dr = m.temp_dr.saturating_add(1);
                    }
                    Some(item)
                }),
                ..E
            },
        ),
        // Cut-rate Crewman: Taunt. This costs (2) (`Game::slot_price`).
        ("PREVIEW_010", E),
        // Dauntless Adventurer: Battlecry: this plays 2 Blood Gems on a friendly Quilboar,
        // improved by each different Bonus Keyword in your warband.
        (
            "PREVIEW_011",
            Script {
                battlecry: Some(|c, me, t| {
                    if c.minion(t).is_none() {
                        return;
                    }
                    let n = 2 * me.g() * (1 + distinct_bonus_keywords(c, me.side));
                    gems_on(c, me.side, t, n);
                }),
                battlecry_target: TargetSpec::FriendlyRace(Races::QUILBOAR),
                // "Battlecry: This plays 2 Blood Gems on a friendly Quilboar." The golden text
                // prints 2 too: the printed number, improved.
                shown: Some(|c, sh| vec![2 * (1 + distinct_bonus_keywords(c, sh.side))]),
                ..E
            },
        ),
        // Defense Mechanism: Taunt. Whenever this is attacked, give a different friendly minion
        // Divine Shield.
        (
            "PREVIEW_012",
            Script {
                on_event: Some(|c, me, e| {
                    if attacked(me, e) {
                        for _ in 0..me.g() {
                            if let Some(t) =
                                c.random_friendly_other(me, |m| !m.has(Kw::DIVINE_SHIELD))
                            {
                                c.give_kw(t, Kw::DIVINE_SHIELD);
                            }
                        }
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Desert Duelist: whenever a friendly minion gains a Bonus Keyword, give your minions
        // +6/+6. (37.2 errata, user 11-26: any friendly minion, not only Elementals.)
        (
            "PREVIEW_013",
            Script {
                on_event: Some(|c, me, e| {
                    if gained_keyword(me, e) {
                        for t in c.friendly(me.side) {
                            c.buff(t, 6 * me.g(), 6 * me.g());
                        }
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                ..E
            },
        ),
        // Driftaway Djinni: whenever a friendly minion gains a Bonus Keyword, gain +3/+4.
        // (37.2 errata, user 11-26: any friendly minion, not only Elementals.)
        (
            "PREVIEW_014",
            Script {
                on_event: Some(|c, me, e| {
                    if gained_keyword(me, e) {
                        c.buff(me.eid, 3 * me.g(), 4 * me.g());
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                ..E
            },
        ),
        // Eclectic Musician: end of turn, give a friendly minion of each type +3/+3 and
        // improve this.
        (
            "PREVIEW_015",
            Script {
                end_of_turn: Some(|c, me| {
                    let k = 3 * (me.g() + c.minion(me.eid).map_or(0, |m| m.counter));
                    for (t, _) in one_minion_per_type(c, me.side, |_| true) {
                        c.buff(t, k, k);
                    }
                    c.counter_perm(me.side, me.eid, me.g());
                }),
                flags: flag::IMPROVES,
                // "At the end of your turn, give a friendly minion of each type +3/+3 and
                // improve this."
                shown: Some(|_, sh| {
                    let k = 3 * (sh.g() + sh.counter());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Effusive Dancer: Battlecry and Deathrattle: get a random Elemental Invocation.
        (
            "PREVIEW_016",
            Script {
                battlecry: Some(|c, me, _| random_invocations(c, me.side, me.g())),
                deathrattle: Some(|c, me| random_invocations(c, me.side, me.g())),
                ..E
            },
        ),
        // Elder Moonbeast: whenever you cast a spell on this, your Beasts have +2/+2 this game.
        (
            "PREVIEW_017",
            Script {
                on_event: Some(|c, me, e| {
                    if aimed_at_me(c, me, e) {
                        let k = 2 * me.g();
                        c.bump_player_stat(me.side, |st| {
                            st.beast_atk = st.beast_atk.saturating_add(k);
                            st.beast_hp = st.beast_hp.saturating_add(k);
                        });
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Erupting Eyestalk: whenever you summon an Aberration, give this and your Deity +2/+1.
        (
            "PREVIEW_018",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Summoned { side, eid } = e else {
                        return;
                    };
                    if *side == me.side
                        && *eid != me.eid
                        && c.minion(*eid).is_some_and(|m| m.is(Races::ABERRATION))
                    {
                        c.buff(me.eid, 2 * me.g(), me.g());
                        buff_deity(c, me.side, 2 * me.g(), me.g());
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Faceless Necromancer: Reborn. Activate (0): discard a card to give your left-most
        // Aberration Reborn until next turn (golden: the two left-most, as Timewarped
        // Necromancer).
        (
            "PREVIEW_019",
            Script {
                activate: Some((0, TargetSpec::Hand, |c, me, t| {
                    if crate::recruit::discard_card(c, me.side, t).is_none() {
                        return;
                    }
                    for a in friendly_of(c, me.side, Races::ABERRATION)
                        .into_iter()
                        .take(me.g() as usize)
                    {
                        c.give_kw_temp(a, Kw::REBORN);
                    }
                })),
                ..E
            },
        ),
        // Flying Monkey: Deathrattle: get 2 Tavern Dish Bananas.
        (
            "PREVIEW_020",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, BANANA, 2 * me.g() as usize)),
                ..E
            },
        ),
        // Freedom Fighter: whenever you buy a card that costs (2) or less, give your Pirates
        // +4/+4 (the price paid).
        (
            "PREVIEW_021",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Bought { side, price, .. } if *side == me.side && *price <= 2)
                    {
                        for t in friendly_of(c, me.side, Races::PIRATE) {
                            c.buff(t, 4 * me.g(), 4 * me.g());
                        }
                    }
                }),
                listens: ev::BOUGHT,
                ..E
            },
        ),
        // Future Fighter: end of turn, the next Battlecry minion you buy costs (1) less
        // (`PlayerStats::battlecry_discount_next`, `Game::slot_price`).
        (
            "PREVIEW_022",
            Script {
                end_of_turn: Some(|c, me| {
                    let g = me.g();
                    if let Some(p) = c.player(me.side) {
                        p.stats.battlecry_discount_next =
                            p.stats.battlecry_discount_next.saturating_add(g);
                    }
                }),
                ..E
            },
        ),
        // Gorloc Gardener: after you play 3 minions, get a random Tier 3 Tavern spell.
        (
            "PREVIEW_023",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Played { side, eid, .. } = e else {
                        return;
                    };
                    if *side != me.side || *eid == me.eid {
                        return;
                    }
                    let Some(m) = c.minion_mut(me.eid) else {
                        return;
                    };
                    m.counter += 1;
                    if m.counter < 3 {
                        return;
                    }
                    m.counter = 0;
                    for _ in 0..me.g() {
                        if let Some(s) = c.random_spell(|d| d.tier == 3) {
                            c.give_card(me.side, s);
                        }
                    }
                }),
                listens: ev::PLAYED,
                flags: flag::PROGRESS,
                ..E
            },
        ),
        // Graveyard Skulker: Activate (0): destroy another friendly Undead to gain 2 Gold.
        (
            "PREVIEW_024",
            Script {
                activate: Some((
                    0,
                    TargetSpec::FriendlyRaceOther(Races::UNDEAD),
                    |c, me, t| {
                        if !c.minion(t).is_some_and(|m| m.alive()) {
                            return;
                        }
                        c.destroy(t);
                        c.resolve_deaths();
                        c.gain_gold(me.side, 2 * me.g());
                    },
                )),
                ..E
            },
        ),
        // Great Direwolf: Rally: get a Goldrinn's Blessing.
        (
            "PREVIEW_025",
            Script {
                rally: Some(|c, me, _| give_n(c, me.side, BLESSING, me.g() as usize)),
                ..E
            },
        ),
        // Great Wolf Cub: Battlecry: get a Goldrinn's Blessing.
        (
            "PREVIEW_026",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, BLESSING, me.g() as usize)),
                ..E
            },
        ),
        // Greymist Infiltrator: Mission: once this takes 20 damage, get a Big Brann Play.
        (
            "PREVIEW_027",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Damaged { eid, amount, .. } = e
                        && *eid == me.eid
                        && mission(c, me, *amount, 20)
                    {
                        give_n(c, me.side, BIG_BRANN_PLAY, me.g() as usize);
                    }
                }),
                listens: ev::DAMAGED,
                ..E
            },
        ),
        // Hammer Hero: after a friendly minion loses Divine Shield, give your minions +1/+1.
        // After you Magnetize, improve this.
        (
            "PREVIEW_028",
            Script {
                on_event: Some(|c, me, e| match e {
                    Event::ShieldLost { side, .. } if *side == me.side => {
                        let k = me.g() + c.minion(me.eid).map_or(0, |m| m.counter);
                        for t in c.friendly(me.side) {
                            c.buff(t, k, k);
                        }
                    }
                    Event::Magnetized { side, .. } if *side == me.side => {
                        c.counter_perm(me.side, me.eid, me.g());
                    }
                    _ => {}
                }),
                listens: ev::SHIELD_LOST | ev::MAGNETIZED,
                flags: flag::IMPROVES,
                // "After a friendly minion loses Divine Shield, give your minions +1/+1. After
                // you Magnetize, improve this."
                shown: Some(|_, sh| {
                    let k = sh.g() + sh.counter();
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Hostile Haggler: start of turn, reduce the cost of two random cards in the Tavern
        // by (1).
        (
            "PREVIEW_030",
            Script {
                start_of_turn: Some(|c, me| {
                    let Some(p) = c.owner[me.side] else { return };
                    let n = c.g.players[p].shop.len();
                    let k = (2 * me.g() as usize).min(n);
                    for i in c.g.rng.sample_indices(n, k) {
                        c.g.players[p].shop[i].discount += 1;
                    }
                }),
                ..E
            },
        ),
        // Imp-erial: Taunt, Resilient. Mission: once this is attacked 5 times, get a random
        // Golden Demon.
        (
            "PREVIEW_031",
            Script {
                on_event: Some(|c, me, e| {
                    if attacked(me, e) && mission(c, me, 1, 5) {
                        let tier = c.tier(me.side);
                        for _ in 0..me.g() {
                            if let Some(d) = c.random_minion(|d| {
                                d.races.intersects(Races::DEMON) && d.tier <= tier
                            }) {
                                give_golden(c, me.side, d);
                            }
                        }
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Land Upheaver: Deathrattle: give your Elementals +2/+2, improved by each Elemental
        // you played this game.
        (
            "PREVIEW_032",
            Script {
                deathrattle: Some(|c, me| {
                    let n = c
                        .player_ref(me.side)
                        .map_or(0, |p| p.stats.elementals_played);
                    let k = 2 * me.g() * (1 + n);
                    for t in friendly_of(c, me.side, Races::ELEMENTAL) {
                        c.buff(t, k, k);
                    }
                }),
                // "Deathrattle: Give your Elementals +2/+2."
                shown: Some(|c, sh| {
                    let n = c
                        .player_ref(sh.side)
                        .map_or(0, |p| p.stats.elementals_played);
                    let k = 2 * sh.g() * (1 + n);
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Light Generator: after a friendly minion loses Divine Shield, your Tavern spells give
        // an extra +1 Attack this game.
        (
            "PREVIEW_033",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::ShieldLost { side, .. } if *side == me.side) {
                        let g = me.g();
                        if let Some(p) = c.player(me.side) {
                            p.stats.spell_atk = p.stats.spell_atk.saturating_add(g);
                        }
                    }
                }),
                listens: ev::SHIELD_LOST,
                ..E
            },
        ),
        // Loti, Devilsaur Form: Mission: once this deals 60 damage, get a random Tier 7 minion.
        (
            "PREVIEW_034",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Damaged { amount, source, .. } = e
                        && *source == me.eid
                        && mission(c, me, *amount, 60)
                    {
                        for _ in 0..me.g() {
                            if let Some(m) = c.random_minion(|d| d.pools.tier7) {
                                c.give_card(me.side, m);
                            }
                        }
                    }
                }),
                listens: ev::DAMAGED,
                ..E
            },
        ),
        // Merciless Warden: Avenge (4): deal damage equal to this minion's Attack to the
        // highest-Health enemy minion.
        (
            "PREVIEW_035",
            Script {
                avenge: Some((4, 4, |c, me| {
                    for _ in 0..me.g() {
                        let Some(a) = c.minion(me.eid).map(|m| m.atk) else {
                            return;
                        };
                        let keyed: Vec<(EntityId, i64)> = c.boards[1 - me.side]
                            .iter()
                            .filter(|m| m.alive())
                            .map(|m| (m.eid, m.hp as i64))
                            .collect();
                        if let Some(t) = c.pick_max(keyed) {
                            c.damage(me.eid, t, a);
                        }
                    }
                })),
                ..E
            },
        ),
        // Nonchalant Napper: Resilient. Whenever this is attacked, get a random Tavern spell.
        (
            "PREVIEW_036",
            Script {
                on_event: Some(|c, me, e| {
                    if attacked(me, e) {
                        let tier = c.tier(me.side);
                        for _ in 0..me.g() {
                            if let Some(s) = c.random_spell(|d| d.tier <= tier) {
                                c.give_card(me.side, s);
                            }
                        }
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Obsessive Artisan: Mission: buy 5 cards to Discover a Tier 4 minion.
        (
            "PREVIEW_037",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Bought { side, .. } if *side == me.side)
                        && mission(c, me, 1, 5)
                    {
                        for _ in 0..me.g() {
                            c.discover_minion(me.side, me.card, 3, |d| d.tier == 4);
                        }
                    }
                }),
                listens: ev::BOUGHT,
                ..E
            },
        ),
        // Ominous Ooze: Battlecry and Deathrattle: get a Growing Ooze.
        (
            "PREVIEW_038",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, GROWING_OOZE, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, GROWING_OOZE, me.g() as usize)),
                ..E
            },
        ),
        // Ossifier: whenever you cast a spell on this, summon a 1/1 Skeleton (3 times per turn).
        (
            "PREVIEW_039",
            Script {
                on_event: Some(|c, me, e| {
                    if !aimed_at_me(c, me, e) {
                        return;
                    }
                    let Some(m) = c.minion_mut(me.eid) else {
                        return;
                    };
                    if m.counter >= 3 {
                        return;
                    }
                    m.counter += 1;
                    // Golden: two plain 1/1 Skeletons (report 11-25), not one Golden one.
                    summon_n(c, me, SKELETON, me.g() as usize, false);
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
        // Pain Promoter: has +1/+2 for each damage your hero has taken this game, wherever
        // this is (`engine::bonus_of`).
        ("PREVIEW_040", E),
        // Patrolling Gargoyle: Battlecry: get an Unholy Ritual.
        (
            "PREVIEW_041",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, UNHOLY_RITUAL, me.g() as usize)),
                ..E
            },
        ),
        // Patron Gatherer: Mission: fill your warband to give your minions +2/+1 permanently.
        (
            "PREVIEW_042",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Summoned { side, .. } if *side == me.side)
                        && c.board_full(me.side)
                        && mission(c, me, 1, 1)
                    {
                        for t in c.friendly(me.side) {
                            c.buff_perm(me.side, t, 2 * me.g(), me.g());
                        }
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Prototype Builder: once you have space each combat, summon an Ancestral Automaton
        // with this minion's Bonus Keywords.
        (
            "PREVIEW_043",
            Script {
                start_of_combat: Some(|c, me| {
                    let kws = c.minion(me.eid).map_or(Kw::NONE, |m| bonus_keywords(m.kw));
                    for _ in 0..me.g() {
                        let mut m = c.new_minion(me.side, cid(AUTOMATON));
                        m.give(kws);
                        c.when_space(me.side, SpaceReq::Minion(m));
                    }
                }),
                ..E
            },
        ),
        // Ribbiting Magician: Avenge (4): your Tavern spells give an extra +1/+2 this game.
        (
            "PREVIEW_044",
            Script {
                avenge: Some((4, 4, |c, me| {
                    let g = me.g();
                    if let Some(p) = c.player(me.side) {
                        p.stats.spell_atk = p.stats.spell_atk.saturating_add(g);
                        p.stats.spell_hp = p.stats.spell_hp.saturating_add(2 * g);
                    }
                })),
                ..E
            },
        ),
        // Ruthless Pursuer: when you sell this, Refresh the Tavern with two extra Bounties that
        // cost (1).
        (
            "PREVIEW_045",
            Script {
                on_sell: Some(|c, me| {
                    let Some(p) = c.owner[me.side] else { return };
                    c.refresh_shop(me.side);
                    for _ in 0..2 * me.g() {
                        if !c.shop_make_room(me.side) {
                            break;
                        }
                        let b = cid(BOUNTIES[c.g.rng.below(BOUNTIES.len())]);
                        let sid = c.g.alloc_eid();
                        let mut slot = crate::state::ShopSlot::new(sid, Item::spell(b));
                        slot.price = Some(1);
                        c.g.players[p].shop.push(slot);
                    }
                }),
                ..E
            },
        ),
        // Saronite Colossus: whenever you would summon an excess minion, give your
        // highest-Health minion +10/+10.
        (
            "PREVIEW_046",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::ExcessSummon { side } if *side == me.side) {
                        let keyed: Vec<(EntityId, i64)> = c.boards[me.side]
                            .iter()
                            .filter(|m| m.alive())
                            .map(|m| (m.eid, m.hp as i64))
                            .collect();
                        if let Some(t) = c.pick_max(keyed) {
                            c.buff(t, 10 * me.g(), 10 * me.g());
                        }
                    }
                }),
                listens: ev::EXCESS_SUMMON,
                ..E
            },
        ),
        // Scaled Sovereign: Activate (2): cast Dragonstorm. After you play a Dragon, refresh
        // this.
        (
            "PREVIEW_047",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        c.you_cast(me.side, cid(DRAGONSTORM), 0, 0, 0);
                    }
                })),
                on_event: Some(|c, me, e| {
                    if let Event::Played { side, eid, played } = e
                        && *side == me.side
                        && *eid != me.eid
                        && played.races.intersects(Races::DRAGON)
                        && let Some(m) = c.minion_mut(me.eid)
                    {
                        m.activations = 0;
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // Scaretaker: Activate (1): cast Unholy Ritual on another Undead.
        (
            "PREVIEW_048",
            Script {
                activate: Some((
                    1,
                    TargetSpec::FriendlyRaceOther(Races::UNDEAD),
                    |c, me, t| {
                        for _ in 0..me.g() {
                            c.you_cast(me.side, cid(UNHOLY_RITUAL), 0, t, 0);
                        }
                    },
                )),
                ..E
            },
        ),
        // Shackled Shade: whenever a friendly Deathrattle minion dies, your Undead have +2
        // Attack this game (any Deathrattle it had when it died, gained ones included).
        (
            "PREVIEW_049",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Died {
                        side, eid, card, ..
                    } = e
                        && *side == me.side
                        && died_with_deathrattle(c, *side, *eid, *card)
                    {
                        let k = 2 * me.g();
                        c.bump_player_stat(me.side, |st| {
                            st.undead_atk = st.undead_atk.saturating_add(k)
                        });
                    }
                }),
                listens: ev::DIED,
                ..E
            },
        ),
        // Shambling Shadowfiend: Activate (0): discard a card and its neighbors; gain 1 Gold
        // for each discarded.
        (
            "PREVIEW_050",
            Script {
                activate: Some((0, TargetSpec::Hand, |c, me, t| {
                    let hids: Vec<EntityId> = c
                        .player_ref(me.side)
                        .and_then(|p| {
                            let i = p.hand.iter().position(|h| h.hid == t)?;
                            let lo = i.saturating_sub(1);
                            let hi = (i + 1).min(p.hand.len() - 1);
                            Some(p.hand[lo..=hi].iter().map(|h| h.hid).collect())
                        })
                        .unwrap_or_default();
                    let mut n = 0;
                    for h in hids {
                        if crate::recruit::discard_card(c, me.side, h).is_some() {
                            n += 1;
                        }
                    }
                    c.gain_gold(me.side, n * me.g());
                })),
                ..E
            },
        ),
        // Sickly Ooze: Rally: get a Growing Ooze (golden: 2).
        (
            "PREVIEW_051",
            Script {
                rally: Some(|c, me, _| give_n(c, me.side, GROWING_OOZE, me.g() as usize)),
                ..E
            },
        ),
        // Squirky: Activate (0): choose a Tavern spell in your hand that gives stats; it gives
        // an extra +3/+3 (any Tavern spell can be chosen; the extra applies to its stat buffs:
        // `PlayerStats::spell_card_extra`, read by `Ctx::spell_extra` while it resolves).
        (
            "PREVIEW_052",
            Script {
                activate: Some((0, TargetSpec::Hand, |c, me, t| {
                    let g = me.g();
                    let Some(p) = c.player(me.side) else { return };
                    let tavern = p.hand.iter().any(|h| {
                        h.hid == t
                            && matches!(h.item, Item::Spell { card, data }
                                if is_tavern_spell_instance(card, data))
                    });
                    if tavern {
                        p.stats.spell_card_extra.push((t, 3 * g, 3 * g));
                    }
                })),
                ..E
            },
        ),
        // Surging Sanctifier: after you cast a spell on this, cast Sanctify.
        (
            "PREVIEW_053",
            Script {
                on_event: Some(|c, me, e| {
                    if aimed_at_me(c, me, e) {
                        for _ in 0..me.g() {
                            c.you_cast(me.side, cid(SANCTIFY), 0, 0, 0);
                        }
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Tainted Tormentor: whenever you summon an Aberration, give it +3 Attack, improved by
        // each card you've discarded this game.
        (
            "PREVIEW_054",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Summoned { side, eid } = e else {
                        return;
                    };
                    if *side == me.side
                        && *eid != me.eid
                        && c.minion(*eid).is_some_and(|m| m.is(Races::ABERRATION))
                    {
                        let n = c.player_ref(me.side).map_or(0, |p| p.stats.cards_discarded);
                        c.buff(*eid, 3 * me.g() * (1 + n), 0);
                    }
                }),
                listens: ev::SUMMONED,
                // "Whenever you summon an Aberration, give it +3 Attack."
                shown: Some(|c, sh| {
                    let n = c.player_ref(sh.side).map_or(0, |p| p.stats.cards_discarded);
                    vec![3 * sh.g() * (1 + n)]
                }),
                ..E
            },
        ),
        // Temple Keeper: Activate (0): give another minion 2 random Bonus Keywords until next
        // turn.
        (
            "PREVIEW_055",
            Script {
                activate: Some((0, TargetSpec::FriendlyOther, |c, me, t| {
                    for _ in 0..2 * me.g() {
                        random_bonus_keyword_temp(c, t);
                    }
                })),
                ..E
            },
        ),
        // Tenacious Thorn-witch: Mission: once 8 spells are cast on this, your Blood Gems give
        // +2/+3 more this game. Every Blood Gem played on it counts, also one another minion
        // plays (user 12-04); a Blood Gem cast from the hand counts once, as the gem.
        (
            "PREVIEW_056",
            Script {
                on_event: Some(|c, me, e| {
                    let counts = match e {
                        Event::GemPlayed { side, target } => *side == me.side && *target == me.eid,
                        Event::SpellCast { side, target, card, .. } => {
                            *side == me.side && *target == me.eid && !is_blood_gem(*card)
                        }
                        _ => false,
                    };
                    if counts && mission(c, me, 1, 8) {
                        gem_bonus(c, me.side, 2 * me.g(), 3 * me.g());
                    }
                }),
                listens: ev::SPELL_CAST | ev::GEM_PLAYED,
                ..E
            },
        ),
        // Thunder Knight: when you sell this, get a Command the Elements.
        (
            "PREVIEW_057",
            Script {
                on_sell: Some(|c, me| give_n(c, me.side, COMMAND, me.g() as usize)),
                ..E
            },
        ),
        // Timeless Mount: Deathrattle and Rally: get an Echoing Roar.
        (
            "PREVIEW_058",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, ECHOING_ROAR, me.g() as usize)),
                rally: Some(|c, me, _| give_n(c, me.side, ECHOING_ROAR, me.g() as usize)),
                ..E
            },
        ),
        // Tsunami Surfer: end of turn, get a random Elemental Invocation.
        (
            "PREVIEW_059",
            Script {
                end_of_turn: Some(|c, me| random_invocations(c, me.side, me.g())),
                ..E
            },
        ),
        // Twilight Traverser: end of turn, get a random Chromadrake.
        (
            "PREVIEW_060",
            Script {
                end_of_turn: Some(|c, me| give_random_of(c, me.side, &CHROMADRAKES, me.g())),
                ..E
            },
        ),
        // U'cha the Mighty: Deathrattle: summon a 2/2 Monkey, improved (by the base) by each
        // Tavern spell you've cast this game.
        (
            "PREVIEW_061",
            Script {
                deathrattle: Some(|c, me| {
                    let n = c
                        .player_ref(me.side)
                        .map_or(0, |p| p.stats.tavern_spells_cast);
                    let card = if me.golden {
                        db().golden_of(cid(MONKEY))
                    } else {
                        cid(MONKEY)
                    };
                    let pos = summon_pos(c, me);
                    for e in c.summon_card(me.side, pos, card, 1) {
                        c.buff(e, 2 * me.g() * n, 2 * me.g() * n);
                    }
                }),
                // "Deathrattle: Summon a 2/2 Monkey." The golden text prints 2/2 too: the
                // printed numbers, improved.
                shown: Some(|c, sh| {
                    let n = c
                        .player_ref(sh.side)
                        .map_or(0, |p| p.stats.tavern_spells_cast);
                    let k = 2 * (1 + n);
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Underrot Infestor: Deathrattle: summon two 1/1 Tentacles; give them this minion's
        // Attack.
        (
            "PREVIEW_062",
            Script {
                deathrattle: Some(|c, me| {
                    let atk = c
                        .deathrattle_stats(me.side, me.eid)
                        .map(|s| s.0)
                        .or_else(|| c.minion(me.eid).map(|m| m.atk))
                        .unwrap_or(0);
                    let card = if me.golden {
                        db().golden_of(cid(TENTACLE))
                    } else {
                        cid(TENTACLE)
                    };
                    let pos = summon_pos(c, me);
                    for e in c.summon_card(me.side, pos, card, 2) {
                        c.buff(e, atk, 0);
                    }
                }),
                ..E
            },
        ),
        // Vindictive Preacher: Avenge (3): give your Deity +7/+7.
        (
            "PREVIEW_063",
            Script {
                avenge: Some((3, 3, |c, me| buff_deity(c, me.side, 7 * me.g(), 7 * me.g()))),
                ..E
            },
        ),
        // Voidtouched Geopriestess: whenever a friendly minion gains a Bonus Keyword, this
        // casts 2 Blood Gems on all your minions.
        (
            "PREVIEW_064",
            Script {
                on_event: Some(|c, me, e| {
                    if gained_keyword(me, e) {
                        for t in c.friendly(me.side) {
                            gems_on(c, me.side, t, 2 * me.g());
                        }
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                ..E
            },
        ),
        // Wave Watcher: end of turn, give your Elementals +3/+3; repeat for each different
        // Bonus Keyword in your warband.
        (
            "PREVIEW_065",
            Script {
                end_of_turn: Some(|c, me| {
                    for _ in 0..1 + distinct_bonus_keywords(c, me.side) {
                        for t in friendly_of(c, me.side, Races::ELEMENTAL) {
                            c.buff(t, 3 * me.g(), 3 * me.g());
                        }
                    }
                }),
                ..E
            },
        ),
        // Young Mukla: Battlecry: get 2 Tavern Dish Bananas.
        (
            "PREVIEW_066",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, BANANA, 2 * me.g() as usize)),
                ..E
            },
        ),
    ]
}

fn new_spells() -> Vec<(&'static str, Script)> {
    vec![
        // Command the Elements: get all 4 Elemental Invocations.
        (
            COMMAND,
            Script {
                spell: Some(|c, me, _| {
                    for id in INVOCATIONS {
                        give_n(c, me.side, id, 1);
                    }
                }),
                ..E
            },
        ),
        // Dragonstorm: give your Dragons "At the end of your turn, gain +2/+2" (the spell is
        // attached as that enchantment). A stat spell: the Tavern-spell bonus at the cast adds to
        // the +2/+2 (user 11-24), kept in the attachment's data (`dragonstorm_pack`).
        (
            DRAGONSTORM,
            Script {
                spell: Some(|c, me, _| {
                    let (ea, eh) = c.spell_extra(me.side);
                    let data = dragonstorm_pack(ea, eh);
                    for t in friendly_of(c, me.side, Races::DRAGON) {
                        if let Some(m) = c.minion_mut(t) {
                            m.attach(me.card, data);
                        }
                    }
                }),
                end_of_turn: Some(|c, me| {
                    let (ea, eh) = dragonstorm_unpack(me.data);
                    c.buff(me.eid, 2i32.saturating_add(ea), 2i32.saturating_add(eh));
                }),
                // "Give your Dragons "At the end of your turn, gain +2/+2."": in the hand or the
                // Tavern the bonus it would add now.
                shown: Some(|c, sh| shown_spell_stats(c, sh, 2, 2)),
                ..E
            },
        ),
        // Goldrinn's Blessing: your Beasts have +1/+1 this game, wherever they are (a Tavern
        // spell with numbers: the Tavern-spell bonus adds to it, as for Butchering).
        (
            BLESSING,
            Script {
                spell: Some(|c, me, _| {
                    let (ea, eh) = c.spell_extra(me.side);
                    c.bump_player_stat(me.side, |st| {
                        st.beast_atk = st.beast_atk.saturating_add(ea.saturating_add(1));
                        st.beast_hp = st.beast_hp.saturating_add(eh.saturating_add(1));
                    });
                }),
                ..E
            },
        ),
        // Invocation of Air: +5/+5; an Elemental also gets Windfury until next turn.
        (
            "PREVIEW_070",
            Script {
                spell: Some(|c, me, t| invocation(c, me, t, 5, Kw::WINDFURY)),
                spell_target: TargetSpec::Friendly,
                ..E
            },
        ),
        // Invocation of Earth: +3/+3; an Elemental also gets Taunt until next turn.
        (
            "PREVIEW_071",
            Script {
                spell: Some(|c, me, t| invocation(c, me, t, 3, Kw::TAUNT)),
                spell_target: TargetSpec::Friendly,
                ..E
            },
        ),
        // Invocation of Fire: +4/+4; an Elemental also gets Reborn until next turn.
        (
            "PREVIEW_072",
            Script {
                spell: Some(|c, me, t| invocation(c, me, t, 4, Kw::REBORN)),
                spell_target: TargetSpec::Friendly,
                ..E
            },
        ),
        // Invocation of Water: +6/+6; an Elemental also gets Divine Shield until next turn.
        (
            "PREVIEW_073",
            Script {
                spell: Some(|c, me, t| invocation(c, me, t, 6, Kw::DIVINE_SHIELD)),
                spell_target: TargetSpec::Friendly,
                ..E
            },
        ),
        // Tumultuous Growth: choose a minion; cast 2 random Tavern spells (targeting it if
        // possible).
        (
            "PREVIEW_074",
            Script {
                spell: Some(|c, me, t| {
                    let tier = c.tier(me.side);
                    let own = db().normal_of(me.card);
                    for _ in 0..2 {
                        if let Some(s) = c.random_spell(|d| d.tier <= tier && d.cid != own) {
                            cast_preferring(c, me.side, s, 0, t);
                        }
                    }
                }),
                spell_target: TargetSpec::Friendly,
                ..E
            },
        ),
        // Unholy Ritual: give an Undead "Deathrattle: Summon two 1/1 Skeletons" (the spell is
        // the gained Deathrattle).
        (
            UNHOLY_RITUAL,
            Script {
                spell: Some(|c, me, t| {
                    if let Some(m) = c.find_any_mut(t)
                        && m.is(Races::UNDEAD)
                    {
                        m.gained_dr.push(me.card);
                    }
                }),
                spell_target: TargetSpec::FriendlyRace(Races::UNDEAD),
                deathrattle: Some(|c, me| summon_n(c, me, SKELETON, 2, false)),
                ..E
            },
        ),
        // Echoing Roar (returning, 37.2: 2 Gold, +3/+3): give a friendly minion "At the end of
        // your turn, gain +3/+3" (the spell is attached as that enchantment). The Tavern spell
        // bonus at cast is added and kept (user 11-25: "吃打出的时候的法强"): packed in the
        // attachment data, attack in the low 16 bits, health in the high 15.
        (
            ECHOING_ROAR,
            Script {
                spell: Some(|c, me, t| {
                    let (a, h) = if is_tavern_spell_instance(me.card, me.data) {
                        c.spell_extra(me.side)
                    } else {
                        (0, 0)
                    };
                    let data = a.clamp(0, 0xFFFF) | (h.clamp(0, 0x7FFF) << 16);
                    if let Some(m) = c.minion_mut(t) {
                        m.attach(me.card, data);
                    }
                }),
                spell_target: TargetSpec::Friendly,
                end_of_turn: Some(|c, me| {
                    let (a, h) = (me.data & 0xFFFF, me.data >> 16);
                    c.buff(me.eid, 3 + a, 3 + h)
                }),
                ..E
            },
        ),
        // Sanctify (returning, 37.2: Tier 4, +4 Attack): give your minions with Divine Shield
        // +4 Attack.
        (
            SANCTIFY,
            Script {
                spell: Some(|c, me, _| {
                    for t in c.friendly_where(me.side, |m| m.has(Kw::DIVINE_SHIELD)) {
                        spell_buff(c, me, t, 4, 0);
                    }
                }),
                ..E
            },
        ),
    ]
}
