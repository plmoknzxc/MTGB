use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target, Zone,
};
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if done(g) {
            return;
        }
        let (p, mut action) =
            scenario::default_answer(g).unwrap_or_else(|| panic!("no response {:?}", g.pending()));
        match g.pending() {
            Decision::PickTargets { min: 0, .. } => {
                action = Action::PickTargets { targets: vec![] }
            }
            Decision::PickCards { min: 0, .. } => action = Action::PickCards { cards: vec![] },
            Decision::DeclareAttackers { .. } => {
                action = Action::DeclareAttackers { attackers: vec![] }
            }
            Decision::DeclareBlockers { .. } => action = Action::DeclareBlockers { blocks: vec![] },
            _ => {}
        }
        g.submit(p, action).unwrap();
    }
    panic!("stalled {:?} {:?}", g.step, g.pending());
}

fn ready(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { player: A })
}

fn attackers(g: &Game, p: PlayerId) -> bool {
    matches!(g.pending(), Decision::DeclareAttackers{player,..} if player==p)
}

fn attack(id: ObjectId, defender: PlayerId) -> Action {
    Action::DeclareAttackers {
        attackers: vec![(id, Target::Player(defender))],
    }
}

fn station(g: &mut Game, db: &mut CardDb, src: ObjectId, threshold: i32) {
    // One fresh pilot for each activation keeps auto-payment deterministic.
    // Sarcophagus grants each pilot +1/+0.
    let power = if g.obj(src).card.name == "Sarcophagus, Ship of the Dead" {
        2
    } else {
        1
    };
    for charge in (power..=threshold).step_by(power as usize) {
        assert!(!g.is_creature(src));
        let pilot = g.create_card(
            A,
            db.get("Mons's Goblin Raiders").unwrap(),
            Zone::Battlefield,
        );
        g.refresh();
        let action = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .expect("station");
        g.submit(A, action).unwrap();
        advance(g, ready);
        assert!(g.obj(pilot).tapped);
        assert_eq!(
            g.obj(src).counters[&CounterKind::Named("CHARGE".into())],
            charge
        );
    }
    assert!(g.is_creature(src) && g.card_view(src).keywords.contains(&Keyword::Flying));
}

