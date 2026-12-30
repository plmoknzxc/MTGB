mod support;
#[path = "support/put_counter.rs"]
mod put_counter;

use mtg_engine::card::{CardType, Supertype};
use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}
fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}

// Use the printed wording and board, independently of the engine target selector.
fn legal(g: &Game, rule: &str, id: ObjectId, source: ObjectId, cost: &str) -> bool {
    let obj = g.obj(id);
    if rule.contains("an opponent controls") && obj.controller != B
        || rule.contains("you control") && obj.controller != A
        || rule.contains("another target") && id == source
    {
        return false;
    }
    let ty = &obj.def.types;
    let has = |t| ty.has(t);
    if rule.contains("nonblack")
        && (obj.def.name == "Test Black" || id == source && cost.contains('B'))
    {
        return false;
    }
    if rule.contains("nonbasic") && ty.has_supertype(Supertype::Basic) {
        return false;
    }
    rule.contains("target permanent")
        || (rule.contains("any target") || rule.contains("creature")) && has(CardType::Creature)
        || rule.contains("artifact") && has(CardType::Artifact)
        || rule.contains("enchantment") && has(CardType::Enchantment)
        || rule.contains("land") && has(CardType::Land)
}

fn check_result(g: &mut Game, rule: &str, target: Target, name: &str) {
    let amount = || {
        rule.split_whitespace()
            .find_map(|x| x.parse::<i32>().ok())
            .unwrap()
    };
    let num = || {
        if rule.contains("two cards") {
            2
        } else if rule.contains("four cards") {
            4
        } else {
            1
        }
    };
    let before = if let Target::Object(id) = target {
        Some(g.card_view(id))
    } else {
        None
    };
    resolve(g);
    if let Target::Player(p) = target {
        if rule.contains("discards") {
            let Decision::PickCards {
                player,
                purpose: Purpose::Discard,
                options,
                min,
                max,
                ..
            } = g.pending()
            else {
                panic!("{name} {:?}", g.pending())
            };
            assert_eq!((player, min, max), (p, num(), num()), "{name}");
            assert_eq!(options.len(), g.player(p).hand.len(), "{name}");
            assert!(options.iter().all(|c| g.player(p).hand.contains(c)));
            g.submit(
                p,
                Action::PickCards {
                    cards: options[..min].to_vec(),
                },
            )
            .unwrap();
            assert_eq!(g.player(p).graveyard.len(), num(), "{name}");
        } else if rule.contains("mills") {
            assert_eq!(g.player(p).library.len(), 8 - num(), "{name}");
            assert_eq!(g.player(p).graveyard.len(), num(), "{name}");
        } else {
            assert_eq!(g.player(p).life, 20 - amount(), "{name}");
        }
    } else if let Target::Object(id) = target {
        let old = before.unwrap();
        let new = g.card_view(id);
        if rule.starts_with("destroy") || rule.starts_with("return") {
            assert!(!g.battlefield.contains(&id), "{name}");
            let owner = g.player(old.owner);
            let zone = if rule.starts_with("destroy") {
                &owner.graveyard
            } else {
                &owner.hand
            };
            assert!(
                zone.iter().any(|&c| g.obj(c).moved_from == Some(id)),
                "{name} {rule}"
            );
        } else if rule.starts_with("put ") && rule.contains(" counter") {
            put_counter::verify(g, id, (old.power.unwrap(), old.toughness.unwrap()), rule, name);
        } else if rule.contains("gets ") {
            let (atk, def) = rule
                .split_once("gets ")
                .unwrap()
                .1
                .split_whitespace()
                .next()
                .unwrap()
                .split_once('/')
                .unwrap();
            let t = old.toughness.unwrap() + def.parse::<i32>().unwrap();
            assert_eq!(g.battlefield.contains(&id), t > 0, "{name}");
            if t > 0 {
                assert_eq!(
                    new.power.unwrap(),
                    old.power.unwrap() + atk.parse::<i32>().unwrap(),
                    "{name}"
                );
                assert_eq!(new.toughness.unwrap(), t, "{name}");
            }
        } else if rule.contains("damage") {
            let lethal = amount() >= old.toughness.unwrap();
            assert_eq!(g.battlefield.contains(&id), !lethal, "{name}");
            if !lethal {
                assert_eq!(new.damage, amount(), "{name}");
            }
        } else {
            assert!(
                rule.starts_with("tap ") || rule.starts_with("untap "),
                "{name} {rule}"
            );
            assert_eq!(new.tapped, rule.starts_with("tap "), "{name}");
        }
    }
    assert!(g.stack.is_empty(), "{name}");
}

