use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
const ROCK: &str = "Memnite";
fn idx(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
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
fn count(g: &Game, zone: &[ObjectId], n: &str) -> usize {
    zone.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, c: ObjectId) -> (i32, i32) {
    let v = g.card_view(c);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, c: ObjectId, k: Keyword) -> bool {
    g.card_view(c).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let src = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..120 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI did not finish")
}
pub(super) fn pick(_: &Game, _: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow));
    }
    None
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    if matches!(idx(r), 5149) {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
}
pub(super) fn activate(_: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    if idx(r) == 5197 {
        let mut db = practice::catalog_db(&[]);
        let state = json!({"name":"mill","players":[{"hand":["Thought Scour"],"battlefield":["Island"],"library":[name(r),"Forest","Plains","Swamp",name(r)]},{"library":["Forest"]}],"start":{"turn":5,"active":0,"phase":"main1"}});
        let mut g =
            mtg_engine::scenario::build(&mut db, &serde_json::from_value(state).unwrap()).unwrap();
        let c = g.player(A).hand[0];
        submit(&mut g, Action::cast(c, vec![Target::Player(A)]));
        advance(&mut g, quiet);
        assert_eq!(
            count(&g, &g.player(A).library, name(r)),
            2,
            "milled wurm should return"
        );
        assert_eq!(count(&g, &g.battlefield, "Wurm Token"), 0);
    }
}

