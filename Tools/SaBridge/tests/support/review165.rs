use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
use mtgb_sa::{catalog_db, Printing};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const BEAR: &str = "Runeclaw Bear";
const JACE: &str = "Jace, Memory Adept";
fn step(g: &mut Game) {
    match g.pending() {
        Decision::PickTargets {
            player, options, ..
        } if options.contains(&Target::Player(B)) => {
            g.submit(
                player,
                Action::PickTargets {
                    targets: vec![Target::Player(B)],
                },
            )
            .unwrap();
            return;
        }
        Decision::PickCards {
            player,
            options,
            max: 1,
            ..
        } if !options.is_empty() => {
            g.submit(
                player,
                Action::PickCards {
                    cards: vec![options[0]],
                },
            )
            .unwrap();
            return;
        }
        _ => (),
    }
    let (who, a) = scenario::default_answer(g).unwrap();
    g.submit(who, a).unwrap();
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..120 {
        if done(g) {
            return;
        }
        step(g)
    }
    panic!("timeout {:?}", g.pending())
}
fn drain(g: &mut Game) {
    until(g, |g| {
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { player: A })
    })
}
fn cast(g: &mut Game, targets: Vec<Target>) {
    let id = g.player(A).hand[0];
    g.submit(A, Action::cast(id, targets)).unwrap();
    drain(g)
}
fn act(g: &mut Game, id: ObjectId, i: usize) {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{index,..} if *index==i))
        .expect("no activation");
    g.submit(A, a).unwrap();
    drain(g)
}
fn has(g: &Game, ids: &[ObjectId], n: &str) -> bool {
    ids.iter().any(|&id| g.obj(id).card.name == n)
}
fn power(g: &Game, id: ObjectId) -> i32 {
    g.card_view(id).power.unwrap()
}
fn make(
    db: &mut CardDb,
    hand: &[&str],
    bf: &[&str],
    yard: &[&str],
    lib: &[&str],
    opp: &[&str],
) -> Game {
    let state=serde_json::from_value(json!({"name":"supplement","players":[
{"hand":hand,"battlefield":bf,"library":lib,"graveyard":yard},
{"hand":[BEAR,"Forest"],"battlefield":opp,"library":[BEAR,BEAR,"Island","Forest","Island","Forest"],"life":11}],
"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    if hand.iter().chain(bf).any(|s| {
        matches!(
            *s,
            "Oko, Lord of the Fae"
                | "Salvaged Imitations"
                | "Change the Narrative"
                | "Bend Mortal Limits"
                | "Boisterous Clique"
                | "Diabolic Formula"
                | "Selfless Germinator"
                | "Searing Soloist"
                | "Paradox Kraken"
        )
    }) {
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            catalog_db(&[]),
        )));
    }
    g
}
pub fn verify(db: &mut CardDb, p: &Printing) {
    let n = p.name;
    let lib = ["Forest", "Island", "Swamp", "Mountain", "Plains", "Island"];
    let land = [
        "Plains", "Island", "Swamp", "Mountain", "Forest", "Plains", "Island", "Swamp", "Mountain",
        "Forest",
    ];
    let mut g = make(db, &[n], &land, &[], &lib, &[]);
    match n {
        "Asymmetry Sage" | "Doctor Strange, Master of Magic" | "Killian, Spotlight Chaser" => {
            g = make(
                db,
                &["Shock"],
                &[n, "Mountain"],
                &[],
                &[BEAR, "Island", "Forest"],
                &[],
            );
            let id = g.battlefield[0];
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            cast(&mut g, vec![Target::Player(B)]);
            assert_eq!(g.player(B).life, 9);
            if n.starts_with("Killian") {
                assert!(has(&g, &g.player(A).hand, BEAR));
                until(&mut g, |g| g.turn == 6);
                assert!(has(&g, &g.player(A).graveyard, BEAR));
            } else {
                assert_eq!(power(&g, id), 3);
                if n.starts_with("Doctor") {
                    act(&mut g, id, 0);
                    assert_eq!(g.player(A).hand.len(), 1);
                }
                until(&mut g, |g| g.turn == 6);
                assert_eq!(power(&g, id), if n.starts_with("Doctor") { 2 } else { 0 });
            }
        }
        "Avoided Stairwurm" => {
            for count in [0, 2, 5] {
                g = make(db, &[n], &["Swamp"], &[], &vec![BEAR; count], &[]);
                cast(&mut g, vec![]);
                if count == 5 {
                    assert!(has(&g, &g.player(A).graveyard, n))
                } else {
                    assert_eq!(power(&g, g.battlefield[1]), 5 - count as i32)
                }
            }
        }
        "Banescale Serpent" => {
            cast(&mut g, vec![]);
            let id = *g.battlefield.last().unwrap();
            let k = format!("{:?}", g.card_view(id).keywords);
            assert!(
                g.memory(id)
                    .unwrap()
                    .stored
                    .keys()
                    .any(|k| k.contains("Bear")),
                "{:?}",
                g.memory(id).unwrap().stored
            );
            assert!(k.contains("NotedType") && k.contains("Instant"), "{k}");
        }
        "Beta Ray Bill" => {
            g = make(
                db,
                &["Giant Growth", "Giant Growth"],
                &[n, "Forest", "Forest"],
                &[],
                &lib,
                &[],
            );
            let id = g.battlefield[0];
            for a in [6, 9] {
                cast(&mut g, vec![Target::Object(id)]);
                assert_eq!(power(&g, id), a)
            }
        }
        "Bend Mortal Limits" | "Boisterous Clique" => {
            cast(
                &mut g,
                if n.starts_with("Bend") {
                    vec![Target::Player(B)]
                } else {
                    vec![]
                },
            );
            assert!(has(&g, &g.player(B).exile, BEAR));
            if n.starts_with("Bend") {
                assert!(has(&g, &g.player(A).graveyard, BEAR))
            } else {
                assert!(has(&g, &g.player(B).hand, "Mind Stone"))
            }
        }
        "Change the Narrative" => {
            cast(&mut g, vec![]);
            until(&mut g, |g| g.turn == 7 && !g.player(A).hand.is_empty());
            let id = g.player(A).hand[0];
            assert!(format!("{:?}", g.obj(id).card.types).contains("Planeswalker"));
            assert!(format!("{:?}", g.card_view(id).keywords).contains("Prismatic"))
        }
        "Diabolic Formula" => {
            for (yard, expected) in [
                (vec!["Shock"], Some(1)),
                (vec![BEAR], None),
                (vec!["Stone Rain"], Some(3)),
                (vec!["Stone Rain", "Shock", BEAR], Some(3)),
            ] {
                g = make(db, &["Tormod's Crypt"], &[n], &yard, &lib, &[]);
                cast(&mut g, vec![]);
                let id = g.battlefield[1];
                g.submit(
                    A,
                    Action::Activate {
                        source: id,
                        index: 0,
                        choices: mtg_engine::decision::Choices {
                            targets: vec![vec![Target::Player(A)]],
                            ..Default::default()
                        },
                    },
                )
                .unwrap();
                // The full catalogue includes 0/0s such as Slag Fiend. State-based
                // actions can move them before a player receives priority. Trace
                // the graveyard incarnation to the conjured battlefield object.
                until(&mut g, |g| g.battlefield.len()==2 ||
                    g.stack.is_empty() && matches!(g.pending(),Decision::Priority{player:A}));
                assert_eq!(g.player(A).exile.len(),yard.len()+1);
                if let Some(mv) = expected {
                    let made = match (g.battlefield.as_slice(),g.player(A).graveyard.as_slice()) {
                        ([_,id],[]) => *id,
                        ([_],[dead]) => {
                            let former=g.obj(*dead).moved_from.expect("creature must have entered");
                            assert_eq!(g.obj(*dead).card.name,g.obj(former).card.name);
                            former
                        }
                        _=>panic!("unexpected conjure result for {yard:?}"),
                    };
                    assert_eq!(g.obj(made).controller,A);
                    // Formula chooses a creature *card*. Devotion can change
                    // the permanent's types as soon as it enters (Pharika).
                    assert!(g.obj(made).card.types.has(mtg_engine::card::CardType::Creature));
                    if g.obj(made).card.name == "Pharika, God of Affliction" {
                        assert!(g.battlefield.contains(&made));
                        assert!(!g.is_creature(made));
                    }
                    assert_eq!(g.obj(made).card.mana_cost.mana_value(),mv);
                    drain(&mut g);
                    if g.obj(made).card.name=="Phyrexian Dreadnought" {
                        assert!(g.player(A).graveyard.iter().any(|&i|g.obj(i).moved_from==Some(made)));
                    }
                } else {
                    assert_eq!(g.battlefield.len(),1);
                    assert!(g.player(A).graveyard.is_empty());
                }
            }
        }
        "Dina, Flesh Sower" => {
            g = make(db, &["Shock", BEAR], &[n, "Mountain"], &[], &lib, &[]);
            let id = g.battlefield[0];
            cast(&mut g, vec![Target::Object(id)]);
            let h = g.player(A).hand[0];
            assert_eq!(power(&g, h), 3);
            assert!(format!("{:?}", g.card_view(h).keywords).contains("Trample"))
        }
        "Gargantos, the Endbringer" => {
            cast(&mut g, vec![]);
            let id = *g.battlefield.last().unwrap();
            assert_eq!(power(&g, id), 3);
            until(&mut g, |g| g.turn == 7 && !g.player(A).hand.is_empty());
            assert_eq!(power(&g, id), 6)
        }
        "Hela's Arcanum" => {
            g = make(db, &[n], &land, &[], &lib, &[BEAR]);
            let id = g.player(A).hand[0];
            g.submit(
                A,
                Action::Cast {
                    card: id,
                    choices: mtg_engine::decision::Choices {
                        modes: vec![2],
                        ..Default::default()
                    },
                },
            )
            .unwrap();
            drain(&mut g);
            assert!(has(&g, &g.player(B).graveyard, BEAR))
        }
        "Oko, Lord of the Fae" | "Quintorius, Fate Splitter" => {
            cast(&mut g, vec![]);
            let id = *g.battlefield.last().unwrap();
            let oko = n.starts_with("Oko");
            act(&mut g, id, if oko { 1 } else { 2 });
            assert_eq!(
                power(&g, *g.battlefield.last().unwrap()),
                if oko { 2 } else { 3 }
            );
            if !oko {
                act(&mut g, id, 0);
                assert_eq!(g.player(A).life, 23);
                g = make(db, &[n], &land, &[], &[n, JACE, "Island"], &[]);
                cast(&mut g, vec![]);
                let id = *g.battlefield.last().unwrap();
                act(&mut g, id, 1);
                assert!(has(&g, &g.player(A).hand, JACE));
            } else {
                g = make(db, &[n], &land, &[], &lib, &["Asymmetry Sage"]);
                cast(&mut g, vec![]);
                let id = *g.battlefield.last().unwrap();
                let target = g.battlefield[10];
                assert!(!g.card_view(target).keywords.is_empty());
                g.submit(
                    A,
                    Action::Activate {
                        source: id,
                        index: 0,
                        choices: mtg_engine::decision::Choices {
                            targets: vec![vec![Target::Object(target)]],
                            ..Default::default()
                        },
                    },
                )
                .unwrap();
                drain(&mut g);
                assert!(g.card_view(target).keywords.is_empty());
                g = make(db, &[n], &land, &[], &lib, &[]);
                cast(&mut g, vec![]);
                let id = *g.battlefield.last().unwrap();
                let c = std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                    .counters
                    .values_mut()
                    .next()
                    .unwrap();
                *c = 7;
                act(&mut g, id, 2);
                assert!(has(&g, &g.mem.command, "Emblem — Oko Lord of the Fae"));
                until(&mut g, |g| g.turn == 7 && g.step == mtg_engine::Step::Main1);
                assert!(
                    g.battlefield
                        .iter()
                        .any(|&id| format!("{:?}", g.obj(id).card.types).contains("Planeswalker"))
                        || g.player(A).exile.len() == 1
                );
            }
        }
        "Paradox Kraken" => {
            g = make(
                db,
                &["Stone Rain"],
                &["Island", "Forest", "Mountain", "Island", "Island"],
                &[n, "Forest"],
                &["Island"],
                &[],
            );
            let id = g.player(A).graveyard[0];
            act(&mut g, id, 0);
            assert!(has(&g, &g.battlefield, n))
        }
        "Penance Stare" => {
            g = make(db, &[n], &["Plains", BEAR], &[], &lib, &[]);
            let id = g.battlefield[1];
            let a = Action::cast(g.player(A).hand[0], vec![Target::Object(id)]);
            assert!(g.clone().submit(A, a.clone()).is_err());
            until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            g.submit(A, a).unwrap();
            drain(&mut g);
            assert!(has(&g, &g.player(A).graveyard, BEAR))
        }
        "Potential Horizon" => {
            let id = g.player(A).hand[0];
            g.submit(
                A,
                Action::PlayLand {
                    card: id,
                    back: false,
                },
            )
            .unwrap();
            let id = *g.battlefield.last().unwrap();
            assert!(g.obj(id).tapped);
            until(&mut g, |g| g.turn == 7 && !g.player(A).hand.is_empty());
            act(&mut g, id, 0);
            assert!(has(&g, &g.player(A).graveyard, n));
            assert_eq!(g.battlefield.len(), 11)
        }
        "Prophet of the Planeswalker" => {
            g = make(db, &[n, JACE], &land, &[], &lib, &[]);
            cast(&mut g, vec![]);
            cast(&mut g, vec![]);
            let id = *g.battlefield.last().unwrap();
            act(&mut g, id, 0);
            assert!(
                format!("{:?}", g.obj(id).counters).contains("6"),
                "{:?}",
                g.obj(id).counters
            )
        }
        "Rise from the Nether" => {
            g = make(
                db,
                &[n],
                &land,
                &["Shock", BEAR, "Island", "Mind Stone"],
                &lib,
                &[],
            );
            cast(&mut g, vec![]);
            assert_eq!(g.battlefield.len(), 12);
            for &id in &g.battlefield[10..] {
                assert_eq!(power(&g, id), 3);
                assert_eq!(g.card_view(id).toughness, Some(1))
            }
        }
        "Salvaged Imitations" => {
            let id = g.player(A).hand[0];
            assert!(g.clone().submit(A, Action::cast(id, vec![])).is_err());
            g.submit(
                A,
                Action::Cast {
                    card: id,
                    choices: mtg_engine::decision::Choices {
                        x: 2,
                        ..Default::default()
                    },
                },
            )
            .unwrap();
            drain(&mut g);
            // Gold Pan creates an extra Treasure on entry. Only conjured
            // artifact cards count toward the X=2 mana value sequence.
            let mut artifacts = Vec::new();
            let mut treasures = 0;
            let mut pans = 0;
            for &id in &g.battlefield[land.len()..] {
                let obj = g.obj(id);
                assert_eq!(obj.controller, A);
                assert!(g.chars(id).is(mtg_engine::card::CardType::Artifact));
                if obj.token {
                    assert!(obj.card.types.has_subtype("Treasure"));
                    treasures += 1;
                } else {
                    artifacts.push(obj.card.mana_cost.mana_value());
                    pans += usize::from(obj.card.name == "Gold Pan");
                }
            }
            assert_eq!(artifacts, [1, 2]);
            assert_eq!(treasures, pans);
        }
        "Aria of Flame" => {
            g = make(db, &[n, "Shock"], &land, &[], &lib, &[]);
            cast(&mut g, vec![]);
            assert_eq!(g.player(B).life, 21);
            cast(&mut g, vec![Target::Player(B)]);
            assert_eq!(g.player(B).life, 18)
        }
        "Seed of Hope" => {
            g = make(db, &[n], &land, &[], &[BEAR, "Shock", "Forest"], &[]);
            cast(&mut g, vec![]);
            assert_eq!(g.player(A).life, 22);
            assert!(has(&g, &g.player(A).hand, BEAR));
            assert!(has(&g, &g.player(A).graveyard, "Shock"))
        }
        "Searing Soloist" => {
            g = make(db, &[n, "Shock"], &["Mountain"; 5], &[], &lib, &[]);
            cast(&mut g, vec![]);
            assert!(has(&g, &g.battlefield, "Aria of Flame"));
            cast(&mut g, vec![Target::Player(B)]);
            assert_eq!(g.player(B).life, 16)
        }
        "Selfless Germinator" => {
            cast(&mut g, vec![]);
            let id = *g.battlefield.last().unwrap();
            act(&mut g, id, 0);
            assert!(has(&g, &g.player(A).hand, "Seed of Hope"));
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })))
        }
        "Sparks Ablaze" => {
            g = make(
                db,
                &[n, JACE],
                &["Mountain", "Island", "Island", "Forest", "Forest"],
                &[],
                &lib,
                &[BEAR],
            );
            let target = *g.battlefield.last().unwrap();
            cast(&mut g, vec![Target::Object(target)]);
            assert!(has(&g, &g.player(B).exile, BEAR));
            cast(&mut g, vec![]);
            assert!(has(&g, &g.battlefield, JACE))
        }
        "The Bloodbile Swarm" => {
            g = make(db, &["Forest"], &[n, BEAR, "Swamp"], &[], &lib, &[]);
            let id = g.battlefield[1];
            act(&mut g, id, 0);
            assert!(has(&g, &g.player(A).exile, BEAR));
            assert_eq!(g.player(A).hand.len(), 1)
        }
        "The Darkhold" => {
            g = make(db, &[n, "Shock"], &land, &[], &lib, &[]);
            cast(&mut g, vec![]);
            let id = *g.battlefield.last().unwrap();
            act(&mut g, id, 0);
            assert_eq!(g.player(A).hand.len(), 2);
            assert_eq!(g.player(A).life, 18);
            until(&mut g, |g| g.turn == 7 && g.step == mtg_engine::Step::Main1);
            drain(&mut g);
            act(&mut g, id, 1);
            assert_eq!(g.player(A).life, 11)
        }
        _ => panic!("unreviewed {n}"),
    }
}
