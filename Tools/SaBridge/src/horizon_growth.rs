//! Secondary growth triggers, observed independently from the primary lane.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    DevOp,
    Target::{self, Object as O, Player as P},
};

fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn advance(g: &mut Game, aim: Target, done: impl Fn(&Game) -> bool) {
    for _ in 0..128 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::yes(true),
            Decision::PickTargets {
                mut options, max, ..
            } => {
                // Pizzasaur puts counters on our bear, then destroys the opposing bear.
                let choice = match aim {
                    O(id)
                        if g.battlefield.contains(&id)
                            && count(g, id) > 0
                            && options.contains(&O(field(g, B, "Runeclaw Bear"))) =>
                    {
                        O(field(g, B, "Runeclaw Bear"))
                    }
                    _ => aim,
                };
                options.sort_by_key(|t| *t != choice);
                options.truncate(max);
                Action::PickTargets { targets: options }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.sort_by_key(|&id| O(id) != aim);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        g.submit(g.pending().player().unwrap(), a).unwrap();
    }
    panic!("decision loop {:?}", g.pending())
}
fn run(g: &mut Game, a: Action, aim: Target) {
    g.submit(A, a).unwrap();
    advance(g, aim, quiet)
}
fn cast(g: &mut Game, targets: Vec<Target>, aim: Target) {
    let id = g.player(A).hand[0];
    run(g, Action::cast(id, targets), aim)
}
fn activate(g: &mut Game, id: ObjectId, t: Option<Target>, x: u32, aim: Target) {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| match a {
            Action::Activate { choices, .. } => {
                choices.x == x
                    && t.map_or(true, |u| choices.targets.iter().flatten().any(|&p| p == u))
            }
            _ => false,
        })
        .expect("legal activation");
    run(g, a, aim)
}
fn field(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, id: ObjectId) -> i32 {
    assert!(g.battlefield.contains(&id));
    g.obj(id)
        .counters
        .get(&CounterKind::P1P1)
        .copied()
        .unwrap_or(0)
}
fn power(g: &Game, id: ObjectId) -> i32 {
    assert!(g.battlefield.contains(&id));
    g.card_view(id).power.unwrap()
}

