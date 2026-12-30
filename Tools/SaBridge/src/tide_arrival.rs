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
fn declare(g: &mut Game, id: ObjectId) {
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
}
fn attack(g: &mut Game, id: ObjectId) {
    declare(g, id);
    advance(g, quiet)
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    if matches!(idx(r), 6108 | 6130 | 6170) {
        let id = find(
            g,
            match idx(r) {
                6108 => "Llanowar Elves",
                6170 => ROCK,
                _ => BEAR,
            },
        );
        let obj = std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]);
        if idx(r) == 6170 {
            obj.counters.insert(CounterKind::Named("OIL".into()), 1);
        } else {
            obj.tapped = true;
        }
    }
}
fn choose_mode(g: &mut Game, i: usize) {
    advance(g, |s| matches!(s.pending(), Decision::PickOptions { .. }));
    submit(g, Action::PickOptions { picks: vec![i] });
    advance(g, quiet);
}
pub(super) fn activate(mut g: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    if idx(r) == 6140 {
        let card = g.player(A).hand[0];
        submit(&mut g, Action::cast(card, vec![]));
        choose_mode(&mut g, 1);
        let creature = find(&g, name(r));
        assert!(kw(&g, creature, Keyword::Haste));
        advance(&mut g, |g| g.active == B && quiet(g));
        assert!(!kw(&g, creature, Keyword::Haste));
    }
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let n = name(r);
    let i = idx(r);
    let a = g.player(A);
    let b = g.player(B);
    let id = || find(g, n);
    let bear = || find(g, BEAR);
    let elf = "Llanowar Elves";
    let mut h = g.clone();
    let hand = |n| count(g, &a.hand, n);
    let grave = |n| count(g, &b.graveyard, n);
    let plus = |x| {
        g.obj(x)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let pump = |x| assert_eq!(stats(g, bear()), (2 + x, 2 + x));
    if matches!(i, 6115 | 6118) {
        let crew = h
            .legal_actions_of_card(A, id())
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .expect("crew");
        submit(&mut h, crew);
        advance(&mut h, quiet);
        assert!(h.card_view(id()).power.is_some());
        assert!(h.obj(find(&h, if i == 6115 { CROW } else { BEAR })).tapped);
    }
    if i == 6113 {
        kill(&mut h, id());
        let d = *h
            .battlefield
            .iter()
            .find(|&&o| h.obj(o).controller == B && h.obj(o).token)
            .unwrap();
        assert_eq!(stats(&h, d), (3, 3));
        assert!(kw(&h, d, Trample));
    }
    if i == 6131 {
        declare(&mut h, id());
        for (mode, token) in [(1, "Food"), (2, "Treasure")] {
            let mut t = h.clone();
            choose_mode(&mut t, mode);
            assert_eq!(
                t.battlefield
                    .iter()
                    .filter(|&&o| t.obj(o).token
                        && t.obj(o).controller == A
                        && t.characteristics(o).types.has_subtype(token))
                    .count(),
                1,
                "{token}"
            );
        }
    }
    if i == 6156 {
        declare(&mut h, id());
        advance(&mut h, |s| {
            matches!(s.pending(), Decision::PickTargets { .. })
        });
        submit(
            &mut h,
            Action::PickTargets {
                targets: vec![Target::Object(bear())],
            },
        );
        advance(&mut h, quiet);
        assert_eq!(stats(&h, bear()), (3, 3));
        assert!(kw(&h, bear(), Trample));
    }
    match i {
        6108 => {
            let c = find(g, elf);
            assert!(!g.obj(c).tapped && g.obj(c).controller == A);
            kill(&mut h, c);
            assert_eq!(h.obj(find(&h, elf)).controller, B)
        }
        6109 => assert_eq!(plus(id()), 1),
        6110 => assert_eq!(hand(n), 1),
        6111 | 6113 | 6114 | 6138 | 6141 | 6164 => {
            let lost = if i == 6164 { "Rumbling Baloth" } else { elf };
            assert_eq!(count(g, &b.exile, lost), 1);
            if i == 6111 {
                kill(&mut h, id());
                find(&h, elf);
            }
        }
        6112 | 6129 | 6133 | 6140 | 6145 | 6146 => {
            assert_eq!(
                grave(match i {
                    6129 | 6140 | 6146 => ROCK,
                    6133 => CROW,
                    _ => elf,
                }),
                1
            );
            if i == 6145 {
                assert_eq!(a.life, 43)
            }
        }
        6115 | 6119 => assert_eq!(
            (hand(BEAR), count(g, &a.graveyard, BEAR), a.library.len()),
            (1, 1, 18)
        ),
        6116 => {
            assert!(a.life > 40);
            assert_eq!(plus(id()), 2)
        }
        6117 | 6124 | 6130 | 6135 | 6137 => {
            let c = bear();
            assert_eq!(g.obj(id()).attached_to, Some(c));
            match i {
                6117 => assert!(kw(g, c, Flying)),
                6124 => assert_eq!(stats(g, c), (4, 2)),
                6130 => assert!(!g.obj(c).tapped && kw(g, c, Reach) && stats(g, c) == (3, 4)),
                6135 => assert!(kw(g, c, Haste) && kw(g, c, FirstStrike)),
                _ => assert!(kw(g, c, Flying) && stats(g, c) == (3, 2)),
            }
        }
        6118 | 6159 => assert_eq!(plus(bear()), 2),
        6120 => {
            assert_eq!(g.monarch(), Some(A));
            assert!(!g.can_attack(id(), Target::Player(B)))
        }
        6121 => assert_eq!(count(g, &a.graveyard, BEAR), 1),
        6122 => {
            assert_eq!((a.graveyard.len(), b.graveyard.len()), (2, 2));
            assert_eq!(stats(g, find(g, "Rumbling Baloth")), (2, 4))
        }
        6123 => assert_eq!((a.library.len(), a.graveyard.len()), (19, 1)),
        6125 => {
            assert_eq!(hand(ROCK), 1);
            submit(&mut h, Action::cast(a.hand[0], vec![]));
            advance(&mut h, quiet);
            assert_eq!(h.obj(id()).counters.get(&CounterKind::P1P1), Some(&1))
        }
        6126 => assert!(a.graveyard.len() == 7 && hand("Plains") == 1 && kw(g, id(), Vigilance)),
        6127 => {
            assert_eq!(plus(id()), 3);
            assert_eq!(a.graveyard.len(), 1);
            assert!(g.obj(find(g, "Plains")).tapped)
        }
        6128 => assert_eq!(a.life, 43),
        6131 | 6143 => assert_eq!(plus(bear()), 1),
        6132 => assert!(hand("Plains") == 1 && kw(g, bear(), Intimidate)),
        6134 => assert_eq!((a.life, hand("Plains")), (42, 1)),
        6136 => assert_eq!(hand(BEAR), 1),
        6139 | 6142 | 6157 => {
            pump(2);
            if i != 6139 {
                assert!(kw(g, bear(), Trample))
            }
        }
        6144 => pump(1),
        6147 => assert_eq!(g.obj(find(g, ROCK)).controller, A),
        6148 | 6153 => {
            let wanted = if i == 6148 {
                "Merfolk of the Pearl Trident"
            } else {
                "Colossal Dreadmaw"
            };
            assert_eq!(g.obj(*a.library.last().unwrap()).card.name, wanted)
        }
        6149 | 6150 => {
            assert_eq!(
                if i == 6149 {
                    hand(BEAR)
                } else {
                    hand("Forest")
                },
                1
            );
            if i == 6149 {
                advance(&mut h, |s| quiet(s) && s.active == B);
                assert_eq!(h.player(A).hand.len(), 2)
            }
        }
        6151 => {
            assert_eq!(plus(bear()), 1);
            assert_eq!(count(g, &a.graveyard, BEAR), 1)
        }
        6152 => assert_eq!(count(g, &b.hand, elf), 1),
        6154 => assert_eq!(
            (hand("Plains"), a.graveyard.len(), a.library.len()),
            (1, 2, 17)
        ),
        6155 => assert_eq!((a.life, b.life), (42, 38)),
        6156 => assert!(g
            .obj(bear())
            .counters
            .contains_key(&CounterKind::Named("SHIELD".into()))),
        6158 => {
            assert_eq!(
                a.counters.get(&CounterKind::Named("ENERGY".into())),
                Some(&2)
            );
            attack(&mut h, id());
            assert_eq!(stats(&h, id()).0, stats(g, id()).0 + 2)
        }
        6160 => assert_eq!(
            (hand("Plains"), plus(id()), count(g, &a.graveyard, BEAR)),
            (1, 1, 1)
        ),
        6161 => {
            assert_eq!(g.obj(id()).controller, B);
            advance(&mut h, |s| s.active == B && s.step == Step::Main1);
            assert_eq!(h.player(B).life, 38)
        }
        6162 => {
            let d = count(g, &a.graveyard, "Rumbling Baloth");
            assert!((1..=2).contains(&d));
            assert_eq!(hand(ROCK), d);
            let card = *a
                .hand
                .iter()
                .find(|&&o| g.obj(o).card.name == ROCK)
                .unwrap();
            submit(&mut h, Action::cast(card, vec![]));
            advance(&mut h, quiet);
            assert_eq!(h.obj(id()).counters.get(&CounterKind::P1P1), Some(&1))
        }
        6163 => assert_eq!(a.life, 38),
        6165 => assert_eq!(count(g, &a.exile, BEAR), 1),
        6166 => assert_eq!(hand("Shock"), 1),
        6167 => assert_eq!((plus(id()), count(g, &a.exile, BEAR)), (1, 1)),
        6168 => assert_eq!(count(g, &a.graveyard, BEAR), 1),
        6169 => assert!(g.obj(find(g, elf)).tapped),
        6170 => assert_eq!(a.life, 39),
        6171 => assert!(g.obj(bear()).tapped && plus(bear()) == 1),
        _ => unreachable!(),
    }
}
