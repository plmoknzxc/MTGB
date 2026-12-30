//! Cases with additional activation costs, draft notes and mana menus.
use super::*;

pub(crate) fn supplement(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Deep Dish Pizza" => pizza(db, n),
        "Proft, Sinister Mastermind" => threshold(db, n),
        _ => {}
    }
}

fn threshold(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "hand", |f| {
        f["players"][0]["graveyard"].as_array_mut().unwrap().pop();
    });
    assert_eq!(g.player(A).graveyard.len(), 6);
    assert!(!castable(&g, id));
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    assert_eq!(g.player(A).graveyard.len(), 7);
    assert!(castable(&g, id));
    let permanent = cast(&mut g, id, vec![]);
    assert!(has(&g, permanent, Menace));
}

fn pizza(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    assert!(!castable(&g, id));
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{source,..}if *source==id))
        .unwrap();
    go(&mut g, a);
    let e = moved(&g, id, Exile);
    assert_eq!(count(&g, e, "TIME"), 2);
    assert_eq!(
        g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count(),
        2
    );
    assert!(g.stack.is_empty());
    g = turn(&turn(&g));
    assert_eq!(count(&g, e, "TIME"), 1);
    until(&mut g, |h| h.cast_window().is_some());
    assert_eq!(count(&g, e, "TIME"), 0);
    assert_eq!(g.cast_window().unwrap().card, e);
    let act = g
        .legal_actions_of_card(A, e)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{card,..}if *card==e))
        .unwrap();
    go(&mut g, act);
    settle(&mut g);
    let stack = g.obj(e).moved_to.unwrap();
    let food = moved(&g, stack, Battlefield);
    assert_eq!(g.obj(food).card.name, n);
    assert_eq!(
        g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count(),
        0
    );
    let z = activate(&g, food, 0, None, 0);
    moved(&z.paid, food, Graveyard);
    z.life(A, 3);
    z.draw(A, 3);
    z.life(B, -3);
}

pub(super) fn check(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Apocalypse Chime" => chime(db, n),
        "Custodi Peacekeeper" => peacekeeper(db, n),
        "Glasses of Urza" => glasses(db, n),
        "Baaallerina"
        | "Proficient Pyrodancer"
        | "Sword-Swallowing Seraph"
        | "_____ _____ _____ Trespasser" => sticker(db, n),
        "Crackleburr" => crackleburr(db, n),
        "Jace's Archivist" => archivist(db, n),
        "Soldevi Sentry" => sentry(db, n),
        "Soovril, Patient Antiquarian" => soovril(db, n),
        "Stiltzkin, Moogle Merchant" => merchant(db, n),
        "Thran Tome" => tome(db, n),
        "Wings of Hubris" => hubris(db, n),
        _ => panic!("unverified {n}"),
    }
}
fn chime(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Baron Sengir");
        plus(f, 1, "battlefield", "Sengir Autocrat");
    });
    let ours = field(&g, A, "Baron Sengir");
    let theirs = field(&g, B, "Sengir Autocrat");
    let copy = g.create_card(A, db.get("Sengir Autocrat").unwrap(), Battlefield);
    std::sync::Arc::make_mut(&mut g.objects[copy.0 as usize]).token = true;
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Graveyard);
    for c in [ours, theirs] {
        moved(&z.after, c, Graveyard);
    }
    assert!(z.after.battlefield.contains(&copy));
    for &c in &g.battlefield {
        if ![ours, theirs, id].contains(&c) {
            assert!(z.after.battlefield.contains(&c));
        }
    }
}
fn peacekeeper(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let small = field(&g, B, "Wind Drake");
    let large = field(&g, B, "Rumbling Baloth");
    let valid = |g: &Game, c: ObjectId| {
        g.legal_actions_of_card(A,id).iter().any(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&v|v==O(c))))
    };
    assert!(!valid(&g, small));
    g.set_deck_note(
        A,
        n,
        mtg_engine::deck_notes::DeckNote {
            numbers: vec![1, 2, 1],
            ..Default::default()
        },
    );
    g.refresh();
    assert!(valid(&g, small) && !valid(&g, large));
    let z = activate(&g, id, 0, Some(O(small)), 0);
    assert!(z.paid.obj(id).tapped && !z.paid.obj(small).tapped);
    assert!(z.after.obj(small).tapped && !z.after.obj(large).tapped);
}
fn glasses(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    assert!(z.paid.obj(id).tapped);
    let mut h = z.paid;
    let mut looked = vec![];
    for _ in 0..8 {
        if quiet(&h) {
            break;
        }
        let who = h.pending().player().unwrap();
        for ev in h.submit(who, Action::Pass).unwrap() {
            match ev {
                mtg_engine::Event::LookedAtHand {
                    viewer,
                    player,
                    cards,
                } => looked.push((viewer, player, cards)),
                mtg_engine::Event::Revealed { .. } => {
                    panic!("private hand revealed to all players")
                }
                _ => {}
            }
        }
    }
    assert!(quiet(&h));
    assert_eq!(looked, vec![(A, B, g.player(B).hand.clone())]);
    assert_eq!(h.player(B).hand, g.player(B).hand);
}

