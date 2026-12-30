mod support;

use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
use mtgb_sa::{catalog_db, Printing, CARDS};
use crate::catalog_combat::eclipse::front;
use serde_json::json;
use std::collections::BTreeSet;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}

fn source(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap()
}

fn fixture(db: &mut CardDb, name: &str, actor: PlayerId, cards: &[&str]) -> Game {
    let mut state = json!({"name":name,"players":[
        {"battlefield":[name, "Island","Ornithopter"],"library":vec!["Forest";10]},
        {"battlefield":["Island"],"hand":["Unsummon"],"library":vec!["Forest";10]}],
        "start":{"turn":2,"active":actor.0,"phase":"main1"}});
    state["players"][actor.0 as usize]["hand"] = json!(cards);
    let field = state["players"][actor.0 as usize]["battlefield"]
        .as_array_mut()
        .unwrap();
    for land in ["Mountain", "Island", "Swamp", "Forest"] {
        field.extend(vec![json!(land); 2]);
    }
    scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap()
}

// Use the printed sentence independently of SA's parsed selector and Pump fields.
fn check(g: &Game, p: &Printing, id: ObjectId, rule: &str, hits: i32) {
    let (base_p, base_t) = g.obj(id).card.pt.unwrap();
    let (dp, dt) = rule
        .split_once("gets +")
        .map(|(_, rest)| {
            let (x, y) = rest
                .split_whitespace()
                .next()
                .unwrap()
                .split_once("/+")
                .unwrap();
            (x.parse::<i32>().unwrap(), y.parse::<i32>().unwrap())
        })
        .unwrap_or((0, 0));
    let v = g.card_view(id);
    assert_eq!(
        (v.power, v.toughness),
        (Some(base_p + dp * hits), Some(base_t + dt * hits)),
        "{} hits={hits}",
        p.name
    );
    assert!(g.obj(id).counters.is_empty(), "{}", p.name);
    let mut expected: BTreeSet<_> = front(p)
        .lines()
        .filter_map(|s| s.strip_prefix("K:"))
        // The prepared flag is an entry replacement, not a battlefield keyword.
        .filter(|&s| s != "ETBReplacement:Other:DBPrepare")
        .map(|s| match s.strip_prefix("Afflict:") {
            Some(n) => format!("afflict({n})"),
            None if s=="Firebending:X" && front(p).lines().any(|line| line=="SVar:X:Count$CardPower") => "firebending(sourcepower)".into(),
            None => s.to_lowercase().replace(' ', ""),
        })
        .collect();
    // Lyse gains double strike on the second cast, before prowess resolves.
    if p.name=="Lyse Hext" && hits + i32::from(g.stack.iter().any(|item|item.source==id)) >= 2 {
        expected.insert("doublestrike".into());
    }
    if hits > 0 {
        if let Some((_, kw)) = rule.split_once("gains ") {
            expected.insert(kw.split_once(" until").unwrap().0.replace(' ', ""));
        }
    }
    let actual: BTreeSet<_> = v
        .keywords
        .iter()
        .map(|kw| match kw {
            mtg_engine::card::Keyword::Ward(cost) if format!("{:?}",cost.parts)=="[PayLife(2)]" && cost.mana==Default::default() && !cost.tap && !cost.untap => "ward:paylife<2>".to_string(),
            _ => format!("{kw:?}").to_lowercase(),
        })
        .collect();
    assert_eq!(actual, expected, "{} hits={hits}", p.name);
}

