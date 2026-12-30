//! Wave 190 modal spells, additional costs and combat-damage triggers.
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
const BEAR: &str = "Runeclaw Bear";
const BIG: &str = "Rumbling Baloth";
const CROW: &str = "Storm Crow";
const GEAR: &str = "Bone Saw";
fn id(row: &Value) -> u64 {
    row["case"].as_u64().unwrap()
}
fn count(g: &Game, z: &[ObjectId], name: &str) -> usize {
    z.iter().filter(|&&x| g.obj(x).card.name == name).count()
}
fn find(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == name)
        .unwrap_or_else(|| panic!("missing {name}"))
}
fn token(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&x| {
            g.obj(x).token && g.obj(x).controller == A && g.characteristics(x).types.has_subtype(n)
        })
        .count()
}
fn plus(g: &Game, c: ObjectId) -> i32 {
    g.obj(c)
        .counters
        .get(&CounterKind::P1P1)
        .copied()
        .unwrap_or(0)
}
fn submit(g: &mut Game, act: Action) {
    let who = g.pending().player().unwrap();
    g.submit(who, act.clone())
        .unwrap_or_else(|e| panic!("bad {act:?}: {e:?}"));
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if matches!(id(row), 50 | 60) {
        let o = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[o.0 as usize]).tapped = true;
    }
}
pub(super) fn check(mut g: Game, row: &Value) {
    other_modes(row);
    alternative_price(row);
    prepare(&mut g, row);
    let source = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..} if card==source),
        "AI {} {ai:?}",
        id(row)
    );
    submit(&mut g, ai);
    assert!(!g.stack.is_empty());
    for _ in 0..64 {
        let who = g.pending().player().unwrap();
        if matches!(g.pending(), Decision::Priority { .. }) {
            if g.stack.is_empty() {
                assert!(!g.player(A).hand.contains(&source));
                return;
            }
            submit(&mut g, Action::Pass)
        } else {
            let a = practice::bot(&g, who);
            submit(&mut g, a)
        }
    }
    panic!("bot stalled")
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    let s = id(row);
    let key = |k: &str| m.choices.iter().position(|c| c.key == k);
    if sel.cast_path.is_some() && m.kind == "dialog" {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::CastPath(path)if path.modes.as_ref().is_some_and(|modes|json!(modes)==row["mode"])))
     .or_else(||key("choice:0")).or_else(||key("choice:1")).or_else(||key("ok"));
    }
    if m.kind == "InputSelectTargets" {
        if matches!(s, 12 | 77) && key("player:1").is_some() {
            return key("player:1");
        }
        if key("player:2").is_some() {
            return key("player:2");
        }
        let want = if matches!(s, 4 | 9 | 11 | 13 | 19 | 47 | 53 | 57 | 70 | 89) {
            B
        } else {
            A
        };
        if let Some((_, i)) = m
            .choices
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let raw = c.key.strip_prefix("card:")?.parse::<u32>().ok()?;
                let obj = ObjectId(raw - 1);
                Some(((g.obj(obj).controller != want, !g.is_creature(obj)), i))
            })
            .min()
        {
            return Some(i);
        }
    }
    if let Decision::PickCards { max, .. } = g.pending() {
        if sel.cards.len() < max {
            return m
                .choices
                .iter()
                .position(|c| matches!(c.answer,Answer::Toggle(i) if !sel.cards.contains(&i)));
        }
    }
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let s = id(row);
    let n = row["name"].as_str().unwrap();
    let a = g.player(A);
    let b = g.player(B);
    if row["damage"] == true {
        let card = find(g, n);
        assert_eq!(g.obj(card).controller, A);
        assert!(g.obj(card).moved_from.is_some());
        return;
    }
    let gone = |name: &str| assert_eq!(count(g, &b.graveyard, name), 1, "{name}");
    let exile = |name: &str| assert_eq!(count(g, &b.exile, name), 1, "{name}");
    let hand = |name: &str| assert_eq!(count(g, &a.hand, name), 1, "{name}");
    let life = |p, q| assert_eq!((a.life, b.life), (p, q));
    let draw = |k: usize| assert_eq!(a.hand.len(), k);
    let pt = |p, t| {
        let c = g.card_view(find(g, BEAR));
        assert_eq!((c.power, c.toughness), (Some(p), Some(t)))
    };
    let keyword = |kw: Keyword| assert!(g.card_view(find(g, BEAR)).keywords.contains(&kw));
    assert_eq!(count(g, &a.graveyard, n), 1, "spell disposition");
    match s {
        1 | 90 => exile(CROW),
        4 => {
            exile(CROW);
            assert_eq!(a.graveyard.len(), 2)
        }
        5 => draw(3),
        8 | 46 | 72 => gone("Fervor"),
        9 => {
            exile(CROW);
            pt(1, 1)
        }
        10 | 11 | 14 | 15 | 44 | 62 | 82 | 101 => gone(CROW),
        12 | 65 | 102 => draw(2),
        13 | 53 => assert_eq!(count(g, &b.hand, CROW), 1),
        17 | 93 => hand(BIG),
        18 => {
            hand("Fervor");
            gone("Fervor")
        }
        19 | 47 | 57 | 70 | 89 => {
            gone(CROW);
            assert_eq!(count(g, &a.graveyard, BEAR), 1);
            if s == 57 {
                life(40, 38)
            }
        }
        20 | 27 | 35 | 63 | 74 | 76 => gone(GEAR),
        21 => pt(3, 3),
        22 => {
            assert_eq!(count(g, &a.graveyard, "Memnite"), 1);
            draw(2)
        }
        28 => life(45, 40),
        30 => hand("Forest"),
        31 => {
            gone(CROW);
            life(35, 40)
        }
        32 => {
            gone(GEAR);
            gone("Mana Confluence")
        }
        34 => assert_eq!(b.hand.len(), 1),
        36 | 103 => pt(4, 4),
        37 => assert_eq!(token(g, "Goblin"), 2),
        40 => {
            assert_eq!(a.library.len(), 15);
            assert!(g.battlefield.iter().all(|&c| g.obj(c).tapped))
        }
        41 | 77 => {
            life(38, 40);
            draw(2)
        }
        43 => keyword(Keyword::FirstStrike),
        48 => {
            exile(CROW);
            life(40, 44)
        }
        49 => life(44, 40),
        50 | 71 | 86 => {
            pt(3, 3);
            assert_eq!(plus(g, find(g, BEAR)), 1);
            if s == 50 {
                assert!(!g.obj(find(g, BEAR)).tapped)
            }
            if s == 86 {
                keyword(Keyword::Hexproof)
            }
        }
        52 => assert_eq!(g.obj(find(g, BIG)).controller, A),
        54 => life(43, 37),
        56 => {
            life(41, 40);
            gone("Fugitive Wizard")
        }
        60 => {
            pt(3, 2);
            keyword(Keyword::Indestructible);
            assert!(!g.obj(find(g, BEAR)).tapped)
        }
        64 => life(40, 38),
        66 => pt(5, 4),
        67 => pt(4, 1),
        69 => {
            let c = g.card_view(find(g, CROW));
            assert_eq!((c.power, c.toughness), (Some(0), Some(1)))
        }
        73 => {
            gone(GEAR);
            life(43, 40)
        }
        79 => pt(5, 5),
        81 => {
            hand("Memnite");
            hand(GEAR)
        }
        83 => assert!(b.hand.is_empty()),
        87 => life(40, 39),
        88 => assert_eq!(count(g, &b.hand, GEAR), 1),
        92 => {
            life(42, 40);
            exile(BIG)
        }
        95 => exile(GEAR),
        96 => life(40, 37),
        104 => assert!(g.obj(find(g, CROW)).tapped),
        105 => assert_eq!(token(g, "Goblin"), 2),
        106 => hand(BEAR),
        107 => {
            draw(2);
            assert_eq!(b.hand.len(), 4)
        }
        _ => panic!("missing verification {s}"),
    }
}

