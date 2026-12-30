//! Resolution checks for modes, combined choices and optional costs.
//! Each branch begins before the action and observes the resulting game.
use super::*;
use mtg_engine::{
    card::{
        CounterKind,
        Keyword::{self, *},
    },
    decision::{Choices, Opt},
    Target::{self, Object as O, Player as P},
    Zone::{self, *},
};
use std::sync::Arc;
#[track_caller]
fn go(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("{p:?} {a:?} {e:?}"));
}
fn done(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
#[track_caller]
fn find(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&i| g.obj(i).controller == p && g.obj(i).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
#[track_caller]
fn moved(g: &Game, i: ObjectId, z: Zone) -> ObjectId {
    let id = g
        .obj(i)
        .moved_to
        .unwrap_or_else(|| panic!("{} did not move to {z:?}", g.obj(i).card.name));
    assert_eq!(g.obj(id).zone, z, "{}", g.obj(i).card.name);
    id
}
fn stats(g: &Game, i: ObjectId) -> (i32, i32) {
    assert!(g.battlefield.contains(&i));
    let v = g.card_view(i);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn has(g: &Game, i: ObjectId, k: Keyword) -> bool {
    assert!(g.battlefield.contains(&i));
    g.card_view(i).keywords.contains(&k)
}
fn counter(g: &Game, i: ObjectId, k: CounterKind) -> i32 {
    g.obj(i).counters.get(&k).copied().unwrap_or(0)
}
#[track_caller]
fn tokens(g: &Game, p: PlayerId, t: &str, c: usize, pt: Option<(i32, i32)>) -> Vec<ObjectId> {
    let found: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| {
            g.obj(i).controller == p && g.obj(i).token && g.characteristics(i).types.has_subtype(t)
        })
        .collect();
    assert_eq!(found.len(), c, "{t}");
    if let Some(pt) = pt {
        for &i in &found {
            assert_eq!(stats(g, i), pt);
        }
    }
    found
}
fn pick(g: &mut Game, mode: usize, t: Option<Target>) {
    let a = match g.pending() {
        Decision::PickOptions {
            purpose: Purpose::TriggerMode,
            options,
            min,
            max,
            ..
        } if min == 2 => {
            assert_eq!(max, 2);
            assert!(options.len() >= 2);
            Action::PickOptions {
                picks: if mode == 2 { vec![0, 2] } else { vec![0, 1] },
            }
        }
        Decision::PickOptions {
            purpose: Purpose::TriggerMode,
            options,
            ..
        } => {
            let index = options
                .iter()
                .position(|o| matches!(o,Opt::Mode(i) if *i==mode))
                .unwrap_or_else(|| panic!("mode {mode} {options:?}"));
            Action::PickOptions { picks: vec![index] }
        }
        Decision::PickTargets {
            options,
            purpose: Purpose::Proliferate,
            ..
        } => Action::PickTargets { targets: options },
        Decision::PickTargets { options, .. } if t.is_some_and(|t| options.contains(&t)) => {
            Action::PickTargets {
                targets: vec![t.unwrap()],
            }
        }
        Decision::PickCards { options, max, .. } if max > 0 => Action::PickCards {
            cards: options.into_iter().take(max).collect(),
        },
        Decision::PickOptions {
            purpose: Purpose::Optional,
            ..
        } => Action::yes(true),
        Decision::PickOptions {
            purpose: Purpose::PayCost,
            player,
            ..
        } => Action::yes(player == A),
        Decision::PickNumber { max, .. } => Action::PickNumber { n: max },
        Decision::Priority { .. } => Action::Pass,
        _ => mtg_engine::scenario::default_answer(g).unwrap().1,
    };
    go(g, a);
}
fn run(g: &mut Game, mode: usize, t: Option<Target>, end: impl Fn(&Game) -> bool) {
    for _ in 0..150 {
        if end(g) {
            return;
        }
        pick(g, mode, t);
    }
    panic!("did not resolve {:?}", g.pending());
}
fn settle(g: &mut Game) {
    run(g, 0, None, done)
}
fn next(g: &mut Game) {
    let turn = g.turn;
    run(g, 0, None, |g| {
        g.turn > turn && g.step == Step::Main1 && done(g)
    })
}
fn modal(
    g: &mut Game,
    id: ObjectId,
    modes: &[usize],
    targets: Vec<Vec<Target>>,
    extra: impl FnOnce(&mut Choices),
) {
    let mut cast = Action::cast(id, vec![]);
    if let Action::Cast { choices: c, .. } = &mut cast {
        c.modes = modes.to_vec();
        c.targets = targets;
        extra(c);
    }
    go(g, cast);
    moved(g, id, Stack);
}
fn one(ts: &[Target]) -> Vec<Vec<Target>> {
    ts.iter().copied().map(|t| vec![t]).collect()
}
fn setup(r: &Value, db: &mut mtg_engine::CardDb, ed: impl FnOnce(&mut Value)) -> Game {
    // Keep branch fixtures independent of cards added for the Unity menu routes.
    let library = ["Forest", "Wind Drake", "Shock", "Memnite", "Plains"].repeat(5);
    let mut f = json!({"name":"modal","start":{"turn":5,"active":0,"phase":"main1"},"players":[
    {"life":40,"library":library},{"life":40,"library":library,"graveyard":["Runeclaw Bear"]}
    ]});
    for p in [0, 1] {
        let own = &mut f["players"][p];
        if p == 0 {
            own["battlefield"] = json!(["Runeclaw Bear", "Memnite", "Universal Automaton"]);
            for _ in 0..3 {
                own["battlefield"].as_array_mut().unwrap().extend(
                    ["Forest", "Island", "Swamp", "Mountain", "Plains", "Wastes"].map(|s| json!(s)),
                );
            }
            own["hand"] = json!([r["name"]]);
            own["graveyard"] = json!(["Walking Corpse", "Shock"]);
        } else {
            own["battlefield"] = json!([
                "Rumbling Baloth",
                "Wind Drake",
                "Memnite",
                "Island",
                "Exploration",
                "Bone Saw"
            ]);
            own["hand"] = json!(["Swamp", "Island", "Fugitive Wizard"]);
        }
    }
    ed(&mut f);
    mtg_engine::scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap()
}
fn add(f: &mut Value, p: usize, z: &str, n: &str) {
    f["players"][p][z].as_array_mut().unwrap().push(json!(n));
}
pub(super) fn check(_g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let n = r["name"].as_str().unwrap();
    let base = setup(r, db, |f| match n {
        "Felidar Retreat" => add(f, 0, "hand", "Swamp"),
        "Oracle of Tragedy" => {
            add(f, 0, "graveyard", "Hill Giant");
            add(f, 0, "graveyard", "Lightning Bolt");
        }
        "Grenzo, Havoc Raiser" => {
            f["players"][1]["library"] = json!(["Wind Drake", "Island", "Forest"]);
        }
        "Hivespine Wolverine" => add(f, 0, "hand", "Raise the Alarm"),
        "Monument to Endurance" => {
            add(f, 0, "hand", "Tormenting Voice");
            add(f, 0, "hand", "Island");
        }
        "Gorbag of Minas Morgul" => add(f, 0, "battlefield", "Goblin Piker"),
        "Abiding Grace" => add(f, 0, "graveyard", "Fugitive Wizard"),
        "Ravager Wurm" => add(f, 1, "battlefield", "Evolving Wilds"),
        "Disciple of the Ring" => {
            add(f, 1, "battlefield", "Mountain");
            add(f, 1, "hand", "Shock");
        }
        "Kairi, the Swirling Sky" | "Kura, the Boundless Sky" => add(f, 0, "hand", "Wrath of God"),
        "Silumgar's Command" => add(f, 1, "battlefield", "Jace, Memory Adept"),
        "Open the Omenpaths" => {
            add(f, 0, "hand", "Divination");
            add(f, 0, "hand", "Pacifism");
        }
        "Piety Charm" => add(f, 0, "hand", "Pacifism"),
        "Choose Your Weapon" | "Chaos Charm" => add(f, 1, "battlefield", "Wall of Wood"),
        "Consuming Sinkhole" => add(f, 1, "battlefield", "Dryad Arbor"),
        "Fever Charm" => add(f, 1, "battlefield", "Fugitive Wizard"),
        "Obscura Charm" => add(f, 0, "graveyard", "Watchwolf"),
        "Selesnya Charm" => add(f, 1, "battlefield", "Colossal Dreadmaw"),
        "Test of Identity" | "Rankle's Prank" | "Riveteers Confluence" => {
            add(f, 0, "hand", "Swamp")
        }
        "Tooth and Nail" => add(f, 0, "hand", "Hill Giant"),
        "Witherbloom Command" => add(f, 0, "graveyard", "Swamp"),
        "Promise of Power" => {
            add(f, 0, "hand", "Swamp");
            add(f, 0, "hand", "Forest");
        }
        "Auditore Ambush" => add(f, 0, "graveyard", "Ezio, Blade of Vengeance"),
        "Archenemy's Charm" => add(f, 0, "graveyard", "Hill Giant"),
        _ => {}
    });
    let card = base.player(A).hand[0];
    assert_eq!(base.obj(card).card.name, n);
    let a = find(&base, A, "Runeclaw Bear");
    let x = find(&base, A, "Universal Automaton");
    let m = find(&base, A, "Memnite");
    let b = find(&base, B, "Rumbling Baloth");
    let y = find(&base, B, "Wind Drake");
    let h = find(&base, B, "Memnite");
    let e = find(&base, B, "Exploration");
    let art = find(&base, B, "Bone Saw");
    let land = find(&base, B, "Island");
    let dead = base.player(A).graveyard[0];
    let shock = base.player(A).graveyard[1];
    let play = |modes: &[usize], t: &[Target]| {
        let mut g = base.clone();
        modal(&mut g, card, modes, one(t), |_| {});
        settle(&mut g);
        g
    };
    let both = |t: &[Target]| {
        let mut g = base.clone();
        modal(&mut g, card, &[0, 1], one(t), |c| c.optional_costs.push(0));
        settle(&mut g);
        g
    };
    let mut g;
    let enter = |mode: usize, t: Option<Target>| {
        let mut g = base.clone();
        go(&mut g, Action::cast(card, vec![]));
        run(&mut g, mode, t, done);
        let id = find(&g, A, n);
        (g, id)
    };
    match n {
        "Abiding Grace" => {
            let (start, _) = enter(0, None);
            g = start.clone();
            end(&mut g, 0, None);
            assert_eq!(g.player(A).life, 41);
            let wiz = start.player(A).graveyard[2];
            g = start;
            end(&mut g, 1, Some(O(wiz)));
            moved(&g, wiz, Battlefield);
        }
        "Abzan Charm" => {
            g = play(&[0], &[O(b)]);
            moved(&g, b, Exile);
            g = play(&[1], &[]);
            assert_eq!((g.player(A).hand.len(), g.player(A).life), (2, 38));
            g = play(&[2], &[O(a)]);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
            g = base.clone();
            modal(&mut g, card, &[2], vec![vec![O(x), O(a)]], |_| {});
            settle(&mut g);
            for i in [x, a] {
                assert_eq!(counter(&g, i, CounterKind::P1P1), 1);
            }
        }
        "Aerith Rescue Mission" => {
            g = play(&[0], &[]);
            tokens(&g, A, "Hero", 3, Some((1, 1)));
            g = base.clone();
            modal(&mut g, card, &[1], vec![vec![O(b), O(y), O(h)]], |_| {});
            settle(&mut g);
            assert!([b, y, h].iter().all(|&i| g.obj(i).tapped));
            assert_eq!(
                [b, y, h]
                    .iter()
                    .map(|&i| counter(&g, i, CounterKind::Named("STUN".into())))
                    .sum::<i32>(),
                1
            );
        }
        "Archenemy's Charm" => {
            g = play(&[0], &[O(b)]);
            moved(&g, b, Exile);
            g = base.clone();
            let dead2 = base.player(A).graveyard[2];
            modal(&mut g, card, &[1], vec![vec![O(dead), O(dead2)]], |_| {});
            settle(&mut g);
            moved(&g, dead, Hand);
            moved(&g, dead2, Hand);
            g = play(&[2], &[O(a)]);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
            assert!(has(&g, a, Lifelink));
            next(&mut g);
            assert!(!has(&g, a, Lifelink));
        }
        "Artistic Process" => {
            g = play(&[0], &[O(b)]);
            moved(&g, b, Graveyard);
            g = play(&[1], &[]);
            assert_eq!(g.obj(b).damage, 2);
            for id in [h, y] {
                moved(&g, id, Graveyard);
            }
            assert_eq!(g.obj(a).damage, 0);
            g = play(&[2], &[]);
            let id = tokens(&g, A, "Elemental", 1, Some((3, 3)))[0];
            assert!(has(&g, id, Flying) && has(&g, id, Haste));
            next(&mut g);
            assert!(!has(&g, id, Haste));
        }
        "Auditore Ambush" => {
            g = play(&[0], &[O(y)]);
            moved(&g, y, Hand);
            for modes in [vec![1], vec![0, 1]] {
                let mut t = vec![P(A)];
                if modes.len() == 2 {
                    t.insert(0, O(y));
                }
                g = play(&modes, &t);
                moved(&g, base.player(A).graveyard[2], Hand);
                if modes.len() == 2 {
                    moved(&g, y, Hand);
                }
            }
        }
        "Auntie's Sentence" => {
            g = play(&[0], &[P(B)]);
            moved(&g, base.player(B).hand[2], Graveyard);
            assert_eq!(g.player(B).hand.len(), 2);
            g = play(&[1], &[O(b)]);
            assert_eq!(stats(&g, b), (2, 2));
            next(&mut g);
            assert_eq!(stats(&g, b), (4, 4));
        }
        "Bant Charm" => {
            g = play(&[0], &[O(art)]);
            moved(&g, art, Graveyard);
            g = play(&[1], &[O(b)]);
            let bottom = moved(&g, b, Library);
            assert_eq!(g.player(B).library[0], bottom);
            g = respond(r, db, "Shock", &[2], &[]);
            assert_eq!(g.player(A).life, 40);
        }
        "Barbed Lightning" => {
            g = play(&[0], &[O(b)]);
            assert_eq!(g.obj(b).damage, 3);
            assert_eq!(g.player(B).life, 40);
            g = play(&[1], &[P(B)]);
            assert_eq!(g.player(B).life, 37);
            g = both(&[O(b), P(B)]);
            assert_eq!((g.obj(b).damage, g.player(B).life), (3, 37));
        }
        "Betrayal of Flesh" => {
            g = play(&[0], &[O(b)]);
            moved(&g, b, Graveyard);
            g = play(&[1], &[O(dead)]);
            moved(&g, dead, Battlefield);
            g = base.clone();
            let lands: Vec<_> = base
                .battlefield
                .iter()
                .copied()
                .filter(|&i| base.obj(i).card.name == "Forest")
                .collect();
            modal(&mut g, card, &[0, 1], one(&[O(b), O(dead)]), |c| {
                c.optional_costs.push(0);
                c.sacrifice = lands.clone();
            });
            for id in lands {
                moved(&g, id, Graveyard);
            }
            settle(&mut g);
            moved(&g, b, Graveyard);
            moved(&g, dead, Battlefield);
        }
        "Blizzard Specter" => {
            let (mut start, id) = enter(0, None);
            next(&mut start);
            next(&mut start);
            for mode in [0, 1] {
                g = start.clone();
                swing(&mut g, id);
                combat(&mut g, mode, None);
                assert_eq!(g.player(B).life, 38);
                if mode == 0 {
                    assert_eq!(g.player(B).hand.len(), start.player(B).hand.len() + 1);
                    assert_eq!(g.battlefield.len() + 1, start.battlefield.len());
                } else {
                    assert_eq!(g.player(B).hand.len() + 1, start.player(B).hand.len());
                    assert_eq!(
                        g.player(B).graveyard.len(),
                        start.player(B).graveyard.len() + 1
                    );
                }
            }
        }
        "Bow of Nylea" => {
            let (start, id) = enter(0, None);
            for (i, ts) in [vec![O(a)], vec![O(y)], vec![], vec![]]
                .into_iter()
                .enumerate()
            {
                g = start.clone();
                activate(&mut g, id, i, &ts, |c| {
                    if i == 3 {
                        c.targets = vec![vec![O(dead), O(shock)]]
                    }
                });
                settle(&mut g);
                assert!(g.obj(id).tapped);
                match i {
                    0 => assert_eq!(counter(&g, a, CounterKind::P1P1), 1),
                    1 => {
                        moved(&g, y, Graveyard);
                    }
                    2 => assert_eq!(g.player(A).life, 43),
                    _ => {
                        for i in [dead, shock] {
                            let ret = moved(&g, i, Library);
                            assert!(g.player(A).library[..2].contains(&ret));
                        }
                    }
                }
            }
            g = start;
            assert!(!has(&g, a, Deathtouch));
            swing(&mut g, a);
            assert!(has(&g, a, Deathtouch) && !has(&g, x, Deathtouch));
        }
        "Break Down the Door" => {
            g = play(&[0], &[O(art)]);
            moved(&g, art, Exile);
            g = play(&[1], &[O(e)]);
            moved(&g, e, Exile);
            g = play(&[2], &[]);
            manifest(&base, &g);
        }
        "Breya, Etherium Shaper" => {
            let (start, id) = enter(0, None);
            let arts = tokens(&start, A, "Thopter", 2, Some((1, 1)));
            assert!(arts.iter().all(|&i| has(&start, i, Flying)));
            for (mode, ts) in [vec![P(B)], vec![O(b)], vec![]].into_iter().enumerate() {
                g = start.clone();
                activate(&mut g, id, mode, &ts, |c| c.sacrifice = arts.clone());
                assert!(arts.iter().all(|i| !g.battlefield.contains(i)));
                settle(&mut g);
                match mode {
                    0 => assert_eq!(g.player(B).life, 37),
                    1 => {
                        moved(&g, b, Graveyard);
                    }
                    _ => assert_eq!(g.player(A).life, 45),
                }
            }
        }
        "Brigid's Command" => {
            g = play(&[0, 1], &[O(x), P(B)]);
            copied(&g);
            tokens(&g, B, "Kithkin", 1, Some((1, 1)));
            g = play(&[2, 3], &[O(a), O(a), O(b)]);
            assert_eq!(stats(&g, a), (5, 5));
            assert_eq!(g.obj(a).damage, 4);
            moved(&g, b, Graveyard);
        }
        "Buccaneer's Bravado" => {
            g = play(&[0], &[O(a)]);
            assert!(has(&g, a, FirstStrike));
            assert_eq!(stats(&g, a), (3, 3));
            next(&mut g);
            assert!(!has(&g, a, FirstStrike));
            g = play(&[1], &[O(x)]);
            assert!(has(&g, x, DoubleStrike));
            assert_eq!(stats(&g, x), (2, 2));
            next(&mut g);
            assert_eq!(stats(&g, x), (1, 1));
            assert!(!has(&g, x, DoubleStrike));
        }
        "Caesar, Legion's Emperor" => {
            let (start, id) = enter(0, None);
            for mode in [0, 2] {
                g = start.clone();
                swing(&mut g, a);
                run(&mut g, mode, Some(P(B)), done);
                assert!(g.battlefield.contains(&id));
                assert_eq!(g.player(A).life, if mode == 0 { 39 } else { 40 });
                assert_eq!(g.player(A).hand.len(), usize::from(mode == 0));
                assert_eq!(g.player(B).life, if mode == 2 { 38 } else { 40 });
                assert_eq!(
                    [a, x, m]
                        .into_iter()
                        .filter(|i| !g.battlefield.contains(i))
                        .count(),
                    1
                );
                let soldiers = tokens(&g, A, "Soldier", 2, Some((1, 1)));
                for i in soldiers {
                    assert!(g.obj(i).tapped && has(&g, i, Haste));
                    assert!(g.combat.as_ref().unwrap().attackers.contains(&(i, P(B))));
                }
            }
        }
        "Cankerbloom" => {
            let (start, id) = enter(0, None);
            for mode in 0..3 {
                g = start.clone();
                seed(&mut g, a, 1);
                let ts = if mode == 2 {
                    vec![]
                } else {
                    vec![O([art, e][mode])]
                };
                activate(&mut g, id, mode, &ts, |_| {});
                moved(&g, id, Graveyard);
                settle(&mut g);
                if mode == 2 {
                    assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
                } else {
                    moved(&g, [art, e][mode], Graveyard);
                }
            }
        }
        "Chaos Charm" => {
            let wall = find(&base, B, "Wall of Wood");
            g = play(&[0], &[O(wall)]);
            moved(&g, wall, Graveyard);
            g = play(&[1], &[O(b)]);
            assert_eq!(g.obj(b).damage, 1);
            g = play(&[2], &[O(a)]);
            assert!(has(&g, a, Haste));
            next(&mut g);
            assert!(!has(&g, a, Haste));
        }
        "Choose Your Weapon" => {
            g = play(&[0], &[O(b)]);
            assert_eq!(stats(&g, b), (8, 8));
            next(&mut g);
            assert_eq!(stats(&g, b), (4, 4));
            g = play(&[1], &[O(y)]);
            moved(&g, y, Graveyard);
        }
        "Constable Odo" => {
            let (g, _) = enter(0, Some(O(y)));
            assert!(g.obj(y).tapped);
            assert_eq!(counter(&g, y, CounterKind::Named("STUN".into())), 2);
            let (g, _) = enter(1, None);
            tokens(&g, A, "Clue", 2, None);
        }
        "Consuming Sinkhole" => {
            let arbor = find(&base, B, "Dryad Arbor");
            g = play(&[0], &[O(arbor)]);
            moved(&g, arbor, Exile);
            g = play(&[1], &[P(B)]);
            assert_eq!(g.player(B).life, 36);
        }
        "Dawn Charm" => {
            g = play(&[0], &[]);
            swing(&mut g, a);
            combat(&mut g, 0, None);
            assert_eq!(g.player(B).life, 40);
            g = play(&[1], &[O(a)]);
            lethal(&mut g, db, a);
            assert!(g.battlefield.contains(&a) && g.obj(a).tapped && g.obj(a).damage == 0);
            g = respond(r, db, "Shock", &[2], &[]);
            assert_eq!(g.player(A).life, 40);
        }
        "Deadly Plot" => {
            g = play(&[0], &[O(b)]);
            moved(&g, b, Graveyard);
            g = play(&[1], &[O(dead)]);
            let id = moved(&g, dead, Battlefield);
            assert!(g.obj(id).tapped);
        }
        "Dimir Charm" => {
            g = respond(r, db, "Divination", &[0], &[]);
            assert_eq!(g.player(B).hand.len(), 0);
            assert_eq!(g.player(B).library.len(), 25);
            g = play(&[1], &[O(y)]);
            moved(&g, y, Graveyard);
            g = play(&[2], &[P(B)]);
            assert_eq!(g.player(B).library.len(), 23);
            assert_eq!(g.player(B).graveyard.len(), 3);
        }
        "Disciple of the Ring" => {
            let (start, id) = enter(0, None);
            for mode in 0..4 {
                g = start.clone();
                let ts = match mode {
                    0 => {
                        go(&mut g, Action::Pass);
                        let spell = g.player(B).hand[3];
                        go(&mut g, Action::cast(spell, vec![P(A)]));
                        run(&mut g, 0, None, |g| g.pending().player() == Some(A));
                        vec![O(moved(&g, spell, Stack))]
                    }
                    1 => vec![],
                    2 => vec![O(y)],
                    _ => {
                        Arc::make_mut(&mut g.objects[y.0 as usize]).tapped = true;
                        g.refresh();
                        vec![O(y)]
                    }
                };
                activate(&mut g, id, mode, &ts, |c| c.cost_picks = vec![vec![shock]]);
                moved(&g, shock, Exile);
                settle(&mut g);
                match mode {
                    0 => assert_eq!(g.player(A).life, 40),
                    1 => assert_eq!(stats(&g, id), (4, 5)),
                    _ => assert_eq!(g.obj(y).tapped, mode == 2),
                }
            }
        }
        "Doctor Spectrum" => {
            let (g, _) = enter(0, None);
            let id = tokens(&g, A, "Wall", 1, Some((0, 4)))[0];
            assert!(has(&g, id, Defender));
            let (g, id) = enter(1, None);
            assert_eq!(counter(&g, x, CounterKind::P1P1), 1);
            assert_eq!(counter(&g, id, CounterKind::P1P1), 0);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 0);
            let (g, _) = enter(2, Some(O(e)));
            moved(&g, e, Graveyard);
        }
        "Eldrazi Confluence" => {
            g = play(&[0, 1, 2], &[O(b), O(y)]);
            assert_eq!(stats(&g, b), (7, 1));
            let ex = g.obj(y).moved_to.unwrap();
            let new = moved(&g, ex, Battlefield);
            assert!(g.obj(new).tapped);
            tokens(&g, A, "Scion", 1, Some((1, 1)));
            g = play(&[2, 2, 2], &[]);
            tokens(&g, A, "Scion", 3, Some((1, 1)));
        }
        "Encounter the Unknown" => {
            g = play(&[0], &[]);
            let ids: Vec<_> = base
                .player(A)
                .library
                .iter()
                .rev()
                .take(2)
                .map(|&i| moved(&g, i, Exile))
                .collect();
            assert!(ids
                .iter()
                .all(|&id| !g.legal_actions_of_card(A, id).is_empty()));
            next(&mut g);
            next(&mut g);
            assert!(ids
                .iter()
                .all(|&id| !g.legal_actions_of_card(A, id).is_empty()));
            next(&mut g);
            next(&mut g);
            assert!(ids
                .iter()
                .all(|&id| g.legal_actions_of_card(A, id).is_empty()));
            g = play(&[1], &[]);
            assert_eq!((g.player(A).life, g.player(B).life), (38, 38));
            moved(&g, a, Graveyard);
            moved(&g, y, Graveyard);
            assert_eq!(g.obj(b).damage, 2);
        }
        "Extract the Truth" => {
            g = play(&[0], &[P(B)]);
            moved(&g, base.player(B).hand[2], Graveyard);
            assert_eq!(g.player(B).hand.len(), 2);
            g = play(&[1], &[P(B)]);
            moved(&g, e, Graveyard);
        }
        "Family Reunion" => {
            g = play(&[0], &[]);
            assert_eq!(
                (stats(&g, a), stats(&g, m), stats(&g, h)),
                ((3, 3), (2, 2), (1, 1))
            );
            next(&mut g);
            assert_eq!(stats(&g, a), (2, 2));
            g = play(&[1], &[]);
            assert!(has(&g, a, Hexproof) && has(&g, x, Hexproof) && !has(&g, y, Hexproof));
            next(&mut g);
            assert!(!has(&g, a, Hexproof));
        }
        "Federation Field Medic" => {
            let (g, _) = enter(0, Some(O(a)));
            assert!(has(&g, a, Vigilance));
            assert_eq!(counter(&g, a, CounterKind::P1P1), 1);
            let (g, _) = enter(1, None);
            assert!(g.player(A).hand.is_empty());
            let mut edge = base.clone();
            seed(&mut edge, a, 1);
            go(&mut edge, Action::cast(card, vec![]));
            run(&mut edge, 1, None, done);
            assert_eq!(edge.player(A).hand.len(), 1);
        }
        "Felidar Retreat" => {
            let (start, _) = enter(0, None);
            for mode in 0..2 {
                g = start.clone();
                let l = g.player(A).hand[0];
                go(
                    &mut g,
                    Action::PlayLand {
                        card: l,
                        back: false,
                    },
                );
                run(&mut g, mode, None, done);
                if mode == 0 {
                    let id = tokens(&g, A, "Cat", 1, Some((2, 2)))[0];
                    assert!(g.characteristics(id).types.has_subtype("Beast"));
                } else {
                    for i in [a, m, x] {
                        assert_eq!(counter(&g, i, CounterKind::P1P1), 1);
                        assert!(has(&g, i, Vigilance));
                    }
                    assert!(!has(&g, b, Vigilance));
                    next(&mut g);
                    assert!(!has(&g, a, Vigilance));
                }
            }
        }
        "Fever Charm" => {
            g = play(&[0], &[O(a)]);
            assert!(has(&g, a, Haste));
            g = play(&[1], &[O(a)]);
            assert_eq!(stats(&g, a), (4, 2));
            next(&mut g);
            assert_eq!(stats(&g, a), (2, 2));
            let wiz = find(&base, B, "Fugitive Wizard");
            g = play(&[2], &[O(wiz)]);
            moved(&g, wiz, Graveyard);
        }
        "Flourishing Strike" => {
            g = play(&[0], &[O(y)]);
            moved(&g, y, Graveyard);
            g = play(&[1], &[O(a)]);
            assert_eq!(stats(&g, a), (5, 5));
            next(&mut g);
            assert_eq!(stats(&g, a), (2, 2));
            g = both(&[O(y), O(a)]);
            moved(&g, y, Graveyard);
            assert_eq!(stats(&g, a), (5, 5));
        }
        "Gala Greeters" => {
            let (mut g, id) = enter(0, None);
            for i in 0..4 {
                let cast = extra(&mut g, m);
                go(&mut g, Action::cast(cast, vec![]));
                run(&mut g, i, None, done);
            }
            assert_eq!(counter(&g, id, CounterKind::P1P1), 1);
            let token = tokens(&g, A, "Treasure", 1, None)[0];
            assert!(g.obj(token).tapped);
            assert_eq!(g.player(A).life, 42);
            next(&mut g);
            next(&mut g);
            let cast = extra(&mut g, m);
            go(&mut g, Action::cast(cast, vec![]));
            run(&mut g, 0, None, done);
            assert_eq!(counter(&g, id, CounterKind::P1P1), 2);
        }
        "Galadriel, Light of Valinor" => {
            let (mut g, id) = enter(0, None);
            for i in 0..3 {
                let cast = extra(&mut g, m);
                go(&mut g, Action::cast(cast, vec![]));
                if i == 2 {
                    run(&mut g, i, None, |g| {
                        matches!(
                            g.pending(),
                            Decision::Arrange {
                                purpose: Purpose::Scry,
                                ..
                            }
                        )
                    });
                    assert!(matches!(g.pending(),Decision::Arrange{cards,..}if cards.len()==2));
                }
                run(&mut g, i, None, done);
                if i == 0 {
                    assert_eq!(g.player(A).pool.counts()[4], 3);
                }
            }
            for id in [id, a, m, x] {
                assert_eq!(counter(&g, id, CounterKind::P1P1), 1);
            }
            assert_eq!(counter(&g, b, CounterKind::P1P1), 0);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Giantfall" => {
            g = play(&[0], &[O(a), O(b)]);
            assert_eq!((g.obj(a).damage, g.obj(b).damage), (0, 2));
            g = play(&[1], &[O(art)]);
            moved(&g, art, Graveyard);
        }
        "Gnostro, Voice of the Crags" => {
            let (mut start, id) = enter(0, None);
            next(&mut start);
            next(&mut start);
            for _ in 0..2 {
                let spell = extra(&mut start, m);
                go(&mut start, Action::cast(spell, vec![]));
                settle(&mut start);
            }
            for i in 0..3 {
                g = start.clone();
                let t = if i == 1 { vec![O(b)] } else { vec![] };
                activate(&mut g, id, i, &t, |_| {});
                assert!(g.obj(id).tapped);
                if i == 0 {
                    run(&mut g, 0, None, |g| {
                        matches!(
                            g.pending(),
                            Decision::Arrange {
                                purpose: Purpose::Scry,
                                ..
                            }
                        )
                    });
                    assert!(matches!(g.pending(),Decision::Arrange{cards,..}if cards.len()==2));
                }
                settle(&mut g);
                match i {
                    1 => assert_eq!(g.obj(b).damage, 2),
                    2 => assert_eq!(g.player(A).life, 42),
                    _ => (),
                }
            }
        }
        "Golgari Charm" => {
            g = play(&[0], &[]);
            assert_eq!(stats(&g, a), (1, 1));
            assert_eq!(stats(&g, b), (3, 3));
            moved(&g, h, Graveyard);
            g = play(&[1], &[O(e)]);
            moved(&g, e, Graveyard);
            g = play(&[2], &[]);
            for id in [a, m] {
                lethal(&mut g, db, id);
                assert!(g.battlefield.contains(&id) && g.obj(id).tapped && g.obj(id).damage == 0);
            }
            lethal(&mut g, db, y);
            moved(&g, y, Graveyard);
        }
        "Gorbag of Minas Morgul" => {
            let (start, _) = enter(0, None);
            let x = find(&start, A, "Goblin Piker");
            for mode in 0..2 {
                g = start.clone();
                swing(&mut g, x);
                combat(&mut g, mode, None);
                moved(&g, x, Graveyard);
                if mode == 0 {
                    assert_eq!(g.player(A).hand.len(), 1);
                } else {
                    tokens(&g, A, "Treasure", 1, None);
                }
            }
            g = start;
            swing(&mut g, x);
            run(&mut g, 0, None, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            go(&mut g, Action::DeclareBlockers { blocks: vec![] });
            run(&mut g, 0, None, |g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::Optional,
                        ..
                    }
                )
            });
            go(&mut g, Action::yes(false));
            combat(&mut g, 0, None);
            assert!(g.battlefield.contains(&x));
            assert!(g.player(A).hand.is_empty());
            tokens(&g, A, "Treasure", 0, None);
        }
        "Gravedig" => {
            g = play(&[0], &[P(B)]);
            tokens(&g, B, "Zombie", 1, Some((2, 2)));
            g = play(&[1], &[O(dead)]);
            moved(&g, dead, Hand);
            g = both(&[P(A), O(dead)]);
            tokens(&g, A, "Zombie", 1, Some((2, 2)));
            moved(&g, dead, Hand);
        }
        "Grenzo, Havoc Raiser" => {
            let (start, _) = enter(0, None);
            g = start.clone();
            swing(&mut g, a);
            combat(&mut g, 1, None);
            let ex = g.player(B).exile[0];
            assert_eq!(g.obj(ex).card.name, "Wind Drake");
            assert!(!g.legal_actions_of_card(A, ex).is_empty());
            g = start;
            swing(&mut g, a);
            combat(&mut g, 0, Some(O(b)));
            run(&mut g, 0, None, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            go(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(b, P(A))],
                },
            );
        }
        "Hearth Charm" => {
            g = play(&[0], &[O(h)]);
            moved(&g, h, Graveyard);
            g = base.clone();
            swing(&mut g, a);
            modal(&mut g, card, &[1], vec![], |_| {});
            settle(&mut g);
            assert_eq!((stats(&g, a), stats(&g, x)), ((3, 2), (1, 1)));
            combat(&mut g, 0, None);
            assert_eq!(g.player(B).life, 37);
            g = play(&[2], &[O(a)]);
            assert!(base.can_block(b, a));
            assert!(!g.can_block(b, a));
        }
        "Heartless Act" => {
            g = play(&[0], &[O(b)]);
            moved(&g, b, Graveyard);
            g = base.clone();
            Arc::make_mut(&mut g.objects[b.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 4);
            g.refresh();
            let mut invalid = g.clone();
            let mut cast = Action::cast(card, vec![O(b)]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.modes = vec![0];
            }
            assert!(invalid.submit(A, cast).is_err());
            modal(&mut g, card, &[1], one(&[O(b)]), |_| {});
            settle(&mut g);
            assert_eq!(counter(&g, b, CounterKind::P1P1), 1);
        }
        "Hivespine Wolverine" => {
            let (g, _) = enter(0, Some(O(a)));
            assert_eq!(counter(&g, a, CounterKind::P1P1), 1);
            moved(&enter(2, Some(O(art))).0, art, Graveyard);
            let mut g = base.clone();
            let spell = base.player(A).hand[1];
            go(&mut g, Action::cast(spell, vec![]));
            settle(&mut g);
            let t = tokens(&g, A, "Soldier", 2, Some((1, 1)))[0];
            go(&mut g, Action::cast(card, vec![]));
            run(&mut g, 1, Some(O(t)), done);
            assert!(!g.battlefield.contains(&t));
            assert_eq!(g.obj(find(&g, A, n)).damage, 1);
        }
        "Insidious Fungus" => {
            let (start, id) = enter(0, None);
            for mode in 0..3 {
                g = start.clone();
                let ts = if mode == 2 {
                    vec![]
                } else {
                    vec![O([art, e][mode])]
                };
                activate(&mut g, id, mode, &ts, |_| {});
                moved(&g, id, Graveyard);
                settle(&mut g);
                if mode == 2 {
                    assert_eq!(g.player(A).library.len(), 24);
                    new_land(&base, &g, true, 1);
                } else {
                    moved(&g, [art, e][mode], Graveyard);
                }
            }
        }
        "Insidious Will" => {
            for (i, life) in [(0, (40, 40)), (1, (40, 38)), (2, (38, 38))] {
                g = respond(r, db, "Shock", &[i], &[]);
                assert_eq!((g.player(A).life, g.player(B).life), life, "mode {i}");
            }
        }
        "Kairi, the Swirling Sky" => {
            let (start, id) = enter(0, None);
            for mode in 0..2 {
                g = start.clone();
                let wrath = g.player(A).hand[0];
                go(&mut g, Action::cast(wrath, vec![]));
                run(&mut g, mode, Some(O(art)), done);
                moved(&g, id, Graveyard);
                if mode == 0 {
                    moved(&g, art, Hand);
                } else {
                    assert_eq!(g.player(A).library.len(), 19);
                    assert_eq!(g.player(A).hand.len(), 2);
                    assert!(g
                        .player(A)
                        .hand
                        .iter()
                        .all(|&i| matches!(&*g.obj(i).card.name, "Shock" | "Wrath of God")));
                }
            }
        }
        "Kill! Maim! Burn!" => {
            g = play(&[0, 1, 2], &[O(art), O(y), P(B)]);
            moved(&g, art, Graveyard);
            moved(&g, y, Graveyard);
            assert_eq!(g.player(B).life, 37);
            g = play(&[2], &[P(B)]);
            assert_eq!(g.player(B).life, 37);
            assert!(g.battlefield.contains(&art) && g.battlefield.contains(&y));
        }
        "Kimoyo Beads" => {
            let (start, id) = enter(0, None);
            g = start;
            end(&mut g, 0, None);
            assert_eq!(g.player(A).hand.len(), 1);
            next(&mut g);
            next(&mut g);
            end(&mut g, 1, None);
            tokens(&g, A, "Soldier", 2, Some((1, 1)));
            next(&mut g);
            next(&mut g);
            end(&mut g, 2, None);
            assert_eq!(g.player(A).life, 43);
            assert_ne!(id, find(&g, A, n));
        }
        "Kogla and Yidaro" => {
            let (mut g, id) = enter(0, None);
            assert!(has(&g, id, Haste) && has(&g, id, Trample));
            next(&mut g);
            assert!(!has(&g, id, Haste) && !has(&g, id, Trample));
            let (g, id) = enter(1, Some(O(b)));
            assert_eq!(g.obj(id).damage, 4);
            moved(&g, b, Graveyard);
            let mut g = base.clone();
            go(
                &mut g,
                Action::Activate {
                    source: card,
                    index: 0,
                    choices: Choices::targets(one(&[O(art)])),
                },
            );
            settle(&mut g);
            moved(&g, art, Graveyard);
            assert_eq!(g.player(A).hand.len(), 1);
            assert!(g
                .player(A)
                .library
                .iter()
                .chain(g.player(A).hand.iter())
                .any(|&i| g.obj(i).card.name == n));
        }
        "Konstrari Charm" => {
            g = play(&[0], &[O(y)]);
            moved(&g, y, Graveyard);
            g = play(&[1], &[O(a)]);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
            assert!(has(&g, a, Trample));
            next(&mut g);
            assert!(!has(&g, a, Trample));
            g = play(&[2], &[]);
            assert_eq!(g.player(A).pool.total(), 3);
        }
        "Kura, the Boundless Sky" => {
            let (start, id) = enter(0, None);
            for mode in 0..2 {
                g = start.clone();
                let wrath = g.player(A).hand[0];
                go(&mut g, Action::cast(wrath, vec![]));
                run(&mut g, mode, None, done);
                moved(&g, id, Graveyard);
                if mode == 0 {
                    assert_eq!(g.player(A).hand.len(), 3);
                    assert!(g
                        .player(A)
                        .hand
                        .iter()
                        .all(|&i| matches!(&*g.obj(i).card.name, "Plains" | "Forest")));
                } else {
                    tokens(&g, A, "Spirit", 1, Some((18, 18)));
                }
            }
        }
        "Lita, Little Orphan Amphibian" => {
            let (mut g, id) = enter(0, None);
            for i in 0..3 {
                let cast = extra(&mut g, m);
                go(&mut g, Action::cast(cast, vec![]));
                if i == 2 {
                    run(&mut g, i, None, |g| {
                        matches!(
                            g.pending(),
                            Decision::Arrange {
                                purpose: Purpose::Scry,
                                ..
                            }
                        )
                    });
                    assert!(matches!(g.pending(),Decision::Arrange{cards,..}if cards.len()==1));
                }
                run(&mut g, i, None, done);
            }
            assert_eq!(counter(&g, id, CounterKind::P1P1), 1);
            tokens(&g, A, "Food", 1, None);
        }
        "Lorehold Command" => {
            g = play(&[0, 1], &[]);
            let t = tokens(&g, A, "Spirit", 1, Some((4, 2)))[0];
            for i in [a, t] {
                assert!(has(&g, i, Indestructible) && has(&g, i, Haste));
            }
            assert!(!has(&g, y, Haste));
            next(&mut g);
            assert!(!has(&g, a, Haste));
            assert_eq!(stats(&g, t), (3, 2));
            g = play(&[2, 3], &[P(B), P(A)]);
            assert_eq!(
                (g.player(A).life, g.player(B).life, g.player(A).hand.len()),
                (43, 37, 2)
            );
            assert_eq!(g.battlefield.len() + 1, base.battlefield.len());
            assert_eq!(g.player(A).graveyard.len(), 4);
        }
        "Markov Retribution" => {
            g = play(&[0], &[]);
            assert_eq!(stats(&g, a), (3, 2));
            assert_eq!(stats(&g, b), (4, 4));
            g = play(&[1], &[O(x), O(b)]);
            assert_eq!(g.obj(b).damage, 1);
            g = play(&[0, 1], &[O(x), O(b)]);
            assert_eq!(g.obj(b).damage, 2);
            assert_eq!(stats(&g, x), (2, 1));
        }
        "Moment of Reckoning" => {
            g = play(&[0, 0, 1], &[O(art), O(y), O(dead)]);
            moved(&g, art, Graveyard);
            moved(&g, y, Graveyard);
            moved(&g, dead, Battlefield);
        }
        "Monument to Endurance" => {
            let (start, _) = enter(0, None);
            for i in 0..3 {
                g = start.clone();
                let mut cast = Action::cast(g.player(A).hand[0], vec![]);
                if let Action::Cast { choices, .. } = &mut cast {
                    choices.discard.push(g.player(A).hand[1]);
                }
                go(&mut g, cast);
                run(&mut g, i, None, done);
                assert_eq!(g.player(A).hand.len(), if i == 0 { 3 } else { 2 });
                assert_eq!(g.player(B).life, if i == 2 { 37 } else { 40 });
                tokens(&g, A, "Treasure", usize::from(i == 1), None);
            }
        }
        "More of That Strange Oil..." => {
            g = base.clone();
            Arc::make_mut(&mut g.objects[a.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
            g.refresh();
            modal(&mut g, card, &[0], vec![], |_| {});
            settle(&mut g);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
            assert_eq!(g.player(A).hand.len(), 1);
            g = respond(r, db, "Runeclaw Bear", &[1], &[]);
            assert!(g
                .battlefield
                .iter()
                .all(|&i| g.obj(i).controller != B || g.obj(i).card.name != "Runeclaw Bear"));
        }
        "Nylea's Intervention" => {
            for mode in 0..=1 {
                g = base.clone();
                modal(&mut g, card, &[mode], vec![], |c| c.x = 2);
                settle(&mut g);
                if mode == 0 {
                    assert_eq!(g.player(A).hand.len(), 2);
                    assert!(g
                        .player(A)
                        .hand
                        .iter()
                        .all(|&i| matches!(&*g.obj(i).card.name, "Forest" | "Plains")));
                } else {
                    moved(&g, y, Graveyard);
                    assert_eq!(g.obj(b).damage, 0);
                }
            }
        }
        "Obscura Charm" => {
            g = play(&[0], &[O(base.player(A).graveyard[2])]);
            let t = moved(&g, base.player(A).graveyard[2], Battlefield);
            assert!(g.obj(t).tapped);
            g = respond(r, db, "Shock", &[1], &[]);
            assert_eq!(g.player(A).life, 40);
            g = play(&[2], &[O(y)]);
            moved(&g, y, Graveyard);
        }
        "Oltec Matterweaver" => {
            let (mut g, _) = enter(0, None);
            let first = extra(&mut g, m);
            go(&mut g, Action::cast(first, vec![]));
            run(&mut g, 0, None, done);
            let t = tokens(&g, A, "Gnome", 1, Some((1, 1)))[0];
            let second = extra(&mut g, m);
            go(&mut g, Action::cast(second, vec![]));
            run(&mut g, 1, Some(O(t)), done);
            tokens(&g, A, "Gnome", 2, Some((1, 1)));
        }
        "Open the Omenpaths" => {
            g = play(&[0], &[]);
            assert_eq!(g.player(A).pool.total(), 4);
            assert_eq!(
                g.player(A)
                    .pool
                    .counts()
                    .iter()
                    .filter(|&&n| n == 2)
                    .count(),
                2
            );
            // Spend the two distinct colors on a creature. The same pool cannot cast a sorcery.
            for &i in &g.battlefield {
                if g.obj(i).controller == A {
                    Arc::make_mut(&mut g.objects[i.0 as usize]).tapped = true;
                }
            }
            g.refresh();
            let creature = extra(&mut g, y);
            let sorcery = g.player(A).hand[0];
            let aura = g.player(A).hand[1];
            assert!(g.check_action(A, &Action::cast(sorcery, vec![])).is_err());
            assert!(g.check_action(A, &Action::cast(aura, vec![O(b)])).is_ok());
            go(&mut g, Action::cast(creature, vec![]));
            settle(&mut g);
            find(&g, A, "Wind Drake");
            g = play(&[1], &[]);
            assert_eq!(stats(&g, a), (3, 2));
            assert_eq!(stats(&g, b), (4, 4));
            next(&mut g);
            assert_eq!(stats(&g, a), (2, 2));
        }
        "Oracle of Tragedy" => {
            let (mut g, id) = enter(0, None);
            assert_eq!(g.player(A).library.len(), 24);
            assert!(g.player(A).hand.is_empty());
            assert_eq!(g.player(A).graveyard.len(), 5);
            let spell = extra(&mut g, base.player(A).graveyard[3]);
            go(&mut g, Action::cast(spell, vec![O(id)]));
            run(&mut g, 0, None, done);
            moved(&g, id, Graveyard);
            assert_eq!(g.player(A).library.len(), 23);
            let (g, _) = enter(1, Some(O(base.player(A).graveyard[2])));
            moved(&g, base.player(A).graveyard[2], Library);
        }
        "Parapet Thrasher" => {
            let (start, _) = enter(0, None);
            for mode in [0, 2] {
                g = start.clone();
                swing(&mut g, x);
                combat(&mut g, mode, Some(O(art)));
                if mode == 0 {
                    moved(&g, art, Graveyard);
                } else {
                    let l = moved(&g, *base.player(A).library.last().unwrap(), Exile);
                    assert!(!g.legal_actions_of_card(A, l).is_empty());
                }
            }
            let mut multi = setup(r, db, |f| {
                let mut p = f["players"][1].clone();
                p["battlefield"] = json!([]);
                f["players"].as_array_mut().unwrap().push(p);
            });
            let id = multi.player(A).hand[0];
            go(&mut multi, Action::cast(id, vec![]));
            settle(&mut multi);
            let dragon = find(&multi, A, "Universal Automaton");
            swing(&mut multi, dragon);
            combat(&mut multi, 1, None);
            assert_eq!(
                (multi.player(B).life, multi.player(PlayerId(2)).life),
                (39, 36)
            );
        }
        "Piety Charm" => {
            g = base.clone();
            let aura = g.player(A).hand[1];
            go(&mut g, Action::cast(aura, vec![O(b)]));
            settle(&mut g);
            let pac = find(&g, A, "Pacifism");
            modal(&mut g, card, &[0], one(&[O(pac)]), |_| {});
            settle(&mut g);
            moved(&g, pac, Graveyard);
            g = play(&[1], &[O(x)]);
            assert_eq!(stats(&g, x), (3, 3));
            next(&mut g);
            assert_eq!(stats(&g, x), (1, 1));
            g = play(&[2], &[]);
            assert!(has(&g, a, Vigilance) && has(&g, x, Vigilance) && !has(&g, y, Vigilance));
        }
        "Promise of Power" => {
            g = play(&[0], &[]);
            assert_eq!((g.player(A).life, g.player(A).hand.len()), (35, 7));
            g = play(&[1], &[]);
            let demon = tokens(&g, A, "Demon", 1, Some((2, 2)))[0];
            assert!(has(&g, demon, Flying));
            g = both(&[]);
            assert_eq!((g.player(A).life, g.player(A).hand.len()), (35, 7));
            tokens(&g, A, "Demon", 1, Some((7, 7)));
        }
        "Prophetic Titan" => {
            let (g, _) = enter(0, Some(P(B)));
            assert_eq!(g.player(B).life, 36);
            assert!(g.player(A).hand.is_empty());
            let (g, _) = enter(1, None);
            assert_eq!(g.player(A).hand.len(), 1);
            assert_eq!(g.player(A).library.len(), 24);
            let mut del = setup(r, db, |f| {
                add(f, 0, "graveyard", "Island");
                add(f, 0, "graveyard", "Bone Saw");
            });
            let id = del.player(A).hand[0];
            go(&mut del, Action::cast(id, vec![]));
            run(&mut del, 0, Some(P(B)), done);
            assert_eq!(del.player(B).life, 36);
            assert_eq!(del.player(A).hand.len(), 1);
        }
        "Rain of Thorns" => {
            g = play(&[0, 1, 2], &[O(art), O(e), O(land)]);
            for id in [art, e, land] {
                moved(&g, id, Graveyard);
            }
            g = play(&[1], &[O(e)]);
            moved(&g, e, Graveyard);
            assert!(g.battlefield.contains(&art) && g.battlefield.contains(&land));
        }
        "Rankle's Prank" => {
            g = play(&[0, 1, 2], &[]);
            for p in [A, B] {
                assert_eq!(g.player(p).life, 36);
                assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).controller==p&&[a,x,m,b,h,y].contains(&id)).count(),1);
            }
            assert_eq!((g.player(A).hand.len(), g.player(B).hand.len()), (0, 1));
            g = play(&[1], &[]);
            assert_eq!(g.battlefield.len(), base.battlefield.len());
            assert_eq!(g.player(B).life, 36);
        }
        "Ravager Wurm" => {
            let (g, id) = enter(0, Some(O(y)));
            assert_eq!(g.obj(id).damage, 2);
            moved(&g, y, Graveyard);
            assert!(has(&g, id, Haste) || counter(&g, id, CounterKind::P1P1) == 1);
            let maze = find(&base, B, "Evolving Wilds");
            let (g, _) = enter(1, Some(O(maze)));
            moved(&g, maze, Graveyard);
        }
        "Reap and Sow" => {
            g = play(&[0], &[O(land)]);
            moved(&g, land, Graveyard);
            g = play(&[1], &[]);
            new_land(&base, &g, false, 1);
            g = both(&[O(land)]);
            moved(&g, land, Graveyard);
            new_land(&base, &g, false, 1);
        }
        "Reconnaissance Partition" => {
            let (mut start, id) = enter(0, None);
            let charge = || CounterKind::Named("CHARGE".into());
            assert_eq!(counter(&start, id, charge()), 2);
            next(&mut start);
            next(&mut start);
            for mode in 0..2 {
                g = start.clone();
                activate(&mut g, id, mode, &[], |c| c.cost_picks = vec![vec![id]]);
                settle(&mut g);
                assert!(g.obj(id).tapped);
                assert_eq!(counter(&g, id, charge()), 1);
                if mode == 0 {
                    new_land(&start, &g, true, 1);
                } else {
                    assert_eq!(g.player(A).hand.len(), start.player(A).hand.len() + 1);
                }
            }
        }
        "Righteous Confluence" => {
            g = play(&[0, 1, 2], &[O(e)]);
            let id = tokens(&g, A, "Knight", 1, Some((2, 2)))[0];
            assert!(has(&g, id, Vigilance));
            moved(&g, e, Exile);
            assert_eq!(g.player(A).life, 45);
            g = play(&[2, 2, 2], &[]);
            assert_eq!(g.player(A).life, 55);
        }
        "Rise of the Deathbringer" => {
            g = play(&[0], &[]);
            assert_eq!((g.player(A).hand.len(), g.player(A).life), (2, 38));
            g = play(&[1], &[]);
            for i in [x, m, a, h, y] {
                moved(&g, i, Graveyard);
            }
            assert_eq!(stats(&g, b), (1, 1));
            next(&mut g);
            assert_eq!(stats(&g, b), (4, 4));
        }
        "Riveteers Confluence" => {
            g = play(&[0, 1, 2], &[]);
            assert_eq!((g.player(A).hand.len(), g.player(A).life), (1, 39));
            assert_eq!(g.obj(b).damage, 1);
            moved(&g, h, Graveyard);
            assert_eq!(g.obj(a).damage, 0);
            let id = moved(&g, base.player(A).hand[1], Battlefield);
            assert!(g.obj(id).tapped);
            g = play(&[0, 0, 0], &[]);
            assert_eq!((g.player(A).hand.len(), g.player(A).life), (4, 37));
        }
        "Roar of the Kha" => {
            for choice in 0..3 {
                g = base.clone();
                for id in [a, x, y] {
                    Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
                }
                g.refresh();
                modal(
                    &mut g,
                    card,
                    &[vec![0], vec![1], vec![0, 1]][choice],
                    vec![],
                    |c| {
                        if choice == 2 {
                            c.optional_costs.push(0)
                        }
                    },
                );
                settle(&mut g);
                assert_eq!(g.obj(a).tapped, choice == 0);
                assert_eq!(g.obj(x).tapped, choice == 0);
                assert!(g.obj(y).tapped);
                assert_eq!(stats(&g, a), if choice == 1 { (2, 2) } else { (3, 3) });
            }
        }
        "Rude Awakening" => {
            for choice in 0..3 {
                g = base.clone();
                modal(
                    &mut g,
                    card,
                    &[vec![0], vec![1], vec![0, 1]][choice],
                    vec![],
                    |c| {
                        if choice == 2 {
                            c.optional_costs.push(0)
                        }
                    },
                );
                settle(&mut g);
                let lands: Vec<_> = base
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&i| base.obj(i).controller == A && ![a, x, m].contains(&i))
                    .collect();
                assert_eq!(lands.len(), 18);
                for id in lands {
                    if choice != 1 {
                        assert!(!g.obj(id).tapped);
                    }
                    if choice != 0 {
                        assert_eq!(stats(&g, id), (2, 2));
                        assert!(g
                            .characteristics(id)
                            .types
                            .types
                            .contains(&mtg_engine::card::CardType::Land));
                    }
                }
                assert!(g.card_view(land).power.is_none());
                next(&mut g);
                assert!(g.card_view(find(&g, A, "Forest")).power.is_none());
            }
        }
        "School Daze" => {
            g = play(&[0], &[]);
            assert_eq!(g.player(A).hand.len(), 3);
            g = respond(r, db, "Shock", &[1], &[]);
            assert_eq!((g.player(A).life, g.player(A).hand.len()), (40, 1));
        }
        "Selesnya Charm" => {
            g = play(&[0], &[O(a)]);
            assert!(has(&g, a, Trample));
            assert_eq!(stats(&g, a), (4, 4));
            next(&mut g);
            assert!(!has(&g, a, Trample));
            let large = find(&base, B, "Colossal Dreadmaw");
            g = play(&[1], &[O(large)]);
            moved(&g, large, Exile);
            g = play(&[2], &[]);
            let id = tokens(&g, A, "Knight", 1, Some((2, 2)))[0];
            assert!(has(&g, id, Vigilance));
        }
        "Shuri, Vibranium Technologist" => {
            let (g, _) = enter(0, None);
            let id = tokens(&g, A, "Robot", 1, Some((1, 1)))[0];
            assert!(has(&g, id, Flying) && g.characteristics(id).types.has_subtype("Hero"));
            let (g, _) = enter(1, None);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Silumgar's Command" => {
            g = respond(r, db, "Shock", &[0, 1], &[O(y)]);
            assert_eq!(g.player(A).life, 40);
            moved(&g, y, Hand);
            let id = find(&base, B, "Jace, Memory Adept");
            g = play(&[2, 3], &[O(b), O(id)]);
            assert_eq!(stats(&g, b), (1, 1));
            moved(&g, id, Graveyard);
        }
        "Simic Charm" => {
            g = play(&[0], &[O(a)]);
            assert_eq!(stats(&g, a), (5, 5));
            next(&mut g);
            assert_eq!(stats(&g, a), (2, 2));
            g = play(&[1], &[]);
            assert!(
                has(&g, a, Hexproof)
                    && has(&g, find(&g, A, "Forest"), Hexproof)
                    && !has(&g, y, Hexproof)
            );
            next(&mut g);
            assert!(!has(&g, a, Hexproof));
            g = play(&[2], &[O(b)]);
            moved(&g, b, Hand);
        }
        "Stingerquill Charm" => {
            g = play(&[0], &[P(B)]);
            assert_eq!(g.player(B).life, 37);
            g = play(&[1], &[O(a)]);
            assert!(has(&g, a, FirstStrike) && has(&g, a, Deathtouch));
            next(&mut g);
            assert!(!has(&g, a, FirstStrike) && !has(&g, a, Deathtouch));
            g = play(&[2], &[]);
            let t = tokens(&g, A, "Soldier", 1, Some((2, 2)))[0];
            assert_eq!(g.obj(t).card.name, "Cadet");
            assert!(has(&g, t, Haste));
            next(&mut g);
            assert!(!has(&g, t, Haste));
        }
        "Sublime Epiphany" => {
            g = respond(r, db, "Shock", &[0], &[]);
            assert_eq!(g.player(A).life, 40);
            g = respond(r, db, "Prodigal Sorcerer", &[1], &[]);
            assert_eq!(g.player(A).life, 40);
            g = play(&[2, 3, 4], &[O(y), O(x), P(A)]);
            moved(&g, y, Hand);
            copied(&g);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Sune's Intervention" => {
            g = play(&[0, 1, 2, 3, 4], &[O(art), O(e), P(B)]);
            tokens(&g, A, "Knight", 2, Some((2, 2)));
            moved(&g, art, Graveyard);
            moved(&g, e, Graveyard);
            assert_eq!(g.player(B).life, 43);
            assert_eq!(g.player(A).hand.len(), 1);
            assert!(matches!(
                &*g.obj(g.player(A).hand[0]).card.name,
                "Wind Drake" | "Memnite"
            ));
        }
        "Sygg's Command" => {
            g = play(&[0, 1], &[O(x), P(A)]);
            let t = copied(&g);
            assert!(has(&g, t, Lifelink) && has(&g, a, Lifelink) && !has(&g, y, Lifelink));
            next(&mut g);
            assert!(!has(&g, a, Lifelink));
            g = play(&[2, 3], &[P(A), O(b)]);
            assert_eq!(g.player(A).hand.len(), 1);
            assert!(g.obj(b).tapped);
            assert_eq!(counter(&g, b, CounterKind::Named("STUN".into())), 1);
        }
        "Tea, Earl Grey, Hot" => {
            let (start, id) = enter(0, None);
            assert_eq!(start.player(A).hand.len(), 1);
            for mode in 0..2 {
                g = start.clone();
                activate(
                    &mut g,
                    id,
                    mode,
                    if mode == 0 { &[P(B)][..] } else { &[] },
                    |_| {},
                );
                moved(&g, id, Graveyard);
                settle(&mut g);
                assert_eq!(
                    (g.player(A).life, g.player(B).life),
                    if mode == 0 { (40, 38) } else { (43, 40) }
                );
            }
        }
        "Temporal Cascade" => {
            for choice in 0..3 {
                g = match choice {
                    0 => play(&[0], &[]),
                    1 => play(&[1], &[]),
                    _ => both(&[]),
                };
                for p in [A, B] {
                    let size = if p == A { 0 } else { 3 };
                    let gy = if p == A { 2 } else { 1 };
                    let draw = if choice == 0 { 0 } else { 7 };
                    assert_eq!(
                        g.player(p).hand.len(),
                        draw + if choice == 1 { size } else { 0 }
                    );
                    assert_eq!(
                        g.player(p).library.len(),
                        25 + if choice == 1 { 0 } else { size + gy } - draw
                    );
                    assert_eq!(
                        g.player(p).graveyard.len(),
                        if choice == 1 { gy } else { 0 } + usize::from(p == A)
                    );
                }
            }
        }
        "Test of Identity" => {
            g = play(&[0], &[O(x)]);
            assert!(has(&g, x, DoubleStrike));
            assert_eq!(stats(&g, x), (2, 2));
            next(&mut g);
            assert!(!has(&g, x, DoubleStrike));
            g = play(&[1], &[]);
            moved(&g, base.player(A).hand[1], Graveyard);
            assert_eq!(g.player(A).hand.len(), 2);
        }
        "Theorix Charm" => {
            g = respond(r, db, "Shock", &[0], &[]);
            assert_eq!(g.player(A).life, 40);
            g = play(&[1], &[O(b)]);
            assert_eq!(stats(&g, b), (2, 2));
            next(&mut g);
            assert_eq!(stats(&g, b), (4, 4));
            g = play(&[2], &[]);
            assert_eq!(
                (
                    g.player(A).library.len(),
                    g.player(A).graveyard.len(),
                    g.player(A).hand.len()
                ),
                (21, 6, 1)
            );
        }
        "Thorin's Last Stand" => {
            g = play(&[0], &[]);
            assert_eq!(
                (stats(&g, a), stats(&g, m), stats(&g, h)),
                ((4, 3), (3, 2), (1, 1))
            );
            next(&mut g);
            assert_eq!(stats(&g, a), (2, 2));
            g = play(&[1], &[O(art)]);
            moved(&g, art, Graveyard);
            assert_eq!(g.player(A).life, 42);
        }
        "Thornmantle Striker" => {
            g = base.clone();
            seed(&mut g, b, 3);
            go(&mut g, Action::cast(card, vec![]));
            run(&mut g, 0, Some(O(b)), done);
            assert_eq!(counter(&g, b, CounterKind::P1P1), 1);
            let (g, _) = enter(1, Some(O(b)));
            assert_eq!(stats(&g, b), (2, 2));
        }
        "Titania's Command" => {
            g = play(&[0, 1], &[P(A)]);
            moved(&g, dead, Exile);
            moved(&g, shock, Exile);
            assert_eq!(g.player(A).life, 42);
            new_land(&base, &g, true, 2);
            g = play(&[2, 3], &[]);
            tokens(&g, A, "Bear", 2, Some((4, 4)));
            assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
            assert_eq!(stats(&g, b), (4, 4));
        }
        "Tooth and Nail" => {
            g = play(&[0], &[]);
            assert_eq!(g.player(A).hand.len(), 3);
            assert_eq!(g.player(A).library.len(), 23);
            assert!(g.player(A).hand.iter().all(|&id| matches!(
                &*g.obj(id).card.name,
                "Memnite" | "Wind Drake" | "Hill Giant"
            )));
            g = play(&[1], &[]);
            moved(&g, base.player(A).hand[1], Battlefield);
            g = both(&[]);
            assert_eq!(g.player(A).hand.len(), 1);
            assert_eq!(g.player(A).library.len(), 23);
            assert_eq!(g.battlefield.len(), base.battlefield.len() + 2);
        }
        "Trystan's Command" => {
            g = play(&[0, 1], &[O(x), O(dead)]);
            copied(&g);
            moved(&g, dead, Hand);
            g = base.clone();
            Arc::make_mut(&mut g.objects[a.0 as usize]).tapped = true;
            g.refresh();
            modal(&mut g, card, &[2, 3], one(&[O(b), P(A)]), |_| {});
            settle(&mut g);
            moved(&g, b, Graveyard);
            assert!(!g.obj(a).tapped);
            assert_eq!(stats(&g, a), (5, 5));
            assert_eq!(stats(&g, x), (4, 4));
        }
        "Twist Reality" => {
            g = respond(r, db, "Shock", &[0], &[]);
            assert_eq!(g.player(A).life, 40);
            g = play(&[1], &[]);
            manifest(&base, &g);
        }
        "Unbounded Potential" => {
            g = base.clone();
            modal(&mut g, card, &[0], vec![vec![O(a), O(x)]], |_| {});
            settle(&mut g);
            for id in [a, x] {
                assert_eq!(counter(&g, id, CounterKind::P1P1), 1);
            }
            g = base.clone();
            Arc::make_mut(&mut g.objects[a.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
            g.refresh();
            modal(&mut g, card, &[1], vec![], |_| {});
            settle(&mut g);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
            g = both(&[O(x)]);
            assert_eq!(counter(&g, x, CounterKind::P1P1), 2);
        }
        "Untimely Malfunction" => {
            g = play(&[0], &[O(art)]);
            moved(&g, art, Graveyard);
            g = respond(r, db, "Shock", &[1], &[]);
            assert_eq!((g.player(A).life, g.player(B).life), (40, 38));
            g = base.clone();
            modal(&mut g, card, &[2], vec![vec![O(b), O(y)]], |_| {});
            settle(&mut g);
            for i in [b, y] {
                assert!(base.can_block(i, a) && !g.can_block(i, a));
            }
        }
        "V'Ger, the Intruder" => {
            let (g, _) = enter(0, Some(P(B)));
            assert_eq!(g.player(A).hand.len(), 1);
            let (mut g, id) = enter(1, None);
            assert_eq!(stats(&g, b), (3, 4));
            assert_eq!(stats(&g, y), (1, 2));
            assert_eq!(stats(&g, a), (2, 2));
            next(&mut g);
            assert_eq!(stats(&g, b), (3, 4));
            next(&mut g);
            assert_eq!(stats(&g, b), (4, 4));
            swing(&mut g, id);
            run(&mut g, 1, None, done);
            assert_eq!(stats(&g, b), (3, 4));
        }
        "Verdant Command" => {
            g = play(&[0, 2], &[P(A), O(dead)]);
            let ids = tokens(&g, A, "Squirrel", 2, Some((1, 1)));
            assert!(ids.iter().all(|&i| g.obj(i).tapped));
            moved(&g, dead, Exile);
            g = respond(r, db, "Jace, Memory Adept", &[1, 3], &[P(A)]);
            assert_eq!(g.player(A).life, 43);
            assert_eq!(g.player(B).library.len(), 25);
        }
        "Verdant Confluence" => {
            g = play(&[0, 1, 2], &[O(a), O(dead)]);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 2);
            moved(&g, dead, Hand);
            new_land(&base, &g, true, 1);
            g = play(&[0, 0, 0], &[O(a), O(a), O(a)]);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 6);
        }
        "Veteran Warleader" => {
            let (start, id) = enter(0, None);
            assert_eq!(stats(&start, id), (4, 4));
            for (i, k) in [FirstStrike, Vigilance, Trample].into_iter().enumerate() {
                g = start.clone();
                activate(&mut g, id, i, &[], |c| c.cost_picks = vec![vec![x]]);
                assert!(g.obj(x).tapped);
                settle(&mut g);
                assert!(has(&g, id, k.clone()));
                next(&mut g);
                assert!(!has(&g, id, k));
            }
        }
        "Vigorbloom Charm" => {
            g = play(&[0], &[O(a)]);
            assert!(has(&g, a, Hexproof) && has(&g, a, Indestructible));
            next(&mut g);
            assert!(!has(&g, a, Hexproof) && !has(&g, a, Indestructible));
            g = play(&[1], &[]);
            assert_eq!((g.player(A).hand.len(), g.player(A).life), (1, 43));
            g = play(&[2], &[O(a), O(y)]);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 1);
            assert_eq!(g.obj(a).damage, 2);
            moved(&g, y, Graveyard);
        }
        "Vision, Synthezoid Avenger" => {
            let (start, id) = enter(0, None);
            for mode in 0..2 {
                g = start.clone();
                let spell = extra(&mut g, shock);
                next(&mut g);
                go(&mut g, Action::Pass);
                go(&mut g, Action::cast(spell, vec![P(B)]));
                run(&mut g, mode, None, done);
                if mode == 0 {
                    assert_eq!(counter(&g, id, CounterKind::P1P1), 1);
                } else {
                    assert!(!g.battlefield.contains(&id));
                    next(&mut g);
                    assert!(g.battlefield.contains(&id));
                }
            }
        }
        "Wardens of the Cycle" => {
            let (start, _) = enter(0, None);
            g = start.clone();
            end(&mut g, 0, None);
            assert_eq!(g.player(A).life, 40);
            for mode in 0..2 {
                g = start.clone();
                lethal(&mut g, db, m);
                end(&mut g, mode, None);
                if mode == 0 {
                    assert_eq!(g.player(A).life, 42);
                } else {
                    assert_eq!((g.player(A).life, g.player(A).hand.len()), (39, 1));
                }
            }
        }
        "Warg Tactics" => {
            g = play(&[0], &[O(y)]);
            moved(&g, y, Graveyard);
            g = play(&[1], &[O(a)]);
            assert_eq!(counter(&g, a, CounterKind::P1P1), 1);
            assert!(has(&g, a, Trample) && has(&g, a, Hexproof));
            next(&mut g);
            assert!(!has(&g, a, Trample) && !has(&g, a, Hexproof));
            assert_eq!(stats(&g, a), (3, 3));
        }
        "Witherbloom Command" => {
            g = play(&[0, 1], &[P(B), O(art)]);
            assert_eq!(g.player(B).library.len(), 22);
            moved(&g, base.player(A).graveyard[2], Hand);
            moved(&g, art, Graveyard);
            g = play(&[2, 3], &[O(b), P(B)]);
            assert_eq!(stats(&g, b), (1, 3));
            assert_eq!((g.player(A).life, g.player(B).life), (42, 38));
        }
        "Wreck and Rebuild" => {
            g = play(&[0], &[O(e)]);
            moved(&g, e, Graveyard);
            g = play(&[1], &[]);
            assert_eq!(g.player(A).library.len(), 20);
            new_land(&base, &g, true, 1);
            let fb = moved(&g, g.obj(card).moved_to.unwrap(), Graveyard);
            modal(&mut g, fb, &[0], one(&[O(art)]), |c| c.flashback = true);
            settle(&mut g);
            moved(&g, art, Graveyard);
            assert!(g.player(A).exile.iter().any(|&i| g.obj(i).card.name == n));
        }
        "Wretched Confluence" => {
            g = play(&[0, 1, 2], &[P(A), O(b), O(dead)]);
            assert_eq!((g.player(A).hand.len(), g.player(A).life), (2, 39));
            assert_eq!(stats(&g, b), (2, 2));
            moved(&g, dead, Hand);
            g = play(&[0, 0, 0], &[P(B), P(B), P(B)]);
            assert_eq!((g.player(B).hand.len(), g.player(B).life), (6, 37));
        }
        _ => panic!("unsupported {n}"),
    }
}
fn manifest(base: &Game, g: &Game) {
    let top: Vec<_> = base
        .player(A)
        .library
        .iter()
        .rev()
        .take(2)
        .map(|&i| g.obj(i).moved_to.unwrap())
        .collect();
    let bf = *top.iter().find(|&&i| g.battlefield.contains(&i)).unwrap();
    assert_eq!(stats(g, bf), (2, 2));
    assert!(g.obj(bf).form.face_down);
    assert!(top.iter().any(|i| g.player(A).graveyard.contains(i)));
    assert_eq!(base.player(A).library.len(), g.player(A).library.len() + 2);
}
fn new_land(base: &Game, g: &Game, tapped: bool, count: usize) {
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| {
            !base.battlefield.contains(&i)
                && g.obj(i).controller == A
                && matches!(&*g.obj(i).card.name, "Plains" | "Forest")
        })
        .collect();
    assert_eq!(ids.len(), count);
    assert!(ids.iter().all(|&i| g.obj(i).tapped == tapped));
}
fn copied(g: &Game) -> ObjectId {
    let t = find_token(g, "Universal Automaton");
    assert_eq!(stats(g, t), (1, 1));
    assert!(has(g, t, Changeling));
    t
}
fn find_token(g: &Game, n: &str) -> ObjectId {
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).token && g.obj(id).card.name == n && g.obj(id).controller == A)
        .collect();
    assert_eq!(ids.len(), 1, "{n}");
    ids[0]
}