fn event(rule: &str, spell: &str, actor: PlayerId, nth: usize) -> bool {
    let artifact = matches!(spell, "Trial Relic" | "Ornithopter");
    let creature = matches!(
        spell,
        "Trial Human"
            | "Trial Zombie"
            | "Trial Knight"
            | "Trial Villain"
            | "Ornithopter"
            | "Trial Spirit"
            | "Trial Red"
            | "Trial Blue"
            | "Trial Black"
            | "Trial Gold"
    );
    if rule.contains("a player casts a black") {
        return matches!(spell, "Trial Black" | "Trial Gold");
    }
    if rule.contains("a player casts a blue") {
        return matches!(spell, "Trial Blue" | "Trial Gold");
    }
    if rule.contains("an opponent casts") {
        return actor == B && spell != "Forest";
    }
    if rule.contains("an artifact enters") {
        return artifact;
    }
    if actor != A {
        return false;
    }
    if rule.contains("targets this creature") {
        return spell == "Trial Touch" && nth == 1;
    }
    if rule.contains("targets a creature") {
        return spell == "Trial Touch";
    }
    if rule.contains("a multicolored spell") {
        return spell == "Trial Gold";
    }
    if rule.contains("mana value 4") {
        return spell == "Trial Gold";
    }
    if rule.contains("Spirit or Arcane") {
        return matches!(spell, "Trial Arcane" | "Trial Spirit");
    }
    if rule.contains("a noncreature spell") {
        return spell != "Forest" && !creature;
    }
    if rule.contains("an instant or sorcery") {
        return matches!(
            spell,
            "Trial Gain" | "Trial Draw" | "Trial Arcane" | "Trial Touch"
        );
    }
    if rule.contains("cast an instant") {
        return matches!(spell, "Trial Gain" | "Trial Arcane" | "Trial Touch");
    }
    if rule.contains("a land you control") {
        return spell == "Forest";
    }
    if rule.contains("an enchantment") {
        return spell == "Trial Rite";
    }
    if rule.contains("artifact you control") {
        return artifact;
    }
    if rule.contains("power 4 or greater") {
        return spell == "Trial Gold";
    }
    if rule.contains("power 2 or less") {
        return creature && !matches!(spell, "Trial Gold" | "Trial Blue");
    }
    if rule.contains("with flying enters") {
        return spell == "Ornithopter";
    }
    if rule.contains("another red creature") {
        return spell == "Trial Red";
    }
    if rule.contains("another creature") {
        return creature;
    }
    for kind in ["Human", "Zombie", "Knight", "Villain"] {
        if rule.contains(&format!("another {kind}")) {
            return spell == format!("Trial {kind}");
        }
    }
    if rule.contains("gain life") {
        return spell == "Trial Gain";
    }
    if rule.contains("you draw") {
        return spell == "Trial Draw" && (!rule.contains("second") || nth == 2);
    }
    panic!("Missing event check {rule}")
}

