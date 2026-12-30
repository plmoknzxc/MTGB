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
    macro_rules! own {
        ($id:expr,$who:expr) => {
            assert_eq!(g.obj($id).controller, $who)
        };
    }
    macro_rules! end {
        () => {
            next(&mut g)
        };
    }
    macro_rules! damage {
        ($id:expr,$v:expr) => {
            assert_eq!(g.obj($id).damage, $v)
        };
    }
    macro_rules! protect {
        ($id:expr) => {
            assert!(g
                .card_view($id)
                .keywords
                .iter()
                .any(|k| format!("{k:?}").contains("Protection")))
        };
    }
    macro_rules! shock_it {
        ($id:expr) => {
            shock(&mut g, db, $id)
        };
    }
    macro_rules! hand {
        ($id:expr) => {
            assert!(g.player(A).hand.contains(&$id))
        };
    }
    macro_rules! tkn {
        ($p:expr,$cnt:expr) => {
            assert_eq!(tokens(&g, $p).len(), $cnt)
        };
    }
    macro_rules! add_a {
        ($nm:expr) => {
            put_card!(A, $nm, Battlefield)
        };
    }
    macro_rules! add_b {
        ($nm:expr) => {
            put_card!(B, $nm, Battlefield)
        };
    }
    macro_rules! play_a {
        ($id:expr) => {
            cast(&mut g, $id, vec![])
        };
    }
    macro_rules! cast0 {
        () => {
            resolve!()
        };
    }
    macro_rules! auto {
        () => {
            play(&mut g, src)
        };
    }
    macro_rules! atk{($($id:expr),+)=>{attack(&mut g,&[$($id),+],B)}}
    macro_rules! mill {
        ($who:expr,$amt:expr) => {
            assert_eq!(g.player($who).library.len(), 25 - $amt)
        };
    }
    macro_rules! tap_it {
        ($id:expr) => {
            tap(&mut g, $id)
        };
    }
    macro_rules! target_b {
        () => {
            resolve!(Player(B))
        };
    }
    macro_rules! target_a {
        () => {
            resolve!(Player(A))
        };
    }
    macro_rules! pick {
        ($id:expr) => {{
            choose(&mut g, $id);
            pass(&mut g);
        }};
    }
    macro_rules! x {
        ($v:expr) => {{
            mana(&mut g, db, A);
            c.x = $v
        }};
    }
    macro_rules! options{($($v:expr),+)=>{{advance(&mut g,None,|s|matches!(s.pending(),Decision::PickOptions{..})||quiet(s));act(&mut g,Action::PickOptions{picks:vec![$($v),+]});}}}
    macro_rules! any {
        () => {
            pass(&mut g)
        };
    }
    macro_rules! enemy{($($id:expr),+)=>{{advance(&mut g,None,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![$(($id,Player(A))),+]});advance(&mut g,None,|s|quiet(s)&&s.pending().player()==Some(A));}}}
    macro_rules! discard {
        ($id:expr) => {
            c.discard = vec![$id]
        };
    }
    macro_rules! bcast {
        ($nm:expr) => {{
            let x = put_card!(B, $nm, Hand);
            mana(&mut g, db, B);
            advance(&mut g, None, |s| s.pending().player() == Some(B));
            act(&mut g, Action::cast(x, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            g.obj(x).moved_to.unwrap()
        }};
    }

    macro_rules! islands {
        ($who:expr,$n:expr) => {
            assert_eq!(
                g.battlefield
                    .iter()
                    .copied()
                    .filter(|&i| g.obj(i).controller == $who && g.obj(i).card.name == "Island")
                    .count(),
                $n
            )
        };
    }
    macro_rules! exile_spell {
        () => {
            assert!(g.player(A).exile.iter().any(|&i| g.obj(i).card.name == n))
        };
    }
    macro_rules! pick_any {
        ($id:expr) => {{
            submit!(Object($id));
            select!($id);
        }};
    }
    macro_rules! raise {
        ($id:expr,$p:expr) => {{
            let u = moved(&g, $id, Battlefield);
            own!(u, $p);
            u
        }};
    }
    macro_rules! ball{()=>{let _=false}}
    macro_rules! extra {
        () => {
            mana(&mut g, db, A)
        };
    }
    macro_rules! counter {
        () => {{
            let t = stack_b!();
            hit!(t);
            grave!(t);
        }};
    }
    macro_rules! zone_n {
        ($p:expr,$z:ident,$cnt:expr) => {
            assert_eq!(g.player($p).$z.len(), $cnt)
        };
    }
    macro_rules! check_shock {
        ($target:expr) => {{
            let id = give!("Shock");
            cast(&mut g, id, vec![$target]);
        }};
    }
    macro_rules! on_board {
        ($p:expr,$name:expr) => {
            find(&g, $p, $name)
        };
    }
    macro_rules! delay {
        () => {
            advance(&mut g, None, |s| {
                s.turn > 5 && s.step == Step::Main1 && quiet(s)
            })
        };
    }

    macro_rules! blockers {
        () => {{
            enemy!(foe);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            act(&mut g, Action::DeclareBlockers { blocks: vec![] });
            advance(&mut g, None, |s| {
                quiet(s) && s.pending().player() == Some(A)
            });
        }};
    }
    macro_rules! lands {
        ($n:expr,$cnt:expr) => {
            setup(&mut g, db, $n, A, $cnt)
        };
    }
    macro_rules! commander {
        () => {{
            g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            g.refresh();
        }};
    }
    macro_rules! no {
        () => {{
            options!(1);
            any!();
        }};
    }
    macro_rules! foretold {
        ($card:expr) => {{
            let t = $card;
            assert!(g.player(A).hand.iter().any(|&z| g.obj(z).card.name == t));
        }};
    }
    macro_rules! equip {
        ($n:expr,$id:expr) => {{
            let u = add_a!($n);
            activate(&mut g, u, &[Object($id)]);
            u
        }};
    }
    macro_rules! many{($p:expr,$len:expr,$x:expr,$y:expr $(,$kw:ident)*)=>{{tkn!($p,$len);for t in tokens(&g,$p){stats!(t,$x,$y $(,$kw)*);}}}}
    macro_rules! wait_a {
        () => {
            advance(&mut g, None, |s| {
                quiet(s) && s.pending().player() == Some(A)
            })
        };
    }
    macro_rules! reject_block {
        ($blk:expr,$att:expr) => {{
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![($blk, $att)]
                    }
                )
                .is_err());
        }};
    }

    macro_rules! start_enemy {
        () => {{
            end!();
        }};
    }
    macro_rules! declare_enemy{($($id:expr),+)=>{{advance(&mut g,None,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![$(($id,Player(A))),+]});}}}
    macro_rules! search_hand {
        ($name:expr) => {{
            let x = put_card!(A, $name, Library);
            submit!();
            select!(x);
            returned!(x);
        }};
    }
    macro_rules! grave_copy {
        ($name:expr) => {
            put_card!(A, $name, Graveyard)
        };
    }
    macro_rules! mono {
        ($color:expr,$how:expr) => {{
            lands!($color, $how);
            for i in g.battlefield.clone() {
                if g.obj(i).controller == A && g.obj(i).card.name != $color {
                    tap_it!(i);
                }
            }
        }};
    }

    macro_rules! empty_target {
        ($id:expr) => {{
            c.targets = vec![vec![Object($id)], vec![]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            pass(&mut g);
        }};
    }
    macro_rules! typetoken {
        ($p:expr,$t:expr) => {{
            assert!(tokens(&g, $p).into_iter().any(|i| subtype(&g, i, $t)));
        }};
    }
    macro_rules! grave_animate {
        ($id:expr) => {{
            let t = give!("Reanimate");
            cast(&mut g, t, vec![Object($id)]);
        }};
    }
    macro_rules! stepb {
        () => {{
            advance(&mut g, None, |s| {
                quiet(s) && s.pending().player() == Some(A) && s.step == Step::Main2
            });
        }};
    }
    macro_rules! by_type {
        ($ty:expr) => {{
            submit!();
            type_choice(&mut g, $ty);
            pass(&mut g);
        }};
    }

    macro_rules! kill_revive {
        ($id:expr) => {{
            let t = give!("Shock");
            cast(&mut g, t, vec![Object($id)]);
            let z = g.obj($id).moved_to.unwrap();
            raise!(z, A)
        }};
    }
    macro_rules! storm {
        ($id:expr) => {{
            let t = put_card!(B, "Shock", Hand);
            mana(&mut g, db, B);
            advance(&mut g, None, |s| s.pending().player() == Some(B));
            act(&mut g, Action::cast(t, vec![Object($id)]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            g.obj(t).moved_to.unwrap()
        }};
    }
    macro_rules! no_mana {
        () => {{
            for i in g.battlefield.clone() {
                if g.obj(i).controller == A {
                    tap_it!(i);
                }
            }
        }};
    }
    macro_rules! boon {
        () => {{
            let t = give!("Memnite");
            play_a!(t);
            let u = *g.battlefield.last().unwrap();
            stats!(u, 3, 1);
        }};
    }
    macro_rules! death_token {
        () => {{
            hit!(bear);
            stats!(bear, 3, 2);
            dies!(bear);
            one!(A, 3, 2);
        }};
    }

    match n {
        "A Good Day to Die" => {
            hit!(bear);
            stats!(bear, 4, 2);
            dies!(bear);
            draw!(1);
        }
        "Aang's Journey" => {
            c.kicked = true;
            let sh = put_card!(A, "Honden of Cleansing Fire", Library);
            submit!();
            searched!();
            draw!(2);
            life!(A, 42);
            returned!(sh);
        }
        "Absorb Identity" => {
            let u = add_a!("Shapesharer");
            hit!(foe);
            returned!(foe);
            stats!(u, 4, 4);
            end!();
            stats!(u, 1, 1);
        }
        "Abundant Harvest" => {
            cast0!();
            draw!(1);
            mill!(A, 1);
        }
        "Academic Dispute" => {
            hit!(bear);
            assert!(kw(&g, bear, Keyword::Reach));
            cleanup!();
        }
        "Accumulate Wisdom" => {
            cast0!();
            draw!(1);
            mill!(A, 1);
        }
        "Acolyte's Reward" => {
            legend!();
            resolve!(Player(B), Object(bear));
            shock_it!(bear);
            damage!(bear, 1);
            life!(B, 39);
        }
        "Admiral's Order" => {
            let t = stack_b!();
            hit!(t);
            grave!(t);
        }
        "Afterlife from the Loam" => {
            targeted!(corpse, dead);
            for id in [corpse, dead] {
                let z = moved(&g, id, Battlefield);
                own!(z, A);
                assert!(subtype(&g, z, "Zombie"));
            }
        }
        "Aim for the Head" => {
            let z = add_b!("Walking Corpse");
            mode!(0);
            hit!(z);
            exile!(z);
        }
        "Aleatory" => {
            atk!(bear);
            block!(rock, bear);
            hit!(bear);
            assert!([(2, 2), (3, 3)].contains(&pt(&g, bear)));
            end!();
            draw!(1);
        }
        "Angelic Favor" => {
            enemy!(foe);
            cast0!();
            let a = one!(A, 4, 4, Flying);
            end!();
            assert!(!g.battlefield.contains(&a));
        }
        "Angelic Intervention" => {
            hit!(bear);
            protect!(bear);
            stats!(bear, 3, 3);
            end!();
            stats!(bear, 3, 3);
        }
        "Anguished Recollection" => {
            let f = give!("Forest");
            cast0!();
            grave!(f);
            draw!(2);
            assert!(g
                .player(A)
                .hand
                .iter()
                .all(|&x| g.obj(x).card.name != "Forest"));
        }
        "Animist's Awakening" => {
            x!(5);
            let d = g.battlefield.len();
            cast0!();
            mill!(A, 2);
            assert_eq!(g.battlefield.len(), d + 2);
        }
        "Apostle's Blessing" => {
            hit!(bear);
            protect!(bear);
            cleanup!();
        }
        "Arc Blade" => {
            target_b!();
            life!(B, 38);
            exile_spell!();
        }
        "Arcane Archery" => {
            hit!(bear);
            stats!(bear, 5, 5, Reach, Trample);
            let t = give!("Walking Corpse");
            play_a!(t);
            stats!(on_board!(A, "Walking Corpse"), 3, 3, Reach, Trample);
        }
        "Archive Trap" => {
            target_b!();
            mill!(B, 13);
        }
        "Archmage's Charm" => {
            let t = stack_b!();
            mode!(0);
            hit!(t);
            grave!(t);
        }
        "Archon's Glory" => {
            c.optional_costs = vec![0];
            c.sacrifice = vec![bot];
            hit!(bear);
            grave!(bot);
            stats!(bear, 4, 4, Flying, Lifelink);
        }
        "Argivian Welcome" => {
            let t = give!("Walking Corpse");
            hit!(foe);
            grave!(foe);
            hand!(t);
            end!();
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            assert!(casting(&g, A, t));
        }
        "Arrow Storm" => {
            atk!(bear);
            ready!();
            target_b!();
            life!(B, 33);
        }
        "Arrow Volley Trap" => {
            enemy!(foe, fly, rock);
            targeted!(foe);
            grave!(foe);
        }
        "Ashaya's Enduring Bond" => {
            legend!();
            let t = put_card!(A, "Memnite", Library);
            cast0!();
            assert!(g.obj(t).moved_to.is_some());
            assert!(count(&g, A, "Memnite") == 2 || g.player(A).hand.len() == 1);
        }
        "Asinine Antics" => {
            cast0!();
            stats!(foe, 1, 1);
            stats!(fly, 1, 1);
            tkn!(A, 3);
        }
        "Ate-o'-Clock" => {
            extra!();
            buff!(bear);
            hit!(bear);
            tkn!(A, 1);
            shock_it!(bear);
            shock_it!(bear);
            field!(bear, Battlefield);
            all_tapped!([bear]);
        }
        "Backslide" => {
            let t = add_b!("Willbender");
            hit!(t);
            stats!(t, 2, 2);
        }
        "Bathe in Light" => {
            hit!(bear);
            protect!(bear);
            protect!(foe);
        }
        "Battlefield Improvisation" => {
            let eq = add_a!("Bonesplitter");
            atk!(bear);
            submit!(Object(bear));
            select!(eq);
            stats!(bear, 6, 4);
            field!(eq, Battlefield);
        }
        "Batwing Brume" => {
            atk!(bear);
            cast0!();
            ready!();
            life!(B, 40);
        }
        "Beast Mode" => {
            hit!(bear);
            stats!(bear, 4, 4, Trample);
            cleanup!();
        }
        "Benediction of Moons" => {
            submit!();
            select!(bot);
            life!(A, 42);
            dies!(bot);
            life!(A, 44);
        }
        "Berserk" => {
            hit!(bear);
            stats!(bear, 4, 2, Trample);
            atk!(bear);
            end!();
            grave!(bear);
        }
        "Binding Negotiation" => {
            let x = put_card!(B, "Shock", Hand);
            submit!(Player(B));
            select!(x);
            grave!(x);
        }
        "Biorhythm" => {
            cast0!();
            life!(A, 2);
            life!(B, 3);
        }
        "Bioshift" => {
            buff!(bear);
            c.targets = vec![vec![Object(bear), Object(bot)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            choose_n!(1);
            any!();
            stats!(bear, 2, 2);
            stats!(bot, 2, 2);
        }
        "Blind Fury" => {
            cast0!();
            atk!(bear);
            block!(foe, bear);
            ready!();
            grave!(bear, foe);
        }
        "Bold Defense" => {
            extra!();
            c.kicked = true;
            cast0!();
            stats!(bear, 4, 4, FirstStrike);
            stats!(bot, 3, 3, FirstStrike);
            cleanup!();
            assert!(!kw(&g, bot, Keyword::FirstStrike));
        }
        "Bonus Round" => {
            cast0!();
            let t = give!("Shock");
            act(&mut g, Action::cast(t, vec![Player(B)]));
            advance(&mut g, Some(Player(B)), quiet);
            life!(B, 36);
        }
        "Borrowed Hostility" => {
            extra!();
            mode!(0, 1);
            hit!(bear, bear);
            stats!(bear, 5, 2, FirstStrike);
            cleanup!();
        }
        "Breach the Multiverse" => {
            submit!();
            searched!();
            mill!(A, 10);
            mill!(B, 10);
            assert_eq!(units!(A), 4);
        }
        "Break Open" => {
            let t = add_b!("Willbender");
            let s = give!("Backslide");
            cast(&mut g, s, vec![Object(t)]);
            stats!(t, 2, 2);
            hit!(t);
            stats!(t, 1, 2);
        }
        "Breaking Wave" => {
            tap_it!(bear);
            cast0!();
            assert!(!g.obj(bear).tapped);
            all_tapped!([bot, rock, foe, fly]);
        }
        "Brittle Blast" => {
            hit!(foe);
            exile!(foe);
            shock_it!(fly);
            exile!(fly);
        }
        "Broken Visage" => {
            enemy!(foe);
            hit!(foe);
            grave!(foe);
            one!(A, 4, 4);
        }
        "Burn from Within" => {
            x!(4);
            hit!(foe);
            exile!(foe);
        }
        "Burning Hands" => {
            hit!(foe);
            grave!(foe);
        }
        "Burning of Xinye" => {
            setup(&mut g, db, "Island", B, 3);
            target_b!();
            islands!(B, 0);
            grave!(foe, fly, rock, bear, bot);
        }
        "Burnout" => {
            let t = bcast!("Opt");
            hit!(t);
            grave!(t);
            end!();
            assert!(g.player(A).hand.len() >= 1);
        }
        "Can't Stay Away" => {
            hit!(corpse);
            let z = raise!(corpse, A);
            shock_it!(z);
            exile!(z);
        }
        "Candlekeep Inspiration" => {
            put_card!(A, "Shock", Exile);
            put_card!(A, "Shock", Exile);
            cast0!();
            stats!(bear, 3, 3);
            stats!(bot, 3, 3);
            cleanup!();
        }
        "Carnivorous Canopy" => {
            buff!(bear);
            submit!(Object(fly));
            select!(bear);
            grave!(fly);
            stats!(bear, 4, 4);
        }
        "Case the Joint" => {
            cast0!();
            draw!(2);
            mill!(A, 2);
        }
        "Catastrophe" => {
            mode!(1);
            cast0!();
            grave!(bear, bot, foe, fly, rock);
            field!(island, Battlefield);
        }
        "Caught Red-Handed" => {
            tap_it!(foe);
            hit!(foe);
            own!(foe, A);
            assert!(!g.obj(foe).tapped);
            stats!(foe, 4, 4, Haste, Menace);
            end!();
            own!(foe, B);
        }
        "Cauldron's Gift" => {
            lands!("Swamp", 5);
            for i in g.battlefield.clone() {
                if g.obj(i).controller == A && g.obj(i).card.name != "Swamp" {
                    tap_it!(i);
                }
            }
            submit!();
            select!(corpse);
            let u = raise!(corpse, A);
            assert_eq!(plus(&g, u), 1);
            mill!(A, 4);
        }
        "Chain of Acid" => {
            submit!(Object(island));
            // With only one possible new target the copy is emitted by
            // accepting the optional effect, without a PickTargets action.
            let mut single = g.clone();
            for card in single.battlefield.clone() {
                if card != land
                    && card != island
                    && single
                        .characteristics(card)
                        .types
                        .has(mtg_engine::card::CardType::Land)
                {
                    single
                        .dev(DevOp::Move {
                            card,
                            zone: Exile,
                            bottom: false,
                        })
                        .unwrap();
                }
            }
            advance(&mut single, None, |s| {
                matches!(s.pending(), Decision::PickOptions { .. }) || quiet(s)
            });
            assert!(
                matches!(
                    single.pending(),
                    Decision::PickOptions {
                        player: B,
                        source: Some(_),
                        purpose: Purpose::Optional,
                        ..
                    }
                ),
                "{:?}",
                single.pending()
            );
            act(&mut single, Action::yes(true));
            assert_eq!(single.stack.last().unwrap().controller, B);
            assert_eq!(
                single.stack.last().unwrap().targets,
                vec![vec![Object(land)]]
            );
            options!(0);
            assert_eq!(g.pending().player(), Some(B), "{:?}", g.pending());
            act(
                &mut g,
                Action::PickTargets {
                    targets: vec![Object(land)],
                },
            );
            no!();
            grave!(island, land);
        }
        "Chain of Smog" => {
            put(&mut g, db, A, "Forest", Hand);
            put(&mut g, db, A, "Plains", Hand);
            submit!(Player(B));
            options!(0);
            assert_eq!(g.pending().player(), Some(B), "{:?}", g.pending());
            act(
                &mut g,
                Action::PickTargets {
                    targets: vec![Player(A)],
                },
            );
            no!();
            zone_n!(A, hand, 0);
            zone_n!(B, hand, 0);
            zone_n!(B, graveyard, 3);
        }
        "Channel Harm" => {
            hit!(foe);
            atk!(bear);
            block!(foe, bear);
            ready!();
            field!(bear, Battlefield);
            grave!(foe);
        }
        "Chaos Mutation" => {
            targeted!(bear, foe);
            exile!(bear, foe);
            assert_eq!(units!(A), 2);
            assert_eq!(units!(B), 3);
        }
        "Chaos Warp" => {
            hit!(foe);
            assert!(g.obj(foe).moved_to.is_some());
            assert_eq!(
                g.player(B).library.len()
                    + g.battlefield
                        .iter()
                        .filter(|&&x| g.obj(x).controller == B)
                        .count(),
                29
            );
        }
        "Chaotic Strike" => {
            atk!(bear);
            block!(rock, bear);
            hit!(bear);
            assert!([(2, 2), (3, 3)].contains(&pt(&g, bear)));
            draw!(1);
        }
        "Charnel Serenade" => {
            submit!();
            select!(corpse);
            raise!(corpse, A);
            exile_spell!();
        }
        "Chocobo Kick" => {
            hit!(bear, fly);
            grave!(fly);
            damage!(bear, 0);
        }
        "Clarion Ultimatum" => {
            let z = g.battlefield.len();
            submit!();
            searched!();
            assert!(g.battlefield.len() > z);
            assert!(g.battlefield.iter().skip(z).all(|&i| g.obj(i).tapped));
        }
        "Cleansing Ray" => {
            let u = add_b!("Sengir Vampire");
            mode!(0);
            hit!(u);
            grave!(u);
        }
        "Clockspinning" => {
            buff!(bear);
            hit!(bear);
            assert!([0, 2].contains(&plus(&g, bear)));
        }
        "Cloudkill" => {
            commander!();
            cast0!();
            stats!(bear, 1, 1);
            grave!(bot, rock);
            end!();
            stats!(bear, 2, 2);
        }
        "Collective Brutality" => {
            mode!(1);
            hit!(fly);
            grave!(fly);
        }
        "Collision of Realms" => {
            cast0!();
            assert!(g.obj(bear).moved_to.is_some() && g.obj(foe).moved_to.is_some());
            assert_eq!(units!(A), 1);
            assert_eq!(units!(B), 1);
        }
        "Comet Storm" => {
            x!(3);
            hit!(foe);
            damage!(foe, 3);
        }
        "Concussive Bolt" => {
            add_a!("Memnite");
            add_a!("Memnite");
            target_b!();
            life!(B, 36);
            atk!(bear);
            ready!();
            life!(B, 34);
        }
        "Confiscation Coup" => {
            submit!(Object(foe));
            options!(0);
            any!();
            own!(foe, A);
        }
        "Consuming Tide" => {
            cast0!();
            assert_eq!(units!(A), 1);
            assert_eq!(units!(B), 1);
            zone_n!(B, hand, 4);
            draw!(2);
        }
        "Contaminated Drink" => {
            x!(3);
            cast0!();
            draw!(3);
        }
        "Coronation of Chaos" => {
            targeted!(foe, fly, rock);
            atk!(bear);
            reject_block!(foe, bear);
        }
        "Cosmium Confluence" => {
            for _ in 0..3 {
                add_b!("Glorious Anthem");
            }
            let e: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).card.name == "Glorious Anthem")
                .collect();
            mode!(2, 2, 2);
            hit!(e[0], e[1], e[2]);
            grave!(e[0], e[1], e[2]);
        }
        "Council's Judgment" => {
            cast0!();
            assert!((1..=2).contains(&g.player(B).exile.len()));
        }
        "Coveted Prize" => {
            submit!();
            select!(top);
            returned!(top);
            draw!(1);
        }
        "Crush Underfoot" => {
            add_a!("Hill Giant");
            hit!(fly);
            grave!(fly);
        }
        "Cry of the Carnarium" => {
            cast0!();
            stats!(foe, 2, 2);
            exile!(fly, rock, bear, bot);
            end!();
            stats!(foe, 4, 4);
        }
        "Curtain of Light" => {
            blockers!();
            hit!(foe);
            draw!(1);
            ready!();
            life!(A, 40);
        }
        "Cut Propulsion" => {
            hit!(foe);
            grave!(foe);
        }
        "Cut the Tethers" => {
            let s = add_b!("Will-o'-the-Wisp");
            cast0!();
            returned!(s);
        }
        "Cyclical Evolution" => {
            hit!(bear);
            stats!(bear, 5, 5);
            exile_spell!();
            cleanup!();
        }
        "Cytoshape" => {
            submit!(Object(bear));
            select!(foe);
            stats!(bear, 4, 4);
            cleanup!();
        }
        "Dai Li Indoctrination" => {
            let t = put_card!(B, "Memnite", Hand);
            mode!(0);
            target_b!();
            grave!(t);
        }
        "Dance of the Manse" => {
            let t = copy_to!(A, bot, Graveyard);
            x!(6);
            hit!(t);
            let u = raise!(t, A);
            stats!(u, 4, 4);
        }
        "Dance of the Tumbleweeds" => {
            let z = g.battlefield.len() - 5;
            mode!(0, 1);
            submit!();
            searched!();
            mill!(A, 1);
            one!(A, z as i32, z as i32);
        }
        "Danse Macabre" => {
            submit!();
            searched!();
            assert!([foe, fly, rock]
                .iter()
                .any(|&i| g.obj(i).moved_to.is_some()));
            assert!([bear, bot].iter().any(|&i| g.obj(i).moved_to.is_some()));
            assert!(units!(A) + units!(B) >= 4);
        }
        "Dark Intimations" => {
            submit!();
            select!(corpse);
            zone_n!(B, hand, 1);
            assert_eq!(units!(B), 2);
            draw!(2);
            returned!(corpse);
        }
        "Dark Petition" => {
            put_card!(A, "Shock", Graveyard);
            submit!();
            select!(top);
            returned!(top);
            draw!(1);
        }
        "Dark Salvation" => {
            x!(3);
            resolve!(Player(A), Object(foe));
            many!(A, 3, 2, 2);
            stats!(foe, 1, 1);
        }
        "Dash Hopes" => {
            let t = stack_b!();
            submit!(Object(t));
            options!(1);
            options!(1);
            any!();
            grave!(t);
            life!(A, 40);
            life!(B, 40);
        }
        "Dazzling Beauty" => {
            blockers!();
            hit!(foe);
            end!();
            life!(A, 40);
            draw!(2);
        }
        "Deadly Tempest" => {
            cast0!();
            grave!(bear, bot, fly, rock, foe);
            life!(A, 38);
            life!(B, 37);
        }
        "Death by Dragons" => {
            target_b!();
            one!(A, 5, 5, Flying);
            tkn!(B, 0);
        }
        "Decree of Annihilation" => {
            extra!();
            cast0!();
            exile!(bear, bot, land, foe, rock, fly, island, dead, corpse, bolt);
            zone_n!(B, hand, 0);
        }
        "Deep Space Scan" => {
            cast0!();
            draw!(5);
            mill!(A, 5);
        }
        "Defabricate" => {
            end!();
            let t = bcast!("Memnite");
            mode!(0);
            hit!(t);
            exile!(t);
        }
        "Defend the Rider" => {
            let orig = g.clone();
            mode!(0);
            hit!(bear);
            stats!(bear, 2, 2, Hexproof, Indestructible);
            shock_it!(bear);
            field!(bear, Battlefield);
            g = orig;
            mode!(1);
            cast0!();
            one!(A, 1, 1);
            typetoken!(A, "Pilot");
        }
        "Deflecting Palm" => {
            end!();
            enemy!(foe);
            submit!();
            select!(foe);
            ready!();
            life!(A, 40);
            life!(B, 36);
        }
        "Delve too Deep" => {
            x!(7);
            hit!(foe);
            grave!(foe);
            one!(A, 7, 7);
        }
        "Demonic Consultation" => {
            submit!();
            named!("Wind Drake");
            any!();
            foretold!("Wind Drake");
            assert!(g.player(A).exile.len() >= 6);
        }
        "Desperate Measures" => {
            hit!(bear);
            stats!(bear, 3, 1);
            dies!(bear);
            draw!(2);
        }
        "Din of the Fireherd" => {
            extra!();
            target_b!();
            one!(A, 5, 5);
            assert_eq!(units!(B), 2);
            grave!(island);
        }
        "Disarm" => {
            equip!("Bonesplitter", bear);
            stats!(bear, 4, 2);
            hit!(bear);
            stats!(bear, 2, 2);
        }
        "Discover the Impossible" => {
            cast0!();
            draw!(1);
            mill!(A, 1);
        }
        "Divine Resilience" => {
            hit!(bear);
            stats!(bear, 2, 2, Indestructible);
            shock_it!(bear);
            field!(bear, Battlefield);
        }
        "Don't Blink" => {
            cast0!();
            let t = give!("Cloudshift");
            cast(&mut g, t, vec![Object(bear)]);
            assert_eq!(g.player(A).library.len(), 26);
            assert_eq!(units!(A), 1);
        }
        "Doublecast" => {
            cast0!();
            let t = give!("Shock");
            act(&mut g, Action::cast(t, vec![Player(B)]));
            advance(&mut g, Some(Player(B)), quiet);
            life!(B, 36);
        }
        "Draconic Intervention" => {
            auto!();
            exile!(bolt, rock, bot);
            damage!(foe, 1);
        }
        "Drag the Canal" => {
            dies!(bot);
            cast0!();
            life!(A, 42);
            tkn!(A, 2);
        }
        "Dragonrage" => {
            atk!(bear, bot);
            cast0!();
            activate(&mut g, bear, &[]);
            stats!(bear, 3, 2);
        }
        "Drain Power" => {
            let t = add_b!("Mountain");
            let z = add_b!("Plains");
            tap_it!(z);
            target_b!();
            all_tapped!([island, t]);
            assert_eq!(g.player(A).pool.total(), 2);
            assert_eq!(g.player(B).pool.total(), 0);
        }
        "Dread Fugue" => {
            let x = put_card!(B, "Shock", Hand);
            target_b!();
            grave!(x);
        }
        "Drown in Dreams" => {
            mode!(1);
            x!(3);
            target_b!();
            mill!(B, 6);
        }
        "Earthshape" => {
            hit!(land);
            stats!(land, 3, 3, Hexproof, Indestructible);
            stats!(bear, 2, 2, Hexproof, Indestructible);
        }
        "Ecological Appreciation" => {
            x!(3);
            submit!();
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickCards { .. }) || quiet(s)
            });
            let Decision::PickCards { options, .. } = g.pending() else {
                panic!()
            };
            let mut names = std::collections::HashSet::new();
            let cards = options
                .iter()
                .copied()
                .filter(|&i| names.insert(g.obj(i).card.name.clone()))
                .take(4)
                .collect();
            act(&mut g, Action::PickCards { cards });
            any!();
            exile_spell!();
            assert!(units!(A) > 2);
        }
        "Ecstatic Beauty" => {
            cast0!();
            exile!(top);
            mill!(A, 3);
            zone_n!(A, exile, 3);
        }
        "Ego Erasure" => {
            target_b!();
            stats!(foe, 2, 4);
            stats!(fly, 0, 2);
            assert!(!subtype(&g, fly, "Drake"));
            end!();
            assert!(subtype(&g, fly, "Drake"));
        }
        "Eliminate the Impossible" => {
            cast0!();
            stats!(foe, 2, 4);
            typetoken!(A, "Clue");
        }
        "Elvish Elegy" => {
            submit!();
            searched!();
            mill!(A, 3);
            draw!(1);
            extra!();
            grave_animate!(corpse);
            let x = raise!(corpse, A);
            stats!(x, 3, 3);
        }
        "Embolden" => {
            extra!();
            hit!(bear);
            shock_it!(bear);
            damage!(bear, 0);
            shock_it!(bear);
            damage!(bear, 0);
        }
        "Emerald Charm" => {
            mode!(2);
            hit!(fly);
            stats!(fly, 2, 2);
            assert!(!kw(&g, fly, Keyword::Flying));
            end!();
            stats!(fly, 2, 2, Flying);
        }
        "Empty the Laboratory" => {
            let a = add_a!("Walking Corpse");
            let t = copy_to!(A, corpse, Library);
            x!(1);
            submit!();
            select!(a);
            grave!(a);
            raise!(t, A);
        }
        "End-Blaze Epiphany" => {
            x!(4);
            hit!(foe);
            grave!(foe);
            zone_n!(A, exile, 4);
        }
        "Eradicate" => {
            let a = copy_to!(B, foe, Hand);
            let b = copy_to!(B, foe, Library);
            let x = copy_to!(B, foe, Graveyard);
            submit!(Object(foe));
            searched!();
            exile!(a, b, x, foe);
        }
        "Ertai's Trickery" => {
            let x = put_card!(B, "Bold Defense", Hand);
            mana(&mut g, db, B);
            act(
                &mut g,
                Action::Cast {
                    card: x,
                    choices: Choices {
                        kicked: true,
                        ..Default::default()
                    },
                },
            );
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            let t = g.obj(x).moved_to.unwrap();
            hit!(t);
            grave!(t);
        }
        "Espers to Magicite" => {
            submit!();
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickTargets { .. }) || quiet(s)
            });
            let target = moved(&g, dead, Exile);
            select!(target);
            tkn!(A, 1);
        }
        "Even the Score" => {
            x!(3);
            cast0!();
            draw!(3);
        }
        "Exert Influence" => {
            hit!(fly);
            own!(fly, A);
        }
        "Explosive Derailment" => {
            extra!();
            mode!(0, 1);
            hit!(foe, rock);
            grave!(foe, rock);
        }
        "Exquisite Firecraft" => {
            grave_copy!("Shock");
            target_b!();
            life!(B, 36);
        }
        "Extirpate" => {
            let u = copy_to!(B, dead, Hand);
            let v = copy_to!(B, dead, Library);
            submit!(Object(dead));
            searched!();
            exile!(u, v, dead);
        }
        "Extract Brain" => {
            let u = put_card!(B, "Memnite", Hand);
            x!(3);
            submit!(Player(B));
            select!(u);
            assert!(g.player(B).hand.contains(&u) == false);
        }
        "Extrapolate the Impossible" => {
            put_card!(A, "Shock", Sideboard);
            put_card!(A, "Memnite", Sideboard);
            submit!();
            searched!();
            draw!(1);
        }
        "Eyes of Gitaxias" => {
            cast0!();
            draw!(1);
            tkn!(A, 1);
            assert_eq!(plus(&g, tokens(&g, A)[0]), 3);
        }
        "Fade from History" => {
            cast0!();
            grave!(rock, bot);
            one!(A, 2, 2);
            one!(B, 2, 2);
        }
        "Faerie Fencing" => {
            x!(2);
            hit!(foe);
            stats!(foe, 2, 2);
            end!();
            stats!(foe, 4, 4);
        }
        "Federation Resupply" => {
            search_hand!("Bonesplitter");
        }
        "Feed the Bog" => {
            hit!(corpse);
            let t = raise!(corpse, A);
            stats!(t, 3, 3);
            end!();
            stats!(t, 3, 3);
        }
        "Feed the Infection" => {
            cast0!();
            draw!(3);
            life!(A, 37);
        }
        "Festering March" => {
            cast0!();
            stats!(foe, 3, 3);
            grave!(rock);
            exile_spell!();
            end!();
            stats!(foe, 4, 4);
        }
        "Fiery Annihilation" => {
            empty_target!(foe);
            exile!(foe);
        }
        "Fight for the Throne" => {
            hit!(bear, fly);
            stats!(bear, 3, 3);
            damage!(bear, 2);
            grave!(fly);
        }
        "Final Frontier" => {
            submit!();
            select!(top);
            let t = raise!(top, A);
            all_tapped!([t]);
        }
        "Fistful of Force" => {
            hit!(bear);
            stats!(bear, 4, 4);
            cleanup!();
        }
        "Fix What's Broken" => {
            x!(2);
            cast0!();
            life!(A, 38);
            raise!(corpse, A);
        }
        "Flame of Anor" => {
            mode!(0);
            target_a!();
            draw!(2);
        }
        "Flames of the Raze-Boar" => {
            add_a!("Rumbling Baloth");
            hit!(foe);
            grave!(foe, fly, rock);
        }
        "Flare of Malice" => {
            cast0!();
            grave!(foe);
            field!(fly, Battlefield);
        }
        "Flash Foliage" => {
            end!();
            blockers!();
            hit!(foe);
            one!(A, 1, 1);
            draw!(1);
            ready!();
            life!(A, 40);
        }
        "Fleeting Reflection" => {
            tap_it!(bear);
            hit!(bear, foe);
            assert!(!g.obj(bear).tapped);
            stats!(bear, 4, 4);
            cleanup!();
        }
        "Fog Patch" => {
            end!();
            blockers!();
            cast0!();
            ready!();
            life!(A, 40);
        }
        "Force of Despair" => {
            let t = give!("Memnite");
            play_a!(t);
            cast0!();
            assert_eq!(count(&g, A, "Memnite"), 1);
            field!(bot, Battlefield);
        }
        "Fortunate Few" => {
            cast0!();
            assert_eq!(units!(A), 1);
            assert_eq!(units!(B), 1);
        }
        "Foxfire" => {
            enemy!(foe);
            hit!(foe);
            assert!(!g.obj(foe).tapped);
            end!();
            life!(A, 40);
            draw!(2);
        }
        "From Father to Son" => {
            search_hand!("Smuggler's Copter");
        }
        "Furnace Reins" => {
            tap_it!(foe);
            hit!(foe);
            own!(foe, A);
            assert!(!g.obj(foe).tapped);
            stats!(foe, 4, 4, Haste);
            atk!(foe);
            ready!();
            typetoken!(A, "Treasure");
            end!();
            own!(foe, B);
        }
        "Fury Charm" => {
            mode!(1);
            hit!(bear);
            stats!(bear, 3, 3, Trample);
            cleanup!();
        }
        "Furygale Flocking" => {
            extra!();
            cast0!();
            many!(A, 2, 3, 3, Flying);
        }
        "Geth's Summons" => {
            empty_target!(corpse);
            raise!(corpse, A);
        }
        "Ghitu Fire" => {
            x!(4);
            target_b!();
            life!(B, 36);
        }
        "Gideon's Phalanx" => {
            grave_copy!("Shock");
            extra!();
            cast0!();
            many!(A, 4, 2, 2, Vigilance, Indestructible);
            stats!(bear, 2, 2, Indestructible);
        }
        "Gilt-Leaf Ambush" => {
            cast0!();
            many!(A, 2, 1, 1);
        }
        "Gix's Command" => {
            mode!(1, 3);
            cast0!();
            grave!(foe, fly, rock, bear, bot);
        }
        "Global Ruin" => {
            lands!("Forest", 2);
            cast0!();
            assert_eq!(count(&g, A, "Forest"), 1);
            assert_eq!(count(&g, A, "Island"), 1);
            field!(island, Battlefield);
        }
        "Go Nuts!" => {
            mode!(0);
            hit!(bear);
            assert_eq!(plus(&g, bear), 1);
        }
        "Govern the Guildless" => {
            // Forecast must be revealed during the controller's upkeep and is once per turn.
            let mut forecast = g.clone();
            // Leave enough blue mana for another activation and the spell.
            put(&mut forecast, db, A, "Island", Battlefield);
            put(&mut forecast, db, A, "Island", Battlefield);
            let can_forecast = |s: &Game| {
                s.legal_actions_of_card(A,src).into_iter().find(|a| matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Object(foe)]]))
            };
            assert!(can_forecast(&forecast).is_none());
            let original = forecast.chars(foe).colors.clone();
            let turn = forecast.turn;
            advance(&mut forecast, None, |s| {
                s.turn > turn && s.active == A && s.step == Step::Upkeep && quiet(s)
            });
            let reveal = can_forecast(&forecast).expect("forecast unavailable");
            act(&mut forecast, reveal);
            advance(&mut forecast, None, |s| {
                matches!(s.pending(), Decision::PickOptions { .. }) || quiet(s)
            });
            let Decision::PickOptions {
                player: A,
                purpose: Purpose::ChooseColor,
                options,
                min: 1,
                max: 5,
                ..
            } = forecast.pending()
            else {
                panic!("expected forecast color choice")
            };
            let (Opt::Color(first), Opt::Color(second)) = (&options[0], &options[1]) else {
                panic!("missing colors")
            };
            act(&mut forecast, Action::PickOptions { picks: vec![0, 1] });
            pass(&mut forecast);
            assert_eq!(forecast.chars(foe).colors, vec![*first, *second]);
            assert!(forecast.player(A).hand.contains(&src));
            assert!(can_forecast(&forecast).is_none());
            advance(&mut forecast, None, |s| s.step == Step::Main1 && quiet(s));
            assert!(forecast
                .check_action(A, &Action::cast(src, vec![Object(bear)]))
                .is_ok());
            assert!(forecast
                .check_action(A, &Action::cast(src, vec![Object(foe)]))
                .is_err());
            next(&mut forecast);
            assert_eq!(forecast.chars(foe).colors, original);
            advance(&mut forecast, None, |s| {
                s.active == A && s.step == Step::Upkeep && quiet(s)
            });
            assert!(can_forecast(&forecast).is_some());
            hit!(foe);
            own!(foe, A);
            end!();
            own!(foe, A);
        }
        "Graceful Reprieve" => {
            hit!(bear);
            let t = kill_revive!(bear);
            stats!(t, 2, 2);
        }
        "Gruesome Discovery" => {
            target_b!();
            zone_n!(B, hand, 0);
            zone_n!(B, graveyard, 3);
        }
        "Gruesome Slaughter" => {
            cast0!();
            activate(&mut g, bot, &[Object(foe)]);
            all_tapped!([bot]);
            damage!(foe, 1);
        }
        "Hallow" => {
            let t = give!("Shock");
            act(&mut g, Action::cast(t, vec![Player(A)]));
            let u = g.obj(t).moved_to.unwrap();
            hit!(u);
            life!(A, 42);
        }
        "Hallowed Moonlight" => {
            cast0!();
            draw!(1);
            grave_animate!(corpse);
            exile!(corpse);
        }
        "Harsh Justice" => {
            enemy!(foe);
            cast0!();
            ready!();
            life!(A, 36);
            life!(B, 36);
        }
        "Hymn of the Faller" => {
            dies!(bot);
            cast0!();
            life!(A, 39);
            draw!(2);
        }
        "Icy Reception" => {
            mode!(1);
            hit!(foe);
            stats!(foe, -1, 4);
            end!();
            stats!(foe, 4, 4);
        }
        "Illusion of Choice" => {
            cast0!();
            draw!(1);
            mill!(A, 1);
        }
        "Impractical Joke" => {
            hit!(foe);
            damage!(foe, 3);
        }
        "Incessant Provocation" => {
            hit!(foe);
            own!(foe, A);
            stats!(foe, 4, 4, Haste);
            end!();
            own!(foe, B);
        }
        "Incite War" => {
            mode!(1);
            cast0!();
            stats!(bear, 2, 2, FirstStrike);
            stats!(bot, 1, 1, FirstStrike);
            cleanup!();
        }
        "Induce Paranoia" => {
            counter!();
        }
        "Inkshield" => {
            end!();
            enemy!(foe);
            cast0!();
            ready!();
            life!(A, 40);
            many!(A, 4, 2, 1, Flying);
        }
        "Insatiable Avarice" => {
            extra!();
            mode!(1);
            target_a!();
            draw!(3);
            life!(A, 37);
        }
        "Inscription of Insight" => {
            let orig = g.clone();
            mode!(0);
            targeted!(foe, fly);
            returned!(foe, fly);
            g = orig;
            c = Choices::default();
            mode!(2);
            target_b!();
            one!(B, 2, 2);
        }
        "Inspired Idea" => {
            cast0!();
            draw!(3);
            mill!(A, 3);
        }
        "Inspiring Refrain" => {
            cast0!();
            draw!(2);
            exile_spell!();
        }
        "Intervention Pact" => {
            end!();
            enemy!(foe);
            submit!();
            select!(foe);
            ready!();
            life!(A, 44);
        }
        "Into the Fire" => {
            mode!(0);
            cast0!();
            damage!(foe, 2);
            grave!(bear, bot, fly, rock);
        }
        "Intrude on the Mind" => {
            submit!();
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickCards { .. }) || quiet(s)
            });
            let Decision::PickCards { options, .. } = g.pending() else {
                panic!()
            };
            act(
                &mut g,
                Action::PickCards {
                    cards: options[..2].to_vec(),
                },
            );
            assert!(matches!(
                g.pending(),
                Decision::PickOptions {
                    player: B,
                    purpose: Purpose::ChoosePile,
                    ..
                }
            ));
            let mut other = g.clone();
            act(&mut other, Action::PickOptions { picks: vec![1] });
            pass(&mut other);
            assert_eq!(other.player(A).hand.len(), 3);
            let thopters = tokens(&other, A);
            assert_eq!(thopters.len(), 1);
            assert_stats(&other, thopters[0], 2, 2, &[Keyword::Flying]);
            assert!(subtype(&other, thopters[0], "Thopter"));
            act(&mut g, Action::PickOptions { picks: vec![0] });
            any!();
            mill!(A, 5);
            draw!(2);
            let thopter = one!(A, 3, 3, Flying);
            assert!(subtype(&g, thopter, "Thopter"));
        }
        "Inventory Management" => {
            equip!("Bonesplitter", bot);
            submit!();
            select!(bear);
            stats!(bear, 4, 2);
            stats!(bot, 1, 1);
        }
        "Invoke Calamity" => {
            let x = grave_copy!("Divination");
            submit!();
            select!(x);
            draw!(2);
            assert!(g
                .player(A)
                .exile
                .iter()
                .any(|&id| g.obj(id).card.name == "Divination"));
        }
        "Irencrag Feat" => {
            extra!();
            check_shock!(Player(B));
            cast0!();
            assert_eq!(g.player(A).pool.total(), 7);
            no_mana!();
            let t = give!("Shock");
            let u = give!("Shock");
            cast(&mut g, t, vec![Player(B)]);
            assert!(!casting(&g, A, u));
            life!(B, 36);
        }
        "It Doesn't Add Up" => {
            hit!(corpse);
            let t = raise!(corpse, A);
            stats!(t, 2, 2, Menace);
        }
        "Jabari's Influence" => {
            end!();
            enemy!(foe);
            stepb!();
            hit!(foe);
            own!(foe, A);
            stats!(foe, 3, 4);
        }
        "Jaded Response" => {
            counter!();
        }
        "Jinx" => {
            submit!(Object(island));
            type_choice(&mut g, "Forest");
            any!();
            assert!(subtype(&g, island, "Forest"));
            end!();
            draw!(1);
        }
        "Join the Dead" => {
            hit!(foe);
            grave!(foe);
        }
        "Journey for the Elixir" => {
            submit!();
            searched!();
            draw!(1);
        }
        "Just Fate" => {
            enemy!(foe);
            hit!(foe);
            grave!(foe);
        }
        "Kaervek's Torch" => {
            x!(4);
            target_b!();
            life!(B, 36);
        }
        "Kaya's Guile" => {
            mode!(2, 3);
            cast0!();
            life!(A, 44);
            one!(A, 1, 1, Flying);
        }
        "Kellan's Lightblades" => {
            enemy!(foe);
            hit!(foe);
            damage!(foe, 3);
        }
        "Khorvath's Fury" => {
            submit!();
            options!(0);
            options!(1);
            any!();
            draw!(1);
            life!(B, 38);
        }
        "Kindle the Carnage" => {
            let t = give!("Rumbling Baloth");
            cast0!();
            grave!(t, bear, bot, foe, fly, rock);
        }
        "Kindred Judgment" => {
            by_type!("Bear");
            field!(bear, Battlefield);
            grave!(bot, foe, fly, rock);
        }
        "Klauth's Will" => {
            x!(3);
            mode!(0);
            cast0!();
            damage!(foe, 3);
            field!(fly, Battlefield);
            grave!(bear, bot, rock);
        }
        "Kozilek's Command" => {
            lands!("Wastes", 2);
            mode!(0, 2);
            x!(3);
            resolve!(Player(A), Object(fly));
            many!(A, 3, 0, 1);
            exile!(fly);
        }
        "Kytheon's Tactics" => {
            grave_copy!("Shock");
            cast0!();
            stats!(bear, 4, 3, Vigilance);
            stats!(bot, 3, 2, Vigilance);
            cleanup!();
            assert!(!kw(&g, bear, Keyword::Vigilance));
        }
        "Land Grant" => {
            submit!();
            searched!();
            draw!(1);
            foretold!("Forest");
        }
        "Lantern Flare" => {
            hit!(foe);
            damage!(foe, 2);
            life!(A, 42);
        }
        "Launch the Fleet" => {
            targeted!(bear, bot);
            atk!(bear, bot);
            many!(A, 2, 1, 1);
        }
        "Lay Bare" => {
            counter!();
        }
        "Lazotep Plating" => {
            cast0!();
            one!(A, 1, 1, Hexproof);
            stats!(bear, 2, 2, Hexproof);
            cleanup!();
        }
        "Legion's End" => {
            let t = copy_to!(B, rock, Battlefield);
            let u = copy_to!(B, rock, Hand);
            hit!(rock);
            exile!(t, rock, u);
        }
        "Lethargy Trap" => {
            atk!(bear, bot);
            cast0!();
            stats!(bear, -1, 2);
            stats!(bot, -2, 1);
            cleanup!();
        }
        "Library of Lat-Nam" => {
            cast0!();
            end!();
            draw!(3);
        }
        "Lich-Knights' Conquest" => {
            submit!();
            advance(&mut g, Some(Object(bot)), |s| {
                s.obj(bot).moved_to.is_some() || quiet(s)
            });
            select!(corpse);
            grave!(bot);
            raise!(corpse, A);
        }
        "Liliana's Defeat" => {
            let t = add_b!("Walking Corpse");
            hit!(t);
            grave!(t);
        }
        "Live Long and Prosper" => {
            give!("Shock");
            give!("Forest");
            cast0!();
            draw!(4);
            life!(A, 80);
        }
        "Lobotomy" => {
            let t = copy_to!(B, dead, Hand);
            let u = copy_to!(B, dead, Library);
            submit!(Player(B));
            select!(t);
            exile!(t, dead, u);
        }
        "Machinist's Dismissal" => {
            end!();
            let t = bcast!("Divination");
            hit!(t);
            grave!(t);
        }
        "Maestros Confluence" => {
            mode!(1, 1, 1);
            hit!(foe, fly, rock);
            stats!(foe, 1, 1);
            grave!(fly, rock);
        }
        "Magnetic Theft" => {
            let x = add_a!("Bonesplitter");
            hit!(x, bear);
            stats!(bear, 4, 2);
        }
        "Make It So" => {
            mode!(1);
            cast0!();
            one!(A, 1, 1);
            draw!(2);
        }
        "Make Your Mark" => {
            death_token!();
        }
        "Memory Theft" => {
            let x = put_card!(B, "Shock", Hand);
            target_b!();
            grave!(x);
        }
        "Mephit's Enthusiasm" => {
            hit!(fly);
            grave!(fly);
            boon!();
        }
        "Methods of the Mighty" => {
            tap_it!(foe);
            mode!(0, 1, 2);
            hit!(rock, foe);
            grave!(foe, rock);
            stats!(bear, 3, 3);
            stats!(bot, 2, 2);
        }
        "Mirror Match" => {
            end!();
            blockers!();
            cast0!();
            one!(A, 4, 4);
            ready!();
            life!(A, 40);
        }
        "Mirrorweave" => {
            hit!(foe);
            stats!(bear, 4, 4);
            stats!(bot, 4, 4);
            stats!(fly, 4, 4);
            cleanup!();
        }
        "Mise" => {
            copy_to!(A, bear, Library);
            submit!();
            named!("Runeclaw Bear");
            any!();
            draw!(3);
        }
        "Misery Charm" => {
            mode!(2);
            target_b!();
            life!(B, 38);
        }
        "Mishra's Command" => {
            mode!(1, 3);
            x!(3);
            hit!(foe, bear);
            damage!(foe, 3);
            stats!(bear, 5, 2, Haste);
            cleanup!();
        }
        "Mogg Alarm" => {
            cast0!();
            many!(A, 2, 1, 1);
        }
        "Molten Exhale" => {
            hit!(foe);
            grave!(foe);
        }
        "Molten Impact" => {
            hit!(fly);
            grave!(fly);
            let t = give!("Shock");
            act(&mut g, Action::cast(t, vec![Player(B)]));
            select!(foe);
            damage!(foe, 2);
        }
        "Monastery Raid" => {
            cast0!();
            exile!(top);
            zone_n!(A, exile, 2);
        }
        "Morality Shift" => {
            cast0!();
            zone_n!(A, library, 2);
            zone_n!(A, graveyard, 26);
            moved(&g, bolt, Library);
            moved(&g, corpse, Library);
        }
        "Murdock's Crusade" => {
            mode!(0);
            hit!(foe);
            exile!(foe);
        }
        "Mutinous Massacre" => {
            submit!();
            options!(0);
            any!();
            assert_eq!(units!(B), 0);
            assert!(matches!(units!(A), 1 | 4));
        }
        "Nanogene Conversion" => {
            hit!(bear);
            stats!(foe, 2, 2);
            stats!(bot, 2, 2);
            end!();
            stats!(foe, 4, 4);
        }
        "Nasty End" => {
            let t = legend!();
            c.sacrifice = vec![t];
            cast0!();
            grave!(t);
            draw!(3);
        }
        "Neonate's Rush" => {
            hit!(foe);
            damage!(foe, 1);
            life!(B, 39);
            draw!(1);
        }
        "Nix" => {
            let u = bcast!("Memnite");
            hit!(u);
            grave!(u);
        }
        "Not of This World" => {
            extra!();
            let t = storm!(bear);
            hit!(t);
            grave!(t);
            damage!(bear, 0);
        }
        "Officious Interrogation" => {
            target_b!();
            tkn!(A, 3);
            typetoken!(A, "Clue");
        }
        "Oko's Hospitality" => {
            cast0!();
            stats!(bear, 3, 3);
            stats!(bot, 3, 3);
            cleanup!();
        }
        "Omen of Fire" => {
            let a = legend!();
            cast0!();
            returned!(island);
            assert_eq!(count(&g, A, "Island"), 0);
            assert!(g.obj(a).moved_to.is_some() || count(&g, A, "Plains") == 0);
        }
        "Once Upon a Time" => {
            submit!();
            select!(top);
            returned!(top);
            draw!(1);
        }
        "Ondu Rising" => {
            cast0!();
            atk!(bear);
            stats!(bear, 2, 2, Lifelink);
            ready!();
            life!(A, 42);
            cleanup!();
        }
        "Orim's Cure" => {
            extra!();
            hit!(bear);
            shock_it!(bear);
            damage!(bear, 0);
            shock_it!(bear);
            damage!(bear, 0);
        }
        "Otherworldly Outburst" => {
            death_token!();
        }
        "Outbreak" => {
            by_type!("Bear");
            stats!(bear, 1, 1);
            stats!(foe, 4, 4);
            cleanup!();
        }
        "Overblaze" => {
            hit!(bear);
            atk!(bear);
            ready!();
            life!(B, 36);
        }
        "Pact of Negation" => {
            counter!();
        }
        "Painful Bond" => {
            let u = give!("Rumbling Baloth");
            extra!();
            cast0!();
            draw!(3);
            play_a!(u);
            life!(A, 39);
        }
        "Parasitic Grasp" => {
            let t = add_b!("Elite Vanguard");
            hit!(t);
            grave!(t);
            life!(A, 43);
        }
        "Path of Peril" => {
            cast0!();
            grave!(bear, bot, rock);
            field!(foe, Battlefield);
            field!(fly, Battlefield);
        }
        "Patrician's Scorn" => {
            let t = add_b!("Glorious Anthem");
            cast0!();
            grave!(t);
        }
        "Perilous Predicament" => {
            cast0!();
            grave!(rock);
            assert_eq!(units!(B), 1);
        }
        "Phantasmal Extraction" => {
            let u = put_card!(B, "Memnite", Hand);
            submit!(Player(B));
            select!(u);
            exile!(u);
        }
        "Phthisis" => {
            hit!(foe);
            grave!(foe);
            life!(B, 32);
        }
        "Piracy" => {
            cast0!();
            no_mana!();
            let x = give!("Opt");
            play_a!(x);
            all_tapped!([island]);
            draw!(1);
        }
        "Pitfall Trap" => {
            enemy!(foe);
            hit!(foe);
            grave!(foe);
        }
        "Planetary Annihilation" => {
            extra!();
            cast0!();
            grave!(bear, bot, foe, rock, fly);
            assert_eq!(g.battlefield.len(), 7);
        }
        "Plasm Capture" => {
            counter!();
        }
        "Power Sink" => {
            x!(7);
            counter!();
            all_tapped!([island]);
        }
        "Practiced Offense" => {
            resolve!(Player(A), Object(bear));
            stats!(bear, 3, 3);
            stats!(bot, 2, 2);
            assert!(kw(&g, bear, Keyword::DoubleStrike) || kw(&g, bear, Keyword::Lifelink));
        }
        "Presumed Dead" => {
            hit!(bear);
            stats!(bear, 4, 2);
            let t = kill_revive!(bear);
            stats!(t, 2, 2, Menace);
        }
        "Primal Surge" => {
            let old = count(&g, A, "Forest");
            cast0!();
            mill!(A, 3);
            assert_eq!(count(&g, A, "Forest"), old + 1);
            assert_eq!(units!(A), 3);
            zone_n!(A, exile, 1);
        }
        "Prohibit" => {
            c.kicked = true;
            extra!();
            counter!();
        }
        "Prologue to Phyresis" => {
            cast0!();
            draw!(1);
            assert_eq!(g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Prophecy" => {
            target_b!();
            life!(A, 41);
            end!();
            draw!(1);
        }
        "Protege's Awakening" => {
            cast0!();
            draw!(1);
        }
        "Psychotic Episode" => {
            let t = g.player(B).hand[0];
            submit!(Player(B));
            select!(t);
            moved(&g, t, Library);
            zone_n!(B, hand, 1);
        }
        "Purphoros's Intervention" => {
            mode!(0);
            x!(3);
            cast0!();
            one!(A, 3, 1, Trample, Haste);
            end!();
            tkn!(A, 0);
        }
        "Quag Feast" => {
            hit!(foe);
            grave!(foe);
            mill!(A, 2);
        }
        "Quandrix Command" => {
            mode!(0, 2);
            hit!(foe, bear);
            returned!(foe);
            stats!(bear, 4, 4);
        }
        "Quash" => {
            end!();
            let u = put_card!(B, "Divination", Hand);
            let t = bcast!("Divination");
            submit!(Object(t));
            searched!();
            exile!(u);
            assert_eq!(g.player(B).exile.len(), 2);
        }
        "Quenchable Fire" => {
            target_b!();
            life!(B, 37);
            end!();
            end!();
            life!(B, 34);
        }
        "Radiant Smite" => {
            hit!(foe);
            grave!(foe);
        }
        "Rally for the Throne" => {
            mono!("Plains", 5);
            cast0!();
            many!(A, 2, 1, 1);
            life!(A, 44);
        }
        "Ravenous Pursuit" => {
            let u = give!("Memnite");
            hit!(bear, rock);
            grave!(rock);
            play_a!(u);
            let t = *g.battlefield.last().unwrap();
            stats!(t, 2, 2);
        }
        "Ravenous Trap" => {
            target_b!();
            exile!(dead);
            zone_n!(B, graveyard, 0);
        }
        "Read the Runes" => {
            x!(2);
            cast0!();
            mill!(A, 2);
            assert!(g.player(A).graveyard.len() >= 5 || g.battlefield.len() < 21);
        }
        "Reality Shift" => {
            hit!(foe);
            exile!(foe);
            mill!(B, 1);
            assert_eq!(units!(B), 3);
        }
        "Reality Strobe" => {
            hit!(foe);
            returned!(foe);
            exile_spell!();
        }
        "Recross the Paths" => {
            cast0!();
            raise!(top, A);
        }
        "Recruitment Drive" => {
            cast0!();
            let ts = tokens(&g, A);
            assert!(matches!(ts.len(), 2 | 3));
            assert!(ts.iter().all(|&id| matches!(pt(&g, id), (1, 1) | (2, 2))));
        }
        "Redeem the Lost" => {
            hit!(bear);
            protect!(bear);
            cleanup!();
        }
        "Redirect Lightning" => {
            let t = storm!(bear);
            submit!(Object(t));
            select!(foe);
            field!(bear, Battlefield);
            damage!(foe, 2);
        }
        "Reincarnation" => {
            hit!(bear);
            let x = give!("Shock");
            act(&mut g, Action::cast(x, vec![Object(bear)]));
            select!(corpse);
            assert_eq!(units!(A), 2);
            assert!(g.obj(bear).moved_to.is_some());
        }
        "Rejoin the Fight" => {
            cast0!();
            mill!(A, 3);
            assert_eq!(units!(A), 3);
        }
        "Release the Ants" => {
            target_b!();
            life!(B, 39);
        }
        "Remedy" => {
            extra!();
            hit!(foe);
            shock_it!(foe);
            shock_it!(foe);
            damage!(foe, 0);
        }
        "Rending Vines" => {
            hit!(rock);
            grave!(rock);
            draw!(1);
        }
        "Repulsor Blast" => {
            hit!(foe);
            grave!(foe);
            life!(B, 40);
        }
        "Research the Deep" => {
            cast0!();
            assert_eq!(
                g.player(A)
                    .hand
                    .iter()
                    .filter(|&&x| g.obj(x).card.name != n)
                    .count(),
                1
            );
        }
        "Resistance Is Futile" => {
            let t = copy_to!(A, bot, Graveyard);
            mode!(1);
            hit!(t);
            raise!(t, A);
        }
        "Reverse the Polarity" => {
            let t = add_a!("Wind Drake");
            let u = add_a!("Wall of Wood");
            mode!(1);
            cast0!();
            stats!(t, 2, 2);
            grave!(u);
        }
        "Reverse the Sands" => {
            extra!();
            check_shock!(Player(B));
            submit!();
            options!(0, 1);
            options!(1);
            any!();
            life!(A, 38);
            life!(B, 40);
        }
        "Revive the Fallen" => {
            hit!(corpse);
            returned!(corpse);
        }
        "Ride the Avalanche" => {
            let t = give!("Runeclaw Bear");
            cast0!();
            act(&mut g, Action::cast(t, vec![]));
            select!(bear);
            stats!(bear, 4, 4);
        }
        "Rise of the Eldrazi" => {
            extra!();
            resolve!(Object(foe), Player(A));
            grave!(foe);
            draw!(4);
            exile_spell!();
            end!();
            assert_eq!(g.pending().player(), Some(A));
        }
        "Rise to Glory" => {
            mode!(0);
            hit!(corpse);
            raise!(corpse, A);
        }
        "Rith's Charm" => {
            mode!(1);
            cast0!();
            many!(A, 3, 1, 1);
        }
        "River Heralds' Boon" => {
            empty_target!(bear);
            assert_eq!(plus(&g, bear), 1);
        }
        "Riveteers Charm" => {
            mode!(0);
            target_b!();
            grave!(foe);
        }
        "Roar of Jukai" => {
            atk!(bear);
            block!(foe, bear);
            cast0!();
            stats!(bear, 4, 4);
            stats!(foe, 4, 4);
            stats!(bot, 1, 1);
        }
        "Role Reversal" => {
            hit!(bear, foe);
            own!(bear, B);
            own!(foe, A);
        }
        "Root Manipulation" => {
            cast0!();
            stats!(bear, 4, 4, Menace);
            atk!(bear, bot);
            life!(A, 42);
            cleanup!();
            assert!(!kw(&g, bear, Keyword::Menace));
        }
        "Runeflare Trap" => {
            target_b!();
            life!(B, 38);
        }
        "Rushed Rebirth" => {
            hit!(bear);
            let x = give!("Shock");
            act(&mut g, Action::cast(x, vec![Object(bear)]));
            searched!();
            grave!(bear);
            assert_eq!(count(&g, A, "Memnite"), 2);
        }
        "Saheeli's Artistry" => {
            mode!(1);
            hit!(foe);
            one!(A, 4, 4);
        }
        "Saji's Torrent" => {
            cast0!();
            assert!([foe, fly, rock, bear, bot]
                .iter()
                .any(|&id| g.obj(id).tapped));
        }
        "Sanity Grinding" => {
            target_b!();
            mill!(B, 2);
            mill!(A, 0);
        }
        "Saproling Symbiosis" => {
            cast0!();
            many!(A, 2, 1, 1);
        }
        "Searing Barrage" => {
            mono!("Mountain", 6);
            hit!(foe);
            grave!(foe);
            life!(B, 37);
        }
        "Seasons Past" => {
            submit!();
            select!(corpse);
            returned!(corpse);
            assert_eq!(g.obj(g.player(A).library[0]).card.name, n);
        }
        "See the Truth" => {
            submit!();
            select!(top);
            returned!(top);
            draw!(1);
            mill!(A, 1);
        }
        "Serpentine Spike" => {
            hit!(rock, fly, foe);
            exile!(rock, fly, foe);
        }
        "Sewer Plague" => {
            hit!(foe);
            stats!(foe, 2, 2);
            end!();
            stats!(foe, 1, 1);
        }
        "Shade's Breath" => {
            extra!();
            cast0!();
            assert!(subtype(&g, bear, "Shade"));
            activate(&mut g, bear, &[]);
            stats!(bear, 3, 3);
            cleanup!();
        }
        "Shadowbane" => {
            end!();
            enemy!(foe);
            submit!();
            select!(foe);
            ready!();
            life!(A, 40);
        }
        "Sheoldred's Edict" => {
            mode!(0);
            cast0!();
            assert_eq!(units!(B), 2);
        }
        "Showstopping Surprise" => {
            hit!(bear);
            grave!(bot, rock, fly);
            damage!(foe, 2);
            damage!(bear, 0);
        }
        "Shrewd Negotiation" => {
            hit!(bot, foe);
            own!(bot, B);
            own!(foe, A);
        }
        "Silence" => {
            let t = put_card!(B, "Shock", Hand);
            mana(&mut g, db, B);
            cast0!();
            act(&mut g, Action::Pass);
            assert!(!casting(&g, B, t));
        }
        "Silver Scrutiny" => {
            x!(3);
            cast0!();
            draw!(3);
        }
        "Silverflame Ritual" => {
            mono!("Plains", 5);
            cast0!();
            stats!(bear, 3, 3, Vigilance);
            stats!(bot, 2, 2, Vigilance);
        }
        "Sinister Reflections" => {
            targeted!(bear, bot);
            draw!(2);
            foretold!("Runeclaw Bear");
            foretold!("Memnite");
        }
        "Skull Storm" => {
            cast0!();
            assert_eq!(units!(B), 2);
            life!(B, 40);
        }
        "Slaughter Pact" => {
            hit!(foe);
            grave!(foe);
        }
        "Slime Against Humanity" => {
            copy_to!(A, src, Exile);
            copy_to!(A, src, Graveyard);
            cast0!();
            one!(A, 4, 4, Trample);
        }
        "Slingbow Trap" => {
            enemy!(fly);
            hit!(fly);
            grave!(fly);
        }
        "Solar Blast" => {
            target_b!();
            life!(B, 37);
        }
        "Solidarity of Heroes" => {
            buff!(bot);
            buff!(bear);
            targeted!(bear, bot);
            stats!(bear, 4, 4);
            stats!(bot, 3, 3);
        }
        "Solstice Revelations" => {
            cast0!();
            exile!(top);
            mill!(A, 2);
            foretold!("Wind Drake");
            zone_n!(A, exile, 1);
        }
        "Song of Blood" => {
            cast0!();
            mill!(A, 4);
            atk!(bear);
            stats!(bear, 4, 2);
            cleanup!();
        }
        "Soul Exchange" => {
            auto!();
            assert_eq!(g.player(A).exile.len(), 1);
            raise!(corpse, A);
        }
        "Soul Immolation" => {
            x!(2);
            c.cost_picks = vec![vec![bear]];
            cast0!();
            life!(B, 38);
            damage!(foe, 2);
            grave!(rock, fly, bear);
        }
        "Soul Parry" => {
            targeted!(bear, bot);
            atk!(bear, bot);
            ready!();
            life!(B, 40);
        }
        "Soul Partition" => {
            hit!(foe);
            exile!(foe);
        }
        "Soul Reap" => {
            hit!(fly);
            grave!(fly);
            life!(B, 40);
        }
        "Spectacular Pileup" => {
            let t = add_b!("Darksteel Myr");
            cast0!();
            grave!(bear, bot, foe, fly, rock, t);
        }
        "Spectacular Showdown" => {
            hit!(foe);
            stats!(foe, 4, 4, DoubleStrike);
        }
        "Specter's Shriek" => {
            let t = put_card!(B, "Shock", Hand);
            let u = give!("Memnite");
            submit!(Player(B));
            select!(t);
            exile!(t, u);
        }
        "Spell Snuff" => {
            counter!();
        }
        "Spider-Sense" => {
            end!();
            let t = bcast!("Divination");
            hit!(t);
            grave!(t);
        }
        "Spin into Myth" => {
            hit!(foe);
            moved(&g, foe, Library);
            zone_n!(B, library, 26);
        }
        "Split the Spoils" => {
            let x = copy_to!(A, bot, Graveyard);
            targeted!(corpse, x);
            assert!(g.obj(x).moved_to.is_some() && g.obj(corpse).moved_to.is_some());
            assert_eq!(g.player(A).graveyard.len() + g.player(A).hand.len(), 4);
        }
        "Spry and Mighty" => {
            cast0!();
            draw!(1);
            stats!(bear, 3, 3, Trample);
            stats!(bot, 2, 2, Trample);
            cleanup!();
        }
        "Stinging Study" => {
            commander!();
            cast0!();
            draw!(1);
            life!(A, 39);
        }
        "Storyweave" => {
            mode!(0);
            hit!(bear);
            assert_eq!(plus(&g, bear), 2);
        }
        "Strength of the Tajuru" => {
            x!(3);
            hit!(bear);
            stats!(bear, 5, 5);
        }
        "Subterranean Tremors" => {
            x!(8);
            cast0!();
            grave!(bear, bot, foe, rock);
            field!(fly, Battlefield);
            one!(A, 8, 8);
        }
        "Summoner's Pact" => {
            search_hand!("Runeclaw Bear");
        }
        "Suntail Squadron" => {
            let s = db.script_text("Suntail Hawk").unwrap();
            let lib = mtg_engine::CardDb::from_texts([s.as_str()]);
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(lib)));
            cast0!();
            draw!(7);
            assert!(g
                .player(A)
                .hand
                .iter()
                .all(|&id| g.obj(id).card.name == "Suntail Hawk"));
        }
        "Supper for Spiders" => {
            extra!();
            dies!(fly);
            cast0!();
            let t = on_board!(A, "Wind Drake");
            assert!(subtype(&g, t, "Food"));
            assert!(!g.is_creature(t));
        }
        "Surge of Salvation" => {
            cast0!();
            stats!(bear, 2, 2, Hexproof);
            shock_it!(bear);
            damage!(bear, 0);
            end!();
            assert!(!kw(&g, bear, Keyword::Hexproof));
        }
        "Surge to Victory" => {
            hit!(bolt);
            exile!(bolt);
            stats!(bear, 3, 2);
            stats!(bot, 2, 1);
        }
        "Survival Cache" => {
            cast0!();
            life!(A, 42);
            draw!(1);
            exile_spell!();
        }
        "Suspended Sentence" => {
            hit!(foe);
            grave!(foe);
            life!(B, 37);
            exile_spell!();
        }
        "Swarm Surge" => {
            cast0!();
            stats!(bear, 4, 2);
            stats!(bot, 3, 1, FirstStrike);
            cleanup!();
            assert!(!kw(&g, bot, Keyword::FirstStrike));
        }
        "Systems Override" => {
            tap_it!(foe);
            hit!(foe);
            own!(foe, A);
            stats!(foe, 4, 4, Haste);
            assert!(!g.obj(foe).tapped);
            end!();
            own!(foe, B);
        }
        "Take to the Streets" => {
            let citizen = put_card!(A, "Animal Attendant", Battlefield);
            cast0!();
            stats!(citizen, 5, 5, Vigilance);
            stats!(bear, 4, 4);
            stats!(bot, 3, 3);
            let late = copy_to!(A, bear, Battlefield);
            stats!(late, 2, 2);
            cleanup!();
            stats!(citizen, 2, 2);
            assert!(!kw(&g, citizen, Keyword::Vigilance));
        }
        "Tariff" => {
            no_mana!();
            extra!();
            cast0!();
            grave!(foe, bear);
        }
        "Team Tactics" => {
            hit!(bear);
            stats!(bear, 2, 2, DoubleStrike);
            cleanup!();
        }
        "Tegwyll's Scouring" => {
            cast0!();
            grave!(bear, bot, foe, fly, rock);
            many!(A, 3, 1, 1, Flying);
        }
        "Temporal Extortion" => {
            submit!();
            options!(1);
            options!(1);
            any!();
            end!();
            assert_eq!(g.pending().player(), Some(A));
        }
        "Temporal Firestorm" => {
            cast0!();
            grave!(bear, bot, foe, rock, fly);
        }
        "Temporary Truce" => {
            cast0!();
            assert_eq!(g.player(A).life + 2 * g.player(A).hand.len() as i32, 44);
            assert_eq!(g.player(B).life + 2 * g.player(B).hand.len() as i32, 48);
        }
        "Terminal Velocity" => {
            let x = give!("Rumbling Baloth");
            submit!();
            select!(x);
            let u = raise!(x, A);
            stats!(u, 4, 4, Haste);
            end!();
            grave!(u, foe, fly, bear, bot, rock);
        }
        "Test of Conviction" => {
            mode!(1);
            target_b!();
            draw!(2);
            zone_n!(B, hand, 3);
        }
        "Test of Talents" => {
            end!();
            let u = put_card!(B, "Divination", Hand);
            let t = bcast!("Divination");
            submit!(Object(t));
            searched!();
            exile!(u);
            zone_n!(B, hand, 4);
        }
        "The Elderspell" => {
            let t = add_b!("Jace, Memory Adept");
            let u = add_a!("Liliana Vess");
            hit!(t);
            grave!(t);
            assert!(g.obj(u).counters.values().sum::<i32>() >= 2);
        }
        "The End" => {
            let t = copy_to!(B, foe, Hand);
            submit!(Object(foe));
            searched!();
            exile!(foe, t);
        }
        "Thoughtweft's Call" => {
            let t = give!("Memnite");
            mode!(1);
            cast0!();
            play_a!(t);
            let z = *g.battlefield.last().unwrap();
            stats!(z, 2, 2);
        }
        "Thraben Charm" => {
            mode!(0);
            hit!(foe);
            grave!(foe);
        }
        "Time to Feed" => {
            hit!(rock, bear);
            grave!(rock);
            damage!(bear, 1);
            life!(A, 43);
        }
        "Timeline Inquiry" => {
            cast0!();
            draw!(2);
            mill!(A, 3);
        }
        "Titan's Revenge" => {
            x!(3);
            target_b!();
            life!(B, 37);
        }
        "Tithe" => {
            submit!(Player(B));
            searched!();
            draw!(1);
            foretold!("Plains");
        }
        "Torch the Witness" => {
            x!(3);
            hit!(foe);
            grave!(foe);
            typetoken!(A, "Clue");
        }
        "Touch of Vitae" => {
            tap_it!(bear);
            hit!(bear);
            stats!(bear, 2, 2, Haste);
            activate(&mut g, bear, &[]);
            assert!(!g.obj(bear).tapped);
            end!();
            draw!(1);
        }
        "Trial of Agony" => {
            targeted!(foe, fly);
            assert_eq!(units!(B), 2);
            field!(rock, Battlefield);
        }
        "Trickery Charm" => {
            mode!(0);
            hit!(bear);
            stats!(bear, 2, 2, Flying);
            cleanup!();
        }
        "Tune Up" => {
            let t = grave_copy!("Smuggler's Copter");
            hit!(t);
            let u = raise!(t, A);
            stats!(u, 3, 3, Flying);
        }
        "Tunnel Vision" => {
            submit!(Player(B));
            named!("Shock");
            any!();
            mill!(B, 2);
            zone_n!(B, graveyard, 3);
        }
        "Turn Inside Out" => {
            hit!(bear);
            stats!(bear, 5, 2);
            dies!(bear);
            mill!(A, 2);
            assert_eq!(units!(A), 2);
        }
        "Turtles in Time" => {
            cast0!();
            assert_eq!(units!(A) + units!(B), 0);
            exile_spell!();
        }
        "Twilight's Call" => {
            cast0!();
            raise!(corpse, A);
            raise!(dead, B);
        }
        "Twinstrike" => {
            targeted!(foe, fly);
            grave!(foe, fly);
        }
        "Ugin's Binding" => {
            hit!(foe);
            returned!(foe);
        }
        "Ultimate Nullification" => {
            let t = legend!();
            c.sacrifice = vec![t];
            cast0!();
            exile!(foe, fly, rock, bear, bot, dead, corpse, bolt);
            assert_eq!(g.obj(g.player(A).library[0]).card.name, n);
        }
        "Unbreakable Formation" => {
            cast0!();
            stats!(bear, 3, 3, Indestructible, Vigilance);
            stats!(bot, 2, 2, Indestructible, Vigilance);
            end!();
            stats!(bear, 3, 3);
            assert!(!kw(&g, bear, Keyword::Vigilance) && !kw(&g, bear, Keyword::Indestructible));
        }
        "Underworld Fires" => {
            cast0!();
            exile!(bot, rock);
            damage!(foe, 1);
            damage!(fly, 1);
        }
        "Unexpected Allies" => {
            copy_to!(A, bear, Battlefield);
            hit!(bear);
            stats!(bear, 4, 2, FirstStrike);
            cleanup!();
        }
        "Unexpected Results" => {
            cast0!();
            mill!(A, 1);
        }
        "Unholy Hunger" => {
            grave_copy!("Shock");
            hit!(foe);
            grave!(foe);
            life!(A, 42);
        }
        "Unified Strike" => {
            add_a!("Elite Vanguard");
            enemy!(rock);
            hit!(rock);
            exile!(rock);
        }
        "Unified Will" => {
            add_a!("Runeclaw Bear");
            add_a!("Runeclaw Bear");
            counter!();
        }
        "Unite the Coalition" => {
            mode!(1, 1, 2, 3, 4);
            resolve!(Player(A), Player(A), Player(B), Player(B), Object(rock));
            draw!(2);
            exile!(dead);
            life!(B, 38);
            grave!(rock);
        }
        "Unleash the Inferno" => {
            submit!(Object(foe));
            select!(rock);
            grave!(foe, rock);
        }
        "Unnatural Aggression" => {
            hit!(bear, rock);
            exile!(rock);
            damage!(bear, 1);
        }
        "Unnatural Moonrise" => {
            hit!(bear);
            stats!(bear, 3, 2, Trample);
            atk!(bear);
            ready!();
            draw!(1);
        }
        "Unravel" => {
            counter!();
        }
        "Unstable Footing" => {
            extra!();
            c.kicked = true;
            target_b!();
            life!(B, 35);
        }
        "Ureni's Counsel" => {
            let x = put_card!(A, "Shivan Dragon", Library);
            cast0!();
            returned!(x);
            draw!(1);
        }
        "Urge to Feed" => {
            hit!(foe);
            stats!(foe, 1, 1);
        }
        "Urza's Command" => {
            let orig = g.clone();
            mode!(0, 1);
            cast0!();
            stats!(foe, 2, 4);
            typetoken!(A, "Powerstone");
            all_tapped!(tokens(&g, A));
            g = orig;
            mode!(1, 2);
            cast0!();
            tkn!(A, 2);
            let id = tokens(&g, A)
                .into_iter()
                .find(|&id| subtype(&g, id, "Construct"))
                .unwrap();
            stats!(id, 3, 3);
            all_tapped!(tokens(&g, A));
        }
        "Valiant Endeavor" => {
            cast0!();
            let ts = tokens(&g, A);
            assert!((1..=6).contains(&ts.len()));
            for t in ts {
                stats!(t, 2, 2, Vigilance);
            }
        }
        "Valiant Farewell" => {
            extra!();
            hit!(bear);
            stats!(bear, 4, 2);
            draw!(1);
            dies!(bear);
            boon!();
        }
        "Vengeant Earth" => {
            hit!(land);
            stats!(land, 4, 4, Haste);
            assert!(subtype(&g, land, "Elemental"));
        }
        "Venture Forth" => {
            let z = count(&g, A, "Forest");
            cast0!();
            mill!(A, 1);
            exile_spell!();
            assert_eq!(count(&g, A, "Forest"), z + 1);
        }
        "Verdant Crescendo" => {
            submit!();
            select!(top);
            let t = raise!(top, A);
            all_tapped!([t]);
        }
        "Vine Snare" => {
            cast0!();
            atk!(bear, bot);
            ready!();
            life!(B, 40);
        }
        "Violent Urge" => {
            hit!(bear);
            stats!(bear, 3, 2, FirstStrike);
            cleanup!();
        }
        "Viral Spawning" => {
            cast0!();
            one!(A, 3, 3);
        }
        "Vivien's Invocation" => {
            let t = copy_to!(A, bear, Library);
            submit!();
            advance(&mut g, Some(Object(t)), |s| {
                s.obj(t).moved_to.is_some() || quiet(s)
            });
            select!(foe);
            raise!(t, A);
            damage!(foe, 2);
        }
        "Vivien's Stampede" => {
            cast0!();
            stats!(bear, 2, 2, Trample, Vigilance);
            atk!(bear);
            ready!();
            draw!(1);
            end!();
            assert!(!kw(&g, bear, Keyword::Vigilance) && !kw(&g, bear, Keyword::Trample));
        }
        "Wail of the Forgotten" => {
            mode!(0);
            hit!(foe);
            returned!(foe);
        }
        "Wake to Slaughter" => {
            let t = copy_to!(A, bot, Graveyard);
            targeted!(t, corpse);
            draw!(1);
            assert_eq!(units!(A), 3);
            assert!(g.battlefield.iter().any(|&i| kw(&g, i, Keyword::Haste)));
        }
        "Warrior's Stand" => {
            enemy!(foe);
            cast0!();
            stats!(bear, 4, 4);
            stats!(bot, 3, 3);
            cleanup!();
        }
        "Wash Away" => {
            end!();
            let t = bcast!("Memnite");
            auto!();
            grave!(t);
        }
        "Wave of Vitriol" => {
            cast0!();
            grave!(rock, bot);
            field!(land, Battlefield);
        }
        "Weed Strangle" => {
            hit!(foe);
            grave!(foe);
        }
        "Welcome the Dead" => {
            cast0!();
            draw!(1);
            life!(A, 38);
            let t = one!(A, 2, 2);
            all_tapped!([t]);
        }
        "West Coast Expansion" => {
            x!(3);
            cast0!();
            draw!(3);
        }
        "What Must Be Done" => {
            mode!(0);
            cast0!();
            grave!(bear, bot, foe, fly, rock);
        }
        "Wheel and Deal" => {
            target_b!();
            zone_n!(B, hand, 7);
            draw!(1);
        }
        "Whiteout" => {
            cast0!();
            assert!(!kw(&g, fly, Keyword::Flying));
            let gy = moved(&g, g.obj(src).moved_to.unwrap(), Graveyard);
            let sacrifice = |s: &Game, land: ObjectId| {
                s.legal_actions_of_card(A, gy).into_iter().find(
                    |a| matches!(a,Action::Activate{choices,..} if choices.sacrifice==vec![land]),
                )
            };
            assert!(g.legal_actions_of_card(A, gy).is_empty());
            assert!(sacrifice(&g, land).is_none());
            let snow = put(&mut g, db, A, "Snow-Covered Island", Battlefield);
            let other = put(&mut g, db, A, "Snow-Covered Forest", Battlefield);
            assert!(sacrifice(&g, other).is_some());
            let recover = sacrifice(&g, snow).expect("no snow payment");
            let mut illegal = recover.clone();
            if let Action::Activate { choices, .. } = &mut illegal {
                choices.sacrifice = vec![land];
            }
            assert!(g.check_action(A, &illegal).is_err());
            act(&mut g, recover);
            moved(&g, snow, Graveyard);
            assert_eq!(g.obj(gy).zone, Graveyard);
            assert!(g.battlefield.contains(&other) && g.battlefield.contains(&land));
            pass(&mut g);
            let restored = moved(&g, gy, Hand);
            assert!(g.player(A).hand.contains(&restored));
            assert!(!kw(&g, fly, Keyword::Flying));
            end!();
            stats!(fly, 2, 2, Flying);
        }
        "Widow's Bite" => {
            mode!(1);
            hit!(fly);
            grave!(fly);
        }
        "Wild Ricochet" => {
            let t = storm!(bear);
            submit!(Object(t));
            select!(foe);
            grave!(foe);
            damage!(bear, 0);
        }
        "Wildcall" => {
            x!(3);
            cast0!();
            mill!(A, 1);
            let id = *g.battlefield.last().unwrap();
            stats!(id, 5, 5);
        }
        "Winter Sky" => {
            cast0!();
            match g.player(A).life {
                39 => {
                    life!(B, 39);
                    grave!(bot, rock);
                }
                40 => {
                    draw!(1);
                    zone_n!(B, hand, 3);
                }
                _ => panic!(),
            }
        }
        "Wish Good Luck" => {
            cast0!();
            tkn!(A, 3);
            typetoken!(A, "Food");
            typetoken!(A, "Treasure");
            typetoken!(A, "Vehicle");
        }
        "Witherbloom Charm" => {
            mode!(2);
            hit!(rock);
            grave!(rock);
        }
        "Word of Command" => {
            let t = put_card!(B, "Memnite", Hand);
            submit!(Player(B));
            select!(t);
            assert_eq!(count(&g, B, "Memnite"), 2);
        }
        "Word of Undoing" => {
            hit!(foe);
            returned!(foe);
        }
        "World at War" => {
            cast0!();
            atk!(bear);
            ready!();
            assert!(g.obj(bear).tapped);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(g.turn, 5);
            assert!(!g.obj(bear).tapped);
        }
        "Yawgmoth's Will" => {
            cast0!();
            let a = g
                .legal_actions_of_card(A, bolt)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.targets[0][0]==Player(B)))
                .unwrap();
            act(&mut g, a);
            any!();
            life!(B, 38);
            assert!(g
                .player(A)
                .exile
                .iter()
                .any(|&i| g.obj(i).card.name == "Shock"));
        }
        "You Line Up the Shot" => {
            mode!(2);
            cast0!();
            draw!(1);
        }
        "Yuan-Ti Scaleshield" => {
            cast0!();
            stats!(bear, 2, 2, Hexproof, Indestructible);
            stats!(bot, 1, 1, Hexproof, Indestructible);
            cleanup!();
            assert!(!kw(&g, bear, Keyword::Hexproof) && !kw(&g, bear, Keyword::Indestructible));
        }
        "Zealous Display" => {
            cast0!();
            stats!(bear, 4, 2);
            stats!(bot, 3, 1);
            cleanup!();
        }
        "Zuko's Conviction" => {
            extra!();
            c.kicked = true;
            hit!(corpse);
            let t = raise!(corpse, A);
            all_tapped!([t]);
        }
        _ => panic!("unhandled {n}"),
    }
}
