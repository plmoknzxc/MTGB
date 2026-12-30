//! Real spell casts with independently checked AI and client choices.
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const FLY: &str = "Wind Drake";
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..250 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn settled(s: &Game) -> bool {
    s.stack.is_empty()
        && s.cast_window().is_none()
        && matches!(s.pending(), Decision::Priority { .. })
}
fn settle(g: &mut Game) {
    until(g, settled)
}
fn next(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |s| {
        s.turn > g.turn && s.step == Step::Main1 && settled(s)
    });
    h
}

pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let id = g.player(A).hand[0];

    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}if card==id),
        "AI {} {ai:?}",
        name(r)
    );
    if let Action::Cast { choices, .. } = &ai {
        if matches!(i(r), 12056 | 12185 | 12502 | 12671) {
            assert!(choices.x > 0, "AI chose X = 0");
        }
        if matches!(i(r), 12151 | 12158 | 12186 | 12354 | 12515 | 12666 | 12674) {
            assert!(
                choices.targets.iter().any(|v| !v.is_empty()),
                "AI chose no targets"
            );
        }
    }
    submit(&mut g, ai);
    for _ in 0..160 {
        if settled(&g) {
            assert!(!g.player(A).hand.contains(&id));
            return;
        }
        if let Decision::GameOver { winners } = g.pending() {
            panic!("unexpected game over {winners:?}");
        }
        let who = g.pending().player().unwrap();
        let a = if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI stalled {:?}", g.pending());
}

fn i(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
}

const ANT: &str = "Glorious Anthem";
const STRIX: &str = "Tidehollow Strix";
const LEG: &str = "Isamaru, Hound of Konda";

pub(super) fn prepare(g: &mut Game, r: &Value) {
    match i(r) {
        12075 | 12076 | 12496..=12498 => {
            let o = find(g, FOE);
            until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(o, Target::Player(A))],
                },
            );
            until(g, |s| settled(s) && s.pending().player() == Some(A));
        }
        12108 => {
            let mut db = practice::catalog_db(&[]);
            let shock = g.create_card(A, db.get("Shock").unwrap(), mtg_engine::Zone::Hand);
            submit(g, Action::cast(shock, vec![Target::Object(find(g, FOE))]));
            settle(g);
        }
        12150 => {
            submit(g, Action::cast(g.player(B).hand[0], vec![]));
            submit(g, Action::Pass);
        }
        12243 => {
            for n in 0..2 {
                submit(
                    g,
                    Action::cast(g.player(B).hand[0], vec![Target::Player(A)]),
                );
                if n == 0 {
                    settle(g)
                }
            }
            submit(g, Action::Pass);
        }
        12374 => {
            let o = find(g, FOE);
            std::sync::Arc::make_mut(&mut g.objects[o.0 as usize]).tapped = true;
            g.refresh();
        }
        _ => (),
    }
}

pub(super) fn activate(mut g: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    let source = g.player(A).hand[0];
    match i(r) {
        12055 | 12469 | 12599 => {
            let activate = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut g, activate);
            if i(r) != 12469 {
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::PickCards { .. })
                });
                let Decision::PickCards { options, .. } = g.pending() else {
                    unreachable!()
                };
                submit(
                    &mut g,
                    Action::PickCards {
                        cards: vec![options[0]],
                    },
                );
            }
            settle(&mut g);
            assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
            match i(r) {
                12055 => assert_eq!(count(&g, &g.player(A).hand, FLY), 1),
                12469 => assert_eq!(
                    (g.player(B).graveyard.len(), g.player(A).hand.len()),
                    (4, 1)
                ),
                _ => assert_eq!(g.player(A).hand.len(), 1),
            }
        }
        12160 => {
            submit(&mut g, Action::cast(source, vec![]));
            settle(&mut g);
            let id = g.player(A).graveyard[0];
            let action = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.flashback))
                .unwrap();
            submit(&mut g, action);
            settle(&mut g);
            assert_eq!(count(&g, &g.player(A).exile, name(r)), 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&o| g.obj(o).token && stats(&g, o) == (4, 4)));
        }
        12184 => {
            let mut action = Action::cast(source, vec![]);
            if let Action::Cast { choices, .. } = &mut action {
                choices.targets = vec![vec![Target::Object(find(&g, FOE))]; 2];
            }
            assert!(g.check_action(A, &action).is_err());
        }
        12394 | 12395 => {
            let mut h = next(&g);
            let rot = h.player(B).hand[0];
            submit(&mut h, Action::cast(rot, vec![Target::Player(A)]));
            if i(r) == 12394 {
                until(&mut h, |s| {
                    matches!(s.pending(), Decision::PickTargets { player: A, .. }) || settled(s)
                });
                submit(
                    &mut h,
                    Action::PickTargets {
                        targets: vec![Target::Player(B)],
                    },
                );
            }
            settle(&mut h);
            assert_eq!(count(&h, &h.player(A).graveyard, name(r)), 1);
            if i(r) == 12394 {
                assert_eq!(h.player(B).life, 36);
            } else {
                assert_eq!(h.player(A).life, 42);
                let after = next(&h);
                assert_eq!(count(&after, &after.player(A).hand, name(r)), 1);
                assert_eq!(count(&after, &after.player(A).graveyard, name(r)), 0);
            }
        }
        _ => (),
    }
}

pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let k = i(r);
    if k == 12208 {
        if let Some(p) = m.choices.iter().position(|c| c.label == "白色、蓝色") {
            return Some(p);
        }
    }
    let pos = |key: &str| m.choices.iter().position(|c| c.key == key);
    let group = s
        .cast_path
        .as_ref()
        .map_or(usize::from(s.first_target.is_some()), |p| p.groups.len());
    let size = match k {
        12053 | 12055 | 12127 | 12128 | 12151 | 12294 | 12354 | 12666 | 12674 | 12675 => 2,
        12207 => 3,
        12256 => 6,
        _ => 1,
    };
    if s.hand_menu.is_some() {
        if matches!(k, 12123 | 12271) {
            return pos("choice:0");
        }
        if let Some(j) = m.choices.iter().position(|c| {
            ["增幅", "超载", "贯通", "加码", "双咒"]
                .iter()
                .any(|v| c.label.contains(v))
        }) {
            return Some(j);
        }
        return pos("choice:0");
    }
    if let Some(p) = &s.cast_path {
        if p.modes.is_none() {
            let mode: &[usize] = match k {
                12203 | 12204 => &[1],
                12294 => &[0, 1],
                _ => &[0],
            };
            if let Some(j) = m.choices.iter().position(
                |c| matches!(&c.answer, Answer::CastPath(v) if v.modes.as_deref()==Some(mode)),
            ) {
                return Some(j);
            }
        }
        if p.current.len() >= size && m.kind == "InputSelectTargets" && pos("ok").is_some() {
            return pos("ok");
        }
    }
    if m.choices.iter().any(|c| c.label.starts_with("X =")) {
        return pos("choice:2");
    }
    if let Some(j) = m.choices.iter().position(|c| c.key.starts_with("stack:")) {
        return Some(j);
    }
    let n = match k {
        12060 | 12184 if group > 0 => FLY,
        12084 if group > 0 => FOE,
        12111 | 12158 | 12186 | 12375 | 12514 | 12515 | 12666 if group == 0 => BEAR,
        12369 | 12370 | 12372 | 12374 if group > 0 => BEAR,
        12151 | 12280 => ROCK,
        12188 | 12526 => "Forest",
        _ => FOE,
    };
    if matches!(k, 12502..=12504 | 12674) {
        if pos("player:1").is_some() {
            return pos("player:1");
        }
    } else if !(k == 12113 || k == 12084 && group > 0) && pos("player:2").is_some() {
        return pos("player:2");
    }
    if !s.cards.is_empty() || !s.new_targets.is_empty() {
        if s.cards.len() + s.new_targets.len() >= size {
            if let Some(j) = pos("ok").or_else(|| pos("confirm-cards")) {
                return Some(j);
            }
        }
        return m.choices.iter().position(|c| match c.answer {
            Answer::Toggle(id) => !s.cards.contains(&id),
            Answer::PickNewTarget(t) => !s.new_targets.contains(&t),
            _ => false,
        });
    }
    if let Some(j) = g
        .battlefield
        .iter()
        .rev()
        .chain(&g.player(A).graveyard)
        .filter(|&&id| {
            g.obj(id).card.name == n
                && !s
                    .cast_path
                    .as_ref()
                    .is_some_and(|p| p.current.contains(&Target::Object(id)))
        })
        .find_map(|id| pos(&format!("card:{}", id.0 + 1)))
    {
        return Some(j);
    }
    pos("yes").or_else(|| pos("choice:0"))
}

