use super::*;
pub(super) fn verify(p: &Printing) {
    let n = p.name;
    let s = p.script;
    let mut db = CardDb::from_texts([
        s,
        "Name:Dino\nManaCost:G\nTypes:Creature Dinosaur\nPT:1/1",
        "Name:Elf\nManaCost:G\nTypes:Creature Elf\nPT:2/3",
        "Name:Prawn\nManaCost:U\nTypes:Creature Homarid\nPT:1/1",
        "Name:Snow-Covered Plains\nTypes:Basic Snow Land Plains",
        "Name:Plains\nTypes:Basic Land Plains",
    ]);
    for snow in [false, true] {
        let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":[n,"Dino","Elf"],"library":["Elf"]},{"battlefield":["Elf","Elf","Prawn",if snow{"Snow-Covered Plains"}else{"Plains"}],"library":["Elf"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let (id, dino, elf, x, y, p) = (
            g.battlefield[0],
            g.battlefield[1],
            g.battlefield[2],
            g.battlefield[3],
            g.battlefield[4],
            g.battlefield[5],
        );
        advance(&mut g, |f| {
            matches!(f.pending(), Decision::DeclareAttackers { .. })
        });
        let mut f = g.clone();
        f.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![id, dino, elf]
                    .into_iter()
                    .map(|a| (a, Target::Player(B)))
                    .collect(),
            },
        )
        .unwrap();
        let Decision::PickCards { options, .. } = f.pending() else {
            panic!("no dinosaur band")
        };
        assert_eq!(options, vec![dino]);
        assert!(f
            .clone()
            .submit(A, Action::PickCards { cards: vec![elf] })
            .is_err());
        f.submit(A, Action::PickCards { cards: vec![dino] })
            .unwrap();
        assert!(!g.can_block_when_attacking(p, id));
        assert_eq!(g.can_block_when_attacking(x, id), !snow);
        if snow {
            continue;
        }
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(id, Target::Player(B))],
            },
        )
        .unwrap();
        advance(&mut g, |f| {
            matches!(f.pending(), Decision::DeclareBlockers { .. })
        });

        g.submit(
            B,
            Action::DeclareBlockers {
                blocks: vec![(x, id), (y, id)],
            },
        )
        .unwrap();
        for _ in 0..22 {
            if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
                break;
            }
            let (w, a) = scenario::default_answer(&g).unwrap();
            g.submit(w, a).unwrap();
        }
        assert_eq!(g.characteristics(id).power, Some(9));
        for blocker in [x, y] {
            assert_eq!(g.characteristics(blocker).power, Some(1));
        }
    }
    let mut db = CardDb::from_texts([s, "Name:Forest\nTypes:Basic Land Forest"]);
    let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":vec!["Forest";8],"hand":[n],"library":vec!["Forest";20]},{"library":vec!["Forest";20]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
        .unwrap();
    resolve(&mut g);
    let id = *g.battlefield.last().unwrap();
    assert!(g.is_creature(id));
    let mut phased = false;
    let mut payments = vec![];
    let mut upkeep = 0;
    for _ in 0..480 {
        if g.is_phased_out(id) {
            phased = true;
        } else if !g.battlefield.contains(&id) {
            break;
        }
        let (w, mut a) = scenario::default_answer(&g).unwrap();
        if let Decision::PickOptions {
            purpose, options, ..
        } = g.pending()
        {
            use mtg_engine::decision::Purpose;
            if purpose == Purpose::TriggerOrder {
                assert!(phased);
                assert_eq!(options.len(), if upkeep == 0 { 3 } else { 2 });
                upkeep += 1;
                phased = false;
            }
            if purpose == Purpose::PayCost {
                let m = &g.pay_question_cost().unwrap().mana;
                payments.push((m.generic, m.colored[4]));
                a = Action::PickOptions { picks: vec![0] };
            }
        }
        g.submit(w, a).unwrap();
    }
    assert_eq!(upkeep, 4);
    payments.sort();
    assert_eq!(payments, [(0, 2), (1, 0), (2, 0), (3, 0)]);
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&i| g.obj(i).card.name == n));
}
