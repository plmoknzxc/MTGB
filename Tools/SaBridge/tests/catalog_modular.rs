#[path="support/component_cases.rs"]
mod component_cases;
#[path="support/quantity.rs"]
mod quantity;
mod support;
#[path="support/scenarios171.rs"]
mod scenarios171;
#[path="support/single166.rs"]
mod single166;
#[path="support/pairs168.rs"]
mod pairs168;
#[path="support/review165.rs"]
mod review165;
#[path="support/range_spells.rs"]
mod range_spells;
#[path="support/dig_wave.rs"]
mod dig_wave;
#[path="support/search_wave.rs"]
mod search_wave;
#[path = "support/token_mana.rs"]
mod token_mana;
#[path = "support/token_spell.rs"]
mod token_spell;
#[path = "support/flashback.rs"]
mod flashback;
#[path="support/frontier.rs"]
mod frontier;
#[path = "support/combat_batch.rs"]
mod combat_batch;
#[path = "support/zone_batch.rs"]
mod zone_batch;
#[path = "support/limited_windows.rs"]
mod limited_windows;
#[path = "support/pick_two.rs"]
mod pick_two;
#[path="support/second_pair.rs"]
mod second_pair;
#[path="support/rochester.rs"]
mod rochester;
#[path="support/opponents.rs"]
mod opponents;
#[path="support/classic.rs"]
mod classic;
#[path = "support/combat_window.rs"]
mod combat_window;
#[path = "support/repeat_token.rs"]
mod repeat_token;
#[path = "support/complex_mana.rs"]
mod complex_mana;
#[path = "support/land_mana.rs"]
mod land_mana;
#[path = "support/spell_land.rs"]
mod spell_land;
#[path = "support/land_wave.rs"]
mod land_wave;
#[path = "support/events99.rs"]
mod events99;
#[path = "support/upkeep100.rs"]
mod upkeep100;
#[path = "support/alternatives101.rs"]
mod alternatives101;
#[path = "support/skills102.rs"]
mod skills102;
#[path = "support/actions103.rs"]
mod actions103;
#[path = "support/mix104.rs"]
mod mix104;
#[path = "support/branches105.rs"]
mod branches105;
#[path = "support/mixed108.rs"]
mod mixed108;
#[path = "support/partners109.rs"]
mod partners109;
#[path = "support/fogey.rs"]
mod fogey;
#[path = "support/specialize.rs"]
mod specialize;
#[path = "support/ward106.rs"]
mod ward106;
#[path = "support/squad106.rs"]
mod squad106;
#[path = "support/ferocious107.rs"]
mod ferocious107;
#[path = "support/escape107.rs"]
mod escape107;
#[path = "support/target_chain.rs"]
mod target_chain;
#[path = "support/yard_wave.rs"]
mod yard_wave;
#[path = "support/batch76.rs"]
mod batch76;
#[path = "support/batch78.rs"]
mod batch78;
#[path = "support/batch79.rs"]
mod batch79;
#[path = "support/batch81.rs"]
mod batch81;
#[path = "support/batch83.rs"]
mod batch83;
#[path = "support/batch85.rs"]
mod batch85;
use mtg_engine::{
    card::CounterKind, scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target,
};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const BEAR: &str = "Module Bear";
const KILL: &str = "Module Kill";
const RITE: &str = "Module Rite";
const RELIC: &str = "Module Relic";
const GAIN: &str = "Module Gain";
const CANTRIP: &str = "Module Instant";
const TAP: &str = "Module Tap";
const RIDER: &str = "Module Rider";
const GIANT: &str = "Module Giant";

fn setup(db: &mut CardDb, p: &Printing, active: PlayerId, hand: &str, in_hand: bool) -> Game {
    fixture(db,p,active,hand,in_hand,false)
}

