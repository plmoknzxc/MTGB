include!("brook_permanent.rs");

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

    let card = id();
    let opp = |g: &mut Game| advance(g, |s| s.active == B && s.step == Step::Main1 && quiet(s));
    let next = |g: &mut Game| {
        opp(g);
        advance(g, |s| s.active == A && s.step == Step::Main1 && quiet(s))
    };
    let no_block = |c| assert!(!g.can_block(c, card));
    match i {
        6789 => {
            assert_eq!(grave("Glorious Anthem"), 1);
            assert!(kw(g, card, Haunt));
        }
        6790 | 6854 => {
            advance(&mut h, |s| quiet(s) && s.pending().player() == Some(B));
            let shock = h.player(B).hand[0];
            assert!(h
                .check_action(B, &Action::cast(shock, vec![Target::Player(A)]))
                .is_err());
            assert!(h
                .check_action(B, &Action::cast(shock, vec![Target::Player(B)]))
                .is_ok());
        }
        6791 | 6795 => {
            declare(&mut h, card);
            advance(&mut h, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            let e = find(g, elf);
            submit(
                &mut h,
                Action::DeclareBlockers {
                    blocks: vec![(e, card)],
                },
            );
            if i == 6791 {
                assert!(kw(&h, e, Lifelink))
            } else {
                advance(&mut h, |g| g.step == Step::Main2);
                assert!(h.battlefield.contains(&card));
                assert_eq!(h.obj(card).damage, 0)
            }
        }
        6792 => pump(2),
        6793 => assert_eq!(stats(g, card), (2, 2)),
        6794 => assert!(kw(g, bear(), Flying)),
        6796 => assert_eq!(stats(g, card), (1, 1)),
        6797 => {
            assert_eq!(stats(g, card), (3, 2));
            assert!(kw(g, card, FirstStrike))
        }
        6798 => no_block(find(g, "Goblin Piker")),
        6799 | 6861 => {
            no_block(find(g, elf));
            if i == 6799 {
                assert_eq!(plus(card), 0);
                bonus_counter(r);
            }
        }
        6800 => assert!(g
            .characteristics(find(g, "Plains"))
            .types
            .has_subtype("Swamp")),
        6801 | 6849 => {
            assert_eq!(plus(card), 0);
            bonus_counter(r);
        }
        6802 => assert!(g.must_attack(bear())),
        6803 | 6821 | 6824 | 6844 => {
            next(&mut h);
            let host = if i == 6844 {
                find(g, "Benalish Cavalry")
            } else {
                bear()
            };
            let act=h.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|t|*t==Target::Object(host)))).expect("equip");
            submit(&mut h, act);
            advance(&mut h, quiet);
            assert_eq!(h.obj(card).attached_to, Some(host));
            match i {
                6803 => assert_eq!(stats(&h, host), (4, 3)),
                6821 => {
                    assert_eq!(stats(&h, host), (4, 4));
                    assert_eq!(h.player(A).hand.len(), 0)
                }
                6824 => {
                    declare(&mut h, host);
                    advance(&mut h, |g| {
                        matches!(g.pending(), Decision::DeclareBlockers { .. })
                    });
                    assert!(h
                        .clone()
                        .submit(B, Action::DeclareBlockers { blocks: vec![] })
                        .is_err())
                }
                _ => {
                    assert!(kw(&h, host, FirstStrike));
                    assert_eq!(stats(&h, host), (3, 3))
                }
            }
        }
        6804 | 6807 | 6840 => {
            declare(&mut h, card);
            assert!(!h.can_block(find(g, elf), card));
            advance(&mut h, |s| s.step == Step::Main2);
            assert_eq!(h.player(B).life, 40 - stats(g, card).0);

            // The same artifact/enchantment on the attacker's side must not
            // prevent the defending Elf from actually declaring a block.
            let mut fixture = r["fixture"].clone();
            let condition = if i == 6807 {
                "Glorious Anthem"
            } else {
                "Memnite"
            };
            fixture["players"][1]["battlefield"]
                .as_array_mut()
                .unwrap()
                .retain(|x| x != condition);
            for permanent in [condition, n] {
                fixture["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(serde_json::json!(permanent));
            }
            let mut db = practice::catalog_db(&[]);
            let mut other =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap())
                    .unwrap();
            let attacker = find(&other, n);
            let blocker = find(&other, elf);
            declare(&mut other, attacker);
            advance(&mut other, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                &mut other,
                Action::DeclareBlockers {
                    blocks: vec![(blocker, attacker)],
                },
            );
        }
        6805 => assert!(g
            .card_view(bear())
            .keywords
            .iter()
            .any(|k| matches!(k, CumulativeUpkeep(_)))),
        6806 | 6809 => {
            let target = if i == 6809 { card } else { bear() };
            advance(&mut h, |s| quiet(s) && s.pending().player() == Some(B));
            let c = h.player(B).hand[0];
            submit(&mut h, Action::cast(c, vec![Target::Object(target)]));
            advance(&mut h, quiet);
            assert!(h.battlefield.contains(&target));
            assert_eq!(h.obj(target).damage, 0)
        }
        6808 => {
            assert!(kw(g, card, AssignAmongDefenders));
            attack(&mut h, card);
            advance(&mut h, |s| s.step == Step::Main2);
            assert_eq!(h.player(B).life, 34)
        }
        6810 => {
            assert_eq!(stats(g, bear()), (0, 2));
            assert!(g.cant_block(bear()))
        }
        6811 => assert_eq!(
            g.card_view(find(g, "Benalish Cavalry"))
                .keywords
                .iter()
                .filter(|&&ref k| *k == Flanking)
                .count(),
            2
        ),
        6812 | 6822 => {
            next(&mut h);
            if i == 6812 {
                assert!(!h.can_attack(card, Target::Player(B)))
            }
            h.players[1]
                .counters
                .insert(CounterKind::Named("POISON".into()), 3);
            h.refresh();
            if i == 6812 {
                assert!(h.can_attack(card, Target::Player(B)))
            } else {
                assert_eq!(stats(&h, card), (5, 5))
            }
        }
        6813 => assert_eq!(stats(g, card), (2, 2)),
        6814 => {
            assert!(kw(g, card, Indestructible));
            opp(&mut h);
            assert!(!kw(&h, card, Indestructible))
        }
        6815 | 6818 => {
            assert!(g.obj(bear()).tapped);
            opp(&mut h);
            assert!(h.obj(bear()).tapped)
        }
        6816 => assert_eq!(stats(g, bear()), (2, 4)),
        6817 => {
            assert_eq!(stats(g, card), (1, 1));
            assert!(kw(g, card, Shroud));
            next(&mut h);
            assert_eq!(stats(&h, card), (2, 2))
        }
        6819 => assert_eq!(stats(g, card), (6, 6)),
        6820 => assert_eq!(stats(g, bear()), (4, 1)),
        6823 => {
            let c = find(g, "Air Elemental");
            assert!(!kw(g, c, Flying));
            assert_eq!(stats(g, c), (2, 4))
        }
        6825 => assert_eq!(stats(g, card), (1, 3)),
        6826 => {
            declare(&mut h, card);
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(h
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err())
        }
        6827 => no_block(find(g, elf)),
        6828 => assert!(g.legal_actions_of_card(A, find(g, "Sol Ring")).is_empty()),
        6829 => {
            assert_eq!(grave(foe), 1);
            find(g, elf);
        }
        6830 | 6836 | 6839 => {
            let x = find(
                g,
                match i {
                    6830 => "Rock Lobster",
                    6836 => "Scissors Lizard",
                    _ => "Paper Tiger",
                },
            );
            assert!(g.cant_block(x));
            opp(&mut h);
            assert!(!h.attack_candidates().contains(&x))
        }
        6831 => {
            assert_eq!(g.obj(card).attached_to, Some(bear()));
            assert!(
                g.card_view(bear())
                    .keywords
                    .iter()
                    .filter(|k| matches!(k, ProtectionFrom(..)))
                    .count()
                    >= 2
            );
        }
        6832 => {
            assert!(g.obj(card).tapped);
            assert!(g
                .card_view(card)
                .keywords
                .iter()
                .any(|k| matches!(k, CumulativeUpkeep(_))))
        }
        6833 => {
            declare(&mut h, card);
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            let xs: Vec<_> = h
                .battlefield
                .iter()
                .copied()
                .filter(|&o| g.obj(o).card.name == BEAR)
                .collect();
            for k in 0..=3 {
                assert_eq!(
                    h.clone()
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: xs.iter().take(k).map(|&o| (o, card)).collect()
                            }
                        )
                        .is_ok(),
                    k == 0 || k == 3
                )
            }
        }
        6834 => assert_eq!(stats(g, card), (2, 2)),
        6835 => assert_eq!(count(g, &a.exile, BEAR), 1),
        6837 | 6838 => {
            use mtg_engine::card::seat::{StickerKind, StickerSpec};
            let k = if i == 6837 { Lifelink } else { Menace };
            assert!(!kw(g, card, k.clone()));
            h.seat.stickers.insert(
                bear(),
                vec![mtg_engine::seat::sticker::AppliedSticker {
                    owner: A,
                    sheet_idx: 0,
                    entry_idx: 0,
                    spec: StickerSpec {
                        kind: StickerKind::Art,
                        word: None,
                        tickets: 0,
                        text: "art".into(),
                        pt: None,
                        keywords: vec![],
                        activated: vec![],
                        mana_abilities: vec![],
                        triggers: vec![],
                        statics: vec![],
                    },
                }],
            );
            h.refresh();
            assert!(kw(&h, card, k))
        }
        6841 => assert!(!g.can_block(find(g, elf), bear())),
        6842 => {
            pump(1);
            assert!(kw(g, bear(), Vigilance))
        }
        6843 => assert_eq!(stats(g, card), (2, 3)),
        6845 => {
            assert_eq!(stats(g, card), (4, 3));
            opp(&mut h);
            assert_eq!(stats(&h, card), (2, 3))
        }
        6846 => assert!(kw(g, card, Lifelink)),
        6847 => {
            assert!(!kw(g, card, FirstStrike));
            attack(&mut h, card);
            assert!(kw(&h, card, FirstStrike))
        }
        6848 => {
            pump(2);
            assert!(kw(g, bear(), Deathtouch))
        }
        6850 => {
            next(&mut h);
            assert!(h.must_attack(card))
        }
        6851 => {
            let c = find(g, "Changeling Outcast");
            assert!(!kw(g, c, Lifelink));
            attack(&mut h, c);
            advance(&mut h, |s| s.step == Step::Main2);
            assert_eq!(h.player(A).life, 41)
        }
        6852 => assert_eq!(plus(card), 1),
        6853 => assert!(kw(g, bear(), Melee)),

        6855 => assert_eq!(stats(g, find(g, "Changeling Outcast")), (3, 3)),
        6856 => {
            attack(&mut h, card);
            assert_eq!(stats(&h, card), (3, 1))
        }
        6857 => assert_eq!(stats(g, card), (3, 3)),
        6858 => {
            assert_eq!(stats(g, mt()), (6, 4));
            opp(&mut h);
            assert_eq!(stats(&h, mt()), (4, 2))
        }
        6859 => assert_eq!(stats(g, card), (1, 4)),
        6860 => no_block(find(g, "Walking Corpse")),
        6862 => {
            attack(&mut h, bear());
            assert_eq!(stats(&h, bear()), (1, 2))
        }
        6863 => assert_eq!(stats(g, card), (1, 3)),
        6864 => {
            next(&mut h);
            opp(&mut h);
            advance(&mut h, |s| quiet(s) && s.pending().player() == Some(A));
            let c = h.player(A).hand[0];
            let before = h.battlefield.iter().filter(|&&o| h.obj(o).tapped).count();
            submit(&mut h, Action::cast(c, vec![]));
            assert_eq!(
                h.battlefield.iter().filter(|&&o| h.obj(o).tapped).count(),
                before + 2
            );
            advance(&mut h, quiet);
            assert_eq!(h.player(A).hand.len(), 2)
        }
        6865 => no_block(find(g, "Barbarian General")),
        6866 => {
            assert!(!g.can_block(card, bear()));
            assert!(g.can_block(card, find(g, elf)))
        }
        _ => panic!("{n}"),
    }
}

// The normal entry fixture has no qualifying event. Replay it after damage,
// a creature death, or an attack, with enough mana left to cast the card.
fn bonus_counter(r: &Value) {
    let mut spec = r["fixture"].clone();
    let i = idx(r);
    if i != 6849 {
        spec["players"][0]["hand"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!("Shock"));
        spec["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!("Mountain"));
    }
    let mut db = practice::catalog_db(&[]);
    let mut g =
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(spec).unwrap()).unwrap();
    let card = g.player(A).hand[0];
    if i == 6849 {
        let bear = find(&g, BEAR);
        declare(&mut g, bear);
        advance(&mut g, |x| {
            x.active == A && x.step == Step::Main2 && quiet(x)
        });
    } else {
        let shock = g.player(A).hand[1];
        let target = if i == 6801 {
            Target::Object(find(&g, "Llanowar Elves"))
        } else {
            Target::Player(B)
        };
        submit(&mut g, Action::cast(shock, vec![target]));
        advance(&mut g, quiet);
    }
    submit(&mut g, Action::cast(card, vec![]));
    advance(&mut g, quiet);
    let permanent = find(&g, name(r));
    assert_eq!(g.obj(permanent).counters.get(&CounterKind::P1P1), Some(&1));
}
