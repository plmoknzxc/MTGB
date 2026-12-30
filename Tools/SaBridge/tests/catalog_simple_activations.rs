mod support;

use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target, Zone};
use mtgb_sa::{catalog_db, Activation, CARDS};
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}

// Build the fixture and expected results from printed costs and sentences,
// independently of the effect parameters used by the SA compiler and bot.
fn lands(payment: &str) -> Vec<&'static str> {
    payment
        .split('{')
        .skip(1)
        .flat_map(|fragment| match fragment.split('}').next().unwrap() {
            "W" => vec!["Plains"],
            "U" => vec!["Island"],
            "B" => vec!["Swamp"],
            "R" => vec!["Mountain"],
            "G" => vec!["Forest"],
            "T" => vec![],
            n => vec!["Forest"; n.parse().unwrap()],
        })
        .collect()
}

#[test]
fn every_fixed_activation_has_the_printed_cost_targets_and_effect() {
    let mut db = catalog_db(&[]);
    let mut counts = [0; 4];
    for p in CARDS {
        let Some(spec) = p.activation else { continue };
        if spec.choose_sacrifice
            || matches!(
                spec.effect,
                Activation::ExileGraveyard
                    | Activation::Regenerate
                    | Activation::Peek(_)
                    | Activation::Equip
            )
        {
            continue; // catalog_activated, catalog_peek, catalog_equipment and catalog_sacrifice
        }
        let oracle = p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("Oracle:"))
            .unwrap();
        let (cost, rule) = oracle
            .rsplit(r"\n")
            .next()
            .unwrap()
            .split_once(": ")
            .unwrap();
        let name = p.name;
        let sac = cost.contains("Sacrifice");
        let tap = cost.contains("{T}");
        assert_eq!(spec.sacrifices_source, sac, "{name}");
        assert_eq!(spec.cost.contains("{T}"), tap, "{name}");
        let mut field = vec![name];
        field.extend(lands(cost));
        let fixture = serde_json::from_value(json!({
            "name":name,
            "players":[{"library":vec!["Plains";12],"battlefield":field},
                       {"library":vec!["Mountain";12],"battlefield":["Grizzly Bears","Island","Teferi, Time Raveler"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let g = scenario::build(&mut db, &fixture).unwrap();
        let src = g.battlefield[0];
        let bear = g.battlefield[field.len()];
        let walker = g.battlefield[field.len() + 2];
        let actions = |game: &Game| {
            game.legal_actions_of_card(A, src)
                .into_iter()
                .filter(|a| matches!(a, Action::Activate { .. }))
                .collect::<Vec<_>>()
        };
        if field.len() > 1 {
            let mut short = g.clone();
            let id = g.battlefield[1];
            std::sync::Arc::make_mut(&mut short.objects[id.0 as usize]).tapped = true;
            assert!(actions(&short).is_empty(), "underpaid: {name}");
        }
        let mut tapped = g.clone();
        std::sync::Arc::make_mut(&mut tapped.objects[src.0 as usize]).tapped = true;
        assert_eq!(actions(&tapped).is_empty(), tap, "already tapped: {name}");
        let mut targets = vec![];
        if rule.to_ascii_lowercase().contains("target player") || rule.contains("any target") {
            targets.extend([Some(Target::Player(A)), Some(Target::Player(B))]);
        }
        if rule.contains("target creature") || rule.contains("any target") {
            targets.push(Some(Target::Object(bear)));
            if g.is_creature(src) {
                targets.push(Some(Target::Object(src)));
            }
        }
        if rule.contains("any target") {
            targets.push(Some(Target::Object(walker)));
        }
        if targets.is_empty() {
            targets.push(None);
        }
        let mut options = actions(&g);
        assert_eq!(
            options.len(),
            targets.len(),
            "targets for {name}: {options:?}"
        );
        let cards = [
            "a card",
            "two cards",
            "three cards",
            "four cards",
            "five cards",
            "six cards",
            "seven cards",
            "eight cards",
        ]
        .iter()
        .position(|word| rule.ends_with(&format!("{word}.")))
        .map(|index| index + 1);
        let number = rule.split_whitespace().find_map(|s| s.parse::<i32>().ok());
        counts[match spec.effect {
            Activation::Draw(n) => {
                assert!(rule.starts_with("Draw ") && Some(n) == cards);
                0
            }
            Activation::GainLife(n) => {
                assert!(rule.starts_with("You gain ") && Some(n as i32) == number);
                1
            }
            Activation::Mill(n) => {
                assert!(rule.starts_with("Target player mills ") && Some(n) == cards);
                2
            }
            Activation::DealDamage(n) => {
                assert!(rule.contains(" deals ") && Some(n as i32) == number);
                3
            }
            _ => unreachable!(),
        }] += 1;
        for target in targets {
            let i = options
                .iter()
                .position(|a| {
                    matches!(a,Action::Activate{index:0,choices,..}
                if choices.targets.iter().flatten().copied().eq(target))
                })
                .unwrap_or_else(|| panic!("{name} {target:?}"));
            let mut game = g.clone();
            game.submit(A, options.swap_remove(i))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(game.stack.len(), 1, "{name}");
            assert_eq!(game.stack[0].source, src);
            assert_eq!(game.battlefield.contains(&src), !sac, "{name}");
            if sac {
                assert_eq!(
                    game.obj(game.obj(src).moved_to.unwrap()).zone,
                    Zone::Graveyard
                );
            } else {
                assert_eq!(game.obj(src).tapped, tap, "{name}");
            }
            assert!(
                g.battlefield[1..field.len()]
                    .iter()
                    .all(|&id| game.obj(id).tapped),
                "{name}"
            );
            assert!(actions(&game).is_empty(), "paid twice: {name}");
            assert_eq!(game.player(A).life, 20);
            assert_eq!(game.player(A).library.len(), 12);
            resolve(&mut game);
            assert!(game.stack.is_empty(), "{name}");
            assert_eq!(game.pending(), Decision::Priority { player: A });
            match spec.effect {
                Activation::Draw(n) => {
                    assert_eq!(game.player(A).hand.len(), n, "{name}");
                    assert_eq!(game.player(A).library.len(), 12 - n, "{name}");
                    assert_eq!(game.player(B).library.len(), 12);
                }
                Activation::GainLife(n) => {
                    assert_eq!(game.player(A).life, 20 + n as i32, "{name}");
                    assert_eq!(game.player(B).life, 20);
                }
                Activation::Mill(n) => {
                    for seat in [A, B] {
                        let milled = if target == Some(Target::Player(seat)) {
                            n
                        } else {
                            0
                        };
                        assert_eq!(game.player(seat).library.len(), 12 - milled, "{name}");
                        assert_eq!(
                            game.player(seat).graveyard.len(),
                            milled + usize::from(seat == A && sac)
                        );
                    }
                }
                Activation::DealDamage(n) => match target.unwrap() {
                    Target::Player(seat) => {
                        assert_eq!(game.player(seat).life, 20 - n as i32, "{name}");
                        assert_eq!(game.player(PlayerId(1 - seat.0)).life, 20);
                    }
                    Target::Object(id) if sac && id == src => {
                        assert!(!game.battlefield.contains(&id));
                        assert_eq!(game.obj(game.obj(id).moved_to.unwrap()).damage, 0);
                    }
                    Target::Object(id) if id == walker => {
                        let loyalty = mtg_engine::card::CounterKind::loyalty();
                        let left = g.obj(id).counters[&loyalty] - n as i32;
                        assert_eq!(game.battlefield.contains(&id), left > 0, "{name}");
                        if left > 0 {
                            assert_eq!(game.obj(id).counters[&loyalty], left, "{name}");
                        }
                    }
                    Target::Object(id) => {
                        let lethal = n as i32 >= g.card_view(id).toughness.unwrap();
                        assert_eq!(game.battlefield.contains(&id), !lethal, "{name}");
                        if !lethal {
                            assert_eq!(game.card_view(id).damage, n as i32, "{name}");
                        }
                    }
                },
                _ => unreachable!(),
            }
        }
        support::record(p.name);
    }
    eprintln!("Fixed activated effects (draw, life, mill, damage): {counts:?}");
    assert_eq!(counts, [19, 14, 5, 38]);
}
