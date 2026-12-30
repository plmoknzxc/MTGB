fn handles_210(n: &str) -> bool {
    matches!(
        n,
        "Become the Pilot"
            | "Blade of the Oni"
            | "Caller of the Hunt"
            | "Exiled Doomsayer"
            | "Falkenrath Gorger"
            | "Gift of Doom"
            | "Hatchery Sliver"
            | "Jean-Luc, Mon Capitaine"
            | "Khorvath Brightflame"
            | "Molecule Man"
            | "Quantum Reduction"
            | "Raiding Schemes"
            | "Takeno, Samurai General"
            | "Zhulodok, Void Gorger"
            | "Zinnia, Valley's Voice"
            | "Adventurers' Guildhouse"
            | "Cathedral of Serra"
            | "Mountain Stronghold"
            | "Seafarer's Quay"
            | "Unholy Citadel"
            | "Pouncing Kavu"
            | "Pouncing Wurm"
            | "Ghostly Flame"
            | "Helbrute"
            | "Mirran Safehouse"
            | "Shifting Shadow"
            | "Moritte of the Frost"
            | "Estrid's Invocation"
            | "Serra Paragon"
            | "Clara Oswald"
            | "Animus of Predation"
            | "Pyretic Hunter"
            | "Barbara Wright"
            | "Ian Chesterton"
            | "Jabs, Mistress of Mockery"
            | "Keen-Eared Sentry"
            | "Krark's Thumb"
            | "Xenosquirrels"
            | "Wild-Magic Sorcerer"
            | "Pulmonic Sliver"
    )
}
fn check_210(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    use mtg_engine::card::{CardType, Supertype};
    use mtg_engine::decision::AltCast;
    use Keyword::*;
    let n = r["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    let mine = find(&g, A, "Memnite");
    let bear = find(&g, A, "Runeclaw Bear");
    let his = find(&g, B, "Memnite");
    let foe = find(&g, B, "Rumbling Baloth");
    let drake = find(&g, B, "Wind Drake");
    let land = find(&g, A, "Forest");
    let fresh = |t: &mut Game| {
        cast(t, src, vec![]);
        find(t, A, n)
    };
    mana(&mut g, db, A);
    let actions = |t: &Game, k| t.legal_actions_of_card(A, k);
    let blocking = |t: &mut Game| {
        advance(t, None, |u| {
            matches!(u.pending(), Decision::DeclareBlockers { .. })
        })
    };
    let paid = |t: &Game| {
        t.battlefield
            .iter()
            .filter(|&&k| {
                t.chars(k).is(CardType::Land) && t.obj(k).tapped && t.obj(k).controller == A
            })
            .count()
    };
    match n {
        "Become the Pilot" => {
            for host in [bear, foe] {
                let mut t = g.clone();
                cast(&mut t, src, vec![Object(host)]);
                assert_eq!(t.obj(host).controller, A);
                growth(&t, host, pt(&g, host), 2, 2);
                next(&mut t);
                next(&mut t);
                attack(&mut t, &[host], B);
                assert_eq!(t.can_block(his, host), host == foe);
            }
        }
        "Blade of the Oni" => {
            mana(&mut g, db, A);
            let j = fresh(&mut g);
            activate(&mut g, j, &[Object(bear)]);
            assert!(!g.is_creature(j));
            assert!(
                g.chars(bear).types.has_subtype("Demon")
                    && kw(&g, bear, Menace)
                    && g.chars(bear).has_color(mtg_engine::mana::Color::B)
            );
            assert_eq!(pt(&g, bear), (5, 5));
            let a=actions(&g,j).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().count()==0)).expect("no detach");
            act(&mut g, a);
            pass(&mut g);
            assert!(g.is_creature(j));
            assert_eq!(pt(&g, bear), (2, 2));
        }
        "Caller of the Hunt" => {
            let k = put(&mut g, db, A, "Fugitive Wizard", Battlefield);
            let a = actions(&g, src)
                .into_iter()
                .find(|a| format!("{:?}", g.announced_values(A, a)).contains("Human"))
                .expect("no Human announcement");
            act(&mut g, a);
            pass(&mut g);
            let j = find(&g, A, n);
            assert_eq!(pt(&g, j), (2, 2));
            add(&mut g, B, k, Battlefield);
            assert_eq!(pt(&g, j), (3, 3));
        }
        "Exiled Doomsayer" => {
            for on in [false, true] {
                let mut t = g.clone();
                if on {
                    fresh(&mut t);
                }
                let k = put(&mut t, db, A, "Canyon Lurkers", Hand);
                let old = paid(&t);
                resolve208(
                    &mut t,
                    k,
                    Choices {
                        face_down: true,
                        ..Default::default()
                    },
                );
                assert_eq!(paid(&t), old + 3);
                let j = *t.battlefield.last().unwrap();
                assert!(t.is_face_down(j));
                activate(&mut t, j, &[]);
                assert_eq!(paid(&t), old + if on { 9 } else { 7 });
                assert!(!t.is_face_down(j));
            }
        }
        "Falkenrath Gorger" => {
            fresh(&mut g);
            let x = put(&mut g, db, A, "Vampire Nighthawk", Hand);
            let k = put(&mut g, db, A, "Tormenting Voice", Hand);
            act(
                &mut g,
                Action::Cast {
                    card: k,
                    choices: Choices {
                        discard: vec![x],
                        ..Default::default()
                    },
                },
            );
            advance(&mut g, Some(Object(x)), |t| {
                t.cast_window().is_some() || quiet(t)
            });
            let w = g.cast_window().expect("no madness window");
            assert_eq!(w.alt, AltCast::Madness);
            let exile = w.card;
            assert_eq!(g.obj(exile).card.name, "Vampire Nighthawk");
            let old = paid(&g);
            alt208(&mut g, exile, AltCast::Madness);
            assert_eq!(paid(&g), old + 3);
            find(&g, A, "Vampire Nighthawk");
        }
        "Gift of Doom" => {
            let mut t = g.clone();
            cast(&mut t, src, vec![Object(bear)]);
            assert!(kw(&t, bear, Indestructible) && kw(&t, bear, Deathtouch));
            resolve208(
                &mut g,
                src,
                Choices {
                    face_down: true,
                    ..Default::default()
                },
            );
            let id = *g.battlefield.last().unwrap();
            assert!(g.is_face_down(id));
            let a=actions(&g,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.sacrifice.contains(&mine)||choices.cost_picks.iter().flatten().any(|k|*k==mine))).unwrap();
            act(&mut g, a);
            assert!(matches!(
                g.pending(),
                Decision::PickCards {
                    purpose: Purpose::AuraHost,
                    min: 0,
                    max: 1,
                    ..
                }
            ));
            let mut decline = g.clone();
            act(&mut decline, Action::PickCards { cards: vec![] });
            pass(&mut decline);
            moved(&decline, id, Graveyard);
            moved(&decline, mine, Graveyard);
            assert!(!kw(&decline, bear, Deathtouch));
            advance(&mut g, Some(Object(bear)), quiet);
            moved(&g, mine, Graveyard);
            assert_eq!(g.obj(id).attached_to, Some(bear));
            assert!(kw(&g, bear, Indestructible) && kw(&g, bear, Deathtouch));
        }
        "Hatchery Sliver" => {
            for own in [false, true] {
                let mut t = g.clone();
                let card = if own {
                    src
                } else {
                    fresh(&mut t);
                    put(&mut t, db, A, "Sentinel Sliver", Hand)
                };
                resolve208(
                    &mut t,
                    card,
                    Choices {
                        times: 1,
                        ..Default::default()
                    },
                );
                let ts = tokens(&t, A);
                assert_eq!(ts.len(), 1);
                assert_eq!(t.obj(ts[0]).card.name, t.obj(card).card.name);
            }
        }
        "Jean-Luc, Mon Capitaine" => {
            fresh(&mut g);
            let k = put(&mut g, db, A, "Faerie Miscreant", Hand);
            cast(&mut g, k, vec![]);
            let j = find(&g, A, "Faerie Miscreant");
            assert_eq!(plus(&g, j), 4);
            assert_eq!(plus(&g, bear), 0);
        }
        "Khorvath Brightflame" => {
            let partner = "Sylvia Brightspear";
            let other = put(&mut g, db, A, partner, Library);
            let host = put(&mut g, db, A, "Youthful Knight", Battlefield);
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Player(A)), |t| {
                matches!(t.pending(), Decision::PickCards { .. }) || quiet(t)
            });
            advance(&mut g, Some(Object(other)), quiet);
            moved(&g, other, Hand);
            assert!(kw(&g, host, Flying) && kw(&g, host, Haste));
        }
        "Molecule Man" => {
            fresh(&mut g);
            let k = add(&mut g, A, bear, Library);
            let old = g.battlefield.len();
            next(&mut g);
            let turn = g.turn;
            advance(&mut g, None, |t| {
                t.cast_window().is_some() || (t.turn > turn && t.step == Step::Main1 && quiet(t))
            });
            let w = g.cast_window().expect("no miracle");
            assert_eq!(w.alt, AltCast::Miracle);
            let card = w.card;
            assert_eq!(g.obj(card).moved_from, Some(k));
            alt208(&mut g, card, AltCast::Miracle);
            pass_to208(&mut g, A, Step::Main1);
            assert_eq!(g.battlefield.len(), old + 1);
            assert_eq!(paid(&g), 0);
            assert!(!g.player(A).hand.contains(&k));
        }
        "Quantum Reduction" => {
            next(&mut g);
            act(&mut g, Action::Pass);
            assert_eq!(g.pending().player(), Some(A));
            resolve208(
                &mut g,
                src,
                Choices {
                    optional_costs: vec![0],
                    tap: vec![bear],
                    ..Choices::targets(vec![vec![Object(drake)]])
                },
            );
            assert!(g.obj(bear).tapped);
            assert_eq!(pt(&g, drake), (-3, 2));
            assert!(!kw(&g, drake, Flying));
        }
        "Raiding Schemes" => {
            fresh(&mut g);
            let j = put(&mut g, db, A, "Fugitive Wizard", Battlefield);
            let h = add(&mut g, A, j, Battlefield);
            let k = put(&mut g, db, A, "Divination", Hand);
            resolve208(
                &mut g,
                k,
                Choices {
                    optional_costs: vec![0],
                    tap: vec![j, h],
                    ..Default::default()
                },
            );
            assert!(g.obj(j).tapped && g.obj(h).tapped);
            assert_eq!(g.player(A).hand.len(), 4);
        }
        "Takeno, Samurai General" => {
            let j = fresh(&mut g);
            let h = put(&mut g, db, A, "Ronin Houndmaster", Battlefield);
            assert_eq!(pt(&g, h), (3, 3));
            assert_eq!(pt(&g, j), (3, 3));
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[j], B);
            block208(&mut g, foe, j);
            pass(&mut g);
            assert_eq!(pt(&g, j), (5, 5));
        }
        "Zhulodok, Void Gorger" => {
            fresh(&mut g);
            let k = put(&mut g, db, A, "Phyrexian Colossus", Hand);
            add(&mut g, A, bear, Library);
            add(&mut g, A, drake, Library);
            act(&mut g, Action::cast(k, vec![]));
            assert!(matches!(
                g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::TriggerOrder,
                    ..
                }
            ));
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::Priority { .. })
            });
            assert_eq!(g.stack.len(), 3);
            for expected in ["Wind Drake", "Runeclaw Bear"] {
                advance(&mut g, None, |u| u.cast_window().is_some() || quiet(u));
                let card = g.cast_window().expect("cascade").card;
                assert_eq!(g.obj(card).card.name, expected);
                let a = actions(&g, card)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .unwrap();
                act(&mut g, a);
            }
            pass(&mut g);
            find(&g, A, "Phyrexian Colossus");
            find(&g, A, "Wind Drake");
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&k| g.obj(k).controller == A && g.obj(k).card.name == "Runeclaw Bear")
                    .count(),
                2
            );
        }
        "Zinnia, Valley's Voice" => {
            let j = fresh(&mut g);
            assert_eq!(pt(&g, j), (2, 3));
            counters208(&mut g, mine, CounterKind::P1P1, 1);
            assert_eq!(pt(&g, j), (2, 3));
            let k = add(&mut g, A, bear, Hand);
            let old = paid(&g);
            resolve208(
                &mut g,
                k,
                Choices {
                    optional_costs: vec![0],
                    ..Default::default()
                },
            );
            assert_eq!(paid(&g), old + 4);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert_eq!(pt(&g, ts[0]), (1, 1));
            assert_eq!(pt(&g, j), (3, 3));
        }
        "Adventurers' Guildhouse"
        | "Cathedral of Serra"
        | "Mountain Stronghold"
        | "Seafarer's Quay"
        | "Unholy Citadel" => {
            let (leader, companion) = match n {
                "Adventurers' Guildhouse" => ("Ayumi, the Last Visitor", "Hawkeye, Clint Barton"),
                "Cathedral of Serra" => ("Hawkeye, Clint Barton", "Riven Turnbull"),
                "Mountain Stronghold" => ("Marhault Elsdragon", "Hawkeye, Clint Barton"),
                "Seafarer's Quay" | "Unholy Citadel" => ("Riven Turnbull", "Hawkeye, Clint Barton"),
                _ => unreachable!(),
            };
            let first = put(&mut g, db, A, leader, Battlefield);
            let second = put(&mut g, db, A, companion, Battlefield);
            let enemy = put(&mut g, db, B, leader, Battlefield);
            let bands = |t: &Game, x| {
                t.chars(x)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, BandsWithOther(_)))
            };
            assert!(!bands(&g, first));
            play(&mut g, src);
            let base = find(&g, A, n);
            assert!(bands(&g, first));
            for i in [enemy, bear, second] {
                assert!(!bands(&g, i));
            }
            let mut off = g.clone();
            off.dev(DevOp::Remove { card: base }).unwrap();
            off.refresh();
            assert!(!bands(&off, first));
            next(&mut g);
            next(&mut g);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(first, Player(B)), (second, Player(B)), (bear, Player(B))],
                },
            );
            assert!(
                matches!(g.pending(),Decision::PickCards{purpose:Purpose::Band,options,..}if options==vec![second]),
                "{:?}",
                g.pending()
            );
            act(
                &mut g,
                Action::PickCards {
                    cards: vec![second],
                },
            );
            block208(&mut g, foe, second);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::Allocate { .. }) || t.step == Step::Main2
            });
            let Decision::Allocate { player, spec, .. } = g.pending() else {
                panic!("banded attack did not assign damage")
            };
            assert_eq!(player, A);
            assert_eq!(spec.total, 4);
            assert_eq!(spec.targets.len(), 2);
            assert!(
                spec.targets.contains(&Object(first)) && spec.targets.contains(&Object(second))
            );
            act(
                &mut g,
                Action::Allocate {
                    amounts: vec![2, 2],
                },
            );
            pass_to208(&mut g, A, Step::Main2);
            assert_eq!(g.obj(first).damage, 2);
            assert_eq!(g.obj(second).damage, 2);
            assert_eq!(g.player(B).life, 38);
            moved(&g, foe, Graveyard);
        }
        "Pouncing Kavu" | "Pouncing Wurm" => {
            let kavu = n == "Pouncing Kavu";
            for kicked in [false, true] {
                let mut t = g.clone();
                let old = paid(&t);
                resolve208(
                    &mut t,
                    src,
                    Choices {
                        kicked,
                        ..Default::default()
                    },
                );
                let j = find(&t, A, n);
                let x = if !kicked {
                    0
                } else if kavu {
                    2
                } else {
                    3
                };
                let size = if kavu { 1 } else { 3 } + x;
                assert_eq!(
                    paid(&t),
                    old + if kavu { 2 } else { 4 } + if kicked { 3 } else { 0 }
                );
                assert_eq!(plus(&t, j), x);
                assert_eq!(pt(&t, j), (size, size));
                assert_eq!(kw(&t, j, FirstStrike), kavu);
                assert_eq!(kw(&t, j, Haste), kicked);
                assert_eq!(attacks208(&t, j), kicked);
            }
        }
        "Ghostly Flame" => {
            let wall = put(&mut g, db, B, "Abbey Gargoyles", Battlefield);
            let red = put(&mut g, db, A, "Goblin Piker", Battlefield);
            let k = put(&mut g, db, A, "Pyroclasm", Hand);
            for on in [false, true] {
                let mut t = g.clone();
                if on {
                    fresh(&mut t);
                }
                let zap = put(&mut t, db, A, "Shock", Hand);
                assert!(!can_aim208(&t, zap, Object(wall)));
                cast(&mut t, k, vec![]);
                assert_eq!(t.obj(wall).damage, if on { 2 } else { 0 });
                moved(&t, red, Graveyard);
                let mut combat = g.clone();
                if on {
                    fresh(&mut combat);
                }
                next(&mut combat);
                next(&mut combat);
                attack(&mut combat, &[red], B);
                block208(&mut combat, wall, red);
                pass_to208(&mut combat, A, Step::Main2);
                assert_eq!(combat.obj(wall).damage, if on { 2 } else { 0 });
            }
        }
        "Helbrute" => {
            let j = fresh(&mut g);
            assert!(attacks208(&g, j));
            let spell = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, spell, vec![Object(j)]);
            let k = moved(&g, j, Graveyard);
            let other = g.player(A).graveyard[0];
            let before = paid(&g);
            let a = actions(&g, k)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("graveyard cast");
            act(&mut g, a);
            advance(&mut g, Some(Object(other)), quiet);
            moved(&g, other, Exile);
            let back = find(&g, A, n);
            assert_ne!(j, back);
            assert!(attacks208(&g, back));
            assert_eq!(paid(&g), before + 5);
            let mut none = g.clone();
            let spell = put(&mut none, db, A, "Murder", Hand);
            mana(&mut none, db, A);
            cast(&mut none, spell, vec![Object(back)]);
            let k = moved(&none, back, Graveyard);
            assert!(!casting(&none, A, k));
        }
        "Mirran Safehouse" => {
            let j = fresh(&mut g);
            assert!(!mana_ready208(&g, j));
            let k = put(&mut g, db, B, "Llanowar Wastes", Graveyard);
            assert!(mana_ready208(&g, j));
            let cost = put(&mut g, db, A, "Giant Growth", Hand);
            for l in g.battlefield.clone() {
                if g.obj(l).controller == A && g.obj(l).card.name == "Forest" {
                    tap(&mut g, l);
                }
            }
            cast(&mut g, cost, vec![Object(bear)]);
            assert!(g.obj(j).tapped);
            assert_eq!(pt(&g, bear), (5, 5));
            untap208(&mut g, j);
            g.dev(DevOp::Remove { card: k }).unwrap();
            g.refresh();
            assert!(!mana_ready208(&g, j));
            put(&mut g, db, A, "Shivan Reef", Graveyard);
            assert!(mana_ready208(&g, j));
        }
        "Shifting Shadow" => {
            let k = add(&mut g, A, drake, Library);
            let land = add(&mut g, A, land, Library);
            cast(&mut g, src, vec![Object(bear)]);
            let aura = find(&g, A, n);
            assert!(kw(&g, bear, Haste));
            assert_eq!(g.obj(aura).attached_to, Some(bear));
            next(&mut g);
            next(&mut g);
            moved(&g, bear, Graveyard);
            let j = moved(&g, k, Battlefield);
            assert!(kw(&g, j, Haste));
            assert_eq!(g.obj(aura).attached_to, Some(j));
            let bottom = moved(&g, land, Library);
            assert_eq!(g.player(A).library.first(), Some(&bottom));
        }
        "Moritte of the Frost" => {
            for h in [land, bear] {
                let mut t = g.clone();
                act(&mut t, Action::cast(src, vec![]));
                advance(&mut t, Some(Object(h)), quiet);
                let j = *t.battlefield.last().unwrap();
                assert_ne!(j, h);
                let ch = t.chars(j);
                assert_eq!(ch.name, t.chars(h).name);
                assert!(
                    ch.types.has_supertype(Supertype::Legendary)
                        && ch.types.has_supertype(Supertype::Snow)
                );
                if h == bear {
                    assert_eq!(plus(&t, j), 2);
                    assert_eq!(pt(&t, j), (4, 4));
                    assert!(kw(&t, j, Changeling));
                    for ty in ["Zombie", "Elf", "Goblin"] {
                        assert!(t.card_matches(
                            &mtg_engine::card::ValidExpr::parse(ty).unwrap(),
                            j,
                            j,
                            A
                        ));
                    }
                } else {
                    assert_eq!(plus(&t, j), 0);
                    assert!(!kw(&t, j, Changeling));
                    assert!(mana_ready208(&t, j));
                }
            }
        }
        "Estrid's Invocation" => {
            let h = put(&mut g, db, A, "Glorious Anthem", Battlefield);
            assert_eq!(pt(&g, bear), (3, 3));
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(h)), quiet);
            let j = *g.battlefield.last().unwrap();
            assert_ne!(j, h);
            assert_eq!(pt(&g, bear), (4, 4));
            let y = put(&mut g, db, A, "Honor of the Pure", Battlefield);
            next(&mut g);
            let turn = g.turn;
            advance(&mut g, Some(Object(y)), |t| {
                t.turn > turn && t.step == Step::Main1 && quiet(t)
            });
            let out = g.obj(j).moved_to.unwrap();
            assert!(g.player(A).exile.is_empty());
            let back = moved(&g, out, Battlefield);
            assert_eq!(g.chars(back).name, g.chars(y).name);
            assert_eq!(pt(&g, bear), (3, 3));
        }
        "Serra Paragon" => {
            let dead = g.player(A).graveyard[0];
            let burn = g.player(A).graveyard[1];
            let forest = add(&mut g, A, land, Graveyard);
            let too_big = add(&mut g, A, foe, Graveyard);
            assert!(!casting(&g, A, dead));
            fresh(&mut g);
            assert!(casting(&g, A, dead) && casting(&g, A, forest));
            assert!(!casting(&g, A, burn) && !casting(&g, A, too_big));
            let mut t = g.clone();
            play(&mut t, forest);
            let land = moved(&t, forest, Battlefield);
            assert!(!casting(&t, A, dead));
            let paragon = find(&t, A, n);
            t.dev(DevOp::Remove { card: paragon }).unwrap();
            t.refresh();
            let rain = put(&mut t, db, A, "Stone Rain", Hand);
            cast(&mut t, rain, vec![Object(land)]);
            let to_grave = t.obj(land).moved_to.unwrap();
            moved(&t, to_grave, Exile);
            assert_eq!(t.player(A).life, 42);
            play(&mut g, dead);
            let j = find(&g, A, "Walking Corpse");
            assert!(!casting(&g, A, forest));
            let k = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, k, vec![Object(j)]);
            moved(&g, g.obj(j).moved_to.unwrap(), Exile);
            assert_eq!(g.player(A).life, 42);
            next(&mut g);
            next(&mut g);
            assert!(casting(&g, A, forest));
        }
        "Clara Oswald" => {
            for on in [false, true] {
                let mut t = g.clone();
                if on {
                    fresh(&mut t);
                }
                let j = put(&mut t, db, A, "The Doctor, EMH", Hand);
                act(&mut t, Action::cast(j, vec![]));
                advance(&mut t, Some(Object(bear)), quiet);
                assert_eq!(plus(&t, bear), if on { 4 } else { 2 });
                assert_eq!(plus(&t, mine), 0);
            }
        }
        "Animus of Predation" | "Pyretic Hunter" => {
            use mtg_engine::deck_notes::DeckNote;
            for active in [false, true] {
                let mut t = g.clone();
                let note = DeckNote {
                    numbers: vec![2, 6, 3],
                    keywords: vec!["Flying".into(), "Deathtouch".into(), "Lifelink".into()],
                    ..Default::default()
                };
                t.set_deck_note(if active { A } else { B }, n, note);
                if n == "Pyretic Hunter" {
                    act(&mut t, Action::cast(src, vec![]));
                    pass(&mut t);
                    if !active {
                        let j = t.obj(src).moved_to.unwrap();
                        let k = t.obj(j).moved_to.unwrap();
                        moved(&t, k, Graveyard);
                        continue;
                    }
                    let j = find(&t, A, n);
                    assert_eq!(plus(&t, j), 6);
                    assert_eq!(pt(&t, j), (6, 6));
                    assert!(kw(&t, j, Menace));
                    next(&mut t);
                    next(&mut t);
                    attack(&mut t, &[j], B);
                    blocking(&mut t);
                    assert!(t
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: vec![(foe, j)]
                            }
                        )
                        .is_err());
                    act(
                        &mut t,
                        Action::DeclareBlockers {
                            blocks: vec![(foe, j), (drake, j)],
                        },
                    );
                } else {
                    let j = fresh(&mut t);
                    assert_eq!(pt(&t, j), (4, 4));
                    for k in [Flying, Deathtouch, Lifelink] {
                        assert_eq!(kw(&t, j, k), active);
                    }
                    assert!(!kw(&t, j, Haste) && !kw(&t, j, FirstStrike));
                    assert_eq!(t.can_block(foe, j), !active);
                    next(&mut t);
                    next(&mut t);
                    attack(&mut t, &[j], B);
                    pass_to208(&mut t, A, Step::Main2);
                    assert_eq!(t.player(A).life, if active { 44 } else { 40 });
                }
            }
        }
        "Barbara Wright" | "Ian Chesterton" => {
            let mut fixtures=mtg_engine::CardDb::from_texts(["Name:Test Chapter Progression\nManaCost:1 W\nTypes:Enchantment Saga\nK:Chapter:3:First,Second,Third\nSVar:First:DB$ GainLife | Defined$ You | LifeAmount$ 1\nSVar:Second:DB$ GainLife | Defined$ You | LifeAmount$ 3\nSVar:Third:DB$ GainLife | Defined$ You | LifeAmount$ 7"]);
            for on in [false, true] {
                let mut t = g.clone();
                if on {
                    fresh(&mut t);
                }
                let saga = put(&mut t, &mut fixtures, A, "Test Chapter Progression", Hand);
                if n == "Barbara Wright" {
                    act(&mut t, Action::cast(saga, vec![]));
                    if on {
                        advance(&mut t, None, |g| {
                            matches!(
                                g.pending(),
                                Decision::PickNumber {
                                    purpose: Purpose::ReadAhead,
                                    ..
                                }
                            ) || quiet(g)
                        });
                        assert!(matches!(
                            t.pending(),
                            Decision::PickNumber {
                                purpose: Purpose::ReadAhead,
                                min: 1,
                                max: 3,
                                ..
                            }
                        ));
                        act(&mut t, Action::PickNumber { n: 2 });
                    }
                    pass(&mut t);
                    assert_eq!(t.player(A).life, if on { 43 } else { 41 });
                    next(&mut t);
                    next(&mut t);
                    assert_eq!(t.player(A).life, if on { 50 } else { 44 });
                } else {
                    let old = paid(&t);
                    resolve208(
                        &mut t,
                        saga,
                        Choices {
                            times: u32::from(on),
                            ..Default::default()
                        },
                    );
                    assert_eq!(paid(&t), old + if on { 4 } else { 2 });
                    assert_eq!(tokens(&t, A).len(), usize::from(on));
                    assert_eq!(t.player(A).life, if on { 42 } else { 41 });
                }
            }
        }
        "Jabs, Mistress of Mockery" => {
            fresh(&mut g);
            for own in [false, true] {
                let mut t = g.clone();
                let ward = put(
                    &mut t,
                    db,
                    if own { A } else { B },
                    "Soul Warden",
                    Battlefield,
                );
                if !own {
                    let steal = put(&mut t, db, A, "Control Magic", Hand);
                    cast(&mut t, steal, vec![Object(ward)]);
                }
                assert_eq!(t.obj(ward).controller, A);
                let k = add(&mut t, A, mine, Hand);
                cast(&mut t, k, vec![]);
                assert_eq!(t.player(A).life, if own { 41 } else { 42 });
                assert_eq!(t.player(B).life, 40);
            }
        }
        "Keen-Eared Sentry" => {
            for on in [false, true] {
                let mut t = g.clone();
                if on {
                    fresh(&mut t);
                }
                next(&mut t);
                mana(&mut t, db, B);
                mana(&mut t, db, B);
                let zap = put(&mut t, db, B, "Shock", Hand);
                assert_eq!(can_aim208(&t, zap, Player(A)), !on);
                assert!(can_aim208(&t, zap, Player(B)));
                let mut venture = |t: &mut Game| {
                    let x = put(t, db, B, "Displacer Beast", Hand);
                    cast(t, x, vec![]);
                    t.seat_markers(B).dungeon.unwrap()
                };
                let room = venture(&mut t);
                let second = venture(&mut t);
                assert_eq!(room == second, on);
                next(&mut t);
                next(&mut t);
                let third = venture(&mut t);
                assert_ne!(third, second);
            }
        }
        "Krark's Thumb" => {
            let w = put(&mut g, db, A, "Wild Wurm", Hand);
            let mut choice_found = false;
            for seed in 1..32 {
                let mut t = g.clone();
                fresh(&mut t);
                t.rng = mtg_engine::rng::Rng::new(seed);
                act(&mut t, Action::cast(w, vec![]));
                advance(&mut t, None, |u| {
                    matches!(
                        u.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::CoinKeep,
                            ..
                        }
                    ) || quiet(u)
                });
                if quiet(&t) {
                    continue;
                }
                for keep in [0, 1] {
                    let mut trial = t.clone();
                    act(&mut trial, Action::PickOptions { picks: vec![keep] });
                    pass(&mut trial);
                    assert_eq!(
                        trial
                            .player(A)
                            .hand
                            .iter()
                            .any(|&id| trial.obj(id).card.name == "Wild Wurm"),
                        keep == 1
                    );
                    assert_eq!(
                        trial
                            .battlefield
                            .iter()
                            .any(|&id| trial.obj(id).card.name == "Wild Wurm"),
                        keep == 0
                    );
                }
                choice_found = true;
                break;
            }
            assert!(choice_found);
        }
        "Xenosquirrels" => {
            let j = fresh(&mut g);
            assert_eq!(plus(&g, j), 2);
            for (result, option, draw) in [(19, None, 2), (19, Some(0), 3), (20, Some(1), 2)] {
                let mut t = g.clone();
                t.dev(DevOp::RigRoll { result }).unwrap();
                let k = put(&mut t, db, A, "Contact Other Plane", Hand);
                act(&mut t, Action::cast(k, vec![]));
                advance(&mut t, None, |g| {
                    matches!(
                        g.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::DieModify,
                            ..
                        }
                    ) || quiet(g)
                });
                assert!(matches!(
                    t.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::DieModify,
                        min: 0,
                        max: 1,
                        ..
                    }
                ));
                act(
                    &mut t,
                    Action::PickOptions {
                        picks: option.into_iter().collect(),
                    },
                );
                pass(&mut t);
                assert_eq!(plus(&t, j), if option.is_some() { 1 } else { 2 });
                assert_eq!(t.player(A).hand.len(), draw);
            }
        }
        "Wild-Magic Sorcerer" => {
            fresh(&mut g);
            let impulse = put(&mut g, db, A, "Reckless Impulse", Hand);
            let second = add(&mut g, A, bear, Library);
            let first = add(&mut g, A, drake, Library);
            cast(&mut g, impulse, vec![]);
            let first = moved(&g, first, Exile);
            let second = moved(&g, second, Exile);
            add(&mut g, A, mine, Library);
            let a = actions(&g, first)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            act(&mut g, a);
            assert_eq!(g.stack.len(), 2);
            advance(&mut g, None, |t| t.cast_window().is_some() || quiet(t));
            let card = g.cast_window().expect("cascade").card;
            assert_eq!(g.obj(card).card.name, "Memnite");
            play(&mut g, card);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == "Memnite" && g.obj(i).controller == A)
                    .count(),
                2
            );
            let a = actions(&g, second)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            act(&mut g, a);
            assert_eq!(g.stack.len(), 1);
            pass(&mut g);
        }
        "Pulmonic Sliver" => {
            let me = fresh(&mut g);
            let other = put(&mut g, db, A, "Sentinel Sliver", Battlefield);
            assert!(kw(&g, other, Flying) && kw(&g, me, Flying));
            for target in [other, me] {
                for spell in [
                    "Murder",
                    if target == me {
                        "Lightning Bolt"
                    } else {
                        "Shock"
                    },
                ] {
                    let mut t = g.clone();
                    let x = put(&mut t, db, A, spell, Hand);
                    act(&mut t, Action::cast(x, vec![Object(target)]));
                    advance(&mut t, None, |u| {
                        matches!(
                            u.pending(),
                            Decision::PickOptions {
                                purpose: Purpose::Optional,
                                ..
                            }
                        ) || quiet(u)
                    });
                    assert!(
                        matches!(
                            t.pending(),
                            Decision::PickOptions {
                                player: A,
                                purpose: Purpose::Optional,
                                ..
                            }
                        ),
                        "{spell}: {:?}",
                        t.pending()
                    );
                    for top in [false, true] {
                        let mut branch = t.clone();
                        act(&mut branch, Action::yes(top));
                        pass(&mut branch);
                        if top {
                            assert_eq!(
                                branch.player(A).library.last(),
                                Some(&moved(&branch, target, Library))
                            );
                        } else {
                            moved(&branch, target, Graveyard);
                        }
                        if target == me {
                            assert!(!kw(&branch, other, Flying));
                        }
                    }
                }
            }
        }
        _ => unreachable!(),
    }
}
