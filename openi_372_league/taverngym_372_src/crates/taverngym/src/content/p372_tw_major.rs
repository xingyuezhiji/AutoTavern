//! Patch 37.2 package "tw-major": cards new to the Major Timewarp (PREVIEW_201..244).
//! Shared helpers: `super::preview` (mission, give_golden, cast_preferring, ...).
//!
//! Golden texts are not published: "double the number" (`me.g()`) on the effect's amount; a
//! threshold or a per-turn limit stays as printed unless the effect has no amount to double
//! (then the limit doubles). Open readings are listed in the 37.2 notes ("待定问题").

use super::preview::*;
use super::*;

const AMALGADON: &str = "PREVIEW_201";
const BALL: &str = "PREVIEW_202";
const BUBBLEBOT: &str = "PREVIEW_204";
const CAGE_GNAWER: &str = "PREVIEW_205";
const CLUNKER: &str = "PREVIEW_206";
const CONCIERGE: &str = "PREVIEW_207";
const CONVERTER: &str = "PREVIEW_208";
const DELIVERER: &str = "PREVIEW_209";
const ENDURER: &str = "PREVIEW_210";
const ENGINEER: &str = "PREVIEW_211";
const EYE: &str = "PREVIEW_212";
const FLAT_TUSK: &str = "PREVIEW_213";
const FUEL: &str = "PREVIEW_214";
const FUTURE_FIGHTER: &str = "PREVIEW_215";
const GEM_SMUGGLER: &str = "PREVIEW_216";
const HARDLIGHT: &str = "PREVIEW_217";
const HUHURAN: &str = "PREVIEW_218";
const KTHIR: &str = "PREVIEW_219";
const LOOTER: &str = "PREVIEW_220";
const MECHEREL: &str = "PREVIEW_221";
const MIRROR_MAGE: &str = "PREVIEW_222";
const MOSHER: &str = "PREVIEW_223";
const MOUNT: &str = "PREVIEW_224";
const MUROZOND: &str = "PREVIEW_225";
const NETHER: &str = "PREVIEW_226";
const NIGHTMARE: &str = "PREVIEW_227";
const PHALANX: &str = "PREVIEW_228";
const REPLICATOR: &str = "PREVIEW_229";
const RITE: &str = "PREVIEW_230";
const SABERCAT: &str = "PREVIEW_231";
const SANCTIFIER: &str = "PREVIEW_232";
const SERGEANT: &str = "PREVIEW_233";
const SLINGER: &str = "PREVIEW_234";
const SPAWN: &str = "PREVIEW_235";
const STORY: &str = "PREVIEW_236";
const SWEET_TOOTH: &str = "PREVIEW_237";
const TERRORGUARD: &str = "PREVIEW_238";
const THUNDER_KNIGHT: &str = "PREVIEW_239";
const TICKATUS: &str = "PREVIEW_240";
const TOUR_GROUP: &str = "PREVIEW_241";
const VOIDPRIEST: &str = "PREVIEW_242";
const WALLOW: &str = "PREVIEW_243";
const WISDOMBALL: &str = "PREVIEW_244";

const PLANT: &str = "UNG_999t2t1";
const CORRUPTED_COIN: &str = "BG36_303";

/// Tavern spells that give stats (Timewarped Concierge): the hsdata tag-4254 list of
/// `buddies_c::STAT_SPELLS` plus the 37.2 spells whose text gives stats (an assumption for the
/// 37.2 additions: no tag data yet).
const STAT_SPELLS: [&str; 39] = [
    "BG28_168",
    "BG28_169",
    "BG28_503",
    "BG28_520",
    "BG28_825",
    "BG28_838",
    "BG28_845",
    "BG28_886",
    "BG28_888",
    "BG28_897",
    "BG28_966",
    "BG31_880",
    "BG31_881",
    "BG31_886",
    "BG32_337",
    "BG33_811",
    "BG33_812",
    "BG33_813",
    "BG34_272",
    "BG34_444",
    "BG34_990",
    "BG35_912",
    "BG35_951",
    "BG36_246",
    "BG36_301t",
    "BG36_371",
    "BG36_624",
    "BG36_883",
    "EBG_Spell_032",
    // 37.2: Goldrinn's Blessing, the four Elemental Invocations, Echoing Roar, Sanctify,
    // Dragonstorm, Deepwater Clan, Pointy Arrow.
    "PREVIEW_069",
    "PREVIEW_070",
    "PREVIEW_071",
    "PREVIEW_072",
    "PREVIEW_073",
    "BG28_814",
    "BG33_817",
    "PREVIEW_068",
    "BG35_149",
    "EBG_Spell_014",
];

// ---------------------------------------------------------------------------- engine hooks

