//! Real activations, including graveyard, extra-cost, and colored mana paths.
use super::*;
use mtg_engine::{card::Keyword, Zone};
fn key(r: &Value) -> usize {
    r["tap_id"]
        .as_u64()
        .map(|v| v as usize)
        .unwrap_or(usize::MAX)
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn has(g: &Game, ids: &[ObjectId], n: &str) -> bool {
    ids.iter().any(|&id| g.obj(id).card.name == n)
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn advance(g: &mut Game, until: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if until(g) {
            return;
        }
        let p = g.pending().player().unwrap();
        let act = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            Decision::PickCards { options, max, .. } => Action::PickCards {
                cards: options.into_iter().take(max).collect(),
            },
            _ => practice::bot(g, p),
        };
        g.submit(p, act).unwrap();
    }
    panic!("no progress {:?}", g.pending());
}
fn settle(g: &mut Game) {
    advance(g, |h| {
        matches!(h.pending(), Decision::Priority { .. }) && h.stack.is_empty()
    });
}
fn main(g: &mut Game, p: PlayerId) {
    advance(g, |h| {
        h.active == p
            && h.step == Step::Main1
            && matches!(h.pending(),Decision::Priority{player}if player==p)
            && h.stack.is_empty()
    });
}
pub(super) fn prepare(_g: &mut Game, _r: &Value) {}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let k = key(r);
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|v| {
            matches!(
                v.answer,
                Answer::Submit(Action::PlayLand { .. } | Action::Cast { .. }) | Answer::Aim(..)
            )
        });
    }
    if s.aiming.is_some() && matches!(k, 5 | 41 | 45 | 61) {
        let id = find(
            g,
            if k == 41 {
                "Storm Crow"
            } else {
                "Rumbling Baloth"
            },
        );
        return m
            .choices
            .iter()
            .position(|c| c.key == format!("card:{}", id.0 + 1));
    }
    if k == 26 && s.variable.is_some() {
        return m.choices.iter().position(|c| c.label == "3");
    }
    None
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let id = find(g, name(r));
    assert_eq!(g.obj(id).controller, A);
}

