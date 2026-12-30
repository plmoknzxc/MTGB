use super::*;
use mtg_engine::card::Keyword;

const BEAR: &str = "Runeclaw Bear";
fn idx(r: &Value) -> usize {
    r["idx"].as_u64().unwrap() as usize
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
    if matches!(idx(r), 0 | 6 | 8 | 25 | 35 | 37 | 56) {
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
    if matches!(idx(_r), 20 | 39 | 50 | 51 | 55 | 68 | 81) {
        let n = match idx(_r) {
            51 | 68 => "Mountain",
            55 => "Island",
            _ => "Grizzly Bears",
        };
        let id = *_g
            .battlefield
            .iter()
            .find(|&&id| _g.obj(id).controller == B && _g.obj(id).card.name == n)
            .unwrap();
        if let Some(pos) = m
            .choices
            .iter()
            .position(|c| c.key == format!("card:{}", id.0 + 1))
        {
            return Some(pos);
        }
    }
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
pub(super) fn prepare(g: &mut Game, r: &Value) {
    let i = idx(r);
    let src = g.player(A).hand[0];
    if i == 17 {
        for reveal in [true, false] {
            let mut t = Game::new(2, 4);
            for _ in 0..14 {
                t.create_card(A, g.obj(src).def.clone(), Zone::Library);
                t.create_card(B, g.obj(find(g, "Island")).def.clone(), Zone::Library);
            }
            t.start(A, 7);
            advance(&mut t, |s| {
                matches!(
                    s.pending(),
                    Decision::PickCards {
                        purpose: mtg_engine::decision::Purpose::OpeningHand,
                        ..
                    }
                )
            });
            let first = t.player(A).hand[0];
            submit(
                &mut t,
                Action::PickCards {
                    cards: if reveal { vec![first] } else { vec![] },
                },
            );
            advance(&mut t, |s| s.step == Step::Main1 && quiet(s));
            assert_eq!(t.player(A).pool.total(), u32::from(reveal));
        }
    }
    if matches!(i, 29 | 71) {
        let mut t = g.clone();
        let host = find(g, BEAR);
        let bestow=t.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.bestow&&choices.targets==vec![vec![Target::Object(host)]])).unwrap();
        submit(&mut t, bestow);
        advance(&mut t, quiet);
        let aura = find(&t, name(r));
        assert_eq!(t.obj(aura).attached_to, Some(host));
        assert!(!t.is_creature(aura));
        assert_eq!(stats(&t, host), if i == 29 { (3, 3) } else { (5, 4) });
        if i == 29 {
            assert!(!t.can_block(find(&t, "Grizzly Bears"), host))
        }
        remove(&mut t, host);
        assert!(t.is_creature(aura));
        assert_eq!(t.obj(aura).attached_to, None);
    }
    if matches!(i, 3 | 28 | 86 | 88 | 84) {
        let id = find(g, BEAR);
        g.seat.commanders.push((A, id));
        g.refresh();
    }
    if i == 69 {
        assert!(!available(g, src));
        for _ in 0..4 {
            opponent(g);
            advance(g, |s| s.active == A && s.step == Step::Main1 && quiet(s));
        }
        assert!(available(g, src))
    }
    if matches!(i, 38 | 74 | 82 | 13 | 23 | 34 | 64) {
        let helper = g.player(A).hand[1];
        let before = g.hand_display_cost(A, src).mana_value();
        let restricted = matches!(i, 38 | 74 | 82 | 34);
        if restricted {
            assert!(!available(g, src))
        }
        let ts = if matches!(i, 13 | 23 | 34 | 64) {
            vec![Target::Object(find(g, "Memnite"))]
        } else {
            vec![]
        };
        submit(g, Action::cast(helper, ts));
        advance(g, quiet);
        assert!(available(g, src));
        if !restricted {
            assert_eq!(
                g.hand_display_cost(A, src).mana_value() + if i == 64 { 2 } else { 3 },
                before
            )
        }
    }
    if i == 47 {
        let mut short = g.clone();
        remove(&mut short, find(g, "Memnite"));
        assert_eq!(
            g.hand_display_cost(A, src).mana_value() + 2,
            short.hand_display_cost(A, src).mana_value()
        );
    }
    if i == 72 {
        let before = g.hand_display_cost(A, src).mana_value();
        let id = find(g, "Raging Goblin");
        next_attack(g, A, id);
        attacks(g, id, A);
        advance(g, |s| s.step == Step::Main2 && quiet(s));
        assert_eq!(g.hand_display_cost(A, src).mana_value() + 1, before);
    }
}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
fn equip(g: &mut Game, src: ObjectId, host: ObjectId) {
    let target = |id| {
        g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().copied().eq([Target::Object(id)])))
    };
    assert!(target(find(g, "Grizzly Bears")).is_none());
    let act = target(host).unwrap();
    submit(g, act);
    advance(g, quiet);
    assert_eq!(g.obj(src).attached_to, Some(host));
}
fn opponent(h: &mut Game) {
    advance(h, |s| s.active == B && s.step == Step::Main1 && quiet(s))
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let i = idx(r);
    let x = find(g, name(r));
    let mut h = g.clone();
    let b = || find(g, BEAR);
    let f = || find(g, "Grizzly Bears");
    let host = || g.obj(x).attached_to.expect(name(r));
    let sub = |s: &Game, id, t: &str| s.characteristics(id).types.has_subtype(t);
    let giant = || find(g, "Hill Giant");
    match i {
        2 | 15 | 32 | 36 | 45 | 49 | 53 | 66 => {
            let id = b();
            equip(&mut h, x, id);
            let power = match i {
                2 | 32 | 45 | 53 => 4,
                36 | 49 => 3,
                66 => 5,
                _ => 2,
            };
            assert_eq!(
                stats(&h, id),
                (
                    power,
                    match i {
                        2 => 4,
                        36 => 3,
                        66 => 5,
                        _ => 2,
                    }
                )
            );
            match i {
                2 => assert!(kw(&h, id, Flying) && sub(&h, id, "Angel")),
                15 => assert!(sub(&h, id, "Assassin") && !h.can_block(f(), id)),
                32 => assert!(kw(&h, id, Vigilance) && kw(&h, id, Menace)),
                36 => assert!(h.can_block(giant(), id)),
                45 | 53 => {
                    assert!(kw(&h, id, FirstStrike));
                    if i == 53 {
                        assert!(kw(&h, id, Vigilance))
                    }
                    opponent(&mut h);
                    assert!(!kw(&h, id, FirstStrike))
                }
                49 => assert!(kw(&h, id, Haste)),
                66 => assert!(!h.can_block(giant(), id)),
                _ => unreachable!(),
            }
            remove(&mut h, x);
            assert_eq!(stats(&h, id), (2, 2));
            assert!(!kw(&h, id, Flying) && !kw(&h, id, Vigilance));
        }
        9 | 21 | 48 | 57 | 61 | 73 | 89 => {
            let t = host();
            assert!(g.obj(t).token);
            let (pt, ty) = match i {
                9 => ((1, 1), "Germ"),
                21 => ((4, 1), "Knight"),
                48 => ((3, 3), "Germ"),
                57 => ((2, 1), "Monk"),
                61 => ((3, 2), "Knight"),
                73 => ((2, 2), "Germ"),
                _ => ((4, 3), "Warrior"),
            };
            assert!(sub(g, t, ty));
            assert_eq!(stats(g, t), pt);
            if i == 9 {
                assert!(kw(g, t, Vigilance) && kw(g, t, Lifelink))
            }
            if i == 73 {
                assert!(kw(g, t, Flying))
            }
            remove(&mut h, x);
            if ty != "Germ" {
                assert_eq!(stats(&h, t), (1, 1));
                assert!(!sub(&h, t, ty))
            } else {
                assert!(!h.battlefield.contains(&t))
            }
        }
        4 => {
            assert_eq!(stats(g, x), (4, 4));
            opponent(&mut h);
            assert_eq!(stats(&h, x), (2, 2))
        }
        5 => {
            let id = host();
            assert_eq!(stats(g, id), (4, 4));
            remove(&mut h, x);
            assert!(!h.is_creature(id))
        }
        6 => {
            assert_eq!(stats(g, b()), (2, 2));
            play(&mut h, vec![Target::Object(b())]);
            assert_eq!(stats(&h, b()), (5, 6));
            assert!(kw(&h, b(), Flying));
            remove(&mut h, x);
            assert_eq!(stats(&h, b()), (3, 4));
            assert!(!kw(&h, b(), Flying))
        }
        7 => assert!(!g.can_block(find(g, "Memnite"), x)),
        10 | 33 | 60 => {
            let (small, big) = if i == 10 {
                (true, false)
            } else {
                (false, true)
            };
            assert_eq!(g.can_block(f(), x), small);
            assert_eq!(g.can_block(giant(), x), big);
            if i == 33 {
                assert!(stats(g, x).0 >= 2)
            }
        }
        11 => {
            opponent(&mut h);
            assert!(!h.can_attack(f(), Target::Player(A)));
            remove(&mut h, x);
            assert!(h.can_attack(f(), Target::Player(A)))
        }
        12 => {
            for n in ["Raging Goblin", "Llanowar Elves"] {
                assert_eq!(stats(g, find(g, n)), (2, 2))
            }
            assert_eq!(stats(g, f()), (2, 2));
            remove(&mut h, x);
            assert_eq!(stats(&h, find(g, "Raging Goblin")), (1, 1))
        }
        13 | 23 => assert!(kw(g, x, Flying) && kw(g, x, Deathtouch)),
        16 => {
            assert_eq!(stats(g, host()), (3, 4));
            assert!(kw(g, host(), Flying) && sub(g, host(), "Angel"));
            remove(&mut h, x);
            assert!(!sub(&h, host(), "Angel"))
        }
        18 => {
            assert_eq!(stats(g, x), (4, 2));
            assert!(sub(g, x, "Bear") && !sub(g, x, "Elf"));
            opponent(&mut h);
            assert_eq!(stats(&h, x), (2, 4));
            assert!(sub(&h, x, "Elf"))
        }
        19 | 85 => {
            assert!(kw(g, host(), Phasing));
            if i == 19 {
                assert!(!g.can_block(f(), host()))
            }
            remove(&mut h, x);
            assert!(!kw(&h, host(), Phasing))
        }
        20 | 39 | 50 | 77 | 78 | 81 => {
            assert_eq!(g.obj(host()).controller, A);
            remove(&mut h, x);
            assert_eq!(h.obj(host()).controller, B)
        }
        22 => {
            for n in ["Raging Goblin", "Goblin Piker"] {
                let id = find(g, n);
                assert!(sub(g, id, "Zombie"));
                assert_eq!(stats(g, id).1, 2)
            }
            remove(&mut h, x);
            assert!(!sub(&h, find(g, "Raging Goblin"), "Zombie"))
        }
        24 => {
            let land = find(g, "Island");
            for n in ["Swamp", "Forest", "Plains", "Mountain"] {
                assert!(sub(g, land, n))
            }
            for _ in 0..2 {
                let card = h.player(A).hand[0];
                submit(&mut h, Action::PlayLand { card, back: false });
            }
            remove(&mut h, x);
            assert!(!sub(&h, land, "Swamp"))
        }
        26 => {
            let spell = g.player(B).hand[1];
            let hit = |s: &Game| {
                s.legal_actions_of_card(B,spell).iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets==vec![vec![Target::Object(x)]]))
            };
            opponent(&mut h);
            assert!(!hit(&h));
            remove(&mut h, find(g, "Memnite"));
            assert!(hit(&h))
        }
        30 => assert_eq!(stats(g, x), (4, 3)),
        31 | 63 | 76 | 90 => {
            let big = giant();
            next_attack(&mut h, B, big);
            let price = if i == 76 { 1 } else { 2 };
            let mut poor = h.clone();
            for _ in 0..4 - price {
                let land = *poor
                    .battlefield
                    .iter()
                    .find(|&&id| poor.obj(id).controller == B && !poor.is_creature(id))
                    .unwrap();
                remove(&mut poor, land)
            }
            assert!(!h.attack_is_free(big, Target::Player(A)));
            assert!(poor
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(big, Target::Player(A))]
                    }
                )
                .is_err());
            attacks(&mut h, big, B);
            advance(&mut h, |s| s.step == Step::Main2);
            assert_eq!(h.player(A).life, 37);
            assert_eq!(
                h.battlefield
                    .iter()
                    .filter(|&&id| h.obj(id).controller == B
                        && h.obj(id).tapped
                        && !h.is_creature(id))
                    .count(),
                price
            )
        }
        34 | 38 | 47 | 64 | 72 | 74 | 82 => assert_eq!(g.obj(x).controller, A),
        35 => {
            assert!(g.can_block(f(), x));
            play(&mut h, vec![Target::Object(b())]);
            assert!(!h.can_block(f(), x));
            opponent(&mut h);
            assert!(h.can_block(f(), x))
        }
        37 => {
            let id = g.player(A).hand[0];
            assert_eq!(g.hand_display_cost(A, id).mana_value(), 3);
            opponent(&mut h);
            assert_eq!(h.hand_display_cost(A, id).mana_value(), 4)
        }
        40 => {
            assert!(kw(g, host(), Indestructible));
            remove(&mut h, x);
            assert!(!kw(&h, host(), Indestructible))
        }
        42 => {
            assert_eq!(stats(g, host()), (3, 3));
            assert!(!g.can_block(f(), host()));
            remove(&mut h, x);
            assert_eq!(stats(&h, host()), (2, 2))
        }
        43 => {
            assert_eq!(stats(g, host()), (3, 2));
            remove(&mut h, x);
            assert_eq!(stats(&h, host()), (3, 3))
        }
        44 => {
            assert!(!g.can_block(f(), x));
            remove(&mut h, find(g, "Jace, Memory Adept"));
            assert!(h.can_block(f(), x));
            assert_eq!(stats(g, x).0, stats(&h, x).0 + 1)
        }
        51 | 55 | 68 => {
            let id = host();
            let old = if i == 55 { "Island" } else { "Mountain" };
            let new = if i == 55 { "Forest" } else { "Island" };
            assert!(sub(g, id, new) && !sub(g, id, old));
            remove(&mut h, x);
            assert!(sub(&h, id, old) && !sub(&h, id, new))
        }
        56 => {
            assert_eq!(stats(g, x), (4, 4));
            let id = g.player(A).hand[0];
            assert_eq!(g.hand_display_cost(A, id).mana_value(), 2)
        }
        58 => {
            next_attack(&mut h, B, f());
            attacks(&mut h, f(), B);
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(h
                .clone()
                .submit(
                    A,
                    Action::DeclareBlockers {
                        blocks: vec![(x, f())]
                    }
                )
                .is_ok());
            remove(&mut h, find(g, "Raging Goblin"));
            assert!(h.cant_block(x));
        }
        59 => {
            assert!(!g.is_creature(host()));
            remove(&mut h, x);
            assert!(h.is_creature(host()))
        }
        62 => {
            assert_eq!(stats(g, host()), (5, 5));
            remove(&mut h, x);
            assert_eq!(stats(&h, host()), (2, 2))
        }
        65 => {
            opponent(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert!(h.attack_candidates().contains(&x));
            let card = g.player(A).graveyard[0];
            remove(&mut h, card);
            assert!(!h.attack_candidates().contains(&x))
        }
        67 => {
            let id = find(g, "Cloud Sprite");
            assert_eq!(stats(g, id), (2, 2));
            assert!(kw(g, id, Shroud));
            remove(&mut h, x);
            assert!(!kw(&h, id, Shroud))
        }
        75 => {
            opponent(&mut h);
            assert!(!h.can_attack(host(), Target::Player(A)));
            remove(&mut h, x);
            assert!(h.can_attack(host(), Target::Player(A)))
        }
        79 => {
            let land = find(g, "Island");
            assert!(sub(g, land, "Swamp") && sub(g, land, "Island"));
            assert_eq!(stats(g, x), (15, 15));
            remove(&mut h, x);
            assert!(!sub(&h, land, "Swamp"))
        }
        80 => {
            let card = g.player(A).graveyard[0];
            remove(&mut h, card);
            assert_eq!(stats(g, x).0, stats(&h, x).0 + 2)
        }
        83 => {
            assert!(!g.can_block(f(), b()));
            remove(&mut h, find(g, "Darksteel Citadel"));
            assert!(h.can_block(f(), b()))
        }
        87 => {
            next_attack(&mut h, B, f());
            attacks(&mut h, f(), B);
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(h
                .clone()
                .submit(
                    A,
                    Action::DeclareBlockers {
                        blocks: vec![(x, f())]
                    }
                )
                .is_ok());
            remove(&mut h, find(g, "Rumbling Baloth"));
            assert!(h.cant_block(x));
        }

        0 => {
            let id = g.player(A).hand[0];
            assert_eq!(g.hand_display_cost(A, id).mana_value(), 2);
            opponent(&mut h);
            assert_eq!(h.hand_display_cost(A, id).mana_value(), 4)
        }
        1 | 70 => {
            assert_eq!(g.characteristics(x).colors.len(), 1);
            if i == 70 {
                assert_eq!(g.characteristics(x).colors, g.characteristics(f()).colors);
                assert!(g.characteristics(find(g, "Forest")).colors.is_empty())
            }
        }
        8 => {
            play(&mut h, vec![]);
            let g = &h.clone();
            let tokens: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).token)
                .collect();
            assert_eq!(tokens.len(), 2);
            remove(&mut h, x);
            for t in tokens {
                for k in [Flying, Vigilance] {
                    assert!(kw(g, t, k.clone()));
                    assert!(!kw(&h, t, k))
                }
            }
            assert!(!kw(g, b(), Flying));
            h = g.clone();
            h.dev(DevOp::Move {
                card: x,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
            h.refresh();
            let gy = *h
                .player(A)
                .graveyard
                .iter()
                .find(|&&id| h.obj(id).card.name == name(r))
                .unwrap();
            let embalm = h
                .legal_actions_of_card(A, gy)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, embalm);
            advance(&mut h, quiet);
            let copy = find(&h, name(r));
            assert!(h.obj(copy).token && sub(&h, copy, "Zombie"));
            assert!(kw(&h, copy, Flying))
        }
        17 => assert!(kw(g, x, Vigilance) && kw(g, x, Reach)),
        29 => assert!(!g.can_block(f(), x)),
        71 => {
            next_attack(&mut h, A, x);
            assert!(h
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(x, Target::Player(B))]
                    }
                )
                .is_err());
            submit(
                &mut h,
                Action::DeclareAttackers {
                    attackers: vec![(x, Target::Player(B)), (b(), Target::Player(B))],
                },
            );
        }
        54 => {
            remove(&mut h, x);
            for n in ["Cat Warriors", "Righteous Avengers"] {
                assert!(g.can_block(f(), find(g, n)));
                assert!(!h.can_block(f(), find(g, n)));
            }
        }
        88 => {
            opponent(&mut h);
            let murder = h.player(B).hand[1];
            let a = Action::cast(murder, vec![Target::Object(b())]);
            assert!(h.clone().submit(B, a.clone()).is_err());
            remove(&mut h, x);
            submit(&mut h, a);
        }
        3 | 28 | 86 => {
            let id = b();
            let k = match i {
                3 => Vigilance,
                28 => Deathtouch,
                _ => Trample,
            };
            assert!(kw(g, id, k.clone()));
            if i == 28 {
                assert!(kw(g, id, Menace))
            }
            if i == 86 {
                assert_eq!(stats(g, id), (4, 4))
            }
            remove(&mut h, x);
            assert!(!kw(&h, id, k))
        }
        14 | 25 => {
            let spell = g.player(B).hand[0];
            opponent(&mut h);
            let can = |s: &Game, id| {
                s.clone()
                    .submit(B, Action::cast(spell, vec![Target::Object(id)]))
                    .is_ok()
            };
            let one = find(&h, "Mountain");
            let tapped = h
                .battlefield
                .iter()
                .copied()
                .find(|&id| h.obj(id).controller == B && h.obj(id).card.name == "Swamp")
                .unwrap();
            remove(&mut h, tapped);
            let _ = one;
            assert!(can(&h, f()));
            assert!(!can(&h, x));
            h.dev(DevOp::Mana {
                player: B,
                colors: vec![5],
                amount: 2,
            })
            .unwrap();
            assert!(can(&h, x))
        }
        27 => assert!(!g.attack_is_free(x, Target::Player(B))),
        41 => {
            h.dev(DevOp::Tap {
                card: host(),
                tapped: true,
            })
            .unwrap();
            opponent(&mut h);
            assert!(h.obj(host()).tapped);
            remove(&mut h, x);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            opponent(&mut h);
            assert!(!h.obj(host()).tapped)
        }
        46 => {
            assert!(g.must_attack(x));
            assert!(!g.can_block(find(g, "Wall of Wood"), x))
        }
        52 => {
            assert_eq!(g.hand_size_limit(B), Some(5));
            assert_eq!(g.hand_size_limit(A), Some(7));
            remove(&mut h, x);
            assert_eq!(h.hand_size_limit(B), Some(7))
        }
        69 => assert!(kw(g, x, Vigilance) && kw(g, x, Flying)),
        84 => assert_eq!(stats(g, host()), (2, 2)),
        91 => {
            let ids = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).controller == B && !g.is_creature(id))
                .collect::<Vec<_>>();
            for &id in &ids {
                h.dev(DevOp::Tap {
                    card: id,
                    tapped: true,
                })
                .unwrap();
            }
            opponent(&mut h);
            assert_eq!(ids.iter().filter(|&&id| !h.obj(id).tapped).count(), 1)
        }
        _ => panic!("additional case {}", i),
    }
}
