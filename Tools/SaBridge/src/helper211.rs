// Wave 211 companion fixtures use the named cards from the card database.
fn fixture211(
    db: &mut mtg_engine::CardDb,
    n: &str,
    zone: &str,
    seats: usize,
    ed: impl FnOnce(&mut Value),
) -> (Game, ObjectId) {
    fixture(db, n, zone, |f| {
        for _ in 2..seats {
            let other = f["players"][1].clone();
            f["players"].as_array_mut().unwrap().push(other);
        }
        ed(f);
    })
}

fn herald211(db: &mut mtg_engine::CardDb, n: &str, goal: &str, allies: [&str; 2]) {
    for seats in [2, 4] {
        let (g, id) = fixture211(db, n, "battlefield", seats, |f| {
            for body in allies {
                plus(f, 0, "battlefield", body);
            }
            plus(f, 0, "library", goal);
        });
        assert!(
            g.legal_actions_of_card(A, id).is_empty(),
            "missing blue sacrifice"
        );
        let mut g = g;
        let blue = g.create_card(A, db.get("Wind Drake").unwrap(), Battlefield);
        g.refresh();
        let sought = *g
            .player(A)
            .library
            .iter()
            .find(|&&i| g.obj(i).card.name == goal)
            .unwrap();
        let action = g
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| {
                matches!(a, Action::Activate { choices, .. }
                if !choices.sacrifice.contains(&id)
                && !choices.cost_picks.iter().flatten().any(|i| *i == id))
            })
            .expect("sacrifice three other creatures");
        let z = submit_activation(&g, id, 0, action);
        assert!(z.paid.obj(id).tapped);
        moved(&z.paid, blue, Graveyard);
        assert_eq!(
            z.paid.player(A).graveyard.len(),
            g.player(A).graveyard.len() + 3
        );
        assert_eq!(
            moved(&z.after, sought, Battlefield),
            field(&z.after, A, goal)
        );
    }
}

fn company211(db: &mut mtg_engine::CardDb, n: &str) {
    for seats in [2, 4] {
        let (mut g, id) = fixture211(db, n, "battlefield", seats, |f| {
            plus(f, 0, "battlefield", "Plains")
        });
        assert!(g.legal_actions_of_card(A, id).is_empty());
        let life = g.create_card(A, db.get("Revitalize").unwrap(), Hand);
        let walker = g.create_card(A, db.get("Gideon Jura").unwrap(), Hand);
        g.refresh();
        go(&mut g, Action::cast(life, vec![]));
        settle(&mut g);
        assert_eq!(g.player(A).life, 43);
        assert_eq!(count(&g, id, "P1P1"), 2);
        go(&mut g, Action::cast(walker, vec![]));
        settle(&mut g);
        let target = field(&g, A, "Gideon Jura");
        assert_eq!(count(&g, target, "LOYALTY"), 6);
        let z = activate(&g, id, 0, Some(O(target)), 0);
        z.counters(target, "LOYALTY", 1);
    }
}

fn rydia211(db: &mut mtg_engine::CardDb, n: &str) {
    for seats in [2, 4] {
        let (mut g, id) = fixture211(db, n, "battlefield", seats, |f| {
            plus(f, 0, "graveyard", "Year of Hell")
        });
        let land = g.player(A).hand[1];
        let top = *g.player(A).library.last().unwrap();
        let grave = g.player(A).graveyard.len();
        go(
            &mut g,
            Action::PlayLand {
                card: land,
                back: false,
            },
        );
        settle(&mut g);
        assert_eq!(g.player(A).graveyard.len(), grave + 1);
        moved(&g, top, Hand);
        let saga = *g
            .player(A)
            .graveyard
            .iter()
            .find(|&&i| g.obj(i).card.name == "Year of Hell")
            .unwrap();
        assert!(!g.legal_actions_of_card(A, id).iter().any(|a| {
            matches!(a, Action::Activate { choices, .. }
                if choices.x != 3 && choices.targets.iter().flatten().any(|&t| t == O(saga)))
        }));
        let z = activate(&g, id, 0, Some(O(saga)), 3);
        assert!(z.paid.obj(id).tapped);
        let returned = moved(&z.after, saga, Battlefield);
        assert!(has(&z.after, returned, Haste));
        assert_eq!(count(&z.after, returned, "FINALITY"), 1);
        for p in (0..seats).map(|i| PlayerId(i as _)) {
            z.draw(p, 1);
            z.life(p, -2);
        }
    }
}

