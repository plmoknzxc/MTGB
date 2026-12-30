//! Secondary spells and activation restrictions under static sources.
//! Compare independent games at the exact payment/timing boundary.
use crate::practice;
use mtg_engine::{scenario, Action, Game, PlayerId, Target};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
thread_local! {
    static DB: std::cell::RefCell<mtg_engine::CardDb> =
        std::cell::RefCell::new(practice::catalog_db(&[
            "Name:Permission Saga\nManaCost:2\nTypes:Enchantment Saga\n",
            "Name:Permission Knight\nManaCost:2\nTypes:Legendary Creature Human Knight\nPT:1/1\n",
            "Name:Permission Walker\nManaCost:2\nTypes:Legendary Planeswalker Jace\nLoyalty:3\nA:AB$ Draw | Cost$ AddCounter<1/LOYALTY> | Planeswalker$ True | NumCards$ 1\n",
        ]));
}

fn board(ours: &[&str], theirs: &[&str], hand: &[&str], active: PlayerId) -> Game {
    let spec = serde_json::from_value(json!({
        "name": "permission boundary",
        "players": [
            {"battlefield": ours, "hand": hand, "library": ["Island", "Island", "Island"]},
            {"battlefield": theirs, "library": ["Island", "Island", "Island"]}
        ],
        "start": {"active": active.0, "phase": "main1", "turn": 5}
    }))
    .unwrap();
    let mut g = DB.with(|d| scenario::build(&mut d.borrow_mut(), &spec).unwrap());
    if active == B {
        g.submit(B, Action::Pass).unwrap();
    }
    assert_eq!(g.pending().player(), Some(A));
    g
}

fn test_cast(mut g: Game, targets: Vec<Target>, expected: bool) {
    let card = g.player(A).hand[0];
    let spell = g.obj(card).card.name.clone();
    let cast = Action::cast(card, targets);
    let offered = g.legal_actions_of_card(A, card).contains(&cast);
    assert_eq!(offered, expected, "cast menu for {spell}");
    let checked = g.check_action(A, &cast);
    assert_eq!(checked.is_ok(), expected, "check {spell}: {checked:?}");
    let accepted = g.submit(A, cast);
    assert_eq!(accepted.is_ok(), expected, "cast {spell}: {accepted:?}");
    assert_eq!(g.stack.len(), usize::from(expected), "{spell}");
}

// Active player B passes, giving A instant-speed priority only.
fn timing(name: &str, spell: &str, allowed: bool) {
    for (ours, theirs, ok) in [(name, "Island", allowed), ("Island", name, false)] {
        let g = board(
            &[ours, "Island", "Island", "Island", "Forest"],
            &[theirs],
            &[spell],
            B,
        );
        test_cast(g, vec![], ok);
    }
}

// Both games are short of the printed cost. Only the first has the static source
// on the caster’s side. A control spell or a two-mana shortfall stays illegal.
fn cost(name: &str, spell: &str, lands: &[&str], reduced: bool) {
    for (ours, theirs, ok) in [
        (name, "Runeclaw Bear", reduced),
        ("Runeclaw Bear", name, false),
    ] {
        let mut field = lands.to_vec();
        field.push(ours);
        let g = board(&field, &[theirs, "Storm Crow"], &[spell], A);
        let targets = if spell == "Pacifism" {
            vec![Target::Object(
                *g.battlefield
                    .iter()
                    .find(|&&c| g.obj(c).card.name == "Storm Crow")
                    .unwrap(),
            )]
        } else {
            vec![]
        };
        test_cast(g, targets, ok);
    }
}

// Hold the battlefield constant and remove exactly one basic land.
fn variable(spell: &str, own: &[&str], theirs: &[&str], land: &str, threshold: usize) {
    for n in [threshold, threshold - 1] {
        let mut field = own.to_vec();
        field.extend(vec![land; n]);
        let g = board(&field, theirs, &[spell], A);
        test_cast(g, vec![], n == threshold)
    }
}

fn prohibit(name: &str, all: bool) {
    for enemy in [false, true] {
        for (n, mana, allowed) in [
            ("Forest", true, true),
            ("Llanowar Elves", true, !enemy && !all),
            ("Mind Stone", true, !all),
            ("Permission Walker", false, !all),
        ] {
            let mut field = vec![n];
            let mut them = vec![];
            if enemy {
                them.push(name)
            } else {
                field.push(name)
            }
            let mut g = board(&field, &them, &[], A);
            let source = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).card.name == n)
                .unwrap();
            let act = if mana {
                Action::ActivateMana {
                    source,
                    index: 0,
                    color: None,
                }
            } else {
                Action::Activate {
                    source,
                    index: 0,
                    choices: Default::default(),
                }
            };
            let offered = if mana {
                g.legal_mana_actions(A, &|id| id == source).contains(&act)
            } else {
                g.legal_actions_of_card(A, source).contains(&act)
            };
            assert_eq!(offered, allowed, "available {n} vs {name} enemy={enemy}");
            let result = g.submit(A, act);
            assert_eq!(
                result.is_ok(),
                allowed,
                "{n} vs {name} enemy={enemy}: {result:?}"
            );
            if mana {
                assert_eq!(g.obj(source).tapped, allowed);
            }
        }
    }
}

