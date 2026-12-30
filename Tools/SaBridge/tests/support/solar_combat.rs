use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn advance(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..125 {
        if stop(g) {
            return;
        }
        let (who, mut a) = scenario::default_answer(g).unwrap();
        if matches!(g.pending(), Decision::PickCards { min: 0, .. }) {
            a = Action::PickCards { cards: vec![] };
        }
        if matches!(
            g.pending(),
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional
                    | mtg_engine::decision::Purpose::PayCost,
                ..
            }
        ) {
            a = Action::yes(false);
        }
        g.submit(who, a).unwrap();
    }
    panic!("stalled {:?} {:?}", g.pending(), g.step);
}

use mtg_engine::card::{CounterKind, Keyword};

pub fn check(db: &mut CardDb, p: &mtgb_sa::Printing) -> bool {
    let n = p.name;
    if !matches!(
        n,
        "Ancient Lumberknot"
            | "Bedrock Tortoise"
            | "Chameleon Spirit"
            | "Clackbridge Troll"
            | "Class-F Shuttlecraft"
            | "Clockwork Beetle"
            | "Clockwork Condor"
            | "Clockwork Vorrac"
            | "Desecration Demon"
            | "Duskworker"
            | "Elegy Acolyte"
            | "Enterprise NX-01"
            | "Flameblade Angel"
            | "Goblin Mutant"
            | "Helium Squirter"
            | "Hooded Blightfang"
            | "Invasion Submersible"
            | "Kamahl, Heart of Krosa"
            | "Karn, Legacy Reforged"
            | "Kozilek, Butcher of Truth"
            | "Lowland Basilisk"
            | "Ohran Viper"
            | "Orgg"
            | "Peacekeeper"
            | "Pinnacle Kill-Ship"
            | "Pipsqueak, Rebel Strongarm"
            | "Plaxcaster Frogling"
            | "Raiyuu, Storm's Edge"
            | "Raph & Leo, Sibling Rivals"
            | "Sensor Splicer"
            | "Sharpshooter Elf"
            | "Skewer Slinger"
            | "Sledge-Class Seedship"
            | "Slumbering Dragon"
            | "Surrak Dragonclaw"
            | "Susurian Dirgecraft"
            | "U.S.S. Cerritos, Following Up"
            | "U.S.S. Enterprise-A, Free Spirit"
            | "U.S.S. Enterprise-E, Sovereign"
            | "U.S.S. Excelsior, Cutting Edge"
            | "Ulamog, the Infinite Gyre"
            | "Vodalian Serpent"
            | "Wing Splicer"
    ) {
        return false;
    }
    let station = p.script.contains("K:Station:");
    let spirit = n == "Chameleon Spirit";
    let from_hand = spirit || p.script.contains("PT:0/0") && n != "Invasion Submersible";
    let restricted = matches!(n, "Goblin Mutant" | "Orgg");
    let annex = matches!(n, "Kozilek, Butcher of Truth" | "Ulamog, the Infinite Gyre");
    let mut field = vec![
        "Gigantosaurus",
        "Island",
        "Swamp",
        "Mountain",
        "Forest",
        "Plains",
    ];
    if !from_hand {
        field.insert(0, n);
    }
    let mut theirs = vec![
        "Island",
        "Swamp",
        "Forest",
        "Mountain",
        "Test Ground",
        "Test Ground",
        "Test Ground",
        "Test Ground",
    ];
    if !restricted {
        theirs.extend(["Test Rider", "Test Shadow"]);
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
 {"life":40,"battlefield":field,"hand":if from_hand{vec![n]}else{vec![]},"library":vec!["Island";20]},
 {"life":40,"battlefield":theirs,"library":vec!["Island";20]}],"start":{"turn":5,"phase":"main1","active":0}})).unwrap()).unwrap();
    let find = |s: &Game, name: &str| {
        *s.battlefield
            .iter()
            .find(|&&id| s.obj(id).card.name == name)
            .expect(name)
    };
    let ready = |s: &Game| s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. });
    if from_hand {
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        if spirit {
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::PickOptions { .. })
            });
            g.submit(A, Action::PickOptions { picks: vec![4] }).unwrap();
        }
        advance(&mut g, |s| {
            s.turn > 5 && s.active == A && s.step == Step::Main1 && ready(s)
        });
    }
    let id = find(&g, n);
    let ally = find(&g, "Gigantosaurus");
    let defender = Target::Player(B);
    if station || n == "Invasion Submersible" {
        assert!(!g.is_creature(id));
        let action=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if !station || choices.tap.contains(&ally)||choices.cost_picks.iter().flatten().any(|&c|c==ally))).expect(n);
        g.submit(A, action).unwrap();
        advance(&mut g, ready);
        if station {
            assert!(g.obj(ally).tapped);
        }
    }
    let counters = match n {
        "Clockwork Beetle" => 2,
        "Clockwork Condor" | "Helium Squirter" | "Plaxcaster Frogling" => 3,
        "Clockwork Vorrac" => 4,
        "Slumbering Dragon" => 5,
        _ => 0,
    };
    if n == "Slumbering Dragon" {
        assert!(!g.attack_candidates().contains(&id));
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, counters);
        g.refresh();
    } else if counters != 0 {
        assert_eq!(g.obj(id).counters[&CounterKind::P1P1], counters);
    }
    assert!(g.is_creature(id));
    let ground = find(&g, "Test Ground");
    let flying = station || p.script.contains("K:Flying");
    assert_eq!(
        g.card_view(id).keywords.contains(&Keyword::Flying),
        flying,
        "{n}"
    );
    assert_eq!(g.can_block(ground, id), !flying, "{n}");
    if !restricted {
        assert!(g.can_block(find(&g, "Test Rider"), id), "{n}");
        assert!(!g.can_block(find(&g, "Test Shadow"), id), "{n}");
    }
    if n == "Peacekeeper" {
        assert!(g.attack_candidates().is_empty());
        advance(&mut g, |s| s.step == Step::Main2);
        assert_eq!(g.player(B).life, 40);
        return true;
    }
    let declare = |objects: &[_]| Action::DeclareAttackers {
        attackers: objects.iter().map(|&a| (a, defender)).collect(),
    };
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let pair = n == "Pipsqueak, Rebel Strongarm";
    if pair {
        assert!(g.clone().submit(A, declare(&[id])).is_err());
    }
    let list = if pair { vec![id, ally] } else { vec![id] };
    g.submit(A, declare(&list)).unwrap();
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    if annex {
        assert_eq!(g.player(B).graveyard.len(), 4);
    }
    let power = match n {
        "Chameleon Spirit" => 4,
        "Sharpshooter Elf" => 2,
        "Karn, Legacy Reforged" => 5,
        "Invasion Submersible" => 3,
        "Kamahl, Heart of Krosa" => 8,
        _ if counters > 0 => {
            if n == "Slumbering Dragon" {
                8
            } else {
                counters
            }
        }
        _ => p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("PT:"))
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .parse()
            .unwrap(),
    };
    assert_eq!(g.card_view(id).power, Some(power), "{n}");
    let damage = match n {
        "Ancient Lumberknot" => 4,
        "Bedrock Tortoise" => 6,
        _ => power,
    };
    let after = |s: &Game| {
        s.step == Step::Main2 || matches!(s.pending(), Decision::DeclareAttackers { .. })
    };
    let life = g.player(B).life;
    let mut open = g.clone();
    open.submit(B, Action::DeclareBlockers { blocks: vec![] })
        .unwrap();
    advance(&mut open, after);
    assert_eq!(
        open.player(B).life,
        life - damage - if pair { 10 } else { 0 },
        "{n}"
    );
    if n.starts_with("Clockwork") {
        assert_eq!(open.obj(id).counters[&CounterKind::P1P1], counters - 1);
    }
    match n {
        "Hooded Blightfang" => assert_eq!((open.player(A).life, life), (41, 39)),
        "Elegy Acolyte" => assert_eq!((open.player(A).life, open.player(A).hand.len()), (43, 1)),
        "Raiyuu, Storm's Edge" | "Raph & Leo, Sibling Rivals" => assert!(
            !open.obj(id).tapped && matches!(open.pending(), Decision::DeclareAttackers { .. })
        ),
        _ => (),
    }
    let block = |x| Action::DeclareBlockers {
        blocks: vec![(x, id)],
    };
    if flying && g.battlefield.contains(&ground) {
        assert!(g.clone().submit(B, block(ground)).is_err());
    }
    let blocker = *g
        .battlefield
        .iter()
        .find(|&&o| g.obj(o).controller == B && g.can_block(o, id) && g.is_creature(o))
        .expect(n);
    g.submit(B, block(blocker)).unwrap();
    advance(&mut g, after);
    assert!(g.player(B).life > open.player(B).life, "{n}");
    if matches!(n, "Lowland Basilisk" | "Ohran Viper" | "Skewer Slinger") {
        assert!(!g.battlefield.contains(&blocker));
    }
    if n == "Duskworker" {
        assert!(g.battlefield.contains(&id) && g.obj(id).damage == 0);
    }
    true
}
