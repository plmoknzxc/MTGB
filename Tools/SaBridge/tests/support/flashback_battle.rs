use super::*;
use mtg_engine::card::Keyword;

fn aim(g: &Game, grave: bool, kind: &str, ids: &[ObjectId]) -> Action {
    let mut action = cast(g, grave, None);
    if let Action::Cast { choices, .. } = &mut action {
        let split = kind == "winter";
        choices.targets = vec![vec![]; if split { 2 } else { 1 }];
        for &id in ids {
            choices.targets[usize::from(split && g.obj(id).controller != A)]
                .push(Target::Object(id));
        }
    }
    action
}

fn combat(g: &mut Game, atk: ObjectId, guard: ObjectId, kind: &str) {
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(atk, Target::Player(B))],
        },
    )
    .unwrap();
    if kind!="allure" {
        assert!(!g.can_block(guard,atk));
        advance(g, |s|s.step==Step::Main2);
        assert_eq!(g.player(B).life, if kind=="traitor" {16} else {17});
        return;
    }
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    for blocks in [vec![], vec![(guard, atk)]] {
        let expected = blocks.is_empty() != (kind == "allure");
        let mut fight = g.clone();
        assert_eq!(
            fight.submit(B, Action::DeclareBlockers { blocks }).is_ok(),
            expected,
            "blocking {kind}"
        );
        if expected && kind == "allure" {
            advance(&mut fight, |s| s.step == Step::Main2);
            assert!(!fight.battlefield.contains(&guard));
            assert!(fight.battlefield.contains(&atk));
        }
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing, kind: &str, flash: &str) {
    let multi = matches!(
        kind,
        "predict" | "winter" | "clutches" | "dread" | "travel" | "abandon" | "temporal"
    );
    for grave in [false, true] {
        let price = if grave {
            flash.split(':').next().unwrap()
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        let lands = token_mana::lands(price);
        let build = |db: &mut CardDb, mana: &[&str], active: usize| {
            let mut field = mana.to_vec();
            field.extend(["Window White", "Window Black", RELIC]);
            let mut st = json!({"name":p.name,"players":[
             {"battlefield":field,"library":vec!["Forest";12]},
             {"hand":["Module Counter",KILL,KILL],"battlefield":["Window White","Window Elf",RITE],"library":vec!["Island";12]}],
             "start":{"active":active,"turn":4,"phase":"main1"}});
            st["players"][0][if grave { "graveyard" } else { "hand" }] = json!([p.name]);
            scenario::build(db, &serde_json::from_value(st).unwrap()).unwrap()
        };
        let targets = |g: &Game| {
            let x = find(g, A, "Window White");
            let y = find(g, A, "Window Black");
            let u = find(g, B, "Window White");
            let v = find(g, B, "Window Elf");
            match kind {
                "winter" => vec![x, u],
                "clutches" | "dread" | "abandon" => vec![u, v],
                "sever" => vec![u],
                _ if multi => vec![x, y],
                _ => vec![x],
            }
        };
        let wrong = vec![
            if lands.last() == Some(&"Island") {
                "Swamp"
            } else {
                "Island"
            };
            lands.len()
        ];
        for mana in [&lands[1..], &wrong[..]] {
            let mut g = build(db, mana, 0);
            assert!(
                g.submit(A, aim(&g, grave, kind, &targets(&g))).is_err(),
                "{kind} {price} {mana:?}"
            );
            assert!(g.stack.is_empty() && g.battlefield.iter().all(|&id| !g.obj(id).tapped));
        }
        if grave && kind == "dominance" {
            for n in [4, 5] {
                let mut g = build(db, &lands[n..], 0);
                g.add_commander(A, db.get("Module Multi").unwrap());
                g.add_commander(A, db.get("Module Spirit4").unwrap());
                g.add_commander(B, db.get("Module Spirit8").unwrap());
                assert_eq!(
                    g.submit(A, aim(&g, true, kind, &targets(&g))).is_ok(),
                    n == 4
                );
            }
        }
        let mut away = build(db, &lands, 1);
        away.submit(B, Action::Pass).unwrap();
        assert_eq!(
            away.submit(A, aim(&away, grave, kind, &targets(&away)))
                .is_ok(),
            p.script.contains("Types:Instant")
        );
        let mut g = build(db, &lands, 0);
        let (x, y, u, v) = (
            find(&g, A, "Window White"),
            find(&g, A, "Window Black"),
            find(&g, B, "Window White"),
            find(&g, B, "Window Elf"),
        );
        let ids = targets(&g);
        let action = |list: &[ObjectId]| aim(&g, grave, kind, list);
        assert!(g.clone().submit(A, action(&[find(&g, B, RITE)])).is_err());
        assert!(g.clone().submit(A, action(&[x, x])).is_err());
        assert!(g.clone().submit(A, action(&[x, y, u])).is_err());
        assert_eq!(
            g.clone().submit(A, action(&[u])).is_ok(),
            !matches!(kind, "temporal" | "dream" | "blink" | "glory")
        );
        assert_eq!(
            g.clone().submit(A, action(&[])).is_ok(),
            multi && !matches!(kind, "predict" | "temporal")
        );
        if multi {
            assert_eq!(
                g.clone().submit(A, action(&[x, y])).is_ok(),
                kind != "winter"
            );
            assert_eq!(
                g.clone().submit(A, action(&[x, u])).is_ok(),
                kind != "temporal"
            );
            if kind != "temporal" {
                for id in [x, u] {
                    let mut one = g.clone();
                    one.submit(A, action(&[id])).unwrap();
                    resolve(&mut one);
                    if kind == "winter" {
                        assert_eq!(stats(&one, x)[2], i32::from(id == x));
                        assert_eq!(one.obj(u).tapped, id == u);
                    }
                    destination(&one, p, grave);
                }
            }
        }
        if kind == "respite" {
            let mut other = g.clone();
            other.submit(A, action(&[u])).unwrap();
            resolve(&mut other);
            let next = find(&other, B, "Window White");
            assert_ne!(u, next);
            assert!(other.obj(next).tapped);
            assert_eq!(stats(&other, next), [3, 9, 0]);
        }
        let act = action(&ids);
        if matches!(kind, "seize" | "dream" | "blink" | "respite" | "temporal") {
            std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).tapped = true;
        }
        if kind == "dominance" {
            std::sync::Arc::make_mut(&mut g.objects[x.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 2);
        }
        g.submit(A, act).unwrap();
        let mut counter = g.clone();
        counter.submit(A, Action::Pass).unwrap();
        counter
            .submit(
                B,
                Action::cast(
                    counter.player(B).hand[0],
                    vec![Target::Object(counter.stack[0].source)],
                ),
            )
            .unwrap();
        resolve(&mut counter);
        destination(&counter, p, grave);
        assert_eq!(counter.battlefield, g.battlefield);
        for n in 1..=ids.len() {
            let mut hit = g.clone();
            for &id in &ids[..n] {
                hit.submit(A, Action::Pass).unwrap();
                hit.submit(
                    B,
                    Action::cast(hit.player(B).hand[1], vec![Target::Object(id)]),
                )
                .unwrap();
                resolve(&mut hit);
            }
            resolve(&mut hit);
            destination(&hit, p, grave);
            if n == ids.len() {
                assert_eq!(stats(&hit, y)[2], 0);
                if kind == "sever" {
                    assert!(hit.battlefield.contains(&x));
                }
            } else {
                match kind {
                    "predict" | "travel" => assert_eq!(stats(&hit, y)[2], 1),
                    "dread" => assert!(hit.obj(v).tapped),
                    "winter" => assert!(hit.obj(u).tapped),
                    "abandon" | "clutches" => combat(&mut hit, x, v, kind),
                    "temporal" => assert!(!hit.battlefield.contains(&y)),
                    _ => unreachable!(),
                }
            }
        }
        resolve(&mut g);
        destination(&g, p, grave);
        match kind {
            "predict" | "travel" | "glory" => {
                assert_eq!(stats(&g, x), [4, 10, 1]);
                assert_eq!(stats(&g, y)[2], i32::from(kind != "glory" || grave));
                assert_eq!(stats(&g, u)[2], 0);
            }
            "winter" => {
                assert_eq!(stats(&g, x), [4, 10, 1]);
                assert!(!g.obj(x).tapped && g.obj(u).tapped);
                advance(&mut g, |s| s.turn == 5 && s.step == Step::Main1);
                assert!(g.obj(u).tapped);
                advance(&mut g, |s| s.turn == 7 && s.step == Step::Main1);
                assert!(!g.obj(u).tapped);
            }
            "dread" => assert!(g.obj(u).tapped && g.obj(v).tapped && !g.obj(x).tapped),
            "dominance" => assert_eq!(stats(&g, x), [9, 15, 6]),
            "ignition" => {
                assert_eq!(stats(&g, x), [5, 11, 2]);
                for kw in [
                    Keyword::Vigilance,
                    Keyword::Trample,
                    Keyword::Lifelink,
                    Keyword::Indestructible,
                    Keyword::Haste,
                ] {
                    assert!(g.characteristics(x).has(&kw));
                }
                advance(&mut g, |s| s.turn == 5);
                assert_eq!(stats(&g, x), [5, 11, 2]);
                assert!(!g.characteristics(x).has(&Keyword::Vigilance));
            }
            "sever" => {
                for (seat, id) in [(A, x), (B, u)] {
                    assert!(g.player(seat).exile.contains(&g.obj(id).moved_to.unwrap()));
                }
                assert!(g.battlefield.contains(&y) && g.battlefield.contains(&v));
            }
            "dream" | "blink" | "respite" | "temporal" => {
                if kind == "temporal" {
                    for id in [x, y] {
                        assert!(g.player(A).exile.contains(&g.obj(id).moved_to.unwrap()));
                    }
                    advance(&mut g, |s| s.step == Step::End);
                    assert_eq!(g.stack.len(), 1);
                    resolve(&mut g);
                    assert_ne!(find(&g, A, "Window Black"), y);
                }
                let next = find(&g, A, "Window White");
                assert_ne!(x, next);
                assert!(!g.obj(next).tapped);
                assert_eq!(
                    stats(&g, next)[2],
                    i32::from(matches!(kind, "dream" | "respite"))
                );
            }
            "seize" => {
                assert!(!g.obj(x).tapped);
                for step in [
                    Step::BeginCombat,
                    Step::Main2,
                    Step::BeginCombat,
                    Step::Main2,
                    Step::End,
                ] {
                    advance(&mut g, |s| s.step == step);
                    assert_eq!(g.turn, 4);
                }
            }
            "allure" | "dodge" | "traitor" | "clutches" | "abandon" => {
                if kind == "traitor" {
                    assert_eq!(stats(&g, x), [4, 9, 0]);
                    assert_eq!(format!("{:?}", g.characteristics(x).colors), "[B]");
                }
                combat(&mut g.clone(), x, u, kind);
                advance(&mut g, |s| s.turn == 6 && s.step == Step::Main1);
                assert_eq!(stats(&g, x), [3, 9, 0]);
                assert!(g.can_block(u,x));
                assert_eq!(format!("{:?}", g.characteristics(x).colors), "[W]");
            }
            _ => unreachable!(),
        }
    }
}
