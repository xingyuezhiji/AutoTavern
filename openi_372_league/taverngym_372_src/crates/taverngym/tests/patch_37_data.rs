//! 37.0.2 / 37.0.3 card data (tools/overlays/37.0.3.json on top of 36.6.3): pools, stats,
//! Tiers, costs, trinket kinds, Dark Gift windows. Values from the official patch notes.

use taverngym::cards::{CardKind, cid, db};

fn stats(id: &str) -> (u8, i32, i32) {
    let c = db().get(cid(id));
    (c.tier, c.atk, c.hp)
}

fn cost(id: &str) -> i32 {
    db().get(cid(id)).cost
}

#[test]
fn patch_37_pool_changes() {
    let d = db();
    // 37.0.2: Murcules returns, Expert Aviator leaves; 37.2 keeps Murcules out (user 11-25).
    assert!(!d.get(cid("BG27_023")).pools.minion, "Murcules not in the 37.2 pool");
    assert!(
        !d.get(cid("BG34_140")).pools.minion,
        "Expert Aviator out of the pool"
    );
    // 37.0.2: Spell-powered Wrench, Quilligraphy Set (Greater), Fridge Magnet, Writhing
    // Tentacles; 37.0.3: Emergency Gearblade.
    for id in [
        "BG32_MagicItem_170",
        "BG30_MagicItem_410t2",
        "BG30_MagicItem_545",
        "BG36_MagicItem_606",
        "BG36_MagicItem_812",
    ] {
        assert!(
            !d.get(cid(id)).pools.trinket,
            "{id} out of the trinket pool"
        );
    }
    // The Lesser Quilligraphy Set stays.
    assert!(d.get(cid("BG30_MagicItem_410")).pools.trinket);
}

#[test]
fn patch_37_minion_stats_and_tiers() {
    // (tier, attack, health) after 37.0.3.
    for (id, want) in [
        ("BG36_360t3", (2, 6, 2)),    // Dark Paradox (Tier 2) 2/6 -> 6/2
        ("BG36_360t6", (3, 4, 4)),    // Dark Paradox (Tier 3) 3/3 -> 4/4
        ("BGFYM_005", (5, 3, 6)),     // Harbinger Aph'lass Tier 6 -> 5
        ("BG36_362", (4, 6, 3)),      // Sacrificial Wrathguard 5/3 -> 6/3
        ("BG36_733", (6, 5, 10)),     // Eredar Escapist 6/8 -> 5/10
        ("BG32_873", (4, 4, 8)),      // Ashen Corruptor 6/6 -> 4/8
        ("BG36_241", (6, 9, 7)),      // Crimson Vindicator 8/9 -> 9/7
        ("BG28_707", (5, 6, 6)),      // Living Azerite 8/6 -> 6/6
        ("BG31_810", (6, 8, 8)),      // Ultraviolet Ascendant 6/6 -> 8/8
        ("BG36_352", (6, 3, 9)),      // Unbound Tempest 3/12 -> 3/9
        ("BG36_851", (5, 8, 8)),      // Spark Snapper 6/8 -> 8/8
        ("BG36_853", (4, 5, 5)),      // Glambot 4/4 -> 5/5
        ("BG36_704", (5, 6, 9)),      // Shamanic Tidecaller 5/7 -> 6/9
        ("BG36_703", (4, 3, 7)),      // Twilight Tidehunter 4/6 -> 3/7
        ("BG36_523", (5, 7, 5)),      // Enterprising Escapee 6/6 -> 7/5
        ("BG33_828", (5, 10, 3)),     // Ship Master Eudora 8/3 -> 10/3
        ("BG36_344", (6, 8, 8)),      // Hooktusk 4/4 -> 5/5 (37.0.2), 8/8 in 37.2
        ("BG30_121", (5, 3, 7)),      // Hot-Air Surveyor Tier 4 -> 5
        ("BG33_885", (5, 4, 9)),      // Sanguine Refiner 3/8 -> 4/9
        ("BG36_333", (7, 13, 17)),    // Jailbird Juggernaut 6/15 -> 13/17
        ("BG27_017", (7, 11, 11)),    // Obsidian Ravager 7/7 -> 11/11
        ("BG34_145", (7, 17, 23)),    // Futurefin 7/13 -> 17/23
        ("BG34_320", (7, 10, 10)),    // The Last One Standing 15/15 -> 10/10
        ("BG27_016", (7, 12, 12)),    // Champion of Sargeras 8/8 -> 12/12
        ("BG34_322", (7, 15, 30)),    // Stalwart Kodo 16/32 -> 15/30
        ("BG36_206", (5, 4, 5)),      // Snarky Shark Tier 4 -> 5 (37.0.3)
        ("BG36_206_G", (5, 8, 10)),   // its golden form follows
        ("BG34_322_G", (7, 30, 60)),  // goldens: double stats
        ("BG33_828_G", (5, 20, 6)),
    ] {
        assert_eq!(stats(id), want, "{id}");
    }
    assert!(
        db().get(cid("BG36_241"))
            .kw
            .has(taverngym::types::Kw::WINDFURY),
        "Crimson Vindicator gains Windfury"
    );
}

