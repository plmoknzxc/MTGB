const URZA: &str = "Urza, Academy Headmaster";
// Every official result runs through the original three activated abilities.
// Select the first reproducible RNG seed for each 1..=20 outcome.
fn urza_checks(db: &mut CardDb) {
    let def = db.get(URZA).unwrap();
    assert_eq!(def.activated.len(), 3);
    assert_eq!(def.tokens.len(), 10);
    for group in 0..3 {
        for index in 1..=20 {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                urza_check(db, group, index)
            }))
            .is_err()
            {
                panic!("Urza table {}, result {index}", ["+1", "-1", "-6"][group])
            }
        }
    }
}
fn urza_check(db: &mut CardDb, group: usize, index: usize) {
    let mut t = fixture(db, URZA, 83, true);
    for p in [A, B] {
        t.put(db, p, F, Battlefield);
    }
    t.put(db, A, DRAKE, Hand);
    t.cast(URZA, vec![]);
    let h = t.id(A, URZA);
    let a = t.id(A, BEAR);
    let b = t.id(B, BEAR);
    let br = t.id(B, ROCK);
    let land = t.id(A, F);
    let kind = mtg_engine::card::CounterKind::loyalty();
    if group == 2 {
        t.dev(DevOp::Counters {
            card: h,
            kind: kind.clone(),
            delta: 3,
        });
    }
    let key = (group, index);
    t.aim = match key {
        (0, 1) | (0, 2) => vec![O(a)],
        (0, 3) => vec![O(land)],
        (0, 13) => vec![O(land)],
        (1, 18) => vec![O(t.g.player(B).graveyard[0])],
        (1, 2) | (1, 4) | (1, 10) | (1, 17) | (2, 11) | (2, 12) | (2, 13) => vec![O(b), O(br)],
        _ => vec![P(B)],
    };
    if key == (0, 17) {
        t.put(db, A, ROCK, Library);
    }
    if key == (0, 12) {
        t.put(db, A, F, Library);
    }
    if key == (2, 1) {
        for _ in 0..6 {
            t.put(db, B, F, Hand);
            t.put(db, B, F, Battlefield);
        }
    }
    let hand = t.g.player(A).hand.len();
    let pool = t.g.player(A).pool.counts().iter().sum::<u32>();
    let mana = |t: &T| t.g.player(A).pool.counts().iter().sum::<u32>();
    let loyalty = |t: &T| {
        t.g.obj(h)
            .counters
            .get(&mtg_engine::card::CounterKind::loyalty())
            .copied()
            .unwrap_or(0)
    };
    let seed = (1..1000)
        .find(|&v| mtg_engine::rng::Rng::new(v).below(20) == index as u64 - 1)
        .unwrap();
    if matches!(key, (0, 12) | (2, 1) | (2, 6)) {
        let mut u = t.clone();
        if group == 0 {
            u.put(db, A, ROCK, Library);
        } else {
            u.put(db, B, URZA, Battlefield);
            u.aim = vec![O(u.id(B, URZA))];
        }
        u.g.rng = mtg_engine::rng::Rng::new(seed);
        u.play(Action::Activate {
            source: h,
            index: group,
            choices: Default::default(),
        });
        u.until(quiet);
        if group == 0 {
            assert_eq!(u.hand(ROCK), 1);
            assert_eq!(u.num(A, F), 1);
        } else {
            assert_eq!(u.g.player(B).life, 20);
            assert_eq!(u.num(B, URZA), 0);
            if index == 1 {
                assert!(u.g.player(B).hand.is_empty());
                assert_eq!(u.g.permanents_of(B).len(), 2);
            } else {
                assert_eq!(u.num(B, BEAR), 0);
                assert_eq!(u.num(A, BEAR), 1);
            }
        }
    }
    t.g.rng = mtg_engine::rng::Rng::new(seed);
    t.play(Action::Activate {
        source: h,
        index: group,
        choices: Default::default(),
    });
    assert_eq!(loyalty(&t), [5, 3, 1][group]);
    t.until(quiet);
    match key {
        (0, 1) => {
            t.pt(a, 3, 3);
            for k in [Keyword::FirstStrike, Keyword::Vigilance, Keyword::Lifelink] {
                assert!(t.has(a, k))
            }
        }
        (0, 2) => t.pt(a, 5, 5),
        (0, 3) => assert_eq!(t.num(A, F), 0),
        (0, 4) => {
            assert_eq!(t.num(A, "Elemental Token"), 2);
            assert!(t.has(t.id(A, "Elemental Token"), Keyword::Haste));
            t.phase(A, Step::End);
            assert_eq!(t.num(A, "Elemental Token"), 0);
        }
        (0, 5) => assert_eq!(t.num(A, "Soldier Token"), 3),
        (0, 6) => {
            let c = t.id(A, "Beast Token");
            t.pt(c, 3, 3);
            assert!(t.has(c, Keyword::Deathtouch))
        }
        (0, 7) => assert_eq!(t.g.player(A).hand.len(), hand + 3),
        (0, 8) => {
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { player: B, .. }));
            let mut v = t.g.clone();
            assert!(v
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            t.play(Action::DeclareAttackers {
                attackers: vec![(b, O(h)), (br, O(h))],
            });
        }
        (0, 9) => assert_eq!(loyalty(&t), 7),
        (0, 10) => {
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { player: B, .. }));
            t.play(Action::DeclareAttackers {
                attackers: vec![(b, P(A))],
            });
            t.until(quiet);
            t.pt(b, 1, 2);
        }
        (0, 11) => assert_eq!(t.zone_count(B, Exile, SHOCK), 1),
        (0, 12) => assert_eq!(t.num(A, F), 2),
        (0, 13) => {
            t.pt(land, 4, 4);
            assert!(t.has(land, Keyword::Trample));
            assert!(t.g.chars(land).types.has_subtype("Forest"))
        }
        (0, 14) => {
            assert_eq!(t.g.player(A).hand.len(), hand + 1);
            assert_eq!(mana(&t), pool + 1);
        }
        (0, 15) => {
            t.pt(h, 4, 4);
            assert!(t.g.chars(h).types.has_subtype("Dragon"));
            assert!(t.has(h, Keyword::Flying));
            assert!(!t
                .g
                .chars(h)
                .types
                .has(mtg_engine::card::CardType::Planeswalker));
        }
        (0, 16) => {
            t.pt(a, 3, 2);
            assert!(t.has(a, Keyword::Lifelink));
        }
        (0, 17) => assert_eq!(t.hand(ROCK), 1),
        (0, 18) => assert_eq!(t.g.player(B).life, 17),
        (0, 19) => {
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { player: B, .. }));
            t.play(Action::DeclareAttackers {
                attackers: vec![(b, O(h))],
            });
            t.phase(B, Step::Main2);
            assert_eq!(t.num(B, BEAR), 0);
        }
        (0, 20) => assert_eq!(mana(&t), pool + 2),
        (1, 1) => {
            for p in ALL {
                assert_eq!(t.num(p, BEAR), 0);
                assert_eq!(t.num(p, ROCK), 0);
            }
        }
        (1, 2) => assert_eq!(t.g.obj(b).controller, A),
        (1, 3) => {
            assert_eq!(t.g.player(B).life, 16);
            assert_eq!(t.g.player(A).life, 24);
        }
        (1, 4) => {
            assert_eq!(t.num(B, BEAR), 0);
            assert_eq!(t.g.player(A).life, 22);
        }
        (1, 5) => {
            t.pt(a, 3, 3);
            t.pt(b, 2, 2);
            t.kill(h);
            t.pt(a, 3, 3);
        }
        (1, 6) => assert_eq!(t.num(A, DRAKE), 1),
        (1, 7) => assert_eq!(t.g.player(A).hand.len(), hand + 2),
        (1, 8) => assert_eq!(t.g.player(B).library.len(), 10),
        (1, 9) => assert_eq!(t.g.player(A).hand.len(), hand + 2),
        (1, 10) => assert_eq!(t.zone_count(B, Exile, BEAR), 1),
        (1, 11) => {
            assert_eq!(t.g.player(A).hand.len(), hand + 4);
            assert_eq!(t.zone_count(A, Graveyard, SHOCK), 1);
        }
        (1, 12) => assert_eq!(t.g.player(A).hand.len(), hand + 1),
        (1, 13) => {
            assert_eq!(t.num(B, BEAR) + t.num(B, ROCK), 0);
            assert_eq!(t.num(A, BEAR), 1);
        }
        (1, 14) => {
            let d = t.id(A, "Demon Token");
            t.pt(d, 5, 5);
            assert!(t.has(d, Keyword::Flying));
            assert_eq!(t.g.player(A).life, 18);
        }
        (1, 15) => {
            let d = t.id(A, "Dragon Token");
            t.pt(d, 4, 4);
            assert!(t.has(d, Keyword::Flying));
            assert!(t.g.table_is_gold(d));
        }
        (1, 16) => assert_eq!(t.g.player(B).life, 10),
        (1, 17) => assert_eq!(t.num(B, BEAR), 0),
        (1, 18) => assert_eq!(t.num(A, DRAKE), 1),
        (1, 19) => assert_eq!(t.num(A, "Beast Token"), 2),
        (1, 20) => assert_eq!(t.g.player(A).hand.len(), hand + 2),
        (2, 1) => {
            assert_eq!(t.g.player(B).life, 13);
            assert!(t.g.player(B).hand.is_empty());
            assert_eq!(t.g.permanents_of(B).len(), 2);
        }
        (2, 2) => {
            t.cast(SHOCK, vec![P(A)]);
            assert_eq!(t.g.player(A).life, 19);
        }
        (2, 3) => {
            assert_eq!(t.num(B, F), 0);
            assert_eq!(t.num(A, F), 1);
        }
        (2, 4) => assert_eq!(t.num(A, "Cat Token"), 20),
        (2, 5) => assert_eq!(t.g.player(A).life, 120),
        (2, 6) => {
            assert_eq!(t.g.player(B).life, 10);
            assert_eq!(t.num(B, BEAR), 0);
            assert_eq!(t.num(A, BEAR), 1);
        }
        (2, 7) => {
            for k in [
                Keyword::DoubleStrike,
                Keyword::Trample,
                Keyword::Hexproof,
                Keyword::Haste,
            ] {
                assert!(t.has(a, k));
            }
        }
        (2, 8) => {
            assert!(t.has(a, Keyword::Indestructible));
            assert!(t.has(land, Keyword::Indestructible));
            assert!(!t.has(b, Keyword::Indestructible));
        }
        (2, 9) => {
            assert_eq!(t.num(A, "Wurm Token"), 1);
            t.pt(t.id(A, "Wurm Token"), 6, 6);
        }
        (2, 10) => {
            assert_eq!(t.g.player(A).hand.len(), 7);
            assert!(t.g.player(B).hand.is_empty());
            assert!(t.g.player(C).graveyard.is_empty());
        }
        (2, 11) => {
            assert_eq!(t.num(B, BEAR), 0);
            assert_eq!(t.num(A, BEAR), 2);
        }
        (2, 12) => {
            t.cast(SHOCK, vec![P(B)]);
            assert_eq!(t.zone_count(B, Exile, BEAR), 1);
        }
        (2, 13) => {
            assert_eq!(t.num(A, "Octopus Token"), 3);
            assert_eq!(t.num(B, BEAR), 0);
        }
        (2, 14) => {
            t.phase(B, Step::Main1);
            assert!(t.g.controls_player(A, B));
        }
        (2, 15) => {
            assert_eq!(t.g.player(B).library.len(), 1);
            assert_eq!(t.g.player(B).exile.len(), 20);
            assert!(t.g.player(B).hand.is_empty());
        }
        (2, 16) => {
            assert_eq!(t.num(A, "Assassin Token"), 3);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.atk(t.id(A, "Assassin Token"));
            t.phase(A, Step::Main2);
            assert!(t.g.player(B).lost);
        }
        (2, 17) => assert_eq!(t.num(A, DRAKE), 4),
        (2, 18) => {
            assert_eq!(t.g.player(A).life, 21);
            assert_eq!(t.g.player(A).hand.len(), hand + 1);
        }
        (2, 19) => {
            let mut rng = mtg_engine::rng::Rng::new(seed);
            rng.below(20);
            let count = (0..5).filter(|_| rng.below(2) == 0).count();
            assert!(count > 0);
            t.phase(B, Step::Main1);
            assert_eq!(t.g.turn, 9 + count as u32);
        }
        (2, 20) => {
            assert_eq!(t.g.player(A).life, 27);
            assert_eq!(t.g.player(A).library.len(), 13);
            assert!(t.num(A, DRAKE) > 0);
        }
        _ => unreachable!(),
    }
}
