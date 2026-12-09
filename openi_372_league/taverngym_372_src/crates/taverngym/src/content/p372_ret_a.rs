//! Patch 37.2 package "ret-a": returning minions without changes (and the returning Tavern
//! spells Deepwater Clan / Pointy Arrow) that had no script in the 9eb7b47 baseline.
//! Shared helpers: `super::preview` (mission, give_golden, cast_preferring, ...).
//!
//! Already scripted before this package (tests only): Sewer Rat (`beasts.rs`), Batty
//! Terrorguard (`demons.rs`), Pointy Arrow (`spells_p2.rs`).

#[allow(unused_imports)]
use super::preview::*;
#[allow(unused_imports)]
use super::*;

const CAT: &str = "BG_CFM_315t"; // Tabbycat 1/1 (golden 2/2)
const GEM_TAUNT: &str = "BG20_GEM_Taunt";
const GEM_SHIELD: &str = "BG20_GEM_DivineShield";
const GEM_REBORN: &str = "BG20_GEM_Reborn";
const DEEPWATER_CLAN: &str = "BG35_149";
const TOMB_TURNING: &str = "BG34_888";

/// Where an on-board effect of a living minion summons: right of it.
fn right_of(c: &Ctx, me: Me) -> usize {
    if c.on_board(me.eid) {
        c.pos_right_of(me.eid)
    } else {
        me.pos
    }
}

