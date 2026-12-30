//! Cast, resolve and activate each printed ability with independent state checks.
use super::super::stride_tests::tap::replay;
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    Zone,
};
const ALLY: &str = "Elite Vanguard";
const BIG: &str = "Rumbling Baloth";
const SMALL: &str = "Fugitive Wizard";
const ART: &str = "Memnite";
fn key(r: &Value) -> usize {
    r["tap_id"].as_u64().unwrap() as usize
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .expect(n)
}
fn has(g: &Game, ids: &[ObjectId], n: &str) -> bool {
    ids.iter().any(|&x| g.obj(x).card.name == n)
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let c = g.card_view(id);
    (c.power.unwrap(), c.toughness.unwrap())
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn sub(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a).unwrap();
}
fn advance(g: &mut Game, i: usize, goal: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if goal(g) {
            return;
        }
        let who = g.pending().player().unwrap();
        let action = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::PickTargets {
                mut options, max, ..
            } => {
                let target = if i == 88 || i == 108 {
                    Target::Player(B)
                } else {
                    Target::Object(find(g, ALLY))
                };
                options.sort_by_key(|t| *t != target);
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::PickCards {
                mut options, max, ..
            } => {
                let want = match i {
                    48 => "Mons's Goblin Raiders",
                    96 => "Forest",
                    103 | 124 => "Wind Drake",
                    125 => "Bone Saw",
                    _ => "Forest",
                };
                options.sort_by_key(|&t| g.obj(t).card.name != want);
                Action::PickCards {
                    cards: options.into_iter().take(max).collect(),
                }
            }
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            _ => practice::bot(g, who),
        };
        sub(g, action);
    }
    panic!("timeout {i} {:?}", g.pending())
}
fn settle(g: &mut Game, i: usize) {
    advance(g, i, |h| {
        matches!(h.pending(), Decision::Priority { .. }) && h.stack.is_empty()
    })
}
fn main(g: &mut Game, p: PlayerId, i: usize) {
    advance(g, i, |h| {
        h.active == p
            && h.step == Step::Main1
            && h.stack.is_empty()
            && matches!(h.pending(),Decision::Priority{player}if player==p)
    })
}
pub(super) fn prepare(_: &mut Game, _: &Value) {}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    if sel.hand_menu.is_some() {
        if key(r) == 112 {
            return m
                .choices
                .iter()
                .position(|x| matches!(x.answer, Answer::Submit(Action::PlayLand { .. })));
        }
        return m.choices.iter().position(|x| {
            matches!(
                x.answer,
                Answer::Submit(Action::PlayLand { .. } | Action::Cast { .. })
            )
        });
    }
    if !sel.cards.is_empty() {
        return None;
    }
    let wanted = match key(r) {
        48 => "Mons's Goblin Raiders",
        125 => "Bone Saw",
        _ => return None,
    };
    m.choices.iter().position(|x| {
        x.key
            .strip_prefix("card:")
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| g.obj(ObjectId(n - 1)).card.name == wanted)
    })
}
pub(super) fn resolved(g: &Game, r: &Value) {
    assert_eq!(g.obj(find(g, name(r))).controller, A)
}
fn entry(mut g: Game, r: &Value) -> Game {
    let i = key(r);
    let source = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(
        matches!(a,Action::Cast{card,..}|Action::PlayLand{card,..}if card==source),
        "expected cast {i} {a:?}"
    );
    sub(&mut g, a);
    settle(&mut g, i);
    resolved(&g, r);
    g
}
fn zone(i: usize) -> Zone {
    match i {
        1 | 7 | 70 | 88 | 93 | 94 => Zone::Hand,
        11 | 14 | 23 | 29 | 49 | 61 | 62 | 98 | 110 => Zone::Graveyard,
        _ => Zone::Battlefield,
    }
}
fn setup(g: Game, r: &Value) -> Game {
    let i = key(r);
    if zone(i) == Zone::Hand {
        let mut f = g;
        if matches!(i, 93 | 94) {
            advance(&mut f, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            let id = find(&f, ALLY);
            sub(
                &mut f,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            );
            settle(&mut f, i);
        }
        return f;
    }
    if i == 29 {
        entry(g.clone(), r);
        return g;
    }
    let mut f = entry(g, r);
    if !matches!(i, 4 | 19 | 24 | 48 | 50 | 71 | 90 | 113) {
        main(&mut f, B, i);
        main(&mut f, A, i)
    }
    if i == 57 {
        let id = find(&f, "Forest");
        let a = f.legal_mana_actions(A, &|x| x == id).remove(0);
        sub(&mut f, a)
    }
    f
}
fn source(g: &Game, r: &Value, z: Zone) -> ObjectId {
    let n = name(r);
    match z {
        Zone::Hand => g.player(A).hand[0],
        Zone::Graveyard => *g
            .player(A)
            .graveyard
            .iter()
            .find(|&&x| g.obj(x).card.name == n)
            .unwrap(),
        _ => find(g, n),
    }
}
fn act(g: &Game, r: &Value, z: Zone, index: usize, mana: bool) -> Action {
    let id = source(g, r, z);
    let i = key(r);
    if mana {
        return g
            .legal_mana_actions(A, &|s| s == id)
            .into_iter()
            .find(|a| matches!(a,Action::ActivateMana{index:k,..}if *k==index))
            .expect("mana");
    }
    let a = g.player(A);
    let desired = match i {
        1 | 97 | 119 | 125 => Some(Target::Object(
            *a.graveyard
                .iter()
                .find(|&&x| {
                    g.obj(x).card.name
                        == match i {
                            1 => "Forest",
                            125 => "Bone Saw",
                            _ => "Storm Crow",
                        }
                })
                .unwrap(),
        )),
        37 | 43 | 45 | 60 | 76 | 88 | 91 => Some(Target::Player(B)),
        56 => Some(Target::Player(A)),
        7 | 15 | 26 | 28 | 36 | 44 | 46 | 47 | 54 | 55 | 57 | 58 | 69 | 74 | 77 | 86 | 123 => {
            Some(Target::Object(find(
                g,
                match i {
                    7 => "Wind Drake",
                    15 | 44 => "Coastline Chimera",
                    26 | 46 | 58 | 69 | 77 => BIG,
                    28 => "Mana Confluence",
                    36 | 47 => "Fervor",
                    54 | 57 => "Forest",
                    55 => "Cloud Sprite",
                    74 => "Mons's Goblin Raiders",
                    86 => "Iron-Heart Chimera",
                    _ => "Mana Confluence",
                },
            )))
        }
        _ => Some(Target::Object(find(g, ALLY))),
    };
    let mut actions = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .filter(|a| matches!(a,Action::Activate{index:j,..}if *j==index))
        .collect::<Vec<_>>();
    actions.sort_by_key(|a| {
        if let Action::Activate { choices: c, .. } = a {
            let goals = c.targets.iter().flatten().copied().collect::<Vec<_>>();
            let cost = c
                .sacrifice
                .iter()
                .chain(c.cost_picks.iter().flatten())
                .copied()
                .collect::<Vec<_>>();
            let favor = match i {
                40 => "Ageless Guardian",
                13 | 65 | 127 => "Forest",
                24 | 31 | 72 | 102 | 107 | 109 => ALLY,
                _ => ART,
            };
            (
                goals.first().copied() != desired,
                goals.len().abs_diff(1),
                c.x.abs_diff(2),
                !has(g, &cost, favor),
                cost.contains(&id) || i == 57 && cost.contains(&find(g, "Forest")),
            )
        } else {
            unreachable!()
        }
    });
    actions
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("missing activation {i} {index} {z:?}"))
}
fn primary(i: usize) -> (usize, bool) {
    match i {
        108 | 112 => (0, true),
        115 | 121 => (1, true),
        _ => (0, false),
    }
}
fn run(g: Game, r: &Value, mut proof: Option<(&mut Vec<Value>, &[Value])>) {
    let i = key(r);
    let probe = proof.is_none();
    if probe && matches!(i, 50 | 112) {
        alternate(g.clone(), i);
    }
    if zone(i) == Zone::Hand && proof.is_none() {
        entry(g.clone(), r);
    }
    let mut f = setup(g, r);
    let z = zone(i);
    let mut submit = |g: &mut Game, zone, j, mana| {
        let a = act(g, r, zone, j, mana);
        let a = if let Some((frames, rp)) = &mut proof {
            replay(g, r, zone, a, frames, rp)
        } else {
            a
        };
        sub(g, a);
        settle(g, i);
    };
    if matches!(i, 99 | 117) {
        submit(&mut f, z, 0, true)
    }
    let b = f.clone();
    let (j, mana) = primary(i);
    submit(&mut f, z, j, mana);
    if probe {
        extra(&f, &b, r, z)
    }
    verify(&mut f, &b, r, z);
    if i == 91 {
        submit(&mut f, z, 1, false);
        assert_eq!(b.player(B).life, f.player(B).life + 2)
    }
    if i == 54 {
        let mut t = b.clone();
        submit(&mut t, z, 1, false);
        assert!(has(&t, &t.player(A).hand, "Forest"))
    }
}
pub(super) fn check(g: Game, r: &Value) {
    run(g, r, None)
}
pub(super) fn activate(g: Game, r: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    run(g, r, Some((frames, replies)))
}