const CROW: &str = "Storm Crow";
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickCards { options, max, .. } => Action::PickCards {
                cards: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(true),
            Decision::PickOptions {
                min: 1,
                max: 1,
                options,
                ..
            } => Action::PickOptions {
                picks: vec![if options.len() == 2
                    && g.objects.iter().any(|o| o.card.name == "Shambling Ghast")
                {
                    1
                } else {
                    0
                }],
            },
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a)
    }
    panic!("{:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
fn kill(g: &mut Game, id: ObjectId) {
    advance(g, |s| quiet(s) && s.pending().player() == Some(B));
    let m = g.player(B).hand[0];
    submit(g, Action::cast(m, vec![Target::Object(id)]));
    advance(g, quiet);
    assert!(!g.battlefield.contains(&id));
}
fn attack(g: &mut Game, id: ObjectId) {
    advance(g, |s| {
        s.active == A
            && matches!(s.pending(), Decision::DeclareAttackers { .. })
            && s.attack_candidates().contains(&id)
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    );
    advance(g, quiet)
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let i = idx(r);
    let n = name(r);
    let id = find(g, n);
    assert_eq!(g.obj(id).controller, A);
    let a = g.player(A);
    let b = g.player(B);
    let hand = |n| count(g, &a.hand, n);
    let grave = |n| count(g, &a.graveyard, n);
    let bear = || find(g, BEAR);
    let host = || g.obj(id).attached_to.unwrap();
    let mut h = g.clone();
    match i {
        5134 => assert_eq!(grave("Plains"), 4),
        5135 => {
            assert_eq!(hand("Plains"), 1);
            let land = a.hand[0];
            let (x, y) = stats(g, id);
            submit(
                &mut h,
                Action::PlayLand {
                    card: land,
                    back: false,
                },
            );
            advance(&mut h, quiet);
            assert_eq!(stats(&h, id), (x + 1, y));
            advance(&mut h, |s| s.active == B && quiet(s));
            assert_eq!(stats(&h, id), (x, y));
        }
        5137 => assert_eq!((a.life, b.life), (41, 39)),
        5138 => {
            assert_eq!(stats(g, find(g, ROCK)), (2, 2));
            assert_eq!(stats(g, id), (2, 2))
        }
        5140 | 5165 => assert_eq!((a.life, hand("Plains")), (39, 1)),
        5141 => {
            assert_eq!(hand(ROCK), 1);
            attack(&mut h, id);
            assert_eq!(count(&h, &h.player(A).hand, ROCK), 3)
        }
        5142 => {
            assert_eq!(host(), bear());
            assert_eq!(stats(g, bear()), (4, 3))
        }
        5143 | 5172 | 5187 => {
            let target = bear();
            assert_eq!(
                stats(g, target),
                if i == 5143 {
                    (5, 5)
                } else if i == 5172 {
                    (4, 2)
                } else {
                    (3, 2)
                }
            );
            if i == 5172 {
                assert!(kw(g, target, Keyword::Haste))
            }
            advance(&mut h, |s| s.active == B && quiet(s));
            assert_eq!(stats(&h, target), (2, 2));
            assert!(!kw(&h, target, Keyword::Haste));
        }
        5144 => assert_eq!(b.life, 37),
        5145 => assert_eq!((grave(BEAR), stats(g, id)), (4, (2, 5))),
        5146 => {
            assert_eq!(a.hand.len(), 3);
            advance(&mut h, |s| s.active == B && quiet(s));
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(h.player(A).graveyard.len(), 3)
        }
        5147 => {
            assert_eq!(host(), bear());
            assert_eq!(stats(g, bear()), (4, 2));
            assert!(kw(g, bear(), Keyword::Flying) && kw(g, bear(), Keyword::Indestructible))
        }
        5148 => assert_eq!((a.hand.len(), grave("Plains")), (0, 2)),
        5149 | 5195 => assert_eq!(hand("Plains"), 1),
        5150 | 5169 | 5183 | 5189 => assert_eq!(count(g, &b.exile, CROW), 1),
        5151 => assert_eq!(a.pool.total(), 3),
        5152 => assert_eq!(hand("Burst Lightning"), 1),
        5153 => assert_eq!(grave(BEAR), 1),
        5154 => assert_eq!(g.monarch(), Some(A)),
        5155 => assert_eq!(count(g, &b.graveyard, CROW), 1),
        5157 => {
            assert_eq!(grave(ROCK), 1);
            assert_eq!(stats(g, id).0, 1);
            attack(&mut h, id);
            assert_eq!(count(&h, &h.player(A).graveyard, "Sol Ring"), 1);
            find(&h, ROCK);
        }
        5158 | 5159 | 5193 => assert_eq!(hand(BEAR), 1),
        5160 => {
            assert_eq!((hand("Bone Saw"), grave("Bone Saw")), (1, 4));
            let saw = a.hand[0];
            submit(&mut h, Action::cast(saw, vec![]));
            advance(&mut h, quiet);
            advance(&mut h, |s| s.active == B && quiet(s));
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            let eq = find(&h, "Bone Saw");
            let action = h
                .legal_actions_of_card(A, eq)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, action);
            advance(&mut h, quiet);
            assert_eq!(h.obj(eq).attached_to, Some(id));
            attack(&mut h, id);
            find(&h, "Junk Token");
        }
        5161 => assert_eq!((grave(BEAR), b.life), (3, 37)),
        5162 => assert_eq!(hand("Forest"), 1),
        5163 => assert_eq!(
            (
                grave(BEAR),
                b.life,
                b.hand.len(),
                count(g, &b.graveyard, CROW)
            ),
            (1, 36, 1, 1)
        ),
        5166 => {
            assert_eq!(a.library.len(), 18);
            advance(&mut h, |s| s.active == B && quiet(s));
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(count(&h, &h.player(A).hand, "Briarhorn"), 1)
        }
        5167 | 5175 => assert!(a.hand.is_empty()),
        5170 => {
            assert_eq!(stats(g, host()), (3, 3));
            advance(&mut h, |s| s.active == B && quiet(s));
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(stats(&h, host()), (4, 4))
        }
        5173 => {
            assert_eq!(stats(g, host()), (3, 3));
            advance(&mut h, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(h.player(A).hand.len(), 1)
        }
        5174 => assert!(g.cant_block(find(g, CROW))),
        5176 => assert_eq!(hand("Glorious Anthem"), 1),
        5177 | 5184 => {
            assert!(g.obj(host()).tapped);
            advance(&mut h, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            assert!(h.obj(host()).tapped)
        }
        5178 => {
            assert_eq!(count(g, &b.graveyard, CROW), 1);
            find(g, "Blood Token");
        }
        5179 => assert_eq!(a.life, 42),
        5180 => {
            assert_eq!(a.life, 36);
            attack(&mut h, id);
            assert_eq!(h.player(A).life + h.player(B).life, 72)
        }
        5186 => assert_eq!((stats(g, host()), hand("Plains")), ((3, 3), 1)),
        5190 => assert_eq!(count(g, &b.hand, CROW), 1),
        5191 => {
            assert_eq!(count(g, &b.graveyard, CROW), 1);
            let act = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, act);
            advance(&mut h, quiet);
            assert!(h.is_creature(id));
            assert!(kw(&h, id, Keyword::Menace))
        }
        5196 => assert_eq!(grave("Forest"), 1),
        5198 => assert_eq!(a.library.len(), 17),
        5136 | 5139 | 5156 | 5164 | 5168 | 5171 | 5181 | 5182 | 5185 | 5188 | 5192 | 5194
        | 5197 => {
            kill(&mut h, id);
            let x = h.player(A);
            let y = h.player(B);
            match i {
                5136 => {
                    let t = find(&h, "Construct Token");
                    assert_eq!(stats(&h, t), (6, 12));
                    assert!(kw(&h, t, Keyword::Trample))
                }
                5139 => {
                    assert_eq!(count(&h, &x.exile, n), 1);
                    find(&h, "Jace, Memory Adept");
                }
                5156 => assert_eq!((x.life, y.life), (41, 39)),
                5164 => assert_eq!(
                    (count(&h, &x.exile, BEAR), count(&h, &y.exile, CROW)),
                    (1, 1)
                ),
                5168 => {
                    find(&h, BEAR);
                }
                5171 | 5188 => {
                    find(&h, "Treasure Token");
                }
                5181 => {
                    let t = find(&h, "Eldrazi Spawn Token");
                    assert_eq!(stats(&h, t), (0, 1))
                }
                5182 => assert_eq!((x.life, y.life, h.obj(bear()).damage), (39, 39, 1)),
                5185 => {
                    assert_eq!(count(&h, &h.battlefield, "Bird Token"), 0);
                    advance(&mut h, |s| s.step == Step::End && quiet(s));
                    let t = find(&h, "Bird Token");
                    assert_eq!(stats(&h, t), (4, 4));
                    assert!(kw(&h, t, Keyword::Flying))
                }
                5192 => {
                    find(&h, "Junk Token");
                }
                5194 => assert_eq!((count(&h, &x.exile, n), count(&h, &x.hand, BEAR)), (1, 1)),
                5197 => {
                    assert_eq!(count(&h, &h.battlefield, "Wurm Token"), 3);
                    assert_eq!(count(&h, &x.library, n), 1)
                }
                _ => unreachable!(),
            }
        }
        _ => panic!("no assertion {i}"),
    }
}