fn start(mut g: Game, r: &Value) -> Game {
    let n = name(r);
    let k = key(r);
    let src = g.player(A).hand[0];
    let mut a = practice::bot(&g, A);
    if k == 40 && matches!(a, Action::Activate { .. }) {
        g.submit(A, a).unwrap();
        settle(&mut g);
        a = practice::bot(&g, A);
    }
    assert!(
        matches!(a,Action::PlayLand{card,..}|Action::Cast{card,..}if card==src),
        "bot {a:?}"
    );
    g.submit(A, a).unwrap();
    settle(&mut g);
    resolved(&g, r);
    let id = find(&g, n);
    if matches!(k, 13 | 18 | 29 | 37 | 88 | 90 | 99 | 101 | 103 | 104 | 117) {
        assert!(g.obj(id).tapped, "should enter tapped");
    }
    if k == 83 {
        let mut db = practice::catalog_db(&[]);
        g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
    }
    if k == 117 {
        main(&mut g, B);
        main(&mut g, A);
    }
    main(&mut g, B);
    main(&mut g, A);
    if k == 91 {
        let a = g
            .legal_mana_actions(A, &|o| o == find(&g, "Forest"))
            .remove(0);
        g.submit(A, a).unwrap();
        settle(&mut g);
    }
    if matches!(k, 33 | 46) {
        main(&mut g, B);
        let target = find(&g, "Rumbling Baloth");
        advance(&mut g, |h| {
            matches!(h.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            B,
            Action::DeclareAttackers {
                attackers: vec![(target, Target::Player(A))],
            },
        )
        .unwrap();
        g.submit(B, Action::Pass).unwrap();
    }
    g
}
fn branches(k: usize) -> usize {
    match k {
        4
        | 9
        | 15
        | 19
        | 31
        | 32
        | 43
        | 46
        | 49..=51
        | 54
        | 57
        | 60..=62
        | 65..=68
        | 70
        | 74
        | 76
        | 77
        | 80 => 2,
        22 => 4,
        2 | 3 | 13 | 17 | 29 | 37 | 78 | 82 | 88 | 90 | 93 | 95 | 101 | 103 | 104 | 106 | 113
        | 114 | 117 => 0,
        _ => 1,
    }
}
fn mana(k: usize) -> usize {
    match k {
        29 | 93 | 101 | 104 | 105 | 109 | 114 => 2,
        2 | 3 | 8 | 13 | 17 | 25 | 35 | 37 | 42 | 58 | 64 | 78 | 81..=117 => 1,
        _ => 0,
    }
}
fn targets(g: &Game, k: usize, j: usize) -> Vec<Target> {
    let pl = Target::Player(B);
    let id = |n| Target::Object(find(g, n));
    let allied = id("Storm Crow");
    let enemy = id("Rumbling Baloth");
    let yard = |p: PlayerId, i: usize| Target::Object(g.player(p).graveyard[i]);
    let land = id("Mana Confluence");
    match (k, j) {
        (1 | 10 | 42 | 99 | 102 | 108, _) | (43 | 65 | 76, 0) | (65, 1) => vec![allied],
        (68, 1) => vec![id("Fugitive Wizard")],
        (4, 0) | (12 | 14 | 21 | 34 | 45 | 54 | 62 | 116, _) | (46, 0) | (57, 1) => {
            if matches!((k, j), (46, 1) | (54, 1) | (62, 0)) {
                vec![]
            } else {
                vec![enemy]
            }
        }
        (4, 1) => vec![enemy, allied],
        (15, 0) | (19, 0) | (24 | 28 | 48 | 55 | 64 | 67 | 70, _) | (68, 0) | (32, 1) => vec![pl],
        (33, _) => vec![yard(B, 0), yard(B, 1), enemy],
        (16, _) => vec![yard(B, 0), yard(B, 1), id("Memnite")],
        (19, 1) | (25 | 74 | 86 | 87, _) => vec![yard(A, 0)],
        (32, 0) | (43 | 76, 1) => vec![allied],
        (38, _) => vec![id("Air Elemental")],
        (39 | 79, _) => vec![allied],
        (40, _) => vec![id("Bone Saw"), allied],
        (46, 1) => vec![pl],
        (52, _) => vec![yard(B, 0), allied],
        (60, 0) => vec![id("Memnite")],
        (60, 1) | (72, _) | (77, 0) => vec![id("Forest")],
        (63, _) | (66, 0) | (77, 1) => vec![id("Bad Moon")],
        (81 | 84 | 85 | 92 | 98, _) => vec![land],
        (91, _) => vec![id("Forest")],
        (94, _) => vec![id("Fugitive Wizard")],
        (97, _) => vec![yard(A, 1)],
        (111, _) => vec![id("Elite Vanguard")],
        _ => vec![],
    }
}
pub(super) fn select(
    g: &Game,
    r: &Value,
    j: usize,
    tap: bool,
    mut ui: Option<(&mut Vec<Value>, &[Value])>,
) -> Action {
    let k = key(r);
    let n = name(r);
    let id = find(g, n);
    let target = if k == usize::MAX {
        vec![]
    } else {
        targets(g, k, j)
    };
    let mut sel = Selection::default();
    for tick in 0..10 {
        let m = practice::menu(g, &sel, false).unwrap();
        let pos = m
            .choices
            .iter()
            .position(|c| {
                if tick == 0 {
                    c.key == format!("card:{}", id.0 + 1)
                } else if sel.permanent.is_some() {
                    if tap {
                        matches!(c.answer,Answer::Submit(Action::ActivateMana{index,..})if index==j)
                    } else {
                        c.key == format!("choice:{j}")
                    }
                } else if k == usize::MAX {
                    c.key != "cancel"
                } else if m.kind == "dialog" {
                    c.key == "choice:0"
                } else {
                    let next = target
                        .get(sel.new_targets.len())
                        .copied()
                        .or_else(|| g.player(A).hand.first().copied().map(Target::Object));
                    match next {
                        Some(Target::Object(o)) => c.key == format!("card:{}", o.0 + 1),
                        Some(Target::Player(p)) => c.key == format!("player:{}", p.0 + 1),
                        _ => false,
                    }
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "{k} {j} mana={tap} tick {tick} expect {target:?}, menu {:?}",
                    m.choices.iter().map(|c| &c.key).collect::<Vec<_>>()
                )
            });
        if let Some((frames, replies)) = &mut ui {
            let seq = frames.len() + 1;
            let key = r["key"].as_str().unwrap();
            let mut ids = practice::Printings::default();
            ids.set_fixture(id, key);
            // This fixture begins after entry resolution. Reconstruct the token
            // identities normally saved by the production TokenCreated handler.
            let keys = mtgb_sa::entry_keys(n);
            for &t in g.battlefield.iter().filter(|&&o| g.obj(o).token) {
                let spec = mtgb_sa::token_specs()
                    .find(|s| {
                        keys.contains(&s.key)
                            && s.script
                                .lines()
                                .next()
                                .and_then(|l| l.strip_prefix("Name:"))
                                == Some(g.obj(t).card.name.as_str())
                    })
                    .expect("activation token must match the source template");
                ids.tokens.insert(t, (ids.key(g, id), spec));
            }
            let mem = LibraryMemory::default();
            let mut view = views(g, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
            let opt = &m.choices[pos].key;
            let options = m
                .choices
                .iter()
                .map(|c| {
                    let mut v = json!({"id":c.key,"label":c.label});
                    if m.kind == "InputSelectTargets" {
                        if let Some(cid) = c
                            .key
                            .strip_prefix("card:")
                            .and_then(|z| z.parse::<u32>().ok())
                        {
                            let oid = ObjectId(cid - 1);
                            v["card"] = card(
                                g,
                                &ids,
                                &g.card_view_for(oid, A),
                                match g.obj(oid).zone {
                                    Zone::Graveyard => "Graveyard",
                                    Zone::Hand => "Hand",
                                    _ => "Battlefield",
                                },
                            );
                        }
                    }
                    v
                })
                .collect::<Vec<_>>();
            let op = if m.kind == "dialog" { "mode" } else { "target" };
            let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options,"requestId":seq});
            if tick > 0 {
                req["sourceCardId"] = json!(id.0 + 1);
                req["sourceCard"] = card(g, &ids, &g.card_view_for(id, A), "Battlefield");
            }
            if m.kind == "InputSelectTargets" {
                req["abilityKind"] = json!("ability");
                req["abilityText"] = json!(m.message);
                req["minCount"] = json!(1);
                req["maxCount"] = json!(1);
            }
            view["request"] = req;
            view["awaitingInput"] = json!(true);
            frames.push(json!({"seq":seq,"name":n,"result":{"view":view,"index":pos,"key":key,"option":opt,"operation":op}}));
            if let Some(v) = replies.get(seq - 1) {
                assert_eq!(v["name"], n);
                assert_eq!(v["seq"], seq);
                assert_eq!(v["key"], key);
                assert_eq!(v["error"], "");
                assert_eq!(v["calls"], 1);
                assert_eq!(v["index"], pos);
            }
        }
        match m.choices[pos].answer.clone() {
            Answer::Submit(a) => {
                assert!(
                    matches!(a,Action::Activate{source,index,..}if source==id && j==index && !tap)
                        || matches!(a,Action::ActivateMana{source,index,..}if source==id && tap && index==j),
                    "{k} {j} {tap} {a:?}"
                );
                return a;
            }
            Answer::PermanentMenu(s) => sel.permanent = s,
            Answer::AimLoyalty(id, index) => {
                sel = Selection {
                    aiming: Some((id, false)),
                    loyalty_index: Some(index),
                    ..Default::default()
                }
            }
            Answer::PickNewTarget(t) => sel.new_targets.push(t),
            _ => panic!("unhandled answer for {n}"),
        }
    }
    panic!("cycle")
}
pub(super) fn check(g: Game, r: &Value) {
    let k = key(r);
    if matches!(k, 0 | 95 | 103 | 114) {
        let mut fork = g.clone();
        let p = fork.player(A);
        let src = if k == 95 {
            *p.graveyard.last().unwrap()
        } else {
            p.hand[0]
        };
        let action = fork
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .expect("alternative activation");
        fork.submit(A, action).unwrap();
        settle(&mut fork);
        let p = fork.player(A);
        if k == 95 {
            assert!(!has(&fork, &p.graveyard, name(r)));
            assert!(fork.obj(find(&fork, name(r))).tapped);
        } else {
            assert!(has(&fork, &p.graveyard, name(r)));
            assert_eq!(p.hand.len(), 1);
            if k == 0 {
                assert!(has(&fork, &p.hand, "Swamp"));
            }
            if k == 103 {
                assert!(matches!(
                    fork.obj(p.hand[0]).card.name.as_str(),
                    "Swamp" | "Island" | "Forest" | "Memnite"
                ));
            }
        }
    }
    let h = start(g, r);
    for (tap, count) in [(false, branches(k)), (true, mana(k))] {
        for j in 0..count {
            let mut g = h.clone();
            if k == 105 && j == 1 && tap {
                let a = select(&g, r, 0, false, None);
                g.submit(A, a).unwrap();
                settle(&mut g);
                main(&mut g, B);
                main(&mut g, A);
            }
            let a = select(&g, r, j, tap, None);
            let b = g.clone();
            g.submit(A, a).unwrap();
            settle(&mut g);
            verify(&mut g, &b, r, j, tap);
        }
    }
}
pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, rp: &[Value]) {
    let k = key(r);
    let h = start(g, r);
    for (tap, count) in [(false, branches(k)), (true, mana(k))] {
        for j in 0..count {
            let mut g = h.clone();
            if k == 105 && j == 1 && tap {
                let a = select(&g, r, 0, false, None);
                g.submit(A, a).unwrap();
                settle(&mut g);
                main(&mut g, B);
                main(&mut g, A);
            }
            let a = select(&g, r, j, tap, Some((f, rp)));
            g.submit(A, a).unwrap();
            settle(&mut g);
        }
    }
}
fn verify(g: &mut Game, b: &Game, r: &Value, j: usize, tap: bool) {
    let k = key(r);
    let id = find(b, name(r));
    let a = g.player(A);
    let z = g.player(B);
    let ba = b.player(A);
    let bz = b.player(B);
    let crow = find(b, "Storm Crow");
    let big = find(b, "Rumbling Baloth");
    let wiz = find(b, "Fugitive Wizard");
    let cnt = |h: &Game, s: ObjectId| h.obj(s).counters.values().sum::<i32>();
    let delta = |s, p, t| {
        let (x, y) = pt(b, s);
        assert_eq!(pt(g, s), (x + p, y + t), "{k}-{j}")
    };
    let kw = |s, v| {
        assert!(
            g.card_view(s).keywords.contains(&v),
            "{k}-{j}: {:?}",
            g.card_view(s).keywords
        )
    };
    let gone = |s| assert!(!g.battlefield.contains(&s));
    let token = |n| {
        assert!(g.battlefield.iter().any(|&s| g.obj(s).token
            && g.obj(s).card.name.contains(n)
            && !b.battlefield.contains(&s)))
    };
    match k {
        5 | 41 | 45 | 61 => assert!(b.obj(id).attached_to.is_some()),
        12 => {
            assert_eq!(pt(b, crow), (2, 2));
            assert!(b.card_view(crow).keywords.contains(&Keyword::Vigilance));
        }
        23 => assert_eq!(pt(b, id), (3, 3)),
        27 => assert!(!b.card_view(id).keywords.contains(&Keyword::Lifelink)),
        28 => assert_eq!(pt(b, id), (5, 4)),
        39 => assert!(b.card_view(id).keywords.contains(&Keyword::FirstStrike)),
        63 => assert_eq!(pt(b, id), (3, 4)),
        75 => assert_eq!(pt(b, id), (2, 2)),
        _ => {}
    }
    if tap {
        let colors = a
            .pool
            .units()
            .iter()
            .filter(|m| m.source == Some(id))
            .map(|m| m.color)
            .collect::<Vec<_>>();
        let expected = match k {
            3 => 3,
            13 => 5,
            37 | 117 => 2,
            78 => pt(g, id).0 as usize,
            _ => 1,
        };
        assert_eq!(colors.len(), expected, "{k} {j}");
        match (k, j) {
            (3, _) => {
                assert_eq!(pt(g, id), (3, 3));
                assert!(colors.contains(&0) && colors.contains(&1) && colors.contains(&4));
            }
            (2, _) => {
                assert!(b.card_view(id).keywords.contains(&Keyword::Hexproof));
                assert!(!g.card_view(id).keywords.contains(&Keyword::Hexproof));
            }
            (8, _) => {
                assert_eq!(cnt(b, id), 4);
                delta(id, -1, -1);
            }
            (17, _) => assert_eq!(pt(g, id), (4, 4)),
            (35, _) => {
                assert_eq!(colors, [3]);
                assert_eq!(a.graveyard.len(), ba.graveyard.len() + 1);
            }
            (37, _) => assert_eq!(colors[0], colors[1]),
            (58, _) | (29, 0) => assert_eq!(colors, [5]),
            (78, _) => assert!(colors.iter().all(|&v| v == 4)),
            (82, _) | (104, 1) => assert_eq!(a.life, ba.life - 1),
            (88 | 101, _) => assert_eq!(cnt(g, id), 1),
            (93, 1) => assert_eq!(z.life, bz.life + 1),
            (105, 1) => assert_eq!(cnt(g, id), 0),
            (117, _) => assert_eq!(colors, [1, 1]),
            _ => {}
        }
        if !matches!(k, 8 | 35) {
            assert!(g.obj(id).tapped);
        }
        return;
    }
    match (k, j) {
        (0 | 6 | 11 | 20 | 26 | 56 | 59, _) => {
            assert_eq!(g.obj(id).regen_shields, b.obj(id).regen_shields + 1);
            if k != 20 {
                advance(
                    g,
                    |h| matches!(h.pending(),Decision::Priority{player}if player==B),
                );
                g.submit(
                    B,
                    Action::cast(g.player(B).hand[0], vec![Target::Object(id)]),
                )
                .unwrap();
                settle(g);
                assert!(g.battlefield.contains(&id) && g.obj(id).tapped);
                assert_eq!(g.obj(id).regen_shields, 0);
            }
        }
        (1, _) => {
            gone(id);
            assert!(b.card_view(crow).keywords.contains(&Keyword::Haste));
            delta(crow, 2, 2)
        }
        (4, 0) => {
            gone(id);
            gone(big);
            assert!(has(g, &z.graveyard, "Rumbling Baloth"))
        }
        (4, 1) => {
            gone(crow);
            delta(big, -1, -1)
        }
        (5, _) | (22, 3) | (96, _) => {
            gone(id);
            assert!(has(g, &a.hand, name(r)))
        }
        (7, _) => delta(id, 2, 0),
        (8, _) => {
            delta(id, 1, 1);
            assert_eq!(cnt(g, id), cnt(b, id) + 1)
        }
        (9, 0) => delta(id, 1, -1),
        (9, 1) | (22, 2) => {
            let (p, t) = pt(b, id);
            assert_eq!(pt(g, id), (t, p));
        }
        (10 | 21, _) => {
            let n = if k == 10 {
                "Storm Crow"
            } else {
                "Rumbling Baloth"
            };
            gone(find(b, n));
            assert!(has(g, &g.player(if k == 10 { A } else { B }).exile, n));
            main(g, B);
            assert_ne!(find(g, n), find(b, n));
        }
        (12, _) => {
            assert!(g.obj(big).tapped);
            token("Clue");
        }
        (14, _) => {
            gone(big);
            assert!(has(g, &z.hand, "Rumbling Baloth"));
        }
        (15, 0) | (70, 1) => assert_eq!(z.life, bz.life - 1),
        (15, 1) => assert!(has(g, &g.battlefield, "Whipcorder")),
        (16 | 33, _) => {
            assert!(z.graveyard.len() == 1 && z.hand.len() == bz.hand.len() + 2);
            gone(if k == 16 { find(b, "Memnite") } else { big });
        }
        (18, _) => {
            gone(id);
            assert_eq!(a.library.len() + 1, ba.library.len());
            assert_eq!(a.hand.len(), ba.hand.len() + 1)
        }
        (19, 0) | (55, _) => {
            assert_eq!(z.graveyard.len() + 1, bz.graveyard.len());
            assert_eq!(z.exile.len(), bz.exile.len() + 1);
        }
        (19, 1) | (25 | 74, _) => {
            assert!(has(g, &a.exile, "Memnite"));
            if k == 19 {
                assert_eq!(a.hand.len(), ba.hand.len() + 1)
            }
        }
        (22 | 31, 0) => kw(id, Keyword::Vigilance),
        (22, 1) => delta(id, 0, 1),
        (23, _) => {
            assert!(a.hand.is_empty());
            kw(id, Keyword::Lifelink)
        }
        (24, _) | (100, _) => {
            let d = if k == 24 { 2 } else { 1 };
            assert_eq!(a.hand.len(), ba.hand.len() + d);
            assert_eq!(z.hand.len(), bz.hand.len() + d)
        }
        (27 | 79, _) => {
            kw(id, Keyword::Indestructible);
            assert!(g.obj(id).tapped);
            if k == 27 {
                kw(id, Keyword::Lifelink);
                assert!(a.hand.is_empty());
            } else {
                gone(crow)
            }
        }
        (28, _) => assert_eq!(z.life, bz.life - 2),
        (30, _) => delta(id, 1, 0),
        (31, 1) => kw(id, Keyword::Deathtouch),
        (32 | 65, 0) | (43 | 76, 1) => {
            gone(crow);
            assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Storm Crow")
        }
        (32, 1) => {
            assert_eq!(a.life, ba.life - 1);
            assert_eq!(z.life, bz.life - 1)
        }
        (34, _) => {
            gone(id);
            assert_eq!(g.obj(big).damage, 2)
        }
        (35, _) | (54, 1) => kw(id, Keyword::Haste),
        (36, _) => {
            delta(id, 2, 2);
            kw(id, Keyword::Trample)
        }
        (38, _) => {
            gone(id);
            assert_eq!(g.obj(find(g, "Air Elemental")).damage, pt(b, id).0);
            let new = find(g, name(r));
            assert_eq!(pt(g, new), (pt(b, id).0 - 1, pt(b, id).1 - 1));
        }
        (39, _) => {
            gone(crow);
            delta(id, 2, 0)
        }
        (40, _) => assert_eq!(g.obj(find(g, "Bone Saw")).attached_to, Some(crow)),
        (41, _) => {
            gone(id);
            delta(b.obj(id).attached_to.unwrap(), 2, 2)
        }
        (42, _) => delta(crow, 2, 0),
        (43, 0) => delta(crow, 0, 1),
        (44 | 47 | 53 | 58 | 89, _) | (57, 0) => {
            assert_eq!(a.graveyard.len(), ba.graveyard.len() + 1);
            assert_eq!(a.library.len() + 1, ba.library.len());
            assert_eq!(a.hand.len(), ba.hand.len());
            if matches!(k, 44 | 47) {
                token("Treasure")
            }
            if k == 89 {
                assert_eq!(z.graveyard.len(), bz.graveyard.len() + 1);
                assert_eq!(z.hand.len(), bz.hand.len())
            }
        }
        (45, _) | (46, 0) => assert_eq!(g.obj(big).damage, 1),
        (46, 1) | (64, _) | (68 | 70, 0) => {
            let life = z.life;
            advance(
                g,
                |h| matches!(h.pending(),Decision::Priority{player}if player==B),
            );
            g.submit(
                B,
                Action::cast(g.player(B).hand[0], vec![Target::Player(B)]),
            )
            .unwrap();
            settle(g);
            assert_eq!(g.player(B).life, life - 2);
        }
        (48, _) => assert_eq!(g.poison(B), b.poison(B) + 1),
        (49..=51, _) => {
            let v = if j == 0 { 1 } else { -1 };
            delta(id, v, v)
        }
        (52, _) => {
            assert!(has(g, &z.hand, "Forest"));
            assert_eq!(z.graveyard.len() + 1, bz.graveyard.len());
            delta(crow, 1, 1)
        }
        (54, 0) | (57, 1) | (116, _) => assert!(g.cant_block(big) || !g.can_block(big, wiz)),
        (60 | 66 | 77, _) => {
            assert_eq!(a.graveyard.len(), ba.graveyard.len() + 1);
            delta(id, 1, 1)
        }
        (61, _) => {
            let host = b.obj(id).attached_to.unwrap();
            if j == 0 {
                delta(host, -1, -1)
            } else {
                assert!(g.cant_block(host) || !g.can_block(host, wiz))
            }
        }
        (62, 0) => kw(id, Keyword::Shroud),
        (62, 1) => {
            gone(id);
            assert_eq!(g.obj(big).damage, pt(b, id).0)
        }
        (63, _) => {
            gone(id);
            gone(find(b, "Bad Moon"))
        }
        (65, 1) => kw(crow, Keyword::FirstStrike),
        (67, _) => {
            assert_eq!(z.life, bz.life - 1);
            if j == 0 {
                assert!(a.hand.is_empty())
            } else {
                gone(id)
            }
        }
        (68, 1) => kw(wiz, Keyword::Flying),
        (69, _) => {
            gone(id);
            assert_eq!(a.hand.len(), ba.hand.len() + 1)
        }
        (71, _) => {
            delta(id, 1, 0);
            let p = pt(g, id);
            main(g, B);
            assert_eq!(pt(g, id), p)
        }
        (72, _) => {
            gone(find(b, "Forest"));
            delta(id, 1, 1);
            assert_eq!(a.hand.len(), ba.hand.len() + 1)
        }
        (73, _) => delta(id, a.hand.len() as i32, 0),
        (75, _) => {
            delta(id, 1, 1);
            delta(crow, 1, 1);
            delta(wiz, 1, 1)
        }
        (76, 0) | (108, _) => delta(crow, 1, 1),
        (80, _) => {
            assert_eq!(a.life, ba.life - 1);
            kw(
                id,
                Keyword::Landwalk(if j == 0 { "Forest" } else { "Swamp" }.into()),
            )
        }
        (81 | 84 | 85 | 92, _) => {
            gone(id);
            gone(find(b, "Mana Confluence"));
            assert!(has(g, &z.graveyard, "Mana Confluence"));
            if matches!(k, 85 | 92) {
                assert_eq!(z.library.len() + 1, bz.library.len());
            }
            if k == 92 {
                assert_eq!(a.library.len() + 1, ba.library.len());
            }
        }
        (83, _) => assert!(has(g, &a.hand, "Isamaru, Hound of Konda")),
        (86, _) => assert!(has(g, &a.hand, "Memnite")),
        (87, _) => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Memnite"),
        (91, _) => {
            let t = find(b, "Forest");
            assert!(b.obj(t).tapped && !g.obj(t).tapped)
        }
        (94, _) => delta(wiz, 1, 2),
        (97, _) => {
            gone(id);
            assert_eq!(a.hand.len(), ba.hand.len() + 1);
            assert!(has(g, &a.hand, "Forest"))
        }
        (98, _) => assert!(g.obj(find(b, "Mana Confluence")).tapped),
        (99, _) => kw(crow, Keyword::Haste),
        (102, _) => {
            delta(crow, 1, 1);
            kw(crow, Keyword::Trample)
        }
        (105, _) => assert_eq!(cnt(g, id), 1),
        (107 | 110 | 112 | 115, _) => {
            gone(id);
            assert_eq!(a.library.len() + 1, ba.library.len());
            assert!(g.battlefield.iter().any(|&o| !b.battlefield.contains(&o)
                && g.obj(o).controller == A
                && g.obj(o).tapped))
        }
        (109, _) => token("Powerstone"),
        (111, _) => delta(find(b, "Elite Vanguard"), 1, 1),
        _ => panic!("uncovered {k}-{j}"),
    }
}
