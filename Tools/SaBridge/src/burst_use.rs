//! Cast the physical card via the bot, then select its ability through the
//! same menus as a player. Fixtures supply only initial zones and resources.
use crate::practice::{self, Answer, Selection};
use mtg_engine::{card::Keyword, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn find(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .expect(name)
}
fn has(g: &Game, ids: &[ObjectId], name: &str) -> bool {
    ids.iter().any(|&i| g.obj(i).card.name == name)
}
fn advance(g: &mut Game, until: impl Fn(&Game) -> bool) {
    for _ in 0..160 {
        if until(g) {
            return;
        }
        let seat = g.pending().player().unwrap();
        let action = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            Decision::PickCards {
                source: Some(id),
                options,
                max,
                ..
            } if matches!(
                g.obj(id).card.name.as_str(),
                "Jester's Cap" | "Scaled Herbalist" | "Mind Slash"
            ) =>
            {
                Action::PickCards {
                    cards: options.into_iter().take(max).collect(),
                }
            }
            _ => practice::bot(g, seat),
        };
        g.submit(seat, action).unwrap();
    }
    panic!("no progress {:?}", g.pending())
}
fn settle(g: &mut Game) {
    advance(g, |h| {
        matches!(h.pending(), Decision::Priority { .. }) && h.stack.is_empty()
    });
}
fn main_phase(g: &mut Game, p: PlayerId) {
    advance(g, |h| {
        h.active == p
            && h.step == Step::Main1
            && h.pending().player() == Some(p)
            && h.stack.is_empty()
    });
}
fn attack(g: &mut Game, who: PlayerId, id: ObjectId) {
    advance(g, |h| {
        h.active == who && matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        who,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(if who == A { B } else { A }))],
        },
    )
    .unwrap();
    if who == B {
        g.submit(B, Action::Pass).unwrap();
    }
    assert_eq!(g.pending().player(), Some(A));
}
fn menu_action(g: &Game, id: ObjectId, seq: u64, target: Option<Target>) -> Action {
    let mut s = Selection::default();
    let mut paid = false;
    let key = format!("card:{}", id.0 + 1);
    for tick in 0..12 {
        let menu = practice::menu(g, &s, false).unwrap();
        let want = if tick == 0 {
            key.clone()
        } else if s.payment.is_some() {
            if !s.cards.is_empty() {
                "ok".into()
            } else {
                let cid = match seq {
                    2150 => find(g, "Storm Crow"),
                    2210 => find(g, "Goblin Piker"),
                    _ => g.player(A).hand[0],
                };
                format!("card:{}", cid.0 + 1)
            }
        } else if s.hand_menu.is_some() {
            "choice:1".into()
        } else if !s.new_targets.is_empty() {
            "ok".into()
        } else if s.aiming.is_some() {
            match target.unwrap() {
                Target::Object(x) => format!("card:{}", x.0 + 1),
                Target::Player(p) => format!("player:{}", p.0 + 1),
            }
        } else {
            "choice:0".into()
        };
        let choice = menu
            .choices
            .iter()
            .find(|c| c.key == want)
            .unwrap_or_else(|| {
                panic!(
                    "wanted {want}, menu {:?}",
                    menu.choices.iter().map(|c| &c.key).collect::<Vec<_>>()
                )
            });
        match choice.answer.clone() {
            Answer::Submit(a) => {
                assert!(
                    matches!(a,Action::Activate{source,..}|Action::ActivateMana{source,..} if source==id),
                    "{a:?}"
                );
                if let Action::Activate { choices, .. } = &a {
                    if let Some(t) = target {
                        assert!(
                            choices.targets.iter().flatten().any(|&v| v == t),
                            "bad target {a:?}"
                        );
                    }
                    if matches!(seq, 2150 | 2210 | 2215 | 2232 | 2235 | 2315) {
                        assert!(paid && s.cards.len() == 1, "payment not selected");
                    }
                }
                return a;
            }
            Answer::PermanentMenu(o) => s.permanent = o,
            Answer::HandMenu(o) => s.hand_menu = o,
            Answer::Aim(id, alt) => {
                s = Selection {
                    aiming: Some((id, alt)),
                    ..Default::default()
                }
            }
            Answer::PickNewTarget(t) => s.new_targets.push(t),
            Answer::Pay(a) => {
                s = Selection {
                    payment: Some(a),
                    ..Default::default()
                };
                paid = true;
            }
            Answer::Toggle(id) => s.cards.push(id),
            _ => panic!("unsupported menu {want}"),
        }
    }
    panic!("menu stalled")
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn target_boundaries(g: &Game, id: ObjectId, seq: u64, crow: ObjectId) {
    let mut selection = Selection {
        aiming: Some((id, false)),
        ..Default::default()
    };
    let initial = practice::menu(g, &selection, false).unwrap();
    let confirm = initial.choices.iter().find(|c| c.key == "ok");
    assert_eq!(confirm.is_some(), seq != 2189);
    if let Some(c) = confirm {
        let Answer::Submit(action) = &c.answer else {
            panic!("missing empty confirmation")
        };
        let mut branch = g.clone();
        branch.submit(A, action.clone()).unwrap();
        settle(&mut branch);
        if seq == 2118 {
            assert!(!branch.card_view(crow).keywords.contains(&Keyword::Persist));
        } else {
            assert_eq!(branch.player(A).hand.len(), g.player(A).hand.len() + 1);
            assert_eq!(
                branch.player(A).graveyard.len(),
                g.player(A).graveyard.len() + 1
            );
        }
    }
    let picks = match seq {
        2118 => vec![Target::Object(crow), Target::Object(find(g, "Craw Wurm"))],
        2189 => vec![Target::Player(B), Target::Player(A), Target::Object(crow)],
        _ => vec![Target::Object(g.player(A).graveyard[0])],
    };
    for &t in &picks {
        let m = practice::menu(g, &selection, false).unwrap();
        assert!(m
            .choices
            .iter()
            .any(|c| matches!(c.answer,Answer::PickNewTarget(a) if a==t)));
        selection.new_targets.push(t);
    }
    let m = practice::menu(g, &selection, false).unwrap();
    if seq != 2118 {
        assert_eq!(
            m.choices
                .iter()
                .filter(|c| matches!(c.answer, Answer::PickNewTarget(_)))
                .count(),
            picks.len()
        );
    }
    let Answer::Submit(action) = &m.choices.iter().find(|c| c.key == "ok").unwrap().answer else {
        panic!("missing submit")
    };
    let mut branch = g.clone();
    branch.submit(A, action.clone()).unwrap();
    settle(&mut branch);
    if seq == 2118 {
        for t in picks {
            let Target::Object(obj) = t else {
                unreachable!()
            };
            assert!(branch.card_view(obj).keywords.contains(&Keyword::Persist));
        }
    } else if seq == 2189 {
        assert_eq!(
            (
                branch.player(A).life,
                branch.player(B).life,
                branch.obj(crow).damage
            ),
            (29, 29, 1)
        );
    }
}
pub(super) fn check(mut g: Game, row: &Value) {
    let seq = row["seq"].as_u64().unwrap();
    let n = row["name"].as_str().unwrap();
    let card = g.player(A).hand[0];
    assert_eq!(g.obj(card).card.name, n);
    let crow = find(&g, "Storm Crow");
    let big = find(&g, "Rumbling Baloth");
    let mut play = practice::bot(&g, A);
    if seq == 2266 {
        for _ in 0..2 {
            if !matches!(play,Action::Activate{source,..} if g.obj(source).card.name=="Bone Saw") {
                break;
            }
            g.submit(A, play).unwrap();
            settle(&mut g);
            play = practice::bot(&g, A);
        }
    }
    assert!(
        matches!(play,Action::Cast{card:id,..}|Action::PlayLand{card:id,..} if id==card),
        "bot {play:?}"
    );
    if seq == 2245 {
        let mut normal = g.clone();
        normal.submit(A, play).unwrap();
        settle(&mut normal);
        assert!(has(&normal, &normal.battlefield, n));
    } else {
        g.submit(A, play).unwrap();
        settle(&mut g);
    }
    let mut id = if seq == 2245 { card } else { find(&g, n) };
    if seq == 2245 {
        attack(&mut g, A, crow);
    } else if matches!(seq, 2247 | 2253 | 2254 | 2430) {
        main_phase(&mut g, B);
        main_phase(&mut g, A);
        main_phase(&mut g, B);
        attack(&mut g, B, big);
    } else {
        main_phase(&mut g, B);
        main_phase(&mut g, A);
        if matches!(seq, 2239 | 2327) {
            g.submit(A, Action::Pass).unwrap();
            g.submit(
                B,
                Action::cast(g.player(B).hand[0], vec![Target::Object(id)]),
            )
            .unwrap();
            settle(&mut g);
            id = *g
                .player(A)
                .graveyard
                .iter()
                .find(|&&i| g.obj(i).card.name == n)
                .unwrap();
        }
        if matches!(seq, 2051 | 2321) {
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            settle(&mut g);
        }
    }
    let target = match seq {
        2110 | 2126 | 2148 | 2150 | 2160 | 2189 | 2197 | 2272 => Some(Target::Player(B)),
        2112 | 2113 | 2118 | 2137 | 2168 | 2177 | 2201 | 2245 => Some(Target::Object(crow)),
        2199 => Some(Target::Object(g.player(A).graveyard[1])),
        2374 => Some(Target::Object(g.player(B).graveyard[0])),
        2436 => Some(Target::Object(g.player(A).graveyard[0])),
        2251 => Some(Target::Object(find(&g, "Craw Wurm"))),
        2408 | 2454 => Some(Target::Object(find(&g, "Air Elemental"))),
        2455 => Some(Target::Object(find(&g, "Wall of Wood"))),
        2243 | 2247 | 2249 | 2253 | 2254 | 2373 | 2379 | 2397 | 2403 | 2430 | 2440 => {
            Some(Target::Object(big))
        }
        _ => None,
    };
    if matches!(seq, 2118 | 2189 | 2436) {
        target_boundaries(&g, id, seq, crow);
    }
    let action = menu_action(&g, id, seq, target);
    let before = g.clone();
    g.submit(A, action.clone()).unwrap();
    settle(&mut g);
    let kw = |x, k| g.card_view(x).keywords.contains(&k);
    let damage = |amt| assert_eq!(g.player(B).life, 30 - amt);
    let delta = |x, p, t| {
        let (a, b) = pt(&before, x);
        assert_eq!(pt(&g, x), (a + p, b + t));
    };
    match seq {
        2008 | 2025 | 2028 | 2034 | 2035 | 2043 | 2046 | 2054 | 2075 | 2086 | 2230 | 2280
        | 2288 => {
            let pool = g.player(A).pool.units();
            let count = match seq {
                2008 => 3,
                2046 => 4,
                2025 | 2034 | 2086 => 2,
                2028 | 2035 | 2075 => 3,
                _ => 1,
            };
            assert_eq!(pool.len(), count);
            assert!(pool.iter().all(|m| m.source == Some(id)));
            let color = match seq {
                2008 | 2046 => 2,
                2028 | 2054 => 4,
                2034 => 1,
                2086 => 0,
                2280 => 5,
                _ => pool[0].color,
            };
            assert!(pool.iter().all(|m| m.color == color));
            if seq == 2280 {
                assert_eq!(g.player(A).life, 31);
            }
            if seq == 2288 {
                assert!(has(&g, &g.player(A).graveyard, n));
                assert_eq!(g.player(A).hand.len(), 2);
            }
        }
        2031 => {
            damage(2);
            assert_eq!(g.player(A).life, 28);
        }
        2042 => delta(id, 2, 0),
        2051 => assert_eq!(g.player(A).hand.len(), 1),
        2070 => delta(id, 0, 1),
        2079 => {
            for x in [id, crow] {
                delta(x, 2, 0);
                assert!(kw(x, Keyword::Menace));
            }
        }
        2084 => {
            assert!(g.player(A).hand.is_empty());
            assert_eq!(g.battlefield.len(), before.battlefield.len() + 1);
        }
        2088 => delta(id, 5, 5),
        2092 => delta(id, 5, 0),
        2110 => {
            assert_eq!(g.player(B).library.len(), 16);
            assert_eq!(g.player(B).exile.len(), 3);
        }
        2112 => delta(crow, 3, 3),
        2113 => delta(crow, 2, 2),
        2118 => assert!(kw(crow, Keyword::Persist)),
        2126 | 2160 | 2197 => damage(1),
        2137 => delta(crow, 5, 5),
        2148 => damage(2),
        2150 => {
            assert!(!g.battlefield.contains(&crow));
            assert_eq!(g.player(B).hand.len() + 1, before.player(B).hand.len());
        }
        2168 => delta(crow, 1, 1),
        2177 => delta(crow, 2, 2),
        2189 => damage(3),
        2199 => {
            let bear = find(&g, "Runeclaw Bear");
            assert_eq!(g.obj(bear).controller, A);
            assert_eq!(g.obj(bear).counters.values().sum::<i32>(), 1);
        }
        2201 => {
            assert_eq!(g.player(A).library.len(), 20);
            assert!(!g.battlefield.contains(&crow));
        }
        2210 => {
            delta(id, 2, 2);
            assert!(kw(id, Keyword::Trample));
        }
        2215 => delta(id, -2, 0),
        2219 => assert!(kw(id, Keyword::FirstStrike)),
        2221 => delta(id, 1, 1),
        2232 => delta(id, 4, 4),
        2235 => assert!(kw(id, Keyword::Flying)),
        2239 => assert!(has(&g, &g.player(A).hand, n)),
        2243 | 2249 => assert!(has(&g, &g.player(B).graveyard, "Rumbling Baloth")),
        2245 => {
            delta(crow, 1, 2);
            assert!(kw(crow, Keyword::Deathtouch));
        }
        2247 => assert!(has(&g, &g.player(B).exile, "Rumbling Baloth")),
        2251 => assert!(kw(find(&g, "Craw Wurm"), Keyword::Indestructible)),
        2253 => assert_eq!(g.obj(big).damage, 2),
        2254 | 2430 => assert_eq!(g.obj(big).damage, 3),
        2266 => delta(id, 2, 0),
        2272 => {
            let gob = find(&g, "Goblin Piker");
            assert_eq!(g.obj(gob).controller, A);
            assert_eq!(g.obj(gob).owner, B);
        }
        2315 => assert!(kw(id, Keyword::Indestructible) && g.obj(id).tapped),
        2321 => {
            assert_eq!(g.player(A).library.len(), 18);
            assert_eq!(g.player(A).graveyard.len(), 4);
        }
        2326 => delta(id, 3, 3),
        2327 => assert!(g.obj(find(&g, n)).tapped),
        2373 => {
            assert!(has(&g, &g.player(A).exile, n));
            assert!(has(&g, &g.player(B).exile, "Rumbling Baloth"));
        }
        2374 => {
            assert!(has(&g, &g.player(B).exile, "Goblin Piker"));
            assert!(g
                .battlefield
                .iter()
                .any(|&x| g.obj(x).token && pt(&g, x) == (1, 1)));
        }
        2379 => {
            assert_eq!(g.obj(big).damage, 2);
            assert_eq!(g.player(A).life, 28);
        }
        2397 => {
            delta(id, -1, -1);
            delta(big, -1, -1);
        }
        2403 => assert!(g.obj(big).tapped && g.obj(big).damage == 1),
        2408 | 2454 => {
            let x = find(&g, "Air Elemental");
            assert_eq!(g.obj(x).damage, 2);
            assert!(!kw(x, Keyword::Flying));
        }
        2436 => {
            assert_eq!(g.player(A).library.len(), 19);
            assert_eq!(g.player(A).hand.len(), 2);
            assert!(has(&g, &g.player(A).library, "Fugitive Wizard"));
        }
        2440 => assert!(g.obj(big).tapped && has(&g, &g.player(A).hand, n)),
        2455 => {
            damage(2);
            assert!(has(&g, &g.player(B).graveyard, "Wall of Wood"));
        }
        _ => panic!("unhandled fixture {seq}"),
    }
    if matches!(seq, 2088 | 2232 | 2326) {
        assert!(!g
            .legal_actions_of_card(A, id)
            .iter()
            .any(|a| matches!(a, Action::Activate { .. })));
    }
    if matches!(seq, 2326 | 2327) {
        main_phase(&mut g, B);
        let lib = g.player(B).library.len();
        advance(&mut g, |h| h.player(B).library.len() < lib || h.active == A);
        assert_eq!(g.active, B);
    }
    if seq == 2430 {
        main_phase(&mut g, A);
        assert!(g.obj(id).tapped);
    }
}
