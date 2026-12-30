use mtg_engine::{
    card::Keyword, scenario, Action, CardDb, Decision, Event, Game, PlayerId, Step, Target,
};
use mtgb_sa::Printing;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

// These cards have an independently playable or transformable reverse face.
// Legacy fixtures place the front on the battlefield. Reverse-face abilities
// are exercised after the real transition or face choice in eclipse_resolution.
pub(crate) fn dfc(p: &Printing) -> bool {
    p.chain
        .is_some_and(|c| c.trigger_texts.iter().any(|(k, _)| *k == "ReverseName"))
}
pub(crate) fn front(p: &Printing) -> &'static str {
    if dfc(p) {
        p.face_script(false)
    } else {
        p.script
    }
}
fn through(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..90 {
        if done(g) {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("{:?}", g.pending());
}
fn settle(g: &mut Game) {
    through(g, |g| {
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { player: A })
    })
}

pub(crate) fn combat(db: &mut CardDb, p: &Printing) -> bool {
    let face = front(p);
    if !face.lines().any(|l| {
        l.strip_prefix("Types:")
            .is_some_and(|s| s.split_whitespace().any(|t| t == "Creature"))
    }) {
        return false;
    }
    let name = p.name;
    let spec=serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":[name,"Test Shelter"],"hand":["Forest","Forest","Forest"],"library":vec!["Forest";24]},
        {"battlefield":["Test Ground","Test Flyer"],"hand":["Forest"],"library":vec!["Forest";24]}],
        "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let (id, ground, air) = (g.battlefield[0], g.battlefield[2], g.battlefield[3]);
    // The hand has three cards. Katilda counts herself and Test Shelter,
    // which supplies one extra toughness so an unmodified Mimic survives.
    let printed = face
        .lines()
        .find_map(|l| l.strip_prefix("PT:"))
        .expect(name);
    let (power, toughness) = match name {
        "Alrund, God of the Cosmos" | "A-Alrund, God of the Cosmos" => (4, 4),
        "A-Uurg, Spawn of Turg" => (0, 5),
        "Katilda, Dawnhart Martyr" => (2, 2),
        "Sage of Ancient Lore" => (3, 3),
        _ => {
            let (p, t) = printed.split_once('/').expect(name);
            (p.parse::<i32>().expect(name), t.parse::<i32>().expect(name))
        }
    };
    let v = g.card_view(id);
    assert_eq!(
        (v.power, v.toughness),
        (Some(power), Some(toughness + 1)),
        "{name}"
    );
    for (line, keyword) in [
        ("K:Flying", Keyword::Flying),
        ("K:Double Strike", Keyword::DoubleStrike),
        ("K:Vigilance", Keyword::Vigilance),
        ("K:Menace", Keyword::Menace),
        ("K:Defender", Keyword::Defender),
    ] {
        assert_eq!(
            v.keywords.contains(&keyword),
            face.lines().any(|l| l == line)
                || name == "Dion, Bahamut's Dominant" && line == "K:Flying",
            "{name}: {line}"
        );
    }
    if name == "A-Dreamshackle Geist" {
        through(&mut g, |g| {
            matches!(g.pending(), Decision::PickOptions { .. })
        });
        g.submit(A, Action::PickOptions { picks: vec![] }).unwrap();
    }
    if name == "Henrika Domnathi" {
        // Choose the draw mode to retain both the attacker and the blockers.
        through(&mut g, |g| {
            matches!(g.pending(), Decision::PickOptions { .. })
        });
        g.submit(A, Action::PickOptions { picks: vec![1] }).unwrap();
    }
    through(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    let Decision::DeclareAttackers { candidates, .. } = g.pending() else {
        unreachable!()
    };
    let attack = Action::DeclareAttackers {
        attackers: vec![(id, Target::Player(B))],
    };
    if face.lines().any(|l| l == "K:Defender") || name == "Lambholt Pacifist" {
        assert!(!candidates.contains(&id), "{name}");
        assert!(g.submit(A, attack).is_err(), "{name}");
        return true;
    }
    assert!(candidates.contains(&id), "{name}");
    let vigilant = g.card_view(id).keywords.contains(&Keyword::Vigilance);
    g.submit(A, attack).expect(name);
    assert_eq!(g.obj(id).tapped, !vigilant, "{name}");
    // If no legal block exists, SA can skip the block declaration entirely.
    settle(&mut g);
    if g.card_view(id).keywords.contains(&Keyword::Flying) {
        assert!(!g.can_block(ground, id), "{name}");
        assert!(g.can_block(air, id), "{name}");
    }
    if face.lines().any(|l| l == "K:Skulk") {
        assert!(g.can_block(ground, id), "{name}");
        assert!(!g.can_block(air, id), "{name}");
    }
    if face.contains("S:Mode$ CantBlockBy ") && name != "A-Kargan Intimidator" {
        assert!(!g.can_block(ground, id), "{name}");
        assert_eq!(g.can_block(air, id), name == "Shrill Howler", "{name}");
    }
    let v = g.card_view(id);
    let expected = v.power.unwrap().max(0)
        * if v.keywords.contains(&Keyword::DoubleStrike) {
            2
        } else {
            1
        };
    let mut dealt = 0;
    for _ in 0..150 {
        if g.step == Step::Main2 {
            break;
        }
        let (who, a) = match g.pending() {
            Decision::DeclareBlockers { .. } => (B, Action::DeclareBlockers { blocks: vec![] }),
            _ => scenario::default_answer(&g).expect(name),
        };
        for event in g.submit(who, a).expect(name) {
            if let Event::Damage {
                source,
                target: Target::Player(B),
                amount,
                combat: true,
            } = event
            {
                if source == id {
                    dealt += amount
                }
            }
        }
    }
    // A trigger may change either life total independently of combat damage.
    assert_eq!(g.step, Step::Main2, "{name}");
    assert_eq!(dealt, expected, "{name}");
    true
}

pub(crate) fn condition(db: &mut CardDb, name: &str) {
    for high in [false, true] {
        let mut field = vec![name];
        let x = if high { 4 } else { 1 };
        let expected = match name {
            "Alrund, God of the Cosmos" | "A-Alrund, God of the Cosmos" => (1 + x, 1 + x),
            "Sage of Ancient Lore" => (x, x),
            "Augmenter Pugilist" => {
                field.extend(vec!["Forest"; if high { 8 } else { 7 }]);
                if high {
                    (8, 8)
                } else {
                    (3, 3)
                }
            }
            "Kolvori, God of Kinship" => {
                field.push("Test Ronin");
                if high {
                    field.push("Isamaru, Hound of Konda");
                    (6, 6)
                } else {
                    (2, 4)
                }
            }
            _ => panic!("{name}"),
        };
        let spec = serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":vec!["Forest";x as usize]},{}],
            "start":{"turn":3,"active":0,"phase":"main1"}}))
        .unwrap();
        let g = scenario::build(db, &spec).unwrap();
        let view = g.card_view(g.battlefield[0]);
        assert_eq!(
            (view.power.unwrap(), view.toughness.unwrap()),
            expected,
            "{name}"
        );
        assert_eq!(
            view.keywords.contains(&Keyword::Vigilance),
            high && name == "Kolvori, God of Kinship",
            "{name}"
        );
    }
}

