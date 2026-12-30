use super::*;
use std::collections::BTreeSet;

pub(super) fn result(g: &mut Game, p: &Printing, id: ObjectId, recipient: PlayerId, fires: bool) {
    assert_eq!(g.stack.len(), usize::from(fires), "{}", p.name);
    if !fires {
        return;
    }
    let chain = p.chain.unwrap();
    let before = g.clone();
    let mut expected = stats(g, id);
    let mut permanent = expected;
    let mut keys: BTreeSet<_> = g
        .card_view(id)
        .keywords
        .iter()
        .map(|k| format!("{k:?}"))
        .collect();
    let mut life = [g.player(A).life, g.player(B).life];
    let mut damage = 0;
    for &(op, x, y) in chain.ops {
        match op {
            "SwapPT" => {
                assert_ne!(expected[0],expected[1]);
                expected.swap(0,1);
                keys.insert("SwitchPt".into());
            }
            "Pump" => {
                expected[0] += x;
                expected[1] += y;
            }
            "PutCounter" => {
                for n in 0..3 {
                    expected[n] += x;
                    permanent[n] += x;
                }
            }
            "player" | "controller" => life[recipient.0 as usize] -= x,
            "hit" => damage += x,
            grant => {
                keys.insert(grant.replace(' ', ""));
            }
        }
    }
    resolve(g);
    assert!(g.stack.is_empty());
    assert_eq!(life, [g.player(A).life, g.player(B).life]);
    assert!(g.battlefield.contains(&id));
    assert_eq!(g.card_view(id).damage, damage);
    assert_eq!(stats(g, id), expected);
    assert_eq!(
        g.card_view(id)
            .keywords
            .iter()
            .map(|k| format!("{k:?}"))
            .collect::<BTreeSet<_>>(),
        keys
    );
    for &other in &before.battlefield {
        if id != other {
            assert_eq!(stats(g, other), stats(&before, other));
            assert_eq!(g.card_view(other).damage, before.card_view(other).damage);
        }
    }
    if chain
        .ops
        .iter()
        .any(|op| !matches!(op.0, "player" | "controller" | "hit"))
    {
        let turn = g.turn;
        if chain.ops.iter().any(|op| op.0=="SkipNextUntap") {
            target_chain::check_skip(g,id,A);
        } else {
            advance(g, |c| c.turn > turn);
        }
        assert_eq!(stats(g, id), permanent);
        assert_eq!(g.card_view(id).keywords, before.card_view(id).keywords);
    }
}

fn enter(db: &mut CardDb, p: &Printing) {
    let mode = p.chain.unwrap().target;
    for seat in [A, B] {
        for card in [BEAR, RIDER, RELIC, "Forest", "Helper Warrior"] {
            if card=="Helper Warrior" && !matches!(mode,"newWarrior"|"newAlly") {continue;}
            let mut g = setup(db, p, seat, card, false);
            play(&mut g, seat, None);
            if card != "Forest" {
                resolve(&mut g);
            }
            let newcomer = *g
                .battlefield
                .iter()
                .rev()
                .find(|&&id| g.obj(id).card.name == card && g.obj(id).controller == seat)
                .unwrap();
            let yes = match mode {
                "newWarrior" => seat == A && card=="Helper Warrior",
                "newAlly" => seat == A && matches!(card, BEAR | RIDER | "Helper Warrior"),
                "arrival" => seat == A && matches!(card, BEAR | RIDER),
                "artifact" => seat == A && matches!(card, RELIC | RIDER),
                "allCreatures" => matches!(card, BEAR | RIDER),
                "ownLand" => seat == A && card == "Forest",
                "land" => card == "Forest",
                _ => unreachable!(),
            };
            let dest = if matches!(mode,"ownLand"|"newWarrior"|"newAlly") {
                find(&g, p.name, A)
            } else {
                newcomer
            };
            result(&mut g, p, dest, if mode == "land" { seat } else { B }, yes);
        }
    }
}

