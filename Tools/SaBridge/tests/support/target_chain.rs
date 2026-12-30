use super::*;
use mtg_engine::card::CardType;

fn check_counter(g: &Game, id: ObjectId, n: i32) {
    let kind = if n > 0 {
        CounterKind::P1P1
    } else {
        CounterKind::M1M1
    };
    assert_eq!(g.obj(id).counters.get(&kind), Some(&n.abs()));
}

pub(super) fn resolve_chosen(g: &mut Game, p: &Printing, dest: ObjectId) {
    let original = g.clone();
    resolve(g);
    if p.script.contains("OptionalDecider$ You") {
        assert!(
            matches!(
                g.pending(),
                Decision::PickOptions {
                    player: A,
                    purpose: mtg_engine::decision::Purpose::Optional,
                    ..
                }
            ),
            "{:?}",
            g.pending()
        );
        let mut decline = g.clone();
        decline
            .submit(A, Action::PickOptions { picks: vec![1] })
            .unwrap();
        assert!(decline.stack.is_empty());
        assert_eq!(decline.battlefield, original.battlefield);
        assert_eq!(decline.player(A).hand, original.player(A).hand);
        assert_eq!(decline.player(A).graveyard, original.player(A).graveyard);
        assert_eq!(decline.obj(dest).tapped, original.obj(dest).tapped);
        assert_eq!(stats(&decline, dest), stats(&original, dest));
        g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
    }
}

fn verify_player(mut g: Game, p: &Printing) {
    let before = g.clone();
    let (op, n, _) = p.chain.unwrap().ops[0];
    resolve(&mut g);
    if p.script.contains("OptionalDecider$ You") {
        assert!(matches!(g.pending(), Decision::PickOptions { player:A,
            purpose:mtg_engine::decision::Purpose::Optional, .. }));
        let mut decline = g.clone();
        decline.submit(A, Action::PickOptions { picks:vec![1] }).unwrap();
        for seat in [A,B] {
            assert_eq!(decline.player(seat).life,before.player(seat).life);
            assert_eq!(decline.player(seat).hand,before.player(seat).hand);
        }
        g.submit(A, Action::PickOptions { picks:vec![0] }).unwrap();
    }
    let mut life = 0;
    let mut hand = 0;
    let mut library = 0;
    match op {
        "TargetDiscard" => {
            let Decision::PickCards {
                player: B,
                options,
                min,
                max,
                purpose: mtg_engine::decision::Purpose::Discard,
                ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!((min, max), (n as usize, n as usize));
            assert_eq!(options.len(), before.player(B).hand.len());
            assert!(options.iter().all(|c| before.player(B).hand.contains(c)));
            let cards = options[..min].to_vec();
            g.submit(
                B,
                Action::PickCards {
                    cards: cards.clone(),
                },
            )
            .unwrap();
            assert!(cards
                .iter()
                .all(|&c| g.player(B).graveyard.contains(&g.obj(c).moved_to.unwrap())));
            hand = -n;
        }
        "TargetDraw" => {
            hand = n;
            library = -n;
        }
        "HandDamage" => {
            assert!(!before.player(B).hand.is_empty());
            life = -(before.player(B).hand.len() as i32);
        }
        "TargetMill" => library = -n,
        "TargetGainLife" => life = n,
        "TargetLoseLife" | "DealDamage" => life = -n,
        _ => panic!("unverified player effect {op}"),
    }
    assert!(g.stack.is_empty());
    assert_eq!(g.player(B).life, before.player(B).life + life);
    assert_eq!(
        g.player(B).hand.len() as i32,
        before.player(B).hand.len() as i32 + hand
    );
    assert_eq!(
        g.player(B).library.len() as i32,
        before.player(B).library.len() as i32 + library
    );
    assert_eq!(g.player(B).graveyard.len() as i32, -hand - library);
    let extra: i32 = p
        .chain
        .unwrap()
        .ops
        .iter()
        .skip(1)
        .map(|&(op, x, _)| {
            assert!(matches!(op, "Draw" | "GainLife"));
            if op == "Draw" { x } else { 0 }
        })
        .sum();
    assert_eq!(
        g.player(A).hand.len(),
        before.player(A).hand.len() + extra as usize
    );
    let gain: i32 = p.chain.unwrap().ops.iter().skip(1)
        .filter(|o| o.0 == "GainLife").map(|o| o.1).sum();
    assert_eq!(g.player(A).life, before.player(A).life + gain);
}

pub(super) fn verify_permanent(mut g: Game, p: &Printing) {
    let spec = p.chain.unwrap();
    let before = g.clone();
    let card = g.player(A).hand[0];
    let land = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == A && g.obj(id).def.types.has(CardType::Land))
        .unwrap();
    let mut poor = g.clone();
    std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
    assert!(poor.check_action(A, &Action::cast(card, vec![])).is_err());
    play(&mut g, A, None);
    resolve(&mut g);
    assert!(g.stack.is_empty());
    let source = find(&g, p.name, A);
    if spec.event == "mana_source" {
        if g.is_creature(source) {
            assert!(g.legal_mana_actions(A, &|s| s == source).is_empty());
            let turn = g.turn;
            advance(&mut g, |c| {
                c.turn > turn
                    && c.active == A
                    && matches!(c.pending(), Decision::Priority { player: A })
            });
        }
        let mut expected = if spec.target == "Any" {
            "WUBRG"
        } else {
            spec.target
        }
        .chars()
        .collect::<Vec<_>>();
        for action in g.legal_mana_actions(A, &|s| s == source) {
            let mut branch = g.clone();
            branch.submit(A, action).unwrap();
            assert!(branch.obj(source).tapped && branch.stack.is_empty());
            assert!(branch.legal_mana_actions(A, &|s| s == source).is_empty());
            let units = branch.player(A).pool.counts();
            assert_eq!(units.iter().sum::<u32>(), 1);
            let color = "WUBRGC"
                .chars()
                .nth(units.iter().position(|&n| n == 1).unwrap())
                .unwrap();
            expected.remove(expected.iter().position(|&c| c == color).unwrap());
        }
        assert!(expected.is_empty());
        return;
    }
    let (scope, tribe) = spec.target.split_once(':').unwrap();
    let mut removed = g.clone();
    removed.submit(A, Action::Pass).unwrap();
    play(&mut removed, B, Some(source));
    resolve(&mut removed);
    assert!(!removed.battlefield.contains(&source));
    let mut hits = 0;
    for &id in &g.battlefield {
        let obj = g.obj(id);
        if !g.is_creature(id) {
            continue;
        }
        let is_source = id == source;
        let (mut power, mut tough) = obj.card.pt.unwrap();
        let mut keys: std::collections::BTreeSet<_> = if is_source {
            p.script
                .lines()
                .filter_map(|s| s.strip_prefix("K:"))
                .map(|k| k.replace(' ', ""))
                .collect()
        } else {
            let base = before.card_view(id);
            let lost = removed.card_view(id);
            assert_eq!(
                (lost.power, lost.toughness, lost.keywords),
                (base.power, base.toughness, base.keywords.clone())
            );
            base.keywords.iter().map(|k| format!("{k:?}")).collect()
        };
        let matches = tribe.is_empty()
            || obj.card.name == "Universal Automaton"
            || is_source
                && p.script
                    .lines()
                    .nth(2)
                    .unwrap()
                    .split_whitespace()
                    .any(|t| t == tribe);
        if matches
            && (scope.starts_with("all") || obj.controller == A)
            && !(scope.ends_with("_other") && is_source)
        {
            hits += 1;
            for &(op, x, y) in spec.ops {
                if op == "Boost" {
                    power += x;
                    tough += y;
                } else {
                    keys.insert(op.replace(' ', ""));
                }
            }
        }
        let v = g.card_view(id);
        assert_eq!(
            (v.power, v.toughness),
            (Some(power), Some(tough)),
            "{}",
            obj.card.name
        );
        assert_eq!(
            v.keywords
                .iter()
                .map(|k| format!("{k:?}"))
                .collect::<std::collections::BTreeSet<_>>(),
            keys,
            "{}",
            obj.card.name
        );
    }
    assert!(hits > 0);
}

