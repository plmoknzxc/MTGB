//! The initial cast or land play must be the bot's choice of the physical card.
//! Later decisions may select a legal target or ability to exercise a specific
//! branch. Alternative activations start from clones of the same settled game.
use crate::practice;
use mtg_engine::{card::Keyword, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn settle(g: &mut Game) -> String {
    let mut trace = String::new();
    for _ in 0..60 {
        if matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty() {
            return trace;
        }
        let p = g.pending().player().unwrap();
        let act = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            choose(g, p)
        };
        trace.push_str(&format!("{act:?}"));
        g.submit(p, act).unwrap();
    }
    panic!("stalled")
}
fn use_card(g: &mut Game, id: ObjectId, mana: bool) {
    if !mana && practice::wave_target_text(&g.obj(id).card.name).is_some() {
        let aim = practice::Selection {
            aiming: Some((id, false)),
            ..Default::default()
        };
        let menu = practice::menu(g, &aim, false).unwrap();
        assert!(menu.choices.iter().any(|o| matches!(&o.answer,practice::Answer::Submit(Action::Activate{source,..}) if *source==id)),"no selectable target");
    }
    let actions = if mana {
        g.legal_actions(A)
    } else {
        g.legal_actions_of_card(A, id)
    };
    let mut act = actions
        .iter()
        .find(|act| match act {
            Action::ActivateMana {
                source, index: 0, ..
            } => *source == id && mana,
            Action::Activate {
                source, index: 0, ..
            } => *source == id && !mana,
            _ => false,
        })
        .unwrap_or_else(|| panic!("no activation {actions:?}"))
        .clone();
    if let Action::Activate { choices, .. } = &mut act {
        match g.obj(id).card.name.as_str() {
            "Implement of Combustion" | "Retributive Wand" => {
                choices.targets = vec![vec![mtg_engine::Target::Player(B)]]
            }
            "Blood Cultist" | "Vampiric Dragon" => {
                choices.targets = vec![vec![mtg_engine::Target::Object(
                    *g.battlefield
                        .iter()
                        .find(|&&x| g.obj(x).card.name == "Fugitive Wizard")
                        .unwrap(),
                )]]
            }
            _ => {}
        }
    }
    g.submit(A, act).unwrap();
    settle(g);
}
fn draw(g: &Game) {
    assert_eq!((g.player(A).hand.len(), g.player(A).library.len()), (1, 19));
}
fn mana(g: &mut Game, id: ObjectId, count: usize, tap: bool) {
    use mtg_engine::mana::{Color, ManaPool};
    let name = g.obj(id).card.name.clone();
    let before = g.player(A).pool.units().len();
    use_card(g, id, true);
    let pool = g.player(A).pool.units();
    assert_eq!(pool.len(), before + count);
    let color = match name.as_str() {
        "Fellwar Stone" | "Quirion Explorer" | "Sylvok Explorer" | "Smoldering Spires" => {
            Color::R.index()
        }
        "Naga Vitalist"
        | "The Great Henge"
        | "The Alright Henge"
        | "Rainveil Rejuvenator"
        | "Necklace of Girion" => Color::G.index(),
        "Bojuka Bog" | "Mortuary Mire" => Color::B.index(),
        "White Auracite" | "Sejiri Steppe" => Color::W.index(),
        "Crumbling Vestige" | "Planar Atlas" | "Conduit Pylons" | "Hidden Grotto"
        | "Surveillance Room" | "Crystal Grotto" | "Rumble Arena" | "Plaza of Harmony" => {
            ManaPool::COLORLESS
        }
        _ => {
            assert_ne!(pool[before].color, ManaPool::COLORLESS);
            pool[before].color
        }
    };
    for unit in &pool[before..] {
        assert_eq!(unit.source, Some(id), "{name}");
        assert_eq!(unit.color, color, "{name}");
    }
    if tap {
        assert!(g.obj(id).tapped);
    }
}
fn verify(g: &mut Game, n: &str) -> &'static str {
    let card = g.player(A).hand[0];
    let play = practice::bot(g, A);
    assert!(
        matches!(play,Action::Cast{card:c,..}|Action::PlayLand{card:c,..} if c==card),
        "ai {play:?}"
    );
    g.submit(A, play).unwrap();
    let trace = settle(g);
    let id = *g
        .battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .expect("source missing");
    assert_eq!(g.obj(id).controller, A);
    extra_activation(g, id, n);
    let crow = || {
        *g.battlefield
            .iter()
            .find(|&&x| g.obj(x).card.name == "Storm Crow")
            .unwrap()
    };
    match n {
        "Archway Commons" | "Gateway Plaza" | "Rupture Spire" | "Transguild Promenade" => {
            assert!(g.obj(id).tapped);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).card.name == "Forest" && g.obj(x).tapped)
                    .count(),
                1
            );
            "横置进场并支付一点保留此地"
        }
        "Conduit Pylons" | "Hidden Grotto" | "Surveillance Room" | "Crystal Grotto"
        | "Rumble Arena" => {
            assert!(trace.contains("Arrange"), "no arrangement {trace}");
            mana(g, id, 1, true);
            "进场执行整理牌库的选择，横置产一点法术力"
        }
        "Bojuka Bog" => {
            assert!(g.obj(id).tapped && g.player(B).graveyard.is_empty());
            assert_eq!(g.player(B).exile.len(), 1);
            "横置进场，放逐对手坟墓场的一张牌"
        }
        "Crumbling Vestige" => {
            assert!(g.obj(id).tapped);
            assert_eq!(g.player(A).pool.units().len(), 1);
            "横置进场并获得一点浮费"
        }
        "Mortuary Mire" => {
            assert!(g.obj(id).tapped);
            assert_eq!(g.player(A).library.len(), 21);
            assert_eq!(g.player(A).graveyard.len(), 1);
            "横置进场，坟墓场生物回牌库"
        }
        "Lotus Field" => {
            assert!(g.obj(id).tapped);
            assert_eq!(g.player(A).graveyard.len(), 4);
            "横置进场并牺牲两张地"
        }
        "Golden Egg" | "Omni-Cheese Pizza" | "Lembas" | "Nutrient Block" => {
            if n != "Nutrient Block" {
                draw(g);
            } else {
                assert_eq!(g.player(A).hand.len(), 0);
            }
            use_card(g, id, false);
            assert_eq!(g.player(A).life, 33);
            assert!(!g.battlefield.contains(&id));
            if n == "Lembas" {
                assert_eq!(g.player(A).library.len(), 20);
            } else {
                draw(g);
                assert_eq!(g.player(A).graveyard.len(), 3);
            }
            "牺牲获得三点生命，核对进场或离场抓牌和牌库数量"
        }
        "Prophetic Prism" | "Energy Refractor" | "Arcum's Astrolabe" => {
            draw(g);
            mana(g, id, 1, n != "Energy Refractor");
            "进场抓一张，启动滤出一点法术力"
        }
        "Khalni Gem" => {
            assert_eq!(g.player(A).hand.len(), 2);
            mana(g, id, 2, true);
            "进场回手两地，横置产两点"
        }
        "Chromatic Star" => {
            mana(g, id, 1, false);
            draw(g);
            assert!(!g.battlefield.contains(&id));
            "牺牲产一点并触发抓牌"
        }
        "Implement of Combustion" => {
            use_card(g, id, false);
            draw(g);
            assert_eq!(g.player(B).life, 29);
            assert!(!g.battlefield.contains(&id));
            "牺牲触发抓牌并对对手造成一点伤害"
        }
        "Marker Beetles" | "Plague Dogs" => {
            let c = crow();
            use_card(g, id, false);
            draw(g);
            assert!(!g.battlefield.contains(&id));
            let pt = if n == "Marker Beetles" {
                (2, 3)
            } else {
                (0, 1)
            };
            let v = g.card_view(c);
            assert_eq!((v.power.unwrap(), v.toughness.unwrap()), pt);
            "牺牲抓牌并核对死亡触发对己方风暴乌鸦的攻防变化"
        }
        "Horn of Gondor" => {
            let count = |g: &Game| g.battlefield.iter().filter(|&&x| g.obj(x).token).count();
            assert_eq!(count(g), 1);
            use_card(g, id, false);
            assert_eq!(count(g), 2);
            "进场派出一个衍生物，启动后增至两个"
        }
        "Harrier Strix" => {
            assert!(g
                .battlefield
                .iter()
                .any(|&x| g.obj(x).controller == B && g.obj(x).tapped));
            use_card(g, id, false);
            assert_eq!(
                (
                    g.player(A).library.len(),
                    g.player(A).graveyard.len(),
                    g.player(A).hand.len()
                ),
                (19, 3, 0)
            );
            "进场横置对方永久物，启动抓一弃一"
        }
        "Foundry Champion" => {
            assert!(g.player(B).life == 28 || g.player(B).graveyard.len() == 2);
            let before = g.card_view(id).power.unwrap();
            use_card(g, id, false);
            assert_eq!(g.card_view(id).power.unwrap(), before + 1);
            "进场按两个生物造成伤害，启动力量加一"
        }
        "White Auracite" => {
            assert_eq!(g.player(B).exile.len(), 1);
            mana(g, id, 1, true);
            "进场放逐对方一个永久物，横置产一点"
        }
        "Aetherwind Basker" => {
            for i in 1..=2 {
                use_card(g, id, false);
                assert_eq!(g.card_view(id).power, Some(7 + i));
            }
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            "进场按两生物得能量，连续强化两次，第三次不可用"
        }
        "Veloheart Bike" => {
            assert_eq!(g.player(A).life, 32);
            mana(g, id, 1, true);
            "进场获得两点生命，横置产一点"
        }
        "Rathi Fiend" => {
            assert_eq!((g.player(A).life, g.player(B).life), (27, 27));
            "进场双方各失去三点生命"
        }
        "Lord of Tresserhorn" => {
            assert_eq!(g.player(A).life, 28);
            assert_eq!(g.player(A).graveyard.len(), 4);
            assert_eq!(g.player(B).hand.len(), 3);
            "进场失去两点生命，牺牲两生物，对手抓两张"
        }
        "Crossroads Candleguide" => {
            assert_eq!(g.player(A).exile.len() + g.player(B).exile.len(), 1);
            mana(g, id, 1, false);
            "进场放逐坟墓场一张牌，启动滤出一点"
        }
        "Thrór's Map" => {
            assert_eq!(g.player(A).hand.len(), 1);
            use_card(g, id, false);
            assert_eq!(
                (
                    g.player(A).library.len(),
                    g.player(A).graveyard.len(),
                    g.player(A).hand.len()
                ),
                (18, 3, 1)
            );
            "进场找地，启动抓一弃一"
        }
        "Fellwar Stone" => {
            mana(g, id, 1, true);
            "对方有山脉时横置产一点"
        }
        "The Great Henge" | "The Alright Henge" => {
            mana(g, id, 2, true);
            if n == "The Great Henge" {
                assert_eq!(g.player(A).life, 32);
            }
            "横置产两点"
        }
        "Necklace of Girion" => {
            let c = crow();
            mana(g, id, 1, true);
            for _ in 0..100 {
                if g.active == A
                    && g.step == mtg_engine::Step::Main1
                    && g.player(A).hand.len() > 0
                    && g.pending().player() == Some(A)
                {
                    break;
                }
                let (p, act) = mtg_engine::scenario::default_answer(g).unwrap();
                g.submit(p, act).unwrap();
            }
            let land = g.player(A).hand[0];
            g.submit(
                A,
                Action::PlayLand {
                    card: land,
                    back: false,
                },
            )
            .unwrap();
            settle(g);
            assert_eq!(g.card_view(c).power, Some(2));
            "横置产一点，下树林触发加攻"
        }
        "Rainveil Rejuvenator" => {
            assert_eq!(g.player(A).library.len(), 17);
            "进场磨三张"
        }
        "Naga Vitalist"
        | "Quirion Explorer"
        | "Sylvok Explorer"
        | "Deal Broker"
        | "Loran of the Third Path"
        | "Blood Cultist"
        | "Vampiric Dragon" => {
            if n == "Loran of the Third Path" {
                assert_eq!(g.player(B).graveyard.len(), 2);
            }
            for _ in 0..90 {
                if g.active == A
                    && g.step == mtg_engine::Step::Main1
                    && g.player(A).hand.len() > 0
                    && matches!(g.pending(), Decision::Priority { .. })
                    && g.pending().player() == Some(A)
                {
                    break;
                }
                let (p, act) = mtg_engine::scenario::default_answer(g).unwrap();
                g.submit(p, act).unwrap();
            }
            match n {
                "Naga Vitalist" | "Quirion Explorer" | "Sylvok Explorer" => {
                    mana(g, id, 1, true);
                    "后续回合横置产一点"
                }
                "Deal Broker" => {
                    let len = g.player(A).library.len();
                    let gy = g.player(A).graveyard.len();
                    use_card(g, id, false);
                    assert_eq!(
                        (g.player(A).library.len(), g.player(A).graveyard.len()),
                        (len - 1, gy + 1)
                    );
                    "横置抓一弃一"
                }
                "Loran of the Third Path" => {
                    let len = g.player(A).library.len();
                    let len2 = g.player(B).library.len();
                    use_card(g, id, false);
                    assert_eq!(
                        (g.player(A).library.len(), g.player(B).library.len()),
                        (len - 1, len2 - 1)
                    );
                    "进场消灭神器，启动双方各抓一张"
                }
                _ => {
                    let pow = g.card_view(id).power.unwrap();
                    use_card(g, id, false);
                    assert_eq!(g.player(B).graveyard.len(), 2);
                    assert_eq!(g.card_view(id).power, Some(pow + 1));
                    "启动击杀对方生物，来源获得强化"
                }
            }
        }
        "Decoction Module" => {
            let c = crow();
            use_card(g, id, false);
            assert!(
                g.player(A).hand.contains(&c)
                    || g.player(A)
                        .hand
                        .iter()
                        .any(|&x| g.obj(x).card.name == "Storm Crow")
            );
            "启动回手己方风暴乌鸦"
        }
        _ => panic!("unhandled"),
    }
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .unwrap_or_else(|| panic!("absent {n}"))
}
fn has(g: &Game, ids: &[ObjectId], n: &str) -> bool {
    ids.iter().any(|&x| g.obj(x).card.name == n)
}
fn pow(g: &Game, id: ObjectId) -> i32 {
    g.card_view(id).power.unwrap()
}
fn choose(g: &Game, p: PlayerId) -> Action {
    if let Decision::PickCards {
        source: Some(id),
        options,
        min: 0,
        ..
    } = g.pending()
    {
        if g.obj(id).card.name == "Quicksmith Genius" {
            return Action::PickCards {
                cards: vec![options[0]],
            };
        }
    }
    if let Decision::PickTargets {
        source: Some(id),
        options,
        min,
        max,
        ..
    } = g.pending()
    {
        if matches!(
            g.obj(id).card.name.as_str(),
            "Smoldering Spires"
                | "Ob Nixilis, the Fallen"
                | "Bojuka Bog"
                | "Rhino, Terrible Trampler"
        ) {
            let choice = options.iter().copied().find(|t| match t {
                Target::Player(p) => {
                    *p == if g.obj(id).card.name == "Bojuka Bog"
                        && has(g, &g.battlefield, "Owlin Historian")
                    {
                        A
                    } else {
                        B
                    }
                }
                Target::Object(x) => {
                    g.obj(*x).card.name == "Storm Crow"
                        && g.obj(id).card.name == "Rhino, Terrible Trampler"
                        || g.obj(*x).card.name == "Runeclaw Bear"
                }
            });
            if let Some(t) = choice {
                return Action::PickTargets { targets: vec![t] };
            }
        }
        if min > 0 {
            return practice::bot(g, p);
        }
        let n = g.obj(id).card.name.as_str();
        let targets = options
            .iter()
            .copied()
            .filter(|t| matches!(t,Target::Object(x) if g.obj(*x).owner==B))
            .take(max)
            .collect::<Vec<_>>();
        if !targets.is_empty()
            && matches!(
                n,
                "Loran of the Third Path"
                    | "Crossroads Candleguide"
                    | "Powder Ganger"
                    | "Space Marine Devastator"
                    | "Rooftop Percher"
                    | "White Orchid Phantom"
                    | "Wreck Remover"
            )
        {
            return Action::PickTargets { targets };
        }
    }
    practice::bot(g, p)
}
fn next(g: &mut Game) {
    let mut other = false;
    for _ in 0..128 {
        if g.active == B {
            other = true
        }
        if other
            && g.active == A
            && g.step == Step::Main1
            && g.stack.is_empty()
            && g.pending().player() == Some(A)
        {
            return;
        }
        let (p, a) = mtg_engine::scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("turn")
}
fn extra_activation(g: &mut Game, id: ObjectId, n: &str) {
    if matches!(n, "Foundry Champion" | "Golden Egg" | "Omni-Cheese Pizza") {
        let root = practice::menu(g, &Default::default(), false).unwrap();
        assert!(root
            .choices
            .iter()
            .any(|o| matches!(o.answer,practice::Answer::PermanentMenu(Some(src)) if src==id)));
        let menu = practice::menu(
            g,
            &practice::Selection {
                permanent: Some(id),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let mut buttons = menu.choices.iter().filter(|o| {
            matches!(
                o.answer,
                practice::Answer::Submit(Action::Activate { .. } | Action::ActivateMana { .. })
            )
        });
        assert!(buttons.all(|o| !o.label.is_empty()));
        assert!(menu.choices.iter().any(|o| matches!(
            o.answer,
            practice::Answer::Submit(Action::Activate { index: 0, .. })
        )));
        if n == "Foundry Champion" {
            assert!(menu.choices.iter().any(|o| matches!(
                o.answer,
                practice::Answer::Submit(Action::Activate { index: 1, .. })
            )));
        } else {
            assert_eq!(
                menu.choices
                    .iter()
                    .filter(|o| matches!(
                        o.answer,
                        practice::Answer::Submit(Action::ActivateMana { .. })
                    ))
                    .count(),
                5
            );
        }
    }
    if matches!(
        n,
        "Archway Commons"
            | "Gateway Plaza"
            | "Rupture Spire"
            | "Transguild Promenade"
            | "Bojuka Bog"
            | "Mortuary Mire"
            | "Crumbling Vestige"
            | "Lotus Field"
            | "Rainveil Rejuvenator"
    ) {
        let mut h = g.clone();
        next(&mut h);
        let count = match n {
            "Lotus Field" => 3,
            "Rainveil Rejuvenator" => pow(&h, id) as usize,
            _ => 1,
        };
        mana(&mut h, id, count, true);
    }
    if matches!(n, "Golden Egg" | "Omni-Cheese Pizza") {
        let mut h = g.clone();
        mana(&mut h, id, 1, false);
        assert!(!h.battlefield.contains(&id));
    }
    if matches!(
        n,
        "Conduit Pylons"
            | "Hidden Grotto"
            | "Surveillance Room"
            | "Crystal Grotto"
            | "Rumble Arena"
            | "Plaza of Harmony"
    ) {
        use mtg_engine::mana::Color;
        let actions = g.legal_actions(A);
        let tapped_lands = |g: &Game| {
            g.battlefield
                .iter()
                .filter(|&&x| x != id && g.obj(x).controller == A && g.obj(x).tapped)
                .count()
        };
        for color in Color::ALL {
            let act = actions.iter().find(|a| matches!(a,
                Action::ActivateMana { source, index: 1, color: Some(c) } if *source == id && *c == color));
            if n == "Plaza of Harmony" && color == Color::R {
                // Orzhov and Simic Gates together produce every color except red.
                assert!(act.is_none());
                continue;
            }
            let mut h = g.clone();
            h.submit(A, act.expect("missing legal mana color").clone())
                .unwrap();
            assert!(h.obj(id).tapped);
            assert_eq!(
                tapped_lands(&h),
                tapped_lands(g) + usize::from(n != "Plaza of Harmony")
            );
            let pool = h.player(A).pool.units();
            assert_eq!(pool.len(), 1);
            assert_eq!((pool[0].source, pool[0].color), (Some(id), color.index()));
        }
    }
    if n == "Rathi Fiend" {
        let mut h = g.clone();
        next(&mut h);
        use_card(&mut h, id, false);
        assert!(has(&h, &h.battlefield, "Dauthi Mercenary"));
    }
    if n == "Lord of Tresserhorn" {
        let mut h = g.clone();
        use_card(&mut h, id, false);
        h.submit(A, Action::Pass).unwrap();
        h.submit(
            B,
            Action::cast(h.player(B).hand[0], vec![Target::Object(id)]),
        )
        .unwrap();
        settle(&mut h);
        assert!(h.battlefield.contains(&id) && h.obj(id).tapped);
    }
    if matches!(
        n,
        "The Great Henge" | "The Alright Henge" | "Decoction Module" | "Necklace of Girion"
    ) {
        let mut h = g.clone();
        next(&mut h);
        if n == "Necklace of Girion" {
            land(&mut h);
            next(&mut h);
        }
        assert_eq!(h.obj(h.player(A).hand[0]).card.name, "Runeclaw Bear");
        cast(&mut h);
        if n == "Decoction Module" {
            assert_eq!(
                h.player(A)
                    .counters
                    .get(&mtg_engine::card::CounterKind::Named("ENERGY".into())),
                Some(&1)
            );
        } else if n == "Necklace of Girion" {
            assert_eq!(pow(&h, find(&h, "Storm Crow")), 3);
        } else {
            let x = *h
                .battlefield
                .iter()
                .find(|&&x| h.obj(x).controller == A && h.obj(x).card.name == "Runeclaw Bear")
                .unwrap();
            assert_eq!(pow(&h, x), 3);
            assert_eq!(h.player(A).hand.len(), usize::from(n == "The Great Henge"));
        }
    }
    if matches!(n, "Veloheart Bike" | "Spotcycle Scouter") {
        let mut h = g.clone();
        use_card(&mut h, id, false);
        assert!(h.is_creature(id));
    }
    if n == "Aetherwind Basker" {
        let mut h = g.clone();
        next(&mut h);
        attack(&mut h, id);
        assert_eq!(
            h.player(A)
                .counters
                .get(&mtg_engine::card::CounterKind::Named("ENERGY".into())),
            Some(&4)
        );
    }
    if n == "Foundry Champion" {
        let act = g
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { source, index: 1, .. } if *source == id))
            .unwrap();
        let mut h = g.clone();
        h.submit(A, act).unwrap();
        settle(&mut h);
        assert_eq!(
            h.card_view(id).toughness,
            Some(g.card_view(id).toughness.unwrap() + 1)
        );
    }
}
fn respond(g: &mut Game, target: ObjectId) {
    if g.pending().player() == Some(A) {
        g.submit(A, Action::Pass).unwrap();
    }
    g.submit(
        B,
        Action::cast(g.player(B).hand[0], vec![Target::Object(target)]),
    )
    .unwrap();
    settle(g);
}
fn land(g: &mut Game) -> String {
    let card = g.player(A).hand[0];
    g.submit(A, Action::PlayLand { card, back: false }).unwrap();
    settle(g)
}
fn cast(g: &mut Game) -> String {
    let card = g.player(A).hand[0];
    g.submit(A, Action::cast(card, vec![])).unwrap();
    settle(g)
}
fn tokens(g: &Game) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| g.obj(id).token && g.obj(id).controller == A)
        .count()
}
fn attack(g: &mut Game, id: ObjectId) {
    for _ in 0..15 {
        if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
            break;
        }
        let p = g.pending().player().unwrap();
        g.submit(p, Action::Pass).unwrap();
    }
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
    for _ in 0..48 {
        if g.step == Step::Main2 {
            return;
        }
        let (p, a) = mtg_engine::scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("combat")
}
// Draw the follow-up on the next turn so the original AI cast has no competing spell.
fn follow_up(row: &Value) {
    let n = row["name"].as_str().unwrap();
    let mut fixture = row["fixture"].clone();
    fixture["players"][0]["library"] = serde_json::json!([n, n, n, n, n, n]);
    let mut g = mtg_engine::scenario::build(
        &mut practice::catalog_db(&[]),
        &serde_json::from_value(fixture).unwrap(),
    )
    .unwrap();
    cast(&mut g);
    let first = find(&g, n);
    next(&mut g);
    cast(&mut g);
    if n == "Nikko-Onna" {
        assert!(!g.battlefield.contains(&first));
        assert!(has(&g, &g.player(A).hand, n));
        assert_ne!(find(&g, n), first);
    } else {
        assert_eq!(pow(&g, first), 1);
    }
}
pub(super) fn check(mut game: Game, row: &Value) {
    let g = &mut game;
    let n = row["name"].as_str().unwrap();
    let seq = row["seq"].as_u64().unwrap();
    let source = g.player(A).hand[0];
    assert_eq!(g.obj(source).card.name, n);
    if row["cost_case"] == true {
        verify(g, n);
        return;
    }
    let crow = find(g, "Storm Crow");
    let bear = find(g, "Runeclaw Bear");
    if matches!(seq, 1258 | 1391) {
        follow_up(row);
    }
    if seq == 1431 {
        let mut h = g.clone();
        use_card(&mut h, source, false);
        draw(&h);
        assert!(has(&h, &h.player(A).graveyard, n));
    }
    if matches!(seq, 1284 | 1356) {
        let mut h = g.clone();
        let mut spell = Action::cast(source, vec![]);
        if let Action::Cast { choices, .. } = &mut spell {
            choices.times = 1;
        }
        h.submit(A, spell).unwrap();
        settle(&mut h);
        assert_eq!(tokens(&h), 1);
        assert!(has(&h, &h.player(B).graveyard, "Bone Saw"));
    }
    if matches!(seq, 1249 | 1415 | 1429) {
        respond(g, crow);
        assert!(!g.battlefield.contains(&crow));
    }
    if matches!(seq, 1339 | 1374 | 1403) {
        attack(g, crow);
        assert_eq!(g.player(B).life, 29);
    }
    if matches!(seq, 1383 | 1386 | 1421 | 1432) {
        assert!(!g.knows(A, g.player(B).hand[0]));
    }
    if seq == 1337 {
        let aura = g.player(A).hand[1];
        g.submit(A, Action::cast(aura, vec![Target::Object(bear)]))
            .unwrap();
        settle(g);
        assert!(has(g, &g.battlefield, "Pacifism"));
    }
    let play = practice::bot(g, A);
    assert!(
        matches!(play,Action::Cast{card,..}|Action::PlayLand{card,..} if card==source),
        "AI {play:?}"
    );
    g.submit(A, play).unwrap();
    if seq == 1324 {
        // Both modes start at this entry trigger, before either result is known.
        let mut pending = g.clone();
        for _ in 0..8 {
            let Decision::Priority { player } = pending.pending() else {
                break;
            };
            pending.submit(player, Action::Pass).unwrap();
        }
        let Decision::PickOptions {
            options,
            min: 1,
            max: 1,
            ..
        } = pending.pending()
        else {
            panic!("expected modal entry, got {:?}", pending.pending())
        };
        assert_eq!(options.len(), 2);
        for mode in 0..2 {
            let mut h = pending.clone();
            h.submit(A, Action::PickOptions { picks: vec![mode] })
                .unwrap();
            settle(&mut h);
            let body = find(&h, n);
            assert_eq!(pow(&h, body), if mode == 0 { 3 } else { 2 });
            assert_eq!(tokens(&h), mode);
            if mode == 1 {
                let token = *h.battlefield.iter().find(|&&x| h.obj(x).token).unwrap();
                assert_eq!(pow(&h, token), 1);
                assert!(h.card_view(token).keywords.contains(&Keyword::Flying));
            }
        }
    }
    let tr = settle(g);
    if seq == 1353 {
        let mut h = g.clone();
        next(&mut h);
        assert!(has(&h, &h.battlefield, n));
    }
    let id = || find(g, n);
    match seq {
        1249 | 1415 => assert!(!g.battlefield.contains(&bear)),
        1429 => assert_eq!(g.player(A).hand.len(), 1),
        1251 => assert_eq!(g.obj(bear).damage, 1),
        1258 => assert!(has(g, &g.player(B).graveyard, "Glorious Anthem")),
        1278 => assert!(
            has(g, &g.player(A).graveyard, "Moldgraf Monstrosity") && has(g, &g.battlefield, n)
        ),
        1282 | 1311 | 1379 => {
            draw(g);
            assert!(!tr.is_empty() || seq == 1379);
        }
        1284 | 1356 => assert!(has(g, &g.player(B).graveyard, "Bone Saw")),
        1288 => assert!([id(), crow]
            .iter()
            .any(|&x| g.card_view(x).keywords.contains(&Keyword::Trample))),
        1293 | 1361 | 1391 | 1411 => {
            assert!(tr.contains("Arrange"));
            if seq == 1361 {
                extra_activation(g, id(), n);
            }
        }
        1296 => {
            assert_eq!(g.player(A).life, 32);
            assert!(pow(g, id()) > 1);
        }
        1299 => assert_eq!(g.player(A).pool.units().len(), 1),
        1307 | 1376 => assert_eq!(g.player(A).hand.len(), 1),
        1313 => {
            assert_eq!(g.player(A).life, 33);
            assert!(g.player(B).graveyard.is_empty());
        }
        1322 => {
            assert_eq!(g.player(B).exile.len(), 1);
            assert_eq!(g.player(B).library.len(), 19);
        }
        1324 => assert!(tokens(g) == 1 || pow(g, id()) == 3),
        1339 => {
            assert_eq!(g.player(A).library.len(), 19);
            assert_eq!(g.player(A).graveyard.len(), 3);
        }
        1342 => assert!(!tr.is_empty() && g.player(A).library.len() == 20),
        1348 => {
            assert_eq!(g.obj(bear).controller, A);
            assert!(g.card_view(bear).keywords.contains(&Keyword::Haste));
            next(g);
            assert_eq!(g.obj(bear).controller, B);
        }
        1357 => {
            assert_eq!(g.player(B).life, 29);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        1362 | 1428 => {
            assert_eq!(tokens(g), 1);
            let v = if seq == 1362 { 1 } else { 2 };
            assert!(pow(g, crow) == 1 + v || pow(g, bear) == 2 + v);
        }
        1363 => {
            let x = id();
            assert_eq!(g.player(A).life, 32);
            assert_eq!(g.player(B).exile.len(), 1);
            assert_eq!(tokens(g), 1);
            respond(g, x);
            assert!(g.player(B).exile.is_empty());
        }
        1372 => {
            assert_eq!(g.player(A).hand.len(), 1);
            assert_eq!(g.player(B).exile.len() + g.player(A).exile.len(), 1);
        }
        1374 => assert!(g.player(B).life == 27 || !g.battlefield.contains(&bear)),
        1378 => assert_eq!(pow(g, crow), 2),
        1403 => assert!(has(g, &g.battlefield, "Fugitive Wizard")),
        1406 => {
            assert_eq!(tokens(g), 1);
            assert_eq!(pow(g, id()), 3);
        }
        1408 => {
            assert!(!g.battlefield.contains(&crow));
            assert!(tr.contains("Arrange"));
        }
        1417 => assert!([id(), crow]
            .iter()
            .any(|&x| g.card_view(x).keywords.contains(&Keyword::Vigilance))),
        1426 => {
            assert!(has(g, &g.player(B).graveyard, "Orzhov Guildgate"));
            assert_eq!(g.player(B).library.len(), 19);
        }
        1241 | 1264 | 1308 | 1312 | 1332 | 1388 | 1401 => {
            let x = id();
            next(g);
            let p = if seq == 1308 { 0 } else { pow(g, x) };
            land(g);
            match seq {
                1241 => assert_eq!(pow(g, x), 4),
                1264 => {
                    assert_eq!(pow(g, x), p + 3);
                    assert!(g.player(B).life == 27 || g.player(A).life == 27);
                }
                1308 => assert!(pow(g, crow) == 2 || g.player(A).life == 32),
                1312 => assert_eq!(g.obj(bear).controller, A),
                1332 => {
                    assert_eq!(pow(g, x), p + 1);
                    attack(g, x);
                    assert_eq!(tokens(g), 1);
                }
                1388 => assert!(has(g, &g.player(A).exile, "Bone Saw")),
                _ => assert_eq!(pow(g, x), 2 * p),
            }
        }
        1242 | 1323 | 1336 | 1350 | 1423 => {
            let x = id();
            next(g);
            let trace = cast(g);
            match seq {
                1242 => {
                    assert!(!g.battlefield.contains(&x));
                    assert_eq!(g.player(B).life, 27);
                }
                1323 => {
                    assert!(has(g, &g.player(A).exile, n));
                    next(g);
                    assert!(has(g, &g.battlefield, n));
                }
                1336 => assert_eq!(pow(g, find(g, "Fugitive Wizard")), 3),
                1350 => assert!(trace.contains("Arrange")),
                _ => {
                    assert_eq!(pow(g, crow), 2);
                    assert_eq!(g.player(B).life, 29);
                }
            }
        }
        1326 | 1422 | 1427 => {
            let x = id();
            let p = pow(g, x);
            if seq == 1422 {
                use_card(g, x, false);
                assert!(g.card_view(x).keywords.contains(&Keyword::Deathtouch));
            }
            respond(g, find(g, "Glorious Anthem"));
            match seq {
                1326 => assert_eq!(pow(g, x), p),
                1422 => assert_eq!(tokens(g), 1),
                _ => assert_eq!(g.player(B).life, 29),
            }
        }
        1347 | 1410 => {
            let x = id();
            respond(g, x);
            assert!(has(g, &g.player(A).hand, n));
        }
        1273 | 1274 => {
            let x = id();
            let count = if seq == 1273 { 2 } else { 1 };
            assert_eq!(g.player(B).exile.len() + g.player(A).exile.len(), count);
            if seq == 1273 {
                let p = pow(g, x);
                use_card(g, x, false);
                assert_eq!(pow(g, x), p + 1);
            }
            respond(g, x);
            assert_eq!(g.player(B).exile.len() + g.player(A).exile.len(), 0);
        }
        1238 | 1246 | 1252 | 1259 | 1260 | 1268 | 1275 | 1276 | 1289 | 1294 | 1315 | 1320
        | 1321 | 1331 | 1335 | 1353 | 1367 | 1382 | 1384 | 1389 | 1390 | 1418 | 1430 => {
            let initial = g.battlefield.clone();
            let x = id();
            if seq == 1335 {
                assert_eq!(pow(g, x), 30);
            }
            if seq == 1430 {
                assert_eq!(g.player(A).exile.len(), 1);
            }
            respond(g, if matches!(seq, 1294 | 1353) { crow } else { x });
            assert!(!g.battlefield.contains(&x) || seq == 1353);
            match seq {
                1238 | 1430 => assert_eq!(g.player(A).hand.len(), 1),
                1246 => {
                    assert_eq!(g.player(A).exile.len(), 1);
                    assert!(has(g, &g.battlefield, "Fugitive Wizard"));
                    assert!(has(g, &g.battlefield, "Runeclaw Bear"));
                }
                1252 => assert_eq!(pow(g, find(g, n)), 1),
                1259 => {
                    draw(g);
                    assert_eq!(g.player(B).library.len(), 19);
                }
                1260 => assert!(!g.battlefield.contains(&bear)),
                1268 => assert_eq!(g.player(B).life, 28),
                1275 => draw(g),
                1276 => assert!(g.player(B).hand.is_empty()),
                1289 | 1418 | 1331 => {
                    let count = if seq == 1331 { 3 } else { 1 };
                    assert_eq!(g.player(A).library.len(), 20 - count);
                    assert_eq!(
                        g.battlefield
                            .iter()
                            .filter(|&&i| !initial.contains(&i)
                                && g.obj(i).card.name
                                    == if seq == 1331 { "Forest" } else { "Island" }
                                && g.obj(i).tapped)
                            .count(),
                        count
                    );
                }
                1294 => assert_eq!(tokens(g), 4),
                1315 => assert!(g.player(B).life == 27 || !g.battlefield.contains(&bear)),
                1320 => assert!(!g.battlefield.contains(&bear) && g.battlefield.contains(&crow)),
                1321 => {
                    assert_eq!(g.player(A).library.len(), 21);
                    assert_eq!(g.player(B).library.len(), 21);
                }
                1335 => assert_eq!(g.player(A).library.len(), 21),
                1353 => {
                    assert_eq!(g.player(B).exile.len(), 1);
                    next(g);
                    let returned = find(g, "Runeclaw Bear");
                    assert_eq!(g.obj(returned).controller, A);
                    assert_eq!(pow(g, returned), 4);
                    assert!(has(g, &g.player(A).graveyard, n));
                }
                1367 => assert_eq!(tokens(g), 1),
                1382 => assert!(
                    has(g, &g.player(A).hand, "Fugitive Wizard") && has(g, &g.player(A).exile, n)
                ),
                1384 | 1390 => {
                    assert_eq!(g.player(A).hand.len(), 1);
                    assert_eq!(g.player(A).library.len(), if seq == 1384 { 18 } else { 17 });
                }
                1389 => assert_eq!((g.player(A).life, g.player(B).life), (31, 29)),
                _ => unreachable!(),
            }
        }
        1240 | 1366 => assert_eq!(g.tickets_of(A), if seq == 1240 { 1 } else { 2 }),
        1247 => {
            assert!(tr.contains("PickCards"));
            assert_eq!(
                g.obj(*g.player(A).library.last().unwrap()).card.name,
                "Glorious Anthem"
            );
        }
        1256 => {
            next(g);
            cast(g);
            assert_eq!(g.player(A).hand.len(), 1);
            assert_eq!(g.player(A).library.len(), 18);
        }
        1269 => {
            let x = id();
            respond(g, x);
            next(g);
            cast(g);
            assert!(has(g, &g.player(A).hand, n));
        }
        1271 | 1364 => assert_eq!(g.monarch(), Some(A)),
        1280 => {
            let x = id();
            assert!(g.obj(x).tapped && !tr.is_empty());
            next(g);
            mana(g, x, 1, true);
        }
        1281 => {
            assert_eq!(g.player(A).life, 33);
            let x = id();
            extra_activation(g, x, n);
            mana(g, x, 1, true);
        }
        1298 => {
            next(g);
            let c = *g
                .player(A)
                .hand
                .iter()
                .find(|&&x| g.obj(x).card.name == "Bone Saw")
                .unwrap();
            g.submit(A, Action::cast(c, vec![])).unwrap();
            settle(g);
            assert_eq!(g.player(A).graveyard.len(), 3);
            assert_eq!(g.player(A).library.len(), 18);
        }
        1302 | 1416 => {
            let c = g.player(A).hand[0];
            if seq == 1302 {
                assert!(g.card_view(c).keywords.contains(&Keyword::Haste));
            } else {
                assert_eq!(pow(g, c), 32);
            }
        }
        1306 => {
            let x = id();
            assert_eq!(g.player(A).library.len() + g.player(B).library.len(), 37);
            use_card(g, x, false);
            assert_eq!(g.player(A).library.len() + g.player(B).library.len(), 38);
        }
        1309 => {
            let x = id();
            use_card(g, x, false);
            assert_eq!(g.player(B).life, 29);
            respond(g, x);
            assert_eq!(g.player(B).life, 24);
        }
        1310 => {
            assert_eq!(g.player(B).graveyard.len() + g.player(A).graveyard.len(), 4);
            assert_eq!(pow(g, crow) + pow(g, bear), 6);
        }
        1333 | 1349 => {
            let x = id();
            assert!(g.obj(x).tapped);
            if seq == 1333 {
                assert!(g
                    .card_view(crow)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, Keyword::Protection(_))))
            } else {
                assert!(g.card_view(bear).keywords.contains(&Keyword::CantBlock));
            }
            next(g);
            mana(g, x, 1, true);
        }
        1340 => {
            assert_eq!(g.player(A).library.len(), 21);
            assert!(!has(g, &g.battlefield, n));
        }
        1355 => {
            for _ in 0..60 {
                if g.active == B && g.step == Step::Main1 {
                    break;
                }
                let (p, a) = mtg_engine::scenario::default_answer(g).unwrap();
                g.submit(p, a).unwrap();
            }
            assert_eq!(g.active, B);
            assert_eq!(g.step, Step::Main1);
            assert!(g.cant_block(bear));
            assert!(!g.attack_candidates().contains(&bear));
            next(g);
            assert!(!g.cant_block(bear));
        }
        1365 => {
            let x = id();
            next(g);
            attack(g, x);
            assert!(g.obj(x).tapped);
            cast(g);
            assert!(!g.obj(x).tapped);
        }
        1371 => {
            let x = id();
            next(g);
            let forest = find(g, "Forest");
            let a = g
                .legal_actions(A)
                .into_iter()
                .find(|a| matches!(a,Action::ActivateMana{source,..} if *source==forest))
                .unwrap();
            g.submit(A, a).unwrap();
            assert!(g.obj(forest).tapped);
            use_card(g, x, false);
            assert!(g.obj(x).tapped && !g.obj(forest).tapped);
            land(g);
            assert!(!g.obj(x).tapped);
        }
        1383 | 1386 | 1421 | 1432 => assert!(g.knows(A, g.player(B).hand[0])),
        1398 => {
            let x = id();
            assert_eq!(g.player(B).exile.len(), 1);
            respond(g, x);
            assert_eq!(g.player(B).library.len(), 19);
        }
        1424 => {
            let x = id();
            assert_eq!(g.player(A).hand.len(), 1);
            let drawn = g.player(A).hand[0];
            assert!(has(g, &g.player(A).hand, "Island"));
            respond(g, x);
            assert_eq!(g.player(A).hand.len(), 1);
            assert_ne!(g.player(A).hand[0], drawn);
        }
        1431 => {
            let x = id();
            assert_eq!(g.player(A).life, 31);
            assert_eq!(g.player(B).exile.len(), 1);
            next(g);
            attack(g, x);
            assert_eq!(g.player(A).life, 32);
        }

        1270 => {
            let x = id();
            assert!(tr.contains("Arrange"));
            next(g);
            land(g);
            assert_eq!(pow(g, x), 3);
            assert!(g.player(A).graveyard.is_empty());
        }
        1314 | 1433 => {
            let x = id();
            if seq == 1314 {
                next(g);
            }
            let blocker = if seq == 1314 {
                find(g, "Fugitive Wizard")
            } else {
                bear
            };
            let len = g.player(A).library.len();
            for _ in 0..48 {
                if g.step == Step::Main2 {
                    break;
                }
                let (p, act) = match g.pending() {
                    Decision::DeclareAttackers { .. } => (
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(x, Target::Player(B))],
                        },
                    ),
                    Decision::DeclareBlockers { .. } => (
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(blocker, x)],
                        },
                    ),
                    Decision::Priority { player, .. } => (player, Action::Pass),
                    _ => {
                        let player = g.pending().player().unwrap();
                        (player, practice::bot(g, player))
                    }
                };
                g.submit(p, act).unwrap();
            }
            assert!(!g.battlefield.contains(&blocker));
            assert!(g.battlefield.contains(&x));
            if seq == 1314 {
                assert_eq!(g.player(A).library.len(), len - 1);
            } else {
                assert_eq!(pow(g, x), 8);
            }
        }
        1337 => assert!(has(g, &g.player(A).graveyard, "Pacifism")),
        1395 => {
            assert_eq!((g.player(A).life, g.player(B).life), (31, 29));
            assert!(!g.battlefield.contains(&bear) && !g.battlefield.contains(&crow));
        }
        _ => panic!("Unknown cost fixture {seq}: {n}"),
    }
}
