use super::*;

fn lands(price: &str) -> Vec<&'static str> {
    let mut v = Vec::new();
    for sym in price
        .split_whitespace()
        .take_while(|x| *x != "T" && !x.contains('<'))
    {
        let unit=if matches!(sym.as_bytes(), [a,b] if b"WUBRG".contains(a) && b"WUBRGP".contains(b)) {&sym[..1]} else {sym};
        let basic = match unit {
            "W" => "Plains",
            "U" => "Island",
            "R" => "Mountain",
            "B" => "Swamp",
            _ => "Forest",
        };
        v.extend(vec![basic; sym.parse().unwrap_or(1)]);
    }
    v
}

fn mana(db: &mut CardDb, p: &Printing, g: &Game, id: ObjectId) {
    let c = p.chain.unwrap();
    let (out, n, life) = c.ops[0];
    let tap = c.cost.split_whitespace().any(|s| s == "T");
    let sac = c.cost.contains("Sac<");
    let fuel = lands(c.cost);
    let sick = tap && p.script.contains("PT:") && !p.script.contains("K:Haste");
    assert_eq!(
        g.legal_mana_actions(A, &|s| s == id).is_empty(),
        sick || !fuel.is_empty()
    );
    let mut game = g.clone();
    advance(&mut game, |s| {
        s.turn > 4 && s.active == A && matches!(s.pending(), Decision::Priority { player: A })
    });
    let fixture = |db: &mut CardDb, count: usize| {
        let mut fields = fuel[..count].to_vec();
        fields.push(p.name);
        scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":fields,"library":["Forest"]},{"library":["Island"]}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap()
    };
    if !fuel.is_empty() {
        let short = fixture(db, fuel.len() - 1);
        assert!(short
            .legal_mana_actions(A, &|s| s == find(&short, p.name, A))
            .is_empty());
        game = fixture(db, fuel.len());
    }
    let source = find(&game, p.name, A);
    let mut expected: Vec<[u32; 6]> = Vec::new();
    for color in if let Some((symbols,_))=p.script.split_once("Produced$ Combo ")
        .and_then(|(_,rest)|rest.split_once(" | ")).filter(|(s,_)|*s!="Any") {
        symbols.split_whitespace().collect()
    } else if out == "Any" {
        vec!["W", "U", "B", "R", "G"]
    } else {
        vec![out]
    } {
        let mut pool = [0; 6];
        for k in color.chars() {
            pool["WUBRGC".find(k).unwrap()] += n as u32;
        }
        expected.push(pool);
    }
    for action in game.legal_mana_actions(A, &|s| s == source) {
        let mut branch = game.clone();
        branch.submit(A, action).unwrap();
        if matches!(branch.pending(),Decision::Allocate{..}) && p.script.contains("Produced$ Combo Any") {
            for i in 0..5 {
                for j in i+1..5 {
                    let mut split=branch.clone();
                    let mut amounts=vec![0;5];
                    amounts[i]=1;
                    amounts[j]=1;
                    split.submit(A,Action::Allocate{amounts}).unwrap();
                    let mut counts=[0;6];
                    counts[i]=1;
                    counts[j]=1;
                    assert_eq!(split.player(A).pool.counts(),counts);
                    assert!(split.obj(source).tapped);
                }
            }
            continue;
        }
        let pool = branch.player(A).pool.counts();
        let found = expected
            .iter()
            .position(|&x| x == pool)
            .expect("unexpected or duplicate output");
        expected.remove(found);
        assert_eq!(branch.player(A).life, game.player(A).life - life);
        assert_eq!(branch.battlefield.contains(&source), !sac);
        assert_eq!(
            branch
                .player(A)
                .graveyard
                .iter()
                .any(|&x| branch.obj(x).card.name == p.name),
            sac
        );
        assert!(branch.stack.is_empty());
        if !sac {
            assert_eq!(branch.obj(source).tapped, tap);
        }
        assert!(branch
            .battlefield
            .iter()
            .filter(|&&s| s != source
                && branch.obj(s).controller == A
                && branch.obj(s).card.name != BEAR)
            .all(|&s| branch.obj(s).tapped || fuel.is_empty()));
        if sac || tap || p.script.contains("ActivationLimit$ 1") {
            assert!(branch.legal_mana_actions(A, &|s| s == source).is_empty());
        }
        if p.script.contains("ActivationLimit$ 1") {
            let turn=branch.turn;
            advance(&mut branch,|s|s.turn>turn && s.active==A && matches!(s.pending(),Decision::Priority{player:A}));
            assert!(!branch.legal_mana_actions(A,&|s|s==source).is_empty());
        }
    }
    assert!(expected.is_empty(), "missing outputs {expected:?}");
}