pub(crate) fn anthem(db: &mut CardDb, name: &str) {
    let spec=serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":[name,"Isamaru, Hound of Konda","Fugitive Wizard","Runeclaw Bear","Island","Island","Plains","Plains"],"hand":["Boomerang","Holy Strength"]},
        {"battlefield":["Fugitive Wizard"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let (id, dog, wiz, bear, opp) = (
        g.battlefield[0],
        g.battlefield[1],
        g.battlefield[2],
        g.battlefield[3],
        g.battlefield[8],
    );
    if name == "Halvar, God of Battle" {
        g.submit(
            A,
            Action::cast(g.player(A).hand[1], vec![Target::Object(wiz)]),
        )
        .unwrap();
        settle(&mut g);
    }
    if name == "Instigator Gang" {
        assert_eq!(g.card_view(wiz).power, Some(1));
        through(&mut g, |g| {
            matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(wiz, Target::Player(B))],
            },
        )
        .unwrap();
        settle(&mut g);
    }
    for active in [true, false] {
        let wizard = g.card_view(wiz);
        assert_eq!(g.card_view(opp).power, Some(1), "{name}");
        assert_eq!(g.card_view(bear).power, Some(2), "{name}");
        match name {
            "Mayor of Avabruck" => assert_eq!(
                (wizard.power, wizard.toughness),
                if active {
                    (Some(2), Some(2))
                } else {
                    (Some(1), Some(1))
                }
            ),
            "Instigator Gang" => assert_eq!(wizard.power, Some(if active { 2 } else { 1 })),
            "Esika, God of the Tree" => {
                assert_eq!(
                    g.card_view(dog).keywords.contains(&Keyword::Vigilance),
                    active
                );
                assert_eq!(g.legal_mana_actions(A, &|x| x == dog).is_empty(), !active);
                assert!(!wizard.keywords.contains(&Keyword::Vigilance));
            }
            "Halvar, God of Battle" => {
                assert_eq!(wizard.keywords.contains(&Keyword::DoubleStrike), active);
                assert!(!g.card_view(bear).keywords.contains(&Keyword::DoubleStrike));
            }
            _ => panic!("{name}"),
        }
        if active {
            g.submit(
                A,
                Action::cast(g.player(A).hand[0], vec![Target::Object(id)]),
            )
            .unwrap();
            settle(&mut g);
            assert!(!g.battlefield.contains(&id));
        }
    }
}

// Rebalanced cards have their own mana costs and printed stats. Use real
// objects and costs rather than inferring their results from the base name.
pub(crate) fn alchemy(db: &mut CardDb, name: &str) {
    use Keyword::*;
    const BEAR: &str = "Runeclaw Bear";
    let mut hand = vec!["Boomerang", "Travel Preparations"];
    let mut field = vec![name, BEAR];
    if name == "A-Hagra Constrictor" {
        hand.push(name);
        field.remove(0);
    }
    if name == "A-Cloister Gargoyle" {
        hand.extend(["Cloister Gargoyle"; 4]);
    }
    field.extend([
        "Goblin Piker",
        "Walking Corpse",
        "Slither Blade",
        "Bonesplitter",
        "Rumbling Baloth",
    ]);
    field.extend(["Plains", "Forest", "Island", "Swamp", "Mountain"].repeat(4));
    let spec = serde_json::from_value(json!({"name":name,"players":[
      {"battlefield":field,"hand":hand,"library":vec!["Forest";16]},
      {"battlefield":["Rumbling Baloth","Goblin Piker"],"library":["Forest","Forest"]}],
      "start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let lookup = |g: &Game, n: &str| {
        g.permanents_of(A)
            .into_iter()
            .find(|&id| g.obj(id).def.name == n)
            .unwrap()
    };
    let hand = |g: &Game, n: &str| {
        *g.player(A)
            .hand
            .iter()
            .find(|&&id| g.obj(id).def.name == n)
            .unwrap()
    };
    let cast = |g: &mut Game, n: &str, targets: Vec<Target>| {
        g.submit(A, Action::cast(hand(g, n), targets)).expect(n);
        settle(g);
    };
    if name == "A-Hagra Constrictor" {
        cast(&mut g, name, vec![]);
    }
    let id = lookup(&g, name);
    let bear = lookup(&g, BEAR);
    let gear = lookup(&g, "Bonesplitter");
    let warrior = lookup(&g, "Goblin Piker");
    let enemy = g.battlefield[field.len()];
    let kw = |g: &Game, i, k| g.card_view(i).keywords.contains(&k);
    let ward = |g: &Game, i| {
        g.card_view(i)
            .keywords
            .iter()
            .any(|k| matches!(k,Ward(cost)if cost.mana.generic==1))
    };
    let pt = |g: &Game, i| {
        let v = g.card_view(i);
        (v.power.unwrap(), v.toughness.unwrap())
    };
    let bounce = |g: &mut Game| cast(g, "Boomerang", vec![Target::Object(id)]);
    let counter = |g: &mut Game| cast(g, "Travel Preparations", vec![Target::Object(bear)]);
    match name {
        "A-Capenna Express" | "A-Esika's Chariot" => {
            assert!(!g.is_creature(id));
            let pilot = lookup(&g, "Rumbling Baloth");
            let mut act = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a,Action::Activate{choices,..}if !choices.tap.is_empty()))
                .expect(name);
            if let Action::Activate { choices, .. } = &mut act {
                choices.tap = vec![pilot];
            }
            g.submit(A, act).unwrap();
            settle(&mut g);
            assert!(g.is_creature(id) && g.obj(pilot).tapped);
            let p = if name == "A-Capenna Express" { 7 } else { 4 };
            assert_eq!(pt(&g, id), (p, p));
            through(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            through(&mut g, |g| g.step == Step::Main2);
            assert_eq!(g.player(B).life, 20 - p);
        }
        "A-Bruenor Battlehammer" => {
            let targets = vec![vec![Target::Object(gear)], vec![Target::Object(bear)]];
            let act = Action::Activate {
                source: id,
                index: 0,
                choices: mtg_engine::Choices::targets(targets),
            };
            g.submit(A, act).unwrap();
            settle(&mut g);
            assert_eq!(pt(&g, bear), (6, 2));
            bounce(&mut g);
            assert_eq!(pt(&g, bear), (4, 2));
            assert_eq!(g.obj(gear).attached_to, Some(bear));
        }
        "A-Narfi, Betrayer King" | "A-Silver-Fur Master" | "A-Kargan Warleader" => {
            let (actor, p, t) = match name {
                "A-Narfi, Betrayer King" => (lookup(&g, "Walking Corpse"), 2, 2),
                "A-Silver-Fur Master" => (lookup(&g, "Slither Blade"), 1, 2),
                _ => (warrior, 2, 1),
            };
            assert_eq!(pt(&g, actor), (p + 1, t + 1));
            assert_eq!(pt(&g, bear), (2, 2));
            assert_eq!(pt(&g, g.battlefield[field.len() + 1]), (2, 1));
            if actor == warrior {
                assert!(ward(&g, actor));
            }
            bounce(&mut g);
            assert_eq!(pt(&g, actor), (p, t));
            assert!(!ward(&g, actor));
        }
        "A-Gnarlid Colony" | "A-Hagra Constrictor" | "A-Sigardian Paladin" => {
            let key = || {
                if name == "A-Hagra Constrictor" {
                    Menace
                } else {
                    Trample
                }
            };
            let target = if name == "A-Sigardian Paladin" {
                id
            } else {
                bear
            };
            assert!(!kw(&g, target, key()));
            counter(&mut g);
            assert!(kw(&g, target, key()));
            assert!(!kw(&g, warrior, key()));
            if target == id {
                assert!(kw(&g, id, Lifelink));
                through(&mut g, |g| g.active == B && g.step == Step::Main1);
                assert!(!kw(&g, id, Lifelink));
            } else {
                bounce(&mut g);
                assert!(!kw(&g, target, key()));
                assert_eq!(pt(&g, bear), (3, 3));
            }
        }
        "A-Armory Veteran" | "A-Dwarfhold Champion" => {
            let old = pt(&g, id);
            for host in [id, bear] {
                let choices = mtg_engine::Choices::targets(vec![vec![Target::Object(host)]]);
                g.submit(
                    A,
                    Action::Activate {
                        source: gear,
                        index: 0,
                        choices,
                    },
                )
                .unwrap();
                settle(&mut g);
                assert_eq!(g.obj(gear).attached_to, Some(host));
                assert_eq!(kw(&g, id, Menace), host == id && name == "A-Armory Veteran");
                assert_eq!(
                    pt(&g, id),
                    if host == id {
                        (
                            old.0 + 2,
                            old.1 + 2 * i32::from(name == "A-Dwarfhold Champion"),
                        )
                    } else {
                        old
                    }
                );
            }
        }
        "A-Cloister Gargoyle" => {
            assert_eq!(pt(&g, id), (0, 3));
            assert!(!kw(&g, id, Flying));
            for _ in 0..4 {
                cast(&mut g, "Cloister Gargoyle", vec![]);
            }
            assert_eq!(g.dungeons_completed(A), 1); // Lost Mine can also put a counter on the Gargoyle.
            let counters = g
                .obj(id)
                .counters
                .get(&mtg_engine::card::CounterKind::P1P1)
                .copied()
                .unwrap_or(0);
            assert_eq!(pt(&g, id), (3 + counters, 3 + counters));
            assert!(kw(&g, id, Flying));
        }
        "A-Futurist Operative" => {
            assert!(g.can_block(enemy, id));
            through(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            assert_eq!(pt(&g, id), (1, 1));
            assert!(!g.can_block(enemy, id));
            g.submit(
                A,
                Action::Activate {
                    source: id,
                    index: 0,
                    choices: Default::default(),
                },
            )
            .unwrap();
            settle(&mut g);
            assert_eq!(pt(&g, id), (0, 4));
            assert!(g.can_block(enemy, id));
        }
        "A-Kargan Intimidator" => {
            assert!(g.can_block(enemy, warrior));
            let choices = mtg_engine::Choices {
                modes: vec![1],
                ..mtg_engine::Choices::targets(vec![vec![Target::Object(enemy)]])
            };
            g.submit(
                A,
                Action::Activate {
                    source: id,
                    index: 0,
                    choices,
                },
            )
            .unwrap();
            settle(&mut g);
            assert!(!g.can_block(enemy, warrior));
            assert!(g.can_block(enemy, bear));
        }
        "A-Triumphant Adventurer" => {
            assert!(kw(&g, id, FirstStrike));
            through(&mut g, |g| g.active == B && g.step == Step::Main1);
            assert!(!kw(&g, id, FirstStrike));
        }
        "A-Dragon's Rage Channeler" | "A-Syndicate Infiltrator" => {
            let is_drc = name == "A-Dragon's Rage Channeler";
            for high in [false, true] {
                let mut yard = if is_drc {
                    vec!["Forest", "Memnite"]
                } else {
                    vec!["Forest", "Shock", "Runeclaw Bear", "Wind Drake"]
                };
                if high {
                    yard.push(if is_drc { "Shock" } else { "Rumbling Baloth" });
                }
                let spec=serde_json::from_value(json!({"name":name,"players":[{"battlefield":[name],"graveyard":yard},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let g = scenario::build(db, &spec).unwrap();
                let x = g.battlefield[0];
                assert_eq!(
                    pt(&g, x),
                    match (is_drc, high) {
                        (true, false) => (1, 1),
                        (true, true) => (3, 1),
                        (false, false) => (3, 3),
                        (false, true) => (5, 5),
                    }
                );
                if is_drc {
                    assert_eq!(kw(&g, x, Flying), high);
                }
            }
        }
        _ => panic!("missing check {name}"),
    }
}