fn fixture(db: &mut CardDb, p: &Printing, active: PlayerId, hand: &str, in_hand: bool, empty: bool) -> Game {
    let mut mine = vec![BEAR, RIDER];
    let activation = p.chain.unwrap().event == "target_activate";
    if target_chain::combat_filter(p.chain.unwrap().target) {
        mine.push("Window Fighter");
    }
    if !in_hand || activation {
        mine.push(p.name)
    }
    let mut state = json!({"name":p.name,"players":[
        {"battlefield":mine,"library":vec!["Forest";30]},
        {"battlefield":[BEAR,RIDER],"library":vec!["Island";30]}],
        "start":{"turn":4,"active":active.0,"phase":"main1"}});
    if in_hand {
        if empty {
            if let Some((_,suffix))=p.script.split_once("PayLife<") {
                state["players"][0]["life"]=json!(suffix.split('>').next().unwrap().parse::<i32>().unwrap()-1);
            }
        }
        let cost = if activation {
            p.script.split_once(" | Cost$ ").unwrap().1.split(" | ").next().unwrap()
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        if cost.starts_with("Sac<1/Land>") || cost.starts_with("T Sac<1/Land>") {
            state["players"][0]["battlefield"].as_array_mut().unwrap().push(json!("Forest"));
        }
        for sym in cost.split_whitespace().take_while(|s| !s.contains('<')).filter(|&x| !matches!(x,"T"|"Q"|"LifeTotalHalfUp")) {
            let land = match sym {
                "W" | "W/U" | "WU" | "WB" => "Plains",
                "U" | "UR" | "UB" => "Island",
                "B" | "BR" | "BG" => "Swamp",
                "R" | "RW" | "RG" => "Mountain",
                // Scorchwalker casts for 3R but bloodrush requires 1RR.
                // Pay the generic portion in red without adding extra mana.
                _ if p.chain.unwrap().event == "bloodrush" && p.script.contains("Cost$ 1 R R Discard") => "Mountain",
                _ => "Forest",
            };
            for _ in 0..sym.parse::<usize>().unwrap_or(1) {
                state["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(land));
            }
        }
    }
    state["players"][active.0 as usize]["hand"] = json!([if activation { BEAR } else { hand }]);
    if p.script.contains("/Random") && !activation {
        state["players"][0]["hand"] = json!([p.name,BEAR,RELIC,"Forest"]);
    }
    if activation && (p.script.contains("Discard<1/") || p.script.contains("Discard<2/Random")) {
        state["players"][0]["hand"] = json!([BEAR, RELIC, "Forest", RIDER, "Island", KILL]);
    }
    if activation {
        let additions = [
            ("Sac<1/Goblin>", "Payment Goblin"), ("Sac<1/Human>", "Zone Human"),
            ("Sac<1/Elemental>", "Payment Elemental"), ("Sac<1/Enchantment>", RITE),
            ("Sac<1/Forest>", "Forest"), ("Sac<1/Swamp>", "Swamp"),
            ("Sac<2/Land>", "Island"), ("Sac<2/Land>", "Swamp"),
            ("Sac<2/Artifact", RELIC), ("tapXType<2/Artifact.untapped", RELIC),
            ("tapXType<4/Creature>", "Zone Human"), ("tapXType<1/Dwarf>", "Payment Dwarf"),
            ("tapXType<2/Beast.", "Payment Beast"), ("tapXType<2/Beast.", "Payment Beast"),
            ("Creature.tapped+nonBlack", "Probe Enemy"),
        ];
        for (marker, sample) in additions {
            if p.script.contains(marker) {
                for side in 0..2 {
                    state["players"][side]["battlefield"].as_array_mut().unwrap().push(json!(sample));
                }
            }
        }
    }
    for (op,_,_) in p.chain.unwrap().ops {
        if let Some(land) = op.strip_prefix("Walk:") {
            state["players"][1]["battlefield"].as_array_mut().unwrap().push(json!(land));
        }
    }
    match p.chain.unwrap().target {
        "Creature.withDefender" | "Equipment" | "Island.OppCtrl,Swamp.OppCtrl" => {
            for side in 0..2 {
                if side==1 {
                    state["players"][side]["battlefield"].as_array_mut().unwrap().push(json!("Swamp"));
                }
                state["players"][side]["battlefield"].as_array_mut().unwrap()
                    .extend([json!("Sample Wall"),json!("Sample Sword")]);
            }
        }
        _ => {}
    }
    if matches!(p.chain.unwrap().ops[0].0,"SwapPT"|"ScalePower"|"ScaleBoth") {
        state["players"][1]["battlefield"].as_array_mut().unwrap().push(json!("Window Green"));
    }
    if p.chain.unwrap().target.contains("cmcLE3") && p.chain.unwrap().target.starts_with("Creature.") {
        for i in 0..2 {
            state["players"][i]["battlefield"].as_array_mut().unwrap()
                .extend([json!("Window Three"),json!("Window Four"),json!("Module Walker"),json!("Window Walker")]);
        }
    }
    if p.chain.unwrap().event == "combat_batch" {
        // Survive the entire combat, even a +9999 attacker, to inspect cleanup.
        state["players"][1]["life"] = json!(20000);
        if matches!(p.chain.unwrap().target, "small1"|"small2") {
            state["players"][0]["battlefield"].as_array_mut().unwrap().extend([json!("Probe Red"),json!("Probe Enemy")]);
        }
    } else if !p.chain.unwrap().target.is_empty() {
        state["players"][1]["hand"] = json!([KILL]);
        if target_chain::combat_filter(p.chain.unwrap().target) {
            state["players"][1]["battlefield"].as_array_mut().unwrap().push(json!("Window Fighter"));
            if p.chain.unwrap().target=="Creature.Green+blockingSource" {
                state["players"][1]["battlefield"].as_array_mut().unwrap().push(json!("Window Green"));
            }
        }
        if p.chain.unwrap().event == "target_death" {
            state["players"][0]["hand"] = json!([p.name,KILL,"Window Fade"]);
        }
        if p.chain.unwrap().target.ends_with(",Planeswalker") {
            for side in 0..2 {
                state["players"][side]["battlefield"].as_array_mut().unwrap().push(json!("Module Walker"));
            }
        }
        if target_chain::restricted(p.chain.unwrap().target) || p.chain.unwrap().target.contains("powerLE") || matches!(p.chain.unwrap().target,"Djinn,Efreet"|"Creature.Elf,Creature.Soldier") {
            for i in 0..2 {
                state["players"][i]["battlefield"].as_array_mut().unwrap().push(json!(GIANT));
            }
        }
        if p.chain.unwrap().event=="continuous" {
            for i in 0..2 {
                state["players"][i]["battlefield"].as_array_mut().unwrap().push(json!("Universal Automaton"));
            }
        }
        if p.chain.unwrap().ops[0].0 == "TargetDiscard" {
            state["players"][1]["hand"] = json!([KILL,BEAR,RIDER,RELIC,RITE]);
        }
        if p.chain.unwrap().target.starts_with("Yard:") {
            yard_wave::setup(&mut state, empty);
        }
        if p.chain.unwrap().ops[0].0 == "Recover" {
            let pool = json!([BEAR,RIDER,RELIC,RITE,"Forest",KILL,GAIN,BEAR,RIDER,RELIC,RITE,"Forest",KILL,GAIN]);
            if !empty {
                state["players"][0]["graveyard"] = pool.clone();
            }
            state["players"][1]["graveyard"] = pool;
            state["players"][1]["hand"] = json!(["Module Exile"]);
        }
        for name in [RITE, RELIC, "Island"] {
            state["players"][1]["battlefield"].as_array_mut().unwrap().push(json!(name));
        }
    }
    if combat_batch::example(p.chain.unwrap().target).is_some() {
        for side in 0..2 {
            for &sample in combat_batch::SAMPLES {
                // Every friendly land is part of the exact mana budget in activate().
                if side == 0 && sample == "Probe Gate" { continue; }
                state["players"][side]["battlefield"].as_array_mut().unwrap().push(json!(sample));
            }
        }
    }
    let g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
    assert!(g.stack.is_empty());
    g
}
fn find(g: &Game, name: &str, seat: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name && g.obj(id).controller == seat)
        .unwrap()
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..80 {
        if done(g) {
            return;
        }
        assert!(g.stack.is_empty(), "unanticipated trigger");
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("event timeout")
}
fn resolve(g: &mut Game) {
    let len = g.stack.len();
    assert!(len > 0);
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("unexpected decision {:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}
fn play(g: &mut Game, seat: PlayerId, target: Option<ObjectId>) {
    let card = g.player(seat).hand[0];
    let action = if g.obj(card).card.name == "Forest" {
        g.legal_actions_of_card(seat, card)
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. }))
            .unwrap()
    } else {
        Action::cast(card, target.into_iter().map(Target::Object).collect())
    };
    g.submit(seat, action).unwrap();
}
fn stats(g: &Game, id: ObjectId) -> [i32; 3] {
    let view = g.card_view(id);
    [
        view.power.unwrap_or_default(),
        view.toughness.unwrap_or_default(),
        g.obj(id)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or_default(),
    ]
}
fn check(mut g: Game, p: &Printing, source: ObjectId, below: usize, should: bool) {
    let chain = p.chain.unwrap();
    assert_eq!(g.stack.len(), below + usize::from(should), "trigger count");
    if !should {
        return;
    }
    let top = g.stack.last().unwrap();
    assert_eq!(top.source, source);
    assert_eq!(
        top.ctx.more.as_ref().is_some_and(|m| m.triggered),
        chain.event != "spell"
    );
    let base = stats(&g, source);
    let mut expected = base;
    let mut player = [[0i32; 3]; 2];
    for &(op, x, y) in chain.ops {
        for (i, n) in [x, y].into_iter().enumerate() {
            match op {
                "GainLife" => player[i][0] += n,
                "LoseLife" | "DealDamage" => player[i][0] -= n,
                "Draw" => player[i][1] += n,
                "Mill" => player[i][2] += n,
                "Pump" | "PutCounter" => expected[i] += n,
                _ => panic!("unexpected operation {op}"),
            }
        }
        if op == "PutCounter" {
            expected[2] += x;
        }
    }
    let before = g.clone();
    resolve(&mut g);
    assert_eq!(g.stack.len(), below, "chain left unresolved instructions");
    for (i, id) in [A, B].into_iter().enumerate() {
        let a = before.player(id);
        let b = g.player(id);
        let [life, draw, mill] = player[i];
        assert_eq!(b.life - a.life, life, "life seat {i}");
        assert_eq!(
            b.hand.len() as i32 - a.hand.len() as i32,
            draw,
            "hand seat {i}"
        );
        assert_eq!(
            a.library.len() as i32 - b.library.len() as i32,
            draw + mill,
            "library seat {i}"
        );
        assert_eq!(
            b.graveyard.len() as i32 - a.graveyard.len() as i32,
            mill + i32::from(i == 0 && chain.event == "spell"),
            "graveyard seat {i}"
        );
    }
    if g.battlefield.contains(&source) {
        assert_eq!(stats(&g, source), expected, "body and counters");
        if chain.ops.iter().any(|e| e.0 == "Pump") {
            let turn = g.turn;
            advance(&mut g, |c| c.turn > turn);
            assert!(g.battlefield.contains(&source));
            assert_eq!(stats(&g, source), base, "end of turn");
        }
    }
}
fn verify(db: &mut CardDb, p: &Printing) {
    if component_cases::verify(db,p) { return; }
    if let Some(route)=quantity::path(p){return quantity::verify(db,p,route);}
    if let Some(id)=p.chain.unwrap().target.strip_prefix("Frontier") {
        return frontier::verify(db,p,id.parse().unwrap());
    }
    let event = p.chain.unwrap().event;
    if matches!(p.chain.unwrap().target, "AwakenX"|"Insight"|"Freyalise"|"SpawnCast"|"Angels"|"Mimic"|"Specimen"|"Fury"|"Predation"|"Monk"|"Inspiration"|"Shelter"|"Smashing"|"Vision"|"Eruption"|"Ray"|"Symbiosis"|"Valakut"|"Teachings"|"Endures"|"Eiganjo"|"Otawara"|"Sokenzan"|"Takenuma"|"Headquarters"|"Arbor"|"Orchard"|"Forum"|"Crater"|"Pool"|"Shelters"|"Arena"|"Gond"|"Bandit"|"Primal"|"Tower") && (p.modal.is_some() || matches!(event,"channel"|"special_land")) {return land_wave::verify(db,p);}
    if event == "combat_batch" { return combat_batch::verify(db,p); }
    if event == "zone_batch" { return zone_batch::verify(db,p); }
    if event == "limited_window" { return limited_windows::verify(db,p); }
    if event == "scenarios171" {return scenarios171::verify(db,p);}
    if event == "pairs168" {return pairs168::verify(db,p);}
    if event == "pairs167" {
        if p.chain.unwrap().target == "Crew" { batch81::crew(db,p); }
        return single166::verify(db,p);
    }
    if event == "single166" { return single166::verify(db,p); }
    if event == "review165" { return review165::verify(db,p); }
    if event == "dig_wave" { return dig_wave::verify(db,p); }
    if event == "range_spell" { return range_spells::verify(db,p); }
    if event == "search_wave" { return search_wave::verify(db,p,false); }
    if event == "flashback_spell" { return flashback::verify(db,p); }
    if event == "token_event" { return token_spell::verify(db,p); }
    if event == "repeat_token" { return repeat_token::verify(db, p); }
    if event == "combat_window" { return combat_window::verify(db, p); }
    if event=="zone_windows" {return branches105::verify(db,p);}
    if event=="more_actions" {return mix104::verify(db,p);}
    if event=="branches103" {return actions103::verify(db,p);}
    if event=="combined102" {return skills102::verify(db,p);}
    if matches!(event,"cast_timing"|"timed_mana") { return alternatives101::verify(db,p); }
    if matches!(event,"upkeep_cost"|"extra_payment") { return upkeep100::verify(db,p); }
    if event=="keyword_choice" { return events99::verify(db,p); }
    if p.modal.is_some() && matches!(p.name,"Hagra Mauling"|"Kabira Takedown"|"Spikefield Hazard"|"Boggart Trawler"|"Umara Wizard"
        |"Blackbloom Rogue"|"Glasswing Grace"|"Legion Leadership"|"Malakir Rebirth"|"Revitalizing Repast"|"Sea Gate Restoration"|"Song-Mad Treachery"|"Strength of the Harvest"
        |"Khalni Ambush"|"Bridgeworks Battle"|"Stump Stomp") {
        return spell_land::verify(db,p);
    }
    if event=="land_mana" {return land_mana::verify(db,p);}
    if event=="costed_mana" { return complex_mana::verify(db,p); }
    if event=="nonland" && p.chain.unwrap().target=="Crew" { return batch81::crew(db,p); }
    if event=="nonland" { return batch76::verify(db,p); }
    if event=="target_activate" && p.script.contains("ActivationLimit$ ") {
        target_chain::check_limit(db,p);
    }
    if event=="target_activate" && p.script.contains("PayLife<") {
        let short=fixture(db,p,A,p.name,true,true);
        assert!(!short.legal_actions_of_card(A,find(&short,p.name,A)).iter().any(|a|matches!(a,Action::Activate{..})));
    }
    if p.chain.unwrap().ops[0].0 == "Recover" || (p.chain.unwrap().target.starts_with("Yard:") && event!="target_death") {
        // Only the opponent has matching cards. Creature spells remain castable.
        let mut empty = fixture(db,p,A,p.name,true,true);
        let card = empty.player(A).hand[0];
        match event {
            "target_enter" => {
                empty.submit(A,Action::cast(card,vec![])).unwrap();
                resolve(&mut empty);
                assert!(empty.stack.is_empty() && !matches!(empty.pending(),Decision::PickTargets{..}));
                find(&empty,p.name,A);
            },
            "target_activate" => assert!(!empty.legal_actions_of_card(A,find(&empty,p.name,A)).iter().any(|a| matches!(a,Action::Activate{..}))),
            "target_spell" => assert!(!empty.legal_actions_of_card(A,card).iter().any(|a| matches!(a,Action::Cast{..}))),
            _ => panic!("unverified recovery"),
        }
    }
    let mut cast = setup(db, p, A, p.name, true);
    if event=="continuous" || event=="mana_source" {
        return target_chain::verify_permanent(cast,p);
    }
    if !p.chain.unwrap().target.is_empty() {
        return target_chain::verify(cast, p);
    }
    let land = *cast
        .battlefield
        .iter()
        .find(|&&x| {
            cast.obj(x).controller == A
                && matches!(
                    cast.obj(x).card.name.as_str(),
                    "Forest" | "Mountain" | "Island" | "Plains" | "Swamp"
                )
        })
        .unwrap();
    let mut short = cast.clone();
    std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
    let spell_id = short.player(A).hand[0];
    assert!(
        short
            .check_action(A, &Action::cast(spell_id, vec![]))
            .is_err(),
        "one mana short"
    );
    play(&mut cast, A, None);
    assert_eq!(cast.stack.len(), 1);
    let spell = cast.stack[0].source;
    if event == "spell" {
        return check(cast, p, spell, 0, true);
    }
    resolve(&mut cast);
    let body = find(&cast, p.name, A);
    if let Some((power, toughness)) = cast.obj(body).card.pt {
        assert_eq!(
            stats(&cast, body),
            [power, toughness, 0],
            "changed before resolution"
        );
    }
    assert_eq!(
        cast.stack.len(),
        usize::from(
            event == "enter_self"
                || (event == "enter_mine" && cast.card_view(body).power.is_some())
        ),
        "own entry"
    );
    if event == "enter_self" {
        return check(cast, p, body, 0, true);
    }
    if event == "dies_self" {
        for target in [BEAR, p.name] {
            let mut g = setup(db, p, A, KILL, false);
            let source = find(&g, p.name, A);
            let victim = find(&g, target, A);
            play(&mut g, A, Some(victim));
            resolve(&mut g);
            assert!(!g.battlefield.contains(&victim));
            check(g, p, source, 0, target == p.name);
        }
    } else if event.starts_with("enter_") || event.starts_with("dies_") {
        let death = event.starts_with("dies_");
        for seat in [A, B] {
            for &test in if death {
                &[KILL][..]
            } else {
                &[BEAR, "Forest"][..]
            } {
                let mut g = setup(db, p, if death { A } else { seat }, test, false);
                let id = find(&g, p.name, A);
                let victim = death.then(|| find(&g, BEAR, seat));
                play(&mut g, if death { A } else { seat }, victim);
                if test != "Forest" {
                    resolve(&mut g)
                }
                let fires = match event.split_once('_').unwrap().1 {
                    "land" => test == "Forest" && seat == A,
                    "other" | "any" => test != "Forest",
                    "mine" | "ally" => test != "Forest" && seat == A,
                    "enemy" => test != "Forest" && seat == B,
                    _ => unreachable!(),
                };
                check(g, p, id, 0, fires);
            }
        }
    } else if event == "gain" || event.starts_with("cast_") {
        for seat in [A, B] {
            for name in [BEAR, RELIC, RITE, GAIN, CANTRIP] {
                let mut g = setup(db, p, seat, name, false);
                let id = find(&g, p.name, A);
                play(&mut g, seat, None);
                let expected = seat == A
                    && match event {
                        "cast_noncreature" => name != BEAR,
                        "cast_spell" => name == GAIN || name == CANTRIP,
                        "cast_all" => true,
                        "cast_artifact" => name == RELIC,
                        "cast_enchantment" => name == RITE,
                        "cast_creature" => name == BEAR,
                        "gain" => name == GAIN,
                        _ => unreachable!(),
                    };
                if event == "gain" {
                    resolve(&mut g);
                }
                check(g, p, id, usize::from(event != "gain"), expected);
            }
        }
    } else if event == "upkeep" {
        for active in [A, B] {
            let mut g = setup(db, p, active, BEAR, false);
            let source = find(&g, p.name, A);
            advance(&mut g, |g| g.active != active && g.step == Step::Upkeep);
            check(g, p, source, 0, active == B);
        }
    } else if event == "taps" {
        for name in [BEAR, p.name] {
            let mut g = setup(db, p, A, TAP, false);
            let id = find(&g, p.name, A);
            let target = find(&g, name, A);
            play(&mut g, A, Some(target));
            resolve(&mut g);
            assert!(g.obj(target).tapped);
            check(g, p, id, 0, name == p.name);
        }
    } else {
        assert!(matches!(event, "attack" | "blocked" | "blocks"));
        let (att, def) = if event == "blocks" { (B, A) } else { (A, B) };
        for yes in [false, true] {
            let mut g = setup(db, p, att, BEAR, false);
            let id = find(&g, p.name, A);
            let attacker = if att == A && (yes || event == "blocked") {
                id
            } else {
                find(&g, BEAR, att)
            };
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                att,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(def))],
                },
            )
            .unwrap();
            if event == "attack" {
                check(g, p, id, 0, yes);
                continue;
            }
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            let blocker = if def == A { id } else { find(&g, RIDER, def) };
            let blocks = if yes {
                vec![(blocker, attacker)]
            } else {
                vec![]
            };
            g.submit(def, Action::DeclareBlockers { blocks }).unwrap();
            check(g, p, id, 0, yes);
        }
    }
}

