use super::*;
fn settle(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..120 {
        if done(g) {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("timeout {:?}", g.pending())
}
fn cast(g: &mut Game) {
    play(g, A, None);
    resolve(g);
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let c = p.chain.unwrap();
    let mut field = vec!["Snow-Covered Forest"; 10];
    field.extend([
        "Island", "Plains", "Swamp", "Swamp", "Mountain", "Forest", GIANT, BEAR,
    ]);
    let f = |db: &mut CardDb, hand: Vec<&str>| {
        events99::fixture99(
            db,
            p,
            field.clone(),
            hand,
            vec!["Island", "Forest", "Plains", "Swamp"],
        )
    };
    let mut g = f(db, vec![p.name, KILL, KILL]);
    let source = g.player(A).hand[0];
    let ally = find(&g, GIANT, A);
    let bear = find(&g, BEAR, A);
    match c.target {
        "Snow" => {
            let mut short =
                events99::fixture99(db, p, vec!["Forest"], vec![p.name], vec!["Island"; 10]);
            assert!(short
                .submit(A, Action::cast(short.player(A).hand[0], vec![]))
                .is_err());
            cast(&mut g);
            assert_eq!(stats(&g, find(&g, p.name, A)), [2, 2, 0]);
        }
        "Partner" => {
            let mut zero = events99::fixture99(db, p, vec![], vec![p.name], vec!["Island"; 10]);
            cast(&mut zero);
            let id = find(&zero, p.name, A);
            assert_eq!(stats(&zero, id), [0, 1, 0]);
            assert!(format!("{:?}", zero.characteristics(id).colors).contains('R'));
        }
        "Kicker" | "Blitz" => {
            let kicker = c.target == "Kicker";
            let mut plain = g.clone();
            cast(&mut plain);
            let id = find(&plain, p.name, A);
            assert_eq!(stats(&plain, id)[2], 0);
            assert!(!plain.attack_candidates().contains(&id));
            let act=g.legal_actions_of_card(A,source).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if if kicker {choices.kicked} else {choices.alt.is_some()})).unwrap();
            g.submit(A, act).unwrap();
            resolve(&mut g);
            let id = find(&g, p.name, A);
            if kicker {
                assert_eq!(stats(&g, id)[2], if c.cost == "4" { 4 } else { 1 });
            } else {
                assert!(g.attack_candidates().contains(&id));
                settle(&mut g, |s| s.turn == 5);
                assert_eq!(g.player(A).hand.len(), 3);
                assert!(g
                    .player(A)
                    .graveyard
                    .iter()
                    .any(|&i| g.obj(i).card.name == p.name));
            }
        }
        "Bottom" => {
            let bottom = g.player(A).library[0];
            let mut normal = g.clone();
            let until = |s: &Game| s.turn == 6 && s.player(A).hand.len() >= 4;
            settle(&mut normal, until);
            assert!(normal
                .player(A)
                .hand
                .iter()
                .all(|&i| normal.obj(i).moved_from != Some(bottom)));
            cast(&mut g);
            settle(&mut g, |s| s.turn == 6 && s.player(A).hand.len() >= 3);
            assert!(g
                .player(A)
                .hand
                .iter()
                .any(|&i| g.obj(i).moved_from == Some(bottom)));
        }
        "ZeroToughness" => {
            cast(&mut g);
            assert!(g.battlefield.iter().all(|&i| g.obj(i).card.name != p.name));
            assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, p.name);
            let mut buff = events99::fixture99(
                db,
                p,
                vec!["Forest", "Forest", "Forest", "Module Lord"],
                vec![p.name],
                vec!["Island"; 10],
            );
            cast(&mut buff);
            assert_eq!(stats(&buff, find(&buff, p.name, A)), [9, 1, 0]);
        }
        "Shield" => {
            cast(&mut g);
            let id = find(&g, p.name, A);
            for survives in [true, false] {
                let mut s = if survives { g.clone() } else { g };
                let owner = A;
                let k = s
                    .player(owner)
                    .hand
                    .iter()
                    .copied()
                    .find(|&i| s.obj(i).card.name == KILL)
                    .unwrap();
                if owner == B {
                    s.submit(A, Action::Pass).unwrap();
                }
                s.submit(owner, Action::cast(k, vec![Target::Object(id)]))
                    .unwrap();
                resolve(&mut s);
                assert_eq!(s.battlefield.contains(&id), survives);
                g = s;
            }
        }
        "Revolt" => {
            let mut no = g.clone();
            cast(&mut no);
            assert_eq!(stats(&no, find(&no, p.name, A)), [1, 2, 0]);
            g.submit(
                A,
                Action::cast(g.player(A).hand[2], vec![Target::Object(bear)]),
            )
            .unwrap();
            resolve(&mut g);
            cast(&mut g);
            assert_eq!(stats(&g, find(&g, p.name, A)), [2, 3, 1]);
        }
        "Devour" => {
            cast(&mut g);
            let Decision::PickCards { options, .. } = g.pending() else {
                panic!()
            };
            let all = p.name.starts_with("Shimatsu");
            let land = find(&g, "Island", A);
            assert_eq!(options.contains(&land), all);
            for take in 0..=2 {
                let mut v = g.clone();
                v.submit(
                    A,
                    Action::PickCards {
                        cards: vec![ally, if all { land } else { bear }][..take].to_vec(),
                    },
                )
                .unwrap();
                assert_eq!(v.battlefield.contains(&ally), take == 0);
                if all && take == 0 {
                    assert!(v
                        .battlefield
                        .iter()
                        .all(|&id| v.obj(id).card.name != p.name));
                } else {
                    assert_eq!(
                        stats(&v, find(&v, p.name, A))[2],
                        take as i32 * if all { 1 } else { 2 }
                    );
                }
            }
        }
        "Graft" => {
            let mut s = f(db, vec![p.name, BEAR]);
            cast(&mut s);
            let id = find(&s, p.name, A);
            assert_eq!(stats(&s, id), [1, 1, 1]);
            cast(&mut s);
            resolve(&mut s);
            for pick in [0, 1] {
                let mut v = s.clone();
                v.submit(A, Action::PickOptions { picks: vec![pick] })
                    .unwrap();
                assert_eq!(v.battlefield.contains(&id), pick == 1);
                assert_eq!(
                    v.battlefield
                        .iter()
                        .filter(|&&i| stats(&v, i)[2] == 1 && i != id)
                        .count(),
                    1 - pick
                );
            }
        }
        "Increment" => {
            let mut s = f(db, vec![p.name, RELIC, "Module Cost"]);
            cast(&mut s);
            let id = find(&s, p.name, A);
            cast(&mut s);
            assert!(s.stack.is_empty());
            assert_eq!(stats(&s, id)[2], 0);
            play(&mut s, A, None);
            assert_eq!(s.stack.len(), 2);
            resolve(&mut s);
            assert_eq!(stats(&s, id)[2], 1);
        }
        "Provoke" => {
            events99::amplify(db, p);
            events99::verify(db, p);
        }
        "Cascade" => {
            events99::verify(db, p);
            let mut s = events99::fixture99(db, p, vec![p.name, GIANT], vec![], vec!["Island"; 8]);
            let i = find(&s, GIANT, A);
            events99::attack(&mut s, i);
            resolve(&mut s);
            assert_eq!(stats(&s, i)[0], 6);
        }
        "Mobilize" => {
            let mut s = events99::fixture99(db, p, vec![p.name], vec![], vec!["Island"; 8]);
            let i = find(&s, p.name, A);
            events99::attack(&mut s, i);
            resolve(&mut s);
            let created: Vec<_> = s
                .battlefield
                .iter()
                .copied()
                .filter(|&i| s.obj(i).token)
                .collect();
            let count = c.cost.parse::<usize>().unwrap();
            assert_eq!(created.len(), count);
            for &id in &created {
                assert!(s.obj(id).tapped);
                assert_eq!(stats(&s, id), [1, 1, 0]);
            }
            settle(&mut s, |s| s.turn == 5);
            assert!(created.iter().all(|i| !s.battlefield.contains(i)));
        }
        _ => panic!("{}", c.target),
    }
}