pub(super) fn check_skip(g:&mut Game, id:ObjectId, seat:PlayerId) {
    assert!(g.obj(id).tapped);
    for skipped in [true,false] {
        let turn = g.turn;
        advance(g, |c| c.turn>turn && c.active==seat && c.step==Step::Main1);
        assert_eq!(g.obj(id).tapped,skipped);
    }
}

fn check_growth(g:&Game,id:ObjectId,op:&str,x:i32) {
    for remove in [false,true] {
        let mut branch=g.clone();
        advance(&mut branch, |c| c.turn>g.turn && c.active==A && c.step==Step::Main1);
        if remove {
            std::sync::Arc::make_mut(&mut branch.objects[id.0 as usize]).counters.remove(&CounterKind::P1P1);
        }
        let act=branch.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
        branch.submit(A,act).unwrap();
        resolve(&mut branch);
        if remove && op=="Monstrosity" {
            assert!(!branch.obj(id).counters.contains_key(&CounterKind::P1P1));
        } else {
            check_counter(&branch,id,x);
        }
    }
}

fn check_declarations(g: &Game, id: ObjectId, rule: &str) {
    let attacker = if rule == "CantBlock" { find(g, BEAR, A) } else { id };
    let mut branch = g.clone();
    advance(&mut branch, |s| matches!(s.pending(), Decision::DeclareAttackers { .. }));
    let mut attackers = vec![(attacker, Target::Player(B))];
    if matches!(rule,"Walk"|"NoWalk") {
        // A second attacker keeps the blocker prompt open even when landwalk applies.
        attackers.push((find(g,RIDER,A),Target::Player(B)));
    }
    let attack = branch.submit(A, Action::DeclareAttackers { attackers });
    if matches!(rule, "CantAttackKw" | "CantAttackOrBlock") {
        assert!(attack.is_err());
        return;
    }
    attack.unwrap();
    advance(&mut branch, |s| matches!(s.pending(), Decision::DeclareBlockers { .. }));
    let legal = |ids: &[ObjectId]| branch.clone().submit(B, Action::DeclareBlockers {
        blocks: ids.iter().map(|&blocker| (blocker, attacker)).collect(),
    }).is_ok();
    let bear = find(g, BEAR, B);
    let rider = find(g, RIDER, B);
    match rule {
        "CantBlock" => {
            assert_eq!(bear,id);
            assert!(!legal(&[bear]) && legal(&[rider]));
        }
        "Lure" | "MustBeBlocked" => {
            assert!(!legal(&[]));
            assert_eq!(legal(&[bear]),rule=="MustBeBlocked");
            assert!(legal(&[bear,rider,find(g,GIANT,B)]));
        }
        "Walk" => assert!(!legal(&[bear]) && legal(&[])),
        "NoWalk" => assert!(legal(&[bear])),
        _ => unreachable!(),
    }
}

fn check_walk(g:&Game,id:ObjectId,land:&str)->String {
    for matching in [true,false] {
        let mut branch=g.clone();
        if !matching {
            branch.battlefield.retain(|&x|g.obj(x).controller!=B || g.obj(x).card.name!=land);
        }
        assert_eq!(branch.can_block(find(g,BEAR,B),id),!matching);
        check_declarations(&branch,id,if matching {"Walk"} else {"NoWalk"});
    }
    format!("Landwalk({land:?})")
}

fn verify_group(mut g: Game, p: &Printing) {
    let chain = p.chain.unwrap();
    let before = g.clone();
    let source = g.stack[0].source;
    if matches!(chain.ops[0].0, "Bounce" | "Top") {
        let mut gone = g.clone();
        gone.submit(A, Action::Pass).unwrap();
        play(&mut gone, B, Some(source));
        resolve(&mut gone);
        assert!(
            gone.player(A)
                .graveyard
                .contains(&gone.obj(source).moved_to.unwrap()),
            "removal did not put source into graveyard"
        );
        resolve(&mut gone);
        assert!(gone
            .player(A)
            .graveyard
            .contains(&gone.obj(source).moved_to.unwrap()));
        resolve(&mut g);
        let moved = g.obj(source).moved_to.unwrap();
        if chain.ops[0].0 == "Bounce" {
            assert!(g.player(A).hand.contains(&moved));
        } else {
            assert_eq!(g.player(A).library.last(), Some(&moved));
        }
        assert!(!g.battlefield.contains(&source));
        return;
    }
    resolve(&mut g);
    assert!(g.stack.is_empty());
    let mut hits = 0;
    let turn = g.turn;
    let mut end = g.clone();
    advance(&mut end, |v| v.turn > turn);
    for &id in &before.battlefield {
        let v = before.card_view(id);
        let applies = before.obj(id).def.types.has(CardType::Creature)
            && match chain.target {
                "Group:Creature" => true,
                "Group:Creature.YouCtrl" => v.controller == A,
                "Group:Creature.Other+YouCtrl" => v.controller == A && id != source,
                "Group:Creature.OppCtrl" => v.controller == B,
                "Self" => id == source,
                _ => panic!(),
            };
        let mut power = v.power;
        let mut tough = v.toughness;
        let mut lasting = 0;
        let mut keywords: std::collections::BTreeSet<_> =
            v.keywords.iter().map(|k| format!("{k:?}")).collect();
        if applies {
            hits += 1;
            for &(op, x, y) in chain.ops {
                match op {
                    "SwapPT" => {
                        assert_ne!(power,tough);
                        std::mem::swap(&mut power,&mut tough);
                        keywords.insert("SwitchPt".into());
                    }
                    "Adapt" | "Monstrosity" => {
                        power = power.map(|a| a+x);
                        tough = tough.map(|a| a+x);
                        lasting = x;
                        check_counter(&g,id,x);
                        check_growth(&g,id,op,x);
                    }
                    walk if walk.starts_with("Walk:") => {
                        keywords.insert(check_walk(&g,id,&walk[5..]));
                    }
                    "Pump" | "PutCounter" => {
                        power = power.map(|a| a + x);
                        tough = tough.map(|a| a + y);
                        if op == "PutCounter" {
                            lasting = x;
                            check_counter(&g, id, x);
                        }
                    }
                    grant => {
                        keywords.insert(grant.replace(' ', ""));
                    }
                }
            }
        }
        let after = g.card_view(id);
        assert_eq!((after.power, after.toughness), (power, tough));
        assert_eq!(
            after
                .keywords
                .iter()
                .map(|k| format!("{k:?}"))
                .collect::<std::collections::BTreeSet<_>>(),
            keywords
        );
        let expired = end.card_view(id);
        assert_eq!(
            (expired.power, expired.toughness, expired.keywords),
            (
                v.power.map(|x| x + lasting),
                v.toughness.map(|x| x + lasting),
                v.keywords
            )
        );
    }
    assert!(hits > 0);
}

pub(super) fn restricted(filter: &str) -> bool {
    !filter.is_empty()
        && !filter.contains(',')
        && !filter.contains(':')
        && !filter.ends_with(".YouOwn")
        && !matches!(
            filter.split(['.', '+']).next().unwrap(),
            "Artifact"
                | "Enchantment"
                | "Permanent"
                | "Land"
                | "Any"
                | "Player"
                | "Opponent"
                | "Self"
        )
}