fn protection(p: &Printing) {
    let chain=p.chain.unwrap();
    for &(kind, _, _) in chain.ops.iter().skip(usize::from(chain.target=="Morph")) {
        for protected in [false, true] {
            let ty = match (protected, kind) {
                (false, "Creature") => "Artifact".to_string(),
                (false, _) => "Creature Bird".to_string(),
                (true, "Artifact" | "Enchantment" | "Land") => format!("{kind} Creature Bird"),
                (true, "Creature") => "Creature Bird".to_string(),
                _ => format!("Creature {kind}"),
            };
            let probe=format!("Name:Emitter\nManaCost:2\nTypes:{ty}\nPT:1/3\nK:Flying\nA:AB$ DealDamage | Cost$ T | ValidTgts$ Creature | NumDmg$ 1\nA:AB$ DamageAll | Cost$ T | ValidCards$ Creature | NumDmg$ 1");
            let mut db = CardDb::from_texts([
                p.script,
                probe.as_str(),
                "Name:Control\nManaCost:2\nTypes:Creature Bird\nPT:1/3",
            ]);
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":["Emitter","Control"]},{"battlefield":[p.name]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let emitter = find(&g, "Emitter", A);
            let host = find(&g, p.name, B);
            let control = find(&g, "Control", A);
            if ty.contains("Creature") {
                assert_eq!(g.can_block(emitter, host), !protected);
            }
            let actions = g.legal_actions_of_card(A, emitter);
            let targeted = |target| {
                actions.iter().any(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&t|t==Target::Object(target))))
            };
            assert!(targeted(control));
            assert_eq!(targeted(host), !protected);
            let wave=actions.into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().next().is_none())).unwrap();
            let mut trial = g.clone();
            trial.submit(A, wave).unwrap();
            resolve(&mut trial);
            assert_eq!(trial.obj(control).damage, 1);
            assert_eq!(
                trial.battlefield.contains(&host),
                protected || g.card_view(host).toughness != Some(1)
            );
            if trial.battlefield.contains(&host) {
                assert_eq!(trial.obj(host).damage, i32::from(!protected));
            }
        }
    }
}

