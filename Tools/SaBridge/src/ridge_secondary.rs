include!("aurora_spell_common.rs");

fn grave_action(g: &Game, id: ObjectId) -> Option<Action> {
    g.legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
}

fn pay_for_return(g: &mut Game, id: ObjectId) {
    advance(g, None, |g| {
        matches!(
            g.pending(),
            Decision::PickOptions {
                player: A,
                purpose: Purpose::PayCost,
                ..
            }
        )
    });
    let tapped = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&i| g.obj(i).controller == A && g.obj(i).tapped)
            .count()
    };
    let before = tapped(g);
    let mut decline = g.clone();
    act(&mut decline, Action::yes(false));
    pass(&mut decline);
    assert!(decline.player(A).graveyard.contains(&id));
    assert_eq!(tapped(&decline), before);
    act(g, Action::yes(true));
    pass(g);
    assert_eq!(tapped(g), before + 2);
    let back = moved(g, id, Hand);
    assert!(g.player(A).hand.contains(&back));
}

pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let n = r["name"].as_str().unwrap();
    match n {
        "Summon the School" => {
            let spell = g.player(A).hand[0];
            setup(&mut g, db, "Merfolk of the Pearl Trident", A, 1);
            cast(&mut g, spell, vec![]);
            let id = moved(&g, g.obj(spell).moved_to.unwrap(), Graveyard);
            let mut fish = tokens(&g, A);
            assert_eq!(fish.len(), 2);
            fish.push(find(&g, A, "Merfolk of the Pearl Trident"));
            assert!(grave_action(&g, id).is_none());
            fish.push(put(
                &mut g,
                db,
                A,
                "Merfolk of the Pearl Trident",
                Battlefield,
            ));
            let action = grave_action(&g, id).expect("four Merfolk");
            act(&mut g, action);
            assert!(fish.iter().all(|&i| g.obj(i).tapped));
            assert!(g.player(A).graveyard.contains(&id));
            pass(&mut g);
            let back = moved(&g, id, Hand);
            assert!(g.player(A).hand.contains(&back));
        }
        "Return Upon the Tide" => {
            let spell = g.player(A).hand[0];
            let mut non_elf = g.clone();
            let corpse = non_elf.player(A).graveyard[0];
            cast(&mut non_elf, spell, vec![Object(corpse)]);
            moved(&non_elf, corpse, Battlefield);
            assert!(tokens(&non_elf, A).is_empty());
            let elf = put(&mut g, db, A, "Llanowar Elves", Graveyard);
            let mut normal = g.clone();
            cast(&mut normal, spell, vec![Object(elf)]);
            moved(&normal, elf, Battlefield);
            assert_eq!(tokens(&normal, A).len(), 2);
            let paid = |g: &Game| {
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
                    .count()
            };
            let before = paid(&g);
            activate(&mut g, spell, &[]);
            assert_eq!(paid(&g), before + 2);
            let ex = moved(&g, spell, Exile);
            assert!(!casting(&g, A, ex));
            assert!(g.exile_card_view(ex, B).name.is_empty());
            assert_eq!(g.exile_card_view(ex, A).real_name.as_deref(), Some(n));
            next(&mut g);
            next(&mut g);
            let action=g.legal_actions_of_card(A,ex).into_iter().find(|a|matches!(a,Action::Cast{choices,..}
                if choices.alt==Some(mtg_engine::decision::AltCast::Foretold) && choices.targets==vec![vec![Object(elf)]])).unwrap();
            let before = paid(&g);
            act(&mut g, action);
            assert_eq!(paid(&g), before + 4);
            pass(&mut g);
            let revived = moved(&g, elf, Battlefield);
            assert_eq!(g.obj(revived).controller, A);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for token in ts {
                assert_eq!(pt(&g, token), (1, 1));
                let types = &g.characteristics(token).types;
                assert!(types.has_subtype("Elf") && types.has_subtype("Warrior"));
                assert!(g
                    .characteristics(token)
                    .colors
                    .contains(&mtg_engine::mana::Color::G));
            }
        }
        "Endless Ranks of HYDRA" => {
            let spell = g.player(A).hand[0];
            let commander = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            g.refresh();
            cast(&mut g, spell, vec![]);
            let id = moved(&g, g.obj(spell).moved_to.unwrap(), Graveyard);
            act(&mut g, Action::cast(commander, vec![]));
            let mut entry = g.clone();
            pay_for_return(&mut entry, id);
            pass(&mut g);
            assert!(g.player(A).graveyard.contains(&id));
            next(&mut g);
            next(&mut g);
            let dog = find(&g, A, "Isamaru, Hound of Konda");
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(dog, Player(B))],
                },
            );
            pay_for_return(&mut g, id);
        }
        "Gideon's Defeat" => {
            let spell = g.player(A).hand[0];
            // A test-only animated Gideon, using both permanent types for last-known information.
            let def=mtg_engine::card::CardDef::parse("Name:Test Gideon\nManaCost:2 W\nTypes:Creature Planeswalker Gideon\nPT:4/4\nLoyalty:4").unwrap();
            g.dev(DevOp::Put {
                owner: A,
                def: def.into(),
                zone: Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            g.refresh();
            let walker = find(&g, A, "Test Gideon");
            let lion = put(&mut g, db, A, "Savannah Lions", Battlefield);
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[walker, lion], B);
            let before = g.player(A).life;
            for (target, bonus) in [(lion, 0), (walker, 5)] {
                let mut h = g.clone();
                cast(&mut h, spell, vec![Object(target)]);
                moved(&h, target, Exile);
                assert_eq!(h.player(A).life, before + bonus);
            }
        }
        "Say Its Name" => {
            let id = put(&mut g, db, A, n, Graveyard);
            let second = put(&mut g, db, A, n, Graveyard);
            assert!(grave_action(&g, id).is_none());
            let third = put(&mut g, db, A, n, Graveyard);
            for zone in [Graveyard, Hand, Library] {
                let mut h = g.clone();
                let beast = put(&mut h, db, A, "Altanak, the Thrice-Called", zone);
                let a = grave_action(&h, id).expect("three copies in the graveyard");
                act(&mut h, a);
                for cost in [id, second, third] {
                    moved(&h, cost, Exile);
                }
                advance(&mut h, None, |g| {
                    matches!(
                        g.pending(),
                        Decision::PickCards {
                            player: A,
                            purpose: Purpose::Search,
                            ..
                        }
                    )
                });
                let events = h
                    .submit(A, Action::PickCards { cards: vec![beast] })
                    .unwrap();
                if zone == Library {
                    assert!(events
                        .iter()
                        .any(|e| matches!(e, mtg_engine::Event::Shuffled { player: A })));
                }
                pass(&mut h);
                let entered = moved(&h, beast, Battlefield);
                assert_eq!(h.obj(entered).controller, A);
            }
        }
        _ => return,
    }
}
