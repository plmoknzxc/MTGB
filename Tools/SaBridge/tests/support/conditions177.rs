fn use_removal(g: &mut Game, spell: &str, obj: ObjectId) {
    let id = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).def.name == spell)
        .unwrap();
    g.submit(A, Action::cast(id, vec![Target::Object(obj)]))
        .unwrap();
    step(g);
    step(g);
}
fn kill(g: &mut Game, obj: ObjectId) {
    use_removal(g, "Module Kill", obj)
}
fn evict(g: &mut Game, obj: ObjectId) {
    use_removal(g, "Module Evict", obj)
}

fn test_split(g: &mut Game) {
    let spell = Action::cast(*g.player(A).hand.last().unwrap(), vec![]);
    let ability = find(g, "Prodigal Sorcerer", A);
    assert!(g.check_action(A, &spell).is_err());
    assert!(!g
        .legal_actions_of_card(A, ability)
        .iter()
        .any(|a| matches!(a, Action::Activate { .. })));
    assert!(!g.legal_mana_actions(A, &|_| true).is_empty());
    let mut after = g.clone();
    until(&mut after,|s|s.stack.is_empty()&&matches!(s.pending(),Decision::Priority{player:A}));
    assert!(after.check_action(A, &spell).is_ok());
    assert!(after
        .legal_actions_of_card(A, ability)
        .iter()
        .any(|a| matches!(a, Action::Activate { .. })));
}

fn condition_case(g: &mut Game, ev: &str, id: ObjectId, effects: &[&str]) {
    if ev == "discount" {
        let id_of = |n: &str| {
            *g.player(A)
                .hand
                .iter()
                .find(|&&o| g.obj(o).def.name == n)
                .unwrap()
        };
        let draw = Action::cast(id_of("Divination"), vec![]);
        let bear = Action::cast(id_of("Runeclaw Bear"), vec![]);
        let mut short = g.clone();
        let keep = [find(g, "Island", A), find(g, "Forest", A)];
        for &o in &g.battlefield {
            if !keep.contains(&o) {
                std::sync::Arc::make_mut(&mut short.objects[o.0 as usize]).tapped = true;
            }
        }
        assert!(short.check_action(A, &draw).is_ok());
        assert!(short.check_action(A, &bear).is_ok());
        std::sync::Arc::make_mut(&mut short.objects[keep[1].0 as usize]).tapped = true;
        assert!(short.check_action(A, &draw).is_err());
        std::sync::Arc::make_mut(&mut short.objects[keep[1].0 as usize]).tapped = false;
        std::sync::Arc::make_mut(&mut short.objects[keep[0].0 as usize]).tapped = true;
        assert!(short.check_action(A, &bear).is_err());
        return;
    }
    let base = if ev == "own" {
        let mut away = g.clone();
        until(&mut away, |x| x.active == B && x.step == Step::Main1);
        away
    } else {
        g.clone()
    };
    let check = |s: &Game, active: bool| {
        for &e in effects {
            if let Some(pair) = e.strip_prefix('p') {
                let (x, y) = pair.split_once('/').unwrap();
                let (a, b, c) = state(&base, id);
                assert_eq!(
                    state(s, id),
                    (
                        a + i32::from(active) * x.parse::<i32>().unwrap(),
                        b + i32::from(active) * y.parse::<i32>().unwrap(),
                        c
                    )
                );
            } else if e.starts_with(char::is_uppercase) {
                assert_eq!(has(s, id, e), active, "{e}");
            }
        }
    };
    check(&base, false);
    match ev {
        "swing" => {
            until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            check(g, false);
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            check(g, true);
            until(g, |s| s.step == Step::Main2);
            check(g, false);
        }
        "own" => {
            check(g, true);
            until(g, |s| s.active == B);
            check(g, false);
            until(g, |s| s.active == A);
            check(g, true);
        }
        "threshold" | "delirium" => {
            kill(g, find(&base, "Bone Saw", A));
            check(g, true);
            let art = *g
                .player(A)
                .graveyard
                .iter()
                .find(|&&x| g.obj(x).def.name == "Bone Saw")
                .unwrap();
            if ev == "threshold" {
                step(g);
                g.submit(
                    B,
                    Action::cast(g.player(B).hand[2], vec![Target::Object(art)]),
                )
                .unwrap();
                step(g);
                step(g);
                assert_eq!(g.player(A).graveyard.len(), 6);
            } else {
                use_removal(g, "Module Exile", art);
            }
            check(g, false);
        }
        _ => unreachable!(),
    }
}

fn vivid(db: &mut CardDb, p: &Printing) {
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({"name":p.name,"players":[
 {"hand":[p.name],"library":vec!["Forest";10]},{"library":vec!["Forest";10]}],
 "start":{"turn":3,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap();
    let action = g
        .legal_actions_of_card(A, g.player(A).hand[0])
        .into_iter()
        .find(|a| matches!(a, Action::PlayLand { .. }))
        .unwrap();
    g.submit(A, action).unwrap();
    let id = find(&g, p.name, A);
    let count = |s: &Game| {
        s.obj(id)
            .counters
            .get(&CounterKind::Named("CHARGE".into()))
            .copied()
            .unwrap_or_default()
    };
    assert!(g.obj(id).tapped && count(&g) == 2);
    assert!(g.legal_mana_actions(A, &|o| o == id).is_empty());
    let color = match p.name {
        "Vivid Crag" => 3,
        "Vivid Grove" => 4,
        "Vivid Marsh" => 2,
        "Vivid Creek" => 1,
        "Vivid Meadow" => 0,
        _ => panic!(),
    };
    for n in (0..=2).rev() {
        let turn = g.turn + 2;
        until(&mut g, |s| s.turn == turn && s.step == Step::Main1);
        assert_eq!(count(&g), n);
        let mut choices = std::collections::HashSet::new();
        let mut next = None;
        for act in g.legal_mana_actions(A, &|o| o == id) {
            let mut fork = g.clone();
            fork.submit(A, act).unwrap();
            assert!(fork.obj(id).tapped);
            let mana = fork.player(A).pool.counts();
            assert_eq!(mana.iter().sum::<u32>(), 1);
            let i = mana.iter().position(|&k| k == 1).unwrap();
            let spent = n - count(&fork);
            assert!(choices.insert((spent, i)));
            if spent == 1 {
                next = Some(fork);
            }
        }
        let mut all = std::collections::HashSet::from([(0, color)]);
        if n > 0 {
            all.extend((0..5).map(|i| (1, i)));
            g = next.unwrap();
        }
        assert_eq!(all, choices);
    }
}