fn run(db: &mut CardDb, p: &Printing, rule: &str, spell: &str, actor: PlayerId) -> usize {
    let n = if spell == "Forest" {
        1
    } else if spell == "Trial Draw" {
        3
    } else {
        2
    };
    let mut g = fixture(db, p.name, actor, &vec![spell; n]);
    let id = source(&g, p.name);
    let mut hits = 0;
    let cast_trigger = rule.contains("cast");
    for nth in 1..=n {
        let obj = g.player(actor).hand[0];
        let land = spell == "Forest";
        let act = if land {
            g.legal_actions_of_card(actor, obj)
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap()
        } else if spell == "Trial Touch" {
            let protected = front(p).contains("\nK:Shroud\n") || actor==B && front(p).contains("\nK:Hexproof\n");
            if nth==1 && protected {
                assert!(g.check_action(actor,&Action::cast(obj,vec![Target::Object(id)])).is_err());
            }
            let target = if nth == 1 && !protected {
                id
            } else {
                source(&g, "Ornithopter")
            };
            Action::cast(obj, vec![Target::Object(target)])
        } else {
            Action::cast(obj, vec![])
        };
        g.submit(actor, act).unwrap();
        if !land && !cast_trigger {
            assert_eq!(g.stack.len(), 1, "{} must wait for {spell}", p.name);
            resolve(&mut g);
        }
        if actor==B && spell=="Trial Touch" && nth==1 && front(p).contains("K:Ward:PayLife<2>") {
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.stack.last().unwrap().source,id);
            resolve(&mut g);
            assert!(matches!(g.pending(),Decision::PickOptions{player:B,..}));
            g.submit(B,Action::PickOptions{picks:vec![0]}).unwrap();
            assert_eq!(g.player(B).life,18);
        }
        let below = usize::from(!land && cast_trigger);
        let hit = event(rule, spell, actor, nth);
        let bria=p.name=="Bria, Riptide Rogue";
        let valiant=p.name=="Emberheart Challenger" && spell=="Trial Touch" && nth==1;
        if hit && (bria || valiant) {
            // Simultaneous triggers include one prowess trigger for each allied
            // creature under Bria, or the targeted creature's valiant trigger.
            let ally=source(&g,"Ornithopter");
            let extra=if bria{3}else{2};
            assert_eq!(g.trigger_order_candidates(A).len(),extra);
            for _ in 0..10 {
                match g.pending(){
                    Decision::PickTargets{player:A,..} if bria=>{
                        g.submit(A,Action::PickTargets{targets:vec![Target::Object(id)]}).unwrap();
                    }
                    Decision::Priority{..}=>break,
                    _=>{let (seat,act)=scenario::default_answer(&g).unwrap();g.submit(seat,act).unwrap();}
                }
            }
            assert_eq!(g.stack.len(),below+extra);
            let mut sources=Vec::new();
            for _ in 0..extra {
                let top=g.stack.last().unwrap();
                assert!(top.ctx.more.as_ref().is_some_and(|m|m.triggered));
                sources.push(top.source);
                resolve(&mut g);
            }
            assert_eq!(sources.iter().filter(|&&x|x==id).count(),2);
            if bria {
                assert!(sources.contains(&ally));
                assert_eq!(g.card_view(ally).power,Some(hits+1));
            } else {assert_eq!(g.player(A).exile.len(),1);}
            hits+=1;
            check(&g,p,id,rule,hits);
            assert_eq!(g.stack.len(),1);
            resolve(&mut g);
            assert!(g.stack.is_empty());
            continue;
        }
        let copies = front(p).lines().filter(|s|*s=="K:Prowess").count().max(1);
        if hit && copies>1 {
            let Decision::PickOptions{player:A,options,min,max,purpose:mtg_engine::decision::Purpose::TriggerOrder,..}=g.pending()
                else { panic!("missing trigger order: {:?}",g.pending()) };
            assert_eq!((min,max,options.len()),(copies,copies,copies));
            g.submit(A,Action::PickOptions{picks:(0..copies).rev().collect()}).unwrap();
        }
        assert_eq!(
            g.stack.len(),
            below + usize::from(hit)*copies,
            "{} {spell} {actor:?} #{nth}",
            p.name
        );
        check(&g, p, id, rule, hits);
        for _ in 0..usize::from(hit)*copies {
            let top = g.stack.last().unwrap();
            assert_eq!(top.source, id);
            assert!(
                top.ctx.more.as_ref().is_some_and(|m| m.triggered),
                "{}",
                p.name
            );
            assert!(top.targets.iter().flatten().next().is_none());
            resolve(&mut g);
            hits += 1;
            check(&g, p, id, rule, hits);
        }
        if below > 0 {
            resolve(&mut g)
        }
        assert!(g.stack.is_empty());
    }
    if hits > 0 {
        for _ in 0..120 {
            if g.active != actor {
                break;
            }
            let (who, act) = scenario::default_answer(&g).unwrap();
            g.submit(who, act).unwrap();
        }
        assert_ne!(g.active, actor);
        check(&g, p, id, rule, 0);
    }
    hits as usize
}

