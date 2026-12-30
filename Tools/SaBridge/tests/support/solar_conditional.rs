//! Independent thresholds from printed text. Compare both controllers and
//! exercise the same object as a condition changes whenever possible.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword::*},
    CardDb, DevOp, ObjectId, Step, Zone,
};
const B: PlayerId = PlayerId(1);
fn make(
    db: &mut CardDb,
    n: &str,
    own: &[&str],
    opp: &[&str],
    hand: &[&str],
    yard: &[&str],
) -> Game {
    let fx = json!({"name":n,"players":[{"hand":hand,"battlefield":own,"graveyard":yard,"library":vec!["Plains";12]},
 {"battlefield":opp,"library":vec!["Mountain";12]}],"start":{"turn":5,"active":0,"phase":"main1"}});
    scenario::build(db, &serde_json::from_value(fx).unwrap()).unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn stats(g: &Game, id: ObjectId, p: i32, t: i32) {
    let v = g.card_view(id);
    assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{}", v.name)
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if done(g) {
            return;
        }
        let (p, a) = scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("stuck at {:?}", g.pending())
}
fn main(g: &mut Game, player: PlayerId, step: Step) {
    advance(g, |g| {
        g.active == player
            && g.step == step
            && g.stack.is_empty()
            && matches!(g.pending(), Decision::Priority { .. })
    })
}
fn cast(g: &mut Game, n: &str, id: Option<ObjectId>) {
    let card = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap();
    g.submit(
        A,
        Action::cast(card, id.map(Target::Object).into_iter().collect()),
    )
    .unwrap();
    resolve(g)
}
pub(super) fn verify(db: &mut CardDb, n: &str) {
    let b = "Runeclaw Bear";
    match n {
        "Serra Ascendant" => {
            let mut g = make(db, n, &[n], &[], &[], &[]);
            let id = find(&g, n);
            for life in [29, 30, 29] {
                g.dev(DevOp::Life { player: A, life }).unwrap();
                g.refresh();
                let p = if life >= 30 { 6 } else { 1 };
                stats(&g, id, p, p);
                assert_eq!(g.card_view(id).keywords.contains(&Flying), life >= 30)
            }
        }
        "Pinnacle Kill-Ship" | "Sledge-Class Seedship" | "Susurian Dirgecraft" => {
            let mut g = make(db, n, &[n], &[], &[], &[]);
            let id = find(&g, n);
            for (delta, on) in [(6, false), (1, true), (-1, false)] {
                g.dev(DevOp::Counters {
                    card: id,
                    kind: CounterKind::Named("CHARGE".into()),
                    delta,
                })
                .unwrap();
                g.refresh();
                assert_eq!(g.is_creature(id), on);
                assert_eq!(g.card_view(id).keywords.contains(&Flying), on)
            }
        }
        "Eternal Scourge" | "Misthollow Griffin" => {
            for zone in [Zone::Exile, Zone::Graveyard] {
                let mut g = make(db, n, &["Island"; 5], &[], &[n], &[]);
                let card = g.player(A).hand[0];
                g.dev(DevOp::Move {
                    card,
                    zone,
                    bottom: false,
                })
                .unwrap();
                g.refresh();
                let id = g.obj(card).moved_to.unwrap();
                let a = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }));
                assert_eq!(a.is_some(), zone == Zone::Exile);
                if let Some(a) = a {
                    g.submit(A, a).unwrap();
                    resolve(&mut g);
                    assert!(g.is_creature(find(&g, n)))
                }
            }
        }
        "Coastal Bulwark" | "Tide Shaper" | "Sidewinder Naga" | "Karn, Legacy Reforged" => {
            for yes in [false, true] {
                let other = match n {
                    "Sidewinder Naga" => "Desert",
                    "Karn, Legacy Reforged" => "Meteor Golem",
                    _ => "Island",
                };
                let mut own = vec![n];
                let mut opp = vec![];
                if (n == "Tide Shaper") == yes {
                    opp.push(other)
                } else {
                    own.push(other)
                };
                let g = make(db, n, &own, &opp, &[], &[]);
                let id = find(&g, n);
                let a = i32::from(yes);
                match n {
                    "Coastal Bulwark" => stats(&g, id, 1 + a * 2, 3),
                    "Tide Shaper" => stats(&g, id, 1 + a, 1 + a),
                    "Sidewinder Naga" => {
                        stats(&g, id, 3 + a, 2);
                        assert_eq!(g.card_view(id).keywords.contains(&Trample), yes)
                    }
                    _ => stats(&g, id, 5 + a * 2, 5 + a * 2),
                }
            }
        }
        "Cloud, Planet's Champion" => {
            let mut g = make(db, n, &[n, "Trusty Machete"], &[], &[], &[]);
            let id = find(&g, n);
            let src = find(&g, "Trusty Machete");
            assert!(!g.card_view(id).keywords.contains(&DoubleStrike));
            let a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
            assert!(g.card_view(id).keywords.contains(&DoubleStrike));
            main(&mut g, B, Step::Main1);
            assert!(!g.card_view(id).keywords.contains(&Indestructible))
        }
        "Stone-Tongue Basilisk" | "Aven Heartstabber" | "Snooping Newsie" => {
            for yes in [false, true] {
                let basil = n.starts_with("Stone");
                let yard = if basil {
                    vec!["Island"; if yes { 7 } else { 6 }]
                } else {
                    vec![
                        "Island",
                        "Shock",
                        b,
                        "Divination",
                        if yes { "Giant Spider" } else { "Shock" },
                    ]
                };
                let g = make(db, n, &[n], &[b], &[], &yard);
                let id = find(&g, n);
                if basil {
                    assert_eq!(!g.required_blocks(&[find(&g, b)], &[id]).is_empty(), yes)
                } else {
                    if n.starts_with("Aven") {
                        let q = 1 + 2 * i32::from(yes);
                        stats(&g, id, q, q);
                        assert_eq!(g.card_view(id).keywords.contains(&Deathtouch), yes);
                        continue;
                    }
                    let q = 2 + i32::from(yes);
                    stats(&g, id, q, q);
                    assert_eq!(g.card_view(id).keywords.contains(&Lifelink), yes)
                }
            }
        }
        "Tajuru Paragon" => {
            let g = make(db, n, &[n], &[], &[], &[]);
            let c = g.characteristics(find(&g, n));
            for t in ["Cleric", "Rogue", "Warrior", "Wizard", "Elf"] {
                assert!(c.types.has_subtype(t))
            }
        }
        "Pipsqueak, Rebel Strongarm" => {
            let mut g = make(db, n, &[n], &[], &[], &[]);
            let id = find(&g, n);
            let d = Target::Player(B);
            for delta in [0, 1] {
                if delta == 1 {
                    g.dev(DevOp::Counters {
                        card: id,
                        kind: CounterKind::P1P1,
                        delta,
                    })
                    .unwrap();
                    g.refresh()
                }
                assert_eq!(
                    g.check_attackers(&[id], &[d], &[(id, d)]).is_ok(),
                    delta == 1
                )
            }
        }
        "Snubhorn Sentry" | "Spire Winder" | "Storm Fleet Swashbuckler" | "Dusk Charger" => {
            for yes in [false, true] {
                let mut g = make(
                    db,
                    n,
                    &vec!["Mana Confluence"; if yes { 9 } else { 8 }],
                    &[],
                    &[n],
                    &[],
                );
                cast(&mut g, n, None);
                let id = find(&g, n);
                let a = i32::from(yes);
                match n {
                    "Snubhorn Sentry" => stats(&g, id, 3 * a, 3),
                    "Spire Winder" => stats(&g, id, 2 + a, 3 + a),
                    "Dusk Charger" => stats(&g, id, 3 + 2 * a, 3 + 2 * a),
                    _ => assert_eq!(g.card_view(id).keywords.contains(&DoubleStrike), yes),
                }
            }
        }
        "Streaking Oilgorger" | "Swiftwing Assailant" | "Burnout Bashtronaut" => {
            let mut g = make(
                db,
                n,
                &["Mana Confluence"; 8],
                &[],
                &[n, "Shock", "Shock", "Shock"],
                &[],
            );
            cast(&mut g, n, None);
            let id = find(&g, n);
            for j in 1..=4 {
                if j > 1 {
                    main(&mut g, B, Step::Main1);
                    main(&mut g, A, Step::Main1);
                    let spell = g
                        .player(A)
                        .hand
                        .iter()
                        .copied()
                        .find(|&id| g.obj(id).card.name == "Shock")
                        .unwrap();
                    g.submit(A, Action::cast(spell, vec![Target::Player(B)]))
                        .unwrap();
                    advance(&mut g, |s| {
                        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
                    })
                }
                assert_eq!(g.speed(A), j);
                let k = match n {
                    "Streaking Oilgorger" => Lifelink,
                    "Swiftwing Assailant" => Vigilance,
                    _ => DoubleStrike,
                };
                assert_eq!(g.card_view(id).keywords.contains(&k), j == 4)
            }
        }
        "Voice of All" => {
            let mut g = make(db, n, &["Plains"; 5], &[], &[n], &[]);
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            advance(&mut g, |s| {
                s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
            });
            assert!(g
                .card_view(find(&g, n))
                .keywords
                .iter()
                .any(|k| matches!(k, Protection(_) | ProtectionFrom(..))))
        }
        _ => {
            let mut own = vec!["Mana Confluence"; 7];
            own.push(b);
            let mut g = make(db, n, &own, &[], &[n], &[]);
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            let id = find(&g, b);
            for _ in 0..30 {
                if g.paired_with(id).is_some() {
                    break;
                }
                let (who, a) = scenario::default_answer(&g).unwrap();
                let a = match g.pending() {
                    Decision::PickCards { options, .. } if options.contains(&id) => {
                        Action::PickCards { cards: vec![id] }
                    }
                    Decision::PickOptions { .. } => Action::yes(true),
                    Decision::PickTargets { .. } => Action::PickTargets {
                        targets: vec![Target::Object(id)],
                    },
                    _ => a,
                };
                g.submit(who, a).unwrap();
            }
            let partner = find(&g, n);
            assert_eq!(g.paired_with(id), Some(partner));
            assert!(g.card_view(id).power.unwrap() > 2 || !g.card_view(id).keywords.is_empty());
            g.dev(DevOp::Move {
                card: partner,
                zone: Zone::Exile,
                bottom: false,
            })
            .unwrap();
            g.refresh();
            assert!(g.paired_with(id).is_none());
            stats(&g, id, 2, 2);
            assert!(g.card_view(id).keywords.is_empty())
        }
    }
}
