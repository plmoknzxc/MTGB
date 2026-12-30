use super::*;
use mtg_engine::decision::Purpose;
use mtg_engine::Target;
fn phase(g: &mut Game, player: PlayerId, s: Step) {
    until(g, |x| {
        x.active == player
            && x.step == s
            && x.stack.is_empty()
            && matches!(x.pending(), Decision::Priority { .. })
    })
}
fn cast(g: &mut Game, p: PlayerId, n: &str, targets: Vec<Target>) {
    let c = *g
        .player(p)
        .hand
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .expect(n);
    assert_eq!(g.pending().player(), Some(p));
    submit(g, Action::cast(c, targets))
}
fn counters(g: &Game, id: ObjectId, k: CounterKind) -> i32 {
    g.obj(id).counters.get(&k).copied().unwrap_or(0)
}
fn attack(g: &mut Game, who: PlayerId, men: &[ObjectId]) {
    until(g, |x| {
        matches!(x.pending(), Decision::DeclareAttackers { .. })
    });
    assert_eq!(g.active, who);
    submit(
        g,
        Action::DeclareAttackers {
            attackers: men
                .iter()
                .map(|&c| (c, Target::Player(if who == A { B } else { A })))
                .collect(),
        },
    )
}
fn block(g: &mut Game, blocks: Vec<(ObjectId, ObjectId)>, legal: bool) {
    until(g, |x| {
        matches!(x.pending(), Decision::DeclareBlockers { .. })
    });
    let a = Action::DeclareBlockers { blocks };
    if !legal {
        let p = g.pending().player().unwrap();
        assert!(g.submit(p, a).is_err());
    } else {
        submit(g, a)
    }
}
fn finish(g: &mut Game, i: usize, n: &str, yes: bool, target: ObjectId) {
    let mut seen = false;
    for _ in 0..40 {
        let act = match g.pending() {
            Decision::Priority { .. } if g.stack.is_empty() => {
                assert!(seen, "{n}: no decision");
                return;
            }
            Decision::Priority { .. } => Action::Pass,
            Decision::PickOptions {
                player,
                purpose,
                options,
                ..
            } => {
                if matches!(i, 26 | 32 | 41) {
                    assert_eq!(player, B);
                    assert!(matches!(purpose, Purpose::Tribute));
                } else {
                    assert_eq!(player, A);
                }
                assert_eq!(options.len(), 2, "{n}: {:?}", g.pending());
                seen = true;
                Action::yes(yes)
            }
            Decision::PickTargets { options, .. } => {
                let t = Target::Object(if i == 15 && !yes { find(g, n) } else { target });
                assert!(options.contains(&t), "{n} {options:?}");
                seen = true;
                Action::PickTargets { targets: vec![t] }
            }
            Decision::PickCards { options, .. } => {
                if i == 81 {
                    assert!(!options.contains(&find(g, "Forest")));
                }
                if i == 40 {
                    assert_eq!(options, vec![target])
                }
                assert!(options.contains(&target), "{n} {options:?}");
                seen = true;
                Action::PickCards {
                    cards: if yes { vec![target] } else { vec![] },
                }
            }
            _ => panic!("{n}: {:?}", g.pending()),
        };
        submit(g, act)
    }
    panic!("stalled {n}")
}
pub(super) fn verify(r: &Value) {
    let i = idx(r);
    if matches!(i, 1 | 14 | 20 | 44 | 53 | 61 | 64 | 67 | 72 | 77) {
        return expanded(r);
    }
    if !matches!(
        i,
        5 | 7 | 10 | 15 | 26 | 28 | 32 | 38 | 40 | 41 | 43 | 47 | 62 | 74 | 81
    ) {
        return;
    }
    let n = name(r);
    let mut f = r["fixture"].clone();
    let me = &mut f["players"][0];
    me["hand"] = json!([n, "Shock", "Cloudshift", "Boomerang", ROCK]);
    me["battlefield"].as_array_mut().unwrap().extend(
        [
            "Swamp", "Plains", "Island", "Island", "Swamp", "Mountain", "Plains", "Forest", FOE,
        ]
        .map(|x| json!(x)),
    );
    f["players"][1]["hand"] = json!(["Bone Saw", BEAR, "Blue Ward"]);
    f["players"][1]["battlefield"] = json!([
        FOE,
        BEAR,
        "Youthful Knight",
        "Plains",
        "Forest",
        "Forest",
        "Forest",
        "Forest",
        "Island"
    ]);
    let mut db = practice::catalog_db(&[]);
    let start = mtg_engine::scenario::build(&mut db, &serde_json::from_value(f).unwrap()).unwrap();
    for yes in [false, true] {
        let mut g = start.clone();
        let bear = find(&g, BEAR);
        let foe = |g: &Game, n: &str| {
            *g.battlefield
                .iter()
                .find(|&&c| g.obj(c).controller == B && g.obj(c).card.name == n)
                .expect(n)
        };
        let big = foe(&g, FOE);
        let small = foe(&g, BEAR);
        let plus = |g: &Game, id| counters(g, id, CounterKind::P1P1);
        if yes && i == 5 {
            cast(&mut g, A, "Shock", vec![Target::Object(small)]);
            settle(&mut g);
            assert!(
                g.player(B).graveyard.contains(&small)
                    || count(&g, &g.player(B).graveyard, BEAR) == 1
            );
        }
        if i == 38 {
            if yes {
                attack(&mut g, A, &[bear])
            }
            phase(&mut g, A, Step::Main2);
        }
        cast(&mut g, A, n, vec![]);
        if matches!(i, 7 | 10 | 15 | 26 | 32 | 40 | 41 | 81) {
            let t = match i {
                40 => find(&g, "Goldmeadow Harrier"),
                15 if yes => bear,
                _ => big,
            };
            finish(&mut g, i, n, yes, t);
        } else {
            settle(&mut g);
        }
        if i == 81 {
            if yes {
                let copied = *g
                    .battlefield
                    .iter()
                    .find(|&&c| g.obj(c).card.name == n)
                    .unwrap();
                assert_eq!(g.card_view(copied).name, FOE);
                assert_eq!(stats(&g, copied), (4, 4));
                assert_eq!(g.obj(copied).controller, A);
            } else {
                assert_eq!(count(&g, &g.player(A).graveyard, n), 1);
            }
            continue;
        }
        if i == 40 && !yes {
            assert_eq!(count(&g, &g.player(A).graveyard, n), 1);
            find(&g, "Goldmeadow Harrier");
            continue;
        }
        let id = find(&g, n);
        match i {
            5 | 38 => assert_eq!(plus(&g, id), i32::from(yes)),
            7 | 10 => {
                assert_eq!(plus(&g, id), i32::from(yes));
                if i == 7 {
                    assert_eq!(kw(&g, id, Keyword::Trample), yes);
                }
                phase(&mut g, B, Step::Main1);
                attack(&mut g, B, &[small]);
                block(&mut g, vec![(id, small)], !yes)
            }
            15 => {
                assert_eq!(plus(&g, id), i32::from(!yes));
                assert_eq!(plus(&g, bear), i32::from(yes));
                assert_eq!(kw(&g, bear, Keyword::Flying), yes);
                phase(&mut g, B, Step::Main1);
                assert!(!kw(&g, bear, Keyword::Flying));
                assert_eq!(plus(&g, bear), i32::from(yes))
            }
            26 | 32 | 41 => {
                let tribute = if i == 26 { 2 } else { 3 };
                assert_eq!(plus(&g, id), if yes { tribute } else { 0 });
                if i == 26 {
                    let birds: Vec<_> = g
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&c| g.obj(c).token)
                        .collect();
                    assert_eq!(birds.len(), if yes { 0 } else { 2 });
                    for b in birds {
                        assert!(g.characteristics(b).types.has_subtype("Bird"));
                        assert_eq!(g.obj(b).controller, A);
                        assert_eq!(stats(&g, b), (1, 1));
                        assert!(kw(&g, b, Keyword::Flying))
                    }
                } else if i == 32 {
                    assert_eq!(g.obj(big).controller, if yes { B } else { A });
                } else {
                    assert_eq!(kw(&g, id, Keyword::Haste), !yes);
                    phase(&mut g, B, Step::Main1);
                    assert!(!kw(&g, id, Keyword::Haste));
                }
            }
            28 => {
                assert_eq!(stats(&g, id), (2, 1));
                assert_eq!(counters(&g, id, CounterKind::M1M1), 2);
                cast(&mut g, A, "Cloudshift", vec![Target::Object(id)]);
                settle(&mut g);
                let fresh = find(&g, n);
                assert_ne!(fresh, id);
                assert_eq!(stats(&g, fresh), (4, 3));
                assert_eq!(counters(&g, fresh, CounterKind::M1M1), 0);
                break;
            }
            40 => {
                assert_eq!(count(&g, &g.player(A).exile, "Goldmeadow Harrier"), 1);
                phase(&mut g, B, Step::Main1);
                attack(&mut g, B, &[big, small]);
                block(&mut g, vec![(id, big), (id, small)], true);
                phase(&mut g, B, Step::Main2);
                submit(&mut g, Action::Pass);
                cast(&mut g, A, "Boomerang", vec![Target::Object(id)]);
                settle(&mut g);
                assert_eq!(count(&g, &g.player(A).exile, "Goldmeadow Harrier"), 0);
                assert_eq!(count(&g, &g.battlefield, "Goldmeadow Harrier"), 1);
            }
            43 | 47 => {
                phase(&mut g, B, Step::Main1);
                if i == 47 && yes {
                    cast(&mut g, B, "Blue Ward", vec![Target::Object(small)]);
                    settle(&mut g);
                    assert_eq!(g.obj(find(&g, "Blue Ward")).attached_to, Some(small));
                }
                let atk = if i == 43 && yes {
                    foe(&g, "Youthful Knight")
                } else {
                    small
                };
                attack(&mut g, B, &[atk]);
                block(&mut g, vec![(id, atk)], true);
                phase(&mut g, B, Step::Main2);
                assert!(g.battlefield.contains(&id));
                assert_eq!(g.obj(id).damage, if yes { 0 } else { 2 });
            }
            62 => {
                let mine = find(&g, FOE);
                if !yes {
                    cast(&mut g, A, "Boomerang", vec![Target::Object(id)]);
                    settle(&mut g);
                }
                attack(&mut g, A, &[mine, bear]);
                phase(&mut g, B, Step::Main1);
                assert!(g.obj(mine).tapped && g.obj(bear).tapped);
                attack(&mut g, B, &[big, small]);
                phase(&mut g, A, Step::Main1);
                assert_eq!(g.obj(mine).tapped, yes);
                assert!(!g.obj(bear).tapped);
                phase(&mut g, B, Step::Main1);
                assert_eq!(g.obj(big).tapped, yes);
                assert!(!g.obj(small).tapped)
            }
            74 => {
                cast(&mut g, A, ROCK, vec![]);
                finish(&mut g, i, n, yes, bear);
                assert_eq!(g.player(A).life, 40 + i32::from(yes));
                assert_eq!(g.player(B).life, 40 - i32::from(yes));
                assert_eq!(count(&g, &g.battlefield, ROCK), 2);
                assert!(g
                    .battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).card.name == ROCK)
                    .all(|&c| !g.obj(c).tapped));
                phase(&mut g, B, Step::Main1);
                for c in ["Bone Saw", BEAR] {
                    cast(&mut g, B, c, vec![]);
                    settle(&mut g);
                    let last = *g.battlefield.last().unwrap();
                    assert_eq!(g.obj(last).card.name, c);
                    assert!(g.obj(last).tapped)
                }
            }
            _ => unreachable!(),
        }
    }
}

