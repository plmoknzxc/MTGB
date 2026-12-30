use super::*;

pub fn verify(db: &mut CardDb, p: &Printing) {
    let kind = p.chain.unwrap().target;
    let variable = kind == "limit_stone_count";
    for others in 0..=if variable { 2 } else { 0 } {
        let mut field = token_mana::lands(&p.script.lines().nth(1).unwrap()[9..]);
        field.extend(vec!["Memnite"; others]);
        field.push("Trial Lever");
        let state=serde_json::from_value(json!({"name":p.name,"players":[
 {"hand":[p.name,"Trial Break","Trial Cog","Trial Aura"],"battlefield":field,"library":vec!["Island";8]},
 {"battlefield":["Memnite"],"library":vec!["Island";8]}],
 "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &state).unwrap();
        cast(&mut g, A, None);
        resolve(&mut g);
        let source = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == p.name)
            .unwrap();
        if kind == "limit_stone_dies" {
            assert!(g.stack.is_empty() && tokens(&g).is_empty());
            cast(&mut g, A, Some(source));
            resolve(&mut g);
        }
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.stack[0].source, source);
        assert!(tokens(&g).is_empty());
        if variable && others == 2 {
            let mut branch = g.clone();
            let helper = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == A && g.obj(id).card.name == "Memnite")
                .unwrap();
            cast(&mut branch, A, Some(helper));
            resolve(&mut branch);
            resolve(&mut branch);
            assert_eq!(tokens(&branch).len(), 1);
        }
        resolve(&mut g);
        let made = tokens(&g);
        assert_eq!(made.len(), if variable { others } else { 1 }, "{}", p.name);
        for &id in &made {
            let o = g.obj(id);
            assert!(o.tapped && o.card.types.has(CardType::Artifact) && !g.is_creature(id));
            assert_eq!((o.owner, o.controller), (A, A));
            assert_eq!(o.card.name, "Powerstone Token");
            assert!(g.legal_mana_actions(A, &|x| x == id).is_empty());
        }
        if made.len() != 1 {
            continue;
        }
        let stone = made[0];
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        until(&mut g, |g| g.active == A && g.step == Step::Main1);
        // Leave only one Powerstone as a source.
        for &id in &g.battlefield.clone() {
            if g.obj(id).controller == A && g.obj(id).card.types.has(CardType::Land) {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            }
        }
        let lever = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == "Trial Lever")
            .unwrap();
        let in_hand = |name: &str| {
            *g.player(A)
                .hand
                .iter()
                .find(|&&id| g.obj(id).card.name == name)
                .unwrap()
        };
        for manual in [true, false] {
            let mut paid = g.clone();
            if manual {
                let mana = paid.legal_mana_actions(A, &|id| id == stone);
                assert_eq!(mana.len(), 1);
                paid.submit(A, mana.into_iter().next().unwrap()).unwrap();
                assert!(paid.stack.is_empty() && paid.obj(stone).tapped);
            }
            let illegal = Action::cast(in_hand("Trial Aura"), vec![]);
            assert!(
                paid.check_action(A, &illegal).is_err(),
                "{} manual={manual}",
                p.name
            );
            assert!(paid.submit(A, illegal).is_err());
            let mut spell = paid.clone();
            spell
                .submit(A, Action::cast(in_hand("Trial Cog"), vec![]))
                .unwrap();
            assert!(spell.obj(stone).tapped);
            resolve(&mut spell);
            assert!(spell
                .battlefield
                .iter()
                .any(|&id| spell.obj(id).card.name == "Trial Cog"));
            let life = paid.player(A).life;
            let action = activate(&paid, lever).unwrap();
            paid.submit(A, action).unwrap();
            resolve(&mut paid);
            assert!(paid.obj(stone).tapped);
            assert_eq!(paid.player(A).life, life + 1);
        }
    }
}
