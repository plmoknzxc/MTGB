//! Four-seat tests for our explicitly bounded tabletop simulations.
use mtg_engine::{
    card::Keyword,
    rng::Rng,
    Action, CardDb, Choices, Decision, DevOp, Game, ObjectId, PlayerId, Step,
    Target::{self, Object as O, Player as P},
    Zone::*,
};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);
const SPIDER: &str = "Giant Spider";
const ART: &str = "Memnite";
const LAND: &str = "Island";
const RED_PRO: &str = "Silver Knight";
const SHOCK: &str = "Shock";
const DRAGON: &str = "Faerie Dragon";
const STAR: &str = "Falling Star";
const WHIM: &str = "Whimsy";
fn submit(g: &mut Game, action: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, action.clone())
        .unwrap_or_else(|e| panic!("rejected {action:?} at {:?}: {e:?}", g.pending()));
}
fn until(g: &mut Game, aim: Target, stop: impl Fn(&Game) -> bool) {
    for _ in 0..3000 {
        if stop(g) {
            return;
        }
        let dec = g.pending();
        if std::env::var_os("ASTRAL_TRACE").is_some() && !matches!(dec, Decision::Priority { .. }) {
            eprintln!("{dec:?}");
        }
        let action = match dec {
            Decision::PickTargets { options, .. } if options.contains(&aim) => {
                Action::PickTargets { targets: vec![aim] }
            }
            Decision::PickCards { ref options, .. } if matches!(aim,O(c) if options.contains(&c)) => {
                Action::PickCards {
                    cards: vec![if let O(c) = aim { c } else { unreachable!() }],
                }
            }
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, action);
    }
    panic!("stalled {:?}", g.pending());
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { player: A, .. })
}
fn board(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    g.permanents_of(p)
        .into_iter()
        .find(|&c| g.obj(c).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn setup(db: &mut CardDb, n: &str, empty: bool) -> (Game, ObjectId) {
    let mut g = Game::new(4, 226);
    for p in [A, B, C, D] {
        if !empty {
            let names = if n == STAR {
                [SPIDER, SPIDER, SPIDER, RED_PRO]
            } else {
                [SPIDER, ART, LAND, LAND]
            };
            for k in names {
                g.create_card(p, db.get(k).unwrap(), Battlefield);
            }
        }
        for _ in 0..12 {
            g.create_card(p, db.get(LAND).unwrap(), Library);
        }
    }
    g.create_card(A, db.get(SHOCK).unwrap(), Hand);
    let card = g.create_card(A, db.get(n).unwrap_or_else(|e| panic!("{n}: {e:?}")), Hand);
    g.track.turn_first = g.objects.len() as u32;
    g.start_at(8, A, Step::Main1);
    g.dev(DevOp::Mana {
        player: A,
        colors: vec![0, 1, 2, 3, 4, 5],
        amount: 30,
    })
    .unwrap();
    until(&mut g, P(B), quiet);
    (g, card)
}
fn seed(size: u64, k: u64) -> u64 {
    (1..1000).find(|&s| Rng::new(s).below(size) == k).unwrap()
}
fn fire(g: &mut Game, src: ObjectId, n: &str, x: u32) {
    let choices = Choices {
        x,
        ..Default::default()
    };
    submit(
        g,
        if n == DRAGON {
            Action::Activate {
                source: src,
                index: 0,
                choices,
            }
        } else {
            Action::Cast { card: src, choices }
        },
    );
}
fn cost(g: &Game) -> u32 {
    g.player(A).pool.counts().iter().sum()
}
fn fast(db: &mut CardDb, n: &str) {
    let (mut base, card) = setup(db, n, false);
    let src = if n == DRAGON {
        submit(&mut base, Action::cast(card, vec![]));
        until(&mut base, P(B), quiet);
        let h = board(&base, A, n);
        assert!(base.card_view(h).keywords.contains(&Keyword::Flying));
        assert_eq!(
            (base.card_view(h).power, base.card_view(h).toughness),
            (Some(1), Some(3))
        );
        h
    } else {
        card
    };
    for k in 0..16 {
        let mut g = base.clone();
        if std::env::var_os("ASTRAL_TRACE").is_some() {
            eprintln!("{n} {k}");
        }
        let c = board(&g, B, SPIDER);
        let art = board(&g, B, ART);
        let l = board(&g, B, LAND);
        let aim = match k {
            0 | 2 | 4 | 5 | 10 => P(C),
            11 => O(l),
            12 | 15 => O(art),
            _ => O(c),
        };
        let h = g.player(A).hand.len();
        let before = cost(&g);
        g.rng = Rng::new(seed(16, k));
        fire(&mut g, src, n, if n == WHIM { 1 } else { 0 });
        until(&mut g, aim, quiet);
        assert_eq!(
            cost(&g),
            before - if k == 8 { 0 } else { 3 },
            "{n} action {k}"
        );
        assert_eq!(
            g.player(A).hand.len(),
            h - usize::from(n == WHIM) + usize::from(k == 3),
            "{n} action {k}"
        );
        match k {
            0 | 2 => assert_eq!(g.player(C).life, if k == 0 { 17 } else { 19 }),
            1 => assert_eq!(
                (g.card_view(c).power, g.card_view(c).toughness),
                (Some(5), Some(7))
            ),
            3 => assert_eq!(g.player(A).library.len(), 11),
            4 => assert_eq!(g.player(C).life, 23),
            5 => {
                let shock = g.player(A).hand[0];
                submit(&mut g, Action::cast(shock, vec![P(C)]));
                until(&mut g, P(C), quiet);
                assert_eq!(g.player(C).life, 20);
            }
            6 => assert!(g.card_view(c).keywords.contains(&Keyword::Flying)),
            7 => assert!(!g.can_block(board(&g, A, SPIDER), c)),
            8 => assert_eq!(cost(&g), before),
            9 | 11 => {
                assert_eq!(g.player(B).hand.len(), 1);
                assert_eq!(
                    g.obj(g.player(B).hand[0]).moved_from,
                    Some(if k == 9 { c } else { l })
                );
            }
            10 => assert_eq!(g.player(C).hand.len(), 3),
            12 | 14 | 15 => {
                let v = g.player(B).graveyard[0];
                assert_eq!(g.obj(v).moved_from, Some(if k == 14 { c } else { art }));
            }
            13 => assert!(g.obj(c).tapped),
            _ => unreachable!(),
        }
        assert_eq!(g.player(D).life, 20);
    }
}
pub fn check(row: &Value, db: &mut CardDb) {
    let n = row["name"].as_str().unwrap();
    match n {
        DRAGON => fast(db, n),
        WHIM => {
            fast(db, n);
            multiple(db)
        }
        STAR => {
            star(db);
            star_edges(db)
        }
        _ => panic!("{n}"),
    }
}
fn star(db: &mut CardDb) {
    let (base, card) = setup(db, STAR, false);
    let row = base.permanents_of(C);
    assert_eq!(row.len(), 4);
    for k in 0..8 {
        let mut g = base.clone();
        g.rng = Rng::new(seed(8, k));
        submit(&mut g, Action::cast(card, vec![]));
        until(&mut g, O(row[1]), |g| {
            matches!(g.pending(), Decision::PickCards { .. })
        });
        let Decision::PickCards {
            options,
            player,
            min,
            max,
            ..
        } = g.pending()
        else {
            unreachable!()
        };
        assert_eq!((player, options.len(), min, max), (A, 16, 1, 1));
        for (player, cards) in [
            (B, vec![row[1]]),
            (A, vec![]),
            (A, vec![card]),
            (A, row[0..2].to_vec()),
        ] {
            assert!(g
                .clone()
                .submit(player, Action::PickCards { cards })
                .is_err());
        }
        until(&mut g, O(row[1]), quiet);
        for p in [A, B, C, D] {
            for (j, id) in g.permanents_of(p).into_iter().enumerate() {
                let hit =
                    p == C && ((j == 1 && k >= 2) || (j == 0 && k == 6) || (j == 2 && k == 7));
                assert_eq!(
                    (g.obj(id).damage, g.obj(id).tapped),
                    (if hit { 3 } else { 0 }, hit),
                    "outcome {k} row {p:?} pos {j}"
                );
            }
        }
    }
}
fn multiple(db: &mut CardDb) {
    let (base, card) = setup(db, WHIM, true);
    for x in [0, 2, 3, 99, 100, 101] {
        let mut g = base.clone();
        g.dev(DevOp::Life {
            player: C,
            life: 500,
        })
        .unwrap();
        let (s, log) = (1..100_000)
            .find_map(|s| {
                let mut rng = Rng::new(s);
                let log = (0..x).map(|_| rng.below(16)).collect::<Vec<_>>();
                let draws = |k: u64| log.iter().filter(|&&i| i == k).count();
                let good = match x {
                    0 => true,
                    2 => log == [0, 0],
                    // A targeted action with no legal artifact doesn't abort or get rerolled.
                    3 => log == [15, 4, 3],
                    _ => draws(3) < 12 && draws(10) < 4 && log.last() == Some(&3),
                };
                good.then_some((s, log))
            })
            .unwrap();
        let mut expected = Rng::new(s);
        for _ in 0..x {
            expected.below(16);
        }
        let draws = |k: u64| log.iter().filter(|&&i| i == k).count();
        let before = cost(&g);
        g.rng = Rng::new(s);
        fire(&mut g, card, WHIM, x);
        if x == 2 {
            let mut u = g.clone();
            for p in [B, D] {
                until(&mut u, P(C), |g| {
                    matches!(g.pending(), Decision::PickTargets { .. })
                });
                submit(
                    &mut u,
                    Action::PickTargets {
                        targets: vec![P(p)],
                    },
                );
            }
            until(&mut u, P(C), quiet);
            assert_eq!(
                (u.player(B).life, u.player(C).life, u.player(D).life),
                (17, 500, 17)
            );
        }
        until(&mut g, P(C), quiet);
        assert_eq!(g.rng, expected, "rng X={x}");
        assert_eq!(g.player(A).hand.len(), 1 + draws(3), "tome X={x}");
        assert_eq!(g.player(C).hand.len(), 3 * draws(10), "recall X={x}");
        assert_eq!(
            cost(&g),
            before - x - 2 + 3 * draws(8) as u32,
            "ritual X={x}"
        );
        if x == 2 {
            assert_eq!(g.player(C).life, 494);
        }
        if x == 3 {
            assert_eq!(g.player(C).life, 503);
        }
    }
}
fn star_edges(db: &mut CardDb) {
    let (base, card) = setup(db, STAR, false);
    let row = base.permanents_of(D);
    // First position, last green permanent, protected creature directly.
    for (i, k) in [(0, 6), (2, 7), (3, 2)] {
        let mut g = base.clone();
        g.rng = Rng::new(seed(8, k));
        submit(&mut g, Action::cast(card, vec![]));
        until(&mut g, O(row[i]), quiet);
        for p in [A, B, C, D] {
            for (j, id) in g.permanents_of(p).into_iter().enumerate() {
                let hit = p == D && j == i && i != 3;
                assert_eq!(
                    (g.obj(id).damage, g.obj(id).tapped),
                    (if hit { 3 } else { 0 }, hit),
                    "edge {i} {j}"
                );
            }
        }
    }
    // If no creature is present there is no location chooser or effect.
    let (mut g, card) = setup(db, STAR, true);
    submit(&mut g, Action::cast(card, vec![]));
    until(&mut g, P(B), quiet);
    assert_eq!(g.player(A).graveyard.len(), 1);
    for p in [A, B, C, D] {
        assert_eq!(g.player(p).life, 20);
        assert!(g.permanents_of(p).is_empty());
    }
}