// The scenario builder contains no draft sticker sheets. Supply one sheet
// through the engine's setup API and choose a sticker through both menus.
fn sticker(db: &mut mtg_engine::CardDb, n: &str) {
    use mtg_engine::card::seat::{StickerKind, StickerSpec};
    let (mut g, c) = fixture(db, n, "hand", |_| {});
    let mut sheet = db.get("Memnite").unwrap();
    let entries = &mut std::sync::Arc::make_mut(&mut sheet).seat.sticker_sheet;
    for k in [StickerKind::Name, StickerKind::Art] {
        entries.push(StickerSpec {
            kind: k,
            word: (k == StickerKind::Name).then(|| "Bright".into()),
            tickets: 0,
            text: String::new(),
            pt: None,
            keywords: vec![],
            activated: vec![],
            mana_abilities: vec![],
            triggers: vec![],
            statics: vec![],
        });
    }
    g.set_sticker_sheets(A, vec![sheet]);
    let bear = field(&g, A, "Runeclaw Bear");
    go(&mut g, Action::cast(c, vec![]));
    let spell = g.stack.last().unwrap().source;
    until(&mut g, |h| {
        matches!(
            h.pending(),
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            }
        )
    });
    let mut decline = g.clone();
    go(&mut decline, Action::yes(false));
    settle(&mut decline);
    let unmarked = moved(&decline, spell, Battlefield);
    assert!(decline.stickers_on(unmarked).is_empty() && decline.stickers_on(bear).is_empty());
    go(&mut g, Action::yes(true));
    let itself = n.ends_with("Trespasser");
    if !itself {
        until(&mut g, |h| {
            matches!(
                h.pending(),
                Decision::PickCards {
                    purpose: Purpose::ChooseStickerTarget,
                    ..
                }
            )
        });
        go(&mut g, Action::PickCards { cards: vec![bear] });
    }
    until(&mut g, |h| {
        matches!(
            h.pending(),
            Decision::PickOptions {
                purpose: Purpose::ChooseSticker,
                ..
            }
        )
    });
    let Decision::PickOptions {
        options, min, max, ..
    } = g.pending()
    else {
        unreachable!()
    };
    assert_eq!((options.len(), min, max), (1, 1, 1));
    go(&mut g, Action::PickOptions { picks: vec![0] });
    settle(&mut g);
    let id = moved(&g, spell, Battlefield);
    let t = if itself { id } else { bear };
    let applied = g.stickers_on(t);
    assert_eq!(applied.len(), 1);
    assert_eq!(
        applied[0].spec.kind,
        if n == "Proficient Pyrodancer" {
            StickerKind::Art
        } else {
            StickerKind::Name
        }
    );
    if n == "Sword-Swallowing Seraph" {
        g = turn(&turn(&g));
    }
    let z = activate(&g, id, 0, (!itself).then_some(O(t)), 0);
    match n {
        "Baaallerina" => z.gain(t, Flying),
        "Proficient Pyrodancer" => {
            z.body(t, 2, 0);
            z.gain(t, Menace);
        }
        "Sword-Swallowing Seraph" => {
            assert!(z.paid.obj(id).tapped);
            z.counters(t, "P1P1", 1);
        }
        _ => {
            z.body(id, 1, 0);
            let b = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(b, id) && !z.after.can_block(b, id));
        }
    }
}
pub(super) fn mana(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Haruspex" => haruspex(db, n),
        "Interdimensional Web Watch" | "Interplanar Beacon" => combination(db, n),
        _ => panic!("unverified {n}"),
    }
}
fn haruspex(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    for (p, expected) in [(B, 1), (A, 2)] {
        let other = field(&g, p, "Memnite");
        g.create_card(A, db.get("Shock").unwrap(), Hand);
        g.refresh();
        hurt(&mut g, O(other));
        moved(&g, other, Graveyard);
        assert_eq!(count(&g, id, "P1P1"), expected);
    }
    let actions = g.legal_mana_actions(A, &|s| s == id);
    assert_eq!(actions.len(), 5);
    for x in 1..=2 {
        let mut produced = vec![];
        for a in &actions {
            let mut h = g.clone();
            go(&mut h, a.clone());
            assert!(matches!(
                h.pending(),
                Decision::PickNumber {
                    purpose: Purpose::PayCost,
                    min: 0,
                    max: 2,
                    ..
                }
            ));
            go(&mut h, Action::PickNumber { n: x });
            assert!(quiet(&h) && h.obj(id).tapped);
            assert_eq!(count(&h, id, "P1P1"), 2 - x);
            assert!(h.legal_mana_actions(A, &|s| s == id).is_empty());
            assert!(h
                .player(A)
                .pool
                .units()
                .iter()
                .all(|u| u.is_free() && u.source == Some(id)));
            produced.push(h.player(A).pool.counts());
            if h.submit(A, a.clone()).is_ok() {
                assert!(matches!(
                    h.pending(),
                    Decision::PickNumber {
                        purpose: Purpose::PayCost,
                        ..
                    }
                ));
                assert!(
                    h.submit(A, Action::PickNumber { n: 2 - x }).is_err(),
                    "repeat activation paid while tapped"
                );
            }
        }
        let mut expected: Vec<[u32; 6]> = (0..5)
            .map(|i| {
                let mut row = [0; 6];
                row[i] = x as u32;
                row
            })
            .collect();
        expected.sort();
        produced.sort();
        assert_eq!(produced, expected);
    }
}
fn combination(db: &mut mtg_engine::CardDb, n: &str) {
    let beacon = n == "Interplanar Beacon";
    let (mut g, mut id) = fixture(db, n, if beacon { "battlefield" } else { "hand" }, |_| {});
    if !beacon {
        let lib = g.player(A).library.clone();
        id = cast(&mut g, id, vec![]);
        let forest = moved(&g, lib[lib.len() - 1], Exile);
        let drake = moved(&g, lib[lib.len() - 2], Exile);
        assert!(g
            .legal_actions_of_card(A, forest)
            .iter()
            .any(|a| matches!(a, Action::PlayLand { .. })));
        assert!(castable(&g, drake));
    }
    let acts = g.legal_mana_actions(A, &|s| s == id);
    if beacon {
        let single = acts
            .iter()
            .find(|a| matches!(a, Action::ActivateMana { index: 0, .. }))
            .unwrap();
        let mut h = g.clone();
        go(&mut h, single.clone());
        assert_eq!(h.player(A).pool.free_counts(), [0, 0, 0, 0, 0, 1]);
        assert!(h.obj(id).tapped);
    }
    let combo=acts.into_iter().find(|a|matches!(a,Action::ActivateMana{index,color:None,..} if *index==usize::from(beacon))).unwrap();
    go(&mut g, combo);
    for i in 0..5 {
        for j in i..5 {
            let mut h = g.clone();
            let mut expected = [0; 6];
            expected[i] += 1;
            expected[j] += 1;
            if beacon {
                assert!(matches!(
                    h.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::ManaColor,
                        min: 2,
                        max: 2,
                        ..
                    }
                ));
                let a = Action::PickOptions { picks: vec![i, j] };
                if i == j {
                    assert!(h.submit(A, a).is_err());
                    continue;
                }
                go(&mut h, a);
            } else {
                assert!(matches!(
                    h.pending(),
                    Decision::Allocate {
                        purpose: Purpose::ManaCombination,
                        ..
                    }
                ));
                go(
                    &mut h,
                    Action::Allocate {
                        amounts: expected[..5].iter().map(|&x| x as i32).collect(),
                    },
                );
            }
            assert!(h.obj(id).tapped && quiet(&h));
            let pool = &h.player(A).pool;
            assert_eq!(pool.counts(), expected);
            assert_eq!(pool.free_counts(), [0; 6]);
            assert!(pool.units().iter().all(|u| u.source == Some(id)));
            assert!(h.legal_mana_actions(A, &|s| s == id).is_empty());
        }
    }
}

