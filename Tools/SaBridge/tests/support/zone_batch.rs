use super::*;

// The expected event and eligible recipients come from the reviewed fixture,
// independently of the engine's parsed filters and target enumeration.
fn inspect(
    mut g: Game,
    p: &Printing,
    src: ObjectId,
    changed: ObjectId,
    who: PlayerId,
    fires: bool,
) {
    let (_, filter) = p.chain.unwrap().target.split_once('/').unwrap();
    if !fires {
        assert!(
            g.stack.is_empty() && !matches!(g.pending(), Decision::PickTargets { .. }),
            "spurious trigger"
        );
        return;
    }
    let mut options = Vec::new();
    for &id in &g.battlefield {
        let own = g.obj(id).controller == A;
        let name = g.obj(id).card.name.as_str();
        let creature = g.is_creature(id);
        let valid = match filter {
            "own" => creature && own,
            "enemy" => creature && !own,
            "other" => creature && id != src,
            "ownOther" => creature && own && id != src,
            "all" => creature,
            "attackers" => id == src || own && (name == BEAR || name == RIDER && g.obj(id).tapped),
            "any" => creature || name == "Module Walker",
            "seats" => name == "Module Walker",
            "pirate" => own && (id == src || name == "Zone Human"),
            "merfolk" => own && (id == src || name == "Zone Merfolk"),
            "self" | "new" | "opponent" => false,
            _ => panic!("{filter}"),
        };
        if valid {
            options.push(Target::Object(id));
        }
    }
    if matches!(filter, "any" | "seats") {
        options.push(Target::Player(A));
    }
    if matches!(filter, "any" | "seats" | "opponent") {
        options.push(Target::Player(B));
    }
    let dest = match filter {
        "self" | "pirate" | "merfolk" => src,
        "new" => changed,
        "enemy" => find(&g, BEAR, B),
        _ => find(&g, BEAR, A),
    };
    let chosen = match filter {
        "self" | "new" => None,
        "any" | "seats" | "opponent" => Some(Target::Player(B)),
        _ => Some(Target::Object(dest)),
    };
    if let Decision::PickTargets {
        player: A,
        options: actual,
        min: 1,
        max: 1,
        ..
    } = g.pending()
    {
        assert_eq!(
            actual.len(),
            options.len(),
            "{filter} {actual:?} vs {options:?}"
        );
        assert!(actual.iter().all(|v| options.contains(v)));
        assert!(g
            .clone()
            .submit(A, Action::PickTargets { targets: vec![] })
            .is_err());
        g.submit(
            A,
            Action::PickTargets {
                targets: vec![chosen.unwrap()],
            },
        )
        .unwrap();
    } else {
        assert_eq!(options, chosen.into_iter().collect::<Vec<_>>());
    }
    assert_eq!(g.stack.len(), 1);
    assert_eq!(g.stack[0].source, src);
    assert!(g.stack[0].targets.iter().flatten().copied().eq(chosen));
    if let Some(Target::Object(id)) = chosen {
        // Removing the only target in response must not redirect the bonus.
        let mut gone = g.clone();
        gone.submit(A, Action::Pass).unwrap();
        let remove = gone.player(B).hand[0];
        assert!(matches!(gone.obj(remove).card.name.as_str(), KILL | "Zone Exile"));
        gone.submit(B, Action::cast(remove, vec![Target::Object(id)]))
            .unwrap();
        resolve(&mut gone);
        assert!(!gone.battlefield.contains(&id));
        let before = gone.clone();
        if !gone.stack.is_empty() {
            resolve(&mut gone);
        }
        assert!(gone.stack.is_empty());
        for &other in &gone.battlefield {
            assert_eq!(stats(&gone, other), stats(&before, other));
            assert_eq!(
                gone.card_view(other).keywords,
                before.card_view(other).keywords
            );
        }
    }
    combat_batch::result(
        &mut g,
        p,
        dest,
        if chosen.is_some() { B } else { who },
        true,
    );
}