// The client path above exercises a legal mode or pair. For every other
// printed mode, cast it independently and check its own result.
thread_local! {
 static MODAL_DB:std::cell::RefCell<mtg_engine::CardDb>=std::cell::RefCell::new(practice::catalog_db(&[]));
}
fn other_modes(row: &Value) {
    let selected = row["mode"].as_array().unwrap();
    if selected.is_empty() {
        return;
    }
    let n = row["name"].as_str().unwrap();
    let script = practice::printing_by_key(row["key"].as_str().unwrap()).script;
    let choices = script
        .split_once("Choices$ ")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .split(',')
        .count();
    for m in 0..choices {
        if selected.len() == 1 && selected[0] == m {
            continue;
        }
        let i = id(row);
        let branch = (i, m);
        let counter = matches!(branch, (8, 0) | (28, 1) | (72, 0) | (88, 0));
        let spell = if i == 88 { "Memnite" } else { "Raging Goblin" };
        let hand = if branch == (43, 2) {
            vec![n, "Holy Strength"]
        } else {
            vec![n]
        };
        let enemy_hand = if counter {
            vec![spell]
        } else {
            vec![GEAR, "Forest"]
        };
        let fixture=serde_json::from_value(json!({"name":"secondary mode","start":{"turn":5,"active":u8::from(counter),"phase":"main1"},
   "players":[{"life":40,"hand":hand,"battlefield":["Plains","Plains","Island","Island","Mountain","Mountain","Swamp","Swamp","Forest","Forest","Andoria",BEAR],
   "library":[BEAR,BEAR,BEAR,BEAR,BEAR,GEAR,"Fervor","Forest"],"graveyard":[BIG,"Fervor","Memnite"]},
   {"life":40,"hand":enemy_hand,"battlefield":["Mountain",CROW,"Gigantosaurus","Steel Wall","Fugitive Wizard",GEAR,"Fervor","Mana Confluence"],
     "graveyard":["Shock"],"library":["Forest","Forest"]}]})).unwrap();
        let mut g = MODAL_DB
            .with(|db| mtg_engine::scenario::build(&mut db.borrow_mut(), &fixture).unwrap());
        let own = find(&g, BEAR);
        let other = find(&g, CROW);
        if counter {
            let c = g.player(B).hand[0];
            submit(&mut g, Action::cast(c, vec![]));
            submit(&mut g, Action::Pass);
        }
        if branch == (43, 2) {
            let aura = g.player(A).hand[1];
            submit(&mut g, Action::cast(aura, vec![Target::Object(own)]));
            settle_until(&mut g, ready);
        }
        if branch == (46, 0) {
            std::sync::Arc::make_mut(&mut g.objects[other.0 as usize]).tapped = true;
        }
        if branch == (74, 1) {
            settle_until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(own, Target::Player(B))],
                },
            );
            settle_until(&mut g, ready);
        }
        let obj = |n: &str| Some(Target::Object(find(&g, n)));
        let want = match branch {
            (1 | 13 | 15 | 32 | 66 | 87 | 90 | 92, _) if !matches!(branch, (13, 1) | (32, 1)) => {
                obj(GEAR)
            }
            (10 | 32, 1) => obj("Mana Confluence"),
            (12, 1) | (17, 1) | (62, 2) | (67, 2) | (69, 1) => Some(Target::Player(B)),
            (13 | 35 | 52 | 64 | 79 | 96 | 101, 1) | (28 | 54 | 56, 2) | (46, 0) => {
                Some(Target::Object(other))
            }
            (14 | 18 | 49 | 76, 1) => obj("Fervor"),
            (17, 2)
            | (30, 2)
            | (34, _)
            | (40, 1)
            | (49, 2)
            | (50, 1)
            | (56, 1)
            | (63, 1)
            | (67, 0)
            | (71, 1)
            | (72, 2)
            | (74, 1)
            | (77, 1)
            | (104, 1)
            | (106, 1) => Some(Target::Object(own)),
            (18, 0) => Some(Target::Object(g.player(A).graveyard[1])),
            (20, 1) => obj("Steel Wall"),
            (21 | 60 | 86, 1) | (95, 2) => obj("Gigantosaurus"),
            (27, 0) => obj("Andoria"),
            (30 | 62, 1) | (40, 2) => Some(Target::Object(g.player(A).graveyard[0])),
            (35 | 76, 2) | (93, 0) => Some(Target::Object(g.player(B).graveyard[0])),
            (43 | 83, 1) => Some(Target::Player(A)),
            (43, 2) => obj("Holy Strength"),
            (81, 1) => Some(Target::Object(g.player(A).graveyard[2])),
            _ if counter => Some(Target::Object(g.stack[0].source)),
            _ => None,
        };
        let source = g.player(A).hand[0];
        let mut cast = Action::cast(source, want.into_iter().collect());
        if let Action::Cast { choices, .. } = &mut cast {
            choices.modes = vec![m];
        }
        g.submit(A, cast)
            .unwrap_or_else(|e| panic!("{n} {m}: {e:?}"));
        settle_until(&mut g, ready);
        let a = g.player(A);
        let b = g.player(B);
        let dead = |name: &str| assert_eq!(count(&g, &b.graveyard, name), 1, "{n} mode {m} victim");
        let hand = |name: &str| assert_eq!(count(&g, &a.hand, name), 1, "{n} mode {m} hand");
        let pt = |p, t| {
            let v = g.card_view(own);
            assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{n} mode {m}")
        };
        let kw = |k: Keyword| assert!(g.card_view(own).keywords.contains(&k), "{n} mode {m} {k:?}");
        assert_eq!(count(&g, &a.graveyard, n), 1, "{n} mode {m}");
        match branch {
            (1 | 90, 1) => assert_eq!(count(&g, &b.exile, GEAR), 1),
            (10 | 32, 1) => dead("Mana Confluence"),
            (12, 1) => assert!(b.hand.is_empty()),
            (13 | 35 | 52 | 64 | 79 | 96, 1) | (28 | 54, 2) | (46, 0) => dead(CROW),
            (13, 2) | (15, 1) | (32, 0) | (66, 1) | (87 | 92, 1) => dead(GEAR),
            (14 | 18 | 49 | 76, 1) => dead("Fervor"),
            (17, 1) => assert_eq!(b.life, 37),
            (17, 2) | (40, 1) | (72, 2) => pt(5, 5),
            (18, 0) | (95, 0) => hand("Fervor"),
            (20, 1) => dead("Steel Wall"),
            (21 | 60 | 86, 1) | (95, 2) => dead("Gigantosaurus"),
            (27, 0) => assert_eq!(g.obj(find(&g, "Andoria")).counters.values().sum::<i32>(), 5),
            (30 | 62, 1) | (40, 2) => hand(BIG),
            (30, 2) => kw(Keyword::Flying),
            (34, 1) => pt(4, 1),
            (34, 2) => kw(Keyword::Landwalk("Swamp".into())),
            (35 | 76, 2) | (93, 0) => {
                assert_eq!(count(&g, &b.exile, "Shock"), 1);
                assert_eq!(a.hand.len(), usize::from(i != 76))
            }
            (36, 0) => hand("Forest"),
            (37 | 105, 0) => pt(4, 2),
            (41, 1) => {
                dead("Fugitive Wizard");
                assert_eq!(g.card_view(other).power, Some(0))
            }
            (43, 1) => assert_eq!(a.life, 42),
            (43, 2) => assert_eq!(count(&g, &a.graveyard, "Holy Strength"), 1),
            (44, 0) => {
                dead("Fugitive Wizard");
                assert_eq!(g.obj(other).damage, 1)
            }
            (49, 2) => pt(3, 3),
            (50, 1) => hand(BEAR),
            (54, 0) => {
                assert_eq!(a.hand.len(), 1);
                assert_eq!(a.graveyard.len(), 8)
            }
            (56, 1) => kw(Keyword::FirstStrike),
            (56, 2) => assert!(g.obj(other).tapped),
            (62, 2) => {
                assert!(g.obj(other).tapped && g.obj(find(&g, "Gigantosaurus")).tapped);
                assert!(!g.obj(own).tapped)
            }
            (63, 1) => {
                pt(3, 3);
                kw(Keyword::Indestructible)
            }
            (67, 0) => kw(Keyword::Landwalk("Island".into())),
            (67, 2) => assert_eq!(b.hand.len(), 1),
            (69, 1) => assert_eq!(count(&g, &b.graveyard, GEAR), 1),
            (71, 1) | (107, 0) => kw(Keyword::Indestructible),
            (74, 1) => pt(4, 4),
            (77, 1) => {
                pt(4, 4);
                kw(Keyword::Lifelink)
            }
            (81, 0) => hand(GEAR),
            (81, 1) => hand("Memnite"),
            (82, 0) => {
                assert_eq!(a.life, 43);
                assert_eq!(a.library.len(), 5);
                hand(BEAR)
            }
            (83, 1) => {
                assert_eq!(a.life, 38);
                assert_eq!(a.hand.len(), 2)
            }
            (101, 1) => assert_eq!(count(&g, &b.hand, CROW), 1),
            (103, 0) => assert_eq!(a.hand.len(), 5),
            (104, 1) => kw(Keyword::Hexproof),
            (106, 1) => pt(3, 5),
            _ if counter => dead(spell),
            _ => panic!("unreviewed branch {n} {m}"),
        }
    }
}

