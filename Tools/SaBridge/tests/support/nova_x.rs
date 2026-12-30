//! Vary X with exact mana, then check every result on its own fixture.
use super::{token_mana, A, B};
use mtg_engine::{
    card::CounterKind, decision::Purpose, scenario, Action, CardDb, Decision, DevOp, Target,
};
use mtgb_sa::Printing;
use serde_json::json;

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    if p.name == "Begin the Invasion" {
        db.add_custom_card("Name:Trial Siege A\nManaCost:1\nTypes:Battle Siege\nDefense:5");
        db.add_custom_card("Name:Trial Siege B\nManaCost:1\nTypes:Battle Siege\nDefense:4");
    }
    for x in 0..=2 {
        trial(db, p, x)
    }
    if p.script.contains("K:Ravenous") {
        trial(db, p, 4);
        trial(db, p, 5)
    }
}
fn trial(db: &mut CardDb, p: &Printing, x: usize) {
    let n = p.name;
    let cost = p.script.lines().nth(1).unwrap()[9..].replace('X', &x.to_string());
    let mut lands = token_mana::lands(&cost);
    let mana = lands.len();
    let mut hand = vec![n];
    if matches!(n, "Abandon Hope" | "Recall") {
        hand.extend(["Forest", "Island"])
    }
    let bodies = ["Memnite", "Elite Vanguard", "Runeclaw Bear"];
    let mut grave = bodies.to_vec();
    let victim = "Rumbling Baloth";
    let mut enemies = vec![victim, "Wind Drake", "Ornithopter"];
    let mut library = vec!["Forest"; 10];
    let mut enemy_hand = vec!["Opt", "Shock"];
    let counter = matches!(n, "Logic Knot" | "Syncopate");
    match n {
        "Begin the Invasion" => library.extend(["Trial Siege A", "Trial Siege B"]),
        "Reshape" => {
            lands.push("Ornithopter");
            library.push(["Memnite", "Sol Ring", "Mind Stone"][x]);
        }
        "Uncage the Menagerie" => {
            library.extend(["Elite Vanguard", "Runeclaw Bear", "Grizzly Bears"])
        }
        "Nature's Rhythm" | "Rocco, Cabaretti Caterer" => library.push(bodies[x]),
        "Worldsoul's Rage" => grave = vec!["Forest", "Plains"],
        "Logic Knot" | "Syncopate" => {
            enemies.clear();
            enemy_hand = vec!["Memnite"];
            grave.clear()
        }
        "Saheeli's Directive" => library = vec!["Memnite"; 8],
        "Expansion Algorithm" => lands.push("Runeclaw Bear"),
        "Displacement Wave" => enemies = bodies.to_vec(),
        "Tropical Storm" => enemies = vec!["Air Elemental", "Ornithopter"],
        _ => (),
    }
    let spec = serde_json::from_value(json!({"name":n,"players":[
 {"battlefield":lands,"hand":hand,"graveyard":grave,"library":library},
 {"battlefield":enemies,"hand":enemy_hand,"library":["Forest","Island","Forest","Island"]}],
 "start":{"turn":4,"active":usize::from(counter),"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let id = g.player(A).hand[0];
    if counter {
        g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
            .unwrap();
        g.submit(B, Action::Pass).unwrap();
    }
    if n == "Full Flowering" {
        g.dev(DevOp::Token {
            owner: A,
            def: db.get("Memnite").unwrap(),
            count: 1,
        })
        .unwrap();
    }
    if n == "Expansion Algorithm" {
        g.dev(DevOp::Counters {
            card: g.battlefield[mana],
            kind: CounterKind::P1P1,
            delta: 1,
        })
        .unwrap();
    }
    let mut a = Action::cast(id, vec![]);
    let Action::Cast {
        ref mut choices, ..
    } = a
    else {
        unreachable!()
    };
    choices.x = x as u32;
    match n {
        "Abandon Hope" | "Fall of the Titans" | "Rakdos's Return" | "Reap Intellect"
        | "Worldsoul's Rage" => {
            choices.targets = vec![vec![Target::Player(B)]];
            if n == "Abandon Hope" {
                choices.discard = g.player(A).hand[1..1 + x].to_vec()
            }
        }
        "Death Denied"
        | "Rats' Feast"
        | "Return to the Ranks"
        | "Shattered Crypt"
        | "Wildest Dreams" => {
            choices.targets = vec![g.player(A).graveyard[..x]
                .iter()
                .copied()
                .map(Target::Object)
                .collect()]
        }
        "Distorting Wake" => {
            choices.targets = vec![g.battlefield[mana..mana + x]
                .iter()
                .copied()
                .map(Target::Object)
                .collect()]
        }
        "Logic Knot" | "Syncopate" => {
            choices.targets = vec![vec![Target::Object(g.stack[0].source)]]
        }
        "Profane Command" => {
            choices.modes = vec![0, 2];
            choices.targets = vec![
                vec![Target::Player(B)],
                vec![Target::Object(g.battlefield[mana])],
            ]
        }
        "Reshape" => choices.sacrifice = vec![g.battlefield[mana]],
        "Torch Breath" => choices.targets = vec![vec![Target::Object(g.battlefield[mana])]],
        _ => (),
    }
    let mut over = a.clone();
    if let Action::Cast { choices, .. } = &mut over {
        choices.x += 1
    }
    assert!(g.check_action(A, &over).is_err(), "{n} X={x} overspent");
    g.submit(A, a).unwrap_or_else(|e| panic!("{n} X={x} {e:?}"));
    assert_eq!(
        g.stack
            .iter()
            .find(|s| g.obj(s.source).card.name == n)
            .unwrap()
            .x,
        x as u32
    );
    assert_eq!(
        g.battlefield
            .iter()
            .take(mana)
            .filter(|&&o| g.obj(o).tapped)
            .count(),
        mana,
        "{n}"
    );
    for _ in 0..70 {
        if matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty() {
            break;
        }
        let (who, a) = match g.pending() {
            Decision::PickCards {
                player,
                mut options,
                max,
                ..
            } => {
                if n == "Recall" {
                    options.sort_by_key(|&o| !bodies.contains(&g.obj(o).card.name.as_str()))
                }
                (
                    player,
                    Action::PickCards {
                        cards: options.into_iter().take(max).collect(),
                    },
                )
            }
            Decision::PickOptions {
                player,
                purpose: Purpose::Optional,
                ..
            } => (player, Action::PickOptions { picks: vec![0] }),
            Decision::PickTargets {
                player,
                options,
                max,
                ..
            } if n == "Expansion Algorithm" => (
                player,
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                },
            ),
            _ => {
                scenario::default_answer(&g).unwrap_or_else(|| panic!("{n} {x} {:?}", g.pending()))
            }
        };
        g.submit(who, a)
            .unwrap_or_else(|e| panic!("{n} X={x} {e:?}"));
    }
    assert!(
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
        "{n} X={x}"
    );
    let count = |name: &str| {
        g.battlefield
            .iter()
            .filter(|&&c| g.obj(c).card.name == name && g.obj(c).controller == A)
            .count()
    };
    let find = |name: &str| {
        *g.battlefield
            .iter()
            .find(|&&c| g.obj(c).card.name == name)
            .expect(name)
    };
    let a = g.player(A);
    let b = g.player(B);
    match n {
        "Abandon Hope" => {
            assert_eq!(a.hand.len(), 2 - x);
            assert_eq!(b.hand.len(), 2 - x);
            assert_eq!(b.graveyard.len(), x)
        }
        "Ascend from Avernus"
        | "Rally the Ancestors"
        | "Immortal Servitude"
        | "Return to the Ranks" => {
            for (mv, t) in bodies.iter().enumerate() {
                assert_eq!(
                    count(t),
                    usize::from(match n {
                        "Immortal Servitude" => mv == x,
                        "Return to the Ranks" => mv < x,
                        _ => mv <= x,
                    }),
                    "{n} {t} X={x}"
                )
            }
        }
        "Begin the Invasion" => assert_eq!(count("Trial Siege A") + count("Trial Siege B"), x),
        "Death Denied" | "Shattered Crypt" | "Wildest Dreams" => {
            assert_eq!(a.hand.len(), x);
            assert_eq!(
                a.life,
                if n == "Shattered Crypt" {
                    20 - x as i32
                } else {
                    20
                }
            );
        }
        "Displacement Wave" => {
            assert_eq!(b.hand.len(), 3 + x);
            for (mv, name) in bodies.iter().enumerate() {
                assert_eq!(b.hand.iter().any(|&c| g.obj(c).card.name == *name), mv <= x);
            }
        }
        "Distorting Wake" => assert_eq!(b.hand.len(), 2 + x),
        "Expansion Algorithm" => {
            assert_eq!(g.card_view(find("Runeclaw Bear")).power, Some(3 + x as i32))
        }
        "Fall of the Titans" => assert_eq!(b.life, 20 - x as i32),
        "Festival of the Guildpact" => {
            assert_eq!(a.hand.len(), 1);
            let shock = g.create_card(A, db.get("Shock").unwrap(), mtg_engine::Zone::Hand);
            g.dev(DevOp::Mana {
                player: A,
                colors: vec![3],
                amount: 1,
            })
            .unwrap();
            g.submit(A, Action::cast(shock, vec![Target::Player(A)]))
                .unwrap();
            for player in [A, B] {
                g.submit(player, Action::Pass).unwrap();
            }
            assert_eq!(g.player(A).life, 18 + x as i32)
        }
        "Full Flowering" => assert_eq!(count("Memnite"), 1 + x),
        "Logic Knot" | "Syncopate" => {
            assert_eq!(g.battlefield.len(), mana + usize::from(x == 0));
            assert_eq!(b.exile.len(), usize::from(x > 0 && n == "Syncopate"));
            assert_eq!(b.graveyard.len(), usize::from(x > 0 && n == "Logic Knot"))
        }
        "Nature's Rhythm" | "Rocco, Cabaretti Caterer" => assert_eq!(count(bodies[x]), 1),
        "Profane Command" => {
            assert_eq!(b.life, 20 - x as i32);
            assert_eq!(g.card_view(find(victim)).power, Some(4 - x as i32))
        }
        "Rakdos's Return" => {
            assert_eq!(b.life, 20 - x as i32);
            assert_eq!(b.hand.len(), 2 - x)
        }
        "Rats' Feast" => assert_eq!(a.exile.len(), x),
        "Reap Intellect" => {
            assert_eq!(b.exile.len(), x);
            assert_eq!(b.hand.len(), 2 - x)
        }
        "Recall" => {
            assert_eq!(a.hand.len(), 2);
            assert_eq!(
                a.hand
                    .iter()
                    .filter(|&&c| bodies.contains(&g.obj(c).card.name.as_str()))
                    .count(),
                x
            );
            assert_eq!(a.exile.len(), 1)
        }
        "Reshape" => {
            assert_eq!(count(["Memnite", "Sol Ring", "Mind Stone"][x]), 1);
            assert!(a
                .graveyard
                .iter()
                .any(|&o| g.obj(o).card.name == "Ornithopter"))
        }
        "Saheeli's Directive" => assert_eq!(count("Memnite"), x),
        "Torch Breath" => assert_eq!(g.obj(find(victim)).damage, x as i32),
        "Tropical Storm" => {
            assert_eq!(g.obj(find("Air Elemental")).damage, x as i32 + 1);
            assert_eq!(b.graveyard.len(), usize::from(x == 2))
        }
        "Uncage the Menagerie" => assert_eq!(a.hand.len(), x),
        "Worldsoul's Rage" => {
            assert_eq!(b.life, 20 - x as i32);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).controller == A && g.obj(c).tapped)
                    .count(),
                mana + x
            )
        }
        "Aberrant" if x == 0 => {
            assert_eq!(count(n), 0);
            assert!(a.graveyard.iter().any(|&c| g.obj(c).card.name == n))
        }
        "Aberrant" | "Hormagaunt Horde" => {
            assert_eq!(
                g.obj(find(n))
                    .counters
                    .get(&CounterKind::P1P1)
                    .copied()
                    .unwrap_or(0),
                x as i32
            );
            assert_eq!(a.hand.len(), usize::from(x >= 5))
        }
        "Fractal Harness" => {
            let t = g.obj(find(n)).attached_to;
            assert_eq!(t.is_some(), x > 0);
            if let Some(t) = t {
                assert!(g.obj(t).token);
                assert_eq!(g.card_view(t).power, Some(x as i32))
            }
        }
        _ => panic!("unreviewed X spell {n}"),
    }
}
