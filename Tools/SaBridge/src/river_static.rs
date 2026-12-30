include!("river_permanent.rs");

pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let i = idx(r);
    let n = name(r);
    let a = g.player(A);
    let mut h = g.clone();
    let id = || find(g, n);
    let bear = || find(g, BEAR);
    let pt = |p, t| assert_eq!(stats(g, id()), (p, t), "{n}");
    let k = |key| assert!(kw(g, id(), key), "{n}");
    let aura = |host: &str, p, t| {
        let x = find(g, host);
        assert_eq!(g.obj(id()).attached_to, Some(x));
        assert_eq!(stats(g, x), (p, t));
    };
    let enchant = |h: &mut Game, x| {
        let c = h.player(A).hand[0];
        submit(h, Action::cast(c, vec![Target::Object(x)]));
        advance(h, quiet);
        assert_eq!(h.obj(find(h, "Holy Strength")).attached_to, Some(x));
    };
    let elf = "Llanowar Elves";
    let big = "Rumbling Baloth";
    let gob = "Raging Goblin";
    let changeling = "Changeling Outcast";
    let no_block = |host| assert!(!g.can_block(find(g, host), id()), "{n}");
    let blocks = |h: &mut Game, b| {
        declare(h, id());
        advance(h, |s| {
            matches!(s.pending(), Decision::DeclareBlockers { .. })
        });
        submit(
            h,
            Action::DeclareBlockers {
                blocks: vec![(b, id())],
            },
        );
        advance(h, |s| s.step == Step::Main2);
    };
    match i {
        7305 => pt(4, 4),
        7306 => aura(BEAR, 5, 5),
        7307 | 7374 => {
            let c = find(g, if i == 7307 { "Memnite" } else { gob });
            assert_eq!(g.obj(id()).attached_to, Some(c));
            assert_eq!(g.obj(c).owner, B);
            assert_eq!(g.obj(c).controller, A)
        }
        7308 => {
            aura(big, 6, 4);
            assert!(kw(g, find(g, big), FirstStrike))
        }
        7309 => {
            pt(4, 3);
            k(Trample)
        }
        7310 => assert_eq!(stats(g, find(g, "Dryad Arbor")), (3, 3)),
        7311 => {
            enchant(&mut h, bear());
            blocks(&mut h, bear());
            assert!(h.battlefield.contains(&id()));
            assert_eq!(h.obj(id()).damage, 0)
        }
        7312 => {
            aura("Elite Vanguard", 5, 4);
            assert!(kw(g, find(g, "Elite Vanguard"), Trample))
        }
        7313 => {
            aura(BEAR, 3, 2);
            assert!(kw(g, bear(), Haste))
        }
        7314 | 7334 | 7350 => {
            pt(3, 2);
            k(match i {
                7314 => Flying,
                7334 => Deathtouch,
                _ => Haste,
            })
        }
        7315 => assert_eq!(count(g, &a.hand, BEAR), 1),
        7316 | 7335 => {
            aura(BEAR, 3, 3);
            if i == 7316 {
                assert!(kw(g, bear(), FirstStrike))
            } else {
                assert_eq!(stats(g, find(g, elf)), (1, 1))
            }
        }
        7317 => {
            assert_eq!(stats(g, bear()), (2, 2));
            attack(&mut h, bear());
            assert_eq!(stats(&h, bear()), (3, 2));
            assert!(kw(&h, bear(), Trample))
        }
        7318 | 7325 | 7331 => {
            enchant(&mut h, id());
            match i {
                7318 => assert!(!kw(g, id(), Flying) && kw(&h, id(), Flying)),
                7325 => assert!(!kw(g, bear(), Vigilance) && kw(&h, bear(), Vigilance)),
                _ => assert_eq!(stats(&h, id()), (5, 7)),
            }
        }
        7319 => {
            no_block(big);
            assert!(g.can_block(find(g, elf), id()))
        }
        7320 | 7359 | 7362 => no_block(elf),
        7321 => assert!(g.cant_block(find(g, big))),
        7322 => {
            aura("Air Elemental", -1, 4);
            assert!(!kw(g, find(g, "Air Elemental"), Flying))
        }
        7323 => {
            pt(3, 3);
            assert!(g.cant_block(id()));
            k(Fear)
        }
        7324 => {
            pt(5, 5);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).owner == A && g.obj(c).tapped)
                    .count(),
                3
            )
        }
        7326 => {
            assert!(a.life <= 5);
            assert_eq!(stats(g, bear()), (3, 6))
        }
        7327 | 7337 => {
            let x = if i == 7327 { id() } else { bear() };
            declare(&mut h, x);
            let turn = h.turn;
            advance(&mut h, |s| {
                s.active == A && s.turn > turn && s.step == Step::Main1 && quiet(s)
            });
            assert!(h.battlefield.contains(&id()));
            assert!(!h.attack_candidates().contains(&x))
        }
        7328 | 7339 | 7351 => {
            assert!(g.cant_block(id()));
            if i == 7339 {
                k(Menace)
            }
        }
        7329 | 7345 => {
            let x = find(g, if i == 7329 { "Boreal Druid" } else { gob });
            blocks(&mut h, x);
            assert!(h.battlefield.contains(&x));
            assert_eq!(h.obj(x).damage, 0)
        }
        7330 | 7375 | 7379 => {
            declare(&mut h, id());
        }
        7332 => pt(2, 3),
        7333 => {
            pt(3, 3);
            advance(&mut h, |s| quiet(s) && s.pending().player() == Some(B));
            let murder = h.player(B).hand[0];
            assert!(h
                .submit(B, Action::cast(murder, vec![Target::Object(id())]))
                .is_err());
        }
        7336 => {
            pt(2, 2);
            k(Menace);
            assert!(!kw(g, bear(), Menace))
        }
        7338 => {
            assert!(g.obj(id()).tapped);
            assert_eq!(a.exile.len(), 1);
            assert!(a.graveyard.is_empty())
        }
        7340 => aura(BEAR, 5, 5),
        7341 => {
            assert_eq!(stats(g, bear()), (5, 3));
            assert!(kw(g, bear(), Lifelink))
        }
        7342 => {
            no_block(big);
            no_block(elf)
        }
        7343 => {
            pt(2, 2);
            k(Menace)
        }
        7344 => pt(4, 4),
        7346 | 7348 => {
            advance(&mut h, |s| quiet(s) && s.pending().player() == Some(B));
            let shock = h.player(B).hand[1];
            submit(&mut h, Action::cast(shock, vec![Target::Object(bear())]));
            advance(&mut h, quiet);
            assert!(h.battlefield.contains(&bear()));
            assert_eq!(h.obj(bear()).damage, 0)
        }
        7347 => {
            pt(4, 1);
            attack(&mut h, id());
            assert_eq!(stats(&h, id()), (2, 1))
        }
        7349 | 7370 => {
            aura(BEAR, 4, 4);
            assert!(kw(g, bear(), if i == 7349 { Flying } else { FirstStrike }))
        }
        7352 => k(Haste),
        7353 => assert_eq!(stats(g, find(g, changeling)), (3, 3)),
        7354 => {
            pt(2, 2);
            k(Vigilance)
        }
        7355 => pt(2, 2),
        7356 => {
            pt(2, 3);
            k(Trample)
        }
        7357 => {
            pt(2, 4);
            k(Vigilance)
        }
        7358 => no_block(changeling),
        7360 => pt(2, 3),
        7361 | 7363 | 7367 | 7382 => {
            let (eq, target, expected) = match i {
                7367 => (id(), bear(), (7, 7)),
                _ => (
                    find(g, "Bonesplitter"),
                    id(),
                    match i {
                        7361 => (6, 3),
                        7363 => (6, 4),
                        _ => (4, 2),
                    },
                ),
            };
            let action = h
                .legal_actions_of_card(A, eq)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, action);
            advance(&mut h, quiet);
            assert_eq!(h.obj(eq).attached_to, Some(target));
            assert_eq!(stats(&h, target), expected)
        }
        7364 => {
            assert_eq!(count(g, &a.graveyard, n), 1);
            assert_eq!(count(g, &g.battlefield, n), 0)
        }
        7365 => {
            assert!(g.cant_block(find(g, "Suntail Hawk")));
            assert!(g.cant_block(find(g, "Storm Crow")));
            assert!(!g.cant_block(find(g, elf)))
        }
        7366 => {
            let x = find(g, elf);
            assert_eq!(g.obj(id()).attached_to, Some(x));
            advance(&mut h, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            assert!(!h.obj(x).counters.is_empty())
        }
        7368 | 7377 => {
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
                    && s.active == A
                    && s.attack_candidates().contains(&id())
            });
            assert!(h
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        7369 => pt(2, 2),
        7371 => pt(4, 4),
        7372 => assert_eq!(stats(g, find(g, big)), (2, 4)),
        7373 => assert!(!g
            .characteristics(find(g, "Snow-Covered Forest"))
            .types
            .has_supertype(mtg_engine::card::Supertype::Snow)),
        7376 => pt(2, 2),
        7378 => {
            pt(3, 3);
            k(Trample)
        }
        7380 => no_block("Storm Crow"),
        7381 => {
            pt(4, 4);
            k(Shroud)
        }
        7383 => pt(3, 3),
        _ => panic!("{n}"),
    }
}
