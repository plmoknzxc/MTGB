use super::*;
use mtg_engine::Zone;

fn paid(mut a: Action, x: u32, groups: Vec<Vec<ObjectId>>) -> Action {
    let Action::Activate { choices, .. } = &mut a else {
        panic!()
    };
    choices.x = x;
    choices.discard.clear();
    choices.sacrifice.clear();
    choices.cost_picks = groups;
    a
}

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let name = p.name;
    let mut field = vec![
        "Memnite",
        "Trial Blank",
        "Trial Eldrazi",
        "Island",
        "Swamp",
        "Mountain",
        "Forest",
    ];
    if kind != "lackey" {
        field.push(name);
    }
    let grave = if kind == "lackey" {
        vec![name, "Island"]
    } else {
        vec!["Trial Blank", "Memnite", "Island"]
    };
    let state = |f: &[&str], grave: &[&str], life: i32| {
        serde_json::from_value(json!({"name":name,"players":[
 {"life":life,"hand":["Trial Growth","Trial Mark","Trial Mark","Trial Remove","Forest","Trial Growth"],"battlefield":f,"graveyard":grave,"library":vec!["Island";8]},
 {"battlefield":["Trial Blank","Crown of Empires","Scepter of Empires"],"graveyard":["Memnite"],"library":vec!["Island";8]}],
 "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap()
    };
    let mut g = scenario::build(db, &state(&field, &grave, 20)).unwrap();
    let find = |g: &Game, n: &str, who| {
        *g.battlefield
            .iter()
            .chain(&g.player(who).graveyard)
            .find(|&&id| g.obj(id).owner == who && g.obj(id).card.name == n)
            .unwrap()
    };
    let id = find(&g, name, A);
    let own = find(&g, "Memnite", A);
    let second = find(&g, "Trial Blank", A);
    let other = find(&g, "Trial Blank", B);
    let eld = find(&g, "Trial Eldrazi", A);
    let yard = g.player(A).graveyard.clone();
    let hand = g.player(A).hand.clone();
    let act = activate(&g, id).unwrap_or_else(|| panic!("no activation: {name}"));
    if matches!(kind, "altar" | "basket" | "lackey") {
        let mut branch = g.clone();
        submit(&mut branch, "Trial Mark", Some(own));
        assert!(activate(&branch, id).is_none(), "{name}");
    }
    match kind {
        "evangel" | "weft" | "basket" => {
            let pool = if kind == "evangel" {
                vec![own, second]
            } else {
                yard[..2].to_vec()
            };
            if kind != "basket" {
                let bad = if kind == "evangel" {
                    vec![other, id, eld]
                } else {
                    vec![yard[2], g.player(B).graveyard[0], own]
                };
                for pick in bad {
                    assert!(
                        g.check_action(A, &paid(act.clone(), 1, vec![vec![pick]]))
                            .is_err(),
                        "{name} {pick:?}"
                    );
                }
                assert!(g
                    .check_action(A, &paid(act.clone(), 2, vec![vec![pool[0]; 2]]))
                    .is_err());
            }
            for x in 0..=if kind == "basket" { 5 } else { 2 } {
                let mut branch = g.clone();
                let picks = if x == 0 || kind == "basket" {
                    vec![]
                } else {
                    vec![pool[..x].to_vec()]
                };
                let a = paid(act.clone(), x as u32, picks);
                if x == 5 || kind == "weft" && x == 0 {
                    assert!(branch.check_action(A, &a).is_err(), "{name} {x}");
                    continue;
                }
                branch
                    .submit(A, a)
                    .unwrap_or_else(|e| panic!("{name} {x}: {e:?}"));
                assert_eq!(branch.stack.len(), 1);
                assert!(tokens(&branch).is_empty());
                if kind == "weft" {
                    assert_eq!(branch.player(A).graveyard.len(), 3 - x);
                    for &c in &pool[..x] {
                        assert_eq!(
                            branch.obj(branch.obj(c).moved_to.unwrap()).zone,
                            Zone::Exile
                        );
                    }
                } else {
                    assert!(!branch.battlefield.contains(&id));
                    let extra = if kind == "evangel" { x } else { 0 };
                    assert_eq!(branch.player(A).graveyard.len(), 4 + extra);
                    assert!(branch.battlefield.contains(&eld));
                }
                resolve(&mut branch);
                if kind == "weft" {
                    let made = tokens(&branch);
                    assert_eq!(made.len(), 1);
                    let v = branch.card_view(made[0]);
                    assert!(v.tapped);
                    assert_eq!(
                        (v.power, v.toughness),
                        (Some(2 * x as i32), Some(2 * x as i32))
                    );
                } else {
                    check_count(&mut branch, p, (x + usize::from(kind == "evangel")) as i32);
                }
            }
            return;
        }
        "altar" | "spark" => {
            let altar = kind == "altar";
            let (pool, n) = g.cost_pick_pool(A, &act, 0).unwrap();
            assert_eq!((pool, n), (hand.clone(), 1));
            let mut picks = vec![vec![hand[4]]];
            if altar {
                let poor = scenario::build(db, &state(&field, &grave, 1)).unwrap();
                assert!(activate(&poor, find(&poor, name, A)).is_none());
                assert!(g
                    .check_action(A, &paid(act.clone(), 0, vec![vec![hand[4]], vec![other]]))
                    .is_err());
                picks.push(vec![second]);
            }
            g.submit(A, paid(act, 0, picks)).unwrap();
            assert!(g.obj(id).tapped);
            assert_eq!(g.player(A).life, if altar { 18 } else { 20 });
            assert_eq!(g.player(A).hand.len(), 5);
            assert!(!g.player(A).hand.contains(&hand[4]));
            assert_eq!(g.battlefield.contains(&second), !altar);
        }
        "lackey" => {
            g.submit(A, act).unwrap();
            assert_eq!(g.obj(g.obj(id).moved_to.unwrap()).zone, Zone::Exile);
        }
        "zola" => {
            let below =
                scenario::build(db, &state(&field, &["Trial Blank", "Island"], 20)).unwrap();
            assert!(activate(&below, find(&below, name, A)).is_none());
            g.submit(A, act).unwrap();
        }
        "throne" => {
            for crown in [false, true] {
                for scepter in [false, true] {
                    let mut f = field.clone();
                    if crown {
                        f.push("Crown of Empires");
                    }
                    if scepter {
                        f.push("Scepter of Empires");
                    }
                    let mut branch = scenario::build(db, &state(&f, &grave, 20)).unwrap();
                    let src = find(&branch, name, A);
                    branch.submit(A, activate(&branch, src).unwrap()).unwrap();
                    if crown && scepter {
                        let mut lost = branch.clone();
                        let target = find(&lost, "Crown of Empires", A);
                        submit(&mut lost, "Trial Remove", Some(target));
                        resolve(&mut lost);
                        resolve(&mut lost);
                        check(&mut lost, p);
                    }
                    resolve(&mut branch);
                    check_count(&mut branch, p, if crown && scepter { 5 } else { 1 });
                }
            }
            return;
        }
        "counters" => {
            let mut none = g.clone();
            none.submit(A, act.clone()).unwrap();
            resolve(&mut none);
            check_count(&mut none, p, 0);
            for (spell, obj) in [
                ("Trial Growth", own),
                ("Trial Mark", own),
                ("Trial Mark", other),
            ] {
                submit(&mut g, spell, Some(obj));
                resolve(&mut g);
            }
            g.submit(A, act).unwrap();
            let mut one = g.clone();
            resolve(&mut one);
            check_count(&mut one, p, 1);
            submit(&mut g, "Trial Growth", Some(second));
            resolve(&mut g);
        }
        _ => panic!("{kind}"),
    }
    assert_eq!(g.stack.len(), 1);
    assert!(tokens(&g).is_empty());
    resolve(&mut g);
    check(&mut g, p);
    let made = tokens(&g)[0];
    if kind == "lackey" {
        assert!(g.can_block(other, own));
        assert!(!g.can_block(other, made));
    }
    if kind == "spark" {
        for _ in 0..40 {
            if !g.stack.is_empty() {
                break;
            }
            step(&mut g);
        }
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.stack[0].source, made);
        resolve(&mut g);
        assert!(!g.battlefield.contains(&made));
    }
}