fn verify(g: &mut Game, b: &Game, r: &Value, z: Zone) {
    let i = key(r);
    let n = name(r);
    let id = source(b, r, z);
    let ally = find(b, ALLY);
    let other = find(b, BIG);
    let art = find(b, ART);
    let a = g.player(A);
    let o = g.player(B);
    let before = b.player(A);
    let enemy = b.player(B);
    let delta = |c, x, y| {
        let (p, t) = pt(b, c);
        assert_eq!(pt(g, c), (p + x, t + y), "{n}")
    };
    let self_up = |x, y| delta(id, x, y);
    let kw = |x, k| assert!(g.card_view(x).keywords.contains(&k), "{n} missing {k:?}");
    let token = |t: &str| {
        let ids = g
            .battlefield
            .iter()
            .copied()
            .filter(|&x| g.obj(x).token && g.characteristics(x).types.has_subtype(t))
            .collect::<Vec<_>>();
        assert!(!ids.is_empty(), "{n} no {t}");
        ids
    };
    let gain = |count| assert_eq!(a.life, before.life + count, "{n}");
    let damage = |count| assert_eq!(o.life, enemy.life - count, "{n}");
    let draw = |count| assert_eq!(before.library.len(), a.library.len() + count, "{n}");
    let gone = || assert!(!g.battlefield.contains(&id), "{n}");
    let tohand = || assert!(has(g, &a.hand, n), "{n}");
    let sent = || assert!(has(g, &a.graveyard, n), "{n}");
    let banish = || assert!(has(g, &a.exile, n), "{n}");
    let reanimate = || {
        let x = *g
            .battlefield
            .iter()
            .find(|&&o| g.obj(o).moved_from == Some(id))
            .expect("return permanent");
        assert!(g.obj(x).tapped);
        x
    };
    let lands = || {
        g.battlefield
            .iter()
            .copied()
            .filter(|&x| !b.battlefield.contains(&x) && g.obj(x).controller == A)
            .collect::<Vec<_>>()
    };
    let regen = || assert_eq!(g.obj(id).regen_shields, 1);
    let mana = |n| {
        assert_eq!(
            a.pool
                .units()
                .iter()
                .filter(|u| u.source == Some(id))
                .count(),
            n
        )
    };
    let returned = |count| assert_eq!(a.hand.len(), before.hand.len() + count);
    match i {
        0 => {
            draw(1);
            assert!(has(g, &a.graveyard, ART))
        }
        1 => {
            sent();
            assert_eq!(lands().len(), 1);
            let l = lands()[0];
            assert_eq!(g.obj(l).card.name, "Forest");
            assert!(g.obj(l).tapped)
        }
        2 | 6 => {
            gone();
            tohand();
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 1)
        }
        3 => {
            draw(1);
            assert!(!g.obj(id).tapped)
        }
        4 => {
            let t = token("Goblin")[0];
            assert_eq!(pt(g, t), (3, 1));
            kw(t, Keyword::Haste);
            let cur = pt(g, id);
            main(g, B, i);
            assert_eq!(pt(g, t), (1, 1));
            assert_eq!(pt(g, id).0, cur.0 - 2)
        }
        5 => {
            gain(-8);
            let mut count = 0;
            for &x in &b.battlefield {
                if b.obj(x).controller == A && b.card_view(x).power.is_some() {
                    count += 1;
                    kw(x, Keyword::Indestructible)
                }
            }
            draw(count);
            assert!(!g
                .card_view(other)
                .keywords
                .contains(&Keyword::Indestructible))
        }
        7 => {
            sent();
            assert!(has(g, &o.graveyard, "Wind Drake"))
        }
        8 => {
            kw(id, Keyword::Lifelink);
            self_up(1, 0)
        }
        9 | 10 | 27 | 67 | 73 | 91 | 95 => {
            self_up(1, 1);
            if i == 10 {
                assert!(g.obj(art).tapped || g.obj(ally).tapped)
            }
            if i == 95 {
                assert_eq!(o.exile.len(), 1)
            }
        }
        11 | 110 => {
            tohand();
            assert_eq!(a.graveyard.len() + 1, before.graveyard.len())
        }
        12 | 48 | 51 | 53 | 79 | 92 => {
            self_up(1, 0);
            if i == 92 {
                kw(id, Keyword::Haste)
            }
            if i == 48 {
                assert!(has(g, &a.hand, "Mons's Goblin Raiders"))
            }
        }
        13 => {
            assert!(has(g, &g.battlefield, "Misshapen Fiend"));
            assert!(has(g, &a.graveyard, "Forest"))
        }
        14 => {
            reanimate();
            assert_eq!(a.exile.len(), 7);
            assert!(a.graveyard.is_empty())
        }
        15 | 44 | 86 => {
            gone();
            sent();
            let host = find(
                g,
                if i == 86 {
                    "Iron-Heart Chimera"
                } else {
                    "Coastline Chimera"
                },
            );
            delta(host, 2, 2);
            kw(
                host,
                match i {
                    15 => Keyword::FirstStrike,
                    44 => Keyword::Vigilance,
                    _ => Keyword::Flying,
                },
            )
        }
        16 => {
            self_up(2, 0);
            assert_eq!(a.hand.len() + 1, before.hand.len())
        }
        17 => self_up(pt(b, id).0, 0),
        18 | 19 | 24 | 68 | 72 | 118 | 120 => {
            regen();
            if i == 68 {
                gain(-3)
            }
            if matches!(i, 18 | 24 | 72) {
                assert_eq!(a.graveyard.len(), before.graveyard.len() + 1)
            }
        }
        20 => {
            gone();
            sent();
            assert!(!g.can_block(other, ally));
        }
        21 => self_up(3, 3),
        22 => {
            assert_eq!(plus(g, id), 2);
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 2)
        }
        23 => {
            banish();
            kw(ally, Keyword::Indestructible)
        }
        25 => {
            self_up(1, 1);
            kw(id, Keyword::Menace);
            assert_eq!(plus(g, id), 1);
            let again = act(g, r, z, 0, false);
            sub(g, again);
            settle(g, i);
            assert_eq!(plus(g, id), 1)
        }
        26 | 46 => {
            assert_eq!(g.obj(other).damage, 2);
            if i == 46 {
                assert_eq!(plus(g, id), 1)
            } else {
                assert!(has(g, &a.graveyard, ART))
            }
        }
        28 => {
            returned(1);
            assert!(g.obj(find(g, "Mana Confluence")).tapped)
        }
        29 => {
            assert_eq!(plus(g, reanimate()), 1);
            assert!(has(g, &a.exile, "Storm Crow"))
        }
        30 | 42 => {
            draw(1);
            returned(0);
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 1)
        }
        31 => {
            gain(1);
            draw(1);
            assert!(has(g, &a.graveyard, ALLY))
        }
        32 => {
            let hits = b
                .battlefield
                .iter()
                .filter(|&&x| !g.battlefield.contains(&x) || g.obj(x).damage == 2)
                .count();
            assert_eq!(
                hits + usize::from(a.life == before.life - 2)
                    + usize::from(o.life == enemy.life - 2),
                1
            )
        }
        33 => {
            delta(ally, 2, 0);
            assert_eq!(
                b.battlefield
                    .iter()
                    .filter(|&&x| !b.obj(x).tapped && g.obj(x).tapped)
                    .count(),
                2
            )
        }
        34 => self_up(3, 3),
        35 => {
            self_up(1, 1);
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })))
        }
        36 => {
            gone();
            sent();
            assert!(has(g, &o.graveyard, "Fervor"))
        }
        37 => {
            assert_eq!(o.library.len(), enemy.library.len() + 1);
            assert!(has(g, &o.library, "Raging Goblin"))
        }
        38 => {
            gone();
            kw(find(g, "Gigantosaurus"), Keyword::Flying);
            assert!(!g.card_view(ally).keywords.contains(&Keyword::Flying))
        }
        39 => {
            assert_eq!(plus(g, id), 3);
            main(g, B, i);
            main(g, A, i);
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })))
        }
        40 => {
            assert_eq!(o.hand.len() + 1, enemy.hand.len());
            assert!(has(g, &a.graveyard, "Ageless Guardian"))
        }
        41 => {
            assert_eq!(a.hand.len() + 1, before.hand.len());
            assert_ne!(b.card_view(id).keywords, g.card_view(id).keywords)
        }
        43 => {
            damage(5);
            assert_eq!(plus(g, id), 5)
        }
        45 | 60 | 88 => {
            damage(2);
            if i == 88 {
                sent()
            }
        }
        47 => {
            gone();
            assert!(has(g, &o.graveyard, "Fervor"));
            delta_or_persist(g, b, id, n)
        }
        49 => {
            banish();
            let bats = token("Bat");
            assert_eq!(bats.len(), 2);
            for x in bats {
                assert!(g.obj(x).tapped);
                kw(x, Keyword::Flying);
                assert_eq!(pt(g, x), (1, 1))
            }
        }
        50 => self_up(1, 0),
        52 => {
            let x = find(g, ALLY);
            assert_ne!(x, ally);
            assert_eq!(plus(g, x), 1)
        }
        54 => {
            assert_eq!(lands().len(), 1);
            assert_eq!(g.obj(lands()[0]).card.name, "Forest")
        }
        55 => kw(find(g, "Cloud Sprite"), Keyword::Lifelink),
        56 | 66 => {
            let life = a.life;
            let spell = *a
                .hand
                .iter()
                .find(|&&x| g.obj(x).card.name == "Shock")
                .unwrap();
            sub(g, Action::cast(spell, vec![Target::Player(A)]));
            settle(g, i);
            assert_eq!(g.player(A).life, life - 1)
        }
        57 => {
            returned(1);
            assert!(!g.obj(find(b, "Forest")).tapped)
        }
        58 => {
            returned(1);
            delta(other, -(a.hand.len() as i32), 0)
        }
        59 => kw(id, Keyword::Lifelink),
        61 => {
            banish();
            assert_eq!(pt(g, token("Officer")[0]), (1, 1))
        }
        62 => {
            banish();
            assert_eq!(plus(g, ally), 2)
        }
        63 => {
            gone();
            tohand()
        }
        64 | 65 => {
            draw(1);
            assert_eq!(token("Treasure").len(), 1);
            if i == 64 {
                gone()
            } else {
                assert!(has(g, &a.graveyard, "Forest"))
            }
        }
        69 => {
            assert_eq!(plus(g, id), 1);
            assert!(has(g, &o.exile, BIG));
            assert_eq!(before.life, 37)
        }
        70 => {
            sent();
            kw(ally, Keyword::Haste)
        }
        71 | 84 | 90 => self_up(1, -1),
        74 => kw(find(g, "Mons's Goblin Raiders"), Keyword::Haste),
        75 => {
            draw(1);
            returned(1)
        }
        76 => {
            returned(1);
            assert_eq!(o.library.len() + 2, enemy.library.len());
            assert_eq!(o.graveyard.len(), enemy.graveyard.len() + 2)
        }
        77 => {
            returned(3);
            assert!(has(g, &o.hand, BIG))
        }
        78 => {
            returned(1);
            kw(ally, Keyword::Shroud)
        }
        80 => {
            gain(-1);
            draw(1);
            gone()
        }
        81 => {
            kw(ally, Keyword::Menace);
            kw(ally, Keyword::Haste)
        }
        82 => {
            kw(ally, Keyword::Flying);
            assert_eq!(a.exile.len(), 1)
        }
        83 => self_up(2, -2),
        85 => {
            let p = pt(b, id).0;
            self_up(p, p);
            sent()
        }
        87 => {
            assert!(has(g, &a.exile, "Shock"));
            assert_eq!(plus(g, id), 1)
        }
        89 => assert_eq!(pt(g, token("Eldrazi")[0]), (10, 10)),
        93 | 94 => {
            sent();
            delta(ally, 3, if i == 93 { 1 } else { 3 });
            kw(
                ally,
                if i == 93 {
                    Keyword::FirstStrike
                } else {
                    Keyword::DoubleStrike
                },
            )
        }
        96 | 104 => {
            gone();
            let ls = lands();
            assert_eq!(ls.len(), 2);
            assert!(ls.iter().all(|&x| g.obj(x).tapped));
            if i == 96 {
                assert!(has(g, &ls, "Forest") && has(g, &ls, "Plains"))
            }
        }
        97 => {
            assert!(has(g, &a.exile, "Storm Crow"));
            gain(1);
            assert_eq!(plus(g, id), 1)
        }
        98 => {
            reanimate();
        }
        99 | 117 => {
            assert!(b.obj(id).tapped);
            assert!(!g.obj(id).tapped);
            if i == 117 {
                self_up(-1, -1)
            }
        }
        100 => assert_eq!(pt(g, token("Elf")[0]), (2, 2)),
        101 => {
            gone();
            sent();
            returned(3);
            draw(3)
        }
        102 => {
            gain(1);
            assert!(has(g, &a.graveyard, ALLY))
        }
        103 => {
            let x = lands()[0];
            assert_eq!(g.obj(x).controller, A);
            assert_eq!(g.obj(x).card.name, "Wind Drake");
            kw(x, Keyword::Haste);
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, "Wind Drake"))
        }
        105 => {
            delta(ally, 2, 0);
            kw(ally, Keyword::Trample)
        }
        106 => {
            gone();
            assert_eq!(a.hand.len(), 7);
            assert_eq!(o.hand.len(), 7);
            assert_eq!(o.graveyard.len(), enemy.graveyard.len() + enemy.hand.len())
        }
        107 => {
            assert_eq!(plus(g, id), 1);
            assert!(has(g, &a.graveyard, ALLY))
        }
        108 => {
            mana(1);
            let x = token("Spirit")[0];
            assert_eq!(g.obj(x).controller, B);
            assert_eq!(pt(g, x), (1, 1))
        }
        109 => {
            draw(1);
            assert!(has(g, &a.graveyard, ALLY))
        }
        111 => {
            gone();
            assert_eq!(token("Treasure").len(), 2)
        }
        112 => mana(1),
        113 => {
            assert_eq!(plus(g, id), 2);
            assert!(has(g, &a.graveyard, ART))
        }
        114 => {
            self_up(2, 2);
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })))
        }
        115 => mana(5),
        116 => {
            draw(1);
            assert!(g.obj(find(g, SMALL)).tapped || g.obj(id).tapped)
        }
        119 => {
            gain(-2);
            assert!(has(g, &a.hand, "Storm Crow"))
        }
        121 => {
            mana(1);
            let energy = CounterKind::Named("ENERGY".into());
            assert_eq!(b.player_counter(A, &energy), 1);
            assert_eq!(g.player_counter(A, &energy), 0)
        }
        122 => {
            delta(ally, 1, 0);
            delta(art, 1, 0);
            delta(other, 0, 0)
        }
        123 => {
            assert!(has(g, &o.graveyard, "Mana Confluence"));
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 1)
        }
        124 => assert!(has(g, &a.hand, "Wind Drake")),
        125 => {
            assert!(has(g, &a.graveyard, ART));
            assert_eq!(lands().len(), 1);
            assert_eq!(g.obj(lands()[0]).card.name, "Bone Saw")
        }
        126 => {
            gone();
            assert!(has(g, &a.hand, "Storm Crow"))
        }
        127 => {
            self_up(1, 1);
            assert_eq!(lands().len(), 1);
            assert!(!g.obj(lands()[0]).tapped)
        }
        _ => panic!("untested {i}"),
    }
}
fn delta_or_persist(g: &Game, b: &Game, id: ObjectId, n: &str) {
    let x = find(g, n);
    assert_ne!(x, id);
    let (p, t) = pt(b, id);
    assert_eq!(pt(g, x), (p - 1, t - 1));
}