fn conditional_attack(db:&mut CardDb,p:&Printing) {
    let mode=p.chain.unwrap().target;
    for board in [vec![],vec![RELIC],vec![RELIC,RIDER],vec![RITE],vec!["Probe Red"],
                  vec!["Helper Warrior"],vec!["Helper Dinosaur"],vec!["Forest"]] {
        let mut field=vec![p.name,BEAR];
        field.extend(&board);
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
            "players":[{"battlefield":field,"library":["Forest","Forest"]},
                       {"battlefield":[RELIC,RIDER,"Helper Warrior","Helper Dinosaur","Probe Red","Forest"],
                        "library":["Island","Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let yes=match mode {
            "twoArtifacts"=>board.len()==2,
            "powerFour"=>board.contains(&"Probe Red"),
            "warrior"=>board.contains(&"Helper Warrior"),
            "dinosaur"=>board.contains(&"Helper Dinosaur"),
            "noReadyLand"=>!board.contains(&"Forest"),
            "relic"=>board.contains(&RELIC)||board.contains(&RITE),
            _=>unreachable!()
        };
        advance(&mut g, |s| matches!(s.pending(),Decision::DeclareAttackers{..}));
        let source=find(&g,p.name,A);
        for id in [source,find(&g,BEAR,A)] {
            let mut test=g.clone();
            test.submit(A,Action::DeclareAttackers{attackers:vec![(id,Target::Player(B))]}).unwrap();
            result(&mut test,p,source,B,id==source && yes);
        }
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let mode = p.chain.unwrap().target;
    if matches!(mode,"twoArtifacts"|"powerFour"|"warrior"|"dinosaur"|"noReadyLand"|"relic") {
        return conditional_attack(db,p);
    }
    if matches!(
        mode,
        "arrival" | "artifact" | "allCreatures" | "land" | "ownLand" | "newWarrior" | "newAlly"
    ) {
        return enter(db, p);
    }
    for att in [A, B] {
        let def = if att == A { B } else { A };
        let mut base = setup(db, p, att, BEAR, false);
        advance(&mut base, |c| {
            matches!(c.pending(), Decision::DeclareAttackers { .. })
        });
        let src = find(&base, p.name, A);
        let bear = find(&base, BEAR, att);
        let rider = find(&base, RIDER, att);
        let mut sets = vec![vec![bear], vec![rider]];
        if att == A && matches!(mode, "small1" | "small2") {
            sets.push(vec![find(&base, "Probe Enemy", A)]);
            sets.push(vec![find(&base, "Probe Red", A)]);
        }
        if att == A && p.script.lines().nth(2).unwrap().contains("Creature") {
            sets.push(vec![src]);
            if matches!(mode, "solo" | "battalion" | "alone") {
                sets.push(vec![src, bear]);
                sets.push(vec![src, bear, rider]);
            }
        }
        for ids in sets {
            let mut g = base.clone();
            let id = ids[0];
            let yes = match mode {
                "battalion" => id == src && ids.len() >= 3,
                "solo" => id == src && ids.len() == 1,
                "attackSelf" => id == src,
                "alone" => att == A && ids.len() == 1,
                "own" => att == A,
                "other" => att == A && id != src,
                "small1" | "small2" => {
                    att == A
                        && g.card_view(id).power.unwrap() <= if mode == "small1" { 1 } else { 2 }
                }
                "versus" => def == A,
                "every" => true,
                "ground" => def == A && id == bear,
                "air" => def == A && id == rider,
                _ => panic!("{mode}"),
            };
            g.submit(
                att,
                Action::DeclareAttackers {
                    attackers: ids.into_iter().map(|c| (c, Target::Player(def))).collect(),
                },
            )
            .unwrap();
            result(&mut g, p, id, def, yes);
        }
    }
}

// Independent expected sets on a mixed board, including creatures on both sides.
pub(super) const SAMPLES: &[&str] = &[
    "Probe Snow",
    "Probe Enemy",
    "Probe Red",
    "Probe Big",
    "Probe Gate",
    "Module Cost",
    "Module Generic",
];

pub(super) fn example(f: &str) -> Option<&'static str> {
    Some(match f {
        "Creature.Blue,Creature.Red"
        | "Creature.Green,Creature.Blue"
        | "Creature.Blue+withFlying,Creature.Black+withFlying"
        | "Creature.nonColorless" => "Probe Snow",
        "Creature.Red,Creature.Green" | "Creature.Red,Creature.White" | "Permanent.Red" => {
            "Probe Red"
        }
        "Creature.White,Creature.Black"
        | "Creature.Black,Creature.Green"
        | "Permanent.Black"
        | "Spirit,Enchantment" => "Probe Enemy",
        "Creature.Artifact" | "Creature.Artifact,Creature.Black" => RIDER,
        "Creature.powerEQ1+toughnessEQ1" | "Creature.totalPT_LE5" => "Module Generic",
        "Creature.powerGE4,Creature.toughnessGE4"
        | "Creature.nonSnow"
        | "Creature.nonElf"
        | "Creature.nonSpirit"
        | "Creature.nonAngel+nonDemon+nonDevil+nonDragon"
        | "Creature.!Outlaw"
        | "Creature.nonVampire+nonWerewolf+nonZombie"
        | "Land,Creature.nonBlack" => BEAR,
        "Artifact.cmcLE3,Enchantment.cmcLE3" | "Artifact.cmcLE4,Enchantment.cmcLE4" => RELIC,
        "Land.nonBasic" => "Probe Gate",
        "Djinn,Efreet" => GIANT,
        _ => return None,
    })
}

pub(super) fn valid(g: &Game, id: ObjectId, src: ObjectId, f: &str) -> bool {
    use mtg_engine::card::CardType::*;
    let o = g.obj(id);
    let has = |kind| o.def.types.has(kind);
    let n = o.card.name.as_str();
    let color = |c| {
        n == GIANT
            || matches!(
                (n, c),
                ("Probe Red", 'R') | ("Probe Snow", 'U') | ("Probe Enemy", 'B')
            )
            || (id == src
                && CARDS
                    .iter()
                    .find(|p| p.name == n)
                    .unwrap()
                    .script
                    .lines()
                    .nth(1)
                    .unwrap()[9..]
                    .contains(c))
    };
    match f {
        "Creature.Blue,Creature.Red" => has(Creature) && (color('U') || color('R')),
        "Creature.Red,Creature.White" => has(Creature) && (color('R') || color('W')),
        "Creature.Red,Creature.Green" => has(Creature) && (color('R') || color('G')),
        "Creature.White,Creature.Black" => has(Creature) && (color('W') || color('B')),
        "Creature.Green,Creature.Blue" => has(Creature) && (color('G') || color('U')),
        "Creature.Black,Creature.Green" => has(Creature) && (color('B') || color('G')),
        "Creature.Blue+withFlying,Creature.Black+withFlying" => n == "Probe Snow",
        "Creature.nonColorless" => has(Creature) && "WUBRG".chars().any(color),
        "Permanent.Red" => color('R'),
        "Permanent.Black" => color('B'),
        "Spirit,Enchantment" => has(Enchantment) || matches!(n, "Probe Enemy" | GIANT),
        "Creature.Artifact" => has(Creature) && has(Artifact),
        "Creature.Artifact,Creature.Black" => has(Creature) && (has(Artifact) || color('B')),
        "Creature.powerEQ1+toughnessEQ1" => matches!(n, "Module Generic" | "Probe Snow"),
        "Creature.totalPT_LE5" => matches!(n, "Probe Enemy" | "Module Generic" | "Probe Snow"),
        "Creature.powerGE4,Creature.toughnessGE4" => {
            matches!(n, BEAR | RIDER | GIANT | "Probe Red")
        }
        "Creature.nonSnow" => has(Creature) && n != "Probe Snow",
        "Creature.nonElf" => has(Creature) && !matches!(n, "Probe Snow" | GIANT),
        "Creature.nonSpirit" | "Creature.!Outlaw" | "Creature.nonVampire+nonWerewolf+nonZombie" => {
            has(Creature) && !matches!(n, "Probe Enemy" | GIANT)
        }
        "Creature.nonAngel+nonDemon+nonDevil+nonDragon" => {
            has(Creature) && !matches!(n, "Probe Red" | GIANT)
        }
        "Land,Creature.nonBlack" => has(Land) || has(Creature) && !color('B'),
        "Artifact.cmcLE3,Enchantment.cmcLE3" => matches!(n, RELIC | RIDER | RITE),
        "Artifact.cmcLE4,Enchantment.cmcLE4" => matches!(n, RELIC | RIDER | RITE | "Module Cost"),
        "Land.nonBasic" => n == "Probe Gate",
        "Djinn,Efreet" => n == GIANT,
        _ => unreachable!(),
    }
}
