use super::*;

pub fn check(db: &mut mtg_engine::CardDb, p: &Printing) {
    let rule = p
        .script
        .split_once("Oracle:")
        .unwrap()
        .1
        .split("\\n")
        .next()
        .unwrap();
    let damage = rule
        .split_once(" deals ")
        .unwrap()
        .1
        .split_once(" damage to any target")
        .unwrap()
        .0
        .parse::<i32>()
        .unwrap();
    let gain = rule
        .split_once(" gain ")
        .unwrap()
        .1
        .strip_suffix(" life.")
        .unwrap()
        .parse::<i32>()
        .unwrap();
    for grave in [false, true] {
        let price = if grave {
            p.chain.unwrap().cost
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        let mut field = FIELD.to_vec();
        field.extend(token_mana::lands(price));
        let mut st = json!({"name":p.name,"players":[
            {"battlefield":field,"library":["Island"]},
            {"battlefield":FIELD,"library":["Forest"]}],
            "start":{"active":0,"turn":4,"phase":"main1"}});
        st["players"][0][if grave { "graveyard" } else { "hand" }] = json!([p.name]);
        let g = scenario::build(db, &serde_json::from_value(st).unwrap()).unwrap();
        let source = if grave {
            g.player(A).graveyard[0]
        } else {
            g.player(A).hand[0]
        };
        for target in g
            .battlefield
            .iter()
            .copied()
            .map(Target::Object)
            .chain([Target::Player(A), Target::Player(B)])
        {
            let legal = match target {
                Target::Object(id) => !matches!(
                    g.obj(id).card.name.as_str(),
                    "Test Car"
                        | "Test Sigil"
                        | "Forest"
                        | "Mountain"
                        | "Swamp"
                        | "Plains"
                        | "Island"
                ),
                Target::Player(_) => true,
            };
            let mut trial = g.clone();
            let mut act = Action::cast(source, vec![target]);
            if let Action::Cast { choices, .. } = &mut act {
                choices.flashback = grave;
            }
            assert_eq!(
                trial.submit(A, act).is_ok(),
                legal,
                "{} {target:?} {grave}",
                p.name
            );
            if !legal {
                continue;
            }
            resolve(&mut trial);
            assert!(trial.stack.is_empty());
            for who in [A, B] {
                let plus = if who == A { gain } else { 0 };
                let minus = if target == Target::Player(who) {
                    damage
                } else {
                    0
                };
                assert_eq!(trial.player(who).life, 20 + plus - minus);
            }
            if let Target::Object(id) = target {
                if g.obj(id).card.name == "Teferi, Hero of Dominaria" {
                    let kind = mtg_engine::card::CounterKind::loyalty();
                    assert_eq!(
                        trial.obj(id).counters[&kind],
                        g.obj(id).counters[&kind] - damage
                    );
                } else if g.card_view(id).toughness.unwrap() <= damage {
                    assert!(trial
                        .player(g.obj(id).owner)
                        .graveyard
                        .contains(&trial.obj(id).moved_to.unwrap()));
                } else {
                    assert_eq!(trial.obj(id).damage, damage);
                }
            }
        }
    }
}