fn maintenance(db: &mut CardDb, p: &Printing) {
    let c = p.chain.unwrap();
    let cumulative = c.target == "Cumulative";
    let mut field = lands(&p.script.lines().nth(1).unwrap()[9..]);
    let price = lands(c.cost);
    field.extend(price.repeat(2));
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":field,"hand":[p.name],"library":vec!["Forest";24]},{"library":vec!["Island";24]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    play(&mut g, A, None);
    resolve(&mut g);
    let id = find(&g, p.name, A);
    for n in 1..=2 {
        advance(&mut g, |s| s.turn == 4 + 2 * n && s.step == Step::Upkeep);
        if !cumulative && n == 2 {
            assert!(g.stack.is_empty() && g.battlefield.contains(&id));
            break;
        }
        assert_eq!(g.stack.len(), 1);
        resolve(&mut g);
        assert!(matches!(g.pending(),Decision::PickOptions{player:A,source:Some(s),..} if s==id));
        if cumulative {
            assert_eq!(
                g.obj(id).counters.get(&CounterKind::Named("AGE".into())),
                Some(&(n as i32))
            );
        }
        let mut decline = g.clone();
        decline
            .submit(A, Action::PickOptions { picks: vec![1] })
            .unwrap();
        assert!(!decline.battlefield.contains(&id));
        assert_eq!(
            decline.obj(decline.player(A).graveyard[0]).card.name,
            p.name
        );
        assert!(decline.battlefield.iter().all(|&i| !decline.obj(i).tapped));
        g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
        assert!(g.battlefield.contains(&id));
        assert_eq!(
            g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count(),
            price.len() * n as usize
        );
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let c = p.chain.unwrap();
    let blood = c.target == "Bloodthirst";
    let choice = p.script.contains("\nK:Riot\n") || c.target=="Unleash";
    let fabricate = c.target=="Fabricate";
    for i in 0..=usize::from(choice || blood || fabricate) {
        let mut fields = lands(&p.script.lines().nth(1).unwrap()[9..]);
        let mut hand = vec![p.name];
        if blood && i == 1 {
            fields.push("Mountain");
            hand.insert(0, "Shock");
        }
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":fields,"hand":hand,"library":vec!["Forest";24]},{"battlefield":[BEAR],"hand":[KILL],"library":vec!["Island";24]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        if blood && i == 1 {
            let shock = g.player(A).hand[0];
            g.submit(A, Action::cast(shock, vec![Target::Player(B)]))
                .unwrap();
            resolve(&mut g);
            assert_eq!(g.player(B).life, 18);
        }
        let card = g.player(A).hand[0];
        if let Some(&id) = g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).controller == A && !g.obj(id).tapped)
        {
            let mut poor = g.clone();
            std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
            assert!(poor.check_action(A, &Action::cast(card, vec![])).is_err());
        }
        play(&mut g, A, None);
        assert_eq!(g.stack.len(), 1);
        resolve(&mut g);
        if fabricate {
            super::batch83::fabricate(&mut g,p,i);
        }
        if choice {
            assert!(matches!(
                g.pending(),
                Decision::PickOptions { min: 1, max: 1, .. }
            ));
            g.submit(A, Action::PickOptions { picks: vec![i] }).unwrap();
        }
        assert!(matches!(g.pending(), Decision::Priority { player: A }) && g.stack.is_empty());
        let id = find(&g, p.name, A);
        if let Some(pt) = p.script.lines().find_map(|l| l.strip_prefix("PT:")) {
            let (a, b) = pt.split_once('/').unwrap();
            let n = if c.target=="Transfer" && choice {
                c.ops[0].1+i32::from(i==0)
            } else if matches!(c.target,"EntryPlus"|"EntryMinus"|"Transfer"|"Sunburst") ||
                c.target=="Adamant" && p.script.contains("Adamant$ Any") ||
                blood && i == 1 || (choice || fabricate) && i == 0 {
                c.ops[0].1
            } else {
                0
            };
            assert_eq!(
                stats(&g, id),
                [
                    a.parse::<i32>().unwrap() + n,
                    b.parse::<i32>().unwrap() + n,
                    n.max(0)
                ]
            );
        }
        if c.target == "Unleash" {
            assert_eq!(g.can_block(id, find(&g, BEAR, B)), i == 1);
        }
        if c.target == "Riot" {
            assert_eq!(g.attack_candidates().contains(&id), i == 1);
        }
        if c.target == "ManaModes" {
            super::batch83::modes(db,p,&g,id);
        }
        if c.target == "Mana" {
            mana(db, p, &g, id);
            if p.script.contains("RestrictValid$") {
                super::batch79::restriction(p);
            }
            if p.script.contains("AddsKeywords$") || p.script.contains("AddsCounters$") {
                super::batch78::spend(p);
            }
        }
        if c.target == "Prototype" {
            super::batch78::prototype(db, p);
        }
        if c.target == "Morph" {
            super::batch78::morph(db, p);
        }
        if p.script.contains("Colors:red") {
            assert_eq!(g.obj(id).def.colors, vec![mtg_engine::mana::Color::R]);
        }
        if matches!(c.target, "Echo" | "Cumulative") {
            maintenance(db, p);
        }
        if matches!(c.target, "Afterlife" | "Soulshift" | "Extort") {
            super::batch85::verify(db, p);
        }
        if c.target == "Protection" || c.target=="Morph" && c.ops.len()>1 {
            protection(p);
        }
        if p.script.contains("K:Indestructible") {
            g.submit(A, Action::Pass).unwrap();
            play(&mut g, B, Some(id));
            resolve(&mut g);
            assert!(g.battlefield.contains(&id));
        }
    }
}