fn enter_source(db: &mut CardDb, p: &Printing, rule: &str) {
    let mana: Vec<_> = front(p)
        .lines()
        .nth(1)
        .unwrap()
        .strip_prefix("ManaCost:")
        .unwrap()
        .split_whitespace()
        .flat_map(|m| match m {
            "W" => vec!["Plains"],
            "U" => vec!["Island"],
            "B" => vec!["Swamp"],
            "R" | "RW" | "UR" => vec!["Mountain"],
            "G" => vec!["Forest"],
            n => vec!["Forest"; n.parse().unwrap()],
        })
        .collect();
    let state = serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":[p.name],"battlefield":mana,"library":["Island","Island","Island","Island"]},{"library":["Island"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
        .unwrap();
    assert_eq!(g.stack.len(), 1, "{} not on battlefield yet", p.name);
    resolve(&mut g);
    let id = source(&g, p.name);
    if matches!(p.name,"Abbot of Keral Keep"|"Crimson Operative"|"Ecstatic Electromancer") {
        assert_eq!(g.stack.len(),1);
        assert_eq!(g.stack[0].source,id);
        resolve(&mut g);
        if p.name=="Ecstatic Electromancer" {
            // The hand was emptied by casting this creature.
            assert!(g.player(A).hand.is_empty());
            assert_eq!(g.player(A).library.len(),4);
        }else{
            assert_eq!(g.player(A).exile.len(),1);
            assert_eq!(g.obj(g.player(A).exile[0]).card.name,"Island");
        }
    }
    if p.name=="Bedlam Reveler" {assert_eq!(g.stack.len(),1);resolve(&mut g);assert_eq!(g.player(A).hand.len(),3);}
    if p.name=="Lightshell Duo" {
        assert_eq!(g.stack.len(),1);
        for _ in 0..5 {
            if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break;}
            let (who,a)=scenario::default_answer(&g).unwrap();
            g.submit(who,a).unwrap();
        }
    }
    if p.name=="Stormwing Entity" {
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.stack[0].source, id);
        resolve(&mut g);
        let Decision::Arrange { cards, .. } = g.pending() else {
            panic!("expected scry 2, got {:?}", g.pending())
        };
        assert_eq!(cards.len(), 2);
        let bottom = cards[0];
        let top = cards[1];
        g.submit(A, Action::Arrange { piles: vec![vec![top], vec![bottom]] }).unwrap();
        assert_eq!(g.player(A).library[0], bottom);
        assert_eq!(g.player(A).library.last(), Some(&top));
    }
    if p.name=="Cyclops Superconductor" {
        assert_eq!(g.stack.len(), 1);
        resolve(&mut g);
        assert_eq!(g.player(A).counters.values().sum::<i32>(), 3);
    }
    if p.name=="Meticulous Artisan" {
        assert_eq!(g.stack.len(),1);
        resolve(&mut g);
        assert!(g.battlefield.iter().any(|&o|g.obj(o).token));
    }
    let hit = front(p).contains("Types:Artifact Creature ") && rule.contains("an artifact");
    assert_eq!(g.stack.len(), usize::from(hit), "{} own entry", p.name);
    check(&g, p, id, rule, 0);
    if hit {
        assert_eq!(g.stack[0].source, id);
        resolve(&mut g);
        check(&g, p, id, rule, 1);
    }
}

