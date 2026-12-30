//! Combat coverage for creatures whose base toughness is zero. Raw placement
//! bypasses entry counters and copy choices, so put each through the stack first.
use mtg_engine::{
    card::{CardType, CounterKind, Keyword},
    decision::Choices,
    scenario, Action, CardDb, Decision, DevOp, Game, ObjectId, PlayerId, Step, Target, Zone,
};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const GROUND: &str = "Test Ground";
fn ready(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..160 {
        if done(g) {
            return;
        }
        let (player, mut a) = scenario::default_answer(g).unwrap();
        if let Decision::PickCards { options, .. } = g.pending() {
            if let Some(&x) = options.iter().find(|&&i| g.obj(i).card.name == GROUND) {
                a = Action::PickCards { cards: vec![x] };
            }
        }
        g.submit(player, a).unwrap();
    }
    panic!("combat did not advance: {:?} {:?}", g.pending(), g.step);
}
fn find(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&i| g.obj(i).controller == B && g.obj(i).card.name == name)
        .expect(name)
}
pub fn check(db: &mut CardDb, p: &mtgb_sa::Printing) -> bool {
    let n = p.name;
    let (count, base) = match n {
        "Activated Sleeper" | "Auton Soldier" => (0, 2),
        "Chamber Sentry" | "Trawler Drake" => (1, 0),
        "Cytoplast Manipulator" | "Necrosquito" | "Spiteful Squad" => (2, 0),
        "Simic Basilisk" | "Phantom Flock" | "Neverwinter Hydra" => (3, 0),
        "Phantom Centaur" => (3, 2),
        "Phantom Wurm" => (4, 2),
        "Noosegraf Mob" | "Pentavus" => (5, 0),
        "Hexavus" => (6, 0),
        "Phantom Nishoba" | "Shichifukujin Dragon" => (7, 0),
        _ => return false,
    };
    let mut field = vec![
        "Island", "Island", "Plains", "Plains", "Forest", "Forest", "Swamp", "Swamp", "Mountain",
        "Mountain", "Mountain",
    ];
    if n == "Activated Sleeper" {
        field.push(GROUND);
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
    {"life":40,"hand":[n],"battlefield":field,"library":vec!["Island";14]},
    {"life":40,"battlefield":[GROUND,"Test Rider","Test Shadow"],"library":vec!["Island";14]}],
    "start":{"turn":5,"phase":"main1","active":0}
 })).unwrap()).unwrap();
    let ground = find(&g, GROUND);
    let rider = find(&g, "Test Rider");
    let shadow = find(&g, "Test Shadow");
    if n == "Activated Sleeper" {
        let dead = *g
            .battlefield
            .iter()
            .find(|&&i| g.obj(i).controller == A && g.is_creature(i))
            .unwrap();
        g.dev(DevOp::Move {
            card: dead,
            zone: Zone::Graveyard,
            bottom: false,
        })
        .unwrap();
    }
    if n == "Neverwinter Hydra" {
        g.dev(DevOp::RigRoll { result: 3 }).unwrap();
    }
    let x = if matches!(n, "Neverwinter Hydra" | "Chamber Sentry") {
        1
    } else {
        0
    };
    g.submit(
        A,
        Action::Cast {
            card: g.player(A).hand[0],
            choices: Choices {
                x,
                ..Default::default()
            },
        },
    )
    .unwrap();
    advance(&mut g, ready);
    let id = *g
        .battlefield
        .iter()
        .find(|&&i| g.obj(i).controller == A && g.is_creature(i))
        .expect(n);
    let power = base + count;
    let flying = p.script.contains("K:Flying");
    let key = if matches!(n, "Trawler Drake" | "Necrosquito") {
        CounterKind::Named("OIL".into())
    } else {
        CounterKind::P1P1
    };
    assert_eq!(
        g.obj(id).counters.get(&key).copied().unwrap_or(0),
        count,
        "{n}"
    );
    assert_eq!(g.card_view(id).power, Some(power), "{n}");
    assert_eq!(
        g.card_view(id).toughness,
        Some(if count == 0 { 2 } else { count }),
        "{n}"
    );
    if count == 0 {
        assert!(g.characteristics(id).types.has_subtype("Bear"), "{n}");
        if n == "Activated Sleeper" {
            assert!(g.characteristics(id).types.has_subtype("Phyrexian"));
        } else {
            assert!(g.characteristics(id).types.has(CardType::Artifact));
        }
    }
    assert_eq!(
        g.card_view(id).keywords.contains(&Keyword::Flying),
        flying,
        "{n}"
    );
    assert_eq!(g.can_block(ground, id), !flying, "{n}");
    assert!(g.can_block(rider, id), "{n}");
    assert!(!g.can_block(shadow, id), "{n}");
    advance(&mut g, |s| {
        s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let mut defend = g.clone();
    defend
        .submit(
            B,
            Action::DeclareAttackers {
                attackers: vec![(ground, Target::Player(A))],
            },
        )
        .unwrap();
    advance(&mut defend, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    defend
        .submit(
            A,
            Action::DeclareBlockers {
                blocks: vec![(id, ground)],
            },
        )
        .unwrap();
    advance(&mut defend, |s| s.step == Step::Main2);
    assert_eq!(
        defend.player(A).life,
        40 + if n == "Phantom Nishoba" { power } else { 0 },
        "{n}"
    );
    g.submit(B, Action::DeclareAttackers { attackers: vec![] })
        .unwrap();
    advance(&mut g, |s| {
        s.active == A && matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    assert!(g.attack_candidates().contains(&id), "{n}");
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    let block = |i| Action::DeclareBlockers {
        blocks: vec![(i, id)],
    };
    assert!(g.clone().submit(B, block(shadow)).is_err());
    assert_eq!(g.clone().submit(B, block(ground)).is_ok(), !flying);
    let mut open = g.clone();
    open.submit(B, Action::DeclareBlockers { blocks: vec![] })
        .unwrap();
    advance(&mut open, |s| s.step == Step::Main2);
    assert_eq!(open.player(B).life, 40 - power, "{n}");
    g.submit(B, block(if flying { rider } else { ground }))
        .unwrap();
    advance(&mut g, |s| s.step == Step::Main2);
    let trample = matches!(n, "Phantom Nishoba" | "Neverwinter Hydra");
    assert_eq!(
        g.player(B).life,
        40 - if trample { power - 2 } else { 0 },
        "{n}"
    );
    let blocker = if flying { rider } else { ground };
    if power >= 2 {
        assert_eq!(
            g.obj(g.obj(blocker).moved_to.expect(n)).zone,
            Zone::Graveyard
        );
    } else {
        assert_eq!(g.obj(blocker).zone, Zone::Battlefield);
        assert_eq!(g.obj(blocker).damage, power);
    }
    if n == "Phantom Nishoba" {
        assert_eq!(open.player(A).life, 40 + power);
        assert_eq!(g.player(A).life, 40 + power);
    }
    if n.starts_with("Phantom ") {
        assert_eq!(g.obj(id).zone, Zone::Battlefield);
        assert_eq!(g.obj(id).counters[&key], count - 1);
        assert_eq!(g.obj(id).damage, 0);
    } else if flying || count <= 2 {
        assert_eq!(g.obj(g.obj(id).moved_to.expect(n)).zone, Zone::Graveyard);
    } else {
        assert_eq!(g.obj(id).zone, Zone::Battlefield);
        assert_eq!(g.obj(id).damage, 2);
    }
    true
}
