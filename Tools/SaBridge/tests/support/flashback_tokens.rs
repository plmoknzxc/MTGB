use super::*;

fn verify_tokens(t: &mtg_engine::Game, p: &Printing, grave: bool, yard: usize) {
    let n = p.name;
    let a = PlayerId(0);
    let creatures = [0, 1, 1, 2, 2, 2, 2, 2, 3, 4, 5][yard];
    let shocks = usize::from(yard >= 2) + usize::from(yard >= 6);
    let (count, power, toughness, tapped) = match n {
        "Wurmquake" => {
            if grave {
                (1, 10, 10, false)
            } else {
                (1, 6, 6, false)
            }
        }
        "Recursive Recruitment" => {
            let val = 2 + if grave { yard / 3 } else { 0 };
            (2, val, val, false)
        }
        "Grizzly Fate" => (if yard >= 7 { 4 } else { 2 }, 2, 2, false),
        "Wake the Dragon" => (1, 6, 6, false),
        "Retrieve the Esper" => {
            if grave {
                (1, 5, 5, false)
            } else {
                (1, 3, 3, false)
            }
        }
        "Increasing Devotion" => (if grave { 10 } else { 5 }, 1, 1, false),
        "Ghoulcaller's Harvest" => ((creatures + 1) / 2, 2, 2, false),
        "Corpse Cobble" => (1, 3, 3, false),
        "Seize the Storm" => (1, 1 + shocks, 1 + shocks, false),
        "The Final Days" => (if grave { creatures } else { 2 }, 2, 2, true),
        "Firecat Blitz" => (if grave { 3 } else { 13 }, 1, 1, false),
        "Fire Nation Attacks" => (2, 2, 2, false),
        "Otterball Antics" => {
            if grave {
                (1, 2, 2, false)
            } else {
                (1, 1, 1, false)
            }
        }
        "Antiquities on the Loose" => {
            if grave {
                (2, 3, 3, false)
            } else {
                (2, 2, 2, false)
            }
        }
        "Visions of Glory" => (2, 1, 1, false),
        "Rise of the Ants" => (2, 3, 3, false),
        "Spider Spawning" => (creatures, 1, 2, false),
        "Hungry for More" => (1, 3, 1, false),
        "Revenge of the Rats" => (creatures, 1, 1, true),
        _ => panic!(),
    };
    let tokens = t
        .battlefield
        .iter()
        .copied()
        .filter(|&id| t.obj(id).token)
        .collect::<Vec<_>>();
    assert_eq!(tokens.len(), count, "{n} {grave} {yard}");
    assert_eq!(
        t.player(a).life,
        if n == "Rise of the Ants" { 22 } else { 20 }
    );
    for id in tokens {
        let v = t.card_view(id);
        let spec = p.token.unwrap();
        assert_eq!(v.name, &spec.script.lines().next().unwrap()[5..]);
        let mask = t
            .characteristics(id)
            .colors
            .iter()
            .fold(0u8, |m, c| m | 1 << c.index());
        assert_eq!(mask, spec.colors);
        assert_eq!(
            t.obj(id).card.types.has(CardType::Artifact),
            n == "Retrieve the Esper"
        );
        let bonus = if grave {
            match n {
                "Recursive Recruitment" => yard / 3,
                "Retrieve the Esper" => 2,
                "Otterball Antics" | "Antiquities on the Loose" => 1,
                _ => 0,
            }
        } else {
            0
        };
        assert_eq!(
            t.obj(id)
                .counters
                .get(&mtg_engine::card::CounterKind::P1P1)
                .copied()
                .unwrap_or(0),
            bonus as i32
        );
        assert_eq!(
            t.attack_candidates().contains(&id),
            matches!(n, "Firecat Blitz" | "Hungry for More")
        );

        assert_eq!(v.controller, a);
        assert_eq!(v.owner, a);
        assert_eq!(
            (
                v.power.unwrap() as usize,
                v.toughness.unwrap() as usize,
                v.tapped
            ),
            (power, toughness, tapped),
            "{n} {grave} {yard}"
        );
    }
}
pub fn verify(db: &mut mtg_engine::CardDb, p: &Printing) {
    for grave in [false, true] {
        for size in 0..=10 {
            let mut yard = vec![
                "Memnite",
                "Shock",
                "Savannah Lions",
                "Forest",
                "Swamp",
                "Shock",
                "Mountain",
                "Memnite",
                "Ornithopter",
                "Savannah Lions",
            ];
            yard.truncate(size);
            if grave {
                yard.insert(0, p.name);
            }
            let cfg = json!({"name":p.name,"players":[{"hand":if grave{vec![]}else{vec![p.name]},"graveyard":yard,
 "battlefield":["Mountain","Mountain","Mountain","Island","Island","Island","Plains","Plains","Plains","Swamp","Swamp","Swamp","Forest","Forest","Forest","Savannah Lions","Memnite"],
 "library":["Swamp","Memnite","Island"]},{"battlefield":["Savannah Lions"],"graveyard":["Memnite"],"library":["Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}});
            let mut g = scenario::build(db, &serde_json::from_value(cfg).unwrap()).unwrap();
            let id = if grave {
                g.player(A).graveyard[0]
            } else {
                g.player(A).hand[0]
            };
            let x = match p.name {
                "Corpse Cobble" => 2,
                "Firecat Blitz" if grave => 3,
                "Firecat Blitz" => 13,
                _ => 0,
            };
            let action=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.flashback==grave && choices.x==x)).unwrap();
            g.submit(A, action).unwrap();
            assert!(tokens(&g).is_empty());
            resolve(&mut g);
            assert!(g.stack.is_empty());
            verify_tokens(&g, p, grave, size);
        }
    }
}
