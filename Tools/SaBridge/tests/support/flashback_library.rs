use super::*;
use mtg_engine::decision::Purpose;

fn verify_arrange(g: &Game, p: &Printing, kind: &str, grave: bool, before: &[ObjectId]) {
    let Decision::Arrange {
        player: A,
        cards,
        purpose,
        ..
    } = g.pending()
    else {
        panic!("{} {:?}", p.name, g.pending())
    };
    let scry = kind == "scour";
    let draw = kind != "gaze";
    assert_eq!(
        purpose,
        if scry {
            Purpose::Scry
        } else {
            Purpose::Surveil
        }
    );
    let n = match kind {
        "laguna" => 1,
        "gaze" => 3,
        _ => 2,
    };
    assert_eq!(cards, before.iter().copied().take(n).collect::<Vec<_>>());
    assert!(g
        .clone()
        .submit(
            A,
            Action::Arrange {
                piles: vec![cards.clone(), vec![cards[0]]]
            }
        )
        .is_err());
    for mask in 0..1 << cards.len() {
        let mut branch = g.clone();
        let mut up = vec![];
        let mut down = vec![];
        for (i, &id) in cards.iter().enumerate().rev() {
            if mask & (1 << i) == 0 {
                up.push(id)
            } else {
                down.push(id)
            }
        }
        let mut wanted = up.clone();
        wanted.extend(before.iter().copied().skip(cards.len()));
        if scry {
            wanted.extend(down.iter().rev().copied());
        }
        branch
            .submit(
                A,
                Action::Arrange {
                    piles: vec![up, down.clone()],
                },
            )
            .unwrap();
        if draw && wanted.is_empty() {
            assert!(matches!(branch.pending(), Decision::GameOver { .. }));
            continue;
        }
        if draw {
            let hand = &branch.player(A).hand;
            assert_eq!(hand.len(), 1);
            assert_eq!(branch.obj(hand[0]).moved_from, Some(wanted.remove(0)));
        }
        let prior = |&id: &ObjectId| {
            if before.contains(&id) {
                id
            } else {
                branch.obj(id).moved_from.unwrap()
            }
        };
        assert_eq!(
            branch
                .player(A)
                .library
                .iter()
                .rev()
                .map(prior)
                .collect::<Vec<_>>(),
            wanted
        );
        let dropped = branch
            .player(A)
            .graveyard
            .iter()
            .filter_map(|&id| branch.obj(id).moved_from)
            .filter(|id| before.contains(id))
            .collect::<Vec<_>>();
        assert_eq!(dropped, if scry { vec![] } else { down });
        destination(&branch, p, grave);
    }
}