fn alternative_price(row: &Value) {
    let s = id(row);
    if !matches!(s, 9 | 11 | 19 | 22 | 31 | 47 | 57 | 89) {
        return;
    }
    let name = row["name"].as_str().unwrap();
    // Exercise the other additional cost with only enough mana for that branch.
    let m = match s {
        11 => 2,
        22 | 31 | 57 => 2,
        _ => 5,
    };
    let mut lands = vec!["Swamp"; m];
    if s == 31 {
        lands[0] = "Plains";
        lands.push(BEAR)
    }
    if s == 22 {
        lands[0] = "Mountain"
    }
    let hand = if matches!(s, 22 | 57) {
        vec![name, BIG]
    } else {
        vec![name]
    };
    let spec = serde_json::from_value(json!({"name":"different payment","players":[
 {"hand":hand,"battlefield":lands,"library":["Island","Swamp","Forest"]},
 {"battlefield":[CROW],"library":["Island"]}],"start":{"turn":5,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g =
        MODAL_DB.with(|db| mtg_engine::scenario::build(&mut db.borrow_mut(), &spec).unwrap());
    let src = g.player(A).hand[0];
    let mode = usize::from(s != 19);
    let action=g.legal_actions_of_card(A,src).into_iter()
     .find(|a|matches!(a,Action::Cast{choices,..} if choices.additional==mode && choices.targets.iter().flatten().all(|t|matches!(t,Target::Object(id)if g.obj(*id).controller==B))))
     .unwrap_or_else(||panic!("{name} missing price {mode}"));
    submit(&mut g, action);
    settle_until(&mut g, ready);
    let a = g.player(A);
    let b = g.player(B);
    assert_eq!(a.life, 20);
    assert_eq!(count(&g, &a.graveyard, name), 1);
    if s != 22 {
        assert_eq!(
            count(&g, if s == 9 { &b.exile } else { &b.graveyard }, CROW),
            1
        )
    }
    if matches!(s, 22 | 57) {
        assert_eq!(count(&g, &a.graveyard, BIG), 1)
    }
    if s == 22 {
        assert_eq!(a.hand.len(), 2)
    }
    if s == 31 {
        assert_eq!(count(&g, &a.graveyard, BEAR), 1)
    }
    if s == 57 {
        assert_eq!(b.life, 18)
    }
    assert_eq!(
        g.battlefield
            .iter()
            .filter(|&&c| g.obj(c).controller == A && g.obj(c).tapped)
            .count(),
        m
    )
}

fn settle_until(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..128 {
        if stop(g) {
            return;
        }
        let player = g.pending().player().unwrap();
        let act = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            d => {
                let bot = practice::bot(g, player);
                g.check_action(player, &bot).unwrap();
                match d {
                    Decision::PickCards { options, max, .. } => Action::PickCards {
                        cards: options.into_iter().take(max).collect(),
                    },
                    Decision::PickTargets { options, max, .. } => {
                        let mut options = options;
                        options.sort_by_key(
                            |t| !matches!(t,Target::Object(id) if g.obj(*id).card.name==BEAR),
                        );
                        Action::PickTargets {
                            targets: options.into_iter().take(max).collect(),
                        }
                    }
                    Decision::PickOptions {
                        purpose: Purpose::Optional | Purpose::PayCost,
                        ..
                    } => Action::PickOptions { picks: vec![0] },
                    _ => bot,
                }
            }
        };
        submit(g, act);
    }
    panic!("combat stalled {:?}", g.pending())
}
fn ready(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
pub(super) fn activate(mut g: Game, row: &Value, _frames: &mut Vec<Value>, _replies: &[Value]) {
    if row["damage"] != true {
        return;
    }
    let s = id(row);
    let n = row["name"].as_str().unwrap();
    let source = g.player(A).hand[0];
    submit(&mut g, Action::cast(source, vec![]));
    settle_until(&mut g, ready);
    let creature = find(&g, n);
    if matches!(s, 38 | 42) {
        std::sync::Arc::make_mut(&mut g.objects[creature.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if matches!(s, 33 | 59) {
        submit(&mut g, Action::Pass);
        let victim = if s == 33 { creature } else { find(&g, BEAR) };
        let shock = g.player(B).hand[0];
        submit(&mut g, Action::cast(shock, vec![Target::Object(victim)]));
        settle_until(&mut g, ready);
        if s == 33 {
            assert_eq!(g.obj(creature).damage, 2);
            assert_eq!((g.player(A).hand.len(), g.player(B).hand.len()), (1, 1));
            return;
        }
        assert_eq!(count(&g, &g.player(A).graveyard, BEAR), 1);
    }
    let attacker = if s == 75 {
        find(&g, "Memnite")
    } else {
        creature
    };

    let partner = (s == 55).then(|| find(&g, BEAR));
    settle_until(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { player: A, .. })
    });
    let before = g.card_view(attacker).power.unwrap();
    assert!(
        g.attack_candidates().contains(&attacker),
        "{n} unable to attack"
    );
    if s == 24 {
        assert!(g.card_view(creature).keywords.contains(&Keyword::Hexproof));
    }
    submit(
        &mut g,
        Action::DeclareAttackers {
            attackers: vec![(attacker, Target::Player(B))],
        },
    );
    if s == 58 {
        settle_until(&mut g, |g| {
            matches!(g.pending(), Decision::DeclareBlockers { .. })
        });
        let block = find(&g, CROW);
        submit(
            &mut g,
            Action::DeclareBlockers {
                blocks: vec![(block, attacker)],
            },
        );
    }
    settle_until(&mut g, |g| {
        g.step == Step::Main2 && g.active == A && ready(g)
    });
    let a = g.player(A);
    let b = g.player(B);
    let loss = match s {
        58 => 0,
        29 => 2 * before,
        39 => before + 2,
        _ => before,
    };
    assert_eq!(b.life, 40 - loss, "{n} combat");
    match s {
        0 => {
            assert_eq!(a.library.len(), 15);
            assert_eq!(a.graveyard.len(), 1)
        }
        2 => assert!((1..=20).contains(&token(&g, "Treasure"))),
        3 => assert_eq!(count(&g, &b.exile, CROW), 1),
        6 => {
            assert_eq!(a.life, 44);
            assert_eq!(token(&g, "Assassin"), 1)
        }
        7 => {
            settle_until(&mut g, |g| {
                g.active == B && g.step == Step::Main1 && ready(g)
            });
            settle_until(&mut g, |g| g.active == B && g.step != Step::Main1);
            assert_eq!(g.step, Step::Main2);
        }
        16 | 61 | 75 | 78 | 99 => assert_eq!(a.hand.len(), 1),
        23 => assert_eq!(count(&g, &b.graveyard, CROW), 1),
        24 => {
            assert_eq!(a.hand.len(), 1);
            assert!(!g.card_view(creature).keywords.contains(&Keyword::Hexproof));
        }
        25 | 58 => assert_eq!(plus(&g, creature), 1),
        26 => assert_eq!(token(&g, "Spider"), 1),
        29 => {
            assert_eq!(a.hand.len(), 2);
            assert_eq!(count(&g, &a.exile, "Divination"), 1)
        }
        38 | 42 | 68 => assert_eq!(plus(&g, creature), 2),
        39 => assert_eq!(b.life, 37),
        45 => {
            assert_eq!(token(&g, "Goblin"), 2);
            assert_eq!(count(&g, &a.graveyard, n), 1)
        }
        51 => assert_eq!(count(&g, &b.exile, "Raging Goblin"), 1),
        55 => assert_ne!(find(&g, BEAR), partner.unwrap()),
        59 => assert_eq!(g.obj(find(&g, BEAR)).controller, A),
        80 => assert!(g
            .battlefield
            .iter()
            .any(|&c| g.obj(c).controller == A && g.obj(c).token && g.obj(c).card.name == GEAR)),
        84 => assert_eq!(b.graveyard.len(), 2),
        85 => assert!(b.hand.is_empty()),
        91 => assert_eq!(g.obj(find(&g, BIG)).controller, A),
        94 => {
            assert_eq!(a.exile.len(), 2);
            assert!(a.hand.is_empty());
            assert_eq!(g.obj(find(&g, BEAR)).controller, A)
        }
        97 => {
            assert_eq!(a.life, 43);
            assert_eq!(g.obj(b.library[0]).card.name, CROW)
        }
        98 => assert_eq!(g.obj(find(&g, "Memnite")).controller, A),
        100 => assert_eq!(count(&g, &b.graveyard, GEAR), 1),
        _ => panic!("missing combat {s}"),
    }
}

#[test]
fn declared_attackers_have_identity_and_expiry() {
    let mut db = practice::catalog_db(&[]);
    let angel = "Angelic Guardian";
    let spec=serde_json::from_value(json!({
   "name":"declared attacker identity",
   "start":{"turn":5,"active":0,"phase":"main1"},
   "players":[
    {"hand":["Cloudshift"],"battlefield":["Plains",angel,BEAR,CROW],"library":["Forest","Forest"]},
    {"battlefield":[BIG],"library":["Island","Island"]}
   ]
 })).unwrap();
    let mut start = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let guardian = find(&start, angel);
    let bear = find(&start, BEAR);
    let idle = find(&start, CROW);
    let protected =
        |g: &Game, c: ObjectId| g.card_view(c).keywords.contains(&Keyword::Indestructible);
    settle_until(&mut start, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    for (include_guardian, blink) in [(true, false), (false, false), (true, true)] {
        let mut game = start.clone();
        let mut attackers = vec![(bear, Target::Player(B))];
        if include_guardian {
            attackers.push((guardian, Target::Player(B)))
        }
        submit(&mut game, Action::DeclareAttackers { attackers });
        assert_eq!(game.stack.len(), 1);
        assert_eq!(game.stack[0].source, guardian);
        if blink {
            let spell = game.player(A).hand[0];
            submit(&mut game, Action::cast(spell, vec![Target::Object(bear)]));
        }
        settle_until(&mut game, ready);
        let now = find(&game, BEAR);
        assert_eq!(now != bear, blink);
        assert_eq!(protected(&game, now), !blink);
        assert_eq!(protected(&game, guardian), include_guardian);
        assert!(!protected(&game, idle));
        settle_until(&mut game, |g| {
            g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        assert!(!protected(&game, now) && !protected(&game, guardian));
        let opponent = find(&game, BIG);
        submit(
            &mut game,
            Action::DeclareAttackers {
                attackers: vec![(opponent, Target::Player(A))],
            },
        );
        assert!(game.stack.is_empty());
        assert!(!protected(&game, opponent));
    }
    let mut empty = start;
    submit(&mut empty, Action::DeclareAttackers { attackers: vec![] });
    assert!(empty.stack.is_empty());
}