fn restricted_creature(g: &Game, id: ObjectId, source: ObjectId, filter: &str) -> bool {
    let obj = g.obj(id);
    if !obj.def.types.has(CardType::Creature) {
        return false;
    }
    let script = if id == source {
        printing_script(g, id)
    } else {
        ""
    };
    let color = |color: char| {
        obj.card.name == GIANT
            || script
                .lines()
                .nth(1)
                .is_some_and(|s| s[9..].contains(color))
    };
    let power = g.card_view(id).power.unwrap();
    let flying = obj.card.name == RIDER || script.lines().any(|s| s == "K:Flying");
    filter.split(['.', '+']).all(|test| match test {
        "Creature" => true,
        "YouCtrl" => obj.controller == A,
        "OppCtrl" => obj.controller == B,
        "Other" => id != source,
        "nonBlack" => !color('B'),
        "nonArtifact" => !obj.def.types.has(CardType::Artifact),
        "Green" => color('G'),
        "White" => color('W'),
        "Blue" => color('U'),
        "Red" => color('R'),
        "Black" => color('B'),
        "withFlying" => flying,
        "withoutFlying" => !flying,
        t if t.starts_with("powerGE") => power >= t[7..].parse().unwrap(),
        t if t.starts_with("powerLE") => power <= t[7..].parse().unwrap(),
        tribe => {
            obj.card.name == GIANT
                || script
                    .lines()
                    .nth(2)
                    .is_some_and(|s| s.split_whitespace().any(|x| x == tribe))
        }
    })
}
fn printing_script(g: &Game, id: ObjectId) -> &'static str {
    CARDS
        .iter()
        .find(|p| p.name == g.obj(id).card.name)
        .unwrap()
        .script
}
pub(super) fn combat_filter(filter: &str) -> bool {
    matches!(filter, "Creature.attacking" | "Creature.blocking" | "Creature.attacking,Creature.blocking"
        | "Creature.tapped" | "Creature.tapped+OppCtrl" | "Creature.tapped+nonBlack" | "Creature.wasDealtDamageThisTurn"
        | "Creature.OppCtrl+wasDealtDamageThisTurn" | "Creature.dealtDamageThisTurn"
        | "Creature.attacking+powerLE2,Creature.blocking+powerLE2"
        | "Creature.attacking+powerLE3,Creature.blocking+powerLE3" | "Creature.attacking+powerLE3"
        | "Creature.blocked" | "Creature.YouCtrl+blocking,Creature.YouCtrl+blocked"
        | "Creature.blockedThisTurn" | "Creature.attacking+withoutFlying" | "Creature.attacking+withFlying"
        | "Creature.blockingSource" | "Creature.Green+blockingSource")
}

// An idle creature on each side must not match. Derive the expected set from
// the scripted declarations, independently of the engine's filter evaluator.
fn combat_candidates(g: &Game, filter: &str) -> Vec<Target> {
    let attacker = Target::Object(find(g, "Window Fighter", A));
    let blocker = Target::Object(find(g, "Window Fighter", B));
    match filter {
        "Creature.attacking" | "Creature.attacking+powerLE3" | "Creature.attacking+withoutFlying"
        | "Creature.blocked" | "Creature.YouCtrl+blocking,Creature.YouCtrl+blocked" => vec![attacker],
        "Creature.attacking+withFlying" => vec![Target::Object(find(g,RIDER,A))],
        "Creature.blockingSource" | "Creature.blockedThisTurn" => vec![blocker],
        "Creature.Green+blockingSource" => vec![Target::Object(find(g,"Window Green",B))],
        "Creature.dealtDamageThisTurn" => vec![attacker],
        "Creature.attacking+powerLE2,Creature.blocking+powerLE2"
        | "Creature.attacking+powerLE3,Creature.blocking+powerLE3" => vec![attacker, blocker],
        "Creature.attacking,Creature.blocking" | "Creature.wasDealtDamageThisTurn" =>
            vec![attacker, blocker],
        "Creature.blocking" | "Creature.tapped" | "Creature.tapped+OppCtrl" | "Creature.tapped+nonBlack"
        | "Creature.OppCtrl+wasDealtDamageThisTurn" => vec![blocker],
        _ => unreachable!(),
    }
}

fn prepare_combat(g: &mut Game, p: &Printing) -> ObjectId {
    let filter = p.chain.unwrap().target;
    let by_source = filter.ends_with("blockingSource");
    let flying = filter == "Creature.attacking+withFlying";
    let attacker = find(g, if by_source {p.name} else if flying {RIDER} else {"Window Fighter"}, A);
    let blocker = find(g, match filter {
        "Creature.Green+blockingSource" => "Window Green",
        "Creature.dealtDamageThisTurn" => BEAR, // 0/9 took damage but dealt none
        _ if flying => RIDER,
        _ => "Window Fighter",
    }, B);
    if filter.contains(".tapped") {
        std::sync::Arc::make_mut(&mut g.objects[blocker.0 as usize]).tapped = true;
        if filter == "Creature.tapped+nonBlack" {
            let black = find(g,"Probe Enemy",B);
            std::sync::Arc::make_mut(&mut g.objects[black.0 as usize]).tapped = true;
        }
    } else {
        advance(g, |s| matches!(s.pending(), Decision::DeclareAttackers { .. }));
        let mut attackers = vec![(attacker, Target::Player(B))];
        let mut blocks = vec![(blocker, attacker)];
        if by_source || filter.contains("powerLE") || filter.ends_with("Flying") {
            // A second attacking creature (and its blocker) must not leak into the choices.
            let decoy = if by_source || flying {"Window Fighter"} else if filter.contains("powerLE") {GIANT} else {RIDER};
            let extra = find(g,decoy,A);
            attackers.push((extra,Target::Player(B)));
            if by_source || filter.contains("powerLE") {
                blocks.push((find(g,if by_source {BEAR} else {GIANT},B), extra));
            }
        } else if filter.ends_with("blocked") {
            attackers.push((find(g,BEAR,A),Target::Player(B)));
        }
        g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
        advance(g, |s| matches!(s.pending(), Decision::DeclareBlockers { .. }));
        g.submit(B, Action::DeclareBlockers { blocks }).unwrap();
        if filter=="Creature.dealtDamageThisTurn" || filter=="Creature.blockedThisTurn" {
            advance(g, |s| s.step == Step::Main2);
            assert_eq!(g.obj(blocker).damage,1);
        } else if filter.contains("wasDealtDamage") {
            advance(g, |s| s.step == Step::Main2);
            assert_eq!((g.obj(attacker).damage, g.obj(blocker).damage), (1, 1));
        }
    }
    let Target::Object(dest) = *combat_candidates(g, filter).last().unwrap() else { unreachable!() };
    dest
}