fn paired(db: &mut CardDb, p: &Printing) {
    use mtg_engine::card::Keyword;
    let monk = p.token.is_some();
    for (actor, spell) in [(B, "Trial Gain"), (A, "Ornithopter")] {
        let mut g = fixture(db, p.name, actor, &[spell]);
        g.submit(actor, Action::cast(g.player(actor).hand[0], vec![]))
            .unwrap();
        assert_eq!(g.stack.len(), 1);
        resolve(&mut g);
        assert!(g.stack.is_empty());
        check(&g, p, source(&g, p.name), "", 0);
    }
    let mut base = fixture(db, p.name, A, &["Trial Relic", "Trial Gain"]);
    let id = source(&base, p.name);
    base.submit(A, Action::cast(base.player(A).hand[0], vec![]))
        .unwrap();
    let choices = base.trigger_order_candidates(A);
    assert_eq!(choices.len(), 2);
    assert!(choices.iter().all(|t| t.source == id));
    let boost = choices
        .iter()
        .position(|t| {
            matches!(
                t.ctx.more.as_ref().and_then(|m| m.keyword.as_ref()),
                Some(Keyword::Prowess)
            )
        })
        .unwrap();
    for first in [boost, 1 - boost] {
        let mut g = base.clone();
        g.submit(
            A,
            Action::PickOptions {
                picks: vec![1 - first, first],
            },
        )
        .unwrap();
        // Returning the source cannot erase the token trigger or transfer
        // the boosts to the new hand object.
        let mut left = g.clone();
        left.submit(A, Action::Pass).unwrap();
        left.submit(
            B,
            Action::cast(left.player(B).hand[0], vec![Target::Object(id)]),
        )
        .unwrap();
        for _ in 0..4 {
            resolve(&mut left);
        }
        assert!(left.stack.is_empty() && !left.battlefield.contains(&id));
        let returned = *left
            .player(A)
            .hand
            .iter()
            .find(|&&c| left.obj(c).moved_from == Some(id))
            .unwrap();
        check(&left, p, returned, "", 0);
        assert_eq!(
            left.battlefield
                .iter()
                .filter(|&&c| left.obj(c).token)
                .count(),
            usize::from(monk)
        );
        for done in 0..=2 {
            assert_eq!(g.stack.len(), 3 - done);
            let boosted = done == 2 || done == 1 && first == boost;
            let other = done == 2 || done == 1 && first != boost;
            let v = g.card_view(id);
            let pt = Some(2 + i32::from(boosted));
            assert_eq!((v.power, v.toughness), (pt, pt));
            assert_eq!(v.keywords.contains(&Keyword::Lifelink), other && !monk);
            assert_eq!(
                g.battlefield.iter().filter(|&&c| g.obj(c).token).count(),
                usize::from(other && monk)
            );
            resolve(&mut g);
        }
        let old = monk.then(|| source(&g, "Monk Token"));
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        let count = 2 + usize::from(monk);
        assert_eq!(g.trigger_order_candidates(A).len(), count);
        g.submit(
            A,
            Action::PickOptions {
                picks: (0..count).collect(),
            },
        )
        .unwrap();
        for _ in 0..=count {
            resolve(&mut g);
        }
        assert_eq!(g.card_view(id).power, Some(4));
        if let Some(old) = old {
            let new = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).token && c != old)
                .unwrap();
            assert_eq!(g.card_view(old).power, Some(2));
            assert_eq!(g.card_view(new).power, Some(1));
        }
        for _ in 0..120 {
            if g.active != A {
                break;
            }
            let (who, act) = scenario::default_answer(&g).unwrap();
            g.submit(who, act).unwrap();
        }
        assert_ne!(g.active, A);
        check(&g, p, id, "", 0);
        if let Some(old) = old {
            assert_eq!(g.card_view(old).power, Some(1));
        }
    }
}