fn respond(
    r: &Value,
    db: &mut mtg_engine::CardDb,
    spell: &str,
    modes: &[usize],
    extra: &[Target],
) -> Game {
    let mut g = setup(r, db, |f| {
        f["start"]["active"] = json!(1);
        f["players"][1]["hand"] = json!([spell]);
        for n in ["Mountain", "Forest", "Forest", "Island", "Island", "Swamp"] {
            add(f, 1, "battlefield", n);
        }
        if matches!(spell, "Prodigal Sorcerer" | "Jace, Memory Adept") {
            add(f, 1, "battlefield", spell);
        }
    });
    let card = g.player(A).hand[0];
    let st = match spell {
        "Prodigal Sorcerer" | "Jace, Memory Adept" => {
            let id = find(&g, B, spell);
            let a=g.legal_actions_of_card(B,id).into_iter().find(|a|matches!(a,Action::Activate{index:0,choices,..} if choices.targets.iter().flatten().all(|t|*t==P(A)))).unwrap();
            go(&mut g, a);
            g.objects.iter().find(|o| o.zone == Stack).unwrap().id
        }
        _ => {
            let id = g.player(B).hand[0];
            go(
                &mut g,
                Action::cast(id, if spell == "Shock" { vec![P(A)] } else { vec![] }),
            );
            moved(&g, id, Stack)
        }
    };
    run(&mut g, 0, None, |g| g.pending().player() == Some(A));
    assert_eq!(g.stack.len(), 1);
    let mut targets = vec![vec![O(st)]];
    targets.extend(one(extra));
    modal(&mut g, card, modes, targets, |_| {});
    if r["name"] == "More of That Strange Oil..." {
        let top = *g.player(A).library.last().unwrap();
        run(
            &mut g,
            0,
            None,
            |g| matches!(g.pending(),Decision::Arrange{purpose:Purpose::Scry,ref cards,..} if cards.as_slice()==[top]),
        );
        go(
            &mut g,
            Action::Arrange {
                piles: vec![vec![], vec![top]],
            },
        );
        assert_eq!(g.player(A).library.first(), Some(&top));
    }
    run(&mut g, 0, Some(P(B)), done);
    if !matches!(spell, "Prodigal Sorcerer" | "Jace, Memory Adept") {
        moved(&g, st, Graveyard);
    }
    g
}
fn swing(g: &mut Game, id: ObjectId) {
    run(g, 0, None, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, P(B))],
        },
    );
}
fn combat(g: &mut Game, mode: usize, t: Option<Target>) {
    for _ in 0..100 {
        if done(g) && g.step == Step::Main2 {
            return;
        }
        if matches!(g.pending(), Decision::DeclareBlockers { .. }) {
            go(g, Action::DeclareBlockers { blocks: vec![] });
        } else {
            pick(g, mode, t);
        }
    }
    panic!("combat stalled");
}

fn lethal(g: &mut Game, _db: &mut mtg_engine::CardDb, id: ObjectId) {
    let spell = g.create_card(A, g.obj(g.player(A).graveyard[1]).card.clone(), Hand);
    g.refresh();
    go(g, Action::cast(spell, vec![O(id)]));
    settle(g);
}

fn activate(
    g: &mut Game,
    id: ObjectId,
    mode: usize,
    t: &[Target],
    edit: impl FnOnce(&mut Choices),
) {
    let mut choices = Choices::targets(one(t));
    choices.modes = vec![mode];
    edit(&mut choices);
    go(
        g,
        Action::Activate {
            source: id,
            index: 0,
            choices,
        },
    );
}
fn seed(g: &mut Game, i: ObjectId, n: i32) {
    Arc::make_mut(&mut g.objects[i.0 as usize])
        .counters
        .insert(CounterKind::P1P1, n);
    g.refresh();
}
fn end(g: &mut Game, mode: usize, t: Option<Target>) {
    run(g, mode, t, |g| g.step == Step::End && done(g));
}
fn extra(g: &mut Game, i: ObjectId) -> ObjectId {
    let id = g.create_card(A, g.obj(i).card.clone(), Hand);
    g.refresh();
    id
}