/// Discovers whose picks carry a Dark Gift that is put on with its on-gain effect
/// (`Ctx::take_discover_pick`): Timewarped Fuel, Timewarped Wallow, and the Minor Timewarp's
/// Timewarped Telescope and Timewarped Sr. Scout (a pick without it kept the gift but not its
/// keywords: Harpy's Talons gave no Divine Shield nor Windfury, report 11-25).
pub fn gift_source(source: CardId) -> bool {
    let n = db().normal_of(source);
    n == cid(FUEL) || n == cid(WALLOW) || n == cid("PREVIEW_134") || n == cid("PREVIEW_133")
}

/// Timewarped Concierge: "Tavern spells that give stats cost (1) less" (golden: (2)).
pub fn concierge_discount(pl: &crate::state::Player, card: CardId) -> i32 {
    let id = db().get(db().normal_of(card)).id.as_str();
    if !STAT_SPELLS.contains(&id) {
        return 0;
    }
    aura(pl, CONCIERGE)
}

/// Timewarped Future Fighter: "Battlecry minions cost (1) less" (golden: (2)).
pub fn future_fighter_discount(pl: &crate::state::Player) -> i32 {
    aura(pl, FUTURE_FIGHTER)
}

/// Sum of 1 (normal) / 2 (golden) over the warband's copies of `id`.
fn aura(pl: &crate::state::Player, id: &str) -> i32 {
    let card = cid(id);
    pl.board
        .iter()
        .filter(|m| db().normal_of(m.card) == card)
        .map(|m| if m.golden { 2 } else { 1 })
        .sum()
}

/// Timewarped Hardlight: "After a friendly Divine Shield prevents damage, gain that much
/// Attack" (golden: twice that much). Called by `Ctx::damage` when a shield absorbs a hit.
pub fn shield_prevented(c: &mut Ctx, side: Side, amount: i32) {
    if amount <= 0 {
        return;
    }
    // Hot path (every absorbed hit): the id is resolved once.
    static ID: std::sync::OnceLock<CardId> = std::sync::OnceLock::new();
    let card = *ID.get_or_init(|| cid(HARDLIGHT));
    let lights: Vec<(EntityId, i32)> = c.boards[side]
        .iter()
        .filter(|m| m.alive() && db().normal_of(m.card) == card)
        .map(|m| (m.eid, if m.golden { 2 } else { 1 }))
        .collect();
    for (e, g) in lights {
        let prev = c.src.replace(card);
        c.buff(e, amount.saturating_mul(g), 0);
        c.src = prev;
    }
}

/// Timewarped Wisdomball: "Your Refreshes this turn will occasionally be helpful": every Refresh
/// button press this turn is helpful (user 11-26), until the turn ends. Called by
/// `helpful::take_source`.
pub fn wisdomball_helpful(c: &mut Ctx, side: Side) -> bool {
    c.turn_data(side, cid(WISDOMBALL)) > 0
}

// ---------------------------------------------------------------------------- helpers

fn counter_of(c: &Ctx, me: Me) -> i32 {
    c.minion(me.eid)
        .map(|m| m.counter)
        .or_else(|| c.dead_record(me.side, me.eid).map(|d| d.counter))
        .unwrap_or(0)
}

/// Pool minions of the lobby with copies left that match `f`.
fn pool_where(c: &Ctx, f: impl Fn(&crate::cards::CardDef) -> bool) -> Vec<CardId> {
    // Never the minion doing the discovering.
    let own = c.generating_minion();
    c.g.universe
        .iter()
        .copied()
        .filter(|x| Some(*x) != own && c.g.pool.get(*x) > 0 && f(db().get(*x)))
        .collect()
}

/// Discover (3 options) one of `cands`, each carrying a different fitting Dark Gift.
fn discover_gifted(c: &mut Ctx, side: Side, source: CardId, cands: Vec<CardId>) {
    let turn = c.g.turn;
    let cands: Vec<CardId> = cands
        .into_iter()
        .filter(|x| crate::recruit::gift_discoverable(db().get(*x), turn))
        .collect();
    let gifts = super::gifts::window_gifts(c);
    let options = super::gifts::gifted_options(c, side, &cands, 3, &gifts, Races::NONE, false);
    c.offer_discover(side, source, options);
}

/// "Tier N or above": up to Tier 6, Tier 7 only in a Tier 7 Tavern.
fn tier_cap(c: &Ctx, side: Side) -> u8 {
    if c.tier(side) >= 7 { 7 } else { 6 }
}

fn timewarped(card: CardId) -> bool {
    let d = db().get(db().normal_of(card));
    d.pools.timewarp || d.name.starts_with("Timewarped")
}

