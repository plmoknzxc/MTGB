//! Additional client choices and payment boundaries for four alternative casts.
use super::*;
use practice::{Answer, Selection};

pub(super) fn check(r: &Value) {
    match name(r) {
        "New Generation's Technique" | "Splinter's Technique" => sneak(r),
        "Transporter Malfunction" => recast(r, false, false),
        "Wild Ride" => {
            recast(r, true, false);
            recast(r, true, true);
        }
        _ => {}
    }
}
fn key(id: ObjectId) -> String {
    format!("card:{}", id.0 + 1)
}
fn answer(g: &Game, s: &Selection, key: &str) -> Answer {
    let m = practice::menu(g, s, false).unwrap();
    let keys: Vec<_> = m.choices.iter().map(|v| v.key.clone()).collect();
    m.choices
        .into_iter()
        .find(|v| v.key == key)
        .unwrap_or_else(|| panic!("{} {key} {keys:?}", m.message))
        .answer
}

fn short_on_mana(g: &Game, card: ObjectId, land: &str) {
    let mut poor = g.clone();
    let source = find(g, land);
    std::sync::Arc::make_mut(&mut poor.objects[source.0 as usize]).tapped = true;
    assert!(poor.legal_actions_of_card(A, card).is_empty());
}
fn sneak(r: &Value) {
    let lands = name(r) == "New Generation's Technique";
    let mut g = variant(r, |v| {
        v[0]["battlefield"] = if lands {
            json!(["Forest", "Forest", "Forest", BEAR, FLY, "Memnite"])
        } else {
            json!(["Swamp", "Swamp", BEAR, FLY, "Memnite"])
        };
        v[0]["library"] = json!(["Storm Crow", "Mountain", "Island", "Grizzly Bears"]);
        v[1]["battlefield"] = json!([FOE]);
    });
    let card = g.player(A).hand[0];
    let bear = find(&g, BEAR);
    let fly = find(&g, FLY);
    let blocker = find(&g, FOE);
    assert!(g.legal_actions_of_card(A, card).is_empty());
    until(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        &mut g,
        Action::DeclareAttackers {
            attackers: vec![(bear, Target::Player(B)), (fly, Target::Player(B))],
        },
    );
    assert!(g.legal_actions_of_card(A, card).is_empty());
    until(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    submit(
        &mut g,
        Action::DeclareBlockers {
            blocks: vec![(blocker, bear)],
        },
    );
    settle(&mut g);
    assert_eq!(g.step, Step::DeclareBlockers);
    short_on_mana(&g, card, if lands { "Forest" } else { "Swamp" });
    let Answer::HandMenu(Some(source)) = answer(&g, &Selection::default(), &key(card)) else {
        panic!("missing sneak menu")
    };
    assert_eq!(source, card);
    let menu = practice::menu(
        &g,
        &Selection {
            hand_menu: Some(card),
            ..Default::default()
        },
        false,
    )
    .unwrap();
    let mut offers = menu
        .choices
        .into_iter()
        .filter(|v| v.label.contains("奇袭"));
    let offer = offers.next().unwrap();
    assert!(offers.next().is_none());
    let Answer::Submit(cast) = offer.answer else {
        panic!("missing sneak action")
    };
    assert!(matches!(&cast,Action::Cast{choices,..} if choices.cost_picks==[vec![fly]]));
    submit(&mut g, cast);
    assert!(g.battlefield.contains(&bear));
    assert_eq!(count(&g, &g.player(A).hand, FLY), 1);
    assert_eq!(
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
            .count(),
        if lands { 4 } else { 3 }
    );
    let wanted = if lands {
        vec!["Island", "Mountain"]
    } else {
        vec!["Storm Crow"]
    };
    for _ in 0..32 {
        if settled(&g) {
            break;
        }
        let a = match g.pending() {
            Decision::PickCards { options, .. } => Action::PickCards {
                cards: options
                    .into_iter()
                    .filter(|&id| wanted.contains(&g.obj(id).card.name.as_str()))
                    .collect(),
            },
            Decision::PickOptions { .. } => Action::PickOptions { picks: vec![0] },
            _ => Action::Pass,
        };
        submit(&mut g, a);
    }
    assert!(settled(&g));
    assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
    for n in wanted {
        if lands {
            assert!(g.obj(find(&g, n)).tapped)
        } else {
            assert_eq!(count(&g, &g.player(A).hand, n), 1)
        }
    }
}
fn recast(r: &Value, harmonize: bool, full: bool) {
    let mut g = variant(r, |v| {
        v[0]["graveyard"] = json!([name(r)]);
        v[0]["hand"] = json!([]);
        let mut field = vec![BEAR, FLY];
        field.extend(vec![
            "Mountain";
            if !harmonize {
                6
            } else if full {
                5
            } else {
                3
            }
        ]);
        v[0]["battlefield"] = json!(field);
        v[1]["battlefield"] = json!([FOE]);
    });
    let card = g.player(A).graveyard[0];
    if !full {
        short_on_mana(&g, card, "Mountain");
    }
    let payer = find(&g, FLY);
    let target = find(&g, BEAR);
    let Answer::Aim(id, true) = answer(&g, &Selection::default(), &key(card)) else {
        panic!("missing aim")
    };
    assert_eq!(id, card);
    let aim = Selection {
        aiming: Some((card, true)),
        ..Default::default()
    };
    let wanted = if harmonize {
        key(target)
    } else {
        "player:2".to_string()
    };
    let Answer::Pay(action) = answer(&g, &aim, &wanted) else {
        panic!("missing payment dialog")
    };
    let mut selection = Selection {
        payment: Some(action),
        ..Default::default()
    };
    let m = practice::menu(&g, &selection, false).unwrap();
    for id in [payer, target] {
        assert!(m.choices.iter().any(|c| c.key == key(id)));
    }
    assert!(!m
        .choices
        .iter()
        .any(|c| c.key == key(find(&g, FOE)) || c.key == key(find(&g, "Mountain"))));
    assert_eq!(m.choices.iter().any(|c| c.key == "ok"), full);
    if !full {
        assert!(matches!(answer(&g,&selection,&key(payer)),Answer::Toggle(x) if x==payer));
        selection.cards.push(payer);
    }
    let Answer::Submit(cast) = answer(&g, &selection, "ok") else {
        panic!("missing paid action")
    };
    submit(&mut g, cast);
    if harmonize {
        assert_eq!(g.obj(payer).tapped, !full)
    } else {
        assert_eq!(count(&g, &g.player(A).hand, FLY), 1)
    }
    assert!(g
        .battlefield
        .iter()
        .filter(|&&id| g.obj(id).card.name == "Mountain")
        .all(|&id| g.obj(id).tapped));
    settle(&mut g);
    assert_eq!(count(&g, &g.player(A).exile, name(r)), 1);
    assert!(g.player(A).graveyard.is_empty());
    if harmonize {
        assert_eq!(stats(&g, target), (5, 2));
        assert!(kw(&g, target, Keyword::Haste));
    } else {
        assert_eq!(g.player(B).life, 37)
    }
}
