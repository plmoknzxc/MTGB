include!("aurora_spell_common.rs");
use mtg_engine::decision::Opt;
#[path = "derived211.rs"]
mod derived211;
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
pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let n = r["name"].as_str().unwrap();
    match n {
        "Follow the Tracks" => return derived211::gates(g),
        "Who's That Praetor?" => return derived211::praetors(g,db),
        "Mysterious Confluence" => return derived211::confluences(g),
        "Work a Double" => return derived211::contraptions(g,db),
        "Blast from the Past" => return derived211::blast(g,db),
        _ => {}
    }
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
    match n {
        "Awaken the Erstwhile" => {
            let spare=copy_to!(A,bear,Hand);
            let theirs=g.player(B).hand.clone();
            resolve!();
            grave!(spare);
            for id in theirs {grave!(id);}
            for (p,k) in [(A,1),(B,2)] {
                assert!(g.player(p).hand.is_empty());
                let made=tokens(&g,p);
                assert_eq!(made.len(),k);
                for x in made {stats!(x,2,2);assert!(subtype(&g,x,"Zombie"));}
            }
        }
        "Oversimplify" => {
            resolve!();
            exile!(bear,bot,foe,rock,fly);
            for (p,k) in [(A,3),(B,7)] {
                let made=tokens(&g,p);
                assert_eq!(made.len(),1);
                let x=made[0];
                assert!(subtype(&g,x,"Fractal"));
                assert_eq!(plus(&g,x),k);
                stats!(x,k,k);
            }
        }
        "March of Souls" => {
            resolve!();
            grave!(bear,bot,foe,rock,fly);
            for (p,k) in [(A,2),(B,3)] {
                let made=tokens(&g,p);
                assert_eq!(made.len(),k);
                for x in made {stats!(x,1,1,Flying);assert!(subtype(&g,x,"Spirit"));}
            }
        }
        "Hour of Need" => {
            let before=g.battlefield.iter().filter(|&&id|g.obj(id).tapped).count();
            targeted!(bear,rock);
            exile!(bear,rock);
            field!(foe,Battlefield);
            for p in [A,B] {
                let made=tokens(&g,p);
                assert_eq!(made.len(),1);
                let x=made[0];
                stats!(x,4,4,Flying);
                assert!(subtype(&g,x,"Sphinx"));
            }
            assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).tapped).count(),before+5);
        }
        "Sorcerous Sight" => {
            let hand = g.player(B).hand.clone();
            submit!(Player(B));
            let mut seen = Vec::new();
            for _ in 0..8 {
                if quiet(&g) {
                    break;
                }
                let who = g.pending().player().unwrap();
                for e in g.submit(who, Action::Pass).unwrap() {
                    match e {
                        mtg_engine::Event::LookedAtHand {
                            viewer,
                            player,
                            cards,
                        } => seen.push((viewer, player, cards)),
                        mtg_engine::Event::Revealed { .. } => panic!("hand revealed publicly"),
                        _ => {}
                    }
                }
            }
            assert!(quiet(&g));
            assert_eq!(seen, vec![(A, B, hand.clone())]);
            draw!(1);
            returned!(top);
            assert_eq!(g.player(B).hand, hand);
        }
        "Abuelo's Awakening" => {
            let k = copy_to!(A, bot, Graveyard);
            c.x = 2;
            hit!(k);
            let x = moved(&g, k, Battlefield);
            stats!(x, 3, 3, Flying);
            assert_eq!(plus(&g, x), 2);
            assert!(subtype(&g, x, "Spirit"));
        }
        "Abuna's Chant" => {
            c.modes = vec![0];
            resolve!();
            life!(A, 45);
        }
        "Active Volcano" => {
            let mut alt = g.clone();
            c.modes = vec![1];
            hit!(island);
            returned!(island);
            c.modes = vec![0];
            c.targets = vec![vec![Object(fly)]];
            act(
                &mut alt,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            pass(&mut alt);
            moved(&alt, fly, Graveyard);
        }
        "Aetherspouts" => {
            next(&mut g);
            attack(&mut g, &[foe, fly], A);
            resolve!();
            moved(&g, foe, Library);
            moved(&g, fly, Library);
            field!(rock, Battlefield);
        }
        "Airbending Lesson" => {
            hit!(bear);
            let v = moved(&g, bear, Exile);
            mana(&mut g, db, A);
            assert!(casting(&g, A, v));
            play(&mut g, v);
            find(&g, A, "Runeclaw Bear");
        }
        "All Is Dust" => {
            resolve!();
            grave!(bear, foe, fly);
            field!(bot, Battlefield);
            field!(rock, Battlefield);
        }
        "Allure of the Unknown" => {
            resolve!();
            draw!(5);
            assert!(g.player(A).library.len() <= 19);
        }
        "Ancient Vendetta" => {
            submit!(Player(B));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::NameCard { .. }) || quiet(g)
            });
            act(
                &mut g,
                Action::NameCard {
                    name: "Runeclaw Bear".into(),
                },
            );
            advance(&mut g, Some(Object(dead)), quiet);
            exile!(dead);
        }
        "Another Round" => {
            c.x = 0;
            submit!();
            advance(&mut g, Some(Object(bear)), quiet);
            let ex = g.obj(bear).moved_to.unwrap();
            moved(&g, ex, Battlefield);
        }
        "Armed and Armored" => {
            let v = put_card!(A, "Renegade Freighter", Battlefield);
            assert!(!g.is_creature(v));
            resolve!();
            assert!(g.is_creature(v));
            next(&mut g);
            assert!(!g.is_creature(v));
        }
        "Arwen's Gift" => {
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(),Decision::Arrange{purpose:Purpose::Scry,ref cards,..} if cards.len()==2)
                    || quiet(g)
            });
            assert!(!quiet(&g));
            pass(&mut g);
            draw!(2);
        }
        "Assault on Osgiliath" => {
            c.x = 3;
            resolve!();
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            stats!(ts[0], 3, 3, DoubleStrike, Haste);
            assert!(subtype(&g, ts[0], "Orc"));
        }
        "Aura Finesse" => {
            let x = put_card!(A, "Pacifism", Hand);
            cast(&mut g, x, vec![Object(foe)]);
            let aura = find(&g, A, "Pacifism");
            assert_eq!(g.obj(aura).attached_to, Some(foe));
            hit!(aura, bear);
            assert_eq!(g.obj(aura).attached_to, Some(bear));
            draw!(1);
        }
        "Avacyn's Judgment" => {
            hit!(foe);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Aven Warcraft" => {
            resolve!();
            stats!(bear, 2, 4);
            stats!(bot, 1, 3);
            stats!(foe, 4, 4);
        }
        "Awakening of Vitu-Ghazi" => {
            hit!(land);
            stats!(land, 9, 9, Haste);
            assert_eq!(plus(&g, land), 9);
            assert!(subtype(&g, land, "Elemental"));
        }
        "Back for Seconds" => {
            let other = copy_to!(A, bear, Graveyard);
            targeted!(corpse, other);
            returned!(corpse, other);
            draw!(2);
        }
        "Baki's Curse" => {
            let x = put_card!(A, "Pacifism", Hand);
            cast(&mut g, x, vec![Object(foe)]);
            resolve!();
            assert_eq!(g.obj(foe).damage, 2);
            assert_eq!(g.obj(fly).damage, 0);
        }
        "Banefire" => {
            c.x = 5;
            submit!(Player(B));
            assert!(g.spell_uncounterable(g.obj(src).moved_to.unwrap()));
            pass(&mut g);
            life!(B, 35);
        }
        "Barreling Attack" => {
            hit!(bear);
            stats!(bear, 2, 2, Trample);
            attack(&mut g, &[bear], B);
            block!(foe, bear);
            stats!(bear, 3, 3, Trample);
        }
        "Barrin's Unmaking" => {
            setup(&mut g, db, "Runeclaw Bear", A, 2);
            hit!(foe);
            returned!(foe);
        }
        "Beacon Bolt" => {
            copy_to!(A, bolt, Exile);
            hit!(foe);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Become the Avalanche" => {
            let big = copy_to!(A, foe, Battlefield);
            resolve!();
            draw!(1);
            stats!(big, 5, 5);
            stats!(bear, 3, 3);
        }
        "Beseech the Mirror" => {
            submit!();
            advance(&mut g, Some(Object(top)), quiet);
            draw!(1);
            assert_eq!(g.player(A).library.len(), 24);
        }
        "Biosynthic Burst" => {
            tap(&mut g, bear);
            hit!(bear);
            stats!(bear, 3, 3, Reach, Trample, Indestructible);
            assert!(!g.obj(bear).tapped);
        }
        "Black Hole" => {
            c.targets = vec![vec![Object(foe)], vec![]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            pass(&mut g);
            grave!(foe);
        }
        "Black Sun's Twilight" => {
            c.x = 5;
            submit!(Object(foe));
            advance(&mut g, Some(Object(corpse)), quiet);
            grave!(foe);
            let zombie = find(&g, A, "Walking Corpse");
            assert!(g.obj(zombie).tapped);
        }
        "Blessed Alliance" => {
            c.modes = vec![0];
            resolve!(Player(B));
            life!(B, 44);
        }
        "Blood Oath" => {
            submit!(Player(B));
            type_choice(&mut g, "Land");
            pass(&mut g);
            life!(B, 34);
        }
        "Blood Tribute" => {
            resolve!(Player(B));
            life!(B, 20);
        }
        "Blot Out" => {
            resolve!(Player(B));
            exile!(foe);
            field!(rock, Battlefield);
            field!(fly, Battlefield);
        }
        "Book Burning" => {
            resolve!(Player(B));
            if g.player(B).graveyard.len() == 7 {
                assert_eq!(g.player(B).library.len(), 19);
            } else {
                assert!(g.player(A).life == 34 || g.player(B).life == 34);
            }
        }
        "Break Out" => {
            let k = copy_to!(A, bear, Library);
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            assert_eq!(count(&g, A, "Runeclaw Bear"), 2);
            let x = *g
                .battlefield
                .iter()
                .find(|&&x| x != bear && g.obj(x).card.name == "Runeclaw Bear")
                .unwrap();
            stats!(x, 2, 2, Haste);
        }
        "Break the Ice" => {
            let v = put_card!(B, "Wastes", Battlefield);
            hit!(v);
            grave!(v);
            field!(island, Battlefield);
        }
        "Breakthrough" => {
            c.x = 2;
            resolve!();
            draw!(2);
            assert_eq!(g.player(A).graveyard.len(), 5);
        }
        "Brokers Confluence" => {
            c.modes = vec![1, 1, 1];
            hit!(fly, foe, rock);
            for v in [fly, foe, rock] {
                assert!(!g.battlefield.contains(&v));
            }
            next(&mut g);
            for v in [fly, foe, rock] {
                assert!(g.battlefield.contains(&v));
            }
        }
        "Burn Away" => {
            hit!(foe);
            exile!(dead);
            assert!(g.player(B).graveyard.is_empty());
        }
        "Burn at the Stake" => {
            c.x = 2;
            c.cost_picks = vec![vec![bot, bear]];
            resolve!(Player(B));
            life!(B, 34);
            assert!(g.obj(bot).tapped && g.obj(bear).tapped);
        }
        "By Invitation Only" => {
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickNumber { .. }) || quiet(g)
            });
            act(&mut g, Action::PickNumber { n: 2 });
            pass(&mut g);
            grave!(bear, bot);
            assert_eq!(g.player(B).graveyard.len(), 3);
        }
        "Cabaretti Confluence" => {
            c.modes = vec![2, 2, 2];
            resolve!(Player(A), Player(A), Player(A));
            stats!(bear, 5, 5);
            stats!(bot, 4, 4);
            stats!(foe, 4, 4);
        }
        "Calamity of the Titans" => {
            let x = put_card!(A, "Juggernaut", Hand);
            c.cost_picks = vec![vec![x]];
            resolve!();
            exile!(bot, bear, fly, rock);
            field!(foe, Battlefield);
        }
        "Cannibalize" => {
            cast(&mut g, src, vec![Object(foe), Object(fly)]);
            let (removed, other) = if g.obj(foe).moved_to.is_some() {
                (foe, fly)
            } else {
                (fly, foe)
            };
            exile!(removed);
            assert_eq!(plus(&g, other), 2);
        }
        "Chandra's Defeat" => {
            let v = put_card!(B, "Shivan Dragon", Battlefield);
            hit!(v);
            grave!(v);
        }
        "Cleansing Meditation" => {
            let x = put_card!(A, "Glorious Anthem", Battlefield);
            let y = copy_to!(B, x, Battlefield);
            resolve!();
            grave!(x, y);
            field!(bear, Battlefield);
        }
        "Cling to Dust" => {
            let mut side = g.clone();
            cast(&mut side, src, vec![Object(bolt)]);
            moved(&side, bolt, Exile);
            assert_eq!(side.player(A).hand.len(), 1);
            hit!(corpse);
            exile!(corpse);
            life!(A, 43);
            draw!(0);
        }
        "Clone Legion" => {
            resolve!(Player(B));
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 3);
            for v in [foe, fly, rock] {
                assert!(ts.iter().any(|&x| g.obj(x).card.name == g.obj(v).card.name));
            }
        }
        "Closing Statement" => {
            hit!(foe, bear);
            grave!(foe);
            assert_eq!(plus(&g, bear), 1);
        }
        "Collective Defiance" => {
            c.modes = vec![1, 2];
            resolve!(Object(foe), Player(B));
            grave!(foe);
            life!(B, 37);
        }
        "Collective Resistance" => {
            c.modes = vec![0];
            hit!(rock);
            grave!(rock);
        }
        "Commander's Insight" => {
            c.x = 2;
            resolve!(Player(B));
            assert_eq!(g.player(B).hand.len(), 4);
        }
        "Compelling Deterrence" => {
            copy_to!(A, corpse, Battlefield);
            hit!(foe);
            returned!(foe);
            assert_eq!(g.player(B).hand.len(), 2);
            assert_eq!(g.player(B).graveyard.len(), 2);
        }
        "Complete the Circuit" => {
            resolve!();
            mana(&mut g, db, A);
            let k = put_card!(A, "Divination", Hand);
            cast(&mut g, k, vec![]);
            draw!(6);
        }
        "Confront the Assault" => {
            next(&mut g);
            attack(&mut g, &[foe], A);
            resolve!();
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 3);
            for t in ts {
                stats!(t, 1, 1, Flying);
                assert!(subtype(&g, t, "Spirit"));
            }
        }
        "Convert to Slime" => {
            c.targets = vec![vec![Object(rock)], vec![Object(foe)], vec![]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            pass(&mut g);
            grave!(rock, foe);
        }
        "Coordinated Barrage" => {
            attack(&mut g, &[foe], A);
            submit!(Object(foe));
            type_choice(&mut g, "Bear");
            pass(&mut g);
            assert_eq!(g.obj(foe).damage, 1);
        }
        "Corporeal Projection" => {
            hit!(bear);
            stats!(bear, 2, 2, Myriad);
            assert!(!kw(&g, bot, Keyword::Myriad));
            next(&mut g);
            assert!(!kw(&g, bear, Keyword::Myriad));
        }
        "Cosmic Rebirth" => {
            hit!(corpse);
            find(&g, A, "Walking Corpse");
            life!(A, 43);
        }
        "Crackling Doom" => {
            resolve!();
            grave!(foe);
            life!(B, 38);
            field!(fly, Battlefield);
        }
        "Crashing Wave" => {
            tap(&mut g, rock);
            c.x = 1;
            hit!(foe, rock);
            assert!(g.obj(foe).tapped);
            assert_eq!(
                g.obj(rock).counters.get(&CounterKind::Named("STUN".into())),
                Some(&3)
            );
        }
        "Creeping Chill" => {
            resolve!();
            life!(A, 43);
            life!(B, 37);
        }
        "Curse of the Werefox" => {
            submit!(Object(bear));
            advance(&mut g, Some(Object(rock)), quiet);
            grave!(rock);
            stats!(bear, 3, 3, Trample);
            assert_eq!(g.obj(bear).damage, 1);
        }
        "Dark Deal" => {
            for _ in 0..3 {
                copy_to!(A, bear, Hand);
            }
            resolve!();
            draw!(2);
            assert_eq!(g.player(B).hand.len(), 1);
            assert_eq!(g.player(B).graveyard.len(), 3);
        }
        "Dazzling Reflection" => {
            hit!(bear);
            life!(A, 42);
            attack(&mut g, &[bear], B);
            next(&mut g);
            life!(B, 40);
        }
        "Dead Before Sunrise" => {
            let x = put_card!(A, "Royal Assassin", Battlefield);
            hit!();
            stats!(x, 2, 1);
            activate(&mut g, x, &[Object(foe)]);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Death of a Thousand Stings" => {
            resolve!(Player(B));
            life!(A, 41);
            life!(B, 39);
        }
        "Defiant Stand" => {
            tap(&mut g, bear);
            attack(&mut g, &[foe], A);
            hit!(bear);
            stats!(bear, 3, 5);
            assert!(!g.obj(bear).tapped);
        }
        "Depopulate" => {
            put_card!(A, "Watchwolf", Battlefield);
            resolve!();
            grave!(bear, bot, foe, fly, rock);
            draw!(1);
            assert_eq!(g.player(B).hand.len(), 2);
        }
        "Desculpting Blast" => {
            hit!(foe);
            returned!(foe);
            assert!(tokens(&g, A).is_empty());
        }
        "Desolation of Smaug" => {
            let d = put_card!(A, "Shivan Dragon", Battlefield);
            resolve!();
            grave!(bear, bot, fly, rock);
            assert_eq!(g.obj(foe).damage, 3);
            assert_eq!(g.obj(d).damage, 0);
        }
        "Desperate Plea" => {
            c.sacrifice = vec![bear];
            c.modes = vec![1];
            hit!(foe);
            grave!(bear, foe);
        }
        "Devastating Summons" => {
            c.x = 1;
            c.sacrifice = vec![land];
            resolve!();
            grave!(land);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for v in ts {
                stats!(v, 1, 1);
                assert!(subtype(&g, v, "Elemental"));
            }
        }
        "Devouring Greed" => {
            resolve!(Player(B));
            life!(A, 42);
            life!(B, 38);
        }
        "Dichotomancy" => {
            tap(&mut g, foe);
            let k = copy_to!(B, foe, Library);
            submit!(Player(B));
            advance(&mut g, Some(Object(k)), quiet);
            let v = moved(&g, k, Battlefield);
            assert_eq!(g.obj(v).controller, A);
        }
        "Dimensional Breach" => {
            resolve!();
            assert!(g.battlefield.is_empty());
            exile!(foe, bear, bot, land, island);
        }
        "Diminishing Returns" => {
            submit!();
            for who in [A, B] {
                advance(&mut g, None, |g| {
                    matches!(g.pending(), Decision::PickNumber { .. }) || quiet(g)
                });
                assert_eq!(g.pending().player(), Some(who));
                act(&mut g, Action::PickNumber { n: 7 });
            }
            pass(&mut g);
            draw!(7);
            assert_eq!(g.player(B).hand.len(), 7);
            assert_eq!(g.player(A).exile.len(), 10);
        }
        "Disaster Radius" => {
            let x = copy_to!(A, foe, Hand);
            c.cost_picks = vec![vec![x]];
            hit!();
            grave!(fly, foe, rock);
            field!(bear, Battlefield);
            field!(x, Hand);
        }
        "Discerning Taste" => {
            let v = copy_to!(A, foe, Library);
            let k = copy_to!(A, land, Library);
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            returned!(k);
            grave!(v);
            life!(A, 44);
            draw!(1);
        }
        "Discontinuity" => {
            let k = copy_to!(A, bolt, Hand);
            act(&mut g, Action::cast(k, vec![Player(B)]));
            let item = g.obj(k).moved_to.unwrap();
            submit!();
            advance(&mut g, None, |g| g.active == B);
            exile!(item);
            life!(B, 40);
        }
        "Disharmony" => {
            attack(&mut g, &[foe], A);
            hit!(foe);
            assert_eq!(g.obj(foe).controller, A);
            assert!(!g.obj(foe).tapped);
            next(&mut g);
            assert_eq!(g.obj(foe).controller, B);
            life!(A, 40);
        }
        "Dismantling Wave" => {
            hit!(rock);
            grave!(rock);
            field!(bot, Battlefield);
        }
        "Distant Memories" => {
            submit!();
            advance(&mut g, Some(Object(top)), quiet);
            let ex = g.obj(top).moved_to.unwrap();
            if g.obj(ex).zone == Gone {
                returned!(ex);
                draw!(1);
            } else {
                field!(ex, Exile);
                draw!(3);
            }
        }
        "Diviner's Portent" => {
            g.dev(DevOp::RigRoll { result: 20 }).unwrap();
            c.x = 2;
            submit!();
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::Arrange {
                        purpose: Purpose::Scry,
                        ..
                    }
                ) || quiet(g)
            });
            assert!(!quiet(&g));
            pass(&mut g);
            draw!(2);
        }
        "Domineering Will" => {
            tap(&mut g, foe);
            resolve!(Player(A), Object(foe));
            assert_eq!(g.obj(foe).controller, A);
            assert!(!g.obj(foe).tapped);
            next(&mut g);
            assert_eq!(g.obj(foe).controller, B);
        }
        "Doppelgang" => {
            c.x = 2;
            targeted!(foe, fly);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 4);
            for v in [foe, fly] {
                assert_eq!(
                    ts.iter()
                        .filter(|&&i| g.obj(i).card.name == g.obj(v).card.name)
                        .count(),
                    2
                );
            }
        }
        "Double Trouble" => {
            resolve!();
            stats!(bear, 4, 2);
            stats!(bot, 2, 1);
            stats!(foe, 4, 4);
            next(&mut g);
            stats!(bear, 2, 2);
        }
        "Doubling Chant" => {
            let k = copy_to!(A, bear, Library);
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            assert_eq!(count(&g, A, "Runeclaw Bear"), 2);
        }
        "Downhill Charge" => {
            let mt = g
                .battlefield
                .iter()
                .filter(|&&v| g.obj(v).card.name == "Mountain")
                .count() as i32;
            hit!(bear);
            stats!(bear, 2 + mt, 2);
        }
        "Dragon's Approach" => {
            resolve!();
            life!(B, 37);
        }
        "Dragonshift" => {
            hit!(bear);
            stats!(bear, 4, 4, Flying);
            assert!(subtype(&g, bear, "Dragon"));
            next(&mut g);
            stats!(bear, 2, 2);
        }
        "Dream Harvest" => {
            copy_to!(B, foe, Library);
            copy_to!(B, bear, Library);
            resolve!();
            assert_eq!(g.player(B).exile.len(), 2);
        }
        "Dream Salvage" => {
            let x = put_card!(A, "Mind Rot", Hand);
            cast(&mut g, x, vec![Player(B)]);
            assert_eq!(g.player(B).hand.len(), 0);
            resolve!(Player(B));
            draw!(2);
        }
        "Drown in the Loch" => {
            c.modes = vec![1];
            hit!(rock);
            grave!(rock);
        }
        "Duel for Dominance" => {
            copy_to!(A, foe, Battlefield);
            hit!(bear, fly);
            grave!(fly);
            stats!(bear, 3, 3);
        }
        "Duneblast" => {
            submit!();
            advance(&mut g, Some(Object(bear)), quiet);
            stats!(bear, 2, 2);
            grave!(bot, foe, fly, rock);
        }
        "Dwarven Catapult" => {
            c.x = 7;
            resolve!(Player(B));
            grave!(fly, rock);
            assert_eq!(g.obj(foe).damage, 2);
            stats!(bear, 2, 2);
        }
        "Edge of Autumn" => {
            let spare: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&v| g.obj(v).controller == A && !g.is_creature(v))
                .skip(4)
                .collect();
            for v in spare {
                g.dev(DevOp::Remove { card: v }).unwrap();
            }
            let f = copy_to!(A, land, Library);
            submit!();
            advance(&mut g, Some(Object(f)), quiet);
            let x = moved(&g, f, Battlefield);
            assert!(g.obj(x).tapped);
        }
        "Eldritch Evolution" => {
            let k = copy_to!(A, foe, Library);
            c.sacrifice = vec![bear];
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            grave!(bear);
            moved(&g, k, Battlefield);
            assert!(g.player(A).exile.iter().any(|&i| g.obj(i).card.name == n));
        }
        "Eldritch Immunity" => {
            assert!(g.can_block(foe, bear));
            hit!(bear);
            assert!(!g.can_block(foe, bear));
            assert!(!g.can_block(fly, bear));
            assert!(g.can_block(rock, bear));
            next(&mut g);
            assert!(g.can_block(foe, bear));
        }
        "Electrostatic Blast" => {
            hit!(foe);
            assert_eq!(g.obj(foe).damage, 2);
            let x = put_card!(A, "Divination", Hand);
            let before = g.player(A).library.len();
            cast(&mut g, x, vec![]);
            exile!(top);
            assert_eq!(g.player(A).library.len(), before - 5);
        }
        "Elemental, My Dear" => {
            c.x = 2;
            resolve!();
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 3);
            let v = *ts.iter().find(|&&i| subtype(&g, i, "Elemental")).unwrap();
            stats!(v, 2, 2);
            assert_eq!(plus(&g, v), 2);
        }
        "Elven Farsight" => {
            for _ in 0..3 {
                copy_to!(A, bear, Library);
            }
            resolve!();
            draw!(1);
            assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Runeclaw Bear");
        }
        "Endemic Plague" => {
            let x = copy_to!(B, bear, Battlefield);
            c.sacrifice = vec![bear];
            resolve!();
            grave!(x, bear);
            field!(foe, Battlefield);
        }
        "Enter the Avatar State" => {
            hit!(bear);
            stats!(bear, 2, 2, Flying, FirstStrike, Lifelink, Hexproof);
            assert!(subtype(&g, bear, "Avatar") && subtype(&g, bear, "Bear"));
        }
        "Ethereal Ambush" => {
            resolve!();
            assert_eq!(
                g.battlefield.iter().filter(|&&v| g.is_face_down(v)).count(),
                2
            );
            assert_eq!(g.player(A).library.len(), 23);
        }
        "Evil Boros Charm" => {
            c.modes = vec![0];
            resolve!(Player(B));
            life!(A, 42);
            life!(B, 38);
        }
        "Expel from Orazca" => {
            hit!(foe);
            returned!(foe);
            field!(fly, Battlefield);
        }
        "Expel the Unworthy" => {
            hit!(fly);
            exile!(fly);
            life!(B, 43);
        }
        "Explore" => {
            let x = copy_to!(A, land, Hand);
            let y = copy_to!(A, land, Hand);
            play(&mut g, x);
            assert!(!casting(&g, A, y));
            resolve!();
            assert!(casting(&g, A, y));
            returned!(top);
        }
        "Explosive Singularity" => {
            resolve!(Player(B));
            life!(B, 30);
        }
        "Ezuri's Predation" => {
            resolve!();
            grave!(foe, fly, rock);
            assert_eq!(tokens(&g, A).len(), 2);
        }
        "Fatal Grudge" => {
            c.sacrifice = vec![bear];
            resolve!();
            grave!(bear);
            draw!(1);
            assert_eq!(g.player(B).graveyard.len(), 2);
        }
        "Fatal Push" => {
            let mut large = g.clone();
            cast(&mut large, src, vec![Object(foe)]);
            assert_eq!(large.obj(foe).zone, Battlefield);
            hit!(rock);
            grave!(rock);
        }
        "Fathom Trawl" => {
            resolve!();
            draw!(3);
            assert!(g
                .player(A)
                .hand
                .iter()
                .all(|&v| g.obj(v).card.name != "Forest" && g.obj(v).card.name != "Plains"));
        }
        "Fatigue" => {
            resolve!(Player(B));
            next(&mut g);
            assert_eq!(g.player(B).hand.len(), 2);
        }
        "Feast of Blood" => {
            assert!(!casting(&g, A, src));
            setup(&mut g, db, "Vampire Nighthawk", A, 2);
            hit!(foe);
            grave!(foe);
            life!(A, 44);
        }
        "Fell Beast's Shriek" => {
            submit!();
            advance(&mut g, Some(Object(foe)), quiet);
            assert!(g.obj(foe).tapped);
            next(&mut g);
            next(&mut g);
            life!(A, 36);
        }
        "Fierce Retribution" => {
            attack(&mut g, &[bear], B);
            hit!(bear);
            grave!(bear);
        }
        "Finale of Eternity" => {
            c.x = 3;
            targeted!(fly, rock);
            grave!(fly, rock);
            field!(foe, Battlefield);
        }
        "Fire Covenant" => {
            c.x = 3;
            hit!(foe);
            life!(A, 37);
            assert_eq!(g.obj(foe).damage, 3);
        }
        "Fire Giant's Fury" => {
            let x = put_card!(A, "Hill Giant", Battlefield);
            hit!(x);
            stats!(x, 5, 5, Trample);
            let size = g.player(A).library.len();
            attack(&mut g, &[x], B);
            advance(&mut g, None, |g| quiet(g) && g.step == Step::Main2);
            life!(B, 35);
            assert_eq!(g.player(A).library.len(), size - 5);
            exile!(top);
        }
        "Firestorm" => {
            let h = copy_to!(A, land, Hand);
            c.x = 1;
            c.discard = vec![h];
            resolve!(Player(B));
            life!(B, 39);
            grave!(h);
        }
        "Flare of Cultivation" => {
            let x = copy_to!(A, land, Library);
            let y = copy_to!(A, island, Library);
            submit!();
            choose(&mut g, x);
            choose(&mut g, y);
            pass(&mut g);
            let id = moved(&g, x, Battlefield);
            assert!(g.obj(id).tapped);
            returned!(y);
        }
        "Flash of Defiance" => {
            resolve!();
            assert!(!g.can_block(foe, bear));
            assert!(g.can_block(fly, bear));
            next(&mut g);
            assert!(g.can_block(foe, bear));
        }
        "Flawless Maneuver" => {
            resolve!();
            stats!(bear, 2, 2, Indestructible);
            stats!(bot, 1, 1, Indestructible);
            assert!(!kw(&g, foe, Keyword::Indestructible));
        }
        "Flood of Tears" => {
            resolve!();
            returned!(bear, bot, foe, fly, rock);
            field!(land, Battlefield);
        }
        "Flunk" => {
            hit!(foe);
            grave!(foe);
            field!(fly, Battlefield);
        }
        "Foggy Swamp Visions" => {
            c.x = 2;
            targeted!(corpse, dead);
            exile!(corpse, dead);
            assert_eq!(tokens(&g, A).len(), 2);
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "For the Ancestors" => {
            let x = copy_to!(A, bear, Library);
            submit!();
            type_choice(&mut g, "Bear");
            advance(&mut g, Some(Object(x)), quiet);
            returned!(x);
            draw!(1);
        }
        "Fortune's Favor" => {
            resolve!(Player(B));
            let h = g.player(A).hand.len();
            assert_eq!(g.player(A).library.len(), 21);
            assert_eq!(g.player(A).graveyard.len() + h, 7);
        }
        "Fragment Reality" => {
            let old = g.battlefield.clone();
            hit!(foe);
            exile!(foe);
            let v = *g.battlefield.iter().find(|&&i| !old.contains(&i)).unwrap();
            assert!(g.obj(v).tapped && g.is_creature(v) && g.mana_value_of(v) < 4);
            assert_eq!(g.obj(v).controller, B);
        }
        "From the Ashes" => {
            let x = put_card!(B, "Command Tower", Battlefield);
            resolve!();
            grave!(x);
            field!(island, Battlefield);
        }
        "Gaze of the Gorgon" => {
            hit!(bear);
            shock(&mut g, db, bear);
            field!(bear, Battlefield);
            assert!(g.obj(bear).tapped);
        }
        "Ghired's Belligerence" => {
            mana(&mut g, db, A);
            let x = put_card!(A, "Raise the Alarm", Hand);
            cast(&mut g, x, vec![]);
            assert_eq!(tokens(&g, A).len(), 2);
            c.x = 2;
            hit!(fly);
            grave!(fly);
            assert_eq!(tokens(&g, A).len(), 3);
        }
        "Ghostform" => {
            targeted!(bear, bot);
            assert!(!g.can_block(foe, bear) && !g.can_block(fly, bot));
            next(&mut g);
            assert!(g.can_block(foe, bear));
        }
        "Ghouls' Night Out" => {
            resolve!();
            find(&g, A, "Walking Corpse");
            assert_eq!(count(&g, A, "Runeclaw Bear"), 2);
            assert!([corpse, dead].iter().all(|&v| g.obj(v).moved_to.is_some()));
        }
        "Gideon's Defeat" => {
            let v = put_card!(A, "Savannah Lions", Battlefield);
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[v], B);
            hit!(v);
            exile!(v);
        }
        "Gleam of Resistance" => {
            tap(&mut g, bear);
            resolve!();
            stats!(bear, 3, 4);
            stats!(bot, 2, 3);
            assert!(!g.obj(bear).tapped);
        }
        "Gleeful Demolition" => {
            hit!(bot);
            grave!(bot);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 3);
            for v in ts {
                stats!(v, 1, 1);
                assert!(subtype(&g, v, "Goblin"));
            }
        }
        "Glimpse the Impossible" => {
            resolve!();
            assert_eq!(g.player(A).exile.len(), 3);
            next(&mut g);
            assert!(g.player(A).exile.is_empty());
            assert_eq!(tokens(&g, A).len(), 3);
        }
        "Gloomlance" => {
            hit!(foe);
            grave!(foe);
            assert_eq!(g.player(B).hand.len(), 1);
        }
        "Goblin Barrage" => {
            c.kicked = true;
            c.sacrifice = vec![bot];
            resolve!(Object(foe), Player(B));
            grave!(bot, foe);
            life!(B, 36);
        }
        "Gruesome Encore" => {
            hit!(dead);
            let z = moved(&g, dead, Battlefield);
            assert_eq!(g.obj(z).controller, A);
            stats!(z, 2, 2, Haste);
            next(&mut g);
            exile!(z);
        }
        "Harnessed Lightning" => {
            submit!(Object(foe));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickNumber { .. }) || quiet(g)
            });
            act(&mut g, Action::PickNumber { n: 3 });
            pass(&mut g);
            assert_eq!(g.obj(foe).damage, 3);
        }
        "Hellfire" => {
            let black = copy_to!(A, corpse, Battlefield);
            resolve!();
            grave!(bear, bot, foe, fly, rock);
            field!(black, Battlefield);
            life!(A, 32);
        }
        "Heroic Teamwork" => {
            cast(&mut g, src, vec![Object(bear), Object(bot)]);
            stats!(bear, 4, 3);
            stats!(bot, 3, 2);
            draw!(0);
        }
        "Hex" => {
            let other = copy_to!(A, bear, Battlefield);
            cast(
                &mut g,
                src,
                [bear, bot, foe, fly, rock, other]
                    .into_iter()
                    .map(Object)
                    .collect(),
            );
            grave!(bear, bot, foe, fly, rock, other);
        }
        "Hide on the Ceiling" => {
            c.x = 2;
            targeted!(bot, fly);
            let a = moved(&g, bot, Exile);
            let b = moved(&g, fly, Exile);
            next(&mut g);
            moved(&g, a, Battlefield);
            moved(&g, b, Battlefield);
        }
        "Highway Robbery" => {
            let x = copy_to!(A, bear, Hand);
            submit!();
            advance(&mut g, Some(Object(x)), quiet);
            grave!(x);
            draw!(2);
        }
        "Hostile Takeover" => {
            hit!(foe, bear);
            grave!(foe, fly, bot, rock);
            stats!(bear, 4, 4);
            assert_eq!(g.obj(bear).damage, 3);
        }
        "Hour of Devastation" => {
            let x = put_card!(B, "Darksteel Myr", Battlefield);
            resolve!();
            grave!(bear, bot, foe, fly, rock, x);
        }
        "Huatli's Spurring" => {
            hit!(bear);
            stats!(bear, 4, 2);
        }
        "Hubris" => {
            let enchant = put_card!(A, "Pacifism", Hand);
            cast(&mut g, enchant, vec![Object(foe)]);
            let x = find(&g, A, "Pacifism");
            hit!(foe);
            returned!(foe, x);
        }
        "Hunt the Hunter" => {
            hit!(bear, foe);
            grave!(bear, foe);
        }
        "Hunter's Prowess" => {
            hit!(bear);
            stats!(bear, 5, 5, Trample);
            attack(&mut g, &[bear], B);
            next(&mut g);
            draw!(5);
        }
        "Ill-Gotten Gains" => {
            let x = copy_to!(A, bear, Hand);
            submit!();
            advance(&mut g, Some(Object(corpse)), quiet);
            grave!(x);
            returned!(corpse);
            assert!(g.player(B).hand.is_empty());
        }
        "Illuminate History" => {
            let x = copy_to!(A, bolt, Hand);
            submit!();
            advance(&mut g, Some(Object(x)), quiet);
            grave!(x);
            returned!(top);
            draw!(1);
        }
        "Impending Flux" => {
            resolve!();
            grave!(rock);
            life!(B, 39);
            assert_eq!(g.obj(foe).damage, 1);
            field!(bot, Battlefield);
        }
        "Impose Hierarchy" => {
            copy_to!(B, bear, Hand);
            hit!(foe);
            grave!(foe);
            life!(A, 41);
        }
        "Improvisation Capstone" => {
            let x = copy_to!(A, foe, Library);
            resolve!();
            assert_eq!(g.player(A).exile.len(), 2);
            exile!(x);
            assert!(g.player(A).exile.iter().any(|&v| g.obj(v).card.name == n));
        }
        "Infernal Harvest" => {
            let x = find(&g, A, "Swamp");
            c.x = 1;
            c.cost_picks = vec![vec![x]];
            hit!(foe);
            returned!(x);
            assert_eq!(g.obj(foe).damage, 1);
        }
        "Inscription of Ruin" => {
            c.modes = vec![0];
            resolve!(Player(B));
            assert!(g.player(B).hand.is_empty());
        }
        "Interdisciplinary Studies" => {
            let k = put_card!(A, "Watchwolf", Library);
            resolve!();
            returned!(k);
        }
        "Into the Night" => {
            let x = copy_to!(A, bear, Hand);
            submit!();
            advance(&mut g, Some(Object(x)), quiet);
            grave!(x);
            draw!(2);
            assert_eq!(g.day_night.day, Some(false));
        }
        "Invoke Justice" => {
            hit!(corpse, bear);
            find(&g, A, "Walking Corpse");
            assert_eq!(plus(&g, bear), 4);
        }
        "Invulnerability" => {
            next(&mut g);
            attack(&mut g, &[foe, rock], A);
            submit!();
            advance(&mut g, Some(Object(foe)), quiet);
            next(&mut g);
            life!(A, 39);
        }
        "Karn's Temporal Sundering" => {
            put_card!(A, "Isamaru, Hound of Konda", Battlefield);
            resolve!(Player(A), Object(foe));
            returned!(foe);
            assert_eq!(g.player(A).exile.len(), 1);
            next(&mut g);
            assert_eq!(g.active, A);
        }
        "Kayla's Reconstruction" => {
            let k = copy_to!(A, bear, Library);
            c.x = 1;
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            moved(&g, k, Battlefield);
        }
        "Kick in the Door" => {
            hit!(bear);
            assert_eq!(g.obj(bear).counters.get(&CounterKind::P1P1), Some(&1));
            stats!(bear, 3, 3, Haste);
        }
        "Killian's Confidence" => {
            hit!(bear);
            stats!(bear, 3, 3);
            draw!(1);
        }
        "Lammastide Weave" => {
            let k = copy_to!(B, foe, Library);
            submit!(Player(B));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::NameCard { .. }) || quiet(g)
            });
            act(
                &mut g,
                Action::NameCard {
                    name: "Rumbling Baloth".into(),
                },
            );
            pass(&mut g);
            grave!(k);
            life!(A, 44);
            draw!(1);
        }
        "Last-Ditch Effort" => {
            submit!(Player(B));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });
            act(
                &mut g,
                Action::PickCards {
                    cards: vec![bear, bot],
                },
            );
            pass(&mut g);
            grave!(bear, bot);
            life!(B, 38);
        }
        "Leadership Vacuum" => {
            mana(&mut g, db, A);
            let x = g.add_commander(A, g.obj(bear).card.clone());
            play(&mut g, x);
            let i = g
                .battlefield
                .iter()
                .copied()
                .find(|&id| g.is_commander(id))
                .unwrap();
            resolve!(Player(A));
            moved(&g, i, Command);
            draw!(1);
        }
        "Leap of Faith" => {
            hit!(bear);
            stats!(bear, 2, 2, Flying);
            shock(&mut g, db, bear);
            stats!(bear, 2, 2, Flying);
            assert_eq!(g.obj(bear).damage, 0);
        }
        "Leap of Flame" => {
            hit!(bear);
            stats!(bear, 3, 2, Flying, FirstStrike);
        }
        "Let the Galaxy Burn" => {
            let x = copy_to!(A, bear, Library);
            c.x = 1;
            submit!();
            accept_cast(&mut g);
            pass(&mut g);
            grave!(bear, fly, rock, bot);
            assert_eq!(g.obj(foe).damage, 3);
            assert!(g.obj(x).moved_to.is_some());
            find(&g, A, "Runeclaw Bear");
        }
        "Let's Play a Game" => {
            c.modes = vec![2];
            resolve!();
            life!(B, 37);
            life!(A, 43);
        }
        "Liliana's Influence" => {
            resolve!();
            grave!(rock);
            stats!(foe, 3, 3);
            stats!(fly, 1, 1);
            stats!(bear, 2, 2);
        }
        "Madcap Experiment" => {
            let v = copy_to!(A, bot, Library);
            copy_to!(A, land, Library);
            resolve!();
            moved(&g, v, Battlefield);
            life!(A, 38);
        }
        "Malamet Battle Glyph" => {
            hit!(bear, foe);
            assert_eq!(g.obj(foe).damage, 2);
            grave!(bear);
        }
        "Mausoleum Secrets" => {
            copy_to!(A, bear, Graveyard);
            let k = copy_to!(A, corpse, Library);
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            returned!(k);
        }
        "Mega Flare" => {
            setup(&mut g, db, "Mountain", A, 6);
            c.kicked = true;
            hit!(foe);
            grave!(foe);
            let t = tokens(&g, A);
            assert_eq!(t.len(), 1);
            stats!(t[0], 6, 6, Flying);
        }
        "Mercy Killing" => {
            hit!(foe);
            grave!(foe);
            let ts = tokens(&g, B);
            assert_eq!(ts.len(), 4);
            for t in ts {
                stats!(t, 1, 1);
                assert!(subtype(&g, t, "Elf"));
            }
        }
        "Mimeofacture" => {
            let x = copy_to!(B, foe, Library);
            submit!(Object(foe));
            advance(&mut g, Some(Object(x)), quiet);
            assert_eq!(g.obj(moved(&g, x, Battlefield)).controller, A);
        }
        "Molten Disaster" => {
            c.x = 2;
            resolve!();
            grave!(bot, bear, rock);
            life!(B, 38);
            life!(A, 38);
            assert_eq!(g.obj(fly).damage, 0);
        }
        "Moment of Silence" => {
            resolve!(Player(A));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. }) || g.step == Step::Main2
            });
            assert_eq!(g.step, Step::Main2);
        }
        "Morsel Theft" => {
            resolve!(Player(B));
            life!(A, 43);
            life!(B, 37);
        }
        "Murderous Spoils" => {
            let eq = put_card!(B, "Bonesplitter", Battlefield);
            next(&mut g);
            let a=g.legal_actions_of_card(B,eq).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==vec![vec![Object(foe)]])).unwrap();
            act(&mut g, a);
            pass(&mut g);
            assert_eq!(g.obj(eq).attached_to, Some(foe));
            advance(&mut g, None, |g| g.pending().player() == Some(A));
            hit!(foe);
            grave!(foe);
            assert_eq!(g.obj(eq).controller, A);
        }
        "Mutational Advantage" => {
            g.dev(DevOp::Counters {
                card: bear,
                kind: CounterKind::P1P1,
                delta: 1,
            })
            .unwrap();
            resolve!();
            stats!(bear, 3, 3, Hexproof, Indestructible);
            assert!(!kw(&g, bot, Keyword::Hexproof));
        }
        "Nahiri's Wrath" => {
            let x = copy_to!(A, foe, Hand);
            c.x = 1;
            c.discard = vec![x];
            hit!(foe);
            grave!(x, foe);
        }
        "Nature's Resurgence" => {
            copy_to!(A, bear, Graveyard);
            resolve!();
            draw!(2);
            assert_eq!(g.player(B).hand.len(), 3);
        }
        "Nexus of Fate" => {
            resolve!();
            assert!(g.player(A).library.iter().any(|&v| g.obj(v).card.name == n));
            next(&mut g);
            assert_eq!(g.active, A);
        }
        "Nissa's Defeat" => {
            let f = copy_to!(B, land, Battlefield);
            hit!(f);
            grave!(f);
        }
        "Nova Flame" => {
            c.x = 2;
            hit!(bear);
            stats!(bear, 4, 4);
            grave!(foe, bot, fly, rock);
        }
        "Null Elemental Blast" => {
            let x = put_card!(B, "Watchwolf", Battlefield);
            c.modes = vec![1];
            hit!(x);
            grave!(x);
        }
        "Obscura Confluence" => {
            c.modes = vec![0, 0, 0];
            hit!(bear, foe, fly);
            for v in [bear, foe, fly] {
                stats!(v, 1, 1);
            }
            assert!(!kw(&g, fly, Keyword::Flying));
        }
        "Oketra's Last Mercy" => {
            g.dev(DevOp::Life { player: A, life: 8 }).unwrap();
            resolve!();
            life!(A, 20);
        }
        "One with Death" => {
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::GameOver { .. }) || quiet(g)
            });
            assert!(matches!(g.pending(),Decision::GameOver{ref winners}if winners==&[B]));
        }
        "Open the Way" => {
            let before = g.battlefield.len();
            c.x = 2;
            resolve!();
            assert_eq!(g.battlefield.len(), before + 2);
        }
        "Orbital Plunge" => {
            hit!(foe);
            grave!(foe);
            let t = tokens(&g, A);
            assert_eq!(t.len(), 1);
            assert!(subtype(&g, t[0], "Lander"));
        }
        "Overwhelming Encounter" => {
            g.dev(DevOp::RigRoll { result: 20 }).unwrap();
            hit!();
            stats!(bear, 6, 6, Vigilance, Trample);
            stats!(bot, 5, 5, Vigilance, Trample);
            assert_eq!(plus(&g, bear), 4);
        }
        "Pair o' Dice Lost" => {
            g.dev(DevOp::RigRoll { result: 6 }).unwrap();
            submit!();
            advance(&mut g, Some(Object(corpse)), quiet);
            returned!(corpse);
        }
        "Panther Pounce" => {
            tap(&mut g, bear);
            resolve!(Player(A), Object(bear));
            stats!(bear, 3, 2, Flying);
            assert!(!g.obj(bear).tapped);
            assert!(tokens(&g, A).iter().any(|&i| subtype(&g, i, "Clue")));
        }
        "Paradoxical Outcome" => {
            targeted!(bear, bot);
            returned!(bear, bot, top);
            draw!(4);
        }
        "Phantasmal Form" => {
            targeted!(bear, bot);
            for id in [bear, bot] {
                stats!(id, 3, 3, Flying);
                assert!(subtype(&g, id, "Illusion"));
            }
            draw!(1);
        }
        "Pick the Brain" => {
            let v = copy_to!(B, bear, Hand);
            submit!(Player(B));
            advance(&mut g, Some(Object(v)), quiet);
            exile!(v);
        }
        "Piercing Rays" => {
            tap(&mut g, foe);
            hit!(foe);
            exile!(foe);
        }
        "Pinecone Strike" => {
            c.modes = vec![0];
            hit!(fly);
            exile!(fly);
        }
        "Pippin's Bravery" => {
            hit!(bear);
            stats!(bear, 4, 4);
        }
        "Pir's Whim" => {
            let x = copy_to!(A, land, Library);
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickOptions { .. }) || quiet(g)
            });
            act(&mut g, Action::PickOptions { picks: vec![0] });
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickOptions { .. }) || quiet(g)
            });
            act(&mut g, Action::PickOptions { picks: vec![1] });
            advance(&mut g, Some(Object(x)), quiet);
            grave!(rock);
            assert!(g.obj(moved(&g, x, Battlefield)).tapped);
        }
        "Plan the Heist" => {
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(),Decision::Arrange{purpose:Purpose::Surveil,ref cards,..}if cards.len()==3)
                    || quiet(g)
            });
            assert!(!quiet(&g));
            pass(&mut g);
            draw!(3);
        }
        "Planewide Celebration" => {
            c.modes = vec![0, 0, 3, 3];
            resolve!();
            life!(A, 48);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for id in ts {
                stats!(id, 2, 2);
                assert!(subtype(&g, id, "Citizen"));
            }
        }
        "Predatory Rampage" => {
            resolve!();
            stats!(bear, 5, 5);
            stats!(bot, 4, 4);
            stats!(foe, 4, 4);
        }
        "Prismatic Boon" => {
            c.x = 1;
            submit!(Object(bear));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickOptions { .. }) || quiet(g)
            });
            let Decision::PickOptions { options, .. } = g.pending() else {
                panic!()
            };
            let i = options
                .iter()
                .position(|o| matches!(o, Opt::Color(mtg_engine::mana::Color::G)))
                .unwrap();
            act(&mut g, Action::PickOptions { picks: vec![i] });
            pass(&mut g);
            assert!(!g.can_block(foe, bear));
            assert!(g.can_block(fly, bear));
        }
        "Pumpkin Bombardment" => {
            let h = copy_to!(A, land, Hand);
            c.discard = vec![h];
            hit!(foe);
            grave!(h);
            assert_eq!(g.obj(foe).damage, 3);
        }
        "Pym Particles" => {
            hit!(bear);
            stats!(bear, 2, 2, Vigilance);
            assert!(!g.can_block(foe, bear));
            draw!(1);
        }
        "Rampaging Growth" => {
            let k = copy_to!(A, land, Library);
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            let v = moved(&g, k, Battlefield);
            stats!(v, 4, 3, Haste, Reach);
            next(&mut g);
            assert!(!g.is_creature(v));
        }
        "Reality Ripple" => {
            hit!(foe);
            assert!(!g.battlefield.contains(&foe));
            next(&mut g);
            assert!(g.battlefield.contains(&foe));
        }
        "Rebel Salvo" => {
            let d = put_card!(B, "Darksteel Myr", Battlefield);
            hit!(d);
            grave!(d);
        }
        "Reckless Blaze" => {
            resolve!();
            grave!(bear, bot, foe, fly, rock);
            assert_eq!(g.player(A).pool.counts()[3], 2);
        }
        "Red Elemental Blast" => {
            c.modes = vec![1];
            hit!(fly);
            grave!(fly);
        }
        "Red Sun's Twilight" => {
            c.x = 2;
            targeted!(bot, rock);
            grave!(bot, rock);
        }
        "Redcap Melee" => {
            let before = g.battlefield.len();
            hit!(foe);
            grave!(foe);
            assert_eq!(g.battlefield.len(), before - 2);
        }
        "Redeem" => {
            targeted!(bear, bot);
            shock(&mut g, db, bear);
            stats!(bear, 2, 2);
            assert_eq!(g.obj(bear).damage, 0);
        }
        "Refute Destiny" => {
            submit!(Object(foe));
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::Arrange {
                        purpose: Purpose::Surveil,
                        ..
                    }
                ) || quiet(g)
            });
            assert!(!quiet(&g));
            pass(&mut g);
            exile!(foe);
        }
        "Remove Enchantments" => {
            let x = put_card!(A, "Glorious Anthem", Battlefield);
            resolve!();
            returned!(x);
        }
        "Renounce the Guilds" => {
            let x = put_card!(A, "Watchwolf", Battlefield);
            let y = copy_to!(B, x, Battlefield);
            resolve!();
            grave!(x, y);
            stats!(bear, 2, 2);
        }
        "Retether" => {
            put_card!(A, "Pacifism", Graveyard);
            resolve!();
            find(&g, A, "Pacifism");
        }
        "Return of the Wildspeaker" => {
            c.modes = vec![0];
            resolve!();
            draw!(2);
        }
        "Reward the Faithful" => {
            cast(&mut g, src, vec![Player(A), Player(B)]);
            life!(A, 42);
            life!(B, 42);
        }
        "Rhystic Shield" => {
            resolve!();
            stats!(bear, 2, 5);
            stats!(bot, 1, 4);
        }
        "Ribbons of Night" => {
            hit!(foe);
            grave!(foe);
            life!(A, 44);
        }
        "Rise from the Grave" => {
            hit!(dead);
            let v = moved(&g, dead, Battlefield);
            assert!(subtype(&g, v, "Zombie"));
            assert_eq!(g.obj(v).controller, A);
            assert!(g
                .characteristics(v)
                .colors
                .contains(&mtg_engine::mana::Color::B));
        }
        "Rise of Extus" => {
            hit!(foe, bolt);
            exile!(foe, bolt);
        }
        "River's Grasp" => {
            for n in ["Mountain", "Forest", "Plains"] {
                while let Some(x) = g.battlefield.iter().copied().find(|&id| {
                    g.obj(id).controller == A && g.obj(id).card.name == n && !g.obj(id).tapped
                }) {
                    tap(&mut g, x);
                }
            }
            mana(&mut g, db, A);
            let x = copy_to!(B, corpse, Hand);
            submit!(Object(foe), Player(B));
            advance(&mut g, Some(Object(x)), quiet);
            returned!(foe);
            grave!(x);
        }
        "Road of Return" => {
            c.modes = vec![0];
            hit!(corpse);
            returned!(corpse);
        }
        "Rofellos's Gift" => {
            let x = put_card!(A, "Glorious Anthem", Graveyard);
            let y = copy_to!(A, bear, Hand);
            submit!();
            choose(&mut g, y);
            advance(&mut g, Some(Object(x)), quiet);
            returned!(x);
            field!(y, Hand);
        }
        "Rowan's Grim Search" => {
            resolve!();
            draw!(2);
            life!(A, 38);
        }
        "Rushing River" => {
            c.kicked = true;
            c.sacrifice = vec![land];
            hit!(foe, fly);
            grave!(land);
            returned!(foe, fly);
        }
        "Ruthless Negotiation" => {
            resolve!(Player(B));
            assert_eq!(g.player(B).hand.len(), 1);
            assert_eq!(g.player(B).exile.len(), 1);
        }
        "Sadistic Sacrament" => {
            let lib = g.player(B).library.clone();
            submit!(Player(B));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });
            act(
                &mut g,
                Action::PickCards {
                    cards: lib[..3].to_vec(),
                },
            );
            pass(&mut g);
            assert_eq!(g.player(B).exile.len(), 3);
            assert_eq!(g.player(B).library.len(), lib.len() - 3);
        }
        "Sadistic Shell Game" => {
            hit!();
            let count = [foe, rock, fly]
                .iter()
                .filter(|&&id| g.obj(id).moved_to.is_some())
                .count();
            assert!((1..=2).contains(&count));
            field!(bear, Battlefield);
        }
        "Savage Offensive" => {
            resolve!();
            stats!(bear, 2, 2, FirstStrike);
            stats!(bot, 1, 1, FirstStrike);
        }
        "Savage Order" => {
            let k = copy_to!(A, foe, Battlefield);
            let d = put_card!(A, "Colossal Dreadmaw", Library);
            c.sacrifice = vec![k];
            submit!();
            advance(&mut g, Some(Object(d)), quiet);
            grave!(k);
            let x = moved(&g, d, Battlefield);
            assert!(kw(&g, x, Keyword::Indestructible));
        }
        "Scale the Heights" => {
            hit!(bear);
            stats!(bear, 3, 3);
            life!(A, 42);
            draw!(1);
        }
        "Scorching Winds" => {
            attack(&mut g, &[foe, rock], A);
            resolve!();
            grave!(rock);
            assert_eq!(g.obj(foe).damage, 1);
            assert_eq!(g.obj(fly).damage, 0);
        }
        "Scrambleverse" => {
            for i in [bear, bot, foe, fly, rock, island] {
                tap(&mut g, i);
            }
            hit!();
            assert!(g.obj(island).tapped);
            let mut changed = false;
            for i in [bear, bot, foe, fly, rock] {
                assert!(!g.obj(i).tapped);
                changed |= g.obj(i).controller != g.obj(i).owner;
            }
            assert!(changed);
        }
        "Seedling Charm" => {
            c.modes = vec![2];
            hit!(bear);
            stats!(bear, 2, 2, Trample);
        }
        "Shadow of Doubt" => {
            let x = put_card!(A, "Rampant Growth", Hand);
            let target = copy_to!(A, land, Library);
            let mut control = g.clone();
            act(&mut control, Action::cast(x, vec![]));
            advance(&mut control, Some(Object(target)), quiet);
            moved(&control, target, Battlefield);
            resolve!();
            returned!(target);
            let before = g.battlefield.len();
            act(&mut g, Action::cast(x, vec![]));
            advance(&mut g, Some(Object(top)), quiet);
            assert_eq!(g.battlefield.len(), before);
        }
        "Shadows' Verdict" => {
            resolve!();
            exile!(bear, fly, bot, rock, corpse, dead);
            field!(foe, Battlefield);
        }
        "Shamanic Revelation" => {
            copy_to!(A, foe, Battlefield);
            resolve!();
            draw!(3);
            life!(A, 44);
        }
        "Shape Anew" => {
            hit!(bot);
            grave!(bot);
            let new = find(&g, A, "Memnite");
            assert_ne!(new, bot);
        }
        "Shatter the Sky" => {
            resolve!();
            draw!(0);
            assert_eq!(g.player(B).hand.len(), 3);
            grave!(bear, bot, foe, fly, rock);
        }
        "Sickening Dreams" => {
            c.x = 1;
            let x = copy_to!(A, land, Hand);
            c.discard = vec![x];
            resolve!();
            grave!(x, bot, rock);
            life!(A, 39);
            life!(B, 39);
        }
        "Sickening Shoal" => {
            c.x = 3;
            hit!(foe);
            stats!(foe, 1, 1);
        }
        "Signal the Clans" => {
            let h = copy_to!(A, bear, Library);
            let v = copy_to!(A, bot, Library);
            let f = copy_to!(A, fly, Library);
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });
            act(
                &mut g,
                Action::PickCards {
                    cards: vec![h, v, f],
                },
            );
            pass(&mut g);
            draw!(1);
            assert!(["Runeclaw Bear", "Memnite", "Wind Drake"]
                .contains(&g.obj(g.player(A).hand[0]).card.name.as_str()));
        }
        "Silkguard" => {
            c.x = 2;
            targeted!(bear, bot);
            stats!(bear, 3, 3, Hexproof);
            stats!(bot, 2, 2, Hexproof);
        }
        "Sink into Takenuma" => {
            let x = find(&g, A, "Swamp");
            submit!(Player(B));
            advance(&mut g, Some(Object(x)), quiet);
            returned!(x);
            assert_eq!(g.player(B).hand.len(), 1);
        }
        "Sins of the Past" => {
            hit!(bolt);
            assert!(casting(&g, A, bolt));
            play(&mut g, bolt);
            let stack = g.obj(bolt).moved_to.unwrap();
            exile!(stack);
        }
        "Skyscribing" => {
            c.x = 3;
            resolve!();
            draw!(3);
            assert_eq!(g.player(B).hand.len(), 5);
        }
        "Slaughter the Strong" => {
            resolve!();
            let sum: i32 = [rock, foe, fly]
                .iter()
                .filter(|&&i| g.battlefield.contains(&i))
                .map(|&v| pt(&g, v).0)
                .sum();
            assert!(sum <= 4);
            assert!(g.player(B).graveyard.len() > 1);
        }
        "Snort" => {
            let x = copy_to!(A, bear, Hand);
            hit!();
            grave!(x);
            draw!(5);
            assert_eq!(g.player(B).hand.len(), 5);
            life!(B, 35);
        }
        "Soul Rend" => {
            let white = put_card!(B, "Savannah Lions", Battlefield);
            hit!(white);
            grave!(white);
            advance(&mut g, None, |g| {
                g.step == Step::Upkeep && g.active == B && quiet(g)
            });
            draw!(1);
        }
        "Soul Spike" => {
            resolve!(Player(B));
            life!(B, 36);
            life!(A, 44);
        }
        "Sozin's Comet" => {
            resolve!();
            attack(&mut g, &[bear], B);
            assert_eq!(g.player(A).pool.counts()[3], 5);
        }
        "Spirit Flare" => {
            attack(&mut g, &[foe], A);
            hit!(bear, foe);
            assert!(g.obj(bear).tapped);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Spiritualize" => {
            hit!(bear);
            draw!(1);
            attack(&mut g, &[bear], B);
            next(&mut g);
            life!(A, 42);
            life!(B, 38);
        }
        "Splitting the Powerstone" => {
            c.sacrifice = vec![bot];
            resolve!();
            grave!(bot);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for x in ts {
                assert!(subtype(&g, x, "Powerstone") && g.obj(x).tapped);
            }
        }
        "Spore Cloud" => {
            attack(&mut g, &[bear], B);
            block!(foe, bear);
            hit!();
            assert!(g.obj(foe).tapped);
            next(&mut g);
            assert!(g.obj(foe).tapped);
            next(&mut g);
            field!(bear, Battlefield);
            assert!(g.obj(bear).tapped);
        }
        "Stand United" => {
            hit!(bear);
            stats!(bear, 4, 4);
        }
        "Stargaze" => {
            c.x = 2;
            resolve!();
            draw!(2);
            assert_eq!(g.player(A).graveyard.len(), 5);
        }
        "Stolen Goods" => {
            let f = copy_to!(B, foe, Library);
            copy_to!(B, land, Library);
            resolve!(Player(B));
            exile!(f);
            assert_eq!(g.player(B).exile.len(), 2);
        }
        "Stolen Vitality" => {
            hit!(bear);
            stats!(bear, 5, 3, Trample);
        }
        "Storm the Citadel" => {
            resolve!();
            stats!(bear, 4, 4);
            stats!(bot, 3, 3);
            stats!(foe, 4, 4);
        }
        "Strength of Will" => {
            hit!(bear);
            shock(&mut g, db, bear);
            stats!(bear, 4, 4, Indestructible);
            assert_eq!(plus(&g, bear), 2);
        }
        "Sudden Salvation" => {
            shock(&mut g, db, rock);
            let k = moved(&g, rock, Graveyard);
            hit!(k);
            let v = moved(&g, k, Battlefield);
            assert!(g.obj(v).tapped);
            draw!(1);
        }
        "Supplant Form" => {
            hit!(foe);
            returned!(foe);
            let t = tokens(&g, A);
            assert_eq!(t.len(), 1);
            stats!(t[0], 4, 4);
            assert_eq!(g.obj(t[0]).card.name, "Rumbling Baloth");
        }
        "Surprise Deployment" => {
            let x = copy_to!(A, bear, Hand);
            attack(&mut g, &[foe], A);
            submit!();
            advance(&mut g, Some(Object(x)), quiet);
            let v = moved(&g, x, Battlefield);
            next(&mut g);
            returned!(v);
        }
        "Swallow Whole" => {
            tap(&mut g, foe);
            c.cost_picks = vec![vec![bear]];
            hit!(foe);
            exile!(foe);
            assert!(g.obj(bear).tapped);
            assert_eq!(plus(&g, bear), 1);
        }
        "Swarmyard Massacre" => {
            resolve!();
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            grave!(bot, bear, fly, rock);
            stats!(foe, 2, 2);
        }
        "Sway of the Stars" => {
            resolve!();
            assert!(g.battlefield.is_empty());
            life!(A, 7);
            life!(B, 7);
            draw!(7);
            assert_eq!(g.player(B).hand.len(), 7);
        }
        "Synthetic Destiny" => {
            resolve!();
            exile!(bear, bot);
            next(&mut g);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&v| g.obj(v).controller == A && g.is_creature(v))
                    .count(),
                2
            );
        }
        "Tail Swipe" => {
            hit!(bear, fly);
            grave!(fly);
            stats!(bear, 3, 3);
            assert_eq!(g.obj(bear).damage, 2);
        }
        "Tainted Indulgence" => {
            resolve!();
            draw!(1);
            assert_eq!(g.player(A).graveyard.len(), 4);
        }
        "Talent of the Telepath" => {
            for _ in 0..7 {
                copy_to!(B, land, Library);
            }
            resolve!(Player(B));
            assert_eq!(g.player(B).graveyard.len(), 8);
        }
        "Taste of Paradise" => {
            resolve!();
            life!(A, 43);
        }
        "Teleportal" => {
            hit!(bear);
            stats!(bear, 3, 2);
            assert!(!g.can_block(foe, bear));
        }
        "That's Rough Buddy" => {
            hit!(bear);
            assert_eq!(plus(&g, bear), 1);
        }
        "The Crowd Goes Wild" => {
            c.x = 2;
            targeted!(bear, bot);
            stats!(bear, 3, 3, Trample);
            stats!(bot, 2, 2, Trample);
        }
        "The Needs of the Many" => {
            c.sacrifice = vec![bot];
            resolve!();
            grave!(bot);
            stats!(bear, 2, 2, Indestructible, Hexproof);
        }
        "The Spot's Portal" => {
            hit!(foe);
            let x = moved(&g, foe, Library);
            assert_eq!(g.player(B).library.first(), Some(&x));
            life!(A, 38);
        }
        "Thirst for Discovery" => {
            resolve!();
            let h = g.player(A).hand.len();
            assert!((1..=2).contains(&h));
            assert_eq!(h + g.player(A).graveyard.len(), 6);
            if h == 2 {
                assert!(g
                    .player(A)
                    .graveyard
                    .iter()
                    .any(|&v| matches!(g.obj(v).card.name.as_str(), "Plains" | "Forest")));
            }
        }
        "Three Tree Battalion" => {
            let k = copy_to!(A, bear, Library);
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            moved(&g, k, Battlefield);
            assert_eq!(count(&g, A, "Runeclaw Bear"), 3);
        }
        "Three Wishes" => {
            resolve!();
            assert_eq!(g.player(A).exile.len(), 3);
            next(&mut g);
            next(&mut g);
            assert!(g.player(A).exile.is_empty());
            assert_eq!(g.player(A).graveyard.len(), 6);
        }
        "Thunderblade Charge" => {
            resolve!(Player(B));
            life!(B, 37);
        }
        "Thwip!" => {
            hit!(bear);
            stats!(bear, 4, 4, Flying);
        }
        "Tidal Bore" => {
            hit!(foe);
            assert!(g.obj(foe).tapped);
        }
        "Toils of Night and Day" => {
            hit!(foe, fly);
            assert!(g.obj(foe).tapped && g.obj(fly).tapped);
        }
        "Too Greedily, Too Deep" => {
            hit!(corpse);
            find(&g, A, "Walking Corpse");
            grave!(bot, bear, fly, rock);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Torch the Tower" => {
            hit!(fly);
            exile!(fly);
        }
        "Trade the Helm" => {
            hit!(bot, foe);
            assert_eq!(g.obj(bot).controller, B);
            assert_eq!(g.obj(foe).controller, A);
        }
        "Trickster's Stratagem" => {
            hit!(foe, bear);
            let x = moved(&g, foe, Library);
            let l = &g.player(B).library;
            assert!([l[0], l[l.len() - 2]].contains(&x));
            assert_eq!(g.player(A).graveyard.len(), 4);
        }
        "Tsabo's Decree" => {
            let f = copy_to!(B, fly, Hand);
            submit!(Player(B));
            type_choice(&mut g, "Drake");
            pass(&mut g);
            grave!(f, fly);
            field!(foe, Battlefield);
        }
        "Turbocharged Escape" => {
            let v = put_card!(A, "Renegade Freighter", Battlefield);
            resolve!();
            grave!(bear, bot, foe, fly, rock);
            assert!(g.is_creature(v));
        }
        "Unnerving Grasp" => {
            hit!(foe);
            returned!(foe);
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).controller == A && g.is_face_down(id)));
        }
        "Unstable Experiment" => {
            resolve!(Player(B), Object(bear));
            assert_eq!(g.player(B).hand.len(), 3);
            draw!(0);
            assert_eq!(g.player(A).graveyard.len(), 4);
        }
        "Unwanted Remake" => {
            hit!(foe);
            grave!(foe);
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).controller == B && g.is_face_down(id)));
        }
        "Valor Made Real" => {
            next(&mut g);
            attack(&mut g, &[foe, rock], A);
            hit!(bear);
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            act(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(bear, foe), (bear, rock)],
                },
            );
            next(&mut g);
            life!(A, 40);
        }
        "Vampire's Bite" => {
            hit!(bear);
            stats!(bear, 5, 2);
        }
        "Vanish into Memory" => {
            hit!(foe);
            let ex = moved(&g, foe, Exile);
            draw!(4);
            next(&mut g);
            advance(&mut g, None, |g| {
                g.active == A && g.step == Step::Upkeep && quiet(g)
            });
            moved(&g, ex, Battlefield);
            draw!(0);
        }
        "Venom's Hunger" => {
            hit!(foe);
            grave!(foe);
            life!(A, 42);
        }
        "Verdant Rebirth" => {
            hit!(bear);
            draw!(1);
            shock(&mut g, db, bear);
            let k = g.obj(bear).moved_to.unwrap();
            returned!(k);
            draw!(2);
        }
        "Vicious Betrayal" => {
            c.x = 1;
            c.sacrifice = vec![bot];
            hit!(bear);
            grave!(bot);
            stats!(bear, 4, 4);
        }
        "Vigean Intuition" => {
            let size = g.player(A).graveyard.len();
            submit!();
            type_choice(&mut g, "Land");
            pass(&mut g);
            draw!(1);
            assert_eq!(g.player(A).graveyard.len(), size + 4);
        }
        "Villainous Wealth" => {
            c.x = 3;
            for _ in 0..3 {
                copy_to!(B, foe, Library);
            }
            resolve!(Player(B));
            assert_eq!(g.player(B).exile.len(), 3);
        }
        "Vision Quest" => {
            let k = copy_to!(A, bot, Graveyard);
            c.x = 4;
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            let v = moved(&g, k, Battlefield);
            stats!(v, 5, 5, Haste);
        }
        "Vitality Charm" => {
            c.modes = vec![1];
            hit!(bear);
            stats!(bear, 3, 3, Trample);
        }
        "Volcanic Eruption" => {
            let f = put_card!(B, "Mountain", Battlefield);
            c.x = 1;
            hit!(f);
            grave!(f, bot, rock);
            life!(A, 39);
            life!(B, 39);
        }
        "Wail of the Nim" => {
            c.modes = vec![1];
            resolve!();
            grave!(bot, rock);
            life!(A, 39);
            life!(B, 39);
            assert_eq!(g.obj(foe).damage, 1);
        }
        "War Report" => {
            resolve!();
            life!(A, 47);
        }
        "Warping Wail" => {
            let mut token_game=g.clone();
            let mut mode=Choices::default();
            mode.modes=vec![2];
            act(&mut token_game,Action::Cast{card:src,choices:mode});
            pass(&mut token_game);
            let made=tokens(&token_game,A);
            assert_eq!(made.len(),1);
            assert_stats(&token_game,made[0],1,1,&[]);
            assert!(subtype(&token_game,made[0],"Scion"));
            c.modes = vec![0];
            hit!(rock);
            exile!(rock);
        }
        "Widespread Brutality" => {
            resolve!();
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            stats!(ts[0], 2, 2);
            grave!(bear, bot, fly, rock);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Winged Portent" => {
            copy_to!(A, fly, Battlefield);
            resolve!();
            draw!(1);
        }
        "Winnowing" => {
            resolve!();
            for p in [A, B] {
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).controller == p && g.is_creature(i))
                        .count(),
                    1
                );
            }
        }
        "Wish" => {
            let x = copy_to!(A, bear, Sideboard);
            let y = copy_to!(A, bot, Sideboard);
            assert!(!g.may_play_outside(A, x));
            resolve!();
            assert!(g.may_play_outside(A, x));
            play(&mut g, x);
            assert_eq!(count(&g, A, "Runeclaw Bear"), 2);
            assert!(!g.may_play_outside(A, y));
        }
        "Worst Fears" => {
            mana(&mut g, db, A);
            resolve!(Player(B));
            assert!(!g.controls_player(A, B));
            next(&mut g);
            assert!(g.controls_player(A, B));
            next(&mut g);
            assert!(!g.controls_player(A, B));
        }
        "You Come to a River" => {
            c.modes = vec![0];
            hit!(foe);
            returned!(foe);
        }
        "Your Fate Ends Here" => {
            submit!(Object(foe));
            advance(&mut g, None, |g| {
                quiet(g)
                    || matches!(
                        g.pending(),
                        Decision::Arrange {
                            purpose: Purpose::Surveil,
                            ..
                        }
                    )
            });
            assert!(!quiet(&g));
            pass(&mut g);
            grave!(foe);
        }
        "Zero Point Ballad" => {
            c.x = 2;
            resolve!();
            grave!(bear, bot, fly, rock);
            field!(foe, Battlefield);
            life!(A, 38);
        }
        "Animist's Might" | "Polliwallop" => {
            hit!(bear, foe);
            grave!(foe);
            stats!(bear, 2, 2);
        }
        "Boon of Erebos" | "Butcher's Glee" | "Necrobite" | "Unnatural Endurance" => {
            hit!(bear);
            match n {
                "Butcher's Glee" => stats!(bear, 5, 2, Lifelink),
                "Necrobite" => stats!(bear, 2, 2, Deathtouch),
                _ => stats!(bear, 4, 2),
            };
            if n == "Boon of Erebos" {
                life!(A, 38);
            }
            shock(&mut g, db, bear);
            field!(bear, Battlefield);
            assert!(g.obj(bear).tapped);
            assert_eq!(g.obj(bear).damage, 0);
        }
        "Eject the Warp Core"
        | "Stomped by the Foot"
        | "Vayne's Treachery"
        | "Tomb Hex"
        | "Tribute to Urborg" => {
            hit!(foe);
            stats!(foe, 2, 2);
            next(&mut g);
            stats!(foe, 4, 4);
        }
        "Take the Fall" | "Timely Interference" => {
            hit!(foe);
            stats!(foe, 3, 4);
            draw!(1);
        }
        "Ambitious Assault" | "Outlaws' Fury" | "Warhost's Frenzy" => {
            resolve!();
            stats!(bear, 4, 2);
            stats!(bot, 3, 1);
            stats!(foe, 4, 4);
            next(&mut g);
            stats!(bear, 2, 2);
        }
        "Break of Day" | "Steeling Stance" | "Strength of Night" => {
            resolve!();
            stats!(bear, 3, 3);
            stats!(bot, 2, 2);
            stats!(foe, 4, 4);
        }
        "And They Shall Know No Fear"
        | "Crippling Fear"
        | "Defensive Maneuvers"
        | "Distant Melody"
        | "Extinction"
        | "Harmonized Crescendo"
        | "Kindred Charge"
        | "Kindred Dominance"
        | "Kindred Summons"
        | "Luminescent Rain"
        | "Pack's Disdain"
        | "Pact of the Serpent"
        | "Raise the Palisade"
        | "Roar of the Crowd"
        | "Standardize"
        | "Tribal Unity"
        | "Witch's Vengeance" => {
            if n == "Kindred Summons" {
                copy_to!(A, bear, Library);
            }
            if n == "Tribal Unity" {
                c.x = 2;
            }
            match n {
                "Pack's Disdain" => submit!(Object(foe)),
                "Pact of the Serpent" => submit!(Player(A)),
                "Roar of the Crowd" => submit!(Player(B)),
                _ => submit!(),
            }
            type_choice(&mut g, "Bear");
            pass(&mut g);
            match n {
                "And They Shall Know No Fear" => {
                    stats!(bear, 3, 2, Indestructible);
                    stats!(bot, 1, 1);
                }
                "Crippling Fear" => {
                    stats!(bear, 2, 2);
                    stats!(foe, 1, 1);
                    grave!(bot, fly, rock);
                }
                "Defensive Maneuvers" => {
                    stats!(bear, 2, 6);
                    stats!(bot, 1, 1);
                }
                "Distant Melody" | "Harmonized Crescendo" => draw!(1),
                "Extinction" | "Witch's Vengeance" => {
                    grave!(bear);
                    field!(bot, Battlefield);
                    field!(foe, Battlefield);
                }
                "Kindred Charge" => {
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 1);
                    stats!(ts[0], 2, 2, Haste);
                    assert!(subtype(&g, ts[0], "Bear"));
                    next(&mut g);
                    assert!(tokens(&g, A).is_empty());
                }
                "Kindred Dominance" => {
                    grave!(bot, foe, fly, rock);
                    stats!(bear, 2, 2);
                }
                "Kindred Summons" => assert_eq!(count(&g, A, "Runeclaw Bear"), 2),
                "Luminescent Rain" => life!(A, 42),
                "Pack's Disdain" => stats!(foe, 3, 3),
                "Pact of the Serpent" => {
                    draw!(1);
                    life!(A, 39);
                }
                "Raise the Palisade" => {
                    returned!(bot, foe, fly, rock);
                    stats!(bear, 2, 2);
                }
                "Roar of the Crowd" => life!(B, 39),
                "Standardize" => {
                    assert!(subtype(&g, bot, "Bear") && subtype(&g, foe, "Bear"));
                    next(&mut g);
                    assert!(!subtype(&g, bot, "Bear"));
                }
                "Tribal Unity" => {
                    stats!(bear, 4, 4);
                    stats!(bot, 1, 1);
                }
                _ => unreachable!(),
            }
        }
        "Eelectrocute" | "Punishing Fire" => {
            resolve!(Player(B));
            life!(B, 38);
        }
        "Chandra's Triumph" | "Draconic Roar" | "Dragon's Fire" | "Invasive Maneuvers"
        | "Shove Aside" | "Take Out the Trash" => {
            hit!(foe);
            assert_eq!(g.obj(foe).damage, 3);
            field!(foe, Battlefield);
        }
        "Cindercone Smite" | "Frost Bite" => {
            hit!(foe);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Flame Discharge" | "Stonesplitter Bolt" | "Street Spasm" => {
            c.x = 3;
            hit!(foe);
            assert_eq!(g.obj(foe).damage, 3);
        }
        "Hellish Sideswipe" | "Lethal Throwdown" | "Silence the Echo" => {
            c.sacrifice = vec![bot];
            hit!(foe);
            grave!(bot, foe);
        }
        "Game Over" | "Hour of Revelation" | "Planar Outburst" | "Sunscour" => {
            resolve!();
            grave!(bear, bot, foe, fly, rock);
            field!(land, Battlefield);
            field!(island, Battlefield);
        }
        "Mogg Infestation" | "Overwhelming Forces" | "Rain of Daggers" => {
            resolve!(Player(B));
            grave!(foe, fly, rock);
            field!(bear, Battlefield);
            match n {
                "Mogg Infestation" => {
                    let ts = tokens(&g, B);
                    assert_eq!(ts.len(), 6);
                    assert!(ts.iter().all(|&v| subtype(&g, v, "Goblin")));
                }
                "Overwhelming Forces" => draw!(3),
                _ => life!(A, 34),
            }
        }
        "Cataclysmic Prospecting" | "Cave-In" => {
            if n == "Cataclysmic Prospecting" {
                c.x = 2;
            }
            resolve!();
            grave!(bear, bot, fly, rock);
            assert_eq!(g.obj(foe).damage, 2);
            if n == "Cave-In" {
                life!(A, 38);
                life!(B, 38);
            }
        }
        "Assassin's Ink"
        | "Chain Assassination"
        | "Horobi's Whisper"
        | "Malicious Affliction"
        | "Poison the Cup"
        | "Shredder's Technique" => {
            hit!(foe);
            grave!(foe);
            field!(fly, Battlefield);
            draw!(0);
        }
        "Electro's Bolt" | "Incinerating Blast" | "Kamahl's Sledge" | "Wrath of the Bloodmane" => {
            hit!(foe);
            grave!(foe);
            assert!(g.obj(foe).damage >= 4);
        }
        "Runic Shot" | "Swift Reckoning" => {
            assert!(g
                .check_action(A, &Action::cast(src, vec![Object(foe)]))
                .is_err());
            tap(&mut g, foe);
            hit!(foe);
            grave!(foe);
        }
        "Helicarrier Strike" | "Osseous Exhale" | "Razor Rings" | "Sonar Strike" => {
            attack(&mut g, &[fly], A);
            hit!(fly);
            grave!(fly);
            if n == "Razor Rings" {
                life!(A, 42);
            }
        }
        "Boros Fury-Shield" | "Inquisitor's Snare" | "Heavy Fog" => {
            attack(&mut g, &[foe], A);
            if n == "Heavy Fog" {
                resolve!();
            } else {
                hit!(foe);
            }
            next(&mut g);
            life!(A, 40);
            field!(foe, Battlefield);
        }
        "Call the Coppercoats"
        | "Command the Stage"
        | "Conqueror's Pledge"
        | "Distract the Guards"
        | "Endless Ranks of HYDRA"
        | "Exotic Pets"
        | "Gorilla Tactics"
        | "Mammoth Bellow"
        | "Midnight Mayhem"
        | "Rise of the Dread Marn"
        | "Serpentine Curve"
        | "Summon the School"
        | "Visionary's Dance"
        | "Wurmcalling" => {
            let (num, p, t, kind) = match n {
                "Call the Coppercoats" => (3, 1, 1, "Soldier"),
                "Command the Stage" => (1, 2, 2, "Wizard"),
                "Conqueror's Pledge" => (6, 1, 1, "Kor"),
                "Distract the Guards" => (3, 1, 1, "Rogue"),
                "Endless Ranks of HYDRA" => (1, 2, 1, "Villain"),
                "Exotic Pets" => (2, 1, 1, "Fish"),
                "Gorilla Tactics" => (1, 2, 2, "Gorilla"),
                "Mammoth Bellow" => (1, 5, 5, "Elephant"),
                "Midnight Mayhem" => (3, 1, 1, "Gremlin"),
                "Rise of the Dread Marn" => {
                    shock(&mut g, db, rock);
                    (1, 2, 2, "Zombie")
                }
                "Serpentine Curve" => (1, 2, 2, "Fractal"),
                "Summon the School" => (2, 1, 1, "Merfolk"),
                "Visionary's Dance" => (2, 3, 3, "Elemental"),
                "Wurmcalling" => {
                    c.x = 3;
                    (1, 3, 3, "Wurm")
                }
                _ => unreachable!(),
            };
            if n == "Call the Coppercoats" {
                resolve!(Player(B));
            } else {
                resolve!();
            }
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), num);
            for v in ts {
                assert!(subtype(&g, v, kind));
                stats!(v, p, t);
                match kind {
                    "Fish" => assert!(!g.can_block(foe, v)),
                    "Gremlin" => stats!(v, p, t, Menace, Haste, Lifelink),
                    "Villain" => stats!(v, p, t, Menace),
                    "Elemental" => stats!(v, p, t, Flying),
                    "Fractal" => assert_eq!(plus(&g, v), 2),
                    _ => (),
                }
            }
        }
        "Brush Off"
        | "Corrupted Resolve"
        | "Counterflux"
        | "Double Negative"
        | "Fierce Guardianship"
        | "Foil"
        | "Geistlight Snare"
        | "Glorious Gale"
        | "Invasive Surgery"
        | "Louisoix's Sacrifice"
        | "Minamo's Meddling"
        | "Precise Redaction"
        | "Reject Imperfection"
        | "Spell Contortion"
        | "Spell Stutter"
        | "Teferi's Response" => {
            if g.active == A {
                next(&mut g);
            }
            if n == "Louisoix's Sacrifice" {
                mana(&mut g, db, A);
                c.additional = 1;
            }
            if n == "Corrupted Resolve" {
                g.dev(DevOp::PlayerCounters {
                    player: B,
                    kind: CounterKind::Named("POISON".into()),
                    delta: 1,
                })
                .unwrap();
            }
            let other = match n {
                "Invasive Surgery" | "Fierce Guardianship" | "Louisoix's Sacrifice" => {
                    mana(&mut g, db, B);
                    put_card!(B, "Divination", Hand)
                }
                "Precise Redaction" => {
                    mana(&mut g, db, B);
                    copy_to!(B, corpse, Hand)
                }
                "Counterflux" => {
                    mana(&mut g, db, B);
                    copy_to!(B, bear, Hand)
                }
                "Teferi's Response" => {
                    mana(&mut g, db, B);
                    put_card!(B, "Stone Rain", Hand)
                }
                _ => g.player(B).hand[0],
            };
            let before = g.player(A).hand.len();
            act(
                &mut g,
                Action::cast(
                    other,
                    if n == "Teferi's Response" {
                        vec![Object(land)]
                    } else {
                        vec![]
                    },
                ),
            );
            let target = g.obj(other).moved_to.unwrap();
            advance(&mut g, None, |g| g.pending().player() == Some(A));
            submit!(Object(target));
            if n == "Counterflux" {
                assert!(g.spell_uncounterable(g.obj(src).moved_to.unwrap()));
            }
            pass(&mut g);
            grave!(target);
            if n == "Teferi's Response" {
                field!(land, Battlefield);
                draw!(before + 1);
            }
        }
        "Mysteries of the Deep"
        | "Sphinx's Approach"
        | "Unexplained Vision"
        | "Urban Evolution" => {
            resolve!();
            draw!(
                if matches!(n, "Mysteries of the Deep" | "Sphinx's Approach") {
                    2
                } else {
                    3
                }
            );
            returned!(top);
        }
        "Arterial Flow" | "Cabal Conditioning" | "Heartless Pillage" | "Psychic Whorl" => {
            if n == "Arterial Flow" {
                resolve!();
            } else {
                resolve!(Player(B));
            }
            assert!(g.player(B).hand.is_empty());
            assert_eq!(g.player(B).graveyard.len(), 3);
        }
        "Humiliate" | "Reckoner Shakedown" | "Unmask" => {
            let x = copy_to!(B, bear, Hand);
            submit!(Player(B));
            advance(&mut g, Some(Object(x)), quiet);
            grave!(x);
            if n == "Humiliate" {
                assert_eq!(plus(&g, bear) + plus(&g, bot), 1);
            }
        }
        "Skullscorch" | "Tyrannize" => {
            resolve!(Player(B));
            life!(B, 40);
            assert!(g.player(B).hand.is_empty());
        }
        "Caravan Vigil" | "Ruin in Their Wake" => {
            let f = copy_to!(A, land, Library);
            submit!();
            advance(&mut g, Some(Object(f)), quiet);
            returned!(f);
            draw!(1);
        }
        "Failed Fording" | "Press the Enemy" | "Rona's Vortex" | "Serum Snare" => {
            hit!(foe);
            returned!(foe);
            field!(fly, Battlefield);
        }
        "Graveyard Shift"
        | "Heroic Return"
        | "Return Upon the Tide"
        | "Scrounge for Eternity"
        | "Sheoldred's Restoration"
        | "Too Evil to Stay Dead" => {
            if n == "Scrounge for Eternity" {
                c.sacrifice = vec![bot];
            }
            hit!(corpse);
            find(&g, A, "Walking Corpse");
            if n == "Scrounge for Eternity" {
                grave!(bot);
                assert!(tokens(&g, A).iter().any(|&i| subtype(&g, i, "Lander")));
            }
            if n == "Sheoldred's Restoration" {
                life!(A, 38);
                assert_eq!(g.player(A).exile.len(), 1);
            }
        }
        "Legions to Ashes" | "Ride's End" => {
            hit!(foe);
            exile!(foe);
            field!(fly, Battlefield);
        }
        "Echo of Eons" | "Emergency Powers" => {
            resolve!();
            draw!(7);
            assert_eq!(g.player(B).hand.len(), 7);
            assert!(g.player(B).graveyard.is_empty());
            assert_eq!(
                g.player(A).exile.len(),
                match n {
                    "Diminishing Returns" => 10,
                    "Emergency Powers" => 1,
                    _ => 0,
                }
            );
        }
        "Hour of Promise" | "Vastwood Surge" => {
            let f = copy_to!(A, land, Library);
            let m = copy_to!(A, island, Library);
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });
            act(&mut g, Action::PickCards { cards: vec![f, m] });
            pass(&mut g);
            let moved_to = [f, m].map(|i| g.obj(i).moved_to.unwrap());
            let lands: Vec<_> = moved_to
                .into_iter()
                .filter(|&i| g.obj(i).zone == Battlefield && g.obj(i).tapped)
                .collect();
            if n == "Flare of Cultivation" {
                assert_eq!(lands.len(), 1);
                draw!(1);
            } else {
                assert_eq!(lands.len(), 2);
            }
        }
        "Blossoming Calm" | "Gilded Light" => {
            let x = copy_to!(B, bolt, Hand);
            mana(&mut g, db, B);
            let aimed = Action::cast(x, vec![Player(A)]);
            let mut base = g.clone();
            act(&mut base, Action::Pass);
            assert!(base.check_action(B, &aimed).is_ok());
            resolve!();
            act(&mut g, Action::Pass);
            assert!(g.check_action(B, &aimed).is_err());
            assert!(g.check_action(B, &Action::cast(x, vec![Player(B)])).is_ok());
            if n == "Blossoming Calm" {
                life!(A, 42);
                assert_eq!(g.player(A).exile.len(), 1);
            }
        }
        "Chant of Vitu-Ghazi" | "Serene Sunset" => {
            attack(&mut g, &[bear], B);
            if n == "Serene Sunset" {
                c.x = 1;
                hit!(bear);
            } else {
                resolve!();
            }
            next(&mut g);
            life!(B, 40);
            if n == "Chant of Vitu-Ghazi" {
                life!(A, 42);
            }
        }
        "Encircling Fissure" | "Obscuring Haze" => {
            next(&mut g);
            attack(&mut g, &[foe], A);
            if n == "Encircling Fissure" {
                resolve!(Player(B));
            } else {
                resolve!();
            }
            next(&mut g);
            life!(A, 40);
        }
        "First Day of Class" | "Glimpse of Nature" => {
            resolve!();
            let k = copy_to!(A, bot, Hand);
            cast(&mut g, k, vec![]);
            if n == "Glimpse of Nature" {
                draw!(1);
                returned!(top);
            } else {
                let v = g.obj(g.obj(k).moved_to.unwrap()).moved_to.unwrap();
                stats!(v, 2, 2, Haste);
            }
        }
        "Consult the Star Charts"
        | "Glimpse the Cosmos"
        | "Pillage the Bog"
        | "Follow the Lumarets"
        | "There's Coffee in that Nebula"
        | "Pattern Buffer Preservation" => {
            let k = copy_to!(A, bear, Library);
            submit!();
            advance(&mut g, Some(Object(k)), quiet);
            returned!(k);
            draw!(1);
            if n == "Pattern Buffer Preservation" {
                grave!(top);
            }
        }
        "Erratic Explosion" | "Erratic Mutation" => {
            copy_to!(A, fly, Library);
            copy_to!(A, land, Library);
            if n == "Erratic Explosion" {
                resolve!(Player(B));
                life!(B, 37);
            } else {
                hit!(foe);
                stats!(foe, 7, 1);
            }
        }
        "Blatant Thievery"
        | "In Thrall to the Pit"
        | "Kari Zev's Expertise"
        | "Mass Mutiny"
        | "Price of Loyalty"
        | "Ritual of the Machine"
        | "Traumatic Prank" => {
            tap(&mut g, foe);
            if n == "Ritual of the Machine" {
                c.sacrifice = vec![bot];
            }
            hit!(foe);
            assert_eq!(g.obj(foe).controller, A);
            let permanent = matches!(n, "Blatant Thievery" | "Ritual of the Machine");
            if !permanent {
                assert!(!g.obj(foe).tapped);
                assert!(kw(&g, foe, Keyword::Haste));
            }
            next(&mut g);
            assert_eq!(g.obj(foe).controller, if permanent { A } else { B });
            if n == "Traumatic Prank" {
                life!(B, 39);
                assert!(kw(&g, foe, Keyword::Haste));
            }
        }
        "Liliana's Triumph" | "Warren Weirding" | "Imperial Edict" => {
            if n == "Liliana's Triumph" {
                submit!();
            } else {
                submit!(Player(B));
            }
            advance(&mut g, Some(Object(foe)), quiet);
            grave!(foe);
            field!(fly, Battlefield);
            assert_eq!(g.player(B).graveyard.len(), 2);
        }
        "Scent of Cinder" | "Scent of Ivy" | "Scent of Jasmine" | "Scent of Nightshade" => {
            let k = match n {
                "Scent of Cinder" => copy_to!(A, bolt, Hand),
                "Scent of Ivy" => copy_to!(A, bear, Hand),
                "Scent of Jasmine" => put_card!(A, "Savannah Lions", Hand),
                _ => copy_to!(A, corpse, Hand),
            };
            match n {
                "Scent of Cinder" => submit!(Player(B)),
                "Scent of Ivy" => submit!(Object(bear)),
                "Scent of Jasmine" => submit!(),
                _ => submit!(Object(foe)),
            }
            advance(&mut g, Some(Object(k)), quiet);
            field!(k, Hand);
            match n {
                "Scent of Cinder" => life!(B, 39),
                "Scent of Ivy" => stats!(bear, 3, 3),
                "Scent of Jasmine" => life!(A, 42),
                _ => stats!(foe, 3, 3),
            }
        }
        "Deflecting Swat" | "Divert" | "Meddle" | "Misdirection" | "Rebound" => {
            let aimed = if n == "Meddle" {
                Object(bear)
            } else {
                Player(A)
            };
            let change = if n == "Meddle" {
                Object(foe)
            } else {
                Player(B)
            };
            let x = g.player(B).hand[0];
            act(&mut g, Action::cast(x, vec![aimed]));
            let item = g.obj(x).moved_to.unwrap();
            advance(&mut g, None, |g| g.pending().player() == Some(A));
            submit!(Object(item));
            advance(&mut g, Some(change), quiet);
            life!(A, 40);
            if n == "Meddle" {
                stats!(bear, 2, 2);
                assert_eq!(g.obj(foe).damage, 2);
            } else {
                life!(B, 38);
            }
        }
        "Last One Standing" | "The Nipton Lottery" => {
            resolve!();
            let v: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&i| g.is_creature(i))
                .collect();
            assert_eq!(v.len(), 1);
            if n == "The Nipton Lottery" {
                assert_eq!(g.obj(v[0]).controller, A);
                assert!(kw(&g, v[0], Keyword::Haste));
            }
        }
        "Roots of Wisdom" | "Say Its Name" | "Something Worth Saving" => {
            let k = copy_to!(A, land, Library);
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });
            let m = moved(&g, k, Graveyard);
            advance(&mut g, Some(Object(m)), quiet);
            returned!(m);
            draw!(1);
            if n == "Something Worth Saving" {
                life!(A, 41);
            }
        }
        "Dual Strike" | "Repeated Reverberation" => {
            resolve!();
            mana(&mut g, db, A);
            let v = put_card!(A, "Divination", Hand);
            cast(&mut g, v, vec![]);
            draw!(if n == "Dual Strike" { 4 } else { 6 });
        }
        "Disrupt Decorum" | "Fast Forward" | "Taunt from the Rampart" => {
            resolve!();
            if n == "Taunt from the Rampart" {
                assert!(!g.can_block(foe, bear));
            }
            next(&mut g);
            next(&mut g);
            life!(A, 33);
        }
        "Molten Duplication" | "Twinflame" => {
            hit!(bear);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            let v = ts[0];
            stats!(v, 2, 2, Haste);
            assert_eq!(g.obj(v).card.name, "Runeclaw Bear");
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "Earthbending Lesson" | "Rockalanche" => {
            let forest = count(&g, A, "Forest") as i32;
            hit!(land);
            let p = if n == "Rockalanche" { forest } else { 4 };
            stats!(land, p, p, Haste);
            assert_eq!(plus(&g, land), p);
            mana(&mut g, db, A);
            let x = put_card!(A, "Murder", Hand);
            cast(&mut g, x, vec![Object(land)]);
            let v = g.obj(land).moved_to.unwrap();
            let back = moved(&g, v, Battlefield);
            assert!(g.obj(back).tapped && !g.is_creature(back));
        }
        "Flare of Duplication" | "Force of Rowan" => {
            mana(&mut g, db, A);
            let k = put_card!(A, "Divination", Hand);
            act(&mut g, Action::cast(k, vec![]));
            let v = g.obj(k).moved_to.unwrap();
            hit!(v);
            draw!(4);
        }
        "Full Throttle" | "Fury of the Horde" => {
            resolve!();
            let turn = g.turn;
            let mut total = 0;
            for _ in 0..150 {
                if g.turn > turn {
                    break;
                }
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    total += 1;
                }
                let v = mtg_engine::scenario::default_answer(&g).unwrap().1;
                act(&mut g, v);
            }
            assert_eq!(total, if n == "Full Throttle" { 3 } else { 2 });
        }
        "Flameshot" | "Pyrokinesis" => {
            hit!(foe);
            if n == "Pyrokinesis" {
                grave!(foe);
            } else {
                assert_eq!(g.obj(foe).damage, 3);
            }
        }
        "Crashing Footfalls" | "Living End" | "Resurgent Belief" => {
            let e = put_card!(A, "Glorious Anthem", Graveyard);
            mana(&mut g, db, A);
            activate(&mut g, src, &[]);
            let ex = moved(&g, src, Exile);
            let t = match n {
                "Living End" => 3,
                "Crashing Footfalls" => 4,
                _ => 2,
            };
            for k in (1..=t).rev() {
                assert_eq!(
                    g.obj(ex).counters.get(&CounterKind::Named("TIME".into())),
                    Some(&k)
                );
                next(&mut g);
                let t0 = g.turn;
                advance(&mut g, None, |g| {
                    g.cast_window().is_some() || (g.turn > t0 && g.step == Step::Main1 && quiet(g))
                });
                if k == 1 {
                    accept_cast(&mut g);
                    advance(&mut g, Some(Object(bolt)), quiet);
                }
            }
            match n {
                "Living End" => {
                    grave!(bear, bot, foe, fly, rock);
                    for id in [corpse, dead] {
                        let ex = g.obj(id).moved_to.unwrap();
                        moved(&g, ex, Battlefield);
                    }
                }
                "Crashing Footfalls" => {
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 2);
                    for id in ts {
                        stats!(id, 4, 4, Trample);
                        assert!(subtype(&g, id, "Rhino"));
                    }
                }
                _ => {
                    moved(&g, e, Battlefield);
                }
            }
        }
        "Aether Spike" | "Scent of Brine" => {
            mana(&mut g, db, B);
            let x = copy_to!(B, bear, Hand);
            let blue = copy_to!(A, fly, Hand);
            if g.active == A {
                next(&mut g);
            }
            act(&mut g, Action::cast(x, vec![]));
            let v = moved(&g, x, Stack);
            advance(&mut g, None, |g| g.pending().player() == Some(A));
            submit!(Object(v));
            if n == "Aether Spike" {
                advance(&mut g, None, |g| {
                    matches!(g.pending(), Decision::PickNumber { .. }) || quiet(g)
                });
                let energy = CounterKind::Named("ENERGY".into());
                assert_eq!(g.player_counter(A, &energy), 2);
                act(&mut g, Action::PickNumber { n: 2 });
                assert_eq!(g.player_counter(A, &energy), 0);
            }
            advance(&mut g, Some(Object(blue)), quiet);
            grave!(v);
        }
        "Reap" => {
            let ours = copy_to!(A, bear, Graveyard);
            let valid = |t| Action::Cast {
                card: src,
                choices: Choices {
                    targets: vec![vec![Player(B)], t],
                    ..Choices::default()
                },
            };
            assert!(g
                .clone()
                .submit(A, valid(vec![Object(corpse), Object(bolt), Object(ours)]))
                .is_err());
            assert!(g.clone().submit(A, valid(vec![Object(dead)])).is_err());
            let pair = valid(vec![Object(corpse), Object(bolt)]);
            assert!(g.legal_actions_of_card(A,src).into_iter().any(|a| matches!(a,Action::Cast{choices,..} if choices.targets==vec![vec![Player(B)],vec![Object(corpse),Object(bolt)]])));
            act(&mut g, pair);
            pass(&mut g);
            returned!(corpse, bolt);
            field!(ours, Graveyard);
            field!(dead, Graveyard);
            draw!(2);
        }
        "Ride Down" => {
            assert!(!casting(&g, A, src));
            attack(&mut g, &[bear, bot], B);
            block!(foe, bear);
            assert!(!kw(&g, bear, Keyword::Trample));
            hit!(foe);
            grave!(foe);
            stats!(bear, 2, 2, Trample);
            assert!(!kw(&g, bot, Keyword::Trample));
            advance(&mut g, None, |g| g.step == Step::Main2 && quiet(g));
            life!(B, 37);
            next(&mut g);
            assert!(!kw(&g, bear, Keyword::Trample));
        }
        "Spoils of Evil" => super::active::spoils211(db, "Spoils of Evil"),
        "Visions of Dread" => {
            let wing = g.player(B).graveyard[1];
            submit!(Player(B));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });
            let Decision::PickCards {
                player,
                options,
                min,
                max,
                ..
            } = g.pending()
            else {
                panic!("missing choice")
            };
            assert_eq!((player, min, max), (B, 1, 1));
            assert!(options.contains(&dead) && options.contains(&wing) && options.len() == 2);
            choose(&mut g, wing);
            pass(&mut g);
            let card = moved(&g, wing, Battlefield);
            assert_eq!((g.obj(card).controller, g.obj(card).owner), (A, B));
            field!(dead, Graveyard);
            mana(&mut g, db, A);
            let fb = g.obj(g.obj(src).moved_to.unwrap()).moved_to.unwrap();
            let action = g
                .legal_actions_of_card(A, fb)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("flashback");
            act(&mut g, action);
            advance(&mut g, Some(Object(dead)), quiet);
            let back = moved(&g, dead, Battlefield);
            assert_eq!((g.obj(back).controller, g.obj(back).owner), (A, B));
            moved(&g, g.obj(fb).moved_to.unwrap(), Exile);
        }
        "Profane Tutor" => {
            assert!(!casting(&g, A, src));
            let a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("suspend");
            act(&mut g, a);
            let id = moved(&g, src, Exile);
            let time = |g: &Game| {
                g.obj(id)
                    .counters
                    .get(&CounterKind::Named("TIME".into()))
                    .copied()
                    .unwrap_or(0)
            };
            assert_eq!(time(&g), 2);
            next(&mut g);
            next(&mut g);
            assert_eq!(time(&g), 1);
            advance(&mut g, None, |g| g.cast_window().is_some());
            assert_eq!(g.cast_window().unwrap().card, id);
            assert_eq!(time(&g), 0);
            let chosen = g.player(A).library[3];
            accept_cast(&mut g);
            choose(&mut g, chosen);
            pass(&mut g);
            returned!(chosen);
            assert!(g.battlefield.iter().all(|&i| !g.obj(i).tapped));
        }
        "Tears of Rage" => {
            let spare = copy_to!(A, bear, Battlefield);
            assert!(!casting(&g, A, src));
            attack(&mut g, &[bear, bot], B);
            resolve!();
            stats!(bear, 4, 2);
            stats!(bot, 3, 1);
            stats!(spare, 2, 2);
            advance(&mut g, None, |g| g.step == Step::Main2 && quiet(g));
            field!(bear, Battlefield);
            field!(bot, Battlefield);
            advance(&mut g, None, |g| g.step == Step::End && quiet(g));
            grave!(bear, bot);
            field!(spare, Battlefield);
        }
        "Wake the Dead" => {
            let wing = g.player(A).graveyard[2];
            assert!(!casting(&g, A, src));
            advance(&mut g, None, |g| {
                g.step == Step::BeginCombat && g.pending().player() == Some(A)
            });
            c.x = 2;
            targeted!(corpse, wing);
            let x = moved(&g, corpse, Battlefield);
            let y = moved(&g, wing, Battlefield);
            advance(&mut g, None, |g| g.step == Step::Main2 && quiet(g));
            field!(x, Battlefield);
            field!(y, Battlefield);
            advance(&mut g, None, |g| g.step == Step::End && quiet(g));
            grave!(x, y);
            field!(bear, Battlefield);
        }
        "Mark for Death" => {
            tap(&mut g, foe);
            hit!(foe);
            assert!(!g.obj(foe).tapped);
            assert!(g.cant_block(fly) && g.cant_block(rock) && !g.cant_block(foe));
            attack(&mut g, &[bear], B);
            assert!(g.can_block(foe, bear));

            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            for id in [fly, rock] {
                assert!(g
                    .clone()
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(id, bear)]
                        }
                    )
                    .is_err());
            }
            act(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(foe, bear)],
                },
            );
            next(&mut g);
            grave!(bear);
            assert!(!g.cant_block(fly) && !g.cant_block(rock));
        }
        "Glyph of Doom" => {
            let wall = find(&g, B, "Wall of Wood");
            attack(&mut g, &[bear, bot], B);
            block!(wall, bear);
            hit!(wall);
            field!(bear, Battlefield);
            advance(&mut g, None, |g| g.step == Step::EndCombat && quiet(g));
            grave!(bear);
            field!(bot, Battlefield);
            field!(wall, Battlefield);
        }
        "Storm King's Thunder" => {
            setup(&mut g, db, "Mountain", A, 2);
            // The later spell has its own X. It cannot determine the number
            // of copies, even when Thunder was cast with X equal to zero.
            for x in 0..=1 {
                let mut h = g.clone();
                let blaze = put(&mut h, db, A, "Blaze", Hand);
                act(&mut h, Action::Cast {
                    card: src,
                    choices: Choices { x, ..Choices::default() },
                });
                pass(&mut h);
                act(&mut h, Action::Cast {
                    card: blaze,
                    choices: Choices {
                        x: 2,
                        targets: vec![vec![Player(B)]],
                        ..Choices::default()
                    },
                });
                advance(&mut h, Some(Player(B)), quiet);
                assert_eq!(h.player(B).life, 40 - 2 * (1 + x as i32));
            }
            let extra = copy_to!(A, bolt, Hand);
            let shock = g.player(A).hand[1];
            c.x = 2;
            resolve!();
            act(&mut g, Action::cast(shock, vec![Player(B)]));
            advance(&mut g, Some(Player(B)), quiet);
            life!(B, 34);
            cast(&mut g, extra, vec![Player(B)]);
            life!(B, 32);
        }
        "Entrust the Spark" => {
            let old = find(&g, A, "Davriel, Rogue Shadowmage");
            let replacement = *g
                .player(A)
                .library
                .iter()
                .find(|&&id| g.obj(id).card.name == "Jace, Memory Adept")
                .unwrap();
            let mut declined = g.clone();
            cast(&mut declined, src, vec![]);
            assert_eq!(declined.obj(old).zone, Battlefield);
            assert_eq!(declined.obj(replacement).zone, Library);
            submit!();
            advance(&mut g, None, |g| {
                !matches!(g.pending(), Decision::Priority { .. }) || quiet(g)
            });
            if matches!(g.pending(), Decision::PickOptions { .. }) {
                act(&mut g, Action::yes(true));
            }
            advance(&mut g, Some(Object(old)), |g| {
                matches!(g.pending(),Decision::PickCards{ref options,..}if options.contains(&replacement))
                    || quiet(g)
            });
            if !quiet(&g) {
                choose(&mut g, replacement);
            }
            pass(&mut g);
            grave!(old);
            moved(&g, replacement, Battlefield);
        }
        "Grave Studies" => {
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
                mtgb_sa::catalog_db(&[]),
            )));
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });
            let made = find(&g, A, "Teacher's Pest");
            assert!(!g.obj(made).token);
            choose(&mut g, bot);
            choose(&mut g, rock);
            pass(&mut g);
            grave!(bot, rock);
            field!(made, Battlefield);
        }
        "Harsh Mercy" => {
            submit!();
            type_choice(&mut g, "Bear");
            type_choice(&mut g, "Drake");
            pass(&mut g);
            field!(bear, Battlefield);
            field!(fly, Battlefield);
            grave!(bot, foe, rock);
        }
        "Patriarch's Bidding" => {
            let theirs = g.player(B).graveyard[1];
            let missed = g.player(B).graveyard[2];
            submit!();
            type_choice(&mut g, "Zombie");
            type_choice(&mut g, "Bear");
            pass(&mut g);
            for (id, p) in [(corpse, A), (theirs, B), (dead, B)] {
                let c = moved(&g, id, Battlefield);
                assert_eq!(g.obj(c).controller, p);
            }
            field!(missed, Graveyard);
        }
        "Stronghold Gambit" => {
            let mine = g.player(A).hand[1];
            let other = g.player(B).hand[2];
            submit!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
            });

            assert_eq!(g.pending().player(), Some(B));
            choose(&mut g, other);
            pass(&mut g);
            field!(mine, Hand);
            let made = moved(&g, other, Battlefield);
            assert_eq!(g.obj(made).controller, B);
        }
        "Stick Together" => {
            let mage = find(&g, A, "Prodigal Sorcerer");
            let warrior = find(&g, B, "Abzan Guide");
            submit!();
            choose(&mut g, mage);
            choose(&mut g, warrior);
            pass(&mut g);
            field!(mage, Battlefield);
            field!(warrior, Battlefield);
            grave!(bear, bot, rock, fly, foe);
        }
        "Mnemonic Deluge" => {
            submit!(Object(bolt));
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::CastCard,
                        ..
                    }
                ) || quiet(g)
            });
            let exiled = moved(&g, bolt, Exile);
            choose(&mut g, exiled);
            for _ in 0..3 {
                assert!(matches!(
                    g.pending(),
                    Decision::PickTargets {
                        player: A,
                        purpose: Purpose::CastTargets,
                        ..
                    }
                ));
                act(
                    &mut g,
                    Action::PickTargets {
                        targets: vec![Player(B)],
                    },
                );
            }
            assert_eq!(g.stack.len(), 3);
            pass(&mut g);
            life!(B, 34);
            exile!(bolt);
            moved(&g, g.obj(src).moved_to.unwrap(), Exile);
        }
        "Duelist's Flame" => {
            assert!(!casting(&g, A, src));
            attack(&mut g, &[bear], B);
            block!(rock, bear);
            c.x = 2;
            hit!(bear);
            stats!(bear, 4, 2, Trample);
            let drake = g.player(A).library[g.player(A).library.len() - 2];
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. }) || g.step == Step::Main2
            });
            life!(B, 37);
            let Decision::PickCards {
                options, min, max, ..
            } = g.pending()
            else {
                panic!("missing dig")
            };
            assert_eq!((min, max), (0, 1));
            assert!(options.contains(&drake) && !options.contains(&top));
            choose(&mut g, drake);
            let ex = moved(&g, drake, Exile);
            choose(&mut g, ex);
            pass(&mut g);
            let back = moved(&g, g.obj(ex).moved_to.unwrap(), Battlefield);
            stats!(back, 2, 2, Flying);
        }
        _ => panic!("uncovered {n}"),
    }
}
