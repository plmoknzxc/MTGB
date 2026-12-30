include!("aurora_spell_common.rs");

fn activation(g: &Game, src: ObjectId, targets: &[Target]) -> Option<Action> {
    g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq(targets.iter().copied())))
}

fn tapped_lands(g: &Game) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| {
            g.obj(id).controller == A
                && g.obj(id).tapped
                && g.chars(id).is(mtg_engine::card::CardType::Land)
        })
        .count()
}

pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let name = r["name"].as_str().unwrap();
    if !matches!(
        name,
        "Skyscribing" | "Piercing Rays" | "Steeling Stance" | "Visionary's Dance"
    ) {
        return;
    }
    let src = *g
        .player(A)
        .hand
        .iter()
        .find(|&&i| g.obj(i).card.name == name)
        .expect(name);
    mana(&mut g, db, A);
    if name == "Visionary's Dance" {
        let library = &g.player(A).library;
        let top = [library[library.len() - 1], library[library.len() - 2]];
        let hidden = library[library.len() - 3];
        let before = tapped_lands(&g);
        let a = activation(&g, src, &[]).expect("hand activation");
        act(&mut g, a);
        moved(&g, src, Graveyard);
        assert_eq!(tapped_lands(&g), before + 2);
        assert_eq!(g.stack.len(), 1);
        advance(&mut g, None, |t| {
            matches!(t.pending(), Decision::PickCards { .. }) || quiet(t)
        });
        let Decision::PickCards {
            player: A,
            options,
            min: 1,
            max: 1,
            ..
        } = g.pending()
        else {
            panic!("expected one of two: {:?}", g.pending())
        };
        assert_eq!(options.len(), 2);
        assert!(matches!(g.pending_for(B),Decision::PickCards{options,..}if options.is_empty()));
        assert!(top.iter().all(|j| options.contains(j)));
        assert!(g
            .clone()
            .submit(
                A,
                Action::PickCards {
                    cards: vec![hidden]
                }
            )
            .is_err());
        for i in 0..2 {
            let mut branch = g.clone();
            act(
                &mut branch,
                Action::PickCards {
                    cards: vec![top[i]],
                },
            );
            pass(&mut branch);
            let kept = moved(&branch, top[i], Hand);
            let discarded = moved(&branch, top[1 - i], Graveyard);
            assert!(!branch.knows(B, kept));
            assert!(branch.knows(B, discarded));
            assert_eq!(branch.player(A).library.last(), Some(&hidden));
            assert!(tokens(&branch, A).is_empty());
        }
        return;
    }
    // Forecast only during the controller's upkeep, and only once that turn.
    let creature = find(&g, A, "Runeclaw Bear");
    let control = find(&g, A, "Memnite");
    let targets = if name == "Skyscribing" {
        vec![]
    } else {
        vec![Object(creature)]
    };
    assert!(activation(&g, src, &targets).is_none());
    let upkeep = |t: &mut Game, player| {
        advance(t, None, |u| {
            u.step == Step::Upkeep
                && u.active == player
                && quiet(u)
                && u.pending().player() == Some(A)
        })
    };
    upkeep(&mut g, B);
    assert!(activation(&g, src, &targets).is_none());
    upkeep(&mut g, A);
    if name == "Piercing Rays" {
        let mut tapped = g.clone();
        tap(&mut tapped, creature);
        assert!(activation(&tapped, src, &targets).is_none());
    }
    let a = activation(&g, src, &targets).expect("own upkeep");
    let draws = [A, B].map(|p| *g.player(p).library.last().unwrap());
    let before = tapped_lands(&g);
    assert!(!g.knows(B, src));
    let events = g.submit(A, a.clone()).unwrap();
    assert!(g.known_hand(B, A).contains(&src));
    assert!(events
        .iter()
        .any(|e| matches!(e,mtg_engine::Event::Revealed{player:A,cards} if cards==&vec![src])));
    assert_eq!(
        tapped_lands(&g),
        before + if name == "Steeling Stance" { 1 } else { 3 }
    );
    assert!(g.player(A).hand.contains(&src));
    assert_eq!(g.stack.len(), 1);
    pass(&mut g);
    assert!(activation(&g, src, &targets).is_none());
    assert!(g.check_action(A, &a).is_err());
    if name == "Piercing Rays" {
        assert!(g.obj(creature).tapped && !g.obj(control).tapped);
        assert!(activation(&g, src, &[Object(control)]).is_none());
    } else if name == "Steeling Stance" {
        assert_eq!(pt(&g, creature), (3, 3));
        assert_eq!(pt(&g, control), (1, 1));
    } else {
        for (p, k) in [A, B].into_iter().zip(draws) {
            let drawn = moved(&g, k, Hand);
            assert!(g.player(p).hand.contains(&drawn));
        }
    }
    assert!(g.player(A).hand.contains(&src));
    upkeep(&mut g, B);
    assert_eq!(pt(&g, creature), (2, 2));
    upkeep(&mut g, A);
    assert!(activation(&g, src, &targets).is_some());
}