fn alternate(mut g: Game, i: usize) {
    let id = g.player(A).hand[0];
    let old = g.battlefield.clone();
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.face_down||choices.alt==Some(mtg_engine::decision::AltCast::Dash))).expect("alternate");
    sub(&mut g, a);
    settle(&mut g, i);
    let x = *g.battlefield.iter().find(|&&o| !old.contains(&o)).unwrap();
    if i == 50 {
        assert!(g.card_view(x).keywords.contains(&Keyword::Haste));
        main(&mut g, B, i);
        assert!(has(&g, &g.player(A).hand, "Lightning Berserker"));
    } else {
        assert_eq!(pt(&g, x), (2, 2));
        let a = g.legal_actions_of_card(A, x).into_iter().next().unwrap();
        sub(&mut g, a);
        settle(&mut g, i);
        assert!(!g.obj(x).form.face_down && g.obj(x).card.name == "Zoetic Cavern");
    }
}
fn extra(g: &Game, b: &Game, r: &Value, z: Zone) {
    let i = key(r);
    let id = source(b, r, z);
    match i {
        43 | 18 | 19 | 24 | 68 | 72 | 118 | 120 => {
            let mut db = practice::catalog_db(&[]);
            let mut f = if i == 43 { b } else { g }.clone();
            if i == 24 {
                for _ in 0..2 {
                    f.create_card(A, db.get("Swamp").unwrap(), Zone::Battlefield);
                }
            }
            if i == 24 {
                let mut h = b.clone();
                main(&mut h, B, i);
                main(&mut h, A, i);
                assert_eq!(h.player(A).graveyard.len(), b.player(A).graveyard.len() + 1)
            }
            let s = f.create_card(
                A,
                db.get(if i == 43 { "Shock" } else { "Murder" }).unwrap(),
                Zone::Hand,
            );
            sub(
                &mut f,
                Action::cast(
                    s,
                    vec![if i == 43 {
                        Target::Player(B)
                    } else {
                        Target::Object(id)
                    }],
                ),
            );
            settle(&mut f, i);
            if i == 43 {
                let mut h = b.clone();
                let ally = find(b, ALLY);
                sub(
                    &mut h,
                    Action::Activate {
                        source: id,
                        index: 0,
                        choices: mtg_engine::Choices {
                            targets: vec![vec![Target::Player(B), Target::Object(ally)]],
                            ..Default::default()
                        },
                    },
                );
                advance(&mut h, i, |f| {
                    matches!(f.pending(), Decision::Allocate { .. })
                });
                sub(
                    &mut h,
                    Action::Allocate {
                        amounts: vec![4, 1],
                    },
                );
                settle(&mut h, i);
                assert_eq!(h.player(B).life, b.player(B).life - 4);
                assert!(!h.battlefield.contains(&ally));
                assert_eq!(plus(&h, id), 5);
                assert_eq!(pt(&f, id), (3, 3));
                main(&mut f, B, i);
                assert_eq!(pt(&f, id), (2, 2))
            } else {
                assert!(f.battlefield.contains(&id));
                assert!(f.obj(id).tapped);
                assert_eq!(f.obj(id).regen_shields, 0)
            }
        }
        96 | 99 | 102 | 104 | 105 | 108 | 109 | 111 | 112 | 115 | 117 | 121 | 122 | 123 | 126 => {
            let mut f = b.clone();
            if !matches!(i, 99 | 117) {
                let a = act(&f, r, z, if matches!(i, 115 | 121) { 1 } else { 0 }, true);
                sub(&mut f, a);
                settle(&mut f, i);
            }
            assert_eq!(
                f.player(A)
                    .pool
                    .units()
                    .iter()
                    .filter(|u| u.source == Some(id))
                    .count(),
                if i == 99 {
                    3
                } else if i == 115 {
                    5
                } else {
                    1
                }
            );
        }
        71 | 90 => {
            let mut db = practice::catalog_db(&[]);
            let mut f = b.clone();
            let x = f.create_card(A, db.get(name(r)).unwrap(), Zone::Graveyard);
            f.create_card(A, db.get("Island").unwrap(), Zone::Hand);
            let a = f
                .legal_actions_of_card(A, x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("graveyard");
            sub(&mut f, a);
            settle(&mut f, i);
            let y = *f
                .battlefield
                .iter()
                .find(|&&o| !b.battlefield.contains(&o))
                .unwrap();
            if i == 71 {
                assert!(f.obj(y).token);
                assert_eq!(pt(&f, y), (4, 4));
                assert!(f.characteristics(y).types.has_subtype("Zombie"))
            } else {
                assert!(f.card_view(y).keywords.contains(&Keyword::Haste));
                main(&mut f, B, i);
                assert!(!f.battlefield.contains(&y))
            }
            assert!(has(&f, &f.player(A).exile, name(r)));
        }
        17 | 63 => {
            let mut db = practice::catalog_db(&[]);
            let mut f = b.clone();
            for _ in 0..4 {
                f.create_card(B, db.get("Plains").unwrap(), Zone::Battlefield);
            }
            main(&mut f, B, i);
            let a = f
                .legal_actions_of_card(B, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("opponent activation");
            sub(&mut f, a);
            settle(&mut f, i);
            if i == 17 {
                assert_eq!(pt(&f, id), (4, 2))
            } else {
                assert!(has(&f, &f.player(A).hand, name(r)))
            }
        }
        20 => {
            let mut f = g.clone();
            let mut db = practice::catalog_db(&[]);
            let s = f.create_card(B, db.get("Shock").unwrap(), Zone::Hand);
            f.create_card(B, db.get("Mountain").unwrap(), Zone::Battlefield);
            advance(
                &mut f,
                i,
                |h| matches!(h.pending(),Decision::Priority{player}if player==B),
            );
            assert!(f
                .check_action(B, &Action::cast(s, vec![Target::Object(find(g, ALLY))]))
                .is_err());
            assert!(f
                .check_action(B, &Action::cast(s, vec![Target::Object(find(g, ART))]))
                .is_ok());
        }
        40 | 113 => {
            let mut db = practice::catalog_db(&[]);
            let mut f = if i == 40 { b } else { g }.clone();
            let (card, zone) = if i == 40 {
                ("Ageless Guardian", Zone::Graveyard)
            } else {
                (ART, Zone::Battlefield)
            };
            let to = f.create_card(A, db.get(card).unwrap(), zone);
            let s = f.create_card(A, db.get("Murder").unwrap(), Zone::Hand);
            for _ in 0..3 {
                f.create_card(A, db.get("Swamp").unwrap(), Zone::Battlefield);
            }
            sub(&mut f, Action::cast(s, vec![Target::Object(id)]));
            for _ in 0..40 {
                if f.stack.is_empty() && matches!(f.pending(), Decision::Priority { .. }) {
                    break;
                }
                let a = match f.pending() {
                    Decision::Priority { .. } => Action::Pass,
                    Decision::PickTargets { options, .. } => {
                        assert!(options.contains(&Target::Object(to)));
                        Action::PickTargets {
                            targets: vec![Target::Object(to)],
                        }
                    }
                    Decision::PickOptions { .. } => Action::PickOptions { picks: vec![0] },
                    _ => mtg_engine::scenario::default_answer(&f).unwrap().1,
                };
                sub(&mut f, a)
            }
            assert!(!f.battlefield.contains(&id));
            if i == 40 {
                assert!(has(&f, &f.player(A).hand, card))
            } else {
                assert_eq!(plus(&f, to), 2)
            }
        }
        89 => {
            let mut f = b.clone();
            let mut db = practice::catalog_db(&[]);
            let s = f.create_card(B, db.get("Shock").unwrap(), Zone::Hand);
            f.create_card(B, db.get("Mountain").unwrap(), Zone::Battlefield);
            sub(&mut f, Action::Pass);
            sub(&mut f, Action::cast(s, vec![Target::Object(id)]));
            assert_eq!(f.stack.len(), 2);
            advance(&mut f, i, |h| {
                !matches!(h.pending(), Decision::Priority { .. })
            });
            for pick in [0, 1] {
                let mut h = f.clone();
                sub(&mut h, Action::PickOptions { picks: vec![pick] });
                if let Decision::PickCards { options, .. } = h.pending() {
                    assert!(options.iter().all(|&x| h.mana_value_of(x) >= 1));
                    assert!(options.contains(&find(&h, BIG)));
                    sub(
                        &mut h,
                        Action::PickCards {
                            cards: vec![find(&f, BIG)],
                        },
                    )
                }
                settle(&mut h, i);
                assert_eq!(h.obj(id).damage, if pick == 0 { 2 } else { 0 });
                assert_eq!(
                    h.player(B).graveyard.len(),
                    b.player(B).graveyard.len() + 1 + usize::from(pick == 0)
                );
            }
        }
        114 => {
            let mut f = b.clone();
            let mut db=practice::catalog_db(&["Name:Discard trial\nManaCost:1\nTypes:Artifact\nA:AB$ GainLife | Cost$ Discard<1/Card> | LifeAmount$ 1 | Defined$ You"]);
            let s = f.create_card(A, db.get("Discard trial").unwrap(), Zone::Battlefield);
            let x = f.create_card(A, db.get(name(r)).unwrap(), Zone::Hand);
            let a=f.legal_actions_of_card(A,s).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.discard.contains(&x)||choices.cost_picks.iter().flatten().any(|&k|k==x))).unwrap();
            sub(&mut f, a);
            let ex = *f
                .player(A)
                .exile
                .iter()
                .find(|&&y| f.obj(y).moved_from == Some(x))
                .unwrap();
            advance(&mut f, i, |h| h.cast_window().is_some());
            let mut decline = f.clone();
            sub(&mut decline, Action::Pass);
            settle(&mut decline, i);
            assert!(has(&decline, &decline.player(A).graveyard, name(r)));
            let cast = f
                .legal_actions_of_card(A, ex)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            sub(&mut f, cast);
            settle(&mut f, i);
            assert_eq!(
                f.battlefield
                    .iter()
                    .filter(|&&y| f.obj(y).card.name == name(r))
                    .count(),
                2
            );
        }
        81 => assert_eq!(b.seat.initiative, Some(A)),
        _ => {}
    }
}