pub(super) fn check(db: &mut mtg_engine::CardDb, n: &str) {
    let mut board = vec![
        "Memnite",
        "Runeclaw Bear",
        "Plains",
        "Forest",
        "Swamp",
        "Mountain",
        "Island",
        "Swamp",
        "Mountain",
        "Forest",
    ];
    let mut hand = vec![];
    let mut enters = false;
    match n {
        "Diregraf Colossus"
        | "Grakmaw, Skyclave Ravager"
        | "Rescue, Pepper Potts"
        | "Dimension X Pizzasaur"
        | "Hunter of Eyeblights" => {
            hand.push(n);
            enters = true;
        }
        "Jackal, Genius Geneticist" => hand.push("Elite Vanguard"),
        "Ensign Harry Kim, Operations" => hand.push("Rumbling Baloth"),
        "Guru Pathik" => hand.push("Environmental Sciences"),
        "Marauding Raptor" => hand.push("Surly Badgersaur"),
        "Arius, Flyby Trawler"
        | "Surly Badgersaur"
        | "Brallin, Skyshark Rider"
        | "Rankle, Pitiless Trickster" => {
            hand.extend(["Mind Rot", "Walking Corpse", "Runeclaw Bear"])
        }
        "Psemilla, Meletian Poet" => board.extend(["Glorious Anthem"; 5]),
        "Worf, Honor-Bound Warrior" => board.push("Rumbling Baloth"),
        "Gandalf, Shadow's Foe" => hand.push("Forest"),
        "Equilibrium Adept" => hand.extend(["Memnite", "Memnite"]),
        "Benthicore" => board.extend(["Merfolk of the Pearl Trident"; 2]),
        "Anti-Venom, Horrifying Healer"
        | "Dragonsguard Elite"
        | "Soul Shredder"
        | "Syr Ginger, the Meal Ender"
        | "War Elemental" => hand.push("Shock"),
        "Boommobile"
        | "Dutiful Knowledge Seeker"
        | "Qala, Ajani's Pridemate"
        | "Ravenous Squirrel"
        | "Spawn of Mayhem"
        | "Sutina, Speaker of the Tajuru"
        | "Trophy Hunter" => {}
        _ => panic!("missing growth trigger {n}"),
    }
    if !enters {
        board.push(n)
    }
    if n == "Grakmaw, Skyclave Ravager" {
        hand.push("Shock")
    }
    let fixture = serde_json::json!({
        "name": n,
        "players": [
            {
                "hand": hand, "battlefield": board,
                "graveyard": ["Walking Corpse", "Forest", "Walking Corpse"],
                "life": 11, "library": vec!["Forest"; 16]
            },
            {
                "battlefield": ["Wind Drake", "Runeclaw Bear"],
                "library": vec!["Island"; 12]
            }
        ],
        "start": {"active": 0, "turn": 4, "phase": "main1"}
    });
    let mut g = mtg_engine::scenario::build(db, &serde_json::from_value(fixture).unwrap()).unwrap();
    let bear = field(&g, A, "Runeclaw Bear");
    let bot = field(&g, A, "Memnite");
    let drake = field(&g, B, "Wind Drake");
    let enemy = field(&g, B, "Runeclaw Bear");
    assert_eq!(count(&g, bear) + count(&g, enemy), 0);
    if enters {
        let aim = match n {
            "Hunter of Eyeblights" => enemy,
            "Rescue, Pepper Potts" => bot,
            _ => bear,
        };
        cast(&mut g, vec![], O(aim));
    }
    let id = field(&g, A, n);
    let c = count(&g, id);
    match n {
        "Diregraf Colossus" => {
            assert_eq!(c, 2);
            assert_eq!(power(&g, id), 4)
        }
        "Grakmaw, Skyclave Ravager" => {
            assert_eq!(c, 3);
            g.dev(DevOp::Counters {
                card: bot,
                kind: CounterKind::P1P1,
                delta: 1,
            })
            .unwrap();
            g.refresh();
            assert_eq!(count(&g, bot), 1);
            cast(&mut g, vec![O(bot)], O(bot));
            assert!(!g.battlefield.contains(&bot));
            assert_eq!(count(&g, id), 4)
        }
        "Rescue, Pepper Potts" => {
            assert_eq!(c, 1);
            assert_eq!(g.player(A).hand.len(), 1);
            assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Memnite")
        }
        "Dimension X Pizzasaur" => {
            assert_eq!(count(&g, bear), 2);
            assert!(!g.battlefield.contains(&enemy));
            assert_eq!(c, 0)
        }
        "Hunter of Eyeblights" => {
            assert_eq!(count(&g, enemy), 1);
            assert_eq!(count(&g, bear), 0);
            assert_eq!(c, 0)
        }
        "Guru Pathik" => {
            cast(&mut g, vec![], O(bear));
            assert_eq!(count(&g, bear), 1);
            assert_eq!(count(&g, id), 0)
        }
        "Jackal, Genius Geneticist" | "Ensign Harry Kim, Operations" => {
            cast(&mut g, vec![], O(id));
            assert_eq!(count(&g, id), c + 1)
        }
        "Marauding Raptor" => {
            let p = power(&g, id);
            cast(&mut g, vec![], O(id));
            assert_eq!(g.obj(field(&g, A, "Surly Badgersaur")).damage, 2);
            assert_eq!(power(&g, id), p + 2);
            advance(&mut g, P(B), |g| g.active == B && quiet(g));
            assert_eq!(power(&g, id), p)
        }
        "Arius, Flyby Trawler"
        | "Surly Badgersaur"
        | "Brallin, Skyshark Rider"
        | "Rankle, Pitiless Trickster" => {
            let p = power(&g, id);
            cast(&mut g, vec![P(A)], P(A));
            assert!(g.player(A).hand.is_empty());
            if n == "Rankle, Pitiless Trickster" {
                assert_eq!(power(&g, id), p + 2);
                advance(&mut g, P(B), |g| g.active == B && quiet(g));
                assert_eq!(power(&g, id), p + 2)
            } else {
                assert_eq!(
                    count(&g, id),
                    c + if n == "Arius, Flyby Trawler" { 1 } else { 2 }
                );
                if n == "Brallin, Skyshark Rider" {
                    assert_eq!(g.player(B).life, 18)
                }
            }
        }
        "Psemilla, Meletian Poet"
        | "Worf, Honor-Bound Warrior"
        | "Sutina, Speaker of the Tajuru" => {
            let p = power(&g, id);
            advance(&mut g, O(bear), |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            if n == "Psemilla, Meletian Poet" {
                assert_eq!(power(&g, id), p + 4);
                assert_eq!(g.card_view(id).toughness, Some(p + 4));
                assert!(g.card_view(id).keywords.contains(&Keyword::Lifelink));
            } else {
                run(
                    &mut g,
                    Action::DeclareAttackers {
                        attackers: vec![(id, P(B))],
                    },
                    O(bear),
                );
                if n == "Sutina, Speaker of the Tajuru" {
                    assert_eq!(count(&g, bear), 1);
                    assert_eq!(count(&g, id), 0);
                    assert_eq!(g.player(A).hand.len(), 1);
                    return;
                }
                assert_eq!(power(&g, id), p * 2)
            }
            advance(&mut g, P(B), |g| g.active == B && quiet(g));
            assert_eq!(power(&g, id), p)
        }
        "Equilibrium Adept" => {
            cast(&mut g, vec![], O(id));
            assert!(!g.card_view(id).keywords.contains(&Keyword::DoubleStrike));
            cast(&mut g, vec![], O(id));
            assert!(g.card_view(id).keywords.contains(&Keyword::DoubleStrike));
            advance(&mut g, P(B), |g| g.active == B && quiet(g));
            assert!(!g.card_view(id).keywords.contains(&Keyword::DoubleStrike))
        }
        "Benthicore" => {
            g.dev(DevOp::Tap {
                card: id,
                tapped: true,
            })
            .unwrap();
            g.refresh();
            assert!(g.obj(id).tapped);
            activate(&mut g, id, None, 0, O(id));
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).card.name == "Merfolk of the Pearl Trident"
                        && g.obj(c).tapped)
                    .count(),
                2
            );
            assert!(!g.obj(id).tapped && g.card_view(id).keywords.contains(&Keyword::Shroud));
            advance(&mut g, P(B), |g| g.active == B && quiet(g));
            assert!(!g.card_view(id).keywords.contains(&Keyword::Shroud))
        }
        "Gandalf, Shadow's Foe" => {
            let card = g.player(A).hand[0];
            run(&mut g, Action::PlayLand { card, back: false }, P(A));
            assert_eq!(count(&g, id), c + 1);
            assert_eq!(g.player(A).hand.len(), 1)
        }
        "Anti-Venom, Horrifying Healer" => {
            cast(&mut g, vec![O(id)], O(id));
            assert_eq!(count(&g, id), c + 2);
            assert_eq!(g.obj(id).damage, 0)
        }
        "Dragonsguard Elite" | "War Elemental" => {
            cast(&mut g, vec![P(B)], P(B));
            assert_eq!(g.player(B).life, 18);
            assert_eq!(count(&g, id), c + if n == "War Elemental" { 2 } else { 1 })
        }
        "Soul Shredder" | "Syr Ginger, the Meal Ender" => {
            if n == "Soul Shredder" {
                activate(&mut g, id, None, 0, O(bear));
            }
            let p = power(&g, id);
            cast(&mut g, vec![O(bot)], O(bot));
            assert!(!g.battlefield.contains(&bot));
            assert_eq!(power(&g, id), p + 1);
            if n == "Soul Shredder" {
                assert_eq!(count(&g, id), c);
                advance(&mut g, P(B), |g| g.active == B && quiet(g));
                advance(&mut g, P(A), |g| {
                    g.active == A && g.step == Step::Main1 && quiet(g)
                });
                activate(&mut g, id, None, 0, O(bear));
                assert_eq!(power(&g, id), p + 1)
            } else {
                assert_eq!(count(&g, id), c + 1)
            }
        }
        "Boommobile" => {
            activate(&mut g, id, Some(P(B)), 2, P(B));
            assert_eq!(g.player(B).life, 18);
            assert_eq!(count(&g, id), c + 1)
        }
        "Dutiful Knowledge Seeker" => {
            let x = g.player(A).graveyard[0];
            activate(&mut g, id, Some(O(x)), 0, O(x));
            assert_eq!(g.player(A).library.len(), 17);
            assert_eq!(g.player(A).graveyard.len(), 2);
            assert_eq!(count(&g, id), c + 1)
        }
        "Qala, Ajani's Pridemate" | "Ravenous Squirrel" => {
            activate(&mut g, id, None, 0, O(bot));
            assert_eq!(g.player(A).life, 12);
            assert_eq!(count(&g, id), c + 1);
            if n == "Ravenous Squirrel" {
                assert!(!g.battlefield.contains(&bot));
                assert_eq!(g.player(A).hand.len(), 1)
            }
        }
        "Spawn of Mayhem" => {
            advance(&mut g, P(B), |g| g.active == B && quiet(g));
            advance(&mut g, P(B), |g| g.active == A && quiet(g));
            assert_eq!(g.player(A).life, 10);
            assert_eq!(g.player(B).life, 19);
            assert_eq!(count(&g, id), c + 1)
        }
        "Trophy Hunter" => {
            activate(&mut g, id, Some(O(drake)), 0, O(drake));
            assert_eq!(g.obj(drake).damage, 1);
            assert_eq!(count(&g, id), c);
            activate(&mut g, id, Some(O(drake)), 0, O(drake));
            assert!(!g.battlefield.contains(&drake));
            assert_eq!(count(&g, id), c + 1)
        }
        _ => unreachable!(),
    }
}
