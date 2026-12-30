use super::*;
use mtg_engine::card::{CardType, Keyword, Supertype};
use std::sync::Arc;

fn model(g: &Game, kind: &str) -> Option<ObjectId> {
    match kind {
        "parallel" => None,
        "recruit" => Some(find(g, A, "Zone Legend")),
        "photo" | "frog" => Some(find(g, B, "Window White")),
        _ => Some(find(g, A, "Window White")),
    }
}

fn action(g: &Game, kind: &str, grave: bool, id: Option<ObjectId>) -> Action {
    let mut act = cast(g, grave, id.map(Target::Object));
    if kind == "kindle" && grave {
        if let Action::Cast { choices, .. } = &mut act {
            choices.cost_picks = vec![vec![
                find(g, A, "Module Elemental"),
                g.player(A).hand[0],
                g.player(A).hand[1],
            ]];
        }
    }
    act
}

fn temporary(g: &mut Game, id: ObjectId) {
    assert!(g.characteristics(id).has(&Keyword::Haste));
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
    advance(g, |s| s.step == Step::End);
    assert_eq!(g.stack.len(), 1);
    assert_eq!(g.stack[0].source, id);
    assert_eq!(g.player(B).life, 17);
    resolve(g);
    assert!(!g.battlefield.contains(&id));
}

