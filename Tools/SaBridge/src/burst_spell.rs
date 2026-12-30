//! Cast each spell from its printed identity with real mana and targets.
//! Check the resulting zones, continuous effects and follow-up choices.
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
const B: PlayerId = PlayerId(1);
const BEAR: &str = "Runeclaw Bear";
const BIG: &str = "Rumbling Baloth";
const CROW: &str = "Storm Crow";
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn advance(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..80 {
        if stop(g) {
            return;
        }
        let (p, a) = mtg_engine::scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("turn stalled")
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    let s = row["seq"].as_u64().unwrap();
    match row["setup"].as_str().unwrap() {
        "land" => {
            g.submit(
                A,
                Action::PlayLand {
                    card: g.player(A).hand[2],
                    back: false,
                },
            )
            .unwrap();
        }
        "defend" => {
            advance(g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            let attackers = g
                .attack_candidates()
                .into_iter()
                .map(|id| (id, Target::Player(A)))
                .collect::<Vec<_>>();
            assert_eq!(attackers.len(), 2);
            g.submit(B, Action::DeclareAttackers { attackers }).unwrap();
            g.submit(B, Action::Pass).unwrap();
        }
        "death" => {
            let id = find(g, "Fugitive Wizard");
            g.submit(
                A,
                Action::cast(g.player(A).hand[1], vec![Target::Object(id)]),
            )
            .unwrap();
            advance(g, |g| g.stack.is_empty());
            assert!(!g.battlefield.contains(&id));
        }
        _ => super::movement::prepare(g, row),
    }
    if matches!(s, 2140 | 2341 | 2382 | 2400 | 2417 | 2432 | 2463 | 2494) {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    let mut sim = g.clone();
    let ai = practice::bot(&sim, A);
    let cast = matches!(ai,Action::Cast{card,..} if card==sim.player(A).hand[0]);
    assert!(cast, "AI {s} {ai:?}");
    sim.submit(A, ai).unwrap();
    for _ in 0..64 {
        let p = sim.pending().player().unwrap();
        if matches!(sim.pending(), Decision::Priority { .. }) {
            if sim.stack.is_empty() {
                return;
            }
            sim.submit(p, Action::Pass).unwrap();
        } else {
            sim.submit(p, practice::bot(&sim, p)).unwrap();
        }
    }
    panic!("AI resolution stalled");
}
pub(crate) fn resolved(g: &Game, row: &Value) {
    let s = row["seq"].as_u64().unwrap();
    let a = g.player(A);
    let b = g.player(B);
    let count = |v: &[ObjectId], n: &str| v.iter().filter(|&&id| g.obj(id).card.name == n).count();
    let name = row["name"].as_str().unwrap();
    let shuffled = matches!(s, 2281 | 2324 | 2370 | 2381 | 2479);
    assert_eq!(
        count(if shuffled { &a.library } else { &a.graveyard }, name),
        1
    );
    let pt = |n: &str, p: i32, t: i32| {
        let v = g.card_view(find(g, n));
        assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{n}");
    };
    let kw = |n: &str, k: Keyword| {
        assert!(
            g.card_view(find(g, n)).keywords.contains(&k),
            "{n} missing {k:?}"
        )
    };
    let obj = |n: &str| g.obj(find(g, n));
    let token = |n: &str, num: usize| {
        let ids: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&i| g.obj(i).token && g.obj(i).controller == A && g.obj(i).card.name == n)
            .collect();
        assert_eq!(ids.len(), num, "{n}");
    };
    let counter = |n: &str, k: &str, num: i32| {
        assert_eq!(
            obj(n).counters.get(&CounterKind::Named(k.to_owned())),
            Some(&num)
        )
    };
    let drawn = || assert_eq!(a.hand.len(), 1);
    let life = |ours, theirs| assert_eq!((a.life, b.life), (ours, theirs));
    let gone = || assert_eq!(b.graveyard.len(), 1);
    let land = |amount: usize| {
        assert_eq!(a.library.len(), 14 - amount);
        assert!(
            g.battlefield
                .iter()
                .filter(|&&i| g.obj(i).controller == A
                    && g.obj(i).card.name == "Forest"
                    && g.obj(i).tapped)
                .count()
                >= amount
        )
    };
    if matches!(
        s,
        2317 | 2390 | 2393 | 2396 | 2404 | 2410 | 2416 | 2426 | 2427 | 2439 | 2486 | 2493
    ) {
        token("Clue Token", 1)
    }
    match s {
        2007 => {
            pt(BEAR, 6, 6);
            pt(BIG, 8, 8);
            kw(BEAR, Keyword::Trample);
            pt(CROW, 1, 2)
        }
        2011 | 2301 => {
            pt(BIG, 2, 2);
            assert_eq!(count(&a.graveyard, CROW), 1);
            if s == 2301 {
                life(32, 30)
            }
        }
        2032 | 2055 => {
            let d = if s == 2032 { 1 } else { 2 };
            pt(BEAR, 2 + d, 2);
            pt(BIG, 4 + d, 4);
            kw(BEAR, Keyword::Trample)
        }
        2048 => {
            kw(CROW, Keyword::CantBlock);
            kw(BIG, Keyword::CantBlock)
        }
        2071 => {
            pt(BEAR, 5, 5);
            pt(BIG, 7, 7)
        }
        2090 | 2091 => {
            let d = if s == 2090 { 2 } else { 1 };
            assert_eq!((a.graveyard.len(), b.graveyard.len()), (d + 1, d))
        }
        2116 | 2156 => {
            pt(BEAR, 4, 4);
            kw(BEAR, Keyword::Trample)
        }
        2121 | 2131 => pt(BEAR, 5, 5),
        2122 | 2135 | 2479 => life(30, 28),
        2123 | 2170 | 2407 => {
            assert_eq!(count(&b.exile, BEAR), 1);
            if s == 2407 {
                life(30, 28)
            }
        }
        2132 => pt(BEAR, 1, 1),
        2133 | 2136 => {
            pt(CROW, 0, 1);
            assert!(!g
                .card_view(find(g, CROW))
                .keywords
                .contains(&Keyword::Flying))
        }
        2134 => {
            token(BEAR, 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).token && g.card_view(id).keywords.contains(&Keyword::Flying)))
        }
        2140 | 2382 | 2400 | 2417 | 2494 => {
            assert_eq!(obj(BEAR).controller, A);
            assert!(!obj(BEAR).tapped);
            kw(BEAR, Keyword::Haste);
            match s {
                2382 => token("Blood Token", 1),
                2400 => pt(BEAR, 4, 2),
                2417 => token("Treasure Token", 1),
                2494 => assert_eq!(a.pool.units().len(), 2),
                _ => (),
            }
            let mut end = g.clone();
            advance(&mut end, |t| t.active == B);
            assert_eq!(end.obj(find(&end, BEAR)).controller, B);
        }
        2145 => assert_eq!(obj(BEAR).controller, A),
        2146 | 2391 | 2394 | 2456 | 2404 | 2486 => pt(BEAR, 4, 4),
        2147 => {
            life(30, 29);
            gone()
        }
        2149 | 2164 => assert_eq!(count(&b.graveyard, CROW), 1),
        2157 | 2433 => counter(BEAR, "SHIELD", 1),
        2161 => pt(BIG, 2, 2),
        2166 => pt("Fugitive Wizard", 2, 2),
        2167 => {
            pt(BIG, 2, 2);
            pt(CROW, 1, 2)
        }
        2169 => life(30, 20),
        2171 | 2381 => life(30, 25),
        2174 => kw(BEAR, Keyword::Persist),
        2176 | 2179 | 2196 | 2422 => {
            assert_eq!(count(&b.graveyard, BEAR), 1);
            pt(BIG, 4, 4)
        }
        2188 => kw(BEAR, Keyword::SkipNextUntap),
        2194 | 2342 => {
            assert_eq!(count(&b.graveyard, "Glorious Anthem"), 2);
            if s == 2342 {
                drawn()
            }
        }
        2203 => gone(),
        2281 => {
            token("Cat Token", 2);
            pt("Cat Token", 2, 2)
        }
        2282 | 2446 => life(32, 28),
        2285 => {
            token("Soldier Token", 2);
            pt("Soldier Token", 2, 2);
            kw("Soldier Token", Keyword::Haste)
        }
        2286 => {
            drawn();
            assert_eq!(a.pool.units().len(), 2)
        }
        2287 => {
            pt(BEAR, 3, 3);
            drawn()
        }
        2290 => {
            assert_eq!(count(&a.graveyard, BEAR), 1);
            pt(BIG, 5, 5);
            kw(BIG, Keyword::Indestructible)
        }
        2291 | 2319 => {
            if s == 2291 {
                kw(BEAR, Keyword::SkipNextUntap)
            } else {
                life(32, 30)
            }
            let mut end = g.clone();
            advance(&mut end, |t| t.step == Step::Main2);
            assert_eq!(end.player(A).life, a.life)
        }
        2299 | 2338 | 2339 => {
            assert_eq!(count(&b.graveyard, "Fugitive Wizard"), 1);
            assert_eq!(obj(BIG).damage, 1);
            assert_eq!(obj(CROW).damage, 0);
            if s == 2299 {
                kw(BIG, Keyword::CantBlock)
            }
            if s == 2339 {
                drawn()
            }
        }
        2302 => {
            pt(BEAR, 0, 2);
            pt(BIG, 2, 4);
            drawn()
        }
        2303 => {
            pt(BIG, 3, 3);
            pt(CROW, 0, 1)
        }
        2305 | 2329 => {
            land(2);
            assert_eq!(a.graveyard.len(), 2)
        }
        2317 => {
            pt(BEAR, 4, 3);
            pt(BIG, 6, 5)
        }
        2318 => {
            land(4);
            assert_eq!(a.graveyard.len(), 3)
        }
        2320 => {
            pt(BEAR, 4, 4);
            pt(BIG, 4, 4)
        }
        2322 => {
            token("Rat Token", 2);
            kw("Rat Token", Keyword::Haste)
        }
        2323 => {
            token("Ally Token", 2);
            pt("Ally Token", 2, 2)
        }
        2324 => token("Insect Token", 4),
        2331 => token("Ally Token", 5),
        2333 => {
            pt(BEAR, 3, 3);
            pt(BIG, 5, 5);
            life(32, 30)
        }
        2334 => {
            pt(BIG, 0, 4);
            drawn()
        }
        2341 => assert!(obj(CROW).tapped && !obj(BEAR).tapped),
        2344 => {
            assert_eq!(a.library.len(), 11);
            assert_eq!(count(&a.hand, BEAR), 1)
        }
        2354 | 2356 => {
            assert!(g
                .card_view(find(g, BEAR))
                .keywords
                .iter()
                .any(|k| matches!(k, Keyword::Protection(_))));
            if s == 2356 {
                drawn()
            }
        }
        2357 => {
            life(30, 26);
            drawn()
        }
        2358 | 2368 => {
            life(25, 30);
            assert_eq!(b.graveyard.len(), 2)
        }
        2359 => pt(BEAR, 8, 8),
        2363 | 2369 => {
            kw(BEAR, Keyword::CantBlock);
            if s == 2363 {
                drawn()
            } else {
                assert_eq!(obj(BEAR).damage, 1)
            }
        }
        2366 => {
            pt(BEAR, 3, 4);
            life(32, 30)
        }
        2370 => {
            let mut end = g.clone();
            let turn = end.turn;
            advance(&mut end, |t| t.turn != turn);
            assert_eq!(end.active, A)
        }
        2376 | 2410 => {
            assert!(obj(BEAR).tapped);
            if s == 2376 {
                drawn()
            }
        }
        2378 | 2389 | 2441 | 2490 => {
            gone();
            drawn()
        }
        2380 => {
            life(32, 30);
            let mut sim = g.clone();
            sim.submit(A, Action::Pass).unwrap();
            assert!(sim
                .submit(
                    B,
                    Action::cast(sim.player(B).hand[0], vec![Target::Object(find(g, BEAR))])
                )
                .is_err())
        }
        2383 => {
            pt(BEAR, 1, 1);
            life(30, 28)
        }
        2384 => {
            gone();
            token("Junk Token", 1)
        }
        2385 | 2491 => {
            assert_eq!(count(&g.battlefield, "Island"), 1);
            if s == 2385 {
                gone()
            } else {
                pt(BEAR, 4, 4)
            }
        }
        2386 => {
            life(32, 30);
            gone()
        }
        2388 | 2413 | 2420 => {
            gone();
            land(1)
        }
        2390 | 2396 | 2416 | 2425 | 2442 | 2458 | 2459 | 2476 | 2484 | 2488 | 2497 => gone(),
        2392 => {
            kw(BEAR, Keyword::MustBeBlocked);
            drawn()
        }
        2393 => pt(BEAR, -2, 2),
        2409 => pt(BEAR, -1, 2),
        2412 => {
            pt(BEAR, 4, 4);
            life(32, 30)
        }
        2424 => {
            pt(BEAR, 4, 3);
            token("Food Token", 1)
        }
        2426 => {
            pt(BEAR, 3, 2);
            kw(BEAR, Keyword::Indestructible)
        }
        2427 => {
            pt(BEAR, 5, 2);
            kw(BEAR, Keyword::FirstStrike)
        }
        2432 | 2463 => {
            let d = if s == 2432 { 4 } else { 3 };
            pt(BEAR, d, d);
            assert!(!obj(BEAR).tapped)
        }
        2435 => {
            token("Bird Token", 1);
            life(30, 28)
        }
        2437 => {
            gone();
            token("Wizard Token", 1)
        }
        2439 => pt(BEAR, 5, 3),
        2443 | 2481 | 2495 => {
            gone();
            assert_eq!(
                a.pool.units().len(),
                if s == 2443 {
                    3
                } else if s == 2481 {
                    2
                } else {
                    1
                }
            )
        }
        2450 | 2487 => {
            gone();
            token("Food Token", 1)
        }
        2451 | 2452 => {
            gone();
            assert_eq!(a.graveyard.len(), 2);
            life(30, if s == 2452 { 25 } else { 28 })
        }
        2460 => {
            pt(BEAR, 6, 6);
            kw(BEAR, Keyword::Trample)
        }
        2461 => {
            assert!(obj(BEAR).tapped);
            counter(BEAR, "STUN", 2)
        }
        2462 | 2492 => {
            gone();
            life(30, 29)
        }
        2467 => {
            gone();
            token("Mutagen Token", 1)
        }
        2468 => {
            kw(BEAR, Keyword::Landwalk("Swamp".into()));
            drawn()
        }
        2469 => {
            life(31, 30);
            pt(BEAR, 1, 1)
        }
        2471 => {
            life(30, 28);
            assert_eq!(b.graveyard.len(), 2);
            assert!(b.hand.is_empty())
        }
        2472 => {
            pt(BEAR, 3, 3);
            kw(BEAR, Keyword::Haste);
            assert_eq!(obj(BEAR).controller, A)
        }
        2477 => {
            life(30, 27);
            drawn();
            assert_eq!(a.graveyard.len(), 2)
        }
        2478 => {
            pt(BEAR, 1, 1);
            token("Rat Token", 1)
        }
        2485 => {
            assert_eq!(obj(BEAR).damage, 1);
            assert!(g
                .characteristics(find(g, BEAR))
                .colors
                .contains(&mtg_engine::mana::Color::B))
        }
        2489 => {
            life(30, 29);
            drawn()
        }
        2493 => {
            kw(BEAR, Keyword::Deathtouch);
            kw(BEAR, Keyword::Lifelink)
        }
        2499 => {
            pt(BEAR, 4, 3);
            drawn()
        }
        _ => panic!("unreviewed spell {s}"),
    }
}
