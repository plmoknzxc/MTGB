//! Exercise both the printed additional cost and the cost of a permission.
use super::*;
use serde_json::json;

const A: PlayerId = PlayerId(0);

fn pick(g: &Game, sel: &Selection, key: &str) -> Answer {
    let m = menu(g, sel, false).unwrap();
    m.choices
        .into_iter()
        .find(|c| c.key == key)
        .unwrap_or_else(|| panic!("missing {key} in {}", m.message))
        .answer
}

fn card(id: ObjectId) -> String {
    format!("card:{}", id.0 + 1)
}

#[test]
fn sacrifice_for_draw_does_not_commit_the_first_legal_permanent() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut players = vec![json!({"battlefield":["Memnite"],"library":["Island"]}); seats];
        players[0] = json!({
            "hand":["Fanatical Offering"],
            "battlefield":["Swamp","Swamp","Memnite","Memnite"],
            "library":["Forest","Mountain","Plains"]
        });
        let spec = serde_json::from_value(json!({
            "name":"choose a sacrifice","players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let source = g.player(A).hand[0];
        let own: Vec<_> = g.battlefield.iter().copied()
            .filter(|&i| g.obj(i).controller == A && g.is_creature(i)).collect();
        let foreign = *g.battlefield.iter().find(|&&i| g.obj(i).controller != A).unwrap();
        let Answer::Pay(action) = pick(&g, &Selection::default(), &card(source)) else {
            panic!("auto-selected a sacrifice")
        };
        let mut sel = Selection { payment: Some(action), ..Default::default() };
        let m = menu(&g, &sel, false).unwrap();
        assert!(m.message.contains("牺牲"));
        assert_eq!(m.bottom, 1);
        assert!(m.choices.iter().all(|c| c.key != "ok" && c.key != card(foreign)));
        for &id in &own {
            assert!(matches!(pick(&g, &sel, &card(id)), Answer::Toggle(x) if x == id));
        }
        sel.cards.push(own[0]);
        assert!(matches!(pick(&g, &sel, "cancel"), Answer::HandMenu(None)));
        assert!(g.player(A).graveyard.is_empty() && g.stack.is_empty());
        sel.cards[0] = own[1];
        let Answer::Submit(action) = pick(&g, &sel, "ok") else { panic!() };
        let mut invalid = action.clone();
        if let Action::Cast { choices, .. } = &mut invalid {
            choices.cost_picks[0][0] = foreign;
        }
        assert!(g.clone().submit(A, invalid).is_err());
        g.submit(A, action).unwrap();
        assert!(g.is_on_battlefield(own[0]) && !g.is_on_battlefield(own[1]));
        assert!(g.is_on_battlefield(foreign));
        for _ in 0..seats {
            let who = g.pending().player().unwrap();
            g.submit(who, Action::Pass).unwrap();
        }
        assert_eq!(g.player(A).hand.len(), 2);
        assert!(g.battlefield.iter().any(|&i| g.obj(i).token && g.obj(i).card.name.contains("Map")));
    }
}

#[test]
fn breach_alone_never_submits_the_sample_exile() {
    let mut db = catalog_db(&[]);
    for n in [2, 3, 4] {
        let mut graveyard = vec!["Grizzly Bears", "Island", "Mountain", "Forest", "Plains"];
        graveyard.truncate(n + 1);
        let spec = serde_json::from_value(json!({"name":"Breach alone","players":[
            {"battlefield":["Underworld Breach", "Forest", "Forest"], "graveyard":graveyard},
            {"library":["Island"]}], "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let yard = &g.player(A).graveyard;
        let spell = *yard
            .iter()
            .find(|&&id| g.obj(id).card.name == "Grizzly Bears")
            .unwrap();
        if n == 2 {
            assert!(!menu(&g, &Selection::default(), false)
                .unwrap()
                .choices
                .iter()
                .any(|c| c.key == card(spell)));
            continue;
        }
        let Answer::Pay(action) = pick(&g, &Selection::default(), &card(spell)) else {
            panic!("permission skipped exile selection")
        };
        let mut sel = Selection {
            payment: Some(action),
            ..Default::default()
        };
        let m = menu(&g, &sel, false).unwrap();
        assert!(m.message.contains("放逐"), "{}", m.message);
        assert_eq!(m.bottom, 3);
        let other: Vec<_> = yard.iter().copied().filter(|&id| id != spell).collect();
        for &id in &other[n - 3..] {
            assert!(matches!(pick(&g, &sel, &card(id)), Answer::Toggle(x) if x == id));
            sel.cards.push(id);
        }
        let Answer::Submit(cast) = pick(&g, &sel, "ok") else {
            panic!()
        };
        g.submit(A, cast).unwrap();
        assert_eq!(g.player(A).exile.len(), 3);
        assert_eq!(g.player(A).graveyard, other[..n - 3]);
        for _ in 0..2 {
            let player = g.pending().player().unwrap();
            g.submit(player, Action::Pass).unwrap();
        }
        assert!(g
            .battlefield
            .iter()
            .any(|&id| g.obj(id).card.name == "Grizzly Bears"));
    }
}

#[test]
fn breach_keeps_the_bolt_target_until_payment() {
    let mut db = catalog_db(&[]);
    let spec = serde_json::from_value(json!({"name":"Breach and Bolt","players":[
        {"battlefield":["Underworld Breach", "Mountain"],
         "graveyard":["Lightning Bolt","Island","Mountain","Plains","Swamp"]},
        {"library":["Island"]}], "start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let yard = &g.player(A).graveyard;
    let spell = *yard
        .iter()
        .find(|&&id| g.obj(id).card.name == "Lightning Bolt")
        .unwrap();
    let mut next = pick(&g, &Selection::default(), &card(spell));
    for key in ["player:2", "ok"] {
        let Answer::CastPath(path) = next else {
            panic!("lost spell before {key}")
        };
        next = pick(&g, &path.selection(), key);
    }
    let Answer::Pay(action) = next else {
        panic!("missing payment")
    };
    let mut sel = Selection {
        payment: Some(action),
        ..Default::default()
    };
    for &id in yard.iter().filter(|&&id| id != spell).take(3) {
        assert!(matches!(pick(&g, &sel, &card(id)), Answer::Toggle(x) if x == id));
        sel.cards.push(id);
    }
    let Answer::Submit(cast) = pick(&g, &sel, "ok") else {
        panic!()
    };
    let opponent = PlayerId(1);
    let life = g.player(opponent).life;
    g.submit(A, cast).unwrap();
    assert_eq!(g.player(A).exile.len(), 3);
    for _ in 0..2 {
        let player = g.pending().player().unwrap();
        g.submit(player, Action::Pass).unwrap();
    }
    assert_eq!(g.player(opponent).life, life - 3);
}

#[test]
fn breach_and_village_rites_choose_both_costs_before_paying() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut players = vec![json!({"library":["Island"]}); seats];
        players[0] = json!({
            "battlefield":["Underworld Breach", "Swamp", "Grizzly Bears", "Memnite"],
            "graveyard":["Village Rites", "Island", "Mountain", "Forest", "Plains"],
            "library":["Island", "Swamp", "Swamp"]
        });
        let spec = serde_json::from_value(json!({"name":"Breach and Rites","players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let find = |ids: &[ObjectId], name: &str| {
            *ids.iter().find(|&&id| g.obj(id).card.name == name).unwrap()
        };
        let yard = &g.player(A).graveyard;
        let spell = find(yard, "Village Rites");
        let keep = find(yard, "Island");
        let sacrifice = find(&g.battlefield, "Memnite");
        let bear = find(&g.battlefield, "Grizzly Bears");
        let swamp = find(&g.battlefield, "Swamp");
        let exile: Vec<_> = yard
            .iter()
            .copied()
            .filter(|&id| id != spell && id != keep)
            .collect();
        let mut next = pick(&g, &Selection::default(), &card(spell));
        for step in 0..2 {
            let Answer::Pay(action) = next else {
                panic!("missing cost group {step}")
            };
            let mut sel = Selection {
                payment: Some(action),
                ..Default::default()
            };
            let m = menu(&g, &sel, false).unwrap();
            assert_eq!(m.kind, "InputSelectCardsFromList");
            let (picks, candidates) = if step == 0 {
                (exile.clone(), vec![keep, exile[0], exile[1], exile[2]])
            } else {
                (vec![sacrifice], vec![bear, sacrifice])
            };
            assert_eq!(m.bottom, picks.len());
            assert_eq!(
                m.choices
                    .iter()
                    .filter(|c| c.key.starts_with("card:"))
                    .count(),
                candidates.len()
            );
            for id in candidates {
                assert!(m.choices.iter().any(|c| c.key == card(id)));
            }
            for id in picks {
                assert!(!menu(&g, &sel, false)
                    .unwrap()
                    .choices
                    .iter()
                    .any(|c| c.key == "ok"));
                assert!(matches!(pick(&g, &sel, &card(id)), Answer::Toggle(x) if x == id));
                sel.cards.push(id);
            }
            assert!(matches!(pick(&g, &sel, "cancel"), Answer::HandMenu(None)));
            assert!(!g.obj(swamp).tapped && g.is_on_battlefield(sacrifice));
            assert!(g.player(A).exile.is_empty());
            let Answer::Pay(retry) = pick(&g, &Selection::default(), &card(spell)) else {
                panic!("cannot retry after cancellation")
            };
            let retry = Selection {
                payment: Some(retry),
                ..Default::default()
            };
            assert_eq!(menu(&g, &retry, false).unwrap().bottom, 3);
            next = pick(&g, &sel, "ok");
        }
        let Answer::Submit(cast) = next else {
            panic!("missing confirmation")
        };
        let mut short = cast.clone();
        let Action::Cast { choices, .. } = &mut short else {
            panic!()
        };
        choices.cost_picks[0].pop();
        assert!(g.check_action(A, &short).is_err());
        g.submit(A, cast).unwrap();
        assert!(g.obj(swamp).tapped && g.is_on_battlefield(bear));
        assert!(!g.is_on_battlefield(sacrifice));
        assert_eq!(g.player(A).exile.len(), 3);
        assert!(g.player(A).graveyard.contains(&keep));
        assert_eq!(g.player(A).hand.len(), 0);
        for _ in 0..seats {
            let player = g.pending().player().unwrap();
            g.submit(player, Action::Pass).unwrap();
        }
        assert_eq!(g.player(A).hand.len(), 2);
    }
}
