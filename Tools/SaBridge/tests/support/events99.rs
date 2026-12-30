use super::*;
use mtg_engine::decision::Purpose;

fn options(g: &mut Game, idx: usize) {
    g.submit(A, Action::PickOptions { picks: vec![idx] })
        .unwrap();
}
fn pick(g: &mut Game, cards: Vec<ObjectId>) {
    g.submit(A, Action::PickCards { cards }).unwrap();
}
pub(super) fn attack(g: &mut Game, id: ObjectId) {
    advance(g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
}
pub(super) fn fixture99(
    db: &mut CardDb,
    p: &Printing,
    field: Vec<&str>,
    hand: Vec<&str>,
    lib: Vec<&str>,
) -> Game {
    scenario::build(
        db,
        &serde_json::from_value(json!({"name":p.name,"players":[
        {"battlefield":field,"hand":hand,"library":lib},
        {"battlefield":["Module Rider","Module Bear"],"library":vec!["Island";24]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap()
}
pub(super) fn mana(p: &Printing) -> Vec<&'static str> {
    p.script.lines().nth(1).unwrap()[9..]
        .split_whitespace()
        .flat_map(|m| match m {
            "W" => vec!["Plains"],
            "U" => vec!["Island"],
            "B" => vec!["Swamp"],
            "R" => vec!["Mountain"],
            "G" => vec!["Forest"],
            n => vec!["Forest"; n.parse().unwrap()],
        })
        .collect()
}
fn cascade(db: &mut CardDb, p: &Printing) {
    let count = p.script.lines().filter(|s| *s == "K:Cascade").count();
    let mut field = mana(p);
    if p.script.contains("K:Affinity:Artifact") {
        field.remove(0);
        field.insert(0, "Module Relic");
        let short = fixture99(db, p, field[1..].to_vec(), vec![p.name], vec!["Forest"; 20]);
        assert!(!short
            .legal_actions_of_card(A, short.player(A).hand[0])
            .iter()
            .any(|a| matches!(a, Action::Cast { .. })));
    }
    for take in [false, true] {
        let mut g = fixture99(
            db,
            p,
            field.clone(),
            vec![p.name],
            vec![
                "Island",
                "Module Gain",
                "Module Gain",
                "Module Gain",
                "Module Gain",
                "Island",
            ],
        );
        play(&mut g, A, None);
        for _ in 0..6 {
            if !matches!(
                g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::TriggerOrder,
                    ..
                }
            ) {
                break;
            }
            let (who, act) = scenario::default_answer(&g).unwrap();
            g.submit(who, act).unwrap();
        }
        assert_eq!(g.stack.len(), count + 1);
        for i in 0..count {
            resolve(&mut g);
            let w = g.cast_window().unwrap();
            assert_eq!(g.obj(w.card).card.name, "Module Gain");
            let card = w.card;
            if take {
                let free = g
                    .legal_actions_of_card(A, card)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .unwrap();
                g.submit(A, free).unwrap();
                assert_eq!(g.stack.len(), count + 1 - i);
                resolve(&mut g);
                assert_eq!(g.player(A).life, 20 + 3 * (i as i32 + 1));
            } else {
                g.submit(A, Action::Pass).unwrap();
                assert!(g
                    .player(A)
                    .library
                    .iter()
                    .any(|&id| g.obj(id).moved_from == Some(card)));
                assert_eq!(g.player(A).life, 20);
            }
            assert_eq!(g.stack.len(), count - i);
        }
        resolve(&mut g);
        find(&g, p.name, A);
        assert_eq!(g.player(A).library.len(), if take { 6 - count } else { 6 });
    }
}
fn champion(db: &mut CardDb, p: &Printing) {
    let mut field = mana(p);
    field.extend([GIANT, "Module Bear"]);
    let mut g = fixture99(
        db,
        p,
        field,
        vec![p.name, "Module Kill"],
        vec!["Forest"; 12],
    );
    play(&mut g, A, None);
    resolve(&mut g);
    let source = find(&g, p.name, A);
    let other = find(&g, GIANT, A);
    resolve(&mut g);
    let mut no = g.clone();
    options(&mut no, 1);
    assert!(!no.battlefield.contains(&source) && no.battlefield.contains(&other));
    options(&mut g, 0);
    let Decision::PickCards {
        options,
        min: 0,
        max: 1,
        ..
    } = g.pending()
    else {
        panic!()
    };
    assert!(options.contains(&other) && !options.contains(&source));
    assert_eq!(
        options.contains(&find(&g, "Module Bear", A)),
        p.script.contains("K:Champion:Creature")
    );
    pick(&mut g, vec![other]);
    assert!(!g.battlefield.contains(&other) && g.battlefield.contains(&source));
    play(&mut g, A, Some(source));
    resolve(&mut g);
    resolve(&mut g);
    assert_ne!(find(&g, GIANT, A), other);
}
pub(super) fn amplify(db: &mut CardDb, p: &Printing) {
    let mut g = fixture99(
        db,
        p,
        mana(p),
        vec![p.name, GIANT, GIANT, "Forest"],
        vec!["Island"; 12],
    );
    play(&mut g, A, None);
    resolve(&mut g);
    let Decision::PickCards {
        options,
        min: 0,
        max: 2,
        purpose: Purpose::Reveal,
        ..
    } = g.pending()
    else {
        panic!("{:?}", g.pending())
    };
    for n in 0..=2 {
        let mut branch = g.clone();
        pick(&mut branch, options[..n].to_vec());
        assert_eq!(
            stats(&branch, find(&branch, p.name, A))[2],
            n as i32
                * if p.script.contains("K:Amplify:2") {
                    2
                } else {
                    1
                }
        );
        assert_eq!(branch.player(A).hand.len(), 3);
    }
}
fn enlist_responses(db: &mut CardDb, p: &Printing) {
    let mut g = fixture99(
        db,
        p,
        vec![p.name, GIANT],
        vec!["Module Growth", KILL, BEAR],
        vec!["Island"; 12],
    );
    let id = find(&g, p.name, A);
    let helper = find(&g, GIANT, A);
    let base = stats(&g, id)[0];
    g.submit(A, Action::cast(g.player(A).hand[2], vec![]))
        .unwrap();
    resolve(&mut g);
    attack(&mut g, id);
    let Decision::PickCards { options, .. } = g.pending() else {
        panic!()
    };
    assert_eq!(
        options,
        vec![helper],
        "summoning sick creature cannot enlist"
    );
    pick(&mut g, vec![helper]);
    assert_eq!(g.stack.len(), 1);
    assert_eq!(stats(&g, id)[0], base);
    assert!(g.stack[0].targets.is_empty());
    assert_eq!(g.obj(id).tapped, !p.script.contains("K:Vigilance"));
    let mut opponent = g.clone();
    opponent.submit(A, Action::Pass).unwrap();
    assert!(matches!(
        opponent.pending(),
        Decision::Priority { player: B }
    ));
    play(&mut g, A, Some(helper));
    assert_eq!(g.stack.len(), 2);
    resolve(&mut g);
    assert_eq!(stats(&g, helper)[0], 8);
    for remove in [false, true] {
        let mut branch = g.clone();
        if remove {
            play(&mut branch, A, Some(helper));
            resolve(&mut branch);
            assert!(!branch.battlefield.contains(&helper));
        }
        resolve(&mut branch);
        assert_eq!(stats(&branch, id)[0], base + 8);
        if !remove {
            play(&mut branch, A, Some(helper));
            resolve(&mut branch);
            assert_eq!(stats(&branch, id)[0], base + 8);
        }
    }
    if p.script.contains("K:Ward:2") {
        let mut ward = scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
           {"battlefield":[p.name],"library":["Forest"]},
           {"hand":[KILL],"battlefield":["Island","Island"],"library":["Island"]}],
           "start":{"turn":4,"active":1,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        let turtle = find(&ward, p.name, A);
        play(&mut ward, B, Some(turtle));
        assert_eq!(ward.stack.len(), 2);
        resolve(&mut ward);
        for pick in [0, 1] {
            let mut f = ward.clone();
            f.submit(B, Action::PickOptions { picks: vec![pick] })
                .unwrap();
            if !f.stack.is_empty() {
                resolve(&mut f)
            }
            assert_eq!(f.battlefield.contains(&turtle), pick == 1);
            assert_eq!(
                f.battlefield.iter().filter(|&&o| f.obj(o).tapped).count(),
                if pick == 0 { 2 } else { 0 }
            );
        }
    }
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let target = p.chain.unwrap().target;
    match target {
        "Cascade" => return cascade(db, p),
        "Champion" => return champion(db, p),
        "Amplify" => return amplify(db, p),
        _ => {}
    }
    let mut g = fixture99(db, p, vec![p.name, GIANT], vec![], vec!["Forest"; 20]);
    let source = find(&g, p.name, A);
    let power = stats(&g, source)[0];
    let helper = find(&g, GIANT, A);
    let defender = find(&g, "Module Rider", B);
    if target == "Provoke" {
        std::sync::Arc::make_mut(&mut g.objects[defender.0 as usize]).tapped = true;
    }
    attack(&mut g, source);
    match target {
        "Enlist" => {
            let Decision::PickCards {
                options,
                min: 0,
                max: 1,
                purpose: Purpose::Enlist,
                ..
            } = g.pending()
            else {
                panic!()
            };
            assert_eq!(options, vec![helper]);
            let mut no = g.clone();
            pick(&mut no, vec![]);
            assert!(!no.obj(helper).tapped && no.stack.is_empty());
            pick(&mut g, vec![helper]);
            enlist_responses(db, p);
            assert!(g.obj(helper).tapped);
            assert_eq!(g.stack.len(), 1);
            assert_eq!(stats(&g, source)[0], power);
            resolve(&mut g);
            assert_eq!(stats(&g, source)[0], power + 5);
            advance(&mut g, |s| s.turn == 5);
            assert_eq!(stats(&g, source)[0], power);
        }
        "Provoke" => {
            g.submit(
                A,
                Action::PickTargets {
                    targets: vec![Target::Object(defender)],
                },
            )
            .unwrap();
            resolve(&mut g);
            let mut no = g.clone();
            options(&mut no, 1);
            assert!(no.obj(defender).tapped);
            options(&mut g, 0);
            assert!(!g.obj(defender).tapped);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(defender, source)],
                },
            )
            .unwrap();
        }
        "Double team" => {
            resolve(&mut g);
            assert_eq!(g.player(A).hand.len(), 1);
            let copy = g.player(A).hand[0];
            assert_eq!(g.obj(copy).card.name, p.name);
            for id in [copy, source] {
                assert!(!format!("{:?}", g.characteristics(id).keywords).contains("DoubleTeam"));
            }
        }
        _ => panic!("{target}"),
    }
}
