include!("brook_permanent.rs");

const ROCK: &str = "Memnite";
const CROW: &str = "Storm Crow";
fn kill(g: &mut Game, id: ObjectId) {
    advance(g, |s| quiet(s) && s.pending().player() == Some(B));
    let m = g.player(B).hand[0];
    submit(g, Action::cast(m, vec![Target::Object(id)]));
    advance(g, quiet);
    assert!(!g.battlefield.contains(&id));
}

pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let n = name(r);
    let i = idx(r);
    let a = g.player(A);
    let b = g.player(B);
    let id = || find(g, n);
    let bear = || find(g, BEAR);
    let elf = "Llanowar Elves";
    let mut h = g.clone();
    let hand = |n| count(g, &a.hand, n);
    let grave = |n| count(g, &b.graveyard, n);
    let plus = |x| {
        g.obj(x)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let pump = |x: i32| assert_eq!(stats(g, bear()), (2 + x, 2 + x));
    let foe = "Rumbling Baloth";
    let mt = || find(g, foe);
    let spell = |h: &mut Game, name: &str| {
        let c = *h
            .player(A)
            .hand
            .iter()
            .find(|&&o| h.obj(o).card.name == name)
            .unwrap();
        submit(h, Action::cast(c, vec![]));
        advance(h, quiet);
    };
    let tokens = |h: &Game, t: &str| {
        h.battlefield
            .iter()
            .filter(|&&c| h.obj(c).token && h.characteristics(c).types.has_subtype(t))
            .count()
    };
    let other = |h: &mut Game| advance(h, |s| s.active == B && s.step == Step::Main1 && quiet(s));
    let energy = || {
        assert_eq!(
            a.counters.get(&CounterKind::Named("ENERGY".into())),
            Some(&2)
        )
    };
    if matches!(i, 6645 | 6655 | 6681) {
        let action = h
            .legal_actions_of_card(A, id())
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .expect("crew");
        submit(&mut h, action);
        advance(&mut h, quiet);
        assert!(h.obj(mt()).tapped);
        assert!(h.characteristics(id()).types.has_subtype("Vehicle"));
        assert!(h.card_view(id()).power.is_some());
    }
    match i {
        6620 => {
            assert_eq!(tokens(g, "Ally"), 1);
            attack(&mut h, id());
            assert_eq!(tokens(&h, "Ally"), 2)
        }
        6621 => {
            assert_eq!(stats(g, id()), (1, 1));
            let e = find(g, elf);
            assert!(g.obj(e).tapped && kw(g, e, SkipNextUntap));
            other(&mut h);
            assert!(h.obj(e).tapped)
        }
        6622 => {
            assert_eq!(count(g, &a.exile, "Gigantosaurus"), 1);
            assert_eq!(count(g, &b.exile, "Colossal Dreadmaw"), 1);
            bear();
        }
        6623 => {
            assert_eq!((hand("Plains"), count(g, &a.graveyard, foe)), (2, 2))
        }
        6624 => {
            assert_eq!(stats(g, id()), (4, 4));
            other(&mut h);
            assert_eq!(stats(&h, id()), (2, 2))
        }
        6625 => {
            assert_eq!(a.exile.len(), 1);
            assert_eq!(a.library.len(), 19)
        }
        6626 => {
            assert_eq!(a.library.len(), 22);
            assert_eq!(
                a.library
                    .iter()
                    .filter(|&&o| g.obj(o).card.name == "Island")
                    .count(),
                1
            )
        }
        6627 => {
            assert_eq!(plus(id()), 3);
            spell(&mut h, ROCK);
            assert_eq!(count(&h, &h.player(B).graveyard, elf), 1)
        }
        6628 => {
            assert_eq!(hand("Ashiok, Sculptor of Fears"), 0);
            ashiok()
        }
        6629 => {
            assert_eq!(stats(g, bear()), (3, 4));
            assert!(kw(g, bear(), Wither));
            other(&mut h);
            assert!(!kw(&h, bear(), Wither));
        }
        6630 => {
            assert!(kw(g, bear(), Flying));
            attack(&mut h, id());
            assert!(kw(&h, bear(), Flying));
            assert_eq!(h.obj(id()).counters.get(&CounterKind::P1P1), Some(&1))
        }
        6631 => {
            assert_eq!(hand("Plains"), 1);
            let o = find(g, "Ghost Quarter");
            assert!(!g
                .legal_actions_of_card(B, o)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
        }
        6632 | 6640 | 6654 | 6660 => assert_eq!((hand("Plains"), a.library.len()), (1, 19)),
        6633 => assert_eq!((count(g, &a.graveyard, BEAR), a.life), (1, 38)),
        6634 | 6666 | 6684 => assert_eq!(plus(id()), 1),
        6635 => {
            assert_eq!(a.hand.len(), 1);
            let s = g.obj(a.hand[0]).card.name.as_str();
            // Spellbook entries are comma-separated. An embedded comma in
            // a name (Boseiju, Who Endures) is escaped as a semicolon.
            let book = practice::printing(n).script.split_once("Spellbook$ ").unwrap().1;
            let names: Vec<_> = book.lines().next().unwrap().split('|').next().unwrap()
                .split(',').map(|entry| entry.trim().replace(';', ",")).collect();
            assert_eq!(names.len(), 15);
            assert!(names.iter().any(|name| name == "Boseiju, Who Endures"));
            assert!(names.iter().any(|name| name == s), "{s}");
            for name in names {
                assert_eq!(g.outside_card_def(id(), &name).expect(&name).name, name);
            }
        }
        6636 => assert!(kw(g, find(g, "Changeling Outcast"), Indestructible)),
        6637 => {
            assert!(kw(g, bear(), FirstStrike));
            assert_eq!(stats(g, bear()), (4, 2));
            other(&mut h);
            assert!(!kw(&h, bear(), FirstStrike))
        }
        6638 => {
            assert_eq!(grave(elf), 1);
            assert_eq!(g.obj(mt()).damage, 3);
            assert_eq!(g.obj(id()).damage, 0)
        }
        6639 | 6673 | 6680 => assert_eq!(count(g, &b.exile, elf), 1),
        6641 | 6683 => assert_eq!(
            g.obj(*a.library.last().unwrap()).card.name,
            if i == 6641 { "Island" } else { "Forest" }
        ),
        6642 => {
            energy();
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
                    && s.attack_candidates().contains(&id())
            });
            submit(
                &mut h,
                Action::DeclareAttackers {
                    attackers: vec![(id(), Target::Player(B)), (bear(), Target::Player(B))],
                },
            );
            advance(&mut h, quiet);
            assert!(kw(&h, bear(), Indestructible));
            assert!(
                h.player(A)
                    .counters
                    .get(&CounterKind::Named("ENERGY".into()))
                    .copied()
                    .unwrap_or(0)
                    < 2
            );
        }
        6643 => {
            assert_eq!(b.exile.len(), 2);
            assert_eq!(count(g, &b.exile, ROCK), 1);
            bear();
        }
        6644 => {
            spell(&mut h, ROCK);
            assert_eq!(h.player(A).library.len(), 19);
            spell(&mut h, "Ornithopter");
            assert_eq!(h.player(A).library.len(), 19)
        }
        6645 => assert_eq!(count(g, &a.exile, BEAR), 1),
        6646 => {
            assert_eq!(grave(elf), 1);
            end_step(n, true)
        }
        6647 => {
            assert!(kw(g, bear(), Trample));
            other(&mut h);
            assert!(!kw(&h, bear(), Trample))
        }
        6648 => assert_eq!(count(g, &a.graveyard, "Forest"), 1),
        6649 => {
            assert!(a.graveyard.is_empty());
            assert_eq!(count(g, &g.battlefield, "Forest"), 6)
        }
        6650 => assert_eq!(hand(ROCK), 1),
        6651 => {
            pump(2);
            other(&mut h);
            assert_eq!(stats(&h, bear()), (2, 2))
        }
        6652 => {
            let land = a.hand[0];
            submit(
                &mut h,
                Action::PlayLand {
                    card: land,
                    back: false,
                },
            );
            advance(&mut h, quiet);
            assert_eq!((h.player(A).life, h.player(B).life), (41, 39))
        }
        6653 => assert_eq!(hand("Shock"), 1),
        6655 | 6664 => {
            let c = if i == 6655 { BEAR } else { ROCK };
            assert_eq!(count(g, &a.exile, c), 1);
            other(&mut h);
            find(&h, c);
        }
        6656 => assert_eq!((count(g, &a.graveyard, "Plains"), a.library.len()), (1, 19)),
        6657 => {
            assert_eq!(hand("Plains"), 1);
            attack(&mut h, id());
            assert_eq!(h.obj(bear()).counters.get(&CounterKind::P1P1), Some(&2))
        }
        6658 => {
            assert_eq!(grave(elf), 1);
            assert_eq!(g.obj(id()).damage, 1)
        }
        6659 => {
            assert_eq!(g.obj(id()).attached_to, Some(bear()));
            assert_eq!(stats(g, bear()), (4, 2))
        }
        6661 => {
            energy();
            attack(&mut h, id());
            assert_eq!(h.obj(id()).counters.get(&CounterKind::P1P1), Some(&1));
        }
        6662 => assert_eq!((hand("Plains"), count(g, &a.graveyard, foe)), (1, 1)),
        6663 => assert_eq!((hand("Plains"), a.life), (1, 39)),
        6665 => {
            assert_eq!(plus(bear()), 1);
            kill(&mut h, id());
            assert_eq!(stats(&h, bear()), (4, 4))
        }
        6667 => {
            assert_eq!(g.seat_markers(A).ring_bearer, Some(bear()));
            end_step(n, false)
        }
        6668 => {
            spell(&mut h, ROCK);
            assert_eq!(h.player(B).life, 38);
            attack(&mut h, id());
            assert_eq!(tokens(&h, "Mutant"), 1);
            assert_eq!(h.player(B).life, 36)
        }
        6669 | 6686 => {
            assert!(g.obj(bear()).tapped);
            assert_eq!(g.obj(id()).attached_to, Some(bear()));
            other(&mut h);
            assert!(h.obj(bear()).tapped)
        }
        6670 => assert_eq!(b.life, 40 - count(g, &g.battlefield, "Swamp") as i32 + 2),
        6671 => {
            let c = find(g, "Changeling Outcast");
            assert_eq!(stats(g, c), (1, 4));
            other(&mut h);
            assert_eq!(stats(&h, c), (1, 1))
        }
        6672 => {
            assert_eq!(stats(g, mt()), (3, 3));
            attack(&mut h, id());
            assert_eq!(stats(&h, mt()), (2, 2))
        }
        6674 => assert_eq!(a.life, 42),
        6675 => assert_eq!(hand("Bonesplitter"), 1),
        6676 => {
            spell(&mut h, ROCK);
            assert_eq!(stats(&h, bear()), (4, 4))
        }
        6677 => assert_eq!(g.obj(find(g, CROW)).damage, 1),
        6678 => assert!(g.obj(find(g, elf)).tapped),
        6679 => {
            assert_eq!(plus(bear()), 1);
            attack(&mut h, bear());
            assert_eq!((h.player(A).life, h.player(B).life), (41, 39))
        }
        6681 => assert_eq!(grave(elf), 1),
        6682 => {
            assert_eq!(hand("Plains"), 1);
            kill(&mut h, id());
            assert_eq!(tokens(&h, "Soldier"), 7)
        }
        6685 => {
            assert_eq!(hand("Plains"), 1);
            advance(&mut h, |s| s.active == B && quiet(s));
            advance(&mut h, |s| s.active == A && quiet(s));
            assert!(h.obj(find(g, "Ghost Quarter")).tapped)
        }
        6687 | 6688 => {
            assert_eq!(g.stickers_on(id()).len(), 1);
            if i == 6687 {
                assert_eq!(hand("Plains"), 1)
            } else {
                assert_eq!(a.pool.counts(), [0, 0, 0, 2, 0, 0])
            }
        }
        _ => panic!("{n}"),
    }
}
fn ashiok() {
    let mut db = practice::catalog_db(&[]);
    // Search needs the named card as a library witness, not a playable printing.
    if db.script_text("Ashiok, Sculptor of Fears").is_none() {
        db.add_custom_card("Name:Ashiok, Sculptor of Fears\nManaCost:4 U B\nTypes:Legendary Planeswalker Ashiok\nLoyalty:4");
    }
    let spec=serde_json::from_value(serde_json::json!({"name":"Ashiok search","players":[
        {"hand":["Ashiok's Forerunner"],"battlefield":["Swamp","Swamp","Swamp","Swamp","Swamp","Swamp","Island"],"library":["Ashiok, Sculptor of Fears","Swamp"]},{"library":["Forest"]}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let card = g.player(A).hand[0];
    submit(&mut g, Action::cast(card, vec![]));
    advance(&mut g, quiet);
    assert_eq!(count(&g, &g.player(A).hand, "Ashiok, Sculptor of Fears"), 1);
}
fn end_step(n: &str, walker: bool) {
    let mut db = practice::catalog_db(&[]);
    let follow = if walker {
        "Jace, Memory Adept"
    } else {
        "Unsummon"
    };
    let spec=serde_json::from_value(serde_json::json!({"name":n,"players":[
 {"hand":[follow],"battlefield":[n,BEAR,ROCK,"Island","Island","Island","Island","Island"],"library":["Forest","Island"]},{"library":["Swamp"]}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let mut control = g.clone();
    let card = g.player(A).hand[0];
    let target = if walker {
        vec![]
    } else {
        vec![Target::Object(find(&g, ROCK))]
    };
    submit(&mut g, Action::cast(card, target));
    for (s, hit) in [(&mut control, false), (&mut g, true)] {
        advance(s, |x| x.active == B && quiet(x));
        if walker {
            assert_eq!(
                s.battlefield
                    .iter()
                    .filter(|&&c| s.obj(c).token
                        && s.characteristics(c).types.has_subtype("Zombie")
                        && stats(s, c) == (2, 2))
                    .count(),
                usize::from(hit)
            );
        } else {
            assert_eq!(stats(s, find(s, BEAR)), if hit { (3, 3) } else { (2, 2) });
        }
    }
}
