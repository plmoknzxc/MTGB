include!("aurora_spell_common.rs");

pub(super) fn check(mut g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let n = row["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    let bear = find(&g, A, "Runeclaw Bear");
    let mine = find(&g, A, "Memnite");
    let foe = find(&g, B, "Rumbling Baloth");
    let fly = find(&g, B, "Wind Drake");
    let rock = find(&g, B, "Memnite");
    let forest = find(&g, A, "Forest");
    mana(&mut g, db, A);
    let h = match n {
        "Ensoul Artifact" => Some(mine),
        "Disruption Aura" => Some(put(&mut g, db, B, "Bone Saw", Battlefield)),
        "Pendrell Flux" | "Coral Net" => Some(foe),
        "Kumano's Blessing" | "Raffine's Guidance" | "Lightwheel Enhancements" => Some(bear),
        _ => None,
    };
    let land = add(&mut g, A, forest, Graveyard);
    assert!(!casting(&g, A, land));
    if n == "Pardic Arsonist" {
        for _ in 0..4 {
            add(&mut g, A, forest, Graveyard);
        }
    }
    if n == "Skaab Ruinator" {
        for _ in 0..6 {
            add(&mut g, A, bear, Graveyard);
        }
    }
    if n == "Expedition Diviner" {
        put(&mut g, db, A, "Fugitive Wizard", Battlefield);
    }
    if n == "Titan of Eternal Fire" {
        put(&mut g, db, A, "Fugitive Wizard", Battlefield);
    }
    if n == "Gravecrawler" {
        put(&mut g, db, A, "Walking Corpse", Battlefield);
    }
    if n == "Disruption Aura" {
        for i in g.battlefield.clone() {
            if g.obj(i).controller == B {
                tap(&mut g, i)
            }
        }
    }
    if n == "Skaab Ruinator" {
        play(&mut g, src)
    } else {
        act(
            &mut g,
            Action::cast(src, h.map(Object).into_iter().collect()),
        );
        if n == "Frenzied Baloth" {
            assert!(g.spell_uncounterable(g.obj(src).moved_to.unwrap()));
        }
        advance(
            &mut g,
            Some(if n == "Pardic Arsonist" {
                Player(B)
            } else {
                Object(bear)
            }),
            quiet,
        );
    }
    let id = find(&g, A, n);
    if let Some(x) = h {
        assert_eq!(g.obj(id).attached_to, Some(x));
    }
    match n {
        "Crucible of Worlds" | "Ramunap Excavator" => {
            assert!(casting(&g, A, land));
            play(&mut g, land);
            moved(&g, land, Battlefield);
            let l2 = add(&mut g, A, forest, Graveyard);
            assert!(!casting(&g, A, l2));
        }
        "Arwen, Weaver of Hope" | "Bloodspore Thrinax" => {
            let x = if n.starts_with("Arwen") {
                pt(&g, id).1
            } else {
                plus(&g, id)
            };
            assert!(x > 0);
            let c = add(&mut g, A, foe, Hand);
            cast(&mut g, c, vec![]);
            let e = find(&g, A, "Rumbling Baloth");
            assert_eq!(plus(&g, e), x);
            assert_eq!(pt(&g, e), (4 + x, 4 + x));
        }
        "Ensoul Artifact" => {
            assert_eq!(pt(&g, mine), (5, 5));
            assert_eq!(pt(&g, rock), (1, 1));
            g.dev(DevOp::Move {
                card: id,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            g.refresh();
            assert_eq!(pt(&g, mine), (1, 1));
        }
        "Raffine's Guidance" => {
            assert_eq!(pt(&g, bear), (3, 3));
            g.dev(DevOp::Move {
                card: id,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            g.refresh();
            assert_eq!(pt(&g, bear), (2, 2));
            let l = moved(&g, id, Graveyard);
            let a=g.legal_actions_of_card(A,l).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets==[vec![Object(mine)]])).expect("grave alternate");
            act(&mut g, a);
            pass(&mut g);
            assert_eq!(pt(&g, mine), (2, 2));
        }
        "Phyrexian Hydra" => {
            shock(&mut g, db, id);
            assert_eq!(pt(&g, id), (5, 5));
            assert_eq!(g.obj(id).damage, 0);
            assert_eq!(g.obj(id).counters.get(&CounterKind::M1M1), Some(&2));
            assert!(kw(&g, id, Keyword::Infect));
        }
        "Gravebane Zombie" | "Nissa's Chosen" => {
            let kill = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, kill, vec![Object(id)]);
            let l = moved(&g, id, Library);
            let deck = &g.player(A).library;
            assert_eq!(
                if n == "Gravebane Zombie" {
                    deck.last()
                } else {
                    deck.first()
                },
                Some(&l)
            );
        }
        "Samurai of the Pale Curtain" => {
            shock(&mut g, db, rock);
            moved(&g, rock, Exile);
            assert_eq!(
                g.obj(*g.player(A).graveyard.last().unwrap()).card.name,
                "Shock"
            );
        }
        "Ravenous Slime" => {
            assert!(!g.can_block(rock, id));
            assert!(g.can_block(foe, id));
            shock(&mut g, db, fly);
            moved(&g, fly, Exile);
            assert_eq!(plus(&g, id), 2);
            assert_eq!(pt(&g, id), (3, 3));
        }
        "Pendrell Flux" | "Disruption Aura" | "Coral Net" => {
            next(&mut g);
            moved(&g, h.unwrap(), Graveyard);
            moved(&g, id, Graveyard);
        }
        "Plague Sliver" => {
            next(&mut g);
            assert_eq!(g.player(B).life, 40);
            next(&mut g);
            assert_eq!(g.player(A).life, 39);
        }
        "Pardic Arsonist" => {
            assert_eq!(g.player(B).life, 37);
            assert_eq!(g.player(A).life, 40)
        }
        "Glen Elendra Liege" | "Murkfiend Liege" => {
            let b = add(&mut g, A, fly, Hand);
            cast(&mut g, b, vec![]);
            let blue = find(&g, A, "Wind Drake");
            assert_eq!(pt(&g, blue), (3, 3));
            assert_eq!(pt(&g, fly), (2, 2));
            assert_eq!(pt(&g, mine), (1, 1));
            if n == "Glen Elendra Liege" {
                let z = put(&mut g, db, A, "Walking Corpse", Hand);
                cast(&mut g, z, vec![]);
                assert_eq!(pt(&g, find(&g, A, "Walking Corpse")), (3, 3));
                assert_eq!(pt(&g, id), (2, 3));
                assert_eq!(pt(&g, bear), (2, 2))
            } else {
                assert_eq!(pt(&g, bear), (3, 3));
                for i in [blue, bear, mine] {
                    tap(&mut g, i)
                }
                next(&mut g);
                assert!(g.obj(mine).tapped && !g.obj(blue).tapped && !g.obj(bear).tapped);
            }
        }
        "Prophet of Kruphix" => {
            let c = add(&mut g, A, bear, Hand);
            tap(&mut g, mine);
            tap(&mut g, forest);
            next(&mut g);
            assert!(!g.obj(mine).tapped && !g.obj(forest).tapped);
            act(&mut g, Action::Pass);
            cast(&mut g, c, vec![]);
            let v = g.obj(c).moved_to.unwrap();
            moved(&g, v, Battlefield);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == "Runeclaw Bear")
                    .count(),
                2
            )
        }
        "Food Fight" => {
            activate(&mut g, mine, &[Player(B)]);
            moved(&g, mine, Graveyard);
            assert_eq!(g.player(B).life, 38);
        }
        "Frondland Felidar" => {
            assert!(kw(&g, id, Keyword::Vigilance));
            next(&mut g);
            next(&mut g);
            activate(&mut g, id, &[Object(foe)]);
            assert!(g.obj(id).tapped && g.obj(foe).tapped);
        }
        "Titan of Eternal Fire" => {
            let wizard = find(&g, A, "Fugitive Wizard");
            next(&mut g);
            next(&mut g);
            activate(&mut g, wizard, &[Player(B)]);
            assert_eq!(g.player(B).life, 39);
            assert!(g.obj(wizard).tapped);
        }
        "Surestrike Trident" => {
            activate(&mut g, id, &[Object(bear)]);
            assert!(kw(&g, bear, Keyword::FirstStrike));
            activate(&mut g, bear, &[Player(B)]);
            assert!(!kw(&g, bear, Keyword::FirstStrike));
            assert!(g.obj(bear).tapped && g.obj(id).attached_to.is_none());
            assert_eq!(g.player(B).life, 38);
        }
        "Mortarpod" => {
            let germ = g.obj(id).attached_to.expect("living weapon");
            assert!(g.obj(germ).token);
            assert_eq!(pt(&g, germ), (0, 1));
            activate(&mut g, germ, &[Player(B)]);
            assert_eq!(g.player(B).life, 39);
            assert!(g.obj(id).attached_to.is_none());
            activate(&mut g, id, &[Object(bear)]);
            assert_eq!(pt(&g, bear), (2, 3));
        }
        "Gravecrawler" | "Ebondeath, Dracolich" | "Skaab Ruinator" | "Wickerfolk Indomitable" => {
            if n == "Gravecrawler" {
                assert!(g.cant_block(id));
            }
            if n == "Ebondeath, Dracolich" {
                assert!(g.obj(id).tapped);
            }
            let kill = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, kill, vec![Object(id)]);
            let corpse = moved(&g, id, Graveyard);
            if n == "Ebondeath, Dracolich" {
                setup(&mut g, db, "Swamp", A, 4);
                assert!(!casting(&g, A, corpse));
                shock(&mut g, db, rock);
            }
            let ex = g.player(A).exile.len();
            let life = g.player(A).life;
            let count = g.battlefield.len();
            play(&mut g, corpse);
            let new = find(&g, A, n);
            assert_ne!(new, id);
            if n == "Ebondeath, Dracolich" {
                assert!(g.obj(new).tapped);
            }
            if n == "Wickerfolk Indomitable" {
                assert_eq!(g.player(A).life, life - 2);
                assert_eq!(g.battlefield.len(), count);
            }
            if n == "Skaab Ruinator" {
                assert_eq!(ex, 3);
                assert_eq!(g.player(A).exile.len(), ex + 3);
            }
        }
        "Omniscience" => {
            let c = add(&mut g, A, foe, Hand);
            for i in g.battlefield.clone() {
                if g.obj(i).controller == A {
                    tap(&mut g, i)
                }
            }
            play(&mut g, c);
            assert_eq!(pt(&g, find(&g, A, "Rumbling Baloth")), (4, 4));
        }
        "Pardic Firecat" => {
            assert!(kw(&g, id, Keyword::Haste));
            let kill = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, kill, vec![Object(id)]);
            let f = put(&mut g, db, A, "Flame Burst", Hand);
            cast(&mut g, f, vec![Player(B)]);
            assert_eq!(g.player(B).life, 37)
        }
        "Everlasting Torment" => {
            let life = put(&mut g, db, A, "Healing Salve", Hand);
            play(&mut g, life);
            assert_eq!(g.player(A).life, 40);
            shock(&mut g, db, foe);
            assert_eq!(g.obj(foe).damage, 0);
            assert_eq!(pt(&g, foe), (2, 2));
        }
        "Expedition Diviner" => {
            let top = *g.player(A).library.last().unwrap();
            shock(&mut g, db, id);
            moved(&g, id, Graveyard);
            moved(&g, top, Hand);
        }
        "Doom Weaver" | "Breathkeeper Seraph" => {
            let cards = g.player(A).hand.len();
            shock(&mut g, db, bear);
            let died = moved(&g, bear, Graveyard);
            if n == "Doom Weaver" {
                assert_eq!(g.player(A).hand.len(), cards + 2)
            } else {
                next(&mut g);
                next(&mut g);
                moved(&g, died, Battlefield);
            }
        }
        "Wingfold Pteron" => {
            assert!(kw(&g, id, Keyword::Flying) ^ kw(&g, id, Keyword::Hexproof));
            assert_eq!(g.obj(id).counters.values().sum::<i32>(), 1);
        }
        "Samut, Tyrant of Naktamun" => {
            let k = put(&mut g, db, B, "Shock", Hand);
            mana(&mut g, db, B);
            let s = put(&mut g, db, A, "Shock", Hand);
            act(&mut g, Action::cast(s, vec![Player(B)]));
            act(&mut g, Action::Pass);
            assert_eq!(g.pending().player(), Some(B));
            assert!(!casting(&g, B, k));
            pass(&mut g);
            act(&mut g, Action::Pass);
            assert!(casting(&g, B, k));
        }

        "Demon of Wailing Agonies" | "Try-My-Deck Elemental" => {
            let commander = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            g.refresh();
            if n.starts_with("Demon") {
                assert_eq!(pt(&g, id), (4, 4));
            }
            cast(&mut g, commander, vec![]);
            if n.starts_with("Demon") {
                assert_eq!(pt(&g, id), (6, 6));
                next(&mut g);
                next(&mut g);
                let count = g.player(B).graveyard.len();
                attack(&mut g, &[id], B);
                next(&mut g);
                assert_eq!(g.player(B).life, 34);
                assert_eq!(g.player(B).graveyard.len(), count + 1);
            } else {
                assert_eq!(tokens(&g, A).len(), 1);
                assert_eq!(tokens(&g, B).len(), 1);
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).card.name == "Isamaru, Hound of Konda")
                        .count(),
                    3
                );
            }
        }
        "Invasion Plans" => {
            attack(&mut g, &[bear], B);
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            assert_eq!(g.pending().player(), Some(A));
            assert!(g
                .clone()
                .submit(A, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            act(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(foe, bear), (fly, bear), (rock, bear)],
                },
            );
        }
        "Excruciator" | "Frenzied Baloth" | "Kumano's Blessing" | "Kumano's Pupils" => {
            let atk = if h.is_some() { bear } else { id };
            next(&mut g);
            next(&mut g);
            if n.starts_with("Kumano") {
                attack(&mut g, &[atk], B);
                advance(&mut g, None, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                act(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(rock, atk)],
                    },
                );
                next(&mut g);
                moved(&g, rock, Exile);
            } else {
                if n == "Frenzied Baloth" {
                    let k = add(&mut g, A, bear, Hand);
                    act(&mut g, Action::cast(k, vec![]));
                    assert!(g.spell_uncounterable(g.obj(k).moved_to.unwrap()));
                    pass(&mut g);
                }
                let fog = put(&mut g, db, A, "Fog", Hand);
                cast(&mut g, fog, vec![]);
                let p = pt(&g, id).0;
                attack(&mut g, &[id], B);
                next(&mut g);
                assert_eq!(g.player(B).life, 40 - p);
                if n == "Frenzied Baloth" {
                    assert!(kw(&g, id, Keyword::Haste) && kw(&g, id, Keyword::Trample));
                }
            }
        }
        "Vile Consumption" => {
            let mut paid = g.clone();
            for _ in 0..3 {
                advance(&mut paid, None, |g| {
                    matches!(
                        g.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::PayCost,
                            ..
                        }
                    )
                });
                act(&mut paid, Action::yes(true));
            }
            pass(&mut paid);
            assert_eq!(paid.player(B).life, 37);
            for i in [foe, fly, rock] {
                assert_eq!(paid.obj(i).zone, Battlefield);
            }
            next(&mut g);
            assert_eq!(g.player(B).life, 40);
            for i in [foe, fly, rock] {
                moved(&g, i, Graveyard);
            }
        }
        "It That Heralds the End" => {
            assert_eq!(pt(&g, mine), (2, 2));
            assert_eq!(pt(&g, id), (2, 2));
            assert_eq!(pt(&g, rock), (1, 1));
            let big = put(&mut g, db, A, "Meteor Golem", Hand);
            let taps = |s: &Game| s.battlefield.iter().filter(|&&i| s.obj(i).tapped).count();
            let was = taps(&g);
            cast(&mut g, big, vec![]);
            assert_eq!(taps(&g) - was, 6);
        }
        "Witherbloom, the Balancer" => {
            let spell = put(&mut g, db, A, "Divination", Hand);
            let taps = |s: &Game| s.battlefield.iter().filter(|&&i| s.obj(i).tapped).count();
            let was = taps(&g);
            cast(&mut g, spell, vec![]);
            assert_eq!(taps(&g) - was, 1);
            assert_eq!(g.player(A).hand.len(), 2);
        }
        "Silverquill, the Disputant" => {
            let k = put(&mut g, db, A, "Divination", Hand);
            let mut c = Choices::default();
            c.sacrifice = vec![bear];
            c.optional_costs = vec![0];
            act(
                &mut g,
                Action::Cast {
                    card: k,
                    choices: c,
                },
            );
            pass(&mut g);
            assert_eq!(g.player(A).hand.len(), 4);
            moved(&g, bear, Graveyard);
        }
        "Elda, Conjurer of Spectacle" => {
            next(&mut g);
            next(&mut g);
            for _ in 0..2 {
                let body = add(&mut g, A, bear, Hand);
                cast(&mut g, body, vec![]);
                for p in [A, B] {
                    let copies = tokens(&g, p);
                    assert_eq!(copies.len(), 1);
                    assert_eq!(g.obj(copies[0]).card.name, "Runeclaw Bear");
                }
            }
        }
        "Thrumming Stone" | "Cast Through Time" => {
            let k = put(&mut g, db, A, "Divination", Hand);
            if n == "Thrumming Stone" {
                add(&mut g, A, k, Library);
            }
            act(&mut g, Action::cast(k, vec![]));
            let stack = g.obj(k).moved_to.unwrap();
            advance(&mut g, None, |g| g.cast_window().is_some() || quiet(g));
            if n == "Cast Through Time" {
                moved(&g, stack, Exile);
                assert_eq!(g.player(A).hand.len(), 2);
                next(&mut g);
                advance(&mut g, None, |g| g.cast_window().is_some());
            }
            let w = g.cast_window().unwrap();
            let card = w.card;
            let alt = w.alt;
            act(
                &mut g,
                Action::Cast {
                    card,
                    choices: Choices {
                        alt: Some(alt),
                        ..Default::default()
                    },
                },
            );
            pass(&mut g);
            assert_eq!(g.player(A).hand.len(), 4);
        }
        "Peri Brown" | "Fallaji Wayfarer" => {
            let spell = if n == "Peri Brown" {
                "Mind Stone"
            } else {
                "Watchwolf"
            };
            next(&mut g);
            next(&mut g);
            let k = put(&mut g, db, A, spell, Hand);
            let mut c = Choices::default();
            c.tap_to_pay = vec![bear];
            act(
                &mut g,
                Action::Cast {
                    card: k,
                    choices: c,
                },
            );
            pass(&mut g);
            assert!(g.obj(bear).tapped);
            find(&g, A, spell);
        }
        "Eye of Duskmantle" => {
            let top = add(&mut g, A, bear, Library);
            let k = put(&mut g, db, A, "Consider", Hand);
            act(&mut g, Action::cast(k, vec![]));
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::Arrange {
                        purpose: Purpose::Surveil,
                        ..
                    }
                ) || quiet(g)
            });
            act(
                &mut g,
                Action::Arrange {
                    piles: vec![vec![], vec![top]],
                },
            );
            pass(&mut g);
            let b = moved(&g, top, Graveyard);
            let hp = g.player(A).life;
            play(&mut g, b);
            assert_eq!(g.player(A).life, hp - 2);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == "Runeclaw Bear")
                    .count(),
                2
            );
        }
        "Keeper of the Lens" | "Oculus Whelp" => {
            use mtg_engine::dev::{CardLinks, CardSpec, FaceDownAs, PlayerSpec, StateSpec};
            let keeper = n == "Keeper of the Lens";
            let d = if keeper {
                g.obj(bear).card.clone()
            } else {
                std::sync::Arc::new(mtg_engine::card::CardDef::parse("Name:Day Wolf\nManaCost:2 G\nTypes:Creature Human Werewolf\nPT:2/2\nAlternateMode:DoubleFaced\nOracle:\nALTERNATE\nName:Night Wolf\nTypes:Creature Werewolf\nPT:4/4\nOracle:\n").unwrap())
            };
            let links = if keeper {
                CardLinks {
                    face_down: Some(FaceDownAs::Manifest),
                    ..Default::default()
                }
            } else {
                CardLinks {
                    transformed: true,
                    ..Default::default()
                }
            };
            let spec = CardSpec {
                def: d,
                token: false,
                tapped: false,
                sick: false,
                counters: vec![],
                damage: 0,
                id: None,
                attached_to: None,
                links,
            };
            let mut players = vec![PlayerSpec::default(), PlayerSpec::default()];
            players[keeper as usize]
                .zones
                .push((Battlefield, vec![spec]));
            let mut no = g.clone();
            g.dev(DevOp::Add(Box::new(StateSpec {
                players,
                ..Default::default()
            })))
            .unwrap();
            g.refresh();
            let k = *g.battlefield.last().unwrap();
            if keeper {
                assert!(g.is_face_down(k));
                assert!(g.stx_may_look(k, A));
                shock(&mut g, db, id);
                assert!(!g.stx_may_look(k, A));
            } else {
                let h = g.player(A).hand.len();
                shock(&mut no, db, id);
                assert_eq!(no.player(A).hand.len(), h);
                shock(&mut g, db, id);
                assert_eq!(g.player(A).hand.len(), h + 1);
            }
        }
        "Lightwheel Enhancements" => {
            assert_eq!(pt(&g, bear), (3, 3));
            assert!(kw(&g, bear, Keyword::Vigilance));
            assert_eq!(g.speed(A), 1);
            let kill = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, kill, vec![Object(bear)]);
            let aura = moved(&g, id, Graveyard);
            for s in 2..=4 {
                assert!(!casting(&g, A, aura));
                let k = put(&mut g, db, A, "Shock", Hand);
                cast(&mut g, k, vec![Player(B)]);
                assert_eq!(g.speed(A), s);
                if s < 4 {
                    next(&mut g);
                    next(&mut g);
                }
            }
            let a=g.legal_actions_of_card(A,aura).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets==vec![vec![Object(mine)]])).expect("cast at max speed");
            act(&mut g, a);
            pass(&mut g);
            assert_eq!(pt(&g, mine), (2, 2));
            assert!(kw(&g, mine, Keyword::Vigilance));
        }
        _ => panic!("uncovered {n}"),
    }
}
