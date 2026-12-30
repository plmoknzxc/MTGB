//! Batch 217 spell resolution probes. IDs refer to the shared scenario fixture.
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
pub(super) fn check(g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    check_table(g, r, db, false);
    let mut spec = r["fixture"].clone();
    for _ in 0..2 {
        spec["players"]
            .as_array_mut()
            .unwrap()
            .push(json!({"life":40, "library":vec!["Forest";50]}));
    }
    let mut g = mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
    g.set_commander_rules(mtg_engine::seat::CommanderRules::COMMANDER);
    assert_eq!(g.opponents(A).len(), 3);
    check_table(g, r, db, true);
}
fn check_table(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb, four: bool) {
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

    macro_rules! exile_spell {
        () => {
            assert!(g.player(A).exile.iter().any(|&i| g.obj(i).card.name == n))
        };
    }
    macro_rules! raise {
        ($id:expr,$p:expr) => {{
            let u = moved(&g, $id, Battlefield);
            own!(u, $p);
            u
        }};
    }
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
    macro_rules! count_n {
        ($p:expr,$name:expr,$n:expr) => {
            assert_eq!(count(&g, $p, $name), $n)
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
    macro_rules! move_id {
        ($id:expr) => {
            g.obj($id).moved_to.expect("missing move")
        };
    }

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

    macro_rules! split {($($t:expr),*)=>{{c.targets=vec![$($t.into_iter().map(Object).collect()),*];act(&mut g,Action::Cast{card:src,choices:c});any!();}}}
    macro_rules! lost {
        () => {
            totals!(0, 0)
        };
    }
    macro_rules! pull {
        ($id:expr) => {
            moved(&g, $id, Battlefield)
        };
    }
    macro_rules! fog {
        () => {{
            atk!(bear);
            cast0!();
            ready!();
            health!(40);
        }};
    }
    macro_rules! last {
        ($p:expr) => {
            *g.player($p).library.last().unwrap()
        };
    }
    macro_rules! pool {
        ($n:expr) => {
            assert_eq!(g.player(A).pool.total(), $n)
        };
    }
    macro_rules! key {
        ($id:expr,$k:ident) => {
            assert!(kw(&g, $id, Keyword::$k))
        };
    }
    macro_rules! exile_top {
        ($n:expr) => {{
            cast0!();
            mill!(A, $n);
            exile!(top);
        }};
    }
    macro_rules! topup {
        () => {
            head!(A, "Rumbling Baloth")
        };
    }
    macro_rules! ended {()=>{{advance(&mut g,None,|s|matches!(s.pending(),Decision::GameOver{..})||quiet(s));assert!(matches!(g.pending(),Decision::GameOver{winners}if winners==vec![A]));return;}}}
    macro_rules! compare {
        ($p:expr,$n:expr) => {
            assert_eq!(g.obj($p).card.name, $n)
        };
    }
    macro_rules! phase {
        ($i:expr) => {
            assert!(g.is_phased_out($i))
        };
    }
    macro_rules! both_die {
        () => {{
            hit!(bear, fly);
            grave!(bear, fly);
        }};
    }
    macro_rules! pick_ally {
        () => {{
            submit!();
            select!(bear);
        }};
    }
    macro_rules! opponent {
        ($n:expr) => {
            put_card!(B, $n, Hand)
        };
    }
    macro_rules! unhurt {
        () => {
            life!(A, 40)
        };
    }
    macro_rules! mill_b {
        ($n:expr) => {
            mill!(B, $n)
        };
    }
    macro_rules! evoke {
        ($id:expr) => {{
            hit!($id);
            grave!($id);
        }};
    }
    macro_rules! ban {
        ($id:expr) => {{
            hit!($id);
            exile!($id);
        }};
    }
    macro_rules! recall {
        ($id:expr) => {{
            hit!($id);
            returned!($id);
        }};
    }
    macro_rules! burn {
        ($n:expr) => {{
            resolve!(Player(B));
            health!(40 - $n);
        }};
    }
    macro_rules! blood {
        ($n:expr) => {
            life!(A, $n)
        };
    }
    macro_rules! advance_block {
        () => {
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            })
        };
    }
    macro_rules! control {
        ($id:expr) => {{
            hit!($id);
            own!($id, A);
            end!();
            own!($id, B);
        }};
    }
    macro_rules! draw_n {
        ($n:expr) => {{
            cast0!();
            draw!($n);
        }};
    }
    macro_rules! bounce {
        ($id:expr) => {{
            hit!($id);
            let k = moved(&g, $id, Library);
            assert_eq!(last!(B), k);
        }};
    }
    macro_rules! wind {
        () => {
            head!(A, "Wind Drake")
        };
    }
    macro_rules! shadow {
        () => {
            add_b!("Walking Corpse")
        };
    }
    macro_rules! take_b {
        () => {{
            let u = opponent!("Shock");
            target_b!();
            exile!(u);
        }};
    }
    macro_rules! gpick {
        ($name:expr) => {
            put_card!(A, $name, Graveyard)
        };
    }
    macro_rules! trample {
        () => {
            stats!(bear, 5, 5, Trample)
        };
    }
    macro_rules! autosearch {
        () => {{
            submit!();
            searched!()
        }};
    }
    macro_rules! post {
        ($n:expr) => {
            assert_eq!(g.player(A).graveyard.len(), $n)
        };
    }
    macro_rules! it {
        ($nm:expr) => {
            find(&g, A, $nm)
        };
    }
    macro_rules! nofly {
        () => {
            assert!(!kw(&g, fly, Keyword::Flying))
        };
    }
    macro_rules! all_b {
        () => {
            all_tapped!([foe, fly, rock])
        };
    }
    macro_rules! dice {
        ($lo:expr,$hi:expr) => {
            assert!(($lo..=$hi).contains(&tokens(&g, A).len()))
        };
    }
    macro_rules! legal {
        ($id:expr) => {
            assert!(casting(&g, A, $id))
        };
    }
    macro_rules! return_a {
        () => {
            raise!(corpse, A)
        };
    }
    macro_rules! press {
        ($i:expr) => {
            play(&mut g, $i)
        };
    }
    macro_rules! launch {
        ($i:expr) => {
            submit!(Object($i))
        };
    }
    macro_rules! extra_turn {
        () => {{
            cast0!();
            more!();
        }};
    }
    macro_rules! hot {
        () => {{
            hit!(bear, foe);
            damage!(foe, 2);
        }};
    }
    macro_rules! hit_two {
        () => {{
            split!([bear, bot], [foe]);
            damage!(foe, 3);
        }};
    }
    macro_rules! spirit {
        () => {
            add_a!("Savannah Lions")
        };
    }
    macro_rules! search_one {
        () => {{
            let l = last!(A);
            submit!();
            select!(l);
            returned!(l);
        }};
    }
    macro_rules! small {
        () => {{
            cast0!();
            grave!(rock, fly, bear, bot);
            stats!(foe, 2, 2);
        }};
    }
    macro_rules! flip_text {
        () => {{
            let t = add_a!("Black Knight");
            let before = format!("{:?}", g.card_view(t).keywords);
            hit!(t);
            assert_ne!(before, format!("{:?}", g.card_view(t).keywords));
        }};
    }
    macro_rules! pick_source {
        ($i:expr) => {{
            cardpick!($i);
            any!()
        }};
    }
    macro_rules! kor {
        () => {{
            attack_b!();
            block!(bear, foe);
            submit!(Object(bear), Object(fly));
            pick_source!(foe);
            ready!();
            grave!(fly);
            board!(bear);
        }};
    }
    macro_rules! restriction {
        () => {{
            let u = give!("Shock");
            extra!();
            legal!(u);
            target_a!();
            stop!(u);
        }};
    }
    macro_rules! injury {
        () => {{
            g.dev(DevOp::Life {
                player: A,
                life: 38,
            })
            .unwrap();
        }};
    }
    macro_rules! two_slots {
        ($t:expr) => {
            split!([$t], [])
        };
    }
    macro_rules! threat {
        () => {{
            mana(&mut g, db, B);
            let u = opponent!("Shock");
            cast0!();
            end!();
            assert!(!casting(&g, B, u));
        }};
    }
    macro_rules! after {
        ($t:expr) => {
            pull!(move_id!($t))
        };
    }
    macro_rules! pay_mana {
        ($k:expr) => {
            act(
                &mut g,
                Action::ActivateMana {
                    source: $k,
                    index: 0,
                    color: None,
                },
            )
        };
    }
    macro_rules! cast_selected {
        ($id:expr) => {{
            submit!();
            select!($id);
        }};
    }
    macro_rules! clone_spell {
        () => {
            copy_to!(A, src, Hand)
        };
    }
    macro_rules! pay {($($m:expr),+)=>{{extra!();mode!($($m),+)}}}
    macro_rules! other_color {
        () => {
            head!(A, "Mountain")
        };
    }
    macro_rules! try_stack {
        ($i:expr) => {{
            let u = $i;
            act(&mut g, Action::cast(u, vec![Object(bear)]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
        }};
    }
    macro_rules! rebuild {
        ($seed:expr) => {{
            let mut f = r["fixture"].clone();
            f["seed"] = json!($seed);
            g = mtg_engine::scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap();
            assert_eq!(g.player(A).hand[0], src);
        }};
    }
    macro_rules! load_cards {($($nm:expr),+) => {{
 let scripts=[$(db.script_text($nm).unwrap()),+];
 g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(mtg_engine::CardDb::from_texts(scripts.iter().map(String::as_str)))));
}}}
    macro_rules! march {
        ($n:expr) => {{
            x!($n);
            c.announced = vec![0];
        }};
    }
    macro_rules! swapped {
        () => {{
            target_b!();
            own!(foe, A);
            own!(bear, B);
        }};
    }
    macro_rules! ready_combat {
        () => {
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            })
        };
    }
    macro_rules! two_boars {
        () => {
            load_cards!("First Little Pig", "Second Little Pig", "Third Little Pig")
        };
    }
    macro_rules! after_attack {
        () => {{
            attack_b!();
            cast0!();
            ready!();
        }};
    }
    macro_rules! switch_target {
        () => {{
            let u = opponent!("Shock");
            mana(&mut g, db, B);
            act(&mut g, Action::Pass);
            try_stack!(u);
        }};
    }
    macro_rules! sacrifice {
        () => {{
            target_b!();
            foes!(2);
        }};
    }
    macro_rules! took {
        ($x:expr) => {
            assert!(g.obj($x).moved_to.is_some())
        };
    }
    macro_rules! hasty {
        () => {{
            hit!(foe);
            key!(foe, Haste);
            own!(foe, A);
            end!();
            own!(foe, B);
        }};
    }
    macro_rules! counter_op {
        () => {{
            let t = from_b!("Runeclaw Bear");
            cast0!();
            grave!(t);
        }};
    }
    macro_rules! gained {
        ($who:expr,$n:expr) => {
            assert_eq!(g.player($who).counters.values().sum::<i32>(), $n)
        };
    }
    macro_rules! reset_year {
        () => {{
            cast0!();
            lost!();
            exile!(foe, bear)
        }};
    }
    macro_rules! check_source {
        () => {{
            attack_b!();
            submit!();
            pick_source!(foe);
            ready!();
            unhurt!();
            health!(36);
        }};
    }
    macro_rules! gift {
        () => {{
            c.optional_costs = vec![0];
            c.gift_to = Some(B)
        }};
    }
    macro_rules! fish {
        () => {{
            let u = one!(B, 1, 1);
            tapped!(u);
        }};
    }
    macro_rules! limited {($($k:expr),*)=>{{let ids=g.battlefield.clone();for k in ids {if g.obj(k).controller==A&&!g.is_creature(k)&&![$($k),*].contains(&k){tap_it!(k)}}}}}
    macro_rules! artifact_gift {
        ($kind:expr) => {{
            tkn!(B, 1);
            assert!(subtype(&g, tokens(&g, B)[0], $kind));
        }};
    }

    match n {
        "A Good Day to Pie" => {
            targeted!(foe, fly);
            all_tapped!([foe, fly]);
        }
        "Abeyance" => {
            target_a!();
            draw!(1);
            let u = give!("Shock");
            stop!(u);
        }
        "Abstract Performance" => {
            cast0!();
            deck!(17);
            post!(7);
            draw!(4);
        }
        "Academic Probation" => {
            mode!(0);
            submit!();
            named!("Shock");
            any!();
            let u = opponent!("Shock");
            mana(&mut g, db, B);
            end!();
            assert!(!casting(&g, B, u));
        }
        "Aether Shockwave" => {
            mode!(1);
            cast0!();
            all_b!();
            all_tapped!([bear, bot]);
        }
        "Alchemist's Gambit" => {
            cast0!();
            exile_spell!();
            more!();
        }
        "All Hallow's Eve" => {
            cast0!();
            amount!(exiled!(), 2);
        }
        "All Suns' Dawn" => {
            split!([], [], [corpse], [bolt], []);
            returned!(corpse, bolt);
            exile_spell!();
        }
        "Allies at Last" => {
            add_a!("Hada Freeblade");
            let k = add_a!("Island");
            limited!(land, k);
            hit_two!();
            tapped!(land);
            tapped!(k);
        }
        "Alpha Brawl" => {
            hit!(foe);
            grave!(fly, rock);
            damage!(foe, 3);
        }
        "Alter Reality" => {
            flip_text!();
        }
        "Aminatou's Augury" => {
            cast0!();
            deck!(17);
            assert!(g.player(A).exile.len() >= 7);
        }
        "Analyze the Pollen" => {
            search_one!();
        }
        "Angel's Grace" => {
            g.dev(DevOp::Life { player: A, life: 2 }).unwrap();
            cast0!();
            check_shock!(Player(A));
            blood!(1);
        }
        "Angrath's Rampage" => {
            mode!(0);
            target_b!();
            grave!(rock);
        }
        "Apex of Power" => {
            exile_top!(7);
            pool!(10);
        }
        "Applied Geometry" => {
            hit!(bear);
            let t = one!(A, 6, 6);
            plus_n!(t, 6);
        }
        "Approach of the Second Sun" => {
            cast0!();
            blood!(47);
            assert_eq!(g.player(A).library[19], done!());
        }
        "Aquitect's Will" => {
            hit!(land);
            amount!(land, 1);
            assert!(subtype(&g, land, "Island"));
        }
        "Arcane Denial" => {
            if four {
                assert_eq!(g.active, B);
            }
            counter!();
            if four {
                let start = g.clone();
                for amount in [0, 1, 2] {
                    g = start.clone();
                    advance(&mut g, None, |s| {
                        matches!(s.pending(), Decision::PickNumber { .. })
                    });
                    assert_eq!((g.active, g.step), (PlayerId(2), Step::Upkeep));
                    assert!(matches!(
                        g.pending(),
                        Decision::PickNumber {
                            player: B,
                            min: 0,
                            max: 2,
                            ..
                        }
                    ));
                    act(&mut g, Action::PickNumber { n: amount });
                    advance(&mut g, None, |s| quiet(s) && s.step == Step::Main1);
                    assert_eq!(g.active, PlayerId(2));
                    for (p, draws) in [
                        (A, 1),
                        (B, amount as usize),
                        (PlayerId(2), 1),
                        (PlayerId(3), 0),
                    ] {
                        assert_eq!(g.player(p).hand.len(), start.player(p).hand.len() + draws);
                        assert_eq!(
                            g.player(p).library.len() + draws,
                            start.player(p).library.len()
                        );
                    }
                }
            } else {
                end!();
                draw!(2);
            }
        }
        "Archdruid's Charm" => {
            mode!(1);
            hit!(bear, foe);
            plus_n!(bear, 1);
            damage!(foe, 3);
        }
        "Assemble from Parts" => {
            extra!();
            hit!(corpse);
            active!(corpse);
            token!(1, 4, 4);
        }
        "Atarka's Command" => {
            mode!(1, 3);
            cast0!();
            health!(37);
            stats!(bear, 3, 3, Reach);
        }
        "Attempted Murder" => {
            let t = add_b!("Colossal Dreadmaw");
            mag!(t, 2);
            x!(3);
            hit!(t);
            let k = tokens(&g, A).len();
            assert!((1..=3).contains(&k));
            assert_eq!(pt(&g, t).0, 2 + 2 * k as i32);
            for i in tokens(&g, A) {
                stats!(i, 1, 2, Flying)
            }
        }
        "Aura Barbs" => {
            enchanted!();
            cast0!();
            health!(38);
        }
        "Austere Command" => {
            mode!(2, 3);
            cast0!();
            lost!();
        }
        "Avatar's Wrath" => {
            hit!(bear);
            board!(bear);
            exile!(bot, foe, fly, rock);
        }
        "Balance" => {
            if four {
                let original = g.clone();
                for include_artifact in [false, true] {
                    g = original.clone();
                    let artifact =
                        include_artifact.then(|| put(&mut g, db, A, "Bonesplitter", Battlefield));
                    let sacrificed = g
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&id| Some(id) != artifact)
                        .collect::<Vec<_>>();
                    let discarded = g.player(B).hand.clone();
                    cast0!();
                    assert_eq!(g.battlefield, artifact.into_iter().collect::<Vec<_>>());
                    for id in sacrificed.into_iter().chain(discarded) {
                        moved(&g, id, Graveyard);
                    }
                    for p in [A, B, PlayerId(2), PlayerId(3)] {
                        assert!(g.player(p).hand.is_empty());
                    }
                }
            } else {
                cast0!();
                totals!(2, 2);
                loot!(0);
                assert_eq!(g.battlefield.len(), 6);
            }
        }
        "Balancing Act" => {
            if four {
                let original = g.clone();
                for include_artifact in [false, true] {
                    g = original.clone();
                    if include_artifact {
                        put(&mut g, db, A, "Bonesplitter", Battlefield);
                    }
                    let sacrificed = g.battlefield.clone();
                    let discarded = g.player(B).hand.clone();
                    cast0!();
                    assert!(g.battlefield.is_empty());
                    for id in sacrificed.into_iter().chain(discarded) {
                        moved(&g, id, Graveyard);
                    }
                    for p in [A, B, PlayerId(2), PlayerId(3)] {
                        assert!(g.player(p).hand.is_empty());
                    }
                }
            } else {
                cast0!();
                assert_eq!(g.battlefield.len(), 8);
                loot!(0);
            }
        }
        "Baleful Mastery" => {
            ban!(foe);
        }
        "Band Together" => {
            hit_two!();
        }
        "Banish into Fable" => {
            hit!(foe);
            returned!(foe);
            tkn!(A, 2);
        }
        "Battle Cry" => {
            let u = spirit!();
            tap_it!(u);
            cast0!();
            untapped!(u);
        }
        "Become Anonymous" => {
            hit!(bear);
            unit!(4);
            deck!(23);
        }
        "Behind the Mask" => {
            hit!(bot);
            stats!(bot, 4, 3);
        }
        "Bend or Break" => {
            submit!();
            pile!(2);
            assert!(g
                .battlefield
                .iter()
                .filter(|&&i| !g.is_creature(i))
                .all(|&i| g.obj(i).tapped));
        }
        "Benefaction of Rhonas" => {
            submit!();
            select!(second);
            draw!(1);
            deck!(20);
        }
        "Benefactor's Draught" => {
            tap_it!(foe);
            draw_n!(1);
            untapped!(foe);
        }
        "Benevolent Offering" => {
            cast0!();
            token!(3, 1, 1, Flying);
            tkn!(B, 3);
            blood!(50);
            health!(52);
        }
        "Berserker's Frenzy" => {
            pick_ally!();
            atk!(bear);
            advance_block!();
            assert_eq!(g.pending().player(), Some(A));
            any!();
        }
        "Bind to Secrecy" => {
            mode!(1);
            hit!(dead);
            draw!(1);
            compare!(g.player(A).hand[0], "Runeclaw Bear");
        }
        "Blood of the Martyr" => {
            cast0!();
            shock_it!(bear);
            board!(bear);
            blood!(38);
        }
        "Bloodchief's Thirst" => {
            split!([rock], []);
            grave!(rock);
        }
        "Blooming Blast" => {
            gift!();
            evoke!(fly);
            artifact_gift!("Treasure");
            health!(37);
        }
        "Borg Incursion" => {
            cast0!();
            token!(2, 1, 1);
        }
        "Bounty of Skemfar" => {
            let k = count(&g, A, "Forest") + count(&g, A, "Plains");
            submit!();
            select!(top);
            assert_eq!(count(&g, A, "Forest") + count(&g, A, "Plains"), k + 1);
        }
        "Bounty of the Deep" => {
            draw_n!(2);
            deck!(23);
        }
        "Break Expectations" => {
            let u = opponent!("Wind Drake");
            submit!(Player(B));
            select!(u);
            exile!(u);
        }
        "Bring the Ending" => {
            counter!();
        }
        "Brokers Charm" => {
            mode!(0);
            hit!(bear, foe);
            stats!(bear, 3, 2);
            damage!(foe, 3);
        }
        "Brokers' Safeguard" => {
            hit!(bear);
            let u = after!(bear);
            stats!(u, 2, 2);
            cnt!(u, CounterKind::Named("SHIELD".into()), 1);
            // A second blink gets a fresh shield from the perpetual ability.
            mana(&mut g, db, A);
            let blink = put_card!(A, "Cloudshift", Hand);
            cast(&mut g, blink, vec![Object(u)]);
            let again = after!(u);
            cnt!(again, CounterKind::Named("SHIELD".into()), 1);
        }
        "Bubbling Muck" => {
            cast0!();
            let k = add_a!("Swamp");
            act(
                &mut g,
                Action::ActivateMana {
                    source: k,
                    index: 0,
                    color: None,
                },
            );
            pool!(2);
        }
        "Burning Curiosity" => {
            exile_top!(2);
        }
        "Call In a Professional" => {
            burn!(3);
        }
        "Call for Aid" => {
            tap_it!(foe);
            target_b!();
            totals!(5, 0);
            untapped!(foe);
            key!(foe, Haste);
            end!();
            own!(foe, B);
        }
        "Call of the Death-Dweller" => {
            launch!(corpse);
            take_n!(1);
            take_n!(1);
            any!();
            let k = return_a!();
            key!(k, Deathtouch);
            key!(k, Menace);
        }
        "Calming Verse" => {
            let t = enchanted!();
            let u = add_a!("Glorious Anthem");
            cast0!();
            grave!(u, t);
        }
        "Captain's Maneuver" => {
            x!(2);
            hit!(bear, foe);
            shock_it!(bear);
            damage!(foe, 2);
            board!(bear);
        }
        "Carbonize" => {
            ban!(fly);
        }
        "Caress of Phyrexia" => {
            target_b!();
            loot!(5);
            health!(37);
            assert_eq!(g.player(B).counters.values().sum::<i32>(), 3);
        }
        "Carom" => {
            hit!(bear, foe);
            draw!(1);
            shock_it!(bear);
            damage!(bear, 1);
            damage!(foe, 1);
        }
        "Caught in the Crossfire" => {
            mode!(1);
            cast0!();
            grave!(bear, bot, rock, fly);
            damage!(foe, 2);
        }
        "Cauldron Dance" => {
            enemy!(foe);
            hit!(corpse);
            let t = return_a!();
            key!(t, Haste);
            end!();
            returned!(t);
        }
        "Celestial Reunion" => {
            x!(3);
            c.announced = vec![0];
            let k = wind!();
            submit!();
            select!(k);
            returned!(k);
        }
        "Cerebral Eruption" => {
            head!(B, "Wind Drake");
            target_b!();
            health!(37);
            damage!(foe, 3);
        }
        "Chance for Glory" => {
            cast0!();
            key!(bear, Indestructible);
            more!();
        }
        "Chaotic Transformation" => {
            split!([], [foe], [], [], []);
            exile!(foe);
            foes!(3);
        }
        "Check for Traps" => {
            let u = opponent!("Shock");
            submit!(Player(B));
            select!(u);
            exile!(u);
            health!(39);
        }
        "Circadian Struggle" => {
            let u = topup!();
            draw_n!(1);
            returned!(u);
        }
        "Circuits Act" => {
            cast0!();
            dice!(1, 3);
            for t in tokens(&g, A) {
                stats!(t, 1, 1)
            }
        }
        "Clash of the Eikons" => {
            mode!(0);
            both_die!();
        }
        "Clinging Mists" => {
            fog!();
        }
        "Cloud's Limit Break" => {
            tap_it!(foe);
            mode!(0);
            evoke!(foe);
        }
        "Clowning Around" => {
            cast0!();
            dice!(2, 3);
        }
        "Coalition Victory" => {
            add_a!("Progenitus");
            submit!();
            ended!();
        }
        "Coiling Rebirth" => {
            hit!(corpse);
            return_a!();
        }
        "Colossal Chorus" => {
            load_cards!("Colossal Dreadmaw");
            cast0!();
            count_n!(A, "Colossal Dreadmaw", 2);
        }
        "Combo Attack" => {
            hit_two!();
        }
        "Comeuppance" => {
            let u = reply_shock!();
            cast0!();
            unhurt!();
            health!(38);
        }
        "Common Goal" => {
            hit_two!();
        }
        "Compel Brutality" => {
            mode!(0);
            hot!();
        }
        "Cone of Cold" => {
            cast0!();
            all_b!();
            untapped!(bear);
        }
        "Conflux" => {
            autosearch!();
            draw!(2);
        }
        "Conjurer's Ban" => {
            let u = give!("Shock");
            submit!();
            named!("Shock");
            any!();
            draw!(2);
            stop!(u);
        }
        "Consumed by Greed" => {
            c.targets = vec![vec![Player(B)], vec![]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            any!();
            grave!(foe);
        }
        "Consuming Bonfire" => {
            mode!(0);
            evoke!(foe);
        }
        "Contest of Claws" => {
            hot!();
        }
        "Contractual Safeguard" => {
            pick_ally!();
            amount!(bear, 1);
            amount!(bot, 1);
        }
        "Coordinated Clobbering" => {
            hit_two!();
            all_tapped!([bear, bot]);
        }
        "Courageous Resolve" => {
            hit!(bear);
            draw!(1);
            protect!(bear);
        }
        "Craterous Stomp" => {
            hit!(foe);
            damage!(foe, 3);
        }
        "Crisis of Conscience" => {
            mode!(1);
            cast0!();
            lost!();
        }
        "Critical Hit" => {
            hit!(bear);
            key!(bear, DoubleStrike);
        }
        "Cruel Alliance" => {
            split!([fly], []);
            exile!(fly);
        }
        "Cruel Entertainment" => {
            resolve!(Player(A), Player(B));
            end!();
            assert!(g.controls_player(A, B));
        }
        "Cruelclaw's Heist" => {
            take_b!();
        }
        "Crumb and Get It" => {
            gift!();
            hit!(bear);
            stats!(bear, 4, 4, Indestructible);
            artifact_gift!("Food");
        }
        "Crux of Fate" => {
            mode!(1);
            cast0!();
            lost!();
        }
        "Culmination of Studies" => {
            x!(1);
            cast0!();
            exile!(top);
            tkn!(A, 1);
        }
        "Cultural Exchange" => {
            c.targets = vec![vec![Player(A), Player(B)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            cardpick!(bear);
            cardpick!(foe);
            any!();
            own!(bear, B);
            own!(foe, A);
        }
        "Curse of the Swine" => {
            x!(2);
            targeted!(foe, fly);
            exile!(foe, fly);
            tkn!(B, 2);
        }
        "Dark Dabbling" => {
            hit!(bear);
            shock_it!(bear);
            board!(bear);
            tapped!(bear);
            draw!(1);
        }
        "Dathon and Picard at El-Adrel" => {
            mode!(0);
            hit!(bear);
            trample!();
        }
        "Dawn's Truce" => {
            cast0!();
            key!(bear, Hexproof);
            key!(land, Hexproof);
        }
        "Dawnglow Infusion" => {
            x!(2);
            cast0!();
            assert!([42, 44].contains(&g.player(A).life));
        }
        "Deadly Cover-Up" => {
            cast0!();
            lost!();
        }
        "Decode Transmissions" => {
            draw_n!(2);
            blood!(38);
        }
        "Delayed Blast Fireball" => {
            cast0!();
            health!(38);
            grave!(fly, rock);
            damage!(foe, 2);
        }
        "Deliver Unto Evil" => {
            let u = gpick!("Mountain");
            c.targets = vec![vec![Object(corpse), Object(bolt), Object(u)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            take_n!(2);
            any!();
            draw!(1);
            exile_spell!();
        }
        "Demonfire" => {
            let initial = g.clone();
            x!(3);
            burn!(3);
            for hellbent in [true, false] {
                g = initial.clone();
                if !hellbent {
                    put_card!(A, "Forest", Hand);
                }
                x!(4);
                hit!(foe);
                exile!(foe);
            }
        }
        "Desperate Gambit" => {
            submit!();
            select!(bear);
            atk!(bear);
            ready!();
            assert!([40, 36].contains(&g.player(B).life));
        }
        "Devastating Mastery" => {
            cast0!();
            lost!();
        }
        "Dire-Strain Rampage" => {
            evoke!(rock);
        }
        "Disintegrate" => {
            x!(3);
            ban!(fly);
        }
        "Dismantle" => {
            buff!(rock);
            launch!(rock);
            select!(bot);
            grave!(rock);
            plus_n!(bot, 1);
        }
        "Disorienting Choice" => {
            hit!(rock);
            exile!(rock);
        }
        "Dispelling Exhale" => {
            counter!();
        }
        "Display of Dominance" => {
            let k = add_b!("Phyrexian Arena");
            mode!(0);
            evoke!(k);
        }
        "Divine Purge" => {
            cast0!();
            exile!(rock, fly, bear, bot);
            board!(foe);
        }
        "Divine Smite" => {
            let k = shadow!();
            ban!(k);
        }
        "Dominaria's Judgment" => {
            cast0!();
            protect!(bear);
            protect!(bot);
        }
        "Doomsday" => {
            cast0!();
            deck!(5);
            zone_n!(A, exile, 22);
        }
        "Dose of Dawnglow" => {
            hit!(corpse);
            return_a!();
        }
        "Draconic Fealty" => {
            let k = opponent!("Wind Drake");
            target_b!();
            grave!(k);
        }
        "Dragonlord's Prerogative" => {
            draw_n!(4);
        }
        "Drain Life" => {
            x!(2);
            burn!(2);
            blood!(42);
        }
        "Dusk's Landing" => {
            draw_n!(1);
        }
        "Dust of Moments" => {
            cnt!(bear, CounterKind::Named("TIME".into()), 3);
            mode!(0);
            cast0!();
            amount!(bear, 1);
        }
        "Dwarven Landslide" => {
            two_slots!(island);
            grave!(island);
        }
        "Ember Island Production" => {
            mode!(0);
            hit!(bear);
            tkn!(A, 1);
        }
        "Ensnared by the Mara" => {
            cast0!();
            assert!(g.player(B).library.len() < 25);
        }
        "Epicenter" => {
            target_b!();
            grave!(island);
        }
        "Ether Well" => {
            bounce!(foe);
        }
        "Ethereal Grasp" => {
            hit!(foe);
            tapped!(foe);
            end!();
            tapped!(foe);
        }
        "Eureka" => {
            let u = give!("Wind Drake");
            submit!();
            select!(u);
            raise!(u, A);
        }
        "Everybody Lives!" => {
            cast0!();
            key!(foe, Indestructible);
            key!(bear, Hexproof);
        }
        "Evil's Thrall" => {
            control!(foe);
        }
        "Expose the Culprit" => {
            let u = give!("Soul Summons");
            let t = topup!();
            play_a!(u);
            let v = pull!(t);
            stats!(v, 2, 2);
            mode!(0);
            hit!(v);
            stats!(v, 4, 4);
        }
        "Extract a Confession" => {
            cast0!();
            foes!(2);
        }
        "Eye for an Eye" => {
            let u = reply_shock!();
            submit!();
            select!(u);
            blood!(38);
            health!(38);
        }
        "Face Yourself" => {
            target_b!();
            tkn!(A, 3);
            for k in tokens(&g, A) {
                key!(k, Haste)
            }
        }
        "Faith's Shield" => {
            hit!(bear);
            protect!(bear);
        }
        "Falling Timber" => {
            atk!(bear);
            two_slots!(bear);
            ready!();
            health!(40);
        }
        "False Dawn" => {
            draw_n!(1);
        }
        "Fatal Lore" => {
            draw_n!(3);
        }
        "Fiery Gambit" => {
            launch!(foe);
            options!(1);
            any!();
            damage!(foe, 3);
        }
        "Fight as One" => {
            mode!(1);
            hit!(bear);
            stats!(bear, 3, 3, Indestructible);
        }
        "Fight with Fire" => {
            two_slots!(foe);
            grave!(foe);
        }
        "Final Act" => {
            mode!(0);
            cast0!();
            lost!();
        }
        "Final Fortune" => {
            extra_turn!();
        }
        "Final Showdown" => {
            mode!(0);
            cast0!();
            nofly!();
        }
        "Finale of Promise" => {
            x!(3);
            let u = gpick!("Divination");
            c.targets = vec![vec![], vec![Object(u)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            cardpick!(u);
            any!();
            draw!(2);
        }
        "Fire Magic" => {
            mode!(0);
            cast0!();
            grave!(bot, rock);
            damage!(bear, 1);
        }
        "Firemind's Foresight" => {
            autosearch!();
            draw!(1);
            compare!(g.player(A).hand[0], "Shock");
        }
        "Firespout" => {
            cast0!();
            assert!(g.obj(fly).moved_to.is_some() || g.obj(bear).moved_to.is_some());
            board!(foe);
        }
        "First Contact" => {
            autosearch!();
            deck!(21);
            draw!(1);
        }
        "Flamebreak" => {
            cast0!();
            blood!(37);
            health!(37);
            grave!(bear, bot, rock);
            board!(fly);
        }
        "Flames of the Blood Hand" => {
            burn!(4);
        }
        "Flaming Gambit" => {
            x!(3);
            burn!(3);
        }
        "Flare of Fortitude" => {
            cast0!();
            key!(land, Hexproof);
            key!(bot, Indestructible);
            check_shock!(Player(A));
            unhurt!();
        }
        "Flash Conscription" => {
            tap_it!(foe);
            hit!(foe);
            own!(foe, A);
            key!(foe, Haste);
            untapped!(foe);
        }
        "Forgotten Lore" => {
            submit!(Player(B));
            select!(corpse);
            returned!(corpse);
        }
        "Fossil Find" => {
            draw_n!(1);
            post!(2);
        }
        "Foul-Tongue Invocation" => {
            target_b!();
            foes!(2);
        }
        "Fraying Omnipotence" => {
            cast0!();
            blood!(20);
            health!(20);
            totals!(1, 1);
            loot!(1);
        }
        "Friendly Fire" => {
            give!("Shock");
            hit!(bear);
            blood!(39);
            damage!(bear, 1);
        }
        "Friendly Rivalry" => {
            split!([bear], [], [foe]);
            damage!(foe, 2);
        }
        "From the Catacombs" => {
            hit!(dead);
            let k = raise!(dead, A);
            amount!(k, 1);
        }
        "Fulgent Distraction" => {
            targeted!(foe, fly);
            all_tapped!([foe, fly]);
        }
        "Full Steam Ahead" => {
            cast0!();
            stats!(bear, 4, 4, Trample);
            stats!(bot, 3, 3, Trample);
        }
        "Gaea's Balance" => {
            let a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            act(&mut g, a);
            searched!();
            post!(8);
            deck!(23);
        }
        "Galadriel's Dismissal" => {
            resolve!(Object(foe), Player(B));
            phase!(foe);
        }
        "Gaze of Pain" => {
            cast0!();
            atk!(bear);
            advance(&mut g, Some(Object(foe)), |s| {
                quiet(s) && s.step == Step::Main2
            });
            damage!(foe, 2);
        }
        "Gideon's Sacrifice" => {
            pick_ally!();
            check_shock!(Player(A));
            unhurt!();
            grave!(bear);
        }
        "Gift of Perfection" => {
            cast0!();
            unit!(3);
            let k = it!("Memnite");
            assert!(g.battlefield.iter().any(|&i| plus(&g, i) == 1));
        }
        "Gift of the Gargantuan" => {
            submit!();
            select!(top);
            draw!(1);
        }
        "Glamerdye" => {
            flip_text!();
        }
        "Goblin Tutor" => {
            rebuild!(15);
            head!(A, n);
            head!(A, "Glorious Anthem");
            autosearch!();
            draw!(1);
        }
        "Golden Demise" => {
            cast0!();
            grave!(rock, fly);
            stats!(foe, 2, 2);
        }
        "Graceful Takedown" => {
            split!([foe], [], [bear]);
            damage!(foe, 2);
        }
        "Gravebind" => {
            hit!(foe);
            end!();
            draw!(1);
        }
        "Great Intelligence's Plan" => {
            target_b!();
            draw!(3);
        }
        "Great Train Heist" => {
            pay!(2);
            target_b!();
            atk!(bear);
            ready!();
            tkn!(A, 1);
        }
        "Green Sun's Twilight" => {
            x!(2);
            submit!();
            select!(top);
            draw!(1);
        }
        "Grim Captain's Call" => {
            let u = gpick!("Llanowar Elves");
            let v = gpick!("Merfolk of the Pearl Trident");
            submit!();
            select!(v);
            returned!(v);
        }
        "Grim Contest" => {
            both_die!();
        }
        "Grisly Sigil" => {
            hit!(foe);
            damage!(foe, 1);
            blood!(41);
        }
        "Grub's Command" => {
            mode!(2, 3);
            resolve!(Object(foe), Player(B));
            grave!(foe);
            mill_b!(5);
        }
        "Guff Rewrites History" => {
            targeted!(bear, foe);
            moved(&g, bear, Library);
            moved(&g, foe, Library);
        }
        "Harm's Way" => {
            attack_b!();
            submit!(Object(fly));
            pick_source!(foe);
            ready!();
            grave!(fly);
            blood!(38);
        }
        "Harrowing Swarm" => {
            cast0!();
            unit!(3);
            deck!(23);
        }
        "Haunting Imitation" => {
            cast0!();
            returned!(spent!());
        }
        "Haunting Voyage" => {
            submit!();
            type_choice(&mut g, "Zombie");
            select!(corpse);
            return_a!();
        }
        "Healing Grace" => {
            attack_b!();
            block!(bear, foe);
            launch!(bear);
            pick_source!(foe);
            ready!();
            board!(bear);
            blood!(43);
        }
        "Heroic Sacrifice" => {
            hit!(bear);
            check_shock!(Player(A));
            unhurt!();
            grave!(bear);
        }
        "Hew the Entwood" => {
            submit!();
            cardpick!(land);
            select!(top);
            grave!(land);
            tapped!(pull!(top));
        }
        "Hide in Plain Sight" => {
            submit!();
            take_n!(1);
            take_n!(1);
            any!();
            unit!(4);
            deck!(23);
        }
        "Hoarder's Greed" => {
            draw_n!(2);
            blood!(38);
        }
        "Hostile Negotiations" => {
            draw_n!(3);
            deck!(19);
            post!(6);
            blood!(37);
        }
        "Hour of Glory" => {
            ban!(foe);
        }
        "Hunted by The Family" => {
            hit!(foe);
            stats!(foe, 1, 1);
        }
        "Hunting Wilds" => {
            autosearch!();
            deck!(23);
        }
        "Hymn to the Ages" => {
            draw_n!(1);
        }
        "Ice Magic" => {
            mode!(0);
            recall!(foe);
        }
        "Ignite the Future" => {
            exile_top!(3);
            legal!(moved(&g, top, Exile));
        }
        "Immortal Obligation" => {
            hit!(dead);
            let u = raise!(dead, B);
            amount!(u, 1);
        }
        "Incendiary Command" => {
            both!();
            burn!(4);
            grave!(bear, bot, fly, rock);
        }
        "Incinerate" => {
            burn!(3);
        }
        "Incite Rebellion" => {
            cast0!();
            blood!(38);
            health!(37);
            damage!(foe, 3);
            grave!(bear, fly);
        }
        "Increasing Confusion" => {
            x!(5);
            target_b!();
            mill_b!(5);
        }
        "Infernal Offering" => {
            cast0!();
            draw!(2);
            loot!(4);
        }
        "Infernal Tutor" => {
            search_one!();
        }
        "Ingenious Mastery" => {
            c.alt = Some(mtg_engine::decision::AltCast::Static(0));
            draw_n!(3);
            tkn!(B, 2);
        }
        "Innistrad Charm" => {
            mode!(0);
            recall!(corpse);
            draw!(2);
        }
        "Insist" => {
            draw_n!(1);
        }
        "Intellectual Offering" => {
            tap_it!(foe);
            tap_it!(bear);
            draw_n!(3);
            loot!(5);
            untapped!(bear);
            untapped!(foe);
        }
        "Into the Flood Maw" => {
            gift!();
            split!([], [foe]);
            returned!(foe);
            fish!();
        }
        "Invoke Despair" => {
            target_b!();
            foes!(2);
            health!(36);
            draw!(2);
        }
        "Isengard Unleashed" => {
            extra!();
            cast0!();
            check_shock!(Player(B));
            health!(34);
        }
        "Joint Assault" => {
            hit!(bear);
            stats!(bear, 4, 4);
            cleanup!();
        }
        "Judgment of Alexander" => {
            let u = reply_shock!();
            cast0!();
            unhurt!();
        }
        "Juggle the Performance" => {
            draw_n!(7);
            loot!(7);
        }
        "Juxtapose" => {
            target_b!();
            own!(bear, B);
            own!(foe, A);
            own!(fly, B);
            own!(rock, A);
            own!(bot, B);
        }
        "Kaboom!" => {
            topup!();
            target_b!();
            health!(36);
        }
        "Kamahl's Will" => {
            mode!(0);
            hit!(land);
            stats!(land, 1, 1, Haste);
        }
        "Kamigawa Charm" => {
            mode!(0);
            draw_n!(1);
            blood!(46);
        }
        "Kirtar's Wrath" => {
            for _ in 0..5 {
                gpick!("Forest");
            }
            cast0!();
            grave!(bear, foe);
            token!(2, 1, 1, Flying);
        }
        "Kor Chant" => {
            attack_b!();
            block!(bear, foe);
            submit!(Object(bear), Object(fly));
            pick_source!(foe);
            ready!();
            grave!(fly);
            board!(bear);
        }
        "Kor Dirge" => {
            kor!();
        }
        "Lae'zel's Acrobatics" => {
            cast0!();
            unit!(0);
            end!();
            unit!(2);
        }
        "Laquatus's Creativity" => {
            target_b!();
            mill_b!(2);
            loot!(2);
        }
        "Largepox" => {
            cast0!();
            blood!(39);
            health!(39);
            poison!();
            grave!(rock, bot);
        }
        "Last Chance" => {
            extra_turn!();
        }
        "Last Night Together" => {
            tap_it!(bear);
            targeted!(bear, bot);
            stats!(bear, 4, 4, Vigilance, Indestructible);
            plus_n!(bot, 2);
            untapped!(bear);
        }
        "Last Stand" => {
            let n = count(&g, A, "Swamp");
            let m = count(&g, A, "Forest");
            resolve!(Player(B), Object(foe));
            health!(40 - 2 * n as i32);
            tkn!(A, m);
        }
        "Legion's Chant" => {
            cast_selected!(corpse);
            return_a!();
        }
        "Life Cloud" => {
            x!(1);
            cast0!();
            blood!(41);
            health!(41);
        }
        "Light Up the Night" => {
            x!(2);
            hit!(foe);
            damage!(foe, 3);
        }
        "Lightning Surge" => {
            burn!(4);
        }
        "Long River's Pull" => {
            let u = stack_b!();
            two_slots!(u);
            grave!(u);
        }
        "Longstalk Brawl" => {
            gift!();
            hit!(bear, fly);
            plus_n!(bear, 1);
            grave!(fly);
            fish!();
        }
        "Maddening Cacophony" => {
            cast0!();
            mill_b!(8);
        }
        "Make an Example" => {
            submit!();
            pile!(1);
            assert!((1..=2).contains(&units!(B)));
        }
        "Mana Clash" => {
            target_b!();
            assert!(g.player(A).life + g.player(B).life < 80);
        }
        "Mandate of Peace" => {
            enemy!(foe);
            cast0!();
            ready!();
            unhurt!();
        }
        "Mapping the Maze" => {
            let u = gpick!("Lightning Helix");
            cast_selected!(bolt);
            draw!(1);
        }
        "March Toward Perfection" => {
            load_cards!(
                "Entomber Exarch",
                "Phyrexian Gargantua",
                "Phyrexian Obliterator",
                "Phyrexian Rager",
                "Phyrexian Revoker",
                "Toxic Abomination",
                "Vault Skirge",
                "Scrapwork Rager",
                "Bilious Skulldweller",
                "Archfiend of the Dross",
                "Myr Convert",
                "Zenith Chronicler",
                "Soulless Jailer"
            );
            draw_n!(1);
        }
        "March from Velis Vel" => {
            let u = add_a!("Azorius Guildgate");
            launch!(bear);
            type_choice(&mut g, "Gate");
            any!();
            stats!(u, 2, 2, Haste);
        }
        "March of Burgeoning Life" => {
            march!(3);
            let k = head!(A, "Runeclaw Bear");
            launch!(bear);
            select!(k);
            tapped!(pull!(k));
        }
        "March of Otherworldly Light" => {
            march!(4);
            ban!(foe);
        }
        "March of Reckless Joy" => {
            march!(4);
            exile_top!(4);
        }
        "March of Swirling Mist" => {
            march!(2);
            targeted!(foe, fly);
            phase!(foe);
            phase!(fly);
        }
        "March of Wretched Sorrow" => {
            march!(3);
            hit!(foe);
            damage!(foe, 3);
            blood!(43);
        }
        "Martyrdom" => {
            hit!(bear);
            assert!(g
                .legal_actions_of_card(A, bear)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
        }
        "Marwyn's Kindred" => {
            load_cards!("Marwyn, the Nurturer", "Llanowar Elves");
            x!(2);
            cast0!();
            count_n!(A, "Llanowar Elves", 2);
            count_n!(A, "Marwyn, the Nurturer", 1);
        }
        "Massacre" => {
            small!();
        }
        "Masterful Replication" => {
            mode!(0);
            cast0!();
            token!(2, 3, 3);
        }
        "Memories Returning" => {
            cast_selected!(top);
            draw!(3);
            deck!(22);
        }
        "Merciful Mandate" => {
            tap_it!(bear);
            cast0!();
            untapped!(bear);
        }
        "Merciless Eviction" => {
            mode!(1);
            cast0!();
            lost!();
            exile!(bear, foe);
        }
        "Metamorphic Blast" => {
            mode!(0);
            hit!(foe);
            stats!(foe, 0, 1);
        }
        "Mind Spiral" => {
            gift!();
            resolve!(Player(A), Object(foe));
            draw!(3);
            tapped!(foe);
            fish!();
        }
        "Mirage Mockery" => {
            mode!(0);
            hit!(bot);
            token!(1, 1, 1);
        }
        "Mirror Universe Intrusion" => {
            two_slots!(foe);
            token!(1, 4, 4, Menace);
        }
        "Misfortune" => {
            cast0!();
            blood!(44);
            plus_n!(bear, 1);
        }
        "Mob Rule" => {
            mode!(0);
            cast0!();
            own!(foe, A);
            key!(foe, Haste);
        }
        "Mob Verdict" => {
            if four {
                let initial = g.clone();
                let seats = [A, B, PlayerId(2), PlayerId(3)];
                for ballots in [[B, A, A, A], [B, A, PlayerId(3), A]] {
                    g = initial.clone();
                    submit!();
                    for (voter, vote) in seats.into_iter().zip(ballots) {
                        advance(&mut g, None, |s| {
                            matches!(
                                s.pending(),
                                Decision::PickOptions {
                                    purpose: Purpose::Vote,
                                    ..
                                }
                            ) || quiet(s)
                        });
                        let Decision::PickOptions {
                            player,
                            options,
                            min: 1,
                            max: 1,
                            ..
                        } = g.pending()
                        else {
                            panic!("missing vote")
                        };
                        assert_eq!(player, voter);
                        assert_eq!(options.len(), 3);
                        assert!(!options.contains(&mtg_engine::decision::Opt::Player(voter)));
                        let pick = options
                            .iter()
                            .position(|x| *x == mtg_engine::decision::Opt::Player(vote))
                            .unwrap();
                        act(&mut g, Action::PickOptions { picks: vec![pick] });
                    }
                    pass(&mut g);
                    for p in seats {
                        let votes = ballots.iter().filter(|&&v| v == p).count();
                        if p == A {
                            draw!(votes);
                            mill!(A, votes);
                            life!(A, 40);
                        } else {
                            life!(p, 40 - 2 * votes as i32);
                        }
                    }
                    damage!(foe, 2);
                    grave!(fly, rock);
                    damage!(bear, 0);
                }
            } else {
                draw_n!(1);
                health!(38);
                damage!(foe, 2);
            }
        }
        "Molten Psyche" => {
            let u = give!("Shock");
            draw_n!(1);
            assert!(!g.player(A).hand.contains(&u));
        }
        "Moonhold" => {
            let u = give!("Forest");
            let v = give!("Memnite");
            legal!(u);
            legal!(v);
            target_a!();
            assert!(!casting(&g, A, u) || !casting(&g, A, v));
        }
        "Multiple Choice" => {
            x!(3);
            cast0!();
            token!(1, 4, 4);
        }
        "Mycelic Ballad" => {
            cast0!();
            blood!(42);
            totals!(0, 1);
        }
        "Myrkul's Edict" => {
            cast0!();
            foes!(2);
        }
        "Mystic Reflection" => {
            hit!(foe);
            let u = give!("Memnite");
            play_a!(u);
            stats!(after!(u), 4, 4);
        }
        "Mythos of Illuna" => {
            hit!(foe);
            token!(1, 4, 4);
        }
        "Mythos of Snapdax" => {
            cast0!();
            assert!(units!(A) <= 2 && units!(B) <= 2);
        }
        "Nahiri's Lithoforming" => {
            x!(2);
            draw_n!(2);
            post!(5);
        }
        "Natural Balance" => {
            let start = g.clone();
            autosearch!();
            if four {
                for (p, from_library, sacrificed) in [
                    (A, 0, 4),
                    (B, 4, 0),
                    (PlayerId(2), 5, 0),
                    (PlayerId(3), 5, 0),
                ] {
                    let is_basic = |id| {
                        matches!(
                            g.obj(id).card.name.as_str(),
                            "Forest" | "Swamp" | "Island" | "Mountain" | "Plains"
                        )
                    };
                    let lands = g
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&id| g.obj(id).controller == p && is_basic(id))
                        .count();
                    assert_eq!(lands, 5);
                    assert_eq!(
                        start.player(p).library.len(),
                        g.player(p).library.len() + from_library
                    );
                    let lost = start
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&id| start.obj(id).controller == p && !g.battlefield.contains(&id))
                        .collect::<Vec<_>>();
                    assert_eq!(lost.len(), sacrificed);
                    for id in lost {
                        assert!(is_basic(id));
                        moved(&g, id, Graveyard);
                    }
                }
                totals!(2, 3);
            } else {
                assert_eq!(g.battlefield.len(), 15);
            }
        }
        "Nexus Mentality" => {
            buff!(bear);
            mode!(1);
            hit!(bear);
            plus_n!(bear, 0);
            draw!(1);
        }
        "Nightmare Unmaking" => {
            mode!(0);
            cast0!();
            lost!();
            exile!(bear, foe);
        }
        "Nissa's Judgment" => {
            split!([bear, bot], [foe]);
            plus_n!(bear, 1);
            grave!(foe);
        }
        "Nissa's Pilgrimage" => {
            autosearch!();
            draw!(1);
            deck!(23);
        }
        "Nissa's Revelation" => {
            topup!();
            draw_n!(4);
            blood!(44);
        }
        "Nocturnal Hunger" => {
            gift!();
            evoke!(foe);
            artifact_gift!("Food");
            unhurt!();
        }
        "Notorious Throng" => {
            check_shock!(Player(B));
            cast0!();
            token!(2, 1, 1, Flying);
        }
        "Noxious Assault" => {
            cast0!();
            stats!(bear, 4, 4);
            test_block!();
            poison!();
        }
        "Noxious Vapors" => {
            give!("Shock");
            give!("Shock");
            draw_n!(1);
        }
        "Of One Mind" => {
            draw_n!(2);
        }
        "Olórin's Searing Light" => {
            cast0!();
            exile!(foe);
        }
        "Orim's Chant" => {
            restriction!();
        }
        "Orzhov Charm" => {
            mode!(0);
            recall!(bear);
        }
        "Overload" => {
            evoke!(rock);
        }
        "Pale Moon" => {
            cast0!();
            let u = add_a!("Azorius Guildgate");
            pay_mana!(u);
            assert_eq!(g.player(A).pool.counts()[5], 1);
        }
        "Parting Gust" => {
            gift!();
            hit!(foe);
            exile!(foe);
            fish!();
        }
        "Pass the Torch" => {
            give!("Wind Drake");
            burn!(2);
        }
        "Peace Talks" => {
            extra!();
            let u = give!("Shock");
            legal!(u);
            cast0!();
            stop!(u);
        }
        "Peer Pressure" => {
            let u = add_b!("Runeclaw Bear");
            add_a!("Runeclaw Bear");
            submit!();
            type_choice(&mut g, "Bear");
            any!();
            own!(u, A);
        }
        "Peerless Recycling" => {
            recall!(corpse);
        }
        "Pestilent Haze" => {
            mode!(0);
            small!();
        }
        "Pick Your Poison" => {
            mode!(0);
            cast0!();
            grave!(rock);
        }
        "Piece It Together" => {
            draw_n!(1);
        }
        "Piercing Exhale" => {
            hot!();
        }
        "Plagiarize" => {
            let u = opponent!("Divination");
            mana(&mut g, db, B);
            end!();
            act(&mut g, Action::cast(u, vec![]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            target_b!();
            draw!(2);
            loot!(3);
        }
        "Planar Genesis" => {
            cast_selected!(top);
            assert!(g.obj(top).moved_to.is_some());
        }
        "Planar Overlay" => {
            cast0!();
            returned!(island);
            draw!(5);
        }
        "Plunderer's Prize" => {
            x!(1);
            cast0!();
            count_n!(A, "Memnite", 2);
        }
        "Plunge into Darkness" => {
            mode!(0);
            submit!();
            choose_n!(1);
            select!(bot);
            grave!(bot);
            blood!(43);
        }
        "Polymorphous Rush" => {
            launch!(bear);
            select!(foe);
            stats!(bear, 4, 4);
        }
        "Pool Resources" => {
            gift!();
            draw_n!(2);
            fish!();
        }
        "Portent of Calamity" => {
            x!(2);
            cast0!();
            deck!(23);
            post!(5);
        }
        "Pox" => {
            cast0!();
            blood!(26);
            health!(26);
            totals!(1, 2);
        }
        "Pox Plague" => {
            cast0!();
            blood!(20);
            health!(20);
        }
        "Primitive Justice" => {
            c.announced = vec![0, 0];
            evoke!(rock);
        }
        "Prisoner's Dilemma" => {
            cast0!();
            health!(32);
        }
        "Promise of Loyalty" => {
            cast0!();
            totals!(1, 1);
        }
        "Psychic Transfer" => {
            injury!();
            target_b!();
            blood!(40);
            health!(38);
        }
        "Pulling Teeth" => {
            topup!();
            target_b!();
            loot!(0);
        }
        "Pure Intentions" => {
            let u = give!("Wind Drake");
            let j = opponent!("Mind Rot");
            mana(&mut g, db, B);
            end!();
            act(&mut g, Action::cast(j, vec![Player(A)]));
            advance(&mut g, None, |s| s.pending().player() == Some(A));
            cast0!();
            returned!(move_id!(u));
        }
        "Rally the Horde" => {
            cast0!();
            exile!(top);
            assert!(!tokens(&g, A).is_empty());
        }
        "Rapid Fire" => {
            hit!(bear);
            key!(bear, FirstStrike);
        }
        "Ray of Command" => {
            hasty!();
        }
        "Razor Barrier" => {
            hit!(bear);
            protect!(bear);
        }
        "Reflect Damage" => {
            check_source!();
        }
        "Refraction Trap" => {
            attack_b!();
            submit!(Object(fly));
            pick_source!(foe);
            ready!();
            grave!(fly);
            blood!(39);
        }
        "Reign of Chaos" => {
            mode!(1);
            hit!(island, fly);
            grave!(island, fly);
        }
        "Reins of Power" => {
            swapped!();
            key!(foe, Haste);
            end!();
            own!(bear, A);
        }
        "Relentless Pursuit" => {
            cast_selected!(top);
            draw!(1);
            deck!(21);
        }
        "Remorseless Punishment" => {
            target_b!();
            health!(30);
        }
        "Render Silent" => {
            counter!();
        }
        "Requiting Hex" => {
            c.optional_costs = vec![0];
            c.cost_picks = vec![vec![bear]];
            evoke!(rock);
            blood!(42);
        }
        "Restoration Magic" => {
            mode!(0);
            hit!(bear);
            stats!(bear, 2, 2, Indestructible, Hexproof);
        }
        "Retribution" => {
            targeted!(foe, fly);
            foes!(2);
        }
        "Revival Experiment" => {
            cast_selected!(corpse);
            return_a!();
            blood!(37);
        }
        "Reweave" => {
            evoke!(foe);
            foes!(3);
        }
        "Ribald Shanty" => {
            hit!(foe);
            damage!(foe, 2);
        }
        "Right of Vengeance" => {
            after_attack!();
            grave!(foe);
            token!(1, 2, 1, Haste);
        }
        "Rise from the Wreck" => {
            split!([corpse], [], [], []);
            returned!(corpse);
        }
        "Ritual of Hope" => {
            cast0!();
            stats!(bear, 3, 3);
            stats!(bot, 2, 2);
        }
        "Rogues' Gallery" => {
            split!([], [], [corpse], [], []);
            returned!(corpse);
        }
        "Ruinous Waterbending" => {
            small!();
        }
        "Rules of Acquisition" => {
            mode!(0);
            hit!(foe);
            own!(foe, A);
        }
        "Rush of Dread" => {
            mode!(0);
            target_b!();
            foes!(1);
        }
        "Ruthless Instincts" => {
            enemy!(foe);
            mode!(0);
            hit!(bear);
            key!(bear, Reach);
            key!(bear, Deathtouch);
        }
        "Sakashima's Will" => {
            mode!(0);
            submit!(Player(B));
            select!(foe);
            own!(foe, A);
        }
        "Sandman's Quicksand" => {
            small!();
        }
        "Saw in Half" => {
            hit!(foe);
            grave!(foe);
            let a = tokens(&g, B);
            assert_eq!(a.len(), 2);
            stats!(a[0], 2, 2);
        }
        "Scaled Destruction" => {
            mode!(0);
            cast0!();
            grave!(bear, bot, fly, rock);
            board!(foe);
        }
        "Scars of the Veteran" => {
            hit!(bear);
            shock_it!(bear);
            board!(bear);
            damage!(bear, 0);
        }
        "Scorching Lava" => {
            evoke!(fly);
        }
        "Sculpted Sunburst" => {
            cast_selected!(bear);
            board!(bear);
            exile!(foe, bot);
        }
        "Season of Gathering" => {
            mode!(0);
            cast_selected!(bear);
            plus_n!(bear, 1);
            key!(bear, Trample);
        }
        "Season of Weaving" => {
            mode!(0);
            draw_n!(1);
        }
        "Season of the Burrow" => {
            mode!(0);
            cast0!();
            token!(1, 1, 1);
        }
        "Secret of Bloodbending" => {
            target_b!();
            end!();
            ready_combat!();
            assert!(g.controls_player(A, B));
            any!();
        }
        "See Double" => {
            mode!(1);
            hit!(foe);
            token!(1, 4, 4);
        }
        "Selective Adaptation" => {
            let t = wind!();
            cast_selected!(t);
            unit!(3);
            deck!(19);
        }
        "Semester's End" => {
            targeted!(bot, bear);
            exile!(bot, bear);
            end!();
            unit!(2);
        }
        "Set Phasers to . . ." => {
            enemy!(foe);
            mode!(0);
            hit!(fly);
            tapped!(fly);
            amount!(fly, 1);
        }
        "Setessan Tactics" => {
            hit!(bear);
            stats!(bear, 3, 3);
            activate(&mut g, bear, &[Object(fly)]);
            grave!(fly);
            damage!(bear, 2);
        }
        "Sewers of Estark" => {
            test_block!();
            hit!(foe);
            ready!();
            board!(bear);
            damage!(foe, 0);
        }
        "Shaman's Trance" => {
            let t = put_card!(B, "Think Twice", Graveyard);
            extra!();
            stop!(t);
            cast0!();
            legal!(t);
        }
        "Shard Convergence" => {
            autosearch!();
            draw!(1);
        }
        "Shatter Assumptions" => {
            let t = opponent!("Memnite");
            mode!(0);
            target_b!();
            grave!(t);
        }
        "Shifting Grift" => {
            pay!(0);
            exchange!(bear, foe);
        }
        "Shining Shoal" => {
            x!(2);
            attack_b!();
            submit!(Object(fly));
            pick_source!(foe);
            ready!();
            grave!(fly);
            blood!(38);
        }
        "Sift Through Sands" => {
            draw_n!(1);
            deck!(23);
            post!(4);
        }
        "Signature Slam" => {
            hit!(bear, foe);
            plus_n!(bear, 1);
            damage!(foe, 3);
        }
        "Silhouette" => {
            switch_target!();
            hit!(bear);
            board!(bear);
            damage!(bear, 0);
        }
        "Silumgar's Scorn" => {
            counter!();
        }
        "Singularity Rupture" => {
            c.targets = vec![vec![Player(A), Player(B)]];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            any!();
            lost!();
            mill_b!(12);
        }
        "Sivvi's Valor" => {
            hit!(bear);
            shock_it!(bear);
            board!(bear);
            blood!(38);
        }
        "Six-Sided Die" => {
            hit!(foe);
            assert!(g.obj(foe).moved_to.is_some() || pt(&g, foe).1 < 4 || g.obj(foe).damage == 3);
        }
        "Skullcrack" => {
            burn!(3);
        }
        "Sleight of Mind" => {
            flip_text!();
        }
        "Snowborn Simulacra" => {
            x!(2);
            targeted!(foe, fly);
            draw!(2);
        }
        "Song of Inspiration" => {
            hit!(corpse);
            returned!(corpse);
        }
        "Song of Seasons" => {
            other_color!();
            cast0!();
            draw!(1);
            deck!(23);
            post!(4);
        }
        "Soul Burn" => {
            x!(2);
            burn!(2);
        }
        "Soul Servitude" => {
            sacrifice!();
        }
        "Soulfire Eruption" => {
            topup!();
            burn!(4);
        }
        "Special Move" => {
            enemy!(foe);
            block!(bear, foe);
            both!();
            hit!(rock, bear);
            grave!(rock);
            plus_n!(bear, 2);
        }
        "Spellchain Scatter" => {
            extra!();
            cast0!();
            check_shock!(Player(B));
            draw!(1);
            compare!(g.player(A).hand[0], "Shock");
        }
        "Sphinx's Decree" => {
            threat!();
        }
        "Spirit Water Revival" => {
            draw_n!(2);
        }
        "Spy Network" => {
            submit!(Player(B));
            advance(&mut g, None, |s| {
                matches!(s.pending(), Decision::Arrange { .. }) || quiet(s)
            });
            let Decision::Arrange { mut cards, .. } = g.pending() else {
                panic!("order")
            };
            cards.reverse();
            act(&mut g, Action::Arrange { piles: vec![cards] });
            any!();
            assert_ne!(top, last!(A));
        }
        "Starfall Invocation" => {
            cast0!();
            lost!();
        }
        "Starnheim Unleashed" => {
            cast0!();
            token!(1, 4, 4, Flying, Vigilance);
        }
        "Static Discharge" => {
            burn!(3);
        }
        "Struggle for Sanity" => {
            target_b!();
            loot!(1);
            zone_n!(B, graveyard, 2);
        }
        "Stunning Reversal" => {
            g.dev(DevOp::Life { player: A, life: 2 }).unwrap();
            cast0!();
            check_shock!(Player(A));
            blood!(1);
            draw!(7);
        }
        "Summary Dismissal" => {
            let t = from_b!("Runeclaw Bear");
            cast0!();
            exile!(t);
        }
        "Summoning Trap" => {
            let t = topup!();
            cast_selected!(t);
            raise!(t, A);
        }
        "Sundering Stroke" => {
            burn!(7);
        }
        "Sunset Revelry" => {
            cast0!();
            draw!(1);
            token!(2, 1, 1);
        }
        "Surge of Acclaim" => {
            mode!(1);
            draw_n!(1);
        }
        "Surgical Extraction" => {
            c.phyrexian_life = 1;
            let t = opponent!("Runeclaw Bear");
            launch!(dead);
            searched!();
            exile!(dead, t);
            blood!(38);
        }
        "Surgical Precision" => {
            mode!(0);
            evoke!(foe);
            blood!(41);
        }
        "Survivors' Bond" => {
            mode!(1);
            recall!(corpse);
        }
        "Suspend Aggression" => {
            hit!(foe);
            exile!(foe, top);
        }
        "Swift Silence" => {
            counter_op!();
            draw!(1);
        }
        "Swine Rebellion" => {
            two_boars!();
            draw_n!(1);
            unit!(3);
        }
        "Sword-Point Diplomacy" => {
            cast0!();
            deck!(22);
            draw!(3);
        }
        "Tainted Pact" => {
            cast0!();
            deck!(24);
            draw!(1);
        }
        "Tandem Takedown" => {
            hit!(bear, foe);
            stats!(bear, 3, 2);
            damage!(foe, 3);
        }
        "Tasteful Offering" => {
            cast0!();
            tkn!(A, 1);
            assert!(subtype(&g, tokens(&g, A)[0], "Food"));
        }
        "Taunt" => {
            target_b!();
            end!();
            ready_combat!();
            assert!(g
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            any!();
        }
        "Tawnos Endures" => {
            ban!(foe);
        }
        "Teachings of the Archaics" => {
            draw_n!(2);
        }
        "Teferi's Contingency" => {
            counter!();
        }
        "Teferi's Protection" => {
            cast0!();
            phase!(bear);
            phase!(land);
        }
        "Teferi's Reproach" => {
            target_b!();
            let u = give!("Shock");
            assert!(!g.legal_actions_of_card(A,u).iter().any(|a|matches!(a,Action::Cast{choices,..} if choices.targets.contains(&vec![Player(B)]))));
        }
        "Telekinesis" => {
            hit!(foe);
            tapped!(foe);
            end!();
            tapped!(foe);
        }
        "Tempt with Bunnies" => {
            cast0!();
            dice!(1, 2);
            assert_eq!(tokens(&g, A).len(), g.player(A).hand.len());
        }
        "Tempt with Discovery" => {
            autosearch!();
            assert!(g.player(A).library.len() < 25);
        }
        "Tempt with Glory" => {
            cast0!();
            assert!(plus(&g, bear) > 0);
            assert_eq!(plus(&g, bear), plus(&g, bot));
        }
        "Tempt with Reflections" => {
            hit!(bear);
            dice!(1, 2);
        }
        "Tempt with Vengeance" => {
            x!(2);
            cast0!();
            assert!([2, 4].contains(&tokens(&g, A).len()));
            for k in tokens(&g, A) {
                stats!(k, 1, 1, Haste)
            }
        }
        "Territorial Strike" => {
            evoke!(foe);
        }
        "Tezzeret's Reckoning" => {
            cast0!();
            deck!(22);
            zone_n!(A, exile, 3);
        }
        "The Last Agni Kai" => {
            both_die!();
        }
        "The Wedding of River Song" => {
            target_b!();
            draw!(2);
        }
        "Thermal Flux" => {
            mode!(0);
            hit!(bear);
            end!();
            draw!(1);
        }
        "Thieves' Auction" => {
            cast0!();
            took!(bear);
            took!(foe);
            assert!(g.battlefield.iter().all(|&i| g.obj(i).tapped));
        }
        "Thunder Magic" => {
            mode!(0);
            evoke!(fly);
        }
        "Thunderwave" => {
            cast0!();
            damage!(foe, 3);
            grave!(fly, rock);
        }
        "Tifa's Limit Break" => {
            mode!(0);
            hit!(bear);
            stats!(bear, 4, 4);
        }
        "Time Sidewalk" => {
            extra_turn!();
        }
        "To the Slaughter" => {
            sacrifice!();
        }
        "Torment of Hailfire" => {
            x!(2);
            cast0!();
            health!(34);
        }
        "Torment of Venom" => {
            hit!(foe);
            stats!(foe, 1, 1);
        }
        "Torrent of Lava" => {
            x!(2);
            cast0!();
            grave!(bear, bot, rock);
            board!(fly);
            damage!(foe, 2);
        }
        "Toxic Stench" => {
            hit!(foe);
            stats!(foe, 3, 3);
        }
        "Tragic Arrogance" => {
            cast0!();
            assert!(units!(B) < 3);
            board!(rock);
        }
        "Transmute Artifact" => {
            autosearch!();
            grave!(bot);
            count_n!(A, "Memnite", 1);
        }
        "Trap the Trespassers" => {
            if four {
                let initial = g.clone();
                for ballots in [[foe, foe, foe, foe], [foe, fly, foe, foe]] {
                    g = initial.clone();
                    submit!();
                    for (voter, vote) in [A, B, PlayerId(2), PlayerId(3)].into_iter().zip(ballots) {
                        advance(&mut g, None, |s| {
                            matches!(
                                s.pending(),
                                Decision::PickCards {
                                    purpose: Purpose::Vote,
                                    ..
                                }
                            ) || quiet(s)
                        });
                        let Decision::PickCards {
                            player,
                            options,
                            min: 1,
                            max: 1,
                            ..
                        } = g.pending()
                        else {
                            panic!("missing vote")
                        };
                        assert_eq!(player, voter);
                        assert_eq!(options.len(), 3);
                        assert!([foe, fly, rock].iter().all(|id| options.contains(id)));
                        act(&mut g, Action::PickCards { cards: vec![vote] });
                    }
                    pass(&mut g);
                    for id in [foe, fly, rock, bear, bot] {
                        let votes = ballots.iter().filter(|&&v| v == id).count() as i32;
                        assert_eq!(g.obj(id).tapped, votes > 0);
                        assert_eq!(
                            g.obj(id)
                                .counters
                                .get(&CounterKind::Named("STUN".into()))
                                .copied()
                                .unwrap_or(0),
                            votes
                        );
                    }
                }
            } else {
                cast0!();
                let t = [foe, fly, rock];
                assert_eq!(
                    t.iter()
                        .map(|&i| g.obj(i).counters.values().sum::<i32>())
                        .sum::<i32>(),
                    2
                );
            }
        }
        "Trash the Town" => {
            pay!(0, 1);
            hit!(bear, bear);
            stats!(bear, 4, 4, Trample);
        }
        "Traverse the Ulvenwald" => {
            search_one!();
        }
        "Truth or Tale" => {
            submit!();
            pile!(2);
            draw!(1);
            deck!(24);
        }
        "Turn the Tables" => {
            enemy!(foe);
            hit!(foe);
            ready!();
            unhurt!();
            grave!(foe);
        }
        "Twist Allegiance" => {
            swapped!();
            key!(bear, Haste);
            end!();
            own!(foe, B);
        }
        "Ultimate Magic: Meteor" => {
            cast0!();
            lost!();
        }
        "Undercity Plunder" => {
            target_b!();
            assert!(g.player(B).hand.len() <= 1);
            grave!(peer);
        }
        "Undergrowth" => {
            fog!();
        }
        "Unexpected Conversion" => {
            draw_n!(2);
        }
        "Unexplained Absence" => {
            hit!(foe);
            exile!(foe);
        }
        "Unlawful Entry" => {
            hit!(bear);
            stats!(bear, 3, 2, Flying);
        }
        "Urgent Necropsy" => {
            split!([rock], [], [], []);
            grave!(rock);
        }
        "Urza's Rage" => {
            burn!(3);
        }
        "Valley Rally" => {
            gift!();
            hit!(bear);
            stats!(bear, 4, 2, FirstStrike);
            artifact_gift!("Food");
        }
        "Variable Solutions" => {
            x!(2);
            cast0!();
            foes!(2);
        }
        "Veil of Summer" => {
            let u = from_b!("Wind Drake");
            cast0!();
            draw!(1);
        }
        "Venomous Breath" => {
            atk!(bear);
            hit!(bear);
            block!(foe, bear);
            ready!();
            grave!(foe);
        }
        "Verdant Mastery" => {
            let initial = g.clone();
            for alternate in [false, true] {
                g = initial.clone();
                if alternate {
                    c.alt = Some(mtg_engine::decision::AltCast::Static(0));
                }
                autosearch!();
                deck!(21);
                draw!(if alternate { 1 } else { 2 });
                let added = |controller| {
                    g.battlefield
                        .iter()
                        .filter(|&&id| {
                            let o = g.obj(id);
                            !initial.battlefield.contains(&id)
                                && o.owner == A
                                && o.controller == controller
                                && o.tapped
                        })
                        .count()
                };
                assert_eq!(added(A), 2);
                assert_eq!(
                    g.opponents(A).into_iter().map(added).sum::<usize>(),
                    usize::from(alternate)
                );
            }
        }
        "Vesuvan Mist" => {
            recall!(foe);
        }
        "Vigorous Charge" => {
            hit!(bear);
            key!(bear, Trample);
        }
        "Vincent's Limit Break" => {
            mode!(0);
            hit!(bear);
            stats!(bear, 3, 2);
            shock_it!(bear);
            tapped!(after!(bear));
        }
        "Vines of Vastwood" => {
            c.kicked = true;
            extra!();
            hit!(bear);
            stats!(bear, 6, 6);
        }
        "Virulent Wound" => {
            hit!(rock);
            grave!(rock);
            poison!();
        }
        "Vision Charm" => {
            mode!(0);
            target_b!();
            mill_b!(4);
        }
        "Voltage Surge" => {
            evoke!(fly);
        }
        "Vona's Hunger" => {
            cast0!();
            assert!((1..=2).contains(&units!(B)));
        }
        "Vraska's Final Mercy" => {
            mode!(0);
            evoke!(foe);
            blood!(38);
        }
        "Vulcan Mind-Meld" => {
            target_b!();
            mill!(A, 1);
            mill_b!(2);
            exile!(top);
        }
        "Warp World" => {
            cast0!();
            took!(bear);
            took!(foe);
            took!(land);
            assert!(!g.battlefield.is_empty());
        }
        "Wear Down" => {
            evoke!(rock);
        }
        "Weave the Nightmare" => {
            mode!(1);
            evoke!(foe);
        }
        "Welcome the Darkness" => {
            x!(3);
            draw_n!(3);
            token!(1, 3, 3, Flying);
            blood!(3);
        }
        "Wheel of Potential" => {
            cast0!();
            gained!(A, 3);
        }
        "Whims of the Fates" => {
            let n = g.battlefield.len();
            submit!();
            take_n!(1);
            take_n!(1);
            take_n!(1);
            take_n!(1);
            any!();
            assert!(g.battlefield.len() <= n - 2);
        }
        "Whirlpool Whelm" => {
            recall!(foe);
        }
        "Whirlwind Technique" => {
            resolve!(Player(A), Object(foe));
            draw!(1);
            exile!(foe);
        }
        "Wicked Slumber" => {
            let k = it!("Island");
            limited!(land, k);
            targeted!(foe, fly);
            all_tapped!([foe, fly, bear, bot]);
        }
        "Wild Shape" => {
            mode!(0);
            hit!(bear);
            stats!(bear, 1, 3, Hexproof);
        }
        "Wildfire Howl" => {
            split!([]);
            grave!(fly, bear);
        }
        "Will of the Abzan" => {
            mode!(0);
            target_b!();
            grave!(foe);
            health!(37);
        }
        "Will of the All-Hunter" => {
            let t = clone_spell!();
            active!(t);
            grave!(t);
            draw!(2);
            hit!(bear);
            stats!(bear, 4, 4);
        }
        "Will of the Jeskai" => {
            mode!(1);
            cast0!();
            legal!(bolt);
        }
        "Winds of Abandon" => {
            ban!(foe);
        }
        "Winds of Change" => {
            let u = give!("Shock");
            cast0!();
            took!(peer);
            took!(u);
            loot!(2);
            draw!(1);
        }
        "Winds of Qal Sisma" => {
            fog!();
        }
        "Worldfire" => {
            reset_year!();
            blood!(1);
            health!(1);
        }
        "Worldpurge" => {
            cast0!();
            lost!();
            took!(bear);
            took!(island);
        }
        "Yawgmoth's Testament" => {
            let k = put_card!(A, "Memnite", Exile);
            stop!(k);
            cast0!();
            legal!(k);
            press!(k);
            stats!(after!(k), 1, 1);
        }
        "You Look Upon the Tarrasque" => {
            mode!(1);
            hit!(bear);
            stats!(bear, 7, 7, Indestructible);
        }
        "You've Been Caught Stealing" => {
            mode!(1);
            check_shock!(Player(B));
            cast0!();
            tkn!(A, 1);
        }
        "Yuna's Decision" => {
            mode!(1);
            recall!(corpse);
        }
        _ => panic!("missing spell {n}"),
    }
    assert!(quiet(&g));
}
