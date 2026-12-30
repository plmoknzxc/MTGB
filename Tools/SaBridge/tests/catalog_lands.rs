#[path="support/scenarios171.rs"]
mod scenarios171;
mod support;

use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId};
use serde_json::json;

use mtgb_sa::*;
const A: PlayerId = PlayerId(0);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("expected priority, got {:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

// Compute expected output from the printed rules independently of the activated ability.
fn expected(oracle: &str) -> Vec<[u32; 6]> {
    let mut out = Vec::new();
    for rule in oracle.split("Add ").skip(1) {
        let add = rule.split('.').next().unwrap();
        if add.contains("}{") {
            out.push(
                ["{W}", "{U}", "{B}", "{R}", "{G}", "{C}"]
                    .map(|symbol| add.matches(symbol).count() as u32),
            );
            continue;
        }
        for (i, symbol) in ["{W}", "{U}", "{B}", "{R}", "{G}", "{C}"]
            .iter()
            .enumerate()
        {
            let mut amount = add.matches(symbol).count() as u32;
            if add == "one mana of any color" && i < 5 {
                amount = 1;
            }
            if add == "three mana of any one color" && i < 5 {
                amount = 3;
            }
            if amount == 0 {
                continue;
            }
            let mut row = [0; 6];
            row[i] = amount;
            out.push(row);
        }
    }
    out.sort();
    out
}

#[test]
fn automatic_payment_counts_all_units_from_one_activation() {
    let mut db = catalog_db(&[
        "Name:Fixture Gear One\nManaCost:1\nTypes:Artifact Equipment\nA:AB$ GainLife | Cost$ 1 | LifeAmount$ 1",
        "Name:Fixture Gear Two\nManaCost:2\nTypes:Artifact Equipment\nA:AB$ GainLife | Cost$ 2 | LifeAmount$ 1",
    ]);
    let mut tested = 0;
    for p in CARDS {
        if matches!(p.name,"A-Thran Portal"|"A-Base Camp") {
            peak_mana(&mut db,p.name);
            support::record(p.name);
            tested+=1;
            continue;
        }
        // James cannot pay for spells. atlas_activated tests the restricted mana on a Clue.
        if p.name == "James, Wandering Dad" { continue; }
        let oracle = p
            .face_script(false)
            .lines()
            .find_map(|s| s.strip_prefix("Oracle:"))
            .unwrap_or("");
        if !p.script.contains("A:AB$ Mana ") || !oracle.contains("{T}: Add ") {
            continue;
        }
        if p.chain.is_some_and(|c| c.event=="costed_mana" && c.cost=="x") {
            let mut db=catalog_db(&["Name:X Trial\nManaCost:X\nTypes:Artifact"]);
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
                "players":[{"battlefield":[p.name],"hand":["X Trial"]},{}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let id=g.battlefield[0];
            for x in 1..=5 {
                let mut copy=g.clone();
                let mut cast=Action::cast(g.player(A).hand[0],vec![]);
                if let Action::Cast{choices,..}=&mut cast {choices.x=x;}
                assert_eq!(copy.submit(A,cast).is_ok(),x<=4);
                if x<=4 {
                    assert!(copy.obj(id).tapped);
                    assert_eq!(copy.player(A).pool.counts()[5],4-x as u32);
                }
            }
            support::record(p.name);
            tested+=1;
            continue;
        }
        let output = expected(oracle);
        let [row] = output.as_slice() else { continue };
        let amount = row.iter().sum::<u32>();
        if amount < 2
            || oracle.contains(", {T}:") // activation also costs mana
            || row.iter().filter(|&&v| v > 0).count() > 1
            || p.returns_land()
            || oracle.starts_with("{1}, {T}:")
        {
            continue;
        }
        if p.name == "Endrider Catalyzer" {
            let g = racing_sources(&mut db, p.name);
            for (cost, spell) in [(1, "Sol Ring"), (2, "Mind Stone")] {
                let mut branch = g.clone();
                let c = *g.player(A).hand.iter().find(|&&c| g.obj(c).card.name == spell).unwrap();
                branch.submit(A, Action::cast(c, vec![])).unwrap();
                assert_eq!(branch.battlefield.iter().filter(|&&s| {
                    branch.obj(s).card.name == p.name && branch.obj(s).tapped
                }).count(), 1);
                assert_eq!(branch.player(A).pool.counts(), [0,0,0,2-cost,0,0]);
                assert_eq!(branch.player(A).life, 20);
            }
            tested += 1;
            continue;
        }
        let color = row.iter().position(|&n| n > 0).unwrap();
        if matches!(p.name,"Lavinia, Foil to Conspiracy"|"Witch Engine") {
            // Neither source can automatically pay for a main-phase spell.
            // The active scenarios check the legal timing and control change.
            let fixture=serde_json::from_value(json!({"name":p.name,"players":[
                {"hand":["Mind Stone"],"battlefield":[p.name]},{}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let g=scenario::build(&mut db,&fixture).unwrap();
            assert!(g.check_action(A,&Action::cast(g.player(A).hand[0],vec![])).is_err());
            assert!(g.legal_mana_actions(A,&|_|true).is_empty());
            continue;
        }
        tested += 1;
        for (spell, cost) in [("Mind Stone", 2), ("Sol Ring", 1)] {
            // With only one source SA can fall back to a different plan. Two
            // copies expose spending a whole second activation unnecessarily.
            let count = if p.name == "Temple of the False God" {
                5
            } else if p.script.contains("Types:Legendary ") {
                1
            } else {
                2
            };
            let gear = if cost == 1 { "Fixture Gear One" } else { "Fixture Gear Two" };
            let activated = p.script.contains("RestrictValid$ Activated.Artifact") || matches!(p.name, "Pit Automaton" | "The Enigma Jewel");
            let equipment = p.script.contains("RestrictValid$ Spell.Dwarf,Spell.Equipment,Spell.Saga")
                || p.script.contains("RestrictValid$ Spell.Aura,Spell.Equipment");
            let mut field = vec![p.name;count];
        if p.name == "Circle of Elders" {
            field.extend(["Rumbling Baloth"; 2]); // Meet formidable before testing automatic payment.
        }
            if activated { field.push(gear); }
            let fixture = serde_json::from_value(json!({
                "name":p.name,
                "players":[{"hand":[spell,gear],"battlefield":field,"graveyard":if p.chain.is_some_and(|c|c.target=="Behold"){vec!["Llanowar Elves"]}else{vec![]},"library":["Forest"]},
                           {"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            }))
            .unwrap();
            let mut g = scenario::build(&mut db, &fixture).unwrap();
            let card = g.player(A).hand[0];
            let action = if activated || equipment {
                // Unrestricted artifacts must be rejected before tapping any source.
                assert!(g.check_action(A, &Action::cast(card, vec![])).is_err());
                if activated {
                    let id = *g.battlefield.iter().find(|&&id|g.obj(id).card.name==gear).unwrap();
                    g.legal_actions_of_card(A,id).into_iter().find(|a| matches!(a,Action::Activate{..})).unwrap()
                } else {
                    Action::cast(g.player(A).hand[1], vec![])
                }
            } else { Action::cast(card, vec![]) };
            g.submit(A, action)
                .unwrap_or_else(|e| panic!("{}: {e}", p.name));
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
                1,
                "{}",
                p.name
            );
            let mut remaining = [0; 6];
            remaining[color] = amount - cost;
            assert_eq!(
                g.player(A).pool.counts(),
                remaining,
                "{} paying for {spell}",
                p.name
            );
            assert_eq!(
                g.player(A).life,
                match p.name {"Ancient Tomb"=>18,"The Great Henge"=>22,_=>20},
                "{}",
                p.name
            );
        }
    }
    assert!(tested >= 15);
    eprintln!("Multiple mana per activation: {tested} sources");
}

// Modal utility lands need their entry trigger and the separate mana choices
// checked before testing the printed activated abilities in leap_resolution.
fn leap_mana(db:&mut CardDb,p:&Printing){
 let play=|db:&mut CardDb,field:Vec<&str>|{
  let f=serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":field,"hand":[p.name],"library":["Forest","Island"]},{"library":["Forest","Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
  let mut g=scenario::build(db,&f).unwrap();
  let card=g.player(A).hand[0];
  let action=g.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::PlayLand{..})).unwrap();
  g.submit(A,action).unwrap();
  let source=*g.battlefield.last().unwrap();
  assert_eq!(g.obj(source).card.name,p.name);
  (g,source)
 };
 if p.name=="Castle Embereth"{
  let (g,id)=play(db,vec!["Plains"]);
  assert!(g.obj(id).tapped);
 }
 let (mut g,id)=play(db,vec!["Mountain"]);
 if matches!(p.name,"Yavimaya, Cradle of Growth"|"Urborg, Tomb of Yawgmoth"){
   let (kind,mana)=if p.name.starts_with("Yavimaya"){("Forest","{G}")}else{("Swamp","{B}")};
   for &src in &g.battlefield{
    let types=&g.characteristics(src).types;
    assert!(types.has_subtype(kind));
    if src!=id{assert!(types.has_subtype("Mountain"));}
    let mut produced=Vec::new();
    for action in g.legal_mana_actions(A,&|s|s==src){
      let mut h=g.clone();h.submit(A,action).unwrap();
      assert!(h.obj(src).tapped);
      produced.push(h.player(A).pool.counts());
    }
    produced.sort();
    assert_eq!(produced,expected(&format!("Add {mana}.{}",if src==id{""}else{"Add {R}."})));
   }
   return
 }
 let energy=mtg_engine::card::CounterKind::Named("ENERGY".into());
 let hub=p.name=="Aether Hub";
 if hub {
  assert_eq!(g.player_counter(A,&energy),0);
  assert_eq!(g.stack.len(),1);pass(&mut g);pass(&mut g);assert_eq!(g.player_counter(A,&energy),1);
 }
 let tapped=p.name=="Krosan Verge";
 assert_eq!(g.obj(id).tapped,tapped,"{}",p.name);
 if tapped{
  assert!(g.legal_mana_actions(A,&|s|s==id).is_empty());
  for _ in 0..130 {
   if g.turn>4&&g.active==A&&matches!(g.pending(),Decision::Priority{player:A})&&!g.obj(id).tapped{break}
   let(w,a)=scenario::default_answer(&g).unwrap();g.submit(w,a).unwrap();
  }
 }
 let mut produced=Vec::new();
 for action in g.legal_mana_actions(A,&|s|s==id){
   let mut branch=g.clone();
   branch.submit(A,action).unwrap();
   assert!(branch.obj(id).tapped);
   let counts=branch.player(A).pool.counts();
   if hub{assert_eq!(branch.player_counter(A,&energy),i32::from(counts[5]==1));}
   if p.name=="Forbidden Orchard"{
     for _ in 0..15 {
      if branch.stack.is_empty()&&matches!(branch.pending(),Decision::Priority{..}){break}
      let(w,a)=scenario::default_answer(&branch).unwrap();branch.submit(w,a).unwrap();
     }
     assert!(branch.battlefield.iter().any(|&o|branch.obj(o).token && branch.obj(o).controller==PlayerId(1)&&branch.characteristics(o).types.has_subtype("Spirit")));
   }
   produced.push(counts);
 }
 produced.sort();
 let rules=p.script.split_once("Oracle:").unwrap().1;
 let expected=expected(rules);
 assert!(!expected.is_empty());
 assert_eq!(produced,expected,"{}",p.name);
 if p.name=="Cascading Cataracts"{
   let (g,id)=play(db,vec!["Forest";5]);
   let mut filtered=false;
   for a in g.legal_mana_actions(A,&|s|s==id){
    if matches!(a,Action::ActivateMana{index:1,..}){
      let mut h=g.clone();h.submit(A,a).unwrap();
      for _ in 0..6{
        if matches!(h.pending(),Decision::Priority{..}){break}
        let(w,choice)=scenario::default_answer(&h).unwrap();
        h.submit(w,choice).unwrap();
      }
      assert_eq!(h.player(A).pool.counts().iter().sum::<u32>(),5);
      assert!(h.battlefield.iter().all(|&o|h.obj(o).tapped));
      filtered=true;
    }
   }
   assert!(filtered);
 }
}

fn variable_mana_source(db: &mut CardDb, name: &str) {
    use mtg_engine::decision::Purpose;
    let color = match name {
        "White Mana Battery" => 0,
        "Blue Mana Battery" => 1,
        "Black Mana Battery" => 2,
        "Red Mana Battery" => 3,
        "Green Mana Battery" => 4,
        "Kyren Toy" | "Metalworker" => 5,
        _ => panic!("unknown variable source {name}"),
    };
    let battery = name != "Metalworker";
    let mut g = scenario::build(db, &serde_json::from_value(json!({
        "name":name,
        "players":[
            {"hand":[name,"Memnite","Memnite"],"battlefield":vec!["Forest";6],"library":["Island","Island","Island"]},
            {"library":["Island","Island","Island"]}
        ],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap()).unwrap();
    g.submit(A, Action::cast(g.player(A).hand[0], vec![])).unwrap();
    pass(&mut g);
    pass(&mut g);
    let src = *g.battlefield.iter().find(|&&id| g.obj(id).card.name == name).unwrap();
    // Charge twice on successive turns, or wait out summoning sickness.
    for round in 1..=if battery { 2 } else { 1 } {
        if battery {
            let charge = g.legal_actions_of_card(A, src).into_iter()
                .find(|a| matches!(a, Action::Activate { index: 0, .. })).unwrap();
            g.submit(A, charge).unwrap();
            pass(&mut g);
            pass(&mut g);
            assert_eq!(g.obj(src).counters.values().sum::<i32>(), round);
        }
        let turn = g.turn;
        for _ in 0..64 {
            if g.turn > turn && g.active == A && g.step == mtg_engine::Step::Main1
                && matches!(g.pending(), Decision::Priority { player: A }) { break; }
            let (player, action) = scenario::default_answer(&g).unwrap();
            g.submit(player, action).unwrap();
        }
        assert!(g.turn > turn && g.active == A && g.step == mtg_engine::Step::Main1);
    }
    let actions = g.legal_mana_actions(A, &|id| id == src);
    assert_eq!(actions.len(), 1);
    for n in 0..=2 {
        let mut branch = g.clone();
        branch.submit(A, actions[0].clone()).unwrap();
        let mut expected = [0; 6];
        let answer = match branch.pending() {
            Decision::PickNumber { player: A, purpose: Purpose::PayCost, min: 0, max: 2, .. } if battery => {
                expected[color] = 1 + n as u32;
                Action::PickNumber { n: n as i32 }
            }
            Decision::PickCards { player: A, purpose: Purpose::Reveal, min: 0, max: 2, options, .. } if !battery => {
                assert_eq!(options.len(), 2);
                assert!(options.iter().all(|&id| branch.obj(id).card.name == "Memnite"));
                expected[5] = 2 * n as u32;
                Action::PickCards { cards: options[..n].to_vec() }
            }
            other => panic!("{name}: {other:?}"),
        };
        branch.submit(A, answer).unwrap();
        assert!(branch.obj(src).tapped);
        assert_eq!(branch.player(A).hand, g.player(A).hand);
        assert_eq!(branch.player(A).pool.counts(), expected);
        assert!(branch.player(A).pool.units().iter().all(|unit| unit.source == Some(src)));
        if battery {
            assert_eq!(branch.obj(src).counters.values().sum::<i32>(), 2 - n as i32);
        }
    }
}

fn aurora_land_mana(db: &mut CardDb, p: &Printing) {
    let oracle = p.script.lines().find_map(|l| l.strip_prefix("Oracle:")).unwrap();
    let colors = expected(oracle);
    let threshold = oracle.contains("13 or less life");
    for (ours, theirs) in [(14, 14), (13, 14), (14, 13)] {
        let mut g = scenario::build(db, &serde_json::from_value(json!({
            "name":p.name,"players":[{"hand":[p.name],"life":ours},{"life":theirs}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap()).unwrap();
        let action = g.legal_actions_of_card(A, g.player(A).hand[0]).into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. })).unwrap();
        g.submit(A, action).unwrap();
        let id = g.battlefield[0];
        let tapped = threshold && ours > 13 && theirs > 13;
        assert_eq!(g.obj(id).tapped, tapped, "{}", p.name);
        let mut outputs = vec![];
        for action in g.legal_mana_actions(A, &|i| i == id) {
            let mut branch = g.clone();
            branch.submit(A, action).unwrap();
            assert!(branch.obj(id).tapped);
            assert!(branch.player(A).pool.units().iter().all(|u| u.source == Some(id) && u.is_free()));
            outputs.push(branch.player(A).pool.counts());
        }
        outputs.sort();
        if tapped || p.name == "Ice Floe" {
            assert!(outputs.is_empty(), "{}", p.name);
        } else {
            assert!(!colors.is_empty());
            assert_eq!(outputs, colors, "{}", p.name);
        }
        if !threshold { break; }
    }
}

fn dragon_orb(p: &Printing, auto_pay: bool) {
    // Same prices, distinct subtypes. Neither the spell nor the ability on
    // the Human may use these units, even if their colors match perfectly.
    let mut db = CardDb::from_texts([
        p.script, "Name:Seed\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ C",
        "Name:Probe Dragon\nManaCost:W U\nTypes:Creature Dragon\nPT:1/1\nA:AB$ Draw | Cost$ W U | NumCards$ 1",
        "Name:Probe Human\nManaCost:W U\nTypes:Creature Human\nPT:1/1\nA:AB$ Draw | Cost$ W U | NumCards$ 1",
    ]);
    for funded in [false, true] {
        let mut field = vec![p.name, "Probe Dragon", "Probe Human"];
        if funded { field.push("Seed"); }
        let g = scenario::build(&mut db, &serde_json::from_value(json!({
            "name":p.name,"players":[{"battlefield":field,"hand":["Probe Dragon","Probe Human"]},{}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap()).unwrap();
        let orb = g.battlefield[0];
        let actions = g.legal_mana_actions(A, &|id| id == orb);
        assert_eq!(actions.len(), if funded { 6 } else { 0 });
        let cast = |i:usize| Action::cast(g.player(A).hand[i], vec![]);
        if auto_pay {
            assert!(g.check_action(A, &cast(1)).is_err());
            let mut auto = g.clone();
            assert_eq!(auto.submit(A, cast(0)).is_ok(), funded);
            assert_eq!(auto.obj(orb).tapped, funded);
            assert_eq!(auto.player(A).pool.total(), 0);
            continue;
        }
        if !funded { continue; }
        // The five single-color shortcuts and the free split must agree.
        let mut shortcuts = vec![];
        for action in &actions {
            if !matches!(action, Action::ActivateMana { color: Some(_), .. }) { continue; }
            let mut branch = g.clone();
            branch.submit(A, action.clone()).unwrap();
            shortcuts.push(branch.player(A).pool.counts());
            assert!(branch.player(A).pool.units().iter().all(|u| u.source == Some(orb) && !u.is_free()));
        }
        assert_eq!(shortcuts.len(), 5);
        let split = actions.into_iter().find(|a| matches!(a, Action::ActivateMana { color: None, .. })).unwrap();
        let mut paying = g.clone();
        paying.submit(A, split).unwrap();
        assert!(matches!(paying.pending(), Decision::Allocate { .. }));
        for i in 0..5 {
            for j in i..5 {
                let mut amounts = vec![0; 5];
                amounts[i] += 1;
                amounts[j] += 1;
                let mut branch = paying.clone();
                branch.submit(A, Action::Allocate { amounts: amounts.clone() }).unwrap();
                assert!(branch.obj(orb).tapped && branch.obj(g.battlefield[3]).tapped);
                let pool = &branch.player(A).pool;
                assert_eq!(pool.total(), 2);
                if i == j { assert!(shortcuts.contains(&pool.counts())); }
                assert_eq!(&pool.counts()[..5], amounts.iter().map(|&a| a as u32).collect::<Vec<_>>());
                assert!(pool.units().iter().all(|u| u.source == Some(orb) && !u.is_free()));
                for k in 0..2 {
                    let legal = k == 0 && (i,j) == (0,1);
                    let mut spell = branch.clone();
                    assert_eq!(spell.submit(A, cast(k)).is_ok(), legal);
                    let id = branch.battlefield[1+k];
                    let activation = branch.legal_actions_of_card(A, id).into_iter()
                        .find(|a| matches!(a, Action::Activate { .. }));
                    assert_eq!(activation.is_some(), legal);
                    if let Some(action) = activation {
                        let mut activated = branch.clone();
                        activated.submit(A, action).unwrap();
                        assert_eq!(activated.player(A).pool.total(), 0);
                    }
                }
            }
        }
    }
}

fn peak_mana(db: &mut CardDb, name: &str) {
    // A land need not have a mana ability. Check these independently of their nonmana modes.
    if matches!(name,"Arena"|"Dark Depths") {
        let spec=serde_json::from_value(json!({"name":name,"players":[{"battlefield":[name]},{}],
            "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let g=scenario::build(db,&spec).unwrap();
        let id=g.battlefield[0];
        assert!(g.legal_mana_actions(A,&|s|s==id).is_empty(),"{name}");
        return;
    }
    let hideaway = match name {
        "Windbrisk Heights" => Some(0),
        "Shelldock Isle" => Some(1),
        "Howltooth Hollow" => Some(2),
        "Spinerock Knoll" => Some(3),
        "Mosswort Bridge" => Some(4),
        "Clive's Hideaway" => Some(5),
        _ => None,
    };
    let restricted = matches!(name, "A-Base Camp" | "Echoing Cavern" | "Great Hall of the Biblioplex" |
        "Lilypad Village" | "Villainous Hideout");
    if hideaway.is_none() && !restricted && !matches!(name,"Thran Portal"|"A-Thran Portal") { return; }
    let spec=serde_json::from_value(json!({"name":name,"players":[
        {"hand":[name],"library":vec!["Forest";12]}, {"library":vec!["Island";12]}],
        "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut game = scenario::build(db, &spec).unwrap();
    let card = game.player(A).hand[0];
    game.submit(A, Action::PlayLand{card,back:false}).unwrap();
    advance_mana_fixture(&mut game, mana_ready);
    let id=game.battlefield[0];
    assert_eq!(game.obj(id).moved_from,Some(card));
    let tapped=hideaway.is_some() && name!="Clive's Hideaway";
    assert_eq!(game.obj(id).tapped,tapped,"{name}");
    if hideaway.is_some() {assert_eq!(game.player(A).exile.len(),1,"{name}");}
    if tapped {
        assert!(game.legal_mana_actions(A,&|s|s==id).is_empty());
        untap_source(&mut game);
    }
    let mut actual = vec![];
    for action in game.legal_mana_actions(A,&|s|s==id) {
        let mut branch=game.clone();
        branch.submit(A,action).unwrap();
        assert!(branch.obj(id).tapped);
        let pool=&branch.player(A).pool;
        assert_eq!(pool.total(),1,"{name}");
        let color=pool.counts().iter().position(|&c|c==1).unwrap();
        let free=pool.units()[0].is_free();
        actual.push((color,free));
        let life_cost=matches!(name,"Thran Portal"|"A-Thran Portal") || (name=="Great Hall of the Biblioplex" && !free);
        assert_eq!(branch.player(A).life,game.player(A).life-i32::from(life_cost),"{name}");
    }
    let mut expected = if let Some(color)=hideaway {
        vec![(color,true)]
    } else if matches!(name,"Thran Portal"|"A-Thran Portal") {
        let i=["Plains","Island","Swamp","Mountain","Forest"].iter().position(|s|game.chars(id).types.has_subtype(s)).unwrap();
        vec![(i,true)]
    } else if name=="Lilypad Village" {
        vec![(5,true),(1,false)]
    } else {
        let mut colors=vec![(5,true)];
        colors.extend((0..5).map(|i|(i,false)));
        colors
    };
    actual.sort();
    expected.sort();
    assert_eq!(actual,expected,"{name}");
}

#[test]
fn every_source_enters_and_produces_exact_printed_mana() {
    let mut db = catalog_db(&[
 "Name:Module Clear\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Creature",
        "Name:Module Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
        "Name:Module Evict\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Exile | ValidTgts$ Permanent",
        "Name:Module Exile\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Card | TgtZone$ Graveyard | Origin$ Graveyard | Destination$ Exile",
 "Name:Module Instant\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
 "Name:Module Relic\nManaCost:0\nTypes:Artifact",
 "Name:Test Saproling\nManaCost:1\nTypes:Creature Saproling\nPT:1/1",
 "Name:Module Rite\nManaCost:0\nTypes:Enchantment",
 "Name:Gadget Gear\nManaCost:2\nTypes:Artifact\nA:AB$ GainLife | Cost$ 2 | LifeAmount$ 1",
 "Name:Gadget Rite\nManaCost:2\nTypes:Enchantment\nA:AB$ GainLife | Cost$ 2 | LifeAmount$ 1",
]);
    let mut tested = 0;
    for p in CARDS {
        if p.name=="The Mystical Archive" {
            check_archive(&mut db,p.name);
            tested+=1;
            support::record(p.name);
            continue;
        }
        if p.name=="Nearby Planet" {
            // The five basic land types supply the abilities. They are not
            // written as separate tap instructions in the printed text.
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
                "players":[{"hand":[p.name],"battlefield":[p.name]},{}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let source=g.battlefield[0];
            let mut produced=Vec::new();
            for action in g.legal_mana_actions(A,&|id|id==source) {
                let mut branch=g.clone();
                branch.submit(A,action).unwrap();
                assert!(branch.obj(source).tapped);
                produced.push(branch.player(A).pool.counts());
            }
            produced.sort();
            assert_eq!(produced,vec![[0,0,0,0,1,0],[0,0,0,1,0,0],[0,0,1,0,0,0],[0,1,0,0,0,0],[1,0,0,0,0,0]]);
            g.submit(A,Action::PlayLand{card:g.player(A).hand[0],back:false}).unwrap();
            let incoming=*g.battlefield.iter().find(|&&id|id!=source).unwrap();
            assert!(g.obj(incoming).tapped);
            assert!(!g.legal_mana_actions(A,&|id|id==source).is_empty());
            assert!(g.legal_mana_actions(A,&|id|id==incoming).is_empty());
            tested+=1;
            support::record(p.name);
            continue;
        }
        if matches!(p.name,"A-Thran Portal"|"A-Base Camp") {
            peak_mana(&mut db,p.name);
            support::record(p.name);
            tested+=1;
            continue;
        }
        // James cannot pay for spells. atlas_activated tests the restricted mana on a Clue.
        if p.name == "James, Wandering Dad" { continue; }
        // mosaic_levels pays from both prototype sizes. mosaic_prepare
        // checks the restriction against a hand spell and a prepared copy.
        if matches!(p.name, "Cradle Clearcutter" | "Heartwood Crafter") {continue;}
        // Loyalty abilities use the stack. terra_walker exercises the activation,
        // amount, choices and spending restrictions in the loyalty scenario.
        if matches!(p.name, "Domri, Chaos Bringer" | "Xenagos, the Reveler") {continue;}
        let prop = |key: &str| {
            p.script
                .lines()
                .find_map(|s| s.strip_prefix(key))
                .unwrap_or("")
        };
        // These scenarios exercise the specific costs and secondary effects of each mana
        // ability. Sorrow's Path has only an activation during combat.
        if matches!(p.name,
            "Chandra, Bold Pyromancer"
            | "Chandra, Chill of Compliance"
            | "Chandra, Dressed to Kill"
            | "Chandra, Legacy of Fire"
            | "Chandra, Torch of Defiance"
            | "Component Pouch"
            | "Coveted Jewel"
            | "Cryptex"
            | "Desert Cenote"
            | "Doc Samson, Super Psychiatrist"
            | "Domri, Anarch of Bolas"
            | "Forsaken Crossroads"
            | "Furgul, Quag Nurturer"
            | "Hazel of the Rootbloom"
            | "Ice Cauldron"
            | "Koth of the Hammer"
            | "Mariposa Military Base"
            | "Rasputin Dreamweaver"
            | "Rotating Fireplace"
            | "Scorched Ruins"
            | "Shaman of Forgotten Ways"
            | "Sorrow's Path"
            | "The Aetherspark"
            | "The Unluckiest Planeswalker"
            | "Tibalt, Wicked Tormentor"
            | "Ugin, Eye of the Storms") {
            crate::spire_tests::verify(p.name);
            support::record(p.name);
            tested += 1;
            continue;
        }
        // The peak scenarios check loyalty costs, linked choices, sacrifice payments and
        // exact pool deltas for the individual abilities, including secondary mana modes.
        if matches!(p.name,
            "Arena"
            | "Chandra, Flameshaper"
            | "Chandra, Novice Pyromancer"
            | "Clive's Hideaway"
            | "Dark Depths"
            | "Echoing Cavern"
            | "Gem Bazaar"
            | "Glittering Stockpile"
            | "Great Hall of the Biblioplex"
            | "Howlsquad Heavy"
            | "Howltooth Hollow"
            | "Jaya Ballard"
            | "Kjeldoran Outpost"
            | "Lake of the Dead"
            | "Lavabrink Floodgates"
            | "Lazotep Quarry"
            | "Lilypad Village"
            | "Loot, the Pathfinder"
            | "Lotus Vale"
            | "Lukka, Bound to Ruin"
            | "Mosswort Bridge"
            | "Path of Ancestry"
            | "Rivaz of the Claw"
            | "Sarkhan, Fireblood"
            | "Shelldock Isle"
            | "Spinerock Knoll"
            | "Sunken Palace"
            | "Thran Portal"
            | "Villainous Hideout"
            | "Windbrisk Heights") {
            crate::peak_tests::verify(p.name);
            peak_mana(&mut db,p.name);
            tested += 1;
            support::record(p.name);
            continue;
        }
        // These scenarios choose a color/type on entry, use a restricted pool,
        // or need a specific prerequisite unavailable on the empty board.
        if matches!(p.name,
            "Arid Archway" | "Black Dragon Gate" | "Citadel Gate" | "Cliffgate" | "Sea Gate"
            | "Thriving Bluff" | "Thriving Grove" | "Thriving Heath" | "Thriving Isle" | "Thriving Moor"
            | "Cavern of Souls" | "Secluded Courtyard" | "Unclaimed Territory" | "Edgewall Inn"
            | "Echoing Deeps" | "Talon Gates of Madara" | "Temple of the Dragon Queen"
            | "Heraldic Banner" | "Throne of Eldraine" | "Everflowing Chalice" | "Circle of Elders"
            | "Codie, Vociferous Codex" | "Jungle Patrol" | "Selvala, Heart of the Wilds"
            | "Tablet of Compleation" | "The Golden Throne" | "The Warring Triad"
            | "Urza, Lord High Artificer" | "Jasconian Isle"
        ) {
            crate::field_tests::verify(p.name);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if p.name == "The Tabernacle at Pendrell Vale" {
            // This legendary land has no mana ability.
            let g = scenario::build(&mut db, &serde_json::from_value(json!({
                "name":p.name,"players":[{"battlefield":[p.name]},{}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap()).unwrap();
            assert!(g.legal_mana_actions(A, &|id| id == g.battlefield[0]).is_empty());
            support::record(p.name);
            tested += 1;
            continue;
        }
        // These abilities have additional prerequisites: token/charge costs,
        // entering choices, restricted use, or output tied to the board state.
        // Reuse the per-card payment and pool assertions instead of assuming
        // a source on an empty battlefield always has a tap-for-one action.
        if matches!(p.name,
            "Baylen, the Haymaker" | "Chandra, Hope's Beacon" | "Iceberg" | "Immortus, Master of Eternity"
            | "Jeweled Amulet" | "Mana Cache" | "Pep, Raucous Raider" | "Redshift, Rocketeer Chief"
            | "Spell Satchel" | "Séance Board" | "The Cabbage Merchant" | "The Notary Hobbits"
            | "Transmogrant Altar" | "Avengers Tower" | "Balduvian Trading Post" | "Captivating Crossroads"
            | "Eclipsed Realms" | "Gemstone Mine" | "Heart of Yavimaya" | "Manor Gate" | "Mech Hangar"
            | "Rhystic Cave" | "Soldevi Excavations" | "Urza's Workshop" | "Fortified Beachhead"
            | "Murmuring Bosk" | "Petrified Hamlet" | "The Black Gate" | "Ugin's Labyrinth"
        ) {
            crate::mesa_tests::verify(p.name);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if p.name == "Multiversal Passage" {
            // The chosen basic land type, not the printed face, grants the mana ability.
            let mut g = scenario::build(&mut db, &serde_json::from_value(json!({
                "name": p.name, "players": [{"hand": [p.name]}, {}],
                "start": {"turn": 2, "active": 0, "phase": "main1"}
            })).unwrap()).unwrap();
            let card = g.player(A).hand[0];
            g.submit(A, Action::PlayLand { card, back: false }).unwrap();
            assert!(matches!(g.pending(), Decision::PickOptions { options, .. } if options.len() == 5));
            let mut observed = [false; 5];
            for pick in 0..5 {
                for pay in [true, false] {
                    let mut h = g.clone();
                    h.submit(A, Action::PickOptions { picks: vec![pick] }).unwrap();
                    h.submit(A, Action::yes(pay)).unwrap();
                    let id = h.battlefield[0];
                    assert_eq!(h.obj(id).tapped, !pay);
                    assert_eq!(h.player(A).life, if pay { 18 } else { 20 });
                    let actions = h.legal_mana_actions(A, &|c| c == id);
                    assert_eq!(actions.len(), usize::from(pay));
                    if pay {
                        let color = ["Plains", "Island", "Swamp", "Mountain", "Forest"].iter()
                            .position(|s| h.characteristics(id).types.has_subtype(s)).unwrap();
                        h.submit(A, actions[0].clone()).unwrap();
                        let mut pool = [0; 6];
                        pool[color] = 1;
                        assert_eq!(h.player(A).pool.counts(), pool);
                        observed[color] = true;
                    }
                }
            }
            assert_eq!(observed, [true; 5]);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if ridge_mana(&mut db, p) || alpine_mana(&mut db, p) || summit_mana(&mut db, p) || utility_mana207(&mut db, p) {
            support::record(p.name);
            tested += 1;
            continue;
        }
        let ty = prop("Types:").split_whitespace().collect::<Vec<_>>();
        let land = ty.contains(&"Land");
        if matches!(p.name, "White Mana Battery" | "Blue Mana Battery" | "Black Mana Battery"
            | "Red Mana Battery" | "Green Mana Battery" | "Kyren Toy" | "Metalworker") {
            variable_mana_source(&mut db, p.name);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if matches!(p.name, "Abandoned Campground" | "Etched Cornfield" | "Lakeside Shack"
            | "Murky Sewer" | "Raucous Carnival" | "Ice Floe" | "Kor Haven" | "Endless Sands") {
            aurora_land_mana(&mut db, p);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if p.name == "Orb of Dragonkind" {
            dragon_orb(p, false);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if matches!(p.name, "Bonders' Enclave" | "Island of Wak-Wak" | "Horizon of Progress" | "Vhal, Candlekeep Researcher") {
            orbit_mana(&mut db,p);
            support::record(p.name);
            tested+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target=="active198") && (land || p.script.contains("A:AB$ Mana ")) {
            nova_mana(&mut db,p);
            support::record(p.name);
            tested+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target=="active197") && (land || p.script.contains("A:AB$ Mana ")) {
            delta_mana(&mut db,p);
            support::record(p.name);
            tested+=1;
            continue;
        }
        if land && p.chain.is_some_and(|c|matches!(c.target,"tap191"|"static191")) {
            leap_mana(&mut db,p);
            support::record(p.name);
            tested+=1;
            continue;
        }
        if matches!(p.name,"Oasis"|"Diamond Valley") {
            // A nonmana tap ability does not make a land a mana source.
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"hand":[p.name],"battlefield":["Memnite"]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let play=g.legal_actions_of_card(A,g.player(A).hand[0]).into_iter().find(|a|matches!(a,Action::PlayLand{..})).unwrap();
            g.submit(A,play).unwrap();
            let id=*g.battlefield.last().unwrap();
            assert_eq!(g.obj(id).card.name,p.name);
            assert!(g.legal_mana_actions(A,&|x|x==id).is_empty());
            assert!(g.legal_actions_of_card(A,id).iter().any(|a|matches!(a,Action::Activate{..})));
            support::record(p.name);
            tested+=1;
            continue;
        }
        if p.chain.is_some_and(|c| matches!(c.target,"active194"|"active195")) && p.script.contains("A:AB$ Mana") {
            tide_mana(&mut db, p);
            support::record(p.name);
            tested+=1;
            continue;
        }
        // The active cohort checks entry, costs, and positive counts in
        // crest_resolution. Here isolate each mana mode, including zero
        // life gained, zero counters, and no other Gates or black creatures.
        if p.chain.is_some_and(|c| c.target == "active193") && p.script.contains("A:AB$ Mana") {
            crest_mana(&mut db, p);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if matches!(p.name,"Illuminor Szeras"|"Priest of Yawgmoth"|"Red Priest of Yawgmoth"|
                     "Slobad, Iron Goblin"|"Soldevi Adnate"|"Utopia Mycon") {
            let fodder=match p.name {
                "Illuminor Szeras"|"Soldevi Adnate"=>"Walking Corpse",
                "Utopia Mycon"=>"Test Saproling",
                _=>"Mind Stone",
            };
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
                "players":[{"battlefield":[p.name,fodder]},{}],
                "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let (src,paid)=(g.battlefield[0],g.battlefield[1]);
            let mycon=p.name=="Utopia Mycon";
            let mut outputs=Vec::new();
            for action in g.legal_mana_actions(A,&|id|id==src) {
                let mut h=g.clone();
                h.submit(A,action).unwrap();
                assert!(h.battlefield.contains(&src));
                if let Decision::PickCards{player:A,options,min:1,max:1,..}=h.pending() {
                    assert!(matches!(p.name,"Red Priest of Yawgmoth"|"Soldevi Adnate"));
                    assert!(options.contains(&src)&&options.contains(&paid));
                    h.submit(A,Action::PickCards{cards:vec![paid]}).unwrap();
                }
                assert_eq!(h.obj(src).tapped,!mycon,"{} {:?}",p.name,h.pending());
                assert!(!h.battlefield.contains(&paid));
                assert_eq!(h.obj(h.player(A).graveyard[0]).moved_from,Some(paid));
                let pool=h.player(A).pool.units();
                assert_eq!(pool.len(),if mycon{1}else{2});
                assert!(pool.iter().all(|u|u.source==Some(src) && u.is_free()!=(p.name=="Slobad, Iron Goblin")));
                outputs.push(h.player(A).pool.counts());
            }
            outputs.sort();
            let oracle=match p.name{
                "Utopia Mycon"=>"Add one mana of any color.",
                "Red Priest of Yawgmoth"|"Slobad, Iron Goblin"=>"Add {R}{R}.",
                _=>"Add {B}{B}.",
            };
            assert_eq!(outputs,expected(oracle),"{}",p.name);
            support::record(p.name);tested+=1;continue;
        }
        let variable_mana=match p.name {
            "Cabal Coffers"|"Magus of the Coffers"=>Some((3,vec![2])),
            "Deathbloom Ritualist"|"Loot, the Nexus"=>Some((2,(0..5).collect())),
            "Mona Lisa, Science Geek"|"Chromatic Sphere"=>Some((1,(0..5).collect())),
            "Karametra's Acolyte"=>Some((5,vec![4])),
            "Bighorner Rancher"=>Some((2,vec![4])),
            "Snapping Voidcraw"=>Some((2,vec![5])) ,
            "Serra's Sanctum"=>Some((2,vec![0])),
            "Tolarian Academy"=>Some((2,vec![1])),
            "Viridian Joiner"=>Some((1,vec![4])),
            "Harvester Druid"=>Some((1,vec![2])),
            "Wirewood Channeler"=>Some((3,(0..5).collect())),
            "Pristine Talisman"=>Some((1,vec![5])),
            _=>None,
        };
        if let Some((amount,colors))=variable_mana {
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Swamp","Swamp","Swamp","Elvish Warrior","Elvish Warrior","Memnite","Memnite","Module Rite","Module Rite"],
                "graveyard":["Storm Crow","Memnite","Island"],"library":["Forest"]},{}],
                "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let src=g.battlefield[0];
            let mut produced=Vec::new();
            for action in g.legal_mana_actions(A,&|id|id==src) {
                let mut branch=g.clone();
                branch.submit(A,action).unwrap();
                assert_eq!(branch.player(A).pool.units().len(),amount,"{}",p.name);
                let color=branch.player(A).pool.units()[0].color;
                assert!(branch.player(A).pool.units().iter().all(|u|u.color==color && u.source==Some(src)));
                produced.push(color);
                assert_eq!(branch.player(A).life,20+i32::from(p.name=="Pristine Talisman"));
                if p.name=="Chromatic Sphere" {
                    assert_eq!(branch.player(A).hand.len(),1);
                    assert!(!branch.battlefield.contains(&src));
                } else {assert!(branch.obj(src).tapped);}
            }
            produced.sort();
            assert_eq!(produced,colors,"{}",p.name);
            support::record(p.name);tested+=1;continue;
        }
        // The surge activation suite covers playing each land, entry counters and
        // any prerequisite action. Check its available mana choices here too.
        if p.chain.is_some_and(|c| c.target=="tap189") && land {
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Forest"]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let src=g.battlefield[0];
            let mut produced=Vec::new();
            for action in g.legal_mana_actions(A,&|id|id==src) {
                let mut branch=g.clone();
                branch.submit(A,action).unwrap();
                assert!(branch.obj(src).tapped,"{}",p.name);
                produced.push(branch.player(A).pool.counts());
            }
            produced.sort();
            // No charge counters yet. Ignore the Powerstone's own reminder text.
            let rules=prop("Oracle:").split(r"\n").map(|line|line.split(" (").next().unwrap()).collect::<Vec<_>>().join("\n");
            let source=if p.name=="Mirrodin's Core" { "{T}: Add {C}." } else { &rules };
            assert!(!produced.is_empty(),"{}",p.name);
            assert_eq!(produced,expected(source),"{}",p.name);
            support::record(p.name);
            tested+=1;
            continue;
        }
        if land && p.script.contains("SubCounter<X/STORAGE>") {
            // The single-counter case starts with the printed storage ability
            // in solar_resolution. Also exercise partial removal, zero and
            // a split between the two colors on a stocked land.
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({
                "name":p.name, "players":[{"battlefield":[p.name,"Forest"]},{}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap()).unwrap();
            let src=g.battlefield[0];
            let kind=mtg_engine::card::CounterKind::Named("STORAGE".into());
            g.dev(mtg_engine::DevOp::Counters{card:src,kind:kind.clone(),delta:2}).unwrap();
            let oracle=prop("Oracle:");
            let dragon=p.name=="Crucible of the Spirit Dragon";
            let combo=oracle.contains("any combination") && !dragon;
            let fixed=oracle.contains("{T}: Add {C}.");
            let actions=g.legal_mana_actions(A,&|id|id==src);
            assert_eq!(actions.len(),usize::from(fixed)+if dragon {5} else if combo {3} else {1},"{}",p.name);
            let mut actual=Vec::new();
            for act in actions {
                let Action::ActivateMana{index,color,..}=act else{unreachable!()};
                let mut begin=g.clone();
                begin.submit(A,act).unwrap();
                if fixed && index==0 {
                    assert_eq!(begin.player(A).pool.counts(),[0,0,0,0,0,1]);
                    assert_eq!(begin.obj(src).counters[&kind],2);
                    assert!(begin.obj(src).tapped);
                    continue;
                }
                assert!(matches!(begin.pending(),Decision::PickNumber{player:A,min:0,max:2,..}),"{} {:?}",p.name,begin.pending());
                assert!(begin.clone().submit(A,Action::PickNumber{n:3}).is_err());
                for n in 0..=2 {
                    let mut after=begin.clone();
                    after.submit(A,Action::PickNumber{n}).unwrap();
                    if combo && color.is_none() && n>0 {
                        let Decision::Allocate{spec,..}=after.pending() else{panic!("{} {:?}",p.name,after.pending())};
                        assert_eq!((spec.total,spec.colors.len()),(n,2));
                        after.submit(A,Action::Allocate{amounts:vec![1,n-1]}).unwrap();
                        let counts=after.player(A).pool.counts();
                        for (i,c) in spec.colors.iter().enumerate(){
                            assert_eq!(counts[c.index()],if i==0{1}else{(n-1) as u32});
                        }
                    }
                    assert_eq!(after.pending(),Decision::Priority{player:A});
                    assert_eq!(after.obj(src).counters.get(&kind).copied().unwrap_or(0),2-n);
                    assert_eq!(after.obj(src).tapped,!combo);
                    assert_eq!(after.obj(g.battlefield[1]).tapped,combo);
                    let pool=after.player(A).pool.units();
                    assert_eq!(pool.len(),n as usize);
                    assert!(pool.iter().all(|u|u.source==Some(src)));
                    if dragon {assert!(pool.iter().all(|u|!u.is_free()));}
                    if n==1 && (!combo || color.is_some()) {
                        actual.push(after.player(A).pool.counts());
                    }
                }
            }
            actual.sort();
            let last=if dragon {"Add one mana of any color."}else{oracle.rsplit(r"\n").next().unwrap()};
            assert_eq!(actual,expected(last),"{}",p.name);
            tested+=1;support::record(p.name);continue;
        }
        // Resolve the color replacement before testing mana. An object placed
        // directly on the field has no chosen color.
        if p.script.contains("A:AB$ Mana | Cost$ T | Produced$ Chosen") && (p.script.contains("K:ETBReplacement:Other:ChooseColor") || p.script.contains("SVar:DBChoose:DB$ ChooseColor")) {
            let state=serde_json::from_value(json!({"name":p.name,"players":[
                {"hand":[p.name],"battlefield":if p.name=="Tarnation Vista"{vec!["Forest","Runeclaw Bear","Wind Drake"]}else{vec!["Forest";4]},"library":["Plains","Plains"]},
                {"library":["Island","Island"]}],"start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let card=g.player(A).hand[0];
            let play=g.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Cast{..}|Action::PlayLand{..})).unwrap();
            g.submit(A,play).unwrap();
            if !land{pass(&mut g);pass(&mut g);}
            assert!(matches!(g.pending(),Decision::PickOptions{purpose:mtg_engine::decision::Purpose::ChooseColor,..}));
            for (pick,color) in mtg_engine::mana::Color::ALL[..5].iter().copied().enumerate(){
                let mut branch=g.clone();
                branch.submit(A,Action::PickOptions{picks:vec![pick]}).unwrap();
                let src=*branch.battlefield.iter().find(|&&c|branch.obj(c).card.name==p.name).unwrap();
                assert_eq!(branch.memory(src).unwrap().chosen_colors,[color]);
                assert_eq!(branch.obj(src).tapped,prop("Oracle:").contains("enters tapped"));
                for _ in 0..120{
                    if branch.turn>2 && branch.active==A && matches!(branch.pending(),Decision::Priority{player:A}) {break;}
                    let (who,act)=scenario::default_answer(&branch).unwrap();
                    branch.submit(who,act).unwrap();
                }
                let mut colors=Vec::new();
                for act in branch.legal_mana_actions(A,&|c|c==src){
                    let mut after=branch.clone();
                    let Action::ActivateMana{index,..}=act else{unreachable!()};
                    after.submit(A,act).unwrap();
                    assert!(after.obj(src).tapped);
                    let pool=after.player(A).pool.units();
                    if index==1 && p.name=="Sunken Citadel" {
                        assert_eq!(pool.len(),2);
                        assert!(pool.iter().all(|u|u.source==Some(src)&&u.color==color.index()&&!u.is_free()));
                        colors.push(color);
                        continue;
                    }
                    if index==1 && p.name=="Tarnation Vista" {
                        assert_eq!(after.player(A).pool.counts(),[0,1,0,0,1,0]);
                        assert!(pool.iter().all(|u|u.source==Some(src)));
                        colors.extend([mtg_engine::mana::Color::U,mtg_engine::mana::Color::G]);
                        continue;
                    }
                    assert_eq!(pool.len(),1);
                    assert_eq!(pool[0].source,Some(src));
                    colors.push(mtg_engine::mana::Color::ALL[pool[0].color]);
                }
                let mut expected=vec![color];
                if p.name=="Sunken Citadel"{expected.push(color);}
                if p.name=="Tarnation Vista"{expected.extend([mtg_engine::mana::Color::U,mtg_engine::mana::Color::G]);}
                if p.script.contains("Produced$ G") {expected.push(mtg_engine::mana::Color::G);}
                colors.sort();expected.sort();
                assert_eq!(colors,expected,"{}",p.name);
            }
            tested+=1;support::record(p.name);continue;
        }
        // Nontrivial land entry payments, sacrifice and targets are replayed in wave_cost.
        if p.chain.is_some_and(|c|c.event=="play_entry") && !land && crate::catalog_combat::eclipse::front(p).contains("A:AB$ Mana ") {
            // Test the live source in isolation. wave_resolution separately checks the
            // entry, crew and charge-counter prerequisites on these same cards.
            let mut field=vec![p.name,"Forest","Forest"];
            let dustin = p.name == "Dustin, Gadget Genius";
            if dustin { field = vec![p.name, "Gadget Gear", "Gadget Rite"]; }
            if p.name=="Kaleidostone" {field.extend(["Forest";3]);}
            let aurora_rainbow = matches!(p.name, "Bonder's Ornament" | "Eumidian Lifeseed");
            if aurora_rainbow { field = vec![p.name]; }
            let charge=matches!(p.name,"A-Spell Satchel" | "A-Vivi Ornitier");
            if charge {field.push("Mountain");}
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":field,"hand":if charge{vec!["Shock"]}else if dustin{vec!["Gadget Gear","Gadget Rite"]}else{vec![]}},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let src=g.battlefield[0];
            if charge {
                // Start with no book counters / zero power, then generate a counter by casting a spell.
                assert!(g.obj(src).counters.is_empty());
                g.submit(A,Action::cast(g.player(A).hand[0],vec![mtg_engine::Target::Player(mtg_engine::PlayerId(1))])).unwrap();
                advance_mana_fixture(&mut g,mana_ready);
                assert_eq!(g.obj(src).counters.values().sum::<i32>(),1,"{}",p.name);
            }
            let actions=g.legal_mana_actions(A,&|id|id==src);
            if dustin { assert_eq!(actions.len(), 1); }
            // Jetfire targets a player and removes counters, so it uses the stack.
            if p.name=="Jetfire, Ingenious Scientist" {assert!(actions.is_empty());continue;}
            if p.name=="The Massive Zatcatl" {assert!(actions.is_empty());continue;}
            if matches!(p.name, "Druids' Repository"|"Crystalline Crawler"|"Gemstone Array"|"Molt Tender"|"Rasputin, the Oneiromancer"){
                // Pre-placed Crawler and Rasputin have no converge or dream counters.
                assert!(actions.is_empty());continue;
            }
            assert!(!actions.is_empty(),"{}",p.name);
            let mut colors = vec![];
            for act in actions {
                let mut branch=g.clone();
                branch.submit(A,act.clone()).unwrap();
                if matches!(p.name,"Key to the Archive"|"Tempest Trapper"|"Sage of the Maze"|"Paradigm Shifter") && matches!(branch.pending(),Decision::Allocate{..}) {
                    branch.submit(A,Action::Allocate{amounts:vec![0,1,0,1,0]}).unwrap();
                }
                let Action::ActivateMana{index,color,..}=act else{unreachable!()};
                let amount=match p.name{
                    "The Mightstone and Weakstone" | "The Enigma Jewel" | "Tempest Trapper" | "Undermountain Adventurer" | "Magus Lucea Kane"
                    | "Sage of the Maze" | "Shang-Chi, Master of Kung Fu" | "Dustin, Gadget Genius" => 2,
                    "Tablet of Discovery"=>index+1,
                    "The Beacon of Kahless" if index==1=>0, // No opponents attacked in this fixture.
                    "Kaleidostone" | "Andrios, Roaming Explorer" | "The Rebellious Intelligence"=>5,
                    "Anina, Natural Parallelist" | "Brass Infiniscope" | "Paradigm Shifter"=>2,
                    "Mirrored Lotus"=>3,
                    "Archaeomancer's Spade" | "Arixmethes, Slumbering Isle" | "Codsworth, Handy Helper"
                    | "Ichor Elixir" | "Jasmine Boreal of the Seven" | "Pit Automaton"
                    | "Runecarved Obelisk" | "Stonespeaker Crystal" | "Zaxara, the Exemplary" => 2,
                    "Key to the Archive"|"Mossfire Egg"|"Khalni Gem"|"The Great Henge"|"The Alright Henge"|"Mana Crypt"|"Faeburrow Elder"=>2,
                    "Bag End Banquet"|"White Lotus Tile"=>0, // No Food or creatures.
                    "A-Canopy Tactician"|"Cormela, Glamour Thief"|"Basalt Monolith"=>3,
                    "Rainveil Rejuvenator"=>g.card_view(src).power.unwrap() as usize,
                    _=>1,
                };
                assert_eq!(branch.player(A).pool.units().len(),amount,"{}",p.name);
                match p.name {
                    "Andrios, Roaming Explorer" | "The Rebellious Intelligence" =>
                        assert_eq!(branch.player(A).pool.counts(),[1,1,1,1,1,0]),
                    "Anina, Natural Parallelist" => assert_eq!(branch.player(A).pool.counts(),[0,1,0,0,1,0]),
                    "Brass Infiniscope" => assert_eq!(branch.player(A).pool.counts(),[0,0,0,0,0,2]),
                    "Paradigm Shifter" => {
                        let expected=if let Some(c)=color {
                            let mut counts=[0;6];
                            counts[c.index()]=2;
                            counts
                        } else {[0,1,0,1,0,0]};
                        assert_eq!(branch.player(A).pool.counts(),expected);
                        assert!(branch.player(A).pool.units().iter().all(|u|!u.is_free()));
                    }
                    "Mirrored Lotus" => {
                        assert_eq!(branch.player(A).exile.len(),1);
                        assert_eq!(branch.obj(branch.player(A).exile[0]).moved_from,Some(src));
                        assert!(branch.player(A).pool.counts()[..5].contains(&3));
                    }
                    "Dustin, Gadget Genius" | "The Mightstone and Weakstone" => {
                        assert!(branch.obj(src).tapped);
                        assert_eq!(branch.player(A).pool.counts(), [0,0,0,0,0,2]);
                        assert!(branch.player(A).pool.units().iter().all(|u| u.source == Some(src) && !u.is_free()));
                    }
                    "A-Canopy Tactician"=>assert_eq!(branch.player(A).pool.counts(),[0,0,0,0,3,0]),
                    "A-Spell Satchel"=>{assert_eq!(branch.player(A).pool.counts(),[0,0,0,0,0,1]);assert_eq!(branch.obj(src).counters.values().sum::<i32>(),0);},
                    "A-Vivi Ornitier"=>assert!(matches!(branch.player(A).pool.units()[0].color,1|3)),
                    _=>{}
                }
                if dustin {
                    // The same two colorless units can pay for an artifact or its
                    // ability. An enchantment with the same costs cannot use either.
                    assert!(branch.stack.is_empty());
                    for (i, artifact) in [true, false].into_iter().enumerate() {
                        let mut spell = branch.clone();
                        let card = spell.player(A).hand[i];
                        assert_eq!(spell.submit(A, Action::cast(card, vec![])).is_ok(), artifact);
                        assert_eq!(spell.player(A).pool.total(), if artifact { 0 } else { 2 });
                        let id = branch.battlefield[i + 1];
                        let activation = branch.legal_actions_of_card(A, id).into_iter()
                            .find(|a| matches!(a, Action::Activate { .. }));
                        assert_eq!(activation.is_some(), artifact);
                        if let Some(action) = activation {
                            let mut activated = branch.clone();
                            activated.submit(A, action).unwrap();
                            assert_eq!(activated.player(A).pool.total(), 0);
                            pass(&mut activated);
                            pass(&mut activated);
                            assert_eq!(activated.player(A).life, 21);
                        }
                    }
                }
                if aurora_rainbow {
                    assert!(branch.obj(src).tapped);
                    let unit = &branch.player(A).pool.units()[0];
                    assert_eq!(unit.source, Some(src));
                    assert_eq!(unit.is_free(), p.name == "Bonder's Ornament");
                    colors.push(unit.color);
                }
                if matches!(p.name,"Tablet of Discovery"|"Tempest Trapper"|"The Beacon of Kahless"){
                    assert!(branch.obj(src).tapped);
                    assert!(branch.player(A).pool.units().iter().all(|u|u.source==Some(src)));
                    if p.name=="Tablet of Discovery" {
                        assert!(branch.player(A).pool.units().iter().all(|u|u.color==3 && u.is_free()==(index==0)));
                    }
                    if p.name=="Tempest Trapper" {
                        assert!(branch.player(A).pool.units().iter().all(|u|!u.is_free()));
                    }
                }
            }
            if aurora_rainbow {
                colors.sort_unstable();
                assert_eq!(colors, vec![0,1,2,3,4], "{}", p.name);
            }
            tested+=1;support::record(p.name);continue;
        }
        if p.chain.is_some_and(|c|c.event=="play_entry") && land &&
            matches!(p.name,"Archway Commons"|"Gateway Plaza"|"Rupture Spire"|"Transguild Promenade"|
                "Lotus Field"|"Bojuka Bog"|"Mortuary Mire"|"Sejiri Steppe"|"Smoldering Spires"|
                "Plaza of Harmony"|"Crumbling Vestige") {
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let src=g.battlefield[0];
            let mut produced=Vec::new();
            for action in g.legal_mana_actions(A,&|id|id==src) {
                let mut branch=g.clone();
                branch.submit(A,action).unwrap();
                assert!(branch.obj(src).tapped);
                produced.push(branch.player(A).pool.counts());
            }
            produced.sort();
            assert!(!produced.is_empty(),"{}",p.name);
            if p.name!="Plaza of Harmony" {assert_eq!(produced,expected(prop("Oracle:").split(r"\n").find(|s|s.starts_with("{T}: Add")).unwrap()),"{}",p.name);}
            else {assert_eq!(produced,vec![[0,0,0,0,0,1]]);}
            support::record(p.name);
            tested+=1;
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="scenarios171") && p.script.contains("A:AB$ Mana ") {
            scenarios171::verify(&mut db,p);
            support::record(p.name);
            tested+=1;
            continue;
        }
        // Multi-output, life, sacrifice and filter costs require an exact
        // activation fixture, exercised in catalog_modular::event_and_effects.
        if p.chain.is_some_and(|c|matches!(c.event,"costed_mana"|"timed_mana"|"more_actions"|"land_mana"|"special_land") || c.event=="nonland" && matches!(c.target,"Mana"|"ManaModes")) {
            continue;
        }
        // These lands return themselves on the empty-board fixture. The
        // dedicated suite tests both that case and retaining the new land.
        if p.chain.is_some_and(|c|matches!(c.target,"Cradle"|"Bazaar")) {continue;} // Count-based or non-mana land in second_pair.
        if p.returns_land()
            || (p.script.contains("Origin$ Library") && p.name != "Urza's Saga")
            || !land && !p.face_script(false).contains("A:AB$ Mana ")
        {
            continue;
        }
        if matches!(p.name,"Halls of Mist"|"Glacial Chasm"|"Maze of Ith"|"Safe Haven") {
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
                "players":[{"battlefield":[p.name]},{}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            assert!(g.legal_mana_actions(A,&|_|true).is_empty());
            support::record(p.name);
            tested+=1;
            continue;
        }
        let oracle = prop("Oracle:");
        let filter = oracle.starts_with("{1}, {T}: Add ");
        // These sources need multiple fixtures for the condition on activation.
        if p.chain.is_some_and(|c| c.target == "Behold") {continue;} // conditional Elf fixture in mixed108
        if p.name.ends_with(" Verge") || matches!(p.name, "Mox Opal" | "Temple of the False God") {
            continue; // catalog_conditional_mana
        }
        let shock = oracle.contains("pay 2 life");
        let gain = oracle.split(r"\n").any(|line| line.contains("enters") && line.contains("gain 1 life"));
        // This fixture has no other creatures. The 3/4 threshold and the
        // eternalized copy are exercised separately in ferocious107.
        let expected = if p.name == "Under-Construction Skyscraper" {
            // Only the first ability exists at level zero. Check the two level bands below.
            expected(oracle.split_once(r"\nLEVEL 1-7").unwrap().0)
        } else if oracle.contains("{T}: Add {C}.") && oracle.contains("{1}, {T}: Add one mana of any color.") {
            // No second source is available until the funded filter fixture below.
            vec![[0,0,0,0,0,1]]
        } else if p.script.contains("IsPresent$ Creature.YouCtrl+powerGE4") {
            let (base, conditional) = oracle.split_once(r"\nFerocious — ").unwrap();
            assert!(conditional.contains("Activate only if you control a creature with power 4 or greater."));
            expected(base)
        } else {
            // A mana ability granted to another permanent is not printed on this source.
            if matches!(p.name,"Forgotten Monument"|"Riftstone Portal") {
                expected(oracle.split(r"\n").next().unwrap())
            } else
            // The token's printed mana ability belongs to New Planet.
            { expected(if matches!(p.name,"Gaseous Anomaly" | "Temporal Anomaly"){oracle.split(r"\n").next().unwrap()}else if p.script.contains("K:Station:12"){oracle.split(r"\n").find(|l|l.starts_with("{T}: Add")).unwrap()}else{oracle}) }
        };
        assert!(!expected.is_empty(), "{}", p.name);
        let mut mana: Vec<&str> = if land {
            vec![]
        } else {
            prop("ManaCost:")
                .split_whitespace()
                .flat_map(|m| match m {
                    "W" => vec!["Plains"],
                    "U" => vec!["Island"],
                    "B" => vec!["Swamp"],
                    "R" => vec!["Mountain"],
                    "G" | "RG" => vec!["Forest"],
                    n => vec!["Forest"; n.parse().unwrap()],
                })
                .collect()
        };
        // Count the actual Forests used to cast the source, even though
        // they are tapped. The modular fixture also exercises four Forests.
        let expected = if p.name == "River of Tears" {
            // Playing this land already satisfies the black-mana condition.
            vec![[0, 0, 1, 0, 0, 0]]
        } else if oracle.contains("Add {G} for each Forest you control") {
            vec![[0, 0, 0, 0, mana.iter().filter(|&&land| land == "Forest").count() as u32, 0]]
        } else { expected };
        if filter {
            mana.push("Island");
        }
        if p.name == "Under-Construction Skyscraper" {
            mana.extend(["Forest"; 8]);
        }
        let needs_crew = oracle.contains("Activate only if this permanent is a creature.");
        if needs_crew {
            mana.push("Memnite");
        }
        let fixture = serde_json::from_value(json!({
            "name":p.zh,
            "players":[{"hand":[p.name],"library":["Island","Island"],"battlefield":mana},
                        {"library":["Island","Island"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let card = g.player(A).hand[0];
        let action = g
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| {
                if land {
                    matches!(a, Action::PlayLand { back: false, .. })
                } else {
                    matches!(a, Action::Cast { .. })
                }
            })
            .unwrap_or_else(|| panic!("{} not playable", p.name));
        assert_eq!(
            matches!(action, Action::PlayLand { .. }),
            land,
            "{}",
            p.name
        );
        g.submit(A, action).unwrap();
        if !land {
            assert_eq!(g.stack.len(), 1);
            pass(&mut g);
            pass(&mut g);
        }
        for pay in [false, true] {
            if pay && !shock {
                continue;
            }
            let mut g = g.clone();
            if shock {
                assert!(
                    matches!(g.pending(), Decision::PickOptions { player: A, .. }),
                    "{} {:?}",
                    p.name,
                    g.pending()
                );
                g.submit(
                    A,
                    Action::PickOptions {
                        picks: vec![if pay { 0 } else { 1 }],
                    },
                )
                .unwrap();
            }
            let id = g
                .battlefield
                .iter()
                .copied()
                .find(|&id| g.obj(id).def.name == p.name)
                .unwrap_or_else(|| panic!("{} not on field", p.name));
            let tapped = (oracle.contains("enters tapped") || oracle.contains("enters the battlefield tapped"))
                && !oracle.contains("two or fewer other lands")
                && !oracle.starts_with("If you control two or more other lands,")
                && !oracle.contains("unless it's your first, second, or third turn")
                && !pay;
            assert_eq!(g.obj(id).tapped, tapped, "{} (pay={pay})", p.name);
            assert_eq!(g.player(A).life, if pay { 18 } else { 20 }, "{}", p.name);
            let arrange = oracle.split(r"\n").any(|line| line.contains("enters") &&
                (line.contains("scry ") || line.contains("surveil "))) ||
                p.chain.is_some_and(|c|c.target=="OrderTop");
            let chapter = matches!(p.name, "Jace's Saga" | "Urza's Saga");
            assert_eq!(g.stack.len(), usize::from(gain || arrange || chapter), "{}", p.name);
            if chapter || p.name == "Wrenn and One" {
                // The tap ability is granted on resolution of chapter I or the +1.
                assert_eq!(g.obj(id).counters.values().sum::<i32>(), 1, "{}", p.name);
                assert!(g.legal_mana_actions(A, &|s| s == id).is_empty());
                if !chapter {
                    let plus = g.legal_actions_of_card(A, id).into_iter()
                        .find(|a| matches!(a, Action::Activate { index: 0, .. })).unwrap();
                    g.submit(A, plus).unwrap();
                    assert_eq!(g.obj(id).counters.values().sum::<i32>(), 2);
                    assert!(g.legal_mana_actions(A, &|s| s == id).is_empty());
                }
                assert_eq!(g.stack.len(), 1);
                pass(&mut g);
                pass(&mut g);
                assert!(g.stack.is_empty());
            }
            if p.name == "Under-Construction Skyscraper" {
                skyscraper_levels(g.clone(), id);
            }
            if gain {
                pass(&mut g);
                pass(&mut g);
                assert_eq!(g.player(A).life, 21, "{}", p.name);
            }
            if tapped || ty.contains(&"Creature") || needs_crew {
                assert!(
                    g.legal_mana_actions(A, &|s| s == id).is_empty(),
                    "{}",
                    p.name
                );
                // Advance naturally to the next untap, including sickness removal.
                for _ in 0..120 {
                    if g.turn > 2
                        && g.active == A
                        && matches!(g.pending(), Decision::Priority { player: A })
                        && !g.obj(id).tapped
                    {
                        break;
                    }
                    let (who, act) = scenario::default_answer(&g).unwrap();
                    g.submit(who, act).unwrap();
                }
            }
            if needs_crew {
                assert!(g.legal_mana_actions(A, &|s| s == id).is_empty());
                let crew = g.legal_actions_of_card(A,id).into_iter()
                    .find(|a| matches!(a,Action::Activate {..})).unwrap();
                g.submit(A,crew).unwrap();
                pass(&mut g);
                pass(&mut g);
                assert!(g.is_creature(id));
            }
            let mut actual = Vec::new();
            for a in g.legal_mana_actions(A, &|s| s == id) {
                let mut branch = g.clone();
                let Action::ActivateMana { index, .. } = a else {
                    unreachable!()
                };
                branch.submit(A, a).unwrap();
                assert!(branch.obj(id).tapped, "{}", p.name);
                if filter {
                    assert_eq!(
                        branch
                            .battlefield
                            .iter()
                            .filter(|&&o| !g.obj(o).tapped && branch.obj(o).tapped)
                            .count(),
                        2,
                        "{}",
                        p.name
                    );
                }
                assert!(
                    branch.legal_mana_actions(A, &|s| s == id).is_empty(),
                    "{}",
                    p.name
                );
                assert_eq!(
                    branch.pending(),
                    Decision::Priority { player: A },
                    "{}",
                    p.name
                );
                let pool = &branch.player(A).pool;
                assert!(
                    pool.units()
                        .iter()
                        .all(|u| u.snow == ty.contains(&"Snow")
                            && u.is_free() != (oracle.contains("Spend this mana only to cast an artifact spell or activate an ability of an artifact source.")
                                || oracle.contains("This mana can't be spent to pay generic mana costs."))),
                    "{}",
                    p.name
                );
                let used = pool.counts();
                let marker = ["{W}", "{U}", "{B}", "{R}", "{G}", "{C}"]
                    [used.iter().position(|&n| n > 0).unwrap()];
                let rule = oracle
                    .split("\\n")
                    .find(|s| {
                        s.split_once("Add ").is_some_and(|(_, mana)| {
                            mana.contains(marker)
                                || mana.contains("any color")
                                || mana.contains("any one color")
                        })
                    })
                    .unwrap();
                let lost = if p.name == "Temur Elevator" {
                    assert!(!g.has_city_blessing(A));
                    assert!(rule.contains("If you don't have the city's blessing, you lose 1 life."));
                    1
                } else if rule.contains("Pay 1 life") {
                    1
                } else {
                    rule.split_once(" deals ")
                        .map_or(0, |(_, v)| v[..1].parse::<i32>().unwrap())
                };
                assert_eq!(
                    branch.player(A).life,
                    g.player(A).life - lost,
                    "{} {marker}",
                    p.name
                );
                assert_eq!(branch.stack.len(), g.stack.len(), "{}", p.name);
                let shown = p.mana_risk.and_then(|risk| risk.for_ability(index))
                    .map_or(0, ManaRisk::loss);
                assert_eq!(shown, lost, "{} {marker}", p.name);
                actual.push(used);
            }
            actual.sort();
            assert_eq!(actual, expected, "{}", p.name);
        }
        support::record(p.name);
        tested += 1;
    }
    assert!(tested >= 160);
    println!("Checked {tested} mana producers, including alternate entry payments");
}

fn skyscraper_levels(mut g: Game, id: mtg_engine::ObjectId) {
    // Pay with an explicit Forest so the Skyscraper stays available to tap.
    let forests: Vec<_> = g.battlefield.iter().copied().filter(|&s| s != id).collect();
    assert_eq!(forests.len(), 8);
    for (i, forest) in forests.into_iter().enumerate() {
        let pay = g.legal_mana_actions(A, &|s| s == forest).into_iter().next().unwrap();
        g.submit(A, pay).unwrap();
        let level_up = g.legal_actions_of_card(A, id).into_iter()
            .find(|a| matches!(a, Action::Activate { .. })).unwrap();
        g.submit(A, level_up).unwrap();
        pass(&mut g);
        pass(&mut g);
        let level = i as i32 + 1;
        assert_eq!(g.obj(id).counters.values().sum::<i32>(), level);
        assert_eq!(g.player(A).pool.total(), 0);
        let mut produced = Vec::new();
        for action in g.legal_mana_actions(A, &|s| s == id) {
            let Action::ActivateMana { index, .. } = action else { unreachable!() };
            let mut branch = g.clone();
            branch.submit(A, action).unwrap();
            assert!(branch.obj(id).tapped);
            if level == 8 && index != 0 {
                let Decision::Arrange { player: A, purpose: mtg_engine::decision::Purpose::Scry, cards, .. }
                    = branch.pending() else { panic!("expected scry 1, got {:?}", branch.pending()) };
                let top = *g.player(A).library.last().unwrap();
                assert_eq!(cards, [top]);
                branch.submit(A, Action::Arrange { piles: vec![vec![], vec![top]] }).unwrap();
                assert_eq!(branch.player(A).library.first(), Some(&top));
            }
            assert!(mana_ready(&branch));
            let pool = &branch.player(A).pool;
            assert_eq!(pool.units().len(), 1);
            assert_eq!(pool.units()[0].source, Some(id));
            assert!(pool.units()[0].is_free());
            produced.push(pool.counts());
        }
        produced.sort();
        assert_eq!(produced, expected("Add {C}. Add {W}, {B}, {G}, or {C}."), "level {level}");
    }
}

fn check_archive(db:&mut CardDb,name:&str) {
    for funded in [false,true] {
        let field=if funded {vec![name,"Forest"]} else {vec![name]};
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":["Lord of Atlantis","Lord of Atlantis"]},{}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let source=g.battlefield[0];
        let actions=g.legal_mana_actions(A,&|id|id==source);
        let tap=actions.iter().find(|a|matches!(a,Action::ActivateMana{index:0,..})).unwrap();
        let mut ordinary=g.clone();
        ordinary.submit(A,tap.clone()).unwrap();
        assert_eq!(ordinary.player(A).pool.counts(),[0,0,0,0,0,1]);
        let filter=actions.into_iter().find(|a|matches!(a,Action::ActivateMana{index:1,color:None,..}));
        assert_eq!(filter.is_some(),funded);
        if let Some(action)=filter {
            g.submit(A,action).unwrap();
            assert!(matches!(g.pending(),Decision::Allocate{..}));
            g.submit(A,Action::Allocate{amounts:vec![0,2,0,0,0]}).unwrap();
            assert!(g.battlefield.iter().all(|&id|g.obj(id).tapped));
            assert_eq!(g.player(A).pool.counts(),[0,2,0,0,0,0]);
            assert!(g.player(A).pool.units().iter().all(|u|u.source==Some(source)&&!u.is_free()));
            let printed=g.player(A).hand[0];
            let conjured=g.player(A).hand[1];
            std::sync::Arc::make_mut(&mut g.objects[conjured.0 as usize]).ext.outsider=true;
            assert!(g.check_action(A,&Action::cast(printed,vec![])).is_err());
            g.submit(A,Action::cast(conjured,vec![])).unwrap();
            assert_eq!(g.player(A).pool.total(),0);
        }
    }
}

#[test]
fn filters_need_external_mana_and_pay_colored_costs() {
    let mut tested = 0;
    for p in CARDS {
        if p.name=="The Mystical Archive" {
            check_archive(&mut catalog_db(&[]),p.name);
            support::record(p.name);
            tested+=1;
            continue;
        }
        // The second mode carries a counter rider, tested with both cast types in land_wave.
        if p.name=="Guildmages' Forum" {continue;}
        if p.name == "Interplanar Beacon" {
            assert!(ridge_mana(&mut catalog_db(&[]), p));
            support::record(p.name);
            tested += 1;
            continue;
        }
        if p.name == "Opal Palace" {
            let mut db=catalog_db(&[]);
            for funded in [true,false] {
                let field=if funded {vec![p.name,"Forest"]} else {vec![p.name]};
                let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":field},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                g.add_commander(A,db.get("Isamaru, Hound of Konda").unwrap());
                g.refresh();
                let palace=g.battlefield[0];
                let choices=g.legal_mana_actions(A,&|id|id==palace);
                let filter=choices.into_iter().find(|act|matches!(act,Action::ActivateMana{index:1,..}));
                assert_eq!(filter.is_some(),funded);
                if let Some(action)=filter {
                    g.submit(A,action).unwrap();
                    assert!(g.battlefield.iter().all(|&id|g.obj(id).tapped));
                    assert_eq!(g.player(A).pool.counts()[0],1);
                }
            }
            support::record(p.name);
            tested+=1;
            continue;
        }
        if p.name == "Orb of Dragonkind" {
            dragon_orb(p, true);
            support::record(p.name);
            tested += 1;
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="land_mana" && c.cost.contains("legendPair")) {
            let mut db=CardDb::from_texts([p.script,"Name:Seed\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ C",
                "Name:Probe\nManaCost:W U\nTypes:Legendary Artifact"]);
            for funded in [false,true] {
                let field=if funded {vec![p.name,"Seed"]} else {vec![p.name]};
                let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":field,"hand":["Probe"]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                let cast=Action::cast(g.player(A).hand[0],vec![]);
                assert_eq!(g.submit(A,cast).is_ok(),funded,"{} auto",p.name);
                assert_eq!(g.player(A).pool.counts(),[0;6]);
                assert!(g.battlefield.iter().all(|&id|g.obj(id).tapped==funded));
            }
            tested+=1;
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="land_mana" && c.cost.contains("filter")) {
            if p.script.contains("Cost$ 1 T |") {
                // A colourless tap cannot cover a coloured spell. An external
                // mana source must fund the filter, never the land itself.
                let c=p.chain.unwrap();
                let i=c.cost.split(',').enumerate().position(|(i,m)|m=="filter" && c.ops[i].1==1).unwrap();
                let out=c.ops[i].0;
                let color=if out=="*" {"B"} else {&out[..1]};
                let spell=format!("Name:Filter Probe\nManaCost:{color}\nTypes:Artifact");
                let mut db=CardDb::from_texts([p.script,&spell,"Name:Seed\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ C"]);
                for funded in [false,true] {
                    let field=if funded {vec![p.name,"Seed"]} else {vec![p.name]};
                    let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":field,"hand":["Filter Probe"]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                    let id=g.battlefield[0];
                    let menu=g.legal_mana_actions(A,&|x|x==id);
                    let option=menu.into_iter().find(|x|matches!(x,Action::ActivateMana{index,color:chosen,..} if *index==i && (out!="*" || format!("{:?}",chosen.unwrap())==color)));
                    assert_eq!(option.is_some(),funded,"{}",p.name);
                    let cast=Action::cast(g.player(A).hand[0],vec![]);
                    let mut auto=g.clone();
                    assert_eq!(auto.submit(A,Action::cast(auto.player(A).hand[0],vec![])).is_ok(),funded,"{} auto",p.name);
                    assert!(auto.battlefield.iter().all(|&id|auto.obj(id).tapped==funded));
                    if let Some(a)=option {g.submit(A,a).unwrap();}
                    assert_eq!(g.submit(A,cast).is_ok(),funded,"{}",p.name);
                    assert_eq!(g.player(A).pool.counts(),[0;6]);
                    assert!(g.battlefield.iter().all(|&id|g.obj(id).tapped==funded));
                }
                tested+=1;
                support::record(p.name);
            }
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="costed_mana" && c.cost=="inst,inst") {
            let mut db=catalog_db(&["Name:Red Test\nManaCost:R\nTypes:Instant\nA:SP$ GainLife | LifeAmount$ 2",
                "Name:Red Relic\nManaCost:R\nTypes:Artifact"]);
            for funded in [true,false] {
                let mut fields=vec![p.name];
                if funded {fields.push("Forest");}
                let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
                    "players":[{"battlefield":fields,"hand":["Red Test","Red Relic"]},{}],
                    "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                let a=PlayerId(0);
                let id=g.battlefield[0];
                let filter:Vec<_>=g.legal_mana_actions(a,&|s|s==id).into_iter()
                    .filter(|action|matches!(action,Action::ActivateMana{index:1,..})).collect();
                assert_eq!(filter.len(),if funded{5}else{0});
                let cast=Action::cast(g.player(a).hand[0],vec![]);
                assert!(g.check_action(a,&Action::cast(g.player(a).hand[1],vec![])).is_err());
                if funded{
                    let red=filter.into_iter().find(|x|matches!(x,Action::ActivateMana{color:Some(mtg_engine::mana::Color::R),..})).unwrap();
                    g.submit(a,red).unwrap();
                    assert!(g.check_action(a,&Action::cast(g.player(a).hand[1],vec![])).is_err());
                    g.submit(a,cast).unwrap();
                } else { assert!(g.check_action(a,&cast).is_err()); }
            }
            support::record(p.name);
            tested+=1;
            continue;
        }
        let Some(symbols) = p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("Oracle:"))
            .and_then(|text| text.split("\\n").find_map(|line|line.strip_prefix("{1}, {T}: Add ")))
        else {
            continue;
        };
        if p.name=="Cormela, Glamour Thief" {
            let mut local=catalog_db(&["Name:Trial Instant\nManaCost:U B R\nTypes:Instant\nA:SP$ GainLife | LifeAmount$ 1","Name:Trial Relic\nManaCost:U B R\nTypes:Artifact"]);
            for funded in [false,true] {
                let field=if funded{vec![p.name,"Forest"]}else{vec![p.name]};
                let mut g=scenario::build(&mut local,&serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":field,"hand":["Trial Instant","Trial Relic"]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                let source=g.battlefield[0];
                assert_eq!(!g.legal_mana_actions(A,&|i|i==source).is_empty(),funded);
                assert!(g.submit(A,Action::cast(g.player(A).hand[1],vec![])).is_err());
                assert_eq!(g.submit(A,Action::cast(g.player(A).hand[0],vec![])).is_ok(),funded);
                assert_eq!(g.obj(source).tapped,funded);
                assert_eq!(g.player(A).pool.counts(),[0;6]);
            }
            support::record(p.name);tested+=1;continue;
        }
        // A choice of single colors is not a multicolor bundle. Test each
        // color against an external colorless source and its absence.
        let costs = if symbols.contains(", or ") {
            symbols.trim_end_matches('.').split(", ").map(|s| s.trim_start_matches("or ").trim_matches(['{','}']).to_owned()).collect::<Vec<_>>()
        } else if symbols.split('.').next()==Some("one mana of any color") {
            // The other tap mode on Rootrider Faun already pays green.
            if matches!(p.name, "Heap Gate" | "Study Hall" | "Abstergo Entertainment") {"WUBRG".chars().map(|c|c.to_string()).collect()} else {vec!["B".to_owned()]}
        } else {
            vec![symbols.trim_end_matches('.').replace("}{", " ").replace(['{', '}'], "")]
        };
        for cost in costs {
        let probe = format!("Name:Trial {}\nManaCost:{cost}\nTypes:Artifact", p.name);
        let mut local = catalog_db(&[&probe,"Name:Trial Seed\nManaCost:no cost\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ C | SpellDescription$ Add {C}."]);
        for funded in [false, true] {
            // Two copies of a dual-mode filter can fund each other.
            let multi=p.chain.is_some_and(|c|c.target=="ManaModes") || p.script.contains("{T}: Add {C}.");
            let mut fields=vec![p.name];
            if funded { fields.push("Trial Seed"); }
            else if !multi { fields.push(p.name); }
            let fixture = serde_json::from_value(json!({
                "name":p.name,
                "players":[{"hand":[format!("Trial {}",p.name)],"battlefield":fields,"library":["Forest"]},
                    {"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut local, &fixture).unwrap();
            let source = g.battlefield[0];
            assert_eq!(
                g.legal_mana_actions(A, &|id| id == source).iter()
                    .any(|a|matches!(a,Action::ActivateMana{index,..} if !multi || *index==1)),
                funded,
                "{}",
                p.name
            );
            let card = g.player(A).hand[0];
            assert_eq!(
                !g.legal_actions_of_card(A, card).is_empty(),
                funded,
                "{}",
                p.name
            );
            assert_eq!(
                g.submit(A, Action::cast(card, vec![])).is_ok(),
                funded,
                "{}",
                p.name
            );
            assert_eq!(g.stack.len(), usize::from(funded));
            assert_eq!(g.player(A).pool.counts(), [0; 6]);
            assert!(g.battlefield.iter().all(|&id| g.obj(id).tapped == funded));
        }
        }
        tested += 1;
        support::record(p.name);
    }
    assert!(tested >= 20);
}

#[test]
fn reveal_hand_on_entry() {
    use mtg_engine::decision::{Opt, Purpose};
    let mut db = catalog_db(&[]);
    let mut count = 0;
    for p in CARDS {
        let Some((_, oracle)) = p
            .script
            .split_once("Oracle:As this land enters, you may reveal ")
        else {
            continue;
        };
        let label = oracle.split_once(" card from your hand.").unwrap().0;
        let mut hand = vec![p.name, "Sol Ring"];
        for t in label.split_once(' ').unwrap().1.split(" or ") {
            hand.push(match t {
                "Soldier" => "Elite Vanguard",
                "Dragon" => "Shivan Dragon",
                "Goblin" => "Raging Goblin",
                "Kithkin" => "Amrou Scout",
                "Elemental" => "Air Servant",
                "Elf" => "Llanowar Elves",
                "Giant" => "Hill Giant",
                "Faerie" => "Zephyr Sprite",
                "Merfolk" => "Merfolk of the Pearl Trident",
                basic => basic,
            });
        }
        if hand.len() == 3 {
            hand.push(hand[2]);
        }
        if label.contains("Island") || label.contains("Plains") {
            hand.push("Tundra");
        }
        let fixture = serde_json::from_value(json!({
            "name":p.name,"players":[{"hand":hand,"library":["Island"]},{"hand":hand,"library":["Island"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let ids = g.player(A).hand.clone();
        g.submit(A, g.legal_actions_of_card(A, ids[0])[0].clone())
            .unwrap();
        if p.name == "Temple of the Dragon Queen" {
            assert!(matches!(g.pending(), Decision::PickOptions {
                player: A, purpose: Purpose::ChooseColor, options, ..
            } if options.len() == 5));
            g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
        }
        assert!(
            matches!(g.pending(), Decision::PickOptions{player:A,purpose:Purpose::PayCost, options, ..} if options==[Opt::Yes,Opt::No]),
            "{} {:?}",
            p.name,
            g.pending()
        );
        let check = |trial: &Game, tapped| {
            assert_eq!(trial.battlefield.len(), 1);
            let id = trial.battlefield[0];
            assert_eq!(trial.obj(id).tapped, tapped, "{}", p.name);
            assert_eq!(trial.legal_mana_actions(A, &|s| s == id).is_empty(), tapped);
            assert_eq!(trial.player(A).hand, ids[1..]);
        };
        let mut decline = g.clone();
        let no = decline
            .submit(A, Action::PickOptions { picks: vec![1] })
            .unwrap();
        assert!(!no
            .iter()
            .any(|e| matches!(e, mtg_engine::Event::Revealed { .. })));
        check(&decline, true);
        g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
        let Decision::PickCards {
            player: A,
            purpose: Purpose::CostReveal,
            options,
            min: 1,
            max: 1,
            ..
        } = g.pending()
        else {
            panic!("{} {:?}", p.name, g.pending())
        };
        assert_eq!(options, ids[2..], "{}", p.name);
        assert!(g
            .clone()
            .submit(
                A,
                Action::PickCards {
                    cards: vec![ids[1]]
                }
            )
            .is_err());
        for id in options {
            let mut trial = g.clone();
            let events = trial
                .submit(A, Action::PickCards { cards: vec![id] })
                .unwrap();
            assert!(events
                .iter()
                .any(|e| matches!(e,mtg_engine::Event::Revealed {player:A,cards} if cards==&[id])));
            check(&trial, false);
        }
        support::record(p.name);
        count += 1;
    }
    eprintln!("verified {count} reveal lands");
    assert!(count >= 15);
}

#[test]
fn state_at_land_entry() {
    let mut db = catalog_db(&[]);
    let mut count = 0;
    for p in CARDS {
        let walker = p
            .script
            .contains("ConditionPresent$ Planeswalker.YouCtrl | ConditionCompare$ EQ0");
        let life = p
            .script
            .contains("Oracle:This land enters tapped unless a player has 13 or less life.");
        if !(walker || life) || !p.script.contains("Types:Land\n") {
            continue;
        }
        let teferi = "Teferi, Time Raveler";
        for (ours, theirs, ours_pw, their_pw) in [
            (14, 14, false, false),
            (14, 14, true, false),
            (14, 14, false, true),
            (13, 20, false, true),
            (20, 13, true, false),
            (1, 1, true, true),
        ] {
            let fixture = serde_json::from_value(json!({
                "name":p.name,"players":[
                    {"hand":[p.name,teferi], "life":ours,"battlefield":[if ours_pw {teferi} else {"Sol Ring"}],"library":["Island"]},
                    {"life":theirs,"battlefield":[if their_pw {teferi} else {"Swamp"}],"library":["Island"]}],
                "start":{"turn":2,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db, &fixture).unwrap();
            let hand = g.player(A).hand[0];
            let play = g
                .legal_actions_of_card(A, hand)
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap();
            g.submit(A, play).unwrap();
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).def.name == p.name)
                .unwrap();
            let tapped = if walker {
                !ours_pw
            } else {
                ours > 13 && theirs > 13
            };
            assert_eq!(
                g.obj(id).tapped,
                tapped,
                "{} {ours} {theirs} {ours_pw} {their_pw}",
                p.name
            );
            assert_eq!(g.legal_mana_actions(A, &|s| s == id).is_empty(), tapped);
            assert!(g.stack.is_empty());
            count += 1;
        }
        support::record(p.name);
    }
    eprintln!("{count} conditional entries");
    assert!(count >= 90);
}

#[test]
fn conditional_entry_counts_only_our_existing_lands() {
    let mut db = catalog_db(&[]);
    let mut count = 0;
    let mut errors = Vec::new();
    for p in CARDS {
        let Some((_, condition)) = p
            .script
            .split_once("Oracle:")
            .and_then(|(_, s)| s.split_once("This land enters tapped unless you control "))
        else {
            continue;
        };
        let rule = condition.split('.').next().unwrap();
        if rule == "a planeswalker" {
            continue; // state_at_land_entry checks both controllers.
        }
        let cases: &[&[&str]] = &[
            &[],
            &["Forest", "Forest"],
            &["Forest", "Forest", "Forest"],
            &["Forest"],
            &["Plains"],
            &["Swamp"],
            &["Swamp", "Swamp", "Swamp"],
            &["Mountain", "Mountain", "Mountain"],
            &["Mountain"],
            &["Island"],
            &["Plains", "Island"],
            &["Plains", "Plains", "Mountain"],
            &["Tundra"],
            &["Snow-Covered Island", "Wastes"],
            &["Tundra", "Underground Sea"],
            &["Tundra", "Forest", "Wastes"],
            &["Plains", "Plains", "Tundra"],
            &["Island", "Snow-Covered Island", "Forest"],
            &["Tundra", "Underground Sea", "Snow-Covered Island"],
        ];
        for &lands in cases {
            let mut field = lands.to_vec();
            field.push("Sol Ring");
            let fixture=serde_json::from_value(json!({
                "name":p.name,"players":[{"hand":[p.name],"battlefield":field,"library":["Island"]},
                {"battlefield":["Island","Plains","Swamp","Forest","Mountain"],"library":["Island"]}],
                "start":{"turn":2,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db, &fixture).unwrap();
            let hand = g.player(A).hand[0];
            let action = g.legal_actions_of_card(A, hand).into_iter().next().unwrap();
            g.submit(A, action).unwrap();
            let id = g
                .battlefield
                .iter()
                .copied()
                .find(|&id| g.obj(id).def.name == p.name)
                .unwrap();
            let untapped = match rule {
                "three or more other Mountains" => lands.iter().filter(|&&l| l == "Mountain").count() >= 3,
                "three or more other Swamps" => lands.iter().filter(|&&l| matches!(l, "Swamp" | "Underground Sea")).count() >= 3,
                "three or more other Forests" => lands.iter().filter(|&&l| l == "Forest").count() >= 3,
                "three or more other Plains" => lands.iter()
                    .filter(|&&l| matches!(l, "Plains" | "Tundra")).count() >= 3,
                "three or more other Islands" => lands.iter()
                    .filter(|&&l| matches!(l, "Island" | "Snow-Covered Island" | "Tundra" | "Underground Sea"))
                    .count() >= 3,
                "two or fewer other lands" => lands.len() <= 2,
                "two or more other lands" => lands.len() >= 2,
                "a basic land" => lands.iter().any(|&l| !matches!(l, "Tundra" | "Underground Sea")),
                "two or more basic lands" => {
                    lands
                        .iter()
                        .filter(|&&l| !matches!(l, "Tundra" | "Underground Sea"))
                        .count()
                        >= 2
                }
                _ => lands.iter().any(|&l| match l {
                    "Tundra" => rule.contains("Plains") || rule.contains("Island"),
                    "Underground Sea" => rule.contains("Island") || rule.contains("Swamp"),
                    "Snow-Covered Island" => rule.contains("Island"),
                    other => rule.contains(other),
                }),
            };
            // Untapped entry may first require a mode choice or a target.
            if !mana_ready(&g) {
                advance_mana_fixture(&mut g, mana_ready);
            }
            if g.obj(id).tapped == untapped
                || g.legal_mana_actions(A, &|s| s == id).is_empty() == untapped
            {
                errors.push(format!(
                    "{} {:?} expected untapped={}",
                    p.name, lands, untapped
                ));
                break;
            }
            count += 1;
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
    assert!(count >= 480);
    eprintln!("verified {count} conditional land entries");
}
fn crest_mana(db: &mut CardDb, p: &Printing) {
    let fixture = serde_json::from_value(json!({
        "name":p.name,
        "players":[{"battlefield":[p.name,"Forest","Island"]},{}],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let g = scenario::build(db, &fixture).unwrap();
    let id = g.battlefield[0];
    let mut colors = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for a in g.legal_mana_actions(A, &|x| x == id) {
        let Action::ActivateMana {index, color, ..} = a else { unreachable!() };
        seen.insert(index);
        let mut h = g.clone();
        h.submit(A, a).unwrap();
        for _ in 0..8 {
            if matches!(h.pending(), Decision::Priority{..}) { break; }
            let (who, choice) = scenario::default_answer(&h).unwrap();
            h.submit(who, choice).unwrap();
        }
        assert!(matches!(h.pending(),Decision::Priority{..}));
        assert!(h.obj(id).tapped);
        let unit = h.player(A).pool.units();
        assert!(unit.iter().all(|u| u.source == Some(id)));
        let mut actual: Vec<_> = unit.iter().map(|u| u.color).collect();
        actual.sort_unstable();
        let pay = index == 1 && matches!(p.name, "Hashep Oasis" | "Ipnu Rivulet" | "Ramunap Ruins");
        assert_eq!(h.player(A).life, 20 - i32::from(pay));
        if let Some(c) = color {
            assert!(unit.iter().all(|u| u.color() == Some(c)), "{}", p.name);
        }
        let expect = match (p.name,index) {
            ("Accomplished Alchemist" | "Baldur's Gate" | "Crypt of Agadeem", 1)
            | ("Gyre Sage", _) => vec![],
            ("Coral Atoll", _) => vec![1,5],
            ("Firemind Vessel", _) => {
                assert!(actual[0] < actual[1] && actual[1] < 5);
                assert_eq!(actual.len(),2);
                continue;
            }
            ("Gwenna, Eyes of Gaea", _) => {
                assert!(unit.iter().all(|u| !u.is_free() && u.color < 5));
                assert_eq!(actual.len(),2);
                continue;
            }
            ("Dalakos, Crafter of Wonders" | "Renowned Weaponsmith", _) => {
                assert!(unit.iter().all(|u| !u.is_free()));
                vec![5,5]
            }
            ("Five Hundred Year Diary" | "Port of Karfell", _) | ("Ipnu Rivulet",1) => vec![1],
            ("Memorial to Glory",_) => vec![0],
            ("Crypt of Agadeem" | "Dakmor Salvage" | "Memorial to Folly",_) => vec![2],
            ("Ramunap Ruins",1) => vec![3],
            ("Hashep Oasis",1) | ("Zhur-Taa Druid",_) => vec![4],
            ("Gallifrey Council Chamber" | "Cave of Temptation",0) => vec![5],
            _ if p.script.contains("Produced$ Any") || p.script.contains("Produced$ Combo")
              || p.script.contains("ManaReflected") => {
                assert_eq!(actual.len(),1);
                assert_eq!(!unit[0].is_free(),p.name == "Gallifrey Council Chamber");
                colors.push(actual[0]);
                continue;
            }
            _ => vec![5],
        };
        assert_eq!(actual,expect,"{} mode {}",p.name,index);
    }
    assert_eq!(seen.len(), p.script.lines().filter(|l|l.starts_with("A:AB$ Mana")).count(),"{}",p.name);
    colors.sort_unstable();
    match p.name {
        "Darigaaz's Caldera" => assert_eq!(colors,[2,3,4]),
        "Star Compass" => assert_eq!(colors,[1,4]),
        _ if p.script.contains("Produced$ Any") && p.name != "Baldur's Gate" =>
            assert_eq!(colors,[0,1,2,3,4],"{}",p.name),
        _ => (),
    }
}


// Test each mana index separately, including colors that share an activation,
// sources that consume energy, and the no-commander case of Command Chair.
fn tide_mana(db: &mut CardDb, p: &Printing) {
    use mtg_engine::{deck_notes::DeckNote, mana::Color, card::CounterKind};
    let mut lands=vec!["Island","Plains","Swamp","Mountain","Forest"].repeat(2);
    lands.push("Rumbling Baloth");
    let fixture = serde_json::from_value(json!({
        "name":p.name,
        "players":[{"hand":[p.name],"battlefield":lands,"graveyard":["Storm Crow","Shock"],"library":vec!["Island"; 8]}, {"library":["Forest","Forest"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = scenario::build(db,&fixture).unwrap();
    if p.name=="Cryptic Spires" {
        g.set_deck_note(A,p.name,DeckNote{colors:vec![Color::B,Color::G],..Default::default()});
    }
    let card=g.player(A).hand[0];
    let play=g.legal_actions_of_card(A,card).into_iter()
        .find(|a|matches!(a,Action::PlayLand{..}|Action::Cast{..})).expect(p.name);
    g.submit(A,play).unwrap();
    for _ in 0..140 {
        if g.turn>4 && g.active==A && g.step==mtg_engine::Step::Main1 && g.pending()==(Decision::Priority{player:A}) && g.stack.is_empty(){break}
        let (who,a)=scenario::default_answer(&g).unwrap();
        g.submit(who,a).unwrap();
    }
    assert_eq!(g.turn,6,"{}",p.name);
    let id=*g.battlefield.iter().find(|&&x|g.obj(x).card.name==p.name).expect(p.name);
    let mut actual=Vec::new();
    let energy=CounterKind::Named("ENERGY".into());
    for action in g.legal_mana_actions(A,&|x|x==id) {
        let Action::ActivateMana{index,color,..}=action else {unreachable!()};
        let mut h=g.clone();
        h.submit(A,action).unwrap();
        if p.name=="Wizard's Rockets" {
            assert!(matches!(h.pending(),Decision::PickNumber{min:0,max:10,..}));
            h.submit(A,Action::PickNumber{n:1}).unwrap();
            if color.is_none(){ h.submit(A,Action::Allocate{amounts:vec![0,0,0,1,0]}).unwrap(); }
            assert!(!h.battlefield.contains(&id));
            assert_eq!(h.stack.len(),1);
            pass(&mut h);pass(&mut h);
            assert_eq!(h.player(A).hand.len(),g.player(A).hand.len()+1);
        } else {
            assert_eq!(h.obj(id).tapped,p.name!="Barrels of Blasting Jelly");
        }
        let expected_energy=matches!((p.name,index),("Servant of the Conduit",0)|("Solar Transformer",1));
        assert_eq!(g.player_counter(A,&energy)-h.player_counter(A,&energy),i32::from(expected_energy));
        let units=h.player(A).pool.units();
        assert!(units.iter().all(|u|u.source==Some(id)&&u.is_free()!=matches!((p.name,index),("Freya Crescent"|"Altar of the Lost"|"Troyan, Gutsy Explorer",_)|("Jasmine Dragon Tea Shop",1)|("Pelargir Survivor",_))),"{}",p.name);
        if let Some(c)=color {assert!(units.iter().all(|u|u.color()==Some(c)));}
        actual.push((index,h.player(A).pool.counts()));
    }
    let modes:&[(&str,u32)]=match p.name {
        "Altar of the Lost"=>&[("WUBRG",2)],
        "Artificial Anomaly"|"Blighted Steppe"|"Blinkmoth Well"|"Cradle of the Accursed"|"Ominous Cemetery"|"Powerstone Shard"|"Volrath's Stronghold"=>&[("C",1)],
        "Avid Reclaimer"=>&[("GU",1)],
        "Barrels of Blasting Jelly"|"Command Bridge"|"Sphere of the Suns"|"Tender Wildguide"|"Ticket Turbotubes"=>&[("WUBRG",1)],
        "Black Tom Cassidy"=>&[("G",1)],
        "Canopy Tactician"=>&[("G",3)],
        "Captivating Cave"|"Planar Nexus"|"Starfleet Academy"=>&[("C",1),("WUBRG",1)],
        "Corrupted Grafstone"=>&[("UR",1)],
        "Rustic Clachan"=>&[("W",1)],
        "Sunset Strikemaster"=>&[("R",1)],
        "The Surgical Bay"=>&[("U",1)],
        "Tramway Station"=>&[("BR",1)],
        "Troyan, Gutsy Explorer"=>&[],
        "Cabal Stronghold"=>&[("C",1),("B",2)],
        "Command Chair"=>&[("WUBRG",3),("WUBRG",0)],
        "Crypt of the Eternals"=>&[("C",1),("UBR",1)],
        "Cryptic Spires"=>&[("BG",1)],
        "Treva's Ruins"=>&[("GWU",1)],
        "Agna Qel'a"=>&[("U",1)],
        "Bretagard Stronghold"|"Fertile Thicket"=>&[("G",1)],
        "Freya Crescent"|"Memorial to War"=>&[("R",1)],
        "Infernal Idol"=>&[("B",1)],
        "Heap Gate"|"Jasmine Dragon Tea Shop"|"Solar Transformer"=>&[("C",1),("WUBRG",1)],
        "Wizard's Rockets"=>&[("WUBRGR",1)],
        "Harabaz Druid"|"Servant of the Conduit"|"Loki's Scepter"|"Pelargir Survivor"=>&[("WUBRG",1)],
        "Blighted Gorge"|"Glimmerpost"|"Keldon Necropolis"|"Spawning Bed"|"Tomb of the Spirit Dragon"|"Unholy Grotto"=>&[("C",1)],
        _=>panic!("missing tide source {}",p.name)
    };
    let mut expected=Vec::new();
    for (index,(colors,amount)) in modes.iter().enumerate(){
        for c in colors.chars(){
            let mut counts=[0;6];
            counts["WUBRGC".find(c).unwrap()]=*amount;
            expected.push((index,counts));
        }
    }
    if p.name=="Troyan, Gutsy Explorer" {expected.push((0,[0,1,0,0,1,0]));}
    actual.sort();expected.sort();
    assert_eq!(actual,expected,"{}",p.name);
}

// Isolate printed mana modes with no counters, commander, draft notes,
// graveyard cards, creatures or tokens. delta_resolution supplies those
// prerequisites and checks each positive branch after playing the card.
fn delta_mana(db:&mut CardDb,p:&Printing) {
    let g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
        "players":[{"battlefield":[p.name,"Forest","Forest"],"library":["Plains"]},{}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    if p.name=="Cryptic Trilobite" { assert!(g.player(A).graveyard.iter().any(|&c|g.obj(c).card.name==p.name));return; }
    let id=g.battlefield[0];assert_eq!(g.obj(id).card.name,p.name);
    let mut actual=Vec::new();
    for act in g.legal_mana_actions(A,&|x|x==id) {
        let mut h=g.clone();
        h.submit(A,act).unwrap();
        assert!(h.player(A).pool.units().iter().all(|u|u.source==Some(id)));
        actual.push(h.player(A).pool.counts());
    }
    let modes=match p.name {
        "Channeler Initiate"|"Commander's Sphere"|"Cryptic Trilobite"|"Hidden Hideout"
        |"Paliano, the High City"
        |"Kykar, Wind's Fury"|"Lavinia, Foil to Conspiracy"|"Mox Amber"
        |"Rubble Rouser"|"Witch Engine"=>"",
        "Atzocan Seer"|"Heronblade Elite"|"Network Terminal"|"Patriar's Seal"|"Phyrexian Atlas"
        |"Public Thoroughfare"|"Stonework Packbeast"|"Team Transmitter"|"Undercover Skrull"
        |"Urn of Godfire"=>"WUBRG",
        "Eiganjo Castle"|"Karakas"|"The Fair Basilica"=>"W",
        "The Belligerent and Useless Island"=>"U",
        "Shizo, Death's Storehouse"|"The Dross Pits"=>"B",
        "Shinka, the Bloodsoaked Keep"|"The Autonomous Furnace"=>"R",
        "Khalni Garden"|"Marwyn, the Nurturer"|"Okina, Temple to the Grandfathers"
        |"Raucous Audience"|"The Hunter Maze"|"Tunnel Tipster"=>"G",
        "Rockface Village"=>"CR",
        "Urban Retreat"=>"GWU",
        "Ring of the Lucii"=>"CC",
        "Tinder Wall"=>"RR",
        "Sungrass Egg"=>"GW",
        "Contested Cliffs"|"Ghost Town"|"Honor-Worn Shaku"|"Library of Alexandria"
        |"Mystifying Maze"|"Pit of Offerings"|"Rath's Edge"|"Riptide Laboratory"
        |"Ruins of Oran-Rief"|"Scene of the Crime"|"Seaside Haven"|"Seraph Sanctuary"
        |"Spatial Anomaly"|"Springjack Pasture"|"Subspace Anomaly"|"Sunseed Nurturer"
        |"The Grey Havens"|"Unexplored Territory"|"Urza's Cave"|"Volatile Fault"
        |"Waste Land"|"Witch's Clinic"=>"C",
        _=>panic!("missing mana fixture {}",p.name),
    };
    let mut want=if p.name=="Paliano, the High City" { vec![[0;6]] }
    else if matches!(p.name,"Tinder Wall"|"Sungrass Egg"|"Ring of the Lucii") {
        vec![["W","U","B","R","G","C"].map(|c|modes.matches(c).count() as u32)]
    }else{
        modes.chars().map(|c|['W','U','B','R','G','C'].map(|s|u32::from(c==s))).collect()
    };
    actual.sort();want.sort();
    assert_eq!(actual,want,"{}",p.name);
}


// Independently enumerate mana on a board with no counters or entry events.
// nova_resolution exercises the alternative branches after meeting each condition.
fn nova_mana(db: &mut CardDb, p: &Printing) {
    let g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
        "players":[{"battlefield":[p.name,"Forest","Forest","Rumbling Baloth"],"library":["Plains"]},{}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let id = g.battlefield[0];
    assert_eq!(g.obj(id).card.name, p.name);
    let mut actual = Vec::new();
    for act in g.legal_mana_actions(A, &|x| x == id) {
        let mut h = g.clone();
        let Action::ActivateMana { index, .. } = act else {
            unreachable!()
        };
        h.submit(A, act).unwrap();
        for _ in 0..6 {
            if matches!(h.pending(), Decision::Priority { .. }) {
                break;
            }
            let (who, a) = scenario::default_answer(&h).unwrap();
            h.submit(who, a).unwrap();
        }
        let pool = &h.player(A).pool;
        assert!(pool.units().iter().all(|u| u.source == Some(id)));
        if p.name == "Abundant Countryside" {
            assert!(pool.units().iter().all(|u| u.is_free() == (index == 0)));
        }
        if p.name == "Ifnir Deadlands" {
            assert_eq!(h.player(A).life, 20 - index as i32);
        }
        actual.push(pool.counts());
    }
    let modes = match p.name {
        "Abandoned Air Temple" => "W",
        "Abundant Countryside" => "CWUBRG",
        "Abzan Devotee" => "WBG",
        "All-Fates Scroll"
        | "Barbed Sextant"
        | "Courier's Briefcase"
        | "Decanter of Endless Water"
        | "Inherited Envelope"
        | "Strength Bobblehead"
        | "Undiscovered Paradise" => "WUBRG",
        "Alena, Kessig Trapper"
        | "Kydele, Chosen of Kruphix"
        | "Nardole, Resourceful Cyborg"
        | "Shrine of Boundless Growth" => "0",
        "Arbor Adherent" | "Elementalist's Palette" => "WUBRG",
        "Crosis's Catacombs" | "Visage of Bolas" => "UBR",
        "Rith's Grove" => "RGW",
        "Darkwater Egg" => "UB",
        "Shadowblood Egg" => "BR",
        "Skycloud Egg" => "WU",
        "Fire Nation Palace" => "R",
        "Realm of Koh" => "B",
        "Ifnir Deadlands" => "CB",
        "Verdant Eidolon" | "Woodland Weavemaster" => "WUBRG",
        "Guild Globe" | "Terrarion" | "Relic of Sauron" => "combo",
        "Contaminated Landscape"
        | "Conversion Apparatus"
        | "Desert"
        | "Field of the Dead"
        | "Gargoyle Castle"
        | "Kher Keep"
        | "Osgood, Operation Double"
        | "Reliquary Tower"
        | "Roadside Reliquary"
        | "Sanctum of Eternity"
        | "Seething Landscape"
        | "Sheltering Landscape"
        | "The Forgotten Place"
        | "The Great Mound"
        | "Thought Vessel"
        | "Throne of Makindi"
        | "Twisted Landscape"
        | "Yavimaya Hollow" => "C",
        "Thawing Glaciers" => "",
        _ => panic!("unreviewed mana source {}", p.name),
    };
    if modes == "combo" {
        assert!(!actual.is_empty());
        for counts in actual {
            assert_eq!(counts.iter().sum::<u32>(), 2, "{}", p.name);
            assert_eq!(counts[5], 0);
            if p.name == "Guild Globe" {
                assert_eq!(counts.iter().filter(|&&n| n == 1).count(), 2)
            }
            if p.name == "Relic of Sauron" {
                assert_eq!(counts[0] + counts[4], 0)
            }
        }
        return;
    }
    let rows = |amount| {
        modes
            .chars()
            .map(move |c| ['W', 'U', 'B', 'R', 'G', 'C'].map(|s| u32::from(c == s) * amount))
    };
    let mut want = match p.name {
        "Darkwater Egg" | "Shadowblood Egg" | "Skycloud Egg" => {
            vec![["W", "U", "B", "R", "G", "C"].map(|c| modes.matches(c).count() as u32)]
        }
        "Arbor Adherent" => rows(1).chain(rows(4)).collect(),
        "Elementalist's Palette" => rows(1).chain([[0; 6]]).collect(),
        "Verdant Eidolon" => rows(3).collect(),
        "Woodland Weavemaster" => rows(g.card_view(id).power.unwrap() as u32).collect(),
        _ => rows(1).collect::<Vec<_>>(),
    };
    actual.sort();
    want.sort();
    assert_eq!(actual, want, "{}", p.name);
}

// Each of these has an exception to the fixed, unrestricted output model.
fn orbit_mana(db: &mut CardDb, p: &Printing) {
    use mtg_engine::{card::CounterKind, DevOp, Step, Target};
    let build = |db: &mut CardDb, field: Vec<&str>, opponent: Vec<&str>| {
        let fixture=serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":field,"hand":[p.name,"Bottle Gnomes"],"library":["Forest","Forest","Forest"]},
            {"battlefield":opponent,"library":["Island","Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &fixture).unwrap();
        let card = g.player(A).hand[0];
        let action = g
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. } | Action::Cast { .. }))
            .unwrap();
        g.submit(A, action).unwrap();
        if !g.stack.is_empty() {
            pass(&mut g);
            pass(&mut g)
        }
        let source = *g
            .battlefield
            .iter()
            .find(|&&c| g.obj(c).card.name == p.name)
            .unwrap();
        assert!(!g.obj(source).tapped);
        (g, source)
    };
    let check = |g: &Game, id, mut expected: Vec<[u32; 6]>, life: i32| {
        let mut actual = Vec::new();
        for a in g.legal_mana_actions(A, &|source| source == id) {
            let mut h = g.clone();
            h.submit(A, a).unwrap();
            assert!(h.stack.is_empty() && h.obj(id).tapped);
            assert_eq!(h.player(A).life, g.player(A).life - life);
            assert!(h
                .player(A)
                .pool
                .units()
                .iter()
                .all(|u| u.source == Some(id)));
            actual.push(h.player(A).pool.counts());
            assert!(h.legal_mana_actions(A, &|source| source == id).is_empty());
        }
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected, "{}", p.name);
    };
    match p.name {
        "Bonders' Enclave" => {
            for sufficient in [false, true] {
                let mut lands = vec!["Forest"; 3];
                lands.push(if sufficient {
                    "Rumbling Baloth"
                } else {
                    "Grizzly Bears"
                });
                let (mut g, id) = build(db, lands, vec!["Rumbling Baloth"]);
                check(&g, id, vec![[0, 0, 0, 0, 0, 1]], 0);
                let draw = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }));
                assert_eq!(draw.is_some(), sufficient);
                if let Some(a) = draw {
                    g.submit(A, a).unwrap();
                    assert!(g.obj(id).tapped);
                    assert_eq!(g.player(A).hand.len(), 1);
                    pass(&mut g);
                    pass(&mut g);
                    assert_eq!(g.player(A).hand.len(), 2);
                }
            }
        }
        "Island of Wak-Wak" => {
            let (mut g, id) = build(db, vec![], vec!["Grizzly Bears", "Wind Drake"]);
            check(&g, id, vec![], 0);
            let target = g.battlefield[1];
            let mut choices = g.legal_actions_of_card(A, id);
            assert_eq!(choices.len(), 1);
            let a = choices.pop().unwrap();
            assert!(
                matches!(&a,Action::Activate{choices,..} if choices.targets==[vec![Target::Object(target)]])
            );
            g.submit(A, a).unwrap();
            assert!(g.obj(id).tapped);
            pass(&mut g);
            pass(&mut g);
            assert_eq!(g.card_view(target).power, Some(0));
            assert_eq!(g.card_view(g.battlefield[0]).power, Some(2));
            for _ in 0..100 {
                if g.active != A && g.step == Step::Main1 {
                    break;
                }
                let (player, a) = scenario::default_answer(&g).unwrap();
                g.submit(player, a).unwrap();
            }
            assert_ne!(g.active, A);
            assert_eq!(g.card_view(target).power, Some(2));
        }
        "Horizon of Progress" => {
            for (field, output) in [
                (vec![], vec![]),
                (vec!["Swamp"], vec![[0, 0, 1, 0, 0, 0]]),
                (
                    vec!["Swamp", "Wastes", "Swamp"],
                    vec![[0, 0, 1, 0, 0, 0], [0, 0, 0, 0, 0, 1]],
                ),
            ] {
                let (g, id) = build(db, field, vec!["Island"]);
                check(&g, id, output, 1);
            }
        }
        "Vhal, Candlekeep Researcher" => {
            let (mut g, id) = build(
                db,
                vec!["Island", "Plains", "Forest", "Swamp", "Batterskull"],
                vec![],
            );
            check(&g, id, vec![], 0);
            for _ in 0..100 {
                if g.active == A
                    && g.step == Step::Main1
                    && !g.legal_mana_actions(A, &|c| c == id).is_empty()
                {
                    break;
                }
                let (player, a) = scenario::default_answer(&g).unwrap();
                g.submit(player, a).unwrap();
            }
            let gear = g.battlefield[4];
            for &c in &g.battlefield.clone()[..4] {
                g.dev(DevOp::Tap {
                    card: c,
                    tapped: true,
                })
                .unwrap();
            }
            check(&g, id, vec![[0, 0, 0, 0, 0, 3]], 0);
            g.dev(DevOp::Counters {
                card: id,
                kind: CounterKind::P1P1,
                delta: 2,
            })
            .unwrap();
            check(&g, id, vec![[0, 0, 0, 0, 0, 5]], 0);
            let cast = Action::cast(g.player(A).hand[0], vec![]);
            assert!(g.check_action(A, &cast).is_err());
            let tap = g.legal_mana_actions(A, &|c| c == id).pop().unwrap();
            g.submit(A, tap).unwrap();
            assert!(g.clone().submit(A, cast).is_err());
            // Casting from hand is forbidden. Spending three colorless mana on an ability is legal.
            let bounce = g
                .legal_actions_of_card(A, gear)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index: 0, .. }))
                .unwrap();
            g.submit(A, bounce).unwrap();
            assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 0, 0, 2]);
            pass(&mut g);
            pass(&mut g);
            assert!(g
                .player(A)
                .hand
                .iter()
                .any(|&c| g.obj(c).card.name == "Batterskull"));
        }
        _ => unreachable!(),
    }
}


// Modal mana sources require a separate projection of every printed mana
// choice. Never infer successful activation from a utility ability on the card.
fn utility_mana207(db: &mut CardDb, p: &Printing) -> bool {
    let n = p.name;
    let is_land = p
        .script
        .lines()
        .any(|s| s.starts_with("Types:") && s.contains("Land"));
    let (amount, uses, other, restricted) = match n {
        "Chromatic Orrery" => (5, "C", None, false),
        "Grim Monolith" => (3, "C", None, false),
        "Myr Reservoir" => (2, "C", None, true),
        "Gaea's Touch" => (2, "G", None, false),
        "Ally Encampment"
        | "Castle Doom"
        | "Sliver Hive"
        | "The Seedcore"
        | "Haven of the Spirit Dragon"
        | "Voldaren Estate" => (1, "CWUBRG", None, true),
        "Mudflat Village" => (1, "CB", None, true),
        "Lupinflower Village" => (1, "CW", None, true),
        "City of Shadows" => (2, "C", None, false),
        "Meria, Scholar of Antiquity" => (1, "G", Some("Memnite"), false),
        "Moonsnare Prototype" => (1, "C", Some("Memnite"), false),
        "Dragonbroods' Relic" => (1, "WUBRG", Some("Memnite"), false),
        "Gilded Goose" | "Diamond Kaleidoscope" | "Jack-o'-Lantern" => (1, "WUBRG", None, false),
        _ => return false,
    };
    let grave = n == "Jack-o'-Lantern";
    let token = matches!(n, "Diamond Kaleidoscope" | "Gilded Goose");
    let mut field = Vec::new();
    if !is_land && !grave {
        field.push(n);
    }
    if grave {
        field.push("Forest");
    }
    if token {
        field.extend(["Forest"; 3]);
    }
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({
"name":n,"players":[{"hand":if is_land{vec![n]}else{vec![]},
"battlefield":field,"graveyard":if grave{vec![n]}else{vec![]},
"library":["Island","Island","Island"]},{"library":["Mountain","Mountain","Mountain"]}],
"start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap();
    if is_land {
        let act = g
            .legal_actions_of_card(A, g.player(A).hand[0])
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. }))
            .unwrap();
        g.submit(A, act).unwrap();
    }
    let mut src = if grave {
        g.player(A).graveyard[0]
    } else {
        g.battlefield[0]
    };
    assert_eq!(g.obj(src).card.name, n);
    assert!(!g.obj(src).tapped);
    if other.is_some() || token {
        assert!(
            g.legal_mana_actions(A, &|i| i == src).is_empty(),
            "{n} missing cost"
        );
    }
    if let Some(other) = other {
        g = scenario::build(
            db,
            &serde_json::from_value(json!({
"name":n,"players":[{"battlefield":[n,other]},{}],
"start":{"turn":4,"active":0,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        src = g.battlefield[0];
        assert_eq!(g.obj(src).card.name, n);
    }
    if token {
        let make = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { index: 0, .. }))
            .unwrap();
        g.submit(A, make).unwrap();
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.battlefield.iter().filter(|&&i| g.obj(i).token).count(), 1);
        if n == "Gilded Goose" {
            for _ in 0..90 {
                if !g.obj(src).tapped && matches!(g.pending(), Decision::Priority { player: A }) {
                    break;
                }
                let (who, action) = scenario::default_answer(&g).unwrap();
                g.submit(who, action).unwrap();
            }
            assert!(!g.obj(src).tapped);
        }
    }
    if n == "City of Shadows" {
        let zero = g.legal_mana_actions(A, &|i| i == src);
        let mut h = g.clone();
        assert_eq!(zero.len(), 1);
        h.submit(A, zero[0].clone()).unwrap();
        assert!(h.obj(src).tapped && h.player(A).pool.units().is_empty());
        g.dev(mtg_engine::DevOp::Counters {
            card: src,
            kind: mtg_engine::card::CounterKind::Named("STORAGE".into()),
            delta: 2,
        })
        .unwrap();
    }
    let mut modes = vec![];
    for act in g.legal_mana_actions(A, &|i| i == src) {
        let mut h = g.clone();
        h.submit(A, act.clone()).unwrap();
        if let Decision::PickCards {
            options,
            min: 1,
            max: 1,
            ..
        } = h.pending()
        {
            assert_eq!(options.len(), 1);
            h.submit(A, Action::PickCards { cards: options }).unwrap();
        }
        assert_eq!(h.pending(), Decision::Priority { player: A }, "{n}");
        assert!(h.stack.is_empty());
        let pool = &h.player(A).pool;
        assert_eq!(pool.units().len(), amount, "{n}");
        let counts = pool.counts();
        let idx = counts.iter().position(|&k| k == amount as u32).unwrap();
        let loss = i32::from(n == "Voldaren Estate" && idx != 5);
        assert_eq!(h.player(A).life, 20 - loss);
        let Action::ActivateMana { index, .. } = act else {
            unreachable!()
        };
        assert_eq!(
            p.mana_risk
                .and_then(|r| r.for_ability(index))
                .map_or(0, ManaRisk::loss),
            loss,
            "{n} {counts:?}"
        );
        let marked = restricted && (idx != 5 || n == "Myr Reservoir");
        assert!(
            pool.units()
                .iter()
                .all(|u| u.source == Some(src) && u.is_free() != marked),
            "{n} {counts:?}"
        );
        modes.push(b"WUBRGC"[idx]);
        if other.is_some() {
            assert!(h.obj(g.battlefield[1]).tapped);
        }
        if token {
            assert!(!h.battlefield.iter().any(|&i| h.obj(i).token));
        }
        match n {
            "Gaea's Touch" => assert_eq!(h.obj(h.player(A).graveyard[0]).moved_from, Some(src)),
            "Jack-o'-Lantern" => {
                assert_eq!(h.obj(h.player(A).exile[0]).moved_from, Some(src));
                assert!(h.obj(g.battlefield[0]).tapped);
            }
            "Meria, Scholar of Antiquity" => assert!(!h.obj(src).tapped),
            _ => assert!(h.obj(src).tapped),
        }
        assert!(h.legal_mana_actions(A, &|i| i == src).is_empty());
    }
    modes.sort();
    let mut wanted = uses.as_bytes().to_vec();
    wanted.sort();
    assert_eq!(modes, wanted, "{n}");
    true
}

// These sources have a cost, entry condition or output not represented by
// the single-source, empty-battlefield fixture. Check both sides of each gate.
fn advance_mana_fixture(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let (who, action) = scenario::default_answer(g).unwrap();
        g.submit(who, action).unwrap();
    }
    panic!("mana fixture did not settle: {:?}", g.pending())
}

fn mana_ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { player: A })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}

fn untap_source(g: &mut Game) {
    let turn = g.turn;
    advance_mana_fixture(g, |h| {
        h.turn > turn && h.active == A && h.step == mtg_engine::Step::Main1 && mana_ready(h)
    });
}

// Reach max speed through damage on three different turns. Keep two copies
// of the source so an automatic payment cannot waste the second activation.
fn racing_sources(db: &mut CardDb, name: &str) -> Game {
    let mut g=scenario::build(db,&serde_json::from_value(json!({
       "name":name,"players":[{"battlefield":[name,"Mountain","Mountain","Mountain"],
       "hand":[name,"Shock","Shock","Shock","Sol Ring","Mind Stone"],"library":vec!["Forest";8]},
       {"library":vec!["Island";8]}],"start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap()).unwrap();
    let land = name == "Muraganda Raceway";
    let card = g.player(A).hand[0];
    let play = if land {
        Action::PlayLand { card, back: false }
    } else {
        Action::cast(card, vec![])
    };
    g.submit(A, play).unwrap();
    advance_mana_fixture(&mut g, mana_ready);
    let src = g.battlefield[0];
    for speed in 1..4 {
        assert_eq!(g.speed(A), speed);
        let actions = g.legal_mana_actions(A, &|c| c == src);
        assert_eq!(actions.len(), usize::from(land));
        if land {
            let mut hit = g.clone();
            hit.submit(A, actions[0].clone()).unwrap();
            assert_eq!(hit.player(A).pool.counts(), [0, 0, 0, 0, 0, 1]);
        }
        let shock = g.player(A).hand[0];
        assert_eq!(g.obj(shock).card.name, "Shock");
        g.submit(
            A,
            Action::cast(shock, vec![mtg_engine::Target::Player(PlayerId(1))]),
        )
        .unwrap();
        advance_mana_fixture(&mut g, mana_ready);
        assert_eq!(g.speed(A), speed + 1);
        untap_source(&mut g);
    }
    assert_eq!(g.speed(A), 4);
    assert_eq!(g.player(A).pool.total(), 0);
    for c in g.battlefield.clone() {
        if g.obj(c).card.name == "Mountain" {
            g.dev(mtg_engine::DevOp::Tap {
                card: c,
                tapped: true,
            })
            .unwrap();
        }
    }
    g.refresh();
    assert_eq!(
        g.battlefield
            .iter()
            .filter(|&&c| g.obj(c).card.name == name && !g.obj(c).tapped)
            .count(),
        2
    );
    g
}

fn summit_mana(db: &mut CardDb, p: &Printing) -> bool {
    use mtg_engine::{card::CounterKind, DevOp};
    let n = p.name;
    let oracle = p
        .script
        .lines()
        .find_map(|l| l.strip_prefix("Oracle:"))
        .unwrap_or("");
    let basic = match n {
        "Dormant Volcano" => "Mountain",
        "Dromar's Cavern" => "Island",
        "Everglades" => "Swamp",
        "Jungle Basin" => "Forest",
        "Karoo" => "Plains",
        "Vesuva" => "Island",
        _ => "",
    };
    if !basic.is_empty() {
        for pay in [false, true] {
            let field = if pay { vec![basic] } else { vec![] };
            let mut g=scenario::build(db,&serde_json::from_value(json!({
                "name":n,"players":[{"hand":[n],"battlefield":field,"library":["Forest","Forest"]},
                {"library":["Island","Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap()).unwrap();
            let card = g.player(A).hand[0];
            let old = g.battlefield.first().copied();
            g.submit(A, Action::PlayLand { card, back: false }).unwrap();
            if n != "Vesuva" {
                assert_eq!(g.stack.len(), 1, "{n}");
                assert_eq!(
                    g.obj(*g.battlefield.last().unwrap()).tapped,
                    n != "Dromar's Cavern"
                );
            }
            for _ in 0..20 {
                if mana_ready(&g) {
                    break;
                }
                let action = match g.pending() {
                    Decision::PickOptions { options, .. }
                        if options.contains(&mtg_engine::decision::Opt::Yes) =>
                    {
                        Action::yes(pay)
                    }
                    Decision::PickCards { options, .. }
                        if pay && options.contains(&old.unwrap()) =>
                    {
                        Action::PickCards {
                            cards: vec![old.unwrap()],
                        }
                    }
                    _ => scenario::default_answer(&g).unwrap().1,
                };
                g.submit(g.pending().player().unwrap(), action).unwrap();
            }
            assert!(mana_ready(&g), "{n}");
            if !pay {
                if n == "Vesuva" {
                    assert_eq!(g.battlefield.len(), 1);
                    assert_eq!(g.obj(g.battlefield[0]).def.name, n);
                    assert!(g.legal_mana_actions(A, &|_| true).is_empty());
                } else {
                    assert!(g.battlefield.is_empty(), "{n}");
                    assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, n);
                }
                continue;
            }
            let id = g.obj(card).moved_to.unwrap();
            assert!(g.battlefield.contains(&id), "{n}");
            if n == "Vesuva" {
                assert_eq!(g.obj(id).def.name, basic);
                assert!(g.battlefield.contains(&old.unwrap()));
            } else {
                assert_eq!(g.player(A).hand.len(), 1);
                assert_eq!(g.obj(g.player(A).hand[0]).moved_from, old);
            }
            if n != "Dromar's Cavern" {
                assert!(g.obj(id).tapped);
                assert!(g.legal_mana_actions(A, &|c| c == id).is_empty());
                untap_source(&mut g);
            }
            assert!(!g.obj(id).tapped);
            let mut actual = Vec::new();
            for a in g.legal_mana_actions(A, &|c| c == id) {
                let mut h = g.clone();
                h.submit(A, a).unwrap();
                assert!(h.obj(id).tapped);
                assert!(h.legal_mana_actions(A, &|c| c == id).is_empty());
                assert!(h
                    .player(A)
                    .pool
                    .units()
                    .iter()
                    .all(|u| u.source == Some(id) && u.is_free()));
                actual.push(h.player(A).pool.counts());
            }
            actual.sort();
            assert!(!actual.is_empty());
            assert_eq!(
                actual,
                expected(if n == "Vesuva" { "Add {U}." } else { oracle }),
                "{n}"
            );
        }
        return true;
    }
    let (cost, kind, amount, outputs) = match n {
        "Bolg's Company" => (vec!["Raging Goblin"], "", 0, expected(oracle)),
        "Evendo Brushrazer" => (vec!["Forest"], "", 0, expected(oracle)),
        "Grand Architect" => (vec![], "", 0, vec![[0, 0, 0, 0, 0, 2]]),
        "Jenson Carthalion, Druid Exile" => (vec!["Forest"; 5], "", 0, expected(oracle)),
        "Yurlok of Scorch Thrash" => (vec!["Forest"], "", 0, vec![[0, 0, 1, 1, 1, 0]]),
        "Mana Vault" => (vec![], "", 0, expected(oracle)),
        "Titans' Nest" => (vec![], "", 0, vec![[0, 0, 0, 0, 0, 1]]),
        "Lotus Blossom" => (
            vec![],
            "PETAL",
            3,
            expected("Add three mana of any one color."),
        ),
        "Mana Bloom" => (vec![], "CHARGE", 2, expected("Add one mana of any color.")),
        "Ramos, Dragon Engine" => (vec![], "P1P1", 10, expected(oracle)),
        "Runaway Steam-Kin" => (vec![], "P1P1", 3, expected(oracle)),
        "Endrider Catalyzer" | "Muraganda Raceway" => (vec![], "", 0, expected(oracle)),
        _ => return false,
    };
    let mut g = if matches!(n, "Endrider Catalyzer" | "Muraganda Raceway") {
        racing_sources(db, n)
    } else {
        let mut field = vec![n];
        field.extend(cost);
        let grave = if n == "Titans' Nest" {
            vec!["Memnite"]
        } else {
            vec![]
        };
        scenario::build(db,&serde_json::from_value(json!({
            "name":n,"players":[{"battlefield":field,"graveyard":grave,"library":["Memnite","Forest"]},
            {"library":["Island"]}],"start":{"turn":5,"active":0,"phase":"main1"}
        })).unwrap()).unwrap()
    };
    let src = g.battlefield[0];
    let k = if kind == "P1P1" {
        CounterKind::P1P1
    } else {
        CounterKind::Named(kind.into())
    };
    if amount > 0 {
        if n != "Lotus Blossom" {
            assert!(g.legal_mana_actions(A, &|c| c == src).is_empty());
        }
        g.dev(DevOp::Counters {
            card: src,
            kind: k.clone(),
            delta: amount,
        })
        .unwrap();
        g.refresh();
    }
    let mut actual = Vec::new();
    for a in g.legal_mana_actions(A, &|c| c == src) {
        let mut h = g.clone();
        h.submit(A, a).unwrap();
        advance_mana_fixture(&mut h, mana_ready);
        let free = !matches!(n, "Titans' Nest" | "Grand Architect");
        assert!(
            h.player(A)
                .pool
                .units()
                .iter()
                .all(|u| u.source == Some(src) && u.is_free() == free),
            "{n}"
        );
        let counts = h.player(A).pool.counts();
        actual.push(counts);
        assert!(h.legal_mana_actions(A, &|c| c == src).is_empty(), "{n}");
        match n {
            "Bolg's Company" | "Evendo Brushrazer" => {
                assert!(h.obj(src).tapped);
                assert_eq!(
                    h.obj(h.player(A).graveyard[0]).moved_from,
                    Some(g.battlefield[1])
                );
                if n == "Evendo Brushrazer" {
                    assert_eq!(
                        h.obj(h.player(A).exile[0]).moved_from,
                        g.player(A).library.last().copied()
                    );
                }
            }
            "Mana Bloom" | "Ramos, Dragon Engine" | "Runaway Steam-Kin" => {
                let left = match n {
                    "Mana Bloom" => 1,
                    "Ramos, Dragon Engine" => 5,
                    _ => 0,
                };
                assert_eq!(h.obj(src).counters.get(&k).copied().unwrap_or(0), left);
                assert!(!h.obj(src).tapped);
            }
            "Lotus Blossom" => {
                assert_eq!(h.obj(h.player(A).graveyard[0]).moved_from, Some(src));
            }
            "Titans' Nest" => {
                assert_eq!(
                    h.obj(h.player(A).exile[0]).moved_from,
                    Some(g.player(A).graveyard[0])
                );
            }
            "Jenson Carthalion, Druid Exile" | "Yurlok of Scorch Thrash" => {
                assert!(h.battlefield.iter().all(|&c| h.obj(c).tapped));
                if n == "Yurlok of Scorch Thrash" {
                    assert_eq!(h.player(PlayerId(1)).pool.counts(), counts);
                }
            }
            _ => assert!(h.obj(src).tapped),
        }
        assert!(matches!(h.pending(), Decision::Priority { player: A }));
    }
    actual.sort();
    assert!(!actual.is_empty(), "{n}");
    assert_eq!(actual, outputs, "{n}");
    true
}

// Check the printed combinations and restrictions separately from the
// activation suites. Lands enter via the land action, including choices.
fn alpine_mana(db: &mut CardDb, p: &Printing) -> bool {
    use mtg_engine::{card::CounterKind, decision::Opt, DevOp};
    let n = p.name;
    let (free,restricted)=match n {
        "Fabled Path of Searo Point" => ("R",""),
        "Adventurers' Guildhouse" | "Cathedral of Serra"
        | "Mountain Stronghold" | "Seafarer's Quay" | "Unholy Citadel" => ("",""),
        "Cactus Preserve" => ("G",""),
        "Black Tulip" => ("WWW UUU BBB RRR GGG",""),
        "Petalmane Baku" => ("W U B R G",""),
        "Oakhollow Village" => ("C","G"),
        "Valgavoth's Lair" | "Sol Grail" => ("R",""),
        "Queen's Diamond" => ("","WWW UUU BBB RRR GGG"),
        "Opal Palace" => ("C W",""),
        "Plaza of Heroes" => ("C W","W U B R G"),
        "Rootcoil Creeper" => ("W U B R G","WW UU BB RR GG"),
        "Turtle Lair" => ("C","W U B R G"),
        "Ronin, Shadow Stalker" => ("","WW UU BB RR GG"),
        "Three Tree City" => ("C WW UU BB RR GG",""),
        "The Eternity Elevator" => ("CCC WWWWWWWWWWWWWWWWWWWW UUUUUUUUUUUUUUUUUUUU BBBBBBBBBBBBBBBBBBBB RRRRRRRRRRRRRRRRRRRR GGGGGGGGGGGGGGGGGGGG",""),
        "Oasis Ritualist" => ("W U B R G WW UU BB RR GG",""),
        "Vivi Ornitier" => ("U R",""),
        "Food Chain" => ("","WWW UUU BBB RRR GGG"),
        _=>return false,
    };
    let land = p.script.lines().any(|s| {
        s.starts_with("Types:")
            && s.split_whitespace()
                .any(|t| t == "Land" || t == "Types:Land")
    });
    let mut field = match n {
        "Cactus Preserve" | "Opal Palace" | "Petalmane Baku" => vec!["Forest"],
        "Food Chain" => vec!["Runeclaw Bear"],
        "Three Tree City" => vec!["Forest", "Forest", "Runeclaw Bear", "Runeclaw Bear"],
        "Sol Grail" => vec!["Forest"; 3],
        "Plaza of Heroes" => vec!["Isamaru, Hound of Konda"],
        _ => vec![],
    };
    let mut hand = vec![];
    if land || n == "Sol Grail" {
        hand.push(n)
    } else {
        field.push(n)
    }
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({
            "name":n,"players":[{"battlefield":field,"hand":hand,"library":vec!["Island";15]},
            {"library":vec!["Island";15]}],"start":{"turn":1,"active":0,"phase":"main1"}
        }))
        .unwrap(),
    )
    .unwrap();
    if n == "Opal Palace" {
        g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
        g.refresh();
    }
    let id = if land || n == "Sol Grail" {
        let c = g.player(A).hand[0];
        g.submit(
            A,
            if land {
                Action::PlayLand {
                    card: c,
                    back: false,
                }
            } else {
                Action::cast(c, vec![])
            },
        )
        .unwrap();
        let old = if land {
            c
        } else {
            g.stack.last().unwrap().source
        };
        if matches!(n, "Three Tree City" | "Valgavoth's Lair" | "Sol Grail") {
            advance_mana_fixture(&mut g, |h| {
                matches!(h.pending(), Decision::PickOptions { .. })
            });
            let Decision::PickOptions { options, .. } = g.pending() else {
                unreachable!()
            };
            let pick = if n == "Three Tree City" {
                options
                    .iter()
                    .position(|x| matches!(x,Opt::Subtype(s)if s=="Bear"))
                    .unwrap()
            } else {
                assert_eq!(
                    options
                        .iter()
                        .filter(|x| matches!(x, Opt::Color(_)))
                        .count(),
                    5
                );
                3
            };
            g.submit(A, Action::PickOptions { picks: vec![pick] })
                .unwrap();
        }
        advance_mana_fixture(&mut g, mana_ready);
        let id = g.obj(old).moved_to.unwrap();
        assert!(g.battlefield.contains(&id));
        assert_eq!(
            g.obj(id).tapped,
            matches!(n, "Cactus Preserve" | "Valgavoth's Lair")
        );
        if g.obj(id).tapped {
            assert!(g.legal_mana_actions(A, &|c| c == id).is_empty());
            untap_source(&mut g);
        }
        id
    } else {
        *g.battlefield.last().unwrap()
    };
    assert_eq!(g.obj(id).card.name, n);
    assert!(!g.obj(id).tapped);
    let initial = g.legal_mana_actions(A, &|c| c == id);
    if free.is_empty() && restricted.is_empty() {
        assert!(land && initial.is_empty());
        assert!(g.player(A).pool.units().is_empty());
        return true;
    }
    if n == "Black Tulip" {
        assert!(initial.is_empty());
        for _ in 0..6 {
            untap_source(&mut g);
        }
    }
    let (kind, amount) = match n {
        "The Eternity Elevator" => (CounterKind::Named("CHARGE".into()), 20),
        "Queen's Diamond" => (CounterKind::Named("CHARGE".into()), 3),
        "Petalmane Baku" => (CounterKind::Named("KI".into()), 1),
        "Vivi Ornitier" => (CounterKind::P1P1, 1),
        _ => (CounterKind::P1P1, 0),
    };
    if amount > 0 {
        if n == "The Eternity Elevator" {
            assert_eq!(initial.len(), 1);
            let mut h = g.clone();
            h.submit(A, initial[0].clone()).unwrap();
            assert_eq!(h.player(A).pool.counts(), [0, 0, 0, 0, 0, 3]);
        }
        g.dev(DevOp::Counters {
            card: id,
            kind: kind.clone(),
            delta: amount,
        })
        .unwrap();
        g.refresh();
    }
    let mut observed = vec![];
    for a in g.legal_mana_actions(A, &|c| c == id) {
        let mut h = g.clone();
        h.submit(A, a).unwrap();
        if n == "Petalmane Baku" {
            let Decision::PickNumber { max, .. } = h.pending() else {
                panic!("expected KI amount, got {:?}", h.pending())
            };
            assert_eq!(max, 1);
            h.submit(A, Action::PickNumber { n: max }).unwrap();
        }
        advance_mana_fixture(&mut h, mana_ready);
        let pool = &h.player(A).pool;
        let unrestricted = pool.units().first().unwrap().is_free();
        assert!(pool
            .units()
            .iter()
            .all(|u| u.source == Some(id) && u.is_free() == unrestricted));
        observed.push((unrestricted, pool.counts()));
        match n {
            "Food Chain" => {
                let e = h.player(A).exile[0];
                assert_eq!(h.obj(e).moved_from, Some(g.battlefield[0]));
                assert!(!h.obj(id).tapped);
            }
            "Black Tulip" => assert_eq!(h.obj(h.player(A).exile[0]).moved_from, Some(id)),
            "Ronin, Shadow Stalker" => {
                assert_eq!(h.player(A).life, g.player(A).life - 2);
                assert!(!h.obj(id).tapped);
            }
            "Vivi Ornitier" => assert!(!h.obj(id).tapped),
            "Petalmane Baku" => {
                assert_eq!(h.obj(id).counters.get(&kind).copied().unwrap_or(0), 0);
                assert!(h.obj(g.battlefield[0]).tapped);
            }
            "Three Tree City" | "Opal Palace" => {
                assert!(h.obj(id).tapped);
                for &land in &g.battlefield {
                    if g.obj(land).card.name == "Forest" {
                        assert_eq!(h.obj(land).tapped, pool.counts()[5] == 0);
                    }
                }
            }
            "Oasis Ritualist" => {
                let exert = pool.total() == 2;
                assert!(h.obj(id).tapped);
                untap_source(&mut h);
                assert_eq!(h.obj(id).tapped, exert);
                if exert {
                    untap_source(&mut h);
                    assert!(!h.obj(id).tapped);
                }
            }
            _ => assert!(h.obj(id).tapped),
        }
    }
    let mut wanted = vec![];
    for (unrestricted, list) in [(true, free), (false, restricted)] {
        for mana in list.split_whitespace() {
            let mut row = [0u32; 6];
            for c in mana.chars() {
                row["WUBRGC".find(c).unwrap()] += 1;
            }
            wanted.push((unrestricted, row));
        }
    }
    observed.sort();
    wanted.sort();
    assert_eq!(observed, wanted, "{n}");
    true
}

// A variable counter payment and two-color modes need an explicit response
// after activating the source. Check costs before choosing the output.
fn ridge_mana(db: &mut CardDb, p: &Printing) -> bool {
    let n = p.name;
    let beacon = n == "Interplanar Beacon";
    if !matches!(
        n,
        "Haruspex" | "Interdimensional Web Watch" | "Interplanar Beacon"
    ) {
        return false;
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({
        "name":n,"players":[{"battlefield":[n],"hand":["Jace, Memory Adept","Air Elemental"]},{}],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap()).unwrap();
    let id = g.battlefield[0];
    let acts = g.legal_mana_actions(A, &|c| c == id);
    if n == "Haruspex" {
        use mtg_engine::{card::CounterKind, DevOp};
        g.dev(DevOp::Counters {
            card: id,
            kind: CounterKind::P1P1,
            delta: 3,
        })
        .unwrap();
        g.refresh();
        let mut seen = vec![];
        for a in g.legal_mana_actions(A, &|c| c == id) {
            let mut h = g.clone();
            h.submit(A, a).unwrap();
            assert!(matches!(
                h.pending(),
                Decision::PickNumber { min: 0, max: 3, .. }
            ));
            h.submit(A, Action::PickNumber { n: 2 }).unwrap();
            assert!(h.obj(id).tapped);
            assert_eq!(h.obj(id).counters.get(&CounterKind::P1P1), Some(&1));
            assert_eq!(h.player(A).pool.total(), 2);
            assert!(h
                .player(A)
                .pool
                .units()
                .iter()
                .all(|u| u.source == Some(id) && u.is_free()));
            seen.push(h.player(A).pool.counts());
        }
        seen.sort();
        let mut wanted: Vec<[u32; 6]> = (0..5)
            .map(|i| {
                let mut counts = [0; 6];
                counts[i] = 2;
                counts
            })
            .collect();
        wanted.sort();
        assert_eq!(seen, wanted);
        return true;
    }
    if beacon {
        assert_eq!(acts.len(), 1);
        let mut single = g.clone();
        single.submit(A, acts[0].clone()).unwrap();
        assert_eq!(single.player(A).pool.free_counts(), [0, 0, 0, 0, 0, 1]);
        assert!(single.obj(id).tapped);
        // Four Islands leave exactly three after funding the filter.
        for _ in 0..4 {
            g.create_card(A, db.get("Island").unwrap(), mtg_engine::Zone::Battlefield);
        }
        g.refresh();
    }
    let act=g.legal_mana_actions(A,&|c|c==id).into_iter().find(|a|matches!(a,Action::ActivateMana{index,color:None,..} if *index==usize::from(beacon))).unwrap();
    g.submit(A, act).unwrap();
    for i in 0..5 {
        for j in i..5 {
            let mut h = g.clone();
            let mut counts = [0; 6];
            counts[i] += 1;
            counts[j] += 1;
            if beacon {
                let choice = Action::PickOptions { picks: vec![i, j] };
                if i == j {
                    assert!(h.submit(A, choice).is_err());
                    continue;
                }
                h.submit(A, choice).unwrap();
                assert_eq!(
                    h.battlefield.iter().filter(|&&c| h.obj(c).tapped).count(),
                    2
                );
            } else {
                h.submit(
                    A,
                    Action::Allocate {
                        amounts: counts[..5].iter().map(|&n| n as i32).collect(),
                    },
                )
                .unwrap();
            }
            assert!(h.obj(id).tapped && mana_ready(&h));
            assert_eq!(h.player(A).pool.counts(), counts);
            assert!(h
                .player(A)
                .pool
                .units()
                .iter()
                .all(|u| u.source == Some(id) && !u.is_free()));
            if beacon {
                let good = h.player(A).hand[0];
                let bad = h.player(A).hand[1];
                assert!(h.clone().submit(A, Action::cast(bad, vec![])).is_err());
                h.submit(A, Action::cast(good, vec![])).unwrap();
                assert_eq!(h.player(A).pool.total(), 0);
                assert!(h.battlefield.iter().all(|&c| h.obj(c).tapped));
                advance_mana_fixture(&mut h, mana_ready);
                assert_eq!(h.player(A).life, g.player(A).life + 1);
            }
        }
    }
    true
}