pub(super) fn verify(db: &mut CardDb, p: &Printing, kind: &str, flash: &str) {
    for grave in [false, true] {
        let price = if grave {
            flash
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        let lands = token_mana::lands(price);
        let setup = |db: &mut CardDb, mana: &[&str], active: usize| {
            let mut mine = mana.to_vec();
            mine.extend(["Window White", "Module Elemental", "Zone Legend", RELIC]);
            let mut st = json!({"name":p.name,"players":[
            {"battlefield":mine,"library":vec!["Island";8]},
            {"hand":["Module Counter",KILL],"battlefield":["Window White",RITE],"library":vec!["Mountain";8]}],
            "start":{"active":active,"turn":4,"phase":"main1"}});
            let mut hand = vec!["Module Elemental", "Module Elemental"];
            if grave {
                st["players"][0]["graveyard"] = json!([p.name]);
            } else {
                hand.insert(0, p.name);
            }
            st["players"][0]["hand"] = json!(hand);
            let mut g = scenario::build(db, &serde_json::from_value(st).unwrap()).unwrap();
            for seat in [A, B] {
                let id = find(&g, seat, "Window White");
                let o = Arc::make_mut(&mut g.objects[id.0 as usize]);
                o.token = kind == "parallel";
                o.tapped = true;
                o.counters.insert(CounterKind::P1P1, 3);
            }
            g
        };
        let attempt = |g: &Game| action(g, kind, grave, model(g, kind));
        let wrong = vec![
            if lands.last() == Some(&"Island") {
                "Mountain"
            } else {
                "Island"
            };
            lands.len()
        ];
        for mana in [&lands[1..], &wrong[..]] {
            let mut short = setup(db, mana, 0);
            assert!(
                short.submit(A, attempt(&short)).is_err(),
                "{kind} {price} {mana:?}"
            );
            assert!(short.stack.is_empty());
        }
        let mut away = setup(db, &lands, 1);
        away.submit(B, Action::Pass).unwrap();
        let own = find(&away, A, "Window White");
        assert_eq!(
            away.clone()
                .submit(A, action(&away, kind, grave, Some(own)))
                .is_ok(),
            matches!(kind, "cackle" | "photo")
        );
        assert!(away
            .clone()
            .submit(
                A,
                action(&away, kind, grave, Some(find(&away, B, "Window White")))
            )
            .is_err());
        let mut g = setup(db, &lands, 0);
        let victim = model(&g, kind);
        let own = find(&g, A, "Window White");
        let enemy = find(&g, B, "Window White");
        if kind == "kindle" && grave {
            let act = attempt(&g);
            let (pool, count) = g.cost_pick_pool(A, &act, 0).unwrap();
            assert_eq!((pool.len(), count), (3, 3));
            for bad in [
                vec![pool[0], pool[1]],
                vec![pool[0], pool[1], pool[0]],
                vec![pool[0], pool[1], own],
            ] {
                let mut invalid = act.clone();
                if let Action::Cast { choices, .. } = &mut invalid {
                    choices.cost_picks = vec![bad];
                }
                assert!(g.clone().submit(A, invalid).is_err());
            }
        }
        if kind == "photo" {
            let mut copied = g.clone();
            let relic = find(&g, A, RELIC);
            copied
                .submit(A, action(&g, kind, grave, Some(relic)))
                .unwrap();
            resolve(&mut copied);
            let id = *copied.battlefield.last().unwrap();
            assert!(copied.obj(id).token && copied.obj(id).def.types.has(CardType::Artifact));
            assert_eq!(copied.copied_permanent(id), Some(relic));
        }
        if kind == "parallel" {
            assert!(victim.is_none());
            let mut zero = g.clone();
            for id in [own, enemy] {
                Arc::make_mut(&mut zero.objects[id.0 as usize]).token = false;
            }
            zero.submit(A, attempt(&zero)).unwrap();
            resolve(&mut zero);
            assert_eq!(zero.battlefield, g.battlefield);
        } else {
            for id in [own, enemy, find(&g, A, RELIC), find(&g, B, RITE)] {
                let ok = kind == "photo"
                    || (g.is_creature(id) && (g.obj(id).controller == A || kind == "frog"));
                assert_eq!(
                    g.clone()
                        .submit(A, action(&g, kind, grave, Some(id)))
                        .is_ok(),
                    ok,
                    "target {kind} {id:?}"
                );
            }
        }
        let before = g.battlefield.clone();
        g.submit(A, attempt(&g)).unwrap();
        let spell = g.stack[0].source;
        let mut counter = g.clone();
        counter.submit(A, Action::Pass).unwrap();
        counter
            .submit(
                B,
                Action::cast(counter.player(B).hand[0], vec![Target::Object(spell)]),
            )
            .unwrap();
        resolve(&mut counter);
        destination(&counter, p, grave);
        assert_eq!(before, counter.battlefield);
        if let Some(id) = victim {
            let mut invalid = g.clone();
            invalid.submit(A, Action::Pass).unwrap();
            invalid
                .submit(
                    B,
                    Action::cast(invalid.player(B).hand[1], vec![Target::Object(id)]),
                )
                .unwrap();
            resolve(&mut invalid);
            resolve(&mut invalid);
            destination(&invalid, p, grave);
            assert_eq!(invalid.battlefield.len() + 1, before.len());
            assert!(invalid.battlefield.iter().all(|id| before.contains(id)));
        }
        resolve(&mut g);
        destination(&g, p, grave);
        let made: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|id| !before.contains(id))
            .collect();
        assert_eq!(made.len(), if kind == "parallel" { 2 } else { 1 });
        for id in made {
            let orig = g.copied_permanent(id).unwrap();
            assert_eq!(g.clone_origin(id), Some(spell));
            let obj = g.obj(id);
            assert!(obj.token && !obj.tapped && obj.counters.is_empty());
            let seat = if kind == "parallel" {
                g.obj(orig).controller
            } else {
                A
            };
            assert_eq!((obj.controller, obj.owner), (seat, seat));
            assert_eq!(
                orig,
                victim.unwrap_or_else(|| find(&g, seat, "Window White"))
            );
            assert_eq!(obj.def.name, g.obj(orig).def.name);
            assert_eq!(obj.def.mana_cost, g.obj(orig).def.mana_cost);
            if kind == "frog" {
                assert_eq!(stats(&g, id), [1, 1, 0]);
                assert_eq!(obj.def.types.subtypes, vec!["Frog"]);
                assert_eq!(format!("{:?}", obj.def.colors), "[G]");
            } else if kind == "recruit" {
                assert_eq!(stats(&g, id), [1, 2, 0]);
                assert!(!obj.def.types.has_supertype(Supertype::Legendary));
                assert!(g.obj(orig).def.types.has_supertype(Supertype::Legendary));
            } else {
                assert_eq!(stats(&g, id), [3, 9, 0]);
            }
            if matches!(kind, "electro" | "kindle") {
                temporary(&mut g.clone(), id);
            } else {
                let mut later = g.clone();
                advance(&mut later, |s| s.turn == 5);
                assert!(later.battlefield.contains(&id));
            }
        }
        if kind == "kindle" {
            assert_eq!(g.player(A).hand.len(), 2);
            assert!(!g.obj(find(&g, A, "Module Elemental")).tapped);
        }
    }
}