#[test]
fn event_and_effects() {
    let mut db = catalog_db(&[
        "Name:Dig Tribes\nManaCost:R\nTypes:Creature Dinosaur Pirate Mount Elemental Kithkin Merfolk Ninja\nPT:1/1",
        "Name:Dig Snow\nManaCost:1\nTypes:Snow Artifact",
        "Name:Wave Shrine\nManaCost:1\nTypes:Enchantment Shrine",
        "Name:Wave Cave\nManaCost:no cost\nTypes:Land Cave",
        "Name:Window Blue Tapper\nManaCost:U\nTypes:Creature Human\nPT:1/1\nA:AB$ Tap | Cost$ T | ValidTgts$ Creature",
        "Name:Pair Victim\nManaCost:0\nTypes:Creature Bird\nPT:0/1\nK:Flying",
        "Name:Scepter of Empires\nManaCost:3\nTypes:Artifact",
        "Name:Throne of Empires\nManaCost:4\nTypes:Artifact",
        "Name:Limited Goblin\nManaCost:R\nTypes:Creature Goblin\nPT:2/2",
        "Name:Limited Large\nManaCost:3 G\nTypes:Creature Beast\nPT:4/4",
        "Name:Trial Ember\nManaCost:0\nColors:red\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 2",
        "Name:Limited Damage\nManaCost:0\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 2",
        "Name:Window Fade\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Creature | Origin$ Battlefield | Destination$ Exile",
        "Name:Window Green\nManaCost:G\nTypes:Creature Beast\nPT:1/9",
        "Name:Sample Wall\nManaCost:G\nTypes:Creature Wall\nPT:0/4\nK:Defender",
        "Name:Sample Sword\nManaCost:1\nTypes:Artifact Equipment",
        "Name:Window Three\nManaCost:3\nTypes:Creature Bear\nPT:1/3",
        "Name:Window Four\nManaCost:4\nTypes:Creature Bear\nPT:1/4",
        "Name:Window Walker\nManaCost:4\nTypes:Planeswalker Test\nLoyalty:5",
        "Name:Window Fighter\nManaCost:W\nTypes:Creature Soldier\nPT:1/12",
        "Name:Window White\nManaCost:W\nTypes:Creature Human\nPT:3/9",
        "Name:Window Black\nManaCost:B\nTypes:Creature Human\nPT:3/9",
        "Name:Window Elf\nManaCost:G\nTypes:Creature Elf\nPT:3/9",
        "Name:Window Tapper\nManaCost:0\nTypes:Artifact\nA:AB$ Tap | Cost$ T | ValidTgts$ Creature",
        "Name:Module Generic\nManaCost:1\nTypes:Creature Bear\nPT:1/1",
        "Name:Module Multi\nManaCost:W G\nTypes:Creature Bear\nPT:1/1",
        "Name:Module Green\nManaCost:G\nTypes:Creature Bear\nPT:1/1",
        "Name:Module Elemental\nManaCost:G\nTypes:Creature Elemental\nPT:1/1",
        "Name:Module Assassin\nManaCost:G\nTypes:Creature Assassin\nPT:1/1",
        "Name:Module Gate\nManaCost:no cost\nTypes:Land Gate\nR:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ ETBTapped | ReplacementResult$ Updated | Description$ This land enters tapped.\nSVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True\nA:AB$ Mana | Cost$ T | Produced$ G",
        "Name:Module Sorcery\nManaCost:1\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 1",
        "Name:Module Test Spell\nManaCost:1\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
        "Name:Module Counter\nManaCost:0\nTypes:Instant\nA:SP$ Counter | TargetType$ Spell | ValidTgts$ Card",
        "Name:Module Lord\nManaCost:1\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature | AddPower$ 1 | AddToughness$ 1",
        "Name:Module Cost\nManaCost:4\nTypes:Artifact",
        "Name:Module Dual\nManaCost:0\nTypes:Enchantment Creature Bear\nPT:1/1",
        "Name:Module Wizard\nManaCost:0\nTypes:Creature Wizard\nPT:1/2",
        "Name:Probe Snow\nManaCost:U\nTypes:Snow Creature Elf\nPT:1/1\nK:Flying",
        "Name:Probe Enemy\nManaCost:B\nTypes:Creature Vampire Assassin Spirit\nPT:2/3",
        "Name:Probe Red\nManaCost:R\nTypes:Creature Angel\nPT:4/2",
        "Name:Probe Big\nManaCost:5\nTypes:Artifact\n",
        "Name:Probe Gate\nManaCost:no cost\nTypes:Land Gate",
        "Name:Payment Goblin\nManaCost:0\nTypes:Creature Goblin\nPT:1/1",
        "Name:Payment Dwarf\nManaCost:0\nTypes:Creature Dwarf\nPT:1/1",
        "Name:Payment Beast\nManaCost:0\nTypes:Creature Beast\nPT:1/1",
        "Name:Payment Elemental\nManaCost:0\nTypes:Creature Elemental\nPT:1/1",
        "Name:Helper Warrior\nManaCost:0\nTypes:Creature Warrior\nPT:1/1",
        "Name:Zone Human\nManaCost:0\nTypes:Creature Human Pirate\nPT:1/1",
        "Name:Zone Merfolk\nManaCost:0\nTypes:Creature Merfolk Kithkin\nPT:2/1",
        "Name:Zone Villain\nManaCost:0\nTypes:Creature Villain\nPT:3/3",
        "Name:Zone Legend\nManaCost:0\nTypes:Legendary Creature Elf\nPT:1/2",
        "Name:Zone Exile\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Permanent | Origin$ Battlefield | Destination$ Exile",
        "Name:Helper Dinosaur\nManaCost:0\nTypes:Creature Dinosaur\nPT:1/1",
        "Name:Trial Land Aura\nManaCost:0\nTypes:Enchantment Aura\nK:Enchant:Land\nOracle:Enchant land",
        "Name:Trial White\nManaCost:W\nTypes:Snow Creature Human Knight Warrior Wizard Soldier Citizen\nPT:2/9",
        "Name:Trial Green\nManaCost:2 G\nTypes:Snow Creature Zombie Mount Fungus\nPT:3/9\nK:Landwalk:Island",
        "Name:Trial Black\nManaCost:B\nTypes:Creature Assassin Elf\nPT:2/9",
        "Name:Trial Payment\nManaCost:R R W\nTypes:Artifact Creature Atog Zombie Soldier\nPT:5/9",
        "Name:Trial Gate\nManaCost:no cost\nTypes:Land Gate",
        "Name:Trial Saga\nManaCost:1\nTypes:Enchantment Saga",
        "Name:Trial Chandra\nManaCost:R\nTypes:Planeswalker Chandra\nLoyalty:5",
        "Name:Trial Flash\nManaCost:2 U\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
        "Name:Yard Three\nManaCost:3\nTypes:Creature Bear\nPT:2/2",
        "Name:Yard Four\nManaCost:4\nTypes:Creature Bear\nPT:3/3",
        "Name:Yard One\nManaCost:1\nTypes:Artifact",
        "Name:Yard Two\nManaCost:2\nTypes:Artifact",
        "Name:Yard Arcane\nManaCost:1\nTypes:Instant Arcane\nA:SP$ Draw | NumCards$ 1",
        "Name:Yard Tribes\nManaCost:1\nTypes:Creature Zombie Elf Knight Goblin\nPT:1/1",
        "Name:Module Bear\nManaCost:0\nTypes:Creature Bear\nPT:0/9",
        "Name:Module Spirit3\nManaCost:3\nTypes:Creature Spirit\nPT:1/1",
        "Name:Module Spirit4\nManaCost:4\nTypes:Creature Spirit\nPT:1/1",
        "Name:Module Flash\nManaCost:1 U\nTypes:Creature Spirit\nPT:1/1\nK:Flash",
        "Name:Module Spirit5\nManaCost:5\nTypes:Creature Spirit\nPT:1/1",
        "Name:Module Spirit6\nManaCost:6\nTypes:Creature Spirit\nPT:1/1",
        "Name:Module Spirit7\nManaCost:7\nTypes:Creature Spirit\nPT:1/1",
        "Name:Module Spirit8\nManaCost:8\nTypes:Creature Spirit\nPT:1/1",
        "Name:Module Spirit9\nManaCost:9\nTypes:Creature Spirit\nPT:1/1",
        "Name:Module Walker\nManaCost:1\nTypes:Planeswalker Test\nLoyalty:10",
        "Name:Module Giant\nManaCost:W U B R G\nTypes:Creature Giant\nPT:5/9\nK:Changeling",
        "Name:Module Rider\nManaCost:0\nTypes:Artifact Creature Bird\nPT:0/9\nK:Flying\nK:Horsemanship",
        "Name:Module Growth\nManaCost:0\nTypes:Instant\nA:SP$ Pump | ValidTgts$ Creature | NumAtt$ +3 | NumDef$ +3",
        "Name:Module Clear\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Creature",
        "Name:Module Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
        "Name:Module Evict\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Exile | ValidTgts$ Permanent",
        "Name:Module Exile\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Card | TgtZone$ Graveyard | Origin$ Graveyard | Destination$ Exile",
        "Name:Module Rite\nManaCost:0\nTypes:Enchantment",
        "Name:Trial Discard\nManaCost:0\nTypes:Instant\nA:SP$ Discard | Defined$ You | NumCards$ 1",
        "Name:Module Relic\nManaCost:0\nTypes:Artifact",
        "Name:Module Gain\nManaCost:0\nTypes:Sorcery\nA:SP$ GainLife | LifeAmount$ 3",
        "Name:Module Instant\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
        "Name:Module Tap\nManaCost:0\nTypes:Instant\nA:SP$ Tap | ValidTgts$ Creature",
    ]);
    let mut failed = Vec::new();
    let mut total = 0;
    for p in CARDS.iter().filter(|p| p.chain.is_some_and(|c|c.event!="play_entry")) {
        total += 1;
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| verify(&mut db, p))).is_err() {
            eprintln!("FAILED_PROFILE\t{}", p.name);
            failed.push(p.name);
        } else {
            support::record(p.name);
        }
    }
    println!("Checked {total} modular cards");
    assert!(failed.is_empty(), "{failed:?}");
}