/// Replace the Tavern's minions of Tier `max` or lower with random Bounties.
fn loot_tavern(c: &mut Ctx, side: Side, max: u8) {
    let Some(p) = c.owner[side] else { return };
    let n = c.g.players[p].shop.len();
    for i in 0..n {
        let low = c.g.players[p].shop[i]
            .item
            .as_minion()
            .is_some_and(|m| m.tier <= max);
        if !low {
            continue;
        }
        let b = cid(BOUNTIES[c.g.rng.below(BOUNTIES.len())]);
        let sid = c.g.alloc_eid();
        let slot = &mut c.g.players[p].shop[i];
        let old = std::mem::replace(&mut slot.item, Item::spell(b));
        slot.sid = sid;
        slot.price = None;
        if let Item::Minion(m) = old {
            c.g.pool.return_minion(&m);
        }
    }
}

/// The highest "Tier N and below" of the warband's Looters (golden: Tier 4).
fn looter_max(c: &Ctx, side: Side) -> Option<u8> {
    let card = cid(LOOTER);
    c.boards[side]
        .iter()
        .filter(|m| db().normal_of(m.card) == card)
        .map(|m| if m.golden { 4 } else { 2 })
        .max()
}

/// The host of a Deathrattle: the living minion (triggered without a death) or its death
/// record.
fn host_card(c: &Ctx, me: Me) -> Option<CardId> {
    c.minion(me.eid)
        .map(|m| m.card)
        .or_else(|| c.dead_record(me.side, me.eid).map(|d| d.card))
}