fn select(g: &Game, p: &Printing, kind: &str, grave: bool, before: &[ObjectId], domain: bool) {
    let search = matches!(kind, "path" | "recon" | "teachings" | "ambition");
    let n = match kind {
        "festival" => 5,
        "revelation" | "window" => 3,
        "arcane" | "alchemy" | "tracker" => 4,
        "deluge" => {
            if grave {
                7
            } else {
                4
            }
        }
        _ if search => before.len(),
        _ => panic!("{kind}"),
    };
    let viewed = &before[..n.min(before.len())];
    let matches: Vec<_> = viewed
        .iter()
        .copied()
        .filter(|&id| {
            let name = g.obj(id).card.name.as_str();
            match kind {
                "festival" => matches!(
                    name,
                    "Forest" | "Island" | "Module Spirit5" | "Module Flash"
                ),
                "tracker" | "window" => {
                    matches!(name, "Module Spirit5" | "Module Spirit6" | "Module Flash")
                }
                "arcane" => matches!(name, "Module Test Spell" | "Module Sorcery"),
                "path" | "recon" => matches!(name, "Forest" | "Island"),
                "teachings" => matches!(name, "Module Test Spell" | "Module Flash"),
                _ => true,
            }
        })
        .collect();
    let limit = if matches!(kind, "festival" | "deluge") || kind == "ambition" && grave {
        2
    } else {
        1
    };
    let max = matches.len().min(limit);
    let min = if matches!(
        kind,
        "festival" | "arcane" | "window" | "path" | "recon" | "teachings"
    ) {
        0
    } else {
        max
    };
    let mut picks = vec![];
    if let Decision::PickCards {
        player: A,
        options,
        min: lo,
        max: hi,
        purpose,
        ..
    } = g.pending()
    {
        assert_eq!(
            purpose,
            if search {
                Purpose::Search
            } else {
                Purpose::Dig
            }
        );
        assert_eq!((lo, hi), (min, max), "{} {grave}", p.name);
        assert_eq!(options.len(), matches.len());
        assert!(
            matches.iter().all(|id| options.contains(id)),
            "{} {:?}",
            p.name,
            options
        );
        if !search {
            assert_eq!(g.pending_looked(), viewed);
        }
        for invalid in [
            vec![before[0], before[0]],
            vec![g.player(B).hand[0]],
            vec![before[0]; 3],
        ] {
            assert!(g
                .clone()
                .submit(A, Action::PickCards { cards: invalid })
                .is_err());
        }
        if min > 0 {
            assert!(g
                .clone()
                .submit(
                    A,
                    Action::PickCards {
                        cards: matches[..min - 1].to_vec()
                    }
                )
                .is_err());
        }
        if let Some(&bad) = before.iter().find(|id| !matches.contains(id)) {
            assert!(g
                .clone()
                .submit(A, Action::PickCards { cards: vec![bad] })
                .is_err());
        }
        for mask in 0usize..1 << matches.len() {
            let count = mask.count_ones() as usize;
            if (min..=max).contains(&count) {
                picks.push(
                    matches
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &id)| (mask & (1 << i) != 0).then_some(id))
                        .collect::<Vec<_>>(),
                );
            }
        }
    } else {
        assert_eq!(min, matches.len(), "{} {:?}", p.name, g.pending());
        picks.push(matches);
    }
    for take in picks {
        let mut t = g.clone();
        if matches!(t.pending(), Decision::PickCards { .. }) {
            let events = t
                .submit(
                    A,
                    Action::PickCards {
                        cards: take.clone(),
                    },
                )
                .unwrap();
            if search {
                assert_eq!(
                    events
                        .iter()
                        .filter(|e| matches!(e, mtg_engine::Event::Shuffled { player: A }))
                        .count(),
                    1,
                    "{}",
                    p.name
                );
            }
        }
        let land = matches!(kind, "path" | "recon");
        let table = land || kind == "festival";
        let field = if table {
            &t.battlefield
        } else {
            &t.player(A).hand
        };
        let moved = |&id: &ObjectId| t.obj(id).moved_from.filter(|k| before.contains(k));
        let result: Vec<_> = field.iter().filter_map(moved).collect();
        assert_eq!(take.len(), result.len(), "{} {grave}", p.name);
        assert!(take.iter().all(|id| result.contains(id)));
        if land {
            assert!(field
                .iter()
                .filter(|id| moved(id).is_some())
                .all(|&id| t.obj(id).tapped));
        }
        let mill = matches!(kind, "window" | "tracker" | "alchemy" | "revelation");
        let yard: Vec<_> = t.player(A).graveyard.iter().filter_map(moved).collect();
        assert_eq!(
            yard.len(),
            if mill { viewed.len() - take.len() } else { 0 },
            "{}",
            p.name
        );
        assert!(yard
            .iter()
            .all(|id| viewed.contains(id) && !take.contains(id)));
        let remaining: Vec<_> = t
            .player(A)
            .library
            .iter()
            .rev()
            .map(|&id| moved(&id).unwrap_or(id))
            .collect();
        assert_eq!(remaining.len() + yard.len() + take.len(), before.len());
        if !search {
            assert!(
                remaining.starts_with(&before[viewed.len()..]),
                "{} {grave}",
                p.name
            );
        }
        let scry = kind == "path" && domain;
        assert_eq!(
            matches!(
                t.pending(),
                Decision::Arrange {
                    purpose: Purpose::Scry,
                    ..
                }
            ),
            scry
        );
        if scry {
            let top = *t.player(A).library.last().unwrap();
            t.submit(
                A,
                Action::Arrange {
                    piles: vec![vec![], vec![top]],
                },
            )
            .unwrap();
        }
        destination(&t, p, grave);
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing, kind: &str, price: &str) {
    for grave in [false, true] {
        let mana = token_mana::lands(if grave {
            price
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        });
        for (len, domain) in [(1, false), (2, false), (8, false), (8, true)] {
            let mut deck = vec![
                "Module Spirit6",
                "Module Test Spell",
                "Module Spirit5",
                "Forest",
                "Module Sorcery",
                "Island",
                "Module Flash",
                "Module Spirit6",
            ];
            if domain {
                deck.rotate_left(3);
            }
            deck.truncate(len);
            let build = |db: &mut CardDb, mana: &[&str], turn: usize| {
                let mut field = mana.to_vec();
                if domain {
                    field.extend(["Plains", "Mountain", "Swamp"]);
                }
                let mut cfg = json!({"name":p.name,"players":[{"battlefield":field,"library":deck},{"hand":["Module Counter"],"library":["Forest"]}],"start":{"active":turn,"turn":4,"phase":"main1"}});
                cfg["players"][0][if grave { "graveyard" } else { "hand" }] = json!([p.name]);
                scenario::build(db, &serde_json::from_value(cfg).unwrap()).unwrap()
            };
            let mut g = build(db, &mana, 0);
            let before: Vec<_> = g.player(A).library.iter().copied().rev().collect();
            if !domain {
                let mut short = build(db, &mana[1..], 0);
                assert!(short.submit(A, cast(&short, grave, None)).is_err());
                let mut other = build(db, &mana, 1);
                other.submit(B, Action::Pass).unwrap();
                assert_eq!(
                    other.submit(A, cast(&other, grave, None)).is_ok(),
                    p.script.contains("Types:Instant")
                );
            }
            let mut wrong = cast(&g, grave, None);
            if let Action::Cast { choices, .. } = &mut wrong {
                choices.flashback = !grave;
            }
            assert!(g.clone().submit(A, wrong).is_err());
            g.submit(A, cast(&g, grave, None)).unwrap();
            let mut counter = g.clone();
            counter.submit(A, Action::Pass).unwrap();
            counter
                .submit(
                    B,
                    Action::cast(
                        counter.player(B).hand[0],
                        vec![Target::Object(counter.stack[0].source)],
                    ),
                )
                .unwrap();
            resolve(&mut counter);
            destination(&counter, p, grave);
            assert_eq!(counter.player(A).library, g.player(A).library);
            resolve(&mut g);
            if matches!(kind, "scour" | "gaze" | "laguna") {
                verify_arrange(&g, p, kind, grave, &before);
            } else {
                select(&g, p, kind, grave, &before, domain);
            }
        }
    }
}
