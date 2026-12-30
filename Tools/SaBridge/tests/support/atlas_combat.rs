use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target};
use serde_json::{json, Value};
use std::collections::HashSet;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

pub fn names() -> HashSet<String> {
    include_str!("../../atlas_cases.jsonl")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let row: Value = serde_json::from_str(line).unwrap();
            row["name"].as_str().unwrap().to_owned()
        })
        .collect()
}

fn advance(g: &mut Game, name: &str, stop: impl Fn(&Game) -> bool) {
    for _ in 0..160 {
        if stop(g) {
            return;
        }
        let (who, mut action) =
            scenario::default_answer(g).unwrap_or_else(|| panic!("{name}: {:?}", g.pending()));
        if name == "Flaxen Intruder"
            && matches!(
                g.pending(),
                Decision::PickOptions {
                    purpose: mtg_engine::decision::Purpose::Optional
                        | mtg_engine::decision::Purpose::PayCost,
                    ..
                }
            )
        {
            action = Action::yes(false);
        }
        g.submit(who, action)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    panic!("{name} stalled at {:?} {:?}", g.step, g.pending());
}

// My Precious grants the restriction to its host. Attack alongside an ordinary
// creature so the opponent can still submit a real block declaration.
pub fn equipped_attack(db: &mut CardDb, name: &str) {
    let spec = serde_json::from_value(json!({
        "name":name,
        "players":[
            {"battlefield":[name,"Runeclaw Bear","Eager Cadet","Forest","Forest"],"library":["Forest"]},
            {"battlefield":["Test Ground"],"library":["Island"]}
        ],
        "start":{"turn":5,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let (gear, host, ally, guard) = (g.battlefield[0], g.battlefield[1], g.battlefield[2], g.battlefield[5]);
    assert!(!g.is_creature(gear) && g.can_block(guard, host));
    let equip = g.legal_actions_of_card(A, gear).into_iter().find(|a| {
        matches!(a, Action::Activate { choices, .. } if choices.targets == vec![vec![Target::Object(host)]])
    }).expect(name);
    g.submit(A, equip).unwrap();
    advance(&mut g, name, |s| matches!(s.pending(), Decision::DeclareAttackers { player: A, .. }));
    assert_eq!(g.obj(gear).attached_to, Some(host));
    assert_eq!(g.player(A).life, 18);
    g.submit(A, Action::DeclareAttackers {
        attackers: vec![(host, Target::Player(B)), (ally, Target::Player(B))],
    }).unwrap();
    advance(&mut g, name, |s| matches!(s.pending(), Decision::DeclareBlockers { player: B, .. }));
    let block = |attacker| Action::DeclareBlockers { blocks: vec![(guard, attacker)] };
    assert!(g.submit(B, block(host)).is_err());
    g.submit(B, block(ally)).unwrap();
    advance(&mut g, name, |s| s.step == Step::Main2);
    assert_eq!(g.player(B).life, 18);
    assert!(g.battlefield.contains(&host) && !g.battlefield.contains(&ally));
}

// The Adventure/Omen spell does not contribute stats or keywords on the battlefield.
pub fn check(db: &mut CardDb, name: &str, front: &str) -> bool {
    if !front
        .lines()
        .filter_map(|s| s.strip_prefix("Types:"))
        .any(|types| types.split_whitespace().any(|t| t == "Creature"))
    {
        return false;
    }
    let pt = front
        .lines()
        .find_map(|s| s.strip_prefix("PT:"))
        .expect(name);
    let (power, toughness): (i32, i32) = match (name, pt) {
        ("Beanstalk Giant", "*/*") => (2, 2), // Only the attacker's two lands.
        ("Cruel Somnophage", "*/*") => (3, 3), // Three creatures in three graveyards.
        _ => {
            let (p, t) = pt.split_once('/').expect(name);
            (p.parse().expect(name), t.parse().expect(name))
        }
    };
    let has = |key| front.lines().any(|s| s == key);
    let flying = has("K:Flying");
    let menace = has("K:Menace");
    let unblockable = name == "Bilbo, Luckwearer";
    let ground_allowed =
        !flying && !unblockable && !matches!(name, "Dread Linnorm" | "Stormkeld Vanguard");
    let cant_block = matches!(
        name,
        "Rimrock Knight" | "Order of Midnight" | "Young Red Dragon"
    );
    // A large blocker absorbs all trample damage and makes deathtouch observable.
    let large = menace || has("K:Trample") || has("K:Deathtouch");
    let guard = if large { "Atlas Guard" } else { "Test Flyer" };
    let build = |db: &mut CardDb, ally: &str| {
        let spec = serde_json::from_value(json!({
            "name":name,
            "players":[
                {"life":40,"battlefield":[name,ally,"Forest","Island"],"graveyard":["Runeclaw Bear"],"library":["Forest","Island","Forest","Island"]},
                {"life":40,"battlefield":["Test Ground",guard,"Atlas Guard"],"graveyard":["Forest"],"library":["Island"]},
                {"life":40,"battlefield":["Swamp"],"graveyard":["Memnite"],"library":["Swamp"]},
                {"life":40,"graveyard":["Walking Corpse","Forest"],"library":["Plains"]}
            ],
            "start":{"turn":5,"active":0,"phase":"main1"}
        })).unwrap();
        scenario::build(db, &spec).unwrap_or_else(|e| panic!("{name}: {e:?}"))
    };
    let declare = |id| Action::DeclareAttackers {
        attackers: vec![(id, Target::Player(B))],
    };
    let attackers = |g: &Game| matches!(g.pending(), Decision::DeclareAttackers { player: A, .. });
    if name == "Lovestruck Beast" {
        // A 2/2 ally keeps the declaration open without satisfying the Beast.
        let mut wrong = build(db, "Test Ground");
        let id = wrong.battlefield[0];
        advance(&mut wrong, name, attackers);
        assert!(wrong.submit(A, declare(id)).is_err(), "{name}: no 1/1 ally");
    }
    let mut g = build(db, "Eager Cadet");
    let id = g.battlefield[0];
    let (ground, bird, extra) = (g.battlefield[4], g.battlefield[5], g.battlefield[6]);
    assert_eq!(g.obj(id).card.name, name);
    let v = g.card_view(id);
    assert_eq!(
        (v.power, v.toughness),
        (Some(power), Some(toughness)),
        "{name}"
    );
    assert!(g.attack_candidates().contains(&id), "{name}");
    let mut sick = g.clone();
    std::sync::Arc::make_mut(&mut sick.objects[id.0 as usize]).controlled_since = 5;
    assert_eq!(
        sick.attack_candidates().contains(&id),
        has("K:Haste"),
        "{name}"
    );
    assert_eq!(
        sick.summoning_sick_for_abilities(id),
        !has("K:Haste"),
        "{name}"
    );
    assert_eq!(
        !g.cant_block(id) && g.can_block(id, bird),
        !cant_block && (flying || has("K:Reach")),
        "{name}: block flyer"
    );
    assert_eq!(
        !g.cant_block(id) && g.can_block(id, ground),
        !cant_block && name != "Brazen Borrower",
        "{name}: block ground"
    );
    assert_eq!(g.can_block(ground, id), ground_allowed, "{name}: ground");
    assert_eq!(g.can_block(bird, id), !unblockable, "{name}: flying");
    advance(&mut g, name, attackers);
    g.submit(A, declare(id))
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(g.obj(id).tapped, !has("K:Vigilance"), "{name}");
    advance(&mut g, name, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { player: B, .. }) || s.step == Step::Main2
    });
    let damage = power + i32::from(name == "Steady Tortoise");
    let total = if has("K:Double Strike") {
        damage * 2
    } else {
        damage
    };
    let finish = |g: &mut Game, blocked: bool| {
        advance(g, name, |s| s.step == Step::Main2);
        let gain = if has("K:Lifelink") { damage } else { 0 };
        assert_eq!(g.player(A).life, 40 + gain, "{name}: lifelink");
        assert_eq!(
            g.player(B).life,
            if blocked { 40 } else { 40 - total },
            "{name}: damage"
        );
        for other in [PlayerId(2), PlayerId(3)] {
            assert_eq!(g.player(other).life, 40, "{name}: bystander");
        }
        let first = has("K:First Strike") || has("K:Double Strike") || name == "Ratcatcher Trainee";
        let survives = !blocked || first || has("K:Indestructible") || name == "Guardian Naga";
        assert_eq!(g.battlefield.contains(&id), survives, "{name}: attacker");
        let kills = has("K:Deathtouch") || (!large && damage >= 2);
        assert_eq!(
            g.battlefield.contains(&bird),
            !(blocked && kills),
            "{name}: blocker"
        );
    };
    if g.step == Step::Main2 {
        assert!(unblockable, "{name}: missing block decision");
        finish(&mut g, false);
        return true;
    }
    assert_eq!(
        g.card_view(id).power,
        Some(damage),
        "{name}: attack trigger"
    );
    assert_eq!(
        g.can_block(ground, id),
        ground_allowed && name != "Reaper of Night",
        "{name}: after attack"
    );
    let mut open = g.clone();
    open.submit(B, Action::DeclareBlockers { blocks: vec![] })
        .unwrap();
    finish(&mut open, false);
    let mut blocks = vec![(bird, id)];
    if menace || unblockable {
        assert!(
            g.clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: blocks.clone()
                    }
                )
                .is_err(),
            "{name}: solo block"
        );
        if unblockable {
            return true;
        }
        blocks.push((extra, id));
    }
    g.submit(B, Action::DeclareBlockers { blocks })
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    finish(&mut g, true);
    true
}
