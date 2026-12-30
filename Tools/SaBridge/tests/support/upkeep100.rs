use super::*;
use mtg_engine::decision::Purpose;

pub(super) fn compare_quality(p: &Printing) {
    for (cost, ty, protected) in match p.name {
        "Enemy of the Guildpact" => vec![
            ("G U", "Creature Bear", true),
            ("G", "Creature Bear", false),
        ],
        "Guardian of the Guildpact" => vec![
            ("G U", "Creature Bear", false),
            ("G", "Creature Bear", true),
        ],
        "Mistmeadow Skulk" => vec![("3", "Creature Bear", true), ("2", "Creature Bear", false)],
        "Kitsune Riftwalker" => vec![
            ("1", "Creature Spirit", true),
            ("1", "Creature Bear", false),
            ("1", "Instant Arcane", true),
            ("1", "Instant", false),
        ],
        "Harbinger of Spring"=>vec![("G","Creature Spirit",false),("G","Creature Bear",true),("G","Instant",false)],
        "Ronom Hulk" => vec![
            ("1", "Snow Creature Bear", true),
            ("1", "Creature Bear", false),
        ],
        _ => unreachable!(),
    } {
        let instant = ty.starts_with("Instant");
        let body = if instant {
            "A:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ 1"
        } else {
            "PT:1/4\nA:AB$ DealDamage | Cost$ T | ValidTgts$ Creature | NumDmg$ 1\nA:AB$ DamageAll | Cost$ T | ValidCards$ Creature | NumDmg$ 1"
        };
        let probe = format!("Name:Probe\nManaCost:{cost}\nTypes:{ty}\n{body}");
        let mut db = CardDb::from_texts([
            p.script,
            &probe,
            "Name:Control\nManaCost:2\nTypes:Creature Bear\nPT:1/3",
            "Name:Forest\nManaCost:no cost\nTypes:Basic Land Forest",
        ]);
        let own = if instant {
            json!({"hand":["Probe"],"battlefield":["Forest","Control"]})
        } else {
            json!({"battlefield":["Probe","Control"]})
        };
        let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[own,{"battlefield":[p.name]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let source = if instant {
            g.player(A).hand[0]
        } else {
            find(&g, "Probe", A)
        };
        let host = find(&g, p.name, B);
        let other = find(&g, "Control", A);
        let actions = g.legal_actions_of_card(A, source);
        let can = |id| {
            actions.iter().any(|a|matches!(a,Action::Cast{choices,..}|Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&t|t==Target::Object(id))))
        };
        assert!(can(other));
        assert_eq!(can(host), !protected, "{} {ty} {cost}", p.name);
        if !instant {
            assert_eq!(g.can_block(source, host), !protected);
            let mut hit = g.clone();
            let all=actions.into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().next().is_none())).unwrap();
            hit.submit(A, all).unwrap();
            resolve(&mut hit);
            assert_eq!(hit.obj(other).damage, 1);
            assert_eq!(hit.obj(host).damage, i32::from(!protected));
        }
    }
}
fn extra(db: &mut CardDb, p: &Printing) {
    let c = p.chain.unwrap();
    let basic = |s| match s {
        "W" => "Plains",
        "B" => "Swamp",
        "R" => "Mountain",
        _ => "Forest",
    };
    for funded in [false, true] {
        let mut field = vec![GIANT, GIANT];
        let mut lands = 0;
        for cost in [
            p.script.lines().nth(1).unwrap()[9..].trim(),
            if funded { c.cost } else { "" },
        ] {
            for sym in cost.split_whitespace() {
                let n = sym.parse().unwrap_or(1);
                lands += n;
                field.extend(vec![basic(sym); n]);
            }
        }
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
            "players":[{"hand":[p.name,GIANT,GIANT,"Island"],"battlefield":field,"graveyard":["Swamp","Island","Mountain"],"library":vec!["Forest";20]},{}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let id = g.player(A).hand[0];
        let is_money = usize::from(c.target != "Exile");
        let actions = g.legal_actions_of_card(A, id);
        assert_eq!(
            actions
                .iter()
                .any(|a| matches!(a,Action::Cast{choices,..} if choices.additional==is_money)),
            funded
        );
        let other = actions
            .iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.additional!=is_money))
            .unwrap();
        let (pool, n) = g.cost_pick_pool(A, other, 0).unwrap();
        assert_eq!(pool.len(), if c.target == "Exile" { 3 } else { 2 });
        assert_eq!(n, if c.target == "Exile" { 2 } else { 1 });
        let selected = pool[pool.len() - n..].to_vec();
        let assign = |picks: Vec<ObjectId>| {
            let mut a = other.clone();
            let Action::Cast { choices, .. } = &mut a else {
                panic!()
            };
            choices.sacrifice.clear();
            choices.cost_picks = vec![picks];
            a
        };
        assert!(g.check_action(A, &assign(vec![id; n])).is_err());
        let cast = if funded {
            actions
                .iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.additional==is_money))
                .unwrap()
                .clone()
        } else {
            assign(selected.clone())
        };
        g.submit(A, cast).unwrap();
        assert_eq!(
            g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count(),
            lands
        );
        if !funded {
            match c.target {
                "Reveal" => assert!(g.player(A).hand.contains(&selected[0])),
                "Sacrifice" => assert!(
                    !g.battlefield.contains(&selected[0]) && g.player(A).graveyard.len() == 4
                ),
                "Exile" => assert_eq!(g.player(A).graveyard.len(), 1),
                _ => unreachable!(),
            }
        } else {
            assert_eq!(g.player(A).graveyard.len(), 3);
            assert_eq!(g.battlefield.len(), lands + 2);
        }
        resolve(&mut g);
        find(&g, p.name, A);
    }
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    if p.chain.unwrap().event == "extra_payment" {
        return extra(db, p);
    }
    let target = p.chain.unwrap().target;
    if target == "Quality" {
        return compare_quality(p);
    }
    if p.name == "Ronom Hulk" {
        compare_quality(p)
    }
    let mut field = vec!["Forest", "Forest", GIANT, GIANT, GIANT];
    for s in p.script.lines().nth(1).unwrap()[9..].split_whitespace() {
        field.extend(vec![
            match s {
                "W" => "Plains",
                "U" => "Island",
                "B" => "Swamp",
                "R" => "Mountain",
                _ => "Forest",
            };
            s.parse().unwrap_or(1)
        ]);
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":[p.name,"Forest","Mountain"],"battlefield":field,"graveyard":vec!["Swamp";9],"library":vec!["Forest";24]},
        {"battlefield":[GIANT,GIANT],"library":vec!["Forest";24]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    play(&mut g, A, None);
    resolve(&mut g);
    let source = find(&g, p.name, A);
    let start_power = stats(&g, source)[0];
    for n in 1..=2 {
        advance(&mut g, |s| s.turn == 4 + 2 * n && s.step == Step::Upkeep);
        if n == 2 && target == "Echo" {
            assert!(g.stack.is_empty() && g.battlefield.contains(&source));
            return;
        }
        assert_eq!(g.stack.len(), 1);
        resolve(&mut g);
        let mut decline = g.clone();
        decline
            .submit(A, Action::PickOptions { picks: vec![1] })
            .unwrap();
        assert!(!decline.battlefield.contains(&source));
        assert!(decline
            .player(A)
            .graveyard
            .iter()
            .any(|&c| decline.obj(c).card.name == p.name));
        let n = n as i32;
        if target == "Cumulative" {
            assert_eq!(
                g.obj(source)
                    .counters
                    .get(&CounterKind::Named("AGE".into())),
                Some(&n)
            );
        }
        let before = g.player(A).life;
        let opp = g.player(B).life;
        let hand = g.player(A).hand.len();
        let grave = g.player(A).graveyard.len();
        g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
        let mut paid = 0;
        while let Decision::PickCards {
            options,
            min,
            max,
            purpose,
            ..
        } = g.pending()
        {
            assert_eq!(min, max);
            assert!(matches!(
                purpose,
                Purpose::Sacrifice | Purpose::Discard | Purpose::CostCounter | Purpose::CostMove
            ));
            let cards: Vec<_> = options
                .into_iter()
                .filter(|&id| id != source)
                .take(min)
                .collect();
            assert_eq!(cards.len(), min);
            g.submit(A, Action::PickCards { cards }).unwrap();
            paid += min as i32;
            assert!(paid <= 6);
        }
        assert!(g.battlefield.contains(&source));
        match p.name {
            "Aboroth" => assert_eq!(stats(&g, source)[0], start_power - n * (n + 1) / 2),
            "Braid of Fire" => assert_eq!(g.player(A).pool.counts()[3] as i32, n),
            "Morinfen" | "Gallowbraid" => assert_eq!(g.player(A).life, before - n),
            "Wall of Shards" => assert_eq!(g.player(B).life, opp + n),
            "Sheltering Ancient" => assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).owner == B)
                    .map(|&id| stats(&g, id)[2])
                    .sum::<i32>(),
                n * (n + 1) / 2
            ),
            "Ronom Hulk" | "Volunteer Reserves" => assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
                n as usize
            ),
            "Jötun Grunt" => assert_eq!(g.player(A).graveyard.len(), grave - 2 * n as usize),
            "Phyrexian Soulgorger" => assert_eq!(g.player(A).graveyard.len(), grave + n as usize),
            "Skizzik Surger" => assert_eq!(g.player(A).graveyard.len(), grave + 2),
            "Deepcavern Imp" | "Rakdos Headliner" => assert_eq!(g.player(A).hand.len(), hand - 1),
            _ => panic!("{}", p.name),
        }
    }
}