fn smuggle(c: &mut Ctx, me: Me) {
    for t in c.friendly_where(me.side, |m| m.eid != me.eid) {
        gems_on(c, me.side, t, 2 * me.g());
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    let mut v = minions_a();
    v.extend(minions_b());
    v.extend(spells());
    v
}

fn minions_a() -> Vec<(&'static str, Script)> {
    vec![
        // Timewarped Amalgadon: Divine Shield, Taunt, Windfury, Venomous. Deathrattle: summon
        // two (golden: four) 1/1 Plants.
        (
            AMALGADON,
            Script {
                deathrattle: Some(|c, me| summon_n(c, me, PLANT, 2 * me.g() as usize, false)),
                ..E
            },
        ),
        // Timewarped Ball of Minions: Activate (3): give a different friendly minion this
        // minion's stats (its current Attack and Health; golden: twice).
        (
            BALL,
            Script {
                activate: Some((3, TargetSpec::FriendlyOther, |c, me, t| {
                    let Some((a, h)) = c.minion(me.eid).map(|m| (m.atk, m.hp)) else {
                        return;
                    };
                    c.buff(t, a.saturating_mul(me.g()), h.saturating_mul(me.g()));
                })),
                ..E
            },
        ),
        // Timewarped Bronze Gatekeeper: Magnetic, Resilient (keywords only).
        ("PREVIEW_203", E),
        // Timewarped Bubblebot: Start of Combat: give adjacent minions Divine Shield; one that
        // already has it takes 2 (golden: 4) more hits to break.
        (
            BUBBLEBOT,
            Script {
                start_of_combat: Some(|c, me| {
                    let extra = (2 * me.g()) as u8;
                    for t in c.neighbors(me.eid) {
                        let had = c.minion(t).is_some_and(|m| m.has(Kw::DIVINE_SHIELD));
                        if had {
                            if let Some(m) = c.minion_mut(t) {
                                m.shield_hits = m.shield_hits.saturating_add(extra);
                            }
                        } else {
                            c.give_kw(t, Kw::DIVINE_SHIELD);
                        }
                    }
                }),
                ..E
            },
        ),
        // Timewarped Cage Gnawer: whenever another friendly Beast attacks, cast Goldrinn's
        // Blessing (golden: twice).
        (
            CAGE_GNAWER,
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Attacks { attacker, .. } = e else {
                        return;
                    };
                    if *attacker == me.eid
                        || !c.boards[me.side]
                            .iter()
                            .any(|m| m.eid == *attacker && m.is(Races::BEAST))
                    {
                        return;
                    }
                    for _ in 0..me.g() {
                        c.you_cast(me.side, cid(BLESSING), 0, 0, 0);
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Timewarped Clunker: Activate (2): Discover 3 (golden: 6) Magnetic Mechs -- three
        // Discovers (as Timewarped On the House), of your Tier or lower.
        (
            CLUNKER,
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    let tier = c.tier(me.side);
                    for _ in 0..3 * me.g() {
                        c.discover_minion(me.side, me.card, 3, |d| {
                            d.kw.has(Kw::MAGNETIC)
                                && d.races.intersects(Races::MECH)
                                && d.tier <= tier
                        });
                    }
                })),
                ..E
            },
        ),
        // Timewarped Concierge: Tavern spells that give stats cost (1) (golden: (2)) less
        // (`Game::spell_price`, `concierge_discount`).
        (CONCIERGE, E),
        // Timewarped Converter: Deathrattle: give your Deity +4/+4 (golden: +8/+8), improved (by
        // the base) by each card you've discarded this game.
        (
            CONVERTER,
            Script {
                deathrattle: Some(|c, me| {
                    let n = c.player_ref(me.side).map_or(0, |p| p.stats.cards_discarded);
                    let k = 4 * me.g() * (1 + n);
                    buff_deity(c, me.side, k, k);
                }),
                shown: Some(|c, sh| {
                    let n = c.player_ref(sh.side).map_or(0, |p| p.stats.cards_discarded);
                    let k = 4 * sh.g() * (1 + n);
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Timewarped Deliverer: Activate (2): Discover a Golden Tier 4 minion (golden: two
        // Discovers). The pick gives its Triple Reward like any Golden minion.
        (
            DELIVERER,
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let mut options =
                            c.minion_options(me.side, 3, |d| d.tier == 4 && d.golden.is_some());
                        for o in options.iter_mut() {
                            if let Item::Minion(m) = o {
                                make_golden(m);
                            }
                        }
                        c.offer_discover(me.side, me.card, options);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Endurer: after you play a Blood Gem on a minion, give it Resilient until
        // next turn; 3 times per turn (golden: 6). Counter = uses this turn.
        (
            ENDURER,
            Script {
                on_event: Some(|c, me, e| {
                    let Event::GemPlayed { side, target } = e else {
                        return;
                    };
                    // Only the Blood Gem card played from your hand (as Ruby Tusk): gems that
                    // minions, Hero Powers or other spells play do not count, also those cast
                    // while the hand gem resolves (Voidtouched Geopriestess, report 11-28). A
                    // minion that already has this Resilient takes no charge.
                    if *side != me.side
                        || !c.cast_from_hand
                        || *target != c.cast_target
                        || c.cast_card != Some(cid("BG20_GEM"))
                        || c
                            .find_any(*target)
                            .is_none_or(|t| t.temp_kw.has(Kw::RESILIENT))
                    {
                        return;
                    }
                    let Some(m) = c.minion_mut(me.eid) else {
                        return;
                    };
                    if m.counter >= 3 * me.g() {
                        return;
                    }
                    m.counter += 1;
                    c.give_kw_temp(*target, Kw::RESILIENT);
                }),
                listens: ev::GEM_PLAYED,
                start_of_turn: Some(|c, me| {
                    if let Some(m) = c.minion_mut(me.eid) {
                        m.counter = 0;
                    }
                }),
                flags: flag::TURN_USES,
                ..E
            },
        ),
        // Timewarped Engineer: Activate (3): trigger all friendly (minion) end of turn effects
        // (golden: twice). Drakkari-style multipliers apply as at the end of the turn.
        (
            ENGINEER,
            Script {
                activate: Some((3, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let mult = c.end_of_turn_mult(me.side);
                        c.run_board_hook(me.side, |s| s.end_of_turn, mult, "Timewarped Engineer");
                        c.resolve_deaths();
                    }
                })),
                ..E
            },
        ),
        // Timewarped Eye of Go'rath: Start of Combat: gain the stats of your Deity (golden:
        // twice) -- an awakened Deity on the board, else the Deity's current stats.
        (
            EYE,
            Script {
                start_of_combat: Some(|c, me| {
                    let e = c.cs[me.side].deity_eid;
                    let stats = if e != 0 && c.on_board(e) {
                        c.minion(e).map(|m| (m.atk, m.hp))
                    } else {
                        c.player_ref(me.side)
                            .and_then(|p| p.deity.as_ref())
                            .map(|d| (d.atk, d.hp))
                    };
                    if let Some((a, h)) = stats {
                        c.buff(me.eid, a.saturating_mul(me.g()), h.saturating_mul(me.g()));
                    }
                }),
                ..E
            },
        ),
        // Timewarped Flat Tusk: whenever you spend 5 Gold, this casts a Blood Gem (golden: two)
        // on all your Quilboar (counter = Gold toward the next 5).
        (
            FLAT_TUSK,
            Script {
                on_event: Some(|c, me, e| {
                    gold_counter(c, me, e, 5, |c, me| {
                        for t in friendly_of(c, me.side, Races::QUILBOAR) {
                            gems_on(c, me.side, t, me.g());
                        }
                    })
                }),
                listens: ev::GOLD_SPENT,
                // "Whenever you spend 5 Gold, this casts a Blood Gem on all your Quilboar.
                // (5 left!)"
                shown: Some(|_, sh| vec![5, 5 - sh.counter()]),
                ..E
            },
        ),
        // Timewarped Future Fighter: Battlecry minions cost (1) (golden: (2)) less
        // (`Game::slot_price`, `future_fighter_discount`).
        (FUTURE_FIGHTER, E),
        // Timewarped Gem Smuggler: Battlecry and Activate (0): this plays 2 (golden: 4) Blood
        // Gems on all your other minions.
        (
            GEM_SMUGGLER,
            Script {
                battlecry: Some(|c, me, _| smuggle(c, me)),
                activate: Some((0, TargetSpec::None, |c, me, _| smuggle(c, me))),
                ..E
            },
        ),
        // Timewarped Hardlight: Divine Shield. After a friendly Divine Shield prevents damage,
        // gain that much Attack (`shield_prevented`, called from `Ctx::damage`).
        (HARDLIGHT, E),
        // Timewarped Huhuran: whenever you play a Deathrattle or Rally minion, trigger its
        // Deathrattles and Rallies (golden: twice).
        (
            HUHURAN,
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Played { side, eid, .. } = e else {
                        return;
                    };
                    if *side != me.side || *eid == me.eid {
                        return;
                    }
                    let Some(m) = c.minion(*eid) else { return };
                    let dr = crate::script::minion_has(m, crate::script::Hook::Deathrattle);
                    let rally = crate::script::minion_has(m, crate::script::Hook::Rally);
                    if !dr && !rally {
                        return;
                    }
                    let eid = *eid;
                    for _ in 0..me.g() {
                        if dr && c.on_board(eid) {
                            c.trigger_deathrattles(me.side, eid);
                        }
                        if rally && c.on_board(eid) {
                            c.trigger_rally(me.side, eid, 0);
                        }
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // Timewarped K'Thir: Activate (0): discard all cards in your hand; give your minions
        // +5/+5 (golden: +10/+10) for each card discarded.
        (
            KTHIR,
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    let hids: Vec<EntityId> = c
                        .player_ref(me.side)
                        .map(|p| p.hand.iter().map(|h| h.hid).collect())
                        .unwrap_or_default();
                    let mut n = 0;
                    for h in hids {
                        if crate::recruit::discard_card(c, me.side, h).is_some() {
                            n += 1;
                        }
                    }
                    let k = 5 * me.g() * n;
                    if k > 0 {
                        for t in c.friendly(me.side) {
                            c.buff(t, k, k);
                        }
                    }
                })),
                ..E
            },
        ),
        // Timewarped Looter: minions in the Tavern from Tier 2 (golden: 4) and below are
        // replaced by random Bounties -- after every Refresh and when this enters the warband
        // in the Tavern.
        (
            LOOTER,
            Script {
                on_fill_shop: Some(|c, me| {
                    if let Some(max) = looter_max(c, me.side) {
                        loot_tavern(c, me.side, max);
                    }
                }),
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Summoned { side, eid } if *side == me.side && *eid == me.eid)
                        && !c.combat
                    {
                        loot_tavern(c, me.side, (2 * me.g()) as u8);
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Timewarped Mecherel: Divine Shield. After a different friendly minion loses Divine
        // Shield, gain Divine Shield (same for the golden).
        (
            MECHEREL,
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::ShieldLost { side, eid } = e
                        && *side == me.side
                        && *eid != me.eid
                        && c.minion(me.eid)
                            .is_some_and(|m| m.alive() && !m.has(Kw::DIVINE_SHIELD))
                    {
                        c.give_kw(me.eid, Kw::DIVINE_SHIELD);
                    }
                }),
                listens: ev::SHIELD_LOST,
                ..E
            },
        ),
        // Timewarped Mirror Mage: Activate (0): get a plain copy (golden: two) of a random
        // friendly minion, except Timewarped minions.
        (
            MIRROR_MAGE,
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let cards: Vec<CardId> = c.boards[me.side]
                            .iter()
                            .filter(|m| !timewarped(m.card))
                            .map(|m| db().normal_of(m.card))
                            .collect();
                        if let Some(&x) = c.g.rng.pick(&cards) {
                            c.give_card(me.side, x);
                        }
                    }
                })),
                ..E
            },
        ),
        // Timewarped Mosher: Resilient. Activate (1): give another Demon +15 (golden: +30)
        // Health and Resilient ("another Demon": Tavern Demons too).
        (
            MOSHER,
            Script {
                activate: Some((
                    1,
                    TargetSpec::FriendlyRaceOther(Races::DEMON),
                    |c, me, t| {
                        c.buff(t, 0, 15 * me.g());
                        c.give_kw(t, Kw::RESILIENT);
                    },
                )),
                ..E
            },
        ),
    ]
}

