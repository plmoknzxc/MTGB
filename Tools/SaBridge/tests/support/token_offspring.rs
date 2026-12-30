use super::*;

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let field = token_mana::lands(&p.script.lines().nth(1).unwrap()[9..]);
    let state=serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":[p.name,"Trial Fall","Trial Blank","Trial Stone","Mountain","Forest"],"battlefield":field,"library":vec!["Island";8]},
        {"hand":["Unsummon"],"battlefield":["Island"],"library":vec!["Island";8]}],
        "start":{"active":0,"turn":4,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    submit(&mut g, p.name, None);
    resolve(&mut g);
    if kind == "bird" {
        assert!(tokens(&g).is_empty());
        land(&mut g, "Forest");
    }
    if matches!(kind, "bird" | "wizard" | "pest_entry") {
        assert_eq!(g.stack.len(), 1);
        assert!(tokens(&g).is_empty());
        resolve(&mut g);
    }
    check(&mut g, p);
    let ids = tokens(&g);
    let mut bounced = g.clone();
    bounce(&mut bounced, ids[0]);
    assert!(bounced.stack.is_empty());
    if kind == "bird" {
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        until(&mut g, |g| g.active == A && g.step == Step::Main1);
        land(&mut g, "Mountain");
        assert_eq!(g.trigger_order_candidates(A).len(), 2);
        for picks in [vec![0, 1], vec![1, 0]] {
            let mut branch = g.clone();
            branch.submit(A, Action::PickOptions { picks }).unwrap();
            assert_eq!(branch.stack.len(), 2);
            resolve(&mut branch);
            resolve(&mut branch);
            let now = tokens(&branch);
            assert_eq!(now.len(), 2);
            for &id in &now {
                assert_eq!(
                    branch.card_view(id).power,
                    Some(if ids.contains(&id) { 3 } else { 2 })
                );
            }
            until(&mut branch, |s| s.active == B && s.step == Step::Main1);
            for id in now {
                assert_eq!(branch.card_view(id).power, Some(2));
            }
        }
    } else if kind == "wizard" {
        submit(&mut g, "Trial Blank", None);
        assert_eq!(g.stack.len(), 1);
        resolve(&mut g);
        submit(&mut g, "Trial Stone", None);
        assert_eq!(g.stack.len(), 2);
        assert_eq!(g.stack.last().unwrap().source, ids[0]);
        let old = g.player(B).life;
        resolve(&mut g);
        assert_eq!(g.player(B).life, old - 1);
        assert_eq!(g.stack.len(), 1);
    } else {
        submit(&mut g, "Trial Fall", None);
        resolve(&mut g);
        assert!(tokens(&g).is_empty());
        if ids.len() > 1 {
            assert_eq!(g.trigger_order_candidates(A).len(), ids.len());
            g.submit(
                A,
                Action::PickOptions {
                    picks: (0..ids.len()).rev().collect(),
                },
            )
            .unwrap();
        }
        for _ in 0..ids.len() {
            if matches!(g.pending(), Decision::Priority { .. }) {
                break;
            }
            step(&mut g);
        }
        let mut actual: Vec<_> = g.stack.iter().map(|v| v.source).collect();
        actual.sort_by_key(|id| id.0);
        let mut expected = ids.clone();
        expected.sort_by_key(|id| id.0);
        assert_eq!(actual, expected);
        let mut life = [g.player(A).life, g.player(B).life];
        while let Some(top) = g.stack.last() {
            if kind == "devil" {
                let Target::Player(who) = top.targets[0][0] else {
                    panic!()
                };
                life[who.0 as usize] -= 1;
            } else {
                life[0] += 1;
            }
            resolve(&mut g);
            assert_eq!([g.player(A).life, g.player(B).life], life);
        }
    }
}

fn land(g: &mut Game, name: &str) {
    let id = *g
        .player(A)
        .hand
        .iter()
        .find(|&&i| g.obj(i).card.name == name)
        .unwrap();
    let act = g.legal_actions_of_card(A, id).into_iter().next().unwrap();
    g.submit(A, act).unwrap();
}