pub fn check(db: &mut CardDb, p: &mtgb_sa::Printing) -> bool {
    let n = p.name;
    let mut field = vec![n];
    let mut yard = vec![];
    let mut hand = vec![];
    let mut ship = None;
    let mut last = None;
    let mut devotion = None;
    match n {
        "Class-4 Tactical Cube"
        | "D-7 Battle Cruiser"
        | "Dawnsire, Sunstar Dreadnought"
        | "Debris Field Crusher"
        | "Exploration Broodship"
        | "I.K.S. Negh'Var, Imperial Flagship"
        | "K't'inga-Class Battle Cruiser"
        | "Sarcophagus, Ship of the Dead"
        | "Synthesizer Labship"
        | "U.S.S. Defiant, Tough Little Ship"
        | "U.S.S. Farragut, Bold Explorer"
        | "U.S.S. Reliant, From Hell's Heart" => {
            ship = Some(
                p.script
                    .lines()
                    .find_map(|l| l.strip_prefix("K:Station:"))
                    .unwrap()
                    .parse::<i32>()
                    .unwrap(),
            );
        }
        "Erebos, Bleak-Hearted" | "Erebos, God of the Dead" => {
            devotion = Some(("Walking Corpse", 4))
        }
        "Heliod, God of the Sun" | "Heliod, Sun-Crowned" => devotion = Some(("Savannah Lions", 4)),
        "Purphoros, God of the Forge" => devotion = Some(("Mons's Goblin Raiders", 4)),
        "Thassa, Deep-Dwelling" => devotion = Some(("Wind Drake", 4)),
        "Xenagos, God of Revels" => devotion = Some(("Runeclaw Bear", 5)),
        "Iroas, God of Victory" => devotion = Some(("Savannah Lions", 5)),
        "Patchwork Beastie" => {
            yard = vec!["Forest", "Memnite"];
            last = Some("Shock");
        }
        "The Lion-Turtle" => {
            yard = vec!["Basic Conjuration"; 2];
            last = Some("Basic Conjuration");
        }
        "The Warring Triad" => {
            yard = vec!["Forest"; 7];
            last = Some("Forest");
        }
        "Flowering Lumberknot" => {
            field.push("Mountain");
            hand.push("Stonewright");
        }
        "Weathered Sentinels" => {}
        _ => return false,
    }
    if let Some((body, count)) = devotion {
        field.extend(vec![body; count - 1]);
    }
    let spec=serde_json::from_value(json!({
        "name":n, "players":[
            {"battlefield":field,"hand":hand,"graveyard":yard,"library":["Plains","Forest"],"life":50},
            {"battlefield":["Wind Drake","Wind Drake","Runeclaw Bear"],"library":["Island","Swamp"],"life":50}
        ], "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let src = g.battlefield[0];
    let (flyer, second, ground) = (
        g.battlefield[field.len()],
        g.battlefield[field.len() + 1],
        g.battlefield[field.len() + 2],
    );
    if n == "Weathered Sentinels" {
        advance(&mut g, |g| attackers(g, A));
        assert!(
            g.clone().submit(A, attack(src, B)).is_err(),
            "must be attacked first"
        );
        g.submit(A, Action::DeclareAttackers { attackers: vec![] })
            .unwrap();
        advance(&mut g, |g| attackers(g, B));
        g.submit(B, attack(ground, A)).unwrap();
        advance(&mut g, |g| attackers(g, A));
    } else {
        assert!(!g.attack_candidates().contains(&src), "{n}");
        if g.is_creature(src) {
            assert!(g.cant_block(src), "{n}");
        }
        if let Some(needed) = last {
            g.create_card(A, db.get(needed).unwrap(), Zone::Graveyard);
            g.refresh();
        } else if let Some((body, _)) = devotion {
            g.create_card(A, db.get(body).unwrap(), Zone::Battlefield);
            g.refresh();
        } else if let Some(limit) = ship {
            station(&mut g, db, src, limit);
        } else {
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            for _ in 0..16 {
                match g.pending() {
                    Decision::PickOptions { player, .. } => {
                        g.submit(player, Action::yes(true)).unwrap()
                    }
                    Decision::PickCards {
                        player, options, ..
                    } if options.contains(&src) => g
                        .submit(player, Action::PickCards { cards: vec![src] })
                        .unwrap(),
                    Decision::Priority { player } if !g.stack.is_empty() => {
                        g.submit(player, Action::Pass).unwrap()
                    }
                    _ => break,
                };
            }
            assert!(ready(&g), "{:?}", g.pending());
            let bonded = g.paired_with(src).expect("soulbond");
            assert_eq!(g.obj(bonded).card.name, "Stonewright");
        }
        assert!(
            g.is_creature(src) && g.attack_candidates().contains(&src),
            "{n}"
        );
        advance(&mut g, |g| attackers(g, A));
    }
    let flying = ship.is_some() || n == "The Warring Triad";
    let reach = matches!(n, "The Lion-Turtle" | "Weathered Sentinels");
    assert!(!g.cant_block(src) && g.can_block(src, ground), "{n}");
    assert_eq!(g.can_block(src, flyer), flying || reach, "{n}");
    assert_eq!(g.can_block(ground, src), !flying, "{n}");
    assert!(g.can_block(flyer, src));
    let mut sick = g.clone();
    std::sync::Arc::make_mut(&mut sick.objects[src.0 as usize]).controlled_since = sick.turn;
    assert_eq!(
        sick.attack_candidates().contains(&src),
        n == "The Warring Triad",
        "{n} haste"
    );
    g.submit(A, attack(src, B)).unwrap();
    advance(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { .. })
    });
    let block_one = Action::DeclareBlockers {
        blocks: vec![(flyer, src)],
    };
    if flying {
        assert!(g
            .clone()
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(ground, src)]
                }
            )
            .is_err());
    }
    let mut blocked = g.clone();
    if n == "Iroas, God of Victory" {
        assert!(blocked.submit(B, block_one).is_err());
        blocked
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(flyer, src), (second, src)],
                },
            )
            .unwrap();
    } else {
        blocked.submit(B, block_one).unwrap();
    }
    let life = g.player(B).life;
    let damage = g.card_view(src).power.unwrap();
    assert!(damage > 0);
    advance(&mut blocked, |g| g.step == Step::Main2);
    let overflow = if matches!(n, "The Warring Triad" | "Weathered Sentinels") {
        // A single 2/2 Drake can absorb only two points of trample damage.
        damage - 2
    } else {
        0
    };
    assert_eq!(blocked.player(B).life, life - overflow, "{n} blocked");
    if n == "Iroas, God of Victory" {
        assert!(blocked.battlefield.contains(&src));
    }
    g.submit(B, Action::DeclareBlockers { blocks: vec![] })
        .unwrap();
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.player(B).life, life - damage, "{n}");
    true
}
