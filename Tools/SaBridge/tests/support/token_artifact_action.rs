use super::*;

pub fn verify(db: &mut CardDb, p: &Printing) {
    let kind = p.chain.unwrap().target.strip_prefix("action_").unwrap();
    let mut field = token_mana::lands(&p.script.lines().nth(1).unwrap()[9..]);
    field.extend(["Plains", "Plains", "Memnite"]);
    let count = if kind == "odric" {
        field.extend(["Wind Drake", "Wind Drake", "Serra Angel"]);
        2
    } else {
        1
    };
    let state=serde_json::from_value(json!({"name":p.name,"players":[
 {"hand":[p.name,"Trial Break","Memnite","Swamp","Trial Break"],"battlefield":field,"library":["Island","Forest","Mountain","Memnite"]},
 {"battlefield":["Memnite"],"library":vec!["Island";8]}],
 "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    cast(&mut g, A, None);
    resolve(&mut g);
    let source = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == p.name)
        .unwrap();
    if matches!(kind, "lander_dies" | "mutagen_leaves") {
        assert!(g.stack.is_empty() && tokens(&g).is_empty());
        cast(&mut g, A, Some(source));
        resolve(&mut g);
    }
    if matches!(kind, "mutagen_creature" | "mutagen_other") {
        assert!(g.stack.is_empty() && tokens(&g).is_empty());
        g.submit(A, Action::cast(g.player(A).hand[1], vec![]))
            .unwrap();
        assert_eq!(g.stack.len(), 2);
    }
    assert_eq!(g.stack.last().unwrap().source, source);
    assert!(tokens(&g).is_empty());
    resolve(&mut g);
    let made = tokens(&g);
    assert_eq!(made.len(), count, "{}", p.name);
    if !g.stack.is_empty() {
        resolve(&mut g);
    }
    let id = made[0];
    let map = kind == "map";
    let blood = matches!(kind, "blood" | "odric");
    let lander = kind.starts_with("lander");
    for &token in &made {
        let obj = g.obj(token);
        assert_eq!((obj.owner, obj.controller), (A, A));
        assert!(obj.card.types.has(CardType::Artifact) && !obj.tapped && !g.is_creature(token));
        assert_eq!(
            obj.card.name,
            &p.token.unwrap().script.lines().next().unwrap()[5..]
        );
    }
    let helper = *g
        .battlefield
        .iter()
        .find(|&&x| g.obj(x).controller == A && g.obj(x).card.name == "Memnite")
        .unwrap();
    let enemy = *g
        .battlefield
        .iter()
        .find(|&&x| g.obj(x).controller == B)
        .unwrap();
    let mut act = activate(&g, id).unwrap();
    if blood {
        let discard = *g
            .player(A)
            .hand
            .iter()
            .find(|&&x| g.obj(x).card.name == "Swamp")
            .unwrap();
        let (pool, n) = g.cost_pick_pool(A, &act, 0).unwrap();
        assert_eq!(n, 1);
        assert!(pool.contains(&discard));
        if let Action::Activate { choices, .. } = &mut act {
            choices.discard.clear();
            choices.cost_picks = vec![vec![discard]];
        }
    } else if !lander {
        let mut fast = g.clone();
        until(&mut fast, |g| g.step == Step::BeginCombat);
        assert!(activate(&fast, id).is_none());
        for target in [enemy, helper] {
            if let Action::Activate { choices, .. } = &mut act {
                choices.targets = vec![vec![Target::Object(target)]];
            }
            assert_eq!(g.check_action(A, &act).is_ok(), !map || target == helper);
        }
        let mut fizzled = g.clone();
        fizzled.submit(A, act.clone()).unwrap();
        let removal = *fizzled
            .player(A)
            .hand
            .iter()
            .find(|&&x| fizzled.obj(x).card.name == "Trial Break")
            .unwrap();
        fizzled
            .submit(A, Action::cast(removal, vec![Target::Object(helper)]))
            .unwrap();
        while !fizzled.stack.is_empty() {
            resolve(&mut fizzled);
        }
        assert!(!fizzled.battlefield.contains(&helper) && !fizzled.battlefield.contains(&id));
        assert_eq!(fizzled.player(A).library.len(), 4);
    }
    let hand = g.player(A).hand.len();
    g.submit(A, act).unwrap();
    assert!(!g.battlefield.contains(&id));
    assert_eq!(g.player(A).hand.len(), hand - usize::from(blood));
    if blood {
        assert!(g
            .player(A)
            .graveyard
            .iter()
            .any(|&x| g.obj(x).card.name == "Swamp"));
    }
    resolve(&mut g);
    if lander {
        let Decision::PickCards {
            options, min, max, ..
        } = g.pending()
        else {
            panic!()
        };
        assert_eq!((min, max, options.len()), (0, 1, 3));
        let mut fail = g.clone();
        fail.submit(A, Action::PickCards { cards: vec![] }).unwrap();
        assert_eq!(fail.player(A).library.len(), 4);
        let forest = *options
            .iter()
            .find(|&&x| g.obj(x).card.name == "Forest")
            .unwrap();
        let before = g.battlefield.len();
        g.submit(
            A,
            Action::PickCards {
                cards: vec![forest],
            },
        )
        .unwrap();
        assert_eq!(g.battlefield.len(), before + 1);
        assert!(g.battlefield.iter().any(|&x| g.obj(x).card.name == "Forest"
            && g.obj(x).tapped
            && g.obj(x).moved_from == Some(forest)));
        assert_eq!(g.player(A).library.len(), 3);
    } else if blood || map {
        assert_eq!(g.player(A).hand.len(), hand + usize::from(map));
        assert_eq!(g.player(A).library.len(), 3);
        assert!(g
            .player(A)
            .hand
            .iter()
            .any(|&x| g.obj(x).card.name == "Island"));
    } else {
        assert_eq!(g.card_view(helper).power, Some(2));
        assert_eq!(g.card_view(helper).toughness, Some(2));
        assert_eq!(g.card_view(enemy).power, Some(1));
    }
}