fn forced_block(g: &Game, attacker_name: &str, blocker_name: &str) {
    let mut h = g.clone();
    let attacker = find(g, attacker_name);
    let blocker = find(g, blocker_name);
    until(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        &mut h,
        Action::DeclareAttackers {
            attackers: vec![(attacker, Target::Player(B))],
        },
    );
    until(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    assert!(h
        .clone()
        .submit(B, Action::DeclareBlockers { blocks: vec![] })
        .is_err());
    submit(
        &mut h,
        Action::DeclareBlockers {
            blocks: vec![(blocker, attacker)],
        },
    );
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use mtg_engine::mana::Color;
    use Keyword::*;
    let a = g.player(A);
    let b = g.player(B);
    let hand = |n| count(g, &a.hand, n);
    let bh = |n| count(g, &b.hand, n);
    let ours = |n| count(g, &a.graveyard, n);
    let foe = |n| count(g, &b.graveyard, n);
    let field = |n| count(g, &g.battlefield, n);
    let ex = |n| count(g, &b.exile, n);
    let obj = |n| g.obj(find(g, n));
    let pt = |n| stats(g, find(g, n));
    let has = |n, k| kw(g, find(g, n), k);

    let color = |n| g.characteristics(find(g, n)).colors.clone();
    let plus = |n| {
        obj(n)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let dmg = |n| obj(n).damage;
    let tapped = |n| obj(n).tapped;
    let h = a.hand.len();
    let life = (a.life, b.life);
    let k = i(r);

    let tm = |n: &str| {
        g.battlefield
            .iter()
            .filter(|&&id| {
                g.obj(id).token
                    && g.obj(id).controller == A
                    && g.characteristics(id).types.has_subtype(n)
            })
            .count()
    };
    let mana = |s: &Game| {
        s.battlefield
            .iter()
            .filter(|&&id| {
                s.obj(id).controller == A
                    && s.obj(id).tapped
                    && ["Forest", "Island", "Swamp", "Mountain", "Plains"]
                        .contains(&s.obj(id).card.name.as_str())
            })
            .count()
    };

    let cost = mana(g);
    let artifact = |n| {
        g.characteristics(find(g, n))
            .types
            .has(mtg_engine::card::CardType::Artifact)
    };
    let token = |ty: &str| {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).token && g.characteristics(id).types.has_subtype(ty))
            .expect(ty)
    };
    if (12346..=12354).contains(&k) {
        assert_eq!(ours("Eldrazi Devastator"), 1);
        assert_eq!(h, if k == 12353 { 2 } else { 1 });
    }
    if matches!(k, 12369 | 12370 | 12372 | 12374 | 12375) {
        let role = token("Role");
        assert_eq!(g.obj(role).attached_to, Some(find(g, BEAR)));
        if k != 12369 {
            assert_eq!(pt(BEAR), (3, 3));
        }
    }
    match k {
        12053 | 12054 => {
            let n = if k == 12053 { 2 } else { 1 };
            assert_eq!((b.graveyard.len(), b.library.len()), (n, 15 - n))
        }
        12055 | 12056 => {
            let n = if k == 12055 { 2 } else { 1 };
            assert_eq!((b.exile.len(), b.library.len()), (n, 15 - n))
        }
        12060 => assert_eq!((bh(FOE), foe(FLY)), (1, 1)),
        12069 => assert!(artifact(FOE) && h == 1 && g.is_creature(find(g, FOE))),
        12075 | 12076 => assert_eq!(bh(FOE), 1),
        12083 => assert_eq!((b.graveyard.len(), a.graveyard.len()), (3, 3)),
        12084 => assert_eq!((dmg(FOE), b.life, a.graveyard.len()), (3, 37, 3)),
        12089 => forced_block(g, BEAR, FOE),
        12090 => {
            assert!(has(FOE, Indestructible));
            forced_block(g, FOE, BEAR)
        }
        12091 | 12092 => {
            assert_eq!(h, 2);
            assert_eq!(
                (ex("Divination"), foe("Divination")),
                if k == 12091 { (1, 0) } else { (0, 1) }
            )
        }
        12108 => assert_eq!((ex(FOE), tm("Clue")), (1, 1)),
        12111 => assert!(pt(BEAR) == (2, 5) && has(BEAR, Hexproof)),
        12113 => assert_eq!((dmg(FOE), pt(FOE)), (3, (9, 4))),
        12123 => assert!(
            h == 1
                && matches!(
                    g.obj(a.hand[0]).card.name.as_str(),
                    "Island" | "Swamp" | "Mountain" | "Forest"
                )
        ),
        12127 => {
            assert_eq!((ours("Eldrazi Devastator"), h, a.library.len()), (2, 0, 20));
            let top = &a.library[a.library.len() - 2..];
            assert_eq!(
                (count(g, top, "Mountain"), count(g, top, "Storm Crow")),
                (1, 1)
            );
        }
        12128 => assert_eq!(
            (ours("Eldrazi Devastator"), hand(BEAR), hand(FLY)),
            (2, 1, 1)
        ),
        12130 => assert_eq!((ours(BEAR), field(FOE)), (1, 2)),
        12149 => assert_eq!((foe(ROCK), foe(ANT), ours(STRIX), a.life), (1, 1, 1, 46)),
        12150 => assert_eq!((field(BEAR), field(FOE), h), (1, 1, 0)),
        12151 => assert_eq!((foe(ROCK), foe(ANT), cost), (1, 1, 6)),
        12158 => assert_eq!((plus(BEAR) + plus(FOE), cost), (2, 3)),
        12160 => assert!(tm("Army") == 1 && tm("Goblin") == 1 && stats(g, token("Army")) == (1, 1)),
        12175 => {
            assert!(has(LEG, Haste));
            let end = next(g);
            assert_eq!(count(&end, &end.player(A).exile, LEG), 1)
        }
        12176 => assert!(tapped(FOE)),
        12183 => assert_eq!((ex(FOE), b.hand.len(), b.library.len()), (1, 4, 14)),
        12184 => assert_eq!((plus(FOE), plus(FLY)), (2, 2)),
        12185 => assert_eq!(
            (a.life, tm("Powerstone"), pt(FOE), ours(ROCK)),
            (38, 2, (1, 1), 1)
        ),
        12186 => assert!(plus(BEAR) == 2 && has(BEAR, Vigilance) && !has(FOE, Vigilance)),
        12188 => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.characteristics(id).types.has_subtype("Dinosaur"))
                .unwrap();
            assert!(stats(g, id) == (4, 4) && kw(g, id, Haste) && kw(g, id, Reach))
        }
        12202 => assert_eq!((ours(BEAR), foe(FOE)), (1, 1)),
        12203 => assert!(artifact(FOE) && has(FOE, Indestructible)),
        12204 => assert_eq!((ex(ANT), field(FOE)), (1, 1)),
        12206 => assert_eq!((tm("Knight"), stats(g, token("Knight"))), (1, (2, 2))),
        12207 => assert_eq!((h, a.graveyard.len(), a.library.len()), (1, 3, 17)),
        12208 => assert!(h == 1 && color(FOE) == vec![Color::W, Color::U]),
        12243 => assert_eq!((a.life, foe("Shock"), cost), (38, 2, 2)),
        12256 => assert_eq!(
            (
                h,
                b.hand.len(),
                a.exile.len(),
                a.graveyard.len(),
                b.graveyard.len(),
                cost
            ),
            (7, 7, 1, 0, 0, 0)
        ),
        12271 => assert_eq!((h, bh("Changeling Outcast")), (1, 1)),
        12272 => assert!(artifact(BEAR) && !g.is_creature(find(g, BEAR))),
        12280 => assert!(
            field(ROCK) == 2
                && g.battlefield
                    .iter()
                    .any(|&id| g.obj(id).token && g.obj(id).card.name == ROCK)
        ),
        12294 => {
            assert!(tapped(FOE) && tapped(FLY));
            let t = next(g);
            assert!(t.obj(find(&t, FOE)).tapped && t.obj(find(&t, FLY)).tapped)
        }
        12304 => assert_eq!(
            (
                ours(ROCK),
                foe(STRIX),
                field("Darksteel Relic"),
                field("Tormod's Crypt")
            ),
            (1, 1, 1, 1)
        ),
        12305 => assert_eq!(
            (ours(BEAR), foe(FOE), field(FLY), field(ROCK)),
            (1, 1, 1, 1)
        ),
        12346 => assert_eq!(pt(FOE), (0, 4)),
        12347 => assert_eq!(a.life, 44),
        12348 => assert!(pt(FOE) == (7, 5) && has(FOE, Trample)),
        12349 => assert_eq!((field("Forest"), cost), (2, 4)),
        12350 => assert_eq!(plus(FOE), 1),
        12351 => assert_eq!(stats(g, token("Pest")), (1, 1)),
        12352 => assert_eq!(b.life, 37),
        12353 => assert_eq!(a.library.len(), 18),
        12354 => assert!(tapped(FOE) && tapped(FLY)),
        12369 | 12372 => assert_eq!(foe(FOE), 1),
        12370 => assert_eq!(b.graveyard.len(), 2),
        12374 => assert!(obj(FOE).controller == A && has(FOE, Haste) && !tapped(FOE)),
        12375 => assert_eq!((h, ours("Eldrazi Devastator")), (2, 1)),
        12394 => assert_eq!(b.life, 38),
        12395 => assert_eq!(a.life, 45),
        12401 => assert_eq!((foe(FOE), b.life, a.exile.len()), (1, 38, 1)),
        12469 => assert_eq!(b.graveyard.len(), 14),
        12496..=12498 => {
            match k {
                12496 => assert_eq!((b.graveyard.len(), b.library.len()), (0, 17)),
                12497 => assert_eq!(a.life, 41),
                _ => assert_eq!((a.library.len(), cost), (19, 6)),
            }
            let mut t = g.clone();
            until(&mut t, |s| s.step == Step::Main2 && settled(s));
            assert_eq!(t.player(A).life, a.life);
        }
        12502..=12504 => assert_eq!(a.life, if k == 12502 { 42 } else { 43 }),
        12514 => assert_eq!(plus(BEAR), 4),
        12515 => assert!(plus(BEAR) == 4 && has(BEAR, Vigilance) && has(BEAR, Trample)),
        12520 | 12521 => assert_eq!(
            (
                ours(BEAR),
                foe(FOE),
                if k == 12520 { hand(FLY) } else { field(FLY) }
            ),
            (1, 1, 1)
        ),
        12526 => assert_eq!((foe("Forest"), life, dmg(FOE)), (1, (39, 39), 1)),
        12527 => assert_eq!((foe(FOE), field(FLY)), (1, 1)),
        12530 => assert_eq!((foe(FOE), a.life), (1, 44)),
        12531 => assert_eq!((bh(FOE), a.life, h), (1, 43, 1)),
        12578 => assert_eq!((foe(FOE), cost), (1, 2)),
        12585 => assert_eq!(pt(BEAR), (4, 4)),
        12598 => assert_eq!(life, (30, 37)),
        12599 => assert_eq!(life, (40, 37)),
        12605 => assert_eq!((bh(FOE), ours(ROCK), cost, h), (1, 1, 2, 1)),
        12666 => {
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == B
                        && g.obj(id).token
                        && kw(g, id, Flying)
                        && stats(g, id) == (4, 4))
                    .count(),
                1
            );
            assert_eq!(
                (
                    ours(BEAR),
                    foe(FOE),
                    tm("Dragon"),
                    stats(g, token("Dragon"))
                ),
                (1, 1, 1, (4, 4))
            )
        }
        12667 => {
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == B
                        && g.obj(id).token
                        && g.characteristics(id).types.has_subtype("Centaur")
                        && stats(g, id) == (3, 3))
                    .count(),
                2
            );
            assert_eq!(
                (
                    ours(STRIX),
                    foe(ROCK),
                    foe(ANT),
                    tm("Centaur"),
                    stats(g, token("Centaur"))
                ),
                (1, 1, 1, 1, (3, 3))
            )
        }
        12670 => {
            assert_eq!(tm("Fractal"), 2);
            let n = a.life - 40;
            assert!(
                n > 0
                    && g.battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).token)
                        .all(|&id| stats(g, id) == (n, n))
            );
        }
        12671 => assert_eq!((stats(g, token("Fractal")), tm("Fractal")), ((2, 2), 1)),
        12674 => assert_eq!((a.graveyard.len(), a.library.len()), (1, 22)),
        12675 => assert_eq!(
            (
                hand(BEAR),
                hand(FLY),
                b.graveyard.len(),
                b.library.len(),
                a.exile.len()
            ),
            (1, 1, 1, 17, 1)
        ),
        _ => unreachable!(),
    }
}
