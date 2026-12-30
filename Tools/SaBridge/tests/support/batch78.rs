use super::*;

pub fn morph(db: &mut CardDb, p: &Printing) {
    let c = p.chain.unwrap();
    let mut fields = vec!["Forest"; 3];
    for sym in c.cost.split_whitespace() {
        fields.extend(vec![
            match sym {
                "R" => "Mountain",
                "B" => "Swamp",
                "U" => "Island",
                "W" => "Plains",
                _ => "Forest",
            };
            sym.parse().unwrap_or(1)
        ]);
    }
    // A changeling can block the anonymous 2/2, but not a face-up
    // creature protected from its type.
    let protected = c.ops.len()>1;
    let blockers=if protected {vec![GIANT]} else {vec![]};
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":fields,"hand":[p.name],"library":["Island"]},{"battlefield":blockers,"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let card = g.player(A).hand[0];
    for &id in &g.battlefield[3..] {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    let action = g
        .legal_actions_of_card(A, card)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.face_down))
        .unwrap();
    g.submit(A, action).unwrap();
    for &id in &g.battlefield[3..] {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = false;
    }
    assert_eq!(
        g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
        3
    );
    resolve(&mut g);
    let id = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == p.name)
        .unwrap();
    assert_eq!(stats(&g, id), [2, 2, 0]);
    assert!(g.card_view(id).face_down);
    if protected { assert!(g.can_block(find(&g,GIANT,B),id)); }
    assert_eq!(g.mana_value_of(id), 0);
    let open = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    let mut short = g.clone();
    let land = *g
        .battlefield
        .iter()
        .find(|&&l| l != id && !g.obj(l).tapped)
        .unwrap();
    std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
    assert!(short.check_action(A, &open).is_err());
    g.submit(A, open).unwrap();
    assert!(g.stack.is_empty() && !g.card_view(id).face_down);
    if protected { assert!(!g.can_block(find(&g,GIANT,B),id)); }
    assert!(g.battlefield.iter().all(|&s| g.obj(s).controller!=A || s == id || g.obj(s).tapped));
    let (x, y) = g.obj(id).card.pt.unwrap();
    let n = c.ops[0].1;
    assert_eq!(stats(&g, id), [x + n, y + n, n]);
    assert!(g.legal_actions_of_card(A, id).is_empty());
}
use mtg_engine::card::Keyword;

pub fn spend(p: &Printing) {
    for kind in ["Dragon", "Human", "Goblin"] {
        let probe = format!("Name:Recipient\nManaCost:R\nTypes:Creature {kind}\nPT:2/2");
        let mut db = CardDb::from_texts([
            p.script,
            probe.as_str(),
            "Name:Spare\nManaCost:1\nTypes:Artifact",
        ]);
        let g = scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":[p.name],"hand":["Recipient"],"library":["Spare","Spare"]},{"library":["Spare","Spare"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let source = find(&g, p.name, A);
        let mut red = g
            .legal_mana_actions(A, &|s| s == source)
            .into_iter()
            .find_map(|action| {
                let mut branch = g.clone();
                branch.submit(A, action).unwrap();
                (branch.player(A).pool.counts() == [0, 0, 0, 1, 0, 0]).then_some(branch)
            })
            .unwrap();
        play(&mut red, A, None);
        resolve(&mut red);
        let id = find(&red, "Recipient", A);
        let haste = p.name.ends_with("Orb of Dragonkind") && kind == "Dragon";
        let counters =
            i32::from(p.name == "Biophagus" || p.name == "Animal Attendant" && kind != "Human");
        assert_eq!(stats(&red, id), [2 + counters, 2 + counters, counters]);
        assert_eq!(red.has_keyword(id, &Keyword::Haste), haste);
        assert_eq!(red.attack_candidates().contains(&id), haste);
        advance(&mut red, |s| {
            s.turn > 4 && matches!(s.pending(), Decision::Priority { .. })
        });
        assert!(!red.has_keyword(id, &Keyword::Haste));
        assert_eq!(stats(&red, id), [2 + counters, 2 + counters, counters]);
    }
}

pub fn prototype(db: &mut CardDb, p: &Printing) {
    let c = p.chain.unwrap();
    for alt in [false, true] {
        let cost = if alt {
            c.cost
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        let mut fields = Vec::new();
        for sym in cost.split_whitespace() {
            fields.extend(vec![
                match sym {
                    "R" => "Mountain",
                    "B" => "Swamp",
                    _ => "Forest",
                };
                sym.parse().unwrap_or(1)
            ]);
        }
        let value = fields.len();
        if p.script.contains("K:Affinity:Artifact") {
            fields.remove(0);
            fields.push(RIDER);
        }
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":fields,"hand":[p.name],"library":["Island"]},{"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let card = g.player(A).hand[0];
        let action = g
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()==alt))
            .unwrap();
        let mut short = g.clone();
        let land = short.battlefield[0];
        std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
        assert!(short.check_action(A, &action).is_err());
        g.submit(A, action).unwrap();
        resolve(&mut g);
        let id = find(&g, p.name, A);
        assert_eq!(g.mana_value_of(id), value as u32);
        let def = &g.obj(id).def;
        assert_eq!(def.colors.is_empty(), !alt);
        if alt {
            assert_eq!(stats(&g, id), [c.ops[0].1, c.ops[0].2, 0]);
            assert_eq!(def.colors, def.mana_cost.colors());
        }
        for (line, k) in [
            ("Haste", Keyword::Haste),
            ("Trample", Keyword::Trample),
            ("Reach", Keyword::Reach),
            ("Deathtouch", Keyword::Deathtouch),
        ] {
            assert_eq!(
                g.has_keyword(id, &k),
                p.script.contains(&format!("K:{line}"))
            );
        }
    }
}