// Regressions for costs and selectors that involve more than one role.
fn crackleburr(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..2 {
            plus(f, 0, "battlefield", "Hill Giant");
            plus(f, 0, "battlefield", "Wind Drake");
        }
    });
    let collect = |s: &str| {
        g.battlefield
            .iter()
            .copied()
            .filter(|&c| g.obj(c).controller == A && g.obj(c).card.name == s)
            .collect::<Vec<_>>()
    };
    let reds = collect("Hill Giant");
    let blues = collect("Wind Drake");
    assert_eq!(reds.len(), 2);
    assert_eq!(blues.len(), 2);
    for &i in &blues {
        tapped(&mut g, i);
    }
    let target = field(&g, B, "Rumbling Baloth");
    for (index, chosen, t) in [(0, &reds, P(B)), (1, &blues, O(target))] {
        let action=g.legal_actions_of_card(A,id).into_iter().find(|v|matches!(v,Action::Activate{index:i,choices,..}if *i==index&&choices.targets.iter().flatten().any(|&p|p==t))).unwrap();
        let (opts, num) = g.cost_pick_pool(A, &action, 0).unwrap();
        assert_eq!(num, 2);
        assert!(!opts.contains(&id));
        assert!(chosen.iter().all(|i| opts.contains(i)));
        let mut bad = action.clone();
        if let Action::Activate { choices, .. } = &mut bad {
            choices.cost_picks[0][0] = id;
        }
        assert!(g.clone().submit(A, bad).is_err());
        let z = submit_activation(&g, id, index, action);
        for &i in chosen.iter().chain([&id]) {
            assert_eq!(z.paid.obj(i).tapped, index == 0);
        }
        if index == 0 {
            z.life(B, -3);
        } else {
            moved(&z.after, target, Hand);
        }
        g = z.after;
    }
}
fn archivist(db: &mut mtg_engine::CardDb, n: &str) {
    for p in [A, B] {
        let (g, id) = fixture(db, n, "battlefield", |f| {
            plus(f, p.0 as usize, "hand", "Memnite")
        });
        let z = activate(&g, id, 0, None, 0);
        for who in [A, B] {
            for &card in &g.player(who).hand {
                moved(&z.after, card, Graveyard);
            }
            assert_eq!(z.after.player(who).hand.len(), 5);
            z.draw(who, 5);
        }
    }
}
fn sentry(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    assert_eq!(z.after.player(B).hand, g.player(B).hand);
    let mut h = z.after.clone();
    let removal = h.create_card(A, db.get("Murder").unwrap(), Hand);
    h.refresh();
    go(&mut h, Action::cast(removal, vec![O(id)]));
    until(&mut h, |v| {
        matches!(
            v.pending(),
            Decision::PickOptions {
                purpose: Purpose::Optional,
                player: B,
                ..
            }
        )
    });
    assert!(h.battlefield.contains(&id) && h.obj(id).tapped);
    for yes in [false, true] {
        let mut after = h.clone();
        go(&mut after, Action::yes(yes));
        settle(&mut after);
        ResultState {
            paid: z.after.clone(),
            after,
        }
        .draw(B, usize::from(yes));
    }
}
fn soovril(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Tormod's Crypt")
    });
    let c = field(&g, A, "Tormod's Crypt");
    let t = g.player(A).graveyard[0];
    let g = activate(&g, c, 0, Some(P(A)), 0).after;
    let e = moved(&g, t, Exile);
    assert!(!g.obj(e).ext.suspended);
    let z = activate(&g, id, 0, Some(O(e)), 0);
    z.counters(e, "TIME", 2);
    assert!(z.after.obj(e).ext.suspended);
    let mut h = turn(&turn(&z.after));
    assert_eq!(count(&h, e, "TIME"), 1);
    until(&mut h, |k| k.cast_window().is_some());
    assert_eq!(h.cast_window().unwrap().card, e);
    let a = h
        .legal_actions_of_card(A, e)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{card,..}if *card==e))
        .unwrap();
    go(&mut h, a);
    settle(&mut h);
    let p = moved(&h, h.obj(e).moved_to.unwrap(), Battlefield);
    assert_eq!(h.obj(p).card.name, "Walking Corpse");
    assert!(has(&h, p, Haste));
}
fn merchant(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let z = activate(&g, id, 0, Some(O(b)), 0);
    assert_eq!(z.paid.obj(b).controller, A);
    assert_eq!(z.after.obj(b).controller, B);
    assert_eq!(z.after.obj(b).owner, A);
    z.draw(A, 1);
    let mut fizzled = z.paid;
    let kill = fizzled.player(A).hand[3];
    go(&mut fizzled, Action::cast(kill, vec![O(b)]));
    settle(&mut fizzled);
    moved(&fizzled, b, Graveyard);
    assert_eq!(g.player(A).library, fizzled.player(A).library);
}
fn tome(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    let mut h = z.paid;
    until(&mut h, |x| {
        matches!(
            x.pending(),
            Decision::PickCards {
                player: B,
                purpose: Purpose::Dig,
                ..
            }
        )
    });
    let Decision::PickCards {
        options, min, max, ..
    } = h.pending()
    else {
        unreachable!()
    };
    assert_eq!((min, max), (1, 1));
    assert_eq!(
        options,
        g.player(A)
            .library
            .iter()
            .rev()
            .take(3)
            .copied()
            .collect::<Vec<_>>()
    );
    for &chosen in &options {
        let mut after = h.clone();
        go(
            &mut after,
            Action::PickCards {
                cards: vec![chosen],
            },
        );
        settle(&mut after);
        for &c in &options {
            moved(&after, c, if c == chosen { Graveyard } else { Hand });
        }
        assert_eq!(after.player(B).library, g.player(B).library);
        assert_eq!(after.player(A).library.len() + 3, g.player(A).library.len());
    }
}
fn hubris(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let g = activate(&g, id, 1, Some(O(b)), 0).after;
    assert!(has(&g, b, Flying));
    let blocker = field(&g, B, "Wind Drake");
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Graveyard);
    assert!(g.can_block(blocker, b) && !z.after.can_block(blocker, b));
    let mut h = z.after;
    until(&mut h, |x| x.step == Step::End && quiet(x));
    moved(&h, b, Graveyard);
}