fn waypoint211(db: &mut mtg_engine::CardDb, n: &str) {
    for seats in [2, 4] {
        let (g, id) = fixture211(db, n, "battlefield", seats, |f| {
            plus(f, 0, "battlefield", "Blazing Firesinger")
        });
        let mut mana = g.clone();
        let tap = mana
            .legal_mana_actions(A, &|s| s == id)
            .into_iter()
            .next()
            .unwrap();
        go(&mut mana, tap);
        assert!(mana.obj(id).tapped);
        assert_eq!(mana.player(A).pool.free_counts(), [0, 0, 0, 0, 0, 1]);
        let bear = field(&g, A, "Runeclaw Bear");
        assert!(activate(&g, id, 0, Some(O(bear)), 0)
            .after
            .prepared_copy_of(bear)
            .is_none());
        let bard = field(&g, A, "Blazing Firesinger");
        assert!(g.prepared_copy_of(bard).is_none());
        let z = activate(&g, id, 0, Some(O(bard)), 0);
        assert!(z.paid.obj(id).tapped);
        let mut h = z.after;
        let copy = h.prepared_copy_of(bard).unwrap();
        assert_eq!(h.prepared_caster(copy), Some(A));
        assert_eq!(h.obj(copy).card.name, "Seething Song");
        go(&mut h, Action::cast(copy, vec![]));
        settle(&mut h);
        assert!(h.prepared_copy_of(bard).is_none());
        assert_eq!(h.player(A).pool.free_counts(), [0, 0, 0, 5, 0, 0]);
    }
}

pub(super) fn haldan211(db: &mut mtg_engine::CardDb, n: &str) {
    for seats in [2, 4] {
        fetch211(db, n, seats);
    }
}

fn fetch211(db: &mut mtg_engine::CardDb, n: &str, seats: usize) {
    let pako = "Pako, Arcane Retriever";
    let (mut g, id) = fixture211(db, n, "hand", seats, |f| plus(f, 0, "library", pako));
    go(&mut g, Action::cast(id, vec![]));
    settle(&mut g);
    let dog = *g
        .player(A)
        .hand
        .iter()
        .find(|&&i| g.obj(i).card.name == pako)
        .expect("partner search");
    go(&mut g, Action::cast(dog, vec![]));
    settle(&mut g);
    let dog = field(&g, A, pako);
    let own = g.create_card(A, db.get("Forest").unwrap(), Library);
    let opp = g.create_card(B, db.get("Shock").unwrap(), Library);
    let extra = (seats == 4).then(|| {
        (
            g.create_card(PlayerId(2), db.get("Memnite").unwrap(), Library),
            g.create_card(PlayerId(3), db.get("Island").unwrap(), Library),
        )
    });
    g.refresh();
    until(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        &mut g,
        Action::DeclareAttackers {
            attackers: vec![(dog, P(B))],
        },
    );
    settle(&mut g);
    let land = moved(&g, own, Exile);
    let spell = moved(&g, opp, Exile);
    for i in [land, spell] {
        assert_eq!(count(&g, i, "FETCH"), 1);
    }
    assert_eq!(count(&g, dog, "P1P1"), if seats == 4 { 3 } else { 2 });
    // Remove all red sources before paying for Shock.
    for i in g.battlefield.clone() {
        if g.obj(i).controller == A && g.obj(i).card.name == "Mountain" {
            tapped(&mut g, i);
        }
    }
    let mut forbidden = g.clone();
    seed(&mut forbidden, spell, "FETCH", -1);
    assert!(forbidden.legal_actions_of_card(A, spell).is_empty());
    let unrelated = g.create_card(A, db.get("Shock").unwrap(), Exile);
    seed(&mut g, unrelated, "FETCH", 1);
    assert!(g.legal_actions_of_card(A, unrelated).is_empty());
    assert!(g.legal_actions_of_card(A, land).is_empty());
    let before = g.player(B).life;
    let shock = g
        .legal_actions_of_card(A, spell)
        .into_iter()
        .find(|a| {
            matches!(a, Action::Cast { choices, .. }
            if choices.targets.iter().flatten().any(|&t| t == P(B)))
        })
        .expect("cast fetched opposing spell");
    go(&mut g, shock);
    settle(&mut g);
    assert_eq!(g.player(B).life, before - 2);
    until(&mut g, |s| s.step == Step::Main2 && quiet(s));
    if let Some((third, fourth)) = extra {
        let creature = moved(&g, third, Exile);
        let island = moved(&g, fourth, Exile);
        for i in [creature, island] {
            assert_eq!(count(&g, i, "FETCH"), 1);
        }
        assert!(g.legal_actions_of_card(A, creature).is_empty());
        let mut branch = g.clone();
        go(
            &mut branch,
            Action::PlayLand {
                card: island,
                back: false,
            },
        );
        settle(&mut branch);
        assert_eq!(
            branch.obj(moved(&branch, island, Battlefield)).controller,
            A
        );
        assert!(branch.legal_actions_of_card(A, land).is_empty());
    }
    go(
        &mut g,
        Action::PlayLand {
            card: land,
            back: false,
        },
    );
    settle(&mut g);
    moved(&g, land, Battlefield);
}

