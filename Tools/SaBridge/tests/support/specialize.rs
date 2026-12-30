use super::*;
#[path="viconia.rs"]
mod viconia;
use mtg_engine::card::Keyword as K;
fn drain(g: &mut Game) {
    for _ in 0..24 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let (w, a) = scenario::default_answer(g).unwrap();
        g.submit(w, a).unwrap();
    }
    panic!("specialize resolution");
}
pub(super) fn verify(p: &Printing) {
    if p.name=="Viconia, Nightsinger's Disciple" {return viconia::verify(p);}
    let n = p.name;
    let s = p.script;
    let wilson = n.starts_with("Wilson,");
    for grave in [false, true] {
        if grave && !n.starts_with("Karlach,") {
            continue;
        }
        for (i, land) in ["Plains", "Island", "Swamp", "Mountain", "Forest"]
            .iter()
            .enumerate()
        {
            let expected = SPECIALIZED
                .iter()
                .filter(|f| f.base == n)
                .nth(i)
                .unwrap()
                .name;
            let kill = "Name:Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Creature";
            let basic = format!("Name:{land}\nTypes:Basic Land {land}");
            let mut db = CardDb::from_texts([
                s,
                kill,
                &basic,
                "Name:Fuel\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ Any",
                "Name:Relic\nManaCost:1\nTypes:Artifact",
                "Name:Bear\nManaCost:1 G\nTypes:Creature Bear\nPT:2/2",
                "Name:Ping\nManaCost:R\nTypes:Instant\nA:SP$ GainLife | LifeAmount$ 1",
            ]);
            if let Some(t) = p.token {
                db.add_token_script(t.key, t.script);
            }
            let mut field = vec!["Bear"];
            if !grave {
                field.insert(0, n);
            }
            field.extend(vec!["Fuel"; 7]);
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":field,"hand":if wilson{vec![land,"Kill"]}else{vec![*land]},"graveyard":if grave{vec![n]}else{vec![]},"library":["Ping","Relic","Bear","Fuel","Fuel"]},{"battlefield":["Relic","Bear"],"library":["Bear","Bear"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let id = if grave {
                g.player(A).graveyard[0]
            } else {
                g.battlefield[0]
            };
            let bear = g.battlefield[usize::from(!grave)];
            let relic = g.battlefield[8 + usize::from(!grave)];
            let enemy = *g.battlefield.last().unwrap();
            let a = g.legal_actions_of_card(A, id).remove(0);
            g.submit(A, a).unwrap();
            let mut scry = false;
            for _ in 0..36 {
                if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
                    break;
                }
                let (p, mut a) = scenario::default_answer(&g).unwrap();
                match g.pending() {
                    Decision::PickTargets { options, .. }
                        if options.contains(&Target::Object(relic)) =>
                    {
                        a = Action::PickTargets {
                            targets: vec![Target::Object(relic)],
                        }
                    }
                    Decision::PickOptions { min: 1, max: 1, .. } => {
                        a = Action::PickOptions { picks: vec![0] }
                    }
                    Decision::PickTargets {
                        max: 2, options, ..
                    } => a = Action::PickTargets { targets: options },
                    Decision::Arrange { .. } => scry = true,
                    _ => (),
                }
                g.submit(p, a).unwrap();
            }
            assert!(g.stack.is_empty());
            let face = |f: &Game| {
                f.battlefield
                    .iter()
                    .copied()
                    .find(|&k| f.obj(k).card.name == expected)
            };
            if !wilson {
                if n.starts_with("Jaheira") {
                    assert!(!g.battlefield.contains(&relic));
                    let now = face(&g).unwrap();
                    assert_eq!(g.characteristics(now).power, Some(3));
                    match i {
                        0 => {
                            assert_eq!(g.characteristics(bear).power, Some(3));
                            assert_eq!(g.characteristics(enemy).power, Some(3));
                        }
                        1 => assert!(scry),
                        2 => assert_eq!(g.player(B).life, 17),
                        3 => {
                            let card = g.create_card(
                                A,
                                db.get("Bear").unwrap().clone(),
                                mtg_engine::Zone::Hand,
                            );
                            g.submit(A, Action::cast(card, vec![])).unwrap();
                            drain(&mut g);
                            let buff = *g.battlefield.last().unwrap();
                            assert_eq!(g.characteristics(buff).power, Some(3));
                            assert!(g.characteristics(buff).keywords.contains(&K::Haste));
                        }
                        _ => assert_eq!(g.player(A).life, 24),
                    }
                } else {
                    if i != 2 {
                        let now = face(&g).unwrap();
                        assert_eq!(
                            g.characteristics(now).power,
                            Some(if i == 0 && !grave { 5 } else { 4 })
                        );
                        assert!(g.characteristics(now).keywords.contains(&K::Haste));
                    }
                    match i {
                        0 => {
                            assert!(g.battlefield.iter().any(|&k| g.obj(k).token));
                            assert_eq!(g.characteristics(bear).power, Some(3));
                        }
                        1 => {
                            let card = g.player(A).hand[0];
                            assert_eq!(g.obj(card).card.name, "Ping");
                            assert!(g.legal_actions_of_card(A, card).iter().any(
                                |a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some())
                            ));
                        }
                        2 => {
                            assert_eq!(g.player(B).life, 18);
                            assert_eq!(g.player(A).hand.len(), 2);
                        }
                        3 => assert!(!g.can_block_when_attacking(enemy, bear)),
                        _ => assert_eq!(g.characteristics(bear).power, Some(6)),
                    }
                }
                continue;
            }
            let now = face(&g).unwrap();
            assert_eq!(g.characteristics(now).power, Some([3, 3, 4, 2, 5][i]));
            let kill = *g
                .player(A)
                .hand
                .iter()
                .find(|&&i| g.obj(i).card.name == "Kill")
                .unwrap();
            g.submit(A, Action::cast(kill, vec![Target::Object(id)]))
                .unwrap();
            drain(&mut g);
            let wid = *g
                .player(A)
                .graveyard
                .iter()
                .find(|&&k| g.obj(k).card.name.contains("Wilson"))
                .unwrap();
            let mut acts = g.legal_actions_of_card(A, wid);
            let mut a = acts.remove(0);
            if let Action::Activate { choices, .. } = &mut a {
                choices.targets = vec![vec![Target::Object(bear)]];
            }
            g.submit(A, a).unwrap();
            drain(&mut g);
            let c = g.characteristics(bear);
            match i {
                0 => assert!(c.keywords.contains(&K::Lifelink)),
                1 => assert!(!g.can_block_when_attacking(enemy, bear)),
                2 => assert!(c.keywords.contains(&K::Menace)),
                3 => assert!(c.keywords.contains(&K::DoubleStrike)),
                _ => {
                    assert_eq!(c.power, Some(3));
                    assert!(
                        c.keywords.contains(&K::Reach)
                            && c.keywords.contains(&K::Trample)
                            && c.keywords.iter().any(|k| matches!(k, K::Ward(_)))
                    );
                }
            }
        }
    }
}