#[test]
fn printed_trigger_and_cleanup() {
    let mut db = catalog_db(&[
        "Name:Trial Human\nManaCost:0\nTypes:Creature Human\nPT:1/1",
        "Name:Trial Zombie\nManaCost:0\nTypes:Creature Zombie\nPT:1/1",
        "Name:Trial Knight\nManaCost:0\nTypes:Creature Knight\nPT:1/1",
        "Name:Trial Villain\nManaCost:0\nTypes:Creature Villain\nPT:1/1",
        "Name:Trial Spirit\nManaCost:0\nTypes:Creature Spirit\nPT:1/1",
        "Name:Trial Arcane\nManaCost:0\nTypes:Instant Arcane\nA:SP$ Mill | Defined$ You | NumCards$ 1",
        "Name:Trial Touch\nManaCost:0\nTypes:Instant\nA:SP$ Untap | ValidTgts$ Creature",
        "Name:Trial Red\nManaCost:R\nTypes:Creature Bear\nPT:2/2",
        "Name:Trial Blue\nManaCost:2 U\nTypes:Creature Bear\nPT:3/3",
        "Name:Trial Black\nManaCost:B\nTypes:Creature Bear\nPT:1/1",
        "Name:Trial Gold\nManaCost:2 U B\nTypes:Creature Bear\nPT:4/4",
        "Name:Trial Relic\nManaCost:0\nTypes:Artifact",
        "Name:Trial Rite\nManaCost:0\nTypes:Enchantment",
        "Name:Trial Gain\nManaCost:0\nTypes:Instant\nA:SP$ GainLife | LifeAmount$ 3",
        "Name:Trial Draw\nManaCost:0\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 1",
    ]);
    let mut count = 0;
    for p in CARDS.iter().filter(|c| {
        front(c).contains("\nK:Prowess\n")
            || c.chain.is_none() && !c.self_trigger.is_empty() && front(c).contains("DB$ Pump | Defined$ Self")
    }) {
        if matches!(p.name, "Eris, Roar of the Storm" | "Sapphire Collector" | "Riptide Gearhulk"
            | "Fugitive Codebreaker" | "Sokka, Tenacious Tactician") {
            // Prowess may share a trigger window with token creation or conjure.
            // Check both casts, the opposing cast and the next turn independently.
            for (actor, spells, hit) in [
                (A, &["Trial Human"][..], false),
                (B, &["Trial Relic"][..], false),
                (A, &["Trial Relic","Trial Relic"][..], true),
            ] {
                let mut g = fixture(&mut db, p.name, actor, spells);
                if hit && p.name == "Sapphire Collector" {
                    g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(catalog_db(&[]))));
                }
                let src = source(&g, p.name);
                let (power,toughness) = g.obj(src).card.pt.unwrap();
                let turn = g.turn;
                let cards = g.player(actor).hand.clone();
                for i in 0..=cards.len() {
                    let cleanup = i == cards.len();
                    if !cleanup { g.submit(actor,Action::cast(cards[i],vec![])).unwrap(); }
                    for _ in 0..120 {
                        if cleanup && g.turn != turn || !cleanup && g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) { break; }
                        let (who,action) = scenario::default_answer(&g).unwrap();
                        g.submit(who,action).unwrap();
                    }
                    assert_eq!(g.turn != turn,cleanup);
                    assert!(g.stack.is_empty());
                    let hits = if hit { (i+1).min(cards.len()) } else { 0 };
                    let boost = if cleanup { 0 } else { hits as i32 };
                    let v = g.card_view(src);
                    assert_eq!((v.power,v.toughness),(Some(power+boost),Some(toughness+boost)),"{}",p.name);
                    assert!(g.obj(src).counters.is_empty());
                    let tokens = |kind| g.battlefield.iter().filter(|&&id|g.obj(id).token && g.obj(id).controller==A && g.characteristics(id).types.has_subtype(kind)).count();
                    match p.name {
                        "Sokka, Tenacious Tactician" => assert_eq!(tokens("Ally"),hits),
                        "Eris, Roar of the Storm" => assert_eq!(tokens("Dragon"),usize::from(hits==2)),
                        "Sapphire Collector" => assert_eq!(g.player(A).hand.iter().filter(|&&id|g.obj(id).card.name=="Mox Sapphire").count(),usize::from(hits==2)),
                        _ => {}
                    }
                }
            }
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.name=="Lam, Storm Crane Elder" {
            for (actor,spell,hit) in [(A,"Trial Human",false),(B,"Trial Relic",false),(A,"Trial Relic",true)] {
                let mut g=fixture(&mut db,p.name,actor,&[spell]);
                g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(catalog_db(&[]))));
                let src=source(&g,p.name);
                let turn=g.turn;
                g.submit(actor,Action::cast(g.player(actor).hand[0],vec![])).unwrap();
                for cleanup in [false,true] {
                    for _ in 0..120 {
                        if cleanup && g.turn!=turn || !cleanup && g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) { break; }
                        let (who,action)=scenario::default_answer(&g).unwrap();
                        g.submit(who,action).unwrap();
                    }
                    assert_eq!(g.turn!=turn,cleanup);
                    assert!(g.stack.is_empty());
                    let pt=Some(3+i32::from(hit && !cleanup));
                    let v=g.card_view(src);
                    assert_eq!((v.power,v.toughness),(pt,pt));
                    assert_eq!(g.battlefield.iter().filter(|&&x|g.obj(x).card.name=="Monastery Mentor").count(),usize::from(hit));
                }
            }
            support::record(p.name);count+=1;continue;
        }
        if p.name=="Shu Yun, the Silent Tempest" {
            use mtg_engine::card::Keyword;
            for (actor,spell,hit) in [(A,"Trial Human",false),(B,"Trial Relic",false),(A,"Trial Relic",true)] {
                let mut g=fixture(&mut db,p.name,actor,&[spell]);
                let src=source(&g,p.name);
                let turn=g.turn;
                g.submit(actor,Action::cast(g.player(actor).hand[0],vec![])).unwrap();
                for settled in [false,true] {
                    for _ in 0..120 {
                        if settled && g.turn!=turn || !settled && g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) { break; }
                        let (who,action)=scenario::default_answer(&g).unwrap();
                        g.submit(who,action).unwrap();
                    }
                    assert_eq!(g.turn!=turn,settled);
                    assert!(g.stack.is_empty());
                    let v=g.card_view(src);
                    let boost=i32::from(hit && !settled);
                    assert_eq!((v.power,v.toughness),(Some(3+boost),Some(2+boost)));
                    if settled {assert!(!v.keywords.contains(&Keyword::DoubleStrike));}
                }
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.name=="Ruric Thar, Biomagus" {
            assert_eq!(p.self_trigger.matches("灵技").count(),2);
            for (actor,spell,bonus) in [(A,"Trial Human",0),(B,"Trial Relic",0),(A,"Trial Relic",2)] {
                let mut g=fixture(&mut db,p.name,actor,&[spell]);
                let src=source(&g,p.name);
                g.submit(actor,Action::cast(g.player(actor).hand[0],vec![])).unwrap();
                for _ in 0..60 {
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break;}
                    let (player,a)=scenario::default_answer(&g).unwrap();g.submit(player,a).unwrap();
                }
                assert_eq!((g.card_view(src).power,g.card_view(src).toughness),(Some(4+bonus),Some(6+bonus)));
                let turn=g.turn;
                for _ in 0..120 {
                    if g.turn!=turn {break;}
                    let (player,a)=scenario::default_answer(&g).unwrap();g.submit(player,a).unwrap();
                }
                assert_ne!(g.turn,turn);
                assert_eq!((g.card_view(src).power,g.card_view(src).toughness),(Some(4),Some(6)));
            }
            support::record(p.name);count+=1;continue;
        }
        if p.name=="Niblis of Frost" {
            // Prowess sees every noncreature; freezing only sees instants or sorceries.
            // A targetable opponent's creature is covered by the trigger fixture.
            for (actor,spell,bonus) in [(A,"Trial Human",0),(B,"Trial Gain",0),(A,"Trial Relic",1),(A,"Trial Gain",1)] {
                let mut g=fixture(&mut db,p.name,actor,&[spell]);
                let src=source(&g,p.name);
                let (power,toughness)=g.obj(src).card.pt.unwrap();
                g.submit(actor,Action::cast(g.player(actor).hand[0],vec![])).unwrap();
                for _ in 0..60 {
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break;}
                    let (player,a)=scenario::default_answer(&g).unwrap();g.submit(player,a).unwrap();
                }
                assert!(g.stack.is_empty());
                assert_eq!((g.card_view(src).power,g.card_view(src).toughness),(Some(power+bonus),Some(toughness+bonus)));
                let turn=g.turn;
                for _ in 0..120 {
                    if g.turn!=turn {break;}
                    let (player,a)=scenario::default_answer(&g).unwrap();g.submit(player,a).unwrap();
                }
                assert_ne!(g.turn,turn);
                assert_eq!((g.card_view(src).power,g.card_view(src).toughness),(Some(power),Some(toughness)));
            }
            support::record(p.name);count+=1;continue;
        }
        if p.name=="Mistfire Adept" {
            for (actor,spell,hit) in [(A,"Trial Red",false),(B,"Trial Relic",false),(A,"Trial Relic",true)]{
                let mut g=fixture(&mut db,p.name,actor,&[spell]);
                let src=source(&g,p.name);
                g.submit(actor,Action::cast(g.player(actor).hand[0],vec![])).unwrap();
                for _ in 0..30{
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break}
                    if let Decision::PickTargets{player,..}=g.pending(){
                        g.submit(player,Action::PickTargets{targets:vec![Target::Object(src)]}).unwrap();
                    }else{let (p,a)=scenario::default_answer(&g).unwrap();g.submit(p,a).unwrap();}
                }
                assert_eq!(g.card_view(src).power,Some(3+i32::from(hit)));
                assert_eq!(g.characteristics(src).keywords.contains(&mtg_engine::card::Keyword::Flying),hit);
            }
            support::record(p.name);count+=1;continue;
        }
        // Pinnacle Monk's other trigger is on entry, not on casting a noncreature.
        // Its actual entry with a legal graveyard target is covered by land_wave.
        if front(p).contains("\nK:Prowess\nT:") && p.name!="Pinnacle Monk" && front(p).contains("T:Mode$ SpellCast") {
            enter_source(&mut db, p, "");
            paired(&mut db, p);
            support::record(p.name);
            count += 1;
            continue;
        }
        let printed = front(p)
            .split_once("Oracle:")
            .unwrap()
            .1
            .trim()
            .rsplit("\\n")
            .next()
            .unwrap();
        let rule = if front(p).lines().any(|s|s=="K:Prowess") {
            "Whenever you cast a noncreature spell, this creature gets +1/+1 until end of turn."
        } else {
            printed.split(" (").next().unwrap()
        };
        if p.name=="Bedlam Reveler" {assert!(p.self_trigger.contains("灵技"));}
        else if p.name=="Jeskai Sage" {
            assert!(p.self_trigger.contains("灵技") && p.self_trigger.contains("抓一张牌"));
        }else if p.name=="Pinnacle Monk" {
            assert!(p.self_trigger.contains("坟墓场"));
        } else if p.name=="Doctor Strange, Master of Magic" || p.chain.is_some_and(|c| matches!(c.event,"pairs167"|"pairs168")) {
            assert!(p.self_trigger.contains("灵技") || front(p).lines().any(|s|s=="K:Prowess") && p.self_trigger.chars().any(|s|s>='一'&&s<='龥'),"{}",p.name);
        } else {
            if (p.name=="Iron Fist, Hero for Hire" || p.chain.is_some_and(|c|matches!(c.event,"scenarios171"|"play_entry"))) && front(p).lines().any(|s|s=="K:Prowess"){
                assert!(p.self_trigger.contains("灵技"),"{}",p.name);
            }else{assert!(p.self_trigger.starts_with("直到回合结束，此生物"),"{}",p.name);}
        }
        enter_source(&mut db, p, rule);
        let mut hits = 0;
        for actor in [A, B] {
            for spell in [
                "Trial Human",
                "Trial Zombie",
                "Trial Knight",
                "Trial Villain",
                "Trial Spirit",
                "Trial Arcane",
                "Trial Touch",
                "Trial Red",
                "Trial Blue",
                "Trial Black",
                "Trial Gold",
                "Ornithopter",
                "Trial Relic",
                "Trial Rite",
                "Forest",
                "Trial Gain",
                "Trial Draw",
            ] {
                hits += run(&mut db, p, rule, spell, actor);
            }
        }
        assert!(hits > 0, "{} no positive case", p.name);
        support::record(p.name);
        count += 1;
    }
    assert!(count > 0);
    println!("Checked {count} temporary self triggers");
}

#[test]
fn prowess_source_leaving_before_resolution() {
    let mut db = catalog_db(&[]);
    // Bounce in response. Only the trigger above Unsummon can boost the creature.
    let mut g = fixture(
        &mut db,
        "Monastery Swiftspear",
        A,
        &["Tormod's Crypt", "Unsummon"],
    );
    let id = source(&g, "Monastery Swiftspear");
    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
        .unwrap();
    g.submit(
        A,
        Action::cast(g.player(A).hand[0], vec![Target::Object(id)]),
    )
    .unwrap();
    assert_eq!(g.stack.len(), 4);
    resolve(&mut g);
    assert_eq!(g.card_view(id).power, Some(2));
    resolve(&mut g);
    assert!(!g.battlefield.contains(&id));
    resolve(&mut g);
    resolve(&mut g);
    let returned = g.player(A).hand[0];
    assert_eq!(g.card_view(returned).power, Some(1));
    assert!(g.stack.is_empty());
}