fn candidates(g: &Game, filter: &str, source: ObjectId) -> Vec<Target> {
    if let Some(f)=filter.strip_prefix("Yard:") {return yard_wave::candidates(g,f,source);}
    if combat_filter(filter) { return combat_candidates(g, filter); }
    use CardType::*;
    match filter {
        "Player" => return vec![Target::Player(A), Target::Player(B)],
        "Opponent" => return vec![Target::Player(B)],
        "Self" => return Vec::new(),
        f if f.starts_with("Group:") || f.starts_with("Seats:") => return Vec::new(),
        _ => {}
    }
    if filter.ends_with(".YouOwn") {
        return g
            .player(A)
            .graveyard
            .iter()
            .copied()
            .filter(|&id| {
                let has = |kind| g.obj(id).def.types.has(kind);
                match filter {
                    "Card.YouOwn" => true,
                    "Artifact.YouOwn" => has(Artifact),
                    "Creature.YouOwn" => has(Creature),
                    "Enchantment.YouOwn" => has(Enchantment),
                    "Land.YouOwn" => has(Land),
                    "Instant.YouOwn" => has(Instant),
                    "Sorcery.YouOwn" => has(Sorcery),
                    "Permanent.YouOwn" => !has(Instant) && !has(Sorcery),
                    "Instant.YouOwn,Sorcery.YouOwn" => has(Instant) || has(Sorcery),
                    "Artifact.YouOwn,Enchantment.YouOwn" => has(Artifact) || has(Enchantment),
                    "Artifact.YouOwn,Creature.YouOwn" => has(Artifact) || has(Creature),
                    _ => panic!("unverified graveyard filter {filter}"),
                }
            })
            .map(Target::Object)
            .collect();
    }
    g.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let obj = g.obj(id);
            let has = |ty| obj.def.types.has(ty);
            match filter {
                f if combat_batch::example(f).is_some() => combat_batch::valid(g,id,source,f),
                "Creature.Elf,Creature.Soldier" => obj.card.name==GIANT || id==source,
                "Artifact.YouCtrl,Creature.YouCtrl,Land.YouCtrl" =>
                    obj.controller==A && (has(Artifact)||has(Creature)||has(Land)),
                "Island.OppCtrl,Swamp.OppCtrl" => obj.controller==B && matches!(obj.card.name.as_str(),"Island"|"Swamp"),
                "Creature.withDefender" => obj.card.name=="Sample Wall",
                "Equipment" => obj.card.name=="Sample Sword",
                "Creature.withHorsemanship" => obj.card.name==RIDER,
                "Creature.!attacking+!blocking" => has(Creature),
                "Creature" => has(Creature),
                "Creature.cmcLE3" | "Creature.cmcLE3,Planeswalker.cmcLE3" =>
                    has(Creature) && !matches!(obj.card.name.as_str(), GIANT | "Window Four")
                    || filter.contains("Planeswalker") && obj.card.name=="Module Walker",
                "Any" => has(Creature),
                "Player,Planeswalker" | "Opponent,Planeswalker" => has(Planeswalker),
                "Creature,Planeswalker" => has(Creature) || has(Planeswalker),
                "Artifact.Other" => id != source && has(Artifact),
                "Artifact.nonCreature" => has(Artifact) && !has(Creature),
                "Creature.Other+YouCtrl" | "Creature.YouCtrl+Other" => {
                    has(Creature) && id != source && obj.controller == A
                }
                "Creature,Artifact" | "Artifact,Creature" => has(Artifact) || has(Creature),
                "Creature.YouCtrl" => has(Creature) && obj.controller == A,
                "Creature.OppCtrl" => has(Creature) && obj.controller == B,
                "Creature.Other" => has(Creature) && id != source,
                "Land" => has(Land),
                "Permanent" => true,
                "Permanent.nonLand" => !has(Land),
                "Permanent.Other" => id != source,
                "Permanent.YouCtrl" => obj.controller == A,
                "Permanent.nonLand+OppCtrl" => !has(Land) && obj.controller == B,
                "Creature,Land" => has(Creature) || has(Land),
                "Artifact,Land" => has(Artifact) || has(Land),
                "Artifact,Creature,Land" => has(Artifact) || has(Creature) || has(Land),
                "Artifact,Creature,Enchantment" => {
                    has(Artifact) || has(Creature) || has(Enchantment)
                }
                f if restricted(f) => restricted_creature(g, id, source, f),
                "Artifact" => has(Artifact),
                "Enchantment" => has(Enchantment),
                "Artifact,Enchantment" => has(Artifact) || has(Enchantment),
                _ => panic!("unverified target filter {filter}"),
            }
        })
        .map(Target::Object)
        .chain(
            [Target::Player(A), Target::Player(B)]
                .into_iter()
                .filter(|t| {
                    matches!(filter, "Any" | "Player,Planeswalker")
                        || filter == "Opponent,Planeswalker" && *t == Target::Player(B)
                }),
        )
        .collect()
}

// Leave a second payment available so resource exhaustion cannot masquerade as a limit.
pub(super) fn check_limit(db:&mut CardDb,p:&Printing) {
    let max=if p.name=="Sewer Rats" {3} else {1};
    let mut field=vec![p.name,BEAR,RIDER,BEAR,RIDER];
    field.extend(["Forest";9]);
    field.extend(["Swamp";5]);
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
        "players":[{"battlefield":field,"hand":[BEAR,RIDER,BEAR],"library":["Forest","Island"]},
                   {"library":["Island","Island"]}],
        "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let source=find(&g,p.name,A);
    let action=|s:&Game| s.legal_actions_of_card(A,source).into_iter()
        .find(|a|matches!(a,Action::Activate{index:0,..}));
    for _ in 0..max {
        let use_it=action(&g).expect("below the limit");
        g.submit(A,use_it).unwrap();
        resolve(&mut g);
    }
    assert!(action(&g).is_none(),"repeated use");
    advance(&mut g,|s|s.active==B && s.step==Step::Upkeep && matches!(s.pending(),Decision::Priority{player:A}));
    let next=action(&g).expect("available again on opponent turn");
    g.submit(A,next).unwrap();
    resolve(&mut g);
}

