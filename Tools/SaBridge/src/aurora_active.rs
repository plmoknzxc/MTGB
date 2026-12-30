use super::*;
use mtg_engine::{card::Keyword, DevOp, Zone};
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a).unwrap();
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::ChooseColor,
                ..
            } => Action::PickOptions { picks: vec![3] },
            Decision::Arrange {
                purpose: Purpose::Surveil,
                cards,
                ..
            } => Action::Arrange {
                piles: vec![vec![], cards],
            },
            Decision::PickTargets {
                purpose: Purpose::Proliferate,
                options,
                ..
            } => Action::PickTargets { targets: options },
            Decision::PickNumber { max, .. } => Action::PickNumber { n: max },
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::yes(true),
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.cast_window().is_none()
        && g.stack.is_empty()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn move_to(g: &mut Game, card: ObjectId, zone: Zone) {
    g.dev(DevOp::Move {
        card,
        zone,
        bottom: false,
    })
    .unwrap();
    g.refresh()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn field(g: &Game, n: &str, p: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).controller == p && g.obj(c).card.name == n)
        .expect(n)
}
fn act(g: &mut Game, id: ObjectId, j: usize, target: Option<Target>) {
    let aa = g.legal_actions_of_card(A, id);
    let a=aa.iter().find(|a|matches!(a,Action::Activate{index,choices,..}if *index==j && target.map_or(true, |t|choices.targets.iter().flatten().any(|&v|v==t)))).unwrap_or_else(||panic!("{aa:?}")).clone();
    submit(g, a);
    advance(g, quiet);
}
fn can(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. }))
}
fn add(g: &mut Game, db: &mut mtg_engine::CardDb, n: &str) -> ObjectId {
    g.create_card(A, db.get(n).unwrap(), Zone::Hand)
}
fn cast(g: &mut Game, id: ObjectId) {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. }))
        .unwrap();
    submit(g, a);
    advance(g, quiet)
}
fn enemy_turn(g: &mut Game) {
    advance(g, |s| {
        s.active == B && s.step == Step::Main1 && s.pending().player() == Some(A) && quiet(s)
    })
}
fn own_turn(g: &mut Game) {
    enemy_turn(g);
    advance(g, |s| {
        s.active == A && s.step == Step::Main1 && s.pending().player() == Some(A) && quiet(s)
    })
}
fn contains(g: &Game, zone: &[ObjectId], name: &str) -> bool {
    zone.iter().any(|&i| g.obj(i).card.name == name)
}
fn counters(g: &Game, id: ObjectId) -> i32 {
    g.obj(id).counters.values().sum()
}
fn have(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { .. }))
}
fn targeted(g: &Game, id: ObjectId, t: ObjectId) -> bool {
    g.legal_actions_of_card(A,id).iter().any(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&a|a==Target::Object(t))))
}
fn enter(g: &mut Game, db: &mut mtg_engine::CardDb, n: &str) -> ObjectId {
    let id = g.create_card(A, db.get(n).unwrap(), Zone::Battlefield);
    g.refresh();
    id
}
fn attack(g: &mut Game, who: PlayerId, id: ObjectId) {
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(if who == A { B } else { A }))],
        },
    );
    advance(g, quiet);
}
fn only_token(g: &Game, kind: &str, power: i32, toughness: i32) -> ObjectId {
    let tokens: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).token && g.obj(id).controller == A)
        .collect();
    assert_eq!(tokens.len(), 1, "{kind}");
    let id = tokens[0];
    assert!(g.characteristics(id).types.has_subtype(kind));
    assert_eq!(stats(g, id), (power, toughness));
    id
}

pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let n = r["name"].as_str().unwrap();
    let h = g.player(A).hand[0];
    if matches!(
        n,
        "Abandoned Campground"
            | "Etched Cornfield"
            | "Lakeside Shack"
            | "Murky Sewer"
            | "Raucous Carnival"
    ) {
        let cols = match n {
            "Abandoned Campground" => [0, 1],
            "Etched Cornfield" => [0, 4],
            "Lakeside Shack" => [1, 4],
            "Murky Sewer" => [1, 2],
            _ => [0, 3],
        };
        for p in [A, B] {
            for life in [13, 14] {
                let mut t = g.clone();
                t.dev(DevOp::Life { player: p, life }).unwrap();
                t.refresh();
                submit(
                    &mut t,
                    Action::PlayLand {
                        card: h,
                        back: false,
                    },
                );
                advance(&mut t, quiet);
                let l = field(&t, n, A);
                assert_eq!(t.obj(l).tapped, life == 14);
                let aa = t.legal_mana_actions(A, &|x| x == l);
                if life == 14 {
                    assert!(aa.is_empty());
                    continue;
                }
                let mut got = std::collections::BTreeSet::new();
                for a in aa {
                    let mut k = t.clone();
                    submit(&mut k, a);
                    assert!(k.obj(l).tapped);
                    assert_eq!(k.player(A).pool.total(), 1);
                    got.insert(
                        k.player(A)
                            .pool
                            .counts()
                            .iter()
                            .position(|&v| v == 1)
                            .unwrap(),
                    );
                }
                assert_eq!(got, cols.into_iter().collect());
            }
        }
        return;
    }
    for _ in 0..2 {
        for land in ["Forest", "Plains", "Swamp", "Island", "Mountain"] {
            enter(&mut g, db, land);
        }
    }
    let bear = field(&g, "Runeclaw Bear", A);
    let foe = field(&g, "Rumbling Baloth", B);
    let m = field(&g, "Memnite", A);
    let drake = field(&g, "Wind Drake", B);
    let target = |id| Some(Target::Object(id));
    if n == "Sunblade Samurai" {
        let life = g.player(A).life;
        act(&mut g, h, 0, None);
        assert_eq!(g.player(A).life, life + 2);
        assert!(contains(&g, &g.player(A).graveyard, n));
        assert!(contains(&g, &g.player(A).hand, "Plains"));
        return;
    }
    if n == "Fleshless Gladiator" || n == "Pilgrim of the Ages" {
        move_to(&mut g, h, Zone::Graveyard);
        let c = *g
            .player(A)
            .graveyard
            .iter()
            .find(|&&x| g.obj(x).card.name == n)
            .unwrap();
        if n == "Pilgrim of the Ages" {
            act(&mut g, c, 0, None);
            assert!(contains(&g, &g.player(A).hand, n));
            let pilgrim = g.player(A).hand[0];
            let before = g.player(A).library.len();
            submit(&mut g, Action::cast(pilgrim, vec![]));
            advance(&mut g, |s| {
                matches!(
                    s.pending(),
                    Decision::PickCards {
                        purpose: Purpose::Search,
                        ..
                    }
                )
            });
            let Decision::PickCards {
                options,
                min: 0,
                max: 1,
                ..
            } = g.pending()
            else {
                panic!("expected optional Plains search");
            };
            assert!(!options.is_empty());
            assert!(options.iter().all(|&id| g.obj(id).card.name == "Plains"));
            let forest = *g
                .player(A)
                .library
                .iter()
                .find(|&&id| g.obj(id).card.name == "Forest")
                .unwrap();
            assert!(g
                .clone()
                .submit(
                    A,
                    Action::PickCards {
                        cards: vec![forest]
                    }
                )
                .is_err());
            let events = g
                .submit(
                    A,
                    Action::PickCards {
                        cards: vec![options[0]],
                    },
                )
                .unwrap();
            assert!(events.iter().any(|event|matches!(event,mtg_engine::Event::Revealed { player: A, cards } if cards == &vec![options[0]])));
            advance(&mut g, quiet);
            assert_eq!(g.player(A).library.len(), before - 1);
            assert_eq!(g.obj(g.player(A).hand[0]).moved_from, Some(options[0]));
            return;
        }
        for j in 1..=3 {
            assert!(!have(&g, c));
            g.dev(DevOp::PlayerCounters {
                player: B,
                kind: mtg_engine::card::CounterKind::Named("POISON".into()),
                delta: 1,
            })
            .unwrap();
            g.refresh();
            assert_eq!(have(&g, c), j == 3);
        }
        act(&mut g, c, 0, None);
        assert!(g.obj(field(&g, n, A)).tapped);
        assert_eq!(g.player(A).life, 39);
        return;
    }
    if n == "Nemesis Phoenix" {
        let mut setup = r["fixture"].clone();
        let third = setup["players"][1].clone();
        setup["players"].as_array_mut().unwrap().push(third);
        let mut t =
            mtg_engine::scenario::build(db, &serde_json::from_value(setup).unwrap()).unwrap();
        let card = t.player(A).hand[0];
        move_to(&mut t, card, Zone::Graveyard);
        let phoenix = *t
            .player(A)
            .graveyard
            .iter()
            .find(|&&x| t.obj(x).card.name == n)
            .unwrap();
        let one = field(&t, "Runeclaw Bear", A);
        let two = field(&t, "Memnite", A);
        assert!(!have(&t, phoenix));
        advance(&mut t, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        for defender in [B, PlayerId(2)] {
            let mut k = t.clone();
            submit(
                &mut k,
                Action::DeclareAttackers {
                    attackers: vec![(one, Target::Player(B)), (two, Target::Player(defender))],
                },
            );
            advance(&mut k, quiet);
            assert_eq!(have(&k, phoenix), defender != B);
            if defender != B {
                act(&mut k, phoenix, 0, None);
                let x = field(&k, n, A);
                assert!(k.obj(x).tapped);
                advance(&mut k, |s| s.step == Step::Main2 && quiet(s));
                assert_eq!(k.player(B).life + k.player(defender).life, 73);
            }
        }
        return;
    }
    if n == "Nettling Curse" {
        submit(&mut g, Action::cast(h, vec![Target::Object(bear)]));
        advance(&mut g, quiet);
        let id = field(&g, n, A);
        assert_eq!(g.obj(id).attached_to, Some(bear));
        let mut block = g.clone();
        enemy_turn(&mut block);
        attack(&mut block, B, foe);
        advance(&mut block, |s| {
            matches!(s.pending(), Decision::DeclareBlockers { .. })
        });
        submit(
            &mut block,
            Action::DeclareBlockers {
                blocks: vec![(bear, foe)],
            },
        );
        advance(&mut block, quiet);
        assert_eq!(block.player(A).life, 37);
        act(&mut g, id, 0, None);
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        assert!(g
            .clone()
            .submit(A, Action::DeclareAttackers { attackers: vec![] })
            .is_err());
        submit(
            &mut g,
            Action::DeclareAttackers {
                attackers: vec![(bear, Target::Player(B))],
            },
        );
        advance(&mut g, quiet);
        assert_eq!(g.player(A).life, 37);
        return;
    }
    if matches!(n, "Stone-Giant of High Pass" | "Underfoot Underdogs") {
        // Cast normally so both the entry trigger and the following turn use real timing.
        cast(&mut g, h);
        if n == "Underfoot Underdogs" {
            let goblin = only_token(&g, "Goblin", 1, 1);
            assert!(g.chars(goblin).colors.contains(&mtg_engine::mana::Color::R));
        } else {
            let stone = only_token(&g, "Wall", 3, 1);
            assert_eq!(g.obj(stone).card.name, "Stone Boulder");
            assert!(kw(&g, stone, Keyword::Defender));
        }
        own_turn(&mut g);
    } else if n == "Elixir" {
        cast(&mut g, h);
        assert!(g.obj(field(&g, n, A)).tapped);
        own_turn(&mut g);
    } else {
        move_to(&mut g, h, Zone::Battlefield);
    }
    let id = field(&g, n, A);
    if !matches!(
        n,
        "Stone-Giant of High Pass" | "Underfoot Underdogs" | "Elixir"
    ) {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).controlled_since = 0;
    }
    g.refresh();
    let size = g.player(A).hand.len();
    let deck = g.player(A).library.len();
    let grave = g.player(A).graveyard.len();
    let cc = |s: &Game| s.player(A).hand.len();
    let hit = |s: &mut Game, t| act(s, id, 0, target(t));
    let go = |s: &mut Game| act(s, id, 0, None);
    match n {
        "Black Mana Battery" | "White Mana Battery" | "Green Mana Battery" | "Red Mana Battery"
        | "Kyren Toy" => {
            let col = match n {
                "Black Mana Battery" => 2,
                "Green Mana Battery" => 4,
                "Red Mana Battery" => 3,
                "White Mana Battery" => 0,
                _ => 5,
            };
            for j in 1..=2 {
                go(&mut g);
                assert_eq!(counters(&g, id), j);
                assert!(g.obj(id).tapped);
                own_turn(&mut g);
            }
            let a = g
                .legal_mana_actions(A, &|x| x == id)
                .into_iter()
                .next()
                .unwrap();
            for x in 0..=3 {
                let mut k = g.clone();
                submit(&mut k, a.clone());
                assert!(matches!(
                    k.pending(),
                    Decision::PickNumber { min: 0, max: 2, .. }
                ));
                let res = k.submit(A, Action::PickNumber { n: x });
                if x == 3 {
                    assert!(res.is_err());
                    continue;
                }
                res.unwrap();
                let mut pool = [0; 6];
                pool[col] = 1 + x as u32;
                assert_eq!(k.player(A).pool.counts(), pool);
                assert!(k.obj(id).tapped);
                assert_eq!(counters(&k, id), 2 - x);
            }
        }
        "Bloodtracker" => {
            for i in 1..=2 {
                go(&mut g);
                assert_eq!(g.player(A).life, 40 - 2 * i);
                assert_eq!(counters(&g, id), i);
            }
            let bounce = add(&mut g, db, "Unsummon");
            submit(&mut g, Action::cast(bounce, vec![Target::Object(id)]));
            advance(&mut g, quiet);
            assert_eq!(cc(&g), size + 3);
            assert!(contains(&g, &g.player(A).hand, n));
        }
        "Dimir Guildmage" => {
            act(&mut g, id, 0, Some(Target::Player(A)));
            assert_eq!(cc(&g), size + 1);
            act(&mut g, id, 1, Some(Target::Player(B)));
            assert_eq!(g.player(B).hand.len(), 1);
            enemy_turn(&mut g);
            assert!(!have(&g, id));
        }
        "Bonder's Ornament" => {
            go(&mut g);
            assert_eq!(cc(&g), size + 1);
            assert_eq!(g.player(B).hand.len(), 2);
            own_turn(&mut g);
            g.create_card(B, db.get(n).unwrap(), Zone::Battlefield);
            g.refresh();
            let b = g.player(B).hand.len();
            go(&mut g);
            assert_eq!(g.player(B).hand.len(), b + 1);
        }
        "Sinister Monolith" | "Vexing Bauble" | "Heirloom Epic" => {
            go(&mut g);
            assert_eq!(cc(&g) - size, if n == "Sinister Monolith" { 2 } else { 1 });
            if n == "Heirloom Epic" {
                assert!(g.obj(id).tapped)
            } else {
                assert!(contains(&g, &g.player(A).graveyard, n));
            }
            assert_eq!(
                g.player(A).life,
                if n == "Sinister Monolith" { 38 } else { 40 }
            );
        }
        "Fetid Gargantua" => {
            go(&mut g);
            assert_eq!(cc(&g), size + 2);
            assert_eq!(g.player(A).life, 38);
            assert_eq!(stats(&g, id), (6, 6));
            go(&mut g);
            assert_eq!(counters(&g, id), 2);
            assert_eq!(cc(&g), size + 2);
        }
        "Break Through the Line"
        | "Eardrum Rattler"
        | "Underfoot Underdogs"
        | "Marchesa's Smuggler"
        | "Assassin Den"
        | "Joven's Tools" => {
            let haste = matches!(n, "Break Through the Line" | "Marchesa's Smuggler");
            assert!(g.can_block(foe, bear));
            if matches!(
                n,
                "Break Through the Line" | "Eardrum Rattler" | "Underfoot Underdogs"
            ) {
                assert!(!targeted(&g, id, foe));
            }
            hit(&mut g, bear);
            assert!(!g.can_block(foe, bear));
            assert_eq!(kw(&g, bear, Keyword::Haste), haste);
            if n == "Assassin Den" {
                assert_eq!(stats(&g, bear), (3, 3));
            }
            enemy_turn(&mut g);
            assert!(g.can_block(foe, bear));
            assert!(!kw(&g, bear, Keyword::Haste));
        }
        "Sower of Chaos" => {
            assert!(!g.cant_block(foe));
            hit(&mut g, foe);
            assert!(g.cant_block(foe));
            enemy_turn(&mut g);
            assert!(!g.cant_block(foe));
        }
        "Vito, Thorn of the Dusk Rose" => {
            go(&mut g);
            for x in [id, bear, m] {
                assert!(kw(&g, x, Keyword::Lifelink));
            }
            assert!(!kw(&g, foe, Keyword::Lifelink));
            enemy_turn(&mut g);
            assert!(!kw(&g, bear, Keyword::Lifelink));
        }
        "Paragon of Gathering Mists" => {
            let c = enter(&mut g, db, "Merfolk of the Pearl Trident");
            assert_eq!(stats(&g, c), (2, 2));
            assert_eq!(stats(&g, bear), (2, 2));
            assert!(!targeted(&g, id, bear));
            hit(&mut g, c);
            assert!(kw(&g, c, Keyword::Flying));
            enemy_turn(&mut g);
            assert!(!kw(&g, c, Keyword::Flying));
        }
        "Lord of the Accursed" => {
            let c = enter(&mut g, db, "Walking Corpse");
            assert_eq!(stats(&g, c), (3, 3));
            go(&mut g);
            assert!(kw(&g, c, Keyword::Menace));
            assert!(!kw(&g, bear, Keyword::Menace));
            enemy_turn(&mut g);
            assert!(!kw(&g, c, Keyword::Menace));
        }
        "Nihil Spellbomb" => {
            act(&mut g, id, 0, Some(Target::Player(B)));
            assert!(g.player(B).graveyard.is_empty());
            assert!(contains(&g, &g.player(B).exile, "Runeclaw Bear"));
            assert!(contains(&g, &g.player(A).graveyard, n));
            assert_eq!(cc(&g), size + 1);
        }
        "Thunderhead Gunner" => {
            add(&mut g, db, "Plains");
            go(&mut g);
            assert_eq!(cc(&g), size + 1);
            assert!(contains(&g, &g.player(A).graveyard, "Plains"));
            assert!(!have(&g, id));
            own_turn(&mut g);
            assert!(have(&g, id));
        }
        "Elixir" => {
            let land = add(&mut g, db, "Swamp");
            move_to(&mut g, land, Zone::Graveyard);
            go(&mut g);
            assert!(contains(&g, &g.player(A).exile, n));
            assert_eq!(g.player(A).life, 42);
            assert_eq!(g.player(A).library.len(), deck + 2);
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert!(contains(&g, &g.player(A).graveyard, "Swamp"));
        }
        "Ashnod's Cylix" => {
            act(&mut g, id, 0, Some(Target::Player(A)));
            assert_eq!(g.player(A).library.len(), deck - 2);
            assert_eq!(g.player(A).exile.len(), 2);
            assert_eq!(cc(&g), size);
        }
        "Browse" => {
            go(&mut g);
            assert_eq!(g.player(A).library.len(), deck - 5);
            assert_eq!(g.player(A).exile.len(), 4);
            assert_eq!(cc(&g), size + 1);
        }
        "Devourer of Memory" => {
            go(&mut g);
            assert_eq!(g.player(A).graveyard.len(), grave + 1);
            assert_eq!(stats(&g, id), (3, 2));
            assert!(!g.can_block(foe, id));
            enemy_turn(&mut g);
            assert_eq!(stats(&g, id), (2, 1));
        }
        "Sindbad" | "Fa'adiyah Seer" => {
            for card in ["Swamp", "Shock"] {
                let mut k = g.clone();
                let c = add(&mut k, db, card);
                move_to(&mut k, c, Zone::Library);
                go(&mut k);
                let land = card == "Swamp";
                assert_eq!(cc(&k), size + land as usize);
                assert!(contains(
                    &k,
                    if land {
                        &k.player(A).hand
                    } else {
                        &k.player(A).graveyard
                    },
                    card
                ));
            }
        }
        "Theater of Horrors" => {
            act(&mut g, id, 0, Some(Target::Player(B)));
            assert_eq!(g.player(B).life, 39);
            own_turn(&mut g);
            assert_eq!(g.player(A).exile.len(), 1);
        }
        "Tahngarth, Talruum Hero" => {
            hit(&mut g, foe);
            assert!(!g.battlefield.contains(&foe));
            assert_eq!(g.obj(id).damage, 4);
            assert!(g.obj(id).tapped);
        }
        "Kumano, Master Yamabushi" => {
            hit(&mut g, drake);
            assert_eq!(g.obj(drake).damage, 1);
            hit(&mut g, drake);
            assert!(contains(&g, &g.player(B).exile, "Wind Drake"));
        }
        "Memory Jar" => {
            add(&mut g, db, "Plains");
            go(&mut g);
            assert_eq!(cc(&g), 7);
            assert_eq!(g.player(B).hand.len(), 7);
            assert_eq!(g.player(B).exile.len(), 2);
            enemy_turn(&mut g);
            assert_eq!(cc(&g), 1);
            assert!(contains(&g, &g.player(A).hand, "Plains"));
            assert_eq!(g.player(B).hand.len(), 3);
        }
        "Bane Alley Broker" => {
            go(&mut g);
            assert_eq!(g.player(A).exile.len(), 1);
            assert_eq!(cc(&g), size);
            own_turn(&mut g);
            let old = cc(&g);
            act(&mut g, id, 1, None);
            assert!(g.player(A).exile.is_empty());
            assert_eq!(cc(&g), old + 1);
        }
        "Endless Sands" => {
            hit(&mut g, bear);
            assert!(contains(&g, &g.player(A).exile, "Runeclaw Bear"));
            own_turn(&mut g);
            act(&mut g, id, 1, None);
            assert!(contains(&g, &g.player(A).graveyard, n));
            assert!(field(&g, "Runeclaw Bear", A) != bear);
            assert!(g.player(A).exile.is_empty());
        }
        "Oni-Cult Anvil" | "Thopter Foundry" => {
            move_to(&mut g, id, Zone::Battlefield);
            let id = field(&g, n, A);
            act(&mut g, id, 0, None);
            assert_eq!(g.player(A).life, 41);
            assert_eq!(
                g.player(B).life,
                if n == "Oni-Cult Anvil" { 39 } else { 40 }
            );
            assert!(g
                .battlefield
                .iter()
                .any(|&o| g.obj(o).controller == A && g.obj(o).token && stats(&g, o) == (1, 1)));
        }
        "Agatha of the Vile Cauldron" => {
            let before = stats(&g, id);
            go(&mut g);
            assert_eq!(stats(&g, id), before);
            for c in [bear, m] {
                assert!(kw(&g, c, Keyword::Trample) && kw(&g, c, Keyword::Haste));
            }
            assert_eq!(stats(&g, bear), (3, 3));
            enemy_turn(&mut g);
            assert_eq!(stats(&g, bear), (2, 2));
            assert!(!kw(&g, bear, Keyword::Trample));
        }
        "Animation Module" | "Lulu, Stern Guardian" => {
            g.dev(DevOp::Counters {
                card: bear,
                kind: mtg_engine::card::CounterKind::P1P1,
                delta: 1,
            })
            .unwrap();
            g.refresh();
            advance(&mut g, quiet);
            let old = g.battlefield.len();
            if n == "Animation Module" {
                let mana_spent = |s: &Game| {
                    s.battlefield
                        .iter()
                        .filter(|&&id| s.obj(id).controller == A && s.obj(id).tapped)
                        .count()
                };
                let initial = mana_spent(&g);
                let action = g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,
                    Action::Activate {choices,..} if choices.targets==vec![vec![Target::Object(bear)]]
                )).unwrap();
                let mut declined = g.clone();
                submit(&mut declined, action);
                advance(&mut declined, |s| {
                    matches!(
                        s.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::PayCost,
                            ..
                        }
                    )
                });
                submit(&mut declined, Action::yes(false));
                advance(&mut declined, quiet);
                assert_eq!(declined.battlefield.len(), old);
                assert_eq!(stats(&declined, bear), (4, 4));
                assert_eq!(mana_spent(&declined), initial + 4);
                let tokens: Vec<_> = g
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| g.obj(id).token)
                    .collect();
                hit(&mut g, bear);
                let extra = *g
                    .battlefield
                    .iter()
                    .find(|&&x| g.obj(x).token && !tokens.contains(&x))
                    .unwrap();
                assert!(g.characteristics(extra).types.has_subtype("Servo"));
                assert_eq!(g.obj(extra).controller, A);
                assert_eq!(stats(&g, extra), (1, 1));
                assert!(g.chars(extra).colors.is_empty());
                assert!(g.chars(extra).is(mtg_engine::card::CardType::Artifact));
                // Three mana to activate plus tapping the Module itself plus the optional {1}.
                assert_eq!(mana_spent(&g), initial + 5);
                assert_eq!(g.battlefield.len(), old + 1);
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&x| g.obj(x).token && stats(&g, x) == (1, 1)));
            } else {
                go(&mut g);
            }
            assert_eq!(stats(&g, bear), (4, 4));
        }

        "Blazing Bomb" => {
            for _ in 0..3 {
                enter(&mut g, db, "Forest");
            }
            let creature = add(&mut g, db, "Rumbling Baloth");
            cast(&mut g, creature);
            let small = add(&mut g, db, "Divination");
            cast(&mut g, small);
            assert_eq!(counters(&g, id), 0);
            assert_eq!(stats(&g, id), (1, 1));
            let big = add(&mut g, db, "Harmonize");
            submit(&mut g, Action::cast(big, vec![]));
            assert_eq!(g.stack.len(), 2);
            advance(&mut g, |s| {
                s.stack.len() == 1 && matches!(s.pending(), Decision::Priority { .. })
            });
            assert_eq!(counters(&g, id), 1);
            assert_eq!(stats(&g, id), (2, 2));
            advance(&mut g, quiet);
            let p = stats(&g, id).0;
            hit(&mut g, foe);
            assert!(contains(&g, &g.player(A).graveyard, n));
            assert_eq!(g.obj(foe).damage, p);
        }
        "Deserter's Quarters" | "Entrancing Lyre" | "House Guildmage" => {
            if n == "House Guildmage" {
                g.dev(DevOp::Tap {
                    card: drake,
                    tapped: true,
                })
                .unwrap();
            }
            hit(&mut g, drake);
            assert!(g.obj(drake).tapped);
            enemy_turn(&mut g);
            assert!(g.obj(drake).tapped);
            if n == "House Guildmage" {
                advance(&mut g, |s| {
                    s.active == A && s.step == Step::Main1 && quiet(s)
                });
                enemy_turn(&mut g);
                assert!(!g.obj(drake).tapped);
            }
        }
        "Diligent Farmhand" => {
            go(&mut g);
            assert!(contains(&g, &g.player(A).graveyard, n));
            assert_eq!(g.player(A).library.len(), deck - 1);
            assert!(g.battlefield.iter().any(|&c| g.obj(c).controller == A
                && g.obj(c).card.name == "Plains"
                && g.obj(c).tapped));
        }
        "Ice Cream Kitty" => {
            let mut k = g.clone();
            act(&mut k, id, 1, None);
            assert_eq!(k.player(A).life, 43);
            assert!(contains(&k, &k.player(A).graveyard, n));
            go(&mut g);
            assert_eq!(cc(&g), size + 1);
            assert!(g.battlefield.contains(&id));
            assert_eq!(g.player(A).graveyard.len(), grave + 1);
        }
        "Marneus Calgar" => {
            go(&mut g);
            assert_eq!(cc(&g), size + 1);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).token
                        && stats(&g, x) == (2, 2)
                        && kw(&g, x, Keyword::Vigilance))
                    .count(),
                2
            );
        }
        "Merfolk Windrobber" => {
            for _ in 1..8 {
                assert!(!have(&g, id));
                g.create_card(B, db.get("Swamp").unwrap(), Zone::Graveyard);
                g.refresh();
            }
            go(&mut g);
            assert!(contains(&g, &g.player(A).graveyard, n));
            assert_eq!(cc(&g), size + 1);
        }
        "Seafloor Stalker" => {
            let old = stats(&g, id);
            go(&mut g);
            assert_eq!(stats(&g, id), (old.0 + 1, old.1));
            assert!(!g.can_block(foe, id));
            enemy_turn(&mut g);
            assert_eq!(stats(&g, id), old);
        }
        "Spike Hatcher" | "Vigean Graftmage" | "Sporeback Troll" => {
            let count = if n == "Spike Hatcher" { 6 } else { 2 };
            assert_eq!(counters(&g, id), count);
            if n == "Spike Hatcher" {
                hit(&mut g, bear);
                assert_eq!(counters(&g, id), 5);
                assert_eq!(stats(&g, bear), (3, 3));
                assert!(!g.obj(id).tapped);
                act(&mut g, id, 1, None);
                assert_eq!(counters(&g, id), 4);
                assert_eq!(stats(&g, id), (4, 4));
                for _ in 0..4 {
                    enter(&mut g, db, "Swamp");
                }
                for survives in [true, false] {
                    let kill = add(&mut g, db, "Murder");
                    submit(&mut g, Action::cast(kill, vec![Target::Object(id)]));
                    advance(&mut g, quiet);
                    assert_eq!(g.battlefield.contains(&id), survives);
                    if survives {
                        assert!(g.obj(id).tapped);
                    }
                }
                assert!(contains(&g, &g.player(A).graveyard, n));
            } else {
                assert!(!targeted(&g, id, bear));
                g.dev(DevOp::Counters {
                    card: bear,
                    kind: mtg_engine::card::CounterKind::P1P1,
                    delta: 1,
                })
                .unwrap();
                g.dev(DevOp::Tap {
                    card: bear,
                    tapped: true,
                })
                .unwrap();
                g.refresh();
                hit(&mut g, bear);
                if n == "Sporeback Troll" {
                    let s = add(&mut g, db, "Murder");
                    submit(&mut g, Action::cast(s, vec![Target::Object(bear)]));
                    advance(&mut g, quiet);
                    assert!(g.battlefield.contains(&bear));
                } else {
                    assert!(!g.obj(bear).tapped);
                }
            }
        }
        "Stone-Giant of High Pass" => {
            attack(&mut g, A, id);
            let walls: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&x| g.obj(x).token && g.obj(x).controller == A)
                .collect();
            assert_eq!(walls.len(), 2);
            for wall in walls {
                assert_eq!(g.obj(wall).card.name, "Stone Boulder");
                assert!(g.characteristics(wall).types.has_subtype("Wall"));
                assert_eq!(stats(&g, wall), (3, 1));
                assert!(kw(&g, wall, Keyword::Defender));
                assert!(g.chars(wall).colors.is_empty());
                assert!(g.chars(wall).is(mtg_engine::card::CardType::Artifact));
                assert!(g.legal_actions_of_card(A,id).iter().any(|a|matches!(a, Action::Activate{choices,..} if choices.sacrifice.contains(&wall))));
            }
            act(&mut g, id, 0, Some(Target::Player(B)));
            assert_eq!(g.player(B).life, 36);
            assert!(contains(&g, &g.player(A).graveyard, "Memnite"));
        }
        "Stormchaser Chimera" => {
            let old = stats(&g, id);
            let top = add(&mut g, db, "Rumbling Baloth");
            move_to(&mut g, top, Zone::Library);
            go(&mut g);
            assert_eq!(stats(&g, id), (old.0 + 4, old.1));
            enemy_turn(&mut g);
            assert_eq!(stats(&g, id), old);
        }
        "Synth Eradicator" | "Aetherflux Conduit" => {
            if n == "Synth Eradicator" {
                let mut k = g.clone();
                let top = *k.player(A).library.last().unwrap();
                assert_eq!(k.obj(top).card.name, "Forest");
                advance(&mut k, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut k,
                    Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(B))],
                    },
                );
                advance(&mut k, |s| {
                    matches!(
                        s.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::ChooseEffect,
                            ..
                        }
                    )
                });
                let ex = k.player(A).exile[0];
                assert_eq!(k.obj(ex).moved_from, Some(top));
                for index in 0..2 {
                    let mut branch = k.clone();
                    submit(&mut branch, Action::PickOptions { picks: vec![index] });
                    advance(&mut branch, |s| s.step == Step::Main2 && quiet(s));
                    let energy = mtg_engine::card::CounterKind::Named("ENERGY".into());
                    assert_eq!(
                        branch.player_counter(A, &energy),
                        if index == 0 { 2 } else { 0 }
                    );
                    let legal = |s: &Game| {
                        s.legal_actions_of_card(A, ex)
                            .into_iter()
                            .find(|a| matches!(a, Action::PlayLand { .. }))
                    };
                    assert_eq!(legal(&branch).is_some(), index == 1);
                    if let Some(a) = legal(&branch) {
                        let mut play = branch.clone();
                        submit(&mut play, a);
                        assert!(play.player(A).exile.is_empty());
                        assert!(play
                            .battlefield
                            .iter()
                            .any(|&x| play.obj(x).moved_from == Some(ex)));
                        own_turn(&mut branch);
                        assert!(legal(&branch).is_none());
                    }
                }
            }
            let x = if n == "Synth Eradicator" { 3 } else { 50 };
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: mtg_engine::card::CounterKind::Named("ENERGY".into()),
                delta: x - 1,
            })
            .unwrap();
            g.refresh();
            assert!(!have(&g, id));
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: mtg_engine::card::CounterKind::Named("ENERGY".into()),
                delta: 1,
            })
            .unwrap();
            g.refresh();
            if x == 3 {
                act(&mut g, id, 0, Some(Target::Player(B)));
                assert_eq!(g.player(B).life, 37)
            } else {
                go(&mut g);
                assert_eq!(g.player(A).library.len(), deck - 7);
            }
            assert!(g.obj(id).tapped);
        }
        "Towashi Guide-Bot" => {
            submit(
                &mut g,
                Action::PickTargets {
                    targets: vec![Target::Object(bear)],
                },
            );
            advance(&mut g, quiet);
            assert_eq!(stats(&g, bear), (3, 3));
            let tapped = |t: &Game| {
                t.battlefield
                    .iter()
                    .filter(|&&x| t.obj(x).controller == A && t.obj(x).tapped)
                    .count()
            };
            for j in 1..=2 {
                let mut k = g.clone();
                if j == 2 {
                    k.dev(DevOp::Counters {
                        card: m,
                        kind: mtg_engine::card::CounterKind::P1P1,
                        delta: 1,
                    })
                    .unwrap();
                    k.refresh();
                }
                go(&mut k);
                assert_eq!(cc(&k), size + 1);
                assert_eq!(tapped(&k), 5 - j);
            }
        }
        "Toymaker" | "Xenic Poltergeist" => {
            let c = enter(&mut g, db, "Prismatic Lens");
            assert!(!targeted(&g, id, m));
            if n == "Toymaker" {
                add(&mut g, db, "Swamp");
            }
            hit(&mut g, c);
            assert_eq!(stats(&g, c), (2, 2));
            enemy_turn(&mut g);
            assert_eq!(g.card_view(c).power.is_some(), n == "Xenic Poltergeist");
        }
        "Yasmin Khan" | "Memorial Vault" => {
            let c = add(&mut g, db, "Memnite");
            move_to(&mut g, c, Zone::Library);
            go(&mut g);
            assert_eq!(g.player(A).exile.len(), 1);
            let ex = g.player(A).exile[0];
            assert!(can(&g, ex));
            let mut k = g.clone();
            own_turn(&mut k);
            assert!(!can(&k, ex));
            cast(&mut g, ex);
            assert!(g.player(A).exile.is_empty());
        }
        "Emergent Haunting" => {
            go(&mut g);
            assert_eq!(g.player(A).graveyard.len(), grave + 1);
            enemy_turn(&mut g);
            assert_eq!(stats(&g, id), (3, 3));
            assert!(kw(&g, id, Keyword::Flying));
        }
        "Daughter of the Deep" => {
            let s = add(&mut g, db, "Divination");
            cast(&mut g, s);
            let c = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
            assert_eq!(stats(&g, c), (1, 1));
            assert!(!targeted(&g, id, bear));
            hit(&mut g, c);
            assert!(!g.can_block(foe, c));
        }
        "Geralf, Visionary Stitcher" => {
            go(&mut g);
            let c = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
            let p = if g.battlefield.contains(&bear) { 1 } else { 2 };
            assert_eq!(stats(&g, c), (p, p));
            assert!(kw(&g, c, Keyword::Flying));
        }
        "Eye of Yawgmoth" => {
            go(&mut g);
            let p = if g.battlefield.contains(&bear) { 1 } else { 2 };
            assert_eq!(cc(&g), size + 1);
            assert_eq!(g.player(A).library.len(), deck - p);
            assert_eq!(g.player(A).exile.len(), p - 1);
        }
        "Birthing Pod" | "Prime Speaker Vannifar" => {
            let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.sacrifice.contains(&bear))).unwrap();
            submit(&mut g, a);
            advance(&mut g, quiet);
            assert!(contains(&g, &g.player(A).graveyard, "Runeclaw Bear"));
            field(&g, "Wind Drake", A);
            assert_eq!(g.player(A).library.len(), deck - 1);
        }
        "Cuombajj Witches" => {
            act(&mut g, id, 0, Some(Target::Player(B)));
            assert_eq!(g.player(B).life, 39);
            assert!(g.player(A).life == 39 || g.battlefield.iter().any(|&i| g.obj(i).damage == 1));
        }
        "Niv-Mizzet, Ghost Counsel" => {
            go(&mut g);
            assert_eq!(g.player(B).life, 39);
            assert_eq!(g.player(A).life, 40);
            assert_eq!(cc(&g), 1);
        }
        "Dakra Mystic" => {
            let top = [A, B].map(|p| *g.player(p).library.last().unwrap());
            let activation = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut g, activation);
            let mut seen = vec![];
            for _ in 0..3 {
                if !matches!(g.pending(), Decision::Priority { .. }) {
                    break;
                }
                let p = g.pending().player().unwrap();
                for event in g.submit(p, Action::Pass).unwrap() {
                    if let mtg_engine::Event::Revealed { cards, .. } = event {
                        seen.extend(cards);
                    }
                }
            }
            assert_eq!(seen.len(), 2);
            assert!(top.iter().all(|c| seen.contains(c)));
            assert!(matches!(
                g.pending(),
                Decision::PickOptions {
                    player: A,
                    purpose: Purpose::ChooseEffect,
                    ..
                }
            ));
            for j in 0..2 {
                let mut k = g.clone();
                submit(&mut k, Action::PickOptions { picks: vec![j] });
                advance(&mut k, quiet);
                for player in [A, B] {
                    let p = k.player(player);
                    let orig = g.player(player);
                    assert_eq!(p.library.len(), deck - 1);
                    assert_eq!(p.hand.len(), orig.hand.len() + j);
                    assert_eq!(p.graveyard.len(), orig.graveyard.len() + 1 - j);
                    let dest = if j == 0 { &p.graveyard } else { &p.hand };
                    assert!(contains(&k, dest, "Forest"));
                }
            }
        }
        "Rakdos, the Muscle" => {
            go(&mut g);
            assert!(kw(&g, id, Keyword::Indestructible));
            assert!(g.obj(id).tapped);
            assert!(!have(&g, id));
            assert_eq!(g.player(A).exile.len() + g.player(B).exile.len(), 2);
            enemy_turn(&mut g);
            assert!(!kw(&g, id, Keyword::Indestructible));
        }
        "Bösium Strip" => {
            let card = add(&mut g, db, "Divination");
            move_to(&mut g, card, Zone::Graveyard);
            let c = *g
                .player(A)
                .graveyard
                .iter()
                .find(|&&x| g.obj(x).card.name == "Divination")
                .unwrap();
            assert!(!can(&g, c));
            go(&mut g);
            assert!(can(&g, c));
            cast(&mut g, c);
            assert_eq!(cc(&g), 2);
            assert!(contains(&g, &g.player(A).exile, "Divination"));
        }
        "Joo Dee, One of Many" => {
            go(&mut g);
            assert_eq!(g.player(A).graveyard.len(), grave + 2);
            assert!(g
                .battlefield
                .iter()
                .any(|&o| g.obj(o).token && g.obj(o).card.name == n));
        }
        "Shorecrasher Elemental" => {
            go(&mut g);
            assert!(!g.battlefield.contains(&id));
            assert!(g.battlefield.iter().any(|&x| g.obj(x).controller == A
                && g.obj(x).form.face_down
                && stats(&g, x) == (2, 2)));
        }
        "Gilt-Blade Prowler" => {
            assert!(!have(&g, id));
            let s = add(&mut g, db, "Faithless Looting");
            cast(&mut g, s);
            assert!(have(&g, id));
            let hand = cc(&g);
            go(&mut g);
            assert_eq!(cc(&g), hand + 1);
            assert_eq!(g.player(A).life, 39);
            own_turn(&mut g);
            assert!(!have(&g, id));
        }
        "Glint-Horn Buccaneer" => {
            add(&mut g, db, "Swamp");
            assert!(!have(&g, id));
            attack(&mut g, A, id);
            go(&mut g);
            assert_eq!(cc(&g), 1);
            assert!(contains(&g, &g.player(A).graveyard, "Swamp"));
            assert_eq!(g.player(B).life, 39);
        }
        "Kor Haven" | "Ice Floe" | "Whip Vine" => {
            assert!(!targeted(&g, id, foe));
            enemy_turn(&mut g);
            let attacker = if n == "Whip Vine" { drake } else { foe };
            attack(&mut g, B, attacker);
            advance(&mut g, |s| s.pending().player() == Some(A) && quiet(s));
            if n == "Whip Vine" {
                assert!(!have(&g, id));
                advance(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                submit(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(id, drake)],
                    },
                );
                advance(&mut g, |s| s.pending().player() == Some(A) && quiet(s));
            }
            hit(&mut g, attacker);
            assert!(g.obj(id).tapped);
            advance(&mut g, |s| s.step == Step::Main2 && quiet(s));
            if n == "Kor Haven" {
                assert_eq!(g.player(A).life, 40);
            } else {
                assert!(g.obj(attacker).tapped);
                advance(&mut g, |s| {
                    s.active == A && s.step == Step::Main1 && quiet(s)
                });
                assert!(g.obj(id).tapped);
                enemy_turn(&mut g);
                assert!(g.obj(attacker).tapped);
            }
        }
        "Mishra's Research Desk" => {
            let s = add(&mut g, db, "Memnite");
            move_to(&mut g, s, Zone::Library);
            go(&mut g);
            assert_eq!(g.player(A).exile.len(), 2);
            assert!(contains(&g, &g.player(A).graveyard, n));
            assert_eq!(g.player(A).exile.iter().filter(|&&x| can(&g, x)).count(), 1);
        }
        "Breya's Apprentice" => {
            let mut k = g.clone();
            hit(&mut k, bear);
            assert_eq!(stats(&k, bear), (4, 2));
            enemy_turn(&mut k);
            assert_eq!(stats(&k, bear), (2, 2));
            let c = add(&mut g, db, "Memnite");
            move_to(&mut g, c, Zone::Library);
            go(&mut g);
            assert!(contains(&g, &g.player(A).graveyard, "Memnite"));
            assert_eq!(g.player(A).exile.len(), 1);
            assert!(can(&g, g.player(A).exile[0]));
        }
        "Orb of Dragonkind" => {
            let s = add(&mut g, db, "Shivan Dragon");
            move_to(&mut g, s, Zone::Library);
            go(&mut g);
            assert!(contains(&g, &g.player(A).graveyard, n));
            assert!(contains(&g, &g.player(A).hand, "Shivan Dragon"));
            assert_eq!(g.player(A).library.len(), deck);
        }
        "Scrap Welder" => {
            for n in ["Memnite", "Prismatic Lens", "Darksteel Ingot"] {
                let s = add(&mut g, db, n);
                move_to(&mut g, s, Zone::Graveyard);
            }
            let grave = *g
                .player(A)
                .graveyard
                .iter()
                .find(|&&x| g.obj(x).card.name == "Memnite")
                .unwrap();
            assert!(!have(&g, id));
            let c = enter(&mut g, db, "Prismatic Lens");
            let actions = g.legal_actions_of_card(A, id);
            assert!(!actions.is_empty());
            assert!(actions.iter().all(|a|matches!(a,Action::Activate{choices,..}if choices.sacrifice==vec![c]&&choices.targets==vec![vec![Target::Object(grave)]])));
            hit(&mut g, grave);
            assert!(!g.battlefield.contains(&c));
            let fresh = *g
                .battlefield
                .iter()
                .find(|&&i| i != m && g.obj(i).controller == A && g.obj(i).card.name == "Memnite")
                .unwrap();
            assert!(kw(&g, fresh, Keyword::Haste));
            enemy_turn(&mut g);
            assert!(!kw(&g, fresh, Keyword::Haste));
        }
        "Eumidian Lifeseed" => {
            for c in g.battlefield.clone() {
                if c != id {
                    g.dev(DevOp::Tap {
                        card: c,
                        tapped: true,
                    })
                    .unwrap();
                }
            }
            let s = add(&mut g, db, "Opt");
            let a = g.legal_mana_actions(A, &|x| x == id);
            assert!(!a.is_empty());
            let mut blue = false;
            for v in a {
                let mut k = g.clone();
                submit(&mut k, v);
                if k.player(A).pool.count(1) == 1 {
                    blue = true;
                    assert!(!can(&k, s));
                }
            }
            assert!(blue);
        }
        _ => panic!("pending {n}"),
    }
}