#[test]
fn check_every_targeted_entry() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script).chain([
        "Name:Test Black\nManaCost:B\nTypes:Creature Rat\nPT:1/1",
        "Name:Test Enchantment\nManaCost:W\nTypes:Enchantment",
        "Name:Test Artifact\nManaCost:3\nTypes:Artifact Creature Golem\nPT:3/6",
    ]));
    let mut total = 0;
    let mut choices = 0;
    for p in CARDS.iter().filter(|p| !p.target_text.is_empty()) {
        let name = p.name;
        let cost = p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("ManaCost:"))
            .unwrap();
        let rule = p
            .face_script(false)
            .split_once("Oracle:")
            .unwrap()
            .1
            .split_once("When this creature enters, ")
            .unwrap()
            .1
            .trim();
        let mut lands: Vec<_> = cost
            .split_whitespace()
            .flat_map(|m| match m {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect();
        let other = [
            "Test Artifact",
            "Test Black",
            "Test Enchantment",
            "Tundra",
            "Sol Ring",
            "Runeclaw Bear",
            "Island",
        ];
        lands.extend(other);
        let fixture=serde_json::from_value(json!({
            "name":p.zh,
            "players":[{"hand":[name,"Mountain","Plains","Island"],"battlefield":lands,"library":vec!["Forest";8]},
                       {"hand":["Forest","Wastes","Island"],"battlefield":other,"library":vec!["Island";8]}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        resolve(&mut g);
        let id = *g
            .battlefield
            .iter()
            .find(|&&c| g.obj(c).def.name == name)
            .unwrap();
        let mut expected: Vec<_> = g
            .battlefield
            .iter()
            .filter(|&&c| legal(&g, rule, c, id, cost))
            .copied()
            .map(Target::Object)
            .collect();
        if rule.contains("any target") || rule.contains("target player") {
            expected.extend([Target::Player(A), Target::Player(B)]);
        } else if rule.contains("target opponent") {
            expected.push(Target::Player(B));
        }
        assert!(!expected.is_empty(), "{name}");
        if expected.len() > 1 {
            let Decision::PickTargets {
                player: A,
                source: Some(src),
                purpose: Purpose::TriggerTargets,
                options,
                min: 1,
                max: 1,
            } = g.pending()
            else {
                panic!("{name} {:?}", g.pending())
            };
            assert_eq!(id, src);
            assert_eq!(
                options.len(),
                expected.len(),
                "{name} {rule} {options:?} {expected:?}"
            );
            assert!(
                expected.iter().all(|t| options.contains(t)),
                "{name} {options:?} {expected:?}"
            );
            for bad in [
                vec![],
                vec![expected[0], expected[1]],
                vec![Target::Object(g.player(B).hand[0])],
            ] {
                assert!(
                    g.clone()
                        .submit(A, Action::PickTargets { targets: bad })
                        .is_err(),
                    "{name}"
                );
            }
        }
        for &target in &expected {
            let mut game = g.clone();
            if expected.len() > 1 {
                game.submit(
                    A,
                    Action::PickTargets {
                        targets: vec![target],
                    },
                )
                .unwrap();
            }
            assert_eq!(game.stack.len(), 1, "{name}");
            let item = &game.stack[0];
            assert!(item.ctx.more.as_ref().is_some_and(|m| m.triggered));
            assert_eq!(item.source, id, "{name}");
            assert_eq!(
                item.targets.iter().flatten().copied().collect::<Vec<_>>(),
                vec![target],
                "{name}"
            );
            if rule.starts_with("untap ") {
                let Target::Object(obj) = target else {
                    panic!()
                };
                std::sync::Arc::make_mut(&mut game.objects[obj.0 as usize]).tapped = true;
            }
            check_result(&mut game, rule, target, name);
            choices += 1;
        }
        total += 1;
        support::record(p.name);
    }
    assert!(total >= 69);
    println!("Verified {total} targeted triggers with {choices} legal choices");
}