fn trigger_test(db: &mut CardDb, p: &Printing, mode: &str) {
    let leave = mode.starts_with("death") || matches!(mode, "leave" | "lostLandOrCreature");
    let events = if leave {
        vec![
            RIDER,
            "Zone Human",
            RELIC,
            "Forest",
            "Module Walker",
            "Zone Merfolk",
        ]
    } else {
        vec![
            RIDER,
            "Zone Human",
            "Zone Merfolk",
            "Zone Legend",
            "Zone Villain",
            RELIC,
            RITE,
            "Module Dual",
            "Probe Snow",
            "Probe Enemy",
            "Probe Red",
            "Module Assassin",
        ]
    };
    for who in [A, B] {
        for &sample in &events {
            let mut field = [vec![p.name, BEAR], vec![BEAR]];
            let idx = who.0 as usize;
            if leave {
                field[idx].push(sample);
            }
            let mut hand = [vec![KILL], vec![KILL]];
            if !leave {
                hand[idx].insert(0, sample);
                match sample {
                    "Probe Snow" => field[idx].push("Island"),
                    "Probe Red" => field[idx].push("Mountain"),
                    "Probe Enemy" => field[idx].push("Swamp"),
                    "Module Assassin" => field[idx].push("Forest"),
                    _ => {}
                }
            }
            if leave {
                hand[0].push("Zone Exile");
                // Do not cause another death when testing loss of a target.
                hand[1][0] = "Zone Exile";
            }
            let state = json!({"name":p.name,"players":[
                {"battlefield":field[0],"hand":hand[0],"library":["Forest","Forest"]},
                {"battlefield":field[1],"hand":hand[1],"library":["Island","Island"]}],
                "start":{"turn":4,"active":if leave{0}else{idx},"phase":"main1"}});
            let mut g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
            let src = find(&g, p.name, A);
            let creature = !matches!(sample, RELIC | RITE | "Forest" | "Module Walker");
            let artifact = matches!(sample, RELIC | RIDER);
            if leave {
                let id = find(&g, sample, who);
                for exile in [false, true] {
                    let mut test = g.clone();
                    let spell = test.player(A).hand[usize::from(exile)];
                    test.submit(A, Action::cast(spell, vec![Target::Object(id)]))
                        .unwrap();
                    resolve(&mut test);
                    let moved = test.obj(id).moved_to.unwrap();
                    assert!(if exile {
                        test.player(who).exile.contains(&moved)
                    } else {
                        test.player(who).graveyard.contains(&moved)
                    });
                    let yes = match mode {
                        "leave" => creature && who == A,
                        "deathLand" => sample == "Forest",
                        "lostLandOrCreature" => who == A && (creature || sample == "Forest"),
                        "deathOwn" => who == A && creature,
                        "deathWalker" => who == A && (creature || sample == "Module Walker"),
                        "deathHuman" => sample == "Zone Human",
                        "deathEnemy" => who == B && creature,
                        "deathAny" | "deathOther" => creature,
                        "deathArtifact" => artifact,
                        _ => panic!("{mode}"),
                    };
                    inspect(test, p, src, id, who, yes && (!exile || mode == "leave"));
                }
                continue;
            }
            play(&mut g, who, None);
            resolve(&mut g);
            let id = find(&g, sample, who);
            let yes = match mode {
                "artifact" => artifact,
                "merfolk" | "kithkin" => sample == "Zone Merfolk",
                "legendOne" => matches!(
                    sample,
                    "Zone Legend" | "Probe Snow" | "Probe Enemy" | "Probe Red" | "Module Assassin"
                ),
                "green" => sample == "Module Assassin",
                "black" => sample == "Probe Enemy",
                "oneOne" => matches!(
                    sample,
                    "Zone Human" | "Module Dual" | "Probe Snow" | "Module Assassin"
                ),
                "enchant" => matches!(sample, RITE | "Module Dual"),
                "creature" => creature,
                "small" => creature && !matches!(sample, "Probe Red" | "Zone Villain"),
                "human" => sample == "Zone Human",
                "villain" => artifact || sample == "Zone Villain",
                "outlaw" => matches!(sample, "Zone Human" | "Module Assassin" | "Probe Enemy"),
                _ => panic!("{mode}"),
            };
            inspect(g, p, src, id, who, yes && who == A);
        }
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let (mode, _) = p.chain.unwrap().target.split_once('/').unwrap();
    if !matches!(mode, "attack" | "battalion") {
        return trigger_test(db, p, mode);
    }
    let mut base = setup(db, p, A, BEAR, false);
    advance(&mut base, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let src = find(&base, p.name, A);
    let other = find(&base, BEAR, A);
    let rider = find(&base, RIDER, A);
    for ids in [vec![other], vec![src, other], vec![src, other, rider]] {
        let mut g = base.clone();
        let fires = ids.contains(&src) && (mode == "attack" || ids.len() == 3);
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: ids.into_iter().map(|id| (id, Target::Player(B))).collect(),
            },
        )
        .unwrap();
        inspect(g, p, src, other, A, fires);
    }
}
