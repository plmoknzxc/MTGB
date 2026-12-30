//! Real spell resolutions, independent AI casts, and secondary spell / cost scenarios.
use super::*;
#[path = "stride_attached.rs"]
pub(crate) mod attached;
#[path = "stride_permissions.rs"]
mod permissions;
pub(super) fn activate(g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    attached::activate(g, row, frames, replies);
}
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
fn idx(row: &Value) -> u64 {
    row["case"].as_u64().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn stats(g: &Game, c: ObjectId) -> (i32, i32) {
    let v = g.card_view(c);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn count(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| g.obj(id).card.name == n)
        .count()
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..120 {
        if done(g) {
            return;
        }
        let (who, action) = mtg_engine::scenario::default_answer(g).unwrap();
        let action = match g.pending() {
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            } => Action::PickOptions { picks: vec![0] },
            _ => action,
        };
        g.submit(who, action).unwrap();
    }
    panic!("pending {:?}", g.pending())
}
fn settle(g: &mut Game) {
    advance(g, |s| {
        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
    })
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if idx(row) == 9 {
        let c = find(g, "Runeclaw Bear");
        std::sync::Arc::make_mut(&mut g.objects[c.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
}
pub(super) fn pick(_: &Game, row: &Value, m: &practice::Menu, _: &Selection) -> Option<usize> {
    if idx(row) == 12 {
        return m.choices.iter().position(|c| c.key == "player:2");
    }
    None
}
pub(super) fn check(mut g: Game, row: &Value) {
    prepare(&mut g, row);
    let source = g.player(A).hand[0];
    let act = practice::bot(&g, A);
    assert!(
        matches!(act,Action::Cast{card,..}if card==source),
        "{act:?}"
    );
    g.submit(A, act).unwrap();
    for _ in 0..90 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            break;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        g.submit(who, a).unwrap();
    }
    assert!(g.stack.is_empty());
    assert!(count(&g, row["name"].as_str().unwrap()) > 0);
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let i = idx(row);
    let name = row["name"].as_str().unwrap();
    let id = find(g, name);
    assert_eq!(g.obj(id).controller, A);
    let kw = |n: &str, k| g.card_view(find(g, n)).keywords.contains(&k);
    let bear = "Runeclaw Bear";
    let drake = "Wind Drake";
    let test = |c, n| assert_eq!(stats(g, find(g, c)), n, "{name}");
    spell_event(i, name);
    attached::verify(g, i, name);
    if matches!(
        i,
        18 | 21
            | 26
            | 31
            | 33
            | 39
            | 42
            | 45
            | 46
            | 51
            | 59
            | 76
            | 78
            | 82
            | 84
            | 91
            | 92
            | 95
            | 100
            | 101
    ) {
        permissions::verify(name, i);
    }
    secondary(i, name);
    match i {
        1 => test(name, (1, 3)),
        2 => test(drake, (3, 2)),
        8 | 96 => {
            assert!(kw(bear, Keyword::Indestructible) && kw("Forest", Keyword::Indestructible))
        }
        9 => test(name, (4, 3)),
        12 => assert_eq!(g.player(A).life - g.player(B).life, 4),
        19 => assert!(g
            .battlefield
            .iter()
            .any(|&c| g.obj(c).counters.get(&CounterKind::P1P1) == Some(&2))),
        20 => assert!(kw(name, Keyword::Indestructible)),
        22 => {
            test(bear, (4, 4));
            assert!(kw(bear, Keyword::Trample));
        }
        23 => assert_eq!(count(g, name), 2),
        24 => assert_eq!(g.player(A).graveyard.len(), 4),
        25 => test(name, (8, 8)),
        27 => test(name, (4, 4)),
        35 => assert!(kw(bear, Keyword::Trample)),
        43 => assert!(kw("Memnite", Keyword::Shroud)),
        48 => assert!(kw(name, Keyword::Hexproof)),
        52 => assert!(kw("Memnite", Keyword::Flying) && !kw(bear, Keyword::Flying)),
        62 => test("Gigantosaurus", (10, 1)),
        64 => test("Vampire Nighthawk", (3, 4)),
        65 => {
            test("Merfolk of the Pearl Trident", (2, 1));
            assert!(kw("Merfolk of the Pearl Trident", Keyword::Flying));
        }
        66 => test(name, (8, 8)),
        75 => test(name, (5, 5)),
        81 => test(name, (4, 4)),
        83 => test("Wall of Wood", (0, 5)),
        86 => test(name, (7, 7)),
        87 => assert_eq!(g.player(A).exile.len(), 1),
        88 => assert!(!kw(name, Keyword::Hexproof)),
        90 => test("Hypersonic Dragon", (5, 5)),
        93 => test(name, (4, 4)),
        98 => test(bear, (3, 3)),
        108 => assert_eq!(g.player(A).hand.len(), 1),
        _ => {
            let base = practice::printing(name)
                .script
                .lines()
                .find_map(|l| l.strip_prefix("PT:"))
                .unwrap()
                .split_once('/')
                .unwrap();
            assert_eq!(
                stats(g, id),
                (base.0.parse().unwrap(), base.1.parse().unwrap()),
                "{name}"
            );
        }
    }
}

// Isolate the second spell from mana production and the original cast.
fn spell_event(i: u64, name: &str) {
    let spell = match i {
        0 | 11 | 29 | 63 | 68 | 80 | 107 => "Shock",
        2 | 3 | 6 | 14 | 16 | 32 | 38 | 44 | 53 | 57 | 71 => "Memnite",
        5 => "Fugitive Wizard",
        28 => "Disenchant",
        47 => "Walking Corpse",
        49 => "Siege Wurm",
        55 | 85 => "Bone Saw",
        58 | 103 => "Giant Growth",
        61 => "Llanowar Elves",
        70 => "Kami of Ancient Law",
        104 => "Ancient Grudge",
        110 => "Raging Goblin",
        111 => "Krang, Utrom Warlord",
        _ => return,
    };
    let opponent = matches!(i, 14 | 44 | 53 | 85);
    let active = if opponent || i == 68 { 1 } else { 0 };
    let who = if opponent { B } else { A };
    let mut own = vec![name, "Runeclaw Bear"];
    for land in ["Plains", "Swamp", "Mountain", "Forest", "Island"] {
        own.extend([land; 2]);
    }
    let mut hand = if opponent || i == 104 {
        vec![]
    } else {
        vec![spell]
    };
    let mut enemy = if opponent { vec![spell] } else { vec![] };
    if matches!(i, 3 | 57) {
        hand.push("Ornithopter");
    }
    if i == 53 {
        enemy.push("Ornithopter");
    }
    hand.push("Island");
    let mut db = practice::catalog_db(&[]);
    let state=serde_json::from_value(json!({"name":name,"players":[
 {"battlefield":own,"hand":hand,"graveyard":["Ancient Grudge"],"library":["Forest","Mountain","Plains","Island","Forest"]},
 {"battlefield":["Ornithopter","Wind Drake","Mountain"],"hand":enemy,"library":["Island","Island"]}],
 "start":{"turn":5,"active":active,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
    let src = find(&g, name);
    let host = find(&g, "Runeclaw Bear");
    let foe = find(&g, "Ornithopter");
    if i == 71 {
        std::sync::Arc::make_mut(&mut g.objects[src.0 as usize]).tapped = true;
    }
    if i == 68 {
        g.submit(B, Action::Pass).unwrap();
    }
    if matches!(i, 3 | 53 | 57) {
        g.submit(who, Action::cast(g.player(who).hand[1], vec![]))
            .unwrap();
        settle(&mut g);
        assert_eq!(g.player(A).library.len(), 5);
    }
    let id = if i == 104 {
        g.player(A).graveyard[0]
    } else {
        g.player(who).hand[0]
    };
    let targets = match i {
        0 | 11 | 29 | 63 | 68 | 80 | 107 => vec![vec![Target::Player(B)]],
        28 | 104 => vec![vec![Target::Object(foe)]],
        58 | 103 => vec![vec![Target::Object(src)]],
        _ => vec![],
    };
    let act = g
        .legal_actions_of_card(who, id)
        .into_iter()
        .find(|act| matches!(act,Action::Cast{choices,..} if choices.targets==targets))
        .expect(name);
    g.submit(who, act).unwrap();
    let mut copied = false;
    for _ in 0..45 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            break;
        }
        if g.stack.len() > 1
            && g.stack
                .iter()
                .filter(|x| g.obj(x.source).card.name == spell)
                .count()
                > 1
        {
            copied = true;
        }
        let (p, default) = mtg_engine::scenario::default_answer(&g).unwrap();
        let action = match g.pending() {
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::PickOptions { .. } if i == 55 => Action::PickOptions { picks: vec![1] },
            Decision::PickTargets { .. } if i == 38 => Action::PickTargets {
                targets: vec![Target::Object(foe)],
            },
            Decision::PickTargets { .. } if i == 61 => Action::PickTargets {
                targets: vec![Target::Object(find(&g, "Wind Drake"))],
            },
            _ => default,
        };
        g.submit(p, action).unwrap();
    }
    assert!(g.stack.is_empty());
    let plus = |c: ObjectId| {
        g.obj(c)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let token = |p, ty: &str| {
        *g.battlefield
            .iter()
            .find(|&&c| {
                g.obj(c).controller == p
                    && g.obj(c).token
                    && g.characteristics(c).types.has_subtype(ty)
            })
            .expect(ty)
    };
    let me = g.player(A);
    let them = g.player(B);
    match i {
        0 => {
            assert_eq!(stats(&g, src), (3, 3));
            assert_eq!(stats(&g, host), (2, 2))
        }
        2 => assert_eq!(stats(&g, token(A, "Faerie")), (2, 1)),
        3 | 49 | 53 | 104 => assert_eq!((me.hand.len(), me.library.len()), (2, 4)),
        5 => assert_eq!(count(&g, spell), 2),
        6 => {
            assert_eq!(me.hand.len(), 1);
            assert_eq!(g.obj(me.hand[0]).card.name, "Forest");
        }
        11 => assert_eq!(stats(&g, src), (5, 5)),
        14 => {
            token(B, "Blood");
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { player: A, .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(src, Target::Player(B))],
                },
            )
            .unwrap();
            settle(&mut g);
            assert_eq!(stats(&g, src), (6, 6));
        }
        16 => {
            token(A, "Clue");
        }
        28 => {
            assert!(copied);
            assert_eq!(plus(src), 2);
        }
        29 => assert_eq!(them.life, 17),
        32 => assert_eq!(stats(&g, host), (3, 2)),
        38 => {
            assert!(!g.battlefield.contains(&foe));
            assert_eq!(them.hand.len(), 1);
        }
        44 | 47 | 58 | 85 => assert_eq!(plus(src), 1),
        55 => assert_eq!(stats(&g, token(A, "Spirit")), (1, 1)),
        57 | 107 => assert_eq!(
            (me.library.len(), me.graveyard.len()),
            (4, 2 + usize::from(i == 107))
        ),
        61 => assert_eq!(count(&g, "Wind Drake"), 0),
        63 => assert_eq!(me.life, 18),
        68 => assert_eq!(
            (me.library.len(), me.graveyard.len(), me.hand.len()),
            (3, 3, 2)
        ),
        70 => assert_eq!(stats(&g, token(A, "Spirit")), (3, 3)),
        71 => assert!(!g.obj(src).tapped),
        80 => assert_eq!(stats(&g, src), (3, 2)),
        103 => assert_eq!(stats(&g, token(A, "Cat")), (1, 1)),
        110 => assert_eq!(stats(&g, token(A, "Soldier")), (2, 2)),
        111 => {
            assert_eq!((plus(src), plus(host)), (1, 1));
            assert_eq!(plus(find(&g, spell)), 0);
        }
        _ => unreachable!(),
    }
    if matches!(i, 0 | 11 | 32 | 80) {
        advance(&mut g, |g| g.active == B && g.step == Step::Main1);
        assert_eq!(
            stats(&g, src),
            match i {
                0 => (2, 2),
                11 | 32 => (3, 3),
                _ => (1, 2),
            }
        );
    }
}

fn secondary(i: u64, name: &str) {
    if !matches!(
        i,
        4 | 30 | 37 | 69 | 77 | 79 | 89 | 90 | 94 | 105 | 106 | 109
    ) {
        return;
    }
    let mut db = practice::catalog_db(&[]);
    let mut field = vec![
        "Forest", "Forest", "Swamp", "Swamp", "Island", "Mountain", "Mountain", "Mountain",
        "Mountain", "Mountain", "Mountain", "Mountain",
    ];
    let hand = vec![
        if i == 109 { "Lightning Bolt" } else { "Shock" },
        "Memnite",
        name,
    ];
    let mut enemy = vec!["Wind Drake", "Island", "Island", "Island"];
    let mut gy = vec![];
    match i {
        4 => {
            gy.push(name);
        }
        30 | 105 => {
            enemy.push(name);
            field.push("Centaur Courser");
        }
        37 => field.push("Memnite"),
        77 | 79 | 90 | 106 => (),
        _ => field.push(name),
    };
    if i == 109 {
        field.extend(["Raging Goblin", "Centaur Courser"]);
    }
    let s = serde_json::from_value(json!({"name":name,"players":[
 {"hand":hand,"graveyard":gy,"battlefield":field,"library":["Forest","Forest"]},
 {"hand":["Memnite","Cancel"],"battlefield":enemy,"library":["Forest","Forest"]}],
 "start":{"turn":4,"phase":"main1","active":0}}))
    .unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &s).unwrap();
    let shock = g.player(A).hand[0];
    let unit = g.player(A).hand[1];
    let spell = g.player(A).hand[2];
    let cast = |g: &mut Game, c, t| {
        g.submit(A, Action::cast(c, t)).unwrap();
        settle(g);
    };
    let atk = |g: &mut Game, src| {
        advance(g, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(src, Target::Player(B))],
            },
        )
        .unwrap();
    };
    match i {
        4 => {
            cast(&mut g, unit, vec![]);
            assert!(!g.summoning_sick_for_abilities(find(&g, "Memnite")));
        }
        30 | 105 => {
            let def = find(&g, name);
            let attacker = find(&g, "Centaur Courser");
            atk(&mut g, attacker);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(def, attacker)],
                },
            )
            .unwrap();
            advance(&mut g, |g| g.step == Step::Main2);
            assert!(g.battlefield.contains(&def));
            assert_eq!(g.obj(def).damage, 0);
        }
        37 => {
            let m = find(&g, "Memnite");
            cast(&mut g, shock, vec![Target::Object(m)]);
            cast(&mut g, spell, vec![]);
            assert_eq!(stats(&g, find(&g, name)), (5, 4));
        }
        69 => {
            let id = find(&g, name);
            atk(&mut g, id);
            settle(&mut g);
            assert_eq!(stats(&g, id), (6, 6));
        }
        77 => {
            let dash = g
                .legal_actions_of_card(A, spell)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()))
                .expect(name);
            g.submit(A, dash).unwrap();
            settle(&mut g);
            assert!(!g.summoning_sick_for_abilities(find(&g, name)));
            advance(&mut g, |s| s.active == B && s.step == Step::Main1);
            assert!(g
                .player(A)
                .hand
                .iter()
                .any(|&id| g.obj(id).card.name == name));
        }
        79 | 106 => {
            g.submit(A, Action::cast(spell, vec![])).unwrap();
            g.submit(A, Action::Pass).unwrap();
            let counter = g
                .legal_actions_of_card(B, g.player(B).hand[1])
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("may still target an uncounterable spell");
            g.submit(B, counter).unwrap();
            settle(&mut g);
            assert_eq!(count(&g, name), 1);
        }
        89 => {
            let id = find(&g, name);
            cast(&mut g, shock, vec![Target::Object(id)]);
            let new = find(&g, name);
            assert_ne!(new, id);
            assert_eq!(stats(&g, new), (3, 3));
        }
        90 => {
            cast(&mut g, unit, vec![]);
            cast(&mut g, spell, vec![]);
            assert_eq!(count(&g, name), 2);
        }
        94 => {
            advance(&mut g, |s| s.active == B && s.step == Step::Main1);
            g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
                .unwrap();
            settle(&mut g);
            assert!(g.obj(find(&g, "Memnite")).tapped);
        }
        109 => {
            let c = find(&g, name);
            cast(&mut g, shock, vec![Target::Object(c)]);
            assert!(g.battlefield.contains(&c));
        }
        _ => unreachable!(),
    }
}
