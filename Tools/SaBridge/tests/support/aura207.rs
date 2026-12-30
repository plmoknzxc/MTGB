//! Use host-neutral exile for noncreature and transformed permanents.
//! Shroud and player enchantments require a different removal path.
use super::{resolve, A, B};
use mtg_engine::{card::CardType, scenario, Action, CardDb, Game, Target};
use serde_json::json;

fn has_in_grave(g: &Game, name: &str) -> bool {
    g.player(A)
        .graveyard
        .iter()
        .any(|&id| g.obj(id).card.name == name)
}

pub(super) fn verify(db: &mut CardDb, name: &str) -> bool {
    let player = matches!(
        name,
        "Curse of Clinging Webs"
            | "Curse of Predation"
            | "Curse of Stalked Prey"
            | "Curse of the Restless Dead"
    );
    let artifact = matches!(name, "Curse Artifact" | "Living Artifact");
    let hostile = matches!(name, "Dead Man's Chest" | "Nurgle's Rot");
    let shroud = name == "Favorable Destiny";
    let control = name == "Volition Reins";
    let giant = name == "Giant's Grasp";
    let black = name == "Decomposition";
    let change = matches!(
        name,
        "Imprisoned in the Moon" | "Swift Reconfiguration" | "Minimus Containment"
    );
    if !(player || artifact || hostile || shroud || control || change || giant || black) {
        return false;
    }
    let mut field = vec!["Test Host", "Module Relic", "Test Hidden", "Island"];
    if giant {
        field.push("Hill Giant");
    }
    if black {
        field.push("Walking Corpse");
    }
    for basic in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        field.extend([basic; 4]);
    }
    let removal = if shroud {
        "Module Clear"
    } else {
        "Module Evict"
    };
    let state=serde_json::from_value(json!({"name":name,"players":[
         {"battlefield":field,"hand":[name,removal,"Module Kill"],"library":["Plains","Plains"]},
         {"battlefield":["Test White Host","Test Flyer","Test Shield","Hill Giant","Walking Corpse"],"library":["Island","Island"]}],
         "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    let src = g.player(A).hand[0];
    let own = g.battlefield[0];
    let relic = g.battlefield[1];
    let land = g.battlefield[3];
    let enemy = g.battlefield[field.len()];
    let host = if artifact {
        relic
    } else if giant || black {
        g.battlefield[4]
    } else {
        enemy
    };
    let cast = |t| Action::cast(src, vec![t]);
    let accepts = |id| g.check_action(A, &cast(Target::Object(id))).is_ok();
    assert!(!accepts(g.battlefield[2]), "{name} shroud");
    assert!(!accepts(g.battlefield[field.len() + 2]), "{name} hexproof");
    assert_eq!(
        accepts(own),
        shroud || change || control,
        "{name} allied creature"
    );
    assert_eq!(
        accepts(enemy),
        !artifact && !player && !giant && !black,
        "{name} enemy creature"
    );
    assert_eq!(
        accepts(relic),
        artifact || control || name == "Minimus Containment",
        "{name} artifact"
    );
    assert_eq!(
        accepts(land),
        control || name == "Imprisoned in the Moon",
        "{name} land"
    );
    if giant || black {
        assert!(accepts(host), "{name} matching host");
        assert!(
            !accepts(g.battlefield[field.len() + 3]),
            "{name} opposing Giant"
        );
        assert_eq!(
            accepts(g.battlefield[field.len() + 4]),
            black,
            "{name} opposing Zombie"
        );
    }
    for seat in [A, B] {
        assert_eq!(
            g.check_action(A, &cast(Target::Player(seat))).is_ok(),
            player,
            "{name} player"
        );
    }

    if control {
        std::sync::Arc::make_mut(&mut g.objects[host.0 as usize]).tapped = true;
        g.refresh();
    }
    let target = if player {
        Target::Player(B)
    } else {
        Target::Object(host)
    };
    g.submit(A, cast(target)).unwrap();
    assert_eq!(g.stack[0].targets, vec![vec![target]]);
    if !player {
        // Exiling the proposed host before resolution must put the aura in its owner's graveyard.
        let mut fork = g.clone();
        fork.submit(
            A,
            Action::cast(fork.player(A).hand[1], vec![Target::Object(host)]),
        )
        .unwrap();
        resolve(&mut fork);
        if !fork.stack.is_empty() {
            resolve(&mut fork);
        }
        assert!(!fork.battlefield.contains(&host));
        assert!(has_in_grave(&fork, name), "{name} missing host");
    }
    resolve(&mut g);
    let aura = *g
        .battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == name)
        .expect(name);
    if player {
        assert_eq!(g.curses_on(B), vec![aura]);
        assert!(g.curses_on(A).is_empty());
        g.submit(
            A,
            Action::cast(g.player(A).hand[1], vec![Target::Object(aura)]),
        )
        .unwrap();
        resolve(&mut g);
        assert!(g.curses_on(B).is_empty());
    } else {
        assert_eq!(g.obj(aura).attached_to, Some(host));
        if control {
            assert_eq!(g.obj(host).controller, A);
            assert!(g.obj(host).tapped);
            resolve(&mut g);
            assert!(!g.obj(host).tapped);
            let mut fork = g.clone();
            fork.submit(
                A,
                Action::cast(fork.player(A).hand[1], vec![Target::Object(aura)]),
            )
            .unwrap();
            resolve(&mut fork);
            assert_eq!(fork.obj(host).controller, B);
        }
        if giant {
            let mtg_engine::Decision::PickTargets {
                player, options, ..
            } = g.pending()
            else {
                panic!("expected control trigger")
            };
            assert_eq!(player, A);
            assert!(options.contains(&Target::Object(enemy)));
            assert!(!options.contains(&Target::Object(land)));
            g.submit(
                A,
                Action::PickTargets {
                    targets: vec![Target::Object(enemy)],
                },
            )
            .unwrap();
            resolve(&mut g);
            assert_eq!(g.obj(enemy).controller, A);
        }
        if change {
            assert!(!g.is_creature(host));
            let types = g.chars(host);
            assert_eq!(types.is(CardType::Land), name == "Imprisoned in the Moon");
            assert_eq!(
                types.is(CardType::Artifact),
                name != "Imprisoned in the Moon"
            );
            assert_eq!(
                types.types.has_subtype("Treasure"),
                name == "Minimus Containment"
            );
            assert_eq!(
                types.types.has_subtype("Vehicle"),
                name == "Swift Reconfiguration"
            );
        }
        let targets = if shroud {
            assert_eq!(
                (g.card_view(host).power, g.card_view(host).toughness),
                (Some(3), Some(4))
            );
            assert!(g
                .check_action(
                    A,
                    &Action::cast(g.player(A).hand[1], vec![Target::Object(host)])
                )
                .is_err());
            vec![]
        } else {
            vec![Target::Object(host)]
        };
        g.submit(A, Action::cast(g.player(A).hand[0], targets))
            .unwrap();
        resolve(&mut g);
        assert!(!g.battlefield.contains(&host));
        if giant {
            assert_eq!(g.obj(enemy).controller, B);
        }
        if black {
            assert_eq!(g.player(A).life, 20);
        } // Exile does not trigger "dies".
    }
    assert!(!g.battlefield.contains(&aura));
    assert!(has_in_grave(&g, name), "{name}");
    true
}