fn activate(g: &mut Game, p: &Printing, target: Option<Target>) {
    let source = find(g, p.name, A);
    let chain = p.chain.unwrap();
    let expected = if chain.target=="Permanent.YouOwn" && chain.ops[0].0=="Destroy" {
        g.battlefield.iter().copied().filter(|&x|g.obj(x).owner==A).map(Target::Object).collect()
    } else {
        candidates(g,chain.target,source)
    };
    let mut seen = Vec::new();
    let mut chosen = None;
    for action in g.legal_actions_of_card(A, source) {
        let Action::Activate {
            index: 0, choices, ..
        } = &action
        else {
            continue;
        };
        let targets = choices
            .targets
            .iter()
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(targets.len(), usize::from(target.is_some()));
        assert!(targets.iter().all(|v| expected.contains(v)));
        seen.extend(targets.iter().copied());
        if targets.first().copied() == target {
            chosen = Some(action);
        }
    }
    assert!(expected.iter().all(|t| seen.contains(t)));
    let mut choice = chosen.unwrap();
    if chain.target=="Creature.!attacking+!blocking" {
        let mut battle=g.clone();
        let attacker=find(g,BEAR,A);
        let blocker=find(g,BEAR,B);
        advance(&mut battle,|s| matches!(s.pending(),Decision::DeclareAttackers{..}));
        battle.submit(A,Action::DeclareAttackers{attackers:vec![(attacker,Target::Player(B))]}).unwrap();
        advance(&mut battle,|s| matches!(s.pending(),Decision::DeclareBlockers{..}));
        battle.submit(B,Action::DeclareBlockers{blocks:vec![(blocker,attacker)]}).unwrap();
        advance(&mut battle,|s| matches!(s.pending(),Decision::Priority{player:A}));
        for &id in &[attacker,blocker,find(g,RIDER,A),find(g,RIDER,B)] {
            let mut try_target=choice.clone();
            if let Action::Activate{choices,..}=&mut try_target {
                choices.targets[0][0]=Target::Object(id);
            }
            assert_eq!(battle.clone().submit(A,try_target).is_ok(), id!=attacker && id!=blocker);
        }
    }
    if p.script.contains("ActivationPhases$ Upkeep->BeginCombat") {
        let mut test = g.clone();
        for (active, step, allowed) in [(A,Step::BeginCombat,true),(A,Step::Main2,false),(B,Step::Main1,false)] {
            advance(&mut test, |s| s.active == active && s.step == step &&
                matches!(s.pending(),Decision::Priority{player:A}));
            assert_eq!(test.clone().submit(A,choice.clone()).is_ok(),allowed);
            assert_eq!(test.legal_actions_of_card(A,source).iter().any(|a| matches!(a,Action::Activate{..})),allowed);
        }
    }
    if p.script.contains("IsPresent$ Creature.withFlying+YouCtrl") {
        let mut off=g.clone();
        off.battlefield.retain(|&id| id!=find(g,RIDER,A));
        assert!(off.legal_actions_of_card(A,source).iter().all(|a| !matches!(a,Action::Activate{..})));
        assert!(off.submit(A,choice.clone()).is_err());
    }
    if p.script.contains("SorcerySpeed$ True") {
        let mut off = g.clone();
        advance(&mut off, |s| {
            s.active == B && matches!(s.pending(), Decision::Priority { player: A })
        });
        assert!(off.check_action(A, &choice).is_err());
        assert!(!off
            .legal_actions_of_card(A, source)
            .iter()
            .any(|a| matches!(a, Action::Activate { .. })));
    }
    let raw = p
        .script
        .split_once(" | Cost$ ")
        .unwrap()
        .1
        .split(" | ")
        .next()
        .unwrap();
    let life = g.player(A).life;
    let payment = if raw.contains("LifeTotalHalfUp") { (life+1)/2 } else { raw
        .split_once("PayLife<")
        .map(|(_, s)| s.trim_end_matches('>').parse::<i32>().unwrap())
        .unwrap_or(0) };
    let has_mana = raw
        .split_whitespace()
        .next()
        .is_some_and(|s| s != "T" && !s.contains('<'));
    let mut paid = Vec::new();
    let tap_other=raw.contains("tapXType<");
    if tap_other || raw.contains("Discard<") && !raw.contains("/Random") || raw.contains("Sac<") && !raw.contains("Sac<1/CARDNAME") {
        let (pool, n) = g.cost_pick_pool(A, &choice, 0).unwrap();
        let required = raw.split_once('<').unwrap().1.split('/').next().unwrap().parse::<usize>().unwrap();
        assert_eq!(n, required);
        if raw.contains("Discard<") {
            for &id in &g.player(A).hand {
                let types=&g.obj(id).def.types;
                let yes=if raw.contains("/Artifact>") {types.has(CardType::Artifact)}
                    else if raw.contains("/Creature>") {types.has(CardType::Creature)}
                    else if raw.contains("/Land>") {types.has(CardType::Land)}
                    else {assert!(raw.contains("/Card>"));true};
                assert_eq!(pool.contains(&id),yes);
            }
            assert!(pool.iter().all(|id|g.player(A).hand.contains(id)));
            paid.push(*pool.last().unwrap());
        } else {
            let kind = raw
                .split_once('/')
                .unwrap()
                .1
                .split(['/', '>'])
                .next()
                .unwrap();
            for &id in &g.battlefield {
                let o = g.obj(id);
                let has = |t| o.def.types.has(t);
                let eligible = match kind {
                    "Artifact" => has(CardType::Artifact),
                    "Land" => has(CardType::Land),
                    "Creature" => has(CardType::Creature) && (!tap_other || !o.tapped),
                    "Goblin" | "Human" | "Dwarf" | "Elemental" | "Beast.untapped" => {
                        let tribe = kind.split('.').next().unwrap();
                        o.card.name == GIANT || o.card.name == format!("Payment {tribe}") ||
                        o.card.name == "Zone Human" && tribe == "Human" ||
                        id == source && p.script.lines().nth(2).unwrap().split_whitespace().any(|x|x==tribe)
                    }
                    "Forest" | "Swamp" => o.card.name == kind,
                    "Enchantment" => has(CardType::Enchantment),
                    "Artifact.untapped" => has(CardType::Artifact) && !o.tapped,
                    "Artifact.Other" => has(CardType::Artifact) && id!=source,
                    "Artifact.Other,Creature.Other" | "Creature.Other,Artifact.Other" |
                    "Creature.Other;Artifact.Other" => id!=source && (has(CardType::Artifact)||has(CardType::Creature)),
                    "Artifact;Creature.Other" => has(CardType::Artifact)||id!=source && has(CardType::Creature),
                    "Creature.Other;Enchantment" => has(CardType::Enchantment)||id!=source && has(CardType::Creature),
                    "Creature.Other" => has(CardType::Creature) && id != source,
                    "Artifact;Creature" => has(CardType::Artifact) || has(CardType::Creature),
                    "Permanent" => true,
                    "Permanent.nonLand" => !has(CardType::Land),
                    _ => panic!("{kind}"),
                };
                assert_eq!(pool.contains(&id), eligible && o.controller == A);
            }
            paid.extend(pool.iter().rev().copied().filter(|&id| id != source && Some(Target::Object(id)) != target).take(n));
            if paid.len() < n && tap_other && pool.contains(&source) {
                paid.push(source);
            }
            assert_eq!(paid.len(),n);
        };
        let Action::Activate { choices, .. } = &mut choice else {
            unreachable!()
        };
        choices.sacrifice.clear();
        choices.discard.clear();
        choices.cost_picks = vec![paid.clone()];
        if n>1 {
            for invalid in [paid[1..].to_vec(), vec![paid[0]; n]] {
                let mut short = choice.clone();
                if let Action::Activate { choices, .. } = &mut short { choices.cost_picks=vec![invalid]; }
                assert!(g.clone().submit(A,short).is_err(), "short or repeated payment");
            }
        }
        if tap_other {
            let pick=paid[0];
            let mut used=g.clone();
            std::sync::Arc::make_mut(&mut used.objects[pick.0 as usize]).tapped=true;
            assert!(!used.cost_pick_pool(A,&choice,0).unwrap().0.contains(&pick));
            assert!(used.submit(A,choice.clone()).is_err());
        }
    }
    for &id in &g.battlefield {
        if has_mana && g.obj(id).controller == A && g.obj(id).def.types.has(CardType::Land) {
            let mut poor = g.clone();
            std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
            if raw.contains("Sac<2/Land") || raw.contains("Sac<1/Swamp") || raw.contains("Sac<1/Forest") {
                for &land in &g.battlefield {
                    if g.obj(land).def.types.has(CardType::Land) && g.obj(land).controller==A {
                        std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
                    }
                }
            }
            assert!(poor.check_action(A, &choice).is_err(), "one mana short");
        }
    }
    let tap = chain.cost.contains("{T}");
    let mut tapped = g.clone();
    std::sync::Arc::make_mut(&mut tapped.objects[source.0 as usize]).tapped = true;
    let taps_source = tap || tap_other && paid.contains(&source);
    let was_tapped = g.obj(source).tapped;
    assert_eq!(tapped.check_action(A, &choice).is_err(), taps_source);
    if chain.cost.contains("{Q}") {
        assert!(was_tapped);
        let mut ready=g.clone();
        std::sync::Arc::make_mut(&mut ready.objects[source.0 as usize]).tapped=false;
        assert!(ready.submit(A,choice.clone()).is_err());
    }
    if raw.contains("/Random") {
        assert!(g.cost_pick_pool(A,&choice,0).is_none());
        let mut short=g.clone();
        short.players[0].hand.truncate(usize::from(raw.contains("<2/Random")));
        assert!(short.submit(A,choice.clone()).is_err());
    }
    g.submit(A, choice).unwrap();
    assert_eq!(g.player(A).life, life - payment);
    for id in paid {
        if tap_other {
            assert!(g.battlefield.contains(&id) && g.obj(id).tapped);
        } else {
            assert!(g.player(A).graveyard.contains(&g.obj(id).moved_to.unwrap()));
            assert!(!g.battlefield.contains(&id) && !g.player(A).hand.contains(&id));
        }
    }
    if p.script.contains("Sac<1/CARDNAME") {
        assert!(!g.battlefield.contains(&source));
        assert!(g
            .player(A)
            .graveyard
            .contains(&g.obj(source).moved_to.unwrap()));
    } else {
        assert_eq!(g.obj(source).tapped, !chain.cost.contains("{Q}") && (was_tapped || taps_source));
    }
}

