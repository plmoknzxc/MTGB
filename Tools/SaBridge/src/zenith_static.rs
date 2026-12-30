include!("aurora_spell_common.rs");
include!("static208.rs");
include!("static209.rs");
include!("static210.rs");

fn life(g: &mut Game, p: PlayerId, life: i32) {
    g.dev(DevOp::Life { player: p, life }).unwrap();
    g.refresh();
}

fn growth(g: &Game, id: ObjectId, base: (i32, i32), x: i32, y: i32) {
    assert_eq!(pt(g, id), (base.0 + x, base.1 + y));
}

fn aura(g: &Game, db: &mut mtg_engine::CardDb, host: &str, x: i32, y: i32, kws: &[Keyword]) {
    let mut t = g.clone();
    let obj = put(&mut t, db, A, host, Battlefield);
    let orig = pt(&t, obj);
    let spell = t.player(A).hand[0];
    cast(&mut t, spell, vec![Object(obj)]);
    let enchant = find(&t, A, &t.obj(spell).card.name);
    assert_eq!(t.obj(enchant).attached_to, Some(obj));
    growth(&t, obj, orig, x, y);
    for k in kws {
        assert!(kw(&t, obj, k.clone()), "{host} lacks {k:?}");
    }
}

pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    if r["name"] == "Phyrexian Marauder" {
        return super::active::marauder211(db, "Phyrexian Marauder");
    }
    if r["name"] == "Haldan, Avid Arcanist" {
        return super::active::haldan211(db, "Haldan, Avid Arcanist");
    }
    if matches!(r["seq"].as_u64(), Some(20745..=24011)) {
        if handles_210(r["name"].as_str().unwrap()) {
            return check_210(g, r, db);
        }
        if handles_209(r["name"].as_str().unwrap()) {
            return check_209(g, r, db);
        }
        return check_208(g, r, db);
    }
    use Keyword::*;
    let n = r["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    let bear = find(&g, A, "Runeclaw Bear");
    let foe = find(&g, B, "Rumbling Baloth");
    let mine = find(&g, A, "Memnite");
    let land = find(&g, A, "Forest");
    mana(&mut g, db, A);
    let green = "Rumbling Baloth";
    let black = "Walking Corpse";
    let white = "Savannah Lions";
    let red = "Goblin Piker";
    let blue = "Fugitive Wizard";
    let test = |db: &mut mtg_engine::CardDb, h, x, y, k: &[Keyword]| aura(&g, db, h, x, y, k);
    match n {
        "Shield of the Oversoul" => {
            test(db, green, 1, 1, &[Indestructible]);
            test(db, white, 1, 1, &[Flying]);
            return;
        }
        "Favor of the Overbeing" => {
            test(db, green, 1, 1, &[Vigilance]);
            test(db, blue, 1, 1, &[Flying]);
            return;
        }
        "Clout of the Dominus" => {
            test(db, blue, 1, 1, &[Shroud]);
            test(db, red, 1, 1, &[Haste]);
            return;
        }
        "Fists of the Demigod" => {
            test(db, black, 1, 1, &[Wither]);
            test(db, red, 1, 1, &[FirstStrike]);
            return;
        }
        "Runes of the Deus" => {
            test(db, red, 1, 1, &[DoubleStrike]);
            test(db, green, 1, 1, &[Trample]);
            return;
        }
        "Edge of the Divinity" => {
            test(db, white, 1, 2, &[]);
            test(db, black, 2, 1, &[]);
            test(db, green, 0, 0, &[]);
            return;
        }
        "Serra's Boon" => {
            test(db, white, 1, 2, &[]);
            test(db, green, -2, -1, &[]);
            return;
        }
        "Phyrexian Boon" => {
            test(db, black, 2, 1, &[]);
            test(db, green, -1, -2, &[]);
            return;
        }
        "Clutch of Undeath" => {
            test(db, black, 3, 3, &[]);
            test(db, green, -3, -3, &[]);
            return;
        }
        "Gift of Fangs" => {
            test(db, "Vampire Nighthawk", 2, 2, &[]);
            test(db, green, -2, -2, &[]);
            return;
        }
        "Favorable Destiny" => {
            test(db, white, 1, 2, &[Shroud]);
            test(db, green, 0, 0, &[Shroud]);
            return;
        }
        "Nyx Infusion" => {
            test(db, "Nyxborn Courser", 2, 2, &[]);
            test(db, green, -2, -2, &[]);
            return;
        }
        "Sea Legs" => {
            test(db, "Siren Stormtamer", 0, 2, &[]);
            test(db, green, -2, 0, &[]);
            return;
        }
        "Master Biomancer" | "Deanna Troi, Psychic Counsel" | "Solemnity" => {
            cast(&mut g, src, vec![]);
            let id = find(&g, A, n);
            assert_eq!(plus(&g, bear), 0);
            if n == "Solemnity" {
                let k = put(&mut g, db, A, "Common Bond", Hand);
                cast(&mut g, k, vec![Object(bear), Object(foe)]);
                assert_eq!(plus(&g, bear) + plus(&g, foe), 0);
                moved(&g, k, Graveyard);
            } else {
                let k = add(&mut g, A, bear, Hand);
                cast(&mut g, k, vec![]);
                let j = *g
                    .battlefield
                    .iter()
                    .find(|&&x| x != bear && g.obj(x).card.name == "Runeclaw Bear")
                    .unwrap();
                let x = if n == "Master Biomancer" {
                    pt(&g, id).0
                } else {
                    1
                };
                assert!(x > 0);
                assert_eq!(plus(&g, j), x);
                assert_eq!(pt(&g, j), (2 + x, 2 + x));
            }
            return;
        }
        "Imprisoned in the Moon" | "Swift Reconfiguration" | "Minimus Containment" => {
            cast(&mut g, src, vec![Object(foe)]);
            let id = find(&g, A, n);
            assert_eq!(g.obj(id).attached_to, Some(foe));
            let c = g.chars(foe);
            assert!(!g.is_creature(foe));
            assert_eq!(
                c.is(mtg_engine::card::CardType::Land),
                n == "Imprisoned in the Moon"
            );
            assert_eq!(
                c.is(mtg_engine::card::CardType::Artifact),
                n != "Imprisoned in the Moon"
            );
            return;
        }
        "Arcane Teachings" | "Presence of Gond" | "Quicksilver Dagger" | "Hard Cover"
        | "Burning Anger" | "Prophetic Ravings" | "Ephara's Radiance" | "Squirrel Nest"
        | "Epiphany Storm" | "Tin Street Market" => {
            let target = if matches!(n, "Squirrel Nest" | "Tin Street Market") {
                land
            } else {
                bear
            };
            cast(&mut g, src, vec![Object(target)]);
            assert_eq!(g.obj(find(&g, A, n)).attached_to, Some(target));
            if n == "Arcane Teachings" {
                assert_eq!(pt(&g, bear), (4, 4));
            }
            if n == "Prophetic Ravings" {
                assert!(kw(&g, bear, Haste));
            }
            if n == "Hard Cover" {
                assert_eq!(pt(&g, bear), (2, 4));
            }
            let draw = g.player(A).library.len();
            let old = g.player(A).life;
            add(&mut g, A, land, Hand);
            let aim = match n {
                "Arcane Teachings" | "Quicksilver Dagger" | "Burning Anger" => vec![Player(B)],
                _ => vec![],
            };
            activate(&mut g, target, &aim);
            assert!(g.obj(target).tapped);
            match n {
                "Presence of Gond" | "Squirrel Nest" => {
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 1);
                    assert_eq!(pt(&g, ts[0]), (1, 1));
                }
                "Ephara's Radiance" => assert_eq!(g.player(A).life, old + 3),
                "Burning Anger" => assert_eq!(g.player(B).life, 38),
                "Arcane Teachings" => assert_eq!(g.player(B).life, 39),
                _ => {
                    if n == "Quicksilver Dagger" {
                        assert_eq!(g.player(B).life, 39);
                    }
                    assert_eq!(g.player(A).library.len() + 1, draw);
                }
            }
            return;
        }
        "Commander's Authority"
        | "Cathar's Call"
        | "Staggering Insight"
        | "Commanding Presence"
        | "Tahngarth's Rage" => {
            cast(&mut g, src, vec![Object(bear)]);
            let old = g.player(A).library.len();
            if n == "Commander's Authority" || n == "Cathar's Call" {
                if n == "Cathar's Call" {
                    assert!(kw(&g, bear, Vigilance));
                }
                next(&mut g);
                assert_eq!(tokens(&g, A).len(), usize::from(n == "Cathar's Call"));
                next(&mut g);
            } else {
                match n {
                    "Tahngarth's Rage" => assert_eq!(pt(&g, bear), (0, 1)),
                    "Commanding Presence" => {
                        assert_eq!(pt(&g, bear), (4, 4));
                        assert!(kw(&g, bear, FirstStrike));
                    }
                    _ => {
                        assert_eq!(pt(&g, bear), (3, 3));
                        assert!(kw(&g, bear, Lifelink));
                    }
                }
                attack(&mut g, &[bear], B);
                if n == "Tahngarth's Rage" {
                    assert_eq!(pt(&g, bear), (5, 2));
                    return;
                }
                next(&mut g);
                if n == "Staggering Insight" {
                    assert_eq!(g.player(A).library.len() + 1, old);
                    assert_eq!(g.player(A).life, 43);
                    return;
                }
            }
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert_eq!(pt(&g, ts[0]), (1, 1));
            return;
        }
        "Yavimaya Kavu" => {
            put(&mut g, db, A, red, Battlefield);
        }
        "Skyshroud War Beast" => {
            put(&mut g, db, B, "Command Tower", Battlefield);
        }
        "Hamlet Vanguard" => setup(&mut g, db, blue, A, 2),
        "Inferno Project" | "Embodiment of Agonies" => {
            put(&mut g, db, A, "Divination", Graveyard);
            put(&mut g, db, A, "Shock", Graveyard);
        }
        "Rusted Relic" => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&i| g.obj(i).controller == A
                    && g.chars(i).is(mtg_engine::card::CardType::Artifact))
                .count(),
            1
        ),
        _ => {}
    }
    cast(&mut g, src, vec![]);
    let id = find(&g, A, n);
    let stats = |g: &Game| pt(g, id);
    let base = || match n {
        "Krosan Beast" => (1, 1),
        "Swimmer in Nightmares" => (1, 4),
        _ => (3, 3),
    };
    match n {
        "Archetype of Aggression"
        | "Archetype of Courage"
        | "Archetype of Endurance"
        | "Archetype of Finality" => {
            let (k, host) = match n {
                "Archetype of Aggression" => (Trample, "Colossal Dreadmaw"),
                "Archetype of Courage" => (FirstStrike, "Youthful Knight"),
                "Archetype of Endurance" => (Hexproof, "Gladecover Scout"),
                _ => (Deathtouch, "Typhoid Rats"),
            };
            let j = put(&mut g, db, B, host, Battlefield);
            assert!(kw(&g, bear, k.clone()) && kw(&g, mine, k.clone()));
            assert!(!kw(&g, j, k.clone()) && !kw(&g, foe, k.clone()));
            let removal = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, removal, vec![Object(id)]);
            assert!(kw(&g, j, k.clone()) && !kw(&g, bear, k));
        }
        "Akawalli, the Seething Tower" | "Krosan Beast" | "Swimmer in Nightmares" => {
            let b = base();
            for i in 1..=10 {
                let x = match n {
                    "Krosan Beast" => {
                        if i + 1 >= 7 {
                            (7, 7)
                        } else {
                            (0, 0)
                        }
                    }
                    "Swimmer in Nightmares" => {
                        if i + 1 >= 10 {
                            (3, 0)
                        } else {
                            (0, 0)
                        }
                    }
                    _ => {
                        if i >= 8 {
                            (4, 4)
                        } else if i >= 4 {
                            (2, 2)
                        } else {
                            (0, 0)
                        }
                    }
                };
                growth(&g, id, b, x.0, x.1);
                if n.starts_with("Akawalli") {
                    assert_eq!(kw(&g, id, Trample), i >= 4);
                }
                add(&mut g, A, land, Graveyard);
            }
        }
        "Warden of the Beyond" => {
            let b = stats(&g);
            add(&mut g, A, bear, Exile);
            assert_eq!(stats(&g), b);
            add(&mut g, B, foe, Exile);
            growth(&g, id, b, 2, 2);
        }
        "Ruthless Cullblade" | "Guul Draz Vampire" => {
            let b = stats(&g);
            for l in [11, 10, 12] {
                life(&mut g, B, l);
                if l <= 10 {
                    growth(&g, id, b, 2, 1)
                } else {
                    assert_eq!(stats(&g), b)
                }
                if n == "Guul Draz Vampire" {
                    assert_eq!(kw(&g, id, Intimidate), l <= 10);
                }
            }
        }
        "Secretkeeper" => {
            let b = stats(&g);
            for i in 1..=3 {
                add(&mut g, A, bear, Hand);
                if i == 3 {
                    growth(&g, id, b, 2, 2);
                } else {
                    assert_eq!(stats(&g), b);
                }
                assert_eq!(kw(&g, id, Flying), i == 3);
            }
        }
        "Gathan Raiders" => {
            let b = base();
            growth(&g, id, b, 2, 2);
            add(&mut g, A, bear, Hand);
            assert_eq!(stats(&g), b);
        }
        "Seven Dwarves" => {
            assert_eq!(stats(&g), (2, 2));
            add(&mut g, B, id, Battlefield);
            assert_eq!(stats(&g), (2, 2));
            for i in 3..6 {
                let j = add(&mut g, A, id, Battlefield);
                assert_eq!(stats(&g), (i, i));
                assert_eq!(pt(&g, j), (i, i));
            }
        }
        "Rusted Relic" => {
            assert!(!g.is_creature(id));
            add(&mut g, A, mine, Battlefield);
            assert!(g.is_creature(id));
            assert_eq!(stats(&g), (5, 5));
        }
        "Boneyard Mycodrax" => {
            assert_eq!(stats(&g), (1, 1));
            add(&mut g, A, land, Graveyard);
            assert_eq!(stats(&g), (1, 1));
            add(&mut g, A, bear, Graveyard);
            assert_eq!(stats(&g), (2, 2));
        }
        "Ramunap Hydra" => {
            let b = stats(&g);
            put(&mut g, db, A, "Desert", Battlefield);
            growth(&g, id, b, 1, 1);
            put(&mut g, db, A, "Desert", Graveyard);
            growth(&g, id, b, 2, 2);
        }
        "Knight of Grace" | "Knight of Malice" => {
            let b = stats(&g);
            put(
                &mut g,
                db,
                B,
                if n == "Knight of Grace" { black } else { white },
                Battlefield,
            );
            growth(&g, id, b, 1, 0);
        }
        "Yavimaya Kavu" => {
            assert_eq!(stats(&g), (1, 2));
            put(&mut g, db, B, red, Battlefield);
            assert_eq!(stats(&g), (2, 2));
        }
        "Skyshroud War Beast" => {
            assert_eq!(stats(&g), (1, 1));
            put(&mut g, db, B, "Command Tower", Battlefield);
            assert_eq!(stats(&g), (2, 2));
        }
        "Blazethorn Scarecrow" | "Thornwatch Scarecrow" => {
            let k = if n == "Blazethorn Scarecrow" {
                Haste
            } else {
                Vigilance
            };
            assert!(kw(&g, id, Wither));
            assert!(!kw(&g, id, k.clone()));
            put(
                &mut g,
                db,
                A,
                if k == Haste { red } else { white },
                Battlefield,
            );
            assert!(kw(&g, id, k));
        }
        "Jetmir, Nexus of Revels" => {
            for i in 3..=9 {
                assert_eq!(pt(&g, bear), (2 + i / 3, 2));
                assert!(kw(&g, bear, Vigilance));
                assert_eq!(kw(&g, bear, Trample), i >= 6);
                assert_eq!(kw(&g, bear, DoubleStrike), i >= 9);
                add(&mut g, A, mine, Battlefield);
            }
        }
        "Inferno Project" => {
            assert_eq!(plus(&g, id), 5);
            assert_eq!(stats(&g), (5, 5));
        }
        "Embodiment of Agonies" => assert_eq!(plus(&g, id), 3),
        "Hamlet Vanguard" => assert_eq!(plus(&g, id), 4),
        "Grimdancer" => assert_eq!(
            [Lifelink, Deathtouch, Menace]
                .into_iter()
                .filter(|k| kw(&g, id, k.clone()))
                .count(),
            2
        ),
        "Platinum Emperion"
        | "Crumbling Sanctuary"
        | "Angel of Suffering"
        | "Spirit of Resistance" => {
            let both = n == "Crumbling Sanctuary";
            let lib = g.player(A).library.len();
            if n == "Spirit of Resistance" {
                for h in [red, blue, white, black] {
                    put(&mut g, db, A, h, Battlefield);
                }
            }
            for p in [A, B] {
                let k = put(&mut g, db, A, "Shock", Hand);
                cast(&mut g, k, vec![Player(p)]);
                assert_eq!(g.player(p).life, if p == A || both { 40 } else { 38 });
            }
            match n {
                "Crumbling Sanctuary" => {
                    for p in [A, B] {
                        assert_eq!(g.player(p).library.len(), lib - 2);
                        assert_eq!(g.player(p).exile.len(), 2);
                    }
                }
                "Angel of Suffering" => assert_eq!(g.player(A).library.len(), lib - 4),
                _ => assert_eq!(g.player(A).library.len(), lib),
            }
        }
        "Phytohydra" | "Phantom Nomad" | "Phantom Tiger" | "Bronze Horse" | "Soul-Scar Mage" => {
            let o = if n == "Soul-Scar Mage" { foe } else { id };
            let before = pt(&g, o);
            let x = match n {
                "Phytohydra" => 2,
                "Bronze Horse" => 0,
                "Soul-Scar Mage" => -2,
                _ => -1,
            };
            shock(&mut g, db, o);
            growth(&g, o, before, x, x);
            assert_eq!(g.obj(o).damage, 0);
        }
        "Perennial Behemoth" | "Return the Past" => {
            let k = if n == "Return the Past" {
                g.player(A).graveyard[1]
            } else {
                add(&mut g, A, land, Graveyard)
            };
            assert!(casting(&g, A, k));
            play(&mut g, k);
            if n == "Return the Past" {
                assert!(!g.player(A).graveyard.contains(&k));
                assert!(!g.player(A).exile.is_empty());
            } else {
                moved(&g, k, Battlefield);
            }
        }
        "Blackblade Reforged"
        | "Caduceus, Staff of Hermes"
        | "Spider-Suit"
        | "Viridian Longbow" => {
            activate(&mut g, id, &[Object(bear)]);
            assert_eq!(g.obj(id).attached_to, Some(bear));
            match n {
                "Blackblade Reforged" => {
                    let count = g
                        .battlefield
                        .iter()
                        .filter(|&&i| {
                            g.obj(i).controller == A
                                && g.chars(i).is(mtg_engine::card::CardType::Land)
                        })
                        .count() as i32;
                    assert_eq!(pt(&g, bear), (2 + count, 2 + count));
                    add(&mut g, A, land, Battlefield);
                    assert_eq!(pt(&g, bear), (3 + count, 3 + count));
                }
                "Caduceus, Staff of Hermes" => {
                    assert!(kw(&g, bear, Lifelink) && kw(&g, bear, Indestructible));
                    assert_eq!(pt(&g, bear), (7, 7));
                    life(&mut g, A, 29);
                    assert!(!kw(&g, bear, Indestructible));
                    assert_eq!(pt(&g, bear), (2, 2));
                }
                "Viridian Longbow" => {
                    activate(&mut g, bear, &[Player(B)]);
                    assert_eq!(g.player(B).life, 39);
                }
                _ => assert_eq!(pt(&g, bear), (4, 4)),
            }
        }
        _ => panic!("uncovered {n}"),
    }
}
