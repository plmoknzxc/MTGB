use super::*;
use mtg_engine::card::{CounterKind, Keyword};

const BEAR: &str = "Runeclaw Bear";
fn idx(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize - 11000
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

    // Keep the condition helper out of AI's other cast choices.
    if matches!(idx(r), 160 | 161 | 164 | 177 | 189 | 196) {
        let other = g.player(A).hand[1];
        remove(&mut g, other);
    }
    let mut ai = practice::bot(&g, A);
    for _ in 0..4 {
        if matches!(ai, Action::Cast{card,..}|Action::PlayLand{card,..} if card==src) {
            break;
        }
        assert!(
            matches!(ai, Action::Cast { .. } | Action::PlayLand { .. }),
            "AI {} {ai:?}",
            name(r)
        );
        submit(&mut g, ai);
        advance(&mut g, quiet);
        ai = practice::bot(&g, A);
    }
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
pub(super) fn pick(_g: &Game, _r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow));
    }
    None
}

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

use mtg_engine::{DevOp, Zone};
fn play(g: &mut Game, targets: Vec<Target>) {
    let card = g.player(A).hand[0];
    submit(g, Action::cast(card, targets));
    advance(g, quiet);
}
fn remove(g: &mut Game, card: ObjectId) {
    g.dev(DevOp::Move {
        card,
        zone: Zone::Exile,
        bottom: false,
    })
    .unwrap();
    g.refresh()
}
fn available(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. }))
}
pub(super) fn prepare(g: &mut Game, r: &Value) {
    let src = g.player(A).hand[0];
    let i = idx(r);
    if matches!(i, 167 | 179) {
        let zero = g.player(A).hand[1];
        assert!(!available(g, src));
        if i == 179 {
            assert_eq!(g.hand_display_cost(A, src).mana_value(), 5)
        }
        submit(g, Action::cast(zero, vec![]));
        advance(g, quiet);
        assert!(available(g, src));
        if i == 179 {
            assert_eq!(g.hand_display_cost(A, src).mana_value(), 2)
        }
    }
    if i == 193 {
        assert!(!available(g, src));
        let base = g.starting_life(A);
        assert_eq!(g.hand_display_cost(A, src).mana_value(), 15);
        for (damage, cost) in [(9, 6), (10, 5), (14, 2), (10, 5)] {
            g.dev(DevOp::Life {
                player: A,
                life: base - damage,
            })
            .unwrap();
            g.refresh();
            assert_eq!(g.hand_display_cost(A, src).mana_value(), cost);
            assert_eq!(available(g, src), damage >= 10);
        }
    }
}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
fn plus(g: &mut Game, card: ObjectId) {
    g.dev(DevOp::Counters {
        card,
        kind: CounterKind::P1P1,
        delta: 1,
    })
    .unwrap();
    g.refresh();
}
fn materialize(g: &mut Game, who: PlayerId) {
    let card = g.player(A).hand[0];
    let def = g.obj(card).card.clone();
    g.dev(DevOp::Put {
        owner: who,
        def,
        zone: Zone::Battlefield,
        count: 1,
        ready: true,
        bottom: false,
    })
    .unwrap();
    g.refresh();
}
fn attacks(g: &mut Game, id: ObjectId, who: PlayerId) {
    let other = if who == A { B } else { A };
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(other))],
        },
    )
}
fn next_attack(g: &mut Game, who: PlayerId, id: ObjectId) {
    advance(g, |s| {
        s.active == who
            && matches!(s.pending(), Decision::DeclareAttackers { .. })
            && s.attack_candidates().contains(&id)
    });
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let mut h = g.clone();
    let x = find(g, name(r));
    let i = idx(r);
    let b = || find(g, BEAR);
    let foe = || find(g, "Grizzly Bears");
    let sub = |g: &Game, c, t: &str| g.characteristics(c).types.has_subtype(t);
    let has_target = |s: &Game, spell: ObjectId, id| {
        s.legal_actions_of_card(A,spell).iter().any(|a|matches!(a,Action::Cast{choices,..} if choices.targets==vec![vec![Target::Object(id)]]))
    };
    match i {
        153 | 154 => {
            let m = g.player(A).hand[0];
            assert!(!available(g, m));
            assert!(h.clone().submit(A, Action::cast(m, vec![])).is_err());
            remove(&mut h, x);
            assert!(available(&h, m));
            play(&mut h, vec![]);
            find(&h, "Memnite");
        }
        155 | 157 | 158 | 165 | 185 => {
            let normal = foe();
            match i {
                155 => {
                    assert!(!g.can_block(normal, x));
                    assert!(g.can_block(find(g, "Blade Sliver"), x));
                    assert!(!g.can_block(normal, find(g, "Battering Sliver")));
                    remove(&mut h, x);
                    assert!(h.can_block(normal, find(g, "Battering Sliver")));
                }
                157 => {
                    assert!(!g.can_block(normal, x));
                    assert!(g.can_block(find(g, "Amphin Cutthroat"), x))
                }
                158 => {
                    assert!(g.can_block(normal, x));
                    for n in ["Wall of Wood", "Armored Wolf-Rider"] {
                        assert!(!g.can_block(find(g, n), x));
                    }
                }
                165 => {
                    assert!(g.can_block(normal, x));
                    assert!(!g.can_block(find(g, "Eidolon of Philosophy"), x));
                }
                185 => {
                    let ids: Vec<_> = g
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&id| g.obj(id).card.name == "Kraken Hatchling")
                        .collect();
                    let a = *ids.iter().find(|&&v| g.obj(v).controller == A).unwrap();
                    let z = *ids.iter().find(|&&v| g.obj(v).controller == B).unwrap();
                    for c in [a, x] {
                        assert!(g.can_block(z, c));
                        assert!(!g.can_block(normal, c));
                    }
                    remove(&mut h, x);
                    assert!(h.can_block(normal, a));
                }
                _ => unreachable!(),
            }
        }
        156 => {
            let small = foe();
            let big = find(g, "Hill Giant");
            next_attack(&mut h, B, big);
            assert!(h
                .clone()
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(small, Target::Player(A))]
                    }
                )
                .is_err());
            attacks(&mut h, big, B);
        }
        159 => {
            let spell = g.player(A).hand[0];
            assert!(available(g, spell));
            submit(&mut h, Action::Pass);
            let opp = g.player(B).hand[0];
            assert!(h
                .clone()
                .submit(B, Action::cast(opp, vec![Target::Player(A)]))
                .is_err());
            remove(&mut h, x);
            submit(&mut h, Action::cast(opp, vec![Target::Player(A)]));
            advance(&mut h, quiet);
            assert_eq!(h.player(A).life, 38);
        }
        160 | 161 | 164 | 177 => {
            let can = |s: &Game| !s.cant_block(x) && s.can_block(x, foe());
            assert!(!can(g));
            materialize(&mut h, B);
            assert!(!can(&h));
            materialize(&mut h, A);
            assert!(can(&h));
        }
        162 => {
            for tapped in [true, false] {
                h.dev(DevOp::Tap { card: x, tapped }).unwrap();
                h.refresh();
                for k in [Menace, Deathtouch] {
                    assert_eq!(kw(&h, b(), k.clone()), tapped);
                    assert!(!kw(&h, foe(), k));
                }
            }
        }
        163 => {
            let a = find(g, "Watchwolf");
            assert_eq!(stats(g, a), (5, 5));
            assert_eq!(stats(g, x), (2, 2));
            assert_eq!(stats(g, b()), (2, 2));
            remove(&mut h, x);
            assert_eq!(stats(&h, a), (3, 3));
        }
        166 => {
            let eq = find(g, "Greatsword");
            let equip = |s: &Game, c| {
                s.legal_actions_of_card(A,eq).into_iter().find(|a|matches!(a, Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(c)]]))
            };
            assert!(equip(g, b()).is_none());
            submit(&mut h, equip(g, x).unwrap());
            advance(&mut h, quiet);
            assert_eq!(h.obj(eq).attached_to, Some(x));
            assert_eq!(stats(&h, x), (5, 1));
        }
        167 | 179 | 193 => assert!(g.is_creature(x)),
        168 => {
            assert_eq!(stats(g, b()), (4, 2));
            assert!(kw(g, b(), Deathtouch) && kw(g, b(), Lifelink));
            play(&mut h, vec![]);
            assert_eq!(stats(&h, b()), (2, 2));
            assert!(!kw(&h, b(), Deathtouch) && !kw(&h, b(), Lifelink));
        }
        169 => {
            let bear = g.player(A).hand[0];
            assert_eq!(g.hand_display_cost(A, bear).mana_value(), 1);
            h.dev(DevOp::Mana {
                player: A,
                colors: vec![4],
                amount: 1,
            })
            .unwrap();
            play(&mut h, vec![]);
            let third = h.player(A).hand[0];
            assert_eq!(h.hand_display_cost(A, third).mana_value(), 2);
            assert!(!available(&h, third));
        }
        170 => {
            for j in 1..=2 {
                plus(&mut h, b());
                assert_eq!(stats(&h, b()), (2 + 2 * j, 2 + 2 * j));
            }
            plus(&mut h, foe());
            assert_eq!(stats(&h, foe()), (3, 3));
            remove(&mut h, x);
            assert_eq!(stats(&h, b()), (4, 4));
        }
        171 | 173 | 174 | 180 | 181 => {
            advance(&mut h, |s| {
                s.active == A && s.turn > g.turn && s.step == Step::Main1 && quiet(s)
            });
            assert!(!h.attack_candidates().contains(&x));
            if i == 171 {
                let land = h.player(A).hand[0];
                h.dev(DevOp::Move {
                    card: land,
                    zone: Zone::Graveyard,
                    bottom: false,
                })
                .unwrap();
                h.refresh();
            } else {
                play(
                    &mut h,
                    if matches!(i, 180 | 181) {
                        vec![Target::Player(B)]
                    } else {
                        vec![]
                    },
                )
            }
            assert!(h.attack_candidates().contains(&x));
            next_attack(&mut h, A, x);
            attacks(&mut h, x, A);
        }
        172 => {
            let l = find(g, "Savannah Lions");
            assert_eq!(stats(g, l), (3, 2));
            assert_eq!(stats(g, find(g, "Knight of New Alara")), (3, 3));
            remove(&mut h, x);
            assert_eq!(stats(&h, l), (2, 1));
        }
        175 => {
            let u = g.player(A).hand[0];
            let shock = g.player(A).hand[1];
            assert!(!has_target(g, u, b()) && !has_target(g, u, x));
            assert!(has_target(g, u, foe()) && has_target(g, shock, b()));
            remove(&mut h, x);
            assert!(has_target(&h, u, b()));
        }
        176 => {
            let l = find(g, "Forest");
            for t in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
                assert!(sub(g, l, t));
            }
            remove(&mut h, x);
            assert!(!sub(&h, l, "Island") && sub(&h, l, "Forest"));
        }
        178 | 187 => {
            assert!(g.can_block(foe(), x));
            play(&mut h, vec![]);
            assert!(!h.can_block(foe(), x));
            advance(&mut h, |s| s.active == B && quiet(s));
            assert!(h.can_block(foe(), x));
        }
        182 => {
            let small = find(g, "Memnite");
            let large = find(g, "Hill Giant");
            for id in [small, large] {
                assert_eq!(stats(g, id), (2, 2));
                assert!(sub(g, id, "Bear"));
            }
            assert!(sub(g, large, "Giant"));
            remove(&mut h, x);
            assert_eq!(stats(&h, large), (3, 3));
            assert_eq!(stats(&h, small), (1, 1));
        }
        183 => {
            assert!(!g.can_block(foe(), x));
            assert!(g.can_block(find(g, "Kraken Hatchling"), x));
            remove(&mut h, find(g, "Snow-Covered Island"));
            assert!(h.can_block(foe(), x));
        }
        184 => {
            assert_eq!(stats(g, x), (2, 2));
            remove(&mut h, g.player(B).hand[0]);
            assert_eq!(stats(&h, x), (1, 1));
        }
        186 => {
            assert_eq!(stats(g, x), (4, 5));
            remove(&mut h, g.player(A).graveyard[0]);
            assert_eq!(stats(&h, x), (3, 4));
        }
        188 => {
            let aura = find(g, "Deadly Wanderings");
            next_attack(&mut h, A, x);
            let mut no = h.clone();
            remove(&mut no, aura);
            assert!(no
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(x, Target::Player(B))]
                    }
                )
                .is_err());
            attacks(&mut h, x, A);
            advance(&mut h, |s| s.step == Step::Main2);
            assert!(h
                .player(A)
                .hand
                .iter()
                .any(|&id| g.obj(aura).card.name == h.obj(id).card.name));
        }
        189 => {
            for three in [false, true] {
                let mut v = g.clone();
                if three {
                    materialize(&mut v, B);
                }
                next_attack(&mut v, A, x);
                attacks(&mut v, x, A);
                assert_eq!(v.can_block(foe(), x), three);
            }
        }
        190 => {
            plus(&mut h, b());
            assert_eq!(stats(&h, b()), (5, 5));
            assert!(sub(&h, b(), "Angel") && kw(&h, b(), Flying));
            plus(&mut h, foe());
            assert_eq!(stats(&h, foe()), (3, 3));
            assert!(!kw(&h, foe(), Flying));
            remove(&mut h, x);
            assert_eq!(stats(&h, b()), (3, 3));
        }
        191 => {
            let bears: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&c| sub(g, c, "Bear"))
                .collect();
            assert_eq!(bears.len(), 3);
            for &c in &bears {
                assert_eq!(stats(g, c), (4, 4))
            }
            assert_eq!(stats(g, find(g, "Hill Giant")), (3, 3));
            remove(&mut h, bears[0]);
            assert_eq!(stats(&h, bears[1]), (3, 3));
            remove(&mut h, x);
            assert_eq!(stats(&h, bears[1]), (2, 2));
        }
        192 => {
            let mut owners = [false; 2];
            for &id in &g.battlefield {
                if sub(g, id, "Forest") {
                    owners[g.obj(id).controller.0 as usize] = true;
                    assert!(sub(g, id, "Saproling") && g.is_creature(id));
                    assert_eq!(stats(g, id), (1, 1));
                }
            }
            assert_eq!(owners, [true, true]);
            remove(&mut h, x);
            assert!(!h.is_creature(find(g, "Forest")));
        }
        194 => {
            let big = find(g, "Hill Giant");
            next_attack(&mut h, B, big);
            let both = Action::DeclareAttackers {
                attackers: vec![(big, Target::Player(A)), (foe(), Target::Player(A))],
            };
            assert!(h.clone().submit(B, both.clone()).is_err());
            let mut short = h.clone();
            remove(&mut short, find(&h, "Mountain"));
            assert!(short
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(big, Target::Player(A))]
                    }
                )
                .is_err());
            let mut free = h.clone();
            remove(&mut free, x);
            free.submit(B, both).unwrap();
            attacks(&mut h, big, B);
            advance(&mut h, |s| s.step == Step::Main2);
            assert_eq!(h.player(A).life, 37);
            assert_eq!(
                h.battlefield
                    .iter()
                    .filter(|&&c| h.obj(c).controller == B && h.obj(c).tapped && !h.is_creature(c))
                    .count(),
                3
            );
        }
        195 => {
            play(&mut h, vec![Target::Object(b())]);
            let aura = find(&h, "Holy Strength");
            assert_eq!(h.obj(aura).attached_to, Some(b()));
            play(&mut h, vec![Target::Object(b())]);
            assert!(h.battlefield.contains(&b()) && !h.battlefield.contains(&aura));
            assert_eq!(stats(&h, b()), (2, 2));
        }
        196 => {
            for id in [find(g, "Savannah Lions"), find(g, "Elite Vanguard")] {
                assert_eq!(stats(g, id), (4, 3))
            }
            materialize(&mut h, A);
            assert_eq!(stats(&h, find(g, "Elite Vanguard")), (2, 1));
        }
        197 => {
            let anthem = find(g, "Glorious Anthem");
            assert!(!g.is_creature(x));
            assert_eq!(stats(g, anthem), (4, 4));
            play(&mut h, vec![Target::Object(b())]);
            assert!(!h.is_creature(find(&h, "Holy Strength")));
            remove(&mut h, x);
            assert!(!h.is_creature(anthem));
        }
        _ => unreachable!(),
    }
}