pub(super) fn verify(name: &str, i: u64) {
    match i {
        18 | 59 => prohibit(name, i == 18),
        21 | 100 => {
            cost(name, "Pacifism", &["Plains"], true);
            cost(name, "Bonesplitter", &[], i == 21);
            cost(name, "Absolute Law", &["Plains"], false)
        }
        26 | 46 | 84 => {
            cost(name, "Mind Stone", &["Plains"], i != 46);
            cost(name, "Absolute Law", &["Plains"], i != 26);
            cost(name, "Silvercoat Lion", &["Plains"], false);
            cost(name, "Absolute Law", &["Forest"], false)
        }
        31 => {
            cost(name, "Goblin Piker", &["Mountain"], true);
            cost(name, "Acquisitions Expert", &["Swamp"], true);
            cost(name, "Walking Corpse", &["Swamp"], false);
            cost(name, "Arms Dealer", &["Mountain", "Mountain"], true);
            cost(name, "Arms Dealer", &["Mountain"], false)
        }
        33 => {
            cost(name, "Divination", &["Island", "Island"], true);
            cost(name, "Mind Stone", &["Island"], true);
            cost(name, "Storm Crow", &["Island"], false)
        }
        39 | 42 | 76 => {
            timing(name, "Divination", i != 76);
            timing(name, "Runeclaw Bear", i == 39);
            for spell in ["Mind Stone", "Permission Knight", "Permission Saga"] {
                timing(name, spell, i != 42)
            }
        }
        45 => {
            for spell in [
                "Mind Stone",
                "Permission Knight",
                "Permission Saga",
                "Storm Crow",
            ] {
                cost(name, spell, &["Island"], spell != "Storm Crow")
            }
        }
        51 => {
            variable(
                name,
                &["Runeclaw Bear", "Runeclaw Bear", "Storm Crow"],
                &["Runeclaw Bear"],
                "Forest",
                6,
            );
            test_cast(board(&["Runeclaw Bear"; 8], &[], &[name], A), vec![], true);
            test_cast(board(&["Runeclaw Bear"; 7], &[], &[name], A), vec![], false)
        }
        78 => {
            variable(
                "Divination",
                &[name, "Memnite", "Bone Saw"],
                &["Memnite"],
                "Island",
                1,
            );
            variable("Wind Drake", &[name, "Memnite"], &["Memnite"], "Island", 2);
            test_cast(
                board(
                    &["Memnite", "Bone Saw", "Island"],
                    &[name],
                    &["Divination"],
                    A,
                ),
                vec![],
                false,
            )
        }
        82 => {
            for (ours, theirs) in [(name, "Forest"), ("Forest", name)] {
                for target in [A, B] {
                    test_cast(
                        board(&[ours, "Mountain"], &[theirs], &["Shock"], A),
                        vec![Target::Player(target)],
                        target == A || theirs != name,
                    )
                }
            }
        }
        91 | 92 => {
            for (spell, land, w_b) in [
                ("Walking Corpse", "Swamp", true),
                ("Silvercoat Lion", "Plains", true),
                ("Runeclaw Bear", "Forest", false),
                ("Storm Crow", "Island", false),
            ] {
                cost(name, spell, &[land], w_b == (i == 91))
            }
            cost(name, "Goblin Piker", &["Mountain"], false);
            let (spell, colors) = if i == 91 {
                ("Blind Hunter", ["Plains", "Swamp", "Forest"])
            } else {
                ("Assault Zeppelid", ["Forest", "Island", "Mountain"])
            };
            cost(name, spell, &colors, true);
            cost(name, spell, &colors[..2], false)
        }
        95 => {
            variable(
                name,
                &["Wind Drake", "Storm Crow", "Runeclaw Bear"],
                &["Wind Drake"],
                "Island",
                6,
            );
            variable(name, &["Wind Drake"; 5], &[], "Island", 2)
        }
        101 => {
            variable(
                name,
                &["Goblin Piker", "Goblin Piker", "Storm Crow"],
                &["Runeclaw Bear"],
                "Plains",
                4,
            );
            variable(
                name,
                &[
                    "Goblin Piker",
                    "Storm Crow",
                    "Llanowar Elves",
                    "Runeclaw Bear",
                ],
                &[],
                "Plains",
                2,
            )
        }
        _ => unreachable!("permission case {i}"),
    }
}
