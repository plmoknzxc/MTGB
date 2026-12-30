#![allow(dead_code, unused_macros)]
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

    macro_rules! amount {
        ($id:expr,$n:expr) => {
            assert_eq!(g.obj($id).counters.values().sum::<i32>(), $n)
        };
    }
    macro_rules! plus_n {
        ($id:expr,$n:expr) => {
            assert_eq!(plus(&g, $id), $n)
        };
    }
    macro_rules! board {
        ($id:expr) => {
            field!($id, Battlefield)
        };
    }
    macro_rules! cast_target {
        ($t:expr) => {
            submit!(Object($t))
        };
    }
    macro_rules! totals {
        ($a:expr,$b:expr) => {{
            assert_eq!(units!(A), $a);
            assert_eq!(units!(B), $b);
        }};
    }
    macro_rules! spent {
        () => {
            g.obj(src).moved_to.unwrap()
        };
    }
    macro_rules! exiled {
        () => {
            moved(&g, spent!(), Exile)
        };
    }
    macro_rules! done {
        () => {
            g.obj(spent!()).moved_to.unwrap()
        };
    }
    macro_rules! head {
        ($p:expr,$name:expr) => {
            put_card!($p, $name, Library)
        };
    }
    macro_rules! library {
        ($p:expr,$n:expr) => {
            zone_n!($p, library, $n)
        };
    }
    macro_rules! next_a {
        () => {{
            end!();
            end!();
        }};
    }
    macro_rules! from_b {
        ($nm:expr) => {{
            mana(&mut g, db, B);
            let t = put_card!(B, $nm, Hand);
            next!();
            act(&mut g, Action::cast(t, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            moved(&g, t, Stack)
        }};
    }
    macro_rules! next {
        () => {
            next(&mut g)
        };
    }
    macro_rules! token {($n:expr,$p:expr,$t:expr $(,$kw:ident)*)=>{{tkn!(A,$n);for i in tokens(&g,A){stats!(i,$p,$t $(,$kw)*);}}}}
    macro_rules! lightning {
        ($id:expr) => {{
            let t = give!("Lightning Bolt");
            cast(&mut g, t, vec![Object($id)]);
        }};
    }
    macro_rules! count_n {
        ($p:expr,$name:expr,$n:expr) => {
            assert_eq!(count(&g, $p, $name), $n)
        };
    }
    macro_rules! selected {
        ($t:expr) => {
            advance(&mut g, Some($t), quiet)
        };
    }
    macro_rules! deck {
        ($n:expr) => {
            library!(A, $n)
        };
    }
    macro_rules! health {
        ($n:expr) => {
            life!(B, $n)
        };
    }
    macro_rules! enchanted {
        () => {
            add_b!("Glorious Anthem")
        };
    }
    macro_rules! both {
        () => {
            mode!(0, 1)
        };
    }
    macro_rules! twin {
        () => {
            attack(&mut g, &[bear, bot], B)
        };
    }
    macro_rules! stop {
        ($id:expr) => {
            assert!(!casting(&g, A, $id))
        };
    }
    macro_rules! active {
        ($id:expr) => {{
            let a = g
                .legal_actions_of_card(A, $id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("missing ability");
            act(&mut g, a);
            any!();
        }};
    }
    macro_rules! cardpick {($($id:expr),+)=>{{advance(&mut g,None,|s|matches!(s.pending(),Decision::PickCards{..})||quiet(s));let cards=vec![$($id),+];act(&mut g,Action::PickCards{cards});}}}
    macro_rules! low {
        () => {
            extra!()
        };
    }
    macro_rules! unit {
        ($n:expr) => {
            assert_eq!(units!(A), $n)
        };
    }
    macro_rules! foes {
        ($n:expr) => {
            assert_eq!(units!(B), $n)
        };
    }
    macro_rules! loot {
        ($n:expr) => {
            zone_n!(B, hand, $n)
        };
    }
    macro_rules! cooldown {
        () => {
            advance(&mut g, None, |s| quiet(s) && s.step == Step::Main2)
        };
    }
    macro_rules! attack_b {
        () => {{
            end!();
            enemy!(foe);
        }};
    }
    macro_rules! test_block {
        () => {{
            atk!(bear);
            block!(foe, bear);
        }};
    }
    macro_rules! mag {
        ($id:expr,$n:expr) => {
            g.dev(DevOp::Counters {
                card: $id,
                kind: CounterKind::P1P1,
                delta: $n,
            })
            .unwrap()
        };
    }
    macro_rules! draw_one {
        () => {
            draw!(1)
        };
    }
    macro_rules! tapped {
        ($id:expr) => {
            assert!(g.obj($id).tapped)
        };
    }
    macro_rules! untapped {
        ($id:expr) => {
            assert!(!g.obj($id).tapped)
        };
    }
    let peer = g.player(B).hand[0];
    let second = g.player(A).library[23];

    macro_rules! take_n {
        ($n:expr) => {{
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::PickCards { .. }) || quiet(s)
            });
            let Decision::PickCards { options, .. } = g.pending() else {
                panic!("no cards")
            };
            act(
                &mut g,
                Action::PickCards {
                    cards: options.into_iter().take($n).collect(),
                },
            );
        }};
    }
    macro_rules! poison {
        () => {
            assert_eq!(g.player(B).counters.values().sum::<i32>(), 1)
        };
    }
    macro_rules! switch {
        () => {{
            end!();
            act(&mut g, Action::Pass);
        }};
    }
    macro_rules! move_id {
        ($id:expr) => {
            g.obj($id).moved_to.expect("missing move")
        };
    }
    macro_rules! token_sizes {($($size:expr),+)=>{{let mut v=tokens(&g,A).into_iter().map(|i|pt(&g,i)).collect::<Vec<_>>();v.sort();assert_eq!(v,[$($size),+]);}}}

    macro_rules! reply_shock {
        () => {{
            let u = put_card!(B, "Shock", Hand);
            mana(&mut g, db, B);
            act(&mut g, Action::Pass);
            act(&mut g, Action::cast(u, vec![Player(A)]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            moved(&g, u, Stack)
        }};
    }
    macro_rules! respond {
        () => {{
            let t = from_b!("Divination");
            hit!(t);
            grave!(t);
        }};
    }
    macro_rules! cnt {
        ($id:expr,$k:expr,$n:expr) => {
            g.dev(DevOp::Counters {
                card: $id,
                kind: $k,
                delta: $n,
            })
            .unwrap()
        };
    }
    macro_rules! empower {
        ($n:expr) => {
            amount!(find(&g, A, "Jace Token"), $n)
        };
    }
    macro_rules! pile {
        ($n:expr) => {{
            advance(&mut g, None, |s| {
                matches!(
                    s.pending(),
                    Decision::PickCards {
                        purpose: Purpose::SeparatePiles,
                        ..
                    }
                ) || quiet(s)
            });
            take_n!($n);
            any!()
        }};
    }
    macro_rules! more {
        () => {
            end!();
            assert_eq!(g.pending().player(), Some(A))
        };
    }
    macro_rules! exchange {
        ($t:expr,$u:expr) => {{
            targeted!($t, $u);
            own!($t, B);
            own!($u, A);
        }};
    }
    macro_rules! choose_mode {
        ($m:expr,$t:expr) => {{
            mode!($m);
            hit!($t);
        }};
    }

    match n {
        "Absorb Energy" => {
            counter!();
        }
        "Academic Ascent" => {
            hit!(bear);
            stats!(bear, 4, 4, Flying);
            empower!(2);
        }
        "Aether Snap" => {
            buff!(bear);
            let u = give!("Raise the Alarm");
            play_a!(u);
            cast0!();
            plus_n!(bear, 0);
            tkn!(A, 0);
        }
        "Aethersnatch" => {
            let t = from_b!("Runeclaw Bear");
            hit!(t);
            raise!(t, A);
        }
        "Airbender's Reversal" => {
            enemy!(foe);
            mode!(0);
            hit!(foe);
            grave!(foe);
        }
        "Akroma's Will" => {
            mode!(1);
            cast0!();
            stats!(bear, 2, 2, Lifelink, Indestructible);
            protect!(bot);
        }
        "Alrund's Epiphany" => {
            cast0!();
            token!(2, 1, 1, Flying);
            exile_spell!();
            end!();
            assert_eq!(g.pending().player(), Some(A));
        }
        "Anchor to Reality" => {
            let t = head!(A, "Bonesplitter");
            c.sacrifice = vec![bear];
            submit!();
            select!(t);
            grave!(bear);
            raise!(t, A);
        }
        "Anoint with Affliction" => {
            hit!(fly);
            exile!(fly);
        }
        "Arcane Endeavor" => {
            cast0!();
            assert!((1..=8).contains(&g.player(A).hand.len()));
        }
        "Arcbond" => {
            hit!(foe);
            shock_it!(foe);
            grave!(bear, bot, fly, rock);
            life!(A, 38);
            health!(38);
        }
        "Argothian Uprooting" => {
            x!(1);
            hit!(land);
            stats!(land, 2, 2, Reach, Haste);
            plus_n!(land, 2);
        }
        "Arm with Aether" => {
            cast0!();
            atk!(bear);
            ready!();
            health!(38);
            foes!(2);
        }
        "Ashnod's Intervention" => {
            hit!(bear);
            stats!(bear, 4, 2);
            shock_it!(bear);
            let z = move_id!(bear);
            returned!(z);
        }
        "Assassin's Blade" => {
            enemy!(foe);
            hit!(foe);
            grave!(foe);
        }
        "Atlantis Attacks" => {
            let alt = g.clone();
            mode!(0);
            target_a!();
            token!(1, 6, 5, Hexproof);
            g = alt;
            mode!(1);
            targeted!(foe, fly);
            returned!(foe, fly);
        }
        "Audacious Swap" => {
            hit!(rock);
            moved(&g, rock, Library);
            library!(B, 25);
        }
        "Aurelia's Fury" => {
            x!(2);
            hit!(foe);
            damage!(foe, 2);
            tapped!(foe);
        }
        "Awe Strike" => {
            atk!(bear);
            hit!(bear);
            ready!();
            life!(A, 42);
            health!(40);
        }
        "Azorius Ploy" => {
            test_block!();
            hit!(foe, foe);
            ready!();
            board!(bear);
            damage!(foe, 0);
        }
        "Baloth Cage Trap" => {
            cast0!();
            token!(1, 4, 4);
        }
        "Banishing Slash" => {
            add_a!("Glorious Anthem");
            hit!(rock);
            grave!(rock);
            token!(1, 3, 3, Vigilance);
        }
        "Barroom Brawl" => {
            submit!(Object(bear), Object(fly));
            no!();
            grave!(bear, fly);
        }
        "Bestial Menace" => {
            cast0!();
            tkn!(A, 3);
            let mut v = tokens(&g, A)
                .into_iter()
                .map(|i| pt(&g, i))
                .collect::<Vec<_>>();
            v.sort();
            assert_eq!(v, [(1, 1), (2, 2), (3, 3)]);
        }
        "Bite Down on Crime" => {
            hit!(bear, foe);
            stats!(bear, 4, 2);
            grave!(foe);
        }
        "Bite of the Black Rose" => {
            cast0!();
            stats!(foe, 2, 2);
            grave!(fly, rock);
        }
        "Blasphemous Edict" => {
            cast0!();
            totals!(0, 0);
        }
        "Blood Lust" => {
            hit!(bear);
            stats!(bear, 6, 1);
        }
        "Blood on the Snow" => {
            mode!(0);
            cast0!();
            grave!(bear, fly, foe);
            unit!(1);
            foes!(0);
        }
        "Boneyard Parley" => {
            c.targets = vec![vec![Object(corpse), Object(dead)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            take_n!(1);
            any!();
            unit!(3);
            foes!(3);
        }
        "Borrowed Grace" => {
            both!();
            cast0!();
            stats!(bear, 4, 4);
            stats!(bot, 3, 3);
        }
        "Borrowed Knowledge" => {
            let u = give!("Shock");
            mode!(1);
            cast0!();
            grave!(u);
            draw!(1);
        }
        "Brace for Impact" => {
            let u = add_a!("Watchwolf");
            hit!(u);
            shock_it!(u);
            plus_n!(u, 2);
            damage!(u, 0);
        }
        "Branching Bolt" => {
            both!();
            hit!(fly, foe);
            grave!(fly);
            damage!(foe, 3);
        }
        "Brilliance Unleashed" => {
            let u = copy_to!(A, bot, Graveyard);
            both!();
            hit!(foe, u);
            grave!(foe);
            raise!(u, A);
        }
        "Brilliant Ultimatum" => {
            cast0!();
            deck!(20);
            zone_n!(A, exile, 5);
        }
        "Broken Ambitions" => {
            x!(3);
            head!(A, "Wind Drake");
            counter!();
            library!(B, 21);
        }
        "Bumi's Feast Lecture" => {
            hit!(land);
            plus_n!(land, 2);
            stats!(land, 2, 2, Haste);
            tkn!(A, 1);
        }
        "Calamity's Wake" => {
            let u = give!("Shock");
            cast0!();
            exile!(dead, corpse, bolt);
            exile_spell!();
            stop!(u);
        }
        "Candles' Glow" => {
            resolve!(Player(A));
            check_shock!(Player(A));
            life!(A, 42);
        }
        "Cankerous Thirst" => {
            hit!(fly, bear);
            grave!(fly);
            stats!(bear, 5, 5);
        }
        "Capital Punishment" => {
            cast0!();
            foes!(1);
        }
        "Casualties of War" => {
            mode!(0, 1, 3);
            hit!(rock, foe, island);
            grave!(rock, foe, island);
        }
        "Cease-Fire" => {
            let u = give!("Memnite");
            target_a!();
            draw!(2);
            stop!(u);
        }
        "Chain Lightning" => {
            target_b!();
            health!(37);
        }
        "Chain Stasis" => {
            hit!(foe);
            tapped!(foe);
        }
        "Chain of Plasma" => {
            target_b!();
            health!(37);
        }
        "Chain of Silence" => {
            atk!(bear);
            hit!(bear);
            ready!();
            health!(40);
        }
        "Chain of Vapor" => {
            hit!(foe);
            returned!(foe);
        }
        "Change of Plans" => {
            x!(1);
            hit!(bear);
            deck!(24);
            draw!(0);
            zone_n!(A, graveyard, 4);
        }
        "Chemister's Trick" => {
            hit!(foe);
            stats!(foe, 2, 4);
        }
        "Choice of Fortunes" => {
            cast0!();
            draw!(2);
            deck!(23);
        }
        "Choking Vines" => {
            blockers!();
            x!(1);
            hit!(foe);
            damage!(foe, 1);
            ready!();
            life!(A, 40);
        }
        "Chronomantic Escape" => {
            cast0!();
            amount!(exiled!(), 3);
        }
        "Clan Defiance" => {
            x!(2);
            mode!(0, 1, 2);
            resolve!(Object(fly), Object(foe), Player(B));
            grave!(fly);
            damage!(foe, 2);
            health!(38);
        }
        "Clash of Elements" => {
            hit!(foe);
            moved(&g, foe, Library);
            health!(38);
        }
        "Cleansing" => {
            cast0!();
            grave!(land, island);
        }
        "Collected Conjuring" => {
            head!(A, "Divination");
            submit!();
            take_n!(1);
            any!();
            draw!(2);
        }
        "Collective Effort" => {
            mode!(2);
            target_a!();
            plus_n!(bear, 1);
            plus_n!(bot, 1);
        }
        "Collective Override" => {
            twin!();
            let mut alt = g.clone();
            mode!(0);
            cast0!();
            token!(2, 1, 1);
            g = alt;
            mode!(1);
            cast0!();
            draw!(2);
        }
        "Conductive Current" => {
            extra!();
            let z = give!("Shock");
            cast0!();
            grave!(bear, fly);
            damage!(foe, 3);
            cast(&mut g, z, vec![Player(B)]);
            health!(36);
        }
        "Confront the Past" => {
            x!(4);
            let t = put_card!(A, "Jace Beleren", Graveyard);
            mode!(0);
            hit!(t);
            raise!(t, A);
        }
        "Consumed by History" => {
            cast0!();
            grave!(bear, fly, bot, rock);
            damage!(foe, 3);
        }
        "Cosmic Intervention" => {
            extra!();
            cast0!();
            shock_it!(bear);
            let t = moved(&g, bear, Exile);
            end!();
            raise!(t, A);
        }
        "Council's Deliberation" => {
            cast0!();
            draw!(1);
            let u = give!("Opt");
            play_a!(u);
            draw!(3);
            exile!(done!());
        }
        "Covenant of Minds" => {
            target_b!();
            draw!(5);
            deck!(17);
            zone_n!(A, graveyard, 6);
        }
        "Cracked Earth Technique" => {
            hit!(land, land);
            life!(A, 43);
            plus_n!(land, 6);
        }
        "Crush of Tentacles" => {
            extra!();
            let t = give!("Memnite");
            play_a!(t);
            c.alt = Some(mtg_engine::decision::AltCast::Surge);
            cast0!();
            returned!(bear, bot, foe, fly, rock);
            token!(1, 8, 8);
        }
        "Curse of the Cabal" => {
            target_b!();
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).controller == B)
                    .count(),
                2
            );
        }
        "Cyber Conversion" => {
            hit!(foe);
            stats!(foe, 2, 2);
            assert!(subtype(&g, foe, "Cyberman"));
        }
        "Daring Discovery" => {
            hit!(foe);
            draw!(1);
            deck!(24);
        }
        "Day's Undoing" => {
            cast0!();
            draw!(7);
            loot!(7);
            exile_spell!();
        }
        "Deadly Complication" => {
            mode!(0);
            hit!(foe);
            grave!(foe);
        }
        "Death Cloud" => {
            x!(1);
            let u = give!("Shock");
            cast0!();
            life!(A, 39);
            health!(39);
            totals!(1, 2);
            grave!(u, island);
        }
        "Death or Glory" => {
            copy_to!(A, bot, Graveyard);
            submit!();
            take_n!(1);
            any!();
            unit!(3);
            zone_n!(A, exile, 1);
        }
        "Decoy Gambit" => {
            hit!(foe);
            returned!(foe);
        }
        "Decoy Ploy" => {
            let u = put_card!(A, "Spider-Man, Web-Slinger", Graveyard);
            mode!(1);
            hit!(u);
            returned!(u);
        }
        "Decree of Justice" => {
            let alt = g.clone();
            active!(src);
            grave!(src);
            draw!(1);
            g = alt;
            x!(2);
            cast0!();
            token!(2, 4, 4, Flying);
        }
        "Deicide" => {
            let z = enchanted!();
            hit!(z);
            exile!(z);
        }
        "Delay" => {
            let t = stack_b!();
            hit!(t);
            amount!(moved(&g, t, Exile), 3);
        }
        "Delirium" => {
            end!();
            act(&mut g, Action::Pass);
            hit!(foe);
            tapped!(foe);
            health!(36);
        }
        "Demonic Counsel" => {
            let t = head!(A, "Demon of Death's Gate");
            submit!();
            select!(t);
            returned!(t);
        }
        "Desecrate Reality" => {
            hit!(foe);
            exile!(foe);
        }
        "Dewdrop Cure" => {
            let t = copy_to!(A, bot, Graveyard);
            targeted!(corpse, t);
            raise!(t, A);
            raise!(corpse, A);
        }
        "Discover the Formula" => {
            cast0!();
            draw!(3);
            deck!(22);
        }
        "Dispersal Shield" => {
            counter!();
        }
        "Disrupting Shoal" => {
            x!(2);
            counter!();
        }
        "Divergent Transformations" => {
            targeted!(bear, foe);
            exile!(bear, foe);
            totals!(2, 3);
        }
        "Divine Deflection" => {
            x!(3);
            target_b!();
            shock_it!(bear);
            board!(bear);
            damage!(bear, 0);
            health!(38);
        }
        "Do or Die" => {
            submit!(Player(B));
            cardpick!(foe);
            any!();
            foes!(2);
            grave!(foe);
        }
        "Don't Move" => {
            tap_it!(foe);
            cast0!();
            grave!(foe);
            atk!(bear);
            grave!(bear);
        }
        "Draconic Debut" => {
            x!(3);
            target_b!();
            health!(37);
        }
        "Dromoka's Command" => {
            mode!(2, 3);
            hit!(bear, bear, fly);
            grave!(fly);
            plus_n!(bear, 1);
            damage!(bear, 2);
        }
        "Dubious Challenge" => {
            submit!(Player(B));
            cardpick!(second);
            any!();
            unit!(3);
        }
        "Electrostatic Bolt" => {
            mag!(rock, 4);
            hit!(rock);
            damage!(rock, 4);
        }
        "Elemental Teachings" => {
            head!(A, "Island");
            head!(A, "Mountain");
            submit!();
            searched!();
            zone_n!(A, graveyard, 5);
            deck!(23);
        }
        "Emergent Ultimatum" => {
            head!(A, "Divination");
            head!(A, "Opt");
            submit!();
            searched!();
            exile_spell!();
            deck!(25);
        }
        "Energy Arc" => {
            tap_it!(foe);
            tap_it!(bear);
            targeted!(bear, foe);
            untapped!(bear);
            untapped!(foe);
        }
        "Engulfing Flames" => {
            hit!(rock);
            grave!(rock);
        }
        "Entish Restoration" => {
            submit!();
            searched!();
            zone_n!(A, graveyard, 4);
            deck!(23);
        }
        "Epiphany at the Drownyard" => {
            x!(3);
            submit!();
            take_n!(1);
            take_n!(2);
            any!();
            deck!(21);
            draw!(2);
            zone_n!(A, graveyard, 5);
        }
        "Equal Treatment" => {
            cast0!();
            draw!(1);
            let t = give!("Lightning Bolt");
            cast(&mut g, t, vec![Player(B)]);
            health!(38);
        }
        "Essence Filter" => {
            let z = enchanted!();
            mode!(0);
            cast0!();
            grave!(z);
        }
        "Eventide's Shadow" => {
            buff!(bear);
            submit!();
            cardpick!(bear);
            choose_n!(1);
            any!();
            plus_n!(bear, 0);
            draw!(1);
            life!(A, 39);
        }
        "Expansive Reapplication" => {
            let script = db.script_text("Runeclaw Bear").unwrap();
            let pool = mtg_engine::CardDb::from_texts([script.as_str()]);
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(pool)));
            let t = from_b!("Runeclaw Bear");
            x!(2);
            hit!(t);
            grave!(t);
            count_n!(A, "Runeclaw Bear", 2);
        }
        "Expressive Iteration" => {
            cast0!();
            draw!(1);
            deck!(23);
            zone_n!(A, exile, 1);
        }
        "Expropriate" => {
            cast0!();
            exile_spell!();
            end!();
            assert_eq!(g.pending().player(), Some(A));
        }
        "False Cure" => {
            extra!();
            cast0!();
            let t = give!("Revitalize");
            play_a!(t);
            life!(A, 37);
        }
        "False Orders" => {
            test_block!();
            hit!(foe);
            ready!();
            board!(bear);
            health!(38);
        }
        "Farewell" => {
            mode!(0, 1, 3);
            cast0!();
            totals!(0, 0);
            exile!(dead, corpse, bolt, foe);
        }
        "Fatal Fissure" => {
            hit!(bear);
            let t = give!("Shock");
            act(&mut g, Action::cast(t, vec![Object(bear)]));
            select!(land);
            grave!(bear);
            plus_n!(land, 4);
        }
        "Fated Clash" => {
            hit!(bear, foe);
            stats!(bear, 2, 2, Indestructible);
            stats!(foe, 4, 4, Indestructible);
            grave!(bot, fly, rock);
        }
        "Fear, Fire, Foes!" => {
            x!(2);
            hit!(foe);
            damage!(foe, 2);
            damage!(fly, 1);
            grave!(rock);
        }
        "Feint" => {
            enemy!(foe);
            block!(bear, foe);
            hit!(foe);
            tapped!(bear);
            ready!();
            board!(bear);
            damage!(foe, 0);
        }
        "Feudkiller's Verdict" => {
            cast0!();
            life!(A, 50);
            token!(1, 5, 5);
        }
        "Fiery Confluence" => {
            mode!(1, 1, 2);
            hit!(rock);
            health!(36);
            grave!(rock);
        }
        "Finale of Glory" => {
            x!(10);
            cast0!();
            tkn!(A, 20);
            assert_eq!(
                tokens(&g, A)
                    .iter()
                    .filter(|&&i| kw(&g, i, Keyword::Flying))
                    .count(),
                10
            );
        }
        "Finale of Revelation" => {
            x!(3);
            cast0!();
            draw!(3);
            exile_spell!();
        }
        "Fireball" => {
            x!(4);
            targeted!(foe, fly);
            damage!(foe, 2);
            grave!(fly);
        }
        "Flames of Moradin" => {
            hit!(rock);
            grave!(rock);
            draw!(1);
            foretold!("Memnite");
        }
        "Flare of Faith" => {
            let t = add_a!("Elite Vanguard");
            hit!(t);
            stats!(t, 5, 4, Indestructible);
        }
        "Flaring Pain" => {
            let t = give!("Fog");
            play_a!(t);
            cast0!();
            atk!(bear);
            ready!();
            health!(38);
        }
        "Flock of Rabid Sheep" => {
            x!(10);
            cast0!();
            let t = tokens(&g, A);
            assert!(!t.is_empty() && t.len() <= 10);
            for i in t {
                stats!(i, 2, 2)
            }
        }
        "Flourishing Grapple" => {
            let t = add_b!("Serra Angel");
            hit!(t, bear);
            assert!(!kw(&g, t, Keyword::Flying));
            damage!(t, 2);
        }
        "From Under the Floorboards" => {
            cast0!();
            token!(3, 2, 2);
            all_tapped!(tokens(&g, A));
            life!(A, 43);
        }
        "Fumble" => {
            hit!(foe);
            returned!(foe);
        }
        "Gale's Redirection" => {
            let t = from_b!("Runeclaw Bear");
            hit!(t);
            exile!(t);
        }
        "Gather Specimens" => {
            let t = from_b!("Runeclaw Bear");
            cast0!();
            count_n!(A, "Runeclaw Bear", 2);
            count_n!(B, "Runeclaw Bear", 0);
        }
        "Genesis Storm" => {
            cast0!();
            unit!(3);
            deck!(24);
        }
        "Getaway Glamer" => {
            both!();
            hit!(bear, foe);
            grave!(foe);
            let u = moved(&g, bear, Exile);
            end!();
            raise!(u, A);
        }
        "Ghastly Conscription" => {
            target_b!();
            let z = move_id!(dead);
            let u = raise!(z, A);
            stats!(u, 2, 2);
        }
        "Gift of the Viper" => {
            tap_it!(bear);
            hit!(bear);
            stats!(bear, 3, 3, Reach, Deathtouch);
            untapped!(bear);
            amount!(bear, 3);
        }
        "Gifts Ungiven" => {
            submit!(Player(B));
            cardpick!(
                top,
                second,
                g.player(A).library[22],
                g.player(A).library[21]
            );
            any!();
            draw!(2);
            zone_n!(A, graveyard, 5);
        }
        "Glen Elendra's Answer" => {
            let t = from_b!("Runeclaw Bear");
            cast0!();
            grave!(t);
            token!(1, 1, 1, Flying);
        }
        "Glimpse of Tomorrow" => {
            extra!();
            active!(src);
            let z = moved(&g, src, Exile);
            amount!(z, 3);
            next_a!();
            next_a!();
            end!();
            advance(&mut g, None, |s| {
                s.cast_window().is_some() || s.turn > 10 && s.step == Step::Main1
            });
            accept_cast(&mut g);
            any!();
            assert!(g.obj(z).moved_to.is_some());
            assert!(g.obj(bear).moved_to.is_some());
        }
        "Goldwardens' Gambit" => {
            let t = add_a!("Bonesplitter");
            let before = g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count();
            submit!();
            assert_eq!(
                g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count(),
                before + 7
            );
            any!();
            tkn!(A, 5);
            for u in tokens(&g, A) {
                assert!(kw(&g, u, Keyword::Haste))
            }
        }
        "Gollum's Bite" => {
            extra!();
            hit!(foe);
            stats!(foe, 2, 2);
            let z = done!();
            active!(z);
            exile!(z);
        }
        "Grave Choice" => {
            submit!(Player(B));
            select!(rock);
            grave!(rock);
            foretold!("Memnite");
        }
        "Grave Expectations" => {
            mode!(1);
            hit!(dead);
            exile!(dead);
            life!(A, 43);
        }
        "Grim Reminder" => {
            extra!();
            let t = from_b!("Wind Drake");
            any!();
            act(&mut g, Action::Pass);
            submit!();
            select!(second);
            health!(34);
            let z = done!();
            advance(&mut g, None, |s| {
                s.turn == 7 && s.step == Step::Upkeep && quiet(s)
            });
            active!(z);
            returned!(z);
        }
        "Gruesome Menagerie" => {
            let t = put_card!(A, "Elite Vanguard", Graveyard);
            let z = copy_to!(A, fly, Graveyard);
            cast0!();
            raise!(t, A);
            raise!(corpse, A);
            raise!(z, A);
        }
        "Guardian Angel" => {
            x!(1);
            target_a!();
            check_shock!(Player(A));
            life!(A, 39);
        }
        "Guided Passage" => {
            cast0!();
            draw!(3);
            deck!(22);
        }
        "HONK!" => {
            mode!(1);
            hit!(bear);
            plus_n!(bear, 1);
            tkn!(A, 1);
        }
        "Harness Infinity" => {
            let t = give!("Forest");
            cast0!();
            returned!(corpse, bolt);
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == "Forest"));
            exile_spell!();
        }
        "Haunting Echoes" => {
            let t = head!(B, "Runeclaw Bear");
            target_b!();
            exile!(dead, t);
        }
        "Hellish Rebuke" => {
            attack_b!();
            cast0!();
            ready!();
            grave!(foe);
            health!(38);
            life!(A, 36);
        }
        "Herald's Reveille" => {
            cast0!();
            draw!(1);
        }
        "Heroes' Hangout" => {
            mode!(1);
            targeted!(bear, bot);
            stats!(bear, 3, 2, FirstStrike);
            stats!(bot, 2, 1, FirstStrike);
        }
        "Hexhaven Battalion" => {
            let alt = g.clone();
            let a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            act(&mut g, a);
            select!(top);
            grave!(src);
            draw!(1);
            g = alt;
            cast0!();
            count_n!(A, "Cadet", 3);
            empower!(2);
        }
        "Hidden Strings" => {
            hit!(foe, fly);
            tapped!(foe);
            tapped!(fly);
        }
        "High Tide" => {
            cast0!();
            let z = add_a!("Island");
            act(
                &mut g,
                Action::ActivateMana {
                    source: z,
                    index: 0,
                    color: None,
                },
            );
            assert_eq!(g.player(A).pool.total(), 2);
        }
        "Highly Illogical" => {
            let t = stack_b!();
            hit!(t, t);
            grave!(t);
        }
        "Hit the Mother Lode" => {
            cast0!();
            draw!(1);
            tkn!(A, 7);
            all_tapped!(tokens(&g, A));
        }
        "Honorable Passage" => {
            test_block!();
            submit!(Object(bear));
            select!(foe);
            ready!();
            board!(bear);
            damage!(bear, 0);
        }
        "Hour of Eternity" => {
            x!(1);
            hit!(corpse);
            exile!(corpse);
            token!(1, 4, 4);
        }
        "Housemeld" => {
            hit!(foe);
            let t = moved(&g, foe, Exile);
            end!();
            let z = raise!(t, A);
            assert!(!g.is_creature(z));
        }
        "Howl of the Horde" => {
            extra!();
            cast0!();
            let t = give!("Divination");
            play_a!(t);
            draw!(4);
        }
        "Hull Breach" => {
            let z = enchanted!();
            mode!(2);
            hit!(rock, z);
            grave!(rock, z);
        }
        "Hurkyl's Final Meditation" => {
            cast0!();
            returned!(bear, bot, foe, fly, rock);
            exile_spell!();
        }
        "Hurl into History" => {
            let t = from_b!("Runeclaw Bear");
            hit!(t);
            grave!(t);
            draw!(1);
        }
        "Hydroblast" => {
            let z = add_b!("Goblin Piker");
            let t = stack_b!();
            mode!(1);
            hit!(z);
            grave!(z);
            raise!(t, B);
        }
        "Illicit Auction" => {
            hit!(foe);
            own!(foe, A);
        }
        "Illuminate" => {
            x!(3);
            hit!(foe);
            damage!(foe, 3);
        }
        "Imposing Grandeur" => {
            commander!();
            let z = give!("Shock");
            submit!();
            options!(0);
            any!();
            grave!(z);
            draw!(1);
        }
        "Incite" => {
            hit!(bear);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            any!();
        }
        "Indomitable Creativity" => {
            x!(1);
            hit!(foe);
            grave!(foe);
            foes!(3);
            library!(B, 24);
        }
        "Infectious Bite" => {
            hit!(bear, fly);
            grave!(fly);
            poison!();
        }
        "Infectious Inquiry" => {
            cast0!();
            life!(A, 38);
            draw!(2);
            poison!();
        }
        "Inferno Trap" => {
            hit!(foe);
            grave!(foe);
        }
        "Inscription of Abundance" => {
            mode!(1);
            target_a!();
            life!(A, 42);
        }
        "Intimidation Bolt" => {
            hit!(foe);
            damage!(foe, 3);
        }
        "Intruder's Inquisition" => {
            let t = put_card!(B, "Rumbling Baloth", Hand);
            hit!(bear, rock);
            grave!(rock, t);
            board!(bear);
            loot!(2);
        }
        "Invert the Skies" => {
            cast0!();
            stats!(bear, 2, 2, Flying);
            assert!(!kw(&g, fly, Keyword::Flying));
        }
        "Invoke the Ancients" => {
            cast0!();
            token!(2, 4, 5, Vigilance);
        }
        "Jailbreak Scheme" => {
            both!();
            hit!(bear, foe);
            plus_n!(bear, 1);
            moved(&g, foe, Library);
        }
        "Jeska's Will" => {
            mode!(1);
            cast0!();
            deck!(22);
            zone_n!(A, exile, 3);
        }
        "Kamahl's Summons" => {
            let t = give!("Runeclaw Bear");
            submit!();
            select!(t);
            token!(1, 2, 2);
        }
        "Lash Out" => {
            head!(A, "Wind Drake");
            hit!(foe);
            damage!(foe, 3);
            health!(37);
        }
        "Lava Storm" => {
            twin!();
            mode!(0);
            cast0!();
            grave!(bear, bot);
        }
        "Lavaball Trap" => {
            targeted!(land, island);
            grave!(land, island);
            totals!(0, 0);
        }
        "Legerdemain" => {
            hit!(bear, foe);
            own!(bear, B);
            own!(foe, A);
        }
        "Legolas's Quick Reflexes" => {
            tap_it!(bear);
            hit!(bear);
            untapped!(bear);
            stats!(bear, 2, 2, Reach, Hexproof);
        }
        "Lifecraft Awakening" => {
            x!(3);
            let z = add_a!("Sol Ring");
            hit!(z);
            stats!(z, 3, 3);
            plus_n!(z, 3);
        }
        "Lifestream's Blessing" => {
            cast0!();
            draw!(2);
        }
        "Lightning Storm" => {
            let t = give!("Forest");
            submit!(Player(B));
            let z = spent!();
            active!(z);
            grave!(t);
            life!(A, 35);
        }
        "Liquid Fire" => {
            c.announced = vec![2];
            hit!(foe);
            damage!(foe, 2);
            health!(37);
        }
        "Lively Dirge" => {
            mode!(1);
            submit!();
            select!(corpse);
            raise!(corpse, A);
        }
        "Localized Destruction" => {
            submit!();
            choose_n!(1);
            any!();
            foes!(0);
            grave!(bear);
            board!(bot);
            stats!(bot, 1, 1, Indestructible);
        }
        "Lonely End" => {
            mode!(0);
            hit!(foe);
            stats!(foe, 1, 1);
        }
        "Long Rest" => {
            x!(2);
            targeted!(corpse, bolt);
            returned!(corpse, bolt);
            exile_spell!();
        }
        "Lorehold Charm" => {
            mode!(2);
            cast0!();
            stats!(bear, 3, 3, Trample);
            stats!(bot, 2, 2, Trample);
        }
        "Mage Hunters' Onslaught" => {
            hit!(fly);
            grave!(fly);
            test_block!();
            health!(39);
        }
        "Make Your Own Luck" => {
            submit!();
            select!(second);
            exile!(second);
            draw!(2);
        }
        "Makeshift Mannequin" => {
            hit!(corpse);
            let t = raise!(corpse, A);
            amount!(t, 1);
            shock_it!(t);
            grave!(t);
        }
        "Mana Drain" => {
            counter!();
            end!();
            assert_eq!(g.player(A).pool.total(), 2);
        }
        "Mana Sculpt" => {
            add_a!("Prodigal Sorcerer");
            counter!();
            end!();
            assert_eq!(g.player(A).pool.total(), 2);
        }
        "Manifold Insights" => {
            cast0!();
            draw!(1);
            deck!(24);
        }
        "Mascot Exhibition" => {
            cast0!();
            token_sizes!((2, 1), (3, 2), (4, 4));
        }
        "Master Warcraft" => {
            cast0!();
            atk!(bear);
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert_eq!(g.pending().player(), Some(A));
            any!();
        }
        "Megaton's Fate" => {
            mode!(0);
            hit!(rock);
            grave!(rock);
            tkn!(A, 4);
        }
        "Melt Through" => {
            hit!(foe);
            end!();
            damage!(foe, 2);
        }
        "Merciless Repurposing" => {
            hit!(foe);
            exile!(foe);
            tkn!(A, 1);
            plus_n!(tokens(&g, A)[0], 3);
        }
        "Mindbreak Trap" => {
            let t = from_b!("Runeclaw Bear");
            hit!(t);
            exile!(t);
        }
        "Mirrorform" => {
            hit!(foe);
            stats!(bear, 4, 4);
            stats!(bot, 4, 4);
        }
        "Misthios's Fury" => {
            add_a!("Bonesplitter");
            hit!(foe);
            damage!(foe, 3);
            health!(38);
        }
        "Modify Memory" => {
            exchange!(bear, foe);
        }
        "Mogg Salvage" => {
            hit!(rock);
            grave!(rock);
        }
        "Molten Collapse" => {
            mode!(0);
            hit!(foe);
            grave!(foe);
        }
        "Moonlight Bargain" => {
            cast0!();
            deck!(20);
            draw!(0);
            zone_n!(A, graveyard, 8);
        }
        "Moonlight Hunt" => {
            add_a!("Watchwolf");
            hit!(foe);
            damage!(foe, 3);
        }
        "Moonmist" => {
            atk!(bear);
            cast0!();
            ready!();
            health!(40);
        }
        "Muse Vortex" => {
            x!(5);
            cast0!();
            foretold!("Shock");
            deck!(24);
        }
        "Mystic Confluence" => {
            let t = stack_b!();
            mode!(0, 1, 2);
            hit!(t, foe);
            grave!(t);
            returned!(foe);
            draw!(1);
        }
        "Mythos of Vadrok" => {
            hit!(foe);
            grave!(foe);
        }
        "Necromantic Selection" => {
            cast0!();
            totals!(1, 0);
            exile_spell!();
            assert!(g.battlefield.iter().any(|&i| subtype(&g, i, "Zombie")));
        }
        "Needlebite Trap" => {
            target_b!();
            health!(35);
            life!(A, 45);
        }
        "Nemesis Trap" => {
            enemy!(foe);
            hit!(foe);
            exile!(foe);
            token!(1, 4, 4);
            end!();
            tkn!(A, 0);
        }
        "New Way Forward" => {
            attack_b!();
            submit!();
            select!(foe);
            ready!();
            life!(A, 40);
            health!(36);
            draw!(4);
        }
        "No Admittance" => {
            target_b!();
            health!(37);
            empower!(1);
        }
        "Once and Future" => {
            hit!(corpse, bolt);
            returned!(corpse);
            exile_spell!();
        }
        "One Last Job" => {
            mode!(0);
            hit!(corpse);
            raise!(corpse, A);
        }
        "Overmaster" => {
            cast0!();
            draw!(1);
        }
        "Overwrite the Multiverse" => {
            cast0!();
            exile!(foe, bot, bear, fly, rock);
            empower!(5);
        }
        "Pact of the Titan" => {
            cast0!();
            token!(1, 4, 4);
        }
        "Pain's Reward" => {
            cast0!();
            draw!(4);
        }
        "Paths of Tuinvale" => {
            both!();
            hit!(bear, foe);
            returned!(bear, foe);
        }
        "Perilous Iteration" => {
            cast0!();
            draw!(2);
            next_a!();
            end!();
            draw!(1);
        }
        "Permafrost Trap" => {
            targeted!(foe, fly);
            end!();
            all_tapped!([foe, fly]);
        }
        "Permission Denied" => {
            respond!();
        }
        "Perplexing Test" => {
            mode!(1);
            cast0!();
            returned!(bear, bot, foe, fly, rock);
        }
        "Phantom Interference" => {
            let t = from_b!("Runeclaw Bear");
            both!();
            hit!(t);
            grave!(t);
            token!(1, 2, 2, Flying);
        }
        "Phyresis Outbreak" => {
            cast0!();
            poison!();
            stats!(foe, 3, 3);
            grave!(rock);
        }
        "Pirate's Landing" => {
            cast0!();
            draw!(1);
        }
        "Pistus Strike" => {
            hit!(fly);
            grave!(fly);
            poison!();
        }
        "Plea for Power" => {
            cast0!();
            more!();
        }
        "Pollen Lullaby" => {
            test_block!();
            cast0!();
            ready!();
            board!(bear);
            damage!(foe, 0);
        }
        "Pollen Remedy" => {
            hit!(bear);
            shock_it!(bear);
            board!(bear);
            damage!(bear, 0);
        }
        "Power of Persuasion" => {
            hit!(foe);
            assert!(g.obj(foe).moved_to.is_some() || g.obj(foe).controller == A);
        }
        "Predatory Focus" => {
            cast0!();
            test_block!();
            ready!();
            health!(38);
        }
        "Predict" => {
            submit!(Player(B));
            named!("Forest");
            any!();
            draw!(2);
            library!(B, 24);
        }
        "Probe" => {
            extra!();
            c.kicked = true;
            target_b!();
            draw!(1);
            deck!(22);
            loot!(0);
        }
        "Psychic Rebuttal" => {
            let t = reply_shock!();
            hit!(t);
            grave!(t);
            life!(A, 40);
        }
        "Psychic Trance" => {
            let z = add_a!("Prodigal Sorcerer");
            next_a!();
            cast0!();
            let t = reply_shock!();
            activate(&mut g, z, &[Object(t)]);
            grave!(t);
            life!(A, 40);
        }
        "Puppet's Verdict" => {
            cast0!();
            assert!(units!(B) == 1 && units!(A) == 0 || units!(B) == 2 && units!(A) == 2);
        }
        "Pyroblast" => {
            let t = stack_b!();
            mode!(1);
            hit!(fly);
            grave!(fly);
            raise!(t, B);
        }
        "Pyrrhic Strike" => {
            mode!(1);
            hit!(foe);
            grave!(foe);
        }
        "Quick Draw" => {
            resolve!(Object(bear), Player(B));
            stats!(bear, 3, 3, FirstStrike);
        }
        "Radiate" => {
            let t = reply_shock!();
            hit!(t);
            life!(A, 38);
            health!(38);
            grave!(bear, bot, fly, rock);
        }
        "Rage of Purphoros" => {
            hit!(foe);
            grave!(foe);
        }
        "Rakdos Charm" => {
            mode!(2);
            cast0!();
            health!(37);
            life!(A, 38);
        }
        "Random Encounter" => {
            for _ in 0..20 {
                head!(A, "Memnite");
            }
            cast0!();
            deck!(41);
            assert!(units!(A) > 2);
        }
        "Ravaging Blaze" => {
            copy_to!(A, bolt, Graveyard);
            x!(3);
            hit!(foe);
            damage!(foe, 3);
            health!(37);
        }
        "Ray of Enfeeblement" => {
            let z = add_b!("Serra Angel");
            hit!(z);
            grave!(z);
        }
        "Razia's Purification" => {
            cast0!();
            assert_eq!(g.battlefield.len(), 6);
        }
        "Reasonable Doubt" => {
            let t = stack_b!();
            hit!(t, foe);
            grave!(t);
            stats!(foe, 4, 4, Menace);
        }
        "Rebuild the City" => {
            hit!(land);
            token!(3, 3, 3, Vigilance, Menace);
        }
        "Reckless Crew" => {
            add_a!("Bonesplitter");
            cast0!();
            token!(1, 4, 1);
        }
        "Reconstruct History" => {
            let z = put_card!(A, "Sol Ring", Graveyard);
            let u = put_card!(A, "Glorious Anthem", Graveyard);
            let t = put_card!(A, "Divination", Graveyard);
            let v = put_card!(A, "Jace Beleren", Graveyard);
            hit!(z, u, bolt, t, v);
            returned!(z, u, bolt, t, v);
            exile_spell!();
        }
        "Regent's Authority" => {
            let z = legend!();
            hit!(z);
            plus_n!(z, 1);
            stats!(z, 4, 4);
        }
        "Repel Intruders" => {
            let t = from_b!("Runeclaw Bear");
            hit!(t);
            grave!(t);
            token!(2, 1, 1);
        }
        "Requisition Raid" => {
            let t = enchanted!();
            mode!(0, 1, 2);
            resolve!(Object(rock), Object(t), Player(A));
            grave!(rock, t);
            plus_n!(bear, 1);
        }
        "Rescue from the Underworld" => {
            c.sacrifice = vec![bear];
            hit!(corpse);
            let t = moved(&g, bear, Graveyard);
            exile_spell!();
            next_a!();
            raise!(t, A);
            raise!(corpse, A);
        }
        "Resolute Strike" => {
            hit!(bear);
            stats!(bear, 4, 4);
        }
        "Revealing Wind" => {
            test_block!();
            cast0!();
            ready!();
            board!(bear);
            damage!(foe, 0);
        }
        "Revivify" => {
            dies!(bear);
            let t = move_id!(bear);
            cast0!();
            assert!(matches!(g.obj(move_id!(t)).zone, Battlefield | Hand));
        }
        "Rhino's Rampage" => {
            hit!(bear, fly);
            grave!(fly, bear);
        }
        "Rhystic Lightning" => {
            target_b!();
            health!(36);
        }
        "Ricochet Trap" => {
            act(&mut g, Action::cast(peer, vec![Player(A)]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            let t = move_id!(peer);
            cast_target!(t);
            selected!(Player(B));
            health!(38);
            life!(A, 40);
        }
        "Ripples of Potential" => {
            buff!(bear);
            submit!();
            select!(bear);
            plus_n!(bear, 2);
        }
        "Rootcast Apprenticeship" => {
            mode!(0, 2, 3);
            resolve!(Object(bear), Player(A), Player(B));
            plus_n!(bear, 2);
            token!(1, 1, 1);
            grave!(rock);
        }
        "Rouse" => {
            hit!(bear);
            stats!(bear, 4, 2);
        }
        "Rustler Rampage" => {
            tap_it!(bear);
            both!();
            resolve!(Player(A), Object(bear));
            untapped!(bear);
            stats!(bear, 2, 2, DoubleStrike);
        }
        "Sacred Boon" => {
            hit!(bear);
            shock_it!(bear);
            damage!(bear, 0);
            end!();
            stats!(bear, 2, 4);
        }
        "Sail into the West" => {
            submit!();
            select!(corpse);
            returned!(corpse);
            exile_spell!();
        }
        "Sandbenders' Storm" => {
            mode!(1);
            hit!(land);
            plus_n!(land, 3);
        }
        "Sapphire Charm" => {
            mode!(1);
            hit!(bear);
            stats!(bear, 2, 2, Flying);
        }
        "Sauron's Ransom" => {
            submit!();
            pile!(2);
            deck!(21);
            draw!(2);
            zone_n!(A, graveyard, 5);
        }
        "Savage Summoning" => {
            cast0!();
            let z = give!("Runeclaw Bear");
            play_a!(z);
            let t = move_id!(move_id!(z));
            plus_n!(t, 1);
        }
        "Scattering Stroke" => {
            head!(A, "Wind Drake");
            counter!();
        }
        "Search for Survivors" => {
            cast0!();
            assert!(units!(A) == 3 || g.player(A).exile.len() == 1);
        }
        "Searing Barb" => {
            target_b!();
            health!(38);
            tkn!(A, 1);
            plus_n!(tokens(&g, A)[0], 1);
        }
        "Season of Loss" => {
            mode!(0, 0, 1);
            cast0!();
            totals!(0, 1);
            draw!(2);
        }
        "Season of the Bold" => {
            mode!(0, 1, 1);
            cast0!();
            tkn!(A, 1);
            zone_n!(A, exile, 4);
        }
        "Secret Identity" => {
            mode!(1);
            hit!(bear);
            stats!(bear, 3, 4, Flying, Vigilance);
            assert!(subtype(&g, bear, "Hero"));
        }
        "Seeds of Innocence" => {
            add_b!("Sol Ring");
            cast0!();
            grave!(bot, rock);
            health!(41);
        }
        "Seedtime" => {
            extra!();
            let z = put_card!(B, "Opt", Hand);
            act(&mut g, Action::Pass);
            act(&mut g, Action::cast(z, vec![]));
            any!();
            cast0!();
            more!();
        }
        "Seize the Soul" => {
            hit!(foe);
            grave!(foe);
            token!(1, 1, 1, Flying);
        }
        "Seize the Spotlight" => {
            submit!();
            options!(1);
            any!();
            draw!(1);
            tkn!(A, 1);
        }
        "Selective Obliteration" => {
            cast0!();
            board!(bot);
            board!(rock);
            assert!(g.obj(fly).moved_to.is_some() || g.obj(foe).moved_to.is_some());
        }
        "Selvala's Stampede" => {
            cast0!();
            unit!(4);
            deck!(23);
        }
        "Sevinne's Reclamation" => {
            hit!(corpse);
            raise!(corpse, A);
        }
        "Shellshock" => {
            x!(3);
            hit!(foe);
            damage!(foe, 3);
            tkn!(A, 1);
        }
        "Shifting Borders" => {
            exchange!(land, island);
        }
        "Shifting Loyalties" => {
            exchange!(bear, foe);
        }
        "Shriveling Rot" => {
            mode!(1);
            cast0!();
            shock_it!(fly);
            grave!(fly);
            health!(38);
        }
        "Silent Extraction" => {
            counter!();
        }
        "Single Combat" => {
            cast0!();
            totals!(1, 1);
            let t = give!("Memnite");
            stop!(t);
        }
        "Siren's Call" => {
            end!();
            act(&mut g, Action::Pass);
            tap_it!(fly);
            cast0!();
            ready!();
            end!();
            grave!(fly);
        }
        "Sirocco" => {
            let z = put_card!(B, "Opt", Hand);
            target_b!();
            grave!(z);
        }
        "Skeletonize" => {
            hit!(fly);
            grave!(fly);
            token!(1, 1, 1);
        }
        "Smuggler's Surprise" => {
            mode!(1);
            let t = give!("Wind Drake");
            submit!();
            select!(t);
            raise!(t, A);
        }
        "Solar Blaze" => {
            cast0!();
            totals!(0, 0);
        }
        "Solar Tide" => {
            mode!(1);
            cast0!();
            grave!(foe);
            board!(fly);
        }
        "Solfatara" => {
            let t = give!("Forest");
            target_a!();
            stop!(t);
            end!();
            draw!(2);
        }
        "Solve for Disappointment" => {
            let t = put_card!(B, "Memnite", Hand);
            target_b!();
            grave!(t);
            empower!(1);
        }
        "Soul Transfer" => {
            mode!(1);
            hit!(corpse);
            returned!(corpse);
        }
        "Sound the Trumpets" => {
            counter!();
        }
        "Spark of Creativity" => {
            head!(A, "Wind Drake");
            hit!(foe);
            damage!(foe, 3);
        }
        "Spellshift" => {
            respond!();
        }
        "Spiteful Repossession" => {
            let n = g.battlefield.len() - 6;
            setup(&mut g, db, "Island", B, n + 1);
            cast0!();
            health!(38);
            tkn!(A, 2);
        }
        "Split Up" => {
            tap_it!(bear);
            mode!(1);
            cast0!();
            grave!(bot, foe, fly, rock);
            board!(bear);
        }
        "Spring Cleaning" => {
            let t = enchanted!();
            let z = enchanted!();
            head!(A, "Wind Drake");
            hit!(t);
            grave!(t, z);
        }
        "Squee's Revenge" => {
            submit!();
            choose_n!(1);
            options!(1);
            any!();
            draw!(2);
        }
        "Start the TARDIS" => {
            cast0!();
            draw!(1);
        }
        "Stench of Evil" => {
            let z = add_b!("Plains");
            cast0!();
            grave!(z);
            health!(39);
        }
        "Step Between Worlds" => {
            cast0!();
            draw!(7);
            loot!(7);
            exile_spell!();
        }
        "Stir the Pride" => {
            mode!(1);
            cast0!();
            atk!(bear);
            ready!();
            life!(A, 42);
        }
        "Stitch Together" => {
            hit!(corpse);
            returned!(corpse);
        }
        "Stitch in Time" => {
            submit!();
            options!(1);
            any!();
            more!();
        }
        "String of Disappearances" => {
            hit!(foe);
            returned!(foe);
        }
        "Stroke of Luck" => {
            cast0!();
            draw!(1);
            deck!(24);
            life!(A, 39);
        }
        "Stubborn Denial" => {
            respond!();
        }
        "Sultai Charm" => {
            mode!(2);
            cast0!();
            draw!(1);
            deck!(23);
        }
        "Sunfall" => {
            cast0!();
            totals!(0, 0);
            exile!(foe, bear);
            tkn!(A, 1);
            plus_n!(tokens(&g, A)[0], 5);
        }
        "Suspend" => {
            hit!(foe);
            amount!(moved(&g, foe, Exile), 2);
        }
        "Swallowed by Leviathan" => {
            respond!();
        }
        "Swiftspear's Teachings" => {
            cast0!();
            draw!(1);
            let t = give!("Memnite");
            play_a!(t);
            let z = move_id!(move_id!(t));
            assert!(!g.card_view(z).keywords.is_empty());
        }
        "Switcheroo" => {
            exchange!(bear, foe);
        }
        "Szat's Will" => {
            mode!(1);
            cast0!();
            exile!(dead);
            token!(2, 0, 1);
        }
        "Tahngarth's Glare" => {
            let v = g.player(B).library.clone();
            submit!(Player(B));
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::Arrange { .. }) || quiet(s)
            });
            act(
                &mut g,
                Action::Arrange {
                    piles: vec![vec![v[22], v[23], v[24]]],
                },
            );
            any!();
            assert_ne!(g.player(B).library, v);
        }
        "Take the Bait" => {
            enemy!(foe);
            cast0!();
            untapped!(foe);
            ready!();
            life!(A, 40);
        }
        "Tam's Resistance" => {
            hit!(bear);
            stats!(bear, 3, 3, Vigilance);
            plus_n!(bear, 1);
            empower!(4);
        }
        "Tarkir Charm" => {
            mode!(1);
            cast0!();
            token!(3, 1, 1);
        }
        "Tawnos's Tinkering" => {
            hit!(land);
            stats!(land, 2, 2);
            plus_n!(land, 2);
            untapped!(land);
        }
        "Teferi's Time Twist" => {
            hit!(bear);
            let t = moved(&g, bear, Exile);
            end!();
            let z = raise!(t, A);
            plus_n!(z, 1);
        }
        "Temper" => {
            x!(2);
            hit!(bear);
            shock_it!(bear);
            plus_n!(bear, 2);
            damage!(bear, 0);
        }
        "Tempt with Immortality" => {
            cast0!();
            raise!(corpse, A);
        }
        "Temur Charm" => {
            mode!(1);
            counter!();
        }
        "Terrific Team-Up" => {
            hit!(bear, foe);
            stats!(bear, 3, 2);
            damage!(foe, 3);
        }
        "Test of Faith" => {
            hit!(bear);
            shock_it!(bear);
            plus_n!(bear, 2);
            damage!(bear, 0);
        }
        "The Eagles Are Coming!" => {
            hit!(bear);
            returned!(bear);
            end!();
            token!(1, 4, 4, Flying);
        }
        "The Promise of Kahless" => {
            let t = add_a!("Goblin Piker");
            let z = copy_to!(A, t, Graveyard);
            submit!();
            select!(t);
            grave!(t);
            raise!(z, A);
        }
        "Thought Rattle" => {
            let t = put_card!(B, "Shock", Hand);
            target_b!();
            exile!(t);
        }
        "Thranduil's Decree" => {
            let t = from_b!("Runeclaw Bear");
            hit!(t);
            exile!(t);
        }
        "Threats Undetected" => {
            let t = head!(A, "Rumbling Baloth");
            let u = head!(A, "Watchwolf");
            let z = g.player(A).library[21];
            submit!();
            cardpick!(t, u, second, z);
            any!();
            draw!(2);
        }
        "Three Steps Ahead" => {
            mode!(0, 2);
            counter!();
            draw!(1);
        }
        "Thrilling Discovery" => {
            let t = give!("Forest");
            let u = give!("Island");
            submit!();
            cardpick!(t, u);
            any!();
            grave!(t, u);
            draw!(3);
            life!(A, 42);
        }
        "Thunderous Debut" => {
            submit!();
            take_n!(2);
            any!();
            draw!(2);
        }
        "Tibalt's Trickery" => {
            counter!();
            assert!(g.player(B).graveyard.len() >= 3);
        }
        "Timecrafting" => {
            cnt!(bear, CounterKind::Named("TIME".into()), 1);
            x!(2);
            mode!(1);
            hit!(bear);
            amount!(bear, 3);
        }
        "Torrent of Souls" => {
            let z = find(&g, A, "Mountain");
            act(
                &mut g,
                Action::ActivateMana {
                    source: z,
                    index: 0,
                    color: None,
                },
            );
            let y = find(&g, A, "Swamp");
            act(
                &mut g,
                Action::ActivateMana {
                    source: y,
                    index: 0,
                    color: None,
                },
            );
            resolve!(Object(corpse), Player(A));
            raise!(corpse, A);
            stats!(bear, 4, 2, Haste);
        }
        "Tower Above" => {
            hit!(bear);
            stats!(bear, 6, 6, Trample, Wither);
        }
        "Transforming Flourish" => {
            hit!(foe);
            grave!(foe);
            assert!(g.player(B).library.len() < 25);
        }
        "Travel Through Caradhras" => {
            submit!();
            searched!();
            deck!(23);
            exile_spell!();
        }
        "Trickbind" => {
            let z = add_b!("Prodigal Sorcerer");
            end!();
            let a=g.legal_actions_of_card(B,z).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Player(A)]])).unwrap();
            act(&mut g, a);
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            auto!();
            life!(A, 40);
            tapped!(z);
        }
        "Truce" => {
            cast0!();
            life!(A, 44);
            life!(B, 44);
        }
        "Turf Wound" => {
            let z = give!("Forest");
            target_a!();
            stop!(z);
            draw!(2);
        }
        "Turtle Tracks" => {
            submit!(Player(A));
            searched!();
            deck!(24);
        }
        "Turtles Forever" => {
            for n in [
                "Isamaru, Hound of Konda",
                "Thalia, Guardian of Thraben",
                "Krenko, Mob Boss",
                "Questing Beast",
            ] {
                head!(A, n);
            }
            submit!();
            searched!();
            draw!(2);
            deck!(27);
        }
        "Twinned Vision" => {
            cast0!();
            draw!(1);
        }
        "Tyrant's Choice" => {
            cast0!();
            foes!(2);
        }
        "Ultima" => {
            cast0!();
            totals!(0, 0);
            exile_spell!();
        }
        "Undersimplify" => {
            let t = from_b!("Runeclaw Bear");
            hit!(t);
            grave!(t);
        }
        "Unexpected Request" => {
            tap_it!(foe);
            hit!(foe);
            own!(foe, A);
            untapped!(foe);
            stats!(foe, 4, 4, Haste);
            end!();
            own!(foe, B);
        }
        "Unfortunate Accident" => {
            both!();
            hit!(foe);
            grave!(foe);
            token!(1, 1, 1);
        }
        "Unnerving Assault" => {
            cast0!();
            stats!(foe, 3, 4);
            stats!(bear, 3, 2);
        }
        "Victimize" => {
            let t = copy_to!(A, fly, Graveyard);
            targeted!(corpse, t);
            let u = raise!(corpse, A);
            let z = raise!(t, A);
            all_tapped!([u, z]);
        }
        "Visions" => {
            let v = g.player(B).library.clone();
            target_b!();
            assert_ne!(g.player(B).library, v);
        }
        "Visions of Duplicity" => {
            let mut f = r["fixture"].clone();
            let more = f["players"][1].clone();
            f["players"].as_array_mut().unwrap().push(more);
            g = mtg_engine::scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap();
            let z = find(&g, PlayerId(2), "Memnite");
            targeted!(foe, z);
            own!(foe, PlayerId(2));
            own!(z, B);
        }
        "Vow to Erebor" => {
            tap_it!(bear);
            hit!(bear);
            stats!(bear, 4, 4);
            untapped!(bear);
        }
        "Vraska's Fall" => {
            cast0!();
            foes!(2);
            poison!();
        }
        "Wakanda Forever!" => {
            submit!();
            take_n!(1);
            take_n!(1);
            any!();
            deck!(19);
            draw!(1);
            zone_n!(A, graveyard, 7);
        }
        "Walk with the Ancestors" => {
            hit!(corpse);
            returned!(corpse);
            draw!(2);
        }
        "Warrior's Oath" => {
            cast0!();
            more!();
        }
        "Waste Management" => {
            c.targets = vec![vec![Object(corpse), Object(bolt)], vec![]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            any!();
            exile!(corpse, bolt);
            token!(1, 2, 2);
        }
        "Waxing Moon" => {
            auto!();
            stats!(bear, 2, 2, Trample);
            stats!(bot, 1, 1, Trample);
        }
        "Welcome to the Fold" => {
            hit!(fly);
            own!(fly, A);
        }
        "Whiplash Trap" => {
            targeted!(foe, fly);
            returned!(foe, fly);
        }
        "Whirlwind Denial" => {
            let t = from_b!("Runeclaw Bear");
            cast0!();
            grave!(t);
        }
        "Whispering Madness" => {
            cast0!();
            draw!(2);
            loot!(2);
            grave!(peer);
        }
        "Wild Slash" => {
            target_b!();
            health!(38);
        }
        "Wild Swing" => {
            targeted!(foe, fly, rock);
            foes!(2);
        }
        "Will of the Mardu" => {
            let alt = g.clone();
            mode!(0);
            target_b!();
            token!(3, 1, 1);
            g = alt;
            mode!(1);
            hit!(foe);
            damage!(foe, 2);
        }
        "Will of the Sultai" => {
            mode!(1);
            let v = g.battlefield.len() - 6;
            hit!(bear);
            plus_n!(bear, v as i32);
            assert!(kw(&g, bear, Keyword::Trample));
        }
        "Will of the Temur" => {
            mode!(1);
            target_a!();
            draw!(2);
        }
        "Wind Shear" => {
            end!();
            enemy!(fly);
            cast0!();
            grave!(fly);
            board!(foe);
        }
        "Windfall" => {
            cast0!();
            draw!(2);
            loot!(2);
            grave!(peer);
        }
        "Withering Curse" => {
            cast0!();
            grave!(bear, bot, fly, rock);
            stats!(foe, 2, 2);
        }
        "Woodland Guidance" => {
            hit!(corpse);
            returned!(corpse);
            exile_spell!();
        }
        "Worlds Within Worlds" => {
            cast0!();
            draw!(2);
            loot!(5);
            totals!(0, 0);
            exile_spell!();
        }
        "Wrath of Oko" => {
            cast0!();
            stats!(foe, 3, 3);
            stats!(bot, 3, 3);
            assert!(subtype(&g, fly, "Elk"));
            assert!(!kw(&g, fly, Keyword::Flying));
        }
        "Write into Being" => {
            cast0!();
            unit!(3);
            deck!(24);
        }
        "Yamabushi's Flame" => {
            hit!(fly);
            exile!(fly);
        }
        "Yamabushi's Storm" => {
            cast0!();
            exile!(bot, rock);
            damage!(foe, 1);
        }
        "Zoyowa's Justice" => {
            hit!(foe);
            moved(&g, foe, Library);
            loot!(3);
        }
        _ => panic!("missing spell {n}"),
    }
    assert!(quiet(&g));
}