fn magnetic_mech(d: &crate::cards::CardDef, tier: u8) -> bool {
    d.kw.has(Kw::MAGNETIC) && d.races.intersects(Races::MECH) && d.tier <= tier
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Alleycat: Battlecry: summon a 1/1 (2/2) Cat.
        (
            "BG_CFM_315",
            Script {
                battlecry: Some(|c, me, _| {
                    let card = if me.golden {
                        db().golden_of(cid(CAT))
                    } else {
                        cid(CAT)
                    };
                    let pos = right_of(c, me);
                    c.summon_card(me.side, pos, card, 1);
                }),
                ..E
            },
        ),
        // Ancestral Automaton: +3/+2 (+6/+4) for each other Automaton you've summoned this game,
        // wherever it is (`PlayerStats::automatons_summoned`, applied in `engine::bonus_of`). Its
        // own summon is counted (counter = 1) and is not part of its own bonus. An exact copy
        // (Teron's Rapid Reanimation) already has counter = 1 and is one more summon too.
        (
            AUTOMATON,
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Summoned { side, eid } if *side == me.side && *eid == me.eid)
                    {
                        if let Some(m) = c.minion_mut(me.eid) {
                            m.counter = 1;
                        }
                        c.bump_player_stat(me.side, |s| {
                            s.automatons_summoned = s.automatons_summoned.saturating_add(1);
                        });
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Apprentice of Sefin: end of turn, gain +2/+2 (+4/+4) and 1 (2) random Bonus Keywords.
        (
            "BG32_332",
            Script {
                end_of_turn: Some(|c, me| {
                    c.buff(me.eid, 2 * me.g(), 2 * me.g());
                    for _ in 0..me.g() {
                        give_random_bonus_keyword(c, me.eid);
                    }
                }),
                ..E
            },
        ),
        // Auto Assembler: Magnetic. Deathrattle: summon a (Golden) Ancestral Automaton.
        (
            "BG32_172",
            Script {
                deathrattle: Some(|c, me| summon_n(c, me, AUTOMATON, 1, me.golden)),
                ..E
            },
        ),
        // Bristleback Bully: Taunt. Deathrattle: get 1 (2) Blood Gems that also give a Quilboar
        // Taunt.
        (
            "BG35_432",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, GEM_TAUNT, me.g() as usize)),
                ..E
            },
        ),
        // Clunker Junker: Battlecry: choose a friendly Mech; Discover 1 (2) Mechs to Magnetize to
        // it. Only Magnetic Mechs can be Magnetized; from your Tavern Tier or below.
        (
            "BG29_503",
            Script {
                battlecry: Some(|c, me, t| {
                    if c.minion(t).is_none() {
                        return;
                    }
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        offer_targeted_transform(c, me.side, me.card, t, 3, |d| {
                            magnetic_mech(d, tier)
                        });
                    }
                }),
                battlecry_target: TargetSpec::FriendlyRaceOther(Races::MECH),
                // The pick is Magnetized to the chosen Mech instead of going to the hand.
                discover_pick: Some(|c, side, source, item| {
                    let Some(t) = take_transform_target(c, side, source) else {
                        return Some(item);
                    };
                    if !c.on_board(t) {
                        return Some(item);
                    }
                    match item {
                        Item::Minion(m) => {
                            crate::recruit::magnetize_onto(c, side, t, m);
                            None
                        }
                        other => Some(other),
                    }
                }),
                ..E
            },
        ),
        // Deepwater Chieftain: Battlecry and Deathrattle: get 1 (2) Deepwater Clans.
        (
            "BG35_143",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, DEEPWATER_CLAN, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, DEEPWATER_CLAN, me.g() as usize)),
                ..E
            },
        ),
        // Deflect-o-Bot: Divine Shield. Whenever you summon a Mech during combat, gain +2 (+4)
        // Attack and Divine Shield.
        (
            "BGS_071",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Summoned { side, eid } = e
                        && *side == me.side
                        && *eid != me.eid
                        && c.combat
                        && c.minion(*eid).is_some_and(|m| m.is(Races::MECH))
                        && c.on_board(me.eid)
                    {
                        c.buff(me.eid, 2 * me.g(), 0);
                        c.give_kw(me.eid, Kw::DIVINE_SHIELD);
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Earthsong Shaman: Windfury. End of turn, this plays 1 (2) Blood Gems on each of your
        // minions; repeat once for each Bonus Keyword this has (its own Windfury counts).
        (
            "BG35_431",
            Script {
                end_of_turn: Some(|c, me| {
                    let Some(kw) = c.minion(me.eid).map(|m| m.kw) else {
                        return;
                    };
                    let passes = 1 + bonus_keywords(kw).count_bonus();
                    for _ in 0..passes {
                        for t in c.friendly(me.side) {
                            gems_on(c, me.side, t, me.g());
                        }
                    }
                }),
                ..E
            },
        ),
        // Fire-forged Evoker: Start of Combat: give your Dragons +2/+2 (+4/+4). Improves
        // permanently (by the base +2/+2) after you cast a Tavern spell.
        (
            "BG32_822",
            Script {
                start_of_combat: Some(|c, me| {
                    let steps = me
                        .g()
                        .saturating_add(c.minion(me.eid).map_or(0, |m| m.counter));
                    let k = steps.saturating_mul(2);
                    for t in c.friendly_where(me.side, |m| m.is(Races::DRAGON)) {
                        c.buff(t, k, k);
                    }
                }),
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        c.counter_perm(me.side, me.eid, me.g());
                    }
                }),
                listens: ev::SPELL_CAST,
                flags: flag::IMPROVES,
                shown: Some(|_, sh| {
                    let k = sh.g().saturating_add(sh.counter()).saturating_mul(2);
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Hog Watcher: Battlecry: get 1 (2) Blood Gems that also give a Quilboar Divine Shield.
        (
            "BG33_888",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, GEM_SHIELD, me.g() as usize)),
                ..E
            },
        ),
        // Kangor's Apprentice: Deathrattle: summon plain copies of your first 2 (4) Mechs that
        // died this combat (by their types when they died; a Golden one comes back Golden).
        (
            "BGS_012",
            Script {
                deathrattle: Some(|c, me| {
                    let n = 2 * me.g() as usize;
                    let cards: Vec<CardId> = c.cs[me.side]
                        .dead
                        .iter()
                        .filter(|d| d.eid != me.eid && d.races.intersects(Races::MECH))
                        .map(|d| d.card)
                        .take(n)
                        .collect();
                    let mut pos = me.pos;
                    for card in cards {
                        let m = c.new_minion(me.side, card);
                        if c.summon(me.side, pos, m).is_some() {
                            pos += 1;
                        }
                    }
                }),
                ..E
            },
        ),
        // Moon-Bacon Jazzer: Battlecry: your Blood Gems give an extra +1 (+2) Health this game.
        (
            "BG26_159",
            Script {
                battlecry: Some(|c, me, _| gem_bonus(c, me.side, 0, me.g())),
                ..E
            },
        ),
        // Prickly Piper: Deathrattle: your Blood Gems give an extra +1 (+2) Attack this game.
        (
            "BG26_160",
            Script {
                deathrattle: Some(|c, me| gem_bonus(c, me.side, me.g(), 0)),
                ..E
            },
        ),
        // Redtusk Thornraiser: end of turn, get 1 (2) Blood Gems that also give a Quilboar
        // Reborn.
        (
            "BG35_433",
            Script {
                end_of_turn: Some(|c, me| give_n(c, me.side, GEM_REBORN, me.g() as usize)),
                ..E
            },
        ),
        // Reef Explorer: Battlecry: Discover 1 (2) minions of a type you don't control (a minion
        // with at least one type missing from your warband; Amalgams (all types) are ignored,
        // user ruling 11-29; Tavern Tier or below).
        (
            "BG23_016",
            Script {
                battlecry: Some(|c, me, _| {
                    let free = types_not_controlled(c, me.side, |m| {
                        m.eid != me.eid && m.races != Races::ALL
                    });
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        c.discover_minion(me.side, me.card, 3, |d| {
                            d.tier <= tier && d.races.intersects(free)
                        });
                    }
                }),
                ..E
            },
        ),
        // Reverber Drake: Battlecry: cast Echoing Roar on a friendly Dragon (golden: twice).
        (
            "BG31_300",
            Script {
                battlecry: Some(|c, me, t| {
                    if c.minion(t).is_none() {
                        return;
                    }
                    for _ in 0..me.g() {
                        c.you_cast(me.side, cid(ECHOING_ROAR), 0, t, 0);
                    }
                }),
                battlecry_target: TargetSpec::FriendlyRaceOther(Races::DRAGON),
                ..E
            },
        ),
        // Scrap Scraper: Deathrattle: get 1 (2) random Magnetic Mechs (Tavern Tier or below).
        (
            "BG26_148",
            Script {
                deathrattle: Some(|c, me| {
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        if let Some(m) = c.random_minion(|d| magnetic_mech(d, tier)) {
                            c.give_card(me.side, m);
                        }
                    }
                }),
                ..E
            },
        ),
        // Three Lil' Quilboar: Deathrattle: this plays 3 (6) Blood Gems on all your Quilboar.
        (
            "BG26_867",
            Script {
                deathrattle: Some(|c, me| {
                    for t in c.friendly_where(me.side, |m| m.is(Races::QUILBOAR)) {
                        gems_on(c, me.side, t, 3 * me.g());
                    }
                }),
                ..E
            },
        ),
        // Void Pup Trainer: Battlecry: minions in the Tavern from Tier 3 and below have +3/+3
        // (+6/+6) this game (`PlayerStats::tavern_tier`, applied in `recruit::tavern_aura`).
        (
            "BG35_152",
            Script {
                battlecry: Some(|c, me, _| {
                    let k = 3 * me.g();
                    if let Some(p) = c.player(me.side) {
                        p.stats.tavern_tier.push((3, k, k));
                        p.stats.tavern_buffed = true;
                    }
                    let low: Vec<EntityId> = c
                        .tavern_minions(me.side)
                        .into_iter()
                        .filter(|s| c.find_any(*s).is_some_and(|m| m.tier <= 3))
                        .collect();
                    for s in low {
                        c.buff(s, k, k);
                    }
                }),
                ..E
            },
        ),
        // Wintergrasp Ghoul: Deathrattle: get 1 (2) Tomb Turnings.
        (
            "BG34_694",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, TOMB_TURNING, me.g() as usize)),
                ..E
            },
        ),
        // Deepwater Clan (Tavern spell): give a minion +2/+2; give your Murlocs +2/+2.
        (
            DEEPWATER_CLAN,
            Script {
                spell: Some(|c, me, t| {
                    if c.find_any(t).is_some() {
                        spell_buff(c, me, t, 2, 2);
                    }
                    for m in c.friendly_where(me.side, |m| m.is(Races::MURLOC)) {
                        spell_buff(c, me, m, 2, 2);
                    }
                }),
                spell_target: TargetSpec::Friendly,
                shown: Some(|c, sh| super::spells::shown_spell_pairs(c, sh, &[(2, 2), (2, 2)])),
                ..E
            },
        ),
    ]
}