// The replacement follows the affected object through the turn. It must
// neither mark a bystander nor apply after cleanup.
fn check_exile_window(g: &Game, dest: ObjectId) {
    assert!(g.battlefield.contains(&dest));
    for (victim, next_turn, exiled) in [(dest,false,true),(find(g,RIDER,B),false,false),(dest,true,false)] {
        let mut branch=g.clone();
        advance(&mut branch,|s| s.turn==g.turn+u32::from(next_turn)
            && matches!(s.pending(),Decision::Priority {player:B}));
        play(&mut branch,B,Some(victim));
        resolve(&mut branch);
        let moved=branch.obj(victim).moved_to.unwrap();
        assert_eq!(branch.player(B).exile.contains(&moved),exiled);
        assert_eq!(branch.player(B).graveyard.contains(&moved),!exiled);
    }
}

pub(super) fn verify(mut g: Game, p: &Printing) {
    let chain = p.chain.unwrap();
    let death = chain.event == "target_death";
    let entry = death || chain.event == "target_enter";
    let card = g.player(A).hand[0];
    if chain.event == "bloodrush" {
        let actions = g.legal_actions_of_card(A,card);
        assert!(actions.iter().all(|a| !matches!(a,Action::Activate{..})));
        let mut creature = g.clone();
        creature.submit(A,Action::cast(card,vec![])).unwrap();
        resolve(&mut creature);
        let id = find(&creature,p.name,A);
        assert!(!creature.legal_actions_of_card(A,id).iter().any(|a| matches!(a,Action::Activate{..})));
    }
    let dest = match chain.target {
        f if combat_batch::example(f).is_some() => find(&g,combat_batch::example(f).unwrap(),B),
        f if combat_filter(f) => prepare_combat(&mut g, p),
        "Permanent.YouOwn" if chain.event=="target_activate" => find(&g,BEAR,A),
        "Island.OppCtrl,Swamp.OppCtrl" => find(&g,"Swamp",B),
        "Creature.withDefender" => find(&g,"Sample Wall",B),
        "Creature.withHorsemanship" => find(&g,RIDER,B),
        "Equipment" => find(&g,"Sample Sword",B),
        "Creature" if matches!(chain.ops[0].0,"ManaTough"|"PowerCounters"|"ColorBoost"|"SelfDamage") => find(&g,GIANT,B),
        filter if filter.starts_with("Yard:") => {
            let choices=candidates(&g,filter,card);
            assert!(choices.len()>=2);
            let Target::Object(id)=choices[choices.len()-1] else {unreachable!()};
            id
        }
        filter if filter.ends_with(".YouOwn") => {
            let choices = candidates(&g, filter, card);
            assert!(choices.len() >= 2);
            let Target::Object(id) = choices[choices.len() - 1] else {
                unreachable!()
            };
            id
        }
        "Creature.Elf,Creature.Soldier" => find(&g,GIANT,A),
        "Artifact.YouCtrl,Creature.YouCtrl,Land.YouCtrl" => find(&g,BEAR,A),
        "Creature" if matches!(chain.ops[0].0,"SwapPT"|"ScalePower"|"ScaleBoth") => find(&g,"Window Green",B),
        "Creature" if chain.ops.iter().any(|o| o.0.starts_with("Walk:") ||
            matches!(o.0,"Lure"|"MustBeBlocked"|"CantAttackKw"|"CantAttackOrBlock")) => find(&g, BEAR, A),
        "Creature.Elf"|"Dwarf.Creature" if chain.ops[0].0.starts_with("Walk:") => find(&g, GIANT, A),
        "Creature.cmcLE3" | "Creature.cmcLE3,Planeswalker.cmcLE3" => find(&g,"Window Three",B),
        "Land" => find(&g, "Island", B),
        "Artifact"
        | "Artifact,Enchantment"
        | "Artifact,Land"
        | "Artifact.Other"
        | "Artifact.nonCreature" => find(&g, RELIC, B),
        "Creature.withFlying" => find(&g, RIDER, B),
        "Permanent.YouCtrl" => find(&g, BEAR, A),
        f if restricted(f)
            && !matches!(
                f,
                "Creature"
                    | "Creature.Other"
                    | "Creature.YouCtrl"
                    | "Creature.Other+YouCtrl"
                    | "Creature.YouCtrl+Other"
                    | "Creature.OppCtrl"
            ) =>
        {
            let side = if f.contains("YouCtrl") { A } else { B };
            let id = find(&g, GIANT, side);
            if restricted_creature(&g, id, card, f) {
                id
            } else {
                find(&g, BEAR, side)
            }
        }
        "Enchantment" => find(&g, RITE, B),
        "Creature.YouCtrl" | "Creature.Other+YouCtrl" | "Creature.YouCtrl+Other" => {
            find(&g, BEAR, A)
        }
        _ => find(&g, BEAR, B),
    };
    let target = match chain.target {
        "Self" => None,
        f if f.starts_with("Group:") || f.starts_with("Seats:") => None,
        "Player" | "Opponent" | "Any" | "Player,Planeswalker" | "Opponent,Planeswalker" => {
            Some(Target::Player(B))
        }
        _ => Some(Target::Object(dest)),
    };
    let untap = chain.ops.iter().any(|o| matches!(o.0,"Untap"|"SkipNextUntap"));
    if !combat_filter(chain.target) {
        std::sync::Arc::make_mut(&mut g.objects[dest.0 as usize]).tapped = untap;
    }
    if chain.event=="target_activate" {
        let source=find(&g,p.name,A);
        let available = |s:&Game| s.legal_actions_of_card(A,source).iter().any(|a|matches!(a,Action::Activate{..}));
        if chain.cost.contains("{Q}") {
            assert!(!available(&g));
            std::sync::Arc::make_mut(&mut g.objects[source.0 as usize]).tapped=true;
        }
        if p.script.contains("ActivationPhases$ Upkeep |") && p.script.contains("PlayerTurn$ True") {
            assert!(!available(&g));
            for seat in [B,A] {
                advance(&mut g, |s| s.active==seat && s.step==Step::Upkeep && matches!(s.pending(),Decision::Priority{player:A}));
                assert_eq!(available(&g),seat==A);
            }
        }
        if p.script.contains("LifeTotalHalfUp") {
            let mut odd=g.clone();
            odd.players[0].life=15;
            activate(&mut odd,p,target);
            assert_eq!(odd.player(A).life,7);
        }
    }
    let payment_start = p.script.contains("/Random").then(||g.clone());
    let before = g.card_view(dest);
    if chain.ops[0].0=="HandDamage" {
        for count in [0,4] {
            let mut variant=g.clone();
            let mut library=std::mem::take(&mut variant.players[1].library);
            library.append(&mut variant.players[1].hand);
            for _ in 0..count {
                let id=library.pop().unwrap();
                std::sync::Arc::make_mut(&mut variant.objects[id.0 as usize]).zone=mtg_engine::Zone::Hand;
                variant.players[1].hand.push(id);
            }
            for id in &library {
                std::sync::Arc::make_mut(&mut variant.objects[id.0 as usize]).zone=mtg_engine::Zone::Library;
            }
            variant.players[1].library=library;
            variant.submit(A,Action::cast(card,vec![Target::Player(B)])).unwrap();
            resolve(&mut variant);
            assert_eq!(variant.player(B).life,g.player(B).life-count);
        }
    }
    if chain.target=="Creature.cmcLE3,Planeswalker.cmcLE3" {
        let mut walker=g.clone();
        let id=find(&walker,"Module Walker",B);
        walker.submit(A,Action::cast(card,vec![Target::Object(id)])).unwrap();
        resolve(&mut walker);
        assert!(walker.player(B).graveyard.contains(&walker.obj(id).moved_to.unwrap()));
    }
    if chain.target.ends_with(",Planeswalker") {
        let mut walker = g.clone();
        let id = find(&g, "Module Walker", B);
        let loyalty = |v: &Game| v.obj(id).counters[&CounterKind::loyalty()];
        let amount = loyalty(&walker);
        if chain.event == "target_activate" {
            activate(&mut walker, p, Some(Target::Object(id)));
        } else {
            assert!(!entry);
            walker
                .submit(A, Action::cast(card, vec![Target::Object(id)]))
                .unwrap();
        }
        resolve(&mut walker);
        assert_eq!(loyalty(&walker), amount - chain.ops[0].1);
        assert_eq!(walker.player(B).life, g.player(B).life);
    }
    if chain.event == "bloodrush" {
        let choices = g.legal_actions_of_card(A,card);
        let mut use_it = None;
        for action in choices {
            if let Action::Activate { choices, .. } = &action {
                assert!(choices.targets.iter().flatten().copied().eq(target));
                use_it = Some(action);
            }
        }
        let action = use_it.unwrap();
        let mut short = g.clone();
        let mana = p.script.split_once("Cost$ ").unwrap().1.split(" Discard").next().unwrap()
            .split_whitespace().map(|s|s.parse::<usize>().unwrap_or(1)).sum::<usize>();
        let mut available = 0;
        for &id in &g.battlefield {
            if g.obj(id).controller==A && g.obj(id).def.types.has(CardType::Land) {
                available += 1;
                if available >= mana {
                    std::sync::Arc::make_mut(&mut short.objects[id.0 as usize]).tapped = true;
                }
            }
        }
        assert!(short.submit(A,action.clone()).is_err());
        g.submit(A,action).unwrap();
        assert!(g.player(A).graveyard.contains(&g.obj(card).moved_to.unwrap()));
        assert!(!g.player(A).hand.contains(&card));
    } else if chain.event == "target_activate" {
        activate(&mut g, p, target);
    } else {
        let cast = Action::cast(
            card,
            if entry {
                vec![]
            } else {
                target.into_iter().collect()
            },
        );
        let mut poor = g.clone();
        let land = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).controller == A && g.obj(id).def.types.has(CardType::Land))
            .unwrap();
        std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
        assert!(poor.check_action(A, &cast).is_err(), "one mana short");
        if payment_start.is_some() {
            let mut short=g.clone();
            short.players[0].hand.truncate(1);
            assert!(short.submit(A,cast.clone()).is_err());
        }
        if entry {
            g.submit(A, cast).unwrap();
            resolve(&mut g);
            let source = find(&g, p.name, A);
            if death {
                assert!(g.stack.is_empty());
                let leave = |s: &mut Game, spell: &str| {
                    let action = *s.player(A).hand.iter().find(|&&id| s.obj(id).card.name == spell).unwrap();
                    s.submit(A, Action::cast(action, vec![Target::Object(source)])).unwrap();
                    resolve(s);
                    assert!(!s.battlefield.contains(&source));
                };
                let mut exiled = g.clone();
                leave(&mut exiled, "Window Fade");
                assert!(exiled.stack.is_empty() && matches!(exiled.pending(), Decision::Priority {..}));
                assert!(exiled.player(A).exile.contains(&exiled.obj(source).moved_to.unwrap()));
                leave(&mut g, KILL);
                assert!(g.player(A).graveyard.contains(&g.obj(source).moved_to.unwrap()));
            }
            let expected = candidates(&g, chain.target, source);
            if let Decision::PickTargets {
                options,
                min: 1,
                max: 1,
                ..
            } = g.pending()
            {
                assert_eq!(options.len(), expected.len());
                assert!(options.iter().all(|x| expected.contains(x)));
                g.submit(
                    A,
                    Action::PickTargets {
                        targets: vec![target.unwrap()],
                    },
                )
                .unwrap();
            } else {
                assert_eq!(expected, target.into_iter().collect::<Vec<_>>());
            }
        } else {
            let expected = candidates(&g, chain.target, card);
            for &id in g
                .battlefield
                .iter()
                .chain(&g.player(A).graveyard)
                .chain(&g.player(B).graveyard)
            {
                let t = Target::Object(id);
                assert_eq!(
                    g.check_action(A, &Action::cast(card, vec![t])).is_ok(),
                    expected.contains(&t),
                    "{}",
                    g.obj(id).card.name
                );
            }
            for t in [Target::Player(A), Target::Player(B)] {
                assert_eq!(
                    g.check_action(A, &Action::cast(card, vec![t])).is_ok(),
                    expected.contains(&t)
                );
            }
            assert_eq!(
                g.check_action(A, &Action::cast(card, vec![])).is_ok(),
                target.is_none()
            );
            if chain.target == "Any" {
                let mut other = g.clone();
                other
                    .submit(A, Action::cast(card, vec![Target::Object(dest)]))
                    .unwrap();
                resolve(&mut other);
                assert_eq!(other.card_view(dest).damage, chain.ops[0].1);
                if p.script.contains("ReplaceDyingDefined$ Targeted") {
                    check_exile_window(&other,dest);
                }
            }
            g.submit(A, cast).unwrap();
        }
    }
    if let Some(old)=payment_start {
        let count=if p.script.contains("<2/Random") {2} else {1};
        assert_eq!(old.player(A).hand.len(),g.player(A).hand.len()+count+usize::from(chain.event=="target_spell"));
        assert_eq!(g.player(A).graveyard.len(),old.player(A).graveyard.len()+count);
        for &old_card in &old.player(A).hand {
            if chain.event=="target_spell" && old_card==card {continue;}
            if !g.player(A).hand.contains(&old_card) {
                assert!(g.player(A).graveyard.contains(&g.obj(old_card).moved_to.unwrap()));
            }
        }
    }
    assert_eq!(g.stack.len(), 1);
    assert_eq!(
        g.stack[0]
            .targets
            .iter()
            .flatten()
            .copied()
            .collect::<Vec<_>>(),
        target.into_iter().collect::<Vec<_>>()
    );
    match target {
        None if chain.target.starts_with("Seats:") => {
            let before = g.clone();
            resolve(&mut g);
            assert!(g.stack.is_empty());
            let [(op, n, _)] = chain.ops else { panic!() };
            for seat in [A, B] {
                let hit = match &chain.target[6..] {
                    "You" => seat == A,
                    "Player" => true,
                    "Player.Opponent" => seat == B,
                    _ => panic!(),
                };
                let n = if hit { *n } else { 0 };
                let (life, draw, mill) = match *op {
                    "Draw" => (0, n, 0),
                    "Mill" => (0, 0, n),
                    "DealDamage" | "LoseLife" => (-n, 0, 0),
                    "GainLife" => (n, 0, 0),
                    _ => panic!(),
                };
                let old = before.player(seat);
                let after = g.player(seat);
                let linked = if seat == A
                    && *op == "DealDamage"
                    && p.script.lines().any(|s| s == "K:Lifelink")
                {
                    chain.ops[0].1 * if chain.target == "Seats:Player" { 2 } else { 1 }
                } else {
                    0
                };
                assert_eq!(after.life, old.life + life + linked);
                assert_eq!(after.hand.len() as i32, old.hand.len() as i32 + draw);
                assert_eq!(
                    after.library.len() as i32,
                    old.library.len() as i32 - draw - mill
                );
                assert_eq!(
                    after.graveyard.len() as i32,
                    old.graveyard.len() as i32
                        + mill
                        + i32::from(seat == A && chain.event == "target_spell")
                );
            }
            return;
        }
        None => return verify_group(g, p),
        Some(Target::Player(_)) => return verify_player(g, p),
        _ => {}
    }
    assert_eq!(g.card_view(dest).power, before.power);
    assert_eq!(g.obj(dest).tapped, before.tapped);
    let original = g.clone();
    // An illegal sole target must also suppress any subsequent draw or life change.
    let mut gone = g.clone();
    gone.submit(A, Action::Pass).unwrap();
    play(&mut gone, B, Some(dest));
    resolve(&mut gone);
    if chain.target.starts_with("Yard:") {
        return yard_wave::result(g,gone,p,dest);
    }
    if chain.ops[0].0 == "Recover" {
        assert!(gone
            .player(A)
            .exile
            .contains(&gone.obj(dest).moved_to.unwrap()));
        if !gone.stack.is_empty() {
            resolve(&mut gone);
        }
        assert!(gone.stack.is_empty());
        assert_eq!(gone.player(A).hand, original.player(A).hand);
        resolve_chosen(&mut g, p, dest);
        assert!(g.stack.is_empty());
        let moved = g.obj(dest).moved_to.unwrap();
        assert!(g.player(A).hand.contains(&moved));
        assert_eq!(g.player(A).hand.len(), original.player(A).hand.len() + 1);
        assert_eq!(g.obj(moved).card.name, original.obj(dest).card.name);
        assert_eq!(g.player(B).graveyard, original.player(B).graveyard);
        for &id in &original.player(A).graveyard {
            assert_eq!(g.player(A).graveyard.contains(&id), id != dest);
            assert_eq!(gone.player(A).graveyard.contains(&id), id != dest);
        }
        return;
    }
    assert!(!gone.battlefield.contains(&dest));
    if !gone.stack.is_empty() {
        resolve(&mut gone);
    }
    assert!(gone.stack.is_empty());
    if chain.event == "target_activate" && p.script.contains("Sac<1/CARDNAME") {
        let paid = original.player(A).graveyard[0];
        assert_eq!(original.obj(paid).card.name, p.name);
        assert!(gone.player(A).graveyard.contains(&paid));
    }
    assert_eq!(gone.player(A).life, original.player(A).life);
    assert_eq!(gone.player(A).hand.len(), original.player(A).hand.len());
    if chain.ops[0].0=="Destroy" {
        let mut shielded=g.clone();
        std::sync::Arc::make_mut(&mut shielded.objects[dest.0 as usize]).regen_shields=1;
        resolve_chosen(&mut shielded,p,dest);
        if p.script.contains("NoRegen$ True") {
            assert!(shielded.player(g.obj(dest).owner).graveyard.contains(&shielded.obj(dest).moved_to.unwrap()));
        } else {
            assert!(shielded.battlefield.contains(&dest));
            assert_eq!(shielded.obj(dest).regen_shields,0);
        }
    }
    resolve_chosen(&mut g, p, dest);
    assert!(g.stack.is_empty());
    if p.script.contains("ReplaceDyingDefined$ Targeted") {
        check_exile_window(&g,dest);
    }
    let mut delta = (0, 0);
    let mut lasting = 0;
    let mut life = 0;
    let mut draw = 0;
    let mut removed = false;
    let mut expected: std::collections::BTreeSet<String> =
        before.keywords.iter().map(|k| format!("{k:?}")).collect();
    for &(op, x, y) in chain.ops {
        match op {
            "Draw" => draw += x,
            "GainLife" => life += x,
            "LoseLife" => life -= x,
            "Top" | "Exile" | "Bounce" | "Destroy" => {
                let owner = g.player(original.obj(dest).owner);
                let new = g.obj(dest).moved_to.unwrap();
                assert!(
                    match op {
                        "Top" => owner.library.last() == Some(&new),
                        "Exile" => owner.exile.contains(&new),
                        "Bounce" => owner.hand.contains(&new),
                        _ => owner.graveyard.contains(&new),
                    },
                    "wrong destination"
                );
                removed = true;
            }
            "ManaTough" => delta.1+=5,
            "ColorBoost" => {delta.0+=10;delta.1+=10;}
            "SelfDamage" => assert_eq!(g.card_view(dest).damage,before.power.unwrap()),
            "PowerCounters" => {
                lasting=before.power.unwrap();
                check_counter(&g,dest,lasting);
            }
            "ScalePower" | "ScaleBoth" => {
                assert!(before.power.unwrap()>0);
                delta.0+=before.power.unwrap();
                if op=="ScaleBoth" {delta.1+=before.power.unwrap();}
            }
            walk if walk.starts_with("Walk:") => {
                expected.insert(check_walk(&g,dest,&walk[5..]));
            }
            "Lure" => {expected.insert("AllMustBlock(None)".into());}
            "SwapPT" => {
                assert_ne!(before.power,before.toughness);
                delta.0=before.toughness.unwrap()-before.power.unwrap();
                delta.1= -delta.0;
                expected.insert("SwitchPt".to_owned());
            }
            "Pump" => {
                delta.0 += x;
                delta.1 += y;
            }
            "PutCounter" => {
                lasting = x;
                check_counter(&g, dest, x);
            }
            "Tap" | "Untap" => assert_eq!(g.obj(dest).tapped, op == "Tap"),
            "DealDamage" => assert_eq!(g.card_view(dest).damage, before.damage + x),
            grant => {
                expected.insert(grant.replace(' ', ""));
            }
        }
    }
    assert_eq!(
        g.player(A).hand.len() as i32,
        original.player(A).hand.len() as i32
            + draw
            + i32::from(original.obj(dest).owner == A && chain.ops.iter().any(|o| o.0 == "Bounce"))
    );
    assert_eq!(g.player(A).life, original.player(A).life + life);
    assert_eq!(g.player(B).life, original.player(B).life);
    if !removed && before.toughness.is_some_and(|v| v + delta.1 + lasting <= 0) {
        let grave = g.obj(dest).moved_to.unwrap();
        assert!(g.player(original.obj(dest).owner).graveyard.contains(&grave));
        removed = true;
    }
    assert_eq!(g.battlefield.contains(&dest), !removed);
    if !removed {
        let after = g.card_view(dest);
        assert_eq!(after.power, before.power.map(|n| n + delta.0 + lasting));
        assert_eq!(
            after.toughness,
            before.toughness.map(|n| n + delta.1 + lasting)
        );
        assert_eq!(
            after
                .keywords
                .iter()
                .map(|k| format!("{k:?}"))
                .collect::<std::collections::BTreeSet<_>>(),
            expected
        );
        let turn = g.turn;
        for &(op,_,_) in chain.ops {
            match op {
                "CantBlock" if g.obj(dest).controller==A => assert!(!g.can_block(dest,find(&g,BEAR,B))),
                "CantBlock"|"CantAttackKw"|"CantAttackOrBlock"|"Lure"|"MustBeBlocked" => {
                    check_declarations(&g,dest,op);
                    if op=="CantAttackOrBlock" {assert!(!g.can_block(dest,find(&g,BEAR,B)));}
                }
                _ => {}
            }
        }
        if chain.ops.iter().any(|o|o.0=="SkipNextUntap") {
            check_skip(&mut g,dest,B);
        } else {
            advance(&mut g, |c| c.turn > turn);
        }
        let end = g.card_view(dest);
        if p.script.contains("Duration$ Permanent") && p.script.contains("KW$ Horsemanship") {
            assert_eq!((end.power,end.toughness,end.keywords),(after.power,after.toughness,after.keywords));
            assert!(!g.can_block(find(&g,BEAR,A),dest));
            return;
        }
        assert_eq!(
            (end.power, end.toughness, end.keywords),
            (
                before.power.map(|n| n + lasting),
                before.toughness.map(|n| n + lasting),
                before.keywords
            )
        );
    }
}
