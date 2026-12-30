//! Permanent effects, hand costs and combat checks for the passive group.
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
fn number(row: &Value) -> u64 {
    row["seq"].as_u64().unwrap() - 3400
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn host(g: &Game) -> ObjectId {
    find(g, "Runeclaw Bear")
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if matches!(number(row), 76 | 88) {
        let c = host(g);
        std::sync::Arc::make_mut(&mut g.objects[c.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    if sel.variable.is_some() && sel.aiming.is_none() {
        if let Some(i) = m
            .choices
            .iter()
            .position(|v| v.label == if number(row) == 49 { "1" } else { "3" })
        {
            return Some(i);
        }
    }
    if m.kind == "InputSelectTargets" {
        let id = if matches!(number(row), 62 | 64 | 94) {
            find(g, "Wind Drake")
        } else {
            host(g)
        };
        return m
            .choices
            .iter()
            .position(|c| c.key == format!("card:{}", id.0 + 1));
    }
    if m.kind == "dialog" {
        return m
            .choices
            .iter()
            .position(|c| !matches!(c.key.as_str(), "cancel" | "back"));
    }
    None
}
fn settle(g: &mut Game) {
    for _ in 0..50 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(g, who)
        };
        g.submit(who, a).unwrap();
    }
    panic!("unresolved choice")
}
pub(super) fn check(mut g: Game, row: &Value) {
    prepare(&mut g, row);
    let src = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(matches!(a,Action::Cast{card,..} if card==src), "AI {a:?}");
    g.submit(A, a).unwrap();
    settle(&mut g);
    assert!(
        g.battlefield
            .iter()
            .any(|&id| g.obj(id).card.name == row["name"]),
        "AI spell lost"
    );
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let n = number(row);
    let id = find(g, row["name"].as_str().unwrap());
    let kw = |c, k| g.card_view(c).keywords.contains(&k);
    let stats = |c| {
        let v = g.card_view(c);
        (v.power.unwrap_or_default(), v.toughness.unwrap_or_default())
    };
    let check = |p, t| assert_eq!(stats(id), (p, t));
    let bear = || host(g);
    let drake = || find(g, "Wind Drake");
    assert_eq!(g.obj(id).controller, A);
    match n {
        19 => {
            assert!(kw(id, Keyword::Haste));
            opposing_entry(g.clone());
        }
        20 | 48 => assert_eq!(stats(bear()), (4, 4)),
        21 => {
            check(3, 3);
            assert!(kw(id, Keyword::Reach) && kw(id, Keyword::Trample));
        }
        22 => check(4, 4),
        23 => assert!(kw(id, Keyword::Defender) && kw(id, Keyword::Flying)),
        24 => {
            check(8, 8);
            assert!(kw(id, Keyword::Trample));
        }
        25 => {
            check(2, 2);
            assert!(kw(id, Keyword::Indestructible));
        }
        26 => check(2, 4),
        27 => assert!(matches!(stats(id), (3, 3) | (2, 2) | (1, 6))),
        28 => assert!(kw(bear(), Keyword::Vigilance) && !kw(drake(), Keyword::Vigilance)),
        29 => {
            assert_eq!(g.crew_need(id), Some(2));
            let crew = |v: &Game, source| {
                v.legal_actions_of_card(A, source)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
            };
            assert!(crew(g, id).is_none(), "one Memnite cannot crew");
            let mut db = practice::catalog_db(&[]);
            let mut h=mtg_engine::scenario::build(&mut db,&serde_json::from_value(serde_json::json!({
    "name":"crew","players":[{"battlefield":["Brotherhood Vertibird","Runeclaw Bear","Memnite"]},{"library":["Forest"]}],
    "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let vehicle = h.battlefield[0];
            let a = crew(&h, vehicle).unwrap();
            h.submit(A, a).unwrap();
            settle(&mut h);
            let v = h.card_view(vehicle);
            assert!(h.is_creature(vehicle) && v.keywords.contains(&Keyword::Flying));
            assert_eq!((v.power, v.toughness), (Some(2), Some(4)));
            assert!(h.obj(host(&h)).tapped);
        }
        30 => assert!(kw(id, Keyword::Trample) && kw(id, Keyword::Hexproof)),
        31 => assert!(
            kw(id, Keyword::Indestructible) && kw(find(g, "Memnite"), Keyword::Indestructible)
        ),
        32 | 37 | 96 => attack_bonus(g.clone(), n),
        33 => {
            check(8, 4);
            assert_eq!(stats(find(g, "Memnite")), (4, 1));
        }
        34 => check(5, 6),
        35 => {
            assert!(kw(id, Keyword::DoubleStrike));
            assert!(!g.obj(id).counters.is_empty());
        }
        36 => {
            for &c in &g.battlefield {
                if g.obj(c).card.name == "Savannah Lions" {
                    assert_eq!(stats(c), (4, 3));
                }
            }
        }
        38 | 41 | 59 | 67 | 68 | 81 | 87 | 89 | 91 | 95 => {
            let used = g
                .battlefield
                .iter()
                .filter(|&&c| g.obj(c).controller == A && g.obj(c).tapped)
                .count();
            let cost = match n {
                38 => 5,
                41 => 7,
                59 => 4,
                67 => 6,
                68 => 7,
                81 => 6,
                87 => 4,
                89 => 6,
                91 => 5,
                95 => 5,
                _ => unreachable!(),
            };
            assert_eq!(used, cost);
            if n == 68 {
                assert!(kw(bear(), Keyword::Trample))
            }
        }
        39 => check(2, 3),
        40 => check(2, 2),
        42 => check(2, 2),
        43 => assert!(kw(id, Keyword::Haste) && kw(id, Keyword::Hexproof)),
        44 | 93 => {
            assert!(!g.obj(drake()).tapped);
            opposing_entry(g.clone());
        }
        45 => assert_eq!(g.player(A).graveyard.len(), 1),
        46 => check(4, 4),
        47 => check(2, 2),
        49 => check(3, 3),
        50 => {
            check(10, 10);
            assert!(g.obj(id).tapped);
            assert!(g.obj(id).counters.values().any(|&v| v == 2));
        }
        51 => assert!(g
            .player(B)
            .graveyard
            .iter()
            .any(|&c| g.obj(c).card.name == "Savannah Lions")),
        52 => check(2, 4),
        53 => assert_eq!(stats(bear()), (6, 2)),
        54 => assert!(kw(id, Keyword::Defender)),
        55 => check(5, 5),
        56 => assert!(kw(bear(), Keyword::Flying) && kw(bear(), Keyword::Shroud)),
        57 => assert!(kw(id, Keyword::Vigilance)),
        58 => assert!(kw(id, Keyword::Shroud)),
        60 => {
            check(4, 2);
            assert!(!g.obj(id).counters.is_empty());
        }
        61 => assert!(kw(id, Keyword::Flying)),
        62 => assert_eq!(g.obj(drake()).controller, B),
        63 => {
            let d = find(g, "Ancient Brontodon");
            assert_eq!(stats(d), (10, 10));
            assert!(kw(d, Keyword::Hexproof));
        }
        64 => {
            assert_eq!(g.obj(drake()).controller, A);
            assert_eq!(stats(drake()), (-1, 2));
            assert!(!kw(drake(), Keyword::Flying));
        }
        65 => assert!(kw(id, Keyword::Defender)),
        66 => check(2, 2),
        69 => assert!(kw(id, Keyword::Trample)),
        70 => check(2, 2),
        71 => assert!(kw(id, Keyword::FirstStrike)),
        72 => check(5, 5),
        73 => {
            let mut game = g.clone();
            let a=game.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&t|t==Target::Object(bear())))).unwrap();
            game.submit(A, a).unwrap();
            settle(&mut game);
            assert_eq!(game.card_view(bear()).power, Some(4));
        }
        74 => assert!(
            kw(id, Keyword::Reach)
                && kw(id, Keyword::Vigilance)
                && kw(id, Keyword::Deathtouch)
                && kw(id, Keyword::Haste)
                && kw(id, Keyword::Hexproof)
        ),
        75 => {
            assert!(kw(bear(), Keyword::Vigilance));
            assert_eq!(stats(bear()), (2, 3));
        }
        76 => assert!(kw(id, Keyword::FirstStrike) && kw(bear(), Keyword::FirstStrike)),
        77 => {
            assert!(kw(bear(), Keyword::FirstStrike));
            assert_eq!(stats(bear()), (5, 2));
        }
        78 | 79 => assert!(kw(
            find(g, "Watchwolf"),
            if n == 78 {
                Keyword::Flying
            } else {
                Keyword::Haste
            }
        )),
        80 => assert_eq!(stats(bear()), (3, 2)),
        82 => assert!(kw(id, Keyword::Flying)),
        83 => check(2, 3),
        84 => {
            assert!(g.obj(id).tapped);
            check(3, 1);
        }
        85 => check(6, 6),
        86 => assert!(kw(bear(), Keyword::Shroud)),
        88 => assert!(kw(bear(), Keyword::Flying)),
        90 => check(5, 5),
        92 => check(3, 4),
        94 => assert_eq!(stats(drake()), (1, 1)),
        97 => assert!(kw(id, Keyword::Flying) && kw(id, Keyword::Lifelink)),
        98 => check(3, 3),
        99 => check(2, 3),
        _ => unreachable!(),
    }
}
fn opposing_entry(mut g: Game) {
    for _ in 0..90 {
        if matches!(g.pending(), Decision::Priority { player: B })
            && g.active == B
            && g.step == mtg_engine::Step::Main1
        {
            let id = *g
                .player(B)
                .hand
                .iter()
                .find(|&&id| g.obj(id).card.name == "Memnite")
                .unwrap();
            g.submit(B, Action::cast(id, vec![])).unwrap();
            settle(&mut g);
            assert!(g.battlefield.iter().any(|&c| g.obj(c).controller == B
                && g.obj(c).card.name == "Memnite"
                && g.obj(c).tapped));
            return;
        }
        let (p, a) = mtg_engine::scenario::default_answer(&g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("no opposing main phase")
}
fn attack_bonus(mut g: Game, n: u64) {
    let bear = host(&g);
    for _ in 0..30 {
        if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(bear, Target::Player(B))],
                },
            )
            .unwrap();
            let v = g.card_view(bear);
            match n {
                32 => {
                    assert!(v.keywords.contains(&Keyword::Menace));
                    assert_eq!(v.power, Some(3))
                }
                37 => assert_eq!(v.power, Some(4)),
                96 => assert!(v.keywords.contains(&Keyword::Lifelink)),
                _ => unreachable!(),
            }
            return;
        }
        let (p, a) = mtg_engine::scenario::default_answer(&g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("no attack step")
}