fn minions_b() -> Vec<(&'static str, Script)> {
    vec![
        // Timewarped Mount: Battlecry, Deathrattle and Rally: get a Dragonstorm (golden: two).
        (
            MOUNT,
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, DRAGONSTORM, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, DRAGONSTORM, me.g() as usize)),
                rally: Some(|c, me, _| give_n(c, me.side, DRAGONSTORM, me.g() as usize)),
                ..E
            },
        ),
        // Timewarped Murozond: Activate (0): Discover a 2-Cost card from the Major Timewarp
        // (golden: two Discovers), among the cards a visit would offer you.
        (
            MUROZOND,
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let cands = super::timewarp::discover_cards(c, me.side, true, 2, 3, false);
                        let options = cands
                            .into_iter()
                            .map(|x| {
                                if db().get(x).is_minion() {
                                    Item::Minion(c.new_minion(me.side, x))
                                } else {
                                    Item::spell(x)
                                }
                            })
                            .collect();
                        c.offer_discover(me.side, me.card, options);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Nether Construct: Activate (1): double the stats of minions in the Tavern
        // (golden: twice).
        (
            NETHER,
            Script {
                activate: Some((1, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        for t in c.tavern_minions(me.side) {
                            if let Some((a, h)) = c.find_any(t).map(|m| (m.atk, m.hp)) {
                                c.buff(t, a, h);
                            }
                        }
                    }
                })),
                ..E
            },
        ),
        // Timewarped Nightmare: Deathrattle: give a different friendly Undead "Deathrattle:
        // Summon a Timewarped Nightmare" (golden: two Nightmares). Nightmares (either form)
        // are never a target, so the effect cannot pass between Nightmares. The gained
        // Deathrattle is a `gained_dr` Nightmare card, told from the Nightmare's own
        // Deathrattle by its (non-Nightmare) host.
        (
            NIGHTMARE,
            Script {
                deathrattle: Some(|c, me| {
                    let (normal, golden) = (cid(NIGHTMARE), db().golden_of(cid(NIGHTMARE)));
                    let host = host_card(c, me);
                    if host.is_some() && host != Some(normal) && host != Some(golden) {
                        let pos = summon_pos(c, me);
                        c.summon_card(me.side, pos, normal, me.g() as usize);
                        return;
                    }
                    let Some(t) = c.random_friendly_other(me, |m| {
                        m.alive() && m.is(Races::UNDEAD) && m.card != normal && m.card != golden
                    }) else {
                        return;
                    };
                    if let Some(m) = c.minion_mut(t) {
                        m.gained_dr.push(me.card);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Phalanx: Deathrattle: give a friendly minion of each type +2/+2 permanently
        // (golden: +4/+4). Improves (by the base) after you play a minion with no type.
        (
            PHALANX,
            Script {
                deathrattle: Some(|c, me| {
                    let k = 2 * (me.g() + counter_of(c, me));
                    // Itself too: an Amalgam is a friendly minion of a type when its Deathrattle
                    // is triggered while it lives (Monstrous Macaw; user 11-25). Dead, it is not
                    // on the board any more.
                    for (t, _) in one_minion_per_type(c, me.side, |_| true) {
                        c.buff_perm(me.side, t, k, k);
                    }
                }),
                on_event: Some(|c, me, e| {
                    if let Event::Played { side, eid, played } = e
                        && *side == me.side
                        && *eid != me.eid
                        && played.races.is_none()
                    {
                        c.counter_perm(me.side, me.eid, me.g());
                    }
                }),
                listens: ev::PLAYED,
                flags: flag::IMPROVES,
                // "Deathrattle: Give a friendly minion of each type +2/+2 permanently."
                shown: Some(|_, sh| {
                    let k = 2 * (sh.g() + sh.counter());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Timewarped Replicator: Deathrattle: discard your 2 right-most cards to summon a
        // Timewarped Replicator (golden: the whole effect twice); nothing without 2 cards to
        // discard.
        (
            REPLICATOR,
            Script {
                deathrattle: Some(|c, me| {
                    for _ in 0..me.g() {
                        let hids: Vec<EntityId> = c
                            .player_ref(me.side)
                            .map(|p| p.hand.iter().rev().take(2).map(|h| h.hid).collect())
                            .unwrap_or_default();
                        if hids.len() < 2 {
                            return;
                        }
                        let mut n = 0;
                        for h in hids {
                            if crate::recruit::discard_card(c, me.side, h).is_some() {
                                n += 1;
                            }
                        }
                        if n < 2 {
                            return;
                        }
                        let pos = summon_pos(c, me);
                        c.summon_card(me.side, pos, cid(REPLICATOR), 1);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Sabercat: whenever a friendly Deathrattle minion dies, your Tavern spells
        // give an extra +1 (golden: +2) Attack this game (a printed Deathrattle, as Shackled
        // Shade).
        (
            SABERCAT,
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Died {
                        side, eid, card, ..
                    } = e
                        && *side == me.side
                        && died_with_deathrattle(c, *side, *eid, *card)
                    {
                        let g = me.g();
                        c.bump_player_stat(me.side, |st| {
                            st.spell_atk = st.spell_atk.saturating_add(g)
                        });
                    }
                }),
                listens: ev::DIED,
                ..E
            },
        ),
        // Timewarped Sanctifier: at the end of your turn, cast Sanctify; repeat for each friendly
        // minion with Divine Shield (counted before the first cast; golden: every cast twice).
        (
            SANCTIFIER,
            Script {
                end_of_turn: Some(|c, me| {
                    let n = c
                        .friendly_where(me.side, |m| m.has(Kw::DIVINE_SHIELD))
                        .len() as i32;
                    for _ in 0..(1 + n) * me.g() {
                        c.you_cast(me.side, cid(SANCTIFY), 0, 0, 0);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Sergeant: Deathrattle: give your other minions +3 (golden: +6) Health.
        // Improves permanently (by the base) after this gains Attack (`Script::on_stats`; the
        // Attack gained is `me.data`).
        (
            SERGEANT,
            Script {
                deathrattle: Some(|c, me| {
                    let k = 3 * (me.g() + counter_of(c, me));
                    for t in c.friendly_where(me.side, |m| m.eid != me.eid) {
                        c.buff(t, 0, k);
                    }
                }),
                on_stats: Some(|c, me| {
                    if me.data > 0 {
                        c.counter_perm(me.side, me.eid, me.g());
                    }
                }),
                flags: flag::IMPROVES,
                // "Deathrattle: Give your other minions +3 Health."
                shown: Some(|_, sh| vec![3 * (sh.g() + sh.counter())]),
                ..E
            },
        ),
        // Timewarped Slinger: Battlecry: make another Murloc Golden ("another Murloc": Tavern
        // Murlocs too; same for the golden). A repeat whose target is already Golden (Brann)
        // makes another Murloc Golden (user ruling 11-28).
        (
            SLINGER,
            Script {
                battlecry: Some(|c, me, t| {
                    let spec = TargetSpec::AnyGildableRaceOther(Races::MURLOC);
                    let t = if c.find_any(t).is_some_and(|m| !m.golden) {
                        t
                    } else {
                        let opts = c.legal_targets(me.side, spec, me.eid);
                        c.g.rng.pick(&opts).copied().unwrap_or(0)
                    };
                    if let Some(m) = c.find_any_mut(t)
                        && m.is(Races::MURLOC)
                        && !m.golden
                    {
                        make_golden(m);
                    }
                }),
                battlecry_target: TargetSpec::AnyGildableRaceOther(Races::MURLOC),
                ..E
            },
        ),
        // Timewarped Spawn of N'Zoth: Deathrattle: give this minion's maximum stats (its Attack
        // and maximum Health; golden: twice) to your Deity.
        (
            SPAWN,
            Script {
                deathrattle: Some(|c, me| {
                    if let Some((a, h)) = c.deathrattle_stats(me.side, me.eid) {
                        buff_deity(
                            c,
                            me.side,
                            a.saturating_mul(me.g()),
                            h.saturating_mul(me.g()),
                        );
                    }
                }),
                ..E
            },
        ),
        // Timewarped Sweet Tooth: Battlecry and Deathrattle: get a Corrupted Coin (golden: two).
        (
            SWEET_TOOTH,
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, CORRUPTED_COIN, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, CORRUPTED_COIN, me.g() as usize)),
                ..E
            },
        ),
        // Timewarped Terrorguard: after you cast a Tavern spell, add 2 (golden: 4) Fodders to
        // your next Refresh.
        (
            TERRORGUARD,
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        c.add_fodder(me.side, (2 * me.g()) as u8, 1);
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Timewarped Thunder Knight: Battlecry and Deathrattle: get a Command the Elements
        // (golden: two).
        (
            THUNDER_KNIGHT,
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, COMMAND, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, COMMAND, me.g() as usize)),
                ..E
            },
        ),
        // Timewarped Tickatus: Activate (3): Discover a Tier 3 Darkmoon Prize (golden: two
        // Discovers). 37.2 errata (user 11-26): was Activate (2).
        (
            TICKATUS,
            Script {
                activate: Some((3, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        super::darkmoon::discover_prize(c, me.side, me.card, 3);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Tour Group: whenever you play a card, give friendly minions of its Tier or
        // higher +2/+2 (golden: +4/+4). A card without a Tier (Blood Gem, tier 0) does not
        // trigger it (user 11-30).
        (
            TOUR_GROUP,
            Script {
                on_event: Some(|c, me, e| {
                    let Event::CardPlayed { side, card, eid } = e else {
                        return;
                    };
                    // Not its own play: it reacts once it is in play.
                    if *side != me.side || *eid == me.eid {
                        return;
                    }
                    let tier = db().get(*card).tier;
                    if tier == 0 {
                        return;
                    }
                    for t in c.friendly_where(me.side, |m| m.tier >= tier) {
                        c.buff(t, 2 * me.g(), 2 * me.g());
                    }
                }),
                listens: ev::CARD_PLAYED,
                ..E
            },
        ),
        // Timewarped Voidpriest: after you discard a card, get a copy of it (golden: two); 3
        // times per turn (counter = uses this turn). The copy is a fresh card of the same id.
        (
            VOIDPRIEST,
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Discarded { side, card } = e else {
                        return;
                    };
                    if *side != me.side {
                        return;
                    }
                    let card = *card;
                    let Some(m) = c.minion_mut(me.eid) else {
                        return;
                    };
                    if m.counter >= 3 {
                        return;
                    }
                    m.counter += 1;
                    for _ in 0..me.g() {
                        c.give_card(me.side, card);
                    }
                }),
                listens: ev::DISCARDED,
                start_of_turn: Some(|c, me| {
                    if let Some(m) = c.minion_mut(me.eid) {
                        m.counter = 0;
                    }
                }),
                flags: flag::TURN_USES,
                ..E
            },
        ),
        // Timewarped Wallow: Activate (3): Discover a minion of your most common type from Tier 4
        // or above with a Dark Gift (golden: two Discovers). No typed minion: any type.
        (
            WALLOW,
            Script {
                activate: Some((3, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let r = c.most_common_race(me.side).unwrap_or(Races::NONE);
                        let cap = tier_cap(c, me.side);
                        let cands = pool_where(c, |d| {
                            d.tier >= 4 && d.tier <= cap && (r.is_none() || goes_with_type(d, r))
                        });
                        discover_gifted(c, me.side, me.card, cands);
                    }
                })),
                ..E
            },
        ),
    ]
}

fn spells() -> Vec<(&'static str, Script)> {
    vec![
        // Timewarped Fuel: Discover two Tier 6 minions with Dark Gifts (two Discovers).
        (
            FUEL,
            Script {
                spell: Some(|c, me, _| {
                    for _ in 0..2 {
                        let cands = pool_where(c, |d| d.tier == 6);
                        discover_gifted(c, me.side, me.card, cands);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Rite of Atrocity: choose a minion; get a plain copy of it. Then choose one
        // of 3 Dark Gifts that fit it to give it (the copy is kept with the menu).
        (
            RITE,
            Script {
                spell: Some(|c, me, t| {
                    let Some(card) = c.find_any(t).map(|m| db().normal_of(m.card)) else {
                        return;
                    };
                    // The copy triples only once its Dark Gift is on (or no gift fits): a copy
                    // completing a triple would merge away before the pick and lose the gift.
                    let prev_no_triples = std::mem::replace(&mut c.no_triples, true);
                    let hid = c.give_card(me.side, card);
                    c.no_triples = prev_no_triples;
                    let Some(hid) = hid else {
                        return;
                    };
                    let def = db().get(card);
                    let fit: Vec<(CardId, u64)> = super::gifts::window_gifts(c)
                        .into_iter()
                        .filter(|g| super::gifts::gift_fits(c, me.side, *g, def, def.tier))
                        .map(|g| (g, 1))
                        .collect();
                    let gifts = c.weighted_distinct(fit, 3);
                    if gifts.is_empty() {
                        c.check_triples(me.side);
                        return;
                    }
                    if let Some(p) = c.player(me.side) {
                        p.discover_targets.push((me.card, hid));
                    }
                    let options = gifts.into_iter().map(Item::spell).collect();
                    c.offer_discover(me.side, me.card, options);
                }),
                spell_target: TargetSpec::Friendly,
                discover_pick: Some(|c, side, source, item| {
                    let hid = take_transform_target(c, side, source)?;
                    let g = item.card();
                    let turn = c.g.turn;
                    let mut found = false;
                    if let Some(p) = c.player(side)
                        && let Some(h) = p.hand.iter_mut().find(|h| h.hid == hid)
                        && let Item::Minion(m) = &mut h.item
                    {
                        m.attached.push(g);
                        super::gifts::gift_init(m, g, turn);
                        found = true;
                    }
                    if found {
                        c.attach_gifts(side, hid, &[g]);
                    }
                    None
                }),
                ..E
            },
        ),
        // Timewarped Story: give a minion every Bonus Keyword.
        (
            STORY,
            Script {
                spell: Some(|c, _, t| {
                    for k in BONUS_KWS {
                        c.give_kw(t, k);
                    }
                }),
                spell_target: TargetSpec::Friendly,
                ..E
            },
        ),
        // Timewarped Wisdomball: your Refreshes this turn will occasionally be helpful
        // (`wisdomball_helpful`; the cast is counted in this turn's card data).
        (
            WISDOMBALL,
            Script {
                spell: Some(|c, me, _| {
                    c.add_turn_data(me.side, cid(WISDOMBALL), 1);
                }),
                ..E
            },
        ),
    ]
}
