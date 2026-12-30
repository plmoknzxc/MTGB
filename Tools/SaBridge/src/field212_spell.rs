include!("aurora_spell_common.rs");
use mtg_engine::decision::Opt;

fn count(g: &Game, p: PlayerId, name: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&i| g.obj(i).controller == p && g.obj(i).card.name == name)
        .count()
}
fn subtype(g: &Game, id: ObjectId, t: &str) -> bool {
    g.characteristics(id).types.has_subtype(t)
}
fn type_choice(g: &mut Game, word: &str) {
    advance(g, None, |g| {
        matches!(
            g.pending(),
            Decision::PickOptions {
                purpose: Purpose::ChooseType,
                ..
            }
        ) || quiet(g)
    });
    let Decision::PickOptions { options, .. } = g.pending() else {
        panic!("expected type choice")
    };
    let pick = options
        .iter()
        .position(|o| match o {
            Opt::Subtype(s) => s == word,
            Opt::CardType(t) => format!("{t:?}") == word,
            _ => false,
        })
        .expect("type option");
    act(g, Action::PickOptions { picks: vec![pick] });
}
fn assert_stats(g: &Game, id: ObjectId, p: i32, t: i32, kws: &[Keyword]) {
    assert_eq!(g.obj(id).zone, Battlefield);
    assert_eq!(pt(g, id), (p, t));
    for kwd in kws {
        assert!(kw(g, id, kwd.clone()), "{kwd:?}");
    }
}
fn accept_cast(g: &mut Game) {
    advance(g, None, |g| g.cast_window().is_some() || quiet(g));
    let card = g.cast_window().expect("expected free cast").card;
    let action = g
        .legal_actions_of_card(A, card)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. }))
        .expect("no free cast available");
    act(g, action);
}
fn choose(g: &mut Game, id: ObjectId) {
    advance(g, None, |g| {
        matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
    });
    act(g, Action::PickCards { cards: vec![id] });
}
fn find_grave(g: &Game, p: PlayerId, name: &str) -> ObjectId {
    *g.player(p)
        .graveyard
        .iter()
        .find(|&&i| g.obj(i).card.name == name)
        .unwrap()
}
fn stats_hand(g: &Game, id: ObjectId, p: i32, t: i32) {
    assert_eq!(pt(g, id), (p, t));
}
#[allow(unused_mut, unused_macros, unused_variables, unused_assignments)]
pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let n = r["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    let bear = find(&g, A, "Runeclaw Bear");
    let bot = find(&g, A, "Memnite");
    let foe = find(&g, B, "Rumbling Baloth");
    let fly = find(&g, B, "Wind Drake");
    let rock = find(&g, B, "Memnite");
    let land = find(&g, A, "Forest");
    let island = find(&g, B, "Island");
    let corpse = g.player(A).graveyard[0];
    let bolt = g.player(A).graveyard[1];
    let dead = g.player(B).graveyard[0];
    let top = *g.player(A).library.last().unwrap();
    let mut c = Choices::default();
    macro_rules! field {
        ($id:expr,$zone:ident) => {
            assert_eq!(g.obj($id).zone, $zone)
        };
    }
    macro_rules! stats{($id:expr,$p:expr,$t:expr $(,$kw:ident)*)=>{assert_stats(&g,$id,$p,$t,&[$(Keyword::$kw),*])}}
    macro_rules! submit{($($target:expr),*)=>{{let mut choices=c.clone();choices.targets=vec![$(vec![$target]),*];act(&mut g,Action::Cast{card:src,choices});}}}
    macro_rules! resolve{($($target:expr),*)=>{{submit!($($target),*);pass(&mut g);}}}
    macro_rules! hit{($($id:expr),*)=>{resolve!($(Object($id)),*)}}
    macro_rules! draw {
        ($n:expr) => {
            assert_eq!(g.player(A).hand.len(), $n)
        };
    }
    macro_rules! life {
        ($p:expr,$n:expr) => {
            assert_eq!(g.player($p).life, $n)
        };
    }
    macro_rules! grave{($($id:expr),+)=>{{$(moved(&g,$id,Graveyard);)+}}}
    macro_rules! exile{($($id:expr),+)=>{{$(moved(&g,$id,Exile);)+}}}
    macro_rules! returned{($($id:expr),+)=>{{$(moved(&g,$id,Hand);)+}}}
    macro_rules! put_card {
        ($p:expr,$name:expr,$zone:expr) => {
            put(&mut g, db, $p, $name, $zone)
        };
    }
    macro_rules! copy_to {
        ($p:expr,$id:expr,$zone:expr) => {
            add(&mut g, $p, $id, $zone)
        };
    }
    macro_rules! targeted{($($id:expr),+)=>{{c.targets=vec![vec![$(Object($id)),+]];act(&mut g,Action::Cast{card:src,choices:c});pass(&mut g);}}}
    macro_rules! block {
        ($blk:expr,$att:expr) => {{
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            act(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![($blk, $att)],
                },
            );
            advance(&mut g, None, |g| {
                quiet(g) && g.pending().player() == Some(A)
            });
        }};
    }
    macro_rules! units {
        ($p:expr) => {
            g.battlefield
                .iter()
                .copied()
                .filter(|&i| g.obj(i).controller == $p && g.is_creature(i))
                .count()
        };
    }
    macro_rules! select {
        ($id:expr) => {
            advance(&mut g, Some(Object($id)), quiet)
        };
    }
    macro_rules! named {
        ($word:expr) => {{
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::NameCard { .. }) || quiet(s)
            });
            act(&mut g, Action::NameCard { name: $word.into() });
        }};
    }
    macro_rules! mode { ($($m:expr),+)=>{c.modes=vec![$($m),+]}; }
    macro_rules! give {
        ($id:expr) => {
            put_card!(A, $id, Hand)
        };
    }
    macro_rules! one { ($p:expr,$power:expr,$tough:expr $(,$kw:ident)*)=>{{
        let t=tokens(&g,$p); assert_eq!(t.len(),1); stats!(t[0],$power,$tough $(,$kw)*); t[0]
    }} }
    macro_rules! dies {
        ($id:expr) => {{
            shock(&mut g, db, $id);
            grave!($id);
        }};
    }
    macro_rules! choose_n {
        ($v:expr) => {{
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickNumber { .. }) || quiet(s)
            });
            act(&mut g, Action::PickNumber { n: $v });
        }};
    }
    macro_rules! all_tapped {
        ($ids:expr) => {
            assert!($ids.into_iter().all(|i| g.obj(i).tapped))
        };
    }
    macro_rules! cleanup {
        () => {
            next(&mut g);
            stats!(bear, 2, 2);
        };
    }
    macro_rules! buff {
        ($id:expr) => {
            g.dev(DevOp::Counters {
                card: $id,
                kind: CounterKind::P1P1,
                delta: 1,
            })
            .unwrap()
        };
    }
    macro_rules! legend {
        () => {
            put_card!(A, "Isamaru, Hound of Konda", Battlefield)
        };
    }
    macro_rules! ready {
        () => {
            advance(&mut g, None, |s| quiet(s) && s.step == Step::Main2)
        };
    }
    macro_rules! searched {
        () => {{
            for _ in 0..8 {
                advance(&mut g, None, |s| {
                    quiet(s)
                        || matches!(
                            s.pending(),
                            Decision::PickCards {
                                purpose: Purpose::Search,
                                ..
                            }
                        )
                });
                if let Decision::PickCards { options, max, .. } = g.pending() {
                    let cards = options.into_iter().take(max).collect();
                    act(&mut g, Action::PickCards { cards });
                } else {
                    break;
                }
            }
            assert!(quiet(&g));
        }};
    }
    macro_rules! extract {
        () => {{
            let t = put_card!(B, "Runeclaw Bear", Hand);
            let u = copy_to!(B, t, Library);
            submit!(Player(B));
            named!("Runeclaw Bear");
            searched!();
            exile!(dead, t, u);
        }};
    }
    macro_rules! stack_b {
        () => {{
            let id = g.player(B).hand[0];
            act(&mut g, Action::cast(id, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            assert_eq!(g.stack.len(), 1);
            g.obj(id).moved_to.unwrap()
        }};
    }
    match n {
        "Advice from the Fae" => {
            let d = g.player(A).library.len();
            resolve!();
            draw!(1);
            assert_eq!(g.player(A).library.len(), d - 1);
            assert_ne!(g.player(A).library.last(), Some(&top));
        }
        "Aggravate" => {
            resolve!(Player(B));
            assert_eq!(g.obj(foe).damage, 1);
            assert_eq!(g.obj(fly).damage, 1);
            grave!(rock);
            assert_eq!(g.obj(bear).damage, 0);
        }
        "Aggressive Biomancy" => {
            c.x = 2;
            submit!(Object(bear));
            select!(rock);
            assert_eq!(tokens(&g, A).len(), 2);
            for i in tokens(&g, A) {
                stats!(i, 2, 2);
            }
            grave!(rock);
        }
        "Aid the Fallen" => {
            mode!(0);
            hit!(corpse);
            returned!(corpse);
            field!(bolt, Graveyard);
        }
        "Ashling's Command" => {
            let base = g.clone();
            mode!(1, 2);
            resolve!(Player(A), Player(B));
            draw!(2);
            grave!(fly, rock);
            assert_eq!(g.obj(foe).damage, 2);
            g = base;
            let x = put_card!(A, "Thorn Elemental", Battlefield);
            mode!(0, 3);
            resolve!(Object(x), Player(B));
            let copy = one!(A, 7, 7);
            assert_eq!(g.obj(copy).card.name, "Thorn Elemental");
            let ts = tokens(&g, B);
            assert_eq!(ts.len(), 2);
            for t in ts {
                assert!(subtype(&g, t, "Treasure"));
                assert!(g
                    .characteristics(t)
                    .types
                    .has(mtg_engine::card::CardType::Artifact));
            }
        }
        "Back on Track" => {
            hit!(corpse);
            moved(&g, corpse, Battlefield);
            one!(A, 1, 1);
        }
        "Barrage of Boulders" => {
            resolve!();
            assert_eq!(g.obj(foe).damage, 1);
            grave!(rock);
            assert_eq!(g.obj(bear).damage, 0);
        }
        "Barrel Down Sokenzan" => {
            let m = find(&g, A, "Mountain");
            submit!(Object(fly));
            select!(m);
            returned!(m);
            grave!(fly);
        }
        "Begin Anew" => {
            let id = give!("Wind Drake");
            resolve!();
            grave!(bear, bot, fly, foe, rock);
            stats_hand(&g, id, 3, 3);
        }
        "Blazing Shoal" => {
            c.x = 3;
            hit!(bear);
            stats!(bear, 5, 2);
            cleanup!();
        }
        "Bleed Dry" => {
            hit!(foe);
            exile!(foe);
            assert_eq!(units!(B), 2);
        }
        "Blessed Defiance" => {
            hit!(bear);
            stats!(bear, 4, 2, Lifelink);
            dies!(bear);
            one!(A, 1, 1, Flying);
        }
        "Blood Curdle" => {
            submit!(Object(foe));
            select!(bear);
            grave!(foe);
            assert!(kw(&g, bear, Keyword::Menace));
        }
        "Blot Out the Sky" => {
            let a = put_card!(B, "Bone Saw", Battlefield);
            mana(&mut g, db, A);
            c.x = 6;
            resolve!();
            grave!(a);
            field!(island, Battlefield);
            assert_eq!(tokens(&g, A).len(), 6);
            for i in tokens(&g, A) {
                stats!(i, 2, 1, Flying);
                assert!(g.obj(i).tapped);
            }
        }
        "Blue Sun's Twilight" => {
            c.x = 5;
            hit!(foe);
            assert_eq!(g.obj(foe).controller, A);
            one!(A, 4, 4);
        }
        "Bottle-Cap Blast" => {
            hit!(fly);
            grave!(fly);
            assert_eq!(tokens(&g, A).len(), 3);
            for i in tokens(&g, A) {
                assert!(g.obj(i).tapped && subtype(&g, i, "Treasure"));
            }
        }
        "Brain Pry" => {
            let a = put_card!(B, "Shock", Hand);
            submit!(Player(B));
            named!("Shock");
            pass(&mut g);
            grave!(a);
            draw!(0);
        }
        "Break Under Pressure" => {
            resolve!(Player(B));
            grave!(foe);
            field!(fly, Battlefield);
            life!(A, 42);
        }
        "Cabal Therapy" => {
            let a = put_card!(B, "Shock", Hand);
            let b = copy_to!(B, a, Hand);
            submit!(Player(B));
            named!("Shock");
            pass(&mut g);
            grave!(a, b);
            assert!(casting(&g, A, find_grave(&g, A, n)));
        }
        "Cache Grab" => {
            let base = g.clone();
            for branch in 0..=2 {
                g = base.clone();
                if branch == 1 {
                    put_card!(A, "Scurrid Colony", Battlefield);
                }
                let d = g.player(A).library.len();
                let k = put_card!(
                    A,
                    if branch == 2 {
                        "Scurrid Colony"
                    } else {
                        "Walking Corpse"
                    },
                    Library
                );
                submit!();
                advance(&mut g, None, |s| {
                    matches!(s.pending(), Decision::PickCards { .. }) || quiet(s)
                });
                let a = moved(&g, k, Graveyard);
                select!(a);
                returned!(a);
                assert_eq!(g.player(A).library.len(), d - 3);
                assert_eq!(g.player(A).graveyard.len(), 6);
                let ts = tokens(&g, A);
                assert_eq!(ts.len(), usize::from(branch != 0));
                for t in ts {
                    assert!(subtype(&g, t, "Food"));
                    assert!(g
                        .characteristics(t)
                        .types
                        .has(mtg_engine::card::CardType::Artifact));
                }
            }
        }
        "Calibrated Blast" => {
            let a = put_card!(A, "Wind Drake", Library);
            put_card!(A, "Island", Library);
            submit!();
            advance(&mut g, Some(Player(B)), quiet);
            life!(B, 37);
            mana(&mut g, db, A);
            assert!(g
                .player(A)
                .library
                .iter()
                .any(|&i| g.obj(i).card.name == "Wind Drake"));
            assert!(casting(&g, A, find_grave(&g, A, n)));
        }
        "Call to the Void" => {
            resolve!();
            assert!(units!(A) < 2 && units!(B) < 3);
        }
        "Cataclysm" => {
            resolve!();
            assert!(units!(A) <= 2 && units!(B) <= 2);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == A
                        && g.characteristics(id).is(mtg_engine::card::CardType::Land))
                    .count(),
                1
            );
        }
        "Cathartic Operation" => {
            put_card!(A, "Shock", Library);
            put_card!(A, "Shock", Library);
            hit!(corpse);
            returned!(corpse);
            draw!(3);
            assert_eq!(
                g.player(A)
                    .hand
                    .iter()
                    .filter(|&&id| g.obj(id).card.name == "Shock")
                    .count(),
                2
            );
        }
        "Celestial Judgment" => {
            resolve!();
            assert_eq!(units!(A) + units!(B), 3);
            field!(foe, Battlefield);
        }
        "Charge Across the Araba" => {
            let a = find(&g, A, "Plains");
            submit!();
            select!(a);
            returned!(a);
            stats!(bear, 3, 3);
            stats!(bot, 2, 2);
            cleanup!();
        }
        "Chart a Course" => {
            let d = g.player(A).library.len();
            resolve!();
            draw!(1);
            assert_eq!(g.player(A).library.len(), d - 2);
            assert_eq!(g.player(A).graveyard.len(), 4);
        }
        "Choking Miasma" => {
            c.kicked = true;
            submit!();
            select!(bear);
            stats!(bear, 1, 1);
            grave!(bot, fly, rock);
            stats!(foe, 2, 2);
            next(&mut g);
            stats!(bear, 3, 3);
        }
        "Clever Concealment" => {
            targeted!(bear, bot);
            assert!(g.is_phased_out(bear) && g.is_phased_out(bot));
            assert!(!g.is_phased_out(foe));
        }
        "Colossal Growth" => {
            for k in [false, true] {
                let mut t = g.clone();
                let mut choices = Choices::default();
                choices.kicked = k;
                choices.targets = vec![vec![Object(bear)]];
                act(&mut t, Action::Cast { card: src, choices });
                pass(&mut t);
                let z = 5 + i32::from(k);
                assert_eq!(pt(&t, bear), (z, z));
                assert_eq!(kw(&t, bear, Keyword::Haste), k);
                assert_eq!(kw(&t, bear, Keyword::Trample), k);
                next(&mut t);
                assert_eq!(pt(&t, bear), (2, 2));
            }
        }
        "Consign to Dream" => {
            let mut t = g.clone();
            cast(&mut t, src, vec![Object(fly)]);
            moved(&t, fly, Hand);
            hit!(foe);
            let a = moved(&g, foe, Library);
            assert_eq!(g.player(B).library.last(), Some(&a));
        }
        "Consuming Ashes" => {
            hit!(fly);
            exile!(fly);
            assert_eq!(units!(B), 2);
        }
        "Crater's Claws" => {
            for powerful in [false, true] {
                let mut t = g.clone();
                if powerful {
                    put(&mut t, db, A, "Rumbling Baloth", Battlefield);
                }
                let mut x = Choices::default();
                x.x = 3;
                x.targets = vec![vec![Player(B)]];
                act(
                    &mut t,
                    Action::Cast {
                        card: src,
                        choices: x,
                    },
                );
                pass(&mut t);
                assert_eq!(t.player(B).life, if powerful { 35 } else { 37 });
            }
        }
        "Creeping Renaissance" => {
            mana(&mut g, db, A);
            submit!();
            type_choice(&mut g, "Creature");
            pass(&mut g);
            returned!(corpse);
            field!(bolt, Graveyard);
            assert!(casting(&g, A, find_grave(&g, A, n)));
        }
        "Dark Triumph" => {
            resolve!();
            stats!(bear, 4, 2);
            stats!(bot, 3, 1);
            stats!(foe, 4, 4);
            cleanup!();
        }
        "Deadly Rollick" => {
            hit!(foe);
            exile!(foe);
            assert_eq!(units!(B), 2);
        }
        "Declaration in Stone" => {
            let t = copy_to!(B, foe, Battlefield);
            hit!(foe);
            exile!(foe, t);
            assert_eq!(tokens(&g, B).len(), 2);
            for i in tokens(&g, B) {
                assert!(subtype(&g, i, "Clue"));
            }
        }
        "Desperate Research" => {
            let k = put_card!(A, "Wind Drake", Library);
            submit!();
            named!("Wind Drake");
            pass(&mut g);
            returned!(k);
            assert_eq!(g.player(A).hand.len() + g.player(A).exile.len(), 7);
        }
        "Destined Confrontation" => {
            resolve!();
            for p in [A, B] {
                assert!(
                    g.battlefield
                        .iter()
                        .copied()
                        .filter(|&i| g.obj(i).controller == p && g.is_creature(i))
                        .map(|i| pt(&g, i).0)
                        .sum::<i32>()
                        <= 4
                );
            }
            assert!(units!(B) < 3);
        }
        "Devour Intellect" => {
            resolve!(Player(B));
            assert_eq!(g.player(B).hand.len(), 1);
            assert_eq!(g.player(B).graveyard.len(), 2);
        }
        "Devouring Rage" => {
            hit!(bear);
            stats!(bear, 5, 2);
            cleanup!();
        }
        "Devouring Tendrils" => {
            hit!(bear, fly);
            grave!(fly);
            life!(A, 42);
            stats!(bear, 2, 2);
        }
        "Divine Reckoning" => {
            mana(&mut g, db, A);
            submit!();
            for (p, x) in [(A, bear), (B, foe)] {
                advance(&mut g, None, |s| {
                    matches!(s.pending(), Decision::PickCards { .. }) || quiet(s)
                });
                let Decision::PickCards {
                    player,
                    options,
                    min,
                    ..
                } = g.pending()
                else {
                    panic!()
                };
                assert_eq!(player, p);
                assert_eq!(min, 1);
                assert!(options.iter().all(|&z| g.obj(z).controller == p));
                act(&mut g, Action::PickCards { cards: vec![x] });
            }
            pass(&mut g);
            assert_eq!(units!(A), 1);
            assert_eq!(units!(B), 1);
            assert_eq!(g.obj(bear).zone, Battlefield);
            assert_eq!(g.obj(foe).zone, Battlefield);
            assert!(casting(&g, A, find_grave(&g, A, n)));
        }
        "Dominion Infiltration" => {
            c.x = 2;
            targeted!(foe, fly);
            let a = tokens(&g, A);
            assert_eq!(a.len(), 2);
            for i in &a {
                assert!(kw(&g, *i, Keyword::Haste) && kw(&g, *i, Keyword::Changeling));
            }
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "Eiganjo Uprising" => {
            c.x = 2;
            resolve!();
            assert_eq!(tokens(&g, A).len(), 2);
            one!(B, 2, 2, Vigilance);
            for i in tokens(&g, A) {
                stats!(i, 2, 2, Vigilance, Menace, Haste);
            }
            next(&mut g);
            for i in tokens(&g, A) {
                assert!(!kw(&g, i, Keyword::Haste) && !kw(&g, i, Keyword::Menace));
            }
        }
        "Elminster's Simulacrum" => {
            hit!(foe);
            one!(A, 4, 4);
        }
        "Emergent Sequence" => {
            let id = put_card!(A, "Forest", Library);
            submit!();
            select!(id);
            let land = moved(&g, id, Battlefield);
            stats!(land, 1, 1);
            assert!(g.obj(land).tapped && subtype(&g, land, "Fractal"));
            assert_eq!(plus(&g, land), 1);
        }
        "Energy Tap" => {
            hit!(bear);
            assert!(g.obj(bear).tapped);
            assert_eq!(g.player(A).pool.free_counts()[5], 2);
        }
        "Ensnare" => {
            resolve!();
            all_tapped!([bear, foe, bot, fly, rock]);
            assert!(!g.obj(island).tapped);
        }
        "Enter the Unknown" => {
            let id = put_card!(A, "Forest", Library);
            hit!(bear);
            returned!(id);
            assert_eq!(plus(&g, bear), 0);
        }
        "Escape to the Wilds" => {
            let d = g.player(A).library.len();
            resolve!();
            assert_eq!(g.player(A).library.len(), d - 5);
            assert_eq!(g.player(A).exile.len(), 5);
            assert!(casting(&g, A, moved(&g, top, Exile)));
        }
        "Evangelize" => {
            submit!();
            select!(foe);
            assert_eq!(g.obj(foe).controller, A);
        }
        "Exile into Darkness" => {
            submit!(Player(B));
            select!(fly);
            grave!(fly);
            field!(foe, Battlefield);
        }
        "Expel the Interlopers" => {
            submit!();
            choose_n!(3);
            pass(&mut g);
            grave!(foe);
            field!(bear, Battlefield);
            field!(fly, Battlefield);
        }
        "Fact or Fiction" => {
            let d = g.player(A).library.len();
            resolve!();
            assert_eq!(g.player(A).library.len(), d - 5);
            assert_eq!(g.player(A).hand.len() + g.player(A).graveyard.len(), 8);
        }
        "Fade Away" => {
            resolve!();
            assert_eq!(g.player(A).graveyard.len(), 5);
            assert_eq!(g.player(B).graveyard.len(), 4);
        }
        "False Peace" => {
            resolve!(Player(B));
            next(&mut g);
            assert_eq!(g.active, B);
            let turn = g.turn;
            advance(&mut g, None, |s| {
                s.step == Step::BeginCombat
                    || s.step == Step::DeclareAttackers
                    || s.step == Step::Main2
                    || s.turn > turn
            });
            assert_eq!(g.step, Step::Main2);
            assert_eq!(g.active, B);
            next(&mut g);
            next(&mut g);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. }) || s.step == Step::Main2
            });
            assert!(matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert_eq!(g.active, B);
        }
        "Felonious Rage" => {
            hit!(bear);
            stats!(bear, 4, 2, Haste);
            dies!(bear);
            let t = one!(A, 2, 2);
            assert!(subtype(&g, t, "Detective"));
        }
        "Fertile Imagination" => {
            submit!(Player(B));
            type_choice(&mut g, "Land");
            pass(&mut g);
            assert_eq!(tokens(&g, A).len(), 4);
        }
        "Fervent Mastery" => {
            let d = g.player(A).library.len();
            let cards = g.player(A).library[0..3].to_vec();
            submit!();
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickCards { .. })
            });
            act(&mut g, Action::PickCards { cards });
            pass(&mut g);
            assert_eq!(g.player(A).library.len(), d - 3);
            draw!(0);
            assert_eq!(g.player(B).hand.len(), 2);
        }
        "Fierce Invocation" => {
            resolve!();
            let t = moved(&g, top, Battlefield);
            let x = if r["seq"] == 25481 { 2 } else { 1 };
            assert_eq!(plus(&g, t), x);
            stats!(t, 2 + x, 2 + x);
        }
        "Formless Nurturing" => {
            resolve!();
            let t = moved(&g, top, Battlefield);
            let x = if r["seq"] == 25481 { 2 } else { 1 };
            assert_eq!(plus(&g, t), x);
            stats!(t, 2 + x, 2 + x);
        }
        "Final Flourish" => {
            let mut t = g.clone();
            cast(&mut t, src, vec![Object(foe)]);
            assert_eq!(pt(&t, foe), (2, 2));
            c.kicked = true;
            c.sacrifice = vec![bot];
            hit!(foe);
            grave!(bot, foe);
        }
        "Finale of Devastation" => {
            mana(&mut g, db, A);
            c.x = 3;
            submit!();
            select!(corpse);
            moved(&g, corpse, Battlefield);
        }
        "Flash" => {
            let t = give!("Rumbling Baloth");
            submit!();
            advance(&mut g, None, |s| {
                matches!(
                    s.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::Optional,
                        ..
                    }
                )
            });
            let pre = g.clone();
            act(&mut g, Action::yes(false));
            pass(&mut g);
            field!(t, Hand);
            g = pre;
            act(&mut g, Action::yes(true));
            advance(&mut g, Some(Object(t)), |s| {
                matches!(
                    s.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::PayCost,
                        ..
                    }
                ) || quiet(s)
            });
            let id = moved(&g, t, Battlefield);
            let pre = g.clone();
            for pay in [false, true] {
                g = pre.clone();
                let ev = g.submit(A, Action::yes(pay)).unwrap();
                assert!(ev.iter().any(|e|matches!(e,mtg_engine::Event::UnlessCostPaid{player,cost,paid,..}if *player==A && *paid==pay && cost.mana.generic==0 && cost.mana.colored==[0,0,0,0,2])));
                assert_eq!(ev.iter().any(|e|matches!(e,mtg_engine::Event::Sacrificed{player,card}if *card==id&&*player==A)),!pay);
                pass(&mut g);
                if pay {
                    stats!(id, 4, 4);
                } else {
                    grave!(id);
                }
            }
        }
        "Flay" => {
            tap(&mut g, island);
            resolve!(Player(B));
            assert!(g.player(B).hand.is_empty());
        }
        "Flaying Tendrils" => {
            resolve!();
            exile!(bear, bot, rock, fly);
            stats!(foe, 2, 2);
            next(&mut g);
            stats!(foe, 4, 4);
        }
        "Flux" => {
            let a = give!("Shock");
            let b = g.player(B).hand[0];
            submit!();
            select!(a);
            grave!(a);
            draw!(2);
            assert_eq!(g.player(B).hand.len(), 2);
        }
        "Foolish Fate" => {
            hit!(foe);
            grave!(foe);
            life!(B, 40);
        }
        "Force Away" => {
            put_card!(A, "Rumbling Baloth", Battlefield);
            let d = g.player(A).library.len();
            hit!(foe);
            returned!(foe);
            assert_eq!(g.player(A).library.len(), d - 1);
            draw!(0);
        }
        "Force of Rage" => {
            resolve!();
            assert_eq!(tokens(&g, A).len(), 2);
            for i in tokens(&g, A) {
                stats!(i, 3, 1, Trample, Haste);
            }
            next(&mut g);
            assert_eq!(tokens(&g, A).len(), 2);
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "Force of Vigor" => {
            targeted!(rock, bot);
            grave!(rock, bot);
            field!(foe, Battlefield);
        }
        "Foreboding Fruit" => {
            for i in g.battlefield.clone() {
                if !subtype(&g, i, "Swamp") {
                    tap(&mut g, i);
                }
            }
            setup(&mut g, db, "Swamp", A, 3);
            resolve!(Player(A));
            draw!(2);
            life!(A, 38);
            assert!(tokens(&g, A).iter().any(|&i| subtype(&g, i, "Food")));
        }
        "Foreshadow" => {
            let t = *g.player(B).library.last().unwrap();
            let s = g.obj(t).card.name.clone();
            submit!(Player(B));
            named!(s);
            pass(&mut g);
            grave!(t);
            draw!(1);
            next(&mut g);
            draw!(2);
        }
        "Foundry Helix" => {
            c.sacrifice = vec![bot];
            resolve!(Player(B));
            grave!(bot);
            life!(B, 36);
            life!(A, 44);
        }
        "Fractalize" => {
            c.x = 3;
            hit!(bear);
            stats!(bear, 4, 4);
            assert!(subtype(&g, bear, "Fractal"));
            cleanup!();
        }
        "Free from Flesh" => {
            hit!(bear);
            stats!(bear, 4, 4);
            assert_eq!(
                g.obj(bear)
                    .counters
                    .iter()
                    .find(|(k, _)| format!("{k:?}").to_lowercase().contains("oil"))
                    .map(|(_, v)| *v),
                Some(2)
            );
            cleanup!();
        }
        "Fulminous Forte" => {
            mode!(1);
            hit!(foe);
            grave!(foe);
            field!(rock, Battlefield);
        }
        "Fungal Rebirth" => {
            dies!(rock);
            hit!(corpse);
            returned!(corpse);
            assert_eq!(tokens(&g, A).len(), 2);
        }
        "Gather the Pack" => {
            let t = put_card!(A, "Rumbling Baloth", Library);
            let d = g.player(A).library.len();
            submit!();
            select!(t);
            returned!(t);
            assert_eq!(g.player(A).library.len(), d - 5);
            assert_eq!(g.player(A).graveyard.len(), 7);
        }
        "Geistblast" => {
            hit!(fly);
            grave!(fly);
            let src = find_grave(&g, A, n);
            let spell = give!("Shock");
            act(&mut g, Action::cast(spell, vec![Player(B)]));
            let target = g.obj(spell).moved_to.unwrap();
            let a=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==[vec![Object(target)]])).expect("no grave activation");
            act(&mut g, a);
            exile!(src);
            advance(&mut g, None, |s| {
                matches!(
                    s.pending(),
                    Decision::PickTargets {
                        purpose: Purpose::NewTargets,
                        ..
                    }
                ) || quiet(s)
            });
            let ev = g
                .submit(
                    A,
                    Action::PickTargets {
                        targets: vec![Player(A)],
                    },
                )
                .unwrap();
            let copy = ev
                .iter()
                .find_map(|e| {
                    if let mtg_engine::Event::SpellCopied { player, card } = e {
                        assert_eq!(*player, A);
                        Some(*card)
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_ne!(copy, target);
            assert_eq!(g.obj(copy).card.name, "Shock");
            assert_eq!(g.stack.len(), 2);
            advance(&mut g, None, |s| {
                s.stack.len() == 1 && matches!(s.pending(), Decision::Priority { .. })
            });
            life!(A, 38);
            life!(B, 40);
            pass(&mut g);
            life!(A, 38);
            life!(B, 38);
            grave!(target);
        }
        "Eunuchs' Intrigues" => {
            resolve!(Player(B));
            attack(&mut g, &[bear], B);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert_eq!(
                [foe, fly, rock]
                    .into_iter()
                    .filter(|&i| g
                        .clone()
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: vec![(i, bear)]
                            }
                        )
                        .is_ok())
                    .count(),
                1
            );
        }
        "Goblin War Cry" => {
            resolve!(Player(B));
            attack(&mut g, &[bear], B);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert_eq!(
                [foe, fly, rock]
                    .into_iter()
                    .filter(|&i| g
                        .clone()
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: vec![(i, bear)]
                            }
                        )
                        .is_ok())
                    .count(),
                1
            );
        }
        "Grip of Phyresis" => {
            let t = put_card!(B, "Bonesplitter", Battlefield);
            submit!(Object(t));
            let mut ev = vec![];
            for _ in 0..18 {
                if quiet(&g) {
                    break;
                }
                let (p, a) = mtg_engine::scenario::default_answer(&g).unwrap();
                ev.extend(g.submit(p, a).unwrap());
            }
            assert!(quiet(&g));
            assert_eq!(g.obj(t).controller, A);
            let germ = ev
                .iter()
                .find_map(|e| {
                    if let mtg_engine::Event::Attached { card, to } = e {
                        assert_eq!(*card, t);
                        Some(*to)
                    } else {
                        None
                    }
                })
                .unwrap();
            assert!(ev
                .iter()
                .any(|e| matches!(e,mtg_engine::Event::TokenCreated{card,..}if *card==germ)));
            assert!(subtype(&g, germ, "Phyrexian"));
            assert!(subtype(&g, germ, "Germ"));
            assert!(ev
                .iter()
                .any(|e| matches!(e,mtg_engine::Event::Died{card}if *card==germ)));
            assert_eq!(g.obj(t).attached_to, None);
        }
        "Grow Old Together" => {
            let t = put_card!(A, "Runeclaw Bear", Library);
            put_card!(A, "Runeclaw Bear", Library);
            resolve!();
            draw!(2);
            let a = g.player(A).hand[0];
            stats_hand(&g, a, 3, 3);
        }
        "HULK SMASH!" => {
            mode!(1);
            hit!(bear, fly);
            grave!(fly);
            stats!(bear, 2, 2);
        }
        "Hate Mirage" => {
            targeted!(foe, fly);
            assert_eq!(tokens(&g, A).len(), 2);
            for i in tokens(&g, A) {
                assert!(kw(&g, i, Keyword::Haste));
            }
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "Hazardous Blast" => {
            resolve!();
            grave!(rock);
            field!(bot, Battlefield);
            attack(&mut g, &[bear], B);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
                    || quiet(s) && s.player(B).life < 40
            });
            assert!(g
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(foe, bear)]
                    }
                )
                .is_err());
            pass(&mut g);
        }
        "Hellion Eruption" => {
            resolve!();
            grave!(bear, bot);
            assert_eq!(tokens(&g, A).len(), 2);
            for i in tokens(&g, A) {
                stats!(i, 4, 4);
            }
        }
        "Here Comes a New Hero!" => {
            c.x = 3;
            resolve!(Player(A), Object(fly));
            draw!(3);
            one!(A, 2, 2, Flying);
        }
        "Infinite Diversity" => {
            submit!(Object(bolt));
            advance(&mut g, None, |s| {
                matches!(
                    s.pending(),
                    Decision::PickCards {
                        purpose: Purpose::CastCard,
                        ..
                    }
                )
            });
            let Decision::PickCards { options, .. } = g.pending() else {
                unreachable!()
            };
            act(
                &mut g,
                Action::PickCards {
                    cards: vec![options[0]],
                },
            );
            advance(&mut g, Some(Player(B)), quiet);
            exile!(bolt);
            life!(B, 36);
            let st = g.obj(src).moved_to.unwrap();
            exile!(st);
        }
        "Infinite Obliteration" => {
            let t = put_card!(B, "Runeclaw Bear", Hand);
            let u = copy_to!(B, t, Library);
            submit!(Player(B));
            named!("Runeclaw Bear");
            pass(&mut g);
            exile!(dead, t, u);
        }
        "Insatiable Appetite" => {
            hit!(bear);
            stats!(bear, 5, 5);
            cleanup!();
        }
        "Invigorate" => {
            hit!(bear);
            stats!(bear, 6, 6);
            cleanup!();
        }
        "Isildur's Fateful Strike" => {
            legend!();
            for _ in 0..5 {
                put_card!(B, "Island", Hand);
            }
            hit!(foe);
            grave!(foe);
            assert_eq!(g.player(B).hand.len(), 4);
            assert_eq!(g.player(B).exile.len(), 3);
        }
        "Journey of Discovery" => {
            mode!(0);
            let a = put_card!(A, "Forest", Library);
            let b = copy_to!(A, a, Library);
            submit!();
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickCards { .. })
            });
            act(&mut g, Action::PickCards { cards: vec![a, b] });
            pass(&mut g);
            returned!(a, b);
        }
        "Kamahl's Druidic Vow" => {
            legend!();
            c.x = 3;
            let t = put_card!(A, "Forest", Library);
            submit!();
            select!(t);
            moved(&g, t, Battlefield);
        }
        "Killing Wave" => {
            c.x = 2;
            submit!();
            for p in [A, A, B, B, B] {
                advance(&mut g, None, |s| {
                    matches!(
                        s.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::PayCost,
                            ..
                        }
                    ) || quiet(s)
                });
                let Decision::PickOptions {
                    player,
                    purpose: Purpose::PayCost,
                    ..
                } = g.pending()
                else {
                    panic!()
                };
                assert_eq!(player, p);
                act(
                    &mut g,
                    Action::PickOptions {
                        picks: vec![if p == A { 0 } else { 1 }],
                    },
                );
            }
            pass(&mut g);
            life!(A, 36);
            life!(B, 40);
            assert_eq!(units!(A), 2);
            assert_eq!(units!(B), 0);
        }
        "Landslide" => {
            let m = find(&g, A, "Mountain");
            submit!(Player(B));
            select!(m);
            grave!(m);
            life!(B, 39);
        }
        "Lat-Nam's Legacy" => {
            let a = give!("Memnite");
            submit!();
            select!(a);
            moved(&g, a, Library);
            draw!(0);
            next(&mut g);
            draw!(2);
        }
        "Lithomancer's Focus" => {
            hit!(bear);
            stats!(bear, 4, 4);
            cleanup!();
        }
        "Lost Legacy" => {
            extract!();
            assert_eq!(g.player(B).hand.len(), 3);
        }
        "Martial Coup" => {
            mana(&mut g, db, A);
            c.x = 5;
            resolve!();
            grave!(bear, bot, foe, fly, rock);
            assert_eq!(units!(A), 5);
            for i in tokens(&g, A) {
                stats!(i, 1, 1);
            }
        }
        "Martyr's Cry" => {
            let a = put_card!(A, "Elite Vanguard", Battlefield);
            let b = copy_to!(B, a, Battlefield);
            resolve!();
            exile!(a, b);
            draw!(1);
            assert_eq!(g.player(B).hand.len(), 3);
            field!(foe, Battlefield);
        }
        "Meeting of the Five" => {
            let t = put_card!(A, "Woolly Thoctar", Library);
            resolve!();
            assert_eq!(g.player(A).exile.len(), 10);
            let id = moved(&g, t, Exile);
            assert!(casting(&g, A, id));
        }
        "Memoricide" => {
            extract!();
            assert_eq!(g.player(B).hand.len(), 2);
        }
        "Michelangelo's Technique" => {
            let t = put_card!(A, "Wind Drake", Library);
            let d = g.player(A).library.len();
            submit!();
            select!(t);
            moved(&g, t, Battlefield);
            assert_eq!(g.player(A).library.len(), d - 1);
        }
        "Mind Funeral" => {
            for _ in 0..4 {
                put_card!(B, "Island", Library);
            }
            let d = g.player(B).library.len();
            resolve!(Player(B));
            assert_eq!(g.player(B).library.len(), d - 4);
            assert_eq!(g.player(B).graveyard.len(), 5);
        }
        "Mind Swords" => {
            let a = give!("Mountain");
            let b = give!("Island");
            resolve!();
            exile!(a, b);
            assert_eq!(g.player(B).exile.len(), 2);
        }
        "Mine Collapse" => {
            hit!(foe);
            grave!(foe);
        }
        "Monstrous Step" => {
            hit!(bear, foe);
            stats!(bear, 9, 9);
            attack(&mut g, &[bear], B);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            act(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(foe, bear)],
                },
            );
            next(&mut g);
            grave!(foe);
            stats!(bear, 2, 2);
        }
        "Morningtide's Light" => {
            targeted!(foe, bear);
            let t = moved(&g, foe, Exile);
            exile!(bear);
            advance(&mut g, None, |s| quiet(s) && s.obj(t).zone != Exile);
            let a = moved(&g, t, Battlefield);
            assert!(g.obj(a).tapped);
        }
        "Mycoid Resurrection" => {
            resolve!();
            let a = moved(&g, corpse, Battlefield);
            stats!(a, 3, 3);
        }
        "Necromantic Summons" => {
            copy_to!(A, bolt, Graveyard);
            hit!(dead);
            let a = moved(&g, dead, Battlefield);
            assert_eq!(g.obj(a).controller, A);
            stats!(a, 4, 4);
        }
        "Necromentia" => {
            extract!();
            one!(B, 2, 2);
        }
        "Nibelheim Aflame" => {
            hit!(bear);
            grave!(bot, fly, rock);
            stats!(bear, 2, 2);
            field!(foe, Battlefield);
            mana(&mut g, db, A);
            assert!(casting(&g, A, find_grave(&g, A, n)));
        }
        "Nightsnare" => {
            let t = put_card!(B, "Runeclaw Bear", Hand);
            submit!(Player(B));
            select!(t);
            grave!(t);
            assert_eq!(g.player(B).hand.len(), 2);
        }
        "Nissa's Triumph" => {
            let a = put_card!(A, "Forest", Library);
            let b = copy_to!(A, a, Library);
            submit!();
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickCards { .. })
            });
            act(&mut g, Action::PickCards { cards: vec![a, b] });
            pass(&mut g);
            returned!(a, b);
        }
        "Nourishing Shoal" => {
            c.x = 3;
            resolve!();
            life!(A, 43);
        }
        "Okiba Salvage" => {
            put_card!(A, "Glorious Anthem", Battlefield);
            hit!(corpse);
            let a = moved(&g, corpse, Battlefield);
            assert_eq!(plus(&g, a), 2);
        }
        "Open into Wonder" => {
            c.x = 1;
            hit!(bear);
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 38);
            draw!(1);
        }
        "Overpowering Attack" => {
            attack(&mut g, &[bear], B);
            ready!();
            assert!(g.obj(bear).tapped);
            let t = g.turn;
            resolve!();
            assert!(!g.obj(bear).tapped);
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 36);
            assert_eq!(t, g.turn);
        }
        "Own the Day" => {
            attack(&mut g, &[bear], B);
            ready!();
            assert!(g.obj(bear).tapped);
            let t = g.turn;
            resolve!();
            assert!(!g.obj(bear).tapped);
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 36);
            assert_eq!(t, g.turn);
        }
        "Past in Flames" => {
            mana(&mut g, db, A);
            resolve!();
            assert!(casting(&g, A, bolt));
            assert!(casting(&g, A, find_grave(&g, A, n)));
            next(&mut g);
            assert!(!casting(&g, A, bolt));
        }
        "Peel Out" => {
            resolve!();
            assert_eq!(tokens(&g, A).len(), 1);
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 40);
        }
        "Phosphorescent Feast" => {
            let a = give!("Rumbling Baloth");
            submit!();
            select!(a);
            life!(A, 44);
            field!(a, Hand);
        }
        "Phyrexian Purge" => {
            targeted!(fly, foe);
            life!(A, 34);
            grave!(fly, foe);
        }
        "Pitiless Carnage" => {
            submit!();
            select!(bot);
            grave!(bot);
            draw!(1);
        }
        "Plow Through Reito" => {
            let a = find(&g, A, "Plains");
            submit!(Object(bear));
            select!(a);
            returned!(a);
            stats!(bear, 3, 3);
            cleanup!();
        }
        "Ramosian Rally" => {
            resolve!();
            stats!(bear, 3, 3);
            stats!(bot, 2, 2);
            stats!(foe, 4, 4);
            cleanup!();
        }
        "Raphael's Technique" => {
            let a = give!("Shock");
            resolve!();
            grave!(a);
            draw!(7);
        }
        "Refreshing Rain" => {
            resolve!(Player(A));
            life!(A, 46);
        }
        "Reign of Terror" => {
            resolve!();
            grave!(bear, foe);
            life!(A, 36);
            field!(fly, Battlefield);
        }
        "Repulsive Mutation" => {
            let t = stack_b!();
            c.x = 2;
            resolve!(Object(bear), Object(t));
            grave!(t);
            stats!(bear, 4, 4);
            assert_eq!(plus(&g, bear), 2);
        }
        "Retraced Image" => {
            let a = give!("Runeclaw Bear");
            let b = give!("Lightning Bolt");
            submit!();
            advance(&mut g, None, |s| {
                matches!(
                    s.pending(),
                    Decision::PickCards {
                        purpose: Purpose::Reveal,
                        ..
                    }
                ) || quiet(s)
            });
            let pre = g.clone();
            for id in [a, b] {
                g = pre.clone();
                let ev = g.submit(A, Action::PickCards { cards: vec![id] }).unwrap();
                assert!(ev.iter().any(|e|matches!(e,mtg_engine::Event::Revealed{player,cards}if *player==A && cards==&[id])));
                pass(&mut g);
                if id == a {
                    moved(&g, a, Battlefield);
                } else {
                    field!(a, Hand);
                    field!(b, Hand);
                }
            }
        }
        "Return to Dust" => {
            hit!(bot, rock);
            exile!(bot, rock);
        }
        "Revelation of Power" => {
            buff!(bear);
            hit!(bear);
            stats!(bear, 5, 5, Flying, Lifelink);
            next(&mut g);
            stats!(bear, 3, 3);
        }
        "Reverent Silence" => {
            let t = put_card!(B, "Glorious Anthem", Battlefield);
            resolve!();
            grave!(t);
            stats!(foe, 4, 4);
        }
        "Rhystic Scrying" => {
            for id in g.battlefield.clone() {
                if g.obj(id).controller == A && g.obj(id).card.name == "Forest" {
                    tap(&mut g, id);
                }
            }
            resolve!();
            draw!(3);
        }
        "Riddles in the Dark" => {
            let d = g.player(A).library.len();
            resolve!();
            assert_eq!(g.player(A).library.len(), d - 4);
            assert_eq!(g.player(A).hand.len() + g.player(A).graveyard.len(), 7);
        }
        "Rite of Harmony" => {
            mana(&mut g, db, A);
            resolve!();
            let t = give!("Memnite");
            cast(&mut g, t, vec![]);
            draw!(1);
            assert!(casting(&g, A, find_grave(&g, A, n)));
        }
        "Rite of the Serpent" => {
            buff!(foe);
            hit!(foe);
            grave!(foe);
            one!(A, 1, 1);
        }
        "Kindred Denial" => {
            let t = stack_b!();
            put_card!(A, "Runeclaw Bear", Library);
            hit!(t);
            grave!(t);
            draw!(1);
        }
        "Rousing of Souls" => {
            let a = put_card!(A, "Runeclaw Bear", Library);
            let b = put_card!(B, "Runeclaw Bear", Library);
            resolve!();
            returned!(a, b);
            assert_eq!(tokens(&g, A).len(), 2);
            for t in tokens(&g, A) {
                if r["seq"] == 26049 {
                    stats!(t, 1, 1, Flying);
                } else {
                    stats!(t, 3, 3);
                }
            }
        }
        "Selvala's Charge" => {
            let a = put_card!(A, "Runeclaw Bear", Library);
            let b = put_card!(B, "Runeclaw Bear", Library);
            resolve!();
            returned!(a, b);
            assert_eq!(tokens(&g, A).len(), 2);
            for t in tokens(&g, A) {
                if r["seq"] == 26049 {
                    stats!(t, 1, 1, Flying);
                } else {
                    stats!(t, 3, 3);
                }
            }
        }
        "Run for Your Life" => {
            targeted!(bear, bot);
            stats!(bear, 2, 2, Haste);
            stats!(bot, 1, 1, Haste);
            attack(&mut g, &[bear, bot], B);
            ready!();
            life!(B, 37);
        }
        "Savage Alliance" => {
            mode!(1);
            hit!(fly);
            grave!(fly);
        }
        "Scarblade's Malice" => {
            hit!(bear);
            stats!(bear, 2, 2, Deathtouch, Lifelink);
            dies!(bear);
            one!(A, 2, 2);
        }
        "Searing Blood" => {
            hit!(fly);
            grave!(fly);
            life!(B, 37);
        }
        "See the Unwritten" => {
            let t = put_card!(A, "Wind Drake", Library);
            let d = g.player(A).library.len();
            submit!();
            select!(t);
            moved(&g, t, Battlefield);
            assert_eq!(g.player(A).library.len(), d - 8);
            assert_eq!(g.player(A).graveyard.len(), 10);
        }
        "Seed Spark" => {
            let base = g.clone();
            for colored in [false, true] {
                g = base.clone();
                for id in g.battlefield.clone() {
                    g.dev(DevOp::Tap {
                        card: id,
                        tapped: true,
                    })
                    .unwrap();
                }
                for color in [0, 0, 0, if colored { 4 } else { 0 }] {
                    g.dev(DevOp::Mana {
                        player: A,
                        colors: vec![color],
                        amount: 1,
                    })
                    .unwrap();
                }
                hit!(rock);
                grave!(rock);
                let ts = tokens(&g, A);
                assert_eq!(ts.len(), if colored { 2 } else { 0 });
                for x in ts {
                    stats!(x, 1, 1);
                    assert!(subtype(&g, x, "Saproling"));
                }
            }
        }
        "Seek New Knowledge" => {
            let a = give!("Mountain");
            submit!();
            select!(a);
            draw!(2);
            let t = moved(&g, a, Library);
            assert_eq!(g.player(A).library.first(), Some(&t));
        }
        "Settle the Score" => {
            hit!(foe);
            exile!(foe);
        }
        "Settle the Wilds" => {
            let d = g.battlefield.len();
            resolve!();
            assert_eq!(g.battlefield.len(), d + 1);
            assert!(g.obj(*g.battlefield.last().unwrap()).tapped);
        }
        "Shields Up!" => {
            hit!(bear);
            stats!(bear, 3, 3, Hexproof, Indestructible);
            next(&mut g);
            stats!(bear, 3, 3);
            assert!(!kw(&g, bear, Keyword::Indestructible));
        }
        "Shimmering Mirage" => {
            submit!(Object(land));
            type_choice(&mut g, "Island");
            pass(&mut g);
            draw!(1);
            assert!(subtype(&g, land, "Island"));
            next(&mut g);
            assert!(subtype(&g, land, "Forest"));
        }
        "Silence the Believers" => {
            mana(&mut g, db, A);
            targeted!(foe, fly);
            exile!(foe, fly);
        }
        "Slaughter Games" => {
            extract!();
        }
        "Stain the Mind" => {
            extract!();
        }
        "Slight Malfunction" => {
            mode!(0);
            hit!(rock);
            grave!(rock);
        }
        "Snag" => {
            resolve!();
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 40);
        }
        "Snuff Out" => {
            hit!(foe);
            grave!(foe);
        }
        "Sorceress's Schemes" => {
            setup(&mut g, db, "Mountain", A, 6);
            hit!(bolt);
            returned!(bolt);
            copy_to!(A, bolt, Graveyard);
            assert!(casting(&g, A, find_grave(&g, A, n)));
        }
        "Soul Shatter" => {
            resolve!();
            grave!(foe);
            field!(fly, Battlefield);
            field!(rock, Battlefield);
        }
        "Soul Summons" => {
            resolve!();
            let a = moved(&g, top, Battlefield);
            stats!(a, 2, 2);
        }
        "Spinning Darkness" => {
            hit!(fly);
            grave!(fly);
            life!(A, 43);
        }
        "Split the Party" => {
            resolve!(Player(B));
            assert_eq!(units!(B), 1);
            assert_eq!(g.player(B).hand.len(), 4);
        }
        "Spoils of the Vault" => {
            let t = put_card!(A, "Rumbling Baloth", Library);
            let a = put_card!(A, "Forest", Library);
            submit!();
            named!("Rumbling Baloth");
            pass(&mut g);
            returned!(t);
            exile!(a);
        }
        "Statute of Denial" => {
            let t = stack_b!();
            put_card!(A, "Wind Drake", Battlefield);
            let d = g.player(A).library.len();
            hit!(t);
            grave!(t);
            draw!(0);
            assert_eq!(g.player(A).library.len(), d - 1);
        }
        "Steal the Show" => {
            mode!(1);
            hit!(rock);
            grave!(rock);
        }
        "Steam Augury" => {
            let d = g.player(A).library.len();
            resolve!();
            assert_eq!(g.player(A).library.len(), d - 5);
            assert_eq!(g.player(A).hand.len() + g.player(A).graveyard.len(), 8);
        }
        "Stray from History" => {
            mode!(0);
            let a = copy_to!(A, corpse, Graveyard);
            targeted!(corpse, a);
            returned!(corpse, a);
        }
        "Submerge" => {
            hit!(foe);
            let t = moved(&g, foe, Library);
            assert_eq!(g.player(B).library.last(), Some(&t));
        }
        "Summer Bloom" => {
            resolve!();
            for _ in 0..4 {
                let a = give!("Forest");
                play(&mut g, a);
                moved(&g, a, Battlefield);
            }
            let a = give!("Forest");
            assert!(!g
                .legal_actions_of_card(A, a)
                .iter()
                .any(|m| matches!(m, Action::PlayLand { .. })));
        }
        "Superior Numbers" => {
            for _ in 0..4 {
                copy_to!(A, bot, Battlefield);
            }
            resolve!(Player(B), Object(fly));
            grave!(fly);
        }
        "Suppress" => {
            resolve!(Player(B));
            assert_eq!(g.player(B).exile.len(), 2);
            assert!(g.player(B).hand.is_empty());
            next(&mut g);
            next(&mut g);
            assert!(g.player(B).exile.is_empty());
        }
        "Sweep Away" => {
            hit!(foe);
            returned!(foe);
        }
        "Tales of the Ancestors" => {
            resolve!();
            draw!(2);
            assert_eq!(g.player(B).hand.len(), 2);
        }
        "Tear Asunder" => {
            c.kicked = true;
            c.targets = vec![vec![], vec![Object(foe)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            pass(&mut g);
            exile!(foe);
        }
        "Telemin Performance" => {
            let t = put_card!(B, "Wind Drake", Library);
            let h = put_card!(B, "Island", Library);
            resolve!(Player(B));
            let i = moved(&g, t, Battlefield);
            assert_eq!(g.obj(i).controller, A);
            grave!(h);
        }
        "Tend the Sprigs" => {
            let t = put_card!(A, "Forest", Library);
            submit!();
            select!(t);
            let a = moved(&g, t, Battlefield);
            assert!(g.obj(a).tapped);
            one!(A, 3, 4, Reach);
        }
        "The Destruction of Praxis" => {
            put_card!(A, "Wastes", Battlefield);
            resolve!();
            grave!(bear, bot, fly, rock, foe);
            assert_eq!(tokens(&g, A).len(), 2);
        }
        "The Five Doctors" => {
            let a = put_card!(A, "Changeling Outcast", Graveyard);
            submit!();
            select!(a);
            returned!(a);
        }
        "Theoretical Duplication" => {
            next(&mut g);
            mana(&mut g, db, A);
            let a = put_card!(B, "Memnite", Hand);
            act(&mut g, Action::cast(a, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            resolve!();
            one!(A, 1, 1);
        }
        "Thing Swing" => {
            hit!(bear, foe);
            grave!(foe);
            stats!(bear, 2, 2);
        }
        "Thought Hemorrhage" => {
            extract!();
            life!(B, 37);
        }
        "Throw from the Saddle" => {
            hit!(bear, fly);
            grave!(fly);
            stats!(bear, 3, 3);
            cleanup!();
        }
        "Time Lord Regeneration" => {
            let t = put_card!(A, "Universal Automaton", Battlefield);
            let v = put_card!(A, "Universal Automaton", Library);
            hit!(t);
            dies!(t);
            moved(&g, v, Battlefield);
        }
        "Touch of Invisibility" => {
            hit!(bear);
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 38);
            draw!(if r["seq"] == 26306 { 1 } else { 0 });
        }
        "Trailblazer" => {
            hit!(bear);
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 38);
            draw!(if r["seq"] == 26306 { 1 } else { 0 });
        }
        "Veil of Secrecy" => {
            hit!(bear);
            attack(&mut g, &[bear], B);
            ready!();
            life!(B, 38);
            draw!(if r["seq"] == 26306 { 1 } else { 0 });
        }
        "Traverse Valley" => {
            let t = put_card!(A, "Command Tower", Library);
            resolve!();
            returned!(t);
        }
        "Treetop Defense" => {
            attack(&mut g, &[foe], A);
            resolve!();
            stats!(bear, 2, 2, Reach);
            next(&mut g);
            assert!(!kw(&g, bear, Keyword::Reach));
        }
        "Triton Tactics" => {
            tap(&mut g, bear);
            tap(&mut g, bot);
            targeted!(bear, bot);
            stats!(bear, 2, 5);
            stats!(bot, 1, 4);
            assert!(!g.obj(bear).tapped && !g.obj(bot).tapped);
            cleanup!();
        }
        "Turn into a Pumpkin" => {
            let base = g.clone();
            for blue in [2, 3] {
                g = base.clone();
                for id in g.battlefield.clone() {
                    if g.obj(id).controller == A && !g.is_creature(id) {
                        g.dev(DevOp::Tap {
                            card: id,
                            tapped: true,
                        })
                        .unwrap();
                    }
                }
                for (color, n) in [(1, blue), (5, 4 - blue)] {
                    g.dev(DevOp::Mana {
                        player: A,
                        colors: vec![color],
                        amount: n,
                    })
                    .unwrap();
                }
                hit!(foe);
                returned!(foe);
                draw!(1);
                let ts = tokens(&g, A);
                assert_eq!(ts.len(), usize::from(blue == 3));
                for t in ts {
                    assert!(subtype(&g, t, "Food"));
                    assert!(g
                        .characteristics(t)
                        .types
                        .has(mtg_engine::card::CardType::Artifact));
                }
            }
        }
        "Twisted Reflection" => {
            mode!(0);
            hit!(foe);
            stats!(foe, -2, 4);
            next(&mut g);
            stats!(foe, 4, 4);
        }
        "Ultimate Magic: Holy" => {
            resolve!();
            for id in [bear, bot, land] {
                assert!(kw(&g, id, Keyword::Indestructible));
            }
            next(&mut g);
            assert!(!kw(&g, bear, Keyword::Indestructible));
        }
        "Unmoored Ego" => {
            extract!();
            assert_eq!(g.player(B).hand.len(), 3);
        }
        "Urborg Repossession" => {
            c.targets = vec![vec![Object(corpse)], vec![]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            pass(&mut g);
            returned!(corpse);
            life!(A, 42);
        }
        "Verdant Rejuvenation" => {
            let d = units!(A);
            resolve!();
            assert_eq!(units!(A), d + 2);
        }
        "Vindictive Triumph" => {
            hit!(fly);
            let z = g.obj(fly).moved_to.unwrap();
            let a = moved(&g, z, Battlefield);
            assert_eq!(g.obj(a).controller, A);
            assert!(g.obj(a).tapped);
            next(&mut g);
            exile!(a);
        }
        "Visions of Ruin" => {
            resolve!();
            grave!(rock);
            assert_eq!(tokens(&g, A).len(), 1);
            assert!(subtype(&g, tokens(&g, A)[0], "Treasure"));
        }
        "Void" => {
            let a = put_card!(B, "Runeclaw Bear", Hand);
            submit!(Player(B));
            choose_n!(2);
            pass(&mut g);
            grave!(a, bear);
            field!(foe, Battlefield);
        }
        "Waiting in the Weeds" => {
            put_card!(A, "Forest", Battlefield);
            put_card!(B, "Forest", Battlefield);
            resolve!();
            for p in [A, B] {
                assert_eq!(
                    tokens(&g, p).len(),
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).controller == p
                            && subtype(&g, i, "Forest")
                            && !g.obj(i).tapped)
                        .count()
                );
            }
        }
        "Warriors' Lesson" => {
            targeted!(bear, bot);
            attack(&mut g, &[bear, bot], B);
            ready!();
            draw!(2);
            life!(B, 37);
        }
        "White Sun's Twilight" => {
            mana(&mut g, db, A);
            c.x = 5;
            resolve!();
            life!(A, 45);
            grave!(bear, bot, foe, fly, rock);
            assert_eq!(tokens(&g, A).len(), 5);
        }
        "Wild Endeavor" => {
            let d = g.battlefield.len();
            submit!();
            advance(&mut g, None, |s| {
                matches!(
                    s.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::DiceResult,
                        ..
                    }
                )
            });
            let Decision::PickOptions { options, .. } = g.pending() else {
                unreachable!()
            };
            let [Opt::Mode(x), Opt::Mode(y)] = options[..] else {
                unreachable!()
            };
            act(&mut g, Action::PickOptions { picks: vec![0] });
            searched!();
            assert_eq!(tokens(&g, A).len(), x as usize);
            assert_eq!(g.battlefield.len(), d + x as usize + y as usize);
        }
        "Withdraw" => {
            tap(&mut g, island);
            hit!(foe, fly);
            returned!(foe, fly);
        }
        "Woodland Investigation" => {
            let t = put_card!(A, "Forest", Library);
            submit!();
            select!(t);
            let a = moved(&g, t, Hand);
            assert!(subtype(&g, a, "Clue"));
        }
        "Ashuza's Breath" => {
            resolve!();
            let hits = [bear, bot, foe, rock, fly]
                .into_iter()
                .filter(|&i| g.obj(i).zone != Battlefield || g.obj(i).damage > 0)
                .count();
            assert!(hits > 0);
            field!(foe, Battlefield);
            assert!(g.obj(foe).damage <= 2);
        }
        "Aura Graft" => {
            let a = give!("Holy Strength");
            cast(&mut g, a, vec![Object(bear)]);
            let t = find(&g, A, "Holy Strength");
            submit!(Object(t));
            select!(foe);
            assert_eq!(g.obj(t).attached_to, Some(foe));
            stats!(foe, 5, 6);
        }
        "Bane's Contingency" => {
            next(&mut g);
            setup(&mut g, db, "Island", B, 3);
            let id = put_card!(B, "Wind Drake", Hand);
            act(&mut g, Action::cast(id, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            let t = g.obj(id).moved_to.unwrap();
            if n == "Katara's Reversal" {
                tap(&mut g, bear);
                resolve!(Object(t), Object(bear));
                assert!(!g.obj(bear).tapped);
            } else {
                hit!(t);
            }
            grave!(t);
        }
        "Jace's Defeat" => {
            next(&mut g);
            setup(&mut g, db, "Island", B, 3);
            let id = put_card!(B, "Wind Drake", Hand);
            act(&mut g, Action::cast(id, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            let t = g.obj(id).moved_to.unwrap();
            if n == "Katara's Reversal" {
                tap(&mut g, bear);
                resolve!(Object(t), Object(bear));
                assert!(!g.obj(bear).tapped);
            } else {
                hit!(t);
            }
            grave!(t);
        }
        "Katara's Reversal" => {
            next(&mut g);
            setup(&mut g, db, "Island", B, 3);
            let id = put_card!(B, "Wind Drake", Hand);
            act(&mut g, Action::cast(id, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            let t = g.obj(id).moved_to.unwrap();
            if n == "Katara's Reversal" {
                tap(&mut g, bear);
                resolve!(Object(t), Object(bear));
                assert!(!g.obj(bear).tapped);
            } else {
                hit!(t);
            }
            grave!(t);
        }
        "Bounty of the Hunt" => {
            let base = g.clone();
            hit!(bear);
            stats!(bear, 5, 5);
            cleanup!();
            g = base;
            g.dev(DevOp::Counters {
                card: bear,
                kind: CounterKind::P1P1,
                delta: 1,
            })
            .unwrap();
            let pitch = give!("Runeclaw Bear");
            c.alt = Some(mtg_engine::decision::AltCast::Static(0));
            c.cost_picks = vec![vec![pitch]];
            c.targets = vec![vec![Object(bear), Object(foe)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::Allocate { .. }) || quiet(s)
            });
            act(
                &mut g,
                Action::Allocate {
                    amounts: vec![2, 1],
                },
            );
            pass(&mut g);
            exile!(pitch);
            stats!(bear, 5, 5);
            stats!(foe, 5, 5);
            next(&mut g);
            stats!(bear, 3, 3);
            stats!(foe, 4, 4);
        }
        "Call the Crash" => {
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
                mtgb_sa::catalog_db(&[]),
            )));
            resolve!();
            assert_eq!(count(&g, A, "Siege Rhino"), 2);
            life!(B, 34);
            life!(A, 46);
        }
        "Commando Raid" => {
            hit!(bear);
            attack(&mut g, &[bear], B);
            advance(&mut g, Some(Object(fly)), |s| {
                quiet(s) && s.step == Step::Main2
            });
            life!(B, 38);
            grave!(fly);
        }
        "Contagion" => {
            hit!(bear);
            grave!(bear);
        }
        "Cranial Extraction" => {
            extract!();
        }
        "Crossover Collaboration" => {
            let base = g.clone();
            for team in [false, true] {
                g = base.clone();
                if team {
                    c.optional_costs = vec![0];
                    c.tap = vec![bear];
                }
                let t = put_card!(A, "Memnite", Library);
                resolve!();
                assert_eq!(g.player(A).exile.len(), 2);
                assert!(casting(&g, A, moved(&g, t, Exile)));
                assert_eq!(g.obj(bear).tapped, team);
                let ts = tokens(&g, A);
                assert_eq!(ts.len(), usize::from(team));
                for t in ts {
                    assert!(subtype(&g, t, "Treasure"));
                    assert!(g
                        .characteristics(t)
                        .types
                        .has(mtg_engine::card::CardType::Artifact));
                }
            }
        }
        "Dispossess" => {
            let t = put_card!(B, "Memnite", Hand);
            submit!(Player(B));
            named!("Memnite");
            select!(t);
            exile!(t);
        }
        "Doomsday Confluence" => {
            c.x = 2;
            mode!(1, 1);
            resolve!();
            assert_eq!(tokens(&g, A).len(), 2);
            for i in tokens(&g, A) {
                stats!(i, 3, 3, Menace);
            }
        }
        "Dread Charge" => {
            let a = put_card!(A, "Walking Corpse", Battlefield);
            resolve!();
            attack(&mut g, &[a], B);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
                    || quiet(s) && s.step == Step::Main2
            });
            if g.step != Step::Main2 {
                assert!(g
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(foe, a)]
                        }
                    )
                    .is_err());
                ready!();
            }
            life!(B, 38);
        }
        "Earth Rumble" => {
            hit!(land);
            assert_eq!(plus(&g, land), 2);
            stats!(land, 2, 2, Haste);
        }
        "Earth's Mightiest Heroes" => {
            let a = put_card!(A, "Wind Drake", Library);
            submit!();
            select!(a);
            moved(&g, a, Battlefield);
            assert_eq!(g.player(A).graveyard.len(), 10);
        }
        "Fighting Chance" => {
            attack(&mut g, &[bear], B);
            block!(foe, bear);
            submit!();
            let base = g.clone();
            let mut results = [false; 2];
            for seed in 0..16 {
                g = base.clone();
                g.rng = mtg_engine::rng::Rng::new(seed);
                let mut ev = vec![];
                for _ in 0..18 {
                    if quiet(&g) {
                        break;
                    }
                    let (p, a) = mtg_engine::scenario::default_answer(&g).unwrap();
                    ev.extend(g.submit(p, a).unwrap());
                }
                assert!(quiet(&g));
                let win = ev
                    .iter()
                    .find_map(|e| {
                        if let mtg_engine::Event::CoinFlipped { player, won, .. } = e {
                            assert_eq!(*player, A);
                            Some(*won)
                        } else {
                            None
                        }
                    })
                    .unwrap();
                results[usize::from(win)] = true;
                advance(&mut g, None, |s| quiet(s) && s.step == Step::EndCombat);
                if win {
                    field!(bear, Battlefield);
                    assert_eq!(g.obj(bear).damage, 0);
                } else {
                    grave!(bear);
                }
                assert_eq!(g.obj(foe).damage, 2);
                if results == [true, true] {
                    break;
                }
            }
            assert_eq!(results, [true, true]);
        }
        "For the Common Good" => {
            let s = give!("Raise the Alarm");
            mana(&mut g, db, A);
            cast(&mut g, s, vec![]);
            let i = tokens(&g, A)[0];
            c.x = 2;
            hit!(i);
            assert_eq!(tokens(&g, A).len(), 4);
            life!(A, 44);
            for t in tokens(&g, A) {
                assert!(kw(&g, t, Keyword::Indestructible));
            }
        }
        "Gaea's Will" => {
            let v = put_card!(A, "Forest", Graveyard);
            let a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            act(&mut g, a);
            pass(&mut g);
            exile!(src);
            for _ in 0..7 {
                next(&mut g);
                assert!(!casting(&g, A, bolt));
            }
            advance(&mut g, None, |s| s.cast_window().is_some());
            accept_cast(&mut g);
            advance(&mut g, None, |s| quiet(s) && s.step == Step::Main1);
            assert!(casting(&g, A, v));
            play(&mut g, v);
            moved(&g, v, Battlefield);
            assert!(casting(&g, A, bolt));
            let mut a = g
                .legal_actions_of_card(A, bolt)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            if let Action::Cast { choices, .. } = &mut a {
                choices.targets = vec![vec![Player(B)]];
            }
            act(&mut g, a);
            pass(&mut g);
            life!(B, 38);
            let current = g.obj(bolt).moved_to.unwrap();
            exile!(current);
            assert!(casting(&g, A, corpse));
            next(&mut g);
            next(&mut g);
            assert!(!casting(&g, A, corpse));
        }
        "Gideon's Triumph" => {
            next(&mut g);
            attack(&mut g, &[foe], A);
            resolve!(Player(B));
            grave!(foe);
        }
        "Glorious End" => {
            let t = g.turn;
            submit!();
            advance(&mut g, None, |s| s.turn > t && quiet(s));
            assert_eq!(g.active, B);
            assert!(g.player(A).exile.iter().any(|&i| g.obj(i).card.name == n));
        }
        "Glyph of Destruction" => {
            let wall = put_card!(A, "Wall of Wood", Battlefield);
            next(&mut g);
            attack(&mut g, &[foe], A);
            block!(wall, foe);
            hit!(wall);
            if n == "Glyph of Destruction" {
                stats!(wall, 10, 3);
                ready!();
                grave!(foe);
                field!(wall, Battlefield);
                next(&mut g);
                grave!(wall);
            } else {
                ready!();
                grave!(wall);
                life!(A, 44);
            }
        }
        "Glyph of Life" => {
            let wall = put_card!(A, "Wall of Wood", Battlefield);
            next(&mut g);
            attack(&mut g, &[foe], A);
            block!(wall, foe);
            hit!(wall);
            if n == "Glyph of Destruction" {
                stats!(wall, 10, 3);
                ready!();
                grave!(foe);
                field!(wall, Battlefield);
                next(&mut g);
                grave!(wall);
            } else {
                ready!();
                grave!(wall);
                life!(A, 44);
            }
        }
        "Leeches" => {
            let base = g.clone();
            for n in [0, 3] {
                g = base.clone();
                let poison = CounterKind::Named("POISON".into());
                g.dev(DevOp::PlayerCounters {
                    player: A,
                    kind: poison.clone(),
                    delta: 1,
                })
                .unwrap();
                if n > 0 {
                    g.dev(DevOp::PlayerCounters {
                        player: B,
                        kind: poison.clone(),
                        delta: n,
                    })
                    .unwrap();
                }
                assert_eq!(g.player_counter(B, &poison), n);
                resolve!(Player(B));
                assert_eq!(g.player_counter(B, &poison), 0);
                assert_eq!(g.player_counter(A, &poison), 1);
                life!(A, 40);
                life!(B, 40 - n);
            }
        }
        "Reverent Mantra" => {
            resolve!();
            assert!(g
                .card_view(bear)
                .keywords
                .iter()
                .any(|k| format!("{k:?}").contains("Protection")));
        }
        "Reverse Damage" => {
            let t = give!("Shock");
            act(&mut g, Action::cast(t, vec![Player(A)]));
            let a = g.obj(t).moved_to.unwrap();
            submit!();
            select!(a);
            life!(A, 42);
        }
        "Samite Ministration" => {
            let t = give!("Shock");
            act(&mut g, Action::cast(t, vec![Player(A)]));
            let a = g.obj(t).moved_to.unwrap();
            submit!();
            select!(a);
            life!(A, 42);
        }
        "Sivvi's Ruse" => {
            mana(&mut g, db, A);
            resolve!();
            shock(&mut g, db, bear);
            field!(bear, Battlefield);
            assert_eq!(g.obj(bear).damage, 0);
        }
        "Time and Tide" => {
            let t = put_card!(A, "Breezekeeper", Battlefield);
            resolve!();
            assert!(g.is_phased_out(t));
            assert!(!g.is_phased_out(bear));
        }
        _ => panic!("missing spell {n}"),
    }
}
