use super::*;

// Spend the last mana on a single legal or illegal recipient. No other producer.
pub fn restriction(p: &Printing) {
    let valid = p
        .script
        .split_once("RestrictValid$ ")
        .unwrap()
        .1
        .split(" |")
        .next()
        .unwrap();
    let mut positive = 0;
    let mut negative = 0;
    for (typ, tag) in [
        ("Artifact", "Artifact"),
        ("Artifact Equipment", "Equipment"),
        ("Creature Dinosaur", "Dinosaur"),
        ("Creature Dwarf", "Dwarf"),
        ("Creature Elemental", "Elemental"),
        ("Creature Human", "Human"),
        ("Planeswalker Chandra", "Chandra"),
        ("Enchantment Saga", "Saga"),
        ("Enchantment", "Enchantment"),
        ("Sorcery", "Sorcery"),
        ("Instant", "Instant"),
    ] {
        let artifact = typ.starts_with("Artifact");
        let creature = typ.starts_with("Creature");

        let mut spell = format!("Name:Recipient\nManaCost:1\nTypes:{typ}");
        if valid == "Spell.Colorless,Activated" && creature {
            spell.push_str("\nColors:red");
        }
        if creature {
            spell.push_str("\nPT:1/1");
        }
        if typ.starts_with("Planeswalker") {
            spell.push_str("\nLoyalty:2");
        }
        if matches!(typ, "Instant" | "Sorcery") {
            spell.push_str("\nA:SP$ GainLife | LifeAmount$ 1");
        }
        spell.push_str("\nA:AB$ GainLife | Cost$ 1 | LifeAmount$ 1");
        let mut db = CardDb::from_texts([p.script, spell.as_str()]);
        let mut fields = vec![p.name];
        let activate = artifact || creature || typ == "Enchantment";
        if activate {
            fields.push("Recipient");
        }
        let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":fields,"hand":["Recipient"]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let source = find(&g, p.name, A);
        let card = g.player(A).hand[0];
        let cast = Action::cast(card, vec![]);
        let can_cast = match valid {
            "Spell.Artifact,Activated"
            | "Spell.Artifact,Activated.Artifact"
            | "Spell.Artifact"
            | "CantCastNonArtifactSpells" => artifact,
            "Spell.Creature" => creature,
            "Spell.Elemental,Spell.Planeswalker.Chandra" => matches!(tag, "Elemental" | "Chandra"),
            "Spell.Dwarf,Spell.Equipment,Spell.Saga" => {
                matches!(tag, "Dwarf" | "Equipment" | "Saga")
            }
            "Spell.Instant,Spell.Sorcery" => matches!(tag, "Instant" | "Sorcery"),
            "Spell.Dinosaur,Activated.Dinosaur" => tag == "Dinosaur",
            "Spell.Elemental,Activated.Elemental" => tag == "Elemental",
            "Activated" | "Activated.Artifact" => false,
            "Spell.Colorless,Activated" => !creature,
            _ => panic!("{valid}"),
        };
        let can_use = match valid {
            "Spell.Artifact,Activated"
            | "Activated"
            | "Spell.Colorless,Activated"
            | "CantCastNonArtifactSpells" => true,
            "Spell.Artifact,Activated.Artifact" | "Activated.Artifact" => artifact,
            "Spell.Elemental,Activated.Elemental" => tag == "Elemental",
            "Spell.Dinosaur,Activated.Dinosaur" => tag == "Dinosaur",
            _ => false,
        };
        let mana = g.legal_mana_actions(A, &|id| id == source);
        assert!(!mana.is_empty());
        for action in mana {
            let mut paid = g.clone();
            paid.submit(A, action).unwrap();
            if matches!(paid.pending(),Decision::Allocate{..}) {
                paid.submit(A,Action::Allocate{amounts:vec![1,1,0,0,0]}).unwrap();
            }
            assert_eq!(paid.check_action(A, &cast).is_ok(), can_cast, "{tag} cast");
            if can_cast {
                positive += 1;
            } else {
                negative += 1;
            }
            if activate {
                let id = find(&paid, "Recipient", A);
                let activation = paid
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }));
                assert_eq!(activation.is_some(), can_use, "{tag} activation");
                if let Some(action) = activation {
                    let mut branch = paid.clone();
                    branch.submit(A, action).unwrap();
                    resolve(&mut branch);
                    assert_eq!(branch.player(A).life, 21);
                    positive += 1;
                } else {
                    negative += 1;
                }
            }
            if can_cast {
                paid.submit(A, cast.clone()).unwrap();
                assert_eq!(paid.stack.len(), 1);
            }
        }
    }
    assert!(positive > 0 && negative > 0);
}
