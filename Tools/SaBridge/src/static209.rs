fn handles_209(n: &str) -> bool {
    matches!(
        n,
        "Bard's Bow"
            | "Machinist's Arsenal"
            | "Ninja's Blades"
            | "Samurai's Katana"
            | "Bladehold War-Whip"
            | "Ace's Baseball Bat"
            | "Commander's Plate"
            | "Captain Eberhart"
            | "Catalyst Stone"
            | "Patrician Geist"
            | "Drannith Magistrate"
            | "Containment Priest"
            | "Energy Storm"
            | "Encroaching Mycosynth"
            | "Rootpath Purifier"
            | "Swimmer in Nightmares"
            | "Masako the Humorless"
            | "Hexmark Destroyer"
            | "Wayward Swordtooth"
            | "Harmonic Prodigy"
            | "Katara, the Fearless"
            | "Twinflame Travelers"
            | "Deadeye Navigator"
            | "Thundering Mightmare"
            | "Tannuk, Steadfast Second"
            | "Kaheera, the Orphanguard"
            | "Long-Forgotten Gohei"
            | "Mirror Box"
            | "Raised by Giants"
            | "Cultist of the Absolute"
            | "Sylvia Brightspear"
            | "Achilles Davenport"
            | "Splinter, Hamato Yoshi"
            | "The Squadron Sinister"
            | "Surgical Metamorph"
            | "Gigantoplasm"
            | "Protean Raider"
            | "Maestros Ascendancy"
            | "Niv-Mizzet, Supreme"
            | "Wire Surgeons"
            | "Graywater's Fixer"
            | "Pulmonic Sliver"
            | "Homing Sliver"
            | "Prismari, the Inspiration"
            | "Memory Crystal"
            | "Gloom"
            | "Mai and Zuko"
            | "Wall of Shadows"
            | "Marble Priest"
            | "Gaea's Revenge"
            | "Masked Gorgon"
            | "Rebbec, Architect of Ascension"
            | "Sage of the Beyond"
            | "Blast-Furnace Hellkite"
            | "Hunting Velociraptor"
            | "Hand of Emrakul"
            | "Detective's Phoenix"
            | "Feasting Hobbit"
            | "Painter's Servant"
            | "Desert Nomads"
            | "Antagonist Incorporator"
            | "Lost in Thought"
    )
}
fn check_209(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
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
    let choice = |t: &mut Game, yes| {
        advance(t, None, |u| {
            matches!(u.pending(), Decision::PickOptions { .. })
        });
        act(t, Action::yes(yes));
    };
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
        "Bard's Bow"
        | "Machinist's Arsenal"
        | "Ninja's Blades"
        | "Samurai's Katana"
        | "Bladehold War-Whip" => {
            let j = fresh(&mut g);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            let k = ts[0];
            assert_eq!(g.obj(j).attached_to, Some(k));
            let (kind, power) = match n {
                "Bard's Bow" => ("Bard", 3),
                "Machinist's Arsenal" => ("Artificer", 5),
                "Ninja's Blades" => ("Ninja", 2),
                "Samurai's Katana" => ("Samurai", 3),
                _ => ("Rebel", 2),
            };
            assert_eq!(pt(&g, k), (power, power));
            assert!(g.chars(k).types.has_subtype(kind));
            if n != "Bladehold War-Whip" {
                assert!(g.chars(k).types.has_subtype("Hero"));
            }
            match n {
                "Bard's Bow" => assert!(kw(&g, k, Reach)),
                "Machinist's Arsenal" => {
                    add(&mut g, A, mine, Battlefield);
                    assert_eq!(pt(&g, k), (7, 7));
                }
                "Samurai's Katana" => assert!(kw(&g, k, Trample) && kw(&g, k, Haste)),
                "Ninja's Blades" => {
                    activate(&mut g, j, &[Object(bear)]);
                    let lib = g.player(A).library.len();
                    let k = add(&mut g, A, bear, Hand);
                    attack(&mut g, &[bear], B);
                    advance(&mut g, Some(Object(k)), |u| {
                        quiet(u) && u.step == Step::Main2
                    });
                    moved(&g, k, Graveyard);
                    assert_eq!(g.player(B).life, 35);
                    assert_eq!(g.player(A).library.len() + 1, lib);
                }
                _ => {
                    assert!(kw(&g, k, DoubleStrike));
                    let x = put(&mut g, db, A, "Darksteel Axe", Battlefield);
                    let old = paid(&g);
                    activate(&mut g, x, &[Object(bear)]);
                    assert_eq!(paid(&g), old + 1);
                }
            }
        }
        "Ace's Baseball Bat" | "Commander's Plate" => {
            let c = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            cast(&mut g, c, vec![]);
            let host = find(&g, A, "Isamaru, Hound of Konda");
            let j = fresh(&mut g);
            let old = paid(&g);
            let equip=actions(&g,j).into_iter().find(|a|matches!(a,Action::Activate{index,choices,..} if choices.targets.iter().flatten().copied().eq([Object(host)]) && g.activation_cost(A,j,*index,choices).is_some_and(|m|m.mana_value()==if n=="Ace's Baseball Bat"{1}else{3}))).unwrap();
            act(&mut g, equip);
            pass(&mut g);
            if n == "Ace's Baseball Bat" {
                assert_eq!(paid(&g), old + 1);
                assert_eq!(pt(&g, host), (5, 2));
                assert!(!kw(&g, host, FirstStrike));
                next(&mut g);
                next(&mut g);
                let k = put(&mut g, db, B, "Dalek Drone", Battlefield);
                attack(&mut g, &[host], B);
                assert!(kw(&g, host, FirstStrike));
                blocking(&mut g);
                assert!(g
                    .clone()
                    .submit(B, Action::DeclareBlockers { blocks: vec![] })
                    .is_err());
                act(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(k, host)],
                    },
                );
            } else {
                assert_eq!(paid(&g), old + 3);
                assert_eq!(pt(&g, host), (5, 5));
                for (h, ok) in [
                    ("Holy Strength", true),
                    ("Shock", false),
                    ("Murder", false),
                    ("Giant Growth", false),
                    ("Unsummon", false),
                ] {
                    let x = put(&mut g, db, A, h, Hand);
                    assert_eq!(can_aim208(&g, x, Object(host)), ok);
                    assert!(can_aim208(&g, x, Object(bear)));
                }
            }
        }
        "Captain Eberhart" => {
            fresh(&mut g);
            for p in [A, B] {
                if p == B {
                    next(&mut g);
                    mana(&mut g, db, B);
                }
                add(&mut g, p, drake, Library);
                let k = put(&mut g, db, p, "Divination", Hand);
                cast(&mut g, k, vec![]);
                let x = *g
                    .player(p)
                    .hand
                    .iter()
                    .find(|&&x| g.obj(x).card.name == "Wind Drake")
                    .unwrap();
                assert_eq!(
                    g.spell_cost(p, x, &Choices::default()).mana_value(),
                    if p == A { 2 } else { 4 }
                );
                cast(&mut g, x, vec![]);
            }
        }
        "Catalyst Stone" | "Patrician Geist" | "Drannith Magistrate" => {
            let id = fresh(&mut g);
            if n == "Patrician Geist" {
                let spirit = put(&mut g, db, A, "Accursed Spirit", Battlefield);
                assert_eq!(pt(&g, spirit), (4, 3));
                assert_eq!(pt(&g, id), (2, 2));
            }
            for p in [A, B] {
                if p == B {
                    next(&mut g);
                    mana(&mut g, db, B);
                }
                let k = put(&mut g, db, p, "Faithless Looting", Graveyard);
                let choices = Choices {
                    flashback: true,
                    ..Default::default()
                };
                let forbid = n == "Drannith Magistrate" && p == B;
                assert_eq!(casting(&g, p, k), !forbid);
                if forbid {
                    let h = put(&mut g, db, B, "Faithless Looting", Hand);
                    assert!(casting(&g, B, h));
                    continue;
                }
                let want = match (n, p) {
                    ("Catalyst Stone", A) => 1,
                    ("Catalyst Stone", _) => 5,
                    ("Patrician Geist", A) => 2,
                    _ => 3,
                };
                assert_eq!(g.spell_cost(p, k, &choices).mana_value(), want);
                resolve208(&mut g, k, choices);
                assert!(g
                    .player(p)
                    .exile
                    .iter()
                    .any(|&i| g.obj(i).card.name == "Faithless Looting"));
            }
        }

        "Containment Priest" => {
            fresh(&mut g);
            let x = put(&mut g, db, A, "Zombify", Hand);
            let y = g.player(A).graveyard[0];
            cast(&mut g, x, vec![Object(y)]);
            moved(&g, y, Exile);
            let j = put(&mut g, db, A, "Walking Corpse", Hand);
            cast(&mut g, j, vec![]);
            find(&g, A, "Walking Corpse");
            let t = put(&mut g, db, A, "Raise the Alarm", Hand);
            cast(&mut g, t, vec![]);
            assert_eq!(tokens(&g, A).len(), 2);
        }
        "Energy Storm" => {
            fresh(&mut g);
            tap(&mut g, drake);
            let k = put(&mut g, db, A, "Shock", Hand);
            cast(&mut g, k, vec![Player(B)]);
            assert_eq!(g.player(B).life, 40);
            let j = put(&mut g, db, A, "Lava Spike", Hand);
            cast(&mut g, j, vec![Player(B)]);
            assert_eq!(g.player(B).life, 40);
            next(&mut g);
            assert!(g.obj(drake).tapped);
            next(&mut g);
            assert!(!g.battlefield.iter().any(|&x| g.obj(x).card.name == n));
        }
        "Encroaching Mycosynth" | "Rootpath Purifier" => {
            let j = fresh(&mut g);
            let mut ids = vec![];
            let artifact = n == "Encroaching Mycosynth";
            for z in [Battlefield, Hand, Graveyard, Library, Exile] {
                let k = put(
                    &mut g,
                    db,
                    A,
                    if artifact {
                        "Runeclaw Bear"
                    } else {
                        "Command Tower"
                    },
                    z,
                );
                if artifact {
                    assert!(g.chars(k).is(CardType::Artifact));
                } else {
                    assert_eq!(
                        g.chars(k).types.has_supertype(Supertype::Basic),
                        matches!(z, Battlefield | Library)
                    );
                }
                ids.push(k);
            }
            assert!(!g.chars(land).is(CardType::Artifact) && !g.chars(foe).is(CardType::Artifact));
            g.dev(DevOp::Remove { card: j }).unwrap();
            g.refresh();
            for k in ids {
                assert!(
                    !g.chars(k).is(CardType::Artifact)
                        && !g.chars(k).types.has_supertype(Supertype::Basic)
                );
            }
        }
        "Swimmer in Nightmares" => {
            let j = fresh(&mut g);
            assert_eq!(pt(&g, j), (1, 4));
            while g.player(B).graveyard.len() < 10 {
                assert_eq!(pt(&g, j), (1, 4));
                add(&mut g, B, bear, Graveyard);
            }
            assert_eq!(pt(&g, j), (4, 4));
            assert!(g.can_block(foe, j));
            put(&mut g, db, A, "Ashiok, Dream Render", Battlefield);
            assert!(!g.can_block(foe, j));
        }
        "Masako the Humorless" => {
            next(&mut g);
            tap(&mut g, bear);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(foe, Player(A))],
                },
            );
            pass_to208(&mut g, A, Step::DeclareAttackers);
            cast(&mut g, src, vec![]);
            block208(&mut g, bear, foe);
            next(&mut g);
            moved(&g, bear, Graveyard);
            assert_eq!(g.player(A).life, 40);
        }
        "Hexmark Destroyer" => {
            let k = add(&mut g, A, src, Graveyard);
            activate(&mut g, k, &[]);
            let j = find(&g, A, n);
            setup(&mut g, db, "Rumbling Baloth", B, 3);
            attack(&mut g, &[j], B);
            blocking(&mut g);
            let blocks: Vec<_> = g
                .battlefield
                .iter()
                .filter(|&&i| g.obj(i).controller == B && g.is_creature(i))
                .map(|&i| (i, j))
                .collect();
            assert_eq!(blocks.len(), 6);
            assert!(g
                .clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: blocks[..5].to_vec()
                    }
                )
                .is_err());
            act(&mut g, Action::DeclareBlockers { blocks });
            next(&mut g);
            moved(&g, j, Exile);
        }
        "Wayward Swordtooth" => {
            for k in g.battlefield.clone() {
                if g.obj(k).controller == A && g.chars(k).is(CardType::Land) {
                    g.dev(DevOp::Remove { card: k }).unwrap();
                }
            }
            setup(&mut g, db, "Forest", A, 4);
            let j = fresh(&mut g);
            assert!(g.cant_block(j));
            next(&mut g);
            next(&mut g);
            assert!(!attacks208(&g, j));
            for i in 0..3 {
                let k = put(&mut g, db, A, "Forest", Hand);
                assert_eq!(casting(&g, A, k), i < 2);
                if i < 2 {
                    play(&mut g, k);
                }
            }
            let k = add(&mut g, A, mine, Hand);
            cast(&mut g, k, vec![]);
            assert!(!g.cant_block(j) && attacks208(&g, j));
        }
        "Harmonic Prodigy" | "Katara, the Fearless" | "Twinflame Travelers" => {
            let h = match n {
                "Harmonic Prodigy" => "Elvish Visionary",
                "Katara, the Fearless" => "Hada Freeblade",
                _ => "Mulldrifter",
            };
            for on in [false, true] {
                let mut t = g.clone();
                if on {
                    fresh(&mut t);
                }
                let lib = t.player(A).library.len();
                let j = put(&mut t, db, A, h, Hand);
                cast(&mut t, j, vec![]);
                let copies = if on { 2 } else { 1 };
                if h == "Hada Freeblade" {
                    assert_eq!(plus(&t, find(&t, A, h)), copies);
                } else {
                    assert_eq!(
                        lib - t.player(A).library.len(),
                        (copies as usize) * if h == "Mulldrifter" { 2 } else { 1 }
                    );
                }
            }
        }
        "Deadeye Navigator" | "Thundering Mightmare" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(bear)), quiet);
            let j = find(&g, A, n);
            if n == "Deadeye Navigator" {
                for x in [j, bear] {
                    let mut t = g.clone();
                    activate(&mut t, x, &[]);
                    let ex = t.obj(x).moved_to.unwrap();
                    let moved = moved(&t, ex, Battlefield);
                    assert_eq!(t.obj(moved).card.name, g.obj(x).card.name);
                    assert!(t.player(A).exile.is_empty());
                }
                assert!(actions(&g, mine).is_empty());
            } else {
                mana(&mut g, db, B);
                next(&mut g);
                let k = add(&mut g, B, his, Hand);
                cast(&mut g, k, vec![]);
                assert_eq!(plus(&g, j), 1);
                assert_eq!(plus(&g, bear), 1);
                assert_eq!(plus(&g, mine), 0);
            }
        }

        "Tannuk, Steadfast Second" => {
            let id = fresh(&mut g);
            assert!(kw(&g, mine, Haste) && kw(&g, bear, Haste) && !kw(&g, id, Haste));
            for h in ["Darksteel Axe", "Goblin Piker"] {
                let mut t = g.clone();
                let k = put(&mut t, db, A, h, Hand);
                alt208(&mut t, k, AltCast::Warp);
                let j = find(&t, A, h);
                next(&mut t);
                let ex = moved(&t, j, Exile);
                next(&mut t);
                play(&mut t, ex);
                find(&t, A, h);
            }
        }
        "Kaheera, the Orphanguard" => {
            let j = fresh(&mut g);
            assert_eq!(pt(&g, j), (3, 2));
            assert_eq!(pt(&g, bear), (2, 2));
            assert_eq!(pt(&g, foe), (4, 4));
            for h in [
                "Savannah Lions",
                "Air Elemental",
                "Nightmare",
                "Colossal Dreadmaw",
                "Rumbling Baloth",
            ] {
                let k = put(&mut g, db, A, h, Hand);
                let x = add(&mut g, A, k, Battlefield);
                let p = if h == "Nightmare" {
                    let count = g
                        .battlefield
                        .iter()
                        .filter(|&&y| {
                            g.obj(y).controller == A && g.chars(y).types.has_subtype("Swamp")
                        })
                        .count() as i32;
                    (count, count)
                } else {
                    pt(&g, k)
                };
                growth(&g, x, p, 1, 1);
                assert!(kw(&g, x, Vigilance));
            }
        }
        "Long-Forgotten Gohei" => {
            let j = put(&mut g, db, A, "Kodama's Reach", Hand);
            assert_eq!(cost208(&g, j), 3);
            fresh(&mut g);
            assert_eq!(cost208(&g, j), 2);
            let spirit = put(&mut g, db, A, "Accursed Spirit", Battlefield);
            assert_eq!(pt(&g, spirit), (4, 3));
            assert_eq!(pt(&g, bear), (2, 2));
        }
        "Mirror Box" => {
            fresh(&mut g);
            let k = add(&mut g, A, bear, Battlefield);
            assert_eq!(pt(&g, k), (3, 3));
            assert_eq!(pt(&g, bear), (3, 3));
            for i in 1..=2 {
                let c = put(&mut g, db, A, "Isamaru, Hound of Konda", Hand);
                cast(&mut g, c, vec![]);
                let count = g
                    .battlefield
                    .iter()
                    .filter(|&&j| g.obj(j).card.name == "Isamaru, Hound of Konda")
                    .count();
                assert_eq!(count, i);
                assert_eq!(
                    pt(&g, find(&g, A, "Isamaru, Hound of Konda")),
                    (2 + i as i32, 2 + i as i32)
                );
            }
        }
        "Raised by Giants" | "Cultist of the Absolute" => {
            let k = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            cast(&mut g, k, vec![]);
            let host = find(&g, A, "Isamaru, Hound of Konda");
            fresh(&mut g);
            if n == "Raised by Giants" {
                assert_eq!(pt(&g, host), (10, 10));
                assert!(g.chars(host).types.has_subtype("Giant"));
            } else {
                assert_eq!(pt(&g, host), (5, 5));
                assert!(kw(&g, host, Deathtouch) && kw(&g, host, Flying));
                assert!(g.chars(host).keywords.iter().any(|k| matches!(k, Ward(_))));
                next(&mut g);
                next(&mut g);
                assert_eq!(g.player(A).graveyard.len(), 3);
            }
            assert_eq!(pt(&g, bear), (2, 2));
        }
        "Sylvia Brightspear" => {
            let partner = "Khorvath Brightflame";
            let other = put(&mut g, db, A, partner, Library);
            let host = put(&mut g, db, A, "Shivan Dragon", Battlefield);
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Player(A)), |t| {
                matches!(t.pending(), Decision::PickCards { .. }) || quiet(t)
            });
            advance(&mut g, Some(Object(other)), quiet);
            moved(&g, other, Hand);
            assert!(kw(&g, host, DoubleStrike));
        }
        "Achilles Davenport" => {
            let k = put(&mut g, db, A, "Royal Assassin", Battlefield);
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[k], B);
            pass_to208(&mut g, A, Step::Main2);
            let old = paid(&g);
            alt208(&mut g, src, AltCast::Freerunning);
            assert_eq!(paid(&g), old + 2);
            assert_eq!(pt(&g, k), (2, 2));
            assert_eq!(pt(&g, find(&g, A, n)), (3, 3));
        }
        "Splinter, Hamato Yoshi" => {
            let k = put(&mut g, db, A, "Ninja of the Deep Hours", Battlefield);
            attack(&mut g, &[bear], B);
            pass_to208(&mut g, A, Step::DeclareBlockers);
            alt208(&mut g, src, AltCast::Sneak);
            let j = find(&g, A, n);
            moved(&g, bear, Hand);
            assert!(g.obj(j).tapped);
            assert_eq!(pt(&g, k), (3, 3));
            next(&mut g);
            assert_eq!(g.player(B).life, 39);
        }
        "The Squadron Sinister" => {
            let k = put(&mut g, db, A, "Faithless Looting", Hand);
            cast(&mut g, k, vec![]);
            let ex = moved(&g, src, Graveyard);
            let h = put(&mut g, db, A, "Swarm, Being of Bees", Battlefield);
            alt208(&mut g, ex, AltCast::Mayhem);
            assert_eq!(pt(&g, h), (4, 4));
            assert!(kw(&g, h, Haste));
            assert_eq!(pt(&g, bear), (2, 2));
        }
        "Surgical Metamorph" | "Gigantoplasm" | "Protean Raider" => {
            if n == "Protean Raider" {
                let mut t = g.clone();
                fresh(&mut t);
                attack(&mut g, &[bear], B);
                pass_to208(&mut g, A, Step::Main2);
            }
            if n == "Surgical Metamorph" {
                let x = add(&mut g, B, src, Hand);
                assert_eq!(cost208(&g, src), 4);
                assert_eq!(g.spell_cost(B, x, &Choices::default()).mana_value(), 3);
            }
            let old = g.battlefield.clone();
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(foe)), quiet);
            let j = *g.battlefield.iter().find(|i| !old.contains(i)).unwrap();
            assert_eq!(g.chars(j).name, "Rumbling Baloth");
            assert_eq!(pt(&g, j), (4, 4));
            if n == "Surgical Metamorph" {
                assert!(g.chars(j).is(CardType::Artifact));
            }
            if n == "Gigantoplasm" {
                act(
                    &mut g,
                    Action::Activate {
                        source: j,
                        index: 0,
                        choices: Choices {
                            x: 3,
                            ..Default::default()
                        },
                    },
                );
                pass(&mut g);
                assert_eq!(pt(&g, j), (3, 3));
            }
        }
        "Maestros Ascendancy" => {
            fresh(&mut g);
            let k = put(&mut g, db, A, "Divination", Graveyard);
            let other = add(&mut g, A, k, Graveyard);
            let lib = g.player(A).library.len();
            assert!(casting(&g, A, k));
            play(&mut g, k);
            assert_eq!(g.player(A).library.len() + 2, lib);
            assert!(!casting(&g, A, other));
            assert!(g
                .player(A)
                .exile
                .iter()
                .any(|&i| g.obj(i).card.name == "Divination"));
            assert!(!g.battlefield.contains(&mine) || !g.battlefield.contains(&bear));
        }
        "Niv-Mizzet, Supreme" => {
            fresh(&mut g);
            let j = put(&mut g, db, A, "Lightning Helix", Graveyard);
            let k = add(&mut g, A, land, Hand);
            let a=actions(&g,j).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|q|*q==Player(B)))).unwrap();
            act(&mut g, a);
            pass(&mut g);
            assert_eq!(g.player(B).life, 37);
            moved(&g, k, Graveyard);
            assert_eq!(g.player(A).exile.len(), 1);
        }
        "Wire Surgeons" | "Graywater's Fixer" => {
            fresh(&mut g);
            let k = put(
                &mut g,
                db,
                A,
                if n == "Wire Surgeons" {
                    "Memnite"
                } else {
                    "Royal Assassin"
                },
                Graveyard,
            );
            activate(&mut g, k, &[]);
            moved(&g, k, Exile);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert!(kw(&g, ts[0], Haste) && g.must_attack(ts[0]));
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "Pulmonic Sliver" => {
            fresh(&mut g);
            let j = put(&mut g, db, A, "Sentinel Sliver", Battlefield);
            assert!(kw(&g, j, Flying));
            let k = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, k, vec![Object(j)]);
            assert_eq!(g.player(A).library.last(), Some(&moved(&g, j, Library)));
        }
        "Homing Sliver" => {
            for own in [false, true] {
                let mut t = g.clone();
                let card = if own {
                    src
                } else {
                    fresh(&mut t);
                    put(&mut t, db, A, "Sentinel Sliver", Hand)
                };
                let target = put(&mut t, db, A, "Sentinel Sliver", Library);
                let a = actions(&t, card)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                act(&mut t, a);
                advance(&mut t, Some(Object(target)), quiet);
                moved(&t, card, Graveyard);
                moved(&t, target, Hand);
            }
        }
        "Prismari, the Inspiration" => {
            fresh(&mut g);
            let x = add(&mut g, A, mine, Hand);
            cast(&mut g, x, vec![]);
            let k = put(&mut g, db, A, "Divination", Hand);
            let old = g.player(A).library.len();
            cast(&mut g, k, vec![]);
            assert_eq!(old - g.player(A).library.len(), 6);
        }
        "Memory Crystal" => {
            fresh(&mut g);
            let k = put(&mut g, db, A, "Whispers of the Muse", Hand);
            let lib = g.player(A).library.len();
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
            assert_eq!(g.player(A).library.len() + 1, lib);
            assert!(g
                .player(A)
                .hand
                .iter()
                .any(|&i| g.obj(i).card.name == "Whispers of the Muse"));
        }
        "Gloom" => {
            let j = put(&mut g, db, A, "Savannah Lions", Hand);
            let k = put(&mut g, db, A, "Mobilization", Battlefield);
            assert_eq!(cost208(&g, j), 1);
            fresh(&mut g);
            assert_eq!(cost208(&g, j), 4);
            assert_eq!(
                g.activation_cost(A, k, 0, &Choices::default())
                    .unwrap()
                    .mana_value(),
                6
            );
        }
        "Mai and Zuko" => {
            let j = fresh(&mut g);
            next(&mut g);
            act(&mut g, Action::Pass);
            for h in ["Hada Freeblade", "Memnite"] {
                let k = put(&mut g, db, A, h, Hand);
                assert!(casting(&g, A, k));
            }
            let k = add(&mut g, A, bear, Hand);
            assert!(!casting(&g, A, k));
            next(&mut g);
            attack(&mut g, &[j], B);
            assert_eq!(g.player(A).pool.count(3), 3);
        }
        "Wall of Shadows" => {
            fresh(&mut g);
            let j = find(&g, A, n);
            next(&mut g);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(foe, Player(A))],
                },
            );
            block208(&mut g, j, foe);
            next(&mut g);
            assert!(g.battlefield.contains(&j));
            let k = put(&mut g, db, A, "Tunnel", Hand);
            assert!(!can_aim208(&g, k, Object(j)));
        }
        "Marble Priest" => {
            let j = fresh(&mut g);
            let k = put(&mut g, db, B, "Wall of Spears", Battlefield);
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[j], B);
            blocking(&mut g);
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            act(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(k, j)],
                },
            );
            pass_to208(&mut g, A, Step::Main2);
            assert_eq!(g.obj(j).damage, 0);
        }
        "Gaea's Revenge" => {
            let j = fresh(&mut g);
            let k = put(&mut g, db, A, "Shock", Hand);
            let x = put(&mut g, db, A, "Giant Growth", Hand);
            assert!(g
                .clone()
                .submit(A, Action::cast(k, vec![Object(j)]))
                .is_err());
            assert!(!can_aim208(&g, k, Object(j)));
            assert!(can_aim208(&g, x, Object(j)));
            cast(&mut g, x, vec![Object(j)]);
            assert_eq!(pt(&g, j), (11, 8));
        }
        "Masked Gorgon" => {
            let j = fresh(&mut g);
            assert!(!g.can_block(j, foe));
            assert!(g.can_block(foe, j));
            while g.player(A).graveyard.len() < 7 {
                add(&mut g, A, land, Graveyard);
            }
            assert!(!g.can_block(foe, j));
            let k = put(&mut g, db, A, "Giant Growth", Hand);
            assert!(!can_aim208(&g, k, Object(j)));
        }
        "Rebbec, Architect of Ascension" => {
            let j = fresh(&mut g);
            let k = put(&mut g, db, A, "Shock", Hand);
            assert!(can_aim208(&g, k, Object(mine)));
            put(&mut g, db, A, "Darksteel Axe", Battlefield);
            assert!(!can_aim208(&g, k, Object(mine)));
            assert!(can_aim208(&g, k, Object(j)));
        }
        "Sage of the Beyond" => {
            activate(&mut g, src, &[]);
            let j = moved(&g, src, Exile);
            assert!(!casting(&g, A, j));
            next(&mut g);
            next(&mut g);
            alt208(&mut g, j, AltCast::Foretold);
            find(&g, A, n);
            let x = put(&mut g, db, A, "Faithless Looting", Graveyard);
            let old = paid(&g);
            resolve208(
                &mut g,
                x,
                Choices {
                    flashback: true,
                    ..Default::default()
                },
            );
            assert_eq!(paid(&g), old + 1);
        }
        "Blast-Furnace Hellkite" => {
            let k = put(&mut g, db, A, "Darksteel Axe", Battlefield);
            g.dev(DevOp::Remove { card: mine }).unwrap();
            g.refresh();
            let old = paid(&g);
            alt208(&mut g, src, AltCast::Offering);
            moved(&g, k, Graveyard);
            assert_eq!(paid(&g), old + 8);
            assert!(!kw(&g, bear, DoubleStrike));
            attack(&mut g, &[bear], B);
            assert!(kw(&g, bear, DoubleStrike));
            next(&mut g);
            assert_eq!(g.player(B).life, 36);
        }
        "Hunting Velociraptor" => {
            let j = fresh(&mut g);
            next(&mut g);
            next(&mut g);
            let x = put(&mut g, db, A, "Colossal Dreadmaw", Hand);
            assert!(!actions(&g, x).iter().any(
                |a| matches!(a,Action::Cast{choices,..} if choices.alt==Some(AltCast::Prowl))
            ));
            attack(&mut g, &[j], B);
            pass_to208(&mut g, A, Step::Main2);
            let old = paid(&g);
            alt208(&mut g, x, AltCast::Prowl);
            find(&g, A, "Colossal Dreadmaw");
            assert_eq!(paid(&g), old + 3);
        }
        "Hand of Emrakul" => {
            let x = put(&mut g, db, A, "Nest Invader", Hand);
            cast(&mut g, x, vec![]);
            let k = put(&mut g, db, A, "Brood Birthing", Hand);
            cast(&mut g, k, vec![]);
            assert_eq!(tokens(&g, A).len(), 4);
            let old = paid(&g);
            alt208(&mut g, src, AltCast::Static(0));
            assert_eq!(paid(&g), old);
            assert_eq!(tokens(&g, A).len(), 0);
            let j = find(&g, A, n);
            next(&mut g);
            next(&mut g);
            let before = g.battlefield.len();
            attack(&mut g, &[j], B);
            assert_eq!(g.battlefield.len(), before - 1);
        }
        "Detective's Phoenix" => {
            let j = add(&mut g, A, src, Graveyard);
            let k = put(&mut g, db, A, "Colossal Dreadmaw", Graveyard);
            let a=actions(&g,j).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.bestow&&choices.targets.iter().flatten().any(|t|*t==Object(bear)))).unwrap();
            act(&mut g, a);
            pass(&mut g);
            let id = find(&g, A, n);
            assert_eq!(g.obj(id).attached_to, Some(bear));
            assert_eq!(pt(&g, bear), (4, 4));
            assert!(kw(&g, bear, Haste) && kw(&g, bear, Flying));
            moved(&g, k, Exile);
        }
        "Feasting Hobbit" => {
            let x = put(&mut g, db, A, "Gilded Goose", Hand);
            cast(&mut g, x, vec![]);
            let food = tokens(&g, A)[0];
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(food)), quiet);
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), 3);
            assert!(!g.battlefield.contains(&food));
            assert!(!g.can_block(foe, j));
            counters208(&mut g, foe, CounterKind::P1P1, 1);
            assert!(g.can_block(foe, j));
        }
        "Painter's Servant" => {
            let k = add(&mut g, B, his, Graveyard);
            let x = add(&mut g, A, mine, Hand);
            let y = add(&mut g, B, mine, Library);
            let j = fresh(&mut g);
            let colors = g.chars(mine).colors.clone();
            assert_eq!(colors.len(), 1);
            for i in [k, x, y, j, his] {
                assert_eq!(g.chars(i).colors, colors);
            }
            let z = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, z, vec![Object(j)]);
            for i in [k, x, y, his] {
                assert!(g.chars(i).colors.is_empty());
            }
        }
        "Desert Nomads" => {
            let j = fresh(&mut g);
            assert!(g.can_block(foe, j));
            let h = put(&mut g, db, B, "Desert", Battlefield);
            assert!(!g.can_block(foe, j));
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[j], B);
            pass_to208(&mut g, B, Step::EndCombat);
            let a=g.legal_actions_of_card(B,h).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|t|*t==Object(j)))).unwrap();
            act(&mut g, a);
            pass(&mut g);
            assert_eq!(g.obj(j).damage, 0);
        }
        "Antagonist Incorporator" => {
            fresh(&mut g);
            attack(&mut g, &[mine], B);
            choice(&mut g, true);
            pass(&mut g);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert_eq!(pt(&g, ts[0]), (1, 1));
            assert!(g.chars(ts[0]).types.has_subtype("Borg"));
        }
        "Lost in Thought" => {
            let j = put(&mut g, db, A, "Prodigal Sorcerer", Battlefield);
            next(&mut g);
            next(&mut g);
            add(&mut g, A, bear, Graveyard);
            cast(&mut g, src, vec![Object(j)]);
            assert!(!attacks208(&g, j) && g.cant_block(j) && actions(&g, j).is_empty());
            let id = find(&g, A, n);
            activate(&mut g, id, &[]);
            assert_eq!(g.player(A).exile.len(), 3);
            assert!(attacks208(&g, j) && !g.cant_block(j));
            activate(&mut g, j, &[Player(B)]);
            assert_eq!(g.player(B).life, 39);
            next(&mut g);
            next(&mut g);
            assert!(!attacks208(&g, j));
        }
        _ => unreachable!(),
    }
}
