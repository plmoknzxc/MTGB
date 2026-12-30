//! Independent thresholds from printed text. Compare both controllers and
//! exercise the same object as a condition changes whenever possible.
use super::*;
use mtg_engine::{
    card::{CardType, CounterKind, Keyword::*},
    decision::Opt,
    mana::Color,
    CardDb, ObjectId, Step,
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
    let back = "Trial Return";
    let artifact = "Trial Relic";
    let bear = "Runeclaw Bear";
    match n {
        "Alloy Golem" => {
            for color in [Color::W, Color::U, Color::B, Color::R, Color::G] {
                let mut g = make(db, n, &["Plains"; 6], &[], &[n], &[]);
                g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                    .unwrap();
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::PickOptions { .. })
                });
                let Decision::PickOptions { options, .. } = g.pending() else {
                    unreachable!()
                };
                assert_eq!(options.len(), 5);
                let k = options
                    .iter()
                    .position(|o| matches!(o,Opt::Color(c) if *c==color))
                    .unwrap();
                g.submit(A, Action::PickOptions { picks: vec![k] }).unwrap();
                let id = find(&g, n);
                let view = g.characteristics(id);
                assert_eq!(view.colors.len(), 1);
                assert!(view.colors.contains(&color) && view.types.has(CardType::Artifact));
                stats(&g, id, 4, 4)
            }
        }
        "Angelic Field Marshal" | "Thunderfoot Baloth" => {
            let angel = n == "Angelic Field Marshal";
            let p = if angel { 3 } else { 5 };
            let mut g = make(db, n, &[n, "Plains", "Test Ronin"], &[], &[back], &[]);
            let src = find(&g, n);
            stats(&g, src, p, p);
            let id = g.add_commander(A, db.get("Yoshimaru, Ever Faithful").unwrap());
            g.submit(A, Action::cast(id, vec![])).unwrap();
            resolve(&mut g);
            stats(&g, src, p + 2, p + 2);
            let id = find(&g, "Yoshimaru, Ever Faithful");
            g.submit(
                A,
                Action::cast(g.player(A).hand[0], vec![Target::Object(id)]),
            )
            .unwrap();
            advance(&mut g, |g| {
                g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
            });
            stats(&g, src, p, p)
        }
        "Angry Mob" | "Circle of the Moon Druid" => {
            let mut g = make(
                db,
                n,
                &[n, "Swamp"],
                &["Swamp", "Swamp", "Swamp", "Forest"],
                &[back],
                &[],
            );
            let src = find(&g, n);
            for player in [A, B, A] {
                main(&mut g, player, Step::Main1);
                let own = player == A;
                if n == "Angry Mob" {
                    let p = if own { 5 } else { 2 };
                    stats(&g, src, p, p);
                    assert!(g.card_view(src).keywords.contains(&Trample))
                } else {
                    let (p, t) = if own { (4, 2) } else { (2, 4) };
                    stats(&g, src, p, t);
                    let types = &g.characteristics(src).types;
                    assert_eq!(types.has_subtype("Bear"), own);
                    for kind in ["Human", "Elf", "Druid"] {
                        assert_eq!(types.has_subtype(kind), !own)
                    }
                }
            }
        }
        "Dauntless River Marshal" | "Jace's Sentinel" | "Erebos's Titan" => {
            let q = match n {
                "Dauntless River Marshal" => "Island",
                "Jace's Sentinel" => "Jace, Memory Adept",
                _ => bear,
            };
            let titan = n == "Erebos's Titan";
            let mut g = if titan {
                make(db, n, &[n, bear], &["Walking Corpse"], &[back], &[])
            } else {
                make(db, n, &[n, q], &[q, "Walking Corpse"], &[back], &[])
            };
            let src = find(&g, n);
            let blocker = find(&g, "Walking Corpse");
            for active in [true, false] {
                match n {
                    "Dauntless River Marshal" => {
                        stats(&g, src, 2 + i32::from(active), 1 + i32::from(active))
                    }
                    "Jace's Sentinel" => {
                        stats(&g, src, 1 + i32::from(active), 3);
                        assert_eq!(g.can_block(blocker, src), !active)
                    }
                    _ => assert_eq!(g.card_view(src).keywords.contains(&Indestructible), !active),
                }
                if active {
                    let id = if titan { blocker } else { find(&g, q) };
                    cast(&mut g, back, Some(id))
                }
            }
        }
        "Etched Champion" | "Ice-Fang Coatl" | "Nim Devourer" => {
            let sample = if n == "Ice-Fang Coatl" {
                "Snow-Covered Island"
            } else {
                artifact
            };
            for count in 0..=4 {
                let mut mine = vec![sample; count];
                mine.push(n);
                let mut g = make(db, n, &mine, &[sample; 4], &[back], &[]);
                let src = find(&g, n);
                let inspect = |g: &Game, c: i32| {
                    let v = g.card_view(src);
                    match n {
                        "Etched Champion" => {
                            stats(g, src, 2, 2);
                            assert_eq!(
                                v.keywords
                                    .iter()
                                    .any(|k| matches!(k, Protection(_) | ProtectionFrom(..))),
                                c >= 2
                            )
                        }
                        "Ice-Fang Coatl" => {
                            stats(g, src, 1, 1);
                            assert!(v.keywords.contains(&Flying));
                            assert_eq!(v.keywords.contains(&Deathtouch), c >= 3)
                        }
                        _ => stats(g, src, 4 + c, 1),
                    }
                };
                inspect(&g, count as i32);
                if count > 0 {
                    let id = find(&g, sample);
                    cast(&mut g, back, Some(id));
                    inspect(&g, count as i32 - 1)
                }
            }
        }
        "Manor Gargoyle" => {
            let mut g = make(db, n, &[n, "Plains"], &[], &[], &[]);
            let id = find(&g, n);
            for active in [false, true, false] {
                let v = g.card_view(id);
                stats(&g, id, 4, 4);
                assert_eq!(v.keywords.contains(&Defender), !active);
                assert_eq!(v.keywords.contains(&Indestructible), !active);
                assert_eq!(v.keywords.contains(&Flying), active);
                if active {
                    main(&mut g, B, Step::Main1)
                } else if g.active == A {
                    let a = g
                        .legal_actions_of_card(A, id)
                        .into_iter()
                        .find(|a| matches!(a, Action::Activate { .. }))
                        .unwrap();
                    g.submit(A, a).unwrap();
                    resolve(&mut g)
                }
            }
        }
        "Pelt Collector" | "Voice of the Blessed" => {
            let voice = n == "Voice of the Blessed";
            let mut g = make(db, n, &[n], &[], &[], &[]);
            let src = find(&g, n);
            for num in [0, 2, 3, 4, 9, 10, 11, 1] {
                std::sync::Arc::make_mut(&mut g.objects[src.0 as usize])
                    .counters
                    .insert(CounterKind::P1P1, num);
                g.refresh();
                let p = if voice { 2 + num } else { 1 + num };
                stats(&g, src, p, p);
                let v = g.card_view(src);
                assert_eq!(v.keywords.contains(&Trample), !voice && num >= 3);
                assert_eq!(v.keywords.contains(&Flying), voice && num >= 4);
                assert_eq!(v.keywords.contains(&Vigilance), voice && num >= 4);
                assert_eq!(v.keywords.contains(&Indestructible), voice && num >= 10)
            }
        }
        "Sightless Brawler" => {
            for bestow in [false, true] {
                let mut g = make(
                    db,
                    n,
                    &[
                        bear,
                        "Trial Soldier",
                        "Plains",
                        "Plains",
                        "Plains",
                        "Plains",
                        "Plains",
                    ],
                    &[],
                    &[n],
                    &[],
                );
                let host = find(&g, bear);
                let partner = find(&g, "Trial Soldier");
                let mut a = Action::cast(
                    g.player(A).hand[0],
                    if bestow {
                        vec![Target::Object(host)]
                    } else {
                        vec![]
                    },
                );
                if let Action::Cast { choices, .. } = &mut a {
                    choices.bestow = bestow
                }
                g.submit(A, a).unwrap();
                resolve(&mut g);
                let src = find(&g, n);
                let id = if bestow {
                    assert_eq!(g.obj(src).attached_to, Some(host));
                    stats(&g, host, 5, 4);
                    host
                } else {
                    stats(&g, src, 3, 2);
                    main(&mut g, B, Step::Main1);
                    src
                };
                advance(&mut g, |g| {
                    g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                let attack = |ids: &[ObjectId]| Action::DeclareAttackers {
                    attackers: ids.iter().map(|&c| (c, Target::Player(B))).collect(),
                };
                assert!(g.submit(A, attack(&[id])).is_err());
                g.submit(A, attack(&[id, partner])).unwrap();
            }
        }
        "Syndicate Infiltrator" => {
            let costs = [
                "Plains",
                artifact,
                bear,
                "Divination",
                "Rumbling Baloth",
                "Serra Angel",
            ];
            for total in 0..=6 {
                let mut cards = costs[..total].to_vec();
                if total > 0 {
                    cards.extend([costs[0]; 6])
                }
                let g = make(db, n, &[n], &[], &[], &cards);
                let id = find(&g, n);
                let p = if total >= 5 { 5 } else { 3 };
                stats(&g, id, p, p);
                assert!(g.card_view(id).keywords.contains(&Flying))
            }
        }
        "Syr Elenora, the Discerning" => {
            let mut g = make(db, n, &[n, bear], &[], &[back, "Trial Draw"], &[]);
            let src = find(&g, n);
            let id = find(&g, bear);
            stats(&g, src, 2, 4);
            g.submit(
                A,
                Action::cast(g.player(A).hand[0], vec![Target::Object(id)]),
            )
            .unwrap();
            stats(&g, src, 1, 4);
            resolve(&mut g);
            stats(&g, src, 2, 4)
        }
        "Veteran Survivor" => {
            let mut g = make(db, n, &[n], &[], &[], &["Island", "Island", "Island"]);
            let src = find(&g, n);
            for hits in 1..=3 {
                advance(&mut g, |g| {
                    g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(src, Target::Player(B))],
                    },
                )
                .unwrap();
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::PickTargets { .. })
                });
                let id = g.player(A).graveyard[0];
                g.submit(
                    A,
                    Action::PickTargets {
                        targets: vec![Target::Object(id)],
                    },
                )
                .unwrap();
                main(&mut g, A, Step::Main2);
                assert_eq!(g.player(A).exile.len(), hits);
                let k = if hits >= 3 { 3 } else { 0 };
                stats(&g, src, 2 + k, 1 + k);
                assert_eq!(g.card_view(src).keywords.contains(&Hexproof), hits == 3)
            }
        }
        _ => panic!("missing condition for {n}"),
    }
}