#[test]
fn patch_37_tavern_spell_costs() {
    assert_eq!(cost("BG28_888"), 2, "Misplaced Tea Set 3 -> 2");
    assert_eq!(cost("BG28_838"), 1, "Perfect Vision 2 -> 1");
}

#[test]
fn patch_37_trinket_costs_and_kinds() {
    // Final costs after 37.0.2 and the 37.0.3 hotfix.
    for (id, want) in [
        ("BG30_MagicItem_962", 5),  // Training Certificate 3 -> 4 -> 5
        ("BG32_MagicItem_808", 3),  // Bloodbound Earrings 1 -> 2 -> 3
        ("BG30_MagicItem_411", 0),  // Hoggy Bank 0 -> 1 -> 0
        ("BG36_MagicItem_390", 0),  // Baller Portrait (Lesser) 2 -> 1 -> 0
        ("BG30_MagicItem_442", 7),  // Blood Golem Sticker 5 -> 6 -> 7
        ("BG36_MagicItem_450", 5),  // Snarky Portrait 2 -> 4 -> 5
        ("BG36_MagicItem_308", 6),  // Trailblazer Sticker 4 -> 5 -> 6
        ("BG36_MagicItem_423t", 0), // Volumizer Portrait (Greater) 3 -> 1 -> 0
        ("BG36_MagicItem_307", 1),  // Wand of Divination 0 -> 2 -> 1
        ("BG35_MagicItem_150", 0),  // Cursed Crystal 3 -> 2 -> 0
        ("BG36_MagicItem_414", 5),  // Weighted Gauntlet 3 -> 5 (Greater)
        ("BG30_MagicItem_914", 1),  // Nerglish Phrasebook (Lesser) 0 -> 1
        ("BG30_MagicItem_914t", 0), // Nerglish Phrasebook (Greater) 1 -> 2 -> 0
        ("BG32_MagicItem_361t", 1), // Portable Factory (Greater) 0 -> 2 -> 1
        ("BG35_MagicItem_740", 0),  // Sky Golem Portrait 3 -> 0
        ("BG32_MagicItem_860t", 4), // Beetle Band (Greater) 5 -> 4
        ("BG32_MagicItem_205", 1),  // Maw Caster Portrait 5 -> 1
        ("BG30_MagicItem_546", 3),  // Jar o' Gems 0 -> 3
        ("BG32_MagicItem_200", 4),  // All-Purpose Kibble 2 -> 4
        ("BG36_MagicItem_810t", 2), // Inductive Gyroblade (Greater) 0 -> 2
        ("BG30_MagicItem_801", 1),  // Sinstone Sticker 3 -> 1
        ("BG35_MagicItem_306", 3),  // Jailer Sticker (Lesser) 2 -> 3
        ("BG36_MagicItem_430", 7),  // Sludge Portrait 5 -> 7
        ("BG30_MagicItem_924", 0),  // Booty Bay Brew (Lesser) 2 -> 0
    ] {
        assert_eq!(cost(id), want, "{id}");
    }
    assert_eq!(
        db().get(cid("BG36_MagicItem_414")).kind,
        CardKind::TrinketGreater,
        "Weighted Gauntlet is a Greater Trinket (37.0.2)"
    );
}

#[test]
fn patch_37_dark_gift_windows() {
    let w = |id: &str| db().get(cid(&format!("BG36_MidGameEffect_000{id}"))).window;
    assert_eq!(w("t52"), Some((4, Some(5))), "Fresh Perspective 3-5 -> 4-5");
    assert_eq!(w("t28"), Some((7, Some(9))), "Battle Scars 7-10 -> 7-9");
    assert_eq!(w("t3"), Some((7, Some(10))), "Charisma 7-11 -> 7-10");
    assert_eq!(w("t61"), Some((9, Some(12))), "Golemancy 9-11 -> 9-12");
    assert_eq!(w("t75"), Some((3, Some(5))), "Toughened Shield 3-6 -> 3-5");
    assert_eq!(w("t74"), Some((3, Some(5))), "Sharpened Sword 3-6 -> 3-5");
    assert_eq!(w("t89"), Some((11, None)), "Worship turn 12 -> 11");
}

#[test]
fn patch_37_rules_version() {
    assert_eq!(db().server_patch, "37.0.3");
    assert_eq!(taverngym::SERVER_RULES_VERSION, "37.0.3");
}