pub(super) fn marauder211(db: &mut mtg_engine::CardDb, n: &str) {
    for seats in [2, 4] {
        let (mut g, src) = fixture211(db, n, "hand", seats, |_| {});
        go(
            &mut g,
            Action::Cast {
                card: src,
                choices: mtg_engine::Choices {
                    x: 3,
                    ..Default::default()
                },
            },
        );
        settle(&mut g);
        let body = field(&g, A, n);
        assert_eq!(pt(&g, body), (3, 3));
        assert_eq!(count(&g, body, "P1P1"), 3);
        assert!(g.cant_block(body));
        let defender = PlayerId((seats - 1) as _);

        assert_eq!(g.attack_tax(body, P(defender)).mana_value(), 3);
        for _ in 0..seats {
            let turn = g.turn;
            until(&mut g, |s| {
                s.turn > turn && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            if g.active == B {
                let mut combat = g.clone();
                let enemy = field(&combat, B, "Rumbling Baloth");
                go(
                    &mut combat,
                    Action::DeclareAttackers {
                        attackers: vec![(enemy, P(A))],
                    },
                );
                until(&mut combat, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                let Decision::DeclareBlockers { candidates, .. } = combat.pending() else {
                    unreachable!()
                };
                assert!(candidates.contains(&field(&combat, A, "Runeclaw Bear")));
                assert!(!candidates.contains(&body));
                assert!(combat
                    .submit(
                        A,
                        Action::DeclareBlockers {
                            blocks: vec![(body, enemy)]
                        }
                    )
                    .is_err());
            }
        }
        assert_eq!(g.active, A);
        let attack = Action::DeclareAttackers {
            attackers: vec![(body, P(defender))],
        };
        let sources: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&i| {
                g.obj(i).controller == A
                    && g.characteristics(i)
                        .types
                        .has(mtg_engine::card::CardType::Land)
            })
            .collect();
        let mut under = g.clone();
        for &i in sources.iter().skip(2) {
            tapped(&mut under, i);
        }
        assert!(under.submit(A, attack.clone()).is_err());
        // The tax follows the current counters, not the X originally paid.
        seed(&mut under, body, "P1P1", -1);
        assert_eq!(under.attack_tax(body, P(defender)).mana_value(), 2);
        go(&mut under, attack.clone());
        go(&mut g, attack);
        assert_eq!(sources.iter().filter(|&&i| g.obj(i).tapped).count(), 3);
        until(&mut g, |s| s.step == Step::Main2 && quiet(s));
        assert_eq!(g.player(defender).life, 37);
    }
}

pub(super) fn spoils211(db: &mut mtg_engine::CardDb, n: &str) {
    for seats in [2, 4] {
        let (g, src) = fixture211(db, n, "hand", seats, |f| {
            plus(f, 1, "graveyard", "Bone Saw");
            if seats == 4 {
                f["players"][2]["graveyard"] = json!(["Forest", "Shock"]);
                f["players"][3]["graveyard"] = json!(["Memnite", "Forest", "Shock"]);
            }
        });
        let mut own = g.clone();
        assert!(own.submit(A, Action::cast(src, vec![P(A)])).is_err());
        for (seat, expected) in [(1, 2), (2, 0), (3, 1)].into_iter().take(seats - 1) {
            let mut branch = g.clone();
            let target = PlayerId(seat);
            let original = g.player(target).graveyard.clone();
            go(&mut branch, Action::cast(src, vec![P(target)]));
            settle(&mut branch);
            assert_eq!(branch.player(A).pool.counts(), [0, 0, 0, 0, 0, expected]);
            assert_eq!(branch.player(A).life, 40 + expected as i32);
            assert_eq!(branch.player(target).graveyard, original);
            assert_eq!(branch.player(target).life, 40);
            assert_eq!(branch.player(target).pool.total(), 0);
        }
    }
}