fn equip(g: &Game, src: ObjectId, to: ObjectId) -> Action {
    g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq([Target::Object(to)]))).expect("missing equip")
}

pub(super) fn activate(r: &Value, f: &mut Vec<Value>, v: &[Value]) {
    let i = idx(r);
    if !matches!(i, 61 | 64 | 67) {
        return;
    }
    let n = name(r);
    let mut spec = r["fixture"].clone();
    spec["players"][0]["battlefield"]
        .as_array_mut()
        .unwrap()
        .push(json!(n));
    spec["players"][0]["hand"] = json!([]);
    let mut db = practice::catalog_db(&[]);
    let mut g =
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(spec).unwrap()).unwrap();
    let id = find(&g, n);
    let bear = find(&g, BEAR);
    let mut bot = g.clone();
    if i == 64 {
        until(&mut bot, |s| {
            s.step == Step::Main2 && matches!(s.pending(), Decision::Priority { player: A, .. })
        });
    }
    let action = practice::bot(&bot, A);
    assert!(
        matches!(action,Action::Activate{source,..} if source==id),
        "{n} {action:?}"
    );
    submit(&mut bot, action);
    settle(&mut bot);
    if i == 64 {
        assert_eq!(stats(&bot, id), (3, 4));
    } else {
        assert!(bot.obj(id).attached_to.is_some());
    }
    assert!(!matches!(practice::bot(&bot,A),Action::Activate{source,..} if source==id));
    let a = if i == 64 {
        g.legal_actions_of_card(A, id)
            .into_iter()
            .find(|act| matches!(act, Action::Activate { .. }))
            .expect("missing outlast")
    } else {
        equip(&g, id, bear)
    };
    let choice = super::super::super::stride_tests::tap::replay(&g, r, Zone::Battlefield, a, f, v);
    submit(&mut g, choice);
    settle(&mut g);
    if i == 64 {
        assert!(g.obj(id).tapped);
        assert_eq!(stats(&g, id), (3, 4));
        assert!(kw(&g, id, Keyword::Flying));
        assert_eq!(counters(&g, id, CounterKind::P1P1), 1);
        assert!(g.legal_actions_of_card(A, id).is_empty())
    } else {
        assert_eq!(g.obj(id).attached_to, Some(bear));
        if i == 61 {
            assert_eq!(stats(&g, bear), (4, 4));
            assert!(!kw(&g, bear, Keyword::Hexproof));
        } else {
            assert!(kw(&g, bear, Keyword::Myriad))
        }
    }
}
fn expanded(r: &Value) {
    let i = idx(r);
    let n = name(r);
    let mut db = practice::catalog_db(&[]);
    for (c, t) in [
        ("Fixture Wing", "Bird"),
        ("Fixture Troop", "Soldier"),
        ("Fixture Aviator", "Bird Soldier"),
        ("Fixture Warrior", "Warrior"),
        ("Fixture Bot", "Robot"),
        ("Fixture Cog", "Construct"),
        ("Fixture Hybrid", "Robot Construct"),
        ("Fixture Hero", "Hero"),
        ("Fixture Rat", "Rat"),
    ] {
        db.add_custom_card(&format!("Name:{c}\nManaCost:2\nTypes:Creature {t}\nPT:2/2"));
    }
    let mut local = vec![
        n, BEAR, FOE, "Island", "Island", "Plains", "Plains", "Plains", "Plains", "Plains",
        "Plains",
    ];
    let mut opp = vec![BEAR];
    match i {
        1 => {
            local.extend(["Fixture Wing", "Fixture Aviator", "Fixture Troop"]);
            opp.push("Fixture Aviator");
        }
        14 => opp.push(FOE),
        20 => {
            local.extend(["Bone Saw", "Fixture Warrior", "Fixture Warrior"]);
            opp.extend(["Fixture Warrior", "Bone Saw"]);
        }
        44 => {
            local.extend(["Fixture Bot", "Fixture Cog", "Fixture Hybrid"]);
            opp.push("Fixture Hybrid");
        }
        53 => {
            local.push("Fixture Hero");
            opp.push("Fixture Hero");
        }
        61 => local.push("Wilson, Refined Grizzly"),
        64 | 67 => (),
        72 => {
            local.push(ROCK);
            opp.push(ROCK);
        }
        77 => {
            local.push("Fixture Rat");
            opp.push(n);
        }
        _ => unreachable!(),
    }
    let mut spec = json!({"name":n,"players":[
 {"hand":["Boomerang","Bone Saw"],"battlefield":local,"library":["Forest","Forest","Forest"]},
 {"battlefield":opp,"library":["Island","Island","Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}});
    if i == 67 {
        spec["players"]
            .as_array_mut()
            .unwrap()
            .push(json!({"library":["Plains","Plains"]}))
    }
    let mut g =
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(spec).unwrap()).unwrap();
    let id = g.battlefield[0];
    let bear = g.battlefield[1];
    let big = g.battlefield[2];
    let theirs = g.battlefield[local.len()];
    let end = *g.battlefield.last().unwrap();
    let bounce = |g: &mut Game, c: ObjectId| {
        cast(g, A, "Boomerang", vec![Target::Object(c)]);
        settle(g);
        assert!(!g.battlefield.contains(&c));
    };
    let wear = |g: &mut Game, c: ObjectId, t: ObjectId| {
        let a = equip(g, c, t);
        submit(g, a);
        settle(g);
        assert_eq!(g.obj(c).attached_to, Some(t))
    };
    match i {
        1 => {
            assert_eq!(stats(&g, id), (3, 5));
            for (n, sz) in [
                ("Fixture Wing", 3),
                ("Fixture Troop", 3),
                ("Fixture Aviator", 4),
                (BEAR, 2),
            ] {
                assert_eq!(stats(&g, find(&g, n)), (sz, sz))
            }
            assert_eq!(stats(&g, end), (4, 4));
            bounce(&mut g, id);
            assert_eq!(stats(&g, end), (2, 2));
            assert_eq!(stats(&g, find(&g, "Fixture Aviator")), (2, 2));
        }
        14 => {
            assert_eq!(stats(&g, id), (4, 4));
            for c in [bear, big, theirs, end] {
                assert_eq!(stats(&g, c), (1, 1))
            }
            bounce(&mut g, id);
            assert_eq!(stats(&g, bear), (2, 2));
            assert_eq!(stats(&g, end), (4, 4));
        }
        20 => {
            let sword = find(&g, "Bone Saw");
            let warrior = find(&g, "Fixture Warrior");
            let other = g.battlefield[local.len() - 1];
            let enemy = g.battlefield[local.len() + 1];
            std::sync::Arc::make_mut(&mut g.objects[end.0 as usize]).attached_to = Some(enemy);
            wear(&mut g, sword, warrior);
            assert!(kw(&g, warrior, Keyword::DoubleStrike));
            assert!(!kw(&g, other, Keyword::DoubleStrike));
            assert!(!kw(&g, enemy, Keyword::DoubleStrike));
            wear(&mut g, sword, bear);
            assert!(!kw(&g, bear, Keyword::DoubleStrike));
            assert!(!kw(&g, warrior, Keyword::DoubleStrike));
        }
        44 => {
            let allies = ["Fixture Bot", "Fixture Cog", "Fixture Hybrid"].map(|n| find(&g, n));
            for a in allies {
                assert_eq!(stats(&g, a), (4, 4))
            }
            assert_eq!(stats(&g, end), (2, 2));
            assert_eq!(stats(&g, id), (4, 4));
            assert_eq!(stats(&g, bear), (2, 2));
            bounce(&mut g, id);
            for a in allies {
                assert_eq!(stats(&g, a), (2, 2))
            }
        }
        53 => {
            let hero = find(&g, "Fixture Hero");
            assert!(kw(&g, hero, Keyword::Exalted));
            for c in [id, bear, end] {
                assert!(!kw(&g, c, Keyword::Exalted))
            }
            let mut pair = g.clone();
            attack(&mut pair, A, &[bear, big]);
            settle(&mut pair);
            assert_eq!(stats(&pair, bear), (2, 2));
            attack(&mut g, A, &[bear]);
            settle(&mut g);
            assert_eq!(stats(&g, bear), (3, 3));
            phase(&mut g, B, Step::Main1);
            assert_eq!(stats(&g, bear), (2, 2));
        }
        61 => {
            let legend = find(&g, "Wilson, Refined Grizzly");
            wear(&mut g, id, legend);
            assert_eq!(stats(&g, legend), (4, 4));
            assert!(kw(&g, legend, Keyword::Hexproof));
            wear(&mut g, id, bear);
            assert_eq!(stats(&g, legend), (2, 2));
            assert!(!kw(&g, legend, Keyword::Hexproof));
            assert_eq!(stats(&g, bear), (4, 4));
            assert!(!kw(&g, bear, Keyword::Hexproof));
            bounce(&mut g, id);
            assert_eq!(stats(&g, bear), (2, 2));
        }
        64 => {
            let act = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            let mut oppturn = g.clone();
            phase(&mut oppturn, B, Step::Main1);
            submit(&mut oppturn, Action::Pass);
            assert!(oppturn.check_action(A, &act).is_err());
            cast(&mut g, A, "Bone Saw", vec![]);
            assert!(g.check_action(A, &act).is_err());
            settle(&mut g);
            submit(&mut g, act);
            assert!(g.obj(id).tapped);
            assert!(!kw(&g, id, Keyword::Flying));
            settle(&mut g);
            assert!(kw(&g, id, Keyword::Flying));
            assert_eq!(stats(&g, id), (3, 4))
        }
        67 => {
            wear(&mut g, id, bear);
            attack(&mut g, A, &[bear]);
            until(&mut g, |x| {
                matches!(
                    x.pending(),
                    Decision::PickOptions { .. } | Decision::DeclareBlockers { .. }
                )
            });
            assert!(
                matches!(g.pending(), Decision::PickOptions { player: A, .. }),
                "{:?}",
                g.pending()
            );
            let mut no = g.clone();
            submit(&mut no, Action::yes(false));
            phase(&mut no, A, Step::Main2);
            assert_eq!(no.player(PlayerId(2)).life, 20);
            submit(&mut g, Action::yes(true));
            until(&mut g, |x| {
                matches!(x.pending(), Decision::DeclareBlockers { .. })
                    || x.step == Step::CombatDamage
            });
            let dup = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).token)
                .expect("missing myriad copy");
            assert_eq!(g.obj(dup).card.name, BEAR);
            assert!(g.obj(dup).tapped);
            phase(&mut g, A, Step::Main2);
            assert!(!g.battlefield.contains(&dup));
            assert_eq!(g.player(PlayerId(2)).life, 18);
            assert_eq!(g.player(B).life, 18);
        }
        72 => {
            assert_eq!(stats(&g, id), (2, 2));
            assert_eq!(stats(&g, end), (1, 1));
            assert_eq!(stats(&g, find(&g, ROCK)), (2, 2));
            cast(&mut g, A, "Bone Saw", vec![]);
            settle(&mut g);
            assert_eq!(stats(&g, id), (3, 3));
            let equipment = find(&g, "Bone Saw");
            bounce(&mut g, equipment);
            assert_eq!(stats(&g, id), (2, 2));
        }
        77 => {
            assert_eq!(stats(&g, id), (2, 2));
            assert_eq!(stats(&g, end), (2, 2));
            bounce(&mut g, end);
            assert_eq!(stats(&g, id), (1, 1));
            assert_eq!(stats(&g, find(&g, "Fixture Rat")), (2, 2));
        }
        _ => unreachable!(),
    }
}
